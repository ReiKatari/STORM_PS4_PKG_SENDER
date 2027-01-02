//! Local axum HTTP + SSE server powering both Windows WebView2 and Android WebView shells.
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

use axum::extract::ws::{Message as WsMessage, WebSocket, WebSocketUpgrade};
use axum::extract::{Path as AxPath, Query, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, Request, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::stream::unfold;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use tokio::sync::{broadcast, Semaphore};
use tower_http::cors::CorsLayer;

use crate::embedded_fonts;
use crate::ipc::{AppController, IpcResponse};
use crate::services::{cf_bypass, pkg, portals};

const UI_INDEX_HTML: &str = include_str!("../ui/index.html");
const UI_STYLES_CSS: &str = include_str!("../ui/styles.css");
const UI_STORM_PRISM_JS: &str = include_str!("../ui/storm_prism_runtime.js");
const UI_ICON_GRID_JS: &str = include_str!("../ui/storm_uniform_icon_grid.js");
const UI_I18N_JS: &str = include_str!("../ui/i18n.js");
const UI_GUIDE_JS: &str = include_str!("../ui/guide.js");
const UI_REMOTE_PLAY_JS: &str = include_str!("../ui/remote_play.js");
const UI_APP_JS: &str = include_str!("../ui/app.js");
const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
const ICON_128_PNG: &[u8] = include_bytes!("../assets/icon_128.png");
const LOGO_PNG: &[u8] = include_bytes!("../logo.png");
const SHOT_SENDER: &[u8] = include_bytes!("../assets/screenshots/sender.png");
const SHOT_PORTALS: &[u8] = include_bytes!("../assets/screenshots/portals.png");
const SHOT_GOLDHEN: &[u8] = include_bytes!("../assets/screenshots/goldhen.png");
const SHOT_SAVES: &[u8] = include_bytes!("../assets/screenshots/saves.png");
const SHOT_SETTINGS: &[u8] = include_bytes!("../assets/screenshots/settings.png");
const SHOT_BACKPORT: &[u8] = include_bytes!("../assets/screenshots/backport.png");
const SHOT_TOUR: &[u8] = include_bytes!("../assets/screenshots/tour.png");

#[derive(Clone)]
pub struct WebState {
    pub ctrl: Arc<Mutex<Option<AppController>>>,
    pub events_tx: broadcast::Sender<String>,
    pub token: String,
}

#[derive(Deserialize)]
struct CmdReq {
    cmd: String,
    #[serde(default)]
    payload: Value,
}

#[derive(Deserialize)]
struct TokenQuery {
    #[serde(default)]
    token: String,
}

#[derive(Deserialize)]
struct ImgProxyQuery {
    #[serde(default)]
    url: String,
    #[serde(default)]
    site: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    tid: String,
    #[serde(default)]
    token: String,
}

#[derive(Deserialize)]
struct TitleCoverQuery {
    #[serde(default)]
    tid: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    token: String,
}

static IMG_FAIL_CACHE: OnceLock<RwLock<HashMap<String, Instant>>> = OnceLock::new();
static IMG_PROXY_SEM: OnceLock<Semaphore> = OnceLock::new();
static CF_IMG_SEM: OnceLock<Semaphore> = OnceLock::new();

fn img_fail_cache() -> &'static RwLock<HashMap<String, Instant>> {
    IMG_FAIL_CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn img_proxy_sem() -> &'static Semaphore {
    IMG_PROXY_SEM.get_or_init(|| Semaphore::new(16))
}

fn cf_img_sem() -> &'static Semaphore {
    CF_IMG_SEM.get_or_init(|| Semaphore::new(6))
}

fn is_img_failed_cached(key: &str) -> bool {
    if let Ok(g) = img_fail_cache().read() {
        if let Some(ts) = g.get(key) {
            return ts.elapsed() < Duration::from_secs(30);
        }
    }
    false
}

fn mark_img_failed(key: String) {
    if let Ok(mut w) = img_fail_cache().write() {
        if w.len() > 2000 {
            w.retain(|_, ts| ts.elapsed() < Duration::from_secs(30));
            if w.len() > 2000 {
                let oldest = w.iter().min_by_key(|(_, ts)| **ts).map(|(k, _)| k.clone());
                if let Some(k) = oldest { w.remove(&k); }
            }
        }
        w.insert(key, Instant::now());
    }
}

fn ct_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn check_auth(hdrs: &HeaderMap, q_tok: &str, expected: &str) -> bool {
    if ct_eq(q_tok, expected) { return true; }
    if let Some(h) = hdrs.get("x-storm-token").and_then(|v| v.to_str().ok()) {
        if ct_eq(h, expected) { return true; }
    }
    if let Some(ck) = hdrs.get(COOKIE).and_then(|v| v.to_str().ok()) {
        for part in ck.split(';') {
            let t = part.trim();
            if let Some(val) = t.strip_prefix("storm_tok=") {
                if ct_eq(val, expected) { return true; }
            }
        }
    }
    false
}

fn bytes_resp(ct: &'static str, data: Vec<u8>) -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, ct)
        .header(CACHE_CONTROL, "no-store")
        .body(axum::body::Body::from(data))
        .unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Response error").into_response())
}

pub fn is_loopback_host_str(host: &str) -> bool {
    let trimmed = host.trim();
    if trimmed.is_empty() { return false; }
    if let Some(rest) = trimmed.strip_prefix('[') {
        let Some((addr, after)) = rest.split_once(']') else { return false; };
        if !addr.eq_ignore_ascii_case("::1") { return false; }
        if after.is_empty() { return true; }
        return after
            .strip_prefix(':')
            .and_then(|p| p.parse::<u16>().ok())
            .is_some();
    }
    let (h, port_opt) = match trimmed.split_once(':') {
        Some((host_part, port_part)) => (host_part, Some(port_part)),
        None => (trimmed, None),
    };
    if let Some(p) = port_opt {
        if p.parse::<u16>().is_err() {
            return false;
        }
    }
    h.eq_ignore_ascii_case("127.0.0.1") || h.eq_ignore_ascii_case("localhost")
}

fn is_loopback_host(hdrs: &HeaderMap) -> bool {
    let Some(host) = hdrs.get("host").and_then(|v| v.to_str().ok()) else { return false; };
    is_loopback_host_str(host)
}

pub fn is_ssrf_blocked_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            let oct = v4.octets();
            let is_cgnat = oct[0] == 100 && (oct[1] & 0xC0) == 64;
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || v4.is_documentation()
                || oct[0] == 0
                || is_cgnat
        }
        std::net::IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_ssrf_blocked_ip(std::net::IpAddr::V4(v4));
            }
            let seg = v6.segments();
            let is_ula = (seg[0] & 0xfe00) == 0xfc00;
            let is_ll = (seg[0] & 0xffc0) == 0xfe80;
            v6.is_loopback() || v6.is_unspecified() || v6.is_multicast() || is_ula || is_ll
        }
    }
}

pub fn is_ssrf_blocked(url_str: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url_str) else { return true; };
    if !matches!(parsed.scheme(), "http" | "https") {
        return true;
    }
    let Some(host) = parsed.host_str() else { return true; };
    let low = host.trim_matches(['[', ']']).to_ascii_lowercase();
    if low.is_empty()
        || low == "localhost"
        || low == "127.0.0.1"
        || low == "::1"
        || low == "0.0.0.0"
        || low.ends_with(".localhost")
        || low.ends_with(".local")
        || low.ends_with(".internal")
    {
        return true;
    }
    if let Ok(ip) = low.parse::<std::net::IpAddr>() {
        return is_ssrf_blocked_ip(ip);
    }
    false
}

fn is_known_portal_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    const KNOWN: &[&str] = &[
        "dlpsgame.com", "catorrent.net", "ps4torrent.net", "torfiles.ru",
        "pshome.org", "orbispatches.com", "playstation.net", "playstation.com",
        "rutracker.org", "superpsx.com", "stormgamesworld.ru", "github.com",
        "githubusercontent.com", "wp.com", "blogspot.com", "googleusercontent.com",
        "steamstatic.com", "akamaihd.net", "imgur.com", "ibb.co",
        "fastpic.org", "fastpic.ru",
    ];
    KNOWN.iter().any(|d| h == *d || h.ends_with(&format!(".{d}")))
}

pub fn ssrf_redirect_policy() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 6 {
            return attempt.error("Too many redirects");
        }
        if is_ssrf_blocked(attempt.url().as_str()) {
            return attempt.error("Blocked redirect to private/loopback/untrusted target");
        }
        attempt.follow()
    })
}

pub async fn is_ssrf_blocked_async(url_str: &str) -> bool {
    if is_ssrf_blocked(url_str) {
        return true;
    }
    let Ok(parsed) = url::Url::parse(url_str) else { return true; };
    let Some(host) = parsed.host_str().map(|s| s.to_string()) else { return true; };
    // Known PS4 portal domains may be ISP-sinkholed in local DNS and are resolved via DoH in cf_bypass.
    if is_known_portal_host(&host) {
        return false;
    }
    let port = parsed.port_or_known_default().unwrap_or(443);
    let res = match tokio::time::timeout(
        Duration::from_secs(2),
        tokio::net::lookup_host((host.as_str(), port)),
    ).await {
        Ok(Ok(addrs)) => {
            let mut saw_any = false;
            for addr in addrs {
                saw_any = true;
                if is_ssrf_blocked_ip(addr.ip()) {
                    return true;
                }
            }
            !saw_any
        }
        // Fail closed on DNS failure / timeout to prevent unvalidated outbound probes
        _ => true,
    };
    res
}

pub fn is_allowed_auth_url(site: &str, url_str: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url_str.trim()) else { return false; };
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    let Some(host) = parsed.host_str() else { return false; };
    let h = host.to_ascii_lowercase();
    let allowed: &[&str] = match site.trim().to_ascii_lowercase().as_str() {
        "pshome" => &["pshome.org"],
        "rutracker" => &["rutracker.org", "rutracker.net", "rutracker.nl"],
        "dlpsgame" => &["dlpsgame.com", "dlpsgame.org"],
        "catorrent" => &["catorrent.net"],
        "ps4torrent" => &["ps4torrent.net"],
        "torfiles" => &["torfiles.ru"],
        "kofi" | "goldhen" => &["ko-fi.com"],
        "" => &[
            "pshome.org", "rutracker.org", "rutracker.net", "rutracker.nl",
            "dlpsgame.com", "dlpsgame.org", "catorrent.net", "ps4torrent.net",
            "torfiles.ru", "ko-fi.com",
        ],
        _ => return false,
    };
    allowed.iter().any(|d| h == *d || h.ends_with(&format!(".{d}")))
}

pub fn site_matches_host(site: &str, url_str: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url_str) else { return false; };
    let Some(host) = parsed.host_str() else { return false; };
    let h = host.to_ascii_lowercase();
    let expected = match site {
        "dlpsgame" => "dlpsgame.com",
        "catorrent" => "catorrent.net",
        "ps4torrent" => "ps4torrent.net",
        "torfiles" => "torfiles.ru",
        "pshome" => "pshome.org",
        "rutracker" => "rutracker.org",
        _ => return false,
    };
    h == expected || h.ends_with(&format!(".{expected}"))
}

async fn security_headers_mw(req: Request<axum::body::Body>, next: Next) -> Response {
    if !is_loopback_host(req.headers()) {
        return (StatusCode::FORBIDDEN, "Forbidden host").into_response();
    }
    let mut resp = next.run(req).await;
    let h = resp.headers_mut();
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    h.insert("x-frame-options", HeaderValue::from_static("DENY"));
    h.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    h.insert(
        "content-security-policy",
        HeaderValue::from_static("default-src 'self' data: blob:; img-src 'self' http://localhost:* http://127.0.0.1:* data: blob:; font-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; connect-src 'self' ws://127.0.0.1:* ws://localhost:*; worker-src 'self' blob:; media-src 'self' blob:"),
    );
    resp
}

pub fn start_server(
    rt: Arc<tokio::runtime::Runtime>,
    events_tx: broadcast::Sender<String>,
) -> (u16, String, WebState) {
    let token = format!("{:016x}{:016x}", rand::random::<u64>(), rand::random::<u64>());
    let state = WebState {
        ctrl: Arc::new(Mutex::new(None)),
        events_tx,
        token: token.clone(),
    };

    let st_c = state.clone();
    let port = rt.block_on(async move {
        let cors = CorsLayer::new()
            .allow_origin(tower_http::cors::AllowOrigin::predicate(|origin, _| {
                let s = origin.to_str().unwrap_or("");
                s.starts_with("http://127.0.0.1:") || s.starts_with("http://localhost:")
            }))
            .allow_methods([axum::http::Method::GET, axum::http::Method::POST, axum::http::Method::OPTIONS])
            .allow_headers([CONTENT_TYPE, axum::http::HeaderName::from_static("x-storm-token")]);

        let app = Router::new()
            .route("/", get(serve_index))
            .route("/styles.css", get(|| async { bytes_resp("text/css; charset=utf-8", UI_STYLES_CSS.as_bytes().to_vec()) }))
            .route("/fonts.css", get(|| async { bytes_resp("text/css; charset=utf-8", embedded_fonts::UI_FONTS_CSS.as_bytes().to_vec()) }))
            .route("/fonts/{name}", get(serve_font))
            .route("/storm_prism_runtime.js", get(|| async { bytes_resp("application/javascript; charset=utf-8", UI_STORM_PRISM_JS.as_bytes().to_vec()) }))
            .route("/storm_uniform_icon_grid.js", get(|| async { bytes_resp("application/javascript; charset=utf-8", UI_ICON_GRID_JS.as_bytes().to_vec()) }))
            .route("/i18n.js", get(|| async { bytes_resp("application/javascript; charset=utf-8", UI_I18N_JS.as_bytes().to_vec()) }))
            .route("/guide.js", get(|| async { bytes_resp("application/javascript; charset=utf-8", UI_GUIDE_JS.as_bytes().to_vec()) }))
            .route("/remote_play.js", get(|| async { bytes_resp("application/javascript; charset=utf-8", UI_REMOTE_PLAY_JS.as_bytes().to_vec()) }))
            .route("/app.js", get(|| async { bytes_resp("application/javascript; charset=utf-8", UI_APP_JS.as_bytes().to_vec()) }))
            .route("/assets/icon.png", get(|| async { bytes_resp("image/png", ICON_PNG.to_vec()) }))
            .route("/assets/icon_128.png", get(|| async { bytes_resp("image/png", ICON_128_PNG.to_vec()) }))
            .route("/favicon.ico", get(|| async { bytes_resp("image/png", ICON_128_PNG.to_vec()) }))
            .route("/logo.png", get(|| async { bytes_resp("image/png", LOGO_PNG.to_vec()) }))
            .route("/assets/screenshots/sender.png", get(|| async { bytes_resp("image/png", SHOT_SENDER.to_vec()) }))
            .route("/assets/screenshots/portals.png", get(|| async { bytes_resp("image/png", SHOT_PORTALS.to_vec()) }))
            .route("/assets/screenshots/goldhen.png", get(|| async { bytes_resp("image/png", SHOT_GOLDHEN.to_vec()) }))
            .route("/assets/screenshots/saves.png", get(|| async { bytes_resp("image/png", SHOT_SAVES.to_vec()) }))
            .route("/assets/screenshots/settings.png", get(|| async { bytes_resp("image/png", SHOT_SETTINGS.to_vec()) }))
            .route("/assets/screenshots/backport.png", get(|| async { bytes_resp("image/png", SHOT_BACKPORT.to_vec()) }))
            .route("/assets/screenshots/tour.png", get(|| async { bytes_resp("image/png", SHOT_TOUR.to_vec()) }))
            .route("/api/cmd", post(handle_cmd))
            .route("/api/events", get(handle_events))
            .route("/api/remoteplay/ws", get(handle_remoteplay_ws))
            .route("/api/pkg-icon/{id}", get(handle_pkg_icon))
            .route("/api/save-icon/{tid}", get(handle_save_icon))
            .route("/api/img-proxy", get(handle_img_proxy))
            .route("/api/title-cover", get(handle_title_cover))
            .layer(middleware::from_fn(security_headers_mw))
            .layer(cors)
            .with_state(st_c);

        let bind_res: std::io::Result<u16> = async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
            let port = listener.local_addr()?.port();
            tokio::spawn(async move {
                let _ = axum::serve(listener, app).await;
            });
            Ok(port)
        }
        .await;
        match bind_res {
            Ok(port) => port,
            Err(e) => {
                eprintln!("[web] failed to start local ui server: {e}");
                0
            }
        }
    });

    (port, token, state)
}

async fn serve_index(State(st): State<WebState>, Query(q): Query<TokenQuery>) -> Response {
    let mut r = bytes_resp("text/html; charset=utf-8", UI_INDEX_HTML.as_bytes().to_vec());
    if !st.token.is_empty() && ct_eq(&q.token, &st.token) {
        let ck = format!("storm_tok={}; Path=/; HttpOnly; SameSite=Strict", st.token);
        if let Ok(hv) = ck.parse() {
            r.headers_mut().insert(SET_COOKIE, hv);
        }
    }
    r
}

async fn handle_cmd(State(st): State<WebState>, hdrs: HeaderMap, Query(q): Query<TokenQuery>, Json(req): Json<CmdReq>) -> Response {
    if !check_auth(&hdrs, &q.token, &st.token) {
        return (StatusCode::UNAUTHORIZED, Json(IpcResponse::err("Unauthorized"))).into_response();
    }
    let ctrl_opt = st.ctrl.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some(ctrl) = ctrl_opt else {
        return (StatusCode::SERVICE_UNAVAILABLE, Json(IpcResponse::err("Controller not ready"))).into_response();
    };
    let resp = ctrl.handle_cmd(&req.cmd, req.payload).await;
    Json(resp).into_response()
}

async fn handle_events(State(st): State<WebState>, hdrs: HeaderMap, Query(q): Query<TokenQuery>) -> Response {
    if !check_auth(&hdrs, &q.token, &st.token) {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    let rx = st.events_tx.subscribe();
    let ctrl_ref = st.ctrl.clone();
    let stream = unfold((rx, ctrl_ref), |(mut rx, ctrl_ref)| async move {
        loop {
            match rx.recv().await {
                Ok(msg) => return Some((Ok::<Event, Infallible>(Event::default().data(msg)), (rx, ctrl_ref))),
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    let ctrl_opt = ctrl_ref.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    if let Some(ctrl) = ctrl_opt {
                        let snap = serde_json::json!({ "type": "state", "data": ctrl.snapshot() }).to_string();
                        return Some((Ok::<Event, Infallible>(Event::default().data(snap)), (rx, ctrl_ref)));
                    }
                    continue;
                }
                Err(_) => return None,
            }
        }
    });
    Sse::new(stream).keep_alive(KeepAlive::default()).into_response()
}

async fn handle_pkg_icon(
    State(st): State<WebState>,
    hdrs: HeaderMap,
    Query(q): Query<TokenQuery>,
    AxPath(id): AxPath<String>,
) -> Response {
    if !check_auth(&hdrs, &q.token, &st.token) {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    let ctrl_opt = st.ctrl.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(ctrl) = ctrl_opt {
        if let Some(bytes) = ctrl.get_pkg_icon_or_cached(&id) {
            let ct = if bytes.starts_with(b"\xff\xd8") {
                "image/jpeg"
            } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
                "image/webp"
            } else {
                "image/png"
            };
            return bytes_resp(ct, bytes);
        }
    }
    bytes_resp("image/png", ICON_128_PNG.to_vec())
}

async fn serve_font(AxPath(name): AxPath<String>) -> Response {
    let key = format!("/fonts/{name}");
    if let Some(bytes) = embedded_fonts::get_font(&key) {
        return Response::builder()
            .status(StatusCode::OK)
            .header(CONTENT_TYPE, "font/woff2")
            .header(CACHE_CONTROL, "public, max-age=86400")
            .body(axum::body::Body::from(bytes.to_vec()))
            .unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Response error").into_response());
    }
    (StatusCode::NOT_FOUND, "Font not found").into_response()
}

fn detect_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() < 12 { return None; }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") { Some("image/png") }
    else if bytes.starts_with(b"\xff\xd8\xff") { Some("image/jpeg") }
    else if &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" { Some("image/webp") }
    else if bytes.starts_with(b"GIF8") { Some("image/gif") }
    else { None }
}

fn img_cached_resp(ct: &'static str, bytes: Vec<u8>) -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, ct)
        .header(CACHE_CONTROL, "public, max-age=604800")
        .body(axum::body::Body::from(bytes))
        .unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Response error").into_response())
}

async fn fetch_and_cache_portal_img(u: &str, site: &str, cookie: &str, cache_file: Option<&std::path::Path>) -> Option<(&'static str, Vec<u8>)> {
    if is_img_failed_cached(u) {
        return None;
    }
    let parsed_host = url::Url::parse(u).ok().and_then(|p| p.host_str().map(|h| h.to_ascii_lowercase())).unwrap_or_default();
    let is_cf_host = !parsed_host.is_empty() && cf_bypass::is_cf_edge_preferred_host(&parsed_host);
    let _permit = if is_cf_host {
        cf_img_sem().acquire().await.ok()?
    } else {
        img_proxy_sem().acquire().await.ok()?
    };
    if is_img_failed_cached(u) {
        return None;
    }
    let referer = match site {
        "dlpsgame" => "https://dlpsgame.com/",
        "catorrent" => "https://catorrent.net/",
        "ps4torrent" => "https://ps4torrent.net/",
        "torfiles" => "https://torfiles.ru/",
        "pshome" => "https://pshome.org/",
        _ => "",
    };
    let ua = cf_bypass::DEFAULT_UA;
    let mut extra: Vec<(&str, &str)> = vec![("User-Agent", ua)];
    if !referer.is_empty() { extra.push(("Referer", referer)); }
    if !cookie.trim().is_empty() && site_matches_host(site, u) {
        extra.push(("Cookie", cookie.trim()));
    }
    let save_and_return = |bytes: Vec<u8>| -> Option<(&'static str, Vec<u8>)> {
        let ct = detect_image_mime(&bytes)?;
        if let Some(cf) = cache_file {
            let cf_owned = cf.to_path_buf();
            let bytes_clone = bytes.clone();
            tokio::spawn(async move {
                let _ = tokio::task::spawn_blocking(move || {
                    let _ = crate::storage::atomic_write(&cf_owned, &bytes_clone);
                }).await;
            });
        }
        Some((ct, bytes))
    };

    // Cloudflare-hosted cover images > 16-24 KB stall on single-stream GET under ISP TSPU;
    // Range-stitched 12 KB chunks with dedicated CF semaphore prevent socket exhaustion.
    if is_cf_host {
        if let Ok(parsed) = url::Url::parse(u) {
            if parsed.scheme() == "https" {
                let mut path_q = parsed.path().to_string();
                if path_q.is_empty() { path_q.push('/'); }
                if let Some(q) = parsed.query() {
                    path_q.push('?');
                    path_q.push_str(q);
                }
                if let Ok(Ok(bytes)) = tokio::time::timeout(
                    Duration::from_millis(4500),
                    cf_bypass::cf_https_get_range_stitched_with_headers(&parsed_host, &path_q, &extra, 12_288),
                ).await {
                    if let Some(res) = save_and_return(bytes) {
                        return Some(res);
                    }
                }
            }
        }
    }

    if let Ok(Ok((200, bytes))) = tokio::time::timeout(
        Duration::from_millis(4500),
        cf_bypass::smart_fetch_bytes(u, &extra, "", true, 4),
    ).await {
        if let Some(res) = save_and_return(bytes) {
            return Some(res);
        }
    }
    mark_img_failed(u.to_string());
    None
}

async fn handle_img_proxy(State(st): State<WebState>, hdrs: HeaderMap, Query(q): Query<ImgProxyQuery>) -> Response {
    if !check_auth(&hdrs, &q.token, &st.token) {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    let u = q.url.trim();
    let tid = q.tid.trim().to_ascii_uppercase();
    let title = q.title.trim();
    let (cookie, cache_dir) = {
        let g = st.ctrl.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = g.as_ref() {
            let ck = if !u.is_empty() && site_matches_host(&q.site, u) { c.get_site_cookie(&q.site) } else { String::new() };
            (ck, Some(c.icons_cache_dir()))
        } else {
            (String::new(), None)
        }
    };
    if (u.starts_with("https://") || u.starts_with("http://")) && !is_ssrf_blocked_async(u).await {
        let hash = format!("{:x}", Sha1::digest(u.as_bytes()));
        let cache_file = cache_dir.as_ref().map(|d| d.join(format!("portal_{hash}.img")));
        if let Some(ref cf) = cache_file {
            let cf_c = cf.clone();
            if let Ok(Ok(cached)) = tokio::task::spawn_blocking(move || std::fs::read(&cf_c)).await {
                if let Some(ct) = detect_image_mime(&cached) {
                    return img_cached_resp(ct, cached);
                }
            }
        }
        if let Some((ct, bytes)) = fetch_and_cache_portal_img(u, &q.site, &cookie, cache_file.as_deref()).await {
            return img_cached_resp(ct, bytes);
        }
    }
    // Fallback chain: CUSA disk cache -> Sony Orbis TMDB/OrbisPatches -> PS Store Chihiro -> Steam Store
    if let Some(ref cdir) = cache_dir {
        let valid_tid = tid.len() == 9 && tid.starts_with("CUSA") && tid[4..].chars().all(|c| c.is_ascii_digit());
        if valid_tid {
            let p = cdir.join(format!("{tid}.png"));
            if let Ok(Ok(cached)) = tokio::task::spawn_blocking(move || std::fs::read(&p)).await {
                if let Some(ct) = detect_image_mime(&cached) {
                    return img_cached_resp(ct, cached);
                }
            }
            if let Ok(_permit) = img_proxy_sem().acquire().await {
                if let Ok(Some(bytes)) = tokio::time::timeout(
                    Duration::from_millis(4500),
                    pkg::fetch_online_cover_png(&tid, cdir),
                ).await {
                    if let Some(ct) = detect_image_mime(&bytes) {
                        return img_cached_resp(ct, bytes);
                    }
                }
            }
        }
        if !title.is_empty() {
            let norm_t = portals::clean_game_title(title);
            let hash_src = if norm_t.len() >= 3 { norm_t.as_str() } else { title };
            let rt_hash = format!("{:x}", Sha1::digest(hash_src.to_ascii_lowercase().as_bytes()));
            let rt_cache = cdir.join(format!("rt_{rt_hash}.img"));
            let rt_cache_read = rt_cache.clone();
            if let Ok(Ok(cached)) = tokio::task::spawn_blocking(move || std::fs::read(&rt_cache_read)).await {
                if let Some(ct) = detect_image_mime(&cached) {
                    return img_cached_resp(ct, cached);
                }
            }
            let fail_key = format!("rt:{rt_hash}");
            if !is_img_failed_cached(&fail_key) {
                let pss_hit = if let Ok(_permit) = img_proxy_sem().acquire().await {
                    tokio::time::timeout(
                        Duration::from_millis(4500),
                        pkg::fetch_psstore_cover_by_title(title, &rt_cache),
                    ).await.ok().flatten()
                } else { None };
                if let Some(bytes) = pss_hit {
                    if let Some(ct) = detect_image_mime(&bytes) {
                        return img_cached_resp(ct, bytes);
                    }
                }
                let steam_hit = if let Ok(_permit) = img_proxy_sem().acquire().await {
                    tokio::time::timeout(
                        Duration::from_millis(4000),
                        pkg::fetch_steam_cover_by_title(title, &rt_cache),
                    ).await.ok().flatten()
                } else { None };
                if let Some(bytes) = steam_hit {
                    if let Some(ct) = detect_image_mime(&bytes) {
                        return img_cached_resp(ct, bytes);
                    }
                }
                mark_img_failed(fail_key);
            }
        }
    }
    bytes_resp("image/png", ICON_128_PNG.to_vec())
}

async fn handle_title_cover(State(st): State<WebState>, hdrs: HeaderMap, Query(q): Query<TitleCoverQuery>) -> Response {
    if !check_auth(&hdrs, &q.token, &st.token) {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    let tid = q.tid.trim().to_ascii_uppercase();
    let title = q.title.trim();
    let cache_dir = {
        let g = st.ctrl.lock().unwrap_or_else(|e| e.into_inner());
        g.as_ref().map(|c| c.icons_cache_dir())
    };
    let Some(cdir) = cache_dir else {
        return bytes_resp("image/png", ICON_128_PNG.to_vec());
    };
    let valid_tid = tid.len() == 9 && tid.starts_with("CUSA") && tid[4..].chars().all(|c| c.is_ascii_digit());
    if valid_tid {
        let p = cdir.join(format!("{tid}.png"));
        if let Ok(Ok(cached)) = tokio::task::spawn_blocking(move || std::fs::read(&p)).await {
            if let Some(ct) = detect_image_mime(&cached) {
                return img_cached_resp(ct, cached);
            }
        }
    }
    let norm_t = portals::clean_game_title(title);
    let key_src = if valid_tid { tid.as_str() } else if norm_t.len() >= 3 { norm_t.as_str() } else { title };
    if key_src.is_empty() {
        return bytes_resp("image/png", ICON_128_PNG.to_vec());
    }
    let rt_hash = format!("{:x}", Sha1::digest(key_src.to_ascii_lowercase().as_bytes()));
    let rt_cache = cdir.join(format!("rt_{rt_hash}.img"));
    let rt_cache_read = rt_cache.clone();
    if let Ok(Ok(cached)) = tokio::task::spawn_blocking(move || std::fs::read(&rt_cache_read)).await {
        if let Some(ct) = detect_image_mime(&cached) {
            return img_cached_resp(ct, cached);
        }
    }
    let fail_key = format!("rt:{rt_hash}");
    if is_img_failed_cached(&fail_key) {
        return bytes_resp("image/png", ICON_128_PNG.to_vec());
    }
    if let Some(cover_url) = portals::lookup_cached_cover_url(&tid, title) {
        if !is_ssrf_blocked_async(&cover_url).await {
            let site_hint = ["dlpsgame", "catorrent", "ps4torrent", "torfiles", "pshome"]
                .into_iter()
                .find(|s| site_matches_host(s, &cover_url))
                .unwrap_or("");
            let cookie = {
                let g = st.ctrl.lock().unwrap_or_else(|e| e.into_inner());
                g.as_ref()
                    .filter(|_| site_matches_host(site_hint, &cover_url))
                    .map(|c| c.get_site_cookie(site_hint))
                    .unwrap_or_default()
            };
            if let Some((ct, bytes)) = fetch_and_cache_portal_img(&cover_url, site_hint, &cookie, Some(&rt_cache)).await {
                return img_cached_resp(ct, bytes);
            }
        }
    }
    if valid_tid {
        let tid_hit = if let Ok(_permit) = img_proxy_sem().acquire().await {
            tokio::time::timeout(
                Duration::from_millis(7000),
                pkg::fetch_online_cover_png(&tid, &cdir),
            ).await.ok().flatten()
        } else { None };
        if let Some(bytes) = tid_hit {
            if let Some(ct) = detect_image_mime(&bytes) {
                return img_cached_resp(ct, bytes);
            }
        }
    }
    if !title.is_empty() {
        let pss_hit = if let Ok(_permit) = img_proxy_sem().acquire().await {
            tokio::time::timeout(
                Duration::from_millis(5000),
                pkg::fetch_psstore_cover_by_title(title, &rt_cache),
            ).await.ok().flatten()
        } else { None };
        if let Some(bytes) = pss_hit {
            if let Some(ct) = detect_image_mime(&bytes) {
                return img_cached_resp(ct, bytes);
            }
        }
        let steam_hit = if let Ok(_permit) = img_proxy_sem().acquire().await {
            tokio::time::timeout(
                Duration::from_millis(5000),
                pkg::fetch_steam_cover_by_title(title, &rt_cache),
            ).await.ok().flatten()
        } else { None };
        if let Some(bytes) = steam_hit {
            if let Some(ct) = detect_image_mime(&bytes) {
                return img_cached_resp(ct, bytes);
            }
        }
    }
    mark_img_failed(fail_key);
    bytes_resp("image/png", ICON_128_PNG.to_vec())
}

async fn handle_save_icon(
    State(st): State<WebState>,
    hdrs: HeaderMap,
    Query(q): Query<TokenQuery>,
    AxPath(tid): AxPath<String>,
) -> Response {
    if !check_auth(&hdrs, &q.token, &st.token) {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    let ctrl_opt = st.ctrl.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(ctrl) = ctrl_opt {
        if let Some(bytes) = ctrl.get_save_icon(&tid) {
            return bytes_resp("image/png", bytes);
        }
    }
    bytes_resp("image/png", ICON_128_PNG.to_vec())
}

async fn handle_remoteplay_ws(
    State(st): State<WebState>,
    hdrs: HeaderMap,
    Query(q): Query<TokenQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    if !check_auth(&hdrs, &q.token, &st.token) {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    let ctrl_opt = st.ctrl.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some(ctrl) = ctrl_opt else {
        return (StatusCode::SERVICE_UNAVAILABLE, "Controller not ready").into_response();
    };
    let rp = ctrl.remote_play();
    ws.on_upgrade(move |socket| serve_remoteplay_socket(socket, rp))
        .into_response()
}

async fn serve_remoteplay_socket(socket: WebSocket, rp: Arc<crate::services::remote_play::RemotePlayManager>) {
    let (mut sink, mut stream) = socket.split();
    let mut rx = rp.subscribe_ws();

    // Send immediate status snapshot + cached SPS/PPS header (and trigger fresh IDR if already streaming)
    let st = rp.status();
    let st_msg = crate::services::remote_play::takion::make_ws_json_frame(&json!({
        "type": "status",
        "status": st,
    }));
    if sink.send(WsMessage::Binary(st_msg.into())).await.is_err() {
        return;
    }
    if st.state == "streaming" {
        if let Some((w, h, _hdr)) = rp.cached_video_header() {
            let cfg_msg = crate::services::remote_play::takion::make_ws_json_frame(&json!({
                "type": "config",
                "width": w,
                "height": h,
                "fps": st.fps,
                "bitrateKbps": st.bitrate_kbps,
                "audioRate": 48000,
                "audioChannels": 2,
                "serverType": st.server_type,
            }));
            let _ = sink.send(WsMessage::Binary(cfg_msg.into())).await;
        }
        rp.request_idr();
    }

    let rp_in = Arc::clone(&rp);
    let recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = stream.next().await {
            match msg {
                WsMessage::Binary(b) => {
                    if !b.is_empty() {
                        match b[0] {
                            0x10 => rp_in.update_ds4_from_ws(&b),
                            0x11 => {
                                if let Ok(txt) = std::str::from_utf8(&b[1..]) {
                                    rp_in.handle_ws_control_json(txt);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                WsMessage::Text(txt) => {
                    rp_in.handle_ws_control_json(txt.as_str());
                }
                WsMessage::Close(_) => break,
                _ => {}
            }
        }
    });

    let mut need_keyframe = false;
    loop {
        match rx.recv().await {
            Ok(pkt) => {
                // Backpressure recovery: after a channel lag, drop non-keyframe video deltas until next IDR
                if need_keyframe && pkt.len() >= 2 && pkt[0] == 0x01 && (pkt[1] & 1) == 0 {
                    continue;
                }
                if need_keyframe && pkt.len() >= 2 && pkt[0] == 0x01 && (pkt[1] & 1) != 0 {
                    need_keyframe = false;
                }
                if sink.send(WsMessage::Binary((*pkt).clone().into())).await.is_err() {
                    break;
                }
            }
            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                need_keyframe = true;
                rp.request_idr();
            }
            Err(_) => break,
        }
    }
    recv_task.abort();
}
