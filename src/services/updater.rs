//! Silent background auto-updater reading current version dynamically from Cargo metadata.
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{anyhow, Result};
use futures_util::StreamExt;
use serde_json::Value;
use tokio::io::AsyncWriteExt;

use crate::models::{APP_VERSION, GITHUB_REPO, UpdateInfo};

pub fn compare_versions(a: &str, b: &str) -> i32 {
    fn clean(s: &str) -> &str { s.trim().trim_start_matches(['v', 'V']) }
    let pa: Vec<u32> = clean(a).split('.').filter_map(|x| x.parse().ok()).collect();
    let pb: Vec<u32> = clean(b).split('.').filter_map(|x| x.parse().ok()).collect();
    let len = pa.len().max(pb.len());
    for i in 0..len {
        let va = pa.get(i).copied().unwrap_or(0);
        let vb = pb.get(i).copied().unwrap_or(0);
        if va != vb { return if va > vb { 1 } else { -1 }; }
    }
    0
}

pub async fn check_for_updates(is_android: bool) -> UpdateInfo {
    let fallback = UpdateInfo {
        current_version: APP_VERSION.to_string(),
        latest_version: APP_VERSION.to_string(),
        has_update: false,
        download_url: String::new(),
        asset_name: String::new(),
        release_notes: String::new(),
        html_url: format!("https://github.com/{GITHUB_REPO}/releases"),
    };

    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent(format!("STORM-PS4-PKG-SENDER/{APP_VERSION}"))
        .build()
    else {
        return fallback;
    };

    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let Ok(resp) = client.get(&url).send().await else { return fallback };
    if !resp.status().is_success() { return fallback; }
    let Ok(val) = resp.json::<Value>().await else { return fallback };

    let tag = val.get("tag_name").and_then(|v| v.as_str()).unwrap_or(APP_VERSION);
    let clean_tag = tag.trim().trim_start_matches(['v', 'V']).to_string();
    let notes = val.get("body").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let html_url = val.get("html_url").and_then(|v| v.as_str()).unwrap_or(&fallback.html_url).to_string();

    let mut download_url = String::new();
    let mut asset_name = String::new();
    if let Some(assets) = val.get("assets").and_then(|v| v.as_array()) {
        for a in assets {
            let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let dl = a.get("browser_download_url").and_then(|v| v.as_str()).unwrap_or("");
            let low = name.to_ascii_lowercase();
            let want = if is_android { low.ends_with(".apk") } else { low.ends_with("_setup.exe") };
            if want && !dl.is_empty() {
                asset_name = name.to_string();
                download_url = dl.to_string();
                break;
            }
        }
    }

    let has_update = compare_versions(&clean_tag, APP_VERSION) > 0 && !download_url.is_empty();
    UpdateInfo {
        current_version: APP_VERSION.to_string(),
        latest_version: clean_tag,
        has_update,
        download_url,
        asset_name,
        release_notes: notes,
        html_url,
    }
}

pub async fn download_update<F>(url: &str, dest_path: PathBuf, on_progress: F) -> Result<PathBuf>
where
    F: Fn(u64, u64, f32) + Send + Sync,
{
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .user_agent(format!("STORM-PS4-PKG-SENDER/{APP_VERSION}"))
        .build()?;
    let resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Update download HTTP {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    if let Some(p) = dest_path.parent() {
        tokio::fs::create_dir_all(p).await?;
    }
    let mut f = tokio::fs::File::create(&dest_path).await?;
    let mut stream = resp.bytes_stream();
    let mut done = 0u64;
    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        f.write_all(&bytes).await?;
        done += bytes.len() as u64;
        let pct = if total > 0 { (done as f32 / total as f32) * 100.0 } else { 0.0 };
        on_progress(done, total, pct);
    }
    f.flush().await?;
    Ok(dest_path)
}
