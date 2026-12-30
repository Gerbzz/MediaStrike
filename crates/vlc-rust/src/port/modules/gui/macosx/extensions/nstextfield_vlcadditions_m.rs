//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSTextField+VLCAdditions.m`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/extensions/NSTextField+VLCAdditions.m`
//!   (with interface declaration in `modules/gui/macosx/extensions/NSTextField+VLCAdditions.h`)
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (preserving upstream VLC GUI macOS module licensing;
//!   compatible with VLC core LGPL-2.1-or-later / GPL-2.0-or-later provenance)

use std::fmt;

use crate::prelude::*;

/// Line-breaking behavior mirroring AppKit's `NSLineBreakMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsLineBreakMode {
    /// Wrap at word boundaries unless a single word exceeds the container width.
    #[default]
    WordWrapping,
    /// Wrap at character boundaries.
    CharWrapping,
    /// Clip text at the layout bounds without wrapping or ellipsis.
    Clipping,
    /// Truncate at the start of the line (`...tail`).
    TruncatingHead,
    /// Truncate at the end of the line (`head...`).
    TruncatingTail,
    /// Truncate in the middle of the line (`head...tail`).
    TruncatingMiddle,
}

/// Pure-Rust representation of AppKit's `NSTextField` configuration surface
/// used by `NSTextField (VLCAdditions)`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NsTextField {
    /// Text content displayed by the field (`NSTextField.stringValue`).
    pub string_value: String,
    /// Whether Auto Layout translates the autoresizing mask into constraints
    /// (`NSView.translatesAutoresizingMaskIntoConstraints`).
    pub translates_autoresizing_mask_into_constraints: bool,
    /// Whether the user can select text in the field (`NSTextField.selectable`).
    pub selectable: bool,
    /// Whether the user can edit text in the field (`NSTextField.editable`).
    pub editable: bool,
    /// Whether the text field draws a border (`NSTextField.bordered`).
    pub bordered: bool,
    /// Whether the text field draws a bezel (`NSTextField.bezeled`).
    pub bezeled: bool,
    /// Whether the text field draws its background (`NSTextField.drawsBackground`).
    pub draws_background: bool,
    /// Whether text is restricted to a single line (`NSTextField.usesSingleLineMode`).
    pub uses_single_line_mode: bool,
    /// Line-breaking mode (`NSTextField.lineBreakMode`).
    pub line_break_mode: NsLineBreakMode,
    /// Maximum number of lines (`NSTextField.maximumNumberOfLines`, `0` = unlimited).
    pub maximum_number_of_lines: usize,
}

impl Default for NsTextField {
    fn default() -> Self {
        Self {
            string_value: String::new(),
            translates_autoresizing_mask_into_constraints: true,
            selectable: true,
            editable: true,
            bordered: true,
            bezeled: true,
            draws_background: true,
            uses_single_line_mode: false,
            line_break_mode: NsLineBreakMode::WordWrapping,
            maximum_number_of_lines: 0,
        }
    }
}

impl fmt::Display for NsTextField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.string_value)
    }
}

/// Pure-Rust representation of the `NSTextField (VLCAdditions)` Objective-C category.
pub trait NsTextFieldVlcAdditions {
    /// Creates a wrapping label configured for VLC's Auto Layout macOS UI.
    ///
    /// Mirrors `+[NSTextField(VLCAdditions) defaultLabelWithString:]`.
    fn default_label_with_string(string_value: impl Into<String>) -> Self;
}

impl NsTextField {
    /// Creates a new `NsTextField` with standard AppKit control defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `+[NSTextField wrappingLabelWithString:]`.
    ///
    /// Produces a non-editable, borderless, non-bezeled, transparent,
    /// multi-line word-wrapping label with AppKit's default `selectable = true`
    /// and `translatesAutoresizingMaskIntoConstraints = true`.
    pub fn wrapping_label_with_string(string_value: impl Into<String>) -> Self {
        Self {
            string_value: string_value.into(),
            translates_autoresizing_mask_into_constraints: true,
            selectable: true,
            editable: false,
            bordered: false,
            bezeled: false,
            draws_background: false,
            uses_single_line_mode: false,
            line_break_mode: NsLineBreakMode::WordWrapping,
            maximum_number_of_lines: 0,
        }
    }

    /// Mirrors `+[NSTextField(VLCAdditions) defaultLabelWithString:]`.
    ///
    /// Constructs a wrapping label via [`Self::wrapping_label_with_string`] and
    /// disables `translates_autoresizing_mask_into_constraints` and `selectable`.
    pub fn default_label_with_string(string_value: impl Into<String>) -> Self {
        let mut text_field = Self::wrapping_label_with_string(string_value);
        text_field.translates_autoresizing_mask_into_constraints = false;
        text_field.selectable = false;
        text_field
    }

    /// Returns the text field's string value as a dynamic [`VlcValue`].
    pub fn to_vlc_value(&self) -> VlcValue {
        VlcValue::String(self.string_value.clone())
    }
}

impl NsTextFieldVlcAdditions for NsTextField {
    fn default_label_with_string(string_value: impl Into<String>) -> Self {
        NsTextField::default_label_with_string(string_value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_label_disables_autoresizing_and_selection() {
        let label = NsTextField::default_label_with_string("Now Playing");
        assert_eq!(label.string_value, "Now Playing");
        assert!(!label.translates_autoresizing_mask_into_constraints);
        assert!(!label.selectable);
        assert!(!label.editable);
        assert!(!label.bordered);
        assert!(!label.bezeled);
        assert!(!label.draws_background);
        assert!(!label.uses_single_line_mode);
        assert_eq!(label.line_break_mode, NsLineBreakMode::WordWrapping);
        assert_eq!(label.maximum_number_of_lines, 0);
    }

    #[test]
    fn wrapping_label_differs_from_default_label_only_in_layout_and_selection() {
        let wrapping = NsTextField::wrapping_label_with_string("VLC Media Player");
        let default_label = NsTextField::default_label_with_string("VLC Media Player");

        assert!(wrapping.translates_autoresizing_mask_into_constraints);
        assert!(wrapping.selectable);
        assert!(!default_label.translates_autoresizing_mask_into_constraints);
        assert!(!default_label.selectable);

        assert_eq!(wrapping.string_value, default_label.string_value);
        assert_eq!(wrapping.editable, default_label.editable);
        assert_eq!(wrapping.bordered, default_label.bordered);
        assert_eq!(wrapping.bezeled, default_label.bezeled);
        assert_eq!(wrapping.draws_background, default_label.draws_background);
        assert_eq!(wrapping.uses_single_line_mode, default_label.uses_single_line_mode);
        assert_eq!(wrapping.line_break_mode, default_label.line_break_mode);
    }

    #[test]
    fn trait_and_empty_string_support() {
        let via_trait = <NsTextField as NsTextFieldVlcAdditions>::default_label_with_string("");
        let via_inherent = NsTextField::default_label_with_string("");
        assert_eq!(via_trait, via_inherent);
        assert_eq!(via_trait.to_string(), "");
        assert_eq!(via_trait.to_vlc_value(), VlcValue::String(String::new()));
    }
}
