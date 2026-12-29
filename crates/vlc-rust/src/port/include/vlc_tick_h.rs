//! Pure-Rust port of `videolan/vlc` `include/vlc_tick.h` (with inline helpers
//! and core tick/date/NTP semantics matching `src/misc/mtime.c`).
//!
//! Upstream provenance:
//! - File: `include/vlc_tick.h`
//! - Copyright (C) 1996-2000 VLC authors and VideoLAN
//! - Author: Vincent Seguin <seguin@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub use crate::prelude::{
    CLOCK_FREQ, VLC_TICK_0, VLC_TICK_INVALID, VlcError, VlcResult, VlcTick, ms_from_vlc_tick,
    sec_from_vlc_tick, vlc_tick_from_ms, vlc_tick_from_sec,
};

/// High-precision date or time interval in VLC ticks (`vlc_tick_t`).
///
/// The resolution is 1 microsecond (`CLOCK_FREQ = 1_000_000`).
#[allow(non_camel_case_types)]
pub type vlc_tick_t = VlcTick;

/// Minimum representable `vlc_tick_t` value (`VLC_TICK_MIN`).
pub const VLC_TICK_MIN: vlc_tick_t = i64::MIN;

/// Maximum representable `vlc_tick_t` value (`VLC_TICK_MAX`).
pub const VLC_TICK_MAX: vlc_tick_t = i64::MAX;

/// Maximum possible buffer size (including sign and NUL terminator) for
/// [`vlc_tick_to_str_buf`] (`MSTRTIME_MAX_SIZE`).
pub const MSTRTIME_MAX_SIZE: usize = 22;

/// Number of seconds between the NTP epoch (1900-01-01) and the Unix epoch
/// (1970-01-01): 70 years including 17 leap years.
const NTP_UNIX_EPOCH_OFFSET_SECS: u64 = (70 * 365 + 17) * 24 * 60 * 60;

// ---------------------------------------------------------------------------
// vlc_tick_t <> seconds (sec) conversions
// ---------------------------------------------------------------------------

/// Converts integer seconds to `vlc_tick_t` (`VLC_TICK_FROM_SEC`).
#[allow(non_snake_case)]
#[inline]
pub const fn VLC_TICK_FROM_SEC(sec: i64) -> vlc_tick_t {
    vlc_tick_from_seci(sec)
}

/// Converts `vlc_tick_t` to integer seconds (`SEC_FROM_VLC_TICK`).
#[allow(non_snake_case)]
#[inline]
pub const fn SEC_FROM_VLC_TICK(vtk: vlc_tick_t) -> i64 {
    sec_from_vlc_tick(vtk)
}

/// Converts integer seconds to `vlc_tick_t`.
#[inline]
pub const fn vlc_tick_from_seci(sec: i64) -> vlc_tick_t {
    CLOCK_FREQ.saturating_mul(sec)
}

/// Converts floating-point seconds to `vlc_tick_t`.
#[inline]
pub fn vlc_tick_from_secf(secf: f64) -> vlc_tick_t {
    (CLOCK_FREQ as f64 * secf) as vlc_tick_t
}

/// Converts `vlc_tick_t` to floating-point seconds.
#[inline]
pub fn secf_from_vlc_tick(vtk: vlc_tick_t) -> f64 {
    vtk as f64 / CLOCK_FREQ as f64
}

/// Computes the duration of a single frame from a floating-point frame rate.
#[inline]
pub fn vlc_tick_rate_duration(frame_rate: f32) -> vlc_tick_t {
    (CLOCK_FREQ as f32 / frame_rate) as vlc_tick_t
}

// ---------------------------------------------------------------------------
// samples <> vlc_tick_t and fractional conversions
// ---------------------------------------------------------------------------

/// Converts a sample count at `samp_rate` Hz into `vlc_tick_t`.
///
/// Uses 128-bit intermediate arithmetic to prevent overflow before dividing.
/// Panics if `samp_rate == 0`.
#[inline]
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> vlc_tick_t {
    assert!(samp_rate != 0, "sample rate must be non-zero");
    ((CLOCK_FREQ as i128 * samples as i128) / samp_rate as i128) as vlc_tick_t
}

/// Converts `vlc_tick_t` into a sample count at `samp_rate` Hz.
#[inline]
pub const fn samples_from_vlc_tick(t: vlc_tick_t, samp_rate: u32) -> i64 {
    ((t as i128 * samp_rate as i128) / CLOCK_FREQ as i128) as i64
}

/// Converts a rational `num / den` seconds value into `vlc_tick_t`.
///
/// Splits into integer seconds and remainder to preserve full 64-bit precision
/// without intermediate overflow. Panics if `den == 0`.
#[inline]
pub const fn vlc_tick_from_frac(num: u64, den: u64) -> vlc_tick_t {
    assert!(den != 0, "fraction denominator must be non-zero");
    let quot = num / den;
    let rem = num % den;
    let sec_ticks = (quot as i128) * (CLOCK_FREQ as i128);
    let rem_ticks = (rem as i128 * CLOCK_FREQ as i128) / (den as i128);
    let total = sec_ticks + rem_ticks;
    if total > i64::MAX as i128 {
        i64::MAX
    } else if total < i64::MIN as i128 {
        i64::MIN
    } else {
        total as vlc_tick_t
    }
}

// ---------------------------------------------------------------------------
// vlc_tick_t <> milliseconds (ms) conversions
// ---------------------------------------------------------------------------

/// Converts milliseconds to `vlc_tick_t` (`VLC_TICK_FROM_MS`).
#[allow(non_snake_case)]
#[inline]
pub const fn VLC_TICK_FROM_MS(ms: i64) -> vlc_tick_t {
    vlc_tick_from_ms(ms)
}

/// Converts `vlc_tick_t` to milliseconds (`MS_FROM_VLC_TICK`).
#[allow(non_snake_case)]
#[inline]
pub const fn MS_FROM_VLC_TICK(vtk: vlc_tick_t) -> i64 {
    ms_from_vlc_tick(vtk)
}

// ---------------------------------------------------------------------------
// vlc_tick_t <> microseconds (us) conversions
// ---------------------------------------------------------------------------

/// Converts microseconds to `vlc_tick_t`.
#[inline]
pub const fn vlc_tick_from_us(us: i64) -> vlc_tick_t {
    if CLOCK_FREQ % 1_000_000 == 0 {
        (CLOCK_FREQ / 1_000_000).saturating_mul(us)
    } else if 1_000_000 % CLOCK_FREQ == 0 {
        us / (1_000_000 / CLOCK_FREQ)
    } else {
        ((CLOCK_FREQ as i128 * us as i128) / 1_000_000) as vlc_tick_t
    }
}

/// Converts `vlc_tick_t` to microseconds.
#[inline]
pub const fn us_from_vlc_tick(vtk: vlc_tick_t) -> i64 {
    if CLOCK_FREQ % 1_000_000 == 0 {
        vtk / (CLOCK_FREQ / 1_000_000)
    } else if 1_000_000 % CLOCK_FREQ == 0 {
        vtk.saturating_mul(1_000_000 / CLOCK_FREQ)
    } else {
        ((vtk as i128 * 1_000_000) / CLOCK_FREQ as i128) as i64
    }
}

/// Converts microseconds to `vlc_tick_t` (`VLC_TICK_FROM_US`).
#[allow(non_snake_case)]
#[inline]
pub const fn VLC_TICK_FROM_US(us: i64) -> vlc_tick_t {
    vlc_tick_from_us(us)
}

/// Converts `vlc_tick_t` to microseconds (`US_FROM_VLC_TICK`).
#[allow(non_snake_case)]
#[inline]
pub const fn US_FROM_VLC_TICK(vtk: vlc_tick_t) -> i64 {
    us_from_vlc_tick(vtk)
}

// ---------------------------------------------------------------------------
// vlc_tick_t <> nanoseconds (ns) conversions
// ---------------------------------------------------------------------------

/// Converts nanoseconds to `vlc_tick_t`.
#[inline]
pub const fn vlc_tick_from_ns(ns: i64) -> vlc_tick_t {
    if CLOCK_FREQ % 1_000_000_000 == 0 {
        ns.saturating_mul(CLOCK_FREQ / 1_000_000_000)
    } else if 1_000_000_000 % CLOCK_FREQ == 0 {
        ns / (1_000_000_000 / CLOCK_FREQ)
    } else {
        ((CLOCK_FREQ as i128 * ns as i128) / 1_000_000_000) as vlc_tick_t
    }
}

/// Converts `vlc_tick_t` to nanoseconds.
#[inline]
pub const fn ns_from_vlc_tick(vtk: vlc_tick_t) -> i64 {
    if CLOCK_FREQ % 1_000_000_000 == 0 {
        vtk / (CLOCK_FREQ / 1_000_000_000)
    } else if 1_000_000_000 % CLOCK_FREQ == 0 {
        vtk.saturating_mul(1_000_000_000 / CLOCK_FREQ)
    } else {
        ((vtk as i128 * 1_000_000_000) / CLOCK_FREQ as i128) as i64
    }
}

/// Converts nanoseconds to `vlc_tick_t` (`VLC_TICK_FROM_NS`).
#[allow(non_snake_case)]
#[inline]
pub const fn VLC_TICK_FROM_NS(ns: i64) -> vlc_tick_t {
    vlc_tick_from_ns(ns)
}

/// Converts `vlc_tick_t` to nanoseconds (`NS_FROM_VLC_TICK`).
#[allow(non_snake_case)]
#[inline]
pub const fn NS_FROM_VLC_TICK(vtk: vlc_tick_t) -> i64 {
    ns_from_vlc_tick(vtk)
}

// ---------------------------------------------------------------------------
// msftime_t (100ns units, typically used by Microsoft APIs)
// ---------------------------------------------------------------------------

/// Time in 100-nanosecond units (`msftime_t`).
#[allow(non_camel_case_types)]
pub type msftime_t = i64;

/// Converts seconds to `msftime_t`.
#[inline]
pub const fn msftime_from_sec(sec: i64) -> msftime_t {
    10_000_000_i64.saturating_mul(sec)
}

/// Converts milliseconds to `msftime_t`.
#[inline]
pub const fn msftime_from_ms(ms: i64) -> msftime_t {
    10_000_i64.saturating_mul(ms)
}

/// Converts `msftime_t` to `vlc_tick_t`.
#[inline]
pub const fn vlc_tick_from_msftime(msft: msftime_t) -> vlc_tick_t {
    if CLOCK_FREQ % 10_000_000 == 0 {
        msft.saturating_mul(CLOCK_FREQ / 10_000_000)
    } else if 10_000_000 % CLOCK_FREQ == 0 {
        msft / (10_000_000 / CLOCK_FREQ)
    } else {
        ((CLOCK_FREQ as i128 * msft as i128) / 10_000_000) as vlc_tick_t
    }
}

/// Converts `vlc_tick_t` to `msftime_t`.
#[inline]
pub const fn msftime_from_vlc_tick(vtk: vlc_tick_t) -> msftime_t {
    if CLOCK_FREQ % 10_000_000 == 0 {
        vtk / (CLOCK_FREQ / 10_000_000)
    } else if 10_000_000 % CLOCK_FREQ == 0 {
        vtk.saturating_mul(10_000_000 / CLOCK_FREQ)
    } else {
        ((vtk as i128 * 10_000_000) / CLOCK_FREQ as i128) as msftime_t
    }
}

#[allow(non_snake_case)]
#[inline]
pub const fn MSFTIME_FROM_SEC(sec: i64) -> msftime_t {
    msftime_from_sec(sec)
}

#[allow(non_snake_case)]
#[inline]
pub const fn MSFTIME_FROM_MS(ms: i64) -> msftime_t {
    msftime_from_ms(ms)
}

#[allow(non_snake_case)]
#[inline]
pub const fn VLC_TICK_FROM_MSFTIME(msft: msftime_t) -> vlc_tick_t {
    vlc_tick_from_msftime(msft)
}

#[allow(non_snake_case)]
#[inline]
pub const fn MSFTIME_FROM_VLC_TICK(vtk: vlc_tick_t) -> msftime_t {
    msftime_from_vlc_tick(vtk)
}

// ---------------------------------------------------------------------------
// POSIX timeval / timespec / Duration conversions
// ---------------------------------------------------------------------------

/// Pure-Rust representation of POSIX `struct timeval`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcTimeval {
    pub tv_sec: i64,
    pub tv_usec: i64,
}

/// Pure-Rust representation of POSIX `struct timespec`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcTimespec {
    pub tv_sec: i64,
    pub tv_nsec: i64,
}

/// Converts a `VlcTimeval` to `vlc_tick_t`.
#[inline]
pub const fn vlc_tick_from_timeval(tv: &VlcTimeval) -> vlc_tick_t {
    vlc_tick_from_sec(tv.tv_sec).saturating_add(vlc_tick_from_us(tv.tv_usec))
}

/// Converts a `VlcTimespec` to `vlc_tick_t`.
#[inline]
pub const fn vlc_tick_from_timespec(ts: &VlcTimespec) -> vlc_tick_t {
    vlc_tick_from_sec(ts.tv_sec).saturating_add(vlc_tick_from_ns(ts.tv_nsec))
}

/// Converts a `vlc_tick_t` to a `VlcTimespec`.
#[inline]
pub const fn vlc_tick_to_timespec(tick: vlc_tick_t) -> VlcTimespec {
    let quot = tick / CLOCK_FREQ;
    let rem = tick % CLOCK_FREQ;
    VlcTimespec {
        tv_sec: quot,
        tv_nsec: ns_from_vlc_tick(rem),
    }
}

/// Writes a `vlc_tick_t` into an existing `VlcTimespec` and returns it.
#[inline]
pub fn vlc_tick_to_timespec_into(ts: &mut VlcTimespec, tick: vlc_tick_t) -> &mut VlcTimespec {
    *ts = vlc_tick_to_timespec(tick);
    ts
}

/// Converts a `std::time::Duration` to `vlc_tick_t` (saturating on overflow).
#[inline]
pub fn vlc_tick_from_duration(dur: Duration) -> vlc_tick_t {
    let secs = i64::try_from(dur.as_secs()).unwrap_or(i64::MAX);
    let subsec_ns = dur.subsec_nanos() as i64;
    vlc_tick_from_sec(secs).saturating_add(vlc_tick_from_ns(subsec_ns))
}

/// Converts a non-negative `vlc_tick_t` to `std::time::Duration`.
#[inline]
pub fn vlc_tick_to_duration(tick: vlc_tick_t) -> Option<Duration> {
    if tick < 0 {
        return None;
    }
    let abs_us = tick as u64;
    let secs = abs_us / CLOCK_FREQ as u64;
    let rem_ticks = (abs_us % CLOCK_FREQ as u64) as i64;
    let nanos = ns_from_vlc_tick(rem_ticks) as u32;
    Some(Duration::new(secs, nanos))
}

// ---------------------------------------------------------------------------
// Formatting: vlc_tick_to_str
// ---------------------------------------------------------------------------

/// Formats `ticks` in seconds as `h:mm:ss` (when hours != 0) or `mm:ss`
/// (with a leading `-` when negative), matching upstream `vlc_tick_to_str`.
pub fn vlc_tick_to_str(ticks: vlc_tick_t) -> String {
    let sign = if ticks < 0 { "-" } else { "" };
    let total_secs = ticks.unsigned_abs() / (CLOCK_FREQ as u64);
    let secs = total_secs % 60;
    let total_mins = total_secs / 60;
    let mins = total_mins % 60;
    let hours = total_mins / 60;

    if hours != 0 {
        format!("{sign}{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{sign}{mins:02}:{secs:02}")
    }
}

/// Formats `ticks` into `buf` (which should be at least [`MSTRTIME_MAX_SIZE`]
/// bytes) and returns the formatted `&str`.
pub fn vlc_tick_to_str_buf(buf: &mut [u8], ticks: vlc_tick_t) -> VlcResult<&str> {
    let s = vlc_tick_to_str(ticks);
    let bytes = s.as_bytes();
    if bytes.len() >= buf.len() {
        return Err(VlcError::InvalidArg(format!(
            "buffer too small ({} bytes) for formatted tick ({} bytes + NUL)",
            buf.len(),
            bytes.len()
        )));
    }
    buf[..bytes.len()].copy_from_slice(bytes);
    buf[bytes.len()] = 0;
    std::str::from_utf8(&buf[..bytes.len()])
        .map_err(|e| VlcError::Generic(format!("utf8 formatting error: {e}")))
}

// ---------------------------------------------------------------------------
// Error-free Bresenham timestamp accumulator: date_t
// ---------------------------------------------------------------------------

/// Timestamps without long-term rounding errors (`struct date_t`).
///
/// Uses Bresenham remainder tracking so sample-rate conversions (e.g. 44.1 kHz
/// or 29.97 fps) do not drift over long media durations.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[allow(non_camel_case_types)]
pub struct date_t {
    pub date: vlc_tick_t,
    pub i_divider_num: u32,
    pub i_divider_den: u32,
    pub i_remainder: u32,
}

/// Idiomatic Rust alias for [`date_t`].
pub type VlcDate = date_t;

impl date_t {
    /// Constructs and initializes a new `date_t` with `VLC_TICK_INVALID`.
    #[inline]
    pub const fn new(num: u32, den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            i_divider_num: num,
            i_divider_den: den,
            i_remainder: 0,
        }
    }

    /// Initializes `self` with divider `num / den` and `VLC_TICK_INVALID`.
    #[inline]
    pub fn init(&mut self, num: u32, den: u32) {
        date_Init(self, num, den);
    }

    /// Changes the divider rate (`num / den`), rescaling `i_remainder`.
    #[inline]
    pub fn change(&mut self, num: u32, den: u32) {
        date_Change(self, num, den);
    }

    /// Sets the exact timestamp and resets `i_remainder` to 0.
    #[inline]
    pub fn set(&mut self, value: vlc_tick_t) {
        date_Set(self, value);
    }

    /// Returns the current timestamp.
    #[inline]
    pub const fn get(&self) -> vlc_tick_t {
        date_Get(self)
    }

    /// Advances the timestamp by `count` samples using Bresenham rounding.
    #[inline]
    pub fn increment(&mut self, count: u32) -> vlc_tick_t {
        date_Increment(self, count)
    }

    /// Rewinds the timestamp by `count` samples using Bresenham rounding.
    #[inline]
    pub fn decrement(&mut self, count: u32) -> vlc_tick_t {
        date_Decrement(self, count)
    }
}

/// Initializes a `date_t` (`date_Init`).
#[allow(non_snake_case)]
#[inline]
pub fn date_Init(date: &mut date_t, num: u32, den: u32) {
    date.date = VLC_TICK_INVALID;
    date.i_divider_num = num;
    date.i_divider_den = den;
    date.i_remainder = 0;
}

/// Changes the rate of a `date_t` while rescaling its fractional remainder (`date_Change`).
///
/// Panics if `date.i_divider_num == 0`.
#[allow(non_snake_case)]
#[inline]
pub fn date_Change(date: &mut date_t, num: u32, den: u32) {
    assert!(date.i_divider_num != 0, "date_t divider_num must be non-zero");
    date.i_remainder =
        ((date.i_remainder as u64 * num as u64) / date.i_divider_num as u64) as u32;
    date.i_divider_num = num;
    date.i_divider_den = den;
}

/// Sets the exact timestamp of a `date_t` (`date_Set`).
#[allow(non_snake_case)]
#[inline]
pub fn date_Set(date: &mut date_t, value: vlc_tick_t) {
    date.date = value;
    date.i_remainder = 0;
}

/// Gets the current timestamp from a `date_t` (`date_Get`).
#[allow(non_snake_case)]
#[inline]
pub const fn date_Get(date: &date_t) -> vlc_tick_t {
    date.date
}

/// Moves `date` forward by `count` samples without cumulative rounding drift (`date_Increment`).
///
/// Returns `VLC_TICK_INVALID` if `date.date == VLC_TICK_INVALID`.
/// Panics if `date.i_divider_num == 0`.
#[allow(non_snake_case)]
pub fn date_Increment(date: &mut date_t, count: u32) -> vlc_tick_t {
    if date.date == VLC_TICK_INVALID {
        return VLC_TICK_INVALID;
    }
    assert!(date.i_divider_num != 0, "date_t divider_num must be non-zero");

    let num = date.i_divider_num as u128;
    let dividend = (count as u128) * (CLOCK_FREQ as u128) * (date.i_divider_den as u128);
    let quot = (dividend / num) as i64;
    let rem = (dividend % num) as u64;

    date.date = date.date.saturating_add(quot);
    let mut new_rem = date.i_remainder as u64 + rem;
    if new_rem >= date.i_divider_num as u64 {
        // Bresenham carry step.
        debug_assert!(new_rem < 2 * (date.i_divider_num as u64));
        date.date = date.date.saturating_add(1);
        new_rem -= date.i_divider_num as u64;
    }
    date.i_remainder = new_rem as u32;
    date.date
}

/// Moves `date` backward by `count` samples without cumulative rounding drift (`date_Decrement`).
///
/// Returns `VLC_TICK_INVALID` if `date.date == VLC_TICK_INVALID`.
/// Panics if `date.i_divider_num == 0`.
#[allow(non_snake_case)]
pub fn date_Decrement(date: &mut date_t, count: u32) -> vlc_tick_t {
    if date.date == VLC_TICK_INVALID {
        return VLC_TICK_INVALID;
    }
    assert!(date.i_divider_num != 0, "date_t divider_num must be non-zero");

    let num = date.i_divider_num as u128;
    let dividend = (count as u128) * (CLOCK_FREQ as u128) * (date.i_divider_den as u128);
    let quot = (dividend / num) as i64;
    let rem_adjust = (dividend % num) as u64;

    date.date = date.date.saturating_sub(quot);
    let mut rem = date.i_remainder as u64;
    if rem < rem_adjust {
        // Bresenham borrow step.
        debug_assert!(rem < date.i_divider_num as u64);
        date.date = date.date.saturating_sub(1);
        rem += date.i_divider_num as u64;
    }
    date.i_remainder = (rem - rem_adjust) as u32;
    date.date
}

// ---------------------------------------------------------------------------
// NTP 64-bit wallclock timestamp
// ---------------------------------------------------------------------------

/// Converts Unix epoch seconds and sub-second nanoseconds into a 64-bit NTP
/// timestamp in host byte order (upper 32 bits: seconds since 1900-01-01;
/// lower 32 bits: fractional seconds in 2^-32 s units).
#[inline]
pub const fn vlc_ntp_time_from_unix(unix_secs: u64, subsec_nanos: u32) -> u64 {
    let frac = ((subsec_nanos as u64) << 32) / 1_000_000_000;
    let ntp_secs = NTP_UNIX_EPOCH_OFFSET_SECS.wrapping_add(unix_secs);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_conversions_round_trip() {
        assert_eq!(VLC_TICK_FROM_SEC(2), 2_000_000);
        assert_eq!(SEC_FROM_VLC_TICK(2_500_000), 2);
        assert_eq!(vlc_tick_from_secf(1.5), 1_500_000);
        assert!((secf_from_vlc_tick(1_500_000) - 1.5).abs() < 1e-12);

        assert_eq!(VLC_TICK_FROM_MS(250), 250_000);
        assert_eq!(MS_FROM_VLC_TICK(250_000), 250);
        assert_eq!(vlc_tick_from_us(123_456), 123_456);
        assert_eq!(us_from_vlc_tick(123_456), 123_456);
        assert_eq!(vlc_tick_from_ns(500_000), 500);
        assert_eq!(ns_from_vlc_tick(500), 500_000);

        assert_eq!(msftime_from_sec(1), 10_000_000);
        assert_eq!(msftime_from_ms(1), 10_000);
        assert_eq!(vlc_tick_from_msftime(10_000_000), 1_000_000);
        assert_eq!(msftime_from_vlc_tick(1_000_000), 10_000_000);

        assert_eq!(vlc_tick_from_samples(44_100, 44_100), 1_000_000);
        assert_eq!(samples_from_vlc_tick(1_000_000, 48_000), 48_000);
        assert_eq!(vlc_tick_from_frac(3, 2), 1_500_000);
        assert_eq!(vlc_tick_rate_duration(25.0), 40_000);
    }

    #[test]
    fn timespec_timeval_and_duration_conversions() {
        let tv = VlcTimeval {
            tv_sec: 3,
            tv_usec: 250_000,
        };
        assert_eq!(vlc_tick_from_timeval(&tv), 3_250_000);

        let ts = VlcTimespec {
            tv_sec: 4,
            tv_nsec: 125_000_000,
        };
        let tick = vlc_tick_from_timespec(&ts);
        assert_eq!(tick, 4_125_000);
        assert_eq!(vlc_tick_to_timespec(tick), ts);

        let dur = Duration::new(2, 500_000_000);
        let dur_tick = vlc_tick_from_duration(dur);
        assert_eq!(dur_tick, 2_500_000);
        assert_eq!(vlc_tick_to_duration(dur_tick), Some(dur));
        assert_eq!(vlc_tick_to_duration(-1), None);
    }

    #[test]
    fn tick_to_str_formatting() {
        assert_eq!(vlc_tick_to_str(0), "00:00");
        assert_eq!(vlc_tick_to_str(vlc_tick_from_sec(65)), "01:05");
        assert_eq!(vlc_tick_to_str(vlc_tick_from_sec(3661)), "1:01:01");
        assert_eq!(vlc_tick_to_str(-vlc_tick_from_sec(75)), "-01:15");
        assert_eq!(vlc_tick_to_str(VLC_TICK_MIN), "-2562047788:00:54");

        let mut buf = [0u8; MSTRTIME_MAX_SIZE];
        let s = vlc_tick_to_str_buf(&mut buf, vlc_tick_from_sec(3661)).unwrap();
        assert_eq!(s, "1:01:01");
    }

    #[test]
    fn date_bresenham_drift_free_increment_decrement_and_change() {
        let mut d = date_t::default();
        date_Init(&mut d, 44_100, 1);
        assert_eq!(date_Increment(&mut d, 1024), VLC_TICK_INVALID);

        date_Set(&mut d, VLC_TICK_0);
        assert_eq!(date_Get(&d), VLC_TICK_0);

        // 44100 samples at 44100 Hz must advance by exactly 1_000_000 ticks with 0 remainder.
        for _ in 0..441 {
            date_Increment(&mut d, 100);
        }
        assert_eq!(date_Get(&d), VLC_TICK_0 + CLOCK_FREQ);
        assert_eq!(d.i_remainder, 0);

        // Stepping back by the exact same sample count returns to VLC_TICK_0.
        for _ in 0..441 {
            date_Decrement(&mut d, 100);
        }
        assert_eq!(date_Get(&d), VLC_TICK_0);
        assert_eq!(d.i_remainder, 0);

        // Test non-zero remainder rescaling via date_Change (e.g. 30000/1001 fps -> 48000 Hz).
        date_Init(&mut d, 30_000, 1001);
        date_Set(&mut d, 1_000_000);
        let t1 = date_Increment(&mut d, 1);
        assert_eq!(t1, 1_033_366);
        assert_eq!(d.i_remainder, 20_000);
        date_Change(&mut d, 60_000, 1001);
        assert_eq!(d.i_remainder, 40_000);
    }

    #[test]
    fn ntp_time_epoch_and_fraction() {
        // Unix epoch 0 -> 1970-01-01 00:00:00 UTC = 2_208_988_800 seconds since 1900-01-01.
        let ntp_zero = vlc_ntp_time_from_unix(0, 0);
        assert_eq!(ntp_zero >> 32, 2_208_988_800);
        assert_eq!(ntp_zero & 0xFFFF_FFFF, 0);

        // 0.5 seconds = 500_000_000 ns -> fractional part 0x8000_0000.
        let ntp_half = vlc_ntp_time_from_unix(10, 500_000_000);
        assert_eq!(ntp_half >> 32, 2_208_988_810);
        assert_eq!(ntp_half & 0xFFFF_FFFF, 0x8000_0000);

        // Live wallclock timestamp should be well past the Unix epoch.
        assert!((vlc_ntp_time() >> 32) > 2_208_988_800);
    }
}
