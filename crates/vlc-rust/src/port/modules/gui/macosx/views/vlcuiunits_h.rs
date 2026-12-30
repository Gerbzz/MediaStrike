//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCUIUnits.h`.
//!
//! Upstream file: `modules/gui/macosx/views/VLCUIUnits.h` (with constant
//! values and collection-view item sizing logic from `VLCUIUnits.m`).
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! License: GPL-2.0-or-later
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version.

use crate::prelude::*;

/// Cocoa floating-point scalar (`CGFloat` on 64-bit macOS).
pub type CGFloat = f64;
/// Cocoa signed pointer-sized integer (`NSInteger`).
pub type NSInteger = isize;
/// Cocoa unsigned pointer-sized integer (`NSUInteger`).
pub type NSUInteger = usize;

/// Pure-Rust representation of AppKit's `NSSize` / CoreGraphics `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NSSize {
    pub width: CGFloat,
    pub height: CGFloat,
}

impl NSSize {
    /// Creates a new `NSSize` with the given `width` and `height` in points.
    pub const fn new(width: CGFloat, height: CGFloat) -> Self {
        Self { width, height }
    }
}

/// Pure-Rust representation of AppKit's `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NSEdgeInsets {
    pub top: CGFloat,
    pub left: CGFloat,
    pub bottom: CGFloat,
    pub right: CGFloat,
}

impl NSEdgeInsets {
    /// Creates edge insets matching `NSEdgeInsetsMake(top, left, bottom, right)`.
    pub const fn new(top: CGFloat, left: CGFloat, bottom: CGFloat, right: CGFloat) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }

    /// Creates uniform edge insets on all four sides.
    pub const fn uniform(inset: CGFloat) -> Self {
        Self {
            top: inset,
            left: inset,
            bottom: inset,
            right: inset,
        }
    }

    /// Total horizontal inset (`left + right`).
    pub const fn horizontal(self) -> CGFloat {
        self.left + self.right
    }

    /// Total vertical inset (`top + bottom`).
    pub const fn vertical(self) -> CGFloat {
        self.top + self.bottom
    }
}

/// Aspect ratio mode for library collection view items
/// (`VLCLibraryCollectionViewItemAspectRatio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VLCLibraryCollectionViewItemAspectRatio {
    #[default]
    DefaultItem = 0,
    VideoItem = 1,
}

/// Semantic spacing tokens (`VLCSpacingToken`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(isize)]
pub enum VLCSpacingToken {
    #[default]
    None = 0,
    /// `smallSpacing` (4 pt).
    Small = 1,
    /// `mediumSpacing` (8 pt).
    Medium = 2,
    /// `largeSpacing` (16 pt).
    Large = 3,
}

impl VLCSpacingToken {
    /// Resolves the spacing token to its point value in `VLCUIUnits`.
    pub const fn points(self) -> CGFloat {
        match self {
            Self::None => 0.0,
            Self::Small => VLCUIUnits::SMALL_SPACING,
            Self::Medium => VLCUIUnits::MEDIUM_SPACING,
            Self::Large => VLCUIUnits::LARGE_SPACING,
        }
    }
}

/// `NSUserDefaults` key storing the user's collection-view row-count adjustment
/// (`VLCLibraryCollectionViewItemAdjustmentKey`).
pub const VLCLibraryCollectionViewItemAdjustmentKey: &str =
    "VLCLibraryCollectionViewItemAdjustmentKey";

/// Calculated item sizing output for a library collection view
/// (`VLCCollectionViewItemSizing`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VLCCollectionViewItemSizing {
    pub unclamped_row_item_count: NSInteger,
    pub row_item_count: NSUInteger,
    pub item_size: NSSize,
}

impl VLCCollectionViewItemSizing {
    pub const fn new(
        unclamped_row_item_count: NSInteger,
        row_item_count: NSUInteger,
        item_size: NSSize,
    ) -> Self {
        Self {
            unclamped_row_item_count,
            row_item_count,
            item_size,
        }
    }
}

/// Layout inputs extracted from `NSCollectionView` and
/// `VLCLibraryCollectionViewFlowLayout` for item sizing calculations.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VLCCollectionViewLayoutInput {
    pub collection_view_width: CGFloat,
    pub section_inset: NSEdgeInsets,
    pub minimum_interitem_spacing: CGFloat,
    pub adjustment: NSInteger,
}

impl Default for VLCCollectionViewLayoutInput {
    fn default() -> Self {
        Self {
            collection_view_width: 0.0,
            section_inset: VLCUIUnits::COLLECTION_VIEW_SECTION_INSETS,
            minimum_interitem_spacing: VLCUIUnits::COLLECTION_VIEW_ITEM_SPACING,
            adjustment: 0,
        }
    }
}

/// Window geometry inputs used to compute `libraryWindowContentSafeTopInset`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VLCLibraryWindowSafeAreaInput {
    /// Available `safeAreaInsets.top` on macOS 11+ (if present).
    pub safe_area_top: Option<CGFloat>,
    /// Whether `NSWindowStyleMaskFullSizeContentView` is enabled.
    pub full_size_content_view: bool,
    /// `contentView.frame.size.height` (pre-macOS 11 fallback).
    pub content_view_height: CGFloat,
    /// `contentLayoutRect.size.height` (pre-macOS 11 fallback).
    pub content_layout_rect_height: CGFloat,
}

/// Centralized macOS interface layout units, dimensions, insets, and
/// collection-view sizing helpers (`VLCUIUnits`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VLCUIUnits;

impl VLCUIUnits {
    // Note that these values are not necessarily linked to the layout defined in the .xib files.
    // If the spacing in the layout is changed you will want to change these values too.

    pub const LARGE_SPACING: CGFloat = 16.0;
    pub const MEDIUM_SPACING: CGFloat = 8.0;
    pub const SMALL_SPACING: CGFloat = 4.0;
    pub const EXTRA_LARGE_SPACING: CGFloat = Self::LARGE_SPACING + Self::MEDIUM_SPACING;
    pub const EXTRA_SMALL_SPACING: CGFloat = Self::SMALL_SPACING / 2.0;
    pub const COMPACT_CONTROL_PADDING: CGFloat = Self::SMALL_SPACING + Self::EXTRA_SMALL_SPACING;

    pub const CORNER_RADIUS: CGFloat = 4.0;
    pub const MEDIUM_CORNER_RADIUS: CGFloat = 10.0;
    pub const LARGE_CORNER_RADIUS: CGFloat = 12.0;

    pub const BORDER_THICKNESS: CGFloat = 1.0;
    pub const DASHED_BORDER_DASH_LENGTH: CGFloat =
        Self::SMALL_SPACING + Self::EXTRA_SMALL_SPACING;
    pub const DASHED_BORDER_DASH_SPACING: CGFloat = Self::SMALL_SPACING + Self::BORDER_THICKNESS;

    pub const DISABLED_OPACITY: CGFloat = 0.5;

    /// Minimum mouse movement, in points, before a click becomes a drag.
    pub const MOUSE_DRAG_THRESHOLD: CGFloat = 3.0;

    // Common icon, illustration and action-button sizes.
    pub const SMALL_ICON_SIZE: CGFloat = Self::LARGE_SPACING;
    pub const MEDIUM_ICON_SIZE: CGFloat = Self::LARGE_SPACING + Self::SMALL_SPACING;
    pub const LARGE_ICON_SIZE: CGFloat = 26.0;
    pub const SMALL_ICON_BUTTON_SIZE: CGFloat = 28.0;
    pub const LARGE_ICON_CONTAINER_SIZE: CGFloat = 40.0;
    pub const LARGE_ILLUSTRATION_SIZE: CGFloat = Self::LARGE_SPACING * 4.0;
    pub const LARGE_ACTION_BUTTON_HEIGHT: CGFloat = 56.0;
    pub const ACTION_BUTTON_COMPACT_WIDTH_THRESHOLD: CGFloat = 130.0;
    pub const ACTION_BUTTON_NARROW_WIDTH_THRESHOLD: CGFloat = 160.0;
    pub const ACTION_BUTTON_MAXIMUM_TITLE_LINES: NSUInteger = 2;

    pub const SCROLL_BAR_SMALL_SIDE_SIZE: CGFloat = 16.0;

    pub const LARGE_TABLE_VIEW_ROW_HEIGHT: CGFloat = 100.0;
    pub const MEDIUM_TABLE_VIEW_ROW_HEIGHT: CGFloat = 50.0;
    pub const SMALL_TABLE_VIEW_ROW_HEIGHT: CGFloat = 25.0;
    pub const VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT: CGFloat = 42.0;
    pub const MEDIUM_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_WIDTH: CGFloat = 600.0;
    pub const MEDIUM_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_HEIGHT: CGFloat = 300.0;
    pub const LARGE_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_WIDTH: CGFloat = 800.0;
    pub const LARGE_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_HEIGHT: CGFloat = 500.0;

    // NOTE: These will need to be changed after changes to the VLCMediaItemCollectionViewItem XIB.
    pub const MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT: CGFloat =
        Self::SMALL_SPACING + 16.0 + Self::SMALL_SPACING + 16.0 + Self::SMALL_SPACING;
    pub const VIDEO_ITEM_COLLECTION_VIEW_IMAGE_VIEW_ASPECT_RATIO_MULTIPLIER: CGFloat = 10.0 / 16.0;
    pub const DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH: CGFloat = 214.0;
    pub const DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_SIZE: NSSize = NSSize::new(
        Self::DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH,
        Self::DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH
            + Self::MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT,
    );
    pub const DEFAULT_VIDEO_ITEM_COLLECTION_VIEW_ITEM_SIZE: NSSize = NSSize::new(
        Self::DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH,
        Self::DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH
            * Self::VIDEO_ITEM_COLLECTION_VIEW_IMAGE_VIEW_ASPECT_RATIO_MULTIPLIER
            + Self::MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT,
    );

    pub const LIBRARY_COMPACT_CARD_SIZE: NSSize = NSSize::new(200.0, 72.0);

    pub const DYNAMIC_COLLECTION_VIEW_ITEM_MINIMUM_WIDTH: CGFloat = 150.0;
    pub const DYNAMIC_COLLECTION_VIEW_ITEM_MAXIMUM_WIDTH: CGFloat = 200.0;
    pub const COLLECTION_VIEW_ITEM_MINIMUM_WIDTH: CGFloat =
        Self::DYNAMIC_COLLECTION_VIEW_ITEM_MINIMUM_WIDTH;
    pub const COLLECTION_VIEW_MIN_ITEMS_IN_ROW: u16 = 2;

    pub const COLLECTION_VIEW_ITEM_SPACING: CGFloat = Self::LARGE_SPACING;
    pub const COLLECTION_VIEW_SECTION_INSETS: NSEdgeInsets =
        NSEdgeInsets::uniform(Self::LARGE_SPACING);

    pub const CAROUSEL_VIEW_ITEM_VIEW_HEIGHT: CGFloat = 180.0;
    pub const CAROUSEL_VIEW_VIDEO_ITEM_VIEW_WIDTH: CGFloat =
        Self::CAROUSEL_VIEW_ITEM_VIEW_HEIGHT / 9.0 * 16.0;

    // Home drop-area layout.
    pub const LIBRARY_HOME_ACTIONS_MINIMUM_HEIGHT: CGFloat =
        Self::LARGE_ACTION_BUTTON_HEIGHT * 2.0 + Self::MEDIUM_SPACING + Self::LARGE_SPACING * 2.0;
    pub const LIBRARY_HOME_ACTIONS_NARROW_WIDTH_THRESHOLD: CGFloat = 600.0;
    pub const LIBRARY_HOME_ACTIONS_GRID_WIDTH_MULTIPLIER: CGFloat = 0.52;
    pub const LIBRARY_HOME_ACTIONS_LOGO_WIDTH_MULTIPLIER: CGFloat = 0.22;

    pub const LIBRARY_TOOLBAR_SECTION_TITLE_MAXIMUM_WIDTH: CGFloat = 240.0;

    pub const CONTROLS_FADE_ANIMATION_DURATION: CGFloat = 0.4;

    pub const LIBRARY_WINDOW_CONTROLS_BAR_HEIGHT: CGFloat = 48.0;
    pub const LIBRARY_WINDOW_CONTROLS_BAR_NARROW_WIDTH_THRESHOLD: CGFloat = 768.0;

    pub const LIBRARY_SPLIT_VIEW_SELECTION_VIEW_MINIMUM_WIDTH: CGFloat = 220.0;
    pub const LIBRARY_SPLIT_VIEW_SELECTION_VIEW_DEFAULT_WIDTH: CGFloat = 280.0;
    pub const LIBRARY_SPLIT_VIEW_MAIN_VIEW_MINIMUM_WIDTH: CGFloat = 400.0;
    pub const LIBRARY_WINDOW_NAV_SIDEBAR_MIN_WIDTH: CGFloat = 180.0;
    pub const LIBRARY_WINDOW_NAV_SIDEBAR_MAX_WIDTH: CGFloat = 300.0;
    pub const LIBRARY_WINDOW_PLAY_QUEUE_SIDEBAR_MAX_WIDTH: CGFloat = 400.0;

    pub const LARGE_PLAYBACK_CONTROL_BUTTON_SIZE: CGFloat = 64.0;
    pub const MEDIUM_PLAYBACK_CONTROL_BUTTON_SIZE: CGFloat = 48.0;
    pub const SMALL_PLAYBACK_CONTROL_BUTTON_SIZE: CGFloat = 32.0;

    pub const PLAYBACK_SETTINGS_POPOVER_CONTROL_COLUMN_WIDTH: CGFloat = Self::SMALL_SPACING * 57.0;
    pub const PLAYBACK_SETTINGS_POPOVER_MINIMUM_CONTENT_WIDTH: CGFloat = Self::SMALL_SPACING * 75.0;

    pub const PLAYBACK_POPOVER_ROW_HEIGHT: CGFloat = Self::EXTRA_LARGE_SPACING;
    pub const PLAYBACK_POPOVER_NAME_COLUMN_WIDTH: CGFloat = Self::SMALL_SPACING * 55.0;
    pub const PLAYBACK_POPOVER_TIME_COLUMN_WIDTH: CGFloat = Self::SMALL_SPACING * 19.0;

    pub const SLIDER_TICK_THICKNESS: CGFloat = 1.0;

    pub const fn extra_large_spacing() -> CGFloat {
        Self::EXTRA_LARGE_SPACING
    }

    pub const fn large_spacing() -> CGFloat {
        Self::LARGE_SPACING
    }

    pub const fn medium_spacing() -> CGFloat {
        Self::MEDIUM_SPACING
    }

    pub const fn small_spacing() -> CGFloat {
        Self::SMALL_SPACING
    }

    pub const fn extra_small_spacing() -> CGFloat {
        Self::EXTRA_SMALL_SPACING
    }

    pub const fn compact_control_padding() -> CGFloat {
        Self::COMPACT_CONTROL_PADDING
    }

    pub const fn corner_radius() -> CGFloat {
        Self::CORNER_RADIUS
    }

    pub const fn medium_corner_radius() -> CGFloat {
        Self::MEDIUM_CORNER_RADIUS
    }

    pub const fn large_corner_radius() -> CGFloat {
        Self::LARGE_CORNER_RADIUS
    }

    pub const fn border_thickness() -> CGFloat {
        Self::BORDER_THICKNESS
    }

    pub const fn dashed_border_dash_length() -> CGFloat {
        Self::DASHED_BORDER_DASH_LENGTH
    }

    pub const fn dashed_border_dash_spacing() -> CGFloat {
        Self::DASHED_BORDER_DASH_SPACING
    }

    pub const fn disabled_opacity() -> CGFloat {
        Self::DISABLED_OPACITY
    }

    pub const fn mouse_drag_threshold() -> CGFloat {
        Self::MOUSE_DRAG_THRESHOLD
    }

    pub const fn small_icon_size() -> CGFloat {
        Self::SMALL_ICON_SIZE
    }

    pub const fn medium_icon_size() -> CGFloat {
        Self::MEDIUM_ICON_SIZE
    }

    pub const fn large_icon_size() -> CGFloat {
        Self::LARGE_ICON_SIZE
    }

    pub const fn small_icon_button_size() -> CGFloat {
        Self::SMALL_ICON_BUTTON_SIZE
    }

    pub const fn large_icon_container_size() -> CGFloat {
        Self::LARGE_ICON_CONTAINER_SIZE
    }

    pub const fn large_illustration_size() -> CGFloat {
        Self::LARGE_ILLUSTRATION_SIZE
    }

    pub const fn large_action_button_height() -> CGFloat {
        Self::LARGE_ACTION_BUTTON_HEIGHT
    }

    pub const fn action_button_compact_width_threshold() -> CGFloat {
        Self::ACTION_BUTTON_COMPACT_WIDTH_THRESHOLD
    }

    pub const fn action_button_narrow_width_threshold() -> CGFloat {
        Self::ACTION_BUTTON_NARROW_WIDTH_THRESHOLD
    }

    pub const fn action_button_maximum_title_lines() -> NSUInteger {
        Self::ACTION_BUTTON_MAXIMUM_TITLE_LINES
    }

    pub const fn scroll_bar_small_side_size() -> CGFloat {
        Self::SCROLL_BAR_SMALL_SIDE_SIZE
    }

    pub const fn large_table_view_row_height() -> CGFloat {
        Self::LARGE_TABLE_VIEW_ROW_HEIGHT
    }

    pub const fn medium_table_view_row_height() -> CGFloat {
        Self::MEDIUM_TABLE_VIEW_ROW_HEIGHT
    }

    pub const fn small_table_view_row_height() -> CGFloat {
        Self::SMALL_TABLE_VIEW_ROW_HEIGHT
    }

    pub const fn video_library_table_view_row_height() -> CGFloat {
        Self::VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT
    }

    pub const fn medium_detail_supplementary_view_collection_view_width() -> CGFloat {
        Self::MEDIUM_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_WIDTH
    }

    pub const fn medium_detail_supplementary_view_collection_view_height() -> CGFloat {
        Self::MEDIUM_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_HEIGHT
    }

    pub const fn large_detail_supplementary_view_collection_view_width() -> CGFloat {
        Self::LARGE_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_WIDTH
    }

    pub const fn large_detail_supplementary_view_collection_view_height() -> CGFloat {
        Self::LARGE_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_HEIGHT
    }

    pub const fn media_item_collection_view_item_footer_text_height() -> CGFloat {
        Self::MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT
    }

    pub const fn video_item_collection_view_image_view_aspect_ratio_multiplier() -> CGFloat {
        Self::VIDEO_ITEM_COLLECTION_VIEW_IMAGE_VIEW_ASPECT_RATIO_MULTIPLIER
    }

    pub const fn default_media_item_collection_view_item_width() -> CGFloat {
        Self::DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH
    }

    pub const fn default_media_item_collection_view_item_size() -> NSSize {
        Self::DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_SIZE
    }

    pub const fn default_video_item_collection_view_item_size() -> NSSize {
        Self::DEFAULT_VIDEO_ITEM_COLLECTION_VIEW_ITEM_SIZE
    }

    pub const fn library_compact_card_size() -> NSSize {
        Self::LIBRARY_COMPACT_CARD_SIZE
    }

    pub const fn dynamic_collection_view_item_minimum_width() -> CGFloat {
        Self::DYNAMIC_COLLECTION_VIEW_ITEM_MINIMUM_WIDTH
    }

    pub const fn dynamic_collection_view_item_maximum_width() -> CGFloat {
        Self::DYNAMIC_COLLECTION_VIEW_ITEM_MAXIMUM_WIDTH
    }

    pub const fn collection_view_item_minimum_width() -> CGFloat {
        Self::COLLECTION_VIEW_ITEM_MINIMUM_WIDTH
    }

    pub const fn collection_view_min_items_in_row() -> u16 {
        Self::COLLECTION_VIEW_MIN_ITEMS_IN_ROW
    }

    pub const fn collection_view_item_spacing() -> CGFloat {
        Self::COLLECTION_VIEW_ITEM_SPACING
    }

    pub const fn collection_view_section_insets() -> NSEdgeInsets {
        Self::COLLECTION_VIEW_SECTION_INSETS
    }

    pub const fn carousel_view_video_item_view_width() -> CGFloat {
        Self::CAROUSEL_VIEW_VIDEO_ITEM_VIEW_WIDTH
    }

    pub const fn carousel_view_item_view_height() -> CGFloat {
        Self::CAROUSEL_VIEW_ITEM_VIEW_HEIGHT
    }

    pub const fn library_home_actions_minimum_height() -> CGFloat {
        Self::LIBRARY_HOME_ACTIONS_MINIMUM_HEIGHT
    }

    pub const fn library_home_actions_narrow_width_threshold() -> CGFloat {
        Self::LIBRARY_HOME_ACTIONS_NARROW_WIDTH_THRESHOLD
    }

    pub const fn library_home_actions_grid_width_multiplier() -> CGFloat {
        Self::LIBRARY_HOME_ACTIONS_GRID_WIDTH_MULTIPLIER
    }

    pub const fn library_home_actions_logo_width_multiplier() -> CGFloat {
        Self::LIBRARY_HOME_ACTIONS_LOGO_WIDTH_MULTIPLIER
    }

    /// Computes `libraryWindowContentSafeTopInset` from window geometry.
    pub const fn library_window_content_safe_top_inset(
        window: VLCLibraryWindowSafeAreaInput,
    ) -> CGFloat {
        if let Some(top) = window.safe_area_top {
            return top;
        }
        if window.full_size_content_view {
            return window.content_view_height - window.content_layout_rect_height;
        }
        0.0
    }

    /// Computes `libraryViewScrollViewContentInsets` given `safe_top_inset`
    /// (`libraryWindowContentSafeTopInset`).
    pub const fn library_view_scroll_view_content_insets(
        safe_top_inset: CGFloat,
    ) -> NSEdgeInsets {
        let controls_bar_padding = Self::LARGE_SPACING * 2.0;
        NSEdgeInsets::new(
            Self::MEDIUM_SPACING + safe_top_inset,
            Self::MEDIUM_SPACING,
            Self::LIBRARY_WINDOW_CONTROLS_BAR_HEIGHT + controls_bar_padding,
            Self::MEDIUM_SPACING,
        )
    }

    /// Computes `libraryViewScrollViewDetailListContentInsets`.
    pub const fn library_view_scroll_view_detail_list_content_insets(
        safe_top_inset: CGFloat,
    ) -> NSEdgeInsets {
        let mut insets = Self::library_view_scroll_view_content_insets(safe_top_inset);
        insets.top -= Self::LARGE_SPACING;
        insets
    }

    /// Computes `libraryViewScrollViewDetailGridContentInsets`.
    pub const fn library_view_scroll_view_detail_grid_content_insets(
        safe_top_inset: CGFloat,
    ) -> NSEdgeInsets {
        let mut insets = Self::library_view_scroll_view_content_insets(safe_top_inset);
        insets.top += Self::MEDIUM_SPACING;
        insets
    }

    /// Computes `libraryViewScrollViewScrollerInsets`.
    pub const fn library_view_scroll_view_scroller_insets(
        safe_top_inset: CGFloat,
    ) -> NSEdgeInsets {
        let content_insets = Self::library_view_scroll_view_content_insets(safe_top_inset);
        NSEdgeInsets::new(
            -content_insets.top + safe_top_inset,
            -content_insets.left,
            -content_insets.bottom,
            -content_insets.right,
        )
    }

    pub const fn library_toolbar_section_title_maximum_width() -> CGFloat {
        Self::LIBRARY_TOOLBAR_SECTION_TITLE_MAXIMUM_WIDTH
    }

    pub const fn controls_fade_animation_duration() -> CGFloat {
        Self::CONTROLS_FADE_ANIMATION_DURATION
    }

    /// `controlsFadeAnimationDuration` expressed as a microsecond `VlcTick`.
    pub const fn controls_fade_animation_duration_ticks() -> VlcTick {
        vlc_tick_from_ms(400)
    }

    pub const fn library_window_controls_bar_height() -> CGFloat {
        Self::LIBRARY_WINDOW_CONTROLS_BAR_HEIGHT
    }

    pub const fn library_window_controls_bar_narrow_width_threshold() -> CGFloat {
        Self::LIBRARY_WINDOW_CONTROLS_BAR_NARROW_WIDTH_THRESHOLD
    }

    pub const fn library_split_view_selection_view_minimum_width() -> CGFloat {
        Self::LIBRARY_SPLIT_VIEW_SELECTION_VIEW_MINIMUM_WIDTH
    }

    pub const fn library_split_view_selection_view_default_width() -> CGFloat {
        Self::LIBRARY_SPLIT_VIEW_SELECTION_VIEW_DEFAULT_WIDTH
    }

    pub const fn library_split_view_main_view_minimum_width() -> CGFloat {
        Self::LIBRARY_SPLIT_VIEW_MAIN_VIEW_MINIMUM_WIDTH
    }

    pub const fn library_window_nav_sidebar_min_width() -> CGFloat {
        Self::LIBRARY_WINDOW_NAV_SIDEBAR_MIN_WIDTH
    }

    pub const fn library_window_nav_sidebar_max_width() -> CGFloat {
        Self::LIBRARY_WINDOW_NAV_SIDEBAR_MAX_WIDTH
    }

    pub const fn library_window_play_queue_sidebar_max_width() -> CGFloat {
        Self::LIBRARY_WINDOW_PLAY_QUEUE_SIDEBAR_MAX_WIDTH
    }

    pub const fn large_playback_control_button_size() -> CGFloat {
        Self::LARGE_PLAYBACK_CONTROL_BUTTON_SIZE
    }

    pub const fn medium_playback_control_button_size() -> CGFloat {
        Self::MEDIUM_PLAYBACK_CONTROL_BUTTON_SIZE
    }

    pub const fn small_playback_control_button_size() -> CGFloat {
        Self::SMALL_PLAYBACK_CONTROL_BUTTON_SIZE
    }

    pub const fn playback_settings_popover_control_column_width() -> CGFloat {
        Self::PLAYBACK_SETTINGS_POPOVER_CONTROL_COLUMN_WIDTH
    }

    pub const fn playback_settings_popover_minimum_content_width() -> CGFloat {
        Self::PLAYBACK_SETTINGS_POPOVER_MINIMUM_CONTENT_WIDTH
    }

    pub const fn playback_popover_row_height() -> CGFloat {
        Self::PLAYBACK_POPOVER_ROW_HEIGHT
    }

    pub const fn playback_popover_name_column_width() -> CGFloat {
        Self::PLAYBACK_POPOVER_NAME_COLUMN_WIDTH
    }

    pub const fn playback_popover_time_column_width() -> CGFloat {
        Self::PLAYBACK_POPOVER_TIME_COLUMN_WIDTH
    }

    pub const fn slider_tick_thickness() -> CGFloat {
        Self::SLIDER_TICK_THICKNESS
    }

    /// Ports `+adjustedCollectionViewItemSizeForCollectionView:withLayout:withItemsAspectRatio:`.
    pub fn adjusted_collection_view_item_size(
        layout: VLCCollectionViewLayoutInput,
        items_aspect_ratio: VLCLibraryCollectionViewItemAspectRatio,
    ) -> NSSize {
        Self::adjusted_item_sizing(layout, items_aspect_ratio).item_size
    }

    /// Ports `+adjustedItemSizingForCollectionView:withLayout:withItemsAspectRatio:`.
    pub fn adjusted_item_sizing(
        layout: VLCCollectionViewLayoutInput,
        items_aspect_ratio: VLCLibraryCollectionViewItemAspectRatio,
    ) -> VLCCollectionViewItemSizing {
        let inter_item_spacing = layout.minimum_interitem_spacing;
        let available_width =
            layout.collection_view_width - layout.section_inset.horizontal();

        let max_possible_num_items_in_row = (available_width
            / (Self::DYNAMIC_COLLECTION_VIEW_ITEM_MINIMUM_WIDTH + inter_item_spacing))
            .floor();
        let min_possible_num_items_in_row = (available_width
            / (Self::DYNAMIC_COLLECTION_VIEW_ITEM_MAXIMUM_WIDTH + inter_item_spacing))
            .ceil()
            .min(max_possible_num_items_in_row);

        let mid_possible_num_items_in_row =
            ((min_possible_num_items_in_row + max_possible_num_items_in_row) / 2.0).round();

        let unclamped_num_items_in_row =
            (mid_possible_num_items_in_row as NSInteger).saturating_add(layout.adjustment);
        let num_items_in_row = unclamped_num_items_in_row
            .max(Self::COLLECTION_VIEW_MIN_ITEMS_IN_ROW as NSInteger)
            as NSUInteger;

        let item_size = Self::item_size_for_row_count(
            layout.collection_view_width,
            layout.section_inset,
            inter_item_spacing,
            items_aspect_ratio,
            num_items_in_row,
        );

        VLCCollectionViewItemSizing {
            unclamped_row_item_count: unclamped_num_items_in_row,
            row_item_count: num_items_in_row,
            item_size,
        }
    }

    /// Checked variant of `adjusted_item_sizing` returning `VlcError::InvalidArg`
    /// if layout geometry contains non-finite numbers or invalid negative spacing.
    pub fn try_adjusted_item_sizing(
        layout: VLCCollectionViewLayoutInput,
        items_aspect_ratio: VLCLibraryCollectionViewItemAspectRatio,
    ) -> VlcResult<VLCCollectionViewItemSizing> {
        if !layout.collection_view_width.is_finite()
            || !layout.minimum_interitem_spacing.is_finite()
            || !layout.section_inset.left.is_finite()
            || !layout.section_inset.right.is_finite()
            || !layout.section_inset.top.is_finite()
            || !layout.section_inset.bottom.is_finite()
        {
            return Err(VlcError::InvalidArg(
                "collection view layout metrics must be finite".to_string(),
            ));
        }
        if layout.minimum_interitem_spacing < 0.0 || layout.collection_view_width < 0.0 {
            return Err(VlcError::InvalidArg(
                "collection view width and spacing must be non-negative".to_string(),
            ));
        }
        Ok(Self::adjusted_item_sizing(layout, items_aspect_ratio))
    }

    /// Computes item dimensions for a specific `num_items_in_row`
    /// (`+itemSizeForCollectionView:withLayout:withItemsAspectRatio:withNumberOfItemsInRow:`).
    pub fn item_size_for_row_count(
        collection_view_width: CGFloat,
        section_inset: NSEdgeInsets,
        inter_item_spacing: CGFloat,
        items_aspect_ratio: VLCLibraryCollectionViewItemAspectRatio,
        num_items_in_row: NSUInteger,
    ) -> NSSize {
        let safe_count = num_items_in_row.max(1);
        let row_of_items_width = collection_view_width
            - (section_inset.horizontal()
                + (inter_item_spacing * (safe_count - 1) as CGFloat)
                + 1.0);
        let item_width = (row_of_items_width / safe_count as CGFloat).max(1.0);
        let item_height = match items_aspect_ratio {
            VLCLibraryCollectionViewItemAspectRatio::DefaultItem => {
                item_width + Self::MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT
            }
            VLCLibraryCollectionViewItemAspectRatio::VideoItem => {
                (item_width * Self::VIDEO_ITEM_COLLECTION_VIEW_IMAGE_VIEW_ASPECT_RATIO_MULTIPLIER)
                    + Self::MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT
            }
        };
        NSSize::new(item_width, item_height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spacing_tokens_and_derived_constants() {
        assert_eq!(VLCSpacingToken::None.points(), 0.0);
        assert_eq!(VLCSpacingToken::Small.points(), 4.0);
        assert_eq!(VLCSpacingToken::Medium.points(), 8.0);
        assert_eq!(VLCSpacingToken::Large.points(), 16.0);

        assert_eq!(VLCUIUnits::extra_large_spacing(), 24.0);
        assert_eq!(VLCUIUnits::extra_small_spacing(), 2.0);
        assert_eq!(VLCUIUnits::compact_control_padding(), 6.0);
        assert_eq!(VLCUIUnits::dashed_border_dash_length(), 6.0);
        assert_eq!(VLCUIUnits::dashed_border_dash_spacing(), 5.0);
        assert_eq!(
            VLCUIUnits::media_item_collection_view_item_footer_text_height(),
            44.0
        );
        assert_eq!(
            VLCUIUnits::default_media_item_collection_view_item_size(),
            NSSize::new(214.0, 258.0)
        );
        assert_eq!(
            VLCUIUnits::default_video_item_collection_view_item_size(),
            NSSize::new(214.0, 177.75)
        );
        assert_eq!(VLCUIUnits::carousel_view_video_item_view_width(), 320.0);
        assert_eq!(VLCUIUnits::library_home_actions_minimum_height(), 152.0);
        assert_eq!(VLCUIUnits::controls_fade_animation_duration_ticks(), 400_000);
        assert_eq!(
            VLCLibraryCollectionViewItemAdjustmentKey,
            "VLCLibraryCollectionViewItemAdjustmentKey"
        );
    }

    #[test]
    fn scroll_view_insets_and_safe_top_inset() {
        let macos11 = VLCLibraryWindowSafeAreaInput {
            safe_area_top: Some(28.0),
            ..Default::default()
        };
        let top = VLCUIUnits::library_window_content_safe_top_inset(macos11);
        assert_eq!(top, 28.0);

        let content = VLCUIUnits::library_view_scroll_view_content_insets(top);
        assert_eq!(content, NSEdgeInsets::new(36.0, 8.0, 80.0, 8.0));

        let detail_list = VLCUIUnits::library_view_scroll_view_detail_list_content_insets(top);
        assert_eq!(detail_list, NSEdgeInsets::new(20.0, 8.0, 80.0, 8.0));

        let detail_grid = VLCUIUnits::library_view_scroll_view_detail_grid_content_insets(top);
        assert_eq!(detail_grid, NSEdgeInsets::new(44.0, 8.0, 80.0, 8.0));

        let scroller = VLCUIUnits::library_view_scroll_view_scroller_insets(top);
        assert_eq!(scroller, NSEdgeInsets::new(-8.0, -8.0, -80.0, -8.0));

        let legacy_full_size = VLCLibraryWindowSafeAreaInput {
            safe_area_top: None,
            full_size_content_view: true,
            content_view_height: 600.0,
            content_layout_rect_height: 572.0,
        };
        assert_eq!(
            VLCUIUnits::library_window_content_safe_top_inset(legacy_full_size),
            28.0
        );
    }

    #[test]
    fn adjusted_collection_view_item_sizing_default_and_video() {
        // availableWidth = 1000 - 32 = 968
        // maxPossible = floor(968 / 166) = 5
        // minPossible = min(ceil(968 / 216), 5) = 5
        // midPossible = 5
        let layout = VLCCollectionViewLayoutInput {
            collection_view_width: 1000.0,
            section_inset: VLCUIUnits::COLLECTION_VIEW_SECTION_INSETS,
            minimum_interitem_spacing: VLCUIUnits::COLLECTION_VIEW_ITEM_SPACING,
            adjustment: 0,
        };
        let default_sizing = VLCUIUnits::adjusted_item_sizing(
            layout,
            VLCLibraryCollectionViewItemAspectRatio::DefaultItem,
        );
        assert_eq!(default_sizing.row_item_count, 5);
        assert_eq!(default_sizing.unclamped_row_item_count, 5);
        // row_of_items_width = 1000 - (32 + 16*4 + 1) = 903 => 903 / 5 = 180.6
        assert!((default_sizing.item_size.width - 180.6).abs() < 1e-9);
        assert!((default_sizing.item_size.height - (180.6 + 44.0)).abs() < 1e-9);

        let video_size = VLCUIUnits::adjusted_collection_view_item_size(
            layout,
            VLCLibraryCollectionViewItemAspectRatio::VideoItem,
        );
        assert!((video_size.width - 180.6).abs() < 1e-9);
        assert!((video_size.height - (180.6 * 0.625 + 44.0)).abs() < 1e-9);
    }

    #[test]
    fn adjusted_item_sizing_clamps_minimum_row_items_and_rejects_invalid() {
        let layout = VLCCollectionViewLayoutInput {
            collection_view_width: 300.0,
            section_inset: VLCUIUnits::COLLECTION_VIEW_SECTION_INSETS,
            minimum_interitem_spacing: VLCUIUnits::COLLECTION_VIEW_ITEM_SPACING,
            adjustment: -10,
        };
        let sizing = VLCUIUnits::adjusted_item_sizing(
            layout,
            VLCLibraryCollectionViewItemAspectRatio::DefaultItem,
        );
        assert!(sizing.unclamped_row_item_count < 2);
        assert_eq!(sizing.row_item_count, 2);
        assert!(sizing.item_size.width >= 1.0);

        let invalid = VLCCollectionViewLayoutInput {
            collection_view_width: f64::NAN,
            ..layout
        };
        assert!(matches!(
            VLCUIUnits::try_adjusted_item_sizing(
                invalid,
                VLCLibraryCollectionViewItemAspectRatio::DefaultItem
            ),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
