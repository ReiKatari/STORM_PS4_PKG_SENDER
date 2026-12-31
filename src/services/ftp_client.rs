//! High-speed pure-Rust FTP client tuned for GoldHEN FTP (port 2121).
//! Supports PASV binary transfers (1 MB buffer), LIST parsing, recursive upload/download,
//! directory creation, rename, delete, and recursive search.
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};

const FTP_BUF: usize = 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FtpEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: String,
}

pub struct FtpClient {
    ctrl: TcpStream,
    reader: BufReader<TcpStream>,
    host: String,
}

impl FtpClient {
    pub fn connect(host: &str, port: u16, timeout_sec: u64) -> Result<Self> {
        crate::services::ps4_client::validate_ps4_ip(host)?;
        let addr = format!("{host}:{port}")
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| anyhow!("Cannot resolve {host}:{port}"))?;
        let ctrl = TcpStream::connect_timeout(&addr, Duration::from_secs(timeout_sec))?;
        let _ = ctrl.set_read_timeout(Some(Duration::from_secs(15)));
        let _ = ctrl.set_write_timeout(Some(Duration::from_secs(15)));
        let _ = ctrl.set_nodelay(true);
        let reader = BufReader::new(ctrl.try_clone()?);
        let mut client = Self { ctrl, reader, host: host.to_string() };
        let (code, msg) = client.read_reply()?;
        if code >= 400 {
            return Err(anyhow!("FTP greeting error {code}: {msg}"));
        }
        let (c, _) = client.cmd("USER anonymous")?;
        if c == 331 {
            let _ = client.cmd("PASS anonymous@storm")?;
        }
        let _ = client.cmd("TYPE I");
        let _ = client.cmd("OPTS UTF8 ON");
        Ok(client)
    }

    pub fn probe_banner(host: &str, port: u16) -> Option<String> {
        let addr = format!("{host}:{port}").to_socket_addrs().ok()?.next()?;
        let stream = TcpStream::connect_timeout(&addr, Duration::from_millis(700)).ok()?;
        let _ = stream.set_read_timeout(Some(Duration::from_millis(700)));
        let mut buf = [0u8; 256];
        let mut r = stream;
        let n = r.read(&mut buf).ok()?;
        let s = String::from_utf8_lossy(&buf[..n]).to_string();
        if s.starts_with("220") { Some(s.trim().to_string()) } else { None }
    }

    fn read_reply(&mut self) -> Result<(u16, String)> {
        let mut line = String::new();
        self.reader.read_line(&mut line)?;
        if line.len() < 3 || !line.is_char_boundary(3) {
            return Err(anyhow!("FTP connection closed"));
        }
        let code: u16 = line[..3].parse().unwrap_or(500);
        let mut full = line.clone();
        if line.as_bytes().get(3) == Some(&b'-') {
            let end_prefix = format!("{code} ");
            loop {
                line.clear();
                let n = self.reader.read_line(&mut line)?;
                if n == 0 { break; }
                full.push_str(&line);
                if line.starts_with(&end_prefix) { break; }
            }
        }
        Ok((code, full))
    }

    pub fn cmd(&mut self, command: &str) -> Result<(u16, String)> {
        if command.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
            return Err(anyhow!("Invalid control characters in FTP command"));
        }
        self.ctrl.write_all(format!("{command}\r\n").as_bytes())?;
        self.ctrl.flush()?;
        self.read_reply()
    }

    fn open_pasv(&mut self) -> Result<TcpStream> {
        let (code, msg) = self.cmd("PASV")?;
        if code != 227 {
            return Err(anyhow!("PASV failed ({code}): {msg}"));
        }
        let start = msg.find('(').ok_or_else(|| anyhow!("Invalid PASV reply"))?;
        let end = msg[start..].find(')').ok_or_else(|| anyhow!("Invalid PASV reply"))? + start;
        let nums: Vec<u16> = msg[start + 1..end]
            .split(',')
            .filter_map(|s| s.trim().parse::<u16>().ok())
            .collect();
        if nums.len() != 6 || nums.iter().any(|&n| n > 255) {
            return Err(anyhow!("Malformed PASV tuple"));
        }
        let port = nums[4] * 256 + nums[5];
        if port == 0 {
            return Err(anyhow!("Invalid PASV port 0"));
        }
        // Always connect data socket to self.host (never server-reported IP) to prevent FTP bounce
        let target_ip = self.host.clone();
        let addr = format!("{target_ip}:{port}")
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| anyhow!("Cannot resolve PASV {target_ip}:{port}"))?;
        let ds = TcpStream::connect_timeout(&addr, Duration::from_secs(10))?;
        let _ = ds.set_read_timeout(Some(Duration::from_secs(30)));
        let _ = ds.set_write_timeout(Some(Duration::from_secs(30)));
        let _ = ds.set_nodelay(true);
        Ok(ds)
    }

    pub fn list_dir(&mut self, path: &str) -> Result<Vec<FtpEntry>> {
        let clean = if path.is_empty() { "/" } else { path };
        let (c, _) = self.cmd(&format!("CWD {clean}"))?;
        if c >= 400 {
            return Err(anyhow!("Cannot open {clean}"));
        }
        let mut ds = self.open_pasv()?;
        let (lc, _) = self.cmd("LIST")?;
        if lc >= 400 {
            return Err(anyhow!("LIST failed for {clean}"));
        }
        let mut raw = Vec::new();
        ds.read_to_end(&mut raw)?;
        drop(ds);
        let _ = self.read_reply();

        let text = String::from_utf8_lossy(&raw);
        let mut entries = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() { continue; }
            if let Some(e) = parse_unix_list_line(trimmed, clean) {
                if e.name != "." && e.name != ".." {
                    entries.push(e);
                }
            }
        }
        entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        Ok(entries)
    }

    pub fn read_bytes(&mut self, remote_path: &str, max_bytes: usize) -> Result<Vec<u8>> {
        let ds = self.open_pasv()?;
        let (c, msg) = self.cmd(&format!("RETR {remote_path}"))?;
        if c >= 400 {
            return Err(anyhow!("RETR {remote_path} failed ({c}): {msg}"));
        }
        let mut out = Vec::new();
        (&ds).take(max_bytes as u64).read_to_end(&mut out)?;
        drop(ds);
        let (fc, fm) = self.read_reply()?;
        if fc >= 400 {
            return Err(anyhow!("RETR {remote_path} finish failed ({fc}): {fm}"));
        }
        Ok(out)
    }

    pub fn download_file(&mut self, remote_path: &str, local_path: &Path) -> Result<u64> {
        if let Some(parent) = local_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut ds = self.open_pasv()?;
        let (c, msg) = self.cmd(&format!("RETR {remote_path}"))?;
        if c >= 400 {
            return Err(anyhow!("RETR {remote_path} failed ({c}): {msg}"));
        }
        let mut f = File::create(local_path)?;
        let mut buf = vec![0u8; FTP_BUF];
        let mut total = 0u64;
        loop {
            let n = ds.read(&mut buf)?;
            if n == 0 { break; }
            f.write_all(&buf[..n])?;
            total += n as u64;
        }
        f.flush()?;
        drop(f);
        drop(ds);
        let (fc, fm) = self.read_reply()?;
        if fc >= 400 {
            let _ = fs::remove_file(local_path);
            return Err(anyhow!("RETR {remote_path} incomplete ({fc}): {fm}"));
        }
        Ok(total)
    }

    pub fn upload_bytes(&mut self, remote_path: &str, data: &[u8]) -> Result<()> {
        let mut ds = self.open_pasv()?;
        let (c, msg) = self.cmd(&format!("STOR {remote_path}"))?;
        if c >= 400 {
            return Err(anyhow!("STOR {remote_path} failed ({c}): {msg}"));
        }
        ds.write_all(data)?;
        ds.flush()?;
        drop(ds);
        let (fc, fm) = self.read_reply()?;
        if fc >= 400 {
            return Err(anyhow!("STOR finish failed ({fc}): {fm}"));
        }
        Ok(())
    }

    pub fn upload_file(&mut self, local_path: &Path, remote_path: &str) -> Result<u64> {
        let mut ds = self.open_pasv()?;
        let (c, msg) = self.cmd(&format!("STOR {remote_path}"))?;
        if c >= 400 {
            return Err(anyhow!("STOR {remote_path} failed ({c}): {msg}"));
        }
        let mut f = File::open(local_path)?;
        let mut buf = vec![0u8; FTP_BUF];
        let mut total = 0u64;
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 { break; }
            ds.write_all(&buf[..n])?;
            total += n as u64;
        }
        ds.flush()?;
        drop(ds);
        let (fc, fm) = self.read_reply()?;
        if fc >= 400 {
            return Err(anyhow!("STOR {remote_path} incomplete ({fc}): {fm}"));
        }
        Ok(total)
    }

    pub fn ensure_dir(&mut self, remote_dir: &str) {
        let mut cur = String::new();
        for seg in remote_dir.split('/').filter(|s| !s.is_empty()) {
            cur.push('/');
            cur.push_str(seg);
            let _ = self.cmd(&format!("MKD {cur}"));
        }
    }

    pub fn delete_file(&mut self, remote_path: &str) -> Result<()> {
        let (c, msg) = self.cmd(&format!("DELE {remote_path}"))?;
        if c >= 400 { return Err(anyhow!("DELE failed ({c}): {msg}")); }
        Ok(())
    }

    pub fn remove_dir_recursive(&mut self, remote_dir: &str) -> Result<()> {
        let entries = self.list_dir(remote_dir).unwrap_or_default();
        for e in entries {
            if e.is_dir {
                let _ = self.remove_dir_recursive(&e.path);
            } else {
                let _ = self.delete_file(&e.path);
            }
        }
        let (c, msg) = self.cmd(&format!("RMD {remote_dir}"))?;
        if c >= 400 { return Err(anyhow!("RMD failed ({c}): {msg}")); }
        Ok(())
    }

    pub fn rename(&mut self, old_path: &str, new_path: &str) -> Result<()> {
        let (c1, m1) = self.cmd(&format!("RNFR {old_path}"))?;
        if c1 >= 400 { return Err(anyhow!("RNFR failed ({c1}): {m1}")); }
        let (c2, m2) = self.cmd(&format!("RNTO {new_path}"))?;
        if c2 >= 400 { return Err(anyhow!("RNTO failed ({c2}): {m2}")); }
        Ok(())
    }

    pub fn download_dir_recursive(&mut self, remote_dir: &str, local_dir: &Path) -> Result<(usize, u64)> {
        fs::create_dir_all(local_dir)?;
        let entries = self.list_dir(remote_dir)?;
        let mut files = 0usize;
        let mut bytes = 0u64;
        for e in entries {
            let safe_name = e.name.trim();
            if safe_name.is_empty()
                || safe_name == "."
                || safe_name == ".."
                || safe_name.contains('/')
                || safe_name.contains('\\')
                || safe_name.contains("..")
            {
                continue;
            }
            let lp = local_dir.join(safe_name);
            if e.is_dir {
                let (sf, sb) = self.download_dir_recursive(&e.path, &lp)?;
                files += sf;
                bytes += sb;
            } else {
                let n = self.download_file(&e.path, &lp)?;
                files += 1;
                bytes += n;
            }
        }
        Ok((files, bytes))
    }

    pub fn upload_dir_recursive(&mut self, local_dir: &Path, remote_dir: &str) -> Result<(usize, u64)> {
        self.ensure_dir(remote_dir);
        let mut files = 0usize;
        let mut bytes = 0u64;
        for entry in walkdir::WalkDir::new(local_dir).into_iter().filter_map(|e| e.ok()) {
            let p = entry.path();
            let rel = p.strip_prefix(local_dir).unwrap_or(p).to_string_lossy().replace('\\', "/");
            if rel.is_empty() { continue; }
            let target = format!("{}/{}", remote_dir.trim_end_matches('/'), rel);
            if entry.file_type().is_dir() {
                self.ensure_dir(&target);
            } else {
                let n = self.upload_file(p, &target)?;
                files += 1;
                bytes += n;
            }
        }
        Ok((files, bytes))
    }

    pub fn search_recursive(&mut self, start_path: &str, pattern: &str, max_depth: usize, max_hits: usize) -> Vec<FtpEntry> {
        let needle = pattern.to_ascii_lowercase();
        let mut hits = Vec::new();
        self.search_inner(start_path, &needle, 0, max_depth, max_hits, &mut hits);
        hits
    }

    fn search_inner(&mut self, path: &str, needle: &str, depth: usize, max_depth: usize, max_hits: usize, out: &mut Vec<FtpEntry>) {
        if depth > max_depth || out.len() >= max_hits { return; }
        let Ok(entries) = self.list_dir(path) else { return };
        for e in entries {
            if e.name.to_ascii_lowercase().contains(needle) {
                out.push(e.clone());
                if out.len() >= max_hits { return; }
            }
            if e.is_dir && depth < max_depth {
                self.search_inner(&e.path, needle, depth + 1, max_depth, max_hits, out);
            }
        }
    }

    pub fn quit(mut self) {
        let _ = self.cmd("QUIT");
    }
}

fn parse_unix_list_line(line: &str, base_dir: &str) -> Option<FtpEntry> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 9 { return None; }
    let is_dir = parts[0].starts_with('d');
    let size: u64 = parts[4].parse().unwrap_or(0);
    let modified = format!("{} {} {}", parts[5], parts[6], parts[7]);
    // Re-slice name preserving spaces
    let name = parts[8..].join(" ");
    let base = base_dir.trim_end_matches('/');
    let path = if base.is_empty() { format!("/{name}") } else { format!("{base}/{name}") };
    Some(FtpEntry { name, path, is_dir, size, modified })
}
