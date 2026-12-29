//! Pure-Rust port of `videolan/vlc` `src/clock/clock_internal.h`
//! (Clock internal functions: long-term moving average `average_t` and
//! `clock_point_t` stream/system tick pair).
//!
//! Upstream provenance:
//! - File: `src/clock/clock_internal.h` (with implementation semantics from `src/clock/clock_internal.c`)
//! - Copyright (C) 2018 VLC authors and VideoLAN
//! - Authors: Christophe Massiot <massiot@via.ecp.fr>,
//!            Laurent Aimar <fenrir@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Long-term moving average state (`average_t`).
///
/// Tracks an incrementally updated moving average over up to `range` samples.
/// During warm-up (`count < range`), it computes the exact arithmetic mean of
/// the first `count` samples; once `count == range`, each update computes
/// `(previous_average * (range - 1) + new_value) / range`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Average {
    /// The average value (`value`).
    pub value: f64,
    /// The number of samples evaluated (`count`).
    pub count: i32,
    /// The maximum range of samples over which the average is calculated (`range`).
    pub range: i32,
}

/// C-compatible alias for [`Average`].
#[allow(non_camel_case_types)]
pub type average_t = Average;

impl Average {
    /// Creates and initializes a new [`Average`] with the given sample `range`
    /// (`AvgInit`).
    pub fn new(range: i32) -> Self {
        let mut avg = Self::default();
        avg.init(range);
        avg
    }

    /// Initializes the moving average with `range` and resets its state (`AvgInit`).
    pub fn init(&mut self, range: i32) {
        self.range = range;
        self.reset();
    }

    /// Cleans up the moving average (`AvgClean`).
    ///
    /// No-op in pure Rust as `Average` owns no external resources.
    pub fn clean(&mut self) {}

    /// Resets the average value to `0.0` and sample count to `0` (`AvgReset`).
    pub fn reset(&mut self) {
        self.value = 0.0;
        self.count = 0;
    }

    /// Sets the average to `value` and marks the window as full (`count = range`)
    /// (`AvgResetAndFill`).
    pub fn reset_and_fill(&mut self, value: f64) {
        self.value = value;
        self.count = self.range;
    }

    /// Updates the moving average with a new sample (`AvgUpdate`).
    ///
    /// Calculates `(previous_average * (range - 1) + new_value) / range` once
    /// `count >= range`, or `(previous_average * count + new_value) / (count + 1)`
    /// while warming up (`count < range`).
    pub fn update(&mut self, value: f64) {
        if self.range <= 0 {
            return;
        }
        let average_weight: i32;
        let divider: i32;
        if self.count < self.range {
            average_weight = self.count;
            self.count = self.count.saturating_add(1);
            divider = self.count;
        } else {
            average_weight = self.range - 1;
            divider = self.range;
        }
        if divider <= 0 {
            return;
        }

        let tmp = f64::from(average_weight) * self.value + value;
        self.value = tmp / f64::from(divider);
    }

    /// Returns the current moving average value (`AvgGet`).
    pub fn get(&self) -> f64 {
        self.value
    }

    /// Rescales the moving average to a new sample `range` (`AvgRescale`).
    pub fn rescale(&mut self, range: i32) {
        if range <= 0 {
            self.range = range;
            self.value = 0.0;
            return;
        }
        let tmp = self.value * f64::from(self.range);
        self.range = range;
        self.value = tmp / f64::from(self.range);
    }
}

/// Initializes an [`average_t`] with `range` (`AvgInit`).
#[allow(non_snake_case)]
pub fn AvgInit(avg: &mut average_t, range: i32) {
    avg.init(range);
}

/// Cleans up an [`average_t`] (`AvgClean`).
#[allow(non_snake_case)]
pub fn AvgClean(avg: &mut average_t) {
    avg.clean();
}

/// Resets an [`average_t`] (`AvgReset`).
#[allow(non_snake_case)]
pub fn AvgReset(avg: &mut average_t) {
    avg.reset();
}

/// Resets an [`average_t`] and fills its window with `value` (`AvgResetAndFill`).
#[allow(non_snake_case)]
pub fn AvgResetAndFill(avg: &mut average_t, value: f64) {
    avg.reset_and_fill(value);
}

/// Updates an [`average_t`] with a new sample `value` (`AvgUpdate`).
#[allow(non_snake_case)]
pub fn AvgUpdate(avg: &mut average_t, value: f64) {
    avg.update(value);
}

/// Returns the current average value from an [`average_t`] (`AvgGet`).
#[allow(non_snake_case)]
pub fn AvgGet(avg: &average_t) -> f64 {
    avg.get()
}

/// Rescales an [`average_t`] to a new `range` (`AvgRescale`).
#[allow(non_snake_case)]
pub fn AvgRescale(avg: &mut average_t, range: i32) {
    avg.rescale(range);
}

/// Synchronization point pairing a system clock tick with a stream tick
/// (`clock_point_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ClockPoint {
    pub system: VlcTick,
    pub stream: VlcTick,
}

/// C-compatible alias for [`ClockPoint`].
#[allow(non_camel_case_types)]
pub type clock_point_t = ClockPoint;

impl ClockPoint {
    /// Creates a [`ClockPoint`] from `system` and `stream` ticks (`clock_point_Create`).
    pub const fn new(system: VlcTick, stream: VlcTick) -> Self {
        Self { system, stream }
    }

    /// Alias for [`ClockPoint::new`] matching `clock_point_Create`.
    pub const fn create(system: VlcTick, stream: VlcTick) -> Self {
        Self { system, stream }
    }
}

/// Creates a [`clock_point_t`] from `system` and `stream` ticks (`clock_point_Create`).
#[allow(non_snake_case)]
pub const fn clock_point_Create(system: VlcTick, stream: VlcTick) -> clock_point_t {
    ClockPoint::create(system, stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_avg_init_warmup_and_moving_average() {
        let mut avg = Average::default();
        AvgInit(&mut avg, 4);
        assert_eq!(avg.range, 4);
        assert_eq!(avg.count, 0);
        assert!((AvgGet(&avg) - 0.0).abs() < 1e-12);

        // Warm-up phase: exact mean of samples seen so far.
        AvgUpdate(&mut avg, 10.0);
        assert_eq!(avg.count, 1);
        assert!((AvgGet(&avg) - 10.0).abs() < 1e-12);

        AvgUpdate(&mut avg, 20.0);
        assert_eq!(avg.count, 2);
        assert!((AvgGet(&avg) - 15.0).abs() < 1e-12);

        AvgUpdate(&mut avg, 30.0);
        assert_eq!(avg.count, 3);
        assert!((AvgGet(&avg) - 20.0).abs() < 1e-12);

        AvgUpdate(&mut avg, 40.0);
        assert_eq!(avg.count, 4);
        assert!((AvgGet(&avg) - 25.0).abs() < 1e-12);

        // Steady-state phase: (25 * 3 + 45) / 4 = 30.0.
        AvgUpdate(&mut avg, 45.0);
        assert_eq!(avg.count, 4);
        assert!((AvgGet(&avg) - 30.0).abs() < 1e-12);
    }

    #[test]
    fn test_avg_reset_fill_rescale_and_clean() {
        let mut avg = Average::new(10);
        AvgResetAndFill(&mut avg, 5.0);
        assert_eq!(avg.count, 10);
        assert!((AvgGet(&avg) - 5.0).abs() < 1e-12);

        // Rescale from range 10 to range 20: 5.0 * 10 / 20 = 2.5.
        AvgRescale(&mut avg, 20);
        assert_eq!(avg.range, 20);
        assert!((AvgGet(&avg) - 2.5).abs() < 1e-12);

        AvgReset(&mut avg);
        assert_eq!(avg.count, 0);
        assert!((AvgGet(&avg) - 0.0).abs() < 1e-12);

        AvgClean(&mut avg);
    }

    #[test]
    fn test_avg_non_positive_range_guard() {
        let mut avg = Average::new(0);
        AvgUpdate(&mut avg, 42.0);
        assert_eq!(avg.count, 0);
        assert!((AvgGet(&avg) - 0.0).abs() < 1e-12);

        AvgResetAndFill(&mut avg, 12.0);
        AvgRescale(&mut avg, 0);
        assert_eq!(avg.range, 0);
        assert!((AvgGet(&avg) - 0.0).abs() < 1e-12);
    }

    #[test]
    fn test_clock_point_create() {
        let sys = vlc_tick_from_sec(2);
        let strm = VLC_TICK_0 + CLOCK_FREQ;
        let pt = clock_point_Create(sys, strm);
        assert_eq!(pt.system, 2 * CLOCK_FREQ);
        assert_eq!(pt.stream, 1 + CLOCK_FREQ);
        assert_eq!(pt, ClockPoint::new(sys, strm));

        let def = ClockPoint::default();
        assert_eq!(def.system, VLC_TICK_INVALID);
        assert_eq!(def.stream, VLC_TICK_INVALID);
    }
}
