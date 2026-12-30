//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryCollectionViewFlowLayout.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/VLCLibraryCollectionViewFlowLayout.h`
//! - Copyright (C) 2022 VLC authors and VideoLAN (Claudio Cambra)
//! - License: GNU General Public License v2.0 or later (upstream macOS GUI module;
//!   MediaStrike VLC port preserves upstream LGPL-2.1-or-later / GPL-2.0-or-later provenance).

use crate::prelude::*;

/// Number of discrete animation frames used when expanding or collapsing a detail view.
pub const ANIMATION_STEPS: usize = 32;

/// Wrap-around sentinel matching `(NSUInteger)-1` in the Objective-C implementation.
pub const WRAP_AROUND_VALUE: usize = usize::MAX;

/// Collapsed supplementary detail view height/width in points.
pub const DETAIL_VIEW_COLLAPSED_HEIGHT: f64 = 0.0;

/// Standard item spacing (`VLCUIUnits.collectionViewItemSpacing` = `largeSpacing`).
pub const STANDARD_COLLECTION_VIEW_ITEM_SPACING: f64 = 16.0;

/// Standard medium spacing (`VLCUIUnits.mediumSpacing`).
pub const STANDARD_MEDIUM_SPACING: f64 = 8.0;

/// Standard section inset on all four edges (`VLCUIUnits.collectionViewSectionInsets`).
pub const STANDARD_SECTION_INSET: f64 = 16.0;

/// Standard medium supplementary detail view width (`VLCUIUnits.mediumDetailSupplementaryViewCollectionViewWidth`).
pub const MEDIUM_DETAIL_VIEW_WIDTH: f64 = 600.0;

/// Standard medium supplementary detail view height (`VLCUIUnits.mediumDetailSupplementaryViewCollectionViewHeight`).
pub const MEDIUM_DETAIL_VIEW_HEIGHT: f64 = 300.0;

/// Standard large supplementary detail view width (`VLCUIUnits.largeDetailSupplementaryViewCollectionViewWidth`).
pub const LARGE_DETAIL_VIEW_WIDTH: f64 = 800.0;

/// Standard large supplementary detail view height (`VLCUIUnits.largeDetailSupplementaryViewCollectionViewHeight`).
pub const LARGE_DETAIL_VIEW_HEIGHT: f64 = 500.0;

/// Scroll axis corresponding to `NSCollectionViewScrollDirection`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CollectionViewScrollDirection {
    #[default]
    Vertical,
    Horizontal,
}

/// Direction of detail section animation (`VLCDetailViewAnimationType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DetailViewAnimationType {
    Expand,
    Collapse,
}

/// Target expansion axis and size class (`VLCExpandAnimationType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ExpandAnimationType {
    #[default]
    VerticalMedium,
    VerticalLarge,
    HorizontalMedium,
    HorizontalLarge,
}

/// Pure-Rust representation of `NSIndexPath` (`section` + `item`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    /// Creates an index path for `item` in `section`.
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Pure-Rust representation of `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    /// Creates edge insets with explicit values for each edge.
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }

    /// Creates uniform edge insets on all four sides.
    pub const fn uniform(inset: f64) -> Self {
        Self::new(inset, inset, inset, inset)
    }
}

/// Pure-Rust representation of `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LayoutSize {
    pub width: f64,
    pub height: f64,
}

impl LayoutSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Pure-Rust representation of `NSPoint` / `CGPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LayoutPoint {
    pub x: f64,
    pub y: f64,
}

impl LayoutPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Pure-Rust representation of `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LayoutRect {
    pub origin: LayoutPoint,
    pub size: LayoutSize,
}

impl LayoutRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: LayoutPoint::new(x, y),
            size: LayoutSize::new(width, height),
        }
    }

    pub const fn min_x(self) -> f64 {
        self.origin.x
    }

    pub const fn max_x(self) -> f64 {
        self.origin.x + self.size.width
    }

    pub const fn min_y(self) -> f64 {
        self.origin.y
    }

    pub const fn max_y(self) -> f64 {
        self.origin.y + self.size.height
    }
}

/// Pure-Rust counterpart to `VLCLibraryCollectionViewFlowLayout`.
///
/// Manages expandable/collapsible supplementary detail section state, cubic ease-out
/// animation steps, displaced item geometry, and standard spacing/insets for library
/// collection views.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryCollectionViewFlowLayout {
    pub minimum_line_spacing: f64,
    pub minimum_interitem_spacing: f64,
    pub section_inset: EdgeInsets,
    pub scroll_direction: CollectionViewScrollDirection,
    pub section_headers_pin_to_visible_bounds: bool,
    pub section_footers_pin_to_visible_bounds: bool,

    selected_index_path: Option<IndexPath>,
    detail_view_is_animating: bool,
    animation_is_collapse: bool,
    animation_index: usize,
    animation_type: ExpandAnimationType,
    prev_provided_animation_step: f64,
    invalidate_all: bool,
    previous_width: f64,
    layout_invalidation_count: u64,

    medium_height_animation_steps: Vec<f64>,
    large_height_animation_steps: Vec<f64>,
    medium_width_animation_steps: Vec<f64>,
    large_width_animation_steps: Vec<f64>,
}

impl Default for VLCLibraryCollectionViewFlowLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryCollectionViewFlowLayout {
    /// Initializes a new flow layout with precomputed cubic ease-out animation tables
    /// and a reset layout state.
    pub fn new() -> Self {
        let mut layout = Self {
            minimum_line_spacing: 0.0,
            minimum_interitem_spacing: 0.0,
            section_inset: EdgeInsets::default(),
            scroll_direction: CollectionViewScrollDirection::Vertical,
            section_headers_pin_to_visible_bounds: false,
            section_footers_pin_to_visible_bounds: false,
            selected_index_path: None,
            detail_view_is_animating: false,
            animation_is_collapse: false,
            animation_index: 0,
            animation_type: ExpandAnimationType::VerticalMedium,
            prev_provided_animation_step: 0.0,
            invalidate_all: false,
            previous_width: 0.0,
            layout_invalidation_count: 0,
            medium_height_animation_steps: Self::generate_animation_steps(MEDIUM_DETAIL_VIEW_HEIGHT),
            large_height_animation_steps: Self::generate_animation_steps(LARGE_DETAIL_VIEW_HEIGHT),
            medium_width_animation_steps: Self::generate_animation_steps(MEDIUM_DETAIL_VIEW_WIDTH),
            large_width_animation_steps: Self::generate_animation_steps(LARGE_DETAIL_VIEW_WIDTH),
        };
        layout.reset_layout();
        layout
    }

    /// Creates a new layout configured with VLC's standard insets and spacing.
    ///
    /// Mirrors `+[VLCLibraryCollectionViewFlowLayout standardLayout]`.
    pub fn standard_layout() -> Self {
        let mut layout = Self::new();
        layout.minimum_line_spacing = STANDARD_COLLECTION_VIEW_ITEM_SPACING;
        layout.minimum_interitem_spacing = STANDARD_COLLECTION_VIEW_ITEM_SPACING;
        layout.section_inset = EdgeInsets::uniform(STANDARD_SECTION_INSET);
        layout
    }

    /// Item whose supplementary detail is open, or `None` when collapsed.
    ///
    /// Mirrors `@property (nonatomic, readonly, nullable) NSIndexPath *selectedIndexPath`.
    pub const fn selected_index_path(&self) -> Option<IndexPath> {
        self.selected_index_path
    }

    /// Returns whether a detail view expand or collapse animation is currently active.
    pub const fn detail_view_is_animating(&self) -> bool {
        self.detail_view_is_animating
    }

    /// Returns the current animation step index (`0..ANIMATION_STEPS` when settled or stepping).
    pub const fn animation_index(&self) -> usize {
        self.animation_index
    }

    /// Returns the active expansion animation axis and size class.
    pub const fn animation_type(&self) -> ExpandAnimationType {
        self.animation_type
    }

    /// Sets the expansion animation type (for example when selecting medium vs. large detail views).
    pub fn set_animation_type(&mut self, animation_type: ExpandAnimationType) {
        self.animation_type = animation_type;
    }

    /// Returns how many times layout invalidation has been triggered.
    pub const fn layout_invalidation_count(&self) -> u64 {
        self.layout_invalidation_count
    }

    /// Expands the detail section for `index_path`, assuming the new item is on a different row
    /// if a previous item was selected.
    ///
    /// Mirrors `-[VLCLibraryCollectionViewFlowLayout expandDetailSectionAtIndex:]`.
    pub fn expand_detail_section_at_index(&mut self, index_path: IndexPath) {
        self.expand_detail_section_at_index_with_row_check(index_path, false);
    }

    /// Expands the detail section for `index_path`, taking into account whether the newly
    /// selected item shares the same row as the currently selected item.
    pub fn expand_detail_section_at_index_with_row_check(
        &mut self,
        index_path: IndexPath,
        new_item_on_same_row: bool,
    ) {
        if self.selected_index_path == Some(index_path) {
            return;
        }

        let had_selection = self.selected_index_path.is_some();
        self.selected_index_path = Some(index_path);

        if !(had_selection && new_item_on_same_row) {
            self.start_detail_view_animation(DetailViewAnimationType::Expand);
        } else {
            self.animation_is_collapse = false;
        }
    }

    /// Collapses the detail section if `index_path` matches the currently selected item.
    ///
    /// Mirrors `-[VLCLibraryCollectionViewFlowLayout collapseDetailSectionAtIndex:]`.
    pub fn collapse_detail_section_at_index(&mut self, index_path: IndexPath) {
        if self.selected_index_path != Some(index_path) {
            return;
        }

        self.start_detail_view_animation(DetailViewAnimationType::Collapse);
    }

    /// Resets the selected index path and animation state and invalidates the layout.
    ///
    /// Mirrors `-[VLCLibraryCollectionViewFlowLayout resetLayout]`.
    pub fn reset_layout(&mut self) {
        self.selected_index_path = None;
        self.detail_view_is_animating = false;
        self.animation_is_collapse = false;
        self.animation_index = 0;
        self.layout_invalidation_count = self.layout_invalidation_count.saturating_add(1);
    }

    /// Generates cubic ease-out animation steps across `ANIMATION_STEPS` frames for `dimension`.
    pub fn generate_animation_steps(dimension: f64) -> Vec<f64> {
        let mut steps = Vec::with_capacity(ANIMATION_STEPS);
        for i in 0..ANIMATION_STEPS {
            let progress = (i as f64 / ANIMATION_STEPS as f64) - 1.0;
            let eased = dimension * (progress * progress * progress + 1.0) + DETAIL_VIEW_COLLAPSED_HEIGHT;
            steps.push(eased);
        }
        steps
    }

    /// Starts an expand or collapse animation sequence.
    pub fn start_detail_view_animation(&mut self, kind: DetailViewAnimationType) {
        match kind {
            DetailViewAnimationType::Expand => {
                self.animation_is_collapse = false;
                self.animation_index = WRAP_AROUND_VALUE;
            }
            DetailViewAnimationType::Collapse => {
                self.animation_is_collapse = true;
                self.animation_index = ANIMATION_STEPS;
            }
        }
        self.detail_view_is_animating = true;
    }

    /// Advances the detail view animation by one display frame and invalidates the layout.
    ///
    /// Returns `true` if the animation is still active after this step, or `false` once finished.
    pub fn advance_detail_view_animation(&mut self) -> bool {
        let mut animation_finished = false;

        if self.detail_view_is_animating {
            if self.animation_is_collapse {
                self.animation_index = self.animation_index.wrapping_sub(1);
                animation_finished = self.animation_index == WRAP_AROUND_VALUE;
            } else {
                self.animation_index = self.animation_index.wrapping_add(1);
                animation_finished = self.animation_index == ANIMATION_STEPS;
            }
        }

        if !self.detail_view_is_animating || animation_finished {
            self.detail_view_is_animating = false;
            if self.animation_is_collapse {
                self.selected_index_path = None;
                self.animation_index = 0;
            } else {
                self.animation_index = ANIMATION_STEPS - 1;
            }
        }

        self.layout_invalidation_count = self.layout_invalidation_count.saturating_add(1);
        self.detail_view_is_animating
    }

    /// Returns the detail view dimension for the current `animation_index`.
    pub fn current_animation_step(&mut self) -> f64 {
        if self.animation_index >= ANIMATION_STEPS {
            return self.prev_provided_animation_step;
        }

        let step = match self.animation_type {
            ExpandAnimationType::HorizontalMedium => self.medium_width_animation_steps[self.animation_index],
            ExpandAnimationType::HorizontalLarge => self.large_width_animation_steps[self.animation_index],
            ExpandAnimationType::VerticalLarge => self.large_height_animation_steps[self.animation_index],
            ExpandAnimationType::VerticalMedium => self.medium_height_animation_steps[self.animation_index],
        };
        self.prev_provided_animation_step = step;
        step
    }

    /// Returns the final expanded width or height for the active `ExpandAnimationType`.
    pub const fn final_expanded_dimension(&self) -> f64 {
        match self.animation_type {
            ExpandAnimationType::HorizontalMedium => MEDIUM_DETAIL_VIEW_WIDTH,
            ExpandAnimationType::HorizontalLarge => LARGE_DETAIL_VIEW_WIDTH,
            ExpandAnimationType::VerticalLarge => LARGE_DETAIL_VIEW_HEIGHT,
            ExpandAnimationType::VerticalMedium => MEDIUM_DETAIL_VIEW_HEIGHT,
        }
    }

    /// Computes collection view content size adjusted for the expanded detail view.
    pub fn adjusted_content_size(&mut self, mut base_size: LayoutSize) -> LayoutSize {
        if self.selected_index_path.is_none() {
            return base_size;
        }

        let step = self.current_animation_step();
        match self.scroll_direction {
            CollectionViewScrollDirection::Vertical => base_size.height += step,
            CollectionViewScrollDirection::Horizontal => base_size.width += step,
        }
        base_size
    }

    /// Determines whether bounds changes should invalidate the flow layout.
    pub fn should_invalidate_layout_for_bounds_change(
        &mut self,
        new_bounds: LayoutRect,
        super_result: bool,
    ) -> bool {
        let new_width = new_bounds.size.width;
        if (new_width - self.previous_width).abs() > f64::EPSILON {
            self.invalidate_all = true;
            self.previous_width = new_width;
            return true;
        }

        super_result || self.selected_index_path.is_some()
    }

    /// Returns whether a full metric/attribute invalidation is pending and clears the flag.
    pub fn take_invalidate_all(&mut self) -> bool {
        let was_invalid = self.invalidate_all;
        self.invalidate_all = false;
        was_invalid
    }

    /// Computes a displaced frame for an item/supplementary element relative to `selected_item_frame`.
    pub fn displaced_frame(
        &mut self,
        mut attributes_frame: LayoutRect,
        selected_item_frame: Option<LayoutRect>,
    ) -> LayoutRect {
        if self.selected_index_path.is_none() {
            return attributes_frame;
        }

        let Some(selected_frame) = selected_item_frame else {
            return attributes_frame;
        };

        match self.scroll_direction {
            CollectionViewScrollDirection::Vertical
                if attributes_frame.min_y() > selected_frame.max_y() =>
            {
                let offset = self.current_animation_step() + STANDARD_MEDIUM_SPACING;
                attributes_frame.origin.y += offset;
            }
            CollectionViewScrollDirection::Horizontal
                if attributes_frame.min_x() > selected_frame.max_x() =>
            {
                let offset = self.current_animation_step() + STANDARD_MEDIUM_SPACING;
                attributes_frame.origin.y += offset;
                attributes_frame.origin.x += offset;
            }
            _ => {}
        }

        attributes_frame
    }

    /// Computes the supplementary detail view frame when an item is selected.
    pub fn detail_view_frame(
        &mut self,
        collection_view_min_x: f64,
        content_width: f64,
        selected_item_frame: Option<LayoutRect>,
    ) -> LayoutRect {
        let step = self.current_animation_step();
        let selected_frame = selected_item_frame.unwrap_or_default();
        let has_selection = self.selected_index_path.is_some();

        match self.scroll_direction {
            CollectionViewScrollDirection::Vertical => {
                let max_y = if has_selection { selected_frame.max_y() } else { 0.0 };
                LayoutRect::new(
                    collection_view_min_x + self.minimum_interitem_spacing,
                    max_y + STANDARD_MEDIUM_SPACING,
                    content_width - (self.minimum_interitem_spacing * 2.0),
                    step,
                )
            }
            CollectionViewScrollDirection::Horizontal => {
                let min_y = if has_selection { selected_frame.min_y() } else { 0.0 };
                let max_x = if has_selection { selected_frame.max_x() } else { 0.0 };
                let height = if has_selection { selected_frame.size.height } else { 0.0 };
                LayoutRect::new(
                    max_x + self.minimum_interitem_spacing,
                    min_y,
                    step,
                    height,
                )
            }
        }
    }

    /// Convenience bridge converting frame animation cadence to VLC microsecond ticks.
    pub const fn animation_frame_duration_ticks(fps: u32) -> VlcTick {
        if fps == 0 {
            VLC_TICK_INVALID
        } else {
            CLOCK_FREQ / fps as i64
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_layout_uses_vlc_ui_unit_defaults() {
        let layout = VLCLibraryCollectionViewFlowLayout::standard_layout();
        assert_eq!(layout.minimum_line_spacing, 16.0);
        assert_eq!(layout.minimum_interitem_spacing, 16.0);
        assert_eq!(layout.section_inset, EdgeInsets::uniform(16.0));
        assert!(layout.selected_index_path().is_none());
        assert!(!layout.detail_view_is_animating());
    }

    #[test]
    fn expand_and_collapse_animation_lifecycle() {
        let mut layout = VLCLibraryCollectionViewFlowLayout::standard_layout();
        let target = IndexPath::new(0, 3);

        layout.expand_detail_section_at_index(target);
        assert_eq!(layout.selected_index_path(), Some(target));
        assert!(layout.detail_view_is_animating());

        // Step through all 32 frames plus completion tick.
        for _ in 0..ANIMATION_STEPS {
            assert!(layout.advance_detail_view_animation());
        }
        assert!(!layout.advance_detail_view_animation());
        assert_eq!(layout.animation_index(), ANIMATION_STEPS - 1);
        assert_eq!(layout.selected_index_path(), Some(target));
        assert!(layout.current_animation_step() > 299.0);

        // Collapsing a non-selected index is a no-op.
        layout.collapse_detail_section_at_index(IndexPath::new(0, 4));
        assert!(!layout.detail_view_is_animating());

        // Collapsing the selected index clears selection once finished.
        layout.collapse_detail_section_at_index(target);
        assert!(layout.detail_view_is_animating());
        for _ in 0..ANIMATION_STEPS {
            assert!(layout.advance_detail_view_animation());
        }
        assert!(!layout.advance_detail_view_animation());
        assert_eq!(layout.selected_index_path(), None);
        assert_eq!(layout.animation_index(), 0);
    }

    #[test]
    fn displaced_frame_and_reset_behave_faithfully() {
        let mut layout = VLCLibraryCollectionViewFlowLayout::standard_layout();
        let selected = IndexPath::new(0, 1);
        layout.expand_detail_section_at_index(selected);
        for _ in 0..=ANIMATION_STEPS {
            layout.advance_detail_view_animation();
        }

        let selected_rect = LayoutRect::new(16.0, 16.0, 200.0, 200.0);
        let below_rect = LayoutRect::new(16.0, 232.0, 200.0, 200.0);
        let same_row_rect = LayoutRect::new(232.0, 16.0, 200.0, 200.0);

        let moved = layout.displaced_frame(below_rect, Some(selected_rect));
        let unmoved = layout.displaced_frame(same_row_rect, Some(selected_rect));

        assert!(moved.origin.y > below_rect.origin.y + 300.0);
        assert_eq!(unmoved, same_row_rect);

        layout.reset_layout();
        assert_eq!(layout.selected_index_path(), None);
        assert!(!layout.detail_view_is_animating());
        assert_eq!(layout.animation_index(), 0);
    }

    #[test]
    fn bounds_width_change_sets_invalidate_all() {
        let mut layout = VLCLibraryCollectionViewFlowLayout::standard_layout();
        assert!(layout.should_invalidate_layout_for_bounds_change(
            LayoutRect::new(0.0, 0.0, 1024.0, 768.0),
            false,
        ));
        assert!(layout.take_invalidate_all());
        assert!(!layout.take_invalidate_all());
        assert!(!layout.should_invalidate_layout_for_bounds_change(
            LayoutRect::new(0.0, 0.0, 1024.0, 800.0),
            false,
        ));
    }
}
