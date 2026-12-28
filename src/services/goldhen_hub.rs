//! Official GoldHEN Ecosystem Hub:
//! - 60 FPS / Resolution Patches (`GoldHEN/GoldHEN_Patch_Repository`)
//! - Game Cheats (`GoldHEN/GoldHEN_Cheat_Repository`)
//! - Remote `/data/GoldHEN/config.ini` editor (including PS4 Pro fan threshold 60-79 C)
//! - Official GoldHEN Plugins (`GoldHEN/GoldHEN_Plugins_Repository`) & `/data/GoldHEN/plugins.ini`
//!
//! Strictly enforces the official GitHub GoldHEN organization URL allowlist.
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Semaphore;

use crate::models::InstalledAppInfo;
use crate::services::ftp_client::FtpClient;
use crate::services::pkg;

pub const GOLDHEN_PATCH_REPO_API: &str =
    "https://api.github.com/repos/GoldHEN/GoldHEN_Patch_Repository/git/trees/main?recursive=1";
pub const GOLDHEN_PATCH_RAW_BASE: &str =
    "https://raw.githubusercontent.com/GoldHEN/GoldHEN_Patch_Repository/main/";
pub const GOLDHEN_CHEAT_REPO_API: &str =
    "https://api.github.com/repos/GoldHEN/GoldHEN_Cheat_Repository/git/trees/main?recursive=1";
pub const GOLDHEN_CHEAT_RAW_BASE: &str =
    "https://raw.githubusercontent.com/GoldHEN/GoldHEN_Cheat_Repository/main/";
pub const GOLDHEN_CHEAT_JSON_TXT: &str =
    "https://raw.githubusercontent.com/GoldHEN/GoldHEN_Cheat_Repository/main/json.txt";
pub const GOLDHEN_CHEAT_SHN_TXT: &str =
    "https://raw.githubusercontent.com/GoldHEN/GoldHEN_Cheat_Repository/main/shn.txt";
pub const GOLDHEN_PLUGINS_API: &str =
    "https://api.github.com/repos/GoldHEN/GoldHEN_Plugins_Repository/releases/latest";

const OFFICIAL_PREFIXES: &[&str] = &[
    "https://api.github.com/repos/GoldHEN/",
    "https://raw.githubusercontent.com/GoldHEN/",
    "https://github.com/GoldHEN/",
    "https://objects.githubusercontent.com/",
    "https://release-assets.githubusercontent.com/",
];

pub fn is_official_goldhen_hub_url(url: &str) -> bool {
    let trimmed = url.trim();
    OFFICIAL_PREFIXES.iter().any(|p| trimmed.starts_with(p))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldHenRepoItem {
    pub kind: String,        // "patch" or "cheat"
    pub title_id: String,
    pub game_name: String,
    pub file_name: String,
    pub version_hint: String,
    pub download_url: String,
    pub remote_path: String,
    pub matched_installed: bool,
    pub matched_queue: bool,
    pub has_60fps_hint: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldHenPluginInfo {
    pub name: String,
    pub file_name: String,
    pub version: String,
    pub description: String,
    pub download_url: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldHenConfig {
    pub section_lines: Vec<String>,
    pub values: BTreeMap<String, String>,
    pub raw: String,
}

impl GoldHenConfig {
    pub fn parse(raw: &str) -> Self {
        let mut values = BTreeMap::new();
        let mut section_lines = Vec::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            section_lines.push(line.to_string());
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') || trimmed.starts_with('[') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                values.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
        Self {
            section_lines,
            values,
            raw: raw.to_string(),
        }
    }

    /// Update keys in-place preserving comments, section headers, and unknown entries.
    pub fn apply_and_serialize(&mut self, updates: &BTreeMap<String, String>) -> String {
        let mut remaining = updates.clone();
        let mut out_lines = Vec::with_capacity(self.section_lines.len() + updates.len());
        let mut has_section = false;

        for line in &self.section_lines {
            let trimmed = line.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                has_section = true;
                out_lines.push(line.clone());
                continue;
            }
            if !trimmed.is_empty() && !trimmed.starts_with('#') && !trimmed.starts_with(';') {
                if let Some((k, _)) = trimmed.split_once('=') {
                    let key = k.trim();
                    if let Some(new_val) = remaining.remove(key) {
                        out_lines.push(format!("{key} = {new_val}"));
                        self.values.insert(key.to_string(), new_val);
                        continue;
                    }
                }
            }
            out_lines.push(line.clone());
        }

        if !remaining.is_empty() {
            if !has_section && out_lines.iter().all(|l| !l.trim().starts_with('[')) {
                out_lines.push("[Settings]".to_string());
            }
            for (k, v) in remaining {
                out_lines.push(format!("{k} = {v}"));
                self.values.insert(k, v);
            }
        }

        let mut text = out_lines.join("\n");
        if !text.ends_with('\n') {
            text.push('\n');
        }
        self.raw = text.clone();
        self.section_lines = text.lines().map(|l| l.to_string()).collect();
        text
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginsIniDoc {
    pub sections: BTreeMap<String, Vec<String>>,
    pub raw: String,
}

impl PluginsIniDoc {
    pub fn parse(raw: &str) -> Self {
        let mut sections: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut cur = "default".to_string();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                cur = trimmed[1..trimmed.len() - 1].trim().to_string();
                sections.entry(cur.clone()).or_default();
                continue;
            }
            sections.entry(cur.clone()).or_default().push(trimmed.to_string());
        }
        Self { sections, raw: raw.to_string() }
    }

    pub fn serialize(&self) -> String {
        let mut out = String::new();
        for (sec, items) in &self.sections {
            out.push_str(&format!("[{sec}]\n"));
            for it in items {
                let t = it.trim();
                if !t.is_empty() {
                    out.push_str(t);
                    out.push('\n');
                }
            }
            out.push('\n');
        }
        out
    }
}

fn gh_client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent(format!("STORM-PS4-PKG-SENDER/{}", crate::models::APP_VERSION))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let u = attempt.url().as_str();
            if attempt.previous().len() > 5 {
                attempt.error("Too many redirects")
            } else if is_official_goldhen_hub_url(u) {
                attempt.follow()
            } else {
                attempt.error("Blocked redirect outside official GoldHEN hosts")
            }
        }))
        .build()?)
}

fn extract_cusa(s: &str) -> String {
    let up = s.to_ascii_uppercase();
    let bytes = up.as_bytes();
    for i in 0..bytes.len().saturating_sub(8) {
        if &bytes[i..i + 4] == b"CUSA" && bytes[i + 4..i + 9].iter().all(|b| b.is_ascii_digit()) {
            return up[i..i + 9].to_string();
        }
    }
    String::new()
}

fn extract_ver_hint(s: &str) -> String {
    let bytes = s.as_bytes();
    for i in 0..bytes.len().saturating_sub(3) {
        if bytes[i].is_ascii_digit() && bytes[i + 1] == b'.' && bytes[i + 2].is_ascii_digit() {
            let mut end = i + 3;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            return s[i..end].to_string();
        }
    }
    String::new()
}

fn decode_xml_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#124;", "|")
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PatchXmlMeta {
    pub title: String,
    pub title_ids: Vec<String>,
    pub app_ver: String,
    pub has_60fps: bool,
    pub sha: String,
}

/// Parse `json.txt` / `shn.txt` from `GoldHEN_Cheat_Repository`.
/// Lines are formatted as `CUSA08126_01.20.json=Oddworld Soulstorm Enhanced Edition`.
/// Returns `(by_filename_lower, by_cusa_upper)`.
pub fn parse_goldhen_index_lines(raw: &str) -> (HashMap<String, String>, HashMap<String, String>) {
    let mut by_file = HashMap::new();
    let mut by_tid = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (left, right) = if let Some((l, r)) = trimmed.split_once('=') {
            (l.trim(), r.trim())
        } else if let Some((l, r)) = trimmed.split_once('\t') {
            (l.trim(), r.trim())
        } else {
            continue;
        };
        let title = decode_xml_entities(right).trim().to_string();
        if title.is_empty() {
            continue;
        }
        let fname = left.rsplit('/').next().unwrap_or(left).trim();
        if !fname.is_empty() {
            by_file.insert(fname.to_ascii_lowercase(), title.clone());
        }
        let tid = extract_cusa(left);
        if !tid.is_empty() && !title.eq_ignore_ascii_case(&tid) {
            by_tid.entry(tid).or_insert(title);
        }
    }
    (by_file, by_tid)
}

/// Parse `<Metadata Title="..." AppVer="...">` and `<TitleID><ID>CUSAxxxxx</ID></TitleID>` from a GoldHEN patch XML.
pub fn parse_goldhen_patch_xml_meta(xml: &str, fallback_fname: &str) -> PatchXmlMeta {
    static RE_TITLE_ATTR: OnceLock<regex::Regex> = OnceLock::new();
    static RE_APPVER_ATTR: OnceLock<regex::Regex> = OnceLock::new();
    static RE_ID_TAG: OnceLock<regex::Regex> = OnceLock::new();

    let re_title = RE_TITLE_ATTR.get_or_init(|| {
        regex::Regex::new(r#"(?i)<Metadata\b[^>]*\bTitle\s*=\s*["']([^"']+)["']"#).unwrap()
    });
    let re_appver = RE_APPVER_ATTR.get_or_init(|| {
        regex::Regex::new(r#"(?i)<Metadata\b[^>]*\bAppVer\s*=\s*["']([^"']+)["']"#).unwrap()
    });
    let re_id = RE_ID_TAG.get_or_init(|| {
        regex::Regex::new(r#"(?i)<ID>\s*(CUSA\d{5})\s*</ID>"#).unwrap()
    });

    let mut title = re_title
        .captures(xml)
        .and_then(|c| c.get(1))
        .map(|m| decode_xml_entities(m.as_str()).trim().to_string())
        .unwrap_or_default();
    if title.is_empty() {
        title = fallback_fname
            .trim_end_matches(".xml")
            .replace("-Orbis", "")
            .replace("_Orbis", "")
            .replace('-', " ")
            .replace('_', " ")
            .trim()
            .to_string();
    }

    let app_ver = re_appver
        .captures(xml)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string())
        .unwrap_or_else(|| extract_ver_hint(fallback_fname));

    let mut title_ids = Vec::new();
    for cap in re_id.captures_iter(xml) {
        if let Some(m) = cap.get(1) {
            let tid = m.as_str().to_ascii_uppercase();
            if !title_ids.contains(&tid) {
                title_ids.push(tid);
            }
        }
    }
    if title_ids.is_empty() {
        let from_name = extract_cusa(fallback_fname);
        if !from_name.is_empty() {
            title_ids.push(from_name);
        }
    }
    let low = xml.to_ascii_lowercase();
    let has_60fps = low.contains("60 fps") || low.contains("60fps") || low.contains("unlock fps") || low.contains("framerate");
    PatchXmlMeta {
        title,
        title_ids,
        app_ver,
        has_60fps,
        sha: String::new(),
    }
}

struct CheatIndexCache {
    fetched_at: Instant,
    by_file: HashMap<String, String>,
    by_tid: HashMap<String, String>,
}

static CHEAT_INDEX_MEM: OnceLock<RwLock<Option<CheatIndexCache>>> = OnceLock::new();
static PATCH_XML_META_MEM: OnceLock<RwLock<HashMap<String, PatchXmlMeta>>> = OnceLock::new();

async fn load_cheat_title_maps(
    client: &reqwest::Client,
    cache_dir: Option<&Path>,
) -> (HashMap<String, String>, HashMap<String, String>) {
    let mem = CHEAT_INDEX_MEM.get_or_init(|| RwLock::new(None));
    if let Ok(g) = mem.read() {
        if let Some(ref c) = *g {
            if c.fetched_at.elapsed() < Duration::from_secs(1800) && !c.by_tid.is_empty() {
                return (c.by_file.clone(), c.by_tid.clone());
            }
        }
    }
    let disk_path = cache_dir.map(|d| d.join("goldhen_hub_cache").join("cheat_titles.json"));
    if let Some(ref dp) = disk_path {
        if let Ok(meta) = std::fs::metadata(dp) {
            let fresh = meta
                .modified()
                .ok()
                .and_then(|m| m.elapsed().ok())
                .map(|e| e < Duration::from_secs(86400))
                .unwrap_or(false);
            if fresh {
                if let Ok(raw) = std::fs::read_to_string(dp) {
                    if let Ok((bf, bt)) = serde_json::from_str::<(HashMap<String, String>, HashMap<String, String>)>(&raw) {
                        if !bt.is_empty() {
                            if let Ok(mut w) = mem.write() {
                                *w = Some(CheatIndexCache {
                                    fetched_at: Instant::now(),
                                    by_file: bf.clone(),
                                    by_tid: bt.clone(),
                                });
                            }
                            return (bf, bt);
                        }
                    }
                }
            }
        }
    }

    let (r_json, r_shn) = tokio::join!(
        client.get(GOLDHEN_CHEAT_JSON_TXT).send(),
        client.get(GOLDHEN_CHEAT_SHN_TXT).send(),
    );
    let mut by_file = HashMap::new();
    let mut by_tid = HashMap::new();
    for r in [r_json, r_shn] {
        if let Ok(resp) = r {
            if resp.status().is_success() {
                if let Ok(txt) = resp.text().await {
                    let (bf, bt) = parse_goldhen_index_lines(&txt);
                    for (k, v) in bf { by_file.entry(k).or_insert(v); }
                    for (k, v) in bt { by_tid.entry(k).or_insert(v); }
                }
            }
        }
    }
    if !by_tid.is_empty() {
        if let Some(ref dp) = disk_path {
            if let Some(par) = dp.parent() { let _ = std::fs::create_dir_all(par); }
            if let Ok(s) = serde_json::to_string(&(&by_file, &by_tid)) {
                let _ = std::fs::write(dp, s);
            }
        }
        if let Ok(mut w) = mem.write() {
            *w = Some(CheatIndexCache {
                fetched_at: Instant::now(),
                by_file: by_file.clone(),
                by_tid: by_tid.clone(),
            });
        }
    }
    (by_file, by_tid)
}

fn load_patch_meta_cache(cache_dir: Option<&Path>) -> HashMap<String, PatchXmlMeta> {
    let mem = PATCH_XML_META_MEM.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(g) = mem.read() {
        if !g.is_empty() {
            return g.clone();
        }
    }
    if let Some(d) = cache_dir {
        let p = d.join("goldhen_hub_cache").join("patch_xml_meta.json");
        if let Ok(raw) = std::fs::read_to_string(&p) {
            if let Ok(map) = serde_json::from_str::<HashMap<String, PatchXmlMeta>>(&raw) {
                if let Ok(mut w) = mem.write() {
                    *w = map.clone();
                }
                return map;
            }
        }
    }
    HashMap::new()
}

fn save_patch_meta_cache(cache_dir: Option<&Path>, map: &HashMap<String, PatchXmlMeta>) {
    let mem = PATCH_XML_META_MEM.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(mut w) = mem.write() {
        *w = map.clone();
    }
    if let Some(d) = cache_dir {
        let p = d.join("goldhen_hub_cache").join("patch_xml_meta.json");
        if let Some(par) = p.parent() { let _ = std::fs::create_dir_all(par); }
        if let Ok(s) = serde_json::to_string(map) {
            let _ = std::fs::write(p, s);
        }
    }
}

pub async fn fetch_patches_and_cheats(
    installed: &HashMap<String, InstalledAppInfo>,
    queue_titles: &HashMap<String, String>,
    cache_dir: Option<&Path>,
    filter_kind: &str, // "all", "patch", "cheat"
    query: &str,
) -> Result<Vec<GoldHenRepoItem>> {
    let client = gh_client()?;
    let q_low = query.trim().to_ascii_lowercase();
    let mut results = Vec::new();

    // Always load cheat title index (fast, 24h cached) - also acts as CUSA -> game name map for patches!
    let (cheat_by_file, cheat_by_tid) = load_cheat_title_maps(&client, cache_dir).await;

    if filter_kind == "all" || filter_kind == "patch" {
        if let Ok(resp) = client.get(GOLDHEN_PATCH_REPO_API).send().await {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<Value>().await {
                    if let Some(tree) = val.get("tree").and_then(|v| v.as_array()) {
                        let mut meta_cache = load_patch_meta_cache(cache_dir);
                        let mut xml_nodes: Vec<(String, String, String)> = Vec::new();
                        for node in tree {
                            let path = node.get("path").and_then(|v| v.as_str()).unwrap_or("");
                            if !path.ends_with(".xml") || !path.contains("patch") {
                                continue;
                            }
                            let fname = path.rsplit('/').next().unwrap_or(path);
                            if fname.eq_ignore_ascii_case("template.xml") {
                                continue;
                            }
                            let sha = node.get("sha").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            xml_nodes.push((path.to_string(), fname.to_string(), sha));
                        }

                        // Concurrently fetch metadata for XML patches not cached with matching git blob sha
                        let to_fetch: Vec<(String, String, String)> = xml_nodes
                            .iter()
                            .filter(|(path, _, sha)| {
                                meta_cache
                                    .get(path)
                                    .map(|m| !sha.is_empty() && m.sha != *sha)
                                    .unwrap_or(true)
                            })
                            .cloned()
                            .collect();

                        if !to_fetch.is_empty() {
                            let sem = Arc::new(Semaphore::new(16));
                            let mut handles = Vec::with_capacity(to_fetch.len());
                            for (path, fname, sha) in to_fetch {
                                let cl = client.clone();
                                let sem_c = Arc::clone(&sem);
                                let url = format!("{GOLDHEN_PATCH_RAW_BASE}{}", path.replace(' ', "%20"));
                                handles.push(tokio::spawn(async move {
                                    let _permit = sem_c.acquire().await.ok()?;
                                    let resp = cl.get(&url).send().await.ok()?;
                                    if !resp.status().is_success() { return None; }
                                    let txt = resp.text().await.ok()?;
                                    let mut meta = parse_goldhen_patch_xml_meta(&txt, &fname);
                                    meta.sha = sha;
                                    Some((path, meta))
                                }));
                            }
                            let mut dirty = false;
                            for h in handles {
                                if let Ok(Some((path, meta))) = h.await {
                                    meta_cache.insert(path, meta);
                                    dirty = true;
                                }
                            }
                            if dirty {
                                save_patch_meta_cache(cache_dir, &meta_cache);
                            }
                        }

                        for (path, fname, _) in xml_nodes {
                            let cached = meta_cache.get(&path);
                            let mut tids: Vec<String> = cached
                                .map(|m| m.title_ids.clone())
                                .unwrap_or_default();
                            if tids.is_empty() {
                                let from_path = extract_cusa(&path);
                                if !from_path.is_empty() {
                                    tids.push(from_path);
                                }
                            }
                            // Pick the Title ID matching an installed or queued game first; otherwise first listed ID
                            let primary_tid = tids
                                .iter()
                                .find(|t| installed.contains_key(*t))
                                .or_else(|| tids.iter().find(|t| queue_titles.contains_key(*t)))
                                .or_else(|| tids.first())
                                .cloned()
                                .unwrap_or_default();

                            let xml_title = cached.map(|m| m.title.clone()).unwrap_or_default();
                            let fallback_slug = fname
                                .trim_end_matches(".xml")
                                .replace("-Orbis", "")
                                .replace("_Orbis", "")
                                .replace(&primary_tid, "")
                                .replace('-', " ")
                                .replace('_', " ")
                                .trim()
                                .to_string();

                            let mut disp = installed
                                .get(&primary_tid)
                                .map(|a| a.title.clone())
                                .filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case(&primary_tid))
                                .or_else(|| {
                                    queue_titles
                                        .get(&primary_tid)
                                        .cloned()
                                        .filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case(&primary_tid))
                                })
                                .or_else(|| {
                                    if !xml_title.is_empty() && !xml_title.eq_ignore_ascii_case(&primary_tid) {
                                        Some(xml_title)
                                    } else {
                                        None
                                    }
                                })
                                .or_else(|| cheat_by_tid.get(&primary_tid).cloned())
                                .unwrap_or(fallback_slug);
                            if disp.is_empty() {
                                disp = primary_tid.clone();
                            }

                            let matched_installed = tids.iter().any(|t| installed.contains_key(t));
                            let matched_queue = tids.iter().any(|t| queue_titles.contains_key(t));
                            let ver_hint = cached
                                .map(|m| m.app_ver.clone())
                                .filter(|v| !v.is_empty())
                                .unwrap_or_else(|| extract_ver_hint(&fname));
                            let has_60fps = cached.map(|m| m.has_60fps).unwrap_or(true);
                            results.push(GoldHenRepoItem {
                                kind: "patch".into(),
                                title_id: primary_tid,
                                game_name: disp,
                                file_name: fname.clone(),
                                version_hint: ver_hint,
                                download_url: format!("{GOLDHEN_PATCH_RAW_BASE}{}", path.replace(' ', "%20")),
                                remote_path: format!("/data/GoldHEN/patches/xml/{fname}"),
                                matched_installed,
                                matched_queue,
                                has_60fps_hint: has_60fps,
                            });
                        }
                    }
                }
            }
        }
    }

    if filter_kind == "all" || filter_kind == "cheat" {
        if let Ok(resp) = client.get(GOLDHEN_CHEAT_REPO_API).send().await {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<Value>().await {
                    if let Some(tree) = val.get("tree").and_then(|v| v.as_array()) {
                        for node in tree {
                            let path = node.get("path").and_then(|v| v.as_str()).unwrap_or("");
                            if !path.ends_with(".json") && !path.ends_with(".shn") {
                                continue;
                            }
                            let fname = path.rsplit('/').next().unwrap_or(path);
                            let tid = extract_cusa(fname);
                            if tid.is_empty() { continue; }
                            let gname = installed
                                .get(&tid)
                                .map(|a| a.title.clone())
                                .filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case(&tid))
                                .or_else(|| {
                                    queue_titles
                                        .get(&tid)
                                        .cloned()
                                        .filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case(&tid))
                                })
                                .or_else(|| cheat_by_file.get(&fname.to_ascii_lowercase()).cloned())
                                .or_else(|| cheat_by_tid.get(&tid).cloned())
                                .unwrap_or_else(|| tid.clone());
                            let sub = if path.ends_with(".shn") { "shn" } else { "json" };
                            let matched_installed = installed.contains_key(&tid);
                            let matched_queue = queue_titles.contains_key(&tid);
                            results.push(GoldHenRepoItem {
                                kind: "cheat".into(),
                                title_id: tid,
                                game_name: gname,
                                file_name: fname.to_string(),
                                version_hint: extract_ver_hint(fname),
                                download_url: format!("{GOLDHEN_CHEAT_RAW_BASE}{}", path.replace(' ', "%20")),
                                remote_path: format!("/data/GoldHEN/cheats/{sub}/{fname}"),
                                matched_installed,
                                matched_queue,
                                has_60fps_hint: false,
                            });
                        }
                    }
                }
            }
        }
    }

    // Filter AFTER title resolution so searching by game title matches cheats & XML patches
    if !q_low.is_empty() {
        results.retain(|it| {
            it.game_name.to_ascii_lowercase().contains(&q_low)
                || it.title_id.to_ascii_lowercase().contains(&q_low)
                || it.file_name.to_ascii_lowercase().contains(&q_low)
        });
    }

    // Prioritize items matching installed games or queued items, then patches before cheats, then alphabetical game title
    results.sort_by(|a, b| {
        let ma = (a.matched_installed as u8) * 2 + (a.matched_queue as u8);
        let mb = (b.matched_installed as u8) * 2 + (b.matched_queue as u8);
        let pa = if a.kind == "patch" { 0u8 } else { 1u8 };
        let pb = if b.kind == "patch" { 0u8 } else { 1u8 };
        mb.cmp(&ma)
            .then_with(|| pa.cmp(&pb))
            .then_with(|| a.game_name.to_ascii_lowercase().cmp(&b.game_name.to_ascii_lowercase()))
            .then_with(|| a.title_id.cmp(&b.title_id))
    });
    if results.len() > 250 && q_low.is_empty() {
        results.truncate(250);
    }

    // Resolve any remaining unresolved CUSA-only rows in the visible slice via public Sony TMDB2 (bounded concurrency)
    let unresolved_tids: Vec<String> = results
        .iter()
        .filter(|it| {
            !it.title_id.is_empty()
                && (it.game_name.is_empty() || it.game_name.eq_ignore_ascii_case(&it.title_id))
        })
        .map(|it| it.title_id.clone())
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .take(64)
        .collect();

    if !unresolved_tids.is_empty() {
        let sem = Arc::new(Semaphore::new(16));
        let cdir_owned = cache_dir.map(|p| p.to_path_buf());
        let mut handles = Vec::with_capacity(unresolved_tids.len());
        for tid in unresolved_tids {
            let sem_c = Arc::clone(&sem);
            let cd = cdir_owned.clone();
            handles.push(tokio::spawn(async move {
                let _permit = sem_c.acquire().await.ok()?;
                let info = pkg::fetch_sony_tmdb_info(&tid, cd.as_deref()).await?;
                if info.name.is_empty() { None } else { Some((tid, info.name)) }
            }));
        }
        let mut tmdb_names = HashMap::new();
        for h in handles {
            if let Ok(Some((tid, name))) = h.await {
                tmdb_names.insert(tid, name);
            }
        }
        if !tmdb_names.is_empty() {
            for it in &mut results {
                if it.game_name.is_empty() || it.game_name.eq_ignore_ascii_case(&it.title_id) {
                    if let Some(real_name) = tmdb_names.get(&it.title_id) {
                        it.game_name = real_name.clone();
                    }
                }
            }
        }
    }

    Ok(results)
}

pub fn validate_goldhen_remote_path(remote_path: &str) -> Result<String> {
    let trimmed = remote_path.trim();
    if !trimmed.starts_with("/data/GoldHEN/")
        || trimmed.contains('\\')
        || trimmed.contains('\0')
        || trimmed.chars().any(|c| c.is_control())
        || trimmed.split('/').any(|seg| seg == "..")
        || trimmed.ends_with('/')
    {
        return Err(anyhow!("Blocked invalid GoldHEN remote path: {trimmed}"));
    }
    Ok(trimmed.to_string())
}

pub async fn install_repo_item_ftp(
    ip: &str,
    ftp_port: u16,
    download_url: &str,
    remote_path: &str,
) -> Result<usize> {
    if !is_official_goldhen_hub_url(download_url) {
        return Err(anyhow!("Blocked unofficial GoldHEN URL"));
    }
    let safe_remote = validate_goldhen_remote_path(remote_path)?;
    let client = gh_client()?;
    let resp = client.get(download_url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Download HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().await?.to_vec();
    let len = bytes.len();
    let ip_s = ip.to_string();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let mut ftp = FtpClient::connect(&ip_s, ftp_port, 8)?;
        if let Some(parent) = safe_remote.rsplit_once('/').map(|(p, _)| p) {
            ftp.ensure_dir(parent);
        }
        ftp.upload_bytes(&safe_remote, &bytes)?;
        ftp.quit();
        Ok(())
    })
    .await??;
    Ok(len)
}

pub async fn read_config_ini(ip: &str, ftp_port: u16) -> Result<GoldHenConfig> {
    let ip_s = ip.to_string();
    let raw = tokio::task::spawn_blocking(move || -> Result<String> {
        let mut ftp = FtpClient::connect(&ip_s, ftp_port, 6)?;
        let res = ftp.read_bytes("/data/GoldHEN/config.ini", 256 * 1024);
        ftp.quit();
        match res {
            Ok(data) => Ok(String::from_utf8_lossy(&data).into_owned()),
            Err(e) if e.to_string().contains("(550)") => Ok(String::new()),
            Err(e) => Err(anyhow!("Failed to read /data/GoldHEN/config.ini: {e}")),
        }
    })
    .await??;
    Ok(GoldHenConfig::parse(&raw))
}

pub async fn save_config_ini(
    ip: &str,
    ftp_port: u16,
    mut updates: BTreeMap<String, String>,
) -> Result<GoldHenConfig> {
    if let Some(ft_raw) = updates.get("fan_threshold").cloned() {
        if let Ok(ft) = ft_raw.trim().parse::<u8>() {
            updates.insert("fan_threshold".to_string(), ft.clamp(60, 79).to_string());
        }
    }
    let mut cfg = read_config_ini(ip, ftp_port).await?;
    let serialized = cfg.apply_and_serialize(&updates);
    let ip_s = ip.to_string();
    let data = serialized.into_bytes();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let mut ftp = FtpClient::connect(&ip_s, ftp_port, 6)?;
        ftp.ensure_dir("/data/GoldHEN");
        ftp.upload_bytes("/data/GoldHEN/config.ini", &data)?;
        ftp.quit();
        Ok(())
    })
    .await??;
    Ok(cfg)
}

pub async fn list_official_plugins() -> Result<Vec<GoldHenPluginInfo>> {
    let client = gh_client()?;
    let mut plugins = Vec::new();
    let defaults = [
        ("game_patch", "game_patch.prx", "60 FPS, resolution, and aspect ratio patches"),
        ("afr", "afr.prx", "Application File Redirector for mods"),
        ("fliprate_remover", "fliprate_remover.prx", "Uncap 30/60 FPS fliprate lock"),
        ("no_share_watermark", "no_share_watermark.prx", "Remove Share capture watermarks"),
        ("button_swap", "button_swap.prx", "Swap Cross and Circle system buttons"),
        ("frame_limit", "frame_limit.prx", "Per-game frame limiter"),
    ];

    let mut version = String::new();
    let mut asset_map: HashMap<String, (String, u64)> = HashMap::new();
    if let Ok(resp) = client.get(GOLDHEN_PLUGINS_API).send().await {
        if resp.status().is_success() {
            if let Ok(val) = resp.json::<Value>().await {
                version = val.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").trim_start_matches(['v', 'V']).to_string();
                if let Some(assets) = val.get("assets").and_then(|v| v.as_array()) {
                    for a in assets {
                        let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
                        let dl = a.get("browser_download_url").and_then(|v| v.as_str()).unwrap_or("");
                        let sz = a.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                        if is_official_goldhen_hub_url(dl) && (name.ends_with(".prx") || name.ends_with(".zip") || name.ends_with(".7z")) {
                            asset_map.insert(name.to_ascii_lowercase(), (dl.to_string(), sz));
                        }
                    }
                }
            }
        }
    }

    for (name, fname, desc) in defaults {
        let low = fname.to_ascii_lowercase();
        let (dl, sz) = asset_map.get(&low).cloned().unwrap_or_else(|| {
            let fallback_zip = asset_map.iter()
                .find(|(k, _)| k.ends_with(".zip") || k.ends_with(".7z"))
                .map(|(_, v)| v.clone())
                .unwrap_or_default();
            fallback_zip
        });
        plugins.push(GoldHenPluginInfo {
            name: name.to_string(),
            file_name: fname.to_string(),
            version: version.clone(),
            description: desc.to_string(),
            download_url: dl,
            size_bytes: sz,
        });
    }

    // Include any extra .prx assets discovered dynamically
    for (k, (dl, sz)) in asset_map {
        if k.ends_with(".prx") && !plugins.iter().any(|p| p.file_name.eq_ignore_ascii_case(&k)) {
            plugins.push(GoldHenPluginInfo {
                name: k.trim_end_matches(".prx").to_string(),
                file_name: k,
                version: version.clone(),
                description: "Official GoldHEN plugin".to_string(),
                download_url: dl,
                size_bytes: sz,
            });
        }
    }
    Ok(plugins)
}

pub async fn install_plugin_ftp(ip: &str, ftp_port: u16, file_name: &str, download_url: &str) -> Result<usize> {
    if !is_official_goldhen_hub_url(download_url) {
        return Err(anyhow!("Blocked unofficial GoldHEN plugin URL"));
    }
    let client = gh_client()?;
    let resp = client.get(download_url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Plugin download HTTP {}", resp.status()));
    }
    let raw = resp.bytes().await?.to_vec();
    let prx_bytes = if download_url.to_ascii_lowercase().ends_with(".prx") {
        raw
    } else {
        // Extract matching .prx from downloaded official zip/7z bundle
        let tmp = std::env::temp_dir().join(format!("storm_gh_plg_{}", rand::random::<u32>()));
        std::fs::create_dir_all(&tmp)?;
        let arch = tmp.join("bundle.archive");
        std::fs::write(&arch, &raw)?;
        let out_dir = tmp.join("out");
        let extracted = crate::archive::fast_extract::extract_archive_fast(
            &arch,
            &out_dir,
            "",
            crate::archive::scheduler::ResourceProfile::Balanced,
            false,
            std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            None,
        )?;
        let target = extracted
            .into_iter()
            .find(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.eq_ignore_ascii_case(file_name)).unwrap_or(false))
            .ok_or_else(|| anyhow!("{file_name} not found inside official plugins bundle"))?;
        let b = std::fs::read(&target)?;
        let _ = std::fs::remove_dir_all(&tmp);
        b
    };
    let len = prx_bytes.len();
    let safe_name: String = file_name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-' || *c == '.').collect();
    if safe_name.is_empty() || safe_name == "." || safe_name == ".." {
        return Err(anyhow!("Invalid GoldHEN plugin file name"));
    }
    let ip_s = ip.to_string();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let mut ftp = FtpClient::connect(&ip_s, ftp_port, 8)?;
        ftp.ensure_dir("/data/GoldHEN/plugins");
        ftp.upload_bytes(&format!("/data/GoldHEN/plugins/{safe_name}"), &prx_bytes)?;
        ftp.quit();
        Ok(())
    })
    .await??;
    Ok(len)
}

pub async fn read_plugins_ini(ip: &str, ftp_port: u16) -> Result<PluginsIniDoc> {
    let ip_s = ip.to_string();
    let raw = tokio::task::spawn_blocking(move || -> Result<String> {
        let mut ftp = FtpClient::connect(&ip_s, ftp_port, 6)?;
        let data = ftp.read_bytes("/data/GoldHEN/plugins.ini", 256 * 1024).unwrap_or_default();
        ftp.quit();
        Ok(String::from_utf8_lossy(&data).into_owned())
    })
    .await??;
    Ok(PluginsIniDoc::parse(&raw))
}

pub async fn save_plugins_ini(ip: &str, ftp_port: u16, doc: &PluginsIniDoc) -> Result<()> {
    let bytes = doc.serialize().into_bytes();
    let ip_s = ip.to_string();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let mut ftp = FtpClient::connect(&ip_s, ftp_port, 6)?;
        ftp.ensure_dir("/data/GoldHEN");
        ftp.upload_bytes("/data/GoldHEN/plugins.ini", &bytes)?;
        ftp.quit();
        Ok(())
    })
    .await??;
    Ok(())
}
