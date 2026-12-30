//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/extensions/VLCHexNumberFormatter.h`.
//!
//! Upstream provenance:
//! - Copyright (C) 2017 VLC authors and VideoLAN
//! - Author: Marvin Scholz <epirat07 at gmail dot com>
//! - License: GPL-2.0-or-later (GNU General Public License, version 2 or later)
//!
//! Declares `VLCHexNumberFormatter`, an `NSFormatter` subclass that formats
//! integer values as zero-padded 6-digit uppercase hexadecimal strings
//! (`%06PRIX32`) and parses hexadecimal strings back into integer values.

use crate::prelude::*;

/// Minimum uppercase hexadecimal width used when formatting values (`%06PRIX32`).
pub const HEX_MIN_WIDTH: usize = 6;

/// Rust abstraction of Cocoa's `NSFormatter` bidirectional conversion contract.
pub trait NsFormatter {
    /// Converts a typed value into its display string, or `None` if unsupported.
    fn string_for_object_value(&self, obj: &VlcValue) -> Option<String>;

    /// Parses a string into a typed value, returning an error description on failure.
    fn get_object_value(&self, string: &str) -> VlcResult<VlcValue>;
}

/// Pure-Rust port of `VLCHexNumberFormatter : NSFormatter`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct VlcHexNumberFormatter;

/// Exact upstream Objective-C class name alias.
pub type VLCHexNumberFormatter = VlcHexNumberFormatter;

impl VlcHexNumberFormatter {
    /// Creates a new `VlcHexNumberFormatter`.
    pub const fn new() -> Self {
        Self
    }

    /// Formats an unsigned 32-bit integer as zero-padded uppercase hex (`%06PRIX32`).
    pub fn format_u32(&self, value: u32) -> String {
        format!("{value:0width$X}", width = HEX_MIN_WIDTH)
    }

    /// Formats a signed 32-bit integer as zero-padded uppercase hex (`%06PRIX32`),
    /// matching `[obj intValue]` passed to `PRIX32`.
    pub fn format_i32(&self, value: i32) -> String {
        self.format_u32(value as u32)
    }

    /// Parses a hexadecimal string (with optional whitespace and `0x`/`0X` prefix)
    /// into an unsigned 32-bit integer, mirroring `NSScanner::scanHexInt:`.
    pub fn parse_hex_u32(&self, input: &str) -> VlcResult<u32> {
        let trimmed = input.trim();
        let hex = trimmed
            .strip_prefix("0x")
            .or_else(|| trimmed.strip_prefix("0X"))
            .unwrap_or(trimmed);

        if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(VlcError::InvalidArg(format!(
                "invalid hexadecimal integer: {input:?}"
            )));
        }

        u32::from_str_radix(hex, 16)
            .map_err(|e| VlcError::InvalidArg(format!("hexadecimal overflow in {input:?}: {e}")))
    }

    /// Parses a hexadecimal string into a signed 32-bit integer, mirroring
    /// `[NSNumber numberWithInt:(int)result]`.
    pub fn parse_hex_i32(&self, input: &str) -> VlcResult<i32> {
        self.parse_hex_u32(input).map(|v| v as i32)
    }

    /// Converts a `VlcValue` into a formatted hexadecimal string if numeric.
    pub fn string_for_object_value(&self, obj: &VlcValue) -> Option<String> {
        match obj {
            VlcValue::Int(v) => Some(self.format_i32(*v as i32)),
            VlcValue::Float(f) => Some(self.format_i32(*f as i32)),
            VlcValue::Bool(b) => Some(self.format_i32(i32::from(*b))),
            VlcValue::String(_) | VlcValue::Coords { .. } | VlcValue::Void => None,
        }
    }

    /// Parses a hexadecimal string into `VlcValue::Int`.
    pub fn get_object_value(&self, string: &str) -> VlcResult<VlcValue> {
        self.parse_hex_i32(string).map(|v| VlcValue::Int(i64::from(v)))
    }
}

impl NsFormatter for VlcHexNumberFormatter {
    fn string_for_object_value(&self, obj: &VlcValue) -> Option<String> {
        VlcHexNumberFormatter::string_for_object_value(self, obj)
    }

    fn get_object_value(&self, string: &str) -> VlcResult<VlcValue> {
        VlcHexNumberFormatter::get_object_value(self, string)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_zero_padded_uppercase_hex() {
        let fmt = VLCHexNumberFormatter::new();
        assert_eq!(fmt.format_u32(0), "000000");
        assert_eq!(fmt.format_u32(0x1a), "00001A");
        assert_eq!(fmt.format_u32(0xabcdef), "ABCDEF");
        assert_eq!(fmt.format_u32(0x1234_5678), "12345678");
        assert_eq!(fmt.format_i32(-1), "FFFFFFFF");
    }

    #[test]
    fn ns_formatter_object_value_handling() {
        let fmt: &dyn NsFormatter = &VlcHexNumberFormatter::new();
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::Int(0x0042)),
            Some("000042".to_string())
        );
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::Bool(true)),
            Some("000001".to_string())
        );
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::String("42".to_string())),
            None
        );
        assert_eq!(fmt.string_for_object_value(&VlcValue::Void), None);
    }

    #[test]
    fn parses_hex_with_optional_prefix_and_whitespace() {
        let fmt = VlcHexNumberFormatter::new();
        assert_eq!(fmt.get_object_value("00001A"), Ok(VlcValue::Int(0x1A)));
        assert_eq!(fmt.get_object_value("  0xdeadBEEF  "), Ok(VlcValue::Int(-559038737)));
        assert_eq!(fmt.get_object_value("0X0"), Ok(VlcValue::Int(0)));
    }

    #[test]
    fn rejects_invalid_and_overflow_hex_strings() {
        let fmt = VlcHexNumberFormatter::new();
        assert!(matches!(fmt.get_object_value(""), Err(VlcError::InvalidArg(_))));
        assert!(matches!(fmt.get_object_value("0x"), Err(VlcError::InvalidArg(_))));
        assert!(matches!(fmt.get_object_value("0xGHIJ"), Err(VlcError::InvalidArg(_))));
        assert!(matches!(fmt.get_object_value("-1A"), Err(VlcError::InvalidArg(_))));
        assert!(matches!(
            fmt.get_object_value("100000000"),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
