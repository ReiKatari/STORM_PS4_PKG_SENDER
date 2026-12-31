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
                    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp") {
                        Err(anyhow::anyhow!("Preview allowed only for image files"))
                    } else if p.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
                        Err(anyhow::anyhow!("Invalid local image path"))
                    } else if fs::metadata(&p).map(|m| m.len() > 16 * 1024 * 1024).unwrap_or(true) {
                        Err(anyhow::anyhow!("Image not found or exceeds 16 MB limit"))
                    } else {
                        fs::read(&p).map_err(|e| e.into())
                    }
                };
                match bytes_res {
                    Ok(raw) => {
                        let mime = if raw.starts_with(b"\xff\xd8") { "image/jpeg" }
                            else if raw.len() >= 12 && &raw[0..4] == b"RIFF" && &raw[8..12] == b"WEBP" { "image/webp" }
                            else { "image/png" };
                        let b64 = base64::engine::general_purpose::STANDARD.encode(&raw);
                        IpcResponse::ok(json!({ "dataUrl": format!("data:{mime};base64,{b64}") }))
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
