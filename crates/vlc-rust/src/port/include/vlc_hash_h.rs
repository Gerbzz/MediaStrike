//! Pure-Rust port of `videolan/vlc` `include/vlc_hash.h` (with MD5 state machine
//! matching `src/misc/md5.c` and hex formatting matching `vlc_hex_encode_binary`).
//!
//! Upstream provenance:
//! - `include/vlc_hash.h` — Copyright © 2004-2020 VLC authors and VideoLAN
//!   (Authors: Rémi Denis-Courmont, Rafaël Carré, Marvin Scholz)
//! - Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Provides simple and frequently used hash algorithms in VLC:
//! - [`VlcHashMd5`] (MD5 context, init/update/finish, and C-style wrappers)
//! - [`VlcHashDigest`] and [`vlc_hash_finish_hex`] / [`vlc_hash_finish_hex_into`]
//!   (type-safe Rust equivalent of C11 `_Generic`-based `vlc_hash_FinishHex`).

use crate::prelude::*;

/// MD5 digest output size in bytes (`VLC_HASH_MD5_DIGEST_SIZE`).
pub const VLC_HASH_MD5_DIGEST_SIZE: usize = 16;

/// MD5 digest hex representation buffer size in bytes (`VLC_HASH_MD5_DIGEST_HEX_SIZE`),
/// accounting for 2 ASCII hex characters per digest byte plus a trailing NUL byte.
pub const VLC_HASH_MD5_DIGEST_HEX_SIZE: usize = 33;

/// MD5 block size in bytes.
const MD5_BLOCK_SIZE: usize = 64;

/// Initial MD5 chaining variables (RFC 1321).
const MD5_INIT_A: u32 = 0x6745_2301;
const MD5_INIT_B: u32 = 0xefcd_ab89;
const MD5_INIT_C: u32 = 0x98ba_dcfe;
const MD5_INIT_D: u32 = 0x1032_5476;

/// MD5 round constants `floor(2^32 * abs(sin(i + 1)))` for `i = 0..64`.
const MD5_K: [u32; 64] = [
    0xd76a_a478, 0xe8c7_b756, 0x2420_70db, 0xc1bd_ceee,
    0xf57c_0faf, 0x4787_c62a, 0xa830_4613, 0xfd46_9501,
    0x6980_98d8, 0x8b44_f7af, 0xffff_5bb1, 0x895c_d7be,
    0x6b90_1122, 0xfd98_7193, 0xa679_438e, 0x49b4_0821,
    0xf61e_2562, 0xc040_b340, 0x265e_5a51, 0xe9b6_c7aa,
    0xd62f_105d, 0x0244_1453, 0xd8a1_e681, 0xe7d3_fbc8,
    0x21e1_cde6, 0xc337_07d6, 0xf4d5_0d87, 0x455a_14ed,
    0xa9e3_e905, 0xfcef_a3f8, 0x676f_02d9, 0x8d2a_4c8a,
    0xfffa_3942, 0x8771_f681, 0x6d9d_6122, 0xfde5_380c,
    0xa4be_ea44, 0x4bde_cfa9, 0xf6bb_4b60, 0xbebf_bc70,
    0x289b_7ec6, 0xeaa1_27fa, 0xd4ef_3085, 0x0488_1d05,
    0xd9d4_d039, 0xe6db_99e5, 0x1fa2_7cf8, 0xc4ac_5665,
    0xf429_2244, 0x432a_ff97, 0xab94_23a7, 0xfc93_a039,
    0x655b_59c3, 0x8f0c_cc92, 0xffef_f47d, 0x8584_5dd1,
    0x6fa8_7e4f, 0xfe2c_e6e0, 0xa301_4314, 0x4e08_11a1,
    0xf753_7e82, 0xbd3a_f235, 0x2ad7_d2bb, 0xeb86_d391,
];

/// Per-round left-rotation counts for rounds 1..=4.
const MD5_SHIFTS: [[u32; 4]; 4] = [
    [7, 12, 17, 22],
    [5, 9, 14, 20],
    [4, 11, 16, 23],
    [6, 10, 15, 21],
];

const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";

/// Common trait for VLC hash contexts, enabling generic hex finalization
/// mirroring the C11 `_Generic` `vlc_hash_FinishHex` macro.
pub trait VlcHashDigest {
    /// Binary digest length in bytes.
    const DIGEST_SIZE: usize;
    /// Hex-encoded digest buffer length in bytes (including NUL terminator).
    const DIGEST_HEX_SIZE: usize;

    /// Initializes or resets the hash context.
    fn init(&mut self);

    /// Feeds additional input bytes into the hash computation.
    fn update(&mut self, data: &[u8]);

    /// Finalizes the hash computation and writes the raw digest bytes to `output`.
    /// Returns the number of digest bytes written.
    fn finish_into(&mut self, output: &mut [u8]) -> VlcResult<usize>;

    /// Finalizes the hash computation and returns the lowercase hex string.
    fn finish_hex(&mut self) -> String {
        let mut raw = vec![0u8; Self::DIGEST_SIZE];
        let _ = self.finish_into(&mut raw);
        vlc_hex_encode_binary(&raw)
    }

    /// Finalizes the hash computation and writes lowercase ASCII hex plus a
    /// trailing NUL byte (`b'\0'`) into `output`, matching `vlc_hash_FinishHex`.
    ///
    /// Returns the hex character count (excluding the trailing NUL).
    fn finish_hex_into(&mut self, output: &mut [u8]) -> VlcResult<usize> {
        let needed = Self::DIGEST_SIZE * 2 + 1;
        if output.len() < needed {
            return Err(VlcError::InvalidArg(format!(
                "hex output buffer too small: need at least {needed} bytes, got {}",
                output.len()
            )));
        }
        let mut raw = vec![0u8; Self::DIGEST_SIZE];
        let n = self.finish_into(&mut raw)?;
        vlc_hex_encode_binary_into(&raw[..n], output)
    }
}

/// Encodes `input` bytes as a lowercase hexadecimal `String`.
pub fn vlc_hex_encode_binary(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for &b in input {
        out.push(HEX_LOWER[(b >> 4) as usize] as char);
        out.push(HEX_LOWER[(b & 0x0f) as usize] as char);
    }
    out
}

/// Encodes `input` bytes as lowercase hexadecimal ASCII into `output` with a
/// trailing NUL byte (`b'\0'`), matching `vlc_hex_encode_binary`.
///
/// Returns the number of hex characters written (excluding the trailing NUL).
pub fn vlc_hex_encode_binary_into(input: &[u8], output: &mut [u8]) -> VlcResult<usize> {
    let hex_len = input.len() * 2;
    if output.len() < hex_len + 1 {
        return Err(VlcError::InvalidArg(format!(
            "hex buffer too small: need {} bytes, got {}",
            hex_len + 1,
            output.len()
        )));
    }
    for (i, &b) in input.iter().enumerate() {
        output[i * 2] = HEX_LOWER[(b >> 4) as usize];
        output[i * 2 + 1] = HEX_LOWER[(b & 0x0f) as usize];
    }
    output[hex_len] = 0;
    Ok(hex_len)
}

/// Private internal MD5 state (`struct md5_s` in `vlc_hash.h`).
#[derive(Debug, Clone)]
struct Md5State {
    a: u32,
    b: u32,
    c: u32,
    d: u32,
    nblocks: u64,
    buf: [u8; MD5_BLOCK_SIZE],
    count: usize,
}

impl Default for Md5State {
    fn default() -> Self {
        Self {
            a: MD5_INIT_A,
            b: MD5_INIT_B,
            c: MD5_INIT_C,
            d: MD5_INIT_D,
            nblocks: 0,
            buf: [0u8; MD5_BLOCK_SIZE],
            count: 0,
        }
    }
}

impl Md5State {
    fn reset(&mut self) {
        self.a = MD5_INIT_A;
        self.b = MD5_INIT_B;
        self.c = MD5_INIT_C;
        self.d = MD5_INIT_D;
        self.nblocks = 0;
        self.buf = [0u8; MD5_BLOCK_SIZE];
        self.count = 0;
    }

    fn transform(&mut self, block: &[u8]) {
        debug_assert!(block.len() >= MD5_BLOCK_SIZE);

        let mut words = [0u32; 16];
        for (i, word) in words.iter_mut().enumerate() {
            let off = i * 4;
            *word = u32::from_le_bytes([block[off], block[off + 1], block[off + 2], block[off + 3]]);
        }

        let mut a = self.a;
        let mut b = self.b;
        let mut c = self.c;
        let mut d = self.d;

        for (i, &k) in MD5_K.iter().enumerate() {
            let round = i / 16;
            let (f, g) = match round {
                0 => (d ^ (b & (c ^ d)), i),
                1 => (c ^ (d & (b ^ c)), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let s = MD5_SHIFTS[round][i % 4];
            let next_b = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(words[g])
                    .wrapping_add(k)
                    .rotate_left(s),
            );
            (a, b, c, d) = (d, next_b, b, c);
        }

        self.a = self.a.wrapping_add(a);
        self.b = self.b.wrapping_add(b);
        self.c = self.c.wrapping_add(c);
        self.d = self.d.wrapping_add(d);
    }

    fn flush_if_full(&mut self) {
        if self.count == MD5_BLOCK_SIZE {
            let block = self.buf;
            self.transform(&block);
            self.count = 0;
            self.nblocks = self.nblocks.wrapping_add(1);
        }
    }

    fn write(&mut self, mut data: &[u8]) {
        self.flush_if_full();
        if data.is_empty() {
            return;
        }

        if self.count > 0 {
            let take = (MD5_BLOCK_SIZE - self.count).min(data.len());
            self.buf[self.count..self.count + take].copy_from_slice(&data[..take]);
            self.count += take;
            data = &data[take..];
            self.flush_if_full();
            if data.is_empty() {
                return;
            }
        }

        while data.len() >= MD5_BLOCK_SIZE {
            self.transform(&data[..MD5_BLOCK_SIZE]);
            self.count = 0;
            self.nblocks = self.nblocks.wrapping_add(1);
            data = &data[MD5_BLOCK_SIZE..];
        }

        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.count = data.len();
        }
    }

    fn final_digest(&mut self) -> [u8; VLC_HASH_MD5_DIGEST_SIZE] {
        self.flush_if_full();

        let total_bytes = self
            .nblocks
            .wrapping_mul(MD5_BLOCK_SIZE as u64)
            .wrapping_add(self.count as u64);
        let total_bits = total_bytes.wrapping_mul(8);

        if self.count < 56 {
            self.buf[self.count] = 0x80;
            self.count += 1;
            self.buf[self.count..56].fill(0);
        } else {
            self.buf[self.count] = 0x80;
            self.count += 1;
            self.buf[self.count..MD5_BLOCK_SIZE].fill(0);
            self.count = MD5_BLOCK_SIZE;
            self.flush_if_full();
            self.buf[..56].fill(0);
        }

        self.buf[56..64].copy_from_slice(&total_bits.to_le_bytes());
        let final_block = self.buf;
        self.transform(&final_block);

        let mut digest = [0u8; VLC_HASH_MD5_DIGEST_SIZE];
        digest[0..4].copy_from_slice(&self.a.to_le_bytes());
        digest[4..8].copy_from_slice(&self.b.to_le_bytes());
        digest[8..12].copy_from_slice(&self.c.to_le_bytes());
        digest[12..16].copy_from_slice(&self.d.to_le_bytes());
        self.buf[..VLC_HASH_MD5_DIGEST_SIZE].copy_from_slice(&digest);
        digest
    }
}

/// MD5 hash context (`struct vlc_hash_md5_ctx` / `vlc_hash_md5_t`).
#[derive(Debug, Clone)]
pub struct VlcHashMd5 {
    priv_state: Md5State,
}

/// Alias matching `struct vlc_hash_md5_ctx`.
pub type VlcHashMd5Ctx = VlcHashMd5;

/// C-compatible type alias matching `vlc_hash_md5_t`.
#[allow(non_camel_case_types)]
pub type vlc_hash_md5_t = VlcHashMd5;

impl Default for VlcHashMd5 {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcHashMd5 {
    /// Creates and initializes a new MD5 hash context.
    pub fn new() -> Self {
        Self {
            priv_state: Md5State::default(),
        }
    }

    /// Initializes or resets the MD5 hash context (`vlc_hash_md5_Init`).
    pub fn init(&mut self) {
        self.priv_state.reset();
    }

    /// Updates the MD5 hash computation with `data` (`vlc_hash_md5_Update`).
    pub fn update(&mut self, data: &[u8]) {
        self.priv_state.write(data);
    }

    /// Finishes the MD5 hash computation and returns the 16-byte digest.
    pub fn finish(&mut self) -> [u8; VLC_HASH_MD5_DIGEST_SIZE] {
        self.priv_state.final_digest()
    }

    /// Finishes the MD5 hash computation and writes the 16-byte digest into `output`
    /// (`vlc_hash_md5_Finish`).
    pub fn finish_into(&mut self, output: &mut [u8]) -> VlcResult<()> {
        if output.len() < VLC_HASH_MD5_DIGEST_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "MD5 output buffer too small: need at least {} bytes, got {}",
                VLC_HASH_MD5_DIGEST_SIZE,
                output.len()
            )));
        }
        let digest = self.finish();
        output[..VLC_HASH_MD5_DIGEST_SIZE].copy_from_slice(&digest);
        Ok(())
    }

    /// Finishes the MD5 hash computation and returns its 32-char lowercase hex digest.
    pub fn finish_hex(&mut self) -> String {
        let digest = self.finish();
        vlc_hex_encode_binary(&digest)
    }

    /// One-shot MD5 digest helper for a byte slice.
    pub fn digest(data: &[u8]) -> [u8; VLC_HASH_MD5_DIGEST_SIZE] {
        let mut ctx = Self::new();
        ctx.update(data);
        ctx.finish()
    }

    /// One-shot MD5 lowercase hexadecimal digest helper for a byte slice.
    pub fn digest_hex(data: &[u8]) -> String {
        let mut ctx = Self::new();
        ctx.update(data);
        ctx.finish_hex()
    }
}

impl VlcHashDigest for VlcHashMd5 {
    const DIGEST_SIZE: usize = VLC_HASH_MD5_DIGEST_SIZE;
    const DIGEST_HEX_SIZE: usize = VLC_HASH_MD5_DIGEST_HEX_SIZE;

    fn init(&mut self) {
        VlcHashMd5::init(self);
    }

    fn update(&mut self, data: &[u8]) {
        VlcHashMd5::update(self, data);
    }

    fn finish_into(&mut self, output: &mut [u8]) -> VlcResult<usize> {
        VlcHashMd5::finish_into(self, output)?;
        Ok(VLC_HASH_MD5_DIGEST_SIZE)
    }
}

/// Initializes or resets an MD5 hash context (`vlc_hash_md5_Init`).
pub fn vlc_hash_md5_init(ctx: &mut VlcHashMd5) {
    ctx.init();
}

/// Updates an MD5 hash context with `data` (`vlc_hash_md5_Update`).
pub fn vlc_hash_md5_update(ctx: &mut VlcHashMd5, data: &[u8]) {
    ctx.update(data);
}

/// Finishes an MD5 hash computation and writes the digest to `output` (`vlc_hash_md5_Finish`).
pub fn vlc_hash_md5_finish(ctx: &mut VlcHashMd5, output: &mut [u8]) -> VlcResult<()> {
    ctx.finish_into(output)
}

/// Finishes any [`VlcHashDigest`] computation and returns its lowercase hex string
/// (Rust equivalent of `vlc_hash_FinishHex`).
pub fn vlc_hash_finish_hex<H: VlcHashDigest>(ctx: &mut H) -> String {
    ctx.finish_hex()
}

/// Finishes any [`VlcHashDigest`] computation and writes its NUL-terminated lowercase
/// hex representation into `output`, matching `vlc_hash_FinishHex(ctx, output)`.
pub fn vlc_hash_finish_hex_into<H: VlcHashDigest>(
    ctx: &mut H,
    output: &mut [u8],
) -> VlcResult<usize> {
    ctx.finish_hex_into(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_rfc1321_and_vlc_vectors() {
        assert_eq!(VlcHashMd5::digest_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(VlcHashMd5::digest_hex(b"a"), "0cc175b9c0f1b6a831c399e269772661");
        assert_eq!(VlcHashMd5::digest_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            VlcHashMd5::digest_hex(b"message digest"),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );
        assert_eq!(
            VlcHashMd5::digest_hex(b"abcdefghijklmnopqrstuvwxyz"),
            "c3fcd3d76192e4007dfb496cca67e13b"
        );
        assert_eq!(
            VlcHashMd5::digest_hex(
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"
            ),
            "d174ab98d277d9f5a5611c2c9f419d9f"
        );
        assert_eq!(
            VlcHashMd5::digest_hex(
                b"12345678901234567890123456789012345678901234567890123456789012345678901234567890"
            ),
            "57edf4a22be3c955ac49da2e2107b67a"
        );
    }

    #[test]
    fn md5_streaming_chunk_boundaries_and_reinit() {
        let payload = b"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef_extra_bytes";
        let expected = VlcHashMd5::digest(payload);

        let mut ctx = VlcHashMd5::new();
        // Feed across exact 56-byte and 64-byte boundaries in irregular chunks.
        for chunk in [
            &payload[..7],
            &payload[7..56],
            &payload[56..64],
            &payload[64..65],
            &payload[65..],
        ] {
            vlc_hash_md5_update(&mut ctx, chunk);
        }

        let mut out = [0u8; VLC_HASH_MD5_DIGEST_SIZE];
        vlc_hash_md5_finish(&mut ctx, &mut out).expect("16-byte buffer must succeed");
        assert_eq!(out, expected);

        // Re-initializing an existing context must discard prior state cleanly.
        vlc_hash_md5_init(&mut ctx);
        vlc_hash_md5_update(&mut ctx, b"abc");
        assert_eq!(vlc_hash_finish_hex(&mut ctx), "900150983cd24fb0d6963f7d28e17f72");
    }

    #[test]
    fn md5_finish_hex_into_and_buffer_validation() {
        let mut ctx = VlcHashMd5::new();
        ctx.update(b"abc");

        let mut small = [0u8; VLC_HASH_MD5_DIGEST_SIZE - 1];
        assert!(matches!(ctx.finish_into(&mut small), Err(VlcError::InvalidArg(_))));

        let mut small_hex = [0u8; VLC_HASH_MD5_DIGEST_HEX_SIZE - 1];
        assert!(matches!(
            vlc_hash_finish_hex_into(&mut ctx, &mut small_hex),
            Err(VlcError::InvalidArg(_))
        ));

        let mut hex_buf = [0xffu8; VLC_HASH_MD5_DIGEST_HEX_SIZE];
        let written = vlc_hash_finish_hex_into(&mut ctx, &mut hex_buf)
            .expect("33-byte hex buffer must succeed");
        assert_eq!(written, 32);
        assert_eq!(&hex_buf[..32], b"900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(hex_buf[32], 0);
    }
}
