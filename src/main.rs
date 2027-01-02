#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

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
    LRESULT, POINT, RECT, WAIT_OBJECT_0, WPARAM,
};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetMonitorInfoW, GetStockObject, HBRUSH, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromRect, MonitorFromWindow, NULL_BRUSH, PAINTSTRUCT, ScreenToClient,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, GetCurrentProcess, INFINITE, OpenEventW,
    SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::Shell::{
    DragAcceptFiles, DragFinish, DragQueryFileW, HDROP, SetCurrentProcessExplicitAppUserModelID,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CallWindowProcW, ChangeWindowMessageFilterEx, CreateWindowExW,
    CS_HREDRAW, CS_VREDRAW, DefWindowProcW, DestroyWindow, EnumChildWindows, EnumWindows,
    GetClassNameW, GetClientRect, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect,
    GetWindowTextW, GWL_STYLE, GWLP_WNDPROC, HTMAXBUTTON, HWND_TOP, IDC_HAND, IsIconic, IsWindow,
    IsZoomed, LoadCursorW, MSGFLT_ALLOW, PostMessageW, RegisterClassExW, SendMessageTimeoutW,
    SetCursor, SetForegroundWindow, SetWindowLongPtrW, SetWindowPlacement, SetWindowPos,
    ShowWindow, SMTO_ABORTIFHUNG, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWMAXIMIZED, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    WINDOWPLACEMENT, WM_DROPFILES, WM_ERASEBKGND, WM_KEYDOWN, WM_NCHITTEST, WM_NCLBUTTONDBLCLK,
    WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCDESTROY, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_NCPAINT,
    WM_NULL, WM_PAINT, WM_SETCURSOR, WM_SIZE, WM_SYSKEYDOWN, WM_WINDOWPOSCHANGED, WNDCLASSEXW,
    WNDPROC, WS_CHILD, WS_CLIPSIBLINGS, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_THICKFRAME, WS_VISIBLE,
};
use wry::{DragDropEvent, WebContext, WebViewBuilder};

#[link(name = "ole32")]
extern "system" {
    fn RevokeDragDrop(hwnd: HWND) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn OpenProcessToken(process_handle: HANDLE, desired_access: u32, token_handle: *mut HANDLE) -> i32;
    fn GetTokenInformation(
        token_handle: HANDLE,
        token_information_class: u32,
        token_information: *mut std::ffi::c_void,
        token_information_length: u32,
        return_length: *mut u32,
    ) -> i32;
}

const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const ASFW_ANY: u32 = u32::MAX;
const SINGLE_INSTANCE_MUTEX: &str = "Local\\STORM_PS4_PKG_SENDER_SingleInstanceMutex";
const SINGLE_INSTANCE_WAKE_EVENT: &str = "Local\\STORM_PS4_PKG_SENDER_WakeEvent";
const SNAP_OVERLAY_CLASS_NAME: &str = "STORM_SNAP_MAX_OVERLAY";
const VK_ESCAPE_CODE: usize = 0x1B;
const VK_F11_CODE: usize = 0x7A;

static SYNC_WEBVIEW_IN_PROGRESS: AtomicBool = AtomicBool::new(false);
static IS_FULLSCREEN_ACTIVE: AtomicBool = AtomicBool::new(false);
static SMOKE_UI_READY: AtomicBool = AtomicBool::new(false);
static SMOKE_RESIZED_COUNT: AtomicUsize = AtomicUsize::new(0);

struct FullscreenSnapshot {
    placement: WINDOWPLACEMENT,
    style: u32,
    was_maximized: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct SnapMaxRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    visible: bool,
}

impl SnapMaxRect {
    fn contains_client_point(&self, px: i32, py: i32) -> bool {
        self.visible
            && self.w > 0
            && self.h > 0
            && px >= self.x
            && py >= self.y
            && px < self.x + self.w
            && py < self.y + self.h
    }
}

struct SubclassState {
    orig_wndproc: isize,
    proxy: EventLoopProxy<UserEvent>,
    ctrl: AppController,
    snap_rect: Mutex<SnapMaxRect>,
    snap_overlay_hwnd: AtomicIsize,
    snap_hovered: AtomicBool,
    snap_pressed: AtomicBool,
}

static SUBCLASS_STATE: OnceLock<SubclassState> = OnceLock::new();
static SNAP_OVERLAY_CLASS_INIT: OnceLock<()> = OnceLock::new();

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn cli_handoff_dir() -> std::path::PathBuf {
    std::env::temp_dir().join("storm_ps4_pkg_sender_cli_handoff")
}

fn write_cli_handoff_args(args: &[String]) {
    if args.is_empty() {
        return;
    }
    let dir = cli_handoff_dir();
    let _ = std::fs::create_dir_all(&dir);
    let ts = chrono::Utc::now().timestamp_millis();
    let rnd = rand::random::<u32>();
    let target = dir.join(format!("handoff_{ts}_{rnd:08x}.json"));
    if let Ok(bytes) = serde_json::to_vec(args) {
        let _ = storage::atomic_write(&target, &bytes);
    }
}

fn take_cli_handoff_args() -> Vec<String> {
    let dir = cli_handoff_dir();
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut files: Vec<std::path::PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
            .collect();
        files.sort();
        for p in files {
            if let Ok(txt) = std::fs::read_to_string(&p) {
                if let Ok(mut args) = serde_json::from_str::<Vec<String>>(&txt) {
                    out.append(&mut args);
                }
            }
            let _ = std::fs::remove_file(&p);
        }
    }
    out
}

/// Law 71: detect elevated execution (TokenElevation = 1) so we can enable WM_DROPFILES fallback.
fn is_process_elevated() -> bool {
    const TOKEN_QUERY: u32 = 0x0008;
    const TOKEN_ELEVATION_CLASS: u32 = 20;
    unsafe {
        let mut token: HANDLE = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 || token.is_null() {
            return false;
        }
        let mut elevated: u32 = 0;
        let mut ret_len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TOKEN_ELEVATION_CLASS,
            &mut elevated as *mut u32 as *mut std::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
            &mut ret_len,
        );
        CloseHandle(token);
        ok != 0 && elevated != 0
    }
}

/// Law 71: when running elevated, revoke OLE drop targets on child WebView2 HWNDs so Explorer
/// falls back to WM_DROPFILES (allowed through UIPI via ChangeWindowMessageFilterEx).
unsafe fn enable_elevated_uipi_drag_drop(hwnd: HWND) {
    unsafe extern "system" fn revoke_child(child: HWND, _lp: LPARAM) -> BOOL {
        let _ = RevokeDragDrop(child);
        DragAcceptFiles(child, 0);
        1
    }
    let _ = RevokeDragDrop(hwnd);
    EnumChildWindows(hwnd, Some(revoke_child), 0);
    DragAcceptFiles(hwnd, 1);
}

unsafe fn bring_window_to_front(hwnd: HWND) {
    ShowWindow(hwnd, SW_SHOW);
    if IsIconic(hwnd) != 0 {
        ShowWindow(hwnd, SW_RESTORE);
    }
    SetForegroundWindow(hwnd);
}

/// Law 70 / DEF-016: physical work-area clamp preventing off-screen or oversized startup bounds.
fn clamp_rect_to_work_area(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    work_left: i32,
    work_top: i32,
    work_right: i32,
    work_bottom: i32,
) -> (i32, i32, i32, i32) {
    let work_w = (work_right - work_left).max(480);
    let work_h = (work_bottom - work_top).max(480);
    let cw = w.max(480).min(work_w);
    let ch = h.max(480).min(work_h);
    let cx = x.clamp(work_left, (work_right - cw).max(work_left));
    let cy = y.clamp(work_top, (work_bottom - ch).max(work_top));
    (cx, cy, cw, ch)
}

/// Law 70 / DEF-016: guard normal-bounds persistence during the >= 600ms startup grace period.
fn should_persist_normal_bounds(startup_elapsed_ms: u128, is_visible: bool, is_iconic: bool) -> bool {
    startup_elapsed_ms >= 600 && is_visible && !is_iconic
}

unsafe fn clamp_window_to_monitor(x: i32, y: i32, w: i32, h: i32) -> (i32, i32, i32, i32) {
    let rc = RECT { left: x, top: y, right: x + w.max(480), bottom: y + h.max(480) };
    let hmon = MonitorFromRect(&rc, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if !hmon.is_null() && GetMonitorInfoW(hmon, &mut mi) != 0 {
        let work = mi.rcWork;
        return clamp_rect_to_work_area(x, y, w, h, work.left, work.top, work.right, work.bottom);
    }
    (x, y, w.max(480), h.max(480))
}

/// Law 70 / DEF-019: non-reentrant child-only resize safe inside `WindowEvent::Resized`
/// (NEVER sends `WM_SIZE` or `SWP_FRAMECHANGED`!).
unsafe fn resize_webview_child_only(hwnd: HWND) {
    let mut crc: RECT = std::mem::zeroed();
    if GetClientRect(hwnd, &mut crc) == 0 {
        return;
    }
    let cw = (crc.right - crc.left).max(0);
    let ch = (crc.bottom - crc.top).max(0);
    if cw <= 0 || ch <= 0 {
        return;
    }
    struct ChildCtx { w: i32, h: i32 }
    unsafe extern "system" fn size_child(child: HWND, lp: LPARAM) -> BOOL {
        let mut cls_buf = [0u16; 128];
        let len = GetClassNameW(child, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
        if len > 0 {
            let cls = String::from_utf16_lossy(&cls_buf[..len as usize]);
            if cls.contains("WRY_WEBVIEW") || cls.contains("Chrome_WidgetWin") {
                let ctx = &*(lp as *const ChildCtx);
                SetWindowPos(
                    child,
                    ptr::null_mut(),
                    0,
                    0,
                    ctx.w,
                    ctx.h,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
        1
    }
    let ctx = ChildCtx { w: cw, h: ch };
    EnumChildWindows(hwnd, Some(size_child), &ctx as *const ChildCtx as LPARAM);
    if !IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) {
        raise_snap_overlay_top();
    }
}

/// Law 70 / DEF-016 / DEF-019: resize inner `WRY_WEBVIEW` child HWND to exact parent `GetClientRect`
/// with an `AtomicBool` re-entrancy guard (called on UiReady / ScaleFactorChanged / maximize / restore / F11,
/// NEVER inside `WindowEvent::Resized`).
unsafe fn sync_webview_to_client_rect(hwnd: HWND) {
    if SYNC_WEBVIEW_IN_PROGRESS.swap(true, Ordering::SeqCst) {
        return;
    }
    struct SyncGuard;
    impl Drop for SyncGuard {
        fn drop(&mut self) {
            SYNC_WEBVIEW_IN_PROGRESS.store(false, Ordering::SeqCst);
        }
    }
    let _guard = SyncGuard;

    let mut crc: RECT = std::mem::zeroed();
    if GetClientRect(hwnd, &mut crc) == 0 {
        return;
    }
    let cw = (crc.right - crc.left).max(0);
    let ch = (crc.bottom - crc.top).max(0);
    if cw <= 0 || ch <= 0 {
        return;
    }

    struct SyncCtx {
        w: i32,
        h: i32,
    }
    unsafe extern "system" fn sync_child(child: HWND, lp: LPARAM) -> BOOL {
        let mut cls_buf = [0u16; 128];
        let len = GetClassNameW(child, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
        if len > 0 {
            let cls = String::from_utf16_lossy(&cls_buf[..len as usize]);
            if cls.contains("WRY_WEBVIEW") || cls.contains("Chrome_WidgetWin") {
                let ctx = &*(lp as *const SyncCtx);
                SetWindowPos(
                    child,
                    ptr::null_mut(),
                    0,
                    0,
                    ctx.w,
                    ctx.h,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                let lparam_sz = ((ctx.h as usize & 0xFFFF) << 16) | (ctx.w as usize & 0xFFFF);
                let _ = PostMessageW(child, WM_SIZE, 0, lparam_sz as LPARAM);
            }
        }
        1
    }
    let ctx = SyncCtx { w: cw, h: ch };
    EnumChildWindows(hwnd, Some(sync_child), &ctx as *const SyncCtx as LPARAM);
    if !IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) {
        raise_snap_overlay_top();
    }
}

/// Law 77 / DEF-021: toggle borderless monitor fullscreen and restore exact pre-fullscreen coordinates/state on exit.
unsafe fn apply_fullscreen_state(
    hwnd: HWND,
    window: &tao::window::Window,
    webview: &wry::WebView,
    snap_slot: &mut Option<FullscreenSnapshot>,
    enter: bool,
) {
    if enter {
        if IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) {
            return;
        }
        let mut wp: WINDOWPLACEMENT = std::mem::zeroed();
        wp.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        let _ = GetWindowPlacement(hwnd, &mut wp);
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let was_maximized = IsZoomed(hwnd) != 0 || window.is_maximized();
        *snap_slot = Some(FullscreenSnapshot { placement: wp, style, was_maximized });
        IS_FULLSCREEN_ACTIVE.store(true, Ordering::SeqCst);

        // Hide DEF-015 Snap overlay during fullscreen
        if let Some(sc) = SUBCLASS_STATE.get() {
            let ov = sc.snap_overlay_hwnd.load(Ordering::Relaxed) as HWND;
            if !ov.is_null() && IsWindow(ov) != 0 {
                ShowWindow(ov, SW_HIDE);
            }
        }

        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if !hmon.is_null() && GetMonitorInfoW(hmon, &mut mi) != 0 {
            let m = mi.rcMonitor;
            const WS_MAXIMIZE_BIT: u32 = 0x0100_0000;
            let fs_style = style & !(WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX | WS_MAXIMIZE_BIT);
            SetWindowLongPtrW(hwnd, GWL_STYLE, fs_style as isize);
            SetWindowPos(
                hwnd,
                HWND_TOP,
                m.left,
                m.top,
                (m.right - m.left).max(480),
                (m.bottom - m.top).max(480),
                SWP_FRAMECHANGED | SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
            );
        }
        sync_webview_to_client_rect(hwnd);
        let _ = webview.evaluate_script("window.__stormFullscreenChanged && window.__stormFullscreenChanged(true);");
    } else {
        if !IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) {
            return;
        }
        IS_FULLSCREEN_ACTIVE.store(false, Ordering::SeqCst);
        if let Some(snap) = snap_slot.take() {
            let restored_style = snap.style | WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX;
            SetWindowLongPtrW(hwnd, GWL_STYLE, restored_style as isize);
            let _ = SetWindowPlacement(hwnd, &snap.placement);
            SetWindowPos(
                hwnd,
                ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            window.set_maximized(snap.was_maximized);
        }
        sync_webview_to_client_rect(hwnd);
        let is_max = window.is_maximized();
        let _ = webview.evaluate_script(&format!(
            "window.__stormFullscreenChanged && window.__stormFullscreenChanged(false); window.__stormWinMaximized && window.__stormWinMaximized({}); window.__stormSyncSnapRect && window.__stormSyncSnapRect();",
            if is_max { "true" } else { "false" }
        ));
    }
}

unsafe fn verify_webview_rect_parity(hwnd: HWND) -> (bool, String) {
    let mut crc: RECT = std::mem::zeroed();
    if GetClientRect(hwnd, &mut crc) == 0 {
        return (false, "GetClientRect failed".into());
    }
    let pw = crc.right - crc.left;
    let ph = crc.bottom - crc.top;
    struct CheckCtx { found: bool, cw: i32, ch: i32 }
    unsafe extern "system" fn check_child(child: HWND, lp: LPARAM) -> BOOL {
        let mut cls_buf = [0u16; 128];
        let len = GetClassNameW(child, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
        if len > 0 {
            let cls = String::from_utf16_lossy(&cls_buf[..len as usize]);
            if cls.contains("WRY_WEBVIEW") || cls.contains("Chrome_WidgetWin") {
                let mut r: RECT = std::mem::zeroed();
                if GetClientRect(child, &mut r) != 0 {
                    let ctx = &mut *(lp as *mut CheckCtx);
                    ctx.found = true;
                    ctx.cw = r.right - r.left;
                    ctx.ch = r.bottom - r.top;
                    return 0;
                }
            }
        }
        1
    }
    let mut ctx = CheckCtx { found: false, cw: 0, ch: 0 };
    EnumChildWindows(hwnd, Some(check_child), &mut ctx as *mut CheckCtx as LPARAM);
    let ok = ctx.found && (ctx.cw - pw).abs() <= 2 && (ctx.ch - ph).abs() <= 2;
    (ok, format!("parent={}x{} child={}x{} found={}", pw, ph, ctx.cw, ctx.ch, ctx.found))
}

unsafe fn save_window_placement(hwnd: HWND, ctrl: &AppController, persist_disk: bool) {
    if IsIconic(hwnd) != 0 || IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) {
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
        let dwm_ok = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut live_rc as *mut RECT as *mut std::ffi::c_void,
            std::mem::size_of::<RECT>() as u32,
        ) == 0;
        if dwm_ok && (live_rc.right - live_rc.left) >= 480 && (live_rc.bottom - live_rc.top) >= 480 {
            rc = live_rc;
        } else if GetWindowRect(hwnd, &mut live_rc) != 0 {
            rc = live_rc;
        }
    }
    let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    let w = (rc.right - rc.left).max(480);
    let h = (rc.bottom - rc.top).max(480);
    let (cx, cy, cw, ch) = if !hmon.is_null() && GetMonitorInfoW(hmon, &mut mi) != 0 {
        let wr = mi.rcWork;
        clamp_rect_to_work_area(rc.left, rc.top, w, h, wr.left, wr.top, wr.right, wr.bottom)
    } else {
        clamp_window_to_monitor(rc.left, rc.top, w, h)
    };
    let mut g = match ctrl.inner.try_lock() {
        Ok(guard) => guard,
        Err(_) if !persist_disk => return,
        Err(_) => ctrl.inner.lock().unwrap_or_else(|e| e.into_inner()),
    };
    g.settings.window_x = Some(cx);
    g.settings.window_y = Some(cy);
    g.settings.window_w = cw as u32;
    g.settings.window_h = ch as u32;
    g.settings.window_maximized = maximized;
    if persist_disk {
        let _ = storage::save_settings(&g.paths, &g.settings);
    }
}

fn emit_snap_visual_state(sc: &SubclassState, state: &str) {
    let _ = sc.proxy.send_event(UserEvent::EvalJs(format!(
        "window.__stormSnapMaxState && window.__stormSnapMaxState('{state}');"
    )));
}

fn reset_snap_interaction(sc: &SubclassState) {
    let was_h = sc.snap_hovered.swap(false, Ordering::Relaxed);
    let was_p = sc.snap_pressed.swap(false, Ordering::Relaxed);
    if was_h || was_p {
        emit_snap_visual_state(sc, "idle");
    }
}

unsafe fn is_screen_point_in_max_btn(root_hwnd: HWND, lparam: LPARAM) -> bool {
    let Some(sc) = SUBCLASS_STATE.get() else {
        return false;
    };
    let rect = sc.snap_rect.lock().map(|g| *g).unwrap_or_default();
    if !rect.visible || rect.w <= 0 || rect.h <= 0 {
        return false;
    }
    let mut pt = POINT {
        x: (lparam as u32 & 0xFFFF) as i16 as i32,
        y: ((lparam as u32 >> 16) & 0xFFFF) as i16 as i32,
    };
    if ScreenToClient(root_hwnd, &mut pt) == 0 {
        return false;
    }
    rect.contains_client_point(pt.x, pt.y)
}

/// Law 70 / DEF-015: Native transparent WS_CHILD overlay HWND strictly at HWND_TOP over `#btnMax`.
/// Captures mouse hit-testing directly above `WRY_WEBVIEW` returning `HTMAXBUTTON` so Windows 11
/// Snap Layouts appears natively on hover while WebView2 pixels remain 100% visible.
unsafe extern "system" fn snap_overlay_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let _ = BeginPaint(hwnd, &mut ps);
            let _ = EndPaint(hwnd, &ps);
            return 0;
        }
        WM_NCPAINT => return 0,
        WM_NCHITTEST => return HTMAXBUTTON as LRESULT,
        WM_SETCURSOR => {
            let cur = LoadCursorW(ptr::null_mut(), IDC_HAND);
            if !cur.is_null() {
                SetCursor(cur);
                return 1;
            }
        }
        WM_NCMOUSEMOVE => {
            if let Some(sc) = SUBCLASS_STATE.get() {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_NONCLIENT | TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
                if !sc.snap_hovered.swap(true, Ordering::Relaxed) {
                    emit_snap_visual_state(sc, "hover");
                }
            }
        }
        WM_NCMOUSELEAVE => {
            if let Some(sc) = SUBCLASS_STATE.get() {
                reset_snap_interaction(sc);
            }
            return 0;
        }
        WM_NCLBUTTONDOWN => {
            if wparam == HTMAXBUTTON as usize {
                if let Some(sc) = SUBCLASS_STATE.get() {
                    sc.snap_pressed.store(true, Ordering::Relaxed);
                    emit_snap_visual_state(sc, "active");
                }
                return 0;
            }
        }
        WM_NCLBUTTONUP => {
            if wparam == HTMAXBUTTON as usize {
                if let Some(sc) = SUBCLASS_STATE.get() {
                    let was_pressed = sc.snap_pressed.swap(false, Ordering::Relaxed);
                    if was_pressed {
                        sc.snap_hovered.store(false, Ordering::Relaxed);
                        emit_snap_visual_state(sc, "idle");
                        let _ = sc.proxy.send_event(UserEvent::ToggleMaximizeWindow);
                    } else {
                        emit_snap_visual_state(sc, "hover");
                    }
                }
                return 0;
            }
        }
        WM_NCLBUTTONDBLCLK => {
            if wparam == HTMAXBUTTON as usize {
                // Single-click WM_NCLBUTTONUP already toggles maximize; swallow dblclk to prevent double toggle.
                if let Some(sc) = SUBCLASS_STATE.get() {
                    reset_snap_interaction(sc);
                }
                return 0;
            }
        }
        WM_NCDESTROY => {
            if let Some(sc) = SUBCLASS_STATE.get() {
                let _ = sc.snap_overlay_hwnd.compare_exchange(
                    hwnd as isize,
                    0,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                );
            }
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn ensure_snap_overlay_class() {
    SNAP_OVERLAY_CLASS_INIT.get_or_init(|| unsafe {
        let class_w = wide(SNAP_OVERLAY_CLASS_NAME);
        let hinst = GetModuleHandleW(ptr::null());
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(snap_overlay_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: ptr::null_mut(),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_HAND),
            hbrBackground: GetStockObject(NULL_BRUSH) as HBRUSH,
            lpszMenuName: ptr::null(),
            lpszClassName: class_w.as_ptr(),
            hIconSm: ptr::null_mut(),
        };
        let _ = RegisterClassExW(&wc);
    });
}

fn sync_snap_overlay_hwnd(root_hwnd: isize, rect: SnapMaxRect) {
    let Some(sc) = SUBCLASS_STATE.get() else {
        return;
    };
    let prev_rect = if let Ok(mut guard) = sc.snap_rect.lock() {
        let prev = *guard;
        *guard = rect;
        prev
    } else {
        SnapMaxRect::default()
    };
    let parent = root_hwnd as HWND;
    if parent.is_null() {
        return;
    }
    unsafe {
        let mut overlay = sc.snap_overlay_hwnd.load(Ordering::Relaxed) as HWND;
        if !overlay.is_null() && IsWindow(overlay) == 0 {
            sc.snap_overlay_hwnd.store(0, Ordering::Relaxed);
            overlay = ptr::null_mut();
        }
        if !rect.visible || rect.w <= 0 || rect.h <= 0 {
            if !overlay.is_null() {
                ShowWindow(overlay, SW_HIDE);
            }
            reset_snap_interaction(sc);
            return;
        }
        if overlay.is_null() {
            ensure_snap_overlay_class();
            let class_w = wide(SNAP_OVERLAY_CLASS_NAME);
            let hinst = GetModuleHandleW(ptr::null());
            overlay = CreateWindowExW(
                0,
                class_w.as_ptr(),
                ptr::null(),
                WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                parent,
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            if overlay.is_null() {
                return;
            }
            sc.snap_overlay_hwnd.store(overlay as isize, Ordering::Relaxed);
        }
        if (prev_rect.x - rect.x).abs() > 4 || (prev_rect.y - rect.y).abs() > 4 {
            reset_snap_interaction(sc);
        }
        SetWindowPos(
            overlay,
            HWND_TOP,
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

fn raise_snap_overlay_top() {
    if IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let Some(sc) = SUBCLASS_STATE.get() else {
        return;
    };
    let visible = sc.snap_rect.lock().map(|g| g.visible && g.w > 0 && g.h > 0).unwrap_or(false);
    if !visible {
        return;
    }
    let overlay = sc.snap_overlay_hwnd.load(Ordering::Relaxed) as HWND;
    if overlay.is_null() {
        return;
    }
    unsafe {
        if IsWindow(overlay) != 0 {
            SetWindowPos(
                overlay,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}

fn destroy_snap_overlay() {
    let Some(sc) = SUBCLASS_STATE.get() else {
        return;
    };
    let overlay = sc.snap_overlay_hwnd.swap(0, Ordering::Relaxed) as HWND;
    if !overlay.is_null() {
        unsafe {
            if IsWindow(overlay) != 0 {
                let _ = DestroyWindow(overlay);
            }
        }
    }
}

unsafe extern "system" fn storm_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(sc) = SUBCLASS_STATE.get() {
        match msg {
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                if wparam == VK_F11_CODE && (lparam & (1 << 30)) == 0 {
                    let _ = sc.proxy.send_event(UserEvent::ToggleFullscreen);
                    return 0;
                }
                if wparam == VK_ESCAPE_CODE && IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) {
                    let _ = sc.proxy.send_event(UserEvent::ExitFullscreen);
                    return 0;
                }
            }
            WM_DROPFILES => {
                let hdrop = wparam as HDROP;
                let count = DragQueryFileW(hdrop, u32::MAX, ptr::null_mut(), 0);
                let mut paths = Vec::new();
                for i in 0..count {
                    let len = DragQueryFileW(hdrop, i, ptr::null_mut(), 0);
                    if len > 0 {
                        let mut buf = vec![0u16; (len + 1) as usize];
                        let got = DragQueryFileW(hdrop, i, buf.as_mut_ptr(), len + 1);
                        if got > 0 {
                            let s = String::from_utf16_lossy(&buf[..got as usize]);
                            if !s.trim().is_empty() {
                                paths.push(s);
                            }
                        }
                    }
                }
                DragFinish(hdrop);
                let _ = sc.proxy.send_event(UserEvent::EvalJs(
                    "window.__stormDropState && window.__stormDropState('drop');".into(),
                ));
                if !paths.is_empty() {
                    sc.ctrl.add_paths_to_queue(paths);
                }
                return 0;
            }
            WM_NCHITTEST => {
                if is_screen_point_in_max_btn(hwnd, lparam) {
                    return HTMAXBUTTON as LRESULT;
                }
            }
            WM_NCMOUSEMOVE => {
                if wparam == HTMAXBUTTON as usize {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_NONCLIENT | TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                    if !sc.snap_hovered.swap(true, Ordering::Relaxed) {
                        emit_snap_visual_state(sc, "hover");
                    }
                } else if sc.snap_hovered.swap(false, Ordering::Relaxed) {
                    sc.snap_pressed.store(false, Ordering::Relaxed);
                    emit_snap_visual_state(sc, "idle");
                }
            }
            WM_NCMOUSELEAVE => {
                reset_snap_interaction(sc);
            }
            WM_NCLBUTTONDOWN => {
                if wparam == HTMAXBUTTON as usize {
                    sc.snap_pressed.store(true, Ordering::Relaxed);
                    emit_snap_visual_state(sc, "active");
                    return 0;
                }
            }
            WM_NCLBUTTONUP => {
                if wparam == HTMAXBUTTON as usize {
                    let was_pressed = sc.snap_pressed.swap(false, Ordering::Relaxed);
                    if was_pressed {
                        sc.snap_hovered.store(false, Ordering::Relaxed);
                        emit_snap_visual_state(sc, "idle");
                        let _ = sc.proxy.send_event(UserEvent::ToggleMaximizeWindow);
                    } else {
                        emit_snap_visual_state(sc, "hover");
                    }
                    return 0;
                }
            }
            WM_SIZE | WM_WINDOWPOSCHANGED => {
                let proc_fn: WNDPROC = std::mem::transmute(sc.orig_wndproc);
                let res = CallWindowProcW(proc_fn, hwnd, msg, wparam, lparam);
                raise_snap_overlay_top();
                return res;
            }
            WM_NCDESTROY => {
                destroy_snap_overlay();
            }
            _ => {}
        }
        let proc_fn: WNDPROC = std::mem::transmute(sc.orig_wndproc);
        return CallWindowProcW(proc_fn, hwnd, msg, wparam, lparam);
    }
    0
}

fn is_allowed_deep_link_tab(tab: &str) -> bool {
    matches!(
        tab,
        "sender"
            | "rutracker"
            | "portals"
            | "downloads"
            | "saves"
            | "console"
            | "remoteplay"
            | "ftp"
            | "backport"
            | "guide"
            | "settings"
            | "about"
    )
}

fn handle_cli_or_uri_args(ctrl: &AppController, args: Vec<String>) {
    let mut local_paths = Vec::new();
    for raw in args {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.len() > 1024 {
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
                        let t = v.trim().to_ascii_lowercase();
                        if t == "about" {
                            ctrl.queue_external_arg("open_about".to_string());
                        } else if is_allowed_deep_link_tab(&t) {
                            ctrl.queue_external_arg(format!("open_tab:{t}"));
                        }
                    }
                }
            }
        } else {
            local_paths.push(trimmed.to_string());
        }
    }
    if !local_paths.is_empty() {
        ctrl.add_paths_to_queue_bg(local_paths);
    }
}

unsafe fn fallback_activate_existing_window() {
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
    let img = image::load_from_memory(ICON_PNG)
        .ok()?
        .resize(64, 64, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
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
                } else if m == "keystone" {
                    dlg = dlg.add_filter("Keystone", &["keystone", "bin", "*"]);
                } else if m == "sfo" || m == "sfoOrPkg" {
                    dlg = dlg.add_filter("PS4 PKG / PARAM.SFO", &["pkg", "sfo"]);
                } else if m == "elf" {
                    dlg = dlg.add_filter("PS4 SELF / ELF / PRX", &["bin", "elf", "self", "prx", "sprx"]);
                } else if m == "asset" {
                    dlg = dlg.add_filter("PKG Assets", &["png", "sfo", "at9", "xml", "json", "bin", "keystone", "*"]);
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
                    "backportOut" | "dumpOut" | "dbRestore" | "pkgExtractOut" | "pkgBuildSrc" | "pkgBuildOut" => {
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
        if !storm_ps4_sender_core::web::is_allowed_auth_url(&site, &url) {
            return;
        }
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
        let trimmed = path.trim();
        if trimmed.is_empty() || trimmed.starts_with(r"\\") || trimmed.starts_with("//") {
            let _ = self.proxy.send_event(UserEvent::Toast { kind: "err".into(), text: "Update file rejected: invalid path".into() });
            return;
        }
        let p = std::path::Path::new(trimmed);
        if !p.is_file() {
            let _ = self.proxy.send_event(UserEvent::Toast { kind: "err".into(), text: "Update file not found".into() });
            return;
        }
        let is_exe = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("exe"))
            .unwrap_or(false);
        if !is_exe {
            let _ = self.proxy.send_event(UserEvent::Toast { kind: "err".into(), text: "Update file rejected: expected .exe installer".into() });
            return;
        }
        if let Err(e) = storm_ps4_sender_core::services::updater::verify_authenticode_signature(p) {
            let _ = self.proxy.send_event(UserEvent::Toast { kind: "err".into(), text: format!("Update signature verification failed: {e}") });
            return;
        }
        let _ = std::process::Command::new(p).spawn();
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
        let trimmed = path.trim();
        if trimmed.is_empty() || trimmed.starts_with(r"\\") || trimmed.starts_with("//") {
            return;
        }
        let p = std::path::Path::new(trimmed);
        if p.is_dir() {
            let _ = std::process::Command::new("explorer.exe").arg(trimmed).spawn();
        } else if p.exists() {
            let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{trimmed}")).spawn();
        }
    }

    fn open_path(&self, path: String) {
        let trimmed = path.trim();
        if trimmed.is_empty() || trimmed.starts_with(r"\\") || trimmed.starts_with("//") {
            return;
        }
        let p = std::path::Path::new(trimmed);
        if !p.exists() {
            return;
        }
        if p.is_dir() {
            let _ = std::process::Command::new("explorer.exe").arg(p).spawn();
        } else {
            // Never ShellExecute arbitrary local files (.exe/.bat/.ps1/.lnk); reveal safely in Explorer
            let _ = std::process::Command::new("explorer.exe")
                .arg(format!("/select,{}", p.display()))
                .spawn();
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

    let smoke_test_mode = std::env::args().any(|a| a == "--startup-smoke-test");
    let cli_args: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with('-')).collect();
    if !cli_args.is_empty() && !smoke_test_mode {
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

    // Law 70 / DEF-014 / DEF-016: create hidden first, min_inner_size <= 500px for Win11 Snap
    let window = WindowBuilder::new()
        .with_title(APP_NAME)
        .with_decorations(false)
        .with_resizable(true)
        .with_visible(false)
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(480.0, 460.0))
        .with_window_icon(load_icon())
        .build(&event_loop)
        .expect("create window");

    let hwnd = window.hwnd() as isize;
    let elevated = is_process_elevated();
    unsafe {
        let dark: i32 = if storage::is_light_theme(&init_theme) { 0 } else { 1 };
        DwmSetWindowAttribute(hwnd as HWND, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
        ChangeWindowMessageFilterEx(hwnd as HWND, 0x0233, MSGFLT_ALLOW, ptr::null_mut()); // WM_DROPFILES
        ChangeWindowMessageFilterEx(hwnd as HWND, 0x004A, MSGFLT_ALLOW, ptr::null_mut()); // WM_COPYDATA
        ChangeWindowMessageFilterEx(hwnd as HWND, 0x0049, MSGFLT_ALLOW, ptr::null_mut()); // WM_COPYGLOBALDATA

        // Law 70 / DEF-016: enforce native Win11 Snap styles + SWP_FRAMECHANGED
        let cur_style = GetWindowLongPtrW(hwnd as HWND, GWL_STYLE) as u32;
        let snap_style = cur_style | WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX;
        if snap_style != cur_style {
            SetWindowLongPtrW(hwnd as HWND, GWL_STYLE, snap_style as isize);
            SetWindowPos(
                hwnd as HWND,
                ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }

        // Restore saved normal bounds strictly clamped to monitor rcWork before showing.
        // When no geometry was saved yet, leave WindowBuilder's DPI-aware LogicalSize intact!
        if let (Some(sx), Some(sy)) = (saved_win_x, saved_win_y) {
            let sw = if saved_win_w >= 480 { saved_win_w as i32 } else { 1280 };
            let sh = if saved_win_h >= 460 { saved_win_h as i32 } else { 800 };
            let (cx, cy, cw, ch) = clamp_window_to_monitor(sx, sy, sw, sh);
            SetWindowPos(hwnd as HWND, ptr::null_mut(), cx, cy, cw, ch, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
    taskbar_ctrl.set_tooltip(hwnd, APP_NAME);

    let wv_data = paths.root_dir.join("webview");
    let mut web_ctx = WebContext::new(Some(wv_data));
    let ctrl_drop = ctrl.clone();
    let proxy_drop = proxy.clone();
    let proxy_ipc = proxy.clone();
    let url = format!("http://127.0.0.1:{port}/?token={token}");

    // DEF-016: build WebView2 BEFORE calling set_visible(true) / set_maximized(true)
    let webview = WebViewBuilder::new_with_web_context(&mut web_ctx)
        .with_background_color(storage::theme_bg_rgba(&init_theme))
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
                } else if cmd == "sync_snap_max_rect" {
                    let dpr = v.get("dpr").and_then(|x| x.as_f64()).filter(|d| *d >= 0.5 && *d <= 6.0).unwrap_or(1.0);
                    let x = (v.get("x").and_then(|x| x.as_f64()).unwrap_or(0.0) * dpr).round() as i32;
                    let y = (v.get("y").and_then(|x| x.as_f64()).unwrap_or(0.0) * dpr).round() as i32;
                    let raw_w = v.get("w").or_else(|| v.get("width")).and_then(|x| x.as_f64()).unwrap_or(0.0);
                    let raw_h = v.get("h").or_else(|| v.get("height")).and_then(|x| x.as_f64()).unwrap_or(0.0);
                    let w = (raw_w * dpr).round() as i32;
                    let h = (raw_h * dpr).round() as i32;
                    let visible = v.get("visible").and_then(|x| x.as_bool()).unwrap_or(false);
                    let _ = proxy_ipc.send_event(UserEvent::SyncSnapMaxRect { x, y, w, h, visible });
                } else if cmd == "ui_ready" {
                    SMOKE_UI_READY.store(true, Ordering::SeqCst);
                    let _ = proxy_ipc.send_event(UserEvent::WindowCmd("sync_client_rect".into()));
                } else if cmd == "toggle_fullscreen" {
                    let _ = proxy_ipc.send_event(UserEvent::ToggleFullscreen);
                } else if cmd == "exit_fullscreen" {
                    let _ = proxy_ipc.send_event(UserEvent::ExitFullscreen);
                }
            }
        })
        .with_drag_drop_handler(move |ev| {
            match ev {
                DragDropEvent::Enter { .. } | DragDropEvent::Over { .. } => {
                    let _ = proxy_drop.send_event(UserEvent::EvalJs(
                        "window.__stormDropState && window.__stormDropState('enter');".into(),
                    ));
                }
                DragDropEvent::Leave => {
                    let _ = proxy_drop.send_event(UserEvent::EvalJs(
                        "window.__stormDropState && window.__stormDropState('leave');".into(),
                    ));
                }
                DragDropEvent::Drop { paths, .. } => {
                    let _ = proxy_drop.send_event(UserEvent::EvalJs(
                        "window.__stormDropState && window.__stormDropState('drop');".into(),
                    ));
                    let strs: Vec<String> = paths.into_iter().map(|p| p.to_string_lossy().to_string()).collect();
                    if !strs.is_empty() {
                        ctrl_drop.add_paths_to_queue(strs);
                    }
                }
                _ => {}
            }
            true
        })
        .build(&window)
        .expect("build webview2");

    // Subclass root window for DEF-015 Snap overlay + Law 71 WM_DROPFILES
    unsafe {
        let prev = SetWindowLongPtrW(hwnd as HWND, GWLP_WNDPROC, storm_wnd_proc as *const () as isize);
        let _ = SUBCLASS_STATE.set(SubclassState {
            orig_wndproc: prev,
            proxy: proxy.clone(),
            ctrl: ctrl.clone(),
            snap_rect: Mutex::new(SnapMaxRect::default()),
            snap_overlay_hwnd: AtomicIsize::new(0),
            snap_hovered: AtomicBool::new(false),
            snap_pressed: AtomicBool::new(false),
        });
        if elevated {
            enable_elevated_uipi_drag_drop(hwnd as HWND);
        }
    }

    // DEF-016 / DEF-019: show window AFTER WebView2 is built (stay hidden in --startup-smoke-test!)
    if !smoke_test_mode {
        window.set_visible(true);
        if saved_win_max {
            window.set_maximized(true);
        }
    }
    unsafe {
        sync_webview_to_client_rect(hwnd as HWND);
    }
    if smoke_test_mode {
        let proxy_smoke = proxy.clone();
        std::thread::spawn(move || {
            let t0 = Instant::now();
            while !SMOKE_UI_READY.load(Ordering::SeqCst) && t0.elapsed().as_secs() < 12 {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            std::thread::sleep(std::time::Duration::from_millis(400));
            let _ = proxy_smoke.send_event(UserEvent::WindowCmd("smoke_finish".into()));
        });
    }

    if elevated {
        let proxy_uipi = proxy.clone();
        rt.spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            let _ = proxy_uipi.send_event(UserEvent::WindowCmd("refresh_elevated_dnd".into()));
        });
    }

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
    let mut wake_thread = if wake_event_raw != 0 {
        let proxy_wake = proxy.clone();
        let quitting_wake = Arc::clone(&quitting);
        std::thread::Builder::new()
            .name("storm-wake-listener".to_string())
            .spawn(move || unsafe {
                let handle = wake_event_raw as HANDLE;
                while WaitForSingleObject(handle, INFINITE) == WAIT_OBJECT_0 {
                    if *quitting_wake.lock().unwrap_or_else(|e| e.into_inner()) {
                        break;
                    }
                    let _ = proxy_wake.send_event(UserEvent::TrayOpen);
                }
            })
            .ok()
    } else {
        None
    };

    let _ = Size::Logical(LogicalSize::new(1280.0, 800.0));
    let main_window_id = window.id();
    let startup_instant = Instant::now();
    let root_dir_for_kofi = paths.root_dir.clone();
    let mut kofi_popup: Option<(tao::window::Window, wry::WebView)> = None;
    let mut fullscreen_snap: Option<FullscreenSnapshot> = None;

    let perform_shutdown = move |quitting: &Arc<Mutex<bool>>,
                                     kofi_popup: &mut Option<(tao::window::Window, wry::WebView)>,
                                     wake_thread: &mut Option<std::thread::JoinHandle<()>>,
                                     tray_handle: &tray::TrayHandle,
                                     flow: &mut ControlFlow| {
        if std::mem::replace(&mut *quitting.lock().unwrap_or_else(|e| e.into_inner()), true) {
            *flow = ControlFlow::Exit;
            return;
        }
        if wake_event_raw != 0 {
            unsafe { SetEvent(wake_event_raw as HANDLE); }
        }
        if let Some(jh) = wake_thread.take() {
            let _ = jh.join();
        }
        *kofi_popup = None;
        destroy_snap_overlay();
        tray_handle.shutdown();
        unsafe {
            if wake_event_raw != 0 {
                CloseHandle(wake_event_raw as HANDLE);
            }
            if single_instance_mutex_raw != 0 {
                CloseHandle(single_instance_mutex_raw as HANDLE);
            }
        }
        *flow = ControlFlow::Exit;
    };

    event_loop.run(move |event, target, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { window_id, event: WindowEvent::DroppedFile(path), .. } => {
                if window_id == main_window_id {
                    let s = path.to_string_lossy().to_string();
                    if !s.is_empty() {
                        let _ = webview.evaluate_script("window.__stormDropState && window.__stormDropState('drop');");
                        ctrl.add_paths_to_queue(vec![s]);
                    }
                }
            }
            Event::WindowEvent { window_id, event: WindowEvent::ScaleFactorChanged { .. }, .. } => {
                if window_id == main_window_id {
                    unsafe { sync_webview_to_client_rect(hwnd as HWND); }
                    let _ = webview.evaluate_script("window.__stormSyncSnapRect && window.__stormSyncSnapRect();");
                }
            }
            Event::WindowEvent { window_id, event: WindowEvent::Resized(_), .. } => {
                if window_id == main_window_id {
                    SMOKE_RESIZED_COUNT.fetch_add(1, Ordering::Relaxed);
                    // DEF-019: NEVER call sync_webview_to_client_rect / PostMessageW(WM_SIZE) / SWP_FRAMECHANGED here!
                    unsafe {
                        resize_webview_child_only(hwnd as HWND);
                        let is_max = window.is_maximized();
                        let _ = webview.evaluate_script(&format!(
                            "window.__stormWinMaximized && window.__stormWinMaximized({});",
                            if is_max { "true" } else { "false" }
                        ));
                        let ok = should_persist_normal_bounds(
                            startup_instant.elapsed().as_millis(),
                            window.is_visible(),
                            IsIconic(hwnd as HWND) != 0,
                        );
                        if ok {
                            save_window_placement(hwnd as HWND, &ctrl, false);
                        }
                    }
                }
            }
            Event::WindowEvent { window_id, event: WindowEvent::Moved(_), .. } => {
                if window_id == main_window_id {
                    unsafe {
                        let ok = should_persist_normal_bounds(
                            startup_instant.elapsed().as_millis(),
                            window.is_visible(),
                            IsIconic(hwnd as HWND) != 0,
                        );
                        if ok {
                            save_window_placement(hwnd as HWND, &ctrl, false);
                        }
                    }
                }
            }
            Event::WindowEvent { window_id, event: WindowEvent::Focused(true), .. } => {
                if window_id == main_window_id {
                    if elevated {
                        unsafe { enable_elevated_uipi_drag_drop(hwnd as HWND); }
                    }
                    raise_snap_overlay_top();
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
                    perform_shutdown(&quitting, &mut kofi_popup, &mut wake_thread, &tray_handle, flow);
                } else {
                    window.set_visible(false);
                }
            }
            Event::UserEvent(ev) => match ev {
                UserEvent::EvalJs(script) => {
                    let _ = webview.evaluate_script(&script);
                }
                UserEvent::ToggleMaximizeWindow => {
                    if IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) {
                        unsafe { apply_fullscreen_state(hwnd as HWND, &window, &webview, &mut fullscreen_snap, false); }
                    } else {
                        let next_max = !window.is_maximized();
                        window.set_maximized(next_max);
                        unsafe { sync_webview_to_client_rect(hwnd as HWND); }
                        let _ = webview.evaluate_script(&format!(
                            "window.__stormWinMaximized && window.__stormWinMaximized({});",
                            if next_max { "true" } else { "false" }
                        ));
                    }
                }
                UserEvent::ToggleFullscreen => {
                    let enter = !IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed);
                    unsafe { apply_fullscreen_state(hwnd as HWND, &window, &webview, &mut fullscreen_snap, enter); }
                }
                UserEvent::ExitFullscreen => {
                    unsafe { apply_fullscreen_state(hwnd as HWND, &window, &webview, &mut fullscreen_snap, false); }
                }
                UserEvent::SyncSnapMaxRect { x, y, w, h, visible } => {
                    let eff_vis = visible && !IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed);
                    sync_snap_overlay_hwnd(hwnd, SnapMaxRect { x, y, w, h, visible: eff_vis });
                }
                UserEvent::TrayOpen => {
                    let handed_off = take_cli_handoff_args();
                    if !handed_off.is_empty() {
                        handle_cli_or_uri_args(&ctrl, handed_off);
                    }
                    window.set_visible(true);
                    window.set_minimized(false);
                    unsafe {
                        bring_window_to_front(hwnd as HWND);
                        sync_webview_to_client_rect(hwnd as HWND);
                    }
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
                    perform_shutdown(&quitting, &mut kofi_popup, &mut wake_thread, &tray_handle, flow);
                }
                UserEvent::WindowCmd(cmd) => match cmd.as_str() {
                    "minimize" => window.set_minimized(true),
                    "maximize" => {
                        if IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) {
                            unsafe { apply_fullscreen_state(hwnd as HWND, &window, &webview, &mut fullscreen_snap, false); }
                        } else {
                            let next_max = !window.is_maximized();
                            window.set_maximized(next_max);
                            unsafe { sync_webview_to_client_rect(hwnd as HWND); }
                            let _ = webview.evaluate_script(&format!(
                                "window.__stormWinMaximized && window.__stormWinMaximized({});",
                                if next_max { "true" } else { "false" }
                            ));
                        }
                    }
                    "toggle_fullscreen" => {
                        let enter = !IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed);
                        unsafe { apply_fullscreen_state(hwnd as HWND, &window, &webview, &mut fullscreen_snap, enter); }
                    }
                    "exit_fullscreen" => {
                        unsafe { apply_fullscreen_state(hwnd as HWND, &window, &webview, &mut fullscreen_snap, false); }
                    }
                    "smoke_finish" => {
                        let ui_ok = SMOKE_UI_READY.load(Ordering::SeqCst);
                        let resizes = SMOKE_RESIZED_COUNT.load(Ordering::Relaxed);
                        let (wm_ok, rect_ok, rect_info) = unsafe {
                            let mut out_res: usize = 0;
                            let ping = SendMessageTimeoutW(
                                hwnd as HWND,
                                WM_NULL,
                                0,
                                0,
                                SMTO_ABORTIFHUNG,
                                1500,
                                &mut out_res,
                            ) != 0;
                            let (ro, ri) = verify_webview_rect_parity(hwnd as HWND);
                            (ping, ro, ri)
                        };
                        let pass = ui_ok && wm_ok && rect_ok && resizes < 40;
                        println!(
                            "STORM_STARTUP_SMOKE={} ui_ready={} wm_null={} resizes={} rect_ok={} ({})",
                            if pass { "PASS" } else { "FAIL" },
                            ui_ok, wm_ok, resizes, rect_ok, rect_info
                        );
                        perform_shutdown(&quitting, &mut kofi_popup, &mut wake_thread, &tray_handle, flow);
                        if !pass {
                            std::process::exit(1);
                        }
                    }
                    "sync_client_rect" => {
                        unsafe { sync_webview_to_client_rect(hwnd as HWND); }
                        let _ = webview.evaluate_script(&format!(
                            "window.__stormWinMaximized && window.__stormWinMaximized({});",
                            if window.is_maximized() { "true" } else { "false" }
                        ));
                    }
                    "refresh_elevated_dnd" => {
                        if elevated {
                            unsafe { enable_elevated_uipi_drag_drop(hwnd as HWND); }
                        }
                    }
                    "close" => {
                        unsafe { save_window_placement(hwnd as HWND, &ctrl, true); }
                        let to_tray = ctrl.inner.lock().unwrap_or_else(|e| e.into_inner()).settings.close_to_tray;
                        if to_tray {
                            window.set_visible(false);
                        } else {
                            perform_shutdown(&quitting, &mut kofi_popup, &mut wake_thread, &tray_handle, flow);
                        }
                    }
                    "force_quit" => {
                        unsafe { save_window_placement(hwnd as HWND, &ctrl, true); }
                        perform_shutdown(&quitting, &mut kofi_popup, &mut wake_thread, &tray_handle, flow);
                    }
                    "drag" => {
                        if !IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) {
                            let _ = window.drag_window();
                        }
                    }
                    "resize_n" => { if !IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) { let _ = window.drag_resize_window(ResizeDirection::North); } }
                    "resize_s" => { if !IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) { let _ = window.drag_resize_window(ResizeDirection::South); } }
                    "resize_e" => { if !IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) { let _ = window.drag_resize_window(ResizeDirection::East); } }
                    "resize_w" => { if !IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) { let _ = window.drag_resize_window(ResizeDirection::West); } }
                    "resize_ne" => { if !IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) { let _ = window.drag_resize_window(ResizeDirection::NorthEast); } }
                    "resize_nw" => { if !IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) { let _ = window.drag_resize_window(ResizeDirection::NorthWest); } }
                    "resize_se" => { if !IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) { let _ = window.drag_resize_window(ResizeDirection::SouthEast); } }
                    "resize_sw" => { if !IS_FULLSCREEN_ACTIVE.load(Ordering::Relaxed) { let _ = window.drag_resize_window(ResizeDirection::SouthWest); } }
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
                    let dark: i32 = if storage::is_light_theme(theme) { 0 } else { 1 };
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
                    let cur_theme = {
                        let g = ctrl.inner.lock().unwrap_or_else(|e| e.into_inner());
                        g.settings.theme.clone()
                    };
                    let parent_pos = window.outer_position().unwrap_or(tao::dpi::PhysicalPosition::new(80, 60));
                    let parent_sz = window.outer_size();
                    let (px, py, pw, ph) = storage::proportional_child_window_bounds(
                        parent_pos.x,
                        parent_pos.y,
                        parent_sz.width as i32,
                        parent_sz.height as i32,
                    );
                    let (cx, cy, cw, ch) = unsafe { clamp_window_to_monitor(px, py, pw, ph) };
                    if let Ok(pop_win) = WindowBuilder::new()
                        .with_title(&format!("GoldHEN {safe_tag} - SiSTR0 Official Ko-fi"))
                        .with_position(tao::dpi::PhysicalPosition::new(cx, cy))
                        .with_inner_size(tao::dpi::PhysicalSize::new(cw as u32, ch as u32))
                        .with_window_icon(load_icon())
                        .build(target)
                    {
                        let pop_dark: i32 = if storage::is_light_theme(&cur_theme) { 0 } else { 1 };
                        unsafe {
                            let _ = SetWindowPos(pop_win.hwnd() as HWND, ptr::null_mut(), cx, cy, cw, ch, SWP_NOZORDER | SWP_NOACTIVATE);
                            DwmSetWindowAttribute(pop_win.hwnd() as HWND, DWMWA_USE_IMMERSIVE_DARK_MODE, &pop_dark as *const _ as _, 4);
                        }
                        let dl_dir_c = dl_dir.clone();
                        let ctrl_done = ctrl.clone();
                        let tag_done = safe_tag.clone();
                        let root_done = root_dir_for_kofi.clone();
                        let pop_res = WebViewBuilder::new_with_web_context(&mut web_ctx)
                            .with_background_color(storage::theme_bg_rgba(&cur_theme))
                            .with_url(&url)
                            .with_download_started_handler(move |req_url, dest_path| {
                                if !goldhen::is_official_goldhen_url(&req_url) {
                                    return false;
                                }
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
