//! Pure-Rust port of `modules/gui/macosx/tests/VLCPositionFormatterTest.m` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/tests/VLCPositionFormatterTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with crate LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! This module provides a self-contained pure-Rust implementation of the
//! `VLCPositionFormatterTest` XCTest suite and the `VLCPositionFormatter`
//! formatting, parsing, and partial-string validation contract it verifies.

use crate::prelude::*;

/// Name of the Cocoa invalid-argument exception asserted in
/// `-[VLCPositionFormatterTest testExpectedExceptionAssertion]`.
pub const NS_INVALID_ARGUMENT_EXCEPTION: &str = "NSInvalidArgumentException";

/// Pure-Rust counterpart of `VLCPositionFormatter` (`NSFormatter` subclass)
/// exercised by `VLCPositionFormatterTest`.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct VlcPositionFormatter;

impl VlcPositionFormatter {
    /// Creates a new position formatter instance.
    pub const fn new() -> Self {
        Self
    }

    /// Returns `true` if `ch` is permitted in partial position input:
    /// ASCII decimal digits (`'0'..='9'`), `':'`, or `'-'`.
    pub const fn is_allowed_char(ch: char) -> bool {
        matches!(ch, '0'..='9' | ':' | '-')
    }

    /// Formats an optional [`VlcValue`] as a display string, matching
    /// `-[VLCPositionFormatter stringForObjectValue:]`.
    ///
    /// - `VlcValue::String(s)` returns `Some(s.clone())`.
    /// - Numeric values (`VlcValue::Int`, `VlcValue::Float`) return their
    ///   decimal string representation, matching `[NSNumber stringValue]`.
    /// - `None` and non-string/non-numeric values return `None`.
    pub fn string_for_object_value(&self, obj: Option<&VlcValue>) -> Option<String> {
        match obj {
            Some(VlcValue::String(s)) => Some(s.clone()),
            Some(VlcValue::Int(n)) => Some(n.to_string()),
            Some(VlcValue::Float(f)) => Some(f.to_string()),
            _ => None,
        }
    }

    /// Converts an input string into a [`VlcValue::String`], matching
    /// `-[VLCPositionFormatter getObjectValue:forString:errorDescription:]`.
    pub fn get_object_value(
        &self,
        string: &str,
        object: &mut Option<VlcValue>,
        _error_description: Option<&mut String>,
    ) -> bool {
        *object = Some(VlcValue::String(string.to_string()));
        true
    }

    /// Validates whether `partial_string` contains only allowed characters
    /// (`'0'..='9'`, `':'`, `'-'`), matching
    /// `-[VLCPositionFormatter isPartialStringValid:newEditingString:errorDescription:]`.
    pub fn is_partial_string_valid(
        &self,
        partial_string: &str,
        _new_editing_string: Option<&mut String>,
        _error_description: Option<&mut String>,
    ) -> bool {
        partial_string.chars().all(Self::is_allowed_char)
    }
}

/// Models raising `NSInvalidArgumentException` as a typed [`VlcError::InvalidArg`]
/// result for `-[VLCPositionFormatterTest testExpectedExceptionAssertion]`.
pub fn raise_invalid_argument_exception(message: &str) -> VlcResult<()> {
    Err(VlcError::InvalidArg(message.to_string()))
}

/// Pure-Rust port of the `VLCPositionFormatterTest` (`XCTestCase`) test suite.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct VlcPositionFormatterTest;

impl VlcPositionFormatterTest {
    /// Creates a new `VlcPositionFormatterTest` runner instance.
    pub const fn new() -> Self {
        Self
    }

    /// Port of `-[VLCPositionFormatterTest testStringForObjectValue]`.
    pub fn test_string_for_object_value(&self) {
        let formatter = VlcPositionFormatter::new();

        assert_eq!(
            formatter.string_for_object_value(Some(&VlcValue::String("01:23".to_string()))),
            Some("01:23".to_string())
        );
        assert_eq!(
            formatter.string_for_object_value(Some(&VlcValue::Int(83))),
            Some("83".to_string())
        );
        assert_eq!(
            formatter.string_for_object_value(Some(&VlcValue::Void)),
            None
        );
        assert_eq!(formatter.string_for_object_value(None), None);
    }

    /// Port of `-[VLCPositionFormatterTest testGetObjectValue]`.
    pub fn test_get_object_value(&self) {
        let formatter = VlcPositionFormatter::new();
        let mut object: Option<VlcValue> = None;

        assert!(formatter.get_object_value("01:23", &mut object, None));
        assert_eq!(object, Some(VlcValue::String("01:23".to_string())));
    }

    /// Port of `-[VLCPositionFormatterTest testPartialStringValidation]`.
    pub fn test_partial_string_validation(&self) {
        let formatter = VlcPositionFormatter::new();

        assert!(formatter.is_partial_string_valid("0123456789:-", None, None));
        assert!(formatter.is_partial_string_valid("", None, None));
        assert!(formatter.is_partial_string_valid("01:23", None, None));
        assert!(!formatter.is_partial_string_valid("01.23", None, None));
        assert!(!formatter.is_partial_string_valid("01 23", None, None));
        assert!(!formatter.is_partial_string_valid("01a23", None, None));
    }

    /// Port of `-[VLCPositionFormatterTest testExpectedExceptionAssertion]`.
    pub fn test_expected_exception_assertion(&self) {
        assert_eq!(NS_INVALID_ARGUMENT_EXCEPTION, "NSInvalidArgumentException");
        let result = raise_invalid_argument_exception("test exception");
        assert_eq!(
            result,
            Err(VlcError::InvalidArg("test exception".to_string()))
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_string_for_object_value() {
        VlcPositionFormatterTest::new().test_string_for_object_value();
    }

    #[test]
    fn test_get_object_value() {
        VlcPositionFormatterTest::new().test_get_object_value();
    }

    #[test]
    fn test_partial_string_validation() {
        VlcPositionFormatterTest::new().test_partial_string_validation();
    }

    #[test]
    fn test_expected_exception_assertion() {
        VlcPositionFormatterTest::new().test_expected_exception_assertion();
    }

    #[test]
    fn test_formatter_edge_cases() {
        let formatter = VlcPositionFormatter::new();

        assert_eq!(
            formatter.string_for_object_value(Some(&VlcValue::Float(12.5))),
            Some("12.5".to_string())
        );
        assert_eq!(
            formatter.string_for_object_value(Some(&VlcValue::Bool(true))),
            None
        );
        assert_eq!(
            formatter.string_for_object_value(Some(&VlcValue::Coords { x: 1, y: 2 })),
            None
        );

        let mut object = Some(VlcValue::Int(0));
        let mut new_editing = String::new();
        let mut err_desc = String::new();
        assert!(formatter.get_object_value("-01:23", &mut object, Some(&mut err_desc)));
        assert_eq!(object, Some(VlcValue::String("-01:23".to_string())));
        assert!(err_desc.is_empty());

        assert!(formatter.is_partial_string_valid(
            "-01:23:45",
            Some(&mut new_editing),
            Some(&mut err_desc)
        ));
        assert!(!formatter.is_partial_string_valid("01:23\n", None, None));
    }
}
