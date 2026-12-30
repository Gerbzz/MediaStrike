//! Pure-Rust port of `videolan/vlc` `modules/isa/riscv/deinterlace.c`.
//!
//! Upstream provenance:
//! - File: `modules/isa/riscv/deinterlace.c` (with merge semantics from `modules/isa/riscv/rvv_merge.S`
//!   and `modules/video_filter/deinterlace/merge.h`)
//! - Copyright (C) 2022 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::fmt;

use crate::prelude::*;

/// Upstream VLC module description string.
pub const MODULE_DESCRIPTION: &str = "RISC-V V optimisation for deinterlacing";

/// Upstream VLC CPU-functions capability name.
pub const MODULE_CAPABILITY: &str = "deinterlace functions";

/// Upstream VLC module priority score (`set_cpu_funcs(..., 10)`).
pub const MODULE_SCORE: i32 = 10;

/// RISC-V Vector extension capability bit (`VLC_CPU_RV_V` in `include/vlc_cpu.h`).
pub const VLC_CPU_RV_V: u32 = 0x1;

/// RISC-V Bit-manipulation extension capability bit (`VLC_CPU_RV_B` in `include/vlc_cpu.h`).
pub const VLC_CPU_RV_B: u32 = 0x2;

/// Static descriptor mirroring the `vlc_module_begin()` block in `deinterlace.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
}

/// Module descriptor constant for `modules/isa/riscv/deinterlace.c`.
pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    description: MODULE_DESCRIPTION,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
};

/// RISC-V CPU capability flags relevant to `deinterlace.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct RiscvCpuCaps(pub u32);

impl RiscvCpuCaps {
    /// Constructs capability flags from a raw bitmask.
    pub const fn from_raw(flags: u32) -> Self {
        Self(flags)
    }

    /// Returns the underlying capability bitmask.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` when the RISC-V Vector extension is available (`vlc_CPU_RV_V()`).
    pub const fn has_rv_v(self) -> bool {
        (self.0 & VLC_CPU_RV_V) != 0
    }

    /// Returns `true` when the RISC-V Bit-manipulation extension is available (`vlc_CPU_RV_B()`).
    pub const fn has_rv_b(self) -> bool {
        (self.0 & VLC_CPU_RV_B) != 0
    }

    /// Detects compile-time RISC-V capabilities in safe pure Rust.
    pub const fn detect() -> Self {
        #[cfg(any(target_arch = "riscv64", target_arch = "riscv32"))]
        {
            let mut flags = 0u32;
            if cfg!(target_feature = "v") {
                flags |= VLC_CPU_RV_V;
            }
            if cfg!(target_feature = "zba") {
                flags |= VLC_CPU_RV_B;
            }
            Self(flags)
        }
        #[cfg(not(any(target_arch = "riscv64", target_arch = "riscv32")))]
        {
            Self(0)
        }
    }
}

/// Callback type matching `merge_cb` in `modules/video_filter/deinterlace/merge.h`.
///
/// Computes the element-wise rounded average `(s1 + s2 + 1) >> 1` into `dest`
/// over `len` bytes.
pub type MergeCb = fn(dest: &mut [u8], src1: &[u8], src2: &[u8], len: usize);

/// Deinterlacing optimisation callbacks (`struct deinterlace_functions`).
///
/// `merges[0]` is indexed for 8-bit elements and `merges[1]` for 16-bit elements.
#[derive(Copy, Clone, Default)]
pub struct DeinterlaceFunctions {
    pub merges: [Option<MergeCb>; 2],
}

impl fmt::Debug for DeinterlaceFunctions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeinterlaceFunctions")
            .field("merge8_set", &self.merges[0].is_some())
            .field("merge16_set", &self.merges[1].is_some())
            .finish()
    }
}

impl DeinterlaceFunctions {
    /// Creates an empty callback table with both slots unset.
    pub const fn new() -> Self {
        Self {
            merges: [None, None],
        }
    }

    /// Invokes the configured 8-bit merge callback with bounds validation.
    pub fn merge8(&self, dest: &mut [u8], src1: &[u8], src2: &[u8], len: usize) -> VlcResult<()> {
        let cb = self.merges[0]
            .ok_or_else(|| VlcError::Unsupported("8-bit merge callback is not set".into()))?;
        validate_merge_buffers(dest, src1, src2, len)?;
        cb(dest, src1, src2, len);
        Ok(())
    }

    /// Invokes the configured 16-bit merge callback with bounds validation.
    pub fn merge16(&self, dest: &mut [u8], src1: &[u8], src2: &[u8], len: usize) -> VlcResult<()> {
        let cb = self.merges[1]
            .ok_or_else(|| VlcError::Unsupported("16-bit merge callback is not set".into()))?;
        if len % 2 != 0 {
            return Err(VlcError::InvalidArg(format!(
                "16-bit merge byte length must be even, got {len}"
            )));
        }
        validate_merge_buffers(dest, src1, src2, len)?;
        cb(dest, src1, src2, len);
        Ok(())
    }
}

fn validate_merge_buffers(dest: &[u8], src1: &[u8], src2: &[u8], len: usize) -> VlcResult<()> {
    if len == 0 {
        return Err(VlcError::InvalidArg(
            "merge byte length must be greater than zero".into(),
        ));
    }
    if dest.len() < len || src1.len() < len || src2.len() < len {
        return Err(VlcError::InvalidArg(format!(
            "merge buffer too small for {len} bytes (dest={}, src1={}, src2={})",
            dest.len(),
            src1.len(),
            src2.len()
        )));
    }
    Ok(())
}

/// Pure-Rust implementation of `merge8_rvv` (`modules/isa/riscv/rvv_merge.S`).
///
/// Computes element-wise unsigned averaging with round-to-nearest-up (`vxrm = 0`):
/// `dest[i] = (src1[i] + src2[i] + 1) >> 1` for `len` bytes.
pub fn merge8_rvv(dest: &mut [u8], src1: &[u8], src2: &[u8], len: usize) {
    let count = len.min(dest.len()).min(src1.len()).min(src2.len());
    for i in 0..count {
        let sum = src1[i] as u16 + src2[i] as u16 + 1;
        dest[i] = (sum >> 1) as u8;
    }
}

/// Pure-Rust implementation of `merge16_rvv` (`modules/isa/riscv/rvv_merge.S`).
///
/// Computes element-wise 16-bit unsigned averaging with round-to-nearest-up (`vxrm = 0`):
/// `dest_u16[i] = (src1_u16[i] + src2_u16[i] + 1) >> 1` over `len / 2` 16-bit elements.
pub fn merge16_rvv(dest: &mut [u8], src1: &[u8], src2: &[u8], len: usize) {
    let byte_count = len.min(dest.len()).min(src1.len()).min(src2.len());
    let words = byte_count / 2;
    for i in 0..words {
        let off = i * 2;
        let a = u16::from_ne_bytes([src1[off], src1[off + 1]]);
        let b = u16::from_ne_bytes([src2[off], src2[off + 1]]);
        let avg = ((a as u32 + b as u32 + 1) >> 1) as u16;
        let bytes = avg.to_ne_bytes();
        dest[off] = bytes[0];
        dest[off + 1] = bytes[1];
    }
}

/// Probes CPU capabilities and installs RISC-V deinterlace merge routines (`Probe`).
pub fn probe(funcs: &mut DeinterlaceFunctions) {
    probe_with_caps(funcs, RiscvCpuCaps::detect());
}

/// Deterministic variant of [`probe`] accepting explicit [`RiscvCpuCaps`].
///
/// Mirrors `Probe(void *data)` in `modules/isa/riscv/deinterlace.c`:
/// - Installs `merge8_rvv` in `merges[0]` when `RV_V` is set.
/// - Also installs `merge16_rvv` in `merges[1]` when `RV_B` is set alongside `RV_V`.
/// - Leaves existing slots untouched when the corresponding capability is absent.
pub fn probe_with_caps(funcs: &mut DeinterlaceFunctions, caps: RiscvCpuCaps) {
    if caps.has_rv_v() {
        funcs.merges[0] = Some(merge8_rvv);

        if caps.has_rv_b() {
            funcs.merges[1] = Some(merge16_rvv);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fallback_merge16(dest: &mut [u8], src1: &[u8], src2: &[u8], len: usize) {
        merge16_rvv(dest, src1, src2, len);
    }

    #[test]
    fn module_metadata_and_probe_caps() {
        assert_eq!(MODULE_DESCRIPTOR.description, "RISC-V V optimisation for deinterlacing");
        assert_eq!(MODULE_DESCRIPTOR.capability, "deinterlace functions");
        assert_eq!(MODULE_DESCRIPTOR.score, 10);

        let mut none = DeinterlaceFunctions::new();
        probe_with_caps(&mut none, RiscvCpuCaps::from_raw(0));
        assert!(none.merges[0].is_none());
        assert!(none.merges[1].is_none());

        // RV_B alone without RV_V must not install either callback.
        probe_with_caps(&mut none, RiscvCpuCaps::from_raw(VLC_CPU_RV_B));
        assert!(none.merges[0].is_none());
        assert!(none.merges[1].is_none());

        // RV_V alone sets merges[0] and preserves existing merges[1].
        let mut rv_v_only = DeinterlaceFunctions {
            merges: [None, Some(fallback_merge16)],
        };
        probe_with_caps(&mut rv_v_only, RiscvCpuCaps::from_raw(VLC_CPU_RV_V));
        assert!(rv_v_only.merges[0].is_some());
        assert!(rv_v_only.merges[1].is_some());

        // RV_V | RV_B sets both merges[0] and merges[1].
        let mut both = DeinterlaceFunctions::new();
        probe_with_caps(
            &mut both,
            RiscvCpuCaps::from_raw(VLC_CPU_RV_V | VLC_CPU_RV_B),
        );
        assert!(both.merges[0].is_some());
        assert!(both.merges[1].is_some());
    }

    #[test]
    fn merge8_rounding_and_bounds() {
        let mut funcs = DeinterlaceFunctions::new();
        probe_with_caps(&mut funcs, RiscvCpuCaps::from_raw(VLC_CPU_RV_V));

        let s1 = [0u8, 1, 254, 255, 10];
        let s2 = [0u8, 2, 255, 255, 21];
        let mut dst = [0xAAu8; 5];

        funcs.merge8(&mut dst, &s1, &s2, 4).expect("merge8 succeeds");
        // (0+0+1)>>1=0, (1+2+1)>>1=2, (254+255+1)>>1=255, (255+255+1)>>1=255
        assert_eq!(dst, [0, 2, 255, 255, 0xAA]);
    }

    #[test]
    fn merge16_rounding_and_validation() {
        let mut funcs = DeinterlaceFunctions::new();
        probe_with_caps(
            &mut funcs,
            RiscvCpuCaps::from_raw(VLC_CPU_RV_V | VLC_CPU_RV_B),
        );

        let a_vals: [u16; 3] = [0, 1, u16::MAX];
        let b_vals: [u16; 3] = [1, 2, u16::MAX];
        let mut s1 = Vec::with_capacity(6);
        let mut s2 = Vec::with_capacity(6);
        for (&a, &b) in a_vals.iter().zip(b_vals.iter()) {
            s1.extend_from_slice(&a.to_ne_bytes());
            s2.extend_from_slice(&b.to_ne_bytes());
        }
        let mut dst = [0u8; 6];

        funcs.merge16(&mut dst, &s1, &s2, 6).expect("merge16 succeeds");
        let out: Vec<u16> = dst
            .chunks_exact(2)
            .map(|c| u16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(out, vec![1, 2, u16::MAX]);

        assert!(matches!(
            funcs.merge16(&mut dst, &s1, &s2, 3),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            funcs.merge8(&mut dst, &s1, &s2, 0),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn unset_callbacks_and_caps_helpers() {
        let mut funcs = DeinterlaceFunctions::new();
        let mut dst = [0u8; 4];
        let src = [1u8; 4];

        assert!(matches!(
            funcs.merge8(&mut dst, &src, &src, 4),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            funcs.merge16(&mut dst, &src, &src, 4),
            Err(VlcError::Unsupported(_))
        ));

        let caps = RiscvCpuCaps::from_raw(VLC_CPU_RV_V | VLC_CPU_RV_B);
        assert_eq!(caps.bits(), 0x3);
        assert!(caps.has_rv_v());
        assert!(caps.has_rv_b());

        probe(&mut funcs);
        let dbg_str = format!("{funcs:?}");
        assert!(dbg_str.contains("DeinterlaceFunctions"));
    }
}
