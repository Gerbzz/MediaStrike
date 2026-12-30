//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/VLCPositionFormatter.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/extensions/VLCPositionFormatter.h`
//! - Copyright (C) 2013, 2019 VLC authors and VideoLAN
//! - Author: David Fuhrmann <dfuhrmann # videolan.org>
//! - License: GPL-2.0-or-later (compatible with MediaStrike `LGPL-2.1-or-later` / `GPL-2.0-or-later` provenance)

use crate::prelude::*;

/// Non-digit punctuation characters permitted in formatted VLC position strings (`"-"` and `":"`).
pub const POSITION_ALLOWED_PUNCTUATION: &str = "-:";

/// Pure-Rust port of the `VLCPositionFormatter` (`NSFormatter`) interface.
///
/// Validates and converts media playback position strings consisting of ASCII
/// decimal digits (`0`–`9`), colons (`:`), and minus signs (`-`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VlcPositionFormatter;

/// Type alias matching the exact upstream Objective-C class name `VLCPositionFormatter`.
pub type VLCPositionFormatter = VlcPositionFormatter;

impl VlcPositionFormatter {
    /// Creates a new `VlcPositionFormatter`.
    pub const fn new() -> Self {
        Self
    }

    /// Returns `true` if `ch` is permitted in a position string (ASCII decimal digit, `'-'`, or `':'`).
    pub const fn is_allowed_char(ch: char) -> bool {
        ch.is_ascii_digit() || ch == '-' || ch == ':'
    }

    /// Port of `-[VLCPositionFormatter stringForObjectValue:]`.
    ///
    /// Returns the formatted string representation for string and numeric
    /// [`VlcValue`] variants, and `None` for non-formattable variants (`Coords`, `Void`).
    pub fn string_for_object_value(&self, obj: &VlcValue) -> Option<String> {
        match obj {
            VlcValue::String(s) => Some(s.clone()),
            VlcValue::Int(v) => Some(v.to_string()),
            VlcValue::Float(v) => Some(v.to_string()),
            VlcValue::Bool(b) => Some(if *b {
                "1".to_string()
            } else {
                "0".to_string()
            }),
            VlcValue::Coords { .. } | VlcValue::Void => None,
        }
    }

    /// Port of `-[VLCPositionFormatter getObjectValue:forString:errorDescription:]`.
    ///
    /// Converts `string` into a [`VlcValue::String`] object value.
    pub fn get_object_value(&self, string: &str) -> VlcResult<VlcValue> {
        Ok(VlcValue::String(string.to_owned()))
    }

    /// Port of `-[VLCPositionFormatter isPartialStringValid:newEditingString:errorDescription:]`.
    ///
    /// Returns `true` if every character in `partial_string` is an ASCII decimal
    /// digit, `'-'`, or `':'`. Optional `new_string` and `error` output slots mirror
    /// the Objective-C `NSString **` out-parameters.
    pub fn is_partial_string_valid(
        &self,
        partial_string: &str,
        new_string: Option<&mut Option<String>>,
        error: Option<&mut Option<String>>,
    ) -> bool {
        if let Some(slot) = new_string {
            *slot = None;
        }
        if let Some(bad) = partial_string.chars().find(|&ch| !Self::is_allowed_char(ch)) {
            if let Some(err_slot) = error {
                *err_slot = Some(format!("forbidden character {bad:?} in position string"));
            }
            return false;
        }
        if let Some(err_slot) = error {
            *err_slot = None;
        }
        true
    }

    /// Idiomatic Rust validation helper for partial position strings.
    ///
    /// Returns `Ok(())` when valid, or `Err(VlcError::InvalidArg(_))` identifying the
    /// first forbidden character.
    pub fn validate_partial(&self, partial_string: &str) -> VlcResult<()> {
        if let Some(bad) = partial_string.chars().find(|&ch| !Self::is_allowed_char(ch)) {
            return Err(VlcError::InvalidArg(format!(
                "forbidden character {bad:?} in position string"
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_supported_object_values() {
        let fmt = VLCPositionFormatter::new();
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::String("01:23:45".into())),
            Some("01:23:45".to_string())
        );
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::Int(42)),
            Some("42".to_string())
        );
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::Float(1.5)),
            Some("1.5".to_string())
        );
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::Bool(true)),
            Some("1".to_string())
        );
        assert_eq!(fmt.string_for_object_value(&VlcValue::Void), None);
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::Coords { x: 1, y: 2 }),
            None
        );
    }

    #[test]
    fn parses_object_value_from_string() {
        let fmt = VlcPositionFormatter::new();
        let val = fmt
            .get_object_value("-00:15:30")
            .expect("get_object_value should succeed");
        assert_eq!(val, VlcValue::String("-00:15:30".to_string()));
    }

    #[test]
    fn validates_partial_position_strings() {
        let fmt = VlcPositionFormatter::new();
        let mut new_editing = Some("stale".to_string());
        let mut err_desc = Some("stale".to_string());

        assert!(fmt.is_partial_string_valid(
            "-12:34:56",
            Some(&mut new_editing),
            Some(&mut err_desc),
        ));
        assert_eq!(new_editing, None);
        assert_eq!(err_desc, None);
        assert!(fmt.is_partial_string_valid("", None, None));

        assert!(!fmt.is_partial_string_valid("12:34a", None, Some(&mut err_desc)));
        assert!(err_desc.is_some());
        assert!(!fmt.is_partial_string_valid("12.5", None, None));
        assert!(!fmt.is_partial_string_valid("01:02 ", None, None));
        assert!(matches!(
            fmt.validate_partial("01:02x"),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(fmt.validate_partial("01:02:03"), Ok(()));
    }
}
