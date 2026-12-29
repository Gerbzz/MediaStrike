//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/tools/Conversions.hpp`
//! (with `IsoTime` and `UTCTime` parsing semantics matching `Conversions.cpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2015 VideoLAN and VLC Authors
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later)
//! / GNU General Public License (GPL-2.0-or-later).

use std::fmt;
use std::ops::Deref;
use std::str::FromStr;

use crate::prelude::*;

/// ISO 8601 duration converter (`IsoTime` in `Conversions.hpp`).
///
/// Parses an ISO 8601 duration string (e.g. `"PT0H9M56.46S"`) into a
/// microsecond-precision [`VlcTick`], or `-1` if the input does not start
/// with `'P'`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct IsoTime {
    time: VlcTick,
}

impl IsoTime {
    /// Parses an ISO 8601 duration string into an [`IsoTime`].
    pub fn new(str_val: &str) -> Self {
        Self {
            time: str_duration(str_val),
        }
    }

    /// Returns the converted duration in VLC ticks (microseconds), or `-1` on error.
    pub const fn as_tick(&self) -> VlcTick {
        self.time
    }

    /// Consumes `self` and returns the converted [`VlcTick`].
    pub const fn into_tick(self) -> VlcTick {
        self.time
    }
}

impl From<&str> for IsoTime {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for IsoTime {
    fn from(value: String) -> Self {
        Self::new(&value)
    }
}

impl From<IsoTime> for VlcTick {
    fn from(value: IsoTime) -> Self {
        value.time
    }
}

/// ISO 8601 UTC date/time converter (`UTCTime` in `Conversions.hpp`).
///
/// Parses an ISO 8601 timestamp (e.g. `"2020-05-15T12:30:45.250Z"` or
/// `"2020-05-15T12:30:45+02:00"`) into microseconds since the Unix epoch
/// (`1970-01-01T00:00:00Z`), or `0` (`VLC_TICK_INVALID`) on parse failure.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct UTCTime {
    t: VlcTick,
}

impl UTCTime {
    /// Parses an ISO 8601 UTC timestamp string into a [`UTCTime`].
    pub fn new(str_val: &str) -> Self {
        Self {
            t: parse_utc_time(str_val),
        }
    }

    /// Returns the UTC timestamp in VLC ticks (microseconds since Unix epoch),
    /// or `0` (`VLC_TICK_INVALID`) if parsing failed.
    pub const fn as_tick(&self) -> VlcTick {
        self.t
    }

    /// Consumes `self` and returns the converted [`VlcTick`].
    pub const fn into_tick(self) -> VlcTick {
        self.t
    }
}

impl From<&str> for UTCTime {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for UTCTime {
    fn from(value: String) -> Self {
        Self::new(&value)
    }
}

impl From<UTCTime> for VlcTick {
    fn from(value: UTCTime) -> Self {
        value.t
    }
}

/// C-locale integer parser (`template<typename T> class Integer` in `Conversions.hpp`).
///
/// Parses the input string using `"C"` (ASCII) numeric rules, defaulting to `0`
/// (`T::default()`) if parsing fails.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct Integer<T> {
    value: T,
}

impl<T> Integer<T>
where
    T: FromStr + Default + Copy,
{
    /// Parses `str_val` into `T` using `"C"`-locale semantics, defaulting to
    /// `T::default()` (`0`) on failure.
    pub fn new(str_val: &str) -> Self {
        let value = parse_c_locale_number::<T>(str_val).unwrap_or_default();
        Self { value }
    }

    /// Returns the parsed value.
    pub const fn value(&self) -> T {
        self.value
    }

    /// Consumes `self` and returns the inner `T`.
    pub const fn into_inner(self) -> T {
        self.value
    }
}

impl<T> Deref for Integer<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.value
    }
}

impl<T> From<&str> for Integer<T>
where
    T: FromStr + Default + Copy,
{
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl<T> From<String> for Integer<T>
where
    T: FromStr + Default + Copy,
{
    fn from(value: String) -> Self {
        Self::new(&value)
    }
}

impl<T: fmt::Display> fmt::Display for Integer<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.value.fmt(f)
    }
}

/// Decodes an ISO 8601 duration string into `VlcTick`, returning `-1` on error.
fn str_duration(duration: &str) -> VlcTick {
    let mut rest = match duration.strip_prefix('P') {
        Some(r) => r,
        None => return -1,
    };
    if rest.is_empty() {
        return 0;
    }

    let mut time_designator_reached = false;
    let mut res: VlcTick = 0;

    while !rest.is_empty() {
        let (number, after_num) = parse_c_double_prefix(rest);
        rest = after_num;

        let mul = match rest.as_bytes().first().copied() {
            Some(b'M') => {
                // 'M' means minutes after 'T', or months (unhandled) before 'T'.
                if time_designator_reached { 60.0 } else { 0.0 }
            }
            Some(b'Y') | Some(b'W') => 0.0,
            Some(b'D') => 86400.0,
            Some(b'T') => {
                time_designator_reached = true;
                0.0
            }
            Some(b'H') => 3600.0,
            Some(b'S') => 1.0,
            _ => 0.0,
        };

        res = res.saturating_add((CLOCK_FREQ as f64 * (mul * number)) as VlcTick);

        if let Some(ch) = rest.chars().next() {
            rest = &rest[ch.len_utf8()..];
        }
    }

    res
}

/// Parses a leading `"C"`-locale `f64` prefix (`vlc_strtod_c` semantics).
/// Returns `(0.0, input)` if no valid numeric prefix is present.
fn parse_c_double_prefix(input: &str) -> (f64, &str) {
    let s = input.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let b = s.as_bytes();
    let mut i = 0;

    if matches!(b.get(i), Some(b'+') | Some(b'-')) {
        i += 1;
    }

    let int_start = i;
    while matches!(b.get(i), Some(c) if c.is_ascii_digit()) {
        i += 1;
    }
    let has_int = i > int_start;

    let mut has_frac = false;
    if b.get(i) == Some(&b'.') {
        i += 1;
        let frac_start = i;
        while matches!(b.get(i), Some(c) if c.is_ascii_digit()) {
            i += 1;
        }
        has_frac = i > frac_start;
    }

    if !has_int && !has_frac {
        return (0.0, input);
    }

    let before_exp = i;
    if matches!(b.get(i), Some(b'e') | Some(b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+') | Some(b'-')) {
            i += 1;
        }
        let exp_start = i;
        while matches!(b.get(i), Some(c) if c.is_ascii_digit()) {
            i += 1;
        }
        if i == exp_start {
            i = before_exp;
        }
    }

    match s[..i].parse::<f64>() {
        Ok(v) if v.is_finite() => (v, &s[i..]),
        _ => (0.0, input),
    }
}

/// Lightweight `"C"`-locale stream reader matching the subset of `std::istringstream`
/// operations used by `UTCTime` in `Conversions.cpp`.
struct CStream<'a> {
    rem: &'a str,
    failed: bool,
    eof: bool,
}

impl<'a> CStream<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            rem: input,
            failed: false,
            eof: false,
        }
    }

    fn good(&self) -> bool {
        !self.failed && !self.eof
    }

    fn peek(&self) -> Option<u8> {
        if self.failed {
            None
        } else {
            self.rem.as_bytes().first().copied()
        }
    }

    fn ignore_one(&mut self) {
        if let Some(ch) = self.rem.chars().next() {
            self.rem = &self.rem[ch.len_utf8()..];
        } else {
            self.eof = true;
            self.failed = true;
        }
    }

    fn read_i32(&mut self) -> Option<i32> {
        let s = self.rem.trim_start_matches(|c: char| c.is_ascii_whitespace());
        if s.is_empty() {
            self.eof = true;
            self.failed = true;
            return None;
        }
        let b = s.as_bytes();
        let mut i = 0;

        if matches!(b.get(i), Some(b'+') | Some(b'-')) {
            i += 1;
        }
        let digit_start = i;
        while matches!(b.get(i), Some(c) if c.is_ascii_digit()) {
            i += 1;
        }

        if i == digit_start {
            self.failed = true;
            return None;
        }

        match s[..i].parse::<i32>() {
            Ok(v) => {
                self.rem = &s[i..];
                if self.rem.is_empty() {
                    self.eof = true;
                }
                Some(v)
            }
            Err(_) => {
                self.failed = true;
                None
            }
        }
    }

    fn read_token(&mut self) -> Option<&'a str> {
        let s = self.rem.trim_start_matches(|c: char| c.is_ascii_whitespace());
        if s.is_empty() {
            self.eof = true;
            self.failed = true;
            return None;
        }
        let end = s
            .find(|c: char| c.is_ascii_whitespace())
            .unwrap_or(s.len());
        self.rem = &s[end..];
        if self.rem.is_empty() {
            self.eof = true;
        }
        Some(&s[..end])
    }
}

fn parse_utc_time(input: &str) -> VlcTick {
    const YEAR: usize = 0;
    const MON: usize = 1;
    const DAY: usize = 2;
    const HOUR: usize = 3;
    const MIN: usize = 4;
    const SEC: usize = 5;

    let mut values = [0_i32; 6];
    let mut frac_num: i64 = 0;
    let mut frac_den: i64 = 0;
    let mut tz_minutes: i64 = 0;

    let mut stream = CStream::new(input);

    // Date: YYYY-MM-DD
    for i in YEAR..=DAY {
        if !stream.good() {
            break;
        }
        if i != YEAR {
            stream.ignore_one();
        }
        if stream.good() {
            if let Some(v) = stream.read_i32() {
                values[i] = v;
            }
        }
    }

    // Time: THH:MM:SS
    if stream.good() && stream.peek() == Some(b'T') {
        for val in &mut values[HOUR..=SEC] {
            if !stream.good() {
                break;
            }
            stream.ignore_one();
            if stream.good() {
                if let Some(v) = stream.read_i32() {
                    *val = v;
                }
            }
        }
    }

    // Fractional seconds: .fff...
    if stream.good() && stream.peek() == Some(b'.') {
        stream.ignore_one();
        frac_num = 0;
        frac_den = 1;
        while let Some(c) = stream.peek() {
            if !c.is_ascii_digit() {
                break;
            }
            // Cap denominator at 10^9 so microsecond precision is exact without i64 overflow.
            if frac_den < 1_000_000_000 {
                frac_num = frac_num * 10 + i64::from(c - b'0');
                frac_den *= 10;
            }
            stream.ignore_one();
        }
    }

    // Timezone: 'Z' or (+|-)HH[:MM|MM]
    if stream.good() && stream.peek() == Some(b'Z') {
        stream.ignore_one();
    } else if stream.good() && matches!(stream.peek(), Some(b'+') | Some(b'-')) {
        let sign: i64 = if stream.peek() == Some(b'+') { 1 } else { -1 };
        stream.ignore_one();

        if stream.good() {
            if let Some(tzspec) = stream.read_token() {
                if !tzspec.is_ascii() {
                    return VLC_TICK_INVALID;
                }
                let tz_res = if tzspec.len() >= 4 {
                    let hh = tzspec.get(..2).and_then(|s| s.parse::<i64>().ok());
                    let mm = if tzspec.len() == 5 && tzspec.as_bytes().get(2) == Some(&b':') {
                        tzspec.get(3..5).and_then(|s| s.parse::<i64>().ok())
                    } else {
                        tzspec.get(2..4).and_then(|s| s.parse::<i64>().ok())
                    };
                    match (hh, mm) {
                        (Some(h), Some(m)) => Some(sign * h * 60 + sign * m),
                        _ => None,
                    }
                } else {
                    tzspec.parse::<i64>().ok().map(|h| sign * h * 60)
                };

                match tz_res {
                    Some(tz) => tz_minutes = tz,
                    None => return VLC_TICK_INVALID,
                }
            }
        }
    }

    if stream.failed {
        return VLC_TICK_INVALID;
    }

    let days = days_from_civil(
        i64::from(values[YEAR]),
        i64::from(values[MON]),
        i64::from(values[DAY]),
    );
    let secs = days
        .saturating_mul(86_400)
        .saturating_add(i64::from(values[HOUR]).saturating_mul(3_600))
        .saturating_add(i64::from(values[MIN]).saturating_mul(60))
        .saturating_add(i64::from(values[SEC]))
        .saturating_add(tz_minutes.saturating_mul(-60));

    let mut t = vlc_tick_from_ms(secs.saturating_mul(1_000));
    if frac_den > 0 {
        let frac_ticks = (i128::from(CLOCK_FREQ) * i128::from(frac_num)) / i128::from(frac_den);
        t = t.saturating_add(frac_ticks as VlcTick);
    }
    t
}

/// Converts a Gregorian proleptic civil date `(year, month 1..=12, day 1..=31)`
/// to days since `1970-01-01` (pure-Rust equivalent of UTC `timegm` date math).
const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Parses a leading `"C"`-locale numeric token for `Integer<T>`, matching
/// `std::istringstream` extraction behavior.
fn parse_c_locale_number<T: FromStr>(input: &str) -> Option<T> {
    let trimmed = input.trim_start_matches(|c: char| c.is_ascii_whitespace());
    if let Ok(v) = trimmed
        .trim_end_matches(|c: char| c.is_ascii_whitespace())
        .parse::<T>()
    {
        return Some(v);
    }

    let b = trimmed.as_bytes();
    let mut i = 0;
    if matches!(b.get(i), Some(b'+') | Some(b'-')) {
        i += 1;
    }
    let int_start = i;
    while matches!(b.get(i), Some(c) if c.is_ascii_digit()) {
        i += 1;
    }
    if i > int_start {
        if let Ok(v) = trimmed[..i].parse::<T>() {
            return Some(v);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_time_parses_durations_and_errors() {
        // Example from upstream Conversions.cpp: "PT0H9M56.46S"
        let d = IsoTime::new("PT0H9M56.46S");
        assert_eq!(d.as_tick(), 596_460_000);
        assert_eq!(VlcTick::from(d), 596_460_000);

        // Days + hours + fractional seconds; pre-'T' 'M' (months) is ignored.
        let d2 = IsoTime::new("P1M2DT1H0.5S");
        assert_eq!(d2.as_tick(), (2 * 86_400 + 3_600) * CLOCK_FREQ + 500_000);

        // Invalid strings without leading 'P' yield -1.
        assert_eq!(IsoTime::new("T10S").as_tick(), -1);
        assert_eq!(IsoTime::new("").as_tick(), -1);
    }

    #[test]
    fn utc_time_parses_epoch_fractional_and_timezones() {
        assert_eq!(UTCTime::new("1970-01-01T00:00:00Z").as_tick(), 0);

        // 2020-05-15T12:30:45.250+02:00 == 2020-05-15T10:30:45.250Z
        let with_tz = UTCTime::new("2020-05-15T12:30:45.250+02:00");
        let utc_equiv = UTCTime::new("2020-05-15T10:30:45.25Z");
        assert_eq!(with_tz.as_tick(), utc_equiv.as_tick());
        assert!(with_tz.as_tick() > 0);

        // Compact negative offset (-0500)
        let neg_tz = UTCTime::new("2020-05-15T05:30:45.25-0500");
        assert_eq!(neg_tz.as_tick(), utc_equiv.as_tick());

        // Malformed inputs yield VLC_TICK_INVALID (0).
        assert_eq!(UTCTime::new("").as_tick(), VLC_TICK_INVALID);
        assert_eq!(UTCTime::new("not-a-date").as_tick(), VLC_TICK_INVALID);
    }

    #[test]
    fn integer_parses_c_locale_with_zero_fallback() {
        assert_eq!(Integer::<u32>::new("42").value(), 42);
        assert_eq!(*Integer::<i64>::new("  -12345  "), -12345);
        assert_eq!(Integer::<u64>::new("987px").value(), 987);
        assert_eq!(Integer::<i32>::new("abc").value(), 0);
        assert_eq!(Integer::<u16>::new("").value(), 0);
        assert_eq!(Integer::<u8>::new("99999").value(), 0);
    }
}
