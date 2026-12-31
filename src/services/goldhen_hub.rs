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
use sha2::{Digest, Sha256};
use tokio::io::AsyncReadExt;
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
pub const STORM_INSTALLER_RELEASES_API: &str =
    "https://api.github.com/repos/ReiKatari/STORM_PS4_PKG_INSTALLER/releases/latest";
pub const STORM_INSTALLER_RELEASES_URL: &str =
    "https://github.com/ReiKatari/STORM_PS4_PKG_INSTALLER/releases/latest";
pub const STORM_BG_DAEMON_REMOTE_PATH: &str = "/data/GoldHEN/plugins/storm_bg_daemon.prx";

const MEM_CACHE_TTL: Duration = Duration::from_secs(15 * 60);
const DISK_TREE_CACHE_TTL: Duration = Duration::from_secs(6 * 3600);
const MAX_DAEMON_PRX_BYTES: usize = 16 * 1024 * 1024;
const MAX_PLUGIN_PRX_BYTES: usize = 16 * 1024 * 1024;
const MAX_PLUGIN_BUNDLE_BYTES: usize = 64 * 1024 * 1024;
const MAX_REPO_ITEM_BYTES: usize = 8 * 1024 * 1024;
const MAX_PROBE_BODY_BYTES: usize = 64 * 1024;

fn parse_safe_https_url(url: &str) -> Option<url::Url> {
    let raw = url.trim();
    if raw.contains("..")
        || raw.contains('\\')
        || raw.contains('@')
        || raw.chars().any(|c| c.is_control())
    {
        return None;
    }
    let u = url::Url::parse(raw).ok()?;
    if u.scheme() != "https" || !u.username().is_empty() || u.password().is_some() || u.port().is_some() {
        return None;
    }
    let path_low = u.path().to_ascii_lowercase();
    if path_low.contains("%2f") || path_low.contains("%5c") || path_low.contains("%252e") {
        return None;
    }
    Some(u)
}

pub fn is_official_goldhen_hub_url(url: &str) -> bool {
    let Some(u) = parse_safe_https_url(url) else { return false; };
    let Some(host) = u.host_str() else { return false; };
    let h = host.to_ascii_lowercase();
    let path = u.path();
    match h.as_str() {
        "api.github.com" => path.starts_with("/repos/GoldHEN/"),
        "raw.githubusercontent.com" | "github.com" => path.starts_with("/GoldHEN/"),
        _ => false,
    }
}

fn is_official_goldhen_hub_redirect_url(url: &str) -> bool {
    if is_official_goldhen_hub_url(url) {
        return true;
    }
    let Some(u) = parse_safe_https_url(url) else { return false; };
    let Some(host) = u.host_str() else { return false; };
    matches!(
        host.to_ascii_lowercase().as_str(),
        "objects.githubusercontent.com" | "release-assets.githubusercontent.com"
    )
}

pub fn is_official_storm_daemon_url(url: &str) -> bool {
    let Some(u) = parse_safe_https_url(url) else { return false; };
    let Some(host) = u.host_str() else { return false; };
    let h = host.to_ascii_lowercase();
    let path = u.path();
    match h.as_str() {
        "api.github.com" => path.starts_with("/repos/ReiKatari/STORM_PS4_PKG_INSTALLER/"),
        "github.com" => path.starts_with("/ReiKatari/STORM_PS4_PKG_INSTALLER/releases/download/"),
        _ => false,
    }
}

fn is_official_storm_daemon_redirect_url(url: &str) -> bool {
    if is_official_storm_daemon_url(url) {
        return true;
    }
    let Some(u) = parse_safe_https_url(url) else { return false; };
    let Some(host) = u.host_str() else { return false; };
    matches!(
        host.to_ascii_lowercase().as_str(),
        "objects.githubusercontent.com" | "release-assets.githubusercontent.com"
    )
}

fn is_ini_control_char(c: char) -> bool {
    (c as u32) < 0x20 || c as u32 == 0x7f || c.is_control()
}

pub fn validate_ini_section_name(sec: &str) -> Result<String> {
    let trimmed = sec.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("INI section name cannot be empty"));
    }
    if trimmed.len() > 64 {
        return Err(anyhow!("INI section name exceeds 64 characters"));
    }
    if trimmed.chars().any(is_ini_control_char)
        || trimmed.contains('[')
        || trimmed.contains(']')
        || trimmed.starts_with('#')
        || trimmed.starts_with(';')
    {
        return Err(anyhow!("Invalid INI section name: {trimmed}"));
    }
    Ok(trimmed.to_string())
}

pub fn validate_ini_entry_path(p: &str) -> Result<String> {
    let trimmed = p.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("INI entry path cannot be empty"));
    }
    if trimmed.len() > 256 {
        return Err(anyhow!("INI entry path exceeds 256 characters"));
    }
    if trimmed.chars().any(is_ini_control_char)
        || trimmed.contains("..")
        || trimmed.contains('\\')
        || trimmed.contains('=')
        || trimmed.starts_with('#')
        || trimmed.starts_with(';')
    {
        return Err(anyhow!("Invalid INI entry path: {trimmed}"));
    }
    Ok(trimmed.to_string())
}

pub fn validate_ini_line(line: &str) -> Result<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("INI entry line cannot be empty"));
    }
    if trimmed.chars().any(is_ini_control_char) {
        return Err(anyhow!("INI entry line contains control characters"));
    }
    if trimmed.starts_with('[') {
        return Err(anyhow!("INI entry line cannot start with '['"));
    }
    Ok(trimmed.to_string())
}

pub fn validate_config_ini_key(key: &str) -> Result<String> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("config.ini key cannot be empty"));
    }
    if trimmed.chars().any(is_ini_control_char)
        || trimmed.contains('=')
        || trimmed.contains('[')
        || trimmed.contains(']')
        || trimmed.starts_with('#')
        || trimmed.starts_with(';')
    {
        return Err(anyhow!("Invalid config.ini key: {trimmed}"));
    }
    Ok(trimmed.to_string())
}

pub fn validate_config_ini_value(val: &str) -> Result<String> {
    if val.chars().any(is_ini_control_char) {
        return Err(anyhow!("config.ini value contains control characters"));
    }
    Ok(val.trim().to_string())
}

pub fn validate_prx_magic(bytes: &[u8]) -> Result<()> {
    if bytes.len() < 16 {
        return Err(anyhow!(
            "Invalid PS4 PRX binary: too short ({} bytes, expected >= 16)",
            bytes.len()
        ));
    }
    let magic = &bytes[..4];
    let is_elf = magic == [0x7F, b'E', b'L', b'F'];
    let is_orbis_self = magic == [0x4F, 0x15, 0x3D, 0x1D];
    let is_ps4_fs_prx = magic == [0x54, 0x14, 0xF5, 0xEE];
    if !is_elf && !is_orbis_self && !is_ps4_fs_prx {
        return Err(anyhow!(
            "Invalid PS4 PRX magic {:02X} {:02X} {:02X} {:02X} (expected ELF or Orbis SELF)",
            magic[0], magic[1], magic[2], magic[3]
        ));
    }
    Ok(())
}

pub fn validate_plugin_file_name(file_name: &str) -> Result<String> {
    let trimmed = file_name.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(anyhow!("Invalid GoldHEN plugin file name: {trimmed}"));
    }
    if trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.starts_with('.')
    {
        return Err(anyhow!("Invalid GoldHEN plugin file name: {trimmed}"));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return Err(anyhow!("Invalid characters in GoldHEN plugin file name: {trimmed}"));
    }
    if !trimmed.to_ascii_lowercase().ends_with(".prx") {
        return Err(anyhow!("GoldHEN plugin file name must end with .prx: {trimmed}"));
    }
    if trimmed.eq_ignore_ascii_case("storm_bg_daemon.prx") {
        return Err(anyhow!(
            "storm_bg_daemon.prx must be managed through the dedicated daemon installer"
        ));
    }
    Ok(trimmed.to_string())
}

async fn read_body_capped(mut resp: reqwest::Response, max_bytes: usize) -> Result<Vec<u8>> {
    if let Some(cl) = resp.content_length() {
        if cl > max_bytes as u64 {
            return Err(anyhow!(
                "Response Content-Length ({cl} bytes) exceeds limit ({max_bytes} bytes)"
            ));
        }
    }
    let cap_hint = resp
        .content_length()
        .map(|cl| (cl as usize).min(max_bytes))
        .unwrap_or(0);
    let mut out = Vec::with_capacity(cap_hint);
    while let Some(chunk) = resp.chunk().await? {
        if out.len().saturating_add(chunk.len()) > max_bytes {
            return Err(anyhow!("Response body exceeded limit ({max_bytes} bytes)"));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

async fn read_local_prx_bounded(path: &Path, max_bytes: usize) -> Result<Vec<u8>> {
    let meta = tokio::fs::metadata(path)
        .await
        .map_err(|e| anyhow!("Cannot read {}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(anyhow!("{} is not a regular file", path.display()));
    }
    if meta.len() == 0 || meta.len() > max_bytes as u64 {
        return Err(anyhow!(
            "Invalid PRX size ({} bytes; expected 1..={max_bytes})",
            meta.len()
        ));
    }
    let file = tokio::fs::File::open(path)
        .await
        .map_err(|e| anyhow!("Cannot open {}: {e}", path.display()))?;
    let mut buf = Vec::with_capacity((meta.len() as usize).min(max_bytes));
    let mut limited = file.take(max_bytes as u64 + 1);
    limited.read_to_end(&mut buf).await?;
    if buf.is_empty() || buf.len() > max_bytes {
        return Err(anyhow!(
            "Invalid PRX byte length ({} bytes; expected 1..={max_bytes})",
            buf.len()
        ));
    }
    validate_prx_magic(&buf)?;
    Ok(buf)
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
    pub fn apply_and_serialize_checked(&mut self, updates: &BTreeMap<String, String>) -> Result<String> {
        let mut validated = BTreeMap::new();
        for (k, v) in updates {
            let vk = validate_config_ini_key(k)?;
            let vv = validate_config_ini_value(v)?;
            validated.insert(vk, vv);
        }
        Ok(self.apply_and_serialize_inner(validated))
    }

    /// Update keys in-place, stripping any invalid keys/values safely.
    pub fn apply_and_serialize(&mut self, updates: &BTreeMap<String, String>) -> String {
        let mut sanitized = BTreeMap::new();
        for (k, v) in updates {
            if let (Ok(vk), Ok(vv)) = (validate_config_ini_key(k), validate_config_ini_value(v)) {
                sanitized.insert(vk, vv);
            }
        }
        self.apply_and_serialize_inner(sanitized)
    }

    fn apply_and_serialize_inner(&mut self, mut remaining: BTreeMap<String, String>) -> String {
        let mut out_lines = Vec::with_capacity(self.section_lines.len() + remaining.len());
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
pub struct StormBgDaemonStatus {
    pub installed: bool,
    pub enabled_in_ini: bool,
    pub running: bool,
    pub section: String,
    pub version: String,
    pub remote_path: String,
    pub release_url: String,
    pub size_bytes: u64,
    pub plugin_loader_enabled: bool,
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
        let mut lower_to_key: HashMap<String, String> = HashMap::new();
        let mut cur = "default".to_string();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() >= 2 {
                let name = trimmed[1..trimmed.len() - 1].trim();
                let candidate = if name.is_empty() { "default" } else { name };
                let low = candidate.to_ascii_lowercase();
                cur = if let Some(existing) = lower_to_key.get(&low) {
                    existing.clone()
                } else {
                    lower_to_key.insert(low, candidate.to_string());
                    sections.entry(candidate.to_string()).or_default();
                    candidate.to_string()
                };
                continue;
            }
            let cur_low = cur.to_ascii_lowercase();
            let key = if let Some(existing) = lower_to_key.get(&cur_low) {
                existing.clone()
            } else {
                lower_to_key.insert(cur_low, cur.clone());
                cur.clone()
            };
            sections.entry(key).or_default().push(trimmed.to_string());
        }
        Self { sections, raw: raw.to_string() }
    }

    pub fn serialize_checked(&self) -> Result<String> {
        let mut out = String::new();
        for (sec, items) in &self.sections {
            let sec_name = validate_ini_section_name(sec)?;
            out.push_str(&format!("[{sec_name}]\n"));
            for it in items {
                let t = it.trim();
                if t.is_empty() {
                    continue;
                }
                let valid_line = validate_ini_line(t)?;
                let _ = validate_ini_entry_path(Self::entry_path(&valid_line))?;
                out.push_str(&valid_line);
                out.push('\n');
            }
            out.push('\n');
        }
        Ok(out)
    }

    pub fn serialize(&self) -> String {
        let mut out = String::new();
        for (sec, items) in &self.sections {
            let Ok(sec_name) = validate_ini_section_name(sec) else {
                continue;
            };
            out.push_str(&format!("[{sec_name}]\n"));
            for it in items {
                let t = it.trim();
                if t.is_empty() {
                    continue;
                }
                let Ok(valid_line) = validate_ini_line(t) else {
                    continue;
                };
                if validate_ini_entry_path(Self::entry_path(&valid_line)).is_err() {
                    continue;
                }
                out.push_str(&valid_line);
                out.push('\n');
            }
            out.push('\n');
        }
        out
    }

    fn find_section_key(&self, section: &str) -> Option<String> {
        let target = section.trim();
        if self.sections.contains_key(target) {
            return Some(target.to_string());
        }
        self.sections
            .keys()
            .find(|k| k.eq_ignore_ascii_case(target))
            .cloned()
    }

    fn entry_path(line: &str) -> &str {
        let before_eq = line.split_once('=').map(|(p, _)| p).unwrap_or(line);
        before_eq.split([';', '#']).next().unwrap_or("").trim()
    }

    pub fn set_plugin_enabled(&mut self, section: &str, plugin_path: &str, enabled: bool) -> Result<()> {
        let sec_norm = validate_ini_section_name(section)?;
        let path_trimmed = validate_ini_entry_path(plugin_path)?;
        let sec_key = self
            .find_section_key(&sec_norm)
            .unwrap_or(sec_norm);
        let formatted = format!("{path_trimmed}={}", if enabled { "true" } else { "false" });
        let entries = self.sections.entry(sec_key).or_default();
        let mut replaced = false;
        let mut next = Vec::with_capacity(entries.len() + 1);
        for line in entries.iter() {
            if Self::entry_path(line).eq_ignore_ascii_case(&path_trimmed) {
                if !replaced {
                    next.push(formatted.clone());
                    replaced = true;
                }
            } else {
                next.push(line.clone());
            }
        }
        if !replaced {
            next.push(formatted);
        }
        *entries = next;
        self.raw = PluginsIniDoc::serialize(self);
        Ok(())
    }

    pub fn remove_plugin(&mut self, section: &str, plugin_path: &str) {
        let path_trimmed = plugin_path.trim();
        if let Some(sec_key) = self.find_section_key(section) {
            if let Some(entries) = self.sections.get_mut(&sec_key) {
                entries.retain(|line| !Self::entry_path(line).eq_ignore_ascii_case(path_trimmed));
            }
            self.raw = PluginsIniDoc::serialize(self);
        }
    }

    pub fn is_plugin_enabled(&self, section: &str, plugin_path: &str) -> Option<bool> {
        let sec_key = self.find_section_key(section)?;
        let entries = self.sections.get(&sec_key)?;
        let path_trimmed = plugin_path.trim();
        for line in entries.iter().rev() {
            let trimmed = line.trim();
            if Self::entry_path(trimmed).eq_ignore_ascii_case(path_trimmed) {
                if let Some((_, val)) = trimmed.split_once('=') {
                    let v = val.split([';', '#']).next().unwrap_or("").trim();
                    if v.eq_ignore_ascii_case("true") || v == "1" {
                        return Some(true);
                    }
                    if v.eq_ignore_ascii_case("false") || v == "0" {
                        return Some(false);
                    }
                    return None;
                } else {
                    return Some(true);
                }
            }
        }
        None
    }
}

static GH_SHARED_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
static STORM_DAEMON_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
static PS4_PROBE_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();

pub fn gh_shared_client() -> Result<&'static reqwest::Client> {
    GH_SHARED_CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(15))
                .pool_max_idle_per_host(6)
                .pool_idle_timeout(Duration::from_secs(90))
                .user_agent(format!("STORM-PS4-PKG-SENDER/{}", crate::models::APP_VERSION))
                .redirect(reqwest::redirect::Policy::custom(|attempt| {
                    let u = attempt.url().as_str();
                    if attempt.previous().len() > 5 {
                        attempt.error("Too many redirects")
                    } else if is_official_goldhen_hub_redirect_url(u) {
                        attempt.follow()
                    } else {
                        attempt.error("Blocked redirect outside official GoldHEN hosts")
                    }
                }))
                .build()
                .map_err(|e| format!("Failed to initialize GoldHEN HTTP client: {e}"))
        })
        .as_ref()
        .map_err(|e| anyhow!("{e}"))
}

pub fn storm_daemon_client() -> Result<&'static reqwest::Client> {
    STORM_DAEMON_CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(15))
                .pool_max_idle_per_host(6)
                .pool_idle_timeout(Duration::from_secs(90))
                .user_agent(format!("STORM-PS4-PKG-SENDER/{}", crate::models::APP_VERSION))
                .redirect(reqwest::redirect::Policy::custom(|attempt| {
                    let u = attempt.url().as_str();
                    if attempt.previous().len() > 5 {
                        attempt.error("Too many redirects")
                    } else if is_official_storm_daemon_redirect_url(u) {
                        attempt.follow()
                    } else {
                        attempt.error("Blocked redirect outside official STORM daemon hosts")
                    }
                }))
                .build()
                .map_err(|e| format!("Failed to initialize STORM daemon HTTP client: {e}"))
        })
        .as_ref()
        .map_err(|e| anyhow!("{e}"))
}

fn ps4_probe_client() -> Result<&'static reqwest::Client> {
    PS4_PROBE_CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(2))
                .pool_max_idle_per_host(2)
                .pool_idle_timeout(Duration::from_secs(30))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|e| format!("Failed to initialize PS4 probe HTTP client: {e}"))
        })
        .as_ref()
        .map_err(|e| anyhow!("{e}"))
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

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GitTreeEntry {
    path: String,
    #[serde(default)]
    sha: String,
}

struct TreeCache {
    fetched_at: Instant,
    entries: Vec<GitTreeEntry>,
}

struct PluginsCache {
    fetched_at: Instant,
    list: Vec<GoldHenPluginInfo>,
}

static CHEAT_INDEX_MEM: OnceLock<RwLock<Option<CheatIndexCache>>> = OnceLock::new();
static PATCH_TREE_MEM: OnceLock<RwLock<Option<TreeCache>>> = OnceLock::new();
static CHEAT_TREE_MEM: OnceLock<RwLock<Option<TreeCache>>> = OnceLock::new();
static PATCH_XML_META_MEM: OnceLock<RwLock<HashMap<String, PatchXmlMeta>>> = OnceLock::new();
static PLUGINS_LIST_MEM: OnceLock<RwLock<Option<PluginsCache>>> = OnceLock::new();

async fn load_cheat_title_maps(
    client: &reqwest::Client,
    cache_dir: Option<&Path>,
    force_refresh: bool,
) -> (HashMap<String, String>, HashMap<String, String>) {
    let mem = CHEAT_INDEX_MEM.get_or_init(|| RwLock::new(None));
    if !force_refresh {
        if let Ok(g) = mem.read() {
            if let Some(ref c) = *g {
                if c.fetched_at.elapsed() < Duration::from_secs(1800) && !c.by_tid.is_empty() {
                    return (c.by_file.clone(), c.by_tid.clone());
                }
            }
        }
    }
    let disk_path = cache_dir.map(|d| d.join("goldhen_hub_cache").join("cheat_titles.json"));
    if !force_refresh {
        if let Some(ref dp) = disk_path {
            if let Ok(meta) = tokio::fs::metadata(dp).await {
                let fresh = meta
                    .modified()
                    .ok()
                    .and_then(|m| m.elapsed().ok())
                    .map(|e| e < Duration::from_secs(86400))
                    .unwrap_or(false);
                if fresh {
                    if let Ok(raw) = tokio::fs::read_to_string(dp).await {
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
    }

    let (r_json, r_shn) = tokio::join!(
        client.get(GOLDHEN_CHEAT_JSON_TXT).send(),
        client.get(GOLDHEN_CHEAT_SHN_TXT).send(),
    );
    let mut by_file = HashMap::new();
    let mut by_tid = HashMap::new();
        let max_bytes: usize = 4 * 1024 * 1024;
        for r in [r_json, r_shn] {
            if let Ok(mut resp) = r {
                if resp.status().is_success() {
                    let mut buf = Vec::new();
                    let mut ok_cap = true;
                    while let Ok(Some(chunk)) = resp.chunk().await {
                        if buf.len().saturating_add(chunk.len()) > max_bytes {
                            ok_cap = false;
                            break;
                        }
                        buf.extend_from_slice(&chunk);
                    }
                    if ok_cap {
                        if let Ok(txt) = String::from_utf8(buf) {
                            let (bf, bt) = parse_goldhen_index_lines(&txt);
                            for (k, v) in bf { by_file.entry(k).or_insert(v); }
                            for (k, v) in bt { by_tid.entry(k).or_insert(v); }
                        }
                    }
                }
            }
        }
    if !by_tid.is_empty() {
        if let Some(ref dp) = disk_path {
            if let Some(par) = dp.parent() {
                if let Err(e) = tokio::fs::create_dir_all(par).await {
                    eprintln!("goldhen_hub cache mkdir warning: {e}");
                }
            }
            if let Ok(s) = serde_json::to_string(&(&by_file, &by_tid)) {
                if let Err(e) = tokio::fs::write(dp, s).await {
                    eprintln!("goldhen_hub cache write warning: {e}");
                }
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

async fn load_tree_cached(
    mem_lock: &OnceLock<RwLock<Option<TreeCache>>>,
    api_url: &str,
    disk_file: &str,
    client: &reqwest::Client,
    cache_dir: Option<&Path>,
    force_refresh: bool,
) -> Option<Vec<GitTreeEntry>> {
    let mem = mem_lock.get_or_init(|| RwLock::new(None));
    if !force_refresh {
        if let Ok(g) = mem.read() {
            if let Some(ref c) = *g {
                if c.fetched_at.elapsed() < MEM_CACHE_TTL && !c.entries.is_empty() {
                    return Some(c.entries.clone());
                }
            }
        }
    }
    let disk_path = cache_dir.map(|d| d.join("goldhen_hub_cache").join(disk_file));
    if !force_refresh {
        if let Some(ref dp) = disk_path {
            if let Ok(meta) = tokio::fs::metadata(dp).await {
                let fresh = meta
                    .modified()
                    .ok()
                    .and_then(|m| m.elapsed().ok())
                    .map(|e| e < DISK_TREE_CACHE_TTL)
                    .unwrap_or(false);
                if fresh {
                    if let Ok(raw) = tokio::fs::read_to_string(dp).await {
                        if let Ok(entries) = serde_json::from_str::<Vec<GitTreeEntry>>(&raw) {
                            if !entries.is_empty() {
                                if let Ok(mut w) = mem.write() {
                                    *w = Some(TreeCache {
                                        fetched_at: Instant::now(),
                                        entries: entries.clone(),
                                    });
                                }
                                return Some(entries);
                            }
                        }
                    }
                }
            }
        }
    }

    let resp = client.get(api_url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let val = resp.json::<Value>().await.ok()?;
    let tree = val.get("tree").and_then(|v| v.as_array())?;
    let mut entries = Vec::with_capacity(tree.len());
    for node in tree {
        let path = node.get("path").and_then(|v| v.as_str()).unwrap_or("");
        if !path.ends_with(".xml") && !path.ends_with(".json") && !path.ends_with(".shn") {
            continue;
        }
        let sha = node.get("sha").and_then(|v| v.as_str()).unwrap_or("").to_string();
        entries.push(GitTreeEntry {
            path: path.to_string(),
            sha,
        });
    }
    if !entries.is_empty() {
        if let Some(ref dp) = disk_path {
            if let Some(par) = dp.parent() {
                if let Err(e) = tokio::fs::create_dir_all(par).await {
                    eprintln!("goldhen_hub tree cache mkdir warning: {e}");
                }
            }
            if let Ok(s) = serde_json::to_string(&entries) {
                if let Err(e) = tokio::fs::write(dp, s).await {
                    eprintln!("goldhen_hub tree cache write warning: {e}");
                }
            }
        }
        if let Ok(mut w) = mem.write() {
            *w = Some(TreeCache {
                fetched_at: Instant::now(),
                entries: entries.clone(),
            });
        }
    }
    Some(entries)
}

async fn load_patch_meta_cache(cache_dir: Option<&Path>) -> HashMap<String, PatchXmlMeta> {
    let mem = PATCH_XML_META_MEM.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(g) = mem.read() {
        if !g.is_empty() {
            return g.clone();
        }
    }
    if let Some(d) = cache_dir {
        let p = d.join("goldhen_hub_cache").join("patch_xml_meta.json");
        if let Ok(raw) = tokio::fs::read_to_string(&p).await {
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

async fn save_patch_meta_cache(cache_dir: Option<&Path>, map: &HashMap<String, PatchXmlMeta>) {
    let mem = PATCH_XML_META_MEM.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(mut w) = mem.write() {
        *w = map.clone();
    }
    if let Some(d) = cache_dir {
        let p = d.join("goldhen_hub_cache").join("patch_xml_meta.json");
        if let Some(par) = p.parent() {
            if let Err(e) = tokio::fs::create_dir_all(par).await {
                eprintln!("goldhen_hub meta cache mkdir warning: {e}");
            }
        }
        if let Ok(s) = serde_json::to_string(map) {
            if let Err(e) = tokio::fs::write(p, s).await {
                eprintln!("goldhen_hub meta cache write warning: {e}");
            }
        }
    }
}

pub async fn fetch_patches_and_cheats(
    installed: &HashMap<String, InstalledAppInfo>,
    queue_titles: &HashMap<String, String>,
    cache_dir: Option<&Path>,
    filter_kind: &str, // "all", "patch", "cheat"
    query: &str,
    force_refresh: bool,
) -> Result<Vec<GoldHenRepoItem>> {
    let client = gh_shared_client()?;
    let q_low = query.trim().to_ascii_lowercase();
    let mut results = Vec::new();
    let need_patches = filter_kind == "all" || filter_kind == "patch";
    let need_cheats = filter_kind == "all" || filter_kind == "cheat";

    // Parallel cold fetch / cached lookup for cheat title index + patch tree + cheat tree
    let ((cheat_by_file, cheat_by_tid), patch_tree_opt, cheat_tree_opt) = tokio::join!(
        load_cheat_title_maps(client, cache_dir, force_refresh),
        async {
            if need_patches {
                load_tree_cached(
                    &PATCH_TREE_MEM,
                    GOLDHEN_PATCH_REPO_API,
                    "patch_tree.json",
                    client,
                    cache_dir,
                    force_refresh,
                )
                .await
            } else {
                None
            }
        },
        async {
            if need_cheats {
                load_tree_cached(
                    &CHEAT_TREE_MEM,
                    GOLDHEN_CHEAT_REPO_API,
                    "cheat_tree.json",
                    client,
                    cache_dir,
                    force_refresh,
                )
                .await
            } else {
                None
            }
        },
    );

    if let Some(tree) = patch_tree_opt {
        let mut meta_cache = load_patch_meta_cache(cache_dir).await;
        let mut xml_nodes: Vec<(String, String, String)> = Vec::new();
        for node in tree {
            let path = node.path;
            if !path.ends_with(".xml") || !path.contains("patch") {
                continue;
            }
            let fname = path.rsplit('/').next().unwrap_or(&path);
            if fname.eq_ignore_ascii_case("template.xml") {
                continue;
            }
            let fname_owned = fname.to_string();
            xml_nodes.push((path, fname_owned, node.sha));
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
                    let mut resp = cl.get(&url).send().await.ok()?;
                    if !resp.status().is_success() { return None; }
                    let mut buf = Vec::new();
                    while let Ok(Some(chunk)) = resp.chunk().await {
                        if buf.len().saturating_add(chunk.len()) > 2 * 1024 * 1024 {
                            return None;
                        }
                        buf.extend_from_slice(&chunk);
                    }
                    let txt = String::from_utf8(buf).ok()?;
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
                save_patch_meta_cache(cache_dir, &meta_cache).await;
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

    if let Some(tree) = cheat_tree_opt {
        for node in tree {
            let path = node.path;
            if !path.ends_with(".json") && !path.ends_with(".shn") {
                continue;
            }
            let fname = path.rsplit('/').next().unwrap_or(&path);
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
    if trimmed.contains('\\')
        || trimmed.contains('\0')
        || trimmed.chars().any(is_ini_control_char)
    {
        return Err(anyhow!("Blocked invalid GoldHEN remote path: {trimmed}"));
    }
    let (rest, ext) = if let Some(r) = trimmed.strip_prefix("/data/GoldHEN/patches/xml/") {
        (r, ".xml")
    } else if let Some(r) = trimmed.strip_prefix("/data/GoldHEN/cheats/json/") {
        (r, ".json")
    } else if let Some(r) = trimmed.strip_prefix("/data/GoldHEN/cheats/shn/") {
        (r, ".shn")
    } else {
        return Err(anyhow!(
            "Blocked GoldHEN remote path outside patches/xml or cheats/json|shn: {trimmed}"
        ));
    };
    if rest.is_empty()
        || rest.contains('/')
        || rest.contains("..")
        || rest.starts_with('.')
        || !rest.to_ascii_lowercase().ends_with(ext)
    {
        return Err(anyhow!(
            "Blocked invalid GoldHEN filename in remote path: {trimmed}"
        ));
    }
    Ok(trimmed.to_string())
}

pub async fn install_repo_item_ftp(
    ip: &str,
    ftp_port: u16,
    download_url: &str,
    remote_path: &str,
) -> Result<usize> {
    let parsed_ip = crate::services::ps4_client::validate_ps4_ip(ip)?;
    if !is_official_goldhen_hub_url(download_url) {
        return Err(anyhow!("Blocked unofficial GoldHEN URL"));
    }
    let safe_remote = validate_goldhen_remote_path(remote_path)?;
    let client = gh_shared_client()?;
    let resp = client.get(download_url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Download HTTP {}", resp.status()));
    }
    let bytes = read_body_capped(resp, MAX_REPO_ITEM_BYTES).await?;
    let len = bytes.len();
    let ip_s = parsed_ip.to_string();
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

fn is_ftp_missing_err(err: &anyhow::Error) -> bool {
    let msg = err.to_string();
    msg.contains("(550)") || msg.contains("550 ")
}

fn read_ftp_optional_text(ftp: &mut FtpClient, remote_path: &str) -> Result<String> {
    match ftp.read_bytes(remote_path, 256 * 1024) {
        Ok(data) => Ok(String::from_utf8_lossy(&data).into_owned()),
        Err(e) if is_ftp_missing_err(&e) => Ok(String::new()),
        Err(e) => Err(anyhow!("Failed to read {remote_path}: {e}")),
    }
}

pub async fn read_config_ini(ip: &str, ftp_port: u16) -> Result<GoldHenConfig> {
    let parsed_ip = crate::services::ps4_client::validate_ps4_ip(ip)?;
    let ip_s = parsed_ip.to_string();
    let raw = tokio::task::spawn_blocking(move || -> Result<String> {
        let mut ftp = FtpClient::connect(&ip_s, ftp_port, 6)?;
        let res = read_ftp_optional_text(&mut ftp, "/data/GoldHEN/config.ini");
        ftp.quit();
        res
    })
    .await??;
    Ok(GoldHenConfig::parse(&raw))
}

pub async fn save_config_ini(
    ip: &str,
    ftp_port: u16,
    mut updates: BTreeMap<String, String>,
) -> Result<GoldHenConfig> {
    let parsed_ip = crate::services::ps4_client::validate_ps4_ip(ip)?;
    if let Some(ft_raw) = updates.get("fan_threshold").cloned() {
        if let Ok(ft) = ft_raw.trim().parse::<u8>() {
            updates.insert("fan_threshold".to_string(), ft.clamp(60, 79).to_string());
        }
    }
    let ip_s = parsed_ip.to_string();
    let mut cfg = read_config_ini(&ip_s, ftp_port).await?;
    let serialized = cfg.apply_and_serialize_checked(&updates)?;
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

pub fn official_plugin_defaults() -> &'static [(&'static str, &'static str, &'static str)] {
    &[
        ("game_patch", "game_patch.prx", "60 FPS, resolution, and aspect ratio patches"),
        ("afr", "afr.prx", "Application File Redirector for game mods and localizations"),
        ("gamepad_helper", "gamepad_helper.prx", "DualShock 4 deadzones, touchpad and button remapping, and vibration control"),
        ("fliprate_remover", "fliprate_remover.prx", "Uncap 30/60 FPS fliprate lock"),
        ("no_share_watermark", "no_share_watermark.prx", "Remove Share screenshot and video watermarks and capture blocks"),
        ("button_swap", "button_swap.prx", "Swap Cross and Circle system buttons"),
        ("frame_limit", "frame_limit.prx", "Per-game frame rate limiter"),
        ("force_1080p_display", "force_1080p_display.prx", "Force 1080p display mode for games with scaling issues"),
        ("force_30_fps", "force_30_fps.prx", "Force stable 30 FPS cap for thermals and pacing"),
        ("frametime_logger", "frametime_logger.prx", "Real-time frame-time CSV logger (/data/frame_logger/)"),
        ("plugin_loader", "plugin_loader.prx", "GoldHEN environment plugin loader helper"),
    ]
}

pub async fn list_official_plugins(force: bool) -> Result<Vec<GoldHenPluginInfo>> {
    let mem = PLUGINS_LIST_MEM.get_or_init(|| RwLock::new(None));
    if !force {
        if let Ok(g) = mem.read() {
            if let Some(ref c) = *g {
                if c.fetched_at.elapsed() < MEM_CACHE_TTL && !c.list.is_empty() {
                    return Ok(c.list.clone());
                }
            }
        }
    }

    let client = gh_shared_client()?;
    let mut plugins = Vec::new();
    let defaults = official_plugin_defaults();

    let mut version = String::new();
    let mut asset_map: HashMap<String, (String, u64)> = HashMap::new();
    match client.get(GOLDHEN_PLUGINS_API).send().await {
        Ok(resp) if resp.status().is_success() => {
            match resp.json::<Value>().await {
                Ok(val) => {
                    version = val
                        .get("tag_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim_start_matches(['v', 'V'])
                        .to_string();
                    if let Some(assets) = val.get("assets").and_then(|v| v.as_array()) {
                        for a in assets {
                            let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
                            let name_low = name.to_ascii_lowercase();
                            let dl = a.get("browser_download_url").and_then(|v| v.as_str()).unwrap_or("");
                            let sz = a.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                            if is_official_goldhen_hub_url(dl)
                                && (name_low.ends_with(".prx")
                                    || name_low.ends_with(".zip")
                                    || name_low.ends_with(".7z"))
                            {
                                asset_map.insert(name_low, (dl.to_string(), sz));
                            }
                        }
                    }
                }
                Err(e) => {
                    if force {
                        return Err(anyhow!("Failed to parse GoldHEN plugins release JSON: {e}"));
                    }
                    eprintln!("goldhen_hub plugins JSON parse error: {e}");
                }
            }
        }
        Ok(resp) => {
            let status = resp.status();
            if force {
                return Err(anyhow!("GoldHEN plugins API returned HTTP {status}"));
            }
            eprintln!("goldhen_hub plugins API HTTP {status}");
        }
        Err(e) => {
            if force {
                return Err(anyhow!("Failed to fetch GoldHEN plugins list: {e}"));
            }
            eprintln!("goldhen_hub plugins API request error: {e}");
        }
    }

    for &(name, fname, desc) in defaults {
        let low = fname.to_ascii_lowercase();
        let (dl, sz) = asset_map.get(&low).cloned().unwrap_or_else(|| {
            asset_map
                .iter()
                .find(|(k, _)| k.ends_with(".zip") || k.ends_with(".7z"))
                .map(|(_, v)| v.clone())
                .unwrap_or_default()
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
    for (k, (dl, sz)) in &asset_map {
        if k.ends_with(".prx") && !plugins.iter().any(|p| p.file_name.eq_ignore_ascii_case(k)) {
            plugins.push(GoldHenPluginInfo {
                name: k.trim_end_matches(".prx").to_string(),
                file_name: k.clone(),
                version: version.clone(),
                description: "Official GoldHEN plugin".to_string(),
                download_url: dl.clone(),
                size_bytes: *sz,
            });
        }
    }

    if !version.is_empty() || !asset_map.is_empty() {
        if let Ok(mut w) = mem.write() {
            *w = Some(PluginsCache {
                fetched_at: Instant::now(),
                list: plugins.clone(),
            });
        }
    }

    Ok(plugins)
}

pub async fn install_plugin_ftp(
    ip: &str,
    ftp_port: u16,
    file_name: &str,
    download_url: &str,
    enable_plugin_in_ini: Option<&str>,
) -> Result<usize> {
    let parsed_ip = crate::services::ps4_client::validate_ps4_ip(ip)?;
    if !is_official_goldhen_hub_url(download_url) {
        return Err(anyhow!("Blocked unofficial GoldHEN plugin URL"));
    }
    let safe_name = validate_plugin_file_name(file_name)?;
    let ini_section = match enable_plugin_in_ini {
        Some(sec) => Some(validate_ini_section_name(sec)?),
        None => None,
    };
    let is_direct_prx = url::Url::parse(download_url)
        .map(|u| u.path().to_ascii_lowercase().ends_with(".prx"))
        .unwrap_or(false);
    let client = gh_shared_client()?;
    let resp = client.get(download_url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Plugin download HTTP {}", resp.status()));
    }
    let prx_bytes = if is_direct_prx {
        read_body_capped(resp, MAX_PLUGIN_PRX_BYTES).await?
    } else {
        let raw = read_body_capped(resp, MAX_PLUGIN_BUNDLE_BYTES).await?;
        let target_name = safe_name.clone();
        tokio::task::spawn_blocking(move || -> Result<Vec<u8>> {
            struct TmpCleanup(std::path::PathBuf);
            impl Drop for TmpCleanup {
                fn drop(&mut self) {
                    if let Err(e) = std::fs::remove_dir_all(&self.0) {
                        eprintln!("goldhen_hub temp cleanup warning: {e}");
                    }
                }
            }
            // Extract matching .prx from downloaded official zip/7z bundle
            let tmp = std::env::temp_dir().join(format!("storm_gh_plg_{}", rand::random::<u32>()));
            let _guard = TmpCleanup(tmp.clone());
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
                .find(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.eq_ignore_ascii_case(&target_name))
                        .unwrap_or(false)
                })
                .ok_or_else(|| anyhow!("{target_name} not found inside official plugins bundle"))?;
            let meta = std::fs::metadata(&target)?;
            if !meta.is_file() || meta.len() > MAX_PLUGIN_PRX_BYTES as u64 {
                return Err(anyhow!(
                    "Extracted plugin {target_name} is invalid or exceeds {MAX_PLUGIN_PRX_BYTES} bytes"
                ));
            }
            let bytes = std::fs::read(&target)?;
            if bytes.len() > MAX_PLUGIN_PRX_BYTES {
                return Err(anyhow!("Extracted plugin {target_name} exceeds {MAX_PLUGIN_PRX_BYTES} bytes"));
            }
            Ok(bytes)
        })
        .await??
    };
    validate_prx_magic(&prx_bytes)?;
    let len = prx_bytes.len();
    let remote_prx = format!("/data/GoldHEN/plugins/{safe_name}");
    let ip_s = parsed_ip.to_string();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let mut ftp = FtpClient::connect(&ip_s, ftp_port, 8)?;
        ftp.ensure_dir("/data/GoldHEN/plugins");
        ftp.upload_bytes(&remote_prx, &prx_bytes)?;
        if let Some(sec) = ini_section {
            let ini_raw = read_ftp_optional_text(&mut ftp, "/data/GoldHEN/plugins.ini")?;
            let mut doc = PluginsIniDoc::parse(&ini_raw);
            doc.set_plugin_enabled(&sec, &remote_prx, true)?;
            let ini_text = doc.serialize_checked()?;
            ftp.upload_bytes("/data/GoldHEN/plugins.ini", ini_text.as_bytes())?;
        }
        ftp.quit();
        Ok(())
    })
    .await??;
    Ok(len)
}

pub async fn read_plugins_ini(ip: &str, ftp_port: u16) -> Result<PluginsIniDoc> {
    let parsed_ip = crate::services::ps4_client::validate_ps4_ip(ip)?;
    let ip_s = parsed_ip.to_string();
    let raw = tokio::task::spawn_blocking(move || -> Result<String> {
        let mut ftp = FtpClient::connect(&ip_s, ftp_port, 6)?;
        let res = read_ftp_optional_text(&mut ftp, "/data/GoldHEN/plugins.ini");
        ftp.quit();
        res
    })
    .await??;
    Ok(PluginsIniDoc::parse(&raw))
}

pub async fn save_plugins_ini(ip: &str, ftp_port: u16, doc: &PluginsIniDoc) -> Result<()> {
    let parsed_ip = crate::services::ps4_client::validate_ps4_ip(ip)?;
    let bytes = doc.serialize_checked()?.into_bytes();
    let ip_s = parsed_ip.to_string();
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

fn validate_daemon_section(section: &str) -> Result<&'static str> {
    match section.trim() {
        "NPXS20001" => Ok("NPXS20001"),
        "SceShellUI" => Ok("SceShellUI"),
        "default" => Ok("default"),
        other => Err(anyhow!(
            "Invalid GoldHEN plugins.ini section '{other}' (expected NPXS20001, SceShellUI, or default)"
        )),
    }
}

fn is_plugin_loader_enabled_in_config(cfg: &GoldHenConfig) -> bool {
    for key in ["PluginLoader", "plugin_loader", "EnablePlugins", "enable_plugins"] {
        if let Some((_, val)) = cfg.values.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)) {
            let v = val.trim();
            if v == "1" || v.eq_ignore_ascii_case("true") {
                return true;
            }
            if v == "0" || v.eq_ignore_ascii_case("false") {
                return false;
            }
        }
    }
    false
}

fn validate_storm_port(storm_port: u16) -> Result<u16> {
    let eff = if storm_port == 0 { 12813 } else { storm_port };
    if eff < 1024 {
        return Err(anyhow!(
            "Blocked privileged storm_port {eff} (must be >= 1024)"
        ));
    }
    Ok(eff)
}

pub async fn get_storm_bg_daemon_status(
    ip: &str,
    ftp_port: u16,
    storm_port: u16,
) -> Result<StormBgDaemonStatus> {
    let eff_storm_port = validate_storm_port(storm_port)?;
    let mut status = StormBgDaemonStatus {
        installed: false,
        enabled_in_ini: false,
        running: false,
        section: "NPXS20001".to_string(),
        version: String::new(),
        remote_path: STORM_BG_DAEMON_REMOTE_PATH.to_string(),
        release_url: STORM_INSTALLER_RELEASES_URL.to_string(),
        size_bytes: 0,
        plugin_loader_enabled: false,
    };

    let ip_trimmed = ip.trim();
    if ip_trimmed.is_empty() {
        return Ok(status);
    }
    let parsed_ip = crate::services::ps4_client::validate_ps4_ip(ip_trimmed)?;
    let eff_ftp_port = if ftp_port == 0 { 2121 } else { ftp_port };

    let http_fut = async {
        let client = ps4_probe_client().ok()?;
        let url = match parsed_ip {
            std::net::IpAddr::V4(_) => format!("http://{parsed_ip}:{eff_storm_port}/api/status"),
            std::net::IpAddr::V6(_) => format!("http://[{parsed_ip}]:{eff_storm_port}/api/status"),
        };
        let resp = client.get(&url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body = read_body_capped(resp, MAX_PROBE_BODY_BYTES).await.ok()?;
        let val = serde_json::from_slice::<Value>(&body).ok()?;
        let is_daemon = val.get("daemon").and_then(|v| v.as_bool()).unwrap_or(false);
        let ver = val.get("version").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        Some((is_daemon, ver))
    };

    let ip_ftp = parsed_ip.to_string();
    let ftp_fut = tokio::task::spawn_blocking(move || -> Result<(bool, u64, bool, String, bool)> {
        let mut ftp = FtpClient::connect(&ip_ftp, eff_ftp_port, 5)?;
        let mut installed = false;
        let mut size_bytes = 0u64;
        if let Ok(entries) = ftp.list_dir("/data/GoldHEN/plugins") {
            if let Some(entry) = entries
                .into_iter()
                .find(|e| !e.is_dir && e.name.eq_ignore_ascii_case("storm_bg_daemon.prx"))
            {
                installed = true;
                size_bytes = entry.size;
            }
        }

        let ini_raw = read_ftp_optional_text(&mut ftp, "/data/GoldHEN/plugins.ini")?;
        let ini_doc = PluginsIniDoc::parse(&ini_raw);
        let mut enabled_in_ini = false;
        let mut found_section = "NPXS20001".to_string();
        for sec in ["NPXS20001", "SceShellUI", "default"] {
            if let Some(en) = ini_doc
                .is_plugin_enabled(sec, STORM_BG_DAEMON_REMOTE_PATH)
                .or_else(|| ini_doc.is_plugin_enabled(sec, "storm_bg_daemon.prx"))
            {
                enabled_in_ini = en;
                found_section = sec.to_string();
                break;
            }
        }

        let cfg_raw = read_ftp_optional_text(&mut ftp, "/data/GoldHEN/config.ini")?;
        let cfg = GoldHenConfig::parse(&cfg_raw);
        let plugin_loader_enabled = is_plugin_loader_enabled_in_config(&cfg);
        ftp.quit();
        Ok((installed, size_bytes, enabled_in_ini, found_section, plugin_loader_enabled))
    });

    let (http_res, ftp_join_res) = tokio::join!(http_fut, ftp_fut);

    if let Some((is_daemon, ver)) = http_res {
        status.running = is_daemon;
        status.version = ver;
    }

    match ftp_join_res {
        Ok(Ok((installed, size_bytes, enabled_in_ini, section, plugin_loader_enabled))) => {
            status.installed = installed;
            status.size_bytes = size_bytes;
            status.enabled_in_ini = enabled_in_ini;
            status.section = section;
            status.plugin_loader_enabled = plugin_loader_enabled;
            Ok(status)
        }
        Ok(Err(ftp_err)) => {
            if status.running {
                Ok(status)
            } else {
                Err(anyhow!(
                    "Failed to inspect storm_bg_daemon.prx via FTP ({eff_ftp_port}): {ftp_err}"
                ))
            }
        }
        Err(join_err) => {
            if status.running {
                Ok(status)
            } else {
                Err(anyhow!("FTP status task failed: {join_err}"))
            }
        }
    }
}

fn verify_sha256_hex(bytes: &[u8], expected_hex: &str, label: &str) -> Result<()> {
    let exp = expected_hex.trim();
    if exp.len() != 64 || !exp.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(anyhow!("Invalid SHA-256 digest format for {label}"));
    }
    let actual = format!("{:x}", Sha256::digest(bytes));
    if !actual.eq_ignore_ascii_case(exp) {
        return Err(anyhow!(
            "{label} SHA-256 verification failed (expected {exp}, got {actual})"
        ));
    }
    Ok(())
}

fn parse_sha256sums_entry(text: &str, target_name: &str) -> Option<String> {
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let mut parts = t.splitn(2, char::is_whitespace);
        let hex = parts.next()?.trim();
        let fname = parts.next()?.trim().trim_start_matches('*');
        let base = fname.rsplit(['/', '\\']).next().unwrap_or(fname);
        if base.eq_ignore_ascii_case(target_name) && hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hex.to_string());
        }
    }
    None
}

async fn resolve_storm_bg_daemon_bytes(local_prx_path: Option<&Path>) -> Result<Vec<u8>> {
    if let Some(p) = local_prx_path.filter(|p| !p.as_os_str().is_empty()) {
        let is_prx = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("prx"))
            .unwrap_or(false);
        if !is_prx {
            return Err(anyhow!("Local daemon file must have a .prx extension"));
        }
        return read_local_prx_bounded(p, MAX_DAEMON_PRX_BYTES).await;
    }

    #[cfg(debug_assertions)]
    {
        let sibling_path = Path::new("..")
            .join("STORM PS4 PKG INSTALLER")
            .join("STORM PS4 PKG INSTALLER")
            .join("plugin")
            .join("storm_bg_daemon.prx");
        if tokio::fs::metadata(&sibling_path)
            .await
            .map(|m| m.is_file())
            .unwrap_or(false)
        {
            if let Ok(bytes) = read_local_prx_bounded(&sibling_path, MAX_DAEMON_PRX_BYTES).await {
                return Ok(bytes);
            }
        }
    }

    let client = storm_daemon_client()?;
    let resp = client.get(STORM_INSTALLER_RELEASES_API).send().await.map_err(|e| {
        anyhow!(
            "Could not reach GitHub releases for STORM_PS4_PKG_INSTALLER ({e}). Build or select a local storm_bg_daemon.prx file instead."
        )
    })?;
    if !resp.status().is_success() {
        return Err(anyhow!(
            "GitHub release lookup returned HTTP {}. No published storm_bg_daemon.prx asset is available yet - build or select a local .prx file or wait for the release asset.",
            resp.status()
        ));
    }
    let val = resp.json::<Value>().await?;
    let assets = val.get("assets").and_then(|v| v.as_array());
    let asset = assets
        .and_then(|arr| {
            arr.iter().find(|a| {
                let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let low = name.to_ascii_lowercase();
                low.ends_with(".prx") && low.contains("storm_bg_daemon")
            })
        })
        .ok_or_else(|| {
            anyhow!(
                "No storm_bg_daemon.prx asset is published in the latest STORM_PS4_PKG_INSTALLER GitHub release yet. Build or select a local .prx file or wait for the release asset."
            )
        })?;

    let asset_name = asset
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("storm_bg_daemon.prx");
    let dl = asset
        .get("browser_download_url")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if !is_official_storm_daemon_url(dl) {
        return Err(anyhow!("Blocked unofficial STORM daemon download URL"));
    }
    let declared_size = asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
    if declared_size > MAX_DAEMON_PRX_BYTES as u64 {
        return Err(anyhow!("Release storm_bg_daemon.prx exceeds 16 MB limit"));
    }

    let dl_resp = client.get(dl).send().await?;
    if !dl_resp.status().is_success() {
        return Err(anyhow!("Daemon PRX download HTTP {}", dl_resp.status()));
    }
    let bytes = read_body_capped(dl_resp, MAX_DAEMON_PRX_BYTES).await?;
    if bytes.is_empty() || bytes.len() > MAX_DAEMON_PRX_BYTES {
        return Err(anyhow!(
            "Downloaded storm_bg_daemon.prx size ({} bytes) is outside valid 1..={MAX_DAEMON_PRX_BYTES} range",
            bytes.len()
        ));
    }
    validate_prx_magic(&bytes)?;

    if let Some(digest_raw) = asset.get("digest").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
        let trimmed = digest_raw.trim();
        let hex = trimmed
            .strip_prefix("sha256:")
            .or_else(|| trimmed.strip_prefix("SHA256:"))
            .ok_or_else(|| anyhow!("Unsupported storm_bg_daemon.prx digest algorithm: {trimmed}"))?;
        verify_sha256_hex(&bytes, hex, asset_name)?;
    } else if let Some(sums_url) = assets.and_then(|arr| {
        arr.iter().find_map(|a| {
            let n = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let u = a.get("browser_download_url").and_then(|v| v.as_str()).unwrap_or("");
            if (n.eq_ignore_ascii_case("SHA256SUMS.txt") || n.eq_ignore_ascii_case("SHA256SUMS"))
                && is_official_storm_daemon_url(u)
            {
                Some(u.to_string())
            } else {
                None
            }
        })
    }) {
        if let Ok(sum_resp) = client.get(&sums_url).send().await {
            if sum_resp.status().is_success() {
                if let Ok(sum_bytes) = read_body_capped(sum_resp, 64 * 1024).await {
                    let sum_text = String::from_utf8_lossy(&sum_bytes);
                    if let Some(expected_hex) = parse_sha256sums_entry(&sum_text, asset_name) {
                        verify_sha256_hex(&bytes, &expected_hex, asset_name)?;
                    }
                }
            }
        }
    }

    Ok(bytes)
}

pub async fn install_storm_bg_daemon(
    ip: &str,
    ftp_port: u16,
    storm_port: u16,
    local_prx_path: Option<&Path>,
    section: &str,
) -> Result<StormBgDaemonStatus> {
    let eff_storm_port = validate_storm_port(storm_port)?;
    let ip_trimmed = ip.trim();
    if ip_trimmed.is_empty() {
        return Err(anyhow!("PS4 offline"));
    }
    let parsed_ip = crate::services::ps4_client::validate_ps4_ip(ip_trimmed)?;
    let target_section = validate_daemon_section(section)?;
    let prx_bytes = resolve_storm_bg_daemon_bytes(local_prx_path).await?;
    let eff_ftp_port = if ftp_port == 0 { 2121 } else { ftp_port };
    let ip_s = parsed_ip.to_string();

    tokio::task::spawn_blocking(move || -> Result<()> {
        let mut ftp = FtpClient::connect(&ip_s, eff_ftp_port, 8)?;
        ftp.ensure_dir("/data/GoldHEN/plugins");
        ftp.upload_bytes(STORM_BG_DAEMON_REMOTE_PATH, &prx_bytes)?;

        let ini_raw = read_ftp_optional_text(&mut ftp, "/data/GoldHEN/plugins.ini")?;
        let mut doc = PluginsIniDoc::parse(&ini_raw);
        for sec in ["NPXS20001", "SceShellUI", "default"] {
            if !sec.eq_ignore_ascii_case(target_section) {
                doc.remove_plugin(sec, STORM_BG_DAEMON_REMOTE_PATH);
                doc.remove_plugin(sec, "storm_bg_daemon.prx");
            }
        }
        doc.remove_plugin(target_section, "storm_bg_daemon.prx");
        doc.set_plugin_enabled(target_section, STORM_BG_DAEMON_REMOTE_PATH, true)?;
        let ini_text = doc.serialize_checked()?;
        ftp.upload_bytes("/data/GoldHEN/plugins.ini", ini_text.as_bytes())?;
        ftp.quit();
        Ok(())
    })
    .await??;

    get_storm_bg_daemon_status(ip_trimmed, eff_ftp_port, eff_storm_port).await
}

pub async fn toggle_storm_bg_daemon(
    ip: &str,
    ftp_port: u16,
    storm_port: u16,
    enabled: bool,
    uninstall: bool,
    section: &str,
) -> Result<StormBgDaemonStatus> {
    let eff_storm_port = validate_storm_port(storm_port)?;
    let ip_trimmed = ip.trim();
    if ip_trimmed.is_empty() {
        return Err(anyhow!("PS4 offline"));
    }
    let parsed_ip = crate::services::ps4_client::validate_ps4_ip(ip_trimmed)?;
    let target_section = validate_daemon_section(section)?;
    let eff_ftp_port = if ftp_port == 0 { 2121 } else { ftp_port };
    let ip_s = parsed_ip.to_string();

    tokio::task::spawn_blocking(move || -> Result<()> {
        let mut ftp = FtpClient::connect(&ip_s, eff_ftp_port, 8)?;
        let ini_raw = read_ftp_optional_text(&mut ftp, "/data/GoldHEN/plugins.ini")?;
        let mut doc = PluginsIniDoc::parse(&ini_raw);

        if uninstall {
            for sec in ["NPXS20001", "SceShellUI", "default"] {
                doc.remove_plugin(sec, STORM_BG_DAEMON_REMOTE_PATH);
                doc.remove_plugin(sec, "storm_bg_daemon.prx");
            }
        } else {
            for sec in ["NPXS20001", "SceShellUI", "default"] {
                if !sec.eq_ignore_ascii_case(target_section) {
                    doc.remove_plugin(sec, STORM_BG_DAEMON_REMOTE_PATH);
                    doc.remove_plugin(sec, "storm_bg_daemon.prx");
                }
            }
            doc.remove_plugin(target_section, "storm_bg_daemon.prx");
            doc.set_plugin_enabled(target_section, STORM_BG_DAEMON_REMOTE_PATH, enabled)?;
        }

        let ini_text = doc.serialize_checked()?;
        ftp.ensure_dir("/data/GoldHEN");
        ftp.upload_bytes("/data/GoldHEN/plugins.ini", ini_text.as_bytes())?;

        if uninstall {
            match ftp.delete_file(STORM_BG_DAEMON_REMOTE_PATH) {
                Ok(()) => {}
                Err(e) if is_ftp_missing_err(&e) => {}
                Err(e) => return Err(e),
            }
        }

        ftp.quit();
        Ok(())
    })
    .await??;

    get_storm_bg_daemon_status(ip_trimmed, eff_ftp_port, eff_storm_port).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugins_ini_doc_roundtrip_and_helpers() {
        let sample = "\
[npxs20001]
/data/GoldHEN/plugins/game_patch.prx
/data/GoldHEN/plugins/STORM_BG_DAEMON.prx=false
/data/GoldHEN/plugins/storm_bg_daemon.prx=1

[SceShellUI]
/data/GoldHEN/plugins/afr.prx=0

[EmptySection]
";
        let mut doc = PluginsIniDoc::parse(sample);
        assert_eq!(
            doc.is_plugin_enabled("NPXS20001", "/data/GoldHEN/plugins/game_patch.prx"),
            Some(true)
        );
        assert_eq!(
            doc.is_plugin_enabled("NPXS20001", STORM_BG_DAEMON_REMOTE_PATH),
            Some(true)
        );
        assert_eq!(
            doc.is_plugin_enabled("sceshellui", "/data/GoldHEN/plugins/afr.prx"),
            Some(false)
        );
        assert_eq!(
            doc.is_plugin_enabled("NPXS20001", "/data/GoldHEN/plugins/missing.prx"),
            None
        );

        doc.set_plugin_enabled("NPXS20001", STORM_BG_DAEMON_REMOTE_PATH, true).unwrap();
        assert_eq!(
            doc.is_plugin_enabled("npxs20001", STORM_BG_DAEMON_REMOTE_PATH),
            Some(true)
        );
        // Existing section case preserved and duplicate entries collapsed
        let count = doc
            .sections
            .get("npxs20001")
            .unwrap()
            .iter()
            .filter(|l| l.to_ascii_lowercase().contains("storm_bg_daemon.prx"))
            .count();
        assert_eq!(count, 1);
        assert!(doc.sections.contains_key("SceShellUI"));
        assert!(doc.sections.contains_key("EmptySection"));

        doc.set_plugin_enabled("NPXS20001", STORM_BG_DAEMON_REMOTE_PATH, false).unwrap();
        assert_eq!(
            doc.is_plugin_enabled("NPXS20001", STORM_BG_DAEMON_REMOTE_PATH),
            Some(false)
        );

        // Re-parse serialized output cleanly
        let reparsed = PluginsIniDoc::parse(&doc.raw);
        assert_eq!(
            reparsed.is_plugin_enabled("npxs20001", STORM_BG_DAEMON_REMOTE_PATH),
            Some(false)
        );
        assert_eq!(
            reparsed.is_plugin_enabled("SceShellUI", "/data/GoldHEN/plugins/afr.prx"),
            Some(false)
        );
        assert!(reparsed.sections.contains_key("EmptySection"));

        doc.remove_plugin("NPXS20001", STORM_BG_DAEMON_REMOTE_PATH);
        assert_eq!(
            doc.is_plugin_enabled("NPXS20001", STORM_BG_DAEMON_REMOTE_PATH),
            None
        );
    }

    #[test]
    fn storm_daemon_url_allowlist_is_strict() {
        assert!(is_official_storm_daemon_url(
            "https://api.github.com/repos/ReiKatari/STORM_PS4_PKG_INSTALLER/releases/latest"
        ));
        assert!(is_official_storm_daemon_url(
            "https://github.com/ReiKatari/STORM_PS4_PKG_INSTALLER/releases/download/v2.0.0/storm_bg_daemon.prx"
        ));
        assert!(is_official_storm_daemon_redirect_url(
            "https://objects.githubusercontent.com/github-production-release-asset/12345"
        ));
        assert!(is_official_storm_daemon_redirect_url(
            "https://release-assets.githubusercontent.com/asset.prx"
        ));

        // Reject traversal, userinfo, non-HTTPS, wrong repo, wrong host
        assert!(!is_official_storm_daemon_url(
            "http://api.github.com/repos/ReiKatari/STORM_PS4_PKG_INSTALLER/releases/latest"
        ));
        assert!(!is_official_storm_daemon_url(
            "https://user@api.github.com/repos/ReiKatari/STORM_PS4_PKG_INSTALLER/releases/latest"
        ));
        assert!(!is_official_storm_daemon_url(
            "https://api.github.com/repos/ReiKatari/STORM_PS4_PKG_INSTALLER/../evil"
        ));
        assert!(!is_official_storm_daemon_url(
            "https://api.github.com/repos/ReiKatari/STORM_PS4_PKG_INSTALLER\\releases"
        ));
        assert!(!is_official_storm_daemon_url(
            "https://api.github.com/repos/ReiKatari/OTHER_REPO/releases/latest"
        ));
        assert!(!is_official_storm_daemon_url(
            "https://evil.example.com/ReiKatari/STORM_PS4_PKG_INSTALLER/releases/download/v1/a.prx"
        ));
        assert!(!is_official_storm_daemon_url(
            "https://github.com/ReiKatari/STORM_PS4_PKG_INSTALLER/raw/main/a.prx"
        ));
    }

    #[test]
    fn goldhen_allowlist_still_rejects_reikatari() {
        assert!(!is_official_goldhen_hub_url(
            "https://api.github.com/repos/ReiKatari/STORM_PS4_PKG_INSTALLER/releases/latest"
        ));
        assert!(!is_official_goldhen_hub_url(
            "https://github.com/ReiKatari/STORM_PS4_PKG_INSTALLER/releases/download/v1.0/storm_bg_daemon.prx"
        ));
        assert!(is_official_goldhen_hub_url(GOLDHEN_PLUGINS_API));
    }

    #[test]
    fn official_plugins_catalog_has_all_11_verified_plugins() {
        let defaults = official_plugin_defaults();
        assert!(defaults.len() >= 11);
        let fnames: Vec<&str> = defaults.iter().map(|(_, f, _)| *f).collect();
        for expected in [
            "game_patch.prx",
            "afr.prx",
            "gamepad_helper.prx",
            "fliprate_remover.prx",
            "no_share_watermark.prx",
            "button_swap.prx",
            "frame_limit.prx",
            "force_1080p_display.prx",
            "force_30_fps.prx",
            "frametime_logger.prx",
            "plugin_loader.prx",
        ] {
            assert!(fnames.contains(&expected), "Missing official plugin {expected}");
        }
    }

    #[test]
    fn ini_injection_rejected_in_plugins_and_config() {
        // PluginsIniDoc section & entry validation
        assert!(validate_ini_section_name("NPXS20001\n[evil]").is_err());
        assert!(validate_ini_section_name("[evil]").is_err());
        assert!(validate_ini_section_name("#comment").is_err());
        assert!(validate_ini_section_name(";comment").is_err());
        assert!(validate_ini_section_name("").is_err());
        assert!(validate_ini_section_name(&"A".repeat(65)).is_err());

        assert!(validate_ini_entry_path("/data/GoldHEN/plugins/a.prx\n[evil]").is_err());
        assert!(validate_ini_entry_path("/data/GoldHEN/plugins/a.prx=true").is_err());
        assert!(validate_ini_entry_path("../evil.prx").is_err());
        assert!(validate_ini_entry_path("evil\\a.prx").is_err());
        assert!(validate_ini_entry_path("#comment").is_err());
        assert!(validate_ini_entry_path(";comment").is_err());

        let mut doc = PluginsIniDoc::parse("[NPXS20001]\n/data/GoldHEN/plugins/game_patch.prx=true\n");
        assert!(doc.set_plugin_enabled("NPXS20001\n[evil]", "/data/GoldHEN/plugins/a.prx", true).is_err());
        assert!(doc.set_plugin_enabled("NPXS20001", "/data/GoldHEN/plugins/a.prx=false\n[evil]", true).is_err());
        assert!(doc.set_plugin_enabled("#bad", "/data/GoldHEN/plugins/a.prx", true).is_err());

        let mut evil_doc = PluginsIniDoc {
            sections: BTreeMap::from([(
                "NPXS20001".to_string(),
                vec!["/data/GoldHEN/plugins/a.prx\n[evil]\nbad=1".to_string()],
            )]),
            raw: String::new(),
        };
        assert!(evil_doc.serialize_checked().is_err());
        assert!(!evil_doc.serialize().contains("[evil]"));

        evil_doc.sections.insert("[evil]".to_string(), vec!["/data/GoldHEN/plugins/b.prx".to_string()]);
        assert!(evil_doc.serialize_checked().is_err());

        // Case-insensitive section merging + inline comment stripping
        let merged = PluginsIniDoc::parse(
            "[NPXS20001]\n/data/GoldHEN/plugins/a.prx ; inline comment\n[npxs20001]\n/data/GoldHEN/plugins/b.prx # hash comment\n",
        );
        assert_eq!(merged.sections.len(), 1);
        assert_eq!(merged.sections.get("NPXS20001").map(|v| v.len()), Some(2));
        assert_eq!(
            merged.is_plugin_enabled("NPXS20001", "/data/GoldHEN/plugins/a.prx"),
            Some(true)
        );
        assert_eq!(
            merged.is_plugin_enabled("npxs20001", "/data/GoldHEN/plugins/b.prx"),
            Some(true)
        );

        // GoldHenConfig injection rejection
        let mut cfg = GoldHenConfig::parse("[GoldHEN]\nFTPServer=1\n");
        let mut bad_updates = BTreeMap::new();
        bad_updates.insert("bad\n[evil]".to_string(), "1".to_string());
        assert!(cfg.apply_and_serialize_checked(&bad_updates).is_err());

        let mut bad_eq = BTreeMap::new();
        bad_eq.insert("a=b".to_string(), "1".to_string());
        assert!(cfg.apply_and_serialize_checked(&bad_eq).is_err());

        let mut bad_comment = BTreeMap::new();
        bad_comment.insert("#comment".to_string(), "1".to_string());
        assert!(cfg.apply_and_serialize_checked(&bad_comment).is_err());

        let mut bad_val = BTreeMap::new();
        bad_val.insert("fan_threshold".to_string(), "70\n[evil]\nFTPServer=0".to_string());
        assert!(cfg.apply_and_serialize_checked(&bad_val).is_err());

        // Unchecked apply_and_serialize safely strips invalid updates
        let safe_out = cfg.apply_and_serialize(&bad_val);
        assert!(!safe_out.contains("[evil]"));
    }

    #[test]
    fn remote_path_restricts_to_patches_and_cheats() {
        assert!(validate_goldhen_remote_path("/data/GoldHEN/patches/xml/CUSA07412.xml").is_ok());
        assert!(validate_goldhen_remote_path("/data/GoldHEN/cheats/json/CUSA00001.json").is_ok());
        assert!(validate_goldhen_remote_path("/data/GoldHEN/cheats/shn/CUSA00001.shn").is_ok());

        assert!(validate_goldhen_remote_path("/data/GoldHEN/config.ini").is_err());
        assert!(validate_goldhen_remote_path("/data/GoldHEN/plugins.ini").is_err());
        assert!(validate_goldhen_remote_path("/data/GoldHEN/plugins/evil.prx").is_err());
        assert!(validate_goldhen_remote_path("/data/GoldHEN/patches/xml/sub/CUSA07412.xml").is_err());
        assert!(validate_goldhen_remote_path("/data/GoldHEN/patches/xml/../evil.xml").is_err());
        assert!(validate_goldhen_remote_path("/data/GoldHEN/cheats/json/.hidden.json").is_err());
        assert!(validate_goldhen_remote_path("/data/GoldHEN/patches/xml/CUSA07412.json").is_err());
    }

    #[test]
    fn prx_magic_and_plugin_filename_validation() {
        let mut elf = vec![0u8; 32];
        elf[0..4].copy_from_slice(&[0x7F, b'E', b'L', b'F']);
        assert!(validate_prx_magic(&elf).is_ok());

        let mut orbis_self = vec![0u8; 32];
        orbis_self[0..4].copy_from_slice(&[0x4F, 0x15, 0x3D, 0x1D]);
        assert!(validate_prx_magic(&orbis_self).is_ok());

        let mut ps4_fs = vec![0u8; 32];
        ps4_fs[0..4].copy_from_slice(&[0x54, 0x14, 0xF5, 0xEE]);
        assert!(validate_prx_magic(&ps4_fs).is_ok());

        assert!(validate_prx_magic(b"NOT_AN_ELF_BINARY_AT_ALL").is_err());
        assert!(validate_prx_magic(&[0x7F, b'E', b'L', b'F']).is_err());

        assert!(validate_plugin_file_name("game_patch.prx").is_ok());
        assert!(validate_plugin_file_name("..").is_err());
        assert!(validate_plugin_file_name("../game_patch.prx").is_err());
        assert!(validate_plugin_file_name(".prx").is_err());
        assert!(validate_plugin_file_name("config.ini").is_err());
        assert!(validate_plugin_file_name("storm_bg_daemon.prx").is_err());
        assert!(validate_plugin_file_name("STORM_BG_DAEMON.PRX").is_err());
    }

    #[test]
    fn url_allowlists_reject_ports_encoded_slashes_and_userinfo() {
        assert!(!is_official_storm_daemon_url(
            "https://api.github.com:8443/repos/ReiKatari/STORM_PS4_PKG_INSTALLER/releases/latest"
        ));
        assert!(!is_official_storm_daemon_url(
            "https://api.github.com/repos/ReiKatari/STORM_PS4_PKG_INSTALLER%2f..%2fevil"
        ));
        assert!(!is_official_storm_daemon_url(
            "https://github.com/ReiKatari/STORM_PS4_PKG_INSTALLER/releases/download/%5cevil.prx"
        ));
        assert!(!is_official_storm_daemon_url(
            "https://github.com/ReiKatari/STORM_PS4_PKG_INSTALLER/releases/download/%252e%252e/evil.prx"
        ));
        assert!(!is_official_storm_daemon_url(
            "https://github.com/ReiKatari/STORM_PS4_PKG_INSTALLER/releases/download/v1@evil.com/a.prx"
        ));

        assert!(!is_official_goldhen_hub_url(
            "https://raw.githubusercontent.com:8443/GoldHEN/GoldHEN_Patch_Repository/main/a.xml"
        ));
        assert!(!is_official_goldhen_hub_url(
            "https://raw.githubusercontent.com/GoldHEN%2fattacker/repo/main/a.xml"
        ));
        assert!(!is_official_goldhen_hub_url(
            "https://raw.githubusercontent.com/GoldHEN/%5c/a.xml"
        ));
        assert!(!is_official_goldhen_hub_url(
            "https://raw.githubusercontent.com/GoldHEN/%252e%252e/a.xml"
        ));
        assert!(!is_official_goldhen_hub_url(
            "https://raw.githubusercontent.com/GoldHEN/a@evil.com/a.xml"
        ));
    }

    #[test]
    fn ps4_ip_validation_blocks_metadata_loopback_multicast_and_public() {
        use crate::services::ps4_client::validate_ps4_ip;

        assert!(validate_ps4_ip("192.168.1.10").is_ok());
        assert!(validate_ps4_ip("10.0.0.5").is_ok());
        assert!(validate_ps4_ip("172.16.5.4").is_ok());
        assert!(validate_ps4_ip("169.254.242.130").is_ok());
        assert!(validate_ps4_ip("100.64.1.2").is_ok());
        assert!(validate_ps4_ip("fe80::1").is_ok());
        assert!(validate_ps4_ip("fd00::1").is_ok());

        assert!(validate_ps4_ip("169.254.169.254").is_err());
        assert!(validate_ps4_ip("0.0.0.0").is_err());
        assert!(validate_ps4_ip("::").is_err());
        assert!(validate_ps4_ip("127.0.0.1").is_err());
        assert!(validate_ps4_ip("::1").is_err());
        assert!(validate_ps4_ip("::ffff:127.0.0.1").is_err());
        assert!(validate_ps4_ip("224.0.0.1").is_err());
        assert!(validate_ps4_ip("ff02::1").is_err());
        assert!(validate_ps4_ip("8.8.8.8").is_err());
        assert!(validate_ps4_ip("1.1.1.1").is_err());
    }
}
