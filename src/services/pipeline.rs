//! Automated End-to-End Pipeline:
//! Download (BitTorrent / 16-conn HTTP) -> Ultra-Fast Multi-Threaded Extract -> Validate & Sort (Base -> Patch -> DLC) -> Send to PS4 -> Keep or Auto-Delete.
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use anyhow::Result;

use crate::archive::entropy::is_archive_file;
use crate::archive::fast_extract::extract_archive_fast;
use crate::archive::scheduler::ResourceProfile;
use crate::services::pkg::parse_pkg_metadata;

/// Verifies authentic Sony Orbis PS4 PKG magic (`7F 43 4E 54`).
pub fn is_ps4_pkg_magic(path: &Path) -> bool {
    let Ok(mut f) = File::open(path) else { return false };
    let mut magic = [0u8; 4];
    if f.read_exact(&mut magic).is_err() {
        return false;
    }
    &magic == b"\x7FCNT"
}

pub fn collect_and_sort_pkgs(dir: &Path) -> Vec<PathBuf> {
    let mut pkgs = Vec::new();
    for entry in walkdir::WalkDir::new(dir).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("pkg")).unwrap_or(false)
                && is_ps4_pkg_magic(p)
            {
                pkgs.push(p.to_path_buf());
            }
        }
    }
    // Sort strictly: GAME -> UPDATE -> DLC -> THEME
    pkgs.sort_by_key(|p| {
        let cat = parse_pkg_metadata(p).map(|m| m.category).unwrap_or_default();
        let rank = match cat.as_str() {
            "GAME" => 0,
            "UPDATE" => 1,
            "DLC" => 2,
            "THEME" => 3,
            _ => 4,
        };
        (rank, p.file_name().unwrap_or_default().to_owned())
    });
    pkgs
}

pub fn process_downloaded_files(
    files: &[PathBuf],
    extract_dir: &Path,
    profile_name: &str,
    auto_extract: bool,
    delete_archive_after: bool,
    cancel: Arc<AtomicBool>,
) -> Result<Vec<PathBuf>> {
    let mut result_pkgs = Vec::new();
    let mut seen_pkgs = HashSet::<PathBuf>::new();
    let mut seen_archives = HashSet::<PathBuf>::new();
    let profile = ResourceProfile::from_str_name(profile_name);
    fs::create_dir_all(extract_dir)?;

    let push_pkg = |p: PathBuf, result_pkgs: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>| {
        if !p.is_file() {
            return;
        }
        let is_pkg = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("pkg"))
            .unwrap_or(false);
        if is_pkg && is_ps4_pkg_magic(&p) {
            let key = fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
            if seen.insert(key) {
                result_pkgs.push(p);
            }
        }
    };

    let mut archive_idx = 0usize;
    for f in files {
        if !f.is_file() { continue; }
        let ext = f.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext == "pkg" {
            push_pkg(f.clone(), &mut result_pkgs, &mut seen_pkgs);
        } else if auto_extract && is_archive_file(f) {
            let canon = fs::canonicalize(f).unwrap_or_else(|_| f.clone());
            if !seen_archives.insert(canon) {
                continue;
            }
            let stem = f.file_stem().and_then(|s| s.to_str()).unwrap_or("game");
            let job_dir = extract_dir.join(format!("{archive_idx:02}_{stem}"));
            archive_idx += 1;
            let extracted = extract_archive_fast(
                f,
                &job_dir,
                "",
                profile,
                delete_archive_after,
                cancel.clone(),
                None,
            )?;
            for ef in extracted {
                push_pkg(ef, &mut result_pkgs, &mut seen_pkgs);
            }
        }
    }

    result_pkgs.sort_by_key(|p| {
        let cat = parse_pkg_metadata(p).map(|m| m.category).unwrap_or_default();
        let rank = match cat.as_str() { "GAME" => 0, "UPDATE" => 1, "DLC" => 2, "THEME" => 3, _ => 4 };
        (rank, p.file_name().unwrap_or_default().to_owned())
    });
    Ok(result_pkgs)
}
