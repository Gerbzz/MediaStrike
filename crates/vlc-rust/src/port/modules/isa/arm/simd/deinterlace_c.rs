//! Pure-Rust port of `videolan/vlc` `modules/isa/arm/simd/deinterlace.c`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/isa/arm/simd/deinterlace.c`
//! - Companion interface: `modules/video_filter/deinterlace/merge.h`
//! - Companion kernels: `modules/isa/arm/simd/merge.S`
//! - Copyright (C) 2022 Rémi Denis-Courmont (upstream C)
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use crate::prelude::*;

/// VLC plugin description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "ARM SIMD optimisation for deinterlacing";

/// VLC CPU-function capability name (`set_cpu_funcs`).
pub const MODULE_CAPABILITY: &str = "deinterlace functions";

/// VLC module priority score (`set_cpu_funcs(..., 10)`).
pub const MODULE_SCORE: i32 = 10;

/// Element-wise vector average callback (`merge_cb` in `merge.h`).
///
/// Computes the element-wise halving average of `src1` and `src2` into `dst`.
pub type MergeCb = fn(dst: &mut [u8], src1: &[u8], src2: &[u8]);

/// Deinterlacing optimisation callbacks (`struct deinterlace_functions` in `merge.h`).
///
/// Indexed by the binary order of magnitude of the element size in bytes:
/// - `merges[0]`: 8-bit element merge routine
/// - `merges[1]`: 16-bit element merge routine
#[derive(Debug, Clone, Copy, Default)]
pub struct DeinterlaceFunctions {
    pub merges: [Option<MergeCb>; 2],
}

impl DeinterlaceFunctions {
    /// Creates an empty callback table with no SIMD overrides registered.
    pub const fn new() -> Self {
        Self {
            merges: [None, None],
        }
    }

    /// Invokes the registered 8-bit merge callback (`merges[0]`).
    pub fn merge8(&self, dst: &mut [u8], src1: &[u8], src2: &[u8]) -> VlcResult<()> {
        let cb = self
            .merges[0]
            .ok_or_else(|| VlcError::Unsupported("8-bit merge callback not probed".to_owned()))?;
        cb(dst, src1, src2);
        Ok(())
    }

    /// Invokes the registered 16-bit merge callback (`merges[1]`).
    pub fn merge16(&self, dst: &mut [u8], src1: &[u8], src2: &[u8]) -> VlcResult<()> {
        let cb = self
            .merges[1]
            .ok_or_else(|| VlcError::Unsupported("16-bit merge callback not probed".to_owned()))?;
        cb(dst, src1, src2);
        Ok(())
    }
}

/// CPU capability snapshot used by `Probe` (`vlc_CPU_ARMv6()`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ArmCpuCaps {
    pub armv6: bool,
}

/// Returns whether the target exposes ARMv6 SIMD instructions (`vlc_CPU_ARMv6()`).
pub const fn vlc_cpu_armv6() -> bool {
    cfg!(all(target_arch = "arm", target_feature = "v6"))
}

/// Safe pure-Rust equivalent of `merge8_armv6` (`uhadd8` in `merge.S`).
///
/// Computes the unsigned 8-bit halving average `(a + b) >> 1` for each byte
/// across `dst.len().min(src1.len()).min(src2.len())` bytes.
pub fn merge8_armv6(dst: &mut [u8], src1: &[u8], src2: &[u8]) {
    let len = dst.len().min(src1.len()).min(src2.len());
    for ((d, &a), &b) in dst[..len]
        .iter_mut()
        .zip(&src1[..len])
        .zip(&src2[..len])
    {
        *d = ((a as u16 + b as u16) >> 1) as u8;
    }
}

/// Safe pure-Rust equivalent of `merge16_armv6` (`uhadd16` in `merge.S`).
///
/// Computes the unsigned 16-bit halving average `(a + b) >> 1` for each
/// native-endian `u16` lane across `dst.len().min(src1.len()).min(src2.len())` bytes.
pub fn merge16_armv6(dst: &mut [u8], src1: &[u8], src2: &[u8]) {
    let len = dst.len().min(src1.len()).min(src2.len()) & !1;
    for ((d, s1), s2) in dst[..len]
        .chunks_exact_mut(2)
        .zip(src1[..len].chunks_exact(2))
        .zip(src2[..len].chunks_exact(2))
    {
        let a = u16::from_ne_bytes([s1[0], s1[1]]) as u32;
        let b = u16::from_ne_bytes([s2[0], s2[1]]) as u32;
        let avg = ((a + b) >> 1) as u16;
        d.copy_from_slice(&avg.to_ne_bytes());
    }
}

/// Probes host CPU capabilities and installs ARMv6 SIMD merge routines (`Probe`).
pub fn probe(funcs: &mut DeinterlaceFunctions) {
    probe_with_caps(
        funcs,
        ArmCpuCaps {
            armv6: vlc_cpu_armv6(),
        },
    );
}

/// Probes with explicit CPU capabilities (`Probe` in `deinterlace.c`).
pub fn probe_with_caps(funcs: &mut DeinterlaceFunctions, caps: ArmCpuCaps) {
    if caps.armv6 {
        funcs.merges[0] = Some(merge8_armv6);
        funcs.merges[1] = Some(merge16_armv6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_metadata_matches_upstream() {
        assert_eq!(MODULE_DESCRIPTION, "ARM SIMD optimisation for deinterlacing");
        assert_eq!(MODULE_CAPABILITY, "deinterlace functions");
        assert_eq!(MODULE_SCORE, 10);
    }

    #[test]
    fn probe_populates_only_when_armv6_supported() {
        let mut funcs = DeinterlaceFunctions::new();
        probe_with_caps(&mut funcs, ArmCpuCaps { armv6: false });
        assert!(funcs.merges[0].is_none());
        assert!(funcs.merges[1].is_none());

        let mut dst = [0u8; 4];
        assert!(matches!(
            funcs.merge8(&mut dst, &[1, 2, 3, 4], &[5, 6, 7, 8]),
            Err(VlcError::Unsupported(_))
        ));

        probe_with_caps(&mut funcs, ArmCpuCaps { armv6: true });
        assert!(funcs.merges[0].is_some());
        assert!(funcs.merges[1].is_some());
    }

    #[test]
    fn merge8_armv6_computes_uhadd8_average() {
        let mut funcs = DeinterlaceFunctions::new();
        probe_with_caps(&mut funcs, ArmCpuCaps { armv6: true });

        let src1 = [0u8, 1, 254, 255, 100];
        let src2 = [0u8, 2, 255, 255, 200];
        let mut dst = [0u8; 5];

        funcs.merge8(&mut dst, &src1, &src2).expect("merge8 probed");
        assert_eq!(dst, [0, 1, 254, 255, 150]);
    }

    #[test]
    fn merge16_armv6_computes_uhadd16_average() {
        let mut funcs = DeinterlaceFunctions::new();
        probe_with_caps(&mut funcs, ArmCpuCaps { armv6: true });

        let a: [u16; 3] = [0, 1001, u16::MAX];
        let b: [u16; 3] = [1, 2000, u16::MAX];
        let mut src1 = [0u8; 6];
        let mut src2 = [0u8; 6];
        for i in 0..3 {
            src1[2 * i..2 * i + 2].copy_from_slice(&a[i].to_ne_bytes());
            src2[2 * i..2 * i + 2].copy_from_slice(&b[i].to_ne_bytes());
        }
        let mut dst = [0u8; 6];

        funcs.merge16(&mut dst, &src1, &src2).expect("merge16 probed");

        let out = [
            u16::from_ne_bytes([dst[0], dst[1]]),
            u16::from_ne_bytes([dst[2], dst[3]]),
            u16::from_ne_bytes([dst[4], dst[5]]),
        ];
        assert_eq!(out, [0, 1500, u16::MAX]);
    }
}
