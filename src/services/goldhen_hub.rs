//! Official GoldHEN Ecosystem Hub:
//! - 60 FPS / Resolution Patches (`GoldHEN/GoldHEN_Patch_Repository`)
//! - Game Cheats (`GoldHEN/GoldHEN_Cheat_Repository`)
//! - Remote `/data/GoldHEN/config.ini` editor (including PS4 Pro fan threshold 60-79 C)
//! - Official GoldHEN Plugins (`GoldHEN/GoldHEN_Plugins_Repository`) & `/data/GoldHEN/plugins.ini`
//!
//! Strictly enforces the official GitHub GoldHEN organization URL allowlist.
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::InstalledAppInfo;
use crate::services::ftp_client::FtpClient;

pub const GOLDHEN_PATCH_REPO_API: &str =
    "https://api.github.com/repos/GoldHEN/GoldHEN_Patch_Repository/git/trees/main?recursive=1";
pub const GOLDHEN_PATCH_RAW_BASE: &str =
    "https://raw.githubusercontent.com/GoldHEN/GoldHEN_Patch_Repository/main/";
pub const GOLDHEN_CHEAT_REPO_API: &str =
    "https://api.github.com/repos/GoldHEN/GoldHEN_Cheat_Repository/git/trees/main?recursive=1";
pub const GOLDHEN_CHEAT_RAW_BASE: &str =
    "https://raw.githubusercontent.com/GoldHEN/GoldHEN_Cheat_Repository/main/";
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

pub async fn fetch_patches_and_cheats(
    installed: &HashMap<String, InstalledAppInfo>,
    queue_tids: &[String],
    filter_kind: &str, // "all", "patch", "cheat"
    query: &str,
) -> Result<Vec<GoldHenRepoItem>> {
    let client = gh_client()?;
    let q_low = query.trim().to_ascii_lowercase();
    let q_set: std::collections::HashSet<String> = queue_tids.iter().map(|t| t.to_ascii_uppercase()).collect();
    let mut results = Vec::new();

    if filter_kind == "all" || filter_kind == "patch" {
        if let Ok(resp) = client.get(GOLDHEN_PATCH_REPO_API).send().await {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<Value>().await {
                    if let Some(tree) = val.get("tree").and_then(|v| v.as_array()) {
                        for node in tree {
                            let path = node.get("path").and_then(|v| v.as_str()).unwrap_or("");
                            if !path.ends_with(".xml") || !path.contains("patch") {
                                continue;
                            }
                            let fname = path.rsplit('/').next().unwrap_or(path);
                            let tid = extract_cusa(fname);
                            if tid.is_empty() { continue; }
                            let gname = fname
                                .trim_end_matches(".xml")
                                .replace(&tid, "")
                                .trim_matches(|c: char| c == '_' || c == '-' || c == ' ')
                                .to_string();
                            let disp = if gname.is_empty() {
                                installed.get(&tid).map(|a| a.title.clone()).unwrap_or_else(|| tid.clone())
                            } else { gname };
                            if !q_low.is_empty() && !disp.to_ascii_lowercase().contains(&q_low) && !tid.to_ascii_lowercase().contains(&q_low) && !fname.to_ascii_lowercase().contains(&q_low) {
                                continue;
                            }
                            let matched_installed = installed.contains_key(&tid);
                            let matched_queue = q_set.contains(&tid);
                            results.push(GoldHenRepoItem {
                                kind: "patch".into(),
                                title_id: tid,
                                game_name: disp,
                                file_name: fname.to_string(),
                                version_hint: extract_ver_hint(fname),
                                download_url: format!("{GOLDHEN_PATCH_RAW_BASE}{}", path.replace(' ', "%20")),
                                remote_path: format!("/data/GoldHEN/patches/xml/{fname}"),
                                matched_installed,
                                matched_queue,
                                has_60fps_hint: true,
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
                            let gname = installed.get(&tid).map(|a| a.title.clone()).unwrap_or_else(|| tid.clone());
                            if !q_low.is_empty() && !gname.to_ascii_lowercase().contains(&q_low) && !tid.to_ascii_lowercase().contains(&q_low) && !fname.to_ascii_lowercase().contains(&q_low) {
                                continue;
                            }
                            let sub = if path.ends_with(".shn") { "shn" } else { "json" };
                            let matched_installed = installed.contains_key(&tid);
                            let matched_queue = q_set.contains(&tid);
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

    // Prioritize items matching installed games or queued items first
    results.sort_by(|a, b| {
        let ma = (a.matched_installed as u8) * 2 + (a.matched_queue as u8);
        let mb = (b.matched_installed as u8) * 2 + (b.matched_queue as u8);
        mb.cmp(&ma).then_with(|| a.title_id.cmp(&b.title_id)).then_with(|| a.kind.cmp(&b.kind))
    });
    if results.len() > 250 && q_low.is_empty() {
        results.truncate(250);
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
