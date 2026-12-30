//! Pure-Rust port of `modules/gui/macosx/tests/VLCHexNumberFormatterTest.m` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/tests/VLCHexNumberFormatterTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with crate LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! This module provides a self-contained pure-Rust implementation of the
//! `VLCHexNumberFormatterTest` XCTest suite and the `VLCHexNumberFormatter`
//! formatting/parsing contract it verifies.

use crate::prelude::*;

/// Pure-Rust counterpart of `VLCHexNumberFormatter` (`NSFormatter` subclass)
/// exercised by `VLCHexNumberFormatterTest`.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct VlcHexNumberFormatter;

impl VlcHexNumberFormatter {
    /// Creates a new hexadecimal number formatter.
    pub const fn new() -> Self {
        Self
    }

    /// Formats an optional [`VlcValue`] as a zero-padded 6-digit uppercase
    /// hexadecimal string (`"%06" PRIX32`), matching `-[VLCHexNumberFormatter stringForObjectValue:]`.
    ///
    /// Returns `None` when `obj` is `None` or not an integer `VlcValue::Int`.
    pub fn string_for_object_value(&self, obj: Option<&VlcValue>) -> Option<String> {
        match obj {
            Some(VlcValue::Int(value)) => Some(format!("{:06X}", (*value as i32) as u32)),
            _ => None,
        }
    }

    /// Parses a hexadecimal string into an integer [`VlcValue::Int`], matching
    /// `-[VLCHexNumberFormatter getObjectValue:forString:errorDescription:]`.
    ///
    /// Leading whitespace and an optional `0x` / `0X` prefix (when followed by at
    /// least one hex digit) are accepted, and values exceeding `u32::MAX` saturate
    /// to `u32::MAX` (`-1` as `i32`), matching `NSScanner::scanHexInt:`.
    pub fn get_object_value(
        &self,
        string: &str,
        object: &mut Option<VlcValue>,
        error_description: Option<&mut String>,
    ) -> bool {
        match scan_hex_u32(string) {
            Some(parsed) => {
                *object = Some(VlcValue::Int((parsed as i32) as i64));
                true
            }
            None => {
                *object = None;
                if let Some(err) = error_description {
                    *err = format!("Invalid hexadecimal string: {string:?}");
                }
                false
            }
        }
    }

    /// Idiomatic Rust wrapper around [`Self::get_object_value`].
    pub fn parse_hex_value(&self, string: &str) -> VlcResult<VlcValue> {
        let mut obj = None;
        let mut err = String::new();
        if self.get_object_value(string, &mut obj, Some(&mut err))
            && let Some(val) = obj
        {
            Ok(val)
        } else {
            Err(VlcError::InvalidArg(err))
        }
    }
}

/// Scans an optional `0x`/`0X`-prefixed hexadecimal unsigned 32-bit integer
/// after skipping leading whitespace, mirroring `NSScanner::scanHexInt:`.
fn scan_hex_u32(input: &str) -> Option<u32> {
    let trimmed = input.trim_start();
    if trimmed.is_empty() {
        return None;
    }

    let hex_slice = if let Some(rest) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        && rest.bytes().next().is_some_and(|b| b.is_ascii_hexdigit())
    {
        rest
    } else {
        trimmed
    };

    let mut digits_consumed = 0usize;
    let mut acc: u32 = 0;

    for byte in hex_slice.bytes() {
        let digit = match byte {
            b'0'..=b'9' => (byte - b'0') as u32,
            b'a'..=b'f' => (byte - b'a' + 10) as u32,
            b'A'..=b'F' => (byte - b'A' + 10) as u32,
            _ => break,
        };
        acc = acc.saturating_mul(16).saturating_add(digit);
        digits_consumed += 1;
    }

    if digits_consumed == 0 {
        None
    } else {
        Some(acc)
    }
}

/// Pure-Rust port of the `VLCHexNumberFormatterTest` (`XCTestCase`) test suite.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct VlcHexNumberFormatterTest;

impl VlcHexNumberFormatterTest {
    /// Creates a new `VlcHexNumberFormatterTest` runner instance.
    pub const fn new() -> Self {
        Self
    }

    /// Port of `-[VLCHexNumberFormatterTest testStringForObjectValue]`.
    pub fn test_string_for_object_value(&self) {
        let formatter = VlcHexNumberFormatter::new();

        assert_eq!(
            formatter.string_for_object_value(Some(&VlcValue::Int(0))),
            Some("000000".to_string())
        );
        assert_eq!(
            formatter.string_for_object_value(Some(&VlcValue::Int(0x12AB))),
            Some("0012AB".to_string())
        );
        assert_eq!(
            formatter.string_for_object_value(Some(&VlcValue::String("12AB".to_string()))),
            None
        );
        assert_eq!(formatter.string_for_object_value(None), None);
    }

    /// Port of `-[VLCHexNumberFormatterTest testGetObjectValue]`.
    pub fn test_get_object_value(&self) {
        let formatter = VlcHexNumberFormatter::new();
        let mut object: Option<VlcValue> = None;

        assert!(formatter.get_object_value("0012AB", &mut object, None));
        assert_eq!(object, Some(VlcValue::Int(0x12AB)));

        object = None;
        assert!(!formatter.get_object_value("not-hex", &mut object, None));
        assert_eq!(object, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_string_for_object_value() {
        VlcHexNumberFormatterTest::new().test_string_for_object_value();
    }

    #[test]
    fn test_get_object_value() {
        VlcHexNumberFormatterTest::new().test_get_object_value();
    }

    #[test]
    fn test_hex_formatter_prefix_whitespace_and_void() {
        let formatter = VlcHexNumberFormatter::new();

        assert_eq!(
            formatter.string_for_object_value(Some(&VlcValue::Void)),
            None
        );
        assert_eq!(
            formatter.string_for_object_value(Some(&VlcValue::Int(0x123_4567))),
            Some("1234567".to_string())
        );

        let mut out = None;
        assert!(formatter.get_object_value("  0x12ab", &mut out, None));
        assert_eq!(out, Some(VlcValue::Int(0x12AB)));

        assert!(formatter.get_object_value("0X00ff", &mut out, None));
        assert_eq!(out, Some(VlcValue::Int(0xFF)));
    }

    #[test]
    fn test_hex_formatter_overflow_and_error_description() {
        let formatter = VlcHexNumberFormatter::new();
        let mut out = Some(VlcValue::Int(42));
        let mut err = String::new();

        assert!(!formatter.get_object_value("   ", &mut out, Some(&mut err)));
        assert_eq!(out, None);
        assert!(err.contains("Invalid hexadecimal string"));

        assert!(matches!(
            formatter.parse_hex_value("not-hex"),
            Err(VlcError::InvalidArg(_))
        ));

        assert_eq!(
            formatter.parse_hex_value("FFFFFFFFF"),
            Ok(VlcValue::Int(-1))
        );
    }
}
