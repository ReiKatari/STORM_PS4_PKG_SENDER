//! Silent background auto-updater reading current version dynamically from Cargo metadata,
//! supporting both GitHub and STORM GAMES WORLD mirrors with strict normalized semver comparison.
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{anyhow, Result};
use futures_util::StreamExt;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::models::{APP_VERSION, GITHUB_REPO, UpdateInfo};

pub const SGW_RELEASES_API: &str =
    "https://stormgamesworld.ru/api/programs/releases?repo=STORM_PS4_PKG_SENDER&latest=1";
pub const SGW_REPO_PAGE: &str =
    "https://stormgamesworld.ru/programs?repo=STORM_PS4_PKG_SENDER";

fn clean_ver(s: &str) -> &str {
    s.trim().trim_start_matches(['v', 'V'])
}

/// Normalize versions to 3 components (Major.Minor.Build) plus pre-release flag and compare strictly.
pub fn compare_versions(a: &str, b: &str) -> i32 {
    let parse_ver = |s: &str| -> ([u32; 3], bool) {
        let cleaned = clean_ver(s);
        let (core, pre) = match cleaned.split_once('-') {
            Some((c, p)) => (c, !p.is_empty()),
            None => (cleaned, false),
        };
        let parts: Vec<u32> = core
            .split('.')
            .filter_map(|x| {
                let digits: String = x.chars().take_while(|c| c.is_ascii_digit()).collect();
                digits.parse().ok()
            })
            .collect();
        (
            [
                parts.first().copied().unwrap_or(0),
                parts.get(1).copied().unwrap_or(0),
                parts.get(2).copied().unwrap_or(0),
            ],
            pre,
        )
    };
    let (pa, pre_a) = parse_ver(a);
    let (pb, pre_b) = parse_ver(b);
    for i in 0..3 {
        if pa[i] != pb[i] {
            return if pa[i] > pb[i] { 1 } else { -1 };
        }
    }
    match (pre_a, pre_b) {
        (true, false) => -1,
        (false, true) => 1,
        _ => 0,
    }
}

fn format_iso_date(iso: &str) -> String {
    let s = iso.trim();
    if s.len() >= 10
        && s.is_char_boundary(4)
        && s.is_char_boundary(5)
        && s.is_char_boundary(7)
        && s.is_char_boundary(8)
        && s.is_char_boundary(10)
        && s.as_bytes()[4] == b'-'
        && s.as_bytes()[7] == b'-'
    {
        return format!("{}.{}.{}", &s[8..10], &s[5..7], &s[0..4]);
    }
    s.to_string()
}

fn parse_release_value(val: &Value, is_android: bool, mirror: &str) -> Option<UpdateInfo> {
    let obj = if let Some(arr) = val.get("releases").and_then(|v| v.as_array()) {
        arr.first()?
    } else if val.is_array() {
        val.as_array()?.first()?
    } else {
        val
    };

    let tag = obj
        .get("tag_name")
        .or_else(|| obj.get("version"))
        .and_then(|v| v.as_str())?;
    let latest_version = clean_ver(tag).to_string();
    if latest_version.is_empty() {
        return None;
    }

    let notes = obj
        .get("body")
        .or_else(|| obj.get("notes"))
        .or_else(|| obj.get("release_notes"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let published_at = format_iso_date(
        obj.get("published_at")
            .or_else(|| obj.get("created_at"))
            .and_then(|v| v.as_str())
            .unwrap_or(""),
    );

    let default_html = if mirror == "sgw" {
        SGW_REPO_PAGE.to_string()
    } else {
        format!("https://github.com/{GITHUB_REPO}/releases")
    };
    let html_url = obj
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or(&default_html)
        .to_string();

    let mut download_url = String::new();
    let mut asset_name = String::new();
    let mut size_bytes = 0u64;
    let mut sha256: Option<String> = None;

    if let Some(assets) = obj.get("assets").or_else(|| obj.get("files")).and_then(|v| v.as_array()) {
        for a in assets {
            let name = a.get("name").or_else(|| a.get("filename")).and_then(|v| v.as_str()).unwrap_or("");
            let dl = a
                .get("browser_download_url")
                .or_else(|| a.get("download_url"))
                .or_else(|| a.get("url"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let low = name.to_ascii_lowercase();
            let want = if is_android { low.ends_with(".apk") } else { low.ends_with("_setup.exe") };
            if want && !dl.is_empty() {
                asset_name = name.to_string();
                download_url = if dl.starts_with('/') && mirror == "sgw" {
                    format!("https://stormgamesworld.ru{dl}")
                } else {
                    dl.to_string()
                };
                size_bytes = a.get("size").or_else(|| a.get("size_bytes")).and_then(|v| v.as_u64()).unwrap_or(0);
                if let Some(d) = a.get("digest").or_else(|| a.get("sha256")).and_then(|v| v.as_str()) {
                    let clean_d = d.trim().strip_prefix("sha256:").unwrap_or(d.trim()).to_ascii_lowercase();
                    if clean_d.len() == 64 && clean_d.chars().all(|c| c.is_ascii_hexdigit()) {
                        sha256 = Some(clean_d);
                    }
                }
                break;
            }
        }
    }

    let has_update = compare_versions(&latest_version, APP_VERSION) > 0 && !download_url.is_empty();
    Some(UpdateInfo {
        current_version: APP_VERSION.to_string(),
        latest_version,
        has_update,
        download_url,
        asset_name,
        release_notes: notes,
        html_url,
        mirror: mirror.to_string(),
        size_bytes,
        published_at,
        sha256,
    })
}

pub async fn check_for_updates(is_android: bool, preferred_mirror: &str) -> UpdateInfo {
    let fallback = UpdateInfo {
        current_version: APP_VERSION.to_string(),
        latest_version: APP_VERSION.to_string(),
        has_update: false,
        download_url: String::new(),
        asset_name: String::new(),
        release_notes: String::new(),
        html_url: format!("https://github.com/{GITHUB_REPO}/releases"),
        mirror: preferred_mirror.to_string(),
        size_bytes: 0,
        published_at: String::new(),
        sha256: None,
    };

    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(7))
        .user_agent(format!("STORM-PS4-PKG-SENDER/{APP_VERSION}"))
        .build()
    else {
        return fallback;
    };

    let order = if preferred_mirror == "sgw" { ["sgw", "github"] } else { ["github", "sgw"] };
    for mirror in order {
        let url = if mirror == "sgw" {
            SGW_RELEASES_API.to_string()
        } else {
            format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest")
        };
        if let Ok(resp) = client.get(&url).send().await {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<Value>().await {
                    if let Some(info) = parse_release_value(&val, is_android, mirror) {
                        return info;
                    }
                }
            }
        }
    }

    fallback
}

pub fn sanitize_asset_name(raw: &str) -> String {
    let base = std::path::Path::new(raw.trim())
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let cleaned: String = base
        .chars()
        .filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control())
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "storm_update.bin".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn is_trusted_update_url(url_str: &str) -> bool {
    let raw = url_str.trim();
    if raw.contains("..") || raw.contains('\\') || raw.contains('@') || raw.chars().any(|c| c.is_control()) {
        return false;
    }
    let Ok(u) = url::Url::parse(raw) else { return false; };
    if u.scheme() != "https" || !u.username().is_empty() || u.password().is_some() {
        return false;
    }
    let Some(host) = u.host_str() else { return false; };
    let h = host.to_ascii_lowercase();
    let path = u.path();
    match h.as_str() {
        "github.com" => path.starts_with("/ReiKatari/STORM_PS4_PKG_SENDER/releases/download/"),
        "stormgamesworld.ru" | "www.stormgamesworld.ru" => path.starts_with('/'),
        _ => false,
    }
}

pub fn is_trusted_update_redirect_url(url_str: &str) -> bool {
    if is_trusted_update_url(url_str) {
        return true;
    }
    let raw = url_str.trim();
    if raw.contains("..") || raw.contains('\\') || raw.chars().any(|c| c.is_control()) {
        return false;
    }
    let Ok(u) = url::Url::parse(raw) else { return false; };
    if u.scheme() != "https" || !u.username().is_empty() || u.password().is_some() {
        return false;
    }
    let Some(host) = u.host_str() else { return false; };
    matches!(
        host.to_ascii_lowercase().as_str(),
        "objects.githubusercontent.com" | "release-assets.githubusercontent.com"
    )
}

pub fn is_allowed_update_asset_ext(path: &std::path::Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else { return false; };
    #[cfg(target_os = "windows")]
    {
        ext.eq_ignore_ascii_case("exe")
    }
    #[cfg(target_os = "android")]
    {
        ext.eq_ignore_ascii_case("apk")
    }
    #[cfg(not(any(target_os = "windows", target_os = "android")))]
    {
        ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("apk") || ext.eq_ignore_ascii_case("zip")
    }
}

#[cfg(target_os = "windows")]
pub fn is_trusted_publisher_subject(subject: &str) -> bool {
    let up = subject.trim().to_ascii_uppercase();
    up.contains("STORM TEAM") || up.contains("STORM SOFT") || up.contains("REIKATARI")
}

#[cfg(target_os = "windows")]
pub fn verify_authenticode_signature(path: &std::path::Path) -> Result<()> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::core::GUID;
    use windows_sys::Win32::Security::Cryptography::{
        CertCloseStore, CertFindCertificateInStore, CertFreeCertificateContext, CertGetNameStringW,
        CryptMsgClose, CryptMsgGetParam, CryptQueryObject, CERT_FIND_SUBJECT_CERT, CERT_INFO,
        CERT_NAME_SIMPLE_DISPLAY_TYPE, CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED,
        CERT_QUERY_FORMAT_FLAG_BINARY, CERT_QUERY_OBJECT_FILE, CMSG_SIGNER_INFO,
        CMSG_SIGNER_INFO_PARAM, PKCS_7_ASN_ENCODING, X509_ASN_ENCODING,
    };
    use windows_sys::Win32::Security::WinTrust::{
        WinVerifyTrust, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CHOICE_FILE,
        WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    };

    const WINTRUST_ACTION_GENERIC_VERIFY_V2: GUID = GUID {
        data1: 0x00AAC56B,
        data2: 0xCD44,
        data3: 0x11D0,
        data4: [0x8C, 0xC2, 0x00, 0xC0, 0x4F, 0xC2, 0x95, 0xEE],
    };

    let wide_path: Vec<u16> = OsStr::new(path).encode_wide().chain(std::iter::once(0)).collect();
    let mut file_info: WINTRUST_FILE_INFO = unsafe { std::mem::zeroed() };
    file_info.cbStruct = std::mem::size_of::<WINTRUST_FILE_INFO>() as u32;
    file_info.pcwszFilePath = wide_path.as_ptr();

    let mut data: WINTRUST_DATA = unsafe { std::mem::zeroed() };
    data.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
    data.dwUIChoice = WTD_UI_NONE;
    data.fdwRevocationChecks = WTD_REVOKE_NONE;
    data.dwUnionChoice = WTD_CHOICE_FILE;
    data.Anonymous = WINTRUST_DATA_0 { pFile: &mut file_info };
    data.dwStateAction = WTD_STATEACTION_VERIFY;

    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let status = unsafe {
        WinVerifyTrust(
            (-1isize) as _, // INVALID_HANDLE_VALUE
            &mut action,
            &mut data as *mut _ as _,
        )
    };
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe {
        let _ = WinVerifyTrust((-1isize) as _, &mut action, &mut data as *mut _ as _);
    }
    if status != 0 {
        return Err(anyhow!(
            "Authenticode signature check failed (status 0x{:08X})",
            status as u32
        ));
    }

    // Verify signer publisher subject matches STORM TEAM / STORM SOFT / ReiKatari
    let mut encoding = 0u32;
    let mut content_type = 0u32;
    let mut format_type = 0u32;
    let mut store: *mut std::ffi::c_void = std::ptr::null_mut();
    let mut msg: *mut std::ffi::c_void = std::ptr::null_mut();
    let queried = unsafe {
        CryptQueryObject(
            CERT_QUERY_OBJECT_FILE,
            wide_path.as_ptr() as *const std::ffi::c_void,
            CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED,
            CERT_QUERY_FORMAT_FLAG_BINARY,
            0,
            &mut encoding,
            &mut content_type,
            &mut format_type,
            &mut store,
            &mut msg,
            std::ptr::null_mut(),
        )
    };
    if queried == 0 || store.is_null() || msg.is_null() {
        unsafe {
            if !store.is_null() { CertCloseStore(store, 0); }
            if !msg.is_null() { CryptMsgClose(msg); }
        }
        return Err(anyhow!("Unable to extract embedded Authenticode signer certificate"));
    }

    let mut signer_sz = 0u32;
    let got_sz = unsafe {
        CryptMsgGetParam(msg, CMSG_SIGNER_INFO_PARAM, 0, std::ptr::null_mut(), &mut signer_sz)
    };
    if got_sz == 0 || (signer_sz as usize) < std::mem::size_of::<CMSG_SIGNER_INFO>() {
        unsafe {
            CertCloseStore(store, 0);
            CryptMsgClose(msg);
        }
        return Err(anyhow!("Unable to read Authenticode signer info size"));
    }
    let mut signer_buf = vec![0u8; signer_sz as usize];
    let got_info = unsafe {
        CryptMsgGetParam(
            msg,
            CMSG_SIGNER_INFO_PARAM,
            0,
            signer_buf.as_mut_ptr() as *mut std::ffi::c_void,
            &mut signer_sz,
        )
    };
    if got_info == 0 {
        unsafe {
            CertCloseStore(store, 0);
            CryptMsgClose(msg);
        }
        return Err(anyhow!("Unable to read Authenticode signer info"));
    }

    let signer_info = unsafe { std::ptr::read_unaligned(signer_buf.as_ptr().cast::<CMSG_SIGNER_INFO>()) };
    let mut cert_info: CERT_INFO = unsafe { std::mem::zeroed() };
    cert_info.Issuer = signer_info.Issuer;
    cert_info.SerialNumber = signer_info.SerialNumber;

    let cert_ctx = unsafe {
        CertFindCertificateInStore(
            store,
            X509_ASN_ENCODING | PKCS_7_ASN_ENCODING,
            0,
            CERT_FIND_SUBJECT_CERT,
            &cert_info as *const CERT_INFO as *const std::ffi::c_void,
            std::ptr::null(),
        )
    };
    let mut subject_name = String::new();
    if !cert_ctx.is_null() {
        let mut name_buf = [0u16; 256];
        let chars = unsafe {
            CertGetNameStringW(
                cert_ctx,
                CERT_NAME_SIMPLE_DISPLAY_TYPE,
                0,
                std::ptr::null(),
                name_buf.as_mut_ptr(),
                name_buf.len() as u32,
            )
        };
        if chars > 1 {
            subject_name = String::from_utf16_lossy(&name_buf[..(chars as usize - 1)]);
        }
        unsafe { CertFreeCertificateContext(cert_ctx); }
    }
    unsafe {
        CertCloseStore(store, 0);
        CryptMsgClose(msg);
    }

    if !is_trusted_publisher_subject(&subject_name) {
        return Err(anyhow!(
            "Untrusted Authenticode publisher '{subject_name}' (expected STORM TEAM / STORM SOFT / ReiKatari)"
        ));
    }
    Ok(())
}

pub async fn download_update<F>(url: &str, dest_path: PathBuf, on_progress: F) -> Result<PathBuf>
where
    F: Fn(u64, u64, f32) + Send + Sync,
{
    download_update_verified(url, dest_path, None, on_progress).await
}

pub async fn download_update_verified<F>(
    url: &str,
    dest_path: PathBuf,
    expected_sha256: Option<&str>,
    on_progress: F,
) -> Result<PathBuf>
where
    F: Fn(u64, u64, f32) + Send + Sync,
{
    if !is_trusted_update_url(url) {
        return Err(anyhow!("Blocked untrusted update download host"));
    }
    if !is_allowed_update_asset_ext(&dest_path) {
        return Err(anyhow!("Blocked disallowed update file extension"));
    }

    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 8 {
            return attempt.error("Too many redirects");
        }
        if !is_trusted_update_redirect_url(attempt.url().as_str()) {
            return attempt.error("Blocked redirect to untrusted host");
        }
        attempt.follow()
    });

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .redirect(policy)
        .user_agent(format!("STORM-PS4-PKG-SENDER/{APP_VERSION}"))
        .build()?;
    let resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Update download HTTP {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    if let Some(p) = dest_path.parent() {
        tokio::fs::create_dir_all(p).await?;
    }
    let part_path = dest_path.with_extension(format!(
        "{}.part",
        dest_path.extension().and_then(|e| e.to_str()).unwrap_or("bin")
    ));
    let mut f = tokio::fs::File::create(&part_path).await?;
    let mut hasher = Sha256::new();
    let mut stream = resp.bytes_stream();
    let mut done = 0u64;
    while let Some(chunk) = stream.next().await {
        let bytes = match chunk {
            Ok(b) => b,
            Err(e) => {
                drop(f);
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(e.into());
            }
        };
        if let Err(e) = f.write_all(&bytes).await {
            drop(f);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(e.into());
        }
        hasher.update(&bytes);
        done += bytes.len() as u64;
        let pct = if total > 0 { (done as f32 / total as f32) * 100.0 } else { 0.0 };
        on_progress(done, total, pct);
    }
    f.flush().await?;
    let _ = f.sync_all().await;
    drop(f);

    if done == 0 || (total > 0 && done != total) {
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err(anyhow!("Incomplete update download: got {done} bytes, expected {total}"));
    }

    let got_sha = format!("{:x}", hasher.finalize());
    if let Some(exp) = expected_sha256.map(|s| s.trim().to_ascii_lowercase()).filter(|s| s.len() == 64) {
        if got_sha != exp {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(anyhow!("Update SHA-256 mismatch: expected {exp}, got {got_sha}"));
        }
    }

    #[cfg(target_os = "windows")]
    if dest_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("exe"))
        .unwrap_or(false)
    {
        if let Err(e) = verify_authenticode_signature(&part_path) {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(e);
        }
    }

    if dest_path.exists() {
        let _ = tokio::fs::remove_file(&dest_path).await;
    }
    tokio::fs::rename(&part_path, &dest_path).await?;
    Ok(dest_path)
}
