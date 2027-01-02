//! RuTracker PS4-Only Integration (strictly PlayStation 4 forum f=973).
//! Full STORM SWITCH BOX parity:
//! - Embedded offline gzip index (`assets/rutracker_ps4_index.json.gz`) for instant <2ms search
//! - Runtime PVC + Atom live delta refresh via Cloudflare Edge TLS-Record-SNI-Split + 10 KB Range stitching
//! - Live CP1251 forum search across rutracker.org/.net/.nl with DoH + CF bypass + automatic offline fallback
//! - Cascading `.torrent` prefetch: local disk cache -> itorrents.net (CF bypass + BTIH SHA-1 verify) -> dl.php -> magnet with injected trackers
//! - 14 cloud hoster extractors + 8 direct resolvers
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{OnceLock, RwLock};

use anyhow::{anyhow, Result};
use flate2::read::GzDecoder;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha1::{Digest, Sha1};

use crate::services::cf_bypass;

const EMBEDDED_INDEX_GZ: &[u8] = include_bytes!("../../assets/rutracker_ps4_index.json.gz");
const MIRRORS: &[&str] = &["https://rutracker.org", "https://rutracker.net", "https://rutracker.nl"];
pub const PS4_DEFAULT_TRACKERS: &[&str] = &[
    "http://bt.t-ru.org/ann?magnet",
    "http://bt2.t-ru.org/ann?magnet",
    "http://bt3.t-ru.org/ann?magnet",
    "http://bt4.t-ru.org/ann?magnet",
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://exodus.desync.com:6969/announce",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuTrackerPs4Topic {
    pub topic_id: String,
    pub title: String,
    pub size_text: String,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default)]
    pub reg_time: i64,
    pub seeds: u32,
    pub url: String,
    pub download_url: String,
    pub info_hash: String,
    pub has_rus: bool,
    #[serde(default)]
    pub language: String,
    pub title_id: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub region: String,
    pub firmware: String,
    pub forum: String,
    #[serde(default)]
    pub source: String, // "index" or "live"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudLink {
    pub provider: String,
    pub url: String,
}

static OFFLINE_INDEX: OnceLock<RwLock<Vec<RuTrackerPs4Topic>>> = OnceLock::new();
static PVC_FORUM_TOTAL: AtomicUsize = AtomicUsize::new(0);

fn sanitize_dashes(s: &str) -> String {
    let needs_clean = s.chars().any(|c| matches!(c, '\u{2012}'..='\u{2015}'))
        || s.contains("&#039;")
        || s.contains("&#39;")
        || s.contains("&apos;")
        || s.contains("&quot;")
        || s.contains("&amp;")
        || s.contains("&lt;")
        || s.contains("&gt;")
        || s.contains("&nbsp;")
        || s.contains("&#8211;")
        || s.contains("&#8212;")
        || s.contains("&#8217;")
        || s.contains("&#8220;")
        || s.contains("&#8221;");
    if !needs_clean {
        return s.to_string();
    }
    let decoded = s
        .replace("&#039;", "'")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&#8217;", "'")
        .replace("&quot;", "\"")
        .replace("&#8220;", "\"")
        .replace("&#8221;", "\"")
        .replace("&nbsp;", " ")
        .replace("&#8211;", "-")
        .replace("&#8212;", "-")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">");
    decoded
        .chars()
        .map(|c| if matches!(c, '\u{2012}'..='\u{2015}') { '-' } else { c })
        .collect()
}

fn fmt_size_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return String::new();
    }
    if bytes >= 1_073_741_824 {
        format!("{:.2} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    }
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
    // 1. Explicit firmware context (FW / Прошивка / ПО / Backport / 5.05+)
    if let Some(c) = CTX_RE
        .get_or_init(|| {
            Regex::new(r"(?i)(?:fw|firmware|backport|бэкпорт|прошивк\w*|по)\s*[:=\[\(\s-]{0,4}((?:[5-9]|1[0-4])\.\d{2})\b")
                .unwrap()
        })
        .captures(text)
    {
        return c[1].to_string();
    }
    // 2. Known PS4 exploit/target firmware milestones when standalone (not preceded by 'v' or 'ver')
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

const KNOWN_RUS_TITLE_IDS: &[&str] = &[
    "CUSA16746", "CUSA11379", "CUSA12771", "CUSA04529", "CUSA00411", "CUSA06534",
    "CUSA14209", "CUSA18017", "CUSA34029", "CUSA00591", "CUSA07412", "CUSA03310",
    "CUSA00557", "CUSA20193", "CUSA05847", "CUSA05848", "CUSA03281", "CUSA09897",
    "CUSA13323", "CUSA20177", "CUSA07458", "CUSA17425", "CUSA29235", "CUSA36582",
    "CUSA15081", "CUSA00394", "CUSA46876", "CUSA47693", "CUSA48310",
];

pub fn detect_topic_language(title: &str, title_id: &str) -> (bool, String) {
    static RUS_TOKEN_RE: OnceLock<Regex> = OnceLock::new();
    static ENG_TOKEN_RE: OnceLock<Regex> = OnceLock::new();
    static JPN_TOKEN_RE: OnceLock<Regex> = OnceLock::new();
    static FR_TOKEN_RE: OnceLock<Regex> = OnceLock::new();
    static DE_TOKEN_RE: OnceLock<Regex> = OnceLock::new();
    static ES_TOKEN_RE: OnceLock<Regex> = OnceLock::new();

    let up = title.to_ascii_uppercase();
    let low = title.to_lowercase();
    let no_rus = low.contains("без перевода") || low.contains("без рус") || low.contains("только англ");

    let rus_re = RUS_TOKEN_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:^|[^a-z0-9])(FULL\s*RUS|FULLRUS|MULTI\+RUS|MULTI/RUS|RUS/ENG|ENG/RUS|RUSTEXT|RUSSUB|RUSSOUND|RUSFULL|RUS|RU|MORPHEUSGAMES)(?:[^a-z0-9]|$)|(?:_|\[|\()(?:ENG_)?RUS(?:TEXT|SUB|SOUND|FULL)?(?:_|\]|\))").unwrap()
    });
    let has_rus_ascii = !no_rus && rus_re.is_match(title);
    let has_rus_cyr = !no_rus
        && (low.contains("русск")
            || low.contains("[рус")
            || low.contains("(рус")
            || low.contains("рус.")
            || low.contains("рус озвуч")
            || low.contains("рус саб")
            || low.contains("рус суб")
            || (low.contains("озвучк") && (low.contains("рус") || !low.contains("англ")))
            || (low.contains("субтитр") && (low.contains("рус") || !low.contains("англ")))
            || low.contains("перевод:"));
    if has_rus_ascii || has_rus_cyr {
        return (true, "RUS".to_string());
    }
    if ENG_TOKEN_RE.get_or_init(|| Regex::new(r"(?i)[\[\(\s/_-](ENG|EN)[\]\)\s/_-]").unwrap()).is_match(&up) {
        return (false, "ENG".to_string());
    }
    if JPN_TOKEN_RE.get_or_init(|| Regex::new(r"(?i)[\[\(\s/_-](JPN|JAP|JP)[\]\)\s/_-]").unwrap()).is_match(&up) {
        return (false, "JPN".to_string());
    }
    if FR_TOKEN_RE.get_or_init(|| Regex::new(r"(?i)[\[\(\s/_-](FR|FRA)(?:_\d+)?[\]\)\s/_-]").unwrap()).is_match(&up) {
        return (false, "FR".to_string());
    }
    if DE_TOKEN_RE.get_or_init(|| Regex::new(r"(?i)[\[\(\s/_-](DEU|GER)[\]\)\s/_-]").unwrap()).is_match(&up) {
        return (false, "DE".to_string());
    }
    if ES_TOKEN_RE.get_or_init(|| Regex::new(r"(?i)[\[\(\s/_-](SPA|ESP)[\]\)\s/_-]").unwrap()).is_match(&up) {
        return (false, "ES".to_string());
    }
    if up.contains("[MULTI") || up.contains("(MULTI") {
        return (false, "MULTI".to_string());
    }
    let tid_up = title_id.trim().to_ascii_uppercase();
    if !no_rus && !tid_up.is_empty() && KNOWN_RUS_TITLE_IDS.contains(&tid_up.as_str()) {
        return (true, "RUS".to_string());
    }
    (false, String::new())
}

fn decode_cp1251_or_utf8(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return sanitize_dashes(s);
    }
    let (cow, _, _) = encoding_rs::WINDOWS_1251.decode(bytes);
    sanitize_dashes(&cow)
}

fn load_embedded_index() -> Vec<RuTrackerPs4Topic> {
    let mut gz = GzDecoder::new(EMBEDDED_INDEX_GZ);
    let mut raw = String::new();
    if gz.read_to_string(&mut raw).is_err() {
        return Vec::new();
    }
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    if let Some(pt) = val.get("pvc_total").and_then(|v| v.as_u64()) {
        if pt > 0 {
            PVC_FORUM_TOTAL.store(pt as usize, Ordering::Relaxed);
        }
    }
    let Some(arr) = val.get("topics").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|t| {
            let tid = t.get("t")?.to_string().trim_matches('"').to_string();
            let title = sanitize_dashes(t.get("n").and_then(|x| x.as_str()).unwrap_or(""));
            if tid.is_empty() || title.is_empty() {
                return None;
            }
            let ih = t.get("h").and_then(|x| x.as_str()).unwrap_or("").to_ascii_uppercase();
            let sd = t.get("sd").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
            let sz = t.get("sz").and_then(|x| x.as_u64()).unwrap_or(0);
            let rt = t.get("rt").and_then(|x| x.as_i64()).unwrap_or(0);
            let tid_code = t
                .get("tid")
                .and_then(|x| x.as_str())
                .map(|s| s.to_ascii_uppercase())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| extract_cusa(&title));
            let (has_rus, language) = if let Some(explicit_lang) = t.get("lang").and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()) {
                let lu = explicit_lang.trim().to_ascii_uppercase();
                (lu == "RUS" || lu.contains("RUS"), lu)
            } else {
                detect_topic_language(&title, &tid_code)
            };
            let ver = t.get("ver").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string()).unwrap_or_else(|| crate::services::portals::extract_version(&title));
            let reg = t.get("reg").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_ascii_uppercase()).unwrap_or_else(|| crate::services::portals::extract_region(&title));
            let fw = t.get("fw").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string()).unwrap_or_else(|| extract_fw(&title));
            Some(RuTrackerPs4Topic {
                url: format!("https://rutracker.org/forum/viewtopic.php?t={tid}"),
                download_url: format!("https://rutracker.org/forum/dl.php?t={tid}"),
                topic_id: tid,
                has_rus,
                language,
                firmware: fw,
                title_id: tid_code,
                version: ver,
                region: reg,
                title,
                size_text: fmt_size_bytes(sz),
                size_bytes: sz,
                reg_time: rt,
                seeds: sd,
                info_hash: ih,
                forum: "973".into(),
                source: "index".into(),
            })
        })
        .collect()
}

pub fn index_store() -> &'static RwLock<Vec<RuTrackerPs4Topic>> {
    OFFLINE_INDEX.get_or_init(|| RwLock::new(load_embedded_index()))
}

pub fn cached_offline_index_len() -> usize {
    index_store().read().map(|g| g.len()).unwrap_or(0)
}

pub fn pvc_forum_total() -> usize {
    let _ = index_store();
    PVC_FORUM_TOTAL.load(Ordering::Relaxed)
}

pub fn lookup_info_hash(topic_id: &str) -> String {
    let tid = topic_id.trim().trim_start_matches('t');
    index_store()
        .read()
        .ok()
        .and_then(|g| g.iter().find(|x| x.topic_id == tid).map(|x| x.info_hash.clone()))
        .unwrap_or_default()
}

pub fn build_magnet_with_trackers(info_hash: &str, title: &str) -> String {
    let mut m = format!(
        "magnet:?xt=urn:btih:{}&dn={}",
        info_hash.trim().to_ascii_uppercase(),
        url::form_urlencoded::byte_serialize(title.as_bytes()).collect::<String>()
    );
    for tr in PS4_DEFAULT_TRACKERS {
        m.push_str("&tr=");
        m.push_str(&url::form_urlencoded::byte_serialize(tr.as_bytes()).collect::<String>());
    }
    m
}

pub fn load_delta_cache(cache_dir: &Path) {
    let p = cache_dir.join("rutracker_ps4_delta.json");
    let Ok(txt) = std::fs::read_to_string(&p) else { return };
    let Ok(delta) = serde_json::from_str::<Vec<RuTrackerPs4Topic>>(&txt) else { return };
    if delta.is_empty() { return; }
    if let Ok(mut w) = index_store().write() {
        let mut by_id: HashMap<String, usize> = w.iter().enumerate().map(|(i, x)| (x.topic_id.clone(), i)).collect();
        for item in delta {
            if let Some(&idx) = by_id.get(&item.topic_id) {
                if item.seeds > 0 { w[idx].seeds = item.seeds; }
                if !item.info_hash.is_empty() { w[idx].info_hash = item.info_hash; }
                if !item.title.is_empty() && (w[idx].title.is_empty() || (item.title.contains('[') && !w[idx].title.contains('['))) { w[idx].title = sanitize_dashes(&item.title); }
            } else {
                let mut clean_item = item;
                clean_item.title = sanitize_dashes(&clean_item.title);
                by_id.insert(clean_item.topic_id.clone(), w.len());
                w.push(clean_item);
            }
        }
    }
}

/// Instant (< 2ms) search over the embedded + delta PS4 index.
pub fn search_ps4_instant(query: &str, rus_only: bool, limit: usize) -> Vec<RuTrackerPs4Topic> {
    let q_trim = query.trim();
    let q_low = q_trim.to_ascii_lowercase();
    let tokens: Vec<&str> = q_low.split_whitespace().collect();

    let Ok(g) = index_store().read() else {
        return Vec::new();
    };
    let mut hits: Vec<RuTrackerPs4Topic> = g
        .iter()
        .filter(|t| {
            if rus_only && !t.has_rus {
                return false;
            }
            if tokens.is_empty() {
                return true;
            }
            if t.topic_id == q_trim {
                return true;
            }
            let hay = format!("{} {} {}", t.title, t.title_id, t.firmware).to_ascii_lowercase();
            tokens.iter().all(|tok| hay.contains(tok))
        })
        .cloned()
        .collect();
    hits.sort_by(|a, b| b.seeds.cmp(&a.seeds).then(b.reg_time.cmp(&a.reg_time)));
    hits.truncate(limit.clamp(1, 20_000));
    hits
}

/// Fetches full forum topic titles via RuTracker public API (gzip chunks of 20 stay safely under 16 KB ISP throttle).
pub async fn fetch_topic_titles_api(topic_ids: &[String]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for chunk in topic_ids.chunks(20) {
        let joined = chunk.join(",");
        let path = format!("/v1/get_tor_topic_data?by=topic_id&val={joined}");
        if let Ok(resp) = cf_bypass::cf_https_request(
            "GET",
            "api.rutracker.cc",
            &path,
            &[("Accept", "application/json,*/*"), ("Accept-Encoding", "gzip")],
            &[],
            cf_bypass::TlsSplitMode::Tcp2Byte,
            10,
            true,
        )
        .await
        {
            if resp.status == 200 {
                if let Ok(val) = serde_json::from_slice::<Value>(&resp.body) {
                    if val.get("error").is_some() {
                        // Public title API disabled -> fallback to itorrents.net torrent header name
                        let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(6));
                        let mut js = tokio::task::JoinSet::new();
                        for tid in topic_ids.iter().take(60) {
                            let ih = lookup_info_hash(tid);
                            if ih.len() != 40 { continue; }
                            let tid_c = tid.clone();
                            let sem_c = sem.clone();
                            js.spawn(async move {
                                let _p = sem_c.acquire().await.ok()?;
                                let path = format!("/torrent/{ih}.torrent");
                                let hdrs = [("Range", "bytes=0-8191"), ("Accept", "*/*")];
                                let r = cf_bypass::cf_https_request("GET", "itorrents.net", &path, &hdrs, &[], cf_bypass::TlsSplitMode::TlsRecordSniSplit, 5, true).await.ok()?;
                                if r.status != 200 && r.status != 206 { return None; }
                                let re_n = Regex::new(r"4:name(\d+):").ok()?;
                                let raw = String::from_utf8_lossy(&r.body);
                                let cap = re_n.captures(&raw)?;
                                let nlen: usize = cap[1].parse().ok()?;
                                if !(2..=240).contains(&nlen) { return None; }
                                let start = cap.get(0)?.end();
                                if start + nlen > r.body.len() { return None; }
                                let nm = sanitize_dashes(&String::from_utf8_lossy(&r.body[start..start + nlen]));
                                (!nm.is_empty()).then_some((tid_c, nm))
                            });
                        }
                        while let Some(res) = js.join_next().await {
                            if let Ok(Some((tid_c, nm))) = res {
                                out.insert(tid_c, nm);
                            }
                        }
                        break;
                    }
                    if let Some(map) = val.get("result").and_then(|v| v.as_object()) {
                        for (tid, info) in map {
                            if let Some(t) = info.get("topic_title").and_then(|v| v.as_str()) {
                                let clean = sanitize_dashes(t.trim());
                                if !clean.is_empty() {
                                    out.insert(tid.clone(), clean);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

/// Incremental RuTracker PS4 refresh: fetches tiny Atom feed + enriches bare titles via API,
/// fetching full PVC stats only when `include_full_pvc` is true.
/// Returns `(changed_count, total_index_count)`.
pub async fn refresh_ps4_index_incremental(cache_dir: &Path, include_full_pvc: bool) -> Result<(usize, usize)> {
    let mut delta: Vec<RuTrackerPs4Topic> = Vec::new();
    let mut changed = 0usize;

    // 1. Live Atom feed for newest named PS4 topics (~30 KB)
    if let Ok(resp) = cf_bypass::cf_https_request(
        "GET",
        "feed.rutracker.cc",
        "/atom/f/973.atom",
        &[("Accept", "application/atom+xml,application/xml,*/*")],
        &[],
        cf_bypass::TlsSplitMode::TlsRecordSniSplit,
        10,
        true,
    )
    .await
    {
        if resp.status == 200 {
            let xml = String::from_utf8_lossy(&resp.body);
            let t_re = Regex::new(r"(?is)<title[^>]*>(.*?)</title>")?;
            let id_re = Regex::new(r"viewtopic\.php\?t=(\d+)")?;
            for entry in xml.split("<entry>").skip(1) {
                if let (Some(tc), Some(ic)) = (t_re.captures(entry), id_re.captures(entry)) {
                    let tid = ic[1].to_string();
                    let title = sanitize_dashes(
                        &tc[1].replace("&quot;", "\"").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">"),
                    );
                    if tid.is_empty() || title.len() < 3 { continue; }
                    let tid_code = extract_cusa(&title);
                    let (has_rus, language) = detect_topic_language(&title, &tid_code);
                    delta.push(RuTrackerPs4Topic {
                        url: format!("https://rutracker.org/forum/viewtopic.php?t={tid}"),
                        download_url: format!("https://rutracker.org/forum/dl.php?t={tid}"),
                        topic_id: tid,
                        has_rus,
                        language,
                        firmware: extract_fw(&title),
                        version: crate::services::portals::extract_version(&title),
                        region: crate::services::portals::extract_region(&title),
                        title_id: tid_code,
                        title,
                        size_text: String::new(),
                        size_bytes: 0,
                        reg_time: chrono::Utc::now().timestamp(),
                        seeds: 1,
                        info_hash: String::new(),
                        forum: "973".into(),
                        source: "live".into(),
                    });
                }
            }
        }
    }

    // 2. Enrich up to 50 bare indexed titles lacking `[` brackets via topic API
    let bare_ids: Vec<String> = index_store()
        .read()
        .ok()
        .map(|g| {
            g.iter()
                .filter(|x| !x.title.contains('['))
                .take(50)
                .map(|x| x.topic_id.clone())
                .collect()
        })
        .unwrap_or_default();
    let api_titles = if !bare_ids.is_empty() {
        fetch_topic_titles_api(&bare_ids).await
    } else {
        HashMap::new()
    };

    let mut enriched_items: Vec<RuTrackerPs4Topic> = Vec::new();
    if !api_titles.is_empty() {
        if let Ok(mut w) = index_store().write() {
            for item in w.iter_mut() {
                if let Some(full_t) = api_titles.get(&item.topic_id) {
                    if !full_t.is_empty() && full_t != &item.title {
                        item.title = full_t.clone();
                        let new_cusa = extract_cusa(full_t);
                        if !new_cusa.is_empty() { item.title_id = new_cusa; }
                        let new_fw = extract_fw(full_t);
                        if !new_fw.is_empty() { item.firmware = new_fw; }
                        let (hr, lg) = detect_topic_language(full_t, &item.title_id);
                        item.has_rus = hr;
                        item.language = lg;
                        enriched_items.push(item.clone());
                        changed += 1;
                    }
                }
            }
        }
    }

    // 3. Range-stitched PVC stats update (only when requested or manual refresh)
    if include_full_pvc {
        if let Ok(raw_pvc) = cf_bypass::cf_https_get_range_stitched("api.rutracker.cc", "/v1/static/pvc/f/973", 10_240).await {
            if let Ok(val) = serde_json::from_slice::<Value>(&raw_pvc) {
                if let Some(map) = val.get("result").and_then(|v| v.as_object()) {
                    if !map.is_empty() {
                        PVC_FORUM_TOTAL.store(map.len(), Ordering::Relaxed);
                    }
                    let mut missing_entries: Vec<(String, i64, u32, u64, String)> = Vec::new();
                    if let Ok(mut w) = index_store().write() {
                        let known_ids: HashSet<String> = w.iter().map(|x| x.topic_id.clone()).collect();
                        for d in &mut delta {
                            if let Some(arr) = map.get(&d.topic_id).and_then(|x| x.as_array()) {
                                if arr.len() >= 8 {
                                    d.seeds = arr[1].as_u64().unwrap_or(0) as u32;
                                    d.reg_time = arr[2].as_i64().unwrap_or(0);
                                    d.size_bytes = arr[3].as_u64().unwrap_or(0);
                                    d.size_text = fmt_size_bytes(d.size_bytes);
                                    d.info_hash = arr[7].as_str().unwrap_or("").to_ascii_uppercase();
                                }
                            }
                        }
                        for item in w.iter_mut() {
                            if let Some(arr) = map.get(&item.topic_id).and_then(|x| x.as_array()) {
                                if arr.len() >= 8 {
                                    let new_sd = arr[1].as_u64().unwrap_or(item.seeds as u64) as u32;
                                    if new_sd != item.seeds { item.seeds = new_sd; changed += 1; }
                                    item.size_bytes = arr[3].as_u64().unwrap_or(item.size_bytes);
                                    item.size_text = fmt_size_bytes(item.size_bytes);
                                    if let Some(h) = arr[7].as_str() {
                                        if h.len() == 40 { item.info_hash = h.to_ascii_uppercase(); }
                                    }
                                }
                            }
                        }
                        for (tid, v) in map {
                            if known_ids.contains(tid) || delta.iter().any(|d| d.topic_id == *tid) {
                                continue;
                            }
                            if let Some(arr) = v.as_array() {
                                if arr.len() >= 8 {
                                    let sd = arr[1].as_u64().unwrap_or(0) as u32;
                                    let rt = arr[2].as_i64().unwrap_or(0);
                                    let sz = arr[3].as_u64().unwrap_or(0);
                                    let ih = arr[7].as_str().unwrap_or("").to_ascii_uppercase();
                                    missing_entries.push((tid.clone(), rt, sd, sz, ih));
                                }
                            }
                        }
                    }
                    if !missing_entries.is_empty() {
                        missing_entries.sort_by(|a, b| b.1.cmp(&a.1));
                        missing_entries.truncate(500);
                        let missing_ids: Vec<String> = missing_entries.iter().map(|x| x.0.clone()).collect();
                        let new_titles = fetch_topic_titles_api(&missing_ids).await;
                        for (tid, rt, sd, sz, ih) in missing_entries {
                            if let Some(title) = new_titles.get(&tid) {
                                let tid_code = extract_cusa(title);
                                let (has_rus, language) = detect_topic_language(title, &tid_code);
                                delta.push(RuTrackerPs4Topic {
                                    url: format!("https://rutracker.org/forum/viewtopic.php?t={tid}"),
                                    download_url: format!("https://rutracker.org/forum/dl.php?t={tid}"),
                                    topic_id: tid,
                                    has_rus,
                                    language,
                                    firmware: extract_fw(title),
                                    version: crate::services::portals::extract_version(title),
                                    region: crate::services::portals::extract_region(title),
                                    title_id: tid_code,
                                    title: title.clone(),
                                    size_text: fmt_size_bytes(sz),
                                    size_bytes: sz,
                                    reg_time: rt,
                                    seeds: sd,
                                    info_hash: ih,
                                    forum: "973".into(),
                                    source: "live".into(),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // Merge delta entries into in-memory index store
    if !delta.is_empty() {
        if let Ok(mut w) = index_store().write() {
            let mut by_id: HashMap<String, usize> = w.iter().enumerate().map(|(i, x)| (x.topic_id.clone(), i)).collect();
            for item in &delta {
                if let Some(&idx) = by_id.get(&item.topic_id) {
                    if !item.title.is_empty() && item.title != w[idx].title {
                        w[idx].title = item.title.clone();
                        let (hr, lg) = detect_topic_language(&w[idx].title, &w[idx].title_id);
                        w[idx].has_rus = hr;
                        w[idx].language = lg;
                        changed += 1;
                    }
                    if item.seeds > w[idx].seeds {
                        w[idx].seeds = item.seeds;
                        changed += 1;
                    }
                    if !item.info_hash.is_empty() && item.info_hash != w[idx].info_hash {
                        w[idx].info_hash = item.info_hash.clone();
                        changed += 1;
                    }
                } else {
                    by_id.insert(item.topic_id.clone(), w.len());
                    w.push(item.clone());
                    changed += 1;
                }
            }
        }
    }

    if changed > 0 && (!delta.is_empty() || !enriched_items.is_empty()) {
        let _ = std::fs::create_dir_all(cache_dir);
        let dst = cache_dir.join("rutracker_ps4_delta.json");
        // Merge existing persisted delta with incoming delta and enriched API titles atomically
        let mut merged_map: HashMap<String, RuTrackerPs4Topic> = std::fs::read_to_string(&dst)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<RuTrackerPs4Topic>>(&s).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|t| (t.topic_id.clone(), t))
            .collect();
        for item in enriched_items {
            merged_map.insert(item.topic_id.clone(), item);
        }
        for item in delta {
            merged_map.insert(item.topic_id.clone(), item);
        }
        let merged_vec: Vec<RuTrackerPs4Topic> = merged_map.into_values().collect();
        if let Ok(js) = serde_json::to_vec(&merged_vec) {
            let _ = crate::storage::atomic_write(&dst, &js);
        }
    }
    Ok((changed, cached_offline_index_len()))
}

/// Refreshes newest PS4 topics via live Atom feed + PVC stats through Cloudflare TLS-Record-SNI-Split.
pub async fn refresh_ps4_index_live(cache_dir: &Path) -> Result<usize> {
    refresh_ps4_index_incremental(cache_dir, true).await.map(|(_, tot)| tot)
}

/// Crawls ALL pages of forum f=973 using an authenticated RuTracker session (cookie / cf_clearance).
/// Persists all discovered topics into `rutracker_ps4_delta.json` so all ~4,192 topics become offline-searchable.
pub async fn crawl_forum_f973_all_pages(
    mirror: &str,
    cookie: &str,
    cf_clearance: &str,
    user_agent: &str,
    proxy: &str,
    use_doh: bool,
    cache_dir: &Path,
) -> Result<(usize, usize)> {
    let ck = cookie_header_value(cookie, cf_clearance);
    if ck.is_empty() {
        return Ok((0, cached_offline_index_len()));
    }
    let ua = if user_agent.trim().is_empty() { cf_bypass::DEFAULT_UA } else { user_agent.trim() };
    let mut active_mirror = String::new();
    let mut first_html = String::new();

    for m in mirror_list(mirror) {
        let url = format!("{m}/forum/viewforum.php?f=973&start=0");
        let hdrs = vec![("User-Agent", ua), ("Cookie", &ck)];
        if let Ok((status, bytes)) = cf_bypass::smart_fetch_bytes(&url, &hdrs, proxy, use_doh, 12).await {
            let html = decode_cp1251_or_utf8(&bytes);
            if status == 200 && !html.contains("cf-challenge") && !html.contains("Just a moment") {
                let parsed = parse_rutracker_forum_html(&html, &m);
                if !parsed.is_empty() {
                    active_mirror = m;
                    first_html = html;
                    break;
                }
            }
        }
    }
    if active_mirror.is_empty() {
        return Err(anyhow!("rutracker_auth_or_cf_required"));
    }

    static START_RE: OnceLock<Regex> = OnceLock::new();
    let max_start = START_RE
        .get_or_init(|| Regex::new(r"viewforum\.php\?f=973&(?:amp;)?start=(\d+)").unwrap())
        .captures_iter(&first_html)
        .filter_map(|c| c[1].parse::<usize>().ok())
        .max()
        .unwrap_or(0)
        .min(5000);

    let mut all_parsed: Vec<RuTrackerPs4Topic> = parse_rutracker_forum_html(&first_html, &active_mirror);
    let mut starts: Vec<usize> = (50..=max_start).step_by(50).collect();
    // Cap safely at 99 extra pages (100 total = 5,000 topics)
    starts.truncate(99);

    for chunk in starts.chunks(3) {
        let mut js = tokio::task::JoinSet::new();
        for &st in chunk {
            let url = format!("{active_mirror}/forum/viewforum.php?f=973&start={st}");
            let m_c = active_mirror.clone();
            let ck_c = ck.clone();
            let ua_c = ua.to_string();
            let px_c = proxy.to_string();
            js.spawn(async move {
                let hdrs = vec![("User-Agent", ua_c.as_str()), ("Cookie", ck_c.as_str())];
                let (status, bytes) = cf_bypass::smart_fetch_bytes(&url, &hdrs, &px_c, use_doh, 12).await.ok()?;
                if status != 200 { return None; }
                let html = decode_cp1251_or_utf8(&bytes);
                if html.contains("cf-challenge") || html.contains("Just a moment") { return None; }
                Some(parse_rutracker_forum_html(&html, &m_c))
            });
        }
        let mut got_any = false;
        while let Some(res) = js.join_next().await {
            if let Ok(Some(items)) = res {
                if !items.is_empty() {
                    got_any = true;
                    all_parsed.extend(items);
                }
            }
        }
        if !got_any {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }

    let mut changed = 0usize;
    let mut to_persist: Vec<RuTrackerPs4Topic> = Vec::new();
    if !all_parsed.is_empty() {
        if let Ok(mut w) = index_store().write() {
            let mut by_id: HashMap<String, usize> = w.iter().enumerate().map(|(i, x)| (x.topic_id.clone(), i)).collect();
            for item in all_parsed {
                if let Some(&idx) = by_id.get(&item.topic_id) {
                    if !item.title.is_empty() && item.title.len() > w[idx].title.len() {
                        w[idx].title = item.title;
                        let cusa = extract_cusa(&w[idx].title);
                        if !cusa.is_empty() { w[idx].title_id = cusa; }
                        let ver = crate::services::portals::extract_version(&w[idx].title);
                        if !ver.is_empty() { w[idx].version = ver; }
                        let reg = crate::services::portals::extract_region(&w[idx].title);
                        if !reg.is_empty() { w[idx].region = reg; }
                        let fw = extract_fw(&w[idx].title);
                        if !fw.is_empty() { w[idx].firmware = fw; }
                        let (hr, lg) = detect_topic_language(&w[idx].title, &w[idx].title_id);
                        w[idx].has_rus = hr;
                        w[idx].language = lg;
                        to_persist.push(w[idx].clone());
                        changed += 1;
                    } else if item.seeds > w[idx].seeds {
                        w[idx].seeds = item.seeds;
                    }
                } else {
                    by_id.insert(item.topic_id.clone(), w.len());
                    to_persist.push(item.clone());
                    w.push(item);
                    changed += 1;
                }
            }
        }
    }

    if !to_persist.is_empty() {
        let _ = std::fs::create_dir_all(cache_dir);
        let dst = cache_dir.join("rutracker_ps4_delta.json");
        let mut merged_map: HashMap<String, RuTrackerPs4Topic> = std::fs::read_to_string(&dst)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<RuTrackerPs4Topic>>(&s).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|t| (t.topic_id.clone(), t))
            .collect();
        for item in to_persist {
            merged_map.insert(item.topic_id.clone(), item);
        }
        let merged_vec: Vec<RuTrackerPs4Topic> = merged_map.into_values().collect();
        if let Ok(js) = serde_json::to_vec(&merged_vec) {
            let _ = crate::storage::atomic_write(&dst, &js);
        }
    }
    Ok((changed, cached_offline_index_len()))
}

fn cookie_header_value(cookie: &str, cf_clearance: &str) -> String {
    let mut parts = Vec::new();
    let ck_t = cookie.trim();
    if !ck_t.is_empty() {
        if ck_t.contains('=') { parts.push(ck_t.trim_end_matches(';').to_string()); }
        else { parts.push(format!("bb_session={ck_t}")); }
    }
    let cf_t = cf_clearance.trim();
    if !cf_t.is_empty() {
        if cf_t.contains('=') { parts.push(cf_t.to_string()); }
        else { parts.push(format!("cf_clearance={cf_t}")); }
    }
    parts.join("; ")
}

fn mirror_list(preferred: &str) -> Vec<String> {
    let mut out = Vec::new();
    let p = preferred.trim().trim_end_matches('/');
    if !p.is_empty() { out.push(p.to_string()); }
    for &m in MIRRORS {
        if !out.iter().any(|x| x.eq_ignore_ascii_case(m)) {
            out.push(m.to_string());
        }
    }
    out
}

pub fn build_client(cookie: &str, cf_clearance: &str, user_agent: &str) -> Result<reqwest::Client> {
    let ck = cookie_header_value(cookie, cf_clearance);
    cf_bypass::build_doh_client("", &ck, user_agent, true, 12)
}

/// CP1251 RuTracker login POST returning `bb_session` cookie across all 3 mirrors via CF bypass.
pub async fn login_rutracker(
    username: &str,
    password: &str,
    preferred_mirror: &str,
    proxy: &str,
    use_doh: bool,
) -> Result<String> {
    let (eu, _, _) = encoding_rs::WINDOWS_1251.encode(username.trim());
    let (ep, _, _) = encoding_rs::WINDOWS_1251.encode(password);
    let enc = |b: &[u8]| b.iter().map(|x| format!("%{x:02X}")).collect::<String>();
    let body = format!("login_username={}&login_password={}&login=%C2%F5%EE%E4", enc(&eu), enc(&ep));

    for mirror in mirror_list(preferred_mirror) {
        if let Ok(client) = cf_bypass::build_doh_client(proxy, "", cf_bypass::DEFAULT_UA, use_doh, 10) {
            if let Ok(resp) = client
                .post(format!("{mirror}/forum/login.php"))
                .header("Content-Type", "application/x-www-form-urlencoded")
                .header("Referer", format!("{mirror}/forum/index.php"))
                .body(body.clone())
                .send()
                .await
            {
                for hv in resp.headers().get_all(reqwest::header::SET_COOKIE).iter() {
                    if let Ok(s) = hv.to_str() {
                        if let Some(pair) = s.split(';').next() {
                            if pair.trim().starts_with("bb_session=") {
                                return Ok(pair.trim().to_string());
                            }
                        }
                    }
                }
            }
        }
        if proxy.trim().is_empty() && use_doh {
            if let Ok(parsed) = url::Url::parse(&mirror) {
                if let Some(host) = parsed.host_str() {
                    let ref_hdr = format!("{mirror}/forum/index.php");
                    if let Ok(resp) = cf_bypass::cf_https_request(
                        "POST",
                        host,
                        "/forum/login.php",
                        &[
                            ("Content-Type", "application/x-www-form-urlencoded"),
                            ("Referer", &ref_hdr),
                        ],
                        body.as_bytes(),
                        cf_bypass::TlsSplitMode::TlsRecordSniSplit,
                        10,
                        true,
                    )
                    .await
                    {
                        for sc in resp.set_cookies {
                            if let Some(pair) = sc.split(';').next() {
                                if pair.trim().starts_with("bb_session=") {
                                    return Ok(pair.trim().to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Err(anyhow!("rutracker_login_failed"))
}

/// Live PS4-only search (forum 973) with CP1251 encoding, DoH + CF TLS-Record-SNI-Split,
/// and automatic instant fallback to embedded offline PS4 index so users never hit an empty error page!
pub async fn search_ps4_live(
    mirror: &str,
    query: &str,
    cookie: &str,
    cf_clearance: &str,
    user_agent: &str,
    proxy: &str,
    use_doh: bool,
) -> (Vec<RuTrackerPs4Topic>, bool, bool, String) {
    let ck = cookie_header_value(cookie, cf_clearance);
    let ua = if user_agent.trim().is_empty() { cf_bypass::DEFAULT_UA } else { user_agent.trim() };
    let q_trim = query.trim();
    let (enc_q, _, _) = encoding_rs::WINDOWS_1251.encode(q_trim);
    let nm: String = enc_q.iter().map(|b| format!("%{b:02X}")).collect();

    let mut needs_browser = false;
    let mut last_err = String::new();

    for m in mirror_list(mirror) {
        let url = if q_trim.is_empty() {
            format!("{m}/forum/viewforum.php?f=973")
        } else {
            format!("{m}/forum/tracker.php?f=973&nm={nm}")
        };
        let mut hdrs = vec![("User-Agent", ua)];
        if !ck.is_empty() { hdrs.push(("Cookie", &ck)); }

        match cf_bypass::smart_fetch_bytes(&url, &hdrs, proxy, use_doh, 10).await {
            Ok((status, bytes)) => {
                let html = decode_cp1251_or_utf8(&bytes);
                if status == 403 || html.contains("cf-challenge") || html.contains("Just a moment") {
                    needs_browser = true;
                    last_err = "cloudflare_challenge".into();
                    continue;
                }
                if html.contains("name=\"login_username\"") && !html.contains("trs-tr-") && !html.contains("torTopic") {
                    needs_browser = true;
                    last_err = "auth_required".into();
                    continue;
                }
                let parsed = parse_rutracker_forum_html(&html, &m);
                if !parsed.is_empty() {
                    if let Ok(mut w) = index_store().write() {
                        let mut by_id: HashMap<String, usize> = w.iter().enumerate().map(|(i, x)| (x.topic_id.clone(), i)).collect();
                        for p_item in &parsed {
                            if let Some(&idx) = by_id.get(&p_item.topic_id) {
                                if p_item.seeds > w[idx].seeds { w[idx].seeds = p_item.seeds; }
                                if w[idx].size_bytes == 0 && p_item.size_bytes > 0 {
                                    w[idx].size_bytes = p_item.size_bytes;
                                    w[idx].size_text = p_item.size_text.clone();
                                }
                                if !p_item.title.is_empty() && p_item.title.len() > w[idx].title.len() {
                                    w[idx].title = p_item.title.clone();
                                    let cusa = extract_cusa(&w[idx].title);
                                    if !cusa.is_empty() { w[idx].title_id = cusa; }
                                    let fw = extract_fw(&w[idx].title);
                                    if !fw.is_empty() { w[idx].firmware = fw; }
                                    let (hr, lg) = detect_topic_language(&w[idx].title, &w[idx].title_id);
                                    w[idx].has_rus = hr;
                                    w[idx].language = lg;
                                }
                            } else {
                                by_id.insert(p_item.topic_id.clone(), w.len());
                                w.push(p_item.clone());
                            }
                        }
                    }
                    return (parsed, false, true, String::new());
                }
            }
            Err(e) => {
                last_err = e.to_string();
            }
        }
    }

    // Automatic instant fallback to embedded offline PS4 index (4,192+ real topics!)
    let fallback = search_ps4_instant(q_trim, false, 5000);
    (fallback, needs_browser, false, last_err)
}

fn parse_rutracker_forum_html(html: &str, base: &str) -> Vec<RuTrackerPs4Topic> {
    static TOPIC_RE: OnceLock<Regex> = OnceLock::new();
    static SEED_RE: OnceLock<Regex> = OnceLock::new();
    static SZ_RE: OnceLock<Regex> = OnceLock::new();
    static TAG_RE: OnceLock<Regex> = OnceLock::new();

    static ROW_RE: OnceLock<Regex> = OnceLock::new();
    let row_re = ROW_RE.get_or_init(|| Regex::new(r"(?is)<tr\b[^>]*>.*?</tr>").unwrap());
    let topic_re = TOPIC_RE.get_or_init(|| Regex::new(r#"(?is)href="(?:viewtopic\.php\?t=|https?://[^"]*/viewtopic\.php\?t=)(\d+)"[^>]*>(.*?)</a>"#).unwrap());
    let seed_re = SEED_RE.get_or_init(|| Regex::new(r#"(?is)class="[^"]*seedmed[^"]*"[^>]*>(?:<[^>]+>)*(\d+)"#).unwrap());
    let sz_re = SZ_RE.get_or_init(|| Regex::new(r#"(?is)(?:data-ts_text="(\d+)"|class="[^"]*tor-size[^"]*"[^>]*data-ts_text="(\d+)")"#).unwrap());
    let tag_re = TAG_RE.get_or_init(|| Regex::new(r"<[^>]+>").unwrap());

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let push_topic = |out: &mut Vec<RuTrackerPs4Topic>, seen: &mut HashSet<String>, tid: String, raw_title: &str, row_ctx: &str| {
        if !seen.insert(tid.clone()) { return; }
        let title = sanitize_dashes(
            &tag_re.replace_all(raw_title, "").replace("&quot;", "\"").replace("&amp;", "&").trim(),
        );
        if title.len() < 4 { return; }
        let seeds = seed_re.captures(row_ctx).and_then(|c| c[1].parse().ok()).unwrap_or(0u32);
        let size_bytes = sz_re
            .captures(row_ctx)
            .and_then(|c| c.get(1).or_else(|| c.get(2)))
            .and_then(|m| m.as_str().parse().ok())
            .unwrap_or(0u64);
        let info_hash = lookup_info_hash(&tid);
        let tid_code = extract_cusa(&title);
        let (has_rus, language) = detect_topic_language(&title, &tid_code);
        out.push(RuTrackerPs4Topic {
            url: format!("{base}/forum/viewtopic.php?t={tid}"),
            download_url: format!("{base}/forum/dl.php?t={tid}"),
            topic_id: tid,
            has_rus,
            language,
            title_id: tid_code,
            version: crate::services::portals::extract_version(&title),
            region: crate::services::portals::extract_region(&title),
            firmware: extract_fw(&title),
            size_text: fmt_size_bytes(size_bytes),
            size_bytes,
            reg_time: 0,
            seeds,
            info_hash,
            title,
            forum: "973".into(),
            source: "live".into(),
        });
    };

    for rcap in row_re.find_iter(html) {
        let row_html = rcap.as_str();
        if let Some(tcap) = topic_re.captures(row_html) {
            push_topic(&mut out, &mut seen, tcap[1].to_string(), &tcap[2], row_html);
            if out.len() >= 250 { break; }
        }
    }
    if out.is_empty() {
        for cap in topic_re.captures_iter(html) {
            push_topic(&mut out, &mut seen, cap[1].to_string(), &cap[2], &cap[0]);
            if out.len() >= 250 { break; }
        }
    }
    out
}

/// Validates that raw `.torrent` bytes match expected 40-char hex SHA-1 BTIH.
pub fn validate_torrent_hash(bytes: &[u8], expected_hex: &str) -> bool {
    if bytes.len() < 40 || !bytes.starts_with(b"d") {
        return false;
    }
    let Some(pos) = bytes.windows(6).position(|w| w == b"4:info") else { return false };
    let info_start = pos + 6;
    let Some(info_end) = bencode_skip(bytes, info_start) else { return false };
    let hash = format!("{:X}", Sha1::digest(&bytes[info_start..info_end]));
    expected_hex.trim().is_empty() || hash.eq_ignore_ascii_case(expected_hex.trim())
}

fn bencode_skip(data: &[u8], pos: usize) -> Option<usize> {
    let b = *data.get(pos)?;
    if b.is_ascii_digit() {
        let colon = data[pos..].iter().position(|&c| c == b':')? + pos;
        let len: usize = std::str::from_utf8(&data[pos..colon]).ok()?.parse().ok()?;
        let end = colon + 1 + len;
        (end <= data.len()).then_some(end)
    } else if b == b'i' {
        let e = data[pos + 1..].iter().position(|&c| c == b'e')? + pos + 1;
        Some(e + 1)
    } else if b == b'l' || b == b'd' {
        let mut p = pos + 1;
        while p < data.len() && data[p] != b'e' {
            p = bencode_skip(data, p)?;
        }
        (p < data.len()).then_some(p + 1)
    } else {
        None
    }
}

/// Fast cascading `.torrent` prefetch: disk cache -> itorrents.net (CF bypass) -> dl.php.
pub async fn fetch_torrent_bytes_fast(
    topic_id: &str,
    info_hash: &str,
    mirror: &str,
    cookie: &str,
    cf_clearance: &str,
    user_agent: &str,
    proxy: &str,
    use_doh: bool,
    cache_dir: &Path,
) -> Option<Vec<u8>> {
    let tid = topic_id.trim().trim_start_matches('t');
    let ih = if !info_hash.trim().is_empty() {
        info_hash.trim().to_ascii_uppercase()
    } else {
        lookup_info_hash(tid)
    };
    let t_dir = cache_dir.join("torrents");
    let _ = std::fs::create_dir_all(&t_dir);
    let key = if !ih.is_empty() { ih.clone() } else { format!("t_{tid}") };
    let cached = t_dir.join(format!("{key}.torrent"));
    if let Ok(raw) = std::fs::read(&cached) {
        if validate_torrent_hash(&raw, &ih) {
            return Some(raw);
        }
    }

    if ih.len() == 40 {
        let path = format!("/torrent/{ih}.torrent");
        if let Ok(resp) = cf_bypass::cf_https_request(
            "GET",
            "itorrents.net",
            &path,
            &[("Accept", "application/x-bittorrent,*/*")],
            &[],
            cf_bypass::TlsSplitMode::TlsRecordSniSplit,
            7,
            true,
        )
        .await
        {
            if resp.status == 200 && validate_torrent_hash(&resp.body, &ih) {
                let _ = std::fs::write(&cached, &resp.body);
                return Some(resp.body);
            }
        }
    }

    let ck = cookie_header_value(cookie, cf_clearance);
    let ua = if user_agent.trim().is_empty() { cf_bypass::DEFAULT_UA } else { user_agent.trim() };
    for m in mirror_list(mirror) {
        let url = format!("{m}/forum/dl.php?t={tid}");
        let ref_u = format!("{m}/forum/viewtopic.php?t={tid}");
        let mut hdrs = vec![("User-Agent", ua), ("Referer", &ref_u)];
        if !ck.is_empty() { hdrs.push(("Cookie", &ck)); }
        if let Ok((200, raw)) = cf_bypass::smart_fetch_bytes(&url, &hdrs, proxy, use_doh, 9).await {
            if validate_torrent_hash(&raw, &ih) {
                let _ = std::fs::write(&cached, &raw);
                return Some(raw);
            }
        }
    }
    None
}

pub async fn fetch_topic_magnet_and_clouds(
    mirror: &str,
    topic_id: &str,
    cookie: &str,
    cf_clearance: &str,
    user_agent: &str,
    proxy: &str,
    use_doh: bool,
) -> Result<(String, Vec<CloudLink>, bool)> {
    let tid = topic_id.trim().trim_start_matches('t');
    let known_ih = lookup_info_hash(tid);
    let ck = cookie_header_value(cookie, cf_clearance);
    let ua = if user_agent.trim().is_empty() { cf_bypass::DEFAULT_UA } else { user_agent.trim() };
    let mut hdrs = vec![("User-Agent", ua)];
    if !ck.is_empty() { hdrs.push(("Cookie", &ck)); }

    let mut magnet = if known_ih.len() == 40 {
        build_magnet_with_trackers(&known_ih, &format!("PS4_t{tid}"))
    } else {
        String::new()
    };
    let mut clouds = Vec::new();
    let mut needs_browser = false;

    for m in mirror_list(mirror) {
        let url = format!("{m}/forum/viewtopic.php?t={tid}");
        if let Ok((status, bytes)) = cf_bypass::smart_fetch_bytes(&url, &hdrs, proxy, use_doh, 8).await {
            let html = decode_cp1251_or_utf8(&bytes);
            if status == 403 || html.contains("cf-challenge") {
                needs_browser = true;
                continue;
            }
            if let Ok(mag_re) = Regex::new(r#"magnet:\?xt=urn:btih:[A-Za-z0-9]+[^"'<\s]*"#) {
                if let Some(m) = mag_re.find(&html) {
                    magnet = m.as_str().replace("&amp;", "&");
                }
            }
            clouds = extract_cloud_links(&html);
            needs_browser = false;
            break;
        }
    }

    // If we already know the real info-hash from our embedded PS4 index, DO NOT block the user with CF modal!
    if !magnet.is_empty() {
        return Ok((magnet, clouds, false));
    }
    Ok((magnet, clouds, needs_browser))
}

pub fn extract_cloud_links(text: &str) -> Vec<CloudLink> {
    let patterns = [
        ("Yandex.Disk", r#"https?://disk\.yandex\.[a-z]+/[^\s"'<>]+"#),
        ("Google Drive", r#"https?://drive\.google\.com/[^\s"'<>]+"#),
        ("MEGA", r#"https?://mega\.nz/[^\s"'<>]+"#),
        ("MediaFire", r#"https?://(?:www\.)?mediafire\.com/[^\s"'<>]+"#),
        ("Dropbox", r#"https?://(?:www\.)?dropbox\.com/[^\s"'<>]+"#),
        ("PixelDrain", r#"https?://pixeldrain\.com/[^\s"'<>]+"#),
        ("GoFile", r#"https?://gofile\.io/d/[^\s"'<>]+"#),
        ("VikingFile", r#"https?://vikingfile\.com/f/[^\s"'<>]+"#),
        ("BuzzHeavier", r#"https?://buzzheavier\.com/[^\s"'<>]+"#),
        ("1Fichier", r#"https?://1fichier\.com/\?[^\s"'<>]+"#),
        ("Mail.ru Cloud", r#"https?://cloud\.mail\.ru/public/[^\s"'<>]+"#),
        ("WDfiles", r#"https?://wdfiles\.ru/[^\s"'<>]+"#),
        ("WorkUpload", r#"https?://workupload\.com/file/[^\s"'<>]+"#),
        ("GitHub Releases", r#"https?://github\.com/[^/\s]+/[^/\s]+/releases/[^\s"'<>]+"#),
    ];
    let mut out = Vec::new();
    for (provider, pat) in patterns {
        if let Ok(re) = Regex::new(pat) {
            for m in re.find_iter(text) {
                let u = m.as_str().to_string();
                if !out.iter().any(|l: &CloudLink| l.url == u) {
                    out.push(CloudLink { provider: provider.into(), url: u });
                }
            }
        }
    }
    out
}

fn is_ps4_downloadable_name(name: &str) -> bool {
    let low = name.trim().to_ascii_lowercase();
    if matches!(
        low.rsplit('.').next(),
        Some("pkg" | "zip" | "rar" | "7z" | "torrent" | "tar" | "zst" | "gz" | "bz2" | "xz" | "lz4")
    ) {
        return true;
    }
    let lb = low.as_bytes();
    if lb.len() >= 4 && lb[lb.len() - 4] == b'.' && lb[lb.len() - 3..].iter().all(|b| b.is_ascii_digit()) {
        return true;
    }
    false
}

fn host_matches(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

/// Resolves single files AND multi-file cloud folders (GoFile, Yandex.Disk, PixelDrain lists)
/// into `(suggested_filename, direct_download_url)` pairs.
pub async fn resolve_cloud_direct_urls(
    client: &reqwest::Client,
    url: &str,
) -> Result<Vec<(String, String)>> {
    if crate::web::is_ssrf_blocked_async(url).await {
        return Err(anyhow!("Blocked private/loopback cloud URL"));
    }
    let parsed = url::Url::parse(url.trim()).map_err(|_| anyhow!("Invalid cloud URL"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(anyhow!("Unsupported cloud URL scheme"));
    }
    let host = parsed
        .host_str()
        .map(|h| h.to_ascii_lowercase())
        .ok_or_else(|| anyhow!("Missing cloud URL host"))?;
    let path = parsed.path();

    if host_matches(&host, "pixeldrain.com") && path.starts_with("/l/") {
        let id = path.trim_start_matches("/l/").split('/').next().unwrap_or("");
        if let Ok(val) = client
            .get(format!("https://pixeldrain.com/api/list/{id}"))
            .send()
            .await?
            .json::<Value>()
            .await
        {
            let mut out = Vec::new();
            if let Some(files) = val.get("files").and_then(|v| v.as_array()) {
                for f in files {
                    let fid = f.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    let fname = f.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    if !fid.is_empty() {
                        out.push((fname, format!("https://pixeldrain.com/api/file/{fid}?download")));
                    }
                }
            }
            if !out.is_empty() {
                return Ok(out);
            }
        }
    }

    if host_matches(&host, "pixeldrain.com") && path.starts_with("/u/") {
        let id = path.trim_start_matches("/u/").split('/').next().unwrap_or("");
        let mut fname = String::new();
        if let Ok(resp) = client.get(format!("https://pixeldrain.com/api/file/{id}/info")).send().await {
            if let Ok(info) = resp.json::<Value>().await {
                if let Some(n) = info.get("name").and_then(|v| v.as_str()) {
                    fname = n.to_string();
                }
            }
        }
        return Ok(vec![(fname, format!("https://pixeldrain.com/api/file/{id}?download"))]);
    }

    if host == "disk.yandex.ru" || host == "disk.yandex.com" || host == "yadi.sk" || host.starts_with("disk.yandex.") {
        let enc: String = url::form_urlencoded::byte_serialize(url.as_bytes()).collect();
        let meta_api = format!("https://cloud-api.yandex.net/v1/disk/public/resources?public_key={enc}&limit=100");
        if let Ok(resp) = client.get(&meta_api).send().await {
            if let Ok(val) = resp.json::<Value>().await {
                let rtype = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
                if rtype == "dir" {
                    let mut out = Vec::new();
                    if let Some(items) = val.pointer("/_embedded/items").and_then(|v| v.as_array()) {
                        for it in items {
                            if it.get("type").and_then(|v| v.as_str()) != Some("file") {
                                continue;
                            }
                            let name = it.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            if !is_ps4_downloadable_name(&name) {
                                continue;
                            }
                            if let Some(href) = it.get("file").and_then(|v| v.as_str()) {
                                out.push((name, href.to_string()));
                            } else if let Some(rpath) = it.get("path").and_then(|v| v.as_str()) {
                                let ep: String = url::form_urlencoded::byte_serialize(rpath.as_bytes()).collect();
                                let dl_api = format!("https://cloud-api.yandex.net/v1/disk/public/resources/download?public_key={enc}&path={ep}");
                                if let Ok(dr) = client.get(&dl_api).send().await {
                                    if let Ok(dv) = dr.json::<Value>().await {
                                        if let Some(href) = dv.get("href").and_then(|v| v.as_str()) {
                                            out.push((name, href.to_string()));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if !out.is_empty() {
                        return Ok(out);
                    }
                } else if rtype == "file" {
                    let name = val.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    if let Some(href) = val.get("file").and_then(|v| v.as_str()) {
                        return Ok(vec![(name, href.to_string())]);
                    }
                }
            }
        }
        let api = format!("https://cloud-api.yandex.net/v1/disk/public/resources/download?public_key={enc}");
        let val: Value = client.get(api).send().await?.json().await?;
        if let Some(href) = val.get("href").and_then(|v| v.as_str()) {
            return Ok(vec![(String::new(), href.to_string())]);
        }
    }

    if host == "drive.google.com" && path.starts_with("/file/d/") {
        let id = path.trim_start_matches("/file/d/").split('/').next().unwrap_or("");
        return Ok(vec![(String::new(), format!("https://drive.usercontent.google.com/download?id={id}&export=download&confirm=t"))]);
    }

    if host_matches(&host, "dropbox.com") {
        let sep = if url.contains('?') { "&" } else { "?" };
        return Ok(vec![(String::new(), format!("{}{sep}dl=1", url.replace("dl=0", "dl=1")))]);
    }

    if host_matches(&host, "mediafire.com") {
        let html = client.get(url).send().await?.text().await?;
        let re = Regex::new(r#"https://download\d*\.mediafire\.com/[^"'\s<>]+"#)?;
        if let Some(m) = re.find(&html) {
            let direct = m.as_str().to_string();
            let fname = direct.rsplit('/').next().unwrap_or("").split('?').next().unwrap_or("").to_string();
            return Ok(vec![(fname, direct)]);
        }
    }

    if host_matches(&host, "workupload.com") && path.starts_with("/file/") {
        let id = path.trim_start_matches("/file/").split('/').next().unwrap_or("");
        let api = format!("https://workupload.com/api/file/getDownloadServer/{id}");
        if let Ok(val) = client.get(api).send().await?.json::<Value>().await {
            if let Some(u) = val.pointer("/data/url").and_then(|v| v.as_str()) {
                return Ok(vec![(String::new(), u.to_string())]);
            }
        }
    }

    if host_matches(&host, "wdfiles.ru") {
        let html = client.get(url).send().await?.text().await?;
        let re = Regex::new(r#"https?://wdfiles\.ru/[^\s"'<>]*/download/[^\s"'<>]+"#)?;
        if let Some(m) = re.find(&html) {
            return Ok(vec![(String::new(), m.as_str().to_string())]);
        }
    }

    if host_matches(&host, "gofile.io") && path.starts_with("/d/") {
        let id = path.trim_start_matches("/d/").split('/').next().unwrap_or("");
        if let Ok(tok_val) = client.post("https://api.gofile.io/accounts").send().await?.json::<Value>().await {
            if let Some(tok) = tok_val.pointer("/data/token").and_then(|v| v.as_str()) {
                if let Ok(cnt) = client
                    .get(format!("https://api.gofile.io/contents/{id}?wt=4fd6sg89d7s6"))
                    .header("Authorization", format!("Bearer {tok}"))
                    .send()
                    .await?
                    .json::<Value>()
                    .await
                {
                    let mut out = Vec::new();
                    if let Some(children) = cnt.pointer("/data/children").and_then(|v| v.as_object()) {
                        for (_, child) in children {
                            if let Some(link) = child.get("link").and_then(|v| v.as_str()) {
                                let name = child.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                out.push((name, link.to_string()));
                            }
                        }
                    }
                    out.sort_by(|a, b| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()));
                    if !out.is_empty() {
                        return Ok(out);
                    }
                }
            }
        }
    }

    Err(anyhow!("Direct resolver needs browser or external download for: {url}"))
}

pub async fn resolve_cloud_direct_url(client: &reqwest::Client, url: &str) -> Result<String> {
    let items = resolve_cloud_direct_urls(client, url).await?;
    items
        .into_iter()
        .next()
        .map(|(_, u)| u)
        .ok_or_else(|| anyhow!("No downloadable files found for: {url}"))
}


pub async fn fetch_rutracker_detail(
    mirror: &str,
    topic_id: &str,
    cookie: &str,
    cf_clearance: &str,
    user_agent: &str,
    proxy: &str,
    use_doh: bool,
) -> Result<crate::models::PortalDetail> {
    use std::time::{Duration, Instant};
    static RT_DETAIL_CACHE: OnceLock<RwLock<HashMap<String, (Instant, crate::models::PortalDetail)>>> = OnceLock::new();

    let tid = topic_id.trim().trim_start_matches('t').to_string();
    let cache = RT_DETAIL_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(g) = cache.read() {
        if let Some((ts, cached)) = g.get(&tid) {
            if ts.elapsed() < Duration::from_secs(900) {
                return Ok(cached.clone());
            }
        }
    }

    let indexed = index_store()
        .read()
        .ok()
        .and_then(|g| g.iter().find(|x| x.topic_id == tid).cloned());

    let mut detail = crate::models::PortalDetail {
        site: "rutracker".into(),
        topic_id: tid.clone(),
        url: format!("{}/forum/viewtopic.php?t={tid}", mirror_list(mirror).first().cloned().unwrap_or_else(|| "https://rutracker.org".into())),
        ..Default::default()
    };
    if let Some(t) = indexed {
        detail.title = t.title.clone();
        detail.url = t.url.clone();
        detail.title_id = t.title_id.clone();
        detail.version = t.version.clone();
        detail.region = t.region.clone();
        detail.firmware = t.firmware.clone();
        detail.languages = if t.has_rus { "RUS".into() } else { t.language.clone() };
        detail.size_text = if !t.size_text.is_empty() { t.size_text.clone() } else { fmt_size_bytes(t.size_bytes) };
        detail.seeds = t.seeds;
        detail.info_hash = t.info_hash.clone();
        if t.info_hash.len() == 40 {
            let mag = build_magnet_with_trackers(&t.info_hash, &t.title);
            detail.links.push(crate::models::PortalLink {
                label: format!("Magnet ({})", if !detail.size_text.is_empty() { &detail.size_text } else { "RuTracker" }),
                url: mag,
                kind: "magnet".into(),
                provider: "RuTracker".into(),
                group: "RuTracker PS4".into(),
                part_role: "base".into(),
                part_index: 0,
                size_hint: detail.size_text.clone(),
            });
        }
    }

    let ck = cookie_header_value(cookie, cf_clearance);
    let ua = if user_agent.trim().is_empty() { cf_bypass::DEFAULT_UA } else { user_agent.trim() };
    let mut hdrs = vec![("User-Agent", ua)];
    if !ck.is_empty() { hdrs.push(("Cookie", &ck)); }

    for m in mirror_list(mirror) {
        let u = format!("{m}/forum/viewtopic.php?t={tid}");
        if let Ok((status, bytes)) = tokio::time::timeout(
            Duration::from_millis(4500),
            cf_bypass::smart_fetch_bytes(&u, &hdrs, proxy, use_doh, 4),
        ).await.unwrap_or_else(|_| Err(anyhow!("timeout"))) {
            if status != 200 { continue; }
            let html = decode_cp1251_or_utf8(&bytes);
            if html.contains("cf-challenge") || html.contains("Just a moment") { continue; }
            if let Ok(post_img_re) = Regex::new(r#"(?i)<var[^>]+class=["'][^"']*postImg[^"']*["'][^>]+title=["'](https?://[^"']+)["']"#) {
                for cap in post_img_re.captures_iter(&html) {
                    let img_u = cap[1].to_string();
                    let low = img_u.to_ascii_lowercase();
                    if low.contains("smile") || low.contains("avatar") || low.contains("icon") { continue; }
                    if detail.cover_url.is_empty() {
                        detail.cover_url = img_u;
                    } else if detail.screenshots.len() < 10 && !detail.screenshots.iter().any(|x| x.eq_ignore_ascii_case(&img_u)) {
                        detail.screenshots.push(img_u);
                    }
                }
            }
            let meta = crate::services::portals::extract_rich_portal_metadata(&html, &m, &detail.cover_url);
            if detail.title_id.is_empty() { detail.title_id = meta.title_id; }
            if detail.firmware.is_empty() { detail.firmware = meta.firmware; }
            if detail.version.is_empty() { detail.version = meta.version; }
            if detail.region.is_empty() { detail.region = meta.region; }
            if detail.backport_fw.is_empty() { detail.backport_fw = meta.backport_fw; }
            if detail.description.is_empty() { detail.description = meta.description; }
            if detail.genre.is_empty() { detail.genre = meta.genre; }
            if detail.developer.is_empty() { detail.developer = meta.developer; }
            if detail.release_date.is_empty() { detail.release_date = meta.release_date; }
            if detail.voice_lang.is_empty() { detail.voice_lang = meta.voice_lang; }
            if detail.sub_lang.is_empty() { detail.sub_lang = meta.sub_lang; }
            if detail.screenshots.is_empty() { detail.screenshots = meta.screenshots; }
            for cl in extract_cloud_links(&html) {
                detail.links.push(crate::models::PortalLink {
                    label: cl.provider.clone(),
                    url: cl.url,
                    kind: "cloud".into(),
                    provider: cl.provider,
                    group: "Облачные зеркала".into(),
                    part_role: String::new(),
                    part_index: 0,
                    size_hint: String::new(),
                });
            }
            break;
        }
    }

    if detail.cover_url.is_empty() {
        if let Some(c) = crate::services::portals::lookup_cached_cover_url(&detail.title_id, &detail.title) {
            detail.cover_url = c;
        }
    }
    crate::services::portals::enrich_detail_with_steam(&mut detail).await;

    if let Ok(mut w) = cache.write() {
        if w.len() > 200 {
            w.retain(|_, (ts, _)| ts.elapsed() < Duration::from_secs(900));
            if w.len() > 200 {
                let drop_n = w.len() / 2;
                let mut by_age: Vec<(String, Duration)> = w.iter().map(|(k, (ts, _))| (k.clone(), ts.elapsed())).collect();
                by_age.sort_by(|a, b| b.1.cmp(&a.1));
                for (k, _) in by_age.into_iter().take(drop_n) {
                    w.remove(&k);
                }
            }
        }
        w.insert(tid, (Instant::now(), detail.clone()));
    }
    Ok(detail)
}
