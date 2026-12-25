use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;
use std::ptr;

use windows_sys::core::{GUID, HRESULT, PCWSTR};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};

const CLSID_TASKBAR_LIST: GUID = GUID {
    data1: 0x56FDF344, data2: 0xFD6D, data3: 0x11d0,
    data4: [0x95, 0x8A, 0x00, 0x60, 0x97, 0xC9, 0xA0, 0x90],
};
const IID_ITASKBAR_LIST3: GUID = GUID {
    data1: 0xEA1AFB91, data2: 0x9E28, data3: 0x4B86,
    data4: [0x90, 0xE9, 0x9E, 0x9F, 0x8A, 0x5E, 0xEF, 0xAF],
};

#[repr(C)]
struct ComObj { vtbl: *const *const c_void }

pub struct TaskbarController { ptr: *mut ComObj }

impl TaskbarController {
    pub fn new() -> Self {
        unsafe {
            let _ = CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32);
            let mut raw: *mut c_void = ptr::null_mut();
            if CoCreateInstance(&CLSID_TASKBAR_LIST, ptr::null_mut(), CLSCTX_INPROC_SERVER, &IID_ITASKBAR_LIST3, &mut raw) >= 0 && !raw.is_null() {
                let obj = raw as *mut ComObj;
                let init: unsafe extern "system" fn(*mut c_void) -> HRESULT = std::mem::transmute(*(*obj).vtbl.add(3));
                if init(raw) >= 0 { return Self { ptr: obj }; }
                let rel: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*(*obj).vtbl.add(2));
                rel(raw);
            }
            Self { ptr: ptr::null_mut() }
        }
    }

    pub fn set_progress(&self, hwnd: isize, done: u64, total: u64) {
        if self.ptr.is_null() || hwnd == 0 { return; }
        unsafe {
            let state: unsafe extern "system" fn(*mut c_void, HWND, i32) -> HRESULT = std::mem::transmute(*(*self.ptr).vtbl.add(10));
            let val: unsafe extern "system" fn(*mut c_void, HWND, u64, u64) -> HRESULT = std::mem::transmute(*(*self.ptr).vtbl.add(9));
            if total == 0 || done >= total { let _ = state(self.ptr as _, hwnd as HWND, 0); }
            else { let _ = state(self.ptr as _, hwnd as HWND, 2); let _ = val(self.ptr as _, hwnd as HWND, done, total); }
        }
    }

    pub fn set_tooltip(&self, hwnd: isize, text: &str) {
        if self.ptr.is_null() || hwnd == 0 { return; }
        let w: Vec<u16> = OsStr::new(text).encode_wide().chain(std::iter::once(0)).collect();
        unsafe {
            let tip: unsafe extern "system" fn(*mut c_void, HWND, PCWSTR) -> HRESULT = std::mem::transmute(*(*self.ptr).vtbl.add(19));
            let _ = tip(self.ptr as _, hwnd as HWND, w.as_ptr());
        }
    }
}

impl Drop for TaskbarController {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                let rel: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*(*self.ptr).vtbl.add(2));
                rel(self.ptr as _);
            }
        }
    }
}
