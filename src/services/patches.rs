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
    #[serde(default)]
    pub changeinfo_url: String,
    #[serde(default)]
    pub changelog: Vec<(String, String)>,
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
    let re_ci = Regex::new(r#"(?is)<changeinfo[^>]*url=["']([^"']+)["']"#).ok()?;

    let mut latest_ver = String::new();
    let mut latest_size = 0u64;
    let mut latest_fw = String::new();
    let mut changeinfo_url = String::new();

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
    if let Some(c) = re_ci.captures(xml) {
        changeinfo_url = c[1].to_string();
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
        changeinfo_url,
        changelog: Vec::new(),
        fetched_at: now_unix(),
    })
}

/// Parse Sony official `changeinfo.xml` into `(version, notes)` pairs (newest first).
pub fn parse_changeinfo_xml(xml: &str) -> Vec<(String, String)> {
    let Ok(re_chg) = Regex::new(r#"(?is)<changes\s+[^>]*app_ver=["']([^"']+)["'][^>]*>(.*?)</changes>"#) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for cap in re_chg.captures_iter(xml) {
        let ver = cap[1].trim().to_string();
        let raw = cap[2]
            .replace("<![CDATA[", "")
            .replace("]]>", "")
            .replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .trim()
            .to_string();
        if !ver.is_empty() && !raw.is_empty() {
            out.push((ver, raw));
        }
    }
    out.sort_by(|a, b| compare_app_ver(&b.0, &a.0));
    out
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

    // Strictly scoped TLS bypass + redirect pin ONLY for Sony's self-signed Orbis update CDN
    let sony_redirect = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 5 {
            return attempt.error("Too many redirects");
        }
        let u = attempt.url();
        let ok = matches!(u.scheme(), "https" | "http")
            && u.host_str()
                .map(|h| {
                    let low = h.to_ascii_lowercase();
                    low == "playstation.net" || low.ends_with(".playstation.net")
                })
                .unwrap_or(false);
        if !ok {
            return attempt.error("Blocked off-domain redirect from Sony Orbis CDN");
        }
        attempt.follow()
    });
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .redirect(sony_redirect)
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
    let mut parsed = parse_sony_ver_xml(&tid, &body);
    if let Some(ref mut info) = parsed {
        if !info.changeinfo_url.is_empty() {
            let is_sony_cdn = url::Url::parse(&info.changeinfo_url)
                .ok()
                .and_then(|u| {
                    if u.scheme() != "https" && u.scheme() != "http" {
                        return None;
                    }
                    let h = u.host_str()?.to_ascii_lowercase();
                    Some(h == "playstation.net" || h.ends_with(".playstation.net"))
                })
                .unwrap_or(false);
            if is_sony_cdn {
                if let Ok(cr) = client.get(&info.changeinfo_url).send().await {
                    if cr.status().is_success() {
                        if let Ok(cxml) = cr.text().await {
                            info.changelog = parse_changeinfo_xml(&cxml);
                        }
                    }
                }
            }
        }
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

/// Smart Queue Intelligence:
/// - Flags duplicate UPDATE versions for the same Title ID
/// - Flags Region / Title ID mismatch for items sharing normalized game title (e.g. US Base vs EU Update/DLC)
/// - Checks Base + Update keystone marriage to prevent CE-36434-0
pub fn detect_queue_intelligence(queue: &mut [PkgItem]) {
    let mut base_keystones: HashMap<String, String> = HashMap::new();
    let mut title_tids: HashMap<String, Vec<(String, String)>> = HashMap::new(); // norm_title -> [(tid, region)]
    let mut updates_by_tid: HashMap<String, Vec<(usize, String)>> = HashMap::new();

    for (idx, it) in queue.iter_mut().enumerate() {
        it.queue_warnings.clear();
        it.marriage_status = "unknown".into();
        it.marriage_note.clear();

        let tid = it.title_id.to_ascii_uppercase();
        if !it.valid {
            it.queue_warnings.push("truncated_or_invalid".into());
        }
        if it.category == "GAME" && !tid.is_empty() && tid != "UNKNOWN" && !it.keystone_sha256.is_empty() {
            base_keystones.insert(tid.clone(), it.keystone_sha256.clone());
        }
        if it.category == "UPDATE" && !tid.is_empty() && tid != "UNKNOWN" {
            let v = if !it.app_ver.is_empty() { it.app_ver.clone() } else { it.version.clone() };
            updates_by_tid.entry(tid.clone()).or_default().push((idx, v));
        }

        let norm = normalize_game_name(&it.title);
        if norm.len() >= 4 && !tid.is_empty() && tid != "UNKNOWN" {
            let list = title_tids.entry(norm).or_default();
            if !list.iter().any(|(t, _)| t == &tid) {
                list.push((tid, it.region.clone()));
            }
        }
    }

    // 1. Duplicate patch detection
    for (_tid, mut vers) in updates_by_tid {
        if vers.len() <= 1 { continue; }
        vers.sort_by(|a, b| compare_app_ver(&b.1, &a.1));
        for (dup_i, (qidx, ver)) in vers.iter().enumerate() {
            if dup_i > 0 {
                queue[*qidx].queue_warnings.push(format!("duplicate_patch:{ver}<{}", vers[0].1));
            }
        }
    }

    // 2. Region / Title ID mismatch + 3. Base+Update keystone marriage
    for it in queue.iter_mut() {
        let tid = it.title_id.to_ascii_uppercase();
        let norm = normalize_game_name(&it.title);
        if let Some(tids) = title_tids.get(&norm) {
            if tids.len() > 1 {
                let others: Vec<String> = tids.iter().filter(|(t, _)| t != &tid).map(|(t, r)| format!("{t}({r})")).collect();
                if !others.is_empty() {
                    it.queue_warnings.push(format!("region_mismatch:{}", others.join(",")));
                }
            }
        }
        if it.category == "UPDATE" {
            if let Some(base_ks) = base_keystones.get(&tid) {
                if !it.keystone_sha256.is_empty() {
                    if &it.keystone_sha256 == base_ks {
                        it.marriage_status = "ok".into();
                        it.marriage_note = "Keystone matches base game".into();
                    } else {
                        it.marriage_status = "mismatch".into();
                        it.marriage_note = format!("Keystone mismatch ({} vs {}) - CE-36434-0 risk", it.keystone_sha256, base_ks);
                        it.queue_warnings.push("marriage_mismatch".into());
                    }
                }
            }
        } else if it.category == "GAME" && !it.keystone_sha256.is_empty() {
            it.marriage_status = "ok".into();
            it.marriage_note = format!("Base keystone {}", it.keystone_sha256);
        }
    }
}

fn normalize_game_name(s: &str) -> String {
    let low = s.to_ascii_lowercase();
    let mut out = String::with_capacity(low.len());
    for word in ["update", "patch", "dlc", "backport", "fix", "edition", "goty", "rus", "eng"] {
        let _ = word;
    }
    for ch in low.chars() {
        if ch.is_alphanumeric() {
            out.push(ch);
        }
    }
    for suf in ["update", "patch", "dlc", "backport"] {
        if let Some(stripped) = out.strip_suffix(suf) {
            out = stripped.to_string();
        }
    }
    out
}
