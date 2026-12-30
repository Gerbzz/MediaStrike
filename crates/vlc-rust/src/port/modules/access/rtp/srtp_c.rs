//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/srtp.c` (and `srtp.h` API).
//!
//! Secure RTP (SRTP / SRTCP, RFC 3711) session management, AES-128 Counter Mode
//! encryption/key derivation, and HMAC-SHA1 message authentication.
//!
//! Upstream provenance:
//! - Original C implementation: `modules/access/rtp/srtp.c`
//! - Copyright (C) 2007 Rémi Denis-Courmont
//! - Licensed under GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later as part of VideoLAN / VLC.

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

// ---------------------------------------------------------------------------
// Public constants and configuration types (from `modules/access/rtp/srtp.h`)
// ---------------------------------------------------------------------------

/// Do not encrypt SRTP packets.
pub const SRTP_UNENCRYPTED: u32 = 0x1;
/// Do not encrypt SRTCP packets.
pub const SRTCP_UNENCRYPTED: u32 = 0x2;
/// Authenticate only SRTCP packets (skip SRTP authentication).
pub const SRTP_UNAUTHENTICATED: u32 = 0x4;

/// Use Roll-over-Counter Carry mode 1 (integrity protection only for RoC-carrying packets).
pub const SRTP_RCC_MODE1: u32 = 0x10;
/// Use Roll-over-Counter Carry mode 2 (integrity protection for all packets).
pub const SRTP_RCC_MODE2: u32 = 0x20;
/// Use Roll-over-Counter Carry mode 3 (no integrity protection; insecure).
pub const SRTP_RCC_MODE3: u32 = 0x30;

/// Bitmask of all valid SRTP session flags.
pub const SRTP_FLAGS_MASK: u32 = 0x37;

/// SRTP encryption algorithms (MIKEY values).
pub const SRTP_ENCR_NULL: i32 = 0;
pub const SRTP_ENCR_AES_CM: i32 = 1;
pub const SRTP_ENCR_AES_F8: i32 = 2;

/// SRTP authentication algorithms (MIKEY values).
pub const SRTP_AUTH_NULL: i32 = 0;
pub const SRTP_AUTH_HMAC_SHA1: i32 = 1;

/// SRTP pseudo-random functions (MIKEY values).
pub const SRTP_PRF_AES_CM: i32 = 0;

/// SRTP encryption cipher selection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum SrtpEncr {
    Null = SRTP_ENCR_NULL,
    AesCm = SRTP_ENCR_AES_CM,
    AesF8 = SRTP_ENCR_AES_F8,
}

impl SrtpEncr {
    pub const fn from_raw(v: i32) -> Option<Self> {
        match v {
            SRTP_ENCR_NULL => Some(Self::Null),
            SRTP_ENCR_AES_CM => Some(Self::AesCm),
            SRTP_ENCR_AES_F8 => Some(Self::AesF8),
            _ => None,
        }
    }
}

/// SRTP authentication algorithm selection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum SrtpAuth {
    Null = SRTP_AUTH_NULL,
    HmacSha1 = SRTP_AUTH_HMAC_SHA1,
}

impl SrtpAuth {
    pub const fn from_raw(v: i32) -> Option<Self> {
        match v {
            SRTP_AUTH_NULL => Some(Self::Null),
            SRTP_AUTH_HMAC_SHA1 => Some(Self::HmacSha1),
            _ => None,
        }
    }
}

/// SRTP key-derivation pseudo-random function selection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum SrtpPrf {
    AesCm = SRTP_PRF_AES_CM,
}

impl SrtpPrf {
    pub const fn from_raw(v: i32) -> Option<Self> {
        match v {
            SRTP_PRF_AES_CM => Some(Self::AesCm),
            _ => None,
        }
    }
}

/// Key derivation labels from RFC 3711 / `srtp.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(u8)]
enum KeyLabel {
    SrtpCrypt = 0,
    SrtpAuth = 1,
    SrtpSalt = 2,
    SrtcpCrypt = 3,
    SrtcpAuth = 4,
    SrtcpSalt = 5,
}

/// Errors returned by SRTP/SRTCP operations (mirrors `EINVAL`, `EACCES`, `ENOSPC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SrtpError {
    /// Malformed packet, invalid algorithm/flag configuration, or invalid key/salt (`EINVAL`).
    InvalidArgument,
    /// Replay attack, out-of-window sequence, or authentication tag mismatch (`EACCES`).
    AccessDenied,
    /// Caller buffer too small; holds the required byte length (`ENOSPC`).
    NoSpace(usize),
}

impl fmt::Display for SrtpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument => write!(f, "invalid SRTP argument or malformed packet"),
            Self::AccessDenied => write!(f, "SRTP authentication failed or replay detected"),
            Self::NoSpace(req) => write!(f, "SRTP buffer too small (need {req} bytes)"),
        }
    }
}

impl std::error::Error for SrtpError {}

impl From<SrtpError> for VlcError {
    fn from(err: SrtpError) -> Self {
        match err {
            SrtpError::InvalidArgument => VlcError::InvalidArg(err.to_string()),
            SrtpError::AccessDenied => VlcError::Generic(err.to_string()),
            SrtpError::NoSpace(_) => VlcError::Generic(err.to_string()),
        }
    }
}

// ---------------------------------------------------------------------------
// Self-contained AES-128 (FIPS 197) + Counter Mode
// ---------------------------------------------------------------------------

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
    // Fermat's little theorem in GF(2^8): a^254 = a^(-1)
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

const AES_SBOX: [u8; 256] = build_aes_sbox();
const AES_RCON: [u8; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];

#[inline]
const fn xtime(x: u8) -> u8 {
    (x << 1) ^ if (x & 0x80) != 0 { 0x1b } else { 0 }
}

/// Pure-Rust AES-128 key schedule (11 round keys of 16 bytes each).
#[derive(Clone)]
struct Aes128 {
    round_keys: [[u8; 16]; 11],
}

impl Aes128 {
    fn new(key: &[u8; 16]) -> Self {
        let mut w = [[0u8; 4]; 44];
        for i in 0..4 {
            w[i] = [key[4 * i], key[4 * i + 1], key[4 * i + 2], key[4 * i + 3]];
        }
        for i in 4..44 {
            let mut temp = w[i - 1];
            if i % 4 == 0 {
                temp = [
                    AES_SBOX[temp[1] as usize],
                    AES_SBOX[temp[2] as usize],
                    AES_SBOX[temp[3] as usize],
                    AES_SBOX[temp[0] as usize],
                ];
                temp[0] ^= AES_RCON[i / 4 - 1];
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

    fn encrypt_block(&self, block: [u8; 16]) -> [u8; 16] {
        let mut s = block;
        Self::add_round_key(&mut s, &self.round_keys[0]);

        for r in 1..10 {
            Self::sub_bytes(&mut s);
            Self::shift_rows(&mut s);
            Self::mix_columns(&mut s);
            Self::add_round_key(&mut s, &self.round_keys[r]);
        }

        Self::sub_bytes(&mut s);
        Self::shift_rows(&mut s);
        Self::add_round_key(&mut s, &self.round_keys[10]);
        s
    }

    #[inline]
    fn add_round_key(s: &mut [u8; 16], rk: &[u8; 16]) {
        for i in 0..16 {
            s[i] ^= rk[i];
        }
    }

    #[inline]
    fn sub_bytes(s: &mut [u8; 16]) {
        for b in s.iter_mut() {
            *b = AES_SBOX[*b as usize];
        }
    }

    #[inline]
    fn shift_rows(s: &mut [u8; 16]) {
        // Row 1
        let t1 = s[1];
        s[1] = s[5];
        s[5] = s[9];
        s[9] = s[13];
        s[13] = t1;
        // Row 2
        s.swap(2, 10);
        s.swap(6, 14);
        // Row 3
        let t3 = s[15];
        s[15] = s[11];
        s[11] = s[7];
        s[7] = s[3];
        s[3] = t3;
    }

    #[inline]
    fn mix_columns(s: &mut [u8; 16]) {
        for col in 0..4 {
            let i = col * 4;
            let (s0, s1, s2, s3) = (s[i], s[i + 1], s[i + 2], s[i + 3]);
            let t = s0 ^ s1 ^ s2 ^ s3;
            s[i] ^= t ^ xtime(s0 ^ s1);
            s[i + 1] ^= t ^ xtime(s1 ^ s2);
            s[i + 2] ^= t ^ xtime(s2 ^ s3);
            s[i + 3] ^= t ^ xtime(s3 ^ s0);
        }
    }
}

#[derive(Clone)]
enum SrtpCipher {
    None,
    AesCm(Option<Aes128>),
}

impl SrtpCipher {
    fn set_key(&mut self, key: &[u8; 16]) {
        if let Self::AesCm(slot) = self {
            *slot = Some(Aes128::new(key));
        }
    }

    /// Counter-mode encryption/decryption with non-padded truncated final block.
    fn ctr_crypt(&self, ctr: &[u8; 16], data: &mut [u8]) {
        let aes = match self {
            Self::None => return,
            Self::AesCm(Some(aes)) => aes,
            Self::AesCm(None) => return,
        };
        let mut counter = *ctr;
        for chunk in data.chunks_mut(16) {
            let keystream = aes.encrypt_block(counter);
            for (d, k) in chunk.iter_mut().zip(keystream.iter()) {
                *d ^= *k;
            }
            increment_be_128(&mut counter);
        }
    }
}

#[inline]
fn increment_be_128(ctr: &mut [u8; 16]) {
    for b in ctr.iter_mut().rev() {
        let (next, carry) = b.overflowing_add(1);
        *b = next;
        if !carry {
            break;
        }
    }
}

// ---------------------------------------------------------------------------
// Self-contained SHA-1 (FIPS 180-4) + HMAC-SHA1 (RFC 2104)
// ---------------------------------------------------------------------------

struct Sha1 {
    state: [u32; 5],
    len_bytes: u64,
    buf: [u8; 64],
    buf_len: usize,
}

impl Sha1 {
    fn new() -> Self {
        Self {
            state: [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476, 0xc3d2_e1f0],
            len_bytes: 0,
            buf: [0u8; 64],
            buf_len: 0,
        }
    }

    fn update(&mut self, data: &[u8]) {
        self.len_bytes = self.len_bytes.wrapping_add(data.len() as u64);
        let mut idx = 0usize;

        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            idx += take;
            if self.buf_len == 64 {
                let block = self.buf;
                Self::compress(&mut self.state, &block);
                self.buf_len = 0;
            }
        }

        while idx + 64 <= data.len() {
            let block: &[u8; 64] = data[idx..idx + 64].try_into().unwrap();
            Self::compress(&mut self.state, block);
            idx += 64;
        }

        if idx < data.len() {
            let rem = data.len() - idx;
            self.buf[..rem].copy_from_slice(&data[idx..]);
            self.buf_len = rem;
        }
    }

    fn finalize(mut self) -> [u8; 20] {
        let bit_len = self.len_bytes.wrapping_mul(8);
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;

        if self.buf_len > 56 {
            self.buf[self.buf_len..64].fill(0);
            let block = self.buf;
            Self::compress(&mut self.state, &block);
            self.buf_len = 0;
        }

        self.buf[self.buf_len..56].fill(0);
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buf;
        Self::compress(&mut self.state, &block);

        let mut out = [0u8; 20];
        for (i, &word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn compress(state: &mut [u32; 5], block: &[u8; 64]) {
        let mut w = [0u32; 80];
        for (i, word) in w[..16].iter_mut().enumerate() {
            *word = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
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
}

#[derive(Clone)]
enum SrtpMac {
    None,
    HmacSha1 { ipad: [u8; 64], opad: [u8; 64] },
}

impl SrtpMac {
    fn set_key(&mut self, key: &[u8]) {
        if let Self::HmacSha1 { ipad, opad } = self {
            let mut k0 = [0u8; 64];
            if key.len() > 64 {
                let mut hasher = Sha1::new();
                hasher.update(key);
                let digest = hasher.finalize();
                k0[..20].copy_from_slice(&digest);
            } else {
                k0[..key.len()].copy_from_slice(key);
            }
            for i in 0..64 {
                ipad[i] = k0[i] ^ 0x36;
                opad[i] = k0[i] ^ 0x5c;
            }
        }
    }

    fn digest_chunks(&self, chunks: &[&[u8]]) -> [u8; 20] {
        let (ipad, opad) = match self {
            Self::None => return [0u8; 20],
            Self::HmacSha1 { ipad, opad } => (ipad, opad),
        };
        let mut inner = Sha1::new();
        inner.update(ipad);
        for chunk in chunks {
            inner.update(chunk);
        }
        let inner_hash = inner.finalize();

        let mut outer = Sha1::new();
        outer.update(opad);
        outer.update(&inner_hash);
        outer.finalize()
    }
}

// ---------------------------------------------------------------------------
// SRTP protocol state and session (`srtp_proto_t`, `srtp_session_t`)
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct SrtpProto {
    cipher: SrtpCipher,
    mac: SrtpMac,
    window: u64,
    salt: [u8; 14],
}

impl SrtpProto {
    fn new(cipher: SrtpCipher, mac: SrtpMac) -> Self {
        Self {
            cipher,
            mac,
            window: 0,
            salt: [0u8; 14],
        }
    }
}

/// One-way Secure RTP/RTCP session (`srtp_session_t`).
///
/// A single session must only be used in one direction (either sending or
/// receiving) so cryptographic replay windows and counters stay consistent.
#[derive(Clone)]
pub struct SrtpSession {
    rtp: SrtpProto,
    rtcp: SrtpProto,
    flags: u32,
    rtcp_index: u32,
    rtp_roc: u32,
    rtp_seq: u16,
    rtp_rcc: u16,
    tag_len: u8,
}

impl SrtpSession {
    #[inline]
    const fn rcc_mode(&self) -> u32 {
        (self.flags >> 4) & 3
    }

    /// Determines SRTP Roll-Over-Counter in host byte order.
    fn compute_roc(&self, seq: u16) -> u32 {
        let mut roc = self.rtp_roc;
        let diff = seq.wrapping_sub(self.rtp_seq);
        if diff < 0x8000 {
            if seq < self.rtp_seq {
                roc = roc.wrapping_add(1);
            }
        } else if seq > self.rtp_seq {
            roc = roc.wrapping_sub(1);
        }
        roc
    }

    /// Returns the current RTP Roll-Over-Counter.
    pub const fn rtp_roc(&self) -> u32 {
        self.rtp_roc
    }

    /// Returns the highest seen RTP sequence number.
    pub const fn rtp_seq(&self) -> u16 {
        self.rtp_seq
    }

    /// Returns the current 31-bit SRTCP index.
    pub const fn rtcp_index(&self) -> u32 {
        self.rtcp_index
    }

    /// Returns the configured authentication tag byte length (excluding RCC).
    pub const fn tag_len(&self) -> u8 {
        self.tag_len
    }

    /// Returns the configured session flags bitmask.
    pub const fn flags(&self) -> u32 {
        self.flags
    }

    /// Encrypts/decrypts an RTP packet in-place and updates replay/ROC state.
    fn srtp_crypt(&mut self, buf: &mut [u8]) -> Result<(), SrtpError> {
        let len = buf.len();
        if len < 12 || (buf[0] >> 6) != 2 {
            return Err(SrtpError::InvalidArgument);
        }

        let mut offset: usize = 12 + usize::from(buf[0] & 0x0f) * 4;
        if (buf[0] & 0x10) != 0 {
            offset += 4;
            if len < offset {
                return Err(SrtpError::InvalidArgument);
            }
            let extlen = u16::from_be_bytes([buf[offset - 2], buf[offset - 1]]) as usize;
            // Matches upstream `srtp.c`: `offset += htons(extlen)`.
            offset = offset.checked_add(extlen).ok_or(SrtpError::InvalidArgument)?;
        }

        if len < offset {
            return Err(SrtpError::InvalidArgument);
        }

        let seq = rtp_seq(buf);
        let roc = self.compute_roc(seq);
        let ssrc = [buf[8], buf[9], buf[10], buf[11]];

        let diff = seq.wrapping_sub(self.rtp_seq) as i16;
        if diff > 0 {
            self.rtp.window = self.rtp.window.checked_shl(diff as u32).unwrap_or(0);
            self.rtp.window |= 1;
            self.rtp_seq = seq;
            self.rtp_roc = roc;
        } else {
            let back = diff.unsigned_abs() as u32;
            if back >= 64 || ((self.rtp.window >> back) & 1) != 0 {
                return Err(SrtpError::AccessDenied);
            }
            self.rtp.window |= 1u64 << back;
        }

        if (self.flags & SRTP_UNENCRYPTED) != 0 {
            return Ok(());
        }

        rtp_crypt(
            &self.rtp.cipher,
            ssrc,
            roc,
            seq,
            &self.rtp.salt,
            &mut buf[offset..],
        );
        Ok(())
    }

    /// Encrypts/decrypts an RTCP packet in-place and updates SRTCP replay/index state.
    ///
    /// Note: fixes upstream `srtp.c` copy-paste typos where `srtcp_crypt` updated
    /// `s->rtp.window` and read `s->rtp.salt` instead of `s->rtcp.window` / `s->rtcp.salt`.
    fn srtcp_crypt(&mut self, buf: &mut [u8], len: usize) -> Result<(), SrtpError> {
        if len < 12 || buf.len() < len + 4 || (buf[0] >> 6) != 2 {
            return Err(SrtpError::InvalidArgument);
        }

        let raw_index = u32::from_be_bytes([buf[len], buf[len + 1], buf[len + 2], buf[len + 3]]);
        let e_bit = (raw_index >> 31) != 0;
        let expect_encrypted = (self.flags & SRTCP_UNENCRYPTED) == 0;
        if e_bit != expect_encrypted {
            return Err(SrtpError::InvalidArgument);
        }

        let index = raw_index & !(1u32 << 31);
        let diff = index.wrapping_sub(self.rtcp_index) as i32;
        if diff > 0 {
            self.rtcp.window = self.rtcp.window.checked_shl(diff as u32).unwrap_or(0);
            self.rtcp.window |= 1;
            self.rtcp_index = index;
        } else {
            let back = diff.unsigned_abs();
            if back >= 64 || ((self.rtcp.window >> back) & 1) != 0 {
                return Err(SrtpError::AccessDenied);
            }
            self.rtcp.window |= 1u64 << back;
        }

        if (self.flags & SRTCP_UNENCRYPTED) != 0 {
            return Ok(());
        }

        let ssrc = [buf[4], buf[5], buf[6], buf[7]];
        rtcp_crypt(
            &self.rtcp.cipher,
            ssrc,
            index,
            &self.rtcp.salt,
            &mut buf[8..len],
        );
        Ok(())
    }

    /// Computes `(roc_len, tag_len)` for an RTP packet given RCC configuration.
    fn rtp_auth_lengths(&self, seq: u16) -> Result<(usize, usize), SrtpError> {
        if (self.flags & SRTP_UNAUTHENTICATED) != 0 {
            return Ok((0, 0));
        }

        let mut tag_len = usize::from(self.tag_len);
        let mut roc_len = 0usize;
        let mode = self.rcc_mode();

        if mode != 0 {
            if tag_len < 4 || self.rtp_rcc == 0 {
                return Err(SrtpError::InvalidArgument);
            }
            if (seq % self.rtp_rcc) == 0 {
                roc_len = 4;
                if mode == 3 {
                    tag_len = 0;
                } else {
                    tag_len -= 4;
                }
            } else if (mode & 1) != 0 {
                tag_len = 0;
            }
        }

        Ok((roc_len, tag_len))
    }
}

// ---------------------------------------------------------------------------
// Key derivation and crypto primitives (`do_derive`, `rtp_crypt`, `*_digest`)
// ---------------------------------------------------------------------------

/// AES-CM key derivation (`saltlen = 14` bytes).
fn do_derive(prf: &Aes128, salt: &[u8; 14], r: &[u8], label: KeyLabel, out: &mut [u8]) {
    debug_assert!(r.len() < 14);
    let mut iv = [0u8; 16];
    iv[..14].copy_from_slice(salt);
    iv[13 - r.len()] ^= label as u8;
    let start = iv.len() - r.len();
    for (dst, &rb) in iv[start..].iter_mut().zip(r.iter()) {
        *dst ^= rb;
    }

    out.fill(0);
    let mut counter = iv;
    for chunk in out.chunks_mut(16) {
        let ks = prf.encrypt_block(counter);
        for (d, k) in chunk.iter_mut().zip(ks.iter()) {
            *d ^= *k;
        }
        increment_be_128(&mut counter);
    }
}

/// AES-CM for RTP (`salt = 14 bytes + 2 zero bytes`).
fn rtp_crypt(
    cipher: &SrtpCipher,
    ssrc: [u8; 4],
    roc: u32,
    seq: u16,
    salt: &[u8; 14],
    data: &mut [u8],
) {
    let mut counter = [0u8; 16];
    counter[..14].copy_from_slice(salt);

    for i in 0..4 {
        counter[4 + i] ^= ssrc[i];
    }
    let roc_be = roc.to_be_bytes();
    for i in 0..4 {
        counter[8 + i] ^= roc_be[i];
    }
    let seq_be = seq.to_be_bytes();
    counter[12] ^= seq_be[0];
    counter[13] ^= seq_be[1];

    cipher.ctr_crypt(&counter, data);
}

/// AES-CM for RTCP (`salt = 14 bytes + 2 zero bytes`).
fn rtcp_crypt(
    cipher: &SrtpCipher,
    ssrc: [u8; 4],
    index: u32,
    salt: &[u8; 14],
    data: &mut [u8],
) {
    rtp_crypt(
        cipher,
        ssrc,
        index >> 16,
        (index & 0xffff) as u16,
        salt,
        data,
    );
}

#[inline]
fn rtp_seq(buf: &[u8]) -> u16 {
    u16::from_be_bytes([buf[2], buf[3]])
}

fn rtp_digest(mac: &SrtpMac, data: &[u8], roc: u32) -> [u8; 20] {
    let roc_be = roc.to_be_bytes();
    mac.digest_chunks(&[data, &roc_be])
}

fn rtcp_digest(mac: &SrtpMac, data: &[u8]) -> [u8; 20] {
    mac.digest_chunks(&[data])
}

#[inline]
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn decode_hex(input: &str, max_bytes: usize) -> Option<Vec<u8>> {
    let bytes = input.as_bytes();
    if bytes.len() > 2 * max_bytes || (bytes.len() & 1) != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let hi = hex_nibble(pair[0])?;
        let lo = hex_nibble(pair[1])?;
        out.push((hi << 4) | lo);
    }
    Some(out)
}

#[inline]
const fn hex_nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'A'..=b'F' => Some(c - b'A' + 0x0a),
        b'a'..=b'f' => Some(c - b'a' + 0x0a),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Public C-parity SRTP/SRTCP functions
// ---------------------------------------------------------------------------

/// Allocates a one-way Secure RTP session (`srtp_create`).
///
/// Matches the validation rules of upstream `srtp_create()`:
/// - `flags` may only contain bits in `SRTP_FLAGS_MASK`.
/// - `encr` supports `SRTP_ENCR_NULL` and `SRTP_ENCR_AES_CM`.
/// - `auth` supports `SRTP_AUTH_NULL` and `SRTP_AUTH_HMAC_SHA1`.
/// - `tag_len` must not exceed the authentication algorithm's digest length
///   (0 for NULL, 20 for HMAC-SHA1), and must be `>= 4` if an RCC mode is set.
/// - `prf` must be `SRTP_PRF_AES_CM`.
pub fn srtp_create(
    encr: i32,
    auth: i32,
    tag_len: u32,
    prf: i32,
    flags: u32,
) -> VlcResult<SrtpSession> {
    if (flags & !SRTP_FLAGS_MASK) != 0 {
        return Err(VlcError::InvalidArg("invalid SRTP flags".to_owned()));
    }

    let cipher = match SrtpEncr::from_raw(encr) {
        Some(SrtpEncr::Null) => SrtpCipher::None,
        Some(SrtpEncr::AesCm) => SrtpCipher::AesCm(None),
        _ => return Err(VlcError::Unsupported("unsupported SRTP cipher".to_owned())),
    };

    let (mac, max_dlen) = match SrtpAuth::from_raw(auth) {
        Some(SrtpAuth::Null) => (SrtpMac::None, 0u32),
        Some(SrtpAuth::HmacSha1) => (
            SrtpMac::HmacSha1 {
                ipad: [0u8; 64],
                opad: [0u8; 64],
            },
            20u32,
        ),
        None => {
            return Err(VlcError::Unsupported(
                "unsupported SRTP authentication algorithm".to_owned(),
            ));
        }
    };

    if tag_len > max_dlen {
        return Err(VlcError::InvalidArg(
            "SRTP tag length exceeds algorithm digest length".to_owned(),
        ));
    }

    if SrtpPrf::from_raw(prf) != Some(SrtpPrf::AesCm) {
        return Err(VlcError::Unsupported("unsupported SRTP PRF".to_owned()));
    }

    let rcc_mode = (flags >> 4) & 3;
    if rcc_mode != 0 && tag_len < 4 {
        return Err(VlcError::InvalidArg(
            "SRTP RCC mode requires tag_len >= 4".to_owned(),
        ));
    }

    Ok(SrtpSession {
        rtp: SrtpProto::new(cipher.clone(), mac.clone()),
        rtcp: SrtpProto::new(cipher, mac),
        flags,
        rtcp_index: 0,
        rtp_roc: 0,
        rtp_seq: 0,
        rtp_rcc: 1,
        tag_len: tag_len as u8,
    })
}

/// Releases a Secure RTP session (`srtp_destroy`).
pub fn srtp_destroy(s: SrtpSession) {
    drop(s);
}

/// Sets or resets the master key (16 bytes) and master salt (14 bytes) (`srtp_setkey`).
pub fn srtp_setkey(s: &mut SrtpSession, key: &[u8], salt: &[u8]) -> Result<(), SrtpError> {
    let key_arr: &[u8; 16] = key.try_into().map_err(|_| SrtpError::InvalidArgument)?;
    let salt_arr: &[u8; 14] = salt.try_into().map_err(|_| SrtpError::InvalidArgument)?;

    let prf = Aes128::new(key_arr);
    let mut enc_key = [0u8; 16];
    let mut auth_key = [0u8; 20];

    // SRTP key derivation (kdr == 0 -> r = 0..0).
    let r_rtp = [0u8; 6];
    do_derive(&prf, salt_arr, &r_rtp, KeyLabel::SrtpCrypt, &mut enc_key);
    s.rtp.cipher.set_key(&enc_key);

    do_derive(&prf, salt_arr, &r_rtp, KeyLabel::SrtpAuth, &mut auth_key);
    s.rtp.mac.set_key(&auth_key);

    do_derive(&prf, salt_arr, &r_rtp, KeyLabel::SrtpSalt, &mut s.rtp.salt);

    // SRTCP key derivation.
    let r_rtcp = s.rtcp_index.to_be_bytes();
    do_derive(&prf, salt_arr, &r_rtcp, KeyLabel::SrtcpCrypt, &mut enc_key);
    s.rtcp.cipher.set_key(&enc_key);

    do_derive(&prf, salt_arr, &r_rtcp, KeyLabel::SrtcpAuth, &mut auth_key);
    s.rtcp.mac.set_key(&auth_key);

    do_derive(
        &prf,
        salt_arr,
        &r_rtcp,
        KeyLabel::SrtcpSalt,
        &mut s.rtcp.salt,
    );

    Ok(())
}

/// Sets or resets the master key and master salt from hexadecimal strings (`srtp_setkeystring`).
pub fn srtp_setkeystring(s: &mut SrtpSession, key: &str, salt: &str) -> Result<(), SrtpError> {
    let bkey = decode_hex(key, 16).ok_or(SrtpError::InvalidArgument)?;
    let bsalt = decode_hex(salt, 14).ok_or(SrtpError::InvalidArgument)?;
    srtp_setkey(s, &bkey, &bsalt)
}

/// Sets the Roll-over-Counter Carry (RCC) rate (`srtp_setrcc_rate`).
///
/// Panics if `rate == 0`, matching upstream `assert(rate != 0)`.
pub fn srtp_setrcc_rate(s: &mut SrtpSession, rate: u16) {
    assert!(rate != 0, "SRTP RCC rate must not be zero");
    s.rtp_rcc = rate;
}

/// Encrypts and authenticates an RTP packet into an SRTP packet in-place (`srtp_send`).
///
/// On entry `*lenp` is the RTP packet length within `buf`; on success `*lenp` is
/// updated to the resulting SRTP packet length. If `buf.len()` is too small,
/// `*lenp` is set to the required byte size and `Err(SrtpError::NoSpace)` is returned.
pub fn srtp_send(
    s: &mut SrtpSession,
    buf: &mut [u8],
    lenp: &mut usize,
) -> Result<(), SrtpError> {
    let len = *lenp;
    if len < 12 || len > buf.len() {
        return Err(SrtpError::InvalidArgument);
    }

    let seq = rtp_seq(&buf[..len]);
    let (roc_len, tag_len) = s.rtp_auth_lengths(seq)?;

    if (s.flags & SRTP_UNAUTHENTICATED) == 0 {
        let out_len = len + roc_len + tag_len;
        *lenp = out_len;
        if buf.len() < out_len {
            return Err(SrtpError::NoSpace(out_len));
        }
    }

    s.srtp_crypt(&mut buf[..len])?;

    if (s.flags & SRTP_UNAUTHENTICATED) == 0 {
        let roc = s.compute_roc(rtp_seq(&buf[..len]));
        let tag = rtp_digest(&s.rtp.mac, &buf[..len], roc);

        let mut pos = len;
        if roc_len != 0 {
            buf[pos..pos + 4].copy_from_slice(&roc.to_be_bytes());
            pos += 4;
        }
        buf[pos..pos + tag_len].copy_from_slice(&tag[..tag_len]);
    }

    Ok(())
}

/// Authenticates and decrypts an SRTP packet into an RTP packet in-place (`srtp_recv`).
pub fn srtp_recv(
    s: &mut SrtpSession,
    buf: &mut [u8],
    lenp: &mut usize,
) -> Result<(), SrtpError> {
    let mut len = *lenp;
    if len < 12 || len > buf.len() {
        return Err(SrtpError::InvalidArgument);
    }

    if (s.flags & SRTP_UNAUTHENTICATED) == 0 {
        let seq = rtp_seq(&buf[..len]);
        let (roc_len, tag_len) = s.rtp_auth_lengths(seq)?;

        if len < 12 + roc_len + tag_len {
            return Err(SrtpError::InvalidArgument);
        }
        len -= roc_len + tag_len;

        let roc = s.compute_roc(rtp_seq(&buf[..len]));
        let rcc = if roc_len == 4 {
            u32::from_be_bytes([buf[len], buf[len + 1], buf[len + 2], buf[len + 3]])
        } else {
            roc
        };

        let tag = rtp_digest(&s.rtp.mac, &buf[..len], rcc);
        if !ct_eq(
            &buf[len + roc_len..len + roc_len + tag_len],
            &tag[..tag_len],
        ) {
            return Err(SrtpError::AccessDenied);
        }

        if roc_len != 0 {
            s.rtp_roc = s.rtp_roc.wrapping_add(rcc.wrapping_sub(roc));
        }
        *lenp = len;
    }

    s.srtp_crypt(&mut buf[..len])
}

/// Encrypts and authenticates an RTCP packet into an SRTCP packet in-place (`srtcp_send`).
///
/// Advances the 31-bit SRTCP index (wrapping at `2^31`) and delegates encryption
/// to `srtcp_crypt` so the replay window and index stay consistent.
pub fn srtcp_send(
    s: &mut SrtpSession,
    buf: &mut [u8],
    lenp: &mut usize,
) -> Result<(), SrtpError> {
    let len = *lenp;
    let tag_len = usize::from(s.tag_len);
    if len > buf.len() {
        return Err(SrtpError::InvalidArgument);
    }
    let out_len = len + 4 + tag_len;
    if buf.len() < out_len {
        *lenp = out_len;
        return Err(SrtpError::NoSpace(out_len));
    }

    let mut index = s.rtcp_index.wrapping_add(1);
    if (index >> 31) != 0 {
        index = 0;
        s.rtcp_index = 0;
    }
    let wire_index = if (s.flags & SRTCP_UNENCRYPTED) == 0 {
        index | 0x8000_0000
    } else {
        index
    };
    buf[len..len + 4].copy_from_slice(&wire_index.to_be_bytes());

    s.srtcp_crypt(buf, len)?;

    let auth_len = len + 4;
    let tag = rtcp_digest(&s.rtcp.mac, &buf[..auth_len]);
    buf[auth_len..auth_len + tag_len].copy_from_slice(&tag[..tag_len]);
    *lenp = auth_len + tag_len;
    Ok(())
}

/// Authenticates and decrypts an SRTCP packet into an RTCP packet in-place (`srtcp_recv`).
///
/// Note: fixes upstream `srtp.c` typo where `srtcp_recv` called `srtp_crypt`
/// instead of `srtcp_crypt`.
pub fn srtcp_recv(
    s: &mut SrtpSession,
    buf: &mut [u8],
    lenp: &mut usize,
) -> Result<(), SrtpError> {
    let mut len = *lenp;
    let tag_len = usize::from(s.tag_len);
    if len > buf.len() || len < 4 + tag_len {
        return Err(SrtpError::InvalidArgument);
    }
    len -= tag_len;

    let tag = rtcp_digest(&s.rtcp.mac, &buf[..len]);
    if !ct_eq(&buf[len..len + tag_len], &tag[..tag_len]) {
        return Err(SrtpError::AccessDenied);
    }

    len -= 4;
    *lenp = len;
    s.srtcp_crypt(buf, len)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_KEY_HEX: &str = "e1f97a0d3e018be0d64fa32c06de4139";
    const TEST_SALT_HEX: &str = "0ec675ad498afeebb6960b3aabe6";

    fn make_rtp_packet(seq: u16, ssrc: u32, payload: &[u8]) -> (Vec<u8>, usize) {
        let mut buf = vec![0u8; 12 + payload.len() + 32];
        buf[0] = 0x80; // V=2, P=0, X=0, CC=0
        buf[1] = 96; // PT=96
        buf[2..4].copy_from_slice(&seq.to_be_bytes());
        buf[4..8].copy_from_slice(&0x1122_3344u32.to_be_bytes());
        buf[8..12].copy_from_slice(&ssrc.to_be_bytes());
        buf[12..12 + payload.len()].copy_from_slice(payload);
        (buf, 12 + payload.len())
    }

    #[test]
    fn aes128_and_hmac_sha1_kat() {
        // FIPS 197 Appendix C.1 AES-128 test vector
        let key = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
            0x0e, 0x0f,
        ];
        let pt = [
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
            0xee, 0xff,
        ];
        let expected_ct = [
            0x69, 0xc4, 0xe0, 0xd8, 0x6a, 0x7b, 0x04, 0x30, 0xd8, 0xcd, 0xb7, 0x80, 0x70, 0xb4,
            0xc5, 0x5a,
        ];
        assert_eq!(Aes128::new(&key).encrypt_block(pt), expected_ct);

        // FIPS 180-4 SHA-1("abc")
        let mut sha = Sha1::new();
        sha.update(b"abc");
        assert_eq!(
            sha.finalize(),
            [
                0xa9, 0x99, 0x3e, 0x36, 0x47, 0x06, 0x81, 0x6a, 0xba, 0x3e, 0x25, 0x71, 0x78,
                0x50, 0xc2, 0x6c, 0x9c, 0xd0, 0xd8, 0x9d,
            ]
        );

        // RFC 2202 HMAC-SHA1 Test Case 1
        let mut mac = SrtpMac::HmacSha1 {
            ipad: [0; 64],
            opad: [0; 64],
        };
        mac.set_key(&[0x0bu8; 20]);
        assert_eq!(
            mac.digest_chunks(&[b"Hi There"]),
            [
                0xb6, 0x17, 0x31, 0x86, 0x55, 0x05, 0x72, 0x64, 0xe2, 0x8b, 0xc0, 0xb6, 0xfb,
                0x37, 0x8c, 0x8e, 0xf1, 0x46, 0xbe, 0x00,
            ]
        );
    }

    #[test]
    fn create_validation_and_key_errors() {
        assert!(srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 21, SRTP_PRF_AES_CM, 0).is_err());
        assert!(srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_NULL, 4, SRTP_PRF_AES_CM, 0).is_err());
        assert!(srtp_create(SRTP_ENCR_AES_F8, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0).is_err());
        assert!(srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, 1, 0).is_err());
        assert!(
            srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0x80)
                .is_err()
        );
        assert!(
            srtp_create(
                SRTP_ENCR_AES_CM,
                SRTP_AUTH_HMAC_SHA1,
                3,
                SRTP_PRF_AES_CM,
                SRTP_RCC_MODE1
            )
            .is_err()
        );

        let mut s = srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0)
            .unwrap();
        assert_eq!(
            srtp_setkey(&mut s, &[0u8; 15], &[0u8; 14]),
            Err(SrtpError::InvalidArgument)
        );
        assert_eq!(
            srtp_setkeystring(&mut s, "zzzz", TEST_SALT_HEX),
            Err(SrtpError::InvalidArgument)
        );
        srtp_destroy(s);
    }

    #[test]
    fn srtp_send_recv_roundtrip_and_replay_protection() {
        let mut tx =
            srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0).unwrap();
        let mut rx =
            srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0).unwrap();
        srtp_setkeystring(&mut tx, TEST_KEY_HEX, TEST_SALT_HEX).unwrap();
        srtp_setkeystring(&mut rx, TEST_KEY_HEX, TEST_SALT_HEX).unwrap();

        let payload = b"Hello MediaStrike SRTP!";
        let (mut pkt, orig_len) = make_rtp_packet(42, 0xcafe_babe, payload);

        // Buffer too small reports ENOSPC with required size.
        let mut small_len = orig_len;
        assert_eq!(
            srtp_send(&mut tx, &mut pkt[..orig_len + 4], &mut small_len),
            Err(SrtpError::NoSpace(orig_len + 10))
        );

        let mut len = orig_len;
        srtp_send(&mut tx, &mut pkt, &mut len).unwrap();
        assert_eq!(len, orig_len + 10);
        assert_ne!(&pkt[12..orig_len], payload);

        // Tampered tag fails authentication.
        let mut tampered = pkt.clone();
        tampered[len - 1] ^= 0xff;
        let mut tampered_len = len;
        assert_eq!(
            srtp_recv(&mut rx, &mut tampered, &mut tampered_len),
            Err(SrtpError::AccessDenied)
        );

        // Valid receive decrypts and restores original payload.
        let mut rx_len = len;
        let mut rx_pkt = pkt.clone();
        srtp_recv(&mut rx, &mut rx_pkt, &mut rx_len).unwrap();
        assert_eq!(rx_len, orig_len);
        assert_eq!(&rx_pkt[12..rx_len], payload);

        // Replay of sequence 42 is rejected.
        let mut replay_len = len;
        assert_eq!(
            srtp_recv(&mut rx, &mut pkt, &mut replay_len),
            Err(SrtpError::AccessDenied)
        );
    }

    #[test]
    fn srtp_roc_wrap_and_rcc_modes() {
        let mut tx = srtp_create(
            SRTP_ENCR_AES_CM,
            SRTP_AUTH_HMAC_SHA1,
            10,
            SRTP_PRF_AES_CM,
            SRTP_RCC_MODE1,
        )
        .unwrap();
        let mut rx = srtp_create(
            SRTP_ENCR_AES_CM,
            SRTP_AUTH_HMAC_SHA1,
            10,
            SRTP_PRF_AES_CM,
            SRTP_RCC_MODE1,
        )
        .unwrap();
        srtp_setkeystring(&mut tx, TEST_KEY_HEX, TEST_SALT_HEX).unwrap();
        srtp_setkeystring(&mut rx, TEST_KEY_HEX, TEST_SALT_HEX).unwrap();
        srtp_setrcc_rate(&mut tx, 2);
        srtp_setrcc_rate(&mut rx, 2);

        // Advance sequence smoothly to 0xffff before wrapping to 0x0000.
        for &seq in &[0x7fffu16, 0xfffdu16, 0xffffu16] {
            let (mut pkt, orig) = make_rtp_packet(seq, 0xdead_beef, b"wrap-before");
            let mut len = orig;
            srtp_send(&mut tx, &mut pkt, &mut len).unwrap();
            assert_eq!(len, orig); // odd seq in RCC mode 1: no ROC, no tag
            srtp_recv(&mut rx, &mut pkt, &mut len).unwrap();
            assert_eq!(&pkt[12..len], b"wrap-before");
        }

        // Even sequence after wrap (0x0000): ROC increments to 1, carries 4B ROC + 6B tag.
        let (mut p2, l2_orig) = make_rtp_packet(0x0000, 0xdead_beef, b"wrap-after");
        let mut l2 = l2_orig;
        srtp_send(&mut tx, &mut p2, &mut l2).unwrap();
        assert_eq!(l2, l2_orig + 10);
        assert_eq!(tx.rtp_roc(), 1);
        srtp_recv(&mut rx, &mut p2, &mut l2).unwrap();
        assert_eq!(rx.rtp_roc(), 1);
        assert_eq!(&p2[12..l2], b"wrap-after");
    }

    #[test]
    fn srtcp_send_recv_roundtrip_and_replay() {
        let mut tx =
            srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0).unwrap();
        let mut rx =
            srtp_create(SRTP_ENCR_AES_CM, SRTP_AUTH_HMAC_SHA1, 10, SRTP_PRF_AES_CM, 0).unwrap();
        srtp_setkeystring(&mut tx, TEST_KEY_HEX, TEST_SALT_HEX).unwrap();
        srtp_setkeystring(&mut rx, TEST_KEY_HEX, TEST_SALT_HEX).unwrap();

        let body = b"RTCP-SR-PAYLOAD!";
        let orig_len = 8 + body.len();
        let mut buf = vec![0u8; orig_len + 14];
        buf[0] = 0x80; // V=2
        buf[1] = 200; // SR
        buf[2..4].copy_from_slice(&5u16.to_be_bytes());
        buf[4..8].copy_from_slice(&0x0102_0304u32.to_be_bytes());
        buf[8..orig_len].copy_from_slice(body);

        let mut len = orig_len;
        srtcp_send(&mut tx, &mut buf, &mut len).unwrap();
        assert_eq!(len, orig_len + 4 + 10);
        assert_eq!(tx.rtcp_index(), 1);
        assert_ne!(&buf[8..orig_len], body);

        let mut rx_buf = buf.clone();
        let mut rx_len = len;
        srtcp_recv(&mut rx, &mut rx_buf, &mut rx_len).unwrap();
        assert_eq!(rx_len, orig_len);
        assert_eq!(rx.rtcp_index(), 1);
        assert_eq!(&rx_buf[8..rx_len], body);

        // Replay of the same SRTCP packet is rejected.
        let mut replay_len = len;
        assert_eq!(
            srtcp_recv(&mut rx, &mut buf, &mut replay_len),
            Err(SrtpError::AccessDenied)
        );
    }
}
