//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/private/PIPPlaybackState.h`.
//!
//! Picture in Picture private API types (`PIPContentType`, `PIPPlaybackState`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/private/PIPPlaybackState.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later

use std::fmt;
use std::time::Duration;

use crate::prelude::*;

/// Time interval in seconds, corresponding to Cocoa `NSTimeInterval` (`double`).
pub type NSTimeInterval = f64;

/// Content classification for Picture-in-Picture playback (`PIPContentType`).
#[repr(isize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PIPContentType {
    /// Unknown or unspecified PiP content (`PIPContentTypeUnknown = 0`).
    #[default]
    Unknown = 0,
    /// Video-on-demand PiP content (`PIPContentTypeVideoOnDemand = 1`).
    VideoOnDemand = 1,
}

impl PIPContentType {
    /// Converts a raw `NSInteger` (`isize`) discriminant into `PIPContentType`.
    pub const fn from_raw(value: isize) -> Option<Self> {
        match value {
            0 => Some(Self::Unknown),
            1 => Some(Self::VideoOnDemand),
            _ => None,
        }
    }

    /// Returns the raw `NSInteger` (`isize`) discriminant.
    pub const fn as_raw(self) -> isize {
        self as isize
    }
}

impl TryFrom<isize> for PIPContentType {
    type Error = VlcError;

    fn try_from(value: isize) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown PIPContentType discriminant: {value}"))
        })
    }
}

impl From<PIPContentType> for isize {
    fn from(value: PIPContentType) -> Self {
        value.as_raw()
    }
}

impl fmt::Display for PIPContentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => f.write_str("unknown"),
            Self::VideoOnDemand => f.write_str("video-on-demand"),
        }
    }
}

/// Snapshot of Picture-in-Picture playback state (`@interface PIPPlaybackState`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PIPPlaybackState {
    elapsed_time: NSTimeInterval,
}

impl PIPPlaybackState {
    /// Creates a new `PIPPlaybackState` with the given elapsed playback time in seconds.
    pub const fn new(elapsed_time: NSTimeInterval) -> Self {
        Self { elapsed_time }
    }

    /// Creates a `PIPPlaybackState` from a `VlcTick` timestamp (`VLC_TICK_INVALID` maps to `0.0`).
    pub fn from_vlc_tick(tick: VlcTick) -> Self {
        if tick == VLC_TICK_INVALID {
            Self { elapsed_time: 0.0 }
        } else {
            Self {
                elapsed_time: tick as f64 / CLOCK_FREQ as f64,
            }
        }
    }

    /// Returns the readonly elapsed playback time in seconds (`elapsedTime`).
    pub const fn elapsed_time(&self) -> NSTimeInterval {
        self.elapsed_time
    }

    /// Converts `elapsed_time` to a `std::time::Duration` when finite and non-negative.
    pub fn elapsed_duration(&self) -> Option<Duration> {
        if self.elapsed_time.is_finite() && self.elapsed_time >= 0.0 {
            Duration::try_from_secs_f64(self.elapsed_time).ok()
        } else {
            None
        }
    }

    /// Converts `elapsed_time` into a microsecond-precision `VlcTick`.
    pub fn to_vlc_tick(&self) -> VlcResult<VlcTick> {
        if !self.elapsed_time.is_finite() || self.elapsed_time < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid elapsedTime for VlcTick conversion: {}",
                self.elapsed_time
            )));
        }
        let ticks = (self.elapsed_time * CLOCK_FREQ as f64).round();
        if ticks >= i64::MAX as f64 {
            return Err(VlcError::InvalidArg(
                "elapsedTime overflows VlcTick".to_string(),
            ));
        }
        Ok(ticks as VlcTick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_type_discriminants_match_upstream() {
        assert_eq!(PIPContentType::default(), PIPContentType::Unknown);
        assert_eq!(PIPContentType::Unknown.as_raw(), 0);
        assert_eq!(PIPContentType::VideoOnDemand.as_raw(), 1);
        assert_eq!(PIPContentType::from_raw(0), Some(PIPContentType::Unknown));
        assert_eq!(
            PIPContentType::from_raw(1),
            Some(PIPContentType::VideoOnDemand)
        );
        assert_eq!(PIPContentType::from_raw(2), None);
        assert!(PIPContentType::try_from(-1).is_err());
    }

    #[test]
    fn playback_state_elapsed_time_and_duration() {
        let default_state = PIPPlaybackState::default();
        assert_eq!(default_state.elapsed_time(), 0.0);
        assert_eq!(default_state.elapsed_duration(), Some(Duration::ZERO));

        let state = PIPPlaybackState::new(12.5);
        assert_eq!(state.elapsed_time(), 12.5);
        assert_eq!(
            state.elapsed_duration(),
            Some(Duration::from_millis(12_500))
        );

        let negative = PIPPlaybackState::new(-1.0);
        assert_eq!(negative.elapsed_duration(), None);
        assert!(negative.to_vlc_tick().is_err());
    }

    #[test]
    fn playback_state_vlc_tick_roundtrip() {
        assert_eq!(
            PIPPlaybackState::from_vlc_tick(VLC_TICK_INVALID).elapsed_time(),
            0.0
        );

        let tick = vlc_tick_from_ms(4_250);
        let state = PIPPlaybackState::from_vlc_tick(tick);
        assert!((state.elapsed_time() - 4.25).abs() < 1e-9);
        assert_eq!(state.to_vlc_tick().unwrap(), tick);
        assert!(PIPPlaybackState::new(f64::NAN).to_vlc_tick().is_err());
    }
}
