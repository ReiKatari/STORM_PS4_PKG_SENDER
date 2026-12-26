use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::models::AppSettings;

#[derive(Debug, Clone)]
pub struct StoragePaths {
    pub root_dir: PathBuf,
    pub settings_file: PathBuf,
    pub settings_bak: PathBuf,
    pub icons_cache_dir: PathBuf,
    pub downloads_dir: PathBuf,
    pub extracted_dir: PathBuf,
    pub saves_dir: PathBuf,
    pub updates_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub is_portable: bool,
}

impl StoragePaths {
    pub fn resolve(custom_root: Option<&Path>) -> Self {
        let (root_dir, is_portable) = if let Some(d) = custom_root {
            (d.to_path_buf(), true)
        } else {
            #[cfg(target_os = "windows")]
            {
                let exe_dir = std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                    .unwrap_or_else(|| PathBuf::from("."));
                if exe_dir.join(".portable").exists() {
                    (exe_dir.join("data"), true)
                } else {
                    let roaming = std::env::var_os("APPDATA")
                        .map(PathBuf::from)
                        .unwrap_or_else(std::env::temp_dir)
                        .join("STORM PS4 PKG SENDER");
                    (roaming, false)
                }
            }
            #[cfg(not(target_os = "windows"))]
            {
                (PathBuf::from("/storage/emulated/0/STORM PS4 PKG SENDER"), false)
            }
        };

        let p = Self {
            settings_file: root_dir.join("settings.json"),
            settings_bak: root_dir.join("settings.good.bak"),
            icons_cache_dir: root_dir.join("cache").join("icons"),
            downloads_dir: root_dir.join("downloads"),
            extracted_dir: root_dir.join("extracted"),
            saves_dir: root_dir.join("saves"),
            updates_dir: root_dir.join("updates"),
            logs_dir: root_dir.join("logs"),
            root_dir,
            is_portable,
        };
        for d in [
            &p.root_dir,
            &p.icons_cache_dir,
            &p.downloads_dir,
            &p.extracted_dir,
            &p.saves_dir,
            &p.updates_dir,
            &p.logs_dir,
        ] {
            let _ = fs::create_dir_all(d);
        }
        p
    }
}

pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp.{}", rand::random::<u32>()));
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(data)?;
        let _ = f.sync_all();
    }
    #[cfg(target_os = "windows")]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };
        let src: Vec<u16> = OsStr::new(&tmp).encode_wide().chain(std::iter::once(0)).collect();
        let dst: Vec<u16> = OsStr::new(path).encode_wide().chain(std::iter::once(0)).collect();
        let ok = unsafe {
            MoveFileExW(
                src.as_ptr(),
                dst.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok != 0 {
            return Ok(());
        }
        // Fallback if MoveFileExW fails on cross-volume or odd filesystem
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        fs::rename(&tmp, path)?;
        return Ok(());
    }
    #[cfg(not(target_os = "windows"))]
    {
        fs::rename(&tmp, path)?;
        Ok(())
    }
}

pub fn normalize_os_lang(raw: &str) -> String {
    let low = raw.trim().to_ascii_lowercase().replace('_', "-");
    let prefix = low.split('-').next().unwrap_or("en");
    match prefix {
        "de" => "de",
        "en" => "en",
        "es" => "es",
        "fr" => "fr",
        "it" => "it",
        "pt" => "pt-BR",
        "vi" => "vi",
        "be" => "be",
        "ru" => "ru",
        "uk" => "uk",
        "ur" => "ur",
        "ar" => "ar",
        "hi" => "hi",
        "bn" => "bn",
        "ja" => "ja",
        "zh" => "zh",
        _ => "en",
    }
    .to_string()
}

pub fn map_win32_lang_id(lang_id: u16) -> &'static str {
    let primary = lang_id & 0x03FF;
    match primary {
        0x07 => "de",
        0x0A => "es",
        0x0C => "fr",
        0x10 => "it",
        0x16 => "pt-BR",
        0x2A => "vi",
        0x23 => "be",
        0x19 => "ru",
        0x22 => "uk",
        0x20 => "ur",
        0x01 => "ar",
        0x39 => "hi",
        0x45 => "bn",
        0x11 => "ja",
        0x04 => "zh",
        _ => "en",
    }
}

pub fn detect_os_language() -> String {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Globalization::{GetSystemDefaultUILanguage, GetUserDefaultUILanguage};
        let user_lang = unsafe { GetUserDefaultUILanguage() };
        let lang_id = if user_lang != 0 {
            user_lang
        } else {
            unsafe { GetSystemDefaultUILanguage() }
        };
        if lang_id != 0 {
            return map_win32_lang_id(lang_id).to_string();
        }
        use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
        let mut buf = [0u16; 85];
        let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if n > 0 {
            let s = String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1)]);
            return normalize_os_lang(&s);
        }
    }
    for key in ["LC_ALL", "LANG"] {
        if let Ok(v) = std::env::var(key) {
            if !v.is_empty() {
                return normalize_os_lang(&v);
            }
        }
    }
    "en".to_string()
}

pub fn protect_secret(plain: &str) -> String {
    if plain.is_empty() || plain.starts_with("dpapi:") || plain.starts_with("obf:") {
        return plain.to_string();
    }
    #[cfg(target_os = "windows")]
    {
        use base64::Engine;
        use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CRYPT_INTEGER_BLOB};
        let input = plain.as_bytes();
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: input.len() as u32,
            pbData: input.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(&in_blob, std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null(), 0, &mut out_blob)
        };
        if ok != 0 && !out_blob.pbData.is_null() {
            let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
            let b64 = base64::engine::general_purpose::STANDARD.encode(slice);
            unsafe {
                windows_sys::Win32::Foundation::LocalFree(out_blob.pbData as _);
            }
            return format!("dpapi:{b64}");
        }
    }
    use base64::Engine;
    let key = b"STORM_PS4_PKG_SENDER_LOCAL_KEY_V2";
    let xored: Vec<u8> = plain.bytes().enumerate().map(|(i, b)| b ^ key[i % key.len()]).collect();
    format!("obf:{}", base64::engine::general_purpose::STANDARD.encode(xored))
}

pub fn unprotect_secret(stored: &str) -> String {
    if stored.is_empty() {
        return String::new();
    }
    if let Some(b64) = stored.strip_prefix("dpapi:") {
        #[cfg(not(target_os = "windows"))]
        let _ = b64;
        #[cfg(target_os = "windows")]
        {
            use base64::Engine;
            use windows_sys::Win32::Security::Cryptography::{CryptUnprotectData, CRYPT_INTEGER_BLOB};
            if let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(b64) {
                let in_blob = CRYPT_INTEGER_BLOB {
                    cbData: raw.len() as u32,
                    pbData: raw.as_ptr() as *mut u8,
                };
                let mut out_blob = CRYPT_INTEGER_BLOB {
                    cbData: 0,
                    pbData: std::ptr::null_mut(),
                };
                let ok = unsafe {
                    CryptUnprotectData(&in_blob, std::ptr::null_mut(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null(), 0, &mut out_blob)
                };
                if ok != 0 && !out_blob.pbData.is_null() {
                    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
                    let s = String::from_utf8_lossy(slice).into_owned();
                    unsafe {
                        windows_sys::Win32::Foundation::LocalFree(out_blob.pbData as _);
                    }
                    return s;
                }
            }
        }
        return String::new();
    }
    if let Some(b64) = stored.strip_prefix("obf:") {
        use base64::Engine;
        let key = b"STORM_PS4_PKG_SENDER_LOCAL_KEY_V2";
        if let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(b64) {
            let dec: Vec<u8> = raw.iter().enumerate().map(|(i, b)| b ^ key[i % key.len()]).collect();
            return String::from_utf8_lossy(&dec).into_owned();
        }
    }
    stored.to_string()
}

pub fn normalize_setting_lang(raw: &str) -> String {
    if raw.trim().eq_ignore_ascii_case("auto") {
        return "auto".to_string();
    }
    normalize_os_lang(raw)
}

pub fn resolve_effective_lang(raw: &str) -> String {
    if raw.trim().is_empty() || raw.trim().eq_ignore_ascii_case("auto") {
        detect_os_language()
    } else {
        normalize_os_lang(raw)
    }
}

pub fn load_settings(paths: &StoragePaths, fallback_lang: Option<&str>) -> AppSettings {
    for cand in [&paths.settings_file, &paths.settings_bak] {
        if let Ok(txt) = fs::read_to_string(cand) {
            let clean = txt.trim_start_matches('\u{feff}');
            if let Ok(mut s) = serde_json::from_str::<AppSettings>(clean) {
                let prev_ver = s.version.clone();
                s.version = crate::models::APP_VERSION.to_string();
                s.language = normalize_setting_lang(&s.language);
                let is_legacy_ver = prev_ver.is_empty()
                    || prev_ver.starts_with("1.")
                    || prev_ver.starts_with("2.0")
                    || prev_ver.starts_with("2.1")
                    || prev_ver.starts_with("2.2");
                if s.font.trim().is_empty()
                    || (is_legacy_ver
                        && (s.font.eq_ignore_ascii_case("Inter")
                            || s.font.eq_ignore_ascii_case("Inter Variable")))
                {
                    s.font = "Century Gothic".to_string();
                }
                if s.download_dir.is_empty() {
                    s.download_dir = paths.downloads_dir.to_string_lossy().to_string();
                }
                if s.extract_dir.is_empty() {
                    s.extract_dir = paths.extracted_dir.to_string_lossy().to_string();
                }
                if s.save_backup_dir.is_empty() {
                    s.save_backup_dir = paths.saves_dir.to_string_lossy().to_string();
                }
                return s;
            }
        }
    }
    let _ = fallback_lang;
    AppSettings::default_with(
        "auto",
        paths.downloads_dir.to_string_lossy().to_string(),
        paths.extracted_dir.to_string_lossy().to_string(),
        paths.saves_dir.to_string_lossy().to_string(),
    )
}

pub fn save_settings(paths: &StoragePaths, settings: &AppSettings) -> Result<()> {
    let data = serde_json::to_vec_pretty(settings)?;
    atomic_write(&paths.settings_file, &data)?;
    let _ = atomic_write(&paths.settings_bak, &data);
    Ok(())
}

pub fn append_log(paths: &StoragePaths, level: &str, msg: &str) {
    use std::io::Write;
    let file = paths.logs_dir.join("storm_ps4_sender.log");
    let ts = chrono::Local::now().format("%d.%m.%Y %H:%M:%S");
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(f, "[{ts}] [{level}] {msg}");
    }
}

pub fn find_tool_exe(name: &str) -> Option<PathBuf> {
    let mut bases = Vec::new();
    if let Ok(override_dir) = std::env::var("STORM_TOOLS_DIR") {
        if !override_dir.trim().is_empty() {
            bases.push(PathBuf::from(override_dir.trim()));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            bases.push(d.join("tools"));
            if let Some(p1) = d.parent() {
                if let Some(p2) = p1.parent() {
                    bases.push(p2.join("tools"));
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        bases.push(cwd.join("tools"));
    }
    for b in bases {
        let c = b.join(name);
        if c.is_file() {
            return Some(c);
        }
    }
    None
}
