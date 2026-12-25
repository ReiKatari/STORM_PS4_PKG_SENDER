//! Unified IPC controller shared identically by Windows WebView2 and Android JNI shells.
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::archive::fast_extract::extract_archive_fast;
use crate::archive::scheduler::ResourceProfile;
use crate::models::{
    ALL_PS4_FIRMWARES, APP_NAME, APP_VERSION, AppSettings, ConsoleProfile, PipelineJob, PkgItem,
    UserEvent,
};
use crate::services::http_pkg_server::{local_lan_ip_for, HttpPkgServer};
use crate::services::{backport, ftp_client, pipeline, pkg, portals, ps4_client, rutracker, saves, torrent_engine, updater};
use crate::storage::{self, StoragePaths};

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
    fn window_cmd(&self, cmd: String);
    fn install_update_file(&self, path: String);
    fn set_clipboard(&self, text: String);
    fn show_in_folder(&self, path: String);
}

pub struct AppInner {
    pub paths: StoragePaths,
    pub settings: AppSettings,
    pub queue: Vec<PkgItem>,
    pub pkg_icons: HashMap<String, Vec<u8>>,
    pub pipeline_jobs: Vec<PipelineJob>,
    pub job_cancels: HashMap<String, Arc<AtomicBool>>,
    pub queue_paused: Arc<AtomicBool>,
    pub queue_cancelled: Arc<AtomicBool>,
    pub item_controls: HashMap<String, (Arc<AtomicBool>, Arc<AtomicBool>)>,
    pub logs: Vec<String>,
    pub http_server: Option<Arc<HttpPkgServer>>,
}

#[derive(Clone)]
pub struct AppController {
    pub inner: Arc<Mutex<AppInner>>,
    pub host: Arc<dyn HostBridge>,
    pub rt: Arc<tokio::runtime::Runtime>,
}

impl AppController {
    pub fn new(paths: StoragePaths, os_lang: Option<&str>, host: Arc<dyn HostBridge>, rt: Arc<tokio::runtime::Runtime>) -> Self {
        let settings = storage::load_settings(&paths, os_lang);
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
                pipeline_jobs: Vec::new(),
                job_cancels: HashMap::new(),
                queue_paused: Arc::new(AtomicBool::new(false)),
                queue_cancelled: Arc::new(AtomicBool::new(false)),
                item_controls: HashMap::new(),
                logs: Vec::new(),
                http_server,
            })),
            host,
            rt,
        };
        ctrl.log("INFO", &format!("{APP_NAME} {APP_VERSION} started ({})", ctrl.host.platform()));
        ctrl
    }

    pub fn log(&self, level: &str, msg: &str) {
        let ts = chrono::Local::now().format("%H:%M:%S");
        let line = format!("[{ts}] [{level}] {msg}");
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        storage::append_log(&g.paths, level, msg);
        g.logs.push(line);
        if g.logs.len() > 500 {
            let drain = g.logs.len() - 500;
            g.logs.drain(0..drain);
        }
    }

    pub fn snapshot(&self) -> Value {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let http_port = g.http_server.as_ref().map(|s| s.port).unwrap_or(0);
        let mut safe_settings = g.settings.clone();
        // Never leak raw secret strings unnecessarily to frontend logs (mask password presence)
        let pshome_logged_in = !safe_settings.pshome_cookie.trim().is_empty();
        let rutracker_has_auth = !safe_settings.rutracker_cookie.trim().is_empty() || !safe_settings.rutracker_cf_clearance.trim().is_empty();
        safe_settings.qbit_password = if safe_settings.qbit_password.is_empty() { String::new() } else { "********".into() };
        safe_settings.pshome_cookie = String::new();
        safe_settings.rutracker_cookie = String::new();
        safe_settings.rutracker_cf_clearance = String::new();
        safe_settings.dlps_cookie = String::new();

        json!({
            "appName": APP_NAME,
            "version": APP_VERSION,
            "platform": self.host.platform(),
            "httpServerPort": http_port,
            "isPortable": g.paths.is_portable,
            "firmwares": ALL_PS4_FIRMWARES,
            "settings": safe_settings,
            "pshomeLoggedIn": pshome_logged_in,
            "rutrackerHasAuth": rutracker_has_auth,
            "queue": g.queue,
            "pipelineJobs": g.pipeline_jobs,
            "logs": g.logs.iter().rev().take(120).cloned().collect::<Vec<_>>(),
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

    pub fn add_paths_to_queue(&self, paths: Vec<String>) -> usize {
        let mut added = 0usize;
        let mut pkg_files = Vec::new();
        for raw in paths {
            let p = PathBuf::from(&raw);
            if p.is_file() && p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("pkg")).unwrap_or(false) {
                pkg_files.push(p);
            } else if p.is_dir() {
                for entry in walkdir::WalkDir::new(&p).into_iter().filter_map(|e| e.ok()) {
                    let ep = entry.path();
                    if entry.file_type().is_file()
                        && ep.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("pkg")).unwrap_or(false)
                    {
                        pkg_files.push(ep.to_path_buf());
                    }
                }
            }
        }

        let mut missing_cover_tids = Vec::<String>::new();
        let icons_cache_dir = {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let cache_dir = g.paths.icons_cache_dir.clone();
            for p in pkg_files {
                let ps = p.to_string_lossy().to_string();
                if g.queue.iter().any(|x| x.path.eq_ignore_ascii_case(&ps)) {
                    continue;
                }
                let Ok(meta) = pkg::parse_pkg_metadata(&p) else { continue };
                let id = format!("{:08x}", rand::random::<u32>());
                let mut icon_bytes = pkg::extract_pkg_icon_png(&p);
                // Reuse sibling cover with same title_id or disk cache
                if icon_bytes.is_none() && !meta.title_id.is_empty() && meta.title_id != "Unknown" {
                    if let Some(sib_id) = g.queue.iter().find(|x| x.title_id == meta.title_id && x.has_icon).map(|x| x.id.clone()) {
                        icon_bytes = g.pkg_icons.get(&sib_id).cloned();
                    }
                    if icon_bytes.is_none() {
                        icon_bytes = fs::read(cache_dir.join(format!("{}.png", meta.title_id))).ok();
                    }
                }
                let has_icon = if let Some(png) = icon_bytes {
                    g.pkg_icons.insert(id.clone(), png.clone());
                    // Share newly extracted cover with any existing sibling missing one
                    if !meta.title_id.is_empty() && meta.title_id != "Unknown" {
                        let sib_ids: Vec<String> = g.queue.iter_mut()
                            .filter(|x| x.title_id == meta.title_id && !x.has_icon)
                            .map(|x| { x.has_icon = true; x.id.clone() })
                            .collect();
                        for sid in sib_ids {
                            g.pkg_icons.entry(sid).or_insert_with(|| png.clone());
                        }
                        let _ = fs::create_dir_all(&cache_dir);
                        let _ = fs::write(cache_dir.join(format!("{}.png", meta.title_id)), &png);
                    }
                    true
                } else {
                    if meta.title_id.starts_with("CUSA") && !missing_cover_tids.contains(&meta.title_id) {
                        missing_cover_tids.push(meta.title_id.clone());
                    }
                    false
                };
                let pinned = g.settings.pinned_paths.contains(&ps);
                let alias = g.settings.aliases.get(&ps).cloned().unwrap_or_default();

                g.queue.push(PkgItem {
                    id,
                    path: ps,
                    file_name: meta.file_name,
                    title: meta.title,
                    title_id: meta.title_id,
                    content_id: meta.content_id,
                    version: meta.version,
                    region: meta.region,
                    category: meta.category,
                    min_fw: meta.min_fw,
                    size_bytes: meta.size_bytes,
                    has_icon,
                    pinned,
                    alias,
                    status: "IDLE".into(),
                    progress: 0.0,
                    speed_mbps: 0.0,
                    eta_sec: 0,
                    task_id: None,
                    message: meta.validation_error,
                    valid: meta.valid,
                });
                added += 1;
            }
            // Sort pinned first, then GAME -> UPDATE -> DLC -> THEME
            g.queue.sort_by_key(|i| {
                let pin_rank = if i.pinned { 0 } else { 1 };
                let cat_rank = match i.category.as_str() { "GAME" => 0, "UPDATE" => 1, "DLC" => 2, "THEME" => 3, _ => 4 };
                (pin_rank, cat_rank, i.title.to_lowercase())
            });
            cache_dir
        };

        if added > 0 {
            self.push_state();
        }
        // Background online cover lookup for any CUSAxxxxx still missing a local icon
        for tid in missing_cover_tids {
            let ctrl = self.clone();
            let cdir = icons_cache_dir.clone();
            self.rt.spawn(async move {
                if let Some(bytes) = pkg::fetch_online_cover_png(&tid, &cdir).await {
                    let mut g = ctrl.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let ids: Vec<String> = g.queue.iter_mut()
                        .filter(|x| x.title_id == tid)
                        .map(|x| { x.has_icon = true; x.id.clone() })
                        .collect();
                    for id in ids {
                        g.pkg_icons.insert(id, bytes.clone());
                    }
                    drop(g);
                    ctrl.push_state();
                }
            });
        }
        added
    }

    pub fn get_pkg_icon(&self, id: &str) -> Option<Vec<u8>> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).pkg_icons.get(id).cloned()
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
                if let Ok(b) = fs::read(g.paths.icons_cache_dir.join(format!("{tid}.png"))) {
                    return Some(b);
                }
            }
        }
        None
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
                if cookie.contains("cf_clearance=") {
                    g.settings.rutracker_cf_clearance = storage::protect_secret(cookie);
                } else {
                    g.settings.rutracker_cookie = storage::protect_secret(cookie);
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
    }

    pub async fn handle_cmd(&self, cmd: &str, payload: Value) -> IpcResponse {
        let s = |k: &str| payload.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let b = |k: &str, def: bool| payload.get(k).and_then(|v| v.as_bool()).unwrap_or(def);

        match cmd {
            "get_state" => IpcResponse::ok(self.snapshot()),

            "save_settings" => {
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(v) = payload.get("language").and_then(|x| x.as_str()) { g.settings.language = storage::normalize_os_lang(v); }
                if let Some(v) = payload.get("theme").and_then(|x| x.as_str()) { g.settings.theme = v.to_string(); }
                if let Some(v) = payload.get("accent").and_then(|x| x.as_str()) { g.settings.accent = v.to_string(); }
                if let Some(v) = payload.get("font").and_then(|x| x.as_str()) { g.settings.font = v.to_string(); }
                if let Some(v) = payload.get("uiScale").and_then(|x| x.as_u64()) { g.settings.ui_scale = (v as u32).clamp(75, 200); }
                if let Some(v) = payload.get("closeToTray").and_then(|x| x.as_bool()) { g.settings.close_to_tray = v; }
                if let Some(v) = payload.get("autoCheckUpdates").and_then(|x| x.as_bool()) { g.settings.auto_check_updates = v; }
                if let Some(v) = payload.get("myFirmware").and_then(|x| x.as_str()) { g.settings.my_firmware = v.to_string(); }
                if let Some(v) = payload.get("transportMode").and_then(|x| x.as_str()) { g.settings.transport_mode = v.to_string(); }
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
                if let Some(v) = payload.get("qbitUrl").and_then(|x| x.as_str()) { g.settings.qbit_url = v.to_string(); }
                if let Some(v) = payload.get("qbitUsername").and_then(|x| x.as_str()) { g.settings.qbit_username = v.to_string(); }
                if let Some(v) = payload.get("qbitPassword").and_then(|x| x.as_str()) {
                    if !v.is_empty() && v != "********" { g.settings.qbit_password = storage::protect_secret(v); }
                }
                if let Some(v) = payload.get("qbitLocalDir").and_then(|x| x.as_str()) { g.settings.qbit_local_dir = v.to_string(); }
                if let Some(v) = payload.get("qbitRemoteDir").and_then(|x| x.as_str()) { g.settings.qbit_remote_dir = v.to_string(); }
                if let Some(v) = payload.get("torznabUrl").and_then(|x| x.as_str()) { g.settings.torznab_url = v.to_string(); }
                if let Some(v) = payload.get("torznabApiKey").and_then(|x| x.as_str()) { g.settings.torznab_api_key = v.to_string(); }
                if let Some(v) = payload.get("activeConsoleId").and_then(|x| x.as_str()) { g.settings.active_console_id = v.to_string(); }
                if let Some(arr) = payload.get("consoles").and_then(|x| x.as_array()) {
                    if let Ok(parsed) = serde_json::from_value::<Vec<ConsoleProfile>>(Value::Array(arr.clone())) {
                        g.settings.consoles = parsed;
                    }
                }
                let _ = storage::save_settings(&g.paths, &g.settings);
                drop(g);
                self.push_state();
                IpcResponse::ok(json!({ "saved": true }))
            }

            "pick_files" => { self.host.pick_files(self.clone(), s("mode")); IpcResponse::ok(json!({})) }
            "pick_folder" => { self.host.pick_folder(self.clone(), s("target")); IpcResponse::ok(json!({})) }
            "window_cmd" => { self.host.window_cmd(s("action")); IpcResponse::ok(json!({})) }
            "open_external" => { self.host.open_external(s("url")); IpcResponse::ok(json!({})) }
            "open_auth_browser" => { self.host.open_auth_browser(s("site"), s("url")); IpcResponse::ok(json!({})) }
            "copy_text" => { self.host.set_clipboard(s("text")); IpcResponse::ok(json!({})) }
            "show_in_folder" => { self.host.show_in_folder(s("path")); IpcResponse::ok(json!({})) }

            "add_paths" => {
                let paths: Vec<String> = payload.get("paths").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                let n = self.add_paths_to_queue(paths);
                IpcResponse::ok(json!({ "added": n }))
            }

            "queue_remove" => {
                let id = s("id");
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.queue.retain(|x| x.id != id);
                g.pkg_icons.remove(&id);
                drop(g);
                self.push_state();
                IpcResponse::ok(json!({}))
            }

            "queue_clear" => {
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.queue.clear();
                g.pkg_icons.clear();
                drop(g);
                self.push_state();
                IpcResponse::ok(json!({}))
            }

            "queue_toggle_pin" => {
                let id = s("id");
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(pos) = g.queue.iter().position(|x| x.id == id) {
                    let next_pin = !g.queue[pos].pinned;
                    let path_key = g.queue[pos].path.clone();
                    g.queue[pos].pinned = next_pin;
                    if next_pin {
                        if !g.settings.pinned_paths.contains(&path_key) { g.settings.pinned_paths.push(path_key); }
                    } else {
                        g.settings.pinned_paths.retain(|p| p != &path_key);
                    }
                    let _ = storage::save_settings(&g.paths, &g.settings);
                }
                drop(g);
                self.push_state();
                IpcResponse::ok(json!({}))
            }

            "queue_set_alias" => {
                let id = s("id");
                let alias = s("alias");
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(pos) = g.queue.iter().position(|x| x.id == id) {
                    let path_key = g.queue[pos].path.clone();
                    g.queue[pos].alias = alias.clone();
                    g.settings.aliases.insert(path_key, alias);
                    let _ = storage::save_settings(&g.paths, &g.settings);
                }
                drop(g);
                self.push_state();
                IpcResponse::ok(json!({}))
            }

            "inspect_pkg" => {
                let path = s("path");
                match pkg::parse_pkg_metadata(Path::new(&path)) {
                    Ok(m) => IpcResponse::ok(json!(m)),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "rename_pkg_internal" => {
                let path = s("path");
                let new_title = s("newTitle");
                let mode = s("mode"); // "inplace" or "rebuild"
                let passcode = s("passcode");
                let res = tokio::task::spawn_blocking(move || {
                    let p = PathBuf::from(&path);
                    if mode == "rebuild" {
                        let out_name = format!("{}_RENAMED.pkg", p.file_stem().and_then(|s| s.to_str()).unwrap_or("game"));
                        let out_p = p.parent().unwrap_or_else(|| Path::new(".")).join(out_name);
                        pkg::rename_pkg_rebuild(&p, &new_title, &out_p, &passcode)
                            .map(|op| json!({ "mode": "rebuild", "outputPath": op.to_string_lossy() }))
                    } else {
                        pkg::rename_pkg_inplace(&p, &new_title)
                            .map(|n| json!({ "mode": "inplace", "fieldsUpdated": n }))
                    }
                }).await;
                match res {
                    Ok(Ok(val)) => {
                        self.log("INFO", &format!("Internal PKG renamed: {}", val));
                        // Refresh queue entry metadata
                        let p_str = s("path");
                        let nt = s("newTitle");
                        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                        if let Some(item) = g.queue.iter_mut().find(|x| x.path == p_str) {
                            item.title = nt;
                        }
                        drop(g);
                        self.push_state();
                        IpcResponse::ok(val)
                    }
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "rename_console_game" => {
                let ip = self.active_ip(&s("ip"));
                let tid = s("titleId");
                let new_title = s("newTitle");
                let ftp_port = payload.get("ftpPort").and_then(|v| v.as_u64()).unwrap_or(2121) as u16;
                let res = tokio::task::spawn_blocking(move || -> Result<()> {
                    let mut ftp = ftp_client::FtpClient::connect(&ip, ftp_port, 6)?;
                    let sfo_remote = format!("/user/appmeta/{tid}/param.sfo");
                    let raw = ftp.read_bytes(&sfo_remote, 256 * 1024)?;
                    let mut doc = pkg::SfoDocument::parse(&raw)?;
                    doc.rename_all_titles(&new_title, true);
                    let patched = doc.serialize(Some(raw.len()))?;
                    ftp.upload_bytes(&sfo_remote, &patched)?;
                    // Update app.db title if accessible (with backup!)
                    if let Ok(db_raw) = ftp.read_bytes("/system_data/priv/mms/app.db", 32 * 1024 * 1024) {
                        let tmp_db = std::env::temp_dir().join(format!("storm_appdb_{}.db", rand::random::<u32>()));
                        fs::write(&tmp_db, &db_raw)?;
                        let _ = ftp.upload_bytes("/system_data/priv/mms/app.db.storm.bak", &db_raw);
                        if let Ok(conn) = rusqlite::Connection::open(&tmp_db) {
                            let _ = conn.execute(
                                "UPDATE tbl_appbrowse_0000000001 SET titleName = ?1 WHERE titleId = ?2",
                                rusqlite::params![new_title, tid],
                            );
                        }
                        if let Ok(updated) = fs::read(&tmp_db) {
                            let _ = ftp.upload_bytes("/system_data/priv/mms/app.db", &updated);
                        }
                        let _ = fs::remove_file(&tmp_db);
                    }
                    ftp.quit();
                    Ok(())
                }).await;
                match res {
                    Ok(Ok(())) => IpcResponse::ok(json!({ "renamed": true })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "discover_consoles" => {
                let found = ps4_client::discover_consoles().await;
                // Auto-register newly discovered consoles if none configured yet
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                for c in &found {
                    if let Some(existing) = g.settings.consoles.iter_mut().find(|x| x.ip == c.ip) {
                        existing.model = if !c.model.is_empty() { c.model.clone() } else { existing.model.clone() };
                        existing.firmware = if !c.firmware.is_empty() { c.firmware.clone() } else { existing.firmware.clone() };
                        existing.hen = if !c.hen.is_empty() { c.hen.clone() } else { existing.hen.clone() };
                        existing.last_seen = chrono::Local::now().format("%d.%m.%Y %H:%M").to_string();
                    } else {
                        let id = format!("ps4-{}", c.ip.replace('.', "-"));
                        g.settings.consoles.push(ConsoleProfile {
                            id: id.clone(),
                            name: if c.model.is_empty() { format!("PS4 ({})", c.ip) } else { format!("{} ({})", c.model, c.ip) },
                            ip: c.ip.clone(),
                            storm_port: 12813,
                            rpi_port: 12800,
                            pkgflow_port: 12801,
                            ftp_port: 2121,
                            payload_port: 9090,
                            preferred_transport: "auto".into(),
                            model: c.model.clone(),
                            firmware: c.firmware.clone(),
                            hen: c.hen.clone(),
                            last_seen: chrono::Local::now().format("%d.%m.%Y %H:%M").to_string(),
                        });
                        if g.settings.active_console_id.is_empty() {
                            g.settings.active_console_id = id;
                        }
                    }
                }
                let _ = storage::save_settings(&g.paths, &g.settings);
                drop(g);
                self.push_state();
                IpcResponse::ok(json!(found))
            }

            "add_console_manual" => {
                let ip = s("ip");
                let name = s("name");
                if ip.trim().is_empty() { return IpcResponse::err("IP is required"); }
                let info = ps4_client::probe_console(ip.trim()).await;
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                let id = format!("ps4-{}", ip.trim().replace('.', "-"));
                g.settings.consoles.retain(|c| c.ip != ip.trim());
                g.settings.consoles.push(ConsoleProfile {
                    id: id.clone(),
                    name: if name.trim().is_empty() { format!("{} ({})", if info.model.is_empty() { "PS4" } else { &info.model }, ip.trim()) } else { name },
                    ip: ip.trim().to_string(),
                    storm_port: 12813,
                    rpi_port: 12800,
                    pkgflow_port: 12801,
                    ftp_port: 2121,
                    payload_port: 9090,
                    preferred_transport: "auto".into(),
                    model: info.model.clone(),
                    firmware: info.firmware.clone(),
                    hen: info.hen.clone(),
                    last_seen: chrono::Local::now().format("%d.%m.%Y %H:%M").to_string(),
                });
                g.settings.active_console_id = id;
                let _ = storage::save_settings(&g.paths, &g.settings);
                drop(g);
                self.push_state();
                IpcResponse::ok(json!(info))
            }

            "run_diagnostics" => {
                let ip = self.active_ip(&s("ip"));
                let (local_ip, port) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (local_lan_ip_for(&ip), g.http_server.as_ref().map(|s| s.port).unwrap_or(0))
                };
                let bench_url = if port > 0 { Some(format!("http://{local_ip}:{port}/bench/4")) } else { None };
                let diag = ps4_client::run_diagnostics(&ip, bench_url.as_deref()).await;
                IpcResponse::ok(json!(diag))
            }

            "send_selected" | "send_all" | "send_single" | "send_group" => {
                let ids: Vec<String> = match cmd {
                    "send_all" => self.inner.lock().unwrap_or_else(|e| e.into_inner()).queue.iter().map(|i| i.id.clone()).collect(),
                    "send_single" => vec![s("id")],
                    "send_group" => {
                        let tid = s("titleId");
                        self.inner.lock().unwrap_or_else(|e| e.into_inner()).queue.iter().filter(|i| i.title_id == tid).map(|i| i.id.clone()).collect()
                    }
                    _ => payload.get("ids").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default(),
                };
                let transport = s("transport");
                let delete_after = b("deleteAfter", false);
                let ctrl = self.clone();
                self.rt.spawn(async move {
                    ctrl.process_send_batch(ids, transport, delete_after).await;
                });
                IpcResponse::ok(json!({ "started": true }))
            }

            "pause_item" | "resume_item" | "cancel_item" => {
                let id = s("id");
                let (ip, port, tid_opt) = {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let entry = g.item_controls.entry(id.clone()).or_insert_with(|| (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false))));
                    match cmd {
                        "pause_item" => entry.0.store(true, Ordering::SeqCst),
                        "resume_item" => entry.0.store(false, Ordering::SeqCst),
                        "cancel_item" => {
                            entry.1.store(true, Ordering::SeqCst);
                            entry.0.store(false, Ordering::SeqCst);
                        }
                        _ => {}
                    }
                    let mut remote_tid = None;
                    if let Some(it) = g.queue.iter_mut().find(|x| x.id == id) {
                        remote_tid = it.task_id;
                        it.status = match cmd {
                            "pause_item" => "PAUSED".into(),
                            "resume_item" => "QUEUED".into(),
                            "cancel_item" => "CANCELLED".into(),
                            _ => it.status.clone(),
                        };
                    }
                    let c = g.settings.active_console().cloned();
                    (c.as_ref().map(|x| x.ip.clone()).unwrap_or_default(), c.as_ref().map(|x| x.storm_port).unwrap_or(12813), remote_tid)
                };
                if let (false, Some(rtid)) = (ip.is_empty(), tid_opt) {
                    let act = if cmd == "pause_item" { "pause" } else if cmd == "resume_item" { "resume" } else { "cancel" };
                    let _ = ps4_client::task_action(&ip, port, act, rtid).await;
                }
                self.push_state();
                IpcResponse::ok(json!({ "ok": true }))
            }

            "pause_group" | "cancel_group" => {
                let tid = s("titleId");
                let targets: Vec<(String, Option<i64>)> = {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let ids: Vec<String> = g.queue.iter().filter(|x| x.title_id == tid).map(|x| x.id.clone()).collect();
                    let mut out = Vec::new();
                    for id in ids {
                        let entry = g.item_controls.entry(id.clone()).or_insert_with(|| (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false))));
                        if cmd == "pause_group" { entry.0.store(true, Ordering::SeqCst); }
                        else { entry.1.store(true, Ordering::SeqCst); entry.0.store(false, Ordering::SeqCst); }
                        if let Some(it) = g.queue.iter_mut().find(|x| x.id == id) {
                            if matches!(it.status.as_str(), "QUEUED" | "INSTALLING" | "BACKPORTING" | "IDLE") {
                                it.status = if cmd == "pause_group" { "PAUSED".into() } else { "CANCELLED".into() };
                            }
                            out.push((id, it.task_id));
                        }
                    }
                    out
                };
                let ip = self.active_ip("");
                let act = if cmd == "pause_group" { "pause" } else { "cancel" };
                for (_, rtid) in targets {
                    if let (false, Some(r)) = (ip.is_empty(), rtid) {
                        let _ = ps4_client::task_action(&ip, 12813, act, r).await;
                    }
                }
                self.push_state();
                IpcResponse::ok(json!({ "ok": true }))
            }

            "pause_all" | "resume_all" | "cancel_all" => {
                let (ip, port, tids) = {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    match cmd {
                        "pause_all" => g.queue_paused.store(true, Ordering::SeqCst),
                        "resume_all" => { g.queue_paused.store(false, Ordering::SeqCst); g.queue_cancelled.store(false, Ordering::SeqCst); }
                        "cancel_all" => { g.queue_cancelled.store(true, Ordering::SeqCst); g.queue_paused.store(false, Ordering::SeqCst); }
                        _ => {}
                    }
                    let mut out = Vec::new();
                    for it in g.queue.iter_mut() {
                        if let Some(rtid) = it.task_id { out.push(rtid); }
                        if cmd == "pause_all" && matches!(it.status.as_str(), "QUEUED" | "INSTALLING") {
                            it.status = "PAUSED".into();
                        } else if cmd == "resume_all" && it.status == "PAUSED" {
                            it.status = "QUEUED".into();
                        } else if cmd == "cancel_all" && matches!(it.status.as_str(), "QUEUED" | "INSTALLING" | "PAUSED" | "BACKPORTING") {
                            it.status = "CANCELLED".into();
                        }
                    }
                    let c = g.settings.active_console().cloned();
                    (c.as_ref().map(|x| x.ip.clone()).unwrap_or_default(), c.as_ref().map(|x| x.storm_port).unwrap_or(12813), out)
                };
                if !ip.is_empty() {
                    let act = if cmd == "pause_all" { "pause" } else if cmd == "resume_all" { "resume" } else { "cancel" };
                    for rtid in tids {
                        let _ = ps4_client::task_action(&ip, port, act, rtid).await;
                    }
                }
                self.push_state();
                IpcResponse::ok(json!({ "ok": true }))
            }

            "console_snapshot" => {
                let ip = self.active_ip(&s("ip"));
                match ps4_client::fetch_system_snapshot(&ip).await {
                    Ok(v) => IpcResponse::ok(v),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "console_apps" => {
                let ip = self.active_ip(&s("ip"));
                match ps4_client::fetch_installed_apps(&ip).await {
                    Ok(v) => IpcResponse::ok(v),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "console_app_details" => {
                let ip = self.active_ip(&s("ip"));
                match ps4_client::fetch_app_details(&ip, &s("titleId")).await {
                    Ok(v) => IpcResponse::ok(v),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "console_remove_component" => {
                let ip = self.active_ip(&s("ip"));
                match ps4_client::remove_component(&ip, &s("titleId"), &s("kind"), &s("componentId")).await {
                    Ok(v) => IpcResponse::ok(v),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "inject_payload" => {
                let ip = self.active_ip(&s("ip"));
                let port = payload.get("port").and_then(|v| v.as_u64()).unwrap_or(9090) as u16;
                let path = s("path");
                match ps4_client::inject_custom_payload(&ip, port, Path::new(&path)).await {
                    Ok(n) => IpcResponse::ok(json!({ "bytesSent": n })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            // ---------- Saves Manager ----------
            "saves_list" => {
                let ip = self.active_ip(&s("ip"));
                let (ftp_port, cache_dir) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let fp = g.settings.consoles.iter().find(|c| c.ip == ip).map(|c| c.ftp_port).unwrap_or(2121);
                    (fp, g.paths.icons_cache_dir.clone())
                };
                match saves::list_console_saves(&ip, ftp_port, &cache_dir).await {
                    Ok(list) => IpcResponse::ok(json!(list)),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "saves_backup" => {
                let ip = self.active_ip(&s("ip"));
                let selected: Vec<saves::Ps4SaveEntry> = payload.get("saves").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                let as_zip = b("asZip", true);
                let (ftp_port, dest) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let fp = g.settings.consoles.iter().find(|c| c.ip == ip).map(|c| c.ftp_port).unwrap_or(2121);
                    (fp, PathBuf::from(&g.settings.save_backup_dir))
                };
                match saves::backup_saves(&ip, ftp_port, selected, &dest, as_zip).await {
                    Ok(out) => IpcResponse::ok(json!({ "path": out.to_string_lossy() })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "saves_transfer" => {
                let src_ip = self.active_ip(&s("sourceIp"));
                let dst_ip = s("targetIp");
                let target_uid = s("targetUserId");
                let apollo = b("apolloStaging", false);
                let selected: Vec<saves::Ps4SaveEntry> = payload.get("saves").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                match saves::transfer_saves_console_to_console(&src_ip, 2121, &dst_ip, 2121, &target_uid, selected, apollo).await {
                    Ok((count, warning)) => IpcResponse::ok(json!({ "transferred": count, "warning": warning })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "saves_restore" => {
                let dst_ip = self.active_ip(&s("targetIp"));
                let backup_path = s("backupPath");
                let target_uid = s("targetUserId");
                match saves::restore_local_backup(&dst_ip, 2121, Path::new(&backup_path), &target_uid).await {
                    Ok(n) => IpcResponse::ok(json!({ "restored": n })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            // ---------- FTP Explorer ----------
            "ftp_list" => {
                let ip = self.active_ip(&s("ip"));
                let path = s("path");
                let port = payload.get("port").and_then(|v| v.as_u64()).unwrap_or(2121) as u16;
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
                let start = s("path");
                let pat = s("pattern");
                let res = tokio::task::spawn_blocking(move || -> Result<_> {
                    let mut ftp = ftp_client::FtpClient::connect(&ip, 2121, 6)?;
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
                let path = s("path");
                let new_path = s("newPath");
                let is_dir = b("isDir", false);
                let c = cmd.to_string();
                let res = tokio::task::spawn_blocking(move || -> Result<()> {
                    let mut ftp = ftp_client::FtpClient::connect(&ip, 2121, 6)?;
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
                let local = s("localPath");
                let remote = s("remotePath");
                let is_dir = b("isDir", false);
                let is_dl = cmd == "ftp_download";
                let res = tokio::task::spawn_blocking(move || -> Result<u64> {
                    let mut ftp = ftp_client::FtpClient::connect(&ip, 2121, 10)?;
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
            "backport_pkg" => {
                let pkg_path = s("path");
                let target_fw = s("targetFw");
                let out_dir = s("outDir");
                let passcode = s("passcode");
                let new_title = s("newTitle");
                let cleanup = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.cleanup_backport_temp;
                let res = tokio::task::spawn_blocking(move || {
                    let p = PathBuf::from(&pkg_path);
                    let od = if out_dir.is_empty() { p.parent().unwrap_or_else(|| Path::new(".")).join("backports") } else { PathBuf::from(&out_dir) };
                    let nt = if new_title.trim().is_empty() { None } else { Some(new_title.as_str()) };
                    backport::backport_pkg(&p, &target_fw, &od, &passcode, nt, cleanup)
                }).await;
                match res {
                    Ok(Ok((op, n))) => IpcResponse::ok(json!({ "outputPath": op.to_string_lossy(), "elfPatches": n })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            // ---------- RuTracker PS4 ----------
            "rutracker_search" => {
                let q = s("query");
                let (mirror, ck, cf, ua) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.settings.rutracker_mirror.clone(),
                        storage::unprotect_secret(&g.settings.rutracker_cookie),
                        storage::unprotect_secret(&g.settings.rutracker_cf_clearance),
                        g.settings.rutracker_user_agent.clone(),
                    )
                };
                match rutracker::search_ps4_live(&mirror, &q, &ck, &cf, &ua).await {
                    Ok((hits, needs_browser)) => IpcResponse::ok(json!({ "hits": hits, "needsBrowser": needs_browser })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "rutracker_topic" => {
                let tid = s("topicId");
                let (mirror, ck, cf, ua) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.settings.rutracker_mirror.clone(),
                        storage::unprotect_secret(&g.settings.rutracker_cookie),
                        storage::unprotect_secret(&g.settings.rutracker_cf_clearance),
                        g.settings.rutracker_user_agent.clone(),
                    )
                };
                match rutracker::fetch_topic_magnet_and_clouds(&mirror, &tid, &ck, &cf, &ua).await {
                    Ok((magnet, clouds, needs_browser)) => IpcResponse::ok(json!({ "magnet": magnet, "clouds": clouds, "needsBrowser": needs_browser })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            // ---------- 5 PS4 Portals ----------
            "portal_browse" => {
                let site = s("site");
                let q = s("query");
                let page = payload.get("page").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
                let sub = s("subCat");
                let pshome_ck = storage::unprotect_secret(&self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.pshome_cookie);
                match portals::browse_portal(&site, &q, page, &pshome_ck, &sub).await {
                    Ok((games, needs_auth)) => IpcResponse::ok(json!({ "games": games, "needsAuth": needs_auth })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "portal_detail" => {
                let site = s("site");
                let url = s("url");
                let (pshome_ck, dlps_ck) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (storage::unprotect_secret(&g.settings.pshome_cookie), storage::unprotect_secret(&g.settings.dlps_cookie))
                };
                match portals::fetch_portal_detail(&site, &url, &pshome_ck, &dlps_ck).await {
                    Ok(detail) => IpcResponse::ok(json!(detail)),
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
                    return IpcResponse::err("Cookie is required");
                }
                self.apply_auth_cookies(&site, &cookie, &ua);
                IpcResponse::ok(json!({ "saved": true }))
            }

            // ---------- Pipeline (Download -> Fast Extract -> Auto-Install -> Keep/Delete) ----------
            "start_pipeline" => {
                let title = s("title");
                let source = s("source");
                let url = s("url");
                let kind = s("kind"); // "torrent", "magnet", "cloud", "direct"
                let delete_after = b("deleteAfter", self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.auto_delete_after_install);
                let auto_install = b("autoInstall", self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.auto_install_after_download);
                let job_id = format!("job-{:08x}", rand::random::<u32>());
                let cancel = Arc::new(AtomicBool::new(false));
                {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    g.job_cancels.insert(job_id.clone(), cancel.clone());
                    g.pipeline_jobs.insert(0, PipelineJob {
                        id: job_id.clone(),
                        title: if title.is_empty() { url.clone() } else { title.clone() },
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
                self.push_state();
                let ctrl = self.clone();
                let jid = job_id.clone();
                self.rt.spawn(async move {
                    ctrl.run_pipeline_job(jid, source, url, kind, delete_after, auto_install, cancel).await;
                });
                IpcResponse::ok(json!({ "jobId": job_id }))
            }

            "cancel_pipeline" => {
                let id = s("id");
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(c) = g.job_cancels.get(&id) { c.store(true, Ordering::Relaxed); }
                if let Some(j) = g.pipeline_jobs.iter_mut().find(|j| j.id == id) { j.stage = "cancelled".into(); }
                drop(g);
                self.push_state();
                IpcResponse::ok(json!({}))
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

            // ---------- qBittorrent / Torznab ----------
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
                    (g.settings.torznab_url.clone(), g.settings.torznab_api_key.clone())
                };
                match torrent_engine::torznab_search(&u, &key, &s("query")).await {
                    Ok(hits) => IpcResponse::ok(json!(hits)),
                    Err(e) => IpcResponse::err(e),
                }
            }

            // ---------- Auto-Update ----------
            "check_updates" => {
                let is_android = self.host.platform() == "android";
                let info = updater::check_for_updates(is_android).await;
                self.host.emit_event(UserEvent::UpdateCheckDone(info.clone()));
                IpcResponse::ok(json!(info))
            }

            "download_update" => {
                let url = s("url");
                let name = s("assetName");
                let dest = self.inner.lock().unwrap_or_else(|e| e.into_inner()).paths.updates_dir.join(if name.is_empty() { "storm_update.bin".into() } else { name });
                let ctrl = self.clone();
                self.rt.spawn(async move {
                    let host = ctrl.host.clone();
                    match updater::download_update(&url, dest.clone(), move |d, t, p| {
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

            _ => IpcResponse::err(format!("Unknown command: {cmd}")),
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

    async fn process_send_batch(&self, ids: Vec<String>, transport: String, delete_after: bool) {
        let (console, server, local_ip, auto_bp, bp_max_bytes, my_fw, cleanup_bp, q_paused, q_cancelled) = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let Some(c) = g.settings.active_console().cloned() else {
                drop(g);
                self.toast("err", "PS4 offline");
                return;
            };
            let srv = g.http_server.clone();
            let lip = local_lan_ip_for(&c.ip);
            g.queue_cancelled.store(false, Ordering::SeqCst);
            (
                c, srv, lip,
                g.settings.auto_backport_small,
                g.settings.auto_backport_max_mb.saturating_mul(1024 * 1024),
                g.settings.my_firmware.clone(),
                g.settings.cleanup_backport_temp,
                g.queue_paused.clone(),
                g.queue_cancelled.clone(),
            )
        };
        let Some(srv) = server else {
            self.toast("err", "HTTP server offline");
            return;
        };

        let mut list = Vec::new();
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            for id in &ids {
                if let Some(pos) = g.queue.iter().position(|x| &x.id == id) {
                    g.queue[pos].status = "QUEUED".into();
                    let cloned = g.queue[pos].clone();
                    let icon = g.pkg_icons.get(&cloned.id).cloned();
                    let ctrl_pair = g.item_controls.entry(cloned.id.clone()).or_insert_with(|| (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)))).clone();
                    ctrl_pair.1.store(false, Ordering::SeqCst);
                    list.push((cloned, icon, ctrl_pair.0, ctrl_pair.1));
                }
            }
        }
        // Order: GAME -> UPDATE -> DLC -> THEME (_1 before _2)
        list.sort_by_key(|(it, _, _, _)| {
            let cat_rank = match it.category.as_str() { "GAME" => 0, "UPDATE" => 1, "DLC" => 2, "THEME" => 3, _ => 4 };
            let theme_ord = if it.file_name.contains("_2") { 1 } else { 0 };
            (cat_rank, theme_ord, it.title.to_lowercase())
        });
        self.push_state();

        for (item, icon, item_paused, item_cancelled) in list {
            // Respect global and per-item pause/cancel
            while q_paused.load(Ordering::SeqCst) || item_paused.load(Ordering::SeqCst) {
                if q_cancelled.load(Ordering::SeqCst) || item_cancelled.load(Ordering::SeqCst) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
            if q_cancelled.load(Ordering::SeqCst) || item_cancelled.load(Ordering::SeqCst) {
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(it) = g.queue.iter_mut().find(|x| x.id == item.id) {
                    it.status = "CANCELLED".into();
                }
                drop(g);
                self.push_state();
                continue;
            }

            // Automatic Backport for Small Files when min_fw > my_firmware
            let mut serve_path = PathBuf::from(&item.path);
            let mut temp_bp_path: Option<PathBuf> = None;
            let needs_auto_bp = auto_bp
                && item.size_bytes > 0
                && item.size_bytes <= bp_max_bytes
                && !item.min_fw.is_empty()
                && !my_fw.is_empty()
                && backport::fw_version_to_u32(&item.min_fw) > backport::fw_version_to_u32(&my_fw);

            if needs_auto_bp {
                {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(it) = g.queue.iter_mut().find(|x| x.id == item.id) {
                        it.status = "BACKPORTING".into();
                        it.message = format!("Auto-backport -> {my_fw}");
                    }
                }
                self.push_state();
                let orig = serve_path.clone();
                let tfw = my_fw.clone();
                let bp_out_dir = std::env::temp_dir().join("STORM_BP_AUTO").join(&item.id);
                if let Ok(Ok((bp_p, _))) = tokio::task::spawn_blocking(move || {
                    backport::backport_pkg(&orig, &tfw, &bp_out_dir, "", None, true)
                }).await {
                    if bp_p.exists() {
                        self.log("INFO", &format!("Auto-backport ready for {}: {}", item.file_name, bp_p.display()));
                        serve_path = bp_p.clone();
                        temp_bp_path = Some(bp_p);
                    }
                }
            }

            let url = srv.url_for(&local_ip, &item.id, &serve_path);
            {
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(it) = g.queue.iter_mut().find(|x| x.id == item.id) {
                    it.status = "INSTALLING".into();
                }
            }
            self.push_state();

            let res = ps4_client::send_install_job(
                &console,
                &url,
                &item.title,
                &item.content_id,
                &item.category,
                item.size_bytes,
                icon.as_deref(),
                &transport,
            )
            .await;

            match res {
                Ok((via, tid)) => {
                    self.log("INFO", &format!("Sent {} via {via} (task={tid:?})", item.title));
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(it) = g.queue.iter_mut().find(|x| x.id == item.id) {
                        it.status = "INSTALLED".into();
                        it.progress = 100.0;
                        it.task_id = tid;
                        it.message = format!("{via}");
                    }
                    drop(g);
                    if delete_after {
                        let _ = fs::remove_file(&item.path);
                    }
                }
                Err(e) => {
                    self.log("ERROR", &format!("Send failed for {}: {e}", item.title));
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(it) = g.queue.iter_mut().find(|x| x.id == item.id) {
                        it.status = "ERROR".into();
                        it.message = e.to_string();
                    }
                }
            }
            if cleanup_bp {
                if let Some(tp) = temp_bp_path {
                    let _ = fs::remove_file(tp);
                }
            }
            self.push_state();
        }
    }

    async fn run_pipeline_job(
        &self,
        job_id: String,
        source: String,
        url: String,
        kind: String,
        delete_after: bool,
        auto_install: bool,
        cancel: Arc<AtomicBool>,
    ) {
        let (dl_dir, ex_dir, conns, extract_profile, auto_extract, cookie) = {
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
            )
        };

        self.set_job_stage(&job_id, "downloading", 0.0, "");

        let downloaded_files: Result<Vec<PathBuf>> = if kind == "magnet" || url.starts_with("magnet:") {
            let ctrl = self.clone();
            let jid = job_id.clone();
            torrent_engine::download_builtin_torrent(&url, None, &dl_dir, move |d, t, sp, _| {
                let pct = if t > 0 { (d as f32 / t as f32) * 100.0 } else { 0.0 };
                ctrl.update_job_progress(&jid, d, t, sp, pct);
            })
            .await
        } else if kind == "torrent" {
            let client = portals::portal_client(&cookie).unwrap_or_default();
            match client.get(&url).send().await {
                Ok(resp) => match resp.bytes().await {
                    Ok(bytes) => {
                        let ctrl = self.clone();
                        let jid = job_id.clone();
                        torrent_engine::download_builtin_torrent(&url, Some(bytes.to_vec()), &dl_dir, move |d, t, sp, _| {
                            let pct = if t > 0 { (d as f32 / t as f32) * 100.0 } else { 0.0 };
                            ctrl.update_job_progress(&jid, d, t, sp, pct);
                        })
                        .await
                    }
                    Err(e) => Err(e.into()),
                },
                Err(e) => Err(e.into()),
            }
        } else {
            let client = portals::portal_client(&cookie).unwrap_or_default();
            let direct = rutracker::resolve_cloud_direct_url(&client, &url).await.unwrap_or_else(|_| url.clone());
            let fname = url.rsplit('/').next().unwrap_or("download.bin").split('?').next().unwrap_or("download.bin");
            let dest = dl_dir.join(if fname.is_empty() { "download.bin" } else { fname });
            let ctrl = self.clone();
            let jid = job_id.clone();
            portals::download_segmented_http(&direct, &dest, conns, &cookie, cancel.clone(), move |d, t| {
                let pct = if t > 0 { (d as f32 / t as f32) * 100.0 } else { 0.0 };
                ctrl.update_job_progress(&jid, d, t, 0, pct);
            })
            .await
            .map(|p| vec![p])
        };

        let files = match downloaded_files {
            Ok(f) => f,
            Err(e) => {
                self.set_job_stage(&job_id, "error", 0.0, &e.to_string());
                return;
            }
        };

        self.set_job_stage(&job_id, "extracting", 0.0, "");
        let ex_res = tokio::task::spawn_blocking(move || {
            pipeline::process_downloaded_files(&files, &ex_dir, &extract_profile, auto_extract, delete_after, cancel)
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

        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(j) = g.pipeline_jobs.iter_mut().find(|x| x.id == job_id) {
                j.stage = "done".into();
                j.progress = 100.0;
                j.output_files = pkg_strs;
            }
        }
        if delete_after {
            let _ = fs::remove_dir_all(&dl_dir);
        }
        self.push_state();
    }

    fn set_job_stage(&self, id: &str, stage: &str, progress: f32, err: &str) {
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(j) = g.pipeline_jobs.iter_mut().find(|x| x.id == id) {
                j.stage = stage.into();
                j.progress = progress;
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
