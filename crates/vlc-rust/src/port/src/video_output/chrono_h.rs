//! Video output frame-processing chronometer (`vout_chrono_t`).
//!
//! Pure-Rust port of `videolan/vlc` upstream `src/video_output/chrono.h`.
//!
//! Upstream provenance:
//! - File: `src/video_output/chrono.h`
//! - Copyright (C) 2009-2010 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::OnceLock;
use std::time::Instant;

use crate::prelude::*;

static PROCESS_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Returns a monotonic microsecond tick (`vlc_tick_now()`), always `>= VLC_TICK_0`
/// so it is distinct from [`VLC_TICK_INVALID`].
pub fn vlc_tick_now() -> VlcTick {
    let epoch = PROCESS_EPOCH.get_or_init(Instant::now);
    let elapsed = i64::try_from(epoch.elapsed().as_micros()).unwrap_or(i64::MAX - VLC_TICK_0);
    VLC_TICK_0.saturating_add(elapsed)
}

/// Running moving-average and mean-absolute-deviation chronometer (`vout_chrono_t`)
/// used by the video output thread to estimate render/prepare duration bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoutChrono {
    pub shift: i32,
    pub avg: VlcTick,
    pub avg_count: u32,

    pub shift_mad: i32,
    /// Mean absolute deviation of measured durations around `avg`.
    pub mad: VlcTick,
    pub mad_count: u32,

    pub start: VlcTick,
}

/// C-compatible type alias matching upstream `vout_chrono_t`.
#[allow(non_camel_case_types)]
pub type vout_chrono_t = VoutChrono;

impl Default for VoutChrono {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl VoutChrono {
    /// Creates and initializes a new chronometer with exponential window `2^shift`
    /// and an initial average estimate `avg_initial` (overwritten on the first sample).
    pub const fn new(shift: i32, avg_initial: VlcTick) -> Self {
        Self {
            shift,
            avg: avg_initial,
            avg_count: 0,
            shift_mad: shift.saturating_add(1),
            mad: 0,
            mad_count: 0,
            start: VLC_TICK_INVALID,
        }
    }

    /// Resets the chronometer in place (`vout_chrono_Init`).
    pub fn init(&mut self, shift: i32, avg_initial: VlcTick) {
        *self = Self::new(shift, avg_initial);
    }

    /// Marks the beginning of a timed section using [`vlc_tick_now`] (`vout_chrono_Start`).
    pub fn start(&mut self) {
        self.start_at(vlc_tick_now());
    }

    /// Marks the beginning of a timed section at an explicit timestamp `now`.
    pub fn start_at(&mut self, now: VlcTick) {
        self.start = now;
    }

    /// Returns whether a measurement is currently in progress.
    pub const fn is_running(&self) -> bool {
        self.start != VLC_TICK_INVALID
    }

    /// Returns the upper bound `avg + 2 * mad` (`vout_chrono_GetHigh`).
    pub const fn get_high(&self) -> VlcTick {
        self.avg.saturating_add(self.mad.saturating_mul(2))
    }

    /// Returns the non-negative lower bound `max(avg - 2 * mad, 0)` (`vout_chrono_GetLow`).
    pub const fn get_low(&self) -> VlcTick {
        let low = self.avg.saturating_sub(self.mad.saturating_mul(2));
        if low < 0 { 0 } else { low }
    }

    /// Stops the active measurement using [`vlc_tick_now`] and updates `avg` and `mad`
    /// (`vout_chrono_Stop`).
    ///
    /// # Panics
    /// Panics if [`Self::start`] (or [`Self::start_at`]) has not been called since init/last stop.
    pub fn stop(&mut self) {
        self.stop_at(vlc_tick_now());
    }

    /// Stops the active measurement at an explicit timestamp `now` and updates `avg` and `mad`.
    ///
    /// # Panics
    /// Panics if [`Self::start`] (or [`Self::start_at`]) has not been called since init/last stop.
    pub fn stop_at(&mut self, now: VlcTick) {
        assert!(
            self.start != VLC_TICK_INVALID,
            "vout_chrono_Stop called without an active start timestamp"
        );
        let _ = self.update_with_timestamp(now);
    }

    /// Fallible variant of [`Self::stop`] returning the measured duration or [`VlcError::InvalidArg`]
    /// if the chronometer was not started.
    pub fn try_stop(&mut self) -> VlcResult<VlcTick> {
        self.try_stop_at(vlc_tick_now())
    }

    /// Fallible variant of [`Self::stop_at`] returning the measured duration or
    /// [`VlcError::InvalidArg`] if the chronometer was not started.
    pub fn try_stop_at(&mut self, now: VlcTick) -> VlcResult<VlcTick> {
        if self.start == VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg(
                "vout_chrono_Stop called without an active start timestamp".to_owned(),
            ));
        }
        Ok(self.update_with_timestamp(now))
    }

    fn update_with_timestamp(&mut self, now: VlcTick) -> VlcTick {
        let duration = now - self.start;

        if self.avg_count == 0 {
            // Overwrite the arbitrary initial values with the real first sample.
            self.avg = duration;
            self.avg_count = 1;
        } else {
            // Update average only if the current point is 'valid' (< avg + 2 * mad).
            if duration < self.get_high() {
                let cap = window_cap(self.shift);
                if self.avg_count < cap {
                    self.avg_count += 1;
                }
                let count = i128::from(self.avg_count);
                self.avg =
                    (((count - 1) * i128::from(self.avg) + i128::from(duration)) / count) as VlcTick;
            }

            let abs_diff = (i128::from(duration) - i128::from(self.avg)).abs();

            // Always update the mean absolute deviation.
            let mad_cap = window_cap(self.shift_mad);
            if self.mad_count < mad_cap {
                self.mad_count += 1;
            }
            let count = i128::from(self.mad_count);
            self.mad = (((count - 1) * i128::from(self.mad) + abs_diff) / count) as VlcTick;
        }

        // Reset start sentinel for subsequent assert checks.
        self.start = VLC_TICK_INVALID;
        duration
    }
}

const fn window_cap(shift: i32) -> u32 {
    if shift < 0 {
        1
    } else if shift >= 32 {
        u32::MAX
    } else {
        1u32 << (shift as u32)
    }
}

/// Free-function wrapper mirroring `vout_chrono_Init`.
pub fn vout_chrono_init(chrono: &mut VoutChrono, shift: i32, avg_initial: VlcTick) {
    chrono.init(shift, avg_initial);
}

/// Free-function wrapper mirroring `vout_chrono_Start`.
pub fn vout_chrono_start(chrono: &mut VoutChrono) {
    chrono.start();
}

/// Free-function wrapper mirroring `vout_chrono_GetHigh`.
pub const fn vout_chrono_get_high(chrono: &VoutChrono) -> VlcTick {
    chrono.get_high()
}

/// Free-function wrapper mirroring `vout_chrono_GetLow`.
pub const fn vout_chrono_get_low(chrono: &VoutChrono) -> VlcTick {
    chrono.get_low()
}

/// Free-function wrapper mirroring `vout_chrono_Stop`.
pub fn vout_chrono_stop(chrono: &mut VoutChrono) {
    chrono.stop();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_first_sample_overwrite() {
        let mut chrono = VoutChrono::new(2, vlc_tick_from_ms(16));
        assert_eq!(chrono.shift, 2);
        assert_eq!(chrono.shift_mad, 3);
        assert_eq!(chrono.avg, vlc_tick_from_ms(16));
        assert_eq!(chrono.avg_count, 0);
        assert_eq!(chrono.mad, 0);
        assert_eq!(chrono.mad_count, 0);
        assert_eq!(chrono.start, VLC_TICK_INVALID);
        assert_eq!(vout_chrono_get_high(&chrono), vlc_tick_from_ms(16));
        assert_eq!(vout_chrono_get_low(&chrono), vlc_tick_from_ms(16));

        // First sample overwrites initial avg estimate and leaves mad at 0.
        chrono.start_at(1_000);
        assert!(chrono.is_running());
        chrono.stop_at(2_000);
        assert!(!chrono.is_running());
        assert_eq!(chrono.avg, 1_000);
        assert_eq!(chrono.avg_count, 1);
        assert_eq!(chrono.mad, 0);
        assert_eq!(chrono.mad_count, 0);
        assert_eq!(chrono.start, VLC_TICK_INVALID);
    }

    #[test]
    fn outlier_rejection_and_mad_adaptation() {
        let mut chrono = VoutChrono::default();
        vout_chrono_init(&mut chrono, 2, 5_000); // avg_cap = 4, mad_cap = 8

        // Sample 1: duration = 1000
        chrono.start_at(100);
        chrono.stop_at(1_100);
        assert_eq!(chrono.avg, 1_000);

        // Sample 2: duration = 1200 >= get_high(1000), so avg stays 1000,
        // while mad always updates: |1200 - 1000| = 200.
        chrono.start_at(2_000);
        chrono.stop_at(3_200);
        assert_eq!(chrono.avg, 1_000);
        assert_eq!(chrono.avg_count, 1);
        assert_eq!(chrono.mad, 200);
        assert_eq!(chrono.mad_count, 1);
        assert_eq!(chrono.get_high(), 1_400);
        assert_eq!(chrono.get_low(), 600);

        // Sample 3: duration = 1200 < get_high(1400), so avg updates to (1*1000 + 1200)/2 = 1100
        // and mad updates to (1*200 + |1200 - 1100|)/2 = 150.
        chrono.start_at(4_000);
        chrono.stop_at(5_200);
        assert_eq!(chrono.avg, 1_100);
        assert_eq!(chrono.avg_count, 2);
        assert_eq!(chrono.mad, 150);
        assert_eq!(chrono.mad_count, 2);
    }

    #[test]
    fn get_low_clamps_to_zero_and_window_caps() {
        let mut chrono = VoutChrono::new(1, 0); // avg_cap = 2, mad_cap = 4
        chrono.start_at(10);
        chrono.stop_at(110); // avg = 100, count = 1

        chrono.start_at(200);
        chrono.stop_at(400); // outlier 200 >= 100; avg = 100, mad = 100
        // 100 - 2 * 100 = -100 -> clamped to 0
        assert_eq!(chrono.get_low(), 0);

        // Feed in-bounds samples to verify avg_count saturates at 2^shift = 2.
        for _ in 0..4 {
            chrono.start_at(1_000);
            chrono.stop_at(1_200); // < get_high(300)
        }
        assert_eq!(chrono.avg_count, 2);
        assert_eq!(chrono.mad_count, 4);
    }

    #[test]
    fn live_clock_and_stop_without_start_error() {
        let mut chrono = VoutChrono::new(2, 1_000);
        assert!(chrono.try_stop().is_err());

        vout_chrono_start(&mut chrono);
        assert!(chrono.is_running());
        assert!(chrono.start >= VLC_TICK_0);
        vout_chrono_stop(&mut chrono);
        assert!(!chrono.is_running());
        assert_eq!(chrono.avg_count, 1);
        assert!(chrono.avg >= 0);
    }
}
