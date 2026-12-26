//! Local axum HTTP + SSE server powering both Windows WebView2 and Android WebView shells.
use std::convert::Infallible;
use std::sync::{Arc, Mutex};

use axum::extract::{Path as AxPath, Query, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, Request, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::stream::unfold;
use serde::Deserialize;
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use tokio::sync::broadcast;
use tower_http::cors::CorsLayer;

use crate::embedded_fonts;
use crate::ipc::{AppController, IpcResponse};
use crate::services::cf_bypass;

const UI_INDEX_HTML: &str = include_str!("../ui/index.html");
const UI_STYLES_CSS: &str = include_str!("../ui/styles.css");
const UI_I18N_JS: &str = include_str!("../ui/i18n.js");
const UI_GUIDE_JS: &str = include_str!("../ui/guide.js");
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
    url: String,
    #[serde(default)]
    site: String,
}

fn check_auth(hdrs: &HeaderMap, q_tok: &str, expected: &str) -> bool {
    if q_tok == expected { return true; }
    if let Some(h) = hdrs.get("x-storm-token").and_then(|v| v.to_str().ok()) {
        if h == expected { return true; }
    }
    if let Some(ck) = hdrs.get(COOKIE).and_then(|v| v.to_str().ok()) {
        for part in ck.split(';') {
            let t = part.trim();
            if let Some(val) = t.strip_prefix("storm_tok=") {
                if val == expected { return true; }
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
        .unwrap()
}

fn is_loopback_host(hdrs: &HeaderMap) -> bool {
    let Some(host) = hdrs.get("host").and_then(|v| v.to_str().ok()) else { return true; };
    let h = host.split(':').next().unwrap_or("").trim().to_ascii_lowercase();
    h == "127.0.0.1" || h == "localhost" || h == "[::1]" || h.is_empty()
}

fn is_ssrf_blocked(url_str: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url_str) else { return true; };
    let Some(host) = parsed.host_str() else { return true; };
    let low = host.to_ascii_lowercase();
    if low == "localhost" || low == "127.0.0.1" || low == "::1" || low == "0.0.0.0" {
        return true;
    }
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local() || v4.is_unspecified(),
            std::net::IpAddr::V6(v6) => v6.is_loopback() || v6.is_unspecified(),
        };
    }
    false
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
        HeaderValue::from_static("default-src 'self' data: blob:; img-src 'self' data: blob:; font-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; connect-src 'self'"),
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
            .route("/i18n.js", get(|| async { bytes_resp("application/javascript; charset=utf-8", UI_I18N_JS.as_bytes().to_vec()) }))
            .route("/guide.js", get(|| async { bytes_resp("application/javascript; charset=utf-8", UI_GUIDE_JS.as_bytes().to_vec()) }))
            .route("/app.js", get(|| async { bytes_resp("application/javascript; charset=utf-8", UI_APP_JS.as_bytes().to_vec()) }))
            .route("/assets/icon.png", get(|| async { bytes_resp("image/png", ICON_PNG.to_vec()) }))
            .route("/assets/icon_128.png", get(|| async { bytes_resp("image/png", ICON_128_PNG.to_vec()) }))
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
            .route("/api/pkg-icon/{id}", get(handle_pkg_icon))
            .route("/api/save-icon/{tid}", get(handle_save_icon))
            .route("/api/img-proxy", get(handle_img_proxy))
            .layer(middleware::from_fn(security_headers_mw))
            .layer(cors)
            .with_state(st_c);

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind local ui server");
        let port = listener.local_addr().expect("local addr").port();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        port
    });

    (port, token, state)
}

async fn serve_index(State(st): State<WebState>, Query(q): Query<TokenQuery>) -> Response {
    let mut r = bytes_resp("text/html; charset=utf-8", UI_INDEX_HTML.as_bytes().to_vec());
    if q.token == st.token || !st.token.is_empty() {
        let ck = format!("storm_tok={}; Path=/; SameSite=Strict", st.token);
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
    let stream = unfold(rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(msg) => return Some((Ok::<Event, Infallible>(Event::default().data(msg)), rx)),
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => return None,
            }
        }
    });
    Sse::new(stream).keep_alive(KeepAlive::default()).into_response()
}

async fn handle_pkg_icon(State(st): State<WebState>, AxPath(id): AxPath<String>) -> Response {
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
            .unwrap();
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

async fn handle_img_proxy(State(st): State<WebState>, Query(q): Query<ImgProxyQuery>) -> Response {
    let u = q.url.trim();
    if !(u.starts_with("https://") || u.starts_with("http://")) || is_ssrf_blocked(u) {
        return bytes_resp("image/png", ICON_128_PNG.to_vec());
    }
    let (cookie, cache_dir) = {
        let g = st.ctrl.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = g.as_ref() {
            (c.get_site_cookie(&q.site), Some(c.icons_cache_dir()))
        } else {
            (String::new(), None)
        }
    };
    let hash = format!("{:x}", Sha1::digest(u.as_bytes()));
    let cache_file = cache_dir.as_ref().map(|d| d.join(format!("portal_{hash}.img")));
    if let Some(ref cf) = cache_file {
        if let Ok(cached) = std::fs::read(cf) {
            if let Some(ct) = detect_image_mime(&cached) {
                return Response::builder()
                    .status(StatusCode::OK)
                    .header(CONTENT_TYPE, ct)
                    .header(CACHE_CONTROL, "public, max-age=604800")
                    .body(axum::body::Body::from(cached))
                    .unwrap();
            }
        }
    }

    let referer = match q.site.as_str() {
        "dlpsgame" => "https://dlpsgame.com/",
        "catorrent" => "https://catorrent.net/",
        "ps4torrent" => "https://ps4torrent.net/",
        "torfiles" => "https://torfiles.ru/",
        "pshome" => "https://pshome.org/",
        _ => "",
    };
    let ua = cf_bypass::DEFAULT_UA;
    static IMG_PROXY_CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    let client = IMG_PROXY_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .pool_max_idle_per_host(8)
            .pool_idle_timeout(std::time::Duration::from_secs(90))
            .tcp_nodelay(true)
            .connect_timeout(std::time::Duration::from_secs(4))
            .timeout(std::time::Duration::from_secs(6))
            .build()
            .unwrap_or_default()
    });
    {
        let mut req = client.get(u).header(reqwest::header::USER_AGENT, ua);
        if !referer.is_empty() {
            req = req.header(reqwest::header::REFERER, referer);
        }
        if !cookie.trim().is_empty() {
            req = req.header(reqwest::header::COOKIE, cookie.trim());
        }
        if let Ok(resp) = req.send().await {
            if resp.status().is_success() {
                if let Ok(bytes) = resp.bytes().await {
                    if let Some(ct) = detect_image_mime(&bytes) {
                        if let Some(ref cf) = cache_file {
                            if let Some(par) = cf.parent() { let _ = std::fs::create_dir_all(par); }
                            let _ = std::fs::write(cf, &bytes);
                        }
                        return Response::builder()
                            .status(StatusCode::OK)
                            .header(CONTENT_TYPE, ct)
                            .header(CACHE_CONTROL, "public, max-age=604800")
                            .body(axum::body::Body::from(bytes.to_vec()))
                            .unwrap();
                    }
                }
            }
        }
    }
    // Fallback via Cloudflare TLS-split bypass (for pshome.org / dlpsgame.com / blocked CDNs)
    let mut extra: Vec<(&str, &str)> = vec![("User-Agent", ua)];
    if !referer.is_empty() { extra.push(("Referer", referer)); }
    if !cookie.trim().is_empty() { extra.push(("Cookie", cookie.trim())); }
    if let Ok((200, bytes)) = cf_bypass::smart_fetch_bytes(u, &extra, "", true, 8).await {
        if let Some(ct) = detect_image_mime(&bytes) {
            if let Some(ref cf) = cache_file {
                if let Some(par) = cf.parent() { let _ = std::fs::create_dir_all(par); }
                let _ = std::fs::write(cf, &bytes);
            }
            return Response::builder()
                .status(StatusCode::OK)
                .header(CONTENT_TYPE, ct)
                .header(CACHE_CONTROL, "public, max-age=604800")
                .body(axum::body::Body::from(bytes))
                .unwrap();
        }
    }
    bytes_resp("image/png", ICON_128_PNG.to_vec())
}

async fn handle_save_icon(State(st): State<WebState>, AxPath(tid): AxPath<String>) -> Response {
    let ctrl_opt = st.ctrl.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(ctrl) = ctrl_opt {
        if let Some(bytes) = ctrl.get_save_icon(&tid) {
            return bytes_resp("image/png", bytes);
        }
    }
    let _ = json!({});
    bytes_resp("image/png", ICON_128_PNG.to_vec())
}
