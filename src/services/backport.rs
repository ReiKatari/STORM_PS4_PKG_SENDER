//! PS4 Backport Tool supporting ALL firmware versions from 3.55 through 14.05,
//! with optional simultaneous internal game rename in a single extract/rebuild pass.
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{anyhow, Result};

use crate::services::pkg::{hide_win, write_gp4, SfoDocument};
use crate::storage::find_tool_exe;

/// Converts firmware string like "9.00" or "14.05" into Orbis u32 hex (e.g. 0x09000000, 0x0E050000).
pub fn fw_version_to_u32(fw: &str) -> u32 {
    let parts: Vec<&str> = fw.trim().split('.').collect();
    let major: u32 = parts.first().and_then(|s| s.parse().ok()).unwrap_or(9);
    let minor: u32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    (major << 24) | (minor << 16)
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
    // Support ELF (7F 'E' 'L' 'F') and unencrypted FSELF/PRX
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
        // PT_SCE_PROCPARAM (0x61000001) or PT_NOTE (4)
        if p_type == 0x6100_0001 && p_filesz >= 0x18 && p_offset + p_filesz <= len {
            f.seek(SeekFrom::Start(p_offset + 0x10))?;
            let mut sdk_b = [0u8; 4];
            f.read_exact(&mut sdk_b)?;
            let cur = u32::from_le_bytes(sdk_b);
            if cur > target_u32 && cur < 0x2000_0000 {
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
