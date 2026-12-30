//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCTimeFormatter.m`
//! (and its companion header `modules/gui/macosx/views/VLCTimeFormatter.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2024 VLC authors and VideoLAN (Author: Claudio Cambra)
//! - Upstream license: GPL-2.0-or-later (project provenance: LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! `VLCTimeFormatter` formats playback times (in seconds) into `MM:SS` or `H:MM:SS`
//! strings (`--:--` for non-positive values, matching `[NSString stringWithTime:]`)
//! and parses colon-separated time strings (`SS`, `MM:SS`, `HH:MM:SS`) into
//! millisecond timestamps (`i64`).

use crate::prelude::*;

/// Error message returned by `VLCTimeFormatter::get_object_value` when an empty
/// string or a string with more than 3 colon-separated components is supplied.
pub const INVALID_TIME_FORMAT_ERROR: &str =
    "Cannot get bookmark time as invalid string format for time was received";

/// Placeholder string returned when formatting a non-positive time value.
pub const UNDEFINED_TIME_STRING: &str = "--:--";

/// Milliseconds per second.
pub const MS_PER_SEC: i64 = 1_000;

/// Seconds per minute.
pub const SECS_PER_MIN: i64 = 60;

/// Seconds per hour.
pub const SECS_PER_HOUR: i64 = 3_600;

/// Formatter for macOS bookmark/playback time strings (`VLCTimeFormatter` in `NSFormatter`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VLCTimeFormatter;

impl VLCTimeFormatter {
    /// Creates a new `VLCTimeFormatter` instance.
    pub const fn new() -> Self {
        Self
    }

    /// Formats a time value in seconds as a human-readable time string.
    ///
    /// Mirrors `-[VLCTimeFormatter stringForObjectValue:]`, which delegates to
    /// `[NSString stringWithTime:time.longLongValue]`:
    /// - Values `<= 0` produce `"--:--"`.
    /// - Values `>= 3600` produce `"H:MM:SS"`.
    /// - Values in `1..3600` produce `"MM:SS"`.
    pub fn string_for_object_value(&self, time_seconds: i64) -> String {
        format_time_seconds(time_seconds)
    }

    /// Formats a dynamically typed [`VlcValue`] containing a numeric time in seconds.
    ///
    /// Mirrors the `NSParameterAssert([obj isKindOfClass:NSNumber.class])` check
    /// in `-[VLCTimeFormatter stringForObjectValue:]`, returning `VlcError::InvalidArg`
    /// if `obj` is not numeric (`VlcValue::Int` or `VlcValue::Float`).
    pub fn string_for_value(&self, obj: &VlcValue) -> VlcResult<String> {
        match *obj {
            VlcValue::Int(secs) => Ok(self.string_for_object_value(secs)),
            VlcValue::Float(secs) => Ok(self.string_for_object_value(secs as i64)),
            _ => Err(VlcError::InvalidArg(
                "VLCTimeFormatter expects a numeric VlcValue".to_string(),
            )),
        }
    }

    /// Parses a colon-separated time string (`SS`, `MM:SS`, or `H:MM:SS`) into milliseconds.
    ///
    /// Mirrors `-[VLCTimeFormatter getObjectValue:forString:errorDescription:]`:
    /// - Returns `Err(INVALID_TIME_FORMAT_ERROR)` if `string` is empty or has more than 3
    ///   `:`-separated components.
    /// - Parses each component using `NSString.longLongValue` semantics and converts the
    ///   resulting seconds total to milliseconds (`* 1000`).
    pub fn get_object_value(&self, string: &str) -> Result<i64, &'static str> {
        if string.is_empty() {
            return Err(INVALID_TIME_FORMAT_ERROR);
        }

        let mut parts = [0i64; 3];
        let mut count = 0usize;

        for component in string.split(':') {
            if count >= 3 {
                return Err(INVALID_TIME_FORMAT_ERROR);
            }
            parts[count] = parse_cocoa_long_long(component);
            count += 1;
        }

        let total_seconds = match count {
            1 => parts[0],
            2 => parts[0]
                .saturating_mul(SECS_PER_MIN)
                .saturating_add(parts[1]),
            3 => parts[0]
                .saturating_mul(SECS_PER_HOUR)
                .saturating_add(parts[1].saturating_mul(SECS_PER_MIN))
                .saturating_add(parts[2]),
            _ => return Err(INVALID_TIME_FORMAT_ERROR),
        };

        Ok(total_seconds.saturating_mul(MS_PER_SEC))
    }

    /// Parses a colon-separated time string into milliseconds using `VlcResult`.
    pub fn parse_time_ms(&self, string: &str) -> VlcResult<i64> {
        self.get_object_value(string)
            .map_err(|msg| VlcError::InvalidArg(msg.to_string()))
    }

    /// Parses a colon-separated time string into a [`VlcValue::Int`] containing milliseconds.
    pub fn get_vlc_value(&self, string: &str) -> VlcResult<VlcValue> {
        self.parse_time_ms(string).map(VlcValue::Int)
    }

    /// Parses a colon-separated time string into a microsecond-precision [`VlcTick`].
    pub fn tick_from_string(&self, string: &str) -> VlcResult<VlcTick> {
        self.parse_time_ms(string).map(vlc_tick_from_ms)
    }

    /// Formats a [`VlcTick`] (in microseconds) as a playback time string.
    ///
    /// Returns `"--:--"` for `VLC_TICK_INVALID` or non-positive second counts.
    pub fn string_from_tick(&self, tick: VlcTick) -> String {
        if tick == VLC_TICK_INVALID {
            return UNDEFINED_TIME_STRING.to_string();
        }
        self.string_for_object_value(sec_from_vlc_tick(tick))
    }
}

/// Formats seconds according to VLC macOS `[NSString stringWithTime:]`.
pub fn format_time_seconds(time: i64) -> String {
    if time > 0 {
        if time >= SECS_PER_HOUR {
            format!(
                "{}:{:02}:{:02}",
                time / SECS_PER_HOUR,
                (time / SECS_PER_MIN) % SECS_PER_MIN,
                time % SECS_PER_MIN
            )
        } else {
            format!(
                "{:02}:{:02}",
                (time / SECS_PER_MIN) % SECS_PER_MIN,
                time % SECS_PER_MIN
            )
        }
    } else {
        UNDEFINED_TIME_STRING.to_string()
    }
}

/// Parses a decimal prefix matching Cocoa `-[NSString longLongValue]` behavior:
/// skips leading whitespace, reads an optional `+`/`-` sign, parses consecutive
/// ASCII digits (saturating on `i64` overflow), and returns `0` when no digits exist.
fn parse_cocoa_long_long(s: &str) -> i64 {
    let bytes = s.trim_start().as_bytes();
    if bytes.is_empty() {
        return 0;
    }

    let (negative, mut idx) = match bytes[0] {
        b'-' => (true, 1),
        b'+' => (false, 1),
        _ => (false, 0),
    };

    let mut has_digit = false;
    let mut acc: i64 = 0;

    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        has_digit = true;
        let digit = (bytes[idx] - b'0') as i64;
        acc = if negative {
            acc.saturating_mul(10).saturating_sub(digit)
        } else {
            acc.saturating_mul(10).saturating_add(digit)
        };
        idx += 1;
    }

    if has_digit { acc } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_seconds_matching_nsstring_with_time() {
        let fmt = VLCTimeFormatter::new();
        assert_eq!(fmt.string_for_object_value(0), "--:--");
        assert_eq!(fmt.string_for_object_value(-5), "--:--");
        assert_eq!(fmt.string_for_object_value(5), "00:05");
        assert_eq!(fmt.string_for_object_value(65), "01:05");
        assert_eq!(fmt.string_for_object_value(3599), "59:59");
        assert_eq!(fmt.string_for_object_value(3600), "1:00:00");
        assert_eq!(fmt.string_for_object_value(36615), "10:10:15");
    }

    #[test]
    fn parses_one_two_and_three_component_strings_to_ms() {
        let fmt = VLCTimeFormatter::new();
        assert_eq!(fmt.get_object_value("42"), Ok(42_000));
        assert_eq!(fmt.get_object_value("02:30"), Ok(150_000));
        assert_eq!(fmt.get_object_value("1:02:03"), Ok(3_723_000));
        assert_eq!(fmt.get_object_value("0:00:00"), Ok(0));
    }

    #[test]
    fn rejects_empty_and_too_many_colons() {
        let fmt = VLCTimeFormatter::new();
        assert_eq!(fmt.get_object_value(""), Err(INVALID_TIME_FORMAT_ERROR));
        assert_eq!(
            fmt.get_object_value("1:2:3:4"),
            Err(INVALID_TIME_FORMAT_ERROR)
        );
        assert!(matches!(
            fmt.parse_time_ms("1:2:3:4"),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn handles_vlc_value_and_tick_conversions() {
        let fmt = VLCTimeFormatter::new();
        assert_eq!(
            fmt.string_for_value(&VlcValue::Int(125)).unwrap(),
            "02:05"
        );
        assert!(matches!(
            fmt.string_for_value(&VlcValue::String("125".to_string())),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(fmt.tick_from_string("01:30").unwrap(), vlc_tick_from_ms(90_000));
        assert_eq!(fmt.string_from_tick(vlc_tick_from_sec(3661)), "1:01:01");
        assert_eq!(fmt.string_from_tick(VLC_TICK_INVALID), "--:--");
    }
}
