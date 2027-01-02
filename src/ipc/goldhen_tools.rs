//! Console discovery/control, GoldHEN hub, backport, SFO/keystone, klog, DB, and USB IPC handlers.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anyhow::Result;
use serde_json::{json, Value};

use super::{bool_arg, str_arg, AppController, IpcResponse};
use crate::models::{ConsoleProfile, UserEvent};
use crate::services::http_pkg_server::local_lan_ip_for;
use crate::services::{backport, ftp_client, goldhen, goldhen_hub, pkg, ps4_client, ps4_tools};
use crate::storage;

impl AppController {
    pub(super) async fn handle_goldhen_tools_cmd(&self, cmd: &str, payload: &Value) -> Option<IpcResponse> {
        let s = |k: &str| str_arg(payload, k);
        let b = |k: &str, def: bool| bool_arg(payload, k, def);

        let resp = match cmd {
            "rename_console_game" => {
                let ip = self.active_ip(&s("ip"));
                let tid = s("titleId").trim().to_ascii_uppercase();
                if tid.is_empty()
                    || tid.len() > 32
                    || !tid.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                {
                    return Some(IpcResponse::err("Invalid Title ID"));
                }
                let new_title = s("newTitle");
                let ftp_port = match parse_port_u16(payload, "ftpPort", 2121) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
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
                        let db_res: Result<()> = (|| {
                            fs::write(&tmp_db, &db_raw)?;
                            ftp.upload_bytes("/system_data/priv/mms/app.db.storm.bak", &db_raw)
                                .map_err(|e| anyhow::anyhow!("app.db backup upload failed: {e}"))?;
                            {
                                let conn = rusqlite::Connection::open(&tmp_db)
                                    .map_err(|e| anyhow::anyhow!("open app.db failed: {e}"))?;
                                let mut tbls = Vec::<String>::new();
                                {
                                    let mut stmt = conn.prepare(
                                        "SELECT name FROM sqlite_master WHERE type='table' AND name LIKE 'tbl_appbrowse_%'",
                                    )?;
                                    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
                                    for r in rows.flatten() {
                                        if r.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                                            tbls.push(r);
                                        }
                                    }
                                }
                                if tbls.is_empty() {
                                    return Err(anyhow::anyhow!("No tbl_appbrowse_* table found in app.db"));
                                }
                                let mut updated_any = false;
                                for tbl in tbls {
                                    let sql = format!("UPDATE {tbl} SET titleName = ?1 WHERE titleId = ?2");
                                    if let Ok(n) = conn.execute(&sql, rusqlite::params![new_title, tid]) {
                                        if n > 0 { updated_any = true; }
                                    }
                                }
                                if !updated_any {
                                    return Err(anyhow::anyhow!("Title ID {tid} not found in app.db"));
                                }
                            }
                            let updated = fs::read(&tmp_db)?;
                            ftp.upload_bytes("/system_data/priv/mms/app.db", &updated)
                                .map_err(|e| anyhow::anyhow!("app.db upload failed: {e}"))?;
                            Ok(())
                        })();
                        let _ = fs::remove_file(&tmp_db);
                        db_res?;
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
                let cat_port = self.inner.lock().unwrap_or_else(|e| e.into_inner())
                    .http_server.as_ref().map(|s| s.port).unwrap_or(8899);
                let found = ps4_client::discover_consoles_with_catalog(cat_port).await;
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
                let custom_port = match parse_port_u16(payload, "customPort", 0) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let ftp_port = match parse_port_u16(payload, "ftpPort", 2121) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let payload_port = match parse_port_u16(payload, "payloadPort", 9090) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let fw_override = s("firmware");
                if ip.trim().is_empty() { return Some(IpcResponse::err("IP is required")); }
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
                let custom_port = match parse_port_u16(payload, "customPort", 0) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let ftp_port = match parse_port_u16(payload, "ftpPort", 2121) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let payload_port = match parse_port_u16(payload, "payloadPort", 9090) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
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
                let fw_port = if port > 0 { port } else { 8899 };
                let (diag, firewall) = tokio::join!(
                    ps4_client::run_diagnostics(&ip, &local_ip, port, if mp > 0 { Some(mp) } else { None }),
                    async move {
                        tokio::task::spawn_blocking(move || ps4_tools::check_windows_firewall_status(fw_port))
                            .await
                            .unwrap_or_else(|_| ps4_tools::check_windows_firewall_status(fw_port))
                    }
                );
                let advice = ps4_tools::analyze_network_bottleneck(diag.bench_mbps);
                IpcResponse::ok(json!({
                    "diagnostics": diag,
                    "firewall": firewall,
                    "networkAdvice": advice,
                    "ip": diag.ip,
                    "pcLanIp": diag.pc_lan_ip,
                    "pcHttpPort": diag.pc_http_port,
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
                    "hasGraphics": diag.has_graphics,
                    "graphicsError": diag.graphics_error,
                    "firstFlipDone": diag.first_flip_done,
                    "installerInitialized": diag.installer_initialized,
                    "jailbreakMethod": diag.jailbreak_method,
                    "sandboxed": diag.sandboxed,
                    "storageReadable": diag.storage_readable,
                    "ps4ToPcProbe": diag.ps4_to_pc_probe,
                }))
            }


            "repair_firewall" => {
                let port = self.inner.lock().unwrap_or_else(|e| e.into_inner())
                    .http_server.as_ref().map(|s| s.port).unwrap_or(8899);
                let res = tokio::task::spawn_blocking(move || ps4_tools::repair_windows_firewall_rules(port)).await;
                match res {
                    Ok(Ok(msg)) => {
                        let fw = tokio::task::spawn_blocking(move || ps4_tools::check_windows_firewall_status(port))
                            .await
                            .ok();
                        self.log("INFO", &msg);
                        self.toast("ok", &msg);
                        IpcResponse::ok(json!({ "repaired": true, "message": msg, "firewall": fw }))
                    }
                    Ok(Err(e)) => {
                        self.toast("err", &e.to_string());
                        IpcResponse::err(e)
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }


            "sync_installed_apps" => {
                let ip = self.active_ip(&s("ip"));
                if ip.is_empty() { return Some(IpcResponse::err("PS4 offline")); }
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
                if ip.is_empty() { return Some(IpcResponse::err("PS4 offline")); }
                let path = s("path");
                let def_port = self.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.manual_payload_port;
                let port = match parse_port_u16(payload, "port", def_port) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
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
                    return Some(IpcResponse::err("Blocked unofficial GoldHEN URL"));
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
                if ip.is_empty() { return Some(IpcResponse::err("PS4 offline")); }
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
                        let mut apps_list: Vec<Value> = map.values().map(|a| json!({
                            "titleId": a.title_id,
                            "title": a.title,
                            "version": a.version,
                            "sizeBytes": a.size_bytes,
                            "storage": a.storage,
                            "hasPatch": a.has_patch,
                            "dlcCount": a.dlc_ids.len(),
                        })).collect();
                        apps_list.sort_by(|a, b| {
                            let ta = a.get("title").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
                            let tb = b.get("title").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
                            ta.cmp(&tb)
                        });
                        {
                            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                            g.installed_apps = map;
                        }
                        self.recompute_all_advisories();
                        self.push_state();
                        IpcResponse::ok(json!({ "apps": apps_list, "count": apps_list.len() }))
                    }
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
                let port = match parse_port_u16(payload, "port", 9090) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let path = s("path");
                match ps4_client::inject_custom_payload(&ip, port, Path::new(&path)).await {
                    Ok(n) => IpcResponse::ok(json!({ "bytesSent": n })),
                    Err(e) => IpcResponse::err(e),
                }
            }

            // ---------- Saves Manager ----------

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


            "tools_status" => {
                IpcResponse::ok(json!(backport::check_toolchain_status()))
            }


            "pkg_list_entries" => {
                let pkg_path = s("path");
                let pass = s("passcode");
                let res = tokio::task::spawn_blocking(move || pkg::list_pkg_entries(Path::new(&pkg_path), &pass)).await;
                match res {
                    Ok(Ok(list)) => IpcResponse::ok(json!(list)),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "pkg_extract_assets" => {
                let pkg_path = s("path");
                let out_dir = s("outDir");
                let res = tokio::task::spawn_blocking(move || {
                    let p = PathBuf::from(&pkg_path);
                    let stem = p.file_stem().and_then(|n| n.to_str()).unwrap_or("pkg_assets");
                    let od = if out_dir.trim().is_empty() {
                        p.parent().unwrap_or_else(|| Path::new(".")).join(format!("{stem}_assets"))
                    } else {
                        PathBuf::from(&out_dir)
                    };
                    let files = pkg::extract_pkg_assets(&p, &od)?;
                    Ok::<_, anyhow::Error>((od, files))
                }).await;
                match res {
                    Ok(Ok((od, files))) => IpcResponse::ok(json!({ "outputDir": od.to_string_lossy(), "files": files })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "pkg_extract_full" => {
                let pkg_path = s("path");
                let out_dir = s("outDir");
                let pass = s("passcode");
                let res = tokio::task::spawn_blocking(move || {
                    let p = PathBuf::from(&pkg_path);
                    let od = if out_dir.trim().is_empty() {
                        p.parent().unwrap_or_else(|| Path::new(".")).join("extracted_pkgs")
                    } else {
                        PathBuf::from(&out_dir)
                    };
                    backport::extract_pkg_full(&p, &od, &pass)
                }).await;
                match res {
                    Ok(Ok((dir, count))) => IpcResponse::ok(json!({ "outputDir": dir.to_string_lossy(), "fileCount": count })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "pkg_build_from_dir" => {
                let src_dir = s("srcDir");
                let out_dir = s("outDir");
                let content_id = s("contentId");
                let pkg_type = s("pkgType");
                let pass = s("passcode");
                let res = tokio::task::spawn_blocking(move || {
                    let sd = PathBuf::from(&src_dir);
                    let od = if out_dir.trim().is_empty() {
                        sd.parent().unwrap_or_else(|| Path::new(".")).join("built_pkgs")
                    } else {
                        PathBuf::from(&out_dir)
                    };
                    backport::build_pkg_from_dir(&sd, &od, &content_id, &pkg_type, &pass)
                }).await;
                match res {
                    Ok(Ok(pkg_out)) => IpcResponse::ok(json!({ "outputPath": pkg_out.to_string_lossy() })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "pkg_replace_asset" => {
                let pkg_path = s("pkgPath");
                let entry_name = s("entryName");
                let asset_path = s("assetPath");
                let pass = s("passcode");
                let out_dir = s("outDir");
                let res = tokio::task::spawn_blocking(move || {
                    let p = PathBuf::from(&pkg_path);
                    let od = if out_dir.trim().is_empty() {
                        p.parent().unwrap_or_else(|| Path::new(".")).join("modified_pkgs")
                    } else {
                        PathBuf::from(&out_dir)
                    };
                    pkg::replace_pkg_asset_inplace_or_rebuild(&p, &entry_name, Path::new(&asset_path), &pass, &od)
                }).await;
                match res {
                    Ok(Ok(out_pkg)) => IpcResponse::ok(json!({ "outputPath": out_pkg.to_string_lossy() })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "elf_unfself" => {
                let self_path = s("path");
                let target_fw = s("targetFw");
                let res = tokio::task::spawn_blocking(move || {
                    let p = PathBuf::from(&self_path);
                    let stem = p.file_stem().and_then(|n| n.to_str()).unwrap_or("eboot");
                    let out_elf = p.parent().unwrap_or_else(|| Path::new(".")).join(format!("{stem}_unwrapped.elf"));
                    let fw = if target_fw.trim().is_empty() { None } else { Some(target_fw.as_str()) };
                    backport::unwrap_self_to_elf(&p, &out_elf, fw)
                }).await;
                match res {
                    Ok(Ok((op, patches))) => IpcResponse::ok(json!({ "outputPath": op.to_string_lossy(), "elfPatches": patches })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "sfo_load_any" => {
                let path = s("path");
                let res = tokio::task::spawn_blocking(move || -> Result<Value> {
                    let p = PathBuf::from(&path);
                    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                    if ext == "sfo" {
                        let entries = pkg::parse_sfo_file(&p)?;
                        let rows: Vec<Value> = entries.into_iter().map(|(k, v, is_int)| json!({ "key": k, "value": v, "isInt": is_int })).collect();
                        Ok(json!({ "kind": "sfo", "path": p.to_string_lossy(), "entries": rows }))
                    } else {
                        let meta = pkg::parse_pkg_metadata(&p)?;
                        let sfo_bytes = pkg::extract_pkg_sfo_bytes(&p)?;
                        let doc = pkg::SfoDocument::parse(&sfo_bytes)?;
                        let rows: Vec<Value> = doc.list_entries().into_iter().map(|(k, v, is_int)| json!({ "key": k, "value": v, "isInt": is_int })).collect();
                        Ok(json!({ "kind": "pkg", "path": p.to_string_lossy(), "meta": meta, "entries": rows }))
                    }
                }).await;
                match res {
                    Ok(Ok(val)) => IpcResponse::ok(val),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "sfo_export_file" => {
                let pkg_path = s("path");
                let res = tokio::task::spawn_blocking(move || -> Result<PathBuf> {
                    let p = PathBuf::from(&pkg_path);
                    let raw = pkg::extract_pkg_sfo_bytes(&p)?;
                    let stem = p.file_stem().and_then(|n| n.to_str()).unwrap_or("param");
                    let out = p.parent().unwrap_or_else(|| Path::new(".")).join(format!("{stem}_param.sfo"));
                    fs::write(&out, raw)?;
                    Ok(out)
                }).await;
                match res {
                    Ok(Ok(op)) => IpcResponse::ok(json!({ "outputPath": op.to_string_lossy() })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "sfo_save_file" => {
                let path = s("path");
                let entries_raw = payload.get("entries").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                let entries: Vec<(String, String, bool)> = entries_raw
                    .into_iter()
                    .filter_map(|r| {
                        let k = r.get("key")?.as_str()?.trim().to_string();
                        if k.is_empty() { return None; }
                        let v = r.get("value").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let is_int = r.get("isInt").and_then(|x| x.as_bool()).unwrap_or(false);
                        Some((k, v, is_int))
                    })
                    .collect();
                let res = tokio::task::spawn_blocking(move || pkg::save_sfo_file(Path::new(&path), &entries)).await;
                match res {
                    Ok(Ok(())) => IpcResponse::ok(json!({ "saved": true })),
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
                if ip.is_empty() { return Some(IpcResponse::err("PS4 offline")); }
                if let Err(e) = ps4_client::validate_ps4_ip(&ip) {
                    return Some(IpcResponse::err(e));
                }
                let port = match parse_port_u16(payload, "port", 3232) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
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
                let fp_opt = match parse_optional_port_u16(payload, &["port"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let fp = self.resolve_ftp_port(&ip, fp_opt.map(u64::from));
                match goldhen_hub::read_config_ini(&ip, fp).await {
                    Ok(cfg) => IpcResponse::ok(json!(cfg)),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "goldhen_config_save" => {
                let ip = self.active_ip(&s("ip"));
                let fp_opt = match parse_optional_port_u16(payload, &["port"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let fp = self.resolve_ftp_port(&ip, fp_opt.map(u64::from));
                let mut updates: std::collections::BTreeMap<String, String> = payload
                    .get("values")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                if let Some(ft) = updates.get("fan_threshold").and_then(|v| v.trim().parse::<u8>().ok()) {
                    let clamped = ft.clamp(60, 79);
                    updates.insert("fan_threshold".to_string(), clamped.to_string());
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    g.settings.fan_threshold_c = clamped;
                    let _ = storage::save_settings(&g.paths, &g.settings);
                }
                match goldhen_hub::save_config_ini(&ip, fp, updates).await {
                    Ok(cfg) => IpcResponse::ok(json!(cfg)),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "goldhen_plugins_list" => {
                let force = b("force", false);
                match goldhen_hub::list_official_plugins(force).await {
                    Ok(list) => IpcResponse::ok(json!(list)),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "goldhen_plugin_install" => {
                let ip = self.active_ip(&s("ip"));
                let fp_opt = match parse_optional_port_u16(payload, &["port"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let fp = self.resolve_ftp_port(&ip, fp_opt.map(u64::from));
                let enable_in_ini = b("enableInIni", false);
                let section = {
                    let raw = s("section");
                    if raw.trim().is_empty() { "default".to_string() } else { raw.trim().to_string() }
                };
                let sec_opt = if enable_in_ini { Some(section.as_str()) } else { None };
                match goldhen_hub::install_plugin_ftp(&ip, fp, &s("fileName"), &s("downloadUrl"), sec_opt).await {
                    Ok(n) => IpcResponse::ok(json!({ "bytes": n })),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "goldhen_plugins_ini_read" => {
                let ip = self.active_ip(&s("ip"));
                let fp_opt = match parse_optional_port_u16(payload, &["port"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let fp = self.resolve_ftp_port(&ip, fp_opt.map(u64::from));
                match goldhen_hub::read_plugins_ini(&ip, fp).await {
                    Ok(doc) => IpcResponse::ok(json!(doc)),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "goldhen_plugins_ini_save" => {
                let ip = self.active_ip(&s("ip"));
                let fp_opt = match parse_optional_port_u16(payload, &["port"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let fp = self.resolve_ftp_port(&ip, fp_opt.map(u64::from));
                let doc: goldhen_hub::PluginsIniDoc = if let Some(raw) = payload.get("raw").and_then(|v| v.as_str()) {
                    goldhen_hub::PluginsIniDoc::parse(raw)
                } else {
                    match serde_json::from_value(payload.get("doc").cloned().unwrap_or(json!({}))) {
                        Ok(d) => d,
                        Err(e) => return Some(IpcResponse::err(e)),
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
                let force = b("force", false);
                let (installed, q_titles, cache_dir) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let mut qt = std::collections::HashMap::new();
                    for item in &g.queue {
                        let tid = item.title_id.trim().to_ascii_uppercase();
                        if !tid.is_empty() && tid.starts_with("CUSA") {
                            let t = if !item.alias.trim().is_empty() {
                                item.alias.trim().to_string()
                            } else {
                                item.title.trim().to_string()
                            };
                            qt.entry(tid).or_insert(t);
                        }
                    }
                    (g.installed_apps.clone(), qt, g.paths.icons_cache_dir.clone())
                };
                match goldhen_hub::fetch_patches_and_cheats(&installed, &q_titles, Some(&cache_dir), &kind, &query, force).await {
                    Ok(list) => IpcResponse::ok(json!(list)),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "goldhen_patch_cheat_install" => {
                let ip = self.active_ip(&s("ip"));
                let fp_opt = match parse_optional_port_u16(payload, &["port"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let fp = self.resolve_ftp_port(&ip, fp_opt.map(u64::from));
                match goldhen_hub::install_repo_item_ftp(&ip, fp, &s("downloadUrl"), &s("remotePath")).await {
                    Ok(n) => IpcResponse::ok(json!({ "bytes": n })),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "storm_bg_daemon_status" => {
                let ip = self.active_ip(&s("ip"));
                let fp_opt = match parse_optional_port_u16(payload, &["ftpPort", "port"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let sp_opt = match parse_optional_port_u16(payload, &["stormPort"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let fp = self.resolve_ftp_port(&ip, fp_opt.map(u64::from));
                let sp = self.resolve_storm_port(&ip, sp_opt);
                match goldhen_hub::get_storm_bg_daemon_status(&ip, fp, sp).await {
                    Ok(st) => IpcResponse::ok(json!(st)),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "storm_bg_daemon_install" => {
                let ip = self.active_ip(&s("ip"));
                let fp_opt = match parse_optional_port_u16(payload, &["ftpPort", "port"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let sp_opt = match parse_optional_port_u16(payload, &["stormPort"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let fp = self.resolve_ftp_port(&ip, fp_opt.map(u64::from));
                let sp = self.resolve_storm_port(&ip, sp_opt);
                let local_raw = s("localPath");
                let local_path = if local_raw.trim().is_empty() { None } else { Some(PathBuf::from(local_raw.trim())) };
                let section = {
                    let raw = s("section");
                    if raw.trim().is_empty() { "NPXS20001".to_string() } else { raw.trim().to_string() }
                };
                match goldhen_hub::install_storm_bg_daemon(&ip, fp, sp, local_path.as_deref(), &section).await {
                    Ok(st) => IpcResponse::ok(json!(st)),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "storm_bg_daemon_toggle" => {
                let ip = self.active_ip(&s("ip"));
                let fp_opt = match parse_optional_port_u16(payload, &["ftpPort", "port"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let sp_opt = match parse_optional_port_u16(payload, &["stormPort"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let fp = self.resolve_ftp_port(&ip, fp_opt.map(u64::from));
                let sp = self.resolve_storm_port(&ip, sp_opt);
                let enabled = b("enabled", true);
                let uninstall = b("uninstall", false);
                let section = {
                    let raw = s("section");
                    if raw.trim().is_empty() { "NPXS20001".to_string() } else { raw.trim().to_string() }
                };
                match goldhen_hub::toggle_storm_bg_daemon(&ip, fp, sp, enabled, uninstall, &section).await {
                    Ok(st) => IpcResponse::ok(json!(st)),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "storm_bg_daemon_pick" => {
                #[cfg(target_os = "windows")]
                {
                    let picked = tokio::task::spawn_blocking(|| {
                        rfd::FileDialog::new()
                            .add_filter("GoldHEN Plugin", &["prx"])
                            .pick_file()
                    })
                    .await
                    .ok()
                    .flatten();
                    IpcResponse::ok(json!({
                        "path": picked.map(|p| p.to_string_lossy().to_string())
                    }))
                }
                #[cfg(not(target_os = "windows"))]
                {
                    IpcResponse::err("File picker is only supported on desktop Windows")
                }
            }

            // ---------- DB Backup/Restore, Update-Blocker, FPKGi, USB Assistant ----------

            "db_backup" => {
                let ip = self.active_ip(&s("ip"));
                let fp_opt = match parse_optional_port_u16(payload, &["port"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let fp = self.resolve_ftp_port(&ip, fp_opt.map(u64::from));
                let dest = self.inner.lock().unwrap_or_else(|e| e.into_inner()).paths.saves_dir.join("db_backups");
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
                let fp_opt = match parse_optional_port_u16(payload, &["port"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let fp = self.resolve_ftp_port(&ip, fp_opt.map(u64::from));
                let res = tokio::task::spawn_blocking(move || ps4_tools::restore_ps4_databases(&ip, fp, Path::new(&dir))).await;
                match res {
                    Ok(Ok(files)) => IpcResponse::ok(json!({ "restored": files })),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "update_blocker_check" => {
                let ip = self.active_ip(&s("ip"));
                let fp_opt = match parse_optional_port_u16(payload, &["port"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let fp = self.resolve_ftp_port(&ip, fp_opt.map(u64::from));
                let res = tokio::task::spawn_blocking(move || ps4_tools::check_update_blocker(&ip, fp)).await;
                match res {
                    Ok(Ok(st)) => IpcResponse::ok(json!(st)),
                    Ok(Err(e)) => IpcResponse::err(e),
                    Err(e) => IpcResponse::err(e),
                }
            }


            "update_blocker_install" => {
                let ip = self.active_ip(&s("ip"));
                let fp_opt = match parse_optional_port_u16(payload, &["port"]) {
                    Ok(p) => p,
                    Err(e) => return Some(IpcResponse::err(e)),
                };
                let fp = self.resolve_ftp_port(&ip, fp_opt.map(u64::from));
                let res = tokio::task::spawn_blocking(move || ps4_tools::install_update_blocker(&ip, fp)).await;
                match res {
                    Ok(Ok(st)) => IpcResponse::ok(json!(st)),
                    Ok(Err(e)) => IpcResponse::err(e),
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


            _ => return None,
        };
        Some(resp)
    }

    fn resolve_storm_port(&self, ip: &str, explicit_port: Option<u16>) -> u16 {
        if let Some(p) = explicit_port.filter(|&p| p > 0) {
            return p;
        }
        let target_ip = ip.trim();
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = g.settings.consoles.iter().find(|c| c.ip == target_ip && c.storm_port > 0) {
            return c.storm_port;
        }
        if let Some(c) = g
            .settings
            .active_console()
            .filter(|c| c.storm_port > 0 && (target_ip.is_empty() || c.ip == target_ip))
        {
            return c.storm_port;
        }
        12813
    }
}

fn parse_optional_port_u16(payload: &Value, keys: &[&str]) -> std::result::Result<Option<u16>, String> {
    for key in keys {
        if let Some(v) = payload.get(*key) {
            if v.is_null() {
                continue;
            }
            let raw = v
                .as_u64()
                .ok_or_else(|| format!("Invalid {key}: expected integer port 0..=65535"))?;
            if raw > 65535 {
                return Err(format!("Invalid {key}: port {raw} exceeds 65535"));
            }
            return Ok(Some(raw as u16));
        }
    }
    Ok(None)
}

fn parse_port_u16(payload: &Value, key: &str, default: u16) -> std::result::Result<u16, String> {
    match parse_optional_port_u16(payload, &[key])? {
        Some(p) => Ok(p),
        None => Ok(default),
    }
}
