//! Queue, PKG metadata inspection, virtual streaming, and batch send IPC handlers.
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde_json::{json, Value};

use super::{bool_arg, str_arg, AppController, IpcResponse};
use crate::models::{APP_NAME, ConsoleProfile, PkgItem, UserEvent};
use crate::services::http_pkg_server::{local_lan_ip_for, HttpPkgServer, PkgSource, SplitPkgReader, VirtualPkgEntry, ZipSliceReader};
use crate::services::{backport, patches, pkg, ps4_client, ps4_tools};
use crate::storage;

impl AppController {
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


    pub fn add_paths_to_queue_bg(&self, paths: Vec<String>) {
        let ctrl = self.clone();
        self.rt.spawn(async move {
            let _ = tokio::task::spawn_blocking(move || ctrl.add_paths_to_queue(paths)).await;
        });
    }

    pub fn add_paths_to_queue(&self, paths: Vec<String>) -> usize {
        let mut added = 0usize;
        let mut pkg_files = Vec::new();
        let mut zip_files = Vec::new();
        let mut skipped_errors = Vec::<String>::new();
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
        static RE_SPLIT: std::sync::OnceLock<Option<regex::Regex>> = std::sync::OnceLock::new();
        let re_split = RE_SPLIT.get_or_init(|| regex::Regex::new(r"^(.*)_(\d+)\.pkg$").ok());
        let mut split_groups: HashMap<String, Vec<(u32, PathBuf)>> = HashMap::new();
        let mut plain_files = Vec::new();
        for p in pkg_files {
            let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if let Some(c) = re_split.as_ref().and_then(|re| re.captures(fname)) {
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

        // Parse ALL files, extract icons, and inspect ZIPs OUTSIDE AppInner mutex so UI/runtime never stall.
        struct ParsedCandidate {
            meta: pkg::PkgMetadata,
            icon_opt: Option<Vec<u8>>,
            source_kind: String,
            split_parts: Vec<String>,
            arc_off: u64,
            arc_sz: u64,
        }
        let mut candidates = Vec::<ParsedCandidate>::new();
        for p in plain_files {
            match pkg::parse_pkg_metadata(&p) {
                Ok(meta) => {
                    let icon_bytes = pkg::extract_pkg_icon_png(&p);
                    candidates.push(ParsedCandidate {
                        meta,
                        icon_opt: icon_bytes,
                        source_kind: "file".into(),
                        split_parts: Vec::new(),
                        arc_off: 0,
                        arc_sz: 0,
                    });
                }
                Err(e) => {
                    skipped_errors.push(format!("{}: {e}", p.display()));
                }
            }
        }
        for (disp, plist) in virtual_splits {
            let total_sz: u64 = plist.iter().map(|(_, s)| *s).sum();
            let fname = Path::new(&disp).file_name().and_then(|n| n.to_str()).unwrap_or("split.pkg").to_string();
            let mut reader = SplitPkgReader::new(plist.clone());
            match pkg::parse_pkg_metadata_from_reader(&mut reader, total_sz, &disp, &fname) {
                Ok(meta) => {
                    let parts_str: Vec<String> = plist.into_iter().map(|(fp, _)| fp.to_string_lossy().to_string()).collect();
                    candidates.push(ParsedCandidate {
                        meta,
                        icon_opt: None,
                        source_kind: "split".into(),
                        split_parts: parts_str,
                        arc_off: 0,
                        arc_sz: 0,
                    });
                }
                Err(e) => skipped_errors.push(format!("{disp}: {e}")),
            }
        }
        for zp in zip_files {
            match fs::File::open(&zp).and_then(|zf| zip::ZipArchive::new(zf).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))) {
                Ok(mut arc) => {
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
                                    match pkg::parse_pkg_metadata_from_reader(&mut sr, d_sz, &disp, &fname) {
                                        Ok(meta) => candidates.push(ParsedCandidate {
                                            meta,
                                            icon_opt: None,
                                            source_kind: "zip_store".into(),
                                            split_parts: Vec::new(),
                                            arc_off: d_off,
                                            arc_sz: d_sz,
                                        }),
                                        Err(e) => skipped_errors.push(format!("{disp}::{en}: {e}")),
                                    }
                                }
                            }
                        }
                    }
                }
                Err(e) => skipped_errors.push(format!("{}: {e}", zp.display())),
            }
        }

        // Write extracted icons to cache outside mutex
        let icons_cache_dir = self.inner.lock().unwrap_or_else(|e| e.into_inner()).paths.icons_cache_dir.clone();
        let mut cached_icon_reads: HashMap<String, Vec<u8>> = HashMap::new();
        for cand in &candidates {
            let safe_tid: String = cand.meta.title_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
            if safe_tid.is_empty() || safe_tid == "Unknown" {
                continue;
            }
            let icon_p = icons_cache_dir.join(format!("{safe_tid}.png"));
            if let Some(ref png) = cand.icon_opt {
                let _ = crate::storage::atomic_write(&icon_p, png);
            } else if !cached_icon_reads.contains_key(&cand.meta.title_id) {
                if let Ok(b) = fs::read(&icon_p) {
                    cached_icon_reads.insert(cand.meta.title_id.clone(), b);
                }
            }
        }

        let mut missing_cover_tids = Vec::<String>::new();
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            for cand in candidates {
                let meta = cand.meta;
                let ps = meta.path.clone();
                if g.queue.iter().any(|x| x.path.eq_ignore_ascii_case(&ps) && x.file_name == meta.file_name) {
                    continue;
                }
                let id = format!("{:08x}", rand::random::<u32>());
                let mut icon_bytes = cand.icon_opt;
                if icon_bytes.is_none() && !meta.title_id.is_empty() && meta.title_id != "Unknown" {
                    if let Some(sib_id) = g.queue.iter().find(|x| x.title_id == meta.title_id && x.has_icon).map(|x| x.id.clone()) {
                        icon_bytes = g.pkg_icons.get(&sib_id).cloned();
                    }
                    if icon_bytes.is_none() {
                        icon_bytes = cached_icon_reads.get(&meta.title_id).cloned();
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
                    source_kind: cand.source_kind,
                    split_parts: cand.split_parts,
                    archive_entry_offset: cand.arc_off,
                    archive_entry_size: cand.arc_sz,
                    proxy_url: String::new(),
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
            }
            g.queue.sort_by_key(|i| {
                let pin_rank = if i.pinned { 0 } else { 1 };
                let cat_rank = match i.category.as_str() { "GAME" => 0, "UPDATE" => 1, "DLC" => 2, "THEME" => 3, _ => 4 };
                (pin_rank, cat_rank, i.title.to_lowercase())
            });
        }

        if !skipped_errors.is_empty() {
            for err in skipped_errors.iter().take(5) {
                self.log("WARN", &format!("Skipped unreadable PKG/ZIP: {err}"));
            }
            self.toast("err", &format!("Skipped {} unreadable PKG/ZIP file(s): {}", skipped_errors.len(), skipped_errors[0]));
        }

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


    pub fn cancel_all_tasks(&self) -> (String, u16, Vec<i64>) {
        let out = {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.queue_cancelled.store(true, Ordering::SeqCst);
            g.queue_paused.store(false, Ordering::SeqCst);
            for (_, (pause_flag, cancel_flag)) in g.item_controls.iter() {
                pause_flag.store(false, Ordering::SeqCst);
                cancel_flag.store(true, Ordering::SeqCst);
            }
            for (_, jc) in g.job_controls.drain() {
                jc.pause.store(false, Ordering::SeqCst);
                jc.cancel.store(true, Ordering::SeqCst);
                jc.abort.abort();
            }
            let mut tids = Vec::new();
            for it in g.queue.iter_mut() {
                if let Some(rtid) = it.task_id {
                    tids.push(rtid);
                }
                if matches!(it.status.as_str(), "QUEUED" | "INSTALLING" | "PAUSED" | "BACKPORTING") {
                    it.status = "CANCELLED".into();
                    it.speed_mbps = 0.0;
                }
            }
            for job in g.pipeline_jobs.iter_mut() {
                if !matches!(job.stage.as_str(), "done" | "error" | "cancelled") {
                    job.stage = "cancelled".into();
                }
            }
            let c = g.settings.active_console().cloned();
            let ip = c.as_ref().map(|x| x.ip.clone()).unwrap_or_default();
            let port = if g.settings.manual_port > 0 {
                g.settings.manual_port
            } else {
                c.as_ref().map(|x| x.storm_port).filter(|&p| p > 0).unwrap_or(12813)
            };
            (ip, port, tids)
        };
        self.push_state();
        out
    }

    pub(super) async fn handle_queue_cmd(&self, cmd: &str, payload: &Value) -> Option<IpcResponse> {
        let s = |k: &str| str_arg(payload, k);
        let b = |k: &str, def: bool| bool_arg(payload, k, def);

        let resp = match cmd {
            "add_paths" => {
                let paths: Vec<String> = payload.get("paths").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                let ctrl = self.clone();
                let n = tokio::task::spawn_blocking(move || ctrl.add_paths_to_queue(paths)).await.unwrap_or(0);
                IpcResponse::ok(json!({ "added": n }))
            }


            "queue_remove" => {
                let id = s("id");
                let srv_opt = {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    g.queue.retain(|x| x.id != id);
                    g.pkg_icons.remove(&id);
                    g.item_controls.remove(&id);
                    g.http_server.clone()
                };
                if let Some(srv) = srv_opt {
                    srv.remove_file(&id);
                }
                self.push_state();
                IpcResponse::ok(json!({}))
            }


            "queue_clear" => {
                let (removed_ids, srv_opt) = {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let ids: Vec<String> = g.queue.iter().map(|x| x.id.clone()).collect();
                    g.queue.clear();
                    g.pkg_icons.clear();
                    g.item_controls.clear();
                    (ids, g.http_server.clone())
                };
                if let Some(srv) = srv_opt {
                    for id in removed_ids {
                        srv.remove_file(&id);
                    }
                    srv.clear_catalog();
                }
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
                let res = tokio::task::spawn_blocking(move || pkg::parse_pkg_metadata(Path::new(&path))).await;
                match res {
                    Ok(Ok(m)) => IpcResponse::ok(json!(m)),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "add_and_send_pkg" => {
                let path = s("path");
                if path.trim().is_empty() {
                    return Some(IpcResponse::err("Empty PKG path"));
                }
                let transport = s("transport");
                let delete_after = b("deleteAfter", false);
                let _ = self.add_paths_to_queue(vec![path.clone()]);
                let target_id = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    g.queue
                        .iter()
                        .find(|x| x.path.eq_ignore_ascii_case(&path))
                        .map(|x| x.id.clone())
                };
                if let Some(id) = target_id {
                    let now = std::time::Instant::now();
                    let allowed = {
                        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                        g.last_send_trigger.retain(|_, ts| now.duration_since(*ts).as_secs() < 10);
                        let dup = g.in_flight_send_ids.contains(&id)
                            || g.last_send_trigger
                                .get(&id)
                                .map(|p| now.duration_since(*p).as_millis() < 450)
                                .unwrap_or(false)
                            || g.queue
                                .iter()
                                .find(|x| x.id == id)
                                .map(|x| matches!(x.status.as_str(), "QUEUED" | "BACKPORTING" | "INSTALLING"))
                                .unwrap_or(false);
                        if dup {
                            false
                        } else {
                            g.last_send_trigger.insert(id.clone(), now);
                            true
                        }
                    };
                    if !allowed {
                        return Some(IpcResponse::ok(json!({ "id": id, "started": false, "debounced": true })));
                    }
                    let ctrl = self.clone();
                    let id_c = id.clone();
                    self.rt.spawn(async move {
                        ctrl.process_send_batch(vec![id_c], transport, delete_after).await;
                    });
                    IpcResponse::ok(json!({ "id": id, "started": true }))
                } else {
                    IpcResponse::err("PKG could not be added to queue")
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
                let Some(png) = bytes else { return Some(IpcResponse::err("Icon not found in PKG")); };
                let p = PathBuf::from(&pkg_path);
                let out = p.parent().unwrap_or_else(|| Path::new(".")).join(format!("{}_icon0.png", p.file_stem().and_then(|x| x.to_str()).unwrap_or("game")));
                match fs::write(&out, png) {
                    Ok(()) => IpcResponse::ok(json!({ "outputPath": out.to_string_lossy() })),
                    Err(e) => IpcResponse::err(e),
                }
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
                // Idempotency & 450ms double-click debounce so rapid double-clicks never launch duplicate sends
                let now = std::time::Instant::now();
                let filtered_ids: Vec<String> = {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    g.last_send_trigger.retain(|_, ts| now.duration_since(*ts).as_secs() < 10);
                    let mut out = Vec::new();
                    for id in ids {
                        if id.is_empty() || g.in_flight_send_ids.contains(&id) {
                            continue;
                        }
                        if let Some(prev) = g.last_send_trigger.get(&id) {
                            if now.duration_since(*prev).as_millis() < 450 {
                                continue;
                            }
                        }
                        let active_status = g
                            .queue
                            .iter()
                            .find(|x| x.id == id)
                            .map(|x| matches!(x.status.as_str(), "QUEUED" | "BACKPORTING" | "INSTALLING"))
                            .unwrap_or(false);
                        if active_status {
                            continue;
                        }
                        g.last_send_trigger.insert(id.clone(), now);
                        out.push(id);
                    }
                    out
                };
                if filtered_ids.is_empty() {
                    return Some(IpcResponse::ok(json!({ "started": false, "deduplicated": true })));
                }
                let transport = s("transport");
                let delete_after = b("deleteAfter", false);
                let ctrl = self.clone();
                self.rt.spawn(async move {
                    ctrl.process_send_batch(filtered_ids, transport, delete_after).await;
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
                    let mut item_via_port = 0u16;
                    if let Some(it) = g.queue.iter_mut().find(|x| x.id == id) {
                        remote_tid = it.task_id;
                        item_via_port = it.message.rsplit(':').next().and_then(|p| p.parse().ok()).unwrap_or(0);
                        it.status = match cmd {
                            "pause_item" => "PAUSED".into(),
                            "resume_item" => "QUEUED".into(),
                            "cancel_item" => "CANCELLED".into(),
                            _ => it.status.clone(),
                        };
                    }
                    let c = g.settings.active_console().cloned();
                    let resolved_port = if item_via_port > 0 {
                        item_via_port
                    } else if g.settings.manual_port > 0 {
                        g.settings.manual_port
                    } else {
                        c.as_ref().map(|x| x.storm_port).filter(|&p| p > 0).unwrap_or(12813)
                    };
                    (c.as_ref().map(|x| x.ip.clone()).unwrap_or_default(), resolved_port, remote_tid)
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
                let (ip, port) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let c = g.settings.active_console();
                    let cip = c.map(|x| x.ip.clone()).unwrap_or_default();
                    let p = if g.settings.manual_port > 0 {
                        g.settings.manual_port
                    } else {
                        c.map(|x| x.storm_port).filter(|&p| p > 0).unwrap_or(12813)
                    };
                    (cip, p)
                };
                let act = if cmd == "pause_group" { "pause" } else { "cancel" };
                for (_, rtid) in targets {
                    if let (false, Some(r)) = (ip.is_empty(), rtid) {
                        let _ = ps4_client::task_action(&ip, port, act, r).await;
                    }
                }
                self.push_state();
                IpcResponse::ok(json!({ "ok": true }))
            }


            "pause_all" | "resume_all" | "cancel_all" => {
                let (ip, _port, tids) = if cmd == "cancel_all" {
                    let (ip, def_port, raw_tids) = self.cancel_all_tasks();
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let paired: Vec<(i64, u16)> = raw_tids
                        .into_iter()
                        .map(|rtid| {
                            let via_p = g.queue.iter()
                                .find(|it| it.task_id == Some(rtid))
                                .and_then(|it| it.message.rsplit(':').next()?.parse::<u16>().ok())
                                .unwrap_or(def_port);
                            (rtid, via_p)
                        })
                        .collect();
                    (ip, def_port, paired)
                } else {
                    let res = {
                        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                        match cmd {
                            "pause_all" => g.queue_paused.store(true, Ordering::SeqCst),
                            "resume_all" => { g.queue_paused.store(false, Ordering::SeqCst); g.queue_cancelled.store(false, Ordering::SeqCst); }
                            _ => {}
                        }
                        let mut out = Vec::new();
                        let def_port = if g.settings.manual_port > 0 {
                            g.settings.manual_port
                        } else {
                            g.settings.active_console().map(|x| x.storm_port).filter(|&p| p > 0).unwrap_or(12813)
                        };
                        for it in g.queue.iter_mut() {
                            if let Some(rtid) = it.task_id {
                                let via_p: u16 = it.message.rsplit(':').next().and_then(|p| p.parse().ok()).unwrap_or(def_port);
                                out.push((rtid, via_p));
                            }
                            if cmd == "pause_all" && matches!(it.status.as_str(), "QUEUED" | "INSTALLING") {
                                it.status = "PAUSED".into();
                            } else if cmd == "resume_all" && it.status == "PAUSED" {
                                it.status = "QUEUED".into();
                            }
                        }
                        let c = g.settings.active_console().cloned();
                        (c.as_ref().map(|x| x.ip.clone()).unwrap_or_default(), def_port, out)
                    };
                    self.push_state();
                    res
                };
                if !ip.is_empty() {
                    let act = if cmd == "pause_all" { "pause" } else if cmd == "resume_all" { "resume" } else { "cancel" };
                    for (rtid, p) in tids {
                        let _ = ps4_client::task_action(&ip, p, act, rtid).await;
                    }
                }
                IpcResponse::ok(json!({ "ok": true }))
            }


            "add_proxy_pkg_url" => {
                let url = s("url");
                let title = s("title");
                let tid = s("titleId").to_ascii_uppercase();
                let cat = if s("category").is_empty() { "GAME".into() } else { s("category").to_ascii_uppercase() };
                if !(url.starts_with("http://") || url.starts_with("https://")) {
                    return Some(IpcResponse::err("Valid http/https URL required"));
                }
                if crate::web::is_ssrf_blocked_async(&url).await {
                    return Some(IpcResponse::err("Blocked private/loopback proxy URL"));
                }
                let mut total_sz = payload.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                if total_sz == 0 {
                    if let Ok(client) = reqwest::Client::builder()
                        .timeout(std::time::Duration::from_secs(6))
                        .redirect(crate::web::ssrf_redirect_policy())
                        .dns_resolver(Arc::new(crate::services::cf_bypass::SsrfSafeSystemResolver))
                        .build()
                    {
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


            _ => return None,
        };
        Some(resp)
    }

    pub(super) async fn process_send_batch(&self, ids: Vec<String>, transport: String, delete_after: bool) {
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

        struct InFlightGuard {
            inner: Arc<std::sync::Mutex<super::AppInner>>,
            ids: Vec<String>,
        }
        impl Drop for InFlightGuard {
            fn drop(&mut self) {
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                for id in &self.ids {
                    g.in_flight_send_ids.remove(id);
                }
            }
        }
        let mut claimed_ids = Vec::new();
        let mut list = Vec::new();
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            for id in &ids {
                if g.in_flight_send_ids.contains(id) {
                    continue;
                }
                if let Some(pos) = g.queue.iter().position(|x| &x.id == id) {
                    if !overwrite && (g.queue[pos].installed_status == "same_version" || g.queue[pos].installed_status == "installed") {
                        g.queue[pos].status = "ALREADY_INSTALLED".into();
                        continue;
                    }
                    g.in_flight_send_ids.insert(id.clone());
                    claimed_ids.push(id.clone());
                    g.queue[pos].status = "QUEUED".into();
                    let cloned = g.queue[pos].clone();
                    let icon = g.pkg_icons.get(&cloned.id).cloned();
                    let ctrl_pair = g.item_controls.entry(cloned.id.clone()).or_insert_with(|| (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)))).clone();
                    ctrl_pair.1.store(false, Ordering::SeqCst);
                    list.push((cloned, icon, ctrl_pair.0, ctrl_pair.1));
                }
            }
        }
        let _in_flight_guard = InFlightGuard {
            inner: Arc::clone(&self.inner),
            ids: claimed_ids,
        };
        if list.is_empty() {
            self.push_state();
            return;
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

        // Guard 0-byte or missing PKG files before sending to PS4
        if item.size_bytes == 0 {
            let msg = format!("Empty or unreadable PKG file (0 bytes): {}", item.file_name);
            self.log("ERROR", &msg);
            self.toast("err", &msg);
            let mut g = self.inner.lock().unwrap_or_else(|x| x.into_inner());
            if let Some(it) = g.queue.iter_mut().find(|x| x.id == item.id) {
                it.status = "ERROR".into();
                it.message = msg;
            }
            drop(g);
            self.push_state();
            return;
        }

        // Automatic Backport for Small Files only when console firmware is actually known (never fail send if tools missing!)
        let mut serve_path = PathBuf::from(&item.path);
        let mut temp_bp_path: Option<PathBuf> = None;
        let console_fw = if !console.firmware.is_empty() { console.firmware.as_str() } else { my_fw };
        let has_bp_tools = storage::find_tool_exe("orbis-pub-cmd.exe").is_some();
        let needs_auto_bp = auto_bp
            && has_bp_tools
            && !console.firmware.is_empty()
            && item.source_kind == "file"
            && item.size_bytes > 0
            && item.size_bytes <= bp_max_bytes
            && !item.min_fw.is_empty()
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
            match tokio::task::spawn_blocking(move || {
                backport::backport_pkg(&orig, &tfw, &bp_out_dir, "", None, true)
            }).await {
                Ok(Ok((bp_p, _))) if bp_p.exists() => {
                    self.log("INFO", &format!("Auto-backport ready for {}: {}", item.file_name, bp_p.display()));
                    serve_path = bp_p.clone();
                    temp_bp_path = Some(bp_p);
                }
                Ok(Err(e)) => {
                    // Do not hard-abort direct PKG delivery if optional auto-backport failed; warn and proceed directly!
                    self.log("WARN", &format!("Optional auto-backport to {console_fw} skipped for {}: {e}", item.file_name));
                }
                _ => {
                    self.log("WARN", &format!("Optional auto-backport to {console_fw} skipped for {}", item.file_name));
                }
            }
        }

        let effective_size = if temp_bp_path.is_some() {
            fs::metadata(&serve_path).map(|m| m.len()).unwrap_or(item.size_bytes)
        } else {
            item.size_bytes
        };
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
                    total_len: effective_size,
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
            total_bytes: effective_size,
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
            effective_size,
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
                // Persist task_id & transport immediately before polling loop so live cancel/pause work
                {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(it) = g.queue.iter_mut().find(|x| x.id == item.id) {
                        it.task_id = tid;
                        it.message = via.clone();
                    }
                }
                self.push_state();
                let final_status: String;
                let mut err_msg = String::new();
                // Wait for HTTP serve telemetry on ALL transports (including payload 9090) so delete_after / cleanup_bp never fire prematurely
                {
                    let mut active_elapsed_sec = 0.0f64;
                    let mut active_idle_sec = 0.0f64;
                    let mut last_sent_max = 0u64;
                    let mut last_tick = std::time::Instant::now();
                    let mut was_paused = false;
                    let mut last_ps4_poll = std::time::Instant::now();
                    let mut seen_bytes = false;
                    loop {
                        if q_cancelled.load(Ordering::SeqCst) || item_cancelled.load(Ordering::SeqCst) {
                            final_status = "CANCELLED".into();
                            break;
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                        let dt = last_tick.elapsed().as_secs_f64();
                        last_tick = std::time::Instant::now();

                        if q_paused.load(Ordering::SeqCst) || item_paused.load(Ordering::SeqCst) {
                            was_paused = true;
                            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                            if let Some(it) = g.queue.iter_mut().find(|x| x.id == item.id) {
                                it.speed_mbps = 0.0;
                                if it.status == "INSTALLING" || it.status == "QUEUED" {
                                    it.status = "PAUSED".into();
                                }
                            }
                            drop(g);
                            self.push_state();
                            continue;
                        }
                        if was_paused {
                            was_paused = false;
                            active_idle_sec = 0.0;
                            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                            if let Some(it) = g.queue.iter_mut().find(|x| x.id == item.id) {
                                if it.status == "PAUSED" || it.status == "QUEUED" {
                                    it.status = "INSTALLING".into();
                                }
                            }
                            drop(g);
                            self.push_state();
                        }
                        active_elapsed_sec += dt;
                        active_idle_sec += dt;

                        let mut idle_sec = active_idle_sec;
                        let mut pct_now = 0.0f32;
                        let mut speed_now = 0.0f64;
                        let mut eta_now = 0u64;
                        let mut done_by_http = false;

                        if let Some((sent_max, total, bps, _raw_idle)) = srv.get_telemetry(&item.id) {
                            if sent_max > last_sent_max {
                                last_sent_max = sent_max;
                                active_idle_sec = 0.0;
                            }
                            idle_sec = active_idle_sec;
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
                        let mut ps4_already = false;
                        let mut ps4_failed = false;
                        let mut ps4_preparing = false;
                        if let Some(rtid) = tid {
                            if done_by_http || last_ps4_poll.elapsed().as_secs() >= 2 {
                                last_ps4_poll = std::time::Instant::now();
                                if let Ok((ps4_pct, ps4_state)) = ps4_client::get_task_progress(&console.ip, via_port, rtid).await {
                                    if ps4_pct > pct_now { pct_now = ps4_pct; }
                                    let low_st = ps4_state.to_ascii_lowercase();
                                    if low_st == "already_installed" {
                                        ps4_already = true;
                                    } else if low_st == "task_not_found" {
                                        if seen_bytes || done_by_http {
                                            ps4_done = true;
                                        } else {
                                            ps4_already = true;
                                            err_msg = "Already installed on PS4 (or task removed by receiver)".into();
                                        }
                                    } else if low_st.contains("completed") || low_st.contains("installed") {
                                        ps4_done = true;
                                    } else if low_st.contains("preparing") {
                                        ps4_preparing = true;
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

                        if ps4_already {
                            final_status = "ALREADY_INSTALLED".into();
                            break;
                        }
                        if ps4_done {
                            final_status = "INSTALLED".into();
                            break;
                        }
                        if ps4_failed {
                            final_status = "ERROR".into();
                            break;
                        }
                        let eff_stall = if ps4_preparing { stall_timeout.max(35) } else { stall_timeout.max(25) };
                        if !seen_bytes && active_elapsed_sec >= eff_stall as f64 {
                            let hits = srv.get_hit_count(&item.id);
                            if hits == 0 {
                                let health_url = format!("http://{local_ip}:{}/health", srv.port);
                                let probe = ps4_client::probe_ps4_to_pc(&console.ip, via_port, &health_url).await;
                                if probe.supported && !probe.reachable {
                                    err_msg = format!(
                                        "FIREWALL: PS4 ({}) cannot reach PC http://{local_ip}:{} (sceErr=0x{:08X}). Click Fix Firewall (Public + Private profile=any)!",
                                        console.ip, srv.port, probe.error as u32
                                    );
                                } else {
                                    err_msg = format!(
                                        "FIREWALL / UNCONFIRMED: PS4 never requested http://{local_ip}:{} within {eff_stall}s. Check Windows Firewall (Public profile for 169.254.x.x) and PS4 free space.",
                                        srv.port
                                    );
                                }
                            }
                            final_status = "UNCONFIRMED".into();
                            break;
                        }
                        if seen_bytes && idle_sec >= (eff_stall as f64) * 2.0 {
                            final_status = if done_by_http && tid.is_none() { "INSTALLED".into() } else { "UNCONFIRMED".into() };
                            break;
                        }
                    }
                }
                // Enrich unreachable BGFT error with Firewall hint if PS4 never even hit our HTTP server
                if final_status == "ERROR" && srv.get_hit_count(&item.id) == 0 && !err_msg.to_ascii_uppercase().contains("FIREWALL") {
                    let health_url = format!("http://{local_ip}:{}/health", srv.port);
                    let probe = ps4_client::probe_ps4_to_pc(&console.ip, via_port, &health_url).await;
                    if probe.supported && !probe.reachable {
                        err_msg = format!(
                            "{err_msg} | FIREWALL: PS4 cannot reach http://{local_ip}:{} (check Windows Firewall Public profile)",
                            srv.port
                        );
                    }
                }
                let err_dec = if !err_msg.is_empty() { ps4_tools::decode_ps4_error(&err_msg) } else { None };
                let toast_err = if matches!(final_status.as_str(), "ERROR" | "UNCONFIRMED") {
                    Some(format!("{}: {}", item.title, if !err_msg.is_empty() { err_msg.clone() } else { final_status.clone() }))
                } else {
                    None
                };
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
                if let Some(te) = toast_err {
                    self.toast("err", &te);
                }
                if delete_after && final_status == "INSTALLED" && item.source_kind == "file" {
                    let _ = fs::remove_file(&item.path);
                }
            }
            Err(e) => {
                let es = e.to_string();
                let dec = ps4_tools::decode_ps4_error(&es);
                self.log("ERROR", &format!("Send failed for {}: {es}", item.title));
                self.toast("err", &format!("{}: {es}", item.title));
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
        srv.remove_file(&item.id);
        if cleanup_bp {
            if let Some(tp) = temp_bp_path {
                let _ = fs::remove_file(&tp);
                if let Some(parent) = tp.parent() {
                    if parent.to_string_lossy().contains("STORM_BP_AUTO") {
                        let _ = fs::remove_dir_all(parent);
                    }
                }
            }
        }
        self.push_state();
    }

}
