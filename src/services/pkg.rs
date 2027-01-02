//! Zero-copy binary PS4 PKG header/entry parser, SFO editor, validator,
//! cover extractor, and Internal Game Name Editor (In-Place FPKG + Full Rebuild).
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{anyhow, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::storage::find_tool_exe;

const PKG_MAGIC: [u8; 4] = [0x7F, b'C', b'N', b'T'];
const SFO_MAGIC: [u8; 4] = [0x00, b'P', b'S', b'F'];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SfoEntry {
    pub key: String,
    pub fmt: u16,
    pub max_len: u32,
    pub value_str: String,
    pub value_int: u32,
}

#[derive(Debug, Clone)]
pub struct SfoDocument {
    pub entries: Vec<SfoEntry>,
}

impl SfoDocument {
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < 0x14 || &data[0..4] != SFO_MAGIC {
            return Err(anyhow!("Invalid SFO magic"));
        }
        let key_table_start = u32::from_le_bytes(data[8..12].try_into()?) as usize;
        let data_table_start = u32::from_le_bytes(data[12..16].try_into()?) as usize;
        let count = u32::from_le_bytes(data[16..20].try_into()?) as usize;
        if count > 256 || 0x14 + count * 16 > data.len() {
            return Err(anyhow!("Corrupted SFO entry table"));
        }
        let mut entries = Vec::with_capacity(count);
        for i in 0..count {
            let off = 0x14 + i * 16;
            let key_off = u16::from_le_bytes(data[off..off + 2].try_into()?) as usize;
            let fmt = u16::from_le_bytes(data[off + 2..off + 4].try_into()?);
            let d_len = u32::from_le_bytes(data[off + 4..off + 8].try_into()?) as usize;
            let max_len = u32::from_le_bytes(data[off + 8..off + 12].try_into()?);
            let data_off = u32::from_le_bytes(data[off + 12..off + 16].try_into()?) as usize;

            let k_abs = key_table_start.saturating_add(key_off);
            let d_abs = data_table_start.saturating_add(data_off);
            if k_abs >= data.len() || d_abs >= data.len() {
                continue;
            }
            let key_end = data[k_abs..].iter().position(|&b| b == 0).unwrap_or(0);
            let key = String::from_utf8_lossy(&data[k_abs..k_abs + key_end]).into_owned();
            let avail = d_len.min(max_len as usize).min(data.len() - d_abs);
            let raw_val = &data[d_abs..d_abs + avail];

            let (value_str, value_int) = if fmt == 0x0404 && raw_val.len() >= 4 {
                let v = u32::from_le_bytes(raw_val[0..4].try_into()?);
                (format!("0x{v:08X}"), v)
            } else {
                let end = raw_val.iter().position(|&b| b == 0).unwrap_or(raw_val.len());
                (String::from_utf8_lossy(&raw_val[..end]).into_owned(), 0)
            };

            entries.push(SfoEntry { key, fmt, max_len, value_str, value_int });
        }
        Ok(Self { entries })
    }

    pub fn get_str(&self, key: &str) -> String {
        self.entries
            .iter()
            .find(|e| e.key == key)
            .map(|e| e.value_str.clone())
            .unwrap_or_default()
    }

    pub fn get_int(&self, key: &str) -> Option<u32> {
        self.entries.iter().find(|e| e.key == key && e.fmt == 0x0404).map(|e| e.value_int)
    }

    pub fn set_str(&mut self, key: &str, new_val: &str, preserve_max_len: bool) -> bool {
        if let Some(e) = self.entries.iter_mut().find(|e| e.key == key) {
            if preserve_max_len {
                let limit = (e.max_len as usize).saturating_sub(1);
                let mut truncated = new_val.to_string();
                while truncated.as_bytes().len() > limit {
                    truncated.pop();
                }
                e.value_str = truncated;
            } else {
                e.value_str = new_val.to_string();
            }
            return true;
        }
        false
    }

    pub fn set_int(&mut self, key: &str, val: u32) -> bool {
        if let Some(e) = self.entries.iter_mut().find(|e| e.key == key && e.fmt == 0x0404) {
            e.value_int = val;
            e.value_str = format!("0x{val:08X}");
            return true;
        }
        false
    }

    pub fn upsert_str(&mut self, key: &str, val: &str, max_len: u32) {
        let need = (val.as_bytes().len() + 1) as u32;
        let aligned_need = need + ((4 - (need % 4)) % 4);
        if let Some(e) = self.entries.iter_mut().find(|e| e.key == key) {
            e.fmt = 0x0204;
            e.value_str = val.to_string();
            e.value_int = 0;
            e.max_len = e.max_len.max(max_len).max(aligned_need);
            return;
        }
        self.entries.push(SfoEntry {
            key: key.to_string(),
            fmt: 0x0204,
            max_len: max_len.max(aligned_need),
            value_str: val.to_string(),
            value_int: 0,
        });
        self.entries.sort_by(|a, b| a.key.cmp(&b.key));
    }

    pub fn upsert_int(&mut self, key: &str, val: u32) {
        if let Some(e) = self.entries.iter_mut().find(|e| e.key == key) {
            e.fmt = 0x0404;
            e.max_len = 4;
            e.value_int = val;
            e.value_str = format!("0x{val:08X}");
            return;
        }
        self.entries.push(SfoEntry {
            key: key.to_string(),
            fmt: 0x0404,
            max_len: 4,
            value_str: format!("0x{val:08X}"),
            value_int: val,
        });
        self.entries.sort_by(|a, b| a.key.cmp(&b.key));
    }

    pub fn remove_key(&mut self, key: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.key != key);
        self.entries.len() != before
    }

    pub fn list_entries(&self) -> Vec<(String, String, bool)> {
        self.entries
            .iter()
            .map(|e| (e.key.clone(), e.value_str.clone(), e.fmt == 0x0404))
            .collect()
    }

    /// Normalize SFO fields required by `orbis-pub-cmd.exe img_create` (adds FORMAT=obs if missing
    /// and converts homebrew `X.Y.Z` APP_VER/VERSION strings into Sony `DD.DD` format).
    pub fn normalize_for_orbis_build(&mut self) {
        if !self.entries.iter().any(|e| e.key == "FORMAT") {
            self.upsert_str("FORMAT", "obs", 4);
        }
        for key in ["APP_VER", "VERSION"] {
            if let Some(e) = self.entries.iter_mut().find(|e| e.key == key && e.fmt != 0x0404) {
                let b = e.value_str.trim().as_bytes();
                let is_dd_dd = b.len() == 5
                    && b[0].is_ascii_digit()
                    && b[1].is_ascii_digit()
                    && b[2] == b'.'
                    && b[3].is_ascii_digit()
                    && b[4].is_ascii_digit();
                if !is_dd_dd {
                    let nums: Vec<u32> = e
                        .value_str
                        .trim()
                        .trim_start_matches(['v', 'V'])
                        .split('.')
                        .map(|p| {
                            p.chars()
                                .take_while(|c| c.is_ascii_digit())
                                .collect::<String>()
                                .parse::<u32>()
                                .unwrap_or(0)
                        })
                        .collect();
                    let maj = nums.first().copied().unwrap_or(1).min(99);
                    let min = nums.get(1).copied().unwrap_or(0);
                    let patch = nums.get(2).copied().unwrap_or(0);
                    let minor = if nums.len() >= 3 {
                        (min * 10 + patch).min(99)
                    } else {
                        min.min(99)
                    };
                    e.value_str = format!("{maj:02}.{minor:02}");
                    e.max_len = e.max_len.max(8);
                }
            }
        }
    }

    /// Rename TITLE and ALL localized TITLE_00..TITLE_30 keys cleanly.
    pub fn rename_all_titles(&mut self, new_title: &str, preserve_max_len: bool) -> usize {
        let mut changed = 0usize;
        for e in &mut self.entries {
            let is_title = e.key == "TITLE"
                || (e.key.starts_with("TITLE_")
                    && e.key.len() == 8
                    && e.key[6..].chars().all(|c| c.is_ascii_digit()));
            if is_title && e.fmt != 0x0404 {
                if preserve_max_len {
                    let limit = (e.max_len as usize).saturating_sub(1);
                    let mut truncated = new_title.to_string();
                    while truncated.as_bytes().len() > limit {
                        truncated.pop();
                    }
                    e.value_str = truncated;
                } else {
                    e.value_str = new_title.to_string();
                }
                changed += 1;
            }
        }
        changed
    }

    pub fn serialize(&self, keep_exact_size: Option<usize>) -> Result<Vec<u8>> {
        let mut index_table = Vec::with_capacity(self.entries.len() * 16);
        let mut key_table = Vec::new();
        let mut data_table = Vec::new();

        for e in &self.entries {
            let k_off = key_table.len() as u16;
            let d_off = data_table.len() as u32;
            key_table.extend_from_slice(e.key.as_bytes());
            key_table.push(0);

            let (d_len, max_len, mut d_bytes) = if e.fmt == 0x0404 {
                let ml = e.max_len.max(4);
                let mut b = e.value_int.to_le_bytes().to_vec();
                b.resize(ml as usize, 0);
                (4u32, ml, b)
            } else {
                let raw = e.value_str.as_bytes();
                let mut ml = e.max_len.max(4);
                if keep_exact_size.is_none() && raw.len() + 1 > ml as usize {
                    let need = raw.len() + 1;
                    ml = (need + ((4 - (need % 4)) % 4)) as u32;
                }
                let max_str = (ml as usize).saturating_sub(1);
                let mut cut = raw.len().min(max_str);
                while cut > 0 && !e.value_str.is_char_boundary(cut) {
                    cut -= 1;
                }
                let clamped = &raw[..cut];
                let mut b = clamped.to_vec();
                b.push(0);
                let actual = b.len() as u32;
                b.resize(ml as usize, 0);
                (actual, ml, b)
            };

            data_table.append(&mut d_bytes);

            index_table.extend_from_slice(&k_off.to_le_bytes());
            index_table.extend_from_slice(&e.fmt.to_le_bytes());
            index_table.extend_from_slice(&d_len.to_le_bytes());
            index_table.extend_from_slice(&max_len.to_le_bytes());
            index_table.extend_from_slice(&d_off.to_le_bytes());
        }

        while key_table.len() % 4 != 0 {
            key_table.push(0);
        }

        let key_start = 0x14 + index_table.len();
        let data_start = key_start + key_table.len();

        let mut out = Vec::with_capacity(data_start + data_table.len());
        out.extend_from_slice(&SFO_MAGIC);
        out.extend_from_slice(&0x0000_0101u32.to_le_bytes());
        out.extend_from_slice(&(key_start as u32).to_le_bytes());
        out.extend_from_slice(&(data_start as u32).to_le_bytes());
        out.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        out.extend_from_slice(&index_table);
        out.extend_from_slice(&key_table);
        out.extend_from_slice(&data_table);

        if let Some(exact) = keep_exact_size {
            if out.len() > exact {
                return Err(anyhow!("Serialized SFO ({} B) exceeds original slot ({} B)", out.len(), exact));
            }
            out.resize(exact, 0);
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PkgMetadata {
    pub path: String,
    pub file_name: String,
    pub title: String,
    pub title_id: String,
    pub content_id: String,
    pub version: String,
    pub app_ver: String,
    pub pkg_ver: String,
    pub sdk_ver: String,
    pub creation_date: String,
    pub region: String,
    pub category: String,
    pub sfo_category: String,
    pub min_fw: String,
    pub languages: Vec<String>,
    pub has_rus: bool,
    pub is_fpkg: bool,
    pub parental_level: u32,
    pub vr_support: bool,
    pub pro_enhanced: bool,
    pub hdr_support: bool,
    pub keystone_present: bool,
    pub keystone_sha256: String,
    pub size_bytes: u64,
    pub pkg_declared_size: u64,
    pub has_icon: bool,
    pub valid: bool,
    pub validation_error: String,
    pub sfo_entries: Vec<SfoEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PkgValidationReport {
    pub valid: bool,
    pub file_size: u64,
    pub declared_size: u64,
    pub magic_ok: bool,
    pub table_ok: bool,
    pub sfo_ok: bool,
    pub digests_checked: usize,
    pub digests_failed: usize,
    pub is_fpkg: bool,
    pub keystone_present: bool,
    pub keystone_sha256: String,
    pub issues: Vec<String>,
}

const SONY_PS4_LANGS: &[(usize, &str)] = &[
    (0, "JA"), (1, "EN"), (2, "FR"), (3, "ES"), (4, "DE"), (5, "IT"),
    (6, "NL"), (7, "PT"), (8, "RU"), (9, "KO"), (10, "ZH-TW"), (11, "ZH-CN"),
    (12, "FI"), (13, "SV"), (14, "DA"), (15, "NO"), (16, "PL"), (17, "PT-BR"),
    (18, "EN-GB"), (19, "TR"), (20, "ES-LA"), (21, "AR"), (22, "FR-CA"),
    (23, "CS"), (24, "HU"), (25, "EL"), (26, "RO"), (27, "TH"), (28, "VI"),
    (29, "ID"), (30, "UK"),
];

fn sony_lang_code(idx: usize) -> Option<&'static str> {
    SONY_PS4_LANGS.iter().find(|(i, _)| *i == idx).map(|(_, c)| *c)
}

fn push_unique_lang(langs: &mut Vec<String>, code: &str) {
    if !code.is_empty() && !langs.iter().any(|x| x.eq_ignore_ascii_case(code)) {
        langs.push(code.to_string());
    }
}

fn parse_playgo_lang_mask(buf: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    if buf.len() < 0x38 || &buf[0..4] != b"plgo" {
        return out;
    }
    let mask_a = u64::from_le_bytes(buf[0x28..0x30].try_into().unwrap_or([0; 8]));
    let mask_b = u64::from_le_bytes(buf[0x30..0x38].try_into().unwrap_or([0; 8]));
    let mask = if mask_a != 0 && mask_a < (1u64 << 32) { mask_a } else { mask_b };
    if mask != 0 && mask < (1u64 << 32) {
        for bit in 0..=30 {
            if (mask & (1u64 << bit)) != 0 {
                if let Some(code) = sony_lang_code(bit) {
                    push_unique_lang(&mut out, code);
                }
            }
        }
    }
    out
}

fn parse_pubtoolinfo(pti: &str) -> (String, String, bool) {
    let mut sdk_ver = String::new();
    let mut c_date = String::new();
    let low = pti.to_ascii_lowercase();
    let is_fpkg = low.contains("fake") || low.contains("fpkg") || low.contains("img_type=0");

    for part in pti.split(',') {
        let p = part.trim();
        if let Some(val) = p.strip_prefix("sdk_ver=") {
            let clean = val.trim();
            if clean.len() >= 4 && clean.chars().all(|c| c.is_ascii_hexdigit()) {
                if let Ok(raw) = u32::from_str_radix(&clean[..clean.len().min(8)], 16) {
                    sdk_ver = format_fw_u32(if clean.len() <= 4 { raw << 16 } else { raw });
                }
            } else if !clean.is_empty() {
                sdk_ver = clean.to_string();
            }
        } else if let Some(val) = p.strip_prefix("c_date=") {
            let digits: String = val.chars().filter(|c| c.is_ascii_digit()).collect();
            if digits.len() >= 8 {
                let y = &digits[0..4];
                let m = &digits[4..6];
                let d = &digits[6..8];
                c_date = format!("{d}.{m}.{y}");
            }
        }
    }
    (sdk_ver, c_date, is_fpkg)
}

fn has_lang_token(up: &str, tok: &str) -> bool {
    let bytes = up.as_bytes();
    let tbytes = tok.as_bytes();
    if tbytes.len() > bytes.len() { return false; }
    let mut i = 0usize;
    while i + tbytes.len() <= bytes.len() {
        if &bytes[i..i + tbytes.len()] == tbytes {
            let left_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let right_ok = i + tbytes.len() == bytes.len() || !bytes[i + tbytes.len()].is_ascii_alphanumeric();
            if left_ok && right_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn fallback_langs_from_name_and_region(file_name: &str, region: &str) -> Vec<String> {
    let mut out = Vec::new();
    let up = file_name.to_ascii_uppercase();
    let tokens: &[(&str, &str)] = &[
        ("RUS", "RU"), ("RU", "RU"), ("FULLRUS", "RU"), ("RUSTEXT", "RU"), ("RUSSUB", "RU"),
        ("ENG", "EN"), ("EN", "EN"),
        ("MULTI", "MULTI"),
        ("DEU", "DE"), ("GER", "DE"),
        ("FRA", "FR"), ("FRE", "FR"),
        ("ESP", "ES"), ("SPA", "ES"),
        ("ITA", "IT"), ("JPN", "JA"), ("KOR", "KO"), ("POL", "PL"),
        ("UKR", "UK"), ("CHI", "ZH-CN"), ("POR", "PT-BR"),
    ];
    for (needle, code) in tokens {
        if has_lang_token(&up, needle) {
            push_unique_lang(&mut out, code);
        }
    }
    if out.is_empty() {
        match region {
            "US" => push_unique_lang(&mut out, "EN"),
            "JP" => push_unique_lang(&mut out, "JA"),
            "KR" => push_unique_lang(&mut out, "KO"),
            "HK" => push_unique_lang(&mut out, "ZH-TW"),
            "EU" => push_unique_lang(&mut out, "EN"),
            _ => {}
        }
    }
    out
}

fn map_region(cid: &str) -> String {
    if cid.starts_with("UP") { "US".into() }
    else if cid.starts_with("EP") { "EU".into() }
    else if cid.starts_with("JP") { "JP".into() }
    else if cid.starts_with("HP") { "HK".into() }
    else if cid.starts_with("KP") { "KR".into() }
    else if cid.len() >= 2 && cid.is_char_boundary(2) { cid[..2].to_string() }
    else { "-".into() }
}

/// Decode Sony Orbis BCD firmware version (e.g. 0x09000000 -> "9.00", 0x11000000 -> "11.00", 0x14050000 -> "14.05").
pub fn format_fw_u32(v: u32) -> String {
    if v == 0 { return String::new(); }
    let maj = (v >> 24) & 0xFF;
    let min = (v >> 16) & 0xFF;
    if (maj >> 4) <= 9 && (maj & 0xF) <= 9 && (min >> 4) <= 9 && (min & 0xF) <= 9 {
        format!("{}.{:02}", (maj >> 4) * 10 + (maj & 0xF), (min >> 4) * 10 + (min & 0xF))
    } else {
        format!("{maj}.{min:02}")
    }
}

pub fn parse_pkg_metadata(path: &Path) -> Result<PkgMetadata> {
    let mut f = File::open(path)?;
    let size_bytes = f.metadata()?.len();
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
    parse_pkg_metadata_from_reader(&mut f, size_bytes, &path.to_string_lossy(), &file_name)
}

fn validate_pkg_table_bounds(entry_count: usize, table_offset: u64, size_bytes: u64) -> Result<usize> {
    if entry_count == 0 || entry_count > 4096 {
        return Err(anyhow!("Invalid PKG entry count: {entry_count}"));
    }
    let table_len = (entry_count as u64)
        .checked_mul(32)
        .ok_or_else(|| anyhow!("PKG entry table size overflow"))?;
    let table_end = table_offset
        .checked_add(table_len)
        .ok_or_else(|| anyhow!("PKG entry table offset overflow"))?;
    if table_end > size_bytes {
        return Err(anyhow!("PKG entry table out of bounds ({table_end} > {size_bytes})"));
    }
    Ok(table_len as usize)
}

pub fn parse_pkg_metadata_from_reader<R: Read + Seek>(
    f: &mut R,
    size_bytes: u64,
    display_path: &str,
    file_name: &str,
) -> Result<PkgMetadata> {
    let file_name = file_name.to_string();
    f.seek(SeekFrom::Start(0))?;

    let mut hdr = [0u8; 0x200];
    let n = f.read(&mut hdr)?;
    if n < 0x100 || &hdr[0..4] != PKG_MAGIC {
        return Ok(PkgMetadata {
            path: display_path.to_string(),
            file_name: file_name.clone(),
            title: file_name,
            title_id: "Unknown".into(),
            content_id: String::new(),
            version: "-".into(),
            app_ver: String::new(),
            pkg_ver: String::new(),
            sdk_ver: String::new(),
            creation_date: String::new(),
            region: "-".into(),
            category: "GAME".into(),
            sfo_category: String::new(),
            min_fw: String::new(),
            languages: Vec::new(),
            has_rus: false,
            is_fpkg: false,
            parental_level: 0,
            vr_support: false,
            pro_enhanced: false,
            hdr_support: false,
            keystone_present: false,
            keystone_sha256: String::new(),
            size_bytes,
            pkg_declared_size: 0,
            has_icon: false,
            valid: false,
            validation_error: "Invalid PKG magic (expected 7F 43 4E 54)".into(),
            sfo_entries: Vec::new(),
        });
    }

    let pkg_flags = u32::from_be_bytes(hdr[0x04..0x08].try_into().unwrap_or([0; 4]));
    let entry_count = u32::from_be_bytes(hdr[0x10..0x14].try_into()?) as usize;
    let table_offset = u32::from_be_bytes(hdr[0x18..0x1C].try_into()?) as u64;
    let body_offset = u64::from_be_bytes(hdr[0x20..0x28].try_into().unwrap_or([0; 8]));
    let body_size = u64::from_be_bytes(hdr[0x28..0x30].try_into().unwrap_or([0; 8]));
    let pkg_declared_size = if body_offset > 0 && body_size > 0 {
        body_offset.checked_add(body_size).unwrap_or(u64::MAX)
    } else {
        0
    };

    let cid_raw = &hdr[0x40..0x64];
    let cid_end = cid_raw.iter().position(|&b| b == 0).unwrap_or(cid_raw.len());
    let mut content_id = String::from_utf8_lossy(&cid_raw[..cid_end]).trim().to_string();
    let mut region = map_region(&content_id);
    let mut title_id = String::new();
    if let Ok(re) = Regex::new(r"([A-Z]{2}\d{4})-([A-Z]{4}\d{5})_00") {
        if let Some(c) = re.captures(&content_id) {
            region = map_region(&c[1]);
            title_id = c[2].to_string();
        }
    }

    let mut sfo_bytes: Option<Vec<u8>> = None;
    let mut playgo_bytes: Option<Vec<u8>> = None;
    let mut has_icon = false;
    let mut keystone_present = false;
    let mut keystone_sha256 = String::new();

    if let Ok(table_len) = validate_pkg_table_bounds(entry_count, table_offset, size_bytes) {
        f.seek(SeekFrom::Start(table_offset))?;
        let mut table = vec![0u8; table_len];
        if f.read_exact(&mut table).is_ok() {
            for i in 0..entry_count {
                let row = &table[i * 32..(i + 1) * 32];
                let id = u32::from_be_bytes(row[0..4].try_into()?);
                let flags1 = u32::from_be_bytes(row[8..12].try_into()?);
                let off = u32::from_be_bytes(row[16..20].try_into()?) as u64;
                let sz = u32::from_be_bytes(row[20..24].try_into()?) as usize;
                let within = off.checked_add(sz as u64).map(|e| e <= size_bytes).unwrap_or(false);
                if id == 0x1000 && sz > 0 && sz < 512 * 1024 && within {
                    let mut buf = vec![0u8; sz];
                    f.seek(SeekFrom::Start(off))?;
                    if f.read_exact(&mut buf).is_ok() {
                        sfo_bytes = Some(buf);
                    }
                } else if id == 0x1200 && sz > 0 && within {
                    has_icon = true;
                } else if id == 0x0010 && sz > 0 && sz <= 4096 && within {
                    keystone_present = true;
                    if (flags1 & 0x8000_0000) == 0 {
                        let mut kbuf = vec![0u8; sz];
                        if f.seek(SeekFrom::Start(off)).is_ok() && f.read_exact(&mut kbuf).is_ok() {
                            let h = Sha256::digest(&kbuf);
                            keystone_sha256 = format!("{:x}", h)[..16].to_string();
                        }
                    }
                } else if id == 0x1260 && (flags1 & 0x8000_0000) == 0 && sz >= 0x38 && sz < 4 * 1024 * 1024 && within {
                    let read_len = sz.min(1024);
                    let mut buf = vec![0u8; read_len];
                    f.seek(SeekFrom::Start(off))?;
                    if f.read_exact(&mut buf).is_ok() {
                        playgo_bytes = Some(buf);
                    }
                }
            }
        }
    }

    let mut title = file_name.trim_end_matches(".pkg").to_string();
    let mut version = "1.00".to_string();
    let mut app_ver = String::new();
    let mut pkg_ver = String::new();
    let mut sdk_ver = String::new();
    let mut creation_date = String::new();
    let mut category = "GAME".to_string();
    let mut sfo_category = String::new();
    let mut min_fw = String::new();
    let mut languages: Vec<String> = Vec::new();
    // Strict FPKG detection: NEVER mark Retail PKGs as FPKG just because param.sfo (0x1000) is unencrypted!
    let mut is_fpkg = (pkg_flags & 0x8000_0000) != 0;
    let mut parental_level = 0u32;
    let mut vr_support = false;
    let mut pro_enhanced = false;
    let mut hdr_support = false;
    let mut sfo_entries = Vec::new();

    if let Some(sb) = sfo_bytes {
        if let Ok(doc) = SfoDocument::parse(&sb) {
            let t = doc.get_str("TITLE");
            if !t.is_empty() { title = t; }
            let tid = doc.get_str("TITLE_ID");
            if !tid.is_empty() { title_id = tid.to_ascii_uppercase(); }
            let cid = doc.get_str("CONTENT_ID");
            if !cid.is_empty() { content_id = cid; }
            app_ver = doc.get_str("APP_VER");
            pkg_ver = doc.get_str("VERSION");
            if !app_ver.is_empty() { version = app_ver.clone(); }
            else if !pkg_ver.is_empty() { version = pkg_ver.clone(); }
            sfo_category = doc.get_str("CATEGORY").to_ascii_lowercase();
            category = match sfo_category.as_str() {
                "gd" => "GAME",
                "gp" => "UPDATE",
                "ac" => "DLC",
                "sd" | "th" => "THEME",
                _ => "GAME",
            }
            .to_string();
            if let Some(sv) = doc.get_int("SYSTEM_VER") {
                min_fw = format_fw_u32(sv);
            }
            if let Some(sk) = doc.get_int("SDK_VER") {
                let s = format_fw_u32(sk);
                if !s.is_empty() { sdk_ver = s; }
            }
            if let Some(pl) = doc.get_int("PARENTAL_LEVEL") {
                parental_level = pl;
            }
            if let Some(attr) = doc.get_int("ATTRIBUTE") {
                vr_support = (attr & 0x0400_0000) != 0 || (attr & 0x4000) != 0;
                pro_enhanced = (attr & 0x0080_0000) != 0;
            }
            if let Some(attr2) = doc.get_int("ATTRIBUTE2") {
                hdr_support = (attr2 & 0x0000_0002) != 0;
            }
            // Extract Sony language codes from TITLE_00..TITLE_30
            for e in &doc.entries {
                if e.key.starts_with("TITLE_") && e.key.len() == 8 && e.fmt != 0x0404 && !e.value_str.trim().is_empty() {
                    if let Ok(idx) = e.key[6..].parse::<usize>() {
                        if let Some(code) = sony_lang_code(idx) {
                            push_unique_lang(&mut languages, code);
                        }
                    }
                }
            }
            let pti = doc.get_str("PUBTOOLINFO");
            if !pti.is_empty() {
                let (pti_sdk, pti_date, pti_fpkg) = parse_pubtoolinfo(&pti);
                if sdk_ver.is_empty() && !pti_sdk.is_empty() { sdk_ver = pti_sdk; }
                if !pti_date.is_empty() { creation_date = pti_date; }
                if pti_fpkg { is_fpkg = true; }
            }
            sfo_entries = doc.entries;
        }
    }

    if let Some(pb) = playgo_bytes {
        for code in parse_playgo_lang_mask(&pb) {
            push_unique_lang(&mut languages, &code);
        }
    }

    if languages.is_empty() {
        languages = fallback_langs_from_name_and_region(&file_name, &region);
    }
    // Check explicit filename RUS tag even when SFO only declares TITLE_01
    let fn_up = file_name.to_ascii_uppercase();
    if (fn_up.contains("RUS") || fn_up.contains("[RU]") || fn_up.contains("(RU)")) && !languages.iter().any(|l| l == "RU") {
        languages.push("RU".into());
    }
    // Promote RU to the front if present
    if let Some(pos) = languages.iter().position(|l| l == "RU") {
        let ru = languages.remove(pos);
        languages.insert(0, ru);
    }
    let has_rus = languages.iter().any(|l| l == "RU");

    let (valid, validation_error) = if pkg_declared_size > size_bytes {
        (false, format!("Truncated PKG: {} < {} bytes", size_bytes, pkg_declared_size))
    } else {
        (true, String::new())
    };

    Ok(PkgMetadata {
        path: display_path.to_string(),
        file_name,
        title,
        title_id: if title_id.is_empty() { "Unknown".into() } else { title_id },
        content_id,
        version,
        app_ver,
        pkg_ver,
        sdk_ver,
        creation_date,
        region,
        category,
        sfo_category,
        min_fw,
        languages,
        has_rus,
        is_fpkg,
        parental_level,
        vr_support,
        pro_enhanced,
        hdr_support,
        keystone_present,
        keystone_sha256,
        size_bytes,
        pkg_declared_size,
        has_icon,
        valid,
        validation_error,
        sfo_entries,
    })
}

pub fn extract_pkg_keystone(path: &Path) -> Result<Vec<u8>> {
    let mut f = File::open(path)?;
    let size_bytes = f.metadata()?.len();
    let mut hdr = [0u8; 0x40];
    f.read_exact(&mut hdr)?;
    if &hdr[0..4] != PKG_MAGIC {
        return Err(anyhow!("Invalid PKG magic"));
    }
    let entry_count = u32::from_be_bytes(hdr[0x10..0x14].try_into()?) as usize;
    let table_offset = u32::from_be_bytes(hdr[0x18..0x1C].try_into()?) as u64;
    let table_len = validate_pkg_table_bounds(entry_count, table_offset, size_bytes)?;
    f.seek(SeekFrom::Start(table_offset))?;
    let mut table = vec![0u8; table_len];
    f.read_exact(&mut table)?;
    for i in 0..entry_count {
        let row = &table[i * 32..(i + 1) * 32];
        let id = u32::from_be_bytes(row[0..4].try_into()?);
        let flags1 = u32::from_be_bytes(row[8..12].try_into()?);
        let off = u32::from_be_bytes(row[16..20].try_into()?) as u64;
        let sz = u32::from_be_bytes(row[20..24].try_into()?) as usize;
        let within = off.checked_add(sz as u64).map(|e| e <= size_bytes).unwrap_or(false);
        if id == 0x0010 && sz > 0 && sz <= 4096 && within {
            if (flags1 & 0x8000_0000) != 0 {
                return Err(anyhow!("Keystone entry (0x0010) is encrypted in this PKG"));
            }
            let mut buf = vec![0u8; sz];
            f.seek(SeekFrom::Start(off))?;
            f.read_exact(&mut buf)?;
            return Ok(buf);
        }
    }
    Err(anyhow!("Keystone entry (0x0010) not found in PKG"))
}

pub fn inject_pkg_keystone_inplace(pkg_path: &Path, keystone: &[u8]) -> Result<()> {
    if keystone.is_empty() || keystone.len() > 4096 {
        return Err(anyhow!("Invalid keystone size ({} bytes)", keystone.len()));
    }
    let mut f = OpenOptions::new().read(true).write(true).open(pkg_path)?;
    let size_bytes = f.metadata()?.len();
    let mut hdr = [0u8; 0x40];
    f.read_exact(&mut hdr)?;
    if &hdr[0..4] != PKG_MAGIC {
        return Err(anyhow!("Invalid PKG magic"));
    }
    let entry_count = u32::from_be_bytes(hdr[0x10..0x14].try_into()?) as usize;
    let table_offset = u32::from_be_bytes(hdr[0x18..0x1C].try_into()?) as u64;
    let table_len = validate_pkg_table_bounds(entry_count, table_offset, size_bytes)?;
    f.seek(SeekFrom::Start(table_offset))?;
    let mut table = vec![0u8; table_len];
    f.read_exact(&mut table)?;

    let mut ks_slot: Option<(usize, u64, usize)> = None;
    let mut digests_off: Option<(u64, usize)> = None;
    for i in 0..entry_count {
        let row = &table[i * 32..(i + 1) * 32];
        let id = u32::from_be_bytes(row[0..4].try_into()?);
        let flags1 = u32::from_be_bytes(row[8..12].try_into()?);
        let off = u32::from_be_bytes(row[16..20].try_into()?) as u64;
        let sz = u32::from_be_bytes(row[20..24].try_into()?) as usize;
        let within = off.checked_add(sz as u64).map(|e| e <= size_bytes).unwrap_or(false);
        if id == 0x0010 {
            if (flags1 & 0x8000_0000) != 0 {
                return Err(anyhow!("Target keystone is encrypted"));
            }
            if sz == 0 || sz > 4096 || !within {
                return Err(anyhow!("Target keystone entry out of bounds"));
            }
            ks_slot = Some((i, off, sz));
        } else if id == 0x0001 && sz >= table_len && within {
            digests_off = Some((off, sz));
        }
    }
    let Some((idx, ks_off, ks_sz)) = ks_slot else {
        return Err(anyhow!("Keystone entry (0x0010) not found in target PKG"));
    };
    if keystone.len() > ks_sz {
        return Err(anyhow!("Keystone ({} B) exceeds target slot ({} B)", keystone.len(), ks_sz));
    }
    let mut buf = vec![0u8; ks_sz];
    buf[..keystone.len()].copy_from_slice(keystone);
    f.seek(SeekFrom::Start(ks_off))?;
    f.write_all(&buf)?;
    if let Some((d_off, _)) = digests_off {
        let hash = Sha256::digest(&buf);
        if let Some(pos) = d_off.checked_add((idx as u64).saturating_mul(32)) {
            if pos.checked_add(32).map(|e| e <= size_bytes).unwrap_or(false) {
                f.seek(SeekFrom::Start(pos))?;
                f.write_all(&hash)?;
            }
        }
    }
    f.flush()?;
    Ok(())
}

pub fn validate_pkg_deep(path: &Path) -> Result<PkgValidationReport> {
    let mut f = File::open(path)?;
    let file_size = f.metadata()?.len();
    let mut issues = Vec::new();
    let mut hdr = [0u8; 0x200];
    let n = f.read(&mut hdr)?;
    let magic_ok = n >= 0x100 && &hdr[0..4] == PKG_MAGIC;
    if !magic_ok {
        issues.push("Invalid PKG magic header (expected 7F 43 4E 54)".into());
        return Ok(PkgValidationReport {
            valid: false, file_size, declared_size: 0, magic_ok: false, table_ok: false,
            sfo_ok: false, digests_checked: 0, digests_failed: 0, is_fpkg: false,
            keystone_present: false, keystone_sha256: String::new(), issues,
        });
    }
    let pkg_flags = u32::from_be_bytes(hdr[0x04..0x08].try_into().unwrap_or([0; 4]));
    let entry_count = u32::from_be_bytes(hdr[0x10..0x14].try_into()?) as usize;
    let table_offset = u32::from_be_bytes(hdr[0x18..0x1C].try_into()?) as u64;
    let body_offset = u64::from_be_bytes(hdr[0x20..0x28].try_into().unwrap_or([0; 8]));
    let body_size = u64::from_be_bytes(hdr[0x28..0x30].try_into().unwrap_or([0; 8]));
    let declared_size = if body_offset > 0 && body_size > 0 {
        body_offset.checked_add(body_size).unwrap_or(u64::MAX)
    } else {
        0
    };
    if declared_size > file_size {
        issues.push(format!("Truncated PKG: file is {file_size} bytes, header declares {declared_size} bytes"));
    }

    let table_ok = validate_pkg_table_bounds(entry_count, table_offset, file_size).is_ok();
    if !table_ok {
        issues.push("Entry table out of bounds or corrupted".into());
        return Ok(PkgValidationReport {
            valid: false, file_size, declared_size, magic_ok, table_ok: false,
            sfo_ok: false, digests_checked: 0, digests_failed: 0,
            is_fpkg: (pkg_flags & 0x8000_0000) != 0,
            keystone_present: false, keystone_sha256: String::new(), issues,
        });
    }

    f.seek(SeekFrom::Start(table_offset))?;
    let mut table = vec![0u8; entry_count * 32];
    f.read_exact(&mut table)?;

    let mut digests = Vec::new();
    let mut sfo_ok = false;
    let mut is_fpkg = (pkg_flags & 0x8000_0000) != 0;
    let mut keystone_present = false;
    let mut keystone_sha256 = String::new();
    let mut digests_checked = 0usize;
    let mut digests_failed = 0usize;

    for i in 0..entry_count {
        let row = &table[i * 32..(i + 1) * 32];
        let id = u32::from_be_bytes(row[0..4].try_into()?);
        let off = u32::from_be_bytes(row[16..20].try_into()?) as u64;
        let sz = u32::from_be_bytes(row[20..24].try_into()?) as usize;
        if id == 0x0001 && sz >= entry_count * 32 && off.checked_add(sz as u64).map(|end| end <= file_size).unwrap_or(false) {
            digests = vec![0u8; entry_count * 32];
            f.seek(SeekFrom::Start(off))?;
            let _ = f.read_exact(&mut digests);
        }
    }

    for i in 0..entry_count {
        let row = &table[i * 32..(i + 1) * 32];
        let id = u32::from_be_bytes(row[0..4].try_into()?);
        let flags1 = u32::from_be_bytes(row[8..12].try_into()?);
        let off = u32::from_be_bytes(row[16..20].try_into()?) as u64;
        let sz = u32::from_be_bytes(row[20..24].try_into()?) as usize;
        if id == 0x0001 { continue; }
        if off.checked_add(sz as u64).map(|end| end > file_size).unwrap_or(true) {
            issues.push(format!("Entry 0x{id:04X} extends past EOF"));
            continue;
        }
        let check_entry = matches!(id, 0x1000 | 0x1200 | 0x0010) && (flags1 & 0x8000_0000) == 0 && sz > 0 && sz <= 8 * 1024 * 1024;
        if !check_entry { continue; }

        let mut buf = vec![0u8; sz];
        f.seek(SeekFrom::Start(off))?;
        if f.read_exact(&mut buf).is_err() {
            issues.push(format!("Failed reading entry 0x{id:04X}"));
            continue;
        }
        if id == 0x1000 {
            if let Ok(doc) = SfoDocument::parse(&buf) {
                sfo_ok = true;
                let pti = doc.get_str("PUBTOOLINFO");
                if !pti.is_empty() && parse_pubtoolinfo(&pti).2 {
                    is_fpkg = true;
                }
            } else {
                issues.push("param.sfo (0x1000) failed to parse".into());
            }
        } else if id == 0x0010 {
            keystone_present = true;
            keystone_sha256 = format!("{:x}", Sha256::digest(&buf))[..16].to_string();
        }
        if digests.len() >= (i + 1) * 32 {
            let stored = &digests[i * 32..(i + 1) * 32];
            if stored.iter().any(|&b| b != 0) {
                digests_checked += 1;
                let actual = Sha256::digest(&buf);
                if &actual[..] != stored {
                    digests_failed += 1;
                    issues.push(format!("SHA-256 mismatch on entry 0x{id:04X} (CE-36244-9 risk)"));
                }
            }
        }
    }

    let valid = magic_ok && table_ok && sfo_ok && declared_size <= file_size && digests_failed == 0;
    Ok(PkgValidationReport {
        valid, file_size, declared_size, magic_ok, table_ok, sfo_ok,
        digests_checked, digests_failed, is_fpkg, keystone_present, keystone_sha256, issues,
    })
}

/// Rename a PKG file on disk (preserving .pkg extension), restoring original 1.4.0 functionality.
pub fn rename_pkg_file_on_disk(path: &Path, new_name: &str) -> Result<PathBuf> {
    if !path.is_file() {
        return Err(anyhow!("PKG file not found: {}", path.display()));
    }
    let mut clean: String = new_name
        .trim()
        .chars()
        .filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    if clean.is_empty() {
        return Err(anyhow!("New filename cannot be empty"));
    }
    if !clean.to_ascii_lowercase().ends_with(".pkg") {
        clean.push_str(".pkg");
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let target = parent.join(&clean);
    if target.exists() && target != path {
        return Err(anyhow!("File already exists: {}", target.display()));
    }
    fs::rename(path, &target)?;
    Ok(target)
}

fn is_valid_img_magic(buf: &[u8]) -> bool {
    (buf.len() >= 8 && &buf[0..8] == b"\x89PNG\r\n\x1a\n")
        || (buf.len() >= 3 && buf[0] == 0xFF && buf[1] == 0xD8 && buf[2] == 0xFF)
}

pub fn extract_pkg_icon_png(path: &Path) -> Option<Vec<u8>> {
    let mut f = File::open(path).ok()?;
    let size_bytes = f.metadata().ok()?.len();
    let mut hdr = [0u8; 0x40];
    f.read_exact(&mut hdr).ok()?;
    if &hdr[0..4] != PKG_MAGIC { return None; }
    let entry_count = u32::from_be_bytes(hdr[0x10..0x14].try_into().ok()?) as usize;
    let table_offset = u32::from_be_bytes(hdr[0x18..0x1C].try_into().ok()?) as u64;
    if entry_count > 0 && entry_count <= 4096 {
        f.seek(SeekFrom::Start(table_offset)).ok()?;
        let mut table = vec![0u8; entry_count * 32];
        if f.read_exact(&mut table).is_ok() {
            for i in 0..entry_count {
                let row = &table[i * 32..(i + 1) * 32];
                let id = u32::from_be_bytes(row[0..4].try_into().ok()?);
                let flags1 = u32::from_be_bytes(row[8..12].try_into().ok()?);
                if id == 0x1200 && (flags1 & 0x8000_0000) == 0 {
                    let off = u32::from_be_bytes(row[16..20].try_into().ok()?) as u64;
                    let sz = u32::from_be_bytes(row[20..24].try_into().ok()?) as usize;
                    if sz >= 1024 && sz < 8 * 1024 * 1024 && off + sz as u64 <= size_bytes {
                        let mut buf = vec![0u8; sz];
                        if f.seek(SeekFrom::Start(off)).is_ok() && f.read_exact(&mut buf).is_ok() && is_valid_img_magic(&buf) {
                            return Some(buf);
                        }
                    }
                }
            }
        }
    }

    // Fallback brute-force content scan (first 16 MB): pick smallest valid PNG/JPEG (4 KB .. 2 MB)
    let scan_sz = (size_bytes.min(16 * 1024 * 1024)) as usize;
    let mut data = vec![0u8; scan_sz];
    f.seek(SeekFrom::Start(0)).ok()?;
    let read_n = f.read(&mut data).ok()?;
    data.truncate(read_n);

    let png_sig = b"\x89PNG\r\n\x1a\n";
    let png_iend = b"IEND\xaeB`\x82";
    let mut best: Option<&[u8]> = None;

    let mut pos = 0usize;
    while pos + 8 < data.len() {
        if let Some(rel) = data[pos..].windows(png_sig.len()).position(|w| w == png_sig) {
            let start = pos + rel;
            if let Some(erel) = data[start + 8..].windows(png_iend.len()).position(|w| w == png_iend) {
                let end = start + 8 + erel + png_iend.len();
                let len = end - start;
                if (4096..=2 * 1024 * 1024).contains(&len) {
                    if best.map(|b| len < b.len()).unwrap_or(true) {
                        best = Some(&data[start..end]);
                    }
                }
                pos = end;
                continue;
            }
            pos = start + 8;
        } else {
            break;
        }
    }

    if let Some(b) = best {
        return Some(b.to_vec());
    }

    // Scan JPEG markers if no PNG found
    pos = 0;
    while pos + 4 < data.len() {
        if let Some(rel) = data[pos..].windows(3).position(|w| w == [0xFF, 0xD8, 0xFF]) {
            let start = pos + rel;
            if let Some(erel) = data[start + 3..].windows(2).position(|w| w == [0xFF, 0xD9]) {
                let end = start + 3 + erel + 2;
                let len = end - start;
                if (4096..=2 * 1024 * 1024).contains(&len) {
                    if best.map(|b| len < b.len()).unwrap_or(true) {
                        best = Some(&data[start..end]);
                    }
                }
                pos = end;
                continue;
            }
            pos = start + 3;
        } else {
            break;
        }
    }

    best.map(|b| b.to_vec())
}

const SONY_TMDB_HMAC_KEY_HEX: &str = "F5DE66D2680E255B2DF79E74F890EBF349262F618BCAE2A9ACCDEE5156CE8DF2CDF2D48C71173CDC2594465B87405D197CF1AED3B7E9671EEB56CA6753C2E6B0";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SonyTmdbInfo {
    pub title_id: String,
    pub name: String,
    pub icon_url: String,
}

fn decode_hex_bytes(hex_s: &str) -> Vec<u8> {
    let bytes = hex_s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0;
    while i + 1 < bytes.len() {
        let hi = (bytes[i] as char).to_digit(16);
        let lo = (bytes[i + 1] as char).to_digit(16);
        if let (Some(h), Some(l)) = (hi, lo) {
            out.push(((h << 4) | l) as u8);
        }
        i += 2;
    }
    out
}

/// Build the official Sony PS4 TMDB2 metadata JSON URL for a given `CUSAxxxxx` Title ID.
pub fn build_sony_tmdb_url(title_id: &str) -> Option<String> {
    use hmac::{Hmac, Mac};
    type HmacSha1 = Hmac<sha1::Sha1>;

    let tid = title_id.trim().to_ascii_uppercase();
    if tid.len() != 9 || !tid.starts_with("CUSA") || !tid[4..].chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let np_id = format!("{tid}_00");
    let key = decode_hex_bytes(SONY_TMDB_HMAC_KEY_HEX);
    let mut mac = HmacSha1::new_from_slice(&key).ok()?;
    mac.update(np_id.as_bytes());
    let sig = mac.finalize().into_bytes();
    let mut hash = String::with_capacity(40);
    for b in sig {
        use std::fmt::Write;
        let _ = write!(&mut hash, "{:02X}", b);
    }
    Some(format!("https://tmdb.np.dl.playstation.net/tmdb2/{np_id}_{hash}/{np_id}.json"))
}

async fn read_body_capped(mut resp: reqwest::Response, max_bytes: usize) -> Option<Vec<u8>> {
    if let Some(cl) = resp.content_length() {
        if cl as usize > max_bytes {
            return None;
        }
    }
    let mut out = Vec::new();
    loop {
        match resp.chunk().await {
            Ok(Some(chunk)) => {
                if out.len().saturating_add(chunk.len()) > max_bytes {
                    return None;
                }
                out.extend_from_slice(&chunk);
            }
            Ok(None) => break,
            Err(_) => return None,
        }
    }
    if out.is_empty() { None } else { Some(out) }
}

fn is_allowed_steam_image_url(u: &str) -> bool {
    let Ok(p) = url::Url::parse(u) else { return false; };
    if p.scheme() != "https" { return false; }
    let Some(h) = p.host_str().map(|s| s.to_ascii_lowercase()) else { return false; };
    h == "steamstatic.com" || h.ends_with(".steamstatic.com")
        || h == "steampowered.com" || h.ends_with(".steampowered.com")
        || h == "akamaihd.net" || h.ends_with(".akamaihd.net")
}

fn is_allowed_psstore_image_url(u: &str) -> bool {
    let Ok(p) = url::Url::parse(u) else { return false; };
    if p.scheme() != "https" { return false; }
    let Some(h) = p.host_str().map(|s| s.to_ascii_lowercase()) else { return false; };
    h == "playstation.net" || h.ends_with(".playstation.net")
        || h == "playstation.com" || h.ends_with(".playstation.com")
}

/// Computes normalized token overlap score in [0.0, 1.0] between query and candidate game title,
/// penalizing unmatched extra sequel/numeral tokens so "God of War" does not match "God of War II".
pub fn title_token_overlap_score(query: &str, candidate: &str) -> f32 {
    let norm = |s: &str| -> Vec<String> {
        s.to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect::<String>()
            .split_whitespace()
            .filter(|w| !matches!(*w, "the" | "of" | "and" | "for" | "in" | "a" | "an" | "tm" | "edition" | "ps4" | "ps5" | "remastered" | "game" | "year"))
            .map(|w| w.to_string())
            .collect()
    };
    let q_toks = norm(query);
    let c_toks = norm(candidate);
    if q_toks.is_empty() || c_toks.is_empty() {
        return 0.0;
    }
    let matched_q = q_toks.iter().filter(|qt| c_toks.iter().any(|ct| ct == *qt)).count();
    if matched_q == 0 {
        return 0.0;
    }
    let recall = matched_q as f32 / q_toks.len() as f32;
    let precision = matched_q as f32 / c_toks.len() as f32;
    let mut score = recall * 0.56 + precision * 0.44;
    let extra_c = c_toks.len().saturating_sub(matched_q);
    let has_extra_seq = c_toks.iter().any(|t| {
        !q_toks.contains(t)
            && (t.chars().all(|c| c.is_ascii_digit())
                || matches!(t.as_str(), "ii" | "iii" | "iv" | "vi" | "vii" | "viii" | "ix" | "xi" | "xii" | "ragnarok" | "part"))
    });
    if has_extra_seq && extra_c > 0 {
        score *= 0.45;
    }
    score
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CoverLookupEntry {
    url: String,
    ts: i64,
}

fn cover_lookup_cache() -> &'static std::sync::RwLock<std::collections::HashMap<String, CoverLookupEntry>> {
    use std::sync::{OnceLock, RwLock};
    static CACHE: OnceLock<RwLock<std::collections::HashMap<String, CoverLookupEntry>>> = OnceLock::new();
    CACHE.get_or_init(|| RwLock::new(std::collections::HashMap::new()))
}

fn ensure_cover_lookup_loaded(cache_dir: &Path) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static LOADED: AtomicBool = AtomicBool::new(false);
    if LOADED.swap(true, Ordering::AcqRel) {
        return;
    }
    let p = cache_dir.join("cover_lookup_cache.json");
    if let Ok(raw) = std::fs::read_to_string(&p) {
        if let Ok(map) = serde_json::from_str::<std::collections::HashMap<String, CoverLookupEntry>>(&raw) {
            if let Ok(mut w) = cover_lookup_cache().write() {
                let now = chrono::Utc::now().timestamp();
                for (k, v) in map {
                    if now - v.ts < 7 * 86400 {
                        w.insert(k, v);
                    }
                }
            }
        }
    }
}

fn get_cached_cover_lookup_url(cache_dir: &Path, key: &str) -> Option<String> {
    ensure_cover_lookup_loaded(cache_dir);
    let now = chrono::Utc::now().timestamp();
    let g = cover_lookup_cache().read().ok()?;
    let entry = g.get(key)?;
    if now - entry.ts < 7 * 86400 { Some(entry.url.clone()) } else { None }
}

fn put_cached_cover_lookup_url(cache_dir: &Path, key: String, url: String) {
    ensure_cover_lookup_loaded(cache_dir);
    let now = chrono::Utc::now().timestamp();
    let snap = {
        let Ok(mut w) = cover_lookup_cache().write() else { return; };
        if w.len() >= 2000 {
            w.retain(|_, v| now - v.ts < 7 * 86400);
            if w.len() >= 2000 {
                let oldest = w.iter().min_by_key(|(_, v)| v.ts).map(|(k, _)| k.clone());
                if let Some(k) = oldest { w.remove(&k); }
            }
        }
        w.insert(key, CoverLookupEntry { url, ts: now });
        w.clone()
    };
    let p = cache_dir.join("cover_lookup_cache.json");
    if let Ok(json_bytes) = serde_json::to_vec(&snap) {
        let _ = crate::storage::atomic_write(&p, &json_bytes);
    }
}

/// Fetch official Sony PS4 TMDB2 game title and 512x512 icon URL for a `CUSAxxxxx` Title ID.
/// Cached in memory and under `{cache_dir}/tmdb_meta/{TID}.json`.
pub async fn fetch_sony_tmdb_info(title_id: &str, cache_dir: Option<&Path>) -> Option<SonyTmdbInfo> {
    use std::collections::HashMap;
    use std::sync::{Arc, OnceLock, RwLock};
    use std::time::Duration;

    static TMDB_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    static TMDB_MEM: OnceLock<RwLock<HashMap<String, Option<SonyTmdbInfo>>>> = OnceLock::new();

    let tid = title_id.trim().to_ascii_uppercase();
    let url = build_sony_tmdb_url(&tid)?;
    let mem = TMDB_MEM.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(g) = mem.read() {
        if let Some(hit) = g.get(&tid) {
            return hit.clone();
        }
    }
    let disk_path = cache_dir.map(|d| d.join("tmdb_meta").join(format!("{tid}.json")));
    if let Some(ref dp) = disk_path {
        if let Ok(raw) = std::fs::read_to_string(dp) {
            if let Ok(info) = serde_json::from_str::<SonyTmdbInfo>(&raw) {
                if !info.name.is_empty() {
                    if let Ok(mut w) = mem.write() {
                        if w.len() > 1000 { w.clear(); }
                        w.insert(tid.clone(), Some(info.clone()));
                    }
                    return Some(info);
                }
            }
        }
    }
    let client = TMDB_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (PlayStation 4)")
            .redirect(crate::web::ssrf_redirect_policy())
            .dns_resolver(Arc::new(crate::services::cf_bypass::SsrfSafeSystemResolver))
            .pool_max_idle_per_host(12)
            .tcp_nodelay(true)
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap_or_default()
    });
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        if let Ok(mut w) = mem.write() {
            if w.len() > 1000 { w.clear(); }
            w.insert(tid, None);
        }
        return None;
    }
    let raw_json = read_body_capped(resp, 512 * 1024).await?;
    let val: serde_json::Value = serde_json::from_slice(&raw_json).ok()?;
    let names = val.get("names").and_then(|v| v.as_array());
    let name = names
        .and_then(|arr| {
            arr.iter()
                .find(|x| x.get("lang").and_then(|l| l.as_str()) == Some("en"))
                .or_else(|| arr.first())
                .and_then(|x| x.get("name").and_then(|n| n.as_str()))
        })
        .unwrap_or("")
        .trim()
        .to_string();
    let icon_url = val
        .get("icons")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|x| x.get("icon").and_then(|u| u.as_str()))
        .unwrap_or("")
        .trim()
        .to_string();
    if name.is_empty() && icon_url.is_empty() {
        if let Ok(mut w) = mem.write() {
            if w.len() > 1000 { w.clear(); }
            w.insert(tid, None);
        }
        return None;
    }
    let info = SonyTmdbInfo { title_id: tid.clone(), name, icon_url };
    if let Some(ref dp) = disk_path {
        if let Some(par) = dp.parent() { let _ = std::fs::create_dir_all(par); }
        if let Ok(s) = serde_json::to_string(&info) { let _ = crate::storage::atomic_write(dp, s.as_bytes()); }
    }
    if let Ok(mut w) = mem.write() {
        if w.len() > 1000 { w.clear(); }
        w.insert(tid, Some(info.clone()));
    }
    Some(info)
}

pub async fn fetch_online_cover_png(title_id: &str, cache_dir: &Path) -> Option<Vec<u8>> {
    use std::collections::HashMap;
    use std::sync::{OnceLock, RwLock};
    use std::time::{Duration, Instant};

    static COVER_HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    static COVER_FAIL_CACHE: OnceLock<RwLock<HashMap<String, Instant>>> = OnceLock::new();
    let fail_cache = COVER_FAIL_CACHE.get_or_init(|| RwLock::new(HashMap::new()));

    let tid = title_id.trim().to_ascii_uppercase();
    if tid.len() != 9 || !tid.starts_with("CUSA") || !tid[4..].chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let cache_path = cache_dir.join(format!("{tid}.png"));
    if let Ok(bytes) = std::fs::read(&cache_path) {
        let is_webp = bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP";
        if bytes.len() > 1024 && (is_valid_img_magic(&bytes) || is_webp) {
            return Some(bytes);
        }
    }
    if let Ok(g) = fail_cache.read() {
        if let Some(ts) = g.get(&tid) {
            if ts.elapsed() < Duration::from_secs(120) {
                return None;
            }
        }
    }
    let client = COVER_HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36")
            .redirect(crate::web::ssrf_redirect_policy())
            .dns_resolver(std::sync::Arc::new(crate::services::cf_bypass::SsrfSafeSystemResolver))
            .pool_max_idle_per_host(8)
            .pool_idle_timeout(Duration::from_secs(90))
            .tcp_nodelay(true)
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(4))
            .build()
            .unwrap_or_default()
    });
    let record_fail = |tid: String| {
        if let Ok(mut w) = fail_cache.write() {
            if w.len() >= 1000 {
                w.retain(|_, ts| ts.elapsed() < Duration::from_secs(120));
                if w.len() >= 1000 {
                    let oldest = w.iter().min_by_key(|(_, ts)| **ts).map(|(k, _)| k.clone());
                    if let Some(k) = oldest { w.remove(&k); }
                }
            }
            w.insert(tid, Instant::now());
        }
    };

    // Source #1: Official Sony PS4 TMDB2 CDN (~150ms, zero Cloudflare!)
    if let Some(info) = fetch_sony_tmdb_info(&tid, Some(cache_dir)).await {
        let icon_url = info.icon_url.trim();
        if icon_url.starts_with("https://") || icon_url.starts_with("http://") {
            let mut candidates = Vec::with_capacity(2);
            if let Some(rest) = icon_url.strip_prefix("http://") {
                candidates.push(format!("https://{rest}"));
            }
            if icon_url.starts_with("https://") {
                candidates.push(icon_url.to_string());
            }
            for cand in candidates {
                if crate::web::is_ssrf_blocked_async(&cand).await {
                    continue;
                }
                if let Ok(resp) = client.get(&cand).send().await {
                    if resp.status().is_success() {
                        if let Some(bytes) = read_body_capped(resp, 4 * 1024 * 1024).await {
                            let is_webp = bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP";
                            if bytes.len() >= 1024 && (is_valid_img_magic(&bytes) || is_webp) {
                                let _ = std::fs::create_dir_all(cache_dir);
                                let _ = crate::storage::atomic_write(&cache_path, &bytes);
                                return Some(bytes);
                            }
                        }
                    }
                }
            }
        }
    }

    // Source #2: OrbisPatches fallback via CF edge bypass (never stall 5s on direct!)
    let page_url = format!("https://orbispatches.com/{tid}");
    let html = crate::services::cf_bypass::smart_fetch_text(&page_url, &[], "", true, 5)
        .await
        .map(|(_, t)| t)
        .unwrap_or_default();
    if html.is_empty() {
        record_fail(tid);
        return None;
    }
    static RE_ORBIS: OnceLock<regex::Regex> = OnceLock::new();
    static RE_OG: OnceLock<regex::Regex> = OnceLock::new();
    static RE_CDN: OnceLock<regex::Regex> = OnceLock::new();
    let re_orbis = RE_ORBIS.get_or_init(|| regex::Regex::new(r#"(https?://cdn\.orbispatches\.com/titles/[^"'\s<>]+/icon0\.(?:webp|png|jpe?g))"#).unwrap());
    let re_og = RE_OG.get_or_init(|| regex::Regex::new(r#"(?i)property=["']og:image["'][^>]+content=["'](https?://[^"']+)["']"#).unwrap());
    let re_cdn = RE_CDN.get_or_init(|| regex::Regex::new(r#"(https?://(?:gs2-sec\.ww\.prod\.dl\.playstation\.net|image\.api\.playstation\.com|tmdb\.np\.dl\.playstation\.net)[^"'\s<>]+\.(?:png|jpe?g|webp))"#).unwrap());
    let Some(img_url) = re_orbis.captures(&html).map(|c| c[1].to_string())
        .or_else(|| re_og.captures(&html).map(|c| c[1].to_string()))
        .or_else(|| re_cdn.captures(&html).map(|c| c[1].to_string())) else {
        record_fail(tid);
        return None;
    };
    if crate::web::is_ssrf_blocked_async(&img_url).await {
        record_fail(tid);
        return None;
    }
    let bytes = crate::services::cf_bypass::smart_fetch_bytes(&img_url, &[], "", true, 6)
        .await
        .map(|(_, b)| b)
        .unwrap_or_default();
    let is_webp = bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP";
    if bytes.len() < 1024 || (!is_valid_img_magic(&bytes) && !is_webp) {
        record_fail(tid);
        return None;
    }
    let _ = std::fs::create_dir_all(cache_dir);
    let _ = crate::storage::atomic_write(&cache_path, &bytes);
    Some(bytes)
}

/// Fast PlayStation Store Chihiro cover search for PS4 exclusives (Bloodborne, TLOU, Days Gone, etc.).
pub async fn fetch_psstore_cover_by_title(title: &str, cache_path: &Path) -> Option<Vec<u8>> {
    use std::collections::HashMap;
    use std::sync::{OnceLock, RwLock};
    use std::time::{Duration, Instant};

    static PSS_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    static PSS_FAIL_CACHE: OnceLock<RwLock<HashMap<String, Instant>>> = OnceLock::new();

    let clean = crate::services::portals::clean_game_title(title);
    if clean.len() < 3 {
        return None;
    }
    let key = format!("pss:{}", clean.to_ascii_lowercase());
    let fail_cache = PSS_FAIL_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(g) = fail_cache.read() {
        if let Some(ts) = g.get(&key) {
            if ts.elapsed() < Duration::from_secs(60) {
                return None;
            }
        }
    }
    let client = PSS_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36")
            .redirect(crate::web::ssrf_redirect_policy())
            .dns_resolver(std::sync::Arc::new(crate::services::cf_bypass::SsrfSafeSystemResolver))
            .pool_max_idle_per_host(8)
            .pool_idle_timeout(Duration::from_secs(90))
            .tcp_nodelay(true)
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_millis(3500))
            .build()
            .unwrap_or_default()
    });
    let cache_dir = cache_path.parent().unwrap_or_else(|| Path::new("."));
    if let Some(cached_url) = get_cached_cover_lookup_url(cache_dir, &key) {
        if is_allowed_psstore_image_url(&cached_url) && !crate::web::is_ssrf_blocked_async(&cached_url).await {
            if let Ok(r) = client.get(&cached_url).send().await {
                if r.status().is_success() {
                    if let Some(bytes) = read_body_capped(r, 4 * 1024 * 1024).await {
                        let is_webp = bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP";
                        if bytes.len() >= 1024 && (is_valid_img_magic(&bytes) || is_webp) {
                            let _ = std::fs::create_dir_all(cache_dir);
                            let _ = crate::storage::atomic_write(cache_path, &bytes);
                            return Some(bytes);
                        }
                    }
                }
            }
        }
    }
    let enc: String = url::form_urlencoded::byte_serialize(clean.as_bytes()).collect();
    let endpoints = [
        format!("https://store.playstation.com/store/api/chihiro/00_09_000/tumbler/US/en/999/{enc}?suggested_size=10&mode=game"),
        format!("https://store.playstation.com/store/api/chihiro/00_09_000/tumbler/RU/ru/999/{enc}?suggested_size=10&mode=game"),
    ];
    let mut best_url: Option<(f32, String)> = None;
    for search_url in endpoints {
        let Ok(resp) = client.get(&search_url).send().await else { continue; };
        if !resp.status().is_success() { continue; }
        let Some(raw_json) = read_body_capped(resp, 512 * 1024).await else { continue; };
        let Ok(val) = serde_json::from_slice::<serde_json::Value>(&raw_json) else { continue; };
        let Some(links) = val.get("links").and_then(|v| v.as_array()) else { continue; };
        for link in links {
            let name = link.get("name").and_then(|v| v.as_str()).unwrap_or("");
            if name.is_empty() { continue; }
            let mut score = title_token_overlap_score(&clean, name);
            if score < 0.55 { continue; }
            let has_ps4 = link
                .get("playable_platform")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().any(|p| p.as_str().unwrap_or("").to_ascii_uppercase().contains("PS4")))
                .unwrap_or(false);
            if has_ps4 { score += 0.12; }
            let img_url = link
                .get("images")
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.first())
                .and_then(|i| i.get("url"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if img_url.is_empty() || !is_allowed_psstore_image_url(img_url) { continue; }
            if best_url.as_ref().map(|(bs, _)| score > *bs).unwrap_or(true) {
                best_url = Some((score, img_url.to_string()));
            }
        }
        if best_url.is_some() { break; }
    }
    if let Some((_, img_url)) = best_url {
        if !crate::web::is_ssrf_blocked_async(&img_url).await {
            if let Ok(r) = client.get(&img_url).send().await {
                if r.status().is_success() {
                    if let Some(bytes) = read_body_capped(r, 4 * 1024 * 1024).await {
                        let is_webp = bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP";
                        if bytes.len() >= 1024 && (is_valid_img_magic(&bytes) || is_webp) {
                            let _ = std::fs::create_dir_all(cache_dir);
                            let _ = crate::storage::atomic_write(cache_path, &bytes);
                            put_cached_cover_lookup_url(cache_dir, key, img_url);
                            return Some(bytes);
                        }
                    }
                }
            }
        }
    }
    if let Ok(mut w) = fail_cache.write() {
        if w.len() >= 1500 {
            w.retain(|_, ts| ts.elapsed() < Duration::from_secs(60));
            if w.len() >= 1500 {
                if let Some(oldest) = w.iter().min_by_key(|(_, ts)| **ts).map(|(x, _)| x.clone()) {
                    w.remove(&oldest);
                }
            }
        }
        w.insert(key, Instant::now());
    }
    None
}

/// Fast non-Cloudflare cover fallback for RuTracker titles without a CUSA ID via Steam Store Search API.
pub async fn fetch_steam_cover_by_title(title: &str, cache_path: &Path) -> Option<Vec<u8>> {
    use std::collections::HashMap;
    use std::sync::{OnceLock, RwLock};
    use std::time::{Duration, Instant};

    static STEAM_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    static STEAM_FAIL_CACHE: OnceLock<RwLock<HashMap<String, Instant>>> = OnceLock::new();

    let clean = crate::services::portals::clean_game_title(title);
    if clean.len() < 3 {
        return None;
    }
    let key = format!("steam:{}", clean.to_ascii_lowercase());
    let fail_cache = STEAM_FAIL_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(g) = fail_cache.read() {
        if let Some(ts) = g.get(&key) {
            if ts.elapsed() < Duration::from_secs(60) {
                return None;
            }
        }
    }
    let record_fail = |k: String| {
        if let Ok(mut w) = fail_cache.write() {
            if w.len() >= 1500 {
                w.retain(|_, ts| ts.elapsed() < Duration::from_secs(60));
                if w.len() >= 1500 {
                    let oldest = w.iter().min_by_key(|(_, ts)| **ts).map(|(x, _)| x.clone());
                    if let Some(x) = oldest { w.remove(&x); }
                }
            }
            w.insert(k, Instant::now());
        }
    };

    let client = STEAM_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36")
            .redirect(crate::web::ssrf_redirect_policy())
            .dns_resolver(std::sync::Arc::new(crate::services::cf_bypass::SsrfSafeSystemResolver))
            .pool_max_idle_per_host(8)
            .pool_idle_timeout(Duration::from_secs(90))
            .tcp_nodelay(true)
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_millis(3500))
            .build()
            .unwrap_or_default()
    });
    let cache_dir = cache_path.parent().unwrap_or_else(|| Path::new("."));
    if let Some(cached_url) = get_cached_cover_lookup_url(cache_dir, &key) {
        if is_allowed_steam_image_url(&cached_url) && !crate::web::is_ssrf_blocked_async(&cached_url).await {
            if let Ok(r) = client.get(&cached_url).send().await {
                if r.status().is_success() {
                    if let Some(bytes) = read_body_capped(r, 4 * 1024 * 1024).await {
                        let is_webp = bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP";
                        if bytes.len() >= 1024 && (is_valid_img_magic(&bytes) || is_webp) {
                            let _ = std::fs::create_dir_all(cache_dir);
                            let _ = crate::storage::atomic_write(cache_path, &bytes);
                            return Some(bytes);
                        }
                    }
                }
            }
        }
    }
    let enc: String = url::form_urlencoded::byte_serialize(clean.as_bytes()).collect();
    let search_url = format!("https://store.steampowered.com/api/storesearch/?term={enc}&l=english&cc=US");
    let resp = match client.get(&search_url).send().await {
        Ok(r) if r.status().is_success() => r,
        _ => {
            record_fail(key);
            return None;
        }
    };
    let raw_json = match read_body_capped(resp, 512 * 1024).await {
        Some(b) => b,
        None => {
            record_fail(key);
            return None;
        }
    };
    let val: serde_json::Value = match serde_json::from_slice(&raw_json) {
        Ok(v) => v,
        Err(_) => {
            record_fail(key);
            return None;
        }
    };
    let Some(items) = val.get("items").and_then(|v| v.as_array()) else {
        record_fail(key);
        return None;
    };
    let mut best_item: Option<(f32, &serde_json::Value)> = None;
    for item in items.iter().take(5) {
        let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let score = title_token_overlap_score(&clean, name);
        if score >= 0.55 && best_item.as_ref().map(|(bs, _)| score > *bs).unwrap_or(true) {
            best_item = Some((score, item));
        }
    }
    let Some((_, first)) = best_item else {
        record_fail(key);
        return None;
    };
    let mut img_urls = Vec::with_capacity(2);
    if let Some(app_id) = first.get("id").and_then(|v| v.as_u64()) {
        img_urls.push(format!("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{app_id}/library_600x900.jpg"));
    }
    if let Some(tiny) = first.get("tiny_image").and_then(|v| v.as_str()).filter(|s| is_allowed_steam_image_url(s)) {
        img_urls.push(tiny.to_string());
    }
    for img_url in img_urls {
        if !is_allowed_steam_image_url(&img_url) || crate::web::is_ssrf_blocked_async(&img_url).await {
            continue;
        }
        if let Ok(r) = client.get(&img_url).send().await {
            if r.status().is_success() {
                if let Some(bytes) = read_body_capped(r, 4 * 1024 * 1024).await {
                    let is_webp = bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP";
                    if bytes.len() >= 1024 && (is_valid_img_magic(&bytes) || is_webp) {
                        let _ = std::fs::create_dir_all(cache_dir);
                        let _ = crate::storage::atomic_write(cache_path, &bytes);
                        put_cached_cover_lookup_url(cache_dir, key, img_url);
                        return Some(bytes);
                    }
                }
            }
        }
    }
    record_fail(key);
    None
}

#[derive(Debug, Clone, Default)]
pub struct SteamGameMedia {
    pub cover_url: String,
    pub screenshots: Vec<String>,
    pub description: String,
    pub release_date: String,
    pub genre: String,
    pub developer: String,
}

/// Fetches Russian game description, genres, developer, release date, and HD screenshots
/// from Steam Store API with 30-min positive / 2-min negative in-memory caching.
pub async fn fetch_steam_game_media(title: &str) -> Option<SteamGameMedia> {
    use std::collections::HashMap;
    use std::sync::{OnceLock, RwLock};
    use std::time::{Duration, Instant};

    static MEDIA_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    static MEDIA_CACHE: OnceLock<RwLock<HashMap<String, (Instant, Option<SteamGameMedia>)>>> = OnceLock::new();

    let clean = crate::services::portals::clean_game_title(title);
    if clean.len() < 3 {
        return None;
    }
    let key = clean.to_ascii_lowercase();
    let cache = MEDIA_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(g) = cache.read() {
        if let Some((ts, cached)) = g.get(&key) {
            let ttl = if cached.is_some() { Duration::from_secs(1800) } else { Duration::from_secs(120) };
            if ts.elapsed() < ttl {
                return cached.clone();
            }
        }
    }
    let store = |k: String, v: Option<SteamGameMedia>| {
        if let Ok(mut w) = cache.write() {
            if w.len() >= 500 {
                w.retain(|_, (ts, val)| ts.elapsed() < if val.is_some() { Duration::from_secs(1800) } else { Duration::from_secs(120) });
                if w.len() >= 500 {
                    if let Some(oldest) = w.iter().min_by_key(|(_, (ts, _))| *ts).map(|(x, _)| x.clone()) {
                        w.remove(&oldest);
                    }
                }
            }
            w.insert(k, (Instant::now(), v));
        }
    };

    let client = MEDIA_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36")
            .redirect(crate::web::ssrf_redirect_policy())
            .dns_resolver(std::sync::Arc::new(crate::services::cf_bypass::SsrfSafeSystemResolver))
            .pool_max_idle_per_host(6)
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_millis(4000))
            .build()
            .unwrap_or_default()
    });
    let enc: String = url::form_urlencoded::byte_serialize(clean.as_bytes()).collect();
    let search_url = format!("https://store.steampowered.com/api/storesearch/?term={enc}&l=russian&cc=US");
    let resp = match client.get(&search_url).send().await {
        Ok(r) if r.status().is_success() => r,
        _ => { store(key, None); return None; }
    };
    let raw_s = match read_body_capped(resp, 512 * 1024).await {
        Some(b) => b,
        None => { store(key, None); return None; }
    };
    let val_s: serde_json::Value = match serde_json::from_slice(&raw_s) {
        Ok(v) => v,
        Err(_) => { store(key, None); return None; }
    };
    let Some(app_id) = val_s.pointer("/items/0/id").and_then(|v| v.as_u64()) else {
        store(key, None);
        return None;
    };
    let detail_url = format!("https://store.steampowered.com/api/appdetails?appids={app_id}&cc=US&l=russian");
    let resp_d = match client.get(&detail_url).send().await {
        Ok(r) if r.status().is_success() => r,
        _ => { store(key, None); return None; }
    };
    let raw_d = match read_body_capped(resp_d, 1024 * 1024).await {
        Some(b) => b,
        None => { store(key, None); return None; }
    };
    let val_d: serde_json::Value = match serde_json::from_slice(&raw_d) {
        Ok(v) => v,
        Err(_) => { store(key, None); return None; }
    };
    let aid_s = app_id.to_string();
    let Some(data) = val_d.get(&aid_s).and_then(|v| v.get("data")) else {
        store(key, None);
        return None;
    };
    let cover_url = format!("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{app_id}/library_600x900.jpg");
    let screenshots: Vec<String> = data
        .get("screenshots")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|s| s.get("path_full").and_then(|x| x.as_str()))
                .filter(|u| is_allowed_steam_image_url(u))
                .take(8)
                .map(|s| s.to_string())
                .collect()
        })
        .unwrap_or_default();
    let raw_desc = data.get("short_description").and_then(|v| v.as_str()).unwrap_or("");
    let tag_re = regex::Regex::new(r"<[^>]+>").ok();
    let description = tag_re
        .as_ref()
        .map(|re| re.replace_all(raw_desc, " ").replace("&quot;", "\"").replace("&amp;", "&").trim().to_string())
        .unwrap_or_else(|| raw_desc.trim().to_string());
    let release_date = data.pointer("/release_date/date").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let genre = data
        .get("genres")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|g| g.get("description").and_then(|x| x.as_str()))
                .take(3)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let developer = data
        .get("developers")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|d| d.as_str()).take(2).collect::<Vec<_>>().join(", "))
        .unwrap_or_default();
    let media = SteamGameMedia { cover_url, screenshots, description, release_date, genre, developer };
    store(key, Some(media.clone()));
    Some(media)
}

/// Mode 1: Fast In-Place FPKG internal name patch (< 50 ms!).
/// Updates TITLE and all localized TITLE_XX keys inside param.sfo keeping exact byte size,
/// then recomputes the SHA-256 entry digest inside entry 0x0001 (digests table) if present.
pub fn rename_pkg_inplace(pkg_path: &Path, new_title: &str) -> Result<usize> {
    if new_title.trim().is_empty() {
        return Err(anyhow!("New title cannot be empty"));
    }
    let mut f = OpenOptions::new().read(true).write(true).open(pkg_path)?;
    let size_bytes = f.metadata()?.len();
    let mut hdr = [0u8; 0x200];
    f.read_exact(&mut hdr)?;
    if &hdr[0..4] != PKG_MAGIC {
        return Err(anyhow!("Invalid PKG magic"));
    }
    let entry_count = u32::from_be_bytes(hdr[0x10..0x14].try_into()?) as usize;
    let table_offset = u32::from_be_bytes(hdr[0x18..0x1C].try_into()?) as u64;
    let table_len = validate_pkg_table_bounds(entry_count, table_offset, size_bytes)?;

    f.seek(SeekFrom::Start(table_offset))?;
    let mut table = vec![0u8; table_len];
    f.read_exact(&mut table)?;

    let mut sfo_idx: Option<usize> = None;
    let mut sfo_off = 0u64;
    let mut sfo_sz = 0usize;
    let mut digests_off: Option<(u64, usize)> = None;

    for i in 0..entry_count {
        let row = &table[i * 32..(i + 1) * 32];
        let id = u32::from_be_bytes(row[0..4].try_into()?);
        let off = u32::from_be_bytes(row[16..20].try_into()?) as u64;
        let sz = u32::from_be_bytes(row[20..24].try_into()?) as usize;
        let flags1 = u32::from_be_bytes(row[8..12].try_into()?);
        let within = off.checked_add(sz as u64).map(|e| e <= size_bytes).unwrap_or(false);
        if id == 0x1000 {
            if (flags1 & 0x8000_0000) != 0 {
                return Err(anyhow!("param.sfo is encrypted in this PKG - use Full Rebuild mode instead"));
            }
            if sz == 0 || sz > 512 * 1024 || !within {
                return Err(anyhow!("param.sfo entry out of bounds"));
            }
            sfo_idx = Some(i);
            sfo_off = off;
            sfo_sz = sz;
        } else if id == 0x0001 && sz >= table_len && within {
            digests_off = Some((off, sz));
        }
    }

    let Some(idx) = sfo_idx else {
        return Err(anyhow!("param.sfo entry (0x1000) not found inside PKG"));
    };
    let mut sfo_buf = vec![0u8; sfo_sz];
    f.seek(SeekFrom::Start(sfo_off))?;
    f.read_exact(&mut sfo_buf)?;

    let mut doc = SfoDocument::parse(&sfo_buf)?;
    let changed = doc.rename_all_titles(new_title.trim(), true);
    if changed == 0 {
        return Err(anyhow!("No TITLE fields found in param.sfo"));
    }

    let new_sfo = doc.serialize(Some(sfo_sz))?;
    f.seek(SeekFrom::Start(sfo_off))?;
    f.write_all(&new_sfo)?;

    // Update SHA-256 digest of param.sfo inside Entry 0x0001 (digests table)
    if let Some((d_off, _)) = digests_off {
        let hash = Sha256::digest(&new_sfo);
        f.seek(SeekFrom::Start(d_off + (idx as u64) * 32))?;
        f.write_all(&hash)?;
    }

    f.flush()?;
    Ok(changed)
}

/// Fast In-Place SFO Editor for FPKGs (< 50 ms!).
/// Patches arbitrary string or uint32 fields (e.g. TITLE, APP_VER, VERSION, SYSTEM_VER, SDK_VER,
/// PUBTOOL_VER, PUBTOOLINFO, ATTRIBUTE, ATTRIBUTE2, CATEGORY) preserving exact SFO byte size
/// and updating the entry 0x0001 SHA-256 digest automatically.
pub fn patch_pkg_sfo_inplace(pkg_path: &Path, updates: &[(String, String)]) -> Result<usize> {
    if updates.is_empty() {
        return Err(anyhow!("No SFO updates supplied"));
    }
    let mut f = OpenOptions::new().read(true).write(true).open(pkg_path)?;
    let size_bytes = f.metadata()?.len();
    let mut hdr = [0u8; 0x200];
    f.read_exact(&mut hdr)?;
    if &hdr[0..4] != PKG_MAGIC {
        return Err(anyhow!("Invalid PKG magic"));
    }
    let entry_count = u32::from_be_bytes(hdr[0x10..0x14].try_into()?) as usize;
    let table_offset = u32::from_be_bytes(hdr[0x18..0x1C].try_into()?) as u64;
    let table_len = validate_pkg_table_bounds(entry_count, table_offset, size_bytes)?;

    f.seek(SeekFrom::Start(table_offset))?;
    let mut table = vec![0u8; table_len];
    f.read_exact(&mut table)?;

    let mut sfo_idx: Option<usize> = None;
    let mut sfo_off = 0u64;
    let mut sfo_sz = 0usize;
    let mut digests_off: Option<(u64, usize)> = None;

    for i in 0..entry_count {
        let row = &table[i * 32..(i + 1) * 32];
        let id = u32::from_be_bytes(row[0..4].try_into()?);
        let off = u32::from_be_bytes(row[16..20].try_into()?) as u64;
        let sz = u32::from_be_bytes(row[20..24].try_into()?) as usize;
        let flags1 = u32::from_be_bytes(row[8..12].try_into()?);
        let within = off.checked_add(sz as u64).map(|e| e <= size_bytes).unwrap_or(false);
        if id == 0x1000 {
            if (flags1 & 0x8000_0000) != 0 {
                return Err(anyhow!("param.sfo is encrypted in this PKG - use Full Rebuild mode"));
            }
            if sz == 0 || sz > 512 * 1024 || !within {
                return Err(anyhow!("param.sfo entry out of bounds"));
            }
            sfo_idx = Some(i);
            sfo_off = off;
            sfo_sz = sz;
        } else if id == 0x0001 && sz >= table_len && within {
            digests_off = Some((off, sz));
        }
    }

    let Some(idx) = sfo_idx else {
        return Err(anyhow!("param.sfo entry (0x1000) not found inside PKG"));
    };
    let mut sfo_buf = vec![0u8; sfo_sz];
    f.seek(SeekFrom::Start(sfo_off))?;
    f.read_exact(&mut sfo_buf)?;

    let mut doc = SfoDocument::parse(&sfo_buf)?;
    let mut changed = 0usize;
    for (k, raw_v) in updates {
        let key = k.trim();
        if key.is_empty() { continue; }
        let is_int = doc.entries.iter().any(|e| e.key == key && e.fmt == 0x0404);
        if is_int {
            let trimmed = raw_v.trim();
            let parsed = if let Some(hx) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
                u32::from_str_radix(hx, 16)
                    .map_err(|_| anyhow!("Invalid hex integer for SFO key '{key}': '{trimmed}'"))?
            } else {
                trimmed
                    .parse::<u32>()
                    .map_err(|_| anyhow!("Invalid integer for SFO key '{key}': '{trimmed}'"))?
            };
            if doc.set_int(key, parsed) {
                changed += 1;
            }
        } else if doc.set_str(key, raw_v, true) {
            changed += 1;
        } else {
            doc.upsert_str(key, raw_v, 0);
            changed += 1;
        }
    }
    if changed == 0 {
        return Err(anyhow!("No matching SFO fields updated"));
    }

    let new_sfo = doc.serialize(Some(sfo_sz))?;
    f.seek(SeekFrom::Start(sfo_off))?;
    f.write_all(&new_sfo)?;

    if let Some((d_off, _)) = digests_off {
        let hash = Sha256::digest(&new_sfo);
        f.seek(SeekFrom::Start(d_off + (idx as u64) * 32))?;
        f.write_all(&hash)?;
    }

    f.flush()?;
    Ok(changed)
}

/// Mode 2: Full FPKG rebuild with new internal title (uses tools/orbis-pub-cmd.exe on Windows).
pub fn rename_pkg_rebuild(pkg_path: &Path, new_title: &str, out_pkg_path: &Path, passcode: &str) -> Result<PathBuf> {
    let cmd_exe = find_tool_exe("orbis-pub-cmd.exe")
        .ok_or_else(|| anyhow!("tools/orbis-pub-cmd.exe not found"))?;
    let work_dir = std::env::temp_dir().join(format!("storm_rename_{}", rand::random::<u64>()));
    fs::create_dir_all(&work_dir)?;

    let pass = if passcode.len() == 32 { passcode } else { "00000000000000000000000000000000" };
    let mut ex = Command::new(&cmd_exe);
    hide_win(&mut ex);
    ex.args(["img_extract", "--passcode", pass])
        .arg(pkg_path)
        .arg(&work_dir);
    let out = ex.output()?;
    if !out.status.success() {
        let _ = fs::remove_dir_all(&work_dir);
        return Err(anyhow!("orbis-pub-cmd extract failed: {}", String::from_utf8_lossy(&out.stderr)));
    }

    merge_extracted_pkg_dirs(&work_dir)?;
    let sce_sys = work_dir.join("sce_sys");
    let sfo_path = sce_sys.join("param.sfo");
    let sfo_bytes = fs::read(&sfo_path)?;
    let mut doc = SfoDocument::parse(&sfo_bytes)?;
    doc.rename_all_titles(new_title.trim(), false);
    doc.normalize_for_orbis_build();
    let cid = doc.get_str("CONTENT_ID");
    let cat = doc.get_str("CATEGORY").to_ascii_lowercase();
    fs::write(&sfo_path, doc.serialize(None)?)?;

    let gp4_path = work_dir.join("project.gp4");
    generate_gp4(&work_dir, &gp4_path, &cid, &cat)?;

    let mut build = Command::new(&cmd_exe);
    hide_win(&mut build);
    build.args(["img_create", "--no_progress_bar"])
        .arg(&gp4_path)
        .arg(out_pkg_path);
    let bout = build.output()?;
    let _ = fs::remove_dir_all(&work_dir);
    if !bout.status.success() || !out_pkg_path.exists() {
        return Err(anyhow!("orbis-pub-cmd img_create failed: {}", String::from_utf8_lossy(&bout.stderr)));
    }
    Ok(out_pkg_path.to_path_buf())
}

fn merge_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let sp = entry.path();
        let dp = dst.join(entry.file_name());
        if sp.is_dir() {
            merge_dir_recursive(&sp, &dp)?;
            let _ = fs::remove_dir_all(&sp);
        } else {
            if dp.exists() {
                let _ = fs::remove_file(&dp);
            }
            if fs::rename(&sp, &dp).is_err() {
                fs::copy(&sp, &dp)?;
                let _ = fs::remove_file(&sp);
            }
        }
    }
    Ok(())
}

/// Merge `Image0/*` into `work_dir` and `Sc0/*` into `work_dir/sce_sys` recursively,
/// preserving `sce_sys/keystone`, `sce_sys/about/right.sprx`, and `param.sfo`.
pub fn merge_extracted_pkg_dirs(work_dir: &Path) -> Result<()> {
    let img0 = work_dir.join("Image0");
    if img0.is_dir() {
        merge_dir_recursive(&img0, work_dir)?;
        let _ = fs::remove_dir_all(&img0);
    }
    let sc0 = work_dir.join("Sc0");
    if sc0.is_dir() {
        let sce_sys = work_dir.join("sce_sys");
        merge_dir_recursive(&sc0, &sce_sys)?;
        let _ = fs::remove_dir_all(&sc0);
    }
    Ok(())
}

/// Generate a GP4 project using official `gengp4_patch.exe` / `gengp4_app.exe` when available,
/// falling back to the upgraded XML generator `write_gp4`.
pub fn generate_gp4(work_dir: &Path, gp4_path: &Path, content_id: &str, category: &str) -> Result<()> {
    let tool_opt = if category.starts_with("gp") {
        find_tool_exe("gengp4_patch.exe")
    } else if !category.starts_with("ac") {
        find_tool_exe("gengp4_app.exe")
    } else {
        None
    };

    if let Some(tool_exe) = tool_opt {
        let mut cmd = Command::new(&tool_exe);
        hide_win(&mut cmd);
        cmd.arg(work_dir);
        let _ = cmd.output();
        let trimmed = work_dir.to_string_lossy();
        let sibling_gp4 = PathBuf::from(format!("{}.gp4", trimmed.trim_end_matches(['\\', '/'])));
        if sibling_gp4.is_file() {
            let meta_len = fs::metadata(&sibling_gp4).map(|m| m.len()).unwrap_or(0);
            if meta_len > 0 {
                fs::copy(&sibling_gp4, gp4_path)?;
                let _ = fs::remove_file(&sibling_gp4);
                return Ok(());
            }
        }
    }

    write_gp4(work_dir, gp4_path, content_id, category)
}

fn emit_rootdir_xml(dir: &Path, indent: usize, esc: &dyn Fn(&str) -> String, out: &mut String) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut subdirs: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    subdirs.sort();
    for sd in subdirs {
        let Some(name) = sd.file_name().and_then(|n| n.to_str()) else { continue };
        let pad = " ".repeat(indent);
        let has_children = fs::read_dir(&sd)
            .ok()
            .map(|r| r.flatten().any(|e| e.path().is_dir()))
            .unwrap_or(false);
        if has_children {
            out.push_str(&format!("{pad}<dir targ_name=\"{}\">\n", esc(name)));
            emit_rootdir_xml(&sd, indent + 2, esc, out);
            out.push_str(&format!("{pad}</dir>\n"));
        } else {
            out.push_str(&format!("{pad}<dir targ_name=\"{}\"/>\n", esc(name)));
        }
    }
}

pub fn write_gp4(work_dir: &Path, gp4_path: &Path, content_id: &str, category: &str) -> Result<()> {
    let vol_type = if category.starts_with("ac") {
        "pkg_ps4_ac_data"
    } else if category.starts_with("gp") {
        "pkg_ps4_patch"
    } else {
        "pkg_ps4_app"
    };
    let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let esc = |s: &str| s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;");
    let safe_cid = esc(if content_id.is_empty() { "IV0000-CUSA00000_00-0000000000000000" } else { content_id });
    let extra_pkg_attrs = if vol_type == "pkg_ps4_app" {
        " storage_type=\"digital50\" app_type=\"full\""
    } else {
        ""
    };

    let mut xml = format!(
        "<?xml version=\"1.1\" encoding=\"utf-8\" standalone=\"yes\"?>\n\
         <psproject fmt=\"gp4\" version=\"1000\">\n  <volume>\n\
           <volume_type>{vol_type}</volume_type>\n\
           <volume_id>{safe_cid}</volume_id>\n\
           <volume_ts>{ts}</volume_ts>\n\
           <package content_id=\"{safe_cid}\" passcode=\"00000000000000000000000000000000\"{extra_pkg_attrs}/>\n\
           <chunk_info chunk_count=\"1\" scenario_count=\"1\">\n\
             <chunks><chunk id=\"0\" label=\"Chunk #0\"/></chunks>\n\
             <scenarios default_id=\"0\"><scenario id=\"0\" type=\"sp\" initial_chunk_count=\"1\" label=\"Scenario #0\">0</scenario></scenarios>\n\
           </chunk_info>\n\
         </volume>\n  <files>\n"
    );
    let excluded = [
        "license.dat",
        "license.info",
        "psreserved.dat",
        "playgo-chunk.dat",
        "playgo-chunk.sha",
        "playgo-manifest.xml",
        "right.sprx",
        "project.gp4",
        "backport.gp4",
    ];
    for entry in walkdir::WalkDir::new(work_dir).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() { continue; }
        let p = entry.path();
        let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
        if excluded.contains(&fname.as_str()) || fname.ends_with(".pkg") { continue; }
        let rel = p.strip_prefix(work_dir).unwrap_or(p).to_string_lossy().replace('\\', "/");
        xml.push_str(&format!("    <file targ_path=\"{}\" orig_path=\"{}\"/>\n", esc(&rel), esc(&p.to_string_lossy())));
    }
    xml.push_str("  </files>\n  <rootdir>\n");
    emit_rootdir_xml(work_dir, 4, &esc, &mut xml);
    xml.push_str("  </rootdir>\n</psproject>\n");
    fs::write(gp4_path, xml)?;
    Ok(())
}

/// Check compatibility of queued PKGs (missing Base for Patch/DLC, mismatched TitleID).
pub fn validate_pkg_batch(items: &[PkgMetadata]) -> Vec<String> {
    let mut warnings = Vec::new();
    let bases: std::collections::HashSet<&str> = items
        .iter()
        .filter(|i| i.category == "GAME")
        .map(|i| i.title_id.as_str())
        .collect();
    for item in items {
        if !item.valid {
            warnings.push(format!("{}: {}", item.file_name, item.validation_error));
        } else if (item.category == "UPDATE" || item.category == "DLC")
            && item.title_id != "Unknown"
            && !bases.contains(item.title_id.as_str())
        {
            warnings.push(format!("{} ({}): base game {} is not in queue", item.file_name, item.category, item.title_id));
        }
    }
    warnings
}

pub fn parse_sfo_file(path: &Path) -> Result<Vec<(String, String, bool)>> {
    let raw = fs::read(path)?;
    let doc = SfoDocument::parse(&raw)?;
    Ok(doc.list_entries())
}

pub fn save_sfo_file(path: &Path, entries: &[(String, String, bool)]) -> Result<()> {
    let mut doc = if path.is_file() {
        fs::read(path).ok().and_then(|b| SfoDocument::parse(&b).ok()).unwrap_or(SfoDocument { entries: Vec::new() })
    } else {
        SfoDocument { entries: Vec::new() }
    };
    let incoming_keys: std::collections::HashSet<&str> = entries.iter().map(|(k, _, _)| k.trim()).collect();
    doc.entries.retain(|e| incoming_keys.contains(e.key.as_str()));
    for (k, v, is_int) in entries {
        let key = k.trim();
        if key.is_empty() { continue; }
        if *is_int {
            let trimmed = v.trim();
            let parsed = if let Some(hx) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
                u32::from_str_radix(hx, 16)
                    .map_err(|_| anyhow!("Invalid hex integer for SFO key '{key}': '{trimmed}'"))?
            } else {
                trimmed
                    .parse::<u32>()
                    .map_err(|_| anyhow!("Invalid integer for SFO key '{key}': '{trimmed}'"))?
            };
            doc.upsert_int(key, parsed);
        } else {
            doc.upsert_str(key, v, 0);
        }
    }
    doc.entries.sort_by(|a, b| a.key.cmp(&b.key));
    let out = doc.serialize(None)?;
    if let Some(par) = path.parent() {
        fs::create_dir_all(par)?;
    }
    crate::storage::atomic_write(path, &out)?;
    Ok(())
}

pub fn extract_pkg_sfo_bytes(pkg_path: &Path) -> Result<Vec<u8>> {
    let mut f = File::open(pkg_path)?;
    let size_bytes = f.metadata()?.len();
    let mut hdr = [0u8; 0x40];
    f.read_exact(&mut hdr)?;
    if &hdr[0..4] != PKG_MAGIC {
        return Err(anyhow!("Invalid PKG magic"));
    }
    let entry_count = u32::from_be_bytes(hdr[0x10..0x14].try_into()?) as usize;
    let table_offset = u32::from_be_bytes(hdr[0x18..0x1C].try_into()?) as u64;
    let table_len = validate_pkg_table_bounds(entry_count, table_offset, size_bytes)?;
    f.seek(SeekFrom::Start(table_offset))?;
    let mut table = vec![0u8; table_len];
    f.read_exact(&mut table)?;
    for i in 0..entry_count {
        let row = &table[i * 32..(i + 1) * 32];
        let id = u32::from_be_bytes(row[0..4].try_into()?);
        let flags1 = u32::from_be_bytes(row[8..12].try_into()?);
        let off = u32::from_be_bytes(row[16..20].try_into()?) as u64;
        let sz = u32::from_be_bytes(row[20..24].try_into()?) as usize;
        if id == 0x1000 && sz > 0 && sz <= 512 * 1024 && off.checked_add(sz as u64).map(|e| e <= size_bytes).unwrap_or(false) {
            if (flags1 & 0x8000_0000) != 0 {
                return Err(anyhow!("param.sfo is encrypted in this PKG"));
            }
            let mut buf = vec![0u8; sz];
            f.seek(SeekFrom::Start(off))?;
            f.read_exact(&mut buf)?;
            return Ok(buf);
        }
    }
    Err(anyhow!("param.sfo entry (0x1000) not found in PKG"))
}

fn pkg_entry_display_name(id: u32) -> String {
    match id {
        0x0001 => "digests.bin".into(),
        0x0010 => "keystone".into(),
        0x0020 => "entry_keys".into(),
        0x0080 => "image_key".into(),
        0x0100 => "general_digests".into(),
        0x0200 => "metas".into(),
        0x0400 => "entry_names".into(),
        0x0401 => "license.dat".into(),
        0x0402 => "license.info".into(),
        0x0403 => "nptitle.dat".into(),
        0x0404 => "npbind.dat".into(),
        0x0405 => "selfinfo.dat".into(),
        0x0406 => "imageinfo.dat".into(),
        0x0407 => "target-deltainfo.dat".into(),
        0x0408 => "origin-deltainfo.dat".into(),
        0x0409 => "psreserved.dat".into(),
        0x1000 => "param.sfo".into(),
        0x1001 => "playgo-chunk.dat".into(),
        0x1002 => "playgo-chunk.sha".into(),
        0x1003 => "playgo-manifest.xml".into(),
        0x1004 => "pronunciation.xml".into(),
        0x1005 => "pronunciation.sig".into(),
        0x1006 => "pic1.png".into(),
        0x1007 => "pubtoolinfo.dat".into(),
        0x1008 => "app/playgo-chunk.dat".into(),
        0x1009 => "app/playgo-chunk.sha".into(),
        0x100A => "app/playgo-manifest.xml".into(),
        0x100B => "shareparam.json".into(),
        0x100C => "shareoverlayimage.png".into(),
        0x100D => "save_data.png".into(),
        0x100E => "shareprivacyguardimage.png".into(),
        0x1200 => "icon0.png".into(),
        0x1220 => "pic0.png".into(),
        0x1240 => "snd0.at9".into(),
        0x1260 => "changeinfo/changeinfo.xml".into(),
        0x1400 => "trophy/trophy00.trp".into(),
        _ => format!("entry_0x{id:04X}.bin"),
    }
}

/// Extract unencrypted Sc0 metadata/media assets natively from a PKG (instant, no passcode required).
pub fn extract_pkg_assets(pkg_path: &Path, out_dir: &Path) -> Result<Vec<String>> {
    let mut f = File::open(pkg_path)?;
    let size_bytes = f.metadata()?.len();
    let mut hdr = [0u8; 0x40];
    f.read_exact(&mut hdr)?;
    if &hdr[0..4] != PKG_MAGIC {
        return Err(anyhow!("Invalid PKG magic"));
    }
    let entry_count = u32::from_be_bytes(hdr[0x10..0x14].try_into()?) as usize;
    let table_offset = u32::from_be_bytes(hdr[0x18..0x1C].try_into()?) as u64;
    let table_len = validate_pkg_table_bounds(entry_count, table_offset, size_bytes)?;
    f.seek(SeekFrom::Start(table_offset))?;
    let mut table = vec![0u8; table_len];
    f.read_exact(&mut table)?;
    fs::create_dir_all(out_dir)?;
    let want_ids = [0x0010u32, 0x1000, 0x1006, 0x1200, 0x1220, 0x1240, 0x1260, 0x100B, 0x1400];
    let mut saved = Vec::new();
    for i in 0..entry_count {
        let row = &table[i * 32..(i + 1) * 32];
        let id = u32::from_be_bytes(row[0..4].try_into()?);
        let flags1 = u32::from_be_bytes(row[8..12].try_into()?);
        let off = u32::from_be_bytes(row[16..20].try_into()?) as u64;
        let sz = u32::from_be_bytes(row[20..24].try_into()?) as usize;
        if !want_ids.contains(&id) || (flags1 & 0x8000_0000) != 0 || sz == 0 || sz > 32 * 1024 * 1024 {
            continue;
        }
        if !off.checked_add(sz as u64).map(|e| e <= size_bytes).unwrap_or(false) {
            continue;
        }
        let mut buf = vec![0u8; sz];
        f.seek(SeekFrom::Start(off))?;
        if f.read_exact(&mut buf).is_ok() {
            let rel = pkg_entry_display_name(id);
            let dst = out_dir.join(&rel);
            if let Some(par) = dst.parent() {
                let _ = fs::create_dir_all(par);
            }
            if fs::write(&dst, &buf).is_ok() {
                saved.push(rel);
            }
        }
    }
    if saved.is_empty() {
        return Err(anyhow!("No unencrypted Sc0 assets found (try full extract with passcode)"));
    }
    Ok(saved)
}

/// Lists native PKG entry table rows and augments with `orbis-pub-cmd.exe img_file_list` when available.
pub fn list_pkg_entries(pkg_path: &Path, passcode: &str) -> Result<Vec<serde_json::Value>> {
    let mut f = File::open(pkg_path)?;
    let size_bytes = f.metadata()?.len();
    let mut hdr = [0u8; 0x40];
    f.read_exact(&mut hdr)?;
    if &hdr[0..4] != PKG_MAGIC {
        return Err(anyhow!("Invalid PKG magic"));
    }
    let entry_count = u32::from_be_bytes(hdr[0x10..0x14].try_into()?) as usize;
    let table_offset = u32::from_be_bytes(hdr[0x18..0x1C].try_into()?) as u64;
    let table_len = validate_pkg_table_bounds(entry_count, table_offset, size_bytes)?;
    f.seek(SeekFrom::Start(table_offset))?;
    let mut table = vec![0u8; table_len];
    f.read_exact(&mut table)?;
    let mut items = Vec::with_capacity(entry_count);
    for i in 0..entry_count {
        let row = &table[i * 32..(i + 1) * 32];
        let id = u32::from_be_bytes(row[0..4].try_into()?);
        let flags1 = u32::from_be_bytes(row[8..12].try_into()?);
        let off = u32::from_be_bytes(row[16..20].try_into()?) as u64;
        let sz = u32::from_be_bytes(row[20..24].try_into()?) as u64;
        items.push(serde_json::json!({
            "source": "table",
            "id": format!("0x{id:04X}"),
            "name": pkg_entry_display_name(id),
            "offset": off,
            "size": sz,
            "encrypted": (flags1 & 0x8000_0000) != 0,
        }));
    }
    if let Some(cmd_exe) = find_tool_exe("orbis-pub-cmd.exe") {
        let pass = if passcode.trim().len() == 32 { passcode.trim() } else { "00000000000000000000000000000000" };
        let mut cmd = Command::new(&cmd_exe);
        hide_win(&mut cmd);
        cmd.args(["img_file_list", "--passcode", pass]).arg(pkg_path);
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                let txt = String::from_utf8_lossy(&out.stdout);
                let mut seen: std::collections::HashSet<String> = items
                    .iter()
                    .filter_map(|v| v.get("name").and_then(|x| x.as_str()).map(String::from))
                    .collect();
                for line in txt.lines() {
                    let t = line.trim();
                    if t.is_empty() || t.starts_with('[') || !t.contains('/') { continue; }
                    if items.len() >= 1500 { break; }
                    if seen.insert(t.to_string()) {
                        items.push(serde_json::json!({
                            "source": "image0",
                            "id": "IMG",
                            "name": t,
                            "offset": 0,
                            "size": 0,
                            "encrypted": false,
                        }));
                    }
                }
            }
        }
    }
    Ok(items)
}

/// Replaces or injects an asset (`icon0.png`, `pic1.png`, `keystone`, `param.sfo`, or any relative path) into a PKG.
/// Uses instant in-place injection for `keystone` when unencrypted and size fits; otherwise rebuilds cleanly.
pub fn replace_pkg_asset_inplace_or_rebuild(
    pkg_path: &Path,
    entry_name: &str,
    asset_path: &Path,
    passcode: &str,
    out_dir: &Path,
) -> Result<PathBuf> {
    if !pkg_path.is_file() {
        return Err(anyhow!("PKG file not found: {}", pkg_path.display()));
    }
    if !asset_path.is_file() {
        return Err(anyhow!("Replacement file not found: {}", asset_path.display()));
    }
    let clean_entry = entry_name.trim().replace('\\', "/").trim_start_matches('/').to_string();
    let has_only_normal = !clean_entry.is_empty()
        && !clean_entry.contains(':')
        && Path::new(&clean_entry)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)));
    if !has_only_normal {
        return Err(anyhow!("Invalid target entry path: {entry_name}"));
    }
    if clean_entry.eq_ignore_ascii_case("keystone") || clean_entry.eq_ignore_ascii_case("sce_sys/keystone") {
        let ks = fs::read(asset_path)?;
        if inject_pkg_keystone_inplace(pkg_path, &ks).is_ok() {
            return Ok(pkg_path.to_path_buf());
        }
    }
    let cmd_exe = find_tool_exe("orbis-pub-cmd.exe")
        .ok_or_else(|| anyhow!("tools/orbis-pub-cmd.exe not found"))?;
    let meta = parse_pkg_metadata(pkg_path)?;
    let pass = if passcode.trim().len() == 32 { passcode.trim() } else { "00000000000000000000000000000000" };
    let stem = pkg_path.file_stem().and_then(|s| s.to_str()).unwrap_or("modified");
    fs::create_dir_all(out_dir)?;
    let work_dir = out_dir.join(format!("_storm_mod_{stem}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&work_dir);
    fs::create_dir_all(&work_dir)?;

    let mut ex = Command::new(&cmd_exe);
    hide_win(&mut ex);
    ex.args(["img_extract", "--passcode", pass]).arg(pkg_path).arg(&work_dir);
    let eo = ex.output()?;
    if !eo.status.success() {
        let _ = fs::remove_dir_all(&work_dir);
        return Err(anyhow!("PKG extract failed: {}", String::from_utf8_lossy(&eo.stderr)));
    }
    merge_extracted_pkg_dirs(&work_dir)?;

    let target_rel = if matches!(
        clean_entry.to_ascii_lowercase().as_str(),
        "icon0.png" | "pic0.png" | "pic1.png" | "param.sfo" | "keystone" | "snd0.at9" | "save_data.png" | "shareparam.json"
    ) {
        format!("sce_sys/{clean_entry}")
    } else {
        clean_entry.clone()
    };
    let dst_file = work_dir.join(&target_rel);
    if let Some(par) = dst_file.parent() {
        fs::create_dir_all(par)?;
    }
    fs::copy(asset_path, &dst_file)?;

    let gp4_path = work_dir.with_extension("gp4");
    generate_gp4(&work_dir, &gp4_path, &meta.content_id, &meta.sfo_category)?;
    let out_pkg = out_dir.join(format!("{stem}_modified.pkg"));
    let mut cr = Command::new(&cmd_exe);
    hide_win(&mut cr);
    cr.args(["img_create"]).arg(&gp4_path).arg(&out_pkg);
    let co = cr.output()?;
    let _ = fs::remove_file(&gp4_path);
    let _ = fs::remove_dir_all(&work_dir);
    if !co.status.success() || !out_pkg.is_file() {
        return Err(anyhow!("PKG rebuild failed: {}", String::from_utf8_lossy(&co.stderr)));
    }
    Ok(out_pkg)
}

#[cfg(target_os = "windows")]
pub fn hide_win(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000);
}
#[cfg(not(target_os = "windows"))]
pub fn hide_win(_cmd: &mut Command) {}
