//! Pure-Rust port of `videolan/vlc` `src/misc/md5.c` (and MD5 declarations from
//! `include/vlc_hash.h`).
//!
//! Upstream provenance:
//! - File: `src/misc/md5.c` (~353 LOC)
//! - Copyright (C) 1995, 1996, 1998, 1999, 2001, 2002, 2003 Free Software Foundation, Inc.
//! - Originally written by Ulrich Drepper, modified for GnuPG by Werner Koch.
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   compatible with GPL-2.0-or-later as distributed in `videolan/vlc`.
//!
//! Implements the RFC 1321 MD5 message-digest algorithm in 100% safe pure Rust.

use std::fmt;

use crate::prelude::*;

/// MD5 digest output size in bytes (`VLC_HASH_MD5_DIGEST_SIZE`).
pub const VLC_HASH_MD5_DIGEST_SIZE: usize = 16;

/// MD5 digest hex representation buffer size in bytes including C NUL terminator
/// (`VLC_HASH_MD5_DIGEST_HEX_SIZE`).
pub const VLC_HASH_MD5_DIGEST_HEX_SIZE: usize = 33;

/// MD5 compression block size in bytes.
pub const MD5_BLOCK_SIZE: usize = 64;

/// Internal MD5 chaining state (`struct md5_s` / `MD5_CONTEXT`).
#[derive(Clone, Eq, PartialEq)]
pub struct md5_s {
    pub A: u32,
    pub B: u32,
    pub C: u32,
    pub D: u32,
    pub nblocks: u32,
    pub buf: [u8; MD5_BLOCK_SIZE],
    pub count: usize,
}

impl Default for md5_s {
    fn default() -> Self {
        let mut s = Self {
            A: 0,
            B: 0,
            C: 0,
            D: 0,
            nblocks: 0,
            buf: [0u8; MD5_BLOCK_SIZE],
            count: 0,
        };
        md5_init(&mut s);
        s
    }
}

impl fmt::Debug for md5_s {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("md5_s")
            .field("A", &format_args!("0x{:08x}", self.A))
            .field("B", &format_args!("0x{:08x}", self.B))
            .field("C", &format_args!("0x{:08x}", self.C))
            .field("D", &format_args!("0x{:08x}", self.D))
            .field("nblocks", &self.nblocks)
            .field("count", &self.count)
            .finish()
    }
}

/// Alias matching `typedef struct md5_s MD5_CONTEXT;` in `src/misc/md5.c`.
pub type MD5_CONTEXT = md5_s;

/// Public MD5 hash context (`vlc_hash_md5_ctx` / `vlc_hash_md5_t` in `vlc_hash.h`).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct vlc_hash_md5_ctx {
    /// Internal MD5 state (`priv` in C; named `priv_` since `priv` is reserved in Rust).
    pub priv_: md5_s,
}

/// Alias matching `vlc_hash_md5_t` in `include/vlc_hash.h`.
pub type vlc_hash_md5_t = vlc_hash_md5_ctx;

/// Idiomatic Rust alias for [`vlc_hash_md5_ctx`].
pub type Md5Context = vlc_hash_md5_ctx;

impl vlc_hash_md5_ctx {
    /// Creates and initializes a new MD5 hash context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Initializes or resets the MD5 hash context (`vlc_hash_md5_Init`).
    pub fn init(&mut self) {
        vlc_hash_md5_Init(self);
    }

    /// Feeds input bytes into the MD5 hash computation (`vlc_hash_md5_Update`).
    pub fn update(&mut self, data: &[u8]) {
        vlc_hash_md5_Update(self, data);
    }

    /// Finishes the MD5 computation and writes the 16-byte digest into `output`.
    pub fn finish_into(&mut self, output: &mut [u8]) -> VlcResult<()> {
        if output.len() < VLC_HASH_MD5_DIGEST_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "MD5 output buffer too small: {} < {VLC_HASH_MD5_DIGEST_SIZE}",
                output.len()
            )));
        }
        md5_final(&mut self.priv_);
        output[..VLC_HASH_MD5_DIGEST_SIZE]
            .copy_from_slice(&self.priv_.buf[..VLC_HASH_MD5_DIGEST_SIZE]);
        Ok(())
    }

    /// Finishes the MD5 computation and returns the 16-byte digest.
    pub fn finish(&mut self) -> [u8; VLC_HASH_MD5_DIGEST_SIZE] {
        let mut digest = [0u8; VLC_HASH_MD5_DIGEST_SIZE];
        vlc_hash_md5_Finish(self, &mut digest);
        digest
    }

    /// Finishes the MD5 computation and returns the 32-character lowercase hex digest
    /// (matching `vlc_hash_FinishHex`).
    pub fn finish_hex(&mut self) -> String {
        let digest = self.finish();
        encode_hex_lower(&digest)
    }

    /// Computes the 16-byte MD5 digest of `data` in one call.
    pub fn digest(data: &[u8]) -> [u8; VLC_HASH_MD5_DIGEST_SIZE] {
        let mut ctx = Self::new();
        ctx.update(data);
        ctx.finish()
    }

    /// Computes the 32-character lowercase hex MD5 digest of `data` in one call.
    pub fn digest_hex(data: &[u8]) -> String {
        encode_hex_lower(&Self::digest(data))
    }
}

fn encode_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn md5_init(ctx: &mut MD5_CONTEXT) {
    ctx.A = 0x6745_2301;
    ctx.B = 0xefcd_ab89;
    ctx.C = 0x98ba_dcfe;
    ctx.D = 0x1032_5476;

    ctx.nblocks = 0;
    ctx.count = 0;
}

#[inline]
fn ff(b: u32, c: u32, d: u32) -> u32 {
    d ^ (b & (c ^ d))
}

#[inline]
fn fg(b: u32, c: u32, d: u32) -> u32 {
    ff(d, b, c)
}

#[inline]
fn fh(b: u32, c: u32, d: u32) -> u32 {
    b ^ c ^ d
}

#[inline]
fn fi(b: u32, c: u32, d: u32) -> u32 {
    c ^ (b | !d)
}

#[inline]
fn op(
    f: fn(u32, u32, u32) -> u32,
    a: &mut u32,
    b: u32,
    c: u32,
    d: u32,
    word: u32,
    s: u32,
    t: u32,
) {
    *a = a.wrapping_add(f(b, c, d)).wrapping_add(word).wrapping_add(t);
    *a = a.rotate_left(s);
    *a = a.wrapping_add(b);
}

/// Transform a single 64-byte block into the MD5 context state.
fn transform(ctx: &mut MD5_CONTEXT, data: &[u8; MD5_BLOCK_SIZE]) {
    let mut correct_words = [0u32; 16];
    for (i, chunk) in data.chunks_exact(4).enumerate() {
        correct_words[i] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }

    let mut a = ctx.A;
    let mut b = ctx.B;
    let mut c = ctx.C;
    let mut d = ctx.D;

    // Round 1.
    op(ff, &mut a, b, c, d, correct_words[0], 7, 0xd76a_a478);
    op(ff, &mut d, a, b, c, correct_words[1], 12, 0xe8c7_b756);
    op(ff, &mut c, d, a, b, correct_words[2], 17, 0x2420_70db);
    op(ff, &mut b, c, d, a, correct_words[3], 22, 0xc1bd_ceee);
    op(ff, &mut a, b, c, d, correct_words[4], 7, 0xf57c_0faf);
    op(ff, &mut d, a, b, c, correct_words[5], 12, 0x4787_c62a);
    op(ff, &mut c, d, a, b, correct_words[6], 17, 0xa830_4613);
    op(ff, &mut b, c, d, a, correct_words[7], 22, 0xfd46_9501);
    op(ff, &mut a, b, c, d, correct_words[8], 7, 0x6980_98d8);
    op(ff, &mut d, a, b, c, correct_words[9], 12, 0x8b44_f7af);
    op(ff, &mut c, d, a, b, correct_words[10], 17, 0xffff_5bb1);
    op(ff, &mut b, c, d, a, correct_words[11], 22, 0x895c_d7be);
    op(ff, &mut a, b, c, d, correct_words[12], 7, 0x6b90_1122);
    op(ff, &mut d, a, b, c, correct_words[13], 12, 0xfd98_7193);
    op(ff, &mut c, d, a, b, correct_words[14], 17, 0xa679_438e);
    op(ff, &mut b, c, d, a, correct_words[15], 22, 0x49b4_0821);

    // Round 2.
    op(fg, &mut a, b, c, d, correct_words[1], 5, 0xf61e_2562);
    op(fg, &mut d, a, b, c, correct_words[6], 9, 0xc040_b340);
    op(fg, &mut c, d, a, b, correct_words[11], 14, 0x265e_5a51);
    op(fg, &mut b, c, d, a, correct_words[0], 20, 0xe9b6_c7aa);
    op(fg, &mut a, b, c, d, correct_words[5], 5, 0xd62f_105d);
    op(fg, &mut d, a, b, c, correct_words[10], 9, 0x0244_1453);
    op(fg, &mut c, d, a, b, correct_words[15], 14, 0xd8a1_e681);
    op(fg, &mut b, c, d, a, correct_words[4], 20, 0xe7d3_fbc8);
    op(fg, &mut a, b, c, d, correct_words[9], 5, 0x21e1_cde6);
    op(fg, &mut d, a, b, c, correct_words[14], 9, 0xc337_07d6);
    op(fg, &mut c, d, a, b, correct_words[3], 14, 0xf4d5_0d87);
    op(fg, &mut b, c, d, a, correct_words[8], 20, 0x455a_14ed);
    op(fg, &mut a, b, c, d, correct_words[13], 5, 0xa9e3_e905);
    op(fg, &mut d, a, b, c, correct_words[2], 9, 0xfcef_a3f8);
    op(fg, &mut c, d, a, b, correct_words[7], 14, 0x676f_02d9);
    op(fg, &mut b, c, d, a, correct_words[12], 20, 0x8d2a_4c8a);

    // Round 3.
    op(fh, &mut a, b, c, d, correct_words[5], 4, 0xfffa_3942);
    op(fh, &mut d, a, b, c, correct_words[8], 11, 0x8771_f681);
    op(fh, &mut c, d, a, b, correct_words[11], 16, 0x6d9d_6122);
    op(fh, &mut b, c, d, a, correct_words[14], 23, 0xfde5_380c);
    op(fh, &mut a, b, c, d, correct_words[1], 4, 0xa4be_ea44);
    op(fh, &mut d, a, b, c, correct_words[4], 11, 0x4bde_cfa9);
    op(fh, &mut c, d, a, b, correct_words[7], 16, 0xf6bb_4b60);
    op(fh, &mut b, c, d, a, correct_words[10], 23, 0xbebf_bc70);
    op(fh, &mut a, b, c, d, correct_words[13], 4, 0x289b_7ec6);
    op(fh, &mut d, a, b, c, correct_words[0], 11, 0xeaa1_27fa);
    op(fh, &mut c, d, a, b, correct_words[3], 16, 0xd4ef_3085);
    op(fh, &mut b, c, d, a, correct_words[6], 23, 0x0488_1d05);
    op(fh, &mut a, b, c, d, correct_words[9], 4, 0xd9d4_d039);
    op(fh, &mut d, a, b, c, correct_words[12], 11, 0xe6db_99e5);
    op(fh, &mut c, d, a, b, correct_words[15], 16, 0x1fa2_7cf8);
    op(fh, &mut b, c, d, a, correct_words[2], 23, 0xc4ac_5665);

    // Round 4.
    op(fi, &mut a, b, c, d, correct_words[0], 6, 0xf429_2244);
    op(fi, &mut d, a, b, c, correct_words[7], 10, 0x432a_ff97);
    op(fi, &mut c, d, a, b, correct_words[14], 15, 0xab94_23a7);
    op(fi, &mut b, c, d, a, correct_words[5], 21, 0xfc93_a039);
    op(fi, &mut a, b, c, d, correct_words[12], 6, 0x655b_59c3);
    op(fi, &mut d, a, b, c, correct_words[3], 10, 0x8f0c_cc92);
    op(fi, &mut c, d, a, b, correct_words[10], 15, 0xffef_f47d);
    op(fi, &mut b, c, d, a, correct_words[1], 21, 0x8584_5dd1);
    op(fi, &mut a, b, c, d, correct_words[8], 6, 0x6fa8_7e4f);
    op(fi, &mut d, a, b, c, correct_words[15], 10, 0xfe2c_e6e0);
    op(fi, &mut c, d, a, b, correct_words[6], 15, 0xa301_4314);
    op(fi, &mut b, c, d, a, correct_words[13], 21, 0x4e08_11a1);
    op(fi, &mut a, b, c, d, correct_words[4], 6, 0xf753_7e82);
    op(fi, &mut d, a, b, c, correct_words[11], 10, 0xbd3a_f235);
    op(fi, &mut c, d, a, b, correct_words[2], 15, 0x2ad7_d2bb);
    op(fi, &mut b, c, d, a, correct_words[9], 21, 0xeb86_d391);

    ctx.A = ctx.A.wrapping_add(a);
    ctx.B = ctx.B.wrapping_add(b);
    ctx.C = ctx.C.wrapping_add(c);
    ctx.D = ctx.D.wrapping_add(d);
}

fn md5_flush(hd: &mut MD5_CONTEXT) {
    if hd.count == MD5_BLOCK_SIZE {
        let block = hd.buf;
        transform(hd, &block);
        hd.count = 0;
        hd.nblocks = hd.nblocks.wrapping_add(1);
    }
}

/// Update the message-digest context with `inbuf`.
fn md5_write(hd: &mut MD5_CONTEXT, inbuf: &[u8]) {
    md5_flush(hd);
    if inbuf.is_empty() {
        return;
    }

    let mut rest = inbuf;
    if hd.count > 0 && hd.count < MD5_BLOCK_SIZE {
        let take = (MD5_BLOCK_SIZE - hd.count).min(rest.len());
        hd.buf[hd.count..hd.count + take].copy_from_slice(&rest[..take]);
        hd.count += take;
        rest = &rest[take..];
        md5_flush(hd);
        if rest.is_empty() {
            return;
        }
    }

    while rest.len() >= MD5_BLOCK_SIZE {
        let (block, tail) = rest.split_at(MD5_BLOCK_SIZE);
        let mut block_arr = [0u8; MD5_BLOCK_SIZE];
        block_arr.copy_from_slice(block);
        transform(hd, &block_arr);
        hd.count = 0;
        hd.nblocks = hd.nblocks.wrapping_add(1);
        rest = tail;
    }

    if !rest.is_empty() {
        hd.buf[..rest.len()].copy_from_slice(rest);
        hd.count = rest.len();
    }
}

/// Terminate the message-digest computation and store the 16-byte digest in `hd.buf[..16]`.
fn md5_final(hd: &mut MD5_CONTEXT) {
    md5_flush(hd);

    let mut t = hd.nblocks;
    // Multiply by 64 to make a byte count.
    let mut lsb = t << 6;
    let mut msb = t >> 26;
    // Add the buffered byte count.
    t = lsb;
    lsb = lsb.wrapping_add(hd.count as u32);
    if lsb < t {
        msb = msb.wrapping_add(1);
    }
    // Multiply by 8 to make a bit count.
    t = lsb;
    lsb <<= 3;
    msb <<= 3;
    msb |= t >> 29;

    if hd.count < 56 {
        // Enough room in the current block for 0x80 padding and 64-bit length.
        hd.buf[hd.count] = 0x80;
        hd.count += 1;
        hd.buf[hd.count..56].fill(0);
        hd.count = 56;
    } else {
        // Need one extra block.
        hd.buf[hd.count] = 0x80;
        hd.count += 1;
        hd.buf[hd.count..MD5_BLOCK_SIZE].fill(0);
        hd.count = MD5_BLOCK_SIZE;
        md5_flush(hd);
        hd.buf[..56].fill(0);
    }

    // Append the 64-bit bit count in little-endian order.
    hd.buf[56..60].copy_from_slice(&lsb.to_le_bytes());
    hd.buf[60..64].copy_from_slice(&msb.to_le_bytes());

    let final_block = hd.buf;
    transform(hd, &final_block);

    hd.buf[0..4].copy_from_slice(&hd.A.to_le_bytes());
    hd.buf[4..8].copy_from_slice(&hd.B.to_le_bytes());
    hd.buf[8..12].copy_from_slice(&hd.C.to_le_bytes());
    hd.buf[12..16].copy_from_slice(&hd.D.to_le_bytes());
}

/// Public API: Initialize MD5 context (`vlc_hash_md5_Init`).
pub fn vlc_hash_md5_Init(ctx: &mut vlc_hash_md5_t) {
    md5_init(&mut ctx.priv_);
}

/// Public API: Update MD5 hash computation with new data (`vlc_hash_md5_Update`).
pub fn vlc_hash_md5_Update(ctx: &mut vlc_hash_md5_t, data: &[u8]) {
    md5_write(&mut ctx.priv_, data);
}

/// Public API: Finish MD5 hash computation (`vlc_hash_md5_Finish`).
///
/// Panics if `output.len() < VLC_HASH_MD5_DIGEST_SIZE`, matching upstream `assert(size >= VLC_HASH_MD5_DIGEST_SIZE)`.
pub fn vlc_hash_md5_Finish(ctx: &mut vlc_hash_md5_t, output: &mut [u8]) {
    assert!(output.len() >= VLC_HASH_MD5_DIGEST_SIZE);
    md5_final(&mut ctx.priv_);
    output[..VLC_HASH_MD5_DIGEST_SIZE]
        .copy_from_slice(&ctx.priv_.buf[..VLC_HASH_MD5_DIGEST_SIZE]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc1321_upstream_test_vectors() {
        // Exact test vectors listed at the top of `src/misc/md5.c`.
        let vectors: &[(&[u8], [u8; 16], &str)] = &[
            (
                b"",
                [
                    0xd4, 0x1d, 0x8c, 0xd9, 0x8f, 0x00, 0xb2, 0x04, 0xe9, 0x80, 0x09, 0x98, 0xec,
                    0xf8, 0x42, 0x7e,
                ],
                "d41d8cd98f00b204e9800998ecf8427e",
            ),
            (
                b"a",
                [
                    0x0c, 0xc1, 0x75, 0xb9, 0xc0, 0xf1, 0xb6, 0xa8, 0x31, 0xc3, 0x99, 0xe2, 0x69,
                    0x77, 0x26, 0x61,
                ],
                "0cc175b9c0f1b6a831c399e269772661",
            ),
            (
                b"abc",
                [
                    0x90, 0x01, 0x50, 0x98, 0x3c, 0xd2, 0x4f, 0xb0, 0xd6, 0x96, 0x3f, 0x7d, 0x28,
                    0xe1, 0x7f, 0x72,
                ],
                "900150983cd24fb0d6963f7d28e17f72",
            ),
            (
                b"message digest",
                [
                    0xf9, 0x6b, 0x69, 0x7d, 0x7c, 0xb7, 0x93, 0x8d, 0x52, 0x5a, 0x2f, 0x31, 0xaa,
                    0xf1, 0x61, 0xd0,
                ],
                "f96b697d7cb7938d525a2f31aaf161d0",
            ),
        ];

        for &(input, expected_bytes, expected_hex) in vectors {
            let mut ctx = vlc_hash_md5_t::new();
            vlc_hash_md5_Init(&mut ctx);
            vlc_hash_md5_Update(&mut ctx, input);
            let mut out = [0u8; VLC_HASH_MD5_DIGEST_SIZE];
            vlc_hash_md5_Finish(&mut ctx, &mut out);
            assert_eq!(out, expected_bytes);
            assert_eq!(Md5Context::digest_hex(input), expected_hex);
        }
    }

    #[test]
    fn incremental_updates_across_padding_and_block_boundaries() {
        // Test lengths around 55, 56, 63, 64, 65, and multi-block 135 bytes.
        for len in [55usize, 56, 63, 64, 65, 135] {
            let data: Vec<u8> = (0..len).map(|i| ((i * 31 + 7) & 0xff) as u8).collect();
            let one_shot = Md5Context::digest(&data);

            for chunk_size in [1usize, 7, 16, 64] {
                let mut ctx = Md5Context::new();
                for chunk in data.chunks(chunk_size) {
                    ctx.update(chunk);
                }
                assert_eq!(ctx.finish(), one_shot, "mismatch for len={len}, chunk={chunk_size}");
            }
        }
    }

    #[test]
    fn reinit_and_finish_into_validation() {
        let mut ctx = Md5Context::new();
        ctx.update(b"stale data");
        ctx.init();
        ctx.update(b"abc");

        let mut too_small = [0u8; VLC_HASH_MD5_DIGEST_SIZE - 1];
        assert!(matches!(ctx.finish_into(&mut too_small), Err(VlcError::InvalidArg(_))));

        // Re-init and verify hex output length and value.
        ctx.init();
        ctx.update(b"abc");
        let hex = ctx.finish_hex();
        assert_eq!(hex.len(), VLC_HASH_MD5_DIGEST_HEX_SIZE - 1);
        assert_eq!(hex, "900150983cd24fb0d6963f7d28e17f72");
    }
}
