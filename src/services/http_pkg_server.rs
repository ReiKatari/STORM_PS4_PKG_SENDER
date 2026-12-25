//! High-speed HTTP/1.1 Range Streaming Server for PS4 PKG installation.
//! Uses 4 MB async chunk streaming, TCP_NODELAY, real-time byte/speed/ETA telemetry,
//! and automatic stall detection.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::Result;
use axum::extract::{Path as AxPath, State};
use axum::http::header::{ACCEPT_RANGES, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::net::TcpListener;

const CHUNK_SIZE: usize = 4 * 1024 * 1024; // 4 MB wire-speed buffer

#[derive(Debug, Clone)]
pub struct ServeTelemetry {
    pub bytes_sent: u64,
    pub total_bytes: u64,
    pub started_at: Instant,
    pub last_activity: Instant,
    pub speed_bps: u64,
}

#[derive(Clone, Default)]
pub struct HttpPkgServerState {
    files: Arc<Mutex<HashMap<String, PathBuf>>>,
    telemetry: Arc<Mutex<HashMap<String, ServeTelemetry>>>,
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
            .route("/health", get(|| async { "OK" }))
            .route("/bench/{mb}", get(serve_bench))
            .with_state(state.clone());

        let listener = match TcpListener::bind(("0.0.0.0", preferred_port)).await {
            Ok(l) => l,
            Err(_) => TcpListener::bind(("0.0.0.0", 0)).await?,
        };
        let port = listener.local_addr()?.port();

        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        Ok(Self { port, state })
    }

    pub fn register_file(&self, id: &str, path: &Path) -> String {
        let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("package.pkg");
        let encoded_name: String = url::form_urlencoded::byte_serialize(fname.as_bytes()).collect();
        self.state.files.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), path.to_path_buf());
        format!("/pkg/{id}/{encoded_name}")
    }

    pub fn url_for(&self, local_ip: &str, id: &str, path: &Path) -> String {
        let rel = self.register_file(id, path);
        format!("http://{local_ip}:{}{rel}", self.port)
    }

    pub fn get_telemetry(&self, id: &str) -> Option<(u64, u64, u64, f64)> {
        let g = self.state.telemetry.lock().unwrap_or_else(|e| e.into_inner());
        let t = g.get(id)?;
        let idle_sec = t.last_activity.elapsed().as_secs_f64();
        Some((t.bytes_sent, t.total_bytes, t.speed_bps, idle_sec))
    }

    pub fn remove_file(&self, id: &str) {
        self.state.files.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
        self.state.telemetry.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
    }
}

pub fn local_lan_ip_for(remote_ip: &str) -> String {
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect(format!("{remote_ip}:12813")).is_ok() {
            if let Ok(addr) = sock.local_addr() {
                let ip = addr.ip().to_string();
                if !ip.starts_with("127.") {
                    return ip;
                }
            }
        }
    }
    local_ip_address::local_ip()
        .map(|ip| ip.to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string())
}

fn parse_range(hdr: &HeaderMap, total: u64) -> Option<(u64, u64)> {
    let raw = hdr.get("range")?.to_str().ok()?;
    let spec = raw.strip_prefix("bytes=")?;
    let (s, e) = spec.split_once('-')?;
    let start: u64 = s.trim().parse().ok()?;
    if start >= total { return None; }
    let end: u64 = if e.trim().is_empty() {
        total - 1
    } else {
        e.trim().parse::<u64>().ok()?.min(total - 1)
    };
    if end < start { return None; }
    Some((start, end))
}

async fn serve_pkg_head(State(st): State<HttpPkgServerState>, AxPath((id, _)): AxPath<(String, String)>) -> Response {
    serve_head_inner(&st, &id).await
}

async fn serve_pkg_head_simple(State(st): State<HttpPkgServerState>, AxPath(id): AxPath<String>) -> Response {
    serve_head_inner(&st, &id).await
}

async fn serve_head_inner(st: &HttpPkgServerState, id: &str) -> Response {
    let Some(path) = st.files.lock().unwrap_or_else(|e| e.into_inner()).get(id).cloned() else {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    };
    let Ok(meta) = tokio::fs::metadata(&path).await else {
        return (StatusCode::NOT_FOUND, "File missing").into_response();
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, "application/octet-stream")
        .header(CONTENT_LENGTH, meta.len().to_string())
        .header(ACCEPT_RANGES, "bytes")
        .body(axum::body::Body::empty())
        .unwrap()
}

async fn serve_pkg_get(State(st): State<HttpPkgServerState>, AxPath((id, _)): AxPath<(String, String)>, hdrs: HeaderMap) -> Response {
    serve_get_inner(st, id, hdrs).await
}

async fn serve_pkg_get_simple(State(st): State<HttpPkgServerState>, AxPath(id): AxPath<String>, hdrs: HeaderMap) -> Response {
    serve_get_inner(st, id, hdrs).await
}

async fn serve_get_inner(st: HttpPkgServerState, id: String, hdrs: HeaderMap) -> Response {
    let Some(path) = st.files.lock().unwrap_or_else(|e| e.into_inner()).get(&id).cloned() else {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    };
    let Ok(mut file) = File::open(&path).await else {
        return (StatusCode::NOT_FOUND, "File missing").into_response();
    };
    let Ok(meta) = file.metadata().await else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "Stat failed").into_response();
    };
    let total = meta.len();
    let range = parse_range(&hdrs, total);
    let (start, end, status) = match range {
        Some((s, e)) => (s, e, StatusCode::PARTIAL_CONTENT),
        None => (0, total.saturating_sub(1), StatusCode::OK),
    };
    let content_len = if total == 0 { 0 } else { end - start + 1 };

    if start > 0 && file.seek(std::io::SeekFrom::Start(start)).await.is_err() {
        return (StatusCode::RANGE_NOT_SATISFIABLE, "Seek failed").into_response();
    }

    {
        let mut t = st.telemetry.lock().unwrap_or_else(|e| e.into_inner());
        t.entry(id.clone()).or_insert(ServeTelemetry {
            bytes_sent: 0,
            total_bytes: total,
            started_at: Instant::now(),
            last_activity: Instant::now(),
            speed_bps: 0,
        });
    }

    let tele = st.telemetry.clone();
    let id_c = id.clone();
    let stream = futures_util::stream::unfold((file, content_len, vec![0u8; CHUNK_SIZE]), move |(mut f, mut rem, mut buf)| {
        let tele = tele.clone();
        let id_c = id_c.clone();
        async move {
            if rem == 0 { return None; }
            let want = (rem as usize).min(buf.len());
            match f.read(&mut buf[..want]).await {
                Ok(0) | Err(_) => None,
                Ok(n) => {
                    rem -= n as u64;
                    let chunk = bytes::Bytes::copy_from_slice(&buf[..n]);
                    {
                        let mut g = tele.lock().unwrap_or_else(|e| e.into_inner());
                        if let Some(entry) = g.get_mut(&id_c) {
                            entry.bytes_sent += n as u64;
                            entry.last_activity = Instant::now();
                            let elapsed = entry.started_at.elapsed().as_secs_f64().max(0.05);
                            entry.speed_bps = (entry.bytes_sent as f64 / elapsed) as u64;
                        }
                    }
                    Some((Ok::<bytes::Bytes, std::io::Error>(chunk), (f, rem, buf)))
                }
            }
        }
    });

    let mut builder = Response::builder()
        .status(status)
        .header(CONTENT_TYPE, "application/octet-stream")
        .header(CONTENT_LENGTH, content_len.to_string())
        .header(ACCEPT_RANGES, "bytes");
    if let Some((s, e)) = range {
        builder = builder.header(CONTENT_RANGE, format!("bytes {s}-{e}/{total}"));
    }
    builder.body(axum::body::Body::from_stream(stream)).unwrap()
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
        .unwrap()
}
