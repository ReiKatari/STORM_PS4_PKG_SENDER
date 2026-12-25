//! Native Win32 system tray icon with dark MIDNIGHT custom owner-drawn popup menu
//! (standard system font, strictly ZERO icons or emojis in menu text, Close-to-Tray support).
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr;
use std::sync::{Arc, Mutex};

use tao::event_loop::EventLoopProxy;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, InvalidateRect, LineTo, MoveToEx, SelectObject, SetBkMode, SetTextColor,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DT_LEFT,
    DT_SINGLELINE, DT_VCENTER, FF_SWISS, FW_BOLD, FW_NORMAL, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
    PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    GetWindowLongPtrW, LoadImageW, PostMessageW, PostQuitMessage, RegisterClassW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage,
    GWLP_USERDATA, HICON, HWND_TOPMOST, IMAGE_ICON, LR_DEFAULTSIZE, LR_LOADFROMFILE, MSG,
    SWP_SHOWWINDOW, SW_HIDE, WM_APP, WM_DESTROY, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::models::{APP_NAME, UserEvent};

const WM_TRAY_ICON: u32 = WM_APP + 70;
const WM_EXIT_TRAY: u32 = WM_APP + 71;
const MENU_W: i32 = 250;
const ITEM_H: i32 = 34;
const MENU_H: i32 = 12 + ITEM_H * 3;

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn menu_labels(lang: &str) -> (&'static str, &'static str, &'static str) {
    match lang {
        "ru" => ("Развернуть STORM PS4 PKG SENDER", "Проверить обновления", "Выход"),
        "uk" => ("Розгорнути STORM PS4 PKG SENDER", "Перевірити оновлення", "Вихід"),
        "de" => ("STORM PS4 PKG SENDER öffnen", "Nach Updates suchen", "Beenden"),
        "fr" => ("Ouvrir STORM PS4 PKG SENDER", "Rechercher des mises à jour", "Quitter"),
        "es" => ("Abrir STORM PS4 PKG SENDER", "Buscar actualizaciones", "Salir"),
        _ => ("Open STORM PS4 PKG SENDER", "Check updates", "Exit"),
    }
}

struct TrayCtx {
    proxy: EventLoopProxy<UserEvent>,
    lang: Arc<Mutex<String>>,
    nid: NOTIFYICONDATAW,
    menu_hwnd: HWND,
    hover: i32,
}

pub struct TrayHandle {
    hwnd: isize,
    lang: Arc<Mutex<String>>,
}

impl TrayHandle {
    pub fn spawn(proxy: EventLoopProxy<UserEvent>, initial_lang: String) -> Self {
        let lang = Arc::new(Mutex::new(initial_lang));
        let lang_bg = lang.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let hinst = GetModuleHandleW(ptr::null());
            let cls = wide("StormPs4SenderTrayClass");
            let menu_cls = wide("StormPs4SenderDarkMenuClass");

            RegisterClassW(&WNDCLASSW {
                style: 0, lpfnWndProc: Some(tray_wnd_proc), cbClsExtra: 0, cbWndExtra: 0,
                hInstance: hinst, hIcon: ptr::null_mut(), hCursor: ptr::null_mut(),
                hbrBackground: ptr::null_mut(), lpszMenuName: ptr::null(), lpszClassName: cls.as_ptr(),
            });
            RegisterClassW(&WNDCLASSW {
                style: 0, lpfnWndProc: Some(menu_wnd_proc), cbClsExtra: 0, cbWndExtra: 0,
                hInstance: hinst, hIcon: ptr::null_mut(), hCursor: ptr::null_mut(),
                hbrBackground: ptr::null_mut(), lpszMenuName: ptr::null(), lpszClassName: menu_cls.as_ptr(),
            });

            let hwnd = CreateWindowExW(0, cls.as_ptr(), wide(APP_NAME).as_ptr(), 0, 0, 0, 0, 0, ptr::null_mut(), ptr::null_mut(), hinst, ptr::null());
            let menu_hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW, menu_cls.as_ptr(), wide("Menu").as_ptr(),
                WS_POPUP, 0, 0, MENU_W, MENU_H, hwnd, ptr::null_mut(), hinst, ptr::null(),
            );

            let icon_path = std::env::current_exe().ok()
                .and_then(|p| p.parent().map(|d| d.join("assets").join("AppIcon.ico")))
                .unwrap_or_default();
            let hicon = if icon_path.is_file() {
                LoadImageW(ptr::null_mut(), wide(&icon_path.to_string_lossy()).as_ptr(), IMAGE_ICON, 0, 0, LR_LOADFROMFILE | LR_DEFAULTSIZE) as HICON
            } else { ptr::null_mut() };

            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY_ICON;
            nid.hIcon = hicon;
            let tip = wide(APP_NAME);
            let n = tip.len().min(nid.szTip.len() - 1);
            nid.szTip[..n].copy_from_slice(&tip[..n]);
            Shell_NotifyIconW(NIM_ADD, &nid);

            let ctx = Box::into_raw(Box::new(TrayCtx { proxy, lang: lang_bg, nid, menu_hwnd, hover: -1 }));
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ctx as isize);
            SetWindowLongPtrW(menu_hwnd, GWLP_USERDATA, ctx as isize);
            let _ = tx.send(hwnd as isize);

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let b = Box::from_raw(ctx);
            Shell_NotifyIconW(NIM_DELETE, &b.nid);
        });
        Self { hwnd: rx.recv().unwrap_or(0), lang }
    }

    pub fn set_language(&self, l: &str) {
        if let Ok(mut g) = self.lang.lock() { *g = l.to_string(); }
    }

    pub fn shutdown(&self) {
        if self.hwnd != 0 {
            unsafe { PostMessageW(self.hwnd as HWND, WM_EXIT_TRAY, 0, 0); }
        }
    }
}

unsafe extern "system" fn tray_wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_EXIT_TRAY => { PostQuitMessage(0); 0 }
        WM_TRAY_ICON => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayCtx;
            if ptr.is_null() { return 0; }
            let ctx = &mut *ptr;
            let ev = lp as u32;
            if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                let _ = ctx.proxy.send_event(UserEvent::TrayOpen);
            } else if ev == WM_RBUTTONUP {
                let mut pt: POINT = std::mem::zeroed();
                GetCursorPos(&mut pt);
                ctx.hover = -1;
                let x = (pt.x - MENU_W / 2).max(4);
                let y = (pt.y - MENU_H - 6).max(4);
                SetWindowPos(ctx.menu_hwnd, HWND_TOPMOST, x, y, MENU_W, MENU_H, SWP_SHOWWINDOW);
                SetForegroundWindow(ctx.menu_hwnd);
                InvalidateRect(ctx.menu_hwnd, ptr::null(), 0);
            }
            0
        }
        WM_DESTROY => { PostQuitMessage(0); 0 }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn menu_wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayCtx;
    match msg {
        WM_KILLFOCUS => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_MOUSEMOVE => {
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
                let idx = if y >= 6 && y < 6 + ITEM_H * 3 { (y - 6) / ITEM_H } else { -1 };
                if idx != ctx.hover {
                    ctx.hover = idx;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            ShowWindow(hwnd, SW_HIDE);
            if !ptr.is_null() {
                let ctx = &*ptr;
                match ctx.hover {
                    0 => { let _ = ctx.proxy.send_event(UserEvent::TrayOpen); }
                    1 => { let _ = ctx.proxy.send_event(UserEvent::TrayCheckUpdates); }
                    2 => { let _ = ctx.proxy.send_event(UserEvent::TrayExit); }
                    _ => {}
                }
            }
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            // MIDNIGHT dark theme (#141026 bg, #8B5CF6 accent border, #2E2652 hover, #FFFFFF text)
            let bg = CreateSolidBrush(0x0026_1014); // BGR for #141026
            let hov = CreateSolidBrush(0x0052_262E); // BGR for #2E2652
            let rc = RECT { left: 0, top: 0, right: MENU_W, bottom: MENU_H };
            FillRect(hdc, &rc, bg);

            let pen = CreatePen(PS_SOLID, 1, 0x00F6_5C8B); // BGR for #8B5CF6
            let old_pen = SelectObject(hdc, pen as _);
            MoveToEx(hdc, 0, 0, ptr::null_mut());
            LineTo(hdc, MENU_W - 1, 0);
            LineTo(hdc, MENU_W - 1, MENU_H - 1);
            LineTo(hdc, 0, MENU_H - 1);
            LineTo(hdc, 0, 0);

            SetBkMode(hdc, TRANSPARENT as i32);
            let font_name = wide("Segoe UI");
            let font_bold = CreateFontW(-12, 0, 0, 0, FW_BOLD as i32, 0, 0, 0, DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, CLEARTYPE_QUALITY as u32, (DEFAULT_PITCH | FF_SWISS) as u32, font_name.as_ptr());
            let font_norm = CreateFontW(-12, 0, 0, 0, FW_NORMAL as i32, 0, 0, 0, DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, CLEARTYPE_QUALITY as u32, (DEFAULT_PITCH | FF_SWISS) as u32, font_name.as_ptr());

            if !ptr.is_null() {
                let ctx = &*ptr;
                let lang_s = ctx.lang.lock().map(|s| s.clone()).unwrap_or_default();
                let (l0, l1, l2) = menu_labels(&lang_s);
                let items = [l0, l1, l2];
                for (i, txt) in items.iter().enumerate() {
                    let top = 6 + (i as i32) * ITEM_H;
                    let mut irc = RECT { left: 2, top, right: MENU_W - 2, bottom: top + ITEM_H };
                    if ctx.hover == i as i32 {
                        FillRect(hdc, &irc, hov);
                    }
                    SelectObject(hdc, (if i == 0 { font_bold } else { font_norm }) as _);
                    SetTextColor(hdc, 0x00FF_FFFF);
                    irc.left = 14;
                    let wtxt = wide(txt);
                    DrawTextW(hdc, wtxt.as_ptr(), -1, &mut irc, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
                }
            }
            SelectObject(hdc, old_pen);
            DeleteObject(font_bold as _);
            DeleteObject(font_norm as _);
            DeleteObject(pen as _);
            DeleteObject(bg as _);
            DeleteObject(hov as _);
            EndPaint(hwnd, &ps);
            let _ = DestroyWindow;
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
