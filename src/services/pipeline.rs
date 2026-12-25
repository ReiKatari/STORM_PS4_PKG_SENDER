//! Automated End-to-End Pipeline:
//! Download (BitTorrent / 16-conn HTTP) -> Ultra-Fast Multi-Threaded Extract -> Validate & Sort (Base -> Patch -> DLC) -> Send to PS4 -> Keep or Auto-Delete.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use anyhow::Result;

use crate::archive::entropy::is_archive_file;
use crate::archive::fast_extract::extract_archive_fast;
use crate::archive::scheduler::ResourceProfile;
use crate::services::pkg::parse_pkg_metadata;

pub fn collect_and_sort_pkgs(dir: &Path) -> Vec<PathBuf> {
    let mut pkgs = Vec::new();
    for entry in walkdir::WalkDir::new(dir).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("pkg")).unwrap_or(false) {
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
    let profile = ResourceProfile::from_str_name(profile_name);
    fs::create_dir_all(extract_dir)?;

    for f in files {
        if !f.is_file() { continue; }
        let ext = f.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext == "pkg" {
            result_pkgs.push(f.clone());
        } else if auto_extract && is_archive_file(f) {
            let job_dir = extract_dir.join(
                f.file_stem().and_then(|s| s.to_str()).unwrap_or("game"),
            );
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
                if ef.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("pkg")).unwrap_or(false) {
                    result_pkgs.push(ef);
                }
            }
        }
    }

    result_pkgs.sort_by_key(|p| {
        let cat = parse_pkg_metadata(p).map(|m| m.category).unwrap_or_default();
        match cat.as_str() { "GAME" => 0, "UPDATE" => 1, "DLC" => 2, "THEME" => 3, _ => 4 }
    });
    result_pkgs.dedup();
    Ok(result_pkgs)
}
