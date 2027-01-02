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
        // Fallback if MoveFileExW fails on cross-volume or odd filesystem:
        // rename existing target to .bak first so target is never removed irreversibly.
        let mut bak_opt: Option<PathBuf> = None;
        if path.exists() {
            let mut bak_os = path.as_os_str().to_os_string();
            bak_os.push(format!(".bak.{}", rand::random::<u32>()));
            let bak = PathBuf::from(bak_os);
            if let Err(err) = fs::rename(path, &bak) {
                let _ = fs::remove_file(&tmp);
                return Err(err.into());
            }
            bak_opt = Some(bak);
        }
        if let Err(err) = fs::rename(&tmp, path) {
            if let Some(ref bak) = bak_opt {
                let _ = fs::rename(bak, path);
            }
            let _ = fs::remove_file(&tmp);
            return Err(err.into());
        }
        if let Some(bak) = bak_opt {
            let _ = fs::remove_file(bak);
        }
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
    if let Some(ov) = ANDROID_OS_LANG.get() {
        if !ov.trim().is_empty() {
            return normalize_os_lang(ov);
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

static ANDROID_OS_LANG: std::sync::OnceLock<String> = std::sync::OnceLock::new();
static ANDROID_KEY_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

pub fn set_android_os_language(lang: &str) {
    if !lang.trim().is_empty() {
        let _ = ANDROID_OS_LANG.set(normalize_os_lang(lang));
    }
}

pub fn init_secret_key_dir(dir: &Path) {
    let _ = ANDROID_KEY_DIR.set(dir.to_path_buf());
}

fn load_or_create_local_secret_key() -> [u8; 32] {
    let key_path = ANDROID_KEY_DIR
        .get()
        .cloned()
        .unwrap_or_else(std::env::temp_dir)
        .join(".storm_secret.key");
    if let Ok(bytes) = fs::read(&key_path) {
        if bytes.len() == 32 {
            let mut k = [0u8; 32];
            k.copy_from_slice(&bytes);
            return k;
        }
    }
    let mut k = [0u8; 32];
    for chunk in k.chunks_mut(8) {
        chunk.copy_from_slice(&rand::random::<u64>().to_le_bytes());
    }
    if let Some(parent) = key_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&key_path, k);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600));
    }
    k
}

fn sha256_ctr_xor(key: &[u8; 32], nonce: &[u8; 16], data: &[u8]) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    let mut out = Vec::with_capacity(data.len());
    for (blk_idx, chunk) in data.chunks(32).enumerate() {
        let mut h = Sha256::new();
        h.update(key);
        h.update(nonce);
        h.update((blk_idx as u32).to_le_bytes());
        let mask = h.finalize();
        for (i, b) in chunk.iter().enumerate() {
            out.push(b ^ mask[i]);
        }
    }
    out
}

fn secret_mac(key: &[u8; 32], nonce: &[u8; 16], ct: &[u8]) -> [u8; 16] {
    use sha2::{Digest, Sha256};
    let mut inner = Sha256::new();
    inner.update(b"STORM_ENC2_MAC_V1");
    inner.update(key);
    inner.update(nonce);
    inner.update(ct);
    let d1 = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(key);
    outer.update(d1);
    let d2 = outer.finalize();
    let mut tag = [0u8; 16];
    tag.copy_from_slice(&d2[..16]);
    tag
}

pub fn protect_secret(plain: &str) -> String {
    if plain.is_empty() || plain.starts_with("dpapi:") || plain.starts_with("enc2:") || plain.starts_with("obf:") {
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
    let key = load_or_create_local_secret_key();
    let mut nonce = [0u8; 16];
    nonce[..8].copy_from_slice(&rand::random::<u64>().to_le_bytes());
    nonce[8..].copy_from_slice(&rand::random::<u64>().to_le_bytes());
    let ct = sha256_ctr_xor(&key, &nonce, plain.as_bytes());
    let tag = secret_mac(&key, &nonce, &ct);
    let mut packed = Vec::with_capacity(16 + 16 + ct.len());
    packed.extend_from_slice(&nonce);
    packed.extend_from_slice(&tag);
    packed.extend_from_slice(&ct);
    format!("enc2:{}", base64::engine::general_purpose::STANDARD.encode(packed))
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
    if let Some(b64) = stored.strip_prefix("enc2:") {
        use base64::Engine;
        if let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(b64) {
            if raw.len() >= 32 {
                let mut nonce = [0u8; 16];
                nonce.copy_from_slice(&raw[..16]);
                let stored_tag = &raw[16..32];
                let ct = &raw[32..];
                let key = load_or_create_local_secret_key();
                let exp_tag = secret_mac(&key, &nonce, ct);
                let mut diff = 0u8;
                for i in 0..16 {
                    diff |= stored_tag[i] ^ exp_tag[i];
                }
                if diff == 0 {
                    let pt = sha256_ctr_xor(&key, &nonce, ct);
                    return String::from_utf8_lossy(&pt).into_owned();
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

pub fn normalize_theme_id(raw: &str) -> String {
    let mut k = raw.trim().to_ascii_lowercase();
    if let Some(rest) = k.strip_prefix("storm ") {
        k = rest.to_string();
    } else if let Some(rest) = k.strip_prefix("storm-") {
        k = rest.to_string();
    } else if let Some(rest) = k.strip_prefix("storm_") {
        k = rest.to_string();
    }
    let k = k.replace([' ', '-'], "_");
    match k.as_str() {
        "day" | "t01" => "day".to_string(),
        "night" | "t02" => "night".to_string(),
        "midnight" | "t03" => "midnight".to_string(),
        "dream" | "t04" => "dream".to_string(),
        "elements" | "elemental" | "t05" => "elements".to_string(),
        "gothic" | "t06" => "gothic".to_string(),
        "energy" | "t07" => "energy".to_string(),
        "blade" | "dark" | "t08" => "blade".to_string(),
        "electro" | "storm" | "matrix" | "t09" => "electro".to_string(),
        "fantasy" | "t10" => "fantasy".to_string(),
        "cyberpunk_2077" | "cyberpunk" | "t11" => "cyberpunk_2077".to_string(),
        "warhammer_40k" | "warhammer" | "warhammer40k" | "t12" => "warhammer_40k".to_string(),
        "city" | "t13" => "city".to_string(),
        _ => "midnight".to_string(),
    }
}

pub fn is_light_theme(theme: &str) -> bool {
    matches!(normalize_theme_id(theme).as_str(), "day" | "dream" | "elements" | "city")
}

/// Exact `--bg` RGBA color for each canonical STORM PRISM theme (`STORM MIDNIGHT` default).
pub fn theme_bg_rgba(theme: &str) -> (u8, u8, u8, u8) {
    match normalize_theme_id(theme).as_str() {
        "day" => (248, 250, 253, 255),
        "night" => (6, 7, 10, 255),
        "dream" => (228, 210, 252, 255),
        "elements" => (239, 237, 228, 255),
        "gothic" => (16, 11, 20, 255),
        "energy" => (9, 18, 30, 255),
        "blade" => (15, 18, 22, 255),
        "electro" => (6, 21, 34, 255),
        "fantasy" => (19, 14, 36, 255),
        "cyberpunk_2077" => (8, 7, 12, 255),
        "warhammer_40k" => (11, 9, 8, 255),
        "city" => (185, 195, 209, 255),
        _ => (10, 9, 28, 255), // midnight (DEF-038 default)
    }
}

/// Law 80 / DEF-030: Secondary window bounds strictly 90% width x 90% height centered on parent window.
pub fn proportional_child_window_bounds(parent_x: i32, parent_y: i32, parent_w: i32, parent_h: i32) -> (i32, i32, i32, i32) {
    let pw = parent_w.max(480);
    let ph = parent_h.max(360);
    let child_w = ((pw as f64) * 0.90).round().max(480.0).min(pw as f64) as i32;
    let child_h = ((ph as f64) * 0.90).round().max(360.0).min(ph as f64) as i32;
    let child_x = parent_x + (pw - child_w) / 2;
    let child_y = parent_y + (ph - child_h) / 2;
    (child_x, child_y, child_w, child_h)
}

pub fn normalize_nav_structure(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "s1" | "s2" | "s3" | "s4" | "s5" => raw.trim().to_ascii_lowercase(),
        _ => "s1".to_string(),
    }
}

pub fn normalize_icon_pack(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "sculpted_toy_hd"
        | "ultra_gloss_3d"
        | "jewel_enamel_chrome"
        | "hyper_vector_25d"
        | "studio_cel_vivid"
        | "anodized_neon_precision"
        | "crisp_optical_glass"
        | "vivid_porcelain_3d"
        | "premium_ink_vivid"
        | "luxe_electro_3d" => raw.trim().to_ascii_lowercase(),
        _ => "sculpted_toy_hd".to_string(),
    }
}

pub fn normalize_layout_view(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "flagship" | "compact" | "minimal" | "cybergrid" => raw.trim().to_ascii_lowercase(),
        _ => "flagship".to_string(),
    }
}

pub fn normalize_accent_hex(raw: &str) -> String {
    let k = raw.trim().to_ascii_uppercase();
    if k == "#00FF66" {
        return "#10B981".to_string();
    }
    const CANON: &[&str] = &[
        "#8B5CF6", "#06B6D4", "#3B82F6", "#6366F1", "#14B8A6", "#10B981", "#84CC16",
        "#F59E0B", "#F97316", "#EF4444", "#F43F5E", "#EC4899", "#E2E8F0",
    ];
    if CANON.contains(&k.as_str()) { k } else { "#8B5CF6".to_string() }
}

pub fn ecosystem_profile_path(paths: &StoragePaths) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(ad) = std::env::var("APPDATA") {
            if !ad.trim().is_empty() {
                return PathBuf::from(ad).join("STORM").join("ecosystem_profile.json");
            }
        }
    }
    paths
        .root_dir
        .parent()
        .map(|p| p.join("STORM").join("ecosystem_profile.json"))
        .unwrap_or_else(|| paths.root_dir.join("ecosystem_profile.json"))
}

fn ecosystem_change_source_is_non_user(obj: &serde_json::Map<String, serde_json::Value>) -> bool {
    let Some(cs) = obj.get("change_source").and_then(|x| x.as_str()).map(str::trim) else {
        return false;
    };
    !cs.is_empty() && !cs.eq_ignore_ascii_case("user_appearance")
}

pub fn apply_ecosystem_value(obj: &serde_json::Map<String, serde_json::Value>, s: &mut AppSettings) -> bool {
    if ecosystem_change_source_is_non_user(obj) {
        return false;
    }
    let mut changed = false;
    if let Some(th) = obj.get("theme").and_then(|x| x.as_str()) {
        if !th.trim().is_empty() {
            let norm = normalize_theme_id(th);
            if s.theme != norm { s.theme = norm; changed = true; }
        }
    }
    if let Some(acc) = obj.get("accent").and_then(|x| x.as_str()) {
        if !acc.trim().is_empty() {
            let norm = normalize_accent_hex(acc);
            if s.accent != norm { s.accent = norm; changed = true; }
        }
    }
    if let Some(f) = obj.get("font").and_then(|x| x.as_str()) {
        let trimmed = f.trim();
        if !trimmed.is_empty() && s.font != trimmed {
            s.font = trimmed.to_string();
            changed = true;
        }
    }
    if let Some(lang) = obj.get("language").and_then(|x| x.as_str()) {
        if !lang.trim().is_empty() {
            let norm = normalize_setting_lang(lang);
            if s.language != norm { s.language = norm; changed = true; }
        }
    }
    if let Some(sc) = obj
        .get("uiScale")
        .or_else(|| obj.get("ui_scale"))
        .or_else(|| obj.get("scale"))
        .and_then(|x| {
            x.as_u64().or_else(|| {
                x.as_f64().map(|f| if f <= 3.0 { (f * 100.0).round() as u64 } else { f.round() as u64 })
            })
        })
    {
        let clamped = (sc as u32).clamp(75, 200);
        if s.ui_scale != clamped { s.ui_scale = clamped; changed = true; }
    }
    if let Some(sm) = obj.get("uiScaleMode").and_then(|x| x.as_str()) {
        let mode = if sm == "manual" { "manual".to_string() } else { "auto".to_string() };
        if s.ui_scale_mode != mode { s.ui_scale_mode = mode; changed = true; }
    }
    if let Some(ns) = obj.get("nav_structure").and_then(|x| x.as_str()) {
        let norm = normalize_nav_structure(ns);
        if s.nav_structure != norm { s.nav_structure = norm; changed = true; }
    }
    if let Some(ip) = obj.get("icon_pack").and_then(|x| x.as_str()) {
        let norm = normalize_icon_pack(ip);
        if s.icon_pack != norm { s.icon_pack = norm; changed = true; }
    }
    if let Some(lv) = obj.get("layout_view").and_then(|x| x.as_str()) {
        let norm = normalize_layout_view(lv);
        if s.layout_view != norm { s.layout_view = norm; changed = true; }
    }
    if let Some(ion) = obj.get("icon_only_nav").and_then(|x| x.as_bool()) {
        if s.icon_only_nav != ion { s.icon_only_nav = ion; changed = true; }
    }
    if let Some(rm) = obj.get("reduced_motion").and_then(|x| x.as_bool()) {
        if s.reduced_motion != rm { s.reduced_motion = rm; changed = true; }
    }
    if let Some(gb) = obj
        .get("glass_blur")
        .or_else(|| obj.get("glassBlur"))
        .and_then(|x| {
            x.as_u64()
                .or_else(|| x.as_i64().map(|n| n.max(0) as u64))
                .or_else(|| x.as_f64().map(|f| f.round().max(0.0) as u64))
        })
    {
        let clamped = gb.min(28) as u8;
        if s.glass_blur != clamped { s.glass_blur = clamped; changed = true; }
    }
    if let Some(ge) = obj
        .get("glass_enabled")
        .or_else(|| obj.get("glassEnabled"))
        .and_then(|x| x.as_bool())
    {
        if s.glass_enabled != ge { s.glass_enabled = ge; changed = true; }
    }
    if let Some(dg) = obj
        .get("dot_grid_enabled")
        .or_else(|| obj.get("dotGridEnabled"))
        .and_then(|x| x.as_bool())
    {
        if s.dot_grid_enabled != dg { s.dot_grid_enabled = dg; changed = true; }
    }
    changed
}

pub fn apply_ecosystem_profile(paths: &StoragePaths, s: &mut AppSettings) {
    if !s.ecosystem_sync {
        return;
    }
    let p = ecosystem_profile_path(paths);
    let Ok(txt) = fs::read_to_string(&p) else { return; };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(txt.trim_start_matches('\u{feff}')) else { return; };
    let Some(obj) = val.as_object() else { return; };
    let _ = apply_ecosystem_value(obj, s);
}

/// DEF-013: Write `%AppData%\STORM\ecosystem_profile.json` ONLY on explicit user appearance changes,
/// stamped with `change_source = "user_appearance"` and monotonic `appearance_rev`.
pub fn sync_ecosystem_profile_user_appearance(paths: &StoragePaths, s: &AppSettings) {
    if !s.ecosystem_sync {
        return;
    }
    let p = ecosystem_profile_path(paths);
    let mut map: serde_json::Map<String, serde_json::Value> = fs::read_to_string(&p)
        .ok()
        .and_then(|txt| serde_json::from_str::<serde_json::Value>(txt.trim_start_matches('\u{feff}')).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    let prev_rev = map.get("appearance_rev").and_then(|v| v.as_u64()).unwrap_or(0);
    let now_iso = chrono::Utc::now().to_rfc3339();
    let scale_f = (s.ui_scale.clamp(75, 200) as f64) / 100.0;
    let glass_blur = s.glass_blur.min(28);
    map.insert("schema".into(), serde_json::Value::String("storm.ecosystem.profile/1".into()));
    map.insert("design_system".into(), serde_json::Value::String("STORM PRISM".into()));
    map.insert("design_system_version".into(), serde_json::Value::String("5.0.0".into()));
    map.insert("designSystem".into(), serde_json::Value::String("STORM PRISM".into()));
    map.insert("theme".into(), serde_json::Value::String(normalize_theme_id(&s.theme)));
    map.insert("accent".into(), serde_json::Value::String(normalize_accent_hex(&s.accent)));
    map.insert("font".into(), serde_json::Value::String(s.font.clone()));
    map.insert("language".into(), serde_json::Value::String(normalize_setting_lang(&s.language)));
    map.insert("uiScale".into(), serde_json::Value::from(s.ui_scale.clamp(75, 200)));
    map.insert("ui_scale".into(), serde_json::Value::from(scale_f));
    map.insert("scale".into(), serde_json::Value::from(scale_f));
    map.insert("uiScaleMode".into(), serde_json::Value::String(s.ui_scale_mode.clone()));
    map.insert("reduced_motion".into(), serde_json::Value::from(s.reduced_motion));
    map.insert("glass_blur".into(), serde_json::Value::from(glass_blur));
    map.insert("glassBlur".into(), serde_json::Value::from(glass_blur));
    map.insert("glass_enabled".into(), serde_json::Value::from(s.glass_enabled));
    map.insert("glassEnabled".into(), serde_json::Value::from(s.glass_enabled));
    map.insert("dot_grid_enabled".into(), serde_json::Value::from(s.dot_grid_enabled));
    map.insert("dotGridEnabled".into(), serde_json::Value::from(s.dot_grid_enabled));
    map.insert("nav_structure".into(), serde_json::Value::String(normalize_nav_structure(&s.nav_structure)));
    map.insert("icon_pack".into(), serde_json::Value::String(normalize_icon_pack(&s.icon_pack)));
    map.insert("layout_view".into(), serde_json::Value::String(normalize_layout_view(&s.layout_view)));
    map.insert("icon_only_nav".into(), serde_json::Value::from(s.icon_only_nav));
    map.insert("change_source".into(), serde_json::Value::String("user_appearance".into()));
    map.insert("appearance_rev".into(), serde_json::Value::from(prev_rev.saturating_add(1)));
    map.insert("appearance_changed_at".into(), serde_json::Value::String(now_iso.clone()));
    map.insert("source_app".into(), serde_json::Value::String("STORM_PS4_PKG_SENDER".into()));
    map.insert("updated_by".into(), serde_json::Value::String(crate::models::APP_NAME.into()));
    map.insert("updatedBy".into(), serde_json::Value::String(crate::models::APP_NAME.into()));
    map.insert("updated_at".into(), serde_json::Value::String(now_iso));
    if let Ok(bytes) = serde_json::to_vec_pretty(&serde_json::Value::Object(map)) {
        let _ = atomic_write(&p, &bytes);
    }
}

#[cfg(target_os = "windows")]
fn is_other_storm_app_foreground() -> bool {
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> *mut std::ffi::c_void;
        fn GetWindowThreadProcessId(hwnd: *mut std::ffi::c_void, lpdw_process_id: *mut u32) -> u32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32) -> *mut std::ffi::c_void;
        fn QueryFullProcessImageNameW(
            h_process: *mut std::ffi::c_void,
            dw_flags: u32,
            lp_exe_name: *mut u16,
            lpdw_size: *mut u32,
        ) -> i32;
        fn CloseHandle(h_object: *mut std::ffi::c_void) -> i32;
    }
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return false;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == std::process::id() {
            return false;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok == 0 || len == 0 {
            return false;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        let fname = Path::new(&full)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_uppercase();
        fname.starts_with("STORM")
            && !fname.contains("PS4 PKG SENDER")
            && !fname.contains("PS4_PKG_SENDER")
    }
}

#[cfg(not(target_os = "windows"))]
fn is_other_storm_app_foreground() -> bool {
    false
}

/// DEF-013 live watcher for `%AppData%\STORM\ecosystem_profile.json`.
#[derive(Default)]
pub struct ProfileWatcherState {
    initialized: bool,
    last_mtime: Option<std::time::SystemTime>,
    last_len: u64,
    last_hash: [u8; 32],
    last_appearance_rev: u64,
}

impl ProfileWatcherState {
    pub fn seed(&mut self, path: &Path) {
        use sha2::{Digest, Sha256};
        self.initialized = true;
        if let Ok(meta) = fs::metadata(path) {
            self.last_mtime = meta.modified().ok();
            self.last_len = meta.len();
            if let Ok(bytes) = fs::read(path) {
                self.last_hash = Sha256::digest(&bytes).into();
                if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                    if let Some(rev) = val.get("appearance_rev").and_then(|v| v.as_u64()) {
                        self.last_appearance_rev = rev;
                    }
                }
            }
        }
    }

    pub fn check_external_change(&mut self, path: &Path) -> Option<serde_json::Map<String, serde_json::Value>> {
        self.check_external_change_with_fg(path, is_other_storm_app_foreground)
    }

    pub fn check_external_change_with_fg<F>(
        &mut self,
        path: &Path,
        other_storm_fg: F,
    ) -> Option<serde_json::Map<String, serde_json::Value>>
    where
        F: FnOnce() -> bool,
    {
        use sha2::{Digest, Sha256};
        if !self.initialized {
            self.seed(path);
            return None;
        }
        let meta = fs::metadata(path).ok()?;
        let mtime = meta.modified().ok();
        let len = meta.len();
        if mtime == self.last_mtime && len == self.last_len && self.last_hash != [0u8; 32] {
            return None;
        }
        let bytes = fs::read(path).ok()?;
        let hash: [u8; 32] = Sha256::digest(&bytes).into();
        self.last_mtime = mtime;
        self.last_len = len;
        if hash == self.last_hash {
            return None;
        }
        self.last_hash = hash;

        let txt = std::str::from_utf8(&bytes).ok()?.trim_start_matches('\u{feff}');
        let obj = serde_json::from_str::<serde_json::Value>(txt).ok()?.as_object()?.clone();
        let updater = obj
            .get("updated_by")
            .or_else(|| obj.get("updatedBy"))
            .or_else(|| obj.get("source_app"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if updater.eq_ignore_ascii_case(crate::models::APP_NAME)
            || updater.eq_ignore_ascii_case("STORM_PS4_PKG_SENDER")
        {
            if let Some(rev) = obj.get("appearance_rev").and_then(|v| v.as_u64()) {
                self.last_appearance_rev = self.last_appearance_rev.max(rev);
            }
            return None;
        }
        if ecosystem_change_source_is_non_user(&obj) {
            return None;
        }
        let is_explicit_user = obj
            .get("change_source")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().eq_ignore_ascii_case("user_appearance"))
            .unwrap_or(false);
        if is_explicit_user {
            if let Some(rev) = obj.get("appearance_rev").and_then(|v| v.as_u64()) {
                if rev <= self.last_appearance_rev && self.last_appearance_rev > 0 {
                    return None;
                }
                self.last_appearance_rev = rev;
            }
            return Some(obj);
        }
        if other_storm_fg() {
            return Some(obj);
        }
        None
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
                s.theme = normalize_theme_id(&s.theme);
                s.accent = normalize_accent_hex(&s.accent);
                s.icon_pack = normalize_icon_pack(&s.icon_pack);
                s.nav_structure = normalize_nav_structure(&s.nav_structure);
                s.layout_view = normalize_layout_view(&s.layout_view);
                s.glass_blur = s.glass_blur.min(28);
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
                apply_ecosystem_profile(paths, &mut s);
                return s;
            }
        }
    }
    let _ = fallback_lang;
    let mut s = AppSettings::default_with(
        "auto",
        paths.downloads_dir.to_string_lossy().to_string(),
        paths.extracted_dir.to_string_lossy().to_string(),
        paths.saves_dir.to_string_lossy().to_string(),
    );
    apply_ecosystem_profile(paths, &mut s);
    s
}

pub fn save_settings(paths: &StoragePaths, settings: &AppSettings) -> Result<()> {
    let data = serde_json::to_vec_pretty(settings)?;
    atomic_write(&paths.settings_file, &data)?;
    let _ = atomic_write(&paths.settings_bak, &data);
    Ok(())
}

pub fn append_log(paths: &StoragePaths, level: &str, msg: &str) {
    use std::io::Write;
    const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;
    let file = paths.logs_dir.join("storm_ps4_sender.log");
    if let Ok(meta) = fs::metadata(&file) {
        if meta.len() > MAX_LOG_BYTES {
            let rotated = paths.logs_dir.join("storm_ps4_sender.log.1");
            let _ = fs::remove_file(&rotated);
            let _ = fs::rename(&file, &rotated);
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_test_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "storm_storage_test_{tag}_{}_{}",
            std::process::id(),
            rand::random::<u32>()
        ));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn storm_monolith_appearance_sync_and_apply() {
        let root = temp_test_dir("monolith");
        let app_root = root.join("STORM PS4 PKG SENDER");
        let paths = StoragePaths::resolve(Some(&app_root));

        let mut s = AppSettings::default();
        assert_eq!(s.glass_blur, 18);
        assert!(s.glass_enabled);
        assert!(s.dot_grid_enabled);

        s.glass_blur = 24;
        s.glass_enabled = false;
        s.dot_grid_enabled = false;
        sync_ecosystem_profile_user_appearance(&paths, &s);

        let prof_path = ecosystem_profile_path(&paths);
        let raw = fs::read_to_string(&prof_path).expect("read synced profile");
        let val: serde_json::Value = serde_json::from_str(&raw).expect("parse profile json");
        let obj = val.as_object().expect("profile object");

        assert_eq!(obj.get("design_system").and_then(|v| v.as_str()), Some("STORM PRISM"));
        assert_eq!(obj.get("design_system_version").and_then(|v| v.as_str()), Some("5.0.0"));
        assert_eq!(obj.get("designSystem").and_then(|v| v.as_str()), Some("STORM PRISM"));
        assert_eq!(obj.get("glass_blur").and_then(|v| v.as_u64()), Some(24));
        assert_eq!(obj.get("glassBlur").and_then(|v| v.as_u64()), Some(24));
        assert_eq!(obj.get("glass_enabled").and_then(|v| v.as_bool()), Some(false));
        assert_eq!(obj.get("glassEnabled").and_then(|v| v.as_bool()), Some(false));
        assert_eq!(obj.get("dot_grid_enabled").and_then(|v| v.as_bool()), Some(false));
        assert_eq!(obj.get("dotGridEnabled").and_then(|v| v.as_bool()), Some(false));

        let mut target = AppSettings::default();
        assert!(apply_ecosystem_value(obj, &mut target));
        assert_eq!(target.glass_blur, 24);
        assert!(!target.glass_enabled);
        assert!(!target.dot_grid_enabled);

        // Verify clamping 0..=28 in apply_ecosystem_value
        let mut clamp_map = serde_json::Map::new();
        clamp_map.insert("glassBlur".into(), serde_json::Value::from(99));
        assert!(apply_ecosystem_value(&clamp_map, &mut target));
        assert_eq!(target.glass_blur, 28);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn atomic_write_overwrites_safely() {
        let root = temp_test_dir("atomic");
        let target = root.join("sample.json");
        atomic_write(&target, b"first").expect("initial write");
        atomic_write(&target, b"second").expect("overwrite");
        assert_eq!(fs::read(&target).expect("read target"), b"second");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn append_log_rotates_over_5mb() {
        let root = temp_test_dir("logrot");
        let paths = StoragePaths::resolve(Some(&root));
        let log_file = paths.logs_dir.join("storm_ps4_sender.log");
        let rotated = paths.logs_dir.join("storm_ps4_sender.log.1");

        let big = vec![b'x'; 5 * 1024 * 1024 + 128];
        fs::write(&log_file, &big).expect("seed >5MB log");

        append_log(&paths, "INFO", "rotated entry");
        assert!(rotated.is_file(), "expected rotated .log.1 file");
        let cur = fs::read_to_string(&log_file).expect("read new log");
        assert!(cur.contains("rotated entry"));
        assert!(cur.len() < 1024);

        let _ = fs::remove_dir_all(&root);
    }
}
