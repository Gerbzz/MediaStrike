//! Pure-Rust port of `videolan/vlc` `src/misc/cpu.c` (with capability constants
//! and helpers from `include/vlc_cpu.h`).
//!
//! Upstream provenance:
//! - File: `src/misc/cpu.c` (and `include/vlc_cpu.h`)
//! - Copyright (C) 1998-2009 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Provides runtime CPU capability detection, atomic capability caching and masking
//! (`vlc_CPU_raw`, `vlc_CPU`, `vlc_CPU_set`), human-readable capability formatting
//! (`vlc_CPU_dump`), and priority-ordered DSP dispatch table initialization
//! (`vlc_CPU_functions_init`, `vlc_CPU_functions_init_once`).

use std::sync::Once;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::prelude::{VlcError, VlcResult};

/// Sentinel value indicating `cpu_flags` has not been initialized yet (`-1U` in C).
pub const CPU_FLAGS_UNINITIALIZED: u32 = u32::MAX;

/// Whether single-precision floating-point operations are considered fast (`HAVE_FPU`).
pub const HAVE_FPU: bool = true;

// -----------------------------------------------------------------------------
// Architecture-specific CPU capability bitmasks (from `include/vlc_cpu.h`)
// -----------------------------------------------------------------------------

// x86 / x86_64
pub const VLC_CPU_SSE2: u32 = 0x0000_0080;
pub const VLC_CPU_SSE3: u32 = 0x0000_0100;
pub const VLC_CPU_SSSE3: u32 = 0x0000_0200;
pub const VLC_CPU_SSE4_1: u32 = 0x0000_0400;
pub const VLC_CPU_AVX: u32 = 0x0000_2000;
pub const VLC_CPU_AVX2: u32 = 0x0000_4000;

// PowerPC
pub const VLC_CPU_ALTIVEC: u32 = 2;

// 32-bit ARM
pub const VLC_CPU_ARM32_NEON: u32 = 2;
pub const VLC_CPU_ARMv6: u32 = 4;

// AArch64
pub const VLC_CPU_ARM64_NEON: u32 = 0x1;
pub const VLC_CPU_ARM_SVE: u32 = 0x2;

#[cfg(target_arch = "aarch64")]
pub const VLC_CPU_ARM_NEON: u32 = VLC_CPU_ARM64_NEON;
#[cfg(target_arch = "arm")]
pub const VLC_CPU_ARM_NEON: u32 = VLC_CPU_ARM32_NEON;
#[cfg(not(any(target_arch = "aarch64", target_arch = "arm")))]
pub const VLC_CPU_ARM_NEON: u32 = VLC_CPU_ARM64_NEON;

// RISC-V
pub const VLC_CPU_RV_V: u32 = 0x1;
pub const VLC_CPU_RV_B: u32 = 0x2;

// CPUID leaf 0x0000_0001 feature register bitmasks used by `src/misc/cpu.c`
pub const CPUID_EDX_SSE2: u32 = 0x0400_0000;
pub const CPUID_ECX_SSE3: u32 = 0x0000_0001;
pub const CPUID_ECX_SSSE3: u32 = 0x0000_0200;
pub const CPUID_ECX_SSE4_1: u32 = 0x0008_0000;

/// Target CPU architecture family for capability formatting and detection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CpuArch {
    X86,
    PowerPc,
    Arm,
    Aarch64,
    RiscV,
    Other,
}

impl CpuArch {
    /// Returns the compile-time target architecture family.
    pub const fn current() -> Self {
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        {
            Self::X86
        }
        #[cfg(any(target_arch = "powerpc", target_arch = "powerpc64"))]
        {
            Self::PowerPc
        }
        #[cfg(target_arch = "arm")]
        {
            Self::Arm
        }
        #[cfg(target_arch = "aarch64")]
        {
            Self::Aarch64
        }
        #[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
        {
            Self::RiscV
        }
        #[cfg(not(any(
            target_arch = "x86",
            target_arch = "x86_64",
            target_arch = "powerpc",
            target_arch = "powerpc64",
            target_arch = "arm",
            target_arch = "aarch64",
            target_arch = "riscv32",
            target_arch = "riscv64"
        )))]
        {
            Self::Other
        }
    }
}

/// Decodes x86 CPUID leaf `0x0000_0001` (`ECX`, `EDX`) into VLC CPU capability flags,
/// matching the bit checks in `src/misc/cpu.c`.
pub const fn x86_capabilities_from_cpuid(ecx: u32, edx: u32) -> u32 {
    let mut capabilities = 0u32;
    if (edx & CPUID_EDX_SSE2) != 0 {
        capabilities |= VLC_CPU_SSE2;
    }
    if (ecx & CPUID_ECX_SSE3) != 0 {
        capabilities |= VLC_CPU_SSE3;
    }
    if (ecx & CPUID_ECX_SSSE3) != 0 {
        capabilities |= VLC_CPU_SSSE3;
    }
    if (ecx & CPUID_ECX_SSE4_1) != 0 {
        capabilities |= VLC_CPU_SSE4_1;
    }
    capabilities
}

/// Determines the raw CPU capabilities without reading or updating the global cache.
///
/// Mirrors `vlc_CPU_raw()` from `src/misc/cpu.c` using safe Rust runtime detection.
pub fn vlc_CPU_raw() -> u32 {
    #[allow(unused_mut)]
    let mut capabilities = 0u32;

    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        if std::is_x86_feature_detected!("sse2") {
            capabilities |= VLC_CPU_SSE2;
        }
        if std::is_x86_feature_detected!("sse3") {
            capabilities |= VLC_CPU_SSE3;
        }
        if std::is_x86_feature_detected!("ssse3") {
            capabilities |= VLC_CPU_SSSE3;
        }
        if std::is_x86_feature_detected!("sse4.1") {
            capabilities |= VLC_CPU_SSE4_1;
        }
        if std::is_x86_feature_detected!("avx") {
            capabilities |= VLC_CPU_AVX;
        }
        if std::is_x86_feature_detected!("avx2") {
            capabilities |= VLC_CPU_AVX2;
        }
    }

    capabilities
}

/// Atomic cache holding lazily detected and optionally masked CPU capability flags.
///
/// Encapsulates the `static atomic_uint cpu_flags = -1U` state machine from `src/misc/cpu.c`.
#[derive(Debug)]
pub struct CpuCapabilitiesCache {
    flags: AtomicU32,
}

impl Default for CpuCapabilitiesCache {
    fn default() -> Self {
        Self::new()
    }
}

impl CpuCapabilitiesCache {
    /// Creates an uninitialized CPU capability cache (`CPU_FLAGS_UNINITIALIZED`).
    pub const fn new() -> Self {
        Self {
            flags: AtomicU32::new(CPU_FLAGS_UNINITIALIZED),
        }
    }

    /// Returns cached CPU capabilities, invoking `raw_fn` on first access.
    pub fn get_or_init<F: FnOnce() -> u32>(&self, raw_fn: F) -> u32 {
        let mut flags = self.flags.load(Ordering::Relaxed);
        if flags == CPU_FLAGS_UNINITIALIZED {
            flags = raw_fn();
            self.flags.store(flags, Ordering::Relaxed);
        }
        flags
    }

    /// Masks cached capabilities with `raw_fn() & mask`.
    ///
    /// Bits cannot be added, only cleared: masking never reports a capability that
    /// hardware does not actually support.
    pub fn set_masked<F: FnOnce() -> u32>(&self, raw_fn: F, mask: u32) {
        let masked = raw_fn() & mask;
        self.flags.store(masked, Ordering::Relaxed);
    }

    /// Resets the cache back to `CPU_FLAGS_UNINITIALIZED`.
    pub fn reset(&self) {
        self.flags.store(CPU_FLAGS_UNINITIALIZED, Ordering::Relaxed);
    }

    /// Returns the raw atomic value currently stored (may be `CPU_FLAGS_UNINITIALIZED`).
    pub fn load_raw(&self) -> u32 {
        self.flags.load(Ordering::Relaxed)
    }
}

static CPU_FLAGS: CpuCapabilitiesCache = CpuCapabilitiesCache::new();

/// Retrieves cached CPU capability flags, detecting them on first call.
///
/// Mirrors `vlc_CPU()` from `src/misc/cpu.c`.
pub fn vlc_CPU() -> u32 {
    CPU_FLAGS.get_or_init(vlc_CPU_raw)
}

/// Masks CPU capability flags to `vlc_CPU_raw() & mask`.
///
/// Intended for testing (e.g. exercising fallback code paths). Bits cannot be added,
/// only cleared. Must be called before concurrent first access to `vlc_CPU()`.
///
/// Mirrors `vlc_CPU_set()` from `src/misc/cpu.c`.
pub fn vlc_CPU_set(mask: u32) {
    CPU_FLAGS.set_masked(vlc_CPU_raw, mask);
}

// -----------------------------------------------------------------------------
// Convenience capability predicates (from `include/vlc_cpu.h`)
// -----------------------------------------------------------------------------

pub fn vlc_CPU_SSE2() -> bool {
    (vlc_CPU() & VLC_CPU_SSE2) != 0
}

pub fn vlc_CPU_SSE3() -> bool {
    (vlc_CPU() & VLC_CPU_SSE3) != 0
}

pub fn vlc_CPU_SSSE3() -> bool {
    (vlc_CPU() & VLC_CPU_SSSE3) != 0
}

pub fn vlc_CPU_SSE4_1() -> bool {
    (vlc_CPU() & VLC_CPU_SSE4_1) != 0
}

pub fn vlc_CPU_AVX() -> bool {
    (vlc_CPU() & VLC_CPU_AVX) != 0
}

pub fn vlc_CPU_AVX2() -> bool {
    (vlc_CPU() & VLC_CPU_AVX2) != 0
}

pub fn vlc_CPU_ALTIVEC() -> bool {
    (vlc_CPU() & VLC_CPU_ALTIVEC) != 0
}

pub fn vlc_CPU_ARM_NEON() -> bool {
    (vlc_CPU() & VLC_CPU_ARM_NEON) != 0
}

pub fn vlc_CPU_ARM_SVE() -> bool {
    (vlc_CPU() & VLC_CPU_ARM_SVE) != 0
}

pub fn vlc_CPU_ARMv6() -> bool {
    (vlc_CPU() & VLC_CPU_ARMv6) != 0
}

pub fn vlc_CPU_RV_V() -> bool {
    (vlc_CPU() & VLC_CPU_RV_V) != 0
}

pub fn vlc_CPU_RV_B() -> bool {
    (vlc_CPU() & VLC_CPU_RV_B) != 0
}

/// Formats CPU capability flags into the space-delimited capability string produced by
/// `vlc_CPU_dump()` in `src/misc/cpu.c`.
pub fn format_cpu_capabilities_for_arch(arch: CpuArch, flags: u32, have_fpu: bool) -> String {
    let mut out = String::new();

    match arch {
        CpuArch::X86 => {
            if (flags & VLC_CPU_SSE2) != 0 {
                out.push_str("SSE2 ");
            }
            if (flags & VLC_CPU_SSE3) != 0 {
                out.push_str("SSE3 ");
            }
            if (flags & VLC_CPU_SSSE3) != 0 {
                out.push_str("SSSE3 ");
            }
            if (flags & VLC_CPU_SSE4_1) != 0 {
                out.push_str("SSE4.1 ");
            }
            if (flags & VLC_CPU_AVX) != 0 {
                out.push_str("AVX ");
            }
            if (flags & VLC_CPU_AVX2) != 0 {
                out.push_str("AVX2 ");
            }
        }
        CpuArch::PowerPc => {
            if (flags & VLC_CPU_ALTIVEC) != 0 {
                out.push_str("AltiVec");
            }
        }
        CpuArch::Arm => {
            if (flags & VLC_CPU_ARM32_NEON) != 0 {
                out.push_str("ARM_NEON ");
            }
        }
        CpuArch::Aarch64 => {
            if (flags & VLC_CPU_ARM64_NEON) != 0 {
                out.push_str("ARM_NEON ");
            }
            if (flags & VLC_CPU_ARM_SVE) != 0 {
                out.push_str("ARM_SVE ");
            }
        }
        CpuArch::RiscV => {
            if (flags & VLC_CPU_RV_B) != 0 {
                out.push_str("B ");
            }
            if (flags & VLC_CPU_RV_V) != 0 {
                out.push_str("V ");
            }
        }
        CpuArch::Other => {}
    }

    if have_fpu {
        out.push_str("FPU ");
    }

    out
}

/// Formats the current CPU capabilities string for the host architecture.
pub fn vlc_CPU_capabilities_string() -> String {
    format_cpu_capabilities_for_arch(CpuArch::current(), vlc_CPU(), HAVE_FPU)
}

/// Formats the diagnostic message logged by `vlc_CPU_dump()` in `src/misc/cpu.c`.
pub fn vlc_CPU_dump() -> String {
    format!("CPU has capabilities {}", vlc_CPU_capabilities_string())
}

/// Invokes a caller-provided debug logger with the formatted `vlc_CPU_dump()` message.
pub fn vlc_CPU_dump_with<F: FnMut(&str)>(mut log_dbg: F) {
    let msg = vlc_CPU_dump();
    log_dbg(&msg);
}

/// Descriptor for a CPU-optimized DSP initializer module.
///
/// Mirrors modules registered via `set_cpu_funcs(name, activate, priority)` in `vlc_cpu.h`
/// and discovered by `vlc_module_match` in `vlc_CPU_functions_init`.
#[derive(Copy, Clone)]
pub struct CpuModule<'a, T: ?Sized> {
    pub capability: &'a str,
    pub priority: i32,
    pub init: fn(&mut T),
}

/// Initializes a DSP function table from matching `CpuModule` entries.
///
/// Mirrors `vlc_CPU_functions_init()` in `src/misc/cpu.c`:
/// matching modules are executed in ascending priority order (the reverse of
/// `vlc_module_match`'s descending order) so higher-priority SIMD implementations
/// override lower-priority baseline ones.
///
/// Returns the number of matching initializer callbacks invoked.
pub fn vlc_CPU_functions_init<T: ?Sized>(
    capability: &str,
    modules: &[CpuModule<'_, T>],
    funcs: &mut T,
) -> VlcResult<usize> {
    if capability.is_empty() {
        return Err(VlcError::InvalidArg(
            "capability name must not be empty".to_string(),
        ));
    }

    let mut matching_indices: Vec<usize> = modules
        .iter()
        .enumerate()
        .filter_map(|(idx, m)| (m.capability == capability).then_some(idx))
        .collect();

    // Execute lowest priority first -> highest priority last so higher priorities override.
    matching_indices.sort_by_key(|&idx| modules[idx].priority);

    for &idx in &matching_indices {
        (modules[idx].init)(funcs);
    }

    Ok(matching_indices.len())
}

/// Thread-safe one-time wrapper around `vlc_CPU_functions_init`.
///
/// Mirrors `vlc_CPU_functions_init_once()` from `include/vlc_cpu.h`.
/// Returns `Ok(Some(count))` on the invocation that performed initialization, or
/// `Ok(None)` if `once` had already completed.
pub fn vlc_CPU_functions_init_once<T: ?Sized>(
    once: &Once,
    capability: &str,
    modules: &[CpuModule<'_, T>],
    funcs: &mut T,
) -> VlcResult<Option<usize>> {
    if capability.is_empty() {
        return Err(VlcError::InvalidArg(
            "capability name must not be empty".to_string(),
        ));
    }

    let mut result: Option<VlcResult<usize>> = None;
    once.call_once(|| {
        result = Some(vlc_CPU_functions_init(capability, modules, funcs));
    });

    match result {
        Some(Ok(n)) => Ok(Some(n)),
        Some(Err(e)) => Err(e),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x86_cpuid_leaf1_bit_decoding() {
        assert_eq!(x86_capabilities_from_cpuid(0, 0), 0);

        let all_leaf1 = x86_capabilities_from_cpuid(
            CPUID_ECX_SSE3 | CPUID_ECX_SSSE3 | CPUID_ECX_SSE4_1,
            CPUID_EDX_SSE2,
        );
        assert_eq!(
            all_leaf1,
            VLC_CPU_SSE2 | VLC_CPU_SSE3 | VLC_CPU_SSSE3 | VLC_CPU_SSE4_1
        );
        assert_eq!(
            x86_capabilities_from_cpuid(CPUID_ECX_SSE4_1, 0),
            VLC_CPU_SSE4_1
        );
    }

    #[test]
    fn cache_lazy_init_and_mask_never_adds_bits() {
        let cache = CpuCapabilitiesCache::new();
        assert_eq!(cache.load_raw(), CPU_FLAGS_UNINITIALIZED);

        let hw_caps = VLC_CPU_SSE2 | VLC_CPU_SSE3 | VLC_CPU_AVX;
        assert_eq!(cache.get_or_init(|| hw_caps), hw_caps);

        // Masking may clear AVX and cannot synthesize AVX2 which hardware lacks.
        cache.set_masked(|| hw_caps, VLC_CPU_SSE2 | VLC_CPU_AVX2);
        assert_eq!(cache.get_or_init(|| hw_caps), VLC_CPU_SSE2);
    }

    #[test]
    fn format_capabilities_matches_upstream_strings() {
        let x86_str = format_cpu_capabilities_for_arch(
            CpuArch::X86,
            VLC_CPU_SSE2 | VLC_CPU_SSE4_1 | VLC_CPU_AVX2,
            true,
        );
        assert_eq!(x86_str, "SSE2 SSE4.1 AVX2 FPU ");

        let ppc_str = format_cpu_capabilities_for_arch(CpuArch::PowerPc, VLC_CPU_ALTIVEC, false);
        assert_eq!(ppc_str, "AltiVec");

        let rv_str =
            format_cpu_capabilities_for_arch(CpuArch::RiscV, VLC_CPU_RV_B | VLC_CPU_RV_V, true);
        assert_eq!(rv_str, "B V FPU ");
    }

    #[test]
    fn functions_init_applies_higher_priority_override_and_once_runs_once() {
        #[derive(Default)]
        struct DspTable {
            impl_name: &'static str,
            call_count: usize,
        }

        fn init_c(t: &mut DspTable) {
            t.impl_name = "generic_c";
            t.call_count += 1;
        }
        fn init_sse2(t: &mut DspTable) {
            t.impl_name = "sse2";
            t.call_count += 1;
        }
        fn init_avx2(t: &mut DspTable) {
            t.impl_name = "avx2";
            t.call_count += 1;
        }
        fn init_other(_t: &mut DspTable) {
            panic!("non-matching capability should not run");
        }

        let modules = [
            CpuModule {
                capability: "video_dsp",
                priority: 100,
                init: init_avx2,
            },
            CpuModule {
                capability: "audio_dsp",
                priority: 200,
                init: init_other,
            },
            CpuModule {
                capability: "video_dsp",
                priority: 10,
                init: init_c,
            },
            CpuModule {
                capability: "video_dsp",
                priority: 50,
                init: init_sse2,
            },
        ];

        let once = Once::new();
        let mut table = DspTable::default();

        let first = vlc_CPU_functions_init_once(&once, "video_dsp", &modules, &mut table)
            .expect("valid capability");
        assert_eq!(first, Some(3));
        assert_eq!(table.impl_name, "avx2");
        assert_eq!(table.call_count, 3);

        let second = vlc_CPU_functions_init_once(&once, "video_dsp", &modules, &mut table)
            .expect("valid capability");
        assert_eq!(second, None);
        assert_eq!(table.call_count, 3);

        assert!(matches!(
            vlc_CPU_functions_init("", &modules, &mut table),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn global_cpu_query_is_consistent_with_dump() {
        let caps = vlc_CPU();
        assert_eq!(caps, vlc_CPU());
        let dump = vlc_CPU_dump();
        assert!(dump.starts_with("CPU has capabilities "));
        assert!(dump.ends_with("FPU "));
    }
}
