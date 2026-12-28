//! Standard PS4 / PS4 Pro Remote Play PIN Registration (UDP 9295 SRC2 + TCP 9295).
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::Duration;

use anyhow::{anyhow, Result};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};

use super::rpcrypt::{RpCrypt, RpTarget};

pub const RP_PORT: u16 = 9295;
const CLIENT_TYPE_PS4_10: &str = "dabfa2ec873de5839bee8d3f4c0239c4282c07c25c6077a2931afcf0adc0d34f";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisteredConsole {
    pub ip: String,
    pub target_rp_version: String,
    pub nickname: String,
    pub mac_hex: String,
    pub regist_key_hex: String,
    pub morning_b64: String,
    pub account_id_b64: String,
}

/// Normalize user-supplied PSN Account ID into exact 8 bytes + standard Base64 string.
/// Accepts:
/// - 8-byte Base64 (e.g. `AAAAAAAAAAA=` or `12 chars` with/without padding)
/// - 16-char hex string (e.g. `0123456789abcdef`)
/// - Decimal u64 (little-endian 8 bytes, matching Sony PSN Account ID format)
pub fn normalize_psn_account_id(input: &str) -> Result<([u8; 8], String)> {
    let s = input.trim();
    if s.is_empty() {
        return Err(anyhow!("PSN Account ID is required (8-byte Base64 or 16-char hex)"));
    }
    // 1. Try 16-char hex
    let hex_clean = s.trim_start_matches("0x").trim_start_matches("0X");
    if hex_clean.len() == 16 && hex_clean.chars().all(|c| c.is_ascii_hexdigit()) {
        let mut out = [0u8; 8];
        for i in 0..8 {
            out[i] = u8::from_str_radix(&hex_clean[i * 2..i * 2 + 2], 16)?;
        }
        let b64 = base64::engine::general_purpose::STANDARD.encode(out);
        return Ok((out, b64));
    }
    // 2. Try Base64 (standard or URL-safe, with or without '=')
    if let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(s)
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(s.trim_end_matches('=')))
    {
        if raw.len() == 8 {
            let mut out = [0u8; 8];
            out.copy_from_slice(&raw);
            let b64 = base64::engine::general_purpose::STANDARD.encode(out);
            return Ok((out, b64));
        }
    }
    // 3. Try unsigned 64-bit decimal integer (stored LE as Sony Account ID)
    if s.chars().all(|c| c.is_ascii_digit()) {
        if let Ok(v) = s.parse::<u64>() {
            let out = v.to_le_bytes();
            let b64 = base64::engine::general_purpose::STANDARD.encode(out);
            return Ok((out, b64));
        }
    }
    Err(anyhow!(
        "Invalid PSN Account ID format. Enter an 8-byte Base64 Account ID (e.g. AAAAAAAAAAA=), 16-char hex, or numeric ID."
    ))
}

pub fn format_regist_payload(
    target: RpTarget,
    ambassador: &[u8; 16],
    account_id_b64: &str,
    pin: u32,
) -> (Vec<u8>, RpCrypt) {
    let mut payload = vec![b'A'; 0x1e0];
    let crypt = if target.is_pre10() {
        let c = RpCrypt::init_regist_pre10(ambassador, pin);
        let aero = RpCrypt::aeropause_pre10(&c.ambassador);
        payload[0x11c..0x11c + 16].copy_from_slice(&aero);
        c
    } else {
        let key_0_off = (payload[0x18d] & 0x1f) as usize;
        let key_1_off = (payload[0] >> 3) as usize;
        let c = RpCrypt::init_regist_ps4_10(ambassador, key_0_off, pin);
        let aero = RpCrypt::aeropause_ps4_10(key_1_off, &c.ambassador);
        payload[0xc7..0xc7 + 8].copy_from_slice(&aero[8..16]);
        payload[0x191..0x191 + 8].copy_from_slice(&aero[0..8]);
        c
    };

    let client_type = if target.is_pre10() {
        "Windows"
    } else {
        CLIENT_TYPE_PS4_10
    };
    let inner = format!("Client-Type: {client_type}\r\nNp-AccountId: {account_id_b64}\r\n");
    let enc_inner = crypt.encrypt(0, inner.as_bytes());
    payload.extend_from_slice(&enc_inner);
    (payload, crypt)
}

/// Pair with a PS4 / PS4 Pro displaying the 8-digit PIN under Settings -> Remote Play Connection Settings -> Add Device.
pub async fn register_ps4(
    host_ip: &str,
    pin_str: &str,
    account_id_input: &str,
    target_hint: Option<RpTarget>,
) -> Result<RegisteredConsole> {
    let ip: Ipv4Addr = host_ip
        .trim()
        .parse()
        .map_err(|_| anyhow!("Invalid PS4 IP address: {host_ip}"))?;
    let pin_digits: String = pin_str.chars().filter(|c| c.is_ascii_digit()).collect();
    if pin_digits.len() != 8 {
        return Err(anyhow!("Remote Play PIN must be exactly 8 digits"));
    }
    let pin: u32 = pin_digits.parse()?;
    let (_acc_bytes, account_id_b64) = normalize_psn_account_id(account_id_input)?;

    // Try PS4 >= 8.0 (`Ps4_10`) first unless user/discovery specified pre-8.0; auto-fallback on version mismatch.
    let order = match target_hint {
        Some(t) if t.is_pre10() => vec![t, RpTarget::Ps4_10],
        _ => vec![RpTarget::Ps4_10, RpTarget::Ps4_9],
    };

    let mut last_err = anyhow!("Registration failed");
    for target in order {
        match register_ps4_once(ip, pin, &account_id_b64, target).await {
            Ok(reg) => return Ok(reg),
            Err(e) => {
                let msg = e.to_string();
                last_err = e;
                // Only retry alternate RP version if HTTP/version error rather than wrong PIN or refused search
                if msg.contains("PIN") || msg.contains("refused") || msg.contains("Add Device") {
                    break;
                }
            }
        }
    }
    Err(last_err)
}

async fn register_ps4_once(
    ip: Ipv4Addr,
    pin: u32,
    account_id_b64: &str,
    target: RpTarget,
) -> Result<RegisteredConsole> {
    // Step 1: UDP 9295 SRC2 -> RES2
    let udp = UdpSocket::bind(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0))).await?;
    let dst = SocketAddr::V4(SocketAddrV4::new(ip, RP_PORT));
    udp.send_to(b"SRC2\0", dst).await?;

    let mut rbuf = [0u8; 256];
    let recv_res = tokio::time::timeout(Duration::from_secs(3), udp.recv_from(&mut rbuf)).await;
    match recv_res {
        Ok(Ok((n, _))) if n >= 4 && &rbuf[..4] == b"RES2" => {}
        Ok(Ok(_)) => return Err(anyhow!("Unexpected registration search response from PS4")),
        Ok(Err(e)) => {
            return Err(anyhow!(
                "PS4 refused registration search ({e}). Keep Settings -> Remote Play Connection Settings -> Add Device open with the 8-digit PIN visible."
            ));
        }
        Err(_) => {
            return Err(anyhow!(
                "PS4 did not respond to registration search (UDP 9295). Keep the Add Device PIN screen open on your PS4."
            ));
        }
    }

    // PS4 needs ~100 ms before opening the TCP registration listener
    tokio::time::sleep(Duration::from_millis(120)).await;

    // Step 2: TCP 9295 POST registration payload
    let mut ambassador = [0u8; 16];
    for b in &mut ambassador {
        *b = rand::random::<u8>();
    }
    let (payload, crypt) = format_regist_payload(target, &ambassador, account_id_b64, pin);
    let path = if target.is_pre10() {
        "/sce/rp/regist"
    } else {
        "/sie/ps4/rp/sess/rgst"
    };
    let mut req = format!(
        "POST {path} HTTP/1.1\r\n\
         HOST: 10.0.2.15\r\n\
         User-Agent: remoteplay Windows\r\n\
         Connection: close\r\n\
         Content-Length: {}\r\n",
        payload.len()
    );
    if target >= RpTarget::Ps4_9 {
        req.push_str(&format!("RP-Version: {}\r\n", target.rp_version_str()));
    }
    req.push_str("\r\n");

    let mut stream = tokio::time::timeout(Duration::from_secs(4), TcpStream::connect(dst))
        .await
        .map_err(|_| anyhow!("Timed out connecting to PS4 TCP 9295"))??;
    stream.write_all(req.as_bytes()).await?;
    stream.write_all(&payload).await?;

    let mut raw_resp = Vec::with_capacity(2048);
    let mut tmp = [0u8; 1500];
    let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
    let mut header_end: Option<usize> = None;
    let mut content_len: usize = 0;

    while tokio::time::Instant::now() < deadline {
        let n = tokio::time::timeout(Duration::from_millis(1500), stream.read(&mut tmp))
            .await
            .unwrap_or(Ok(0))?;
        if n == 0 {
            break;
        }
        raw_resp.extend_from_slice(&tmp[..n]);
        if raw_resp.len() > 65_536 {
            return Err(anyhow!("Oversized PS4 registration response (> 64 KB)"));
        }
        if header_end.is_none() {
            if let Some(pos) = raw_resp.windows(4).position(|w| w == b"\r\n\r\n") {
                header_end = Some(pos + 4);
                let hdr_txt = String::from_utf8_lossy(&raw_resp[..pos]);
                for line in hdr_txt.lines().skip(1) {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("Content-Length") {
                            content_len = v.trim().parse().unwrap_or(0);
                        }
                    }
                }
            }
        }
        if let Some(he) = header_end {
            if content_len > 0 && raw_resp.len() >= he + content_len {
                break;
            }
        }
    }

    let he = header_end.ok_or_else(|| anyhow!("Incomplete HTTP response during PS4 registration"))?;
    let hdr_txt = String::from_utf8_lossy(&raw_resp[..he - 4]);
    let status_line = hdr_txt.lines().next().unwrap_or("");
    let status_code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    if status_code != 200 {
        let reason_hex = hdr_txt
            .lines()
            .find_map(|l| {
                let (k, v) = l.split_once(':')?;
                if k.trim().eq_ignore_ascii_case("RP-Application-Reason") {
                    Some(v.trim().to_string())
                } else {
                    None
                }
            })
            .unwrap_or_default();
        let reason_u32 = u32::from_str_radix(reason_hex.trim_start_matches("0x"), 16).unwrap_or(0);
        let hint = match reason_u32 {
            0x8010_8b09 => "Invalid PIN or expired registration screen",
            0x8010_8b02 => "Invalid PSN Account ID",
            0x8010_8b10 => "Remote Play is already in use",
            0x8010_8b15 => "RP-Version mismatch",
            _ => "Registration rejected by PS4",
        };
        return Err(anyhow!("PS4 registration HTTP {status_code} ({reason_hex}): {hint}"));
    }

    let enc_body = &raw_resp[he..];
    if enc_body.is_empty() {
        return Err(anyhow!("Empty PS4 registration response body"));
    }
    let dec = crypt.decrypt(0, enc_body);
    let body_txt = String::from_utf8_lossy(&dec);
    let mut kv: HashMap<String, String> = HashMap::new();
    for line in body_txt.lines() {
        if let Some((k, v)) = line.split_once(':') {
            kv.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let regist_key_hex = kv
        .get("ps4-registkey")
        .cloned()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("PS4 registration response missing PS4-RegistKey"))?;
    let rp_key_hex = kv
        .get("rp-key")
        .cloned()
        .filter(|s| s.len() == 32 && s.chars().all(|c| c.is_ascii_hexdigit()))
        .ok_or_else(|| anyhow!("PS4 registration response missing valid RP-Key"))?;
    let mut morning = [0u8; 16];
    for i in 0..16 {
        morning[i] = u8::from_str_radix(&rp_key_hex[i * 2..i * 2 + 2], 16)
            .map_err(|_| anyhow!("Invalid hex in RP-Key"))?;
    }
    let morning_b64 = base64::engine::general_purpose::STANDARD.encode(morning);
    let mac_hex = kv.get("ps4-mac").cloned().unwrap_or_default();
    let nickname = kv
        .get("ps4-nickname")
        .cloned()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("PS4 ({ip})"));

    Ok(RegisteredConsole {
        ip: ip.to_string(),
        target_rp_version: target.rp_version_str().to_string(),
        nickname,
        mac_hex,
        regist_key_hex,
        morning_b64,
        account_id_b64: account_id_b64.to_string(),
    })
}
