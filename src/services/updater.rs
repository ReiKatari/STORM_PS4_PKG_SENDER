//! Silent background auto-updater reading current version dynamically from Cargo metadata,
//! supporting both GitHub and STORM GAMES WORLD mirrors with strict normalized semver comparison.
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{anyhow, Result};
use futures_util::StreamExt;
use serde_json::Value;
use tokio::io::AsyncWriteExt;

use crate::models::{APP_VERSION, GITHUB_REPO, UpdateInfo};

pub const SGW_RELEASES_API: &str =
    "https://stormgamesworld.ru/api/programs/releases?repo=STORM_PS4_PKG_SENDER&latest=1";
pub const SGW_REPO_PAGE: &str =
    "https://stormgamesworld.ru/programs?repo=STORM_PS4_PKG_SENDER";

fn clean_ver(s: &str) -> &str {
    s.trim().trim_start_matches(['v', 'V'])
}

/// Normalize versions to 3 components (Major.Minor.Build) and compare strictly.
pub fn compare_versions(a: &str, b: &str) -> i32 {
    let parse3 = |s: &str| -> [u32; 3] {
        let parts: Vec<u32> = clean_ver(s).split('.').filter_map(|x| x.parse().ok()).collect();
        [
            parts.first().copied().unwrap_or(0),
            parts.get(1).copied().unwrap_or(0),
            parts.get(2).copied().unwrap_or(0),
        ]
    };
    let pa = parse3(a);
    let pb = parse3(b);
    for i in 0..3 {
        if pa[i] != pb[i] {
            return if pa[i] > pb[i] { 1 } else { -1 };
        }
    }
    0
}

fn format_iso_date(iso: &str) -> String {
    let s = iso.trim();
    if s.len() >= 10 && s.as_bytes()[4] == b'-' && s.as_bytes()[7] == b'-' {
        return format!("{}.{}.{}", &s[8..10], &s[5..7], &s[0..4]);
    }
    s.to_string()
}

fn parse_release_value(val: &Value, is_android: bool, mirror: &str) -> Option<UpdateInfo> {
    let obj = if let Some(arr) = val.get("releases").and_then(|v| v.as_array()) {
        arr.first()?
    } else if val.is_array() {
        val.as_array()?.first()?
    } else {
        val
    };

    let tag = obj
        .get("tag_name")
        .or_else(|| obj.get("version"))
        .and_then(|v| v.as_str())?;
    let latest_version = clean_ver(tag).to_string();
    if latest_version.is_empty() {
        return None;
    }

    let notes = obj
        .get("body")
        .or_else(|| obj.get("notes"))
        .or_else(|| obj.get("release_notes"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let published_at = format_iso_date(
        obj.get("published_at")
            .or_else(|| obj.get("created_at"))
            .and_then(|v| v.as_str())
            .unwrap_or(""),
    );

    let default_html = if mirror == "sgw" {
        SGW_REPO_PAGE.to_string()
    } else {
        format!("https://github.com/{GITHUB_REPO}/releases")
    };
    let html_url = obj
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or(&default_html)
        .to_string();

    let mut download_url = String::new();
    let mut asset_name = String::new();
    let mut size_bytes = 0u64;

    if let Some(assets) = obj.get("assets").or_else(|| obj.get("files")).and_then(|v| v.as_array()) {
        for a in assets {
            let name = a.get("name").or_else(|| a.get("filename")).and_then(|v| v.as_str()).unwrap_or("");
            let dl = a
                .get("browser_download_url")
                .or_else(|| a.get("download_url"))
                .or_else(|| a.get("url"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let low = name.to_ascii_lowercase();
            let want = if is_android { low.ends_with(".apk") } else { low.ends_with("_setup.exe") };
            if want && !dl.is_empty() {
                asset_name = name.to_string();
                download_url = if dl.starts_with('/') && mirror == "sgw" {
                    format!("https://stormgamesworld.ru{dl}")
                } else {
                    dl.to_string()
                };
                size_bytes = a.get("size").or_else(|| a.get("size_bytes")).and_then(|v| v.as_u64()).unwrap_or(0);
                break;
            }
        }
    }

    let has_update = compare_versions(&latest_version, APP_VERSION) > 0 && !download_url.is_empty();
    Some(UpdateInfo {
        current_version: APP_VERSION.to_string(),
        latest_version,
        has_update,
        download_url,
        asset_name,
        release_notes: notes,
        html_url,
        mirror: mirror.to_string(),
        size_bytes,
        published_at,
    })
}

pub async fn check_for_updates(is_android: bool, preferred_mirror: &str) -> UpdateInfo {
    let fallback = UpdateInfo {
        current_version: APP_VERSION.to_string(),
        latest_version: APP_VERSION.to_string(),
        has_update: false,
        download_url: String::new(),
        asset_name: String::new(),
        release_notes: String::new(),
        html_url: format!("https://github.com/{GITHUB_REPO}/releases"),
        mirror: preferred_mirror.to_string(),
        size_bytes: 0,
        published_at: String::new(),
    };

    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(7))
        .user_agent(format!("STORM-PS4-PKG-SENDER/{APP_VERSION}"))
        .build()
    else {
        return fallback;
    };

    let order = if preferred_mirror == "sgw" { ["sgw", "github"] } else { ["github", "sgw"] };
    for mirror in order {
        let url = if mirror == "sgw" {
            SGW_RELEASES_API.to_string()
        } else {
            format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest")
        };
        if let Ok(resp) = client.get(&url).send().await {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<Value>().await {
                    if let Some(info) = parse_release_value(&val, is_android, mirror) {
                        return info;
                    }
                }
            }
        }
    }

    fallback
}

pub async fn download_update<F>(url: &str, dest_path: PathBuf, on_progress: F) -> Result<PathBuf>
where
    F: Fn(u64, u64, f32) + Send + Sync,
{
    let allowed = url.starts_with("https://github.com/")
        || url.starts_with("https://objects.githubusercontent.com/")
        || url.starts_with("https://release-assets.githubusercontent.com/")
        || url.starts_with("https://stormgamesworld.ru/");
    if !allowed {
        return Err(anyhow!("Blocked untrusted update download host"));
    }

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
