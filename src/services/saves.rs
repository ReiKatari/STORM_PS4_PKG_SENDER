//! Full PS4 Saves Manager:
//! - Lists users, usernames, Account IDs, saves with REAL game titles & covers (icon0.png)
//! - Single & Bulk backup into folder or ZIP with storm_save_manifest.json + Apollo structure
//! - Restore & Direct Console-to-Console Transfer (checks Account ID match!)
use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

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
    #[serde(default)]
    pub has_keystone: bool,
    #[serde(default)]
    pub keystone_sha256: String,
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
    #[serde(default)]
    pub includes_trophies: bool,
    #[serde(default)]
    pub keystones: HashMap<String, String>,
    pub saves: Vec<Ps4SaveEntry>,
}

pub fn sanitize_save_segment(v: &str) -> String {
    let c: String = v
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-')
        .collect();
    if c.is_empty() { "unknown".to_string() } else { c }
}

/// Lists all saves from a PS4 console via INSTALLER 2.0.0 `/api/saves/list` (fast)
/// with automatic fallback to direct GoldHEN FTP `2121` scan, and caches `icon0.png` covers.
pub async fn list_console_saves(ip: &str, ftp_port: u16, icons_cache_dir: &Path) -> Result<Vec<Ps4SaveEntry>> {
    list_console_saves_with_port(ip, 12813, ftp_port, icons_cache_dir).await
}

pub async fn list_console_saves_with_port(ip: &str, http_port: u16, ftp_port: u16, icons_cache_dir: &Path) -> Result<Vec<Ps4SaveEntry>> {
    crate::services::ps4_client::validate_ps4_ip(ip)?;
    let port = if http_port == 0 { 12813 } else { http_port };
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(6)).build()?;
    let mut entries = Vec::new();

    // 1. Try fast INSTALLER 2.0.0+ API first
    if let Ok(resp) = client.get(format!("http://{ip}:{port}/api/saves/list")).send().await {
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
                                has_keystone: false,
                                keystone_sha256: String::new(),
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
                        has_keystone: false,
                        keystone_sha256: String::new(),
                    });
                }
            }
        }

        // Cache game icons (icon0.png) and read keystone fingerprint locally
        let _ = fs::create_dir_all(&cache_dir);
        let safe_seg = |v: &str| -> String {
            let c: String = v.chars().filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-').collect();
            if c.is_empty() { "unknown".to_string() } else { c }
        };
        for item in &mut out {
            let stid = safe_seg(&item.title_id);
            let ic_path = cache_dir.join(format!("{stid}.png"));
            if !ic_path.is_file() {
                if let Ok(bytes) = ftp.read_bytes(&format!("/user/appmeta/{stid}/icon0.png"), 2 * 1024 * 1024) {
                    if bytes.starts_with(b"\x89PNG") {
                        let _ = fs::write(&ic_path, &bytes);
                    }
                }
            }
            if let Some(ks) = read_keystone_from_appmeta(&mut ftp, &stid) {
                item.has_keystone = true;
                item.keystone_sha256 = format!("{:x}", Sha256::digest(&ks))[..16].to_string();
            }
        }
        ftp.quit();
        Ok(out)
    })
    .await??;

    Ok(enriched)
}

fn read_keystone_from_appmeta(ftp: &mut FtpClient, title_id: &str) -> Option<Vec<u8>> {
    for base in ["/user/appmeta", "/mnt/ext0/user/appmeta"] {
        if let Ok(bytes) = ftp.read_bytes(&format!("{base}/{title_id}/keystone"), 4096) {
            if bytes.len() >= 32 {
                return Some(bytes);
            }
        }
    }
    None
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

/// Backup one or multiple saves (+ keystone + optional trophies) into a timestamped folder (and optional Apollo-compatible ZIP).
pub async fn backup_saves(
    ip: &str,
    ftp_port: u16,
    selected: Vec<Ps4SaveEntry>,
    dest_root: &Path,
    create_zip: bool,
    include_trophies: bool,
) -> Result<PathBuf> {
    if selected.is_empty() {
        return Err(anyhow!("No saves selected for backup"));
    }
    let ts = chrono::Local::now().format("%d.%m.%Y_%H-%M-%S");
    let safe_label_seg = |v: &str| -> String {
        let c: String = v.chars().filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-').collect();
        if c.is_empty() { "SAVE".to_string() } else { c }
    };
    let label = if selected.len() == 1 {
        safe_label_seg(&selected[0].title_id)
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
        let mut keystones: HashMap<String, String> = HashMap::new();
        let mut backed_trophy_users = std::collections::HashSet::<String>::new();

        let safe_seg = |v: &str| -> String {
            let c: String = v.chars().filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-').collect();
            if c.is_empty() { "unknown".to_string() } else { c }
        };
        for s in &sel_c {
            if !(s.remote_path.starts_with("/user/home/") || s.remote_path.starts_with("/mnt/"))
                || s.remote_path.contains("..")
            {
                return Err(anyhow!("Invalid remote save path: {}", s.remote_path));
            }
            let suid = safe_seg(&s.user_id);
            let stid = safe_seg(&s.title_id);
            let local_save = bdir_c.join("user").join("home").join(&suid).join("savedata").join(&stid);
            let _ = ftp.download_dir_recursive(&s.remote_path, &local_save)?;
            // Also backup savedata_meta if present (prevents corrupted save metadata on restore)
            let remote_meta = format!("/user/home/{}/savedata_meta/{}", suid, stid);
            let local_meta = bdir_c.join("user").join("home").join(&suid).join("savedata_meta").join(&stid);
            let _ = ftp.download_dir_recursive(&remote_meta, &local_meta);
            // Backup matching keystone alongside save to avoid CE-33116-4 on restore/transfer
            if let Some(ks) = read_keystone_from_appmeta(&mut ftp, &stid) {
                let ks_dir = bdir_c.join("keystones").join(&stid);
                let _ = fs::create_dir_all(&ks_dir);
                let _ = fs::write(ks_dir.join("keystone"), &ks);
                keystones.insert(stid.clone(), format!("{:x}", Sha256::digest(&ks))[..16].to_string());
            }
            if include_trophies && backed_trophy_users.insert(suid.clone()) {
                let tr_local = bdir_c.join("user").join("home").join(&suid).join("trophy");
                let _ = ftp.download_dir_recursive(&format!("/user/home/{}/trophy", suid), &tr_local);
            }
            // Also include Apollo-compatible mirror layout
            let apollo_save = bdir_c.join("PS4").join("APOLLO").join(format!("{}_{}", suid, stid));
            let _ = copy_dir_recursive(&local_save, &apollo_save);
        }

        let manifest = SaveBackupManifest {
            created_at: chrono::Local::now().format("%d.%m.%Y %H:%M").to_string(),
            source_ip: ip_c,
            source_user_id: sel_c[0].user_id.clone(),
            source_username: sel_c[0].username.clone(),
            source_account_id: sel_c[0].account_id.clone(),
            apollo_compatible: true,
            includes_trophies: include_trophies,
            keystones,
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
        let _ = fs::remove_dir_all(&backup_dir);
        return Ok(zip_path);
    }
    Ok(backup_dir)
}

/// Restore or transfer saves directly from Source PS4 -> Target PS4 (single or bulk!).
/// Verifies BOTH Account ID and keystone SHA-256 match to prevent CE-33116-4.
#[allow(clippy::too_many_arguments)]
pub async fn transfer_saves_console_to_console(
    src_ip: &str,
    src_ftp_port: u16,
    dst_ip: &str,
    dst_ftp_port: u16,
    target_user_id: &str,
    saves: Vec<Ps4SaveEntry>,
    apollo_staging_on_target: bool,
    inject_keystone: bool,
    include_trophies: bool,
) -> Result<(usize, String)> {
    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let tmp = std::env::temp_dir().join(format!("storm_transfer_{}", rand::random::<u64>()));
    let _tmp_guard = TempDirGuard(tmp.clone());
    let backup_dir = backup_saves(src_ip, src_ftp_port, saves.clone(), &tmp, false, include_trophies).await?;

    let dst_ip_c = dst_ip.to_string();
    let safe_seg = |v: &str| -> String {
        let c: String = v.chars().filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-').collect();
        if c.is_empty() { "unknown".to_string() } else { c }
    };
    let t_uid = safe_seg(target_user_id);
    let src_acc = saves.first().map(|s| s.account_id.clone()).unwrap_or_default();

    let (uploaded, warning) = tokio::task::spawn_blocking(move || -> Result<(usize, String)> {
        let safe_seg = |v: &str| -> String {
            let c: String = v.chars().filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-').collect();
            if c.is_empty() { "unknown".to_string() } else { c }
        };
        let mut ftp = FtpClient::connect(&dst_ip_c, dst_ftp_port, 10)?;
        let dst_acc = ftp
            .read_bytes(&format!("/system_data/priv/home/{t_uid}/np/account.dat"), 16)
            .ok()
            .filter(|b| b.len() >= 8)
            .map(|b| format!("{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}", b[7], b[6], b[5], b[4], b[3], b[2], b[1], b[0]))
            .unwrap_or_default();

        let mut warnings = Vec::new();
        let account_mismatch = !src_acc.is_empty() && !dst_acc.is_empty() && src_acc != dst_acc;
        if account_mismatch {
            warnings.push(format!(
                "Account ID mismatch ({src_acc} vs {dst_acc}) - staged to /data/apollo/ for Apollo Save Tool resign."
            ));
        }

        let mut count = 0usize;
        for s in &saves {
            let suid = safe_seg(&s.user_id);
            let stid = safe_seg(&s.title_id);
            let local_save = backup_dir.join("user").join("home").join(&suid).join("savedata").join(&stid);
            if !local_save.is_dir() { continue; }
            let src_ks_path = backup_dir.join("keystones").join(&stid).join("keystone");
            let mut ks_mismatch = false;
            if src_ks_path.is_file() {
                if let Ok(src_ks) = fs::read(&src_ks_path) {
                    let src_h = format!("{:x}", Sha256::digest(&src_ks))[..16].to_string();
                    if let Some(dst_ks) = read_keystone_from_appmeta(&mut ftp, &stid) {
                        let dst_h = format!("{:x}", Sha256::digest(&dst_ks))[..16].to_string();
                        if src_h != dst_h {
                            if inject_keystone {
                                let _ = ftp.upload_bytes(&format!("/user/appmeta/{stid}/keystone.orig.bak"), &dst_ks);
                                let _ = ftp.upload_bytes(&format!("/user/appmeta/{stid}/keystone"), &src_ks);
                                warnings.push(format!("{stid} keystone injected (backup saved as keystone.orig.bak)."));
                            } else {
                                ks_mismatch = true;
                                warnings.push(format!("{stid} keystone mismatch ({src_h} vs {dst_h}, CE-33116-4 risk) - staged to /data/apollo/."));
                            }
                        }
                    }
                }
            }
            if apollo_staging_on_target || account_mismatch || ks_mismatch {
                let remote_apollo = format!("/data/apollo/{t_uid}_{stid}");
                ftp.upload_dir_recursive(&local_save, &remote_apollo)?;
            } else {
                let remote_save = format!("/user/home/{t_uid}/savedata/{stid}");
                ftp.upload_dir_recursive(&local_save, &remote_save)?;
                let local_meta = backup_dir.join("user").join("home").join(&suid).join("savedata_meta").join(&stid);
                if local_meta.is_dir() {
                    let _ = ftp.upload_dir_recursive(&local_meta, &format!("/user/home/{t_uid}/savedata_meta/{stid}"));
                }
            }
            count += 1;
        }
        if include_trophies {
            if let Some(first) = saves.first() {
                let first_uid = sanitize_save_segment(&first.user_id);
                let tr_local = backup_dir.join("user").join("home").join(&first_uid).join("trophy");
                if tr_local.is_dir() {
                    let _ = ftp.upload_dir_recursive(&tr_local, &format!("/user/home/{t_uid}/trophy"));
                }
            }
        }
        ftp.quit();
        let _ = fs::remove_dir_all(&tmp);
        Ok((count, warnings.join(" ")))
    })
    .await??;

    Ok((uploaded, warning))
}

/// Restore a local backup folder (or .zip) onto a PS4 console, checking savedata + keystone + optional trophies.
pub async fn restore_local_backup(
    dst_ip: &str,
    dst_ftp_port: u16,
    backup_path: &Path,
    target_user_id: &str,
    inject_keystone: bool,
) -> Result<(usize, String)> {
    struct RestoreTmpGuard(Option<PathBuf>);
    impl Drop for RestoreTmpGuard {
        fn drop(&mut self) {
            if let Some(p) = &self.0 {
                let _ = fs::remove_dir_all(p);
            }
        }
    }
    let mut work_dir = backup_path.to_path_buf();
    let mut temp_cleanup: Option<PathBuf> = None;
    let mut _restore_guard = RestoreTmpGuard(None);

    if backup_path.is_file() && backup_path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("zip")).unwrap_or(false) {
        let tmp = std::env::temp_dir().join(format!("storm_restore_{}", rand::random::<u64>()));
        _restore_guard.0 = Some(tmp.clone());
        let bp_c = backup_path.to_path_buf();
        let tmp_c = tmp.clone();
        tokio::task::spawn_blocking(move || {
            crate::archive::fast_extract::extract_archive_fast(
                &bp_c,
                &tmp_c,
                "",
                crate::archive::scheduler::ResourceProfile::Turbo,
                false,
                std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
                None,
            )
        }).await??;
        work_dir = tmp.clone();
        temp_cleanup = Some(tmp);
    }

    crate::services::ps4_client::validate_ps4_ip(dst_ip)?;
    let ip_c = dst_ip.to_string();
    let uid = sanitize_save_segment(target_user_id);
    if uid == "unknown" {
        return Err(anyhow!("Invalid target PS4 user ID"));
    }
    let (count, note) = tokio::task::spawn_blocking(move || -> Result<(usize, String)> {
        let mut ftp = FtpClient::connect(&ip_c, dst_ftp_port, 10)?;
        let mut restored = 0usize;
        let mut warnings = Vec::new();
        // Verify source Account ID from manifest against target PS4 console to avoid CE-33116-4
        let manifest_acc = fs::read_to_string(work_dir.join("storm_save_manifest.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<SaveBackupManifest>(&s).ok())
            .map(|m| m.source_account_id)
            .unwrap_or_default();
        let dst_acc = ftp
            .read_bytes(&format!("/system_data/priv/home/{uid}/np/account.dat"), 16)
            .ok()
            .filter(|b| b.len() >= 8)
            .map(|b| format!("{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}", b[7], b[6], b[5], b[4], b[3], b[2], b[1], b[0]))
            .unwrap_or_default();
        let account_mismatch = !manifest_acc.is_empty() && !dst_acc.is_empty() && manifest_acc != dst_acc;
        if account_mismatch {
            warnings.push(format!(
                "Account ID mismatch ({manifest_acc} vs {dst_acc}) - staged to /data/apollo/ for Apollo Save Tool resign."
            ));
        }
        let user_root = work_dir.join("user").join("home");
        if user_root.is_dir() {
            for u in fs::read_dir(&user_root)?.flatten() {
                let sd = u.path().join("savedata");
                if sd.is_dir() {
                    for g in fs::read_dir(&sd)?.flatten() {
                        if g.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                            let raw_tid = g.file_name().to_string_lossy().to_string();
                            let tid = sanitize_save_segment(&raw_tid);
                            if tid != raw_tid || tid == "unknown" {
                                continue;
                            }
                            let src_ks_p = work_dir.join("keystones").join(&tid).join("keystone");
                            let mut stage_apollo = account_mismatch;
                            if src_ks_p.is_file() {
                                if let Ok(src_ks) = fs::read(&src_ks_p) {
                                    let sh = format!("{:x}", Sha256::digest(&src_ks))[..16].to_string();
                                    if let Some(dst_ks) = read_keystone_from_appmeta(&mut ftp, &tid) {
                                        let dh = format!("{:x}", Sha256::digest(&dst_ks))[..16].to_string();
                                        if sh != dh {
                                            if inject_keystone {
                                                let _ = ftp.upload_bytes(&format!("/user/appmeta/{tid}/keystone.orig.bak"), &dst_ks);
                                                let _ = ftp.upload_bytes(&format!("/user/appmeta/{tid}/keystone"), &src_ks);
                                            } else {
                                                stage_apollo = true;
                                                warnings.push(format!("{tid} keystone mismatch (CE-33116-4) - copied to /data/apollo/"));
                                            }
                                        }
                                    }
                                }
                            }
                            let remote = if stage_apollo {
                                format!("/data/apollo/{uid}_{tid}")
                            } else {
                                format!("/user/home/{uid}/savedata/{tid}")
                            };
                            ftp.upload_dir_recursive(&g.path(), &remote)?;
                            if !stage_apollo {
                                let meta_dir = u.path().join("savedata_meta").join(&tid);
                                if meta_dir.is_dir() {
                                    let _ = ftp.upload_dir_recursive(&meta_dir, &format!("/user/home/{uid}/savedata_meta/{tid}"));
                                }
                            }
                            restored += 1;
                        }
                    }
                }
                let tr = u.path().join("trophy");
                if tr.is_dir() {
                    let _ = ftp.upload_dir_recursive(&tr, &format!("/user/home/{uid}/trophy"));
                }
            }
        }
        ftp.quit();
        Ok((restored, warnings.join(" ")))
    })
    .await??;

    if let Some(t) = temp_cleanup {
        let _ = fs::remove_dir_all(t);
    }
    Ok((count, note))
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
    for entry in walkdir::WalkDir::new(src).into_iter().filter_map(|e| e.ok()) {
        let p = entry.path();
        if !p.is_file() { continue; }
        let rel = p.strip_prefix(src).unwrap_or(p).to_string_lossy().replace('\\', "/");
        zw.start_file(rel, opts)?;
        let mut f = File::open(p)?;
        std::io::copy(&mut f, &mut zw)?;
    }
    zw.finish()?;
    Ok(())
}
