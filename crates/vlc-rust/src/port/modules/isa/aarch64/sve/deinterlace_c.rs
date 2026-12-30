//! Pure-Rust port of `videolan/vlc` `modules/isa/aarch64/sve/deinterlace.c`.
//!
//! AArch64 Scalable Vector Extension (SVE) deinterlacing probe and scanline
//! merge routines.
//!
//! # Upstream Provenance
//! - Source: `modules/isa/aarch64/sve/deinterlace.c` (with merge kernel
//!   semantics from `modules/isa/aarch64/sve/merge.S` and
//!   `modules/video_filter/deinterlace/merge.h`)
//! - Copyright (C) 2022 Rémi Denis-Courmont
//! - License: LGPL-2.1-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Upstream VLC module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "AArch64 SVE optimisation for deinterlacing";

/// Upstream VLC CPU capability name (`set_cpu_funcs`).
pub const MODULE_CAPABILITY: &str = "deinterlace functions";

/// Upstream VLC module priority score (`set_cpu_funcs`).
pub const MODULE_SCORE: i32 = 20;

/// Callback signature for blending two scanline buffers into `dst`.
///
/// Matches `merge_cb` (`void (*)(void *d, const void *s1, const void *s2, size_t len)`)
/// in `modules/video_filter/deinterlace/merge.h`, where `len` is specified in bytes.
pub type MergeCallback = fn(dst: &mut [u8], src1: &[u8], src2: &[u8], len: usize);

/// Deinterlacing optimisation callbacks (`struct deinterlace_functions`).
///
/// Indexed by the binary order of magnitude of the element size in bytes:
/// - `merges[0]`: 8-bit element merge callback
/// - `merges[1]`: 16-bit element merge callback
#[derive(Debug, Copy, Clone, Default)]
pub struct DeinterlaceFunctions {
    pub merges: [Option<MergeCallback>; 2],
}

impl DeinterlaceFunctions {
    /// Creates an empty `DeinterlaceFunctions` table with no registered callbacks.
    pub const fn new() -> Self {
        Self { merges: [None, None] }
    }

    /// Returns the 8-bit scanline merge callback, if probed.
    pub const fn merge8(&self) -> Option<MergeCallback> {
        self.merges[0]
    }

    /// Returns the 16-bit scanline merge callback, if probed.
    pub const fn merge16(&self) -> Option<MergeCallback> {
        self.merges[1]
    }
}

/// Runtime detection for AArch64 SVE (`vlc_CPU_ARM_SVE()`).
pub fn vlc_cpu_arm_sve() -> bool {
    #[cfg(target_arch = "aarch64")]
    {
        std::arch::is_aarch64_feature_detected!("sve")
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        false
    }
}

/// Pure-Rust equivalent of `merge8_arm_sve` from `modules/isa/aarch64/sve/merge.S`.
///
/// Computes the element-wise floor average `((a as u16 + b as u16) >> 1) as u8`
/// across `len` bytes (clamped to the shortest provided slice).
pub fn merge8_arm_sve(dst: &mut [u8], src1: &[u8], src2: &[u8], len: usize) {
    let count = len.min(dst.len()).min(src1.len()).min(src2.len());
    for ((d, &a), &b) in dst[..count]
        .iter_mut()
        .zip(&src1[..count])
        .zip(&src2[..count])
    {
        *d = ((u16::from(a) + u16::from(b)) >> 1) as u8;
    }
}

/// Checked variant of [`merge8_arm_sve`] validating that `dst`, `src1`, and `src2`
/// each provide at least `len` bytes.
pub fn try_merge8_arm_sve(
    dst: &mut [u8],
    src1: &[u8],
    src2: &[u8],
    len: usize,
) -> VlcResult<()> {
    if dst.len() < len || src1.len() < len || src2.len() < len {
        return Err(VlcError::InvalidArg(format!(
            "merge8_arm_sve requires {len} bytes (dst={}, src1={}, src2={})",
            dst.len(),
            src1.len(),
            src2.len()
        )));
    }
    merge8_arm_sve(dst, src1, src2, len);
    Ok(())
}

/// Pure-Rust equivalent of `merge16_arm_sve` from `modules/isa/aarch64/sve/merge.S`.
///
/// Processes `len / 2` native-endian 16-bit elements (`lsr x3, x3, #1`),
/// computing `((a as u32 + b as u32) >> 1) as u16` for each lane.
/// Any trailing odd byte is left untouched, matching the SVE assembly loop.
pub fn merge16_arm_sve(dst: &mut [u8], src1: &[u8], src2: &[u8], len: usize) {
    let byte_limit = len.min(dst.len()).min(src1.len()).min(src2.len());
    let elem_count = byte_limit >> 1;
    let used_bytes = elem_count << 1;

    for ((d_chunk, s1_chunk), s2_chunk) in dst[..used_bytes]
        .chunks_exact_mut(2)
        .zip(src1[..used_bytes].chunks_exact(2))
        .zip(src2[..used_bytes].chunks_exact(2))
    {
        let a = u16::from_ne_bytes([s1_chunk[0], s1_chunk[1]]);
        let b = u16::from_ne_bytes([s2_chunk[0], s2_chunk[1]]);
        let avg = ((u32::from(a) + u32::from(b)) >> 1) as u16;
        d_chunk.copy_from_slice(&avg.to_ne_bytes());
    }
}

/// Checked variant of [`merge16_arm_sve`] validating that `len` is even and that
/// `dst`, `src1`, and `src2` each provide at least `len` bytes.
pub fn try_merge16_arm_sve(
    dst: &mut [u8],
    src1: &[u8],
    src2: &[u8],
    len: usize,
) -> VlcResult<()> {
    if len % 2 != 0 {
        return Err(VlcError::InvalidArg(format!(
            "merge16_arm_sve byte length {len} must be even"
        )));
    }
    if dst.len() < len || src1.len() < len || src2.len() < len {
        return Err(VlcError::InvalidArg(format!(
            "merge16_arm_sve requires {len} bytes (dst={}, src1={}, src2={})",
            dst.len(),
            src1.len(),
            src2.len()
        )));
    }
    merge16_arm_sve(dst, src1, src2, len);
    Ok(())
}

/// Registers AArch64 SVE deinterlace merge callbacks when `has_sve` is true.
///
/// Mirrors `Probe(void *data)` from `modules/isa/aarch64/sve/deinterlace.c`.
/// Returns `true` if SVE callbacks were installed.
pub fn probe_with_sve(functions: &mut DeinterlaceFunctions, has_sve: bool) -> bool {
    if has_sve {
        functions.merges[0] = Some(merge8_arm_sve);
        functions.merges[1] = Some(merge16_arm_sve);
        true
    } else {
        false
    }
}

/// Probes the host CPU for AArch64 SVE and installs `merge8_arm_sve` and
/// `merge16_arm_sve` into `functions` if supported (`Probe` in `deinterlace.c`).
pub fn probe(functions: &mut DeinterlaceFunctions) -> bool {
    probe_with_sve(functions, vlc_cpu_arm_sve())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_metadata_matches_upstream() {
        assert_eq!(MODULE_DESCRIPTION, "AArch64 SVE optimisation for deinterlacing");
        assert_eq!(MODULE_CAPABILITY, "deinterlace functions");
        assert_eq!(MODULE_SCORE, 20);
    }

    #[test]
    fn probe_with_sve_registers_both_merge_callbacks() {
        let mut funcs = DeinterlaceFunctions::new();
        assert!(!probe_with_sve(&mut funcs, false));
        assert!(funcs.merge8().is_none());
        assert!(funcs.merge16().is_none());

        assert!(probe_with_sve(&mut funcs, true));
        let m8 = funcs.merge8().expect("8-bit merge callback should be registered");
        let m16 = funcs.merge16().expect("16-bit merge callback should be registered");

        let mut out8 = [0u8; 2];
        m8(&mut out8, &[10, 200], &[20, 250], 2);
        assert_eq!(out8, [15, 225]);

        let mut out16 = [0u8; 2];
        m16(&mut out16, &1000u16.to_ne_bytes(), &2000u16.to_ne_bytes(), 2);
        assert_eq!(u16::from_ne_bytes(out16), 1500);
    }

    #[test]
    fn merge8_averages_without_u8_overflow() {
        let s1 = [0u8, 255, 100, 201, 42];
        let s2 = [0u8, 255, 151, 202, 99];
        let mut dst = [0xAAu8; 5];

        merge8_arm_sve(&mut dst, &s1, &s2, 4);
        assert_eq!(dst, [0, 255, 125, 201, 0xAA]);

        assert!(try_merge8_arm_sve(&mut dst, &s1, &s2, 6).is_err());
    }

    #[test]
    fn merge16_averages_native_u16_lanes_without_overflow() {
        let a_vals: [u16; 3] = [0, u16::MAX, 1001];
        let b_vals: [u16; 3] = [1, u16::MAX, 2002];
        let s1: Vec<u8> = a_vals.iter().flat_map(|v| v.to_ne_bytes()).collect();
        let s2: Vec<u8> = b_vals.iter().flat_map(|v| v.to_ne_bytes()).collect();
        let mut dst = vec![0x55u8; 7];

        // 7 bytes -> 3 16-bit elements (6 bytes); trailing 7th byte untouched.
        merge16_arm_sve(&mut dst, &s1, &s2, 7);
        let out: Vec<u16> = dst[..6]
            .chunks_exact(2)
            .map(|c| u16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(out, vec![0, u16::MAX, 1501]);
        assert_eq!(dst[6], 0x55);

        assert!(try_merge16_arm_sve(&mut dst, &s1, &s2, 5).is_err());
    }
}
