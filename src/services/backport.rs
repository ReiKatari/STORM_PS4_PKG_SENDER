//! PS4 Backport Tool supporting ALL firmware versions from 3.55 through 14.05,
//! genuine Sony Orbis BCD encoding, base PKG passcode extraction, multi-firmware
//! batch backporting, and optional simultaneous internal game rename.
use std::cmp::Ordering;
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{anyhow, Result};
use regex::Regex;

use crate::services::pkg::{hide_win, write_gp4, SfoDocument};
use crate::storage::find_tool_exe;

#[inline]
fn to_bcd(n: u32) -> u32 {
    let clamped = n.min(99);
    ((clamped / 10) << 4) | (clamped % 10)
}

/// Converts firmware string like "5.05", "9.00", "11.00", or "14.05" into genuine Sony Orbis BCD u32
/// (e.g. 0x05050000, 0x09000000, 0x11000000, 0x14050000).
pub fn fw_version_to_u32(fw: &str) -> u32 {
    let (major, minor) = parse_fw_tuple(fw);
    (to_bcd(major) << 24) | (to_bcd(minor) << 16)
}

/// Parse firmware string into numeric (major, minor) tuple.
pub fn parse_fw_tuple(fw: &str) -> (u32, u32) {
    let clean = fw.trim().trim_start_matches(|c: char| !c.is_ascii_digit());
    let mut parts = clean.split('.');
    let maj_s = parts.next().unwrap_or("0");
    let min_s = parts.next().unwrap_or("0");
    let major: u32 = maj_s
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse()
        .unwrap_or(0);
    let mut min_digits: String = min_s.chars().take_while(|c| c.is_ascii_digit()).collect();
    if min_digits.len() == 1 {
        min_digits.push('0');
    } else if min_digits.len() > 2 {
        min_digits.truncate(2);
    }
    let minor: u32 = min_digits.parse().unwrap_or(0);
    (major, minor)
}

/// Numerically compare two PS4 firmware strings (e.g. "11.00" > "9.00").
pub fn compare_fw(a: &str, b: &str) -> Ordering {
    parse_fw_tuple(a).cmp(&parse_fw_tuple(b))
}

/// Parse app version string (e.g. "01.26", "6.05", "1.9") into numeric tuple.
pub fn parse_ver_tuple(v: &str) -> Vec<u32> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .filter_map(|p| {
            let digits: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.is_empty() { None } else { digits.parse::<u32>().ok() }
        })
        .collect()
}

/// Numerically compare two PS4 app/patch version strings.
pub fn compare_app_ver(a: &str, b: &str) -> Ordering {
    let pa = parse_ver_tuple(a);
    let pb = parse_ver_tuple(b);
    let len = pa.len().max(pb.len());
    for i in 0..len {
        let va = pa.get(i).copied().unwrap_or(0);
        let vb = pb.get(i).copied().unwrap_or(0);
        if va != vb {
            return va.cmp(&vb);
        }
    }
    Ordering::Equal
}

/// Extract 32-character passcode from a base game FPKG using `orbis-pub-cmd.exe img_info`.
pub fn extract_passcode_from_base_pkg(base_pkg: &Path) -> Result<String> {
    if !base_pkg.is_file() {
        return Err(anyhow!("Base PKG file not found: {}", base_pkg.display()));
    }
    let cmd_exe = find_tool_exe("orbis-pub-cmd.exe")
        .ok_or_else(|| anyhow!("tools/orbis-pub-cmd.exe not found"))?;
    let mut cmd = Command::new(&cmd_exe);
    hide_win(&mut cmd);
    cmd.args(["img_info"]).arg(base_pkg);
    let out = cmd.output()?;
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let re = Regex::new(r"(?i)Passcode\s*:\s*([A-Za-z0-9]{32})")?;
    if let Some(caps) = re.captures(&combined) {
        return Ok(caps[1].to_string());
    }
    Err(anyhow!("Passcode not found in PKG info (verify this is an FPKG base game)"))
}

/// Patch ELF/SELF note firmware requirements (SDK_VER / PS4 FW note) in-place.
pub fn patch_elf_firmware(file_path: &Path, target_fw: &str) -> Result<usize> {
    let target_u32 = fw_version_to_u32(target_fw);
    let mut f = OpenOptions::new().read(true).write(true).open(file_path)?;
    let len = f.metadata()?.len();
    if len < 64 || len > 512 * 1024 * 1024 {
        return Ok(0);
    }

    let mut hdr = [0u8; 64];
    f.read_exact(&mut hdr)?;
    let is_elf = &hdr[0..4] == b"\x7FELF";
    if !is_elf {
        return Ok(0);
    }

    let phoff = u64::from_le_bytes(hdr[32..40].try_into().unwrap_or([0; 8]));
    let phentsize = u16::from_le_bytes(hdr[54..56].try_into().unwrap_or([0; 2])) as u64;
    let phnum = u16::from_le_bytes(hdr[56..58].try_into().unwrap_or([0; 2])) as usize;
    if phentsize < 56 || phnum == 0 || phnum > 128 {
        return Ok(0);
    }

    let mut patches = 0usize;
    for i in 0..phnum {
        let off = phoff + (i as u64) * phentsize;
        if off + 56 > len { break; }
        f.seek(SeekFrom::Start(off))?;
        let mut ph = [0u8; 56];
        f.read_exact(&mut ph)?;
        let p_type = u32::from_le_bytes(ph[0..4].try_into()?);
        let p_offset = u64::from_le_bytes(ph[8..16].try_into()?);
        let p_filesz = u64::from_le_bytes(ph[32..40].try_into()?);
        // PT_SCE_PROCPARAM (0x61000001)
        if p_type == 0x6100_0001 && p_filesz >= 0x18 && p_offset + p_filesz <= len {
            f.seek(SeekFrom::Start(p_offset + 0x10))?;
            let mut sdk_b = [0u8; 4];
            f.read_exact(&mut sdk_b)?;
            let cur = u32::from_le_bytes(sdk_b);
            if cur > target_u32 && cur < 0x2500_0000 {
                f.seek(SeekFrom::Start(p_offset + 0x10))?;
                f.write_all(&target_u32.to_le_bytes())?;
                patches += 1;
            }
        }
    }
    Ok(patches)
}

pub fn backport_pkg(
    pkg_path: &Path,
    target_fw: &str,
    out_dir: &Path,
    passcode: &str,
    optional_new_title: Option<&str>,
    cleanup_temp: bool,
) -> Result<(PathBuf, usize)> {
    let cmd_exe = find_tool_exe("orbis-pub-cmd.exe")
        .ok_or_else(|| anyhow!("tools/orbis-pub-cmd.exe not found"))?;
    let work_dir = std::env::temp_dir().join(format!("storm_bp_{}_{}", target_fw.replace('.', "_"), rand::random::<u64>()));
    fs::create_dir_all(&work_dir)?;
    fs::create_dir_all(out_dir)?;

    let pass = if passcode.len() == 32 { passcode } else { "00000000000000000000000000000000" };
    let mut ex = Command::new(&cmd_exe);
    hide_win(&mut ex);
    ex.args(["img_extract", "--passcode", pass]).arg(pkg_path).arg(&work_dir);
    let out = ex.output()?;
    if !out.status.success() {
        let mut ex2 = Command::new(&cmd_exe);
        hide_win(&mut ex2);
        ex2.args(["img_extract", "--no_passcode"]).arg(pkg_path).arg(&work_dir);
        let _ = ex2.output()?;
    }

    let sc0 = work_dir.join("Sc0");
    let sce_sys = work_dir.join("sce_sys");
    if sc0.exists() && !sce_sys.exists() { let _ = fs::rename(&sc0, &sce_sys); }
    let img0 = work_dir.join("Image0");
    if img0.exists() {
        for e in fs::read_dir(&img0)?.flatten() {
            let dst = work_dir.join(e.file_name());
            if !dst.exists() { let _ = fs::rename(e.path(), dst); }
        }
        let _ = fs::remove_dir_all(&img0);
    }

    let sfo_path = sce_sys.join("param.sfo");
    if !sfo_path.is_file() {
        if cleanup_temp { let _ = fs::remove_dir_all(&work_dir); }
        return Err(anyhow!("Extraction failed or invalid passcode (param.sfo missing)"));
    }

    let sfo_bytes = fs::read(&sfo_path)?;
    let mut doc = SfoDocument::parse(&sfo_bytes)?;
    let ver_u32 = fw_version_to_u32(target_fw);
    doc.set_int("PUBTOOL_VER", ver_u32);
    doc.set_int("SDK_VER", ver_u32);
    doc.set_int("SYSTEM_VER", ver_u32);
    if let Some(nt) = optional_new_title {
        if !nt.trim().is_empty() {
            doc.rename_all_titles(nt.trim(), false);
        }
    }
    let cid = doc.get_str("CONTENT_ID");
    let cat = doc.get_str("CATEGORY").to_ascii_lowercase();
    fs::write(&sfo_path, doc.serialize(None)?)?;

    let mut patch_count = 0usize;
    for entry in walkdir::WalkDir::new(&work_dir).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() { continue; }
        let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if fname == "eboot.bin" || fname.ends_with(".prx") || fname.ends_with(".sprx") || fname.ends_with(".self") {
            patch_count += patch_elf_firmware(entry.path(), target_fw).unwrap_or(0);
        }
    }

    let gp4_path = work_dir.join("project.gp4");
    write_gp4(&work_dir, &gp4_path, &cid, &cat)?;

    let out_name = format!("{}-BP-{}.pkg", if cid.is_empty() { "PACKAGE" } else { &cid }, target_fw);
    let out_pkg = out_dir.join(out_name);

    let mut build = Command::new(&cmd_exe);
    hide_win(&mut build);
    build.args(["img_create", "--no_progress_bar"]).arg(&gp4_path).arg(&out_pkg);
    let bout = build.output()?;
    if cleanup_temp { let _ = fs::remove_dir_all(&work_dir); }

    if !bout.status.success() || !out_pkg.exists() {
        return Err(anyhow!("Backport build failed: {}", String::from_utf8_lossy(&bout.stderr)));
    }
    Ok((out_pkg, patch_count))
}

/// Batch backport a single PKG for multiple target firmwares (e.g. user's "My List").
pub fn backport_pkg_multi(
    pkg_path: &Path,
    target_fws: &[String],
    out_dir: &Path,
    passcode: &str,
    optional_new_title: Option<&str>,
    cleanup_temp: bool,
) -> Result<Vec<(String, PathBuf, usize)>> {
    if target_fws.is_empty() {
        return Err(anyhow!("Target firmware list is empty"));
    }
    let mut results = Vec::new();
    for fw in target_fws {
        let trimmed = fw.trim();
        if trimmed.is_empty() { continue; }
        let (out_pkg, patches) = backport_pkg(pkg_path, trimmed, out_dir, passcode, optional_new_title, cleanup_temp)?;
        results.push((trimmed.to_string(), out_pkg, patches));
    }
    Ok(results)
}
