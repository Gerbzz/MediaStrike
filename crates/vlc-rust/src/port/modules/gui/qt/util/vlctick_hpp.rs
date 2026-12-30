//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/vlctick.hpp` (and `vlctick.cpp` semantics).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/vlctick.hpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   compatible with upstream VLC licensing (`LGPL-2.1-or-later` / `GPL-2.0-or-later`).

use std::cmp::Ordering;
use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Mul, Sub, SubAssign};

use crate::prelude::*;

/// Formatting flags corresponding to `VLCTick::FormatFlag`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FormatFlag {
    /// Format sub-second values in milliseconds instead of `00:00`.
    SubSecondFormattedAsMs = 1,
}

impl FormatFlag {
    /// Bitmask value of this flag.
    pub const fn bits(self) -> i32 {
        self as i32
    }
}

/// Default format flags matching upstream `formatFlags = SubSecondFormattedAsMS`.
pub const DEFAULT_FORMAT_FLAGS: i32 = FormatFlag::SubSecondFormattedAsMs as i32;

/// Round `number` to the nearest multiple of `multiple`, matching upstream `roundNearestMultiple`.
fn round_nearest_multiple(number: i64, multiple: i64) -> i64 {
    if multiple == 0 {
        return number;
    }
    let result = number.saturating_add(multiple / 2);
    result.saturating_sub(result % multiple)
}

/// Shared interface corresponding to the `VLCTick` abstract base class in `vlctick.hpp`.
pub trait VlcTickOps {
    /// Returns `true` if this tick value represents a valid time or duration.
    fn valid(&self) -> bool;

    /// Returns the raw underlying `VlcTick` value.
    fn to_vlc_tick(&self) -> VlcTick;

    /// Converts the value to milliseconds (abstract in upstream `VLCTick`).
    fn as_milliseconds(&self) -> i64;

    /// Converts the value to seconds (abstract in upstream `VLCTick`).
    fn as_seconds(&self) -> i64;

    /// Returns `true` if valid and strictly less than 1 second (1000 ms).
    fn is_sub_second(&self) -> bool {
        self.valid() && self.as_milliseconds() < 1000
    }

    /// Returns `true` if valid and strictly less than 1 hour (3600 s).
    fn is_sub_hour(&self) -> bool {
        self.valid() && self.as_seconds() < 3600
    }

    /// Formats the tick as `HH:MM:SS` (or `MM:SS`, or `<ms> ms` when sub-second and flagged).
    ///
    /// Milliseconds are truncated towards 0 when formatting `HH:MM:SS` / `MM:SS`.
    fn format_hms(&self, format_flags: i32) -> String {
        if !self.valid() {
            return "--:--".to_string();
        }

        if !self.is_sub_second() || (format_flags & FormatFlag::SubSecondFormattedAsMs.bits()) == 0 {
            let t_sec = self.as_seconds();
            let sec = t_sec % 60;
            let min = (t_sec / 60) % 60;
            let hour = t_sec / 3600;

            if hour == 0 {
                format!("{min:02}:{sec:02}")
            } else {
                format!("{hour:02}:{min:02}:{sec:02}")
            }
        } else {
            format!("{} ms", self.as_milliseconds())
        }
    }

    /// Formats the tick in literal long form (`"1 h 2 min"`, `"5 min 3 s"`, `"10 sec"`, `"43 ms"`).
    fn format_long(&self, format_flags: i32) -> String {
        if !self.valid() {
            return "--:--".to_string();
        }

        let mut t_ms = self.as_milliseconds();
        if t_ms >= 60 * 60 * 1000 {
            t_ms = round_nearest_multiple(t_ms, 60 * 1000);
            let t_sec = t_ms / 1000;
            let min = (t_sec / 60) % 60;
            let hour = t_sec / 3600;
            format!("{hour} h {min} min")
        } else if !self.is_sub_second()
            || (format_flags & FormatFlag::SubSecondFormattedAsMs.bits()) == 0
        {
            t_ms = round_nearest_multiple(t_ms, 1000);
            let t_sec = t_ms / 1000;
            let sec = t_sec % 60;
            let min = (t_sec / 60) % 60;
            if min > 0 {
                format!("{min} min {sec} s")
            } else {
                format!("{sec} sec")
            }
        } else {
            format!("{t_ms} ms")
        }
    }

    /// Formats the tick in compact short form (`"1h02"`, `"02:42"`, `"43ms"`).
    fn format_short(&self, format_flags: i32) -> String {
        if !self.valid() {
            return "--:--".to_string();
        }

        let mut t_ms = self.as_milliseconds();
        if t_ms >= 60 * 60 * 1000 {
            t_ms = round_nearest_multiple(t_ms, 60 * 1000);
            let t_sec = t_ms / 1000;
            let min = (t_sec / 60) % 60;
            let hour = t_sec / 3600;
            format!("{hour}h{min:02}")
        } else if !self.is_sub_second()
            || (format_flags & FormatFlag::SubSecondFormattedAsMs.bits()) == 0
        {
            t_ms = round_nearest_multiple(t_ms, 1000);
            let t_sec = t_ms / 1000;
            let sec = t_sec % 60;
            let min = (t_sec / 60) % 60;
            format!("{min:02}:{sec:02}")
        } else {
            format!("{t_ms}ms")
        }
    }

    /// Returns whole minutes (`as_seconds() / 60`).
    fn to_minutes(&self) -> i32 {
        (self.as_seconds() / 60) as i32
    }

    /// Returns whole seconds if valid, otherwise `0`.
    fn to_seconds(&self) -> i32 {
        if self.valid() {
            self.as_seconds() as i32
        } else {
            0
        }
    }

    /// Returns whole hours (`as_seconds() / 3600`).
    fn to_hours(&self) -> i32 {
        (self.as_seconds() / 3600) as i32
    }

    /// Returns whole milliseconds if valid, otherwise `0`.
    fn to_milliseconds(&self) -> i32 {
        if self.valid() {
            self.as_milliseconds() as i32
        } else {
            0
        }
    }
}

/// Duration wrapper corresponding to `VLCDuration` in `vlctick.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcDuration {
    ticks: VlcTick,
    valid: bool,
}

impl VlcDuration {
    /// Creates an invalid zero duration, matching `VLCDuration::VLCDuration()`.
    pub const fn invalid() -> Self {
        Self {
            ticks: 0,
            valid: false,
        }
    }

    /// Creates a valid duration from raw VLC ticks, matching `VLCDuration::VLCDuration(vlc_tick_t)`.
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks, valid: true }
    }

    /// Creates a valid duration from milliseconds, matching `VLCDuration::fromMS(int64_t)`.
    pub const fn from_ms(ms: i64) -> Self {
        Self::from_ticks(vlc_tick_from_ms(ms))
    }

    /// Sums a slice of durations, matching `VLCDuration::sum`.
    pub fn sum(durations: &[Self]) -> Self {
        durations.iter().copied().sum()
    }

    /// Converts the duration to floating-point seconds, matching `VLCDuration::toSecf()`.
    pub fn to_secf(self) -> f64 {
        self.ticks as f64 / CLOCK_FREQ as f64
    }

    /// Scales the duration by a `f32` scalar, matching `VLCDuration::scale(float)`.
    pub fn scale(self, scalar: f32) -> Self {
        if self.valid {
            Self::from_ticks((self.ticks as f64 * scalar as f64) as VlcTick)
        } else {
            Self::invalid()
        }
    }

    /// Compares raw tick magnitudes, matching `VLCDuration::operator>(const VLCDuration &)`.
    pub const fn gt_ticks(self, rhs: Self) -> bool {
        self.ticks > rhs.ticks
    }

    /// Returns `true` if this duration is valid.
    pub const fn valid(self) -> bool {
        self.valid
    }

    /// Returns the raw underlying `VlcTick`.
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    /// Converts the duration to milliseconds.
    pub const fn as_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.ticks)
    }

    /// Converts the duration to seconds.
    pub const fn as_seconds(self) -> i64 {
        sec_from_vlc_tick(self.ticks)
    }

    /// Returns `true` if valid and strictly less than 1 second.
    pub fn is_sub_second(self) -> bool {
        VlcTickOps::is_sub_second(&self)
    }

    /// Returns `true` if valid and strictly less than 1 hour.
    pub fn is_sub_hour(self) -> bool {
        VlcTickOps::is_sub_hour(&self)
    }

    /// Formats the duration as `HH:MM:SS` / `MM:SS` / `<ms> ms`.
    pub fn format_hms(self, format_flags: i32) -> String {
        VlcTickOps::format_hms(&self, format_flags)
    }

    /// Formats the duration as `HH:MM:SS` using `DEFAULT_FORMAT_FLAGS`.
    pub fn format_hms_default(self) -> String {
        VlcTickOps::format_hms(&self, DEFAULT_FORMAT_FLAGS)
    }

    /// Formats the duration in literal long form.
    pub fn format_long(self, format_flags: i32) -> String {
        VlcTickOps::format_long(&self, format_flags)
    }

    /// Formats the duration in literal long form using `DEFAULT_FORMAT_FLAGS`.
    pub fn format_long_default(self) -> String {
        VlcTickOps::format_long(&self, DEFAULT_FORMAT_FLAGS)
    }

    /// Formats the duration in compact short form.
    pub fn format_short(self, format_flags: i32) -> String {
        VlcTickOps::format_short(&self, format_flags)
    }

    /// Formats the duration in compact short form using `DEFAULT_FORMAT_FLAGS`.
    pub fn format_short_default(self) -> String {
        VlcTickOps::format_short(&self, DEFAULT_FORMAT_FLAGS)
    }

    /// Returns whole minutes.
    pub fn to_minutes(self) -> i32 {
        VlcTickOps::to_minutes(&self)
    }

    /// Returns whole seconds if valid, otherwise `0`.
    pub fn to_seconds(self) -> i32 {
        VlcTickOps::to_seconds(&self)
    }

    /// Returns whole hours.
    pub fn to_hours(self) -> i32 {
        VlcTickOps::to_hours(&self)
    }

    /// Returns whole milliseconds if valid, otherwise `0`.
    pub fn to_milliseconds(self) -> i32 {
        VlcTickOps::to_milliseconds(&self)
    }
}

impl VlcTickOps for VlcDuration {
    fn valid(&self) -> bool {
        self.valid
    }

    fn to_vlc_tick(&self) -> VlcTick {
        self.ticks
    }

    fn as_milliseconds(&self) -> i64 {
        ms_from_vlc_tick(self.ticks)
    }

    fn as_seconds(&self) -> i64 {
        sec_from_vlc_tick(self.ticks)
    }
}

impl PartialOrd for VlcDuration {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for VlcDuration {
    fn cmp(&self, other: &Self) -> Ordering {
        self.valid.cmp(&other.valid).then_with(|| self.ticks.cmp(&other.ticks))
    }
}

impl Mul<f64> for VlcDuration {
    type Output = Self;

    fn mul(self, rhs: f64) -> Self::Output {
        if self.valid {
            Self::from_ticks((self.ticks as f64 * rhs) as VlcTick)
        } else {
            Self::invalid()
        }
    }
}

impl Add for VlcDuration {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        if self.valid || rhs.valid {
            Self::from_ticks(self.ticks.saturating_add(rhs.ticks))
        } else {
            Self::invalid()
        }
    }
}

impl AddAssign for VlcDuration {
    fn add_assign(&mut self, rhs: Self) {
        self.valid |= rhs.valid;
        self.ticks = self.ticks.saturating_add(rhs.ticks);
    }
}

impl Sub for VlcDuration {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        if self.valid || rhs.valid {
            Self::from_ticks(self.ticks.saturating_sub(rhs.ticks))
        } else {
            Self::invalid()
        }
    }
}

impl SubAssign for VlcDuration {
    fn sub_assign(&mut self, rhs: Self) {
        self.valid |= rhs.valid;
        self.ticks = self.ticks.saturating_sub(rhs.ticks);
    }
}

impl Sum for VlcDuration {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::invalid(), |acc, item| acc + item)
    }
}

impl fmt::Display for VlcDuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_hms_default())
    }
}

/// Timestamp wrapper corresponding to `VLCTime` in `vlctick.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct VlcTime {
    ticks: VlcTick,
}

impl Default for VlcTime {
    fn default() -> Self {
        Self::invalid()
    }
}

impl VlcTime {
    /// Creates an invalid timestamp (`VLC_TICK_INVALID`), matching `VLCTime::VLCTime()`.
    pub const fn invalid() -> Self {
        Self {
            ticks: VLC_TICK_INVALID,
        }
    }

    /// Creates a timestamp from raw VLC ticks, matching `VLCTime::VLCTime(vlc_tick_t)`.
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks }
    }

    /// Creates a timestamp offset from `VLC_TICK_0` by a duration, matching `VLCTime::VLCTime(VLCDuration)`.
    pub const fn from_duration(duration: VlcDuration) -> Self {
        Self {
            ticks: VLC_TICK_0.saturating_add(duration.to_vlc_tick()),
        }
    }

    /// Scales the timestamp relative to `VLC_TICK_0`, matching `VLCTime::scale(float)`.
    pub fn scale(self, scalar: f32) -> Self {
        if !self.valid() {
            Self::invalid()
        } else {
            let offset = self.ticks.saturating_sub(VLC_TICK_0);
            Self::from_ticks(VLC_TICK_0.saturating_add((offset as f64 * scalar as f64) as VlcTick))
        }
    }

    /// Returns `true` if `ticks != VLC_TICK_INVALID`.
    pub const fn valid(self) -> bool {
        self.ticks != VLC_TICK_INVALID
    }

    /// Returns the raw underlying `VlcTick`.
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    /// Converts the timestamp relative to `VLC_TICK_0` into milliseconds.
    pub const fn as_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.ticks.saturating_sub(VLC_TICK_0))
    }

    /// Converts the timestamp relative to `VLC_TICK_0` into seconds.
    pub const fn as_seconds(self) -> i64 {
        sec_from_vlc_tick(self.ticks.saturating_sub(VLC_TICK_0))
    }

    /// Returns `true` if valid and strictly less than 1 second.
    pub fn is_sub_second(self) -> bool {
        VlcTickOps::is_sub_second(&self)
    }

    /// Returns `true` if valid and strictly less than 1 hour.
    pub fn is_sub_hour(self) -> bool {
        VlcTickOps::is_sub_hour(&self)
    }

    /// Formats the timestamp as `HH:MM:SS` / `MM:SS` / `<ms> ms`.
    pub fn format_hms(self, format_flags: i32) -> String {
        VlcTickOps::format_hms(&self, format_flags)
    }

    /// Formats the timestamp as `HH:MM:SS` using `DEFAULT_FORMAT_FLAGS`.
    pub fn format_hms_default(self) -> String {
        VlcTickOps::format_hms(&self, DEFAULT_FORMAT_FLAGS)
    }

    /// Formats the timestamp in literal long form.
    pub fn format_long(self, format_flags: i32) -> String {
        VlcTickOps::format_long(&self, format_flags)
    }

    /// Formats the timestamp in literal long form using `DEFAULT_FORMAT_FLAGS`.
    pub fn format_long_default(self) -> String {
        VlcTickOps::format_long(&self, DEFAULT_FORMAT_FLAGS)
    }

    /// Formats the timestamp in compact short form.
    pub fn format_short(self, format_flags: i32) -> String {
        VlcTickOps::format_short(&self, format_flags)
    }

    /// Formats the timestamp in compact short form using `DEFAULT_FORMAT_FLAGS`.
    pub fn format_short_default(self) -> String {
        VlcTickOps::format_short(&self, DEFAULT_FORMAT_FLAGS)
    }

    /// Returns whole minutes.
    pub fn to_minutes(self) -> i32 {
        VlcTickOps::to_minutes(&self)
    }

    /// Returns whole seconds if valid, otherwise `0`.
    pub fn to_seconds(self) -> i32 {
        VlcTickOps::to_seconds(&self)
    }

    /// Returns whole hours.
    pub fn to_hours(self) -> i32 {
        VlcTickOps::to_hours(&self)
    }

    /// Returns whole milliseconds if valid, otherwise `0`.
    pub fn to_milliseconds(self) -> i32 {
        VlcTickOps::to_milliseconds(&self)
    }
}

impl From<VlcDuration> for VlcTime {
    fn from(duration: VlcDuration) -> Self {
        Self::from_duration(duration)
    }
}

impl VlcTickOps for VlcTime {
    fn valid(&self) -> bool {
        VlcTime::valid(*self)
    }

    fn to_vlc_tick(&self) -> VlcTick {
        self.ticks
    }

    fn as_milliseconds(&self) -> i64 {
        VlcTime::as_milliseconds(*self)
    }

    fn as_seconds(&self) -> i64 {
        VlcTime::as_seconds(*self)
    }
}

impl Sub for VlcTime {
    type Output = VlcDuration;

    fn sub(self, rhs: Self) -> Self::Output {
        VlcDuration::from_ticks(self.ticks.saturating_sub(rhs.ticks))
    }
}

impl fmt::Display for VlcTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_hms_default())
    }
}

/// Namespace equivalent to `VLCTickForeign` QML registration boilerplate in `vlctick.hpp`.
pub mod vlc_tick_foreign {
    pub use super::FormatFlag;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_validity_and_arithmetic() {
        let invalid = VlcDuration::default();
        assert!(!invalid.valid());
        assert_eq!(invalid.format_hms_default(), "--:--");
        assert_eq!(invalid * 2.0, VlcDuration::invalid());

        let d1 = VlcDuration::from_ms(1_500);
        let d2 = VlcDuration::from_ms(2_500);
        let total = VlcDuration::sum(&[invalid, d1, d2]);
        assert!(total.valid());
        assert_eq!(total.as_milliseconds(), 4_000);
        assert_eq!(total.as_seconds(), 4);
        assert!((total.to_secf() - 4.0).abs() < 1e-9);

        let scaled = total.scale(0.5);
        assert_eq!(scaled.as_milliseconds(), 2_000);

        let mut acc = d2;
        acc -= d1;
        assert_eq!(acc.as_milliseconds(), 1_000);
        assert!(d2.gt_ticks(d1));
        assert!(d2 > d1);
    }

    #[test]
    fn time_validity_conversion_and_subtraction() {
        let invalid = VlcTime::default();
        assert!(!invalid.valid());
        assert_eq!(invalid.to_vlc_tick(), VLC_TICK_INVALID);
        assert_eq!(invalid.scale(2.0), VlcTime::invalid());
        assert_eq!(invalid.to_seconds(), 0);
        assert_eq!(invalid.to_milliseconds(), 0);

        let t1 = VlcTime::from_duration(VlcDuration::from_ms(1_250));
        let t2 = VlcTime::from_duration(VlcDuration::from_ms(3_750));
        assert!(t1.valid());
        assert!(t1 <= t2);

        let diff = t2 - t1;
        assert!(diff.valid());
        assert_eq!(diff.as_milliseconds(), 2_500);

        let scaled = t1.scale(2.0);
        assert_eq!(scaled.as_milliseconds(), 2_500);
    }

    #[test]
    fn formatting_hms_long_and_short() {
        let sub_sec = VlcDuration::from_ms(43);
        assert!(sub_sec.is_sub_second());
        assert!(sub_sec.is_sub_hour());
        assert_eq!(sub_sec.format_hms_default(), "43 ms");
        assert_eq!(sub_sec.format_hms(0), "00:00");
        assert_eq!(sub_sec.format_long_default(), "43 ms");
        assert_eq!(sub_sec.format_long(0), "0 sec");
        assert_eq!(sub_sec.format_short_default(), "43ms");
        assert_eq!(sub_sec.format_short(0), "00:00");

        let min_sec = VlcDuration::from_ms(162_400); // 2m 42.4s
        assert!(!min_sec.is_sub_second());
        assert!(min_sec.is_sub_hour());
        assert_eq!(min_sec.format_hms_default(), "02:42");
        assert_eq!(min_sec.format_long_default(), "2 min 42 s");
        assert_eq!(min_sec.format_short_default(), "02:42");

        let over_hour = VlcDuration::from_ms(3_725_000); // 1h 2m 5s
        assert!(!over_hour.is_sub_hour());
        assert_eq!(over_hour.format_hms_default(), "01:02:05");
        assert_eq!(over_hour.format_long_default(), "1 h 2 min");
        assert_eq!(over_hour.format_short_default(), "1h02");
        assert_eq!(over_hour.to_hours(), 1);
        assert_eq!(over_hour.to_minutes(), 62);
    }
}
