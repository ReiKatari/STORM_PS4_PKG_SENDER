//! Official GoldHEN downloader & extractor - STRICTLY from SiSTR0's official
//! GitHub repository (`GoldHEN/GoldHEN`). Rejects all unofficial hosts.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Result};
use futures_util::StreamExt;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::archive::fast_extract::extract_archive_fast;
use crate::archive::scheduler::ResourceProfile;

pub const GOLDHEN_API_URL: &str = "https://api.github.com/repos/GoldHEN/GoldHEN/releases?per_page=100";
pub const GOLDHEN_REPO_URL: &str = "https://github.com/GoldHEN/GoldHEN/releases";
pub const SISTRO_OFFICIAL_KOFI_URL: &str = "https://ko-fi.com/sistro/shop";

const ALLOWED_DOWNLOAD_PREFIXES: &[&str] = &[
    "https://github.com/GoldHEN/GoldHEN/releases/download/",
    "https://objects.githubusercontent.com/",
    "https://release-assets.githubusercontent.com/",
];

const CACHE_TTL_SEC: u64 = 1800; // 30 minutes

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
    let trimmed = url.trim();
    ALLOWED_DOWNLOAD_PREFIXES.iter().any(|p| trimmed.starts_with(p))
}

fn clean_ver(s: &str) -> String {
    s.trim().trim_start_matches(['v', 'V']).to_string()
}

fn format_iso_to_ddmmyyyy(iso: &str) -> String {
    let s = iso.trim();
    if s.len() >= 10 && s.as_bytes()[4] == b'-' && s.as_bytes()[7] == b'-' {
        return format!("{}.{}.{}", &s[8..10], &s[5..7], &s[0..4]);
    }
    s.to_string()
}

fn sanitize_tag(tag: &str) -> String {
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
    let re = Regex::new(r"\b(5\.05|6\.72|7\.02|7\.55|9\.00|9\.03|9\.60|10\.00|10\.01|10\.50|10\.70|10\.71|11\.00|11\.50|12\.00|12\.02)\b").ok();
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
        if low.starts_with("2.4") {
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

fn cache_file(storage_dir: &Path) -> PathBuf {
    storage_dir.join("GoldHEN").join("releases_cache.json")
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Fetch official GoldHEN releases from GitHub (`GoldHEN/GoldHEN`) with 30-min cache and local payload scan.
pub async fn list_official_releases(storage_dir: &Path) -> Result<Vec<GoldHenRelease>> {
    let base_dir = storage_dir.join("GoldHEN");
    let _ = fs::create_dir_all(&base_dir);
    let cpath = cache_file(storage_dir);

    let mut raw_releases: Option<Vec<GoldHenRelease>> = None;

    if let Ok(meta) = fs::metadata(&cpath) {
        if let Ok(modified) = meta.modified() {
            let age = SystemTime::now().duration_since(modified).map(|d| d.as_secs()).unwrap_or(u64::MAX);
            if age < CACHE_TTL_SEC {
                if let Ok(txt) = fs::read_to_string(&cpath) {
                    if let Ok(cached) = serde_json::from_str::<Vec<GoldHenRelease>>(&txt) {
                        if !cached.is_empty() {
                            raw_releases = Some(cached);
                        }
                    }
                }
            }
        }
    }

    if raw_releases.is_none() {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(12))
            .user_agent("STORM-PS4-PKG-SENDER/2.1.0")
            .build()?;

        match client.get(GOLDHEN_API_URL).send().await {
            Ok(resp) if resp.status().is_success() => {
                let list: Vec<Value> = resp.json().await?;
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
                    raw_releases = Some(out);
                }
            }
            _ => {
                // Offline / rate-limit fallback to previous cache
                if let Ok(txt) = fs::read_to_string(&cpath) {
                    if let Ok(cached) = serde_json::from_str::<Vec<GoldHenRelease>>(&txt) {
                        raw_releases = Some(cached);
                    }
                }
            }
        }
    }

    let mut releases = raw_releases.ok_or_else(|| anyhow!("Unable to fetch official GoldHEN releases from github.com/GoldHEN/GoldHEN"))?;
    let _ = now_unix();
    // Always refresh local extracted bins view
    for rel in &mut releases {
        let rel_dir = base_dir.join(sanitize_tag(&rel.tag));
        rel.local_dir = rel_dir.to_string_lossy().to_string();
        rel.extracted_bins = scan_local_bins(&rel_dir);
    }
    Ok(releases)
}

/// Download & extract an official GoldHEN release strictly enforcing the official URL allowlist.
pub async fn download_and_extract_goldhen(
    tag: &str,
    download_url: &str,
    asset_name: &str,
    storage_dir: &Path,
) -> Result<GoldHenDownloadResult> {
    if !is_official_goldhen_url(download_url) {
        return Err(anyhow!("Blocked unofficial GoldHEN URL. Only github.com/GoldHEN/GoldHEN releases are allowed."));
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
            } else if is_official_goldhen_url(u) {
                attempt.follow()
            } else {
                attempt.error("Redirect outside official GoldHEN hosts blocked")
            }
        }))
        .user_agent("STORM-PS4-PKG-SENDER/2.1.0")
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
