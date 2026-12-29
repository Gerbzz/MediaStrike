//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/tools/Debug.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/tools/Debug.hpp`
//! - Copyright © 2015 VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Upstream defines optional compile-time debug switches (all disabled by
//! default) and conditional-compilation helper macros (`AdvDebug`, `BwDebug`,
//! `SeekDebug`, `CacheDebug`) for the adaptive streaming demuxer.

use std::fmt;

use crate::prelude::*;

/// Upstream `#define ADAPTATIVE_ADVANCED_DEBUG 0` (disabled by default).
pub const ADAPTATIVE_ADVANCED_DEBUG: bool = false;

/// Upstream `#define ADAPTATIVE_BW_DEBUG 0` (disabled by default).
pub const ADAPTATIVE_BW_DEBUG: bool = false;

/// Upstream `#define ADAPTATIVE_SEEK_DEBUG 0` (disabled by default).
pub const ADAPTATIVE_SEEK_DEBUG: bool = false;

/// Upstream `#define ADAPTIVE_DEBUGGING_LOGIC 0` (disabled by default).
pub const ADAPTIVE_DEBUGGING_LOGIC: bool = false;

/// Upstream `#define ADAPTATIVE_CACHE_DEBUG` (disabled by default).
pub const ADAPTATIVE_CACHE_DEBUG: bool = false;

/// Debug instrumentation channels defined in `Debug.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DebugChannel {
    /// General advanced adaptive demux diagnostics (`ADAPTATIVE_ADVANCED_DEBUG`).
    Advanced,
    /// Bandwidth estimation and adaptation diagnostics (`ADAPTATIVE_BW_DEBUG`).
    Bandwidth,
    /// Timeline/segment seek diagnostics (`ADAPTATIVE_SEEK_DEBUG`).
    Seek,
    /// Adaptation logic diagnostics (`ADAPTIVE_DEBUGGING_LOGIC`).
    Logic,
    /// Segment/resource cache diagnostics (`ADAPTATIVE_CACHE_DEBUG`).
    Cache,
}

impl DebugChannel {
    /// All debug channels declared by `Debug.hpp`.
    pub const ALL: [Self; 5] = [
        Self::Advanced,
        Self::Bandwidth,
        Self::Seek,
        Self::Logic,
        Self::Cache,
    ];

    /// Returns the exact upstream preprocessor macro name for this channel.
    pub const fn flag_name(self) -> &'static str {
        match self {
            Self::Advanced => "ADAPTATIVE_ADVANCED_DEBUG",
            Self::Bandwidth => "ADAPTATIVE_BW_DEBUG",
            Self::Seek => "ADAPTATIVE_SEEK_DEBUG",
            Self::Logic => "ADAPTIVE_DEBUGGING_LOGIC",
            Self::Cache => "ADAPTATIVE_CACHE_DEBUG",
        }
    }

    /// Returns whether this channel is enabled by the compile-time constants.
    pub const fn is_enabled_compile_time(self) -> bool {
        match self {
            Self::Advanced => ADAPTATIVE_ADVANCED_DEBUG,
            Self::Bandwidth => ADAPTATIVE_BW_DEBUG,
            Self::Seek => ADAPTATIVE_SEEK_DEBUG,
            Self::Logic => ADAPTIVE_DEBUGGING_LOGIC,
            Self::Cache => ADAPTATIVE_CACHE_DEBUG,
        }
    }
}

impl fmt::Display for DebugChannel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.flag_name())
    }
}

/// Runtime toggle state mirroring the compile-time switches in `Debug.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AdaptiveDebugConfig {
    pub advanced: bool,
    pub bandwidth: bool,
    pub seek: bool,
    pub logic: bool,
    pub cache: bool,
}

impl Default for AdaptiveDebugConfig {
    fn default() -> Self {
        Self::from_compile_flags()
    }
}

impl AdaptiveDebugConfig {
    /// Initializes configuration directly from the compile-time flag constants.
    pub const fn from_compile_flags() -> Self {
        Self {
            advanced: ADAPTATIVE_ADVANCED_DEBUG,
            bandwidth: ADAPTATIVE_BW_DEBUG,
            seek: ADAPTATIVE_SEEK_DEBUG,
            logic: ADAPTIVE_DEBUGGING_LOGIC,
            cache: ADAPTATIVE_CACHE_DEBUG,
        }
    }

    /// Returns a configuration with every adaptive debug channel enabled.
    pub const fn all_enabled() -> Self {
        Self {
            advanced: true,
            bandwidth: true,
            seek: true,
            logic: true,
            cache: true,
        }
    }

    /// Returns whether `channel` is enabled in this configuration.
    pub const fn is_enabled(&self, channel: DebugChannel) -> bool {
        match channel {
            DebugChannel::Advanced => self.advanced,
            DebugChannel::Bandwidth => self.bandwidth,
            DebugChannel::Seek => self.seek,
            DebugChannel::Logic => self.logic,
            DebugChannel::Cache => self.cache,
        }
    }

    /// Enables or disables `channel` in this configuration.
    pub fn set_enabled(&mut self, channel: DebugChannel, enabled: bool) {
        match channel {
            DebugChannel::Advanced => self.advanced = enabled,
            DebugChannel::Bandwidth => self.bandwidth = enabled,
            DebugChannel::Seek => self.seek = enabled,
            DebugChannel::Logic => self.logic = enabled,
            DebugChannel::Cache => self.cache = enabled,
        }
    }

    /// Executes `code` only when `channel` is enabled in this configuration.
    #[inline]
    pub fn run<F: FnOnce()>(&self, channel: DebugChannel, code: F) {
        run_if(self.is_enabled(channel), code);
    }
}

#[inline(always)]
fn run_if<F: FnOnce()>(enabled: bool, code: F) {
    if enabled {
        code();
    }
}

/// Conditional execution helper matching upstream `AdvDebug(code)`.
#[inline(always)]
pub fn AdvDebug<F: FnOnce()>(code: F) {
    run_if(ADAPTATIVE_ADVANCED_DEBUG, code);
}

/// Conditional execution helper matching upstream `BwDebug(code)`.
#[inline(always)]
pub fn BwDebug<F: FnOnce()>(code: F) {
    run_if(ADAPTATIVE_BW_DEBUG, code);
}

/// Conditional execution helper matching upstream `SeekDebug(code)`.
#[inline(always)]
pub fn SeekDebug<F: FnOnce()>(code: F) {
    run_if(ADAPTATIVE_SEEK_DEBUG, code);
}

/// Conditional execution helper matching upstream `CacheDebug(code)`.
#[inline(always)]
pub fn CacheDebug<F: FnOnce()>(code: F) {
    run_if(ADAPTATIVE_CACHE_DEBUG, code);
}

/// Conditional block macro mirroring upstream `AdvDebug(code)`.
#[allow(unused_macros)]
macro_rules! adv_debug {
    ($($code:tt)*) => {{
        if ADAPTATIVE_ADVANCED_DEBUG {
            $($code)*
        }
    }};
}

/// Conditional block macro mirroring upstream `BwDebug(code)`.
#[allow(unused_macros)]
macro_rules! bw_debug {
    ($($code:tt)*) => {{
        if ADAPTATIVE_BW_DEBUG {
            $($code)*
        }
    }};
}

/// Conditional block macro mirroring upstream `SeekDebug(code)`.
#[allow(unused_macros)]
macro_rules! seek_debug {
    ($($code:tt)*) => {{
        if ADAPTATIVE_SEEK_DEBUG {
            $($code)*
        }
    }};
}

/// Conditional block macro mirroring upstream `CacheDebug(code)`.
#[allow(unused_macros)]
macro_rules! cache_debug {
    ($($code:tt)*) => {{
        if ADAPTATIVE_CACHE_DEBUG {
            $($code)*
        }
    }};
}

/// Formats a `VlcTick` timestamp in milliseconds for adaptive debug diagnostics.
pub fn format_debug_tick_ms(tick: VlcTick) -> String {
    if tick == VLC_TICK_INVALID {
        String::from("invalid")
    } else {
        format!("{}ms", ms_from_vlc_tick(tick))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_compile_flags_are_disabled() {
        assert!(!ADAPTATIVE_ADVANCED_DEBUG);
        assert!(!ADAPTATIVE_BW_DEBUG);
        assert!(!ADAPTATIVE_SEEK_DEBUG);
        assert!(!ADAPTIVE_DEBUGGING_LOGIC);
        assert!(!ADAPTATIVE_CACHE_DEBUG);

        let expected_names = [
            "ADAPTATIVE_ADVANCED_DEBUG",
            "ADAPTATIVE_BW_DEBUG",
            "ADAPTATIVE_SEEK_DEBUG",
            "ADAPTIVE_DEBUGGING_LOGIC",
            "ADAPTATIVE_CACHE_DEBUG",
        ];
        for (channel, name) in DebugChannel::ALL.iter().zip(expected_names.iter()) {
            assert_eq!(channel.flag_name(), *name);
            assert_eq!(channel.to_string(), *name);
            assert!(!channel.is_enabled_compile_time());
        }
    }

    #[test]
    fn compile_time_debug_helpers_do_not_execute_when_disabled() {
        let mut hits = 0usize;
        AdvDebug(|| hits += 1);
        BwDebug(|| hits += 1);
        SeekDebug(|| hits += 1);
        CacheDebug(|| hits += 1);

        adv_debug!(hits += 1);
        bw_debug!(hits += 1);
        seek_debug!(hits += 1);
        cache_debug!(hits += 1);

        assert_eq!(hits, 0);
    }

    #[test]
    fn runtime_config_toggles_and_dispatch() {
        let mut cfg = AdaptiveDebugConfig::default();
        assert_eq!(cfg, AdaptiveDebugConfig::from_compile_flags());
        for channel in DebugChannel::ALL {
            assert!(!cfg.is_enabled(channel));
        }

        cfg.set_enabled(DebugChannel::Bandwidth, true);
        cfg.set_enabled(DebugChannel::Cache, true);

        let mut executed = Vec::new();
        for channel in DebugChannel::ALL {
            cfg.run(channel, || executed.push(channel));
        }
        assert_eq!(executed, vec![DebugChannel::Bandwidth, DebugChannel::Cache]);

        let all = AdaptiveDebugConfig::all_enabled();
        let mut count = 0usize;
        for channel in DebugChannel::ALL {
            all.run(channel, || count += 1);
        }
        assert_eq!(count, DebugChannel::ALL.len());
    }

    #[test]
    fn format_debug_tick_ms_handles_valid_and_invalid_ticks() {
        assert_eq!(format_debug_tick_ms(VLC_TICK_INVALID), "invalid");
        assert_eq!(format_debug_tick_ms(vlc_tick_from_ms(1250)), "1250ms");
    }
}
