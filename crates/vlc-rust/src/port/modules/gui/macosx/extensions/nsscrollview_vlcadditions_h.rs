//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/extensions/NSScrollView+VLCAdditions.h`
//!
//! Upstream copyright & license:
//! Copyright (C) 2025 VLC authors and VideoLAN
//! Author: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//! compatible with VLC's dual `LGPL-2.1-or-later` / `GPL-2.0-or-later` provenance.

#[allow(unused_imports)]
use crate::prelude::*;

/// Standard medium spacing unit from `VLCUIUnits` (8 pt).
pub const VLC_UI_MEDIUM_SPACING: f64 = 8.0;

/// Standard large spacing unit from `VLCUIUnits` (16 pt).
pub const VLC_UI_LARGE_SPACING: f64 = 16.0;

/// Floating library controls bar height from `VLCUIUnits` (48 pt).
pub const VLC_UI_LIBRARY_CONTROLS_BAR_HEIGHT: f64 = 48.0;

/// Additional bottom padding reserved below the floating controls bar (`largeSpacing * 2`).
pub const VLC_UI_LIBRARY_CONTROLS_BAR_PADDING: f64 = VLC_UI_LARGE_SPACING * 2.0;

/// Pure-Rust equivalent of AppKit's `NSEdgeInsets` (`CGFloat` top, left, bottom, right).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsEdgeInsets {
    /// Distance from the top edge.
    pub top: f64,
    /// Distance from the left edge.
    pub left: f64,
    /// Distance from the bottom edge.
    pub bottom: f64,
    /// Distance from the right edge.
    pub right: f64,
}

impl NsEdgeInsets {
    /// Creates edge insets matching `NSEdgeInsetsMake(top, left, bottom, right)`.
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }

    /// Returns zero-valued edge insets (`NSEdgeInsetsZero`).
    pub const fn zero() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0)
    }

    /// Returns `true` if all four inset fields are finite numbers.
    pub fn is_finite(self) -> bool {
        self.top.is_finite()
            && self.left.is_finite()
            && self.bottom.is_finite()
            && self.right.is_finite()
    }
}

/// Objective-C type alias matching `NSEdgeInsets`.
pub type NSEdgeInsets = NsEdgeInsets;

/// Pure-Rust representation of AppKit `NSBorderType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum NsBorderType {
    /// No border (`NSNoBorder`).
    #[default]
    NoBorder = 0,
    /// Single-pixel line border (`NSLineBorder`).
    LineBorder = 1,
    /// Standard bezel border (`NSBezelBorder`).
    BezelBorder = 2,
    /// Grooved border (`NSGrooveBorder`).
    GrooveBorder = 3,
}

/// Objective-C type alias matching `NSBorderType`.
pub type NSBorderType = NsBorderType;

/// Pure-Rust descriptor for an AppKit `NSView` attached as a scroll view's document view.
#[derive(Debug, Clone, PartialEq)]
pub struct NsView {
    /// Optional accessibility or interface builder identifier.
    pub identifier: Option<String>,
    /// Frame width in points.
    pub width: f64,
    /// Frame height in points.
    pub height: f64,
    /// Mirrors `NSView.translatesAutoresizingMaskIntoConstraints`.
    pub translates_autoresizing_mask_into_constraints: bool,
    /// Optional integer view tag.
    pub tag: isize,
}

impl Default for NsView {
    fn default() -> Self {
        Self {
            identifier: None,
            width: 0.0,
            height: 0.0,
            translates_autoresizing_mask_into_constraints: true,
            tag: 0,
        }
    }
}

impl NsView {
    /// Creates an empty view with default AppKit flags.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a view with an explicit identifier string.
    pub fn with_identifier(identifier: impl Into<String>) -> Self {
        Self {
            identifier: Some(identifier.into()),
            ..Self::default()
        }
    }

    /// Creates a view with explicit frame dimensions in points.
    pub fn with_size(width: f64, height: f64) -> Self {
        Self {
            width,
            height,
            ..Self::default()
        }
    }
}

/// Objective-C type alias matching `NSView`.
pub type NSView = NsView;

/// Pure-Rust representation of AppKit's `NSScrollView` configuration state.
#[derive(Debug, Clone, PartialEq)]
pub struct NsScrollView {
    /// Mirrors `translatesAutoresizingMaskIntoConstraints` (defaults to `true` before VLC setup).
    pub translates_autoresizing_mask_into_constraints: bool,
    /// Mirrors `hasHorizontalScroller`.
    pub has_horizontal_scroller: bool,
    /// Mirrors `hasVerticalScroller`.
    pub has_vertical_scroller: bool,
    /// Mirrors `borderType`.
    pub border_type: NsBorderType,
    /// Mirrors `automaticallyAdjustsContentInsets`.
    pub automatically_adjusts_content_insets: bool,
    /// Mirrors `contentInsets`.
    pub content_insets: NsEdgeInsets,
    /// Mirrors `scrollerInsets`.
    pub scroller_insets: NsEdgeInsets,
    /// Mirrors `documentView`.
    pub document_view: Option<NsView>,
}

impl Default for NsScrollView {
    fn default() -> Self {
        Self {
            translates_autoresizing_mask_into_constraints: true,
            has_horizontal_scroller: true,
            has_vertical_scroller: true,
            border_type: NsBorderType::BezelBorder,
            automatically_adjusts_content_insets: true,
            content_insets: NsEdgeInsets::zero(),
            scroller_insets: NsEdgeInsets::zero(),
            document_view: None,
        }
    }
}

/// Objective-C type alias matching `NSScrollView`.
pub type NSScrollView = NsScrollView;

/// Computes `VLCUIUnits.libraryViewScrollViewContentInsets` for a given top safe-area inset.
pub const fn library_view_scroll_view_content_insets(toolbar_safe_top_inset: f64) -> NsEdgeInsets {
    NsEdgeInsets::new(
        VLC_UI_MEDIUM_SPACING + toolbar_safe_top_inset,
        VLC_UI_MEDIUM_SPACING,
        VLC_UI_LIBRARY_CONTROLS_BAR_HEIGHT + VLC_UI_LIBRARY_CONTROLS_BAR_PADDING,
        VLC_UI_MEDIUM_SPACING,
    )
}

/// Computes `VLCUIUnits.libraryViewScrollViewDetailListContentInsets` for a given top safe-area inset.
pub const fn library_view_scroll_view_detail_list_content_insets(
    toolbar_safe_top_inset: f64,
) -> NsEdgeInsets {
    let mut insets = library_view_scroll_view_content_insets(toolbar_safe_top_inset);
    insets.top -= VLC_UI_LARGE_SPACING;
    insets
}

/// Computes `VLCUIUnits.libraryViewScrollViewScrollerInsets` for a given top safe-area inset.
pub const fn library_view_scroll_view_scroller_insets(toolbar_safe_top_inset: f64) -> NsEdgeInsets {
    let content_insets = library_view_scroll_view_content_insets(toolbar_safe_top_inset);
    NsEdgeInsets::new(
        -content_insets.top + toolbar_safe_top_inset,
        -content_insets.left,
        -content_insets.bottom,
        -content_insets.right,
    )
}

/// Rust trait interface mirroring `@interface NSScrollView (VLCAdditions)`.
///
/// Upstream Objective-C declarations:
/// ```objc
/// + (instancetype)libraryScrollViewWithDocumentView:(NSView *)documentView
///                                     contentInsets:(NSEdgeInsets)contentInsets;
/// + (instancetype)libraryScrollViewWithDocumentView:(NSView *)documentView;
/// + (instancetype)libraryDetailScrollViewWithDocumentView:(NSView *)documentView;
/// ```
pub trait NsScrollViewVlcAdditions: Sized {
    /// Creates an `NSScrollView` pre-configured for use in the library UI with
    /// the given `content_insets` and standard library scroller insets.
    fn library_scroll_view_with_document_view_and_insets(
        document_view: NsView,
        content_insets: NsEdgeInsets,
    ) -> Self;

    /// Creates an `NSScrollView` pre-configured for use in the library UI,
    /// with standard library content insets and scroller insets applied.
    fn library_scroll_view_with_document_view(document_view: NsView) -> Self;

    /// Creates an `NSScrollView` pre-configured for use as a detail (secondary) pane
    /// in the library UI, with detail list content insets and standard scroller insets.
    fn library_detail_scroll_view_with_document_view(document_view: NsView) -> Self;
}

impl NsScrollView {
    /// Creates a new unconfigured scroll view (`[[NSScrollView alloc] init]`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a library scroll view with explicit `content_insets` and `toolbar_safe_top_inset`
    /// used to compute `scroller_insets`.
    pub fn with_library_configuration(
        document_view: NsView,
        content_insets: NsEdgeInsets,
        toolbar_safe_top_inset: f64,
    ) -> VlcResult<Self> {
        if !content_insets.is_finite() || !toolbar_safe_top_inset.is_finite() {
            return Err(VlcError::InvalidArg(
                "scroll view insets must be finite floating-point values".to_string(),
            ));
        }

        Ok(Self {
            translates_autoresizing_mask_into_constraints: false,
            has_horizontal_scroller: false,
            has_vertical_scroller: true,
            border_type: NsBorderType::NoBorder,
            automatically_adjusts_content_insets: false,
            content_insets,
            scroller_insets: library_view_scroll_view_scroller_insets(toolbar_safe_top_inset),
            document_view: Some(document_view),
        })
    }
}

impl NsScrollViewVlcAdditions for NsScrollView {
    fn library_scroll_view_with_document_view_and_insets(
        document_view: NsView,
        content_insets: NsEdgeInsets,
    ) -> Self {
        Self {
            translates_autoresizing_mask_into_constraints: false,
            has_horizontal_scroller: false,
            has_vertical_scroller: true,
            border_type: NsBorderType::NoBorder,
            automatically_adjusts_content_insets: false,
            content_insets,
            scroller_insets: library_view_scroll_view_scroller_insets(0.0),
            document_view: Some(document_view),
        }
    }

    fn library_scroll_view_with_document_view(document_view: NsView) -> Self {
        Self::library_scroll_view_with_document_view_and_insets(
            document_view,
            library_view_scroll_view_content_insets(0.0),
        )
    }

    fn library_detail_scroll_view_with_document_view(document_view: NsView) -> Self {
        Self::library_scroll_view_with_document_view_and_insets(
            document_view,
            library_view_scroll_view_detail_list_content_insets(0.0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_scroll_view_with_custom_insets_sets_expected_defaults() {
        let doc = NsView::with_identifier("VLCLibraryCollectionView");
        let custom_insets = NsEdgeInsets::new(12.0, 16.0, 64.0, 16.0);
        let sv = NsScrollView::library_scroll_view_with_document_view_and_insets(
            doc.clone(),
            custom_insets,
        );

        assert!(!sv.translates_autoresizing_mask_into_constraints);
        assert!(!sv.has_horizontal_scroller);
        assert!(sv.has_vertical_scroller);
        assert_eq!(sv.border_type, NsBorderType::NoBorder);
        assert!(!sv.automatically_adjusts_content_insets);
        assert_eq!(sv.content_insets, custom_insets);
        assert_eq!(
            sv.scroller_insets,
            NsEdgeInsets::new(-8.0, -8.0, -80.0, -8.0)
        );
        assert_eq!(sv.document_view, Some(doc));
    }

    #[test]
    fn library_and_detail_scroll_views_apply_standard_and_detail_insets() {
        let main_sv =
            NSScrollView::library_scroll_view_with_document_view(NSView::with_size(640.0, 480.0));
        let detail_sv = NSScrollView::library_detail_scroll_view_with_document_view(
            NSView::with_identifier("DetailTable"),
        );

        assert_eq!(
            main_sv.content_insets,
            NsEdgeInsets::new(8.0, 8.0, 80.0, 8.0)
        );
        assert_eq!(
            detail_sv.content_insets,
            NsEdgeInsets::new(-8.0, 8.0, 80.0, 8.0)
        );
        assert_eq!(main_sv.scroller_insets, detail_sv.scroller_insets);
        assert_eq!(
            main_sv.content_insets.top - detail_sv.content_insets.top,
            VLC_UI_LARGE_SPACING
        );
    }

    #[test]
    fn toolbar_safe_top_inset_and_validation_work_correctly() {
        let sv = NsScrollView::with_library_configuration(
            NsView::new(),
            library_view_scroll_view_content_insets(38.0),
            38.0,
        )
        .expect("finite insets should succeed");

        assert_eq!(sv.content_insets, NsEdgeInsets::new(46.0, 8.0, 80.0, 8.0));
        // Scroller top inset cancels mediumSpacing regardless of toolbar safe area height.
        assert_eq!(
            sv.scroller_insets,
            NsEdgeInsets::new(-8.0, -8.0, -80.0, -8.0)
        );

        let err = NsScrollView::with_library_configuration(
            NsView::new(),
            NsEdgeInsets::new(f64::NAN, 0.0, 0.0, 0.0),
            0.0,
        );
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));
    }
}
