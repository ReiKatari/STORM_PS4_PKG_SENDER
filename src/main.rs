#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::json;
use storm_ps4_sender_core::ipc::{AppController, HostBridge};
use storm_ps4_sender_core::models::{APP_NAME, UserEvent};
use storm_ps4_sender_core::services::{goldhen, rutracker};
use storm_ps4_sender_core::storage::{self, StoragePaths};
use storm_ps4_sender_core::{taskbar, tray, web};
use tao::dpi::{LogicalSize, Size};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::WindowExtWindows;
use tao::window::{Icon, ResizeDirection, WindowBuilder};
use tokio::sync::broadcast;
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM,
    LRESULT, RECT, WAIT_OBJECT_0, WPARAM,
};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, MonitorFromWindow,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent,
    WaitForSingleObject,
};
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CallWindowProcW, ChangeWindowMessageFilterEx, EnumWindows,
    GetWindowLongPtrW, GetWindowPlacement, GetWindowRect, GetWindowTextW, GWL_STYLE, GWLP_WNDPROC,
    HTMAXBUTTON, IsIconic, IsZoomed, MSGFLT_ALLOW, SW_RESTORE, SW_SHOW, SW_SHOWMAXIMIZED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, WINDOWPLACEMENT, WM_NCHITTEST, WM_NCLBUTTONDOWN, WNDPROC,
    WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_THICKFRAME,
};
use wry::{DragDropEvent, WebContext, WebViewBuilder};

const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const ASFW_ANY: u32 = u32::MAX;
const SINGLE_INSTANCE_MUTEX: &str = "Local\\STORM_PS4_PKG_SENDER_SingleInstanceMutex";
const SINGLE_INSTANCE_WAKE_EVENT: &str = "Local\\STORM_PS4_PKG_SENDER_WakeEvent";
static PREV_WNDPROC: AtomicIsize = AtomicIsize::new(0);

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn cli_ipc_handoff_path() -> std::path::PathBuf {
    std::env::temp_dir().join("storm_ps4_pkg_sender_cli_handoff.json")
}

fn write_cli_handoff_args(args: &[String]) {
    if args.is_empty() {
        return;
    }
    if let Ok(bytes) = serde_json::to_vec(args) {
        let _ = storage::atomic_write(&cli_ipc_handoff_path(), &bytes);
    }
}

fn take_cli_handoff_args() -> Vec<String> {
    let p = cli_ipc_handoff_path();
    let Ok(txt) = std::fs::read_to_string(&p) else { return Vec::new(); };
    let _ = std::fs::remove_file(&p);
    serde_json::from_str::<Vec<String>>(&txt).unwrap_or_default()
}

unsafe fn bring_window_to_front(hwnd: HWND) {
    ShowWindow(hwnd, SW_SHOW);
    if IsIconic(hwnd) != 0 {
        ShowWindow(hwnd, SW_RESTORE);
    }
    SetForegroundWindow(hwnd);
}

unsafe fn clamp_window_to_monitor(x: i32, y: i32, w: i32, h: i32) -> (i32, i32, i32, i32) {
    let rc = RECT { left: x, top: y, right: x + w.max(800), bottom: y + h.max(500) };
    let hmon = MonitorFromRect(&rc, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if !hmon.is_null() && GetMonitorInfoW(hmon, &mut mi) != 0 {
        let work = mi.rcWork;
        let work_w = (work.right - work.left).max(800);
        let work_h = (work.bottom - work.top).max(500);
        let cw = w.clamp(1140.min(work_w), work_w);
        let ch = h.clamp(680.min(work_h), work_h);
        let cx = x.clamp(work.left, (work.right - cw).max(work.left));
        let cy = y.clamp(work.top, (work.bottom - ch).max(work.top));
        return (cx, cy, cw, ch);
    }
    (x, y, w.max(1140), h.max(680))
}

unsafe fn save_window_placement(hwnd: HWND, ctrl: &AppController, persist_disk: bool) {
    if IsIconic(hwnd) != 0 {
        return;
    }
    let mut wp: WINDOWPLACEMENT = std::mem::zeroed();
    wp.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
    if GetWindowPlacement(hwnd, &mut wp) == 0 {
        return;
    }
    let maximized = IsZoomed(hwnd) != 0 || wp.showCmd == SW_SHOWMAXIMIZED as u32;
    let mut rc = wp.rcNormalPosition;
    if !maximized {
        let mut live_rc: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut live_rc) != 0 {
            rc = live_rc;
        }
    }
    let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if !hmon.is_null() && GetMonitorInfoW(hmon, &mut mi) != 0 {
        let _ = mi.rcWork;
    }
    let w = (rc.right - rc.left).max(1140);
    let h = (rc.bottom - rc.top).max(680);
    let (cx, cy, cw, ch) = clamp_window_to_monitor(rc.left, rc.top, w, h);
    let mut g = ctrl.inner.lock().unwrap_or_else(|e| e.into_inner());
    g.settings.window_x = Some(cx);
    g.settings.window_y = Some(cy);
    g.settings.window_w = cw as u32;
    g.settings.window_h = ch as u32;
    g.settings.window_maximized = maximized;
    if persist_disk {
        let _ = storage::save_settings(&g.paths, &g.settings);
    }
}

unsafe extern "system" fn storm_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCHITTEST {
        let sx = (lparam as i32 & 0xFFFF) as i16 as i32;
        let sy = ((lparam as i32 >> 16) & 0xFFFF) as i16 as i32;
        let mut rc: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut rc) != 0 {
            let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
            let bar_h = (42.0 * dpi).round() as i32;
            let btn_w = (34.0 * dpi).round() as i32;
            let pad_r = (10.0 * dpi).round() as i32;
            let gap = (8.0 * dpi).round() as i32;
            let max_right = rc.right - pad_r - btn_w - gap;
            let max_left = max_right - btn_w;
            if sy >= rc.top && sy <= rc.top + bar_h && sx >= max_left && sx <= max_right {
                return HTMAXBUTTON as LRESULT;
            }
        }
    } else if msg == WM_NCLBUTTONDOWN && wparam == HTMAXBUTTON as usize {
        if IsZoomed(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        } else {
            ShowWindow(hwnd, SW_SHOWMAXIMIZED);
        }
        return 0;
    }
    let prev = PREV_WNDPROC.load(Ordering::Relaxed);
    if prev != 0 {
        let proc_fn: WNDPROC = std::mem::transmute(prev);
        return CallWindowProcW(proc_fn, hwnd, msg, wparam, lparam);
    }
    0
}

fn handle_cli_or_uri_args(ctrl: &AppController, args: Vec<String>) {
    let mut local_paths = Vec::new();
    for raw in args {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.to_ascii_lowercase().starts_with("storm://") {
            if let Ok(parsed) = url::Url::parse(trimmed) {
                for (k, v) in parsed.query_pairs() {
                    if k.eq_ignore_ascii_case("path") || k.eq_ignore_ascii_case("pkg") {
                        let p = v.trim();
                        if !p.is_empty() {
                            local_paths.push(p.to_string());
                        }
                    } else if k.eq_ignore_ascii_case("tab") {
                        let t = v.trim();
                        if t.eq_ignore_ascii_case("about") {
                            ctrl.host.emit_event(UserEvent::ExternalArg("open_about".to_string()));
                        } else if !t.is_empty() {
                            ctrl.host.emit_event(UserEvent::ExternalArg(format!("open_tab:{t}")));
                        }
                    }
                }
            }
        } else {
            local_paths.push(trimmed.to_string());
        }
    }
    if !local_paths.is_empty() {
        ctrl.add_paths_to_queue(local_paths);
    }
}

unsafe fn fallback_activate_existing_window() {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW;
    unsafe extern "system" fn enum_proc(hwnd: HWND, _lp: LPARAM) -> BOOL {
        let mut cls_buf = [0u16; 128];
        let clen = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
        if clen > 0 {
            let cls = String::from_utf16_lossy(&cls_buf[..clen as usize]);
            if cls.contains("StormPs4SenderTray") || cls.contains("StormPs4SenderDarkMenu") {
                return 1;
            }
        }
        let mut buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if len > 0 {
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            if title == APP_NAME {
                bring_window_to_front(hwnd);
                return 0;
            }
        }
        1
    }
    EnumWindows(Some(enum_proc), 0);
}

fn load_icon() -> Option<Icon> {
    let img = image::load_from_memory(ICON_PNG).ok()?.resize(64, 64, image::imageops::FilterType::Lanczos3).to_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).ok()
}

struct WinHost {
    proxy: EventLoopProxy<UserEvent>,
    events_tx: broadcast::Sender<String>,
}

impl WinHost {
    fn emit_sse(&self, kind: &str, payload: serde_json::Value) {
        let _ = self.events_tx.send(json!({ "event": kind, "payload": payload }).to_string());
    }
}

impl HostBridge for WinHost {
    fn platform(&self) -> &'static str { "windows" }

    fn emit_event(&self, event: UserEvent) {
        match &event {
            UserEvent::PushState(v) => self.emit_sse("state", (**v).clone()),
            UserEvent::Toast { kind, text } => self.emit_sse("toast", json!({ "kind": kind, "text": text })),
            UserEvent::UpdateCheckDone(info) => self.emit_sse("update_checked", json!(info)),
            UserEvent::UpdateDownloadProgress { downloaded, total, percent, status } => {
                self.emit_sse("update_download", json!({ "downloaded": downloaded, "total": total, "percent": percent, "status": status }));
            }
            UserEvent::OpenAuthBrowser { site, url } => {
                self.emit_sse("action", json!({ "action": "authBrowser", "site": site, "url": url }));
            }
            UserEvent::KlogLine(v) => {
                self.emit_sse("klog_line", (**v).clone());
            }
            UserEvent::BackportProgress { percent, stage } => {
                self.emit_sse("backport_progress", json!({ "percent": percent, "stage": stage }));
            }
            UserEvent::GoldHenUpdated => {
                self.emit_sse("goldhen_updated", json!({}));
            }
            UserEvent::CatalogSynced { site, added, total, updated_at } => {
                self.emit_sse("catalog_sync", json!({ "site": site, "added": added, "total": total, "updatedAt": updated_at }));
            }
            _ => {}
        }
        let _ = self.proxy.send_event(event);
    }

    fn pick_files(&self, ctrl: AppController, mode: String) {
        let rt = Arc::clone(&ctrl.rt);
        rt.spawn(async move {
            let m = mode.clone();
            let picked = tokio::task::spawn_blocking(move || {
                let mut dlg = rfd::FileDialog::new();
                if m == "payload" {
                    dlg = dlg.add_filter("PS4 Payloads", &["bin", "elf"]);
                } else if m == "archive" {
                    dlg = dlg.add_filter("Archives", &["zip", "7z", "rar", "tar", "zst", "001"]);
                } else if m == "backup" {
                    dlg = dlg.add_filter("Save Backups", &["zip"]);
                } else if m == "fpkgi" {
                    dlg = dlg.add_filter("FPKGi JSON", &["json"]);
                } else if m == "archive_stream" {
                    dlg = dlg.add_filter("Uncompressed ZIP PKGs", &["zip"]);
                } else if m == "goldhen" {
                    dlg = dlg.add_filter("GoldHEN Archive / Payload", &["7z", "zip", "bin"]);
                } else {
                    dlg = dlg.add_filter("PS4 Packages", &["pkg", "zip"]);
                }
                dlg.pick_files()
            })
            .await
            .ok()
            .flatten();
            if let Some(files) = picked {
                let strs: Vec<String> = files.into_iter().map(|p| p.to_string_lossy().to_string()).collect();
                if mode == "pkg" || mode.is_empty() {
                    ctrl.add_paths_to_queue(strs);
                } else if let Some(first) = strs.first() {
                    ctrl.host.emit_event(UserEvent::Toast { kind: "info".into(), text: format!("Selected: {first}") });
                    ctrl.host.emit_event(UserEvent::ExternalArg(format!("picked:{mode}:{first}")));
                }
            }
        });
    }

    fn pick_folder(&self, ctrl: AppController, target: String) {
        let rt = Arc::clone(&ctrl.rt);
        rt.spawn(async move {
            let picked = tokio::task::spawn_blocking(|| rfd::FileDialog::new().pick_folder())
                .await
                .ok()
                .flatten();
            if let Some(folder) = picked {
                let s = folder.to_string_lossy().to_string();
                if target == "pkgs" {
                    ctrl.add_paths_to_queue(vec![s]);
                    return;
                }
                let mut g = ctrl.inner.lock().unwrap_or_else(|e| e.into_inner());
                match target.as_str() {
                    "downloads" => g.settings.download_dir = s,
                    "extract" => g.settings.extract_dir = s,
                    "saves" => g.settings.save_backup_dir = s,
                    "backportOut" | "dumpOut" | "dbRestore" => {
                        drop(g);
                        ctrl.host.emit_event(UserEvent::ExternalArg(format!("picked:{target}:{s}")));
                        return;
                    }
                    _ => g.settings.download_dir = s,
                }
                let _ = storage::save_settings(&g.paths, &g.settings);
                drop(g);
                ctrl.push_state();
            }
        });
    }

    fn open_external(&self, url: String) {
        if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("magnet:") {
            let _ = open::that(url);
        }
    }

    fn open_auth_browser(&self, site: String, url: String) {
        let _ = open::that(&url);
        let _ = self.proxy.send_event(UserEvent::OpenAuthBrowser { site, url });
    }

    fn open_kofi_goldhen(&self, tag: String, url: String) {
        let _ = self.proxy.send_event(UserEvent::OpenKofiGoldHen { tag, url });
    }

    fn window_cmd(&self, cmd: String) {
        let _ = self.proxy.send_event(UserEvent::WindowCmd(cmd));
    }

    fn install_update_file(&self, path: String) {
        let _ = open::that(path);
        let _ = self.proxy.send_event(UserEvent::TrayExit);
    }

    fn set_clipboard(&self, text: String) {
        unsafe {
            if OpenClipboard(ptr::null_mut()) != 0 {
                EmptyClipboard();
                let w = wide(&text);
                let sz = w.len() * 2;
                let mem = GlobalAlloc(GMEM_MOVEABLE, sz);
                if !mem.is_null() {
                    let dst = GlobalLock(mem) as *mut u16;
                    if !dst.is_null() {
                        ptr::copy_nonoverlapping(w.as_ptr(), dst, w.len());
                        GlobalUnlock(mem);
                        let _ = SetClipboardData(13u32, mem); // CF_UNICODETEXT
                    }
                }
                CloseClipboard();
            }
        }
    }

    fn show_in_folder(&self, path: String) {
        let p = std::path::Path::new(&path);
        if p.is_dir() {
            let _ = std::process::Command::new("explorer.exe").arg(&path).spawn();
        } else {
            let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{path}")).spawn();
        }
    }
}

fn main() {
    let (single_instance_mutex_raw, wake_event_raw) = unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let app_id = wide("STORM.PS4_PKG_SENDER");
        let _ = SetCurrentProcessExplicitAppUserModelID(app_id.as_ptr());

        // Law 68: Single Instance Mutex + IPC wake-up event for tray/taskbar restore
        let mname = wide(SINGLE_INSTANCE_MUTEX);
        let wname = wide(SINGLE_INSTANCE_WAKE_EVENT);
        let mutex = CreateMutexW(ptr::null(), 1, mname.as_ptr());
        let err = GetLastError();
        if err == ERROR_ALREADY_EXISTS || (mutex.is_null() && err == ERROR_ACCESS_DENIED) {
            let forward_args: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with('-')).collect();
            write_cli_handoff_args(&forward_args);
            AllowSetForegroundWindow(ASFW_ANY);
            let ev = OpenEventW(EVENT_MODIFY_STATE, 0, wname.as_ptr());
            if !ev.is_null() {
                SetEvent(ev);
                CloseHandle(ev);
            }
            fallback_activate_existing_window();
            if !mutex.is_null() {
                CloseHandle(mutex);
            }
            return;
        }
        let wake_event = CreateEventW(ptr::null(), 0, 0, wname.as_ptr());
        (mutex as usize, wake_event as usize)
    };

    let rt = Arc::new(tokio::runtime::Runtime::new().expect("tokio runtime"));
    let (events_tx, _) = broadcast::channel::<String>(256);
    let (port, token, web_state) = web::start_server(rt.clone(), events_tx.clone());

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let paths = StoragePaths::resolve(None);
    {
        let panic_paths = paths.clone();
        std::panic::set_hook(Box::new(move |info| {
            let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
                (*s).to_string()
            } else if let Some(s) = info.payload().downcast_ref::<String>() {
                s.clone()
            } else {
                "unknown panic".to_string()
            };
            let loc = info
                .location()
                .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
                .unwrap_or_else(|| "unknown location".to_string());
            storage::append_log(&panic_paths, "PANIC", &format!("{payload} at {loc}"));
        }));
    }
    rutracker::load_delta_cache(&paths.icons_cache_dir);
    let host: Arc<dyn HostBridge> = Arc::new(WinHost { proxy: proxy.clone(), events_tx: events_tx.clone() });
    let ctrl = AppController::new(paths.clone(), None, host, rt.clone());
    *web_state.ctrl.lock().unwrap_or_else(|e| e.into_inner()) = Some(ctrl.clone());

    // Add CLI arguments (e.g. double-clicked .pkg file or storm:// URI)
    let cli_args: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with('-')).collect();
    if !cli_args.is_empty() {
        handle_cli_or_uri_args(&ctrl, cli_args);
    }

    let (init_lang, init_theme, init_accent, saved_win_x, saved_win_y, saved_win_w, saved_win_h, saved_win_max) = {
        let g = ctrl.inner.lock().unwrap_or_else(|e| e.into_inner());
        (
            storage::resolve_effective_lang(&g.settings.language),
            g.settings.theme.clone(),
            g.settings.accent.clone(),
            g.settings.window_x,
            g.settings.window_y,
            g.settings.window_w,
            g.settings.window_h,
            g.settings.window_maximized,
        )
    };
    let tray_handle = tray::TrayHandle::spawn(proxy.clone(), init_lang, init_theme.clone(), init_accent);
    let taskbar_ctrl = taskbar::TaskbarController::new();

    let window = WindowBuilder::new()
        .with_title(APP_NAME)
        .with_decorations(false)
        .with_resizable(true)
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(1140.0, 680.0))
        .with_window_icon(load_icon())
        .build(&event_loop)
        .expect("create window");

    let hwnd = window.hwnd() as isize;
    unsafe {
        let dark: i32 = if init_theme.eq_ignore_ascii_case("day") { 0 } else { 1 };
        DwmSetWindowAttribute(hwnd as HWND, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
        ChangeWindowMessageFilterEx(hwnd as HWND, 0x0233, MSGFLT_ALLOW, ptr::null_mut()); // WM_DROPFILES
        ChangeWindowMessageFilterEx(hwnd as HWND, 0x004A, MSGFLT_ALLOW, ptr::null_mut()); // WM_COPYDATA
        ChangeWindowMessageFilterEx(hwnd as HWND, 0x0049, MSGFLT_ALLOW, ptr::null_mut()); // WM_COPYGLOBALDATA

        // Law 70: ensure native Win11 Snap styles and HTMAXBUTTON Snap Layouts hit-test
        let cur_style = GetWindowLongPtrW(hwnd as HWND, GWL_STYLE) as u32;
        let snap_style = cur_style | WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX;
        if snap_style != cur_style {
            SetWindowLongPtrW(hwnd as HWND, GWL_STYLE, snap_style as isize);
        }
        let prev = SetWindowLongPtrW(hwnd as HWND, GWLP_WNDPROC, storm_wnd_proc as *const () as isize);
        if prev != 0 {
            PREV_WNDPROC.store(prev, Ordering::Relaxed);
        }

        // Law 70: restore saved window placement clamped to active monitor work area (rcWork)
        if saved_win_w >= 800 && saved_win_h >= 500 {
            let sw = saved_win_w as i32;
            let sh = saved_win_h as i32;
            if let (Some(sx), Some(sy)) = (saved_win_x, saved_win_y) {
                let (cx, cy, cw, ch) = clamp_window_to_monitor(sx, sy, sw, sh);
                SetWindowPos(hwnd as HWND, ptr::null_mut(), cx, cy, cw, ch, SWP_NOZORDER | SWP_NOACTIVATE);
            } else {
                let (_, _, cw, ch) = clamp_window_to_monitor(0, 0, sw, sh);
                SetWindowPos(hwnd as HWND, ptr::null_mut(), 0, 0, cw, ch, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
        if saved_win_max {
            window.set_maximized(true);
        }
    }
    taskbar_ctrl.set_tooltip(hwnd, APP_NAME);

    let wv_data = paths.root_dir.join("webview");
    let mut web_ctx = WebContext::new(Some(wv_data));
    let ctrl_drop = ctrl.clone();
    let proxy_ipc = proxy.clone();
    let url = format!("http://127.0.0.1:{port}/?token={token}");

    let _webview = WebViewBuilder::new_with_web_context(&mut web_ctx)
        .with_url(&url)
        .with_ipc_handler(move |req| {
            let body = req.body();
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
                let cmd = v.get("cmd").and_then(|x| x.as_str()).unwrap_or("");
                if cmd == "window_cmd" {
                    if let Some(act) = v.get("action").and_then(|x| x.as_str()) {
                        let _ = proxy_ipc.send_event(UserEvent::WindowCmd(act.to_string()));
                    }
                } else if cmd == "force_quit" {
                    let _ = proxy_ipc.send_event(UserEvent::TrayExit);
                }
            }
        })
        .with_drag_drop_handler(move |ev| {
            if let DragDropEvent::Drop { paths, .. } = ev {
                let strs: Vec<String> = paths.into_iter().map(|p| p.to_string_lossy().to_string()).collect();
                ctrl_drop.add_paths_to_queue(strs);
            }
            true
        })
        .build(&window)
        .expect("build webview2");

    // Silent background auto-update check (respects user's preferred mirror & skipped version)
    let ctrl_upd = ctrl.clone();
    let (auto_upd, mirror, skipped) = {
        let g = ctrl.inner.lock().unwrap_or_else(|e| e.into_inner());
        (g.settings.auto_check_updates, g.settings.update_mirror.clone(), g.settings.skipped_version.clone())
    };
    if auto_upd {
        rt.spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            let info = storm_ps4_sender_core::services::updater::check_for_updates(false, &mirror).await;
            if info.has_update && info.latest_version != skipped {
                ctrl_upd.host.emit_event(UserEvent::UpdateCheckDone(info));
            }
        });
    }

    let quitting = Arc::new(Mutex::new(false));
    if wake_event_raw != 0 {
        let proxy_wake = proxy.clone();
        let quitting_wake = Arc::clone(&quitting);
        let _ = std::thread::Builder::new()
            .name("storm-wake-listener".to_string())
            .spawn(move || unsafe {
                let handle = wake_event_raw as HANDLE;
                while WaitForSingleObject(handle, INFINITE) == WAIT_OBJECT_0 {
                    if *quitting_wake.lock().unwrap_or_else(|e| e.into_inner()) {
                        break;
                    }
                    let _ = proxy_wake.send_event(UserEvent::TrayOpen);
                }
            });
    }
    let _ = Size::Logical(LogicalSize::new(1280.0, 800.0));
    let main_window_id = window.id();
    let root_dir_for_kofi = paths.root_dir.clone();
    let mut kofi_popup: Option<(tao::window::Window, wry::WebView)> = None;

    event_loop.run(move |event, target, flow| {
        let _keep_mutex = single_instance_mutex_raw;
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { window_id, event: WindowEvent::Moved(_) | WindowEvent::Resized(_), .. } => {
                if window_id == main_window_id {
                    unsafe { save_window_placement(hwnd as HWND, &ctrl, false); }
                }
            }
            Event::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. } => {
                if let Some((ref pw, _)) = kofi_popup {
                    if window_id == pw.id() {
                        kofi_popup = None;
                        return;
                    }
                }
                if window_id != main_window_id {
                    return;
                }
                unsafe { save_window_placement(hwnd as HWND, &ctrl, true); }
                let is_quit = *quitting.lock().unwrap_or_else(|e| e.into_inner());
                let to_tray = ctrl.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.close_to_tray;
                if is_quit || !to_tray {
                    *quitting.lock().unwrap_or_else(|e| e.into_inner()) = true;
                    if wake_event_raw != 0 {
                        unsafe { SetEvent(wake_event_raw as HANDLE); }
                    }
                    kofi_popup = None;
                    tray_handle.shutdown();
                    *flow = ControlFlow::Exit;
                } else {
                    window.set_visible(false);
                }
            }
            Event::UserEvent(ev) => match ev {
                UserEvent::TrayOpen => {
                    let handed_off = take_cli_handoff_args();
                    if !handed_off.is_empty() {
                        handle_cli_or_uri_args(&ctrl, handed_off);
                    }
                    window.set_visible(true);
                    window.set_minimized(false);
                    unsafe { bring_window_to_front(hwnd as HWND); }
                    window.set_focus();
                }
                UserEvent::TrayCheckUpdates => {
                    let c = ctrl.clone();
                    rt.spawn(async move {
                        let mirror = c.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.update_mirror.clone();
                        let info = storm_ps4_sender_core::services::updater::check_for_updates(false, &mirror).await;
                        if info.has_update {
                            c.host.emit_event(UserEvent::UpdateCheckDone(info));
                        }
                    });
                }
                UserEvent::TrayExit => {
                    unsafe { save_window_placement(hwnd as HWND, &ctrl, true); }
                    *quitting.lock().unwrap_or_else(|e| e.into_inner()) = true;
                    if wake_event_raw != 0 {
                        unsafe { SetEvent(wake_event_raw as HANDLE); }
                    }
                    tray_handle.shutdown();
                    *flow = ControlFlow::Exit;
                }
                UserEvent::WindowCmd(cmd) => match cmd.as_str() {
                    "minimize" => window.set_minimized(true),
                    "maximize" => window.set_maximized(!window.is_maximized()),
                    "close" => {
                        unsafe { save_window_placement(hwnd as HWND, &ctrl, true); }
                        let to_tray = ctrl.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.close_to_tray;
                        if to_tray {
                            window.set_visible(false);
                        } else {
                            *quitting.lock().unwrap_or_else(|e| e.into_inner()) = true;
                            if wake_event_raw != 0 {
                                unsafe { SetEvent(wake_event_raw as HANDLE); }
                            }
                            kofi_popup = None;
                            tray_handle.shutdown();
                            *flow = ControlFlow::Exit;
                        }
                    }
                    "force_quit" => {
                        unsafe { save_window_placement(hwnd as HWND, &ctrl, true); }
                        *quitting.lock().unwrap_or_else(|e| e.into_inner()) = true;
                        if wake_event_raw != 0 {
                            unsafe { SetEvent(wake_event_raw as HANDLE); }
                        }
                        tray_handle.shutdown();
                        *flow = ControlFlow::Exit;
                    }
                    "drag" => { let _ = window.drag_window(); }
                    "resize_n" => { let _ = window.drag_resize_window(ResizeDirection::North); }
                    "resize_s" => { let _ = window.drag_resize_window(ResizeDirection::South); }
                    "resize_e" => { let _ = window.drag_resize_window(ResizeDirection::East); }
                    "resize_w" => { let _ = window.drag_resize_window(ResizeDirection::West); }
                    "resize_ne" => { let _ = window.drag_resize_window(ResizeDirection::NorthEast); }
                    "resize_nw" => { let _ = window.drag_resize_window(ResizeDirection::NorthWest); }
                    "resize_se" => { let _ = window.drag_resize_window(ResizeDirection::SouthEast); }
                    "resize_sw" => { let _ = window.drag_resize_window(ResizeDirection::SouthWest); }
                    _ => {}
                },
                UserEvent::TaskbarProgress { done, total, tip } => {
                    taskbar_ctrl.set_progress(hwnd, done, total);
                    taskbar_ctrl.set_tooltip(hwnd, &tip);
                }
                UserEvent::PushState(v) => {
                    let lang = v.pointer("/resolvedLanguage").and_then(|x| x.as_str()).unwrap_or("");
                    let theme = v.pointer("/settings/theme").and_then(|x| x.as_str()).unwrap_or("");
                    let accent = v.pointer("/settings/accent").and_then(|x| x.as_str()).unwrap_or("");
                    tray_handle.set_theme_and_lang(lang, theme, accent);
                    let dark: i32 = if theme.eq_ignore_ascii_case("day") { 0 } else { 1 };
                    unsafe {
                        DwmSetWindowAttribute(hwnd as HWND, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
                    }
                }
                UserEvent::OpenKofiGoldHen { tag, url } => {
                    if !goldhen::is_official_goldhen_url(&url) {
                        ctrl.toast("err", "Blocked unofficial GoldHEN URL");
                        return;
                    }
                    kofi_popup = None;
                    let safe_tag = goldhen::sanitize_tag(&tag);
                    let dl_dir = root_dir_for_kofi.join("GoldHEN").join(&safe_tag);
                    let _ = std::fs::create_dir_all(&dl_dir);
                    if let Ok(pop_win) = WindowBuilder::new()
                        .with_title(&format!("GoldHEN {safe_tag} - SiSTRo Official Ko-fi"))
                        .with_inner_size(LogicalSize::new(1040.0, 740.0))
                        .with_window_icon(load_icon())
                        .build(target)
                    {
                        let dl_dir_c = dl_dir.clone();
                        let ctrl_done = ctrl.clone();
                        let tag_done = safe_tag.clone();
                        let root_done = root_dir_for_kofi.clone();
                        let pop_res = WebViewBuilder::new_with_web_context(&mut web_ctx)
                            .with_url(&url)
                            .with_download_started_handler(move |_req_url, dest_path| {
                                let fname = dest_path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("GoldHEN.7z")
                                    .to_string();
                                *dest_path = dl_dir_c.join(fname);
                                true
                            })
                            .with_download_completed_handler(move |_req_url, path_opt, ok| {
                                if !ok {
                                    ctrl_done.toast("err", "GoldHEN download failed");
                                    return;
                                }
                                if let Some(p) = path_opt {
                                    let c = ctrl_done.clone();
                                    let rt_c = c.rt.clone();
                                    let t = tag_done.clone();
                                    let r = root_done.clone();
                                    rt_c.spawn(async move {
                                        match tokio::task::spawn_blocking(move || goldhen::import_goldhen_archive(&t, &p, &r)).await {
                                            Ok(Ok(res)) => {
                                                c.log("INFO", &format!("GoldHEN {} imported from Ko-fi (SHA-256: {})", res.version, res.sha256));
                                                c.toast("ok", &format!("GoldHEN {} imported", res.version));
                                                c.host.emit_event(UserEvent::GoldHenUpdated);
                                            }
                                            Ok(Err(e)) => c.toast("err", &format!("GoldHEN import failed: {e}")),
                                            Err(e) => c.toast("err", &format!("GoldHEN import failed: {e}")),
                                        }
                                    });
                                }
                            })
                            .build(&pop_win);
                        if let Ok(pop_wv) = pop_res {
                            kofi_popup = Some((pop_win, pop_wv));
                        } else {
                            let _ = open::that(&url);
                        }
                    } else {
                        let _ = open::that(&url);
                    }
                }
                UserEvent::ExternalArg(s) => {
                    if s == "open_about" {
                        let _ = events_tx.send(json!({ "event": "open_about", "payload": {} }).to_string());
                    } else {
                        let _ = events_tx.send(json!({ "event": "picked", "payload": s }).to_string());
                    }
                }
                _ => {}
            },
            _ => {}
        }
    });
}
