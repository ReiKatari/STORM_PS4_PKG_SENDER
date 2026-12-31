//! Ultra-fast multi-threaded archive extraction engine (adapted from STORM ARCHIVATOR).
//! - ZIP: memmap2 zero-copy + rayon parallel workers + thread-local libdeflater AVX2/SIMD + 4 MB BufWriter
//! - 7z: sevenz-rust2 with 4 MB streaming buffers
//! - RAR4/RAR5 & split .part1.rar: official UnRAR engine on Windows
//! - TAR / TAR.ZST (zstdmt) / TAR.GZ / TAR.XZ / TAR.BZ2 / TAR.LZ4
//! - Split .001/.002 volumes merged with 4 MB buffered pipeline + recursive archive unwrap
use std::cell::RefCell;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use anyhow::{anyhow, Context, Result};
use memmap2::Mmap;
use rayon::prelude::*;
use zip::ZipArchive;

use crate::archive::crc_combine::crc32_fast;
use crate::archive::entropy::{detect_format, is_archive_file, ArchiveFormat};
use crate::archive::scheduler::{build_extract_pool, ResourceProfile};
use crate::archive::security::{decode_filename_bytes, normalize_archive_name, safe_join_extract, strip_archive_extensions};

const BUF_SZ: usize = 4 * 1024 * 1024; // 4 MB NVMe-tuned I/O buffer
const MAX_ARCHIVE_ENTRIES: usize = 50_000;
const MAX_ARCHIVE_UNCOMPRESSED_BYTES: u64 = 160 * 1024 * 1024 * 1024; // 160 GiB ceiling against zip bombs
const MAX_BOMB_RATIO: u64 = 200; // Entries > 256 MB with >200x expansion ratio are rejected as archive bombs

thread_local! {
    static TL_INFLATER: RefCell<libdeflater::Decompressor> = RefCell::new(libdeflater::Decompressor::new());
}

pub struct ExtractProgress {
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub files_done: usize,
    pub files_total: usize,
    pub current: String,
}

pub type ProgressCallback = Arc<dyn Fn(ExtractProgress) + Send + Sync>;

pub fn extract_archive_fast(
    archive_path: &Path,
    dest_dir: &Path,
    password: &str,
    profile: ResourceProfile,
    delete_source: bool,
    cancel: Arc<AtomicBool>,
    on_progress: Option<ProgressCallback>,
) -> Result<Vec<PathBuf>> {
    let mut visited = std::collections::HashSet::new();
    extract_archive_fast_inner(archive_path, dest_dir, password, profile, delete_source, cancel, on_progress, 0, &mut visited)
}

#[allow(clippy::too_many_arguments)]
fn extract_archive_fast_inner(
    archive_path: &Path,
    dest_dir: &Path,
    password: &str,
    profile: ResourceProfile,
    delete_source: bool,
    cancel: Arc<AtomicBool>,
    on_progress: Option<ProgressCallback>,
    depth: u8,
    visited: &mut std::collections::HashSet<PathBuf>,
) -> Result<Vec<PathBuf>> {
    if !archive_path.exists() {
        return Err(anyhow!("Archive not found: {}", archive_path.display()));
    }
    let canon = fs::canonicalize(archive_path).unwrap_or_else(|_| archive_path.to_path_buf());
    if !visited.insert(canon) {
        return Ok(Vec::new());
    }
    fs::create_dir_all(dest_dir)?;

    let fmt = detect_format(archive_path);
    let mut created_files = match fmt {
        ArchiveFormat::Zip => extract_zip_hyper(archive_path, dest_dir, password, profile, cancel.clone(), on_progress.clone())?,
        ArchiveFormat::SevenZ => extract_7z_fast(archive_path, dest_dir, password, cancel.clone(), on_progress.clone())?,
        ArchiveFormat::Rar => extract_rar_fast(archive_path, dest_dir, password, cancel.clone(), on_progress.clone())?,
        ArchiveFormat::Tar => extract_tar_stream(File::open(archive_path)?, dest_dir, cancel.clone(), on_progress.clone())?,
        ArchiveFormat::TarZst => {
            let mut dec = zstd::stream::read::Decoder::new(BufReader::with_capacity(BUF_SZ, File::open(archive_path)?))?;
            let _ = dec.window_log_max(31);
            extract_tar_stream(dec, dest_dir, cancel.clone(), on_progress.clone())?
        }
        ArchiveFormat::TarGz => {
            let dec = flate2::read::MultiGzDecoder::new(BufReader::with_capacity(BUF_SZ, File::open(archive_path)?));
            extract_tar_stream(dec, dest_dir, cancel.clone(), on_progress.clone())?
        }
        ArchiveFormat::TarXz => {
            let dec = xz2::read::XzDecoder::new_multi_decoder(BufReader::with_capacity(BUF_SZ, File::open(archive_path)?));
            extract_tar_stream(dec, dest_dir, cancel.clone(), on_progress.clone())?
        }
        ArchiveFormat::TarBz2 => {
            let dec = bzip2::read::MultiBzDecoder::new(BufReader::with_capacity(BUF_SZ, File::open(archive_path)?));
            extract_tar_stream(dec, dest_dir, cancel.clone(), on_progress.clone())?
        }
        ArchiveFormat::TarLz4 => {
            let dec = lz4_flex::frame::FrameDecoder::new(BufReader::with_capacity(BUF_SZ, File::open(archive_path)?));
            extract_tar_stream(dec, dest_dir, cancel.clone(), on_progress.clone())?
        }
        ArchiveFormat::SplitVolume => {
            let merged = merge_split_volumes(archive_path, dest_dir, &cancel)?;
            let inner_res = if depth < 3 && is_archive_file(&merged) && detect_format(&merged) != ArchiveFormat::SplitVolume {
                extract_archive_fast_inner(&merged, dest_dir, password, profile, true, cancel.clone(), on_progress.clone(), depth + 1, visited)?
            } else {
                vec![merged]
            };
            if delete_source {
                delete_split_volumes(archive_path);
            }
            return Ok(inner_res);
        }
        ArchiveFormat::Unknown => return Err(anyhow!("Unsupported archive format: {}", archive_path.display())),
    };

    if delete_source && !cancel.load(Ordering::Relaxed) {
        let _ = fs::remove_file(archive_path);
        delete_companion_rar_volumes(archive_path);
    }

    // ALWAYS unwrap nested archives (even when a Base .pkg is already present alongside DLC.zip/Backport.rar),
    // guarded by depth <= 3 and visited set to prevent cycles.
    if depth < 3 {
        let mut nested = Vec::new();
        for p in &created_files {
            if p.is_file() && is_archive_file(p) && p != archive_path {
                nested.push(p.clone());
            }
        }
        for (i, na) in nested.into_iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err(anyhow!("Cancelled"));
            }
            let stem = na.file_stem().and_then(|s| s.to_str()).unwrap_or("nested");
            let sub_dest = dest_dir.join(format!("_nested_{i:02}_{stem}"));
            match extract_archive_fast_inner(&na, &sub_dest, password, profile, delete_source, cancel.clone(), on_progress.clone(), depth + 1, visited) {
                Ok(sub) => created_files.extend(sub),
                Err(e) => {
                    let _ = fs::remove_dir_all(&sub_dest);
                    if cancel.load(Ordering::Relaxed) || e.to_string().eq_ignore_ascii_case("cancelled") {
                        return Err(e);
                    }
                    eprintln!("Nested archive skipped ({}): {e}", na.display());
                }
            }
        }
    }

    Ok(created_files)
}

#[derive(Clone)]
struct ZipJob {
    index: usize,
    name: String,
    is_dir: bool,
    method: u16,
    data_start: u64,
    comp_size: u64,
    uncomp_size: u64,
    crc32: u32,
    encrypted: bool,
}

/// Parallel memory-mapped ZIP extraction engine using libdeflater SIMD.
/// Falls back seamlessly to `zip::ZipArchive` for AES/ZipCrypto/Deflate64/Zstd/LZMA entries.
fn extract_zip_hyper(
    archive_path: &Path,
    dest_dir: &Path,
    password: &str,
    profile: ResourceProfile,
    cancel: Arc<AtomicBool>,
    on_progress: Option<ProgressCallback>,
) -> Result<Vec<PathBuf>> {
    let file = File::open(archive_path).with_context(|| format!("Cannot open {}", archive_path.display()))?;
    let meta = file.metadata()?;
    let mmap = if meta.len() > 0 && meta.len() < (u64::MAX / 2) {
        unsafe { Mmap::map(&file).ok() }
    } else {
        None
    };

    let mut za = ZipArchive::new(BufReader::with_capacity(BUF_SZ, File::open(archive_path)?))?;
    let count = za.len();
    if count > MAX_ARCHIVE_ENTRIES {
        return Err(anyhow!("Archive rejected: entry count {count} exceeds safety limit {MAX_ARCHIVE_ENTRIES}"));
    }
    let mut jobs = Vec::with_capacity(count);
    let mut total_bytes = 0u64;

    for i in 0..count {
        let entry = za.by_index_raw(i)?;
        let raw_bytes = entry.name_raw();
        let utf8 = entry.is_dir() || std::str::from_utf8(raw_bytes).is_ok();
        let decoded = decode_filename_bytes(raw_bytes, utf8);
        let norm = normalize_archive_name(&decoded);
        let method = match entry.compression() {
            zip::CompressionMethod::Stored => 0,
            zip::CompressionMethod::Deflated => 8,
            _ => 999,
        };
        let is_dir = entry.is_dir() || norm.ends_with('/');
        if !is_dir {
            let uncomp = entry.size();
            let comp = entry.compressed_size();
            if uncomp > 256 * 1024 * 1024 && comp > 0 && (uncomp / comp) > MAX_BOMB_RATIO {
                return Err(anyhow!("Archive bomb detected in entry '{norm}' (ratio > {MAX_BOMB_RATIO}x)"));
            }
            total_bytes = total_bytes
                .checked_add(uncomp)
                .ok_or_else(|| anyhow!("Archive total uncompressed size overflow"))?;
            if total_bytes > MAX_ARCHIVE_UNCOMPRESSED_BYTES {
                return Err(anyhow!("Archive rejected: total uncompressed size exceeds 160 GiB limit"));
            }
        }
        jobs.push(ZipJob {
            index: i,
            name: norm,
            is_dir,
            method,
            data_start: entry.data_start(),
            comp_size: entry.compressed_size(),
            uncomp_size: entry.size(),
            crc32: entry.crc32(),
            encrypted: entry.encrypted(),
        });
    }
    drop(za);

    // Pre-create all directories
    for j in jobs.iter().filter(|j| j.is_dir) {
        if let Some(target) = safe_join_extract(dest_dir, &j.name) {
            let _ = fs::create_dir_all(&target);
        }
    }

    let bytes_done = Arc::new(AtomicU64::new(0));
    let files_done = Arc::new(AtomicUsize::new(0));
    let files_total = jobs.iter().filter(|j| !j.is_dir).count();
    let out_files = Arc::new(std::sync::Mutex::new(Vec::<PathBuf>::new()));

    // Fast path: mmap + rayon + libdeflater for all unencrypted Stored/Deflated entries <= 1.5 GB in memory
    let use_fast = mmap.is_some()
        && password.is_empty()
        && jobs.iter().all(|j| !j.encrypted && (j.method == 0 || j.method == 8));

    if use_fast {
        let mmap = mmap.unwrap();
        let pool = build_extract_pool(profile)?;
        let file_jobs: Vec<ZipJob> = jobs.into_iter().filter(|j| !j.is_dir).collect();
        let err_slot = Arc::new(std::sync::Mutex::new(None::<anyhow::Error>));

        pool.install(|| {
            file_jobs.par_iter().for_each(|j| {
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                let Some(target) = safe_join_extract(dest_dir, &j.name) else { return };
                if let Some(parent) = target.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let res = (|| -> Result<()> {
                    let start = j.data_start as usize;
                    let end = start.saturating_add(j.comp_size as usize);
                    if end > mmap.len() {
                        return Err(anyhow!("Truncated ZIP entry: {}", j.name));
                    }
                    let src_slice = &mmap[start..end];

                    if j.method == 0 {
                        // Direct zero-decompress write (4 MB chunks)
                        let out = File::create(&target)?;
                        out.set_len(j.uncomp_size)?;
                        let mut bw = BufWriter::with_capacity(BUF_SZ, out);
                        let mut pos = 0usize;
                        while pos < src_slice.len() {
                            if cancel.load(Ordering::Relaxed) { return Err(anyhow!("Cancelled")); }
                            let chunk = (pos + BUF_SZ).min(src_slice.len());
                            bw.write_all(&src_slice[pos..chunk])?;
                            let delta = (chunk - pos) as u64;
                            pos = chunk;
                            let bd = bytes_done.fetch_add(delta, Ordering::Relaxed) + delta;
                            if let Some(cb) = &on_progress {
                                cb(ExtractProgress {
                                    bytes_done: bd,
                                    bytes_total: total_bytes,
                                    files_done: files_done.load(Ordering::Relaxed),
                                    files_total,
                                    current: j.name.clone(),
                                });
                            }
                        }
                        bw.flush()?;
                    } else if j.uncomp_size <= 256 * 1024 * 1024 {
                        // Thread-local libdeflater AVX2/SIMD single-shot inflate (2x-4x faster than 7-Zip/WinRAR!)
                        let mut out_buf = vec![0u8; j.uncomp_size as usize];
                        let written = TL_INFLATER.with(|cell| {
                            cell.borrow_mut().deflate_decompress(src_slice, &mut out_buf)
                        }).map_err(|e| anyhow!("Inflate failed for {}: {e:?}", j.name))?;
                        if written as u64 != j.uncomp_size {
                            return Err(anyhow!("Size mismatch for {}", j.name));
                        }
                        let crc = crc32_fast(&out_buf);
                        if crc != j.crc32 && j.crc32 != 0 {
                            return Err(anyhow!("CRC mismatch for {}", j.name));
                        }
                        let out = File::create(&target)?;
                        out.set_len(j.uncomp_size)?;
                        let mut bw = BufWriter::with_capacity(BUF_SZ, out);
                        bw.write_all(&out_buf)?;
                        bw.flush()?;
                        let bd = bytes_done.fetch_add(j.uncomp_size, Ordering::Relaxed) + j.uncomp_size;
                        if let Some(cb) = &on_progress {
                            cb(ExtractProgress {
                                bytes_done: bd,
                                bytes_total: total_bytes,
                                files_done: files_done.load(Ordering::Relaxed),
                                files_total,
                                current: j.name.clone(),
                            });
                        }
                    } else {
                        // Streaming zlib-rs SIMD inflate for huge multi-GB PS4 PKG inside ZIP + streaming CRC32 verification
                        let mut dec = flate2::read::DeflateDecoder::new(src_slice);
                        let mut hasher = crc32fast::Hasher::new();
                        let out = File::create(&target)?;
                        let _ = out.set_len(j.uncomp_size);
                        let mut bw = BufWriter::with_capacity(BUF_SZ, out);
                        let mut buf = vec![0u8; BUF_SZ];
                        let mut written_total = 0u64;
                        loop {
                            if cancel.load(Ordering::Relaxed) {
                                drop(bw);
                                let _ = fs::remove_file(&target);
                                return Err(anyhow!("Cancelled"));
                            }
                            let n = dec.read(&mut buf)?;
                            if n == 0 { break; }
                            hasher.update(&buf[..n]);
                            bw.write_all(&buf[..n])?;
                            written_total += n as u64;
                            if written_total > j.uncomp_size.saturating_add(BUF_SZ as u64) {
                                drop(bw);
                                let _ = fs::remove_file(&target);
                                return Err(anyhow!("Decompressed stream exceeded declared size for {}", j.name));
                            }
                            let bd = bytes_done.fetch_add(n as u64, Ordering::Relaxed) + n as u64;
                            if let Some(cb) = &on_progress {
                                cb(ExtractProgress {
                                    bytes_done: bd,
                                    bytes_total: total_bytes,
                                    files_done: files_done.load(Ordering::Relaxed),
                                    files_total,
                                    current: j.name.clone(),
                                });
                            }
                        }
                        bw.flush()?;
                        drop(bw);
                        if written_total != j.uncomp_size {
                            let _ = fs::remove_file(&target);
                            return Err(anyhow!("Size mismatch for {} ({written_total} != {})", j.name, j.uncomp_size));
                        }
                        let crc = hasher.finalize();
                        if j.crc32 != 0 && crc != j.crc32 {
                            let _ = fs::remove_file(&target);
                            return Err(anyhow!("CRC32 mismatch for {} (got 0x{crc:08X}, expected 0x{:08X})", j.name, j.crc32));
                        }
                    }

                    let fd = files_done.fetch_add(1, Ordering::Relaxed) + 1;
                    out_files.lock().unwrap_or_else(|e| e.into_inner()).push(target.clone());
                    if let Some(cb) = &on_progress {
                        cb(ExtractProgress {
                            bytes_done: bytes_done.load(Ordering::Relaxed),
                            bytes_total: total_bytes,
                            files_done: fd,
                            files_total,
                            current: j.name.clone(),
                        });
                    }
                    Ok(())
                })();

                if let Err(e) = res {
                    let _ = fs::remove_file(&target);
                    let mut g = err_slot.lock().unwrap_or_else(|x| x.into_inner());
                    if g.is_none() { *g = Some(e); }
                    cancel.store(true, Ordering::Relaxed);
                }
            });
        });

        if let Some(e) = err_slot.lock().unwrap_or_else(|x| x.into_inner()).take() {
            return Err(e);
        }
        return Ok(out_files.lock().unwrap_or_else(|x| x.into_inner()).clone());
    }

    // Fallback: standard zip reader (supports passwords, Deflate64, Zstd, BZip2, LZMA)
    let mut za = ZipArchive::new(BufReader::with_capacity(BUF_SZ, File::open(archive_path)?))?;
    let mut result = Vec::new();
    let mut buf = vec![0u8; BUF_SZ];
    for j in jobs.into_iter().filter(|j| !j.is_dir) {
        if cancel.load(Ordering::Relaxed) { return Err(anyhow!("Cancelled")); }
        let Some(target) = safe_join_extract(dest_dir, &j.name) else { continue };
        if let Some(parent) = target.parent() { fs::create_dir_all(parent)?; }
        let mut reader = if !password.is_empty() && j.encrypted {
            za.by_index_decrypt(j.index, password.as_bytes())?
        } else {
            za.by_index(j.index)?
        };
        let out = File::create(&target)?;
        let _ = out.set_len(j.uncomp_size);
        let mut bw = BufWriter::with_capacity(BUF_SZ, out);
        let mut hasher = crc32fast::Hasher::new();
        let mut written_fb = 0u64;
        loop {
            if cancel.load(Ordering::Relaxed) {
                drop(bw);
                let _ = fs::remove_file(&target);
                return Err(anyhow!("Cancelled"));
            }
            let n = reader.read(&mut buf)?;
            if n == 0 { break; }
            written_fb += n as u64;
            if written_fb > MAX_ARCHIVE_UNCOMPRESSED_BYTES {
                drop(bw);
                let _ = fs::remove_file(&target);
                return Err(anyhow!("Archive entry exceeds max uncompressed size limit"));
            }
            hasher.update(&buf[..n]);
            bw.write_all(&buf[..n])?;
            let bd = bytes_done.fetch_add(n as u64, Ordering::Relaxed) + n as u64;
            if let Some(cb) = &on_progress {
                cb(ExtractProgress {
                    bytes_done: bd,
                    bytes_total: total_bytes,
                    files_done: files_done.load(Ordering::Relaxed),
                    files_total,
                    current: j.name.clone(),
                });
            }
        }
        bw.flush()?;
        if j.uncomp_size > 0 && written_fb != j.uncomp_size {
            let _ = fs::remove_file(&target);
            return Err(anyhow!("Size mismatch for {}", j.name));
        }
        if j.crc32 != 0 && hasher.finalize() != j.crc32 {
            let _ = fs::remove_file(&target);
            return Err(anyhow!("CRC mismatch for {}", j.name));
        }
        files_done.fetch_add(1, Ordering::Relaxed);
        result.push(target);
    }
    Ok(result)
}

fn extract_7z_fast(
    archive_path: &Path,
    dest_dir: &Path,
    password: &str,
    cancel: Arc<AtomicBool>,
    on_progress: Option<ProgressCallback>,
) -> Result<Vec<PathBuf>> {
    let pw = if password.is_empty() {
        sevenz_rust2::Password::empty()
    } else {
        sevenz_rust2::Password::from(password)
    };
    let mut reader = sevenz_rust2::ArchiveReader::open(archive_path, pw)
        .map_err(|e| anyhow!("7z open error: {e}"))?;
    let total_files = reader.archive().files.len();
    if total_files > MAX_ARCHIVE_ENTRIES {
        return Err(anyhow!("7z archive exceeds max entry count ({total_files} > {MAX_ARCHIVE_ENTRIES})"));
    }
    let total_bytes: u64 = reader.archive().files.iter().map(|f| f.size).fold(0u64, |acc, s| acc.saturating_add(s));
    let comp_len = fs::metadata(archive_path).map(|m| m.len()).unwrap_or(1).max(1);
    if total_bytes > MAX_ARCHIVE_UNCOMPRESSED_BYTES || (total_bytes > 50 * 1024 * 1024 && total_bytes / comp_len > MAX_BOMB_RATIO) {
        return Err(anyhow!("7z archive rejected by zip-bomb safety limit"));
    }
    let mut files_done = 0usize;
    let mut bytes_done = 0u64;
    let mut out_files = Vec::new();
    let mut buf = vec![0u8; BUF_SZ];

    reader
        .for_each_entries(|entry, r| {
            if cancel.load(Ordering::Relaxed) { return Ok(false); }
            let norm = normalize_archive_name(&entry.name);
            let Some(target) = safe_join_extract(dest_dir, &norm) else { return Ok(true) };
            if entry.is_directory {
                let _ = fs::create_dir_all(&target);
            } else {
                if let Some(parent) = target.parent() { fs::create_dir_all(parent)?; }
                let out = File::create(&target)?;
                let _ = out.set_len(entry.size);
                let mut bw = BufWriter::with_capacity(BUF_SZ, out);
                loop {
                    if cancel.load(Ordering::Relaxed) { return Ok(false); }
                    let n = r.read(&mut buf)?;
                    if n == 0 { break; }
                    bw.write_all(&buf[..n])?;
                    bytes_done += n as u64;
                    if let Some(cb) = &on_progress {
                        cb(ExtractProgress {
                            bytes_done,
                            bytes_total: total_bytes,
                            files_done,
                            files_total: total_files,
                            current: norm.clone(),
                        });
                    }
                }
                bw.flush()?;
                files_done += 1;
                out_files.push(target);
            }
            Ok(true)
        })
        .map_err(|e| anyhow!("7z extract error: {e}"))?;
    Ok(out_files)
}

#[cfg(target_os = "windows")]
fn extract_rar_fast(
    archive_path: &Path,
    dest_dir: &Path,
    password: &str,
    cancel: Arc<AtomicBool>,
    on_progress: Option<ProgressCallback>,
) -> Result<Vec<PathBuf>> {
    let listing = if password.is_empty() {
        unrar::Archive::new(archive_path).open_for_listing()
    } else {
        unrar::Archive::with_password(archive_path, password).open_for_listing()
    }
    .map_err(|e| anyhow!("RAR open error: {e}"))?;

    let mut total_files = 0usize;
    let mut total_bytes = 0u64;
    for res in listing {
        if let Ok(hdr) = res {
            if !hdr.is_directory() {
                total_files += 1;
                if total_files > MAX_ARCHIVE_ENTRIES {
                    return Err(anyhow!("RAR archive exceeds max entry count ({total_files} > {MAX_ARCHIVE_ENTRIES})"));
                }
                total_bytes = total_bytes.saturating_add(hdr.unpacked_size);
                if total_bytes > MAX_ARCHIVE_UNCOMPRESSED_BYTES {
                    return Err(anyhow!("RAR archive rejected by max uncompressed size safety limit"));
                }
            }
        }
    }
    let comp_len = fs::metadata(archive_path).map(|m| m.len()).unwrap_or(1).max(1);
    if total_bytes > 50 * 1024 * 1024 && total_bytes / comp_len > MAX_BOMB_RATIO {
        return Err(anyhow!("RAR archive rejected by zip-bomb ratio safety limit"));
    }

    let mut cur = if password.is_empty() {
        unrar::Archive::new(archive_path).open_for_processing()
    } else {
        unrar::Archive::with_password(archive_path, password).open_for_processing()
    }
    .map_err(|e| anyhow!("RAR extract open error: {e}"))?;

    let mut out_files = Vec::new();
    let mut files_done = 0usize;
    let mut bytes_done = 0u64;

    while let Some(header) = cur.read_header().map_err(|e| anyhow!("RAR read error: {e}"))? {
        if cancel.load(Ordering::Relaxed) { return Err(anyhow!("Cancelled")); }
        let name = header.entry().filename.to_string_lossy().replace('\\', "/");
        let norm = normalize_archive_name(&name);
        let size = header.entry().unpacked_size;
        let is_dir = header.entry().is_directory();
        if let Some(target) = safe_join_extract(dest_dir, &norm) {
            if is_dir {
                let _ = fs::create_dir_all(&target);
                cur = header.skip().map_err(|e| anyhow!("RAR skip error: {e}"))?;
            } else {
                if let Some(p) = target.parent() { fs::create_dir_all(p)?; }
                cur = header.extract_to(&target).map_err(|e| anyhow!("RAR extract error: {e}"))?;
                files_done += 1;
                bytes_done += size;
                out_files.push(target);
                if let Some(cb) = &on_progress {
                    cb(ExtractProgress {
                        bytes_done,
                        bytes_total: total_bytes,
                        files_done,
                        files_total: total_files,
                        current: norm,
                    });
                }
            }
        } else {
            cur = header.skip().map_err(|e| anyhow!("RAR skip error: {e}"))?;
        }
    }
    Ok(out_files)
}

#[cfg(not(target_os = "windows"))]
fn extract_rar_fast(
    _archive_path: &Path,
    _dest_dir: &Path,
    _password: &str,
    _cancel: Arc<AtomicBool>,
    _on_progress: Option<ProgressCallback>,
) -> Result<Vec<PathBuf>> {
    Err(anyhow!("RAR extraction is supported on Windows desktop. Use ZIP, 7z, or direct PKG on Android."))
}

fn extract_tar_stream<R: Read>(
    reader: R,
    dest_dir: &Path,
    cancel: Arc<AtomicBool>,
    on_progress: Option<ProgressCallback>,
) -> Result<Vec<PathBuf>> {
    let mut ar = tar::Archive::new(reader);
    let mut out_files = Vec::new();
    let mut bytes_done = 0u64;
    let mut files_done = 0usize;
    let mut buf = vec![0u8; BUF_SZ];
    for item in ar.entries()? {
        if cancel.load(Ordering::Relaxed) { return Err(anyhow!("Cancelled")); }
        if files_done >= MAX_ARCHIVE_ENTRIES {
            return Err(anyhow!("TAR archive exceeds max entry count ({MAX_ARCHIVE_ENTRIES})"));
        }
        let mut entry = item?;
        let raw_p = entry.path()?.to_string_lossy().replace('\\', "/");
        let norm = normalize_archive_name(&raw_p);
        let Some(target) = safe_join_extract(dest_dir, &norm) else { continue };
        if entry.header().entry_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else {
            if let Some(p) = target.parent() { fs::create_dir_all(p)?; }
            let out = File::create(&target)?;
            let _ = out.set_len(entry.size());
            let mut bw = BufWriter::with_capacity(BUF_SZ, out);
            loop {
                if cancel.load(Ordering::Relaxed) {
                    drop(bw);
                    let _ = fs::remove_file(&target);
                    return Err(anyhow!("Cancelled"));
                }
                let n = entry.read(&mut buf)?;
                if n == 0 { break; }
                bytes_done = bytes_done.saturating_add(n as u64);
                if bytes_done > MAX_ARCHIVE_UNCOMPRESSED_BYTES {
                    drop(bw);
                    let _ = fs::remove_file(&target);
                    return Err(anyhow!("TAR archive exceeds max uncompressed size limit"));
                }
                bw.write_all(&buf[..n])?;
            }
            bw.flush()?;
            files_done += 1;
            out_files.push(target);
            if let Some(cb) = &on_progress {
                cb(ExtractProgress { bytes_done, bytes_total: 0, files_done, files_total: 0, current: norm });
            }
        }
    }
    Ok(out_files)
}

fn collect_split_volumes(first: &Path) -> Vec<PathBuf> {
    let name = first.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let stem = name.strip_suffix(".001").unwrap_or(name);
    let parent = first.parent().unwrap_or_else(|| Path::new("."));
    let mut vols = Vec::new();
    for i in 1..=999 {
        let p = parent.join(format!("{stem}.{i:03}"));
        if p.is_file() { vols.push(p); } else { break; }
    }
    vols
}

fn merge_split_volumes(first: &Path, dest_dir: &Path, cancel: &AtomicBool) -> Result<PathBuf> {
    let vols = collect_split_volumes(first);
    if vols.is_empty() { return Err(anyhow!("No split volumes found")); }
    let fname = first.file_name().and_then(|n| n.to_str()).unwrap_or("merged.bin");
    let out_name = fname.strip_suffix(".001").unwrap_or(fname);
    let out_path = dest_dir.join(out_name);
    let mut out = BufWriter::with_capacity(BUF_SZ, File::create(&out_path)?);
    let mut buf = vec![0u8; BUF_SZ];
    for v in vols {
        let mut f = File::open(&v)?;
        loop {
            if cancel.load(Ordering::Relaxed) { return Err(anyhow!("Cancelled")); }
            let n = f.read(&mut buf)?;
            if n == 0 { break; }
            out.write_all(&buf[..n])?;
        }
    }
    out.flush()?;
    Ok(out_path)
}

fn delete_split_volumes(first: &Path) {
    for v in collect_split_volumes(first) {
        let _ = fs::remove_file(v);
    }
}

fn delete_companion_rar_volumes(first: &Path) {
    let name = first.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
    let Some(parent) = first.parent() else { return };
    if name.ends_with(".part1.rar") || name.ends_with(".part01.rar") || name.ends_with(".part001.rar") {
        let stem = strip_archive_extensions(first.file_name().and_then(|n| n.to_str()).unwrap_or(""));
        if let Ok(rd) = fs::read_dir(parent) {
            for e in rd.flatten() {
                let p = e.path();
                let en = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
                if en.starts_with(&stem.to_ascii_lowercase()) && en.contains(".part") && en.ends_with(".rar") {
                    let _ = fs::remove_file(p);
                }
            }
        }
    }
}
