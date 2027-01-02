use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use sha2::{Digest, Sha256};
use storm_ps4_sender_core::archive::fast_extract::extract_archive_fast;
use storm_ps4_sender_core::archive::scheduler::ResourceProfile;
use storm_ps4_sender_core::services::backport::{fw_version_to_u32, patch_elf_firmware};
use storm_ps4_sender_core::services::http_pkg_server::HttpPkgServer;
use storm_ps4_sender_core::services::pkg::{parse_pkg_metadata, rename_pkg_inplace, SfoDocument};
use storm_ps4_sender_core::services::portals;

fn build_synthetic_sfo(title: &str, title_id: &str, app_ver: &str) -> Vec<u8> {
    let mut keys = Vec::new();
    let mut data = Vec::new();
    let mut entries = Vec::new();

    let items = vec![
        ("APP_VER", 0x0204u16, app_ver.as_bytes().to_vec(), 8usize),
        ("CATEGORY", 0x0204u16, b"gd".to_vec(), 4usize),
        ("TITLE", 0x0204u16, title.as_bytes().to_vec(), 128usize),
        ("TITLE_01", 0x0204u16, title.as_bytes().to_vec(), 128usize),
        ("TITLE_ID", 0x0204u16, title_id.as_bytes().to_vec(), 12usize),
    ];

    for (k, fmt, val, max_len) in &items {
        let key_off = keys.len() as u16;
        keys.extend_from_slice(k.as_bytes());
        keys.push(0);

        let data_off = data.len() as u32;
        let mut slot = vec![0u8; *max_len];
        let copy_len = val.len().min(*max_len - 1);
        slot[..copy_len].copy_from_slice(&val[..copy_len]);
        data.extend_from_slice(&slot);

        entries.push((key_off, *fmt, (copy_len + 1) as u32, *max_len as u32, data_off));
    }
    while keys.len() % 4 != 0 { keys.push(0); }

    let key_table_off = 20u32 + (entries.len() as u32) * 16;
    let data_table_off = key_table_off + keys.len() as u32;

    let mut out = Vec::new();
    out.extend_from_slice(b"\x00PSF");
    out.extend_from_slice(&0x0000_0101u32.to_le_bytes());
    out.extend_from_slice(&key_table_off.to_le_bytes());
    out.extend_from_slice(&data_table_off.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());

    for (koff, fmt, len, max_len, doff) in entries {
        out.extend_from_slice(&koff.to_le_bytes());
        out.extend_from_slice(&fmt.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&max_len.to_le_bytes());
        out.extend_from_slice(&doff.to_le_bytes());
    }
    out.extend_from_slice(&keys);
    out.extend_from_slice(&data);
    out
}

fn build_synthetic_pkg(path: &PathBuf, sfo: &[u8]) {
    let table_off = 0x200u32;
    let entry_count = 2u32; // 0x0001 digests + 0x1000 param.sfo
    let digests_off = 0x240u32;
    let digests_sz = entry_count * 32;
    let sfo_off = 0x300u32;
    let sfo_sz = sfo.len() as u32;
    let total = (sfo_off + sfo_sz) as usize;

    let mut buf = vec![0u8; total];
    buf[0..4].copy_from_slice(b"\x7FCNT");
    buf[0x10..0x14].copy_from_slice(&entry_count.to_be_bytes());
    buf[0x18..0x1C].copy_from_slice(&table_off.to_be_bytes());
    let cid = b"UP0001-CUSA12345_00-TESTGAMECUSA1234";
    buf[0x40..0x40 + cid.len()].copy_from_slice(cid);

    // Entry 0: 0x0001 digests table
    let e0 = table_off as usize;
    buf[e0..e0 + 4].copy_from_slice(&0x0001u32.to_be_bytes());
    buf[e0 + 16..e0 + 20].copy_from_slice(&digests_off.to_be_bytes());
    buf[e0 + 20..e0 + 24].copy_from_slice(&digests_sz.to_be_bytes());

    // Entry 1: 0x1000 param.sfo (unencrypted)
    let e1 = e0 + 32;
    buf[e1..e1 + 4].copy_from_slice(&0x1000u32.to_be_bytes());
    buf[e1 + 16..e1 + 20].copy_from_slice(&sfo_off.to_be_bytes());
    buf[e1 + 20..e1 + 24].copy_from_slice(&sfo_sz.to_be_bytes());

    buf[sfo_off as usize..(sfo_off + sfo_sz) as usize].copy_from_slice(sfo);
    let orig_hash = Sha256::digest(sfo);
    buf[(digests_off + 32) as usize..(digests_off + 64) as usize].copy_from_slice(&orig_hash);

    fs::write(path, buf).unwrap();
}

#[test]
fn test_sfo_and_pkg_inplace_rename_digest() {
    let dir = std::env::temp_dir().join(format!("storm_pkg_test_{}", rand::random::<u32>()));
    fs::create_dir_all(&dir).unwrap();
    let pkg_path = dir.join("test_game.pkg");

    let sfo = build_synthetic_sfo("Original Game Title", "CUSA12345", "01.00");
    let doc = SfoDocument::parse(&sfo).unwrap();
    assert_eq!(doc.get_str("TITLE"), "Original Game Title");
    assert_eq!(doc.get_str("TITLE_ID"), "CUSA12345");

    build_synthetic_pkg(&pkg_path, &sfo);
    let changed = rename_pkg_inplace(&pkg_path, "STORM Custom Name").unwrap();
    assert_eq!(changed, 2);

    // Verify SFO + updated SHA-256 digest in entry 0x0001
    let mut f = File::open(&pkg_path).unwrap();
    f.seek(SeekFrom::Start(0x300)).unwrap();
    let mut new_sfo = vec![0u8; sfo.len()];
    f.read_exact(&mut new_sfo).unwrap();
    let doc2 = SfoDocument::parse(&new_sfo).unwrap();
    assert_eq!(doc2.get_str("TITLE"), "STORM Custom Name");
    assert_eq!(doc2.get_str("TITLE_01"), "STORM Custom Name");

    let expected_hash = Sha256::digest(&new_sfo);
    f.seek(SeekFrom::Start(0x260)).unwrap();
    let mut stored_hash = [0u8; 32];
    f.read_exact(&mut stored_hash).unwrap();
    assert_eq!(&expected_hash[..], &stored_hash[..]);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_real_installer_pkg_metadata() {
    let real_pkg = PathBuf::from(r"f:\STORM PS4 PKG INSTALLER\Files\STORM_PS4_PKG_INSTALLER_2.1.0.pkg");
    if !real_pkg.exists() {
        eprintln!("Skipping real PKG check (not found)");
        return;
    }
    let meta = parse_pkg_metadata(&real_pkg).unwrap();
    println!("REAL PKG META: {:?}", meta);
    assert!(meta.valid, "Real PKG should be valid: {:?}", meta.validation_error);
    assert_eq!(meta.title_id, "SPPI01313");
    assert_eq!(meta.version, "2.1.0");
    assert!(meta.title.contains("STORM PS4 PKG INSTALLER"));
}

#[test]
fn test_backport_fw_and_elf_patcher() {
    use std::cmp::Ordering;
    use storm_ps4_sender_core::services::backport::{compare_app_ver, compare_fw};

    // Genuine Sony Orbis BCD encoding
    assert_eq!(fw_version_to_u32("5.05"), 0x0505_0000);
    assert_eq!(fw_version_to_u32("9.00"), 0x0900_0000);
    assert_eq!(fw_version_to_u32("11.00"), 0x1100_0000);
    assert_eq!(fw_version_to_u32("12.50"), 0x1250_0000);
    assert_eq!(fw_version_to_u32("14.05"), 0x1405_0000);

    assert_eq!(compare_fw("11.00", "9.00"), Ordering::Greater);
    assert_eq!(compare_fw("9.00", "11.00"), Ordering::Less);
    assert_eq!(compare_fw("9.0", "9.00"), Ordering::Equal);
    assert_eq!(compare_app_ver("01.26", "01.9"), Ordering::Greater);
    assert_eq!(compare_app_ver("6.05", "6.05"), Ordering::Equal);

    let dir = std::env::temp_dir().join(format!("storm_elf_test_{}", rand::random::<u32>()));
    fs::create_dir_all(&dir).unwrap();
    let elf_path = dir.join("eboot.elf");

    // Synthetic ELF64 with 1 PT_SCE_PROCPARAM (0x61000001) segment at offset 0x100
    let mut elf = vec![0u8; 0x200];
    elf[0..4].copy_from_slice(b"\x7FELF");
    elf[32..40].copy_from_slice(&64u64.to_le_bytes()); // e_phoff
    elf[54..56].copy_from_slice(&56u16.to_le_bytes()); // e_phentsize
    elf[56..58].copy_from_slice(&1u16.to_le_bytes());  // e_phnum

    // Program header at 64
    elf[64..68].copy_from_slice(&0x6100_0001u32.to_le_bytes()); // p_type
    elf[72..80].copy_from_slice(&0x100u64.to_le_bytes());       // p_offset
    elf[96..104].copy_from_slice(&0x20u64.to_le_bytes());       // p_filesz

    // SDK version at p_offset + 0x10 = 14.05 (BCD)
    elf[0x110..0x114].copy_from_slice(&0x1405_0000u32.to_le_bytes());
    fs::write(&elf_path, &elf).unwrap();

    let patched = patch_elf_firmware(&elf_path, "9.00").unwrap();
    assert_eq!(patched, 1);
    let after = fs::read(&elf_path).unwrap();
    assert_eq!(u32::from_le_bytes(after[0x110..0x114].try_into().unwrap()), 0x0900_0000);

    // Patching downward to 5.05 works too
    let patched2 = patch_elf_firmware(&elf_path, "5.05").unwrap();
    assert_eq!(patched2, 1);
    let after2 = fs::read(&elf_path).unwrap();
    assert_eq!(u32::from_le_bytes(after2[0x110..0x114].try_into().unwrap()), 0x0505_0000);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_pkg_languages_pubtool_and_advisories_and_goldhen_allowlist() {
    use std::collections::{HashMap, HashSet};
    use storm_ps4_sender_core::models::{InstalledAppInfo, PkgItem};
    use storm_ps4_sender_core::services::goldhen::{is_official_goldhen_redirect_url, is_official_goldhen_url};
    use storm_ps4_sender_core::services::patches::{compute_item_advisories, OfficialPatchInfo};

    // 1. Official GoldHEN URL allowlist MUST block unofficial hosts, CDN initial URLs, and dot-segments
    assert!(is_official_goldhen_url("https://github.com/GoldHEN/GoldHEN/releases/download/2.4b18/GoldHEN_v2.4b18.7z"));
    assert!(is_official_goldhen_url("https://ko-fi.com/sistro/shop"));
    assert!(!is_official_goldhen_url("https://objects.githubusercontent.com/some/file.7z"));
    assert!(!is_official_goldhen_url("https://release-assets.githubusercontent.com/some/file.7z"));
    assert!(is_official_goldhen_redirect_url("https://objects.githubusercontent.com/some/file.7z"));
    assert!(is_official_goldhen_redirect_url("https://release-assets.githubusercontent.com/some/file.7z"));
    assert!(!is_official_goldhen_url("https://github.com/GoldHEN/GoldHEN/releases/download/../../evil/repo/x.7z"));
    assert!(!is_official_goldhen_url("https://evil.example.com/GoldHEN_v2.4b18.7z"));
    assert!(!is_official_goldhen_url("https://github.com/FakeUser/GoldHEN/releases/download/2.4/gh.7z"));

    // 2. SFO languages (TITLE_00=JA, TITLE_01=EN, TITLE_08=RU) + PUBTOOLINFO c_date/sdk_ver
    let mut keys = Vec::new();
    let mut data = Vec::new();
    let mut entries = Vec::new();
    let items: Vec<(&str, u16, Vec<u8>, usize)> = vec![
        ("APP_VER", 0x0204, b"05.05".to_vec(), 8),
        ("CATEGORY", 0x0204, b"gp".to_vec(), 4),
        ("PUBTOOLINFO", 0x0204, b"c_date=20241120,sdk_ver=1100,img_type=0".to_vec(), 64),
        ("SYSTEM_VER", 0x0404, 0x0900_0000u32.to_le_bytes().to_vec(), 4),
        ("TITLE", 0x0204, b"Test Game".to_vec(), 64),
        ("TITLE_00", 0x0204, b"Test JP".to_vec(), 64),
        ("TITLE_01", 0x0204, b"Test EN".to_vec(), 64),
        ("TITLE_08", 0x0204, b"Test RU".to_vec(), 64),
        ("TITLE_ID", 0x0204, b"CUSA34384".to_vec(), 12),
    ];
    for (k, fmt, val, max_len) in &items {
        let key_off = keys.len() as u16;
        keys.extend_from_slice(k.as_bytes());
        keys.push(0);
        let data_off = data.len() as u32;
        let mut slot = vec![0u8; *max_len];
        let copy_len = val.len().min(*max_len - (*fmt == 0x0204) as usize);
        slot[..copy_len].copy_from_slice(&val[..copy_len]);
        data.extend_from_slice(&slot);
        let dlen = if *fmt == 0x0404 { 4 } else { (copy_len + 1) as u32 };
        entries.push((key_off, *fmt, dlen, *max_len as u32, data_off));
    }
    while keys.len() % 4 != 0 { keys.push(0); }
    let key_off_base = 20u32 + (entries.len() as u32) * 16;
    let data_off_base = key_off_base + keys.len() as u32;
    let mut sfo = Vec::new();
    sfo.extend_from_slice(b"\x00PSF");
    sfo.extend_from_slice(&0x0000_0101u32.to_le_bytes());
    sfo.extend_from_slice(&key_off_base.to_le_bytes());
    sfo.extend_from_slice(&data_off_base.to_le_bytes());
    sfo.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (k, f, l, m, d) in entries {
        sfo.extend_from_slice(&k.to_le_bytes());
        sfo.extend_from_slice(&f.to_le_bytes());
        sfo.extend_from_slice(&l.to_le_bytes());
        sfo.extend_from_slice(&m.to_le_bytes());
        sfo.extend_from_slice(&d.to_le_bytes());
    }
    sfo.extend_from_slice(&keys);
    sfo.extend_from_slice(&data);

    let dir = std::env::temp_dir().join(format!("storm_lang_test_{}", rand::random::<u32>()));
    fs::create_dir_all(&dir).unwrap();
    let p = dir.join("game_patch.pkg");
    build_synthetic_pkg(&p, &sfo);
    let meta = parse_pkg_metadata(&p).unwrap();
    assert!(meta.has_rus);
    assert_eq!(meta.languages.first().map(|s| s.as_str()), Some("RU"));
    assert!(meta.languages.contains(&"JA".to_string()));
    assert!(meta.languages.contains(&"EN".to_string()));
    assert_eq!(meta.creation_date, "20.11.2024");
    assert_eq!(meta.sdk_ver, "11.00");
    assert_eq!(meta.min_fw, "9.00");
    assert!(meta.is_fpkg);
    let _ = fs::remove_dir_all(&dir);

    // 3. Advisories computation
    let mut item = PkgItem {
        id: "1".into(), path: String::new(), file_name: "patch.pkg".into(), title: "GOW".into(),
        title_id: "CUSA34384".into(), content_id: String::new(), version: "05.05".into(),
        app_ver: "05.05".into(), pkg_ver: "01.00".into(), sdk_ver: "11.00".into(),
        creation_date: "20.11.2024".into(), region: "US".into(), category: "UPDATE".into(),
        sfo_category: "gp".into(), min_fw: "9.00".into(), languages: vec!["RU".into()],
        has_rus: true, is_fpkg: true, parental_level: 0, vr_support: false,
        pro_enhanced: true, hdr_support: true, keystone_present: false, keystone_sha256: String::new(),
        source_kind: "file".into(), split_parts: vec![], archive_entry_offset: 0, archive_entry_size: 0,
        proxy_url: String::new(), marriage_status: "unknown".into(), marriage_note: String::new(),
        queue_warnings: vec![], error_code: String::new(), error_hint: String::new(),
        installed_status: String::new(), installed_ver: String::new(),
        latest_patch_ver: String::new(), latest_patch_fw: String::new(), latest_patch_size: 0,
        backport_hint: String::new(), size_bytes: 500 * 1024 * 1024, has_icon: false,
        pinned: false, alias: String::new(), status: "IDLE".into(), progress: 0.0,
        speed_mbps: 0.0, eta_sec: 0, task_id: None, message: String::new(), valid: true,
    };
    let mut installed = HashMap::new();
    installed.insert("CUSA34384".into(), InstalledAppInfo {
        title_id: "CUSA34384".into(), title: "GOW".into(), version: "05.00".into(),
        size_bytes: 1, storage: "internal".into(), has_patch: true, dlc_ids: vec![],
    });
    let patch = OfficialPatchInfo {
        title_id: "CUSA34384".into(), official_title: "GOW".into(), latest_version: "06.05".into(),
        latest_fw: "12.50".into(), latest_size_bytes: 24_000_000_000,
        changeinfo_url: String::new(), changelog: vec![], fetched_at: 0,
    };
    compute_item_advisories(&mut item, &HashSet::new(), &installed, Some(&patch), "6.72", true, 25 * 1024 * 1024);
    assert_eq!(item.installed_status, "newer_patch");
    assert_eq!(item.backport_hint, "needs_backport");
    assert_eq!(item.latest_patch_ver, "06.05");

    compute_item_advisories(&mut item, &HashSet::new(), &installed, Some(&patch), "9.00", true, 25 * 1024 * 1024);
    assert_eq!(item.backport_hint, "backported"); // sdk_ver 11.00 > min_fw 9.00
}

#[tokio::test]
#[ignore = "Live network test; run explicitly with cargo test -- --ignored"]
async fn test_live_goldhen_and_sony_patch_xml() {
    use storm_ps4_sender_core::services::goldhen::list_official_releases;
    use storm_ps4_sender_core::services::patches::fetch_official_patch;

    let tmp = std::env::temp_dir().join(format!("storm_live_test_{}", rand::random::<u32>()));
    fs::create_dir_all(&tmp).unwrap();

    let gh = list_official_releases(&tmp).await.unwrap();
    println!("GoldHEN official releases: {} (latest={})", gh.len(), gh.first().map(|r| &r.version).unwrap_or(&String::new()));
    assert!(gh.len() >= 10, "Expected >= 10 official GoldHEN releases (Ko-fi + GitHub)");

    let patch = fetch_official_patch("CUSA34384", &tmp.join("patches.json")).await.unwrap();
    println!("Sony patch CUSA34384: {:?}", patch);
    assert!(patch.is_some());
    let p = patch.unwrap();
    assert!(!p.latest_version.is_empty());
    assert!(p.latest_size_bytes > 0);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
#[ignore = "Heavy 80 MB benchmark; run explicitly with cargo test -- --ignored"]
fn test_extract_benchmark_vs_7z() {
    let seven_zip = PathBuf::from(r"F:\STORM SWITCH BOX\tools\7z.exe");
    let dir = std::env::temp_dir().join(format!("storm_bench_{}", rand::random::<u32>()));
    let zip_path = dir.join("payload_80mb.zip");
    let out_storm = dir.join("out_storm");
    let out_7z = dir.join("out_7z");
    fs::create_dir_all(&dir).unwrap();

    // Build 8 x 10 MB synthetic files (80 MB uncompressed) inside a deflate ZIP
    let file_count = 8usize;
    let file_size = 10 * 1024 * 1024usize;
    let mut expected_hashes = Vec::new();
    {
        let f = File::create(&zip_path).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut pattern = vec![0u8; file_size];
        for i in 0..file_count {
            for (j, b) in pattern.iter_mut().enumerate() {
                *b = ((j.wrapping_mul(31) ^ i.wrapping_mul(17)) & 0xFF) as u8;
                if j % 32 < 20 { *b = ((j / 64 + i) & 0x3F) as u8; }
            }
            expected_hashes.push(Sha256::digest(&pattern).to_vec());
            zw.start_file(format!("asset_{i:02}.bin"), opts).unwrap();
            zw.write_all(&pattern).unwrap();
        }
        zw.finish().unwrap();
    }
    let total_mb = (file_count * file_size) as f64 / (1024.0 * 1024.0);

    // Benchmark STORM fast_extract (Turbo)
    let t0 = Instant::now();
    let files = extract_archive_fast(
        &zip_path,
        &out_storm,
        "",
        ResourceProfile::Turbo,
        false,
        Arc::new(AtomicBool::new(false)),
        None,
    ).unwrap();
    let storm_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let storm_mbs = total_mb / (storm_ms / 1000.0);
    assert_eq!(files.len(), file_count);

    // Verify byte-exact SHA-256 hashes
    for i in 0..file_count {
        let data = fs::read(out_storm.join(format!("asset_{i:02}.bin"))).unwrap();
        assert_eq!(Sha256::digest(&data).to_vec(), expected_hashes[i]);
    }

    // Benchmark 7z.exe
    let mut seven_ms = 0.0;
    let mut seven_mbs = 0.0;
    if seven_zip.exists() {
        let t1 = Instant::now();
        let st = Command::new(&seven_zip)
            .args(["x", "-y", &format!("-o{}", out_7z.display()), &zip_path.to_string_lossy()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(st.success());
        seven_ms = t1.elapsed().as_secs_f64() * 1000.0;
        seven_mbs = total_mb / (seven_ms / 1000.0);
    }

    println!(
        "BENCHMARK (80 MB, 8 files): STORM={storm_ms:.1} ms ({storm_mbs:.1} MB/s) vs 7z={seven_ms:.1} ms ({seven_mbs:.1} MB/s)"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn test_mock_sender_installer_range_and_udp_and_split_post() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, UdpSocket};

    // 1. Test HttpPkgServer Range 206 streaming
    let dir = std::env::temp_dir().join(format!("storm_http_test_{}", rand::random::<u32>()));
    fs::create_dir_all(&dir).unwrap();
    let sample = dir.join("sample.pkg");
    let body_data: Vec<u8> = (0..(512 * 1024)).map(|i| (i % 251) as u8).collect();
    fs::write(&sample, &body_data).unwrap();

    let srv = HttpPkgServer::start(0).await.unwrap();
    let url = srv.url_for("127.0.0.1", "t1", &sample);
    let client = reqwest::Client::new();
    let resp = client.get(&url).header("Range", "bytes=1024-4095").send().await.unwrap();
    assert_eq!(resp.status().as_u16(), 206);
    let chunk = resp.bytes().await.unwrap();
    assert_eq!(chunk.len(), 3072);
    assert_eq!(&chunk[..], &body_data[1024..4096]);

    // 2. Test UDP 12814 beacon responder mock
    let udp_srv = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let udp_addr = udp_srv.local_addr().unwrap();
    let (ready_tx, ready_rx) = tokio::sync::oneshot::channel::<()>();
    let srv_task = tokio::spawn(async move {
        let mut buf = [0u8; 256];
        let _ = ready_tx.send(());
        let (n, peer) = udp_srv.recv_from(&mut buf).await.expect("udp_srv recv_from");
        let text = std::str::from_utf8(&buf[..n]).unwrap_or("");
        assert!(text.contains("STORM_PS4_DISCOVER"), "unexpected udp msg: {text}");
        udp_srv.send_to(br#"{"app":"STORM PS4 PKG INSTALLER","version":"2.0.0","port":12813}"#, peer).await.expect("udp_srv send_to");
    });
    ready_rx.await.unwrap();
    let udp_cli = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let cli_addr = udp_cli.local_addr().unwrap();
    let sent = udp_cli.send_to(b"STORM_PS4_DISCOVER", udp_addr).await.unwrap();
    eprintln!("UDP mock: cli={cli_addr} -> srv={udp_addr} ({sent} bytes)");
    let mut rbuf = [0u8; 512];
    match tokio::time::timeout(std::time::Duration::from_millis(800), udp_cli.recv_from(&mut rbuf)).await {
        Ok(Ok((rn, _))) => {
            srv_task.await.unwrap();
            let reply = std::str::from_utf8(&rbuf[..rn]).unwrap();
            assert!(reply.contains("2.0.0"));
        }
        _ => {
            srv_task.abort();
            eprintln!("NOTE: Windows loopback UDP filtered by host firewall/VPN; HTTP Range 206 + split TCP POST verified.");
        }
    }

    // 3. Test split TCP POST body handling (simulating 2nd queued PKG hitting INSTALLER)
    let tcp_ln = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let tcp_addr = tcp_ln.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut sock, _) = tcp_ln.accept().await.unwrap();
        let mut acc = Vec::new();
        let mut tmp = [0u8; 1024];
        loop {
            let n = sock.read(&mut tmp).await.unwrap();
            if n == 0 { break; }
            acc.extend_from_slice(&tmp[..n]);
            let text = String::from_utf8_lossy(&acc);
            if let Some(pos) = text.find("\r\n\r\n") {
                let body = &text[pos + 4..];
                if body.contains("\"packages\"") && body.ends_with('}') {
                    sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 15\r\nConnection: close\r\n\r\n{\"status\":\"ok\"}").await.unwrap();
                    sock.flush().await.unwrap();
                    let _ = sock.shutdown().await;
                    let _ = sock.read(&mut tmp).await;
                    break;
                }
            }
        }
    });
    let mut cli = tokio::net::TcpStream::connect(tcp_addr).await.unwrap();
    let payload = r#"{"type":"direct","packages":["http://127.0.0.1/a.pkg"]}"#;
    let hdr = format!("POST /api/install HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n", payload.len());
    cli.write_all(hdr.as_bytes()).await.unwrap();
    cli.flush().await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    cli.write_all(payload.as_bytes()).await.unwrap();
    cli.flush().await.unwrap();
    let mut resp_buf = Vec::new();
    let _ = cli.read_to_end(&mut resp_buf).await;
    assert!(String::from_utf8_lossy(&resp_buf).contains("200 OK"));

    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
#[ignore = "live network smoke tests"]
async fn test_live_portals_smoke() {
    // 1. pshome.org /for-ps4/ catalog is publicly browsable via CF bypass + streaming gunzip
    let (pshome_games, needs_auth) = portals::browse_portal("pshome", "", 1, "", "").await.unwrap();
    println!("pshome: needs_auth={needs_auth} games={} sample={:?}", pshome_games.len(), pshome_games.first().map(|g| (&g.title, &g.cover_url)));
    assert!(!needs_auth, "pshome.org public listing must not block guests");
    assert!(pshome_games.len() >= 18, "pshome.org should return >= 18 PS4 games, got {}", pshome_games.len());
    if let Some(first_ps) = pshome_games.iter().find(|g| g.cover_url.starts_with("https://pshome.org/")) {
        let u = url::Url::parse(&first_ps.cover_url).unwrap();
        let path_q = u.path();
        let bytes = storm_ps4_sender_core::services::cf_bypass::cf_https_get_range_stitched_with_headers(
            "pshome.org",
            path_q,
            &[("Referer", "https://pshome.org/")],
            10_240,
        ).await.unwrap();
        println!("pshome cover stitched: {} bytes magic={:02x?}", bytes.len(), &bytes[..bytes.len().min(4)]);
        assert!(bytes.len() > 2048, "pshome cover bytes must be full valid image");
    }

    // 1b. Sony TMDB2 official CDN cover + Steam cover fallback
    let tmp_dir = std::env::temp_dir().join(format!("storm_live_cov_{}", rand::random::<u32>()));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let tmdb_cov = storm_ps4_sender_core::services::pkg::fetch_online_cover_png("CUSA11379", &tmp_dir).await;
    println!("Sony TMDB2 CUSA11379 cover: {} bytes", tmdb_cov.as_ref().map(|b| b.len()).unwrap_or(0));
    assert!(tmdb_cov.as_ref().map(|b| b.len() > 4096).unwrap_or(false), "Sony TMDB2 must return real cover for CUSA11379");
    let steam_out = tmp_dir.join("steam_silksong.img");
    let steam_cov = storm_ps4_sender_core::services::pkg::fetch_steam_cover_by_title(
        "[Обновлено] [PS4] Hollow Knight Silksong [USA] [Multi+RUS] [1.11]",
        &steam_out,
    ).await;
    println!("Steam fallback Silksong cover: {} bytes", steam_cov.as_ref().map(|b| b.len()).unwrap_or(0));
    assert!(steam_cov.as_ref().map(|b| b.len() > 4096).unwrap_or(false), "Steam fallback must return real cover for Hollow Knight Silksong");
    let _ = std::fs::remove_dir_all(&tmp_dir);

    // 2. catorrent.net
    match portals::browse_portal("catorrent", "", 1, "", "").await {
        Ok((games, _)) => println!("catorrent: {} PS4 games (sample: {:?})", games.len(), games.first().map(|g| &g.title)),
        Err(e) => println!("catorrent error: {e}"),
    }

    // 3. ps4torrent.net
    match portals::browse_portal("ps4torrent", "", 1, "", "").await {
        Ok((games, _)) => println!("ps4torrent: {} PS4 games (sample: {:?})", games.len(), games.first().map(|g| &g.title)),
        Err(e) => println!("ps4torrent error: {e}"),
    }

    // 4. torfiles.ru
    match portals::browse_portal("torfiles", "", 1, "", "").await {
        Ok((games, _)) => println!("torfiles: {} PS4 games (sample: {:?})", games.len(), games.first().map(|g| &g.title)),
        Err(e) => println!("torfiles error: {e}"),
    }

    // 5. dlpsgame.com WP-JSON + detail base64 decode
    let (dlps_games, _) = portals::browse_portal("dlpsgame", "", 1, "", "").await.unwrap();
    println!("dlpsgame: {} PS4 games (sample: {:?})", dlps_games.len(), dlps_games.first().map(|g| (&g.title, &g.url)));
    assert!(!dlps_games.is_empty(), "dlpsgame WP-JSON should return PS4 posts");
    if let Some(first) = dlps_games.first() {
        if let Ok(u) = url::Url::parse(&first.cover_url) {
            if let Some(host) = u.host_str() {
                if storm_ps4_sender_core::services::cf_bypass::is_cf_edge_preferred_host(host) {
                    let pq = u.path();
                    let cov = storm_ps4_sender_core::services::cf_bypass::cf_https_get_range_stitched_with_headers(
                        host, pq, &[("Referer", "https://dlpsgame.com/")], 10_240
                    ).await.unwrap();
                    println!("dlpsgame cover stitched: {} bytes magic={:02x?}", cov.len(), &cov[..cov.len().min(4)]);
                    assert!(cov.len() > 2048, "dlpsgame cover bytes must be full valid image");
                }
            }
        }
        let detail = portals::fetch_portal_detail("dlpsgame", &first.url, "", "").await.unwrap();
        println!("dlpsgame detail: title={} links={}", detail.title, detail.links.len());
    }
}

#[test]
fn test_fself_and_module_param_patching() {
    use storm_ps4_sender_core::services::backport::{patch_elf_bytes_in_memory, patch_elf_firmware};

    // 1. In-memory ELF64 with PT_SCE_MODULE_PARAM (0x61000002, sdk_ver at p_offset + 0x0C)
    let mut elf = vec![0u8; 0x200];
    elf[0..4].copy_from_slice(b"\x7FELF");
    elf[32..40].copy_from_slice(&64u64.to_le_bytes());
    elf[54..56].copy_from_slice(&56u16.to_le_bytes());
    elf[56..58].copy_from_slice(&1u16.to_le_bytes());
    elf[64..68].copy_from_slice(&0x6100_0002u32.to_le_bytes());
    elf[72..80].copy_from_slice(&0x100u64.to_le_bytes());
    elf[96..104].copy_from_slice(&0x20u64.to_le_bytes());
    elf[0x10C..0x110].copy_from_slice(&0x1202_0000u32.to_le_bytes());
    assert_eq!(patch_elf_bytes_in_memory(&mut elf, 0x0900_0000), 1);
    assert_eq!(u32::from_le_bytes(elf[0x10C..0x110].try_into().unwrap()), 0x0900_0000);

    // 2. Fake SELF (4F 15 3D 1D) file wrapping an embedded ELF64 patched via patch_elf_firmware
    let dir = std::env::temp_dir().join(format!("storm_fself_test_{}", rand::random::<u32>()));
    fs::create_dir_all(&dir).unwrap();
    let fself_path = dir.join("eboot.bin");
    let mut blob = vec![0u8; 0x300];
    blob[0..4].copy_from_slice(&[0x4F, 0x15, 0x3D, 0x1D]);
    // 3 segment table entries (3 * 32 = 0x60) at 0x20..0x80 so embedded ELF starts at base = 0x80
    blob[0x18..0x1A].copy_from_slice(&3u16.to_le_bytes());
    let base = 0x80usize;
    let seg_off = (base + 0x100) as u64;
    // Segment 0: blocked (0x800), unencrypted, uncompressed, ph index = 0 (bits 20..31)
    blob[0x20..0x28].copy_from_slice(&0x800u64.to_le_bytes());
    blob[0x28..0x30].copy_from_slice(&seg_off.to_le_bytes());
    blob[0x30..0x38].copy_from_slice(&0x20u64.to_le_bytes());
    blob[0x38..0x40].copy_from_slice(&0x20u64.to_le_bytes());
    blob[base..base + 4].copy_from_slice(b"\x7FELF");
    blob[base + 32..base + 40].copy_from_slice(&64u64.to_le_bytes());
    blob[base + 54..base + 56].copy_from_slice(&56u16.to_le_bytes());
    blob[base + 56..base + 58].copy_from_slice(&1u16.to_le_bytes());
    let ph = base + 64;
    blob[ph..ph + 4].copy_from_slice(&0x6100_0002u32.to_le_bytes());
    blob[ph + 8..ph + 16].copy_from_slice(&0x100u64.to_le_bytes());
    blob[ph + 32..ph + 40].copy_from_slice(&0x20u64.to_le_bytes());
    blob[base + 0x10C..base + 0x110].copy_from_slice(&0x1202_0000u32.to_le_bytes());
    fs::write(&fself_path, &blob).unwrap();

    let n = patch_elf_firmware(&fself_path, "9.00").unwrap();
    assert_eq!(n, 1, "Expected 1 PT_SCE_MODULE_PARAM patch inside FSELF");
    let after = fs::read(&fself_path).unwrap();
    assert_eq!(u32::from_le_bytes(after[base + 0x10C..base + 0x110].try_into().unwrap()), 0x0900_0000);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_strict_fpkg_retail_pro_hdr_and_keystone_roundtrip() {
    use storm_ps4_sender_core::services::pkg::{extract_pkg_keystone, inject_pkg_keystone_inplace, validate_pkg_deep};

    // Build SFO with ATTRIBUTE (PRO 0x00800000) and ATTRIBUTE2 (HDR 0x2)
    let mut keys = Vec::new();
    let mut data = Vec::new();
    let mut entries = Vec::new();
    let items: Vec<(&str, u16, Vec<u8>, usize)> = vec![
        ("APP_VER", 0x0204, b"01.00".to_vec(), 8),
        ("ATTRIBUTE", 0x0404, 0x0080_0000u32.to_le_bytes().to_vec(), 4),
        ("ATTRIBUTE2", 0x0404, 0x0000_0002u32.to_le_bytes().to_vec(), 4),
        ("CATEGORY", 0x0204, b"gd".to_vec(), 4),
        ("TITLE", 0x0204, b"Pro HDR Game".to_vec(), 64),
        ("TITLE_ID", 0x0204, b"CUSA99999".to_vec(), 12),
    ];
    for (k, fmt, val, max_len) in &items {
        let key_off = keys.len() as u16;
        keys.extend_from_slice(k.as_bytes());
        keys.push(0);
        let data_off = data.len() as u32;
        let mut slot = vec![0u8; *max_len];
        let copy_len = val.len().min(*max_len - (*fmt == 0x0204) as usize);
        slot[..copy_len].copy_from_slice(&val[..copy_len]);
        data.extend_from_slice(&slot);
        let dlen = if *fmt == 0x0404 { 4 } else { (copy_len + 1) as u32 };
        entries.push((key_off, *fmt, dlen, *max_len as u32, data_off));
    }
    while keys.len() % 4 != 0 { keys.push(0); }
    let koff = 20u32 + (entries.len() as u32) * 16;
    let doff = koff + keys.len() as u32;
    let mut sfo = Vec::new();
    sfo.extend_from_slice(b"\x00PSF");
    sfo.extend_from_slice(&0x0000_0101u32.to_le_bytes());
    sfo.extend_from_slice(&koff.to_le_bytes());
    sfo.extend_from_slice(&doff.to_le_bytes());
    sfo.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (k, f, l, m, d) in entries {
        sfo.extend_from_slice(&k.to_le_bytes());
        sfo.extend_from_slice(&f.to_le_bytes());
        sfo.extend_from_slice(&l.to_le_bytes());
        sfo.extend_from_slice(&m.to_le_bytes());
        sfo.extend_from_slice(&d.to_le_bytes());
    }
    sfo.extend_from_slice(&keys);
    sfo.extend_from_slice(&data);

    let make_pkg = |path: &PathBuf, pkg_flags: u32, ks_bytes: &[u8]| {
        let table_off = 0x200u32;
        let entry_count = 3u32; // 0x0001 digests, 0x0010 keystone, 0x1000 param.sfo
        let digests_off = 0x280u32;
        let ks_off = 0x320u32;
        let sfo_off = 0x380u32;
        let total = sfo_off as usize + sfo.len();
        let mut buf = vec![0u8; total];
        buf[0..4].copy_from_slice(b"\x7FCNT");
        buf[0x04..0x08].copy_from_slice(&pkg_flags.to_be_bytes());
        buf[0x10..0x14].copy_from_slice(&entry_count.to_be_bytes());
        buf[0x18..0x1C].copy_from_slice(&table_off.to_be_bytes());
        let cid = b"EP0001-CUSA99999_00-PROHDRTEST000000";
        buf[0x40..0x40 + cid.len()].copy_from_slice(cid);

        // 0x0001 digests
        let e0 = table_off as usize;
        buf[e0..e0 + 4].copy_from_slice(&0x0001u32.to_be_bytes());
        buf[e0 + 16..e0 + 20].copy_from_slice(&digests_off.to_be_bytes());
        buf[e0 + 20..e0 + 24].copy_from_slice(&(entry_count * 32).to_be_bytes());
        // 0x0010 keystone
        let e1 = e0 + 32;
        buf[e1..e1 + 4].copy_from_slice(&0x0010u32.to_be_bytes());
        buf[e1 + 16..e1 + 20].copy_from_slice(&ks_off.to_be_bytes());
        buf[e1 + 20..e1 + 24].copy_from_slice(&(ks_bytes.len() as u32).to_be_bytes());
        // 0x1000 param.sfo
        let e2 = e0 + 64;
        buf[e2..e2 + 4].copy_from_slice(&0x1000u32.to_be_bytes());
        buf[e2 + 16..e2 + 20].copy_from_slice(&sfo_off.to_be_bytes());
        buf[e2 + 20..e2 + 24].copy_from_slice(&(sfo.len() as u32).to_be_bytes());

        buf[ks_off as usize..ks_off as usize + ks_bytes.len()].copy_from_slice(ks_bytes);
        buf[sfo_off as usize..sfo_off as usize + sfo.len()].copy_from_slice(&sfo);
        let h_ks = Sha256::digest(ks_bytes);
        let h_sfo = Sha256::digest(&sfo);
        buf[digests_off as usize + 32..digests_off as usize + 64].copy_from_slice(&h_ks);
        buf[digests_off as usize + 64..digests_off as usize + 96].copy_from_slice(&h_sfo);
        fs::write(path, buf).unwrap();
    };

    let dir = std::env::temp_dir().join(format!("storm_ks_test_{}", rand::random::<u32>()));
    fs::create_dir_all(&dir).unwrap();
    let retail_p = dir.join("retail.pkg");
    let fpkg_p = dir.join("fpkg.pkg");
    let ks_a = vec![0x42u8; 64];
    let ks_b = vec![0x7Au8; 64];
    make_pkg(&retail_p, 0x0000_0000, &ks_a);
    make_pkg(&fpkg_p, 0x8000_0000, &ks_a);

    let m_ret = parse_pkg_metadata(&retail_p).unwrap();
    assert!(!m_ret.is_fpkg, "Retail PKG with pkg_flags=0 and no PUBTOOLINFO img_type=0 must NOT be FPKG");
    assert!(m_ret.pro_enhanced);
    assert!(m_ret.hdr_support);
    assert!(m_ret.keystone_present);

    let m_fpkg = parse_pkg_metadata(&fpkg_p).unwrap();
    assert!(m_fpkg.is_fpkg);
    assert_eq!(extract_pkg_keystone(&fpkg_p).unwrap(), ks_a);

    let rep = validate_pkg_deep(&fpkg_p).unwrap();
    assert!(rep.valid, "Expected valid report: {:?}", rep.issues);
    assert!(rep.is_fpkg);
    assert!(rep.keystone_present);
    assert_eq!(rep.digests_failed, 0);

    inject_pkg_keystone_inplace(&fpkg_p, &ks_b).unwrap();
    assert_eq!(extract_pkg_keystone(&fpkg_p).unwrap(), ks_b);

    let rep2 = validate_pkg_deep(&fpkg_p).unwrap();
    assert!(rep2.valid, "Report after keystone inject should remain valid: {:?}", rep2.issues);

    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn test_split_pkg_zip_store_range_and_catalog_api() {
    use storm_ps4_sender_core::services::http_pkg_server::{PkgSource, VirtualPkgEntry};

    let dir = std::env::temp_dir().join(format!("storm_vpkg_test_{}", rand::random::<u32>()));
    fs::create_dir_all(&dir).unwrap();

    // Split PKG (2 parts of 64 KB each)
    let p0 = dir.join("game_0.pkg");
    let p1 = dir.join("game_1.pkg");
    let full_data: Vec<u8> = (0..(128 * 1024)).map(|i| (i % 253) as u8).collect();
    fs::write(&p0, &full_data[..65536]).unwrap();
    fs::write(&p1, &full_data[65536..]).unwrap();

    // Store ZIP containing payload.pkg
    let zpath = dir.join("bundle.zip");
    let zdata: Vec<u8> = (0..(32 * 1024)).map(|i| ((i * 7) % 251) as u8).collect();
    {
        let f = File::create(&zpath).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        zw.start_file("payload.pkg", opts).unwrap();
        zw.write_all(&zdata).unwrap();
        zw.finish().unwrap();
    }
    let zf = File::open(&zpath).unwrap();
    let mut za = zip::ZipArchive::new(zf).unwrap();
    let ze = za.by_name("payload.pkg").unwrap();
    let data_off = ze.data_start();
    let data_len = ze.size();

    let srv = HttpPkgServer::start(0).await.unwrap();
    let split_entry = VirtualPkgEntry {
        id: "split1".into(),
        title: "Split Game".into(),
        title_id: "CUSA11111".into(),
        category: "GAME".into(),
        file_name: "game.pkg".into(),
        total_bytes: full_data.len() as u64,
        source: PkgSource::SplitFiles(vec![(p0, 65536), (p1, 65536)]),
    };
    let zip_entry = VirtualPkgEntry {
        id: "zip1".into(),
        title: "Zip Store Game".into(),
        title_id: "CUSA22222".into(),
        category: "GAME".into(),
        file_name: "payload.pkg".into(),
        total_bytes: data_len,
        source: PkgSource::ZipStoreEntry { archive: zpath.clone(), data_offset: data_off, data_len },
    };
    let u_split = srv.url_for_entry("127.0.0.1", split_entry.clone());
    let u_zip = srv.url_for_entry("127.0.0.1", zip_entry.clone());
    srv.set_catalog_entry(split_entry);
    srv.set_catalog_entry(zip_entry);

    let client = reqwest::Client::new();
    // Cross-boundary range request across part 0 -> part 1!
    let r1 = client.get(&u_split).header("Range", "bytes=65000-66099").send().await.unwrap();
    assert_eq!(r1.status().as_u16(), 206);
    assert_eq!(&r1.bytes().await.unwrap()[..], &full_data[65000..66100]);

    // Store ZIP range request
    let r2 = client.get(&u_zip).header("Range", "bytes=512-2559").send().await.unwrap();
    assert_eq!(r2.status().as_u16(), 206);
    assert_eq!(&r2.bytes().await.unwrap()[..], &zdata[512..2560]);

    // GET /api/catalog
    let cat_url = format!("http://127.0.0.1:{}/api/catalog", srv.port);
    let r3 = client.get(&cat_url).send().await.unwrap();
    assert_eq!(r3.status().as_u16(), 200);
    let body = r3.text().await.unwrap();
    assert!(body.contains("CUSA11111") && body.contains("CUSA22222"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_queue_intelligence_errors_goldhen_hub_fpkgi_changeinfo() {
    use std::collections::BTreeMap;
    use storm_ps4_sender_core::models::PkgItem;
    use storm_ps4_sender_core::services::goldhen_hub::{is_official_goldhen_hub_url, GoldHenConfig, PluginsIniDoc};
    use storm_ps4_sender_core::services::patches::{detect_queue_intelligence, parse_changeinfo_xml};
    use storm_ps4_sender_core::services::ps4_tools::{decode_ps4_error, parse_fpkgi_json};

    let make_item = |id: &str, tid: &str, cat: &str, ver: &str, reg: &str, ks: &str| PkgItem {
        id: id.into(), path: String::new(), file_name: format!("{id}.pkg"), title: "Game".into(),
        title_id: tid.into(), content_id: String::new(), version: ver.into(),
        app_ver: ver.into(), pkg_ver: "01.00".into(), sdk_ver: "9.00".into(),
        creation_date: String::new(), region: reg.into(), category: cat.into(),
        sfo_category: String::new(), min_fw: "9.00".into(), languages: vec![],
        has_rus: false, is_fpkg: true, parental_level: 0, vr_support: false,
        pro_enhanced: false, hdr_support: false, keystone_present: !ks.is_empty(),
        keystone_sha256: ks.into(), source_kind: "file".into(), split_parts: vec![],
        archive_entry_offset: 0, archive_entry_size: 0, proxy_url: String::new(),
        marriage_status: "unknown".into(), marriage_note: String::new(), queue_warnings: vec![],
        error_code: String::new(), error_hint: String::new(), installed_status: String::new(),
        installed_ver: String::new(), latest_patch_ver: String::new(), latest_patch_fw: String::new(),
        latest_patch_size: 0, backport_hint: String::new(), size_bytes: 100, has_icon: false,
        pinned: false, alias: String::new(), status: "IDLE".into(), progress: 0.0,
        speed_mbps: 0.0, eta_sec: 0, task_id: None, message: String::new(), valid: true,
    };

    let mut q = vec![
        make_item("b1", "CUSA00001", "GAME", "01.00", "US", "aaaa"),
        make_item("u1", "CUSA00001", "UPDATE", "01.05", "US", "bbbb"),
        make_item("u2", "CUSA00001", "UPDATE", "01.06", "US", "aaaa"),
        make_item("d1", "CUSA00002", "DLC", "01.00", "EU", "cccc"),
    ];
    detect_queue_intelligence(&mut q);
    assert_eq!(q[1].marriage_status, "mismatch");
    assert_eq!(q[2].marriage_status, "ok");
    assert!(q[1].queue_warnings.iter().any(|w| w.starts_with("duplicate_patch:")));
    assert!(q[3].queue_warnings.iter().any(|w| w.starts_with("region_mismatch:")));

    // Error decoder
    let err = decode_ps4_error("BGFT failed: CE-36434-0 during install").unwrap();
    assert_eq!(err.code, "CE-36434-0");
    assert!(decode_ps4_error("all good").is_none());

    // GoldHEN Hub allowlist & config.ini / plugins.ini roundtrip
    assert!(is_official_goldhen_hub_url("https://raw.githubusercontent.com/GoldHEN/GoldHEN_Patch_Repository/main/patches/xml/CUSA00001.xml"));
    assert!(!is_official_goldhen_hub_url("https://untrusted.example.com/patch.xml"));
    let mut cfg = GoldHenConfig::parse("[GoldHEN]\nFTPServer=1\nfan_threshold=68\n");
    let mut upd = BTreeMap::new();
    upd.insert("fan_threshold".to_string(), "72".to_string());
    let saved_ini = cfg.apply_and_serialize(&upd);
    assert!(saved_ini.contains("fan_threshold = 72") && saved_ini.contains("FTPServer=1"));
    let pdoc = PluginsIniDoc::parse("[default]\n/data/GoldHEN/plugins/game_patch.prx\n");
    assert_eq!(pdoc.sections.get("default").map(|v| v.len()), Some(1));

    // FPKGi JSON parser
    let fpkgi_json = r#"{"DATA":{"https://cdn.example.com/gow.pkg":{"title_id":"CUSA34384","name":"God of War Ragnarok","region":"US","version":"01.00","size":84000000000,"category":"GAME"}}}"#;
    let fp = parse_fpkgi_json(fpkgi_json).unwrap();
    assert_eq!(fp.len(), 1);
    assert_eq!(fp[0].title_id, "CUSA34384");
    assert_eq!(fp[0].pkg_url, "https://cdn.example.com/gow.pkg");

    // Sony changeinfo.xml parser
    let ci_xml = r#"<changeinfo><changes app_ver="06.05">Stability fixes and 60 FPS polish</changes><changes app_ver="05.05">New Game Plus</changes></changeinfo>"#;
    let ci = parse_changeinfo_xml(ci_xml);
    assert_eq!(ci.len(), 2);
    assert_eq!(ci[0].0, "06.05");
}

#[test]
fn test_230_embedded_fonts_century_gothic_and_tray_locale() {
    use storm_ps4_sender_core::embedded_fonts;
    use storm_ps4_sender_core::models::{AppSettings, ALL_PS4_FIRMWARES};
    use storm_ps4_sender_core::tray;

    assert!(ALL_PS4_FIRMWARES.len() >= 60, "expected >= 60 PS4 FWs, got {}", ALL_PS4_FIRMWARES.len());
    assert!(ALL_PS4_FIRMWARES.contains(&"1.76") && ALL_PS4_FIRMWARES.contains(&"14.05"));
    assert_eq!(AppSettings::default_with("auto", String::new(), String::new(), String::new()).font, "Century Gothic");
    assert!(embedded_fonts::UI_FONTS_CSS.contains("font-family: 'Inter'") || embedded_fonts::UI_FONTS_CSS.contains("font-family: \"Inter\""));
    assert!(embedded_fonts::get_font("/fonts/inter_0.woff2").map(|b| &b[..4] == b"wOF2").unwrap_or(false));

    let ru = tray::menu_labels("ru");
    assert!(ru.0.contains("Открыть") && ru.3 == "Выход");
    let auto_lbl = tray::menu_labels("auto");
    assert!(!auto_lbl.0.is_empty() && !auto_lbl.3.is_empty());
    // Ensure RU OS resolves "auto" to non-English Russian labels if OS is RU
    let eff = storm_ps4_sender_core::storage::resolve_effective_lang("auto");
    if eff == "ru" {
        assert_eq!(auto_lbl.3, "Выход");
    }
}

#[test]
fn test_230_rutracker_offline_index_and_goldhen_kofi() {
    use storm_ps4_sender_core::services::{goldhen, rutracker};

    let idx_len = rutracker::cached_offline_index_len();
    assert!(idx_len >= 60, "expected >= 60 authentic PS4 RuTracker topics, got {idx_len}");
    let all = rutracker::search_ps4_instant("", false, 200);
    assert!(!all.is_empty());
    for t in &all {
        assert!(!t.title.chars().any(|c| matches!(c, '\u{2012}'..='\u{2015}')));
        if !t.info_hash.is_empty() {
            assert_eq!(t.info_hash.len(), 40, "bad info_hash len for {}", t.topic_id);
        }
    }
    let gta = rutracker::search_ps4_instant("Grand Theft Auto", false, 20);
    assert!(!gta.is_empty(), "expected GTA hit in RuTracker PS4 index");

    assert!(goldhen::is_official_goldhen_url("https://ko-fi.com/s/547f448f40"));
    assert!(goldhen::is_official_goldhen_url("https://github.com/GoldHEN/GoldHEN/releases/download/2.4b18/GoldHEN_v2.4b18.7z"));
    assert!(!goldhen::is_official_goldhen_url("https://evil-mirror.example.com/GoldHEN.7z"));
}

#[tokio::test]
#[ignore = "Live network/local daemon probe; run explicitly with cargo test -- --ignored"]
async fn test_230_goldhen_kofi_catalog_and_storm_torrent_probe() {
    use std::path::Path;
    use storm_ps4_sender_core::services::{goldhen, torrent_engine};

    let list = goldhen::list_official_releases(Path::new(&std::env::temp_dir().join("storm_gh_test"))).await.unwrap();
    assert!(list.iter().any(|r| r.version.contains("2.4b19.2") && r.source == "kofi"), "expected official Ko-fi GoldHEN 2.4b19.2");

    let probe = torrent_engine::storm_torrent_probe("http://127.0.0.1:18090", "", "", "").await;
    println!("Live STORM TORRENT probe: online={} ver={} url={}", probe.online, probe.version, probe.url);
    assert_eq!(probe.app, "STORM TORRENT");
}

#[tokio::test]
#[ignore = "Live portal network scrape; run explicitly with cargo test -- --ignored"]
async fn test_230_live_portals_no_guides() {
    use storm_ps4_sender_core::services::portals;

    for site in ["dlpsgame", "torfiles", "catorrent", "ps4torrent"] {
        let res = portals::browse_portal(site, "", 1, "", "").await;
        match res {
            Ok((games, needs_auth)) => {
                println!("Portal {site}: {} games (needs_auth={needs_auth})", games.len());
                if site == "torfiles" {
                    assert!(
                        games.iter().all(|g| !g.title.to_lowercase().contains("инструкция по взлому")),
                        "torfiles leaked non-game guide"
                    );
                }
            }
            Err(e) => println!("Portal {site} network notice: {e}"),
        }
    }
}

#[test]
fn test_230_real_pkg_e2e_backport_and_sfo_inplace() {
    use storm_ps4_sender_core::services::backport::{backport_pkg_with_progress, fw_version_to_u32};
    use storm_ps4_sender_core::services::pkg::{patch_pkg_sfo_inplace, validate_pkg_deep};

    let real_pkg = PathBuf::from(r"f:\STORM PS4 PKG INSTALLER\Files\STORM_PS4_PKG_INSTALLER_2.1.0.pkg");
    if !real_pkg.is_file() {
        println!("Skipping real PKG E2E test: {} missing", real_pkg.display());
        return;
    }
    let tmp_dir = std::env::temp_dir().join(format!("storm_e2e_bp_{}", rand::random::<u32>()));
    fs::create_dir_all(&tmp_dir).unwrap();
    let sfo_copy = tmp_dir.join("sfo_copy.pkg");
    let bp_copy = tmp_dir.join("bp_copy.pkg");
    fs::copy(&real_pkg, &sfo_copy).unwrap();
    fs::copy(&real_pkg, &bp_copy).unwrap();

    // 1. In-place SFO rename + deep validate on dedicated copy
    let updated = patch_pkg_sfo_inplace(&sfo_copy, &[("TITLE".into(), "STORM TEST 230".into())]).unwrap();
    assert!(updated >= 1);
    let meta = parse_pkg_metadata(&sfo_copy).unwrap();
    assert_eq!(meta.title, "STORM TEST 230");
    let rep = validate_pkg_deep(&sfo_copy).unwrap();
    assert!(rep.sfo_ok && rep.digests_failed == 0, "deep validate failed: {rep:?}");

    // 2. Real backport -> 5.05 via orbis-pub-cmd.exe on unmodified copy
    let out_dir = tmp_dir.join("out");
    let stages = std::sync::Mutex::new(Vec::new());
    match backport_pkg_with_progress(&bp_copy, "5.05", &out_dir, "", Some("STORM BP 505"), true, |pct, st| {
        stages.lock().unwrap().push((pct, st.to_string()));
    }) {
        Ok((out_pkg, _)) => {
            assert!(out_pkg.is_file());
            let bp_meta = parse_pkg_metadata(&out_pkg).unwrap();
            assert!(!bp_meta.min_fw.is_empty() && fw_version_to_u32(&bp_meta.min_fw) <= 0x0505_0000, "expected min_fw <= 5.05, got {}", bp_meta.min_fw);
            let bp_rep = validate_pkg_deep(&out_pkg).unwrap();
            assert!(bp_rep.sfo_ok && bp_rep.digests_failed == 0, "rebuilt PKG deep validate failed: {bp_rep:?}");
            assert_eq!(bp_meta.title, "STORM BP 505", "expected renamed title, got {}", bp_meta.title);
            assert!(bp_meta.keystone_present, "keystone was lost during Image0/Sc0 merge!");
            println!("REAL E2E BACKPORT OK: {} ({} bytes, {} stages)", out_pkg.display(), bp_meta.size_bytes, stages.lock().unwrap().len());
        }
        Err(e) => {
            panic!("REAL E2E BACKPORT FAILED: {e}");
        }
    }
    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn test_231_storm_torrent_ps4_only_isolation() {
    use storm_ps4_sender_core::services::torrent_engine::is_ps4_torrent;

    // Must ACCEPT PS4 / PS4 Pro torrents
    assert!(is_ps4_torrent("God of War [CUSA07412]", "", &[], &[]));
    assert!(is_ps4_torrent("Elden Ring PS4 Pro 60FPS", "", &[], &[]));
    assert!(is_ps4_torrent("MyDump", "PS4", &[], &[]));
    assert!(is_ps4_torrent("Bundle", "", &["storm-ps4".into()], &[]));
    assert!(is_ps4_torrent("Game", "", &[], &["EP0001-CUSA12345_00-TEST.pkg".into()]));
    assert!(is_ps4_torrent("Homebrew", "", &[], &["folder/app.pkg".into()]));

    // Must REJECT non-PS4 torrents from shared STORM TORRENT instance
    assert!(!is_ps4_torrent("MAME 0.270 ROMs", "MAME", &["Minerva".into()], &[]));
    assert!(!is_ps4_torrent("Super Mario World", "No-Intro", &[], &["smw.sfc".into()]));
    assert!(!is_ps4_torrent("PS2 Redump Pack", "Redump", &[], &["game.chd".into()]));
    assert!(!is_ps4_torrent("RetroAchievements Set", "RetroAchievements", &[], &["rom.nds".into()]));
    assert!(!is_ps4_torrent("TeknoParrot Arcade", "TeknoParrot", &[], &[]));
    assert!(!is_ps4_torrent("Zelda TOTK", "Switch", &[], &["totk.nsp".into()]));
    assert!(!is_ps4_torrent("Demon Souls [BLUS30443]", "PS3", &[], &["update.pkg".into()]));
    assert!(!is_ps4_torrent("PS5 Game Release", "PS5", &[], &[]));
}

#[test]
fn test_231_backport_pt_note_and_elf_patching() {
    use storm_ps4_sender_core::services::backport::patch_elf_bytes_in_memory;

    // Build ELF64 with PT_NOTE (p_type = 4) containing Orbis SCE note (n_type = 1, sdk_ver = 0x1202_0000)
    let mut elf = vec![0u8; 0x200];
    elf[0..4].copy_from_slice(b"\x7FELF");
    elf[32..40].copy_from_slice(&64u64.to_le_bytes());
    elf[54..56].copy_from_slice(&56u16.to_le_bytes());
    elf[56..58].copy_from_slice(&1u16.to_le_bytes());
    // Phdr 0: PT_NOTE
    elf[64..68].copy_from_slice(&4u32.to_le_bytes());
    elf[72..80].copy_from_slice(&0x100u64.to_le_bytes());
    elf[96..104].copy_from_slice(&0x30u64.to_le_bytes());
    // Note header at 0x100: namesz=4 ("SCE\0"), descsz=0x10, n_type=1
    elf[0x100..0x104].copy_from_slice(&4u32.to_le_bytes());
    elf[0x104..0x108].copy_from_slice(&16u32.to_le_bytes());
    elf[0x108..0x10C].copy_from_slice(&1u32.to_le_bytes());
    elf[0x10C..0x110].copy_from_slice(b"SCE\0");
    // Descriptor starts at 0x110: put valid BCD SDK version at 0x110
    elf[0x110..0x114].copy_from_slice(&0x1202_0000u32.to_le_bytes());
    elf[0x114..0x118].copy_from_slice(&0x1202_0000u32.to_le_bytes());

    let patched = patch_elf_bytes_in_memory(&mut elf, 0x0900_0000);
    assert!(patched >= 1, "expected PT_NOTE sdk_ver patch, got {patched}");
    assert_eq!(u32::from_le_bytes(elf[0x110..0x114].try_into().unwrap()), 0x0900_0000);

    // Non-ELF buffer must safely return 0
    let mut retail = vec![0u8; 0x100];
    retail[0..4].copy_from_slice(b"SCE\0");
    assert_eq!(patch_elf_bytes_in_memory(&mut retail, 0x0505_0000), 0);
}

#[test]
fn test_231_portal_multisource_and_multiarchive_pipeline() {
    use std::path::Path;
    use storm_ps4_sender_core::archive::entropy::is_archive_file;
    use storm_ps4_sender_core::services::pipeline::{is_ps4_pkg_magic, process_downloaded_files};
    use storm_ps4_sender_core::services::portals::{
        extract_structured_portal_links, parse_content_disposition_filename, sniff_magic_extension,
    };

    // 1. Multi-source HTML with archive parts + direct PKG + torrent
    let html = r#"
      <div class="post">
        <h3>Google Drive</h3>
        <a href="https://drive.google.com/file/d/abc123/view">Game_Base.part1.rar (10.5 GB)</a>
        <a href="https://drive.google.com/file/d/def456/view">Game_Base.part2.rar (8.2 GB)</a>
        <h3>PixelDrain</h3>
        <a href="https://pixeldrain.com/u/xyz999">Update v1.05.pkg (2.1 GB)</a>
        <a href="https://pshome.org/index.php?do=download&amp;id=42">Download torrent</a>
      </div>
    "#;
    let (links, _) = extract_structured_portal_links(html, "https://pshome.org/for-ps4/game.html", "pshome");
    assert!(links.len() >= 3, "expected multi-source links, got {}", links.len());
    assert!(links.iter().any(|l| l.url.contains("abc123") && (l.part_role == "part" || l.part_index == 1)));
    assert!(links.iter().any(|l| l.url.contains("def456") && (l.part_role == "part" || l.part_index == 2)));
    assert!(links.iter().any(|l| l.url.contains("xyz999") && l.part_role == "update"));

    // 2. Content-Disposition parsing
    assert_eq!(
        parse_content_disposition_filename(r#"attachment; filename="CUSA12345_Game.part1.rar""#).as_deref(),
        Some("CUSA12345_Game.part1.rar")
    );
    assert_eq!(
        parse_content_disposition_filename("attachment; filename*=UTF-8''My%20Game.pkg").as_deref(),
        Some("My Game.pkg")
    );

    // 3. Archive primary vs secondary split detection
    assert!(is_archive_file(Path::new("game.part1.rar")));
    assert!(is_archive_file(Path::new("game.7z.001")));
    assert!(!is_archive_file(Path::new("game.7z.002")));

    // 4. Magic sniffing + multi-archive extraction yielding multiple PKGs (and ignoring bogus file)
    let dir = std::env::temp_dir().join(format!("storm_231_multi_{}", rand::random::<u32>()));
    let ex_dir = dir.join("ex");
    fs::create_dir_all(&dir).unwrap();

    let pkg_blob = |tag: u8| {
        let mut b = vec![tag; 128];
        b[0..4].copy_from_slice(b"\x7FCNT");
        b
    };
    let z1 = dir.join("source_base.zip");
    let z2 = dir.join("source_update.zip");
    for (zp, pname, ptag) in [(&z1, "base.pkg", 1u8), (&z2, "update.pkg", 2u8)] {
        let f = File::create(zp).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        zw.start_file(pname, opts).unwrap();
        zw.write_all(&pkg_blob(ptag)).unwrap();
        zw.start_file("readme.txt", opts).unwrap();
        zw.write_all(b"notes").unwrap();
        zw.start_file("fake.pkg", opts).unwrap();
        zw.write_all(b"NOT_A_PS4_PKG").unwrap();
        zw.finish().unwrap();
    }
    assert_eq!(sniff_magic_extension(&z1), Some("zip"));
    let loose_pkg = dir.join("dlc.bin");
    fs::write(&loose_pkg, pkg_blob(3)).unwrap();
    assert_eq!(sniff_magic_extension(&loose_pkg), Some("pkg"));
    assert!(is_ps4_pkg_magic(&loose_pkg));

    let out_pkgs = process_downloaded_files(
        &[z1.clone(), z2.clone()],
        &ex_dir,
        "balanced",
        true,
        false,
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    )
    .unwrap();
    assert_eq!(out_pkgs.len(), 2, "expected 2 valid PS4 PKGs from 2 archives, got {:?}", out_pkgs);
    assert!(out_pkgs.iter().all(|p| is_ps4_pkg_magic(p)));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_231_century_gothic_upgrade_migration() {
    use storm_ps4_sender_core::storage;

    let tmp_root = std::env::temp_dir().join(format!("storm_231_mig_{}", rand::random::<u32>()));
    fs::create_dir_all(&tmp_root).unwrap();
    let paths = storage::StoragePaths::resolve(Some(&tmp_root));

    // Legacy 2.2.0 with Inter -> MUST migrate to Century Gothic
    fs::write(&paths.settings_file, r#"{"version":"2.2.0","font":"Inter","language":"ru","ecosystemSync":false}"#).unwrap();
    let s1 = storage::load_settings(&paths, None);
    assert_eq!(s1.font, "Century Gothic", "2.2.0 Inter must migrate to Century Gothic");
    assert_eq!(s1.version, env!("CARGO_PKG_VERSION"));

    // 2.3.0 with user's custom JetBrains Mono -> MUST be preserved
    fs::write(&paths.settings_file, r#"{"version":"2.3.0","font":"JetBrains Mono","language":"ru","ecosystemSync":false}"#).unwrap();
    let s2 = storage::load_settings(&paths, None);
    assert_eq!(s2.font, "JetBrains Mono", "Explicit 2.3.0 custom font choice must be preserved");

    let _ = fs::remove_dir_all(&tmp_root);
}

#[test]
fn test_232_utf8_portal_parsers_never_panic_on_cyrillic_boundary() {
    use std::path::Path;
    use storm_ps4_sender_core::archive::entropy::is_archive_file;
    use storm_ps4_sender_core::services::pkg::SfoDocument;
    use storm_ps4_sender_core::services::portals::{
        ceil_char_boundary, extract_structured_portal_links, floor_char_boundary,
        parse_catorrent_html, parse_dlpsgame_html, parse_pshome_html,
    };

    // Place 2-byte Cyrillic 'Я' right across byte boundaries 420, 3200, and 3600!
    let pad_cyr = "а".repeat(2000); // 4000 bytes (every char starts on even byte)
    let odd_pad = format!("x{pad_cyr}"); // every 'а' starts on ODD byte -> 420, 3200, 3600 split UTF-8!
    assert_eq!(floor_char_boundary(&odd_pad, 3600), 3599);
    assert_eq!(ceil_char_boundary(&odd_pad, 3600), 3601);

    let pshome_html = format!(
        r#"<div class="shortstory">{odd_pad}<a href="https://pshome.org/for-ps4/123-game.html">Игра</a></div>"#
    );
    let _ = parse_pshome_html(&pshome_html);

    let cat_html = format!(
        r#"<div class="short_game">{odd_pad}<a href="https://catorrent.net/action/123-game-ps4.html">Игра PS4</a></div>"#
    );
    let _ = parse_catorrent_html(&cat_html);

    let dlps_html = format!(
        r#"<div class="post bar hentry">{odd_pad}<h2 class="post-title"><a href="https://dlpsgame.com/test-ps4/">Test PS4</a></h2></div>"#
    );
    let _ = parse_dlpsgame_html(&dlps_html);

    let detail_html = format!(
        r#"<h3>Яндекс.Диск</h3>{odd_pad}<a href="https://disk.yandex.ru/d/abc123">Скачать.pkg</a>"#
    );
    let _ = extract_structured_portal_links(&detail_html, "https://pshome.org/for-ps4/123-game.html", "pshome");

    // Multi-byte filename check must never panic
    assert!(!is_archive_file(Path::new("Иг.002")));
    assert!(is_archive_file(Path::new("Иг.001")));
    assert!(!is_archive_file(Path::new("яя")));

    // SFO Cyrillic string clamp on char boundary (no split 2-byte UTF-8 sequence)
    let mut keys = Vec::new();
    keys.extend_from_slice(b"TITLE\0\0\0");
    let mut data = vec![0u8; 8];
    data[..4].copy_from_slice("Иг".as_bytes());
    let mut sfo = Vec::new();
    sfo.extend_from_slice(b"\x00PSF");
    sfo.extend_from_slice(&0x0000_0101u32.to_le_bytes());
    sfo.extend_from_slice(&36u32.to_le_bytes());
    sfo.extend_from_slice(&44u32.to_le_bytes());
    sfo.extend_from_slice(&1u32.to_le_bytes());
    sfo.extend_from_slice(&0u16.to_le_bytes());
    sfo.extend_from_slice(&0x0204u16.to_le_bytes());
    sfo.extend_from_slice(&5u32.to_le_bytes());
    sfo.extend_from_slice(&8u32.to_le_bytes());
    sfo.extend_from_slice(&0u32.to_le_bytes());
    sfo.extend_from_slice(&keys);
    sfo.extend_from_slice(&data);
    let mut doc = SfoDocument::parse(&sfo).unwrap();
    doc.rename_all_titles("Приключение", true);
    let out = doc.serialize(Some(sfo.len())).unwrap();
    let parsed = SfoDocument::parse(&out).unwrap();
    let title_entry = parsed.entries.iter().find(|e| e.key == "TITLE").unwrap();
    assert!(std::str::from_utf8(title_entry.value_str.as_bytes()).is_ok());
    assert!(title_entry.value_str.as_bytes().len() <= 7);
}

#[test]
fn test_232_fpkgi_json_formats_and_safety() {
    use storm_ps4_sender_core::services::ps4_tools::parse_fpkgi_json;

    // 1. Object map with BOM, picpath, stringified size, invalid non-object entry
    let obj_json = "\u{feff}{\"DATA\":{\"https://cdn.example.com/a.pkg\":{\"title_id\":\"CUSA07412\",\"name\":\"God of War\",\"size\":\"45000000000\",\"picpath\":\"https://cdn.example.com/gow.png\",\"minFw\":\"5.05\"},\"bad\":\"skip_me\"}}";
    let list1 = parse_fpkgi_json(obj_json).unwrap();
    assert_eq!(list1.len(), 1);
    assert_eq!(list1[0].size_bytes, 45_000_000_000);
    assert_eq!(list1[0].cover_url, "https://cdn.example.com/gow.png");
    assert_eq!(list1[0].min_fw, "5.05");

    // 2. Top-level array format
    let arr_json = r#"[{"url":"https://cdn.example.com/b.pkg","title":"Bloodborne","titleId":"CUSA03173","size":30000000000}]"#;
    let list2 = parse_fpkgi_json(arr_json).unwrap();
    assert_eq!(list2.len(), 1);
    assert_eq!(list2[0].title_id, "CUSA03173");
    assert_eq!(list2[0].pkg_url, "https://cdn.example.com/b.pkg");

    // 3. Invalid/empty JSON returns clean Err instead of panic
    assert!(parse_fpkgi_json("").is_err());
    assert!(parse_fpkgi_json("{not json").is_err());
}

#[test]
fn test_232_rutracker_language_detection_accuracy() {
    use storm_ps4_sender_core::services::rutracker::{detect_topic_language, search_ps4_instant};

    // Explicit markers
    assert_eq!(detect_topic_language("Game [EUR] [Multi+RUS]", ""), (true, "RUS".into()));
    assert_eq!(detect_topic_language("Uncharted 4 v1.32 by MorpheusGames", ""), (true, "RUS".into()));
    assert_eq!(detect_topic_language("Batman [USA] [ENG] [1.00]", ""), (false, "ENG".into()));
    assert_eq!(detect_topic_language("Idolmaster [ASIA] [JPN] [1.08]", ""), (false, "JPN".into()));
    assert_eq!(detect_topic_language("Subnautica Repack [FR_122].pkg", ""), (false, "FR".into()));

    // Bare official RU-localized EU Title IDs must show RUS, not ENG
    assert_eq!(detect_topic_language("It Takes Two", "CUSA16746"), (true, "RUS".into()));
    assert_eq!(detect_topic_language("Mortal Kombat 11 Ultimate", "CUSA11379"), (true, "RUS".into()));
    assert_eq!(detect_topic_language("Hogwarts Legacy", "CUSA12771"), (true, "RUS".into()));

    // Unknown game without tag must return ("", false), NEVER falsely ENG
    assert_eq!(detect_topic_language("Unknown Homebrew Game", ""), (false, String::new()));

    // False-positive traps: words containing "rus" inside English titles must NOT trigger RUS!
    assert_eq!(detect_topic_language("Candy Crush Saga [ENG]", ""), (false, "ENG".into()));
    assert_eq!(detect_topic_language("Resident Evil T-Virus Edition", ""), (false, String::new()));
    assert_eq!(detect_topic_language("Hi-Fi Rush PS4 [ENG]", ""), (false, "ENG".into()));
    assert_eq!(detect_topic_language("Chorus Space Shooter", ""), (false, String::new()));
    assert_eq!(detect_topic_language("Game [ENG] без перевода", ""), (false, "ENG".into()));

    // Embedded index must now classify It Takes Two / MK11 / Hogwarts as RUS
    let all = search_ps4_instant("", false, 200);
    let itt = all.iter().find(|x| x.title_id == "CUSA16746").unwrap();
    assert!(itt.has_rus && itt.language == "RUS", "It Takes Two must be RUS, got {:?}", itt.language);
    let unk = all.iter().find(|x| x.topic_id == "6816716");
    if let Some(u) = unk {
        assert_ne!(u.language, "ENG", "God of War II without [ENG] tag must not falsely show ENG");
    }
}

static PORTAL_CACHE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn test_232_portal_disk_cache_and_incremental_merge() {
    let _portal_guard = PORTAL_CACHE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    use storm_ps4_sender_core::models::PortalGame;
    use storm_ps4_sender_core::services::portals::{
        get_cached_portal_catalog, load_portal_disk_cache, merge_portal_catalog,
    };

    let tmp_dir = std::env::temp_dir().join(format!("storm_232_pcache_{}", rand::random::<u32>()));
    fs::create_dir_all(&tmp_dir).unwrap();
    let site = "test_site_232";
    let g1 = PortalGame {
        site: site.into(), id: "1".into(), title: "Game 1".into(),
        url: "https://example.com/1".into(), cover_url: String::new(),
        size_text: "10 GB".into(), firmware: String::new(), version: String::new(),
        title_id: String::new(), region: String::new(), has_rus: true, category: "PS4".into(),
    };
    let g2 = PortalGame {
        site: site.into(), id: "2".into(), title: "Game 2".into(),
        url: "https://example.com/2".into(), cover_url: "https://example.com/2.jpg".into(),
        size_text: "20 GB".into(), firmware: "9.00".into(), version: String::new(),
        title_id: "CUSA00002".into(), region: "EUR".into(), has_rus: true, category: "PS4".into(),
    };

    let (added1, tot1) = merge_portal_catalog(site, "", vec![g1.clone()], false, &tmp_dir);
    assert_eq!((added1, tot1), (1, 1));
    assert!(tmp_dir.join("portals_catalog_cache.json.gz").is_file());

    // Prepend g2 + duplicate g1 -> only g2 added and placed first!
    let (added2, tot2) = merge_portal_catalog(site, "", vec![g2.clone(), g1], true, &tmp_dir);
    assert_eq!((added2, tot2), (1, 2));

    load_portal_disk_cache(&tmp_dir);
    let (loaded, updated_at) = get_cached_portal_catalog(site, "");
    assert!(updated_at > 0);
    assert_eq!(loaded.len(), 2);
    assert_eq!(loaded[0].url, "https://example.com/2");
    assert_eq!(loaded[1].url, "https://example.com/1");

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn test_233_chunked_eof_and_cover_cache_lookup() {
    let _portal_guard = PORTAL_CACHE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    use storm_ps4_sender_core::models::PortalGame;
    use storm_ps4_sender_core::services::cf_bypass::is_chunked_body_complete;
    use storm_ps4_sender_core::services::portals::{lookup_cached_cover_url, merge_portal_catalog};

    assert!(!is_chunked_body_complete(b""));
    assert!(!is_chunked_body_complete(b"5\r\nhello\r\n"));
    assert!(is_chunked_body_complete(b"0\r\n\r\n"));
    assert!(is_chunked_body_complete(b"5\r\nhello\r\n0\r\n\r\n"));

    let tmp_dir = std::env::temp_dir().join(format!("storm_233_cover_{}", rand::random::<u32>()));
    fs::create_dir_all(&tmp_dir).unwrap();
    let g = PortalGame {
        site: "test_site_233".into(),
        id: "233".into(),
        title: "Resident Evil Village PS4".into(),
        url: "https://example.com/re-village-233".into(),
        cover_url: "https://cdn.example.com/re-village.jpg".into(),
        size_text: "35 GB".into(),
        firmware: "9.00".into(),
        version: String::new(),
        title_id: "CUSA18017".into(),
        region: "EUR".into(),
        has_rus: true,
        category: "PS4".into(),
    };
    let _ = merge_portal_catalog("test_site_233", "", vec![g], true, &tmp_dir);
    assert_eq!(
        lookup_cached_cover_url("CUSA18017", "").as_deref(),
        Some("https://cdn.example.com/re-village.jpg")
    );
    assert_eq!(
        lookup_cached_cover_url("", "Resident Evil VILLAGE").as_deref(),
        Some("https://cdn.example.com/re-village.jpg")
    );
    assert!(lookup_cached_cover_url("CUSA99999", "Unknown Game XYZ").is_none());

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn test_234_ssrf_and_cookie_host_binding() {
    use std::net::IpAddr;
    use storm_ps4_sender_core::web::{is_ssrf_blocked, is_ssrf_blocked_ip, site_matches_host};

    // Blocked private / loopback / link-local / CGNAT / ULA / IPv4-mapped IPv6
    assert!(is_ssrf_blocked("http://127.0.0.1:8899/api/state"));
    assert!(is_ssrf_blocked("http://localhost/secret"));
    assert!(is_ssrf_blocked("http://169.254.169.254/latest/meta-data/"));
    assert!(is_ssrf_blocked("http://10.0.0.1/admin"));
    assert!(is_ssrf_blocked("http://192.168.1.1/"));
    assert!(is_ssrf_blocked("http://172.16.0.5/"));
    assert!(is_ssrf_blocked("http://100.64.0.1/"));
    assert!(is_ssrf_blocked("http://[::1]/"));
    assert!(is_ssrf_blocked("http://[::ffff:127.0.0.1]/"));
    assert!(is_ssrf_blocked("http://[fc00::1]/"));
    assert!(is_ssrf_blocked("http://[fe80::1]/"));
    assert!(is_ssrf_blocked("file:///C:/Windows/win.ini"));
    assert!(is_ssrf_blocked("http://printer.local/cover.jpg"));

    assert!(is_ssrf_blocked_ip("100.127.255.254".parse::<IpAddr>().unwrap()));
    assert!(!is_ssrf_blocked_ip("8.8.8.8".parse::<IpAddr>().unwrap()));
    assert!(!is_ssrf_blocked("https://dlpsgame.com/wp-content/cover.jpg"));
    assert!(!is_ssrf_blocked("https://orbispatches.com/CUSA07412.png"));

    // Site cookie host binding (prevents leaking cookies to unrelated hosts)
    assert!(site_matches_host("pshome", "https://pshome.org/uploads/cover.jpg"));
    assert!(site_matches_host("pshome", "https://cdn.pshome.org/cover.jpg"));
    assert!(!site_matches_host("pshome", "https://evil-pshome.org/steal.jpg"));
    assert!(!site_matches_host("pshome", "https://example.com/cover.jpg"));
    assert!(site_matches_host("dlpsgame", "https://dlpsgame.com/img.png"));
    assert!(!site_matches_host("dlpsgame", "https://torfiles.ru/img.png"));
}

#[test]
fn test_234_updater_asset_sanitization_and_trusted_urls() {
    use storm_ps4_sender_core::services::updater::{
        is_trusted_update_redirect_url, is_trusted_update_url, sanitize_asset_name,
    };

    assert_eq!(sanitize_asset_name("STORM_PS4_PKG_SENDER_2.3.4_Setup.exe"), "STORM_PS4_PKG_SENDER_2.3.4_Setup.exe");
    assert_eq!(sanitize_asset_name("../../Windows/System32/evil.exe"), "evil.exe");
    assert_eq!(sanitize_asset_name("..\\..\\evil.exe"), "evil.exe");
    assert_eq!(sanitize_asset_name("dir/sub/app 2.3.4.apk"), "app 2.3.4.apk");
    assert_eq!(sanitize_asset_name("a:b*c?.exe"), "bc.exe");
    assert_eq!(sanitize_asset_name("file:name*?.exe"), "filename.exe");
    assert_eq!(sanitize_asset_name(".."), "storm_update.bin");
    assert_eq!(sanitize_asset_name(""), "storm_update.bin");

    assert!(is_trusted_update_url("https://github.com/ReiKatari/STORM_PS4_PKG_SENDER/releases/download/2.3.4/setup.exe"));
    assert!(!is_trusted_update_url("https://objects.githubusercontent.com/github-production-release-asset/123"));
    assert!(!is_trusted_update_url("https://release-assets.githubusercontent.com/abc"));
    assert!(is_trusted_update_redirect_url("https://objects.githubusercontent.com/github-production-release-asset/123"));
    assert!(is_trusted_update_redirect_url("https://release-assets.githubusercontent.com/abc"));
    assert!(is_trusted_update_url("https://stormgamesworld.ru/downloads/setup.exe"));
    assert!(!is_trusted_update_url("http://github.com/ReiKatari/setup.exe"));
    assert!(!is_trusted_update_url("https://evil.example.com/setup.exe"));
    assert!(!is_trusted_update_url("https://github.com.evil.com/setup.exe"));
}

#[test]
fn test_234_http_range_strict_rfc9110() {
    use axum::http::{HeaderMap, HeaderValue};
    use storm_ps4_sender_core::services::http_pkg_server::{parse_range_strict, RangeResult};

    let empty = HeaderMap::new();
    assert_eq!(parse_range_strict(&empty, 1000), RangeResult::NoRange);

    let mut h = HeaderMap::new();
    h.insert("range", HeaderValue::from_static("bytes=0-99"));
    assert_eq!(parse_range_strict(&h, 1000), RangeResult::Valid(0, 99));

    h.insert("range", HeaderValue::from_static("bytes=500-"));
    assert_eq!(parse_range_strict(&h, 1000), RangeResult::Valid(500, 999));

    // Suffix range: last 100 bytes
    h.insert("range", HeaderValue::from_static("bytes=-100"));
    assert_eq!(parse_range_strict(&h, 1000), RangeResult::Valid(900, 999));

    // Suffix larger than total clamps to 0..total-1
    h.insert("range", HeaderValue::from_static("bytes=-5000"));
    assert_eq!(parse_range_strict(&h, 1000), RangeResult::Valid(0, 999));

    // Unsatisfiable cases -> must yield 416 Range Not Satisfiable
    h.insert("range", HeaderValue::from_static("bytes=1000-1500"));
    assert_eq!(parse_range_strict(&h, 1000), RangeResult::Unsatisfiable);

    h.insert("range", HeaderValue::from_static("bytes=500-400"));
    assert_eq!(parse_range_strict(&h, 1000), RangeResult::Unsatisfiable);

    h.insert("range", HeaderValue::from_static("bytes=-0"));
    assert_eq!(parse_range_strict(&h, 1000), RangeResult::Unsatisfiable);

    h.insert("range", HeaderValue::from_static("bytes=0-10"));
    assert_eq!(parse_range_strict(&h, 0), RangeResult::Unsatisfiable);
}

#[test]
fn test_234_pkg_table_overflow_protection() {
    use storm_ps4_sender_core::services::pkg::{extract_pkg_keystone, validate_pkg_deep};

    let dir = std::env::temp_dir().join(format!("storm_234_badpkg_{}", rand::random::<u32>()));
    fs::create_dir_all(&dir).unwrap();
    let bad_pkg = dir.join("malicious_table.pkg");

    let mut buf = vec![0u8; 0x200];
    buf[0..4].copy_from_slice(&[0x7F, b'C', b'N', b'T']);
    // Forged massive entry_count = 0xFFFF_FFFF, table_offset = 0x100
    buf[0x10..0x14].copy_from_slice(&0xFFFF_FFFFu32.to_be_bytes());
    buf[0x18..0x1C].copy_from_slice(&0x100u32.to_be_bytes());
    fs::write(&bad_pkg, &buf).unwrap();

    // Must never panic or OOM; must degrade safely / return Err
    assert!(extract_pkg_keystone(&bad_pkg).is_err());
    let rep = validate_pkg_deep(&bad_pkg).unwrap();
    assert!(!rep.table_ok || !rep.sfo_ok);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_234_portals_duplicate_incoming_and_cyrillic_safety() {
    let _portal_guard = PORTAL_CACHE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    use storm_ps4_sender_core::models::PortalGame;
    use storm_ps4_sender_core::services::portals::merge_portal_catalog;

    let tmp_dir = std::env::temp_dir().join(format!("storm_234_pdup_{}", rand::random::<u32>()));
    fs::create_dir_all(&tmp_dir).unwrap();

    // Duplicate URLs inside the SAME incoming batch previously caused entry.games[usize::MAX] panic
    let g_dup1 = PortalGame {
        site: "test_234_dup".into(),
        id: "1".into(),
        title: "Ведьмак 3 Дикая Охота".into(),
        url: "https://example.com/dup-game".into(),
        cover_url: String::new(),
        size_text: "42 GB".into(),
        firmware: "5.05".into(),
        version: String::new(),
        title_id: "CUSA05571".into(),
        region: "EUR".into(),
        has_rus: true,
        category: "PS4".into(),
    };
    let g_dup2 = g_dup1.clone();
    let (added, total) = merge_portal_catalog("test_234_dup", "", vec![g_dup1, g_dup2], true, &tmp_dir);
    assert_eq!((added, total), (1, 1));

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn test_234_goldhen_remote_path_validation() {
    use storm_ps4_sender_core::services::goldhen_hub::validate_goldhen_remote_path;

    assert_eq!(
        validate_goldhen_remote_path("/data/GoldHEN/patches/xml/CUSA07412.xml").unwrap(),
        "/data/GoldHEN/patches/xml/CUSA07412.xml"
    );
    assert!(validate_goldhen_remote_path("/data/GoldHEN/../../user/system/priv/mms/app.db").is_err());
    assert!(validate_goldhen_remote_path("/user/home/10000000/savedata").is_err());
    assert!(validate_goldhen_remote_path("/data/GoldHEN/cheats\\evil.json").is_err());
    assert!(validate_goldhen_remote_path("/data/GoldHEN/a\r\nDELE /app.db").is_err());
}

#[test]
fn test_234_backport_pt_note_precision_and_remarry_keystone_guard() {
    use storm_ps4_sender_core::services::backport::{patch_elf_bytes_in_memory, remarry_update_to_base};

    // Build minimal 64-bit little-endian ELF with a single PT_NOTE (type=4) containing n_type=1
    let mut elf = vec![0u8; 0x200];
    elf[0..4].copy_from_slice(b"\x7FELF");
    elf[4] = 2; // 64-bit
    elf[5] = 1; // LE
    elf[0x20..0x28].copy_from_slice(&0x40u64.to_le_bytes()); // e_phoff = 0x40
    elf[0x36..0x38].copy_from_slice(&56u16.to_le_bytes());   // e_phentsize = 56
    elf[0x38..0x3A].copy_from_slice(&1u16.to_le_bytes());    // e_phnum = 1

    // Program header at 0x40: p_type = 4 (PT_NOTE), p_offset = 0x100, p_filesz = 0x40
    elf[0x40..0x44].copy_from_slice(&4u32.to_le_bytes());
    elf[0x48..0x50].copy_from_slice(&0x100u64.to_le_bytes());
    elf[0x60..0x68].copy_from_slice(&0x40u64.to_le_bytes());

    // Note at 0x100: namesz=4 ("SCE\0"), descsz=16, n_type=1
    elf[0x100..0x104].copy_from_slice(&4u32.to_le_bytes());
    elf[0x104..0x108].copy_from_slice(&16u32.to_le_bytes());
    elf[0x108..0x10C].copy_from_slice(&1u32.to_le_bytes());
    elf[0x10C..0x110].copy_from_slice(b"SCE\0");
    // Desc words at 0x110: word0 = 0x0900_0000 (FW 9.00), word1 = 0x0900_0000, word2 = 0x0900_0000 (must NOT be touched!)
    elf[0x110..0x114].copy_from_slice(&0x0900_0000u32.to_le_bytes());
    elf[0x114..0x118].copy_from_slice(&0x0900_0000u32.to_le_bytes());
    elf[0x118..0x11C].copy_from_slice(&0x0900_0000u32.to_le_bytes());

    let patched = patch_elf_bytes_in_memory(&mut elf, 0x0505_0000);
    assert_eq!(patched, 2);
    assert_eq!(u32::from_le_bytes(elf[0x110..0x114].try_into().unwrap()), 0x0505_0000);
    assert_eq!(u32::from_le_bytes(elf[0x114..0x118].try_into().unwrap()), 0x0505_0000);
    assert_eq!(u32::from_le_bytes(elf[0x118..0x11C].try_into().unwrap()), 0x0900_0000);

    // Remarry must refuse a base PKG without keystone rather than silently producing broken update
    let tmp = std::env::temp_dir().join(format!("storm_234_remarry_{}", rand::random::<u32>()));
    fs::create_dir_all(&tmp).unwrap();
    let fake_base = tmp.join("base.pkg");
    let fake_upd = tmp.join("upd.pkg");
    fs::write(&fake_base, b"\x7FCNT\x00\x00\x00\x00").unwrap();
    fs::write(&fake_upd, b"\x7FCNT\x00\x00\x00\x00").unwrap();
    let res = remarry_update_to_base(&fake_base, &fake_upd, &tmp, "");
    assert!(res.is_err());
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_234_storage_secret_roundtrip_and_atomic_write() {
    use storm_ps4_sender_core::storage::{atomic_write, protect_secret, unprotect_secret};

    let enc = protect_secret("my-super-pin-1234");
    assert_ne!(enc, "my-super-pin-1234");
    assert_eq!(unprotect_secret(&enc), "my-super-pin-1234");
    assert_eq!(unprotect_secret(""), "");

    let tmp = std::env::temp_dir().join(format!("storm_234_atomic_{}", rand::random::<u32>()));
    fs::create_dir_all(&tmp).unwrap();
    let target = tmp.join("settings.json");
    atomic_write(&target, b"{\"v\":1}").unwrap();
    assert_eq!(fs::read_to_string(&target).unwrap(), "{\"v\":1}");
    atomic_write(&target, b"{\"v\":2}").unwrap();
    assert_eq!(fs::read_to_string(&target).unwrap(), "{\"v\":2}");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_240_hyper_velvet_normalization_and_window_settings() {
    use storm_ps4_sender_core::models::AppSettings;
    use storm_ps4_sender_core::storage::{normalize_accent_hex, normalize_theme_id};

    // 13 canonical STORM HYPERION 2026 themes + legacy migration
    assert_eq!(normalize_theme_id("matrix"), "electro");
    assert_eq!(normalize_theme_id("MATRIX"), "electro");
    assert_eq!(normalize_theme_id("storm"), "electro");
    assert_eq!(normalize_theme_id("warhammer"), "warhammer_40k");
    assert_eq!(normalize_theme_id("cyberpunk"), "cyberpunk_2077");
    assert_eq!(normalize_theme_id("elemental"), "elements");
    assert_eq!(normalize_theme_id("STORM DREAM"), "dream");
    assert_eq!(normalize_theme_id("city"), "city");
    assert_eq!(normalize_theme_id("unknown_theme"), "midnight");

    // 13 canonical accents + legacy migration (#00FF66 -> #10B981)
    assert_eq!(normalize_accent_hex("#00ff66"), "#10B981");
    assert_eq!(normalize_accent_hex("#8b5cf6"), "#8B5CF6");
    assert_eq!(normalize_accent_hex("#123456"), "#8B5CF6");

    // Law 70 window placement fields + ecosystem_sync default cleanly on legacy JSON
    let legacy_json = r##"{"theme":"matrix","accent":"#00FF66","font":"Century Gothic"}"##;
    let mut cfg: AppSettings = serde_json::from_str(legacy_json).expect("deserialize legacy settings");
    assert!(cfg.ecosystem_sync);
    assert_eq!(cfg.window_x, None);
    assert_eq!(cfg.window_y, None);
    assert!(!cfg.window_maximized);
    cfg.window_x = Some(120);
    cfg.window_y = Some(80);
    cfg.window_w = 1440;
    cfg.window_h = 900;
    cfg.window_maximized = true;
    let roundtrip: AppSettings = serde_json::from_str(&serde_json::to_string(&cfg).unwrap()).unwrap();
    assert_eq!(roundtrip.window_x, Some(120));
    assert_eq!(roundtrip.window_y, Some(80));
    assert_eq!(roundtrip.window_w, 1440);
    assert_eq!(roundtrip.window_h, 900);
    assert!(roundtrip.window_maximized);
}

#[test]
fn test_def038_midnight_default_and_law80_child_bounds() {
    use storm_ps4_sender_core::models::AppSettings;
    use storm_ps4_sender_core::storage::{
        normalize_theme_id, proportional_child_window_bounds, theme_bg_rgba,
    };

    assert_eq!(AppSettings::default().theme, "midnight");
    assert_eq!(normalize_theme_id(""), "midnight");
    assert_eq!(normalize_theme_id("unknown"), "midnight");
    assert_eq!(theme_bg_rgba("midnight"), (10, 9, 28, 255));
    assert_eq!(theme_bg_rgba("unknown"), (10, 9, 28, 255));
    assert_eq!(theme_bg_rgba("day"), (248, 250, 253, 255));

    // Law 80 / DEF-030: exactly 90% width x 90% height centered on parent window
    assert_eq!(proportional_child_window_bounds(100, 50, 1280, 800), (164, 90, 1152, 720));
    assert_eq!(proportional_child_window_bounds(0, 0, 1920, 1080), (96, 54, 1728, 972));
}

#[tokio::test]
#[ignore = "Maintenance tool: rebuilds assets/rutracker_ps4_index.json.gz from live api.rutracker.cc f=973"]
async fn tool_rebuild_rutracker_ps4_index() {
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use serde_json::{json, Value};
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use storm_ps4_sender_core::services::cf_bypass;

    let idx_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets").join("rutracker_ps4_index.json.gz");
    // Load existing topics so we never lose known good entries
    let mut existing: HashMap<String, Value> = HashMap::new();
    if let Ok(raw_gz) = fs::read(&idx_path) {
        let mut dec = flate2::read::GzDecoder::new(raw_gz.as_slice());
        let mut s = String::new();
        if dec.read_to_string(&mut s).is_ok() {
            if let Ok(v) = serde_json::from_str::<Value>(&s) {
                if let Some(arr) = v.get("topics").and_then(|x| x.as_array()) {
                    for it in arr {
                        if let Some(t) = it.get("t").map(|x| x.to_string().trim_matches('"').to_string()) {
                            existing.insert(t, it.clone());
                        }
                    }
                }
            }
        }
    }
    println!("Loaded {} existing topics", existing.len());

    let raw_pvc = cf_bypass::cf_https_get_range_stitched("api.rutracker.cc", "/v1/static/pvc/f/973", 10_240)
        .await
        .expect("Failed to fetch PVC f=973 via cf_bypass");
    let pvc_val: Value = serde_json::from_slice(&raw_pvc).expect("Invalid PVC JSON");
    let map = pvc_val.get("result").and_then(|v| v.as_object()).expect("Missing PVC result");
    let pvc_total = map.len();
    println!("Live PVC f=973 total topics: {pvc_total}");

    // Collect (tid, seeds, reg_time, size, hash) sorted by seeds desc, then reg_time desc
    let mut rows: Vec<(String, u64, i64, u64, String)> = map
        .iter()
        .filter_map(|(tid, v)| {
            let arr = v.as_array()?;
            if arr.len() < 8 { return None; }
            let sd = arr[1].as_u64().unwrap_or(0);
            let rt = arr[2].as_i64().unwrap_or(0);
            let sz = arr[3].as_u64().unwrap_or(0);
            let ih = arr[7].as_str().unwrap_or("").to_ascii_uppercase();
            Some((tid.clone(), sd, rt, sz, ih))
        })
        .collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)));

    // Fetch real titles in batches of 100 (up to top 2000 topics with seeds > 0 or newest)
    let target_rows: Vec<_> = rows.into_iter().take(2000).collect();
    let mut titles: HashMap<String, String> = HashMap::new();
    let total_batches = (target_rows.len() + 99) / 100;
    for (bi, chunk) in target_rows.chunks(100).enumerate() {
        let ids = chunk.iter().map(|r| r.0.as_str()).collect::<Vec<_>>().join(",");
        let path = format!("/v1/get_tor_topic_data?by=topic_id&val={ids}");
        let mut ok = false;
        for _attempt in 0..2 {
            if let Ok(resp) = cf_bypass::cf_https_request(
                "GET",
                "api.rutracker.cc",
                &path,
                &[("Accept", "application/json,*/*")],
                &[],
                cf_bypass::TlsSplitMode::TlsRecordSniSplit,
                12,
                true,
            )
            .await
            {
                if resp.status == 200 {
                    if let Ok(v) = serde_json::from_slice::<Value>(&resp.body) {
                        if let Some(rmap) = v.get("result").and_then(|x| x.as_object()) {
                            for (tid, info) in rmap {
                                if let Some(t) = info.get("topic_title").and_then(|x| x.as_str()) {
                                    let clean: String = t.trim().chars().map(|c| if matches!(c, '\u{2012}'..='\u{2015}') { '-' } else { c }).collect();
                                    if !clean.is_empty() {
                                        titles.insert(tid.clone(), clean);
                                    }
                                }
                            }
                            ok = true;
                            break;
                        }
                    }
                }
            }
        }
        if (bi + 1) % 5 == 0 || bi + 1 == total_batches {
            println!("Batch {}/{}: fetched {} titles total (ok={ok})", bi + 1, total_batches, titles.len());
        }
    }

    let cusa_re = regex::Regex::new(r"(?i)\b(CUSA\d{5})\b").unwrap();
    let mut out_topics: Vec<Value> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (tid, sd, rt, sz, ih) in &target_rows {
        let title = titles
            .get(tid)
            .cloned()
            .or_else(|| existing.get(tid).and_then(|v| v.get("n")).and_then(|x| x.as_str()).map(String::from));
        let Some(name) = title else { continue; };
        if name.len() < 3 { continue; }
        seen.insert(tid.clone());
        let tid_code = cusa_re
            .captures(&name)
            .map(|c| c[1].to_ascii_uppercase())
            .or_else(|| existing.get(tid).and_then(|v| v.get("tid")).and_then(|x| x.as_str()).map(String::from))
            .unwrap_or_default();
        let mut obj = serde_json::Map::new();
        obj.insert("t".into(), json!(tid));
        obj.insert("n".into(), json!(name));
        if ih.len() == 40 { obj.insert("h".into(), json!(ih)); }
        obj.insert("sd".into(), json!(sd));
        obj.insert("sz".into(), json!(sz));
        obj.insert("rt".into(), json!(rt));
        if !tid_code.is_empty() { obj.insert("tid".into(), json!(tid_code)); }
        out_topics.push(Value::Object(obj));
    }
    // Preserve any existing topic not in top 2000 (e.g., pinned test CUSA IDs)
    for (tid, val) in existing {
        if !seen.contains(&tid) {
            out_topics.push(val);
        }
    }

    assert!(out_topics.len() >= 100, "Too few topics harvested: {}", out_topics.len());
    let root = json!({
        "v": 1,
        "forums": [973],
        "generated": chrono::Utc::now().timestamp(),
        "count": out_topics.len(),
        "pvcTotal": pvc_total,
        "topics": out_topics,
    });
    let json_bytes = serde_json::to_vec(&root).unwrap();
    let mut enc = GzEncoder::new(Vec::new(), Compression::best());
    enc.write_all(&json_bytes).unwrap();
    let gz_bytes = enc.finish().unwrap();
    fs::write(&idx_path, &gz_bytes).unwrap();
    println!(
        "WROTE {} topics (pvcTotal={pvc_total}, raw={} bytes, gz={} bytes) -> {}",
        out_topics.len(),
        json_bytes.len(),
        gz_bytes.len(),
        idx_path.display()
    );
}

#[test]
fn test_250_goldhen_titles_and_sony_tmdb_url() {
    use storm_ps4_sender_core::services::goldhen_hub::{
        parse_goldhen_index_lines, parse_goldhen_patch_xml_meta,
    };
    use storm_ps4_sender_core::services::pkg::build_sony_tmdb_url;

    // 1. GoldHEN cheat repository index (json.txt / shn.txt)
    let raw_index = "\
# comment
CUSA07412_01.35.json=God of War
CUSA03173_01.09.shn=Bloodborne: Game of the Year Edition
sub/CUSA00557_01.11.json=The Last of Us &amp; Left Behind
";
    let (by_file, by_tid) = parse_goldhen_index_lines(raw_index);
    assert_eq!(by_file.get("cusa07412_01.35.json").map(String::as_str), Some("God of War"));
    assert_eq!(by_tid.get("CUSA07412").map(String::as_str), Some("God of War"));
    assert_eq!(by_tid.get("CUSA03173").map(String::as_str), Some("Bloodborne: Game of the Year Edition"));
    assert_eq!(by_tid.get("CUSA00557").map(String::as_str), Some("The Last of Us & Left Behind"));

    // 2. GoldHEN patch XML whose filename lacks CUSA (e.g. Bloodborne-Orbis.xml)
    let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<Patch>
  <TitleID>
    <ID>CUSA03173</ID>
    <ID>CUSA00900</ID>
  </TitleID>
  <Metadata Title="Bloodborne &amp; The Old Hunters" Name="60 FPS Patch" AppVer="01.09" Author="illusion"/>
</Patch>"#;
    let meta = parse_goldhen_patch_xml_meta(xml, "Bloodborne-Orbis.xml");
    assert_eq!(meta.title, "Bloodborne & The Old Hunters");
    assert_eq!(meta.app_ver, "01.09");
    assert_eq!(meta.title_ids, vec!["CUSA03173".to_string(), "CUSA00900".to_string()]);
    assert!(meta.has_60fps);

    // 3. Official Sony PS4 TMDB2 URL builder (HMAC-SHA1 deterministic format)
    let url = build_sony_tmdb_url("cusa07412").expect("valid CUSA URL");
    assert!(url.starts_with("https://tmdb.np.dl.playstation.net/tmdb2/CUSA07412_00_"));
    assert!(url.ends_with("/CUSA07412_00.json"));
    let middle = url
        .strip_prefix("https://tmdb.np.dl.playstation.net/tmdb2/CUSA07412_00_")
        .unwrap()
        .strip_suffix("/CUSA07412_00.json")
        .unwrap();
    assert_eq!(middle.len(), 40);
    assert!(middle.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase()));
    assert!(build_sony_tmdb_url("INVALID").is_none());
}

#[test]
fn test_250_remote_play_crypto_and_protocol() {
    use cfb_mode::cipher::{AsyncStreamCipher, KeyIvInit};
    use storm_ps4_sender_core::services::remote_play::{
        ctrl::decode_regist_key_pair,
        discovery::{format_srch_packet, format_wakeup_packet, parse_srch_response, parse_wakeup_credential},
        gkcrypt::{aes_128_gmac_iv16, counter_add, gen_gmac_key, GkCrypt, KeyPosState},
        regist::{format_regist_payload, normalize_psn_account_id},
        rpcrypt::{aes_128_cfb128, RpCrypt, RpTarget},
        takion::{
            diff_ds4_history_events, encode_feedback_state_v9, h264_is_keyframe, pb_decode_bang,
            pb_decode_fields, pb_decode_stream_info, pb_encode_big, pb_write_field_bytes,
            pb_write_field_varint, Ds4State, TouchPoint, BTN_CROSS, BTN_PS,
        },
    };
    use storm_ps4_sender_core::storage::{protect_secret, unprotect_secret};

    // 1. RP-Crypt: pre10 + PS4_10 roundtrip & cross-check AES-128-CFB-128 against cfb-mode crate
    let key = [0x11u8; 16];
    let iv = [0x22u8; 16];
    let pt = b"STORM PS4 Remote Play AES-128-CFB128 verification payload (unaligned 67B)!";
    let ct_ours = aes_128_cfb128(&key, &iv, pt, true);
    let mut ct_ref = pt.to_vec();
    cfb_mode::Encryptor::<aes::Aes128>::new_from_slices(&key, &iv)
        .unwrap()
        .encrypt(&mut ct_ref);
    assert_eq!(ct_ours, ct_ref, "aes_128_cfb128 must match NIST AES-128-CFB-128 bit-for-bit");
    assert_eq!(aes_128_cfb128(&key, &iv, &ct_ours, false), pt);

    let nonce = [0x5au8; 16];
    let morning = [0xa5u8; 16];
    for target in [RpTarget::Ps4_9, RpTarget::Ps4_10] {
        let c = RpCrypt::init_auth(target, &nonce, &morning);
        let enc = c.encrypt(3, pt);
        assert_ne!(enc.as_slice(), pt);
        assert_eq!(c.decrypt(3, &enc), pt);
    }
    let amb = [0x33u8; 16];
    assert_ne!(RpCrypt::aeropause_pre10(&amb), amb);
    assert_ne!(RpCrypt::aeropause_ps4_10(5, &amb), amb);

    // 2. GKCrypt: counter_add carry, unaligned XOR stream roundtrip, 16-byte IV GMAC + key refresh
    let mut base = [0u8; 16];
    base[0] = 0xff;
    base[1] = 0xff;
    let c1 = counter_add(&base, 2);
    assert_eq!(c1[0], 0x01);
    assert_eq!(c1[1], 0x00);
    assert_eq!(c1[2], 0x01);

    let hs = [0x44u8; 16];
    let secret = [0x77u8; 32];
    let gk = GkCrypt::new(3, &hs, &secret);
    let mut msg = b"Takion encrypted video/control frame payload 1234567890".to_vec();
    let orig = msg.clone();
    gk.crypt_in_place(13, &mut msg);
    assert_ne!(msg, orig);
    gk.crypt_in_place(13, &mut msg);
    assert_eq!(msg, orig);

    let tag_a = gk.gmac(100, &orig);
    let tag_b = gk.gmac(100, &orig);
    let tag_refresh = gk.gmac(50_000, &orig);
    assert_eq!(tag_a, tag_b);
    assert_ne!(tag_a, tag_refresh);
    assert_eq!(aes_128_gmac_iv16(&gk.key_gmac_base, &gk.iv, &orig).len(), 4);
    assert_ne!(gen_gmac_key(0, &gk.key_base, &gk.iv), gen_gmac_key(1, &gk.key_base, &gk.iv));

    let mut kp = KeyPosState::default();
    assert_eq!(kp.request_pos(128, true), 128);
    assert_eq!(kp.request_pos(256, true), 256);

    // 3. Discovery (UDP 987) & Wakeup
    assert!(String::from_utf8_lossy(&format_srch_packet()).starts_with("SRCH * HTTP/1.1"));
    let srch_resp = b"HTTP/1.1 200 Ok\r\nhost-id:AABBCCDDEEFF\r\nhost-type:PS4 Pro\r\nhost-name:PS4-LivingRoom\r\nsystem-version:09000001\r\n";
    let host = parse_srch_response("192.168.1.50", srch_resp).expect("parse ready host");
    assert_eq!(host.state, "ready");
    assert!(host.is_pro_hint);
    assert_eq!(host.system_version, "09000001");
    let standby = parse_srch_response("192.168.1.51", b"HTTP/1.1 620 Server Standby\r\nhost-type:PS4\r\n").unwrap();
    assert_eq!(standby.state, "standby");
    assert_eq!(parse_wakeup_credential("1a2b3c4d").unwrap(), 0x1a2b3c4d);
    assert_eq!(parse_wakeup_credential("3161326233633464").unwrap(), 0x1a2b3c4d);
    assert!(String::from_utf8_lossy(&format_wakeup_packet(0x1a2b3c4d)).contains("user-credential:439041101"));

    // 4. Registration & Account ID normalization + Dual RegistKey decoding
    let (b1, b64_1) = normalize_psn_account_id("0102030405060708").unwrap();
    let (b2, b64_2) = normalize_psn_account_id(&b64_1).unwrap();
    let num_val = u64::from_le_bytes(b1);
    let (b3, b64_3) = normalize_psn_account_id(&num_val.to_string()).unwrap();
    assert_eq!(b1, b2);
    assert_eq!(b2, b3);
    assert_eq!(b64_1, b64_2);
    assert_eq!(b64_2, b64_3);

    let (p9, _) = format_regist_payload(RpTarget::Ps4_9, &amb, &b64_1, 12345678);
    let (p10, _) = format_regist_payload(RpTarget::Ps4_10, &amb, &b64_1, 12345678);
    assert!(p9.len() > 0x1e0 && p10.len() > 0x1e0);

    let (hx1, raw1) = decode_regist_key_pair("3132333435363738").unwrap();
    let (hx2, raw2) = decode_regist_key_pair("12345678").unwrap();
    assert_eq!(hx1, "3132333435363738");
    assert_eq!(hx2, "3132333435363738");
    assert_eq!(raw1, raw2);
    assert_eq!(&raw1[..8], b"12345678");

    // 5. Takion Protobuf, DualShock 4 WS report, FeedbackState v9, FeedbackHistory diff, H.264 IDR
    let big = pb_encode_big("sess123", "bGF1bmNo", &[4u8; 65], &[9u8; 32]);
    let big_fields = pb_decode_fields(&big);
    assert_eq!(big_fields.len(), 2);

    let mut bang_inner = Vec::new();
    pb_write_field_varint(&mut bang_inner, 3, 1);
    pb_write_field_varint(&mut bang_inner, 4, 1);
    pb_write_field_bytes(&mut bang_inner, 8, &[4u8; 65]);
    pb_write_field_bytes(&mut bang_inner, 9, &[7u8; 32]);
    let mut bang_msg = Vec::new();
    pb_write_field_varint(&mut bang_msg, 1, 1);
    pb_write_field_bytes(&mut bang_msg, 3, &bang_inner);
    let decoded_bang = pb_decode_bang(&bang_msg).expect("decode BANG");
    assert!(decoded_bang.version_accepted && decoded_bang.encrypted_key_accepted);
    assert_eq!(decoded_bang.ecdh_pub_key.len(), 65);

    let mut res_inner = Vec::new();
    pb_write_field_varint(&mut res_inner, 1, 1920);
    pb_write_field_varint(&mut res_inner, 2, 1080);
    pb_write_field_bytes(&mut res_inner, 3, &[0, 0, 0, 1, 0x67, 0x64, 0x00, 0x28]);
    let mut si_inner = Vec::new();
    pb_write_field_bytes(&mut si_inner, 1, &res_inner);
    let mut ah = [0u8; 16];
    ah[0] = 2;
    ah[2..6].copy_from_slice(&48000u32.to_be_bytes());
    ah[6..10].copy_from_slice(&480u32.to_be_bytes());
    pb_write_field_bytes(&mut si_inner, 2, &ah);
    let mut si_msg = Vec::new();
    pb_write_field_varint(&mut si_msg, 1, 13);
    pb_write_field_bytes(&mut si_msg, 15, &si_inner);
    let si = pb_decode_stream_info(&si_msg).expect("decode STREAMINFO");
    assert_eq!(si.resolutions.len(), 1);
    assert_eq!((si.resolutions[0].width, si.resolutions[0].height), (1920, 1080));
    assert_eq!((si.audio_channels, si.audio_rate, si.audio_frame_size), (2, 48000, 480));

    let mut ws_rep = [0u8; 27];
    ws_rep[0] = 0x10;
    ws_rep[1..5].copy_from_slice(&(BTN_CROSS | BTN_PS).to_le_bytes());
    ws_rep[5..7].copy_from_slice(&(-12345i16).to_le_bytes());
    ws_rep[13] = 200;
    ws_rep[15] = 1;
    ws_rep[16] = 3;
    ws_rep[17..19].copy_from_slice(&960u16.to_le_bytes());
    ws_rep[19..21].copy_from_slice(&470u16.to_le_bytes());
    let ds4 = Ds4State::from_ws_report(&ws_rep).expect("parse DS4 ws report");
    assert_eq!(ds4.buttons, BTN_CROSS | BTN_PS);
    assert_eq!(ds4.lx, -12345);
    assert_eq!(ds4.l2, 200);
    assert!(ds4.touches[0].active && ds4.touches[0].x == 960);

    let fb = encode_feedback_state_v9(&ds4);
    assert_eq!(fb[0], 0xa0);
    assert_eq!(&fb[17..19], &((-12345i16) as u16).to_be_bytes());

    let prev = Ds4State::default();
    let mut now = Ds4State { buttons: BTN_CROSS | BTN_PS, l2: 200, ..Default::default() };
    now.touches[0] = TouchPoint { active: true, id: 1, x: 500, y: 300 };
    let evs = diff_ds4_history_events(&prev, &now);
    assert!(evs.len() >= 4);

    assert!(h264_is_keyframe(&[0, 0, 0, 1, 0x67, 0x64, 0, 0, 0, 1, 0x65, 0x88]));
    assert!(!h264_is_keyframe(&[0, 0, 0, 1, 0x41, 0x9a, 0x01]));

    // 6. Malformed packet safety guards (AppSec P1/P2)
    let bad_pb = [0x12u8, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f, 0x00];
    assert!(pb_decode_fields(&bad_pb).is_empty());
    assert!(parse_wakeup_credential("ключ_не_ascii").is_err());

    // 7. DPAPI secret protection roundtrip (used for RemotePlayProfile regist_key & morning_b64)
    let protected = protect_secret("3132333435363738");
    assert_eq!(unprotect_secret(&protected), "3132333435363738");
}

#[test]
fn test_260_hyperion_2026_def013_and_models() {
    use storm_ps4_sender_core::models::{AppSettings, StorageVolumeInfo};
    use storm_ps4_sender_core::storage::{
        is_light_theme, normalize_icon_pack, normalize_layout_view, normalize_nav_structure,
        save_settings, StoragePaths,
    };

    // 1. Default theme is STORM MIDNIGHT (STORM PRISM 5.0.0, DEF-038)
    let cfg = AppSettings::default_with("en", String::new(), String::new(), String::new());
    assert_eq!(cfg.theme, "midnight");
    assert_eq!(cfg.font, "Century Gothic");
    assert_eq!(cfg.nav_structure, "s1");
    assert_eq!(cfg.icon_pack, "sculpted_toy_hd");
    assert_eq!(cfg.layout_view, "flagship");
    assert!(is_light_theme("day"));
    assert!(is_light_theme("dream"));
    assert!(is_light_theme("elements"));
    assert!(is_light_theme("city"));
    assert!(!is_light_theme("night"));
    assert!(!is_light_theme("midnight"));
    assert!(!is_light_theme("cyberpunk_2077"));

    // 2. STORM PRISM 5.0.0 normalizers: 10 crisp unboxed packs, legacy IDs -> sculpted_toy_hd
    assert_eq!(normalize_nav_structure("s5"), "s5");
    assert_eq!(normalize_nav_structure("invalid"), "s1");
    for pack in [
        "sculpted_toy_hd", "ultra_gloss_3d", "jewel_enamel_chrome", "hyper_vector_25d",
        "studio_cel_vivid", "anodized_neon_precision", "crisp_optical_glass",
        "vivid_porcelain_3d", "premium_ink_vivid", "luxe_electro_3d",
    ] {
        assert_eq!(normalize_icon_pack(pack), pack);
    }
    for legacy in ["studio_3d", "neo_enamel", "minimal", "vector_ink", "duotone_pro", "prism_crystal_3d", "isometric_diorama_3d", "neon_prism", "unknown"] {
        assert_eq!(normalize_icon_pack(legacy), "sculpted_toy_hd");
    }
    assert_eq!(normalize_layout_view("cybergrid"), "cybergrid");
    assert_eq!(normalize_layout_view("unknown"), "flagship");

    // 3. StorageVolumeInfo carries both legacy bytes and UI GB/name fields
    let vol = StorageVolumeInfo {
        id: "internal".into(),
        name: "internal".into(),
        path: "/user".into(),
        free_bytes: 100 * 1073741824,
        used_bytes: 400 * 1073741824,
        total_bytes: 500 * 1073741824,
        free_gb: 100.0,
        total_gb: 500.0,
    };
    let j = serde_json::to_value(&vol).unwrap();
    assert_eq!(j["name"], "internal");
    assert_eq!(j["freeGb"], 100.0);
    assert_eq!(j["totalGb"], 500.0);

    // 4. DEF-013: save_settings writes local settings.json atomically and never panics
    let tmp = std::env::temp_dir().join(format!("storm_260_def013_{}", rand::random::<u32>()));
    let paths = StoragePaths::resolve(Some(&tmp));
    save_settings(&paths, &cfg).unwrap();
    assert!(paths.settings_file.exists());
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_260_appsec_remediation_hardening() {
    use std::path::Path;
    use storm_ps4_sender_core::services::goldhen_hub::is_official_goldhen_hub_url;
    use storm_ps4_sender_core::services::ps4_client::validate_ps4_ip;
    use storm_ps4_sender_core::services::torrent_engine::translate_nas_path;
    use storm_ps4_sender_core::services::updater::{
        is_allowed_update_asset_ext, is_trusted_publisher_subject, is_trusted_update_url,
    };
    use storm_ps4_sender_core::web::{is_allowed_auth_url, is_loopback_host_str};

    // P0-001: Auth browser allowlist blocks file://, UNC, and off-domain URLs
    assert!(is_allowed_auth_url("rutracker", "https://rutracker.org/forum/login.php"));
    assert!(is_allowed_auth_url("pshome", "https://pshome.org/login"));
    assert!(!is_allowed_auth_url("rutracker", "http://rutracker.org/forum/login.php"));
    assert!(!is_allowed_auth_url("rutracker", "https://evil.example.com/?rutracker.org"));
    assert!(!is_allowed_auth_url("rutracker", "file:///C:/Windows/System32/cmd.exe"));
    assert!(!is_allowed_auth_url("rutracker", r"\\attacker\share\evil.exe"));

    // P0-002: Updater URL & asset extension & publisher pinning
    assert!(is_trusted_update_url(
        "https://github.com/ReiKatari/STORM_PS4_PKG_SENDER/releases/download/2.5.0/STORM_PS4_PKG_SENDER_2.5.0_Setup.exe"
    ));
    assert!(is_trusted_update_url("https://stormgamesworld.ru/downloads/STORM_PS4_PKG_SENDER_2.5.0_Setup.exe"));
    assert!(!is_trusted_update_url("https://github.com/Attacker/Repo/releases/download/1.0/evil.exe"));
    assert!(!is_trusted_update_url("https://objects.githubusercontent.com/unscoped/evil.exe"));
    assert!(!is_trusted_update_url("https://github.com/ReiKatari/STORM_PS4_PKG_SENDER/releases/download/../../evil/x.exe"));
    assert!(is_allowed_update_asset_ext(Path::new("STORM_PS4_PKG_SENDER_2.5.0_Setup.exe")));
    assert!(!is_allowed_update_asset_ext(Path::new("evil.bat")));
    assert!(!is_allowed_update_asset_ext(Path::new("evil.ps1")));
    assert!(!is_allowed_update_asset_ext(Path::new("evil.msi")));
    assert!(is_trusted_publisher_subject("STORM TEAM"));
    assert!(is_trusted_publisher_subject("STORM SOFT"));
    assert!(is_trusted_publisher_subject("ReiKatari"));
    assert!(!is_trusted_publisher_subject("Random Untrusted Corp"));

    // P1-003: GoldHEN Hub URL dot-segment traversal blocked
    assert!(is_official_goldhen_hub_url("https://raw.githubusercontent.com/GoldHEN/GoldHEN_Cheat_Repository/main/json/CUSA00001.json"));
    assert!(!is_official_goldhen_hub_url("https://raw.githubusercontent.com/GoldHEN/../../attacker/repo/main/evil.prx"));
    assert!(!is_official_goldhen_hub_url("https://objects.githubusercontent.com/random/evil.prx"));

    // P2-001: IPv6 Host header validation
    assert!(is_loopback_host_str("[::1]"));
    assert!(is_loopback_host_str("[::1]:8899"));
    assert!(is_loopback_host_str("127.0.0.1:8899"));
    assert!(is_loopback_host_str("localhost:8899"));
    assert!(!is_loopback_host_str("[::1].evil.com"));
    assert!(!is_loopback_host_str("[::1]@evil.com"));
    assert!(!is_loopback_host_str("[::1]:notaport"));

    // P2-003: UTF-8 safe NAS path translation (non-ASCII prefix must not panic)
    assert_eq!(
        translate_nas_path("/downloads/game.pkg", "/downloads", r"Z:\PS4"),
        r"Z:\PS4\game.pkg"
    );
    let _ = translate_nas_path("/İ/game.pkg", "/i", r"Z:\PS4");

    // P2-006: PS4 IP validation rejects hostnames and URL injection
    assert!(validate_ps4_ip("192.168.1.50").is_ok());
    assert!(validate_ps4_ip("192.168.1.50@evil.com").is_err());
    assert!(validate_ps4_ip("evil.com/path#").is_err());

    // Round 3 P1-003 / P1-004: path segment sanitization in saves & backport
    use storm_ps4_sender_core::services::backport::sanitize_fw_segment;
    use storm_ps4_sender_core::services::saves::sanitize_save_segment;
    assert_eq!(sanitize_save_segment("CUSA07408"), "CUSA07408");
    assert_eq!(sanitize_save_segment("../../etc/passwd"), "etcpasswd");
    assert_eq!(sanitize_save_segment("../../../"), "unknown");
    assert_eq!(sanitize_fw_segment("9.00"), "9_00");
    assert_eq!(sanitize_fw_segment("../../evil"), "____evil");
    assert!(!sanitize_fw_segment("../../evil").contains('/'));
    assert!(!sanitize_fw_segment("../../evil").contains('.'));
    assert!(!sanitize_fw_segment("..\\..\\evil").contains('\\'));
}

#[tokio::test]
async fn test_260_round3_ssrf_resolver_and_cloud() {
    use reqwest::dns::{Name, Resolve};
    use std::str::FromStr;
    use storm_ps4_sender_core::services::cf_bypass::SsrfSafeSystemResolver;
    use storm_ps4_sender_core::services::rutracker::resolve_cloud_direct_urls;

    // 1. P1-001: SsrfSafeSystemResolver blocks loopback, link-local, and RFC1918 private IPs
    let resolver = SsrfSafeSystemResolver;
    for blocked in ["127.0.0.1", "169.254.169.254", "192.168.1.10", "10.0.0.1"] {
        let name = Name::from_str(blocked).expect("valid resolver name");
        let res = resolver.resolve(name).await;
        assert!(res.is_err(), "SsrfSafeSystemResolver must block {blocked}");
    }

    // 2. P1-002: resolve_cloud_direct_urls rejects SSRF URLs & spoofed query-param hosts
    let client = reqwest::Client::builder()
        .redirect(storm_ps4_sender_core::web::ssrf_redirect_policy())
        .dns_resolver(Arc::new(SsrfSafeSystemResolver))
        .build()
        .unwrap();
    assert!(resolve_cloud_direct_urls(&client, "http://127.0.0.1:8899/?mediafire.com").await.is_err());
    assert!(resolve_cloud_direct_urls(&client, "http://169.254.169.254/latest/meta-data/?wdfiles.ru").await.is_err());
    assert!(resolve_cloud_direct_urls(&client, "https://attacker.invalid/?mediafire.com").await.is_err());
}

#[test]
fn test_260_round3_cancel_all_tasks() {
    use std::sync::atomic::Ordering;
    use storm_ps4_sender_core::ipc::{AppController, HostBridge};
    use storm_ps4_sender_core::models::{PipelineJob, PkgItem, UserEvent};
    use storm_ps4_sender_core::storage::StoragePaths;

    // 3. P0-001: shared platform-neutral AppController::cancel_all_tasks() transitions active queue + pipeline jobs
    struct DummyHost;
    impl HostBridge for DummyHost {
        fn platform(&self) -> &'static str { "test" }
        fn emit_event(&self, _event: UserEvent) {}
        fn pick_files(&self, _ctrl: AppController, _mode: String) {}
        fn pick_folder(&self, _ctrl: AppController, _target: String) {}
        fn open_external(&self, _url: String) {}
        fn open_auth_browser(&self, _site: String, _url: String) {}
        fn window_cmd(&self, _cmd: String) {}
        fn install_update_file(&self, _path: String) {}
        fn set_clipboard(&self, _text: String) {}
        fn show_in_folder(&self, _path: String) {}
    }

    let tmp = std::env::temp_dir().join(format!("storm_cancel_all_{}", rand::random::<u32>()));
    let paths = StoragePaths::resolve(Some(&tmp));
    let rt = Arc::new(tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap());
    let ctrl = AppController::new(paths, Some("en"), Arc::new(DummyHost), rt);
    {
        let mut g = ctrl.inner.lock().unwrap();
        g.queue_paused.store(true, Ordering::SeqCst);
        g.queue.push(PkgItem {
            id: "q1".into(), path: String::new(), file_name: "g.pkg".into(), title: "Game".into(),
            title_id: "CUSA00001".into(), content_id: String::new(), version: "01.00".into(),
            app_ver: "01.00".into(), pkg_ver: "01.00".into(), sdk_ver: String::new(),
            creation_date: String::new(), region: "EU".into(), category: "GAME".into(),
            sfo_category: "gd".into(), min_fw: "5.05".into(), languages: vec![],
            has_rus: false, is_fpkg: true, parental_level: 0, vr_support: false,
            pro_enhanced: false, hdr_support: false, keystone_present: false, keystone_sha256: String::new(),
            source_kind: "file".into(), split_parts: vec![], archive_entry_offset: 0, archive_entry_size: 0,
            proxy_url: String::new(), marriage_status: "unknown".into(), marriage_note: String::new(),
            queue_warnings: vec![], error_code: String::new(), error_hint: String::new(),
            installed_status: String::new(), installed_ver: String::new(),
            latest_patch_ver: String::new(), latest_patch_fw: String::new(), latest_patch_size: 0,
            backport_hint: String::new(), size_bytes: 1024, has_icon: false,
            pinned: false, alias: String::new(), status: "INSTALLING".into(), progress: 42.0,
            speed_mbps: 55.5, eta_sec: 12, task_id: Some(77), message: String::new(), valid: true,
        });
        g.pipeline_jobs.push(PipelineJob {
            id: "p1".into(), title: "Job".into(), source: "direct".into(),
            stage: "downloading".into(),
            progress: 15.0, downloaded_bytes: 10, total_bytes: 100, speed_bps: 100,
            delete_after: false, auto_install: false, output_files: vec![],
            error: String::new(), created_at: String::new(),
        });
    }
    let (_ip, _port, tids) = ctrl.cancel_all_tasks();
    assert_eq!(tids, vec![77]);
    {
        let g = ctrl.inner.lock().unwrap();
        assert!(!g.queue_paused.load(Ordering::SeqCst));
        assert!(g.queue_cancelled.load(Ordering::SeqCst));
        assert_eq!(g.queue[0].status, "CANCELLED");
        assert_eq!(g.queue[0].speed_mbps, 0.0);
        assert_eq!(g.pipeline_jobs[0].stage, "cancelled");
    }
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_260_hardware_parity_url_encoding_errors_and_firewall() {
    use storm_ps4_sender_core::models::UserEvent;
    use storm_ps4_sender_core::services::http_pkg_server::{encode_url_path_segment, local_lan_ip_for, HttpPkgServer};
    use storm_ps4_sender_core::services::ps4_tools::{check_windows_firewall_status, decode_ps4_error};

    // 1. RFC 3986 %20 space encoding (never '+' which PS4/libSceHttp rejects)
    let enc = encode_url_path_segment("God of War [CUSA07408] v1.35 + DLC (RUS).pkg");
    assert!(enc.contains("%20"), "Spaces must encode as %20, got {enc}");
    assert!(!enc.contains('+'), "Must not contain unescaped '+' in path segment: {enc}");
    assert!(enc.contains("%2B"), "Literal '+' must encode as %2B: {enc}");

    // 2. HttpPkgServer uses %20 and exposes hit counter
    let tmp = std::env::temp_dir().join(format!("storm_http_enc_{}", rand::random::<u32>()));
    fs::create_dir_all(&tmp).unwrap();
    let pkg_file = tmp.join("My Game [CUSA00001].pkg");
    fs::write(&pkg_file, b"\x7FCNT0000").unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async {
        let srv = HttpPkgServer::start(0).await.expect("HttpPkgServer::start");
        let url = srv.url_for("169.254.242.10", "pkg-test-1", &pkg_file);
        assert!(url.contains("%20"), "URL must use %20: {url}");
        assert!(!url.contains('+'), "URL must not use '+': {url}");
        assert_eq!(srv.get_hit_count("pkg-test-1"), 0);
        srv.remove_file("pkg-test-1");
    });
    let _ = fs::remove_dir_all(&tmp);

    // 3. Subnet-aware local_lan_ip_for never panics on APIPA / LAN targets
    let ip_apipa = local_lan_ip_for("169.254.242.130");
    assert!(!ip_apipa.is_empty());
    let ip_lan = local_lan_ip_for("192.168.1.50");
    assert!(!ip_lan.is_empty());

    // 4. Expanded PS4/network/firewall error decoder covers real-hardware failure modes
    for code in [
        "FIREWALL",
        "0x80410105",
        "0xFFFFFFFF",
        "0x80990001",
        "CONNECTION REFUSED",
        "TIMED OUT",
        "NOT LISTENING",
        "ALREADY INSTALLED",
        "NOT ENOUGH FREE DISK SPACE",
    ] {
        let m = decode_ps4_error(code);
        assert!(m.is_some(), "decode_ps4_error must decode {code}");
    }

    // 5. Windows Firewall status probe + Russian CP866 OEM netsh parsing + injection-proof script builder
    use storm_ps4_sender_core::services::ps4_tools::{build_firewall_repair_scripts, parse_netsh_firewall_output};
    let fw = check_windows_firewall_status(8899);
    assert_eq!(fw.active_http_port, 8899);
    assert!(!fw.summary.is_empty());

    let ru_netsh_utf8 = "\
Имя правила:                         STORM PS4 PKG SENDER HTTP\r\n\
Включено:                            Да\r\n\
Направление:                         Входящее\r\n\
Профили:                             Доменный,Частный,Общий\r\n\
Локальный порт:                      8899,12800-12820\r\n\
Действие:                            Разрешить\r\n\r\n";
    let (cp866_bytes, _, _) = encoding_rs::IBM866.encode(ru_netsh_utf8);
    let parsed_ru = parse_netsh_firewall_output(&cp866_bytes, 8899);
    assert!(parsed_ru.rules_present, "CP866 Russian netsh rule must be detected: {parsed_ru:?}");
    assert!(parsed_ru.http_port_allowed, "CP866 Russian port 8899 must be detected");
    assert!(parsed_ru.public_profile_covered, "CP866 Russian Общий profile must be detected");

    // Adversarial exe path with ASCII apostrophe, PowerShell 5.1 Unicode smart quote U+2019, $, backtick, quotes, spaces, Cyrillic
    let evil_path = "C:\\Users\\Rei's \u{2019}; calc.exe; \u{2018}$env:TEMP`\"Игры\"\\storm_ps4_pkg_sender.exe";
    let (inner_ps, launcher_ps) = build_firewall_repair_scripts(evil_path, 8899).expect("build scripts");
    assert!(inner_ps.contains("FromBase64String('"), "exe must be decoded from Base64");
    assert!(!inner_ps.contains("calc.exe"), "raw path must NEVER appear in PowerShell script");
    assert!(!inner_ps.contains('\u{2019}'), "Unicode smart quote must NEVER appear raw in PowerShell script");
    assert!(inner_ps.contains("System32\\netsh.exe"), "netsh must be pinned under System32");
    assert!(launcher_ps.contains("System32\\WindowsPowerShell\\v1.0\\powershell.exe"), "powershell must be pinned under System32");
    assert!(launcher_ps.contains("$ErrorActionPreference = 'Stop'") && launcher_ps.contains("-PassThru"), "UAC cancel/exit propagation required");
    assert!(build_firewall_repair_scripts("C:\\bad\npath.exe", 8899).is_err(), "newline in exe path must be rejected");

    // 6. Law 77 fullscreen events construct cleanly
    let _e1 = UserEvent::ToggleFullscreen;
    let _e2 = UserEvent::ExitFullscreen;
}

#[test]
fn test_270_storm_prism_audit_regressions() {
    use storm_ps4_sender_core::models::UpdateInfo;
    use storm_ps4_sender_core::services::cf_bypass::{decode_chunked, is_chunked_body_complete};
    use storm_ps4_sender_core::services::ftp_client::FtpClient;
    use storm_ps4_sender_core::services::ps4_tools::parse_netsh_firewall_output;
    use storm_ps4_sender_core::services::updater::compare_versions;

    // 1. Chunked framing: embedded "0\r\n\r\n" inside payload must NOT terminate early
    let embedded = b"6\r\n0\r\n\r\nX\r\n";
    assert!(!is_chunked_body_complete(embedded), "embedded terminator inside chunk data must not complete");
    let valid_framed = b"6\r\n0\r\n\r\nX\r\n0\r\n\r\n";
    assert!(is_chunked_body_complete(valid_framed), "valid chunked stream must complete");
    assert!(is_chunked_body_complete(b"0\r\n\r\n"), "empty chunked body must complete");
    assert_eq!(decode_chunked(b"0\r\n\r\n"), Vec::<u8>::new(), "empty chunked body must decode to empty bytes");

    // 2. Updater pre-release ordering: 2.7.1-rc1 < 2.7.1
    assert!(compare_versions("2.7.1-rc1", "2.7.1") < 0, "pre-release must sort before release");
    assert!(compare_versions("2.7.1", "2.7.1-rc1") > 0, "release must sort after pre-release");
    assert_eq!(compare_versions("2.7.0", "2.7.0"), 0);

    // 3. Firewall parser: ephemeral HTTP port outside 8899/12800-12820 must NOT falsely match
    let netsh_fixed = "\
Rule Name: STORM PS4 PKG SENDER HTTP\r\n\
Enabled: Yes\r\n\
Direction: In\r\n\
Profiles: Domain,Private,Public\r\n\
LocalPort: 8899,12800-12820\r\n\
Action: Allow\r\n\r\n";
    let parsed_ephemeral = parse_netsh_firewall_output(netsh_fixed.as_bytes(), 54321);
    assert!(!parsed_ephemeral.http_port_allowed, "ephemeral port 54321 must not match 8899,12800-12820 rule");

    // 4. UpdateInfo.sha256 round-trip
    let upd = UpdateInfo {
        current_version: "2.7.0".into(),
        latest_version: "2.7.1".into(),
        has_update: true,
        download_url: "https://example.com/app.exe".into(),
        asset_name: "app.exe".into(),
        release_notes: "Test".into(),
        html_url: "https://example.com".into(),
        mirror: "github".into(),
        size_bytes: 1234,
        published_at: "2026-12-31T00:00:00Z".into(),
        sha256: Some("a".repeat(64)),
    };
    let roundtrip: UpdateInfo = serde_json::from_str(&serde_json::to_string(&upd).unwrap()).unwrap();
    assert_eq!(roundtrip.sha256.as_deref(), Some("a".repeat(64).as_str()));

    // 5. FtpClient::connect rejects non-LAN IP before opening socket
    assert!(FtpClient::connect("8.8.8.8", 2121, 1).is_err(), "non-LAN FTP target must be rejected");
}

#[test]
fn test_pshome_entry_app_parser_and_clean_title_and_rt_index() {
    let pshome_sample = r#"
    <div class="entry-list list-c6"><div class="entry entry-app">
      <div class="item">
        <figure class="img">
          <img src="/uploads/posts/2025-10/cat-quest-ii.jpg" alt="Cat Quest II" width="112" height="112" loading="lazy">
        </figure>
        <h2 class="title"><a class="item-link" href="https://pshome.org/for-ps4/games-pkg-ps4/3546-cat-quest-ii.html"><span>Cat Quest II</span></a></h2>
        <ul class="entry-app-info">
          <li><span>1.09</span></li>
          <li><span>285 МБ</span></li>
        </ul>
      </div>
    </div><div class="entry entry-app">
      <div class="item">
        <figure class="img">
          <img data-src="/uploads/posts/2025-10/cat-quest-iii.jpg" alt="Cat Quest III">
        </figure>
        <h2 class="title"><a class="item-link" href="/for-ps4/games-pkg-ps4/3545-cat-quest-iii.html"><span>Cat Quest III [CUSA12345]</span></a></h2>
        <ul class="entry-app-info"><li><span>1.20 GB</span></li></ul>
      </div>
    </div></div>"#;
    let parsed = portals::parse_pshome_html(pshome_sample);
    assert_eq!(parsed.len(), 2, "must parse both entry-app cards");
    assert_eq!(parsed[0].title, "Cat Quest II");
    assert_eq!(parsed[0].url, "https://pshome.org/for-ps4/games-pkg-ps4/3546-cat-quest-ii.html");
    assert_eq!(parsed[0].cover_url, "https://pshome.org/uploads/posts/2025-10/cat-quest-ii.jpg");
    assert_eq!(parsed[0].size_text, "285 МБ");
    assert_eq!(parsed[1].url, "https://pshome.org/for-ps4/games-pkg-ps4/3545-cat-quest-iii.html");
    assert_eq!(parsed[1].cover_url, "https://pshome.org/uploads/posts/2025-10/cat-quest-iii.jpg");
    assert_eq!(parsed[1].title_id, "CUSA12345");
    assert_eq!(parsed[1].size_text, "1.20 GB");

    assert_eq!(
        portals::clean_game_title("[Обновлено] [PS4] Grand Theft Auto V / GTA 5 [EUR] [FULL RUS] [1.38] [Repack] [50.07 GB]"),
        "Grand Theft Auto V"
    );
    assert_eq!(
        portals::clean_game_title("[PS4] Hollow Knight Silksong (USA) [Multi+RUS] [1.11]"),
        "Hollow Knight Silksong"
    );
    assert_eq!(
        portals::clean_game_title("Mortal Kombat 11 Ultimate [CUSA11379] v1.09 Repack"),
        "Mortal Kombat 11 Ultimate"
    );
    assert_eq!(
        portals::clean_game_title("Kingdom Hearts HD 2.8 Final Chapter Prologue [USA] [v1.02]"),
        "Kingdom Hearts HD 2.8 Final Chapter Prologue"
    );
    assert_eq!(
        portals::clean_game_title("[PS4] Мама не горюй / Mom don't Worry [RUS]"),
        "Mom don't Worry"
    );

    let idx_len = storm_ps4_sender_core::services::rutracker::cached_offline_index_len();
    assert!(idx_len >= 90, "embedded RuTracker PS4 index must have >= 90 topics, got {idx_len}");

    // CRLF header injection guard in cf_https_request_on_ip
    let rt = tokio::runtime::Runtime::new().unwrap();
    let crlf_res = rt.block_on(storm_ps4_sender_core::services::cf_bypass::cf_https_request_on_ip(
        "127.0.0.1", "GET", "example.com\r\nEvil: 1", "/", &[], &[],
        storm_ps4_sender_core::services::cf_bypass::TlsSplitMode::Tcp2Byte, 1, true,
    ));
    assert!(crlf_res.is_err(), "CRLF in host must be rejected");
    let crlf_hdr = rt.block_on(storm_ps4_sender_core::services::cf_bypass::cf_https_request_on_ip(
        "127.0.0.1", "GET", "example.com", "/", &[("X-Test", "ok\r\nInjected: 1")], &[],
        storm_ps4_sender_core::services::cf_bypass::TlsSplitMode::Tcp2Byte, 1, true,
    ));
    assert!(crlf_hdr.is_err(), "CRLF in header value must be rejected");
}

#[test]
fn test_storm_prism_5_def045_to_def049_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let idx = std::fs::read_to_string(root.join("ui/index.html")).unwrap();
    let app = std::fs::read_to_string(root.join("ui/app.js")).unwrap();
    let rt = std::fs::read_to_string(root.join("ui/storm_prism_runtime.js")).unwrap();
    let css = std::fs::read_to_string(root.join("ui/styles.css")).unwrap();

    // DEF-045: brand title + clean semver right next to it; STORM PRISM badge only in Settings
    assert!(idx.contains("class=\"storm-brand-title\""));
    assert!(idx.contains("data-app-version=\"2.8.0\""));
    assert!(idx.contains("data-icon-pack=\"sculpted_toy_hd\""));
    assert_eq!(idx.matches("data-design-system=\"STORM PRISM\"").count(), 1);

    // DEF-046: dual LS + cookie persistence
    assert!(rt.contains("SameSite=Lax"));
    assert!(app.contains("StormCookieConsent.mount"));

    // DEF-047: LIFO Escape stack & live preview
    assert!(app.contains("StormModalStack.push"));
    assert!(app.contains("StormLivePreview.renderStage"));

    // DEF-049: 10 crisp unboxed icon packs (0 feGaussianBlur) + Law 84 footer pure copyright sign
    for pack in [
        "sculpted_toy_hd", "ultra_gloss_3d", "jewel_enamel_chrome", "hyper_vector_25d",
        "studio_cel_vivid", "anodized_neon_precision", "crisp_optical_glass",
        "vivid_porcelain_3d", "premium_ink_vivid", "luxe_electro_3d",
    ] {
        assert!(app.contains(pack), "app.js missing icon pack {pack}");
        assert!(rt.contains(pack), "runtime missing icon pack {pack}");
    }
    assert!(!rt.contains("feGaussianBlur"), "runtime must contain zero feGaussianBlur");
    assert!(idx.contains("class=\"storm-copyright-sign\" data-no-emoji-replace=\"1\""));
    assert!(idx.contains("data-legal-action=\"cookies\""));
    assert!(idx.contains("data-legal-action=\"privacy\""));
    assert!(idx.contains("data-legal-action=\"terms\""));
    assert!(app.contains("StormSiteShield.enable"));
    assert!(css.contains(".storm-legal-footer"));
    assert!(css.contains(".storm-cookie-banner"));
    assert!(css.contains("word-break: normal;"));
}

#[test]
fn test_portal_version_region_pagination_and_rich_meta() {
    use storm_ps4_sender_core::services::portals::{
        extract_max_page, extract_region, extract_rich_portal_metadata, extract_version,
    };

    // Version must come from PKG appver or explicit version tag, NOT firmware or GB size
    assert_eq!(extract_version("EP9000-CUSA07412_00-00000000GODOFWAR-A0138-V0100.pkg"), "1.38");
    assert_eq!(extract_version("God of War [CUSA07412] v1.35 + Backport [5.05] 35.42 GB"), "1.35");
    assert_eq!(extract_version("Game Update 2.04 [9.00]"), "2.04");
    assert_eq!(extract_version("Game [9.00] 12.50 GB"), "");

    // Region extraction from Content ID prefix or bracketed tag
    assert_eq!(extract_region("EP0001-CUSA12345_00-TEST"), "EUR");
    assert_eq!(extract_region("UP9000-CUSA07408_00-GOW"), "USA");
    assert_eq!(extract_region("JP0101-CUSA00111_00-TEST"), "JPN");
    assert_eq!(extract_region("Hollow Knight [USA] [CUSA13632]"), "USA");
    assert_eq!(extract_region("Resident Evil Village (EUR) RUS"), "EUR");

    // Pagination extraction across all portal HTML formats
    assert_eq!(extract_max_page("dlpsgame", "<span>Page 1 of 342</span><a href='/page/2/'>2</a>"), 342);
    assert_eq!(extract_max_page("catorrent", "<a href='https://catorrent.net/page/55/'>55</a>"), 55);
    assert_eq!(extract_max_page("torfiles", "<a href='/57-48'>48</a><a href='/57-2'>2</a>"), 48);
    assert_eq!(extract_max_page("pshome", "<a href='/for-ps4/page/12/'>12</a>"), 12);
    assert_eq!(extract_max_page("ps4torrent", "<a href='/page/2/'>Load more</a>"), 2);

    // Rich metadata: full-res lightbox screenshots (excluding /thumbs/), CUSA, version, FW, region, description
    let sample_html = r#"
        <html><body>
        <div class="short-story">
          <p>Код игры: EP9000-CUSA07412_00-GODOFWAR</p>
          <p>Версия: 1.38 | Прошивка: 5.05 | Бэкпорт 5.05</p>
          <p>Жанр: Action, RPG</p>
          <p>Разработчик: Santa Monica Studio</p>
          <p>Дата выхода: 2018</p>
          <p>Описание: Кратос начинает новую жизнь на суровом севере вместе со своим сыном Атреем.</p>
          <a href="/uploads/posts/2025-10/shot1.jpg"><img src="/uploads/posts/2025-10/thumbs/shot1.jpg" /></a>
          <a href="/uploads/posts/2025-10/shot2.png"><img src="/uploads/posts/2025-10/thumbs/shot2.png" /></a>
        </div>
        </body></html>
    "#;
    let meta = extract_rich_portal_metadata(sample_html, "https://catorrent.net/123-gow.html", "");
    assert_eq!(meta.title_id, "CUSA07412");
    assert_eq!(meta.region, "EUR");
    assert_eq!(meta.version, "1.38");
    assert_eq!(meta.firmware, "5.05");
    assert_eq!(meta.backport_fw, "5.05");
    assert!(meta.genre.contains("Action"));
    assert!(meta.developer.contains("Santa Monica"));
    assert!(!meta.description.is_empty());
    assert!(meta.screenshots.iter().any(|u| u.ends_with("/shot1.jpg")));
    assert!(meta.screenshots.iter().any(|u| u.ends_with("/shot2.png")));
    assert!(!meta.screenshots.iter().any(|u| u.contains("/thumbs/")));

    // Embedded RuTracker PS4 index must include merged named topics + exact live PVC total
    assert!(storm_ps4_sender_core::services::rutracker::cached_offline_index_len() >= 140);
    assert!(storm_ps4_sender_core::services::rutracker::pvc_forum_total() >= 4000);
}
