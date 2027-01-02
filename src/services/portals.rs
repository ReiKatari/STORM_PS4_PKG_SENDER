//! Dedicated PS4-Only Game Portals + 16-Connection Segmented HTTP Downloader:
//! 1. dlpsgame.com (fast multi-page HTML per-card parser + WP-JSON detail base64 decoder)
//! 2. catorrent.net (PS4 section, per-card `.short_game` parser, 2 pages in parallel)
//! 3. ps4torrent.net (all PS4, per-card `.grid-item` parser, 3 pages in parallel)
//! 4. torfiles.ru (PS4 category 57, per-card `#entryID` parser, 3 pages in parallel, filters guides)
//! 5. pshome.org (auth gate login + /for-ps4/ only via Cloudflare TLS-split bypass!)
//! Includes 5-minute TTL cache for instant tab switching and pagination.
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use base64::Engine;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use futures_util::StreamExt;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Semaphore;

use crate::models::{PortalBrowseResult, PortalDetail, PortalGame, PortalLink};
use crate::services::cf_bypass;
use crate::services::rutracker::extract_cloud_links;

const UA: &str = cf_bypass::DEFAULT_UA;
const CACHE_TTL: Duration = Duration::from_secs(300);
const MAX_CATALOG_ITEMS: usize = 2000;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalCatalogEntry {
    pub updated_at: i64,
    pub games: Vec<PortalGame>,
    #[serde(default)]
    pub next_remote_page: u32,
    #[serde(default)]
    pub total_remote_pages: u32,
    #[serde(default)]
    pub total_items_est: usize,
}

type PortalCacheKey = (String, String, u32, String);
static PORTAL_CACHE: OnceLock<RwLock<HashMap<PortalCacheKey, (Instant, Vec<PortalGame>)>>> = OnceLock::new();
static PORTAL_DISK_CACHE: OnceLock<RwLock<HashMap<String, PortalCatalogEntry>>> = OnceLock::new();
static DETAIL_CACHE: OnceLock<RwLock<HashMap<String, (Instant, PortalDetail)>>> = OnceLock::new();
const DETAIL_CACHE_TTL: Duration = Duration::from_secs(1800);

fn detail_cache() -> &'static RwLock<HashMap<String, (Instant, PortalDetail)>> {
    DETAIL_CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

/// Strips release tags, brackets, regions, and alternate titles from RuTracker / portal titles
/// to improve cross-portal and external cover matching.
pub fn clean_game_title(raw: &str) -> String {
    static BRACKET_RE: OnceLock<Regex> = OnceLock::new();
    static PAREN_RE: OnceLock<Regex> = OnceLock::new();
    static BY_AUTHOR_RE: OnceLock<Regex> = OnceLock::new();
    static EDITION_RE: OnceLock<Regex> = OnceLock::new();
    static NOISE_RE: OnceLock<Regex> = OnceLock::new();
    let bracket_re = BRACKET_RE.get_or_init(|| Regex::new(r"\[[^\]]*\]").unwrap());
    let paren_re = PAREN_RE.get_or_init(|| Regex::new(r"\([^)]*\)").unwrap());
    let by_author_re = BY_AUTHOR_RE.get_or_init(|| {
        Regex::new(r"(?i)\s+(?:repack\s+by\s+.*$|by\s+(?:cyb1k|opoisso893|fugazi|arczi|kiiwii|morpheusgames|duplex|unlimited|ps4\s*repack)\b.*$)").unwrap()
    });
    let edition_re = EDITION_RE.get_or_init(|| {
        Regex::new(r"(?i)\b(?:playstation\s*4\s+edition|game\s+of\s+the\s+year\s+edition|game\s+of\s+the\s+year|goty\s+edition|goty|definitive\s+edition|complete\s+edition|director'?s\s+cut|ultimate\s+edition|enhanced\s+edition|special\s+edition|deluxe\s+edition|anniversary\s+edition|remastered|remake|hd\s+collection|ps4\s+classics)\b").unwrap()
    });
    let noise_re = NOISE_RE.get_or_init(|| {
        Regex::new(r"(?i)\b(?:repack|fullrus|rus|eng|jpn|eur|usa|multi\d*|ps4|pkg|fpkg|backport|fix|update|dlc|psn|cusa\d{5}|v\d+\.\d+(?:\.\d+)*|\d+\.\d+\.\d+)\b").unwrap()
    });
    let pre = raw.replace('_', " ");
    let s = bracket_re.replace_all(&pre, " ");
    let s = paren_re.replace_all(&s, " ");
    let parts: Vec<&str> = s.split(['/', '|']).map(|part| part.trim()).filter(|part| part.len() >= 2).collect();
    let primary = parts
        .iter()
        .copied()
        .find(|part| part.chars().any(|c| c.is_ascii_alphabetic()) && !part.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c)))
        .or_else(|| parts.first().copied())
        .unwrap_or(s.trim());
    let s = by_author_re.replace(primary, "");
    let s = edition_re.replace_all(&s, " ");
    let s = noise_re.replace_all(&s, " ");
    let out = s
        .trim_matches(|c: char| !c.is_alphanumeric())
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if out.len() >= 3 {
        out
    } else {
        pre.trim_matches(|c: char| !c.is_alphanumeric())
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Strip WordPress thumbnail size suffix (`-300x169.jpg` -> `.jpg`) so full-resolution images load.
pub fn normalize_full_image_url(u: &str) -> String {
    static WP_THUMB_RE: OnceLock<Regex> = OnceLock::new();
    let re = WP_THUMB_RE.get_or_init(|| Regex::new(r"(?i)-\d{2,4}x\d{2,4}(\.(?:jpe?g|png|webp)(?:\?|$))").unwrap());
    re.replace(u.trim(), "$1").into_owned()
}

fn norm_title_key(s: &str) -> String {
    let cleaned = clean_game_title(s);
    let src = if cleaned.len() >= 3 { cleaned.as_str() } else { s };
    src.to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ')
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Looks up a cover URL already cached in the portal disk catalog by exact CUSA ID or strong normalized title match.
pub fn lookup_cached_cover_url(title_id: &str, title: &str) -> Option<String> {
    let tid = title_id.trim().to_ascii_uppercase();
    let has_tid = tid.len() == 9 && tid.starts_with("CUSA");
    let tkey = norm_title_key(title);
    let g = portal_disk_cache().read().ok()?;
    if has_tid {
        for entry in g.values() {
            for game in &entry.games {
                if !game.cover_url.is_empty() && game.title_id.eq_ignore_ascii_case(&tid) {
                    return Some(game.cover_url.clone());
                }
            }
        }
    }
    if tkey.len() >= 4 {
        let mut best: Option<(usize, String)> = None;
        for entry in g.values() {
            for game in &entry.games {
                if game.cover_url.is_empty() {
                    continue;
                }
                let gkey = norm_title_key(&game.title);
                if gkey == tkey {
                    return Some(game.cover_url.clone());
                }
                if gkey.len() >= 5 && (tkey.contains(&gkey) || gkey.contains(&tkey)) {
                    let score = gkey.len().min(tkey.len());
                    if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
                        best = Some((score, game.cover_url.clone()));
                    }
                }
            }
        }
        if let Some((score, u)) = best {
            if score >= 6 {
                return Some(u);
            }
        }
    }
    None
}

pub fn floor_char_boundary(s: &str, idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    let mut i = idx;
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

pub fn ceil_char_boundary(s: &str, idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    let mut i = idx;
    while i < s.len() && !s.is_char_boundary(i) {
        i += 1;
    }
    i
}

fn portal_disk_cache() -> &'static RwLock<HashMap<String, PortalCatalogEntry>> {
    PORTAL_DISK_CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn catalog_key(site: &str, sub_cat: &str) -> String {
    format!("{}:{}", site.trim().to_ascii_lowercase(), sub_cat.trim().to_ascii_lowercase())
}

pub fn load_portal_disk_cache(cache_dir: &Path) {
    let p = cache_dir.join("portals_catalog_cache.json.gz");
    let Ok(bytes) = fs::read(&p) else { return; };
    let mut gz = GzDecoder::new(&bytes[..]);
    let mut raw = String::new();
    if gz.read_to_string(&mut raw).is_err() {
        return;
    }
    if let Ok(map) = serde_json::from_str::<HashMap<String, PortalCatalogEntry>>(&raw) {
        if let Ok(mut w) = portal_disk_cache().write() {
            *w = map;
        }
    }
}

pub fn save_portal_disk_cache(cache_dir: &Path) {
    let Ok(g) = portal_disk_cache().read() else { return; };
    let Ok(json_bytes) = serde_json::to_vec(&*g) else { return; };
    drop(g);
    let _ = fs::create_dir_all(cache_dir);
    let dst = cache_dir.join("portals_catalog_cache.json.gz");
    let tmp = cache_dir.join("portals_catalog_cache.json.gz.tmp");
    let mut enc = GzEncoder::new(Vec::new(), Compression::fast());
    if enc.write_all(&json_bytes).is_ok() {
        if let Ok(compressed) = enc.finish() {
            if fs::write(&tmp, compressed).is_ok() {
                let _ = fs::rename(&tmp, &dst);
            }
        }
    }
}

pub fn get_cached_portal_catalog(site: &str, sub_cat: &str) -> (Vec<PortalGame>, i64) {
    let key = catalog_key(site, sub_cat);
    if let Ok(g) = portal_disk_cache().read() {
        if let Some(entry) = g.get(&key) {
            return (entry.games.clone(), entry.updated_at);
        }
    }
    (Vec::new(), 0)
}

/// Merges incoming portal games into the persistent disk catalog (dedups by URL, caps at 400).
/// Returns `(added_count, total_count)`. Persists to disk only when `added > 0 || updated > 0`.
pub fn merge_portal_catalog(
    site: &str,
    sub_cat: &str,
    incoming: Vec<PortalGame>,
    prepend: bool,
    cache_dir: &Path,
) -> (usize, usize) {
    if incoming.is_empty() {
        let (_, _) = get_cached_portal_catalog(site, sub_cat);
        let total = portal_disk_cache()
            .read()
            .ok()
            .and_then(|g| g.get(&catalog_key(site, sub_cat)).map(|e| e.games.len()))
            .unwrap_or(0);
        return (0, total);
    }
    let key = catalog_key(site, sub_cat);
    let now = chrono::Utc::now().timestamp();
    let (added, updated, total) = {
        let Ok(mut w) = portal_disk_cache().write() else { return (0, 0); };
        let entry = w.entry(key).or_default();
        let by_url: HashMap<String, usize> = entry
            .games
            .iter()
            .enumerate()
            .map(|(i, g)| (g.url.clone(), i))
            .collect();
        let mut seen_new: HashSet<String> = HashSet::new();
        let mut new_items = Vec::new();
        let mut added = 0usize;
        let mut updated = 0usize;
        for g in incoming {
            if let Some(&idx) = by_url.get(&g.url) {
                let dst = &mut entry.games[idx];
                if dst.cover_url.is_empty() && !g.cover_url.is_empty() {
                    dst.cover_url = g.cover_url;
                    updated += 1;
                }
                if dst.title_id.is_empty() && !g.title_id.is_empty() {
                    dst.title_id = g.title_id;
                    updated += 1;
                }
                if dst.firmware.is_empty() && !g.firmware.is_empty() {
                    dst.firmware = g.firmware;
                    updated += 1;
                }
            } else if seen_new.insert(g.url.clone()) {
                new_items.push(g);
                added += 1;
            }
        }
        if !new_items.is_empty() {
            if prepend {
                new_items.append(&mut entry.games);
                entry.games = new_items;
            } else {
                entry.games.append(&mut new_items);
            }
            if entry.games.len() > MAX_CATALOG_ITEMS {
                entry.games.truncate(MAX_CATALOG_ITEMS);
            }
        }
        if added > 0 || updated > 0 {
            entry.updated_at = now;
        }
        (added, updated, entry.games.len())
    };
    if added > 0 || updated > 0 {
        save_portal_disk_cache(cache_dir);
    }
    (added, total)
}

/// Lightweight incremental sync: fetches ONLY page 1 (1 HTTP request) for a single portal.
pub async fn sync_portal_incremental(
    site: &str,
    sub_cat: &str,
    pshome_cookie: &str,
    cache_dir: &Path,
) -> Result<(usize, usize)> {
    let fetched = match site {
        "catorrent" => {
            let (st, html) = cf_bypass::smart_fetch_text("https://catorrent.net/torrent/platform/playstation%204/", &[], "", true, 10).await?;
            if st != 200 { return Err(anyhow!("catorrent HTTP {st}")); }
            parse_catorrent_html(&html)
        }
        "ps4torrent" => {
            let (st, html) = cf_bypass::smart_fetch_text("https://ps4torrent.net/", &[], "", true, 10).await?;
            if st != 200 { return Err(anyhow!("ps4torrent HTTP {st}")); }
            parse_ps4torrent_html(&html)
        }
        "torfiles" => {
            let (st, html) = cf_bypass::smart_fetch_text("https://torfiles.ru/load/playstation/playstation_4/57", &[], "", true, 10).await?;
            if st != 200 { return Err(anyhow!("torfiles HTTP {st}")); }
            parse_torfiles_html(&html)
        }
        "dlpsgame" => {
            let (st, html) = cf_bypass::smart_fetch_text("https://dlpsgame.com/category/ps4/", &[], "", true, 10).await?;
            if st != 200 { return Err(anyhow!("dlpsgame HTTP {st}")); }
            parse_dlpsgame_html(&html)
        }
        "pshome" => {
            let base_cat = match sub_cat {
                "games" => "https://pshome.org/for-ps4/games-pkg-ps4/",
                "rip" => "https://pshome.org/for-ps4/igry-v-pkg-rip-dlya-ps4/",
                "ps2" => "https://pshome.org/for-ps4/igry-ps2-dlya-ps4/",
                "vr" => "https://pshome.org/for-ps4/igry-ps-vr-dlya-ps4/",
                "excl" => "https://pshome.org/for-ps4/igry-eksklyuzivy-dlya-ps4/",
                "two" => "https://pshome.org/for-ps4/games-for-two-for-ps4/",
                _ => "https://pshome.org/for-ps4/",
            };
            let hdrs: Vec<(&str, &str)> = if pshome_cookie.trim().is_empty() {
                Vec::new()
            } else {
                vec![("Cookie", pshome_cookie)]
            };
            let (st, html) = cf_bypass::smart_fetch_text(base_cat, &hdrs, "", true, 8).await?;
            if st != 200 { return Err(anyhow!("pshome HTTP {st}")); }
            parse_pshome_html(&html)
        }
        _ => return Err(anyhow!("Unknown portal: {site}")),
    };
    Ok(merge_portal_catalog(site, sub_cat, fetched, true, cache_dir))
}

fn portal_cache() -> &'static RwLock<HashMap<PortalCacheKey, (Instant, Vec<PortalGame>)>> {
    PORTAL_CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn cache_get(key: &PortalCacheKey) -> Option<Vec<PortalGame>> {
    let g = portal_cache().read().ok()?;
    let (ts, items) = g.get(key)?;
    if ts.elapsed() < CACHE_TTL && !items.is_empty() {
        Some(items.clone())
    } else {
        None
    }
}

fn cache_put(key: PortalCacheKey, items: Vec<PortalGame>) {
    if items.is_empty() {
        return;
    }
    if let Ok(mut w) = portal_cache().write() {
        if w.len() > 120 {
            w.retain(|_, (ts, _)| ts.elapsed() < CACHE_TTL);
        }
        w.insert(key, (Instant::now(), items));
    }
}

pub fn portal_client(cookie: &str) -> Result<reqwest::Client> {
    cf_bypass::build_doh_client("", cookie, UA, true, 12)
}

/// Dedicated streaming download client: NO short total request timeout, and NO default Cookie header
/// so session cookies never leak across cross-origin redirects.
pub fn portal_download_client() -> Result<reqwest::Client> {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(reqwest::header::USER_AGENT, UA.parse()?);
    headers.insert(
        reqwest::header::ACCEPT_LANGUAGE,
        "ru-RU,ru;q=0.9,en-US;q=0.8,en;q=0.7".parse()?,
    );
    Ok(reqwest::Client::builder()
        .default_headers(headers)
        .redirect(crate::web::ssrf_redirect_policy())
        .dns_resolver(Arc::new(cf_bypass::StormDohResolver))
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(30))
        .pool_max_idle_per_host(16)
        .tcp_nodelay(true)
        .build()?)
}

fn portal_cookie_for_url(url: &str, cookie: &str) -> String {
    if cookie.trim().is_empty() {
        return String::new();
    }
    if crate::web::site_matches_host("pshome", url)
        || crate::web::site_matches_host("dlpsgame", url)
        || crate::web::site_matches_host("rutracker", url)
    {
        cookie.trim().to_string()
    } else {
        String::new()
    }
}

fn safe_dl_filename(raw: &str) -> Option<String> {
    let base = Path::new(raw.trim()).file_name()?.to_str()?;
    let clean: String = base
        .chars()
        .filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control())
        .collect();
    let t = clean.trim().trim_matches('.');
    if t.is_empty() || t == "." || t == ".." { None } else { Some(t.to_string()) }
}

fn strip_tags(s: &str) -> String {
    static TAG_RE: OnceLock<Regex> = OnceLock::new();
    let re = TAG_RE.get_or_init(|| Regex::new(r"<[^>]+>").unwrap());
    re.replace_all(s, " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&#8211;", "-")
        .replace("&#8212;", "-")
        .replace("&#8217;", "'")
        .replace("&#8220;", "\"")
        .replace("&#8221;", "\"")
        .replace("&nbsp;", " ")
        .replace('\u{2012}', "-")
        .replace('\u{2013}', "-")
        .replace('\u{2014}', "-")
        .replace('\u{2015}', "-")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn extract_cusa(text: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)(?:^|[^A-Za-z0-9])(CUSA\d{5})(?:[^0-9]|$)").unwrap())
        .captures(text)
        .map(|c| c[1].to_ascii_uppercase())
        .unwrap_or_default()
}

fn extract_fw(text: &str) -> String {
    static CTX_RE: OnceLock<Regex> = OnceLock::new();
    static KNOWN_RE: OnceLock<Regex> = OnceLock::new();
    if let Some(c) = CTX_RE
        .get_or_init(|| {
            Regex::new(r"(?i)(?:^|[^a-zа-яё0-9])(?:fw|firmware|backport|бэкпорт|прошив\w*|по)\s*[:=\[\(\s-]{0,4}((?:[5-9]|1[0-4])\.\d{2})\b")
                .unwrap()
        })
        .captures(text)
    {
        return c[1].to_string();
    }
    let known = KNOWN_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:^|[^a-z0-9.])(5\.05|6\.72|7\.02|7\.55|8\.52|8\.84|8\.95|9\.00|9\.03|9\.60|10\.01|10\.50|11\.00|11\.50|12\.00|12\.02|12\.50|12\.52|13\.00|13\.02|13\.04|13\.18|13\.50|13\.52|14\.00|14\.04|14\.05)(?:[^0-9.]|$)")
            .unwrap()
    });
    if let Some(c) = known.captures(text) {
        let m = c.get(1).unwrap();
        let before = text[..m.start()].trim_end();
        if !before.ends_with(['v', 'V']) {
            return m.as_str().to_string();
        }
    }
    String::new()
}

pub fn extract_version(text: &str) -> String {
    static A_VER_RE: OnceLock<Regex> = OnceLock::new();
    static VER_RE: OnceLock<Regex> = OnceLock::new();
    static SZ_AFTER_RE: OnceLock<Regex> = OnceLock::new();

    if let Some(c) = A_VER_RE.get_or_init(|| Regex::new(r"-A(\d{2})(\d{2})-").unwrap()).captures(text) {
        let maj: u32 = c[1].parse().unwrap_or(0);
        let min = &c[2];
        if maj > 0 || min != "00" {
            return format!("{maj}.{min}");
        }
    }
    let known_fw = [
        "5.05","6.72","7.02","7.55","8.52","8.84","8.95","9.00","9.03","9.60",
        "10.01","10.50","11.00","11.50","12.00","12.02","12.50","12.52",
        "13.00","13.02","13.04","13.18","13.50","13.52","14.00","14.04","14.05",
    ];
    let sz_re = SZ_AFTER_RE.get_or_init(|| Regex::new(r"(?i)^\s*(?:gb|mb|гб|мб|tb|тб|kb|кб)").unwrap());
    let ver_re = VER_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:\bv(?:er(?:sion)?)?\.?\s*|update\s+|patch\s+|версия\s*[:=]?\s*|\[)(\d{1,2}\.\d{2}(?:\.\d{1,2})?)(?:\b|\])").unwrap()
    });
    for m in ver_re.captures_iter(text) {
        let full = m.get(0).unwrap();
        let ver = &m[1];
        let after_end = floor_char_boundary(text, text.len().min(full.end() + 8));
        let after = &text[full.end()..after_end];
        if sz_re.is_match(after) { continue; }
        let before_start = floor_char_boundary(text, full.start().saturating_sub(18));
        let before = text[before_start..full.start()].to_lowercase();
        static BEFORE_FW_RE: OnceLock<Regex> = OnceLock::new();
        let before_fw_re = BEFORE_FW_RE.get_or_init(|| {
            Regex::new(r"(?i)(?:^|[^a-zа-яё0-9])(?:fw|firmware|backport|бэкпорт|прошив\w*)(?:[^a-zа-яё0-9]|$)|(?:^|[^a-zа-яё0-9])по\s+$").unwrap()
        });
        if before_fw_re.is_match(&before) {
            continue;
        }
        if full.as_str().starts_with('[') && known_fw.contains(&ver) {
            continue;
        }
        return ver.to_string();
    }
    String::new()
}

pub fn extract_region(text: &str) -> String {
    static CID_RE: OnceLock<Regex> = OnceLock::new();
    static REG_RE: OnceLock<Regex> = OnceLock::new();
    if let Some(c) = CID_RE.get_or_init(|| Regex::new(r"\b(EP|UP|JP|HP|KP)\d{4}-[A-Z]{4}\d{5}").unwrap()).captures(text) {
        return match &c[1] {
            "EP" => "EUR",
            "UP" => "USA",
            "JP" => "JPN",
            "HP" | "KP" => "ASIA",
            _ => "",
        }.to_string();
    }
    let up = text.to_ascii_uppercase();
    if let Some(c) = REG_RE.get_or_init(|| Regex::new(r"[\[\(\s/_-](EUR|EU|USA|US|JPN|JP|JAPAN|ASIA|HK|RUS)[\]\)\s/_-]").unwrap()).captures(&up) {
        return match &c[1] {
            "EUR" | "EU" => "EUR",
            "USA" | "US" => "USA",
            "JPN" | "JP" | "JAPAN" => "JPN",
            "ASIA" | "HK" => "ASIA",
            "RUS" => "RUS",
            _ => "",
        }.to_string();
    }
    String::new()
}

pub fn extract_max_page(site: &str, html: &str) -> u32 {
    static PAGE_SLASH_RE: OnceLock<Regex> = OnceLock::new();
    static WP_OF_RE: OnceLock<Regex> = OnceLock::new();
    static TORFILES_RE: OnceLock<Regex> = OnceLock::new();
    static PSHOME_RE: OnceLock<Regex> = OnceLock::new();

    let mut max_p = 0u32;
    if let Some(c) = WP_OF_RE.get_or_init(|| Regex::new(r"(?i)Page\s+\d+\s+of\s+(\d+)").unwrap()).captures(html) {
        if let Ok(n) = c[1].parse::<u32>() {
            max_p = max_p.max(n);
        }
    }
    match site {
        "torfiles" => {
            for c in TORFILES_RE.get_or_init(|| Regex::new(r#"/57-(\d+)(?:["'/?#]|$)"#).unwrap()).captures_iter(html) {
                if let Ok(n) = c[1].parse::<u32>() {
                    if n <= 5000 { max_p = max_p.max(n); }
                }
            }
        }
        "pshome" => {
            for c in PSHOME_RE.get_or_init(|| Regex::new(r#"/for-ps4/(?:[^"'/]+/)?page/(\d+)/?"#).unwrap()).captures_iter(html) {
                if let Ok(n) = c[1].parse::<u32>() {
                    if n <= 5000 { max_p = max_p.max(n); }
                }
            }
        }
        _ => {}
    }
    for c in PAGE_SLASH_RE.get_or_init(|| Regex::new(r#"/page/(\d+)/?"#).unwrap()).captures_iter(html) {
        if let Ok(n) = c[1].parse::<u32>() {
            if n <= 10_000 { max_p = max_p.max(n); }
        }
    }
    max_p
}

#[derive(Debug, Default, Clone)]
pub struct RichMeta {
    pub description: String,
    pub screenshots: Vec<String>,
    pub version: String,
    pub title_id: String,
    pub region: String,
    pub firmware: String,
    pub backport_fw: String,
    pub languages: String,
    pub voice_lang: String,
    pub sub_lang: String,
    pub size_text: String,
    pub release_date: String,
    pub genre: String,
    pub developer: String,
}

fn capture_label_value(text: &str, labels: &[&str]) -> String {
    for lbl in labels {
        let pat = format!(r"(?im){}\s*[:\-]\s*([^\r\n|<]{{2,140}})", regex::escape(lbl));
        if let Ok(re) = Regex::new(&pat) {
            if let Some(c) = re.captures(text) {
                let v = strip_tags(&c[1]).trim().to_string();
                if !v.is_empty() && v.len() <= 140 {
                    return v;
                }
            }
        }
    }
    String::new()
}

pub fn extract_rich_portal_metadata(html: &str, base_url: &str, cover_url: &str) -> RichMeta {
    static HREF_IMG_RE: OnceLock<Regex> = OnceLock::new();
    static SRC_IMG_RE: OnceLock<Regex> = OnceLock::new();
    static DESC_RE: OnceLock<Regex> = OnceLock::new();
    static SZ_RE: OnceLock<Regex> = OnceLock::new();
    static BP_RE: OnceLock<Regex> = OnceLock::new();

    let mut meta = RichMeta::default();
    let plain_lines = html
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("</p>", "\n")
        .replace("</li>", "\n")
        .replace("</div>", "\n")
        .split('\n')
        .map(strip_tags)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let plain = plain_lines.as_str();

    meta.title_id = extract_cusa(html);
    meta.firmware = extract_fw(&plain);
    meta.version = extract_version(&plain);
    meta.region = extract_region(&plain);
    if let Some(c) = BP_RE.get_or_init(|| Regex::new(r"(?i)(?:backport|бэкпорт|фикс|fix)[^0-9]{0,20}((?:5\.05|6\.72|7\.02|7\.55|9\.00))").unwrap()).captures(&plain) {
        meta.backport_fw = c[1].to_string();
    }
    if let Some(c) = SZ_RE.get_or_init(|| Regex::new(r"(?i)(?:размер|size|вес)\s*[:\-]?\s*(\d+(?:[.,]\d+)?\s*(?:GB|MB|ГБ|МБ))").unwrap()).captures(&plain) {
        meta.size_text = c[1].replace(',', ".");
    }
    meta.release_date = capture_label_value(&plain, &["Дата выхода", "Год выпуска", "Release Date", "Год"]);
    meta.genre = capture_label_value(&plain, &["Жанр", "Genre", "Genres"]);
    meta.developer = capture_label_value(&plain, &["Разработчик", "Developer", "Publisher", "Издатель"]);
    meta.voice_lang = capture_label_value(&plain, &["Язык озвучки", "Озвучка", "Voice", "Audio"]);
    meta.sub_lang = capture_label_value(&plain, &["Язык субтитров", "Субтитры", "Subtitles"]);
    meta.languages = capture_label_value(&plain, &["Язык интерфейса", "Язык", "Languages", "Language"]);
    if meta.languages.is_empty() && !meta.voice_lang.is_empty() {
        meta.languages = meta.voice_lang.clone();
    }

    if let Some(c) = DESC_RE.get_or_init(|| {
        Regex::new(r#"(?is)<(?:div|section|p)[^>]*(?:itemprop=["']description["']|class=["'][^"']*(?:full-text|game-desc|entry-content|description|story_desc|f_desc)[^"']*["'])[^>]*>(.*?)</(?:div|section|p)>"#).unwrap()
    }).captures(html) {
        let cleaned = strip_tags(&c[1]);
        if cleaned.len() >= 40 {
            meta.description = cleaned.chars().take(1600).collect();
        }
    }
    if meta.description.len() < 40 {
        let best_para = plain
            .lines()
            .map(|l| l.trim())
            .filter(|l| l.len() >= 70 && !l.contains("http") && !l.to_lowercase().contains("cookie"))
            .max_by_key(|l| l.len())
            .unwrap_or("");
        if !best_para.is_empty() {
            meta.description = best_para.chars().take(1600).collect();
        }
    }

    let mut shots = Vec::new();
    let mut seen_shots = HashSet::new();
    let cover_norm = cover_url.trim().to_ascii_lowercase();
    let push_shot = |raw: &str, shots: &mut Vec<String>, seen: &mut HashSet<String>| {
        if shots.len() >= 12 { return; }
        let u = normalize_full_image_url(&abs_url(base_url, raw));
        let low = u.to_ascii_lowercase();
        if !(low.starts_with("https://") || low.starts_with("http://")) { return; }
        if low.starts_with("data:image/") || low == cover_norm { return; }
        if ["/thumbs/", "avatar", "logo", "icon", "favicon", "dleimages", "templates/", "banner", "reklam", "smiles", "emoji", "/images/game.png", "/images/tv.png", "1x1", "pixel"]
            .iter()
            .any(|bad| low.contains(bad))
        {
            return;
        }
        if seen.insert(low) {
            shots.push(u);
        }
    };
    for c in HREF_IMG_RE.get_or_init(|| Regex::new(r#"(?i)href=["']([^"'?#]+\.(?:jpe?g|png|webp)(?:\?[^"']*)?)["']"#).unwrap()).captures_iter(html) {
        push_shot(&c[1], &mut shots, &mut seen_shots);
    }
    for c in SRC_IMG_RE.get_or_init(|| Regex::new(r#"(?i)(?:data-lazy-src|data-src|src)=["']([^"'?#]+\.(?:jpe?g|png|webp)(?:\?[^"']*)?)["']"#).unwrap()).captures_iter(html) {
        push_shot(&c[1], &mut shots, &mut seen_shots);
    }
    meta.screenshots = shots;
    meta
}

pub async fn enrich_detail_with_steam(detail: &mut PortalDetail) {
    let need_shots = detail.screenshots.len() < 2;
    let need_desc = detail.description.trim().len() < 40;
    let need_meta = detail.genre.is_empty() || detail.developer.is_empty() || detail.release_date.is_empty() || detail.cover_url.is_empty();
    if !(need_shots || need_desc || need_meta) {
        return;
    }
    let clean = clean_game_title(&detail.title);
    if clean.len() < 3 {
        return;
    }
    if let Some(m) = crate::services::pkg::fetch_steam_game_media(&clean).await {
        if detail.cover_url.is_empty() && !m.cover_url.is_empty() {
            detail.cover_url = m.cover_url;
        }
        if need_desc && !m.description.is_empty() {
            detail.description = m.description;
        }
        if detail.genre.is_empty() && !m.genre.is_empty() {
            detail.genre = m.genre;
        }
        if detail.developer.is_empty() && !m.developer.is_empty() {
            detail.developer = m.developer;
        }
        if detail.release_date.is_empty() && !m.release_date.is_empty() {
            detail.release_date = m.release_date;
        }
        if need_shots {
            for s in m.screenshots {
                if detail.screenshots.len() >= 10 { break; }
                if !detail.screenshots.iter().any(|x| x.eq_ignore_ascii_case(&s)) {
                    detail.screenshots.push(s);
                }
            }
        }
    }
}

fn apply_rich_meta(detail: &mut PortalDetail, meta: RichMeta) {
    if detail.title_id.is_empty() { detail.title_id = meta.title_id; }
    if detail.firmware.is_empty() { detail.firmware = meta.firmware; }
    if detail.version.is_empty() { detail.version = meta.version; }
    if detail.region.is_empty() { detail.region = meta.region; }
    if detail.backport_fw.is_empty() { detail.backport_fw = meta.backport_fw; }
    if detail.size_text.is_empty() { detail.size_text = meta.size_text; }
    if detail.description.is_empty() { detail.description = meta.description; }
    if detail.languages.is_empty() { detail.languages = meta.languages; }
    if detail.voice_lang.is_empty() { detail.voice_lang = meta.voice_lang; }
    if detail.sub_lang.is_empty() { detail.sub_lang = meta.sub_lang; }
    if detail.release_date.is_empty() { detail.release_date = meta.release_date; }
    if detail.genre.is_empty() { detail.genre = meta.genre; }
    if detail.developer.is_empty() { detail.developer = meta.developer; }
    if detail.screenshots.is_empty() { detail.screenshots = meta.screenshots; }
}


fn abs_url(base: &str, raw: &str) -> String {
    let r = raw.trim();
    if r.is_empty() {
        return String::new();
    }
    if r.starts_with("http://") || r.starts_with("https://") {
        r.to_string()
    } else if r.starts_with("//") {
        format!("https:{r}")
    } else if r.starts_with('/') {
        format!("{}{r}", base.trim_end_matches('/'))
    } else {
        format!("{}/{r}", base.trim_end_matches('/'))
    }
}

fn is_non_game_guide(title: &str) -> bool {
    let low = title.to_lowercase();
    if low.contains("cusa") {
        return false;
    }
    let bad = [
        "инструкция по взлому",
        "как установить",
        "прошивка ps4",
        "руководство по",
        "faq по",
        "взлом playstation 4",
        "обновление по ",
    ];
    bad.iter().any(|p| low.contains(p))
}

fn is_rus_hint(text: &str) -> bool {
    let up = text.to_ascii_uppercase();
    up.contains("RUS") || up.contains("RUSSOUND") || text.contains("Рус") || text.contains("рус")
}

fn site_batch_size(site: &str) -> usize {
    match site {
        "catorrent" | "dlpsgame" => 36,
        "ps4torrent" => 45,
        "torfiles" => 28,
        "pshome" => 32,
        _ => 24,
    }
}


static REMOTE_PAGE_META: OnceLock<RwLock<HashMap<String, (Instant, u32, usize, usize)>>> = OnceLock::new();
static PS4TORRENT_SITEMAP_TOTAL: OnceLock<RwLock<(Instant, usize)>> = OnceLock::new();

fn remote_page_meta() -> &'static RwLock<HashMap<String, (Instant, u32, usize, usize)>> {
    REMOTE_PAGE_META.get_or_init(|| RwLock::new(HashMap::new()))
}

fn record_remote_meta(key: &str, total_remote_pages: u32, total_items: usize, per_remote_page: usize) {
    if total_remote_pages == 0 && total_items == 0 { return; }
    if let Ok(mut w) = remote_page_meta().write() {
        if w.len() > 64 {
            w.retain(|_, (ts, _, _, _)| ts.elapsed() < Duration::from_secs(1800));
        }
        let prev = w.get(key).cloned();
        let best_pages = prev.as_ref().map(|x| x.1.max(total_remote_pages)).unwrap_or(total_remote_pages);
        let best_items = prev.as_ref().map(|x| x.2.max(total_items)).unwrap_or(total_items);
        let per_p = if per_remote_page > 0 { per_remote_page } else { prev.map(|x| x.3).unwrap_or(18) };
        w.insert(key.to_string(), (Instant::now(), best_pages, best_items, per_p));
    }
}

fn get_remote_meta(key: &str) -> Option<(u32, usize, usize)> {
    let g = remote_page_meta().read().ok()?;
    let (ts, pages, items, per_p) = g.get(key)?;
    if ts.elapsed() < Duration::from_secs(1800) {
        Some((*pages, *items, *per_p))
    } else {
        None
    }
}

async fn ps4torrent_sitemap_total() -> usize {
    if let Some(lock) = PS4TORRENT_SITEMAP_TOTAL.get() {
        if let Ok(g) = lock.read() {
            if g.1 > 0 && g.0.elapsed() < Duration::from_secs(1800) {
                return g.1;
            }
        }
    }
    if let Ok((200, xml)) = cf_bypass::smart_fetch_text("https://ps4torrent.net/news_pages.xml", &[], "", true, 8).await {
        let cnt = xml.matches("<loc>").count();
        if cnt > 20 {
            let lock = PS4TORRENT_SITEMAP_TOTAL.get_or_init(|| RwLock::new((Instant::now(), 0)));
            if let Ok(mut w) = lock.write() {
                *w = (Instant::now(), cnt);
            }
            return cnt;
        }
    }
    0
}

fn single_page_cache() -> &'static RwLock<HashMap<(String, String, u32, String), (Instant, Vec<PortalGame>, u32, usize)>> {
    static C: OnceLock<RwLock<HashMap<(String, String, u32, String), (Instant, Vec<PortalGame>, u32, usize)>>> = OnceLock::new();
    C.get_or_init(|| RwLock::new(HashMap::new()))
}

async fn fetch_single_remote_page(site: &str, query: &str, rpage: u32, cookie: &str, sub_cat: &str, per_page: usize) -> Result<(Vec<PortalGame>, u32, usize, bool)> {
    let p = rpage.max(1);
    let q_clean = query.trim().to_string();
    let ck_key = (site.to_string(), q_clean.to_ascii_lowercase(), p, sub_cat.to_string());
    if site != "pshome" || !cookie.trim().is_empty() {
        if let Ok(g) = single_page_cache().read() {
            if let Some((ts, items, tp, ti)) = g.get(&ck_key) {
                if ts.elapsed() < Duration::from_secs(600) && !items.is_empty() {
                    return Ok((items.clone(), *tp, *ti, false));
                }
            }
        }
    }

    let (games, max_page, total_items, needs_auth) = match site {
        "dlpsgame" => {
            let ps = per_page.clamp(12, 40);
            let mut api_url = format!(
                "https://dlpsgame.com/wp-json/wp/v2/posts?categories=4370&per_page={ps}&page={p}&_fields=id,link,title,yoast_head_json,excerpt"
            );
            if !q_clean.is_empty() {
                let enc: String = url::form_urlencoded::byte_serialize(q_clean.as_bytes()).collect();
                api_url.push_str(&format!("&search={enc}"));
            }
            if let Ok((200, hdrs, raw_json)) = cf_bypass::smart_fetch_text_with_headers(&api_url, &[], 10).await {
                let wp_total = hdrs.get("x-wp-total").and_then(|s| s.trim().parse::<usize>().ok()).unwrap_or(0);
                let wp_pages = hdrs.get("x-wp-totalpages").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
                if let Ok(posts) = serde_json::from_str::<Vec<Value>>(&raw_json) {
                    let mut out = Vec::with_capacity(posts.len());
                    for post in posts {
                        let id = post.get("id").map(|v| v.to_string()).unwrap_or_default();
                        let title = strip_tags(post.pointer("/title/rendered").and_then(|v| v.as_str()).unwrap_or(""));
                        let excerpt = strip_tags(post.pointer("/excerpt/rendered").and_then(|v| v.as_str()).unwrap_or(""));
                        let link = post.get("link").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let cover = post.pointer("/yoast_head_json/og_image/0/url").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        if title.is_empty() || link.is_empty() { continue; }
                        let hay = format!("{title} {excerpt}");
                        out.push(PortalGame {
                            site: "dlpsgame".into(),
                            id,
                            title_id: extract_cusa(&hay),
                            firmware: extract_fw(&hay),
                            region: extract_region(&hay),
                            version: extract_version(&hay),
                            has_rus: is_rus_hint(&hay),
                            title,
                            url: link,
                            cover_url: cover,
                            size_text: String::new(),
                            category: "PS4".into(),
                        });
                    }
                    (out, wp_pages, wp_total, false)
                } else {
                    (Vec::new(), 0, 0, false)
                }
            } else {
                let u = if q_clean.is_empty() {
                    if p <= 1 { "https://dlpsgame.com/category/ps4/".to_string() }
                    else { format!("https://dlpsgame.com/category/ps4/page/{p}/") }
                } else {
                    let enc: String = url::form_urlencoded::byte_serialize(q_clean.as_bytes()).collect();
                    if p <= 1 { format!("https://dlpsgame.com/?s={enc}&cat=4370") }
                    else { format!("https://dlpsgame.com/page/{p}/?s={enc}&cat=4370") }
                };
                let Ok((200, html)) = cf_bypass::smart_fetch_text(&u, &[], "", true, 10).await else {
                    return Err(anyhow!("portal_unreachable"));
                };
                let mp = extract_max_page("dlpsgame", &html);
                let items = parse_dlpsgame_html(&html);
                let est = if mp > 0 { (mp as usize) * items.len().max(12) } else { items.len() };
                (items, mp, est, false)
            }
        }
        "catorrent" => {
            if q_clean.is_empty() {
                let u = if p <= 1 {
                    "https://catorrent.net/torrent/platform/playstation%204/".to_string()
                } else {
                    format!("https://catorrent.net/torrent/platform/playstation%204/page/{p}/")
                };
                let Ok((200, html)) = cf_bypass::smart_fetch_text(&u, &[], "", true, 10).await else {
                    return Err(anyhow!("portal_unreachable"));
                };
                let mp = extract_max_page("catorrent", &html);
                let items = parse_catorrent_html(&html);
                let est = if mp > 0 { (mp as usize) * items.len().max(16) } else { items.len() };
                (items, mp, est, false)
            } else {
                let client = portal_client("")?;
                let q = format!("{q_clean} ps4");
                let html = client.post("https://catorrent.net/index.php?do=search")
                    .form(&[("do", "search"), ("subaction", "search"), ("story", q.as_str())])
                    .send().await?.text().await?;
                let items = parse_catorrent_html(&html);
                let n = items.len();
                (items, 1, n, false)
            }
        }
        "ps4torrent" => {
            if q_clean.is_empty() {
                let u = if p <= 1 { "https://ps4torrent.net/".to_string() }
                        else { format!("https://ps4torrent.net/page/{p}/") };
                let (res_html, sm_total) = tokio::join!(
                    cf_bypass::smart_fetch_text(&u, &[], "", true, 10),
                    ps4torrent_sitemap_total(),
                );
                let Ok((200, html)) = res_html else {
                    return Err(anyhow!("portal_unreachable"));
                };
                let items = parse_ps4torrent_html(&html);
                let per_r = items.len().max(14);
                let html_mp = extract_max_page("ps4torrent", &html);
                let sm_pages = if sm_total > 0 { ((sm_total + per_r - 1) / per_r) as u32 } else { 0 };
                let mp = sm_pages.max(html_mp);
                let est = if sm_total > 0 { sm_total } else if mp > 0 { (mp as usize) * per_r } else { items.len() };
                (items, mp, est, false)
            } else {
                let client = portal_client("")?;
                let html = client.post("https://ps4torrent.net/index.php?do=search")
                    .form(&[("do", "search"), ("subaction", "search"), ("story", q_clean.as_str())])
                    .send().await?.text().await?;
                let items = parse_ps4torrent_html(&html);
                let n = items.len();
                (items, 1, n, false)
            }
        }
        "torfiles" => {
            if q_clean.is_empty() {
                let u = if p <= 1 {
                    "https://torfiles.ru/load/playstation/playstation_4/57".to_string()
                } else {
                    format!("https://torfiles.ru/load/playstation/playstation_4/57-{p}")
                };
                let Ok((200, html)) = cf_bypass::smart_fetch_text(&u, &[], "", true, 10).await else {
                    return Err(anyhow!("portal_unreachable"));
                };
                let mp = extract_max_page("torfiles", &html);
                let items = parse_torfiles_html(&html);
                let est = if mp > 0 { (mp as usize) * items.len().max(10) } else { items.len() };
                (items, mp, est, false)
            } else {
                let client = portal_client("")?;
                let q = format!("ps4 {q_clean}");
                let html = client.post("https://torfiles.ru/load/")
                    .form(&[("query", q.as_str())])
                    .send().await?.text().await?;
                let items = parse_torfiles_html(&html);
                let n = items.len();
                (items, 1, n, false)
            }
        }
        "pshome" => {
            let base_cat = match sub_cat {
                "games" => "https://pshome.org/for-ps4/games-pkg-ps4/",
                "rip" => "https://pshome.org/for-ps4/igry-v-pkg-rip-dlya-ps4/",
                "ps2" => "https://pshome.org/for-ps4/igry-ps2-dlya-ps4/",
                "vr" => "https://pshome.org/for-ps4/igry-ps-vr-dlya-ps4/",
                "excl" => "https://pshome.org/for-ps4/igry-eksklyuzivy-dlya-ps4/",
                "two" => "https://pshome.org/for-ps4/games-for-two-for-ps4/",
                _ => "https://pshome.org/for-ps4/",
            };
            let hdrs: Vec<(&str, &str)> = if cookie.trim().is_empty() { Vec::new() } else { vec![("Cookie", cookie)] };
            let html = if q_clean.is_empty() {
                let u = if p <= 1 { base_cat.to_string() } else { format!("{base_cat}page/{p}/") };
                let Ok((200, h)) = cf_bypass::smart_fetch_text(&u, &hdrs, "", true, 8).await else {
                    return Err(anyhow!("portal_unreachable"));
                };
                h
            } else {
                let form_body = format!(
                    "do=search&subaction=search&story={}",
                    url::form_urlencoded::byte_serialize(q_clean.as_bytes()).collect::<String>()
                );
                let mut post_hdrs = vec![
                    ("Referer", "https://pshome.org/for-ps4/"),
                    ("Content-Type", "application/x-www-form-urlencoded"),
                    ("Accept-Encoding", "gzip"),
                ];
                if !cookie.trim().is_empty() { post_hdrs.push(("Cookie", cookie)); }
                let mut found = String::new();
                for mode in [cf_bypass::TlsSplitMode::Tcp2Byte, cf_bypass::TlsSplitMode::TlsRecordSniSplit] {
                    if let Ok(resp) = cf_bypass::cf_https_request("POST", "pshome.org", "/index.php?do=search", &post_hdrs, form_body.as_bytes(), mode, 8, true).await {
                        if resp.status == 200 && !resp.body.is_empty() {
                            found = String::from_utf8_lossy(&resp.body).into_owned();
                            break;
                        }
                    }
                }
                if found.is_empty() { return Err(anyhow!("portal_unreachable")); }
                found
            };
            let items = parse_pshome_html(&html);
            if items.is_empty() && cookie.trim().is_empty() && (html.contains("name=\"login_name\"") || html.contains("login_password")) {
                return Ok((Vec::new(), 0, 0, true));
            }
            let mp = if q_clean.is_empty() { extract_max_page("pshome", &html) } else { 1 };
            let est = if mp > 0 { (mp as usize) * items.len().max(12) } else { items.len() };
            (items, mp, est, false)
        }
        _ => return Err(anyhow!("Unknown portal: {site}")),
    };

    if !needs_auth && !games.is_empty() {
        if let Ok(mut w) = single_page_cache().write() {
            if w.len() > 250 {
                w.retain(|_, (ts, _, _, _)| ts.elapsed() < Duration::from_secs(600));
                if w.len() > 250 {
                    let drop_n = w.len() / 2;
                    let mut by_age: Vec<((String, String, u32, String), std::time::Duration)> =
                        w.iter().map(|(k, (ts, _, _, _))| (k.clone(), ts.elapsed())).collect();
                    by_age.sort_by(|a, b| b.1.cmp(&a.1));
                    for (k, _) in by_age.into_iter().take(drop_n) {
                        w.remove(&k);
                    }
                }
            }
            w.insert(ck_key, (Instant::now(), games.clone(), max_page, total_items));
        }
    }
    Ok((games, max_page, total_items, needs_auth))
}

/// Fast direct random-access portal paging returning exact `totalPages`, `totalItems`, and `hasMore`.
pub async fn browse_portal_page(
    site: &str,
    query: &str,
    ui_page: u32,
    page_size: usize,
    pshome_cookie: &str,
    sub_cat: &str,
    cache_dir: &Path,
) -> Result<PortalBrowseResult> {
    let p = ui_page.max(1);
    let ps = page_size.clamp(12, 60);
    let q_clean = query.trim().to_string();
    let meta_key = format!("{site}:{sub_cat}:{}", q_clean.to_ascii_lowercase());

    if site == "dlpsgame" {
        let (games, wp_pages, wp_total, needs_auth) = fetch_single_remote_page(site, &q_clean, p, pshome_cookie, sub_cat, ps).await?;
        let total_pages = if wp_pages > 0 { wp_pages } else { ((wp_total.max(games.len()) + ps - 1) / ps).max(1) as u32 };
        let total_items = if wp_total > 0 { wp_total } else { games.len() };
        let mut updated_at = chrono::Utc::now().timestamp();
        let mut cached_total = total_items;
        if q_clean.is_empty() && !needs_auth && !games.is_empty() {
            let (_, tot) = merge_portal_catalog(site, sub_cat, games.clone(), p == 1, cache_dir);
            if let Ok(mut w) = portal_disk_cache().write() {
                if let Some(entry) = w.get_mut(&catalog_key(site, sub_cat)) {
                    entry.total_remote_pages = total_pages;
                    entry.total_items_est = total_items;
                    updated_at = entry.updated_at;
                }
            }
            save_portal_disk_cache(cache_dir);
            cached_total = tot.max(total_items);
        }
        return Ok(PortalBrowseResult {
            games,
            page: p,
            total_pages,
            total_items,
            per_page: ps,
            has_more: false,
            needs_auth,
            cached_total,
            updated_at,
            from_cache: false,
        });
    }

    if !q_clean.is_empty() {
        let (games, _, _, needs_auth) = fetch_single_remote_page(site, &q_clean, 1, pshome_cookie, sub_cat, ps).await?;
        let total_items = games.len();
        let total_pages = ((total_items.max(1) + ps - 1) / ps) as u32;
        let cp = p.min(total_pages);
        let s_idx = ((cp - 1) as usize) * ps;
        let e_idx = (s_idx + ps).min(total_items);
        let slice = if s_idx < total_items { games[s_idx..e_idx].to_vec() } else { Vec::new() };
        return Ok(PortalBrowseResult {
            games: slice,
            page: cp,
            total_pages,
            total_items,
            per_page: ps,
            has_more: cp < total_pages,
            needs_auth,
            cached_total: total_items,
            updated_at: chrono::Utc::now().timestamp(),
            from_cache: false,
        });
    }

    let per_remote_est = get_remote_meta(&meta_key).map(|x| x.2).unwrap_or_else(|| match site {
        "catorrent" => 18,
        "ps4torrent" => 14,
        "torfiles" => 10,
        "pshome" => 12,
        _ => 18,
    });
    let start_idx = ((p - 1) as usize) * ps;
    let end_idx = start_idx + ps;
    let r_first = (start_idx / per_remote_est.max(1)) as u32 + 1;
    let r_last = ((end_idx.saturating_sub(1)) / per_remote_est.max(1)) as u32 + 1;

    let (games_out, max_rp, total_est, needs_auth, actual_per_r) = if r_first == r_last {
        let (g1, mp1, te1, na1) = fetch_single_remote_page(site, "", r_first, pshome_cookie, sub_cat, ps).await?;
        let per_r = if r_first == 1 && g1.len() >= 6 { g1.len() } else { per_remote_est };
        (g1, mp1, te1, na1, per_r)
    } else {
        let r_cap = r_last.min(r_first + 5);
        let pages: Vec<u32> = (r_first..=r_cap).collect();
        let mut results: Vec<Result<(Vec<PortalGame>, u32, usize, bool)>> = Vec::with_capacity(pages.len());
        for chunk in pages.chunks(3) {
            let mut futs = Vec::with_capacity(chunk.len());
            for &rp in chunk {
                futs.push(fetch_single_remote_page(site, "", rp, pshome_cookie, sub_cat, ps));
            }
            for res in futures_util::future::join_all(futs).await {
                results.push(res);
            }
        }
        let mut iter = results.into_iter();
        let (g1, mut mp, mut te, mut na) = iter.next().unwrap_or(Ok((Vec::new(), 0, 0, false)))?;
        let per_r = if r_first == 1 && g1.len() >= 6 { g1.len() } else { per_remote_est };
        let mut seen = HashSet::new();
        let mut merged = Vec::with_capacity(g1.len() * pages.len());
        for g in g1 {
            if seen.insert(g.url.clone()) { merged.push(g); }
        }
        for res in iter {
            if let Ok((gi, mpi, tei, nai)) = res {
                mp = mp.max(mpi);
                te = te.max(tei);
                na = na || nai;
                for g in gi {
                    if seen.insert(g.url.clone()) { merged.push(g); }
                }
            }
        }
        (merged, mp, te, na, per_r)
    };

    if needs_auth {
        return Ok(PortalBrowseResult {
            games: Vec::new(), page: p, total_pages: 1, total_items: 0, per_page: ps,
            has_more: false, needs_auth: true, cached_total: 0, updated_at: 0, from_cache: false,
        });
    }

    if max_rp > 0 || total_est > 0 {
        record_remote_meta(&meta_key, max_rp, total_est, actual_per_r);
    }
    let (best_rp, best_te, best_per) = get_remote_meta(&meta_key).unwrap_or((max_rp, total_est, actual_per_r));
    let total_items = if best_te > 0 { best_te } else if best_rp > 0 { (best_rp as usize) * best_per } else { games_out.len() };
    let total_pages = ((total_items.max(games_out.len()).max(1) + ps - 1) / ps) as u32;
    let has_more = best_rp == 0 && games_out.len() >= ps;

    let base_offset = ((r_first - 1) as usize) * actual_per_r;
    let local_start = start_idx.saturating_sub(base_offset);
    let page_slice: Vec<PortalGame> = if local_start < games_out.len() {
        let local_end = (local_start + ps).min(games_out.len());
        games_out[local_start..local_end].to_vec()
    } else {
        games_out.into_iter().take(ps).collect()
    };

    let mut updated_at = chrono::Utc::now().timestamp();
    let mut cached_total = total_items;
    if !page_slice.is_empty() {
        let (_, tot) = merge_portal_catalog(site, sub_cat, page_slice.clone(), p == 1, cache_dir);
        if let Ok(mut w) = portal_disk_cache().write() {
            if let Some(entry) = w.get_mut(&catalog_key(site, sub_cat)) {
                entry.total_remote_pages = best_rp;
                entry.total_items_est = total_items;
                updated_at = entry.updated_at;
            }
        }
        save_portal_disk_cache(cache_dir);
        cached_total = tot.max(total_items);
    }

    Ok(PortalBrowseResult {
        games: page_slice,
        page: p,
        total_pages,
        total_items,
        per_page: ps,
        has_more,
        needs_auth: false,
        cached_total,
        updated_at,
        from_cache: false,
    })
}

pub async fn browse_portal_cached(
    site: &str,
    query: &str,
    page: u32,
    pshome_cookie: &str,
    sub_cat: &str,
    cache_dir: &Path,
    page_size: usize,
) -> Result<(Vec<PortalGame>, bool, usize, i64, bool)> {
    let p = page.max(1);
    let ps = page_size.clamp(12, 80);
    let q_clean = query.trim().to_string();
    let is_empty_q = q_clean.is_empty();

    if is_empty_q {
        let (cached_all, updated_at, stored_next_page) = {
            let key = catalog_key(site, sub_cat);
            if let Ok(g) = portal_disk_cache().read() {
                if let Some(entry) = g.get(&key) {
                    (entry.games.clone(), entry.updated_at, entry.next_remote_page)
                } else {
                    (Vec::new(), 0, 0)
                }
            } else {
                (Vec::new(), 0, 0)
            }
        };
        let win_start = ((p - 1) as usize) * ps;
        let win_end = win_start + ps;
        if win_start < cached_all.len() {
            let end = win_end.min(cached_all.len());
            let slice = cached_all[win_start..end].to_vec();
            return Ok((slice, false, cached_all.len(), updated_at, true));
        }

        let remote_page = if stored_next_page > 0 {
            stored_next_page
        } else if cached_all.is_empty() || cached_all.len() < site_batch_size(site) {
            1
        } else {
            ((cached_all.len() / site_batch_size(site)) as u32).max(1) + 1
        };
        let (games, needs_auth) = browse_portal(site, "", remote_page, pshome_cookie, sub_cat).await?;
        let mut cached_total = cached_all.len();
        let mut out_updated = updated_at;
        if !needs_auth && !games.is_empty() {
            let (_, tot) = merge_portal_catalog(site, sub_cat, games.clone(), remote_page == 1, cache_dir);
            if let Ok(mut w) = portal_disk_cache().write() {
                if let Some(entry) = w.get_mut(&catalog_key(site, sub_cat)) {
                    entry.next_remote_page = remote_page + 1;
                    out_updated = entry.updated_at;
                }
            }
            save_portal_disk_cache(cache_dir);
            cached_total = tot;
        }
        return Ok((games, needs_auth, cached_total, out_updated, false));
    }

    let (games, needs_auth) = browse_portal(site, &q_clean, p, pshome_cookie, sub_cat).await?;
    let cached_total = games.len();
    let updated_at = chrono::Utc::now().timestamp();
    Ok((games, needs_auth, cached_total, updated_at, false))
}

pub async fn browse_portal(
    site: &str,
    query: &str,
    page: u32,
    pshome_cookie: &str,
    sub_cat: &str,
) -> Result<(Vec<PortalGame>, bool)> {
    let p = page.max(1);
    let q_clean = query.trim().to_string();
    let cache_key = (site.to_string(), q_clean.to_ascii_lowercase(), p, sub_cat.to_string());
    if site != "pshome" || !pshome_cookie.trim().is_empty() {
        if let Some(hit) = cache_get(&cache_key) {
            return Ok((hit, false));
        }
    }

    let res = match site {
        "catorrent" => Ok((browse_catorrent(&q_clean, p).await?, false)),
        "ps4torrent" => Ok((browse_ps4torrent(&q_clean, p).await?, false)),
        "torfiles" => Ok((browse_torfiles(&q_clean, p).await?, false)),
        "pshome" => browse_pshome(&q_clean, p, pshome_cookie, sub_cat).await,
        "dlpsgame" => Ok((browse_dlpsgame(&q_clean, p).await?, false)),
        _ => Err(anyhow!("Unknown portal: {site}")),
    }?;

    if !res.1 && !res.0.is_empty() {
        cache_put(cache_key, res.0.clone());
    }
    Ok(res)
}

pub async fn fetch_portal_detail(site: &str, url: &str, pshome_cookie: &str, dlps_cookie: &str) -> Result<PortalDetail> {
    if !crate::web::site_matches_host(site, url) || crate::web::is_ssrf_blocked_async(url).await {
        return Err(anyhow!("Blocked portal detail URL outside expected host"));
    }
    let dkey = format!("{site}:{url}");
    if let Ok(g) = detail_cache().read() {
        if let Some((ts, cached)) = g.get(&dkey) {
            if ts.elapsed() < DETAIL_CACHE_TTL {
                return Ok(cached.clone());
            }
        }
    }
    let res = match site {
        "catorrent" => detail_catorrent(url).await,
        "ps4torrent" => detail_ps4torrent(url).await,
        "torfiles" => detail_torfiles(url).await,
        "pshome" => detail_pshome(url, pshome_cookie).await,
        "dlpsgame" => detail_dlpsgame(url, dlps_cookie).await,
        _ => Err(anyhow!("Unknown portal: {site}")),
    }?;
    if !res.needs_auth && !res.links.is_empty() {
        if let Ok(mut w) = detail_cache().write() {
            if w.len() > 200 {
                w.retain(|_, (ts, _)| ts.elapsed() < DETAIL_CACHE_TTL);
                if w.len() > 200 {
                    let oldest = w.iter().min_by_key(|(_, (ts, _))| *ts).map(|(k, _)| k.clone());
                    if let Some(k) = oldest { w.remove(&k); }
                }
            }
            w.insert(dkey, (Instant::now(), res.clone()));
        }
    }
    Ok(res)
}

// ---------- 1. catorrent.net (PS4 ONLY, per-card `.short_game` parser, 2 pages parallel) ----------
pub fn parse_catorrent_html(html: &str) -> Vec<PortalGame> {
    static LINK_RE: OnceLock<Regex> = OnceLock::new();
    static IMG_RE: OnceLock<Regex> = OnceLock::new();
    static TITLE_RE: OnceLock<Regex> = OnceLock::new();
    static SZ_RE: OnceLock<Regex> = OnceLock::new();

    let link_re = LINK_RE.get_or_init(|| Regex::new(r#"(?is)href=["'](https://catorrent\.net/[^"']*/\d+-[^"']+\.html)["']"#).unwrap());
    let img_re = IMG_RE.get_or_init(|| Regex::new(r#"(?is)(?:data-src|src)=["']((?:https://catorrent\.net)?/uploads/posts/[^"']+)["']"#).unwrap());
    let title_re = TITLE_RE.get_or_init(|| Regex::new(r#"(?is)(?:class=["'][^"']*short_game_name[^"']*["'][^>]*>|alt=["'])([^"'<]{2,180})"#).unwrap());
    let sz_re = SZ_RE.get_or_init(|| Regex::new(r"(?i)(\d+(?:[.,]\d+)?\s*(?:GB|MB|ГБ|МБ))").unwrap());

    let mut out = Vec::new();
    for block in html.split(r#"class="short_game""#).skip(1) {
        let end = block.find(r#"class="short_game""#).unwrap_or(block.len().min(3200));
        let card = &block[..floor_char_boundary(block, end.min(3200))];
        let Some(u_cap) = link_re.captures(card) else { continue };
        let url = u_cap[1].to_string();
        let cover = img_re.captures(card).map(|c| abs_url("https://catorrent.net", &c[1])).unwrap_or_default();
        let title = title_re
            .captures(card)
            .map(|c| strip_tags(&c[1]))
            .filter(|t| t.len() >= 2)
            .unwrap_or_else(|| {
                let slug = url.rsplit('/').next().unwrap_or("").trim_end_matches(".html");
                let cleaned = Regex::new(r"^\d+-").unwrap().replace(slug, "");
                cleaned.replace('-', " ")
            });
        if title.len() < 2 || is_non_game_guide(&title) { continue; }
        let size_text = sz_re.captures(card).map(|c| c[1].replace(',', ".")).unwrap_or_default();
        let card_meta = format!("{title} {}", strip_tags(card));
        out.push(PortalGame {
            site: "catorrent".into(),
            id: url.clone(),
            title_id: extract_cusa(&card_meta),
            firmware: extract_fw(&card_meta),
            version: extract_version(&card_meta),
            has_rus: true,
            title,
            url,
            cover_url: cover,
            size_text,
            region: extract_region(&card_meta),
            category: "PS4".into(),
        });
    }
    out
}

async fn browse_catorrent(query: &str, page: u32) -> Result<Vec<PortalGame>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    if query.trim().is_empty() {
        let p1 = (page - 1) * 2 + 1;
        let p2 = p1 + 1;
        let u1 = if p1 <= 1 {
            "https://catorrent.net/torrent/platform/playstation%204/".to_string()
        } else {
            format!("https://catorrent.net/torrent/platform/playstation%204/page/{p1}/")
        };
        let u2 = format!("https://catorrent.net/torrent/platform/playstation%204/page/{p2}/");
        let (r1, r2) = tokio::join!(
            cf_bypass::smart_fetch_text(&u1, &[], "", true, 10),
            cf_bypass::smart_fetch_text(&u2, &[], "", true, 10),
        );
        for res in [r1, r2] {
            if let Ok((200, html)) = res {
                for g in parse_catorrent_html(&html) {
                    if seen.insert(g.url.clone()) {
                        out.push(g);
                    }
                }
            }
        }
        if out.is_empty() {
            let client = portal_client("")?;
            let html = client.get(&u1).send().await?.text().await?;
            for g in parse_catorrent_html(&html) {
                if seen.insert(g.url.clone()) { out.push(g); }
            }
        }
    } else {
        let client = portal_client("")?;
        let q = format!("{} ps4", query.trim());
        let html = client
            .post("https://catorrent.net/index.php?do=search")
            .form(&[("do", "search"), ("subaction", "search"), ("story", q.as_str())])
            .send()
            .await?
            .text()
            .await?;
        for g in parse_catorrent_html(&html) {
            if seen.insert(g.url.clone()) { out.push(g); }
        }
    }
    Ok(out)
}

fn parse_part_role_and_index(text: &str, url: &str) -> (String, u32) {
    let hay = format!("{text} {url}");
    let low = hay.to_lowercase();
    let part_index = {
        static RE_PART: OnceLock<Regex> = OnceLock::new();
        static RE_DOT: OnceLock<Regex> = OnceLock::new();
        let p_re = RE_PART.get_or_init(|| Regex::new(r"(?i)(?:part|часть|vol(?:ume)?|том)[\s._-]*(\d{1,3})").unwrap());
        let d_re = RE_DOT.get_or_init(|| Regex::new(r"(?i)\.(\d{3})(?:$|[?#])").unwrap());
        p_re.captures(&hay)
            .and_then(|c| c[1].parse::<u32>().ok())
            .or_else(|| d_re.captures(url).and_then(|c| c[1].parse::<u32>().ok()))
            .unwrap_or(0)
    };
    let role = if low.contains("backport") || low.contains("бэкпорт") || low.contains("фикс") || low.contains("fix ") || low.contains("[fix") {
        "backport"
    } else if low.contains("dlc") || low.contains("дополнен") {
        "dlc"
    } else if low.contains("update") || low.contains("patch") || low.contains("обновлен") || low.contains("патч") {
        "update"
    } else if part_index > 0 {
        "part"
    } else if low.contains("base") || low.contains("основн") || low.contains("игра") || low.contains("game") {
        "base"
    } else {
        "bundle"
    };
    (role.to_string(), part_index)
}

fn extract_size_hint(text: &str) -> String {
    static SZ_RE: OnceLock<Regex> = OnceLock::new();
    SZ_RE.get_or_init(|| Regex::new(r"(?i)(\d+(?:[.,]\d+)?\s*(?:GB|MB|ГБ|МБ|TB|ТБ))").unwrap())
        .captures(text)
        .map(|c| c[1].replace(',', "."))
        .unwrap_or_default()
}

fn detect_cloud_provider(url: &str) -> Option<(&'static str, bool)> {
    let low = url.to_ascii_lowercase();
    let table: &[(&str, &str, bool)] = &[
        ("disk.yandex.", "Yandex.Disk", false),
        ("cloud.mail.ru", "Mail.ru Cloud", false),
        ("drive.google.com", "Google Drive", false),
        ("mega.nz", "MEGA", false),
        ("mediafire.com", "MediaFire", false),
        ("dropbox.com", "Dropbox", false),
        ("pixeldrain.com", "PixelDrain", false),
        ("gofile.io", "GoFile", false),
        ("vikingfile.com", "VikingFile", false),
        ("buzzheavier.com", "BuzzHeavier", false),
        ("1fichier.com", "1Fichier", false),
        ("wdfiles.ru", "WDfiles", false),
        ("workupload.com", "WorkUpload", false),
        ("terabox", "Terabox", false),
        ("qiwi.gg", "Qiwi.gg", false),
        ("send.cm", "Send.cm", false),
        ("github.com/", "GitHub Releases", false),
        ("filecrypt.", "Filecrypt", true),
        ("downloadgameps3.net", "DLPS Mirror (Browser Check)", true),
        ("ouo.", "Ouo Mirror (Browser Check)", true),
    ];
    for &(needle, name, browser_check) in table {
        if low.contains(needle) {
            if needle == "github.com/" && !low.contains("/releases/") {
                continue;
            }
            return Some((name, browser_check));
        }
    }
    None
}

#[inline]
fn has_numeric_split_ext(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 4 && b[b.len() - 4] == b'.' && b[b.len() - 3..].iter().all(|c| c.is_ascii_digit())
}

fn classify_link_kind(url: &str, label: &str, is_browser_page: bool) -> &'static str {
    let u_low = url.to_ascii_lowercase();
    let l_low = label.to_lowercase();
    let u_path = u_low.split(['?', '#']).next().unwrap_or(&u_low);
    if is_browser_page {
        return "page";
    }
    if u_low.starts_with("magnet:") {
        return "magnet";
    }
    if u_path.ends_with(".torrent") || l_low.contains(".torrent") || l_low.contains("торрент") || l_low.contains("torrent") {
        return "torrent";
    }
    let has_part_ext = (u_path.contains(".part") && u_path.ends_with(".rar")) || has_numeric_split_ext(u_path);
    if has_part_ext || l_low.contains(".part") || l_low.contains("part ") || l_low.contains("часть ") {
        return "multipart";
    }
    if u_path.ends_with(".pkg") || l_low.contains(".pkg") {
        return "pkg";
    }
    if matches!(u_path.rsplit('.').next(), Some("zip" | "rar" | "7z" | "tar" | "zst" | "gz" | "bz2" | "xz" | "lz4"))
        || l_low.contains(".zip")
        || l_low.contains(".rar")
        || l_low.contains(".7z")
        || l_low.contains("архив")
        || l_low.contains("archive")
    {
        return "archive";
    }
    if detect_cloud_provider(url).is_some() {
        return "cloud";
    }
    "direct"
}

fn nearest_section_context(html: &str, byte_pos: usize) -> String {
    let start = ceil_char_boundary(html, byte_pos.saturating_sub(420));
    let end = floor_char_boundary(html, byte_pos);
    let slice = if start <= end { &html[start..end] } else { "" };
    static SEC_RE: OnceLock<Regex> = OnceLock::new();
    let re = SEC_RE.get_or_init(|| {
        Regex::new(r#"(?is)<(?:h[1-5]|strong|b|summary|caption)[^>]*>(.*?)</(?:h[1-5]|strong|b|summary|caption)>|class=["'][^"']*(?:title_spoiler|spoiler_title)[^"']*["'][^>]*>([^<]+)"#).unwrap()
    });
    let mut best = String::new();
    for cap in re.captures_iter(slice) {
        let raw = cap.get(1).or_else(|| cap.get(2)).map(|m| m.as_str()).unwrap_or("");
        let clean = strip_tags(raw);
        if clean.len() >= 2 && clean.len() <= 140 {
            best = clean;
        }
    }
    best
}

/// Unified structured link extractor supporting multi-source, multi-archive, multi-part,
/// multi-PKG, DLE attachments, Torfiles downloads, magnets, and 18+ cloud hosters.
pub fn extract_structured_portal_links(html: &str, base_url: &str, site: &str) -> (Vec<PortalLink>, bool) {
    static A_RE: OnceLock<Regex> = OnceLock::new();
    static DLE_DL_RE: OnceLock<Regex> = OnceLock::new();
    static GO_RE: OnceLock<Regex> = OnceLock::new();
    static MAG_RE: OnceLock<Regex> = OnceLock::new();
    static TORF_RE: OnceLock<Regex> = OnceLock::new();

    let a_re = A_RE.get_or_init(|| Regex::new(r#"(?is)<a[^>]+href=["']([^"'#]+)["'][^>]*>(.*?)</a>"#).unwrap());
    let dle_re = DLE_DL_RE.get_or_init(|| Regex::new(r"(?i)/index\.php\?do=download&(?:amp;)?id=(\d+)").unwrap());
    let go_re = GO_RE.get_or_init(|| Regex::new(r"do=go&(?:amp;)?url=([A-Za-z0-9%+/=_-]+)").unwrap());
    let mag_re = MAG_RE.get_or_init(|| Regex::new(r#"magnet:\?xt=urn:btih:[A-Za-z0-9]+[^"'<\s]*"#).unwrap());
    let torf_re = TORF_RE.get_or_init(|| Regex::new(r"(?i)/load/0-0-0-\d+-20").unwrap());

    let mut links: Vec<PortalLink> = Vec::new();
    let mut needs_browser = false;
    let mut seen = HashSet::<String>::new();

    let push_link = |links: &mut Vec<PortalLink>, seen: &mut HashSet<String>, mut link: PortalLink| {
        link.url = link.url.replace("&amp;", "&").trim().to_string();
        if link.url.is_empty() || !seen.insert(link.url.clone()) {
            return;
        }
        links.push(link);
    };

    for m_cap in a_re.captures_iter(html) {
        let full = m_cap.get(0).unwrap();
        let raw_href = m_cap[1].replace("&amp;", "&");
        let label_clean = strip_tags(&m_cap[2]);
        let sec_ctx = nearest_section_context(html, full.start());
        let ctx_combined = if sec_ctx.is_empty() { label_clean.clone() } else { format!("{sec_ctx} {label_clean}") };

        // Decode DLE redirector `do=go&url=<base64>`
        let resolved_url = if let Some(gc) = go_re.captures(&raw_href) {
            let enc = url::form_urlencoded::parse(format!("u={}", &gc[1]).as_bytes())
                .next()
                .map(|(_, v)| v.to_string())
                .unwrap_or_default();
            if let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(enc.trim()) {
                let dec = String::from_utf8_lossy(&raw).trim().to_string();
                if dec.starts_with("http") { dec } else { abs_url(base_url, &raw_href) }
            } else {
                abs_url(base_url, &raw_href)
            }
        } else if raw_href.starts_with("magnet:") {
            raw_href.clone()
        } else {
            abs_url(base_url, &raw_href)
        };

        let low = resolved_url.to_ascii_lowercase();
        if low.contains("guide-download") || low.contains("jdownload") || low.contains("blogger.googleusercontent") {
            continue;
        }

        if let Some(dc) = dle_re.captures(&resolved_url) {
            let id = &dc[1];
            let clean_url = format!("{}/index.php?do=download&id={id}", base_url.trim_end_matches('/'));
            let lbl = if label_clean.len() >= 2 { label_clean.clone() } else { format!("File #{id}") };
            let raw_kind = classify_link_kind(&clean_url, &ctx_combined, false);
            let kind = if raw_kind == "direct" { "torrent" } else { raw_kind };
            let (role, idx) = parse_part_role_and_index(&ctx_combined, &clean_url);
            let size_hint = extract_size_hint(&ctx_combined);
            let group = if kind == "torrent" {
                format!("{site} (Torrent)")
            } else {
                format!("{site} (Files)")
            };
            push_link(&mut links, &mut seen, PortalLink {
                label: lbl,
                url: clean_url,
                kind: kind.into(),
                provider: site.into(),
                group,
                part_role: role,
                part_index: idx,
                size_hint,
            });
            continue;
        }

        if torf_re.is_match(&resolved_url) {
            let lbl = if label_clean.len() >= 2 { label_clean.clone() } else { "Torrent File".into() };
            let (role, idx) = parse_part_role_and_index(&ctx_combined, &resolved_url);
            push_link(&mut links, &mut seen, PortalLink {
                label: lbl,
                url: resolved_url,
                kind: "torrent".into(),
                provider: "torfiles.ru".into(),
                group: "torfiles.ru (Torrent)".into(),
                part_role: role,
                part_index: idx,
                size_hint: extract_size_hint(&ctx_combined),
            });
            continue;
        }

        if low.starts_with("magnet:") {
            let (role, idx) = parse_part_role_and_index(&ctx_combined, &resolved_url);
            push_link(&mut links, &mut seen, PortalLink {
                label: if label_clean.len() >= 2 { label_clean } else { "Magnet".into() },
                url: resolved_url,
                kind: "magnet".into(),
                provider: "Magnet".into(),
                group: "Torrent / Magnet".into(),
                part_role: role,
                part_index: idx,
                size_hint: extract_size_hint(&ctx_combined),
            });
            continue;
        }

        let cloud_hit = detect_cloud_provider(&resolved_url);
        let u_path = low.split(['?', '#']).next().unwrap_or(&low);
        let is_direct_file = u_path.ends_with(".pkg")
            || u_path.ends_with(".torrent")
            || u_path.ends_with(".zip")
            || u_path.ends_with(".rar")
            || u_path.ends_with(".7z")
            || u_path.ends_with(".tar.gz")
            || u_path.ends_with(".tar.zst")
            || has_numeric_split_ext(u_path);

        if let Some((provider, browser_check)) = cloud_hit {
            if browser_check {
                needs_browser = true;
            }
            let kind = classify_link_kind(&resolved_url, &ctx_combined, browser_check);
            let (role, idx) = parse_part_role_and_index(&ctx_combined, &resolved_url);
            let lbl = if label_clean.len() >= 2 { label_clean } else { provider.into() };
            push_link(&mut links, &mut seen, PortalLink {
                label: lbl,
                url: resolved_url,
                kind: kind.into(),
                provider: provider.into(),
                group: provider.into(),
                part_role: role,
                part_index: idx,
                size_hint: extract_size_hint(&ctx_combined),
            });
        } else if is_direct_file {
            let kind = classify_link_kind(&resolved_url, &ctx_combined, false);
            let (role, idx) = parse_part_role_and_index(&ctx_combined, &resolved_url);
            let host = url::Url::parse(&resolved_url)
                .ok()
                .and_then(|u| u.host_str().map(String::from))
                .unwrap_or_else(|| site.to_string());
            let fallback_name = resolved_url
                .rsplit('/')
                .next()
                .unwrap_or("file")
                .split(['?', '#'])
                .next()
                .unwrap_or("file")
                .to_string();
            let lbl = if label_clean.len() >= 2 { label_clean } else { fallback_name };
            push_link(&mut links, &mut seen, PortalLink {
                label: lbl,
                url: resolved_url,
                kind: kind.into(),
                provider: host.clone(),
                group: host,
                part_role: role,
                part_index: idx,
                size_hint: extract_size_hint(&ctx_combined),
            });
        }
    }

    // Standalone magnet URLs not wrapped in <a>
    for m in mag_re.find_iter(html) {
        let u = m.as_str().replace("&amp;", "&");
        push_link(&mut links, &mut seen, PortalLink {
            label: "Magnet".into(),
            url: u,
            kind: "magnet".into(),
            provider: "Magnet".into(),
            group: "Torrent / Magnet".into(),
            part_role: "bundle".into(),
            part_index: 0,
            size_hint: String::new(),
        });
    }

    // Standalone cloud links not wrapped in <a>
    for c in extract_cloud_links(html) {
        let kind = classify_link_kind(&c.url, &c.provider, false);
        let (role, idx) = parse_part_role_and_index(&c.provider, &c.url);
        push_link(&mut links, &mut seen, PortalLink {
            label: c.provider.clone(),
            url: c.url,
            kind: kind.into(),
            provider: c.provider.clone(),
            group: c.provider,
            part_role: role,
            part_index: idx,
            size_hint: String::new(),
        });
    }

    // Sort multi-part items numerically within each group while preserving group order
    links.sort_by(|a, b| {
        a.group
            .cmp(&b.group)
            .then_with(|| a.part_index.cmp(&b.part_index))
    });

    (links, needs_browser)
}

pub fn parse_content_disposition_filename(header_val: &str) -> Option<String> {
    let clean = |s: &str| -> Option<String> {
        let base = s.trim().trim_matches('"').trim_matches('\'');
        let last = base.rsplit(['/', '\\']).next().unwrap_or(base);
        let safe: String = last
            .chars()
            .filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control())
            .collect();
        let trimmed = safe.trim().trim_matches('.').to_string();
        if trimmed.len() >= 3 { Some(trimmed) } else { None }
    };
    static RE_STAR: OnceLock<Regex> = OnceLock::new();
    static RE_PLAIN: OnceLock<Regex> = OnceLock::new();
    if let Some(c) = RE_STAR
        .get_or_init(|| Regex::new(r#"(?i)filename\*\s*=\s*(?:UTF-8|utf-8)''([^;\s]+)"#).unwrap())
        .captures(header_val)
    {
        let decoded = url::form_urlencoded::parse(format!("f={}", &c[1]).as_bytes())
            .next()
            .map(|(_, v)| v.to_string())
            .unwrap_or_else(|| c[1].to_string());
        if let Some(name) = clean(&decoded) {
            return Some(name);
        }
    }
    if let Some(c) = RE_PLAIN
        .get_or_init(|| Regex::new(r#"(?i)filename\s*=\s*(?:"([^"]+)"|([^;\s]+))"#).unwrap())
        .captures(header_val)
    {
        let raw = c.get(1).or_else(|| c.get(2)).map(|m| m.as_str()).unwrap_or("");
        if let Some(name) = clean(raw) {
            return Some(name);
        }
    }
    None
}

pub fn sniff_magic_extension(path: &Path) -> Option<&'static str> {
    use std::io::Read;
    let mut f = File::open(path).ok()?;
    let mut buf = [0u8; 4096];
    let n = f.read(&mut buf).ok()?;
    let b = &buf[..n];
    if b.len() >= 4 && &b[..4] == b"\x7FCNT" {
        return Some("pkg");
    }
    if b.len() >= 4 && (&b[..4] == b"PK\x03\x04" || &b[..4] == b"PK\x05\x06") {
        return Some("zip");
    }
    if b.len() >= 6 && &b[..6] == b"7z\xBC\xAF\x27\x1C" {
        return Some("7z");
    }
    if b.len() >= 7 && &b[..7] == b"Rar!\x1A\x07\x00" {
        return Some("rar");
    }
    if b.len() >= 8 && &b[..8] == b"Rar!\x1A\x07\x01\x00" {
        return Some("rar");
    }
    if b.len() >= 20 && b[0] == b'd' && b.windows(6).any(|w| w == b"4:info") {
        return Some("torrent");
    }
    None
}

async fn detail_catorrent(url: &str) -> Result<PortalDetail> {
    let (_, html) = cf_bypass::smart_fetch_text(
        url,
        &[("Referer", "https://catorrent.net/torrent/platform/playstation%204/")],
        "",
        true,
        12,
    ).await?;
    let h1 = Regex::new(r"(?is)<h1[^>]*>(.*?)</h1>")?.captures(&html).map(|c| strip_tags(&c[1])).unwrap_or_default();
    let cover = Regex::new(r#"(?:data-src|src)=["']((?:https://catorrent\.net)?/uploads/posts/[^"']+)["']"#)?
        .captures(&html).map(|c| abs_url("https://catorrent.net", &c[1])).unwrap_or_default();
    let (links, needs_browser) = extract_structured_portal_links(&html, "https://catorrent.net", "catorrent.net");
    let meta = extract_rich_portal_metadata(&html, "https://catorrent.net", &cover);
    let mut detail = PortalDetail {
        site: "catorrent".into(),
        title: h1,
        url: url.into(),
        cover_url: cover,
        links,
        needs_auth: false,
        needs_browser_check: needs_browser,
        ..Default::default()
    };
    apply_rich_meta(&mut detail, meta);
    enrich_detail_with_steam(&mut detail).await;
    Ok(detail)
}

// ---------- 2. ps4torrent.net (ALL PS4, per-card `.grid-item` parser, 3 pages parallel) ----------
fn parse_ps4torrent_html(html: &str) -> Vec<PortalGame> {
    static CARD_RE: OnceLock<Regex> = OnceLock::new();
    static IMG_RE: OnceLock<Regex> = OnceLock::new();
    static TITLE_RE: OnceLock<Regex> = OnceLock::new();
    static META_RE: OnceLock<Regex> = OnceLock::new();

    let card_re = CARD_RE.get_or_init(|| {
        Regex::new(r#"(?is)<a[^>]+href=["'](https://ps4torrent\.net/\d+-[^"']+\.html)["'][^>]*class=["'][^"']*grid-item[^"']*["'][^>]*>(.*?)</a>"#).unwrap()
    });
    let img_re = IMG_RE.get_or_init(|| Regex::new(r#"(?:data-src|src)=["']((?:https://ps4torrent\.net)?/uploads/posts/[^"']+)["']"#).unwrap());
    let title_re = TITLE_RE.get_or_init(|| Regex::new(r#"(?is)class=["']item__title["'][^>]*>(.*?)</div>"#).unwrap());
    let meta_re = META_RE.get_or_init(|| Regex::new(r"(?i)(\d+(?:[.,]\d+)?\s*(?:GB|MB|ГБ|МБ))").unwrap());

    let mut out = Vec::new();
    for cap in card_re.captures_iter(html) {
        let url = cap[1].to_string();
        let body = &cap[2];
        let cover = img_re.captures(body).map(|c| abs_url("https://ps4torrent.net", &c[1])).unwrap_or_default();
        let title = title_re.captures(body).map(|c| strip_tags(&c[1])).unwrap_or_default();
        if title.len() < 2 || is_non_game_guide(&title) { continue; }
        let size_text = meta_re.captures(body).map(|c| c[1].replace(',', ".")).unwrap_or_default();
        let card_meta = format!("{title} {}", strip_tags(body));
        out.push(PortalGame {
            site: "ps4torrent".into(),
            id: url.clone(),
            title_id: extract_cusa(&card_meta),
            firmware: extract_fw(&card_meta),
            version: extract_version(&card_meta),
            has_rus: true,
            title,
            url,
            cover_url: cover,
            size_text,
            region: extract_region(&card_meta),
            category: "PS4".into(),
        });
    }
    out
}

async fn browse_ps4torrent(query: &str, page: u32) -> Result<Vec<PortalGame>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    if query.trim().is_empty() {
        let base = (page - 1) * 3 + 1;
        let url_for = |p: u32| {
            if p <= 1 { "https://ps4torrent.net/".to_string() }
            else { format!("https://ps4torrent.net/page/{p}/") }
        };
        let u1 = url_for(base);
        let u2 = url_for(base + 1);
        let u3 = url_for(base + 2);
        let (r1, r2, r3) = tokio::join!(
            cf_bypass::smart_fetch_text(&u1, &[], "", true, 10),
            cf_bypass::smart_fetch_text(&u2, &[], "", true, 10),
            cf_bypass::smart_fetch_text(&u3, &[], "", true, 10),
        );
        for res in [r1, r2, r3] {
            if let Ok((200, html)) = res {
                for g in parse_ps4torrent_html(&html) {
                    if seen.insert(g.url.clone()) { out.push(g); }
                }
            }
        }
    } else {
        let client = portal_client("")?;
        let html = client
            .post("https://ps4torrent.net/index.php?do=search")
            .form(&[("do", "search"), ("subaction", "search"), ("story", query.trim())])
            .send()
            .await?
            .text()
            .await?;
        for g in parse_ps4torrent_html(&html) {
            if seen.insert(g.url.clone()) { out.push(g); }
        }
    }
    Ok(out)
}

async fn detail_ps4torrent(url: &str) -> Result<PortalDetail> {
    let (_, html) = cf_bypass::smart_fetch_text(url, &[("Referer", "https://ps4torrent.net/")], "", true, 12).await?;
    let h1 = Regex::new(r"(?is)<h1[^>]*>(.*?)</h1>")?.captures(&html).map(|c| strip_tags(&c[1])).unwrap_or_default();
    let cover = Regex::new(r#"(?:data-src|src)=["']((?:https://ps4torrent\.net)?/uploads/posts/[^"']+)["']"#)?
        .captures(&html).map(|c| abs_url("https://ps4torrent.net", &c[1])).unwrap_or_default();
    let (links, needs_browser) = extract_structured_portal_links(&html, "https://ps4torrent.net", "ps4torrent.net");
    let meta = extract_rich_portal_metadata(&html, "https://ps4torrent.net", &cover);
    let mut detail = PortalDetail {
        site: "ps4torrent".into(),
        title: h1,
        url: url.into(),
        cover_url: cover,
        links,
        needs_auth: false,
        needs_browser_check: needs_browser,
        ..Default::default()
    };
    apply_rich_meta(&mut detail, meta);
    enrich_detail_with_steam(&mut detail).await;
    Ok(detail)
}

// ---------- 3. torfiles.ru (PS4 category 57 ONLY, per `#entryID` card parser, 3 pages parallel) ----------
fn parse_torfiles_html(html: &str) -> Vec<PortalGame> {
    static ENTRY_RE: OnceLock<Regex> = OnceLock::new();
    static LINK_RE: OnceLock<Regex> = OnceLock::new();
    static IMG_RE: OnceLock<Regex> = OnceLock::new();

    let entry_re = ENTRY_RE.get_or_init(|| Regex::new(r#"(?is)<div[^>]+id="entryID(\d+)"[^>]*>(.*?)</div>\s*</div>"#).unwrap());
    let link_re = LINK_RE.get_or_init(|| Regex::new(r#"(?is)href="(/load/playstation/playstation_4/[^"]+/57-\d+-\d+-\d+)"[^>]*>(.*?)</a>"#).unwrap());
    let img_re = IMG_RE.get_or_init(|| Regex::new(r#"(?:data-src|src)="((?:https://torfiles\.ru)?/_ld/\d+/[^"]+)""#).unwrap());

    let mut out = Vec::new();
    for cap in entry_re.captures_iter(html) {
        let entry_id = &cap[1];
        let body = &cap[2];
        let Some(lc) = link_re.captures(body) else { continue };
        let url = abs_url("https://torfiles.ru", &lc[1]);
        let title = strip_tags(&lc[2]);
        if title.len() < 3 || is_non_game_guide(&title) { continue; }
        let cover = img_re.captures(body).map(|c| abs_url("https://torfiles.ru", &c[1])).unwrap_or_default();
        let region = if title.contains("EUR") { "EUR" } else if title.contains("USA") || title.contains("US/") { "USA" } else if title.contains("JPN") { "JPN" } else { "" }.to_string();
        let card_meta = format!("{title} {}", strip_tags(body));
        let reg_val = if !region.is_empty() { region } else { extract_region(&card_meta) };
        out.push(PortalGame {
            site: "torfiles".into(),
            id: entry_id.to_string(),
            title_id: extract_cusa(&card_meta),
            firmware: extract_fw(&card_meta),
            version: extract_version(&card_meta),
            has_rus: is_rus_hint(&card_meta),
            title,
            url,
            cover_url: cover,
            size_text: String::new(),
            region: reg_val,
            category: "PS4".into(),
        });
    }
    out
}

async fn browse_torfiles(query: &str, page: u32) -> Result<Vec<PortalGame>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    if query.trim().is_empty() {
        let base = (page - 1) * 3 + 1;
        let url_for = |p: u32| {
            if p <= 1 { "https://torfiles.ru/load/playstation/playstation_4/57".to_string() }
            else { format!("https://torfiles.ru/load/playstation/playstation_4/57-{p}") }
        };
        let u1 = url_for(base);
        let u2 = url_for(base + 1);
        let u3 = url_for(base + 2);
        let (r1, r2, r3) = tokio::join!(
            cf_bypass::smart_fetch_text(&u1, &[], "", true, 10),
            cf_bypass::smart_fetch_text(&u2, &[], "", true, 10),
            cf_bypass::smart_fetch_text(&u3, &[], "", true, 10),
        );
        for res in [r1, r2, r3] {
            if let Ok((200, html)) = res {
                for g in parse_torfiles_html(&html) {
                    if seen.insert(g.url.clone()) { out.push(g); }
                }
            }
        }
    } else {
        let client = portal_client("")?;
        let q = format!("ps4 {}", query.trim());
        let html = client
            .post("https://torfiles.ru/load/")
            .form(&[("query", q.as_str())])
            .send()
            .await?
            .text()
            .await?;
        for g in parse_torfiles_html(&html) {
            if seen.insert(g.url.clone()) { out.push(g); }
        }
    }
    Ok(out)
}

async fn detail_torfiles(url: &str) -> Result<PortalDetail> {
    let (_, html) = cf_bypass::smart_fetch_text(url, &[("Referer", "https://torfiles.ru/load/playstation/playstation_4/57")], "", true, 12).await?;
    let h1 = Regex::new(r"(?is)<h1[^>]*>(.*?)</h1>")?.captures(&html).map(|c| strip_tags(&c[1])).unwrap_or_default();
    let cover = Regex::new(r#"src="(/_ld/\d+/[^"]+)""#)?
        .captures(&html).map(|c| abs_url("https://torfiles.ru", &c[1])).unwrap_or_default();
    let (links, needs_browser) = extract_structured_portal_links(&html, "https://torfiles.ru", "torfiles.ru");
    let meta = extract_rich_portal_metadata(&html, "https://torfiles.ru", &cover);
    let mut detail = PortalDetail {
        site: "torfiles".into(),
        title: h1,
        url: url.into(),
        cover_url: cover,
        links,
        needs_auth: false,
        needs_browser_check: needs_browser,
        ..Default::default()
    };
    apply_rich_meta(&mut detail, meta);
    enrich_detail_with_steam(&mut detail).await;
    Ok(detail)
}

// ---------- 4. pshome.org (Auth Required + /for-ps4/ ONLY + CF TLS-split bypass!) ----------
pub async fn pshome_login(username: &str, password: &str) -> Result<String> {
    let form_body = format!(
        "login_name={}&login_password={}&login=submit&login_not_save=0",
        url::form_urlencoded::byte_serialize(username.trim().as_bytes()).collect::<String>(),
        url::form_urlencoded::byte_serialize(password.as_bytes()).collect::<String>(),
    );
    let mut cookies = Vec::new();
    let mut status_code = 0u16;

    // 1. Try direct DoH client
    if let Ok(client) = reqwest::Client::builder()
        .cookie_store(false)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(UA)
        .timeout(Duration::from_secs(7))
        .build()
    {
        if let Ok(resp) = client
            .post("https://pshome.org/")
            .header("Referer", "https://pshome.org/for-ps4/")
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(form_body.clone())
            .send()
            .await
        {
            status_code = resp.status().as_u16();
            for val in resp.headers().get_all(reqwest::header::SET_COOKIE).iter() {
                if let Ok(s) = val.to_str() {
                    if let Some(pair) = s.split(';').next() {
                        if pair.contains('=') && !pair.ends_with("=deleted") {
                            cookies.push(pair.trim().to_string());
                        }
                    }
                }
            }
        }
    }

    // 2. Fallback to Cloudflare Edge TLS-split bypass!
    if cookies.is_empty() {
        for mode in [cf_bypass::TlsSplitMode::Tcp2Byte, cf_bypass::TlsSplitMode::TlsRecordSniSplit] {
            if let Ok(resp) = cf_bypass::cf_https_request(
                "POST",
                "pshome.org",
                "/",
                &[
                    ("Referer", "https://pshome.org/for-ps4/"),
                    ("Content-Type", "application/x-www-form-urlencoded"),
                ],
                form_body.as_bytes(),
                mode,
                10,
                true,
            )
            .await
            {
                status_code = resp.status;
                for sc in resp.set_cookies {
                    if let Some(pair) = sc.split(';').next() {
                        if pair.contains('=') && !pair.ends_with("=deleted") {
                            cookies.push(pair.trim().to_string());
                        }
                    }
                }
                if !cookies.is_empty() {
                    break;
                }
            }
        }
    }

    let joined = cookies.join("; ");
    if joined.contains("dle_user_id=") && joined.contains("dle_password=") {
        return Ok(joined);
    }
    if joined.contains("PHPSESSID=") && (300..400).contains(&status_code) {
        return Ok(joined);
    }
    Err(anyhow!("pshome_auth_failed"))
}

pub fn parse_pshome_html(html: &str) -> Vec<PortalGame> {
    static LINK_RE: OnceLock<Regex> = OnceLock::new();
    static IMG_RE: OnceLock<Regex> = OnceLock::new();
    static ITEM_TITLE_RE: OnceLock<Regex> = OnceLock::new();
    static TITLE_RE: OnceLock<Regex> = OnceLock::new();
    static SZ_RE: OnceLock<Regex> = OnceLock::new();
    static SLUG_NUM_RE: OnceLock<Regex> = OnceLock::new();

    let link_re = LINK_RE.get_or_init(|| Regex::new(r#"href=["']((?:https://pshome\.org)?/for-ps4/[^"']+\.html)["']"#).unwrap());
    let img_re = IMG_RE.get_or_init(|| Regex::new(r#"(?:data-src|src)=["']((?:https://pshome\.org)?/uploads/posts/[^"']+)["']"#).unwrap());
    let item_title_re = ITEM_TITLE_RE.get_or_init(|| Regex::new(r#"(?is)<a[^>]*class=["'][^"']*item-link[^"']*["'][^>]*>(.*?)</a>"#).unwrap());
    let title_re = TITLE_RE.get_or_init(|| Regex::new(r#"(?is)<(?:h2|h3|div)[^>]*class=["'][^"']*(?:title|name)[^"']*["'][^>]*>(.*?)</(?:h2|h3|div)>"#).unwrap());
    let sz_re = SZ_RE.get_or_init(|| Regex::new(r"(?i)(\d+(?:[.,]\d+)?\s*(?:GB|MB|ГБ|МБ))").unwrap());
    let slug_num_re = SLUG_NUM_RE.get_or_init(|| Regex::new(r"^\d+-").unwrap());

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let chunks: Vec<&str> = if html.contains(r#"class="entry entry-app""#) || html.contains("class='entry entry-app'") {
        html.split("entry entry-app").skip(1).collect()
    } else if html.contains("shortstory") {
        html.split("shortstory").skip(1).collect()
    } else if html.contains("<article") {
        html.split("<article").skip(1).collect()
    } else {
        Vec::new()
    };

    if chunks.is_empty() {
        for lc in link_re.captures_iter(html).take(50) {
            let url = abs_url("https://pshome.org", &lc[1]);
            if !seen.insert(url.clone()) { continue; }
            let slug = url.rsplit('/').next().unwrap_or("").trim_end_matches(".html");
            let title = slug_num_re.replace(slug, "").replace('-', " ");
            if title.len() < 2 || is_non_game_guide(&title) { continue; }
            out.push(PortalGame {
                site: "pshome".into(),
                id: url.clone(),
                title_id: extract_cusa(&title),
                firmware: extract_fw(&title),
                version: extract_version(&title),
                region: extract_region(&title),
                has_rus: true,
                title,
                url,
                cover_url: String::new(),
                size_text: String::new(),
                category: "PS4".into(),
            });
        }
        return out;
    }

    for chunk in chunks {
        let card = &chunk[..floor_char_boundary(chunk, 3600)];
        let Some(lc) = link_re.captures(card) else { continue };
        let url = abs_url("https://pshome.org", &lc[1]);
        if !seen.insert(url.clone()) { continue; }
        let cover = img_re.captures(card).map(|c| abs_url("https://pshome.org", &c[1])).unwrap_or_default();
        let title = item_title_re
            .captures(card)
            .or_else(|| title_re.captures(card))
            .map(|c| strip_tags(&c[1]))
            .filter(|t| t.len() >= 2)
            .unwrap_or_else(|| {
                let slug = url.rsplit('/').next().unwrap_or("").trim_end_matches(".html");
                slug_num_re.replace(slug, "").replace('-', " ")
            });
        if title.len() < 2 || is_non_game_guide(&title) { continue; }
        let size_text = sz_re.captures(card).map(|c| c[1].replace(',', ".")).unwrap_or_default();
        let card_meta = format!("{title} {}", strip_tags(card));
        out.push(PortalGame {
            site: "pshome".into(),
            id: url.clone(),
            title_id: extract_cusa(&card_meta),
            firmware: extract_fw(&card_meta),
            version: extract_version(&card_meta),
            has_rus: true,
            title,
            url,
            cover_url: cover,
            size_text,
            region: extract_region(&card_meta),
            category: "PS4".into(),
        });
    }
    out
}

async fn browse_pshome(query: &str, page: u32, cookie: &str, sub_cat: &str) -> Result<(Vec<PortalGame>, bool)> {
    let base_cat = match sub_cat {
        "games" => "https://pshome.org/for-ps4/games-pkg-ps4/",
        "rip" => "https://pshome.org/for-ps4/igry-v-pkg-rip-dlya-ps4/",
        "ps2" => "https://pshome.org/for-ps4/igry-ps2-dlya-ps4/",
        "vr" => "https://pshome.org/for-ps4/igry-ps-vr-dlya-ps4/",
        "excl" => "https://pshome.org/for-ps4/igry-eksklyuzivy-dlya-ps4/",
        "two" => "https://pshome.org/for-ps4/games-for-two-for-ps4/",
        _ => "https://pshome.org/for-ps4/",
    };

    let hdrs: Vec<(&str, &str)> = if cookie.trim().is_empty() {
        Vec::new()
    } else {
        vec![("Cookie", cookie)]
    };

    let mut html_pages = Vec::new();
    if query.trim().is_empty() {
        let p1 = (page - 1) * 2 + 1;
        let p2 = p1 + 1;
        let u1 = if p1 <= 1 { base_cat.to_string() } else { format!("{base_cat}page/{p1}/") };
        let u2 = format!("{base_cat}page/{p2}/");
        let (r1, r2) = tokio::join!(
            cf_bypass::smart_fetch_text(&u1, &hdrs, "", true, 8),
            cf_bypass::smart_fetch_text(&u2, &hdrs, "", true, 8),
        );
        for res in [r1, r2] {
            if let Ok((200, h)) = res { html_pages.push(h); }
        }
    } else {
        let form_body = format!(
            "do=search&subaction=search&story={}",
            url::form_urlencoded::byte_serialize(query.trim().as_bytes()).collect::<String>()
        );
        let mut post_hdrs = vec![
            ("Referer", "https://pshome.org/for-ps4/"),
            ("Content-Type", "application/x-www-form-urlencoded"),
            ("Accept-Encoding", "gzip"),
        ];
        if !cookie.trim().is_empty() {
            post_hdrs.push(("Cookie", cookie));
        }
        for mode in [cf_bypass::TlsSplitMode::Tcp2Byte, cf_bypass::TlsSplitMode::TlsRecordSniSplit] {
            if let Ok(resp) = cf_bypass::cf_https_request(
                "POST",
                "pshome.org",
                "/index.php?do=search",
                &post_hdrs,
                form_body.as_bytes(),
                mode,
                8,
                true,
            ).await {
                if resp.status == 200 && !resp.body.is_empty() {
                    html_pages.push(String::from_utf8_lossy(&resp.body).into_owned());
                    break;
                }
            }
        }
    }

    if html_pages.is_empty() {
        return Err(anyhow!("portal_unreachable"));
    }

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for h in &html_pages {
        for g in parse_pshome_html(h) {
            if seen.insert(g.url.clone()) { out.push(g); }
        }
    }
    if out.is_empty() && cookie.trim().is_empty() {
        let first = &html_pages[0];
        if first.contains("name=\"login_name\"") || first.contains("login_password") {
            return Ok((Vec::new(), true));
        }
    }
    Ok((out, false))
}

async fn detail_pshome(url: &str, cookie: &str) -> Result<PortalDetail> {
    let mut hdrs = vec![("Referer", "https://pshome.org/for-ps4/")];
    if !cookie.trim().is_empty() {
        hdrs.push(("Cookie", cookie));
    }
    let (_, html) = cf_bypass::smart_fetch_text(
        url,
        &hdrs,
        "",
        true,
        10,
    ).await?;
    let h1 = Regex::new(r"(?is)<h1[^>]*>(.*?)</h1>")?.captures(&html).map(|c| strip_tags(&c[1])).unwrap_or_default();
    let cover = Regex::new(r#"(?:data-src|src)="((?:https://pshome\.org)?/uploads/posts/[^"]+)""#)?
        .captures(&html).map(|c| abs_url("https://pshome.org", &c[1])).unwrap_or_default();
    let (links, needs_browser) = extract_structured_portal_links(&html, "https://pshome.org", "pshome.org");
    let needs_auth = links.is_empty() && cookie.trim().is_empty();
    let meta = extract_rich_portal_metadata(&html, "https://pshome.org", &cover);
    let mut detail = PortalDetail {
        site: "pshome".into(),
        title: h1,
        url: url.into(),
        cover_url: cover,
        links,
        needs_auth,
        needs_browser_check: needs_browser,
        ..Default::default()
    };
    apply_rich_meta(&mut detail, meta);
    enrich_detail_with_steam(&mut detail).await;
    Ok(detail)
}

// ---------- 5. dlpsgame.com (Fast HTML Per-Card Multi-Page + Tiny WP-JSON Fallback) ----------
pub fn parse_dlpsgame_html(html: &str) -> Vec<PortalGame> {
    static LINK_TITLE_RE: OnceLock<Regex> = OnceLock::new();
    static IMG_RE: OnceLock<Regex> = OnceLock::new();

    let lt_re = LINK_TITLE_RE.get_or_init(|| {
        Regex::new(r#"(?is)<h2[^>]*class=["'][^"']*(?:post-title|entry-title)[^"']*["'][^>]*>\s*<a[^>]+href=["'](https://dlpsgame\.com/[^"']+)["'][^>]*>(.*?)</a>"#).unwrap()
    });
    let img_re = IMG_RE.get_or_init(|| {
        Regex::new(r#"(?is)<img[^>]+(?:data-lazy-src|data-src|src)=["'](https?://[^"']+)["']"#).unwrap()
    });

    let mut out = Vec::new();
    for block in html.split(r#"class="post bar hentry""#).skip(1) {
        let end = block.find(r#"class="post bar hentry""#).unwrap_or(block.len().min(3200));
        let card = &block[..floor_char_boundary(block, end.min(3200))];
        let Some(lt) = lt_re.captures(card) else { continue };
        let url = lt[1].to_string();
        let title = strip_tags(&lt[2]);
        if title.len() < 2 || is_non_game_guide(&title) { continue; }
        let cover = img_re
            .captures_iter(card)
            .map(|c| c[1].to_string())
            .find(|u| !u.starts_with("data:image/"))
            .unwrap_or_default();
        let card_meta = format!("{title} {}", strip_tags(card));
        out.push(PortalGame {
            site: "dlpsgame".into(),
            id: url.clone(),
            title_id: extract_cusa(&card_meta),
            firmware: extract_fw(&card_meta),
            version: extract_version(&card_meta),
            has_rus: is_rus_hint(&card_meta),
            title,
            url,
            cover_url: cover,
            size_text: String::new(),
            region: extract_region(&card_meta),
            category: "PS4".into(),
        });
    }
    out
}

async fn browse_dlpsgame(query: &str, page: u32) -> Result<Vec<PortalGame>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let q_trim = query.trim();

    if q_trim.is_empty() {
        let p1 = (page - 1) * 2 + 1;
        let p2 = p1 + 1;
        let u1 = if p1 <= 1 {
            "https://dlpsgame.com/category/ps4/".to_string()
        } else {
            format!("https://dlpsgame.com/category/ps4/page/{p1}/")
        };
        let u2 = format!("https://dlpsgame.com/category/ps4/page/{p2}/");
        let (r1, r2) = tokio::join!(
            cf_bypass::smart_fetch_text(&u1, &[], "", true, 12),
            cf_bypass::smart_fetch_text(&u2, &[], "", true, 12),
        );
        for res in [r1, r2] {
            if let Ok((200, html)) = res {
                for g in parse_dlpsgame_html(&html) {
                    if seen.insert(g.url.clone()) { out.push(g); }
                }
            }
        }
    } else {
        let enc_q: String = url::form_urlencoded::byte_serialize(q_trim.as_bytes()).collect();
        let u = if page <= 1 {
            format!("https://dlpsgame.com/?s={enc_q}&cat=4370")
        } else {
            format!("https://dlpsgame.com/page/{page}/?s={enc_q}&cat=4370")
        };
        if let Ok((200, html)) = cf_bypass::smart_fetch_text(&u, &[], "", true, 12).await {
            for g in parse_dlpsgame_html(&html) {
                if seen.insert(g.url.clone()) { out.push(g); }
            }
        }
    }

    // Fast tiny WP-JSON fallback (avoids giant chunked payloads that stall!)
    if out.is_empty() {
        let mut api_url = format!("https://dlpsgame.com/wp-json/wp/v2/posts?categories=4370&per_page=24&page={page}&_fields=id,link,title,yoast_head_json");
        if !q_trim.is_empty() {
            let enc_q: String = url::form_urlencoded::byte_serialize(q_trim.as_bytes()).collect();
            api_url.push_str(&format!("&search={enc_q}"));
        }
        let Ok((200, raw_json)) = cf_bypass::smart_fetch_text(&api_url, &[], "", true, 12).await else {
            return Err(anyhow!("portal_unreachable"));
        };
        let posts: Vec<Value> = serde_json::from_str(&raw_json).map_err(|_| anyhow!("portal_parse_error"))?;
        for post in posts {
            let id = post.get("id").map(|v| v.to_string()).unwrap_or_default();
            let title = strip_tags(post.pointer("/title/rendered").and_then(|v| v.as_str()).unwrap_or(""));
            let link = post.get("link").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let cover = post
                .pointer("/yoast_head_json/og_image/0/url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if title.is_empty() || link.is_empty() { continue; }
            if seen.insert(link.clone()) {
                let h = title.clone();
                out.push(PortalGame {
                    site: "dlpsgame".into(),
                    id,
                    title,
                    url: link,
                    cover_url: cover,
                    size_text: String::new(),
                    firmware: extract_fw(&h),
                    title_id: extract_cusa(&h),
                    region: extract_region(&h),
                    version: extract_version(&h),
                    has_rus: is_rus_hint(&h),
                    category: "PS4".into(),
                });
            }
        }
    }
    Ok(out)
}

fn decode_dlps_payloads(html: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r#"data-payload="([A-Za-z0-9+/=]{20,})""#).unwrap());
    let mut out = String::new();
    for cap in re.captures_iter(html) {
        if let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(&cap[1]) {
            out.push_str(&String::from_utf8_lossy(&raw));
            out.push('\n');
        }
    }
    out
}

async fn detail_dlpsgame(url: &str, dlps_cookie: &str) -> Result<PortalDetail> {
    let slug = url.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    let api_url = format!("https://dlpsgame.com/wp-json/wp/v2/posts?slug={slug}&_fields=id,title,content");
    let hdrs: Vec<(&str, &str)> = if dlps_cookie.trim().is_empty() { Vec::new() } else { vec![("Cookie", dlps_cookie)] };

    let mut content = String::new();
    let mut api_title = String::new();
    if let Ok((200, txt)) = cf_bypass::smart_fetch_text(&api_url, &hdrs, "", true, 7).await {
        if let Ok(arr) = serde_json::from_str::<Vec<Value>>(&txt) {
            if let Some(p) = arr.first() {
                api_title = strip_tags(p.pointer("/title/rendered").and_then(|v| v.as_str()).unwrap_or(""));
                content = p.pointer("/content/rendered").and_then(|v| v.as_str()).unwrap_or("").to_string();
            }
        }
    }
    let body = if !content.is_empty() {
        content
    } else {
        cf_bypass::smart_fetch_text(url, &hdrs, "", true, 7).await.map(|(_, h)| h).unwrap_or_default()
    };

    let decoded = decode_dlps_payloads(&body);
    let source = if !decoded.is_empty() { decoded.clone() } else { body.clone() };
    let cover = Regex::new(r#"<img[^>]+src="([^"]+)""#)?.captures(&body).map(|c| c[1].to_string()).unwrap_or_default();
    let title = if !api_title.is_empty() {
        api_title
    } else {
        Regex::new(r"(?is)<h1[^>]*>(.*?)</h1>")?.captures(&body).map(|c| strip_tags(&c[1])).unwrap_or_else(|| slug.replace('-', " "))
    };
    let (links, needs_browser) = extract_structured_portal_links(&source, "https://dlpsgame.com", "dlpsgame.com");

    let meta = extract_rich_portal_metadata(&format!("{body}\n{decoded}"), "https://dlpsgame.com", &cover);
    let mut detail = PortalDetail {
        site: "dlpsgame".into(),
        title,
        url: url.into(),
        cover_url: cover,
        description: strip_tags(&decoded).chars().take(600).collect(),
        title_id: extract_cusa(&source),
        region: extract_region(&source),
        firmware: extract_fw(&source),
        version: extract_version(&source),
        languages: if source.to_ascii_lowercase().contains("russian") { "Russian + Multi".into() } else { "EN / Multi".into() },
        links,
        needs_auth: false,
        needs_browser_check: needs_browser,
        ..Default::default()
    };
    apply_rich_meta(&mut detail, meta);
    enrich_detail_with_steam(&mut detail).await;
    Ok(detail)
}

// ---------- 16-Connection Segmented HTTP Downloader (Maximum Speed!) ----------
fn is_generic_dl_name(name: &str) -> bool {
    let low = name.trim().to_ascii_lowercase();
    low.is_empty()
        || low == "download.bin"
        || low == "index.php"
        || low == "download"
        || low == "file"
        || low.ends_with(".php")
}

fn has_known_ps4_ext(path: &Path) -> bool {
    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
    if matches!(
        fname.rsplit('.').next(),
        Some("pkg" | "zip" | "rar" | "7z" | "torrent" | "tar" | "zst" | "gz" | "bz2" | "xz" | "lz4")
    ) {
        return true;
    }
    has_numeric_split_ext(&fname)
}

pub async fn download_segmented_http(
    url: &str,
    dest_path: &Path,
    connections: usize,
    cookie: &str,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    on_progress: impl Fn(u64, u64) + Send + Sync + 'static,
) -> Result<PathBuf> {
    if crate::web::is_ssrf_blocked_async(url).await {
        return Err(anyhow!("Blocked private/loopback download URL"));
    }
    let scoped_cookie = portal_cookie_for_url(url, cookie);
    let client = portal_download_client()?;
    let conns = connections.clamp(1, 16);
    let treat_as_dir = dest_path.is_dir() || dest_path.extension().is_none();
    let parent_dir = if treat_as_dir {
        dest_path.to_path_buf()
    } else {
        dest_path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf()
    };
    tokio::fs::create_dir_all(&parent_dir).await?;

    let mut head_req = client.head(url);
    if !scoped_cookie.is_empty() {
        head_req = head_req.header(reqwest::header::COOKIE, &scoped_cookie);
    }
    let head = head_req.send().await.ok();
    let total = head.as_ref().and_then(|r| r.content_length()).unwrap_or(0);
    let supports_range = head
        .as_ref()
        .and_then(|r| r.headers().get(reqwest::header::ACCEPT_RANGES))
        .and_then(|v| v.to_str().ok())
        .map(|s| s.eq_ignore_ascii_case("bytes"))
        .unwrap_or(false);
    let head_cd_name = head
        .as_ref()
        .and_then(|r| r.headers().get(reqwest::header::CONTENT_DISPOSITION))
        .and_then(|v| v.to_str().ok())
        .and_then(parse_content_disposition_filename);

    let sanitize_fallback = |raw: &str| -> String {
        let cleaned: String = raw
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("download.bin")
            .split(['?', '#'])
            .next()
            .unwrap_or("download.bin")
            .chars()
            .filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control())
            .collect();
        let trimmed = cleaned.trim().trim_matches('.');
        if trimmed.is_empty() || trimmed == "." || trimmed == ".." || is_generic_dl_name(trimmed) {
            "download.bin".to_string()
        } else {
            trimmed.to_string()
        }
    };
    let mut actual_dest = if treat_as_dir {
        let safe_fb = sanitize_fallback(url);
        parent_dir.join(head_cd_name.clone().unwrap_or(safe_fb))
    } else {
        let cur_name = dest_path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if is_generic_dl_name(cur_name) {
            if let Some(ref real_n) = head_cd_name {
                parent_dir.join(real_n)
            } else {
                dest_path.to_path_buf()
            }
        } else {
            dest_path.to_path_buf()
        }
    };

    let finalize_magic_name = |p: PathBuf| -> PathBuf {
        if has_known_ps4_ext(&p) {
            return p;
        }
        if let Some(ext) = sniff_magic_extension(&p) {
            let renamed = p.with_extension(ext);
            if renamed != p && fs::rename(&p, &renamed).is_ok() {
                return renamed;
            }
        }
        p
    };

    if !supports_range || total < 4 * 1024 * 1024 || conns <= 1 {
        let mut get_req = client.get(url);
        if !scoped_cookie.is_empty() {
            get_req = get_req.header(reqwest::header::COOKIE, &scoped_cookie);
        }
        let resp = get_req.send().await?;
        if !resp.status().is_success() {
            return Err(anyhow!("HTTP download failed: {}", resp.status()));
        }
        let get_cd_name = resp
            .headers()
            .get(reqwest::header::CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .and_then(parse_content_disposition_filename);
        if treat_as_dir || is_generic_dl_name(actual_dest.file_name().and_then(|n| n.to_str()).unwrap_or("")) {
            if let Some(real_n) = get_cd_name.as_deref().and_then(safe_dl_filename) {
                actual_dest = parent_dir.join(real_n);
            } else if let Some(seg) = resp.url().path_segments().and_then(|s| s.last()).and_then(safe_dl_filename) {
                if !is_generic_dl_name(&seg) {
                    actual_dest = parent_dir.join(seg);
                }
            }
        }
        let len = resp.content_length().unwrap_or(total);
        let mut out = tokio::fs::File::create(&actual_dest).await?;
        let mut stream = resp.bytes_stream();
        let mut done = 0u64;
        while let Some(chunk) = stream.next().await {
            while pause.load(Ordering::Relaxed) && !cancel.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(150)).await;
            }
            if cancel.load(Ordering::Relaxed) {
                drop(out);
                let _ = tokio::fs::remove_file(&actual_dest).await;
                return Err(anyhow!("Cancelled"));
            }
            let b = match chunk {
                Ok(b) => b,
                Err(e) => {
                    drop(out);
                    let _ = tokio::fs::remove_file(&actual_dest).await;
                    return Err(e.into());
                }
            };
            if let Err(e) = tokio::io::AsyncWriteExt::write_all(&mut out, &b).await {
                drop(out);
                let _ = tokio::fs::remove_file(&actual_dest).await;
                return Err(e.into());
            }
            done += b.len() as u64;
            on_progress(done, len);
        }
        tokio::io::AsyncWriteExt::flush(&mut out).await?;
        drop(out);
        return Ok(finalize_magic_name(actual_dest));
    }

    {
        let f = tokio::fs::File::create(&actual_dest).await?;
        f.set_len(total).await?;
    }

    let chunk_sz = (total + conns as u64 - 1) / conns as u64;
    let done_counter = Arc::new(AtomicU64::new(0));
    let on_prog = Arc::new(on_progress);
    let sem = Arc::new(Semaphore::new(conns));
    let seg_cancel = Arc::new(AtomicBool::new(false));
    let range_unsupported = Arc::new(AtomicBool::new(false));
    let mut handles = Vec::new();

    for i in 0..conns {
        let start = i as u64 * chunk_sz;
        if start >= total { break; }
        let end = ((i as u64 + 1) * chunk_sz - 1).min(total - 1);
        let expected_len = end - start + 1;
        let client_c = client.clone();
        let url_c = url.to_string();
        let cookie_c = scoped_cookie.clone();
        let dest_c = actual_dest.clone();
        let done_c = done_counter.clone();
        let prog_c = on_prog.clone();
        let cancel_c = cancel.clone();
        let pause_c = pause.clone();
        let seg_cancel_c = seg_cancel.clone();
        let range_unsup_c = range_unsupported.clone();
        let sem_c = sem.clone();

        handles.push(tokio::spawn(async move {
            let _permit = sem_c.acquire().await.map_err(|_| anyhow!("sem closed"))?;
            if cancel_c.load(Ordering::Relaxed) || seg_cancel_c.load(Ordering::Relaxed) {
                return Err(anyhow!("Cancelled"));
            }
            let mut seg_req = client_c
                .get(&url_c)
                .header(reqwest::header::RANGE, format!("bytes={start}-{end}"));
            if !cookie_c.is_empty() {
                seg_req = seg_req.header(reqwest::header::COOKIE, &cookie_c);
            }
            let resp = seg_req.send().await?;
            if resp.status().as_u16() == 200 {
                // Server ignored Range header - abort segmented download and fallback to single stream cleanly!
                range_unsup_c.store(true, Ordering::SeqCst);
                seg_cancel_c.store(true, Ordering::SeqCst);
                return Err(anyhow!("Server ignored Range header (HTTP 200)"));
            }
            if resp.status().as_u16() != 206 {
                seg_cancel_c.store(true, Ordering::SeqCst);
                return Err(anyhow!("Segment {i} HTTP {}", resp.status()));
            }
            let mut f = tokio::fs::OpenOptions::new().write(true).open(&dest_c).await?;
            tokio::io::AsyncSeekExt::seek(&mut f, SeekFrom::Start(start)).await?;
            let mut stream = resp.bytes_stream();
            let mut seg_written = 0u64;
            while let Some(chunk) = stream.next().await {
                while pause_c.load(Ordering::Relaxed) && !cancel_c.load(Ordering::Relaxed) && !seg_cancel_c.load(Ordering::Relaxed) {
                    tokio::time::sleep(Duration::from_millis(150)).await;
                }
                if cancel_c.load(Ordering::Relaxed) || seg_cancel_c.load(Ordering::Relaxed) {
                    return Err(anyhow!("Cancelled"));
                }
                let b = chunk?;
                let take = (b.len() as u64).min(expected_len.saturating_sub(seg_written)) as usize;
                if take == 0 {
                    break;
                }
                tokio::io::AsyncWriteExt::write_all(&mut f, &b[..take]).await?;
                seg_written += take as u64;
                let d = done_c.fetch_add(take as u64, Ordering::Relaxed) + take as u64;
                prog_c(d, total);
            }
            tokio::io::AsyncWriteExt::flush(&mut f).await?;
            if seg_written != expected_len {
                seg_cancel_c.store(true, Ordering::SeqCst);
                return Err(anyhow!("Segment {i} truncated ({seg_written} != {expected_len})"));
            }
            Ok::<(), anyhow::Error>(())
        }));
    }

    let mut first_err: Option<anyhow::Error> = None;
    for h in handles {
        match h.await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                seg_cancel.store(true, Ordering::SeqCst);
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
            Err(e) => {
                seg_cancel.store(true, Ordering::SeqCst);
                if first_err.is_none() {
                    first_err = Some(e.into());
                }
            }
        }
    }

    if range_unsupported.load(Ordering::SeqCst) && !cancel.load(Ordering::Relaxed) {
        let _ = tokio::fs::remove_file(&actual_dest).await;
        let mut fb_req = client.get(url);
        if !scoped_cookie.is_empty() {
            fb_req = fb_req.header(reqwest::header::COOKIE, &scoped_cookie);
        }
        let resp = fb_req.send().await?;
        if !resp.status().is_success() {
            return Err(anyhow!("HTTP fallback download failed: {}", resp.status()));
        }
        let get_cd_name = resp
            .headers()
            .get(reqwest::header::CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .and_then(parse_content_disposition_filename);
        if treat_as_dir || is_generic_dl_name(actual_dest.file_name().and_then(|n| n.to_str()).unwrap_or("")) {
            if let Some(real_n) = get_cd_name.as_deref().and_then(safe_dl_filename) {
                actual_dest = parent_dir.join(real_n);
            } else if let Some(seg) = resp.url().path_segments().and_then(|s| s.last()).and_then(safe_dl_filename) {
                if !is_generic_dl_name(&seg) {
                    actual_dest = parent_dir.join(seg);
                }
            }
        }
        let len = resp.content_length().unwrap_or(total);
        let mut out = tokio::fs::File::create(&actual_dest).await?;
        let mut stream = resp.bytes_stream();
        let mut done = 0u64;
        while let Some(chunk) = stream.next().await {
            while pause.load(Ordering::Relaxed) && !cancel.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(150)).await;
            }
            if cancel.load(Ordering::Relaxed) {
                drop(out);
                let _ = tokio::fs::remove_file(&actual_dest).await;
                return Err(anyhow!("Cancelled"));
            }
            let b = match chunk {
                Ok(b) => b,
                Err(e) => {
                    drop(out);
                    let _ = tokio::fs::remove_file(&actual_dest).await;
                    return Err(e.into());
                }
            };
            if let Err(e) = tokio::io::AsyncWriteExt::write_all(&mut out, &b).await {
                drop(out);
                let _ = tokio::fs::remove_file(&actual_dest).await;
                return Err(e.into());
            }
            done += b.len() as u64;
            on_prog(done, len);
        }
        tokio::io::AsyncWriteExt::flush(&mut out).await?;
        drop(out);
        return Ok(finalize_magic_name(actual_dest));
    }

    if let Some(e) = first_err {
        let _ = fs::remove_file(&actual_dest);
        return Err(e);
    }
    Ok(finalize_magic_name(actual_dest))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GameDetailCacheEntry {
    ts: i64,
    detail: PortalDetail,
}

fn game_details_disk_cache() -> &'static RwLock<HashMap<String, GameDetailCacheEntry>> {
    static CACHE: OnceLock<RwLock<HashMap<String, GameDetailCacheEntry>>> = OnceLock::new();
    CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn ensure_game_details_cache_loaded(cache_dir: &Path) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static LOADED: AtomicBool = AtomicBool::new(false);
    if LOADED.swap(true, Ordering::AcqRel) {
        return;
    }
    let p = cache_dir.join("game_details_cache.json");
    if let Ok(raw) = fs::read_to_string(&p) {
        if let Ok(map) = serde_json::from_str::<HashMap<String, GameDetailCacheEntry>>(&raw) {
            let now = chrono::Utc::now().timestamp();
            if let Ok(mut w) = game_details_disk_cache().write() {
                for (k, v) in map {
                    if now - v.ts < 86_400 {
                        w.insert(k, v);
                    }
                }
            }
        }
    }
}

pub fn get_cached_game_detail(cache_dir: &Path, key: &str) -> Option<PortalDetail> {
    ensure_game_details_cache_loaded(cache_dir);
    let now = chrono::Utc::now().timestamp();
    let g = game_details_disk_cache().read().ok()?;
    let entry = g.get(key)?;
    if now - entry.ts < 86_400 {
        Some(entry.detail.clone())
    } else {
        None
    }
}

pub fn put_cached_game_detail(cache_dir: &Path, key: String, detail: &PortalDetail) {
    ensure_game_details_cache_loaded(cache_dir);
    let now = chrono::Utc::now().timestamp();
    let snap = {
        let Ok(mut w) = game_details_disk_cache().write() else { return; };
        if w.len() >= 300 {
            w.retain(|_, v| now - v.ts < 86_400);
            if w.len() >= 300 {
                if let Some(oldest) = w.iter().min_by_key(|(_, v)| v.ts).map(|(k, _)| k.clone()) {
                    w.remove(&oldest);
                }
            }
        }
        w.insert(key, GameDetailCacheEntry { ts: now, detail: detail.clone() });
        w.clone()
    };
    let p = cache_dir.join("game_details_cache.json");
    if let Ok(json_bytes) = serde_json::to_vec(&snap) {
        let _ = crate::storage::atomic_write(&p, &json_bytes);
    }
}
