//! Dedicated PS4-Only Game Portals + 16-Connection Segmented HTTP Downloader:
//! 1. catorrent.net (PS4 section only)
//! 2. ps4torrent.net (all PS4)
//! 3. torfiles.ru (PS4 category 57 only)
//! 4. pshome.org (auth gate login + PS4 /for-ps4/ only)
//! 5. dlpsgame.com (WordPress REST API 6,772+ PS4 posts + base64 data-payload decoder + hoster resolver)
use std::fs::{self, File};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Result};
use base64::Engine;
use futures_util::StreamExt;
use regex::Regex;
use serde_json::Value;
use tokio::sync::Semaphore;

use crate::models::{PortalDetail, PortalGame, PortalLink};
use crate::services::rutracker::extract_cloud_links;

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub fn portal_client(cookie: &str) -> Result<reqwest::Client> {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(reqwest::header::USER_AGENT, UA.parse()?);
    headers.insert(reqwest::header::ACCEPT_LANGUAGE, "ru-RU,ru;q=0.9,en-US;q=0.8,en;q=0.7".parse()?);
    if !cookie.trim().is_empty() {
        headers.insert(reqwest::header::COOKIE, cookie.trim().parse()?);
    }
    Ok(reqwest::Client::builder()
        .default_headers(headers)
        .timeout(Duration::from_secs(18))
        .build()?)
}

fn strip_tags(s: &str) -> String {
    let re = Regex::new(r"<[^>]+>").unwrap();
    re.replace_all(s, " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#8211;", "-")
        .replace("&#8217;", "'")
        .replace("&nbsp;", " ")
        .replace('\u{2013}', "-")
        .replace('\u{2014}', "-")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn extract_cusa(text: &str) -> String {
    Regex::new(r"(?i)\b(CUSA\d{5})\b").ok()
        .and_then(|r| r.captures(text))
        .map(|c| c[1].to_ascii_uppercase())
        .unwrap_or_default()
}

fn extract_fw(text: &str) -> String {
    Regex::new(r"(?i)(\d{1,2}\.\d{2})\+?").ok()
        .and_then(|r| r.captures(text))
        .map(|c| c[1].to_string())
        .unwrap_or_default()
}

fn abs_url(base: &str, raw: &str) -> String {
    if raw.starts_with("http://") || raw.starts_with("https://") {
        raw.to_string()
    } else if raw.starts_with("//") {
        format!("https:{raw}")
    } else if raw.starts_with('/') {
        format!("{}{raw}", base.trim_end_matches('/'))
    } else {
        format!("{}/{raw}", base.trim_end_matches('/'))
    }
}

pub async fn browse_portal(
    site: &str,
    query: &str,
    page: u32,
    pshome_cookie: &str,
    sub_cat: &str,
) -> Result<(Vec<PortalGame>, bool)> {
    let p = page.max(1);
    match site {
        "catorrent" => Ok((browse_catorrent(query, p).await?, false)),
        "ps4torrent" => Ok((browse_ps4torrent(query, p).await?, false)),
        "torfiles" => Ok((browse_torfiles(query, p).await?, false)),
        "pshome" => browse_pshome(query, p, pshome_cookie, sub_cat).await,
        "dlpsgame" => Ok((browse_dlpsgame(query, p).await?, false)),
        _ => Err(anyhow!("Unknown portal: {site}")),
    }
}

pub async fn fetch_portal_detail(site: &str, url: &str, pshome_cookie: &str, dlps_cookie: &str) -> Result<PortalDetail> {
    match site {
        "catorrent" => detail_catorrent(url).await,
        "ps4torrent" => detail_ps4torrent(url).await,
        "torfiles" => detail_torfiles(url).await,
        "pshome" => detail_pshome(url, pshome_cookie).await,
        "dlpsgame" => detail_dlpsgame(url, dlps_cookie).await,
        _ => Err(anyhow!("Unknown portal: {site}")),
    }
}

// ---------- 1. catorrent.net (PS4 ONLY) ----------
async fn browse_catorrent(query: &str, page: u32) -> Result<Vec<PortalGame>> {
    let client = portal_client("")?;
    let html = if query.trim().is_empty() {
        let u = if page <= 1 {
            "https://catorrent.net/torrent/platform/playstation%204/".to_string()
        } else {
            format!("https://catorrent.net/torrent/platform/playstation%204/page/{page}/")
        };
        client.get(u).send().await?.text().await?
    } else {
        let q = format!("{} ps4", query.trim());
        client.post("https://catorrent.net/index.php?do=search")
            .form(&[("do", "search"), ("subaction", "search"), ("story", q.as_str())])
            .send().await?.text().await?
    };

    let link_re = Regex::new(r#"(?is)href=["'](https://catorrent\.net/[^"']*/\d+-[^"']+\.html)["'][^>]*>(.*?)</a>"#)?;
    let img_re = Regex::new(r#"(?:data-src|src)="(/uploads/posts/[^"]+|https://catorrent\.net/uploads/posts/[^"]+)""#)?;
    let imgs: Vec<String> = img_re.captures_iter(&html).map(|c| abs_url("https://catorrent.net", &c[1])).collect();

    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (idx, cap) in link_re.captures_iter(&html).enumerate() {
        let u = cap[1].to_string();
        if !seen.insert(u.clone()) { continue; }
        let raw_t = strip_tags(&cap[2]);
        let title = if raw_t.len() >= 3 { raw_t } else {
            u.rsplit('/').next().unwrap_or("").trim_end_matches(".html").replace('-', " ")
        };
        let cover = imgs.get(idx).cloned().unwrap_or_default();
        out.push(PortalGame {
            site: "catorrent".into(),
            id: u.clone(),
            title_id: extract_cusa(&title),
            firmware: extract_fw(&title),
            has_rus: true,
            title,
            url: u,
            cover_url: cover,
            size_text: String::new(),
            region: String::new(),
            category: "PS4".into(),
        });
        if out.len() >= 36 { break; }
    }
    Ok(out)
}

async fn detail_catorrent(url: &str) -> Result<PortalDetail> {
    let client = portal_client("")?;
    let html = client.get(url).header("Referer", "https://catorrent.net/torrent/platform/playstation%204/").send().await?.text().await?;
    let h1 = Regex::new(r"(?is)<h1[^>]*>(.*?)</h1>")?.captures(&html).map(|c| strip_tags(&c[1])).unwrap_or_default();
    let cover = Regex::new(r#"(?:data-src|src)="((?:https://catorrent\.net)?/uploads/posts/[^"]+)""#)?
        .captures(&html).map(|c| abs_url("https://catorrent.net", &c[1])).unwrap_or_default();
    let mut links = Vec::new();
    let dl_re = Regex::new(r#"(?:https://catorrent\.net)?/index\.php\?do=download&(?:amp;)?id=(\d+)"#)?;
    for cap in dl_re.captures_iter(&html) {
        let id = &cap[1];
        let u = format!("https://catorrent.net/index.php?do=download&id={id}");
        if !links.iter().any(|l: &PortalLink| l.url == u) {
            links.push(PortalLink { label: format!("Torrent #{id}"), url: u, kind: "torrent".into(), provider: "catorrent.net".into(), group: "Torrent".into() });
        }
    }
    // Unwrap base64 do=go?url=... mirror redirects
    let go_re = Regex::new(r#"do=go&(?:amp;)?url=([A-Za-z0-9%+/=_-]+)"#)?;
    for cap in go_re.captures_iter(&html) {
        let enc = url::form_urlencoded::parse(format!("u={}", &cap[1]).as_bytes()).next().map(|(_, v)| v.to_string()).unwrap_or_default();
        if let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(enc.trim()) {
            let dec = String::from_utf8_lossy(&raw).to_string();
            if dec.starts_with("http") && !links.iter().any(|l| l.url == dec) {
                links.push(PortalLink { label: "Cloud Mirror".into(), url: dec, kind: "cloud".into(), provider: "Mirror".into(), group: "Cloud".into() });
            }
        }
    }
    for c in extract_cloud_links(&html) {
        if !links.iter().any(|l| l.url == c.url) {
            links.push(PortalLink { label: c.provider.clone(), url: c.url, kind: "cloud".into(), provider: c.provider, group: "Cloud".into() });
        }
    }
    Ok(PortalDetail {
        site: "catorrent".into(),
        title_id: extract_cusa(&html),
        firmware: extract_fw(&html),
        title: h1,
        url: url.into(),
        cover_url: cover,
        description: String::new(),
        region: String::new(),
        languages: String::new(),
        size_text: String::new(),
        links,
        needs_auth: false,
        needs_browser_check: false,
    })
}

// ---------- 2. ps4torrent.net (ALL PS4) ----------
async fn browse_ps4torrent(query: &str, page: u32) -> Result<Vec<PortalGame>> {
    let client = portal_client("")?;
    let html = if query.trim().is_empty() {
        let u = if page <= 1 {
            "https://ps4torrent.net/".to_string()
        } else {
            format!("https://ps4torrent.net/page/{page}/")
        };
        client.get(u).send().await?.text().await?
    } else {
        client.post("https://ps4torrent.net/index.php?do=search")
            .form(&[("do", "search"), ("subaction", "search"), ("story", query.trim())])
            .send().await?.text().await?
    };

    let link_re = Regex::new(r#"(?is)href=["'](https://ps4torrent\.net/\d+-[^"']+\.html)["'][^>]*>(.*?)</a>"#)?;
    let img_re = Regex::new(r#"(?:data-src|src)="((?:https://ps4torrent\.net)?/uploads/posts/[^"]+)""#)?;
    let imgs: Vec<String> = img_re.captures_iter(&html).map(|c| abs_url("https://ps4torrent.net", &c[1])).collect();

    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (idx, cap) in link_re.captures_iter(&html).enumerate() {
        let u = cap[1].to_string();
        if !seen.insert(u.clone()) { continue; }
        let raw_t = strip_tags(&cap[2]);
        let title = if raw_t.len() >= 2 { raw_t } else {
            u.rsplit('/').next().unwrap_or("").trim_end_matches(".html").replace('-', " ")
        };
        out.push(PortalGame {
            site: "ps4torrent".into(),
            id: u.clone(),
            title_id: extract_cusa(&title),
            firmware: extract_fw(&title),
            has_rus: true,
            title,
            url: u,
            cover_url: imgs.get(idx).cloned().unwrap_or_default(),
            size_text: String::new(),
            region: String::new(),
            category: "PS4".into(),
        });
        if out.len() >= 36 { break; }
    }
    Ok(out)
}

async fn detail_ps4torrent(url: &str) -> Result<PortalDetail> {
    let client = portal_client("")?;
    let html = client.get(url).header("Referer", "https://ps4torrent.net/").send().await?.text().await?;
    let h1 = Regex::new(r"(?is)<h1[^>]*>(.*?)</h1>")?.captures(&html).map(|c| strip_tags(&c[1])).unwrap_or_default();
    let cover = Regex::new(r#"(?:data-src|src)="((?:https://ps4torrent\.net)?/uploads/posts/[^"]+)""#)?
        .captures(&html).map(|c| abs_url("https://ps4torrent.net", &c[1])).unwrap_or_default();
    let mut links = Vec::new();
    let dl_re = Regex::new(r#"(?:https://ps4torrent\.net)?/index\.php\?do=download&(?:amp;)?id=(\d+)"#)?;
    for cap in dl_re.captures_iter(&html) {
        let id = &cap[1];
        let u = format!("https://ps4torrent.net/index.php?do=download&id={id}");
        if !links.iter().any(|l: &PortalLink| l.url == u) {
            links.push(PortalLink { label: format!("Torrent #{id}"), url: u, kind: "torrent".into(), provider: "ps4torrent.net".into(), group: "Torrent".into() });
        }
    }
    Ok(PortalDetail {
        site: "ps4torrent".into(),
        title_id: extract_cusa(&html),
        firmware: extract_fw(&html),
        title: h1,
        url: url.into(),
        cover_url: cover,
        description: String::new(),
        region: String::new(),
        languages: String::new(),
        size_text: String::new(),
        links,
        needs_auth: false,
        needs_browser_check: false,
    })
}

// ---------- 3. torfiles.ru (PS4 category 57 ONLY) ----------
async fn browse_torfiles(query: &str, page: u32) -> Result<Vec<PortalGame>> {
    let client = portal_client("")?;
    let html = if query.trim().is_empty() {
        let u = if page <= 1 {
            "https://torfiles.ru/load/playstation/playstation_4/57".to_string()
        } else {
            format!("https://torfiles.ru/load/playstation/playstation_4/57-{page}")
        };
        client.get(u).send().await?.text().await?
    } else {
        let q = format!("ps4 {}", query.trim());
        client.post("https://torfiles.ru/load/")
            .form(&[("query", q.as_str())])
            .send().await?.text().await?
    };

    let link_re = Regex::new(r#"href="(/load/playstation/playstation_4/[^"]+/57-\d+-\d+-\d+)"[^>]*>(.*?)</a>"#)?;
    let img_re = Regex::new(r#"src="(/_ld/\d+/[^"]+)""#)?;
    let imgs: Vec<String> = img_re.captures_iter(&html).map(|c| abs_url("https://torfiles.ru", &c[1])).collect();

    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (idx, cap) in link_re.captures_iter(&html).enumerate() {
        let u = abs_url("https://torfiles.ru", &cap[1]);
        if !seen.insert(u.clone()) { continue; }
        let raw_t = strip_tags(&cap[2]);
        let title = if raw_t.len() >= 3 { raw_t } else { continue };
        out.push(PortalGame {
            site: "torfiles".into(),
            id: u.clone(),
            title_id: extract_cusa(&title),
            firmware: extract_fw(&title),
            has_rus: title.to_ascii_uppercase().contains("RUS") || title.contains("Рус"),
            title,
            url: u,
            cover_url: imgs.get(idx).cloned().unwrap_or_default(),
            size_text: String::new(),
            region: String::new(),
            category: "PS4".into(),
        });
        if out.len() >= 36 { break; }
    }
    Ok(out)
}

async fn detail_torfiles(url: &str) -> Result<PortalDetail> {
    let client = portal_client("")?;
    let html = client.get(url).header("Referer", "https://torfiles.ru/load/playstation/playstation_4/57").send().await?.text().await?;
    let h1 = Regex::new(r"(?is)<h1[^>]*>(.*?)</h1>")?.captures(&html).map(|c| strip_tags(&c[1])).unwrap_or_default();
    let cover = Regex::new(r#"src="(/_ld/\d+/[^"]+)""#)?
        .captures(&html).map(|c| abs_url("https://torfiles.ru", &c[1])).unwrap_or_default();
    let mut links = Vec::new();
    let dl_re = Regex::new(r#"/load/0-0-0-\d+-20"#)?;
    for m in dl_re.find_iter(&html) {
        let u = abs_url("https://torfiles.ru", m.as_str());
        if !links.iter().any(|l: &PortalLink| l.url == u) {
            links.push(PortalLink { label: "Torrent File".into(), url: u, kind: "torrent".into(), provider: "torfiles.ru".into(), group: "Torrent".into() });
        }
    }
    Ok(PortalDetail {
        site: "torfiles".into(),
        title_id: extract_cusa(&html),
        firmware: extract_fw(&html),
        title: h1,
        url: url.into(),
        cover_url: cover,
        description: String::new(),
        region: String::new(),
        languages: String::new(),
        size_text: String::new(),
        links,
        needs_auth: false,
        needs_browser_check: false,
    })
}

// ---------- 4. pshome.org (Auth Required + /for-ps4/ ONLY) ----------
pub async fn pshome_login(username: &str, password: &str) -> Result<String> {
    let client = reqwest::Client::builder()
        .cookie_store(false)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(UA)
        .timeout(Duration::from_secs(15))
        .build()?;
    let resp = client
        .post("https://pshome.org/")
        .header("Referer", "https://pshome.org/for-ps4/")
        .form(&[
            ("login_name", username.trim()),
            ("login_password", password),
            ("login", "submit"),
            ("login_not_save", "0"),
        ])
        .send()
        .await?;

    let mut cookies = Vec::new();
    for val in resp.headers().get_all(reqwest::header::SET_COOKIE).iter() {
        if let Ok(s) = val.to_str() {
            if let Some(pair) = s.split(';').next() {
                if pair.contains('=') && !pair.ends_with("=deleted") {
                    cookies.push(pair.trim().to_string());
                }
            }
        }
    }
    let joined = cookies.join("; ");
    if joined.contains("dle_user_id=") && joined.contains("dle_password=") {
        return Ok(joined);
    }
    if joined.contains("PHPSESSID=") && resp.status().is_redirection() {
        return Ok(joined);
    }
    Err(anyhow!("Неверный логин или пароль pshome.org, либо требуется вход через браузер."))
}

async fn browse_pshome(query: &str, page: u32, cookie: &str, sub_cat: &str) -> Result<(Vec<PortalGame>, bool)> {
    // Strictly require auth session before showing pshome.org catalog!
    if cookie.trim().is_empty() {
        return Ok((Vec::new(), true));
    }
    let client = portal_client(cookie)?;
    let base_cat = match sub_cat {
        "games" => "https://pshome.org/for-ps4/games-pkg-ps4/",
        "rip" => "https://pshome.org/for-ps4/igry-v-pkg-rip-dlya-ps4/",
        "ps2" => "https://pshome.org/for-ps4/igry-ps2-dlya-ps4/",
        "vr" => "https://pshome.org/for-ps4/igry-ps-vr-dlya-ps4/",
        "excl" => "https://pshome.org/for-ps4/igry-eksklyuzivy-dlya-ps4/",
        "two" => "https://pshome.org/for-ps4/games-for-two-for-ps4/",
        _ => "https://pshome.org/for-ps4/",
    };
    let html = if query.trim().is_empty() {
        let u = if page <= 1 { base_cat.to_string() } else { format!("{base_cat}page/{page}/") };
        client.get(u).send().await?.text().await?
    } else {
        client.post("https://pshome.org/index.php?do=search")
            .form(&[("do", "search"), ("subaction", "search"), ("story", query.trim())])
            .send().await?.text().await?
    };

    // If DLE shows login form without user profile marker, treat session as expired
    let logged_in = html.contains("action=logout") || html.contains("do=pm") || cookie.contains("dle_user_id=");
    if !logged_in {
        return Ok((Vec::new(), true));
    }

    let link_re = Regex::new(r#"href="(https://pshome\.org/for-ps4/[^"]+\.html)"[^>]*>(.*?)</a>"#)?;
    let img_re = Regex::new(r#"(?:data-src|src)="((?:https://pshome\.org)?/uploads/posts/[^"]+)""#)?;
    let imgs: Vec<String> = img_re.captures_iter(&html).map(|c| abs_url("https://pshome.org", &c[1])).collect();

    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (idx, cap) in link_re.captures_iter(&html).enumerate() {
        let u = cap[1].to_string();
        if !seen.insert(u.clone()) { continue; }
        let raw_t = strip_tags(&cap[2]);
        let title = if raw_t.len() >= 2 { raw_t } else {
            u.rsplit('/').next().unwrap_or("").trim_end_matches(".html").replace('-', " ")
        };
        out.push(PortalGame {
            site: "pshome".into(),
            id: u.clone(),
            title_id: extract_cusa(&title),
            firmware: extract_fw(&title),
            has_rus: true,
            title,
            url: u,
            cover_url: imgs.get(idx).cloned().unwrap_or_default(),
            size_text: String::new(),
            region: String::new(),
            category: "PS4".into(),
        });
        if out.len() >= 36 { break; }
    }
    Ok((out, false))
}

async fn detail_pshome(url: &str, cookie: &str) -> Result<PortalDetail> {
    if cookie.trim().is_empty() {
        return Ok(PortalDetail {
            site: "pshome".into(), title: String::new(), url: url.into(),
            cover_url: String::new(), description: String::new(), title_id: String::new(),
            region: String::new(), firmware: String::new(), languages: String::new(),
            size_text: String::new(), links: Vec::new(), needs_auth: true, needs_browser_check: false,
        });
    }
    let client = portal_client(cookie)?;
    let html = client.get(url).header("Referer", "https://pshome.org/for-ps4/").send().await?.text().await?;
    let h1 = Regex::new(r"(?is)<h1[^>]*>(.*?)</h1>")?.captures(&html).map(|c| strip_tags(&c[1])).unwrap_or_default();
    let cover = Regex::new(r#"(?:data-src|src)="((?:https://pshome\.org)?/uploads/posts/[^"]+)""#)?
        .captures(&html).map(|c| abs_url("https://pshome.org", &c[1])).unwrap_or_default();
    let mut links = Vec::new();
    let dl_re = Regex::new(r#"(?:https://pshome\.org)?/index\.php\?do=download&(?:amp;)?id=(\d+)"#)?;
    for cap in dl_re.captures_iter(&html) {
        let id = &cap[1];
        let u = format!("https://pshome.org/index.php?do=download&id={id}");
        if !links.iter().any(|l: &PortalLink| l.url == u) {
            links.push(PortalLink { label: format!("Torrent #{id}"), url: u, kind: "torrent".into(), provider: "pshome.org".into(), group: "Torrent".into() });
        }
    }
    let mag_re = Regex::new(r#"magnet:\?xt=urn:btih:[A-Za-z0-9]+[^"'<\s]*"#)?;
    for m in mag_re.find_iter(&html) {
        let u = m.as_str().replace("&amp;", "&");
        if !links.iter().any(|l| l.url == u) {
            links.push(PortalLink { label: "Magnet".into(), url: u, kind: "magnet".into(), provider: "Magnet".into(), group: "Torrent".into() });
        }
    }
    for c in extract_cloud_links(&html) {
        if !links.iter().any(|l| l.url == c.url) {
            links.push(PortalLink { label: c.provider.clone(), url: c.url, kind: "cloud".into(), provider: c.provider, group: "Cloud".into() });
        }
    }
    Ok(PortalDetail {
        site: "pshome".into(),
        title_id: extract_cusa(&html),
        firmware: extract_fw(&html),
        title: h1,
        url: url.into(),
        cover_url: cover,
        description: String::new(),
        region: String::new(),
        languages: String::new(),
        size_text: String::new(),
        links,
        needs_auth: false,
        needs_browser_check: false,
    })
}

// ---------- 5. dlpsgame.com (WordPress REST API + Base64 data-payload decoder!) ----------
async fn browse_dlpsgame(query: &str, page: u32) -> Result<Vec<PortalGame>> {
    let client = portal_client("")?;
    let mut url = format!("https://dlpsgame.com/wp-json/wp/v2/posts?categories=4370&per_page=20&page={page}");
    if !query.trim().is_empty() {
        url.push_str(&format!("&search={}", url::form_urlencoded::byte_serialize(query.trim().as_bytes()).collect::<String>()));
    }
    let resp = client.get(&url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("dlpsgame API HTTP {}", resp.status()));
    }
    let posts: Vec<Value> = resp.json().await?;
    let img_re = Regex::new(r#"<img[^>]+src="([^"]+)""#)?;
    let mut out = Vec::new();
    for post in posts {
        let id = post.get("id").map(|v| v.to_string()).unwrap_or_default();
        let title = strip_tags(post.pointer("/title/rendered").and_then(|v| v.as_str()).unwrap_or(""));
        let link = post.get("link").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let content = post.pointer("/content/rendered").and_then(|v| v.as_str()).unwrap_or("");
        let cover = img_re.captures(content).map(|c| c[1].to_string()).unwrap_or_default();
        let decoded_all = decode_dlps_payloads(content);
        let merged = format!("{content}\n{decoded_all}");
        let tid = extract_cusa(&merged);
        let fw = extract_fw(&decoded_all);
        let has_rus = merged.to_ascii_lowercase().contains("russian");
        let region = if merged.contains("EUR") { "EUR" } else if merged.contains("USA") { "USA" } else if merged.contains("JPN") { "JPN" } else { "" }.to_string();
        out.push(PortalGame {
            site: "dlpsgame".into(),
            id,
            title,
            url: link,
            cover_url: cover,
            size_text: String::new(),
            firmware: fw,
            title_id: tid,
            region,
            has_rus,
            category: "PS4".into(),
        });
    }
    Ok(out)
}

fn decode_dlps_payloads(html: &str) -> String {
    let re = Regex::new(r#"data-payload="([A-Za-z0-9+/=]{20,})""#).unwrap();
    let mut out = String::new();
    for cap in re.captures_iter(html) {
        if let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(&cap[1]) {
            out.push_str(&String::from_utf8_lossy(&raw));
            out.push('\n');
        }
    }
    out
}

async fn detail_dlpsgame(url: &str, dlps_cookie: &str) -> Result<PortalDetail> {
    let client = portal_client(dlps_cookie)?;
    // Extract slug to fetch cleanly via WP-JSON API (never blocked by HTML bot gates!)
    let slug = url.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    let api_url = format!("https://dlpsgame.com/wp-json/wp/v2/posts?slug={slug}");
    let content = if let Ok(r) = client.get(&api_url).send().await {
        if let Ok(arr) = r.json::<Vec<Value>>().await {
            arr.first().and_then(|p| p.pointer("/content/rendered").and_then(|v| v.as_str())).unwrap_or("").to_string()
        } else { String::new() }
    } else { String::new() };
    let body = if !content.is_empty() { content } else {
        client.get(url).send().await?.text().await.unwrap_or_default()
    };

    let decoded = decode_dlps_payloads(&body);
    let source = if !decoded.is_empty() { decoded.clone() } else { body.clone() };
    let cover = Regex::new(r#"<img[^>]+src="([^"]+)""#)?.captures(&body).map(|c| c[1].to_string()).unwrap_or_default();
    let title = Regex::new(r"(?is)<h1[^>]*>(.*?)</h1>")?.captures(&body).map(|c| strip_tags(&c[1])).unwrap_or_else(|| slug.replace('-', " "));
    let href_re = Regex::new(r#"<a[^>]+href="(https?://[^"]+)"[^>]*>(.*?)</a>"#)?;

    let mut links = Vec::new();
    let mut needs_browser = false;
    for cap in href_re.captures_iter(&source) {
        let u = cap[1].replace("&amp;", "&");
        let label = strip_tags(&cap[2]);
        if u.contains("guide-download") || u.contains("jdownload") || u.contains("blogger.googleusercontent") { continue; }
        let kind = if u.contains("downloadgameps3.net") || u.contains("filecrypt") || u.contains("ouo.") {
            needs_browser = true;
            "page"
        } else {
            "cloud"
        };
        if !links.iter().any(|l: &PortalLink| l.url == u) {
            links.push(PortalLink {
                label: if label.is_empty() { "Download Mirror".into() } else { label },
                url: u.clone(),
                kind: kind.into(),
                provider: if u.contains("downloadgameps3.net") { "DLPS Mirror (Browser Check)".into() } else { "Cloud".into() },
                group: "Mirrors".into(),
            });
        }
    }

    Ok(PortalDetail {
        site: "dlpsgame".into(),
        title,
        url: url.into(),
        cover_url: cover,
        description: strip_tags(&decoded).chars().take(600).collect(),
        title_id: extract_cusa(&source),
        region: if source.contains("EUR") { "EUR" } else if source.contains("USA") { "USA" } else if source.contains("JPN") { "JPN" } else { "" }.into(),
        firmware: extract_fw(&source),
        languages: if source.to_ascii_lowercase().contains("russian") { "Russian + Multi".into() } else { "EN / Multi".into() },
        size_text: String::new(),
        links,
        needs_auth: false,
        needs_browser_check: needs_browser,
    })
}

// ---------- 16-Connection Segmented HTTP Downloader (Maximum Speed!) ----------
pub async fn download_segmented_http(
    url: &str,
    dest_path: &Path,
    connections: usize,
    cookie: &str,
    cancel: Arc<AtomicBool>,
    on_progress: impl Fn(u64, u64) + Send + Sync + 'static,
) -> Result<PathBuf> {
    let client = portal_client(cookie)?;
    let conns = connections.clamp(1, 16);
    if let Some(parent) = dest_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    // Probe size and Range support
    let head = client.head(url).send().await.ok();
    let total = head.as_ref().and_then(|r| r.content_length()).unwrap_or(0);
    let supports_range = head
        .as_ref()
        .and_then(|r| r.headers().get(reqwest::header::ACCEPT_RANGES))
        .and_then(|v| v.to_str().ok())
        .map(|s| s.eq_ignore_ascii_case("bytes"))
        .unwrap_or(false);

    if !supports_range || total < 4 * 1024 * 1024 || conns <= 1 {
        let resp = client.get(url).send().await?;
        if !resp.status().is_success() {
            return Err(anyhow!("HTTP download failed: {}", resp.status()));
        }
        let len = resp.content_length().unwrap_or(total);
        let mut out = File::create(dest_path)?;
        let mut stream = resp.bytes_stream();
        let mut done = 0u64;
        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::Relaxed) { return Err(anyhow!("Cancelled")); }
            let b = chunk?;
            out.write_all(&b)?;
            done += b.len() as u64;
            on_progress(done, len);
        }
        out.flush()?;
        return Ok(dest_path.to_path_buf());
    }

    // Pre-allocate full file & download N ranges concurrently!
    {
        let f = File::create(dest_path)?;
        f.set_len(total)?;
    }

    let chunk_sz = (total + conns as u64 - 1) / conns as u64;
    let done_counter = Arc::new(AtomicU64::new(0));
    let on_prog = Arc::new(on_progress);
    let sem = Arc::new(Semaphore::new(conns));
    let mut handles = Vec::new();

    for i in 0..conns {
        let start = i as u64 * chunk_sz;
        if start >= total { break; }
        let end = ((i as u64 + 1) * chunk_sz - 1).min(total - 1);
        let client_c = client.clone();
        let url_c = url.to_string();
        let dest_c = dest_path.to_path_buf();
        let done_c = done_counter.clone();
        let prog_c = on_prog.clone();
        let cancel_c = cancel.clone();
        let sem_c = sem.clone();

        handles.push(tokio::spawn(async move {
            let _permit = sem_c.acquire().await.map_err(|_| anyhow!("sem closed"))?;
            let resp = client_c
                .get(&url_c)
                .header(reqwest::header::RANGE, format!("bytes={start}-{end}"))
                .send()
                .await?;
            if !resp.status().is_success() && resp.status().as_u16() != 206 {
                return Err(anyhow!("Segment {i} HTTP {}", resp.status()));
            }
            let mut f = fs::OpenOptions::new().write(true).open(&dest_c)?;
            f.seek(SeekFrom::Start(start))?;
            let mut stream = resp.bytes_stream();
            while let Some(chunk) = stream.next().await {
                if cancel_c.load(Ordering::Relaxed) { return Err(anyhow!("Cancelled")); }
                let b = chunk?;
                f.write_all(&b)?;
                let d = done_c.fetch_add(b.len() as u64, Ordering::Relaxed) + b.len() as u64;
                prog_c(d, total);
            }
            f.flush()?;
            Ok::<(), anyhow::Error>(())
        }));
    }

    for h in handles {
        h.await??;
    }
    Ok(dest_path.to_path_buf())
}
