use std::fs::File;
use std::io::Read;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveFormat {
    Zip,
    SevenZ,
    Rar,
    Tar,
    TarZst,
    TarGz,
    TarXz,
    TarBz2,
    TarLz4,
    SplitVolume,
    Unknown,
}

pub fn detect_format(path: &Path) -> ArchiveFormat {
    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
    if fname.ends_with(".tar.zst") || fname.ends_with(".tzst") { return ArchiveFormat::TarZst; }
    if fname.ends_with(".tar.gz") || fname.ends_with(".tgz") { return ArchiveFormat::TarGz; }
    if fname.ends_with(".tar.xz") || fname.ends_with(".txz") { return ArchiveFormat::TarXz; }
    if fname.ends_with(".tar.bz2") || fname.ends_with(".tbz2") { return ArchiveFormat::TarBz2; }
    if fname.ends_with(".tar.lz4") || fname.ends_with(".tlz4") { return ArchiveFormat::TarLz4; }
    if fname.ends_with(".001") { return ArchiveFormat::SplitVolume; }

    if let Ok(mut f) = File::open(path) {
        let mut h = [0u8; 264];
        let n = f.read(&mut h).unwrap_or(0);
        let b = &h[..n];
        if b.len() >= 4 && (&b[..4] == b"PK\x03\x04" || &b[..4] == b"PK\x05\x06") { return ArchiveFormat::Zip; }
        if b.len() >= 6 && &b[..6] == b"7z\xBC\xAF\x27\x1C" { return ArchiveFormat::SevenZ; }
        if b.len() >= 7 && (&b[..7] == b"Rar!\x1A\x07\x00" || (b.len() >= 8 && &b[..8] == b"Rar!\x1A\x07\x01\x00")) { return ArchiveFormat::Rar; }
        if b.len() >= 262 && &b[257..262] == b"ustar" { return ArchiveFormat::Tar; }
    }

    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "zip" | "zipx" => ArchiveFormat::Zip,
        "7z" => ArchiveFormat::SevenZ,
        "rar" | "r00" => ArchiveFormat::Rar,
        "tar" => ArchiveFormat::Tar,
        _ => ArchiveFormat::Unknown,
    }
}

pub fn is_archive_file(path: &Path) -> bool {
    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
    if fname.ends_with(".part01.rar") || fname.ends_with(".part1.rar") || fname.ends_with(".part001.rar")
        || fname.ends_with(".zip.001") || fname.ends_with(".7z.001") || fname.ends_with(".tar.001")
    {
        return true;
    }
    if fname.ends_with(".001") {
        return true;
    }
    // Reject secondary split volumes (.002..999)
    if fname.len() >= 4 {
        let suf = &fname[fname.len() - 4..];
        if suf.starts_with('.') && suf[1..].bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
    }
    // Reject secondary legacy RAR volumes (.r00..r99) when a companion .rar exists
    if fname.len() >= 4 {
        let ext = fname.rsplit('.').next().unwrap_or("");
        if ext.len() == 3 && ext.starts_with('r') && ext[1..].bytes().all(|b| b.is_ascii_digit()) {
            if path.with_extension("rar").is_file() {
                return false;
            }
        }
    }
    if fname.contains(".part") && fname.ends_with(".rar") {
        // Only treat first volume as primary entry
        return false;
    }
    matches!(
        detect_format(path),
        ArchiveFormat::Zip | ArchiveFormat::SevenZ | ArchiveFormat::Rar
            | ArchiveFormat::Tar | ArchiveFormat::TarZst | ArchiveFormat::TarGz
            | ArchiveFormat::TarXz | ArchiveFormat::TarBz2 | ArchiveFormat::TarLz4
            | ArchiveFormat::SplitVolume
    )
}
