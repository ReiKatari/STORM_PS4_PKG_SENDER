use std::path::{Component, Path, PathBuf};

pub fn sanitize_entry_path(raw: &str) -> Option<PathBuf> {
    let normalized = raw.replace('\\', "/");
    let trimmed = normalized.trim_start_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let without_drive = if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        trimmed[2..].trim_start_matches('/')
    } else {
        trimmed
    };
    let mut out = PathBuf::new();
    for comp in Path::new(without_drive).components() {
        if let Component::Normal(seg) = comp {
            let s = seg.to_string_lossy();
            let cleaned = sanitize_windows_segment(&s);
            if !cleaned.is_empty() && cleaned != "." && cleaned != ".." {
                out.push(cleaned);
            }
        }
    }
    if out.as_os_str().is_empty() { None } else { Some(out) }
}

fn sanitize_windows_segment(seg: &str) -> String {
    let mut s: String = seg
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '|' | '?' | '*' | '\0'..='\x1f' => '_',
            other => other,
        })
        .collect();
    while s.ends_with(' ') || s.ends_with('.') {
        if s == "." || s == ".." { return String::new(); }
        s.pop();
    }
    if s.is_empty() { return String::new(); }
    let stem = s.split('.').next().unwrap_or(&s).to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL"
            | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7" | "COM8" | "COM9"
            | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
    ) {
        s.insert(0, '_');
    }
    s
}

pub fn normalize_archive_name(raw: &str) -> String {
    raw.replace('\\', "/")
        .split('/')
        .filter(|p| !p.is_empty() && *p != "." && *p != "..")
        .collect::<Vec<_>>()
        .join("/")
}

pub fn safe_join_extract(base: &Path, entry_name: &str) -> Option<PathBuf> {
    Some(base.join(sanitize_entry_path(entry_name)?))
}

pub fn strip_archive_extensions(file_name: &str) -> String {
    let lower = file_name.to_ascii_lowercase();
    for c in [
        ".tar.zst", ".tar.zstd", ".tar.gz", ".tar.xz", ".tar.bz2", ".tar.lz4",
        ".tar.br", ".part1.rar", ".part01.rar", ".part001.rar", ".zip.001", ".7z.001", ".tar.001",
    ] {
        if lower.ends_with(c) {
            let keep = file_name.len().saturating_sub(c.len());
            let res = file_name[..keep].trim();
            return if res.is_empty() { "archive".to_string() } else { res.to_string() };
        }
    }
    if let Some(dot) = file_name.rfind('.') {
        if dot > 0 {
            let res = file_name[..dot].trim();
            if !res.is_empty() { return res.to_string(); }
        }
    }
    format!("{file_name}_extracted")
}

pub fn decode_filename_bytes(raw: &[u8], utf8_flag: bool) -> String {
    if utf8_flag || raw.is_ascii() {
        return String::from_utf8_lossy(raw).into_owned();
    }
    if let Ok(s) = std::str::from_utf8(raw) {
        return s.to_string();
    }
    let (cp866, _, _) = encoding_rs::IBM866.decode(raw);
    let (w1251, _, _) = encoding_rs::WINDOWS_1251.decode(raw);
    let cyr = |s: &str| s.chars().filter(|&c| ('\u{0410}'..='\u{044F}').contains(&c) || c == 'Ё' || c == 'ё').count();
    if cyr(&cp866) >= cyr(&w1251) && cyr(&cp866) > 0 {
        return cp866.into_owned();
    }
    if cyr(&w1251) > 0 {
        return w1251.into_owned();
    }
    let mut det = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Deny);
    det.feed(raw, true);
    let (out, _, _) = det.guess(None, chardetng::Utf8Detection::Allow).decode(raw);
    out.into_owned()
}
