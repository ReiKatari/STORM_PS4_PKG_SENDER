//! Built-in BitTorrent engine (librqbit on Windows) + native STORM TORRENT API client
//! + preserved qBittorrent Web API v2 & Torznab XML clients.
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{anyhow, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TorznabItem {
    pub title: String,
    pub size_bytes: u64,
    pub size_gb: f64,
    pub seeds: u32,
    pub peers: u32,
    pub download_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveTorrentInfo {
    pub id: String,
    pub name: String,
    pub progress: f32,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_bps: u64,
    pub state: String,
    pub output_dir: String,
    pub engine: String, // "builtin", "storm_torrent", or "qbittorrent"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StormTorrentProbe {
    pub online: bool,
    pub app: String,
    pub version: String,
    pub host_name: String,
    pub lan_ip: String,
    pub web_port: u16,
    pub auth_required: bool,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StormTorrentItem {
    pub hash: String,
    pub name: String,
    pub state: String,
    pub progress: f64,
    pub size_bytes: u64,
    pub downloaded_bytes: u64,
    pub dl_speed: u64,
    pub up_speed: u64,
    pub eta: i64,
    pub peers: u64,
    pub seeds: u64,
    pub category: String,
    pub tags: Vec<String>,
    pub save_path: String,
    pub content_path: String,
    #[serde(default)]
    pub is_ps4: bool,
    #[serde(default)]
    pub completed_on: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StormTorrentStateSummary {
    pub online: bool,
    pub version: String,
    pub total_dl_bps: u64,
    pub total_up_bps: u64,
    pub dht_nodes: u64,
    #[serde(default)]
    pub ps4_count: usize,
    #[serde(default)]
    pub total_count: usize,
    pub torrents: Vec<StormTorrentItem>,
}

/// Strict PS4 / PS4 Pro isolation check for shared STORM TORRENT instances.
/// Rejects RetroAchievements, MAME, No-Intro, Redump, TeknoParrot, Switch, PS3, etc.
pub fn is_ps4_torrent(name: &str, category: &str, tags: &[String], files: &[String]) -> bool {
    let cat_low = category.trim().to_ascii_lowercase();
    let tags_low: Vec<String> = tags.iter().map(|t| t.trim().to_ascii_lowercase()).collect();

    if cat_low == "ps4"
        || cat_low == "ps4 pro"
        || cat_low == "ps4_pro"
        || cat_low == "ps4-pro"
        || cat_low == "fpkg"
        || cat_low.contains("ps4")
    {
        return true;
    }
    if tags_low
        .iter()
        .any(|t| matches!(t.as_str(), "storm-ps4" | "ps4" | "ps4-pro" | "ps4 pro"))
    {
        return true;
    }

    let hay_name = name.to_ascii_lowercase();
    let hay_files = files.join(" ").to_ascii_lowercase();
    let hay_all = format!("{hay_name} {hay_files}");

    let ps4_re = {
        static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        RE.get_or_init(|| {
            Regex::new(r"(?i)\b(?:CUSA\d{5}|PS4(?:\s*PRO)?|FPKG|ORBIS|PlayStation\s*4)\b").unwrap()
        })
    };
    let ps3_tid_re = {
        static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        RE.get_or_init(|| {
            Regex::new(r"(?i)\b(?:BLES|BLUS|BCES|BCUS|NPUB|NPEB|NPEA|NPJA|BLJM)\d{5}\b").unwrap()
        })
    };
    let has_ps4_marker = ps4_re.is_match(&hay_all);
    let has_ps3_tid = ps3_tid_re.is_match(&hay_all);

    let excl_cats_tags = [
        "mame", "no-intro", "redump", "retroachievements", "t-en collection",
        "teknoparrot", "minerva", "switch", "nintendo", "ps1", "psx", "ps2",
        "ps3", "ps5", "psp", "psvita", "xbox", "wii", "3ds", "nds", "gba",
        "snes", "nes", "sega", "pc",
    ];
    let has_non_ps4_cat = excl_cats_tags
        .iter()
        .any(|kw| cat_low.contains(kw) || tags_low.iter().any(|t| t.contains(kw)));

    let excl_exts = [
        ".nsp", ".xci", ".nsz", ".cia", ".3ds", ".wbfs", ".rvz", ".vpk",
        ".xbe", ".xex", ".chd", ".gdi", ".cdi", ".cue", ".nds", ".gba",
        ".smc", ".sfc",
    ];
    let has_non_ps4_ext = excl_exts.iter().any(|ext| hay_all.contains(ext));

    let has_non_ps4_marker = has_non_ps4_cat || has_non_ps4_ext || has_ps3_tid;

    // Explicit PS4 marker wins unless clearly non-PS4 container/PS3 package
    if has_ps4_marker && !has_non_ps4_ext && !has_ps3_tid {
        return true;
    }
    if has_non_ps4_marker {
        return false;
    }
    let has_pkg_file = files.iter().any(|f| f.trim().to_ascii_lowercase().ends_with(".pkg"));
    if has_pkg_file && !has_ps3_tid {
        return true;
    }
    false
}

fn norm_base(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        "http://127.0.0.1:18090".to_string()
    } else {
        trimmed.to_string()
    }
}

async fn storm_torrent_auth_client(base_url: &str, user: &str, pass: &str, pin: &str, timeout_secs: u64) -> Result<reqwest::Client> {
    let mut headers = reqwest::header::HeaderMap::new();
    if !pin.trim().is_empty() {
        headers.insert("x-storm-pin", pin.trim().parse()?);
    }
    let client = reqwest::Client::builder()
        .cookie_store(true)
        .default_headers(headers)
        .timeout(Duration::from_secs(timeout_secs))
        .build()?;
    if !pass.trim().is_empty() {
        let base = norm_base(base_url);
        let _ = client
            .post(format!("{base}/api/v2/auth/login"))
            .form(&[("username", user.trim()), ("password", pass)])
            .send()
            .await;
    }
    Ok(client)
}

pub async fn storm_torrent_probe(base_url: &str, user: &str, pass: &str, pin: &str) -> StormTorrentProbe {
    let base = norm_base(base_url);
    let offline = StormTorrentProbe {
        online: false,
        app: "STORM TORRENT".into(),
        version: String::new(),
        host_name: String::new(),
        lan_ip: String::new(),
        web_port: 18090,
        auth_required: false,
        url: base.clone(),
    };
    let Ok(client) = storm_torrent_auth_client(&base, user, pass, pin, 3).await else {
        return offline;
    };
    let Ok(resp) = client.get(format!("{base}/api/storm/info")).send().await else {
        return offline;
    };
    if !resp.status().is_success() {
        return offline;
    }
    let Ok(v) = resp.json::<Value>().await else {
        return offline;
    };
    StormTorrentProbe {
        online: true,
        app: v.get("app").and_then(|x| x.as_str()).unwrap_or("STORM TORRENT").to_string(),
        version: v.get("version").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        host_name: v.get("host_name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        lan_ip: v.get("lan_ip").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        web_port: v.get("web_port").and_then(|x| x.as_u64()).unwrap_or(18090) as u16,
        auth_required: v.get("auth_required").and_then(|x| x.as_bool()).unwrap_or(false),
        url: base,
    }
}

pub async fn storm_torrent_state(
    base_url: &str,
    user: &str,
    pass: &str,
    pin: &str,
    ps4_only: bool,
) -> Result<StormTorrentStateSummary> {
    let base = norm_base(base_url);
    let client = storm_torrent_auth_client(&base, user, pass, pin, 5).await?;
    let resp = client.get(format!("{base}/api/storm/state")).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("STORM TORRENT HTTP {}", resp.status()));
    }
    let v: Value = resp.json().await?;
    let version = v.get("version").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let total_dl_bps = v.get("total_dl_bps").and_then(|x| x.as_u64()).unwrap_or(0);
    let total_up_bps = v.get("total_up_bps").and_then(|x| x.as_u64()).unwrap_or(0);
    let dht_nodes = v.get("dht_nodes").and_then(|x| x.as_u64()).unwrap_or(0);

    let mut all_torrents = Vec::new();
    if let Some(arr) = v.get("torrents").and_then(|x| x.as_array()) {
        for t in arr {
            let name = t.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let category = t.get("category").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let tags: Vec<String> = t
                .get("tags")
                .and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
                .unwrap_or_default();
            let raw_prog = t.get("progress").and_then(|x| x.as_f64()).unwrap_or(0.0);
            let progress = if raw_prog <= 1.0 && raw_prog > 0.0 { raw_prog * 100.0 } else { raw_prog };
            let is_ps4 = is_ps4_torrent(&name, &category, &tags, &[]);
            all_torrents.push(StormTorrentItem {
                hash: t.get("hash").or_else(|| t.get("info_hash")).and_then(|x| x.as_str()).unwrap_or("").to_string(),
                name,
                state: t.get("state").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                progress,
                size_bytes: t.get("size_bytes").or_else(|| t.get("total_size")).or_else(|| t.get("size")).and_then(|x| x.as_u64()).unwrap_or(0),
                downloaded_bytes: t.get("downloaded_bytes").or_else(|| t.get("downloaded")).or_else(|| t.get("completed")).and_then(|x| x.as_u64()).unwrap_or(0),
                dl_speed: t.get("dl_speed_bps").or_else(|| t.get("dl_speed")).or_else(|| t.get("dlspeed")).or_else(|| t.get("download_speed_bps")).and_then(|x| x.as_u64()).unwrap_or(0),
                up_speed: t.get("up_speed_bps").or_else(|| t.get("up_speed")).or_else(|| t.get("upspeed")).or_else(|| t.get("upload_speed_bps")).and_then(|x| x.as_u64()).unwrap_or(0),
                eta: t.get("eta_secs").or_else(|| t.get("eta")).and_then(|x| x.as_i64()).unwrap_or(-1),
                peers: t.get("peers_total").or_else(|| t.get("peers_connected")).or_else(|| t.get("peers")).or_else(|| t.get("num_leechs")).and_then(|x| x.as_u64()).unwrap_or(0),
                seeds: t.get("seeds_total").or_else(|| t.get("seeds_connected")).or_else(|| t.get("seeds")).or_else(|| t.get("num_seeds")).and_then(|x| x.as_u64()).unwrap_or(0),
                category,
                tags,
                save_path: t.get("save_path").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                content_path: t.get("content_path").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                is_ps4,
                completed_on: t.get("completed_on").and_then(|x| x.as_i64()).unwrap_or(0),
            });
        }
    }
    let total_count = all_torrents.len();
    let ps4_count = all_torrents.iter().filter(|x| x.is_ps4).count();
    let torrents = if ps4_only {
        all_torrents.into_iter().filter(|x| x.is_ps4).collect()
    } else {
        all_torrents
    };
    Ok(StormTorrentStateSummary {
        online: true,
        version,
        total_dl_bps,
        total_up_bps,
        dht_nodes,
        ps4_count,
        total_count,
        torrents,
    })
}

pub async fn storm_torrent_get_files(
    base_url: &str,
    user: &str,
    pass: &str,
    pin: &str,
    hash: &str,
) -> Result<Vec<String>> {
    if hash.trim().is_empty() {
        return Ok(Vec::new());
    }
    let base = norm_base(base_url);
    let client = storm_torrent_auth_client(&base, user, pass, pin, 5).await?;
    let resp = client
        .get(format!("{base}/api/storm/detail/{}", hash.trim()))
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("STORM TORRENT detail HTTP {}", resp.status()));
    }
    let v: Value = resp.json().await?;
    let mut out = Vec::new();
    if let Some(files) = v.get("files").and_then(|x| x.as_array()) {
        for f in files {
            let included = f.get("included").and_then(|x| x.as_bool()).unwrap_or(true);
            if !included {
                continue;
            }
            let rel = f
                .get("relative_path")
                .and_then(|x| x.as_str())
                .filter(|s| !s.trim().is_empty())
                .or_else(|| f.get("name").and_then(|x| x.as_str()))
                .unwrap_or("");
            if !rel.trim().is_empty() {
                out.push(rel.trim().to_string());
            }
        }
    }
    Ok(out)
}

pub async fn storm_torrent_add(
    base_url: &str,
    user: &str,
    pass: &str,
    pin: &str,
    source_url_or_magnet: &str,
    torrent_bytes: Option<Vec<u8>>,
    save_path: &str,
    category: &str,
    tags: &[&str],
) -> Result<()> {
    let base = norm_base(base_url);
    let client = storm_torrent_auth_client(&base, user, pass, pin, 10).await?;
    let cat = if category.trim().is_empty() { "PS4" } else { category.trim() };
    let default_tags: &[&str] = &["storm-ps4", "ps4", "ps4-pro"];
    let effective_tags: &[&str] = if tags.is_empty() { default_tags } else { tags };

    if let Some(raw_bytes) = torrent_bytes {
        let boundary = "----StormBoundary7f9a";
        let mut mp_body: Vec<u8> = Vec::with_capacity(raw_bytes.len() + 512);
        let push_field = |buf: &mut Vec<u8>, name: &str, value: &str| {
            buf.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes());
        };
        push_field(&mut mp_body, "category", cat);
        push_field(&mut mp_body, "tags", &effective_tags.join(","));
        if !save_path.trim().is_empty() {
            push_field(&mut mp_body, "save_path", save_path.trim());
        }
        mp_body.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"torrent\"; filename=\"ps4_release.torrent\"\r\nContent-Type: application/x-bittorrent\r\n\r\n").as_bytes(),
        );
        mp_body.extend_from_slice(&raw_bytes);
        mp_body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let resp = client
            .post(format!("{base}/api/storm/add"))
            .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
            .body(mp_body)
            .send()
            .await?;
        if resp.status().is_success() {
            return Ok(());
        }
    }

    let body = json!({
        "urls": [source_url_or_magnet.trim()],
        "save_path": save_path.trim(),
        "category": cat,
        "tags": effective_tags,
        "paused": false,
    });
    let resp = client.post(format!("{base}/api/storm/add")).json(&body).send().await?;
    if resp.status().is_success() {
        return Ok(());
    }
    // Fallback to qBittorrent-compatible v2 endpoint hosted by STORM TORRENT
    let mut form = vec![("urls", source_url_or_magnet.trim()), ("category", cat)];
    let tag_joined = effective_tags.join(",");
    if !tag_joined.is_empty() {
        form.push(("tags", &tag_joined));
    }
    if !save_path.trim().is_empty() {
        form.push(("savepath", save_path.trim()));
    }
    let resp2 = client.post(format!("{base}/api/v2/torrents/add")).form(&form).send().await?;
    if !resp2.status().is_success() {
        return Err(anyhow!("STORM TORRENT add failed: HTTP {}", resp2.status()));
    }
    let txt = resp2.text().await.unwrap_or_default();
    if txt.to_ascii_lowercase().contains("fails") {
        return Err(anyhow!("STORM TORRENT rejected torrent: {txt}"));
    }
    Ok(())
}

pub async fn storm_torrent_action(
    base_url: &str,
    user: &str,
    pass: &str,
    pin: &str,
    action: &str,
    hashes: &[String],
    delete_files: bool,
) -> Result<()> {
    let base = norm_base(base_url);
    let client = storm_torrent_auth_client(&base, user, pass, pin, 8).await?;
    let body = json!({
        "action": action,
        "hashes": hashes,
        "delete_files": delete_files,
    });
    let resp = client.post(format!("{base}/api/storm/action")).json(&body).send().await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let txt = resp.text().await.unwrap_or_default();
        return Err(anyhow!("STORM TORRENT action failed ({status}): {txt}"));
    }
    Ok(())
}

fn is_installable_or_archive_ext(path: &Path) -> bool {
    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
    if matches!(fname.rsplit('.').next(), Some("pkg" | "zip" | "7z" | "rar" | "tar" | "zst" | "gz" | "bz2" | "xz" | "lz4")) {
        return true;
    }
    let fb = fname.as_bytes();
    if fb.len() >= 4 && fb[fb.len() - 4] == b'.' && fb[fb.len() - 3..].iter().all(|b| b.is_ascii_digit()) {
        return true;
    }
    false
}

/// Strictly resolves files belonging ONLY to a single STORM TORRENT entry.
/// Never walks the shared root `save_path` folder directly!
pub fn storm_torrent_resolve_torrent_files(
    save_path: &str,
    torrent_name: &str,
    content_path: &str,
    detail_rel_paths: &[String],
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let sp = Path::new(save_path.trim());

    // Priority 1: exact file list reported by /api/storm/detail/{hash}
    if !detail_rel_paths.is_empty() && !save_path.trim().is_empty() {
        for rel in detail_rel_paths {
            let clean_rel = rel.trim().trim_start_matches(['/', '\\']).replace('/', std::path::MAIN_SEPARATOR_STR);
            if clean_rel.is_empty() || clean_rel.contains("..") {
                continue;
            }
            let c1 = sp.join(&clean_rel);
            let c2 = if !torrent_name.trim().is_empty() {
                sp.join(torrent_name.trim()).join(&clean_rel)
            } else {
                PathBuf::new()
            };
            let hit = if c1.is_file() {
                Some(c1)
            } else if !torrent_name.trim().is_empty() && c2.is_file() {
                Some(c2)
            } else {
                None
            };
            if let Some(p) = hit {
                if is_installable_or_archive_ext(&p) && !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        return out;
    }

    // Priority 2: scoped content_path (only when distinct from shared root save_path) or save_path/torrent_name
    let sp_norm = save_path.trim().trim_end_matches(['/', '\\']).to_ascii_lowercase();
    let cp_norm = content_path.trim().trim_end_matches(['/', '\\']).to_ascii_lowercase();
    let scoped = if !content_path.trim().is_empty() && cp_norm != sp_norm && Path::new(content_path.trim()).exists() {
        PathBuf::from(content_path.trim())
    } else if !save_path.trim().is_empty() && !torrent_name.trim().is_empty() {
        let p = sp.join(torrent_name.trim());
        if p.exists() { p } else { return out; }
    } else {
        return out;
    };

    if scoped.is_file() {
        if is_installable_or_archive_ext(&scoped) {
            out.push(scoped);
        }
        return out;
    }
    for entry in walkdir::WalkDir::new(&scoped).max_depth(5).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() { continue; }
        let p = entry.path();
        if is_installable_or_archive_ext(p) {
            out.push(p.to_path_buf());
        }
    }
    out
}

pub fn storm_torrent_find_installable_files(save_path: &str, content_path: &str) -> Vec<PathBuf> {
    storm_torrent_resolve_torrent_files(save_path, "", content_path, &[])
}

pub fn storm_torrent_launch_or_focus() -> Result<String> {
    #[cfg(target_os = "windows")]
    {
        let mut candidates = Vec::new();
        if let Ok(env_exe) = std::env::var("STORM_TORRENT_EXE") {
            if !env_exe.trim().is_empty() {
                candidates.push(env_exe);
            }
        }
        candidates.push(r"C:\Program Files\STORM TORRENT\STORM TORRENT.exe".to_string());
        if let Some(p) = std::env::var_os("LOCALAPPDATA") {
            candidates.push(
                PathBuf::from(p)
                    .join("Programs")
                    .join("STORM TORRENT")
                    .join("STORM TORRENT.exe")
                    .to_string_lossy()
                    .to_string(),
            );
        }
        for c in candidates {
            if !c.is_empty() && Path::new(&c).is_file() {
                let mut cmd = std::process::Command::new(&c);
                cmd.spawn()?;
                return Ok(c);
            }
        }
    }
    Err(anyhow!("STORM TORRENT executable not found"))
}

pub async fn qbit_list_torrents(base_url: &str, user: &str, pass: &str) -> Result<Vec<Value>> {
    if base_url.trim().is_empty() { return Ok(Vec::new()); }
    let client = reqwest::Client::builder()
        .cookie_store(true)
        .timeout(Duration::from_secs(6))
        .build()?;
    let base = base_url.trim_end_matches('/');
    if !user.trim().is_empty() || !pass.is_empty() {
        let auth = client.post(format!("{base}/api/v2/auth/login"))
            .form(&[("username", user), ("password", pass)])
            .send().await?;
        let st = auth.status();
        let body = auth.text().await.unwrap_or_default();
        if !st.is_success() || body.to_ascii_lowercase().contains("fails") {
            return Err(anyhow!("qBittorrent authentication failed ({st}): {body}"));
        }
    }
    let resp = client.get(format!("{base}/api/v2/torrents/info")).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("qBittorrent HTTP {}", resp.status()));
    }
    Ok(resp.json::<Vec<Value>>().await.unwrap_or_default())
}

pub async fn qbit_add_torrent(base_url: &str, user: &str, pass: &str, source: &str, save_path: &str, auto_install: bool) -> Result<()> {
    qbit_add_torrent_with_bytes(base_url, user, pass, source, None, save_path, auto_install).await
}

pub async fn qbit_add_torrent_with_bytes(
    base_url: &str,
    user: &str,
    pass: &str,
    source: &str,
    torrent_bytes: Option<&[u8]>,
    save_path: &str,
    auto_install: bool,
) -> Result<()> {
    if base_url.trim().is_empty() {
        return Err(anyhow!("qBittorrent Web UI URL is not configured"));
    }
    let client = reqwest::Client::builder().cookie_store(true).timeout(Duration::from_secs(10)).build()?;
    let base = base_url.trim_end_matches('/');
    if !user.trim().is_empty() || !pass.is_empty() {
        let auth = client.post(format!("{base}/api/v2/auth/login"))
            .form(&[("username", user), ("password", pass)])
            .send().await?;
        let st = auth.status();
        let body = auth.text().await.unwrap_or_default();
        if !st.is_success() || body.to_ascii_lowercase().contains("fails") {
            return Err(anyhow!("qBittorrent authentication failed ({st}): {body}"));
        }
    }
    let tags = if auto_install { "storm-ps4,storm-pkg,storm-auto-install" } else { "storm-ps4,storm-pkg" };
    let resp = if let Some(raw) = torrent_bytes {
        let boundary = format!("----StormQbitBoundary{:08x}", rand::random::<u32>());
        let mut body: Vec<u8> = Vec::with_capacity(raw.len() + 512);
        let push_field = |buf: &mut Vec<u8>, name: &str, val: &str| {
            buf.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{val}\r\n").as_bytes());
        };
        push_field(&mut body, "category", "PS4");
        push_field(&mut body, "tags", tags);
        if !save_path.is_empty() {
            push_field(&mut body, "savepath", save_path);
        }
        body.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"torrents\"; filename=\"storm_ps4.torrent\"\r\nContent-Type: application/x-bittorrent\r\n\r\n").as_bytes(),
        );
        body.extend_from_slice(raw);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        client
            .post(format!("{base}/api/v2/torrents/add"))
            .header(reqwest::header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
            .body(body)
            .send()
            .await?
    } else {
        let mut form = vec![("urls", source), ("category", "PS4"), ("tags", tags)];
        if !save_path.is_empty() { form.push(("savepath", save_path)); }
        client.post(format!("{base}/api/v2/torrents/add")).form(&form).send().await?
    };
    let status = resp.status();
    let txt = resp.text().await.unwrap_or_default();
    if !status.is_success() || txt.to_ascii_lowercase().contains("fails") {
        return Err(anyhow!("qBittorrent rejected torrent ({status}): {txt}"));
    }
    Ok(())
}

pub fn translate_nas_path(source_path: &str, remote_prefix: &str, local_prefix: &str) -> String {
    if remote_prefix.is_empty() || local_prefix.is_empty() { return source_path.to_string(); }
    let norm_s = source_path.replace('\\', "/");
    let norm_r = remote_prefix.replace('\\', "/").trim_end_matches('/').to_string();
    let prefix_ascii = format!("{}/", norm_r.to_ascii_lowercase());
    let s_ascii = norm_s.to_ascii_lowercase();
    let cut = norm_r.len() + 1;
    if s_ascii.starts_with(&prefix_ascii) && norm_s.is_char_boundary(cut) {
        let rel = &norm_s[cut..];
        return PathBuf::from(local_prefix).join(rel).to_string_lossy().to_string();
    }
    source_path.to_string()
}

pub async fn torznab_search(base_url: &str, api_key: &str, query: &str) -> Result<Vec<TorznabItem>> {
    if base_url.trim().is_empty() { return Ok(Vec::new()); }
    let client = reqwest::Client::builder().timeout(Duration::from_secs(8)).build()?;
    let resp = client
        .get(base_url.trim())
        .query(&[("t", "search"), ("q", query), ("apikey", api_key.trim())])
        .send()
        .await?;
    let xml = resp.text().await?;
    let item_re = Regex::new(r"(?s)<item>(.*?)</item>")?;
    let title_re = Regex::new(r"(?s)<title>(.*?)</title>")?;
    let size_re = Regex::new(r"<size>(\d+)</size>")?;
    let enc_re = Regex::new(r#"<enclosure[^>]+url="([^"]+)""#)?;
    let link_re = Regex::new(r"(?s)<link>(.*?)</link>")?;
    let seed_re = Regex::new(r#"name="seeders"\s+value="(\d+)""#)?;
    let peer_re = Regex::new(r#"name="peers"\s+value="(\d+)""#)?;

    let mut out = Vec::new();
    for cap in item_re.captures_iter(&xml) {
        let blk = &cap[1];
        let title = title_re.captures(blk).map(|c| c[1].replace("<![CDATA[", "").replace("]]>", "").trim().to_string()).unwrap_or_default();
        let size_bytes: u64 = size_re.captures(blk).and_then(|c| c[1].parse().ok()).unwrap_or(0);
        let download_url = enc_re.captures(blk).or_else(|| link_re.captures(blk)).map(|c| c[1].replace("&amp;", "&")).unwrap_or_default();
        let seeds: u32 = seed_re.captures(blk).and_then(|c| c[1].parse().ok()).unwrap_or(0);
        let peers: u32 = peer_re.captures(blk).and_then(|c| c[1].parse().ok()).unwrap_or(0);
        if !title.is_empty() && !download_url.is_empty() {
            out.push(TorznabItem {
                title,
                size_bytes,
                size_gb: ((size_bytes as f64 / 1073741824.0) * 100.0).round() / 100.0,
                seeds,
                peers,
                download_url,
            });
        }
    }
    Ok(out)
}

#[cfg(target_os = "windows")]
pub async fn download_builtin_torrent(
    source_url_or_magnet: &str,
    torrent_bytes: Option<Vec<u8>>,
    dest_dir: &Path,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pause: std::sync::Arc<std::sync::atomic::AtomicBool>,
    on_progress: impl Fn(u64, u64, u64, String) + Send + Sync + 'static,
) -> Result<Vec<PathBuf>> {
    use std::sync::atomic::Ordering;
    use std::sync::Arc;
    tokio::fs::create_dir_all(dest_dir).await?;
    let opts = librqbit::SessionOptions {
        persistence: None,
        fastresume: false,
        ..Default::default()
    };
    let session = librqbit::Session::new_with_opts(dest_dir.to_path_buf(), opts).await?;
    let req = if let Some(raw) = torrent_bytes {
        librqbit::AddTorrent::from_bytes(raw)
    } else {
        librqbit::AddTorrent::from_url(source_url_or_magnet)
    };
    let handle = session
        .add_torrent(req, Some(librqbit::AddTorrentOptions { overwrite: true, ..Default::default() }))
        .await?
        .into_handle()
        .ok_or_else(|| anyhow!("Failed to start BitTorrent handle"))?;

    let handle_c = Arc::clone(&handle);
    let mut was_paused = false;
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = session.stop().await;
            return Err(anyhow!("Cancelled"));
        }
        let want_pause = pause.load(Ordering::Relaxed);
        if want_pause && !was_paused {
            let _ = session.pause(&handle_c).await;
            was_paused = true;
        } else if !want_pause && was_paused {
            let _ = session.unpause(&handle_c).await;
            was_paused = false;
        }
        tokio::time::sleep(Duration::from_millis(450)).await;
        if cancel.load(Ordering::Relaxed) {
            let _ = session.stop().await;
            return Err(anyhow!("Cancelled"));
        }
        let st = handle_c.stats();
        let done = st.progress_bytes;
        let total = st.total_bytes;
        let speed = if was_paused {
            0
        } else {
            st.live
                .as_ref()
                .map(|l| (l.download_speed.mbps * 125_000.0) as u64)
                .unwrap_or(0)
        };
        let state = if st.finished {
            "done"
        } else if was_paused {
            "paused"
        } else {
            "downloading"
        }
        .to_string();
        on_progress(done, total, speed, state);
        if st.finished {
            break;
        }
    }
    let _ = session.stop().await;

    let mut files = Vec::new();
    for entry in walkdir::WalkDir::new(dest_dir).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            files.push(entry.path().to_path_buf());
        }
    }
    Ok(files)
}

#[cfg(not(target_os = "windows"))]
pub async fn download_builtin_torrent(
    _source_url_or_magnet: &str,
    _torrent_bytes: Option<Vec<u8>>,
    _dest_dir: &Path,
    _cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    _pause: std::sync::Arc<std::sync::atomic::AtomicBool>,
    _on_progress: impl Fn(u64, u64, u64, String) + Send + Sync + 'static,
) -> Result<Vec<PathBuf>> {
    Err(anyhow!("Built-in BitTorrent downloads run on Windows desktop. Configure STORM TORRENT, qBittorrent Web UI, or direct HTTP cloud downloads on Android."))
}
