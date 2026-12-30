//! Pure-Rust port of `videolan/vlc` header
//! `modules/gui/macosx/extensions/NSTextField+VLCAdditions.h`.
//!
//! Upstream provenance:
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with MediaStrike `vlc-rust` LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Declares the `VLCAdditions` extension category on AppKit's `NSTextField`
//! within an `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` region,
//! providing `+ (instancetype)defaultLabelWithString:(NSString *)stringValue`.

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Objective-C category name declared in `NSTextField+VLCAdditions.h`.
pub const VLC_MACOSX_TEXT_FIELD_CATEGORY: &str = "VLCAdditions";

/// Pure-Rust representation of AppKit's `NSTextField` label/field state
/// targeted by the `VLCAdditions` category.
#[doc(alias = "NSTextField")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsTextField {
    /// Displayed text content (`stringValue`).
    pub string_value: String,
    /// Whether the user can edit the text (`editable`).
    pub is_editable: bool,
    /// Whether the user can select/copy the text (`selectable`).
    pub is_selectable: bool,
    /// Whether a bezel border is drawn (`bezeled`).
    pub is_bezeled: bool,
    /// Whether the control draws its own background (`drawsBackground`).
    pub draws_background: bool,
    /// Whether text wraps across multiple lines (`usesSingleLineMode == NO` / wrapping label).
    pub wraps: bool,
    /// Auto Layout autoresizing-mask translation flag (`translatesAutoresizingMaskIntoConstraints`).
    pub translates_autoresizing_mask_into_constraints: bool,
    /// Maximum line count (`maximumNumberOfLines`, `0` means unbounded).
    pub maximum_number_of_lines: usize,
}

impl Default for NsTextField {
    fn default() -> Self {
        Self {
            string_value: String::new(),
            is_editable: true,
            is_selectable: true,
            is_bezeled: true,
            draws_background: true,
            wraps: false,
            translates_autoresizing_mask_into_constraints: true,
            maximum_number_of_lines: 1,
        }
    }
}

impl fmt::Display for NsTextField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.string_value)
    }
}

impl NsTextField {
    /// Mirrors `+[NSTextField labelWithString:]`: a single-line, non-editable,
    /// unbordered label with transparent background.
    #[doc(alias = "labelWithString:")]
    pub fn label_with_string(string_value: impl Into<String>) -> Self {
        Self {
            string_value: string_value.into(),
            is_editable: false,
            is_selectable: true,
            is_bezeled: false,
            draws_background: false,
            wraps: false,
            translates_autoresizing_mask_into_constraints: true,
            maximum_number_of_lines: 1,
        }
    }

    /// Mirrors `+[NSTextField wrappingLabelWithString:]`: a multi-line wrapping,
    /// non-editable, unbordered label with transparent background.
    #[doc(alias = "wrappingLabelWithString:")]
    pub fn wrapping_label_with_string(string_value: impl Into<String>) -> Self {
        Self {
            string_value: string_value.into(),
            is_editable: false,
            is_selectable: true,
            is_bezeled: false,
            draws_background: false,
            wraps: true,
            translates_autoresizing_mask_into_constraints: true,
            maximum_number_of_lines: 0,
        }
    }

    /// Mirrors `+[NSTextField(VLCAdditions) defaultLabelWithString:]`:
    /// creates a wrapping label configured for Auto Layout
    /// (`translatesAutoresizingMaskIntoConstraints = NO`) and with text
    /// selection disabled (`selectable = NO`).
    #[doc(alias = "defaultLabelWithString:")]
    pub fn default_label_with_string(string_value: impl Into<String>) -> Self {
        let mut field = Self::wrapping_label_with_string(string_value);
        field.translates_autoresizing_mask_into_constraints = false;
        field.is_selectable = false;
        field
    }

    /// Checked constructor enforcing the header's `NS_ASSUME_NONNULL` contract
    /// when bridging an optional string input.
    pub fn try_default_label_with_string(string_value: Option<&str>) -> VlcResult<Self> {
        match string_value {
            Some(s) => Ok(Self::default_label_with_string(s)),
            None => Err(VlcError::InvalidArg(
                "NSTextField(VLCAdditions)::defaultLabelWithString requires non-null stringValue"
                    .to_owned(),
            )),
        }
    }
}

/// Pure-Rust trait mirroring `@interface NSTextField (VLCAdditions)`.
#[doc(alias = "NSTextField (VLCAdditions)")]
pub trait NsTextFieldVlcAdditions: Sized {
    /// Creates a default Auto Layout-ready wrapping label for `string_value`.
    #[doc(alias = "defaultLabelWithString:")]
    fn default_label_with_string(string_value: &str) -> Self;
}

impl NsTextFieldVlcAdditions for NsTextField {
    fn default_label_with_string(string_value: &str) -> Self {
        Self::default_label_with_string(string_value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_label_configures_autolayout_wrapping_and_non_selectable() {
        let label = NsTextField::default_label_with_string("VLC Media Player");

        assert_eq!(label.string_value, "VLC Media Player");
        assert!(label.wraps);
        assert_eq!(label.maximum_number_of_lines, 0);
        assert!(!label.is_editable);
        assert!(!label.is_selectable);
        assert!(!label.is_bezeled);
        assert!(!label.draws_background);
        assert!(!label.translates_autoresizing_mask_into_constraints);
        assert_eq!(VLC_MACOSX_TEXT_FIELD_CATEGORY, "VLCAdditions");
    }

    #[test]
    fn trait_dispatch_matches_inherent_factory() {
        let via_trait = <NsTextField as NsTextFieldVlcAdditions>::default_label_with_string("");
        let via_inherent = NsTextField::default_label_with_string("");

        assert_eq!(via_trait, via_inherent);
        assert_eq!(via_trait.to_string(), "");
    }

    #[test]
    fn try_default_label_rejects_null_and_accepts_nonnull() {
        let err = NsTextField::try_default_label_with_string(None).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let ok = NsTextField::try_default_label_with_string(Some("Subtitles")).unwrap();
        assert_eq!(ok.string_value, "Subtitles");
        assert!(!ok.translates_autoresizing_mask_into_constraints);
        assert!(!ok.is_selectable);
    }

    #[test]
    fn wrapping_label_differs_from_default_label_on_autolayout_and_selectability() {
        let plain_wrapping = NsTextField::wrapping_label_with_string("Track 1");
        let default_label = NsTextField::default_label_with_string("Track 1");

        assert!(plain_wrapping.translates_autoresizing_mask_into_constraints);
        assert!(plain_wrapping.is_selectable);
        assert!(!default_label.translates_autoresizing_mask_into_constraints);
        assert!(!default_label.is_selectable);
    }
}
