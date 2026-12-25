//! PS4 Discovery (UDP 12814 beacon + parallel LAN scan), Smart Port Detection,
//! 4 Transports (STORM 12813, PackageFlow 12801, RPI 12800, DirectPackageInstaller Payload 9090),
//! Console Companion, Payload Hub, and LAN Throughput Benchmark.
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::Semaphore;

use crate::models::{ConsoleProfile, UDP_DISCOVERY_PORT};
use crate::services::ftp_client::FtpClient;
use crate::services::http_pkg_server::local_lan_ip_for;
use crate::storage::find_tool_exe;

const PAYLOAD_MARKER: &[u8] = b"\xb4\xb4\xb4\xb4\xb4\xb4";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredConsole {
    pub ip: String,
    pub storm_active: bool,
    pub rpi_active: bool,
    pub pkgflow_active: bool,
    pub ftp_active: bool,
    pub payload_active: bool,
    pub best_port: u16,
    pub best_transport: String,
    pub model: String,
    pub firmware: String,
    pub hen: String,
    pub version: String,
    pub storage_free_gb: f64,
    pub storage_total_gb: f64,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortDiagnostics {
    pub ip: String,
    pub storm_12813: bool,
    pub pkgflow_12801: bool,
    pub rpi_12800: bool,
    pub ftp_2121: bool,
    pub payload_9090: bool,
    pub best_transport: String,
    pub best_port: u16,
    pub bench_mbps: f64,
    pub model: String,
    pub firmware: String,
    pub hen: String,
    pub version: String,
}

pub async fn tcp_open(ip: &str, port: u16, timeout_ms: u64) -> bool {
    let Ok(addr) = format!("{ip}:{port}").parse::<SocketAddr>() else { return false };
    tokio::time::timeout(Duration::from_millis(timeout_ms), TcpStream::connect(addr))
        .await
        .map(|r| r.is_ok())
        .unwrap_or(false)
}

fn http_client(timeout_sec: u64) -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_sec))
        .build()
        .unwrap_or_default()
}

/// Probe a single PS4 IP across all 5 ports + /api/discover / /system/info / /ping.
pub async fn probe_console(ip: &str) -> DiscoveredConsole {
    let t0 = Instant::now();
    let (s13, s01, s00, s21, s90) = tokio::join!(
        tcp_open(ip, 12813, 600),
        tcp_open(ip, 12801, 600),
        tcp_open(ip, 12800, 600),
        tcp_open(ip, 2121, 600),
        tcp_open(ip, 9090, 600),
    );
    let latency_ms = t0.elapsed().as_millis() as u64;

    let (best_transport, best_port) = if s13 {
        ("storm".to_string(), 12813)
    } else if s01 {
        ("pkgflow".to_string(), 12801)
    } else if s00 {
        ("rpi".to_string(), 12800)
    } else if s90 {
        ("payload".to_string(), 9090)
    } else {
        ("none".to_string(), 12813)
    };

    let mut model = String::new();
    let mut firmware = String::new();
    let mut hen = String::new();
    let mut version = String::new();
    let mut free_gb = 0.0;
    let mut total_gb = 0.0;

    let client = http_client(3);
    if s13 || s01 || s00 {
        let port = if s13 { 12813 } else if s01 { 12801 } else { 12800 };
        if let Ok(resp) = client.get(format!("http://{ip}:{port}/api/discover")).send().await {
            if let Ok(v) = resp.json::<Value>().await {
                if v.get("app").is_some() || v.get("service").is_some() {
                    model = v.get("model").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    firmware = v.get("firmware").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    hen = v.get("hen").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    version = v.get("version").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    if let Some(fb) = v.pointer("/storage/freeBytes").and_then(|x| x.as_u64()) {
                        free_gb = (fb as f64) / (1024.0 * 1024.0 * 1024.0);
                    }
                    if let Some(tb) = v.pointer("/storage/totalBytes").and_then(|x| x.as_u64()) {
                        total_gb = (tb as f64) / (1024.0 * 1024.0 * 1024.0);
                    }
                }
            }
        }
        if firmware.is_empty() && s01 {
            if let Ok(r) = client.get(format!("http://{ip}:12801/system/info")).send().await {
                if let Ok(v) = r.json::<Value>().await {
                    firmware = v.pointer("/firmware/version").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    model = v.pointer("/model/name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    hen = v.pointer("/hen/name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    version = v.get("version").and_then(|x| x.as_str()).unwrap_or("").to_string();
                }
            }
        }
    }

    DiscoveredConsole {
        ip: ip.to_string(),
        storm_active: s13,
        rpi_active: s00,
        pkgflow_active: s01,
        ftp_active: s21,
        payload_active: s90,
        best_port,
        best_transport,
        model,
        firmware,
        hen,
        version,
        storage_free_gb: (free_gb * 10.0).round() / 10.0,
        storage_total_gb: (total_gb * 10.0).round() / 10.0,
        latency_ms,
    }
}

/// Discover PS4 consoles via instant UDP 12814 beacon + parallel /24 LAN scan.
pub async fn discover_consoles() -> Vec<DiscoveredConsole> {
    let mut found_ips = std::collections::HashSet::<String>::new();
    let mut results = Vec::<DiscoveredConsole>::new();

    // 1. UDP Broadcast Beacon (instant response from STORM PS4 PKG INSTALLER 2.0.0!)
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0").await {
        let _ = sock.set_broadcast(true);
        let msg = b"STORM_PS4_DISCOVER";
        let _ = sock.send_to(msg, format!("255.255.255.255:{UDP_DISCOVERY_PORT}")).await;
        if let Ok(local_ip) = local_ip_address::local_ip() {
            let s = local_ip.to_string();
            if let Some(pos) = s.rfind('.') {
                let subnet_bcast = format!("{}.255:{UDP_DISCOVERY_PORT}", &s[..pos]);
                let _ = sock.send_to(msg, subnet_bcast).await;
            }
        }
        let mut buf = [0u8; 2048];
        let deadline = Instant::now() + Duration::from_millis(650);
        while Instant::now() < deadline {
            let rem = deadline.saturating_duration_since(Instant::now());
            match tokio::time::timeout(rem, sock.recv_from(&mut buf)).await {
                Ok(Ok((n, src))) => {
                    let ip = src.ip().to_string();
                    if found_ips.insert(ip.clone()) {
                        if let Ok(v) = serde_json::from_slice::<Value>(&buf[..n]) {
                            let pa = v.get("ports_active");
                            let storm_on = pa.and_then(|x| x.get("storm")).and_then(|x| x.as_bool()).unwrap_or(true);
                            let rpi_on = pa.and_then(|x| x.get("rpi")).and_then(|x| x.as_bool()).unwrap_or(true);
                            let pf_on = pa.and_then(|x| x.get("pkgflow")).and_then(|x| x.as_bool()).unwrap_or(true);
                            let fb = v.pointer("/storage/freeBytes").and_then(|x| x.as_u64()).unwrap_or(0);
                            let tb = v.pointer("/storage/totalBytes").and_then(|x| x.as_u64()).unwrap_or(0);
                            results.push(DiscoveredConsole {
                                ip,
                                storm_active: storm_on,
                                rpi_active: rpi_on,
                                pkgflow_active: pf_on,
                                ftp_active: false,
                                payload_active: false,
                                best_port: if storm_on { 12813 } else if pf_on { 12801 } else { 12800 },
                                best_transport: if storm_on { "storm" } else if pf_on { "pkgflow" } else { "rpi" }.into(),
                                model: v.get("model").and_then(|x| x.as_str()).unwrap_or("PS4").into(),
                                firmware: v.get("firmware").and_then(|x| x.as_str()).unwrap_or("").into(),
                                hen: v.get("hen").and_then(|x| x.as_str()).unwrap_or("GoldHEN").into(),
                                version: v.get("version").and_then(|x| x.as_str()).unwrap_or("").into(),
                                storage_free_gb: ((fb as f64 / 1073741824.0) * 10.0).round() / 10.0,
                                storage_total_gb: ((tb as f64 / 1073741824.0) * 10.0).round() / 10.0,
                                latency_ms: 1,
                            });
                        }
                    }
                }
                _ => break,
            }
        }
    }

    // Check FTP / Payload status for UDP-discovered consoles
    for c in &mut results {
        let (f, p) = tokio::join!(tcp_open(&c.ip, 2121, 350), tcp_open(&c.ip, 9090, 350));
        c.ftp_active = f;
        c.payload_active = p;
    }

    // 2. Parallel /24 LAN Scan (catches legacy RPI 12800, GoldHEN FTP 2121, BinLoader 9090)
    if let Ok(local_ip) = local_ip_address::local_ip() {
        let s = local_ip.to_string();
        if let Some(pos) = s.rfind('.') {
            let prefix = s[..pos].to_string();
            let sem = Arc::new(Semaphore::new(64));
            let mut tasks = Vec::new();
            for host in 1..=254u8 {
                let ip = format!("{prefix}.{host}");
                if ip == s || found_ips.contains(&ip) { continue; }
                let sem = sem.clone();
                tasks.push(tokio::spawn(async move {
                    let _p = sem.acquire().await.ok()?;
                    let (s13, s01, s00, s21, s90) = tokio::join!(
                        tcp_open(&ip, 12813, 300),
                        tcp_open(&ip, 12801, 300),
                        tcp_open(&ip, 12800, 300),
                        tcp_open(&ip, 2121, 300),
                        tcp_open(&ip, 9090, 300),
                    );
                    if !(s13 || s01 || s00 || s90) {
                        // Only accept FTP-only if banner confirms PS4 / GoldHEN
                        if s21 {
                            let ip_c = ip.clone();
                            let banner = tokio::task::spawn_blocking(move || FtpClient::probe_banner(&ip_c, 2121))
                                .await.ok().flatten();
                            let is_ps4 = banner.as_deref().map(|b| {
                                let bl = b.to_ascii_lowercase();
                                bl.contains("goldhen") || bl.contains("ps4") || bl.contains("orbis")
                            }).unwrap_or(false);
                            if !is_ps4 { return None; }
                        } else {
                            return None;
                        }
                    }
                    Some(probe_console(&ip).await)
                }));
            }
            for t in tasks {
                if let Ok(Some(c)) = t.await {
                    if found_ips.insert(c.ip.clone()) {
                        results.push(c);
                    }
                }
            }
        }
    }

    results
}

pub async fn run_diagnostics(ip: &str, bench_url: Option<&str>) -> PortDiagnostics {
    let info = probe_console(ip).await;
    let mut bench_mbps = 0.0;
    if let Some(u) = bench_url {
        let t0 = Instant::now();
        if let Ok(resp) = http_client(10).get(u).send().await {
            let mut bytes = 0u64;
            let mut st = resp.bytes_stream();
            while let Some(Ok(chunk)) = st.next().await {
                bytes += chunk.len() as u64;
            }
            let dt = t0.elapsed().as_secs_f64().max(0.01);
            bench_mbps = (((bytes as f64) * 8.0) / (dt * 1_000_000.0) * 10.0).round() / 10.0;
        }
    }
    PortDiagnostics {
        ip: info.ip,
        storm_12813: info.storm_active,
        pkgflow_12801: info.pkgflow_active,
        rpi_12800: info.rpi_active,
        ftp_2121: info.ftp_active,
        payload_9090: info.payload_active,
        best_transport: info.best_transport,
        best_port: info.best_port,
        bench_mbps,
        model: info.model,
        firmware: info.firmware,
        hen: info.hen,
        version: info.version,
    }
}

/// Queue a PKG URL for installation on the PS4 using the optimal transport automatically.
pub async fn send_install_job(
    console: &ConsoleProfile,
    pkg_url: &str,
    title: &str,
    content_id: &str,
    category: &str,
    size_bytes: u64,
    icon_bytes: Option<&[u8]>,
    transport_override: &str,
) -> Result<(String, Option<i64>)> {
    let mode = if !transport_override.is_empty() && transport_override != "auto" {
        transport_override.to_string()
    } else if !console.preferred_transport.is_empty() && console.preferred_transport != "auto" {
        console.preferred_transport.clone()
    } else {
        "auto".to_string()
    };

    let (chosen, port) = if mode == "auto" {
        let info = probe_console(&console.ip).await;
        (info.best_transport, info.best_port)
    } else {
        let p = match mode.as_str() {
            "storm" => console.storm_port,
            "pkgflow" => console.pkgflow_port,
            "rpi" => console.rpi_port,
            "payload" => console.payload_port,
            _ => console.storm_port,
        };
        (mode, p)
    };

    if chosen == "payload" {
        send_via_payload(&console.ip, port, pkg_url, title, content_id, category, size_bytes, icon_bytes).await?;
        return Ok(("payload".into(), None));
    }
    if chosen == "none" {
        return Err(anyhow!("PS4 {} is not listening on 12813, 12801, 12800, or 9090. Open STORM PS4 PKG INSTALLER on PS4!", console.ip));
    }

    let client = http_client(12);
    let (endpoint, body) = if chosen == "pkgflow" {
        (
            format!("http://{}:{}/install/jobs", console.ip, port),
            json!({
                "requestId": format!("storm-{}", rand::random::<u32>()),
                "url": pkg_url,
                "title": title,
                "size": size_bytes,
                "contentId": content_id,
            }),
        )
    } else {
        (
            format!("http://{}:{}/api/install", console.ip, port),
            json!({
                "type": "direct",
                "packages": [pkg_url],
                "url": pkg_url,
                "title": title,
                "file_size": size_bytes,
                "size": size_bytes,
            }),
        )
    };

    let resp = client.post(&endpoint).json(&body).send().await?;
    let status = resp.status();
    let txt = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(anyhow!("PS4 returned HTTP {status}: {txt}"));
    }
    let val: Value = serde_json::from_str(&txt).unwrap_or(json!({}));
    if val.get("success").and_then(|v| v.as_bool()) == Some(false)
        || val.get("status").and_then(|v| v.as_str()) == Some("fail")
    {
        return Err(anyhow!("{}", val.get("error").and_then(|v| v.as_str()).unwrap_or(&txt)));
    }
    let tid = val.get("task_id").or_else(|| val.get("taskId")).and_then(|v| v.as_i64());
    Ok((format!("{chosen}:{port}"), tid))
}

/// Binary DirectPackageInstaller payload injection (port 9090).
pub async fn send_via_payload(
    ps4_ip: &str,
    port: u16,
    pkg_url: &str,
    title: &str,
    content_id: &str,
    category: &str,
    size_bytes: u64,
    icon_bytes: Option<&[u8]>,
) -> Result<()> {
    let payload_path = find_tool_exe("ps4-pkg-installer.bin")
        .ok_or_else(|| anyhow!("tools/ps4-pkg-installer.bin not found"))?;
    let mut payload = tokio::fs::read(&payload_path).await?;
    let marker_off = payload
        .windows(PAYLOAD_MARKER.len())
        .position(|w| w == PAYLOAD_MARKER)
        .ok_or_else(|| anyhow!("Invalid payload marker"))?;

    let local_ip = local_lan_ip_for(ps4_ip);
    let listener = TcpListener::bind("0.0.0.0:0").await?;
    let cb_port = listener.local_addr()?.port();

    let octets: Vec<u8> = local_ip.split('.').filter_map(|p| p.parse().ok()).collect();
    if octets.len() != 4 {
        return Err(anyhow!("Invalid local IP: {local_ip}"));
    }
    payload[marker_off..marker_off + 4].copy_from_slice(&octets);
    payload[marker_off + 4..marker_off + 6].copy_from_slice(&cb_port.to_be_bytes());

    let mut inj = tokio::time::timeout(Duration::from_secs(5), TcpStream::connect(format!("{ps4_ip}:{port}"))).await??;
    inj.write_all(&payload).await?;
    inj.flush().await?;
    drop(inj);

    let (mut client, _) = tokio::time::timeout(Duration::from_secs(15), listener.accept()).await??;
    let _ = client.set_nodelay(true);

    let c_type = match category.to_ascii_lowercase().as_str() {
        c if c.contains("patch") || c.contains("update") => "PS4GP",
        c if c.contains("dlc") || c.contains("addcont") => "PS4AC",
        c if c.contains("theme") => "PS4SD",
        _ => "PS4GD",
    };

    let mut pkt = Vec::with_capacity(256 + icon_bytes.map(|b| b.len()).unwrap_or(0));
    pkt.extend_from_slice(&1u32.to_le_bytes());
    let push_s = |buf: &mut Vec<u8>, s: &str| {
        let b = s.as_bytes();
        buf.extend_from_slice(&(b.len() as u32).to_le_bytes());
        buf.extend_from_slice(b);
    };
    push_s(&mut pkt, pkg_url);
    push_s(&mut pkt, if title.is_empty() { "PS4 Application" } else { title });
    push_s(&mut pkt, if content_id.is_empty() { "IV0000-CUSA00000_00-0000000000000000" } else { content_id });
    push_s(&mut pkt, c_type);
    pkt.extend_from_slice(&size_bytes.to_le_bytes());
    let icon = icon_bytes.unwrap_or(&[]);
    pkt.extend_from_slice(&(icon.len() as u32).to_le_bytes());
    pkt.extend_from_slice(icon);

    client.write_all(&pkt).await?;
    client.flush().await?;
    Ok(())
}

/// Inject any custom .bin / .elf payload to PS4 BinLoader (port 9090).
pub async fn inject_custom_payload(ps4_ip: &str, port: u16, payload_path: &Path) -> Result<usize> {
    let data = tokio::fs::read(payload_path).await?;
    let mut sock = tokio::time::timeout(Duration::from_secs(6), TcpStream::connect(format!("{ps4_ip}:{port}"))).await??;
    sock.write_all(&data).await?;
    sock.flush().await?;
    Ok(data.len())
}

pub async fn fetch_system_snapshot(ip: &str) -> Result<Value> {
    let info = probe_console(ip).await;
    let client = http_client(4);
    let port = if info.storm_active { 12813 } else if info.pkgflow_active { 12801 } else if info.rpi_active { 12800 } else {
        return Err(anyhow!("No HTTP companion service reachable on {ip}"));
    };
    let sys = client.get(format!("http://{ip}:{port}/system/info")).send().await?.json::<Value>().await.unwrap_or(json!({}));
    let stor = client.get(format!("http://{ip}:{port}/storage")).send().await?.json::<Value>().await.unwrap_or(json!({}));
    Ok(json!({
        "online": true,
        "port": port,
        "info": info,
        "system": sys,
        "storage": stor,
    }))
}

pub async fn fetch_installed_apps(ip: &str) -> Result<Value> {
    let info = probe_console(ip).await;
    let client = http_client(6);
    let port = if info.storm_active { 12813 } else if info.pkgflow_active { 12801 } else if info.rpi_active { 12800 } else {
        return Err(anyhow!("PS4 companion port offline"));
    };
    let resp = client.get(format!("http://{ip}:{port}/apps/list")).send().await?;
    Ok(resp.json::<Value>().await?)
}

pub async fn fetch_app_details(ip: &str, title_id: &str) -> Result<Value> {
    let info = probe_console(ip).await;
    let client = http_client(5);
    let port = if info.storm_active { 12813 } else { 12801 };
    let resp = client.get(format!("http://{ip}:{port}/apps/title/{title_id}")).send().await?;
    Ok(resp.json::<Value>().await?)
}

pub async fn remove_component(ip: &str, title_id: &str, kind: &str, component_id: &str) -> Result<Value> {
    let info = probe_console(ip).await;
    let client = http_client(8);
    let port = if info.storm_active { 12813 } else if info.pkgflow_active { 12801 } else { 12800 };
    let body = json!({
        "requestId": format!("rm-{}", rand::random::<u32>()),
        "titleId": title_id,
        "title_id": title_id,
        "kind": kind,
        "componentId": component_id,
        "content_id": component_id,
    });
    let resp = client.post(format!("http://{ip}:{port}/apps/remove")).json(&body).send().await?;
    Ok(resp.json::<Value>().await?)
}

pub async fn task_action(ip: &str, port: u16, action: &str, task_id: i64) -> Result<Value> {
    let path = match action {
        "pause" => "/api/task/pause",
        "resume" => "/api/task/resume",
        "stop" => "/api/task/stop",
        "cancel" => "/api/task/cancel",
        _ => "/api/tasks",
    };
    let client = http_client(5);
    let resp = client.post(format!("http://{ip}:{port}{path}")).json(&json!({ "task_id": task_id })).send().await?;
    Ok(resp.json::<Value>().await?)
}

pub async fn fetch_remote_tasks(ip: &str, port: u16) -> Result<Value> {
    let client = http_client(4);
    let resp = client.get(format!("http://{ip}:{port}/api/tasks")).send().await?;
    Ok(resp.json::<Value>().await?)
}

#[allow(dead_code)]
async fn _unused(_r: &mut TcpStream) {
    let mut b = [0u8; 1];
    let _ = _r.read(&mut b).await;
}
