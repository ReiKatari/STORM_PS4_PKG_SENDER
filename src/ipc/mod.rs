//! Unified IPC controller shared identically by Windows WebView2 and Android JNI shells.
mod ftp_saves;
mod goldhen_tools;
mod portals;
mod queue;
mod remote_play;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::models::{
    ALL_PS4_FIRMWARES, APP_NAME, APP_VERSION, AppSettings, ConsoleProfile, InstalledAppInfo,
    PipelineJob, PkgItem, UpdateInfo, UserEvent,
};
use crate::services::http_pkg_server::HttpPkgServer;
use crate::services::{patches, portals as portals_svc, rutracker, saves, updater};
use crate::storage::{self, StoragePaths};

pub(super) fn str_arg(payload: &Value, k: &str) -> String {
    payload.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

pub(super) fn bool_arg(payload: &Value, k: &str, def: bool) -> bool {
    payload.get(k).and_then(|v| v.as_bool()).unwrap_or(def)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl IpcResponse {
    pub fn ok(data: Value) -> Self { Self { ok: true, data: Some(data), error: None } }
    pub fn err(msg: impl ToString) -> Self { Self { ok: false, data: None, error: Some(msg.to_string()) } }
}

pub trait HostBridge: Send + Sync {
    fn platform(&self) -> &'static str;
    fn emit_event(&self, event: UserEvent);
    fn pick_files(&self, ctrl: AppController, mode: String);
    fn pick_folder(&self, ctrl: AppController, target: String);
    fn open_external(&self, url: String);
    fn open_auth_browser(&self, site: String, url: String);
    fn open_kofi_goldhen(&self, _tag: String, url: String) {
        self.open_external(url);
    }
    fn window_cmd(&self, cmd: String);
    fn install_update_file(&self, path: String);
    fn set_clipboard(&self, text: String);
    fn show_in_folder(&self, path: String);
    fn open_path(&self, path: String) {
        self.show_in_folder(path);
    }
}

pub struct PipelineJobControl {
    pub cancel: Arc<AtomicBool>,
    pub pause: Arc<AtomicBool>,
    pub abort: tokio::task::AbortHandle,
}

pub struct AppInner {
    pub paths: StoragePaths,
    pub settings: AppSettings,
    pub queue: Vec<PkgItem>,
    pub pkg_icons: HashMap<String, Vec<u8>>,
    pub installed_apps: HashMap<String, InstalledAppInfo>,
    pub patches_cache: HashMap<String, patches::OfficialPatchInfo>,
    pub pipeline_jobs: Vec<PipelineJob>,
    pub job_controls: HashMap<String, PipelineJobControl>,
    pub queue_paused: Arc<AtomicBool>,
    pub queue_cancelled: Arc<AtomicBool>,
    pub item_controls: HashMap<String, (Arc<AtomicBool>, Arc<AtomicBool>)>,
    pub in_flight_send_ids: HashSet<String>,
    pub last_send_trigger: HashMap<String, std::time::Instant>,
    pub klog_stop: Option<Arc<AtomicBool>>,
    pub imported_torrent_hashes: HashSet<String>,
    pub first_catalog_loaded: Arc<AtomicBool>,
    pub sync_in_progress: Arc<AtomicBool>,
    pub logs: Vec<String>,
    pub http_server: Option<Arc<HttpPkgServer>>,
    pub remote_play: Arc<crate::services::remote_play::RemotePlayManager>,
    pub pending_external_args: Vec<String>,
    pub pending_update_info: Option<UpdateInfo>,
    pub log_io_mutex: Arc<Mutex<()>>,
}

#[derive(Clone)]
pub struct AppController {
    pub inner: Arc<Mutex<AppInner>>,
    pub host: Arc<dyn HostBridge>,
    pub rt: Arc<tokio::runtime::Runtime>,
}

impl AppController {
    pub fn new(paths: StoragePaths, os_lang: Option<&str>, host: Arc<dyn HostBridge>, rt: Arc<tokio::runtime::Runtime>) -> Self {
        portals_svc::load_portal_disk_cache(&paths.icons_cache_dir);
        rutracker::load_delta_cache(&paths.icons_cache_dir);
        let settings = storage::load_settings(&paths, os_lang);
        let patches_cache = patches::load_patches_cache(&paths.root_dir.join("patches_cache.json"));
        let preferred_port = if settings.local_http_port == 0 { 8899 } else { settings.local_http_port };
        let http_server = rt.block_on(async move {
            HttpPkgServer::start(preferred_port).await.ok().map(Arc::new)
        });
        let ctrl = Self {
            inner: Arc::new(Mutex::new(AppInner {
                paths,
                settings,
                queue: Vec::new(),
                pkg_icons: HashMap::new(),
                installed_apps: HashMap::new(),
                patches_cache,
                pipeline_jobs: Vec::new(),
                job_controls: HashMap::new(),
                queue_paused: Arc::new(AtomicBool::new(false)),
                queue_cancelled: Arc::new(AtomicBool::new(false)),
                item_controls: HashMap::new(),
                in_flight_send_ids: HashSet::new(),
                last_send_trigger: HashMap::new(),
                klog_stop: None,
                imported_torrent_hashes: HashSet::new(),
                first_catalog_loaded: Arc::new(AtomicBool::new(false)),
                sync_in_progress: Arc::new(AtomicBool::new(false)),
                logs: Vec::new(),
                http_server,
                remote_play: Arc::new(crate::services::remote_play::RemotePlayManager::new()),
                pending_external_args: Vec::new(),
                pending_update_info: None,
                log_io_mutex: Arc::new(Mutex::new(())),
            })),
            host,
            rt,
        };
        ctrl.log("INFO", &format!("{APP_NAME} {APP_VERSION} started ({})", ctrl.host.platform()));
        // DEF-013: live watcher for explicit user appearance updates in sibling STORM apps
        {
            let eco_bg = ctrl.clone();
            ctrl.rt.spawn(async move {
                let eco_path = {
                    let g = eco_bg.inner.lock().unwrap_or_else(|e| e.into_inner());
                    storage::ecosystem_profile_path(&g.paths)
                };
                let watcher = Arc::new(Mutex::new({
                    let mut w = storage::ProfileWatcherState::default();
                    w.seed(&eco_path);
                    w
                }));
                loop {
                    tokio::time::sleep(std::time::Duration::from_millis(2500)).await;
                    let sync_on = eco_bg.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.ecosystem_sync;
                    if !sync_on {
                        continue;
                    }
                    let eco_p_read = eco_path.clone();
                    let w_ref = Arc::clone(&watcher);
                    let changed_obj = tokio::task::spawn_blocking(move || {
                        w_ref.lock().unwrap_or_else(|e| e.into_inner()).check_external_change(&eco_p_read)
                    })
                    .await
                    .ok()
                    .flatten();
                    if let Some(obj) = changed_obj {
                        let changed = {
                            let mut g = eco_bg.inner.lock().unwrap_or_else(|e| e.into_inner());
                            let c = storage::apply_ecosystem_value(&obj, &mut g.settings);
                            if c {
                                let _ = storage::save_settings(&g.paths, &g.settings);
                            }
                            c
                        };
                        if changed {
                            eco_bg.push_state();
                        }
                    }
                }
            });
        }
        // Spawn background scheduled auto-backup loop (restoring 1.4.0 BackupThread)
        let bg = ctrl.clone();
        ctrl.rt.spawn(async move {
            let mut last_run = std::time::Instant::now();
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                let (enabled, interval_min, ip, ftp_port, dest, cache_dir) = {
                    let g = bg.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let c = g.settings.active_console();
                    (
                        g.settings.auto_backup_enabled,
                        g.settings.auto_backup_interval_min.max(5),
                        c.map(|x| x.ip.clone()).unwrap_or_default(),
                        c.map(|x| x.ftp_port).unwrap_or(2121),
                        PathBuf::from(&g.settings.save_backup_dir),
                        g.paths.icons_cache_dir.clone(),
                    )
                };
                if !enabled || ip.is_empty() { continue; }
                if last_run.elapsed().as_secs() < (interval_min as u64) * 60 { continue; }
                last_run = std::time::Instant::now();
                if let Ok(list) = saves::list_console_saves(&ip, ftp_port, &cache_dir).await {
                    if !list.is_empty() {
                        if let Ok(out) = saves::backup_saves(&ip, ftp_port, list, &dest, true, false).await {
                            bg.log("INFO", &format!("Auto-backup saves completed: {}", out.display()));
                        }
                    }
                }
            }
        });
        // Spawn background STORM TORRENT PS4 / PS4 Pro auto-import poller
        let st_bg = ctrl.clone();
        ctrl.rt.spawn(async move {
            let mut seeded = false;
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(10)).await;
                let (enabled, st_url, st_usr, st_pwd, st_pin, ex_dir, profile) = {
                    let g = st_bg.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.settings.storm_torrent_auto_import,
                        g.settings.storm_torrent_url.clone(),
                        g.settings.storm_torrent_user.clone(),
                        storage::unprotect_secret(&g.settings.storm_torrent_pass),
                        storage::unprotect_secret(&g.settings.storm_torrent_pin),
                        PathBuf::from(&g.settings.extract_dir),
                        g.settings.extract_profile.clone(),
                    )
                };
                if !enabled {
                    continue;
                }
                let Ok(summary) = crate::services::torrent_engine::storm_torrent_state(&st_url, &st_usr, &st_pwd, &st_pin, true).await else {
                    continue;
                };
                let is_done = |t: &crate::services::torrent_engine::StormTorrentItem| {
                    let st = t.state.to_ascii_lowercase();
                    t.progress >= 99.9 || matches!(st.as_str(), "seeding" | "pausedup" | "completed" | "finished" | "uploading" | "stalledup")
                };
                if !seeded {
                    let mut g = st_bg.inner.lock().unwrap_or_else(|e| e.into_inner());
                    for t in &summary.torrents {
                        if t.is_ps4 && is_done(t) && !t.hash.is_empty() {
                            g.imported_torrent_hashes.insert(t.hash.clone());
                        }
                    }
                    seeded = true;
                    continue;
                }
                for t in summary.torrents {
                    if !t.is_ps4 || !is_done(&t) || t.hash.is_empty() {
                        continue;
                    }
                    let already = st_bg
                        .inner
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .imported_torrent_hashes
                        .contains(&t.hash);
                    if already {
                        continue;
                    }
                    let detail_files = crate::services::torrent_engine::storm_torrent_get_files(&st_url, &st_usr, &st_pwd, &st_pin, &t.hash)
                        .await
                        .unwrap_or_default();
                    let found = crate::services::torrent_engine::storm_torrent_resolve_torrent_files(
                        &t.save_path,
                        &t.name,
                        &t.content_path,
                        &detail_files,
                    );
                    if found.is_empty() {
                        continue;
                    }
                    let job_ex = ex_dir.join(format!("st_{}", t.hash.chars().take(8).collect::<String>()));
                    let prof = profile.clone();
                    // Never delete source torrent archives during auto-import (preserves seeding files)
                    if let Ok(Ok(pkgs)) = tokio::task::spawn_blocking(move || {
                        crate::services::pipeline::process_downloaded_files(
                            &found,
                            &job_ex,
                            &prof,
                            true,
                            false,
                            Arc::new(AtomicBool::new(false)),
                        )
                    })
                    .await
                    {
                        if !pkgs.is_empty() {
                            let strs: Vec<String> = pkgs.iter().map(|p| p.to_string_lossy().to_string()).collect();
                            let added = st_bg.add_paths_to_queue(strs);
                            st_bg
                                .inner
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .imported_torrent_hashes
                                .insert(t.hash.clone());
                            if added > 0 {
                                st_bg.log("INFO", &format!("STORM TORRENT auto-imported {added} PS4 PKG(s) from {}", t.name));
                                st_bg.toast("ok", &format!("STORM TORRENT -> +{added} PS4 PKG: {}", t.name));
                            }
                        } else {
                            st_bg
                                .inner
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .imported_torrent_hashes
                                .insert(t.hash.clone());
                            st_bg.log("INFO", &format!("STORM TORRENT skipped non-PKG archive: {}", t.name));
                        }
                    }
                }
            }
        });
        // Spawn 5-minute silent background incremental sync for all PS4 portals + RuTracker
        let sync_bg = ctrl.clone();
        ctrl.rt.spawn(async move {
            let first_flag = sync_bg.inner.lock().unwrap_or_else(|e| e.into_inner()).first_catalog_loaded.clone();
            let in_prog = sync_bg.inner.lock().unwrap_or_else(|e| e.into_inner()).sync_in_progress.clone();
            // Fast startup warm-up for default portal so opening Portals PS4 is instant
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            if portals_svc::get_cached_portal_catalog("dlpsgame", "").0.is_empty() {
                let cache_dir = sync_bg.inner.lock().unwrap_or_else(|e| e.into_inner()).paths.icons_cache_dir.clone();
                if let Ok((added, total)) = portals_svc::sync_portal_incremental("dlpsgame", "", "", &cache_dir).await {
                    if added > 0 {
                        let updated_at = portals_svc::get_cached_portal_catalog("dlpsgame", "").1;
                        sync_bg.host.emit_event(UserEvent::CatalogSynced {
                            site: "dlpsgame".to_string(),
                            added,
                            total,
                            updated_at,
                        });
                    }
                }
            }
            // Wait until first catalog load or 20s startup warm-up
            for _ in 0..20 {
                if first_flag.load(Ordering::Relaxed) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
            struct AtomicFlagGuard(Arc<AtomicBool>);
            impl Drop for AtomicFlagGuard {
                fn drop(&mut self) {
                    self.0.store(false, Ordering::SeqCst);
                }
            }
            let mut cycle: u64 = 0;
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(300)).await;
                if in_prog.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
                    continue;
                }
                let _sync_guard = AtomicFlagGuard(Arc::clone(&in_prog));
                let (cache_dir, pshome_ck) = {
                    let g = sync_bg.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (g.paths.icons_cache_dir.clone(), storage::unprotect_secret(&g.settings.pshome_cookie))
                };
                for site in ["dlpsgame", "catorrent", "ps4torrent", "torfiles", "pshome"] {
                    if site == "pshome" && pshome_ck.trim().is_empty() {
                        continue;
                    }
                    if let Ok((added, total)) = portals_svc::sync_portal_incremental(site, "", &pshome_ck, &cache_dir).await {
                        if added > 0 {
                            let updated_at = portals_svc::get_cached_portal_catalog(site, "").1;
                            sync_bg.log("INFO", &format!("Background sync [{site}]: +{added} (total {total})"));
                            sync_bg.host.emit_event(UserEvent::CatalogSynced {
                                site: site.to_string(),
                                added,
                                total,
                                updated_at,
                            });
                        }
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                }
                let full_pvc = cycle % 6 == 0;
                if let Ok((changed, total)) = rutracker::refresh_ps4_index_incremental(&cache_dir, full_pvc).await {
                    if changed > 0 {
                        let updated_at = chrono::Utc::now().timestamp();
                        sync_bg.log("INFO", &format!("Background sync [rutracker]: +{changed} (total {total})"));
                        sync_bg.host.emit_event(UserEvent::CatalogSynced {
                            site: "rutracker".to_string(),
                            added: changed,
                            total,
                            updated_at,
                        });
                    }
                }
                cycle = cycle.wrapping_add(1);
            }
        });
        ctrl
    }

    pub fn log(&self, level: &str, msg: &str) {
        let ts = chrono::Local::now().format("%H:%M:%S");
        let line = format!("[{ts}] [{level}] {msg}");
        let (paths, log_mu) = {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.logs.push(line);
            if g.logs.len() > 500 {
                let drain = g.logs.len() - 500;
                g.logs.drain(0..drain);
            }
            (g.paths.clone(), g.log_io_mutex.clone())
        };
        let _io = log_mu.lock().unwrap_or_else(|e| e.into_inner());
        storage::append_log(&paths, level, msg);
    }

    pub fn queue_external_arg(&self, arg: String) {
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if !g.pending_external_args.contains(&arg) {
                g.pending_external_args.push(arg.clone());
            }
        }
        self.host.emit_event(UserEvent::ExternalArg(arg));
    }

    pub fn take_pending_external_args(&self) -> Vec<String> {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut g.pending_external_args)
    }

    fn read_telemetry_json(&self) -> Value {
        let mut sys = sysinfo::System::new();
        let ram_mb = if let Ok(pid) = sysinfo::get_current_pid() {
            sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
            sys.process(pid).map(|p| p.memory() / (1024 * 1024)).unwrap_or(0)
        } else { 0 };
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        json!({
            "ramMb": ram_mb,
            "cpuThreads": threads,
            "isPortable": g.paths.is_portable,
            "httpServerPort": g.http_server.as_ref().map(|s| s.port).unwrap_or(0),
            "installedCount": g.installed_apps.len(),
        })
    }


    pub fn snapshot(&self) -> Value {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let http_port = g.http_server.as_ref().map(|s| s.port).unwrap_or(0);
        let mut safe_settings = g.settings.clone();
        let resolved_lang = storage::resolve_effective_lang(&safe_settings.language);
        let pshome_logged_in = !safe_settings.pshome_cookie.trim().is_empty();
        let rutracker_has_auth = !safe_settings.rutracker_cookie.trim().is_empty() || !safe_settings.rutracker_cf_clearance.trim().is_empty();
        safe_settings.qbit_password = if safe_settings.qbit_password.is_empty() { String::new() } else { "********".into() };
        safe_settings.storm_torrent_pass = if safe_settings.storm_torrent_pass.is_empty() { String::new() } else { "********".into() };
        safe_settings.storm_torrent_pin = if safe_settings.storm_torrent_pin.is_empty() { String::new() } else { "********".into() };
        safe_settings.torznab_api_key = if safe_settings.torznab_api_key.is_empty() { String::new() } else { "********".into() };
        safe_settings.pshome_cookie = String::new();
        safe_settings.rutracker_cookie = String::new();
        safe_settings.rutracker_cf_clearance = String::new();
        safe_settings.dlps_cookie = String::new();
        for rp in &mut safe_settings.remote_play_profiles {
            rp.paired = !rp.regist_key.trim().is_empty() && !rp.morning_b64.trim().is_empty();
            rp.regist_key = if rp.regist_key.is_empty() { String::new() } else { "********".into() };
            rp.morning_b64 = if rp.morning_b64.is_empty() { String::new() } else { "********".into() };
        }
        let installed_list: Vec<InstalledAppInfo> = g.installed_apps.values().cloned().collect();
        let is_portable = g.paths.is_portable;
        let data_dir = g.paths.root_dir.to_string_lossy().to_string();
        let os_lang = storage::detect_os_language();
        let queue_c = g.queue.clone();
        let pipe_c = g.pipeline_jobs.clone();
        let logs_c: Vec<String> = g.logs.iter().rev().take(120).cloned().collect();
        let patches_c = g.patches_cache.clone();
        let pending_args = g.pending_external_args.clone();
        let pending_upd = g.pending_update_info.clone();
        let rt_idx_count = rutracker::cached_offline_index_len();
        drop(g);

        json!({
            "appName": APP_NAME,
            "version": APP_VERSION,
            "platform": self.host.platform(),
            "httpServerPort": http_port,
            "isPortable": is_portable,
            "dataDir": data_dir,
            "osLanguage": os_lang,
            "resolvedLanguage": resolved_lang,
            "firmwares": ALL_PS4_FIRMWARES,
            "rutrackerIndexCount": rt_idx_count,
            "settings": safe_settings,
            "pshomeLoggedIn": pshome_logged_in,
            "rutrackerHasAuth": rutracker_has_auth,
            "installedApps": installed_list,
            "patchesCache": patches_c,
            "queue": queue_c,
            "pipelineJobs": pipe_c,
            "logs": logs_c,
            "pendingExternalArgs": pending_args,
            "pendingUpdateInfo": pending_upd,
        })
    }

    pub fn push_state(&self) {
        let snap = self.snapshot();
        self.host.emit_event(UserEvent::PushState(Box::new(snap)));
    }

    pub fn toast(&self, kind: &str, text: &str) {
        self.host.emit_event(UserEvent::Toast { kind: kind.into(), text: text.into() });
    }

    pub fn active_summary(&self) -> (usize, String) {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let q = g.queue.iter().filter(|i| i.status == "INSTALLING" || i.status == "QUEUED").count();
        let p = g.pipeline_jobs.iter().filter(|j| matches!(j.stage.as_str(), "downloading" | "extracting" | "installing")).count();
        let total = q + p;
        let label = if total > 0 {
            format!("{APP_NAME} ({total})")
        } else {
            APP_NAME.to_string()
        };
        (total, label)
    }


    pub fn get_pkg_icon_or_cached(&self, id: &str) -> Option<Vec<u8>> {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(b) = g.pkg_icons.get(id) {
            return Some(b.clone());
        }
        if let Some(tid) = g.queue.iter().find(|x| x.id == id).map(|x| x.title_id.clone()) {
            if !tid.is_empty() && tid != "Unknown" {
                if let Some(sib_id) = g.queue.iter().find(|x| x.title_id == tid && g.pkg_icons.contains_key(&x.id)).map(|x| x.id.clone()) {
                    if let Some(b) = g.pkg_icons.get(&sib_id) {
                        return Some(b.clone());
                    }
                }
                let safe_tid: String = tid.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
                if !safe_tid.is_empty() {
                    if let Ok(b) = fs::read(g.paths.icons_cache_dir.join(format!("{safe_tid}.png"))) {
                        return Some(b);
                    }
                }
            }
        }
        None
    }

    pub fn icons_cache_dir(&self) -> PathBuf {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).paths.icons_cache_dir.clone()
    }

    pub fn remote_play(&self) -> Arc<crate::services::remote_play::RemotePlayManager> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).remote_play.clone()
    }

    pub fn get_site_cookie(&self, site: &str) -> String {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match site {
            "pshome" => storage::unprotect_secret(&g.settings.pshome_cookie),
            "rutracker" => {
                let a = storage::unprotect_secret(&g.settings.rutracker_cookie);
                let b = storage::unprotect_secret(&g.settings.rutracker_cf_clearance);
                format!("{a}; {b}")
            }
            "dlpsgame" => storage::unprotect_secret(&g.settings.dlps_cookie),
            _ => String::new(),
        }
    }

    pub fn get_save_icon(&self, title_id: &str) -> Option<Vec<u8>> {
        let dir = self.inner.lock().unwrap_or_else(|e| e.into_inner()).paths.icons_cache_dir.clone();
        let safe: String = title_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
        fs::read(dir.join(format!("{safe}.png"))).ok()
    }

    pub fn apply_auth_cookies(&self, site: &str, cookie: &str, user_agent: &str) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match site {
            "pshome" => {
                g.settings.pshome_cookie = storage::protect_secret(cookie);
                if g.settings.pshome_username.is_empty() {
                    g.settings.pshome_username = "Authorized".into();
                }
            }
            "rutracker" => {
                let mut cf_parts = Vec::new();
                let mut sess_parts = Vec::new();
                for part in cookie.split(';') {
                    let t = part.trim();
                    if t.is_empty() { continue; }
                    if t.to_ascii_lowercase().starts_with("cf_clearance=") {
                        cf_parts.push(t);
                    } else {
                        sess_parts.push(t);
                    }
                }
                if !cf_parts.is_empty() {
                    g.settings.rutracker_cf_clearance = storage::protect_secret(&cf_parts.join("; "));
                }
                if !sess_parts.is_empty() {
                    g.settings.rutracker_cookie = storage::protect_secret(&sess_parts.join("; "));
                }
                if !user_agent.is_empty() {
                    g.settings.rutracker_user_agent = user_agent.to_string();
                }
            }
            "dlpsgame" => {
                g.settings.dlps_cookie = storage::protect_secret(cookie);
            }
            _ => {}
        }
        let _ = storage::save_settings(&g.paths, &g.settings);
        drop(g);
        self.toast("ok", &format!("Сессия {site} сохранена"));
        self.push_state();
        if site == "rutracker" {
            static RT_CRAWL_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if RT_CRAWL_RUNNING.swap(true, std::sync::atomic::Ordering::AcqRel) {
                return;
            }
            let ctrl_bg = self.clone();
            self.rt.spawn(async move {
                struct CrawlReset;
                impl Drop for CrawlReset {
                    fn drop(&mut self) {
                        RT_CRAWL_RUNNING.store(false, std::sync::atomic::Ordering::Release);
                    }
                }
                let _guard = CrawlReset;
                let (cache_dir, mirror, ck, cf, ua, proxy, use_doh) = {
                    let g = ctrl_bg.inner.lock().unwrap_or_else(|e| e.into_inner());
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
                if !ck.is_empty() || !cf.is_empty() {
                    if let Ok((added, total)) = rutracker::crawl_forum_f973_all_pages(&mirror, &ck, &cf, &ua, &proxy, use_doh, &cache_dir).await {
                        if added > 0 {
                            ctrl_bg.host.emit_event(UserEvent::CatalogSynced {
                                site: "rutracker".into(),
                                added,
                                total,
                                updated_at: chrono::Utc::now().timestamp(),
                            });
                            ctrl_bg.toast("ok", &format!("RuTracker PS4: +{added} тем (всего {total})"));
                        }
                    }
                }
            });
        }
    }


    pub async fn handle_cmd(&self, cmd: &str, payload: Value) -> IpcResponse {
        let s = |k: &str| str_arg(&payload, k);
        let b = |k: &str, def: bool| bool_arg(&payload, k, def);

        match cmd {
            "get_state" => IpcResponse::ok(self.snapshot()),


            "save_settings" => {
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                let prev_app = (
                    (
                        g.settings.language.clone(),
                        g.settings.theme.clone(),
                        g.settings.accent.clone(),
                        g.settings.font.clone(),
                        g.settings.ui_scale,
                        g.settings.ui_scale_mode.clone(),
                        g.settings.nav_structure.clone(),
                        g.settings.icon_pack.clone(),
                        g.settings.layout_view.clone(),
                        g.settings.icon_only_nav,
                        g.settings.reduced_motion,
                    ),
                    (
                        g.settings.glass_blur,
                        g.settings.glass_enabled,
                        g.settings.dot_grid_enabled,
                    ),
                );
                if let Some(v) = payload.get("language").and_then(|x| x.as_str()) { g.settings.language = storage::normalize_setting_lang(v); }
                if let Some(v) = payload.get("theme").and_then(|x| x.as_str()) { g.settings.theme = storage::normalize_theme_id(v); }
                if let Some(v) = payload.get("accent").and_then(|x| x.as_str()) { g.settings.accent = storage::normalize_accent_hex(v); }
                if let Some(v) = payload.get("font").and_then(|x| x.as_str()) { g.settings.font = v.to_string(); }
                if let Some(v) = payload.get("uiScale").and_then(|x| x.as_u64()) { g.settings.ui_scale = (v as u32).clamp(75, 200); }
                if let Some(v) = payload.get("uiScaleMode").and_then(|x| x.as_str()) { g.settings.ui_scale_mode = if v == "manual" { "manual".into() } else { "auto".into() }; }
                if let Some(v) = payload.get("navStructure").and_then(|x| x.as_str()) { g.settings.nav_structure = storage::normalize_nav_structure(v); }
                if let Some(v) = payload.get("iconPack").and_then(|x| x.as_str()) { g.settings.icon_pack = storage::normalize_icon_pack(v); }
                if let Some(v) = payload.get("layoutView").and_then(|x| x.as_str()) { g.settings.layout_view = storage::normalize_layout_view(v); }
                if let Some(v) = payload.get("iconOnlyNav").and_then(|x| x.as_bool()) { g.settings.icon_only_nav = v; }
                if let Some(v) = payload.get("reducedMotion").and_then(|x| x.as_bool()) { g.settings.reduced_motion = v; }
                if let Some(v) = payload.get("glassBlur").and_then(|x| {
                    x.as_u64()
                        .or_else(|| x.as_i64().map(|n| n.max(0) as u64))
                        .or_else(|| x.as_f64().map(|f| f.round().max(0.0) as u64))
                }) {
                    g.settings.glass_blur = v.min(28) as u8;
                }
                if let Some(v) = payload.get("glassEnabled").and_then(|x| x.as_bool()) { g.settings.glass_enabled = v; }
                if let Some(v) = payload.get("dotGridEnabled").and_then(|x| x.as_bool()) { g.settings.dot_grid_enabled = v; }
                if let Some(v) = payload.get("ecosystemSync").and_then(|x| x.as_bool()) { g.settings.ecosystem_sync = v; }
                if let Some(v) = payload.get("postQueueAction").and_then(|x| x.as_str()) { g.settings.post_queue_action = v.to_string(); }
                if let Some(v) = payload.get("fanThresholdC").and_then(|x| x.as_u64()) { g.settings.fan_threshold_c = (v as u8).clamp(60, 79); }
                if let Some(arr) = payload.get("fpkgiFeedUrls").and_then(|x| x.as_array()) {
                    g.settings.fpkgi_feed_urls = arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect();
                }
                if let Some(v) = payload.get("closeToTray").and_then(|x| x.as_bool()) { g.settings.close_to_tray = v; }
                if let Some(v) = payload.get("autoCheckUpdates").and_then(|x| x.as_bool()) { g.settings.auto_check_updates = v; }
                if let Some(v) = payload.get("myFirmware").and_then(|x| x.as_str()) { g.settings.my_firmware = v.to_string(); }
                if let Some(v) = payload.get("transportMode").and_then(|x| x.as_str()) { g.settings.transport_mode = v.to_string(); }
                if let Some(v) = payload.get("manualPort").and_then(|x| x.as_u64()) { g.settings.manual_port = (v as u16).min(65535); }
                if let Some(v) = payload.get("manualFtpPort").and_then(|x| x.as_u64()) { g.settings.manual_ftp_port = (v as u16).clamp(1, 65535); }
                if let Some(v) = payload.get("manualPayloadPort").and_then(|x| x.as_u64()) { g.settings.manual_payload_port = (v as u16).clamp(1, 65535); }
                if let Some(v) = payload.get("overwriteInstalled").and_then(|x| x.as_bool()) { g.settings.overwrite_installed = v; }
                if let Some(v) = payload.get("hidePinned").and_then(|x| x.as_bool()) { g.settings.hide_pinned = v; }
                if let Some(v) = payload.get("concurrentInstalls").and_then(|x| x.as_u64()) { g.settings.concurrent_installs = (v as u8).clamp(1, 4); }
                if let Some(v) = payload.get("sidebarCollapsed").and_then(|x| x.as_bool()) { g.settings.sidebar_collapsed = v; }
                if let Some(v) = payload.get("settingsModalW").and_then(|x| x.as_u64()) { g.settings.settings_modal_w = v as u32; }
                if let Some(v) = payload.get("settingsModalH").and_then(|x| x.as_u64()) { g.settings.settings_modal_h = v as u32; }
                if let Some(v) = payload.get("skippedVersion").and_then(|x| x.as_str()) { g.settings.skipped_version = v.to_string(); }
                if let Some(v) = payload.get("updateMirror").and_then(|x| x.as_str()) { g.settings.update_mirror = if v == "sgw" { "sgw".into() } else { "github".into() }; }
                if let Some(v) = payload.get("autoBackupEnabled").and_then(|x| x.as_bool()) { g.settings.auto_backup_enabled = v; }
                if let Some(v) = payload.get("autoBackupIntervalMin").and_then(|x| x.as_u64()) { g.settings.auto_backup_interval_min = (v as u32).clamp(5, 1440); }
                if let Some(arr) = payload.get("myBackportFirmwares").and_then(|x| x.as_array()) {
                    g.settings.my_backport_firmwares = arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect();
                }
                if let Some(arr) = payload.get("hiddenColumns").and_then(|x| x.as_array()) {
                    g.settings.hidden_columns = arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect();
                }
                if let Some(v) = payload.get("autoDeleteAfterInstall").and_then(|x| x.as_bool()) { g.settings.auto_delete_after_install = v; }
                if let Some(v) = payload.get("autoExtractArchives").and_then(|x| x.as_bool()) { g.settings.auto_extract_archives = v; }
                if let Some(v) = payload.get("autoInstallAfterDownload").and_then(|x| x.as_bool()) { g.settings.auto_install_after_download = v; }
                if let Some(v) = payload.get("cleanupBackportTemp").and_then(|x| x.as_bool()) { g.settings.cleanup_backport_temp = v; }
                if let Some(v) = payload.get("autoBackportSmall").and_then(|x| x.as_bool()) { g.settings.auto_backport_small = v; }
                if let Some(v) = payload.get("autoBackportMaxMb").and_then(|x| x.as_u64()) { g.settings.auto_backport_max_mb = v.clamp(1, 500); }
                if let Some(v) = payload.get("groupByGame").and_then(|x| x.as_bool()) { g.settings.group_by_game = v; }
                if let Some(v) = payload.get("tourCompleted").and_then(|x| x.as_bool()) { g.settings.tour_completed = v; }
                if let Some(v) = payload.get("httpConnections").and_then(|x| x.as_u64()) { g.settings.http_connections = (v as usize).clamp(1, 16); }
                if let Some(v) = payload.get("extractProfile").and_then(|x| x.as_str()) { g.settings.extract_profile = v.to_string(); }
                if let Some(v) = payload.get("downloadDir").and_then(|x| x.as_str()) { if !v.is_empty() { g.settings.download_dir = v.to_string(); } }
                if let Some(v) = payload.get("extractDir").and_then(|x| x.as_str()) { if !v.is_empty() { g.settings.extract_dir = v.to_string(); } }
                if let Some(v) = payload.get("saveBackupDir").and_then(|x| x.as_str()) { if !v.is_empty() { g.settings.save_backup_dir = v.to_string(); } }
                if let Some(v) = payload.get("rutrackerMirror").and_then(|x| x.as_str()) { g.settings.rutracker_mirror = v.to_string(); }
                if let Some(v) = payload.get("rutrackerUseDoh").and_then(|x| x.as_bool()) { g.settings.rutracker_use_doh = v; }
                if let Some(v) = payload.get("rutrackerProxy").and_then(|x| x.as_str()) { g.settings.rutracker_proxy = v.trim().to_string(); }
                if let Some(v) = payload.get("torrentClientMode").and_then(|x| x.as_str()) {
                    if matches!(v, "auto" | "storm_torrent" | "builtin" | "qbittorrent") {
                        g.settings.torrent_client_mode = v.to_string();
                    }
                }
                if let Some(v) = payload.get("stormTorrentUrl").and_then(|x| x.as_str()) {
                    if !v.trim().is_empty() { g.settings.storm_torrent_url = v.trim().to_string(); }
                }
                if let Some(v) = payload.get("stormTorrentPin").and_then(|x| x.as_str()) {
                    let t = v.trim();
                    if t.is_empty() {
                        g.settings.storm_torrent_pin.clear();
                    } else if t != "********" {
                        g.settings.storm_torrent_pin = storage::protect_secret(t);
                    }
                }
                if let Some(v) = payload.get("stormTorrentUser").and_then(|x| x.as_str()) { g.settings.storm_torrent_user = v.trim().to_string(); }
                if let Some(v) = payload.get("stormTorrentPass").and_then(|x| x.as_str()) {
                    if v.is_empty() {
                        g.settings.storm_torrent_pass.clear();
                    } else if v != "********" {
                        g.settings.storm_torrent_pass = storage::protect_secret(v);
                    }
                }
                if let Some(v) = payload.get("stormTorrentAutoImport").and_then(|x| x.as_bool()) { g.settings.storm_torrent_auto_import = v; }
                if let Some(v) = payload.get("qbitUrl").and_then(|x| x.as_str()) { g.settings.qbit_url = v.to_string(); }
                if let Some(v) = payload.get("qbitUsername").and_then(|x| x.as_str()) { g.settings.qbit_username = v.to_string(); }
                if let Some(v) = payload.get("qbitPassword").and_then(|x| x.as_str()) {
                    if !v.is_empty() && v != "********" { g.settings.qbit_password = storage::protect_secret(v); }
                }
                if let Some(v) = payload.get("qbitLocalDir").and_then(|x| x.as_str()) { g.settings.qbit_local_dir = v.to_string(); }
                if let Some(v) = payload.get("qbitRemoteDir").and_then(|x| x.as_str()) { g.settings.qbit_remote_dir = v.to_string(); }
                if let Some(v) = payload.get("torznabUrl").and_then(|x| x.as_str()) { g.settings.torznab_url = v.to_string(); }
                if let Some(v) = payload.get("torznabApiKey").and_then(|x| x.as_str()) {
                    let t = v.trim();
                    if t.is_empty() {
                        g.settings.torznab_api_key.clear();
                    } else if t != "********" {
                        g.settings.torznab_api_key = storage::protect_secret(t);
                    }
                }
                if let Some(v) = payload.get("activeConsoleId").and_then(|x| x.as_str()) { g.settings.active_console_id = v.to_string(); }
                if let Some(arr) = payload.get("consoles").and_then(|x| x.as_array()) {
                    if let Ok(parsed) = serde_json::from_value::<Vec<ConsoleProfile>>(Value::Array(arr.clone())) {
                        g.settings.consoles = parsed;
                    }
                }
                let appearance_changed = prev_app != (
                    (
                        g.settings.language.clone(),
                        g.settings.theme.clone(),
                        g.settings.accent.clone(),
                        g.settings.font.clone(),
                        g.settings.ui_scale,
                        g.settings.ui_scale_mode.clone(),
                        g.settings.nav_structure.clone(),
                        g.settings.icon_pack.clone(),
                        g.settings.layout_view.clone(),
                        g.settings.icon_only_nav,
                        g.settings.reduced_motion,
                    ),
                    (
                        g.settings.glass_blur,
                        g.settings.glass_enabled,
                        g.settings.dot_grid_enabled,
                    ),
                );
                let _ = storage::save_settings(&g.paths, &g.settings);
                let explicit_user = payload
                    .get("changeSource")
                    .and_then(|x| x.as_str())
                    .map(|cs| !cs.eq_ignore_ascii_case("background"))
                    .unwrap_or(true);
                if appearance_changed && explicit_user {
                    storage::sync_ecosystem_profile_user_appearance(&g.paths, &g.settings);
                }
                drop(g);
                self.recompute_all_advisories();
                self.push_state();
                IpcResponse::ok(json!({ "saved": true }))
            }


            "sync_snap_max_rect" => {
                let dpr = payload.get("dpr").and_then(|v| v.as_f64()).filter(|d| *d >= 0.5 && *d <= 6.0).unwrap_or(1.0);
                let x = (payload.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) * dpr).round() as i32;
                let y = (payload.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) * dpr).round() as i32;
                let raw_w = payload.get("w").or_else(|| payload.get("width")).and_then(|v| v.as_f64()).unwrap_or(0.0);
                let raw_h = payload.get("h").or_else(|| payload.get("height")).and_then(|v| v.as_f64()).unwrap_or(0.0);
                let w = (raw_w * dpr).round() as i32;
                let h = (raw_h * dpr).round() as i32;
                let visible = b("visible", false);
                self.host.emit_event(UserEvent::SyncSnapMaxRect { x, y, w, h, visible });
                IpcResponse::ok(json!({}))
            }


            "pick_files" => { self.host.pick_files(self.clone(), s("mode")); IpcResponse::ok(json!({})) }

            "pick_folder" => { self.host.pick_folder(self.clone(), s("target")); IpcResponse::ok(json!({})) }

            "window_cmd" => { self.host.window_cmd(s("action")); IpcResponse::ok(json!({})) }

            "open_external" => { self.host.open_external(s("url")); IpcResponse::ok(json!({})) }

            "open_auth_browser" => { self.host.open_auth_browser(s("site"), s("url")); IpcResponse::ok(json!({})) }

            "copy_text" => { self.host.set_clipboard(s("text")); IpcResponse::ok(json!({})) }

            "show_in_folder" => { self.host.show_in_folder(s("path")); IpcResponse::ok(json!({})) }

            "open_path" => { self.host.open_path(s("path")); IpcResponse::ok(json!({})) }


            "app_telemetry" => IpcResponse::ok(self.read_telemetry_json()),


            "force_quit" => {
                self.host.emit_event(UserEvent::TrayExit);
                IpcResponse::ok(json!({}))
            }


            "check_updates" => {
                let is_android = self.host.platform() == "android";
                let mirror = {
                    let req_m = s("mirror");
                    if req_m == "sgw" || req_m == "github" { req_m }
                    else { self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.update_mirror.clone() }
                };
                let _manual = b("manual", false);
                let info = updater::check_for_updates(is_android, &mirror).await;
                if info.has_update {
                    {
                        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                        g.pending_update_info = Some(info.clone());
                    }
                    self.host.emit_event(UserEvent::UpdateCheckDone(info.clone()));
                }
                IpcResponse::ok(json!(info))
            }


            "download_update" => {
                let url = s("url");
                let raw_name = s("assetName");
                let expected_sha = s("sha256");
                let safe_name = updater::sanitize_asset_name(&raw_name);
                let dest = self.inner.lock().unwrap_or_else(|e| e.into_inner()).paths.updates_dir.join(safe_name);
                let ctrl = self.clone();
                self.rt.spawn(async move {
                    let host = ctrl.host.clone();
                    let sha_opt = if expected_sha.trim().len() == 64 { Some(expected_sha.trim().to_string()) } else { None };
                    match updater::download_update_verified(&url, dest.clone(), sha_opt.as_deref(), move |d, t, p| {
                        host.emit_event(UserEvent::UpdateDownloadProgress { downloaded: d, total: t, percent: p, status: "downloading".into() });
                    }).await {
                        Ok(path) => {
                            ctrl.host.install_update_file(path.to_string_lossy().to_string());
                        }
                        Err(e) => {
                            ctrl.toast("err", &format!("Update error: {e}"));
                        }
                    }
                });
                IpcResponse::ok(json!({ "started": true }))
            }

            // ---------- Zero-Temp Proxy URL Streaming ----------

            _ => {
                if let Some(r) = self.handle_queue_cmd(cmd, &payload).await { return r; }
                if let Some(r) = self.handle_portals_cmd(cmd, &payload).await { return r; }
                if let Some(r) = self.handle_goldhen_tools_cmd(cmd, &payload).await { return r; }
                if let Some(r) = self.handle_ftp_saves_cmd(cmd, &payload).await { return r; }
                if let Some(r) = self.handle_remote_play_cmd(cmd, &payload).await { return r; }
                IpcResponse::err(format!("Unknown command: {cmd}"))
            }
        }
    }

    fn active_ip(&self, explicit: &str) -> String {
        if !explicit.trim().is_empty() { return explicit.trim().to_string(); }
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
            .settings
            .active_console()
            .map(|c| c.ip.clone())
            .unwrap_or_default()
    }

}
