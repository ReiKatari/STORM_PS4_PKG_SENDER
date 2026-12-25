//! Full PS4 Saves Manager:
//! - Lists users, usernames, Account IDs, saves with REAL game titles & covers (icon0.png)
//! - Single & Bulk backup into folder or ZIP with storm_save_manifest.json + Apollo structure
//! - Restore & Direct Console-to-Console Transfer (checks Account ID match!)
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::services::ftp_client::FtpClient;
use crate::services::pkg::SfoDocument;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ps4SaveEntry {
    pub user_id: String,
    pub username: String,
    pub account_id: String,
    pub title_id: String,
    pub game_title: String,
    pub remote_path: String,
    pub file_count: usize,
    pub size_bytes: u64,
    pub modified: String,
    pub icon_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveBackupManifest {
    pub created_at: String,
    pub source_ip: String,
    pub source_user_id: String,
    pub source_username: String,
    pub source_account_id: String,
    pub apollo_compatible: bool,
    pub saves: Vec<Ps4SaveEntry>,
}

/// Lists all saves from a PS4 console via INSTALLER 2.0.0 `/api/saves/list` (fast)
/// with automatic fallback to direct GoldHEN FTP `2121` scan, and caches `icon0.png` covers.
pub async fn list_console_saves(ip: &str, ftp_port: u16, icons_cache_dir: &Path) -> Result<Vec<Ps4SaveEntry>> {
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(6)).build()?;
    let mut entries = Vec::new();

    // 1. Try fast INSTALLER 2.0.0 API first
    if let Ok(resp) = client.get(format!("http://{ip}:12813/api/saves/list")).send().await {
        if let Ok(val) = resp.json::<Value>().await {
            if let Some(users) = val.get("users").and_then(|v| v.as_array()) {
                for u in users {
                    let uid = u.get("userId").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    let uname = u.get("username").and_then(|x| x.as_str()).unwrap_or(&uid).to_string();
                    let acc_id = u.get("accountId").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    if let Some(saves) = u.get("saves").and_then(|v| v.as_array()) {
                        for s in saves {
                            let tid = s.get("titleId").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let title = s.get("title").and_then(|x| x.as_str()).unwrap_or(&tid).to_string();
                            let rpath = s.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let files = s.get("files").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
                            let bytes = s.get("sizeBytes").and_then(|x| x.as_u64()).unwrap_or(0);
                            let mtime = s.get("mtime").and_then(|x| x.as_i64()).unwrap_or(0);
                            let modified = chrono::DateTime::from_timestamp(mtime, 0)
                                .map(|dt| dt.format("%d.%m.%Y %H:%M").to_string())
                                .unwrap_or_default();
                            entries.push(Ps4SaveEntry {
                                user_id: uid.clone(),
                                username: uname.clone(),
                                account_id: acc_id.clone(),
                                title_id: tid.clone(),
                                game_title: title,
                                remote_path: rpath,
                                file_count: files,
                                size_bytes: bytes,
                                modified,
                                icon_url: format!("/api/save-icon/{tid}"),
                            });
                        }
                    }
                }
            }
        }
    }

    // 2. Fallback or cover/title enrichment via GoldHEN FTP
    let ip_c = ip.to_string();
    let cache_dir = icons_cache_dir.to_path_buf();
    let need_ftp_scan = entries.is_empty();
    let enriched = tokio::task::spawn_blocking(move || -> Result<Vec<Ps4SaveEntry>> {
        let Ok(mut ftp) = FtpClient::connect(&ip_c, ftp_port, 5) else {
            return Ok(entries);
        };
        let mut out = entries;
        if need_ftp_scan {
            let users = ftp.list_dir("/user/home").unwrap_or_default();
            for u in users.into_iter().filter(|e| e.is_dir) {
                let uid = u.name;
                let uname = ftp
                    .read_bytes(&format!("/user/home/{uid}/username.dat"), 64)
                    .ok()
                    .map(|b| String::from_utf8_lossy(&b).trim_matches('\0').trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| uid.clone());
                let acc_id = ftp
                    .read_bytes(&format!("/system_data/priv/home/{uid}/np/account.dat"), 16)
                    .ok()
                    .filter(|b| b.len() >= 8)
                    .map(|b| {
                        format!(
                            "{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
                            b[7], b[6], b[5], b[4], b[3], b[2], b[1], b[0]
                        )
                    })
                    .unwrap_or_default();

                let save_dirs = ftp.list_dir(&format!("/user/home/{uid}/savedata")).unwrap_or_default();
                for sd in save_dirs.into_iter().filter(|e| e.is_dir) {
                    let tid = sd.name;
                    let title = read_title_from_appmeta(&mut ftp, &tid).unwrap_or_else(|| tid.clone());
                    let inner = ftp.list_dir(&sd.path).unwrap_or_default();
                    let size_bytes: u64 = inner.iter().filter(|x| !x.is_dir).map(|x| x.size).sum();
                    out.push(Ps4SaveEntry {
                        user_id: uid.clone(),
                        username: uname.clone(),
                        account_id: acc_id.clone(),
                        title_id: tid.clone(),
                        game_title: title,
                        remote_path: sd.path,
                        file_count: inner.len(),
                        size_bytes,
                        modified: sd.modified,
                        icon_url: format!("/api/save-icon/{tid}"),
                    });
                }
            }
        }

        // Cache game icons (icon0.png) locally so UI shows real covers smoothly
        let _ = fs::create_dir_all(&cache_dir);
        for item in &out {
            let ic_path = cache_dir.join(format!("{}.png", item.title_id));
            if !ic_path.is_file() {
                if let Ok(bytes) = ftp.read_bytes(&format!("/user/appmeta/{}/icon0.png", item.title_id), 2 * 1024 * 1024) {
                    if bytes.starts_with(b"\x89PNG") {
                        let _ = fs::write(&ic_path, &bytes);
                    }
                }
            }
        }
        ftp.quit();
        Ok(out)
    })
    .await??;

    Ok(enriched)
}

fn read_title_from_appmeta(ftp: &mut FtpClient, title_id: &str) -> Option<String> {
    for base in ["/user/appmeta", "/mnt/ext0/user/appmeta"] {
        if let Ok(bytes) = ftp.read_bytes(&format!("{base}/{title_id}/param.sfo"), 128 * 1024) {
            if let Ok(doc) = SfoDocument::parse(&bytes) {
                let t = doc.get_str("TITLE");
                if !t.is_empty() {
                    return Some(t);
                }
            }
        }
    }
    None
}

/// Backup one or multiple saves into a timestamped folder (and optional Apollo-compatible ZIP).
pub async fn backup_saves(
    ip: &str,
    ftp_port: u16,
    selected: Vec<Ps4SaveEntry>,
    dest_root: &Path,
    create_zip: bool,
) -> Result<PathBuf> {
    if selected.is_empty() {
        return Err(anyhow!("No saves selected for backup"));
    }
    let ts = chrono::Local::now().format("%d.%m.%Y_%H-%M-%S");
    let label = if selected.len() == 1 {
        selected[0].title_id.clone()
    } else {
        format!("BULK_{}_SAVES", selected.len())
    };
    let backup_dir = dest_root.join(format!("PS4_SAVE_{label}_{ts}"));
    let ip_c = ip.to_string();
    let sel_c = selected.clone();
    let bdir_c = backup_dir.clone();

    tokio::task::spawn_blocking(move || -> Result<()> {
        fs::create_dir_all(&bdir_c)?;
        let mut ftp = FtpClient::connect(&ip_c, ftp_port, 10)?;

        for s in &sel_c {
            let local_save = bdir_c.join("user").join("home").join(&s.user_id).join("savedata").join(&s.title_id);
            let _ = ftp.download_dir_recursive(&s.remote_path, &local_save)?;
            // Also include Apollo-compatible mirror layout
            let apollo_save = bdir_c.join("PS4").join("APOLLO").join(format!("{}_{}", s.user_id, s.title_id));
            let _ = copy_dir_recursive(&local_save, &apollo_save);
        }

        let manifest = SaveBackupManifest {
            created_at: chrono::Local::now().format("%d.%m.%Y %H:%M").to_string(),
            source_ip: ip_c,
            source_user_id: sel_c[0].user_id.clone(),
            source_username: sel_c[0].username.clone(),
            source_account_id: sel_c[0].account_id.clone(),
            apollo_compatible: true,
            saves: sel_c,
        };
        fs::write(bdir_c.join("storm_save_manifest.json"), serde_json::to_vec_pretty(&manifest)?)?;
        ftp.quit();
        Ok(())
    })
    .await??;

    if create_zip {
        let zip_path = backup_dir.with_extension("zip");
        let bdir_z = backup_dir.clone();
        let zp = zip_path.clone();
        tokio::task::spawn_blocking(move || zip_folder(&bdir_z, &zp)).await??;
        return Ok(zip_path);
    }
    Ok(backup_dir)
}

/// Restore or transfer saves directly from Source PS4 -> Target PS4 (single or bulk!).
/// Returns warning string if source/target Account IDs differ (advises Apollo resign on target console).
pub async fn transfer_saves_console_to_console(
    src_ip: &str,
    src_ftp_port: u16,
    dst_ip: &str,
    dst_ftp_port: u16,
    target_user_id: &str,
    saves: Vec<Ps4SaveEntry>,
    apollo_staging_on_target: bool,
) -> Result<(usize, String)> {
    let tmp = std::env::temp_dir().join(format!("storm_transfer_{}", rand::random::<u64>()));
    let backup_dir = backup_saves(src_ip, src_ftp_port, saves.clone(), &tmp, false).await?;

    let dst_ip_c = dst_ip.to_string();
    let t_uid = target_user_id.to_string();
    let src_acc = saves.first().map(|s| s.account_id.clone()).unwrap_or_default();

    let (uploaded, warning) = tokio::task::spawn_blocking(move || -> Result<(usize, String)> {
        let mut ftp = FtpClient::connect(&dst_ip_c, dst_ftp_port, 10)?;
        let dst_acc = ftp
            .read_bytes(&format!("/system_data/priv/home/{t_uid}/np/account.dat"), 16)
            .ok()
            .filter(|b| b.len() >= 8)
            .map(|b| format!("{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}", b[7], b[6], b[5], b[4], b[3], b[2], b[1], b[0]))
            .unwrap_or_default();

        let mut warning = String::new();
        if !src_acc.is_empty() && !dst_acc.is_empty() && src_acc != dst_acc {
            warning = format!(
                "Account ID mismatch ({src_acc} vs {dst_acc}). Copied to Apollo folder for 1-click resign via Apollo Save Tool."
            );
        }

        let mut count = 0usize;
        for s in &saves {
            let local_save = backup_dir.join("user").join("home").join(&s.user_id).join("savedata").join(&s.title_id);
            if !local_save.is_dir() { continue; }
            if apollo_staging_on_target || !warning.is_empty() {
                let remote_apollo = format!("/data/apollo/{}_{}", t_uid, s.title_id);
                ftp.upload_dir_recursive(&local_save, &remote_apollo)?;
            } else {
                let remote_save = format!("/user/home/{t_uid}/savedata/{}", s.title_id);
                ftp.upload_dir_recursive(&local_save, &remote_save)?;
            }
            count += 1;
        }
        ftp.quit();
        let _ = fs::remove_dir_all(&tmp);
        Ok((count, warning))
    })
    .await??;

    Ok((uploaded, warning))
}

/// Restore a local backup folder (or .zip) onto a PS4 console.
pub async fn restore_local_backup(
    dst_ip: &str,
    dst_ftp_port: u16,
    backup_path: &Path,
    target_user_id: &str,
) -> Result<usize> {
    let mut work_dir = backup_path.to_path_buf();
    let mut temp_cleanup: Option<PathBuf> = None;

    if backup_path.is_file() && backup_path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("zip")).unwrap_or(false) {
        let tmp = std::env::temp_dir().join(format!("storm_restore_{}", rand::random::<u64>()));
        crate::archive::fast_extract::extract_archive_fast(
            backup_path,
            &tmp,
            "",
            crate::archive::scheduler::ResourceProfile::Turbo,
            false,
            std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            None,
        )?;
        work_dir = tmp.clone();
        temp_cleanup = Some(tmp);
    }

    let ip_c = dst_ip.to_string();
    let uid = target_user_id.to_string();
    let count = tokio::task::spawn_blocking(move || -> Result<usize> {
        let mut ftp = FtpClient::connect(&ip_c, dst_ftp_port, 10)?;
        let mut restored = 0usize;
        let user_root = work_dir.join("user").join("home");
        if user_root.is_dir() {
            for u in fs::read_dir(&user_root)?.flatten() {
                let sd = u.path().join("savedata");
                if sd.is_dir() {
                    for g in fs::read_dir(&sd)?.flatten() {
                        if g.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                            let tid = g.file_name().to_string_lossy().to_string();
                            let remote = format!("/user/home/{uid}/savedata/{tid}");
                            ftp.upload_dir_recursive(&g.path(), &remote)?;
                            restored += 1;
                        }
                    }
                }
            }
        }
        ftp.quit();
        Ok(restored)
    })
    .await??;

    if let Some(t) = temp_cleanup {
        let _ = fs::remove_dir_all(t);
    }
    Ok(count)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in walkdir::WalkDir::new(src).into_iter().filter_map(|e| e.ok()) {
        let rel = entry.path().strip_prefix(src).unwrap_or(entry.path());
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else {
            if let Some(p) = target.parent() { fs::create_dir_all(p)?; }
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn zip_folder(src: &Path, zip_path: &Path) -> Result<()> {
    let file = File::create(zip_path)?;
    let mut zw = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut buf = Vec::new();
    for entry in walkdir::WalkDir::new(src).into_iter().filter_map(|e| e.ok()) {
        let p = entry.path();
        if !p.is_file() { continue; }
        let rel = p.strip_prefix(src).unwrap_or(p).to_string_lossy().replace('\\', "/");
        zw.start_file(rel, opts)?;
        buf.clear();
        File::open(p)?.read_to_end(&mut buf)?;
        zw.write_all(&buf)?;
    }
    zw.finish()?;
    Ok(())
}
