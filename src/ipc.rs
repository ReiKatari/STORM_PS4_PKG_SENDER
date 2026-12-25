//! Unified IPC controller shared identically by Windows WebView2 and Android JNI shells.
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::archive::fast_extract::extract_archive_fast;
use crate::archive::scheduler::ResourceProfile;
use crate::models::{
    ALL_PS4_FIRMWARES, APP_NAME, APP_VERSION, AppSettings, ConsoleProfile, InstalledAppInfo,
    PipelineJob, PkgItem, UserEvent,
};
use crate::services::http_pkg_server::{local_lan_ip_for, HttpPkgServer, PkgSource, SplitPkgReader, VirtualPkgEntry, ZipSliceReader};
use crate::services::{backport, ftp_client, goldhen, goldhen_hub, patches, pipeline, pkg, portals, ps4_client, ps4_tools, rutracker, saves, torrent_engine, updater};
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
    fn open_kofi_goldhen(&self, _tag: String, url: String) {
        self.open_external(url);
    }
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
    pub installed_apps: HashMap<String, InstalledAppInfo>,
    pub patches_cache: HashMap<String, patches::OfficialPatchInfo>,
    pub pipeline_jobs: Vec<PipelineJob>,
    pub job_cancels: HashMap<String, Arc<AtomicBool>>,
    pub queue_paused: Arc<AtomicBool>,
    pub queue_cancelled: Arc<AtomicBool>,
    pub item_controls: HashMap<String, (Arc<AtomicBool>, Arc<AtomicBool>)>,
    pub klog_stop: Option<Arc<AtomicBool>>,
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
                job_cancels: HashMap::new(),
                queue_paused: Arc::new(AtomicBool::new(false)),
                queue_cancelled: Arc::new(AtomicBool::new(false)),
                item_controls: HashMap::new(),
                klog_stop: None,
                logs: Vec::new(),
                http_server,
            })),
            host,
            rt,
        };
        ctrl.log("INFO", &format!("{APP_NAME} {APP_VERSION} started ({})", ctrl.host.platform()));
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

    pub fn recompute_all_advisories(&self) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let console_fw = g.settings.active_console()
            .map(|c| c.firmware.clone())
            .filter(|f| !f.trim().is_empty())
            .unwrap_or_else(|| g.settings.my_firmware.clone());
        let auto_bp = g.settings.auto_backport_small;
        let auto_bp_max_bytes = g.settings.auto_backport_max_mb.saturating_mul(1024 * 1024);
        let base_tids: std::collections::HashSet<String> = g.queue
            .iter()
            .filter(|x| x.category == "GAME" && !x.title_id.is_empty() && x.title_id != "Unknown")
            .map(|x| x.title_id.to_ascii_uppercase())
            .collect();
        let installed = g.installed_apps.clone();
        let patches_map = g.patches_cache.clone();
        for item in &mut g.queue {
            let tid = item.title_id.to_ascii_uppercase();
            patches::compute_item_advisories(
                item,
                &base_tids,
                &installed,
                patches_map.get(&tid),
                &console_fw,
                auto_bp,
                auto_bp_max_bytes,
            );
        }
        patches::detect_queue_intelligence(&mut g.queue);
        if let Some(ref srv) = g.http_server {
            srv.clear_catalog();
            for it in &g.queue {
                let src = match it.source_kind.as_str() {
                    "split" => {
                        let pts: Vec<(PathBuf, u64)> = it.split_parts.iter()
                            .filter_map(|p| fs::metadata(p).ok().map(|m| (PathBuf::from(p), m.len())))
                            .collect();
                        PkgSource::SplitFiles(pts)
                    }
                    "zip_store" => PkgSource::ZipStoreEntry {
                        archive: PathBuf::from(&it.path),
                        data_offset: it.archive_entry_offset,
                        data_len: it.archive_entry_size,
                    },
                    "proxy_url" => PkgSource::ProxyUrl {
                        url: it.proxy_url.clone(),
                        total_len: it.size_bytes,
                        cookie: String::new(),
                    },
                    _ => PkgSource::File(PathBuf::from(&it.path)),
                };
                srv.set_catalog_entry(VirtualPkgEntry {
                    id: it.id.clone(),
                    title: if !it.alias.is_empty() { it.alias.clone() } else { it.title.clone() },
                    title_id: it.title_id.clone(),
                    category: it.category.clone(),
                    file_name: it.file_name.clone(),
                    total_bytes: it.size_bytes,
                    source: src,
                });
            }
        }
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
        safe_settings.pshome_cookie = String::new();
        safe_settings.rutracker_cookie = String::new();
        safe_settings.rutracker_cf_clearance = String::new();
        safe_settings.dlps_cookie = String::new();
        let installed_list: Vec<InstalledAppInfo> = g.installed_apps.values().cloned().collect();
        let is_portable = g.paths.is_portable;
        let queue_c = g.queue.clone();
        let pipe_c = g.pipeline_jobs.clone();
        let logs_c: Vec<String> = g.logs.iter().rev().take(120).cloned().collect();
        let patches_c = g.patches_cache.clone();
        let rt_idx_count = rutracker::cached_offline_index_len();
        drop(g);

        json!({
            "appName": APP_NAME,
            "version": APP_VERSION,
            "platform": self.host.platform(),
            "httpServerPort": http_port,
            "isPortable": is_portable,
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
        let mut zip_files = Vec::new();
        for raw in paths {
            let p = PathBuf::from(&raw);
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if p.is_file() && ext == "pkg" {
                pkg_files.push(p);
            } else if p.is_file() && ext == "zip" {
                zip_files.push(p);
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

        // Detect Split-PKG sets (`foo_0.pkg`, `foo_1.pkg`, ...) and group them virtually
        let re_split = regex::Regex::new(r"^(.*)_(\d+)\.pkg$").unwrap();
        let mut split_groups: HashMap<String, Vec<(u32, PathBuf)>> = HashMap::new();
        let mut plain_files = Vec::new();
        for p in pkg_files {
            let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if let Some(c) = re_split.captures(fname) {
                let stem_key = p.parent().unwrap_or_else(|| Path::new(".")).join(&c[1]).to_string_lossy().to_string();
                let part_idx: u32 = c[2].parse().unwrap_or(0);
                split_groups.entry(stem_key).or_default().push((part_idx, p));
            } else {
                plain_files.push(p);
            }
        }
        let mut virtual_splits: Vec<(String, Vec<(PathBuf, u64)>)> = Vec::new();
        for (_key, mut parts) in split_groups {
            parts.sort_by_key(|(i, _)| *i);
            let is_split = parts.len() >= 2 && parts[0].0 == 0 && parts.windows(2).all(|w| w[1].0 == w[0].0 + 1);
            if is_split {
                let plist: Vec<(PathBuf, u64)> = parts.into_iter()
                    .filter_map(|(_, fp)| fs::metadata(&fp).ok().map(|m| (fp, m.len())))
                    .collect();
                if let Some((first_p, _)) = plist.first() {
                    let display = first_p.to_string_lossy().to_string();
                    virtual_splits.push((display, plist));
                }
            } else {
                for (_, fp) in parts {
                    plain_files.push(fp);
                }
            }
        }

        let mut missing_cover_tids = Vec::<String>::new();
        let icons_cache_dir = {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let cache_dir = g.paths.icons_cache_dir.clone();

            let mut push_meta = |meta: pkg::PkgMetadata, icon_opt: Option<Vec<u8>>, source_kind: String, split_parts: Vec<String>, arc_off: u64, arc_sz: u64, proxy_url: String| {
                let ps = meta.path.clone();
                if g.queue.iter().any(|x| x.path.eq_ignore_ascii_case(&ps) && x.file_name == meta.file_name) {
                    return;
                }
                let id = format!("{:08x}", rand::random::<u32>());
                let mut icon_bytes = icon_opt;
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
                let err_info = if !meta.valid { ps4_tools::decode_ps4_error(&meta.validation_error) } else { None };
                g.queue.push(PkgItem {
                    id,
                    path: ps,
                    file_name: meta.file_name,
                    title: meta.title,
                    title_id: meta.title_id,
                    content_id: meta.content_id,
                    version: meta.version,
                    app_ver: meta.app_ver,
                    pkg_ver: meta.pkg_ver,
                    sdk_ver: meta.sdk_ver,
                    creation_date: meta.creation_date,
                    region: meta.region,
                    category: meta.category,
                    sfo_category: meta.sfo_category,
                    min_fw: meta.min_fw,
                    languages: meta.languages,
                    has_rus: meta.has_rus,
                    is_fpkg: meta.is_fpkg,
                    parental_level: meta.parental_level,
                    vr_support: meta.vr_support,
                    pro_enhanced: meta.pro_enhanced,
                    hdr_support: meta.hdr_support,
                    keystone_present: meta.keystone_present,
                    keystone_sha256: meta.keystone_sha256,
                    source_kind,
                    split_parts,
                    archive_entry_offset: arc_off,
                    archive_entry_size: arc_sz,
                    proxy_url,
                    marriage_status: "unknown".into(),
                    marriage_note: String::new(),
                    queue_warnings: Vec::new(),
                    error_code: err_info.as_ref().map(|e| e.code.clone()).unwrap_or_default(),
                    error_hint: err_info.as_ref().map(|e| e.fix.clone()).unwrap_or_default(),
                    installed_status: "none".into(),
                    installed_ver: String::new(),
                    latest_patch_ver: String::new(),
                    latest_patch_fw: String::new(),
                    latest_patch_size: 0,
                    backport_hint: "unknown".into(),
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
            };

            for p in plain_files {
                let Ok(meta) = pkg::parse_pkg_metadata(&p) else { continue };
                let icon_bytes = pkg::extract_pkg_icon_png(&p);
                push_meta(meta, icon_bytes, "file".into(), Vec::new(), 0, 0, String::new());
            }
            for (disp, plist) in virtual_splits {
                let total_sz: u64 = plist.iter().map(|(_, s)| *s).sum();
                let fname = Path::new(&disp).file_name().and_then(|n| n.to_str()).unwrap_or("split.pkg").to_string();
                let mut reader = SplitPkgReader::new(plist.clone());
                if let Ok(meta) = pkg::parse_pkg_metadata_from_reader(&mut reader, total_sz, &disp, &fname) {
                    let parts_str: Vec<String> = plist.into_iter().map(|(fp, _)| fp.to_string_lossy().to_string()).collect();
                    push_meta(meta, None, "split".into(), parts_str, 0, 0, String::new());
                }
            }
            // Zero-Temp Store-ZIP streaming: detect uncompressed `.pkg` entries inside `.zip`
            for zp in zip_files {
                if let Ok(zf) = fs::File::open(&zp) {
                    if let Ok(mut arc) = zip::ZipArchive::new(zf) {
                        for i in 0..arc.len() {
                            if let Ok(entry) = arc.by_index(i) {
                                let en = entry.name().to_string();
                                if en.to_ascii_lowercase().ends_with(".pkg") && entry.compression() == zip::CompressionMethod::Stored {
                                    let d_off = entry.data_start();
                                    let d_sz = entry.size();
                                    drop(entry);
                                    if let Ok(mut sr) = ZipSliceReader::open(&zp, d_off, d_sz) {
                                        let fname = en.rsplit('/').next().unwrap_or(&en).to_string();
                                        let disp = zp.to_string_lossy().to_string();
                                        if let Ok(meta) = pkg::parse_pkg_metadata_from_reader(&mut sr, d_sz, &disp, &fname) {
                                            push_meta(meta, None, "zip_store".into(), Vec::new(), d_off, d_sz, String::new());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            g.queue.sort_by_key(|i| {
                let pin_rank = if i.pinned { 0 } else { 1 };
                let cat_rank = match i.category.as_str() { "GAME" => 0, "UPDATE" => 1, "DLC" => 2, "THEME" => 3, _ => 4 };
                (pin_rank, cat_rank, i.title.to_lowercase())
            });
            cache_dir
        };

        if added > 0 {
            self.recompute_all_advisories();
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

    pub fn icons_cache_dir(&self) -> PathBuf {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).paths.icons_cache_dir.clone()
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
                if let Some(v) = payload.get("language").and_then(|x| x.as_str()) { g.settings.language = storage::normalize_setting_lang(v); }
                if let Some(v) = payload.get("theme").and_then(|x| x.as_str()) { g.settings.theme = v.to_string(); }
                if let Some(v) = payload.get("accent").and_then(|x| x.as_str()) { g.settings.accent = v.to_string(); }
                if let Some(v) = payload.get("font").and_then(|x| x.as_str()) { g.settings.font = v.to_string(); }
                if let Some(v) = payload.get("uiScale").and_then(|x| x.as_u64()) { g.settings.ui_scale = (v as u32).clamp(75, 200); }
                if let Some(v) = payload.get("uiScaleMode").and_then(|x| x.as_str()) { g.settings.ui_scale_mode = if v == "manual" { "manual".into() } else { "auto".into() }; }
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
                if let Some(v) = payload.get("stormTorrentPin").and_then(|x| x.as_str()) { g.settings.storm_torrent_pin = v.trim().to_string(); }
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
                if let Some(v) = payload.get("torznabApiKey").and_then(|x| x.as_str()) { g.settings.torznab_api_key = v.to_string(); }
                if let Some(v) = payload.get("activeConsoleId").and_then(|x| x.as_str()) { g.settings.active_console_id = v.to_string(); }
                if let Some(arr) = payload.get("consoles").and_then(|x| x.as_array()) {
                    if let Ok(parsed) = serde_json::from_value::<Vec<ConsoleProfile>>(Value::Array(arr.clone())) {
                        g.settings.consoles = parsed;
                    }
                }
                let _ = storage::save_settings(&g.paths, &g.settings);
                drop(g);
                self.recompute_all_advisories();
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
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                for c in &found {
                    if let Some(existing) = g.settings.consoles.iter_mut().find(|x| x.ip == c.ip) {
                        existing.model = if !c.model.is_empty() { c.model.clone() } else { existing.model.clone() };
                        existing.firmware = if !c.firmware.is_empty() { c.firmware.clone() } else { existing.firmware.clone() };
                        existing.hen = if !c.hen.is_empty() { c.hen.clone() } else { existing.hen.clone() };
                        existing.storage_free_gb = c.storage_free_gb;
                        existing.storage_total_gb = c.storage_total_gb;
                        existing.cpu_temp_c = c.cpu_temp_c;
                        existing.soc_temp_c = c.soc_temp_c;
                        existing.default_volume = c.default_volume.clone();
                        existing.volumes = c.volumes.clone();
                        existing.storm_active = c.storm_active;
                        existing.pkgflow_active = c.pkgflow_active;
                        existing.rpi_active = c.rpi_active;
                        existing.ftp_active = c.ftp_active;
                        existing.payload_active = c.payload_active;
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
                            custom_port: 0,
                            preferred_transport: "auto".into(),
                            model: c.model.clone(),
                            firmware: c.firmware.clone(),
                            hen: c.hen.clone(),
                            last_seen: chrono::Local::now().format("%d.%m.%Y %H:%M").to_string(),
                            storage_free_gb: c.storage_free_gb,
                            storage_total_gb: c.storage_total_gb,
                            cpu_temp_c: c.cpu_temp_c,
                            soc_temp_c: c.soc_temp_c,
                            default_volume: c.default_volume.clone(),
                            volumes: c.volumes.clone(),
                            storm_active: c.storm_active,
                            pkgflow_active: c.pkgflow_active,
                            rpi_active: c.rpi_active,
                            ftp_active: c.ftp_active,
                            payload_active: c.payload_active,
                        });
                        if g.settings.active_console_id.is_empty() {
                            g.settings.active_console_id = id;
                        }
                    }
                }
                let _ = storage::save_settings(&g.paths, &g.settings);
                drop(g);
                self.recompute_all_advisories();
                self.push_state();
                IpcResponse::ok(json!(found))
            }

            "add_console_manual" => {
                let ip = s("ip");
                let name = s("name");
                let custom_port = payload.get("customPort").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
                let ftp_port = payload.get("ftpPort").and_then(|v| v.as_u64()).unwrap_or(2121) as u16;
                let payload_port = payload.get("payloadPort").and_then(|v| v.as_u64()).unwrap_or(9090) as u16;
                let fw_override = s("firmware");
                if ip.trim().is_empty() { return IpcResponse::err("IP is required"); }
                let info = ps4_client::probe_console_with_port(ip.trim(), if custom_port > 0 { Some(custom_port) } else { None }).await;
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
                    ftp_port: if ftp_port == 0 { 2121 } else { ftp_port },
                    payload_port: if payload_port == 0 { 9090 } else { payload_port },
                    custom_port,
                    preferred_transport: if custom_port > 0 { "manual".into() } else { "auto".into() },
                    model: info.model.clone(),
                    firmware: if !info.firmware.is_empty() { info.firmware.clone() } else { fw_override },
                    hen: info.hen.clone(),
                    last_seen: chrono::Local::now().format("%d.%m.%Y %H:%M").to_string(),
                    storage_free_gb: info.storage_free_gb,
                    storage_total_gb: info.storage_total_gb,
                    cpu_temp_c: info.cpu_temp_c,
                    soc_temp_c: info.soc_temp_c,
                    default_volume: info.default_volume.clone(),
                    volumes: info.volumes.clone(),
                    storm_active: info.storm_active,
                    pkgflow_active: info.pkgflow_active,
                    rpi_active: info.rpi_active,
                    ftp_active: info.ftp_active,
                    payload_active: info.payload_active,
                });
                if custom_port > 0 { g.settings.manual_port = custom_port; }
                g.settings.active_console_id = id;
                let _ = storage::save_settings(&g.paths, &g.settings);
                drop(g);
                self.recompute_all_advisories();
                self.push_state();
                IpcResponse::ok(json!(info))
            }

            "update_console_profile" => {
                let ip = s("ip");
                let custom_port = payload.get("customPort").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
                let ftp_port = payload.get("ftpPort").and_then(|v| v.as_u64()).unwrap_or(2121) as u16;
                let payload_port = payload.get("payloadPort").and_then(|v| v.as_u64()).unwrap_or(9090) as u16;
                let fw = s("firmware");
                let model = s("model");
                let pref = s("preferredTransport");
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                let active_id = g.settings.active_console_id.clone();
                if let Some(c) = g.settings.consoles.iter_mut().find(|c| c.id == active_id || (!ip.is_empty() && c.ip == ip)) {
                    if !ip.trim().is_empty() { c.ip = ip.trim().to_string(); }
                    c.custom_port = custom_port;
                    if ftp_port > 0 { c.ftp_port = ftp_port; }
                    if payload_port > 0 { c.payload_port = payload_port; }
                    if !fw.is_empty() { c.firmware = fw; }
                    if !model.is_empty() { c.model = model; }
                    if !pref.is_empty() { c.preferred_transport = pref; }
                } else if !ip.trim().is_empty() {
                    let id = format!("ps4-{}", ip.trim().replace('.', "-"));
                    g.settings.consoles.push(ConsoleProfile {
                        id: id.clone(),
                        name: format!("PS4 ({})", ip.trim()),
                        ip: ip.trim().to_string(),
                        storm_port: 12813,
                        rpi_port: 12800,
                        pkgflow_port: 12801,
                        ftp_port: if ftp_port == 0 { 2121 } else { ftp_port },
                        payload_port: if payload_port == 0 { 9090 } else { payload_port },
                        custom_port,
                        preferred_transport: if !pref.is_empty() { pref } else if custom_port > 0 { "manual".into() } else { "auto".into() },
                        model: if model.is_empty() { "PS4".into() } else { model },
                        firmware: fw,
                        hen: String::new(),
                        last_seen: chrono::Local::now().format("%d.%m.%Y %H:%M").to_string(),
                        ..Default::default()
                    });
                    g.settings.active_console_id = id;
                }
                g.settings.manual_port = custom_port;
                let _ = storage::save_settings(&g.paths, &g.settings);
                drop(g);
                self.recompute_all_advisories();
                self.push_state();
                IpcResponse::ok(json!({ "updated": true }))
            }

            "run_diagnostics" => {
                let ip = self.active_ip(&s("ip"));
                let (local_ip, port, mp) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (local_lan_ip_for(&ip), g.http_server.as_ref().map(|s| s.port).unwrap_or(0), g.settings.manual_port)
                };
                let bench_url = if port > 0 { Some(format!("http://{local_ip}:{port}/bench/4")) } else { None };
                let diag = ps4_client::run_diagnostics(&ip, bench_url.as_deref(), if mp > 0 { Some(mp) } else { None }).await;
                let advice = ps4_tools::analyze_network_bottleneck(diag.bench_mbps);
                IpcResponse::ok(json!({
                    "diagnostics": diag,
                    "networkAdvice": advice,
                    "ip": diag.ip,
                    "storm12813": diag.storm_12813,
                    "pkgflow12801": diag.pkgflow_12801,
                    "rpi12800": diag.rpi_12800,
                    "ftp2121": diag.ftp_2121,
                    "payload9090": diag.payload_9090,
                    "customPort": diag.custom_port,
                    "customPortOpen": diag.custom_port_open,
                    "bestTransport": diag.best_transport,
                    "bestPort": diag.best_port,
                    "benchMbps": diag.bench_mbps,
                    "model": diag.model,
                    "firmware": diag.firmware,
                    "hen": diag.hen,
                    "version": diag.version,
                }))
            }

            "sync_installed_apps" => {
                let ip = self.active_ip(&s("ip"));
                if ip.is_empty() { return IpcResponse::err("PS4 offline"); }
                let (mp, fp) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let c = g.settings.consoles.iter().find(|x| x.ip == ip);
                    (
                        if g.settings.manual_port > 0 { Some(g.settings.manual_port) } else { c.and_then(|x| if x.custom_port > 0 { Some(x.custom_port) } else { None }) },
                        c.map(|x| x.ftp_port).unwrap_or(g.settings.manual_ftp_port),
                    )
                };
                match ps4_client::scan_installed_apps_full(&ip, mp, fp).await {
                    Ok(map) => {
                        let count = map.len();
                        {
                            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                            g.installed_apps = map;
                        }
                        self.recompute_all_advisories();
                        self.push_state();
                        IpcResponse::ok(json!({ "count": count }))
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }

            "check_queue_versions" => {
                let (tids, cache_path) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let mut uniq: Vec<String> = Vec::new();
                    for it in &g.queue {
                        let tid = it.title_id.to_ascii_uppercase();
                        if tid.starts_with("CUSA") && tid.len() == 9 && !uniq.contains(&tid) {
                            uniq.push(tid);
                        }
                    }
                    (uniq, g.paths.root_dir.join("patches_cache.json"))
                };
                let mut fetched = 0usize;
                let mut updated = Vec::new();
                for tid in tids {
                    if let Ok(Some(info)) = patches::fetch_official_patch(&tid, &cache_path).await {
                        updated.push((tid, info));
                        fetched += 1;
                    }
                }
                {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    for (tid, info) in updated {
                        g.patches_cache.insert(tid, info);
                    }
                }
                self.recompute_all_advisories();
                self.push_state();
                IpcResponse::ok(json!({ "checked": fetched }))
            }

            "console_launch_app" => {
                let ip = self.active_ip(&s("ip"));
                let tid = s("titleId");
                let mp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_port;
                match ps4_client::launch_app(&ip, if mp > 0 { Some(mp) } else { None }, &tid).await {
                    Ok(v) => IpcResponse::ok(v),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "goldhen_list" => {
                let dir = self.inner.lock().unwrap_or_else(|e| e.into_inner()).paths.root_dir.clone();
                match goldhen::list_official_releases(&dir).await {
                    Ok(list) => IpcResponse::ok(json!({ "releases": list, "kofiUrl": goldhen::SISTRO_OFFICIAL_KOFI_URL, "repoUrl": goldhen::GOLDHEN_REPO_URL })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "goldhen_download" => {
                let tag = s("tag");
                let url = s("downloadUrl");
                let asset = s("assetName");
                let dir = self.inner.lock().unwrap_or_else(|e| e.into_inner()).paths.root_dir.clone();
                match goldhen::download_and_extract_goldhen(&tag, &url, &asset, &dir).await {
                    Ok(res) => {
                        self.log("INFO", &format!("GoldHEN {} downloaded (SHA-256: {})", res.version, res.sha256));
                        IpcResponse::ok(json!(res))
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }

            "goldhen_inject" => {
                let ip = self.active_ip(&s("ip"));
                if ip.is_empty() { return IpcResponse::err("PS4 offline"); }
                let path = s("path");
                let def_port = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_payload_port;
                let port = payload.get("port").and_then(|v| v.as_u64()).unwrap_or(def_port as u64) as u16;
                match ps4_client::inject_custom_payload(&ip, if port == 0 { 9090 } else { port }, Path::new(&path)).await {
                    Ok(n) => {
                        self.log("INFO", &format!("GoldHEN payload injected to {ip}:{port} ({n} bytes)"));
                        IpcResponse::ok(json!({ "bytesSent": n, "port": port }))
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }

            "goldhen_export_bin" => {
                let bin_path = s("path");
                let dest_dir = s("destDir");
                let target_dir = if dest_dir.trim().is_empty() {
                    self.inner.lock().unwrap_or_else(|e| e.into_inner()).paths.root_dir.join("GoldHEN")
                } else { PathBuf::from(&dest_dir) };
                match goldhen::export_goldhen_bin(Path::new(&bin_path), &target_dir) {
                    Ok(out) => IpcResponse::ok(json!({ "outputPath": out.to_string_lossy() })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "goldhen_import_archive" => {
                let tag = s("tag");
                let src = s("path");
                let dir = self.inner.lock().unwrap_or_else(|e| e.into_inner()).paths.root_dir.clone();
                let res = tokio::task::spawn_blocking(move || goldhen::import_goldhen_archive(&tag, Path::new(&src), &dir)).await;
                match res {
                    Ok(Ok(info)) => {
                        self.log("INFO", &format!("GoldHEN {} imported (SHA-256: {})", info.version, info.sha256));
                        self.host.emit_event(UserEvent::GoldHenUpdated);
                        IpcResponse::ok(json!(info))
                    }
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "goldhen_open_kofi_download" => {
                let tag = s("tag");
                let url = s("url");
                if !goldhen::is_official_goldhen_url(&url) {
                    return IpcResponse::err("Blocked unofficial GoldHEN URL");
                }
                self.host.open_kofi_goldhen(tag, url);
                IpcResponse::ok(json!({ "opened": true }))
            }

            "extract_passcode" => {
                let path = s("path");
                let res = tokio::task::spawn_blocking(move || backport::extract_passcode_from_base_pkg(Path::new(&path))).await;
                match res {
                    Ok(Ok(pass)) => IpcResponse::ok(json!({ "passcode": pass })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "backport_pkg_multi" => {
                let pkg_path = s("path");
                let fws: Vec<String> = payload.get("targetFws").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                let out_dir = s("outDir");
                let passcode = s("passcode");
                let new_title = s("newTitle");
                let cleanup = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.cleanup_backport_temp;
                let host = self.host.clone();
                let res = tokio::task::spawn_blocking(move || {
                    let p = PathBuf::from(&pkg_path);
                    let od = if out_dir.is_empty() { p.parent().unwrap_or_else(|| Path::new(".")).join("backports") } else { PathBuf::from(&out_dir) };
                    let nt = if new_title.trim().is_empty() { None } else { Some(new_title.as_str()) };
                    backport::backport_pkg_multi_with_progress(&p, &fws, &od, &passcode, nt, cleanup, move |pct, stage| {
                        host.emit_event(UserEvent::BackportProgress { percent: pct, stage: stage.to_string() });
                    })
                }).await;
                match res {
                    Ok(Ok(items)) => IpcResponse::ok(json!({
                        "results": items.into_iter().map(|(fw, op, n)| json!({ "fw": fw, "outputPath": op.to_string_lossy(), "elfPatches": n })).collect::<Vec<_>>()
                    })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "save_pkg_sfo_inplace" => {
                let path = s("path");
                let mut updates: Vec<(String, String)> = Vec::new();
                if let Some(arr) = payload.get("updates").and_then(|v| v.as_array()) {
                    for row in arr {
                        let k = row.get("key").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                        let v = row.get("value").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        if !k.is_empty() { updates.push((k, v)); }
                    }
                } else if let Some(obj) = payload.get("updates").and_then(|v| v.as_object()) {
                    for (k, v) in obj {
                        updates.push((k.clone(), v.as_str().map(String::from).unwrap_or_else(|| v.to_string())));
                    }
                }
                let p_check = path.clone();
                let res = tokio::task::spawn_blocking(move || {
                    pkg::patch_pkg_sfo_inplace(Path::new(&path), &updates)
                }).await;
                match res {
                    Ok(Ok(n)) => {
                        if let Ok(meta) = pkg::parse_pkg_metadata(Path::new(&p_check)) {
                            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                            if let Some(it) = g.queue.iter_mut().find(|x| x.path == p_check) {
                                it.title = meta.title;
                                it.version = meta.version;
                                it.app_ver = meta.app_ver;
                                it.min_fw = meta.min_fw;
                            }
                            drop(g);
                            self.push_state();
                        }
                        IpcResponse::ok(json!({ "updated": n }))
                    }
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "rename_pkg_file" => {
                let id = s("id");
                let new_name = s("newName");
                let old_path = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    g.queue.iter().find(|x| x.id == id).map(|x| x.path.clone()).unwrap_or_else(|| s("path"))
                };
                match pkg::rename_pkg_file_on_disk(Path::new(&old_path), &new_name) {
                    Ok(new_p) => {
                        let new_s = new_p.to_string_lossy().to_string();
                        let new_fn = new_p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                        if let Some(it) = g.queue.iter_mut().find(|x| x.id == id || x.path == old_path) {
                            it.path = new_s.clone();
                            it.file_name = new_fn.clone();
                        }
                        drop(g);
                        self.push_state();
                        IpcResponse::ok(json!({ "path": new_s, "fileName": new_fn }))
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }

            "extract_pkg_icon_file" => {
                let id = s("id");
                let (pkg_path, cached) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let it = g.queue.iter().find(|x| x.id == id);
                    (it.map(|x| x.path.clone()).unwrap_or_default(), g.pkg_icons.get(&id).cloned())
                };
                let bytes = cached.or_else(|| pkg::extract_pkg_icon_png(Path::new(&pkg_path)));
                let Some(png) = bytes else { return IpcResponse::err("Icon not found in PKG"); };
                let p = PathBuf::from(&pkg_path);
                let out = p.parent().unwrap_or_else(|| Path::new(".")).join(format!("{}_icon0.png", p.file_stem().and_then(|x| x.to_str()).unwrap_or("game")));
                match fs::write(&out, png) {
                    Ok(()) => IpcResponse::ok(json!({ "outputPath": out.to_string_lossy() })),
                    Err(e) => IpcResponse::err(e),
                }
            }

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
                    let fp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_ftp_port;
                    tokio::task::spawn_blocking(move || -> Result<Vec<u8>> {
                        let mut ftp = ftp_client::FtpClient::connect(&ip, if fp == 0 { 2121 } else { fp }, 6)?;
                        let data = ftp.read_bytes(&path, 8 * 1024 * 1024)?;
                        ftp.quit();
                        Ok(data)
                    }).await.unwrap_or_else(|e| Err(e.into()))
                } else {
                    fs::read(&path).map_err(|e| e.into())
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

            "app_telemetry" => IpcResponse::ok(self.read_telemetry_json()),

            "force_quit" => {
                self.host.emit_event(UserEvent::TrayExit);
                IpcResponse::ok(json!({}))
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
                let mp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_port;
                match ps4_client::fetch_system_snapshot(&ip, if mp > 0 { Some(mp) } else { None }).await {
                    Ok(v) => IpcResponse::ok(v),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "console_apps" => {
                let ip = self.active_ip(&s("ip"));
                let mp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_port;
                match ps4_client::fetch_installed_apps(&ip, if mp > 0 { Some(mp) } else { None }).await {
                    Ok(v) => IpcResponse::ok(v),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "console_app_details" => {
                let ip = self.active_ip(&s("ip"));
                let mp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_port;
                match ps4_client::fetch_app_details(&ip, if mp > 0 { Some(mp) } else { None }, &s("titleId")).await {
                    Ok(v) => IpcResponse::ok(v),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "console_remove_component" => {
                let ip = self.active_ip(&s("ip"));
                let mp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_port;
                match ps4_client::remove_component(&ip, if mp > 0 { Some(mp) } else { None }, &s("titleId"), &s("kind"), &s("componentId")).await {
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
                let include_trophies = b("includeTrophies", false);
                let (ftp_port, dest) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let fp = g.settings.consoles.iter().find(|c| c.ip == ip).map(|c| c.ftp_port).unwrap_or(2121);
                    (fp, PathBuf::from(&g.settings.save_backup_dir))
                };
                match saves::backup_saves(&ip, ftp_port, selected, &dest, as_zip, include_trophies).await {
                    Ok(out) => IpcResponse::ok(json!({ "path": out.to_string_lossy() })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "saves_transfer" => {
                let src_ip = self.active_ip(&s("sourceIp"));
                let dst_ip = s("targetIp");
                let target_uid = s("targetUserId");
                let apollo = b("apolloStaging", false);
                let inject_ks = b("injectKeystone", false);
                let include_trophies = b("includeTrophies", false);
                let selected: Vec<saves::Ps4SaveEntry> = payload.get("saves").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                match saves::transfer_saves_console_to_console(&src_ip, 2121, &dst_ip, 2121, &target_uid, selected, apollo, inject_ks, include_trophies).await {
                    Ok((count, warning)) => IpcResponse::ok(json!({ "transferred": count, "warning": warning })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "saves_restore" => {
                let dst_ip = self.active_ip(&s("targetIp"));
                let backup_path = s("backupPath");
                let target_uid = s("targetUserId");
                let inject_ks = b("injectKeystone", false);
                match saves::restore_local_backup(&dst_ip, 2121, Path::new(&backup_path), &target_uid, inject_ks).await {
                    Ok((n, warning)) => IpcResponse::ok(json!({ "restored": n, "warning": warning })),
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
                let host = self.host.clone();
                let res = tokio::task::spawn_blocking(move || {
                    let p = PathBuf::from(&pkg_path);
                    let od = if out_dir.is_empty() { p.parent().unwrap_or_else(|| Path::new(".")).join("backports") } else { PathBuf::from(&out_dir) };
                    let nt = if new_title.trim().is_empty() { None } else { Some(new_title.as_str()) };
                    backport::backport_pkg_with_progress(&p, &target_fw, &od, &passcode, nt, cleanup, move |pct, stage| {
                        host.emit_event(UserEvent::BackportProgress { percent: pct, stage: stage.to_string() });
                    })
                }).await;
                match res {
                    Ok(Ok((op, n))) => IpcResponse::ok(json!({ "outputPath": op.to_string_lossy(), "elfPatches": n })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            // ---------- RuTracker PS4 ----------
            "rutracker_instant_search" => {
                let q = s("query");
                let rus_only = b("rusOnly", false);
                let limit = payload.get("limit").and_then(|v| v.as_u64()).unwrap_or(150) as usize;
                let hits = rutracker::search_ps4_instant(&q, rus_only, limit);
                IpcResponse::ok(json!({
                    "hits": hits,
                    "needsBrowser": false,
                    "live": false,
                    "indexTotal": rutracker::cached_offline_index_len(),
                }))
            }

            "rutracker_search" => {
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
                }))
            }

            "rutracker_refresh_index" => {
                let cache_dir = self.icons_cache_dir();
                match rutracker::refresh_ps4_index_live(&cache_dir).await {
                    Ok(total) => IpcResponse::ok(json!({ "total": total })),
                    Err(e) => IpcResponse::err(e),
                }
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
                let (mirror, ck, cf, ua, cache_dir) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.settings.rutracker_mirror.clone(),
                        storage::unprotect_secret(&g.settings.rutracker_cookie),
                        storage::unprotect_secret(&g.settings.rutracker_cf_clearance),
                        g.settings.rutracker_user_agent.clone(),
                        g.paths.icons_cache_dir.clone(),
                    )
                };
                match rutracker::fetch_torrent_bytes_fast(&tid, &ih, &mirror, &ck, &cf, &ua, &cache_dir).await {
                    Some(bytes) => {
                        let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
                        IpcResponse::ok(json!({ "size": bytes.len(), "base64": b64 }))
                    }
                    None => IpcResponse::err("torrent_fetch_failed"),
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

            // ---------- STORM TORRENT / qBittorrent / Torznab ----------
            "storm_torrent_probe" => {
                let (u, usr, pwd, pin) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.settings.storm_torrent_url.clone(),
                        g.settings.storm_torrent_user.clone(),
                        storage::unprotect_secret(&g.settings.storm_torrent_pass),
                        g.settings.storm_torrent_pin.clone(),
                    )
                };
                let probe = torrent_engine::storm_torrent_probe(&u, &usr, &pwd, &pin).await;
                IpcResponse::ok(json!(probe))
            }

            "storm_torrent_state" => {
                let (u, usr, pwd, pin) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.settings.storm_torrent_url.clone(),
                        g.settings.storm_torrent_user.clone(),
                        storage::unprotect_secret(&g.settings.storm_torrent_pass),
                        g.settings.storm_torrent_pin.clone(),
                    )
                };
                match torrent_engine::storm_torrent_state(&u, &usr, &pwd, &pin).await {
                    Ok(summary) => IpcResponse::ok(json!(summary)),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "storm_torrent_add" => {
                let mut src = s("url");
                let topic_id = s("topicId");
                let info_hash = s("infoHash");
                let title = s("title");
                let save_path = s("savePath");
                let (u, usr, pwd, pin, dl_dir, mirror, ck, cf, ua, cache_dir) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        g.settings.storm_torrent_url.clone(),
                        g.settings.storm_torrent_user.clone(),
                        storage::unprotect_secret(&g.settings.storm_torrent_pass),
                        g.settings.storm_torrent_pin.clone(),
                        g.settings.download_dir.clone(),
                        g.settings.rutracker_mirror.clone(),
                        storage::unprotect_secret(&g.settings.rutracker_cookie),
                        storage::unprotect_secret(&g.settings.rutracker_cf_clearance),
                        g.settings.rutracker_user_agent.clone(),
                        g.paths.icons_cache_dir.clone(),
                    )
                };
                let mut raw_bytes: Option<Vec<u8>> = None;
                if !topic_id.is_empty() || info_hash.len() == 40 {
                    raw_bytes = rutracker::fetch_torrent_bytes_fast(&topic_id, &info_hash, &mirror, &ck, &cf, &ua, &cache_dir).await;
                    if src.is_empty() && info_hash.len() == 40 {
                        src = rutracker::build_magnet_with_trackers(&info_hash, if title.is_empty() { "PS4 Game" } else { &title });
                    }
                } else if src.starts_with("http://") || src.starts_with("https://") {
                    if let Ok((200, b)) = crate::services::cf_bypass::smart_fetch_bytes(&src, &[], "", true, 8).await {
                        if b.starts_with(b"d") { raw_bytes = Some(b); }
                    }
                }
                let sp = if save_path.is_empty() { dl_dir } else { save_path };
                match torrent_engine::storm_torrent_add(&u, &usr, &pwd, &pin, &src, raw_bytes, &sp, "PS4", &["storm-ps4", "ps4"]).await {
                    Ok(()) => {
                        self.log("INFO", &format!("Added to STORM TORRENT: {}", if title.is_empty() { &src } else { &title }));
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
                        g.settings.storm_torrent_pin.clone(),
                    )
                };
                match torrent_engine::storm_torrent_action(&u, &usr, &pwd, &pin, &action, &hashes, delete_files).await {
                    Ok(()) => IpcResponse::ok(json!({ "ok": true })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "storm_torrent_import_pkg" => {
                let save_path = s("savePath");
                let content_path = s("contentPath");
                let delete_after = b("deleteAfter", false);
                let (ex_dir, profile) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (PathBuf::from(&g.settings.extract_dir), g.settings.extract_profile.clone())
                };
                let found = torrent_engine::storm_torrent_find_installable_files(&save_path, &content_path);
                if found.is_empty() {
                    return IpcResponse::err("No PKG or archive files found in torrent folder");
                }
                let res = tokio::task::spawn_blocking(move || {
                    pipeline::process_downloaded_files(&found, &ex_dir, &profile, true, delete_after, Arc::new(AtomicBool::new(false)))
                }).await;
                match res {
                    Ok(Ok(pkgs)) => {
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
                let mirror = {
                    let req_m = s("mirror");
                    if req_m == "sgw" || req_m == "github" { req_m }
                    else { self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.update_mirror.clone() }
                };
                let manual = b("manual", false);
                let info = updater::check_for_updates(is_android, &mirror).await;
                if manual || info.has_update {
                    self.host.emit_event(UserEvent::UpdateCheckDone(info.clone()));
                }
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

            // ---------- Zero-Temp Proxy URL Streaming ----------
            "add_proxy_pkg_url" => {
                let url = s("url");
                let title = s("title");
                let tid = s("titleId").to_ascii_uppercase();
                let cat = if s("category").is_empty() { "GAME".into() } else { s("category").to_ascii_uppercase() };
                if !(url.starts_with("http://") || url.starts_with("https://")) {
                    return IpcResponse::err("Valid http/https URL required");
                }
                let mut total_sz = payload.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                if total_sz == 0 {
                    if let Ok(client) = reqwest::Client::builder().timeout(std::time::Duration::from_secs(6)).build() {
                        if let Ok(resp) = client.head(&url).send().await {
                            total_sz = resp.content_length().unwrap_or(0);
                        }
                    }
                }
                let fname = url.rsplit('/').next().unwrap_or("stream.pkg").split('?').next().unwrap_or("stream.pkg").to_string();
                let id = format!("{:08x}", rand::random::<u32>());
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.queue.push(PkgItem {
                    id: id.clone(),
                    path: url.clone(),
                    file_name: if fname.is_empty() { "stream.pkg".into() } else { fname },
                    title: if title.is_empty() { "Streamed PKG".into() } else { title },
                    title_id: if tid.is_empty() { "Unknown".into() } else { tid },
                    content_id: String::new(),
                    version: "01.00".into(),
                    app_ver: String::new(),
                    pkg_ver: String::new(),
                    sdk_ver: String::new(),
                    creation_date: String::new(),
                    region: "-".into(),
                    category: cat,
                    sfo_category: String::new(),
                    min_fw: String::new(),
                    languages: Vec::new(),
                    has_rus: false,
                    is_fpkg: true,
                    parental_level: 0,
                    vr_support: false,
                    pro_enhanced: false,
                    hdr_support: false,
                    keystone_present: false,
                    keystone_sha256: String::new(),
                    source_kind: "proxy_url".into(),
                    split_parts: Vec::new(),
                    archive_entry_offset: 0,
                    archive_entry_size: 0,
                    proxy_url: url,
                    marriage_status: "unknown".into(),
                    marriage_note: String::new(),
                    queue_warnings: Vec::new(),
                    error_code: String::new(),
                    error_hint: String::new(),
                    installed_status: "none".into(),
                    installed_ver: String::new(),
                    latest_patch_ver: String::new(),
                    latest_patch_fw: String::new(),
                    latest_patch_size: 0,
                    backport_hint: "unknown".into(),
                    size_bytes: total_sz,
                    has_icon: false,
                    pinned: false,
                    alias: String::new(),
                    status: "IDLE".into(),
                    progress: 0.0,
                    speed_mbps: 0.0,
                    eta_sec: 0,
                    task_id: None,
                    message: String::new(),
                    valid: true,
                });
                drop(g);
                self.recompute_all_advisories();
                self.push_state();
                IpcResponse::ok(json!({ "id": id, "size": total_sz }))
            }

            // ---------- Deep Validator, Remarry & Keystone ----------
            "validate_pkg_deep" => {
                let path = s("path");
                let res = tokio::task::spawn_blocking(move || pkg::validate_pkg_deep(Path::new(&path))).await;
                match res {
                    Ok(Ok(rep)) => IpcResponse::ok(json!(rep)),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "remarry_update_pkg" => {
                let base = s("basePath");
                let update = s("updatePath");
                let out_dir = s("outDir");
                let pass = s("passcode");
                let res = tokio::task::spawn_blocking(move || {
                    let od = if out_dir.is_empty() {
                        PathBuf::from(&update).parent().unwrap_or_else(|| Path::new(".")).join("remarried")
                    } else { PathBuf::from(&out_dir) };
                    backport::remarry_update_to_base(Path::new(&base), Path::new(&update), &od, &pass)
                }).await;
                match res {
                    Ok(Ok(op)) => IpcResponse::ok(json!({ "outputPath": op.to_string_lossy() })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "extract_keystone" => {
                let pkg_path = s("path");
                let res = tokio::task::spawn_blocking(move || -> Result<PathBuf> {
                    let p = PathBuf::from(&pkg_path);
                    let ks = pkg::extract_pkg_keystone(&p)?;
                    let out = p.parent().unwrap_or_else(|| Path::new(".")).join(format!(
                        "{}_keystone",
                        p.file_stem().and_then(|n| n.to_str()).unwrap_or("game")
                    ));
                    fs::write(&out, ks)?;
                    Ok(out)
                }).await;
                match res {
                    Ok(Ok(op)) => IpcResponse::ok(json!({ "outputPath": op.to_string_lossy() })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "inject_keystone" => {
                let pkg_path = s("pkgPath");
                let ks_path = s("keystonePath");
                let res = tokio::task::spawn_blocking(move || -> Result<()> {
                    let ks = fs::read(&ks_path)?;
                    pkg::inject_pkg_keystone_inplace(Path::new(&pkg_path), &ks)
                }).await;
                match res {
                    Ok(Ok(())) => IpcResponse::ok(json!({ "injected": true })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            // ---------- Console Power, Notify, Kill, Clear Tasks & Dump ----------
            "console_kill_app" => {
                let ip = self.active_ip(&s("ip"));
                let mp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_port;
                match ps4_client::kill_app(&ip, if mp > 0 { Some(mp) } else { None }, &s("titleId")).await {
                    Ok(v) => IpcResponse::ok(v),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "console_notify" => {
                let ip = self.active_ip(&s("ip"));
                let msg = s("message");
                let mp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_port;
                match ps4_client::send_tv_notification(&ip, if mp > 0 { Some(mp) } else { None }, &msg).await {
                    Ok(v) => IpcResponse::ok(v),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "console_power" => {
                let ip = self.active_ip(&s("ip"));
                let mode = s("mode");
                let mp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_port;
                match ps4_client::console_power(&ip, if mp > 0 { Some(mp) } else { None }, &mode).await {
                    Ok(v) => IpcResponse::ok(v),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "console_clear_tasks" => {
                let ip = self.active_ip(&s("ip"));
                let mp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_port;
                match ps4_client::clear_finished_tasks(&ip, if mp > 0 { Some(mp) } else { None }).await {
                    Ok(v) => IpcResponse::ok(v),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "console_dump_app" => {
                let ip = self.active_ip(&s("ip"));
                let tid = s("titleId");
                let inc_patch = b("includePatch", true);
                let inc_dlc = b("includeDlc", true);
                let (fp, dest) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let c = g.settings.consoles.iter().find(|x| x.ip == ip);
                    let d = if s("destDir").is_empty() { PathBuf::from(&g.settings.download_dir).join("dumps") } else { PathBuf::from(s("destDir")) };
                    (c.map(|x| x.ftp_port).unwrap_or(g.settings.manual_ftp_port), d)
                };
                let res = tokio::task::spawn_blocking(move || ps4_tools::dump_app_via_ftp(&ip, fp, &tid, &dest, inc_patch, inc_dlc)).await;
                match res {
                    Ok(Ok((path, files, bytes))) => IpcResponse::ok(json!({ "path": path.to_string_lossy(), "files": files, "bytes": bytes })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            // ---------- Live Klog Viewer (TCP 3232) & PS4 Error Code Decoder ----------
            "klog_start" => {
                let ip = self.active_ip(&s("ip"));
                if ip.is_empty() { return IpcResponse::err("PS4 offline"); }
                let port = payload.get("port").and_then(|v| v.as_u64()).unwrap_or(3232) as u16;
                let stop = Arc::new(AtomicBool::new(false));
                {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(prev) = g.klog_stop.take() {
                        prev.store(true, Ordering::SeqCst);
                    }
                    g.klog_stop = Some(stop.clone());
                }
                let host = self.host.clone();
                ps4_tools::spawn_klog_stream(ip, port, stop, move |ev| {
                    host.emit_event(UserEvent::KlogLine(Box::new(ev)));
                });
                IpcResponse::ok(json!({ "started": true }))
            }

            "klog_stop" => {
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(prev) = g.klog_stop.take() {
                    prev.store(true, Ordering::SeqCst);
                }
                IpcResponse::ok(json!({ "stopped": true }))
            }

            "decode_error" => {
                let code = s("code");
                if code.trim().is_empty() {
                    IpcResponse::ok(json!({ "all": ps4_tools::list_known_errors() }))
                } else {
                    IpcResponse::ok(json!({ "match": ps4_tools::decode_ps4_error(&code) }))
                }
            }

            // ---------- GoldHEN Hub: Config.ini, Plugins, 60 FPS Patches & Cheats ----------
            "goldhen_config_read" => {
                let ip = self.active_ip(&s("ip"));
                let fp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_ftp_port;
                match goldhen_hub::read_config_ini(&ip, fp).await {
                    Ok(cfg) => IpcResponse::ok(json!(cfg)),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "goldhen_config_save" => {
                let ip = self.active_ip(&s("ip"));
                let fp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_ftp_port;
                let updates: std::collections::BTreeMap<String, String> = payload
                    .get("values")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                if let Some(ft) = updates.get("fan_threshold").and_then(|v| v.parse::<u8>().ok()) {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    g.settings.fan_threshold_c = ft.clamp(60, 79);
                    let _ = storage::save_settings(&g.paths, &g.settings);
                }
                match goldhen_hub::save_config_ini(&ip, fp, updates).await {
                    Ok(cfg) => IpcResponse::ok(json!(cfg)),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "goldhen_plugins_list" => {
                match goldhen_hub::list_official_plugins().await {
                    Ok(list) => IpcResponse::ok(json!(list)),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "goldhen_plugin_install" => {
                let ip = self.active_ip(&s("ip"));
                let fp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_ftp_port;
                match goldhen_hub::install_plugin_ftp(&ip, fp, &s("fileName"), &s("downloadUrl")).await {
                    Ok(n) => IpcResponse::ok(json!({ "bytes": n })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "goldhen_plugins_ini_read" => {
                let ip = self.active_ip(&s("ip"));
                let fp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_ftp_port;
                match goldhen_hub::read_plugins_ini(&ip, fp).await {
                    Ok(doc) => IpcResponse::ok(json!(doc)),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "goldhen_plugins_ini_save" => {
                let ip = self.active_ip(&s("ip"));
                let fp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_ftp_port;
                let doc: goldhen_hub::PluginsIniDoc = if let Some(raw) = payload.get("raw").and_then(|v| v.as_str()) {
                    goldhen_hub::PluginsIniDoc::parse(raw)
                } else {
                    match serde_json::from_value(payload.get("doc").cloned().unwrap_or(json!({}))) {
                        Ok(d) => d,
                        Err(e) => return IpcResponse::err(e),
                    }
                };
                match goldhen_hub::save_plugins_ini(&ip, fp, &doc).await {
                    Ok(()) => IpcResponse::ok(json!({ "saved": true })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "goldhen_patches_cheats_list" => {
                let kind = if s("kind").is_empty() { "all".into() } else { s("kind") };
                let query = s("query");
                let (installed, q_tids) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (g.installed_apps.clone(), g.queue.iter().map(|i| i.title_id.clone()).collect::<Vec<_>>())
                };
                match goldhen_hub::fetch_patches_and_cheats(&installed, &q_tids, &kind, &query).await {
                    Ok(list) => IpcResponse::ok(json!(list)),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "goldhen_patch_cheat_install" => {
                let ip = self.active_ip(&s("ip"));
                let fp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_ftp_port;
                match goldhen_hub::install_repo_item_ftp(&ip, fp, &s("downloadUrl"), &s("remotePath")).await {
                    Ok(n) => IpcResponse::ok(json!({ "bytes": n })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            // ---------- DB Backup/Restore, Update-Blocker, FPKGi, USB Assistant ----------
            "db_backup" => {
                let ip = self.active_ip(&s("ip"));
                let (fp, dest) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (g.settings.manual_ftp_port, g.paths.saves_dir.join("db_backups"))
                };
                let res = tokio::task::spawn_blocking(move || ps4_tools::backup_ps4_databases(&ip, fp, &dest)).await;
                match res {
                    Ok(Ok((dir, files))) => IpcResponse::ok(json!({ "dir": dir.to_string_lossy(), "files": files })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "db_restore" => {
                let ip = self.active_ip(&s("ip"));
                let dir = s("dir");
                let fp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_ftp_port;
                let res = tokio::task::spawn_blocking(move || ps4_tools::restore_ps4_databases(&ip, fp, Path::new(&dir))).await;
                match res {
                    Ok(Ok(files)) => IpcResponse::ok(json!({ "restored": files })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "update_blocker_check" => {
                let ip = self.active_ip(&s("ip"));
                let fp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_ftp_port;
                let res = tokio::task::spawn_blocking(move || ps4_tools::check_update_blocker(&ip, fp)).await;
                match res {
                    Ok(Ok(st)) => IpcResponse::ok(json!(st)),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "update_blocker_install" => {
                let ip = self.active_ip(&s("ip"));
                let fp = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_ftp_port;
                let res = tokio::task::spawn_blocking(move || ps4_tools::install_update_blocker(&ip, fp)).await;
                match res {
                    Ok(Ok(st)) => IpcResponse::ok(json!(st)),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "fpkgi_load" => {
                let source = s("source");
                match ps4_tools::load_fpkgi_feed(&source).await {
                    Ok(items) => IpcResponse::ok(json!(items)),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "usb_list_drives" => IpcResponse::ok(json!(ps4_tools::list_usb_drives())),

            "usb_prepare" => {
                let drive = s("drive");
                let pkgs: Vec<PathBuf> = payload.get("pkgPaths").and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
                    .unwrap_or_default().into_iter().map(PathBuf::from).collect();
                let gh_bin = if s("goldhenBin").is_empty() { None } else { Some(PathBuf::from(s("goldhenBin"))) };
                let bp_fw = if s("backportFw").is_empty() { None } else { Some(s("backportFw")) };
                let res = tokio::task::spawn_blocking(move || {
                    ps4_tools::prepare_usb_drive(Path::new(&drive), &pkgs, gh_bin.as_deref(), bp_fw.as_deref())
                }).await;
                match res {
                    Ok(Ok(copied)) => IpcResponse::ok(json!({ "copied": copied })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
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
        let (console, server, local_ip, auto_bp, bp_max_bytes, my_fw, cleanup_bp, q_paused, q_cancelled, overwrite, manual_port, stall_timeout, concurrency, post_action) = {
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
                g.settings.overwrite_installed,
                g.settings.manual_port,
                g.settings.stall_timeout_sec.max(10),
                g.settings.concurrent_installs.clamp(1, 4) as usize,
                g.settings.post_queue_action.clone(),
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
                    if !overwrite && (g.queue[pos].installed_status == "same_version" || g.queue[pos].installed_status == "installed") {
                        g.queue[pos].status = "ALREADY_INSTALLED".into();
                        continue;
                    }
                    g.queue[pos].status = "QUEUED".into();
                    let cloned = g.queue[pos].clone();
                    let icon = g.pkg_icons.get(&cloned.id).cloned();
                    let ctrl_pair = g.item_controls.entry(cloned.id.clone()).or_insert_with(|| (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)))).clone();
                    ctrl_pair.1.store(false, Ordering::SeqCst);
                    list.push((cloned, icon, ctrl_pair.0, ctrl_pair.1));
                }
            }
        }
        // Pre-flight 2x largest-file disk-space check (BGFT transient space rule)
        if console.storage_free_gb > 0.0 {
            let max_pkg_gb = list.iter().map(|(it, _, _, _)| it.size_bytes as f64 / 1073741824.0).fold(0.0f64, f64::max);
            if max_pkg_gb > 0.0 && console.storage_free_gb < max_pkg_gb * 2.0 {
                self.toast("err", &format!("Low PS4 free space: {:.1} GB free, {:.1} GB recommended (2x largest PKG)", console.storage_free_gb, max_pkg_gb * 2.0));
            }
        }
        // Order: GAME -> UPDATE -> DLC -> THEME (_1 before _2)
        let cat_rank_of = |cat: &str| match cat { "GAME" => 0u8, "UPDATE" => 1, "DLC" => 2, "THEME" => 3, _ => 4 };
        list.sort_by_key(|(it, _, _, _)| {
            let theme_ord = if it.file_name.contains("_2") { 1 } else { 0 };
            (cat_rank_of(&it.category), theme_ord, it.title.to_lowercase())
        });
        self.push_state();

        // Split into category waves so GAME installs complete before UPDATE/DLC waves begin
        let mut waves: Vec<Vec<(PkgItem, Option<Vec<u8>>, Arc<AtomicBool>, Arc<AtomicBool>)>> = Vec::new();
        let mut cur_rank: Option<u8> = None;
        for entry in list {
            let r = cat_rank_of(&entry.0.category);
            if cur_rank != Some(r) {
                waves.push(Vec::new());
                cur_rank = Some(r);
            }
            waves.last_mut().unwrap().push(entry);
        }

        for wave in waves {
            if concurrency <= 1 || wave.len() <= 1 {
                for (item, icon, item_paused, item_cancelled) in wave {
                    self.send_single_item(
                        item, icon, item_paused, item_cancelled,
                        &console, &srv, &local_ip, &transport,
                        auto_bp, bp_max_bytes, &my_fw, cleanup_bp, delete_after,
                        &q_paused, &q_cancelled, manual_port, stall_timeout, overwrite,
                    ).await;
                }
            } else {
                let sem = Arc::new(tokio::sync::Semaphore::new(concurrency));
                let mut handles = Vec::with_capacity(wave.len());
                for (item, icon, item_paused, item_cancelled) in wave {
                    let ctrl = self.clone();
                    let sem_c = sem.clone();
                    let con_c = console.clone();
                    let srv_c = srv.clone();
                    let lip_c = local_ip.clone();
                    let tr_c = transport.clone();
                    let fw_c = my_fw.clone();
                    let qp_c = q_paused.clone();
                    let qc_c = q_cancelled.clone();
                    handles.push(tokio::spawn(async move {
                        let Ok(_permit) = sem_c.acquire_owned().await else { return; };
                        ctrl.send_single_item(
                            item, icon, item_paused, item_cancelled,
                            &con_c, &srv_c, &lip_c, &tr_c,
                            auto_bp, bp_max_bytes, &fw_c, cleanup_bp, delete_after,
                            &qp_c, &qc_c, manual_port, stall_timeout, overwrite,
                        ).await;
                    }));
                }
                for h in handles {
                    let _ = h.await;
                }
            }
        }

        // Post-queue action (only if at least one item succeeded and queue not cancelled)
        if !q_cancelled.load(Ordering::SeqCst) {
            let installed_ok = {
                let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.queue.iter().filter(|x| ids.contains(&x.id) && x.status == "INSTALLED").count()
            };
            if installed_ok > 0 {
                match post_action.as_str() {
                    "notify_tv" => {
                        let _ = ps4_client::send_tv_notification(&console.ip, if manual_port > 0 { Some(manual_port) } else { None }, &format!("STORM SENDER: {installed_ok} PKG installed")).await;
                    }
                    "ps4_rest" => {
                        let _ = ps4_client::console_power(&console.ip, if manual_port > 0 { Some(manual_port) } else { None }, "rest").await;
                    }
                    "pc_sleep" => {
                        let _ = ps4_tools::sleep_host_pc();
                    }
                    _ => {}
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn send_single_item(
        &self,
        item: PkgItem,
        icon: Option<Vec<u8>>,
        item_paused: Arc<AtomicBool>,
        item_cancelled: Arc<AtomicBool>,
        console: &ConsoleProfile,
        srv: &Arc<HttpPkgServer>,
        local_ip: &str,
        transport: &str,
        auto_bp: bool,
        bp_max_bytes: u64,
        my_fw: &str,
        cleanup_bp: bool,
        delete_after: bool,
        q_paused: &Arc<AtomicBool>,
        q_cancelled: &Arc<AtomicBool>,
        manual_port: u16,
        stall_timeout: u64,
        overwrite: bool,
    ) {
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
            return;
        }

        // Automatic Backport for Small Files when min_fw > my_firmware (genuine numeric compare!)
        let mut serve_path = PathBuf::from(&item.path);
        let mut temp_bp_path: Option<PathBuf> = None;
        let console_fw = if !console.firmware.is_empty() { console.firmware.as_str() } else { my_fw };
        let needs_auto_bp = auto_bp
            && item.source_kind == "file"
            && item.size_bytes > 0
            && item.size_bytes <= bp_max_bytes
            && !item.min_fw.is_empty()
            && !console_fw.is_empty()
            && backport::compare_fw(&item.min_fw, console_fw) == std::cmp::Ordering::Greater;

        if needs_auto_bp {
            {
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(it) = g.queue.iter_mut().find(|x| x.id == item.id) {
                    it.status = "BACKPORTING".into();
                    it.message = format!("Auto-backport -> {console_fw}");
                }
            }
            self.push_state();
            let orig = serve_path.clone();
            let tfw = console_fw.to_string();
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

        let v_src = if temp_bp_path.is_some() {
            PkgSource::File(serve_path.clone())
        } else {
            match item.source_kind.as_str() {
                "split" => {
                    let pts: Vec<(PathBuf, u64)> = item.split_parts.iter()
                        .filter_map(|p| fs::metadata(p).ok().map(|m| (PathBuf::from(p), m.len())))
                        .collect();
                    PkgSource::SplitFiles(pts)
                }
                "zip_store" => PkgSource::ZipStoreEntry {
                    archive: PathBuf::from(&item.path),
                    data_offset: item.archive_entry_offset,
                    data_len: item.archive_entry_size,
                },
                "proxy_url" => PkgSource::ProxyUrl {
                    url: item.proxy_url.clone(),
                    total_len: item.size_bytes,
                    cookie: String::new(),
                },
                _ => PkgSource::File(serve_path.clone()),
            }
        };
        let url = srv.url_for_entry(local_ip, VirtualPkgEntry {
            id: item.id.clone(),
            title: item.title.clone(),
            title_id: item.title_id.clone(),
            category: item.category.clone(),
            file_name: item.file_name.clone(),
            total_bytes: item.size_bytes,
            source: v_src,
        });
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(it) = g.queue.iter_mut().find(|x| x.id == item.id) {
                it.status = "INSTALLING".into();
                it.error_code.clear();
                it.error_hint.clear();
            }
        }
        self.push_state();

        let res = ps4_client::send_install_job(
            console,
            &url,
            &item.title,
            &item.content_id,
            &item.category,
            item.size_bytes,
            icon.as_deref(),
            transport,
            manual_port,
            overwrite,
            srv.port,
        )
        .await;

        match res {
            Ok((via, tid, dbl_warn)) => {
                if dbl_warn {
                    self.toast("err", &format!("PS4 2x space warning for {}", item.title));
                }
                self.log("INFO", &format!("Sent {} via {via} (task={tid:?})", item.title));
                let via_port: u16 = via.rsplit(':').next().and_then(|p| p.parse().ok()).unwrap_or(12813);
                let is_http_transport = !via.starts_with("payload");
                let mut final_status = "INSTALLED".to_string();
                let mut err_msg = String::new();
                if is_http_transport {
                    let started = std::time::Instant::now();
                    let mut last_ps4_poll = std::time::Instant::now();
                    let mut seen_bytes = false;
                    loop {
                        if q_cancelled.load(Ordering::SeqCst) || item_cancelled.load(Ordering::SeqCst) {
                            final_status = "CANCELLED".into();
                            break;
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

                        let mut idle_sec = started.elapsed().as_secs_f64();
                        let mut pct_now = 0.0f32;
                        let mut speed_now = 0.0f64;
                        let mut eta_now = 0u64;
                        let mut done_by_http = false;

                        if let Some((sent_max, total, bps, idle)) = srv.get_telemetry(&item.id) {
                            idle_sec = idle;
                            if sent_max > 0 {
                                seen_bytes = true;
                                pct_now = if total > 0 { ((sent_max as f32 / total as f32) * 100.0).min(99.9) } else { 0.0 };
                                speed_now = (bps as f64) / (1024.0 * 1024.0);
                                eta_now = if bps > 0 && total > sent_max { (total - sent_max) / bps } else { 0 };
                                self.host.emit_event(UserEvent::TaskbarProgress { done: sent_max, total, tip: APP_NAME.to_string() });
                                if total > 0 && sent_max >= total {
                                    done_by_http = true;
                                }
                            }
                        }

                        // Poll true PS4 BGFT status every 2 seconds (prevents premature 20s exit & false delete!)
                        let mut ps4_done = false;
                        let mut ps4_failed = false;
                        if let Some(rtid) = tid {
                            if done_by_http || last_ps4_poll.elapsed().as_secs() >= 2 {
                                last_ps4_poll = std::time::Instant::now();
                                if let Ok((ps4_pct, ps4_state)) = ps4_client::get_task_progress(&console.ip, via_port, rtid).await {
                                    if ps4_pct > pct_now { pct_now = ps4_pct; }
                                    let low_st = ps4_state.to_ascii_lowercase();
                                    if low_st.contains("completed") || low_st.contains("installed") {
                                        ps4_done = true;
                                    } else if low_st.starts_with("err:") || low_st.contains("error") {
                                        ps4_failed = true;
                                        err_msg = ps4_state;
                                    }
                                }
                            }
                        } else if done_by_http {
                            ps4_done = true;
                        }

                        {
                            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                            if let Some(it) = g.queue.iter_mut().find(|x| x.id == item.id) {
                                if pct_now > it.progress { it.progress = pct_now; }
                                it.speed_mbps = speed_now;
                                it.eta_sec = eta_now;
                            }
                        }
                        self.push_state();

                        if ps4_done {
                            final_status = "INSTALLED".into();
                            break;
                        }
                        if ps4_failed {
                            final_status = "ERROR".into();
                            break;
                        }
                        if !seen_bytes && started.elapsed().as_secs() >= stall_timeout {
                            final_status = "UNCONFIRMED".into();
                            break;
                        }
                        if seen_bytes && idle_sec >= (stall_timeout as f64) * 2.0 {
                            final_status = if done_by_http && tid.is_none() { "INSTALLED".into() } else { "UNCONFIRMED".into() };
                            break;
                        }
                    }
                }
                let err_dec = if !err_msg.is_empty() { ps4_tools::decode_ps4_error(&err_msg) } else { None };
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(it) = g.queue.iter_mut().find(|x| x.id == item.id) {
                    it.status = final_status.clone();
                    if final_status == "INSTALLED" { it.progress = 100.0; }
                    it.task_id = tid;
                    it.message = if err_msg.is_empty() { via } else { err_msg };
                    if let Some(d) = err_dec {
                        it.error_code = d.code;
                        it.error_hint = d.fix;
                    }
                }
                drop(g);
                if delete_after && final_status == "INSTALLED" && item.source_kind == "file" {
                    let _ = fs::remove_file(&item.path);
                }
            }
            Err(e) => {
                let es = e.to_string();
                let dec = ps4_tools::decode_ps4_error(&es);
                self.log("ERROR", &format!("Send failed for {}: {es}", item.title));
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(it) = g.queue.iter_mut().find(|x| x.id == item.id) {
                    it.status = "ERROR".into();
                    it.message = es;
                    if let Some(d) = dec {
                        it.error_code = d.code;
                        it.error_hint = d.fix;
                    }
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
        let (dl_dir, ex_dir, conns, extract_profile, auto_extract, cookie, t_mode, st_url, st_usr, st_pwd, st_pin, mirror, rt_ck, rt_cf, rt_ua, cache_dir) = {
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
                g.settings.storm_torrent_pin.clone(),
                g.settings.rutracker_mirror.clone(),
                storage::unprotect_secret(&g.settings.rutracker_cookie),
                storage::unprotect_secret(&g.settings.rutracker_cf_clearance),
                g.settings.rutracker_user_agent.clone(),
                g.paths.icons_cache_dir.clone(),
            )
        };

        self.set_job_stage(&job_id, "downloading", 0.0, "");

        // Route magnet/.torrent jobs to STORM TORRENT when selected or auto-detected online!
        let is_torrent_job = kind == "magnet" || kind == "torrent" || url.starts_with("magnet:");
        if is_torrent_job && (t_mode == "storm_torrent" || t_mode == "auto") {
            let probe = torrent_engine::storm_torrent_probe(&st_url, &st_usr, &st_pwd, &st_pin).await;
            if probe.online || t_mode == "storm_torrent" {
                let mut raw_t: Option<Vec<u8>> = None;
                if kind == "torrent" && source == "rutracker" {
                    let re_tid = regex::Regex::new(r"[?&]t=(\d+)").ok();
                    if let Some(tid) = re_tid.and_then(|r| r.captures(&url)).map(|c| c[1].to_string()) {
                        raw_t = rutracker::fetch_torrent_bytes_fast(&tid, "", &mirror, &rt_ck, &rt_cf, &rt_ua, &cache_dir).await;
                    }
                } else if kind == "torrent" && (url.starts_with("http://") || url.starts_with("https://")) {
                    if let Ok((200, b)) = crate::services::cf_bypass::smart_fetch_bytes(&url, &[], "", true, 8).await {
                        if b.starts_with(b"d") { raw_t = Some(b); }
                    }
                }
                match torrent_engine::storm_torrent_add(&st_url, &st_usr, &st_pwd, &st_pin, &url, raw_t, &dl_dir.to_string_lossy(), "PS4", &["storm-ps4", "ps4"]).await {
                    Ok(()) => {
                        self.set_job_stage(&job_id, "storm_torrent", 0.0, "");
                        self.toast("ok", "Sent to STORM TORRENT");
                        return;
                    }
                    Err(e) if t_mode == "storm_torrent" => {
                        self.set_job_stage(&job_id, "error", 0.0, &e.to_string());
                        return;
                    }
                    Err(_) => {}
                }
            }
        }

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
