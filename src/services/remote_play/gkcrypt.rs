//! Takion stream encryption (GKCrypt): AES-128-ECB keystream + 16-byte IV AES-128-GMAC.
use aes::cipher::{BlockEncrypt, KeyInit};
use aes::Aes128;
use ghash::universal_hash::UniversalHash;
use ghash::GHash;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

pub const GKCRYPT_BLOCK_SIZE: usize = 16;
pub const GKCRYPT_GMAC_SIZE: usize = 4;
pub const GKCRYPT_GMAC_KEY_REFRESH_KEY_POS: u64 = 45_000;
pub const GKCRYPT_GMAC_KEY_REFRESH_IV_OFFSET: u64 = 44_910;

#[derive(Debug, Clone)]
pub struct GkCrypt {
    pub index: u8,
    pub key_base: [u8; 16],
    pub iv: [u8; 16],
    pub key_gmac_base: [u8; 16],
}

impl GkCrypt {
    pub fn new(index: u8, handshake_key: &[u8; 16], ecdh_secret: &[u8; 32]) -> Self {
        type HmacSha256 = Hmac<Sha256>;
        let mut data = [0u8; 21];
        data[0] = 1;
        data[1] = index;
        data[2] = 0;
        data[3..19].copy_from_slice(handshake_key);
        data[19] = 1;
        data[20] = 0;

        let mut mac = <HmacSha256 as Mac>::new_from_slice(ecdh_secret).expect("hmac key");
        mac.update(&data);
        let digest = mac.finalize().into_bytes();

        let mut key_base = [0u8; 16];
        let mut iv = [0u8; 16];
        key_base.copy_from_slice(&digest[..16]);
        iv.copy_from_slice(&digest[16..32]);
        let key_gmac_base = gen_gmac_key(0, &key_base, &iv);
        Self {
            index,
            key_base,
            iv,
            key_gmac_base,
        }
    }

    pub fn crypt_in_place(&self, key_pos: u64, buf: &mut [u8]) {
        if buf.is_empty() {
            return;
        }
        let cipher = Aes128::new_from_slice(&self.key_base).expect("aes-128");
        let pad_pre = (key_pos % 16) as usize;
        let mut block_idx = key_pos / 16;
        let mut pos = 0usize;

        while pos < buf.len() {
            let ctr = counter_add(&self.iv, block_idx);
            let mut blk = aes::Block::from(ctr);
            cipher.encrypt_block(&mut blk);
            let start = if pos == 0 { pad_pre } else { 0 };
            let take = (16 - start).min(buf.len() - pos);
            for i in 0..take {
                buf[pos + i] ^= blk[start + i];
            }
            pos += take;
            block_idx = block_idx.wrapping_add(1);
        }
    }

    /// Compute 4-byte truncated AES-128-GMAC with 16-byte IV (NIST SP 800-38D).
    pub fn gmac(&self, key_pos: u64, aad: &[u8]) -> [u8; 4] {
        let iv_cur = counter_add(&self.iv, key_pos / 16);
        let key_index = key_pos.saturating_sub(1) / GKCRYPT_GMAC_KEY_REFRESH_KEY_POS;
        let gmac_key = if key_index == 0 {
            self.key_gmac_base
        } else {
            gen_gmac_key(key_index, &self.key_gmac_base, &self.iv)
        };
        aes_128_gmac_iv16(&gmac_key, &iv_cur, aad)
    }
}

/// Little-endian 128-bit counter addition matching `chiaki_gkcrypt` `counter_add`.
pub fn counter_add(base: &[u8; 16], mut v: u64) -> [u8; 16] {
    let mut out = *base;
    let mut i = 0;
    while i < 16 && v > 0 {
        let r = (base[i] as u64) + v;
        out[i] = (r & 0xff) as u8;
        v = r >> 8;
        i += 1;
    }
    out
}

pub fn gen_gmac_key(index: u64, key_base: &[u8; 16], iv: &[u8; 16]) -> [u8; 16] {
    let mut data = [0u8; 32];
    data[..16].copy_from_slice(key_base);
    let iv_shifted = counter_add(iv, index.wrapping_mul(GKCRYPT_GMAC_KEY_REFRESH_IV_OFFSET));
    data[16..32].copy_from_slice(&iv_shifted);
    let md = Sha256::digest(&data);
    let mut out = [0u8; 16];
    for i in 0..16 {
        out[i] = md[i] ^ md[i + 16];
    }
    out
}

/// Pure-Rust NIST SP 800-38D AES-128-GMAC for 16-byte IV (`EVP_CTRL_GCM_SET_IVLEN = 16`).
pub fn aes_128_gmac_iv16(key: &[u8; 16], iv: &[u8; 16], aad: &[u8]) -> [u8; 4] {
    let cipher = Aes128::new_from_slice(key).expect("aes-128");

    // H = AES_K(0^128)
    let mut h_blk = aes::Block::from([0u8; 16]);
    cipher.encrypt_block(&mut h_blk);
    let h_key: [u8; 16] = h_blk.into();

    // Since len(IV) = 16 != 12: J0 = GHASH_H(IV || 0^64 || [len(IV)_bits]_64)
    let mut j0_gh = GHash::new(&h_key.into());
    j0_gh.update(&[(*iv).into()]);
    let mut iv_len_blk = [0u8; 16];
    iv_len_blk[8..16].copy_from_slice(&(128u64).to_be_bytes());
    j0_gh.update(&[iv_len_blk.into()]);
    let j0: [u8; 16] = j0_gh.finalize().into();

    // S = GHASH_H(AAD || 0^pad || [len(AAD)_bits]_64 || 0^64)
    let mut s_gh = GHash::new(&h_key.into());
    if !aad.is_empty() {
        s_gh.update_padded(aad);
    }
    let mut aad_len_blk = [0u8; 16];
    aad_len_blk[..8].copy_from_slice(&((aad.len() as u64) * 8).to_be_bytes());
    s_gh.update(&[aad_len_blk.into()]);
    let s_val: [u8; 16] = s_gh.finalize().into();

    // T = AES_K(J0) ^ S
    let mut e_j0 = aes::Block::from(j0);
    cipher.encrypt_block(&mut e_j0);
    let e_bytes: [u8; 16] = e_j0.into();

    [
        e_bytes[0] ^ s_val[0],
        e_bytes[1] ^ s_val[1],
        e_bytes[2] ^ s_val[2],
        e_bytes[3] ^ s_val[3],
    ]
}

#[derive(Debug, Clone, Default)]
pub struct KeyPosState {
    prev: u64,
}

impl KeyPosState {
    pub fn request_pos(&mut self, low: u32, commit: bool) -> u64 {
        let prev_low = self.prev as u32;
        let mut high = (self.prev >> 32) as u32;
        let gt = (low.wrapping_sub(prev_low) as i32) > 0;
        let lt = (prev_low.wrapping_sub(low) as i32) > 0;
        if gt && low < prev_low {
            high = high.wrapping_add(1);
        } else if lt && low > prev_low && high > 0 {
            high = high.wrapping_sub(1);
        }
        let res = ((high as u64) << 32) | (low as u64);
        if commit {
            self.prev = res;
        }
        res
    }

    pub fn commit(&mut self, pos: u64) {
        self.prev = pos;
    }
}
