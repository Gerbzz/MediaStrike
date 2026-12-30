//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/sdiout.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/stream_out/sdi/sdiout.hpp`
//! - Copyright © 2014-2016 VideoLAN and VideoLAN Authors, 2018 VideoLabs
//! - License: LGPL-2.1-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Configuration option prefix for the SDI stream output module (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "sdiout-";

/// Compile-time toggle for the fake SDI output driver (`FAKE_DRIVER`).
pub const FAKE_DRIVER: i32 = 0;

/// Compile-time toggle for SDI multiplex debug logging (`SDI_MULTIPLEX_DEBUG`,
/// disabled by default in upstream `sdiout.hpp`).
pub const SDI_MULTIPLEX_DEBUG: bool = false;

/// Returns `true` when `FAKE_DRIVER` is enabled (non-zero).
#[inline]
pub const fn is_fake_driver_enabled() -> bool {
    FAKE_DRIVER != 0
}

/// Builds a full SDI module configuration key prefixed with [`CFG_PREFIX`].
#[inline]
pub fn cfg_key(name: &str) -> String {
    let mut out = String::with_capacity(CFG_PREFIX.len() + name.len());
    out.push_str(CFG_PREFIX);
    out.push_str(name);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_upstream() {
        assert_eq!(CFG_PREFIX, "sdiout-");
        assert_eq!(FAKE_DRIVER, 0);
        assert!(!SDI_MULTIPLEX_DEBUG);
        assert!(!is_fake_driver_enabled());
    }

    #[test]
    fn cfg_key_prefixes_option_names() {
        assert_eq!(cfg_key("mode"), "sdiout-mode");
        assert_eq!(cfg_key("audio"), "sdiout-audio");
        assert_eq!(cfg_key(""), "sdiout-");
    }
}
