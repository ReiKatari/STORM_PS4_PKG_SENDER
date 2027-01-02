//! Standard PS4 / PS4 Pro Remote Play Engine (LAN Discovery, PIN Pairing, Session/Ctrl, Takion v9).
pub mod ctrl;
pub mod discovery;
pub mod gkcrypt;
pub mod regist;
pub mod rpcrypt;
pub mod rpcrypt_tables;
pub mod takion;

use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::{broadcast, mpsc};

use ctrl::CtrlOutgoing;
use rpcrypt::RpTarget;
use takion::{Ds4State, StreamVideoProfile, TakionCommand};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemotePlayStatus {
    pub state: String, // "idle", "connecting", "streaming", "error"
    pub ip: String,
    pub host_name: String,
    pub server_type: String,
    pub resolution: String,
    #[serde(default)]
    pub target_resolution: String,
    #[serde(default)]
    pub native_width: u32,
    #[serde(default)]
    pub native_height: u32,
    #[serde(default)]
    pub upscaled: bool,
    pub fps: u32,
    #[serde(default)]
    pub target_fps: u32,
    pub bitrate_kbps: u32,
    pub last_error: String,
}

impl Default for RemotePlayStatus {
    fn default() -> Self {
        Self {
            state: "idle".into(),
            ip: String::new(),
            host_name: String::new(),
            server_type: String::new(),
            resolution: "720p".into(),
            target_resolution: "720p".into(),
            native_width: 1280,
            native_height: 720,
            upscaled: false,
            fps: 60,
            target_fps: 60,
            bitrate_kbps: 12000,
            last_error: String::new(),
        }
    }
}

struct ActiveSession {
    stop: Arc<AtomicBool>,
    ctrl_tx: mpsc::UnboundedSender<CtrlOutgoing>,
    takion_tx: mpsc::UnboundedSender<TakionCommand>,
    ds4_state: Arc<Mutex<Ds4State>>,
    input_notify: Arc<tokio::sync::Notify>,
}

pub struct RemotePlayManager {
    ws_tx: broadcast::Sender<Arc<Vec<u8>>>,
    active: Mutex<Option<ActiveSession>>,
    status: Arc<Mutex<RemotePlayStatus>>,
    cached_video_header: Arc<Mutex<Option<(u32, u32, Vec<u8>)>>>,
}

impl RemotePlayManager {
    pub fn new() -> Self {
        let (ws_tx, _) = broadcast::channel(1024);
        Self {
            ws_tx,
            active: Mutex::new(None),
            status: Arc::new(Mutex::new(RemotePlayStatus::default())),
            cached_video_header: Arc::new(Mutex::new(None)),
        }
    }

    pub fn subscribe_ws(&self) -> broadcast::Receiver<Arc<Vec<u8>>> {
        self.ws_tx.subscribe()
    }

    pub fn cached_video_header(&self) -> Option<(u32, u32, Vec<u8>)> {
        self.cached_video_header.lock().ok().and_then(|g| g.clone())
    }

    pub fn status(&self) -> RemotePlayStatus {
        self.status.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn stop_session(&self) {
        if let Ok(mut guard) = self.active.lock() {
            if let Some(sess) = guard.take() {
                sess.stop.store(true, Ordering::SeqCst);
                let _ = sess.takion_tx.send(TakionCommand::Stop);
                let _ = sess.ctrl_tx.send(CtrlOutgoing::Stop);
            }
        }
        if let Ok(mut g) = self.cached_video_header.lock() {
            *g = None;
        }
        if let Ok(mut st) = self.status.lock() {
            st.state = "idle".into();
        }
        let _ = self.ws_tx.send(Arc::new(takion::make_ws_json_frame(&json!({
            "type": "state",
            "state": "idle",
        }))));
    }

    pub fn update_ds4_from_ws(&self, report: &[u8]) {
        let Some(parsed) = Ds4State::from_ws_report(report) else { return; };
        if let Ok(guard) = self.active.lock() {
            if let Some(ref sess) = *guard {
                if let Ok(mut ds4) = sess.ds4_state.lock() {
                    *ds4 = parsed;
                }
                sess.input_notify.notify_one();
            }
        }
    }

    pub fn handle_ws_control_json(&self, raw_json: &str) {
        let Ok(val) = serde_json::from_str::<serde_json::Value>(raw_json) else { return; };
        let cmd = val.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
        match cmd {
            "requestIdr" => self.request_idr(),
            "goHome" => self.send_ctrl(CtrlOutgoing::GoHome),
            "gotoBed" => self.send_ctrl(CtrlOutgoing::GotoBed),
            "loginPin" => {
                if let Some(pin) = val.get("pin").and_then(|v| v.as_str()) {
                    self.send_ctrl(CtrlOutgoing::LoginPin(pin.to_string()));
                }
            }
            "keyboardText" => {
                if let Some(t) = val.get("text").and_then(|v| v.as_str()) {
                    self.send_ctrl(CtrlOutgoing::KeyboardText(t.to_string()));
                }
            }
            "keyboardAccept" => self.send_ctrl(CtrlOutgoing::KeyboardAccept),
            "keyboardReject" => self.send_ctrl(CtrlOutgoing::KeyboardReject),
            "disconnect" => self.stop_session(),
            _ => {}
        }
    }

    pub fn request_idr(&self) {
        if let Ok(guard) = self.active.lock() {
            if let Some(ref sess) = *guard {
                let _ = sess.takion_tx.send(TakionCommand::RequestIdr);
            }
        }
    }

    pub fn send_ctrl(&self, cmd: CtrlOutgoing) {
        if let Ok(guard) = self.active.lock() {
            if let Some(ref sess) = *guard {
                let _ = sess.ctrl_tx.send(cmd);
            }
        }
    }

    pub async fn connect_and_stream(
        self: &Arc<Self>,
        host_ip: String,
        host_name: String,
        regist_key_hex: String,
        morning_b64: String,
        target_rp_version: String,
        resolution: String,
        fps: u8,
        bitrate_kbps: u32,
    ) -> Result<RemotePlayStatus> {
        let had_active = self.active.lock().map(|g| g.is_some()).unwrap_or(false);
        self.stop_session();
        if had_active {
            // Give the previous Takion/ctrl task time to transmit disconnect & release TCP 9295 (avoids 0x8010_8b10).
            tokio::time::sleep(std::time::Duration::from_millis(450)).await;
        }

        let ip_v4: Ipv4Addr = host_ip
            .trim()
            .parse()
            .map_err(|_| anyhow!("Invalid PS4 IP address: {host_ip}"))?;
        let mut profile = StreamVideoProfile::from_preset(&resolution, fps, bitrate_kbps);
        let target_fps: u32 = match fps {
            0..=44 => 30,
            45..=74 => 60,
            75..=104 => 90,
            105..=131 => 120,
            _ => 144,
        };
        let requested_res = StreamVideoProfile::normalize_preset(&resolution);
        let initial_target = RpTarget::from_rp_version(&target_rp_version).unwrap_or(RpTarget::Ps4_10);

        {
            let mut st = self.status.lock().unwrap_or_else(|e| e.into_inner());
            st.state = "connecting".into();
            st.ip = host_ip.clone();
            st.host_name = host_name.clone();
            st.resolution = requested_res.clone();
            st.target_resolution = requested_res.clone();
            st.native_width = profile.width;
            st.native_height = profile.height;
            st.upscaled = false;
            st.fps = profile.fps;
            st.target_fps = target_fps;
            st.bitrate_kbps = profile.bitrate_kbps;
            st.last_error.clear();
        }
        let _ = self.ws_tx.send(Arc::new(takion::make_ws_json_frame(&json!({
            "type": "state",
            "state": "connecting",
            "ip": host_ip,
            "hostName": host_name,
        }))));

        let hs = match ctrl::connect_session_and_ctrl(&host_ip, &regist_key_hex, &morning_b64, initial_target).await {
            Ok(h) => h,
            Err(e) => {
                let msg = e.to_string();
                if let Ok(mut st) = self.status.lock() {
                    st.state = "error".into();
                    st.last_error = msg.clone();
                }
                let _ = self.ws_tx.send(Arc::new(takion::make_ws_json_frame(&json!({
                    "type": "error",
                    "error": msg,
                }))));
                return Err(e);
            }
        };

        // Base PS4 (server_type == 0) caps native capture at 720p60; WebGL2 CAS upscales seamlessly to 1080p+!
        // PS4 Pro (server_type == 1) captures native 1080p60; WebGL2 CAS upscales cleanly to 2K/2.5K/3K/4K!
        let (target_w, target_h) = StreamVideoProfile::target_dimensions(&requested_res);
        if hs.server_type == 0 && profile.height >= 1080 {
            profile = StreamVideoProfile::from_preset("720p", profile.fps as u8, profile.bitrate_kbps.min(18000));
        }
        let upscaled = target_w > profile.width || target_h > profile.height;

        let stop = Arc::new(AtomicBool::new(false));
        let ds4_state = Arc::new(Mutex::new(Ds4State::default()));
        let input_notify = Arc::new(tokio::sync::Notify::new());
        let (takion_tx, takion_rx) = mpsc::unbounded_channel::<TakionCommand>();
        let ctrl_tx = hs.ctrl_tx.clone();
        let mut ctrl_ev_rx = hs.ctrl_events_rx;

        {
            let mut guard = self.active.lock().unwrap_or_else(|e| e.into_inner());
            *guard = Some(ActiveSession {
                stop: Arc::clone(&stop),
                ctrl_tx: ctrl_tx.clone(),
                takion_tx: takion_tx.clone(),
                ds4_state: Arc::clone(&ds4_state),
                input_notify: Arc::clone(&input_notify),
            });
        }

        let srv_label = if hs.server_type == 1 { "PS4 Pro" } else { "PS4" }.to_string();
        let native_res = format!("{}p", profile.height);
        {
            let mut st = self.status.lock().unwrap_or_else(|e| e.into_inner());
            st.state = "streaming".into();
            st.server_type = srv_label.clone();
            st.resolution = requested_res.clone();
            st.target_resolution = requested_res.clone();
            st.native_width = profile.width;
            st.native_height = profile.height;
            st.upscaled = upscaled;
            st.fps = profile.fps;
            st.target_fps = target_fps;
            st.bitrate_kbps = profile.bitrate_kbps;
        }
        let _ = self.ws_tx.send(Arc::new(takion::make_ws_json_frame(&json!({
            "type": "status",
            "status": self.status(),
            "nativeResolution": native_res,
            "targetResolution": requested_res,
            "nativeFps": profile.fps,
            "targetFps": target_fps,
            "upscaled": upscaled,
        }))));

        // Forward Ctrl events (keyboard / login PIN / close) to WS
        let ws_ctrl = self.ws_tx.clone();
        let stop_ctrl = Arc::clone(&stop);
        let takion_tx_ctrl = takion_tx.clone();
        tokio::spawn(async move {
            while let Some(ev) = ctrl_ev_rx.recv().await {
                match ev {
                    ctrl::CtrlIncoming::LoginPinRequired { incorrect } => {
                        let _ = ws_ctrl.send(Arc::new(takion::make_ws_json_frame(&json!({
                            "type": "loginPinRequired",
                            "incorrect": incorrect,
                        }))));
                    }
                    ctrl::CtrlIncoming::KeyboardOpen(text) => {
                        let _ = ws_ctrl.send(Arc::new(takion::make_ws_json_frame(&json!({
                            "type": "keyboardOpen",
                            "text": text,
                        }))));
                    }
                    ctrl::CtrlIncoming::KeyboardClose => {
                        let _ = ws_ctrl.send(Arc::new(takion::make_ws_json_frame(&json!({
                            "type": "keyboardClose",
                        }))));
                    }
                    ctrl::CtrlIncoming::Closed(reason) => {
                        if !stop_ctrl.load(Ordering::Relaxed) {
                            stop_ctrl.store(true, Ordering::SeqCst);
                            let _ = takion_tx_ctrl.send(TakionCommand::Stop);
                            let _ = ws_ctrl.send(Arc::new(takion::make_ws_json_frame(&json!({
                                "type": "disconnected",
                                "reason": reason,
                            }))));
                        }
                        break;
                    }
                    _ => {}
                }
            }
        });

        // Spawn Takion UDP 9296 stream task
        let mgr_cl = Arc::clone(self);
        let ws_tak = self.ws_tx.clone();
        let cached_hdr = Arc::clone(&self.cached_video_header);
        let stop_tak = Arc::clone(&stop);
        let ctrl_tx_end = ctrl_tx.clone();
        tokio::spawn(async move {
            let res = takion::run_takion_stream(
                ip_v4,
                hs.session_id,
                hs.crypt,
                profile,
                hs.server_type,
                Arc::clone(&stop_tak),
                ds4_state,
                input_notify,
                takion_rx,
                ws_tak.clone(),
                cached_hdr,
            )
            .await;
            let _ = ctrl_tx_end.send(CtrlOutgoing::Stop);
            if let Err(e) = res {
                let msg = e.to_string();
                if let Ok(mut st) = mgr_cl.status.lock() {
                    st.state = "error".into();
                    st.last_error = msg.clone();
                }
                let _ = ws_tak.send(Arc::new(takion::make_ws_json_frame(&json!({
                    "type": "error",
                    "error": msg,
                }))));
            } else {
                if let Ok(mut st) = mgr_cl.status.lock() {
                    st.state = "idle".into();
                }
                let _ = ws_tak.send(Arc::new(takion::make_ws_json_frame(&json!({
                    "type": "state",
                    "state": "idle",
                }))));
            }
        });

        Ok(self.status())
    }
}
