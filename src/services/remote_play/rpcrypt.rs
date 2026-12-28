//! Standard PS4 Remote Play RP-Crypt layer (FW < 8.0 `pre10` and FW >= 8.0 `PS4_10`).
use aes::cipher::{BlockEncrypt, KeyInit};
use aes::Aes128;
use hmac::{Hmac, Mac};
use sha2::Sha256;

use super::rpcrypt_tables::{KEYS_A_PS4, KEYS_B_PS4, PS4_KEYS_0, PS4_KEYS_1};

pub const RPCRYPT_KEY_SIZE: usize = 16;

const ECHO_A_PRE10: [u8; 16] = [
    0x01, 0x49, 0x87, 0x9b, 0x65, 0x39, 0x8b, 0x39, 0x4b, 0x3a, 0x8d, 0x48, 0xc3, 0x0a, 0xef, 0x51,
];
const ECHO_B: [u8; 16] = [
    0xe1, 0xec, 0x9c, 0x3a, 0xdd, 0xbd, 0x08, 0x85, 0xfc, 0x0e, 0x1d, 0x78, 0x90, 0x32, 0xc0, 0x04,
];
const REGIST_AES_KEY_PRE10: [u8; 16] = [
    0x3f, 0x1c, 0xc4, 0xb6, 0xdc, 0xbb, 0x3e, 0xcc, 0x50, 0xba, 0xed, 0xef, 0x97, 0x34, 0xc7, 0xc9,
];
const HMAC_KEY_PS4_10: [u8; 16] = [
    0x20, 0xd6, 0x6f, 0x59, 0x04, 0xea, 0x7c, 0x14, 0xe5, 0x57, 0xff, 0xc5, 0x2e, 0x48, 0x8a, 0xc8,
];
const HMAC_KEY_PS4_PRE10: [u8; 16] = [
    0xac, 0x07, 0x88, 0x83, 0xc8, 0x3a, 0x1f, 0xe8, 0x11, 0x46, 0x3a, 0xf3, 0x9e, 0xe3, 0xe3, 0x77,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RpTarget {
    Ps4_8,
    Ps4_9,
    Ps4_10,
}

impl RpTarget {
    pub fn rp_version_str(self) -> &'static str {
        match self {
            RpTarget::Ps4_8 => "8.0",
            RpTarget::Ps4_9 => "9.0",
            RpTarget::Ps4_10 => "10.0",
        }
    }

    pub fn is_pre10(self) -> bool {
        matches!(self, RpTarget::Ps4_8 | RpTarget::Ps4_9)
    }

    pub fn from_rp_version(s: &str) -> Option<Self> {
        match s.trim() {
            "8.0" => Some(RpTarget::Ps4_8),
            "9.0" | "5.0" => Some(RpTarget::Ps4_9),
            "10.0" => Some(RpTarget::Ps4_10),
            _ => None,
        }
    }

    pub fn from_system_version(sys_ver: &str) -> Self {
        let digits: String = sys_ver.chars().filter(|c| c.is_ascii_digit()).collect();
        let num = digits.parse::<u64>().unwrap_or(0);
        if num >= 8_000_000 || num == 0 {
            RpTarget::Ps4_10
        } else if num >= 7_000_000 {
            RpTarget::Ps4_9
        } else {
            RpTarget::Ps4_8
        }
    }
}

#[derive(Debug, Clone)]
pub struct RpCrypt {
    pub target: RpTarget,
    pub bright: [u8; RPCRYPT_KEY_SIZE],
    pub ambassador: [u8; RPCRYPT_KEY_SIZE],
}

impl RpCrypt {
    pub fn init_auth(target: RpTarget, nonce: &[u8; 16], morning: &[u8; 16]) -> Self {
        let mut bright = [0u8; 16];
        let mut ambassador = [0u8; 16];
        if target.is_pre10() {
            for i in 0..16 {
                let mut v = nonce[i].wrapping_sub(i as u8).wrapping_sub(0x27);
                v ^= ECHO_A_PRE10[i];
                ambassador[i] = v;

                let mut b = morning[i].wrapping_sub(i as u8).wrapping_add(0x34);
                b ^= ECHO_B[i];
                b ^= nonce[i];
                bright[i] = b;
            }
        } else {
            let off_a = ((nonce[0] >> 3) as usize) * 0x70;
            let off_b = ((nonce[7] >> 3) as usize) * 0x70;
            for i in 0..16 {
                let v = nonce[i].wrapping_add(0x36).wrapping_add(i as u8) ^ KEYS_A_PS4[off_a + i];
                ambassador[i] = v;

                let b = (KEYS_B_PS4[off_b + i] ^ morning[i])
                    .wrapping_add(0x21)
                    .wrapping_add(i as u8)
                    ^ nonce[i];
                bright[i] = b;
            }
        }
        Self { target, bright, ambassador }
    }

    pub fn init_regist_pre10(ambassador: &[u8; 16], pin: u32) -> Self {
        let mut bright = REGIST_AES_KEY_PRE10;
        let pb = pin.to_be_bytes();
        bright[0] ^= pb[0];
        bright[1] ^= pb[1];
        bright[2] ^= pb[2];
        bright[3] ^= pb[3];
        Self {
            target: RpTarget::Ps4_9,
            bright,
            ambassador: *ambassador,
        }
    }

    pub fn init_regist_ps4_10(ambassador: &[u8; 16], key_0_off: usize, pin: u32) -> Self {
        let off = key_0_off & 0x1f;
        let mut bright = [0u8; 16];
        for i in 0..16 {
            bright[i] = PS4_KEYS_0[i * 0x20 + off];
        }
        let pb = pin.to_be_bytes();
        bright[12] ^= pb[0];
        bright[13] ^= pb[1];
        bright[14] ^= pb[2];
        bright[15] ^= pb[3];
        Self {
            target: RpTarget::Ps4_10,
            bright,
            ambassador: *ambassador,
        }
    }

    pub fn aeropause_pre10(ambassador: &[u8; 16]) -> [u8; 16] {
        let mut out = [0u8; 16];
        for i in 0..16 {
            out[i] = ambassador[i].wrapping_sub(i as u8).wrapping_sub(0x29) ^ ECHO_B[i];
        }
        out
    }

    pub fn aeropause_ps4_10(key_1_off: usize, ambassador: &[u8; 16]) -> [u8; 16] {
        let off = key_1_off & 0x1f;
        let mut out = [0u8; 16];
        for i in 0..16 {
            let k = PS4_KEYS_1[i * 0x20 + off];
            out[i] = (ambassador[i] ^ k).wrapping_add(0x29).wrapping_add(i as u8);
        }
        out
    }

    fn hmac_key(&self) -> &'static [u8; 16] {
        if self.target.is_pre10() {
            &HMAC_KEY_PS4_PRE10
        } else {
            &HMAC_KEY_PS4_10
        }
    }

    pub fn generate_iv(&self, counter: u64) -> [u8; 16] {
        type HmacSha256 = Hmac<Sha256>;
        let mut buf = [0u8; 24];
        buf[..16].copy_from_slice(&self.ambassador);
        buf[16..24].copy_from_slice(&counter.to_be_bytes());
        let mut mac = <HmacSha256 as Mac>::new_from_slice(self.hmac_key()).expect("hmac key");
        mac.update(&buf);
        let digest = mac.finalize().into_bytes();
        let mut iv = [0u8; 16];
        iv.copy_from_slice(&digest[..16]);
        iv
    }

    pub fn encrypt(&self, counter: u64, input: &[u8]) -> Vec<u8> {
        let iv = self.generate_iv(counter);
        aes_128_cfb128(&self.bright, &iv, input, true)
    }

    pub fn decrypt(&self, counter: u64, input: &[u8]) -> Vec<u8> {
        let iv = self.generate_iv(counter);
        aes_128_cfb128(&self.bright, &iv, input, false)
    }
}

/// NIST SP 800-38A AES-128-CFB-128 (bit-exact with OpenSSL `EVP_aes_128_cfb128`).
pub fn aes_128_cfb128(key: &[u8; 16], iv: &[u8; 16], input: &[u8], encrypt: bool) -> Vec<u8> {
    let cipher = Aes128::new_from_slice(key).expect("aes-128 key");
    let mut out = vec![0u8; input.len()];
    let mut shift = *iv;
    let mut off = 0;
    while off < input.len() {
        let mut ks = aes::Block::from(shift);
        cipher.encrypt_block(&mut ks);
        let n = (input.len() - off).min(16);
        let mut next_shift = [0u8; 16];
        for i in 0..n {
            let b = input[off + i];
            let x = b ^ ks[i];
            out[off + i] = x;
            next_shift[i] = if encrypt { x } else { b };
        }
        shift = next_shift;
        off += n;
    }
    out
}
