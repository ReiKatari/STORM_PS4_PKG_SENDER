//! RuTracker, PS4 portals, FPKGi, archive extraction, STORM TORRENT, and pipeline IPC handlers.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use base64::Engine;
use serde_json::{json, Value};

use super::{bool_arg, str_arg, AppController, IpcResponse};
use crate::archive::fast_extract::extract_archive_fast;
use crate::archive::scheduler::ResourceProfile;
use crate::models::PipelineJob;
use crate::services::{pipeline, portals, ps4_tools, rutracker, torrent_engine};
use crate::storage;

impl AppController {
    pub(super) async fn handle_portals_cmd(&self, cmd: &str, payload: &Value) -> Option<IpcResponse> {
        let s = |k: &str| str_arg(payload, k);
        let b = |k: &str, def: bool| bool_arg(payload, k, def);

        let resp = match cmd {
            "rutracker_instant_search" => {
                self.inner.lock().unwrap_or_else(|e| e.into_inner()).first_catalog_loaded.store(true, Ordering::Relaxed);
                let q = s("query");
                let rus_only = b("rusOnly", false);
                let limit = payload.get("limit").and_then(|v| v.as_u64()).unwrap_or(5000) as usize;
                let hits = rutracker::search_ps4_instant(&q, rus_only, limit);
                IpcResponse::ok(json!({
                    "hits": hits,
                    "needsBrowser": false,
                    "live": false,
                    "indexTotal": rutracker::cached_offline_index_len(),
                    "pvcTotal": rutracker::pvc_forum_total(),
                }))
            }


            "rutracker_detail" => {
                let tid = s("topicId");
                let force_refresh = b("forceRefresh", false);
                let (cache_dir, mirror, ck, cf, ua, proxy, use_doh) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.paths.icons_cache_dir.clone(),
                        g.settings.rutracker_mirror.clone(),
                        storage::unprotect_secret(&g.settings.rutracker_cookie),
                        storage::unprotect_secret(&g.settings.rutracker_cf_clearance),
                        g.settings.rutracker_user_agent.clone(),
                        g.settings.rutracker_proxy.clone(),
                        g.settings.rutracker_use_doh,
                    )
                };
                let cache_key = format!("rt:{tid}");
                if !force_refresh {
                    if let Some(cached) = portals::get_cached_game_detail(&cache_dir, &cache_key) {
                        return Some(IpcResponse::ok(json!(cached)));
                    }
                }
                match rutracker::fetch_rutracker_detail(&mirror, &tid, &ck, &cf, &ua, &proxy, use_doh).await {
                    Ok(detail) => {
                        portals::put_cached_game_detail(&cache_dir, cache_key, &detail);
                        IpcResponse::ok(json!(detail))
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }


            "fpkgi_detail" => {
                let title = s("title");
                let title_id = s("titleId");
                let version = s("version");
                let min_fw = s("minFw");
                let cover_url = s("coverUrl");
                let pkg_url = s("pkgUrl");
                let size_bytes = payload.get("sizeBytes").and_then(|v| v.as_u64()).unwrap_or(0);
                let size_text = if size_bytes > 0 {
                    if size_bytes >= 1_073_741_824 { format!("{:.2} GB", size_bytes as f64 / 1_073_741_824.0) }
                    else { format!("{:.1} MB", size_bytes as f64 / 1_048_576.0) }
                } else { String::new() };
                let mut detail = crate::models::PortalDetail {
                    site: "fpkgi".into(),
                    title: title.clone(),
                    url: pkg_url.clone(),
                    cover_url,
                    title_id: title_id.clone(),
                    region: portals::extract_region(&title),
                    firmware: min_fw,
                    version: version.trim().trim_start_matches(|c: char| matches!(c, 'v' | 'V' | '.' | ' ' | '_' | '-')).to_string(),
                    size_text: size_text.clone(),
                    links: if !pkg_url.is_empty() {
                        vec![crate::models::PortalLink {
                            label: if !title.is_empty() { title.clone() } else { "PKG".into() },
                            url: pkg_url,
                            kind: "pkg".into(),
                            provider: "FPKGi".into(),
                            group: "FPKGi JSON".into(),
                            part_role: "base".into(),
                            part_index: 0,
                            size_hint: size_text,
                        }]
                    } else { Vec::new() },
                    ..Default::default()
                };
                let cat_up = s("category").to_ascii_uppercase();
                let is_non_game = matches!(cat_up.as_str(), "HOMEBREW" | "TOOLS" | "EMULATOR" | "MEDIA");
                if !is_non_game {
                    portals::enrich_detail_with_steam(&mut detail).await;
                }
                IpcResponse::ok(json!(detail))
            }


            "rutracker_search" => {
                self.inner.lock().unwrap_or_else(|e| e.into_inner()).first_catalog_loaded.store(true, Ordering::Relaxed);
                let q = s("query");
                let rus_only = b("rusOnly", false);
                let (mirror, ck, cf, ua, proxy, use_doh) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.settings.rutracker_mirror.clone(),
                        storage::unprotect_secret(&g.settings.rutracker_cookie),
                        storage::unprotect_secret(&g.settings.rutracker_cf_clearance),
                        g.settings.rutracker_user_agent.clone(),
                        g.settings.rutracker_proxy.clone(),
                        g.settings.rutracker_use_doh,
                    )
                };
                let (mut hits, needs_browser, live, fallback_reason) =
                    rutracker::search_ps4_live(&mirror, &q, &ck, &cf, &ua, &proxy, use_doh).await;
                if rus_only {
                    hits.retain(|h| h.has_rus);
                }
                IpcResponse::ok(json!({
                    "hits": hits,
                    "needsBrowser": needs_browser,
                    "live": live,
                    "fallbackReason": fallback_reason,
                    "indexTotal": rutracker::cached_offline_index_len(),
                    "pvcTotal": rutracker::pvc_forum_total(),
                }))
            }


            "rutracker_refresh_index" => {
                let (cache_dir, mirror, ck, cf, ua, proxy, use_doh) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.paths.icons_cache_dir.clone(),
                        g.settings.rutracker_mirror.clone(),
                        storage::unprotect_secret(&g.settings.rutracker_cookie),
                        storage::unprotect_secret(&g.settings.rutracker_cf_clearance),
                        g.settings.rutracker_user_agent.clone(),
                        g.settings.rutracker_proxy.clone(),
                        g.settings.rutracker_use_doh,
                    )
                };
                let mut total = match rutracker::refresh_ps4_index_live(&cache_dir).await {
                    Ok(t) => t,
                    Err(e) => {
                        if ck.is_empty() && cf.is_empty() {
                            return Some(IpcResponse::err(e));
                        }
                        rutracker::cached_offline_index_len()
                    }
                };
                let mut crawled = 0usize;
                if !ck.is_empty() || !cf.is_empty() {
                    if let Ok((added, new_tot)) = rutracker::crawl_forum_f973_all_pages(&mirror, &ck, &cf, &ua, &proxy, use_doh, &cache_dir).await {
                        crawled = added;
                        total = new_tot;
                    }
                }
                IpcResponse::ok(json!({
                    "total": total,
                    "crawled": crawled,
                    "pvcTotal": rutracker::pvc_forum_total(),
                }))
            }


            "rutracker_login" => {
                let user = s("username");
                let pass = s("password");
                let (mirror, proxy, use_doh) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (g.settings.rutracker_mirror.clone(), g.settings.rutracker_proxy.clone(), g.settings.rutracker_use_doh)
                };
                match rutracker::login_rutracker(&user, &pass, &mirror, &proxy, use_doh).await {
                    Ok(cookie) => {
                        self.apply_auth_cookies("rutracker", &cookie, "");
                        IpcResponse::ok(json!({ "loggedIn": true }))
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }


            "rutracker_fetch_torrent" => {
                let tid = s("topicId");
                let ih = s("infoHash");
                let (mirror, ck, cf, ua, proxy, use_doh, cache_dir) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.settings.rutracker_mirror.clone(),
                        storage::unprotect_secret(&g.settings.rutracker_cookie),
                        storage::unprotect_secret(&g.settings.rutracker_cf_clearance),
                        g.settings.rutracker_user_agent.clone(),
                        g.settings.rutracker_proxy.clone(),
                        g.settings.rutracker_use_doh,
                        g.paths.icons_cache_dir.clone(),
                    )
                };
                match rutracker::fetch_torrent_bytes_fast(&tid, &ih, &mirror, &ck, &cf, &ua, &proxy, use_doh, &cache_dir).await {
                    Some(bytes) => {
                        let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
                        IpcResponse::ok(json!({ "size": bytes.len(), "base64": b64 }))
                    }
                    None => IpcResponse::err("torrent_fetch_failed"),
                }
            }


            "rutracker_topic" => {
                let tid = s("topicId");
                let (mirror, ck, cf, ua, proxy, use_doh) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.settings.rutracker_mirror.clone(),
                        storage::unprotect_secret(&g.settings.rutracker_cookie),
                        storage::unprotect_secret(&g.settings.rutracker_cf_clearance),
                        g.settings.rutracker_user_agent.clone(),
                        g.settings.rutracker_proxy.clone(),
                        g.settings.rutracker_use_doh,
                    )
                };
                match rutracker::fetch_topic_magnet_and_clouds(&mirror, &tid, &ck, &cf, &ua, &proxy, use_doh).await {
                    Ok((magnet, clouds, needs_browser)) => IpcResponse::ok(json!({ "magnet": magnet, "clouds": clouds, "needsBrowser": needs_browser })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            // ---------- 5 PS4 Portals ----------

            "portal_browse" => {
                let site = s("site");
                let q = s("query");
                let page = payload.get("page").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
                let page_size = payload.get("pageSize").and_then(|v| v.as_u64()).unwrap_or(20) as usize;
                let sub = s("subCat");
                let (pshome_ck, cache_dir, first_flag) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        storage::unprotect_secret(&g.settings.pshome_cookie),
                        g.paths.icons_cache_dir.clone(),
                        g.first_catalog_loaded.clone(),
                    )
                };
                first_flag.store(true, Ordering::Relaxed);
                match portals::browse_portal_page(&site, &q, page, page_size, &pshome_ck, &sub, &cache_dir).await {
                    Ok(res) => IpcResponse::ok(json!(res)),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "portal_detail" => {
                let site = s("site");
                let url = s("url");
                let force_refresh = b("forceRefresh", false);
                let (cache_dir, pshome_ck, dlps_ck) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.paths.icons_cache_dir.clone(),
                        storage::unprotect_secret(&g.settings.pshome_cookie),
                        storage::unprotect_secret(&g.settings.dlps_cookie),
                    )
                };
                let cache_key = format!("portal:{site}:{url}");
                if !force_refresh {
                    if let Some(cached) = portals::get_cached_game_detail(&cache_dir, &cache_key) {
                        return Some(IpcResponse::ok(json!(cached)));
                    }
                }
                match portals::fetch_portal_detail(&site, &url, &pshome_ck, &dlps_ck).await {
                    Ok(detail) => {
                        if !detail.needs_auth {
                            portals::put_cached_game_detail(&cache_dir, cache_key, &detail);
                        }
                        IpcResponse::ok(json!(detail))
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }


            "pshome_login" => {
                let user = s("username");
                let pass = s("password");
                match portals::pshome_login(&user, &pass).await {
                    Ok(cookie) => {
                        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                        g.settings.pshome_cookie = storage::protect_secret(&cookie);
                        g.settings.pshome_username = user;
                        let _ = storage::save_settings(&g.paths, &g.settings);
                        drop(g);
                        self.push_state();
                        IpcResponse::ok(json!({ "loggedIn": true }))
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }


            "pshome_logout" => {
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.settings.pshome_cookie.clear();
                g.settings.pshome_username.clear();
                let _ = storage::save_settings(&g.paths, &g.settings);
                drop(g);
                self.push_state();
                IpcResponse::ok(json!({ "loggedOut": true }))
            }


            "save_site_cookies" => {
                let site = s("site");
                let cookie = s("cookie");
                let ua = s("userAgent");
                if cookie.trim().is_empty() {
                    return Some(IpcResponse::err("Cookie is required"));
                }
                self.apply_auth_cookies(&site, &cookie, &ua);
                IpcResponse::ok(json!({ "saved": true }))
            }

            // ---------- Pipeline (Download -> Fast Extract -> Auto-Install -> Keep/Delete) ----------

            "start_pipeline" => {
                let title = s("title");
                let source = s("source");
                let url = s("url");
                let kind = s("kind"); // "torrent", "magnet", "cloud", "direct", "pkg", "archive", "multipart"
                let mut batch_items: Vec<(String, String, String)> = Vec::new();
                if let Some(arr) = payload.get("items").and_then(|v| v.as_array()) {
                    for it in arr {
                        let iu = it.get("url").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                        let ik = it.get("kind").and_then(|x| x.as_str()).unwrap_or("direct").trim().to_string();
                        let il = it.get("label").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                        if !iu.is_empty() {
                            batch_items.push((iu, ik, il));
                        }
                    }
                }
                if batch_items.is_empty() && !url.trim().is_empty() {
                    batch_items.push((url.trim().to_string(), kind.clone(), title.clone()));
                }
                if batch_items.is_empty() {
                    return Some(IpcResponse::err("No downloadable URLs provided"));
                }
                let delete_after = b("deleteAfter", self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.auto_delete_after_install);
                let auto_install = b("autoInstall", self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.auto_install_after_download);
                let job_id = format!("job-{:08x}", rand::random::<u32>());
                let cancel = Arc::new(AtomicBool::new(false));
                let pause = Arc::new(AtomicBool::new(false));
                let display_title = if !title.is_empty() {
                    if batch_items.len() > 1 { format!("{title} ({} files)", batch_items.len()) } else { title.clone() }
                } else {
                    batch_items[0].0.clone()
                };
                {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    g.pipeline_jobs.insert(0, PipelineJob {
                        id: job_id.clone(),
                        title: display_title,
                        source: source.clone(),
                        stage: "queued".into(),
                        progress: 0.0,
                        speed_bps: 0,
                        downloaded_bytes: 0,
                        total_bytes: 0,
                        delete_after,
                        auto_install,
                        output_files: Vec::new(),
                        error: String::new(),
                        created_at: chrono::Local::now().format("%d.%m.%Y %H:%M").to_string(),
                    });
                }
                let ctrl = self.clone();
                let jid = job_id.clone();
                let cancel_c = cancel.clone();
                let pause_c = pause.clone();
                let handle = self.rt.spawn(async move {
                    ctrl.run_pipeline_job(jid, source, batch_items, delete_after, auto_install, cancel_c, pause_c).await;
                });
                if !handle.is_finished() {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let still_active = g
                        .pipeline_jobs
                        .iter()
                        .any(|j| j.id == job_id && !matches!(j.stage.as_str(), "done" | "error" | "cancelled" | "storm_torrent"));
                    if still_active {
                        g.job_controls.insert(job_id.clone(), super::PipelineJobControl {
                            cancel,
                            pause,
                            abort: handle.abort_handle(),
                        });
                    }
                }
                self.push_state();
                IpcResponse::ok(json!({ "jobId": job_id }))
            }


            "pause_pipeline" => {
                let id = s("id");
                let mut paused = false;
                {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let can_pause = g
                        .pipeline_jobs
                        .iter()
                        .find(|j| j.id == id)
                        .map(|j| matches!(j.stage.as_str(), "queued" | "downloading"))
                        .unwrap_or(false);
                    if can_pause {
                        if let Some(jc) = g.job_controls.get(&id) {
                            jc.pause.store(true, Ordering::SeqCst);
                        }
                        if let Some(j) = g.pipeline_jobs.iter_mut().find(|j| j.id == id) {
                            j.stage = "paused".into();
                            j.speed_bps = 0;
                            paused = true;
                        }
                    }
                }
                self.push_state();
                IpcResponse::ok(json!({ "paused": paused }))
            }


            "resume_pipeline" => {
                let id = s("id");
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(jc) = g.job_controls.get(&id) {
                    jc.pause.store(false, Ordering::SeqCst);
                }
                if let Some(j) = g.pipeline_jobs.iter_mut().find(|j| j.id == id) {
                    if j.stage == "paused" {
                        j.stage = if j.downloaded_bytes == 0 { "queued".into() } else { "downloading".into() };
                    }
                }
                drop(g);
                self.push_state();
                IpcResponse::ok(json!({ "resumed": true }))
            }


            "cancel_pipeline" => {
                let id = s("id");
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                let is_terminal = g
                    .pipeline_jobs
                    .iter()
                    .find(|j| j.id == id)
                    .map(|j| matches!(j.stage.as_str(), "cancelled" | "done" | "error" | "storm_torrent"))
                    .unwrap_or(false);
                if let Some(jc) = g.job_controls.remove(&id) {
                    jc.pause.store(false, Ordering::SeqCst);
                    jc.cancel.store(true, Ordering::SeqCst);
                    let abort = jc.abort;
                    // Give cooperative cleanup (session.stop / partial file removal) up to 1.5s before hard abort
                    self.rt.spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                        abort.abort();
                    });
                }
                if is_terminal {
                    g.pipeline_jobs.retain(|j| j.id != id);
                } else if let Some(j) = g.pipeline_jobs.iter_mut().find(|j| j.id == id) {
                    j.stage = "cancelled".into();
                    j.speed_bps = 0;
                }
                drop(g);
                self.push_state();
                IpcResponse::ok(json!({ "removed": is_terminal }))
            }


            "remove_pipeline" => {
                let id = s("id");
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(jc) = g.job_controls.remove(&id) {
                    jc.pause.store(false, Ordering::SeqCst);
                    jc.cancel.store(true, Ordering::SeqCst);
                    let abort = jc.abort;
                    self.rt.spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                        abort.abort();
                    });
                }
                g.pipeline_jobs.retain(|j| j.id != id);
                drop(g);
                self.push_state();
                IpcResponse::ok(json!({ "removed": true }))
            }


            "extract_archive" => {
                let arch = s("path");
                let dest = s("destDir");
                let delete_after = b("deleteAfter", false);
                let profile = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.extract_profile.clone();
                let res = tokio::task::spawn_blocking(move || {
                    let p = PathBuf::from(&arch);
                    let d = if dest.is_empty() { p.parent().unwrap_or_else(|| Path::new(".")).join(p.file_stem().unwrap_or_default()) } else { PathBuf::from(&dest) };
                    extract_archive_fast(&p, &d, "", ResourceProfile::from_str_name(&profile), delete_after, Arc::new(AtomicBool::new(false)), None)
                }).await;
                match res {
                    Ok(Ok(files)) => {
                        let strs: Vec<String> = files.iter().map(|p| p.to_string_lossy().to_string()).collect();
                        self.add_paths_to_queue(strs.clone());
                        IpcResponse::ok(json!({ "files": strs }))
                    }
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            // ---------- STORM TORRENT / qBittorrent / Torznab ----------

            "storm_torrent_probe" => {
                let (u, usr, pwd, pin) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.settings.storm_torrent_url.clone(),
                        g.settings.storm_torrent_user.clone(),
                        storage::unprotect_secret(&g.settings.storm_torrent_pass),
                        storage::unprotect_secret(&g.settings.storm_torrent_pin),
                    )
                };
                let probe = torrent_engine::storm_torrent_probe(&u, &usr, &pwd, &pin).await;
                IpcResponse::ok(json!(probe))
            }


            "storm_torrent_state" => {
                let ps4_only = b("ps4Only", true);
                let (u, usr, pwd, pin) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.settings.storm_torrent_url.clone(),
                        g.settings.storm_torrent_user.clone(),
                        storage::unprotect_secret(&g.settings.storm_torrent_pass),
                        storage::unprotect_secret(&g.settings.storm_torrent_pin),
                    )
                };
                match torrent_engine::storm_torrent_state(&u, &usr, &pwd, &pin, ps4_only).await {
                    Ok(summary) => IpcResponse::ok(json!(summary)),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "storm_torrent_add" => {
                let mut src = s("url");
                let _source_site = s("source");
                let topic_id = s("topicId");
                let info_hash = s("infoHash");
                let title = s("title");
                let save_path = s("savePath");
                let (u, usr, pwd, pin, dl_dir, mirror, ck, cf, ua, cache_dir, pshome_ck, dlps_ck) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.settings.storm_torrent_url.clone(),
                        g.settings.storm_torrent_user.clone(),
                        storage::unprotect_secret(&g.settings.storm_torrent_pass),
                        storage::unprotect_secret(&g.settings.storm_torrent_pin),
                        g.settings.download_dir.clone(),
                        g.settings.rutracker_mirror.clone(),
                        storage::unprotect_secret(&g.settings.rutracker_cookie),
                        storage::unprotect_secret(&g.settings.rutracker_cf_clearance),
                        g.settings.rutracker_user_agent.clone(),
                        g.paths.icons_cache_dir.clone(),
                        storage::unprotect_secret(&g.settings.pshome_cookie),
                        storage::unprotect_secret(&g.settings.dlps_cookie),
                    )
                };
                let mut raw_bytes: Option<Vec<u8>> = None;
                let is_bencoded_torrent = |b: &[u8]| b.len() > 20 && b.starts_with(b"d") && b.windows(6).any(|w| w == b"4:info");
                if !topic_id.is_empty() || info_hash.len() == 40 {
                    let (rt_proxy, rt_doh) = {
                        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                        (g.settings.rutracker_proxy.clone(), g.settings.rutracker_use_doh)
                    };
                    raw_bytes = rutracker::fetch_torrent_bytes_fast(&topic_id, &info_hash, &mirror, &ck, &cf, &ua, &rt_proxy, rt_doh, &cache_dir).await;
                    if src.is_empty() && info_hash.len() == 40 {
                        src = rutracker::build_magnet_with_trackers(&info_hash, if title.is_empty() { "PS4 Game" } else { &title });
                    }
                } else if src.starts_with("http://") || src.starts_with("https://") {
                    if crate::web::is_ssrf_blocked_async(&src).await {
                        return Some(IpcResponse::err("Blocked private/loopback torrent URL"));
                    }
                    let site_ck = if crate::web::site_matches_host("pshome", &src) {
                        pshome_ck
                    } else if crate::web::site_matches_host("dlpsgame", &src) {
                        dlps_ck
                    } else {
                        String::new()
                    };
                    let mut hdrs: Vec<(&str, &str)> = Vec::new();
                    if !site_ck.trim().is_empty() { hdrs.push(("Cookie", &site_ck)); }
                    if crate::web::site_matches_host("pshome", &src) { hdrs.push(("Referer", "https://pshome.org/for-ps4/")); }
                    if let Ok((200, b)) = crate::services::cf_bypass::smart_fetch_bytes(&src, &hdrs, "", true, 10).await {
                        if is_bencoded_torrent(&b) {
                            raw_bytes = Some(b);
                        } else if b.starts_with(b"\x7FCNT") || b.starts_with(b"PK\x03\x04") || b.starts_with(b"Rar!") || b.starts_with(b"7z\xBC\xAF") {
                            return Some(IpcResponse::err("Portal returned an archive/PKG file instead of a .torrent - use Download button instead"));
                        }
                    }
                }
                let sp = if save_path.is_empty() { dl_dir } else { save_path };
                match torrent_engine::storm_torrent_add(&u, &usr, &pwd, &pin, &src, raw_bytes, &sp, "PS4", &["storm-ps4", "ps4", "ps4-pro"]).await {
                    Ok(()) => {
                        self.log("INFO", &format!("Added PS4 torrent to STORM TORRENT: {}", if title.is_empty() { &src } else { &title }));
                        IpcResponse::ok(json!({ "added": true }))
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }


            "storm_torrent_action" => {
                let action = s("action");
                let hashes: Vec<String> = payload.get("hashes").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                let delete_files = b("deleteFiles", false);
                let (u, usr, pwd, pin) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.settings.storm_torrent_url.clone(),
                        g.settings.storm_torrent_user.clone(),
                        storage::unprotect_secret(&g.settings.storm_torrent_pass),
                        storage::unprotect_secret(&g.settings.storm_torrent_pin),
                    )
                };
                // Enforce strict PS4 / PS4 Pro isolation on every hash before pausing/resuming/deleting
                let ps4_state = match torrent_engine::storm_torrent_state(&u, &usr, &pwd, &pin, true).await {
                    Ok(st) => st,
                    Err(e) => return Some(IpcResponse::err(format!("Cannot verify PS4 torrent isolation: {e}"))),
                };
                let allowed_hashes: std::collections::HashSet<String> = ps4_state
                    .torrents
                    .iter()
                    .filter(|t| t.is_ps4)
                    .map(|t| t.hash.to_ascii_lowercase())
                    .collect();
                let verified_hashes: Vec<String> = hashes
                    .into_iter()
                    .filter(|h| allowed_hashes.contains(&h.to_ascii_lowercase()))
                    .collect();
                if verified_hashes.is_empty() {
                    return Some(IpcResponse::err("Blocked action: only PS4 / PS4 Pro torrents can be controlled from STORM PS4 PKG SENDER"));
                }
                match torrent_engine::storm_torrent_action(&u, &usr, &pwd, &pin, &action, &verified_hashes, delete_files).await {
                    Ok(()) => IpcResponse::ok(json!({ "ok": true })),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "storm_torrent_import_pkg" => {
                let hash = s("hash");
                let name = s("name");
                let category = s("category");
                let tags: Vec<String> = payload.get("tags").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                let save_path = s("savePath");
                let content_path = s("contentPath");
                let delete_after = b("deleteAfter", false);
                let force = b("force", false);
                let (u, usr, pwd, pin, ex_dir, profile) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.settings.storm_torrent_url.clone(),
                        g.settings.storm_torrent_user.clone(),
                        storage::unprotect_secret(&g.settings.storm_torrent_pass),
                        storage::unprotect_secret(&g.settings.storm_torrent_pin),
                        PathBuf::from(&g.settings.extract_dir),
                        g.settings.extract_profile.clone(),
                    )
                };
                let detail_files = if !hash.is_empty() {
                    torrent_engine::storm_torrent_get_files(&u, &usr, &pwd, &pin, &hash).await.unwrap_or_default()
                } else {
                    Vec::new()
                };
                if !force && (!name.is_empty() || !category.is_empty() || !detail_files.is_empty())
                    && !torrent_engine::is_ps4_torrent(&name, &category, &tags, &detail_files)
                {
                    return Some(IpcResponse::err("Blocked non-PS4 torrent import (only PS4 / PS4 Pro PKG/archives are allowed)"));
                }
                let found = torrent_engine::storm_torrent_resolve_torrent_files(&save_path, &name, &content_path, &detail_files);
                if found.is_empty() {
                    return Some(IpcResponse::err("No PS4 PKG or archive files found in this torrent"));
                }
                let safe_hash: String = hash
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .take(8)
                    .collect();
                let job_ex = if !safe_hash.is_empty() {
                    ex_dir.join(format!("st_{safe_hash}"))
                } else {
                    ex_dir
                };
                let res = tokio::task::spawn_blocking(move || {
                    pipeline::process_downloaded_files(&found, &job_ex, &profile, true, delete_after, Arc::new(AtomicBool::new(false)))
                }).await;
                match res {
                    Ok(Ok(pkgs)) => {
                        if pkgs.is_empty() {
                            return Some(IpcResponse::err("No valid PS4 PKG (7F CNT) found after extraction"));
                        }
                        let strs: Vec<String> = pkgs.iter().map(|p| p.to_string_lossy().to_string()).collect();
                        let added = self.add_paths_to_queue(strs.clone());
                        IpcResponse::ok(json!({ "added": added, "files": strs }))
                    }
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "storm_torrent_open" => {
                match torrent_engine::storm_torrent_launch_or_focus() {
                    Ok(exe) => IpcResponse::ok(json!({ "launched": exe })),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "qbit_list" => {
                let (u, usr, pwd) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (g.settings.qbit_url.clone(), g.settings.qbit_username.clone(), storage::unprotect_secret(&g.settings.qbit_password))
                };
                match torrent_engine::qbit_list_torrents(&u, &usr, &pwd).await {
                    Ok(list) => IpcResponse::ok(json!(list)),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "torznab_search" => {
                let (u, key) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (g.settings.torznab_url.clone(), storage::unprotect_secret(&g.settings.torznab_api_key))
                };
                match torrent_engine::torznab_search(&u, &key, &s("query")).await {
                    Ok(hits) => IpcResponse::ok(json!(hits)),
                    Err(e) => IpcResponse::err(e),
                }
            }

            // ---------- Auto-Update ----------

            "fpkgi_load" => {
                let source = s("source");
                let force_refresh = b("forceRefresh", false);
                let cache_dir = self.inner.lock().unwrap_or_else(|e| e.into_inner()).paths.icons_cache_dir.clone();
                match ps4_tools::load_fpkgi_feed_cached(&source, &cache_dir, force_refresh).await {
                    Ok(items) => IpcResponse::ok(json!(items)),
                    Err(e) => IpcResponse::err(e),
                }
            }


            _ => return None,
        };
        Some(resp)
    }

    async fn run_pipeline_job(
        &self,
        job_id: String,
        source: String,
        batch_items: Vec<(String, String, String)>,
        delete_after: bool,
        auto_install: bool,
        cancel: Arc<AtomicBool>,
        pause: Arc<AtomicBool>,
    ) {
        let (dl_dir, ex_dir, conns, extract_profile, auto_extract, cookie, t_mode, st_url, st_usr, st_pwd, st_pin, qb_url, qb_usr, qb_pwd, mirror, rt_ck, rt_cf, rt_ua, cache_dir) = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let ck = match source.as_str() {
                "pshome" => storage::unprotect_secret(&g.settings.pshome_cookie),
                "rutracker" => {
                    let a = storage::unprotect_secret(&g.settings.rutracker_cookie);
                    let b = storage::unprotect_secret(&g.settings.rutracker_cf_clearance);
                    format!("{a}; {b}")
                }
                "dlpsgame" => storage::unprotect_secret(&g.settings.dlps_cookie),
                _ => String::new(),
            };
            (
                PathBuf::from(&g.settings.download_dir).join(&job_id),
                PathBuf::from(&g.settings.extract_dir).join(&job_id),
                g.settings.http_connections,
                g.settings.extract_profile.clone(),
                g.settings.auto_extract_archives,
                ck,
                g.settings.torrent_client_mode.clone(),
                g.settings.storm_torrent_url.clone(),
                g.settings.storm_torrent_user.clone(),
                storage::unprotect_secret(&g.settings.storm_torrent_pass),
                storage::unprotect_secret(&g.settings.storm_torrent_pin),
                g.settings.qbit_url.clone(),
                g.settings.qbit_username.clone(),
                storage::unprotect_secret(&g.settings.qbit_password),
                g.settings.rutracker_mirror.clone(),
                storage::unprotect_secret(&g.settings.rutracker_cookie),
                storage::unprotect_secret(&g.settings.rutracker_cf_clearance),
                g.settings.rutracker_user_agent.clone(),
                g.paths.icons_cache_dir.clone(),
            )
        };

        self.set_job_stage(&job_id, "downloading", 0.0, "");
        let is_bencoded = |b: &[u8]| b.len() > 20 && b.starts_with(b"d") && b.windows(6).any(|w| w == b"4:info");
        let sanitize_name = |raw: &str| -> String {
            let last = raw.rsplit(['/', '\\']).next().unwrap_or(raw).split(['?', '#']).next().unwrap_or(raw);
            let s: String = last
                .chars()
                .filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control())
                .collect();
            let t = s.trim().trim_matches('.').to_string();
            if t.is_empty() { "download.bin".into() } else { t }
        };

        let mut all_downloaded: Vec<PathBuf> = Vec::new();
        let mut sent_to_storm_torrent = 0usize;
        let mut sent_to_qbit = 0usize;
        let total_items = batch_items.len().max(1);
        // Strictly cookie-free SSRF-hardened client for third-party cloud resolvers (never leak portal cookies!)
        let cloud_client = match portals::portal_client("") {
            Ok(c) => c,
            Err(e) => {
                self.set_job_stage(&job_id, "error", 0.0, &format!("HTTP client error: {e}"));
                return;
            }
        };

        for (idx, (url, kind, label)) in batch_items.iter().enumerate() {
            while pause.load(Ordering::Relaxed) && !cancel.load(Ordering::Relaxed) {
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            }
            if cancel.load(Ordering::Relaxed) {
                self.set_job_stage(&job_id, "cancelled", 0.0, "");
                return;
            }
            let base_pct = (idx as f32 / total_items as f32) * 100.0;
            let span_pct = 100.0 / total_items as f32;

            // Magnet handling
            if kind == "magnet" || url.starts_with("magnet:") {
                if t_mode == "qbittorrent" {
                    match torrent_engine::qbit_add_torrent_with_bytes(&qb_url, &qb_usr, &qb_pwd, url, None, &dl_dir.to_string_lossy(), auto_install).await {
                        Ok(()) => { sent_to_qbit += 1; continue; }
                        Err(e) => {
                            self.set_job_stage(&job_id, "error", 0.0, &e.to_string());
                            return;
                        }
                    }
                }
                if t_mode == "storm_torrent" || t_mode == "auto" {
                    let probe = torrent_engine::storm_torrent_probe(&st_url, &st_usr, &st_pwd, &st_pin).await;
                    if probe.online || t_mode == "storm_torrent" {
                        match torrent_engine::storm_torrent_add(&st_url, &st_usr, &st_pwd, &st_pin, url, None, &dl_dir.to_string_lossy(), "PS4", &["storm-ps4", "ps4", "ps4-pro"]).await {
                            Ok(()) => { sent_to_storm_torrent += 1; continue; }
                            Err(e) if t_mode == "storm_torrent" => {
                                self.set_job_stage(&job_id, "error", 0.0, &e.to_string());
                                return;
                            }
                            Err(_) => {}
                        }
                    }
                }
                let ctrl = self.clone();
                let jid = job_id.clone();
                match torrent_engine::download_builtin_torrent(url, None, &dl_dir.join(format!("t_{idx:02}")), cancel.clone(), pause.clone(), move |d, t, sp, _| {
                    let local_p = if t > 0 { (d as f32 / t as f32) * span_pct } else { 0.0 };
                    ctrl.update_job_progress(&jid, d, t, sp, base_pct + local_p);
                }).await {
                    Ok(mut fs_out) => all_downloaded.append(&mut fs_out),
                    Err(_) if cancel.load(Ordering::Relaxed) => { self.set_job_stage(&job_id, "cancelled", 0.0, ""); return; }
                    Err(e) => { self.set_job_stage(&job_id, "error", 0.0, &e.to_string()); return; }
                }
                continue;
            }

            // Portal/RuTracker torrent URL: sniff bytes WITH cookies so pshome.org archives/PKGs work seamlessly!
            if kind == "torrent" {
                let mut fetched: Option<Vec<u8>> = None;
                if source == "rutracker" {
                    let re_tid = regex::Regex::new(r"[?&]t=(\d+)").ok();
                    if let Some(tid) = re_tid.and_then(|r| r.captures(url)).map(|c| c[1].to_string()) {
                        let (rt_proxy, rt_doh) = {
                            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                            (g.settings.rutracker_proxy.clone(), g.settings.rutracker_use_doh)
                        };
                        fetched = rutracker::fetch_torrent_bytes_fast(&tid, "", &mirror, &rt_ck, &rt_cf, &rt_ua, &rt_proxy, rt_doh, &cache_dir).await;
                    }
                }
                if fetched.is_none() && (url.starts_with("http://") || url.starts_with("https://")) {
                    if crate::web::is_ssrf_blocked_async(url).await {
                        self.set_job_stage(&job_id, "error", 0.0, "Blocked private/loopback download URL");
                        return;
                    }
                    let mut hdrs: Vec<(&str, &str)> = Vec::new();
                    if !cookie.trim().is_empty() && crate::web::site_matches_host(&source, url) {
                        hdrs.push(("Cookie", &cookie));
                    }
                    if crate::web::site_matches_host("pshome", url) { hdrs.push(("Referer", "https://pshome.org/for-ps4/")); }
                    else if crate::web::site_matches_host("catorrent", url) { hdrs.push(("Referer", "https://catorrent.net/")); }
                    else if crate::web::site_matches_host("ps4torrent", url) { hdrs.push(("Referer", "https://ps4torrent.net/")); }
                    else if crate::web::site_matches_host("torfiles", url) { hdrs.push(("Referer", "https://torfiles.ru/")); }
                    if let Ok((200, b)) = crate::services::cf_bypass::smart_fetch_bytes(url, &hdrs, "", true, 12).await {
                        if is_bencoded(&b) {
                            fetched = Some(b);
                        } else if b.starts_with(b"\x7FCNT") || b.starts_with(b"PK\x03\x04") || b.starts_with(b"Rar!") || b.starts_with(b"7z\xBC\xAF") {
                            // Portal disguised a direct archive/PKG behind do=download&id=...
                            let _ = fs::create_dir_all(&dl_dir);
                            let ext = if b.starts_with(b"\x7FCNT") { "pkg" } else if b.starts_with(b"PK\x03\x04") { "zip" } else if b.starts_with(b"Rar!") { "rar" } else { "7z" };
                            let fpath = dl_dir.join(format!("item_{idx:02}.{ext}"));
                            if fs::write(&fpath, &b).is_ok() {
                                all_downloaded.push(fpath);
                                continue;
                            }
                        }
                    }
                }
                if let Some(raw_t) = fetched {
                    if t_mode == "qbittorrent" {
                        match torrent_engine::qbit_add_torrent_with_bytes(&qb_url, &qb_usr, &qb_pwd, url, Some(&raw_t), &dl_dir.to_string_lossy(), auto_install).await {
                            Ok(()) => { sent_to_qbit += 1; continue; }
                            Err(e) => {
                                self.set_job_stage(&job_id, "error", 0.0, &e.to_string());
                                return;
                            }
                        }
                    }
                    if t_mode == "storm_torrent" || t_mode == "auto" {
                        let probe = torrent_engine::storm_torrent_probe(&st_url, &st_usr, &st_pwd, &st_pin).await;
                        if probe.online || t_mode == "storm_torrent" {
                            match torrent_engine::storm_torrent_add(&st_url, &st_usr, &st_pwd, &st_pin, url, Some(raw_t.clone()), &dl_dir.to_string_lossy(), "PS4", &["storm-ps4", "ps4", "ps4-pro"]).await {
                                Ok(()) => { sent_to_storm_torrent += 1; continue; }
                                Err(e) if t_mode == "storm_torrent" => {
                                    self.set_job_stage(&job_id, "error", 0.0, &e.to_string());
                                    return;
                                }
                                Err(_) => {}
                            }
                        }
                    }
                    let ctrl = self.clone();
                    let jid = job_id.clone();
                    match torrent_engine::download_builtin_torrent(url, Some(raw_t), &dl_dir.join(format!("t_{idx:02}")), cancel.clone(), pause.clone(), move |d, t, sp, _| {
                        let local_p = if t > 0 { (d as f32 / t as f32) * span_pct } else { 0.0 };
                        ctrl.update_job_progress(&jid, d, t, sp, base_pct + local_p);
                    }).await {
                        Ok(mut fs_out) => all_downloaded.append(&mut fs_out),
                        Err(_) if cancel.load(Ordering::Relaxed) => { self.set_job_stage(&job_id, "cancelled", 0.0, ""); return; }
                        Err(e) => { self.set_job_stage(&job_id, "error", 0.0, &e.to_string()); return; }
                    }
                    continue;
                }
                // Fallback: let segmented HTTP downloader stream it (handles huge DLE attachments > 16MB!)
            }

            // Expand cloud folders (GoFile, Yandex.Disk dir, PixelDrain list) into all contained files
            if crate::web::is_ssrf_blocked_async(url).await {
                self.set_job_stage(&job_id, "error", 0.0, "Blocked private/loopback download URL");
                return;
            }
            let is_known_hoster = ["1fichier.com", "mega.nz", "vikingfile.com", "buzzheavier.com", "filecrypt."]
                .iter()
                .any(|h| url.to_ascii_lowercase().contains(h));
            let resolved_list = match rutracker::resolve_cloud_direct_urls(&cloud_client, url).await {
                Ok(list) if !list.is_empty() => list,
                Ok(_) if is_known_hoster => {
                    self.set_job_stage(&job_id, "error", 0.0, &format!("No direct download links resolved for {label}"));
                    return;
                }
                Ok(_) => vec![(label.clone(), url.clone())],
                Err(e) if is_known_hoster => {
                    self.set_job_stage(&job_id, "error", 0.0, &format!("Cloud resolver failed for {label}: {e}"));
                    return;
                }
                Err(_) => vec![(label.clone(), url.clone())],
            };
            let sub_total = resolved_list.len().max(1);
            for (sidx, (sug_name, direct_url)) in resolved_list.into_iter().enumerate() {
                while pause.load(Ordering::Relaxed) && !cancel.load(Ordering::Relaxed) {
                    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                }
                if cancel.load(Ordering::Relaxed) {
                    self.set_job_stage(&job_id, "cancelled", 0.0, "");
                    return;
                }
                let raw_name = if !sug_name.trim().is_empty() && sug_name.contains('.') {
                    sug_name
                } else {
                    direct_url.rsplit('/').next().unwrap_or("download.bin").split(['?', '#']).next().unwrap_or("download.bin").to_string()
                };
                let fname = sanitize_name(&raw_name);
                let dest = if fname == "download.bin" || fname.ends_with(".php") {
                    dl_dir.clone()
                } else {
                    dl_dir.join(&fname)
                };
                let ctrl = self.clone();
                let jid = job_id.clone();
                let sub_base = base_pct + (sidx as f32 / sub_total as f32) * span_pct;
                let sub_span = span_pct / sub_total as f32;
                match portals::download_segmented_http(&direct_url, &dest, conns, &cookie, cancel.clone(), pause.clone(), move |d, t| {
                    let local_p = if t > 0 { (d as f32 / t as f32) * sub_span } else { 0.0 };
                    ctrl.update_job_progress(&jid, d, t, 0, sub_base + local_p);
                }).await {
                    Ok(saved) => all_downloaded.push(saved),
                    Err(_) if cancel.load(Ordering::Relaxed) => {
                        self.set_job_stage(&job_id, "cancelled", 0.0, "");
                        return;
                    }
                    Err(e) => {
                        self.set_job_stage(&job_id, "error", 0.0, &e.to_string());
                        return;
                    }
                }
            }
        }

        if all_downloaded.is_empty() && sent_to_storm_torrent > 0 {
            self.set_job_stage(&job_id, "storm_torrent", 0.0, "");
            self.toast("ok", &format!("Sent {sent_to_storm_torrent} PS4 torrent(s) to STORM TORRENT"));
            return;
        }
        if all_downloaded.is_empty() && sent_to_qbit > 0 {
            self.set_job_stage(&job_id, "done", 100.0, "qBittorrent");
            self.toast("ok", &format!("Sent {sent_to_qbit} PS4 torrent(s) to qBittorrent"));
            return;
        }
        if sent_to_storm_torrent > 0 {
            self.toast("ok", &format!("Sent {sent_to_storm_torrent} PS4 torrent(s) to STORM TORRENT"));
        }

        self.set_job_stage(&job_id, "extracting", 0.0, "");
        let cancel_ex = cancel.clone();
        let ex_res = tokio::task::spawn_blocking(move || {
            pipeline::process_downloaded_files(&all_downloaded, &ex_dir, &extract_profile, auto_extract, delete_after, cancel_ex)
        })
        .await;

        let pkgs = match ex_res {
            Ok(Ok(p)) => p,
            Ok(Err(e)) => { self.set_job_stage(&job_id, "error", 0.0, &e.to_string()); return; }
            Err(e) => { self.set_job_stage(&job_id, "error", 0.0, &e.to_string()); return; }
        };

        let pkg_strs: Vec<String> = pkgs.iter().map(|p| p.to_string_lossy().to_string()).collect();
        self.add_paths_to_queue(pkg_strs.clone());

        if auto_install && !pkg_strs.is_empty() {
            self.set_job_stage(&job_id, "installing", 50.0, "");
            let ids: Vec<String> = self.inner.lock().unwrap_or_else(|e| e.into_inner())
                .queue
                .iter()
                .filter(|x| pkg_strs.contains(&x.path))
                .map(|x| x.id.clone())
                .collect();
            self.process_send_batch(ids, "auto".into(), delete_after).await;
        }

        let mut was_cancelled = cancel.load(Ordering::Relaxed);
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.job_controls.remove(&job_id);
            if let Some(j) = g.pipeline_jobs.iter_mut().find(|x| x.id == job_id) {
                if j.stage == "cancelled" {
                    was_cancelled = true;
                } else if was_cancelled {
                    j.stage = "cancelled".into();
                    j.speed_bps = 0;
                } else {
                    j.stage = "done".into();
                    j.progress = 100.0;
                    j.speed_bps = 0;
                    j.output_files = pkg_strs;
                }
            }
        }
        if delete_after && !was_cancelled {
            let dl_dir_ref = dl_dir.clone();
            let still_referenced = {
                let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.queue.iter().any(|x| {
                    !matches!(x.status.as_str(), "INSTALLED" | "SKIPPED") && Path::new(&x.path).starts_with(&dl_dir_ref)
                })
            };
            if !still_referenced {
                let _ = fs::remove_dir_all(&dl_dir);
            }
        }
        self.push_state();
    }

    fn set_job_stage(&self, id: &str, stage: &str, progress: f32, err: &str) {
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if matches!(stage, "done" | "error" | "cancelled" | "storm_torrent") {
                g.job_controls.remove(id);
            }
            if let Some(j) = g.pipeline_jobs.iter_mut().find(|x| x.id == id) {
                if j.stage == "cancelled" && stage != "cancelled" {
                    return;
                }
                j.stage = stage.into();
                j.progress = progress;
                if matches!(stage, "done" | "error" | "cancelled" | "paused" | "storm_torrent") {
                    j.speed_bps = 0;
                }
                if !err.is_empty() { j.error = err.into(); }
            }
        }
        self.push_state();
    }

    fn update_job_progress(&self, id: &str, done: u64, total: u64, speed_bps: u64, pct: f32) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(j) = g.pipeline_jobs.iter_mut().find(|x| x.id == id) {
            j.downloaded_bytes = done;
            j.total_bytes = total;
            j.speed_bps = speed_bps;
            j.progress = pct;
        }
    }
}
