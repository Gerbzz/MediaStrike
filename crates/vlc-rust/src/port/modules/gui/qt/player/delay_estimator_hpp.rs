//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/player/delay_estimator.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/player/delay_estimator.hpp`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later tree)
//!
//! Provides `DelayEstimator`, a UI/player helper that records timestamps for
//! when an audio cue is heard (`mark_heard_time`) and when the corresponding
//! visual cue is spotted (`mark_spotted_time`), then computes the signed A/V
//! delay (`m_heard_time - m_spotted_time`) as a `VLCDuration`.

use std::ops::Sub;
use std::sync::OnceLock;
use std::time::Instant;

use crate::prelude::*;

static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Returns a monotonic `VlcTick` timestamp (`>= VLC_TICK_0`), mirroring `vlc_tick_now()`.
pub fn vlc_tick_now() -> VlcTick {
    let epoch = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let elapsed_us = i64::try_from(epoch.elapsed().as_micros()).unwrap_or(i64::MAX);
    VLC_TICK_0.saturating_add(elapsed_us)
}

/// Duration wrapper mirroring Qt GUI `VLCDuration` (`modules/gui/qt/util/vlctick.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VLCDuration {
    m_ticks: VlcTick,
    m_valid: bool,
}

impl Default for VLCDuration {
    fn default() -> Self {
        Self::invalid()
    }
}

impl VLCDuration {
    /// Constructs an invalid, unset duration.
    pub const fn invalid() -> Self {
        Self {
            m_ticks: 0,
            m_valid: false,
        }
    }

    /// Constructs a valid duration from raw `VlcTick` microseconds.
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self {
            m_ticks: ticks,
            m_valid: true,
        }
    }

    /// Constructs a valid duration from milliseconds.
    pub const fn from_ms(ms: i64) -> Self {
        Self::from_ticks(vlc_tick_from_ms(ms))
    }

    /// Returns whether this duration holds a valid value.
    pub const fn valid(&self) -> bool {
        self.m_valid
    }

    /// Returns the underlying `VlcTick` count in microseconds.
    pub const fn to_vlc_tick(&self) -> VlcTick {
        self.m_ticks
    }

    /// Converts the duration to whole milliseconds (truncated toward zero).
    pub const fn as_milliseconds(&self) -> i64 {
        ms_from_vlc_tick(self.m_ticks)
    }

    /// Converts the duration to whole seconds (truncated toward zero).
    pub const fn as_seconds(&self) -> i64 {
        sec_from_vlc_tick(self.m_ticks)
    }
}

/// Timestamp wrapper mirroring Qt GUI `VLCTime` (`modules/gui/qt/util/vlctick.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VLCTime {
    m_ticks: VlcTick,
}

impl Default for VLCTime {
    fn default() -> Self {
        Self::invalid()
    }
}

impl VLCTime {
    /// Constructs an invalid (`VLC_TICK_INVALID`) timestamp.
    pub const fn invalid() -> Self {
        Self {
            m_ticks: VLC_TICK_INVALID,
        }
    }

    /// Constructs a timestamp from a `VlcTick` value.
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { m_ticks: ticks }
    }

    /// Returns `true` when the timestamp is not `VLC_TICK_INVALID`.
    pub const fn valid(&self) -> bool {
        self.m_ticks != VLC_TICK_INVALID
    }

    /// Returns the underlying `VlcTick` value.
    pub const fn to_vlc_tick(&self) -> VlcTick {
        self.m_ticks
    }
}

impl Sub for VLCTime {
    type Output = VLCDuration;

    fn sub(self, rhs: Self) -> Self::Output {
        VLCDuration::from_ticks(self.m_ticks.saturating_sub(rhs.m_ticks))
    }
}

/// Signals emitted by `DelayEstimator`, corresponding to the Qt `signals:` block.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DelayEstimatorSignal {
    HeardTimeChanged,
    SpottedTimeChanged,
    DelayChanged,
}

/// Audio/video sync delay estimator ported from `DelayEstimator` (`delay_estimator.hpp`).
///
/// Tracks two user-marked timestamps (`m_heard_time` and `m_spotted_time`).
/// Marking either timestamp when already marked clears it; once both are marked,
/// `calculate_delay` computes `m_heard_time - m_spotted_time` and clears both marks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DelayEstimator {
    m_heard_time: VLCTime,
    m_spotted_time: VLCTime,
    m_delay: VLCDuration,
    emitted_signals: Vec<DelayEstimatorSignal>,
}

impl DelayEstimator {
    /// Creates a new `DelayEstimator` with unmarked timestamps and an invalid delay.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if the heard timestamp is currently marked.
    pub const fn is_heard_time_marked(&self) -> bool {
        self.m_heard_time.valid()
    }

    /// Returns `true` if the spotted timestamp is currently marked.
    pub const fn is_spotted_time_marked(&self) -> bool {
        self.m_spotted_time.valid()
    }

    /// Returns the most recently calculated delay duration.
    pub const fn get_delay(&self) -> VLCDuration {
        self.m_delay
    }

    /// Returns the signals emitted since creation or the last `drain_signals` call.
    pub fn pending_signals(&self) -> &[DelayEstimatorSignal] {
        &self.emitted_signals
    }

    /// Drains and returns all queued signals in emission order.
    pub fn drain_signals(&mut self) -> Vec<DelayEstimatorSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    /// Computes `m_delay = m_heard_time - m_spotted_time` when both marks are valid,
    /// clears both marks, and emits `DelayChanged`, `SpottedTimeChanged`, and `HeardTimeChanged`.
    pub fn calculate_delay(&mut self) {
        if self.m_heard_time.valid() && self.m_spotted_time.valid() {
            self.m_delay = self.m_heard_time - self.m_spotted_time;
            self.emit(DelayEstimatorSignal::DelayChanged);
            self.m_heard_time = VLCTime::invalid();
            self.m_spotted_time = VLCTime::invalid();
            self.emit(DelayEstimatorSignal::SpottedTimeChanged);
            self.emit(DelayEstimatorSignal::HeardTimeChanged);
        }
    }

    /// Toggles the heard timestamp using the monotonic VLC clock, emitting `HeardTimeChanged`,
    /// and triggers `calculate_delay` if the spotted timestamp is already marked.
    pub fn mark_heard_time(&mut self) {
        self.mark_heard_time_at(vlc_tick_now());
    }

    /// Deterministic variant of `mark_heard_time` using an explicit `VlcTick` timestamp.
    pub fn mark_heard_time_at(&mut self, now: VlcTick) {
        if self.is_heard_time_marked() {
            self.m_heard_time = VLCTime::invalid();
        } else {
            self.m_heard_time = VLCTime::from_ticks(now);
        }
        self.emit(DelayEstimatorSignal::HeardTimeChanged);

        if self.is_spotted_time_marked() {
            self.calculate_delay();
        }
    }

    /// Toggles the spotted timestamp using the monotonic VLC clock, emitting `SpottedTimeChanged`,
    /// and triggers `calculate_delay` if the heard timestamp is already marked.
    pub fn mark_spotted_time(&mut self) {
        self.mark_spotted_time_at(vlc_tick_now());
    }

    /// Deterministic variant of `mark_spotted_time` using an explicit `VlcTick` timestamp.
    pub fn mark_spotted_time_at(&mut self, now: VlcTick) {
        if self.is_spotted_time_marked() {
            self.m_spotted_time = VLCTime::invalid();
        } else {
            self.m_spotted_time = VLCTime::from_ticks(now);
        }
        self.emit(DelayEstimatorSignal::SpottedTimeChanged);

        if self.is_heard_time_marked() {
            self.calculate_delay();
        }
    }

    /// Clears both timestamps and the computed delay, emitting `DelayChanged`,
    /// `SpottedTimeChanged`, and `HeardTimeChanged`.
    pub fn reset(&mut self) {
        self.m_heard_time = VLCTime::invalid();
        self.m_spotted_time = VLCTime::invalid();
        self.m_delay = VLCDuration::invalid();
        self.emit(DelayEstimatorSignal::DelayChanged);
        self.emit(DelayEstimatorSignal::SpottedTimeChanged);
        self.emit(DelayEstimatorSignal::HeardTimeChanged);
    }

    fn emit(&mut self, signal: DelayEstimatorSignal) {
        self.emitted_signals.push(signal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_and_toggle_marks() {
        let mut estimator = DelayEstimator::new();
        assert!(!estimator.is_heard_time_marked());
        assert!(!estimator.is_spotted_time_marked());
        assert!(!estimator.get_delay().valid());

        let t0 = VLC_TICK_0 + vlc_tick_from_ms(100);
        estimator.mark_heard_time_at(t0);
        assert!(estimator.is_heard_time_marked());
        assert!(!estimator.is_spotted_time_marked());

        // Calling mark_heard_time again while marked clears it instead of overwriting.
        estimator.mark_heard_time_at(t0 + vlc_tick_from_ms(50));
        assert!(!estimator.is_heard_time_marked());
        assert!(!estimator.get_delay().valid());
        assert_eq!(
            estimator.drain_signals(),
            vec![
                DelayEstimatorSignal::HeardTimeChanged,
                DelayEstimatorSignal::HeardTimeChanged,
            ]
        );
    }

    #[test]
    fn positive_and_negative_delay_calculation() {
        let mut estimator = DelayEstimator::new();

        // Spotted at 1000 ms, heard at 1250 ms -> +250 ms delay.
        estimator.mark_spotted_time_at(VLC_TICK_0 + vlc_tick_from_ms(1_000));
        estimator.mark_heard_time_at(VLC_TICK_0 + vlc_tick_from_ms(1_250));

        assert!(!estimator.is_heard_time_marked());
        assert!(!estimator.is_spotted_time_marked());
        let delay = estimator.get_delay();
        assert!(delay.valid());
        assert_eq!(delay.as_milliseconds(), 250);
        assert_eq!(
            estimator.drain_signals(),
            vec![
                DelayEstimatorSignal::SpottedTimeChanged,
                DelayEstimatorSignal::HeardTimeChanged,
                DelayEstimatorSignal::DelayChanged,
                DelayEstimatorSignal::SpottedTimeChanged,
                DelayEstimatorSignal::HeardTimeChanged,
            ]
        );

        // Heard at 2000 ms, spotted at 2400 ms -> -400 ms delay.
        estimator.mark_heard_time_at(VLC_TICK_0 + vlc_tick_from_ms(2_000));
        estimator.mark_spotted_time_at(VLC_TICK_0 + vlc_tick_from_ms(2_400));

        let neg_delay = estimator.get_delay();
        assert!(neg_delay.valid());
        assert_eq!(neg_delay.as_milliseconds(), -400);
    }

    #[test]
    fn reset_clears_marks_and_delay_and_emits_signals() {
        let mut estimator = DelayEstimator::new();
        estimator.mark_heard_time_at(VLC_TICK_0 + vlc_tick_from_sec(1));
        estimator.mark_spotted_time_at(VLC_TICK_0 + vlc_tick_from_sec(2));
        assert!(estimator.get_delay().valid());
        assert_eq!(estimator.get_delay().as_seconds(), -1);
        estimator.drain_signals();

        estimator.mark_spotted_time();
        assert!(estimator.is_spotted_time_marked());
        estimator.drain_signals();

        estimator.reset();
        assert!(!estimator.is_heard_time_marked());
        assert!(!estimator.is_spotted_time_marked());
        assert!(!estimator.get_delay().valid());
        assert_eq!(
            estimator.drain_signals(),
            vec![
                DelayEstimatorSignal::DelayChanged,
                DelayEstimatorSignal::SpottedTimeChanged,
                DelayEstimatorSignal::HeardTimeChanged,
            ]
        );
    }
}
