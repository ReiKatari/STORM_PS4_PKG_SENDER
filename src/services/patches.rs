//! Official Sony Orbis patch XML checker (cached 24h) and game/update/backport
//! advisory computation engine.
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::{InstalledAppInfo, PkgItem};
use crate::services::backport::{compare_app_ver, compare_fw};
use crate::services::pkg::format_fw_u32;

const SONY_ORBIS_XML_KEY_HEX: &str =
    "AD62E37F905E06BC19593142281C112CEC0E7EC3E97EFDCAEFCDBAAFA6378D84";
const CACHE_TTL_SEC: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficialPatchInfo {
    pub title_id: String,
    pub official_title: String,
    pub latest_version: String,
    pub latest_fw: String,
    pub latest_size_bytes: u64,
    pub fetched_at: u64,
}

fn hex_decode(s: &str) -> Vec<u8> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0;
    while i + 1 < bytes.len() {
        if let Ok(b) = u8::from_str_radix(&s[i..i + 2], 16) {
            out.push(b);
        }
        i += 2;
    }
    out
}

fn hex_encode_lower(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// Pure-Rust RFC 2104 HMAC-SHA256 using existing `sha2::Sha256`.
pub fn hmac_sha256_hex(key: &[u8], msg: &[u8]) -> String {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        let d = Sha256::digest(key);
        k[..32].copy_from_slice(&d);
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5Cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k[i];
        opad[i] ^= k[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(msg);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    hex_encode_lower(&outer.finalize())
}

pub fn build_sony_patch_xml_url(title_id: &str) -> String {
    let tid = title_id.trim().to_ascii_uppercase();
    let key = hex_decode(SONY_ORBIS_XML_KEY_HEX);
    let digest = hmac_sha256_hex(&key, format!("np_{tid}").as_bytes());
    format!("https://gs-sec.ww.np.dl.playstation.net/plo/np/{tid}/{digest}/{tid}-ver.xml")
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn load_patches_cache(cache_path: &Path) -> HashMap<String, OfficialPatchInfo> {
    fs::read_to_string(cache_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_patches_cache(cache_path: &Path, map: &HashMap<String, OfficialPatchInfo>) {
    if let Some(p) = cache_path.parent() {
        let _ = fs::create_dir_all(p);
    }
    if let Ok(raw) = serde_json::to_string_pretty(map) {
        let _ = fs::write(cache_path, raw);
    }
}

fn parse_sony_ver_xml(tid: &str, xml: &str) -> Option<OfficialPatchInfo> {
    let re_pkg = Regex::new(r#"(?is)<package\s+([^>]+)>"#).ok()?;
    let re_attr_ver = Regex::new(r#"(?i)version=["']([^"']+)["']"#).ok()?;
    let re_attr_sz = Regex::new(r#"(?i)size=["'](\d+)["']"#).ok()?;
    let re_attr_sys = Regex::new(r#"(?i)system_ver=["'](\d+)["']"#).ok()?;
    let re_title = Regex::new(r#"(?is)<title[^>]*>([^<]+)</title>"#).ok()?;

    let mut latest_ver = String::new();
    let mut latest_size = 0u64;
    let mut latest_fw = String::new();

    for cap in re_pkg.captures_iter(xml) {
        let attrs = &cap[1];
        let v = re_attr_ver.captures(attrs).map(|c| c[1].to_string()).unwrap_or_default();
        if v.is_empty() { continue; }
        if latest_ver.is_empty() || compare_app_ver(&v, &latest_ver) == Ordering::Greater {
            latest_ver = v;
            latest_size = re_attr_sz.captures(attrs).and_then(|c| c[1].parse().ok()).unwrap_or(0);
            let sys_raw: u32 = re_attr_sys.captures(attrs).and_then(|c| c[1].parse().ok()).unwrap_or(0);
            latest_fw = format_fw_u32(sys_raw);
        }
    }

    if latest_ver.is_empty() {
        return None;
    }

    let official_title = re_title
        .captures(xml)
        .map(|c| c[1].trim().to_string())
        .unwrap_or_default();

    Some(OfficialPatchInfo {
        title_id: tid.to_ascii_uppercase(),
        official_title,
        latest_version: latest_ver,
        latest_fw,
        latest_size_bytes: latest_size,
        fetched_at: now_unix(),
    })
}

/// Query official Sony Orbis patch XML for a CUSAxxxxx Title ID (24h cached).
pub async fn fetch_official_patch(
    title_id: &str,
    cache_path: &Path,
) -> Result<Option<OfficialPatchInfo>> {
    let tid = title_id.trim().to_ascii_uppercase();
    if tid.len() != 9 || !tid.starts_with("CUSA") || !tid[4..].chars().all(|c| c.is_ascii_digit()) {
        return Ok(None);
    }

    let mut cache = load_patches_cache(cache_path);
    let now = now_unix();
    if let Some(hit) = cache.get(&tid) {
        if now.saturating_sub(hit.fetched_at) < CACHE_TTL_SEC {
            return Ok(Some(hit.clone()));
        }
    }

    // Strictly scoped TLS bypass ONLY for Sony's self-signed Orbis update CDN
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .danger_accept_invalid_certs(true)
        .user_agent("Mozilla/5.0 (PlayStation 4)")
        .build()?;

    let url = build_sony_patch_xml_url(&tid);
    let resp = client.get(&url).send().await?;
    if resp.status().as_u16() == 404 {
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(anyhow!("Sony Orbis XML HTTP {}", resp.status()));
    }
    let body = resp.text().await?;
    let parsed = parse_sony_ver_xml(&tid, &body);
    if let Some(ref info) = parsed {
        cache.insert(tid, info.clone());
        save_patches_cache(cache_path, &cache);
    }
    Ok(parsed)
}

/// Compute installed status, latest patch comparison, and backport advisories for one queue item.
pub fn compute_item_advisories(
    item: &mut PkgItem,
    queue_base_tids: &HashSet<String>,
    installed: &HashMap<String, InstalledAppInfo>,
    patch: Option<&OfficialPatchInfo>,
    console_fw: &str,
    auto_bp: bool,
    auto_bp_max_bytes: u64,
) {
    let tid = item.title_id.to_ascii_uppercase();
    let pkg_ver = if !item.app_ver.is_empty() { &item.app_ver } else { &item.version };

    if let Some(p) = patch {
        item.latest_patch_ver = p.latest_version.clone();
        item.latest_patch_fw = p.latest_fw.clone();
        item.latest_patch_size = p.latest_size_bytes;
    }

    if let Some(inst) = installed.get(&tid) {
        item.installed_ver = inst.version.clone();
        match item.category.as_str() {
            "UPDATE" => {
                match compare_app_ver(pkg_ver, &inst.version) {
                    Ordering::Equal => item.installed_status = "same_version".into(),
                    Ordering::Greater => item.installed_status = "newer_patch".into(),
                    Ordering::Less => item.installed_status = "older_patch".into(),
                }
            }
            "DLC" => {
                let cid_hit = !item.content_id.is_empty()
                    && inst.dlc_ids.iter().any(|d| item.content_id.contains(d) || d == &item.content_id);
                item.installed_status = if cid_hit { "same_version".into() } else { "installed".into() };
            }
            _ => {
                item.installed_status = "installed".into();
            }
        }
    } else {
        item.installed_ver.clear();
        if (item.category == "UPDATE" || item.category == "DLC")
            && tid != "UNKNOWN"
            && !tid.is_empty()
            && !queue_base_tids.contains(&tid)
            && !installed.is_empty()
        {
            item.installed_status = "missing_base".into();
        } else {
            item.installed_status = "none".into();
        }
    }

    let low_name = item.file_name.to_ascii_lowercase();
    let looks_backported = low_name.contains("backport")
        || low_name.contains("_bp_")
        || low_name.contains("-bp-")
        || low_name.contains("fix")
        || (!item.sdk_ver.is_empty()
            && !item.min_fw.is_empty()
            && compare_fw(&item.sdk_ver, &item.min_fw) == Ordering::Greater);

    if item.min_fw.is_empty() || console_fw.trim().is_empty() {
        item.backport_hint = if looks_backported { "backported".into() } else { "unknown".into() };
    } else if compare_fw(&item.min_fw, console_fw) == Ordering::Greater {
        if auto_bp && item.size_bytes > 0 && item.size_bytes <= auto_bp_max_bytes {
            item.backport_hint = "auto_backport".into();
        } else {
            item.backport_hint = "needs_backport".into();
        }
    } else if looks_backported {
        item.backport_hint = "backported".into();
    } else {
        item.backport_hint = "compatible".into();
    }
}
