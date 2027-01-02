//! Shared Cloudflare Edge / DPI bypass, DoH resolver, TLS ClientHello SNI fragmentation,
//! 10 KB HTTP Range chunk stitching (defeats TSPU 16 KB Cloudflare throttle), and
//! HTTP/1.1 Pipelining tracker peer harvester (adapted from STORM SWITCH BOX).
use std::collections::HashMap;
use std::future::Future;
use std::io::{self, Read};
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::{Arc, OnceLock, RwLock};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use flate2::read::GzDecoder;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, RootCertStore};
use serde_json::Value;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

pub const DEFAULT_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub const CF_EDGE_IPS: &[&str] = &[
    "104.21.39.247",
    "172.67.172.119",
    "188.114.98.3",
    "188.114.99.3",
    "162.159.135.42",
    "188.114.97.3",
    "104.21.32.39",
    "188.114.96.3",
];

pub fn is_cf_edge_preferred_host(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    const CF_HOSTS: &[&str] = &[
        "pshome.org",
        "dlpsgame.com",
        "orbispatches.com",
        "cdn.orbispatches.com",
        "rutracker.org",
        "rutracker.net",
        "rutracker.nl",
        "api.rutracker.cc",
        "feed.rutracker.cc",
    ];
    CF_HOSTS.iter().any(|d| h == *d || h.ends_with(&format!(".{d}")))
}

static DOH_CACHE: OnceLock<RwLock<HashMap<String, Vec<IpAddr>>>> = OnceLock::new();
static PREFERRED_CF_EDGE: OnceLock<RwLock<String>> = OnceLock::new();
static TLS_CONFIG: OnceLock<Arc<ClientConfig>> = OnceLock::new();
static SHARED_DOH_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
static SHARED_DIRECT_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
static HOST_ROUTE_CACHE: OnceLock<RwLock<HashMap<String, (Instant, RouteMode)>>> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RouteMode {
    Direct,
    CfTcp2Byte,
    CfTlsRecordSniSplit,
}

const ROUTE_CACHE_TTL: Duration = Duration::from_secs(1800);
const MAX_CACHE_ENTRIES: usize = 512;

fn route_cache() -> &'static RwLock<HashMap<String, (Instant, RouteMode)>> {
    HOST_ROUTE_CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn get_cached_route(host: &str) -> Option<RouteMode> {
    let g = route_cache().read().ok()?;
    let (ts, mode) = g.get(host)?;
    if ts.elapsed() < ROUTE_CACHE_TTL { Some(*mode) } else { None }
}

fn set_cached_route(host: &str, mode: RouteMode) {
    if let Ok(mut w) = route_cache().write() {
        if w.len() >= MAX_CACHE_ENTRIES {
            w.retain(|_, (ts, _)| ts.elapsed() < ROUTE_CACHE_TTL);
            if w.len() >= MAX_CACHE_ENTRIES {
                let oldest = w.iter().min_by_key(|(_, (ts, _))| *ts).map(|(k, _)| k.clone());
                if let Some(k) = oldest { w.remove(&k); }
            }
        }
        w.insert(host.to_string(), (Instant::now(), mode));
    }
}

fn evict_cached_route(host: &str) {
    if let Ok(mut w) = route_cache().write() {
        w.remove(host);
    }
}

fn shared_client(use_doh: bool) -> Result<&'static reqwest::Client> {
    let cell = if use_doh { &SHARED_DOH_CLIENT } else { &SHARED_DIRECT_CLIENT };
    if let Some(c) = cell.get() {
        return Ok(c);
    }
    let mut b = reqwest::Client::builder()
        .pool_max_idle_per_host(8)
        .pool_idle_timeout(Duration::from_secs(90))
        .tcp_nodelay(true)
        .redirect(crate::web::ssrf_redirect_policy())
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(15));
    if use_doh {
        b = b.dns_resolver(Arc::new(StormDohResolver));
    } else {
        b = b.dns_resolver(Arc::new(SsrfSafeSystemResolver));
    }
    let built = b.build()?;
    let _ = cell.set(built);
    Ok(cell.get().expect("shared client initialized"))
}

fn is_cf_challenge_body(bytes: &[u8]) -> bool {
    let n = bytes.len().min(4096);
    let head = String::from_utf8_lossy(&bytes[..n]);
    head.contains("cf-challenge") || head.contains("Just a moment") || head.contains("challenges.cloudflare.com")
}

fn doh_cache() -> &'static RwLock<HashMap<String, Vec<IpAddr>>> {
    DOH_CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn preferred_edge() -> &'static RwLock<String> {
    PREFERRED_CF_EDGE.get_or_init(|| RwLock::new(CF_EDGE_IPS[0].to_string()))
}

pub fn ordered_edge_ips() -> Vec<String> {
    let pref = preferred_edge().read().map(|g| g.clone()).unwrap_or_default();
    let mut out = Vec::with_capacity(CF_EDGE_IPS.len() + 1);
    if !pref.is_empty() {
        out.push(pref);
    }
    for &ip in CF_EDGE_IPS {
        if !out.iter().any(|x| x == ip) {
            out.push(ip.to_string());
        }
    }
    out
}

fn set_preferred_edge(ip: &str) {
    if let Ok(mut w) = preferred_edge().write() {
        *w = ip.to_string();
    }
}

fn get_tls_config() -> Arc<ClientConfig> {
    TLS_CONFIG
        .get_or_init(|| {
            let mut roots = RootCertStore::empty();
            roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            #[allow(deprecated)]
            let mut cfg = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_safe_default_protocol_versions()
                .expect("rustls protocol versions")
                .with_root_certificates(roots)
                .with_no_client_auth();
            cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
            Arc::new(cfg)
        })
        .clone()
}

pub struct SsrfSafeSystemResolver;

impl Resolve for SsrfSafeSystemResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            if let Ok(ip) = host.parse::<IpAddr>() {
                if crate::web::is_ssrf_blocked_ip(ip) {
                    let err: Box<dyn std::error::Error + Send + Sync> = Box::new(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "Blocked private/loopback IP",
                    ));
                    return Err(err);
                }
                let addrs: Addrs = Box::new(vec![SocketAddr::new(ip, 0)].into_iter());
                return Ok(addrs);
            }
            let sys: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .filter(|a| !crate::web::is_ssrf_blocked_ip(a.ip()))
                .collect();
            if sys.is_empty() {
                let err: Box<dyn std::error::Error + Send + Sync> = Box::new(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "Blocked private/loopback DNS resolution",
                ));
                return Err(err);
            }
            let addrs: Addrs = Box::new(sys.into_iter());
            Ok(addrs)
        })
    }
}

pub struct StormDohResolver;

impl Resolve for StormDohResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            if let Ok(ip) = host.parse::<IpAddr>() {
                if crate::web::is_ssrf_blocked_ip(ip) {
                    let err: Box<dyn std::error::Error + Send + Sync> = Box::new(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "Blocked private/loopback IP",
                    ));
                    return Err(err);
                }
                let addrs: Addrs = Box::new(vec![SocketAddr::new(ip, 0)].into_iter());
                return Ok(addrs);
            }
            if let Ok(g) = doh_cache().read() {
                if let Some(ips) = g.get(&host) {
                    let safe_ips: Vec<SocketAddr> = ips
                        .iter()
                        .copied()
                        .filter(|ip| !crate::web::is_ssrf_blocked_ip(*ip))
                        .map(|ip| SocketAddr::new(ip, 0))
                        .collect();
                    if !safe_ips.is_empty() {
                        let addrs: Addrs = Box::new(safe_ips.into_iter());
                        return Ok(addrs);
                    }
                }
            }
            if let Ok(c) = reqwest::Client::builder().timeout(Duration::from_secs(4)).build() {
                let urls = [
                    format!("https://cloudflare-dns.com/dns-query?name={host}&type=A"),
                    format!("https://dns.google/resolve?name={host}&type=A"),
                ];
                for u in urls {
                    if let Ok(resp) = c.get(&u).header("Accept", "application/dns-json").send().await {
                        if let Ok(val) = resp.json::<Value>().await {
                            let ips: Vec<IpAddr> = val
                                .get("Answer")
                                .and_then(|v| v.as_array())
                                .map(|arr| {
                                    arr.iter()
                                        .filter(|a| a.get("type").and_then(|t| t.as_u64()) == Some(1))
                                        .filter_map(|a| {
                                            a.get("data").and_then(|d| d.as_str()).and_then(|s| s.parse().ok())
                                        })
                                        .filter(|ip: &IpAddr| !crate::web::is_ssrf_blocked_ip(*ip))
                                        .collect()
                                })
                                .unwrap_or_default();
                            if !ips.is_empty() {
                                if let Ok(mut w) = doh_cache().write() {
                                    if w.len() >= MAX_CACHE_ENTRIES {
                                        w.clear();
                                    }
                                    w.insert(host.clone(), ips.clone());
                                }
                                let addrs: Addrs = Box::new(
                                    ips.into_iter().map(|ip| SocketAddr::new(ip, 0)).collect::<Vec<_>>().into_iter(),
                                );
                                return Ok(addrs);
                            }
                        }
                    }
                }
            }
            let sys: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .filter(|a| !crate::web::is_ssrf_blocked_ip(a.ip()))
                .collect();
            if sys.is_empty() {
                let err: Box<dyn std::error::Error + Send + Sync> = Box::new(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "Blocked private/loopback DNS resolution",
                ));
                return Err(err);
            }
            let addrs: Addrs = Box::new(sys.into_iter());
            Ok(addrs)
        })
    }
}

pub fn build_doh_client(
    proxy: &str,
    cookie: &str,
    ua: &str,
    use_doh: bool,
    timeout_secs: u64,
) -> Result<reqwest::Client> {
    let mut headers = reqwest::header::HeaderMap::new();
    let user_agent = if ua.trim().is_empty() { DEFAULT_UA } else { ua.trim() };
    headers.insert(reqwest::header::USER_AGENT, user_agent.parse()?);
    headers.insert(
        reqwest::header::ACCEPT_LANGUAGE,
        "ru-RU,ru;q=0.9,en-US;q=0.8,en;q=0.7".parse()?,
    );
    if !cookie.trim().is_empty() {
        headers.insert(reqwest::header::COOKIE, cookie.trim().parse()?);
    }
    let mut b = reqwest::Client::builder()
        .default_headers(headers)
        .redirect(crate::web::ssrf_redirect_policy())
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(timeout_secs));
    let p_trim = proxy.trim();
    if !p_trim.is_empty() {
        b = b.proxy(reqwest::Proxy::all(p_trim)?);
    } else if use_doh {
        b = b.dns_resolver(Arc::new(StormDohResolver));
    } else {
        b = b.dns_resolver(Arc::new(SsrfSafeSystemResolver));
    }
    Ok(b.build()?)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TlsSplitMode {
    Tcp2Byte,
    TlsRecordSniSplit,
}

/// Async stream wrapper that fragments the very first TLS ClientHello write
/// so DPI appliances cannot inspect SNI inside a single TCP segment or TLS record.
pub struct TlsSplitStream<S> {
    inner: S,
    mode: TlsSplitMode,
    sni: Vec<u8>,
    pending: Vec<u8>,
    pending_pos: usize,
    first_write_done: bool,
    pending_hello_len: Option<usize>,
    delay_until: Option<Pin<Box<tokio::time::Sleep>>>,
}

impl<S> TlsSplitStream<S> {
    pub fn new(inner: S, mode: TlsSplitMode, sni_host: &str) -> Self {
        Self {
            inner,
            mode,
            sni: sni_host.as_bytes().to_vec(),
            pending: Vec::new(),
            pending_pos: 0,
            first_write_done: false,
            pending_hello_len: None,
            delay_until: None,
        }
    }

    fn split_client_hello(&self, buf: &[u8]) -> (usize, Vec<u8>) {
        if self.mode == TlsSplitMode::TlsRecordSniSplit && buf.len() > 20 && buf[0] == 0x16 {
            let rec_ver = &buf[1..3];
            let payload = &buf[5..];
            let sni_idx = if !self.sni.is_empty() {
                buf.windows(self.sni.len()).position(|w| w == self.sni.as_slice())
            } else {
                None
            };
            let mut split_at = match sni_idx {
                Some(i) if i > 5 => (i - 5) + self.sni.len() / 2,
                _ => payload.len().min(48) / 2,
            };
            if split_at == 0 || split_at >= payload.len() {
                split_at = payload.len() / 2;
            }
            if split_at > 0 && split_at < payload.len() {
                let p1 = &payload[..split_at];
                let p2 = &payload[split_at..];
                let mut rec1 = Vec::with_capacity(5 + p1.len());
                rec1.push(0x16);
                rec1.extend_from_slice(rec_ver);
                rec1.extend_from_slice(&(p1.len() as u16).to_be_bytes());
                rec1.extend_from_slice(p1);
                let mut rec2 = Vec::with_capacity(5 + p2.len());
                rec2.push(0x16);
                rec2.extend_from_slice(rec_ver);
                rec2.extend_from_slice(&(p2.len() as u16).to_be_bytes());
                rec2.extend_from_slice(p2);
                // Return first record length as conceptual first chunk, buffer both records cleanly
                let mut combined = rec1;
                let first_len = combined.len();
                combined.extend_from_slice(&rec2);
                return (first_len, combined);
            }
        }
        (buf.len().min(2), buf.to_vec())
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncRead for TlsSplitStream<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if let Some(mut slp) = self.delay_until.take() {
            match Pin::new(&mut slp).poll(cx) {
                Poll::Ready(()) => {}
                Poll::Pending => {
                    self.delay_until = Some(slp);
                    return Poll::Pending;
                }
            }
        }
        if !self.pending.is_empty() {
            while self.pending_pos < self.pending.len() {
                let data = self.pending[self.pending_pos..].to_vec();
                match Pin::new(&mut self.inner).poll_write(cx, &data) {
                    Poll::Ready(Ok(0)) => {
                        return Poll::Ready(Err(io::Error::new(io::ErrorKind::WriteZero, "write zero")));
                    }
                    Poll::Ready(Ok(n)) => self.pending_pos += n,
                    Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                    Poll::Pending => return Poll::Pending,
                }
            }
            self.pending.clear();
            self.pending_pos = 0;
            let _ = Pin::new(&mut self.inner).poll_flush(cx);
        }
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for TlsSplitStream<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        if let Some(mut slp) = self.delay_until.take() {
            match Pin::new(&mut slp).poll(cx) {
                Poll::Ready(()) => {}
                Poll::Pending => {
                    self.delay_until = Some(slp);
                    return Poll::Pending;
                }
            }
        }
        if !self.pending.is_empty() {
            while self.pending_pos < self.pending.len() {
                let start = self.pending_pos;
                let data = self.pending[start..].to_vec();
                match Pin::new(&mut self.inner).poll_write(cx, &data) {
                    Poll::Ready(Ok(0)) => {
                        return Poll::Ready(Err(io::Error::new(io::ErrorKind::WriteZero, "write zero")));
                    }
                    Poll::Ready(Ok(n)) => {
                        self.pending_pos += n;
                    }
                    Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                    Poll::Pending => return Poll::Pending,
                }
            }
            self.pending.clear();
            self.pending_pos = 0;
        }
        // If `buf` was the exact ClientHello whose first chunk hit Poll::Pending
        // (even if poll_read/poll_flush already drained self.pending), do NOT re-write `buf`.
        if let Some(hello_len) = self.pending_hello_len.take() {
            if buf.len() == hello_len {
                return Poll::Ready(Ok(hello_len));
            }
        }
        if self.first_write_done {
            return Pin::new(&mut self.inner).poll_write(cx, buf);
        }

        if !self.first_write_done && buf.len() > 2 && buf[0] == 0x16 {
            self.first_write_done = true;
            let (first_len, framed) = self.split_client_hello(buf);
            let first_slice = &framed[..first_len];
            let mut written = 0;
            while written < first_slice.len() {
                match Pin::new(&mut self.inner).poll_write(cx, &first_slice[written..]) {
                    Poll::Ready(Ok(0)) => {
                        return Poll::Ready(Err(io::Error::new(io::ErrorKind::WriteZero, "write zero")));
                    }
                    Poll::Ready(Ok(n)) => written += n,
                    Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                    Poll::Pending => {
                        self.pending = framed[written..].to_vec();
                        self.pending_pos = 0;
                        self.pending_hello_len = Some(buf.len());
                        return Poll::Pending;
                    }
                }
            }
            let _ = Pin::new(&mut self.inner).poll_flush(cx);
            self.pending = framed[first_len..].to_vec();
            self.pending_pos = 0;
            self.delay_until = Some(Box::pin(tokio::time::sleep(Duration::from_millis(12))));
            if let Some(ref mut slp) = self.delay_until {
                let _ = Pin::new(slp).poll(cx);
            }
            return Poll::Ready(Ok(buf.len()));
        }
        self.first_write_done = true;
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        if let Some(mut slp) = self.delay_until.take() {
            match Pin::new(&mut slp).poll(cx) {
                Poll::Ready(()) => {}
                Poll::Pending => {
                    self.delay_until = Some(slp);
                    return Poll::Pending;
                }
            }
        }
        while self.pending_pos < self.pending.len() {
            let data = self.pending[self.pending_pos..].to_vec();
            match Pin::new(&mut self.inner).poll_write(cx, &data) {
                Poll::Ready(Ok(0)) => {
                    return Poll::Ready(Err(io::Error::new(io::ErrorKind::WriteZero, "write zero")));
                }
                Poll::Ready(Ok(n)) => self.pending_pos += n,
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Pending => return Poll::Pending,
            }
        }
        self.pending.clear();
        self.pending_pos = 0;
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

fn has_crlf(s: &str) -> bool {
    s.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0)
}

const MAX_DECOMPRESSED_BYTES: usize = 16 * 1024 * 1024;

pub struct CfHttpResponse {
    pub status: u16,
    pub headers: HashMap<String, String>,
    pub set_cookies: Vec<String>,
    pub body: Vec<u8>,
    pub partial_truncated: bool,
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

pub fn decode_chunked(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    let mut saw_valid_chunk = false;
    while pos < raw.len() {
        let Some(rel_nl) = raw[pos..].windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let line = String::from_utf8_lossy(&raw[pos..pos + rel_nl]);
        let hex = line.split(';').next().unwrap_or("").trim();
        let Ok(sz) = usize::from_str_radix(hex, 16) else {
            break;
        };
        saw_valid_chunk = true;
        if sz == 0 {
            return out;
        }
        pos += rel_nl + 2;
        if pos + sz > raw.len() {
            out.extend_from_slice(&raw[pos..]);
            return out;
        }
        out.extend_from_slice(&raw[pos..pos + sz]);
        pos += sz;
        if raw.get(pos..pos + 2) == Some(b"\r\n") {
            pos += 2;
        } else {
            break;
        }
    }
    if saw_valid_chunk { out } else { raw.to_vec() }
}

fn maybe_gunzip(body: Vec<u8>, is_gzip_hdr: bool) -> Vec<u8> {
    if is_gzip_hdr || (body.len() >= 2 && body[0] == 0x1F && body[1] == 0x8B) {
        let mut gz = GzDecoder::new(&body[..]).take(MAX_DECOMPRESSED_BYTES as u64 + 1);
        let mut dec = Vec::new();
        if gz.read_to_end(&mut dec).is_ok() && !dec.is_empty() && dec.len() <= MAX_DECOMPRESSED_BYTES {
            return dec;
        }
        return Vec::new();
    }
    body
}

/// Decompresses complete OR TSPU-truncated gzip streams with a strict 16 MB bomb cap.
/// Never returns raw compressed gzip bytes to text callers when salvage yields < 2 KB.
fn maybe_gunzip_partial(body: Vec<u8>, is_gzip_hdr: bool) -> Vec<u8> {
    if !(is_gzip_hdr || (body.len() >= 2 && body[0] == 0x1F && body[1] == 0x8B)) {
        return body;
    }
    let mut gz = GzDecoder::new(&body[..]).take(MAX_DECOMPRESSED_BYTES as u64 + 1);
    let mut dec = Vec::with_capacity(body.len().saturating_mul(3).min(MAX_DECOMPRESSED_BYTES));
    let mut chunk = [0u8; 4096];
    loop {
        match gz.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if dec.len().saturating_add(n) > MAX_DECOMPRESSED_BYTES {
                    dec.truncate(MAX_DECOMPRESSED_BYTES);
                    break;
                }
                dec.extend_from_slice(&chunk[..n]);
            }
            Err(ref e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    if dec.len() >= 2048 { dec } else { Vec::new() }
}

/// Returns true as soon as an HTTP/1.1 Transfer-Encoding: chunked body parses cleanly through its zero-length chunk.
pub fn is_chunked_body_complete(body: &[u8]) -> bool {
    let mut pos = 0usize;
    while pos < body.len() {
        let Some(rel_nl) = body[pos..].windows(2).position(|w| w == b"\r\n") else {
            return false;
        };
        let line = match std::str::from_utf8(&body[pos..pos + rel_nl]) {
            Ok(s) => s,
            Err(_) => return false,
        };
        let hex = line.split(';').next().unwrap_or("").trim();
        if hex.is_empty() {
            return false;
        }
        let Ok(sz) = usize::from_str_radix(hex, 16) else {
            return false;
        };
        pos += rel_nl + 2;
        if sz == 0 {
            if body.get(pos..pos + 2) == Some(b"\r\n") {
                return true;
            }
            return body[pos..].windows(4).any(|w| w == b"\r\n\r\n");
        }
        let Some(next) = pos.checked_add(sz).and_then(|v| v.checked_add(2)) else {
            return false;
        };
        if next > body.len() {
            return false;
        }
        if body.get(pos + sz..pos + sz + 2) != Some(b"\r\n") {
            return false;
        }
        pos = next;
    }
    false
}

/// Raw HTTPS/1.1 request routed directly to a Cloudflare Edge IP with TLS ClientHello fragmentation.
pub async fn cf_https_request_on_ip(
    edge_ip: &str,
    method: &str,
    host: &str,
    path_and_query: &str,
    extra_headers: &[(&str, &str)],
    body_bytes: &[u8],
    mode: TlsSplitMode,
    timeout_secs: u64,
    decompress_gzip: bool,
) -> Result<CfHttpResponse> {
    if has_crlf(method) || has_crlf(host) || has_crlf(path_and_query) {
        return Err(anyhow!("Rejected CRLF in HTTP request line/host"));
    }
    for (k, v) in extra_headers {
        if has_crlf(k) || has_crlf(v) {
            return Err(anyhow!("Rejected CRLF in HTTP header"));
        }
    }
    let addr: SocketAddr = format!("{edge_ip}:443").parse()?;
    let tcp = tokio::time::timeout(Duration::from_secs(2), TcpStream::connect(addr))
        .await
        .map_err(|_| anyhow!("CF connect timeout {edge_ip}"))??;
    let _ = tcp.set_nodelay(true);

    let split_stream = TlsSplitStream::new(tcp, mode, host);
    let server_name = ServerName::try_from(host.to_string())
        .map_err(|_| anyhow!("Invalid SNI host: {host}"))?;
    let connector = TlsConnector::from(get_tls_config());
    let mut tls = tokio::time::timeout(
        Duration::from_secs(3),
        connector.connect(server_name, split_stream),
    )
    .await
    .map_err(|_| anyhow!("CF TLS handshake timeout {host}@{edge_ip}"))??;

    let mut req = String::with_capacity(512);
    req.push_str(&format!("{method} {path_and_query} HTTP/1.1\r\n"));
    req.push_str(&format!("Host: {host}\r\n"));
    let mut has_ua = false;
    let mut has_ae = false;
    for (k, v) in extra_headers {
        if k.eq_ignore_ascii_case("user-agent") { has_ua = true; }
        if k.eq_ignore_ascii_case("accept-encoding") { has_ae = true; }
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    if !has_ua {
        req.push_str(&format!("User-Agent: {DEFAULT_UA}\r\n"));
    }
    if !has_ae {
        req.push_str("Accept-Encoding: identity\r\n");
    }
    if !body_bytes.is_empty() {
        req.push_str(&format!("Content-Length: {}\r\n", body_bytes.len()));
    }
    req.push_str("Connection: close\r\n\r\n");

    tokio::time::timeout(Duration::from_secs(5), tls.write_all(req.as_bytes()))
        .await
        .map_err(|_| anyhow!("CF write header timeout {host}@{edge_ip}"))??;
    if !body_bytes.is_empty() {
        tokio::time::timeout(Duration::from_secs(5), tls.write_all(body_bytes))
            .await
            .map_err(|_| anyhow!("CF write body timeout {host}@{edge_ip}"))??;
    }
    tokio::time::timeout(Duration::from_secs(4), tls.flush())
        .await
        .map_err(|_| anyhow!("CF flush timeout {host}@{edge_ip}"))??;

    let mut raw = Vec::with_capacity(16384);
    let mut buf = [0u8; 16384];
    let deadline = tokio::time::Instant::now() + Duration::from_secs(timeout_secs);
    let mut sep_pos: Option<usize> = None;
    let mut expected_cl: Option<usize> = None;
    let mut is_chunked_hdr = false;

    while raw.len() < 16 * 1024 * 1024 {
        let rem = deadline.saturating_duration_since(tokio::time::Instant::now());
        if rem.is_zero() {
            break;
        }
        let read_wait = if let Some(sp) = sep_pos {
            if raw.len().saturating_sub(sp + 4) >= 8192 {
                rem.min(Duration::from_millis(1600))
            } else {
                rem
            }
        } else {
            rem
        };
        match tokio::time::timeout(read_wait, tls.read(&mut buf)).await {
            Ok(Ok(0)) => break,
            Ok(Ok(n)) => {
                raw.extend_from_slice(&buf[..n]);
                if sep_pos.is_none() {
                    if let Some(sp) = find_bytes(&raw, b"\r\n\r\n") {
                        sep_pos = Some(sp);
                        let hdr_s = String::from_utf8_lossy(&raw[..sp]);
                        for line in hdr_s.lines().skip(1) {
                            if let Some((k, v)) = line.split_once(':') {
                                let kl = k.trim();
                                if kl.eq_ignore_ascii_case("content-length") {
                                    expected_cl = v.trim().parse().ok();
                                } else if kl.eq_ignore_ascii_case("transfer-encoding")
                                    && v.to_ascii_lowercase().contains("chunked")
                                {
                                    is_chunked_hdr = true;
                                }
                            }
                        }
                    }
                }
                if let Some(sp) = sep_pos {
                    let body_slice = &raw[sp + 4..];
                    if let Some(cl) = expected_cl {
                        if body_slice.len() >= cl {
                            break;
                        }
                    } else if is_chunked_hdr && is_chunked_body_complete(body_slice) {
                        break;
                    }
                }
            }
            Ok(Err(_)) | Err(_) => {
                break;
            }
        }
    }

    let Some(sp) = find_bytes(&raw, b"\r\n\r\n") else {
        return Err(anyhow!("Incomplete HTTP response from {host}@{edge_ip}"));
    };
    let hdr_txt = String::from_utf8_lossy(&raw[..sp]);
    let mut lines = hdr_txt.lines();
    let status_line = lines.next().unwrap_or("");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let mut headers = HashMap::new();
    let mut set_cookies = Vec::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let kl = k.trim().to_ascii_lowercase();
            let vt = v.trim().to_string();
            if kl == "set-cookie" {
                set_cookies.push(vt.clone());
            }
            headers.insert(kl, vt);
        }
    }

    let raw_body_slice = &raw[sp + 4..];
    if let Some(cl) = expected_cl {
        if raw_body_slice.len() < cl {
            return Err(anyhow!(
                "Truncated HTTP response from {host}@{edge_ip}: got {} of {cl} bytes",
                raw_body_slice.len()
            ));
        }
    }
    let is_text_content = headers
        .get("content-type")
        .map(|ct| {
            let l = ct.to_ascii_lowercase();
            l.contains("text/") || l.contains("html") || l.contains("xml") || l.contains("json")
        })
        .unwrap_or(false);
    let truncated_chunked = is_chunked_hdr && !is_chunked_body_complete(raw_body_slice);
    let allow_partial_salvage = truncated_chunked && status == 200 && is_text_content && raw_body_slice.len() >= 8192;
    if truncated_chunked && !allow_partial_salvage {
        return Err(anyhow!("Truncated chunked HTTP response from {host}@{edge_ip}"));
    }

    let mut body = raw_body_slice.to_vec();
    let is_chunked = headers
        .get("transfer-encoding")
        .map(|v| v.to_ascii_lowercase().contains("chunked"))
        .unwrap_or(false);
    if is_chunked {
        body = decode_chunked(&body);
    }
    if decompress_gzip {
        let is_gz = headers
            .get("content-encoding")
            .map(|v| v.to_ascii_lowercase().contains("gzip"))
            .unwrap_or(false);
        body = if allow_partial_salvage {
            maybe_gunzip_partial(body, is_gz)
        } else {
            maybe_gunzip(body, is_gz)
        };
    }
    if allow_partial_salvage && body.is_empty() {
        return Err(anyhow!("Truncated gzip stream yielded no usable text from {host}@{edge_ip}"));
    }
    if (200..400).contains(&status) && !allow_partial_salvage {
        set_preferred_edge(edge_ip);
    }
    Ok(CfHttpResponse {
        status,
        headers,
        set_cookies,
        body,
        partial_truncated: allow_partial_salvage,
    })
}

pub async fn cf_https_request(
    method: &str,
    host: &str,
    path_and_query: &str,
    extra_headers: &[(&str, &str)],
    body_bytes: &[u8],
    mode: TlsSplitMode,
    timeout_secs: u64,
    decompress_gzip: bool,
) -> Result<CfHttpResponse> {
    let edges = ordered_edge_ips();
    let mut last_err = String::new();
    for ip in edges.iter().take(4) {
        match cf_https_request_on_ip(
            ip,
            method,
            host,
            path_and_query,
            extra_headers,
            body_bytes,
            mode,
            timeout_secs,
            decompress_gzip,
        )
        .await
        {
            Ok(resp) if resp.status > 0 => return Ok(resp),
            Ok(resp) => last_err = format!("HTTP {} from {ip}", resp.status),
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(anyhow!("CF TLS-split request failed for {host}{path_and_query}: {last_err}"))
}

/// Defeats ISP 16 KB Cloudflare TLS throttling by stitching parallel 10 KB HTTP Range chunks.
pub async fn cf_https_get_range_stitched(
    host: &str,
    path_and_query: &str,
    chunk_size: usize,
) -> Result<Vec<u8>> {
    cf_https_get_range_stitched_with_headers(host, path_and_query, &[], chunk_size).await
}

/// Like `cf_https_get_range_stitched`, forwarding selected request headers (`Referer`, `Cookie`, `User-Agent`).
pub async fn cf_https_get_range_stitched_with_headers(
    host: &str,
    path_and_query: &str,
    extra_headers: &[(&str, &str)],
    chunk_size: usize,
) -> Result<Vec<u8>> {
    let csz = chunk_size.clamp(4096, 12_288);
    let edges = ordered_edge_ips();
    let fwd_hdrs: Vec<(String, String)> = extra_headers
        .iter()
        .filter(|(k, _)| {
            !k.eq_ignore_ascii_case("range")
                && !k.eq_ignore_ascii_case("accept-encoding")
                && !k.eq_ignore_ascii_case("host")
                && !k.eq_ignore_ascii_case("connection")
        })
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect();
    let first_range = format!("bytes=0-{}", csz - 1);
    let mut first_hdrs: Vec<(&str, &str)> = fwd_hdrs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    first_hdrs.push(("Range", &first_range));
    if !first_hdrs.iter().any(|(k, _)| k.eq_ignore_ascii_case("accept")) {
        first_hdrs.push(("Accept", "*/*"));
    }
    let mut first_resp: Option<CfHttpResponse> = None;
    for ip in edges.iter().take(4) {
        for mode in [TlsSplitMode::Tcp2Byte, TlsSplitMode::TlsRecordSniSplit] {
            if let Ok(r) = cf_https_request_on_ip(
                ip,
                "GET",
                host,
                path_and_query,
                &first_hdrs,
                &[],
                mode,
                6,
                false,
            )
            .await
            {
                if r.status == 206 || r.status == 200 {
                    first_resp = Some(r);
                    break;
                }
            }
        }
        if first_resp.is_some() {
            break;
        }
    }
    let first = first_resp.ok_or_else(|| anyhow!("Initial range chunk failed for {host}{path_and_query}"))?;
    if first.status == 200 {
        if first.body.len() > MAX_DECOMPRESSED_BYTES {
            return Err(anyhow!("Unexpected ranged resource size: {}", first.body.len()));
        }
        return Ok(maybe_gunzip(first.body, false));
    }

    // Strict 206 validation: require `bytes 0-<end>/<total>` with finite positive total <= 16 MB
    let cr = first
        .headers
        .get("content-range")
        .ok_or_else(|| anyhow!("Missing Content-Range header on 206 response for {host}{path_and_query}"))?;
    let cr_trim = cr.trim();
    if !cr_trim.to_ascii_lowercase().starts_with("bytes 0-") {
        return Err(anyhow!("Unexpected Content-Range start for {host}{path_and_query}: {cr_trim}"));
    }
    let total_str = cr_trim
        .split('/')
        .nth(1)
        .map(|s| s.trim())
        .ok_or_else(|| anyhow!("Invalid Content-Range header for {host}{path_and_query}: {cr_trim}"))?;
    let total: usize = total_str
        .parse()
        .map_err(|_| anyhow!("Unknown Content-Range total for {host}{path_and_query}: {cr_trim}"))?;
    if total == 0 || total > MAX_DECOMPRESSED_BYTES {
        return Err(anyhow!("Unexpected ranged resource size: {total}"));
    }

    let mut chunks: HashMap<usize, Vec<u8>> = HashMap::new();
    let mut pos = first.body.len();
    if pos == 0 {
        return Err(anyhow!("Empty initial 206 chunk for {host}{path_and_query}"));
    }
    chunks.insert(0, first.body);

    let mut ranges = Vec::new();
    while pos < total {
        let end = (pos + csz - 1).min(total - 1);
        ranges.push((pos, end));
        pos = end + 1;
    }

    let mut join_set = tokio::task::JoinSet::new();
    let sem = Arc::new(tokio::sync::Semaphore::new(2));
    for (idx, (start, end)) in ranges.into_iter().enumerate() {
        let sem_c = sem.clone();
        let host_c = host.to_string();
        let path_c = path_and_query.to_string();
        let edges_c = edges.clone();
        let fwd_c = fwd_hdrs.clone();
        join_set.spawn(async move {
            let _permit = sem_c.acquire().await.map_err(|_| anyhow!("sem closed"))?;
            let range_h = format!("bytes={start}-{end}");
            let expected = end - start + 1;
            let mut ch_hdrs: Vec<(&str, &str)> = fwd_c.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            ch_hdrs.push(("Range", &range_h));
            if !ch_hdrs.iter().any(|(k, _)| k.eq_ignore_ascii_case("accept")) {
                ch_hdrs.push(("Accept", "*/*"));
            }
            for attempt in 0..2 {
                let ip = &edges_c[(idx + attempt) % edges_c.len().min(4)];
                if let Ok(r) = cf_https_request_on_ip(
                    ip,
                    "GET",
                    &host_c,
                    &path_c,
                    &ch_hdrs,
                    &[],
                    TlsSplitMode::TlsRecordSniSplit,
                    4,
                    false,
                )
                .await
                {
                    if r.status == 206 && r.body.len() == expected {
                        return Ok::<(usize, Vec<u8>), anyhow::Error>((start, r.body));
                    }
                }
                tokio::time::sleep(Duration::from_millis(80 * (attempt as u64 + 1))).await;
            }
            Err(anyhow!("Range chunk {start}-{end} failed for {host_c}{path_c}"))
        });
    }

    while let Some(joined) = join_set.join_next().await {
        match joined {
            Ok(Ok((st, data))) => {
                chunks.insert(st, data);
            }
            Ok(Err(e)) => {
                join_set.abort_all();
                return Err(e);
            }
            Err(e) => {
                join_set.abort_all();
                return Err(anyhow!("Range chunk task error: {e}"));
            }
        }
    }

    let mut stitched = Vec::with_capacity(total);
    let mut keys: Vec<usize> = chunks.keys().copied().collect();
    keys.sort_unstable();
    for k in keys {
        if let Some(d) = chunks.get(&k) {
            stitched.extend_from_slice(d);
        }
    }
    if stitched.len() != total {
        return Err(anyhow!("Stitched range size mismatch for {host}{path_and_query}: got {} of {total}", stitched.len()));
    }
    Ok(maybe_gunzip(stitched, false))
}

/// HTTP/1.1 Pipelining tracker bypass through Cloudflare Edge (exact STORM SWITCH BOX technique).
pub async fn cf_http_pipeline_tracker(host: &str, path_and_query: &str) -> Result<Vec<u8>> {
    if has_crlf(host) || has_crlf(path_and_query) {
        return Err(anyhow!("Rejected CRLF in tracker request"));
    }
    let payload = format!(
        "GET / HTTP/1.1\r\nHost: cloudflare.com\r\n\r\n\
         GET {path_and_query} HTTP/1.1\r\nHost: {host}\r\n\
         User-Agent: uTorrent/3550\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n"
    );
    let req_bytes = payload.as_bytes();
    for ip in ordered_edge_ips().iter().take(4) {
        let Ok(addr) = format!("{ip}:80").parse::<SocketAddr>() else { continue };
        let Ok(Ok(mut tcp)) = tokio::time::timeout(Duration::from_secs(4), TcpStream::connect(addr)).await else { continue };
        let _ = tcp.set_nodelay(true);
        if tcp.write_all(req_bytes).await.is_err() { continue; }
        let _ = tcp.flush().await;
        let mut out = Vec::new();
        let mut buf = [0u8; 8192];
        let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
        while out.len() < 131_072 {
            let rem = deadline.saturating_duration_since(tokio::time::Instant::now());
            if rem.is_zero() { break; }
            match tokio::time::timeout(rem, tcp.read(&mut buf)).await {
                Ok(Ok(0)) | Ok(Err(_)) | Err(_) => break,
                Ok(Ok(n)) => {
                    out.extend_from_slice(&buf[..n]);
                    if find_bytes(&out, b"5:peers").is_some() || find_bytes(&out, b"6:peers6").is_some() {
                        set_preferred_edge(ip);
                        return Ok(out);
                    }
                }
            }
        }
    }
    Err(anyhow!("CF tracker pipelining failed for {host}"))
}

/// Smart HTTP GET: uses pooled keep-alive client + cached winning route per host
/// (30-min TTL): tries cached route first; on miss tries Direct+DoH (fast <=5s) ->
/// CF Edge Tcp2Byte -> CF Edge TlsRecordSniSplit.
pub async fn smart_fetch_bytes(
    url_str: &str,
    extra_headers: &[(&str, &str)],
    proxy: &str,
    use_bypass: bool,
    timeout_secs: u64,
) -> Result<(u16, Vec<u8>)> {
    let mut cookie = String::new();
    let mut ua = DEFAULT_UA.to_string();
    for (k, v) in extra_headers {
        if k.eq_ignore_ascii_case("cookie") { cookie = (*v).to_string(); }
        if k.eq_ignore_ascii_case("user-agent") { ua = (*v).to_string(); }
    }
    let parsed_opt = url::Url::parse(url_str).ok();
    let host_key = parsed_opt.as_ref().and_then(|u| u.host_str()).unwrap_or("").to_ascii_lowercase();
    let cached = if !host_key.is_empty() && proxy.trim().is_empty() && use_bypass {
        get_cached_route(&host_key)
    } else {
        None
    };

    let try_direct = |t_secs: u64| {
        let cookie_c = cookie.clone();
        let ua_c = ua.clone();
        async move {
            let client_opt = if proxy.trim().is_empty() {
                shared_client(use_bypass).ok().cloned()
            } else {
                build_doh_client(proxy, &cookie_c, &ua_c, use_bypass, t_secs).ok()
            };
            let client = client_opt.ok_or_else(|| anyhow!("client init failed"))?;
            let mut req = client.get(url_str).timeout(Duration::from_secs(t_secs));
            if proxy.trim().is_empty() {
                req = req
                    .header(reqwest::header::USER_AGENT, ua_c)
                    .header(reqwest::header::ACCEPT_LANGUAGE, "ru-RU,ru;q=0.9,en-US;q=0.8,en;q=0.7");
                if !cookie_c.trim().is_empty() {
                    req = req.header(reqwest::header::COOKIE, cookie_c.trim());
                }
            }
            for (k, v) in extra_headers {
                if !k.eq_ignore_ascii_case("cookie") && !k.eq_ignore_ascii_case("user-agent") {
                    req = req.header(*k, *v);
                }
            }
            let resp = req.send().await?;
            let st = resp.status().as_u16();
            let bytes = resp.bytes().await?;
            if bytes.is_empty() || st == 0 {
                return Err(anyhow!("empty response"));
            }
            Ok((st, bytes.to_vec()))
        }
    };

    let try_cf_mode = |mode: TlsSplitMode| {
        let parsed_c = parsed_opt.clone();
        async move {
            let parsed = parsed_c.as_ref().ok_or_else(|| anyhow!("Invalid URL: {url_str}"))?;
            if parsed.scheme() != "https" {
                return Err(anyhow!("CF TLS-split only applies to HTTPS: {url_str}"));
            }
            let host = parsed.host_str().ok_or_else(|| anyhow!("Missing host in {url_str}"))?;
            let mut path_q = parsed.path().to_string();
            if path_q.is_empty() { path_q.push('/'); }
            if let Some(q) = parsed.query() {
                path_q.push('?');
                path_q.push_str(q);
            }
            let mut hdrs: Vec<(&str, &str)> = extra_headers.to_vec();
            if !hdrs.iter().any(|(k, _)| k.eq_ignore_ascii_case("accept-encoding")) {
                hdrs.push(("Accept-Encoding", "gzip"));
            }
            let r = cf_https_request("GET", host, &path_q, &hdrs, &[], mode, timeout_secs, true).await?;
            if r.status > 0 && !r.body.is_empty() {
                Ok((r.status, r.body, r.partial_truncated))
            } else {
                Err(anyhow!("empty CF response"))
            }
        }
    };

    let is_clean_ok = |st: u16, bytes: &[u8]| {
        matches!(st, 200 | 206 | 301 | 302) && !is_cf_challenge_body(bytes)
    };

    let mut order = Vec::with_capacity(3);
    if let Some(cm) = cached {
        order.push(cm);
    }
    let default_modes = if use_bypass && proxy.trim().is_empty() && is_cf_edge_preferred_host(&host_key) {
        [RouteMode::CfTcp2Byte, RouteMode::CfTlsRecordSniSplit, RouteMode::Direct]
    } else {
        [RouteMode::Direct, RouteMode::CfTcp2Byte, RouteMode::CfTlsRecordSniSplit]
    };
    for m in default_modes {
        if !order.contains(&m) {
            order.push(m);
        }
    }

    let total_modes = order.len();
    for (idx, mode) in order.into_iter().enumerate() {
        if !use_bypass || !proxy.trim().is_empty() {
            if mode != RouteMode::Direct { continue; }
            return try_direct(timeout_secs.min(9)).await;
        }
        let res = match mode {
            RouteMode::Direct => try_direct(timeout_secs.min(4)).await.map(|(st, b)| (st, b, false)),
            RouteMode::CfTcp2Byte => try_cf_mode(TlsSplitMode::Tcp2Byte).await,
            RouteMode::CfTlsRecordSniSplit => try_cf_mode(TlsSplitMode::TlsRecordSniSplit).await,
        };
        match res {
            Ok((st, bytes, is_partial)) => {
                if is_clean_ok(st, &bytes) && !host_key.is_empty() {
                    if !is_partial {
                        set_cached_route(&host_key, mode);
                    }
                    return Ok((st, bytes));
                }
                if idx == 0 && cached.is_some() {
                    evict_cached_route(&host_key);
                }
                // Keep trying remaining routes on challenge/403; return only on the final route
                if idx + 1 == total_modes {
                    return Ok((st, bytes));
                }
            }
            Err(_) => {
                if idx == 0 && cached.is_some() {
                    evict_cached_route(&host_key);
                }
            }
        }
    }
    if use_bypass && proxy.trim().is_empty() {
        if let Some(ref parsed) = parsed_opt {
            if parsed.scheme() == "https" {
                if let Some(host) = parsed.host_str() {
                    let mut path_q = parsed.path().to_string();
                    if path_q.is_empty() { path_q.push('/'); }
                    if let Some(q) = parsed.query() {
                        path_q.push('?');
                        path_q.push_str(q);
                    }
                    if let Ok(bytes) = cf_https_get_range_stitched_with_headers(host, &path_q, extra_headers, 10_240).await {
                        if !bytes.is_empty() && !is_cf_challenge_body(&bytes) {
                            set_cached_route(&host_key, RouteMode::CfTcp2Byte);
                            return Ok((200, bytes));
                        }
                    }
                }
            }
        }
    }
    Err(anyhow!("All bypass methods failed for {url_str}"))
}

pub async fn smart_fetch_text(
    url_str: &str,
    extra_headers: &[(&str, &str)],
    proxy: &str,
    use_bypass: bool,
    timeout_secs: u64,
) -> Result<(u16, String)> {
    let (st, bytes) = smart_fetch_bytes(url_str, extra_headers, proxy, use_bypass, timeout_secs).await?;
    Ok((st, String::from_utf8_lossy(&bytes).into_owned()))
}

pub async fn smart_fetch_text_with_headers(
    url_str: &str,
    extra_headers: &[(&str, &str)],
    timeout_secs: u64,
) -> Result<(u16, HashMap<String, String>, String)> {
    let mut hdr_map = reqwest::header::HeaderMap::new();
    for (k, v) in extra_headers {
        if let (Ok(hn), Ok(hv)) = (
            reqwest::header::HeaderName::from_bytes(k.as_bytes()),
            reqwest::header::HeaderValue::from_str(v),
        ) {
            hdr_map.insert(hn, hv);
        }
    }
    let client = reqwest::Client::builder()
        .user_agent(DEFAULT_UA)
        .default_headers(hdr_map)
        .redirect(crate::web::ssrf_redirect_policy())
        .dns_resolver(Arc::new(SsrfSafeSystemResolver))
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(timeout_secs.clamp(3, 15)))
        .build()?;
    if let Ok(resp) = client.get(url_str).send().await {
        let st = resp.status().as_u16();
        let mut hmap = HashMap::new();
        for (k, v) in resp.headers() {
            if let Ok(vs) = v.to_str() {
                hmap.insert(k.as_str().to_ascii_lowercase(), vs.to_string());
            }
        }
        if let Ok(bytes) = resp.bytes().await {
            if st == 200 && !is_cf_challenge_body(&bytes) {
                return Ok((st, hmap, String::from_utf8_lossy(&bytes).into_owned()));
            }
        }
    }
    // Fallback to CF Edge TLS split for Cloudflare-gated hosts
    if let Ok(parsed) = url::Url::parse(url_str) {
        if parsed.scheme() == "https" {
            if let Some(host) = parsed.host_str() {
                let mut path_q = parsed.path().to_string();
                if path_q.is_empty() { path_q.push('/'); }
                if let Some(q) = parsed.query() {
                    path_q.push('?');
                    path_q.push_str(q);
                }
                let mut cf_hdrs: Vec<(&str, &str)> = extra_headers.to_vec();
                if !cf_hdrs.iter().any(|(k, _)| k.eq_ignore_ascii_case("accept")) {
                    cf_hdrs.push(("Accept", "application/json,text/html,*/*"));
                }
                for mode in [TlsSplitMode::Tcp2Byte, TlsSplitMode::TlsRecordSniSplit] {
                    if let Ok(r) = cf_https_request("GET", host, &path_q, &cf_hdrs, &[], mode, timeout_secs.min(8), true).await {
                        if r.status == 200 && !r.body.is_empty() && !is_cf_challenge_body(&r.body) {
                            return Ok((r.status, r.headers, String::from_utf8_lossy(&r.body).into_owned()));
                        }
                    }
                }
            }
        }
    }
    Err(anyhow!("smart_fetch_text_with_headers failed for {url_str}"))
}
