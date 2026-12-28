//! Standard PS4 / PS4 Pro LAN Remote Play Discovery & Wakeup (UDP 987).
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use tokio::net::UdpSocket;

pub const PS4_DISCOVERY_PORT: u16 = 987;
pub const PS4_DISCOVERY_PROTO: &str = "00020020";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredRpHost {
    pub ip: String,
    pub state: String, // "ready", "standby", "unknown"
    pub host_id: String,
    pub host_name: String,
    pub host_type: String,
    pub system_version: String,
    pub running_app_title_id: String,
    pub running_app_name: String,
    pub protocol_version: String,
    pub is_pro_hint: bool,
}

pub fn format_srch_packet() -> Vec<u8> {
    format!(
        "SRCH * HTTP/1.1\ndevice-discovery-protocol-version:{PS4_DISCOVERY_PROTO}\n\0"
    )
    .into_bytes()
}

pub fn format_wakeup_packet(user_credential: u64) -> Vec<u8> {
    format!(
        "WAKEUP * HTTP/1.1\n\
         client-type:vr\n\
         auth-type:R\n\
         model:w\n\
         app-type:r\n\
         user-credential:{user_credential}\n\
         device-discovery-protocol-version:{PS4_DISCOVERY_PROTO}\n\0"
    )
    .into_bytes()
}

pub fn parse_srch_response(ip: &str, raw: &[u8]) -> Option<DiscoveredRpHost> {
    let text = String::from_utf8_lossy(raw);
    let mut lines = text.lines();
    let first = lines.next()?.trim();
    if !first.starts_with("HTTP/1.") {
        return None;
    }
    let code: u16 = first
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let state = match code {
        200 => "ready",
        620 => "standby",
        _ => "unknown",
    }
    .to_string();

    let mut hdrs: HashMap<String, String> = HashMap::new();
    for line in lines {
        let trimmed = line.trim().trim_end_matches('\0');
        if let Some((k, v)) = trimmed.split_once(':') {
            hdrs.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let host_type = hdrs.get("host-type").cloned().unwrap_or_else(|| "PS4".into());
    let host_name = hdrs.get("host-name").cloned().unwrap_or_else(|| format!("PS4 ({ip})"));
    let is_pro_hint = host_type.to_ascii_lowercase().contains("pro")
        || host_name.to_ascii_lowercase().contains("pro");
    Some(DiscoveredRpHost {
        ip: ip.to_string(),
        state,
        host_id: hdrs.get("host-id").cloned().unwrap_or_default(),
        host_name,
        host_type,
        system_version: hdrs.get("system-version").cloned().unwrap_or_default(),
        running_app_title_id: hdrs.get("running-app-titleid").cloned().unwrap_or_default(),
        running_app_name: hdrs.get("running-app-name").cloned().unwrap_or_default(),
        protocol_version: hdrs
            .get("device-discovery-protocol-version")
            .cloned()
            .unwrap_or_else(|| PS4_DISCOVERY_PROTO.into()),
        is_pro_hint,
    })
}

/// Broadcast UDP 987 SRCH + optional direct unicast probes to known PS4 IPs.
pub async fn discover_ps4_hosts(extra_ips: &[String], timeout_ms: u64) -> Result<Vec<DiscoveredRpHost>> {
    let sock = UdpSocket::bind(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0))).await?;
    let _ = sock.set_broadcast(true);
    let pkt = format_srch_packet();

    let bcast = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::BROADCAST, PS4_DISCOVERY_PORT));
    let _ = sock.send_to(&pkt, bcast).await;

    for ip_s in extra_ips {
        if let Ok(ip) = ip_s.trim().parse::<Ipv4Addr>() {
            let _ = sock.send_to(&pkt, SocketAddr::V4(SocketAddrV4::new(ip, PS4_DISCOVERY_PORT))).await;
        }
    }

    // Re-send broadcast once after 250 ms for Wi-Fi reliability
    let mut found: HashMap<String, DiscoveredRpHost> = HashMap::new();
    let deadline = Instant::now() + Duration::from_millis(timeout_ms.clamp(500, 5000));
    let mut resent = false;
    let mut buf = [0u8; 1024];

    while Instant::now() < deadline {
        let rem = deadline.saturating_duration_since(Instant::now());
        let step = rem.min(Duration::from_millis(250));
        match tokio::time::timeout(step, sock.recv_from(&mut buf)).await {
            Ok(Ok((n, src))) => {
                let ip = src.ip().to_string();
                if let Some(host) = parse_srch_response(&ip, &buf[..n]) {
                    found.insert(ip, host);
                }
            }
            Err(_) => {
                if !resent {
                    resent = true;
                    let _ = sock.send_to(&pkt, bcast).await;
                }
            }
            Ok(Err(_)) => break,
        }
    }

    let mut list: Vec<DiscoveredRpHost> = found.into_values().collect();
    list.sort_by(|a, b| a.ip.cmp(&b.ip));
    Ok(list)
}

/// Wake a paired PS4 / PS4 Pro from Rest Mode using its registration key (`regist_key_hex`).
pub async fn wakeup_ps4(host_ip: &str, regist_key_hex: &str) -> Result<()> {
    let ip: Ipv4Addr = host_ip
        .trim()
        .parse()
        .map_err(|_| anyhow!("Invalid PS4 IP address: {host_ip}"))?;
    let hex_clean = regist_key_hex.trim().trim_start_matches("0x");
    if hex_clean.is_empty() {
        return Err(anyhow!("Registration key is required to wake console from Rest Mode"));
    }
    // `regist_key` in PS4 Remote Play is stored as ASCII hex string (e.g. "1a2b3c4d") or raw hex bytes;
    // try interpreting ASCII bytes first if 16+ hex chars representing ASCII hex digits, else direct u64 hex.
    let cred = parse_wakeup_credential(hex_clean)?;
    let sock = UdpSocket::bind(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0))).await?;
    let pkt = format_wakeup_packet(cred);
    let dst = SocketAddr::V4(SocketAddrV4::new(ip, PS4_DISCOVERY_PORT));
    sock.send_to(&pkt, dst).await?;
    tokio::time::sleep(Duration::from_millis(120)).await;
    let _ = sock.send_to(&pkt, dst).await;
    Ok(())
}

pub fn parse_wakeup_credential(regist_key: &str) -> Result<u64> {
    let trimmed = regist_key.trim();
    if trimmed.is_empty() || !trimmed.is_ascii() {
        return Err(anyhow!("Invalid PS4 registration key format"));
    }
    // PS4-RegistKey from Sony pairing is hex-encoded ASCII bytes (e.g. "3161326233633464" -> "1a2b3c4d").
    if trimmed.len() >= 16 && trimmed.len() % 2 == 0 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        let raw: Vec<u8> = (0..trimmed.len() / 2)
            .filter_map(|i| u8::from_str_radix(&trimmed[i * 2..i * 2 + 2], 16).ok())
            .collect();
        let trimmed_bytes = raw.iter().copied().take_while(|&b| b != 0).collect::<Vec<u8>>();
        if !trimmed_bytes.is_empty() && trimmed_bytes.iter().all(|b| b.is_ascii_hexdigit()) {
            let as_str = String::from_utf8_lossy(&trimmed_bytes);
            if let Ok(v) = u64::from_str_radix(as_str.trim(), 16) {
                return Ok(v);
            }
        }
    }
    u64::from_str_radix(trimmed, 16)
        .map_err(|_| anyhow!("Invalid PS4 registration key format"))
}
