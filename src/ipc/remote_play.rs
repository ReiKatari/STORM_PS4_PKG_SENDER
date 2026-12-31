//! IPC handlers for standard PS4 / PS4 Pro Remote Play (discovery, wakeup, PIN pairing, streaming).
use serde_json::{json, Value};

use super::{str_arg, AppController, IpcResponse};
use crate::models::RemotePlayProfile;
use crate::services::remote_play::{ctrl::CtrlOutgoing, discovery, regist, rpcrypt::RpTarget};
use crate::storage;

impl AppController {
    pub(super) async fn handle_remote_play_cmd(&self, cmd: &str, payload: &Value) -> Option<IpcResponse> {
        let s = |k: &str| str_arg(payload, k);

        let resp = match cmd {
            "rp_discover" => {
                let timeout_ms = payload.get("timeoutMs").and_then(|v| v.as_u64()).unwrap_or(2000);
                let extra_ips: Vec<String> = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let mut ips: Vec<String> = g.settings.consoles.iter().map(|c| c.ip.clone()).collect();
                    for p in &g.settings.remote_play_profiles {
                        if !p.ip.is_empty() && !ips.contains(&p.ip) {
                            ips.push(p.ip.clone());
                        }
                    }
                    ips
                };
                match discovery::discover_ps4_hosts(&extra_ips, timeout_ms).await {
                    Ok(list) => IpcResponse::ok(json!(list)),
                    Err(e) => IpcResponse::err(e),
                }
            }

            "rp_wakeup" => {
                let ip_arg = s("ip");
                let pid = s("profileId");
                let (ip, reg_key) = {
                    let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let prof = g
                        .settings
                        .remote_play_profiles
                        .iter()
                        .find(|p| (!pid.is_empty() && p.id == pid) || (!ip_arg.is_empty() && p.ip == ip_arg))
                        .or_else(|| g.settings.remote_play_profiles.first());
                    let target_ip = if !ip_arg.trim().is_empty() {
                        ip_arg.trim().to_string()
                    } else {
                        prof.map(|p| p.ip.clone()).unwrap_or_else(|| self.active_ip(""))
                    };
                    let key = prof
                        .map(|p| storage::unprotect_secret(&p.regist_key))
                        .unwrap_or_default();
                    (target_ip, key)
                };
                if ip.is_empty() {
                    return Some(IpcResponse::err("PS4 IP address is required"));
                }
                match discovery::wakeup_ps4(&ip, &reg_key).await {
                    Ok(()) => {
                        self.log("INFO", &format!("Remote Play WAKEUP sent to {ip}"));
                        IpcResponse::ok(json!({ "sent": true, "ip": ip }))
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }

            "rp_pair" => {
                let ip = if s("ip").trim().is_empty() { self.active_ip("") } else { s("ip").trim().to_string() };
                let pin = s("pin");
                let account_id = s("accountId");
                let custom_name = s("name");
                let sys_ver = s("systemVersion");
                let host_type = s("hostType");
                let target_hint = if !sys_ver.is_empty() {
                    Some(RpTarget::from_system_version(&sys_ver))
                } else {
                    None
                };
                match regist::register_ps4(&ip, &pin, &account_id, target_hint).await {
                    Ok(reg) => {
                        let prof_id = if !reg.mac_hex.is_empty() {
                            format!("rp-{}", reg.mac_hex.to_ascii_lowercase())
                        } else {
                            format!("rp-{}", reg.ip.replace('.', "-"))
                        };
                        let name = if !custom_name.trim().is_empty() {
                            custom_name.trim().to_string()
                        } else {
                            reg.nickname.clone()
                        };
                        let is_pro = host_type.to_ascii_lowercase().contains("pro")
                            || name.to_ascii_lowercase().contains("pro");
                        let def_res = if is_pro { "1080p" } else { "720p" };
                        let def_br = if is_pro { 18000 } else { 12000 };
                        let now_str = chrono::Local::now().format("%d.%m.%Y %H:%M").to_string();

                        {
                            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                            g.settings.remote_play_profiles.retain(|p| p.id != prof_id && p.ip != reg.ip);
                            g.settings.remote_play_profiles.push(RemotePlayProfile {
                                id: prof_id.clone(),
                                name: name.clone(),
                                ip: reg.ip.clone(),
                                host_id: reg.mac_hex.clone(),
                                host_type: if host_type.is_empty() { "PS4".into() } else { host_type },
                                target_rp_version: reg.target_rp_version.clone(),
                                account_id_b64: reg.account_id_b64.clone(),
                                regist_key: storage::protect_secret(&reg.regist_key_hex),
                                morning_b64: storage::protect_secret(&reg.morning_b64),
                                resolution: def_res.into(),
                                fps: 60,
                                bitrate_kbps: def_br,
                                last_connected: now_str,
                                paired: true,
                            });
                            let _ = storage::save_settings(&g.paths, &g.settings);
                        }
                        self.log("INFO", &format!("Remote Play paired with {} ({})", name, reg.ip));
                        self.push_state();
                        IpcResponse::ok(json!({
                            "paired": true,
                            "profileId": prof_id,
                            "name": name,
                            "ip": reg.ip,
                            "targetRpVersion": reg.target_rp_version,
                        }))
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }

            "rp_connect" => {
                let pid = s("profileId");
                let ip_arg = s("ip");
                let res_arg = s("resolution");
                let fps_arg = payload.get("fps").and_then(|v| v.as_u64()).map(|v| v as u8);
                let br_arg = payload.get("bitrateKbps").and_then(|v| v.as_u64()).map(|v| v as u32);

                let (rp_mgr, resolved) = {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let idx = g
                        .settings
                        .remote_play_profiles
                        .iter()
                        .position(|p| (!pid.is_empty() && p.id == pid) || (!ip_arg.is_empty() && p.ip == ip_arg))
                        .or_else(|| if !g.settings.remote_play_profiles.is_empty() { Some(0) } else { None });
                    let out = idx.map(|i| {
                        let p = &mut g.settings.remote_play_profiles[i];
                        if !ip_arg.trim().is_empty() { p.ip = ip_arg.trim().to_string(); }
                        if !res_arg.trim().is_empty() { p.resolution = res_arg.trim().to_string(); }
                        if let Some(f) = fps_arg {
                            p.fps = match f {
                                0..=44 => 30,
                                45..=74 => 60,
                                75..=104 => 90,
                                105..=131 => 120,
                                _ => 144,
                            };
                        }
                        if let Some(b) = br_arg { p.bitrate_kbps = b.clamp(1500, 50000); }
                        p.last_connected = chrono::Local::now().format("%d.%m.%Y %H:%M").to_string();
                        let snap = (
                            p.ip.clone(),
                            p.name.clone(),
                            storage::unprotect_secret(&p.regist_key),
                            storage::unprotect_secret(&p.morning_b64),
                            p.target_rp_version.clone(),
                            p.resolution.clone(),
                            p.fps,
                            p.bitrate_kbps,
                        );
                        snap
                    });
                    if out.is_some() {
                        let _ = storage::save_settings(&g.paths, &g.settings);
                    }
                    (g.remote_play.clone(), out)
                };

                let Some((ip, name, reg_key, morning, rp_ver, res, fps, br)) = resolved else {
                    return Some(IpcResponse::err("Console is not paired yet. Click Pair (PIN) first."));
                };
                if reg_key.is_empty() || morning.is_empty() {
                    return Some(IpcResponse::err("Saved pairing keys are empty. Please pair again with PIN."));
                }
                match rp_mgr.connect_and_stream(ip.clone(), name.clone(), reg_key, morning, rp_ver, res, fps, br).await {
                    Ok(st) => {
                        self.log("INFO", &format!("Remote Play connected to {} ({}) [{} {} {}fps]", name, ip, st.server_type, st.resolution, st.fps));
                        self.push_state();
                        IpcResponse::ok(json!(st))
                    }
                    Err(e) => IpcResponse::err(e),
                }
            }

            "rp_disconnect" => {
                let rp = self.remote_play();
                rp.stop_session();
                self.log("INFO", "Remote Play disconnected");
                IpcResponse::ok(json!({ "disconnected": true }))
            }

            "rp_action" => {
                let rp = self.remote_play();
                let act = s("action");
                match act.as_str() {
                    "goHome" => rp.send_ctrl(CtrlOutgoing::GoHome),
                    "gotoBed" => rp.send_ctrl(CtrlOutgoing::GotoBed),
                    "requestIdr" => rp.request_idr(),
                    "loginPin" => rp.send_ctrl(CtrlOutgoing::LoginPin(s("pin"))),
                    "keyboardText" => rp.send_ctrl(CtrlOutgoing::KeyboardText(s("text"))),
                    "keyboardAccept" => rp.send_ctrl(CtrlOutgoing::KeyboardAccept),
                    "keyboardReject" => rp.send_ctrl(CtrlOutgoing::KeyboardReject),
                    _ => return Some(IpcResponse::err(format!("Unknown Remote Play action: {act}"))),
                }
                IpcResponse::ok(json!({ "ok": true }))
            }

            "rp_delete_profile" => {
                let pid = s("profileId");
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.settings.remote_play_profiles.retain(|p| p.id != pid);
                let _ = storage::save_settings(&g.paths, &g.settings);
                drop(g);
                self.push_state();
                IpcResponse::ok(json!({ "deleted": true }))
            }

            "rp_status" => {
                let st = self.remote_play().status();
                IpcResponse::ok(json!(st))
            }

            _ => return None,
        };
        Some(resp)
    }
}
