//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/tools/Conversions.cpp`
//! (and its paired header declarations in `modules/demux/adaptive/tools/Conversions.hpp`).
//!
//! Copyright © 2015 - VideoLAN and VLC Authors
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Converts floating-point seconds to `VlcTick`, matching VLC's `vlc_tick_from_sec(double)`.
#[inline]
fn vlc_tick_from_sec_f64(sec: f64) -> VlcTick {
    if !sec.is_finite() || sec == 0.0 {
        return 0;
    }
    let ticks = (sec * (CLOCK_FREQ as f64)).round();
    if ticks >= (i64::MAX as f64) {
        i64::MAX
    } else if ticks <= (i64::MIN as f64) {
        i64::MIN
    } else {
        ticks as VlcTick
    }
}

/// Converts fractional samples (`num / den` seconds) to `VlcTick`,
/// matching VLC's `vlc_tick_from_samples(num, den)`.
#[inline]
fn vlc_tick_from_samples(samples: i64, rate: i64) -> VlcTick {
    if rate <= 0 {
        return 0;
    }
    (((samples as i128) * (CLOCK_FREQ as i128)) / (rate as i128)) as VlcTick
}

/// C-locale `strtod` equivalent (`vlc_strtod_c`).
///
/// Parses an optional leading floating-point number in the `"C"` locale
/// (`[ws][+-]?([0-9]+(\.[0-9]*)?|\.[0-9]+)([eE][+-]?[0-9]+)?`) and returns
/// `(value, remaining_slice)`. If no valid number prefix is present, returns
/// `(0.0, input)`.
fn strtod_c(input: &str) -> (f64, &str) {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut pos = 0;

    while pos < len && matches!(bytes[pos], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        pos += 1;
    }
    let num_start = pos;

    if pos < len && (bytes[pos] == b'+' || bytes[pos] == b'-') {
        pos += 1;
    }

    let mut digits = 0usize;
    while pos < len && bytes[pos].is_ascii_digit() {
        pos += 1;
        digits += 1;
    }

    if pos < len && bytes[pos] == b'.' {
        pos += 1;
        while pos < len && bytes[pos].is_ascii_digit() {
            pos += 1;
            digits += 1;
        }
    }

    if digits == 0 {
        return (0.0, input);
    }

    let mut num_end = pos;
    if pos < len && (bytes[pos] == b'e' || bytes[pos] == b'E') {
        let mut exp_pos = pos + 1;
        if exp_pos < len && (bytes[exp_pos] == b'+' || bytes[exp_pos] == b'-') {
            exp_pos += 1;
        }
        let exp_start = exp_pos;
        while exp_pos < len && bytes[exp_pos].is_ascii_digit() {
            exp_pos += 1;
        }
        if exp_pos > exp_start {
            num_end = exp_pos;
        }
    }

    match input[num_start..num_end].parse::<f64>() {
        Ok(val) => (val, &input[num_end..]),
        Err(_) => (0.0, input),
    }
}

/// Decodes a duration as defined by ISO 8601 (e.g. `"PT0H9M56.46S"`).
///
/// Returns the duration in `VlcTick`, or `-1` if an error occurred
/// (for example, when the string does not begin with `'P'`).
pub fn str_duration(duration: &str) -> VlcTick {
    let mut rest = match duration.strip_prefix('P') {
        Some(r) => r,
        None => return -1,
    };

    let mut time_designator_reached = false;
    let mut res: VlcTick = 0;

    loop {
        let (number, after_num) = strtod_c(rest);
        rest = after_num;

        let mut mul = 0.0_f64;
        let designator = rest.chars().next();
        match designator {
            Some('M') => {
                // 'M' can mean month or minutes, if the 'T' flag has been reached.
                // Months are not handled.
                if time_designator_reached {
                    mul = 60.0;
                }
            }
            Some('Y') | Some('W') => {
                // Years and weeks are not handled.
            }
            Some('D') => {
                mul = 86_400.0;
            }
            Some('T') => {
                time_designator_reached = true;
            }
            Some('H') => {
                mul = 3_600.0;
            }
            Some('S') => {
                mul = 1.0;
            }
            _ => {}
        }

        if mul != 0.0 {
            res = res.saturating_add(vlc_tick_from_sec_f64(mul * number));
        }

        if let Some(ch) = designator {
            rest = &rest[ch.len_utf8()..];
        }

        if rest.is_empty() {
            break;
        }
    }

    res
}

/// Parses an ISO 8601 duration string into a `VlcTick`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct IsoTime {
    time: VlcTick,
}

impl IsoTime {
    /// Parses an ISO 8601 duration string (e.g. `"PT0H9M56.46S"`).
    pub fn new(s: &str) -> Self {
        Self {
            time: str_duration(s),
        }
    }

    /// Returns the decoded `VlcTick` duration (or `-1` on invalid input).
    pub const fn as_tick(&self) -> VlcTick {
        self.time
    }

    /// Consumes `self` and returns the decoded `VlcTick` duration.
    pub const fn to_tick(self) -> VlcTick {
        self.time
    }
}

impl From<IsoTime> for VlcTick {
    fn from(v: IsoTime) -> Self {
        v.time
    }
}

impl From<&IsoTime> for VlcTick {
    fn from(v: &IsoTime) -> Self {
        v.time
    }
}

impl From<&str> for IsoTime {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

/// Field indices matching the upstream `UTCTime` parsing array.
#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UtcTimeField {
    Year = 0,
    Mon = 1,
    Day = 2,
    Hour = 3,
    Min = 4,
    Sec = 5,
    FracNum = 6,
    FracDen = 7,
    Tz = 8,
}

/// Lightweight `"C"`-locale stream scanner emulating the subset of
/// `std::istringstream` behavior used by `UTCTime` and `Integer`.
struct CStreamScanner<'a> {
    bytes: &'a [u8],
    pos: usize,
    fail: bool,
    eof: bool,
}

impl<'a> CStreamScanner<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
            fail: false,
            eof: false,
        }
    }

    #[inline]
    fn good(&self) -> bool {
        !self.fail && !self.eof
    }

    #[inline]
    fn fail(&self) -> bool {
        self.fail
    }

    #[inline]
    fn peek(&mut self) -> Option<u8> {
        if self.pos < self.bytes.len() {
            Some(self.bytes[self.pos])
        } else {
            self.eof = true;
            None
        }
    }

    #[inline]
    fn ignore_one(&mut self) {
        if self.pos < self.bytes.len() {
            self.pos += 1;
        } else {
            self.eof = true;
        }
    }

    #[inline]
    fn is_c_space(b: u8) -> bool {
        matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && Self::is_c_space(self.bytes[self.pos]) {
            self.pos += 1;
        }
    }

    fn read_i64(&mut self) -> Option<i64> {
        if !self.good() {
            self.fail = true;
            return None;
        }
        self.skip_ws();
        if self.pos >= self.bytes.len() {
            self.eof = true;
            self.fail = true;
            return None;
        }

        let start = self.pos;
        if matches!(self.bytes[self.pos], b'+' | b'-') {
            self.pos += 1;
        }

        let digit_start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }

        if self.pos == digit_start {
            self.pos = start;
            self.fail = true;
            return None;
        }

        if self.pos >= self.bytes.len() {
            self.eof = true;
        }

        let slice = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        match slice.parse::<i64>() {
            Ok(v) => Some(v),
            Err(_) => {
                self.fail = true;
                None
            }
        }
    }

    fn read_token(&mut self) -> Option<&'a [u8]> {
        if !self.good() {
            self.fail = true;
            return None;
        }
        self.skip_ws();
        if self.pos >= self.bytes.len() {
            self.eof = true;
            self.fail = true;
            return None;
        }
        let start = self.pos;
        while self.pos < self.bytes.len() && !Self::is_c_space(self.bytes[self.pos]) {
            self.pos += 1;
        }
        if self.pos >= self.bytes.len() {
            self.eof = true;
        }
        Some(&self.bytes[start..self.pos])
    }
}

/// Parses an unsigned decimal prefix like `std::stoul` in the `"C"` locale.
fn parse_stoul_bytes(bytes: &[u8]) -> Option<i64> {
    let mut pos = 0;
    while pos < bytes.len() && CStreamScanner::is_c_space(bytes[pos]) {
        pos += 1;
    }
    if pos < bytes.len() && bytes[pos] == b'+' {
        pos += 1;
    }
    let start = pos;
    while pos < bytes.len() && bytes[pos].is_ascii_digit() {
        pos += 1;
    }
    if pos == start {
        return None;
    }
    let s = std::str::from_utf8(&bytes[start..pos]).ok()?;
    s.parse::<u64>().ok().and_then(|v| i64::try_from(v).ok())
}

/// Converts a civil date `(year, month 1..=12, day 1..=31)` to days since
/// 1970-01-01 in the proleptic Gregorian calendar (Howard Hinnant's algorithm).
#[inline]
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Pure-Rust replacement for POSIX `timegm` on UTC broken-down fields.
fn utc_to_unix_secs(year: i64, mon: i64, day: i64, hour: i64, min: i64, sec: i64) -> i64 {
    let total_months = year * 12 + (mon - 1);
    let norm_year = total_months.div_euclid(12);
    let norm_mon = total_months.rem_euclid(12) + 1;
    let days = days_from_civil(norm_year, norm_mon, day);
    days * 86_400 + hour * 3_600 + min * 60 + sec
}

/// Parses an ISO 8601 UTC timestamp (with optional fractional seconds and
/// `Z` / `±HH:MM` / `±HHMM` / `±HH` timezone offset) into a `VlcTick`
/// relative to the Unix epoch (`1970-01-01T00:00:00Z`).
///
/// On parse failure, stores `0` (`VLC_TICK_INVALID`), matching upstream `UTCTime`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct UTCTime {
    t: VlcTick,
}

impl UTCTime {
    /// Parses an ISO 8601 / XML Schema `dateTime` string into a UTC `VlcTick`.
    pub fn new(s: &str) -> Self {
        Self {
            t: Self::parse_utc_tick(s),
        }
    }

    fn parse_utc_tick(s: &str) -> VlcTick {
        let mut values = [0_i64; 9];
        let mut scanner = CStreamScanner::new(s);

        // Date: YYYY-MM-DD
        for i in (UtcTimeField::Year as usize)..=(UtcTimeField::Day as usize) {
            if !scanner.good() {
                break;
            }
            if i != UtcTimeField::Year as usize {
                scanner.ignore_one();
            }
            if scanner.good() {
                if let Some(v) = scanner.read_i64() {
                    values[i] = v;
                }
            }
        }

        // Time: THH:MM:SS
        if scanner.good() && scanner.peek() == Some(b'T') {
            for i in (UtcTimeField::Hour as usize)..=(UtcTimeField::Sec as usize) {
                if !scanner.good() {
                    break;
                }
                scanner.ignore_one();
                if scanner.good() {
                    if let Some(v) = scanner.read_i64() {
                        values[i] = v;
                    }
                }
            }
        }

        // Fractional seconds: .dddddd
        if scanner.good() && scanner.peek() == Some(b'.') {
            scanner.ignore_one();
            values[UtcTimeField::FracNum as usize] = 0;
            values[UtcTimeField::FracDen as usize] = 1;
            while scanner.good() {
                match scanner.peek() {
                    Some(c) if c.is_ascii_digit() => {
                        if values[UtcTimeField::FracDen as usize] <= 1_000_000_000 {
                            values[UtcTimeField::FracNum as usize] =
                                values[UtcTimeField::FracNum as usize] * 10 + (c - b'0') as i64;
                            values[UtcTimeField::FracDen as usize] *= 10;
                        }
                        scanner.ignore_one();
                    }
                    _ => break,
                }
            }
        }

        // Timezone: 'Z' or ('+' | '-')HH[:MM]
        if scanner.good() && scanner.peek() == Some(b'Z') {
            scanner.ignore_one();
        } else if scanner.good() && matches!(scanner.peek(), Some(b'+') | Some(b'-')) {
            let sign = if scanner.peek() == Some(b'+') { 1 } else { -1 };
            scanner.ignore_one();

            if scanner.good() {
                if let Some(tzspec) = scanner.read_token() {
                    if !scanner.fail() {
                        let tz = if tzspec.len() >= 4 {
                            let hours = match parse_stoul_bytes(&tzspec[0..2]) {
                                Some(h) => h,
                                None => return 0,
                            };
                            let mins_slice = if tzspec.len() == 5 && tzspec[2] == b':' {
                                &tzspec[3..5]
                            } else {
                                &tzspec[2..4]
                            };
                            let mins = match parse_stoul_bytes(mins_slice) {
                                Some(m) => m,
                                None => return 0,
                            };
                            sign * hours * 60 + sign * mins
                        } else {
                            let hours = match parse_stoul_bytes(tzspec) {
                                Some(h) => h,
                                None => return 0,
                            };
                            sign * hours * 60
                        };
                        values[UtcTimeField::Tz as usize] = tz;
                    }
                }
            }
        }

        if scanner.fail() {
            return 0;
        }

        let mut mst = utc_to_unix_secs(
            values[UtcTimeField::Year as usize],
            values[UtcTimeField::Mon as usize],
            values[UtcTimeField::Day as usize],
            values[UtcTimeField::Hour as usize],
            values[UtcTimeField::Min as usize],
            values[UtcTimeField::Sec as usize],
        );
        mst += values[UtcTimeField::Tz as usize] * -60;
        mst = mst.saturating_mul(1_000);

        let mut t = vlc_tick_from_ms(mst);
        let frac_den = values[UtcTimeField::FracDen as usize];
        if frac_den > 0 {
            t = t.saturating_add(vlc_tick_from_samples(
                values[UtcTimeField::FracNum as usize],
                frac_den,
            ));
        }
        t
    }

    /// Returns the UTC timestamp in `VlcTick` (or `0` on parse failure).
    pub const fn as_tick(&self) -> VlcTick {
        self.t
    }

    /// Consumes `self` and returns the UTC timestamp in `VlcTick`.
    pub const fn to_tick(self) -> VlcTick {
        self.t
    }
}

impl From<UTCTime> for VlcTick {
    fn from(v: UTCTime) -> Self {
        v.t
    }
}

impl From<&UTCTime> for VlcTick {
    fn from(v: &UTCTime) -> Self {
        v.t
    }
}

impl From<&str> for UTCTime {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

/// Helper trait for parsing C-locale decimal integers for [`Integer<T>`].
pub trait ParseCInt: Sized + Default {
    fn parse_c_int(s: &str) -> Option<Self>;
}

macro_rules! impl_parse_c_int {
    ($($t:ty),* $(,)?) => {
        $(
            impl ParseCInt for $t {
                fn parse_c_int(s: &str) -> Option<Self> {
                    let bytes = s.as_bytes();
                    let mut pos = 0;
                    while pos < bytes.len() && CStreamScanner::is_c_space(bytes[pos]) {
                        pos += 1;
                    }
                    let start = pos;
                    if pos < bytes.len() && matches!(bytes[pos], b'+' | b'-') {
                        pos += 1;
                    }
                    let digit_start = pos;
                    while pos < bytes.len() && bytes[pos].is_ascii_digit() {
                        pos += 1;
                    }
                    if pos == digit_start {
                        return None;
                    }
                    std::str::from_utf8(&bytes[start..pos]).ok()?.parse::<$t>().ok()
                }
            }
        )*
    };
}

impl_parse_c_int!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

/// Generic C-locale integer parser matching `template<typename T> class Integer`
/// from `Conversions.hpp`, defaulting to `0` on invalid input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Integer<T> {
    value: T,
}

impl<T: ParseCInt> Integer<T> {
    /// Parses `s` in the `"C"` locale, falling back to `T::default()` (`0`) on failure.
    pub fn new(s: &str) -> Self {
        Self {
            value: T::parse_c_int(s).unwrap_or_default(),
        }
    }

    /// Returns the parsed integer value.
    pub fn value(&self) -> T
    where
        T: Copy,
    {
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_time_parses_standard_durations() {
        assert_eq!(IsoTime::new("PT0H9M56.46S").as_tick(), 596_460_000);
        assert_eq!(
            IsoTime::new("P2DT3H4M5.5S").as_tick(),
            vlc_tick_from_sec(2 * 86_400 + 3 * 3_600 + 4 * 60 + 5) + 500_000
        );
        // Months, years, and weeks are ignored per upstream implementation.
        assert_eq!(IsoTime::new("P1Y2M3W4D").as_tick(), vlc_tick_from_sec(4 * 86_400));
        // Missing leading 'P' returns -1.
        assert_eq!(IsoTime::new("T10S").as_tick(), -1);
        assert_eq!(IsoTime::new("").as_tick(), -1);
    }

    #[test]
    fn utc_time_parses_epoch_fraction_and_timezones() {
        assert_eq!(UTCTime::new("1970-01-01T00:00:00Z").as_tick(), 0);
        assert_eq!(UTCTime::new("1970-01-01T00:00:01.250Z").as_tick(), 1_250_000);
        assert_eq!(
            UTCTime::new("1970-01-01T02:30:00+02:30").as_tick(),
            0
        );
        assert_eq!(
            UTCTime::new("1970-01-01T00:00:00-0100").as_tick(),
            vlc_tick_from_sec(3_600)
        );
        assert_eq!(
            UTCTime::new("1970-01-01T01:00:00+01").as_tick(),
            0
        );
    }

    #[test]
    fn utc_time_handles_leap_day_date_only_and_invalid() {
        // 2020-02-29T00:00:00Z is 18321 days after 1970-01-01.
        assert_eq!(
            UTCTime::new("2020-02-29T00:00:00Z").as_tick(),
            vlc_tick_from_sec(18_321 * 86_400)
        );
        // Date without time component defaults time to 00:00:00Z.
        assert_eq!(
            UTCTime::new("1970-01-02").as_tick(),
            vlc_tick_from_sec(86_400)
        );
        assert_eq!(UTCTime::new("not-a-timestamp").as_tick(), 0);
        assert_eq!(UTCTime::new("1970-01-01T00:00:00+bad").as_tick(), 0);
    }

    #[test]
    fn integer_parses_c_locale_values_and_defaults() {
        assert_eq!(Integer::<i32>::new("42").value(), 42);
        assert_eq!(Integer::<i64>::new("  -17abc").value(), -17);
        assert_eq!(Integer::<u32>::new("invalid").value(), 0);
    }
}
