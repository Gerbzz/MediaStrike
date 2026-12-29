//! Pure-Rust port of `videolan/vlc` `src/clock/clock_internal.c` (with internal
//! types from `src/clock/clock_internal.h`).
//!
//! Original C copyright:
//! Copyright (C) 2018 VLC authors and VideoLAN
//! Authors: Christophe Massiot <massiot@via.ecp.fr>
//!          Laurent Aimar <fenrir _AT_ videolan _DOT_ org>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Long-term moving average state (`average_t` in `clock_internal.h`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Average {
    /// The current average value.
    pub value: f64,
    /// The number of samples evaluated so far (clamped at `range` once saturated).
    pub count: i32,
    /// The maximum sample window range over which the moving average is calculated.
    pub range: i32,
}

impl Average {
    /// Creates and initializes a new `Average` with the given window `range`
    /// (mirrors `AvgInit`).
    pub fn new(range: i32) -> Self {
        let mut avg = Self {
            value: 0.0,
            count: 0,
            range: 0,
        };
        avg_init(&mut avg, range);
        avg
    }

    /// Initializes the moving average with `range` and resets its state.
    pub fn init(&mut self, range: i32) {
        avg_init(self, range);
    }

    /// Releases resources associated with the moving average (no-op).
    pub fn clean(&mut self) {
        avg_clean(self);
    }

    /// Resets the accumulated average value and sample count to zero.
    pub fn reset(&mut self) {
        avg_reset(self);
    }

    /// Resets the moving average to `value` and marks the sample window full.
    pub fn reset_and_fill(&mut self, value: f64) {
        avg_reset_and_fill(self, value);
    }

    /// Incorporates a new sample `value` into the moving average.
    pub fn update(&mut self, value: f64) {
        avg_update(self, value);
    }

    /// Returns the current moving average value.
    pub fn get(&self) -> f64 {
        avg_get(self)
    }

    /// Rescales the moving average for a new `range` while preserving the weighted sum.
    pub fn rescale(&mut self, range: i32) {
        avg_rescale(self, range);
    }
}

/// Initializes `avg` with the given `range` and resets it (`AvgInit`).
pub fn avg_init(avg: &mut Average, range: i32) {
    avg.range = range;
    avg_reset(avg);
}

/// Cleans up `avg` (`AvgClean`).
pub fn avg_clean(avg: &mut Average) {
    let _ = avg;
}

/// Resets `avg` value to `0.0` and count to `0` (`AvgReset`).
pub fn avg_reset(avg: &mut Average) {
    avg.value = 0.0;
    avg.count = 0;
}

/// Sets `avg` value to `value` and fills `count` to `avg.range` (`AvgResetAndFill`).
pub fn avg_reset_and_fill(avg: &mut Average, value: f64) {
    avg.value = value;
    avg.count = avg.range;
}

/// Updates `avg` with a new sample `value` (`AvgUpdate`).
///
/// While `avg.count < avg.range`, computes the exact cumulative mean over the
/// samples seen so far. Once `avg.count >= avg.range`, computes the exponential
/// moving average `(previous_average * (range - 1) + value) / range`.
pub fn avg_update(avg: &mut Average, value: f64) {
    const NEW_VALUE_WEIGHT: i32 = 1;
    let (average_weight, divider) = if avg.count < avg.range {
        let weight = avg.count;
        avg.count += 1;
        (weight, avg.count)
    } else {
        (avg.range - 1, avg.range)
    };

    let tmp = (average_weight as f64) * avg.value + (NEW_VALUE_WEIGHT as f64) * value;
    avg.value = tmp / (divider as f64);
}

/// Returns the current moving average value (`AvgGet`).
pub fn avg_get(avg: &Average) -> f64 {
    avg.value
}

/// Rescales `avg` to a new `range` (`AvgRescale`).
pub fn avg_rescale(avg: &mut Average, range: i32) {
    let tmp = avg.value * (avg.range as f64);

    avg.range = range;
    avg.value = tmp / (avg.range as f64);
}

/// Paired system and stream timestamps (`clock_point_t` in `clock_internal.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ClockPoint {
    pub system: VlcTick,
    pub stream: VlcTick,
}

impl ClockPoint {
    /// Constructs a new `ClockPoint` from `system` and `stream` ticks.
    pub const fn new(system: VlcTick, stream: VlcTick) -> Self {
        Self { system, stream }
    }
}

/// Constructs a `ClockPoint` (`clock_point_Create` in `clock_internal.h`).
pub const fn clock_point_create(system: VlcTick, stream: VlcTick) -> ClockPoint {
    ClockPoint { system, stream }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_reset_and_fill() {
        let mut avg = Average::default();
        avg_init(&mut avg, 8);
        assert_eq!(avg.range, 8);
        assert_eq!(avg.count, 0);
        assert_eq!(avg_get(&avg), 0.0);

        avg_reset_and_fill(&mut avg, 42.5);
        assert_eq!(avg.count, 8);
        assert_eq!(avg_get(&avg), 42.5);

        avg_reset(&mut avg);
        assert_eq!(avg.count, 0);
        assert_eq!(avg_get(&avg), 0.0);

        avg_clean(&mut avg);
    }

    #[test]
    fn update_warmup_and_steady_state() {
        let mut avg = Average::new(4);

        avg_update(&mut avg, 10.0);
        assert_eq!(avg.count, 1);
        assert!((avg_get(&avg) - 10.0).abs() < 1e-12);

        avg_update(&mut avg, 20.0);
        assert_eq!(avg.count, 2);
        assert!((avg_get(&avg) - 15.0).abs() < 1e-12);

        avg_update(&mut avg, 30.0);
        assert_eq!(avg.count, 3);
        assert!((avg_get(&avg) - 20.0).abs() < 1e-12);

        avg_update(&mut avg, 40.0);
        assert_eq!(avg.count, 4);
        assert!((avg_get(&avg) - 25.0).abs() < 1e-12);

        // Steady-state EMA step: (25.0 * 3 + 65.0) / 4 = 35.0
        avg_update(&mut avg, 65.0);
        assert_eq!(avg.count, 4);
        assert!((avg_get(&avg) - 35.0).abs() < 1e-12);
    }

    #[test]
    fn rescale_preserves_weighted_total() {
        let mut avg = Average::new(4);
        avg.reset_and_fill(10.0);
        avg.rescale(8);
        assert_eq!(avg.range, 8);
        assert!((avg.get() - 5.0).abs() < 1e-12);

        avg.rescale(2);
        assert_eq!(avg.range, 2);
        assert!((avg.get() - 20.0).abs() < 1e-12);
    }

    #[test]
    fn clock_point_construction() {
        let pt = clock_point_create(VLC_TICK_0 + 1_000, VLC_TICK_0 + 2_000);
        assert_eq!(pt.system, 1_001);
        assert_eq!(pt.stream, 2_001);
        assert_eq!(pt, ClockPoint::new(1_001, 2_001));
    }
}
