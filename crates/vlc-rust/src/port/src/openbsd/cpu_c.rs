//! Pure-Rust port of `videolan/vlc` `src/openbsd/cpu.c` (with capability
//! flag definitions from `include/vlc_cpu.h` and OpenBSD `<sys/auxv.h>` /
//! `<machine/elf.h>`).
//!
//! Upstream provenance:
//! - File: `src/openbsd/cpu.c`
//! - Copyright (C) 2012 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Implements OpenBSD `elf_aux_info(AT_HWCAP, ...)` CPU capability decoding and
//! `vlc_CPU_raw()` across AArch64, 32-bit ARM, 32/64-bit PowerPC, and RISC-V.

use crate::prelude::{VlcError, VlcResult};

// -----------------------------------------------------------------------------
// OpenBSD ELF auxiliary vector constants (`<sys/exec_elf.h>` / `<sys/auxv.h>`)
// -----------------------------------------------------------------------------

/// Auxiliary vector terminator entry (`AT_NULL`).
pub const AT_NULL: u32 = 0;
/// Auxiliary vector key for hardware capability flags (`AT_HWCAP`).
pub const AT_HWCAP: u32 = 25;
/// Auxiliary vector key for secondary hardware capability flags (`AT_HWCAP2`).
pub const AT_HWCAP2: u32 = 26;

// -----------------------------------------------------------------------------
// OpenBSD per-architecture HWCAP bitmasks (`<machine/elf.h>`)
// -----------------------------------------------------------------------------

/// AArch64: floating-point unit (`HWCAP_FP`, statically assumed in `openbsd/cpu.c`).
pub const HWCAP_FP: u64 = 1 << 0;
/// AArch64: Advanced SIMD / NEON (`HWCAP_ASIMD`).
pub const HWCAP_ASIMD: u64 = 1 << 1;
/// AArch64: Scalable Vector Extension (`HWCAP_SVE`).
pub const HWCAP_SVE: u64 = 1 << 22;

/// 32-bit ARM: VFP floating-point (`HWCAP_VFP`).
pub const HWCAP_VFP: u64 = 1 << 6;
/// 32-bit ARM: ThumbEE (`HWCAP_THUMBEE`).
pub const HWCAP_THUMBEE: u64 = 1 << 11;
/// 32-bit ARM: NEON Advanced SIMD (`HWCAP_NEON`).
pub const HWCAP_NEON: u64 = 1 << 12;
/// 32-bit ARM: Thread-local storage register (`HWCAP_TLS`).
pub const HWCAP_TLS: u64 = 1 << 15;

/// PowerPC (32-bit and 64-bit): AltiVec / VMX (`PPC_FEATURE_HAS_ALTIVEC`).
pub const PPC_FEATURE_HAS_ALTIVEC: u64 = 0x1000_0000;

/// Computes an OpenBSD RISC-V `AT_HWCAP` extension bit from an uppercase ISA letter.
///
/// Mirrors `#define HWCAP_RV(letter) (1LU << ((letter) - 'A'))` in `src/openbsd/cpu.c`.
pub const fn hwcap_rv(letter: u8) -> u64 {
    if letter >= b'A' && letter <= b'Z' {
        1u64 << (letter - b'A')
    } else {
        0
    }
}

/// Checked variant of [`hwcap_rv`] validating that `letter` is an ASCII uppercase
/// ISA extension letter (`'A'..='Z'`).
pub fn hwcap_rv_checked(letter: char) -> VlcResult<u64> {
    if letter.is_ascii_uppercase() {
        Ok(hwcap_rv(letter as u8))
    } else {
        Err(VlcError::InvalidArg(format!(
            "invalid RISC-V extension letter '{letter}': expected A..=Z"
        )))
    }
}

/// RISC-V: Bit-manipulation extension (`HWCAP_RV('B')`).
pub const HWCAP_RV_B: u64 = hwcap_rv(b'B');
/// RISC-V: Vector extension (`HWCAP_RV('V')`).
pub const HWCAP_RV_V: u64 = hwcap_rv(b'V');

// -----------------------------------------------------------------------------
// VLC CPU capability bitmasks (`include/vlc_cpu.h`)
// -----------------------------------------------------------------------------

/// AArch64 NEON capability bit (`VLC_CPU_ARM_NEON` on `__aarch64__`).
pub const VLC_CPU_ARM64_NEON: u32 = 0x1;
/// AArch64 SVE capability bit (`VLC_CPU_ARM_SVE` on `__aarch64__`).
pub const VLC_CPU_ARM_SVE: u32 = 0x2;

/// 32-bit ARM NEON capability bit (`VLC_CPU_ARM_NEON` on `__arm__`).
pub const VLC_CPU_ARM32_NEON: u32 = 2;
/// 32-bit ARMv6 SIMD capability bit (`VLC_CPU_ARMv6` on `__arm__`).
#[allow(non_upper_case_globals)]
pub const VLC_CPU_ARMv6: u32 = 4;

/// Target-matching alias for `VLC_CPU_ARM_NEON` from `include/vlc_cpu.h`.
#[cfg(target_arch = "arm")]
pub const VLC_CPU_ARM_NEON: u32 = VLC_CPU_ARM32_NEON;
/// Target-matching alias for `VLC_CPU_ARM_NEON` from `include/vlc_cpu.h`.
#[cfg(not(target_arch = "arm"))]
pub const VLC_CPU_ARM_NEON: u32 = VLC_CPU_ARM64_NEON;

/// PowerPC AltiVec capability bit (`VLC_CPU_ALTIVEC` on `__powerpc__`).
pub const VLC_CPU_ALTIVEC: u32 = 2;

/// RISC-V Vector extension capability bit (`VLC_CPU_RV_V` on `__riscv`).
pub const VLC_CPU_RV_V: u32 = 0x1;
/// RISC-V Bit-manipulation extension capability bit (`VLC_CPU_RV_B` on `__riscv`).
pub const VLC_CPU_RV_B: u32 = 0x2;

// -----------------------------------------------------------------------------
// Architecture classification & pure capability decoders
// -----------------------------------------------------------------------------

/// Target architecture families handled by `src/openbsd/cpu.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OpenBsdCpuArch {
    Aarch64,
    Arm,
    PowerPc,
    RiscV,
    Other,
}

impl OpenBsdCpuArch {
    /// Returns the compile-time target architecture corresponding to the `#if`
    /// branches in `src/openbsd/cpu.c`.
    pub const fn current() -> Self {
        #[cfg(target_arch = "aarch64")]
        {
            Self::Aarch64
        }
        #[cfg(target_arch = "arm")]
        {
            Self::Arm
        }
        #[cfg(any(target_arch = "powerpc", target_arch = "powerpc64"))]
        {
            Self::PowerPc
        }
        #[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
        {
            Self::RiscV
        }
        #[cfg(not(any(
            target_arch = "aarch64",
            target_arch = "arm",
            target_arch = "powerpc",
            target_arch = "powerpc64",
            target_arch = "riscv32",
            target_arch = "riscv64"
        )))]
        {
            Self::Other
        }
    }
}

/// Decodes OpenBSD AArch64 `AT_HWCAP` bits into VLC CPU flags (`VLC_CPU_ARM64_NEON`,
/// `VLC_CPU_ARM_SVE`).
///
/// `HWCAP_FP` (`HAVE_FPU`) is statically assumed in `src/openbsd/cpu.c`.
pub const fn decode_aarch64_hwcap(hwcap: u64) -> u32 {
    let mut flags = 0u32;
    if (hwcap & HWCAP_ASIMD) != 0 {
        flags |= VLC_CPU_ARM64_NEON;
    }
    if (hwcap & HWCAP_SVE) != 0 {
        flags |= VLC_CPU_ARM_SVE;
    }
    flags
}

/// Decodes OpenBSD 32-bit ARM `AT_HWCAP` bits into VLC CPU flags (`VLC_CPU_ARMv6`,
/// `VLC_CPU_ARM32_NEON`).
///
/// Matches `src/openbsd/cpu.c`: TLS implies ARMv6, Thumb-EE and VFP imply ARMv7
/// (which includes ARMv6 SIMD), and `HWCAP_NEON` implies Advanced SIMD.
pub const fn decode_arm_hwcap(hwcap: u64) -> u32 {
    let mut flags = 0u32;
    if (hwcap & (HWCAP_TLS | HWCAP_THUMBEE | HWCAP_VFP)) != 0 {
        flags |= VLC_CPU_ARMv6;
    }
    if (hwcap & HWCAP_NEON) != 0 {
        flags |= VLC_CPU_ARM32_NEON;
    }
    flags
}

/// Decodes OpenBSD 32-bit and 64-bit PowerPC `AT_HWCAP` bits into VLC CPU flags
/// (`VLC_CPU_ALTIVEC`).
pub const fn decode_powerpc_hwcap(hwcap: u64) -> u32 {
    let mut flags = 0u32;
    if (hwcap & PPC_FEATURE_HAS_ALTIVEC) != 0 {
        flags |= VLC_CPU_ALTIVEC;
    }
    flags
}

/// Decodes OpenBSD RISC-V `AT_HWCAP` bits into VLC CPU flags (`VLC_CPU_RV_B`,
/// `VLC_CPU_RV_V`).
pub const fn decode_riscv_hwcap(hwcap: u64) -> u32 {
    let mut flags = 0u32;
    if (hwcap & HWCAP_RV_B) != 0 {
        flags |= VLC_CPU_RV_B;
    }
    if (hwcap & HWCAP_RV_V) != 0 {
        flags |= VLC_CPU_RV_V;
    }
    flags
}

/// Dispatches `AT_HWCAP` decoding for the specified [`OpenBsdCpuArch`].
pub const fn decode_openbsd_hwcap(arch: OpenBsdCpuArch, hwcap: u64) -> u32 {
    match arch {
        OpenBsdCpuArch::Aarch64 => decode_aarch64_hwcap(hwcap),
        OpenBsdCpuArch::Arm => decode_arm_hwcap(hwcap),
        OpenBsdCpuArch::PowerPc => decode_powerpc_hwcap(hwcap),
        OpenBsdCpuArch::RiscV => decode_riscv_hwcap(hwcap),
        OpenBsdCpuArch::Other => 0,
    }
}

// -----------------------------------------------------------------------------
// Pure-Rust ELF auxiliary vector representation & safe `elf_aux_info` model
// -----------------------------------------------------------------------------

/// Single ELF auxiliary vector entry (`AuxInfo` / `Elf32_Auxinfo` / `Elf64_Auxinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ElfAuxEntry {
    pub aux_type: u32,
    pub value: u64,
}

impl ElfAuxEntry {
    /// Creates a new auxiliary vector entry.
    pub const fn new(aux_type: u32, value: u64) -> Self {
        Self { aux_type, value }
    }
}

/// Looks up `aux_type` in an ELF auxiliary vector slice, mirroring OpenBSD's
/// `elf_aux_info(aux, buf, buflen)` contract.
///
/// Stops at [`AT_NULL`] if encountered and returns `Err(VlcError::NotFound(_))`
/// when `aux_type` is absent (analogous to `ENOENT`).
pub fn elf_aux_info(entries: &[ElfAuxEntry], aux_type: u32) -> VlcResult<u64> {
    if aux_type == AT_NULL {
        return Err(VlcError::InvalidArg(
            "AT_NULL cannot be queried as an auxiliary vector value".to_string(),
        ));
    }

    for entry in entries {
        if entry.aux_type == AT_NULL {
            break;
        }
        if entry.aux_type == aux_type {
            return Ok(entry.value);
        }
    }

    Err(VlcError::NotFound(format!(
        "ELF auxiliary vector entry {aux_type} not present"
    )))
}

/// Parses raw native-endian ELF auxiliary vector bytes into [`ElfAuxEntry`] records.
///
/// `word_bytes` must be `4` (32-bit `AuxInfo`: 8 bytes/entry) or `8`
/// (64-bit `AuxInfo`: 16 bytes/entry). Parsing stops at [`AT_NULL`].
pub fn parse_elf_auxv(bytes: &[u8], word_bytes: usize) -> VlcResult<Vec<ElfAuxEntry>> {
    if word_bytes != 4 && word_bytes != 8 {
        return Err(VlcError::InvalidArg(format!(
            "unsupported ELF auxv word width: {word_bytes} bytes"
        )));
    }

    let stride = word_bytes * 2;
    let mut entries = Vec::new();
    let mut offset = 0usize;

    while offset + stride <= bytes.len() {
        let (aux_type, value) = if word_bytes == 4 {
            let t = u32::from_ne_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ]);
            let v = u32::from_ne_bytes([
                bytes[offset + 4],
                bytes[offset + 5],
                bytes[offset + 6],
                bytes[offset + 7],
            ]) as u64;
            (t, v)
        } else {
            let t = u64::from_ne_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
                bytes[offset + 4],
                bytes[offset + 5],
                bytes[offset + 6],
                bytes[offset + 7],
            ]);
            let v = u64::from_ne_bytes([
                bytes[offset + 8],
                bytes[offset + 9],
                bytes[offset + 10],
                bytes[offset + 11],
                bytes[offset + 12],
                bytes[offset + 13],
                bytes[offset + 14],
                bytes[offset + 15],
            ]);
            (u32::try_from(t).unwrap_or(u32::MAX), v)
        };

        if aux_type == AT_NULL {
            break;
        }
        entries.push(ElfAuxEntry::new(aux_type, value));
        offset += stride;
    }

    Ok(entries)
}

/// Reads `AT_HWCAP` safely on OpenBSD if an auxiliary vector file is exposed,
/// returning `0` on failure or non-OpenBSD platforms (matching
/// `unsigned long hwcap = 0; elf_aux_info(AT_HWCAP, &hwcap, sizeof(hwcap));`).
fn read_host_hwcap() -> u64 {
    #[cfg(target_os = "openbsd")]
    {
        if let Ok(bytes) = std::fs::read("/proc/curproc/auxv") {
            let word_bytes = std::mem::size_of::<usize>();
            if let Ok(entries) = parse_elf_auxv(&bytes, word_bytes) {
                return elf_aux_info(&entries, AT_HWCAP).unwrap_or(0);
            }
        }
        0
    }
    #[cfg(not(target_os = "openbsd"))]
    {
        0
    }
}

/// Computes raw VLC CPU capability flags from an explicit [`OpenBsdCpuArch`] and
/// auxiliary vector entries.
///
/// Mirrors `vlc_CPU_raw()` in `src/openbsd/cpu.c` deterministically without global
/// host state.
#[allow(non_snake_case)]
pub fn vlc_CPU_raw_for(arch: OpenBsdCpuArch, entries: &[ElfAuxEntry]) -> u32 {
    let hwcap = elf_aux_info(entries, AT_HWCAP).unwrap_or(0);
    decode_openbsd_hwcap(arch, hwcap)
}

/// Detects raw OpenBSD CPU capability flags for the current host (`vlc_CPU_raw`).
///
/// Ports `unsigned vlc_CPU_raw(void)` from `src/openbsd/cpu.c` in safe pure Rust.
/// Note that in safe pure Rust without libc FFI (or on non-OpenBSD hosts),
/// `hwcap` defaults to `0` and `0` is returned safely without FFI or `unsafe`.
#[allow(non_snake_case)]
pub fn vlc_CPU_raw() -> u32 {
    let arch = OpenBsdCpuArch::current();
    if arch == OpenBsdCpuArch::Other {
        return 0;
    }
    let hwcap = read_host_hwcap();
    decode_openbsd_hwcap(arch, hwcap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aarch64_and_arm_hwcap_decoding_matches_upstream() {
        assert_eq!(decode_aarch64_hwcap(0), 0);
        assert_eq!(decode_aarch64_hwcap(HWCAP_FP), 0);
        assert_eq!(decode_aarch64_hwcap(HWCAP_ASIMD), VLC_CPU_ARM64_NEON);
        assert_eq!(decode_aarch64_hwcap(HWCAP_SVE), VLC_CPU_ARM_SVE);
        assert_eq!(
            decode_aarch64_hwcap(HWCAP_FP | HWCAP_ASIMD | HWCAP_SVE),
            VLC_CPU_ARM64_NEON | VLC_CPU_ARM_SVE
        );

        assert_eq!(decode_arm_hwcap(0), 0);
        assert_eq!(decode_arm_hwcap(HWCAP_TLS), VLC_CPU_ARMv6);
        assert_eq!(decode_arm_hwcap(HWCAP_THUMBEE), VLC_CPU_ARMv6);
        assert_eq!(decode_arm_hwcap(HWCAP_VFP), VLC_CPU_ARMv6);
        assert_eq!(
            decode_arm_hwcap(HWCAP_VFP | HWCAP_NEON),
            VLC_CPU_ARMv6 | VLC_CPU_ARM32_NEON
        );
    }

    #[test]
    fn powerpc_and_riscv_hwcap_decoding_matches_upstream() {
        assert_eq!(decode_powerpc_hwcap(0), 0);
        assert_eq!(
            decode_powerpc_hwcap(PPC_FEATURE_HAS_ALTIVEC),
            VLC_CPU_ALTIVEC
        );

        assert_eq!(hwcap_rv(b'A'), 1);
        assert_eq!(hwcap_rv(b'B'), 2);
        assert_eq!(hwcap_rv(b'V'), 1u64 << 21);
        assert_eq!(hwcap_rv(b'a'), 0);
        assert!(matches!(
            hwcap_rv_checked('a'),
            Err(VlcError::InvalidArg(_))
        ));

        assert_eq!(decode_riscv_hwcap(0), 0);
        assert_eq!(decode_riscv_hwcap(HWCAP_RV_B), VLC_CPU_RV_B);
        assert_eq!(decode_riscv_hwcap(HWCAP_RV_V), VLC_CPU_RV_V);
        assert_eq!(
            decode_riscv_hwcap(HWCAP_RV_B | HWCAP_RV_V),
            VLC_CPU_RV_B | VLC_CPU_RV_V
        );
    }

    #[test]
    fn elf_auxv_parsing_and_lookup() {
        let mut raw64 = Vec::new();
        raw64.extend_from_slice(&(AT_HWCAP2 as u64).to_ne_bytes());
        raw64.extend_from_slice(&0xDEAD_BEEFu64.to_ne_bytes());
        raw64.extend_from_slice(&(AT_HWCAP as u64).to_ne_bytes());
        raw64.extend_from_slice(&(HWCAP_ASIMD | HWCAP_SVE).to_ne_bytes());
        raw64.extend_from_slice(&(AT_NULL as u64).to_ne_bytes());
        raw64.extend_from_slice(&0u64.to_ne_bytes());
        // Trailing entry after AT_NULL must be ignored.
        raw64.extend_from_slice(&(AT_HWCAP as u64).to_ne_bytes());
        raw64.extend_from_slice(&0u64.to_ne_bytes());

        let parsed64 = parse_elf_auxv(&raw64, 8).expect("valid 64-bit auxv");
        assert_eq!(parsed64.len(), 2);
        assert_eq!(
            elf_aux_info(&parsed64, AT_HWCAP),
            Ok(HWCAP_ASIMD | HWCAP_SVE)
        );
        assert!(matches!(
            elf_aux_info(&parsed64, 999),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(
            elf_aux_info(&parsed64, AT_NULL),
            Err(VlcError::InvalidArg(_))
        ));

        let mut raw32 = Vec::new();
        raw32.extend_from_slice(&AT_HWCAP.to_ne_bytes());
        raw32.extend_from_slice(&(PPC_FEATURE_HAS_ALTIVEC as u32).to_ne_bytes());
        raw32.extend_from_slice(&AT_NULL.to_ne_bytes());
        raw32.extend_from_slice(&0u32.to_ne_bytes());

        let parsed32 = parse_elf_auxv(&raw32, 4).expect("valid 32-bit auxv");
        assert_eq!(
            vlc_CPU_raw_for(OpenBsdCpuArch::PowerPc, &parsed32),
            VLC_CPU_ALTIVEC
        );
        assert!(matches!(
            parse_elf_auxv(&raw32, 2),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn vlc_cpu_raw_for_dispatches_all_architectures_and_host_is_deterministic() {
        let aarch64_aux = [ElfAuxEntry::new(AT_HWCAP, HWCAP_ASIMD)];
        assert_eq!(
            vlc_CPU_raw_for(OpenBsdCpuArch::Aarch64, &aarch64_aux),
            VLC_CPU_ARM64_NEON
        );
        assert_eq!(
            vlc_CPU_raw_for(OpenBsdCpuArch::Other, &aarch64_aux),
            0
        );
        assert_eq!(
            vlc_CPU_raw_for(OpenBsdCpuArch::Arm, &[]),
            0
        );

        let host_first = vlc_CPU_raw();
        let host_second = vlc_CPU_raw();
        assert_eq!(host_first, host_second);
    }
}
