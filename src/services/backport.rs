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

use crate::services::pkg::{generate_gp4, hide_win, merge_extracted_pkg_dirs, SfoDocument};
use crate::storage::find_tool_exe;

struct TempDirGuard {
    path: PathBuf,
    cleanup: bool,
}

impl TempDirGuard {
    fn new(path: PathBuf, cleanup: bool) -> Self {
        Self { path, cleanup }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        if self.cleanup && self.path.exists() {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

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

fn is_valid_orbis_bcd_sdk(val: u32) -> bool {
    if val < 0x0100_0000 || val >= 0x2500_0000 {
        return false;
    }
    let b3 = (val >> 24) & 0xFF;
    let b2 = (val >> 16) & 0xFF;
    let b1 = (val >> 8) & 0xFF;
    let b0 = val & 0xFF;
    (b3 >> 4) <= 9
        && (b3 & 0xF) <= 9
        && (b2 >> 4) <= 9
        && (b2 & 0xF) <= 9
        && (b1 == 0 || ((b1 >> 4) <= 9 && (b1 & 0xF) <= 9))
        && (b0 == 0 || ((b0 >> 4) <= 9 && (b0 & 0xF) <= 9))
}

/// Scans an ELF PT_NOTE (p_type == 4) slice for "PlayStation 4" / "SCE" notes (n_type == 1)
/// and downgrades any Orbis BCD SDK version > target_u32 down to target_u32.
fn patch_pt_note_slice(buf: &mut [u8], p_offset: usize, p_filesz: usize, target_u32: u32) -> usize {
    let end = p_offset.saturating_add(p_filesz).min(buf.len());
    let mut cur = p_offset;
    let mut patches = 0usize;
    while cur.saturating_add(12) <= end {
        let n_namesz = u32::from_le_bytes(buf[cur..cur + 4].try_into().unwrap_or([0; 4])) as usize;
        let n_descsz = u32::from_le_bytes(buf[cur + 4..cur + 8].try_into().unwrap_or([0; 4])) as usize;
        let n_type = u32::from_le_bytes(buf[cur + 8..cur + 12].try_into().unwrap_or([0; 4]));
        let name_start = cur + 12;
        let name_end = name_start.saturating_add(n_namesz);
        let desc_start = (name_end + 3) & !3;
        let desc_end = desc_start.saturating_add(n_descsz);
        if desc_end > end {
            break;
        }
        let name_str = String::from_utf8_lossy(&buf[name_start..name_end]);
        let name_clean = name_str.trim_matches('\0');
        if (name_clean.contains("PlayStation 4") || name_clean.eq_ignore_ascii_case("SCE"))
            && n_type == 1
        {
            // Sony Orbis SDK note stores version fields only in the first 1-2 u32 words (offset 0 and optional 4)
            let max_words = if n_descsz <= 16 { 2 } else { 1 };
            for w in 0..max_words {
                let off = desc_start + w * 4;
                if off.saturating_add(4) > desc_end {
                    break;
                }
                let word = u32::from_le_bytes(buf[off..off + 4].try_into().unwrap_or([0; 4]));
                if word > target_u32 && is_valid_orbis_bcd_sdk(word) {
                    buf[off..off + 4].copy_from_slice(&target_u32.to_le_bytes());
                    patches += 1;
                }
            }
        }
        let next = (desc_end + 3) & !3;
        if next <= cur {
            break;
        }
        cur = next;
    }
    patches
}

/// Patch ELF64 bytes in memory for PT_SCE_PROCPARAM (0x61000001), PT_SCE_MODULE_PARAM (0x61000002),
/// and PT_NOTE (p_type == 4).
pub fn patch_elf_bytes_in_memory(buf: &mut [u8], target_u32: u32) -> usize {
    if buf.len() < 64 || &buf[0..4] != b"\x7FELF" {
        return 0;
    }
    let len = buf.len();
    let phoff = u64::from_le_bytes(buf[32..40].try_into().unwrap_or([0; 8])) as usize;
    let phentsize = u16::from_le_bytes(buf[54..56].try_into().unwrap_or([0; 2])) as usize;
    let phnum = u16::from_le_bytes(buf[56..58].try_into().unwrap_or([0; 2])) as usize;
    if phentsize < 56 || phnum == 0 || phnum > 128 {
        return 0;
    }
    let mut patches = 0usize;
    for i in 0..phnum {
        let off = phoff.saturating_add(i.saturating_mul(phentsize));
        if off + 56 > len { break; }
        let p_type = u32::from_le_bytes(buf[off..off + 4].try_into().unwrap_or([0; 4]));
        let p_offset = u64::from_le_bytes(buf[off + 8..off + 16].try_into().unwrap_or([0; 8])) as usize;
        let p_filesz = u64::from_le_bytes(buf[off + 32..off + 40].try_into().unwrap_or([0; 8])) as usize;
        if p_type == 0x6100_0001 && p_filesz >= 0x18 && p_offset.saturating_add(p_filesz) <= len {
            let cur = u32::from_le_bytes(buf[p_offset + 0x10..p_offset + 0x14].try_into().unwrap_or([0; 4]));
            if cur > target_u32 && cur < 0x2500_0000 {
                buf[p_offset + 0x10..p_offset + 0x14].copy_from_slice(&target_u32.to_le_bytes());
                patches += 1;
            }
        } else if p_type == 0x6100_0002 && p_filesz >= 0x14 && p_offset.saturating_add(p_filesz) <= len {
            let cur = u32::from_le_bytes(buf[p_offset + 0x0C..p_offset + 0x10].try_into().unwrap_or([0; 4]));
            if cur > target_u32 && cur < 0x2500_0000 {
                buf[p_offset + 0x0C..p_offset + 0x10].copy_from_slice(&target_u32.to_le_bytes());
                patches += 1;
            }
        } else if p_type == 4 && p_filesz >= 12 && p_offset.saturating_add(p_filesz) <= len {
            patches += patch_pt_note_slice(buf, p_offset, p_filesz, target_u32);
        }
    }
    patches
}

/// Patch ELF, Retail SELF (`SCE\0`), or PS4 Fake SELF (`4F 15 3D 1D`) firmware requirements
/// (SDK_VER / PROCPARAM / MODULE_PARAM / PT_NOTE).
pub fn patch_elf_firmware(file_path: &Path, target_fw: &str) -> Result<usize> {
    let target_u32 = fw_version_to_u32(target_fw);
    let len = fs::metadata(file_path)?.len();
    if len < 64 || len > 512 * 1024 * 1024 {
        return Ok(0);
    }

    let mut hdr = [0u8; 64];
    {
        let mut f = fs::File::open(file_path)?;
        f.read_exact(&mut hdr)?;
    }

    let is_elf = &hdr[0..4] == b"\x7FELF";
    let is_fself = &hdr[0..4] == &[0x4F, 0x15, 0x3D, 0x1D];
    let is_retail_self = &hdr[0..4] == b"SCE\0";
    if !is_elf && !is_fself && !is_retail_self {
        return Ok(0);
    }

    if is_elf {
        let mut buf = fs::read(file_path)?;
        let patches = patch_elf_bytes_in_memory(&mut buf, target_u32);
        if patches > 0 {
            fs::write(file_path, &buf)?;
        }
        return Ok(patches);
    }

    // Fake SELF (4F 15 3D 1D) container handling:
    // 1. Try direct in-place patching of uncompressed segment entries + embedded ELF headers
    let mut patches = 0usize;
    let mut needs_unfself = is_retail_self;
    if is_fself {
        let mut f = OpenOptions::new().read(true).write(true).open(file_path)?;
        let num_segs = u16::from_le_bytes(hdr[0x18..0x1A].try_into().unwrap_or([0; 2])) as usize;
        if num_segs > 0 && num_segs <= 64 {
            let mut seg_tbl = vec![0u8; num_segs * 32];
            f.seek(SeekFrom::Start(0x20))?;
            if f.read_exact(&mut seg_tbl).is_ok() {
                let elf_hdr_off = 0x20u64 + (num_segs as u64) * 32;
                if elf_hdr_off + 64 <= len {
                    let mut ehdr = [0u8; 64];
                    f.seek(SeekFrom::Start(elf_hdr_off))?;
                    if f.read_exact(&mut ehdr).is_ok() && &ehdr[0..4] == b"\x7FELF" {
                        let phoff = u64::from_le_bytes(ehdr[32..40].try_into().unwrap_or([0; 8]));
                        let phentsize = u16::from_le_bytes(ehdr[54..56].try_into().unwrap_or([0; 2])) as u64;
                        let phnum = u16::from_le_bytes(ehdr[56..58].try_into().unwrap_or([0; 2])) as usize;
                        // Patch embedded ELF segment payloads where uncompressed SELF segment maps them
                        for i in 0..phnum.min(64) {
                            let ph_abs = elf_hdr_off + phoff + (i as u64) * phentsize;
                            if ph_abs + 56 > len { break; }
                            let mut ph = [0u8; 56];
                            f.seek(SeekFrom::Start(ph_abs))?;
                            if f.read_exact(&mut ph).is_err() { break; }
                            let p_type = u32::from_le_bytes(ph[0..4].try_into().unwrap_or([0; 4]));
                            if p_type != 0x6100_0001 && p_type != 0x6100_0002 && p_type != 4 {
                                continue;
                            }
                            let sdk_rel = if p_type == 0x6100_0001 { 0x10u64 } else if p_type == 0x6100_0002 { 0x0Cu64 } else { 0u64 };
                            for s in 0..num_segs {
                                let row = &seg_tbl[s * 32..(s + 1) * 32];
                                let s_flags = u64::from_le_bytes(row[0..8].try_into().unwrap_or([0; 8]));
                                let is_blocked = (s_flags & 0x800) != 0;
                                let is_encrypted = (s_flags & 0x2) != 0;
                                let is_compressed = (s_flags & 0x8) != 0;
                                let seg_id = ((s_flags >> 20) & 0xFFF) as usize;
                                let s_off = u64::from_le_bytes(row[8..16].try_into().unwrap_or([0; 8]));
                                let s_filesz = u64::from_le_bytes(row[16..24].try_into().unwrap_or([0; 8]));
                                if seg_id == i && is_blocked {
                                    if is_encrypted || is_compressed {
                                        needs_unfself = true;
                                        continue;
                                    }
                                    if p_type == 4 && s_filesz >= 12 && s_filesz <= 1024 * 1024 && s_off.checked_add(s_filesz).map(|e| e <= len).unwrap_or(false) {
                                        let mut note_buf = vec![0u8; s_filesz as usize];
                                        f.seek(SeekFrom::Start(s_off))?;
                                        if f.read_exact(&mut note_buf).is_ok() {
                                            let note_len = note_buf.len();
                                            let np = patch_pt_note_slice(&mut note_buf, 0, note_len, target_u32);
                                            if np > 0 {
                                                f.seek(SeekFrom::Start(s_off))?;
                                                f.write_all(&note_buf)?;
                                                patches += np;
                                            }
                                        }
                                    } else if (p_type == 0x6100_0001 || p_type == 0x6100_0002) && s_filesz >= sdk_rel + 4 && s_off.checked_add(sdk_rel + 4).map(|e| e <= len).unwrap_or(false) {
                                        f.seek(SeekFrom::Start(s_off + sdk_rel))?;
                                        let mut cur_b = [0u8; 4];
                                        if f.read_exact(&mut cur_b).is_ok() {
                                            let cur = u32::from_le_bytes(cur_b);
                                            if cur > target_u32 && cur < 0x2500_0000 {
                                                f.seek(SeekFrom::Start(s_off + sdk_rel))?;
                                                f.write_all(&target_u32.to_le_bytes())?;
                                                patches += 1;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Fallback: unwrap ONLY encrypted/compressed or retail SELF using tools/unfself.exe
    // Never overwrite an already-valid uncompressed FSELF whose SDK was already <= target_fw (patches == 0).
    if needs_unfself {
        if let Some(unfself_exe) = find_tool_exe("unfself.exe") {
            let tmp_elf = file_path.with_extension("storm_unfself.elf");
            let mut cmd = Command::new(&unfself_exe);
            hide_win(&mut cmd);
            cmd.arg(file_path).arg(&tmp_elf);
            let out = cmd.output();
            if let Ok(o) = out {
                if o.status.success() && tmp_elf.is_file() {
                    if let Ok(mut elf_buf) = fs::read(&tmp_elf) {
                        let p = patch_elf_bytes_in_memory(&mut elf_buf, target_u32);
                        if p > 0 {
                            let _ = fs::write(file_path, &elf_buf);
                            patches = p;
                        }
                    }
                }
            }
            let _ = fs::remove_file(&tmp_elf);
        }
    }

    Ok(patches)
}

/// Re-marry an Update FPKG to a Base Game FPKG (extracts Base passcode + keystone,
/// injects Base keystone into Update, rebuilds Update with matching passcode to prevent CE-36434-0).
pub fn remarry_update_to_base(
    base_pkg: &Path,
    update_pkg: &Path,
    out_dir: &Path,
    passcode_override: &str,
) -> Result<PathBuf> {
    remarry_update_to_base_with_passcodes(base_pkg, update_pkg, out_dir, passcode_override, "")
}

pub fn remarry_update_to_base_with_passcodes(
    base_pkg: &Path,
    update_pkg: &Path,
    out_dir: &Path,
    base_passcode_override: &str,
    update_passcode_override: &str,
) -> Result<PathBuf> {
    let cmd_exe = find_tool_exe("orbis-pub-cmd.exe")
        .ok_or_else(|| anyhow!("tools/orbis-pub-cmd.exe not found"))?;
    let base_passcode = if base_passcode_override.trim().len() == 32 {
        base_passcode_override.trim().to_string()
    } else {
        extract_passcode_from_base_pkg(base_pkg).unwrap_or_else(|_| "00000000000000000000000000000000".to_string())
    };
    let extract_passcode = if update_passcode_override.trim().len() == 32 {
        update_passcode_override.trim().to_string()
    } else {
        base_passcode.clone()
    };
    let base_keystone = crate::services::pkg::extract_pkg_keystone(base_pkg)
        .map_err(|e| anyhow!("Cannot remarry without Base PKG keystone (saves would break / CE-36434-0): {e}"))?;
    if base_keystone.is_empty() {
        return Err(anyhow!("Base PKG keystone is empty - aborting remarry"));
    }

    let work_dir = std::env::temp_dir().join(format!("storm_remarry_{}", rand::random::<u64>()));
    fs::create_dir_all(&work_dir)?;
    let _guard = TempDirGuard::new(work_dir.clone(), true);
    fs::create_dir_all(out_dir)?;

    let mut ex = Command::new(&cmd_exe);
    hide_win(&mut ex);
    ex.args(["img_extract", "--passcode", &extract_passcode]).arg(update_pkg).arg(&work_dir);
    let out = ex.output()?;
    let mut extracted_ok = out.status.success();
    if !extracted_ok && extract_passcode != "00000000000000000000000000000000" {
        let mut ex2 = Command::new(&cmd_exe);
        hide_win(&mut ex2);
        ex2.args(["img_extract", "--passcode", "00000000000000000000000000000000"]).arg(update_pkg).arg(&work_dir);
        let out2 = ex2.output()?;
        extracted_ok = out2.status.success();
    }
    if !extracted_ok {
        return Err(anyhow!(
            "orbis-pub-cmd.exe failed to extract Update PKG (verify update passcode): {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }

    merge_extracted_pkg_dirs(&work_dir)?;
    let sce_sys = work_dir.join("sce_sys");
    let sfo_path = sce_sys.join("param.sfo");
    if !sfo_path.is_file() {
        return Err(anyhow!("Update extraction failed (param.sfo missing - verify Update FPKG passcode)"));
    }
    fs::create_dir_all(&sce_sys)?;
    fs::write(sce_sys.join("keystone"), base_keystone)?;

    let mut doc = SfoDocument::parse(&fs::read(&sfo_path)?)?;
    doc.normalize_for_orbis_build();
    let cid = doc.get_str("CONTENT_ID");
    let cat = doc.get_str("CATEGORY").to_ascii_lowercase();
    fs::write(&sfo_path, doc.serialize(None)?)?;

    let gp4_path = work_dir.join("project.gp4");
    generate_gp4(&work_dir, &gp4_path, &cid, &cat)?;
    apply_passcode_to_gp4(&gp4_path, &base_passcode);

    let safe_cid: String = cid
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let out_name = format!("{}-REMARRIED.pkg", if safe_cid.is_empty() { "UPDATE" } else { &safe_cid });
    let out_pkg = out_dir.join(out_name);
    let mut build = Command::new(&cmd_exe);
    hide_win(&mut build);
    build.args(["img_create", "--no_progress_bar"]).arg(&gp4_path).arg(&out_pkg);
    let bout = build.output()?;
    if !bout.status.success() || !out_pkg.exists() {
        return Err(anyhow!("Remarry build failed: {}", String::from_utf8_lossy(&bout.stderr)));
    }
    Ok(out_pkg)
}

fn patch_pubtoolinfo_sdk_ver(doc: &mut SfoDocument, ver_u32: u32) {
    let pti = doc.get_str("PUBTOOLINFO");
    if pti.is_empty() {
        return;
    }
    let hex_ver = format!("{ver_u32:08x}");
    static SDK_VER_RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let re = SDK_VER_RE.get_or_init(|| Regex::new(r"(?i)sdk_ver=[0-9a-f]+").unwrap());
    let updated = if re.is_match(&pti) {
        re.replace(&pti, format!("sdk_ver={hex_ver}")).into_owned()
    } else {
        pti
    };
    doc.set_str("PUBTOOLINFO", &updated, false);
}

fn apply_passcode_to_gp4(gp4_path: &Path, passcode: &str) {
    if passcode.len() != 32 {
        return;
    }
    if let Ok(gp4_txt) = fs::read_to_string(gp4_path) {
        let patched = gp4_txt.replace(
            "passcode=\"00000000000000000000000000000000\"",
            &format!("passcode=\"{passcode}\""),
        );
        let _ = fs::write(gp4_path, patched);
    }
}

pub fn sanitize_fw_segment(fw: &str) -> String {
    let cleaned: String = fw
        .trim()
        .chars()
        .map(|c| if c == '.' { '_' } else { c })
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if cleaned.is_empty() { "fw".to_string() } else { cleaned }
}

pub fn backport_pkg_with_progress<F>(
    pkg_path: &Path,
    target_fw: &str,
    out_dir: &Path,
    passcode: &str,
    optional_new_title: Option<&str>,
    cleanup_temp: bool,
    on_progress: F,
) -> Result<(PathBuf, usize)>
where
    F: Fn(u8, &str),
{
    let cmd_exe = find_tool_exe("orbis-pub-cmd.exe")
        .ok_or_else(|| anyhow!("tools/orbis-pub-cmd.exe not found"))?;
    let safe_fw = sanitize_fw_segment(target_fw);
    let work_dir = std::env::temp_dir().join(format!("storm_bp_{}_{}", safe_fw, rand::random::<u64>()));
    fs::create_dir_all(&work_dir)?;
    let _guard = TempDirGuard::new(work_dir.clone(), cleanup_temp);
    fs::create_dir_all(out_dir)?;

    on_progress(10, "extracting");
    let pass = if passcode.len() == 32 { passcode } else { "00000000000000000000000000000000" };
    let mut ex = Command::new(&cmd_exe);
    hide_win(&mut ex);
    ex.args(["img_extract", "--passcode", pass]).arg(pkg_path).arg(&work_dir);
    let out = ex.output()?;
    let mut extract_diag = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if !out.status.success() {
        let mut ex2 = Command::new(&cmd_exe);
        hide_win(&mut ex2);
        ex2.args(["img_extract", "--no_passcode"]).arg(pkg_path).arg(&work_dir);
        let out2 = ex2.output()?;
        extract_diag.push_str(&format!(
            "\n--no_passcode:\n{}\n{}",
            String::from_utf8_lossy(&out2.stdout),
            String::from_utf8_lossy(&out2.stderr)
        ));
    }

    merge_extracted_pkg_dirs(&work_dir)?;
    let sce_sys = work_dir.join("sce_sys");
    let sfo_path = sce_sys.join("param.sfo");
    if !sfo_path.is_file() {
        if cleanup_temp { let _ = fs::remove_dir_all(&work_dir); }
        let detail = extract_diag.trim().lines().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" | ");
        return Err(anyhow!("Extraction failed or invalid passcode (param.sfo missing): {detail}"));
    }

    on_progress(45, "patching_sfo");
    let sfo_bytes = fs::read(&sfo_path)?;
    let mut doc = SfoDocument::parse(&sfo_bytes)?;
    let ver_u32 = fw_version_to_u32(target_fw);
    doc.set_int("PUBTOOL_VER", ver_u32);
    doc.set_int("SDK_VER", ver_u32);
    doc.set_int("SYSTEM_VER", ver_u32);
    patch_pubtoolinfo_sdk_ver(&mut doc, ver_u32);
    if let Some(nt) = optional_new_title {
        if !nt.trim().is_empty() {
            doc.rename_all_titles(nt.trim(), false);
        }
    }
    doc.normalize_for_orbis_build();
    let cid = doc.get_str("CONTENT_ID");
    let cat = doc.get_str("CATEGORY").to_ascii_lowercase();
    fs::write(&sfo_path, doc.serialize(None)?)?;

    on_progress(65, "patching_elf");
    let mut patch_count = 0usize;
    for entry in walkdir::WalkDir::new(&work_dir).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() { continue; }
        let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if fname == "eboot.bin" || fname.ends_with(".prx") || fname.ends_with(".sprx") || fname.ends_with(".self") || fname.ends_with(".elf") {
            patch_count += patch_elf_firmware(entry.path(), target_fw).unwrap_or(0);
        }
    }

    on_progress(80, "generating_gp4");
    let gp4_path = work_dir.join("project.gp4");
    generate_gp4(&work_dir, &gp4_path, &cid, &cat)?;
    apply_passcode_to_gp4(&gp4_path, pass);

    on_progress(92, "building_pkg");
    let safe_cid: String = cid
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let safe_fw: String = target_fw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-')
        .collect();
    let out_name = format!(
        "{}-BP-{}.pkg",
        if safe_cid.is_empty() { "PACKAGE" } else { &safe_cid },
        if safe_fw.is_empty() { "9.00" } else { &safe_fw }
    );
    let out_pkg = out_dir.join(out_name);

    let mut build = Command::new(&cmd_exe);
    hide_win(&mut build);
    build.args(["img_create", "--no_progress_bar"]).arg(&gp4_path).arg(&out_pkg);
    let bout = build.output()?;
    if cleanup_temp { let _ = fs::remove_dir_all(&work_dir); }

    if !bout.status.success() || !out_pkg.exists() {
        return Err(anyhow!("Backport build failed: {}", String::from_utf8_lossy(&bout.stderr)));
    }
    on_progress(100, "done");
    Ok((out_pkg, patch_count))
}

pub fn backport_pkg(
    pkg_path: &Path,
    target_fw: &str,
    out_dir: &Path,
    passcode: &str,
    optional_new_title: Option<&str>,
    cleanup_temp: bool,
) -> Result<(PathBuf, usize)> {
    backport_pkg_with_progress(pkg_path, target_fw, out_dir, passcode, optional_new_title, cleanup_temp, |_, _| {})
}

/// Fast extract-once batch backport for multiple target firmwares (reuses extracted assets).
pub fn backport_pkg_multi_with_progress<F>(
    pkg_path: &Path,
    target_fws: &[String],
    out_dir: &Path,
    passcode: &str,
    optional_new_title: Option<&str>,
    cleanup_temp: bool,
    on_progress: F,
) -> Result<Vec<(String, PathBuf, usize)>>
where
    F: Fn(u8, &str),
{
    let clean_fws: Vec<String> = target_fws.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if clean_fws.is_empty() {
        return Err(anyhow!("Target firmware list is empty"));
    }
    let cmd_exe = find_tool_exe("orbis-pub-cmd.exe")
        .ok_or_else(|| anyhow!("tools/orbis-pub-cmd.exe not found"))?;
    let work_dir = std::env::temp_dir().join(format!("storm_bp_batch_{}", rand::random::<u64>()));
    fs::create_dir_all(&work_dir)?;
    let _guard = TempDirGuard::new(work_dir.clone(), cleanup_temp);
    fs::create_dir_all(out_dir)?;

    on_progress(8, "extracting");
    let pass = if passcode.len() == 32 { passcode } else { "00000000000000000000000000000000" };
    let mut ex = Command::new(&cmd_exe);
    hide_win(&mut ex);
    ex.args(["img_extract", "--passcode", pass]).arg(pkg_path).arg(&work_dir);
    let out = ex.output()?;
    let mut extract_diag = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if !out.status.success() {
        let mut ex2 = Command::new(&cmd_exe);
        hide_win(&mut ex2);
        ex2.args(["img_extract", "--no_passcode"]).arg(pkg_path).arg(&work_dir);
        let out2 = ex2.output()?;
        extract_diag.push_str(&format!(
            "\n--no_passcode:\n{}\n{}",
            String::from_utf8_lossy(&out2.stdout),
            String::from_utf8_lossy(&out2.stderr)
        ));
    }

    merge_extracted_pkg_dirs(&work_dir)?;
    let sfo_path = work_dir.join("sce_sys").join("param.sfo");
    if !sfo_path.is_file() {
        if cleanup_temp { let _ = fs::remove_dir_all(&work_dir); }
        let detail = extract_diag.trim().lines().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" | ");
        return Err(anyhow!("Extraction failed or invalid passcode (param.sfo missing): {detail}"));
    }

    // Snapshot original param.sfo & executable binaries once so every target FW starts clean!
    let orig_sfo = fs::read(&sfo_path)?;
    let mut orig_bins: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    for entry in walkdir::WalkDir::new(&work_dir).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() { continue; }
        let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if fname == "eboot.bin" || fname.ends_with(".prx") || fname.ends_with(".sprx") || fname.ends_with(".self") || fname.ends_with(".elf") {
            if let Ok(bytes) = fs::read(entry.path()) {
                orig_bins.push((entry.path().to_path_buf(), bytes));
            }
        }
    }

    let mut results = Vec::new();
    let total = clean_fws.len();
    for (idx, fw) in clean_fws.iter().enumerate() {
        let base_pct = 20u8 + ((idx * 75) / total) as u8;
        on_progress(base_pct, fw);

        let mut doc = SfoDocument::parse(&orig_sfo)?;
        let ver_u32 = fw_version_to_u32(fw);
        doc.set_int("PUBTOOL_VER", ver_u32);
        doc.set_int("SDK_VER", ver_u32);
        doc.set_int("SYSTEM_VER", ver_u32);
        patch_pubtoolinfo_sdk_ver(&mut doc, ver_u32);
        if let Some(nt) = optional_new_title {
            if !nt.trim().is_empty() {
                doc.rename_all_titles(nt.trim(), false);
            }
        }
        doc.normalize_for_orbis_build();
        let cid = doc.get_str("CONTENT_ID");
        let cat = doc.get_str("CATEGORY").to_ascii_lowercase();
        fs::write(&sfo_path, doc.serialize(None)?)?;

        let mut patch_count = 0usize;
        for (bp, raw) in &orig_bins {
            fs::write(bp, raw)?;
            patch_count += patch_elf_firmware(bp, fw).unwrap_or(0);
        }

        let gp4_path = work_dir.join("project.gp4");
        generate_gp4(&work_dir, &gp4_path, &cid, &cat)?;
        apply_passcode_to_gp4(&gp4_path, pass);

        let safe_cid: String = cid
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        let safe_fw: String = fw
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-')
            .collect();
        let out_name = format!(
            "{}-BP-{}.pkg",
            if safe_cid.is_empty() { "PACKAGE" } else { &safe_cid },
            if safe_fw.is_empty() { "9.00" } else { &safe_fw }
        );
        let out_pkg = out_dir.join(out_name);
        let mut build = Command::new(&cmd_exe);
        hide_win(&mut build);
        build.args(["img_create", "--no_progress_bar"]).arg(&gp4_path).arg(&out_pkg);
        let bout = build.output()?;
        if !bout.status.success() || !out_pkg.exists() {
            if cleanup_temp { let _ = fs::remove_dir_all(&work_dir); }
            return Err(anyhow!("Backport build failed for {fw}: {}", String::from_utf8_lossy(&bout.stderr)));
        }
        results.push((fw.clone(), out_pkg, patch_count));
    }

    if cleanup_temp {
        let _ = fs::remove_dir_all(&work_dir);
    }
    on_progress(100, "done");
    Ok(results)
}

pub fn backport_pkg_multi(
    pkg_path: &Path,
    target_fws: &[String],
    out_dir: &Path,
    passcode: &str,
    optional_new_title: Option<&str>,
    cleanup_temp: bool,
) -> Result<Vec<(String, PathBuf, usize)>> {
    backport_pkg_multi_with_progress(pkg_path, target_fws, out_dir, passcode, optional_new_title, cleanup_temp, |_, _| {})
}

/// Checks availability and resolved path of every bundled PS4 PKG / SELF tool in `tools/`.
pub fn check_toolchain_status() -> Vec<serde_json::Value> {
    let tools = [
        ("orbis-pub-cmd.exe", "PKG Extract / Build"),
        ("orbis-pub-chk.exe", "PKG Integrity Check"),
        ("orbis-pub-sfo.exe", "PARAM.SFO Tool"),
        ("orbis-pub-trp.exe", "Trophy TRP Tool"),
        ("gengp4_app.exe", "GP4 App Generator"),
        ("gengp4_patch.exe", "GP4 Patch Generator"),
        ("unfself.exe", "SELF to ELF Unwrapper"),
        ("orbis-pub-prx.dll", "Orbis Core Library"),
    ];
    tools
        .into_iter()
        .map(|(name, role)| {
            let found = find_tool_exe(name);
            serde_json::json!({
                "name": name,
                "role": role,
                "available": found.is_some(),
                "path": found.map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
            })
        })
        .collect()
}

/// Extracts an entire PS4 PKG (Image0 + Sc0 merged into `sce_sys/`) to `out_dir`.
pub fn extract_pkg_full(pkg_path: &Path, out_dir: &Path, passcode: &str) -> Result<(PathBuf, usize)> {
    if !pkg_path.is_file() {
        return Err(anyhow!("PKG file not found: {}", pkg_path.display()));
    }
    let cmd_exe = find_tool_exe("orbis-pub-cmd.exe")
        .ok_or_else(|| anyhow!("tools/orbis-pub-cmd.exe not found"))?;
    let stem = pkg_path.file_stem().and_then(|s| s.to_str()).unwrap_or("extracted_pkg");
    let target_dir = out_dir.join(stem);
    fs::create_dir_all(&target_dir)?;
    let pass = if passcode.trim().len() == 32 { passcode.trim() } else { "00000000000000000000000000000000" };
    let mut cmd = Command::new(&cmd_exe);
    hide_win(&mut cmd);
    cmd.args(["img_extract", "--passcode", pass]).arg(pkg_path).arg(&target_dir);
    let out = cmd.output()?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        return Err(anyhow!("img_extract failed: {} {}", stderr.trim(), stdout.trim()));
    }
    merge_extracted_pkg_dirs(&target_dir)?;
    let file_count = walkdir::WalkDir::new(&target_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .count();
    Ok((target_dir, file_count))
}

/// Builds a PS4 FPKG (`.pkg`) from a prepared game/patch/DLC folder containing `sce_sys/param.sfo`.
pub fn build_pkg_from_dir(
    src_dir: &Path,
    out_dir: &Path,
    content_id: &str,
    pkg_type: &str,
    passcode: &str,
) -> Result<PathBuf> {
    if !src_dir.is_dir() {
        return Err(anyhow!("Source directory not found: {}", src_dir.display()));
    }
    let cmd_exe = find_tool_exe("orbis-pub-cmd.exe")
        .ok_or_else(|| anyhow!("tools/orbis-pub-cmd.exe not found"))?;
    let sfo_path = src_dir.join("sce_sys").join("param.sfo");
    let mut cid = content_id.trim().to_string();
    let mut cat = match pkg_type.trim().to_ascii_lowercase().as_str() {
        "patch" | "gp" | "update" => "gp".to_string(),
        "dlc" | "ac" => "ac".to_string(),
        _ => "gd".to_string(),
    };
    if sfo_path.is_file() {
        if let Ok(raw) = fs::read(&sfo_path) {
            if let Ok(mut doc) = SfoDocument::parse(&raw) {
                if cid.is_empty() {
                    cid = doc.get_str("CONTENT_ID");
                }
                let sfo_cat = doc.get_str("CATEGORY");
                if pkg_type.trim().is_empty() && !sfo_cat.is_empty() {
                    cat = sfo_cat;
                }
                doc.normalize_for_orbis_build();
                if let Ok(norm) = doc.serialize(None) {
                    let _ = fs::write(&sfo_path, norm);
                }
            }
        }
    }
    if cid.is_empty() {
        cid = "EP9000-CUSA00001_00-STORMPACKAGE0001".to_string();
    }
    fs::create_dir_all(out_dir)?;
    static GP4_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = GP4_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let gp4_path = out_dir.join(format!("_storm_build_{}_{}.gp4", std::process::id(), seq));
    generate_gp4(src_dir, &gp4_path, &cid, &cat)?;
    let pass = if passcode.trim().len() == 32 { passcode.trim() } else { "00000000000000000000000000000000" };
    apply_passcode_to_gp4(&gp4_path, pass);

    let safe_cid = cid.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect::<String>();
    let out_pkg = out_dir.join(format!("{}_{}.pkg", if safe_cid.is_empty() { "PACKAGE" } else { &safe_cid }, cat.to_ascii_uppercase()));
    let mut cmd = Command::new(&cmd_exe);
    hide_win(&mut cmd);
    cmd.args(["img_create", "--no_progress_bar"]).arg(&gp4_path).arg(&out_pkg);
    let out = cmd.output()?;
    let _ = fs::remove_file(&gp4_path);
    if !out.status.success() || !out_pkg.is_file() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        return Err(anyhow!("img_create failed: {} {}", stderr.trim(), stdout.trim()));
    }
    Ok(out_pkg)
}

/// Unwraps a PS4 SELF/FSELF (`eboot.bin`, `.prx`, `.sprx`) to a plain ELF via `tools/unfself.exe`,
/// optionally downgrading SDK/PROCPARAM/MODULE_PARAM firmware requirements.
pub fn unwrap_self_to_elf(self_path: &Path, out_elf: &Path, patch_fw: Option<&str>) -> Result<(PathBuf, usize)> {
    if !self_path.is_file() {
        return Err(anyhow!("SELF file not found: {}", self_path.display()));
    }
    let unfself_exe = find_tool_exe("unfself.exe")
        .ok_or_else(|| anyhow!("tools/unfself.exe not found"))?;
    if let Some(par) = out_elf.parent() {
        fs::create_dir_all(par)?;
    }
    let mut cmd = Command::new(&unfself_exe);
    hide_win(&mut cmd);
    cmd.arg(self_path).arg(out_elf);
    let out = cmd.output()?;
    if !out.status.success() || !out_elf.is_file() {
        return Err(anyhow!("unfself failed: {}", String::from_utf8_lossy(&out.stderr)));
    }
    let patches = if let Some(fw) = patch_fw.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        patch_elf_firmware(out_elf, fw)?
    } else {
        0
    };
    Ok((out_elf.to_path_buf(), patches))
}
