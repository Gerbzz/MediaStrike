//! Pure-Rust port of `videolan/vlc` upstream file:
//! `modules/gui/macosx/views/VLCTimeFormatter.h`
//!
//! Original copyright and license:
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! Compatible with MediaStrike's LGPL-2.1-or-later / GPL-2.0-or-later crate.
//!
//! `VLCTimeFormatter.h` declares `VLCTimeFormatter`, an `NSFormatter` subclass
//! for formatting playback times and parsing colon-delimited bookmark time
//! strings in the macOS interface module.

use std::fmt;

use crate::prelude::*;

/// Display string returned for undefined or non-positive time values.
pub const VLC_TIME_UNDEFINED_STR: &str = "--:--";

/// Maximum number of colon-delimited components accepted when parsing a time
/// string (`SS`, `MM:SS`, or `HH:MM:SS`).
pub const VLC_TIME_MAX_COMPONENTS: usize = 3;

/// Error message matching upstream `VLCTimeFormatter` when an empty or
/// malformed time string is supplied.
pub const VLC_TIME_INVALID_FORMAT_ERROR: &str =
    "Cannot get bookmark time as invalid string format for time was received";

/// Pure-Rust contract mirroring Foundation's `NSFormatter` interface
/// (`-stringForObjectValue:` and `-getObjectValue:forString:errorDescription:`).
pub trait NsFormatter {
    /// Native value type formatted and parsed by this formatter.
    type Value;

    /// Formats `value` into a human-readable string (`stringForObjectValue:`).
    fn string_for_object_value(&self, value: &Self::Value) -> String;

    /// Parses `string` into a typed `Value` (`getObjectValue:forString:errorDescription:`).
    fn get_object_value(&self, string: &str) -> VlcResult<Self::Value>;

    /// Returns a string suitable for inline editing (`editingStringForObjectValue:`).
    fn editing_string_for_object_value(&self, value: &Self::Value) -> String {
        self.string_for_object_value(value)
    }
}

/// Pure-Rust representation of `@interface VLCTimeFormatter : NSFormatter`.
///
/// Formats integer second counts as `MM:SS` / `H:MM:SS` (or `--:--` for
/// non-positive durations) and parses `SS`, `MM:SS`, or `HH:MM:SS` bookmark
/// time strings into millisecond values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VlcTimeFormatter;

impl VlcTimeFormatter {
    /// Creates a new `VlcTimeFormatter` instance.
    pub const fn new() -> Self {
        Self
    }

    /// Formats a duration expressed in whole seconds into `MM:SS` or `H:MM:SS`,
    /// returning [`VLC_TIME_UNDEFINED_STR`] when `seconds <= 0`.
    pub fn format_seconds(&self, seconds: i64) -> String {
        if seconds <= 0 {
            return VLC_TIME_UNDEFINED_STR.to_owned();
        }
        if seconds >= 3_600 {
            let hours = seconds / 3_600;
            let minutes = (seconds / 60) % 60;
            let secs = seconds % 60;
            format!("{hours}:{minutes:02}:{secs:02}")
        } else {
            let minutes = (seconds / 60) % 60;
            let secs = seconds % 60;
            format!("{minutes:02}:{secs:02}")
        }
    }

    /// Formats a duration expressed in milliseconds using whole seconds.
    pub fn format_ms(&self, ms: i64) -> String {
        self.format_seconds(ms / 1_000)
    }

    /// Formats a [`VlcTick`] duration using [`sec_from_vlc_tick`], returning
    /// [`VLC_TIME_UNDEFINED_STR`] for invalid or non-positive ticks.
    pub fn format_tick(&self, tick: VlcTick) -> String {
        if tick <= VLC_TICK_INVALID {
            return VLC_TIME_UNDEFINED_STR.to_owned();
        }
        self.format_seconds(sec_from_vlc_tick(tick))
    }

    /// Parses a colon-delimited time string (`SS`, `MM:SS`, or `HH:MM:SS`)
    /// into a [`VlcTick`] value via [`vlc_tick_from_ms`].
    pub fn parse_to_tick(&self, string: &str) -> VlcResult<VlcTick> {
        let ms = self.get_object_value(string)?;
        Ok(vlc_tick_from_ms(ms))
    }

    fn parse_component(part: &str) -> VlcResult<i64> {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg(
                VLC_TIME_INVALID_FORMAT_ERROR.to_owned(),
            ));
        }
        trimmed
            .parse::<i64>()
            .map_err(|_| VlcError::InvalidArg(VLC_TIME_INVALID_FORMAT_ERROR.to_owned()))
    }
}

impl NsFormatter for VlcTimeFormatter {
    type Value = i64;

    fn string_for_object_value(&self, value: &Self::Value) -> String {
        self.format_seconds(*value)
    }

    fn get_object_value(&self, string: &str) -> VlcResult<Self::Value> {
        if string.is_empty() {
            return Err(VlcError::InvalidArg(
                VLC_TIME_INVALID_FORMAT_ERROR.to_owned(),
            ));
        }

        let parts: Vec<&str> = string.split(':').collect();
        if parts.len() > VLC_TIME_MAX_COMPONENTS {
            return Err(VlcError::InvalidArg(
                VLC_TIME_INVALID_FORMAT_ERROR.to_owned(),
            ));
        }

        let total_seconds: i64 = match parts.as_slice() {
            [s] => Self::parse_component(s)?,
            [m, s] => {
                let mins = Self::parse_component(m)?;
                let secs = Self::parse_component(s)?;
                mins.checked_mul(60)
                    .and_then(|v| v.checked_add(secs))
                    .ok_or_else(|| {
                        VlcError::InvalidArg(VLC_TIME_INVALID_FORMAT_ERROR.to_owned())
                    })?
            }
            [h, m, s] => {
                let hours = Self::parse_component(h)?;
                let mins = Self::parse_component(m)?;
                let secs = Self::parse_component(s)?;
                hours
                    .checked_mul(3_600)
                    .and_then(|v| mins.checked_mul(60).and_then(|m_sec| v.checked_add(m_sec)))
                    .and_then(|v| v.checked_add(secs))
                    .ok_or_else(|| {
                        VlcError::InvalidArg(VLC_TIME_INVALID_FORMAT_ERROR.to_owned())
                    })?
            }
            _ => {
                return Err(VlcError::InvalidArg(
                    VLC_TIME_INVALID_FORMAT_ERROR.to_owned(),
                ));
            }
        };

        total_seconds
            .checked_mul(1_000)
            .ok_or_else(|| VlcError::InvalidArg(VLC_TIME_INVALID_FORMAT_ERROR.to_owned()))
    }
}

impl fmt::Display for VlcTimeFormatter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VLCTimeFormatter")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_seconds_and_undefined_values() {
        let formatter = VlcTimeFormatter::new();
        assert_eq!(formatter.string_for_object_value(&0), "--:--");
        assert_eq!(formatter.string_for_object_value(&-5), "--:--");
        assert_eq!(formatter.string_for_object_value(&42), "00:42");
        assert_eq!(formatter.string_for_object_value(&125), "02:05");
        assert_eq!(formatter.string_for_object_value(&3_661), "1:01:01");
        assert_eq!(formatter.editing_string_for_object_value(&90), "01:30");
    }

    #[test]
    fn parses_one_two_and_three_component_strings_to_ms() {
        let formatter = VlcTimeFormatter::default();
        assert_eq!(formatter.get_object_value("45"), Ok(45_000));
        assert_eq!(formatter.get_object_value("02:05"), Ok(125_000));
        assert_eq!(formatter.get_object_value("1:02:03"), Ok(3_723_000));
        assert_eq!(formatter.to_string(), "VLCTimeFormatter");
    }

    #[test]
    fn rejects_empty_overlong_and_non_numeric_inputs() {
        let formatter = VlcTimeFormatter::new();
        assert!(matches!(
            formatter.get_object_value(""),
            Err(VlcError::InvalidArg(ref msg)) if msg == VLC_TIME_INVALID_FORMAT_ERROR
        ));
        assert!(matches!(
            formatter.get_object_value("1:2:3:4"),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            formatter.get_object_value("01:ab"),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            formatter.get_object_value(":30"),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn converts_and_formats_vlc_ticks() {
        let formatter = VlcTimeFormatter::new();
        assert_eq!(formatter.format_tick(VLC_TICK_INVALID), "--:--");
        assert_eq!(formatter.format_tick(vlc_tick_from_sec(95)), "01:35");
        assert_eq!(formatter.format_ms(95_000), "01:35");
        assert_eq!(
            formatter.parse_to_tick("01:35"),
            Ok(vlc_tick_from_sec(95))
        );
    }
}
