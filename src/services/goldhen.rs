//! Official GoldHEN releases STRICTLY from SiSTR0's official sources:
//! 1. SiSTR0's official Ko-fi Shop (`https://ko-fi.com/sistro/shop` & `https://ko-fi.com/s/...`)
//!    for the latest 2.4b18.x - 2.4b19.x releases (latest: 2.4b19.2).
//! 2. Official GitHub repository (`GoldHEN/GoldHEN`) for archival direct releases (<= 2.4b18).
//! Rejects all unofficial hosts and mirrors.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use anyhow::{anyhow, Result};
use futures_util::StreamExt;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::archive::fast_extract::extract_archive_fast;
use crate::archive::scheduler::ResourceProfile;
use crate::services::cf_bypass;

pub const GOLDHEN_API_URL: &str = "https://api.github.com/repos/GoldHEN/GoldHEN/releases?per_page=100";
pub const GOLDHEN_REPO_URL: &str = "https://github.com/GoldHEN/GoldHEN/releases";
pub const SISTRO_OFFICIAL_KOFI_URL: &str = "https://ko-fi.com/sistro/shop";

const CACHE_TTL_SEC: u64 = 1800;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldHenPayloadBin {
    pub file_name: String,
    pub path: String,
    pub firmware: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldHenRelease {
    pub tag: String,
    pub version: String,
    pub name: String,
    pub published_at: String, // dd.MM.yyyy
    pub prerelease: bool,
    pub source: String, // "kofi" or "github"
    pub kofi_item_id: String,
    pub asset_name: String,
    pub asset_size: u64,
    pub download_url: String,
    pub html_url: String,
    pub notes: String,
    pub supported_fws: Vec<String>,
    pub local_dir: String,
    pub extracted_bins: Vec<GoldHenPayloadBin>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldHenDownloadResult {
    pub version: String,
    pub archive_path: String,
    pub sha256: String,
    pub extract_dir: String,
    pub bins: Vec<GoldHenPayloadBin>,
}

pub fn is_official_goldhen_url(url: &str) -> bool {
    let raw = url.trim();
    if raw.contains("..") || raw.contains('\\') || raw.contains('@') || raw.chars().any(|c| c.is_control()) {
        return false;
    }
    let Ok(u) = url::Url::parse(raw) else { return false; };
    if u.scheme() != "https" || !u.username().is_empty() || u.password().is_some() {
        return false;
    }
    let Some(host) = u.host_str() else { return false; };
    let h = host.to_ascii_lowercase();
    let path = u.path();
    match h.as_str() {
        "ko-fi.com" | "storage.ko-fi.com" | "cdn.ko-fi.com" => path.starts_with('/'),
        "github.com" => path.starts_with("/GoldHEN/GoldHEN/releases/download/"),
        _ => false,
    }
}

pub fn is_official_goldhen_redirect_url(url: &str) -> bool {
    if is_official_goldhen_url(url) {
        return true;
    }
    let raw = url.trim();
    if raw.contains("..") || raw.contains('\\') || raw.chars().any(|c| c.is_control()) {
        return false;
    }
    let Ok(u) = url::Url::parse(raw) else { return false; };
    if u.scheme() != "https" || !u.username().is_empty() || u.password().is_some() {
        return false;
    }
    let Some(host) = u.host_str() else { return false; };
    matches!(
        host.to_ascii_lowercase().as_str(),
        "objects.githubusercontent.com" | "release-assets.githubusercontent.com"
    )
}

fn clean_ver(s: &str) -> String {
    s.trim().trim_start_matches(['v', 'V']).to_string()
}

fn format_iso_to_ddmmyyyy(iso: &str) -> String {
    let s = iso.trim();
    if s.len() >= 10
        && s.is_char_boundary(4)
        && s.is_char_boundary(5)
        && s.is_char_boundary(7)
        && s.is_char_boundary(8)
        && s.is_char_boundary(10)
        && s.as_bytes()[4] == b'-'
        && s.as_bytes()[7] == b'-'
    {
        return format!("{}.{}.{}", &s[8..10], &s[5..7], &s[0..4]);
    }
    s.to_string()
}

pub fn sanitize_tag(tag: &str) -> String {
    let s: String = tag
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
        .collect();
    if s.is_empty() { "unknown".into() } else { s }
}

fn detect_fw_from_bin_name(name: &str) -> String {
    let low = name.to_ascii_lowercase();
    let re_compact = Regex::new(r"(?:^|[_-])(\d{3,4})(?:\.bin$|[_-])").ok();
    if let Some(re) = re_compact {
        if let Some(caps) = re.captures(&low) {
            let digits = &caps[1];
            if digits.len() == 3 {
                return format!("{}.{}", &digits[0..1], &digits[1..3]);
            } else if digits.len() == 4 {
                return format!("{}.{}", &digits[0..2], &digits[2..4]);
            }
        }
    }
    let re_dot = Regex::new(r"(\d{1,2}\.\d{2})").ok();
    if let Some(re) = re_dot {
        if let Some(caps) = re.captures(&low) {
            return caps[1].to_string();
        }
    }
    "ALL".into()
}

pub fn scan_local_bins(dir: &Path) -> Vec<GoldHenPayloadBin> {
    let mut bins = Vec::new();
    if !dir.is_dir() {
        return bins;
    }
    for entry in walkdir::WalkDir::new(dir).max_depth(3).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() { continue; }
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("bin")).unwrap_or(false) {
            let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            let sz = entry.metadata().map(|m| m.len()).unwrap_or(0);
            bins.push(GoldHenPayloadBin {
                firmware: detect_fw_from_bin_name(&fname),
                file_name: fname,
                path: p.to_string_lossy().to_string(),
                size_bytes: sz,
            });
        }
    }
    bins.sort_by(|a, b| a.firmware.cmp(&b.firmware).then(a.file_name.cmp(&b.file_name)));
    bins
}

fn parse_supported_fws(body: &str, version: &str) -> Vec<String> {
    let re = Regex::new(r"\b(5\.05|6\.72|7\.00|7\.02|7\.50|7\.51|7\.55|8\.00|8\.50|9\.00|9\.03|9\.04|9\.60|10\.00|10\.01|10\.50|10\.70|10\.71|11\.00|11\.02|11\.50|11\.52|12\.00|12\.02|12\.50|12\.52|13\.00|13\.02|13\.04|13\.50|13\.52|14\.00|14\.02|14\.04|14\.05)\b").ok();
    let mut fws: Vec<String> = Vec::new();
    if let Some(re) = re {
        for m in re.find_iter(body) {
            let s = m.as_str().to_string();
            if !fws.contains(&s) {
                fws.push(s);
            }
        }
    }
    if fws.is_empty() {
        let low = version.to_ascii_lowercase();
        if low.starts_with("2.4b19") {
            fws = vec!["5.05", "6.72", "7.02", "7.55", "9.00", "9.03", "9.60", "10.00", "10.01", "11.00", "11.50", "12.00", "12.50", "12.52", "13.00", "13.02", "13.04", "13.50", "13.52", "14.00", "14.04"]
                .into_iter().map(String::from).collect();
        } else if low.starts_with("2.4") {
            fws = vec!["5.05", "6.72", "7.02", "7.55", "9.00", "10.00", "10.01", "11.00"]
                .into_iter().map(String::from).collect();
        } else if low.starts_with("2.3") || low.starts_with("2.2") || low.starts_with("2.1") {
            fws = vec!["5.05", "6.72", "7.02", "7.55", "9.00"]
                .into_iter().map(String::from).collect();
        } else {
            fws = vec!["5.05", "6.72", "7.02", "7.55"]
                .into_iter().map(String::from).collect();
        }
    }
    fws
}

fn official_kofi_catalog(base_dir: &Path) -> Vec<GoldHenRelease> {
    let entries: &[(&str, &str, &str, &[&str], &str)] = &[
        (
            "2.4b19.2",
            "22.12.2026",
            "547f448f40",
            &["5.05", "6.72", "7.00", "7.02", "7.50", "7.51", "7.55", "9.00", "9.03", "9.60", "10.00", "10.01", "10.50", "10.70", "10.71", "11.00", "11.50", "12.00", "12.02", "12.50", "12.52", "13.00", "13.02", "13.04", "13.50", "13.52", "14.00", "14.04", "14.05"],
            "Official SiSTRo Ko-fi release. Latest GoldHEN beta with Plugin Manager, Quick Menu integration, video output crash fix, and 14.04 / 14.05 support.",
        ),
        (
            "2.4b19",
            "15.12.2026",
            "cce8393d72",
            &["5.05", "6.72", "7.02", "7.55", "9.00", "9.03", "9.60", "10.00", "10.01", "11.00", "11.50", "12.00", "12.50", "12.52", "13.00", "13.02", "13.04", "13.50", "13.52", "14.00", "14.04"],
            "Official SiSTRo Ko-fi release. Added 14.04 support, built-in Plugin Manager, and Quick Menu integration.",
        ),
        (
            "2.4b18.12",
            "21.09.2026",
            "85ea22bd2f",
            &["5.05", "6.72", "7.02", "7.55", "9.00", "9.03", "9.60", "10.00", "10.01", "11.00", "11.50", "12.00", "12.52", "13.00", "13.02", "13.04", "13.50"],
            "Official SiSTRo Ko-fi release. Added support for firmwares 13.02, 13.04, and 13.50.",
        ),
        (
            "2.4b18.11",
            "18.08.2026",
            "ccbe9f7bf0",
            &["5.05", "6.72", "7.02", "7.55", "9.00", "9.03", "9.60", "10.00", "10.01", "11.00", "11.50", "12.00", "12.52", "13.00", "13.52"],
            "Official SiSTRo Ko-fi release. Added support for firmware 13.52.",
        ),
        (
            "2.4b18.9",
            "14.04.2026",
            "407bb9c94a",
            &["5.05", "6.72", "7.02", "7.55", "9.00", "9.03", "9.60", "10.00", "10.01", "11.00", "11.50", "12.00", "12.52", "13.00"],
            "Official SiSTRo Ko-fi release. Added support for firmware 13.00.",
        ),
        (
            "2.4b18.8",
            "29.01.2026",
            "",
            &["5.05", "6.72", "7.02", "7.55", "9.00", "9.03", "9.60", "10.00", "10.01", "11.00", "11.50", "12.00", "12.50", "12.52"],
            "Official SiSTRo Ko-fi release. Stability refinements and expanded 12.50 / 12.52 support.",
        ),
        (
            "2.4b18.6",
            "02.09.2025",
            "",
            &["5.05", "6.72", "7.02", "7.55", "9.00", "9.03", "9.60", "10.00", "10.01", "11.00", "11.50", "12.00"],
            "Official SiSTRo Ko-fi release. BD-App AutoKill, Disc AutoEject, built-in Plugin Downloader, and AIO fix plugin.",
        ),
        (
            "2.4b18.5",
            "04.08.2025",
            "",
            &["5.05", "6.72", "7.02", "7.55", "9.00", "9.03", "9.60", "10.00", "10.01", "11.00", "11.50"],
            "Official SiSTRo Ko-fi release. Expanded 7.0x - 11.5x support, game stats, and time sync.",
        ),
        (
            "2.4b18.4",
            "20.06.2025",
            "4f03d81833",
            &["5.05", "6.72", "7.02", "7.55", "9.00", "9.03", "9.60", "10.00", "10.01", "11.00"],
            "Official SiSTRo Ko-fi release. Updated payload compatibility for LUA / Lapse exploits.",
        ),
        (
            "2.4b18.2",
            "15.12.2024",
            "ef128b9879",
            &["5.05", "6.72", "7.02", "7.55", "9.00", "9.60", "10.00", "10.01", "10.50", "10.70", "10.71", "11.00"],
            "Official SiSTRo Ko-fi release. Added PPPoE patch and .ignore folder exclusion during package scanning.",
        ),
    ];

    entries
        .iter()
        .map(|(ver, date, kofi_id, fws, notes)| {
            let rel_dir = base_dir.join(sanitize_tag(ver));
            let url = if !kofi_id.is_empty() {
                format!("https://ko-fi.com/s/{kofi_id}")
            } else {
                SISTRO_OFFICIAL_KOFI_URL.to_string()
            };
            GoldHenRelease {
                tag: (*ver).to_string(),
                version: (*ver).to_string(),
                name: format!("GoldHEN {ver}"),
                published_at: (*date).to_string(),
                prerelease: true,
                source: "kofi".to_string(),
                kofi_item_id: (*kofi_id).to_string(),
                asset_name: format!("GoldHEN_v{ver}.7z"),
                asset_size: 0,
                download_url: url.clone(),
                html_url: url,
                notes: (*notes).to_string(),
                supported_fws: fws.iter().map(|s| (*s).to_string()).collect(),
                local_dir: rel_dir.to_string_lossy().to_string(),
                extracted_bins: scan_local_bins(&rel_dir),
            }
        })
        .collect()
}

/// Opportunistically inspects SiSTRo's official Ko-fi shop via CF TLS-split bypass to discover
/// any brand-new GoldHEN releases posted after the built-in catalog.
async fn probe_live_kofi_releases(base_dir: &Path) -> Vec<GoldHenRelease> {
    let mut found = Vec::new();
    let Ok((status, html)) = cf_bypass::smart_fetch_text(SISTRO_OFFICIAL_KOFI_URL, &[], "", true, 8).await else {
        return found;
    };
    if status != 200 || html.is_empty() {
        return found;
    }
    let re = Regex::new(r#"(?is)href=["'](https://ko-fi\.com/s/([a-z0-9]{8,14})|/s/([a-z0-9]{8,14}))["'][^>]*>([^<]{0,120}GoldHEN[^<]{0,120})"#).ok();
    let ver_re = Regex::new(r"(?i)GoldHEN\s*v?(\d+\.\d+[a-z0-9.]*)").ok();
    if let (Some(re), Some(vre)) = (re, ver_re) {
        for cap in re.captures_iter(&html) {
            let id = cap.get(2).or_else(|| cap.get(3)).map(|m| m.as_str()).unwrap_or("");
            let label = cap.get(4).map(|m| m.as_str()).unwrap_or("");
            if id.is_empty() { continue; }
            if let Some(vc) = vre.captures(label) {
                let ver = clean_ver(&vc[1]);
                let url = format!("https://ko-fi.com/s/{id}");
                let rel_dir = base_dir.join(sanitize_tag(&ver));
                if !found.iter().any(|x: &GoldHenRelease| x.version.eq_ignore_ascii_case(&ver)) {
                    found.push(GoldHenRelease {
                        tag: ver.clone(),
                        version: ver.clone(),
                        name: format!("GoldHEN {ver}"),
                        published_at: String::new(),
                        prerelease: ver.contains('b'),
                        source: "kofi".to_string(),
                        kofi_item_id: id.to_string(),
                        asset_name: format!("GoldHEN_v{ver}.7z"),
                        asset_size: 0,
                        download_url: url.clone(),
                        html_url: url,
                        notes: "Discovered live on SiSTRo's official Ko-fi shop.".to_string(),
                        supported_fws: parse_supported_fws(label, &ver),
                        local_dir: rel_dir.to_string_lossy().to_string(),
                        extracted_bins: scan_local_bins(&rel_dir),
                    });
                }
            }
        }
    }
    found
}

fn cache_file(storage_dir: &Path) -> PathBuf {
    storage_dir.join("GoldHEN").join("releases_cache_v2.json")
}

/// Lists official GoldHEN releases merging SiSTRo Ko-fi (primary, latest 2.4b19.2)
/// with archival official GitHub releases (<= 2.4b18).
pub async fn list_official_releases(storage_dir: &Path) -> Result<Vec<GoldHenRelease>> {
    let base_dir = storage_dir.join("GoldHEN");
    let _ = fs::create_dir_all(&base_dir);
    let cpath = cache_file(storage_dir);

    let mut gh_releases: Option<Vec<GoldHenRelease>> = None;
    if let Ok(meta) = fs::metadata(&cpath) {
        if let Ok(modified) = meta.modified() {
            let age = SystemTime::now().duration_since(modified).map(|d| d.as_secs()).unwrap_or(u64::MAX);
            if age < CACHE_TTL_SEC {
                if let Ok(txt) = fs::read_to_string(&cpath) {
                    if let Ok(cached) = serde_json::from_str::<Vec<GoldHenRelease>>(&txt) {
                        if !cached.is_empty() {
                            gh_releases = Some(cached);
                        }
                    }
                }
            }
        }
    }

    if gh_releases.is_none() {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent(concat!("STORM-PS4-PKG-SENDER/", env!("CARGO_PKG_VERSION")))
            .build()?;

        match client.get(GOLDHEN_API_URL).send().await {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(list) = resp.json::<Vec<Value>>().await {
                    let mut out = Vec::new();
                    for rel in list {
                        let tag = rel.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        if tag.is_empty() { continue; }
                        let version = clean_ver(&tag);
                        let raw_name = rel.get("name").and_then(|v| v.as_str()).unwrap_or(&tag);
                        let name = format!("GoldHEN {}", clean_ver(raw_name.trim_start_matches("GoldHEN").trim()));
                        let published_at = format_iso_to_ddmmyyyy(rel.get("published_at").and_then(|v| v.as_str()).unwrap_or(""));
                        let prerelease = rel.get("prerelease").and_then(|v| v.as_bool()).unwrap_or(false);
                        let html_url = rel.get("html_url").and_then(|v| v.as_str()).unwrap_or(GOLDHEN_REPO_URL).to_string();
                        let notes = rel.get("body").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let supported_fws = parse_supported_fws(&notes, &version);

                        let mut asset_name = String::new();
                        let mut asset_size = 0u64;
                        let mut download_url = String::new();
                        if let Some(assets) = rel.get("assets").and_then(|v| v.as_array()) {
                            for a in assets {
                                let dl = a.get("browser_download_url").and_then(|v| v.as_str()).unwrap_or("");
                                let nm = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
                                if is_official_goldhen_url(dl) && (nm.ends_with(".7z") || nm.ends_with(".zip") || nm.ends_with(".bin")) {
                                    asset_name = nm.to_string();
                                    asset_size = a.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                                    download_url = dl.to_string();
                                    break;
                                }
                            }
                        }
                        if download_url.is_empty() { continue; }

                        let rel_dir = base_dir.join(sanitize_tag(&tag));
                        out.push(GoldHenRelease {
                            tag,
                            version,
                            name,
                            published_at,
                            prerelease,
                            source: "github".to_string(),
                            kofi_item_id: String::new(),
                            asset_name,
                            asset_size,
                            download_url,
                            html_url,
                            notes,
                            supported_fws,
                            local_dir: rel_dir.to_string_lossy().to_string(),
                            extracted_bins: scan_local_bins(&rel_dir),
                        });
                    }
                    if !out.is_empty() {
                        if let Ok(json_s) = serde_json::to_string_pretty(&out) {
                            let _ = fs::write(&cpath, json_s);
                        }
                        gh_releases = Some(out);
                    }
                }
            }
            _ => {
                if let Ok(txt) = fs::read_to_string(&cpath) {
                    if let Ok(cached) = serde_json::from_str::<Vec<GoldHenRelease>>(&txt) {
                        gh_releases = Some(cached);
                    }
                }
            }
        }
    }

    let mut merged = official_kofi_catalog(&base_dir);
    for live in probe_live_kofi_releases(&base_dir).await {
        if !merged.iter().any(|x| x.version.eq_ignore_ascii_case(&live.version)) {
            merged.insert(0, live);
        }
    }
    if let Some(gh) = gh_releases {
        for r in gh {
            if !merged.iter().any(|x| x.version.eq_ignore_ascii_case(&r.version)) {
                merged.push(r);
            }
        }
    }

    for rel in &mut merged {
        let rel_dir = base_dir.join(sanitize_tag(&rel.tag));
        rel.local_dir = rel_dir.to_string_lossy().to_string();
        rel.extracted_bins = scan_local_bins(&rel_dir);
    }
    Ok(merged)
}

/// Download & extract an official GoldHEN release strictly enforcing the official URL allowlist.
pub async fn download_and_extract_goldhen(
    tag: &str,
    download_url: &str,
    asset_name: &str,
    storage_dir: &Path,
) -> Result<GoldHenDownloadResult> {
    if !is_official_goldhen_url(download_url) {
        return Err(anyhow!("Blocked unofficial GoldHEN URL. Only SiSTRo Ko-fi and github.com/GoldHEN/GoldHEN are allowed."));
    }
    let safe_tag = sanitize_tag(tag);
    let safe_name: String = asset_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
        .collect();
    if safe_name.is_empty() {
        return Err(anyhow!("Invalid asset filename"));
    }

    let rel_dir = storage_dir.join("GoldHEN").join(&safe_tag);
    fs::create_dir_all(&rel_dir)?;
    let archive_path = rel_dir.join(&safe_name);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(90))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let u = attempt.url().as_str();
            if attempt.previous().len() > 5 {
                attempt.error("Too many redirects")
            } else if is_official_goldhen_redirect_url(u) {
                attempt.follow()
            } else {
                attempt.error("Redirect outside official GoldHEN hosts blocked")
            }
        }))
        .user_agent(concat!("STORM-PS4-PKG-SENDER/", env!("CARGO_PKG_VERSION")))
        .build()?;

    let resp = client.get(download_url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Official GoldHEN download failed: HTTP {}", resp.status()));
    }

    let mut file = tokio::fs::File::create(&archive_path).await?;
    let mut hasher = Sha256::new();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        hasher.update(&bytes);
        file.write_all(&bytes).await?;
    }
    file.flush().await?;
    let sha256 = format!("{:x}", hasher.finalize());

    let extract_dir = rel_dir.join("payloads");
    fs::create_dir_all(&extract_dir)?;
    let low = safe_name.to_ascii_lowercase();
    if low.ends_with(".bin") {
        let dst = extract_dir.join(&safe_name);
        let _ = fs::copy(&archive_path, &dst);
    } else {
        let arch_c = archive_path.clone();
        let ex_c = extract_dir.clone();
        let _ = tokio::task::spawn_blocking(move || {
            extract_archive_fast(
                &arch_c,
                &ex_c,
                "",
                ResourceProfile::Balanced,
                false,
                Arc::new(AtomicBool::new(false)),
                None,
            )
        })
        .await??;
    }

    let bins = scan_local_bins(&extract_dir);
    Ok(GoldHenDownloadResult {
        version: clean_ver(tag),
        archive_path: archive_path.to_string_lossy().to_string(),
        sha256,
        extract_dir: extract_dir.to_string_lossy().to_string(),
        bins,
    })
}

/// Imports a locally downloaded official GoldHEN archive (.7z/.zip/.bin), computes SHA-256,
/// extracts payload binaries, and registers them under `<dataDir>/GoldHEN/<tag>/payloads`.
pub fn import_goldhen_archive(tag: &str, source_path: &Path, storage_dir: &Path) -> Result<GoldHenDownloadResult> {
    if !source_path.is_file() {
        return Err(anyhow!("GoldHEN file not found: {}", source_path.display()));
    }
    let raw_bytes = fs::read(source_path)?;
    let mut hasher = Sha256::new();
    hasher.update(&raw_bytes);
    let sha256 = format!("{:x}", hasher.finalize());

    let fname = source_path.file_name().and_then(|n| n.to_str()).unwrap_or("GoldHEN.7z").to_string();
    let inferred_tag = if tag.trim().is_empty() {
        let re = Regex::new(r"(?i)(\d+\.\d+[a-z0-9.]*)").ok();
        re.and_then(|r| r.captures(&fname)).map(|c| c[1].to_string()).unwrap_or_else(|| "custom".into())
    } else {
        tag.trim().to_string()
    };
    let safe_tag = sanitize_tag(&inferred_tag);
    let rel_dir = storage_dir.join("GoldHEN").join(&safe_tag);
    let extract_dir = rel_dir.join("payloads");
    fs::create_dir_all(&extract_dir)?;
    let dst_archive = rel_dir.join(&fname);
    if source_path != dst_archive {
        let _ = fs::copy(source_path, &dst_archive);
    }

    let low = fname.to_ascii_lowercase();
    if low.ends_with(".bin") {
        let _ = fs::copy(source_path, extract_dir.join(&fname));
    } else {
        let _ = extract_archive_fast(
            &dst_archive,
            &extract_dir,
            "",
            ResourceProfile::Balanced,
            false,
            Arc::new(AtomicBool::new(false)),
            None,
        )?;
    }
    let bins = scan_local_bins(&extract_dir);
    Ok(GoldHenDownloadResult {
        version: clean_ver(&safe_tag),
        archive_path: dst_archive.to_string_lossy().to_string(),
        sha256,
        extract_dir: extract_dir.to_string_lossy().to_string(),
        bins,
    })
}

/// Export selected GoldHEN payload as `goldhen.bin` into a chosen folder (e.g. USB drive root).
pub fn export_goldhen_bin(bin_path: &Path, dest_dir: &Path) -> Result<PathBuf> {
    if !bin_path.is_file() {
        return Err(anyhow!("GoldHEN payload file not found: {}", bin_path.display()));
    }
    fs::create_dir_all(dest_dir)?;
    let target = dest_dir.join("goldhen.bin");
    fs::copy(bin_path, &target)?;
    Ok(target)
}
