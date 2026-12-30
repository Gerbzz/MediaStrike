//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/VLCPositionFormatter.m`
//! (and its interface declaration in `VLCPositionFormatter.h`).
//!
//! Upstream provenance:
//! - Copyright (C) 2013, 2019 VLC authors and VideoLAN
//! - Author: David Fuhrmann <dfuhrmann # videolan.org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later provenance
//!
//! `VLCPositionFormatter` validates and formats interactive playback position
//! strings (e.g. `"-01:23:45"`, `"12:34"`, `"90"`) by rejecting any character
//! outside decimal digits (`'0'..='9'`), `'-'`, and `':'`.

use crate::prelude::*;

/// Non-digit punctuation characters permitted in position strings (`"-:"`).
pub const ALLOWED_POSITION_PUNCTUATION: &str = "-:";

/// Pure-Rust equivalent of macOS `VLCPositionFormatter` (`NSFormatter` subclass).
///
/// Upstream stores `o_forbidden_characters` as the inverted decimal-digit
/// character set minus `"-:"`. In pure Rust, character membership is checked
/// directly against ASCII decimal digits and `allowed_punctuation`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCPositionFormatter {
    allowed_punctuation: String,
}

/// Idiomatic Rust alias for [`VLCPositionFormatter`].
pub type VlcPositionFormatter = VLCPositionFormatter;

impl Default for VLCPositionFormatter {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCPositionFormatter {
    /// Creates a new formatter allowing decimal digits, `'-'`, and `':'`.
    ///
    /// Mirrors `-[VLCPositionFormatter init]`.
    pub fn new() -> Self {
        Self {
            allowed_punctuation: ALLOWED_POSITION_PUNCTUATION.to_owned(),
        }
    }

    /// Returns `true` if `ch` belongs to `o_forbidden_characters`.
    #[inline]
    pub fn is_forbidden_char(&self, ch: char) -> bool {
        !ch.is_ascii_digit() && !self.allowed_punctuation.contains(ch)
    }

    /// Returns `true` if `ch` is permitted in a position string.
    #[inline]
    pub fn is_allowed_char(&self, ch: char) -> bool {
        !self.is_forbidden_char(ch)
    }

    /// Formats a dynamic [`VlcValue`] for display if it represents a string or number.
    ///
    /// Mirrors `-[VLCPositionFormatter stringForObjectValue:]`:
    /// - `VlcValue::String` -> returns a clone of the string.
    /// - `VlcValue::Int` / `VlcValue::Float` / `VlcValue::Bool` (`NSNumber`) -> returns decimal/numeric string representation (`"1"`/`"0"` for `Bool`).
    /// - Other variants -> returns `None`.
    pub fn string_for_object_value(&self, obj: &VlcValue) -> Option<String> {
        match obj {
            VlcValue::String(s) => Some(s.clone()),
            VlcValue::Int(n) => Some(n.to_string()),
            VlcValue::Float(f) => Some(f.to_string()),
            VlcValue::Bool(b) => Some(if *b { "1".to_owned() } else { "0".to_owned() }),
            VlcValue::Coords { .. } | VlcValue::Void => None,
        }
    }

    /// Converts an edited string into a `VlcValue::String` copy.
    ///
    /// Mirrors `-[VLCPositionFormatter getObjectValue:forString:errorDescription:]`,
    /// which unconditionally copies `string` into `*obj` and returns `YES`.
    pub fn get_object_value(&self, string: &str) -> VlcResult<VlcValue> {
        Ok(VlcValue::String(string.to_owned()))
    }

    /// Validates whether `partial_string` contains no forbidden characters.
    ///
    /// Mirrors `-[VLCPositionFormatter isPartialStringValid:newEditingString:errorDescription:]`,
    /// returning `false` when any character outside decimal digits and `"-:"`
    /// is present, and `true` otherwise.
    pub fn is_partial_string_valid(&self, partial_string: &str) -> bool {
        !partial_string.chars().any(|ch| self.is_forbidden_char(ch))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_char_classification() {
        let fmt = VLCPositionFormatter::new();
        assert_eq!(fmt, VLCPositionFormatter::default());

        for ch in '0'..='9' {
            assert!(fmt.is_allowed_char(ch));
            assert!(!fmt.is_forbidden_char(ch));
        }
        assert!(fmt.is_allowed_char('-'));
        assert!(fmt.is_allowed_char(':'));

        for bad in ['a', 'Z', ' ', '.', '+', '/', '\n'] {
            assert!(fmt.is_forbidden_char(bad));
            assert!(!fmt.is_allowed_char(bad));
        }
    }

    #[test]
    fn string_for_object_value_matches_nsformatter_behavior() {
        let fmt = VLCPositionFormatter::new();

        assert_eq!(
            fmt.string_for_object_value(&VlcValue::String("-01:23:45".to_owned())),
            Some("-01:23:45".to_owned())
        );
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::Int(42)),
            Some("42".to_owned())
        );
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::Float(12.5)),
            Some("12.5".to_owned())
        );
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::Bool(true)),
            Some("1".to_owned())
        );
        assert_eq!(
            fmt.string_for_object_value(&VlcValue::Coords { x: 1, y: 2 }),
            None
        );
        assert_eq!(fmt.string_for_object_value(&VlcValue::Void), None);
    }

    #[test]
    fn get_object_value_copies_input_string() {
        let fmt = VLCPositionFormatter::new();

        assert_eq!(
            fmt.get_object_value("01:23:45"),
            Ok(VlcValue::String("01:23:45".to_owned()))
        );
        assert_eq!(
            fmt.get_object_value("-00:15"),
            Ok(VlcValue::String("-00:15".to_owned()))
        );
        assert_eq!(fmt.get_object_value(""), Ok(VlcValue::String(String::new())));
    }

    #[test]
    fn partial_string_validation_accepts_positions_and_rejects_forbidden() {
        let fmt = VLCPositionFormatter::new();

        assert!(fmt.is_partial_string_valid(""));
        assert!(fmt.is_partial_string_valid("0"));
        assert!(fmt.is_partial_string_valid("-12:34:56"));
        assert!(fmt.is_partial_string_valid(":-"));

        assert!(!fmt.is_partial_string_valid("12a"));
        assert!(!fmt.is_partial_string_valid("12:34 "));
        assert!(!fmt.is_partial_string_valid("12.34"));
        assert!(!fmt.is_partial_string_valid("+12:00"));
        assert!(!fmt.is_partial_string_valid("12/34"));
        assert!(!fmt.is_partial_string_valid("12:34\n"));
    }
}
