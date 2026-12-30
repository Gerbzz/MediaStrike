//! Pure-Rust port of `modules/gui/macosx/extensions/VLCHexNumberFormatter.m`
//! (and `VLCHexNumberFormatter.h`) from `videolan/vlc`.
//!
//! Copyright (C) 2017 VLC authors and VideoLAN
//! Authors: Marvin Scholz <epirat07 at gmail dot com>
//!
//! Upstream provenance: GPL-2.0-or-later / LGPL-2.1-or-later.
//!
//! Formats numeric values as zero-padded 6-digit uppercase hexadecimal strings
//! (`%06PRIX32`) and parses hexadecimal strings using `NSScanner::scanHexInt:`
//! semantics.

use crate::prelude::*;

/// Minimum hex digit width used by `stringForObjectValue:` (`%06PRIX32`).
pub const HEX_MIN_WIDTH: usize = 6;

/// Pure-Rust equivalent of macOS `VLCHexNumberFormatter : NSFormatter`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VlcHexNumberFormatter;

impl VlcHexNumberFormatter {
    /// Creates a new [`VlcHexNumberFormatter`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Formats an unsigned 32-bit integer as an uppercase hexadecimal string
    /// zero-padded to at least 6 characters (`%06PRIX32`).
    #[must_use]
    pub fn format_u32(&self, value: u32) -> String {
        format!("{value:06X}")
    }

    /// Formats a signed 32-bit integer as an uppercase hexadecimal string
    /// zero-padded to at least 6 characters (`%06PRIX32`, matching
    /// `[NSString stringWithFormat:@"%06" PRIX32, [obj intValue]]`).
    #[must_use]
    pub fn format_i32(&self, value: i32) -> String {
        self.format_u32(value as u32)
    }

    /// Ports `-[VLCHexNumberFormatter stringForObjectValue:]`.
    ///
    /// Returns `Some(hex_string)` for numeric [`VlcValue`] variants (`Int`,
    /// `Float`, `Bool`, mirroring `NSNumber` subclasses) and `None` for
    /// non-numeric variants (`String`, `Coords`, `Void`).
    #[must_use]
    pub fn string_for_object_value(&self, obj: &VlcValue) -> Option<String> {
        match obj {
            VlcValue::Int(v) => Some(self.format_i32(*v as i32)),
            VlcValue::Float(v) => Some(self.format_i32(*v as i32)),
            VlcValue::Bool(b) => Some(self.format_i32(i32::from(*b))),
            VlcValue::String(_) | VlcValue::Coords { .. } | VlcValue::Void => None,
        }
    }

    /// Scans a hexadecimal `u32` following `NSScanner`'s `scanHexInt:` rules:
    /// - skips leading whitespace;
    /// - skips an optional `"0x"` or `"0X"` prefix when followed by a hex digit;
    /// - reads contiguous ASCII hex digits (`0-9`, `a-f`, `A-F`), saturating at
    ///   `u32::MAX` on overflow;
    /// - returns `None` if no hexadecimal digit is present.
    #[must_use]
    pub fn scan_hex_int(input: &str) -> Option<u32> {
        let trimmed = input.trim_start();
        let digits = if let Some(rest) = trimmed
            .strip_prefix("0x")
            .or_else(|| trimmed.strip_prefix("0X"))
        {
            if rest.bytes().next().is_some_and(|b| b.is_ascii_hexdigit()) {
                rest
            } else {
                trimmed
            }
        } else {
            trimmed
        };

        let mut value: u32 = 0;
        let mut count: usize = 0;
        for byte in digits.bytes() {
            let nibble = match byte {
                b'0'..=b'9' => u32::from(byte - b'0'),
                b'a'..=b'f' => u32::from(byte - b'a' + 10),
                b'A'..=b'F' => u32::from(byte - b'A' + 10),
                _ => break,
            };
            value = value.saturating_mul(16).saturating_add(nibble);
            count += 1;
        }

        if count == 0 { None } else { Some(value) }
    }

    /// Parses a hexadecimal string into an `i32` (`[NSNumber numberWithInt:result]`).
    #[must_use]
    pub fn parse_hex_i32(&self, input: &str) -> Option<i32> {
        Self::scan_hex_int(input).map(|v| v as i32)
    }

    /// Ports `-[VLCHexNumberFormatter getObjectValue:forString:errorDescription:]`.
    ///
    /// On success, returns `VlcValue::Int(i64::from(result as i32))` matching
    /// `[NSNumber numberWithInt:result]`.
    pub fn get_object_value(&self, input: &str) -> VlcResult<VlcValue> {
        match Self::scan_hex_int(input) {
            Some(result) => Ok(VlcValue::Int(i64::from(result as i32))),
            None => Err(VlcError::InvalidArg(format!(
                "invalid hexadecimal integer string: {input:?}"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_numeric_values_with_six_uppercase_hex_digits() {
        let fmt = VlcHexNumberFormatter::new();
        assert_eq!(fmt.format_u32(0), "000000");
        assert_eq!(fmt.format_u32(0x1a2b), "001A2B");
        assert_eq!(fmt.format_i32(-1), "FFFFFFFF");
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::Int(0x00ff_00ff)),
            Some("FF00FF".to_string())
        );
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::Bool(true)),
            Some("000001".to_string())
        );
    }

    #[test]
    fn returns_none_for_non_numeric_values() {
        let fmt = VlcHexNumberFormatter::new();
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::String("00FF00".to_string())),
            None
        );
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::Coords { x: 1, y: 2 }),
            None
        );
        assert_eq!(fmt.string_for_object_value(&VlcValue::Void), None);
    }

    #[test]
    fn parses_hex_strings_with_nsscanner_semantics() {
        let fmt = VlcHexNumberFormatter::new();
        assert_eq!(fmt.get_object_value("  0x1a2b  "), Ok(VlcValue::Int(0x1a2b)));
        assert_eq!(fmt.get_object_value("0Xff00"), Ok(VlcValue::Int(0xff00)));
        assert_eq!(fmt.get_object_value("00002Axyz"), Ok(VlcValue::Int(0x2a)));
        assert_eq!(fmt.get_object_value("0x"), Ok(VlcValue::Int(0)));
        assert_eq!(
            fmt.get_object_value("FFFFFFFF"),
            Ok(VlcValue::Int(i64::from(-1)))
        );
        assert_eq!(VlcHexNumberFormatter::scan_hex_int("FFFFFFFFF"), Some(u32::MAX));
    }

    #[test]
    fn rejects_invalid_or_empty_hex_strings() {
        let fmt = VlcHexNumberFormatter::new();
        assert!(matches!(
            fmt.get_object_value(""),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            fmt.get_object_value("   "),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            fmt.get_object_value("xyz"),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            fmt.get_object_value("-1A"),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
