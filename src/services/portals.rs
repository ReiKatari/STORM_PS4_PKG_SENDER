//! Dedicated PS4-Only Game Portals + 16-Connection Segmented HTTP Downloader:
//! 1. dlpsgame.com (fast multi-page HTML per-card parser + WP-JSON detail base64 decoder)
//! 2. catorrent.net (PS4 section, per-card `.short_game` parser, 2 pages in parallel)
//! 3. ps4torrent.net (all PS4, per-card `.grid-item` parser, 3 pages in parallel)
//! 4. torfiles.ru (PS4 category 57, per-card `#entryID` parser, 3 pages in parallel, filters guides)
//! 5. pshome.org (auth gate login + /for-ps4/ only via Cloudflare TLS-split bypass!)
//! Includes 5-minute TTL cache for instant tab switching and pagination.
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use base64::Engine;
use futures_util::StreamExt;
use regex::Regex;
use serde_json::Value;
use tokio::sync::Semaphore;

use crate::models::{PortalDetail, PortalGame, PortalLink};
use crate::services::cf_bypass;
use crate::services::rutracker::extract_cloud_links;

const UA: &str = cf_bypass::DEFAULT_UA;
const CACHE_TTL: Duration = Duration::from_secs(300);

type PortalCacheKey = (String, String, u32, String);
static PORTAL_CACHE: OnceLock<RwLock<HashMap<PortalCacheKey, (Instant, Vec<PortalGame>)>>> = OnceLock::new();

fn portal_cache() -> &'static RwLock<HashMap<PortalCacheKey, (Instant, Vec<PortalGame>)>> {
    PORTAL_CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn cache_get(key: &PortalCacheKey) -> Option<Vec<PortalGame>> {
    let g = portal_cache().read().ok()?;
    let (ts, items) = g.get(key)?;
    if ts.elapsed() < CACHE_TTL && !items.is_empty() {
        Some(items.clone())
    } else {
        None
    }
}

fn cache_put(key: PortalCacheKey, items: Vec<PortalGame>) {
    if items.is_empty() {
        return;
    }
    if let Ok(mut w) = portal_cache().write() {
        if w.len() > 120 {
            w.retain(|_, (ts, _)| ts.elapsed() < CACHE_TTL);
        }
        w.insert(key, (Instant::now(), items));
    }
}

pub fn portal_client(cookie: &str) -> Result<reqwest::Client> {
    cf_bypass::build_doh_client("", cookie, UA, true, 12)
}

fn strip_tags(s: &str) -> String {
    static TAG_RE: OnceLock<Regex> = OnceLock::new();
    let re = TAG_RE.get_or_init(|| Regex::new(r"<[^>]+>").unwrap());
    re.replace_all(s, " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&#8211;", "-")
        .replace("&#8212;", "-")
        .replace("&#8217;", "'")
        .replace("&#8220;", "\"")
        .replace("&#8221;", "\"")
        .replace("&nbsp;", " ")
        .replace('\u{2012}', "-")
        .replace('\u{2013}', "-")
        .replace('\u{2014}', "-")
        .replace('\u{2015}', "-")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn extract_cusa(text: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)\b(CUSA\d{5})\b").unwrap())
        .captures(text)
        .map(|c| c[1].to_ascii_uppercase())
        .unwrap_or_default()
}

fn extract_fw(text: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)\b(\d{1,2}\.\d{2})\+?").unwrap())
        .captures(text)
        .map(|c| c[1].to_string())
        .unwrap_or_default()
}

fn abs_url(base: &str, raw: &str) -> String {
    let r = raw.trim();
    if r.is_empty() {
        return String::new();
    }
    if r.starts_with("http://") || r.starts_with("https://") {
        r.to_string()
    } else if r.starts_with("//") {
        format!("https:{r}")
    } else if r.starts_with('/') {
        format!("{}{r}", base.trim_end_matches('/'))
    } else {
        format!("{}/{r}", base.trim_end_matches('/'))
    }
}

fn is_non_game_guide(title: &str) -> bool {
    let low = title.to_lowercase();
    if low.contains("cusa") {
        return false;
    }
    let bad = [
        "инструкция по взлому",
        "как установить",
        "прошивка ps4",
        "руководство по",
        "faq по",
        "взлом playstation 4",
        "обновление по ",
    ];
    bad.iter().any(|p| low.contains(p))
}

fn is_rus_hint(text: &str) -> bool {
    let up = text.to_ascii_uppercase();
    up.contains("RUS") || up.contains("RUSSOUND") || text.contains("Рус") || text.contains("рус")
}

pub async fn browse_portal(
    site: &str,
    query: &str,
    page: u32,
    pshome_cookie: &str,
    sub_cat: &str,
) -> Result<(Vec<PortalGame>, bool)> {
    let p = page.max(1);
    let q_clean = query.trim().to_string();
    let cache_key = (site.to_string(), q_clean.to_ascii_lowercase(), p, sub_cat.to_string());
    if site != "pshome" || !pshome_cookie.trim().is_empty() {
        if let Some(hit) = cache_get(&cache_key) {
            return Ok((hit, false));
        }
    }

    let res = match site {
        "catorrent" => Ok((browse_catorrent(&q_clean, p).await?, false)),
        "ps4torrent" => Ok((browse_ps4torrent(&q_clean, p).await?, false)),
        "torfiles" => Ok((browse_torfiles(&q_clean, p).await?, false)),
        "pshome" => browse_pshome(&q_clean, p, pshome_cookie, sub_cat).await,
        "dlpsgame" => Ok((browse_dlpsgame(&q_clean, p).await?, false)),
        _ => Err(anyhow!("Unknown portal: {site}")),
    }?;

    if !res.1 && !res.0.is_empty() {
        cache_put(cache_key, res.0.clone());
    }
    Ok(res)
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

// ---------- 1. catorrent.net (PS4 ONLY, per-card `.short_game` parser, 2 pages parallel) ----------
fn parse_catorrent_html(html: &str) -> Vec<PortalGame> {
    static LINK_RE: OnceLock<Regex> = OnceLock::new();
    static IMG_RE: OnceLock<Regex> = OnceLock::new();
    static TITLE_RE: OnceLock<Regex> = OnceLock::new();
    static SZ_RE: OnceLock<Regex> = OnceLock::new();

    let link_re = LINK_RE.get_or_init(|| Regex::new(r#"(?is)href=["'](https://catorrent\.net/[^"']*/\d+-[^"']+\.html)["']"#).unwrap());
    let img_re = IMG_RE.get_or_init(|| Regex::new(r#"(?is)(?:data-src|src)=["']((?:https://catorrent\.net)?/uploads/posts/[^"']+)["']"#).unwrap());
    let title_re = TITLE_RE.get_or_init(|| Regex::new(r#"(?is)(?:class=["'][^"']*short_game_name[^"']*["'][^>]*>|alt=["'])([^"'<]{2,180})"#).unwrap());
    let sz_re = SZ_RE.get_or_init(|| Regex::new(r"(?i)(\d+(?:[.,]\d+)?\s*(?:GB|MB|ГБ|МБ))").unwrap());

    let mut out = Vec::new();
    for block in html.split(r#"class="short_game""#).skip(1) {
        let end = block.find(r#"class="short_game""#).unwrap_or(block.len().min(3200));
        let card = &block[..end.min(3200)];
        let Some(u_cap) = link_re.captures(card) else { continue };
        let url = u_cap[1].to_string();
        let cover = img_re.captures(card).map(|c| abs_url("https://catorrent.net", &c[1])).unwrap_or_default();
        let title = title_re
            .captures(card)
            .map(|c| strip_tags(&c[1]))
            .filter(|t| t.len() >= 2)
            .unwrap_or_else(|| {
                let slug = url.rsplit('/').next().unwrap_or("").trim_end_matches(".html");
                let cleaned = Regex::new(r"^\d+-").unwrap().replace(slug, "");
                cleaned.replace('-', " ")
            });
        if title.len() < 2 || is_non_game_guide(&title) { continue; }
        let size_text = sz_re.captures(card).map(|c| c[1].replace(',', ".")).unwrap_or_default();
        out.push(PortalGame {
            site: "catorrent".into(),
            id: url.clone(),
            title_id: extract_cusa(&title),
            firmware: extract_fw(&title),
            has_rus: true,
            title,
            url,
            cover_url: cover,
            size_text,
            region: String::new(),
            category: "PS4".into(),
        });
    }
    out
}

async fn browse_catorrent(query: &str, page: u32) -> Result<Vec<PortalGame>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    if query.trim().is_empty() {
        let p1 = (page - 1) * 2 + 1;
        let p2 = p1 + 1;
        let u1 = if p1 <= 1 {
            "https://catorrent.net/torrent/platform/playstation%204/".to_string()
        } else {
            format!("https://catorrent.net/torrent/platform/playstation%204/page/{p1}/")
        };
        let u2 = format!("https://catorrent.net/torrent/platform/playstation%204/page/{p2}/");
        let (r1, r2) = tokio::join!(
            cf_bypass::smart_fetch_text(&u1, &[], "", true, 10),
            cf_bypass::smart_fetch_text(&u2, &[], "", true, 10),
        );
        for res in [r1, r2] {
            if let Ok((200, html)) = res {
                for g in parse_catorrent_html(&html) {
                    if seen.insert(g.url.clone()) {
                        out.push(g);
                    }
                }
            }
        }
        if out.is_empty() {
            let client = portal_client("")?;
            let html = client.get(&u1).send().await?.text().await?;
            for g in parse_catorrent_html(&html) {
                if seen.insert(g.url.clone()) { out.push(g); }
            }
        }
    } else {
        let client = portal_client("")?;
        let q = format!("{} ps4", query.trim());
        let html = client
            .post("https://catorrent.net/index.php?do=search")
            .form(&[("do", "search"), ("subaction", "search"), ("story", q.as_str())])
            .send()
            .await?
            .text()
            .await?;
        for g in parse_catorrent_html(&html) {
            if seen.insert(g.url.clone()) { out.push(g); }
        }
    }
    Ok(out)
}

async fn detail_catorrent(url: &str) -> Result<PortalDetail> {
    let (_, html) = cf_bypass::smart_fetch_text(
        url,
        &[("Referer", "https://catorrent.net/torrent/platform/playstation%204/")],
        "",
        true,
        12,
    ).await?;
    let h1 = Regex::new(r"(?is)<h1[^>]*>(.*?)</h1>")?.captures(&html).map(|c| strip_tags(&c[1])).unwrap_or_default();
    let cover = Regex::new(r#"(?:data-src|src)=["']((?:https://catorrent\.net)?/uploads/posts/[^"']+)["']"#)?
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

// ---------- 2. ps4torrent.net (ALL PS4, per-card `.grid-item` parser, 3 pages parallel) ----------
fn parse_ps4torrent_html(html: &str) -> Vec<PortalGame> {
    static CARD_RE: OnceLock<Regex> = OnceLock::new();
    static IMG_RE: OnceLock<Regex> = OnceLock::new();
    static TITLE_RE: OnceLock<Regex> = OnceLock::new();
    static META_RE: OnceLock<Regex> = OnceLock::new();

    let card_re = CARD_RE.get_or_init(|| {
        Regex::new(r#"(?is)<a[^>]+href=["'](https://ps4torrent\.net/\d+-[^"']+\.html)["'][^>]*class=["'][^"']*grid-item[^"']*["'][^>]*>(.*?)</a>"#).unwrap()
    });
    let img_re = IMG_RE.get_or_init(|| Regex::new(r#"(?:data-src|src)=["']((?:https://ps4torrent\.net)?/uploads/posts/[^"']+)["']"#).unwrap());
    let title_re = TITLE_RE.get_or_init(|| Regex::new(r#"(?is)class=["']item__title["'][^>]*>(.*?)</div>"#).unwrap());
    let meta_re = META_RE.get_or_init(|| Regex::new(r"(?i)(\d+(?:[.,]\d+)?\s*(?:GB|MB|ГБ|МБ))").unwrap());

    let mut out = Vec::new();
    for cap in card_re.captures_iter(html) {
        let url = cap[1].to_string();
        let body = &cap[2];
        let cover = img_re.captures(body).map(|c| abs_url("https://ps4torrent.net", &c[1])).unwrap_or_default();
        let title = title_re.captures(body).map(|c| strip_tags(&c[1])).unwrap_or_default();
        if title.len() < 2 || is_non_game_guide(&title) { continue; }
        let size_text = meta_re.captures(body).map(|c| c[1].replace(',', ".")).unwrap_or_default();
        out.push(PortalGame {
            site: "ps4torrent".into(),
            id: url.clone(),
            title_id: extract_cusa(&title),
            firmware: extract_fw(&title),
            has_rus: true,
            title,
            url,
            cover_url: cover,
            size_text,
            region: String::new(),
            category: "PS4".into(),
        });
    }
    out
}

async fn browse_ps4torrent(query: &str, page: u32) -> Result<Vec<PortalGame>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    if query.trim().is_empty() {
        let base = (page - 1) * 3 + 1;
        let url_for = |p: u32| {
            if p <= 1 { "https://ps4torrent.net/".to_string() }
            else { format!("https://ps4torrent.net/page/{p}/") }
        };
        let u1 = url_for(base);
        let u2 = url_for(base + 1);
        let u3 = url_for(base + 2);
        let (r1, r2, r3) = tokio::join!(
            cf_bypass::smart_fetch_text(&u1, &[], "", true, 10),
            cf_bypass::smart_fetch_text(&u2, &[], "", true, 10),
            cf_bypass::smart_fetch_text(&u3, &[], "", true, 10),
        );
        for res in [r1, r2, r3] {
            if let Ok((200, html)) = res {
                for g in parse_ps4torrent_html(&html) {
                    if seen.insert(g.url.clone()) { out.push(g); }
                }
            }
        }
    } else {
        let client = portal_client("")?;
        let html = client
            .post("https://ps4torrent.net/index.php?do=search")
            .form(&[("do", "search"), ("subaction", "search"), ("story", query.trim())])
            .send()
            .await?
            .text()
            .await?;
        for g in parse_ps4torrent_html(&html) {
            if seen.insert(g.url.clone()) { out.push(g); }
        }
    }
    Ok(out)
}

async fn detail_ps4torrent(url: &str) -> Result<PortalDetail> {
    let (_, html) = cf_bypass::smart_fetch_text(url, &[("Referer", "https://ps4torrent.net/")], "", true, 12).await?;
    let h1 = Regex::new(r"(?is)<h1[^>]*>(.*?)</h1>")?.captures(&html).map(|c| strip_tags(&c[1])).unwrap_or_default();
    let cover = Regex::new(r#"(?:data-src|src)=["']((?:https://ps4torrent\.net)?/uploads/posts/[^"']+)["']"#)?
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

// ---------- 3. torfiles.ru (PS4 category 57 ONLY, per `#entryID` card parser, 3 pages parallel) ----------
fn parse_torfiles_html(html: &str) -> Vec<PortalGame> {
    static ENTRY_RE: OnceLock<Regex> = OnceLock::new();
    static LINK_RE: OnceLock<Regex> = OnceLock::new();
    static IMG_RE: OnceLock<Regex> = OnceLock::new();

    let entry_re = ENTRY_RE.get_or_init(|| Regex::new(r#"(?is)<div[^>]+id="entryID(\d+)"[^>]*>(.*?)</div>\s*</div>"#).unwrap());
    let link_re = LINK_RE.get_or_init(|| Regex::new(r#"(?is)href="(/load/playstation/playstation_4/[^"]+/57-\d+-\d+-\d+)"[^>]*>(.*?)</a>"#).unwrap());
    let img_re = IMG_RE.get_or_init(|| Regex::new(r#"src="(/_ld/\d+/[^"]+)""#).unwrap());

    let mut out = Vec::new();
    for cap in entry_re.captures_iter(html) {
        let entry_id = &cap[1];
        let body = &cap[2];
        let Some(lc) = link_re.captures(body) else { continue };
        let url = abs_url("https://torfiles.ru", &lc[1]);
        let title = strip_tags(&lc[2]);
        if title.len() < 3 || is_non_game_guide(&title) { continue; }
        let cover = img_re.captures(body).map(|c| abs_url("https://torfiles.ru", &c[1])).unwrap_or_default();
        let region = if title.contains("EUR") { "EUR" } else if title.contains("USA") || title.contains("US/") { "USA" } else if title.contains("JPN") { "JPN" } else { "" }.to_string();
        out.push(PortalGame {
            site: "torfiles".into(),
            id: entry_id.to_string(),
            title_id: extract_cusa(&title),
            firmware: extract_fw(&title),
            has_rus: is_rus_hint(&title),
            title,
            url,
            cover_url: cover,
            size_text: String::new(),
            region,
            category: "PS4".into(),
        });
    }
    out
}

async fn browse_torfiles(query: &str, page: u32) -> Result<Vec<PortalGame>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    if query.trim().is_empty() {
        let base = (page - 1) * 3 + 1;
        let url_for = |p: u32| {
            if p <= 1 { "https://torfiles.ru/load/playstation/playstation_4/57".to_string() }
            else { format!("https://torfiles.ru/load/playstation/playstation_4/57-{p}") }
        };
        let u1 = url_for(base);
        let u2 = url_for(base + 1);
        let u3 = url_for(base + 2);
        let (r1, r2, r3) = tokio::join!(
            cf_bypass::smart_fetch_text(&u1, &[], "", true, 10),
            cf_bypass::smart_fetch_text(&u2, &[], "", true, 10),
            cf_bypass::smart_fetch_text(&u3, &[], "", true, 10),
        );
        for res in [r1, r2, r3] {
            if let Ok((200, html)) = res {
                for g in parse_torfiles_html(&html) {
                    if seen.insert(g.url.clone()) { out.push(g); }
                }
            }
        }
    } else {
        let client = portal_client("")?;
        let q = format!("ps4 {}", query.trim());
        let html = client
            .post("https://torfiles.ru/load/")
            .form(&[("query", q.as_str())])
            .send()
            .await?
            .text()
            .await?;
        for g in parse_torfiles_html(&html) {
            if seen.insert(g.url.clone()) { out.push(g); }
        }
    }
    Ok(out)
}

async fn detail_torfiles(url: &str) -> Result<PortalDetail> {
    let (_, html) = cf_bypass::smart_fetch_text(url, &[("Referer", "https://torfiles.ru/load/playstation/playstation_4/57")], "", true, 12).await?;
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

// ---------- 4. pshome.org (Auth Required + /for-ps4/ ONLY + CF TLS-split bypass!) ----------
pub async fn pshome_login(username: &str, password: &str) -> Result<String> {
    let form_body = format!(
        "login_name={}&login_password={}&login=submit&login_not_save=0",
        url::form_urlencoded::byte_serialize(username.trim().as_bytes()).collect::<String>(),
        url::form_urlencoded::byte_serialize(password.as_bytes()).collect::<String>(),
    );
    let mut cookies = Vec::new();
    let mut status_code = 0u16;

    // 1. Try direct DoH client
    if let Ok(client) = reqwest::Client::builder()
        .cookie_store(false)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(UA)
        .timeout(Duration::from_secs(7))
        .build()
    {
        if let Ok(resp) = client
            .post("https://pshome.org/")
            .header("Referer", "https://pshome.org/for-ps4/")
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(form_body.clone())
            .send()
            .await
        {
            status_code = resp.status().as_u16();
            for val in resp.headers().get_all(reqwest::header::SET_COOKIE).iter() {
                if let Ok(s) = val.to_str() {
                    if let Some(pair) = s.split(';').next() {
                        if pair.contains('=') && !pair.ends_with("=deleted") {
                            cookies.push(pair.trim().to_string());
                        }
                    }
                }
            }
        }
    }

    // 2. Fallback to Cloudflare Edge TLS-split bypass!
    if cookies.is_empty() {
        for mode in [cf_bypass::TlsSplitMode::Tcp2Byte, cf_bypass::TlsSplitMode::TlsRecordSniSplit] {
            if let Ok(resp) = cf_bypass::cf_https_request(
                "POST",
                "pshome.org",
                "/",
                &[
                    ("Referer", "https://pshome.org/for-ps4/"),
                    ("Content-Type", "application/x-www-form-urlencoded"),
                ],
                form_body.as_bytes(),
                mode,
                10,
                true,
            )
            .await
            {
                status_code = resp.status;
                for sc in resp.set_cookies {
                    if let Some(pair) = sc.split(';').next() {
                        if pair.contains('=') && !pair.ends_with("=deleted") {
                            cookies.push(pair.trim().to_string());
                        }
                    }
                }
                if !cookies.is_empty() {
                    break;
                }
            }
        }
    }

    let joined = cookies.join("; ");
    if joined.contains("dle_user_id=") && joined.contains("dle_password=") {
        return Ok(joined);
    }
    if joined.contains("PHPSESSID=") && (300..400).contains(&status_code) {
        return Ok(joined);
    }
    Err(anyhow!("pshome_auth_failed"))
}

fn parse_pshome_html(html: &str) -> Vec<PortalGame> {
    static LINK_RE: OnceLock<Regex> = OnceLock::new();
    static IMG_RE: OnceLock<Regex> = OnceLock::new();
    static TITLE_RE: OnceLock<Regex> = OnceLock::new();

    let link_re = LINK_RE.get_or_init(|| Regex::new(r#"href="(https://pshome\.org/for-ps4/[^"]+\.html)""#).unwrap());
    let img_re = IMG_RE.get_or_init(|| Regex::new(r#"(?:data-src|src)="((?:https://pshome\.org)?/uploads/posts/[^"]+)""#).unwrap());
    let title_re = TITLE_RE.get_or_init(|| Regex::new(r#"(?is)<(?:h2|h3|div)[^>]*class="[^"]*(?:title|name)[^"]*"[^>]*>(.*?)</(?:h2|h3|div)>"#).unwrap());

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let chunks: Vec<&str> = if html.contains("shortstory") {
        html.split("shortstory").skip(1).collect()
    } else if html.contains("<article") {
        html.split("<article").skip(1).collect()
    } else {
        vec![html]
    };

    for chunk in chunks {
        let card = &chunk[..chunk.len().min(3600)];
        let Some(lc) = link_re.captures(card) else { continue };
        let url = lc[1].to_string();
        if !seen.insert(url.clone()) { continue; }
        let cover = img_re.captures(card).map(|c| abs_url("https://pshome.org", &c[1])).unwrap_or_default();
        let title = title_re
            .captures(card)
            .map(|c| strip_tags(&c[1]))
            .filter(|t| t.len() >= 2)
            .unwrap_or_else(|| {
                let slug = url.rsplit('/').next().unwrap_or("").trim_end_matches(".html");
                Regex::new(r"^\d+-").unwrap().replace(slug, "").replace('-', " ")
            });
        if title.len() < 2 || is_non_game_guide(&title) { continue; }
        out.push(PortalGame {
            site: "pshome".into(),
            id: url.clone(),
            title_id: extract_cusa(&title),
            firmware: extract_fw(&title),
            has_rus: true,
            title,
            url,
            cover_url: cover,
            size_text: String::new(),
            region: String::new(),
            category: "PS4".into(),
        });
    }
    out
}

async fn browse_pshome(query: &str, page: u32, cookie: &str, sub_cat: &str) -> Result<(Vec<PortalGame>, bool)> {
    if cookie.trim().is_empty() {
        return Ok((Vec::new(), true));
    }
    let base_cat = match sub_cat {
        "games" => "https://pshome.org/for-ps4/games-pkg-ps4/",
        "rip" => "https://pshome.org/for-ps4/igry-v-pkg-rip-dlya-ps4/",
        "ps2" => "https://pshome.org/for-ps4/igry-ps2-dlya-ps4/",
        "vr" => "https://pshome.org/for-ps4/igry-ps-vr-dlya-ps4/",
        "excl" => "https://pshome.org/for-ps4/igry-eksklyuzivy-dlya-ps4/",
        "two" => "https://pshome.org/for-ps4/games-for-two-for-ps4/",
        _ => "https://pshome.org/for-ps4/",
    };

    let mut html_pages = Vec::new();
    if query.trim().is_empty() {
        let p1 = (page - 1) * 2 + 1;
        let p2 = p1 + 1;
        let u1 = if p1 <= 1 { base_cat.to_string() } else { format!("{base_cat}page/{p1}/") };
        let u2 = format!("{base_cat}page/{p2}/");
        let hdrs = [("Cookie", cookie)];
        let (r1, r2) = tokio::join!(
            cf_bypass::smart_fetch_text(&u1, &hdrs, "", true, 12),
            cf_bypass::smart_fetch_text(&u2, &hdrs, "", true, 12),
        );
        for res in [r1, r2] {
            if let Ok((200, h)) = res { html_pages.push(h); }
        }
    } else {
        let client = portal_client(cookie)?;
        if let Ok(resp) = client
            .post("https://pshome.org/index.php?do=search")
            .form(&[("do", "search"), ("subaction", "search"), ("story", query.trim())])
            .send()
            .await
        {
            if let Ok(h) = resp.text().await { html_pages.push(h); }
        }
    }

    if html_pages.is_empty() {
        return Err(anyhow!("portal_unreachable"));
    }

    let first_html = &html_pages[0];
    let logged_in = first_html.contains("action=logout") || first_html.contains("do=pm") || cookie.contains("dle_user_id=");
    if !logged_in {
        return Ok((Vec::new(), true));
    }

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for h in html_pages {
        for g in parse_pshome_html(&h) {
            if seen.insert(g.url.clone()) { out.push(g); }
        }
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
    let (_, html) = cf_bypass::smart_fetch_text(
        url,
        &[("Cookie", cookie), ("Referer", "https://pshome.org/for-ps4/")],
        "",
        true,
        12,
    ).await?;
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

// ---------- 5. dlpsgame.com (Fast HTML Per-Card Multi-Page + Tiny WP-JSON Fallback) ----------
fn parse_dlpsgame_html(html: &str) -> Vec<PortalGame> {
    static LINK_TITLE_RE: OnceLock<Regex> = OnceLock::new();
    static IMG_RE: OnceLock<Regex> = OnceLock::new();

    let lt_re = LINK_TITLE_RE.get_or_init(|| {
        Regex::new(r#"(?is)<h2[^>]*class=["'][^"']*(?:post-title|entry-title)[^"']*["'][^>]*>\s*<a[^>]+href=["'](https://dlpsgame\.com/[^"']+)["'][^>]*>(.*?)</a>"#).unwrap()
    });
    let img_re = IMG_RE.get_or_init(|| Regex::new(r#"(?is)<img[^>]+src=["'](https?://[^"']+)["']"#).unwrap());

    let mut out = Vec::new();
    for block in html.split(r#"class="post bar hentry""#).skip(1) {
        let end = block.find(r#"class="post bar hentry""#).unwrap_or(block.len().min(3200));
        let card = &block[..end.min(3200)];
        let Some(lt) = lt_re.captures(card) else { continue };
        let url = lt[1].to_string();
        let title = strip_tags(&lt[2]);
        if title.len() < 2 || is_non_game_guide(&title) { continue; }
        let cover = img_re.captures(card).map(|c| c[1].to_string()).unwrap_or_default();
        out.push(PortalGame {
            site: "dlpsgame".into(),
            id: url.clone(),
            title,
            url,
            cover_url: cover,
            size_text: String::new(),
            firmware: String::new(),
            title_id: String::new(),
            region: String::new(),
            has_rus: false,
            category: "PS4".into(),
        });
    }
    out
}

async fn browse_dlpsgame(query: &str, page: u32) -> Result<Vec<PortalGame>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let q_trim = query.trim();

    if q_trim.is_empty() {
        let p1 = (page - 1) * 2 + 1;
        let p2 = p1 + 1;
        let u1 = if p1 <= 1 {
            "https://dlpsgame.com/category/ps4/".to_string()
        } else {
            format!("https://dlpsgame.com/category/ps4/page/{p1}/")
        };
        let u2 = format!("https://dlpsgame.com/category/ps4/page/{p2}/");
        let (r1, r2) = tokio::join!(
            cf_bypass::smart_fetch_text(&u1, &[], "", true, 12),
            cf_bypass::smart_fetch_text(&u2, &[], "", true, 12),
        );
        for res in [r1, r2] {
            if let Ok((200, html)) = res {
                for g in parse_dlpsgame_html(&html) {
                    if seen.insert(g.url.clone()) { out.push(g); }
                }
            }
        }
    } else {
        let enc_q: String = url::form_urlencoded::byte_serialize(q_trim.as_bytes()).collect();
        let u = if page <= 1 {
            format!("https://dlpsgame.com/?s={enc_q}&cat=4370")
        } else {
            format!("https://dlpsgame.com/page/{page}/?s={enc_q}&cat=4370")
        };
        if let Ok((200, html)) = cf_bypass::smart_fetch_text(&u, &[], "", true, 12).await {
            for g in parse_dlpsgame_html(&html) {
                if seen.insert(g.url.clone()) { out.push(g); }
            }
        }
    }

    // Fast tiny WP-JSON fallback (avoids giant chunked payloads that stall!)
    if out.is_empty() {
        let mut api_url = format!("https://dlpsgame.com/wp-json/wp/v2/posts?categories=4370&per_page=24&page={page}&_fields=id,link,title,yoast_head_json");
        if !q_trim.is_empty() {
            let enc_q: String = url::form_urlencoded::byte_serialize(q_trim.as_bytes()).collect();
            api_url.push_str(&format!("&search={enc_q}"));
        }
        let Ok((200, raw_json)) = cf_bypass::smart_fetch_text(&api_url, &[], "", true, 12).await else {
            return Err(anyhow!("portal_unreachable"));
        };
        let posts: Vec<Value> = serde_json::from_str(&raw_json).map_err(|_| anyhow!("portal_parse_error"))?;
        for post in posts {
            let id = post.get("id").map(|v| v.to_string()).unwrap_or_default();
            let title = strip_tags(post.pointer("/title/rendered").and_then(|v| v.as_str()).unwrap_or(""));
            let link = post.get("link").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let cover = post
                .pointer("/yoast_head_json/og_image/0/url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if title.is_empty() || link.is_empty() { continue; }
            if seen.insert(link.clone()) {
                out.push(PortalGame {
                    site: "dlpsgame".into(),
                    id,
                    title,
                    url: link,
                    cover_url: cover,
                    size_text: String::new(),
                    firmware: String::new(),
                    title_id: String::new(),
                    region: String::new(),
                    has_rus: false,
                    category: "PS4".into(),
                });
            }
        }
    }
    Ok(out)
}

fn decode_dlps_payloads(html: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r#"data-payload="([A-Za-z0-9+/=]{20,})""#).unwrap());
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
    let slug = url.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    let api_url = format!("https://dlpsgame.com/wp-json/wp/v2/posts?slug={slug}&_fields=id,title,content");
    let hdrs: Vec<(&str, &str)> = if dlps_cookie.trim().is_empty() { Vec::new() } else { vec![("Cookie", dlps_cookie)] };

    let mut content = String::new();
    let mut api_title = String::new();
    if let Ok((200, txt)) = cf_bypass::smart_fetch_text(&api_url, &hdrs, "", true, 12).await {
        if let Ok(arr) = serde_json::from_str::<Vec<Value>>(&txt) {
            if let Some(p) = arr.first() {
                api_title = strip_tags(p.pointer("/title/rendered").and_then(|v| v.as_str()).unwrap_or(""));
                content = p.pointer("/content/rendered").and_then(|v| v.as_str()).unwrap_or("").to_string();
            }
        }
    }
    let body = if !content.is_empty() {
        content
    } else {
        cf_bypass::smart_fetch_text(url, &hdrs, "", true, 12).await.map(|(_, h)| h).unwrap_or_default()
    };

    let decoded = decode_dlps_payloads(&body);
    let source = if !decoded.is_empty() { decoded.clone() } else { body.clone() };
    let cover = Regex::new(r#"<img[^>]+src="([^"]+)""#)?.captures(&body).map(|c| c[1].to_string()).unwrap_or_default();
    let title = if !api_title.is_empty() {
        api_title
    } else {
        Regex::new(r"(?is)<h1[^>]*>(.*?)</h1>")?.captures(&body).map(|c| strip_tags(&c[1])).unwrap_or_else(|| slug.replace('-', " "))
    };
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
