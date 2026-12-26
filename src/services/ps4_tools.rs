//! PS4 Hardware, Diagnostics, Scene Tools & Utilities:
//! - PS4 Error Code Decoder (`CE-*`, `NP-*`, `NW-*`, `0x8099xxxx`)
//! - Live Klog TCP Stream Client (Port 3232)
//! - PS4 Database Backup & Restore (`app.db`, `addcont.db`, `notification.db`, `savedata.db`)
//! - FPKGi JSON Feed Loader
//! - FTP Game/Patch/DLC Dump-to-PC
//! - PS4 Update-Blocker Checker & Dummy Installer
//! - Network Bottleneck Analyzer
//! - USB / exFAT Assistant (Windows removable drives)
//! - Optional PC Sleep helper after queue completion
use std::fs;
use std::io::{BufRead, BufReader};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::services::ftp_client::FtpClient;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ps4ErrorInfo {
    pub code: String,
    pub category: String,
    pub title: String,
    pub cause: String,
    pub fix: String,
}

pub fn decode_ps4_error(text_or_code: &str) -> Option<Ps4ErrorInfo> {
    let up = text_or_code.to_ascii_uppercase();
    let table: &[(&str, &str, &str, &str, &str)] = &[
        ("CE-36434-0", "PKG", "Update and base game mismatch", "Update PKG is not married to the installed Base FPKG (different passcode or keystone).", "Use Patch Remarry tool or install Base and Update from the same dump release."),
        ("CE-36244-9", "PKG", "Corrupted or truncated PKG", "Downloaded file is damaged or incomplete, or HTTP transfer was interrupted.", "Run Deep PKG Integrity Validator and re-download the package; prefer wired Gigabit LAN."),
        ("CE-34706-0", "FS", "Insufficient disk space or broken queue", "PS4 lacks 2x temporary space required by BGFT or filesystem is full.", "Free at least 2x the largest PKG size on /user or switch default storage to external HDD (/mnt/ext0)."),
        ("CE-34878-0", "APP", "Application crashed", "Game crashed due to incompatible patch, corrupt save, or conflicting GoldHEN plugin.", "Disable game plugins in plugins.ini, verify firmware backport compatibility, or restore clean save."),
        ("CE-33116-4", "SAVE", "Save data corrupted or keystone mismatch", "Save keystone or Account ID does not match the installed FPKG or active user.", "Restore matching keystone or resign the save using Apollo Save Tool via /data/apollo/."),
        ("CE-30391-6", "SYS", "CMOS battery or kernel clock error", "System clock mismatch or RTC failure (common on older consoles).", "Sync system clock manually or via GoldHEN NTP plugin."),
        ("CE-40852-9", "PKG", "Insufficient space or network stall", "Network interrupted or target volume out of space during BGFT download.", "Switch from Wi-Fi to Gigabit Ethernet and verify free space across /user and /mnt/ext0."),
        ("CE-30005-8", "HDD", "Storage read/write error", "Damaged sector or USB/HDD disconnect while installing or reading game.", "Check external drive cable/health or rebuild database in Safe Mode."),
        ("CE-35659-8", "PKG", "Cannot start installation", "Invalid PKG entry or missing entitlement/base game.", "Verify Base game is installed first and check PKG integrity."),
        ("CE-37700-7", "FW", "System software too old", "Package requires a higher PS4 firmware version than currently running.", "Run the Backport tool targeting your current PS4 firmware (5.05-14.05)."),
        ("NW-31201-7", "NET", "Cannot connect to server", "PS4 cannot reach PC HTTP server IP/port (firewall or wrong subnet).", "Verify Windows Firewall allows ports 12800-12820 TCP and 12814 UDP and PC/PS4 share one LAN."),
        ("NP-34957-8", "NET", "PSN / server communication failure", "Sony servers unavailable or blocked by DNS.", "Use local GoldHEN/FPKG workflows; update checks use cached metadata."),
        ("0X80990001", "BGFT", "BGFT insufficient space", "Not enough free disk space on PS4 for BGFT registration.", "Free space (minimum 2x PKG size) before queuing again."),
        ("0X80990004", "BGFT", "BGFT invalid package type or parameter", "Receiver rejected packageType header or malformed URL.", "Retry with STORM transport (12813) and verify filename has no broken URL characters."),
        ("0X80990015", "BGFT", "BGFT unreachable URL", "PS4 could not download metadata from PC HTTP server URL.", "Check firewall rules, confirm PC LAN IP, and disable VPN while sending."),
    ];
    for (code, cat, title, cause, fix) in table {
        if up.contains(code) {
            return Some(Ps4ErrorInfo {
                code: (*code).to_string(),
                category: (*cat).to_string(),
                title: (*title).to_string(),
                cause: (*cause).to_string(),
                fix: (*fix).to_string(),
            });
        }
    }
    None
}

pub fn list_known_errors() -> Vec<Ps4ErrorInfo> {
    [
        "CE-36434-0", "CE-36244-9", "CE-34706-0", "CE-34878-0", "CE-33116-4",
        "CE-30391-6", "CE-40852-9", "CE-30005-8", "CE-35659-8", "CE-37700-7",
        "NW-31201-7", "NP-34957-8", "0X80990001", "0X80990004", "0X80990015",
    ]
    .iter()
    .filter_map(|c| decode_ps4_error(c))
    .collect()
}

pub fn spawn_klog_stream<F>(
    ip: String,
    port: u16,
    stop_flag: Arc<AtomicBool>,
    on_line: F,
) where
    F: Fn(serde_json::Value) + Send + 'static,
{
    std::thread::spawn(move || {
        let addr_s = format!("{ip}:{port}");
        let Ok(mut addrs) = addr_s.to_socket_addrs() else {
            on_line(serde_json::json!({ "tag": "ERROR", "text": format!("Cannot resolve {addr_s}"), "ts": now_hm() }));
            return;
        };
        let Some(addr) = addrs.next() else { return; };
        let stream = match TcpStream::connect_timeout(&addr, Duration::from_secs(5)) {
            Ok(s) => s,
            Err(e) => {
                on_line(serde_json::json!({ "tag": "ERROR", "text": format!("Klog {addr_s} offline: {e}"), "ts": now_hm() }));
                return;
            }
        };
        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
        on_line(serde_json::json!({ "tag": "GoldHEN", "text": format!("Connected to Klog {addr_s}"), "ts": now_hm() }));

        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        while !stop_flag.load(Ordering::SeqCst) {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {
                    let clean = line.trim_end_matches(['\r', '\n']).to_string();
                    if clean.is_empty() { continue; }
                    let low = clean.to_ascii_lowercase();
                    let tag = if low.contains("bgft") { "BGFT" }
                        else if low.contains("appinstutil") || low.contains("appinst") { "AppInstUtil" }
                        else if low.contains("goldhen") { "GoldHEN" }
                        else if low.contains("error") || low.contains("fail") || low.contains("ce-") { "ERROR" }
                        else { "SYS" };
                    let decoded = decode_ps4_error(&clean);
                    on_line(serde_json::json!({
                        "tag": tag,
                        "text": clean,
                        "ts": now_hm(),
                        "errorInfo": decoded,
                    }));
                }
                Err(e) if e.kind() == std::io::ErrorKind::TimedOut || e.kind() == std::io::ErrorKind::WouldBlock => continue,
                Err(_) => break,
            }
        }
        on_line(serde_json::json!({ "tag": "SYS", "text": "Klog disconnected", "ts": now_hm() }));
    });
}

fn now_hm() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

pub fn backup_ps4_databases(ip: &str, ftp_port: u16, dest_root: &Path) -> Result<(PathBuf, Vec<String>)> {
    let ts = chrono::Local::now().format("%d.%m.%Y_%H-%M-%S");
    let out_dir = dest_root.join(format!("PS4_DB_{ts}"));
    fs::create_dir_all(&out_dir)?;
    let mut ftp = FtpClient::connect(ip, ftp_port, 8)?;
    let targets = [
        "/system_data/priv/mms/app.db",
        "/system_data/priv/mms/addcont.db",
        "/system_data/priv/mms/notification.db",
        "/system_data/priv/mms/av_content_bg.db",
    ];
    let mut backed = Vec::new();
    for remote in targets {
        let name = remote.rsplit('/').next().unwrap_or("db");
        let local = out_dir.join(name);
        if ftp.download_file(remote, &local).is_ok() {
            backed.push(name.to_string());
        }
    }
    // Also grab active user's savedata.db if available
    if let Ok(users) = ftp.list_dir("/system_data/priv/home") {
        for u in users.into_iter().filter(|e| e.is_dir) {
            let r = format!("/system_data/priv/home/{}/savedata/savedata.db", u.name);
            let local = out_dir.join(format!("savedata_{}.db", u.name));
            if ftp.download_file(&r, &local).is_ok() {
                backed.push(format!("savedata_{}.db", u.name));
            }
        }
    }
    ftp.quit();
    if backed.is_empty() {
        return Err(anyhow!("No PS4 databases could be read (verify GoldHEN FTP is enabled on port {ftp_port})"));
    }
    Ok((out_dir, backed))
}

pub fn restore_ps4_databases(ip: &str, ftp_port: u16, backup_dir: &Path) -> Result<Vec<String>> {
    if !backup_dir.is_dir() {
        return Err(anyhow!("Backup folder not found: {}", backup_dir.display()));
    }
    let mut ftp = FtpClient::connect(ip, ftp_port, 10)?;
    let mut restored = Vec::new();
    for name in ["app.db", "addcont.db", "notification.db", "av_content_bg.db"] {
        let local = backup_dir.join(name);
        if !local.is_file() { continue; }
        let remote = format!("/system_data/priv/mms/{name}");
        // Keep safety backup on console before overwriting
        if let Ok(orig) = ftp.read_bytes(&remote, 64 * 1024 * 1024) {
            let _ = ftp.upload_bytes(&format!("{remote}.storm.bak"), &orig);
        }
        ftp.upload_file(&local, &remote)?;
        restored.push(name.to_string());
    }
    ftp.quit();
    if restored.is_empty() {
        return Err(anyhow!("No valid database files found in {}", backup_dir.display()));
    }
    Ok(restored)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FpkgiEntry {
    pub title: String,
    pub title_id: String,
    pub region: String,
    pub version: String,
    pub min_fw: String,
    pub size_bytes: u64,
    pub category: String,
    pub cover_url: String,
    pub pkg_url: String,
}

pub fn parse_fpkgi_json(raw: &str) -> Result<Vec<FpkgiEntry>> {
    let trimmed = raw.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err(anyhow!("FPKGi JSON is empty"));
    }
    let val: Value = serde_json::from_str(trimmed)
        .map_err(|e| anyhow!("Invalid FPKGi JSON: {e}"))?;
    let mut out = Vec::new();
    let push_entry = |url_key: &str, entry: &Value, dst: &mut Vec<FpkgiEntry>| {
        let Some(obj) = entry.as_object() else { return; };
        let pkg_url = obj
            .get("url")
            .or_else(|| obj.get("pkg_url"))
            .or_else(|| obj.get("pkgUrl"))
            .and_then(|v| v.as_str())
            .unwrap_or(url_key)
            .trim()
            .to_string();
        if !(pkg_url.starts_with("http://") || pkg_url.starts_with("https://")) {
            return;
        }
        let title = obj
            .get("name")
            .or_else(|| obj.get("title"))
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown")
            .to_string();
        let title_id = obj
            .get("title_id")
            .or_else(|| obj.get("titleId"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_uppercase();
        let region = obj
            .get("region")
            .and_then(|v| v.as_str())
            .unwrap_or("-")
            .to_string();
        let version = obj
            .get("version")
            .or_else(|| obj.get("app_ver"))
            .and_then(|v| v.as_str())
            .unwrap_or("01.00")
            .to_string();
        let min_fw = obj
            .get("min_fw")
            .or_else(|| obj.get("firmware"))
            .or_else(|| obj.get("minFw"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let size_bytes = obj
            .get("size")
            .and_then(|v| {
                v.as_u64()
                    .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
            })
            .unwrap_or(0);
        let category = obj
            .get("category")
            .and_then(|v| v.as_str())
            .unwrap_or("GAME")
            .to_ascii_uppercase();
        let cover_url = obj
            .get("cover_url")
            .or_else(|| obj.get("picpath"))
            .or_else(|| obj.get("icon"))
            .or_else(|| obj.get("cover"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        dst.push(FpkgiEntry {
            title,
            title_id,
            region,
            version,
            min_fw,
            size_bytes,
            category,
            cover_url,
            pkg_url,
        });
    };

    if let Some(arr) = val.as_array() {
        for entry in arr {
            push_entry("", entry, &mut out);
        }
    } else if let Some(obj) = val
        .get("DATA")
        .and_then(|v| v.as_object())
        .or_else(|| val.get("data").and_then(|v| v.as_object()))
        .or_else(|| val.as_object())
    {
        for (url_key, entry) in obj {
            push_entry(url_key, entry, &mut out);
        }
    }
    Ok(out)
}

pub async fn load_fpkgi_feed(source: &str) -> Result<Vec<FpkgiEntry>> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("Enter a FPKGi JSON URL or select a local .json file"));
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let (st, txt) = crate::services::cf_bypass::smart_fetch_text(trimmed, &[], "", true, 12).await?;
        if st >= 400 {
            return Err(anyhow!("FPKGi HTTP {st} while loading feed"));
        }
        parse_fpkgi_json(&txt)
    } else {
        let p = Path::new(trimmed);
        if !p.is_file() {
            return Err(anyhow!("FPKGi file not found: {trimmed}"));
        }
        let txt = fs::read_to_string(p).map_err(|e| anyhow!("Cannot read FPKGi file: {e}"))?;
        parse_fpkgi_json(&txt)
    }
}

pub fn dump_app_via_ftp(
    ip: &str,
    ftp_port: u16,
    title_id: &str,
    dest_dir: &Path,
    include_patch: bool,
    include_dlc: bool,
) -> Result<(PathBuf, usize, u64)> {
    let tid = title_id.trim().to_ascii_uppercase();
    if tid.is_empty() {
        return Err(anyhow!("Title ID is required"));
    }
    let out = dest_dir.join(format!("DUMP_{tid}"));
    fs::create_dir_all(&out)?;
    let mut ftp = FtpClient::connect(ip, ftp_port, 12)?;
    let mut total_files = 0usize;
    let mut total_bytes = 0u64;

    for root in [format!("/user/app/{tid}"), format!("/mnt/ext0/user/app/{tid}")] {
        if let Ok((f, b)) = ftp.download_dir_recursive(&root, &out.join("app")) {
            total_files += f;
            total_bytes += b;
            if f > 0 { break; }
        }
    }
    if include_patch {
        for root in [format!("/user/patch/{tid}"), format!("/mnt/ext0/user/patch/{tid}")] {
            if let Ok((f, b)) = ftp.download_dir_recursive(&root, &out.join("patch")) {
                total_files += f;
                total_bytes += b;
                if f > 0 { break; }
            }
        }
    }
    if include_dlc {
        for root in [format!("/user/addcont/{tid}"), format!("/mnt/ext0/user/addcont/{tid}")] {
            if let Ok((f, b)) = ftp.download_dir_recursive(&root, &out.join("dlc")) {
                total_files += f;
                total_bytes += b;
                if f > 0 { break; }
            }
        }
    }
    ftp.quit();
    Ok((out, total_files, total_bytes))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBlockerStatus {
    pub blocked: bool,
    pub pup_exists: bool,
    pub pup_is_dir: bool,
    pub temp_exists: bool,
    pub note: String,
}

pub fn check_update_blocker(ip: &str, ftp_port: u16) -> Result<UpdateBlockerStatus> {
    let mut ftp = FtpClient::connect(ip, ftp_port, 6)?;
    let entries = ftp.list_dir("/update").unwrap_or_default();
    ftp.quit();
    let pup = entries.iter().find(|e| e.name.eq_ignore_ascii_case("PS4UPDATE.PUP"));
    let tmp = entries.iter().find(|e| e.name.eq_ignore_ascii_case("PS4UPDATE.PUP.net.temp"));
    let pup_is_dir = pup.map(|e| e.is_dir).unwrap_or(false);
    let tmp_is_dir = tmp.map(|e| e.is_dir).unwrap_or(false);
    let blocked = pup_is_dir && tmp_is_dir;
    let note = if blocked {
        "Firmware updates are safely blocked by dummy directories."
    } else if pup.map(|e| !e.is_dir && e.size > 0).unwrap_or(false) {
        "WARNING: Real PS4UPDATE.PUP detected in /update/!"
    } else {
        "Update blocker directories are not fully installed."
    };
    Ok(UpdateBlockerStatus {
        blocked,
        pup_exists: pup.is_some(),
        pup_is_dir,
        temp_exists: tmp.is_some(),
        note: note.to_string(),
    })
}

pub fn install_update_blocker(ip: &str, ftp_port: u16) -> Result<UpdateBlockerStatus> {
    let mut ftp = FtpClient::connect(ip, ftp_port, 6)?;
    ftp.ensure_dir("/update");
    // Only remove real files if present and install dummy blocker directories
    if let Ok(entries) = ftp.list_dir("/update") {
        for name in ["PS4UPDATE.PUP", "PS4UPDATE.PUP.net.temp"] {
            if let Some(e) = entries.iter().find(|x| x.name.eq_ignore_ascii_case(name)) {
                if !e.is_dir {
                    let _ = ftp.delete_file(&e.path);
                }
            }
        }
    }
    ftp.ensure_dir("/update/PS4UPDATE.PUP");
    ftp.ensure_dir("/update/PS4UPDATE.PUP.net.temp");
    ftp.quit();
    check_update_blocker(ip, ftp_port)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkAdvice {
    pub speed_mbps: f64,
    pub tier: String, // "fast_lan", "wifi_5ghz", "bottleneck", "unknown"
    pub recommendation: String,
}

pub fn analyze_network_bottleneck(bench_mbps: f64) -> NetworkAdvice {
    let (tier, rec) = if bench_mbps <= 0.1 {
        ("unknown", "Run diagnostics while PS4 is idle to measure LAN throughput.")
    } else if bench_mbps >= 500.0 {
        ("fast_lan", "Gigabit Ethernet detected (optimal speed, MTU 1500 recommended).")
    } else if bench_mbps >= 150.0 {
        ("wifi_5ghz", "Moderate throughput (likely 5 GHz Wi-Fi). Connect Cat6 Ethernet for 2x-4x faster 50 GB transfers.")
    } else {
        ("bottleneck", "Slow link detected (2.4 GHz Wi-Fi or 100 Mbps cable). Switch PS4 & PC to wired Gigabit LAN.")
    };
    NetworkAdvice {
        speed_mbps: bench_mbps,
        tier: tier.to_string(),
        recommendation: rec.to_string(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsbDriveInfo {
    pub path: String,
    pub label: String,
    pub fs_type: String,
    pub free_bytes: u64,
    pub total_bytes: u64,
    pub ps4_ready: bool,
}

#[allow(unused_mut)]
pub fn list_usb_drives() -> Vec<UsbDriveInfo> {
    let mut out = Vec::new();
    #[cfg(target_os = "windows")]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            GetDiskFreeSpaceExW, GetDriveTypeW, GetVolumeInformationW,
        };
        const DRIVE_REMOVABLE: u32 = 2;
        for ch in b'D'..=b'Z' {
            let root = format!("{}:\\", ch as char);
            let wide: Vec<u16> = OsStr::new(&root).encode_wide().chain(std::iter::once(0)).collect();
            let dtype = unsafe { GetDriveTypeW(wide.as_ptr()) };
            if dtype != DRIVE_REMOVABLE {
                continue;
            }
            let mut label_buf = [0u16; 261];
            let mut fs_buf = [0u16; 64];
            let ok = unsafe {
                GetVolumeInformationW(
                    wide.as_ptr(),
                    label_buf.as_mut_ptr(),
                    label_buf.len() as u32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    fs_buf.as_mut_ptr(),
                    fs_buf.len() as u32,
                )
            };
            let label = if ok != 0 {
                let len = label_buf.iter().position(|&c| c == 0).unwrap_or(0);
                String::from_utf16_lossy(&label_buf[..len])
            } else { String::new() };
            let fs_type = if ok != 0 {
                let len = fs_buf.iter().position(|&c| c == 0).unwrap_or(0);
                String::from_utf16_lossy(&fs_buf[..len])
            } else { "UNKNOWN".into() };
            let (mut free_b, mut total_b) = (0u64, 0u64);
            unsafe {
                let _ = GetDiskFreeSpaceExW(wide.as_ptr(), &mut free_b, &mut total_b, std::ptr::null_mut());
            }
            let ps4_ready = fs_type.eq_ignore_ascii_case("exFAT") || fs_type.eq_ignore_ascii_case("FAT32");
            out.push(UsbDriveInfo { path: root, label, fs_type, free_bytes: free_b, total_bytes: total_b, ps4_ready });
        }
    }
    out
}

pub fn prepare_usb_drive(
    drive_root: &Path,
    pkg_paths: &[PathBuf],
    goldhen_bin: Option<&Path>,
    auto_backport_fw: Option<&str>,
) -> Result<Vec<String>> {
    if !drive_root.is_dir() {
        return Err(anyhow!("USB drive not found: {}", drive_root.display()));
    }
    const FAT32_MAX_FILE: u64 = 4_294_967_295; // 4 GiB - 1 byte
    let drive_info = list_usb_drives().into_iter().find(|d| {
        let a = d.path.trim_end_matches(['\\', '/']).to_ascii_lowercase();
        let b = drive_root.to_string_lossy().trim_end_matches(['\\', '/']).to_ascii_lowercase();
        a == b
    });
    let is_fat32 = drive_info
        .as_ref()
        .map(|d| d.fs_type.eq_ignore_ascii_case("FAT32"))
        .unwrap_or(false);
    let total_needed: u64 = pkg_paths
        .iter()
        .filter_map(|p| fs::metadata(p).ok().map(|m| m.len()))
        .sum::<u64>()
        + goldhen_bin.and_then(|p| fs::metadata(p).ok().map(|m| m.len())).unwrap_or(0);
    if let Some(ref di) = drive_info {
        if di.free_bytes > 0 && total_needed > di.free_bytes {
            return Err(anyhow!(
                "Not enough free space on USB drive {}: need {:.2} GB, free {:.2} GB",
                di.path,
                total_needed as f64 / 1e9,
                di.free_bytes as f64 / 1e9
            ));
        }
    }
    if is_fat32 {
        for p in pkg_paths {
            if let Ok(m) = fs::metadata(p) {
                if m.len() >= FAT32_MAX_FILE {
                    return Err(anyhow!(
                        "USB drive is formatted as FAT32 (4 GiB file limit). Format drive as exFAT for PKG: {}",
                        p.file_name().unwrap_or_default().to_string_lossy()
                    ));
                }
            }
        }
    }

    let tmp_bp_dir = std::env::temp_dir().join(format!("STORM_USB_BP_{}", rand::random::<u64>()));
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            if self.0.exists() {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
    }
    let _tmp_guard = CleanupDir(tmp_bp_dir.clone());

    let mut copied = Vec::new();
    if let Some(gh) = goldhen_bin {
        if gh.is_file() {
            let dst = drive_root.join("goldhen.bin");
            fs::copy(gh, &dst)?;
            copied.push(dst.to_string_lossy().to_string());
        }
    }
    for p in pkg_paths {
        if !p.is_file() { continue; }
        let src_to_copy = if let Some(tfw) = auto_backport_fw {
            if !tfw.trim().is_empty() {
                crate::services::backport::backport_pkg(p, tfw, &tmp_bp_dir, "", None, true)
                    .map(|(bp, _)| bp)
                    .unwrap_or_else(|_| p.clone())
            } else { p.clone() }
        } else { p.clone() };
        if is_fat32 {
            if let Ok(m) = fs::metadata(&src_to_copy) {
                if m.len() >= FAT32_MAX_FILE {
                    return Err(anyhow!(
                        "Backported PKG exceeds FAT32 4 GiB limit - format USB drive as exFAT"
                    ));
                }
            }
        }
        let fname = src_to_copy.file_name().unwrap_or_default();
        let dst = drive_root.join(fname);
        fs::copy(&src_to_copy, &dst)?;
        copied.push(dst.to_string_lossy().to_string());
    }
    Ok(copied)
}

pub fn sleep_host_pc() -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("rundll32.exe");
        cmd.args(["powrprof.dll,SetSuspendState", "0,1,0"]);
        let _ = cmd.spawn()?;
        return Ok(());
    }
    #[cfg(not(target_os = "windows"))]
    Err(anyhow!("PC sleep is supported on Windows desktop only"))
}
