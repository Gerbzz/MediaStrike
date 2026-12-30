//! Pure-Rust port of `videolan/vlc` `modules/isa/arm/neon/deinterlace.c`.
//!
//! Upstream provenance:
//! - File: `modules/isa/arm/neon/deinterlace.c`
//! - Copyright (C) 2022 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later), as distributed
//!   with VideoLAN VLC.
//!
//! Registers ARM NEON line-blending (`merge8_arm_neon` and `merge16_arm_neon`)
//! callbacks into [`DeinterlaceFunctions`] when ARM NEON is available, and
//! provides pure-Rust safe implementations of the 8-bit and 16-bit halving-add
//! (`vhadd.u8` / `vhadd.u16`) scanline merge kernels.

use crate::prelude::*;

/// Upstream `set_description("ARM NEON optimisation for deinterlacing")`.
pub const MODULE_DESCRIPTION: &str = "ARM NEON optimisation for deinterlacing";

/// Upstream `set_cpu_funcs("deinterlace functions", Probe, 20)` capability name.
pub const MODULE_CAPABILITY: &str = "deinterlace functions";

/// Upstream module priority score (`20`).
pub const MODULE_SCORE: i32 = 20;

/// Line-blending callback (`merge_cb` from `modules/video_filter/deinterlace/merge.h`).
///
/// Computes the element-wise rounded-down (halving) average of `src1` and `src2`
/// into `dest` for `len` bytes.
pub type MergeCb = fn(&mut [u8], &[u8], &[u8], usize);

/// Deinterlacing optimisation callbacks (`struct deinterlace_functions`).
///
/// Entries in `merges` are indexed by the binary order of magnitude of the
/// element size in bytes: `0` for 8-bit (`1` byte), `1` for 16-bit (`2` bytes).
#[derive(Copy, Clone, Debug, Default)]
pub struct DeinterlaceFunctions {
    pub merges: [Option<MergeCb>; 2],
}

impl DeinterlaceFunctions {
    /// Creates an empty [`DeinterlaceFunctions`] dispatch table.
    pub const fn new() -> Self {
        Self {
            merges: [None, None],
        }
    }

    /// Invokes the registered merge callback for `elem_size_shift`
    /// (`0` = 8-bit elements, `1` = 16-bit elements).
    pub fn merge(
        &self,
        elem_size_shift: usize,
        dest: &mut [u8],
        src1: &[u8],
        src2: &[u8],
        len: usize,
    ) -> VlcResult<()> {
        let slot = self.merges.get(elem_size_shift).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "invalid deinterlace merge element shift {elem_size_shift}"
            ))
        })?;
        let cb = slot.ok_or_else(|| {
            VlcError::Unsupported(format!(
                "no deinterlace merge callback registered for shift {elem_size_shift}"
            ))
        })?;
        cb(dest, src1, src2, len);
        Ok(())
    }
}

/// Static plugin metadata mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Copy, Clone, Debug)]
pub struct VlcModuleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub probe: fn(&mut DeinterlaceFunctions) -> bool,
}

/// Module descriptor instance for `modules/isa/arm/neon/deinterlace.c`.
pub const DEINTERLACE_NEON_MODULE: VlcModuleDescriptor = VlcModuleDescriptor {
    description: MODULE_DESCRIPTION,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
    probe,
};

/// Returns `true` when the build target guarantees ARM NEON support
/// (mirroring `vlc_CPU_ARM_NEON()`).
pub const fn vlc_cpu_arm_neon() -> bool {
    cfg!(target_arch = "aarch64") || (cfg!(target_arch = "arm") && cfg!(target_feature = "neon"))
}

/// Safe pure-Rust equivalent of `merge8_arm_neon` (`vhadd.u8`).
///
/// Computes `((a as u16 + b as u16) >> 1) as u8` for each byte up to
/// `len.min(dest.len()).min(src1.len()).min(src2.len())`.
pub fn merge8_arm_neon(dest: &mut [u8], src1: &[u8], src2: &[u8], len: usize) {
    let n = len.min(dest.len()).min(src1.len()).min(src2.len());
    for ((d, &a), &b) in dest[..n].iter_mut().zip(&src1[..n]).zip(&src2[..n]) {
        *d = ((u16::from(a) + u16::from(b)) >> 1) as u8;
    }
}

/// Safe pure-Rust equivalent of `merge16_arm_neon` (`vhadd.u16`).
///
/// Computes `((a as u32 + b as u32) >> 1) as u16` on little-endian 16-bit
/// elements across `len` bytes (rounded down to an even byte count and clamped
/// to the shortest slice).
pub fn merge16_arm_neon(dest: &mut [u8], src1: &[u8], src2: &[u8], len: usize) {
    let n = len.min(dest.len()).min(src1.len()).min(src2.len()) & !1;
    for ((d_chunk, s1_chunk), s2_chunk) in dest[..n]
        .chunks_exact_mut(2)
        .zip(src1[..n].chunks_exact(2))
        .zip(src2[..n].chunks_exact(2))
    {
        let a = u16::from_le_bytes([s1_chunk[0], s1_chunk[1]]);
        let b = u16::from_le_bytes([s2_chunk[0], s2_chunk[1]]);
        let avg = ((u32::from(a) + u32::from(b)) >> 1) as u16;
        d_chunk.copy_from_slice(&avg.to_le_bytes());
    }
}

/// Probes and installs the NEON deinterlace merge callbacks into `functions`
/// when `has_neon` is `true` (mirroring `static void Probe(void *data)`).
pub fn probe_with_neon(functions: &mut DeinterlaceFunctions, has_neon: bool) -> bool {
    if has_neon {
        functions.merges[0] = Some(merge8_arm_neon);
        functions.merges[1] = Some(merge16_arm_neon);
        true
    } else {
        false
    }
}

/// Probes the host CPU for ARM NEON via [`vlc_cpu_arm_neon`] and populates
/// `functions` if supported.
pub fn probe(functions: &mut DeinterlaceFunctions) -> bool {
    probe_with_neon(functions, vlc_cpu_arm_neon())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_constants_match_upstream() {
        assert_eq!(MODULE_DESCRIPTION, "ARM NEON optimisation for deinterlacing");
        assert_eq!(MODULE_CAPABILITY, "deinterlace functions");
        assert_eq!(MODULE_SCORE, 20);
        assert_eq!(DEINTERLACE_NEON_MODULE.description, MODULE_DESCRIPTION);
        assert_eq!(DEINTERLACE_NEON_MODULE.capability, MODULE_CAPABILITY);
        assert_eq!(DEINTERLACE_NEON_MODULE.score, 20);
    }

    #[test]
    fn probe_registers_callbacks_only_when_neon_enabled() {
        let mut funcs = DeinterlaceFunctions::new();
        assert!(!probe_with_neon(&mut funcs, false));
        assert!(funcs.merges[0].is_none());
        assert!(funcs.merges[1].is_none());

        assert!(probe_with_neon(&mut funcs, true));
        assert!(funcs.merges[0].is_some());
        assert!(funcs.merges[1].is_some());

        let mut host_funcs = DeinterlaceFunctions::new();
        let detected = (DEINTERLACE_NEON_MODULE.probe)(&mut host_funcs);
        assert_eq!(detected, vlc_cpu_arm_neon());
        assert_eq!(host_funcs.merges[0].is_some(), detected);
        assert_eq!(host_funcs.merges[1].is_some(), detected);
    }

    #[test]
    fn merge8_arm_neon_computes_vhadd_without_overflow() {
        let s1 = [0u8, 1, 100, 255, 42];
        let s2 = [0u8, 2, 200, 255, 99];
        let mut dst = [0xAAu8; 5];

        merge8_arm_neon(&mut dst, &s1, &s2, 4);
        assert_eq!(dst, [0, 1, 150, 255, 0xAA]);

        // Zero-length call leaves destination untouched.
        merge8_arm_neon(&mut dst, &s1, &s2, 0);
        assert_eq!(dst, [0, 1, 150, 255, 0xAA]);
    }

    #[test]
    fn merge16_arm_neon_and_dispatch_errors() {
        let mut funcs = DeinterlaceFunctions::new();
        assert!(matches!(
            funcs.merge(0, &mut [], &[], &[], 0),
            Err(VlcError::Unsupported(_))
        ));

        assert!(probe_with_neon(&mut funcs, true));

        let mut s1 = Vec::new();
        let mut s2 = Vec::new();
        for &v in &[1u16, 1000, 0xFFFF] {
            s1.extend_from_slice(&v.to_le_bytes());
        }
        for &v in &[2u16, 2000, 0xFFFF] {
            s2.extend_from_slice(&v.to_le_bytes());
        }
        // Include an extra trailing odd byte to verify even-byte clamping.
        s1.push(0x11);
        s2.push(0x22);
        let mut dst = vec![0x55u8; s1.len()];

        funcs.merge(1, &mut dst, &s1, &s2, s1.len()).unwrap();
        let got: Vec<u16> = dst[..6]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(got, vec![1, 1500, 0xFFFF]);
        assert_eq!(dst[6], 0x55);

        assert!(matches!(
            funcs.merge(2, &mut dst, &s1, &s2, 2),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
