//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/test/tools/Conversions.cpp`.
//!
//! Copyright (C) 2015-2020 VideoLabs, VideoLAN and VLC Authors.
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).
//!
//! Self-contained port of the adaptive demux `UTCTime` (ISO-8601 / RFC-3339 timestamp)
//! and `IsoTime` (ISO-8601 duration) converters together with the `Conversions_test`
//! verification suite from `modules/demux/adaptive/test/tools/Conversions.cpp`.

use crate::prelude::*;

/// ISO-8601 duration parser (`IsoTime` from `modules/demux/adaptive/tools/Conversions.cpp`).
///
/// Parses durations such as `"PT0H9M56.46S"`, `"P1D"`, `"PT2.5M"`, `"PT.5S"`,
/// returning microsecond `VlcTick` values, or `-1` on invalid input.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct IsoTime {
    time: VlcTick,
}

impl IsoTime {
    /// Parses an ISO-8601 duration string into `IsoTime`.
    ///
    /// Mirrors `str_duration` / `IsoTime::IsoTime(const std::string&)`.
    pub fn new(input: &str) -> Self {
        Self {
            time: str_duration(input),
        }
    }

    /// Returns the parsed duration in `VlcTick` microseconds (`-1` on error).
    pub const fn as_tick(self) -> VlcTick {
        self.time
    }
}

impl From<IsoTime> for VlcTick {
    fn from(value: IsoTime) -> Self {
        value.time
    }
}

/// ISO-8601 / RFC-3339 UTC timestamp parser (`UTCTime` from `modules/demux/adaptive/tools/Conversions.cpp`).
///
/// Parses timestamps such as `"1970-01-01T00:00:00.000+00:00"`, `"2019-06-11Z"`,
/// and `"2021-05-28T12:51:32.996000+00:00"` into Unix-epoch microsecond `VlcTick` values.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct UtcTime {
    t: VlcTick,
}

impl UtcTime {
    /// Parses a UTC timestamp string into `UtcTime` (`0` on parse failure).
    ///
    /// Mirrors `UTCTime::UTCTime(const std::string&)`.
    pub fn new(input: &str) -> Self {
        Self {
            t: parse_utc_time(input),
        }
    }

    /// Returns the parsed Unix-epoch timestamp in `VlcTick` microseconds.
    pub const fn as_tick(self) -> VlcTick {
        self.t
    }
}

impl From<UtcTime> for VlcTick {
    fn from(value: UtcTime) -> Self {
        value.t
    }
}

/// Generic ASCII integer parser mirroring `Integer<T>` from `Conversions.hpp`.
pub fn parse_integer_or_zero<T>(s: &str) -> T
where
    T: std::str::FromStr + Default,
{
    s.trim().parse::<T>().unwrap_or_default()
}

/// Parses a leading C-locale `f64` from `s` (mirroring `vlc_strtod_c`),
/// returning `(value, remaining_slice)`.
fn parse_f64_prefix(s: &str) -> (f64, &str) {
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let start = i;
    if i < len && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }

    let mut has_digits = false;
    while i < len && bytes[i].is_ascii_digit() {
        has_digits = true;
        i += 1;
    }
    if i < len && bytes[i] == b'.' {
        i += 1;
        while i < len && bytes[i].is_ascii_digit() {
            has_digits = true;
            i += 1;
        }
    }

    if !has_digits {
        return (0.0, s);
    }

    // Optional exponent (`e`/`E` [+/-] digits).
    let before_exp = i;
    if i < len && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut j = i + 1;
        if j < len && (bytes[j] == b'+' || bytes[j] == b'-') {
            j += 1;
        }
        let exp_digits_start = j;
        while j < len && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_digits_start {
            i = j;
        } else {
            i = before_exp;
        }
    }

    match s[start..i].parse::<f64>() {
        Ok(val) => (val, &s[i..]),
        Err(_) => (0.0, s),
    }
}

/// Decodes an ISO-8601 duration string into `VlcTick` microseconds (`-1` on error).
fn str_duration(duration: &str) -> VlcTick {
    let mut rest = match duration.strip_prefix('P') {
        Some(r) => r,
        None => return -1,
    };

    let mut time_designator_reached = false;
    let mut res: VlcTick = 0;

    while !rest.is_empty() {
        let (number, after_num) = parse_f64_prefix(rest);
        rest = after_num;

        let mut mul = 0.0_f64;
        let mut chars = rest.chars();
        if let Some(designator) = chars.next() {
            match designator {
                'M' => {
                    // 'M' means months before 'T' (ignored) and minutes after 'T'.
                    if time_designator_reached {
                        mul = 60.0;
                    }
                }
                'Y' | 'W' => {
                    // Years and weeks are not converted to fixed ticks upstream.
                }
                'D' => mul = 86400.0,
                'T' => time_designator_reached = true,
                'H' => mul = 3600.0,
                'S' => mul = 1.0,
                _ => {}
            }
            rest = chars.as_str();
        }

        let ticks = (mul * number * (CLOCK_FREQ as f64)).round() as VlcTick;
        res = res.saturating_add(ticks);
    }

    res
}

/// Parses a leading signed decimal `i32` (mirroring C++ `istringstream >> int`).
fn parse_i32_prefix(s: &str) -> Option<(i32, &str)> {
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let bytes = trimmed.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    if i < len && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let digit_start = i;
    while i < len && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == digit_start {
        return None;
    }

    let val = trimmed[..i].parse::<i32>().ok()?;
    Some((val, &trimmed[i..]))
}

/// Converts a UTC civil date/time to seconds since the Unix epoch (1970-01-01T00:00:00Z),
/// equivalent to `timegm(&tm)` for proleptic Gregorian dates.
fn civil_to_unix_seconds(year: i64, month: i64, day: i64, hour: i64, min: i64, sec: i64) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m_adj = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * m_adj + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400 + hour * 3_600 + min * 60 + sec
}

fn parse_utc_time(input: &str) -> VlcTick {
    // Indices: 0=year, 1=mon, 2=day, 3=hour, 4=min, 5=sec, 6=frac_num, 7=frac_den, 8=tz_min.
    let mut values = [0_i64; 9];
    let mut rest = input;
    let mut failed = false;

    // Date: YYYY-MM-DD
    for (i, slot) in values[0..=2].iter_mut().enumerate() {
        if i != 0 {
            let mut chars = rest.chars();
            if chars.next().is_none() {
                break;
            }
            rest = chars.as_str();
        }
        match parse_i32_prefix(rest) {
            Some((v, next)) => {
                *slot = v as i64;
                rest = next;
            }
            None => {
                failed = true;
                break;
            }
        }
    }

    // Time: THH:MM:SS
    if !failed && rest.starts_with('T') {
        for slot in &mut values[3..=5] {
            let mut chars = rest.chars();
            if chars.next().is_none() {
                break;
            }
            rest = chars.as_str();
            match parse_i32_prefix(rest) {
                Some((v, next)) => {
                    *slot = v as i64;
                    rest = next;
                }
                None => {
                    failed = true;
                    break;
                }
            }
        }
    }

    // Fractional seconds: .NNN...
    if !failed {
        if let Some(after_dot) = rest.strip_prefix('.') {
            rest = after_dot;
            let mut frac_num: i64 = 0;
            let mut frac_den: i64 = 1;
            let mut consumed = 0;
            for b in rest.bytes() {
                if !b.is_ascii_digit() {
                    break;
                }
                consumed += 1;
                if frac_den <= 1_000_000_000 {
                    frac_num = frac_num * 10 + (b - b'0') as i64;
                    frac_den *= 10;
                }
            }
            values[6] = frac_num;
            values[7] = frac_den;
            rest = &rest[consumed..];
        }
    }

    // Timezone: Z or +/-HH:MM / +/-HHMM / +/-H
    if !failed {
        if let Some(after_z) = rest.strip_prefix('Z') {
            let _ = after_z;
        } else if rest.starts_with('+') || rest.starts_with('-') {
            let sign: i64 = if rest.starts_with('+') { 1 } else { -1 };
            rest = &rest[1..];
            let tzspec = rest
                .trim_start_matches(|c: char| c.is_ascii_whitespace())
                .split(|c: char| c.is_ascii_whitespace())
                .next()
                .unwrap_or("");
            if tzspec.is_empty() {
                failed = true;
            } else if tzspec.len() >= 4 {
                let h = tzspec.get(0..2).and_then(|s| s.parse::<i64>().ok());
                let m = if tzspec.len() == 5 && tzspec.as_bytes().get(2) == Some(&b':') {
                    tzspec.get(3..5).and_then(|s| s.parse::<i64>().ok())
                } else {
                    tzspec.get(2..4).and_then(|s| s.parse::<i64>().ok())
                };
                match (h, m) {
                    (Some(hh), Some(mm)) => values[8] = sign * (hh * 60 + mm),
                    _ => failed = true,
                }
            } else {
                match tzspec.parse::<i64>() {
                    Ok(hh) => values[8] = sign * hh * 60,
                    Err(_) => failed = true,
                }
            }
        }
    }

    if failed {
        return 0;
    }

    let mut sec = civil_to_unix_seconds(
        values[0],
        values[1],
        values[2],
        values[3],
        values[4],
        values[5],
    );
    sec += values[8] * -60;

    let mut tick = vlc_tick_from_sec(sec);
    if values[7] > 0 {
        let frac_ticks = ((values[6] as i128) * (CLOCK_FREQ as i128) / (values[7] as i128)) as i64;
        tick = tick.saturating_add(frac_ticks);
    }
    tick
}

/// Runs all assertions from upstream `Conversions_test()`, returning `0` on success.
///
/// Mirrors `int Conversions_test()` in `modules/demux/adaptive/test/tools/Conversions.cpp`.
pub fn conversions_test() -> i32 {
    assert_eq!(UtcTime::new("1970-01-01T00:00:00.000+00:00").as_tick(), 0);
    assert_eq!(UtcTime::new("1970-01-01T10:00:00.000+10:00").as_tick(), 0);
    assert_eq!(
        UtcTime::new("1970-01-01T02:00:00.000+01:02").as_tick(),
        vlc_tick_from_sec(7200 - 3720)
    );
    assert_eq!(
        UtcTime::new("1970-01-01T02:00:00.000+0102").as_tick(),
        vlc_tick_from_sec(7200 - 3720)
    );
    assert_eq!(
        UtcTime::new("1970-01-01T01:10:00.000+1").as_tick(),
        vlc_tick_from_sec(10 * 60)
    );
    assert_eq!(
        UtcTime::new("2019-06-11Z").as_tick(),
        vlc_tick_from_sec(1560211200)
    );
    assert_eq!(
        UtcTime::new("2019-06-11T16:52:05.100Z").as_tick(),
        vlc_tick_from_sec(1560271925) + vlc_tick_from_ms(100)
    );
    assert_eq!(
        UtcTime::new("2019-06-11T16:52:05.012Z").as_tick(),
        vlc_tick_from_sec(1560271925) + vlc_tick_from_ms(12)
    );
    assert_eq!(UtcTime::new("T16:52:05.012Z").as_tick(), 0);

    // Check non-ms fractional
    assert_eq!(
        UtcTime::new("2021-05-28T12:51:32+00:00").as_tick(),
        vlc_tick_from_sec(1622206292)
    );
    assert_eq!(
        UtcTime::new("2021-05-28T12:51:32.996000+00:00").as_tick(),
        vlc_tick_from_sec(1622206292) + vlc_tick_from_ms(996)
    );

    assert_eq!(
        IsoTime::new("PT0H9M56.46S").as_tick(),
        vlc_tick_from_sec(9 * 60 + 56) + vlc_tick_from_ms(460)
    );
    assert_eq!(IsoTime::new("HELLO").as_tick(), -1);
    assert_eq!(IsoTime::new("P1D").as_tick(), vlc_tick_from_sec(86400));
    assert_eq!(IsoTime::new("PT2.5M").as_tick(), vlc_tick_from_sec(150));
    assert_eq!(IsoTime::new("PT").as_tick(), 0);
    assert_eq!(IsoTime::new("PT.5S").as_tick(), vlc_tick_from_ms(500));
    assert_eq!(IsoTime::new("PT.010S").as_tick(), vlc_tick_from_ms(10));

    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_conversions_test_suite() {
        assert_eq!(conversions_test(), 0);
    }

    #[test]
    fn utc_time_negative_offsets_and_edge_cases() {
        assert_eq!(
            UtcTime::new("1969-12-31T23:00:00-01:00").as_tick(),
            0
        );
        assert_eq!(UtcTime::new("").as_tick(), 0);
        assert_eq!(UtcTime::new("not-a-date").as_tick(), 0);
        assert_eq!(VlcTick::from(UtcTime::new("2019-06-11Z")), vlc_tick_from_sec(1560211200));
    }

    #[test]
    fn iso_time_duration_edge_cases() {
        assert_eq!(IsoTime::new("").as_tick(), -1);
        assert_eq!(IsoTime::new("P1Y2M3DT4H5M6S").as_tick(), vlc_tick_from_sec(3 * 86400 + 4 * 3600 + 5 * 60 + 6));
        assert_eq!(VlcTick::from(IsoTime::new("PT1.25S")), vlc_tick_from_ms(1250));
    }

    #[test]
    fn integer_helper_defaults_on_invalid() {
        assert_eq!(parse_integer_or_zero::<i64>(" 42 "), 42);
        assert_eq!(parse_integer_or_zero::<u32>("invalid"), 0);
    }
}
