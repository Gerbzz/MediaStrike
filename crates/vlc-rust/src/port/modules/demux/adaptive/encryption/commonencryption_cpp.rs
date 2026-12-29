//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/encryption/CommonEncryption.cpp`
//! (and its interface in `CommonEncryption.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2015-2019 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later) /
//! GNU General Public License (GPL-2.0-or-later).

use std::collections::HashMap;

use crate::prelude::*;

/// AES block size in bytes for HLS / adaptive common encryption (AES-128-CBC).
pub const AES_128_BLOCK_SIZE: usize = 16;

/// AES-128 key size in bytes.
pub const AES_128_KEY_SIZE: usize = 16;

/// Encryption method for adaptive segments (`adaptive::encryption::CommonEncryption::Method`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CommonEncryptionMethod {
    #[default]
    None,
    Aes128,
    AesSample,
}

/// Segment encryption metadata (`adaptive::encryption::CommonEncryption`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommonEncryption {
    pub method: CommonEncryptionMethod,
    pub uri: String,
    pub iv: Vec<u8>,
}

impl CommonEncryption {
    /// Creates an unencrypted `CommonEncryption` descriptor (`Method::None`).
    pub fn new() -> Self {
        Self {
            method: CommonEncryptionMethod::None,
            uri: String::new(),
            iv: Vec::new(),
        }
    }

    /// Merges missing fields (`method`, `uri`, `iv`) from `other` into `self`.
    pub fn merge_with(&mut self, other: &CommonEncryption) {
        if self.method == CommonEncryptionMethod::None
            && other.method != CommonEncryptionMethod::None
        {
            self.method = other.method;
        }
        if self.uri.is_empty() && !other.uri.is_empty() {
            self.uri = other.uri.clone();
        }
        if self.iv.is_empty() && !other.iv.is_empty() {
            self.iv = other.iv.clone();
        }
    }
}

/// Abstraction for `adaptive::SharedResources` / `adaptive::encryption::Keyring::getKey`.
pub trait KeyProvider {
    /// Retrieves the 16-byte decryption key associated with `uri`.
    fn get_key(&mut self, uri: &str) -> VlcResult<Vec<u8>>;
}

/// Simple in-memory keyring implementing `KeyProvider`.
#[derive(Debug, Clone, Default)]
pub struct MemoryKeyring {
    keys: HashMap<String, Vec<u8>>,
}

impl MemoryKeyring {
    /// Creates an empty in-memory keyring.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a key for a given URI.
    pub fn insert(&mut self, uri: impl Into<String>, key: Vec<u8>) {
        self.keys.insert(uri.into(), key);
    }
}

impl KeyProvider for MemoryKeyring {
    fn get_key(&mut self, uri: &str) -> VlcResult<Vec<u8>> {
        self.keys
            .get(uri)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(format!("missing key for URI: {uri}")))
    }
}

/// Standard AES forward S-Box (FIPS 197 Figure 7).
const SBOX: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
];

const fn invert_sbox(sbox: &[u8; 256]) -> [u8; 256] {
    let mut inv = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        inv[sbox[i] as usize] = i as u8;
        i += 1;
    }
    inv
}

/// Inverse AES S-Box derived directly from `SBOX`.
const INV_SBOX: [u8; 256] = invert_sbox(&SBOX);

/// Round constants for AES-128 key expansion.
const RCON: [u8; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];

#[inline]
const fn xtime(x: u8) -> u8 {
    let shifted = x << 1;
    if (x & 0x80) != 0 {
        shifted ^ 0x1b
    } else {
        shifted
    }
}

#[inline]
const fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut res = 0u8;
    let mut i = 0;
    while i < 8 {
        if (b & 1) != 0 {
            res ^= a;
        }
        a = xtime(a);
        b >>= 1;
        i += 1;
    }
    res
}

fn expand_aes128_key(key: &[u8; 16]) -> [[u8; 16]; 11] {
    let mut w = [[0u8; 4]; 44];
    for i in 0..4 {
        w[i] = [key[4 * i], key[4 * i + 1], key[4 * i + 2], key[4 * i + 3]];
    }
    for i in 4..44 {
        let mut temp = w[i - 1];
        if i % 4 == 0 {
            temp = [
                SBOX[temp[1] as usize] ^ RCON[i / 4 - 1],
                SBOX[temp[2] as usize],
                SBOX[temp[3] as usize],
                SBOX[temp[0] as usize],
            ];
        }
        w[i] = [
            w[i - 4][0] ^ temp[0],
            w[i - 4][1] ^ temp[1],
            w[i - 4][2] ^ temp[2],
            w[i - 4][3] ^ temp[3],
        ];
    }

    let mut round_keys = [[0u8; 16]; 11];
    for r in 0..11 {
        let base = r * 4;
        round_keys[r][0..4].copy_from_slice(&w[base]);
        round_keys[r][4..8].copy_from_slice(&w[base + 1]);
        round_keys[r][8..12].copy_from_slice(&w[base + 2]);
        round_keys[r][12..16].copy_from_slice(&w[base + 3]);
    }
    round_keys
}

#[inline]
fn add_round_key(state: &mut [u8; 16], rk: &[u8; 16]) {
    for (s, k) in state.iter_mut().zip(rk.iter()) {
        *s ^= *k;
    }
}

#[inline]
fn inv_sub_bytes(state: &mut [u8; 16]) {
    for b in state.iter_mut() {
        *b = INV_SBOX[*b as usize];
    }
}

#[inline]
fn inv_shift_rows(s: &mut [u8; 16]) {
    // Row 1: cyclic shift right by 1
    let t1 = s[13];
    s[13] = s[9];
    s[9] = s[5];
    s[5] = s[1];
    s[1] = t1;

    // Row 2: cyclic shift right by 2
    s.swap(2, 10);
    s.swap(6, 14);

    // Row 3: cyclic shift right by 3 (left by 1)
    let t3 = s[3];
    s[3] = s[7];
    s[7] = s[11];
    s[11] = s[15];
    s[15] = t3;
}

#[inline]
fn inv_mix_columns(s: &mut [u8; 16]) {
    for c in 0..4 {
        let b = c * 4;
        let (s0, s1, s2, s3) = (s[b], s[b + 1], s[b + 2], s[b + 3]);
        s[b] = gf_mul(0x0e, s0) ^ gf_mul(0x0b, s1) ^ gf_mul(0x0d, s2) ^ gf_mul(0x09, s3);
        s[b + 1] = gf_mul(0x09, s0) ^ gf_mul(0x0e, s1) ^ gf_mul(0x0b, s2) ^ gf_mul(0x0d, s3);
        s[b + 2] = gf_mul(0x0d, s0) ^ gf_mul(0x09, s1) ^ gf_mul(0x0e, s2) ^ gf_mul(0x0b, s3);
        s[b + 3] = gf_mul(0x0b, s0) ^ gf_mul(0x0d, s1) ^ gf_mul(0x09, s2) ^ gf_mul(0x0e, s3);
    }
}

/// Pure-Rust AES-128-CBC cipher context replacing `gcry_cipher_hd_t`.
#[derive(Debug, Clone)]
struct Aes128CbcContext {
    round_keys: [[u8; 16]; 11],
    iv: [u8; 16],
}

impl Aes128CbcContext {
    fn new(key: &[u8; 16], iv: &[u8; 16]) -> Self {
        Self {
            round_keys: expand_aes128_key(key),
            iv: *iv,
        }
    }

    fn decrypt_block(&self, state: &mut [u8; 16]) {
        add_round_key(state, &self.round_keys[10]);
        for round in (1..10).rev() {
            inv_shift_rows(state);
            inv_sub_bytes(state);
            add_round_key(state, &self.round_keys[round]);
            inv_mix_columns(state);
        }
        inv_shift_rows(state);
        inv_sub_bytes(state);
        add_round_key(state, &self.round_keys[0]);
    }

    fn decrypt_cbc(&mut self, data: &mut [u8]) {
        for chunk in data.chunks_exact_mut(AES_128_BLOCK_SIZE) {
            let mut ciphertext = [0u8; AES_128_BLOCK_SIZE];
            ciphertext.copy_from_slice(chunk);

            let mut block = ciphertext;
            self.decrypt_block(&mut block);
            for (b, prev) in block.iter_mut().zip(self.iv.iter()) {
                *b ^= *prev;
            }

            chunk.copy_from_slice(&block);
            self.iv = ciphertext;
        }
    }
}

/// Stateful decryption session (`adaptive::encryption::CommonEncryptionSession`).
#[derive(Debug, Default)]
pub struct CommonEncryptionSession {
    key: Vec<u8>,
    encryption: CommonEncryption,
    ctx: Option<Aes128CbcContext>,
}

impl CommonEncryptionSession {
    /// Creates an inactive `CommonEncryptionSession`.
    pub fn new() -> Self {
        Self {
            key: Vec::new(),
            encryption: CommonEncryption::new(),
            ctx: None,
        }
    }

    /// Returns the active `CommonEncryption` descriptor for this session.
    pub fn encryption(&self) -> &CommonEncryption {
        &self.encryption
    }

    /// Returns `true` when an AES-128-CBC cipher context is currently active.
    pub fn is_open(&self) -> bool {
        self.ctx.is_some()
    }

    /// Pre-populates or overrides the cached 16-byte decryption key.
    pub fn set_key(&mut self, key: Vec<u8>) {
        self.key = key;
    }

    /// Starts (or restarts) a decryption session using `enc` and an optional `KeyProvider`.
    ///
    /// Mirrors `CommonEncryptionSession::start(SharedResources *, const CommonEncryption &)`.
    pub fn start(
        &mut self,
        provider: Option<&mut dyn KeyProvider>,
        enc: &CommonEncryption,
    ) -> bool {
        if self.ctx.is_some() {
            self.close();
        }
        self.encryption = enc.clone();

        if self.encryption.method == CommonEncryptionMethod::Aes128 {
            if self.key.is_empty() {
                if !self.encryption.uri.is_empty() {
                    if let Some(kp) = provider {
                        if let Ok(fetched) = kp.get_key(&self.encryption.uri) {
                            self.key = fetched;
                        }
                    }
                }
                if self.key.len() != AES_128_KEY_SIZE {
                    self.key.clear();
                    return false;
                }
            }

            let Ok(key_arr) = <[u8; AES_128_KEY_SIZE]>::try_from(self.key.as_slice()) else {
                return false;
            };
            let Ok(iv_arr) = <[u8; AES_128_BLOCK_SIZE]>::try_from(self.encryption.iv.as_slice())
            else {
                return false;
            };

            self.ctx = Some(Aes128CbcContext::new(&key_arr, &iv_arr));
        }

        true
    }

    /// Closes the active cipher context without clearing the session descriptor or cached key.
    pub fn close(&mut self) {
        self.ctx = None;
    }

    /// Decrypts `data` in place, optionally stripping PKCS#7 padding when `last` is `true`.
    ///
    /// Mirrors `CommonEncryptionSession::decrypt(void *inputdata, size_t inputbytes, bool last)`:
    /// - For `Method::Aes128` with an active context: requires `len >= 16` and `len % 16 == 0`;
    ///   returns `0` on invalid length. When `last` is `true`, validates and removes trailing
    ///   PKCS#7 padding (`1..=16` identical bytes) and returns the unpadded length.
    /// - For `Method::None`: returns `data.len()` unmodified.
    /// - Otherwise (e.g. `Method::AesSample` or inactive `Method::Aes128`): returns `0`.
    pub fn decrypt(&mut self, data: &mut [u8], last: bool) -> usize {
        let mut inputbytes = data.len();

        if self.encryption.method == CommonEncryptionMethod::Aes128 {
            if let Some(ctx) = self.ctx.as_mut() {
                if inputbytes < AES_128_BLOCK_SIZE || (inputbytes % AES_128_BLOCK_SIZE) != 0 {
                    inputbytes = 0;
                } else {
                    ctx.decrypt_cbc(data);
                    if last {
                        // Remove PKCS#7 padding from the end of the final block.
                        let pad = data[inputbytes - 1];
                        let mut i: u8 = 0;
                        while i < pad && (i as usize) < AES_128_BLOCK_SIZE {
                            if data[inputbytes - (i as usize) - 1] != pad {
                                break;
                            }
                            if i + 1 == pad {
                                inputbytes -= pad as usize;
                            }
                            i += 1;
                        }
                    }
                }
            } else {
                inputbytes = 0;
            }
        } else if self.encryption.method != CommonEncryptionMethod::None {
            inputbytes = 0;
        }

        inputbytes
    }
}

impl Drop for CommonEncryptionSession {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub_bytes(state: &mut [u8; 16]) {
        for b in state.iter_mut() {
            *b = SBOX[*b as usize];
        }
    }

    fn shift_rows(s: &mut [u8; 16]) {
        let t1 = s[1];
        s[1] = s[5];
        s[5] = s[9];
        s[9] = s[13];
        s[13] = t1;

        s.swap(2, 10);
        s.swap(6, 14);

        let t3 = s[15];
        s[15] = s[11];
        s[11] = s[7];
        s[7] = s[3];
        s[3] = t3;
    }

    fn mix_columns(s: &mut [u8; 16]) {
        for c in 0..4 {
            let b = c * 4;
            let (s0, s1, s2, s3) = (s[b], s[b + 1], s[b + 2], s[b + 3]);
            s[b] = gf_mul(0x02, s0) ^ gf_mul(0x03, s1) ^ s2 ^ s3;
            s[b + 1] = s0 ^ gf_mul(0x02, s1) ^ gf_mul(0x03, s2) ^ s3;
            s[b + 2] = s0 ^ s1 ^ gf_mul(0x02, s2) ^ gf_mul(0x03, s3);
            s[b + 3] = gf_mul(0x03, s0) ^ s1 ^ s2 ^ gf_mul(0x02, s3);
        }
    }

    fn encrypt_cbc_pkcs7(key: &[u8; 16], iv: &[u8; 16], plaintext: &[u8]) -> Vec<u8> {
        let round_keys = expand_aes128_key(key);
        let pad_len = AES_128_BLOCK_SIZE - (plaintext.len() % AES_128_BLOCK_SIZE);
        let mut buf = plaintext.to_vec();
        buf.resize(plaintext.len() + pad_len, pad_len as u8);

        let mut prev = *iv;
        for chunk in buf.chunks_exact_mut(AES_128_BLOCK_SIZE) {
            let mut state = [0u8; 16];
            for i in 0..16 {
                state[i] = chunk[i] ^ prev[i];
            }
            add_round_key(&mut state, &round_keys[0]);
            for rk in &round_keys[1..10] {
                sub_bytes(&mut state);
                shift_rows(&mut state);
                mix_columns(&mut state);
                add_round_key(&mut state, rk);
            }
            sub_bytes(&mut state);
            shift_rows(&mut state);
            add_round_key(&mut state, &round_keys[10]);
            chunk.copy_from_slice(&state);
            prev = state;
        }
        buf
    }

    #[test]
    fn test_common_encryption_default_and_merge() {
        let mut base = CommonEncryption::new();
        assert_eq!(base.method, CommonEncryptionMethod::None);
        assert!(base.uri.is_empty());
        assert!(base.iv.is_empty());

        let other = CommonEncryption {
            method: CommonEncryptionMethod::Aes128,
            uri: "https://example.invalid/key.bin".to_string(),
            iv: vec![0xAA; 16],
        };
        base.merge_with(&other);
        assert_eq!(base.method, CommonEncryptionMethod::Aes128);
        assert_eq!(base.uri, "https://example.invalid/key.bin");
        assert_eq!(base.iv, vec![0xAA; 16]);

        // Existing non-empty fields must not be overwritten.
        let override_enc = CommonEncryption {
            method: CommonEncryptionMethod::AesSample,
            uri: "https://example.invalid/other.bin".to_string(),
            iv: vec![0xBB; 16],
        };
        base.merge_with(&override_enc);
        assert_eq!(base.method, CommonEncryptionMethod::Aes128);
        assert_eq!(base.uri, "https://example.invalid/key.bin");
        assert_eq!(base.iv, vec![0xAA; 16]);
    }

    #[test]
    fn test_aes128_cbc_nist_sp800_38a_decrypt() {
        // NIST SP 800-38A Section F.2.2 (CBC-AES128.Decrypt)
        let key = vec![
            0x2b, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6,
            0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf, 0x4f, 0x3c,
        ];
        let iv = vec![
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07,
            0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
        ];
        let mut data = vec![
            0x76, 0x49, 0xab, 0xac, 0x81, 0x19, 0xb2, 0x46,
            0xce, 0xe9, 0x8e, 0x9b, 0x12, 0xe9, 0x19, 0x7d,
            0x50, 0x86, 0xcb, 0x9b, 0x50, 0x72, 0x19, 0xee,
            0x95, 0xdb, 0x11, 0x3a, 0x91, 0x76, 0x78, 0xb2,
        ];
        let expected = vec![
            0x6b, 0xc1, 0xbe, 0xe2, 0x2e, 0x40, 0x9f, 0x96,
            0xe9, 0x3d, 0x7e, 0x11, 0x73, 0x93, 0x17, 0x2a,
            0xae, 0x2d, 0x8a, 0x57, 0x1e, 0x03, 0xac, 0x9c,
            0x9e, 0xb7, 0x6f, 0xac, 0x45, 0xaf, 0x8e, 0x51,
        ];

        let mut keyring = MemoryKeyring::new();
        keyring.insert("mem://nist-key", key);
        let enc = CommonEncryption {
            method: CommonEncryptionMethod::Aes128,
            uri: "mem://nist-key".to_string(),
            iv,
        };

        let mut session = CommonEncryptionSession::new();
        assert!(session.start(Some(&mut keyring), &enc));
        assert!(session.is_open());

        // Non-multiple-of-16 input must yield 0 without panicking.
        let mut short = [0u8; 15];
        assert_eq!(session.decrypt(&mut short, false), 0);

        let out_len = session.decrypt(&mut data, false);
        assert_eq!(out_len, 32);
        assert_eq!(data, expected);
    }

    #[test]
    fn test_aes128_cbc_streaming_and_pkcs7_unpadding() {
        let key = [0x11u8; 16];
        let iv = [0x22u8; 16];
        let plaintext = b"MediaStrike VLC adaptive AES-128-CBC!"; // 37 bytes -> 48 padded (11 pad bytes)
        let ciphertext = encrypt_cbc_pkcs7(&key, &iv, plaintext);
        assert_eq!(ciphertext.len(), 48);

        let mut keyring = MemoryKeyring::new();
        keyring.insert("mem://stream-key", key.to_vec());
        let enc = CommonEncryption {
            method: CommonEncryptionMethod::Aes128,
            uri: "mem://stream-key".to_string(),
            iv: iv.to_vec(),
        };

        let mut session = CommonEncryptionSession::new();
        assert!(session.start(Some(&mut keyring), &enc));

        let mut part1 = ciphertext[..16].to_vec();
        let mut part2 = ciphertext[16..].to_vec();

        let len1 = session.decrypt(&mut part1, false);
        let len2 = session.decrypt(&mut part2, true);
        assert_eq!(len1, 16);
        assert_eq!(len2, 21);

        let mut recovered = Vec::new();
        recovered.extend_from_slice(&part1[..len1]);
        recovered.extend_from_slice(&part2[..len2]);
        assert_eq!(recovered.as_slice(), plaintext);
    }

    #[test]
    fn test_method_none_aes_sample_and_closed_session() {
        let mut session = CommonEncryptionSession::new();
        let mut buf = vec![1, 2, 3, 4, 5];

        // Method::None passes bytes through untouched.
        assert!(session.start(None, &CommonEncryption::new()));
        assert!(!session.is_open());
        assert_eq!(session.decrypt(&mut buf, true), 5);
        assert_eq!(buf, vec![1, 2, 3, 4, 5]);

        // Method::AesSample is unsupported in CommonEncryptionSession and yields 0.
        let sample_enc = CommonEncryption {
            method: CommonEncryptionMethod::AesSample,
            uri: String::new(),
            iv: vec![0u8; 16],
        };
        assert!(session.start(None, &sample_enc));
        assert_eq!(session.decrypt(&mut buf, true), 0);

        // Missing or wrong-length key fails start() for Aes128.
        let mut bad_keyring = MemoryKeyring::new();
        bad_keyring.insert("mem://short-key", vec![0u8; 8]);
        let aes_enc = CommonEncryption {
            method: CommonEncryptionMethod::Aes128,
            uri: "mem://short-key".to_string(),
            iv: vec![0u8; 16],
        };
        assert!(!session.start(Some(&mut bad_keyring), &aes_enc));
        let mut blk = [0u8; 16];
        assert_eq!(session.decrypt(&mut blk, true), 0);
    }

    #[test]
    fn test_session_key_caching_and_reopen() {
        let mut keyring = MemoryKeyring::new();
        keyring.insert("mem://cached", vec![0x42u8; 16]);
        let enc = CommonEncryption {
            method: CommonEncryptionMethod::Aes128,
            uri: "mem://cached".to_string(),
            iv: vec![0x01u8; 16],
        };

        let mut session = CommonEncryptionSession::new();
        assert!(session.start(Some(&mut keyring), &enc));
        session.close();
        assert!(!session.is_open());

        // Cached key allows restarting even without a provider.
        assert!(session.start(None, &enc));
        assert!(session.is_open());
    }
}
