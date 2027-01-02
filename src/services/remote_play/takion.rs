//! Standard PS4 / PS4 Pro Takion v9 UDP Streaming Engine (UDP 9296).
//! Implements Takion SCTP-like handshake, minimal Protobuf wire codec, secp256k1 ECDH,
//! GKCrypt AES-128-ECB + 16B-IV AES-128-GMAC, H.264 video frame reassembly, Opus audio extraction,
//! and 120 Hz DualShock 4 FeedbackState/FeedbackHistory input + Rumble events.
use std::collections::{HashMap, VecDeque};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use base64::Engine as _;
use hmac::{Hmac, Mac};
use k256::ecdh::diffie_hellman;
use k256::{EncodedPoint, PublicKey, SecretKey};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::Sha256;
use tokio::net::UdpSocket;
use tokio::sync::{broadcast, mpsc};

use super::gkcrypt::{GkCrypt, KeyPosState, GKCRYPT_BLOCK_SIZE, GKCRYPT_GMAC_SIZE};
use super::rpcrypt::RpCrypt;

pub const TAKION_PORT: u16 = 9296;
const TAKION_VERSION_PS4: u32 = 9;
const TAKION_A_RWND: u32 = 0x19000;
const TAKION_STREAMS: u16 = 0x64;
const TAKION_HEADER_SIZE: usize = 0x10;
const TAKION_COOKIE_SIZE: usize = 0x20;

const PKT_CONTROL: u8 = 0;
const PKT_FEEDBACK_HISTORY: u8 = 1;
const PKT_VIDEO: u8 = 2;
const PKT_AUDIO: u8 = 3;
const PKT_CONGESTION: u8 = 5;
const PKT_FEEDBACK_STATE: u8 = 6;

const CHUNK_DATA: u8 = 0;
const CHUNK_INIT: u8 = 1;
const CHUNK_INIT_ACK: u8 = 2;
const CHUNK_DATA_ACK: u8 = 3;
const CHUNK_COOKIE: u8 = 0xa;
const CHUNK_COOKIE_ACK: u8 = 0xb;

const DATA_TYPE_PROTOBUF: u8 = 0;
const DATA_TYPE_RUMBLE: u8 = 7;

// TakionMessage.PayloadType enum values (from takion.proto)
const PB_BIG: u64 = 0;
const PB_BANG: u64 = 1;
const PB_HEARTBEAT: u64 = 3;
const PB_CORRUPTFRAME: u64 = 5;
const PB_DISCONNECT: u64 = 8;
const PB_STREAMINFO: u64 = 13;
const PB_STREAMINFOACK: u64 = 14;
const PB_CONTROLLERCONNECTION: u64 = 21;
const PB_IDRREQUEST: u64 = 25;

// DualShock 4 button bitmask (matches UI binary report 0x10 & Chiaki controller bits)
pub const BTN_CROSS: u32 = 1 << 0;
pub const BTN_CIRCLE: u32 = 1 << 1;
pub const BTN_SQUARE: u32 = 1 << 2;
pub const BTN_TRIANGLE: u32 = 1 << 3;
pub const BTN_DPAD_LEFT: u32 = 1 << 4;
pub const BTN_DPAD_RIGHT: u32 = 1 << 5;
pub const BTN_DPAD_UP: u32 = 1 << 6;
pub const BTN_DPAD_DOWN: u32 = 1 << 7;
pub const BTN_L1: u32 = 1 << 8;
pub const BTN_R1: u32 = 1 << 9;
pub const BTN_L3: u32 = 1 << 10;
pub const BTN_R3: u32 = 1 << 11;
pub const BTN_OPTIONS: u32 = 1 << 12;
pub const BTN_SHARE: u32 = 1 << 13;
pub const BTN_TOUCHPAD: u32 = 1 << 14;
pub const BTN_PS: u32 = 1 << 15;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TouchPoint {
    pub active: bool,
    pub id: u8,
    pub x: u16, // 0..1920
    pub y: u16, // 0..942
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ds4State {
    pub buttons: u32,
    pub lx: i16,
    pub ly: i16,
    pub rx: i16,
    pub ry: i16,
    pub l2: u8,
    pub r2: u8,
    pub touches: [TouchPoint; 2],
}

impl Ds4State {
    /// Parse compact 27-byte client binary report (`[0x10, ...]`).
    pub fn from_ws_report(data: &[u8]) -> Option<Self> {
        if data.len() < 15 || data[0] != 0x10 {
            return None;
        }
        let buttons = u32::from_le_bytes([data[1], data[2], data[3], data[4]]);
        let lx = i16::from_le_bytes([data[5], data[6]]);
        let ly = i16::from_le_bytes([data[7], data[8]]);
        let rx = i16::from_le_bytes([data[9], data[10]]);
        let ry = i16::from_le_bytes([data[11], data[12]]);
        let l2 = data[13];
        let r2 = data[14];
        let mut touches = [TouchPoint::default(); 2];
        if data.len() >= 21 {
            touches[0] = TouchPoint {
                active: data[15] != 0,
                id: data[16] & 0x7f,
                x: u16::from_le_bytes([data[17], data[18]]).min(1920),
                y: u16::from_le_bytes([data[19], data[20]]).min(942),
            };
        }
        if data.len() >= 27 {
            touches[1] = TouchPoint {
                active: data[21] != 0,
                id: data[22] & 0x7f,
                x: u16::from_le_bytes([data[23], data[24]]).min(1920),
                y: u16::from_le_bytes([data[25], data[26]]).min(942),
            };
        }
        Some(Self {
            buttons,
            lx,
            ly,
            rx,
            ry,
            l2,
            r2,
            touches,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamVideoProfile {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
}

impl StreamVideoProfile {
    pub fn normalize_preset(resolution: &str) -> String {
        match resolution.trim().to_ascii_lowercase().as_str() {
            "360p" => "360p",
            "540p" => "540p",
            "720p" => "720p",
            "1080p" => "1080p",
            "1440p" | "2k" => "1440p",
            "1600p" | "2.5k" | "2,5k" => "1600p",
            "1800p" | "3k" => "1800p",
            "2160p" | "4k" => "2160p",
            _ => "720p",
        }
        .to_string()
    }

    pub fn target_dimensions(resolution: &str) -> (u32, u32) {
        match Self::normalize_preset(resolution).as_str() {
            "360p" => (640, 360),
            "540p" => (960, 540),
            "1080p" => (1920, 1080),
            "1440p" => (2560, 1440),
            "1600p" => (2844, 1600),
            "1800p" => (3200, 1800),
            "2160p" => (3840, 2160),
            _ => (1280, 720),
        }
    }

    pub fn from_preset(resolution: &str, fps: u8, bitrate_kbps: u32) -> Self {
        let norm = Self::normalize_preset(resolution);
        let (w, h, def_br) = match norm.as_str() {
            "360p" => (640, 360, 2500),
            "540p" => (960, 540, 6000),
            "1080p" => (1920, 1080, 18000),
            "1440p" => (1920, 1080, 25000),
            "1600p" => (1920, 1080, 28000),
            "1800p" => (1920, 1080, 32000),
            "2160p" => (1920, 1080, 40000),
            _ => (1280, 720, 12000),
        };
        Self {
            width: w,
            height: h,
            // Native PS4 / PS4 Pro Takion capture negotiates 30 or 60 FPS; 90/120/144 FPS handled via WebGL2 pacing on client
            fps: if fps <= 30 { 30 } else { 60 },
            bitrate_kbps: if bitrate_kbps >= 1000 { bitrate_kbps.min(50000) } else { def_br },
        }
    }
}

#[derive(Debug, Clone)]
pub struct TakionTelemetry {
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub bitrate_kbps: u32,
    pub rtt_ms: u32,
    pub loss_pct: f32,
    pub frames_rx: u64,
    pub frames_dropped: u64,
}

pub enum TakionCommand {
    RequestIdr,
    Stop,
}

// ============================================================================
// Minimal zero-dependency Protobuf wire codec (matching scratch/takion.proto)
// ============================================================================

pub fn pb_write_varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let mut b = (v & 0x7f) as u8;
        v >>= 7;
        if v != 0 {
            b |= 0x80;
        }
        out.push(b);
        if v == 0 {
            break;
        }
    }
}

pub fn pb_write_field_varint(out: &mut Vec<u8>, field: u32, val: u64) {
    pb_write_varint(out, ((field as u64) << 3) | 0);
    pb_write_varint(out, val);
}

pub fn pb_write_field_bytes(out: &mut Vec<u8>, field: u32, data: &[u8]) {
    pb_write_varint(out, ((field as u64) << 3) | 2);
    pb_write_varint(out, data.len() as u64);
    out.extend_from_slice(data);
}

#[derive(Debug, Clone)]
pub enum PbValue {
    Varint(u64),
    Bytes(Vec<u8>),
    Fixed64(u64),
    Fixed32(u32),
}

pub fn pb_read_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut val = 0u64;
    let mut shift = 0u32;
    while *pos < buf.len() && shift < 64 {
        let b = buf[*pos];
        *pos += 1;
        val |= ((b & 0x7f) as u64) << shift;
        if (b & 0x80) == 0 {
            return Some(val);
        }
        shift += 7;
    }
    None
}

pub fn pb_decode_fields(buf: &[u8]) -> Vec<(u32, PbValue)> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < buf.len() {
        let Some(tag) = pb_read_varint(buf, &mut pos) else { break };
        let field = (tag >> 3) as u32;
        let wire = (tag & 7) as u8;
        match wire {
            0 => {
                let Some(v) = pb_read_varint(buf, &mut pos) else { break };
                out.push((field, PbValue::Varint(v)));
            }
            1 => {
                if pos + 8 > buf.len() { break; }
                let v = u64::from_le_bytes(buf[pos..pos + 8].try_into().unwrap());
                pos += 8;
                out.push((field, PbValue::Fixed64(v)));
            }
            2 => {
                let Some(len) = pb_read_varint(buf, &mut pos) else { break };
                let Ok(len) = usize::try_from(len) else { break };
                let Some(end) = pos.checked_add(len) else { break };
                if end > buf.len() { break; }
                out.push((field, PbValue::Bytes(buf[pos..end].to_vec())));
                pos = end;
            }
            5 => {
                if pos + 4 > buf.len() { break; }
                let v = u32::from_le_bytes(buf[pos..pos + 4].try_into().unwrap());
                pos += 4;
                out.push((field, PbValue::Fixed32(v)));
            }
            _ => break,
        }
    }
    out
}

pub fn pb_encode_big(
    session_key: &str,
    launch_spec_b64: &str,
    ecdh_pub: &[u8],
    ecdh_sig: &[u8],
) -> Vec<u8> {
    let mut inner = Vec::with_capacity(launch_spec_b64.len() + 192);
    pb_write_field_varint(&mut inner, 1, TAKION_VERSION_PS4 as u64);
    pb_write_field_bytes(&mut inner, 2, session_key.as_bytes());
    pb_write_field_bytes(&mut inner, 3, launch_spec_b64.as_bytes());
    pb_write_field_bytes(&mut inner, 4, &[0, 0, 0, 0]); // encrypted_key = 4 zeros
    pb_write_field_bytes(&mut inner, 5, ecdh_pub);
    pb_write_field_bytes(&mut inner, 6, ecdh_sig);

    let mut msg = Vec::with_capacity(inner.len() + 16);
    pb_write_field_varint(&mut msg, 1, PB_BIG);
    pb_write_field_bytes(&mut msg, 2, &inner);
    msg
}

pub fn pb_encode_streaminfo_ack() -> Vec<u8> {
    let mut msg = Vec::with_capacity(4);
    pb_write_field_varint(&mut msg, 1, PB_STREAMINFOACK);
    msg
}

pub fn pb_encode_controller_connection() -> Vec<u8> {
    let mut inner = Vec::with_capacity(12);
    pb_write_field_varint(&mut inner, 2, 1); // connected = true
    pb_write_field_varint(&mut inner, 3, 2); // DUALSHOCK4 = 2
    let mut msg = Vec::with_capacity(20);
    pb_write_field_varint(&mut msg, 1, PB_CONTROLLERCONNECTION);
    pb_write_field_bytes(&mut msg, 22, &inner);
    msg
}

pub fn pb_encode_mic_streaminfo() -> Vec<u8> {
    // 16-byte AudioHeader: channels=1, bits=16, rate=48000, frame_size=480, unknown=0 (big-endian)
    let mut ah = [0u8; 16];
    ah[0] = 1;
    ah[1] = 16;
    ah[2..6].copy_from_slice(&48000u32.to_be_bytes());
    ah[6..10].copy_from_slice(&480u32.to_be_bytes());
    let mut inner = Vec::with_capacity(24);
    pb_write_field_bytes(&mut inner, 2, &ah);
    let mut msg = Vec::with_capacity(32);
    pb_write_field_varint(&mut msg, 1, PB_STREAMINFO);
    pb_write_field_bytes(&mut msg, 15, &inner);
    msg
}

pub fn pb_encode_heartbeat() -> Vec<u8> {
    let mut msg = Vec::with_capacity(4);
    pb_write_field_varint(&mut msg, 1, PB_HEARTBEAT);
    msg
}

pub fn pb_encode_idr_request() -> Vec<u8> {
    let mut msg = Vec::with_capacity(4);
    pb_write_field_varint(&mut msg, 1, PB_IDRREQUEST);
    msg
}

pub fn pb_encode_corrupt_frame(start: u16, end: u16) -> Vec<u8> {
    let mut inner = Vec::with_capacity(10);
    pb_write_field_varint(&mut inner, 1, start as u64);
    pb_write_field_varint(&mut inner, 2, end as u64);
    let mut msg = Vec::with_capacity(16);
    pb_write_field_varint(&mut msg, 1, PB_CORRUPTFRAME);
    pb_write_field_bytes(&mut msg, 6, &inner);
    msg
}

pub fn pb_encode_disconnect(reason: &str) -> Vec<u8> {
    let mut inner = Vec::with_capacity(reason.len() + 4);
    pb_write_field_bytes(&mut inner, 1, reason.as_bytes());
    let mut msg = Vec::with_capacity(inner.len() + 8);
    pb_write_field_varint(&mut msg, 1, PB_DISCONNECT);
    pb_write_field_bytes(&mut msg, 10, &inner);
    msg
}

#[derive(Debug, Clone)]
pub struct DecodedResolution {
    pub width: u32,
    pub height: u32,
    pub video_header: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct DecodedStreamInfo {
    pub resolutions: Vec<DecodedResolution>,
    pub audio_channels: u8,
    pub audio_rate: u32,
    pub audio_frame_size: u32,
}

#[derive(Debug, Clone)]
pub struct DecodedBang {
    pub version_accepted: bool,
    pub encrypted_key_accepted: bool,
    pub ecdh_pub_key: Vec<u8>,
    pub ecdh_sig: Vec<u8>,
}

pub fn pb_decode_bang(buf: &[u8]) -> Option<DecodedBang> {
    let fields = pb_decode_fields(buf);
    let mut msg_type = None;
    let mut bang_bytes = None;
    for (f, v) in fields {
        match (f, v) {
            (1, PbValue::Varint(t)) => msg_type = Some(t),
            (3, PbValue::Bytes(b)) => bang_bytes = Some(b),
            _ => {}
        }
    }
    if msg_type != Some(PB_BANG) {
        return None;
    }
    let inner = pb_decode_fields(&bang_bytes?);
    let mut out = DecodedBang {
        version_accepted: false,
        encrypted_key_accepted: false,
        ecdh_pub_key: Vec::new(),
        ecdh_sig: Vec::new(),
    };
    for (f, v) in inner {
        match (f, v) {
            (3, PbValue::Varint(x)) => out.encrypted_key_accepted = x != 0,
            (4, PbValue::Varint(x)) => out.version_accepted = x != 0,
            (8, PbValue::Bytes(b)) => out.ecdh_pub_key = b,
            (9, PbValue::Bytes(b)) => out.ecdh_sig = b,
            _ => {}
        }
    }
    Some(out)
}

pub fn pb_decode_stream_info(buf: &[u8]) -> Option<DecodedStreamInfo> {
    let fields = pb_decode_fields(buf);
    let mut msg_type = None;
    let mut si_bytes = None;
    for (f, v) in fields {
        match (f, v) {
            (1, PbValue::Varint(t)) => msg_type = Some(t),
            (15, PbValue::Bytes(b)) => si_bytes = Some(b),
            _ => {}
        }
    }
    if msg_type != Some(PB_STREAMINFO) {
        return None;
    }
    let inner = pb_decode_fields(&si_bytes?);
    let mut resolutions = Vec::new();
    let mut audio_channels = 2u8;
    let mut audio_rate = 48000u32;
    let mut audio_frame_size = 480u32;

    for (f, v) in inner {
        match (f, v) {
            (1, PbValue::Bytes(rb)) => {
                let mut w = 0u32;
                let mut h = 0u32;
                let mut vh = Vec::new();
                for (rf, rv) in pb_decode_fields(&rb) {
                    match (rf, rv) {
                        (1, PbValue::Varint(x)) => w = x as u32,
                        (2, PbValue::Varint(x)) => h = x as u32,
                        (3, PbValue::Bytes(b)) => vh = b,
                        _ => {}
                    }
                }
                if !vh.is_empty() {
                    resolutions.push(DecodedResolution {
                        width: w,
                        height: h,
                        video_header: vh,
                    });
                }
            }
            (2, PbValue::Bytes(ah)) if ah.len() >= 10 => {
                audio_channels = ah[0].max(1);
                audio_rate = u32::from_be_bytes([ah[2], ah[3], ah[4], ah[5]]).max(48000);
                audio_frame_size = u32::from_be_bytes([ah[6], ah[7], ah[8], ah[9]]).max(480);
            }
            _ => {}
        }
    }
    Some(DecodedStreamInfo {
        resolutions,
        audio_channels,
        audio_rate,
        audio_frame_size,
    })
}

pub fn pb_decode_disconnect_reason(buf: &[u8]) -> Option<String> {
    let fields = pb_decode_fields(buf);
    let mut msg_type = None;
    let mut disc_bytes = None;
    for (f, v) in fields {
        match (f, v) {
            (1, PbValue::Varint(t)) => msg_type = Some(t),
            (10, PbValue::Bytes(b)) => disc_bytes = Some(b),
            _ => {}
        }
    }
    if msg_type != Some(PB_DISCONNECT) {
        return None;
    }
    for (f, v) in pb_decode_fields(&disc_bytes?) {
        if f == 1 {
            if let PbValue::Bytes(b) = v {
                return Some(String::from_utf8_lossy(&b).to_string());
            }
        }
    }
    Some("Remote disconnected".into())
}

// ============================================================================
// DualShock 4 Feedback State (v9) & Feedback History Event Encoder
// ============================================================================

/// Encode Takion v9 25-byte `FeedbackState` payload (neutral gyro/accel + identity quat + sticks).
pub fn encode_feedback_state_v9(state: &Ds4State) -> [u8; 25] {
    let mut buf = [0u8; 25];
    buf[0] = 0xa0;
    // Neutral gyro (0.0 in [-30, 30]) => 0x7fff; neutral accel (0, 1g, 0) => ~0x7fff, 0x9999, 0x7fff
    let mid = 0x7fffu16.to_le_bytes();
    buf[1..3].copy_from_slice(&mid);
    buf[3..5].copy_from_slice(&mid);
    buf[5..7].copy_from_slice(&mid);
    buf[7..9].copy_from_slice(&mid);
    let acc_y = ((0xffffu32 * 6) / 10) as u16; // +1g in [-5, 5]
    buf[9..11].copy_from_slice(&acc_y.to_le_bytes());
    buf[11..13].copy_from_slice(&mid);
    // Identity quaternion (0, 0, 0, 1): largest_i = 3 (w), positive => 3 << 1 = 6; other 3 components = 0 => 0x100 each
    let q_comp: u32 = (3 << 1) | (0x100 << 3) | (0x100 << 12) | (0x100 << 21);
    buf[13..17].copy_from_slice(&q_comp.to_le_bytes());
    buf[17..19].copy_from_slice(&(state.lx as u16).to_be_bytes());
    buf[19..21].copy_from_slice(&(state.ly as u16).to_be_bytes());
    buf[21..23].copy_from_slice(&(state.rx as u16).to_be_bytes());
    buf[23..25].copy_from_slice(&(state.ry as u16).to_be_bytes());
    buf
}

fn button_history_event(btn: u32, val: u8) -> Option<Vec<u8>> {
    let (code, three_byte) = match btn {
        BTN_CROSS => (0x88, true),
        BTN_CIRCLE => (0x89, true),
        BTN_SQUARE => (0x8a, true),
        BTN_TRIANGLE => (0x8b, true),
        BTN_DPAD_UP => (0x80, true),
        BTN_DPAD_DOWN => (0x81, true),
        BTN_DPAD_LEFT => (0x82, true),
        BTN_DPAD_RIGHT => (0x83, true),
        BTN_L1 => (0x84, true),
        BTN_R1 => (0x85, true),
        BTN_L3 => (if val != 0 { 0xaf } else { 0x8f }, false),
        BTN_R3 => (if val != 0 { 0xb0 } else { 0x90 }, false),
        BTN_OPTIONS => (if val != 0 { 0xac } else { 0x8c }, false),
        BTN_SHARE => (if val != 0 { 0xad } else { 0x8d }, false),
        BTN_TOUCHPAD => (if val != 0 { 0xb1 } else { 0x91 }, false),
        BTN_PS => (if val != 0 { 0xae } else { 0x8e }, false),
        _ => return None,
    };
    if three_byte {
        Some(vec![0x80, code, val])
    } else {
        Some(vec![0x80, code])
    }
}

fn touchpad_history_event(down: bool, pt: TouchPoint) -> Vec<u8> {
    let x = pt.x.min(1920);
    let y = pt.y.min(942);
    vec![
        if down { 0xd0 } else { 0xc0 },
        pt.id & 0x7f,
        (x >> 4) as u8,
        (((x & 0x0f) << 4) | (y >> 8)) as u8,
        (y & 0xff) as u8,
    ]
}

pub fn diff_ds4_history_events(prev: &Ds4State, now: &Ds4State) -> Vec<Vec<u8>> {
    let mut events = Vec::new();
    let all_btns = [
        BTN_CROSS, BTN_CIRCLE, BTN_SQUARE, BTN_TRIANGLE,
        BTN_DPAD_UP, BTN_DPAD_DOWN, BTN_DPAD_LEFT, BTN_DPAD_RIGHT,
        BTN_L1, BTN_R1, BTN_L3, BTN_R3, BTN_OPTIONS, BTN_SHARE, BTN_TOUCHPAD, BTN_PS,
    ];
    // Releases first
    for &b in &all_btns {
        if (prev.buttons & b) != 0 && (now.buttons & b) == 0 {
            if let Some(ev) = button_history_event(b, 0) {
                events.push(ev);
            }
        }
    }
    // Touchpad changes
    for i in 0..2 {
        let p = prev.touches[i];
        let n = now.touches[i];
        if p.active && (!n.active || p.id != n.id) {
            events.push(touchpad_history_event(false, p));
        }
        if n.active && (!p.active || p.id != n.id || p.x != n.x || p.y != n.y) {
            events.push(touchpad_history_event(true, n));
        }
    }
    // Presses
    for &b in &all_btns {
        if (prev.buttons & b) == 0 && (now.buttons & b) != 0 {
            if let Some(ev) = button_history_event(b, 0xff) {
                events.push(ev);
            }
        }
    }
    // Analog L2 / R2
    if prev.l2 != now.l2 {
        events.push(vec![0x80, 0x86, now.l2]);
    }
    if prev.r2 != now.r2 {
        events.push(vec![0x80, 0x87, now.r2]);
    }
    events
}

// ============================================================================
// Takion Packet Helpers
// ============================================================================

fn write_msg_header(buf: &mut [u8], tag: u32, key_pos: u64, chunk_type: u8, chunk_flags: u8, payload_len: usize) {
    buf[0..4].copy_from_slice(&tag.to_be_bytes());
    buf[4..8].fill(0); // GMAC placeholder
    buf[8..12].copy_from_slice(&(key_pos as u32).to_be_bytes());
    buf[12] = chunk_type;
    buf[13] = chunk_flags;
    buf[14..16].copy_from_slice(&((payload_len + 4) as u16).to_be_bytes());
}

fn sign_control_packet(pkt: &mut [u8], crypt: Option<&GkCrypt>, key_pos: u64) {
    if pkt.len() < 13 {
        return;
    }
    pkt[5..9].fill(0);
    if let Some(c) = crypt {
        let kp_saved = [pkt[9], pkt[10], pkt[11], pkt[12]];
        pkt[9..13].fill(0);
        let mac = c.gmac(key_pos, pkt);
        pkt[5..9].copy_from_slice(&mac);
        pkt[9..13].copy_from_slice(&kp_saved);
    }
}

fn verify_remote_mac(pkt: &mut [u8], crypt: &GkCrypt, key_state: &mut KeyPosState) -> Result<u64> {
    let base_type = pkt[0] & 0x0f;
    let (mac_off, kp_off, zero_kp) = match base_type {
        PKT_CONTROL => (5usize, 9usize, true),
        PKT_VIDEO | PKT_AUDIO => (0x0a, 0x0e, false),
        PKT_CONGESTION => (7, 0x0b, true),
        _ => return Ok(0),
    };
    if pkt.len() < kp_off + 4 || pkt.len() < mac_off + GKCRYPT_GMAC_SIZE {
        return Err(anyhow!("Packet too small for MAC"));
    }
    let key_pos_low = u32::from_be_bytes([pkt[kp_off], pkt[kp_off + 1], pkt[kp_off + 2], pkt[kp_off + 3]]);
    let key_pos = key_state.request_pos(key_pos_low, false);
    let mac_received = [pkt[mac_off], pkt[mac_off + 1], pkt[mac_off + 2], pkt[mac_off + 3]];
    pkt[mac_off..mac_off + 4].fill(0);
    let kp_saved = [pkt[kp_off], pkt[kp_off + 1], pkt[kp_off + 2], pkt[kp_off + 3]];
    if zero_kp {
        pkt[kp_off..kp_off + 4].fill(0);
    }
    let expected = crypt.gmac(key_pos, pkt);
    if zero_kp {
        pkt[kp_off..kp_off + 4].copy_from_slice(&kp_saved);
    }
    pkt[mac_off..mac_off + 4].copy_from_slice(&mac_received);
    if mac_received != expected {
        return Err(anyhow!("Takion GMAC mismatch (type={base_type}, kp={key_pos})"));
    }
    key_state.commit(key_pos);
    Ok(key_pos)
}

fn build_launch_spec_json(profile: &StreamVideoProfile, mtu: u32, rtt_ms: u32, handshake_key: &[u8; 16]) -> String {
    let hs_b64 = base64::engine::general_purpose::STANDARD.encode(handshake_key);
    format!(
        "{{\
            \"sessionId\":\"sessionId4321\",\
            \"streamResolutions\":[{{\"resolution\":{{\"width\":{},\"height\":{}}},\"maxFps\":{},\"score\":10}}],\
            \"network\":{{\"bwKbpsSent\":{},\"bwLoss\":0.001000,\"mtu\":{},\"rtt\":{},\"ports\":[53,2053]}},\
            \"slotId\":1,\
            \"appSpecification\":{{\"minFps\":30,\"minBandwidth\":0,\"extTitleId\":\"ps3\",\"version\":1,\"timeLimit\":1,\"startTimeout\":100,\"afkTimeout\":100,\"afkTimeoutDisconnect\":100}},\
            \"konan\":{{\"ps3AccessToken\":\"accessToken\",\"ps3RefreshToken\":\"refreshToken\"}},\
            \"requestGameSpecification\":{{\"model\":\"bravia_tv\",\"platform\":\"android\",\"audioChannels\":\"5.1\",\"language\":\"sp\",\"acceptButton\":\"X\",\"connectedControllers\":[\"xinput\",\"ds3\",\"ds4\"],\"yuvCoefficient\":\"bt601\",\"videoEncoderProfile\":\"hw4.1\",\"audioEncoderProfile\":\"audio1\"}},\
            \"userProfile\":{{\"onlineId\":\"psnId\",\"npId\":\"npId\",\"region\":\"US\",\"languagesUsed\":[\"en\",\"jp\"]}},\
            \"handshakeKey\":\"{}\"\
        }}",
        profile.width, profile.height, profile.fps, profile.bitrate_kbps, mtu, rtt_ms, hs_b64
    )
}

/// Check if an Annex-B H.264 buffer contains an IDR slice (NAL unit type 5).
pub fn h264_is_keyframe(data: &[u8]) -> bool {
    let mut i = 0;
    while i + 4 < data.len() {
        if data[i] == 0 && data[i + 1] == 0 {
            let (nal_off, step) = if data[i + 2] == 1 {
                (i + 3, 3)
            } else if data[i + 2] == 0 && data[i + 3] == 1 && i + 4 < data.len() {
                (i + 4, 4)
            } else {
                i += 1;
                continue;
            };
            let nal_type = data[nal_off] & 0x1f;
            if nal_type == 5 || nal_type == 7 {
                return true;
            }
            i += step;
        } else {
            i += 1;
        }
    }
    false
}

struct Gf256 {
    exp: [u8; 512],
    log: [u8; 256],
}

fn gf256() -> &'static Gf256 {
    static TBL: std::sync::OnceLock<Gf256> = std::sync::OnceLock::new();
    TBL.get_or_init(|| {
        let mut exp = [0u8; 512];
        let mut log = [0u8; 256];
        let mut x: u16 = 1;
        for i in 0..255 {
            exp[i] = x as u8;
            exp[i + 255] = x as u8;
            log[x as usize] = i as u8;
            x <<= 1;
            if x & 0x100 != 0 {
                x ^= 0x11d;
            }
        }
        exp[510] = exp[0];
        exp[511] = exp[1];
        Gf256 { exp, log }
    })
}

#[inline]
fn gf_mul(a: u8, b: u8) -> u8 {
    if a == 0 || b == 0 {
        return 0;
    }
    let t = gf256();
    t.exp[t.log[a as usize] as usize + t.log[b as usize] as usize]
}

#[inline]
fn gf_inv(a: u8) -> u8 {
    debug_assert_ne!(a, 0);
    let t = gf256();
    t.exp[255 - t.log[a as usize] as usize]
}

/// Invert a square matrix over GF(2^8) in place via Gauss-Jordan elimination.
fn gf_invert_matrix(mut a: Vec<Vec<u8>>) -> Option<Vec<Vec<u8>>> {
    let n = a.len();
    let mut inv = vec![vec![0u8; n]; n];
    for i in 0..n {
        inv[i][i] = 1;
    }
    for col in 0..n {
        let mut pivot = col;
        while pivot < n && a[pivot][col] == 0 {
            pivot += 1;
        }
        if pivot == n {
            return None;
        }
        if pivot != col {
            a.swap(pivot, col);
            inv.swap(pivot, col);
        }
        let inv_p = gf_inv(a[col][col]);
        for j in 0..n {
            a[col][j] = gf_mul(a[col][j], inv_p);
            inv[col][j] = gf_mul(inv[col][j], inv_p);
        }
        for row in 0..n {
            if row == col || a[row][col] == 0 {
                continue;
            }
            let f = a[row][col];
            for j in 0..n {
                a[row][j] ^= gf_mul(f, a[col][j]);
                inv[row][j] ^= gf_mul(f, inv[col][j]);
            }
        }
    }
    Some(inv)
}

#[inline]
fn fec_cauchy_coeff(parity_row: usize, src_col: usize, src_count: usize) -> u8 {
    if parity_row == 0 {
        return 1; // First parity shard is pure XOR parity (standard PS4 Takion / Chiaki layout)
    }
    let denom = ((src_count + parity_row) ^ src_col) & 0xff;
    if denom == 0 { 1 } else { gf_inv(denom as u8) }
}

/// Tune UDP socket buffers to 4 MB recv / 1 MB send for jitter-free 1080p60 Takion bursts.
fn tune_udp_socket_buffers(sock: &UdpSocket) {
    const RCV_BYTES: i32 = 4 * 1024 * 1024;
    const SND_BYTES: i32 = 1 * 1024 * 1024;
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::io::AsRawSocket;
        extern "system" {
            fn setsockopt(s: usize, level: i32, optname: i32, optval: *const u8, optlen: i32) -> i32;
        }
        const SOL_SOCKET: i32 = 0xffff;
        const SO_SNDBUF: i32 = 0x1001;
        const SO_RCVBUF: i32 = 0x1002;
        let raw = sock.as_raw_socket() as usize;
        unsafe {
            let rc1 = setsockopt(raw, SOL_SOCKET, SO_RCVBUF, &RCV_BYTES as *const i32 as *const u8, 4);
            let rc2 = setsockopt(raw, SOL_SOCKET, SO_SNDBUF, &SND_BYTES as *const i32 as *const u8, 4);
            if rc1 != 0 || rc2 != 0 {
                eprintln!("[RemotePlay] setsockopt buffer tune failed (rcv={rc1}, snd={rc2})");
            }
        }
    }
    #[cfg(all(unix, not(target_os = "windows")))]
    {
        use std::os::unix::io::AsRawFd;
        extern "C" {
            fn setsockopt(fd: i32, level: i32, optname: i32, optval: *const u8, optlen: u32) -> i32;
        }
        #[cfg(any(target_os = "linux", target_os = "android"))]
        const SOL_SOCKET: i32 = 1;
        #[cfg(any(target_os = "linux", target_os = "android"))]
        const SO_SNDBUF: i32 = 7;
        #[cfg(any(target_os = "linux", target_os = "android"))]
        const SO_RCVBUF: i32 = 8;
        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        const SOL_SOCKET: i32 = 0xffff;
        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        const SO_SNDBUF: i32 = 0x1001;
        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        const SO_RCVBUF: i32 = 0x1002;
        let fd = sock.as_raw_fd();
        unsafe {
            let rc1 = setsockopt(fd, SOL_SOCKET, SO_RCVBUF, &RCV_BYTES as *const i32 as *const u8, 4);
            let rc2 = setsockopt(fd, SOL_SOCKET, SO_SNDBUF, &SND_BYTES as *const i32 as *const u8, 4);
            if rc1 != 0 || rc2 != 0 {
                eprintln!("[RemotePlay] setsockopt buffer tune failed (rcv={rc1}, snd={rc2})");
            }
        }
    }
}

struct FrameAssembly {
    frame_index: u16,
    source_units: usize,
    total_units: usize,
    adaptive_idx: usize,
    units: Vec<Option<Vec<u8>>>,
    received_source: usize,
    received_total: usize,
    max_unit_len: usize,
}

impl FrameAssembly {
    fn new(frame_index: u16, total_units: usize, fec_units: usize, adaptive_idx: usize) -> Self {
        let src = total_units.saturating_sub(fec_units).max(1);
        let total = total_units.max(src);
        Self {
            frame_index,
            source_units: src,
            total_units: total,
            adaptive_idx,
            units: vec![None; total],
            received_source: 0,
            received_total: 0,
            max_unit_len: 0,
        }
    }

    fn put(&mut self, unit_index: usize, data: &[u8]) -> bool {
        if unit_index < self.total_units && self.units[unit_index].is_none() {
            if data.len() > self.max_unit_len {
                self.max_unit_len = data.len();
            }
            self.units[unit_index] = Some(data.to_vec());
            self.received_total += 1;
            if unit_index < self.source_units {
                self.received_source += 1;
            }
        }
        self.received_source >= self.source_units || self.received_total >= self.source_units
    }

    fn recover_missing_source_units(&mut self) -> bool {
        if self.received_source >= self.source_units {
            return true;
        }
        if self.received_total < self.source_units || self.max_unit_len == 0 {
            return false;
        }
        let missing: Vec<usize> = (0..self.source_units).filter(|&i| self.units[i].is_none()).collect();
        let avail_parity: Vec<usize> = (self.source_units..self.total_units).filter(|&i| self.units[i].is_some()).collect();
        if missing.len() > avail_parity.len() {
            return false;
        }
        let ulen = self.max_unit_len;
        // Fast-path: single missing source packet with parity row 0 (pure XOR recovery)
        if missing.len() == 1 && self.units[self.source_units].is_some() {
            let m = missing[0];
            let mut rec = self.units[self.source_units].as_ref().unwrap().clone();
            rec.resize(ulen, 0);
            for i in 0..self.source_units {
                if i == m { continue; }
                if let Some(ref s) = self.units[i] {
                    for (b, &sb) in rec.iter_mut().zip(s.iter()) {
                        *b ^= sb;
                    }
                }
            }
            self.units[m] = Some(rec);
            self.received_source += 1;
            return true;
        }
        // General GF(2^8) Cauchy Reed-Solomon recovery for 1..=fec_units missing shards
        if self.total_units > 255 {
            return false; // Prevent GF(2^8) Cauchy index wraparound on oversized IDR frames
        }
        let k = missing.len();
        let chosen_parity = &avail_parity[..k];
        let mut mat = vec![vec![0u8; k]; k];
        let mut rhs: Vec<Vec<u8>> = Vec::with_capacity(k);
        for (r, &p_idx) in chosen_parity.iter().enumerate() {
            let prow = p_idx - self.source_units;
            let mut syn = self.units[p_idx].as_ref().unwrap().clone();
            syn.resize(ulen, 0);
            for i in 0..self.source_units {
                if self.units[i].is_none() { continue; }
                let coeff = fec_cauchy_coeff(prow, i, self.source_units);
                let s = self.units[i].as_ref().unwrap();
                for (b, &sb) in syn.iter_mut().zip(s.iter()) {
                    *b ^= gf_mul(coeff, sb);
                }
            }
            for (c, &m_idx) in missing.iter().enumerate() {
                mat[r][c] = fec_cauchy_coeff(prow, m_idx, self.source_units);
            }
            rhs.push(syn);
        }
        let Some(inv) = gf_invert_matrix(mat) else {
            return false;
        };
        for (c, &m_idx) in missing.iter().enumerate() {
            let mut rec = vec![0u8; ulen];
            for r in 0..k {
                let w = inv[c][r];
                if w == 0 { continue; }
                let syn = &rhs[r];
                for (b, &sb) in rec.iter_mut().zip(syn.iter()) {
                    *b ^= gf_mul(w, sb);
                }
            }
            self.units[m_idx] = Some(rec);
            self.received_source += 1;
        }
        true
    }

    fn assemble(mut self) -> Option<Vec<u8>> {
        if !self.recover_missing_source_units() {
            return None;
        }
        let total_len: usize = self.units[..self.source_units]
            .iter()
            .filter_map(|u| u.as_ref().map(|v| v.len()))
            .sum();
        let mut out = Vec::with_capacity(total_len);
        for u in &self.units[..self.source_units] {
            out.extend_from_slice(u.as_ref()?);
        }
        Some(out)
    }
}

struct TakionTransport {
    sock: UdpSocket,
    tag_local: u32,
    tag_remote: u32,
    seq_local: u32,
    key_pos_local: u64,
    gkcrypt_local: Option<GkCrypt>,
    gkcrypt_remote: Option<GkCrypt>,
    key_state_remote: KeyPosState,
}

fn build_congestion_packet(received: u16, lost: u16, crypt: &GkCrypt, kp: u64) -> [u8; 15] {
    let mut pkt = [0u8; 15];
    pkt[0] = PKT_CONGESTION;
    pkt[1..3].copy_from_slice(&0u16.to_be_bytes());
    pkt[3..5].copy_from_slice(&received.to_be_bytes());
    pkt[5..7].copy_from_slice(&lost.to_be_bytes());
    // mac_off = 7, kp_off = 11 (0x0b), zero_kp = true (matches verify_remote_mac)
    pkt[7..11].fill(0);
    pkt[11..15].fill(0);
    let mac = crypt.gmac(kp, &pkt);
    pkt[7..11].copy_from_slice(&mac);
    pkt[11..15].copy_from_slice(&(kp as u32).to_be_bytes());
    pkt
}

impl TakionTransport {
    fn advance_key_pos(&mut self, data_size: usize) -> u64 {
        if self.gkcrypt_local.is_none() {
            return 0;
        }
        let padded = data_size + (data_size % GKCRYPT_BLOCK_SIZE);
        let cur = self.key_pos_local;
        self.key_pos_local = self.key_pos_local.wrapping_add(padded as u64);
        cur
    }

    async fn send_data(&mut self, chunk_flags: u8, channel: u16, data: &[u8], cont: bool) -> Result<()> {
        let kp = self.advance_key_pos(data.len());
        let extra_hdr = if cont { 8 } else { 9 };
        let mut pkt = vec![0u8; 1 + TAKION_HEADER_SIZE + extra_hdr + data.len()];
        pkt[0] = PKT_CONTROL;
        write_msg_header(&mut pkt[1..17], self.tag_remote, kp, CHUNK_DATA, chunk_flags, extra_hdr + data.len());
        let seq = self.seq_local;
        self.seq_local = self.seq_local.wrapping_add(1);
        let pl = &mut pkt[17..];
        pl[0..4].copy_from_slice(&seq.to_be_bytes());
        pl[4..6].copy_from_slice(&channel.to_be_bytes());
        pl[6..8].copy_from_slice(&0u16.to_be_bytes());
        if !cont {
            pl[8] = 0; // DATA_TYPE_PROTOBUF
            pl[9..].copy_from_slice(data);
        } else {
            pl[8..].copy_from_slice(data);
        }
        sign_control_packet(&mut pkt, self.gkcrypt_local.as_ref(), kp);
        self.sock.send(&pkt).await?;
        Ok(())
    }

    async fn send_data_ack(&mut self, seq_num: u32) -> Result<()> {
        let mut pkt = vec![0u8; 1 + TAKION_HEADER_SIZE + 12];
        let kp = self.advance_key_pos(pkt.len());
        pkt[0] = PKT_CONTROL;
        write_msg_header(&mut pkt[1..17], self.tag_remote, kp, CHUNK_DATA_ACK, 0, 12);
        let ack = &mut pkt[17..];
        ack[0..4].copy_from_slice(&seq_num.to_be_bytes());
        ack[4..8].copy_from_slice(&TAKION_A_RWND.to_be_bytes());
        ack[8..12].fill(0);
        sign_control_packet(&mut pkt, self.gkcrypt_local.as_ref(), kp);
        self.sock.send(&pkt).await?;
        Ok(())
    }

    async fn send_feedback_state(&mut self, seq_num: u16, state: &Ds4State) -> Result<()> {
        if self.gkcrypt_local.is_none() {
            return Ok(());
        }
        let pl = encode_feedback_state_v9(state);
        let mut pkt = vec![0u8; 12 + pl.len()];
        pkt[0] = PKT_FEEDBACK_STATE;
        pkt[1..3].copy_from_slice(&seq_num.to_be_bytes());
        pkt[3] = 0;
        pkt[12..].copy_from_slice(&pl);

        let kp = self.advance_key_pos(pl.len() + GKCRYPT_BLOCK_SIZE);
        let Some(ref crypt) = self.gkcrypt_local else { return Ok(()); };
        crypt.crypt_in_place(kp + GKCRYPT_BLOCK_SIZE as u64, &mut pkt[12..]);
        pkt[4..8].copy_from_slice(&(kp as u32).to_be_bytes());
        pkt[8..12].fill(0);
        let mac = crypt.gmac(kp, &pkt);
        pkt[8..12].copy_from_slice(&mac);
        self.sock.send(&pkt).await?;
        Ok(())
    }

    async fn send_congestion(&mut self, received: u16, lost: u16) -> Result<()> {
        if self.gkcrypt_local.is_none() {
            return Ok(());
        }
        let kp = self.advance_key_pos(GKCRYPT_BLOCK_SIZE);
        let Some(ref crypt) = self.gkcrypt_local else { return Ok(()); };
        let pkt = build_congestion_packet(received, lost, crypt, kp);
        let _ = self.sock.send(&pkt).await;
        Ok(())
    }

    async fn send_feedback_history(&mut self, seq_num: u16, event_count: u8, payload: &[u8]) -> Result<()> {
        if self.gkcrypt_local.is_none() || event_count == 0 || payload.is_empty() {
            return Ok(());
        }
        let mut pkt = vec![0u8; 12 + payload.len()];
        pkt[0] = PKT_FEEDBACK_HISTORY;
        pkt[1..3].copy_from_slice(&seq_num.to_be_bytes());
        pkt[3] = event_count.saturating_sub(1);
        pkt[12..].copy_from_slice(payload);

        let kp = self.advance_key_pos(payload.len() + GKCRYPT_BLOCK_SIZE);
        let Some(ref crypt) = self.gkcrypt_local else { return Ok(()); };
        crypt.crypt_in_place(kp + GKCRYPT_BLOCK_SIZE as u64, &mut pkt[12..]);
        pkt[4..8].copy_from_slice(&(kp as u32).to_be_bytes());
        pkt[8..12].fill(0);
        let mac = crypt.gmac(kp, &pkt);
        pkt[8..12].copy_from_slice(&mac);
        self.sock.send(&pkt).await?;
        Ok(())
    }
}

pub fn make_ws_json_frame(val: &serde_json::Value) -> Vec<u8> {
    let s = val.to_string();
    let mut out = Vec::with_capacity(1 + s.len());
    out.push(0x03);
    out.extend_from_slice(s.as_bytes());
    out
}

pub fn make_ws_video_frame(is_key: bool, pts_us: u32, annex_b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(6 + annex_b.len());
    out.push(0x01);
    out.push(if is_key { 1 } else { 0 });
    out.extend_from_slice(&pts_us.to_le_bytes());
    out.extend_from_slice(annex_b);
    out
}

pub fn make_ws_audio_frame(pts_us: u32, opus: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + opus.len());
    out.push(0x02);
    out.extend_from_slice(&pts_us.to_le_bytes());
    out.extend_from_slice(opus);
    out
}

fn generate_secp256k1_keypair() -> Result<(SecretKey, Vec<u8>)> {
    for _ in 0..16 {
        let mut raw = [0u8; 32];
        for b in &mut raw {
            *b = rand::random::<u8>();
        }
        if let Ok(sk) = SecretKey::from_slice(&raw) {
            let ep = EncodedPoint::from(sk.public_key());
            return Ok((sk, ep.as_bytes().to_vec()));
        }
    }
    Err(anyhow!("Failed to generate secp256k1 keypair"))
}

/// Run the full Takion v9 streaming loop on UDP 9296 until stopped or disconnected.
pub async fn run_takion_stream(
    host_ip: Ipv4Addr,
    session_id: String,
    rpcrypt: RpCrypt,
    profile: StreamVideoProfile,
    server_type: u8,
    stop: Arc<AtomicBool>,
    ds4_shared: Arc<Mutex<Ds4State>>,
    input_notify: Arc<tokio::sync::Notify>,
    mut cmd_rx: mpsc::UnboundedReceiver<TakionCommand>,
    ws_tx: broadcast::Sender<Arc<Vec<u8>>>,
    cached_video_header: Arc<Mutex<Option<(u32, u32, Vec<u8>)>>>,
) -> Result<()> {
    let sock = UdpSocket::bind(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0))).await?;
    tune_udp_socket_buffers(&sock);
    sock.connect(SocketAddr::V4(SocketAddrV4::new(host_ip, TAKION_PORT))).await?;

    let tag_local = rand::random::<u32>().max(1);
    let mut tr = TakionTransport {
        sock,
        tag_local,
        tag_remote: 0,
        seq_local: tag_local,
        key_pos_local: 0,
        gkcrypt_local: None,
        gkcrypt_remote: None,
        key_state_remote: KeyPosState::default(),
    };

    // 1. Takion INIT -> INIT_ACK
    let mut cookie = [0u8; TAKION_COOKIE_SIZE];
    let mut init_ok = false;
    let mut rbuf = [0u8; 2048];
    for _ in 0..3 {
        let mut pkt = [0u8; 1 + TAKION_HEADER_SIZE + 16];
        pkt[0] = PKT_CONTROL;
        write_msg_header(&mut pkt[1..17], 0, 0, CHUNK_INIT, 0, 16);
        pkt[17..21].copy_from_slice(&tr.tag_local.to_be_bytes());
        pkt[21..25].copy_from_slice(&TAKION_A_RWND.to_be_bytes());
        pkt[25..27].copy_from_slice(&TAKION_STREAMS.to_be_bytes());
        pkt[27..29].copy_from_slice(&TAKION_STREAMS.to_be_bytes());
        pkt[29..33].copy_from_slice(&tr.seq_local.to_be_bytes());
        tr.sock.send(&pkt).await?;

        if let Ok(Ok(n)) = tokio::time::timeout(Duration::from_secs(3), tr.sock.recv(&mut rbuf)).await {
            if n >= 1 + TAKION_HEADER_SIZE + 16 + TAKION_COOKIE_SIZE
                && rbuf[0] == PKT_CONTROL
                && rbuf[13] == CHUNK_INIT_ACK
            {
                let pl = &rbuf[17..];
                tr.tag_remote = u32::from_be_bytes([pl[0], pl[1], pl[2], pl[3]]);
                cookie.copy_from_slice(&pl[16..16 + TAKION_COOKIE_SIZE]);
                if tr.tag_remote != 0 {
                    init_ok = true;
                    break;
                }
            }
        }
    }
    if !init_ok {
        return Err(anyhow!("Takion UDP 9296 handshake failed (no INIT_ACK from PS4)"));
    }

    // 2. Takion COOKIE -> COOKIE_ACK
    let mut cookie_ok = false;
    for _ in 0..3 {
        let mut pkt = [0u8; 1 + TAKION_HEADER_SIZE + TAKION_COOKIE_SIZE];
        pkt[0] = PKT_CONTROL;
        write_msg_header(&mut pkt[1..17], tr.tag_remote, 0, CHUNK_COOKIE, 0, TAKION_COOKIE_SIZE);
        pkt[17..17 + TAKION_COOKIE_SIZE].copy_from_slice(&cookie);
        tr.sock.send(&pkt).await?;

        if let Ok(Ok(n)) = tokio::time::timeout(Duration::from_secs(3), tr.sock.recv(&mut rbuf)).await {
            if n >= 1 + TAKION_HEADER_SIZE && rbuf[0] == PKT_CONTROL && rbuf[13] == CHUNK_COOKIE_ACK {
                cookie_ok = true;
                break;
            }
        }
    }
    if !cookie_ok {
        return Err(anyhow!("Takion UDP 9296 handshake failed (no COOKIE_ACK from PS4)"));
    }

    // 3. Send BIG payload (LaunchSpec + secp256k1 ECDH pubkey + HMAC-SHA256 sig)
    let mut handshake_key = [0u8; 16];
    for b in &mut handshake_key {
        *b = rand::random::<u8>();
    }
    let (sk, local_pub) = generate_secp256k1_keypair()?;
    type HmacSha256 = Hmac<Sha256>;
    let mut mac = <HmacSha256 as Mac>::new_from_slice(&handshake_key).expect("hmac");
    mac.update(&local_pub);
    let local_sig = mac.finalize().into_bytes().to_vec();

    let mtu = 1454u32;
    let ls_json = build_launch_spec_json(&profile, mtu, 1, &handshake_key);
    let mut ls_plain = ls_json.into_bytes();
    ls_plain.push(0); // trailing NUL expected by PS4
    let zeros = vec![0u8; ls_plain.len()];
    let mut ls_enc = rpcrypt.encrypt(0, &zeros);
    for (a, b) in ls_enc.iter_mut().zip(ls_plain.iter()) {
        *a ^= *b;
    }
    let ls_b64 = base64::engine::general_purpose::STANDARD.encode(&ls_enc);
    let big_pb = pb_encode_big(&session_id, &ls_b64, &local_pub, &local_sig);

    let max_chunk = (mtu as usize).saturating_sub(76).max(512);
    if big_pb.len() <= max_chunk {
        tr.send_data(1, 1, &big_pb, false).await?;
    } else {
        let mut off = 0;
        let mut first = true;
        while off < big_pb.len() {
            let take = max_chunk.min(big_pb.len() - off);
            let is_last = off + take >= big_pb.len();
            tr.send_data(if is_last { 1 } else { 0 }, 1, &big_pb[off..off + take], !first).await?;
            off += take;
            first = false;
        }
    }

    // 4. Receive BANG + STREAMINFO -> initialize GKCrypt & emit config
    let mut bang_done = false;
    let mut stream_info: Option<DecodedStreamInfo> = None;
    let mut early_stream_info: Option<Vec<u8>> = None;
    let setup_deadline = Instant::now() + Duration::from_secs(8);

    while (!bang_done || stream_info.is_none()) && Instant::now() < setup_deadline && !stop.load(Ordering::Relaxed) {
        let n = match tokio::time::timeout(Duration::from_millis(500), tr.sock.recv(&mut rbuf)).await {
            Ok(Ok(n)) if n > 0 => n,
            Ok(Err(e)) => return Err(anyhow!("Takion setup recv error: {e}")),
            _ => continue,
        };
        let pkt = &mut rbuf[..n];
        if let Some(ref gc_r) = tr.gkcrypt_remote {
            if verify_remote_mac(pkt, gc_r, &mut tr.key_state_remote).is_err() {
                continue;
            }
        }
        if (pkt[0] & 0x0f) != PKT_CONTROL || n < 1 + TAKION_HEADER_SIZE {
            continue;
        }
        let chunk_type = pkt[13];
        if chunk_type != CHUNK_DATA || n < 1 + TAKION_HEADER_SIZE + 9 {
            continue;
        }
        let seq_remote = u32::from_be_bytes([pkt[17], pkt[18], pkt[19], pkt[20]]);
        let data_type = pkt[25];
        let payload = pkt[26..n].to_vec();
        let _ = tr.send_data_ack(seq_remote).await;

        if data_type != DATA_TYPE_PROTOBUF {
            continue;
        }
        if let Some(reason) = pb_decode_disconnect_reason(&payload) {
            return Err(anyhow!("PS4 disconnected during stream setup: {reason}"));
        }
        if !bang_done {
            if let Some(bang) = pb_decode_bang(&payload) {
                if !bang.version_accepted || !bang.encrypted_key_accepted {
                    return Err(anyhow!("PS4 rejected Takion session parameters (BANG)"));
                }
                let remote_pk = PublicKey::from_sec1_bytes(&bang.ecdh_pub_key)
                    .map_err(|_| anyhow!("Invalid PS4 secp256k1 public key in BANG"))?;
                let shared = diffie_hellman(sk.to_nonzero_scalar(), remote_pk.as_affine());
                let mut ecdh_secret = [0u8; 32];
                ecdh_secret.copy_from_slice(shared.raw_secret_bytes().as_slice());

                tr.gkcrypt_local = Some(GkCrypt::new(2, &handshake_key, &ecdh_secret));
                tr.gkcrypt_remote = Some(GkCrypt::new(3, &handshake_key, &ecdh_secret));
                bang_done = true;

                if let Some(early) = early_stream_info.take() {
                    stream_info = pb_decode_stream_info(&early);
                }
            } else if pb_decode_stream_info(&payload).is_some() {
                early_stream_info = Some(payload);
            }
        } else if stream_info.is_none() {
            stream_info = pb_decode_stream_info(&payload);
        }
    }

    let si = stream_info.ok_or_else(|| anyhow!("Timed out waiting for PS4 StreamInfo (SPS/PPS + Opus config)"))?;
    // Send STREAMINFOACK + CONTROLLERCONNECTION (DualShock 4) + Mic StreamInfo
    tr.send_data(1, 9, &pb_encode_streaminfo_ack(), false).await?;
    tr.send_data(1, 1, &pb_encode_controller_connection(), false).await?;
    tr.send_data(1, 1, &pb_encode_mic_streaminfo(), false).await?;

    let mut active_profile_idx: Option<usize> = None;
    let first_res = si.resolutions.first();
    let mut cur_w = first_res.map(|r| r.width).unwrap_or(profile.width);
    let mut cur_h = first_res.map(|r| r.height).unwrap_or(profile.height);
    if let Some(r0) = first_res {
        if let Ok(mut g) = cached_video_header.lock() {
            *g = Some((r0.width, r0.height, r0.video_header.clone()));
        }
    }

    let _ = ws_tx.send(Arc::new(make_ws_json_frame(&json!({
        "type": "config",
        "width": cur_w,
        "height": cur_h,
        "fps": profile.fps,
        "bitrateKbps": profile.bitrate_kbps,
        "audioRate": si.audio_rate,
        "audioChannels": si.audio_channels,
        "serverType": if server_type == 1 { "PS4 Pro" } else { "PS4" },
    }))));

    // 5. High-frequency main loop: UDP AV recv + 120 Hz DS4 input + 1 Hz Heartbeat + 2 Hz Telemetry
    let start_instant = Instant::now();
    let mut hb_interval = tokio::time::interval(Duration::from_millis(1000));
    let mut input_interval = tokio::time::interval(Duration::from_millis(8)); // ~125 Hz baseline + instant notify
    let mut congestion_interval = tokio::time::interval(Duration::from_millis(200));
    let mut telem_interval = tokio::time::interval(Duration::from_millis(500));

    let mut last_ds4 = Ds4State::default();
    let mut fb_state_seq: u16 = 0;
    let mut fb_hist_seq: u16 = 0;
    let mut hist_ring: VecDeque<Vec<u8>> = VecDeque::with_capacity(16);
    let mut idle_ticks: u32 = 0;

    let mut frames_window: VecDeque<FrameAssembly> = VecDeque::with_capacity(6);
    let mut last_complete_frame: Option<u16> = None;
    let mut seen_audio_frames: HashMap<u16, ()> = HashMap::new();
    let mut audio_ring: VecDeque<u16> = VecDeque::with_capacity(64);
    let mut frames_in_window: u32 = 0;
    let mut bytes_in_window: u64 = 0;
    let mut frames_dropped_window: u32 = 0;
    let mut cong_rx_units: u16 = 0;
    let mut cong_lost_units: u16 = 0;
    let mut frames_total: u64 = 0;
    let mut last_idr_req = Instant::now() - Duration::from_secs(2);

    while !stop.load(Ordering::Relaxed) {
        tokio::select! {
            recv = tr.sock.recv(&mut rbuf) => {
                let first_n = match recv {
                    Ok(n) if n > 0 => n,
                    Ok(_) => continue,
                    Err(_) => break,
                };
                // Burst drain up to 8 queued UDP packets so input_notify & timers are never starved
                let mut pkt_idx = 0usize;
                let mut cur_n = first_n;
                loop {
                    let n = cur_n;
                    bytes_in_window += n as u64;
                    let pkt = &mut rbuf[..n];
                    if let Some(gc_r) = tr.gkcrypt_remote.clone() {
                        if verify_remote_mac(pkt, &gc_r, &mut tr.key_state_remote).is_ok() {
                            let base_type = pkt[0] & 0x0f;
                            match base_type {
                                PKT_CONTROL => {
                                    if n >= 1 + TAKION_HEADER_SIZE {
                                        let chunk_type = pkt[13];
                                        if chunk_type == CHUNK_DATA && n >= 1 + TAKION_HEADER_SIZE + 9 {
                                            let seq_remote = u32::from_be_bytes([pkt[17], pkt[18], pkt[19], pkt[20]]);
                                            let data_type = pkt[25];
                                            let payload = pkt[26..n].to_vec();
                                            let _ = tr.send_data_ack(seq_remote).await;
                                            if data_type == DATA_TYPE_RUMBLE && payload.len() >= 3 {
                                                let _ = ws_tx.send(Arc::new(make_ws_json_frame(&json!({
                                                    "type": "rumble",
                                                    "left": payload[1],
                                                    "right": payload[2],
                                                }))));
                                            } else if data_type == DATA_TYPE_PROTOBUF {
                                                if let Some(reason) = pb_decode_disconnect_reason(&payload) {
                                                    let _ = ws_tx.send(Arc::new(make_ws_json_frame(&json!({
                                                        "type": "disconnected",
                                                        "reason": reason,
                                                    }))));
                                                    stop.store(true, Ordering::SeqCst);
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                }
                                PKT_VIDEO => {
                                    let uses_nalu = ((pkt[0] >> 4) & 1) != 0;
                                    let hdr_min = 1 + 0x11 + 3 + if uses_nalu { 3 } else { 0 };
                                    if n > hdr_min {
                                        let av = &pkt[1..];
                                        let frame_idx = u16::from_be_bytes([av[2], av[3]]);
                                        let d2 = u32::from_be_bytes([av[4], av[5], av[6], av[7]]);
                                        let unit_idx = ((d2 >> 0x15) & 0x7ff) as usize;
                                        let units_total = (((d2 >> 0x0a) & 0x7ff) + 1) as usize;
                                        let units_fec = (d2 & 0x3ff) as usize;
                                        let kp_low = u32::from_be_bytes([av[0x0d], av[0x0e], av[0x0f], av[0x10]]);
                                        let key_pos = tr.key_state_remote.request_pos(kp_low, true);
                                        let adaptive_idx = (av[0x11 + 2] >> 5) as usize;

                                        let mut data = pkt[hdr_min..n].to_vec();
                                        gc_r.crypt_in_place(key_pos + GKCRYPT_BLOCK_SIZE as u64, &mut data);
                                        cong_rx_units = cong_rx_units.saturating_add(1);

                                        let is_stale = last_complete_frame
                                            .map(|lcf| (frame_idx.wrapping_sub(lcf) as i16) <= 0)
                                            .unwrap_or(false);
                                        if !is_stale {
                                            let pos = match frames_window.iter().position(|f| f.frame_index == frame_idx) {
                                                Some(idx) => idx,
                                                None => {
                                                    if frames_window.len() >= 6 {
                                                        let evicted = frames_window.pop_front().unwrap();
                                                        let miss_u = evicted.source_units.saturating_sub(evicted.received_source) as u16;
                                                        cong_lost_units = cong_lost_units.saturating_add(miss_u.max(1));
                                                        frames_dropped_window += 1;
                                                        let bad_start = last_complete_frame.map(|f| f.wrapping_add(1)).unwrap_or(evicted.frame_index);
                                                        let _ = tr.send_data(1, 2, &pb_encode_corrupt_frame(bad_start, evicted.frame_index), false).await;
                                                        if last_idr_req.elapsed() > Duration::from_millis(500) {
                                                            last_idr_req = Instant::now();
                                                            let _ = tr.send_data(1, 2, &pb_encode_idr_request(), false).await;
                                                        }
                                                    }
                                                    frames_window.push_back(FrameAssembly::new(frame_idx, units_total, units_fec, adaptive_idx));
                                                    frames_window.len() - 1
                                                }
                                            };
                                            let completed = frames_window[pos].put(unit_idx, &data);
                                            if completed {
                                                let cf = frames_window.remove(pos).unwrap();
                                                let cf_idx = cf.frame_index;
                                                let cf_adap = cf.adaptive_idx;
                                                frames_window.retain(|f| (f.frame_index.wrapping_sub(cf_idx) as i16) > 0);
                                                if let Some(raw_h264) = cf.assemble() {
                                                    let prof_changed = active_profile_idx != Some(cf_adap);
                                                    let is_key = h264_is_keyframe(&raw_h264);
                                                    let mut payload_out = Vec::with_capacity(raw_h264.len() + 128);
                                                    if let Some(res) = si.resolutions.get(cf_adap).or_else(|| si.resolutions.first()) {
                                                        if prof_changed {
                                                            active_profile_idx = Some(cf_adap);
                                                            cur_w = res.width;
                                                            cur_h = res.height;
                                                            if let Ok(mut g) = cached_video_header.lock() {
                                                                *g = Some((res.width, res.height, res.video_header.clone()));
                                                            }
                                                            let _ = ws_tx.send(Arc::new(make_ws_json_frame(&json!({
                                                                "type": "resize",
                                                                "width": cur_w,
                                                                "height": cur_h,
                                                            }))));
                                                        }
                                                        if is_key || prof_changed {
                                                            payload_out.extend_from_slice(&res.video_header);
                                                        }
                                                    }
                                                    payload_out.extend_from_slice(&raw_h264);
                                                    let pts_us = start_instant.elapsed().as_micros() as u32;
                                                    let _ = ws_tx.send(Arc::new(make_ws_video_frame(is_key || prof_changed, pts_us, &payload_out)));
                                                    last_complete_frame = Some(cf_idx);
                                                    frames_in_window += 1;
                                                    frames_total += 1;
                                                } else {
                                                    frames_dropped_window += 1;
                                                    cong_lost_units = cong_lost_units.saturating_add(1);
                                                    let bad_start = last_complete_frame.map(|f| f.wrapping_add(1)).unwrap_or(cf_idx);
                                                    let _ = tr.send_data(1, 2, &pb_encode_corrupt_frame(bad_start, cf_idx), false).await;
                                                    if last_idr_req.elapsed() > Duration::from_millis(500) {
                                                        last_idr_req = Instant::now();
                                                        let _ = tr.send_data(1, 2, &pb_encode_idr_request(), false).await;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                PKT_AUDIO => {
                                    let uses_nalu = ((pkt[0] >> 4) & 1) != 0;
                                    let hdr_min = 1 + 0x11 + 1 + if uses_nalu { 3 } else { 0 };
                                    if n > hdr_min {
                                        let av = &pkt[1..];
                                        let codec = av[8];
                                        if codec == 5 {
                                            let frame_idx = u16::from_be_bytes([av[2], av[3]]);
                                            let d2 = u32::from_be_bytes([av[4], av[5], av[6], av[7]]);
                                            let units_total = (((d2 >> 0x10) & 0xff) + 1) as usize;
                                            let fec_word = (d2 & 0xffff) as u16;
                                            let unit_size = (fec_word >> 8) as usize;
                                            let src_units = (fec_word & 0x0f) as usize;
                                            let fec_units = ((fec_word >> 4) & 0x0f) as usize;
                                            let kp_low = u32::from_be_bytes([av[0x0d], av[0x0e], av[0x0f], av[0x10]]);
                                            let key_pos = tr.key_state_remote.request_pos(kp_low, true);
                                            let mut data = pkt[hdr_min..n].to_vec();
                                            gc_r.crypt_in_place(key_pos + GKCRYPT_BLOCK_SIZE as u64, &mut data);
                                            if unit_size > 0 && src_units + fec_units == units_total && data.len() == unit_size * units_total {
                                                let pts_us = start_instant.elapsed().as_micros() as u32;
                                                for i in 0..src_units {
                                                    let fidx = frame_idx.wrapping_add(i as u16);
                                                    if seen_audio_frames.contains_key(&fidx) { continue; }
                                                    seen_audio_frames.insert(fidx, ());
                                                    audio_ring.push_back(fidx);
                                                    if audio_ring.len() > 48 {
                                                        if let Some(old) = audio_ring.pop_front() {
                                                            seen_audio_frames.remove(&old);
                                                        }
                                                    }
                                                    let slice = &data[i * unit_size..(i + 1) * unit_size];
                                                    let _ = ws_tx.send(Arc::new(make_ws_audio_frame(pts_us, slice)));
                                                }
                                            }
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    pkt_idx += 1;
                    if pkt_idx >= 8 || stop.load(Ordering::Relaxed) {
                        break;
                    }
                    match tr.sock.try_recv(&mut rbuf) {
                        Ok(next_n) if next_n > 0 => cur_n = next_n,
                        _ => break,
                    }
                }
            }
            _ = input_notify.notified() => {
                let now_state = ds4_shared.lock().map(|g| *g).unwrap_or_default();
                let evs = diff_ds4_history_events(&last_ds4, &now_state);
                if !evs.is_empty() {
                    for ev in evs {
                        hist_ring.push_front(ev);
                        if hist_ring.len() > 8 { hist_ring.pop_back(); }
                    }
                    let mut hist_buf = Vec::with_capacity(64);
                    for ev in &hist_ring { hist_buf.extend_from_slice(ev); }
                    fb_hist_seq = fb_hist_seq.wrapping_add(1);
                    let _ = tr.send_feedback_history(fb_hist_seq, hist_ring.len() as u8, &hist_buf).await;
                }
                fb_state_seq = fb_state_seq.wrapping_add(1);
                let _ = tr.send_feedback_state(fb_state_seq, &now_state).await;
                last_ds4 = now_state;
            }
            _ = input_interval.tick() => {
                let now_state = ds4_shared.lock().map(|g| *g).unwrap_or_default();
                let evs = diff_ds4_history_events(&last_ds4, &now_state);
                if !evs.is_empty() {
                    for ev in evs {
                        hist_ring.push_front(ev);
                        if hist_ring.len() > 8 {
                            hist_ring.pop_back();
                        }
                    }
                    let mut hist_buf = Vec::with_capacity(64);
                    for ev in &hist_ring {
                        hist_buf.extend_from_slice(ev);
                    }
                    fb_hist_seq = fb_hist_seq.wrapping_add(1);
                    let _ = tr.send_feedback_history(fb_hist_seq, hist_ring.len() as u8, &hist_buf).await;
                }
                let analog_changed = now_state.lx != last_ds4.lx
                    || now_state.ly != last_ds4.ly
                    || now_state.rx != last_ds4.rx
                    || now_state.ry != last_ds4.ry;
                idle_ticks = idle_ticks.wrapping_add(1);
                if analog_changed || idle_ticks % 20 == 0 {
                    fb_state_seq = fb_state_seq.wrapping_add(1);
                    let _ = tr.send_feedback_state(fb_state_seq, &now_state).await;
                }
                last_ds4 = now_state;
            }
            _ = congestion_interval.tick() => {
                if cong_rx_units > 0 || cong_lost_units > 0 {
                    let _ = tr.send_congestion(cong_rx_units, cong_lost_units).await;
                    cong_rx_units = 0;
                    cong_lost_units = 0;
                }
            }
            _ = hb_interval.tick() => {
                let _ = tr.send_data(1, 1, &pb_encode_heartbeat(), false).await;
            }
            _ = telem_interval.tick() => {
                let fps = (frames_in_window as f32) * 2.0;
                let kbps = ((bytes_in_window * 8 * 2) / 1000) as u32;
                let denom = (frames_in_window + frames_dropped_window).max(1) as f32;
                let loss = (frames_dropped_window as f32 * 100.0) / denom;
                let _ = ws_tx.send(Arc::new(make_ws_json_frame(&json!({
                    "type": "telemetry",
                    "width": cur_w,
                    "height": cur_h,
                    "fps": (fps * 10.0).round() / 10.0,
                    "bitrateKbps": kbps,
                    "lossPct": (loss * 10.0).round() / 10.0,
                    "framesTotal": frames_total,
                    "serverType": if server_type == 1 { "PS4 Pro" } else { "PS4" },
                }))));
                frames_in_window = 0;
                bytes_in_window = 0;
                frames_dropped_window = 0;
            }
            cmd = cmd_rx.recv() => {
                match cmd {
                    Some(TakionCommand::RequestIdr) => {
                        let _ = tr.send_data(1, 2, &pb_encode_idr_request(), false).await;
                    }
                    Some(TakionCommand::Stop) | None => break,
                }
            }
        }
    }

    let _ = tr.send_data(1, 1, &pb_encode_disconnect("Client Disconnecting"), false).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stream_video_profile_presets_and_cas_targets() {
        assert_eq!(StreamVideoProfile::normalize_preset("2k"), "1440p");
        assert_eq!(StreamVideoProfile::normalize_preset("2,5K"), "1600p");
        assert_eq!(StreamVideoProfile::normalize_preset("2.5k"), "1600p");
        assert_eq!(StreamVideoProfile::normalize_preset("3K"), "1800p");
        assert_eq!(StreamVideoProfile::normalize_preset("4k"), "2160p");

        assert_eq!(StreamVideoProfile::target_dimensions("1080p"), (1920, 1080));
        assert_eq!(StreamVideoProfile::target_dimensions("1440p"), (2560, 1440));
        assert_eq!(StreamVideoProfile::target_dimensions("1600p"), (2844, 1600));
        assert_eq!(StreamVideoProfile::target_dimensions("1800p"), (3200, 1800));
        assert_eq!(StreamVideoProfile::target_dimensions("2160p"), (3840, 2160));

        // High-refresh client presets (90/120/144) safely negotiate 60 FPS native capture with PS4/PS4 Pro
        for fps in [60u8, 90, 120, 144] {
            let p4k = StreamVideoProfile::from_preset("2160p", fps, 0);
            assert_eq!((p4k.width, p4k.height, p4k.fps, p4k.bitrate_kbps), (1920, 1080, 60, 40000));
        }
        let p30 = StreamVideoProfile::from_preset("1080p", 30, 60000);
        assert_eq!((p30.width, p30.height, p30.fps, p30.bitrate_kbps), (1920, 1080, 30, 50000));
        let p720 = StreamVideoProfile::from_preset("720p", 60, 0);
        assert_eq!((p720.width, p720.height, p720.fps, p720.bitrate_kbps), (1280, 720, 60, 12000));
    }

    #[test]
    fn test_frame_assembly_xor_and_rs_fec_recovery() {
        let s0 = vec![0x11, 0x22, 0x33, 0x44];
        let s1 = vec![0x55, 0x66, 0x77, 0x88];
        let s2 = vec![0xAA, 0xBB, 0xCC, 0xDD];
        let s3 = vec![0x01, 0x02, 0x03, 0x04];
        let srcs = [&s0, &s1, &s2, &s3];
        let mut p0 = vec![0u8; 4];
        let mut p1 = vec![0u8; 4];
        for (i, s) in srcs.iter().enumerate() {
            for b in 0..4 {
                p0[b] ^= gf_mul(fec_cauchy_coeff(0, i, 4), s[b]);
                p1[b] ^= gf_mul(fec_cauchy_coeff(1, i, 4), s[b]);
            }
        }
        // Single-packet loss (XOR fast path)
        let mut fa1 = FrameAssembly::new(10, 6, 2, 0);
        assert!(!fa1.put(0, &s0));
        assert!(!fa1.put(2, &s2));
        assert!(!fa1.put(3, &s3));
        assert!(fa1.put(4, &p0));
        let out1 = fa1.assemble().expect("xor recovery must succeed");
        assert_eq!(out1, [&s0[..], &s1[..], &s2[..], &s3[..]].concat());

        // Double-packet loss (GF(2^8) Cauchy RS recovery)
        let mut fa2 = FrameAssembly::new(11, 6, 2, 0);
        assert!(!fa2.put(0, &s0));
        assert!(!fa2.put(3, &s3));
        assert!(!fa2.put(4, &p0));
        assert!(fa2.put(5, &p1));
        let out2 = fa2.assemble().expect("cauchy rs 2-loss recovery must succeed");
        assert_eq!(out2, [&s0[..], &s1[..], &s2[..], &s3[..]].concat());
    }

    #[test]
    fn test_congestion_packet_gmac_roundtrip() {
        let hs = [0x42u8; 16];
        let ecdh = [0x77u8; 32];
        let crypt = GkCrypt::new(2, &hs, &ecdh);
        let mut pkt = build_congestion_packet(120, 3, &crypt, 0x100);
        let mut ks = KeyPosState::default();
        let verified_kp = verify_remote_mac(&mut pkt, &crypt, &mut ks)
            .expect("congestion packet must satisfy verify_remote_mac");
        assert_eq!(verified_kp, 0x100);
        assert_eq!(u16::from_be_bytes([pkt[3], pkt[4]]), 120);
        assert_eq!(u16::from_be_bytes([pkt[5], pkt[6]]), 3);
    }
}
