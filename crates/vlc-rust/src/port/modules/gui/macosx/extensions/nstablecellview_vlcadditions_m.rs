//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSTableCellView+VLCAdditions.m`
//! (and its paired declaration `modules/gui/macosx/extensions/NSTableCellView+VLCAdditions.h`).
//!
//! Upstream provenance:
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Minimal 2D rectangle matching AppKit's `NSRect` (`NSZeroRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// Equivalent to AppKit's `NSZeroRect`.
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };
}

/// Auto Layout anchor attribute used by `NSTableCellView+VLCAdditions`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutAnchor {
    CenterY,
    Leading,
    Trailing,
}

/// Endpoint of a layout constraint installed on a `TableCellView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutConstraintTarget {
    CellView,
    TextField,
}

/// Pure-Rust representation of an active or inactive `NSLayoutConstraint`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub first_item: LayoutConstraintTarget,
    pub first_anchor: LayoutAnchor,
    pub second_item: LayoutConstraintTarget,
    pub second_anchor: LayoutAnchor,
    pub constant: f64,
    pub active: bool,
}

impl LayoutConstraint {
    /// Equivalent to `[firstAnchor constraintEqualToAnchor:secondAnchor]` with `active = true`.
    pub const fn equal_active(
        first_item: LayoutConstraintTarget,
        first_anchor: LayoutAnchor,
        second_item: LayoutConstraintTarget,
        second_anchor: LayoutAnchor,
    ) -> Self {
        Self {
            first_item,
            first_anchor,
            second_item,
            second_anchor,
            constant: 0.0,
            active: true,
        }
    }
}

/// Pure-Rust representation of an `NSTextField` configured as a VLC default label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextField {
    pub string_value: String,
    pub wraps: bool,
    pub selectable: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
}

impl TextField {
    /// Mirrors `[NSTextField defaultLabelWithString:stringValue]` from
    /// `modules/gui/macosx/extensions/NSTextField+VLCAdditions.m`.
    pub fn default_label_with_string(string_value: impl Into<String>) -> Self {
        Self {
            string_value: string_value.into(),
            wraps: true,
            selectable: false,
            translates_autoresizing_mask_into_constraints: false,
        }
    }
}

/// Subview entry attached to a `TableCellView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SubviewRole {
    TextField,
}

/// Pure-Rust representation of AppKit's `NSTableCellView`.
#[derive(Debug, Clone, PartialEq)]
pub struct TableCellView {
    pub frame: Rect,
    pub identifier: String,
    pub text_field: Option<TextField>,
    pub subviews: Vec<SubviewRole>,
    pub constraints: Vec<LayoutConstraint>,
}

impl TableCellView {
    /// Equivalent to `[[NSTableCellView alloc] initWithFrame:NSZeroRect]`.
    pub fn init_with_frame(frame: Rect) -> Self {
        Self {
            frame,
            identifier: String::new(),
            text_field: None,
            subviews: Vec::new(),
            constraints: Vec::new(),
        }
    }

    /// Equivalent to `[cellView addSubview:textField]` for the cell's text field.
    pub fn add_text_field_subview(&mut self, text_field: TextField) {
        self.text_field = Some(text_field);
        if !self.subviews.contains(&SubviewRole::TextField) {
            self.subviews.push(SubviewRole::TextField);
        }
    }

    /// Port of `+[NSTableCellView(VLCAdditions) tableCellViewWithIdentifier:showingString:]`.
    pub fn table_cell_view_with_identifier(
        identifier: impl Into<String>,
        string: impl Into<String>,
    ) -> Self {
        let mut cell_view = Self::init_with_frame(Rect::ZERO);
        cell_view.identifier = identifier.into();

        let mut text_field = TextField::default_label_with_string(string);
        text_field.translates_autoresizing_mask_into_constraints = false;
        cell_view.add_text_field_subview(text_field);

        cell_view.constraints.extend([
            LayoutConstraint::equal_active(
                LayoutConstraintTarget::CellView,
                LayoutAnchor::CenterY,
                LayoutConstraintTarget::TextField,
                LayoutAnchor::CenterY,
            ),
            LayoutConstraint::equal_active(
                LayoutConstraintTarget::CellView,
                LayoutAnchor::Leading,
                LayoutConstraintTarget::TextField,
                LayoutAnchor::Leading,
            ),
            LayoutConstraint::equal_active(
                LayoutConstraintTarget::CellView,
                LayoutAnchor::Trailing,
                LayoutConstraintTarget::TextField,
                LayoutAnchor::Trailing,
            ),
        ]);

        cell_view
    }

    /// Verifies that the cell view's text field, subview hierarchy, and Auto Layout
    /// constraints match the invariants established by `NSTableCellView+VLCAdditions.m`.
    pub fn validate_layout(&self) -> VlcResult<()> {
        let text_field = self.text_field.as_ref().ok_or_else(|| {
            VlcError::InvalidArg("TableCellView is missing its textField".to_string())
        })?;

        if text_field.translates_autoresizing_mask_into_constraints {
            return Err(VlcError::InvalidArg(
                "textField must have translatesAutoresizingMaskIntoConstraints = false"
                    .to_string(),
            ));
        }

        if !self.subviews.contains(&SubviewRole::TextField) {
            return Err(VlcError::InvalidArg(
                "textField is not attached as a subview of TableCellView".to_string(),
            ));
        }

        for anchor in [
            LayoutAnchor::CenterY,
            LayoutAnchor::Leading,
            LayoutAnchor::Trailing,
        ] {
            let has_active_constraint = self.constraints.iter().any(|c| {
                c.active
                    && c.first_item == LayoutConstraintTarget::CellView
                    && c.first_anchor == anchor
                    && c.second_item == LayoutConstraintTarget::TextField
                    && c.second_anchor == anchor
            });
            if !has_active_constraint {
                return Err(VlcError::InvalidArg(format!(
                    "missing active equal constraint for anchor {anchor:?}"
                )));
            }
        }

        Ok(())
    }
}

/// Trait mirroring the Objective-C `NSTableCellView (VLCAdditions)` category.
pub trait NsTableCellViewVlcAdditions {
    fn with_identifier_showing_string(
        identifier: impl Into<String>,
        string: impl Into<String>,
    ) -> Self;
}

impl NsTableCellViewVlcAdditions for TableCellView {
    fn with_identifier_showing_string(
        identifier: impl Into<String>,
        string: impl Into<String>,
    ) -> Self {
        Self::table_cell_view_with_identifier(identifier, string)
    }
}

/// Convenience free function mirroring `+[NSTableCellView tableCellViewWithIdentifier:showingString:]`.
pub fn table_cell_view_with_identifier(
    identifier: impl Into<String>,
    string: impl Into<String>,
) -> TableCellView {
    TableCellView::table_cell_view_with_identifier(identifier, string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_table_cell_view_with_identifier_and_label() {
        let cell = TableCellView::table_cell_view_with_identifier("MediaTitleCell", "VLC Media");

        assert_eq!(cell.frame, Rect::ZERO);
        assert_eq!(cell.identifier, "MediaTitleCell");
        assert_eq!(cell.subviews, vec![SubviewRole::TextField]);

        let text_field = cell.text_field.as_ref().expect("textField must be present");
        assert_eq!(text_field.string_value, "VLC Media");
        assert!(text_field.wraps);
        assert!(!text_field.selectable);
        assert!(!text_field.translates_autoresizing_mask_into_constraints);
        assert_eq!(cell.validate_layout(), Ok(()));
    }

    #[test]
    fn installs_and_activates_expected_layout_constraints() {
        let cell = table_cell_view_with_identifier("SubtitleCell", "English");

        assert_eq!(cell.constraints.len(), 3);
        let expected = [
            LayoutAnchor::CenterY,
            LayoutAnchor::Leading,
            LayoutAnchor::Trailing,
        ];

        for (constraint, anchor) in cell.constraints.iter().zip(expected.iter()) {
            assert_eq!(constraint.first_item, LayoutConstraintTarget::CellView);
            assert_eq!(constraint.first_anchor, *anchor);
            assert_eq!(constraint.second_item, LayoutConstraintTarget::TextField);
            assert_eq!(constraint.second_anchor, *anchor);
            assert_eq!(constraint.constant, 0.0);
            assert!(constraint.active);
        }
    }

    #[test]
    fn trait_constructor_handles_empty_and_unicode_inputs() {
        let cell = TableCellView::with_identifier_showing_string("", "日本語タイトル 🎬");

        assert_eq!(cell.identifier, "");
        assert_eq!(
            cell.text_field.as_ref().map(|tf| tf.string_value.as_str()),
            Some("日本語タイトル 🎬")
        );
        assert_eq!(cell.validate_layout(), Ok(()));
    }

    #[test]
    fn validate_layout_detects_missing_text_field_or_inactive_constraint() {
        let mut missing_tf = TableCellView::init_with_frame(Rect::ZERO);
        assert!(matches!(
            missing_tf.validate_layout(),
            Err(VlcError::InvalidArg(_))
        ));
        missing_tf.identifier = "Test".to_string();

        let mut broken_constraints =
            TableCellView::table_cell_view_with_identifier("Test", "Value");
        broken_constraints.constraints[1].active = false;
        assert!(matches!(
            broken_constraints.validate_layout(),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
