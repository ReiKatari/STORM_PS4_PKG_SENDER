//! Standard PS4 / PS4 Pro Remote Play Session Init & Control Channel (TCP 9295).
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::Duration;

use anyhow::{anyhow, Result};
use base64::Engine as _;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;

use super::regist::RP_PORT;
use super::rpcrypt::{RpCrypt, RpTarget};

pub const CTRL_MSG_SESSION_ID: u16 = 0x33;
pub const CTRL_MSG_HEARTBEAT_REQ: u16 = 0xfe;
pub const CTRL_MSG_HEARTBEAT_REP: u16 = 0x1fe;
pub const CTRL_MSG_LOGIN_PIN_REQ: u16 = 0x4;
pub const CTRL_MSG_LOGIN_PIN_REP: u16 = 0x8004;
pub const CTRL_MSG_LOGIN: u16 = 0x5;
pub const CTRL_MSG_GOTO_BED: u16 = 0x50;
pub const CTRL_MSG_GO_HOME: u16 = 0x14;
pub const CTRL_MSG_KEYBOARD_ENABLE: u16 = 0x0d;
pub const CTRL_MSG_KEYBOARD_ENABLE_TOGGLE: u16 = 0x20;
pub const CTRL_MSG_KEYBOARD_OPEN: u16 = 0x21;
pub const CTRL_MSG_KEYBOARD_CLOSE_REMOTE: u16 = 0x22;
pub const CTRL_MSG_KEYBOARD_TEXT_CHANGE_REQ: u16 = 0x23;
pub const CTRL_MSG_KEYBOARD_CLOSE_REQ: u16 = 0x25;
pub const CTRL_MSG_DISPLAY_DEVICES: u16 = 0x910;

#[derive(Debug, Clone)]
pub enum CtrlOutgoing {
    GoHome,
    GotoBed,
    LoginPin(String),
    KeyboardText(String),
    KeyboardAccept,
    KeyboardReject,
    Stop,
}

#[derive(Debug, Clone)]
pub enum CtrlIncoming {
    SessionId(String),
    LoginPinRequired { incorrect: bool },
    KeyboardOpen(String),
    KeyboardClose,
    Closed(String),
}

pub struct SessionHandshakeResult {
    pub target: RpTarget,
    pub crypt: RpCrypt,
    pub server_type: u8, // 0 = PS4, 1 = PS4 Pro
    pub session_id: String,
    pub ctrl_tx: mpsc::UnboundedSender<CtrlOutgoing>,
    pub ctrl_events_rx: mpsc::UnboundedReceiver<CtrlIncoming>,
}

/// Convert stored `regist_key_hex` into both the HTTP header hex value and the 16-byte raw `RP-Auth` buffer.
pub fn decode_regist_key_pair(regist_key_input: &str) -> Result<(String, [u8; 16])> {
    let s = regist_key_input.trim();
    if s.is_empty() {
        return Err(anyhow!("Missing PS4 registration key"));
    }
    let mut raw = [0u8; 16];
    let is_even_hex = s.len() % 2 == 0 && s.len() <= 32 && s.chars().all(|c| c.is_ascii_hexdigit());
    if is_even_hex {
        let mut decoded = Vec::with_capacity(s.len() / 2);
        for i in (0..s.len()).step_by(2) {
            decoded.push(u8::from_str_radix(&s[i..i + 2], 16)?);
        }
        // Check if `decoded` is valid printable ASCII (matching Chiaki `PS4-RegistKey` hex-encoded ASCII bytes)
        let all_ascii_alnum = !decoded.is_empty() && decoded.iter().all(|b| b.is_ascii_alphanumeric());
        if all_ascii_alnum && decoded.len() <= 16 {
            raw[..decoded.len()].copy_from_slice(&decoded);
            return Ok((s.to_ascii_lowercase(), raw));
        }
        // Otherwise treat input string itself as the short key (e.g. 8-char Chiaki key "1a2b3c4d")
        let bytes = s.as_bytes();
        let n = bytes.len().min(16);
        raw[..n].copy_from_slice(&bytes[..n]);
        let hex_out: String = raw[..n].iter().map(|b| format!("{b:02x}")).collect();
        return Ok((hex_out, raw));
    }
    let bytes = s.as_bytes();
    let n = bytes.len().min(16);
    raw[..n].copy_from_slice(&bytes[..n]);
    let hex_out: String = raw[..n].iter().map(|b| format!("{b:02x}")).collect();
    Ok((hex_out, raw))
}

async fn read_http_header_and_rest(stream: &mut TcpStream, timeout_ms: u64) -> Result<(u16, HashMap<String, String>, Vec<u8>)> {
    let mut buf = Vec::with_capacity(1024);
    let mut tmp = [0u8; 1024];
    let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);
    let header_end = loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
        let rem = deadline.saturating_duration_since(tokio::time::Instant::now());
        if rem.is_zero() {
            return Err(anyhow!("Timed out reading PS4 HTTP response header"));
        }
        let n = tokio::time::timeout(rem, stream.read(&mut tmp))
            .await
            .map_err(|_| anyhow!("Timed out reading PS4 HTTP response header"))??;
        if n == 0 {
            return Err(anyhow!("PS4 closed TCP 9295 before HTTP header finished"));
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.len() > 16384 {
            return Err(anyhow!("Oversized HTTP response header from PS4"));
        }
    };
    let hdr_txt = String::from_utf8_lossy(&buf[..header_end - 4]);
    let status_code: u16 = hdr_txt
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let mut hdrs = HashMap::new();
    for line in hdr_txt.lines().skip(1) {
        if let Some((k, v)) = line.split_once(':') {
            hdrs.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let rest = buf[header_end..].to_vec();
    Ok((status_code, hdrs, rest))
}

async fn request_session_nonce(
    ip: Ipv4Addr,
    regist_key_hex: &str,
    target: RpTarget,
) -> Result<([u8; 16], Option<RpTarget>)> {
    let path = if target.is_pre10() {
        "/sce/rp/session"
    } else {
        "/sie/ps4/rp/sess/init"
    };
    let rp_ver = target.rp_version_str();
    let req = format!(
        "GET {path} HTTP/1.1\r\n\
         Host: {ip}:{RP_PORT}\r\n\
         User-Agent: remoteplay Windows\r\n\
         Connection: close\r\n\
         Content-Length: 0\r\n\
         RP-Registkey: {regist_key_hex}\r\n\
         Rp-Version: {rp_ver}\r\n\
         \r\n"
    );
    let dst = SocketAddr::V4(SocketAddrV4::new(ip, RP_PORT));
    let mut stream = tokio::time::timeout(Duration::from_secs(5), TcpStream::connect(dst))
        .await
        .map_err(|_| anyhow!("Timed out connecting to PS4 TCP 9295"))??;
    stream.write_all(req.as_bytes()).await?;

    let (code, hdrs, _) = read_http_header_and_rest(&mut stream, 5000).await?;
    if code == 200 {
        let nonce_b64 = hdrs
            .get("rp-nonce")
            .ok_or_else(|| anyhow!("PS4 session init missing RP-Nonce"))?;
        let raw = base64::engine::general_purpose::STANDARD.decode(nonce_b64.trim())?;
        if raw.len() != 16 {
            return Err(anyhow!("Invalid RP-Nonce length ({})", raw.len()));
        }
        let mut nonce = [0u8; 16];
        nonce.copy_from_slice(&raw);
        return Ok((nonce, None));
    }

    let reason_hex = hdrs.get("rp-application-reason").cloned().unwrap_or_default();
    let reason = u32::from_str_radix(reason_hex.trim_start_matches("0x"), 16).unwrap_or(0);
    if let Some(srv_ver) = hdrs.get("rp-version") {
        if let Some(srv_target) = RpTarget::from_rp_version(srv_ver) {
            if srv_target != target {
                return Ok(([0u8; 16], Some(srv_target)));
            }
        }
    }
    let hint = match reason {
        0x8010_8b10 => "Remote Play is already in use on this PS4",
        0x8010_8b11 => "Remote Play on PS4 crashed (reboot console)",
        0x8010_8b15 => "RP-Version mismatch",
        0x8010_8b09 => "Registration rejected - re-pair console with PIN",
        _ => "Session request rejected by PS4",
    };
    Err(anyhow!("PS4 session init HTTP {code} ({reason_hex}): {hint}"))
}

fn build_did() -> [u8; 32] {
    let mut did = [0u8; 32];
    did[..10].copy_from_slice(&[0x00, 0x18, 0x00, 0x00, 0x00, 0x07, 0x00, 0x40, 0x00, 0x80]);
    for b in &mut did[10..26] {
        *b = rand::random::<u8>();
    }
    did
}

async fn send_ctrl_msg(
    stream: &mut TcpStream,
    crypt: &RpCrypt,
    counter_local: &mut u64,
    msg_type: u16,
    payload: &[u8],
) -> Result<()> {
    let enc = if payload.is_empty() {
        Vec::new()
    } else {
        let c = *counter_local;
        *counter_local = counter_local.wrapping_add(1);
        crypt.encrypt(c, payload)
    };
    let mut hdr = [0u8; 8];
    hdr[0..4].copy_from_slice(&(enc.len() as u32).to_be_bytes());
    hdr[4..6].copy_from_slice(&msg_type.to_be_bytes());
    hdr[6..8].copy_from_slice(&0u16.to_be_bytes());
    stream.write_all(&hdr).await?;
    if !enc.is_empty() {
        stream.write_all(&enc).await?;
    }
    Ok(())
}

/// Complete PS4 Session Init + Ctrl handshake and spawn the live Ctrl channel task.
pub async fn connect_session_and_ctrl(
    host_ip: &str,
    regist_key_input: &str,
    morning_b64: &str,
    initial_target: RpTarget,
) -> Result<SessionHandshakeResult> {
    let ip: Ipv4Addr = host_ip
        .trim()
        .parse()
        .map_err(|_| anyhow!("Invalid PS4 IP address: {host_ip}"))?;
    let (regist_key_hex, regist_key_raw) = decode_regist_key_pair(regist_key_input)?;
    let morning_vec = base64::engine::general_purpose::STANDARD
        .decode(morning_b64.trim())
        .map_err(|_| anyhow!("Invalid saved RP-Key (morning)"))?;
    if morning_vec.len() != 16 {
        return Err(anyhow!("Saved RP-Key must be 16 bytes"));
    }
    let mut morning = [0u8; 16];
    morning.copy_from_slice(&morning_vec);

    // 1. Session request with automatic RP-Version fallback
    let mut target = initial_target;
    let nonce = {
        let mut n_out = None;
        for _ in 0..3 {
            let (n, retry_target) = request_session_nonce(ip, &regist_key_hex, target).await?;
            if let Some(next_t) = retry_target {
                target = next_t;
                continue;
            }
            n_out = Some(n);
            break;
        }
        n_out.ok_or_else(|| anyhow!("Failed to negotiate PS4 RP-Version"))?
    };

    let crypt = RpCrypt::init_auth(target, &nonce, &morning);
    tokio::time::sleep(Duration::from_millis(20)).await;

    // 2. Open TCP 9295 Ctrl keep-alive connection
    let dst = SocketAddr::V4(SocketAddrV4::new(ip, RP_PORT));
    let mut stream = tokio::time::timeout(Duration::from_secs(5), TcpStream::connect(dst))
        .await
        .map_err(|_| anyhow!("Timed out connecting to PS4 Ctrl TCP 9295"))??;
    let _ = stream.set_nodelay(true);

    let mut counter_local: u64 = 0;
    let mut counter_remote: u64 = 0;

    let auth_enc = crypt.encrypt(counter_local, &regist_key_raw);
    counter_local += 1;
    let auth_b64 = base64::engine::general_purpose::STANDARD.encode(&auth_enc);

    let did = build_did();
    let did_enc = crypt.encrypt(counter_local, &did);
    counter_local += 1;
    let did_b64 = base64::engine::general_purpose::STANDARD.encode(&did_enc);

    let ostype = b"Win10.0.0\0";
    let ostype_enc = crypt.encrypt(counter_local, ostype);
    counter_local += 1;
    let ostype_b64 = base64::engine::general_purpose::STANDARD.encode(&ostype_enc);

    let bitrate_hdr = if !target.is_pre10() {
        let br_enc = crypt.encrypt(counter_local, &[0u8; 4]);
        counter_local += 1;
        format!("RP-StartBitrate: {}\r\n", base64::engine::general_purpose::STANDARD.encode(&br_enc))
    } else {
        String::new()
    };

    let ctrl_path = if target.is_pre10() {
        "/sce/rp/session/ctrl"
    } else {
        "/sie/ps4/rp/sess/ctrl"
    };
    let rp_ver = target.rp_version_str();
    let ctrl_req = format!(
        "GET {ctrl_path} HTTP/1.1\r\n\
         Host: {ip}:{RP_PORT}\r\n\
         User-Agent: remoteplay Windows\r\n\
         Connection: keep-alive\r\n\
         Content-Length: 0\r\n\
         RP-Auth: {auth_b64}\r\n\
         RP-Version: {rp_ver}\r\n\
         RP-Did: {did_b64}\r\n\
         RP-ControllerType: 3\r\n\
         RP-ClientType: 11\r\n\
         RP-OSType: {ostype_b64}\r\n\
         RP-ConPath: 1\r\n\
         {bitrate_hdr}\
         \r\n"
    );
    stream.write_all(ctrl_req.as_bytes()).await?;

    let (code, hdrs, mut recv_buf) = read_http_header_and_rest(&mut stream, 5000).await?;
    if code != 200 {
        return Err(anyhow!("PS4 Ctrl channel rejected HTTP {code}"));
    }

    let mut server_type: u8 = 0; // 0 = PS4, 1 = PS4 Pro
    if let Some(st_b64) = hdrs.get("rp-server-type") {
        if let Ok(st_enc) = base64::engine::general_purpose::STANDARD.decode(st_b64.trim()) {
            if st_enc.len() == 16 {
                let st_dec = crypt.decrypt(counter_remote, &st_enc);
                counter_remote += 1;
                server_type = st_dec[0];
            }
        }
    }

    let (ctrl_tx, mut ctrl_rx) = mpsc::unbounded_channel::<CtrlOutgoing>();
    let (ev_tx, mut ev_rx) = mpsc::unbounded_channel::<CtrlIncoming>();
    let crypt_task = crypt.clone();

    tokio::spawn(async move {
        let mut kb_counter: u32 = 0;
        let mut tmp = [0u8; 2048];
        let mut session_id_sent = false;
        let mut features_enabled = false;

        loop {
            // Process any complete buffered Ctrl messages
            while recv_buf.len() >= 8 {
                let payload_len = u32::from_be_bytes([recv_buf[0], recv_buf[1], recv_buf[2], recv_buf[3]]) as usize;
                if payload_len > 65536 {
                    let _ = ev_tx.send(CtrlIncoming::Closed("Ctrl payload overflow".into()));
                    return;
                }
                if recv_buf.len() < 8 + payload_len {
                    break;
                }
                let msg_type = u16::from_be_bytes([recv_buf[4], recv_buf[5]]);
                let raw_pl = recv_buf[8..8 + payload_len].to_vec();
                recv_buf.drain(0..8 + payload_len);

                let pl = if raw_pl.is_empty() {
                    Vec::new()
                } else {
                    let c = counter_remote;
                    counter_remote = counter_remote.wrapping_add(1);
                    crypt_task.decrypt(c, &raw_pl)
                };

                match msg_type {
                    CTRL_MSG_SESSION_ID => {
                        let sid = if pl.len() > 24 && pl[0] == 0x4a {
                            String::from_utf8_lossy(&pl[1..]).trim_matches('\0').to_string()
                        } else if pl.len() >= 24 {
                            String::from_utf8_lossy(&pl).trim_matches('\0').to_string()
                        } else {
                            generate_fallback_session_id()
                        };
                        if !session_id_sent {
                            session_id_sent = true;
                            let _ = ev_tx.send(CtrlIncoming::SessionId(sid));
                        }
                        if !features_enabled {
                            features_enabled = true;
                            let sig = [0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x05, 0xae, 0, 0, 0, 0, 0, 0, 0, 0];
                            let _ = send_ctrl_msg(&mut stream, &crypt_task, &mut counter_local, CTRL_MSG_KEYBOARD_ENABLE, &sig).await;
                            let _ = send_ctrl_msg(&mut stream, &crypt_task, &mut counter_local, CTRL_MSG_KEYBOARD_ENABLE_TOGGLE, &[1]).await;
                            let _ = send_ctrl_msg(&mut stream, &crypt_task, &mut counter_local, CTRL_MSG_DISPLAY_DEVICES, &[0; 4]).await;
                        }
                    }
                    CTRL_MSG_HEARTBEAT_REQ => {
                        let _ = send_ctrl_msg(&mut stream, &crypt_task, &mut counter_local, CTRL_MSG_HEARTBEAT_REP, &[]).await;
                    }
                    CTRL_MSG_LOGIN_PIN_REQ => {
                        let _ = ev_tx.send(CtrlIncoming::LoginPinRequired { incorrect: false });
                    }
                    CTRL_MSG_LOGIN => {
                        if !pl.is_empty() && pl[0] == 1 {
                            let _ = ev_tx.send(CtrlIncoming::LoginPinRequired { incorrect: true });
                        }
                    }
                    CTRL_MSG_KEYBOARD_OPEN => {
                        let txt = if pl.len() >= 0x20 {
                            let len = u32::from_be_bytes([pl[0x1c], pl[0x1d], pl[0x1e], pl[0x1f]]) as usize;
                            if let Some(end) = 0x20usize.checked_add(len).filter(|&e| pl.len() >= e) {
                                String::from_utf8_lossy(&pl[0x20..end]).to_string()
                            } else {
                                String::new()
                            }
                        } else {
                            String::new()
                        };
                        let _ = ev_tx.send(CtrlIncoming::KeyboardOpen(txt));
                    }
                    CTRL_MSG_KEYBOARD_CLOSE_REMOTE => {
                        let _ = ev_tx.send(CtrlIncoming::KeyboardClose);
                    }
                    _ => {}
                }
            }

            tokio::select! {
                cmd = ctrl_rx.recv() => {
                    match cmd {
                        Some(CtrlOutgoing::GoHome) => {
                            let mut home = [0u8; 16];
                            home[1] = 0xff;
                            let _ = send_ctrl_msg(&mut stream, &crypt_task, &mut counter_local, CTRL_MSG_GO_HOME, &home).await;
                        }
                        Some(CtrlOutgoing::GotoBed) => {
                            let _ = send_ctrl_msg(&mut stream, &crypt_task, &mut counter_local, CTRL_MSG_GOTO_BED, &[]).await;
                        }
                        Some(CtrlOutgoing::LoginPin(pin)) => {
                            let _ = send_ctrl_msg(&mut stream, &crypt_task, &mut counter_local, CTRL_MSG_LOGIN_PIN_REP, pin.as_bytes()).await;
                        }
                        Some(CtrlOutgoing::KeyboardText(text)) => {
                            kb_counter = kb_counter.wrapping_add(1);
                            let tb = text.as_bytes();
                            let len = tb.len() as u32;
                            let mut pl = vec![0u8; 0x24 + tb.len()];
                            pl[0..4].copy_from_slice(&kb_counter.to_be_bytes());
                            pl[4..8].copy_from_slice(&len.to_be_bytes());
                            pl[0x20..0x24].copy_from_slice(&len.to_be_bytes());
                            pl[0x24..].copy_from_slice(tb);
                            let _ = send_ctrl_msg(&mut stream, &crypt_task, &mut counter_local, CTRL_MSG_KEYBOARD_TEXT_CHANGE_REQ, &pl).await;
                        }
                        Some(CtrlOutgoing::KeyboardAccept) => {
                            let _ = send_ctrl_msg(&mut stream, &crypt_task, &mut counter_local, CTRL_MSG_KEYBOARD_CLOSE_REQ, &[0, 0, 0, 0]).await;
                        }
                        Some(CtrlOutgoing::KeyboardReject) => {
                            let _ = send_ctrl_msg(&mut stream, &crypt_task, &mut counter_local, CTRL_MSG_KEYBOARD_CLOSE_REQ, &[0, 0, 0, 1]).await;
                        }
                        Some(CtrlOutgoing::Stop) | None => break,
                    }
                }
                rd = stream.read(&mut tmp) => {
                    match rd {
                        Ok(0) => {
                            let _ = ev_tx.send(CtrlIncoming::Closed("PS4 closed control channel".into()));
                            break;
                        }
                        Ok(n) => recv_buf.extend_from_slice(&tmp[..n]),
                        Err(e) => {
                            let _ = ev_tx.send(CtrlIncoming::Closed(format!("Ctrl read error: {e}")));
                            break;
                        }
                    }
                }
            }
        }
    });

    // Wait up to 8s for Session ID (or fallback if PS4 doesn't send one)
    let session_id = match tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            match ev_rx.recv().await {
                Some(CtrlIncoming::SessionId(sid)) => return Ok(sid),
                Some(CtrlIncoming::LoginPinRequired { .. }) => {
                    return Err(anyhow!("PS4 requires a user login passcode (PIN) to start Remote Play"));
                }
                Some(CtrlIncoming::Closed(reason)) => return Err(anyhow!("{reason}")),
                None => return Err(anyhow!("Control channel terminated before Session ID")),
                _ => continue,
            }
        }
    })
    .await
    {
        Ok(Ok(sid)) => sid,
        Ok(Err(e)) => {
            let _ = ctrl_tx.send(CtrlOutgoing::Stop);
            return Err(e);
        }
        Err(_) => generate_fallback_session_id(),
    };

    Ok(SessionHandshakeResult {
        target,
        crypt,
        server_type,
        session_id,
        ctrl_tx,
        ctrl_events_rx: ev_rx,
    })
}

fn generate_fallback_session_id() -> String {
    let mut rnd = [0u8; 48];
    for b in &mut rnd {
        *b = rand::random::<u8>();
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(rnd);
    let secs = chrono::Utc::now().timestamp();
    format!("{secs}{b64}")
}
