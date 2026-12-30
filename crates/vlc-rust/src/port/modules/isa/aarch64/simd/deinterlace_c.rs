//! Pure-Rust port of `videolan/vlc` `modules/isa/aarch64/simd/deinterlace.c`.
//!
//! Upstream file: `modules/isa/aarch64/simd/deinterlace.c`
//! Copyright (C) 2022 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later compatible
//! with upstream `videolan/vlc`).

#![allow(unused_imports)]

use crate::prelude::*;

/// Upstream VLC module description string (`set_description`).
pub const MODULE_DESCRIPTION: &str = "AArch64 AvdSIMD optimisation for deinterlacing";

/// Upstream VLC CPU function capability (`set_cpu_funcs`).
pub const MODULE_CAPABILITY: &str = "deinterlace functions";

/// Upstream VLC CPU plugin score (`set_cpu_funcs(..., 10)`).
pub const MODULE_SCORE: i32 = 10;

/// Metadata descriptor corresponding to the upstream `vlc_module_begin()` block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcModuleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
}

/// Static module descriptor for the AArch64 AdvSIMD deinterlacing plugin.
pub const DEINTERLACE_AARCH64_SIMD_MODULE: VlcModuleDescriptor = VlcModuleDescriptor {
    description: MODULE_DESCRIPTION,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
};

/// Element-wise line-merge callback (`merge_cb` from `merge.h`).
///
/// Arguments match `(dest, src1, src2, len_bytes)`.
pub type MergeCb = fn(&mut [u8], &[u8], &[u8], usize);

/// Deinterlacing optimisation callbacks (`struct deinterlace_functions` from `merge.h`).
///
/// `merges[0]` handles 8-bit elements and `merges[1]` handles 16-bit elements.
#[derive(Debug, Clone, Copy, Default)]
pub struct DeinterlaceFunctions {
    pub merges: [Option<MergeCb>; 2],
}

impl DeinterlaceFunctions {
    /// Creates an empty callback table with no merge routines bound.
    pub const fn new() -> Self {
        Self {
            merges: [None, None],
        }
    }
}

/// Detects whether AArch64 Advanced SIMD (NEON) is available at runtime
/// (`vlc_CPU_ARM_NEON()`).
#[inline]
pub fn vlc_cpu_arm_neon() -> bool {
    #[cfg(target_arch = "aarch64")]
    {
        std::arch::is_aarch64_feature_detected!("neon")
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        false
    }
}

/// Element-wise unsigned rounding halving add for 8-bit samples
/// (`merge8_arm64`, matching AArch64 `URHADD .16B`: `(a + b + 1) >> 1`).
pub fn merge8_arm64(dest: &mut [u8], src1: &[u8], src2: &[u8], len: usize) {
    let count = len.min(dest.len()).min(src1.len()).min(src2.len());
    for ((d, &s1), &s2) in dest[..count]
        .iter_mut()
        .zip(src1[..count].iter())
        .zip(src2[..count].iter())
    {
        *d = (((s1 as u16) + (s2 as u16) + 1) >> 1) as u8;
    }
}

/// Element-wise unsigned rounding halving add for 16-bit native-endian samples
/// (`merge16_arm64`, matching AArch64 `URHADD .8H`: `(a + b + 1) >> 1`).
///
/// `len` is specified in bytes, matching `merge.h`.
pub fn merge16_arm64(dest: &mut [u8], src1: &[u8], src2: &[u8], len: usize) {
    let byte_count = len.min(dest.len()).min(src1.len()).min(src2.len()) & !1;
    for ((d_chunk, s1_chunk), s2_chunk) in dest[..byte_count]
        .chunks_exact_mut(2)
        .zip(src1[..byte_count].chunks_exact(2))
        .zip(src2[..byte_count].chunks_exact(2))
    {
        let a = u16::from_ne_bytes([s1_chunk[0], s1_chunk[1]]);
        let b = u16::from_ne_bytes([s2_chunk[0], s2_chunk[1]]);
        let avg = (((a as u32) + (b as u32) + 1) >> 1) as u16;
        d_chunk.copy_from_slice(&avg.to_ne_bytes());
    }
}

/// CPU probe callback (`Probe` in `deinterlace.c`) parameterized by explicit
/// NEON availability for deterministic testing across host architectures.
pub fn probe_with_neon(functions: &mut DeinterlaceFunctions, has_arm_neon: bool) {
    if has_arm_neon {
        functions.merges[0] = Some(merge8_arm64);
        functions.merges[1] = Some(merge16_arm64);
    }
}

/// Upstream `Probe(void *data)` entry point registered via `set_cpu_funcs`.
///
/// Populates `functions.merges[0]` and `functions.merges[1]` when
/// [`vlc_cpu_arm_neon()`] reports AArch64 NEON support.
pub fn probe(functions: &mut DeinterlaceFunctions) {
    probe_with_neon(functions, vlc_cpu_arm_neon());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_matches_upstream() {
        assert_eq!(
            DEINTERLACE_AARCH64_SIMD_MODULE.description,
            "AArch64 AvdSIMD optimisation for deinterlacing"
        );
        assert_eq!(
            DEINTERLACE_AARCH64_SIMD_MODULE.capability,
            "deinterlace functions"
        );
        assert_eq!(DEINTERLACE_AARCH64_SIMD_MODULE.score, 10);
    }

    #[test]
    fn probe_binds_callbacks_only_when_neon_present() {
        let mut funcs = DeinterlaceFunctions::new();
        assert!(funcs.merges[0].is_none());
        assert!(funcs.merges[1].is_none());

        probe_with_neon(&mut funcs, false);
        assert!(funcs.merges[0].is_none());
        assert!(funcs.merges[1].is_none());

        probe_with_neon(&mut funcs, true);
        assert!(funcs.merges[0].is_some());
        assert!(funcs.merges[1].is_some());
    }

    #[test]
    fn merge8_arm64_computes_urhadd_rounding() {
        let src1 = [0u8, 1, 2, 100, 254, 255, 17, 42];
        let src2 = [0u8, 2, 3, 101, 255, 255, 99, 43];
        let mut dest = [0u8; 8];

        let len = dest.len();
        merge8_arm64(&mut dest, &src1, &src2, len);
        // URHADD rounds (a + b + 1) >> 1 (half-up)
        assert_eq!(dest, [0, 2, 3, 101, 255, 255, 58, 43]);
    }

    #[test]
    fn merge16_arm64_computes_urhadd_rounding() {
        let vals1: [u16; 4] = [0, 1, 1000, u16::MAX];
        let vals2: [u16; 4] = [0, 2, 1001, u16::MAX];
        let mut src1 = Vec::with_capacity(8);
        let mut src2 = Vec::with_capacity(8);
        for v in vals1 {
            src1.extend_from_slice(&v.to_ne_bytes());
        }
        for v in vals2 {
            src2.extend_from_slice(&v.to_ne_bytes());
        }
        let mut dest = [0u8; 8];

        let len = dest.len();
        merge16_arm64(&mut dest, &src1, &src2, len);

        let out: Vec<u16> = dest
            .chunks_exact(2)
            .map(|c| u16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(out, vec![0, 2, 1001, u16::MAX]);
    }

    #[test]
    fn merge_respects_len_and_slice_bounds() {
        let src1 = [10u8, 20, 30, 40];
        let src2 = [20u8, 40, 60, 80];
        let mut dest = [0xAAu8; 4];

        merge8_arm64(&mut dest, &src1, &src2, 2);
        assert_eq!(dest, [15, 30, 0xAA, 0xAA]);

        // Odd byte length in merge16 leaves trailing odd byte untouched.
        let mut dest16 = [0x55u8; 5];
        let s1 = [0x00, 0x01, 0x02, 0x03, 0xFF];
        let s2 = [0x02, 0x01, 0x04, 0x03, 0xFF];
        merge16_arm64(&mut dest16, &s1, &s2, 5);
        assert_eq!(dest16[4], 0x55);
    }
}
