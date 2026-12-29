//! High-resolution time management functions ported from `videolan/vlc`
//! (`src/misc/mtime.c`, prototypes in `include/vlc_tick.h`).
//!
//! SPDX-License-Identifier: LGPL-2.1-or-later
//! Upstream copyright:
//!   Copyright (C) 1998-2007 VLC authors and VideoLAN
//!   Copyright (C) 2006-2007 Rémi Denis-Courmont

use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Maximum possible size of a formatted `vlc_tick_to_str` buffer in C
/// (including `'-'` and trailing NUL).
pub const MSTRTIME_MAX_SIZE: usize = 22;

/// Seconds between the NTP epoch (1900-01-01) and the Unix epoch (1970-01-01):
/// 70 years including 17 leap years (no leap seconds existed in that interval).
pub const NTP_UNIX_EPOCH_OFFSET_SECS: u64 = (70 * 365 + 17) * 24 * 60 * 60;

/// Nanoseconds per second.
const NANOS_PER_SEC: u64 = 1_000_000_000;

/// POSIX-style time specification (`struct timespec` equivalent).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcTimespec {
    pub tv_sec: i64,
    pub tv_nsec: i64,
}

/// Timestamps without long-term rounding errors across sample rate conversions
/// (`struct date_t` from `vlc_tick.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Date {
    pub date: VlcTick,
    pub i_divider_num: u32,
    pub i_divider_den: u32,
    pub i_remainder: u32,
}

impl Default for Date {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            i_divider_num: 0,
            i_divider_den: 0,
            i_remainder: 0,
        }
    }
}

impl Date {
    /// Initializes a `Date` with the given sample rate divider (`num / den`).
    pub const fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            i_divider_num: divider_num,
            i_divider_den: divider_den,
            i_remainder: 0,
        }
    }

    /// Re-initializes this `Date` (`date_Init`).
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        *self = Self::new(divider_num, divider_den);
    }

    /// Changes the rate of this `Date`, rescaling the Bresenham remainder (`date_Change`).
    ///
    /// # Panics
    /// Panics if `self.i_divider_num == 0`.
    pub fn change(&mut self, divider_num: u32, divider_den: u32) {
        assert!(self.i_divider_num != 0, "date_Change: i_divider_num must be non-zero");
        // Perform intermediate multiplication in u64 to avoid u32 overflow on high rates.
        let scaled_rem =
            (self.i_remainder as u64) * (divider_num as u64) / (self.i_divider_num as u64);
        self.i_remainder = scaled_rem as u32;
        self.i_divider_num = divider_num;
        self.i_divider_den = divider_den;
    }

    /// Sets the exact timestamp and resets the remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.i_remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Moves the timestamp forward by `nb_samples` using Bresenham error accumulation
    /// (`date_Increment`).
    ///
    /// Returns `VLC_TICK_INVALID` if the date is currently invalid.
    ///
    /// # Panics
    /// Panics if `self.i_divider_num == 0` when the date is valid.
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        assert!(self.i_divider_num != 0, "date_Increment: i_divider_num must be non-zero");

        let dividend =
            (nb_samples as u128) * (CLOCK_FREQ as u128) * (self.i_divider_den as u128);
        let div = self.i_divider_num as u128;
        let quot = (dividend / div) as i64;
        let rem = (dividend % div) as u64;

        self.date = self.date.saturating_add(quot);
        let mut new_rem = (self.i_remainder as u64) + rem;

        if new_rem >= self.i_divider_num as u64 {
            // Bresenham carry.
            debug_assert!(new_rem < 2 * (self.i_divider_num as u64));
            self.date = self.date.saturating_add(1);
            new_rem -= self.i_divider_num as u64;
        }
        self.i_remainder = new_rem as u32;

        self.date
    }

    /// Moves the timestamp backward by `nb_samples` using Bresenham error accumulation
    /// (`date_Decrement`).
    ///
    /// Returns `VLC_TICK_INVALID` if the date is currently invalid.
    ///
    /// # Panics
    /// Panics if `self.i_divider_num == 0` when the date is valid.
    pub fn decrement(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        assert!(self.i_divider_num != 0, "date_Decrement: i_divider_num must be non-zero");

        let dividend =
            (nb_samples as u128) * (CLOCK_FREQ as u128) * (self.i_divider_den as u128);
        let div = self.i_divider_num as u128;
        let quot = (dividend / div) as i64;
        let rem_adjust = (dividend % div) as u64;

        self.date = self.date.saturating_sub(quot);
        let mut rem = self.i_remainder as u64;

        if rem < rem_adjust {
            // Bresenham borrow.
            debug_assert!(rem < self.i_divider_num as u64);
            self.date = self.date.saturating_sub(1);
            rem += self.i_divider_num as u64;
        }
        self.i_remainder = (rem - rem_adjust) as u32;

        self.date
    }
}

/// Converts a `VlcTick` duration to a human-readable time string (`h:mm:ss` or `mm:ss`),
/// prefixed with `'-'` for negative values (`vlc_tick_to_str`).
pub fn vlc_tick_to_str(ticks: VlcTick) -> String {
    let sign = if ticks < 0 { "-" } else { "" };
    let total_seconds = ticks.unsigned_abs() / (CLOCK_FREQ as u64);

    let seconds = total_seconds % 60;
    let total_minutes = total_seconds / 60;
    let minutes = total_minutes % 60;
    let hours = total_minutes / 60;

    if hours != 0 {
        format!("{sign}{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{sign}{minutes:02}:{seconds:02}")
    }
}

/// Initializes a `Date` (`date_Init`).
pub fn date_init(p_date: &mut Date, divider_n: u32, divider_d: u32) {
    p_date.init(divider_n, divider_d);
}

/// Changes the divider rate of a `Date` while rescaling its remainder (`date_Change`).
pub fn date_change(p_date: &mut Date, divider_n: u32, divider_d: u32) {
    p_date.change(divider_n, divider_d);
}

/// Sets the exact timestamp of a `Date` (`date_Set`).
pub fn date_set(p_date: &mut Date, value: VlcTick) {
    p_date.set(value);
}

/// Gets the current timestamp of a `Date` (`date_Get`).
pub const fn date_get(p_date: &Date) -> VlcTick {
    p_date.get()
}

/// Increments a `Date` by `nb_samples` (`date_Increment`).
pub fn date_increment(p_date: &mut Date, nb_samples: u32) -> VlcTick {
    p_date.increment(nb_samples)
}

/// Decrements a `Date` by `nb_samples` (`date_Decrement`).
pub fn date_decrement(p_date: &mut Date, nb_samples: u32) -> VlcTick {
    p_date.decrement(nb_samples)
}

/// Converts a Unix timestamp (`secs`, `subsec_nanos`) into a 64-bit NTP timestamp
/// (32-bit seconds since 1900-01-01 in the upper half, 32-bit fractional seconds in the lower half).
pub const fn vlc_ntp_time_from_unix(secs: u64, subsec_nanos: u32) -> u64 {
    // Convert nanoseconds to 32-bit binary fraction (~232 picosecond units).
    let frac = ((subsec_nanos as u64) << 32) / NANOS_PER_SEC;
    let ntp_secs = NTP_UNIX_EPOCH_OFFSET_SECS.wrapping_add(secs);
    (ntp_secs << 32) | frac
}

/// Gets the current wallclock time as a 64-bit NTP timestamp in host byte order
/// (`vlc_ntp_time`).
pub fn vlc_ntp_time() -> u64 {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    vlc_ntp_time_from_unix(dur.as_secs(), dur.subsec_nanos())
}

/// Converts a `VlcTick` to a `VlcTimespec` (`vlc_tick_to_timespec`).
pub const fn vlc_tick_to_timespec(tick: VlcTick) -> VlcTimespec {
    let quot = tick / CLOCK_FREQ;
    let rem = tick % CLOCK_FREQ;
    VlcTimespec {
        tv_sec: quot,
        tv_nsec: rem * ((NANOS_PER_SEC as i64) / CLOCK_FREQ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_to_str_formats_positive_negative_and_hours() {
        assert_eq!(vlc_tick_to_str(0), "00:00");
        assert_eq!(vlc_tick_to_str(vlc_tick_from_sec(65)), "01:05");
        assert_eq!(vlc_tick_to_str(vlc_tick_from_sec(3661)), "1:01:01");
        assert_eq!(vlc_tick_to_str(-vlc_tick_from_sec(125)), "-02:05");
        assert_eq!(vlc_tick_to_str(-vlc_tick_from_sec(3605)), "-1:00:05");
        // Sub-second negative value truncates toward zero seconds like C division.
        assert_eq!(vlc_tick_to_str(-500_000), "-00:00");
    }

    #[test]
    fn date_bresenham_increment_decrement_and_rate_change() {
        let mut d = Date::default();
        date_init(&mut d, 44_100, 1);
        assert_eq!(date_increment(&mut d, 1024), VLC_TICK_INVALID);
        assert_eq!(date_decrement(&mut d, 1024), VLC_TICK_INVALID);

        date_set(&mut d, VLC_TICK_0);
        // 44_100 samples at 44_100 Hz = exactly 1 second = CLOCK_FREQ ticks.
        for _ in 0..441 {
            date_increment(&mut d, 100);
        }
        assert_eq!(date_get(&d), VLC_TICK_0 + CLOCK_FREQ);
        assert_eq!(d.i_remainder, 0);

        // Step backward by the exact same sample count; remainder must cancel cleanly.
        for _ in 0..441 {
            date_decrement(&mut d, 100);
        }
        assert_eq!(date_get(&d), VLC_TICK_0);
        assert_eq!(d.i_remainder, 0);

        // Verify NTSC 30000/1001 fps exactness and remainder rescaling on rate change.
        date_init(&mut d, 30_000, 1001);
        date_set(&mut d, VLC_TICK_0);
        assert_eq!(date_increment(&mut d, 1), VLC_TICK_0 + 33_366);
        assert_eq!(d.i_remainder, 20_000);
        date_change(&mut d, 60_000, 1001);
        assert_eq!(d.i_divider_num, 60_000);
        assert_eq!(d.i_divider_den, 1001);
        assert_eq!(d.i_remainder, 40_000);
        assert_eq!(date_increment(&mut d, 2), VLC_TICK_0 + 66_733);
        assert_eq!(d.i_remainder, 20_000);
    }

    #[test]
    fn ntp_time_conversion_and_live_clock() {
        // Unix epoch + 0.5s -> NTP epoch offset in upper 32 bits, 0x8000_0000 in lower 32 bits.
        let ntp = vlc_ntp_time_from_unix(0, 500_000_000);
        assert_eq!(ntp >> 32, NTP_UNIX_EPOCH_OFFSET_SECS);
        assert_eq!(ntp & 0xFFFF_FFFF, 0x8000_0000);

        // Live wallclock must be at or beyond the Unix epoch offset.
        let now_ntp = vlc_ntp_time();
        assert!((now_ntp >> 32) >= NTP_UNIX_EPOCH_OFFSET_SECS);
    }

    #[test]
    fn tick_to_timespec_splits_seconds_and_nanos() {
        assert_eq!(
            vlc_tick_to_timespec(1_234_567),
            VlcTimespec {
                tv_sec: 1,
                tv_nsec: 234_567_000,
            }
        );
        assert_eq!(
            vlc_tick_to_timespec(-1_500_000),
            VlcTimespec {
                tv_sec: -1,
                tv_nsec: -500_000_000,
            }
        );
    }
}
