//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/encryption/CommonEncryption.hpp`.
//!
//! Upstream copyright & license:
//! Copyright (C) 2015-2019 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::HashMap;

use crate::prelude::*;

/// Adaptive streaming segment encryption method (`CommonEncryption::Method`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Method {
    #[default]
    None,
    Aes128,
    AesSample,
}

/// Alias matching the C++ nested enum naming convention.
pub type CommonEncryptionMethod = Method;

/// Segment encryption metadata (`adaptive::encryption::CommonEncryption`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CommonEncryption {
    pub method: Method,
    pub uri: String,
    pub iv: Vec<u8>,
}

impl CommonEncryption {
    /// Creates an empty `CommonEncryption` descriptor with `Method::None`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Merges missing fields from `other` into `self` (`CommonEncryption::mergeWith`).
    pub fn merge_with(&mut self, other: &CommonEncryption) {
        if self.method == Method::None && other.method != Method::None {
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

/// Key lookup interface corresponding to `adaptive::SharedResources` + `Keyring`.
pub trait KeyProvider {
    /// Retrieves the decryption key bytes for `uri`, if available.
    fn get_key(&mut self, uri: &str) -> Option<Vec<u8>>;
}

/// Minimal in-memory `SharedResources` keyring container (`adaptive::SharedResources`).
#[derive(Debug, Clone, Default)]
pub struct SharedResources {
    keys: HashMap<String, Vec<u8>>,
}

impl SharedResources {
    /// Creates an empty `SharedResources` key store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a key for the given key URI.
    pub fn insert_key(&mut self, uri: impl Into<String>, key: Vec<u8>) {
        self.keys.insert(uri.into(), key);
    }
}

impl KeyProvider for SharedResources {
    fn get_key(&mut self, uri: &str) -> Option<Vec<u8>> {
        self.keys.get(uri).cloned()
    }
}

/// Active decryption session (`adaptive::encryption::CommonEncryptionSession`).
#[derive(Debug, Clone, Default)]
pub struct CommonEncryptionSession {
    key: Vec<u8>,
    encryption: CommonEncryption,
    ctx: Option<Aes128CbcContext>,
}

impl CommonEncryptionSession {
    /// Creates an unstarted decryption session.
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts (or restarts) a decryption session using `res` and `enc`.
    ///
    /// Returns `false` if AES-128 is requested and a valid 16-byte key or 16-byte IV
    /// cannot be resolved.
    pub fn start(&mut self, res: Option<&mut dyn KeyProvider>, enc: &CommonEncryption) -> bool {
        if self.ctx.is_some() {
            self.close();
        }
        self.encryption = enc.clone();

        if self.encryption.method == Method::Aes128 {
            if self.key.is_empty() {
                if !self.encryption.uri.is_empty() {
                    if let Some(provider) = res {
                        if let Some(fetched) = provider.get_key(&self.encryption.uri) {
                            self.key = fetched;
                        }
                    }
                }
                if self.key.len() != 16 {
                    self.key.clear();
                    return false;
                }
            }

            if self.key.len() != 16 || self.encryption.iv.len() != 16 {
                return false;
            }

            let mut key_arr = [0u8; 16];
            key_arr.copy_from_slice(&self.key);
            let mut iv_arr = [0u8; 16];
            iv_arr.copy_from_slice(&self.encryption.iv);
            self.ctx = Some(Aes128CbcContext::new(&key_arr, &iv_arr));
        }

        true
    }

    /// Closes the active cipher context while retaining cached session state.
    pub fn close(&mut self) {
        self.ctx = None;
    }

    /// Decrypts `input` in place and returns the resulting plaintext byte count.
    ///
    /// When `last` is `true` for AES-128-CBC, valid PKCS#7 padding (1..=16 bytes)
    /// is stripped from the returned length, matching upstream VLC behavior.
    pub fn decrypt(&mut self, input: &mut [u8], last: bool) -> usize {
        if self.encryption.method == Method::Aes128 {
            if let Some(ctx) = self.ctx.as_mut() {
                let mut len = input.len();
                if len < 16 || (len % 16) != 0 {
                    return 0;
                }
                ctx.decrypt_in_place(input);
                if last {
                    let pad = input[len - 1];
                    if (1..=16).contains(&pad) {
                        let pad_len = pad as usize;
                        if (0..pad_len).all(|i| input[len - 1 - i] == pad) {
                            len -= pad_len;
                        }
                    }
                }
                return len;
            }
            return 0;
        }

        if self.encryption.method != Method::None {
            return 0;
        }

        input.len()
    }

    /// Returns the active `CommonEncryption` descriptor for this session.
    pub fn encryption(&self) -> &CommonEncryption {
        &self.encryption
    }

    /// Returns `true` if a cipher context is currently active.
    pub fn is_open(&self) -> bool {
        self.ctx.is_some()
    }

    /// Helper converting a failed `start` into a `VlcResult<()>` using `crate::prelude::VlcError`.
    pub fn try_start(
        &mut self,
        res: Option<&mut dyn KeyProvider>,
        enc: &CommonEncryption,
    ) -> VlcResult<()> {
        if self.start(res, enc) {
            Ok(())
        } else {
            Err(VlcError::Generic(
                "failed to initialize CommonEncryptionSession".to_owned(),
            ))
        }
    }
}

impl Drop for CommonEncryptionSession {
    fn drop(&mut self) {
        self.close();
    }
}

// ============================================================================
// Pure-Rust FIPS-197 AES-128-CBC Context
// ============================================================================

const RCON: [u8; 11] = [
    0x00, 0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36,
];

const fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut p = 0u8;
    let mut i = 0;
    while i < 8 {
        if (b & 1) != 0 {
            p ^= a;
        }
        let hi = a & 0x80;
        a <<= 1;
        if hi != 0 {
            a ^= 0x1b;
        }
        b >>= 1;
        i += 1;
    }
    p
}

const fn gf_inv(a: u8) -> u8 {
    if a == 0 {
        return 0;
    }
    let mut res = 1u8;
    let mut base = a;
    let mut exp = 254u8;
    while exp > 0 {
        if (exp & 1) != 0 {
            res = gf_mul(res, base);
        }
        base = gf_mul(base, base);
        exp >>= 1;
    }
    res
}

const fn build_sbox() -> [u8; 256] {
    let mut sbox = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        let b = gf_inv(i as u8);
        sbox[i] = b
            ^ b.rotate_left(1)
            ^ b.rotate_left(2)
            ^ b.rotate_left(3)
            ^ b.rotate_left(4)
            ^ 0x63;
        i += 1;
    }
    sbox
}

const fn build_inv_sbox(sbox: &[u8; 256]) -> [u8; 256] {
    let mut inv = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        inv[sbox[i] as usize] = i as u8;
        i += 1;
    }
    inv
}

const SBOX: [u8; 256] = build_sbox();
const INV_SBOX: [u8; 256] = build_inv_sbox(&SBOX);

#[derive(Debug, Clone)]
struct Aes128CbcContext {
    round_keys: [[u8; 16]; 11],
    iv: [u8; 16],
}

impl Aes128CbcContext {
    fn new(key: &[u8; 16], iv: &[u8; 16]) -> Self {
        let round_keys = expand_aes128_key(key);
        Self {
            round_keys,
            iv: *iv,
        }
    }

    fn decrypt_in_place(&mut self, data: &mut [u8]) {
        for block in data.chunks_exact_mut(16) {
            let mut cipher = [0u8; 16];
            cipher.copy_from_slice(block);

            let mut state = cipher;
            decrypt_aes128_block(&self.round_keys, &mut state);

            for i in 0..16 {
                block[i] = state[i] ^ self.iv[i];
            }
            self.iv = cipher;
        }
    }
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
                SBOX[temp[1] as usize] ^ RCON[i / 4],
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
    for (r, rk) in round_keys.iter_mut().enumerate() {
        for c in 0..4 {
            let word = w[4 * r + c];
            rk[4 * c] = word[0];
            rk[4 * c + 1] = word[1];
            rk[4 * c + 2] = word[2];
            rk[4 * c + 3] = word[3];
        }
    }
    round_keys
}

#[inline]
fn add_round_key(state: &mut [u8; 16], rk: &[u8; 16]) {
    for i in 0..16 {
        state[i] ^= rk[i];
    }
}

#[inline]
fn inv_shift_rows(s: &mut [u8; 16]) {
    // Row 1: shift right by 1
    let t1 = s[13];
    s[13] = s[9];
    s[9] = s[5];
    s[5] = s[1];
    s[1] = t1;

    // Row 2: shift right by 2
    s.swap(2, 10);
    s.swap(6, 14);

    // Row 3: shift right by 3 (left by 1)
    let t3 = s[3];
    s[3] = s[7];
    s[7] = s[11];
    s[11] = s[15];
    s[15] = t3;
}

#[inline]
fn inv_sub_bytes(s: &mut [u8; 16]) {
    for b in s.iter_mut() {
        *b = INV_SBOX[*b as usize];
    }
}

#[inline]
fn inv_mix_columns(s: &mut [u8; 16]) {
    for c in 0..4 {
        let base = c * 4;
        let a0 = s[base];
        let a1 = s[base + 1];
        let a2 = s[base + 2];
        let a3 = s[base + 3];

        s[base] = gf_mul(0x0e, a0) ^ gf_mul(0x0b, a1) ^ gf_mul(0x0d, a2) ^ gf_mul(0x09, a3);
        s[base + 1] = gf_mul(0x09, a0) ^ gf_mul(0x0e, a1) ^ gf_mul(0x0b, a2) ^ gf_mul(0x0d, a3);
        s[base + 2] = gf_mul(0x0d, a0) ^ gf_mul(0x09, a1) ^ gf_mul(0x0e, a2) ^ gf_mul(0x0b, a3);
        s[base + 3] = gf_mul(0x0b, a0) ^ gf_mul(0x0d, a1) ^ gf_mul(0x09, a2) ^ gf_mul(0x0e, a3);
    }
}

fn decrypt_aes128_block(round_keys: &[[u8; 16]; 11], state: &mut [u8; 16]) {
    add_round_key(state, &round_keys[10]);

    for round in (1..10).rev() {
        inv_shift_rows(state);
        inv_sub_bytes(state);
        add_round_key(state, &round_keys[round]);
        inv_mix_columns(state);
    }

    inv_shift_rows(state);
    inv_sub_bytes(state);
    add_round_key(state, &round_keys[0]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encrypt_aes128_block(round_keys: &[[u8; 16]; 11], state: &mut [u8; 16]) {
        add_round_key(state, &round_keys[0]);
        for round in 1..=10 {
            for b in state.iter_mut() {
                *b = SBOX[*b as usize];
            }
            // ShiftRows
            let t1 = state[1];
            state[1] = state[5];
            state[5] = state[9];
            state[9] = state[13];
            state[13] = t1;
            state.swap(2, 10);
            state.swap(6, 14);
            let t3 = state[15];
            state[15] = state[11];
            state[11] = state[7];
            state[7] = state[3];
            state[3] = t3;

            if round < 10 {
                for c in 0..4 {
                    let base = c * 4;
                    let a0 = state[base];
                    let a1 = state[base + 1];
                    let a2 = state[base + 2];
                    let a3 = state[base + 3];
                    state[base] = gf_mul(2, a0) ^ gf_mul(3, a1) ^ a2 ^ a3;
                    state[base + 1] = a0 ^ gf_mul(2, a1) ^ gf_mul(3, a2) ^ a3;
                    state[base + 2] = a0 ^ a1 ^ gf_mul(2, a2) ^ gf_mul(3, a3);
                    state[base + 3] = gf_mul(3, a0) ^ a1 ^ a2 ^ gf_mul(2, a3);
                }
            }
            add_round_key(state, &round_keys[round]);
        }
    }

    fn encrypt_aes128_cbc_pkcs7(key: &[u8; 16], iv: &[u8; 16], plaintext: &[u8]) -> Vec<u8> {
        let round_keys = expand_aes128_key(key);
        let pad_len = 16 - (plaintext.len() % 16);
        let mut buf = Vec::with_capacity(plaintext.len() + pad_len);
        buf.extend_from_slice(plaintext);
        buf.resize(plaintext.len() + pad_len, pad_len as u8);

        let mut prev = *iv;
        for block in buf.chunks_exact_mut(16) {
            for i in 0..16 {
                block[i] ^= prev[i];
            }
            let mut tmp = [0u8; 16];
            tmp.copy_from_slice(block);
            encrypt_aes128_block(&round_keys, &mut tmp);
            block.copy_from_slice(&tmp);
            prev = tmp;
        }
        buf
    }

    #[test]
    fn test_common_encryption_defaults_and_merge() {
        let mut base = CommonEncryption::new();
        assert_eq!(base.method, Method::None);
        assert!(base.uri.is_empty());
        assert!(base.iv.is_empty());

        let parent = CommonEncryption {
            method: Method::Aes128,
            uri: "https://example.invalid/key.bin".to_owned(),
            iv: vec![0x42; 16],
        };
        base.merge_with(&parent);
        assert_eq!(base, parent);

        let override_attempt = CommonEncryption {
            method: Method::AesSample,
            uri: "https://other.invalid/key.bin".to_owned(),
            iv: vec![0x99; 16],
        };
        base.merge_with(&override_attempt);
        assert_eq!(base, parent);
    }

    #[test]
    fn test_aes128_fips197_vector_and_non_aes128_methods() {
        // FIPS-197 Appendix B test vector
        let key = [
            0x2b, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6, 0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf,
            0x4f, 0x3c,
        ];
        let expected_plain = [
            0x32, 0x43, 0xf6, 0xa8, 0x88, 0x5a, 0x30, 0x8d, 0x31, 0x31, 0x98, 0xa2, 0xe0, 0x37,
            0x07, 0x34,
        ];
        let mut block = [
            0x39, 0x25, 0x84, 0x1d, 0x02, 0xdc, 0x09, 0xfb, 0xdc, 0x11, 0x85, 0x97, 0x19, 0x6a,
            0x0b, 0x32,
        ];

        let mut res = SharedResources::new();
        res.insert_key("mem://fips197", key.to_vec());

        let enc = CommonEncryption {
            method: Method::Aes128,
            uri: "mem://fips197".to_owned(),
            iv: vec![0u8; 16],
        };

        let mut session = CommonEncryptionSession::new();
        assert!(session.start(Some(&mut res), &enc));
        assert!(session.is_open());
        assert_eq!(session.decrypt(&mut block, false), 16);
        assert_eq!(block, expected_plain);

        // Method::None passes bytes through untouched
        let none_enc = CommonEncryption::new();
        assert!(session.start(None, &none_enc));
        assert!(!session.is_open());
        let mut raw = [1u8, 2, 3, 4, 5];
        assert_eq!(session.decrypt(&mut raw, true), 5);

        // Method::AesSample is unsupported in CommonEncryptionSession and returns 0
        let sample_enc = CommonEncryption {
            method: Method::AesSample,
            uri: String::new(),
            iv: Vec::new(),
        };
        assert!(session.start(None, &sample_enc));
        assert_eq!(session.decrypt(&mut raw, true), 0);
    }

    #[test]
    fn test_aes128_cbc_streaming_and_pkcs7_unpadding() {
        let key = [0x10u8; 16];
        let iv = [0x22u8; 16];
        let plaintext = b"MediaStrike adaptive!"; // 21 bytes -> padded to 32 bytes (11 bytes of 0x0b)
        let mut ciphertext = encrypt_aes128_cbc_pkcs7(&key, &iv, plaintext);
        assert_eq!(ciphertext.len(), 32);

        let mut res = SharedResources::new();
        res.insert_key("mem://stream", key.to_vec());

        let enc = CommonEncryption {
            method: Method::Aes128,
            uri: "mem://stream".to_owned(),
            iv: iv.to_vec(),
        };

        let mut session = CommonEncryptionSession::new();
        assert!(session.start(Some(&mut res), &enc));

        let n1 = session.decrypt(&mut ciphertext[..16], false);
        let n2 = session.decrypt(&mut ciphertext[16..32], true);
        assert_eq!(n1, 16);
        assert_eq!(n2, 5);

        let mut recovered = Vec::new();
        recovered.extend_from_slice(&ciphertext[..n1]);
        recovered.extend_from_slice(&ciphertext[16..16 + n2]);
        assert_eq!(recovered.as_slice(), plaintext);
    }

    #[test]
    fn test_session_validation_and_cached_key_reuse() {
        let mut res = SharedResources::new();
        res.insert_key("mem://bad-key", vec![0xaa; 8]);
        res.insert_key("mem://good-key", vec![0x55; 16]);

        let mut session = CommonEncryptionSession::new();
        let bad_key_enc = CommonEncryption {
            method: Method::Aes128,
            uri: "mem://bad-key".to_owned(),
            iv: vec![0u8; 16],
        };
        assert!(!session.start(Some(&mut res), &bad_key_enc));

        let bad_iv_enc = CommonEncryption {
            method: Method::Aes128,
            uri: "mem://good-key".to_owned(),
            iv: vec![0u8; 8],
        };
        assert!(!session.start(Some(&mut res), &bad_iv_enc));

        // Key from prior call is cached, so restart without SharedResources succeeds once IV is 16 bytes
        let valid_enc = CommonEncryption {
            method: Method::Aes128,
            uri: "mem://good-key".to_owned(),
            iv: vec![0x11; 16],
        };
        assert!(session.start(None, &valid_enc));

        // Non-block-aligned buffer is rejected with 0
        let mut short_buf = [0u8; 15];
        assert_eq!(session.decrypt(&mut short_buf, true), 0);

        session.close();
        assert!(!session.is_open());
    }
}
