//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/private/PIPMutablePlaybackState.h` (Picture in Picture private API).
//!
//! Upstream provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Licensed under the GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).

use crate::prelude::*;
use std::ops::Deref;

/// Objective-C `NSTimeInterval` (seconds as IEEE 754 `f64`).
pub type NsTimeInterval = f64;

/// Content classification for macOS Picture-in-Picture playback (`PIPContentType`).
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PipContentType {
    /// `PIPContentTypeUnknown = 0`
    #[default]
    Unknown = 0,
    /// `PIPContentTypeVideoOnDemand = 1`
    VideoOnDemand = 1,
}

impl PipContentType {
    /// Converts a raw `NSInteger` discriminant into `PipContentType`.
    pub const fn from_raw(raw: isize) -> Option<Self> {
        match raw {
            0 => Some(Self::Unknown),
            1 => Some(Self::VideoOnDemand),
            _ => None,
        }
    }

    /// Returns the raw `NSInteger` discriminant.
    pub const fn as_raw(self) -> isize {
        self as isize
    }
}

/// Playback time-control state mirrored from `AVPlayerTimeControlStatus`.
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvPlayerTimeControlStatus {
    /// `AVPlayerTimeControlStatusPaused = 0`
    #[default]
    Paused = 0,
    /// `AVPlayerTimeControlStatusWaitingToPlayAtSpecifiedRate = 1`
    WaitingToPlayAtSpecifiedRate = 1,
    /// `AVPlayerTimeControlStatusPlaying = 2`
    Playing = 2,
}

impl AvPlayerTimeControlStatus {
    /// Converts a raw `NSInteger` discriminant into `AvPlayerTimeControlStatus`.
    pub const fn from_raw(raw: isize) -> Option<Self> {
        match raw {
            0 => Some(Self::Paused),
            1 => Some(Self::WaitingToPlayAtSpecifiedRate),
            2 => Some(Self::Playing),
            _ => None,
        }
    }

    /// Returns the raw `NSInteger` discriminant.
    pub const fn as_raw(self) -> isize {
        self as isize
    }
}

/// Base Picture-in-Picture playback state (`PIPPlaybackState`).
///
/// Upstream exposes `elapsedTime` as a read-only `NSTimeInterval` property on the base class,
/// updated internally by `PIPMutablePlaybackState`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PipPlaybackState {
    elapsed_time: NsTimeInterval,
}

impl PipPlaybackState {
    /// Creates a base playback state initialized at `0.0` seconds.
    pub const fn new() -> Self {
        Self { elapsed_time: 0.0 }
    }

    /// Creates a base playback state with the given `elapsed_time` in seconds.
    pub const fn with_elapsed_time(elapsed_time: NsTimeInterval) -> Self {
        Self { elapsed_time }
    }

    /// Returns the elapsed playback time in seconds (`@property (nonatomic, readonly) NSTimeInterval elapsedTime`).
    pub const fn elapsed_time(&self) -> NsTimeInterval {
        self.elapsed_time
    }

    /// Converts `elapsed_time` (seconds) into a `VlcTick` (microseconds).
    ///
    /// Returns `VLC_TICK_INVALID` if `elapsed_time` is non-finite or negative.
    pub fn elapsed_tick(&self) -> VlcTick {
        seconds_to_vlc_tick(self.elapsed_time)
    }
}

/// Mutable Picture-in-Picture playback state (`PIPMutablePlaybackState : PIPPlaybackState`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PipMutablePlaybackState {
    base: PipPlaybackState,
    /// `@property (nonatomic) PIPContentType contentType;`
    pub content_type: PipContentType,
    /// `@property (nonatomic) NSTimeInterval contentDuration;`
    pub content_duration: NsTimeInterval,
    /// `@property (nonatomic) BOOL requiresLinearPlayback;`
    pub requires_linear_playback: bool,
    playback_rate: f64,
    time_control_status: AvPlayerTimeControlStatus,
}

impl Deref for PipMutablePlaybackState {
    type Target = PipPlaybackState;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl AsRef<PipPlaybackState> for PipMutablePlaybackState {
    fn as_ref(&self) -> &PipPlaybackState {
        &self.base
    }
}

impl PipMutablePlaybackState {
    /// Creates a new default `PipMutablePlaybackState`.
    pub const fn new() -> Self {
        Self {
            base: PipPlaybackState::new(),
            content_type: PipContentType::Unknown,
            content_duration: 0.0,
            requires_linear_playback: false,
            playback_rate: 0.0,
            time_control_status: AvPlayerTimeControlStatus::Paused,
        }
    }

    /// Returns a reference to the base `PipPlaybackState`.
    pub const fn base(&self) -> &PipPlaybackState {
        &self.base
    }

    /// Returns the content type (`contentType`).
    pub const fn content_type(&self) -> PipContentType {
        self.content_type
    }

    /// Sets the content type (`setContentType:`).
    pub fn set_content_type(&mut self, content_type: PipContentType) {
        self.content_type = content_type;
    }

    /// Returns the total content duration in seconds (`contentDuration`).
    pub const fn content_duration(&self) -> NsTimeInterval {
        self.content_duration
    }

    /// Sets the total content duration in seconds (`setContentDuration:`).
    pub fn set_content_duration(&mut self, content_duration: NsTimeInterval) {
        self.content_duration = content_duration;
    }

    /// Validates and sets the total content duration in seconds.
    pub fn try_set_content_duration(&mut self, content_duration: NsTimeInterval) -> VlcResult<()> {
        if !content_duration.is_finite() || content_duration < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid contentDuration: {content_duration}"
            )));
        }
        self.content_duration = content_duration;
        Ok(())
    }

    /// Returns the content duration as a `VlcTick`, or `VLC_TICK_INVALID` if invalid/negative.
    pub fn content_duration_tick(&self) -> VlcTick {
        seconds_to_vlc_tick(self.content_duration)
    }

    /// Sets `content_duration` from a `VlcTick` (returning `InvalidArg` for `VLC_TICK_INVALID` or negative ticks).
    pub fn set_content_duration_tick(&mut self, duration: VlcTick) -> VlcResult<()> {
        if duration <= VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg(format!(
                "invalid content duration tick: {duration}"
            )));
        }
        self.content_duration = vlc_tick_to_seconds(duration);
        Ok(())
    }

    /// Returns whether linear playback is required (`requiresLinearPlayback`).
    pub const fn requires_linear_playback(&self) -> bool {
        self.requires_linear_playback
    }

    /// Sets whether linear playback is required (`setRequiresLinearPlayback:`).
    pub fn set_requires_linear_playback(&mut self, requires_linear_playback: bool) {
        self.requires_linear_playback = requires_linear_playback;
    }

    /// Returns the current playback rate set via `set_playback_rate`.
    pub const fn playback_rate(&self) -> f64 {
        self.playback_rate
    }

    /// Returns the current time control status set via `set_playback_rate`.
    pub const fn time_control_status(&self) -> AvPlayerTimeControlStatus {
        self.time_control_status
    }

    /// Port of:
    /// `- (void)setPlaybackRate:(double)rate elapsedTime:(NSTimeInterval)elapsedTime timeControlStatus:(AVPlayerTimeControlStatus)status;`
    pub fn set_playback_rate(
        &mut self,
        rate: f64,
        elapsed_time: NsTimeInterval,
        status: AvPlayerTimeControlStatus,
    ) {
        self.playback_rate = rate;
        self.base.elapsed_time = elapsed_time;
        self.time_control_status = status;
    }

    /// Validated variant of `set_playback_rate` ensuring finite `rate` and finite non-negative `elapsed_time`.
    pub fn try_set_playback_rate(
        &mut self,
        rate: f64,
        elapsed_time: NsTimeInterval,
        status: AvPlayerTimeControlStatus,
    ) -> VlcResult<()> {
        if !rate.is_finite() {
            return Err(VlcError::InvalidArg(format!("non-finite playback rate: {rate}")));
        }
        if !elapsed_time.is_finite() || elapsed_time < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid elapsedTime: {elapsed_time}"
            )));
        }
        self.set_playback_rate(rate, elapsed_time, status);
        Ok(())
    }

    /// Updates playback state using a `VlcTick` timestamp for `elapsed_time`.
    pub fn set_playback_rate_with_tick(
        &mut self,
        rate: f64,
        elapsed_tick: VlcTick,
        status: AvPlayerTimeControlStatus,
    ) -> VlcResult<()> {
        if !rate.is_finite() {
            return Err(VlcError::InvalidArg(format!("non-finite playback rate: {rate}")));
        }
        if elapsed_tick < VLC_TICK_0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid elapsed tick: {elapsed_tick}"
            )));
        }
        let elapsed_time = vlc_tick_to_seconds(elapsed_tick);
        self.set_playback_rate(rate, elapsed_time, status);
        Ok(())
    }
}

fn seconds_to_vlc_tick(seconds: NsTimeInterval) -> VlcTick {
    if !seconds.is_finite() || seconds < 0.0 {
        return VLC_TICK_INVALID;
    }
    let scaled = (seconds * (CLOCK_FREQ as f64)).round();
    if !scaled.is_finite() || scaled >= (i64::MAX as f64) {
        return i64::MAX;
    }
    let ticks = scaled as i64;
    if ticks <= VLC_TICK_INVALID {
        VLC_TICK_0
    } else {
        ticks
    }
}

fn vlc_tick_to_seconds(tick: VlcTick) -> NsTimeInterval {
    (tick as f64) / (CLOCK_FREQ as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_and_enum_discriminants() {
        assert_eq!(PipContentType::Unknown.as_raw(), 0);
        assert_eq!(PipContentType::VideoOnDemand.as_raw(), 1);
        assert_eq!(PipContentType::from_raw(0), Some(PipContentType::Unknown));
        assert_eq!(PipContentType::from_raw(1), Some(PipContentType::VideoOnDemand));
        assert_eq!(PipContentType::from_raw(99), None);

        assert_eq!(AvPlayerTimeControlStatus::Paused.as_raw(), 0);
        assert_eq!(
            AvPlayerTimeControlStatus::WaitingToPlayAtSpecifiedRate.as_raw(),
            1
        );
        assert_eq!(AvPlayerTimeControlStatus::Playing.as_raw(), 2);
        assert_eq!(
            AvPlayerTimeControlStatus::from_raw(2),
            Some(AvPlayerTimeControlStatus::Playing)
        );
        assert_eq!(AvPlayerTimeControlStatus::from_raw(-1), None);

        let state = PipMutablePlaybackState::new();
        assert_eq!(state.content_type(), PipContentType::Unknown);
        assert_eq!(state.content_duration(), 0.0);
        assert!(!state.requires_linear_playback());
        assert_eq!(state.elapsed_time(), 0.0);
        assert_eq!(state.playback_rate(), 0.0);
        assert_eq!(
            state.time_control_status(),
            AvPlayerTimeControlStatus::Paused
        );
    }

    #[test]
    fn mutable_properties_and_playback_update() {
        let mut state = PipMutablePlaybackState::default();
        state.set_content_type(PipContentType::VideoOnDemand);
        state.set_content_duration(125.5);
        state.set_requires_linear_playback(true);

        state.set_playback_rate(1.5, 42.25, AvPlayerTimeControlStatus::Playing);

        assert_eq!(state.content_type, PipContentType::VideoOnDemand);
        assert_eq!(state.content_duration, 125.5);
        assert!(state.requires_linear_playback);
        assert_eq!(state.playback_rate(), 1.5);
        assert_eq!(state.elapsed_time(), 42.25);
        assert_eq!(
            state.time_control_status(),
            AvPlayerTimeControlStatus::Playing
        );
        assert_eq!(state.base().elapsed_time(), 42.25);
    }

    #[test]
    fn tick_conversions_and_roundtrips() {
        let mut state = PipMutablePlaybackState::new();
        let duration_tick = vlc_tick_from_sec(90);
        state.set_content_duration_tick(duration_tick).unwrap();
        assert_eq!(state.content_duration(), 90.0);
        assert_eq!(state.content_duration_tick(), duration_tick);

        let elapsed = vlc_tick_from_ms(12_500);
        state
            .set_playback_rate_with_tick(1.0, elapsed, AvPlayerTimeControlStatus::Playing)
            .unwrap();
        assert!((state.elapsed_time() - 12.5).abs() < 1e-9);
        assert_eq!(state.elapsed_tick(), elapsed);

        assert_eq!(
            state.set_content_duration_tick(VLC_TICK_INVALID),
            Err(VlcError::InvalidArg(
                "invalid content duration tick: 0".to_string()
            ))
        );
    }

    #[test]
    fn validated_update_rejects_invalid_floats() {
        let mut state = PipMutablePlaybackState::new();
        state.set_playback_rate(1.0, 10.0, AvPlayerTimeControlStatus::Playing);

        assert!(matches!(
            state.try_set_playback_rate(f64::NAN, 12.0, AvPlayerTimeControlStatus::Playing),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            state.try_set_playback_rate(1.0, -5.0, AvPlayerTimeControlStatus::Playing),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            state.try_set_content_duration(f64::INFINITY),
            Err(VlcError::InvalidArg(_))
        ));

        // Ensure failed validations left previous state untouched.
        assert_eq!(state.playback_rate(), 1.0);
        assert_eq!(state.elapsed_time(), 10.0);
        assert_eq!(state.content_duration(), 0.0);
    }
}
