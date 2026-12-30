//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSScrollView+VLCAdditions.m`
//! (and its companion interface `modules/gui/macosx/extensions/NSScrollView+VLCAdditions.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Medium layout spacing constant from `VLCUIUnits` (`+mediumSpacing` = 8.0 pt).
pub const VLC_UI_MEDIUM_SPACING: f64 = 8.0;

/// Large layout spacing constant from `VLCUIUnits` (`+largeSpacing` = 16.0 pt).
pub const VLC_UI_LARGE_SPACING: f64 = 16.0;

/// Library window bottom controls bar height from `VLCUIUnits` (`+libraryWindowControlsBarHeight` = 48.0 pt).
pub const VLC_UI_LIBRARY_WINDOW_CONTROLS_BAR_HEIGHT: f64 = 48.0;

/// Additional bottom padding for the floating controls bar (`VLCUIUnits.largeSpacing * 2`).
pub const VLC_UI_CONTROLS_BAR_PADDING: f64 = VLC_UI_LARGE_SPACING * 2.0;

/// Edge insets mirroring AppKit's `NSEdgeInsets` (`top`, `left`, `bottom`, `right`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsEdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl NsEdgeInsets {
    /// Equivalent to `NSEdgeInsetsMake(top, left, bottom, right)`.
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }

    /// Zero edge insets (`NSEdgeInsetsZero`).
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0, 0.0);
}

/// Border style mirroring AppKit's `NSBorderType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsBorderType {
    /// `NSNoBorder`
    #[default]
    NoBorder,
    /// `NSLineBorder`
    LineBorder,
    /// `NSBezelBorder`
    BezelBorder,
    /// `NSGrooveBorder`
    GrooveBorder,
}

/// Lightweight pure-Rust representation of an AppKit `NSView` document view.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsView {
    pub identifier: String,
}

impl NsView {
    /// Creates a new view descriptor with the given identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
        }
    }
}

/// Computes `VLCUIUnits.libraryViewScrollViewContentInsets` for a given window safe top inset (`toolbarHeight`).
pub const fn library_view_scroll_view_content_insets(toolbar_height: f64) -> NsEdgeInsets {
    NsEdgeInsets::new(
        VLC_UI_MEDIUM_SPACING + toolbar_height,
        VLC_UI_MEDIUM_SPACING,
        VLC_UI_LIBRARY_WINDOW_CONTROLS_BAR_HEIGHT + VLC_UI_CONTROLS_BAR_PADDING,
        VLC_UI_MEDIUM_SPACING,
    )
}

/// Computes `VLCUIUnits.libraryViewScrollViewDetailListContentInsets` for a given window safe top inset.
pub const fn library_view_scroll_view_detail_list_content_insets(toolbar_height: f64) -> NsEdgeInsets {
    let mut content_insets = library_view_scroll_view_content_insets(toolbar_height);
    content_insets.top -= VLC_UI_LARGE_SPACING;
    content_insets
}

/// Computes `VLCUIUnits.libraryViewScrollViewScrollerInsets` for a given window safe top inset.
pub const fn library_view_scroll_view_scroller_insets(toolbar_height: f64) -> NsEdgeInsets {
    let content_insets = library_view_scroll_view_content_insets(toolbar_height);
    NsEdgeInsets::new(
        -content_insets.top + toolbar_height,
        -content_insets.left,
        -content_insets.bottom,
        -content_insets.right,
    )
}

/// Pure-Rust representation of an AppKit `NSScrollView` configured by `NSScrollView (VLCAdditions)`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsScrollView<V = NsView> {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub has_horizontal_scroller: bool,
    pub border_type: NsBorderType,
    pub automatically_adjusts_content_insets: bool,
    pub content_insets: NsEdgeInsets,
    pub scroller_insets: NsEdgeInsets,
    pub document_view: Option<V>,
}

impl<V> Default for NsScrollView<V> {
    fn default() -> Self {
        Self {
            translates_autoresizing_mask_into_constraints: true,
            has_horizontal_scroller: true,
            border_type: NsBorderType::BezelBorder,
            automatically_adjusts_content_insets: true,
            content_insets: NsEdgeInsets::ZERO,
            scroller_insets: NsEdgeInsets::ZERO,
            document_view: None,
        }
    }
}

/// Trait mirroring the Objective-C category `@interface NSScrollView (VLCAdditions)`.
pub trait NsScrollViewVlcAdditions<V> {
    /// Creates an `NsScrollView` pre-configured for use in the library UI with
    /// the given `content_insets` and standard library scroller insets.
    fn library_scroll_view_with_document_view_and_insets(
        document_view: V,
        content_insets: NsEdgeInsets,
    ) -> Self;

    /// Creates an `NsScrollView` pre-configured for use in the library UI,
    /// with standard library content insets and scroller insets applied.
    fn library_scroll_view_with_document_view(document_view: V) -> Self;

    /// Creates an `NsScrollView` pre-configured for use as a detail (secondary) pane
    /// in the library UI, with detail list content insets and standard scroller insets.
    fn library_detail_scroll_view_with_document_view(document_view: V) -> Self;
}

impl<V> NsScrollView<V> {
    /// Creates an unconfigured default `NsScrollView` (`[[NSScrollView alloc] init]`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an `NsScrollView` pre-configured for the library UI with explicit
    /// `content_insets` and `toolbar_height` (used to derive `scroller_insets`).
    pub fn library_scroll_view_with_document_view_insets_and_toolbar(
        document_view: V,
        content_insets: NsEdgeInsets,
        toolbar_height: f64,
    ) -> Self {
        Self {
            translates_autoresizing_mask_into_constraints: false,
            has_horizontal_scroller: false,
            border_type: NsBorderType::NoBorder,
            automatically_adjusts_content_insets: false,
            content_insets,
            scroller_insets: library_view_scroll_view_scroller_insets(toolbar_height),
            document_view: Some(document_view),
        }
    }

    /// Port of `+[NSScrollView libraryScrollViewWithDocumentView:contentInsets:]`.
    pub fn library_scroll_view_with_document_view_and_insets(
        document_view: V,
        content_insets: NsEdgeInsets,
    ) -> Self {
        Self::library_scroll_view_with_document_view_insets_and_toolbar(
            document_view,
            content_insets,
            0.0,
        )
    }

    /// Port of `+[NSScrollView libraryScrollViewWithDocumentView:]` with explicit `toolbar_height`.
    pub fn library_scroll_view_with_document_view_and_toolbar(
        document_view: V,
        toolbar_height: f64,
    ) -> Self {
        Self::library_scroll_view_with_document_view_insets_and_toolbar(
            document_view,
            library_view_scroll_view_content_insets(toolbar_height),
            toolbar_height,
        )
    }

    /// Port of `+[NSScrollView libraryScrollViewWithDocumentView:]`.
    pub fn library_scroll_view_with_document_view(document_view: V) -> Self {
        Self::library_scroll_view_with_document_view_and_insets(
            document_view,
            library_view_scroll_view_content_insets(0.0),
        )
    }

    /// Port of `+[NSScrollView libraryDetailScrollViewWithDocumentView:]` with explicit `toolbar_height`.
    pub fn library_detail_scroll_view_with_document_view_and_toolbar(
        document_view: V,
        toolbar_height: f64,
    ) -> Self {
        Self::library_scroll_view_with_document_view_insets_and_toolbar(
            document_view,
            library_view_scroll_view_detail_list_content_insets(toolbar_height),
            toolbar_height,
        )
    }

    /// Port of `+[NSScrollView libraryDetailScrollViewWithDocumentView:]`.
    pub fn library_detail_scroll_view_with_document_view(document_view: V) -> Self {
        Self::library_scroll_view_with_document_view_and_insets(
            document_view,
            library_view_scroll_view_detail_list_content_insets(0.0),
        )
    }
}

impl<V> NsScrollViewVlcAdditions<V> for NsScrollView<V> {
    fn library_scroll_view_with_document_view_and_insets(
        document_view: V,
        content_insets: NsEdgeInsets,
    ) -> Self {
        Self::library_scroll_view_with_document_view_and_insets(document_view, content_insets)
    }

    fn library_scroll_view_with_document_view(document_view: V) -> Self {
        Self::library_scroll_view_with_document_view(document_view)
    }

    fn library_detail_scroll_view_with_document_view(document_view: V) -> Self {
        Self::library_detail_scroll_view_with_document_view(document_view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_insets_factory_configures_all_scroll_view_properties() {
        let doc = NsView::new("VLCLibraryTableView");
        let custom_insets = NsEdgeInsets::new(12.0, 4.0, 64.0, 4.0);
        let sv = NsScrollView::library_scroll_view_with_document_view_and_insets(
            doc.clone(),
            custom_insets,
        );

        assert!(!sv.translates_autoresizing_mask_into_constraints);
        assert!(!sv.has_horizontal_scroller);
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
    fn standard_library_scroll_view_uses_library_content_and_scroller_insets() {
        let doc = NsView::new("VLCLibraryCollectionView");
        let sv = <NsScrollView<NsView> as NsScrollViewVlcAdditions<NsView>>::library_scroll_view_with_document_view(doc.clone());

        assert_eq!(sv.content_insets, NsEdgeInsets::new(8.0, 8.0, 80.0, 8.0));
        assert_eq!(
            sv.scroller_insets,
            NsEdgeInsets::new(-8.0, -8.0, -80.0, -8.0)
        );
        assert_eq!(sv.border_type, NsBorderType::NoBorder);
        assert_eq!(sv.document_view, Some(doc));
    }

    #[test]
    fn detail_scroll_view_adjusts_top_inset_by_large_spacing() {
        let doc = NsView::new("VLCLibraryAlbumTracksTableView");
        let sv = NsScrollView::library_detail_scroll_view_with_document_view(doc.clone());

        assert_eq!(
            sv.content_insets,
            NsEdgeInsets::new(-8.0, 8.0, 80.0, 8.0)
        );
        assert_eq!(
            sv.scroller_insets,
            NsEdgeInsets::new(-8.0, -8.0, -80.0, -8.0)
        );
        assert!(!sv.translates_autoresizing_mask_into_constraints);
        assert!(!sv.has_horizontal_scroller);
        assert!(!sv.automatically_adjusts_content_insets);
        assert_eq!(sv.document_view, Some(doc));
    }

    #[test]
    fn toolbar_safe_top_inset_propagates_without_shifting_top_scroller_inset() {
        let toolbar_height = 52.0;
        let standard = NsScrollView::library_scroll_view_with_document_view_and_toolbar(
            NsView::new("main"),
            toolbar_height,
        );
        let detail = NsScrollView::library_detail_scroll_view_with_document_view_and_toolbar(
            NsView::new("detail"),
            toolbar_height,
        );

        assert_eq!(
            standard.content_insets,
            NsEdgeInsets::new(60.0, 8.0, 80.0, 8.0)
        );
        assert_eq!(
            detail.content_insets,
            NsEdgeInsets::new(44.0, 8.0, 80.0, 8.0)
        );
        assert_eq!(
            standard.scroller_insets,
            NsEdgeInsets::new(-8.0, -8.0, -80.0, -8.0)
        );
        assert_eq!(detail.scroller_insets, standard.scroller_insets);
    }
}
