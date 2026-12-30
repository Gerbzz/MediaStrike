//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryCollectionViewFlowLayout.m`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/library/VLCLibraryCollectionViewFlowLayout.m`
//!   (with declarations from `VLCLibraryCollectionViewFlowLayout.h` and constants from
//!   `VLCUIUnits.{h,m}` and supplementary detail view headers).
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <claudio.cambra@gmail.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (as distributed with `videolan/vlc`).

use std::collections::{BTreeMap, BTreeSet};

#[allow(unused_imports)]
use crate::prelude::*;

/// Number of discrete animation frames for expanding/collapsing the detail view (`kAnimationSteps`).
pub const K_ANIMATION_STEPS: usize = 32;

/// Wrap-around sentinel used by unsigned `animation_index` transitions (`kWrapAroundValue`).
pub const K_WRAP_AROUND_VALUE: usize = usize::MAX;

/// Collapsed height/width of the supplementary detail view (`kDetailViewCollapsedHeight`).
pub const K_DETAIL_VIEW_COLLAPSED_HEIGHT: f64 = 0.0;

/// Standard spacing constants mirrored from `VLCUIUnits`.
pub const LARGE_SPACING: f64 = 16.0;
pub const MEDIUM_SPACING: f64 = 8.0;
pub const COLLECTION_VIEW_ITEM_SPACING: f64 = LARGE_SPACING;
pub const COLLECTION_VIEW_SECTION_INSETS: EdgeInsets = EdgeInsets {
    top: LARGE_SPACING,
    left: LARGE_SPACING,
    bottom: LARGE_SPACING,
    right: LARGE_SPACING,
};

/// Detail supplementary view target dimensions mirrored from `VLCUIUnits`.
pub const MEDIUM_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_WIDTH: f64 = 600.0;
pub const MEDIUM_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_HEIGHT: f64 = 300.0;
pub const LARGE_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_WIDTH: f64 = 800.0;
pub const LARGE_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_HEIGHT: f64 = 500.0;

/// Supplementary element kind for `VLCLibraryCollectionViewMediaItemListSupplementaryDetailView`.
pub const MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewIdentifier";

/// Supplementary element kind for `VLCLibraryCollectionViewMediaItemSupplementaryDetailView`.
pub const MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";

/// Supplementary element kind for `VLCLibraryCollectionViewAudioGroupSupplementaryDetailView`.
pub const AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier";

/// AppKit section header supplementary kind (`NSCollectionElementKindSectionHeader`).
pub const COLLECTION_ELEMENT_KIND_SECTION_HEADER: &str = "NSCollectionElementKindSectionHeader";

/// AppKit section footer supplementary kind (`NSCollectionElementKindSectionFooter`).
pub const COLLECTION_ELEMENT_KIND_SECTION_FOOTER: &str = "NSCollectionElementKindSectionFooter";

/// Direction of detail-view animation (`VLCDetailViewAnimationType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DetailViewAnimationType {
    Expand,
    Collapse,
}

/// Orientation and size variant of the expand animation (`VLCExpandAnimationType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum ExpandAnimationType {
    #[default]
    VerticalMedium = 0,
    VerticalLarge = 1,
    HorizontalMedium = 2,
    HorizontalLarge = 3,
}

/// Scroll axis of the flow layout (`NSCollectionViewScrollDirection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CollectionViewScrollDirection {
    #[default]
    Vertical,
    Horizontal,
}

/// 2D point (`NSPoint` / `CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D axis-aligned rectangle (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const ZERO: Self = Self {
        origin: Point::ZERO,
        size: Size::ZERO,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    pub fn min_x(self) -> f64 {
        self.origin.x
    }

    pub fn max_x(self) -> f64 {
        self.origin.x + self.size.width
    }

    pub fn min_y(self) -> f64 {
        self.origin.y
    }

    pub fn max_y(self) -> f64 {
        self.origin.y + self.size.height
    }

    pub fn intersects(self, other: Self) -> bool {
        self.size.width > 0.0
            && self.size.height > 0.0
            && other.size.width > 0.0
            && other.size.height > 0.0
            && self.min_x() < other.max_x()
            && self.max_x() > other.min_x()
            && self.min_y() < other.max_y()
            && self.max_y() > other.min_y()
    }
}

/// Edge insets (`NSEdgeInsets`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    pub const ZERO: Self = Self {
        top: 0.0,
        left: 0.0,
        bottom: 0.0,
        right: 0.0,
    };

    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }
}

/// Collection view item index path (`NSIndexPath` with section + item).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Element category for layout attributes (`NSCollectionElementCategory`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub enum ElementCategory {
    #[default]
    Item,
    SupplementaryView,
    DecorationView,
}

/// Layout attributes for a single item or supplementary element (`NSCollectionViewLayoutAttributes`).
#[derive(Debug, Clone, PartialEq)]
pub struct CollectionViewLayoutAttributes {
    pub index_path: IndexPath,
    pub frame: Rect,
    pub represented_element_category: ElementCategory,
    pub represented_element_kind: Option<String>,
}

impl CollectionViewLayoutAttributes {
    pub fn for_item(index_path: IndexPath, frame: Rect) -> Self {
        Self {
            index_path,
            frame,
            represented_element_category: ElementCategory::Item,
            represented_element_kind: None,
        }
    }

    pub fn for_supplementary_view(
        element_kind: impl Into<String>,
        index_path: IndexPath,
        frame: Rect,
    ) -> Self {
        Self {
            index_path,
            frame,
            represented_element_category: ElementCategory::SupplementaryView,
            represented_element_kind: Some(element_kind.into()),
        }
    }
}

/// Flow-layout invalidation context (`NSCollectionViewFlowLayoutInvalidationContext`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FlowLayoutInvalidationContext {
    pub invalidate_flow_layout_attributes: bool,
    pub invalidate_flow_layout_delegate_metrics: bool,
    pub invalidate_everything: bool,
}

/// Generation-scoped token emitted by `init_display_link` to match `CVDisplayLinkSetOutputHandler`
/// stale-callback guarding (`_displayLinkGeneration` + `expectedDisplayLink`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DisplayLinkToken {
    pub generation: usize,
}

/// Base flow layout and collection view geometry provider (mirrors `[super ...]` calls and
/// read-only `NSCollectionView` geometry queries).
pub trait BaseFlowLayout {
    fn collection_view_content_size(&self) -> Size;
    fn collection_view_frame(&self) -> Rect;
    fn layout_attributes_for_item_at_index_path(
        &self,
        index_path: IndexPath,
    ) -> Option<CollectionViewLayoutAttributes>;
    fn layout_attributes_for_elements_in_rect(
        &self,
        rect: Rect,
    ) -> Vec<CollectionViewLayoutAttributes>;
    fn layout_attributes_for_supplementary_view_of_kind(
        &self,
        element_kind: &str,
        index_path: IndexPath,
    ) -> Option<CollectionViewLayoutAttributes>;
    fn index_paths_for_visible_supplementary_elements_of_kind(
        &self,
        element_kind: &str,
    ) -> BTreeSet<IndexPath>;
}

/// Mutable collection view host callbacks needed by `expand_detail_section_at_index`.
pub trait CollectionViewContext: BaseFlowLayout {
    fn item_frame_at_index_path(&self, index_path: IndexPath) -> Option<Rect>;
    fn supplementary_detail_view_kind(&self) -> Option<&str>;
    fn scroll_rect_to_visible(&mut self, rect: Rect);
    fn update_visible_supplementary_detail_views(
        &mut self,
        element_kind: &str,
        selected_item_index_path: IndexPath,
    );
}

/// Pure-Rust collection view host implementing `BaseFlowLayout` and `CollectionViewContext`
/// for grid layouts and deterministic testing.
#[derive(Debug, Clone)]
pub struct GridCollectionViewHost {
    pub collection_view_frame: Rect,
    pub item_size: Size,
    pub item_count: usize,
    pub minimum_line_spacing: f64,
    pub minimum_interitem_spacing: f64,
    pub section_inset: EdgeInsets,
    pub scroll_direction: CollectionViewScrollDirection,
    pub supplementary_detail_kind: Option<String>,
    pub visible_supplementary_elements: BTreeMap<String, BTreeSet<IndexPath>>,
    pub header_attributes: Vec<CollectionViewLayoutAttributes>,
    pub footer_attributes: Vec<CollectionViewLayoutAttributes>,
    pub scrolled_rects: Vec<Rect>,
    pub supplementary_updates: Vec<(String, IndexPath, IndexPath)>,
}

impl Default for GridCollectionViewHost {
    fn default() -> Self {
        Self {
            collection_view_frame: Rect::new(0.0, 0.0, 800.0, 600.0),
            item_size: Size::new(200.0, 220.0),
            item_count: 0,
            minimum_line_spacing: COLLECTION_VIEW_ITEM_SPACING,
            minimum_interitem_spacing: COLLECTION_VIEW_ITEM_SPACING,
            section_inset: COLLECTION_VIEW_SECTION_INSETS,
            scroll_direction: CollectionViewScrollDirection::Vertical,
            supplementary_detail_kind: Some(
                MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND.to_string(),
            ),
            visible_supplementary_elements: BTreeMap::new(),
            header_attributes: Vec::new(),
            footer_attributes: Vec::new(),
            scrolled_rects: Vec::new(),
            supplementary_updates: Vec::new(),
        }
    }
}

impl GridCollectionViewHost {
    fn items_per_row_or_col(&self) -> usize {
        match self.scroll_direction {
            CollectionViewScrollDirection::Vertical => {
                let usable = (self.collection_view_frame.size.width
                    - self.section_inset.left
                    - self.section_inset.right)
                    .max(0.0);
                let pitch = self.item_size.width + self.minimum_interitem_spacing;
                if self.item_size.width <= 0.0 {
                    return 1;
                }
                let count = ((usable + self.minimum_interitem_spacing) / pitch).floor();
                (count as usize).max(1)
            }
            CollectionViewScrollDirection::Horizontal => {
                let usable = (self.collection_view_frame.size.height
                    - self.section_inset.top
                    - self.section_inset.bottom)
                    .max(0.0);
                let pitch = self.item_size.height + self.minimum_interitem_spacing;
                if self.item_size.height <= 0.0 {
                    return 1;
                }
                let count = ((usable + self.minimum_interitem_spacing) / pitch).floor();
                (count as usize).max(1)
            }
        }
    }

    fn compute_item_frame(&self, item: usize) -> Option<Rect> {
        if item >= self.item_count {
            return None;
        }
        let per_line = self.items_per_row_or_col();
        let line = item / per_line;
        let pos_in_line = item % per_line;

        match self.scroll_direction {
            CollectionViewScrollDirection::Vertical => {
                let x = self.section_inset.left
                    + (pos_in_line as f64)
                        * (self.item_size.width + self.minimum_interitem_spacing);
                let y = self.section_inset.top
                    + (line as f64) * (self.item_size.height + self.minimum_line_spacing);
                Some(Rect::new(x, y, self.item_size.width, self.item_size.height))
            }
            CollectionViewScrollDirection::Horizontal => {
                let x = self.section_inset.left
                    + (line as f64) * (self.item_size.width + self.minimum_line_spacing);
                let y = self.section_inset.top
                    + (pos_in_line as f64)
                        * (self.item_size.height + self.minimum_interitem_spacing);
                Some(Rect::new(x, y, self.item_size.width, self.item_size.height))
            }
        }
    }
}

impl BaseFlowLayout for GridCollectionViewHost {
    fn collection_view_content_size(&self) -> Size {
        if self.item_count == 0 {
            return Size::new(
                self.collection_view_frame.size.width,
                self.section_inset.top + self.section_inset.bottom,
            );
        }
        let per_line = self.items_per_row_or_col();
        let lines = self.item_count.div_ceil(per_line);

        match self.scroll_direction {
            CollectionViewScrollDirection::Vertical => {
                let height = self.section_inset.top
                    + self.section_inset.bottom
                    + (lines as f64) * self.item_size.height
                    + ((lines.saturating_sub(1)) as f64) * self.minimum_line_spacing;
                Size::new(self.collection_view_frame.size.width, height)
            }
            CollectionViewScrollDirection::Horizontal => {
                let width = self.section_inset.left
                    + self.section_inset.right
                    + (lines as f64) * self.item_size.width
                    + ((lines.saturating_sub(1)) as f64) * self.minimum_line_spacing;
                Size::new(width, self.collection_view_frame.size.height)
            }
        }
    }

    fn collection_view_frame(&self) -> Rect {
        self.collection_view_frame
    }

    fn layout_attributes_for_item_at_index_path(
        &self,
        index_path: IndexPath,
    ) -> Option<CollectionViewLayoutAttributes> {
        if index_path.section != 0 {
            return None;
        }
        self.compute_item_frame(index_path.item)
            .map(|frame| CollectionViewLayoutAttributes::for_item(index_path, frame))
    }

    fn layout_attributes_for_elements_in_rect(
        &self,
        rect: Rect,
    ) -> Vec<CollectionViewLayoutAttributes> {
        let mut result = Vec::new();
        for header in &self.header_attributes {
            if header.frame.intersects(rect) {
                result.push(header.clone());
            }
        }
        for idx in 0..self.item_count {
            if let Some(frame) = self.compute_item_frame(idx) {
                if frame.intersects(rect) {
                    result.push(CollectionViewLayoutAttributes::for_item(
                        IndexPath::new(0, idx),
                        frame,
                    ));
                }
            }
        }
        for footer in &self.footer_attributes {
            if footer.frame.intersects(rect) {
                result.push(footer.clone());
            }
        }
        result
    }

    fn layout_attributes_for_supplementary_view_of_kind(
        &self,
        element_kind: &str,
        index_path: IndexPath,
    ) -> Option<CollectionViewLayoutAttributes> {
        self.header_attributes
            .iter()
            .chain(self.footer_attributes.iter())
            .find(|attr| {
                attr.represented_element_kind.as_deref() == Some(element_kind)
                    && attr.index_path == index_path
            })
            .cloned()
    }

    fn index_paths_for_visible_supplementary_elements_of_kind(
        &self,
        element_kind: &str,
    ) -> BTreeSet<IndexPath> {
        self.visible_supplementary_elements
            .get(element_kind)
            .cloned()
            .unwrap_or_default()
    }
}

impl CollectionViewContext for GridCollectionViewHost {
    fn item_frame_at_index_path(&self, index_path: IndexPath) -> Option<Rect> {
        self.layout_attributes_for_item_at_index_path(index_path)
            .map(|a| a.frame)
    }

    fn supplementary_detail_view_kind(&self) -> Option<&str> {
        self.supplementary_detail_kind.as_deref()
    }

    fn scroll_rect_to_visible(&mut self, rect: Rect) {
        self.scrolled_rects.push(rect);
    }

    fn update_visible_supplementary_detail_views(
        &mut self,
        element_kind: &str,
        selected_item_index_path: IndexPath,
    ) {
        if let Some(paths) = self.visible_supplementary_elements.get(element_kind) {
            for &supp_path in paths {
                self.supplementary_updates.push((
                    element_kind.to_string(),
                    supp_path,
                    selected_item_index_path,
                ));
            }
        }
    }
}

/// Flow layout supporting an inline expandable/collapsible supplementary detail drawer
/// with cubic ease-out CVDisplayLink-driven step animation (`VLCLibraryCollectionViewFlowLayout`).
#[derive(Debug, Clone)]
pub struct VLCLibraryCollectionViewFlowLayout {
    // Public flow-layout properties (NSCollectionViewFlowLayout equivalents)
    pub minimum_line_spacing: f64,
    pub minimum_interitem_spacing: f64,
    pub section_inset: EdgeInsets,
    pub scroll_direction: CollectionViewScrollDirection,
    pub section_headers_pin_to_visible_bounds: bool,
    pub section_footers_pin_to_visible_bounds: bool,

    // Precomputed cubic ease-out animation tables
    medium_height_animation_steps: Vec<f64>,
    large_height_animation_steps: Vec<f64>,
    medium_width_animation_steps: Vec<f64>,
    large_width_animation_steps: Vec<f64>,

    // Internal animation & invalidation state
    animation_type: ExpandAnimationType,
    prev_provided_animation_step: f64,
    invalidate_all: bool,
    previous_width: f64,
    display_link_active: bool,
    display_link_generation: usize,
    simulate_display_link_create_failure: bool,

    // Public/read-accessible layout state
    detail_view_is_animating: bool,
    animation_is_collapse: bool,
    animation_index: usize,
    selected_index_path: Option<IndexPath>,
    invalidation_count: usize,
    last_invalidation_context: Option<FlowLayoutInvalidationContext>,
}

impl Default for VLCLibraryCollectionViewFlowLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryCollectionViewFlowLayout {
    /// Creates a new layout with standard VLC library insets and spacing (`+standardLayout`).
    pub fn standard_layout() -> Self {
        let mut layout = Self::new();
        layout.minimum_line_spacing = COLLECTION_VIEW_ITEM_SPACING;
        layout.minimum_interitem_spacing = COLLECTION_VIEW_ITEM_SPACING;
        layout.section_inset = COLLECTION_VIEW_SECTION_INSETS;
        layout
    }

    /// Initializes the flow layout, precomputing the 32-step cubic ease-out curves and
    /// resetting layout state (`-init`).
    pub fn new() -> Self {
        let medium_height_animation_steps = Self::generate_animation_steps_for_expanded_view_dimension(
            MEDIUM_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_HEIGHT,
        );
        let large_height_animation_steps = Self::generate_animation_steps_for_expanded_view_dimension(
            LARGE_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_HEIGHT,
        );
        let medium_width_animation_steps = Self::generate_animation_steps_for_expanded_view_dimension(
            MEDIUM_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_WIDTH,
        );
        let large_width_animation_steps = Self::generate_animation_steps_for_expanded_view_dimension(
            LARGE_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_WIDTH,
        );

        let mut layout = Self {
            minimum_line_spacing: 10.0,
            minimum_interitem_spacing: 10.0,
            section_inset: EdgeInsets::ZERO,
            scroll_direction: CollectionViewScrollDirection::Vertical,
            section_headers_pin_to_visible_bounds: false,
            section_footers_pin_to_visible_bounds: false,
            medium_height_animation_steps,
            large_height_animation_steps,
            medium_width_animation_steps,
            large_width_animation_steps,
            animation_type: ExpandAnimationType::VerticalMedium,
            prev_provided_animation_step: 0.0,
            invalidate_all: false,
            previous_width: 0.0,
            display_link_active: false,
            display_link_generation: 0,
            simulate_display_link_create_failure: false,
            detail_view_is_animating: false,
            animation_is_collapse: false,
            animation_index: 0,
            selected_index_path: None,
            invalidation_count: 0,
            last_invalidation_context: None,
        };
        layout.reset_layout();
        layout
    }

    /// Item whose supplementary detail drawer is open, or `None` when collapsed.
    pub fn selected_index_path(&self) -> Option<IndexPath> {
        self.selected_index_path
    }

    /// Whether a detail expand/collapse animation is currently running.
    pub fn detail_view_is_animating(&self) -> bool {
        self.detail_view_is_animating
    }

    /// Whether the active or most recent animation is a collapse.
    pub fn animation_is_collapse(&self) -> bool {
        self.animation_is_collapse
    }

    /// Current animation frame index (`0..K_ANIMATION_STEPS`, `K_ANIMATION_STEPS`, or `K_WRAP_AROUND_VALUE`).
    pub fn animation_index(&self) -> usize {
        self.animation_index
    }

    /// Current active expand animation variant.
    pub fn animation_type(&self) -> ExpandAnimationType {
        self.animation_type
    }

    /// Whether the simulated `CVDisplayLinkRef` is currently active.
    pub fn is_display_link_active(&self) -> bool {
        self.display_link_active
    }

    /// Current display link generation counter.
    pub fn display_link_generation(&self) -> usize {
        self.display_link_generation
    }

    /// Total number of `invalidate_layout` invocations observed.
    pub fn invalidation_count(&self) -> usize {
        self.invalidation_count
    }

    /// Most recent invalidation context passed to `invalidate_layout_with_context`.
    pub fn last_invalidation_context(&self) -> Option<FlowLayoutInvalidationContext> {
        self.last_invalidation_context
    }

    /// Configures whether `init_display_link` simulates a `CVDisplayLinkCreateWithActiveCGDisplays`
    /// failure (for deterministic error-path verification).
    pub fn set_simulate_display_link_create_failure(&mut self, fail: bool) {
        self.simulate_display_link_create_failure = fail;
    }

    /// Generates `K_ANIMATION_STEPS` cubic ease-out steps for a target expanded dimension
    /// (`-generateAnimationStepsForExpandedViewDimension:`).
    pub fn generate_animation_steps_for_expanded_view_dimension(dimension: f64) -> Vec<f64> {
        let mut steps = Vec::with_capacity(K_ANIMATION_STEPS);
        for i in 0..K_ANIMATION_STEPS {
            let mut progress = (i as f64) / (K_ANIMATION_STEPS as f64);
            progress -= 1.0;
            let value =
                dimension * (progress * progress * progress + 1.0) + K_DETAIL_VIEW_COLLAPSED_HEIGHT;
            steps.push(value);
        }
        steps
    }

    /// Returns the detail view dimension at the current animation step (`-currentAnimationStep`).
    pub fn current_animation_step(&mut self) -> f64 {
        if self.animation_index >= K_ANIMATION_STEPS {
            return self.prev_provided_animation_step;
        }

        self.prev_provided_animation_step = match self.animation_type {
            ExpandAnimationType::HorizontalMedium => {
                self.medium_width_animation_steps[self.animation_index]
            }
            ExpandAnimationType::HorizontalLarge => {
                self.large_width_animation_steps[self.animation_index]
            }
            ExpandAnimationType::VerticalLarge => {
                self.large_height_animation_steps[self.animation_index]
            }
            ExpandAnimationType::VerticalMedium => {
                self.medium_height_animation_steps[self.animation_index]
            }
        };

        self.prev_provided_animation_step
    }

    /// Target expanded size along the expansion axis (`-finalExpandedHeight`).
    pub fn final_expanded_height(&self) -> f64 {
        match self.animation_type {
            ExpandAnimationType::HorizontalMedium => {
                MEDIUM_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_WIDTH
            }
            ExpandAnimationType::HorizontalLarge => {
                LARGE_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_WIDTH
            }
            ExpandAnimationType::VerticalLarge => {
                LARGE_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_HEIGHT
            }
            ExpandAnimationType::VerticalMedium => {
                MEDIUM_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_HEIGHT
            }
        }
    }

    /// Expands the supplementary detail section below/beside `index_path`
    /// (`-expandDetailSectionAtIndex:`).
    ///
    /// Returns `Some(DisplayLinkToken)` when a new expand animation is started and a display link
    /// becomes active, or `None` when no animation was started (already selected, same-row switch,
    /// or display link creation failure).
    pub fn expand_detail_section_at_index(
        &mut self,
        index_path: IndexPath,
        context: &mut dyn CollectionViewContext,
    ) -> Option<DisplayLinkToken> {
        if self.selected_index_path == Some(index_path) {
            return None;
        }

        let new_item_on_same_row = if let Some(old_index_path) = self.selected_index_path {
            let old_y = context
                .item_frame_at_index_path(old_index_path)
                .map(|r| r.origin.y)
                .unwrap_or(0.0);
            let new_y = context
                .item_frame_at_index_path(index_path)
                .map(|r| r.origin.y)
                .unwrap_or(0.0);
            old_y == new_y
        } else {
            false
        };

        self.selected_index_path = Some(index_path);

        if !new_item_on_same_row {
            let token = self.animate_detail_view(DetailViewAnimationType::Expand);

            if let Some(attrs) = self.layout_attributes_for_item_at_index_path(index_path, context) {
                let mut frame = attrs.frame;
                frame.size.height += self.final_expanded_height() + LARGE_SPACING;
                context.scroll_rect_to_visible(frame);
            }

            token
        } else {
            self.animation_is_collapse = false;
            if let Some(kind) = context
                .supplementary_detail_view_kind()
                .filter(|k| !k.is_empty())
                .map(str::to_owned)
            {
                context.update_visible_supplementary_detail_views(&kind, index_path);
            }
            None
        }
    }

    /// Collapses the currently expanded detail section if it belongs to `index_path`
    /// (`-collapseDetailSectionAtIndex:`).
    pub fn collapse_detail_section_at_index(
        &mut self,
        index_path: IndexPath,
    ) -> Option<DisplayLinkToken> {
        if self.selected_index_path != Some(index_path) {
            return None;
        }

        self.animate_detail_view(DetailViewAnimationType::Collapse)
    }

    /// Stops any active display link, clears selection and animation state, and invalidates layout
    /// (`-resetLayout`).
    pub fn reset_layout(&mut self) {
        self.release_display_link();

        self.selected_index_path = None;
        self.detail_view_is_animating = false;
        self.animation_index = 0;

        self.invalidate_layout();
    }

    /// Marks the layout as invalidated (counterpart of `[self invalidateLayout]`).
    pub fn invalidate_layout(&mut self) {
        self.invalidation_count = self.invalidation_count.saturating_add(1);
    }

    /// Computes total collection view content size including active detail drawer expansion
    /// (`-collectionViewContentSize`).
    pub fn collection_view_content_size(&mut self, base: &dyn BaseFlowLayout) -> Size {
        let mut content_size = base.collection_view_content_size();

        if self.selected_index_path.is_none() {
            return content_size;
        }

        match self.scroll_direction {
            CollectionViewScrollDirection::Vertical => {
                content_size.height += self.current_animation_step();
            }
            CollectionViewScrollDirection::Horizontal => {
                content_size.width += self.current_animation_step();
            }
        }

        content_size
    }

    /// Determines whether bounds changes should invalidate the layout, tracking width changes
    /// (`-shouldInvalidateLayoutForBoundsChange:`).
    pub fn should_invalidate_layout_for_bounds_change(
        &mut self,
        new_bounds: Rect,
        super_result: bool,
    ) -> bool {
        let new_width = new_bounds.size.width;

        if new_width != self.previous_width {
            self.invalidate_all = true;
            self.previous_width = new_width;
            return true;
        }

        super_result || self.selected_index_path.is_some()
    }

    /// Populates flow-layout invalidation flags when a width change occurred
    /// (`-invalidateLayoutWithContext:`).
    pub fn invalidate_layout_with_context(&mut self, context: &mut FlowLayoutInvalidationContext) {
        if self.invalidate_all {
            context.invalidate_flow_layout_attributes = true;
            context.invalidate_flow_layout_delegate_metrics = true;
            self.invalidate_all = false;
        }

        self.last_invalidation_context = Some(*context);
        self.invalidate_layout();
    }

    /// Returns layout attributes for a single item, displacing it when needed
    /// (`-layoutAttributesForItemAtIndexPath:`).
    pub fn layout_attributes_for_item_at_index_path(
        &mut self,
        index_path: IndexPath,
        base: &dyn BaseFlowLayout,
    ) -> Option<CollectionViewLayoutAttributes> {
        if self.selected_index_path.is_none() || self.selected_index_path == Some(index_path) {
            return base.layout_attributes_for_item_at_index_path(index_path);
        }

        let mut attributes = base.layout_attributes_for_item_at_index_path(index_path)?;
        attributes.frame = self.frame_for_displaced_attributes(Some(&attributes), base);
        Some(attributes)
    }

    /// Returns displaced layout attributes for all elements in `rect` plus the active
    /// supplementary detail view when selected (`-layoutAttributesForElementsInRect:`).
    pub fn layout_attributes_for_elements_in_rect(
        &mut self,
        rect: Rect,
        base: &dyn BaseFlowLayout,
        supplementary_detail_view_kind: Option<&str>,
    ) -> Vec<CollectionViewLayoutAttributes> {
        if self.selected_index_path.is_none() {
            return base.layout_attributes_for_elements_in_rect(rect);
        }

        let mut layout_attributes_array = base.layout_attributes_for_elements_in_rect(rect);
        for attributes in &mut layout_attributes_array {
            let element_kind = attributes.represented_element_kind.as_deref();
            if (element_kind == Some(COLLECTION_ELEMENT_KIND_SECTION_HEADER)
                && self.section_headers_pin_to_visible_bounds)
                || (element_kind == Some(COLLECTION_ELEMENT_KIND_SECTION_FOOTER)
                    && self.section_footers_pin_to_visible_bounds)
            {
                continue;
            }

            attributes.frame = self.frame_for_displaced_attributes(Some(attributes), base);
        }

        if let Some(selected_index_path) = self.selected_index_path {
            if let Some(kind) = supplementary_detail_view_kind.filter(|k| !k.is_empty()) {
                if let Some(detail_attrs) = self.layout_attributes_for_supplementary_view_of_kind(
                    kind,
                    selected_index_path,
                    base,
                ) {
                    layout_attributes_array.push(detail_attrs);
                }
            }
        }

        layout_attributes_array
    }

    /// Computes layout attributes for a supplementary view, constructing the expandable detail
    /// drawer frame for library detail kinds (`-layoutAttributesForSupplementaryViewOfKind:atIndexPath:`).
    pub fn layout_attributes_for_supplementary_view_of_kind(
        &mut self,
        element_kind: &str,
        index_path: IndexPath,
        base: &dyn BaseFlowLayout,
    ) -> Option<CollectionViewLayoutAttributes> {
        let mut is_library_supplementary_view = false;

        if element_kind == MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND
            || element_kind == MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
        {
            is_library_supplementary_view = true;
            self.animation_type = match self.scroll_direction {
                CollectionViewScrollDirection::Vertical => ExpandAnimationType::VerticalMedium,
                CollectionViewScrollDirection::Horizontal => ExpandAnimationType::HorizontalMedium,
            };
        } else if element_kind == AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND {
            is_library_supplementary_view = true;
            self.animation_type = match self.scroll_direction {
                CollectionViewScrollDirection::Vertical => ExpandAnimationType::VerticalLarge,
                CollectionViewScrollDirection::Horizontal => ExpandAnimationType::HorizontalLarge,
            };
        }

        if is_library_supplementary_view {
            let selected_item_frame = match self.selected_index_path {
                Some(selected) => self
                    .layout_attributes_for_item_at_index_path(selected, base)
                    .map(|a| a.frame)
                    .unwrap_or(Rect::ZERO),
                None => Rect::ZERO,
            };

            let frame = match self.scroll_direction {
                CollectionViewScrollDirection::Vertical => {
                    let selected_item_frame_max_y = if self.selected_index_path.is_none() {
                        0.0
                    } else {
                        selected_item_frame.max_y()
                    };
                    let collection_min_x = base.collection_view_frame().min_x();
                    let content_width = self.collection_view_content_size(base).width;
                    let step = self.current_animation_step();

                    Rect::new(
                        collection_min_x + self.minimum_interitem_spacing,
                        selected_item_frame_max_y + MEDIUM_SPACING,
                        content_width - (self.minimum_interitem_spacing * 2.0),
                        step,
                    )
                }
                CollectionViewScrollDirection::Horizontal => {
                    let (selected_item_frame_min_y, selected_item_frame_max_x, selected_height) =
                        if self.selected_index_path.is_none() {
                            (0.0, 0.0, 0.0)
                        } else {
                            (
                                selected_item_frame.min_y(),
                                selected_item_frame.max_x(),
                                selected_item_frame.size.height,
                            )
                        };
                    let step = self.current_animation_step();

                    Rect::new(
                        selected_item_frame_max_x + self.minimum_interitem_spacing,
                        selected_item_frame_min_y,
                        step,
                        selected_height,
                    )
                }
            };

            return Some(CollectionViewLayoutAttributes::for_supplementary_view(
                element_kind,
                index_path,
                frame,
            ));
        }

        let mut attributes =
            base.layout_attributes_for_supplementary_view_of_kind(element_kind, index_path)?;
        attributes.frame = self.frame_for_displaced_attributes(Some(&attributes), base);
        Some(attributes)
    }

    /// Returns index paths to delete for a supplementary view kind
    /// (`-indexPathsToDeleteForSupplementaryViewOfKind:`).
    pub fn index_paths_to_delete_for_supplementary_view_of_kind(
        &self,
        element_kind: &str,
        base: &dyn BaseFlowLayout,
    ) -> BTreeSet<IndexPath> {
        if element_kind == MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND
            || element_kind == MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
            || element_kind == AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND
        {
            return base.index_paths_for_visible_supplementary_elements_of_kind(element_kind);
        }
        BTreeSet::new()
    }

    /// Calculates displaced frame for items/supplementary views positioned after the selected item
    /// (`-frameForDisplacedAttributes:`).
    pub fn frame_for_displaced_attributes(
        &mut self,
        in_attributes: Option<&CollectionViewLayoutAttributes>,
        base: &dyn BaseFlowLayout,
    ) -> Rect {
        let Some(attrs) = in_attributes else {
            return Rect::ZERO;
        };

        let mut attributes_frame = attrs.frame;

        if let Some(selected_index_path) = self.selected_index_path {
            let Some(selected_item_attrs) =
                self.layout_attributes_for_item_at_index_path(selected_index_path, base)
            else {
                return attributes_frame;
            };

            let selected_item_frame = selected_item_attrs.frame;

            if self.scroll_direction == CollectionViewScrollDirection::Vertical
                && attributes_frame.min_y() > selected_item_frame.max_y()
            {
                attributes_frame.origin.y += self.current_animation_step() + MEDIUM_SPACING;
            } else if self.scroll_direction == CollectionViewScrollDirection::Horizontal
                && attributes_frame.min_x() > selected_item_frame.max_x()
            {
                attributes_frame.origin.y += self.current_animation_step() + MEDIUM_SPACING;
                attributes_frame.origin.x += self.current_animation_step() + MEDIUM_SPACING;
            }
        }

        attributes_frame
    }

    /// Starts expand or collapse animation (`-animateDetailViewWithAnimation:`).
    pub fn animate_detail_view(
        &mut self,
        animation_type: DetailViewAnimationType,
    ) -> Option<DisplayLinkToken> {
        match animation_type {
            DetailViewAnimationType::Expand => {
                self.animation_is_collapse = false;
                self.animation_index = K_WRAP_AROUND_VALUE;
            }
            DetailViewAnimationType::Collapse => {
                self.animation_is_collapse = true;
                self.animation_index = K_ANIMATION_STEPS;
            }
        }

        self.detail_view_is_animating = true;

        if !self.display_link_active {
            self.init_display_link()
        } else {
            Some(DisplayLinkToken {
                generation: self.display_link_generation,
            })
        }
    }

    /// Initializes the display link (`-initDisplayLink`).
    fn init_display_link(&mut self) -> Option<DisplayLinkToken> {
        if self.simulate_display_link_create_failure {
            self.detail_view_is_animating = false;
            return None;
        }

        self.display_link_active = true;
        self.display_link_generation = self.display_link_generation.wrapping_add(1);
        Some(DisplayLinkToken {
            generation: self.display_link_generation,
        })
    }

    /// Delivers a display-link tick if `token` still matches the active generation
    /// (mirrors the main-queue dispatch guard inside `-initDisplayLink`).
    pub fn dispatch_display_link_tick(&mut self, token: DisplayLinkToken) -> bool {
        if !self.display_link_active || self.display_link_generation != token.generation {
            return false;
        }
        self.advance_detail_view_animation();
        true
    }

    /// Advances the expand/collapse animation by one frame (`-advanceDetailViewAnimation`).
    pub fn advance_detail_view_animation(&mut self) {
        let mut animation_finished = false;

        if self.detail_view_is_animating {
            if self.animation_is_collapse {
                self.animation_index = self.animation_index.wrapping_sub(1);
                animation_finished = self.animation_index == K_WRAP_AROUND_VALUE;
            } else {
                self.animation_index = self.animation_index.wrapping_add(1);
                animation_finished = self.animation_index == K_ANIMATION_STEPS;
            }
        }

        if !self.detail_view_is_animating || animation_finished {
            self.detail_view_is_animating = false;
            self.release_display_link();

            if self.animation_is_collapse {
                self.selected_index_path = None;
                self.animation_index = 0;
            } else {
                self.animation_index = K_ANIMATION_STEPS - 1;
            }
        }

        self.invalidate_layout();
    }

    /// Stops and releases the active display link, bumping generation (`-releaseDisplayLink`).
    pub fn release_display_link(&mut self) {
        if !self.display_link_active {
            return;
        }

        self.display_link_active = false;
        self.display_link_generation = self.display_link_generation.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_host(item_count: usize, scroll_direction: CollectionViewScrollDirection) -> GridCollectionViewHost {
        GridCollectionViewHost {
            collection_view_frame: Rect::new(0.0, 0.0, 680.0, 600.0),
            item_size: Size::new(200.0, 200.0),
            item_count,
            minimum_line_spacing: COLLECTION_VIEW_ITEM_SPACING,
            minimum_interitem_spacing: COLLECTION_VIEW_ITEM_SPACING,
            section_inset: COLLECTION_VIEW_SECTION_INSETS,
            scroll_direction,
            supplementary_detail_kind: Some(
                MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND.to_string(),
            ),
            ..GridCollectionViewHost::default()
        }
    }

    #[test]
    fn test_standard_layout_and_cubic_ease_out_steps() {
        let mut layout = VLCLibraryCollectionViewFlowLayout::standard_layout();
        assert_eq!(layout.minimum_line_spacing, COLLECTION_VIEW_ITEM_SPACING);
        assert_eq!(layout.minimum_interitem_spacing, COLLECTION_VIEW_ITEM_SPACING);
        assert_eq!(layout.section_inset, COLLECTION_VIEW_SECTION_INSETS);
        assert_eq!(layout.selected_index_path(), None);
        assert!(!layout.detail_view_is_animating());

        let steps = VLCLibraryCollectionViewFlowLayout::generate_animation_steps_for_expanded_view_dimension(
            MEDIUM_DETAIL_SUPPLEMENTARY_VIEW_COLLECTION_VIEW_HEIGHT,
        );
        assert_eq!(steps.len(), K_ANIMATION_STEPS);
        assert!((steps[0] - 0.0).abs() < 1e-9);
        assert!(steps[1] > steps[0]);
        assert!(steps[K_ANIMATION_STEPS - 1] > 299.9);
        assert!(steps[K_ANIMATION_STEPS - 1] < 300.0);
        assert_eq!(layout.final_expanded_height(), 300.0);
        assert_eq!(layout.current_animation_step(), 0.0);
    }

    #[test]
    fn test_expand_and_collapse_animation_state_machine() {
        let mut host = make_host(6, CollectionViewScrollDirection::Vertical);
        let mut layout = VLCLibraryCollectionViewFlowLayout::standard_layout();
        let target = IndexPath::new(0, 1);

        let token = layout
            .expand_detail_section_at_index(target, &mut host)
            .expect("expand should activate display link");
        assert_eq!(layout.selected_index_path(), Some(target));
        assert!(layout.detail_view_is_animating());
        assert!(!layout.animation_is_collapse());
        assert_eq!(layout.animation_index(), K_WRAP_AROUND_VALUE);
        assert_eq!(host.scrolled_rects.len(), 1);
        assert!((host.scrolled_rects[0].size.height - (200.0 + 300.0 + 16.0)).abs() < 1e-9);

        // 32 steps (0..31) keep animating, 33rd tick reaches K_ANIMATION_STEPS and finishes.
        for expected_idx in 0..K_ANIMATION_STEPS {
            assert!(layout.dispatch_display_link_tick(token));
            assert!(layout.detail_view_is_animating());
            assert_eq!(layout.animation_index(), expected_idx);
        }
        assert!(layout.dispatch_display_link_tick(token));
        assert!(!layout.detail_view_is_animating());
        assert!(!layout.is_display_link_active());
        assert_eq!(layout.animation_index(), K_ANIMATION_STEPS - 1);
        // Stale token after completion must be ignored.
        assert!(!layout.dispatch_display_link_tick(token));

        // Collapse sequence
        let collapse_token = layout
            .collapse_detail_section_at_index(target)
            .expect("collapse should activate display link");
        assert!(layout.detail_view_is_animating());
        assert!(layout.animation_is_collapse());
        assert_eq!(layout.animation_index(), K_ANIMATION_STEPS);

        for expected_idx in (0..K_ANIMATION_STEPS).rev() {
            assert!(layout.dispatch_display_link_tick(collapse_token));
            assert!(layout.detail_view_is_animating());
            assert_eq!(layout.animation_index(), expected_idx);
        }
        // Final tick wraps to K_WRAP_AROUND_VALUE and clears selection.
        assert!(layout.dispatch_display_link_tick(collapse_token));
        assert!(!layout.detail_view_is_animating());
        assert_eq!(layout.selected_index_path(), None);
        assert_eq!(layout.animation_index(), 0);
    }

    #[test]
    fn test_same_row_selection_updates_supplementary_without_reanimating() {
        let mut host = make_host(6, CollectionViewScrollDirection::Vertical);
        let supp_path = IndexPath::new(0, 0);
        host.visible_supplementary_elements.insert(
            MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND.to_string(),
            [supp_path].into_iter().collect(),
        );

        let mut layout = VLCLibraryCollectionViewFlowLayout::standard_layout();
        let token = layout
            .expand_detail_section_at_index(IndexPath::new(0, 0), &mut host)
            .unwrap();
        for _ in 0..=K_ANIMATION_STEPS {
            layout.dispatch_display_link_tick(token);
        }
        let scroll_count_after_first = host.scrolled_rects.len();

        // Item (0, 2) is on the same row as (0, 0) in a 3-column grid.
        let same_row_token = layout.expand_detail_section_at_index(IndexPath::new(0, 2), &mut host);
        assert!(same_row_token.is_none());
        assert!(!layout.detail_view_is_animating());
        assert_eq!(layout.selected_index_path(), Some(IndexPath::new(0, 2)));
        assert_eq!(host.scrolled_rects.len(), scroll_count_after_first);
        assert_eq!(
            host.supplementary_updates,
            vec![(
                MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND.to_string(),
                supp_path,
                IndexPath::new(0, 2),
            )]
        );
    }

    #[test]
    fn test_displacement_pinned_headers_and_supplementary_kinds() {
        let mut host = make_host(6, CollectionViewScrollDirection::Vertical);
        host.header_attributes.push(CollectionViewLayoutAttributes::for_supplementary_view(
            COLLECTION_ELEMENT_KIND_SECTION_HEADER,
            IndexPath::new(0, 0),
            Rect::new(0.0, 250.0, 680.0, 30.0),
        ));

        let mut layout = VLCLibraryCollectionViewFlowLayout::standard_layout();
        layout.section_headers_pin_to_visible_bounds = true;
        let token = layout
            .expand_detail_section_at_index(IndexPath::new(0, 0), &mut host)
            .unwrap();
        for _ in 0..=K_ANIMATION_STEPS {
            layout.dispatch_display_link_tick(token);
        }

        // Request AudioGroup large supplementary kind to switch animation_type to VerticalLarge.
        let detail_attrs = layout
            .layout_attributes_for_supplementary_view_of_kind(
                AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND,
                IndexPath::new(0, 0),
                &host,
            )
            .unwrap();
        assert_eq!(layout.animation_type(), ExpandAnimationType::VerticalLarge);
        assert_eq!(layout.final_expanded_height(), 500.0);
        let step = layout.current_animation_step();
        assert!((detail_attrs.frame.size.height - step).abs() < 1e-9);
        assert!((detail_attrs.frame.origin.y - (216.0 + MEDIUM_SPACING)).abs() < 1e-9);

        let elements = layout.layout_attributes_for_elements_in_rect(
            Rect::new(0.0, 0.0, 680.0, 1200.0),
            &host,
            Some(AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND),
        );
        // Pinned header stays at y=250.0; second row item (0, 3) originally at y=232.0 is displaced.
        let header = elements
            .iter()
            .find(|a| a.represented_element_kind.as_deref() == Some(COLLECTION_ELEMENT_KIND_SECTION_HEADER))
            .unwrap();
        assert_eq!(header.frame.origin.y, 250.0);

        let row2_item = elements
            .iter()
            .find(|a| a.represented_element_category == ElementCategory::Item && a.index_path == IndexPath::new(0, 3))
            .unwrap();
        assert!((row2_item.frame.origin.y - (232.0 + step + MEDIUM_SPACING)).abs() < 1e-9);

        host.visible_supplementary_elements.insert(
            AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND.to_string(),
            [IndexPath::new(0, 0)].into_iter().collect(),
        );
        assert_eq!(
            layout.index_paths_to_delete_for_supplementary_view_of_kind(
                AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND,
                &host,
            ),
            [IndexPath::new(0, 0)].into_iter().collect()
        );
        assert!(layout
            .index_paths_to_delete_for_supplementary_view_of_kind(
                COLLECTION_ELEMENT_KIND_SECTION_HEADER,
                &host,
            )
            .is_empty());
    }

    #[test]
    fn test_bounds_width_change_and_reset_layout() {
        let mut layout = VLCLibraryCollectionViewFlowLayout::standard_layout();
        assert!(layout.should_invalidate_layout_for_bounds_change(
            Rect::new(0.0, 0.0, 720.0, 600.0),
            false,
        ));
        let mut ctx = FlowLayoutInvalidationContext::default();
        layout.invalidate_layout_with_context(&mut ctx);
        assert!(ctx.invalidate_flow_layout_attributes);
        assert!(ctx.invalidate_flow_layout_delegate_metrics);

        // Same width with no selection does not invalidate unless super returned true.
        assert!(!layout.should_invalidate_layout_for_bounds_change(
            Rect::new(0.0, 0.0, 720.0, 800.0),
            false,
        ));

        // Display link creation failure gracefully disables animation.
        layout.set_simulate_display_link_create_failure(true);
        let mut host = make_host(4, CollectionViewScrollDirection::Horizontal);
        assert!(layout
            .expand_detail_section_at_index(IndexPath::new(0, 0), &mut host)
            .is_none());
        assert!(!layout.detail_view_is_animating());

        layout.reset_layout();
        assert_eq!(layout.selected_index_path(), None);
        assert_eq!(layout.animation_index(), 0);
        assert!(!layout.is_display_link_active());
    }
}
