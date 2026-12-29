//! Pure-Rust port of `videolan/vlc` `src/input/stats.c` (Statistics handling).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `src/input/stats.c` (along with the associated
//!   internal types from `src/input/input_internal.h` and `include/vlc_input_item.h`).
//! - Copyright (C) 2006 VLC authors and VideoLAN
//! - Authors: Clément Stenac <zorglub@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use crate::prelude::*;

/// Minimum interval between consecutive rate samples (`VLC_TICK_FROM_SEC(1)`).
pub const INPUT_RATE_SAMPLE_INTERVAL: VlcTick = vlc_tick_from_sec(1);

static TICK_ORIGIN: OnceLock<Instant> = OnceLock::new();

/// Returns a monotonic microsecond timestamp in VLC ticks (`vlc_tick_now()`),
/// guaranteed to be `>= VLC_TICK_0` (never `VLC_TICK_INVALID`).
pub fn vlc_tick_now() -> VlcTick {
    let origin = TICK_ORIGIN.get_or_init(Instant::now);
    let elapsed_us = i64::try_from(origin.elapsed().as_micros()).unwrap_or(i64::MAX);
    VLC_TICK_0.saturating_add(elapsed_us)
}

/// Single timestamped sample inside [`InputRate`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct InputRateSample {
    pub value: u64,
    pub date: VlcTick,
}

impl Default for InputRateSample {
    fn default() -> Self {
        Self {
            value: 0,
            date: VLC_TICK_INVALID,
        }
    }
}

/// Inner state protected by the [`InputRate`] mutex (`input_rate_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputRateState {
    pub updates: u64,
    pub value: u64,
    pub samples: [InputRateSample; 2],
}

impl Default for InputRateState {
    fn default() -> Self {
        Self {
            updates: 0,
            value: 0,
            samples: [InputRateSample::default(), InputRateSample::default()],
        }
    }
}

/// Computes the instantaneous rate in units per VLC tick (microsecond) from a
/// pair of rate samples (`stats_GetRate`).
fn stats_get_rate(rate: &InputRateState) -> f32 {
    if rate.samples[1].date == VLC_TICK_INVALID {
        return 0.0;
    }

    let dt = rate.samples[0].date.saturating_sub(rate.samples[1].date);
    if dt <= 0 {
        return 0.0;
    }

    let dv = rate.samples[0].value.wrapping_sub(rate.samples[1].value);
    (dv as f32) / (dt as f32)
}

/// Thread-safe byte/packet rate counter (`input_rate_t`).
#[derive(Debug)]
pub struct InputRate {
    inner: Mutex<InputRateState>,
}

/// C-compatible alias for [`InputRate`].
pub type input_rate_t = InputRate;

impl Default for InputRate {
    fn default() -> Self {
        Self::new()
    }
}

impl InputRate {
    /// Creates an initialized rate counter (`input_rate_Init`).
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(InputRateState::default()),
        }
    }

    /// Resets the counter to its initial state (`input_rate_Init`).
    pub fn init(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        *guard = InputRateState::default();
    }

    /// Aggregates `val` into the counter using `vlc_tick_now()` (`input_rate_Add`).
    pub fn add(&self, val: u64) {
        self.add_at(val, vlc_tick_now());
    }

    /// Aggregates `val` into the counter at an explicit monotonic timestamp `now`.
    ///
    /// Samples arriving less than `INPUT_RATE_SAMPLE_INTERVAL` (1 second) after
    /// the most recent recorded sample still increment `updates` and `value`,
    /// without shifting the 2-slot sample window.
    pub fn add_at(&self, val: u64, now: VlcTick) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.updates = guard.updates.wrapping_add(1);
        guard.value = guard.value.wrapping_add(val);

        if guard.samples[0].date != VLC_TICK_INVALID
            && now.saturating_sub(guard.samples[0].date) < INPUT_RATE_SAMPLE_INTERVAL
        {
            return;
        }

        guard.samples[1] = guard.samples[0];
        guard.samples[0].value = guard.value;
        guard.samples[0].date = now;
    }

    /// Returns the current rate (`stats_GetRate`).
    pub fn rate(&self) -> f32 {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        stats_get_rate(&guard)
    }

    /// Atomically reads `(updates, value, rate)`.
    pub fn snapshot(&self) -> (u64, u64, f32) {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        (guard.updates, guard.value, stats_get_rate(&guard))
    }
}

/// Snapshot of computed input statistics (`struct input_stats_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct InputStatsSnapshot {
    /* Input */
    pub i_read_packets: u64,
    pub i_read_bytes: u64,
    pub f_input_bitrate: f32,

    /* Demux */
    pub i_demux_read_packets: u64,
    pub i_demux_read_bytes: u64,
    pub f_demux_bitrate: f32,
    pub i_demux_corrupted: u64,
    pub i_demux_discontinuity: u64,

    /* Decoders */
    pub i_decoded_audio: u64,
    pub i_decoded_video: u64,

    /* Vout */
    pub i_displayed_pictures: u64,
    pub i_late_pictures: u64,
    pub i_lost_pictures: u64,

    /* Aout */
    pub i_played_abuffers: u64,
    pub i_lost_abuffers: u64,
}

/// C-compatible alias for [`InputStatsSnapshot`].
pub type input_stats_t = InputStatsSnapshot;

/// Live input statistics accumulator (`struct input_stats`).
#[derive(Debug, Default)]
pub struct InputStats {
    pub input_bitrate: InputRate,
    pub demux_bitrate: InputRate,
    pub demux_corrupted: AtomicU64,
    pub demux_discontinuity: AtomicU64,
    pub decoded_audio: AtomicU64,
    pub decoded_video: AtomicU64,
    pub played_abuffers: AtomicU64,
    pub lost_abuffers: AtomicU64,
    pub displayed_pictures: AtomicU64,
    pub late_pictures: AtomicU64,
    pub lost_pictures: AtomicU64,
}

/// C-compatible alias for [`InputStats`].
pub type input_stats = InputStats;

impl InputStats {
    /// Allocates and initializes a new [`InputStats`] (`input_stats_Create`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Computes a consistent snapshot into `st` (`input_stats_Compute`).
    pub fn compute_into(&self, st: &mut InputStatsSnapshot) {
        /* Input */
        let (read_packets, read_bytes, input_bitrate) = self.input_bitrate.snapshot();
        st.i_read_packets = read_packets;
        st.i_read_bytes = read_bytes;
        st.f_input_bitrate = input_bitrate;

        /* Demux */
        let (_, demux_read_bytes, demux_bitrate) = self.demux_bitrate.snapshot();
        st.i_demux_read_bytes = demux_read_bytes;
        st.f_demux_bitrate = demux_bitrate;
        st.i_demux_corrupted = self.demux_corrupted.load(Ordering::Relaxed);
        st.i_demux_discontinuity = self.demux_discontinuity.load(Ordering::Relaxed);

        /* Aout */
        st.i_decoded_audio = self.decoded_audio.load(Ordering::Relaxed);
        st.i_played_abuffers = self.played_abuffers.load(Ordering::Relaxed);
        st.i_lost_abuffers = self.lost_abuffers.load(Ordering::Relaxed);

        /* Vouts */
        st.i_decoded_video = self.decoded_video.load(Ordering::Relaxed);
        st.i_displayed_pictures = self.displayed_pictures.load(Ordering::Relaxed);
        st.i_late_pictures = self.late_pictures.load(Ordering::Relaxed);
        st.i_lost_pictures = self.lost_pictures.load(Ordering::Relaxed);
    }

    /// Computes and returns a fresh [`InputStatsSnapshot`].
    pub fn compute(&self) -> InputStatsSnapshot {
        let mut st = InputStatsSnapshot::default();
        self.compute_into(&mut st);
        st
    }
}

/// Initializes an [`InputRate`] counter (`input_rate_Init`).
pub fn input_rate_Init(rate: &mut InputRate) {
    rate.init();
}

/// Allocates and initializes a boxed [`InputStats`] instance (`input_stats_Create`).
pub fn input_stats_Create() -> Box<InputStats> {
    Box::new(InputStats::new())
}

/// Destroys a boxed [`InputStats`] instance (`input_stats_Destroy`).
pub fn input_stats_Destroy(_stats: Box<InputStats>) {}

/// Populates `st` from `stats` (`input_stats_Compute`).
pub fn input_stats_Compute(stats: &InputStats, st: &mut InputStatsSnapshot) {
    stats.compute_into(st);
}

/// Updates a rate counter with `val` using the current monotonic clock (`input_rate_Add`).
pub fn input_rate_Add(counter: &InputRate, val: u64) {
    counter.add(val);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_requires_two_samples_separated_by_one_second() {
        let rate = InputRate::new();
        assert_eq!(rate.rate(), 0.0);

        // First sample seeds samples[0], leaving samples[1] invalid -> rate stays 0.0.
        let t0 = vlc_tick_from_sec(10);
        rate.add_at(512, t0);
        assert_eq!(rate.snapshot(), (1, 512, 0.0));

        // Update within 1 second aggregates updates/bytes without shifting samples.
        rate.add_at(1024, t0 + vlc_tick_from_ms(500));
        assert_eq!(rate.snapshot(), (2, 1536, 0.0));

        // Sample after >= 1 second shifts samples[0] -> samples[1] and yields rate.
        let t1 = t0 + INPUT_RATE_SAMPLE_INTERVAL;
        rate.add_at(488, t1);
        let (updates, value, computed) = rate.snapshot();
        assert_eq!(updates, 3);
        assert_eq!(value, 2024);
        // (2024 - 512) / 1_000_000 = 1512 / 1e6
        let expected = 1512.0_f32 / (INPUT_RATE_SAMPLE_INTERVAL as f32);
        assert!((computed - expected).abs() < 1e-12);
    }

    #[test]
    fn rate_init_resets_accumulated_samples() {
        let mut rate = InputRate::new();
        let t0 = vlc_tick_from_sec(1);
        rate.add_at(100, t0);
        rate.add_at(900, t0 + vlc_tick_from_sec(2));
        assert!(rate.rate() > 0.0);

        input_rate_Init(&mut rate);
        assert_eq!(rate.snapshot(), (0, 0, 0.0));
    }

    #[test]
    fn input_stats_create_compute_and_destroy() {
        let stats = input_stats_Create();
        let t0 = vlc_tick_from_sec(5);

        stats.input_bitrate.add_at(1000, t0);
        stats.input_bitrate.add_at(2000, t0 + vlc_tick_from_sec(1));
        stats.demux_bitrate.add_at(400, t0);
        stats.demux_bitrate.add_at(1200, t0 + vlc_tick_from_sec(2));

        stats.demux_corrupted.store(3, Ordering::Relaxed);
        stats.demux_discontinuity.store(2, Ordering::Relaxed);
        stats.decoded_audio.store(42, Ordering::Relaxed);
        stats.decoded_video.store(24, Ordering::Relaxed);
        stats.played_abuffers.store(40, Ordering::Relaxed);
        stats.lost_abuffers.store(2, Ordering::Relaxed);
        stats.displayed_pictures.store(22, Ordering::Relaxed);
        stats.late_pictures.store(1, Ordering::Relaxed);
        stats.lost_pictures.store(1, Ordering::Relaxed);

        let mut st = input_stats_t::default();
        st.i_demux_read_packets = 99; // preserved by input_stats_Compute
        input_stats_Compute(&stats, &mut st);

        assert_eq!(st.i_read_packets, 2);
        assert_eq!(st.i_read_bytes, 3000);
        assert!((st.f_input_bitrate - (2000.0_f32 / 1_000_000.0_f32)).abs() < 1e-12);
        assert_eq!(st.i_demux_read_packets, 99);
        assert_eq!(st.i_demux_read_bytes, 1600);
        assert!((st.f_demux_bitrate - (1200.0_f32 / 2_000_000.0_f32)).abs() < 1e-12);
        assert_eq!(st.i_demux_corrupted, 3);
        assert_eq!(st.i_demux_discontinuity, 2);
        assert_eq!(st.i_decoded_audio, 42);
        assert_eq!(st.i_decoded_video, 24);
        assert_eq!(st.i_played_abuffers, 40);
        assert_eq!(st.i_lost_abuffers, 2);
        assert_eq!(st.i_displayed_pictures, 22);
        assert_eq!(st.i_late_pictures, 1);
        assert_eq!(st.i_lost_pictures, 1);

        input_stats_Destroy(stats);
    }

    #[test]
    fn vlc_tick_now_is_valid_and_monotonic() {
        let t1 = vlc_tick_now();
        let t2 = vlc_tick_now();
        assert_ne!(t1, VLC_TICK_INVALID);
        assert!(t1 >= VLC_TICK_0);
        assert!(t2 >= t1);

        let rate = InputRate::new();
        input_rate_Add(&rate, 256);
        let (updates, value, _) = rate.snapshot();
        assert_eq!(updates, 1);
        assert_eq!(value, 256);
    }
}
