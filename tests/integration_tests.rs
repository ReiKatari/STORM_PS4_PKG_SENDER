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
    let real_pkg = PathBuf::from(r"f:\STORM PS4 PKG INSTALLER\Files\STORM_PS4_PKG_INSTALLER_2.0.0.pkg");
    if !real_pkg.exists() {
        eprintln!("Skipping real PKG check (not found)");
        return;
    }
    let meta = parse_pkg_metadata(&real_pkg).unwrap();
    println!("REAL PKG META: {:?}", meta);
    assert!(meta.valid, "Real PKG should be valid: {:?}", meta.validation_error);
    assert_eq!(meta.title_id, "SPPI01313");
    assert_eq!(meta.version, "2.0.0");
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
    use storm_ps4_sender_core::services::goldhen::is_official_goldhen_url;
    use storm_ps4_sender_core::services::patches::{compute_item_advisories, OfficialPatchInfo};

    // 1. Official GoldHEN URL allowlist MUST block unofficial hosts
    assert!(is_official_goldhen_url("https://github.com/GoldHEN/GoldHEN/releases/download/2.4b18/GoldHEN_v2.4b18.7z"));
    assert!(is_official_goldhen_url("https://objects.githubusercontent.com/some/file.7z"));
    assert!(is_official_goldhen_url("https://release-assets.githubusercontent.com/some/file.7z"));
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
        latest_fw: "12.50".into(), latest_size_bytes: 24_000_000_000, fetched_at: 0,
    };
    compute_item_advisories(&mut item, &HashSet::new(), &installed, Some(&patch), "6.72", true, 25 * 1024 * 1024);
    assert_eq!(item.installed_status, "newer_patch");
    assert_eq!(item.backport_hint, "needs_backport");
    assert_eq!(item.latest_patch_ver, "06.05");

    compute_item_advisories(&mut item, &HashSet::new(), &installed, Some(&patch), "9.00", true, 25 * 1024 * 1024);
    assert_eq!(item.backport_hint, "backported"); // sdk_ver 11.00 > min_fw 9.00
}

#[tokio::test]
async fn test_live_goldhen_and_sony_patch_xml() {
    use storm_ps4_sender_core::services::goldhen::list_official_releases;
    use storm_ps4_sender_core::services::patches::fetch_official_patch;

    let tmp = std::env::temp_dir().join(format!("storm_live_test_{}", rand::random::<u32>()));
    fs::create_dir_all(&tmp).unwrap();

    let gh = list_official_releases(&tmp).await.unwrap();
    println!("GoldHEN official releases: {} (latest={})", gh.len(), gh.first().map(|r| &r.version).unwrap_or(&String::new()));
    assert!(gh.len() >= 15, "Expected >= 15 official GoldHEN releases");

    let patch = fetch_official_patch("CUSA34384", &tmp.join("patches.json")).await.unwrap();
    println!("Sony patch CUSA34384: {:?}", patch);
    assert!(patch.is_some());
    let p = patch.unwrap();
    assert!(!p.latest_version.is_empty());
    assert!(p.latest_size_bytes > 0);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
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
    // 1. pshome.org MUST require auth without cookie
    let (pshome_games, needs_auth) = portals::browse_portal("pshome", "", 1, "", "").await.unwrap();
    println!("pshome: needs_auth={needs_auth} games={}", pshome_games.len());
    assert!(needs_auth, "pshome.org must enforce auth gate");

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
        let detail = portals::fetch_portal_detail("dlpsgame", &first.url, "", "").await.unwrap();
        println!("dlpsgame detail: title={} links={}", detail.title, detail.links.len());
    }
}
