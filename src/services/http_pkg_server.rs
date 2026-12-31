//! High-speed HTTP/1.1 Range Streaming Server for PS4 PKG installation.
//! Features:
//! - VirtualPkgEntry supporting plain files, virtual Split-PKG merge (`_0.pkg`, `_1.pkg`, ...),
//!   Zero-Temp uncompressed Store-ZIP entries, and Proxy HTTP URL relay
//! - Accurate max-offset progress tracking (no Range probe overcount) + EWMA speed
//! - Per-request buffer capped to `content_len.clamp(4096, CHUNK_SIZE)`
//! - `TCP_NODELAY` on every accepted socket via `NoDelayListener`
//! - `GET /api/catalog` endpoint for `STORM PS4 PKG INSTALLER 2.1.0` TV browser
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::Result;
use axum::extract::{Path as AxPath, State};
use axum::http::header::{ACCEPT_RANGES, CONNECTION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use futures_util::StreamExt;
use serde::Serialize;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::net::{TcpListener, TcpStream};

const CHUNK_SIZE: usize = 4 * 1024 * 1024; // 4 MB wire-speed cap

#[derive(Debug, Clone)]
pub enum PkgSource {
    File(PathBuf),
    SplitFiles(Vec<(PathBuf, u64)>),
    ZipStoreEntry { archive: PathBuf, data_offset: u64, data_len: u64 },
    ProxyUrl { url: String, total_len: u64, cookie: String },
}

#[derive(Debug, Clone)]
pub struct VirtualPkgEntry {
    pub id: String,
    pub title: String,
    pub title_id: String,
    pub category: String,
    pub file_name: String,
    pub total_bytes: u64,
    pub source: PkgSource,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogItemJson {
    pub id: String,
    pub title: String,
    pub title_id: String,
    pub category: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct ServeTelemetry {
    pub bytes_sent: u64,
    pub max_offset_reached: u64,
    pub total_bytes: u64,
    pub started_at: Instant,
    pub last_activity: Instant,
    pub last_sample_at: Instant,
    pub last_sample_bytes: u64,
    pub ewma_bps: f64,
}

#[derive(Clone, Default)]
pub struct HttpPkgServerState {
    entries: Arc<Mutex<HashMap<String, VirtualPkgEntry>>>,
    catalog: Arc<Mutex<HashMap<String, VirtualPkgEntry>>>,
    telemetry: Arc<Mutex<HashMap<String, ServeTelemetry>>>,
    hits: Arc<Mutex<HashMap<String, u64>>>,
    listen_port: Arc<Mutex<u16>>,
}

/// RFC 3986 path-segment percent-encoding (encodes space as `%20`, NEVER `+`, for PS4 libSceHttp/BGFT parity).
pub fn encode_url_path_segment(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 16);
    for &b in raw.as_bytes() {
        let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~');
        if unreserved {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

struct NoDelayListener(TcpListener);

impl axum::serve::Listener for NoDelayListener {
    type Io = TcpStream;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            match self.0.accept().await {
                Ok((stream, addr)) => {
                    let _ = stream.set_nodelay(true);
                    return (stream, addr);
                }
                Err(_) => {
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                }
            }
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        self.0.local_addr()
    }
}

/// Virtual contiguous `Read + Seek` over multi-part Split-PKG files (`_0.pkg`, `_1.pkg`, ...).
pub struct SplitPkgReader {
    parts: Vec<(PathBuf, u64)>,
    total_len: u64,
    pos: u64,
    cur_idx: Option<usize>,
    cur_file: Option<std::fs::File>,
}

impl SplitPkgReader {
    pub fn new(parts: Vec<(PathBuf, u64)>) -> Self {
        let total_len = parts.iter().map(|(_, s)| *s).sum();
        Self { parts, total_len, pos: 0, cur_idx: None, cur_file: None }
    }

    fn locate_part(&self, offset: u64) -> Option<(usize, u64, u64)> {
        let mut base = 0u64;
        for (i, (_, sz)) in self.parts.iter().enumerate() {
            if offset < base + *sz {
                return Some((i, offset - base, *sz));
            }
            base += *sz;
        }
        None
    }
}

impl Read for SplitPkgReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.total_len || buf.is_empty() {
            return Ok(0);
        }
        let Some((idx, inner_off, part_sz)) = self.locate_part(self.pos) else {
            return Ok(0);
        };
        if self.cur_idx != Some(idx) {
            let f = std::fs::File::open(&self.parts[idx].0)?;
            self.cur_file = Some(f);
            self.cur_idx = Some(idx);
        }
        let f = self.cur_file.as_mut().unwrap();
        f.seek(SeekFrom::Start(inner_off))?;
        let avail = (part_sz - inner_off).min(buf.len() as u64) as usize;
        let n = f.read(&mut buf[..avail])?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for SplitPkgReader {
    fn seek(&mut self, style: SeekFrom) -> std::io::Result<u64> {
        let next = match style {
            SeekFrom::Start(v) => v as i128,
            SeekFrom::End(v) => self.total_len as i128 + v as i128,
            SeekFrom::Current(v) => self.pos as i128 + v as i128,
        };
        if next < 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "negative seek"));
        }
        self.pos = (next as u64).min(self.total_len);
        Ok(self.pos)
    }
}

/// Virtual `Read + Seek` over an uncompressed Store entry inside a `.zip` archive (Zero-Temp!).
pub struct ZipSliceReader {
    file: std::fs::File,
    base: u64,
    len: u64,
    pos: u64,
}

impl ZipSliceReader {
    pub fn open(archive: &Path, data_offset: u64, data_len: u64) -> std::io::Result<Self> {
        let file = std::fs::File::open(archive)?;
        Ok(Self { file, base: data_offset, len: data_len, pos: 0 })
    }
}

impl Read for ZipSliceReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.len || buf.is_empty() {
            return Ok(0);
        }
        self.file.seek(SeekFrom::Start(self.base + self.pos))?;
        let avail = (self.len - self.pos).min(buf.len() as u64) as usize;
        let n = self.file.read(&mut buf[..avail])?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for ZipSliceReader {
    fn seek(&mut self, style: SeekFrom) -> std::io::Result<u64> {
        let next = match style {
            SeekFrom::Start(v) => v as i128,
            SeekFrom::End(v) => self.len as i128 + v as i128,
            SeekFrom::Current(v) => self.pos as i128 + v as i128,
        };
        if next < 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "negative seek"));
        }
        self.pos = (next as u64).min(self.len);
        Ok(self.pos)
    }
}

pub struct HttpPkgServer {
    pub port: u16,
    state: HttpPkgServerState,
}

impl HttpPkgServer {
    pub async fn start(preferred_port: u16) -> Result<Self> {
        let state = HttpPkgServerState::default();
        let app = Router::new()
            .route("/pkg/{id}/{filename}", get(serve_pkg_get).head(serve_pkg_head))
            .route("/pkg/{id}", get(serve_pkg_get_simple).head(serve_pkg_head_simple))
            .route("/api/catalog", get(serve_catalog))
            .route("/health", get(|| async { "OK" }))
            .route("/bench/{mb}", get(serve_bench))
            .with_state(state.clone());

        let mut bound = TcpListener::bind(("0.0.0.0", preferred_port)).await.ok();
        if bound.is_none() {
            // Stay inside firewall-covered range 12815-12820 before falling back to ephemeral port 0
            for alt in 12815u16..=12820u16 {
                if let Ok(l) = TcpListener::bind(("0.0.0.0", alt)).await {
                    bound = Some(l);
                    break;
                }
            }
        }
        let listener = match bound {
            Some(l) => l,
            None => TcpListener::bind(("0.0.0.0", 0)).await?,
        };
        let port = listener.local_addr()?.port();
        *state.listen_port.lock().unwrap_or_else(|e| e.into_inner()) = port;

        let nodelay = NoDelayListener(listener);
        tokio::spawn(async move {
            let _ = axum::serve(nodelay, app).await;
        });
        Ok(Self { port, state })
    }

    pub fn register_file(&self, id: &str, path: &Path) -> String {
        let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("package.pkg").to_string();
        let total = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        let entry = VirtualPkgEntry {
            id: id.to_string(),
            title: fname.clone(),
            title_id: String::new(),
            category: "GAME".into(),
            file_name: fname.clone(),
            total_bytes: total,
            source: PkgSource::File(path.to_path_buf()),
        };
        self.register_entry(entry)
    }

    pub fn register_entry(&self, entry: VirtualPkgEntry) -> String {
        let encoded_name = encode_url_path_segment(&entry.file_name);
        let id = entry.id.clone();
        self.state.entries.lock().unwrap_or_else(|e| e.into_inner()).insert(id.clone(), entry);
        self.state.hits.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        format!("/pkg/{id}/{encoded_name}")
    }

    pub fn get_hit_count(&self, id: &str) -> u64 {
        self.state.hits.lock().unwrap_or_else(|e| e.into_inner()).get(id).copied().unwrap_or(0)
    }

    pub fn set_catalog_entry(&self, entry: VirtualPkgEntry) {
        self.state.catalog.lock().unwrap_or_else(|e| e.into_inner()).insert(entry.id.clone(), entry);
    }

    pub fn clear_catalog(&self) {
        self.state.catalog.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    pub fn remove_catalog_entry(&self, id: &str) {
        self.state.catalog.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
    }

    pub fn url_for(&self, local_ip: &str, id: &str, path: &Path) -> String {
        let rel = self.register_file(id, path);
        format!("http://{local_ip}:{}{rel}", self.port)
    }

    pub fn url_for_entry(&self, local_ip: &str, entry: VirtualPkgEntry) -> String {
        let rel = self.register_entry(entry);
        format!("http://{local_ip}:{}{rel}", self.port)
    }

    /// Returns `(progress_bytes_max_offset, total_bytes, ewma_speed_bps, idle_sec)`.
    pub fn get_telemetry(&self, id: &str) -> Option<(u64, u64, u64, f64)> {
        let g = self.state.telemetry.lock().unwrap_or_else(|e| e.into_inner());
        let t = g.get(id)?;
        let idle_sec = t.last_activity.elapsed().as_secs_f64();
        let prog_bytes = t.max_offset_reached.min(t.total_bytes);
        let speed = if idle_sec > 3.0 { 0 } else { t.ewma_bps.max(0.0) as u64 };
        Some((prog_bytes, t.total_bytes, speed, idle_sec))
    }

    pub fn remove_file(&self, id: &str) {
        self.state.entries.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
        self.state.telemetry.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
        self.state.hits.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
    }
}

/// Enumerate all non-loopback local IPv4 addresses (including Direct Ethernet 169.254.x.x APIPA).
pub fn list_local_ipv4_addrs() -> Vec<std::net::Ipv4Addr> {
    let mut out = Vec::new();
    if let Ok(ifas) = local_ip_address::list_afinet_netifas() {
        for (_name, ip) in ifas {
            if let std::net::IpAddr::V4(v4) = ip {
                if !v4.is_loopback() && !v4.is_unspecified() && !out.contains(&v4) {
                    out.push(v4);
                }
            }
        }
    }
    if let Ok(std::net::IpAddr::V4(v4)) = local_ip_address::local_ip() {
        if !v4.is_loopback() && !v4.is_unspecified() && !out.contains(&v4) {
            out.push(v4);
        }
    }
    out
}

pub fn local_lan_ip_for(remote_ip: &str) -> String {
    let target_v4 = remote_ip.trim().parse::<std::net::Ipv4Addr>().ok();
    let local_v4s = list_local_ipv4_addrs();

    // 1. Direct subnet / APIPA (169.254.0.0/16) affinity match (fixes Direct Ethernet on Win11 with Wi-Fi active!)
    if let Some(t) = target_v4 {
        let to = t.octets();
        // Exact /24 match first
        if let Some(m) = local_v4s.iter().find(|ip| {
            let o = ip.octets();
            o[0] == to[0] && o[1] == to[1] && o[2] == to[2]
        }) {
            return m.to_string();
        }
        // Direct Ethernet APIPA /16 match (169.254.x.y <-> 169.254.a.b)
        if to[0] == 169 && to[1] == 254 {
            if let Some(m) = local_v4s.iter().find(|ip| {
                let o = ip.octets();
                o[0] == 169 && o[1] == 254
            }) {
                return m.to_string();
            }
        }
        // Private /16 match (172.16-31.* or 10.*)
        if let Some(m) = local_v4s.iter().find(|ip| {
            let o = ip.octets();
            (to[0] == 10 && o[0] == 10) || (to[0] == 172 && o[0] == 172 && o[1] == to[1])
        }) {
            return m.to_string();
        }
    }

    // 2. OS routing table UDP connect probe
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect(format!("{remote_ip}:12813")).is_ok() {
            if let Ok(addr) = sock.local_addr() {
                let ip = addr.ip().to_string();
                if !ip.starts_with("127.") && ip != "0.0.0.0" {
                    return ip;
                }
            }
        }
    }
    local_v4s
        .first()
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "127.0.0.1".to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeResult {
    NoRange,
    Valid(u64, u64),
    Unsatisfiable,
}

pub fn parse_range_strict(hdr: &HeaderMap, total: u64) -> RangeResult {
    let Some(raw_val) = hdr.get("range") else { return RangeResult::NoRange; };
    let Ok(raw) = raw_val.to_str() else { return RangeResult::Unsatisfiable; };
    let Some(spec_all) = raw.trim().strip_prefix("bytes=") else { return RangeResult::Unsatisfiable; };
    let spec = spec_all.split(',').next().unwrap_or("").trim();
    let Some((s, e)) = spec.split_once('-') else { return RangeResult::Unsatisfiable; };
    if total == 0 {
        return RangeResult::Unsatisfiable;
    }
    let s_trim = s.trim();
    let e_trim = e.trim();
    if s_trim.is_empty() {
        // Suffix range: bytes=-N
        let Ok(suffix) = e_trim.parse::<u64>() else { return RangeResult::Unsatisfiable; };
        if suffix == 0 {
            return RangeResult::Unsatisfiable;
        }
        let start = total.saturating_sub(suffix);
        return RangeResult::Valid(start, total - 1);
    }
    let Ok(start) = s_trim.parse::<u64>() else { return RangeResult::Unsatisfiable; };
    if start >= total {
        return RangeResult::Unsatisfiable;
    }
    let end = if e_trim.is_empty() {
        total - 1
    } else {
        let Ok(parsed_e) = e_trim.parse::<u64>() else { return RangeResult::Unsatisfiable; };
        parsed_e.min(total - 1)
    };
    if end < start {
        return RangeResult::Unsatisfiable;
    }
    RangeResult::Valid(start, end)
}

fn record_telemetry(tele: &Arc<Mutex<HashMap<String, ServeTelemetry>>>, id: &str, total: u64, n: u64, end_offset: u64) {
    let now = Instant::now();
    let mut g = tele.lock().unwrap_or_else(|e| e.into_inner());
    let entry = g.entry(id.to_string()).or_insert(ServeTelemetry {
        bytes_sent: 0,
        max_offset_reached: 0,
        total_bytes: total,
        started_at: now,
        last_activity: now,
        last_sample_at: now,
        last_sample_bytes: 0,
        ewma_bps: 0.0,
    });
    entry.bytes_sent = entry.bytes_sent.saturating_add(n);
    if end_offset > entry.max_offset_reached {
        entry.max_offset_reached = end_offset.min(total);
    }
    entry.last_activity = now;
    let dt = now.duration_since(entry.last_sample_at).as_secs_f64();
    if dt >= 0.25 {
        let db = entry.bytes_sent.saturating_sub(entry.last_sample_bytes) as f64;
        let inst = db / dt;
        entry.ewma_bps = if entry.ewma_bps <= 1.0 { inst } else { entry.ewma_bps * 0.65 + inst * 0.35 };
        entry.last_sample_at = now;
        entry.last_sample_bytes = entry.bytes_sent;
    } else if entry.ewma_bps <= 1.0 {
        let elapsed = now.duration_since(entry.started_at).as_secs_f64().max(0.05);
        entry.ewma_bps = entry.bytes_sent as f64 / elapsed;
    }
}

async fn serve_catalog(State(st): State<HttpPkgServerState>, hdrs: HeaderMap) -> Response {
    let port = *st.listen_port.lock().unwrap_or_else(|e| e.into_inner());
    let host_ip = hdrs
        .get("host")
        .and_then(|v| v.to_str().ok())
        .and_then(|h| h.split(':').next())
        .filter(|h| !h.is_empty() && *h != "0.0.0.0")
        .map(|s| s.to_string())
        .unwrap_or_else(|| local_ip_address::local_ip().map(|i| i.to_string()).unwrap_or_else(|_| "127.0.0.1".into()));

    let cat = st.catalog.lock().unwrap_or_else(|e| e.into_inner());
    let entries = st.entries.lock().unwrap_or_else(|e| e.into_inner());
    let src_map = if !cat.is_empty() { &*cat } else { &*entries };

    let mut items: Vec<CatalogItemJson> = src_map
        .values()
        .map(|e| {
            let encoded_name = encode_url_path_segment(&e.file_name);
            CatalogItemJson {
                id: e.id.clone(),
                title: e.title.clone(),
                title_id: e.title_id.clone(),
                category: e.category.clone(),
                size: e.total_bytes,
                url: format!("http://{host_ip}:{port}/pkg/{}/{encoded_name}", e.id),
            }
        })
        .collect();
    items.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    Json(items).into_response()
}

fn find_entry(st: &HttpPkgServerState, id: &str) -> Option<VirtualPkgEntry> {
    if let Some(e) = st.entries.lock().unwrap_or_else(|e| e.into_inner()).get(id).cloned() {
        return Some(e);
    }
    st.catalog.lock().unwrap_or_else(|e| e.into_inner()).get(id).cloned()
}

async fn serve_pkg_head(State(st): State<HttpPkgServerState>, AxPath((id, _)): AxPath<(String, String)>) -> Response {
    serve_head_inner(&st, &id).await
}

async fn serve_pkg_head_simple(State(st): State<HttpPkgServerState>, AxPath(id): AxPath<String>) -> Response {
    serve_head_inner(&st, &id).await
}

async fn serve_head_inner(st: &HttpPkgServerState, id: &str) -> Response {
    let Some(entry) = find_entry(st, id) else {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    };
    {
        let mut h = st.hits.lock().unwrap_or_else(|e| e.into_inner());
        *h.entry(id.to_string()).or_insert(0) += 1;
    }
    let total = match &entry.source {
        PkgSource::File(p) => tokio::fs::metadata(p).await.map(|m| m.len()).unwrap_or(entry.total_bytes),
        _ => entry.total_bytes,
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, "application/octet-stream")
        .header(CONTENT_LENGTH, total.to_string())
        .header(ACCEPT_RANGES, "bytes")
        .header(CONNECTION, "close")
        .body(axum::body::Body::empty())
        .unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Response build error").into_response())
}

async fn serve_pkg_get(State(st): State<HttpPkgServerState>, AxPath((id, _)): AxPath<(String, String)>, hdrs: HeaderMap) -> Response {
    serve_get_inner(st, id, hdrs).await
}

async fn serve_pkg_get_simple(State(st): State<HttpPkgServerState>, AxPath(id): AxPath<String>, hdrs: HeaderMap) -> Response {
    serve_get_inner(st, id, hdrs).await
}

async fn serve_get_inner(st: HttpPkgServerState, id: String, hdrs: HeaderMap) -> Response {
    let Some(entry) = find_entry(&st, &id) else {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    };
    {
        let mut h = st.hits.lock().unwrap_or_else(|e| e.into_inner());
        *h.entry(id.clone()).or_insert(0) += 1;
    }

    let mut total = match &entry.source {
        PkgSource::File(p) => match tokio::fs::metadata(p).await {
            Ok(m) => m.len(),
            Err(_) => return (StatusCode::NOT_FOUND, "File missing").into_response(),
        },
        _ => entry.total_bytes,
    };

    if let PkgSource::ProxyUrl { ref url, ref cookie, .. } = entry.source {
        if crate::web::is_ssrf_blocked_async(url).await {
            return (StatusCode::FORBIDDEN, "Blocked private/loopback proxy URL").into_response();
        }
        static PROXY_HTTP: std::sync::OnceLock<Result<reqwest::Client, String>> = std::sync::OnceLock::new();
        let client = match PROXY_HTTP.get_or_init(|| {
            reqwest::Client::builder()
                .pool_max_idle_per_host(8)
                .tcp_keepalive(std::time::Duration::from_secs(30))
                .tcp_nodelay(true)
                .redirect(crate::web::ssrf_redirect_policy())
                .dns_resolver(Arc::new(crate::services::cf_bypass::SsrfSafeSystemResolver))
                .connect_timeout(std::time::Duration::from_secs(10))
                .build()
                .map_err(|e| e.to_string())
        }) {
            Ok(c) => c,
            Err(_) => return (StatusCode::BAD_GATEWAY, "Proxy HTTP client init error").into_response(),
        };
        if total == 0 {
            let mut hreq = client.head(url);
            if !cookie.trim().is_empty() {
                hreq = hreq.header("Cookie", cookie.trim());
            }
            if let Ok(hresp) = hreq.send().await {
                if let Some(cl) = hresp.content_length() {
                    total = cl;
                }
            }
        }
        let range_res = if total > 0 { parse_range_strict(&hdrs, total) } else { RangeResult::NoRange };
        let (start, end, want_range) = match range_res {
            RangeResult::Unsatisfiable => {
                return Response::builder()
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(CONTENT_RANGE, format!("bytes */{total}"))
                    .header(ACCEPT_RANGES, "bytes")
                    .body(axum::body::Body::empty())
                    .unwrap_or_else(|_| (StatusCode::RANGE_NOT_SATISFIABLE, "Range not satisfiable").into_response());
            }
            RangeResult::Valid(s, e) => (s, e, true),
            RangeResult::NoRange => (0, total.saturating_sub(1), false),
        };
        let mut req = client.get(url);
        if !cookie.trim().is_empty() {
            req = req.header("Cookie", cookie.trim());
        }
        if want_range {
            req = req.header("Range", format!("bytes={start}-{end}"));
        }
        let Ok(resp) = req.send().await else {
            return (StatusCode::BAD_GATEWAY, "Upstream proxy error").into_response();
        };
        let up_status = resp.status();
        if !up_status.is_success() {
            return (StatusCode::BAD_GATEWAY, format!("Upstream HTTP {up_status}")).into_response();
        }
        let is_206 = want_range && up_status == reqwest::StatusCode::PARTIAL_CONTENT;
        let out_status = if is_206 { StatusCode::PARTIAL_CONTENT } else { StatusCode::OK };
        let out_len = if is_206 {
            end - start + 1
        } else {
            resp.content_length().unwrap_or(total)
        };
        let cursor_init = if is_206 { start } else { 0 };
        let cursor = Arc::new(Mutex::new(cursor_init));
        let tele = st.telemetry.clone();
        let id_c = id.clone();
        let tele_total = if total > 0 { total } else { out_len };
        let stream = resp.bytes_stream().map(move |chunk_res| {
            if let Ok(ref b) = chunk_res {
                let mut c = cursor.lock().unwrap_or_else(|e| e.into_inner());
                *c += b.len() as u64;
                record_telemetry(&tele, &id_c, tele_total, b.len() as u64, *c);
            }
            chunk_res.map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))
        });
        let mut builder = Response::builder()
            .status(out_status)
            .header(CONTENT_TYPE, "application/octet-stream")
            .header(ACCEPT_RANGES, if is_206 { "bytes" } else { "none" })
            .header(CONNECTION, "close");
        if out_len > 0 {
            builder = builder.header(CONTENT_LENGTH, out_len.to_string());
        }
        if is_206 {
            builder = builder.header(CONTENT_RANGE, format!("bytes {start}-{end}/{total}"));
        }
        return builder
            .body(axum::body::Body::from_stream(stream))
            .unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Response build error").into_response());
    }

    let range_res = parse_range_strict(&hdrs, total);
    let (start, end, status, range) = match range_res {
        RangeResult::Unsatisfiable => {
            return Response::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(CONTENT_RANGE, format!("bytes */{total}"))
                .header(ACCEPT_RANGES, "bytes")
                .body(axum::body::Body::empty())
                .unwrap_or_else(|_| (StatusCode::RANGE_NOT_SATISFIABLE, "Range not satisfiable").into_response());
        }
        RangeResult::Valid(s, e) => (s, e, StatusCode::PARTIAL_CONTENT, Some((s, e))),
        RangeResult::NoRange => (0, total.saturating_sub(1), StatusCode::OK, None),
    };
    let content_len = if total == 0 { 0 } else { end - start + 1 };
    let buf_cap = (content_len as usize).clamp(4096, CHUNK_SIZE);

    let tele = st.telemetry.clone();
    let id_c = id.clone();

    let body = match entry.source {
        PkgSource::File(path) => {
            let Ok(mut file) = File::open(&path).await else {
                return (StatusCode::NOT_FOUND, "File missing").into_response();
            };
            if start > 0 && file.seek(SeekFrom::Start(start)).await.is_err() {
                return (StatusCode::RANGE_NOT_SATISFIABLE, "Seek failed").into_response();
            }
            let stream = futures_util::stream::unfold(
                (file, content_len, start, buf_cap),
                move |(mut f, mut rem, mut cursor, cap)| {
                    let tele = tele.clone();
                    let id_c = id_c.clone();
                    async move {
                        if rem == 0 { return None; }
                        let want = (rem as usize).min(cap);
                        let mut buf = bytes::BytesMut::with_capacity(want);
                        buf.resize(want, 0);
                        match f.read(&mut buf[..want]).await {
                            Ok(0) | Err(_) => None,
                            Ok(n) => {
                                buf.truncate(n);
                                rem -= n as u64;
                                cursor += n as u64;
                                record_telemetry(&tele, &id_c, total, n as u64, cursor);
                                Some((Ok::<bytes::Bytes, std::io::Error>(buf.freeze()), (f, rem, cursor, cap)))
                            }
                        }
                    }
                },
            );
            axum::body::Body::from_stream(stream)
        }
        PkgSource::SplitFiles(parts) => {
            let mut reader = SplitPkgReader::new(parts);
            if reader.seek(SeekFrom::Start(start)).is_err() {
                return (StatusCode::RANGE_NOT_SATISFIABLE, "Seek failed").into_response();
            }
            let stream = futures_util::stream::unfold(
                (reader, content_len, start, vec![0u8; buf_cap]),
                move |(mut r, mut rem, mut cursor, mut buf)| {
                    let tele = tele.clone();
                    let id_c = id_c.clone();
                    async move {
                        if rem == 0 { return None; }
                        let want = (rem as usize).min(buf.len());
                        let (res, r_back, buf_back) = tokio::task::spawn_blocking(move || {
                            let n = r.read(&mut buf[..want]);
                            (n, r, buf)
                        }).await.ok()?;
                        match res {
                            Ok(0) | Err(_) => None,
                            Ok(n) => {
                                rem -= n as u64;
                                cursor += n as u64;
                                record_telemetry(&tele, &id_c, total, n as u64, cursor);
                                Some((Ok::<bytes::Bytes, std::io::Error>(bytes::Bytes::copy_from_slice(&buf_back[..n])), (r_back, rem, cursor, buf_back)))
                            }
                        }
                    }
                },
            );
            axum::body::Body::from_stream(stream)
        }
        PkgSource::ZipStoreEntry { archive, data_offset, data_len } => {
            let Ok(mut reader) = ZipSliceReader::open(&archive, data_offset, data_len) else {
                return (StatusCode::NOT_FOUND, "Archive missing").into_response();
            };
            if reader.seek(SeekFrom::Start(start)).is_err() {
                return (StatusCode::RANGE_NOT_SATISFIABLE, "Seek failed").into_response();
            }
            let stream = futures_util::stream::unfold(
                (reader, content_len, start, vec![0u8; buf_cap]),
                move |(mut r, mut rem, mut cursor, mut buf)| {
                    let tele = tele.clone();
                    let id_c = id_c.clone();
                    async move {
                        if rem == 0 { return None; }
                        let want = (rem as usize).min(buf.len());
                        let (res, r_back, buf_back) = tokio::task::spawn_blocking(move || {
                            let n = r.read(&mut buf[..want]);
                            (n, r, buf)
                        }).await.ok()?;
                        match res {
                            Ok(0) | Err(_) => None,
                            Ok(n) => {
                                rem -= n as u64;
                                cursor += n as u64;
                                record_telemetry(&tele, &id_c, total, n as u64, cursor);
                                Some((Ok::<bytes::Bytes, std::io::Error>(bytes::Bytes::copy_from_slice(&buf_back[..n])), (r_back, rem, cursor, buf_back)))
                            }
                        }
                    }
                },
            );
            axum::body::Body::from_stream(stream)
        }
        PkgSource::ProxyUrl { .. } => {
            return (StatusCode::BAD_GATEWAY, "Proxy handled above").into_response();
        }
    };

    let mut builder = Response::builder()
        .status(status)
        .header(CONTENT_TYPE, "application/octet-stream")
        .header(CONTENT_LENGTH, content_len.to_string())
        .header(ACCEPT_RANGES, "bytes")
        .header(CONNECTION, "close");
    if let Some((s, e)) = range {
        builder = builder.header(CONTENT_RANGE, format!("bytes {s}-{e}/{total}"));
    }
    builder
        .body(body)
        .unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Response build error").into_response())
}

async fn serve_bench(AxPath(mb): AxPath<u64>) -> Response {
    let total = mb.clamp(1, 256) * 1024 * 1024;
    let payload = bytes::Bytes::from(vec![0x5Au8; 256 * 1024]);
    let stream = futures_util::stream::unfold(total, move |rem| {
        let p = payload.clone();
        async move {
            if rem == 0 { return None; }
            let n = (rem as usize).min(p.len());
            Some((Ok::<bytes::Bytes, std::io::Error>(p.slice(0..n)), rem - n as u64))
        }
    });
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_LENGTH, total.to_string())
        .body(axum::body::Body::from_stream(stream))
        .unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Bench build error").into_response())
}
