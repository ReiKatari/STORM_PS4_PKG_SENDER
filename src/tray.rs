//! Native Win32 system tray icon matching STORM LIMITS 1-to-1:
//! Double-buffered owner-drawn dark menu, DWM sharp border/corners, TrackMouseEvent,
//! VK_ESCAPE close, monitor work-area clamping, zero icons/emojis in text,
//! strictly localized across all 16 languages (resolves "auto" to live OS language!).
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr;
use std::sync::{Arc, Mutex};

use tao::event_loop::EventLoopProxy;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetMonitorInfoW,
    InvalidateRect, LineTo, MonitorFromPoint, MoveToEx, SelectObject, SetBkMode, SetTextColor,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DT_LEFT,
    DT_SINGLELINE, DT_VCENTER, FF_SWISS, FW_BOLD, FW_NORMAL, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos,
    GetMessageW, GetWindowLongPtrW, LoadCursorW, LoadImageW, PostMessageW, PostQuitMessage,
    RegisterClassW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    TranslateMessage, GWLP_USERDATA, HICON, HWND_TOPMOST, IDC_ARROW, IMAGE_ICON, LR_DEFAULTSIZE,
    LR_LOADFROMFILE, MSG, SWP_SHOWWINDOW, SW_HIDE, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_DESTROY,
    WM_ERASEBKGND, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_PAINT, WM_RBUTTONUP, WNDCLASSW, WS_CLIPSIBLINGS, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::models::{APP_NAME, UserEvent};

const WM_TRAY_ICON: u32 = WM_APP + 70;
const WM_EXIT_TRAY: u32 = WM_APP + 71;
const WM_MOUSELEAVE: u32 = 0x02A3;

const MENU_W: i32 = 286;
const ITEM_H: i32 = 34;
const SEP_H: i32 = 9;
const PAD_V: i32 = 6;
const MENU_H: i32 = PAD_V * 2 + ITEM_H * 4 + SEP_H;

const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWA_BORDER_COLOR: u32 = 34;
const DWMWCP_DONOTROUND: u32 = 1;

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn hex_to_colorref(hex: &str, fallback: u32) -> u32 {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 { return fallback; }
    let Ok(r) = u32::from_str_radix(&h[0..2], 16) else { return fallback };
    let Ok(g) = u32::from_str_radix(&h[2..4], 16) else { return fallback };
    let Ok(b) = u32::from_str_radix(&h[4..6], 16) else { return fallback };
    (b << 16) | (g << 8) | r
}

fn theme_palette(theme: &str, accent_hex: &str) -> (u32, u32, u32, u32, u32) {
    let border = hex_to_colorref(accent_hex, 0x00F6_5C8B);
    match theme {
        "night" => (hex_to_colorref("#0A0D14", 0), hex_to_colorref("#1E283E", 0), border, hex_to_colorref("#232838", 0), 0x00FA_F2EE),
        "dark" => (hex_to_colorref("#191C22", 0), hex_to_colorref("#2B303C", 0), border, hex_to_colorref("#343A46", 0), 0x00F6_F4F4),
        "day" => (hex_to_colorref("#FFFFFF", 0), hex_to_colorref("#E3E9F5", 0), border, hex_to_colorref("#CBD5E1", 0), hex_to_colorref("#111827", 0)),
        "fantasy" => (hex_to_colorref("#1A1530", 0), hex_to_colorref("#35295C", 0), border, hex_to_colorref("#43356E", 0), hex_to_colorref("#FEF9C3", 0)),
        "cyberpunk" => (hex_to_colorref("#151026", 0), hex_to_colorref("#2A1847", 0), border, hex_to_colorref("#3A225D", 0), 0x00FC_FAF8),
        "warhammer" => (hex_to_colorref("#191410", 0), hex_to_colorref("#382C24", 0), border, hex_to_colorref("#4D3E32", 0), hex_to_colorref("#FEF3C7", 0)),
        "elemental" => (hex_to_colorref("#102028", 0), hex_to_colorref("#1B3846", 0), border, hex_to_colorref("#284D5F", 0), 0x00FD_FAEF),
        "storm" => (hex_to_colorref("#101936", 0), hex_to_colorref("#1D3162", 0), border, hex_to_colorref("#2A427D", 0), 0x00FF_F5F1),
        _ => (hex_to_colorref("#141026", 0), hex_to_colorref("#2E2652", 0), border, hex_to_colorref("#322D50", 0), 0x00FC_FAF8),
    }
}

pub fn menu_labels(lang: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    let eff = crate::storage::resolve_effective_lang(lang);
    match eff.as_str() {
        "de" => ("STORM PS4 PKG SENDER öffnen", "Nach Updates suchen", "Über das Programm", "Beenden"),
        "es" => ("Abrir STORM PS4 PKG SENDER", "Buscar actualizaciones", "Acerca de", "Salir"),
        "fr" => ("Ouvrir STORM PS4 PKG SENDER", "Vérifier les mises à jour", "À propos", "Quitter"),
        "it" => ("Apri STORM PS4 PKG SENDER", "Cerca aggiornamenti", "Informazioni", "Esci"),
        "pt-BR" => ("Abrir STORM PS4 PKG SENDER", "Verificar atualizações", "Sobre", "Sair"),
        "vi" => ("Mở STORM PS4 PKG SENDER", "Kiểm tra cập nhật", "Giới thiệu", "Thoát"),
        "be" => ("Адкрыць STORM PS4 PKG SENDER", "Праверыць абнаўленні", "Пра праграму", "Выхад"),
        "ru" => ("Открыть STORM PS4 PKG SENDER", "Проверить обновления", "О программе", "Выход"),
        "uk" => ("Відкрити STORM PS4 PKG SENDER", "Перевірити оновлення", "Про програму", "Вихід"),
        "ur" => ("STORM PS4 PKG SENDER کھولیں", "اپ ڈیٹس چیک کریں", "پروگرام کے بارے میں", "باہر نکلیں"),
        "ar" => ("فتح STORM PS4 PKG SENDER", "التحقق من التحديثات", "حول البرنامج", "خروج"),
        "hi" => ("STORM PS4 PKG SENDER खोलें", "अपडेट जांचें", "प्रोग्राम के बारे में", "बाहर निकलें"),
        "bn" => ("STORM PS4 PKG SENDER খুলুন", "আপডেট পরীক্ষা করুন", "অ্যাপ সম্পর্কে", "প্রস্থান"),
        "ja" => ("STORM PS4 PKG SENDER を開く", "アップデートを確認", "アプリについて", "終了"),
        "zh" => ("打开 STORM PS4 PKG SENDER", "检查更新", "关于程序", "退出"),
        _ => ("Open STORM PS4 PKG SENDER", "Check for updates", "About", "Exit"),
    }
}

#[derive(Clone)]
struct TrayStyle {
    lang: String,
    theme: String,
    accent: String,
}

struct TrayCtx {
    proxy: EventLoopProxy<UserEvent>,
    style: Arc<Mutex<TrayStyle>>,
    nid: NOTIFYICONDATAW,
    menu_hwnd: HWND,
    hover: i32,
    tracking_mouse: bool,
}

pub struct TrayHandle {
    hwnd: isize,
    style: Arc<Mutex<TrayStyle>>,
}

impl TrayHandle {
    pub fn spawn(proxy: EventLoopProxy<UserEvent>, initial_lang: String, initial_theme: String, initial_accent: String) -> Self {
        let resolved_lang = crate::storage::resolve_effective_lang(&initial_lang);
        let style = Arc::new(Mutex::new(TrayStyle {
            lang: resolved_lang,
            theme: if initial_theme.is_empty() { "midnight".into() } else { initial_theme },
            accent: if initial_accent.is_empty() { "#8B5CF6".into() } else { initial_accent },
        }));
        let style_bg = style.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("storm-ps4-tray".into())
            .spawn(move || unsafe {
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
                    hInstance: hinst, hIcon: ptr::null_mut(), hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
                    hbrBackground: ptr::null_mut(), lpszMenuName: ptr::null(), lpszClassName: menu_cls.as_ptr(),
                });

                let hwnd = CreateWindowExW(0, cls.as_ptr(), wide(APP_NAME).as_ptr(), 0, 0, 0, 0, 0, ptr::null_mut(), ptr::null_mut(), hinst, ptr::null());
                let menu_hwnd = CreateWindowExW(
                    WS_EX_TOPMOST | WS_EX_TOOLWINDOW, menu_cls.as_ptr(), wide(APP_NAME).as_ptr(),
                    WS_POPUP | WS_CLIPSIBLINGS, 0, 0, MENU_W, MENU_H, hwnd, ptr::null_mut(), hinst, ptr::null(),
                );
                let corner = DWMWCP_DONOTROUND;
                let _ = DwmSetWindowAttribute(menu_hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as _, 4);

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

                let ctx = Box::into_raw(Box::new(TrayCtx { proxy, style: style_bg, nid, menu_hwnd, hover: -1, tracking_mouse: false }));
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
                let _ = DestroyWindow(b.menu_hwnd);
            })
            .ok();
        Self { hwnd: rx.recv().unwrap_or(0), style }
    }

    pub fn set_language(&self, l: &str) {
        if let Ok(mut g) = self.style.lock() {
            g.lang = crate::storage::resolve_effective_lang(l);
        }
    }

    pub fn set_theme_and_lang(&self, l: &str, theme: &str, accent: &str) {
        if let Ok(mut g) = self.style.lock() {
            if !l.is_empty() { g.lang = crate::storage::resolve_effective_lang(l); }
            if !theme.is_empty() { g.theme = theme.to_string(); }
            if !accent.is_empty() { g.accent = accent.to_string(); }
        }
    }

    pub fn shutdown(&self) {
        if self.hwnd != 0 {
            unsafe { PostMessageW(self.hwnd as HWND, WM_EXIT_TRAY, 0, 0); }
        }
    }
}

fn hit_row(y: i32) -> i32 {
    if y >= PAD_V && y < PAD_V + ITEM_H { 0 }
    else if y >= PAD_V + ITEM_H && y < PAD_V + ITEM_H * 2 { 1 }
    else if y >= PAD_V + ITEM_H * 2 && y < PAD_V + ITEM_H * 3 { 2 }
    else if y >= PAD_V + ITEM_H * 3 + SEP_H && y < PAD_V + ITEM_H * 4 + SEP_H { 3 }
    else { -1 }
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
                let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
                let mut mi: MONITORINFO = std::mem::zeroed();
                mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                let (mut x, mut y) = (pt.x - MENU_W / 2, pt.y - MENU_H - 6);
                if GetMonitorInfoW(mon, &mut mi) != 0 {
                    let wr = mi.rcWork;
                    x = x.clamp(wr.left + 4, (wr.right - MENU_W - 4).max(wr.left + 4));
                    y = y.clamp(wr.top + 4, (wr.bottom - MENU_H - 4).max(wr.top + 4));
                }
                if let Ok(g) = ctx.style.lock() {
                    let (_, _, border_c, _, _) = theme_palette(&g.theme, &g.accent);
                    let _ = DwmSetWindowAttribute(ctx.menu_hwnd, DWMWA_BORDER_COLOR, &border_c as *const _ as _, 4);
                }
                ctx.hover = -1;
                ctx.tracking_mouse = false;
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
        WM_ERASEBKGND => 1,
        WM_KILLFOCUS => { ShowWindow(hwnd, SW_HIDE); 0 }
        WM_ACTIVATE => {
            if (wp & 0xFFFF) as u32 == WA_INACTIVE {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_KEYDOWN => {
            if wp as u32 == VK_ESCAPE as u32 {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_MOUSELEAVE => {
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                ctx.tracking_mouse = false;
                if ctx.hover != -1 {
                    ctx.hover = -1;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                if !ctx.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    ctx.tracking_mouse = true;
                }
                let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
                let idx = hit_row(y);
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
                let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
                let idx = hit_row(y);
                match idx {
                    0 => { let _ = ctx.proxy.send_event(UserEvent::TrayOpen); }
                    1 => { let _ = ctx.proxy.send_event(UserEvent::TrayCheckUpdates); }
                    2 => { let _ = ctx.proxy.send_event(UserEvent::ExternalArg("open_about".into())); let _ = ctx.proxy.send_event(UserEvent::TrayOpen); }
                    3 => { let _ = ctx.proxy.send_event(UserEvent::TrayExit); }
                    _ => {}
                }
            }
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc_screen = BeginPaint(hwnd, &mut ps);
            let mut crc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut crc);
            let w = crc.right - crc.left;
            let h = crc.bottom - crc.top;
            let hdc = CreateCompatibleDC(hdc_screen);
            let bmp = CreateCompatibleBitmap(hdc_screen, w, h);
            let old_bmp = SelectObject(hdc, bmp as _);

            let (lang_s, theme_s, accent_s) = if !ptr.is_null() {
                let ctx = &*ptr;
                if let Ok(g) = ctx.style.lock() {
                    (g.lang.clone(), g.theme.clone(), g.accent.clone())
                } else { ("ru".into(), "midnight".into(), "#8B5CF6".into()) }
            } else { ("ru".into(), "midnight".into(), "#8B5CF6".into()) };

            let (bg_c, hov_c, border_c, sep_c, text_c) = theme_palette(&theme_s, &accent_s);
            let bg = CreateSolidBrush(bg_c);
            let hov = CreateSolidBrush(hov_c);
            let rc = RECT { left: 0, top: 0, right: w, bottom: h };
            FillRect(hdc, &rc, bg);

            let pen = CreatePen(PS_SOLID, 1, border_c);
            let old_pen = SelectObject(hdc, pen as _);
            MoveToEx(hdc, 0, 0, ptr::null_mut());
            LineTo(hdc, w - 1, 0);
            LineTo(hdc, w - 1, h - 1);
            LineTo(hdc, 0, h - 1);
            LineTo(hdc, 0, 0);

            let sep_pen = CreatePen(PS_SOLID, 1, sep_c);
            SelectObject(hdc, sep_pen as _);
            let sep_y = PAD_V + ITEM_H * 3 + SEP_H / 2;
            MoveToEx(hdc, 12, sep_y, ptr::null_mut());
            LineTo(hdc, w - 12, sep_y);

            SetBkMode(hdc, TRANSPARENT as i32);
            let font_name = wide("Century Gothic");
            let font_bold = CreateFontW(-13, 0, 0, 0, FW_BOLD as i32, 0, 0, 0, DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, CLEARTYPE_QUALITY as u32, (DEFAULT_PITCH | FF_SWISS) as u32, font_name.as_ptr());
            let font_norm = CreateFontW(-13, 0, 0, 0, FW_NORMAL as i32, 0, 0, 0, DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, CLEARTYPE_QUALITY as u32, (DEFAULT_PITCH | FF_SWISS) as u32, font_name.as_ptr());

            if !ptr.is_null() {
                let ctx = &*ptr;
                let (l0, l1, l2, l3) = menu_labels(&lang_s);
                let items = [
                    (0, l0, PAD_V),
                    (1, l1, PAD_V + ITEM_H),
                    (2, l2, PAD_V + ITEM_H * 2),
                    (3, l3, PAD_V + ITEM_H * 3 + SEP_H),
                ];
                for (idx, txt, top) in items {
                    let mut irc = RECT { left: 2, top, right: w - 2, bottom: top + ITEM_H };
                    if ctx.hover == idx {
                        FillRect(hdc, &irc, hov);
                    }
                    SelectObject(hdc, (if idx == 0 { font_bold } else { font_norm }) as _);
                    SetTextColor(hdc, text_c);
                    irc.left = 14;
                    let wtxt = wide(txt);
                    DrawTextW(hdc, wtxt.as_ptr(), -1, &mut irc, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
                }
            }

            BitBlt(hdc_screen, 0, 0, w, h, hdc, 0, 0, SRCCOPY);
            SelectObject(hdc, old_pen);
            SelectObject(hdc, old_bmp);
            DeleteObject(font_bold as _);
            DeleteObject(font_norm as _);
            DeleteObject(sep_pen as _);
            DeleteObject(pen as _);
            DeleteObject(bg as _);
            DeleteObject(hov as _);
            DeleteObject(bmp as _);
            DeleteDC(hdc);
            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
