//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryCollectionViewSupplementaryElementView.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/VLCLibraryCollectionViewSupplementaryElementView.m`
//!   (with interface declarations from `VLCLibraryCollectionViewSupplementaryElementView.h`)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later (upstream macOS interface module; crate provenance
//!   LGPL-2.1-or-later / GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Collection view supplementary element reuse identifier
/// (`VLCLibrarySupplementaryElementViewIdentifier`).
pub const VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER: &str =
    "VLCLibrarySupplementaryElementViewIdentifier";

/// Default header width in points (`CGSizeMake(100., 40.)`).
pub const DEFAULT_HEADER_WIDTH: f64 = 100.0;

/// Default header height in points (`CGSizeMake(100., 40.)`).
pub const DEFAULT_HEADER_HEIGHT: f64 = 40.0;

/// CoreGraphics-compatible 2D size (`CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgSize {
    pub width: f64,
    pub height: f64,
}

impl CgSize {
    /// Creates a new [`CgSize`] (`CGSizeMake`).
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// AppKit-compatible 2D point (`NSPoint` / `CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    /// Creates a new [`NsPoint`].
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// AppKit-compatible rectangle (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: CgSize,
}

impl NsRect {
    /// Creates a new [`NsRect`] from origin coordinates and dimensions (`NSMakeRect`).
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: CgSize::new(width, height),
        }
    }
}

/// Semantic font role corresponding to `NSFont (VLCAdditions)` properties.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryFontRole {
    /// `NSFont.VLClibrarySectionHeaderFont`
    #[default]
    LibrarySectionHeader,
}

impl VlcLibraryFontRole {
    /// Returns the upstream Objective-C property name for this font role.
    pub const fn objc_property_name(self) -> &'static str {
        match self {
            Self::LibrarySectionHeader => "VLClibrarySectionHeaderFont",
        }
    }
}

/// Semantic text color role corresponding to `NSColor` system colors.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcSystemTextColor {
    /// `NSColor.headerTextColor`
    #[default]
    HeaderTextColor,
}

impl VlcSystemTextColor {
    /// Returns the upstream Objective-C property name for this color.
    pub const fn objc_property_name(self) -> &'static str {
        match self {
            Self::HeaderTextColor => "headerTextColor",
        }
    }
}

/// Line break mode corresponding to AppKit's `NSLineBreakMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsLineBreakMode {
    ByWordWrapping,
    ByCharWrapping,
    ByClipping,
    ByTruncatingHead,
    /// `NSLineBreakByTruncatingTail`
    #[default]
    ByTruncatingTail,
    ByTruncatingMiddle,
}

/// Pure-Rust representation of `VLCLibraryCollectionViewSupplementaryElementView`,
/// a non-editable, single-line section header `NSTextField` configured for
/// `NSCollectionView` supplementary header elements.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryCollectionViewSupplementaryElementView {
    pub frame: NsRect,
    pub font: VlcLibraryFontRole,
    pub text_color: VlcSystemTextColor,
    pub editable: bool,
    pub selectable: bool,
    pub bordered: bool,
    pub uses_single_line_mode: bool,
    pub draws_background: bool,
    pub allows_default_tightening_for_truncation: bool,
    pub maximum_number_of_lines: usize,
    pub line_break_mode: NsLineBreakMode,
    pub string_value: String,
}

impl Default for VLCLibraryCollectionViewSupplementaryElementView {
    fn default() -> Self {
        let default_size = Self::default_header_size();
        Self::init_with_frame(NsRect::new(0.0, 0.0, default_size.width, default_size.height))
    }
}

impl VLCLibraryCollectionViewSupplementaryElementView {
    /// Returns the default header size (`+[VLCLibraryCollectionViewSupplementaryElementView defaultHeaderSize]`).
    pub const fn default_header_size() -> CgSize {
        CgSize::new(DEFAULT_HEADER_WIDTH, DEFAULT_HEADER_HEIGHT)
    }

    /// Returns the collection view supplementary element identifier
    /// (`VLCLibrarySupplementaryElementViewIdentifier`).
    pub const fn identifier() -> &'static str {
        VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER
    }

    /// Initializes a supplementary element view with `frame_rect`, matching
    /// `-[VLCLibraryCollectionViewSupplementaryElementView initWithFrame:]`.
    pub fn init_with_frame(frame_rect: NsRect) -> Self {
        Self {
            frame: frame_rect,
            font: VlcLibraryFontRole::LibrarySectionHeader,
            text_color: VlcSystemTextColor::HeaderTextColor,
            editable: false,
            selectable: false,
            bordered: false,
            uses_single_line_mode: false,
            draws_background: false,
            allows_default_tightening_for_truncation: true,
            maximum_number_of_lines: 1,
            line_break_mode: NsLineBreakMode::ByTruncatingTail,
            string_value: String::new(),
        }
    }

    /// Sets the displayed header title (`stringValue`).
    pub fn set_string_value(&mut self, title: impl Into<String>) {
        self.string_value = title.into();
    }

    /// Returns the displayed header title (`stringValue`).
    pub fn string_value(&self) -> &str {
        &self.string_value
    }

    /// Updates the view frame (`frame`).
    pub fn set_frame(&mut self, frame_rect: NsRect) {
        self.frame = frame_rect;
    }

    /// Resets transient text content when recycled by a collection view.
    pub fn prepare_for_reuse(&mut self) {
        self.string_value.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_and_default_header_size_match_upstream() {
        assert_eq!(
            VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER,
            "VLCLibrarySupplementaryElementViewIdentifier"
        );
        assert_eq!(
            VLCLibraryCollectionViewSupplementaryElementView::identifier(),
            VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER
        );

        let size = VLCLibraryCollectionViewSupplementaryElementView::default_header_size();
        assert_eq!(size, CgSize::new(100.0, 40.0));
    }

    #[test]
    fn init_with_frame_configures_all_text_field_properties() {
        let frame = NsRect::new(12.0, 24.0, 320.0, 40.0);
        let view = VLCLibraryCollectionViewSupplementaryElementView::init_with_frame(frame);

        assert_eq!(view.frame, frame);
        assert_eq!(view.font, VlcLibraryFontRole::LibrarySectionHeader);
        assert_eq!(view.font.objc_property_name(), "VLClibrarySectionHeaderFont");
        assert_eq!(view.text_color, VlcSystemTextColor::HeaderTextColor);
        assert_eq!(view.text_color.objc_property_name(), "headerTextColor");
        assert!(!view.editable);
        assert!(!view.selectable);
        assert!(!view.bordered);
        assert!(!view.uses_single_line_mode);
        assert!(!view.draws_background);
        assert!(view.allows_default_tightening_for_truncation);
        assert_eq!(view.maximum_number_of_lines, 1);
        assert_eq!(view.line_break_mode, NsLineBreakMode::ByTruncatingTail);
        assert!(view.string_value().is_empty());
    }

    #[test]
    fn default_and_reuse_behavior() {
        let mut view = VLCLibraryCollectionViewSupplementaryElementView::default();
        assert_eq!(view.frame, NsRect::new(0.0, 0.0, 100.0, 40.0));

        view.set_string_value("Videos");
        assert_eq!(view.string_value(), "Videos");

        let updated_frame = NsRect::new(0.0, 80.0, 640.0, 40.0);
        view.set_frame(updated_frame);
        assert_eq!(view.frame, updated_frame);

        view.prepare_for_reuse();
        assert!(view.string_value().is_empty());
        assert_eq!(view.maximum_number_of_lines, 1);
        assert!(!view.editable);
    }
}
