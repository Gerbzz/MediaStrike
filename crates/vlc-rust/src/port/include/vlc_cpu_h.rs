//! Pure-Rust port of `videolan/vlc` `include/vlc_cpu.h` — CPU capabilities & DSP dispatch.
//!
//! Copyright (C) 1998-2009 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

#![allow(non_snake_case, dead_code)]

use std::any::Any;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Once, OnceLock};

use crate::prelude::*;

/// Initialization marker stored in bit 32 of `CPU_CAPS_STATE`.
const CPU_CAPS_INIT_BIT: u64 = 1u64 << 32;

/// Global cached CPU capability bitmask (`0` = uninitialized, `CPU_CAPS_INIT_BIT | caps` = initialized).
static CPU_CAPS_STATE: AtomicU64 = AtomicU64::new(0);

/// Portable per-architecture CPU capability flag constants matching `include/vlc_cpu.h`.
pub mod arch {
    /// AArch64 (`__aarch64__`) CPU capability flags.
    pub mod aarch64 {
        pub const HAVE_FPU: bool = true;
        pub const VLC_CPU_ARM_NEON: u32 = 0x1;
        pub const VLC_CPU_ARM_SVE: u32 = 0x2;
    }

    /// 32-bit ARM (`__arm__`) CPU capability flags.
    pub mod arm {
        pub const VLC_CPU_ARMv6: u32 = 4;
        pub const VLC_CPU_ARM_NEON: u32 = 2;
    }

    /// PowerPC (`__ppc__` / `__ppc64__` / `__powerpc__`) CPU capability flags.
    pub mod ppc {
        pub const HAVE_FPU: bool = true;
        pub const VLC_CPU_ALTIVEC: u32 = 2;
    }

    /// RISC-V (`__riscv`) CPU capability flags.
    pub mod riscv {
        pub const VLC_CPU_RV_V: u32 = 0x1;
        pub const VLC_CPU_RV_B: u32 = 0x2;
    }

    /// x86 / x86_64 (`__x86_64__` / `__i386__`) CPU capability flags.
    pub mod x86 {
        pub const HAVE_FPU: bool = true;
        pub const VLC_CPU_SSE2: u32 = 0x0000_0080;
        pub const VLC_CPU_SSE3: u32 = 0x0000_0100;
        pub const VLC_CPU_SSSE3: u32 = 0x0000_0200;
        pub const VLC_CPU_SSE4_1: u32 = 0x0000_0400;
        pub const VLC_CPU_AVX: u32 = 0x0000_2000;
        pub const VLC_CPU_AVX2: u32 = 0x0000_4000;
    }
}

/// Isolated state machine mirroring `vlc_CPU()` / `vlc_CPU_set()` caching and masking semantics.
#[derive(Debug, Default)]
pub struct CpuCapsCache {
    state: AtomicU64,
}

impl CpuCapsCache {
    /// Creates an uninitialized CPU capability cache.
    pub const fn new() -> Self {
        Self {
            state: AtomicU64::new(0),
        }
    }

    /// Retrieves cached capability flags, lazily initializing from `raw_fn` on first call.
    pub fn get_with<F>(&self, raw_fn: F) -> u32
    where
        F: FnOnce() -> u32,
    {
        let current = self.state.load(Ordering::Acquire);
        if (current & CPU_CAPS_INIT_BIT) != 0 {
            return current as u32;
        }
        let raw = raw_fn();
        let encoded = CPU_CAPS_INIT_BIT | (raw as u64);
        match self.state.compare_exchange(
            0,
            encoded,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => raw,
            Err(existing) => existing as u32,
        }
    }

    /// Masks cached CPU capability flags with `raw & mask` (bits can only be cleared, never added).
    pub fn set_mask_with<F>(&self, mask: u32, raw_fn: F)
    where
        F: FnOnce() -> u32,
    {
        let masked = raw_fn() & mask;
        self.state
            .store(CPU_CAPS_INIT_BIT | (masked as u64), Ordering::Release);
    }

    /// Clears the cached value back to the uninitialized state.
    pub fn reset(&self) {
        self.state.store(0, Ordering::Release);
    }
}

/// Retrieves CPU capability flags (cached after first detection or explicit `vlc_CPU_set`).
pub fn vlc_CPU() -> u32 {
    let current = CPU_CAPS_STATE.load(Ordering::Acquire);
    if (current & CPU_CAPS_INIT_BIT) != 0 {
        return current as u32;
    }
    let raw = vlc_CPU_raw();
    let encoded = CPU_CAPS_INIT_BIT | (raw as u64);
    match CPU_CAPS_STATE.compare_exchange(0, encoded, Ordering::AcqRel, Ordering::Acquire) {
        Ok(_) => raw,
        Err(existing) => existing as u32,
    }
}

/// Masks CPU capability flags.
///
/// Overrides the cached CPU capability flags with the intersection of the
/// actually-detected CPU capabilities and `mask`. Bits cannot be added, only
/// cleared: masking never reports a capability that hardware doesn't actually have.
pub fn vlc_CPU_set(mask: u32) {
    let masked = vlc_CPU_raw() & mask;
    CPU_CAPS_STATE.store(CPU_CAPS_INIT_BIT | (masked as u64), Ordering::Release);
}

/// Computes CPU capability flags directly from hardware without caching.
///
/// Call [`vlc_CPU`] instead for cached lookups.
pub fn vlc_CPU_raw() -> u32 {
    #[cfg(target_arch = "aarch64")]
    {
        let mut caps = 0u32;
        if std::arch::is_aarch64_feature_detected!("neon") {
            caps |= arch::aarch64::VLC_CPU_ARM_NEON;
        }
        if std::arch::is_aarch64_feature_detected!("sve") {
            caps |= arch::aarch64::VLC_CPU_ARM_SVE;
        }
        caps
    }
    #[cfg(target_arch = "arm")]
    {
        let mut caps = 0u32;
        if cfg!(target_feature = "v6") {
            caps |= arch::arm::VLC_CPU_ARMv6;
        }
        if cfg!(target_feature = "neon") {
            caps |= arch::arm::VLC_CPU_ARM_NEON;
        }
        caps
    }
    #[cfg(any(target_arch = "powerpc", target_arch = "powerpc64"))]
    {
        let mut caps = 0u32;
        if cfg!(target_feature = "altivec") {
            caps |= arch::ppc::VLC_CPU_ALTIVEC;
        }
        caps
    }
    #[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
    {
        let mut caps = 0u32;
        if cfg!(target_feature = "v") {
            caps |= arch::riscv::VLC_CPU_RV_V;
        }
        if cfg!(target_feature = "b") {
            caps |= arch::riscv::VLC_CPU_RV_B;
        }
        caps
    }
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        let mut caps = 0u32;
        if std::arch::is_x86_feature_detected!("sse2") {
            caps |= arch::x86::VLC_CPU_SSE2;
        }
        if std::arch::is_x86_feature_detected!("sse3") {
            caps |= arch::x86::VLC_CPU_SSE3;
        }
        if std::arch::is_x86_feature_detected!("ssse3") {
            caps |= arch::x86::VLC_CPU_SSSE3;
        }
        if std::arch::is_x86_feature_detected!("sse4.1") {
            caps |= arch::x86::VLC_CPU_SSE4_1;
        }
        if std::arch::is_x86_feature_detected!("avx") {
            caps |= arch::x86::VLC_CPU_AVX;
        }
        if std::arch::is_x86_feature_detected!("avx2") {
            caps |= arch::x86::VLC_CPU_AVX2;
        }
        caps
    }
    #[cfg(not(any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "powerpc",
        target_arch = "powerpc64",
        target_arch = "riscv32",
        target_arch = "riscv64",
        target_arch = "x86",
        target_arch = "x86_64",
    )))]
    {
        0
    }
}

// --- Architecture-specific constants & feature predicates ---

#[cfg(target_arch = "aarch64")]
pub const HAVE_FPU: bool = arch::aarch64::HAVE_FPU;
#[cfg(target_arch = "aarch64")]
pub const VLC_CPU_ARM_NEON: u32 = arch::aarch64::VLC_CPU_ARM_NEON;
#[cfg(target_arch = "aarch64")]
pub const VLC_CPU_ARM_SVE: u32 = arch::aarch64::VLC_CPU_ARM_SVE;

#[cfg(target_arch = "aarch64")]
#[inline]
pub fn vlc_CPU_ARM_NEON() -> bool {
    (vlc_CPU() & VLC_CPU_ARM_NEON) != 0
}

#[cfg(target_arch = "aarch64")]
#[inline]
pub fn vlc_CPU_ARM_SVE() -> bool {
    (vlc_CPU() & VLC_CPU_ARM_SVE) != 0
}

#[cfg(target_arch = "arm")]
pub const HAVE_FPU: bool = cfg!(target_feature = "vfp2");
#[cfg(target_arch = "arm")]
pub const VLC_CPU_ARMv6: u32 = arch::arm::VLC_CPU_ARMv6;
#[cfg(target_arch = "arm")]
pub const VLC_CPU_ARM_NEON: u32 = arch::arm::VLC_CPU_ARM_NEON;
#[cfg(target_arch = "arm")]
pub const VLC_CPU_ARM_ARCH: u32 = if cfg!(target_feature = "v7") {
    7
} else if cfg!(any(target_feature = "v6", target_feature = "v6t2")) {
    6
} else {
    4
};

#[cfg(target_arch = "arm")]
#[inline]
pub fn vlc_CPU_ARMv6() -> bool {
    (vlc_CPU() & VLC_CPU_ARMv6) != 0
}

#[cfg(target_arch = "arm")]
#[inline]
pub fn vlc_CPU_ARM_NEON() -> bool {
    (vlc_CPU() & VLC_CPU_ARM_NEON) != 0
}

#[cfg(any(target_arch = "loongarch32", target_arch = "loongarch64"))]
pub const HAVE_FPU: bool = true;

#[cfg(any(target_arch = "mips", target_arch = "mips64"))]
pub const HAVE_FPU: bool = !cfg!(target_feature = "soft-float");

#[cfg(any(target_arch = "powerpc", target_arch = "powerpc64"))]
pub const HAVE_FPU: bool = arch::ppc::HAVE_FPU;
#[cfg(any(target_arch = "powerpc", target_arch = "powerpc64"))]
pub const VLC_CPU_ALTIVEC: u32 = arch::ppc::VLC_CPU_ALTIVEC;

#[cfg(any(target_arch = "powerpc", target_arch = "powerpc64"))]
#[inline]
pub fn vlc_CPU_ALTIVEC() -> bool {
    (vlc_CPU() & VLC_CPU_ALTIVEC) != 0
}

#[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
pub const HAVE_FPU: bool = cfg!(target_feature = "f");
#[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
pub const VLC_CPU_RV_V: u32 = arch::riscv::VLC_CPU_RV_V;
#[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
pub const VLC_CPU_RV_B: u32 = arch::riscv::VLC_CPU_RV_B;

#[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
#[inline]
pub fn vlc_CPU_RV_V() -> bool {
    (vlc_CPU() & VLC_CPU_RV_V) != 0
}

#[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
#[inline]
pub fn vlc_CPU_RV_B() -> bool {
    (vlc_CPU() & VLC_CPU_RV_B) != 0
}

#[cfg(any(target_arch = "sparc", target_arch = "sparc64"))]
pub const HAVE_FPU: bool = true;

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub const HAVE_FPU: bool = arch::x86::HAVE_FPU;
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub const VLC_CPU_SSE2: u32 = arch::x86::VLC_CPU_SSE2;
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub const VLC_CPU_SSE3: u32 = arch::x86::VLC_CPU_SSE3;
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub const VLC_CPU_SSSE3: u32 = arch::x86::VLC_CPU_SSSE3;
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub const VLC_CPU_SSE4_1: u32 = arch::x86::VLC_CPU_SSE4_1;
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub const VLC_CPU_AVX: u32 = arch::x86::VLC_CPU_AVX;
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub const VLC_CPU_AVX2: u32 = arch::x86::VLC_CPU_AVX2;

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
pub fn vlc_CPU_SSE2() -> bool {
    (vlc_CPU() & VLC_CPU_SSE2) != 0
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
pub fn vlc_CPU_SSE3() -> bool {
    (vlc_CPU() & VLC_CPU_SSE3) != 0
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
pub fn vlc_CPU_SSSE3() -> bool {
    (vlc_CPU() & VLC_CPU_SSSE3) != 0
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
pub fn vlc_CPU_SSE4_1() -> bool {
    (vlc_CPU() & VLC_CPU_SSE4_1) != 0
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
pub fn vlc_CPU_AVX() -> bool {
    (vlc_CPU() & VLC_CPU_AVX) != 0
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
pub fn vlc_CPU_AVX2() -> bool {
    (vlc_CPU() & VLC_CPU_AVX2) != 0
}

#[cfg(not(any(
    target_arch = "aarch64",
    target_arch = "arm",
    target_arch = "loongarch32",
    target_arch = "loongarch64",
    target_arch = "mips",
    target_arch = "mips64",
    target_arch = "powerpc",
    target_arch = "powerpc64",
    target_arch = "riscv32",
    target_arch = "riscv64",
    target_arch = "sparc",
    target_arch = "sparc64",
    target_arch = "x86",
    target_arch = "x86_64",
)))]
/// Are single-precision floating-point operations fast on this architecture?
pub const HAVE_FPU: bool = true;

// --- DSP function initialization & module capability registration ---

/// Type-erased callback used to initialize a concrete DSP function table.
type CpuFuncActivator = Arc<dyn Fn(&mut dyn Any) -> bool + Send + Sync>;

#[derive(Clone)]
struct CpuFuncEntry {
    name: String,
    priority: i32,
    required_caps: u32,
    activate: CpuFuncActivator,
}

/// Registry of CPU-accelerated DSP function initializers keyed by capability name and priority.
#[derive(Default)]
pub struct CpuFuncRegistry {
    entries: Vec<CpuFuncEntry>,
}

impl CpuFuncRegistry {
    /// Creates an empty DSP function initializer registry.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Registers a typed DSP function initializer for `capability` at `priority`.
    pub fn register<T: 'static>(
        &mut self,
        capability: &str,
        priority: i32,
        required_caps: u32,
        activate: fn(&mut T),
    ) -> VlcResult<()> {
        if capability.is_empty() {
            return Err(VlcError::InvalidArg(
                "DSP capability name cannot be empty".to_string(),
            ));
        }
        let wrapped: CpuFuncActivator = Arc::new(move |any: &mut dyn Any| {
            if let Some(typed) = any.downcast_mut::<T>() {
                activate(typed);
                true
            } else {
                false
            }
        });
        self.entries.push(CpuFuncEntry {
            name: capability.to_string(),
            priority,
            required_caps,
            activate: wrapped,
        });
        Ok(())
    }

    /// Initializes `funcs` using the highest-priority matching entry whose `required_caps`
    /// are all present in `active_caps`.
    pub fn init_with_caps(
        &self,
        name: &str,
        funcs: &mut dyn Any,
        active_caps: u32,
    ) -> VlcResult<()> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "DSP capability name cannot be empty".to_string(),
            ));
        }
        let mut candidates: Vec<&CpuFuncEntry> = self
            .entries
            .iter()
            .filter(|e| e.name == name && (active_caps & e.required_caps) == e.required_caps)
            .collect();
        // Higher priority wins; stable sort preserves registration order on ties.
        candidates.sort_by(|a, b| b.priority.cmp(&a.priority));

        for entry in candidates {
            if (entry.activate)(funcs) {
                return Ok(());
            }
        }
        Err(VlcError::NotFound(format!(
            "no compatible DSP initializer for capability '{name}'"
        )))
    }
}

static GLOBAL_CPU_FUNC_REGISTRY: OnceLock<Mutex<CpuFuncRegistry>> = OnceLock::new();

fn global_registry() -> &'static Mutex<CpuFuncRegistry> {
    GLOBAL_CPU_FUNC_REGISTRY.get_or_init(|| Mutex::new(CpuFuncRegistry::new()))
}

/// Typed module descriptor corresponding to `set_cpu_funcs(name, activate, priority)`.
#[derive(Copy, Clone)]
pub struct CpuFuncsDescriptor<T: 'static> {
    pub capability: &'static str,
    pub priority: i32,
    pub activate: fn(&mut T),
}

/// Constructs a typed DSP module descriptor matching VLC's `set_cpu_funcs(name, activate, priority)` macro.
pub const fn set_cpu_funcs<T: 'static>(
    name: &'static str,
    activate: fn(&mut T),
    priority: i32,
) -> CpuFuncsDescriptor<T> {
    CpuFuncsDescriptor {
        capability: name,
        priority,
        activate,
    }
}

/// Registers a typed DSP initializer into the global registry.
pub fn register_cpu_funcs<T: 'static>(
    name: &str,
    priority: i32,
    required_caps: u32,
    activate: fn(&mut T),
) -> VlcResult<()> {
    let mut guard = global_registry()
        .lock()
        .map_err(|_| VlcError::Generic("CPU function registry lock poisoned".to_string()))?;
    guard.register(name, priority, required_caps, activate)
}

/// Registers a [`CpuFuncsDescriptor`] into the global registry with explicit required CPU capability flags.
pub fn register_cpu_funcs_descriptor<T: 'static>(
    desc: CpuFuncsDescriptor<T>,
    required_caps: u32,
) -> VlcResult<()> {
    register_cpu_funcs(desc.capability, desc.priority, required_caps, desc.activate)
}

/// Initializes DSP functions identified by `name`, returning an error if none match.
pub fn vlc_CPU_functions_try_init(name: &str, funcs: &mut dyn Any) -> VlcResult<()> {
    let caps = vlc_CPU();
    let guard = global_registry()
        .lock()
        .map_err(|_| VlcError::Generic("CPU function registry lock poisoned".to_string()))?;
    guard.init_with_caps(name, funcs, caps)
}

/// Initializes DSP functions identified by `name` (mirrors `vlc_CPU_functions_init`).
///
/// Prefer [`vlc_CPU_functions_init_once`] for lazy one-time initialization.
pub fn vlc_CPU_functions_init(name: &str, funcs: &mut dyn Any) {
    let _ = vlc_CPU_functions_try_init(name, funcs);
}

/// Initializes DSP functions once using the provided [`std::sync::Once`] guard
/// (mirrors `vlc_CPU_functions_init_once`).
pub fn vlc_CPU_functions_init_once<T: Any>(once: &Once, name: &str, funcs: &mut T) {
    once.call_once(|| {
        vlc_CPU_functions_init(name, funcs);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arch_constants_match_upstream_values() {
        assert_eq!(arch::aarch64::VLC_CPU_ARM_NEON, 0x1);
        assert_eq!(arch::aarch64::VLC_CPU_ARM_SVE, 0x2);
        assert_eq!(arch::arm::VLC_CPU_ARMv6, 4);
        assert_eq!(arch::arm::VLC_CPU_ARM_NEON, 2);
        assert_eq!(arch::ppc::VLC_CPU_ALTIVEC, 2);
        assert_eq!(arch::riscv::VLC_CPU_RV_V, 0x1);
        assert_eq!(arch::riscv::VLC_CPU_RV_B, 0x2);
        assert_eq!(arch::x86::VLC_CPU_SSE2, 0x0000_0080);
        assert_eq!(arch::x86::VLC_CPU_SSE3, 0x0000_0100);
        assert_eq!(arch::x86::VLC_CPU_SSSE3, 0x0000_0200);
        assert_eq!(arch::x86::VLC_CPU_SSE4_1, 0x0000_0400);
        assert_eq!(arch::x86::VLC_CPU_AVX, 0x0000_2000);
        assert_eq!(arch::x86::VLC_CPU_AVX2, 0x0000_4000);
    }

    #[test]
    fn cpu_mask_never_adds_unsupported_bits() {
        let cache = CpuCapsCache::new();
        let hw_caps = arch::x86::VLC_CPU_SSE2 | arch::x86::VLC_CPU_AVX;
        // Request AVX2 and SSE2; hardware only has SSE2 and AVX -> only SSE2 survives.
        let mask = arch::x86::VLC_CPU_SSE2 | arch::x86::VLC_CPU_AVX2;
        cache.set_mask_with(mask, || hw_caps);
        assert_eq!(cache.get_with(|| hw_caps), arch::x86::VLC_CPU_SSE2);

        // Masking to zero clears all capabilities, even if lazy raw_fn would return hw_caps.
        cache.set_mask_with(0, || hw_caps);
        assert_eq!(cache.get_with(|| hw_caps), 0);
    }

    #[test]
    fn cpu_cache_initializes_once_and_respects_reset() {
        let cache = CpuCapsCache::new();
        let first = cache.get_with(|| 0x0080);
        let second = cache.get_with(|| 0x4080);
        assert_eq!(first, 0x0080);
        assert_eq!(second, 0x0080);

        cache.reset();
        assert_eq!(cache.get_with(|| 0x4080), 0x4080);
    }

    #[test]
    fn dsp_registry_selects_highest_priority_compatible_impl() {
        #[derive(Default)]
        struct DspTable {
            selected: &'static str,
        }

        fn init_c(t: &mut DspTable) {
            t.selected = "generic_c";
        }
        fn init_sse2(t: &mut DspTable) {
            t.selected = "sse2";
        }
        fn init_avx2(t: &mut DspTable) {
            t.selected = "avx2";
        }

        let mut reg = CpuFuncRegistry::new();
        reg.register("volume dsp", 10, 0, init_c).unwrap();
        reg.register("volume dsp", 50, arch::x86::VLC_CPU_SSE2, init_sse2)
            .unwrap();
        reg.register("volume dsp", 100, arch::x86::VLC_CPU_AVX2, init_avx2)
            .unwrap();

        let mut table = DspTable::default();
        reg.init_with_caps("volume dsp", &mut table, arch::x86::VLC_CPU_SSE2)
            .unwrap();
        assert_eq!(table.selected, "sse2");

        reg.init_with_caps(
            "volume dsp",
            &mut table,
            arch::x86::VLC_CPU_SSE2 | arch::x86::VLC_CPU_AVX2,
        )
        .unwrap();
        assert_eq!(table.selected, "avx2");

        reg.init_with_caps("volume dsp", &mut table, 0).unwrap();
        assert_eq!(table.selected, "generic_c");

        let err = reg.init_with_caps("missing dsp", &mut table, 0).unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
    }

    #[test]
    fn set_cpu_funcs_and_init_once_run_exactly_once() {
        #[derive(Default)]
        struct MixerFuncs {
            calls: usize,
            tag: &'static str,
        }
        fn activate_mixer(f: &mut MixerFuncs) {
            f.calls += 1;
            f.tag = "scalar";
        }

        let desc = set_cpu_funcs("test_mixer_once", activate_mixer, 25);
        register_cpu_funcs_descriptor(desc, 0).unwrap();

        static ONCE: Once = Once::new();
        let mut funcs = MixerFuncs::default();
        vlc_CPU_functions_init_once(&ONCE, "test_mixer_once", &mut funcs);
        vlc_CPU_functions_init_once(&ONCE, "test_mixer_once", &mut funcs);
        assert_eq!(funcs.calls, 1);
        assert_eq!(funcs.tag, "scalar");
    }
}
