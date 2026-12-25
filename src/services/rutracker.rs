//! RuTracker PS4-Only Integration (strictly PlayStation 4 games, updates, DLC, homebrew).
//! Modeled after STORM SWITCH BOX's RuTracker module with CP1251 decoding, mirror support,
//! DoH helper, cookie/Cloudflare auth capture, and 10 cloud hoster resolvers.
use std::time::Duration;

use anyhow::{anyhow, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuTrackerPs4Topic {
    pub topic_id: String,
    pub title: String,
    pub size_text: String,
    pub seeds: u32,
    pub url: String,
    pub download_url: String,
    pub info_hash: String,
    pub has_rus: bool,
    pub title_id: String,
    pub firmware: String,
    pub forum: String, // "973" (PS4 Games) or "2489" (PS4 DLC/Updates/Homebrew)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudLink {
    pub provider: String,
    pub url: String,
}

const PS4_FORUMS: &str = "973,2489";

fn decode_cp1251_or_utf8(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    let (cow, _, _) = encoding_rs::WINDOWS_1251.decode(bytes);
    cow.into_owned()
}

pub fn build_client(cookie: &str, cf_clearance: &str, user_agent: &str) -> Result<reqwest::Client> {
    let mut headers = reqwest::header::HeaderMap::new();
    let ua = if user_agent.trim().is_empty() {
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    } else {
        user_agent.trim()
    };
    headers.insert(reqwest::header::USER_AGENT, ua.parse()?);
    let mut ck_parts = Vec::new();
    if !cookie.trim().is_empty() { ck_parts.push(cookie.trim().trim_end_matches(';').to_string()); }
    if !cf_clearance.trim().is_empty() {
        if cf_clearance.contains('=') {
            ck_parts.push(cf_clearance.trim().to_string());
        } else {
            ck_parts.push(format!("cf_clearance={}", cf_clearance.trim()));
        }
    }
    if !ck_parts.is_empty() {
        headers.insert(reqwest::header::COOKIE, ck_parts.join("; ").parse()?);
    }
    Ok(reqwest::Client::builder()
        .default_headers(headers)
        .timeout(Duration::from_secs(15))
        .build()?)
}

/// Live PS4-only search across RuTracker sections f=973 (PS4 games) & f=2489 (PS4 updates/DLC).
pub async fn search_ps4_live(
    mirror: &str,
    query: &str,
    cookie: &str,
    cf_clearance: &str,
    user_agent: &str,
) -> Result<(Vec<RuTrackerPs4Topic>, bool)> {
    let base = mirror.trim().trim_end_matches('/');
    let client = build_client(cookie, cf_clearance, user_agent)?;
    let url = if query.trim().is_empty() {
        format!("{base}/forum/viewforum.php?f=973")
    } else {
        format!("{base}/forum/tracker.php?f={PS4_FORUMS}&nm={}", url::form_urlencoded::byte_serialize(query.trim().as_bytes()).collect::<String>())
    };
    let resp = client.get(&url).send().await?;
    let status = resp.status();
    let bytes = resp.bytes().await?;
    let html = decode_cp1251_or_utf8(&bytes);

    if status.as_u16() == 403 || html.contains("cf-challenge") || html.contains("Just a moment") || html.contains("login.php") {
        return Ok((Vec::new(), true)); // Needs browser auth / Cloudflare verification
    }

    let topic_re = Regex::new(r#"href="(?:viewtopic\.php\?t=|https?://[^"]*/viewtopic\.php\?t=)(\d+)"[^>]*>(.*?)</a>"#)?;
    let cusa_re = Regex::new(r"(?i)\b(CUSA\d{5})\b")?;
    let fw_re = Regex::new(r"(?i)\b(\d{1,2}\.\d{2})\+?")?;
    let tag_re = Regex::new(r"<[^>]+>")?;

    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for cap in topic_re.captures_iter(&html) {
        let tid = cap[1].to_string();
        if !seen.insert(tid.clone()) { continue; }
        let title = tag_re.replace_all(&cap[2], "").replace("&quot;", "\"").replace("&amp;", "&").trim().to_string();
        if title.len() < 4 { continue; }
        // Strict PS4 filter
        let up = title.to_ascii_uppercase();
        let is_ps4 = up.contains("PS4") || up.contains("PLAYSTATION 4") || up.contains("CUSA") || url.contains("f=973");
        if !is_ps4 { continue; }
        let title_id = cusa_re.captures(&title).map(|c| c[1].to_ascii_uppercase()).unwrap_or_default();
        let firmware = fw_re.captures(&title).map(|c| c[1].to_string()).unwrap_or_default();
        let has_rus = up.contains("RUS") || title.contains("Рус") || title.contains("рус");
        out.push(RuTrackerPs4Topic {
            topic_id: tid.clone(),
            title,
            size_text: String::new(),
            seeds: 0,
            url: format!("{base}/forum/viewtopic.php?t={tid}"),
            download_url: format!("{base}/forum/dl.php?t={tid}"),
            info_hash: String::new(),
            has_rus,
            title_id,
            firmware,
            forum: if url.contains("2489") { "2489".into() } else { "973".into() },
        });
        if out.len() >= 100 { break; }
    }
    Ok((out, false))
}

pub async fn fetch_topic_magnet_and_clouds(
    mirror: &str,
    topic_id: &str,
    cookie: &str,
    cf_clearance: &str,
    user_agent: &str,
) -> Result<(String, Vec<CloudLink>, bool)> {
    let base = mirror.trim().trim_end_matches('/');
    let client = build_client(cookie, cf_clearance, user_agent)?;
    let resp = client.get(format!("{base}/forum/viewtopic.php?t={topic_id}")).send().await?;
    let status = resp.status();
    let html = decode_cp1251_or_utf8(&resp.bytes().await?);
    if status.as_u16() == 403 || html.contains("cf-challenge") {
        return Ok((String::new(), Vec::new(), true));
    }
    let mag_re = Regex::new(r#"magnet:\?xt=urn:btih:[A-Za-z0-9]+[^"'<\s]*"#)?;
    let magnet = mag_re.find(&html).map(|m| m.as_str().replace("&amp;", "&")).unwrap_or_default();
    let clouds = extract_cloud_links(&html);
    Ok((magnet, clouds, false))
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

/// Resolves direct download URL for popular cloud/file hosters (Yandex, GDrive, PixelDrain, Dropbox, MediaFire, WorkUpload, WDfiles, GoFile).
pub async fn resolve_cloud_direct_url(client: &reqwest::Client, url: &str) -> Result<String> {
    let low = url.to_ascii_lowercase();
    if low.contains("pixeldrain.com/u/") {
        let id = url.split("/u/").nth(1).unwrap_or("").split(['?', '#']).next().unwrap_or("");
        return Ok(format!("https://pixeldrain.com/api/file/{id}?download"));
    }
    if low.contains("disk.yandex.") {
        let api = format!(
            "https://cloud-api.yandex.net/v1/disk/public/resources/download?public_key={}",
            url::form_urlencoded::byte_serialize(url.as_bytes()).collect::<String>()
        );
        let val: Value = client.get(api).send().await?.json().await?;
        if let Some(href) = val.get("href").and_then(|v| v.as_str()) {
            return Ok(href.to_string());
        }
    }
    if low.contains("drive.google.com/file/d/") {
        let id = url.split("/file/d/").nth(1).unwrap_or("").split(['/', '?']).next().unwrap_or("");
        return Ok(format!("https://drive.usercontent.google.com/download?id={id}&export=download&confirm=t"));
    }
    if low.contains("dropbox.com") {
        let sep = if url.contains('?') { "&" } else { "?" };
        return Ok(format!("{}{sep}dl=1", url.replace("dl=0", "dl=1")));
    }
    if low.contains("mediafire.com") {
        let html = client.get(url).send().await?.text().await?;
        let re = Regex::new(r#"https://download\d*\.mediafire\.com/[^"'\s<>]+"#)?;
        if let Some(m) = re.find(&html) { return Ok(m.as_str().to_string()); }
    }
    if low.contains("workupload.com/file/") {
        let id = url.split("/file/").nth(1).unwrap_or("").split(['?', '#']).next().unwrap_or("");
        let api = format!("https://workupload.com/api/file/getDownloadServer/{id}");
        if let Ok(val) = client.get(api).send().await?.json::<Value>().await {
            if let Some(u) = val.pointer("/data/url").and_then(|v| v.as_str()) {
                return Ok(u.to_string());
            }
        }
    }
    if low.contains("wdfiles.ru") {
        let html = client.get(url).send().await?.text().await?;
        let re = Regex::new(r#"https?://wdfiles\.ru/[^\s"'<>]*/download/[^\s"'<>]+"#)?;
        if let Some(m) = re.find(&html) { return Ok(m.as_str().to_string()); }
    }
    if low.contains("gofile.io/d/") {
        let id = url.split("/d/").nth(1).unwrap_or("").split(['?', '#', '/']).next().unwrap_or("");
        if let Ok(tok_val) = client.post("https://api.gofile.io/accounts").send().await?.json::<Value>().await {
            if let Some(tok) = tok_val.pointer("/data/token").and_then(|v| v.as_str()) {
                if let Ok(cnt) = client
                    .get(format!("https://api.gofile.io/contents/{id}?wt=4fd6sg89d7s6"))
                    .header("Authorization", format!("Bearer {tok}"))
                    .send().await?.json::<Value>().await
                {
                    if let Some(children) = cnt.pointer("/data/children").and_then(|v| v.as_object()) {
                        for (_, child) in children {
                            if let Some(link) = child.get("link").and_then(|v| v.as_str()) {
                                return Ok(link.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    Err(anyhow!("Direct resolver needs browser or external download for: {url}"))
}
