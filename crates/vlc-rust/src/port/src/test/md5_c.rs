//! Pure-Rust port of `videolan/vlc` `src/test/md5.c`.
//!
//! Copyright (C) 2011 VideoLAN
//! Upstream author: Jean-Baptiste Kempf <jb@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! Provides the `MD5_SAMPLES` test vectors and `test_vlc_hash_md5` test
//! harness from `src/test/md5.c`, backed by a self-contained safe pure-Rust
//! implementation of VLC's `vlc_hash_md5_t` / `vlc_hash_FinishHex` API.

use std::fmt::Write as _;

use crate::prelude::{VlcError, VlcResult};

/// MD5 digest output size in bytes (`VLC_HASH_MD5_DIGEST_SIZE`).
pub const VLC_HASH_MD5_DIGEST_SIZE: usize = 16;

/// MD5 digest hex representation buffer size in bytes (`VLC_HASH_MD5_DIGEST_HEX_SIZE`),
/// matching 32 lowercase hex digits plus a trailing NUL byte in C.
pub const VLC_HASH_MD5_DIGEST_HEX_SIZE: usize = 33;

/// Input string and expected lowercase hex MD5 digest (`md5_sample_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Md5Sample {
    /// Input UTF-8/ASCII string to hash (`psz_string`).
    pub psz_string: &'static str,
    /// Expected 32-character lowercase hexadecimal MD5 digest (`psz_md5`).
    pub psz_md5: &'static str,
}

/// Standard RFC 1321 and VLC MD5 test vectors from `src/test/md5.c` (`md5_samples[]`).
pub const MD5_SAMPLES: &[Md5Sample] = &[
    Md5Sample {
        psz_string: "",
        psz_md5: "d41d8cd98f00b204e9800998ecf8427e",
    },
    Md5Sample {
        psz_string: "a",
        psz_md5: "0cc175b9c0f1b6a831c399e269772661",
    },
    Md5Sample {
        psz_string: "abc",
        psz_md5: "900150983cd24fb0d6963f7d28e17f72",
    },
    Md5Sample {
        psz_string: "message digest",
        psz_md5: "f96b697d7cb7938d525a2f31aaf161d0",
    },
    Md5Sample {
        psz_string: "abcdefghijklmnopqrstuvwxyz",
        psz_md5: "c3fcd3d76192e4007dfb496cca67e13b",
    },
    Md5Sample {
        psz_string: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
        psz_md5: "d174ab98d277d9f5a5611c2c9f419d9f",
    },
    Md5Sample {
        psz_string: "12345678901234567890123456789012345678901234567890123456789012345678901234567890",
        psz_md5: "57edf4a22be3c955ac49da2e2107b67a",
    },
    Md5Sample {
        psz_string: "azertyuiop",
        psz_md5: "7682fe272099ea26efe39c890b33675b",
    },
];

/// Per-round left-rotation counts defined by RFC 1321.
const MD5_SHIFTS: [u32; 64] = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
    5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
    4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
    6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
];

/// 64-element sine constant table `floor(2^32 * abs(sin(i + 1)))` from RFC 1321.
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

/// Safe pure-Rust MD5 hash context mirroring `vlc_hash_md5_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcHashMd5 {
    a: u32,
    b: u32,
    c: u32,
    d: u32,
    total_bytes: u64,
    buf: [u8; 64],
    count: usize,
}

impl Default for VlcHashMd5 {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcHashMd5 {
    /// Creates a new initialized MD5 hash context.
    pub const fn new() -> Self {
        Self {
            a: 0x6745_2301,
            b: 0xefcd_ab89,
            c: 0x98ba_dcfe,
            d: 0x1032_5476,
            total_bytes: 0,
            buf: [0u8; 64],
            count: 0,
        }
    }

    /// Resets the context to its initial RFC 1321 state (`vlc_hash_md5_Init`).
    pub fn init(&mut self) {
        *self = Self::new();
    }

    /// Feeds `data` into the MD5 digest computation (`vlc_hash_md5_Update`).
    pub fn update(&mut self, data: &[u8]) {
        if data.is_empty() {
            return;
        }

        let mut offset = 0usize;
        if self.count > 0 {
            let take = (64 - self.count).min(data.len());
            self.buf[self.count..self.count + take].copy_from_slice(&data[..take]);
            self.count += take;
            offset += take;
            if self.count == 64 {
                let block = self.buf;
                self.transform(&block);
                self.count = 0;
            }
        }

        while offset + 64 <= data.len() {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[offset..offset + 64]);
            self.transform(&block);
            offset += 64;
        }

        let rem = data.len() - offset;
        if rem > 0 {
            self.buf[..rem].copy_from_slice(&data[offset..]);
            self.count = rem;
        }

        self.total_bytes = self.total_bytes.wrapping_add(data.len() as u64);
    }

    /// Finalizes the MD5 computation and returns the 16-byte raw digest (`vlc_hash_md5_Finish`).
    pub fn finish(&mut self) -> [u8; VLC_HASH_MD5_DIGEST_SIZE] {
        let bit_len = self.total_bytes.wrapping_mul(8);

        self.buf[self.count] = 0x80;
        self.count += 1;

        if self.count > 56 {
            self.buf[self.count..64].fill(0);
            let block = self.buf;
            self.transform(&block);
            self.buf[..56].fill(0);
        } else {
            self.buf[self.count..56].fill(0);
        }

        self.buf[56..64].copy_from_slice(&bit_len.to_le_bytes());
        let final_block = self.buf;
        self.transform(&final_block);

        let mut digest = [0u8; VLC_HASH_MD5_DIGEST_SIZE];
        digest[0..4].copy_from_slice(&self.a.to_le_bytes());
        digest[4..8].copy_from_slice(&self.b.to_le_bytes());
        digest[8..12].copy_from_slice(&self.c.to_le_bytes());
        digest[12..16].copy_from_slice(&self.d.to_le_bytes());
        digest
    }

    /// Finalizes the MD5 computation and returns the 32-char lowercase hex digest (`vlc_hash_FinishHex`).
    pub fn finish_hex(&mut self) -> String {
        let digest = self.finish();
        encode_hex_lower(&digest)
    }

    fn transform(&mut self, block: &[u8; 64]) {
        let mut words = [0u32; 16];
        for (i, word) in words.iter_mut().enumerate() {
            let base = i * 4;
            *word = u32::from_le_bytes([
                block[base],
                block[base + 1],
                block[base + 2],
                block[base + 3],
            ]);
        }

        let (mut a, mut b, mut c, mut d) = (self.a, self.b, self.c, self.d);

        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => (d ^ (b & (c ^ d)), i),
                16..=31 => (c ^ (d & (b ^ c)), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };

            let temp = d;
            d = c;
            c = b;
            b = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(MD5_K[i])
                    .wrapping_add(words[g])
                    .rotate_left(MD5_SHIFTS[i]),
            );
            a = temp;
        }

        self.a = self.a.wrapping_add(a);
        self.b = self.b.wrapping_add(b);
        self.c = self.c.wrapping_add(c);
        self.d = self.d.wrapping_add(d);
    }
}

/// Encodes a byte slice as a lowercase hexadecimal string (`vlc_hex_encode_binary`).
pub fn encode_hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Initializes an MD5 context (`vlc_hash_md5_Init`).
pub fn vlc_hash_md5_init(ctx: &mut VlcHashMd5) {
    ctx.init();
}

/// Updates an MD5 context with input bytes (`vlc_hash_md5_Update`).
pub fn vlc_hash_md5_update(ctx: &mut VlcHashMd5, data: &[u8]) {
    ctx.update(data);
}

/// Finishes an MD5 context and writes the 16-byte digest into `output` (`vlc_hash_md5_Finish`).
pub fn vlc_hash_md5_finish(ctx: &mut VlcHashMd5, output: &mut [u8]) -> VlcResult<()> {
    if output.len() < VLC_HASH_MD5_DIGEST_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "output buffer too small: {} < {VLC_HASH_MD5_DIGEST_SIZE}",
            output.len()
        )));
    }
    let digest = ctx.finish();
    output[..VLC_HASH_MD5_DIGEST_SIZE].copy_from_slice(&digest);
    Ok(())
}

/// Finishes an MD5 context and returns its lowercase hex digest (`vlc_hash_FinishHex`).
pub fn vlc_hash_finish_hex(ctx: &mut VlcHashMd5) -> String {
    ctx.finish_hex()
}

/// Computes the lowercase hex MD5 digest for `data` in one shot.
pub fn md5_hex(data: &[u8]) -> String {
    let mut ctx = VlcHashMd5::new();
    ctx.update(data);
    ctx.finish_hex()
}

/// Runs all `MD5_SAMPLES` checks matching `test_vlc_hash_md5()` in `src/test/md5.c`.
pub fn test_vlc_hash_md5() -> VlcResult<()> {
    for sample in MD5_SAMPLES {
        let mut md5 = VlcHashMd5::new();
        vlc_hash_md5_init(&mut md5);
        vlc_hash_md5_update(&mut md5, sample.psz_string.as_bytes());
        let psz_hash = vlc_hash_finish_hex(&mut md5);

        if psz_hash != sample.psz_md5 {
            return Err(VlcError::Generic(format!(
                "Output: {psz_hash}\nExpected: {}",
                sample.psz_md5
            )));
        }
    }
    Ok(())
}

/// Entry point mirroring `main(void)` in `src/test/md5.c`.
pub fn run_md5_test() -> VlcResult<()> {
    test_vlc_hash_md5()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_md5_samples_match() {
        assert_eq!(MD5_SAMPLES.len(), 8);
        assert_eq!(VLC_HASH_MD5_DIGEST_SIZE, 16);
        assert_eq!(VLC_HASH_MD5_DIGEST_HEX_SIZE, 33);
        assert_eq!(test_vlc_hash_md5(), Ok(()));
    }

    #[test]
    fn incremental_updates_match_single_shot_across_block_boundaries() {
        let sample = MD5_SAMPLES[6]; // 80-byte digit string spanning >1 64-byte block
        let bytes = sample.psz_string.as_bytes();

        for chunk_size in [1usize, 7, 16, 63, 64, 65] {
            let mut ctx = VlcHashMd5::new();
            for chunk in bytes.chunks(chunk_size) {
                vlc_hash_md5_update(&mut ctx, chunk);
            }
            assert_eq!(vlc_hash_finish_hex(&mut ctx), sample.psz_md5);
        }
    }

    #[test]
    fn block_padding_edge_lengths_and_reinit() {
        // 55, 56, 63, and 64 byte inputs exercise single-block vs two-block padding boundaries.
        let mut ctx = VlcHashMd5::new();
        let data55 = [b'x'; 55];
        vlc_hash_md5_update(&mut ctx, &data55);
        let hex55 = vlc_hash_finish_hex(&mut ctx);
        assert_eq!(hex55, "04364420e25c512fd958a70738aa8f72");

        // Re-initializing the context must clear all previous state cleanly.
        vlc_hash_md5_init(&mut ctx);
        vlc_hash_md5_update(&mut ctx, b"abc");
        assert_eq!(vlc_hash_finish_hex(&mut ctx), "900150983cd24fb0d6963f7d28e17f72");

        // Raw finish buffer validation.
        let mut small_buf = [0u8; 15];
        vlc_hash_md5_init(&mut ctx);
        assert!(vlc_hash_md5_finish(&mut ctx, &mut small_buf).is_err());

        let mut exact_buf = [0u8; VLC_HASH_MD5_DIGEST_SIZE];
        vlc_hash_md5_init(&mut ctx);
        vlc_hash_md5_update(&mut ctx, b"a");
        assert_eq!(vlc_hash_md5_finish(&mut ctx, &mut exact_buf), Ok(()));
        assert_eq!(
            encode_hex_lower(&exact_buf),
            "0cc175b9c0f1b6a831c399e269772661"
        );
    }

    #[test]
    fn padding_56_and_64_byte_vectors_match_rfc1321() {
        // 56 bytes: "01234567" * 7 -> triggers two-block padding branch (count == 57 > 56).
        let msg56 = b"01234567012345670123456701234567012345670123456701234567";
        assert_eq!(msg56.len(), 56);
        assert_eq!(md5_hex(msg56), "19e80817ef026edb4791f2ea7dd80d5c");

        // 64 bytes: "01234567" * 8 -> exact block boundary before padding.
        let msg64 = b"0123456701234567012345670123456701234567012345670123456701234567";
        assert_eq!(msg64.len(), 64);
        assert_eq!(md5_hex(msg64), "520620de89e220f9b5850cc97cbff46c");
        assert_eq!(run_md5_test(), Ok(()));
    }
}
