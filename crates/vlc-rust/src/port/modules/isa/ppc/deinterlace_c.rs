//! Pure-Rust port of `videolan/vlc` `modules/isa/ppc/deinterlace.c`.
//!
//! PowerPC AltiVec deinterlacing line-merge routines and CPU capability probe.
//!
//! Upstream provenance:
//! - File: `modules/isa/ppc/deinterlace.c`
//! - Copyright (C) 2011, 2026 VLC authors and VideoLAN
//! - Authors: Sam Hocevar, Eric Petit, Mazen Ewiss
//! - License: LGPL-2.1-or-later

use crate::prelude::*;

/// Module description string matching `set_description(...)` in upstream `deinterlace.c`.
pub const MODULE_DESCRIPTION: &str = "PowerPC optimisation for deinterlacing";

/// CPU capability category matching `set_cpu_funcs("deinterlace functions", Probe, 20)`.
pub const MODULE_CAPABILITY: &str = "deinterlace functions";

/// Module priority score matching `set_cpu_funcs(..., 20)`.
pub const MODULE_SCORE: i32 = 20;

/// AltiVec vector register alignment in bytes (128-bit / 16 bytes).
pub const ALTIVEC_ALIGNMENT: usize = 16;

/// Per-byte `0x7f` mask for branchless 16-byte SWAR rounded averaging (`vec_avg`).
const VEC_AVG_HALF_MASK: u128 = 0x7f7f_7f7f_7f7f_7f7f_7f7f_7f7f_7f7f_7f7f;

/// Function signature for deinterlace line-merge callbacks (`merge_cb` in `merge.h`).
pub type MergeFn = fn(dest: &mut [u8], s1: &[u8], s2: &[u8], bytes: usize);

/// Deinterlacing optimisation callbacks (`struct deinterlace_functions` in `merge.h`).
///
/// `merges[0]` holds the 8-bit element merge routine and `merges[1]` holds the 16-bit routine.
#[derive(Debug, Clone, Copy, Default)]
pub struct DeinterlaceFunctions {
    pub merges: [Option<MergeFn>; 2],
}

impl DeinterlaceFunctions {
    /// Creates an empty callback table with no registered SIMD routines.
    pub const fn new() -> Self {
        Self { merges: [None, None] }
    }

    /// Returns the registered 8-bit merge callback (`merges[0]`), if any.
    pub const fn merge_8bit(&self) -> Option<MergeFn> {
        self.merges[0]
    }

    /// Returns the registered 16-bit merge callback (`merges[1]`), if any.
    pub const fn merge_16bit(&self) -> Option<MergeFn> {
        self.merges[1]
    }
}

/// Static descriptor mirroring the `vlc_module_begin()` metadata block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
}

/// Module metadata exported by `modules/isa/ppc/deinterlace.c`.
pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    description: MODULE_DESCRIPTION,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
};

/// Computes the rounded average of two 8-bit samples: `((a + b + 1) >> 1) as u8`.
///
/// Matches both the C scalar fallback and PowerPC AltiVec `vec_avg`.
#[inline]
pub const fn avg_u8_rounded(a: u8, b: u8) -> u8 {
    (((a as u16) + (b as u16) + 1) >> 1) as u8
}

/// Computes `vec_avg` across a 16-byte block without cross-byte borrow.
///
/// Identity for unsigned bytes: `((a + b + 1) >> 1) == (a | b) - ((a ^ b) >> 1)`.
/// Because `(x | y) >= ((x ^ y) >> 1)` holds for every byte independently,
/// the 128-bit subtraction never borrows across byte boundaries.
#[inline]
fn avg_block16(dest: &mut [u8], s1: &[u8], s2: &[u8]) {
    let mut b1 = [0u8; ALTIVEC_ALIGNMENT];
    let mut b2 = [0u8; ALTIVEC_ALIGNMENT];
    b1.copy_from_slice(s1);
    b2.copy_from_slice(s2);

    let v1 = u128::from_ne_bytes(b1);
    let v2 = u128::from_ne_bytes(b2);
    let avg = (v1 | v2) - (((v1 ^ v2) >> 1) & VEC_AVG_HALF_MASK);
    dest.copy_from_slice(&avg.to_ne_bytes());
}

/// Blends `bytes` bytes from `s1` and `s2` into `dest` using rounded averaging (`(a + b + 1) >> 1`).
///
/// Preserves the three-phase alignment structure of `MergeAltivec` in safe pure Rust:
/// 1. Scalar prefix until `dest` reaches 16-byte alignment (or `bytes` ends).
/// 2. 16-byte vector-width block loop (`vec_avg` equivalent for aligned or unaligned sources).
/// 3. Scalar tail for any remaining trailing bytes.
pub fn try_merge_altivec(
    dest: &mut [u8],
    s1: &[u8],
    s2: &[u8],
    bytes: usize,
) -> VlcResult<()> {
    if dest.len() < bytes || s1.len() < bytes || s2.len() < bytes {
        return Err(VlcError::InvalidArg(format!(
            "buffer too small for merge_altivec: need {bytes} bytes (dest={}, s1={}, s2={})",
            dest.len(),
            s1.len(),
            s2.len(),
        )));
    }

    if bytes == 0 {
        return Ok(());
    }

    let dest = &mut dest[..bytes];
    let s1 = &s1[..bytes];
    let s2 = &s2[..bytes];

    // Phase 1: scalar prefix until `dest` is 16-byte aligned.
    let align_offset = (dest.as_ptr() as usize) & (ALTIVEC_ALIGNMENT - 1);
    let prefix_len = if align_offset == 0 {
        0
    } else {
        (ALTIVEC_ALIGNMENT - align_offset).min(bytes)
    };

    for ((d, &a), &b) in dest[..prefix_len]
        .iter_mut()
        .zip(&s1[..prefix_len])
        .zip(&s2[..prefix_len])
    {
        *d = avg_u8_rounded(a, b);
    }

    // Phase 2: 16-byte vector-width blocks (equivalent to aligned/unaligned vec_avg loops).
    let rest_dest = &mut dest[prefix_len..];
    let rest_s1 = &s1[prefix_len..];
    let rest_s2 = &s2[prefix_len..];

    let mut d_chunks = rest_dest.chunks_exact_mut(ALTIVEC_ALIGNMENT);
    let mut s1_chunks = rest_s1.chunks_exact(ALTIVEC_ALIGNMENT);
    let mut s2_chunks = rest_s2.chunks_exact(ALTIVEC_ALIGNMENT);

    for ((dc, c1), c2) in (&mut d_chunks).zip(&mut s1_chunks).zip(&mut s2_chunks) {
        avg_block16(dc, c1, c2);
    }

    // Phase 3: scalar tail for the final (< 16) bytes.
    let d_tail = d_chunks.into_remainder();
    let s1_tail = s1_chunks.remainder();
    let s2_tail = s2_chunks.remainder();

    for ((d, &a), &b) in d_tail.iter_mut().zip(s1_tail).zip(s2_tail) {
        *d = avg_u8_rounded(a, b);
    }

    Ok(())
}

/// `MergeFn`-compatible wrapper mirroring `MergeAltivec` in `modules/isa/ppc/deinterlace.c`.
///
/// # Panics
/// Panics if `dest`, `s1`, or `s2` has fewer than `bytes` elements.
pub fn merge_altivec(dest: &mut [u8], s1: &[u8], s2: &[u8], bytes: usize) {
    if let Err(err) = try_merge_altivec(dest, s1, s2, bytes) {
        panic!("{err}");
    }
}

/// Returns whether the compilation target guarantees PowerPC AltiVec support (`vlc_CPU_ALTIVEC()`).
pub const fn vlc_cpu_altivec() -> bool {
    cfg!(all(
        any(target_arch = "powerpc", target_arch = "powerpc64"),
        target_feature = "altivec"
    ))
}

/// Registers `merge_altivec` in `functions.merges[0]` when `has_altivec` is `true` (`Probe`).
pub fn probe_with_altivec(functions: &mut DeinterlaceFunctions, has_altivec: bool) {
    if has_altivec {
        functions.merges[0] = Some(merge_altivec);
    }
}

/// Probes host CPU capabilities and installs `merge_altivec` if AltiVec is enabled.
pub fn probe(functions: &mut DeinterlaceFunctions) {
    probe_with_altivec(functions, vlc_cpu_altivec());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_metadata_matches_upstream() {
        assert_eq!(MODULE_DESCRIPTOR.description, "PowerPC optimisation for deinterlacing");
        assert_eq!(MODULE_DESCRIPTOR.capability, "deinterlace functions");
        assert_eq!(MODULE_DESCRIPTOR.score, 20);
        assert_eq!(ALTIVEC_ALIGNMENT, 16);
    }

    #[test]
    fn probe_registers_8bit_merge_only_when_altivec_enabled() {
        let mut funcs = DeinterlaceFunctions::new();
        probe_with_altivec(&mut funcs, false);
        assert!(funcs.merge_8bit().is_none());
        assert!(funcs.merge_16bit().is_none());

        probe_with_altivec(&mut funcs, true);
        let merge = funcs.merge_8bit().expect("8-bit merge callback should be set");
        assert!(funcs.merge_16bit().is_none());

        let mut dest = [0u8; 4];
        merge(&mut dest, &[0, 1, 254, 255], &[1, 2, 255, 255], 4);
        assert_eq!(dest, [1, 2, 255, 255]);
    }

    #[test]
    fn merge_altivec_matches_scalar_across_alignments_and_lengths() {
        // Test lengths 0..=49 and varying start offsets (0..16) to cover prefix,
        // 16-byte SWAR blocks (aligned and unaligned sources), and tail bytes.
        let mut src1 = [0u8; 80];
        let mut src2 = [0u8; 80];
        for i in 0..src1.len() {
            src1[i] = ((i * 37 + 13) & 0xff) as u8;
            src2[i] = ((i * 53 + 200) & 0xff) as u8;
        }

        for offset in 0..16 {
            for len in [0usize, 1, 7, 15, 16, 17, 31, 32, 33, 49] {
                let mut dest = vec![0xAAu8; offset + len + 5];
                let s1_off = (offset + 3) % 16;
                let s2_off = (offset + 7) % 16;

                try_merge_altivec(
                    &mut dest[offset..],
                    &src1[s1_off..],
                    &src2[s2_off..],
                    len,
                )
                .expect("valid slice lengths should succeed");

                for i in 0..len {
                    let expected = avg_u8_rounded(src1[s1_off + i], src2[s2_off + i]);
                    assert_eq!(
                        dest[offset + i],
                        expected,
                        "mismatch at offset={offset}, len={len}, i={i}"
                    );
                }
                // Guard bytes before and after the merged span must remain untouched.
                assert!(dest[..offset].iter().all(|&b| b == 0xAA));
                assert!(dest[offset + len..].iter().all(|&b| b == 0xAA));
            }
        }
    }

    #[test]
    fn try_merge_altivec_rejects_short_buffers() {
        let mut dest = [0u8; 8];
        let s1 = [1u8; 8];
        let s2 = [2u8; 7];
        let err = try_merge_altivec(&mut dest, &s1, &s2, 8).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
