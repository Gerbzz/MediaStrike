//! Pure-Rust port of `videolan/vlc` `modules/isa/x86/deinterlace.c`.
//!
//! X86 deinterlacing merge (scanline blending) functions and CPU capability probe.
//!
//! # Upstream Provenance
//! - Source file: `modules/isa/x86/deinterlace.c` (and `modules/video_filter/deinterlace/merge.h`
//!   for `struct deinterlace_functions` / `merge_cb` contract)
//! - Copyright (C) 2011, 2026 VLC authors and VideoLAN
//! - Authors: Sam Hocevar, Sigmund Augdal Helberg, Mazen Ewiss
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::{VlcError, VlcResult};

/// Module description from `vlc_module_begin() / set_description(...)`.
pub const MODULE_DESCRIPTION: &str = "X86 optimisation for deinterlacing";

/// Module capability from `set_cpu_funcs("deinterlace functions", Probe, 20)`.
pub const MODULE_CAPABILITY: &str = "deinterlace functions";

/// Module priority score from `set_cpu_funcs("deinterlace functions", Probe, 20)`.
pub const MODULE_SCORE: i32 = 20;

/// Metadata describing the x86 deinterlace CPU module.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DeinterlaceModuleInfo {
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
}

/// Static descriptor matching the `vlc_module_begin()` block in `deinterlace.c`.
pub const DEINTERLACE_X86_MODULE: DeinterlaceModuleInfo = DeinterlaceModuleInfo {
    description: MODULE_DESCRIPTION,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
};

/// Element-wise rounded-average callback signature (`merge_cb` in `merge.h`).
///
/// Arguments are `(dest, s1, s2, i_bytes)`.
pub type MergeCb = fn(&mut [u8], &[u8], &[u8], usize);

/// Deinterlacing optimisation callbacks (`struct deinterlace_functions` in `merge.h`).
///
/// Indexed by `log2(element_bytes)`:
/// - `merges[0]`: 8-bit pixel merge
/// - `merges[1]`: 16-bit pixel merge
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct DeinterlaceFunctions {
    pub merges: [Option<MergeCb>; 2],
}

impl DeinterlaceFunctions {
    /// Creates an empty callback table with no merge routines registered.
    pub const fn new() -> Self {
        Self { merges: [None, None] }
    }

    /// Returns the 8-bit merge callback if registered.
    pub const fn merge_8bit(&self) -> Option<MergeCb> {
        self.merges[0]
    }

    /// Returns the 16-bit merge callback if registered.
    pub const fn merge_16bit(&self) -> Option<MergeCb> {
        self.merges[1]
    }
}

/// Computes the rounded average `(a + b + 1) >> 1` for an 8-bit unsigned sample,
/// matching x86 `pavgb` and the C expression `(*p_s1 + *p_s2 + 1) >> 1`.
#[inline(always)]
const fn pavgb(a: u8, b: u8) -> u8 {
    (((a as u16) + (b as u16) + 1) >> 1) as u8
}

/// Computes the rounded average `(a + b + 1) >> 1` for a 16-bit unsigned sample,
/// matching x86 `pavgw` and the C expression `(*p_s1 + *p_s2 + 1) >> 1`.
#[inline(always)]
const fn pavgw(a: u16, b: u16) -> u16 {
    (((a as u32) + (b as u32) + 1) >> 1) as u16
}

/// Pure-Rust equivalent of `Merge8BitSSE2`.
///
/// Computes `dest[i] = (s1[i] + s2[i] + 1) >> 1` for `min(bytes, dest.len(), s1.len(), s2.len())`
/// bytes, structured in 16-byte blocks plus scalar tail to mirror the SSE2 `pavgb` loop.
pub fn merge_8bit_sse2(dest: &mut [u8], s1: &[u8], s2: &[u8], bytes: usize) {
    let len = bytes.min(dest.len()).min(s1.len()).min(s2.len());
    let dest = &mut dest[..len];
    let s1 = &s1[..len];
    let s2 = &s2[..len];

    let mut d_chunks = dest.chunks_exact_mut(16);
    let mut s1_chunks = s1.chunks_exact(16);
    let mut s2_chunks = s2.chunks_exact(16);

    for ((d_blk, a_blk), b_blk) in (&mut d_chunks).zip(&mut s1_chunks).zip(&mut s2_chunks) {
        for i in 0..16 {
            d_blk[i] = pavgb(a_blk[i], b_blk[i]);
        }
    }

    for ((d, &a), &b) in d_chunks
        .into_remainder()
        .iter_mut()
        .zip(s1_chunks.remainder())
        .zip(s2_chunks.remainder())
    {
        *d = pavgb(a, b);
    }
}

/// Bounds-checked wrapper around [`merge_8bit_sse2`].
pub fn merge_8bit_sse2_checked(
    dest: &mut [u8],
    s1: &[u8],
    s2: &[u8],
    bytes: usize,
) -> VlcResult<()> {
    if dest.len() < bytes || s1.len() < bytes || s2.len() < bytes {
        return Err(VlcError::InvalidArg(format!(
            "merge_8bit_sse2 requires at least {bytes} bytes in all buffers"
        )));
    }
    merge_8bit_sse2(dest, s1, s2, bytes);
    Ok(())
}

/// Pure-Rust equivalent of `Merge16BitSSE2` operating on byte slices containing native-endian `u16` words.
///
/// Matches C semantics: `i_words = i_bytes / 2`, processing 8 words (16 bytes) per vector step and
/// any trailing words sequentially. Any trailing odd byte (`bytes % 2 == 1`) is left untouched.
pub fn merge_16bit_sse2(dest: &mut [u8], s1: &[u8], s2: &[u8], bytes: usize) {
    let word_count = (bytes / 2)
        .min(dest.len() / 2)
        .min(s1.len() / 2)
        .min(s2.len() / 2);
    let active_bytes = word_count * 2;

    let dest = &mut dest[..active_bytes];
    let s1 = &s1[..active_bytes];
    let s2 = &s2[..active_bytes];

    let mut d_chunks = dest.chunks_exact_mut(16);
    let mut s1_chunks = s1.chunks_exact(16);
    let mut s2_chunks = s2.chunks_exact(16);

    for ((d_blk, a_blk), b_blk) in (&mut d_chunks).zip(&mut s1_chunks).zip(&mut s2_chunks) {
        for w in 0..8 {
            let off = w * 2;
            let a = u16::from_ne_bytes([a_blk[off], a_blk[off + 1]]);
            let b = u16::from_ne_bytes([b_blk[off], b_blk[off + 1]]);
            let avg = pavgw(a, b).to_ne_bytes();
            d_blk[off] = avg[0];
            d_blk[off + 1] = avg[1];
        }
    }

    for ((d_word, a_word), b_word) in d_chunks
        .into_remainder()
        .chunks_exact_mut(2)
        .zip(s1_chunks.remainder().chunks_exact(2))
        .zip(s2_chunks.remainder().chunks_exact(2))
    {
        let a = u16::from_ne_bytes([a_word[0], a_word[1]]);
        let b = u16::from_ne_bytes([b_word[0], b_word[1]]);
        let avg = pavgw(a, b).to_ne_bytes();
        d_word[0] = avg[0];
        d_word[1] = avg[1];
    }
}

/// Typed `u16`-slice variant of [`merge_16bit_sse2`].
pub fn merge_16bit_words_sse2(dest: &mut [u16], s1: &[u16], s2: &[u16], words: usize) {
    let count = words.min(dest.len()).min(s1.len()).min(s2.len());
    let dest = &mut dest[..count];
    let s1 = &s1[..count];
    let s2 = &s2[..count];

    let mut d_chunks = dest.chunks_exact_mut(8);
    let mut s1_chunks = s1.chunks_exact(8);
    let mut s2_chunks = s2.chunks_exact(8);

    for ((d_blk, a_blk), b_blk) in (&mut d_chunks).zip(&mut s1_chunks).zip(&mut s2_chunks) {
        for i in 0..8 {
            d_blk[i] = pavgw(a_blk[i], b_blk[i]);
        }
    }

    for ((d, &a), &b) in d_chunks
        .into_remainder()
        .iter_mut()
        .zip(s1_chunks.remainder())
        .zip(s2_chunks.remainder())
    {
        *d = pavgw(a, b);
    }
}

/// Bounds-checked wrapper around [`merge_16bit_sse2`].
pub fn merge_16bit_sse2_checked(
    dest: &mut [u8],
    s1: &[u8],
    s2: &[u8],
    bytes: usize,
) -> VlcResult<()> {
    let required = (bytes / 2) * 2;
    if dest.len() < required || s1.len() < required || s2.len() < required {
        return Err(VlcError::InvalidArg(format!(
            "merge_16bit_sse2 requires at least {required} bytes in all buffers"
        )));
    }
    merge_16bit_sse2(dest, s1, s2, bytes);
    Ok(())
}

/// Runtime SSE2 capability check corresponding to `vlc_CPU_SSE2()`.
pub fn vlc_cpu_sse2() -> bool {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        std::is_x86_feature_detected!("sse2")
    }
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    {
        false
    }
}

/// Registers SSE2 deinterlace merge callbacks into `functions` when `has_sse2` is true.
pub fn probe_with_cpu(functions: &mut DeinterlaceFunctions, has_sse2: bool) {
    if has_sse2 {
        functions.merges[0] = Some(merge_8bit_sse2);
        functions.merges[1] = Some(merge_16bit_sse2);
    }
}

/// Pure-Rust equivalent of `Probe(void *data)` in `deinterlace.c`.
///
/// Inspects runtime CPU features via [`vlc_cpu_sse2()`] and installs
/// [`merge_8bit_sse2`] and [`merge_16bit_sse2`] when SSE2 is available.
pub fn probe(functions: &mut DeinterlaceFunctions) {
    probe_with_cpu(functions, vlc_cpu_sse2());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_8bit_rounds_up_like_pavgb_across_blocks_and_tail() {
        // 23 bytes: exercises one 16-byte SIMD block + 7-byte scalar tail.
        let s1: Vec<u8> = (0u8..23).map(|i| i.wrapping_mul(11)).collect();
        let s2: Vec<u8> = (0u8..23).map(|i| 255u8.wrapping_sub(i.wrapping_mul(7))).collect();
        let mut dest = vec![0u8; 23];

        merge_8bit_sse2(&mut dest, &s1, &s2, 23);

        for i in 0..23 {
            let expected = (((s1[i] as u16) + (s2[i] as u16) + 1) >> 1) as u8;
            assert_eq!(dest[i], expected, "mismatch at byte {i}");
        }
        // Check exact rounding edge cases: (0 + 1 + 1) >> 1 = 1, (255 + 255 + 1) >> 1 = 255.
        let mut edge_out = [0u8; 4];
        merge_8bit_sse2(&mut edge_out, &[0, 1, 254, 255], &[1, 2, 255, 255], 4);
        assert_eq!(edge_out, [1, 2, 255, 255]);
    }

    #[test]
    fn merge_16bit_handles_full_range_without_overflow_and_ignores_odd_byte() {
        // 11 words (22 bytes) + 1 trailing odd byte (23 bytes total).
        let w1: [u16; 11] = [0, 1, 2, 100, 32767, 32768, 65534, 65535, 17, 4095, 50000];
        let w2: [u16; 11] = [0, 0, 3, 101, 32768, 32769, 65535, 65535, 18, 4096, 60000];

        let mut s1 = Vec::with_capacity(23);
        let mut s2 = Vec::with_capacity(23);
        for (&a, &b) in w1.iter().zip(w2.iter()) {
            s1.extend_from_slice(&a.to_ne_bytes());
            s2.extend_from_slice(&b.to_ne_bytes());
        }
        s1.push(0xAA);
        s2.push(0x55);

        let mut dest = vec![0x7Eu8; 23];
        merge_16bit_sse2(&mut dest, &s1, &s2, 23);

        for i in 0..11 {
            let got = u16::from_ne_bytes([dest[i * 2], dest[i * 2 + 1]]);
            let expected = (((w1[i] as u32) + (w2[i] as u32) + 1) >> 1) as u16;
            assert_eq!(got, expected, "mismatch at word {i}");
        }
        assert_eq!(dest[22], 0x7E, "trailing odd byte must remain untouched");

        let mut words_out = [0u16; 11];
        merge_16bit_words_sse2(&mut words_out, &w1, &w2, 11);
        for i in 0..11 {
            let expected = (((w1[i] as u32) + (w2[i] as u32) + 1) >> 1) as u16;
            assert_eq!(words_out[i], expected);
        }
    }

    #[test]
    fn probe_registers_callbacks_only_when_sse2_enabled() {
        let mut funcs = DeinterlaceFunctions::new();
        assert!(funcs.merge_8bit().is_none());
        assert!(funcs.merge_16bit().is_none());

        probe_with_cpu(&mut funcs, false);
        assert!(funcs.merge_8bit().is_none());
        assert!(funcs.merge_16bit().is_none());

        probe_with_cpu(&mut funcs, true);
        let m8 = funcs.merge_8bit().expect("8-bit merge must be registered");
        let m16 = funcs.merge_16bit().expect("16-bit merge must be registered");

        let mut out = [0u8; 2];
        m8(&mut out, &[10, 20], &[11, 22], 2);
        assert_eq!(out, [11, 21]);

        let mut out16 = [0u8; 2];
        m16(&mut out16, &1000u16.to_ne_bytes(), &1003u16.to_ne_bytes(), 2);
        assert_eq!(u16::from_ne_bytes(out16), 1002);
    }

    #[test]
    fn checked_wrappers_and_module_metadata_match_upstream() {
        assert_eq!(DEINTERLACE_X86_MODULE.description, "X86 optimisation for deinterlacing");
        assert_eq!(DEINTERLACE_X86_MODULE.capability, "deinterlace functions");
        assert_eq!(DEINTERLACE_X86_MODULE.score, 20);

        let mut short_dest = [0u8; 3];
        assert!(matches!(
            merge_8bit_sse2_checked(&mut short_dest, &[1, 2, 3, 4], &[1, 2, 3, 4], 4),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            merge_16bit_sse2_checked(&mut short_dest, &[1, 2, 3, 4], &[1, 2, 3, 4], 4),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
