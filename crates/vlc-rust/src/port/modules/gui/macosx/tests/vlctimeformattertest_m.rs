//! Pure-Rust port of `modules/gui/macosx/tests/VLCTimeFormatterTest.m` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/tests/VLCTimeFormatterTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with crate LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! This module provides a self-contained pure-Rust implementation of the
//! `VLCTimeFormatterTest` XCTest suite and the `VLCTimeFormatter`
//! time-formatting/parsing contract it verifies.

use crate::prelude::*;

/// Error message emitted by `VLCTimeFormatter` when a time string is empty or
/// contains more than three `:`-separated components.
pub const INVALID_TIME_FORMAT_ERROR: &str =
    "Cannot get bookmark time as invalid string format for time was received";

/// Pure-Rust counterpart of `VLCTimeFormatter` (`NSFormatter` subclass)
/// exercised by `VLCTimeFormatterTest`.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct VlcTimeFormatter;

impl VlcTimeFormatter {
    /// Creates a new time formatter.
    pub const fn new() -> Self {
        Self
    }

    /// Formats a time value in seconds as `"MM:SS"` or `"H:MM:SS"`, returning
    /// `"--:--"` for zero or negative values, matching `+[NSString stringWithTime:]`.
    pub fn format_time_seconds(seconds: i64) -> String {
        if seconds > 0 {
            if seconds >= 3600 {
                format!(
                    "{}:{:02}:{:02}",
                    seconds / 3600,
                    (seconds / 60) % 60,
                    seconds % 60
                )
            } else {
                format!("{:02}:{:02}", (seconds / 60) % 60, seconds % 60)
            }
        } else {
            "--:--".to_string()
        }
    }

    /// Formats an optional [`VlcValue::Int`] (in seconds) into a display time
    /// string, matching `-[VLCTimeFormatter stringForObjectValue:]`.
    ///
    /// Returns `None` when `obj` is `None` or not an integer `VlcValue::Int`.
    pub fn string_for_object_value(&self, obj: Option<&VlcValue>) -> Option<String> {
        match obj {
            Some(VlcValue::Int(seconds)) => Some(Self::format_time_seconds(*seconds)),
            _ => None,
        }
    }

    /// Parses `"SS"`, `"MM:SS"`, or `"H:MM:SS"` into milliseconds (`VlcValue::Int`),
    /// matching `-[VLCTimeFormatter getObjectValue:forString:errorDescription:]`.
    ///
    /// Rejects empty strings and strings with more than three `:`-separated
    /// components, clearing `object` to `None` and populating `error_description`.
    pub fn get_object_value(
        &self,
        string: &str,
        object: &mut Option<VlcValue>,
        error_description: Option<&mut Option<String>>,
    ) -> bool {
        if string.is_empty() {
            *object = None;
            if let Some(err) = error_description {
                *err = Some(INVALID_TIME_FORMAT_ERROR.to_string());
            }
            return false;
        }

        let components: Vec<&str> = string.split(':').collect();
        if components.len() > 3 {
            *object = None;
            if let Some(err) = error_description {
                *err = Some(INVALID_TIME_FORMAT_ERROR.to_string());
            }
            return false;
        }

        let total_seconds = match components.as_slice() {
            [secs] => parse_nsstring_long_long(secs),
            [mins, secs] => parse_nsstring_long_long(mins)
                .saturating_mul(60)
                .saturating_add(parse_nsstring_long_long(secs)),
            [hours, mins, secs] => parse_nsstring_long_long(hours)
                .saturating_mul(3600)
                .saturating_add(parse_nsstring_long_long(mins).saturating_mul(60))
                .saturating_add(parse_nsstring_long_long(secs)),
            _ => {
                *object = None;
                if let Some(err) = error_description {
                    *err = Some(INVALID_TIME_FORMAT_ERROR.to_string());
                }
                return false;
            }
        };

        let millis = total_seconds.saturating_mul(1000);
        *object = Some(VlcValue::Int(millis));
        true
    }

    /// Idiomatic Rust wrapper around [`Self::get_object_value`] returning
    /// milliseconds on success or [`VlcError::InvalidArg`] on failure.
    pub fn parse_time_ms(&self, string: &str) -> VlcResult<i64> {
        let mut object = None;
        let mut error = None;
        if self.get_object_value(string, &mut object, Some(&mut error)) {
            match object {
                Some(VlcValue::Int(ms)) => Ok(ms),
                _ => Err(VlcError::InvalidArg(
                    INVALID_TIME_FORMAT_ERROR.to_string(),
                )),
            }
        } else {
            Err(VlcError::InvalidArg(
                error.unwrap_or_else(|| INVALID_TIME_FORMAT_ERROR.to_string()),
            ))
        }
    }

    /// Converts a formatted time string into a [`VlcTick`] via `vlc_tick_from_ms`.
    pub fn parse_time_tick(&self, string: &str) -> VlcResult<VlcTick> {
        self.parse_time_ms(string).map(vlc_tick_from_ms)
    }
}

/// Parses leading optional-signed base-10 digits, mirroring `-[NSString longLongValue]`.
fn parse_nsstring_long_long(input: &str) -> i64 {
    let trimmed = input.trim_start();
    let mut bytes = trimmed.bytes().peekable();
    let negative = match bytes.peek().copied() {
        Some(b'-') => {
            bytes.next();
            true
        }
        Some(b'+') => {
            bytes.next();
            false
        }
        _ => false,
    };

    let mut acc: i64 = 0;
    for byte in bytes {
        if !byte.is_ascii_digit() {
            break;
        }
        let digit = (byte - b'0') as i64;
        acc = if negative {
            acc.saturating_mul(10).saturating_sub(digit)
        } else {
            acc.saturating_mul(10).saturating_add(digit)
        };
    }

    acc
}

/// Pure-Rust port of the `VLCTimeFormatterTest` (`XCTestCase`) test suite.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct VlcTimeFormatterTest;

impl VlcTimeFormatterTest {
    /// Creates a new `VlcTimeFormatterTest` runner instance.
    pub const fn new() -> Self {
        Self
    }

    /// Port of `-[VLCTimeFormatterTest testStringForObjectValue]`.
    pub fn test_string_for_object_value(&self) {
        let formatter = VlcTimeFormatter::new();

        assert_eq!(
            formatter.string_for_object_value(Some(&VlcValue::Int(83))),
            Some("01:23".to_string())
        );
        assert_eq!(
            formatter.string_for_object_value(Some(&VlcValue::Int(3601))),
            Some("1:00:01".to_string())
        );
        assert_eq!(
            formatter.string_for_object_value(Some(&VlcValue::Int(0))),
            Some("--:--".to_string())
        );
    }

    /// Port of `-[VLCTimeFormatterTest testGetObjectValueFromMinutesAndSeconds]`.
    pub fn test_get_object_value_from_minutes_and_seconds(&self) {
        let formatter = VlcTimeFormatter::new();
        let mut object: Option<VlcValue> = None;
        let mut error: Option<String> = None;

        assert!(formatter.get_object_value("01:23", &mut object, Some(&mut error)));
        assert_eq!(object, Some(VlcValue::Int(83_000)));
        assert_eq!(error, None);
    }

    /// Port of `-[VLCTimeFormatterTest testGetObjectValueFromSeconds]`.
    pub fn test_get_object_value_from_seconds(&self) {
        let formatter = VlcTimeFormatter::new();
        let mut object: Option<VlcValue> = None;

        assert!(formatter.get_object_value("83", &mut object, None));
        assert_eq!(object, Some(VlcValue::Int(83_000)));
    }

    /// Port of `-[VLCTimeFormatterTest testGetObjectValueFromHoursMinutesAndSeconds]`.
    pub fn test_get_object_value_from_hours_minutes_and_seconds(&self) {
        let formatter = VlcTimeFormatter::new();
        let mut object: Option<VlcValue> = None;

        assert!(formatter.get_object_value("1:02:03", &mut object, None));
        assert_eq!(object, Some(VlcValue::Int(3_723_000)));
    }

    /// Port of `-[VLCTimeFormatterTest testGetObjectValueRejectsInvalidComponentCount]`.
    pub fn test_get_object_value_rejects_invalid_component_count(&self) {
        let formatter = VlcTimeFormatter::new();
        let mut object: Option<VlcValue> = None;
        let mut error: Option<String> = None;

        assert!(!formatter.get_object_value("1:2:3:4", &mut object, Some(&mut error)));
        assert_eq!(object, None);
        assert!(error.is_some());

        object = None;
        error = None;
        assert!(!formatter.get_object_value("", &mut object, Some(&mut error)));
        assert_eq!(object, None);
        assert!(error.is_some());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_string_for_object_value() {
        VlcTimeFormatterTest::new().test_string_for_object_value();
    }

    #[test]
    fn test_get_object_value_from_minutes_and_seconds() {
        VlcTimeFormatterTest::new().test_get_object_value_from_minutes_and_seconds();
    }

    #[test]
    fn test_get_object_value_from_seconds() {
        VlcTimeFormatterTest::new().test_get_object_value_from_seconds();
    }

    #[test]
    fn test_get_object_value_from_hours_minutes_and_seconds() {
        VlcTimeFormatterTest::new().test_get_object_value_from_hours_minutes_and_seconds();
    }

    #[test]
    fn test_get_object_value_rejects_invalid_component_count() {
        VlcTimeFormatterTest::new().test_get_object_value_rejects_invalid_component_count();

        let formatter = VlcTimeFormatter::new();
        assert_eq!(
            formatter.string_for_object_value(Some(&VlcValue::Int(-5))),
            Some("--:--".to_string())
        );
        assert_eq!(formatter.string_for_object_value(None), None);
        assert_eq!(
            formatter.parse_time_tick("01:23"),
            Ok(vlc_tick_from_ms(83_000))
        );
        assert!(matches!(
            formatter.parse_time_ms("1:2:3:4"),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
