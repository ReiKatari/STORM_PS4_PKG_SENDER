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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StormTorrentStateSummary {
    pub online: bool,
    pub version: String,
    pub total_dl_bps: u64,
    pub total_up_bps: u64,
    pub dht_nodes: u64,
    pub torrents: Vec<StormTorrentItem>,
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

pub async fn storm_torrent_state(base_url: &str, user: &str, pass: &str, pin: &str) -> Result<StormTorrentStateSummary> {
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

    let mut torrents = Vec::new();
    if let Some(arr) = v.get("torrents").and_then(|x| x.as_array()) {
        for t in arr {
            let tags: Vec<String> = t
                .get("tags")
                .and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
                .unwrap_or_default();
            let raw_prog = t.get("progress").and_then(|x| x.as_f64()).unwrap_or(0.0);
            let progress = if raw_prog <= 1.0 && raw_prog > 0.0 { raw_prog * 100.0 } else { raw_prog };
            torrents.push(StormTorrentItem {
                hash: t.get("hash").or_else(|| t.get("info_hash")).and_then(|x| x.as_str()).unwrap_or("").to_string(),
                name: t.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                state: t.get("state").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                progress,
                size_bytes: t.get("size_bytes").or_else(|| t.get("total_size")).or_else(|| t.get("size")).and_then(|x| x.as_u64()).unwrap_or(0),
                downloaded_bytes: t.get("downloaded_bytes").or_else(|| t.get("downloaded")).or_else(|| t.get("completed")).and_then(|x| x.as_u64()).unwrap_or(0),
                dl_speed: t.get("dl_speed").or_else(|| t.get("dlspeed")).or_else(|| t.get("download_speed_bps")).and_then(|x| x.as_u64()).unwrap_or(0),
                up_speed: t.get("up_speed").or_else(|| t.get("upspeed")).or_else(|| t.get("upload_speed_bps")).and_then(|x| x.as_u64()).unwrap_or(0),
                eta: t.get("eta").and_then(|x| x.as_i64()).unwrap_or(-1),
                peers: t.get("peers").or_else(|| t.get("num_leechs")).and_then(|x| x.as_u64()).unwrap_or(0),
                seeds: t.get("seeds").or_else(|| t.get("num_seeds")).and_then(|x| x.as_u64()).unwrap_or(0),
                category: t.get("category").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                tags,
                save_path: t.get("save_path").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                content_path: t.get("content_path").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            });
        }
    }
    Ok(StormTorrentStateSummary {
        online: true,
        version,
        total_dl_bps,
        total_up_bps,
        dht_nodes,
        torrents,
    })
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

    if let Some(raw_bytes) = torrent_bytes {
        let boundary = "----StormBoundary7f9a";
        let mut mp_body: Vec<u8> = Vec::with_capacity(raw_bytes.len() + 512);
        let push_field = |buf: &mut Vec<u8>, name: &str, value: &str| {
            buf.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes());
        };
        push_field(&mut mp_body, "category", cat);
        push_field(&mut mp_body, "tags", &tags.join(","));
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
        "tags": tags,
        "paused": false,
    });
    let resp = client.post(format!("{base}/api/storm/add")).json(&body).send().await?;
    if resp.status().is_success() {
        return Ok(());
    }
    // Fallback to qBittorrent-compatible v2 endpoint hosted by STORM TORRENT
    let mut form = vec![("urls", source_url_or_magnet.trim()), ("category", cat)];
    let tag_joined = tags.join(",");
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

pub fn storm_torrent_find_installable_files(save_path: &str, content_path: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let root = if !content_path.trim().is_empty() && Path::new(content_path).exists() {
        PathBuf::from(content_path)
    } else if !save_path.trim().is_empty() && Path::new(save_path).exists() {
        PathBuf::from(save_path)
    } else {
        return out;
    };
    if root.is_file() {
        let ext = root.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if matches!(ext.as_str(), "pkg" | "zip" | "7z" | "rar" | "001") {
            out.push(root);
        }
        return out;
    }
    for entry in walkdir::WalkDir::new(&root).max_depth(5).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() { continue; }
        let ext = entry.path().extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if matches!(ext.as_str(), "pkg" | "zip" | "7z" | "rar" | "001") {
            out.push(entry.path().to_path_buf());
        }
    }
    out
}

pub fn storm_torrent_launch_or_focus() -> Result<String> {
    #[cfg(target_os = "windows")]
    {
        let candidates = [
            r"C:\Program Files\STORM TORRENT\STORM TORRENT.exe".to_string(),
            std::env::var_os("LOCALAPPDATA")
                .map(|p| PathBuf::from(p).join("Programs").join("STORM TORRENT").join("STORM TORRENT.exe").to_string_lossy().to_string())
                .unwrap_or_default(),
            r"F:\STORM TORRENT\target\release\storm_torrent.exe".to_string(),
        ];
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
    let _ = client.post(format!("{base}/api/v2/auth/login"))
        .form(&[("username", user), ("password", pass)])
        .send().await?;
    let resp = client.get(format!("{base}/api/v2/torrents/info")).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("qBittorrent HTTP {}", resp.status()));
    }
    Ok(resp.json::<Vec<Value>>().await.unwrap_or_default())
}

pub async fn qbit_add_torrent(base_url: &str, user: &str, pass: &str, source: &str, save_path: &str, auto_install: bool) -> Result<()> {
    let client = reqwest::Client::builder().cookie_store(true).timeout(Duration::from_secs(8)).build()?;
    let base = base_url.trim_end_matches('/');
    let _ = client.post(format!("{base}/api/v2/auth/login"))
        .form(&[("username", user), ("password", pass)])
        .send().await?;
    let tags = if auto_install { "storm-pkg,storm-auto-install" } else { "storm-pkg" };
    let mut form = vec![("urls", source), ("tags", tags)];
    if !save_path.is_empty() { form.push(("savepath", save_path)); }
    let resp = client.post(format!("{base}/api/v2/torrents/add")).form(&form).send().await?;
    let txt = resp.text().await.unwrap_or_default();
    if txt.to_ascii_lowercase().contains("fails") {
        return Err(anyhow!("qBittorrent rejected torrent: {txt}"));
    }
    Ok(())
}

pub fn translate_nas_path(source_path: &str, remote_prefix: &str, local_prefix: &str) -> String {
    if remote_prefix.is_empty() || local_prefix.is_empty() { return source_path.to_string(); }
    let norm_s = source_path.replace('\\', "/");
    let norm_r = remote_prefix.replace('\\', "/").trim_end_matches('/').to_string();
    if norm_s.to_lowercase().starts_with(&(norm_r.to_lowercase() + "/")) {
        let rel = &norm_s[norm_r.len() + 1..];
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
    on_progress: impl Fn(u64, u64, u64, String) + Send + Sync + 'static,
) -> Result<Vec<PathBuf>> {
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
    loop {
        tokio::time::sleep(Duration::from_millis(600)).await;
        let st = handle_c.stats();
        let done = st.progress_bytes;
        let total = st.total_bytes;
        let speed = st
            .live
            .as_ref()
            .map(|l| (l.download_speed.mbps * 125_000.0) as u64)
            .unwrap_or(0);
        let state = if st.finished { "done" } else { "downloading" }.to_string();
        on_progress(done, total, speed, state);
        if st.finished {
            break;
        }
    }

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
    _on_progress: impl Fn(u64, u64, u64, String) + Send + Sync + 'static,
) -> Result<Vec<PathBuf>> {
    Err(anyhow!("Built-in BitTorrent downloads run on Windows desktop. Configure STORM TORRENT, qBittorrent Web UI, or direct HTTP cloud downloads on Android."))
}
