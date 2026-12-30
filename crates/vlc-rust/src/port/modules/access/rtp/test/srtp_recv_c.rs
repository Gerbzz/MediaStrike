//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/test/srtp-recv.c`.
//!
//! Upstream provenance:
//! - Source: `modules/access/rtp/test/srtp-recv.c` (testing `modules/access/rtp/srtp.h` / `srtp.c`)
//! - Copyright (C) 2007 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Implements a self-contained safe pure-Rust SRTP test harness and underlying
//! AES-128-CM + HMAC-SHA1 SRTP session engine (key derivation, RCC mode 1/2/3
//! Roll-Over-Counter carry, 64-packet sliding replay window, packet encryption,
//! and authentication) matching the behavior exercised by `srtp-recv.c`.

use crate::prelude::*;
use std::fmt;

/// Do not encrypt SRTP packets (`SRTP_UNENCRYPTED`).
pub const SRTP_UNENCRYPTED: u32 = 0x01;
/// Do not encrypt SRTCP packets (`SRTCP_UNENCRYPTED`).
pub const SRTCP_UNENCRYPTED: u32 = 0x02;
/// Authenticate only SRTCP packets (`SRTP_UNAUTHENTICATED`).
pub const SRTP_UNAUTHENTICATED: u32 = 0x04;
/// Use Roll-over-Counter Carry mode 1 (`SRTP_RCC_MODE1`).
pub const SRTP_RCC_MODE1: u32 = 0x10;
/// Use Roll-over-Counter Carry mode 2 (`SRTP_RCC_MODE2`).
pub const SRTP_RCC_MODE2: u32 = 0x20;
/// Use Roll-over-Counter Carry mode 3 (`SRTP_RCC_MODE3`, insecure).
pub const SRTP_RCC_MODE3: u32 = 0x30;
/// Mask for valid SRTP session flags (`SRTP_FLAGS_MASK`).
pub const SRTP_FLAGS_MASK: u32 = 0x37;

/// No encryption (`SRTP_ENCR_NULL`).
pub const SRTP_ENCR_NULL: i32 = 0;
/// AES counter mode (`SRTP_ENCR_AES_CM`).
pub const SRTP_ENCR_AES_CM: i32 = 1;
/// AES F8 mode (`SRTP_ENCR_AES_F8`, not implemented).
pub const SRTP_ENCR_AES_F8: i32 = 2;

/// No authentication code (`SRTP_AUTH_NULL`).
pub const SRTP_AUTH_NULL: i32 = 0;
/// HMAC-SHA1 authentication (`SRTP_AUTH_HMAC_SHA1`).
pub const SRTP_AUTH_HMAC_SHA1: i32 = 1;

/// AES counter mode PRF (`SRTP_PRF_AES_CM`).
pub const SRTP_PRF_AES_CM: i32 = 0;

/// POSIX `EINVAL` error code returned for malformed inputs/packets.
pub const EINVAL: i32 = 22;
/// POSIX `ENOSPC` error code returned when the output buffer is too small.
pub const ENOSPC: i32 = 28;
/// POSIX `EACCES` error code returned for replay or authentication failures.
pub const EACCES: i32 = 13;

const SRTP_CRYPT_LABEL: u8 = 0;
const SRTP_AUTH_LABEL: u8 = 1;
const SRTP_SALT_LABEL: u8 = 2;
const SRTCP_CRYPT_LABEL: u8 = 3;
const SRTCP_AUTH_LABEL: u8 = 4;
const SRTCP_SALT_LABEL: u8 = 5;

/// Typed error returned by SRTP operations, matching POSIX errno values used in `srtp.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SrtpError {
    /// Malformed packet, invalid key/salt, or unsupported parameters (`EINVAL`).
    InvalidArg,
    /// Provided buffer capacity is smaller than required (`ENOSPC`).
    NoSpace,
    /// Replay attack, out-of-window sequence, or MAC verification failure (`EACCES`).
    Access,
}

impl SrtpError {
    /// Converts this error into the POSIX errno constant expected by `srtp-recv.c`.
    pub const fn to_errno(self) -> i32 {
        match self {
            Self::InvalidArg => EINVAL,
            Self::NoSpace => ENOSPC,
            Self::Access => EACCES,
        }
    }
}

impl fmt::Display for SrtpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArg => write!(f, "invalid SRTP argument or malformed packet (EINVAL)"),
            Self::NoSpace => write!(f, "SRTP output buffer too small (ENOSPC)"),
            Self::Access => write!(f, "SRTP authentication or replay check failed (EACCES)"),
        }
    }
}

impl std::error::Error for SrtpError {}

impl From<SrtpError> for VlcError {
    fn from(err: SrtpError) -> Self {
        match err {
            SrtpError::InvalidArg => VlcError::InvalidArg(err.to_string()),
            SrtpError::NoSpace => VlcError::Generic(err.to_string()),
            SrtpError::Access => VlcError::Generic(err.to_string()),
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum CipherKind {
    Null,
    Aes128Cm,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum AuthKind {
    Null,
    HmacSha1,
}

const fn gf_xtime(a: u8) -> u8 {
    let shifted = a << 1;
    if (a & 0x80) != 0 {
        shifted ^ 0x1b
    } else {
        shifted
    }
}

const fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut acc = 0u8;
    let mut i = 0;
    while i < 8 {
        if (b & 1) != 0 {
            acc ^= a;
        }
        a = gf_xtime(a);
        b >>= 1;
        i += 1;
    }
    acc
}

const fn gf_inv(a: u8) -> u8 {
    if a == 0 {
        return 0;
    }
    // Fermat's Little Theorem in GF(2^8): a^254 = a^(-1)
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

const fn build_aes_sbox() -> [u8; 256] {
    let mut box_arr = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        let b = gf_inv(i as u8);
        box_arr[i] = b
            ^ b.rotate_left(1)
            ^ b.rotate_left(2)
            ^ b.rotate_left(3)
            ^ b.rotate_left(4)
            ^ 0x63;
        i += 1;
    }
    box_arr
}

const AES_SBOX: [u8; 256] = build_aes_sbox();
const AES_RCON: [u8; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];

/// Pure-Rust FIPS-197 AES-128 forward block cipher for AES-CM (CTR mode).
#[derive(Clone, Default)]
struct Aes128 {
    round_keys: [[u8; 16]; 11],
}

impl fmt::Debug for Aes128 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Aes128").finish_non_exhaustive()
    }
}

impl Aes128 {
    fn new(key: &[u8; 16]) -> Self {
        let mut w = [0u8; 176];
        w[..16].copy_from_slice(key);

        let mut i = 4usize;
        while i < 44 {
            let prev = (i - 1) * 4;
            let mut temp = [w[prev], w[prev + 1], w[prev + 2], w[prev + 3]];
            if i % 4 == 0 {
                temp = [
                    AES_SBOX[temp[1] as usize] ^ AES_RCON[(i / 4) - 1],
                    AES_SBOX[temp[2] as usize],
                    AES_SBOX[temp[3] as usize],
                    AES_SBOX[temp[0] as usize],
                ];
            }
            let back = (i - 4) * 4;
            let dst = i * 4;
            w[dst] = w[back] ^ temp[0];
            w[dst + 1] = w[back + 1] ^ temp[1];
            w[dst + 2] = w[back + 2] ^ temp[2];
            w[dst + 3] = w[back + 3] ^ temp[3];
            i += 1;
        }

        let mut round_keys = [[0u8; 16]; 11];
        for (rk, chunk) in round_keys.iter_mut().zip(w.chunks_exact(16)) {
            rk.copy_from_slice(chunk);
        }
        Self { round_keys }
    }

    fn encrypt_block(&self, block: [u8; 16]) -> [u8; 16] {
        let mut s = block;
        add_round_key(&mut s, &self.round_keys[0]);

        for round in 1..10 {
            sub_bytes(&mut s);
            shift_rows(&mut s);
            mix_columns(&mut s);
            add_round_key(&mut s, &self.round_keys[round]);
        }

        sub_bytes(&mut s);
        shift_rows(&mut s);
        add_round_key(&mut s, &self.round_keys[10]);
        s
    }

    fn ctr_crypt(&self, iv: &[u8; 16], data: &mut [u8]) {
        let mut counter = u128::from_be_bytes(*iv);
        for chunk in data.chunks_mut(16) {
            let keystream = self.encrypt_block(counter.to_be_bytes());
            for (b, ks) in chunk.iter_mut().zip(keystream.iter()) {
                *b ^= *ks;
            }
            counter = counter.wrapping_add(1);
        }
    }
}

fn add_round_key(state: &mut [u8; 16], round_key: &[u8; 16]) {
    for (s, k) in state.iter_mut().zip(round_key.iter()) {
        *s ^= *k;
    }
}

fn sub_bytes(state: &mut [u8; 16]) {
    for s in state.iter_mut() {
        *s = AES_SBOX[*s as usize];
    }
}

fn shift_rows(s: &mut [u8; 16]) {
    // Row 1: left shift 1
    let tmp = s[1];
    s[1] = s[5];
    s[5] = s[9];
    s[9] = s[13];
    s[13] = tmp;

    // Row 2: left shift 2
    s.swap(2, 10);
    s.swap(6, 14);

    // Row 3: left shift 3 (right shift 1)
    let tmp = s[15];
    s[15] = s[11];
    s[11] = s[7];
    s[7] = s[3];
    s[3] = tmp;
}

fn mix_columns(s: &mut [u8; 16]) {
    for col in s.chunks_exact_mut(4) {
        let s0 = col[0];
        let s1 = col[1];
        let s2 = col[2];
        let s3 = col[3];
        let t = s0 ^ s1 ^ s2 ^ s3;
        col[0] = s0 ^ t ^ gf_xtime(s0 ^ s1);
        col[1] = s1 ^ t ^ gf_xtime(s1 ^ s2);
        col[2] = s2 ^ t ^ gf_xtime(s2 ^ s3);
        col[3] = s3 ^ t ^ gf_xtime(s3 ^ s0);
    }
}

/// Incremental FIPS 180-4 SHA-1 hasher.
struct Sha1 {
    state: [u32; 5],
    buf: [u8; 64],
    buf_len: usize,
    total_bytes: u64,
}

impl Sha1 {
    fn new() -> Self {
        Self {
            state: [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476, 0xc3d2_e1f0],
            buf: [0u8; 64],
            buf_len: 0,
            total_bytes: 0,
        }
    }

    fn process_block(block: &[u8; 64], state: &mut [u32; 5]) {
        let mut w = [0u32; 80];
        for (i, chunk) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        for t in 16..80 {
            w[t] = (w[t - 3] ^ w[t - 8] ^ w[t - 14] ^ w[t - 16]).rotate_left(1);
        }

        let [mut a, mut b, mut c, mut d, mut e] = *state;
        for (t, &wt) in w.iter().enumerate() {
            let (f, k) = match t {
                0..=19 => ((b & c) | ((!b) & d), 0x5a82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9_eba1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdcu32),
                _ => (b ^ c ^ d, 0xca62_c1d6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wt);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_bytes = self.total_bytes.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let take = data.len().min(64 - self.buf_len);
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                Self::process_block(&self.buf, &mut self.state);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            Self::process_block(&block, &mut self.state);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize(mut self) -> [u8; 20] {
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            self.buf[self.buf_len..64].fill(0);
            Self::process_block(&self.buf, &mut self.state);
            self.buf_len = 0;
        }
        self.buf[self.buf_len..56].fill(0);
        let bit_len = self.total_bytes.wrapping_mul(8);
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        Self::process_block(&self.buf, &mut self.state);

        let mut out = [0u8; 20];
        for (chunk, word) in out.chunks_exact_mut(4).zip(self.state.iter()) {
            chunk.copy_from_slice(&word.to_be_bytes());
        }
        out
    }
}

/// Computes RFC 2104 HMAC-SHA1 over concatenated `parts`.
fn hmac_sha1(key: &[u8], parts: &[&[u8]]) -> [u8; 20] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let mut h = Sha1::new();
        h.update(key);
        k_block[..20].copy_from_slice(&h.finalize());
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k_block[i];
        opad[i] ^= k_block[i];
    }

    let mut inner = Sha1::new();
    inner.update(&ipad);
    for part in parts {
        inner.update(part);
    }
    let inner_digest = inner.finalize();

    let mut outer = Sha1::new();
    outer.update(&opad);
    outer.update(&inner_digest);
    outer.finalize()
}

#[derive(Debug, Clone)]
struct SrtpProto {
    cipher_kind: CipherKind,
    auth_kind: AuthKind,
    cipher: Option<Aes128>,
    mac_key: [u8; 20],
    window: u64,
    salt: [u8; 16],
}

impl SrtpProto {
    fn new(cipher_kind: CipherKind, auth_kind: AuthKind) -> Self {
        Self {
            cipher_kind,
            auth_kind,
            cipher: None,
            mac_key: [0u8; 20],
            window: 0,
            salt: [0u8; 16],
        }
    }
}

/// Pure-Rust representation of `srtp_session_t` from `modules/access/rtp/srtp.c`.
#[derive(Debug, Clone)]
pub struct SrtpSession {
    rtp: SrtpProto,
    #[allow(dead_code)]
    rtcp: SrtpProto,
    flags: u32,
    rtcp_index: u32,
    rtp_roc: u32,
    rtp_seq: u16,
    rtp_rcc: u16,
    tag_len: usize,
}

impl SrtpSession {
    fn rcc_mode(&self) -> u32 {
        (self.flags >> 4) & 3
    }

    /// Sets the Roll-over-Counter Carry (RCC) rate (`srtp_setrcc_rate`).
    ///
    /// # Panics
    /// Panics if `rate == 0`, matching `assert(rate != 0)` in `srtp.c`.
    pub fn set_rcc_rate(&mut self, rate: u16) {
        assert!(rate != 0, "RCC rate must not be zero");
        self.rtp_rcc = rate;
    }

    /// Sets master key and master salt (`srtp_setkey`).
    pub fn set_key(&mut self, key: &[u8], salt: &[u8]) -> Result<(), SrtpError> {
        if salt.len() != 14 {
            return Err(SrtpError::InvalidArg);
        }
        let key_arr: &[u8; 16] = key.try_into().map_err(|_| SrtpError::InvalidArg)?;
        let prf = Aes128::new(key_arr);

        let r_rtp = [0u8; 6];
        let mut rtp_crypt_key = [0u8; 16];
        let mut rtp_auth_key = [0u8; 20];
        let mut rtp_salt = [0u8; 14];
        do_derive(&prf, salt, &r_rtp, SRTP_CRYPT_LABEL, &mut rtp_crypt_key);
        do_derive(&prf, salt, &r_rtp, SRTP_AUTH_LABEL, &mut rtp_auth_key);
        do_derive(&prf, salt, &r_rtp, SRTP_SALT_LABEL, &mut rtp_salt);

        if self.rtp.cipher_kind == CipherKind::Aes128Cm {
            self.rtp.cipher = Some(Aes128::new(&rtp_crypt_key));
        }
        self.rtp.mac_key = rtp_auth_key;
        self.rtp.salt[..14].copy_from_slice(&rtp_salt);
        self.rtp.salt[14..16].fill(0);

        let r_rtcp = self.rtcp_index.to_be_bytes();
        let mut rtcp_crypt_key = [0u8; 16];
        let mut rtcp_auth_key = [0u8; 20];
        let mut rtcp_salt = [0u8; 14];
        do_derive(&prf, salt, &r_rtcp, SRTCP_CRYPT_LABEL, &mut rtcp_crypt_key);
        do_derive(&prf, salt, &r_rtcp, SRTCP_AUTH_LABEL, &mut rtcp_auth_key);
        do_derive(&prf, salt, &r_rtcp, SRTCP_SALT_LABEL, &mut rtcp_salt);

        if self.rtcp.cipher_kind == CipherKind::Aes128Cm {
            self.rtcp.cipher = Some(Aes128::new(&rtcp_crypt_key));
        }
        self.rtcp.mac_key = rtcp_auth_key;
        self.rtcp.salt[..14].copy_from_slice(&rtcp_salt);
        self.rtcp.salt[14..16].fill(0);

        Ok(())
    }

    /// Sets master key and master salt from hexadecimal strings (`srtp_setkeystring`).
    pub fn set_key_string(&mut self, key: &str, salt: &str) -> Result<(), SrtpError> {
        let mut bkey = [0u8; 16];
        let mut bsalt = [0u8; 14];
        let bkeylen = hexstring(key, &mut bkey).ok_or(SrtpError::InvalidArg)?;
        let bsaltlen = hexstring(salt, &mut bsalt).ok_or(SrtpError::InvalidArg)?;
        self.set_key(&bkey[..bkeylen], &bsalt[..bsaltlen])
    }

    /// Encrypts and authenticates an RTP packet in place (`srtp_send`).
    pub fn send(
        &mut self,
        buf: &mut [u8],
        lenp: &mut usize,
        bufsize: usize,
    ) -> Result<(), SrtpError> {
        let len = *lenp;
        if len < 12 || buf.len() < len {
            return Err(SrtpError::InvalidArg);
        }

        let mut tag_len = 0usize;
        let mut roc_len = 0usize;

        if (self.flags & SRTP_UNAUTHENTICATED) == 0 {
            tag_len = self.tag_len;
            let rcc_mode = self.rcc_mode();
            if rcc_mode != 0 {
                debug_assert!(tag_len >= 4);
                debug_assert!(self.rtp_rcc != 0);
                if rtp_seq(&buf[..len]) % self.rtp_rcc == 0 {
                    roc_len = 4;
                    if rcc_mode == 3 {
                        tag_len = 0;
                    } else {
                        tag_len -= 4;
                    }
                } else if (rcc_mode & 1) != 0 {
                    tag_len = 0;
                }
            }
            *lenp = len + roc_len + tag_len;
        }

        let effective_cap = bufsize.min(buf.len());
        if effective_cap < *lenp {
            return Err(SrtpError::NoSpace);
        }

        self.srtp_crypt(&mut buf[..len])?;

        if (self.flags & SRTP_UNAUTHENTICATED) == 0 {
            let roc = self.compute_roc(rtp_seq(&buf[..len]));
            let tag = rtp_digest(&self.rtp, &buf[..len], roc);
            let mut pos = len;
            if roc_len != 0 {
                buf[pos..pos + 4].copy_from_slice(&self.rtp_roc.to_be_bytes());
                pos += 4;
            }
            buf[pos..pos + tag_len].copy_from_slice(&tag[..tag_len]);
        }

        Ok(())
    }

    /// Authenticates and decrypts an SRTP packet in place (`srtp_recv`).
    pub fn recv(&mut self, buf: &mut [u8], lenp: &mut usize) -> Result<(), SrtpError> {
        let mut len = *lenp;
        if len < 12 || buf.len() < len {
            return Err(SrtpError::InvalidArg);
        }

        if (self.flags & SRTP_UNAUTHENTICATED) == 0 {
            let mut tag_len = self.tag_len;
            let mut roc_len = 0usize;
            let rcc_mode = self.rcc_mode();

            if rcc_mode != 0 {
                if rtp_seq(&buf[..len]) % self.rtp_rcc == 0 {
                    roc_len = 4;
                    if rcc_mode == 3 {
                        tag_len = 0;
                    } else {
                        tag_len -= 4;
                    }
                } else if (rcc_mode & 1) != 0 {
                    tag_len = 0;
                }
            }

            if len < 12 + roc_len + tag_len {
                return Err(SrtpError::InvalidArg);
            }
            len -= roc_len + tag_len;

            let roc = self.compute_roc(rtp_seq(&buf[..len]));
            let rcc = if roc_len != 0 {
                debug_assert_eq!(roc_len, 4);
                u32::from_be_bytes([buf[len], buf[len + 1], buf[len + 2], buf[len + 3]])
            } else {
                roc
            };

            let tag = rtp_digest(&self.rtp, &buf[..len], rcc);
            if buf[len + roc_len..len + roc_len + tag_len] != tag[..tag_len] {
                return Err(SrtpError::Access);
            }

            if roc_len != 0 {
                self.rtp_roc = self.rtp_roc.wrapping_add(rcc.wrapping_sub(roc));
                debug_assert_eq!(self.compute_roc(rtp_seq(&buf[..len])), rcc);
            }
            *lenp = len;
        }

        self.srtp_crypt(&mut buf[..len])
    }

    fn compute_roc(&self, seq: u16) -> u32 {
        let mut roc = self.rtp_roc;
        if seq.wrapping_sub(self.rtp_seq) < 0x8000 {
            if seq < self.rtp_seq {
                roc = roc.wrapping_add(1);
            }
        } else if seq > self.rtp_seq {
            roc = roc.wrapping_sub(1);
        }
        roc
    }

    fn srtp_crypt(&mut self, pkt: &mut [u8]) -> Result<(), SrtpError> {
        let len = pkt.len();
        debug_assert!(len >= 12);

        if (pkt[0] >> 6) != 2 {
            return Err(SrtpError::InvalidArg);
        }

        let mut offset = 12usize + ((pkt[0] & 0x0f) as usize) * 4;
        if (pkt[0] & 0x10) != 0 {
            offset += 4;
            if len < offset {
                return Err(SrtpError::InvalidArg);
            }
            // Mirrors `memcpy(&extlen, buf + offset - 2, 2); offset += htons(extlen);` in srtp.c.
            let extlen = u16::from_be_bytes([pkt[offset - 2], pkt[offset - 1]]) as usize;
            offset += extlen;
        }

        if len < offset {
            return Err(SrtpError::InvalidArg);
        }

        let seq = rtp_seq(pkt);
        let roc = self.compute_roc(seq);
        let ssrc_bytes = [pkt[8], pkt[9], pkt[10], pkt[11]];

        let diff = seq.wrapping_sub(self.rtp_seq) as i16;
        if diff > 0 {
            let shift = diff as u32;
            self.rtp.window = if shift >= 64 {
                0
            } else {
                self.rtp.window << shift
            };
            self.rtp.window |= 1u64;
            self.rtp_seq = seq;
            self.rtp_roc = roc;
        } else {
            let back = diff.unsigned_abs() as u32;
            if back >= 64 || ((self.rtp.window >> back) & 1) != 0 {
                return Err(SrtpError::Access);
            }
            self.rtp.window |= 1u64 << back;
        }

        if (self.flags & SRTP_UNENCRYPTED) != 0 {
            return Ok(());
        }

        if let Some(cipher) = &self.rtp.cipher {
            let mut iv = self.rtp.salt;
            for i in 0..4 {
                iv[4 + i] ^= ssrc_bytes[i];
            }
            let roc_bytes = roc.to_be_bytes();
            for i in 0..4 {
                iv[8 + i] ^= roc_bytes[i];
            }
            let seq_bytes = seq.to_be_bytes();
            iv[12] ^= seq_bytes[0];
            iv[13] ^= seq_bytes[1];

            cipher.ctr_crypt(&iv, &mut pkt[offset..len]);
        }

        Ok(())
    }
}

fn do_derive(prf: &Aes128, salt: &[u8], r: &[u8], label: u8, out: &mut [u8]) {
    let mut iv = [0u8; 16];
    iv[..14].copy_from_slice(&salt[..14]);
    let rlen = r.len();
    debug_assert!(rlen < 14);
    iv[13 - rlen] ^= label;
    for (i, &rb) in r.iter().enumerate() {
        iv[16 - rlen + i] ^= rb;
    }
    out.fill(0);
    prf.ctr_crypt(&iv, out);
}

fn hexdigit(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'A'..=b'F' => Some(c - b'A' + 0x0a),
        b'a'..=b'f' => Some(c - b'a' + 0x0a),
        _ => None,
    }
}

fn hexstring(input: &str, out: &mut [u8]) -> Option<usize> {
    let bytes = input.as_bytes();
    if bytes.len() > 2 * out.len() || (bytes.len() & 1) != 0 {
        return None;
    }
    for (i, pair) in bytes.chunks_exact(2).enumerate() {
        let a = hexdigit(pair[0])?;
        let b = hexdigit(pair[1])?;
        out[i] = (a << 4) | b;
    }
    Some(bytes.len() / 2)
}

#[inline]
fn rtp_seq(buf: &[u8]) -> u16 {
    u16::from_be_bytes([buf[2], buf[3]])
}

fn rtp_digest(proto: &SrtpProto, data: &[u8], roc: u32) -> [u8; 20] {
    match proto.auth_kind {
        AuthKind::Null => [0u8; 20],
        AuthKind::HmacSha1 => {
            let roc_bytes = roc.to_be_bytes();
            hmac_sha1(&proto.mac_key, &[data, &roc_bytes])
        }
    }
}

/// Allocates a Secure RTP one-way session (`srtp_create` from `modules/access/rtp/srtp.c`).
pub fn srtp_create(
    encr: i32,
    auth: i32,
    tag_len: usize,
    prf: i32,
    flags: u32,
) -> Option<SrtpSession> {
    if (flags & !SRTP_FLAGS_MASK) != 0 {
        return None;
    }

    let cipher_kind = match encr {
        SRTP_ENCR_NULL => CipherKind::Null,
        SRTP_ENCR_AES_CM => CipherKind::Aes128Cm,
        _ => return None,
    };

    let (auth_kind, max_dlen) = match auth {
        SRTP_AUTH_NULL => (AuthKind::Null, 0usize),
        SRTP_AUTH_HMAC_SHA1 => (AuthKind::HmacSha1, 20usize),
        _ => return None,
    };

    if tag_len > max_dlen {
        return None;
    }

    if prf != SRTP_PRF_AES_CM {
        return None;
    }

    let rcc_mode = (flags >> 4) & 3;
    if rcc_mode != 0 && tag_len < 4 {
        return None;
    }

    Some(SrtpSession {
        rtp: SrtpProto::new(cipher_kind, auth_kind),
        rtcp: SrtpProto::new(cipher_kind, auth_kind),
        flags,
        rtcp_index: 0,
        rtp_roc: 0,
        rtp_seq: 0,
        rtp_rcc: 1,
        tag_len,
    })
}

/// Releases an SRTP session (`srtp_destroy` from `modules/access/rtp/srtp.c`).
pub fn srtp_destroy(session: SrtpSession) {
    drop(session);
}

/// Sets the RCC carry rate on an SRTP session (`srtp_setrcc_rate`).
pub fn srtp_setrcc_rate(session: &mut SrtpSession, rate: u16) {
    session.set_rcc_rate(rate);
}

/// Sets master key and master salt from byte slices (`srtp_setkey`).
pub fn srtp_setkey(session: &mut SrtpSession, key: &[u8], salt: &[u8]) -> i32 {
    match session.set_key(key, salt) {
        Ok(()) => 0,
        Err(e) => e.to_errno(),
    }
}

/// Sets master key and master salt from hexadecimal strings (`srtp_setkeystring`).
pub fn srtp_setkeystring(session: &mut SrtpSession, key: &str, salt: &str) -> i32 {
    match session.set_key_string(key, salt) {
        Ok(()) => 0,
        Err(e) => e.to_errno(),
    }
}

/// Encrypts and authenticates an RTP packet (`srtp_send`).
pub fn srtp_send(
    session: &mut SrtpSession,
    buf: &mut [u8],
    lenp: &mut usize,
    bufsize: usize,
) -> i32 {
    match session.send(buf, lenp, bufsize) {
        Ok(()) => 0,
        Err(e) => e.to_errno(),
    }
}

/// Authenticates and decrypts an SRTP packet (`srtp_recv`).
pub fn srtp_recv(session: &mut SrtpSession, buf: &mut [u8], lenp: &mut usize) -> i32 {
    match session.recv(buf, lenp) {
        Ok(()) => 0,
        Err(e) => e.to_errno(),
    }
}

/// Executes the exact test sequence from `main()` in `modules/access/rtp/test/srtp-recv.c`.
pub fn run_srtp_recv_test() -> VlcResult<()> {
    let key = "123456789ABCDEF0123456789ABCDEF0";
    let salt = "1234567890123456789012345678";

    // Too big tag length
    let se_bad_big = srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 21, SRTP_PRF_AES_CM, 0);
    assert!(se_bad_big.is_none());

    // Too short tag length for RCC mode 1
    let se_bad_short = srtp_create(
        SRTP_ENCR_AES_CM,
        SRTP_AUTH_HMAC_SHA1,
        3,
        SRTP_PRF_AES_CM,
        SRTP_RCC_MODE1,
    );
    assert!(se_bad_short.is_none());

    // Initializes encryption and decryption contexts
    let mut se = srtp_create(
        SRTP_ENCR_AES_CM,
        SRTP_AUTH_HMAC_SHA1,
        20,
        SRTP_PRF_AES_CM,
        SRTP_RCC_MODE1,
    )
    .ok_or_else(|| VlcError::Generic("failed to create sender SRTP session".to_string()))?;

    let mut sd = srtp_create(
        SRTP_ENCR_AES_CM,
        SRTP_AUTH_HMAC_SHA1,
        20,
        SRTP_PRF_AES_CM,
        SRTP_RCC_MODE1,
    )
    .ok_or_else(|| VlcError::Generic("failed to create receiver SRTP session".to_string()))?;

    srtp_setrcc_rate(&mut se, 1);
    srtp_setrcc_rate(&mut sd, 1);

    let mut val = srtp_setkeystring(&mut se, key, salt);
    assert_eq!(val, 0);
    val = srtp_setkeystring(&mut sd, key, salt);
    assert_eq!(val, 0);

    let mut buf = [0u8; 1500];
    let mut buf2 = [0u8; 1500];
    let mut len: usize;

    // Invalid SRTP packet (RTP version 0)
    len = 12;
    buf[..len].fill(0);
    val = srtp_send(&mut se, &mut buf, &mut len, 1500);
    assert_eq!(val, EINVAL);

    // Note: in upstream srtp-recv.c line 81, `srtp_recv (sd, buf, &len);` omits `val =`,
    // while `srtp_recv` actually rejects the all-zero 32-byte packet on HMAC check (EACCES).
    len = 32;
    buf[..len].fill(0);
    let recv_zero_val = srtp_recv(&mut sd, &mut buf, &mut len);
    assert_eq!(recv_zero_val, EACCES);

    // Too short packet
    len = 11;
    buf[0] = 0x80;
    val = srtp_send(&mut se, &mut buf, &mut len, 1500);
    assert_eq!(val, EINVAL);

    len = 11;
    val = srtp_recv(&mut sd, &mut buf, &mut len);
    assert_eq!(val, EINVAL);

    // Too short when taking tag into account
    len = 31;
    val = srtp_recv(&mut sd, &mut buf, &mut len);
    assert_eq!(val, EINVAL);

    // Too short when taking RTP extensions into account
    len = 15;
    buf[0] = 0x90;
    val = srtp_send(&mut se, &mut buf, &mut len, 1500);
    assert_eq!(val, EINVAL);

    len = 16;
    buf[0] = 0x90;
    buf[15] = 1;
    val = srtp_send(&mut se, &mut buf, &mut len, 1500);
    assert_eq!(val, EINVAL);

    // Too small buffer (seq=1)
    len = 20;
    buf[..len].fill(0);
    buf[0] = 0x80;
    buf[3] = 1;
    val = srtp_send(&mut se, &mut buf, &mut len, 39);
    assert_eq!(val, ENOSPC);
    assert_eq!(len, 40);

    len = 31;
    val = srtp_recv(&mut sd, &mut buf, &mut len);
    assert_eq!(val, EINVAL);

    // OK (seq=3)
    buf[0] = 0x80;
    buf[3] = 3;
    for i in 0..256 {
        buf[i + 12] = i as u8;
    }
    len = 0x10c;
    val = srtp_send(&mut se, &mut buf, &mut len, 0x120);
    assert_eq!(val, 0);
    assert_eq!(len, 0x120);

    buf2[..len].copy_from_slice(&buf[..len]);
    val = srtp_recv(&mut sd, &mut buf2, &mut len);
    assert_eq!(val, 0);
    assert_eq!(len, 0x10c);
    assert_eq!(
        &buf2[..12],
        &[0x80, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
    );
    for i in 0..256 {
        assert_eq!(buf2[i + 12], i as u8);
    }

    // Replay attack (seq=3)
    len = 0x120;
    val = srtp_recv(&mut sd, &mut buf, &mut len);
    assert_eq!(val, EACCES);
    assert_eq!(len, 0x10c);

    // OK but late (seq=2)
    buf[0] = 0x80;
    buf[3] = 2;
    val = srtp_send(&mut se, &mut buf, &mut len, 0x120);
    assert_eq!(val, 0);
    assert_eq!(len, 0x120);

    buf2[..len].copy_from_slice(&buf[..len]);
    val = srtp_recv(&mut sd, &mut buf2, &mut len);
    assert_eq!(val, 0);
    assert_eq!(len, 0x10c);

    // Late replay attack (seq=3 in upstream comment; buf carries seq=2 already seen)
    len = 0x120;
    val = srtp_recv(&mut sd, &mut buf, &mut len);
    assert_eq!(val, EACCES);
    assert_eq!(len, 0x10c);

    srtp_destroy(se);
    srtp_destroy(sd);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upstream_srtp_recv_main() {
        assert!(run_srtp_recv_test().is_ok());
    }

    #[test]
    fn test_aes128_and_hmac_sha1_vectors() {
        // FIPS-197 Appendix B AES-128 test vector
        let aes_key = [
            0x2b, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6, 0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf,
            0x4f, 0x3c,
        ];
        let pt = [
            0x32, 0x43, 0xf6, 0xa8, 0x88, 0x5a, 0x30, 0x8d, 0x31, 0x31, 0x98, 0xa2, 0xe0, 0x37,
            0x07, 0x34,
        ];
        let expected_ct = [
            0x39, 0x25, 0x84, 0x1d, 0x02, 0xdc, 0x09, 0xfb, 0xdc, 0x11, 0x85, 0x97, 0x19, 0x6a,
            0x0b, 0x32,
        ];
        assert_eq!(Aes128::new(&aes_key).encrypt_block(pt), expected_ct);

        // RFC 2202 HMAC-SHA1 Test Case 1
        let hmac_key = [0x0bu8; 20];
        let digest = hmac_sha1(&hmac_key, &[b"Hi There"]);
        let expected_hmac = [
            0xb6, 0x17, 0x31, 0x86, 0x55, 0x05, 0x72, 0x64, 0xe2, 0x8b, 0xc0, 0xb6, 0xfb, 0x37,
            0x8c, 0x8e, 0xf1, 0x46, 0xbe, 0x00,
        ];
        assert_eq!(digest, expected_hmac);
    }

    #[test]
    fn test_srtp_keystring_and_parameter_validation() {
        // Invalid flags, encryption, auth, and PRF
        assert!(srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0x80).is_none());
        assert!(srtp_create(SRTP_ENCR_AES_F8, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0).is_none());
        assert!(srtp_create(SRTP_ENCR_AES_CM, 99, 10, SRTP_PRF_AES_CM, 0).is_none());
        assert!(srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, 1, 0).is_none());
        assert!(srtp_create(SRTP_ENCR_NULL, SRTP_AUTH_NULL, 1, SRTP_PRF_AES_CM, 0).is_none());

        let mut s = srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0)
            .expect("valid session");

        // Odd-length / non-hex / wrong-size keys must fail with EINVAL
        assert_eq!(
            srtp_setkeystring(&mut s, "123", "1234567890123456789012345678"),
            EINVAL
        );
        assert_eq!(
            srtp_setkeystring(
                &mut s,
                "ZZZZ56789ABCDEF0123456789ABCDEF0",
                "1234567890123456789012345678"
            ),
            EINVAL
        );
        assert_eq!(
            srtp_setkeystring(&mut s, "123456789ABCDEF0123456789ABCDEF0", "1234"),
            EINVAL
        );
    }

    #[test]
    fn test_srtp_roc_rollover_and_tamper_detection() {
        let key = "00112233445566778899AABBCCDDEEFF";
        let salt = "000102030405060708090A0B0C0D";

        let mut se = srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0)
            .expect("sender");
        let mut sd = srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0)
            .expect("receiver");
        assert_eq!(srtp_setkeystring(&mut se, key, salt), 0);
        assert_eq!(srtp_setkeystring(&mut sd, key, salt), 0);

        // Advance sequence monotonically into upper half before wrapping past 0xffff -> 0x0001
        for seq in [0x7000u16, 0xe000u16, 0xffffu16, 0x0001u16] {
            let mut pkt = [0u8; 64];
            pkt[0] = 0x80;
            pkt[2..4].copy_from_slice(&seq.to_be_bytes());
            pkt[8..12].copy_from_slice(&0x1234_5678u32.to_be_bytes());
            pkt[12..20].copy_from_slice(b"payload!");
            let mut len = 20usize;

            assert_eq!(srtp_send(&mut se, &mut pkt, &mut len, 64), 0);
            assert_eq!(len, 30);

            // Tampering with ciphertext must fail authentication
            let mut tampered = pkt;
            tampered[15] ^= 0xff;
            let mut tlen = len;
            assert_eq!(srtp_recv(&mut sd, &mut tampered, &mut tlen), EACCES);

            // Untampered packet must decrypt cleanly across ROC wrap
            let mut rlen = len;
            assert_eq!(srtp_recv(&mut sd, &mut pkt, &mut rlen), 0);
            assert_eq!(rlen, 20);
            assert_eq!(&pkt[12..20], b"payload!");
        }
        assert_eq!(sd.rtp_roc, 1);
    }
}
