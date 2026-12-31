//! Android JNI bridge exposing storm_ps4_sender_core + local axum server to Kotlin WebView shell.
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use jni::objects::{JClass, JString};
use jni::sys::{jint, jstring};
use jni::JNIEnv;
use serde_json::json;
use tokio::sync::broadcast;

use crate::ipc::{AppController, HostBridge};
use crate::models::UserEvent;
use crate::storage::StoragePaths;
use crate::web;

struct AndroidHandle {
    endpoint: String,
    ctrl: AppController,
}

static SERVER: OnceLock<AndroidHandle> = OnceLock::new();

struct AndroidHostBridge {
    events_tx: broadcast::Sender<String>,
}

impl AndroidHostBridge {
    fn emit(&self, kind: &str, payload: serde_json::Value) {
        let _ = self.events_tx.send(json!({ "event": kind, "payload": payload }).to_string());
    }
}

impl HostBridge for AndroidHostBridge {
    fn platform(&self) -> &'static str { "android" }

    fn emit_event(&self, event: UserEvent) {
        match event {
            UserEvent::PushState(v) => self.emit("state", *v),
            UserEvent::Toast { kind, text } => self.emit("toast", json!({ "kind": kind, "text": text })),
            UserEvent::UpdateCheckDone(info) => self.emit("update_checked", json!(info)),
            UserEvent::UpdateDownloadProgress { downloaded, total, percent, status } => {
                self.emit("update_download", json!({ "downloaded": downloaded, "total": total, "percent": percent, "status": status }));
            }
            UserEvent::OpenAuthBrowser { site, url } => self.emit("action", json!({ "action": "authBrowser", "site": site, "url": url })),
            UserEvent::KlogLine(v) => self.emit("klog_line", *v),
            UserEvent::BackportProgress { percent, stage } => self.emit("backport_progress", json!({ "percent": percent, "stage": stage })),
            UserEvent::GoldHenUpdated => self.emit("goldhen_updated", json!({})),
            UserEvent::CatalogSynced { site, added, total, updated_at } => {
                self.emit("catalog_sync", json!({ "site": site, "added": added, "total": total, "updatedAt": updated_at }));
            }
            UserEvent::OpenKofiGoldHen { url, .. } => self.emit("action", json!({ "action": "openExternal", "url": url })),
            UserEvent::ExternalArg(s) => {
                if s == "open_about" {
                    self.emit("open_about", json!({}));
                } else {
                    self.emit("picked", json!(s));
                }
            }
            UserEvent::TrayExit => self.emit("action", json!({ "action": "exitApp" })),
            _ => {}
        }
    }

    fn pick_files(&self, _ctrl: AppController, mode: String) {
        self.emit("action", json!({ "action": "pickFiles", "mode": mode }));
    }
    fn pick_folder(&self, _ctrl: AppController, target: String) {
        self.emit("action", json!({ "action": "pickFolder", "target": target }));
    }
    fn open_external(&self, url: String) {
        self.emit("action", json!({ "action": "openExternal", "url": url }));
    }
    fn open_auth_browser(&self, site: String, url: String) {
        self.emit("action", json!({ "action": "authBrowser", "site": site, "url": url }));
    }
    fn open_kofi_goldhen(&self, _tag: String, url: String) {
        self.open_external(url);
    }
    fn window_cmd(&self, cmd: String) {
        if cmd == "close" || cmd == "exit" {
            self.emit("action", json!({ "action": "exitApp" }));
        }
    }
    fn install_update_file(&self, path: String) {
        self.emit("action", json!({ "action": "installApk", "path": path }));
    }
    fn set_clipboard(&self, text: String) {
        self.emit("action", json!({ "action": "copyText", "text": text }));
    }
    fn show_in_folder(&self, path: String) {
        self.emit("action", json!({ "action": "sharePath", "path": path }));
    }
    fn open_path(&self, path: String) {
        self.emit("action", json!({ "action": "openPath", "path": path }));
    }
}

fn jstr(env: &mut JNIEnv, s: JString) -> String {
    env.get_string(&s).map(|v| v.into()).unwrap_or_default()
}

#[no_mangle]
pub extern "system" fn Java_com_storm_ps4pkgsender_RustCore_startServer(
    mut env: JNIEnv,
    _class: JClass,
    data_dir: JString,
    os_lang: JString,
) -> jstring {
    let ddir = jstr(&mut env, data_dir);
    let lang = jstr(&mut env, os_lang);

    let handle = SERVER.get_or_init(|| {
        let rt = Arc::new(tokio::runtime::Runtime::new().unwrap_or_else(|_| {
            tokio::runtime::Builder::new_current_thread().enable_all().build().expect("fallback rt")
        }));
        let (events_tx, _) = broadcast::channel::<String>(256);
        let (port, token, web_state) = web::start_server(rt.clone(), events_tx.clone());
        let data_root = PathBuf::from(&ddir);
        crate::storage::init_secret_key_dir(&data_root);
        crate::storage::set_android_os_language(&lang);
        let paths = StoragePaths::resolve(Some(&data_root));
        let host: Arc<dyn HostBridge> = Arc::new(AndroidHostBridge { events_tx });
        let ctrl = AppController::new(paths, Some(&lang), host, rt);
        *web_state.ctrl.lock().unwrap_or_else(|e| e.into_inner()) = Some(ctrl.clone());
        AndroidHandle { endpoint: format!("{port}:{token}"), ctrl }
    });

    env.new_string(&handle.endpoint)
        .or_else(|_| env.new_string(""))
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_storm_ps4pkgsender_RustCore_cancelAllTasks(
    _env: JNIEnv,
    _class: JClass,
) {
    let Some(h) = SERVER.get() else { return; };
    let _ = h.ctrl.cancel_all_tasks();
}

#[no_mangle]
pub extern "system" fn Java_com_storm_ps4pkgsender_RustCore_onFilesPicked(
    mut env: JNIEnv,
    _class: JClass,
    paths_json: JString,
    mode: JString,
) {
    let Some(h) = SERVER.get() else { return; };
    let raw = jstr(&mut env, paths_json);
    let m = jstr(&mut env, mode);
    if let Ok(paths) = serde_json::from_str::<Vec<String>>(&raw) {
        if m.is_empty() || m == "pkg" {
            h.ctrl.add_paths_to_queue(paths);
        } else if let Some(first) = paths.first() {
            h.ctrl.host.emit_event(UserEvent::Toast { kind: "info".into(), text: format!("Selected: {first}") });
            h.ctrl.host.emit_event(UserEvent::ExternalArg(format!("picked:{m}:{first}")));
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_storm_ps4pkgsender_RustCore_onFolderPicked(
    mut env: JNIEnv,
    _class: JClass,
    path: JString,
    target: JString,
) {
    let Some(h) = SERVER.get() else { return; };
    let p = jstr(&mut env, path);
    let t = jstr(&mut env, target);
    if p.is_empty() { return; }
    if t == "pkgs" {
        h.ctrl.add_paths_to_queue(vec![p]);
        return;
    }
    let mut g = h.ctrl.inner.lock().unwrap_or_else(|e| e.into_inner());
    match t.as_str() {
        "downloads" => g.settings.download_dir = p,
        "extract" => g.settings.extract_dir = p,
        "saves" => g.settings.save_backup_dir = p,
        "backportOut" | "dumpOut" | "dbRestore" => {
            drop(g);
            h.ctrl.host.emit_event(UserEvent::ExternalArg(format!("picked:{t}:{p}")));
            return;
        }
        _ => g.settings.download_dir = p,
    }
    let _ = crate::storage::save_settings(&g.paths, &g.settings);
    drop(g);
    h.ctrl.push_state();
}

#[no_mangle]
pub extern "system" fn Java_com_storm_ps4pkgsender_RustCore_onAuthCookies(
    mut env: JNIEnv,
    _class: JClass,
    site: JString,
    cookie: JString,
    user_agent: JString,
) {
    let Some(h) = SERVER.get() else { return; };
    let s = jstr(&mut env, site);
    let ck = jstr(&mut env, cookie);
    let ua = jstr(&mut env, user_agent);
    if !ck.is_empty() {
        h.ctrl.apply_auth_cookies(&s, &ck, &ua);
    }
}

static EXTERNAL_ROOTS: OnceLock<std::sync::Mutex<Vec<String>>> = OnceLock::new();

pub fn android_extra_roots() -> Vec<String> {
    EXTERNAL_ROOTS
        .get_or_init(|| std::sync::Mutex::new(Vec::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

#[no_mangle]
pub extern "system" fn Java_com_storm_ps4pkgsender_RustCore_setExternalStorageRoots(
    mut env: JNIEnv,
    _class: JClass,
    roots_json: JString,
) {
    let raw = jstr(&mut env, roots_json);
    if let Ok(list) = serde_json::from_str::<Vec<String>>(&raw) {
        let mut g = EXTERNAL_ROOTS
            .get_or_init(|| std::sync::Mutex::new(Vec::new()))
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *g = list;
    }
}

#[no_mangle]
pub extern "system" fn Java_com_storm_ps4pkgsender_RustCore_getActiveTaskCount(
    _env: JNIEnv,
    _class: JClass,
) -> jint {
    SERVER.get().map(|h| h.ctrl.active_summary().0 as jint).unwrap_or(0)
}

#[no_mangle]
pub extern "system" fn Java_com_storm_ps4pkgsender_RustCore_getActiveTaskLabel(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let label = SERVER.get().map(|h| h.ctrl.active_summary().1).unwrap_or_default();
    env.new_string(&label)
        .or_else(|_| env.new_string(""))
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
