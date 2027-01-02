//! Local filesystem, dual-panel FTP, and PS4 saves backup/restore/transfer IPC handlers.
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use base64::Engine;
use serde_json::{json, Value};

use super::{bool_arg, str_arg, AppController, IpcResponse};
use crate::services::{ftp_client, saves};

impl AppController {
    pub(super) async fn handle_ftp_saves_cmd(&self, cmd: &str, payload: &Value) -> Option<IpcResponse> {
        let s = |k: &str| str_arg(payload, k);
        let b = |k: &str, def: bool| bool_arg(payload, k, def);

        let resp = match cmd {
            "local_fs_drives" => {
                let mut drives = Vec::<String>::new();
                #[cfg(target_os = "windows")]
                {
                    for ch in b'A'..=b'Z' {
                        let d = format!("{}:\\", ch as char);
                        if Path::new(&d).exists() { drives.push(d); }
                    }
                }
                #[cfg(not(target_os = "windows"))]
                {
                    drives.push("/".into());
                    if Path::new("/storage/emulated/0").exists() { drives.push("/storage/emulated/0".into()); }
                    #[cfg(target_os = "android")]
                    for r in crate::android::android_extra_roots() {
                        if !drives.contains(&r) && Path::new(&r).exists() {
                            drives.push(r);
                        }
                    }
                }
                IpcResponse::ok(json!(drives))
            }


            "local_fs_list" => {
                let raw_path = s("path");
                let dir = if raw_path.trim().is_empty() {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    PathBuf::from(&g.settings.download_dir)
                } else {
                    PathBuf::from(&raw_path)
                };
                let mut entries = Vec::new();
                if let Ok(rd) = fs::read_dir(&dir) {
                    for e in rd.flatten() {
                        let p = e.path();
                        let Ok(meta) = e.metadata() else { continue };
                        let is_dir = meta.is_dir();
                        let modified = meta.modified().ok()
                            .map(|t| {
                                let dt: chrono::DateTime<chrono::Local> = t.into();
                                dt.format("%d.%m.%Y %H:%M").to_string()
                            })
                            .unwrap_or_default();
                        entries.push(json!({
                            "name": e.file_name().to_string_lossy(),
                            "path": p.to_string_lossy(),
                            "isDir": is_dir,
                            "size": if is_dir { 0 } else { meta.len() },
                            "modified": modified,
                        }));
                    }
                }
                entries.sort_by(|a, b| {
                    let da = a.get("isDir").and_then(|x| x.as_bool()).unwrap_or(false);
                    let db = b.get("isDir").and_then(|x| x.as_bool()).unwrap_or(false);
                    db.cmp(&da).then_with(|| {
                        a.get("name").and_then(|x| x.as_str()).unwrap_or("").to_lowercase()
                            .cmp(&b.get("name").and_then(|x| x.as_str()).unwrap_or("").to_lowercase())
                    })
                });
                IpcResponse::ok(json!({ "path": dir.to_string_lossy(), "entries": entries }))
            }


            "ftp_preview_image" => {
                let path = s("path");
                let is_remote = b("isRemote", false);
                let ip = self.active_ip(&s("ip"));
                let ext = Path::new(&path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp") {
                    return Some(IpcResponse::err("Preview allowed only for image files"));
                }
                let bytes_res: Result<Vec<u8>> = if is_remote {
                    let fp = self.resolve_ftp_port(&ip, payload.get("port").and_then(|v| v.as_u64()));
                    tokio::task::spawn_blocking(move || -> Result<Vec<u8>> {
                        let mut ftp = ftp_client::FtpClient::connect(&ip, fp, 6)?;
                        let data = ftp.read_bytes(&path, 8 * 1024 * 1024)?;
                        ftp.quit();
                        Ok(data)
                    }).await.unwrap_or_else(|e| Err(e.into()))
                } else {
                    let p = PathBuf::from(&path);
                    if p.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
                        Err(anyhow::anyhow!("Invalid local image path"))
                    } else if fs::metadata(&p).map(|m| m.len() > 16 * 1024 * 1024).unwrap_or(true) {
                        Err(anyhow::anyhow!("Image not found or exceeds 16 MB limit"))
                    } else {
                        fs::read(&p).map_err(|e| e.into())
                    }
                };
                match bytes_res {
                    Ok(raw) => {
                        let mime = if raw.starts_with(b"\xff\xd8") {
                            Some("image/jpeg")
                        } else if raw.len() >= 8 && &raw[0..8] == b"\x89PNG\r\n\x1a\n" {
                            Some("image/png")
                        } else if raw.len() >= 12 && &raw[0..4] == b"RIFF" && &raw[8..12] == b"WEBP" {
                            Some("image/webp")
                        } else if raw.len() >= 4 && &raw[0..4] == b"GIF8" {
                            Some("image/gif")
                        } else if raw.len() >= 2 && &raw[0..2] == b"BM" {
                            Some("image/bmp")
                        } else {
                            None
                        };
                        match mime {
                            Some(m) => {
                                let b64 = base64::engine::general_purpose::STANDARD.encode(&raw);
                                IpcResponse::ok(json!({ "dataUrl": format!("data:{m};base64,{b64}") }))
                            }
                            None => IpcResponse::err("File content is not a valid image"),
                        }
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }


            "saves_list" => {
                let ip = self.active_ip(&s("ip"));
                let ftp_port = self.resolve_ftp_port(&ip, payload.get("port").and_then(|v| v.as_u64()));
                let (http_port, cache_dir) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let hp = if g.settings.manual_port > 0 {
                        g.settings.manual_port
                    } else {
                        g.settings.consoles.iter().find(|c| c.ip == ip).map(|c| c.storm_port).filter(|&p| p > 0).unwrap_or(12813)
                    };
                    (hp, g.paths.icons_cache_dir.clone())
                };
                match saves::list_console_saves_with_port(&ip, http_port, ftp_port, &cache_dir).await {
                    Ok(list) => IpcResponse::ok(json!(list)),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "saves_backup" => {
                let ip = self.active_ip(&s("ip"));
                let selected: Vec<saves::Ps4SaveEntry> = payload.get("saves").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                let as_zip = b("asZip", true);
                let include_trophies = b("includeTrophies", false);
                let ftp_port = self.resolve_ftp_port(&ip, payload.get("port").and_then(|v| v.as_u64()));
                let dest = PathBuf::from(&self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.save_backup_dir);
                match saves::backup_saves(&ip, ftp_port, selected, &dest, as_zip, include_trophies).await {
                    Ok(out) => IpcResponse::ok(json!({ "path": out.to_string_lossy() })),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "saves_transfer" => {
                let src_ip = self.active_ip(&s("sourceIp"));
                let dst_ip = s("targetIp");
                let src_port = self.resolve_ftp_port(&src_ip, payload.get("sourcePort").and_then(|v| v.as_u64()));
                let dst_port = self.resolve_ftp_port(&dst_ip, payload.get("targetPort").and_then(|v| v.as_u64()));
                let target_uid = s("targetUserId");
                let apollo = b("apolloStaging", false);
                let inject_ks = b("injectKeystone", false);
                let include_trophies = b("includeTrophies", false);
                let selected: Vec<saves::Ps4SaveEntry> = payload.get("saves").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                match saves::transfer_saves_console_to_console(&src_ip, src_port, &dst_ip, dst_port, &target_uid, selected, apollo, inject_ks, include_trophies).await {
                    Ok((count, warning)) => IpcResponse::ok(json!({ "transferred": count, "warning": warning })),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "saves_restore" => {
                let dst_ip = self.active_ip(&s("targetIp"));
                let dst_port = self.resolve_ftp_port(&dst_ip, payload.get("port").and_then(|v| v.as_u64()));
                let backup_path = s("backupPath");
                let target_uid = s("targetUserId");
                let inject_ks = b("injectKeystone", false);
                match saves::restore_local_backup(&dst_ip, dst_port, Path::new(&backup_path), &target_uid, inject_ks).await {
                    Ok((n, warning)) => IpcResponse::ok(json!({ "restored": n, "warning": warning })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            // ---------- FTP Explorer ----------

            "ftp_list" => {
                let ip = self.active_ip(&s("ip"));
                let path = s("path");
                let port = self.resolve_ftp_port(&ip, payload.get("port").and_then(|v| v.as_u64()));
                let res = tokio::task::spawn_blocking(move || -> Result<_> {
                    let mut ftp = ftp_client::FtpClient::connect(&ip, port, 6)?;
                    let list = ftp.list_dir(&path)?;
                    ftp.quit();
                    Ok(list)
                }).await;
                match res {
                    Ok(Ok(list)) => IpcResponse::ok(json!(list)),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "ftp_search" => {
                let ip = self.active_ip(&s("ip"));
                let port = self.resolve_ftp_port(&ip, payload.get("port").and_then(|v| v.as_u64()));
                let start = s("path");
                let pat = s("pattern");
                let res = tokio::task::spawn_blocking(move || -> Result<_> {
                    let mut ftp = ftp_client::FtpClient::connect(&ip, port, 6)?;
                    let hits = ftp.search_recursive(&start, &pat, 3, 100);
                    ftp.quit();
                    Ok(hits)
                }).await;
                match res {
                    Ok(Ok(h)) => IpcResponse::ok(json!(h)),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "ftp_mkdir" | "ftp_delete" | "ftp_rename" => {
                let ip = self.active_ip(&s("ip"));
                let port = self.resolve_ftp_port(&ip, payload.get("port").and_then(|v| v.as_u64()));
                let path = s("path");
                let new_path = s("newPath");
                let is_dir = b("isDir", false);
                let c = cmd.to_string();
                let res = tokio::task::spawn_blocking(move || -> Result<()> {
                    let mut ftp = ftp_client::FtpClient::connect(&ip, port, 6)?;
                    match c.as_str() {
                        "ftp_mkdir" => ftp.ensure_dir(&path),
                        "ftp_delete" => { if is_dir { ftp.remove_dir_recursive(&path)?; } else { ftp.delete_file(&path)?; } }
                        "ftp_rename" => ftp.rename(&path, &new_path)?,
                        _ => {}
                    }
                    ftp.quit();
                    Ok(())
                }).await;
                match res {
                    Ok(Ok(())) => IpcResponse::ok(json!({ "ok": true })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "ftp_download" | "ftp_upload" => {
                let ip = self.active_ip(&s("ip"));
                let port = self.resolve_ftp_port(&ip, payload.get("port").and_then(|v| v.as_u64()));
                let local = s("localPath");
                let remote = s("remotePath");
                let is_dir = b("isDir", false);
                let is_dl = cmd == "ftp_download";
                let res = tokio::task::spawn_blocking(move || -> Result<u64> {
                    let mut ftp = ftp_client::FtpClient::connect(&ip, port, 10)?;
                    let bytes = if is_dl {
                        if is_dir { ftp.download_dir_recursive(&remote, Path::new(&local))?.1 }
                        else { ftp.download_file(&remote, Path::new(&local))? }
                    } else {
                        if is_dir { ftp.upload_dir_recursive(Path::new(&local), &remote)?.1 }
                        else { ftp.upload_file(Path::new(&local), &remote)? }
                    };
                    ftp.quit();
                    Ok(bytes)
                }).await;
                match res {
                    Ok(Ok(n)) => IpcResponse::ok(json!({ "bytes": n })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "local_fs_mkdir" => {
                let path = s("path");
                match local_fs_mkdir_impl(Path::new(&path)) {
                    Ok(()) => IpcResponse::ok(json!({ "ok": true })),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "local_fs_delete" => {
                let paths: Vec<String> = payload
                    .get("paths")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_else(|| {
                        let single = s("path");
                        if single.is_empty() { Vec::new() } else { vec![single] }
                    });
                match tokio::task::spawn_blocking(move || local_fs_delete_impl(&paths)).await {
                    Ok(Ok(n)) => IpcResponse::ok(json!({ "deleted": n })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "local_fs_rename" => {
                let path = s("path");
                let new_name = s("newName");
                match local_fs_rename_impl(Path::new(&path), &new_name) {
                    Ok(np) => IpcResponse::ok(json!({ "path": np.to_string_lossy() })),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "local_fs_copy" => {
                let sources: Vec<String> = payload.get("sources").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                let dest_dir = s("destDir");
                match tokio::task::spawn_blocking(move || local_fs_copy_impl(&sources, Path::new(&dest_dir))).await {
                    Ok(Ok(n)) => IpcResponse::ok(json!({ "copied": n })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "local_fs_move" => {
                let sources: Vec<String> = payload.get("sources").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                let dest_dir = s("destDir");
                match tokio::task::spawn_blocking(move || local_fs_move_impl(&sources, Path::new(&dest_dir))).await {
                    Ok(Ok(n)) => IpcResponse::ok(json!({ "moved": n })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "ftp_move" => {
                let ip = self.active_ip(&s("ip"));
                let port = self.resolve_ftp_port(&ip, payload.get("port").and_then(|v| v.as_u64()));
                let sources: Vec<String> = payload.get("sources").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                let dest_dir = s("destDir");
                let res = tokio::task::spawn_blocking(move || -> Result<usize> {
                    if sources.is_empty() || dest_dir.trim().is_empty() {
                        return Err(anyhow::anyhow!("Sources and destination directory are required"));
                    }
                    let mut ftp = ftp_client::FtpClient::connect(&ip, port, 8)?;
                    let dst_base = dest_dir.trim_end_matches('/');
                    let mut moved = 0usize;
                    for src in sources {
                        let name = src.trim_end_matches('/').rsplit('/').next().unwrap_or("").trim();
                        if name.is_empty() || name == "." || name == ".." { continue; }
                        let target = if dst_base.is_empty() { format!("/{name}") } else { format!("{dst_base}/{name}") };
                        if target == src { continue; }
                        ftp.rename(&src, &target)?;
                        moved += 1;
                    }
                    ftp.quit();
                    Ok(moved)
                }).await;
                match res {
                    Ok(Ok(n)) => IpcResponse::ok(json!({ "moved": n })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "ftp_copy" => {
                let ip = self.active_ip(&s("ip"));
                let port = self.resolve_ftp_port(&ip, payload.get("port").and_then(|v| v.as_u64()));
                let items: Vec<Value> = payload.get("items").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                let dest_dir = s("destDir");
                let stage_root = self.inner.lock().unwrap_or_else(|e| e.into_inner()).paths.root_dir.join("tmp_ftp_copy");
                let res = tokio::task::spawn_blocking(move || -> Result<usize> {
                    if items.is_empty() || dest_dir.trim().is_empty() {
                        return Err(anyhow::anyhow!("Items and destination directory are required"));
                    }
                    static FTP_COPY_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                    let seq = FTP_COPY_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let stage = stage_root.join(format!("cp_{}_{}", std::process::id(), seq));
                    let _ = fs::remove_dir_all(&stage);
                    fs::create_dir_all(&stage)?;
                    let mut ftp = ftp_client::FtpClient::connect(&ip, port, 10)?;
                    let dst_base = dest_dir.trim_end_matches('/');
                    let mut copied = 0usize;
                    for it in items {
                        let src = it.get("path").and_then(|v| v.as_str()).unwrap_or("").trim();
                        let is_dir = it.get("isDir").and_then(|v| v.as_bool()).unwrap_or(false);
                        let raw_name = src.trim_end_matches('/').rsplit('/').next().unwrap_or("").trim();
                        let valid_name = !raw_name.is_empty()
                            && raw_name != "."
                            && raw_name != ".."
                            && !raw_name.contains('/')
                            && !raw_name.contains('\\')
                            && !raw_name.contains(':')
                            && Path::new(raw_name).components().all(|c| matches!(c, std::path::Component::Normal(_)));
                        if src.is_empty() || !valid_name { continue; }
                        let mut target = if dst_base.is_empty() { format!("/{raw_name}") } else { format!("{dst_base}/{raw_name}") };
                        if target == src {
                            target = format!("{target}_copy");
                        }
                        let local_tmp = stage.join(raw_name);
                        if is_dir {
                            let _ = ftp.download_dir_recursive(src, &local_tmp)?;
                            let _ = ftp.upload_dir_recursive(&local_tmp, &target)?;
                            let _ = fs::remove_dir_all(&local_tmp);
                        } else {
                            let _ = ftp.download_file(src, &local_tmp)?;
                            let _ = ftp.upload_file(&local_tmp, &target)?;
                            let _ = fs::remove_file(&local_tmp);
                        }
                        copied += 1;
                    }
                    let _ = fs::remove_dir_all(&stage);
                    ftp.quit();
                    Ok(copied)
                }).await;
                match res {
                    Ok(Ok(n)) => IpcResponse::ok(json!({ "copied": n })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "ftp_batch_delete" => {
                let ip = self.active_ip(&s("ip"));
                let port = self.resolve_ftp_port(&ip, payload.get("port").and_then(|v| v.as_u64()));
                let items: Vec<Value> = payload.get("items").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                let res = tokio::task::spawn_blocking(move || -> Result<usize> {
                    let mut ftp = ftp_client::FtpClient::connect(&ip, port, 8)?;
                    let mut deleted = 0usize;
                    for it in items {
                        let p = it.get("path").and_then(|v| v.as_str()).unwrap_or("").trim();
                        let is_dir = it.get("isDir").and_then(|v| v.as_bool()).unwrap_or(false);
                        if p.is_empty() || p == "/" { continue; }
                        if is_dir { ftp.remove_dir_recursive(p)?; } else { ftp.delete_file(p)?; }
                        deleted += 1;
                    }
                    ftp.quit();
                    Ok(deleted)
                }).await;
                match res {
                    Ok(Ok(n)) => IpcResponse::ok(json!({ "deleted": n })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "ftp_batch_transfer" => {
                let ip = self.active_ip(&s("ip"));
                let port = self.resolve_ftp_port(&ip, payload.get("port").and_then(|v| v.as_u64()));
                let direction = s("direction");
                let dest_dir = s("destDir");
                let items: Vec<Value> = payload.get("items").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                let is_dl = direction.eq_ignore_ascii_case("download");
                let res = tokio::task::spawn_blocking(move || -> Result<(usize, u64)> {
                    let mut ftp = ftp_client::FtpClient::connect(&ip, port, 10)?;
                    let mut count = 0usize;
                    let mut total_bytes = 0u64;
                    for it in items {
                        let src = it.get("path").and_then(|v| v.as_str()).unwrap_or("").trim();
                        let is_dir = it.get("isDir").and_then(|v| v.as_bool()).unwrap_or(false);
                        let name = it.get("name").and_then(|v| v.as_str())
                            .filter(|n| !n.trim().is_empty())
                            .map(|n| n.trim().to_string())
                            .unwrap_or_else(|| src.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("").to_string());
                        if src.is_empty() || name.is_empty() || name == "." || name == ".." || name.contains('/') || name.contains('\\') {
                            continue;
                        }
                        if is_dl {
                            let lp = Path::new(&dest_dir).join(&name);
                            let b = if is_dir { ftp.download_dir_recursive(src, &lp)?.1 } else { ftp.download_file(src, &lp)? };
                            total_bytes += b;
                        } else {
                            let dst_base = dest_dir.trim_end_matches('/');
                            let rp = if dst_base.is_empty() { format!("/{name}") } else { format!("{dst_base}/{name}") };
                            let b = if is_dir { ftp.upload_dir_recursive(Path::new(src), &rp)?.1 } else { ftp.upload_file(Path::new(src), &rp)? };
                            total_bytes += b;
                        }
                        count += 1;
                    }
                    ftp.quit();
                    Ok((count, total_bytes))
                }).await;
                match res {
                    Ok(Ok((c, b))) => IpcResponse::ok(json!({ "count": c, "bytes": b })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            // ---------- Backport Tool (3.55 - 14.05) ----------

            _ => return None,
        };
        Some(resp)
    }

    pub(super) fn resolve_ftp_port(&self, ip: &str, explicit_port: Option<u64>) -> u16 {
        if let Some(p) = explicit_port.filter(|&p| p > 0 && p <= 65535) {
            return p as u16;
        }
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = g.settings.consoles.iter().find(|c| c.ip == ip && c.ftp_port > 0) {
            return c.ftp_port;
        }
        if let Some(c) = g.settings.active_console().filter(|c| c.ftp_port > 0) {
            return c.ftp_port;
        }
        if g.settings.manual_ftp_port > 0 {
            return g.settings.manual_ftp_port;
        }
        2121
    }
}

fn is_drive_root(p: &Path) -> bool {
    p.parent().is_none() || p.as_os_str().is_empty()
}

fn local_fs_mkdir_impl(path: &Path) -> Result<()> {
    if path.as_os_str().is_empty() {
        return Err(anyhow::anyhow!("Directory path is required"));
    }
    fs::create_dir_all(path)?;
    Ok(())
}

fn local_fs_delete_impl(paths: &[String]) -> Result<usize> {
    let mut count = 0usize;
    for raw in paths {
        let p = Path::new(raw.trim());
        if raw.trim().is_empty() || is_drive_root(p) {
            return Err(anyhow::anyhow!("Refusing to delete empty or root path"));
        }
        if !p.exists() { continue; }
        if p.is_dir() { fs::remove_dir_all(p)?; } else { fs::remove_file(p)?; }
        count += 1;
    }
    Ok(count)
}

fn local_fs_rename_impl(path: &Path, new_name: &str) -> Result<PathBuf> {
    let clean = new_name.trim();
    if clean.is_empty() || clean == "." || clean == ".." || clean.contains('/') || clean.contains('\\') {
        return Err(anyhow::anyhow!("Invalid target name"));
    }
    if !path.exists() || is_drive_root(path) {
        return Err(anyhow::anyhow!("Source path does not exist or is a root"));
    }
    let parent = path.parent().ok_or_else(|| anyhow::anyhow!("Cannot determine parent directory"))?;
    let dst = parent.join(clean);
    if dst == path {
        return Ok(dst);
    }
    if dst.exists() {
        return Err(anyhow::anyhow!("Target name already exists"));
    }
    fs::rename(path, &dst)?;
    Ok(dst)
}

fn copy_dir_recursive_local(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let e = entry?;
        let ep = e.path();
        let tp = dst.join(e.file_name());
        if ep.is_dir() {
            copy_dir_recursive_local(&ep, &tp)?;
        } else {
            fs::copy(&ep, &tp)?;
        }
    }
    Ok(())
}

fn resolve_non_colliding_dst(src: &Path, dest_dir: &Path) -> Result<PathBuf> {
    let name = src.file_name().ok_or_else(|| anyhow::anyhow!("Invalid source filename"))?;
    let mut dst = dest_dir.join(name);
    if dst == src || dst.exists() {
        let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("item");
        let ext = if src.is_dir() { String::new() } else { src.extension().and_then(|e| e.to_str()).map(|e| format!(".{e}")).unwrap_or_default() };
        for i in 1..=99 {
            let suf = if i == 1 { " (copy)".to_string() } else { format!(" (copy {i})") };
            let cand = dest_dir.join(format!("{stem}{suf}{ext}"));
            if !cand.exists() {
                dst = cand;
                break;
            }
        }
        if dst == src || dst.exists() {
            let ts = chrono::Utc::now().timestamp_millis();
            let fallback = dest_dir.join(format!("{stem}_{ts}{ext}"));
            if fallback.exists() {
                return Err(anyhow::anyhow!("Cannot find non-colliding destination filename"));
            }
            dst = fallback;
        }
    }
    Ok(dst)
}

fn local_fs_copy_impl(sources: &[String], dest_dir: &Path) -> Result<usize> {
    if !dest_dir.is_dir() {
        return Err(anyhow::anyhow!("Destination directory does not exist"));
    }
    let mut count = 0usize;
    for raw in sources {
        let src = Path::new(raw.trim());
        if !src.exists() || is_drive_root(src) { continue; }
        let dst = resolve_non_colliding_dst(src, dest_dir)?;
        if src.is_dir() {
            copy_dir_recursive_local(src, &dst)?;
        } else {
            fs::copy(src, &dst)?;
        }
        count += 1;
    }
    Ok(count)
}

fn local_fs_move_impl(sources: &[String], dest_dir: &Path) -> Result<usize> {
    if !dest_dir.is_dir() {
        return Err(anyhow::anyhow!("Destination directory does not exist"));
    }
    let dest_canon = fs::canonicalize(dest_dir)?;
    let mut count = 0usize;
    for raw in sources {
        let src = Path::new(raw.trim());
        if !src.exists() || is_drive_root(src) { continue; }
        let src_canon = fs::canonicalize(src)?;
        if src.is_dir() && dest_canon.starts_with(&src_canon) {
            return Err(anyhow::anyhow!("Cannot move a directory into itself or its descendant"));
        }
        let name = src.file_name().ok_or_else(|| anyhow::anyhow!("Invalid source filename"))?;
        let dst = dest_dir.join(name);
        if dst == src { continue; }
        if dst.exists() {
            return Err(anyhow::anyhow!("Target already exists: {}", dst.display()));
        }
        if fs::rename(src, &dst).is_err() {
            if src.is_dir() {
                copy_dir_recursive_local(src, &dst)?;
                fs::remove_dir_all(src)?;
            } else {
                fs::copy(src, &dst)?;
                fs::remove_file(src)?;
            }
        }
        count += 1;
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_local_fs_crud_roundtrip() {
        let root = std::env::temp_dir().join(format!("storm_fs_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir_a = root.join("a");
        let dir_b = root.join("b");
        local_fs_mkdir_impl(&dir_a).unwrap();
        local_fs_mkdir_impl(&dir_b).unwrap();
        let f1 = dir_a.join("hello.txt");
        fs::write(&f1, b"storm").unwrap();

        let renamed = local_fs_rename_impl(&f1, "world.txt").unwrap();
        assert!(renamed.is_file());
        assert_eq!(local_fs_copy_impl(&[renamed.to_string_lossy().into()], &dir_b).unwrap(), 1);
        assert!(dir_b.join("world.txt").is_file());
        assert_eq!(local_fs_copy_impl(&[renamed.to_string_lossy().into()], &dir_a).unwrap(), 1);
        assert!(dir_a.join("world (copy).txt").is_file());
        assert_eq!(local_fs_move_impl(&[dir_a.join("world (copy).txt").to_string_lossy().into()], &dir_b).unwrap(), 1);
        assert!(dir_b.join("world (copy).txt").is_file());
        assert_eq!(local_fs_delete_impl(&[dir_a.to_string_lossy().into(), dir_b.to_string_lossy().into()]).unwrap(), 2);
        let _ = fs::remove_dir_all(&root);
    }
}
