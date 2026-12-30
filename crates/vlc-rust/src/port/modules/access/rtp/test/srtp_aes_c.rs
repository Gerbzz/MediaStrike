//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/test/srtp-aes.c`.
//!
//! Secure RTP with AES-CM (Counter Mode) key derivation and keystream
//! test vectors (RFC 3711 Appendix B.2 & B.3).
//!
//! Upstream provenance:
//! - File: `modules/access/rtp/test/srtp-aes.c` (with supporting AES-CM helpers from `modules/access/rtp/srtp.c`)
//! - Copyright (C) 2007 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;
use std::fmt::Write as _;

/// SRTP / SRTCP key derivation labels (`enum` in `modules/access/rtp/srtp.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum SrtpKeyLabel {
    SrtpCrypt = 0,
    SrtpAuth = 1,
    SrtpSalt = 2,
    SrtcpCrypt = 3,
    SrtcpAuth = 4,
    SrtcpSalt = 5,
}

/// Master key for `test_derivation` (RFC 3711 Appendix B.3).
pub const DERIVATION_KEY: [u8; 16] = [
    0xE1, 0xF9, 0x7A, 0x0D, 0x3E, 0x01, 0x8B, 0xE0, 0xD6, 0x4F, 0xA3, 0x2C, 0x06, 0xDE, 0x41, 0x39,
];

/// Master salt for `test_derivation` (RFC 3711 Appendix B.3).
pub const DERIVATION_SALT: [u8; 14] = [
    0x0E, 0xC6, 0x75, 0xAD, 0x49, 0x8A, 0xFE, 0xEB, 0xB6, 0x96, 0x0B, 0x3A, 0xAB, 0xE6,
];

/// Expected derived SRTP cipher key (16 bytes).
pub const GOOD_CIPHER: [u8; 16] = [
    0xC6, 0x1E, 0x7A, 0x93, 0x74, 0x4F, 0x39, 0xEE, 0x10, 0x73, 0x4A, 0xFE, 0x3F, 0xF7, 0xA0, 0x87,
];

/// Expected derived SRTP cipher salt (14 bytes).
pub const GOOD_SALT: [u8; 14] = [
    0x30, 0xCB, 0xBC, 0x08, 0x86, 0x3D, 0x8C, 0x85, 0xD4, 0x9D, 0xB3, 0x4A, 0x9A, 0xE1,
];

/// Expected derived SRTP authentication key (94 bytes).
pub const GOOD_AUTH: [u8; 94] = [
    0xCE, 0xBE, 0x32, 0x1F, 0x6F, 0xF7, 0x71, 0x6B, 0x6F, 0xD4, 0xAB, 0x49, 0xAF, 0x25, 0x6A, 0x15,
    0x6D, 0x38, 0xBA, 0xA4, 0x8F, 0x0A, 0x0A, 0xCF, 0x3C, 0x34, 0xE2, 0x35, 0x9E, 0x6C, 0xDB, 0xCE,
    0xE0, 0x49, 0x64, 0x6C, 0x43, 0xD9, 0x32, 0x7A, 0xD1, 0x75, 0x57, 0x8E, 0xF7, 0x22, 0x70, 0x98,
    0x63, 0x71, 0xC1, 0x0C, 0x9A, 0x36, 0x9A, 0xC2, 0xF9, 0x4A, 0x8C, 0x5F, 0xBC, 0xDD, 0xDC, 0x25,
    0x6D, 0x6E, 0x91, 0x9A, 0x48, 0xB6, 0x10, 0xEF, 0x17, 0xC2, 0x04, 0x1E, 0x47, 0x40, 0x35, 0x76,
    0x6B, 0x68, 0x64, 0x2C, 0x59, 0xBB, 0xFC, 0x2F, 0x34, 0xDB, 0x60, 0xDB, 0xDF, 0xB2,
];

/// Session key for `test_keystream` (RFC 3711 Appendix B.2).
pub const KEYSTREAM_KEY: [u8; 16] = [
    0x2B, 0x7E, 0x15, 0x16, 0x28, 0xAE, 0xD2, 0xA6, 0xAB, 0xF7, 0x15, 0x88, 0x09, 0xCF, 0x4F, 0x3C,
];

/// Session salt words (matching `htonl(0xf0f1f2f3)` .. `htonl(0xfcfd0000)` in host representation).
pub const KEYSTREAM_SALT: [u32; 4] = [0xF0F1_F2F3, 0xF4F5_F6F7, 0xF8F9_FAFB, 0xFCFD_0000];

/// Total byte length of the AES-CM keystream test (`0xff02 * 16 = 0xff020`).
pub const KEYSTREAM_LEN: usize = 0xFF020;

/// Expected first 48 bytes of the AES-CM keystream.
pub const GOOD_KEYSTREAM_START: [u8; 48] = [
    0xE0, 0x3E, 0xAD, 0x09, 0x35, 0xC9, 0x5E, 0x80, 0xE1, 0x66, 0xB1, 0x6D, 0xD9, 0x2B, 0x4E, 0xB4,
    0xD2, 0x35, 0x13, 0x16, 0x2B, 0x02, 0xD0, 0xF7, 0x2A, 0x43, 0xA2, 0xFE, 0x4A, 0x5F, 0x97, 0xAB,
    0x41, 0xE9, 0x5B, 0x3B, 0xB0, 0xA2, 0xE8, 0xDD, 0x47, 0x79, 0x01, 0xE4, 0xFC, 0xA8, 0x94, 0xC0,
];

/// Expected last 48 bytes of the `0xff020`-byte AES-CM keystream.
pub const GOOD_KEYSTREAM_END: [u8; 48] = [
    0xEC, 0x8C, 0xDF, 0x73, 0x98, 0x60, 0x7C, 0xB0, 0xF2, 0xD2, 0x16, 0x75, 0xEA, 0x9E, 0xA1, 0xE4,
    0x36, 0x2B, 0x7C, 0x3C, 0x67, 0x73, 0x51, 0x63, 0x18, 0xA0, 0x77, 0xD7, 0xFC, 0x50, 0x73, 0xAE,
    0x6A, 0x2C, 0xC3, 0x78, 0x78, 0x89, 0x37, 0x4F, 0xBE, 0xB4, 0xC8, 0x1B, 0x17, 0xBA, 0x6C, 0x44,
];

/// Standard FIPS 197 AES forward S-box.
const AES_SBOX: [u8; 256] = [
    0x63, 0x7C, 0x77, 0x7B, 0xF2, 0x6B, 0x6F, 0xC5, 0x30, 0x01, 0x67, 0x2B, 0xFE, 0xD7, 0xAB, 0x76,
    0xCA, 0x82, 0xC9, 0x7D, 0xFA, 0x59, 0x47, 0xF0, 0xAD, 0xD4, 0xA2, 0xAF, 0x9C, 0xA4, 0x72, 0xC0,
    0xB7, 0xFD, 0x93, 0x26, 0x36, 0x3F, 0xF7, 0xCC, 0x34, 0xA5, 0xE5, 0xF1, 0x71, 0xD8, 0x31, 0x15,
    0x04, 0xC7, 0x23, 0xC3, 0x18, 0x96, 0x05, 0x9A, 0x07, 0x12, 0x80, 0xE2, 0xEB, 0x27, 0xB2, 0x75,
    0x09, 0x83, 0x2C, 0x1A, 0x1B, 0x6E, 0x5A, 0xA0, 0x52, 0x3B, 0xD6, 0xB3, 0x29, 0xE3, 0x2F, 0x84,
    0x53, 0xD1, 0x00, 0xED, 0x20, 0xFC, 0xB1, 0x5B, 0x6A, 0xCB, 0xBE, 0x39, 0x4A, 0x4C, 0x58, 0xCF,
    0xD0, 0xEF, 0xAA, 0xFB, 0x43, 0x4D, 0x33, 0x85, 0x45, 0xF9, 0x02, 0x7F, 0x50, 0x3C, 0x9F, 0xA8,
    0x51, 0xA3, 0x40, 0x8F, 0x92, 0x9D, 0x38, 0xF5, 0xBC, 0xB6, 0xDA, 0x21, 0x10, 0xFF, 0xF3, 0xD2,
    0xCD, 0x0C, 0x13, 0xEC, 0x5F, 0x97, 0x44, 0x17, 0xC4, 0xA7, 0x7E, 0x3D, 0x64, 0x5D, 0x19, 0x73,
    0x60, 0x81, 0x4F, 0xDC, 0x22, 0x2A, 0x90, 0x88, 0x46, 0xEE, 0xB8, 0x14, 0xDE, 0x5E, 0x0B, 0xDB,
    0xE0, 0x32, 0x3A, 0x0A, 0x49, 0x06, 0x24, 0x5C, 0xC2, 0xD3, 0xAC, 0x62, 0x91, 0x95, 0xE4, 0x79,
    0xE7, 0xC8, 0x37, 0x6D, 0x8D, 0xD5, 0x4E, 0xA9, 0x6C, 0x56, 0xF4, 0xEA, 0x65, 0x7A, 0xAE, 0x08,
    0xBA, 0x78, 0x25, 0x2E, 0x1C, 0xA6, 0xB4, 0xC6, 0xE8, 0xDD, 0x74, 0x1F, 0x4B, 0xBD, 0x8B, 0x8A,
    0x70, 0x3E, 0xB5, 0x66, 0x48, 0x03, 0xF6, 0x0E, 0x61, 0x35, 0x57, 0xB9, 0x86, 0xC1, 0x1D, 0x9E,
    0xE1, 0xF8, 0x98, 0x11, 0x69, 0xD9, 0x8E, 0x94, 0x9B, 0x1E, 0x87, 0xE9, 0xCE, 0x55, 0x28, 0xDF,
    0x8C, 0xA1, 0x89, 0x0D, 0xBF, 0xE6, 0x42, 0x68, 0x41, 0x99, 0x2D, 0x0F, 0xB0, 0x54, 0xBB, 0x16,
];

/// AES round constants for 128-bit key expansion (`Rcon[1..=10]`).
const AES_RCON: [u8; 11] = [0x00, 0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1B, 0x36];

/// Pure-Rust FIPS 197 AES-128 block cipher used for AES-CM (CTR mode).
#[derive(Clone, Debug)]
pub struct Aes128Cipher {
    round_keys: [[u8; 16]; 11],
}

impl Aes128Cipher {
    /// Expands a 16-byte (128-bit) AES key into 11 round keys.
    pub fn new(key: &[u8; 16]) -> Self {
        let mut w = [[0u8; 4]; 44];
        for (i, chunk) in key.chunks_exact(4).enumerate() {
            w[i] = [chunk[0], chunk[1], chunk[2], chunk[3]];
        }
        for i in 4..44 {
            let mut temp = w[i - 1];
            if i % 4 == 0 {
                temp = [
                    AES_SBOX[temp[1] as usize] ^ AES_RCON[i / 4],
                    AES_SBOX[temp[2] as usize],
                    AES_SBOX[temp[3] as usize],
                    AES_SBOX[temp[0] as usize],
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
            for c in 0..4 {
                round_keys[r][c * 4..c * 4 + 4].copy_from_slice(&w[r * 4 + c]);
            }
        }
        Self { round_keys }
    }

    /// Encrypts a single 16-byte AES block.
    pub fn encrypt_block(&self, block: [u8; 16]) -> [u8; 16] {
        let mut state = block;
        add_round_key(&mut state, &self.round_keys[0]);

        for round in 1..10 {
            sub_bytes(&mut state);
            shift_rows(&mut state);
            mix_columns(&mut state);
            add_round_key(&mut state, &self.round_keys[round]);
        }

        sub_bytes(&mut state);
        shift_rows(&mut state);
        add_round_key(&mut state, &self.round_keys[10]);
        state
    }
}

#[inline]
fn add_round_key(state: &mut [u8; 16], rk: &[u8; 16]) {
    for (s, k) in state.iter_mut().zip(rk.iter()) {
        *s ^= *k;
    }
}

#[inline]
fn sub_bytes(state: &mut [u8; 16]) {
    for b in state.iter_mut() {
        *b = AES_SBOX[*b as usize];
    }
}

#[inline]
fn shift_rows(s: &mut [u8; 16]) {
    // Row 1: left shift by 1
    let t1 = s[1];
    s[1] = s[5];
    s[5] = s[9];
    s[9] = s[13];
    s[13] = t1;

    // Row 2: left shift by 2
    s.swap(2, 10);
    s.swap(6, 14);

    // Row 3: left shift by 3 (right shift by 1)
    let t3 = s[15];
    s[15] = s[11];
    s[11] = s[7];
    s[7] = s[3];
    s[3] = t3;
}

#[inline]
fn xtime(x: u8) -> u8 {
    (x << 1) ^ (((x >> 7) & 1).wrapping_mul(0x1B))
}

#[inline]
fn mix_columns(s: &mut [u8; 16]) {
    for c in 0..4 {
        let idx = c * 4;
        let s0 = s[idx];
        let s1 = s[idx + 1];
        let s2 = s[idx + 2];
        let s3 = s[idx + 3];
        let t = s0 ^ s1 ^ s2 ^ s3;
        s[idx] = s0 ^ t ^ xtime(s0 ^ s1);
        s[idx + 1] = s1 ^ t ^ xtime(s1 ^ s2);
        s[idx + 2] = s2 ^ t ^ xtime(s2 ^ s3);
        s[idx + 3] = s3 ^ t ^ xtime(s3 ^ s0);
    }
}

/// Formats bytes as uppercase hexadecimal (matching `printhex` in `srtp-aes.c`).
pub fn format_hex(buf: &[u8]) -> String {
    let mut out = String::with_capacity(buf.len() * 2);
    for &b in buf {
        let _ = write!(out, "{b:02X}");
    }
    out
}

/// Prints bytes as uppercase hexadecimal followed by a newline (`printhex`).
pub fn print_hex(buf: &[u8]) {
    println!("{}", format_hex(buf));
}

/// Counter Mode encryption/decryption (16-byte counter) with non-padded truncated tail.
///
/// Mirrors `do_ctr_crypt()` in `modules/access/rtp/srtp.c`.
pub fn do_ctr_crypt(cipher: &Aes128Cipher, ctr: &[u8; 16], data: &mut [u8]) -> VlcResult<()> {
    let mut counter = u128::from_be_bytes(*ctr);
    for chunk in data.chunks_mut(16) {
        let keystream = cipher.encrypt_block(counter.to_be_bytes());
        for (dst, &ks) in chunk.iter_mut().zip(keystream.iter()) {
            *dst ^= ks;
        }
        counter = counter.wrapping_add(1);
    }
    Ok(())
}

/// AES-CM key derivation (`saltlen = 14` bytes), mirroring `do_derive()` in `srtp.c`.
pub fn do_derive(
    prf: &Aes128Cipher,
    salt: &[u8; 14],
    r: &[u8],
    label: SrtpKeyLabel,
    out: &mut [u8],
) -> VlcResult<()> {
    if r.len() >= 14 {
        return Err(VlcError::InvalidArg(format!(
            "SRTP key derivation index length {} must be < 14",
            r.len()
        )));
    }

    let mut iv = [0u8; 16];
    iv[..14].copy_from_slice(salt);
    iv[13 - r.len()] ^= label as u8;
    for (i, &rb) in r.iter().enumerate() {
        iv[16 - r.len() + i] ^= rb;
    }

    out.fill(0);
    do_ctr_crypt(prf, &iv, out)
}

/// AES-CM for RTP (`salt = 4` network-order words / 14 bytes + 2 nul bytes).
///
/// Mirrors `rtp_crypt()` in `modules/access/rtp/srtp.c`.
/// `salt`, `ssrc`, `roc`, and `seq` are supplied as host-order integers representing
/// the big-endian RTP/SRTP fields (`salt[0..4]` matching `htonl(...)` in C).
pub fn rtp_crypt(
    cipher: &Aes128Cipher,
    ssrc: u32,
    roc: u32,
    seq: u16,
    salt: &[u32; 4],
    data: &mut [u8],
) -> VlcResult<()> {
    let counter_words = [
        salt[0],
        salt[1] ^ ssrc,
        salt[2] ^ roc,
        salt[3] ^ ((seq as u32) << 16),
    ];
    let mut counter = [0u8; 16];
    for (i, &w) in counter_words.iter().enumerate() {
        counter[i * 4..i * 4 + 4].copy_from_slice(&w.to_be_bytes());
    }
    do_ctr_crypt(cipher, &counter, data)
}

/// AES-CM key derivation test vectors (`test_derivation()` in `srtp-aes.c`).
pub fn test_derivation() -> VlcResult<()> {
    let r = [0u8; 6];
    let prf = Aes128Cipher::new(&DERIVATION_KEY);

    let mut cipher_key = [0u8; 16];
    do_derive(&prf, &DERIVATION_SALT, &r, SrtpKeyLabel::SrtpCrypt, &mut cipher_key)?;
    if cipher_key != GOOD_CIPHER {
        return Err(VlcError::Generic("SRTP cipher key derivation test failed".into()));
    }

    let mut cipher_salt = [0u8; 14];
    do_derive(&prf, &DERIVATION_SALT, &r, SrtpKeyLabel::SrtpSalt, &mut cipher_salt)?;
    if cipher_salt != GOOD_SALT {
        return Err(VlcError::Generic("SRTP cipher salt derivation test failed".into()));
    }

    let mut auth_key = [0u8; 94];
    do_derive(&prf, &DERIVATION_SALT, &r, SrtpKeyLabel::SrtpAuth, &mut auth_key)?;
    if auth_key != GOOD_AUTH {
        return Err(VlcError::Generic("SRTP auth key derivation test failed".into()));
    }

    Ok(())
}

/// AES-CM keystream test vectors (`test_keystream()` in `srtp-aes.c`).
pub fn test_keystream() -> VlcResult<()> {
    let mut buf = vec![0u8; KEYSTREAM_LEN];
    let hd = Aes128Cipher::new(&KEYSTREAM_KEY);

    rtp_crypt(&hd, 0, 0, 0, &KEYSTREAM_SALT, &mut buf)?;

    if buf[..GOOD_KEYSTREAM_START.len()] != GOOD_KEYSTREAM_START {
        return Err(VlcError::Generic("SRTP keystream start mismatch".into()));
    }
    if buf[KEYSTREAM_LEN - GOOD_KEYSTREAM_END.len()..] != GOOD_KEYSTREAM_END {
        return Err(VlcError::Generic("SRTP keystream end mismatch".into()));
    }
    Ok(())
}

/// Runs both SRTP AES-CM vector suites (`srtp_test()` in `srtp-aes.c`).
pub fn srtp_test() -> VlcResult<()> {
    test_derivation()?;
    test_keystream()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aes128_fips197_appendix_b_vector() {
        let key: [u8; 16] = [
            0x2B, 0x7E, 0x15, 0x16, 0x28, 0xAE, 0xD2, 0xA6, 0xAB, 0xF7, 0x15, 0x88, 0x09, 0xCF,
            0x4F, 0x3C,
        ];
        let pt: [u8; 16] = [
            0x32, 0x43, 0xF6, 0xA8, 0x88, 0x5A, 0x30, 0x8D, 0x31, 0x31, 0x98, 0xA2, 0xE0, 0x37,
            0x07, 0x34,
        ];
        let expected: [u8; 16] = [
            0x39, 0x25, 0x84, 0x1D, 0x02, 0xDC, 0x09, 0xFB, 0xDC, 0x11, 0x85, 0x97, 0x19, 0x6A,
            0x0B, 0x32,
        ];
        let cipher = Aes128Cipher::new(&key);
        assert_eq!(cipher.encrypt_block(pt), expected);
    }

    #[test]
    fn test_srtp_key_derivation_vectors() {
        test_derivation().expect("RFC 3711 Appendix B.3 derivation vectors must match");
    }

    #[test]
    fn test_srtp_aes_cm_keystream_vectors() {
        test_keystream().expect("RFC 3711 Appendix B.2 AES-CM keystream vectors must match");
    }

    #[test]
    fn test_ctr_truncated_block_and_derive_validation() {
        let cipher = Aes128Cipher::new(&KEYSTREAM_KEY);
        let ctr = [0xF0u8; 16];
        let original = b"MediaStrike SRTP CTR partial block!".to_vec();
        let mut buf = original.clone();

        do_ctr_crypt(&cipher, &ctr, &mut buf).unwrap();
        assert_ne!(buf, original);
        do_ctr_crypt(&cipher, &ctr, &mut buf).unwrap();
        assert_eq!(buf, original);

        let mut out = [0u8; 16];
        let err = do_derive(
            &cipher,
            &DERIVATION_SALT,
            &[0u8; 14],
            SrtpKeyLabel::SrtpCrypt,
            &mut out,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert_eq!(format_hex(&[0x0A, 0xFF, 0x19]), "0AFF19");
    }
}
