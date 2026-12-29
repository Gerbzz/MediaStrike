//! Compile-time configuration constants and size limits.
//!
//! Pure-Rust port of `videolan/vlc` upstream `include/vlc_config.h`.
//!
//! Upstream provenance:
//! - Copyright (C) 1999-2003 VLC authors and VideoLAN
//! - Authors: Vincent Seguin, Samuel Hocevar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later.

use std::time::Duration;

use crate::prelude::*;

// =============================================================================
// General configuration
// =============================================================================

// Re-export core tick and clock constants defined in `crate::prelude` so callers
// referencing `vlc_config_h::*` see the complete `include/vlc_config.h` surface.
pub use crate::prelude::{CLOCK_FREQ, VLC_TICK_0, VLC_TICK_INVALID};

// =============================================================================
// Interface configuration
// =============================================================================

/// Base delay in VLC ticks (`50 ms`) for interface sleep loops.
pub const INTF_IDLE_SLEEP: VlcTick = vlc_tick_from_ms(50);

// =============================================================================
// Input thread configuration
// =============================================================================

/// Sleep duration in VLC ticks (`100 ms`) used in `ErrorThread`.
pub const INPUT_IDLE_SLEEP: VlcTick = vlc_tick_from_ms(100);

/// Default duration in VLC ticks (`300 ms`) between receiving a data packet
/// and marking it to be presented (`DEFAULT_PTS_DELAY`).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

// =============================================================================
// Video configuration
// =============================================================================

/// Multiplier value for aspect ratio calculation (`2^7 * 3^3 * 5^3 = 432_000`).
pub const VOUT_ASPECT_FACTOR: u32 = 432_000;

/// Maximum width of a scaled source picture.
pub const VOUT_MAX_WIDTH: u32 = 4096;

/// Maximum number of planes in a video picture.
pub const VOUT_MAX_PLANES: usize = 5;

/// Time to sleep in VLC ticks (`20 ms`) when waiting for a video buffer
/// from vout or the video FIFO.
pub const VOUT_OUTMEM_SLEEP: VlcTick = vlc_tick_from_ms(20);

/// Default video output window title.
pub const VOUT_TITLE: &str = "VLC";

// =============================================================================
// Idiomatic Rust helpers for upstream configuration constants
// =============================================================================

/// Converts a positive/non-negative `VlcTick` interval into a `std::time::Duration`.
///
/// Returns `None` if `tick` is negative.
#[inline]
pub const fn tick_interval_to_duration(tick: VlcTick) -> Option<Duration> {
    if tick < 0 {
        None
    } else {
        Some(Duration::from_micros(tick as u64))
    }
}

/// Scales an aspect ratio (`num / den`) by [`VOUT_ASPECT_FACTOR`], returning `None`
/// if `den == 0` or on overflow.
#[inline]
pub const fn scale_vout_aspect(aspect: VlcRational) -> Option<u32> {
    if aspect.den == 0 {
        return None;
    }
    let scaled = match (aspect.num as u64).checked_mul(VOUT_ASPECT_FACTOR as u64) {
        Some(v) => v,
        None => return None,
    };
    let result = scaled / (aspect.den as u64);
    if result > u32::MAX as u64 {
        None
    } else {
        Some(result as u32)
    }
}

/// Returns `true` if `width` is non-zero and does not exceed [`VOUT_MAX_WIDTH`].
#[inline]
pub const fn is_valid_vout_width(width: u32) -> bool {
    width > 0 && width <= VOUT_MAX_WIDTH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_and_tick_constants_match_upstream() {
        assert_eq!(VLC_TICK_INVALID, 0);
        assert_eq!(VLC_TICK_0, 1);
        assert_eq!(CLOCK_FREQ, 1_000_000);
        assert_eq!(INTF_IDLE_SLEEP, 50_000);
        assert_eq!(INPUT_IDLE_SLEEP, 100_000);
        assert_eq!(DEFAULT_PTS_DELAY, 300_000);
        assert_eq!(VOUT_OUTMEM_SLEEP, 20_000);
    }

    #[test]
    fn video_limits_and_title_match_upstream() {
        assert_eq!(VOUT_ASPECT_FACTOR, 2_u32.pow(7) * 3_u32.pow(3) * 5_u32.pow(3));
        assert_eq!(VOUT_ASPECT_FACTOR, 432_000);
        assert_eq!(VOUT_MAX_WIDTH, 4096);
        assert_eq!(VOUT_MAX_PLANES, 5);
        assert_eq!(VOUT_TITLE, "VLC");
        assert!(is_valid_vout_width(1920));
        assert!(is_valid_vout_width(VOUT_MAX_WIDTH));
        assert!(!is_valid_vout_width(0));
        assert!(!is_valid_vout_width(VOUT_MAX_WIDTH + 1));
    }

    #[test]
    fn duration_and_aspect_scaling_helpers() {
        assert_eq!(
            tick_interval_to_duration(DEFAULT_PTS_DELAY),
            Some(Duration::from_millis(300))
        );
        assert_eq!(
            tick_interval_to_duration(INTF_IDLE_SLEEP),
            Some(Duration::from_millis(50))
        );
        assert_eq!(tick_interval_to_duration(-1), None);

        assert_eq!(scale_vout_aspect(VlcRational::new(16, 9)), Some(768_000));
        assert_eq!(scale_vout_aspect(VlcRational::new(4, 3)), Some(576_000));
        assert_eq!(scale_vout_aspect(VlcRational::new(16, 0)), None);
    }
}
