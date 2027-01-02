use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const APP_NAME: &str = "STORM PS4 PKG SENDER";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "ReiKatari/STORM_PS4_PKG_SENDER";
pub const UDP_DISCOVERY_PORT: u16 = 12814;

/// Complete list of all known PS4 firmware versions from 1.76 through 14.05.
pub const ALL_PS4_FIRMWARES: &[&str] = &[
    "1.76",
    "3.55", "4.05", "4.55", "4.74",
    "5.00", "5.01", "5.03", "5.05", "5.07", "5.50", "5.53", "5.55", "5.56",
    "6.00", "6.02", "6.20", "6.50", "6.51", "6.70", "6.71", "6.72",
    "7.00", "7.01", "7.02", "7.50", "7.51", "7.55",
    "8.00", "8.01", "8.03", "8.50", "8.52",
    "9.00", "9.03", "9.04", "9.50", "9.51", "9.60",
    "10.00", "10.01", "10.50", "10.70", "10.71",
    "11.00", "11.02", "11.50", "11.52",
    "12.00", "12.02", "12.50", "12.52",
    "13.00", "13.02", "13.04", "13.50", "13.52",
    "14.00", "14.02", "14.04", "14.05",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageVolumeInfo {
    pub id: String,
    pub path: String,
    #[serde(default)]
    pub name: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
    #[serde(default)]
    pub free_gb: f64,
    #[serde(default)]
    pub total_gb: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsoleProfile {
    pub id: String,
    pub name: String,
    pub ip: String,
    #[serde(default = "default_storm_port")]
    pub storm_port: u16,
    #[serde(default = "default_rpi_port")]
    pub rpi_port: u16,
    #[serde(default = "default_pkgflow_port")]
    pub pkgflow_port: u16,
    #[serde(default = "default_ftp_port")]
    pub ftp_port: u16,
    #[serde(default = "default_payload_port")]
    pub payload_port: u16,
    #[serde(default)]
    pub custom_port: u16,
    #[serde(default)]
    pub preferred_transport: String, // "auto", "storm", "pkgflow", "rpi", "payload", "manual"
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub firmware: String,
    #[serde(default)]
    pub hen: String,
    #[serde(default)]
    pub last_seen: String,
    #[serde(default)]
    pub storage_free_gb: f64,
    #[serde(default)]
    pub storage_total_gb: f64,
    #[serde(default = "default_neg_one_i32")]
    pub cpu_temp_c: i32,
    #[serde(default = "default_neg_one_i32")]
    pub soc_temp_c: i32,
    #[serde(default)]
    pub default_volume: String,
    #[serde(default)]
    pub volumes: Vec<StorageVolumeInfo>,
    #[serde(default)]
    pub storm_active: bool,
    #[serde(default)]
    pub pkgflow_active: bool,
    #[serde(default)]
    pub rpi_active: bool,
    #[serde(default)]
    pub ftp_active: bool,
    #[serde(default)]
    pub payload_active: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemotePlayProfile {
    pub id: String,
    pub name: String,
    pub ip: String,
    #[serde(default)]
    pub host_id: String,
    #[serde(default)]
    pub host_type: String,
    #[serde(default)]
    pub target_rp_version: String,
    #[serde(default)]
    pub account_id_b64: String,
    #[serde(default)]
    pub regist_key: String,
    #[serde(default)]
    pub morning_b64: String,
    #[serde(default = "default_rp_res")]
    pub resolution: String,
    #[serde(default = "default_rp_fps")]
    pub fps: u8,
    #[serde(default = "default_rp_bitrate")]
    pub bitrate_kbps: u32,
    #[serde(default)]
    pub last_connected: String,
    #[serde(default)]
    pub paired: bool,
}

fn default_rp_res() -> String { "720p".to_string() }
fn default_rp_fps() -> u8 { 60 }
fn default_rp_bitrate() -> u32 { 12000 }

fn default_neg_one_i32() -> i32 { -1 }
fn default_fan_threshold() -> u8 { 70 }
fn default_scale_mode() -> String { "auto".to_string() }
fn default_post_queue() -> String { "none".to_string() }
fn default_source_kind() -> String { "file".to_string() }
fn default_marriage_status() -> String { "unknown".to_string() }

fn default_storm_port() -> u16 { 12813 }
fn default_rpi_port() -> u16 { 12800 }
fn default_pkgflow_port() -> u16 { 12801 }
fn default_ftp_port() -> u16 { 2121 }
fn default_payload_port() -> u16 { 9090 }
fn default_true() -> bool { true }
fn default_http_port() -> u16 { 8899 }
fn default_language() -> String { "auto".to_string() }
fn default_theme() -> String { "midnight".to_string() }
fn default_accent() -> String { "#8B5CF6".to_string() }
fn default_font() -> String { "Century Gothic".to_string() }
fn default_nav_structure() -> String { "s1".to_string() }
fn default_icon_pack() -> String { "sculpted_toy_hd".to_string() }
fn default_layout_view() -> String { "flagship".to_string() }
fn default_glass_blur() -> u8 { 18 }
fn deserialize_glass_blur<'de, D>(deserializer: D) -> std::result::Result<u8, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = f64::deserialize(deserializer)?;
    Ok(v.round().clamp(0.0, 28.0) as u8)
}
fn default_torrent_client_mode() -> String { "auto".to_string() }
fn default_storm_torrent_url() -> String { "http://127.0.0.1:18090".to_string() }
fn default_ui_scale() -> u32 { 100 }
fn default_rutracker_mirror() -> String { "https://rutracker.org".to_string() }
fn default_dl_conns() -> usize { 16 }
fn default_extract_profile() -> String { "turbo".to_string() }
fn default_stall_timeout() -> u64 { 20 }
fn default_backup_interval() -> u32 { 60 }
fn default_bp_max_mb() -> u64 { 25 }
fn default_one_u8() -> u8 { 1 }
fn default_update_mirror() -> String { "github".to_string() }
fn default_my_backport_fws() -> Vec<String> {
    vec!["5.05".into(), "6.72".into(), "7.55".into(), "9.00".into(), "11.00".into(), "12.02".into(), "12.52".into()]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default)]
    pub version: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_accent")]
    pub accent: String,
    #[serde(default = "default_font")]
    pub font: String,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: u32,
    #[serde(default = "default_scale_mode")]
    pub ui_scale_mode: String,
    #[serde(default = "default_nav_structure")]
    pub nav_structure: String, // "s1", "s2", "s3", "s4", "s5"
    #[serde(default = "default_icon_pack")]
    pub icon_pack: String, // 10 crisp unboxed STORM PRISM packs ("sculpted_toy_hd" default)
    #[serde(default = "default_layout_view")]
    pub layout_view: String, // "flagship", "compact", "minimal", "cybergrid"
    #[serde(default)]
    pub icon_only_nav: bool,
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default = "default_glass_blur", deserialize_with = "deserialize_glass_blur")]
    pub glass_blur: u8,
    #[serde(default = "default_true")]
    pub glass_enabled: bool,
    #[serde(default = "default_true")]
    pub dot_grid_enabled: bool,
    #[serde(default = "default_true")]
    pub ecosystem_sync: bool,
    #[serde(default)]
    pub window_x: Option<i32>,
    #[serde(default)]
    pub window_y: Option<i32>,
    #[serde(default)]
    pub window_w: u32,
    #[serde(default)]
    pub window_h: u32,
    #[serde(default)]
    pub window_maximized: bool,
    #[serde(default = "default_post_queue")]
    pub post_queue_action: String, // "none", "notify_tv", "ps4_rest", "pc_sleep"
    #[serde(default = "default_fan_threshold")]
    pub fan_threshold_c: u8,
    #[serde(default)]
    pub fpkgi_feed_urls: Vec<String>,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default)]
    pub my_firmware: String,
    #[serde(default)]
    pub active_console_id: String,
    #[serde(default)]
    pub consoles: Vec<ConsoleProfile>,
    #[serde(default = "default_http_port")]
    pub local_http_port: u16,
    #[serde(default)]
    pub manual_port: u16,
    #[serde(default = "default_ftp_port")]
    pub manual_ftp_port: u16,
    #[serde(default = "default_payload_port")]
    pub manual_payload_port: u16,
    #[serde(default = "default_stall_timeout")]
    pub stall_timeout_sec: u64,
    #[serde(default)]
    pub transport_mode: String, // "auto", "storm", "pkgflow", "rpi", "payload", "manual"
    #[serde(default)]
    pub overwrite_installed: bool,
    #[serde(default)]
    pub hide_pinned: bool,
    #[serde(default = "default_one_u8")]
    pub concurrent_installs: u8,
    #[serde(default)]
    pub sidebar_collapsed: bool,
    #[serde(default)]
    pub settings_modal_w: u32,
    #[serde(default)]
    pub settings_modal_h: u32,
    #[serde(default = "default_my_backport_fws")]
    pub my_backport_firmwares: Vec<String>,
    #[serde(default)]
    pub hidden_columns: Vec<String>,
    #[serde(default)]
    pub skipped_version: String,
    #[serde(default = "default_update_mirror")]
    pub update_mirror: String,
    #[serde(default)]
    pub download_dir: String,
    #[serde(default)]
    pub extract_dir: String,
    #[serde(default)]
    pub save_backup_dir: String,
    #[serde(default)]
    pub auto_delete_after_install: bool,
    #[serde(default = "default_true")]
    pub auto_extract_archives: bool,
    #[serde(default = "default_true")]
    pub auto_install_after_download: bool,
    #[serde(default = "default_true")]
    pub cleanup_backport_temp: bool,
    #[serde(default = "default_true")]
    pub auto_backport_small: bool,
    #[serde(default = "default_bp_max_mb")]
    pub auto_backport_max_mb: u64,
    #[serde(default = "default_true")]
    pub group_by_game: bool,
    #[serde(default)]
    pub tour_completed: bool,
    #[serde(default = "default_dl_conns")]
    pub http_connections: usize,
    #[serde(default = "default_extract_profile")]
    pub extract_profile: String,
    #[serde(default)]
    pub auto_backup_enabled: bool,
    #[serde(default = "default_backup_interval")]
    pub auto_backup_interval_min: u32,
    #[serde(default)]
    pub pinned_paths: Vec<String>,
    #[serde(default)]
    pub aliases: HashMap<String, String>,
    // RuTracker
    #[serde(default = "default_rutracker_mirror")]
    pub rutracker_mirror: String,
    #[serde(default)]
    pub rutracker_cookie: String,
    #[serde(default)]
    pub rutracker_cf_clearance: String,
    #[serde(default)]
    pub rutracker_user_agent: String,
    #[serde(default = "default_true")]
    pub rutracker_use_doh: bool,
    #[serde(default)]
    pub rutracker_proxy: String,
    // pshome.org auth session
    #[serde(default)]
    pub pshome_cookie: String,
    #[serde(default)]
    pub pshome_username: String,
    // dlpsgame.com mirror cookies (e.g. after WebView human check)
    #[serde(default)]
    pub dlps_cookie: String,
    // STORM TORRENT integration
    #[serde(default = "default_torrent_client_mode")]
    pub torrent_client_mode: String, // "auto", "storm_torrent", "builtin", "qbittorrent"
    #[serde(default = "default_storm_torrent_url")]
    pub storm_torrent_url: String,
    #[serde(default)]
    pub storm_torrent_pin: String,
    #[serde(default)]
    pub storm_torrent_user: String,
    #[serde(default)]
    pub storm_torrent_pass: String,
    #[serde(default = "default_true")]
    pub storm_torrent_auto_import: bool,
    // External qBittorrent / Torznab
    #[serde(default)]
    pub qbit_url: String,
    #[serde(default)]
    pub qbit_username: String,
    #[serde(default)]
    pub qbit_password: String,
    #[serde(default)]
    pub qbit_local_dir: String,
    #[serde(default)]
    pub qbit_remote_dir: String,
    #[serde(default)]
    pub torznab_url: String,
    #[serde(default)]
    pub torznab_api_key: String,
    // Standard PS4 / PS4 Pro Remote Play saved console pairings (keys DPAPI-protected)
    #[serde(default)]
    pub remote_play_profiles: Vec<RemotePlayProfile>,
}

impl AppSettings {
    pub fn default_with(lang: &str, download_dir: String, extract_dir: String, save_backup_dir: String) -> Self {
        Self {
            version: APP_VERSION.to_string(),
            language: lang.to_string(),
            theme: default_theme(),
            accent: default_accent(),
            font: default_font(),
            ui_scale: default_ui_scale(),
            ui_scale_mode: default_scale_mode(),
            nav_structure: default_nav_structure(),
            icon_pack: default_icon_pack(),
            layout_view: default_layout_view(),
            icon_only_nav: false,
            reduced_motion: false,
            glass_blur: default_glass_blur(),
            glass_enabled: true,
            dot_grid_enabled: true,
            ecosystem_sync: true,
            window_x: None,
            window_y: None,
            window_w: 1280,
            window_h: 800,
            window_maximized: false,
            post_queue_action: "none".to_string(),
            fan_threshold_c: 70,
            fpkgi_feed_urls: Vec::new(),
            close_to_tray: true,
            auto_check_updates: true,
            my_firmware: "9.00".to_string(),
            active_console_id: String::new(),
            consoles: Vec::new(),
            local_http_port: 8899,
            manual_port: 0,
            manual_ftp_port: 2121,
            manual_payload_port: 9090,
            stall_timeout_sec: 20,
            transport_mode: "auto".to_string(),
            overwrite_installed: false,
            hide_pinned: false,
            concurrent_installs: 1,
            sidebar_collapsed: false,
            settings_modal_w: 0,
            settings_modal_h: 0,
            my_backport_firmwares: default_my_backport_fws(),
            hidden_columns: Vec::new(),
            skipped_version: String::new(),
            update_mirror: default_update_mirror(),
            download_dir,
            extract_dir,
            save_backup_dir,
            auto_delete_after_install: false,
            auto_extract_archives: true,
            auto_install_after_download: true,
            cleanup_backport_temp: true,
            auto_backport_small: true,
            auto_backport_max_mb: 25,
            group_by_game: true,
            tour_completed: false,
            http_connections: 16,
            extract_profile: "turbo".to_string(),
            auto_backup_enabled: false,
            auto_backup_interval_min: 60,
            pinned_paths: Vec::new(),
            aliases: HashMap::new(),
            rutracker_mirror: "https://rutracker.org".to_string(),
            rutracker_cookie: String::new(),
            rutracker_cf_clearance: String::new(),
            rutracker_user_agent: String::new(),
            rutracker_use_doh: true,
            rutracker_proxy: String::new(),
            pshome_cookie: String::new(),
            pshome_username: String::new(),
            dlps_cookie: String::new(),
            torrent_client_mode: default_torrent_client_mode(),
            storm_torrent_url: default_storm_torrent_url(),
            storm_torrent_pin: String::new(),
            storm_torrent_user: String::new(),
            storm_torrent_pass: String::new(),
            storm_torrent_auto_import: true,
            qbit_url: "http://127.0.0.1:8080".to_string(),
            qbit_username: String::new(),
            qbit_password: String::new(),
            qbit_local_dir: String::new(),
            qbit_remote_dir: String::new(),
            torznab_url: String::new(),
            torznab_api_key: String::new(),
            remote_play_profiles: Vec::new(),
        }
    }

    pub fn active_console(&self) -> Option<&ConsoleProfile> {
        if !self.active_console_id.is_empty() {
            if let Some(c) = self.consoles.iter().find(|c| c.id == self.active_console_id) {
                return Some(c);
            }
        }
        self.consoles.first()
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self::default_with("auto", String::new(), String::new(), String::new())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledAppInfo {
    pub title_id: String,
    pub title: String,
    pub version: String,
    pub size_bytes: u64,
    pub storage: String,
    pub has_patch: bool,
    #[serde(default)]
    pub dlc_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PkgItem {
    pub id: String,
    pub path: String,
    pub file_name: String,
    pub title: String,
    pub title_id: String,
    pub content_id: String,
    pub version: String,
    #[serde(default)]
    pub app_ver: String,
    #[serde(default)]
    pub pkg_ver: String,
    #[serde(default)]
    pub sdk_ver: String,
    #[serde(default)]
    pub creation_date: String,
    pub region: String,
    pub category: String, // GAME, UPDATE, DLC, THEME
    #[serde(default)]
    pub sfo_category: String,
    pub min_fw: String,
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default)]
    pub has_rus: bool,
    #[serde(default)]
    pub is_fpkg: bool,
    #[serde(default)]
    pub parental_level: u32,
    #[serde(default)]
    pub vr_support: bool,
    #[serde(default)]
    pub pro_enhanced: bool,
    #[serde(default)]
    pub hdr_support: bool,
    #[serde(default)]
    pub keystone_present: bool,
    #[serde(default)]
    pub keystone_sha256: String,
    #[serde(default = "default_source_kind")]
    pub source_kind: String, // "file", "split", "zip_store", "proxy_url"
    #[serde(default)]
    pub split_parts: Vec<String>,
    #[serde(default)]
    pub archive_entry_offset: u64,
    #[serde(default)]
    pub archive_entry_size: u64,
    #[serde(default)]
    pub proxy_url: String,
    #[serde(default = "default_marriage_status")]
    pub marriage_status: String, // "ok", "mismatch", "unknown"
    #[serde(default)]
    pub marriage_note: String,
    #[serde(default)]
    pub queue_warnings: Vec<String>,
    #[serde(default)]
    pub error_code: String,
    #[serde(default)]
    pub error_hint: String,
    #[serde(default)]
    pub installed_status: String, // none, installed, same_version, older_patch, newer_patch, missing_base
    #[serde(default)]
    pub installed_ver: String,
    #[serde(default)]
    pub latest_patch_ver: String,
    #[serde(default)]
    pub latest_patch_fw: String,
    #[serde(default)]
    pub latest_patch_size: u64,
    #[serde(default)]
    pub backport_hint: String, // compatible, auto_backport, needs_backport, backported, unknown
    pub size_bytes: u64,
    pub has_icon: bool,
    pub pinned: bool,
    pub alias: String,
    pub status: String, // IDLE, QUEUED, BACKPORTING, INSTALLING, INSTALLED, ALREADY_INSTALLED, UNCONFIRMED, PAUSED, CANCELLED, ERROR
    pub progress: f32,
    pub speed_mbps: f64,
    pub eta_sec: u64,
    pub task_id: Option<i64>,
    pub message: String,
    pub valid: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipelineJob {
    pub id: String,
    pub title: String,
    pub source: String, // "rutracker", "catorrent", "ps4torrent", "torfiles", "pshome", "dlpsgame", "torrent", "direct"
    pub stage: String,  // "queued", "downloading", "extracting", "installing", "done", "error", "cancelled"
    pub progress: f32,
    pub speed_bps: u64,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub delete_after: bool,
    pub auto_install: bool,
    pub output_files: Vec<String>,
    pub error: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalGame {
    pub site: String,
    pub id: String,
    pub title: String,
    pub url: String,
    pub cover_url: String,
    pub size_text: String,
    pub firmware: String,
    pub title_id: String,
    pub region: String,
    #[serde(default)]
    pub version: String,
    pub has_rus: bool,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalBrowseResult {
    pub games: Vec<PortalGame>,
    pub page: u32,
    pub total_pages: u32,
    pub total_items: usize,
    pub per_page: usize,
    pub has_more: bool,
    pub needs_auth: bool,
    pub cached_total: usize,
    pub updated_at: i64,
    pub from_cache: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalLink {
    pub label: String,
    pub url: String,
    pub kind: String, // "torrent", "magnet", "cloud", "direct", "page", "pkg", "archive", "multipart"
    pub provider: String,
    pub group: String,
    #[serde(default)]
    pub part_role: String, // "base", "update", "dlc", "backport", "part", "bundle"
    #[serde(default)]
    pub part_index: u32,
    #[serde(default)]
    pub size_hint: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalDetail {
    pub site: String,
    pub title: String,
    pub url: String,
    pub cover_url: String,
    pub description: String,
    pub title_id: String,
    pub region: String,
    pub firmware: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub backport_fw: String,
    #[serde(default)]
    pub screenshots: Vec<String>,
    #[serde(default)]
    pub release_date: String,
    #[serde(default)]
    pub genre: String,
    #[serde(default)]
    pub developer: String,
    #[serde(default)]
    pub voice_lang: String,
    #[serde(default)]
    pub sub_lang: String,
    #[serde(default)]
    pub seeds: u32,
    #[serde(default)]
    pub topic_id: String,
    #[serde(default)]
    pub info_hash: String,
    pub languages: String,
    pub size_text: String,
    pub links: Vec<PortalLink>,
    pub needs_auth: bool,
    pub needs_browser_check: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub download_url: String,
    pub asset_name: String,
    pub release_notes: String,
    pub html_url: String,
    #[serde(default)]
    pub mirror: String,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone)]
pub enum UserEvent {
    PushState(Box<Value>),
    Toast { kind: String, text: String },
    TaskbarProgress { done: u64, total: u64, tip: String },
    UpdateCheckDone(UpdateInfo),
    UpdateDownloadProgress { downloaded: u64, total: u64, percent: f32, status: String },
    OpenAuthBrowser { site: String, url: String },
    KlogLine(Box<Value>),
    BackportProgress { percent: u8, stage: String },
    GoldHenUpdated,
    CatalogSynced { site: String, added: usize, total: usize, updated_at: i64 },
    OpenKofiGoldHen { tag: String, url: String },
    WindowCmd(String),
    EvalJs(String),
    ToggleMaximizeWindow,
    ToggleFullscreen,
    ExitFullscreen,
    SyncSnapMaxRect { x: i32, y: i32, w: i32, h: i32, visible: bool },
    TrayOpen,
    TrayCheckUpdates,
    TrayExit,
    ExternalArg(String),
}
