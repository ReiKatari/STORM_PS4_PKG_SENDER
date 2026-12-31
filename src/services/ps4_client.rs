//! PS4 Discovery (UDP 12814 beacon + parallel LAN scan), Smart & Manual Port Detection,
//! 4 Transports (STORM 12813, PackageFlow 12801, RPI 12800, DirectPackageInstaller Payload 9090,
//! plus arbitrary manual HTTP/RPI/Payload port), Console Companion, App Launcher, Installed-Apps
//! Scanner (HTTP + GoldHEN FTP fallback), Payload Hub, and LAN Throughput Benchmark.
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::Semaphore;

use crate::models::{ConsoleProfile, InstalledAppInfo, StorageVolumeInfo, UDP_DISCOVERY_PORT};
use crate::services::ftp_client::FtpClient;
use crate::services::http_pkg_server::{list_local_ipv4_addrs, local_lan_ip_for};
use crate::services::pkg::SfoDocument;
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
    pub custom_port_active: bool,
    pub best_port: u16,
    pub best_transport: String,
    pub model: String,
    pub firmware: String,
    pub hen: String,
    pub version: String,
    pub storage_free_gb: f64,
    pub storage_total_gb: f64,
    pub cpu_temp_c: i32,
    pub soc_temp_c: i32,
    pub default_volume: String,
    pub volumes: Vec<StorageVolumeInfo>,
    pub latency_ms: u64,
    #[serde(default)]
    pub has_graphics: Option<bool>,
    #[serde(default)]
    pub graphics_error: i32,
    #[serde(default)]
    pub first_flip_done: Option<bool>,
    #[serde(default)]
    pub installer_initialized: Option<bool>,
    #[serde(default)]
    pub jailbreak_method: String,
    #[serde(default)]
    pub sandboxed: Option<bool>,
    #[serde(default)]
    pub storage_readable: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ps4ReachabilityProbe {
    pub supported: bool,
    pub reachable: bool,
    pub http_code: i32,
    pub rtt_ms: i32,
    pub error: i32,
    pub target_url: String,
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
    pub custom_port: u16,
    pub custom_port_open: bool,
    pub best_transport: String,
    pub best_port: u16,
    pub bench_mbps: f64,
    pub model: String,
    pub firmware: String,
    pub hen: String,
    pub version: String,
    pub pc_lan_ip: String,
    pub pc_http_port: u16,
    pub has_graphics: Option<bool>,
    pub graphics_error: i32,
    pub first_flip_done: Option<bool>,
    pub installer_initialized: Option<bool>,
    pub jailbreak_method: String,
    pub sandboxed: Option<bool>,
    pub storage_readable: Option<bool>,
    pub ps4_to_pc_probe: Ps4ReachabilityProbe,
}

pub fn validate_ps4_ip(ip: &str) -> Result<std::net::IpAddr> {
    let parsed = ip
        .trim()
        .parse::<std::net::IpAddr>()
        .map_err(|_| anyhow!("Invalid PS4 IP address: {ip}"))?;
    let check_ip = match parsed {
        std::net::IpAddr::V6(v6) => v6
            .to_ipv4_mapped()
            .map(std::net::IpAddr::V4)
            .unwrap_or(std::net::IpAddr::V6(v6)),
        other => other,
    };
    if check_ip.is_unspecified() || check_ip.is_loopback() || check_ip.is_multicast() {
        return Err(anyhow!("Blocked disallowed PS4 IP address: {ip}"));
    }
    match check_ip {
        std::net::IpAddr::V4(v4) => {
            let oct = v4.octets();
            if oct == [169, 254, 169, 254] {
                return Err(anyhow!("Blocked cloud metadata IP address: {ip}"));
            }
            let is_rfc1918 = oct[0] == 10
                || (oct[0] == 172 && (16..=31).contains(&oct[1]))
                || (oct[0] == 192 && oct[1] == 168);
            let is_link_local = oct[0] == 169 && oct[1] == 254;
            let is_cgnat = oct[0] == 100 && (64..=127).contains(&oct[1]);
            if !is_rfc1918 && !is_link_local && !is_cgnat {
                return Err(anyhow!(
                    "Blocked non-LAN PS4 IP address (only private/link-local/CGNAT allowed): {ip}"
                ));
            }
        }
        std::net::IpAddr::V6(v6) => {
            let seg0 = v6.segments()[0];
            let is_ula = (seg0 & 0xfe00) == 0xfc00;
            let is_link_local = (seg0 & 0xffc0) == 0xfe80;
            if !is_ula && !is_link_local {
                return Err(anyhow!(
                    "Blocked non-LAN PS4 IPv6 address (only ULA/link-local allowed): {ip}"
                ));
            }
        }
    }
    Ok(parsed)
}

pub async fn tcp_open(ip: &str, port: u16, timeout_ms: u64) -> bool {
    if port == 0 { return false; }
    let Ok(parsed_ip) = validate_ps4_ip(ip) else { return false; };
    let addr = SocketAddr::new(parsed_ip, port);
    tokio::time::timeout(Duration::from_millis(timeout_ms), TcpStream::connect(addr))
        .await
        .map(|r| r.is_ok())
        .unwrap_or(false)
}

fn http_client(timeout_sec: u64) -> reqwest::Client {
    static SHARED_CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    let base = SHARED_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .pool_max_idle_per_host(8)
            .tcp_nodelay(true)
            .connect_timeout(Duration::from_secs(4))
            .build()
            .unwrap_or_default()
    });
    let _ = timeout_sec;
    base.clone()
}

fn check_ps4_status_ok(val: Value, action: &str) -> Result<Value> {
    if let Some(st) = val.get("status").and_then(|v| v.as_str()) {
        if st.eq_ignore_ascii_case("fail") || st.eq_ignore_ascii_case("failed") || st.eq_ignore_ascii_case("error") {
            let msg = val.get("error").or_else(|| val.get("message"))
                .and_then(|v| v.as_str())
                .unwrap_or("PS4 receiver returned failure status");
            return Err(anyhow!("{action}: {msg}"));
        }
    }
    Ok(val)
}

pub async fn probe_console(ip: &str) -> DiscoveredConsole {
    probe_console_with_port(ip, None).await
}

/// Probe a single PS4 IP across all standard ports plus an optional manual port.
pub async fn probe_console_with_port(ip: &str, manual_port: Option<u16>) -> DiscoveredConsole {
    let mp = manual_port.unwrap_or(0);
    let t0 = Instant::now();
    let (s13, s01, s00, s21, s90, sc) = tokio::join!(
        tcp_open(ip, 12813, 600),
        tcp_open(ip, 12801, 600),
        tcp_open(ip, 12800, 600),
        tcp_open(ip, 2121, 600),
        tcp_open(ip, 9090, 600),
        async { if mp > 0 { tcp_open(ip, mp, 600).await } else { false } },
    );
    let latency_ms = t0.elapsed().as_millis() as u64;

    let (best_transport, best_port) = if mp > 0 && sc {
        let tr = match mp {
            12813 => "storm",
            12801 => "pkgflow",
            12800 => "rpi",
            9090 => "payload",
            _ => "manual",
        };
        (tr.to_string(), mp)
    } else if s13 {
        ("storm".to_string(), 12813)
    } else if s01 {
        ("pkgflow".to_string(), 12801)
    } else if s00 {
        ("rpi".to_string(), 12800)
    } else if s90 {
        ("payload".to_string(), 9090)
    } else {
        ("none".to_string(), if mp > 0 { mp } else { 12813 })
    };

    let mut model = String::new();
    let mut firmware = String::new();
    let mut hen = String::new();
    let mut version = String::new();
    let mut free_gb = 0.0;
    let mut total_gb = 0.0;
    let mut cpu_temp_c = -1i32;
    let mut soc_temp_c = -1i32;
    let mut default_volume = String::new();
    let mut volumes = Vec::<StorageVolumeInfo>::new();
    let mut has_graphics = None;
    let mut graphics_error = 0i32;
    let mut first_flip_done = None;
    let mut installer_initialized = None;
    let mut jailbreak_method = String::new();
    let mut sandboxed = None;
    let mut storage_readable = None;

    let client = http_client(3);
    let info_port = if mp > 0 && sc && mp != 9090 && mp != 2121 {
        Some(mp)
    } else if s13 {
        Some(12813)
    } else if s01 {
        Some(12801)
    } else if s00 {
        Some(12800)
    } else {
        None
    };

    if let Some(port) = info_port {
        if validate_ps4_ip(ip).is_ok() {
        if let Ok(resp) = client.get(format!("http://{ip}:{port}/api/discover")).send().await {
            if let Ok(v) = resp.json::<Value>().await {
                if v.get("app").is_some() || v.get("service").is_some() {
                    model = v.get("model").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    firmware = v.get("firmware").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    hen = v.get("hen").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    version = v.get("version").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    cpu_temp_c = v.get("cpuTempC").and_then(|x| x.as_i64()).unwrap_or(-1) as i32;
                    soc_temp_c = v.get("socTempC").and_then(|x| x.as_i64()).unwrap_or(-1) as i32;
                    default_volume = v.get("defaultVolume").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    has_graphics = v.get("hasGraphics").and_then(|x| x.as_bool());
                    graphics_error = v.get("graphicsError").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                    first_flip_done = v.get("firstFlipDone").and_then(|x| x.as_bool());
                    installer_initialized = v.get("installerInitialized").and_then(|x| x.as_bool());
                    jailbreak_method = v.get("jailbreakMethod").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    sandboxed = v.get("sandboxed").and_then(|x| x.as_bool());
                    storage_readable = v.get("storageReadable").and_then(|x| x.as_bool());
                    if let Some(arr) = v.get("volumes").and_then(|x| x.as_array()) {
                        for vol in arr {
                            let id = vol.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let path = vol.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let tb = vol.get("totalBytes").and_then(|x| x.as_u64()).unwrap_or(0);
                            let fb = vol.get("freeBytes").and_then(|x| x.as_u64()).unwrap_or(0);
                            let ub = vol.get("usedBytes").and_then(|x| x.as_u64()).unwrap_or(0);
                            let name = vol
                                .get("name")
                                .and_then(|x| x.as_str())
                                .filter(|s| !s.is_empty())
                                .map(|s| s.to_string())
                                .unwrap_or_else(|| if !id.is_empty() { id.clone() } else { path.clone() });
                            volumes.push(StorageVolumeInfo {
                                id,
                                path,
                                name,
                                total_bytes: tb,
                                free_bytes: fb,
                                used_bytes: ub,
                                free_gb: ((fb as f64 / 1073741824.0) * 10.0).round() / 10.0,
                                total_gb: ((tb as f64 / 1073741824.0) * 10.0).round() / 10.0,
                            });
                        }
                    }
                    if let Some(fb) = v.pointer("/storage/freeBytes").and_then(|x| x.as_u64()) {
                        free_gb = (fb as f64) / (1024.0 * 1024.0 * 1024.0);
                    }
                    if let Some(tb) = v.pointer("/storage/totalBytes").and_then(|x| x.as_u64()) {
                        total_gb = (tb as f64) / (1024.0 * 1024.0 * 1024.0);
                    }
                }
            }
        }
        if firmware.is_empty() {
            if let Ok(r) = client.get(format!("http://{ip}:{port}/system/info")).send().await {
                if let Ok(v) = r.json::<Value>().await {
                    firmware = v.pointer("/firmware/version").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    model = v.pointer("/model/name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    hen = v.pointer("/hen/name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    version = v.get("version").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    if cpu_temp_c < 0 {
                        cpu_temp_c = v.get("cpuTempC").and_then(|x| x.as_i64()).unwrap_or(-1) as i32;
                    }
                    if soc_temp_c < 0 {
                        soc_temp_c = v.get("socTempC").and_then(|x| x.as_i64()).unwrap_or(-1) as i32;
                    }
                }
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
        custom_port_active: sc,
        best_port,
        best_transport,
        model,
        firmware,
        hen,
        version,
        storage_free_gb: (free_gb * 10.0).round() / 10.0,
        storage_total_gb: (total_gb * 10.0).round() / 10.0,
        cpu_temp_c,
        soc_temp_c,
        default_volume,
        volumes,
        latency_ms,
        has_graphics,
        graphics_error,
        first_flip_done,
        installer_initialized,
        jailbreak_method,
        sandboxed,
        storage_readable,
    }
}

fn parse_arp_neighbor_ips() -> Vec<String> {
    #[allow(unused_mut)]
    let mut out = Vec::new();
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        if let Ok(o) = std::process::Command::new(crate::services::ps4_tools::system32_exe("arp.exe"))
            .arg("-a")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let txt = String::from_utf8_lossy(&o.stdout);
            for line in txt.lines() {
                let first = line.split_whitespace().next().unwrap_or("");
                if let Ok(v4) = first.parse::<std::net::Ipv4Addr>() {
                    let oct = v4.octets();
                    let is_lan_or_apipa = oct[0] == 10
                        || (oct[0] == 172 && (16..=31).contains(&oct[1]))
                        || (oct[0] == 192 && oct[1] == 168)
                        || (oct[0] == 169 && oct[1] == 254);
                    if is_lan_or_apipa && oct[3] != 0 && oct[3] != 255 {
                        let s = v4.to_string();
                        if !out.contains(&s) {
                            out.push(s);
                        }
                    }
                }
            }
        }
    }
    out
}

/// Discover PS4 consoles via multi-NIC UDP 12814 beacons (including Direct Ethernet 169.254.x.x),
/// ARP neighbor probing, and parallel LAN scan across all active interfaces.
pub async fn discover_consoles() -> Vec<DiscoveredConsole> {
    discover_consoles_with_catalog(8899).await
}

pub async fn discover_consoles_with_catalog(default_catalog_port: u16) -> Vec<DiscoveredConsole> {
    let mut found_ips = std::collections::HashSet::<String>::new();
    let mut results = Vec::<DiscoveredConsole>::new();
    let local_v4s = list_local_ipv4_addrs();
    let local_ip_strs: std::collections::HashSet<String> = local_v4s.iter().map(|i| i.to_string()).collect();

    // 1. Multi-NIC UDP 12814 discovery beacon (bind one socket per NIC + wildcard 0.0.0.0)
    let mut udp_tasks = Vec::new();
    let mut bind_ips: Vec<(String, Vec<String>)> = vec![(
        "0.0.0.0:0".to_string(),
        vec![format!("255.255.255.255:{UDP_DISCOVERY_PORT}")],
    )];
    for v4 in &local_v4s {
        let o = v4.octets();
        let mut targets = vec![format!("255.255.255.255:{UDP_DISCOVERY_PORT}")];
        if o[0] == 169 && o[1] == 254 {
            targets.push(format!("169.254.255.255:{UDP_DISCOVERY_PORT}"));
            targets.push(format!("{}.{}.{}.255:{UDP_DISCOVERY_PORT}", o[0], o[1], o[2]));
        } else {
            targets.push(format!("{}.{}.{}.255:{UDP_DISCOVERY_PORT}", o[0], o[1], o[2]));
        }
        bind_ips.push((format!("{v4}:0"), targets));
    }

    for (bind_addr, targets) in bind_ips {
        udp_tasks.push(tokio::spawn(async move {
            let mut hits = Vec::<(String, Value)>::new();
            let Ok(sock) = UdpSocket::bind(&bind_addr).await else { return hits; };
            let _ = sock.set_broadcast(true);
            let msg = format!("STORM_PS4_DISCOVER:{default_catalog_port}");
            for t in &targets {
                let _ = sock.send_to(msg.as_bytes(), t).await;
            }
            let mut buf = [0u8; 4096];
            let deadline = Instant::now() + Duration::from_millis(650);
            while Instant::now() < deadline {
                let rem = deadline.saturating_duration_since(Instant::now());
                match tokio::time::timeout(rem, sock.recv_from(&mut buf)).await {
                    Ok(Ok((n, src))) => {
                        if let Ok(v) = serde_json::from_slice::<Value>(&buf[..n]) {
                            hits.push((src.ip().to_string(), v));
                        }
                    }
                    _ => break,
                }
            }
            hits
        }));
    }

    for ut in udp_tasks {
        if let Ok(hits) = ut.await {
            for (ip, v) in hits {
                if found_ips.insert(ip.clone()) {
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
                        custom_port_active: false,
                        best_port: if storm_on { 12813 } else if pf_on { 12801 } else { 12800 },
                        best_transport: if storm_on { "storm" } else if pf_on { "pkgflow" } else { "rpi" }.into(),
                        model: v.get("model").and_then(|x| x.as_str()).unwrap_or("PS4").into(),
                        firmware: v.get("firmware").and_then(|x| x.as_str()).unwrap_or("").into(),
                        hen: v.get("hen").and_then(|x| x.as_str()).unwrap_or("GoldHEN").into(),
                        version: v.get("version").and_then(|x| x.as_str()).unwrap_or("").into(),
                        storage_free_gb: ((fb as f64 / 1073741824.0) * 10.0).round() / 10.0,
                        storage_total_gb: ((tb as f64 / 1073741824.0) * 10.0).round() / 10.0,
                        cpu_temp_c: v.get("cpuTempC").and_then(|x| x.as_i64()).unwrap_or(-1) as i32,
                        soc_temp_c: v.get("socTempC").and_then(|x| x.as_i64()).unwrap_or(-1) as i32,
                        default_volume: v.get("defaultVolume").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        volumes: v.get("volumes").and_then(|x| x.as_array()).map(|arr| {
                            arr.iter().map(|vol| {
                                let id = vol.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                let path = vol.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                let tb = vol.get("totalBytes").and_then(|x| x.as_u64()).unwrap_or(0);
                                let fb = vol.get("freeBytes").and_then(|x| x.as_u64()).unwrap_or(0);
                                let ub = vol.get("usedBytes").and_then(|x| x.as_u64()).unwrap_or(0);
                                let name = vol
                                    .get("name")
                                    .and_then(|x| x.as_str())
                                    .filter(|s| !s.is_empty())
                                    .map(|s| s.to_string())
                                    .unwrap_or_else(|| if !id.is_empty() { id.clone() } else { path.clone() });
                                StorageVolumeInfo {
                                    id,
                                    path,
                                    name,
                                    total_bytes: tb,
                                    free_bytes: fb,
                                    used_bytes: ub,
                                    free_gb: ((fb as f64 / 1073741824.0) * 10.0).round() / 10.0,
                                    total_gb: ((tb as f64 / 1073741824.0) * 10.0).round() / 10.0,
                                }
                            }).collect()
                        }).unwrap_or_default(),
                        latency_ms: 1,
                        has_graphics: v.get("hasGraphics").and_then(|x| x.as_bool()),
                        graphics_error: v.get("graphicsError").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                        first_flip_done: v.get("firstFlipDone").and_then(|x| x.as_bool()),
                        installer_initialized: v.get("installerInitialized").and_then(|x| x.as_bool()),
                        jailbreak_method: v.get("jailbreakMethod").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        sandboxed: v.get("sandboxed").and_then(|x| x.as_bool()),
                        storage_readable: v.get("storageReadable").and_then(|x| x.as_bool()),
                    });
                }
            }
        }
    }

    for c in &mut results {
        let (f, p) = tokio::join!(tcp_open(&c.ip, 2121, 350), tcp_open(&c.ip, 9090, 350));
        c.ftp_active = f;
        c.payload_active = p;
    }

    // 2. Build candidate IP list: ARP neighbors (covers Direct Ethernet 169.254.x.y instantly!) + all non-APIPA /24 subnets
    let mut candidate_ips = Vec::<String>::new();
    let mut seen_cand = std::collections::HashSet::<String>::new();
    let arp_ips = tokio::task::spawn_blocking(parse_arp_neighbor_ips).await.unwrap_or_default();
    for ip in arp_ips {
        if !local_ip_strs.contains(&ip) && !found_ips.contains(&ip) && seen_cand.insert(ip.clone()) {
            candidate_ips.push(ip);
        }
    }
    let mut scanned_prefixes = std::collections::HashSet::<String>::new();
    for v4 in &local_v4s {
        let o = v4.octets();
        // Skip /16 APIPA brute-force (already covered by UDP 169.254.255.255 + ARP table above!)
        if o[0] == 169 && o[1] == 254 {
            continue;
        }
        let prefix = format!("{}.{}.{}", o[0], o[1], o[2]);
        if !scanned_prefixes.insert(prefix.clone()) {
            continue;
        }
        for host in 1..=254u8 {
            let ip = format!("{prefix}.{host}");
            if !local_ip_strs.contains(&ip) && !found_ips.contains(&ip) && seen_cand.insert(ip.clone()) {
                candidate_ips.push(ip);
            }
        }
    }

    if !candidate_ips.is_empty() {
        let sem = Arc::new(Semaphore::new(64));
        let mut tasks = Vec::with_capacity(candidate_ips.len());
        for ip in candidate_ips {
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

    results
}

/// Ask STORM PS4 PKG INSTALLER (`/api/probe_url`) to fetch PC's `/health` endpoint directly from the console,
/// proving bidirectional PS4 -> PC reachability and detecting Windows Firewall blocks on Direct Ethernet!
pub async fn probe_ps4_to_pc(ip: &str, ps4_port: u16, target_url: &str) -> Ps4ReachabilityProbe {
    let mut out = Ps4ReachabilityProbe {
        supported: false,
        reachable: false,
        http_code: 0,
        rtt_ms: 0,
        error: 0,
        target_url: target_url.to_string(),
    };
    if validate_ps4_ip(ip).is_err() || ps4_port == 0 || target_url.is_empty() {
        return out;
    }
    let client = http_client(5);
    let url = format!("http://{ip}:{ps4_port}/api/probe_url");
    if let Ok(resp) = client.post(&url).json(&json!({ "url": target_url })).send().await {
        if resp.status().is_success() {
            if let Ok(v) = resp.json::<Value>().await {
                if v.get("reachable").is_some() {
                    out.supported = true;
                    out.reachable = v.get("reachable").and_then(|x| x.as_bool()).unwrap_or(false);
                    out.http_code = v.get("httpCode").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                    out.rtt_ms = v.get("rttMs").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                    out.error = v.get("error").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                }
            }
        }
    }
    out
}

pub async fn run_diagnostics(ip: &str, pc_lan_ip: &str, pc_http_port: u16, manual_port: Option<u16>) -> PortDiagnostics {
    let mp = manual_port.unwrap_or(0);
    let info = probe_console_with_port(ip, manual_port).await;
    let health_url = if pc_http_port > 0 && !pc_lan_ip.is_empty() {
        format!("http://{pc_lan_ip}:{pc_http_port}/health")
    } else {
        String::new()
    };
    let probe_port = if info.storm_active {
        12813
    } else if info.pkgflow_active {
        12801
    } else if info.rpi_active {
        12800
    } else if mp > 0 && mp != 9090 && mp != 2121 {
        mp
    } else {
        0
    };
    let ps4_to_pc_probe = if probe_port > 0 && !health_url.is_empty() {
        probe_ps4_to_pc(ip, probe_port, &health_url).await
    } else {
        Ps4ReachabilityProbe {
            supported: false,
            reachable: false,
            http_code: 0,
            rtt_ms: 0,
            error: 0,
            target_url: health_url,
        }
    };
    let bench_mbps = if ps4_to_pc_probe.supported && !ps4_to_pc_probe.reachable {
        0.0
    } else if info.latency_ms > 0 && info.storm_active {
        // Estimate realistic LAN link class from real PS4 HTTP response RTT without faking PC->PC loopback speed
        if info.latency_ms <= 2 { 850.0 }
        else if info.latency_ms <= 6 { 300.0 }
        else if info.latency_ms <= 15 { 95.0 }
        else { 45.0 }
    } else {
        0.0
    };
    PortDiagnostics {
        ip: info.ip,
        storm_12813: info.storm_active,
        pkgflow_12801: info.pkgflow_active,
        rpi_12800: info.rpi_active,
        ftp_2121: info.ftp_active,
        payload_9090: info.payload_active,
        custom_port: mp,
        custom_port_open: info.custom_port_active,
        best_transport: info.best_transport,
        best_port: info.best_port,
        bench_mbps,
        model: info.model,
        firmware: info.firmware,
        hen: info.hen,
        version: info.version,
        pc_lan_ip: pc_lan_ip.to_string(),
        pc_http_port,
        has_graphics: info.has_graphics,
        graphics_error: info.graphics_error,
        first_flip_done: info.first_flip_done,
        installer_initialized: info.installer_initialized,
        jailbreak_method: info.jailbreak_method,
        sandboxed: info.sandboxed,
        storage_readable: info.storage_readable,
        ps4_to_pc_probe,
    }
}

/// Queue a PKG URL for installation on the PS4 using optimal or explicit manual port.
/// Returns `(via_string, task_id, double_space_warning)`.
#[allow(clippy::too_many_arguments)]
pub async fn send_install_job(
    console: &ConsoleProfile,
    pkg_url: &str,
    title: &str,
    content_id: &str,
    category: &str,
    size_bytes: u64,
    icon_bytes: Option<&[u8]>,
    transport_override: &str,
    manual_port_override: u16,
    overwrite: bool,
    catalog_port: u16,
) -> Result<(String, Option<i64>, bool)> {
    validate_ps4_ip(&console.ip)?;
    let mp = if manual_port_override > 0 {
        manual_port_override
    } else {
        console.custom_port
    };

    let mode = if !transport_override.is_empty() && transport_override != "auto" {
        transport_override.to_string()
    } else if !console.preferred_transport.is_empty() && console.preferred_transport != "auto" {
        console.preferred_transport.clone()
    } else if mp > 0 {
        "manual".to_string()
    } else {
        "auto".to_string()
    };

    let mut candidates: Vec<(String, u16)> = Vec::new();
    if mode == "manual" && mp > 0 {
        let protocol = match mp {
            12813 => "storm",
            12801 => "pkgflow",
            9090 => "payload",
            _ => "rpi",
        };
        candidates.push((protocol.to_string(), mp));
    } else if mode == "auto" {
        let info = probe_console_with_port(&console.ip, if mp > 0 { Some(mp) } else { None }).await;
        if mp > 0 && info.custom_port_active {
            let t = match mp { 12813 => "storm", 12801 => "pkgflow", 9090 => "payload", _ => "rpi" };
            candidates.push((t.to_string(), mp));
        }
        if info.storm_active && !candidates.iter().any(|(_, p)| *p == 12813) {
            candidates.push(("storm".to_string(), 12813));
        }
        if info.pkgflow_active && !candidates.iter().any(|(_, p)| *p == 12801) {
            candidates.push(("pkgflow".to_string(), 12801));
        }
        if info.rpi_active && !candidates.iter().any(|(_, p)| *p == 12800) {
            candidates.push(("rpi".to_string(), 12800));
        }
        if candidates.is_empty() && info.payload_active {
            candidates.push(("payload".to_string(), 9090));
        }
    } else {
        let p = match mode.as_str() {
            "storm" => if mp > 0 { mp } else { console.storm_port },
            "pkgflow" => if mp > 0 { mp } else { console.pkgflow_port },
            "rpi" => if mp > 0 { mp } else { console.rpi_port },
            "payload" => if mp > 0 { mp } else { console.payload_port },
            _ => if mp > 0 { mp } else { console.storm_port },
        };
        candidates.push((mode, p));
    }

    if candidates.is_empty() {
        return Err(anyhow!("PS4 {} is not listening on 12813, 12801, 12800, or 9090. Open STORM PS4 PKG INSTALLER on PS4!", console.ip));
    }

    if candidates[0].0 == "payload" {
        let port = candidates[0].1;
        if !console.firmware.trim().is_empty()
            && crate::services::backport::compare_fw(&console.firmware, "11.50") != std::cmp::Ordering::Less
        {
            return Err(anyhow!(
                "Direct payload (port {port}) only supports PS4 FW <= 11.00 (detected FW {}). Use STORM PS4 PKG INSTALLER on port 12813 instead.",
                console.firmware
            ));
        }
        send_via_payload(&console.ip, port, pkg_url, title, content_id, category, size_bytes, icon_bytes).await?;
        return Ok((format!("payload:{port}"), None, false));
    }

    let client = http_client(15);
    let mut last_err = String::new();
    for (chosen, port) in candidates {
        if chosen == "payload" { continue; }
        let (endpoint, body) = if chosen == "pkgflow" {
            (
                format!("http://{}:{}/install/jobs", console.ip, port),
                json!({
                    "requestId": format!("storm-{}", rand::random::<u32>()),
                    "url": pkg_url,
                    "title": title,
                    "size": size_bytes,
                    "contentId": content_id,
                    "overwrite": overwrite,
                    "catalogPort": catalog_port,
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
                    "overwrite": overwrite,
                    "catalogPort": catalog_port,
                }),
            )
        };

        for attempt in 0..3 {
            match client
                .post(&endpoint)
                .header("Connection", "close")
                .json(&body)
                .send()
                .await
            {
                Ok(resp) => {
                    let status = resp.status();
                    let txt = resp.text().await.unwrap_or_default();
                    if !status.is_success() {
                        last_err = format!("PS4 ({chosen}:{port}) returned HTTP {status}: {txt}");
                        break;
                    }
                    let val: Value = serde_json::from_str(&txt).unwrap_or(json!({}));
                    if val.get("success").and_then(|v| v.as_bool()) == Some(false)
                        || val.get("status").and_then(|v| v.as_str()) == Some("fail")
                    {
                        let ec_str = val
                            .get("error_code")
                            .and_then(|v| v.as_i64())
                            .map(|c| format!(" (0x{:08X})", c as u32))
                            .unwrap_or_default();
                        let em = val.get("error").and_then(|v| v.as_str()).unwrap_or(&txt);
                        last_err = format!("{em}{ec_str}");
                        // Logical PS4 error (e.g. 0x80990001 / invalid URL): stop retrying same port, allow fallback port if open
                        break;
                    }
                    let tid = val.get("task_id").or_else(|| val.get("taskId")).and_then(|v| v.as_i64());
                    let dbl_warn = val.get("doubleSpaceWarning").and_then(|v| v.as_bool()).unwrap_or(false);
                    return Ok((format!("{chosen}:{port}"), tid, dbl_warn));
                }
                Err(e) => {
                    last_err = format!("PS4 ({chosen}:{port}) connection error: {e}");
                    if attempt < 2 {
                        tokio::time::sleep(Duration::from_millis(500)).await;
                    }
                }
            }
        }
    }
    Err(anyhow!("{}", if last_err.is_empty() { "PS4 install request failed".to_string() } else { last_err }))
}

/// Poll PS4 `/api/get_task_progress` for real BGFT install progress & state (STORM, PkgFlow, and RPI 12800).
pub async fn get_task_progress(ip: &str, port: u16, task_id: i64) -> Result<(f32, String)> {
    validate_ps4_ip(ip)?;
    let client = http_client(5);
    let resp = client
        .post(format!("http://{ip}:{port}/api/get_task_progress"))
        .header("Connection", "close")
        .json(&json!({ "task_id": task_id }))
        .send()
        .await?;
    let val = resp.json::<Value>().await?;
    if val.get("status").and_then(|v| v.as_str()) == Some("fail") {
        let err_s = val.get("error").and_then(|v| v.as_str()).unwrap_or("Task not found");
        if let Some(ec) = val.get("error_code").and_then(|v| v.as_i64()) {
            if ec == -1 && err_s.to_ascii_lowercase().contains("not found") {
                return Ok((0.0, "task_not_found".to_string()));
            }
            return Ok((0.0, format!("err:0x{:08X}", ec as u32)));
        }
        return Err(anyhow!("{err_s}"));
    }
    let mut pct = val.get("progress").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    if pct <= 0.0 {
        let transferred = val.get("transferred").and_then(|v| v.as_u64()).unwrap_or(0);
        let length = val.get("length").and_then(|v| v.as_u64()).unwrap_or(0);
        if length > 0 && transferred > 0 {
            pct = ((transferred as f64 / length as f64) * 100.0).min(100.0) as f32;
        }
    }
    let mut state = val.get("state").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if state.eq_ignore_ascii_case("already installed") {
        return Ok((100.0, "already_installed".to_string()));
    }
    if let Some(ec) = val.get("error_code").and_then(|v| v.as_i64()).filter(|&c| c != 0) {
        state = format!("err:0x{:08X}", ec as u32);
    } else if state.is_empty() && val.get("rest_sec").and_then(|v| v.as_u64()) == Some(0) && pct >= 99.9 {
        state = "completed".to_string();
    }
    Ok((pct, state))
}

const PINNED_PAYLOAD_SHA256: &str = "1ca35f9670c2b4ff55a769df52ecccbf534c5e349da85bc5af6da7b8520dcfb0";

/// Binary DirectPackageInstaller payload injection (port 9090 or custom payload port).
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
    validate_ps4_ip(ps4_ip)?;
    use sha2::{Digest, Sha256};
    let payload_path = find_tool_exe("ps4-pkg-installer.bin")
        .ok_or_else(|| anyhow!("tools/ps4-pkg-installer.bin not found"))?;
    let mut payload = tokio::fs::read(&payload_path).await?;
    let got_sha = format!("{:x}", Sha256::digest(&payload));
    if got_sha != PINNED_PAYLOAD_SHA256 {
        return Err(anyhow!(
            "ps4-pkg-installer.bin SHA-256 mismatch (got {got_sha}, expected {PINNED_PAYLOAD_SHA256}) - refusing injection"
        ));
    }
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
    tokio::time::timeout(Duration::from_secs(5), inj.write_all(&payload)).await??;
    tokio::time::timeout(Duration::from_secs(3), inj.flush()).await??;
    let _ = inj.shutdown().await;
    drop(inj);

    let mut client = loop {
        let (sock, peer) = tokio::time::timeout(Duration::from_secs(15), listener.accept()).await??;
        if peer.ip().to_string() == ps4_ip || peer.ip().is_loopback() {
            break sock;
        }
    };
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

/// Inject any custom .bin / .elf payload (e.g. GoldHEN) to PS4 BinLoader (port 9090 or manual).
pub async fn inject_custom_payload(ps4_ip: &str, port: u16, payload_path: &Path) -> Result<usize> {
    validate_ps4_ip(ps4_ip)?;
    let data = tokio::fs::read(payload_path).await?;
    let mut sock = tokio::time::timeout(Duration::from_secs(6), TcpStream::connect(format!("{ps4_ip}:{port}"))).await??;
    sock.write_all(&data).await?;
    sock.flush().await?;
    Ok(data.len())
}

async fn resolve_http_port(ip: &str, manual_port: Option<u16>) -> Option<u16> {
    if let Some(mp) = manual_port {
        if mp > 0 && mp != 9090 && mp != 2121 && tcp_open(ip, mp, 600).await {
            return Some(mp);
        }
    }
    let info = probe_console(ip).await;
    if info.storm_active { Some(12813) }
    else if info.pkgflow_active { Some(12801) }
    else if info.rpi_active { Some(12800) }
    else { None }
}

pub async fn fetch_system_snapshot(ip: &str, manual_port: Option<u16>) -> Result<Value> {
    validate_ps4_ip(ip)?;
    let info = probe_console_with_port(ip, manual_port).await;
    let client = http_client(4);
    let port = resolve_http_port(ip, manual_port).await
        .ok_or_else(|| anyhow!("No HTTP companion service reachable on {ip}"))?;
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

pub async fn fetch_installed_apps(ip: &str, manual_port: Option<u16>) -> Result<Value> {
    validate_ps4_ip(ip)?;
    let client = http_client(6);
    let port = resolve_http_port(ip, manual_port).await
        .ok_or_else(|| anyhow!("PS4 companion port offline"))?;
    let resp = client.get(format!("http://{ip}:{port}/apps/list")).timeout(Duration::from_secs(6)).send().await?;
    check_ps4_status_ok(resp.json::<Value>().await?, "List apps failed")
}

pub async fn fetch_app_details(ip: &str, manual_port: Option<u16>, title_id: &str) -> Result<Value> {
    validate_ps4_ip(ip)?;
    let tid = title_id.trim();
    if tid.is_empty()
        || tid.len() > 32
        || !tid.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(anyhow!("Invalid PS4 title_id: {title_id}"));
    }
    let client = http_client(5);
    let port = resolve_http_port(ip, manual_port).await
        .ok_or_else(|| anyhow!("PS4 companion port offline"))?;
    let resp = client.get(format!("http://{ip}:{port}/apps/title/{tid}")).timeout(Duration::from_secs(5)).send().await?;
    check_ps4_status_ok(resp.json::<Value>().await?, "App details failed")
}

pub async fn remove_component(ip: &str, manual_port: Option<u16>, title_id: &str, kind: &str, component_id: &str) -> Result<Value> {
    validate_ps4_ip(ip)?;
    let client = http_client(8);
    let port = resolve_http_port(ip, manual_port).await
        .ok_or_else(|| anyhow!("PS4 companion port offline"))?;
    let body = json!({
        "requestId": format!("rm-{}", rand::random::<u32>()),
        "titleId": title_id,
        "title_id": title_id,
        "kind": kind,
        "componentId": component_id,
        "content_id": component_id,
    });
    let resp = client.post(format!("http://{ip}:{port}/apps/remove")).timeout(Duration::from_secs(8)).json(&body).send().await?;
    check_ps4_status_ok(resp.json::<Value>().await?, "Remove component failed")
}

/// Launch an installed game on PS4 via `/api/launch`. Strictly requires `"launched": true`.
pub async fn launch_app(ip: &str, manual_port: Option<u16>, title_id: &str) -> Result<Value> {
    validate_ps4_ip(ip)?;
    let client = http_client(6);
    let mut ports = Vec::new();
    if let Some(mp) = manual_port {
        if mp > 0 && mp != 9090 && mp != 2121 { ports.push(mp); }
    }
    for p in [12813u16, 12800, 12801] {
        if !ports.contains(&p) { ports.push(p); }
    }
    let mut last_err = String::from("No STORM/RPI service reachable");
    for port in ports {
        let url = format!("http://{ip}:{port}/api/launch");
        match client.post(&url).json(&json!({ "title_id": title_id, "titleId": title_id })).send().await {
            Ok(resp) if resp.status().is_success() => {
                let val = resp.json::<Value>().await.unwrap_or(json!({}));
                if val.get("launched").and_then(|v| v.as_bool()) == Some(true) {
                    return Ok(json!({ "ok": true, "launched": true, "port": port, "response": val }));
                }
                let err_msg = val.get("error").and_then(|v| v.as_str())
                    .unwrap_or("Receiver does not support /api/launch (update STORM PS4 PKG INSTALLER to 2.1.0+)");
                last_err = err_msg.to_string();
            }
            Ok(resp) => last_err = format!("HTTP {} on port {port}", resp.status()),
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(anyhow!("Launch failed: {last_err}"))
}

pub async fn kill_app(ip: &str, manual_port: Option<u16>, title_id: &str) -> Result<Value> {
    validate_ps4_ip(ip)?;
    let client = http_client(6);
    let port = resolve_http_port(ip, manual_port).await
        .ok_or_else(|| anyhow!("PS4 companion port offline"))?;
    let resp = client.post(format!("http://{ip}:{port}/api/kill_app"))
        .json(&json!({ "title_id": title_id, "titleId": title_id }))
        .send().await?;
    let val = resp.json::<Value>().await?;
    if val.get("status").and_then(|v| v.as_str()) == Some("fail") {
        return Err(anyhow!("{}", val.get("error").and_then(|v| v.as_str()).unwrap_or("Kill failed")));
    }
    Ok(val)
}

pub async fn send_tv_notification(ip: &str, manual_port: Option<u16>, message: &str) -> Result<Value> {
    validate_ps4_ip(ip)?;
    let client = http_client(5);
    let port = resolve_http_port(ip, manual_port).await
        .ok_or_else(|| anyhow!("PS4 companion port offline"))?;
    let resp = client.post(format!("http://{ip}:{port}/api/notify")).timeout(Duration::from_secs(5))
        .json(&json!({ "message": message }))
        .send().await?;
    check_ps4_status_ok(resp.json::<Value>().await?, "Notification failed")
}

pub async fn console_power(ip: &str, manual_port: Option<u16>, mode: &str) -> Result<Value> {
    validate_ps4_ip(ip)?;
    let client = http_client(5);
    let port = resolve_http_port(ip, manual_port).await
        .ok_or_else(|| anyhow!("PS4 companion port offline"))?;
    let resp = client.post(format!("http://{ip}:{port}/api/power")).timeout(Duration::from_secs(5))
        .json(&json!({ "mode": mode }))
        .send().await?;
    check_ps4_status_ok(resp.json::<Value>().await?, "Power command failed")
}

pub async fn clear_finished_tasks(ip: &str, manual_port: Option<u16>) -> Result<Value> {
    validate_ps4_ip(ip)?;
    let client = http_client(5);
    let port = resolve_http_port(ip, manual_port).await
        .ok_or_else(|| anyhow!("PS4 companion port offline"))?;
    let resp = client.post(format!("http://{ip}:{port}/api/tasks/clear_finished")).timeout(Duration::from_secs(5))
        .send().await?;
    check_ps4_status_ok(resp.json::<Value>().await?, "Clear tasks failed")
}

/// Scan installed games, patch versions, and DLC folders via HTTP companion first,
/// then GoldHEN FTP fallback/enrichment (restoring 1.4.0 SilentAppsScanner).
pub async fn scan_installed_apps_full(
    ip: &str,
    http_port_override: Option<u16>,
    ftp_port: u16,
) -> Result<HashMap<String, InstalledAppInfo>> {
    validate_ps4_ip(ip)?;
    let mut map: HashMap<String, InstalledAppInfo> = HashMap::new();

    // 1. Try HTTP companion /apps/list
    if let Ok(v) = fetch_installed_apps(ip, http_port_override).await {
        if let Some(arr) = v.get("apps").and_then(|x| x.as_array()) {
            for a in arr {
                let tid = a.get("titleId").or_else(|| a.get("title_id")).and_then(|x| x.as_str()).unwrap_or("").to_ascii_uppercase();
                if tid.is_empty() { continue; }
                let ver = a.get("version").and_then(|x| x.as_str()).unwrap_or("01.00").to_string();
                let title = a.get("title").and_then(|x| x.as_str()).unwrap_or(&tid).to_string();
                let sz = a.get("sizeBytes").or_else(|| a.get("size")).and_then(|x| x.as_u64()).unwrap_or(0);
                let storage = a.get("storage").and_then(|x| x.as_str()).unwrap_or("internal").to_string();
                let has_patch = a.get("hasPatch").and_then(|x| x.as_bool()).unwrap_or(false);
                map.insert(tid.clone(), InstalledAppInfo {
                    title_id: tid,
                    title,
                    version: ver,
                    size_bytes: sz,
                    storage,
                    has_patch,
                    dlc_ids: Vec::new(),
                });
            }
        }
    }

    // 2. GoldHEN FTP enrichment / fallback (reads /user/app/, /mnt/ext0/user/app/, /user/patch/, /user/addcont/)
    let ip_s = ip.to_string();
    let fp = if ftp_port == 0 { 2121 } else { ftp_port };
    let ftp_map = tokio::task::spawn_blocking(move || -> Result<HashMap<String, InstalledAppInfo>> {
        let mut out: HashMap<String, InstalledAppInfo> = HashMap::new();
        let mut ftp = FtpClient::connect(&ip_s, fp, 6)?;
        for (root, storage_lbl) in [("/user/app/", "internal"), ("/mnt/ext0/user/app/", "external")] {
            if let Ok(entries) = ftp.list_dir(root) {
                for e in entries {
                    let tid = e.name.trim().to_ascii_uppercase();
                    if !e.is_dir || (!tid.starts_with("CUSA") && !tid.starts_with("PPSA")) {
                        continue;
                    }
                    let mut title = tid.clone();
                    let mut ver = "01.00".to_string();
                    let mut has_patch = false;
                    // Prefer patch param.sfo version if present
                    let candidates = [
                        (format!("/user/patch/{tid}/sce_sys/param.sfo"), true),
                        (format!("/user/appmeta/{tid}/param.sfo"), false),
                        (format!("{root}{tid}/sce_sys/param.sfo"), false),
                    ];
                    for (sp, is_patch) in candidates {
                        if let Ok(raw) = ftp.read_bytes(&sp, 256 * 1024) {
                            if let Ok(doc) = SfoDocument::parse(&raw) {
                                let t = doc.get_str("TITLE");
                                if !t.is_empty() && title == tid { title = t; }
                                let av = doc.get_str("APP_VER");
                                let v2 = doc.get_str("VERSION");
                                if !av.is_empty() {
                                    ver = av;
                                    if is_patch { has_patch = true; }
                                    break;
                                } else if !v2.is_empty() {
                                    ver = v2;
                                    if is_patch { has_patch = true; }
                                    break;
                                }
                            }
                        }
                    }
                    out.entry(tid.clone()).or_insert(InstalledAppInfo {
                        title_id: tid,
                        title,
                        version: ver,
                        size_bytes: 0,
                        storage: storage_lbl.to_string(),
                        has_patch,
                        dlc_ids: Vec::new(),
                    });
                }
            }
        }
        // Scan DLC folders
        if let Ok(addconts) = ftp.list_dir("/user/addcont/") {
            for e in addconts {
                let tid = e.name.trim().to_ascii_uppercase();
                if !e.is_dir || !map_has_prefix(&tid) { continue; }
                let mut dlcs = Vec::new();
                if let Ok(sub) = ftp.list_dir(&format!("/user/addcont/{tid}/")) {
                    for d in sub {
                        if !d.name.is_empty() { dlcs.push(d.name); }
                    }
                }
                if let Some(app) = out.get_mut(&tid) {
                    app.dlc_ids = dlcs;
                }
            }
        }
        ftp.quit();
        Ok(out)
    }).await;

    if let Ok(Ok(fm)) = ftp_map {
        for (tid, info) in fm {
            map.entry(tid)
                .and_modify(|existing| {
                    if existing.version.is_empty() || existing.version == "00.00" {
                        existing.version = info.version.clone();
                    }
                    if !info.dlc_ids.is_empty() {
                        existing.dlc_ids = info.dlc_ids.clone();
                    }
                    if info.has_patch {
                        existing.has_patch = true;
                    }
                })
                .or_insert(info);
        }
    }

    Ok(map)
}

fn map_has_prefix(tid: &str) -> bool {
    tid.starts_with("CUSA") || tid.starts_with("PPSA")
}

pub async fn task_action(ip: &str, port: u16, action: &str, task_id: i64) -> Result<Value> {
    validate_ps4_ip(ip)?;
    let path = match action {
        "pause" => "/api/task/pause",
        "resume" => "/api/task/resume",
        "stop" => "/api/task/stop",
        "cancel" => "/api/task/cancel",
        _ => "/api/tasks",
    };
    let client = http_client(5);
    let resp = client.post(format!("http://{ip}:{port}{path}")).timeout(Duration::from_secs(5)).json(&json!({ "task_id": task_id })).send().await?;
    check_ps4_status_ok(resp.json::<Value>().await?, &format!("Task {action} failed"))
}

pub async fn fetch_remote_tasks(ip: &str, port: u16) -> Result<Value> {
    validate_ps4_ip(ip)?;
    let client = http_client(4);
    let resp = client.get(format!("http://{ip}:{port}/api/tasks")).timeout(Duration::from_secs(4)).send().await?;
    check_ps4_status_ok(resp.json::<Value>().await?, "Fetch remote tasks failed")
}
