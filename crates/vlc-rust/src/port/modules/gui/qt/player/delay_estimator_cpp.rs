//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/player/delay_estimator.cpp`
//! (paired with its header `modules/gui/qt/player/delay_estimator.hpp`).
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//!
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).
//!
//! Estimates audio/video (or subtitle) synchronization delay from two user-marked
//! timestamps: `heard_time` (when an event is heard) and `spotted_time` (when the
//! corresponding event is seen). Marking either timestamp toggles it; once both
//! timestamps are marked, [`DelayEstimator::calculate_delay`] computes
//! `heard_time - spotted_time` and clears both marks for the next measurement.

use std::fmt;
use std::ops::Sub;
use std::sync::OnceLock;
use std::time::Instant;

use crate::prelude::*;

static MONOTONIC_ORIGIN: OnceLock<Instant> = OnceLock::new();

/// Returns a monotonic microsecond-precision VLC tick (`vlc_tick_now()`),
/// guaranteed to be valid (`>= VLC_TICK_0`).
pub fn vlc_tick_now() -> VlcTick {
    let origin = MONOTONIC_ORIGIN.get_or_init(Instant::now);
    let elapsed_us = origin.elapsed().as_micros();
    let ticks = i64::try_from(elapsed_us).unwrap_or(i64::MAX - VLC_TICK_0);
    VLC_TICK_0.saturating_add(ticks)
}

/// Pure-Rust representation of `VLCDuration` (`modules/gui/qt/util/vlctick.hpp`).
///
/// Tracks a signed tick duration together with an explicit validity flag so a
/// zero-tick computed delay remains distinct from an unset/invalid duration.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcDuration {
    ticks: VlcTick,
    valid: bool,
}

impl Default for VlcDuration {
    fn default() -> Self {
        Self::invalid()
    }
}

impl VlcDuration {
    /// Constructs an unset / invalid duration (mirrors `VLCDuration()`).
    pub const fn invalid() -> Self {
        Self {
            ticks: 0,
            valid: false,
        }
    }

    /// Constructs a valid duration from raw `VlcTick` microseconds
    /// (mirrors `VLCDuration(vlc_tick_t)`).
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks, valid: true }
    }

    /// Constructs a valid duration from milliseconds (mirrors `VLCDuration::fromMS`).
    pub const fn from_ms(ms: i64) -> Self {
        Self::from_ticks(vlc_tick_from_ms(ms))
    }

    /// Returns `true` if this duration holds a computed or initialized value.
    pub const fn valid(self) -> bool {
        self.valid
    }

    /// Returns the underlying `VlcTick` value.
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    /// Returns the duration truncated toward zero in milliseconds.
    pub const fn as_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.ticks)
    }

    /// Returns the duration truncated toward zero in whole seconds.
    pub const fn as_seconds(self) -> i64 {
        sec_from_vlc_tick(self.ticks)
    }

    /// Returns the duration in seconds as `f64` (mirrors `VLCDuration::toSecf`).
    pub fn to_sec_f64(self) -> f64 {
        self.ticks as f64 / CLOCK_FREQ as f64
    }
}

/// Pure-Rust representation of `VLCTime` (`modules/gui/qt/util/vlctick.hpp`).
///
/// Represents a timestamp in VLC ticks where `VLC_TICK_INVALID` denotes unset.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcTime {
    ticks: VlcTick,
}

impl Default for VlcTime {
    fn default() -> Self {
        Self::invalid()
    }
}

impl VlcTime {
    /// Constructs an unset / invalid timestamp (mirrors `VLCTime()`).
    pub const fn invalid() -> Self {
        Self {
            ticks: VLC_TICK_INVALID,
        }
    }

    /// Constructs a timestamp from raw `VlcTick` microseconds
    /// (mirrors `VLCTime(vlc_tick_t)`).
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks }
    }

    /// Constructs a timestamp offset from `VLC_TICK_0` by `duration`
    /// (mirrors `VLCTime(VLCDuration)`).
    pub const fn from_duration(duration: VlcDuration) -> Self {
        Self {
            ticks: VLC_TICK_0.saturating_add(duration.to_vlc_tick()),
        }
    }

    /// Returns `true` when the timestamp is not `VLC_TICK_INVALID`.
    pub const fn valid(self) -> bool {
        self.ticks != VLC_TICK_INVALID
    }

    /// Returns the underlying `VlcTick` value.
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    /// Returns milliseconds relative to `VLC_TICK_0`.
    pub const fn as_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.ticks.saturating_sub(VLC_TICK_0))
    }

    /// Returns seconds relative to `VLC_TICK_0`.
    pub const fn as_seconds(self) -> i64 {
        sec_from_vlc_tick(self.ticks.saturating_sub(VLC_TICK_0))
    }
}

impl Sub for VlcTime {
    type Output = VlcDuration;

    fn sub(self, rhs: Self) -> Self::Output {
        VlcDuration::from_ticks(self.ticks.saturating_sub(rhs.ticks))
    }
}

/// Signals emitted by [`DelayEstimator`], mirroring Qt's `signals:` block.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DelayEstimatorSignal {
    /// Emitted when `is_heard_time_marked()` / `heard_time` changes.
    HeardTimeChanged,
    /// Emitted when `is_spotted_time_marked()` / `spotted_time` changes.
    SpottedTimeChanged,
    /// Emitted when `delay` changes.
    DelayChanged,
}

/// Cumulative count of emitted [`DelayEstimatorSignal`] notifications.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct DelayEstimatorSignalCounts {
    pub heard_time_changed: u64,
    pub spotted_time_changed: u64,
    pub delay_changed: u64,
}

type SignalCallback = Box<dyn FnMut(DelayEstimatorSignal) + Send>;

/// Estimates delay between a heard event and a visually spotted event.
///
/// Direct pure-Rust port of `DelayEstimator` (`modules/gui/qt/player/delay_estimator.cpp`).
#[derive(Default)]
pub struct DelayEstimator {
    heard_time: VlcTime,
    spotted_time: VlcTime,
    delay: VlcDuration,
    signal_counts: DelayEstimatorSignalCounts,
    signal_callback: Option<SignalCallback>,
}

impl fmt::Debug for DelayEstimator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DelayEstimator")
            .field("heard_time", &self.heard_time)
            .field("spotted_time", &self.spotted_time)
            .field("delay", &self.delay)
            .field("signal_counts", &self.signal_counts)
            .field("has_signal_callback", &self.signal_callback.is_some())
            .finish()
    }
}

impl DelayEstimator {
    /// Creates a new `DelayEstimator` with unmarked timestamps and an invalid delay.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a callback invoked synchronously whenever a signal is emitted.
    pub fn set_signal_callback<F>(&mut self, callback: F)
    where
        F: FnMut(DelayEstimatorSignal) + Send + 'static,
    {
        self.signal_callback = Some(Box::new(callback));
    }

    /// Removes any registered signal callback.
    pub fn clear_signal_callback(&mut self) {
        self.signal_callback = None;
    }

    /// Returns cumulative signal emission counts since construction.
    pub const fn signal_counts(&self) -> DelayEstimatorSignalCounts {
        self.signal_counts
    }

    /// Returns `true` if the heard timestamp is currently marked.
    ///
    /// Mirrors `DelayEstimator::isHeardTimeMarked()`.
    pub const fn is_heard_time_marked(&self) -> bool {
        self.heard_time.valid()
    }

    /// Returns `true` if the spotted timestamp is currently marked.
    ///
    /// Mirrors `DelayEstimator::isSpottedTimeMarked()`.
    pub const fn is_spotted_time_marked(&self) -> bool {
        self.spotted_time.valid()
    }

    /// Returns the currently stored delay estimate.
    ///
    /// Mirrors `DelayEstimator::getDelay()`.
    pub const fn get_delay(&self) -> VlcDuration {
        self.delay
    }

    /// Returns the currently marked heard timestamp (or invalid if unmarked).
    pub const fn heard_time(&self) -> VlcTime {
        self.heard_time
    }

    /// Returns the currently marked spotted timestamp (or invalid if unmarked).
    pub const fn spotted_time(&self) -> VlcTime {
        self.spotted_time
    }

    /// Toggles the heard timestamp using `vlc_tick_now()`.
    ///
    /// If already marked, clears the heard timestamp; otherwise marks it with the
    /// current monotonic tick. Emits `HeardTimeChanged`, and if the spotted timestamp
    /// is also marked, computes the delay via [`Self::calculate_delay`].
    ///
    /// Mirrors `DelayEstimator::markHeardTime()`.
    pub fn mark_heard_time(&mut self) {
        self.mark_heard_time_at(vlc_tick_now());
    }

    /// Deterministic counterpart to [`Self::mark_heard_time`] accepting an explicit `VlcTick`.
    pub fn mark_heard_time_at(&mut self, now: VlcTick) {
        if self.is_heard_time_marked() {
            self.heard_time = VlcTime::invalid();
        } else {
            self.heard_time = VlcTime::from_ticks(now);
        }

        self.emit(DelayEstimatorSignal::HeardTimeChanged);

        if self.is_spotted_time_marked() {
            self.calculate_delay();
        }
    }

    /// Toggles the spotted timestamp using `vlc_tick_now()`.
    ///
    /// If already marked, clears the spotted timestamp; otherwise marks it with the
    /// current monotonic tick. Emits `SpottedTimeChanged`, and if the heard timestamp
    /// is also marked, computes the delay via [`Self::calculate_delay`].
    ///
    /// Mirrors `DelayEstimator::markSpottedTime()`.
    pub fn mark_spotted_time(&mut self) {
        self.mark_spotted_time_at(vlc_tick_now());
    }

    /// Deterministic counterpart to [`Self::mark_spotted_time`] accepting an explicit `VlcTick`.
    pub fn mark_spotted_time_at(&mut self, now: VlcTick) {
        if self.is_spotted_time_marked() {
            self.spotted_time = VlcTime::invalid();
        } else {
            self.spotted_time = VlcTime::from_ticks(now);
        }

        self.emit(DelayEstimatorSignal::SpottedTimeChanged);

        if self.is_heard_time_marked() {
            self.calculate_delay();
        }
    }

    /// Computes `delay = heard_time - spotted_time` when both marks are valid,
    /// then clears both marks and emits `DelayChanged`, `SpottedTimeChanged`, and
    /// `HeardTimeChanged` in that order.
    ///
    /// Mirrors `DelayEstimator::calculateDelay()`.
    pub fn calculate_delay(&mut self) {
        if self.heard_time.valid() && self.spotted_time.valid() {
            self.delay = self.heard_time - self.spotted_time;
            self.emit(DelayEstimatorSignal::DelayChanged);
            self.heard_time = VlcTime::invalid();
            self.spotted_time = VlcTime::invalid();
            self.emit(DelayEstimatorSignal::SpottedTimeChanged);
            self.emit(DelayEstimatorSignal::HeardTimeChanged);
        }
    }

    /// Clears both timestamps and resets the computed delay to invalid, emitting
    /// `DelayChanged`, `SpottedTimeChanged`, and `HeardTimeChanged`.
    ///
    /// Mirrors `DelayEstimator::reset()`.
    pub fn reset(&mut self) {
        self.heard_time = VlcTime::invalid();
        self.spotted_time = VlcTime::invalid();
        self.delay = VlcDuration::invalid();
        self.emit(DelayEstimatorSignal::DelayChanged);
        self.emit(DelayEstimatorSignal::SpottedTimeChanged);
        self.emit(DelayEstimatorSignal::HeardTimeChanged);
    }

    fn emit(&mut self, signal: DelayEstimatorSignal) {
        match signal {
            DelayEstimatorSignal::HeardTimeChanged => self.signal_counts.heard_time_changed += 1,
            DelayEstimatorSignal::SpottedTimeChanged => {
                self.signal_counts.spotted_time_changed += 1
            }
            DelayEstimatorSignal::DelayChanged => self.signal_counts.delay_changed += 1,
        }
        if let Some(cb) = self.signal_callback.as_mut() {
            cb(signal);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn initial_state_and_toggle_behavior() {
        let mut est = DelayEstimator::new();
        assert!(!est.is_heard_time_marked());
        assert!(!est.is_spotted_time_marked());
        assert!(!est.get_delay().valid());

        // Mark heard, then toggle it back off before spotted is marked.
        est.mark_heard_time_at(vlc_tick_from_ms(1_000));
        assert!(est.is_heard_time_marked());
        assert!(!est.is_spotted_time_marked());
        assert!(!est.get_delay().valid());

        est.mark_heard_time_at(vlc_tick_from_ms(1_500));
        assert!(!est.is_heard_time_marked());
        assert!(!est.get_delay().valid());
        assert_eq!(est.signal_counts().heard_time_changed, 2);
        assert_eq!(est.signal_counts().delay_changed, 0);
    }

    #[test]
    fn positive_and_negative_delay_and_signal_order() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let events_clone = Arc::clone(&events);

        let mut est = DelayEstimator::new();
        est.set_signal_callback(move |sig| {
            events_clone.lock().expect("lock poisoned").push(sig);
        });

        // Spotted at 1000 ms, heard at 1250 ms => +250 ms delay.
        est.mark_spotted_time_at(vlc_tick_from_ms(1_000));
        est.mark_heard_time_at(vlc_tick_from_ms(1_250));

        assert!(est.get_delay().valid());
        assert_eq!(est.get_delay().as_milliseconds(), 250);
        assert!(!est.is_heard_time_marked());
        assert!(!est.is_spotted_time_marked());

        let recorded = events.lock().expect("lock poisoned").clone();
        assert_eq!(
            recorded,
            vec![
                DelayEstimatorSignal::SpottedTimeChanged,
                DelayEstimatorSignal::HeardTimeChanged,
                DelayEstimatorSignal::DelayChanged,
                DelayEstimatorSignal::SpottedTimeChanged,
                DelayEstimatorSignal::HeardTimeChanged,
            ]
        );

        // Heard before spotted => negative delay (-400 ms).
        est.mark_heard_time_at(vlc_tick_from_ms(2_000));
        est.mark_spotted_time_at(vlc_tick_from_ms(2_400));
        assert!(est.get_delay().valid());
        assert_eq!(est.get_delay().as_milliseconds(), -400);
        assert_eq!(est.get_delay().as_seconds(), 0);
    }

    #[test]
    fn zero_delay_remains_valid_and_reset_clears_all() {
        let mut est = DelayEstimator::new();
        let t = vlc_tick_from_ms(5_000);
        est.mark_heard_time_at(t);
        est.mark_spotted_time_at(t);

        let delay = est.get_delay();
        assert!(delay.valid());
        assert_eq!(delay.to_vlc_tick(), 0);
        assert_eq!(delay.as_milliseconds(), 0);

        est.reset();
        assert!(!est.get_delay().valid());
        assert!(!est.is_heard_time_marked());
        assert!(!est.is_spotted_time_marked());
    }

    #[test]
    fn monotonic_vlc_tick_now_completes_cycle() {
        let mut est = DelayEstimator::new();
        let now = vlc_tick_now();
        assert!(now >= VLC_TICK_0);
        assert_ne!(now, VLC_TICK_INVALID);

        est.mark_spotted_time();
        assert!(est.is_spotted_time_marked());
        est.mark_heard_time();
        assert!(!est.is_spotted_time_marked());
        assert!(!est.is_heard_time_marked());
        assert!(est.get_delay().valid());
        assert!(est.get_delay().to_vlc_tick() >= 0);
    }
}
