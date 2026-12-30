//! Pure-Rust port of `modules/gui/macosx/views/VLCUIUnits.m` (and `VLCUIUnits.h`)
//! from `videolan/vlc`.
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream provenance: GPL-2.0-or-later / LGPL-2.1-or-later.
//! Preserves all spacing, sizing, aspect-ratio, edge-inset, and dynamic
//! collection-view row-layout calculations from the macOS interface module.

use std::sync::OnceLock;

use crate::prelude::*;

/// User-defaults key storing the user's collection-view item count adjustment.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_KEY: &str =
    "VLCLibraryCollectionViewItemAdjustmentKey";

/// Aspect-ratio mode for library collection-view items (`VLCLibraryCollectionViewItemAspectRatio`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(usize)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    #[default]
    DefaultItem = 0,
    VideoItem = 1,
}

/// Semantic spacing token (`VLCSpacingToken`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(isize)]
pub enum VlcSpacingToken {
    #[default]
    None = 0,
    /// `smallSpacing` (4 pt)
    Small = 1,
    /// `mediumSpacing` (8 pt)
    Medium = 2,
    /// `largeSpacing` (16 pt)
    Large = 3,
}

impl VlcSpacingToken {
    /// Resolves the spacing token to its point value.
    pub const fn points(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Small => VlcUiUnits::small_spacing(),
            Self::Medium => VlcUiUnits::medium_spacing(),
            Self::Large => VlcUiUnits::large_spacing(),
        }
    }
}

/// 2D size in points (`NSSize` / `CGSize`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Edge insets in points (`NSEdgeInsets`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }
}

/// Geometry inputs extracted from `NSCollectionView` and `VLCLibraryCollectionViewFlowLayout`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CollectionViewLayoutMetrics {
    pub bounds_width: f64,
    pub section_inset: EdgeInsets,
    pub minimum_interitem_spacing: f64,
}

impl CollectionViewLayoutMetrics {
    pub const fn new(
        bounds_width: f64,
        section_inset: EdgeInsets,
        minimum_interitem_spacing: f64,
    ) -> Self {
        Self {
            bounds_width,
            section_inset,
            minimum_interitem_spacing,
        }
    }
}

/// Window safe-area metrics used by `library_window_content_safe_top_inset_with_context`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LibraryWindowSafeAreaContext {
    pub macos_11_or_later: bool,
    pub safe_area_top_inset: f64,
    pub full_size_content_view: bool,
    pub content_view_height: f64,
    pub content_layout_rect_height: f64,
}

/// Result of collection-view item sizing (`VLCCollectionViewItemSizing`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcCollectionViewItemSizing {
    pub unclamped_row_item_count: isize,
    pub row_item_count: usize,
    pub item_size: Size,
}

/// Upstream type alias matching Objective-C symbol `VLCCollectionViewItemSizing`.
pub type VLCCollectionViewItemSizing = VlcCollectionViewItemSizing;
/// Upstream type alias matching Objective-C enum `VLCLibraryCollectionViewItemAspectRatio`.
pub type VLCLibraryCollectionViewItemAspectRatio = VlcLibraryCollectionViewItemAspectRatio;
/// Upstream type alias matching Objective-C enum `VLCSpacingToken`.
pub type VLCSpacingToken = VlcSpacingToken;
/// Upstream type alias matching Objective-C class `VLCUIUnits`.
pub type VLCUIUnits = VlcUiUnits;

/// Centralized UI layout constants and sizing helpers (`VLCUIUnits`).
#[derive(Debug, Clone, Copy, Default)]
pub struct VlcUiUnits;

impl VlcUiUnits {
    pub const fn extra_large_spacing() -> f64 {
        Self::large_spacing() + Self::medium_spacing()
    }

    pub const fn large_spacing() -> f64 {
        16.0
    }

    pub const fn medium_spacing() -> f64 {
        8.0
    }

    pub const fn small_spacing() -> f64 {
        4.0
    }

    pub const fn extra_small_spacing() -> f64 {
        Self::small_spacing() / 2.0
    }

    pub const fn compact_control_padding() -> f64 {
        Self::small_spacing() + Self::extra_small_spacing()
    }

    pub const fn corner_radius() -> f64 {
        4.0
    }

    pub const fn medium_corner_radius() -> f64 {
        10.0
    }

    pub const fn large_corner_radius() -> f64 {
        12.0
    }

    pub const fn border_thickness() -> f64 {
        1.0
    }

    pub const fn dashed_border_dash_length() -> f64 {
        Self::small_spacing() + Self::extra_small_spacing()
    }

    pub const fn dashed_border_dash_spacing() -> f64 {
        Self::small_spacing() + Self::border_thickness()
    }

    pub const fn disabled_opacity() -> f64 {
        0.5
    }

    pub const fn mouse_drag_threshold() -> f64 {
        3.0
    }

    pub const fn small_icon_size() -> f64 {
        Self::large_spacing()
    }

    pub const fn medium_icon_size() -> f64 {
        Self::large_spacing() + Self::small_spacing()
    }

    pub const fn large_icon_size() -> f64 {
        26.0
    }

    pub const fn small_icon_button_size() -> f64 {
        28.0
    }

    pub const fn large_icon_container_size() -> f64 {
        40.0
    }

    pub const fn large_illustration_size() -> f64 {
        Self::large_spacing() * 4.0
    }

    pub const fn large_action_button_height() -> f64 {
        56.0
    }

    pub const fn action_button_compact_width_threshold() -> f64 {
        130.0
    }

    pub const fn action_button_narrow_width_threshold() -> f64 {
        160.0
    }

    pub const fn action_button_maximum_title_lines() -> usize {
        2
    }

    pub const fn scroll_bar_small_side_size() -> f64 {
        16.0
    }

    pub const fn large_table_view_row_height() -> f64 {
        100.0
    }

    pub const fn medium_table_view_row_height() -> f64 {
        50.0
    }

    pub const fn small_table_view_row_height() -> f64 {
        25.0
    }

    pub const fn video_library_table_view_row_height() -> f64 {
        42.0
    }

    pub const fn medium_detail_supplementary_view_collection_view_width() -> f64 {
        600.0
    }

    pub const fn medium_detail_supplementary_view_collection_view_height() -> f64 {
        300.0
    }

    pub const fn large_detail_supplementary_view_collection_view_width() -> f64 {
        800.0
    }

    pub const fn large_detail_supplementary_view_collection_view_height() -> f64 {
        500.0
    }

    pub const fn media_item_collection_view_item_footer_text_height() -> f64 {
        Self::small_spacing() + 16.0 + Self::small_spacing() + 16.0 + Self::small_spacing()
    }

    pub const fn default_media_item_collection_view_item_width() -> f64 {
        214.0
    }

    pub const fn default_media_item_collection_view_item_size() -> Size {
        let width = Self::default_media_item_collection_view_item_width();
        Size::new(
            width,
            width + Self::media_item_collection_view_item_footer_text_height(),
        )
    }

    pub const fn default_video_item_collection_view_item_size() -> Size {
        let width = Self::default_media_item_collection_view_item_width();
        let image_view_height =
            width * Self::video_item_collection_view_image_view_aspect_ratio_multiplier();
        Size::new(
            width,
            image_view_height + Self::media_item_collection_view_item_footer_text_height(),
        )
    }

    pub const fn library_compact_card_size() -> Size {
        Size::new(200.0, 72.0)
    }

    pub const fn video_item_collection_view_image_view_aspect_ratio_multiplier() -> f64 {
        10.0 / 16.0
    }

    pub const fn dynamic_collection_view_item_minimum_width() -> f64 {
        150.0
    }

    pub const fn dynamic_collection_view_item_maximum_width() -> f64 {
        200.0
    }

    pub const fn collection_view_item_minimum_width() -> f64 {
        Self::dynamic_collection_view_item_minimum_width()
    }

    pub const fn collection_view_min_items_in_row() -> u16 {
        2
    }

    pub const fn collection_view_item_spacing() -> f64 {
        Self::large_spacing()
    }

    pub const fn collection_view_section_insets() -> EdgeInsets {
        let inset = Self::large_spacing();
        EdgeInsets::new(inset, inset, inset, inset)
    }

    pub const fn library_home_actions_minimum_height() -> f64 {
        Self::large_action_button_height() * 2.0
            + Self::medium_spacing()
            + Self::large_spacing() * 2.0
    }

    pub const fn library_home_actions_narrow_width_threshold() -> f64 {
        600.0
    }

    pub const fn library_home_actions_grid_width_multiplier() -> f64 {
        0.52
    }

    pub const fn library_home_actions_logo_width_multiplier() -> f64 {
        0.22
    }

    /// Computes the adjusted collection-view item size for the given layout and user adjustment.
    pub fn adjusted_collection_view_item_size(
        layout: &CollectionViewLayoutMetrics,
        items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio,
        adjustment: isize,
    ) -> VlcResult<Size> {
        Ok(Self::adjusted_item_sizing(layout, items_aspect_ratio, adjustment)?.item_size)
    }

    /// Computes the full `VlcCollectionViewItemSizing` for a collection view and layout.
    pub fn adjusted_item_sizing(
        layout: &CollectionViewLayoutMetrics,
        items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio,
        adjustment: isize,
    ) -> VlcResult<VlcCollectionViewItemSizing> {
        let section_insets = layout.section_inset;
        let inter_item_spacing = layout.minimum_interitem_spacing;
        if !layout.bounds_width.is_finite()
            || !section_insets.left.is_finite()
            || !section_insets.right.is_finite()
            || !inter_item_spacing.is_finite()
        {
            return Err(VlcError::InvalidArg(
                "collection view layout metrics must be finite".to_owned(),
            ));
        }

        let min_denom = Self::dynamic_collection_view_item_minimum_width() + inter_item_spacing;
        let max_denom = Self::dynamic_collection_view_item_maximum_width() + inter_item_spacing;
        if min_denom <= 0.0 || max_denom <= 0.0 {
            return Err(VlcError::InvalidArg(
                "effective item width plus inter-item spacing must be positive".to_owned(),
            ));
        }

        let available_width = layout.bounds_width - (section_insets.left + section_insets.right);
        let max_possible_num_items_in_row = (available_width / min_denom).floor();
        let min_possible_num_items_in_row =
            (available_width / max_denom).ceil().min(max_possible_num_items_in_row);

        let mid_possible_num_items_in_row =
            ((min_possible_num_items_in_row + max_possible_num_items_in_row) / 2.0).round() as isize;

        let unclamped_num_items_in_row = mid_possible_num_items_in_row.saturating_add(adjustment);
        let min_items = Self::collection_view_min_items_in_row() as isize;
        let num_items_in_row = unclamped_num_items_in_row.max(min_items) as usize;
        let item_size =
            Self::item_size_for_collection_view(layout, items_aspect_ratio, num_items_in_row)?;

        Ok(VlcCollectionViewItemSizing {
            unclamped_row_item_count: unclamped_num_items_in_row,
            row_item_count: num_items_in_row,
            item_size,
        })
    }

    /// Computes item dimensions when laying out `num_items_in_row` items across the view width.
    pub fn item_size_for_collection_view(
        layout: &CollectionViewLayoutMetrics,
        items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio,
        num_items_in_row: usize,
    ) -> VlcResult<Size> {
        if num_items_in_row == 0 {
            return Err(VlcError::InvalidArg(
                "num_items_in_row must be greater than zero".to_owned(),
            ));
        }

        let section_insets = layout.section_inset;
        let inter_item_spacing = layout.minimum_interitem_spacing;
        if !layout.bounds_width.is_finite()
            || !section_insets.left.is_finite()
            || !section_insets.right.is_finite()
            || !inter_item_spacing.is_finite()
        {
            return Err(VlcError::InvalidArg(
                "collection view layout metrics must be finite".to_owned(),
            ));
        }

        let row_of_items_width = layout.bounds_width
            - (section_insets.left
                + section_insets.right
                + (inter_item_spacing * (num_items_in_row - 1) as f64)
                + 1.0);

        let item_width = (row_of_items_width / num_items_in_row as f64).max(1.0);
        let item_height = match items_aspect_ratio {
            VlcLibraryCollectionViewItemAspectRatio::DefaultItem => {
                item_width + Self::media_item_collection_view_item_footer_text_height()
            }
            VlcLibraryCollectionViewItemAspectRatio::VideoItem => {
                (item_width * Self::video_item_collection_view_image_view_aspect_ratio_multiplier())
                    + Self::media_item_collection_view_item_footer_text_height()
            }
        };

        Ok(Size::new(item_width, item_height))
    }

    pub const fn carousel_view_video_item_view_width() -> f64 {
        Self::carousel_view_item_view_height() / 9.0 * 16.0
    }

    pub const fn carousel_view_item_view_height() -> f64 {
        180.0
    }

    /// Returns `0.0` when no live AppKit `VLCLibraryWindow` context is attached.
    pub const fn library_window_content_safe_top_inset() -> f64 {
        0.0
    }

    /// Computes the window top safe inset from explicit macOS window metrics.
    pub const fn library_window_content_safe_top_inset_with_context(
        ctx: &LibraryWindowSafeAreaContext,
    ) -> f64 {
        if ctx.macos_11_or_later {
            return ctx.safe_area_top_inset;
        }
        if ctx.full_size_content_view {
            return ctx.content_view_height - ctx.content_layout_rect_height;
        }
        0.0
    }

    pub const fn library_toolbar_section_title_maximum_width() -> f64 {
        240.0
    }

    pub const fn library_view_scroll_view_content_insets_with_toolbar_height(
        toolbar_height: f64,
    ) -> EdgeInsets {
        let controls_bar_height = Self::library_window_controls_bar_height();
        // Additional padding for floating controls bar
        let controls_bar_padding = Self::large_spacing() * 2.0;

        EdgeInsets::new(
            Self::medium_spacing() + toolbar_height,
            Self::medium_spacing(),
            controls_bar_height + controls_bar_padding,
            Self::medium_spacing(),
        )
    }

    pub const fn library_view_scroll_view_content_insets() -> EdgeInsets {
        Self::library_view_scroll_view_content_insets_with_toolbar_height(
            Self::library_window_content_safe_top_inset(),
        )
    }

    pub const fn library_view_scroll_view_detail_list_content_insets_with_toolbar_height(
        toolbar_height: f64,
    ) -> EdgeInsets {
        let mut content_insets =
            Self::library_view_scroll_view_content_insets_with_toolbar_height(toolbar_height);
        content_insets.top -= Self::large_spacing();
        content_insets
    }

    pub fn library_view_scroll_view_detail_list_content_insets() -> EdgeInsets {
        static CONTENT_INSETS: OnceLock<EdgeInsets> = OnceLock::new();
        *CONTENT_INSETS.get_or_init(|| {
            Self::library_view_scroll_view_detail_list_content_insets_with_toolbar_height(
                Self::library_window_content_safe_top_inset(),
            )
        })
    }

    pub const fn library_view_scroll_view_detail_grid_content_insets_with_toolbar_height(
        toolbar_height: f64,
    ) -> EdgeInsets {
        let mut content_insets =
            Self::library_view_scroll_view_content_insets_with_toolbar_height(toolbar_height);
        content_insets.top += Self::medium_spacing();
        content_insets
    }

    pub fn library_view_scroll_view_detail_grid_content_insets() -> EdgeInsets {
        static CONTENT_INSETS: OnceLock<EdgeInsets> = OnceLock::new();
        *CONTENT_INSETS.get_or_init(|| {
            Self::library_view_scroll_view_detail_grid_content_insets_with_toolbar_height(
                Self::library_window_content_safe_top_inset(),
            )
        })
    }

    pub const fn library_view_scroll_view_scroller_insets_with_toolbar_height(
        toolbar_height: f64,
    ) -> EdgeInsets {
        let content_insets =
            Self::library_view_scroll_view_content_insets_with_toolbar_height(toolbar_height);
        EdgeInsets::new(
            -content_insets.top + toolbar_height,
            -content_insets.left,
            -content_insets.bottom,
            -content_insets.right,
        )
    }

    pub const fn library_view_scroll_view_scroller_insets() -> EdgeInsets {
        Self::library_view_scroll_view_scroller_insets_with_toolbar_height(
            Self::library_window_content_safe_top_inset(),
        )
    }

    pub const fn controls_fade_animation_duration() -> f64 {
        0.4
    }

    pub const fn library_split_view_selection_view_minimum_width() -> f64 {
        220.0
    }

    pub const fn library_split_view_selection_view_default_width() -> f64 {
        280.0
    }

    pub const fn library_split_view_main_view_minimum_width() -> f64 {
        400.0
    }

    pub const fn library_window_controls_bar_height() -> f64 {
        48.0
    }

    pub const fn library_window_controls_bar_narrow_width_threshold() -> f64 {
        768.0
    }

    pub const fn library_window_nav_sidebar_min_width() -> f64 {
        180.0
    }

    pub const fn library_window_nav_sidebar_max_width() -> f64 {
        300.0
    }

    pub const fn library_window_play_queue_sidebar_max_width() -> f64 {
        400.0
    }

    pub const fn large_playback_control_button_size() -> f64 {
        64.0
    }

    pub const fn medium_playback_control_button_size() -> f64 {
        48.0
    }

    pub const fn small_playback_control_button_size() -> f64 {
        32.0
    }

    pub const fn playback_settings_popover_control_column_width() -> f64 {
        Self::small_spacing() * 57.0
    }

    pub const fn playback_settings_popover_minimum_content_width() -> f64 {
        Self::small_spacing() * 75.0
    }

    pub const fn playback_popover_row_height() -> f64 {
        Self::extra_large_spacing()
    }

    pub const fn playback_popover_name_column_width() -> f64 {
        Self::small_spacing() * 55.0
    }

    pub const fn playback_popover_time_column_width() -> f64 {
        Self::small_spacing() * 19.0
    }

    pub const fn slider_tick_thickness() -> f64 {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spacing_and_derived_constants_match_upstream() {
        assert_eq!(VlcUiUnits::small_spacing(), 4.0);
        assert_eq!(VlcUiUnits::medium_spacing(), 8.0);
        assert_eq!(VlcUiUnits::large_spacing(), 16.0);
        assert_eq!(VlcUiUnits::extra_large_spacing(), 24.0);
        assert_eq!(VlcUiUnits::extra_small_spacing(), 2.0);
        assert_eq!(VlcUiUnits::compact_control_padding(), 6.0);
        assert_eq!(VlcUiUnits::dashed_border_dash_length(), 6.0);
        assert_eq!(VlcUiUnits::dashed_border_dash_spacing(), 5.0);
        assert_eq!(VlcUiUnits::media_item_collection_view_item_footer_text_height(), 44.0);
        assert_eq!(
            VlcUiUnits::default_media_item_collection_view_item_size(),
            Size::new(214.0, 258.0)
        );
        assert_eq!(
            VlcUiUnits::default_video_item_collection_view_item_size(),
            Size::new(214.0, 214.0 * (10.0 / 16.0) + 44.0)
        );
        assert_eq!(VlcUiUnits::carousel_view_video_item_view_width(), 320.0);
        assert_eq!(VlcUiUnits::library_home_actions_minimum_height(), 152.0);
        assert_eq!(VlcUiUnits::playback_settings_popover_control_column_width(), 228.0);
        assert_eq!(VlcUiUnits::playback_settings_popover_minimum_content_width(), 300.0);
        assert_eq!(VlcUiUnits::playback_popover_name_column_width(), 220.0);
        assert_eq!(VlcUiUnits::playback_popover_time_column_width(), 76.0);
        assert_eq!(VlcSpacingToken::Large.points(), 16.0);
    }

    #[test]
    fn adjusted_item_sizing_computes_rows_and_clamps_minimum() {
        let layout = CollectionViewLayoutMetrics::new(
            1000.0,
            VlcUiUnits::collection_view_section_insets(),
            VlcUiUnits::collection_view_item_spacing(),
        );
        // available = 1000 - 32 = 968
        // max = floor(968 / 166) = 5, min = min(ceil(968 / 216), 5) = 5, mid = 5
        let sizing = VlcUiUnits::adjusted_item_sizing(
            &layout,
            VlcLibraryCollectionViewItemAspectRatio::DefaultItem,
            0,
        )
        .expect("valid layout");
        assert_eq!(sizing.unclamped_row_item_count, 5);
        assert_eq!(sizing.row_item_count, 5);
        // row_of_items_width = 1000 - (32 + 16*4 + 1) = 903; item_width = 903 / 5 = 180.6
        assert!((sizing.item_size.width - 180.6).abs() < 1e-9);
        assert!((sizing.item_size.height - (180.6 + 44.0)).abs() < 1e-9);

        // Negative adjustment clamps row_item_count to 2 while preserving unclamped count.
        let clamped = VlcUiUnits::adjusted_item_sizing(
            &layout,
            VlcLibraryCollectionViewItemAspectRatio::VideoItem,
            -4,
        )
        .expect("valid clamped layout");
        assert_eq!(clamped.unclamped_row_item_count, 1);
        assert_eq!(clamped.row_item_count, 2);
        let expected_w = (1000.0 - (32.0 + 16.0 + 1.0)) / 2.0;
        let expected_h = expected_w * (10.0 / 16.0) + 44.0;
        assert!((clamped.item_size.width - expected_w).abs() < 1e-9);
        assert!((clamped.item_size.height - expected_h).abs() < 1e-9);
    }

    #[test]
    fn item_size_rejects_zero_rows_and_narrow_bounds_clamp_width() {
        let layout = CollectionViewLayoutMetrics::new(10.0, EdgeInsets::new(16.0, 16.0, 16.0, 16.0), 16.0);
        let err = VlcUiUnits::item_size_for_collection_view(
            &layout,
            VlcLibraryCollectionViewItemAspectRatio::DefaultItem,
            0,
        );
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));

        let narrow_size = VlcUiUnits::item_size_for_collection_view(
            &layout,
            VlcLibraryCollectionViewItemAspectRatio::DefaultItem,
            2,
        )
        .expect("non-zero row count");
        assert_eq!(narrow_size, Size::new(1.0, 45.0));
    }

    #[test]
    fn scroll_view_and_safe_area_insets_match_upstream_formulas() {
        let ctx_modern = LibraryWindowSafeAreaContext {
            macos_11_or_later: true,
            safe_area_top_inset: 28.0,
            full_size_content_view: false,
            content_view_height: 600.0,
            content_layout_rect_height: 572.0,
        };
        assert_eq!(
            VlcUiUnits::library_window_content_safe_top_inset_with_context(&ctx_modern),
            28.0
        );

        let ctx_legacy_full = LibraryWindowSafeAreaContext {
            macos_11_or_later: false,
            safe_area_top_inset: 0.0,
            full_size_content_view: true,
            content_view_height: 600.0,
            content_layout_rect_height: 562.0,
        };
        assert_eq!(
            VlcUiUnits::library_window_content_safe_top_inset_with_context(&ctx_legacy_full),
            38.0
        );

        let base = VlcUiUnits::library_view_scroll_view_content_insets_with_toolbar_height(28.0);
        assert_eq!(base, EdgeInsets::new(36.0, 8.0, 80.0, 8.0));

        let detail_list =
            VlcUiUnits::library_view_scroll_view_detail_list_content_insets_with_toolbar_height(28.0);
        assert_eq!(detail_list, EdgeInsets::new(20.0, 8.0, 80.0, 8.0));

        let detail_grid =
            VlcUiUnits::library_view_scroll_view_detail_grid_content_insets_with_toolbar_height(28.0);
        assert_eq!(detail_grid, EdgeInsets::new(44.0, 8.0, 80.0, 8.0));

        let scroller =
            VlcUiUnits::library_view_scroll_view_scroller_insets_with_toolbar_height(28.0);
        assert_eq!(scroller, EdgeInsets::new(-8.0, -8.0, -80.0, -8.0));
    }
}
