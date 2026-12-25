pub mod archive;
pub mod embedded_fonts;
pub mod ipc;
pub mod models;
pub mod services;
pub mod storage;
pub mod web;

#[cfg(target_os = "windows")]
pub mod taskbar;
#[cfg(target_os = "windows")]
pub mod tray;
#[cfg(target_os = "android")]
pub mod android;
