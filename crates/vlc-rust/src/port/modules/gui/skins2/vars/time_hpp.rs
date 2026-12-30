//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/vars/time.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/vars/time.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Variable type identifier for `VarPercent` / `StreamTime`.
pub const VAR_PERCENT_TYPE: &str = "percent";

/// Default step increment for percentage variables (`0.05f` in `VarPercent`).
pub const DEFAULT_PERCENT_STEP: f32 = 0.05;

/// Fallback time string returned when no valid stream position is available.
pub const STREAM_TIME_UNKNOWN: &str = "-:--:--";

/// Clamps a normalized percentage value into `[0.0, 1.0]`, treating `NaN` as `0.0`.
#[inline]
pub fn clamp_percent(percentage: f32) -> f32 {
    if percentage.is_nan() {
        0.0
    } else {
        percentage.clamp(0.0, 1.0)
    }
}

/// Formats a number of seconds as `"mm:ss"` (when `short_format` is `true` and
/// `seconds < 3600`) or `"h:mm:ss"`, matching `StreamTime::formatTime`.
pub fn format_stream_time(seconds: i32, short_format: bool) -> String {
    if short_format && seconds < 60 * 60 {
        let mins = (seconds / 60) % 60;
        let secs = seconds % 60;
        format!("{mins:02}:{secs:02}")
    } else {
        let hours = seconds / (60 * 60);
        let mins = (seconds / 60) % 60;
        let secs = seconds % 60;
        format!("{hours}:{mins:02}:{secs:02}")
    }
}

/// Base percentage variable state mirroring `VarPercent` from
/// `modules/gui/skins2/utils/var_percent.hpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct VarPercentState {
    value: f32,
    step: f32,
}

impl Default for VarPercentState {
    fn default() -> Self {
        Self {
            value: 0.0,
            step: DEFAULT_PERCENT_STEP,
        }
    }
}

impl VarPercentState {
    /// Creates a new percentage variable initialized to `0.0` with step `0.05`.
    pub const fn new() -> Self {
        Self {
            value: 0.0,
            step: DEFAULT_PERCENT_STEP,
        }
    }

    /// Returns the variable type name (`"percent"`).
    pub const fn get_type(&self) -> &'static str {
        VAR_PERCENT_TYPE
    }

    /// Sets the normalized percentage value, clamped to `[0.0, 1.0]`.
    pub fn set(&mut self, percentage: f32) {
        self.value = clamp_percent(percentage);
    }

    /// Returns the current normalized percentage value in `[0.0, 1.0]`.
    pub const fn get(&self) -> f32 {
        self.value
    }

    /// Returns the preferred step increment.
    pub const fn get_step(&self) -> f32 {
        self.step
    }

    /// Sets the preferred step increment.
    pub fn set_step(&mut self, val: f32) {
        self.step = val;
    }

    /// Increments or decrements the percentage by `num * step`.
    pub fn increment(&mut self, num: i32) {
        let next = self.value + (num as f32) * self.step;
        self.set(next);
    }
}

/// Player state backend interface required by `StreamTime` for querying and
/// updating playback position, current time, and total stream duration.
pub trait StreamTimeBackend {
    /// Returns `true` if a player/input instance is currently attached.
    fn has_player(&self) -> bool;

    /// Returns the normalized playback position (`0.0..=1.0`), or `0.0` if unavailable.
    fn position(&self) -> f32;

    /// Updates the normalized playback position on the underlying player.
    fn set_position(&mut self, position: f32);

    /// Returns the current playback timestamp (`vlc_tick_t`).
    fn time(&self) -> VlcTick;

    /// Returns the total media duration (`vlc_tick_t`).
    fn duration(&self) -> VlcTick;
}

/// Lightweight in-memory snapshot of player timing state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StreamPlayerSnapshot {
    pub position: f32,
    pub time: VlcTick,
    pub duration: VlcTick,
}

impl Default for StreamPlayerSnapshot {
    fn default() -> Self {
        Self {
            position: 0.0,
            time: VLC_TICK_INVALID,
            duration: VLC_TICK_INVALID,
        }
    }
}

impl StreamTimeBackend for StreamPlayerSnapshot {
    fn has_player(&self) -> bool {
        true
    }

    fn position(&self) -> f32 {
        self.position
    }

    fn set_position(&mut self, position: f32) {
        self.position = clamp_percent(position);
    }

    fn time(&self) -> VlcTick {
        self.time
    }

    fn duration(&self) -> VlcTick {
        self.duration
    }
}

impl<T: StreamTimeBackend> StreamTimeBackend for Option<T> {
    fn has_player(&self) -> bool {
        self.as_ref().is_some_and(StreamTimeBackend::has_player)
    }

    fn position(&self) -> f32 {
        self.as_ref().map_or(0.0, StreamTimeBackend::position)
    }

    fn set_position(&mut self, position: f32) {
        if let Some(inner) = self.as_mut() {
            inner.set_position(position);
        }
    }

    fn time(&self) -> VlcTick {
        self.as_ref()
            .map_or(VLC_TICK_INVALID, StreamTimeBackend::time)
    }

    fn duration(&self) -> VlcTick {
        self.as_ref()
            .map_or(VLC_TICK_INVALID, StreamTimeBackend::duration)
    }
}

/// Variable for VLC stream time (`class StreamTime : public VarPercent`).
#[derive(Debug, Clone, PartialEq)]
pub struct StreamTime<B = Option<StreamPlayerSnapshot>> {
    percent: VarPercentState,
    backend: B,
}

impl<B: Default> Default for StreamTime<B> {
    fn default() -> Self {
        Self::new(B::default())
    }
}

impl<B> StreamTime<B> {
    /// Creates a new `StreamTime` variable bound to `backend`.
    pub fn new(backend: B) -> Self {
        Self {
            percent: VarPercentState::new(),
            backend,
        }
    }

    /// Returns a shared reference to the underlying backend.
    pub const fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the underlying backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Returns the variable type identifier (`"percent"`).
    pub const fn get_type(&self) -> &'static str {
        self.percent.get_type()
    }

    /// Returns the current normalized percentage (`0.0..=1.0`).
    pub const fn get(&self) -> f32 {
        self.percent.get()
    }

    /// Returns the preferred step increment.
    pub const fn get_step(&self) -> f32 {
        self.percent.get_step()
    }

    /// Sets the preferred step increment.
    pub fn set_step(&mut self, val: f32) {
        self.percent.set_step(val);
    }

    /// Return a string containing a value from `0` to `100`.
    pub fn get_as_string_percent(&self) -> String {
        let value = (100.0_f64 * f64::from(self.percent.get())) as i32;
        format!("{value}")
    }

    /// Convert a number of seconds into `"h:mm:ss"` (or `"mm:ss"` when `short_format`
    /// is `true` and `seconds < 3600`) format.
    pub fn format_time(&self, seconds: i32, short_format: bool) -> String {
        format_stream_time(seconds, short_format)
    }
}

impl<B: StreamTimeBackend> StreamTime<B> {
    /// Updates the percentage variable and optionally propagates the position to VLC.
    pub fn set_with_vlc_update(&mut self, percentage: f32, update_vlc: bool) {
        let clamped = clamp_percent(percentage);
        self.percent.set(clamped);

        if update_vlc && self.backend.has_player() {
            self.backend.set_position(clamped);
        }
    }

    /// Updates the percentage variable and propagates the new position to VLC
    /// (mirrors `StreamTime::set(float percentage)`).
    pub fn set(&mut self, percentage: f32) {
        self.set_with_vlc_update(percentage, true);
    }

    /// Increments or decrements the percentage by `num * step` and updates VLC.
    pub fn increment(&mut self, num: i32) {
        let next = self.percent.get() + (num as f32) * self.percent.get_step();
        self.set(next);
    }

    /// Return `true` when there is an active player and its position is not `0.0`.
    pub fn have_position(&self) -> bool {
        self.backend.has_player() && self.backend.position() != 0.0
    }

    /// Return the current time formatted as a time display (`h:mm:ss` or `mm:ss`).
    pub fn get_as_string_curr_time(&self, short_format: bool) -> String {
        if !self.have_position() {
            return STREAM_TIME_UNKNOWN.to_string();
        }
        let secs = tick_to_clamped_seconds(self.backend.time());
        self.format_time(secs, short_format)
    }

    /// Return the time left formatted as a time display (`h:mm:ss` or `mm:ss`).
    pub fn get_as_string_time_left(&self, short_format: bool) -> String {
        if !self.have_position() {
            return STREAM_TIME_UNKNOWN.to_string();
        }
        let remaining = self.backend.duration().saturating_sub(self.backend.time());
        let secs = tick_to_clamped_seconds(remaining);
        self.format_time(secs, short_format)
    }

    /// Return the duration formatted as a time display (`h:mm:ss` or `mm:ss`).
    pub fn get_as_string_duration(&self, short_format: bool) -> String {
        if !self.have_position() {
            return STREAM_TIME_UNKNOWN.to_string();
        }
        let secs = tick_to_clamped_seconds(self.backend.duration());
        self.format_time(secs, short_format)
    }
}

#[inline]
fn tick_to_clamped_seconds(tick: VlcTick) -> i32 {
    sec_from_vlc_tick(tick).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_time_strings_when_no_player_or_zero_position() {
        let no_player: StreamTime<Option<StreamPlayerSnapshot>> = StreamTime::new(None);
        assert!(!no_player.have_position());
        assert_eq!(no_player.get_as_string_curr_time(false), "-:--:--");
        assert_eq!(no_player.get_as_string_time_left(true), "-:--:--");
        assert_eq!(no_player.get_as_string_duration(false), "-:--:--");

        let zero_pos = StreamTime::new(Some(StreamPlayerSnapshot {
            position: 0.0,
            time: vlc_tick_from_sec(42),
            duration: vlc_tick_from_sec(120),
        }));
        assert!(!zero_pos.have_position());
        assert_eq!(zero_pos.get_as_string_curr_time(false), "-:--:--");
    }

    #[test]
    fn test_formatted_curr_time_left_and_duration() {
        let st = StreamTime::new(Some(StreamPlayerSnapshot {
            position: 0.25,
            time: vlc_tick_from_sec(65),
            duration: vlc_tick_from_sec(3665),
        }));

        assert!(st.have_position());
        assert_eq!(st.get_as_string_curr_time(false), "0:01:05");
        assert_eq!(st.get_as_string_curr_time(true), "01:05");
        assert_eq!(st.get_as_string_time_left(false), "1:00:00");
        assert_eq!(st.get_as_string_time_left(true), "1:00:00");
        assert_eq!(st.get_as_string_duration(false), "1:01:05");
    }

    #[test]
    fn test_set_and_percent_string_respects_update_vlc_flag() {
        let mut st = StreamTime::new(Some(StreamPlayerSnapshot {
            position: 0.1,
            time: vlc_tick_from_sec(10),
            duration: vlc_tick_from_sec(100),
        }));

        st.set_with_vlc_update(0.5, false);
        assert!((st.get() - 0.5).abs() < f32::EPSILON);
        assert_eq!(st.get_as_string_percent(), "50");
        assert!((st.backend().as_ref().unwrap().position - 0.1).abs() < f32::EPSILON);

        st.set(1.25);
        assert!((st.get() - 1.0).abs() < f32::EPSILON);
        assert_eq!(st.get_as_string_percent(), "100");
        assert!((st.backend().as_ref().unwrap().position - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn test_increment_and_nan_clamping() {
        let mut st = StreamTime::new(Some(StreamPlayerSnapshot::default()));
        st.increment(3);
        assert!((st.get() - 0.15).abs() < 1e-6);
        assert_eq!(st.get_as_string_percent(), "15");

        st.set_with_vlc_update(f32::NAN, true);
        assert_eq!(st.get(), 0.0);
        assert_eq!(st.get_as_string_percent(), "0");
    }
}
