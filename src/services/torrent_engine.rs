//! Built-in BitTorrent engine (librqbit on Windows) + preserved qBittorrent Web API v2 & Torznab XML clients.
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{anyhow, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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
    pub engine: String, // "builtin" or "qbittorrent"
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
    Err(anyhow!("Built-in BitTorrent downloads run on Windows desktop. Configure qBittorrent Web UI or use direct HTTP cloud downloads on Android."))
}
