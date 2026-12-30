//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/extensions/NSTableCellView+VLCAdditions.h`
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - Licensed under the GNU General Public License, version 2 or later
//!   (`GPL-2.0-or-later`, as published by the Free Software Foundation).
//!
//! Declares the `VLCAdditions` category interface on AppKit's `NSTableCellView`,
//! providing a convenience factory method to construct a table cell view with a
//! reuse identifier and an embedded label text field displaying a string.

use crate::prelude::*;

/// Two-dimensional point matching AppKit's `NSPoint` / `CGPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

/// Two-dimensional size matching AppKit's `NSSize` / `CGSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

/// Axis-aligned rectangle matching AppKit's `NSRect` / `CGRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Equivalent to AppKit's `NSZeroRect`.
    pub const ZERO: Self = Self {
        origin: NsPoint { x: 0.0, y: 0.0 },
        size: NsSize {
            width: 0.0,
            height: 0.0,
        },
    };
}

/// Layout anchor types constrained by `NSTableCellView (VLCAdditions)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutAnchor {
    CenterY,
    Leading,
    Trailing,
}

/// Represents an AppKit `NSLayoutConstraint` between the cell view and its label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableCellConstraint {
    pub cell_anchor: LayoutAnchor,
    pub text_field_anchor: LayoutAnchor,
    pub active: bool,
}

impl TableCellConstraint {
    /// Creates an active equal-anchor constraint between the cell view and text field.
    pub const fn equal_active(anchor: LayoutAnchor) -> Self {
        Self {
            cell_anchor: anchor,
            text_field_anchor: anchor,
            active: true,
        }
    }
}

/// Pure-Rust representation of an `NSTextField` configured as a label
/// (`+[NSTextField defaultLabelWithString:]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcTextField {
    pub string_value: String,
    pub is_bezeled: bool,
    pub draws_background: bool,
    pub is_editable: bool,
    pub is_selectable: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
}

impl VlcTextField {
    /// Constructs a non-editable label text field displaying `string`,
    /// mirroring `[NSTextField defaultLabelWithString:string]`.
    pub fn default_label_with_string(string: &str) -> Self {
        Self {
            string_value: string.to_owned(),
            is_bezeled: false,
            draws_background: false,
            is_editable: false,
            is_selectable: false,
            translates_autoresizing_mask_into_constraints: true,
        }
    }
}

/// Pure-Rust representation of AppKit's `NSTableCellView` as extended by
/// `NSTableCellView (VLCAdditions)`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcTableCellView {
    pub identifier: String,
    pub frame: NsRect,
    pub text_field: Option<VlcTextField>,
    pub subviews: Vec<VlcTextField>,
    pub constraints: Vec<TableCellConstraint>,
}

impl Default for VlcTableCellView {
    fn default() -> Self {
        Self::init_with_frame(NsRect::ZERO)
    }
}

/// Rust trait mirroring the `@interface NSTableCellView (VLCAdditions)` category contract.
///
/// Corresponds to:
/// `+ (instancetype)tableCellViewWithIdentifier:(NSString *)identifier showingString:(NSString *)string;`
pub trait NsTableCellViewVlcAdditions: Sized {
    /// Creates and configures a table cell view identified by `identifier`
    /// containing a label displaying `string`.
    fn table_cell_view_with_identifier_showing_string(identifier: &str, string: &str) -> Self;

    /// Validated variant that rejects an empty reuse identifier with `VlcError::InvalidArg`.
    fn try_table_cell_view_with_identifier_showing_string(
        identifier: &str,
        string: &str,
    ) -> VlcResult<Self> {
        if identifier.is_empty() {
            return Err(VlcError::InvalidArg(
                "NSTableCellView identifier must not be empty".to_owned(),
            ));
        }
        Ok(Self::table_cell_view_with_identifier_showing_string(
            identifier, string,
        ))
    }
}

impl VlcTableCellView {
    /// Equivalent to `[[NSTableCellView alloc] initWithFrame:frameRect]`.
    pub fn init_with_frame(frame: NsRect) -> Self {
        Self {
            identifier: String::new(),
            frame,
            text_field: None,
            subviews: Vec::new(),
            constraints: Vec::new(),
        }
    }

    /// Returns the displayed text of the cell's attached `text_field`, if any.
    pub fn showing_string(&self) -> Option<&str> {
        self.text_field.as_ref().map(|tf| tf.string_value.as_str())
    }

    /// Verifies that the cell view has a non-empty identifier, an attached label
    /// with Auto Layout enabled (`translates_autoresizing_mask_into_constraints == false`),
    /// and active `CenterY`, `Leading`, and `Trailing` constraints.
    pub fn validate(&self) -> VlcResult<()> {
        if self.identifier.is_empty() {
            return Err(VlcError::InvalidArg(
                "NSTableCellView identifier must not be empty".to_owned(),
            ));
        }
        let tf = self.text_field.as_ref().ok_or_else(|| {
            VlcError::NotFound("NSTableCellView is missing textField".to_owned())
        })?;
        if tf.translates_autoresizing_mask_into_constraints {
            return Err(VlcError::BadVar);
        }
        let required = [
            LayoutAnchor::CenterY,
            LayoutAnchor::Leading,
            LayoutAnchor::Trailing,
        ];
        for anchor in required {
            let found = self.constraints.iter().any(|c| {
                c.active && c.cell_anchor == anchor && c.text_field_anchor == anchor
            });
            if !found {
                return Err(VlcError::NotFound(format!(
                    "missing active constraint for anchor {anchor:?}"
                )));
            }
        }
        Ok(())
    }
}

impl NsTableCellViewVlcAdditions for VlcTableCellView {
    fn table_cell_view_with_identifier_showing_string(identifier: &str, string: &str) -> Self {
        let mut cell_view = Self::init_with_frame(NsRect::ZERO);
        cell_view.identifier = identifier.to_owned();

        let mut text_field = VlcTextField::default_label_with_string(string);
        text_field.translates_autoresizing_mask_into_constraints = false;

        cell_view.text_field = Some(text_field.clone());
        cell_view.subviews.push(text_field);
        cell_view.constraints = vec![
            TableCellConstraint::equal_active(LayoutAnchor::CenterY),
            TableCellConstraint::equal_active(LayoutAnchor::Leading),
            TableCellConstraint::equal_active(LayoutAnchor::Trailing),
        ];

        cell_view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_cell_view_with_identifier_and_label() {
        let cell = VlcTableCellView::table_cell_view_with_identifier_showing_string(
            "VLCPlaylistTitleCell",
            "Big Buck Bunny",
        );

        assert_eq!(cell.identifier, "VLCPlaylistTitleCell");
        assert_eq!(cell.frame, NsRect::ZERO);
        assert_eq!(cell.showing_string(), Some("Big Buck Bunny"));
        assert_eq!(cell.subviews.len(), 1);
        assert!(cell.validate().is_ok());
    }

    #[test]
    fn configures_label_and_active_constraints() {
        let cell = VlcTableCellView::table_cell_view_with_identifier_showing_string(
            "VLCMediaItemCell",
            "04:12",
        );
        let tf = cell.text_field.as_ref().expect("textField should be set");

        assert!(!tf.is_bezeled);
        assert!(!tf.draws_background);
        assert!(!tf.is_editable);
        assert!(!tf.is_selectable);
        assert!(!tf.translates_autoresizing_mask_into_constraints);

        assert_eq!(
            cell.constraints,
            vec![
                TableCellConstraint::equal_active(LayoutAnchor::CenterY),
                TableCellConstraint::equal_active(LayoutAnchor::Leading),
                TableCellConstraint::equal_active(LayoutAnchor::Trailing),
            ]
        );
    }

    #[test]
    fn checked_factory_rejects_empty_identifier() {
        let err = VlcTableCellView::try_table_cell_view_with_identifier_showing_string(
            "",
            "Track 1",
        )
        .expect_err("empty identifier must fail validation");

        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn validate_detects_missing_constraint_or_text_field() {
        let mut cell = VlcTableCellView::table_cell_view_with_identifier_showing_string(
            "CellId",
            "Hello",
        );
        cell.constraints.pop();
        assert!(matches!(cell.validate(), Err(VlcError::NotFound(_))));

        let empty_cell = VlcTableCellView::init_with_frame(NsRect::ZERO);
        assert!(matches!(empty_cell.validate(), Err(VlcError::InvalidArg(_))));
    }
}
