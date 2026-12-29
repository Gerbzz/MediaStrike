//! Pure-Rust port of `videolan/vlc` `src/linux/cpu.c`.
//!
//! Upstream provenance:
//! - File: `src/linux/cpu.c` (and capability constants from `include/vlc_cpu.h`)
//! - Copyright (C) 2012 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Provides Linux CPU capability detection via `/proc/self/auxv` (`AT_HWCAP`) on
//! AArch64, ARM, PowerPC, and RISC-V, and via `/proc/cpuinfo` (`flags`) intersection
//! across all logical processors on x86 / x86_64.

use crate::prelude::*;
use std::fs;
use std::path::Path;

/// Auxiliary vector entry type for end-of-vector marker (`AT_NULL`).
pub const AT_NULL: u64 = 0;
/// Auxiliary vector entry type for hardware capability flags (`AT_HWCAP`).
pub const AT_HWCAP: u64 = 16;
/// Auxiliary vector entry type for extended hardware capability flags (`AT_HWCAP2`).
pub const AT_HWCAP2: u64 = 26;

// --- AArch64 capability flags (`include/vlc_cpu.h` + Linux `<asm/hwcap.h>`) ---

/// VLC CPU flag for ARM NEON / Advanced SIMD on AArch64.
pub const VLC_CPU_AARCH64_ARM_NEON: u32 = 0x1;
/// VLC CPU flag for ARM SVE on AArch64.
pub const VLC_CPU_AARCH64_ARM_SVE: u32 = 0x2;
/// Linux `HWCAP_ASIMD` bit on AArch64 (`1 << 1`).
pub const HWCAP_AARCH64_ASIMD: u64 = 1 << 1;
/// Linux `HWCAP_SVE` bit on AArch64 (`1 << 22`).
pub const HWCAP_AARCH64_SVE: u64 = 1 << 22;

// --- 32-bit ARM capability flags (`include/vlc_cpu.h` + Linux `<asm/hwcap.h>`) ---

/// VLC CPU flag for ARM NEON on 32-bit ARM.
pub const VLC_CPU_ARM_NEON_32: u32 = 2;
/// VLC CPU flag for ARMv6 SIMD on 32-bit ARM.
pub const VLC_CPU_ARMV6: u32 = 4;
/// Linux `HWCAP_VFP` bit on 32-bit ARM (`1 << 6`).
pub const HWCAP_ARM_VFP: u64 = 1 << 6;
/// Linux `HWCAP_THUMBEE` bit on 32-bit ARM (`1 << 11`).
pub const HWCAP_ARM_THUMBEE: u64 = 1 << 11;
/// Linux `HWCAP_NEON` bit on 32-bit ARM (`1 << 12`).
pub const HWCAP_ARM_NEON: u64 = 1 << 12;
/// Linux `HWCAP_TLS` bit on 32-bit ARM (`1 << 15`).
pub const HWCAP_ARM_TLS: u64 = 1 << 15;

#[cfg(target_arch = "aarch64")]
pub const VLC_CPU_ARM_NEON: u32 = VLC_CPU_AARCH64_ARM_NEON;
#[cfg(target_arch = "aarch64")]
pub const VLC_CPU_ARM_SVE: u32 = VLC_CPU_AARCH64_ARM_SVE;

#[cfg(target_arch = "arm")]
pub const VLC_CPU_ARM_NEON: u32 = VLC_CPU_ARM_NEON_32;

// --- PowerPC capability flags (`include/vlc_cpu.h` + Linux `<asm/cputable.h>`) ---

/// VLC CPU flag for PowerPC AltiVec.
pub const VLC_CPU_ALTIVEC: u32 = 2;
/// Linux `PPC_FEATURE_HAS_ALTIVEC` bit (`0x1000_0000`).
pub const PPC_FEATURE_HAS_ALTIVEC: u64 = 0x1000_0000;

// --- RISC-V capability flags (`include/vlc_cpu.h` + `src/linux/cpu.c`) ---

/// VLC CPU flag for RISC-V Vector extension (`V`).
pub const VLC_CPU_RV_V: u32 = 0x1;
/// VLC CPU flag for RISC-V Bitmanip extension (`B`).
pub const VLC_CPU_RV_B: u32 = 0x2;

/// Computes the Linux RISC-V `AT_HWCAP` bitmask for single-letter extension `letter` (`'A'..='Z'`).
pub const fn hwcap_rv(letter: char) -> u64 {
    let code = letter as u32;
    if code >= b'A' as u32 && code <= b'Z' as u32 {
        1u64 << (code - b'A' as u32)
    } else {
        0
    }
}

// --- x86 / x86_64 capability flags (`include/vlc_cpu.h`) ---

/// VLC CPU flag for SSE2.
pub const VLC_CPU_SSE2: u32 = 0x0000_0080;
/// VLC CPU flag for SSE3 (`pni` in `/proc/cpuinfo`).
pub const VLC_CPU_SSE3: u32 = 0x0000_0100;
/// VLC CPU flag for SSSE3.
pub const VLC_CPU_SSSE3: u32 = 0x0000_0200;
/// VLC CPU flag for SSE4.1 (`sse4_1` in `/proc/cpuinfo`).
pub const VLC_CPU_SSE4_1: u32 = 0x0000_0400;
/// VLC CPU flag for AVX.
pub const VLC_CPU_AVX: u32 = 0x0000_2000;
/// VLC CPU flag for AVX2.
pub const VLC_CPU_AVX2: u32 = 0x0000_4000;

/// Maps an AArch64 `AT_HWCAP` bitmask to VLC CPU capability flags.
pub const fn detect_aarch64_hwcap(hwcap: u64) -> u32 {
    let mut flags = 0u32;
    if (hwcap & HWCAP_AARCH64_ASIMD) != 0 {
        flags |= VLC_CPU_AARCH64_ARM_NEON;
    }
    if (hwcap & HWCAP_AARCH64_SVE) != 0 {
        flags |= VLC_CPU_AARCH64_ARM_SVE;
    }
    flags
}

/// Maps a 32-bit ARM `AT_HWCAP` bitmask to VLC CPU capability flags.
pub const fn detect_arm_hwcap(hwcap: u64) -> u32 {
    let mut flags = 0u32;
    // TLS implies ARMv6; Thumb-EE and VFP imply ARMv7.
    if (hwcap & (HWCAP_ARM_TLS | HWCAP_ARM_THUMBEE | HWCAP_ARM_VFP)) != 0 {
        flags |= VLC_CPU_ARMV6;
    }
    if (hwcap & HWCAP_ARM_NEON) != 0 {
        flags |= VLC_CPU_ARM_NEON_32;
    }
    flags
}

/// Maps a PowerPC (32- or 64-bit) `AT_HWCAP` bitmask to VLC CPU capability flags.
pub const fn detect_powerpc_hwcap(hwcap: u64) -> u32 {
    let mut flags = 0u32;
    if (hwcap & PPC_FEATURE_HAS_ALTIVEC) != 0 {
        flags |= VLC_CPU_ALTIVEC;
    }
    flags
}

/// Maps a RISC-V `AT_HWCAP` bitmask to VLC CPU capability flags.
pub const fn detect_riscv_hwcap(hwcap: u64) -> u32 {
    let mut flags = 0u32;
    if (hwcap & hwcap_rv('B')) != 0 {
        flags |= VLC_CPU_RV_B;
    }
    if (hwcap & hwcap_rv('V')) != 0 {
        flags |= VLC_CPU_RV_V;
    }
    flags
}

/// Parses Linux auxiliary vector bytes (`/proc/self/auxv`) for `target_type`.
///
/// `word_size` must be `4` (32-bit `unsigned long`) or `8` (64-bit `unsigned long`),
/// encoded in native byte order.
pub fn parse_auxv_value(auxv_bytes: &[u8], word_size: usize, target_type: u64) -> Option<u64> {
    match word_size {
        4 => {
            for pair in auxv_bytes.chunks_exact(8) {
                let key = u32::from_ne_bytes([pair[0], pair[1], pair[2], pair[3]]) as u64;
                let val = u32::from_ne_bytes([pair[4], pair[5], pair[6], pair[7]]) as u64;
                if key == AT_NULL {
                    break;
                }
                if key == target_type {
                    return Some(val);
                }
            }
            None
        }
        8 => {
            for pair in auxv_bytes.chunks_exact(16) {
                let key = u64::from_ne_bytes([
                    pair[0], pair[1], pair[2], pair[3], pair[4], pair[5], pair[6], pair[7],
                ]);
                let val = u64::from_ne_bytes([
                    pair[8], pair[9], pair[10], pair[11], pair[12], pair[13], pair[14], pair[15],
                ]);
                if key == AT_NULL {
                    break;
                }
                if key == target_type {
                    return Some(val);
                }
            }
            None
        }
        _ => None,
    }
}

/// Reads an auxiliary vector entry from `/proc/self/auxv` (returning `0` if unavailable).
pub fn read_self_auxv(target_type: u64) -> u64 {
    let Ok(bytes) = fs::read("/proc/self/auxv") else {
        return 0;
    };
    parse_auxv_value(&bytes, std::mem::size_of::<usize>(), target_type).unwrap_or(0)
}

/// Parses x86 / x86_64 `/proc/cpuinfo` text and returns the intersection of
/// supported SIMD capability flags across every reported processor.
///
/// Matches the exact semantics of `vlc_CPU_raw()` in `src/linux/cpu.c`:
/// - Looks for lines starting with `"flags"`, followed by zero or more `'\t'` bytes, then `':'`.
/// - Splits space-separated capability tokens and maps `"sse2"`, `"pni"`, `"ssse3"`,
///   `"sse4_1"`, `"avx"`, and `"avx2"`.
/// - Intersects per-core capabilities across all processors.
/// - Returns `0` if no valid `flags` line was found.
pub fn parse_x86_cpuinfo(cpuinfo: &str) -> u32 {
    let mut all_caps: u32 = u32::MAX;

    for raw_line in cpuinfo.lines() {
        let line = raw_line.trim_end_matches('\r');
        let Some(rest) = line.strip_prefix("flags") else {
            continue;
        };
        let rest = rest.trim_start_matches('\t');
        let Some(after_colon) = rest.strip_prefix(':') else {
            continue;
        };

        let mut core_caps: u32 = 0;
        for cap in after_colon.split(' ') {
            match cap {
                "sse2" => core_caps |= VLC_CPU_SSE2,
                "pni" => core_caps |= VLC_CPU_SSE3,
                "ssse3" => core_caps |= VLC_CPU_SSSE3,
                "sse4_1" => core_caps |= VLC_CPU_SSE4_1,
                "avx" => core_caps |= VLC_CPU_AVX,
                "avx2" => core_caps |= VLC_CPU_AVX2,
                _ => {}
            }
        }

        // Take the intersection of capabilities of each processor.
        all_caps &= core_caps;
    }

    if all_caps == u32::MAX {
        // Error parsing cpuinfo: do not assume any capability.
        0
    } else {
        all_caps
    }
}

/// Reads and parses an x86 `/proc/cpuinfo`-formatted file at `path`.
pub fn read_x86_cpuinfo_from_path(path: &Path) -> VlcResult<u32> {
    let content = fs::read_to_string(path).map_err(|e| VlcError::Io(e.to_string()))?;
    Ok(parse_x86_cpuinfo(&content))
}

/// Computes Linux CPU capability flags for the current target architecture (`vlc_CPU_raw`).
///
/// Do not call directly in performance-sensitive paths if caching via `vlc_CPU()` is
/// expected; mirrors `unsigned vlc_CPU_raw(void)` from `src/linux/cpu.c`.
pub fn vlc_cpu_raw() -> u32 {
    #[cfg(target_arch = "aarch64")]
    {
        detect_aarch64_hwcap(read_self_auxv(AT_HWCAP))
    }
    #[cfg(target_arch = "arm")]
    {
        detect_arm_hwcap(read_self_auxv(AT_HWCAP))
    }
    #[cfg(any(target_arch = "powerpc", target_arch = "powerpc64"))]
    {
        detect_powerpc_hwcap(read_self_auxv(AT_HWCAP))
    }
    #[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
    {
        detect_riscv_hwcap(read_self_auxv(AT_HWCAP))
    }
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        read_x86_cpuinfo_from_path(Path::new("/proc/cpuinfo")).unwrap_or(0)
    }
    #[cfg(not(any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "powerpc",
        target_arch = "powerpc64",
        target_arch = "riscv32",
        target_arch = "riscv64",
        target_arch = "x86",
        target_arch = "x86_64"
    )))]
    {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x86_cpuinfo_intersects_per_core_flags_and_handles_missing_flags() {
        let multi_core = "\
processor\t: 0
vendor_id\t: GenuineIntel
flags\t\t: fpu vme sse2 pni ssse3 sse4_1 avx avx2

processor\t: 1
vendor_id\t: GenuineIntel
flags\t\t: fpu vme sse2 pni ssse3 sse4_1 avx
";
        assert_eq!(
            parse_x86_cpuinfo(multi_core),
            VLC_CPU_SSE2 | VLC_CPU_SSE3 | VLC_CPU_SSSE3 | VLC_CPU_SSE4_1 | VLC_CPU_AVX
        );

        let missing_flags = "processor\t: 0\nmodel name\t: Test CPU\n";
        assert_eq!(parse_x86_cpuinfo(missing_flags), 0);

        let invalid_separator = "flags   : sse2 avx2\n";
        assert_eq!(parse_x86_cpuinfo(invalid_separator), 0);
    }

    #[test]
    fn hwcap_detection_matches_vlc_cpu_flags_across_architectures() {
        assert_eq!(
            detect_aarch64_hwcap(HWCAP_AARCH64_ASIMD | HWCAP_AARCH64_SVE),
            VLC_CPU_AARCH64_ARM_NEON | VLC_CPU_AARCH64_ARM_SVE
        );
        assert_eq!(detect_aarch64_hwcap(0), 0);

        assert_eq!(
            detect_arm_hwcap(HWCAP_ARM_VFP | HWCAP_ARM_NEON),
            VLC_CPU_ARMV6 | VLC_CPU_ARM_NEON_32
        );
        assert_eq!(detect_arm_hwcap(HWCAP_ARM_TLS), VLC_CPU_ARMV6);

        assert_eq!(detect_powerpc_hwcap(PPC_FEATURE_HAS_ALTIVEC), VLC_CPU_ALTIVEC);
        assert_eq!(detect_powerpc_hwcap(0), 0);

        assert_eq!(
            detect_riscv_hwcap(hwcap_rv('B') | hwcap_rv('V')),
            VLC_CPU_RV_B | VLC_CPU_RV_V
        );
        assert_eq!(hwcap_rv('B'), 1 << 1);
        assert_eq!(hwcap_rv('V'), 1 << 21);
    }

    #[test]
    fn parse_auxv_value_extracts_hwcap_and_respects_at_null() {
        let mut buf64 = Vec::new();
        for (k, v) in [(3u64, 0x1000u64), (AT_HWCAP, 0x0040_0002u64), (AT_NULL, 0u64), (AT_HWCAP2, 99u64)] {
            buf64.extend_from_slice(&k.to_ne_bytes());
            buf64.extend_from_slice(&v.to_ne_bytes());
        }
        assert_eq!(parse_auxv_value(&buf64, 8, AT_HWCAP), Some(0x0040_0002));
        assert_eq!(parse_auxv_value(&buf64, 8, AT_HWCAP2), None);

        let mut buf32 = Vec::new();
        for (k, v) in [(AT_HWCAP as u32, 0x1040u32), (AT_NULL as u32, 0u32)] {
            buf32.extend_from_slice(&k.to_ne_bytes());
            buf32.extend_from_slice(&v.to_ne_bytes());
        }
        assert_eq!(parse_auxv_value(&buf32, 4, AT_HWCAP), Some(0x1040));
        assert_eq!(parse_auxv_value(&buf32, 2, AT_HWCAP), None);
    }

    #[test]
    fn read_x86_cpuinfo_missing_path_returns_io_error() {
        let err = read_x86_cpuinfo_from_path(Path::new("nonexistent_proc_cpuinfo_test_path"))
            .expect_err("missing path should return VlcError::Io");
        assert!(matches!(err, VlcError::Io(_)));
    }
}
