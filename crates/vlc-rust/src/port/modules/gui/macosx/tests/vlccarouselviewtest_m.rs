//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCCarouselViewTest.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/tests/VLCCarouselViewTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC / MediaStrike dual-license
//!   LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//!
//! Provides a self-contained deterministic simulation of the macOS inset-aware
//! horizontal carousel (`VLCCarouselView`), its non-animated test subclass
//! (`VLCCarouselViewTestNonanimatedView`), collection layout/data-source stubs,
//! and the six `VLCCarouselViewTest` verification cases.

use std::collections::HashSet;

use crate::prelude::*;

/// Collection view item reuse identifier used in `VLCCarouselViewTest`.
pub const CAROUSEL_TEST_ITEM_IDENTIFIER: &str = "CarouselTestItem";

/// Default test window width in points (`NSMakeRect(0., 0., 800., 180.)`).
pub const CAROUSEL_TEST_WINDOW_WIDTH: f64 = 800.0;
/// Default test window height in points.
pub const CAROUSEL_TEST_WINDOW_HEIGHT: f64 = 180.0;
/// Default carousel item width/height in points (`NSMakeSize(180., 180.)`).
pub const CAROUSEL_TEST_ITEM_SIZE: f64 = 180.0;
/// Default horizontal line/inter-item spacing in points (`8.`).
pub const CAROUSEL_TEST_LINE_SPACING: f64 = 8.0;
/// Default horizontal section inset in points (`NSEdgeInsetsMake(0., 8., 0., 8.)`).
pub const CAROUSEL_TEST_SECTION_INSET: f64 = 8.0;
/// Default `leadingItemInset` configured on `VLCCarouselView` (`8.`).
pub const CAROUSEL_TEST_LEADING_ITEM_INSET: f64 = 8.0;
/// Floating-point assertion tolerance matching `XCTAssertEqualWithAccuracy(..., .01)`.
pub const CAROUSEL_TEST_ACCURACY: f64 = 0.01;
/// Sub-point scroll tolerance matching `VLCCarouselScrollPositionTolerance = 1.`.
pub const CAROUSEL_SCROLL_POSITION_TOLERANCE: f64 = 1.0;
/// Animated item-step duration matching `VLCCarouselItemScrollDuration = .2`.
pub const CAROUSEL_ITEM_SCROLL_DURATION_SECS: f64 = 0.2;

/// 2D point mirroring AppKit `NSPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub const fn zero() -> Self {
        Self { x: 0.0, y: 0.0 }
    }
}

/// 2D size mirroring AppKit `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub const fn zero() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
        }
    }
}

/// 2D rectangle mirroring AppKit `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    pub const fn zero() -> Self {
        Self {
            origin: Point::zero(),
            size: Size::zero(),
        }
    }

    pub const fn min_x(self) -> f64 {
        self.origin.x
    }

    pub fn max_x(self) -> f64 {
        self.origin.x + self.size.width
    }

    pub const fn min_y(self) -> f64 {
        self.origin.y
    }

    pub fn max_y(self) -> f64 {
        self.origin.y + self.size.height
    }

    pub const fn width(self) -> f64 {
        self.size.width
    }

    pub const fn height(self) -> f64 {
        self.size.height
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

/// Edge insets mirroring AppKit `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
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

/// Section/item index pair mirroring AppKit `NSIndexPath`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    pub const fn for_item_in_section(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Scroll direction mirroring `NSCollectionViewScrollDirection`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ScrollDirection {
    #[default]
    Horizontal,
    Vertical,
}

/// Collection element category mirroring `NSCollectionElementCategory`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum CollectionElementCategory {
    #[default]
    Item,
    SupplementaryView,
    DecorationView,
}

/// Layout attributes for a single collection item (`NSCollectionViewLayoutAttributes`).
#[derive(Debug, Clone, PartialEq)]
pub struct CollectionViewLayoutAttributes {
    pub index_path: IndexPath,
    pub frame: Rect,
    pub represented_element_category: CollectionElementCategory,
}

/// Horizontal flow layout mirroring `NSCollectionViewFlowLayout` for single-section carousels.
#[derive(Debug, Clone, PartialEq)]
pub struct CollectionViewFlowLayout {
    pub scroll_direction: ScrollDirection,
    pub item_size: Size,
    pub minimum_line_spacing: f64,
    pub minimum_interitem_spacing: f64,
    pub section_inset: EdgeInsets,
    item_attributes: Vec<CollectionViewLayoutAttributes>,
    content_size: Size,
}

impl Default for CollectionViewFlowLayout {
    fn default() -> Self {
        Self {
            scroll_direction: ScrollDirection::Horizontal,
            item_size: Size::new(CAROUSEL_TEST_ITEM_SIZE, CAROUSEL_TEST_ITEM_SIZE),
            minimum_line_spacing: CAROUSEL_TEST_LINE_SPACING,
            minimum_interitem_spacing: CAROUSEL_TEST_LINE_SPACING,
            section_inset: EdgeInsets::new(
                0.0,
                CAROUSEL_TEST_SECTION_INSET,
                0.0,
                CAROUSEL_TEST_SECTION_INSET,
            ),
            item_attributes: Vec::new(),
            content_size: Size::zero(),
        }
    }
}

impl CollectionViewFlowLayout {
    /// Computes item frames and `collectionViewContentSize` for `item_count` items in section 0.
    pub fn prepare_layout(&mut self, item_count: usize) {
        self.item_attributes.clear();
        if item_count == 0 {
            self.content_size = Size::zero();
            return;
        }

        match self.scroll_direction {
            ScrollDirection::Horizontal => {
                let mut x = self.section_inset.left;
                let y = self.section_inset.top;
                for item in 0..item_count {
                    let frame = Rect::new(x, y, self.item_size.width, self.item_size.height);
                    self.item_attributes.push(CollectionViewLayoutAttributes {
                        index_path: IndexPath::for_item_in_section(item, 0),
                        frame,
                        represented_element_category: CollectionElementCategory::Item,
                    });
                    x += self.item_size.width;
                    if item + 1 < item_count {
                        x += self.minimum_line_spacing;
                    }
                }
                let total_width = x + self.section_inset.right;
                let total_height =
                    self.section_inset.top + self.item_size.height + self.section_inset.bottom;
                self.content_size = Size::new(total_width, total_height);
            }
            ScrollDirection::Vertical => {
                let x = self.section_inset.left;
                let mut y = self.section_inset.top;
                for item in 0..item_count {
                    let frame = Rect::new(x, y, self.item_size.width, self.item_size.height);
                    self.item_attributes.push(CollectionViewLayoutAttributes {
                        index_path: IndexPath::for_item_in_section(item, 0),
                        frame,
                        represented_element_category: CollectionElementCategory::Item,
                    });
                    y += self.item_size.height;
                    if item + 1 < item_count {
                        y += self.minimum_line_spacing;
                    }
                }
                let total_width =
                    self.section_inset.left + self.item_size.width + self.section_inset.right;
                let total_height = y + self.section_inset.bottom;
                self.content_size = Size::new(total_width, total_height);
            }
        }
    }

    pub const fn collection_view_content_size(&self) -> Size {
        self.content_size
    }

    pub fn layout_attributes_for_item_at_index_path(
        &self,
        index_path: IndexPath,
    ) -> Option<&CollectionViewLayoutAttributes> {
        self.item_attributes
            .iter()
            .find(|attr| attr.index_path == index_path)
    }

    pub fn layout_attributes_for_elements_in_rect(
        &self,
        rect: Rect,
    ) -> Vec<CollectionViewLayoutAttributes> {
        self.item_attributes
            .iter()
            .filter(|attr| attr.frame.intersects(rect))
            .cloned()
            .collect()
    }
}

/// Port of `VLCCarouselViewTestItem` (`NSCollectionViewItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcCarouselViewTestItem {
    pub identifier: String,
    pub index_path: IndexPath,
    pub view_frame: Rect,
}

impl VlcCarouselViewTestItem {
    /// Mirrors `-[VLCCarouselViewTestItem loadView]`.
    pub fn load_view(identifier: impl Into<String>, index_path: IndexPath) -> Self {
        Self {
            identifier: identifier.into(),
            index_path,
            view_frame: Rect::new(0.0, 0.0, CAROUSEL_TEST_ITEM_SIZE, CAROUSEL_TEST_ITEM_SIZE),
        }
    }
}

/// Port of `VLCCarouselViewTestDataSource` (`NSCollectionViewDataSource`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcCarouselViewTestDataSource {
    pub item_count: usize,
}

impl VlcCarouselViewTestDataSource {
    pub fn new(item_count: usize) -> Self {
        Self { item_count }
    }

    /// Mirrors `collectionView:numberOfItemsInSection:`.
    pub const fn number_of_items_in_section(&self, section: usize) -> usize {
        if section == 0 {
            self.item_count
        } else {
            0
        }
    }

    /// Mirrors `collectionView:itemForRepresentedObjectAtIndexPath:`.
    pub fn item_for_represented_object_at_index_path(
        &self,
        registered_identifiers: &HashSet<String>,
        index_path: IndexPath,
    ) -> VlcResult<VlcCarouselViewTestItem> {
        if !registered_identifiers.contains(CAROUSEL_TEST_ITEM_IDENTIFIER) {
            return Err(VlcError::NotFound(format!(
                "unregistered item identifier: {CAROUSEL_TEST_ITEM_IDENTIFIER}"
            )));
        }
        if index_path.section != 0 || index_path.item >= self.item_count {
            return Err(VlcError::InvalidArg(format!(
                "index path {:?} out of range (item_count={})",
                index_path, self.item_count
            )));
        }
        Ok(VlcCarouselViewTestItem::load_view(
            CAROUSEL_TEST_ITEM_IDENTIFIER,
            index_path,
        ))
    }
}

/// Inset-aware clip view model mirroring AppKit `NSClipView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClipView {
    pub bounds: Rect,
    pub content_insets: EdgeInsets,
    pub document_frame: Rect,
}

impl ClipView {
    /// Constrains `proposed_bounds` to the document frame expanded by `content_insets`.
    pub fn constrain_bounds_rect(&self, proposed_bounds: Rect) -> Rect {
        let mut constrained = proposed_bounds;
        let clip_w = self.bounds.width().max(0.0);
        let clip_h = self.bounds.height().max(0.0);

        let min_x = self.document_frame.min_x() - self.content_insets.left;
        let max_x = (self.document_frame.max_x() + self.content_insets.right - clip_w).max(min_x);
        constrained.origin.x = if proposed_bounds.origin.x.is_finite() {
            proposed_bounds.origin.x.clamp(min_x, max_x)
        } else {
            min_x
        };

        let min_y = self.document_frame.min_y() - self.content_insets.top;
        let max_y = (self.document_frame.max_y() + self.content_insets.bottom - clip_h).max(min_y);
        constrained.origin.y = if proposed_bounds.origin.y.is_finite() {
            proposed_bounds.origin.y.clamp(min_y, max_y)
        } else {
            min_y
        };

        constrained
    }

    pub fn scroll_to_point(&mut self, point: Point) {
        let mut proposed = self.bounds;
        proposed.origin = point;
        self.bounds = self.constrain_bounds_rect(proposed);
    }
}

/// Scroll view container mirroring AppKit `NSScrollView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScrollView {
    pub frame: Rect,
    pub bounds: Rect,
    pub automatically_adjusts_content_insets: bool,
    pub content_insets: EdgeInsets,
    pub has_vertical_scroller: bool,
    pub has_horizontal_scroller: bool,
    pub content_view: ClipView,
}

impl ScrollView {
    pub fn new(frame: Rect) -> Self {
        let bounds = Rect::new(0.0, 0.0, frame.width(), frame.height());
        Self {
            frame,
            bounds,
            automatically_adjusts_content_insets: true,
            content_insets: EdgeInsets::default(),
            has_vertical_scroller: true,
            has_horizontal_scroller: true,
            content_view: ClipView {
                bounds,
                content_insets: EdgeInsets::default(),
                document_frame: Rect::zero(),
            },
        }
    }

    pub fn set_content_insets(&mut self, insets: EdgeInsets) {
        self.content_insets = insets;
        self.content_view.content_insets = insets;
    }

    pub fn set_document_frame(&mut self, document_frame: Rect) {
        self.content_view.document_frame = document_frame;
    }

    pub const fn document_visible_rect(&self) -> Rect {
        self.content_view.bounds
    }

    pub fn reflect_scrolled_clip_view(&mut self) {
        let constrained = self.content_view.constrain_bounds_rect(self.content_view.bounds);
        self.content_view.bounds = constrained;
    }
}

/// Pure-Rust behavioral model of `VLCCarouselView` matching `modules/gui/macosx/views/VLCCarouselView.m`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcCarouselView {
    pub frame: Rect,
    pub leading_item_inset: f64,
    pub layout: Option<CollectionViewFlowLayout>,
    pub data_source: Option<VlcCarouselViewTestDataSource>,
    pub registered_identifiers: HashSet<String>,
    pub last_scroll_animation: Option<(bool, f64)>,
}

impl VlcCarouselView {
    pub fn new(frame: Rect) -> Self {
        Self {
            frame,
            leading_item_inset: 0.0,
            layout: None,
            data_source: None,
            registered_identifiers: HashSet::new(),
            last_scroll_animation: None,
        }
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0.0, 0.0, self.frame.width(), self.frame.height())
    }

    pub fn register_item_identifier(&mut self, identifier: impl Into<String>) {
        self.registered_identifiers.insert(identifier.into());
    }

    pub fn reload_data(&mut self) {
        let count = self
            .data_source
            .as_ref()
            .map_or(0, |ds| ds.number_of_items_in_section(0));
        if let Some(layout) = self.layout.as_mut() {
            layout.prepare_layout(count);
        }
    }

    pub fn set_frame(&mut self, frame: Rect, scroll_view: Option<&mut ScrollView>) {
        self.frame = frame;
        if let Some(sv) = scroll_view {
            sv.set_document_frame(frame);
            sv.reflect_scrolled_clip_view();
        }
    }

    pub fn has_items(&self) -> bool {
        self.data_source
            .as_ref()
            .is_some_and(|ds| ds.number_of_items_in_section(0) > 0)
    }

    pub fn can_scroll_backward(&self, scroll_view: Option<&ScrollView>) -> bool {
        self.can_scroll_in_direction(scroll_view, false)
    }

    pub fn can_scroll_forward(&self, scroll_view: Option<&ScrollView>) -> bool {
        self.can_scroll_in_direction(scroll_view, true)
    }

    fn horizontal_offset_beyond_edge_in_scroll_view(
        &self,
        scroll_view: &ScrollView,
        forward: bool,
    ) -> f64 {
        if forward {
            self.frame.max_x() + scroll_view.content_insets.right.abs()
        } else {
            self.frame.min_x()
                - scroll_view.content_view.bounds.width()
                - scroll_view.content_insets.left.abs()
        }
    }

    fn can_scroll_in_direction(&self, scroll_view: Option<&ScrollView>, forward: bool) -> bool {
        let Some(sv) = scroll_view else {
            return false;
        };
        if self.layout.is_none() {
            return false;
        }

        let bounds = sv.content_view.bounds;
        if bounds.width() <= 0.0 {
            return false;
        }

        let mut proposed_bounds = bounds;
        proposed_bounds.origin.x = self.horizontal_offset_beyond_edge_in_scroll_view(sv, forward);
        let endpoint = sv.content_view.constrain_bounds_rect(proposed_bounds).min_x();
        let distance = if forward {
            endpoint - bounds.min_x()
        } else {
            bounds.min_x() - endpoint
        };
        distance > CAROUSEL_SCROLL_POSITION_TOLERANCE && self.has_items()
    }

    fn item_layout_attributes(&self) -> Vec<CollectionViewLayoutAttributes> {
        let Some(layout) = self.layout.as_ref() else {
            return Vec::new();
        };
        let mut attrs: Vec<CollectionViewLayoutAttributes> = layout
            .layout_attributes_for_elements_in_rect(self.bounds())
            .into_iter()
            .filter(|attr| attr.represented_element_category == CollectionElementCategory::Item)
            .collect();
        attrs.sort_by(|a, b| a.frame.min_x().total_cmp(&b.frame.min_x()));
        attrs
    }

    /// Mirrors `-[VLCCarouselView scrollByOneItemForward:]`.
    pub fn scroll_by_one_item_forward(
        &mut self,
        scroll_view: Option<&mut ScrollView>,
        forward: bool,
        force_nonanimated: bool,
    ) {
        let Some(sv) = scroll_view else {
            return;
        };

        let visible_offset = sv.document_visible_rect().min_x();
        let leading_inset = self.leading_item_inset + sv.content_insets.left;
        let attributes = self.item_layout_attributes();

        let target_attributes = if forward {
            attributes.into_iter().find(|attr| {
                let item_offset = attr.frame.min_x() - leading_inset;
                item_offset > visible_offset + CAROUSEL_SCROLL_POSITION_TOLERANCE
            })
        } else {
            attributes.into_iter().rev().find(|attr| {
                let item_offset = attr.frame.min_x() - leading_inset;
                item_offset < visible_offset - CAROUSEL_SCROLL_POSITION_TOLERANCE
            })
        };

        if let Some(target) = target_attributes {
            let target_offset = target.frame.min_x() - leading_inset;
            if force_nonanimated {
                self.scroll_to_horizontal_offset_nonanimated(sv, target_offset);
            } else {
                self.scroll_to_horizontal_offset(
                    sv,
                    target_offset,
                    true,
                    CAROUSEL_ITEM_SCROLL_DURATION_SECS,
                );
            }
        } else if self.can_scroll_in_direction(Some(sv), forward) {
            let edge_offset = self.horizontal_offset_beyond_edge_in_scroll_view(sv, forward);
            if force_nonanimated {
                self.scroll_to_horizontal_offset_nonanimated(sv, edge_offset);
            } else {
                self.scroll_to_horizontal_offset(
                    sv,
                    edge_offset,
                    true,
                    CAROUSEL_ITEM_SCROLL_DURATION_SECS,
                );
            }
        }
    }

    /// Mirrors `-[VLCCarouselView scrollToHorizontalOffset:animated:duration:]`.
    pub fn scroll_to_horizontal_offset(
        &mut self,
        scroll_view: &mut ScrollView,
        offset: f64,
        animated: bool,
        duration: f64,
    ) {
        self.last_scroll_animation = Some((animated, duration));
        let mut proposed = scroll_view.content_view.bounds;
        proposed.origin.x = offset;
        let constrained_origin = scroll_view
            .content_view
            .constrain_bounds_rect(proposed)
            .origin;
        scroll_view.content_view.scroll_to_point(constrained_origin);
        scroll_view.reflect_scrolled_clip_view();
    }

    /// Synchronous helper matching `VLCCarouselViewTestNonanimatedView`.
    fn scroll_to_horizontal_offset_nonanimated(
        &mut self,
        scroll_view: &mut ScrollView,
        offset: f64,
    ) {
        self.scroll_to_horizontal_offset(scroll_view, offset, false, 0.0);
    }
}

/// Port of `VLCCarouselViewTestNonanimatedView` from `VLCCarouselViewTest.m`.
///
/// Overrides `scrollToHorizontalOffset:animated:duration:` to execute synchronously
/// with `animated = false` and `duration = 0.0` in unordered test windows.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcCarouselViewTestNonanimatedView {
    pub inner: VlcCarouselView,
}

impl VlcCarouselViewTestNonanimatedView {
    pub fn new(frame: Rect) -> Self {
        Self {
            inner: VlcCarouselView::new(frame),
        }
    }

    pub fn scroll_to_horizontal_offset(
        &mut self,
        scroll_view: &mut ScrollView,
        offset: f64,
        _animated: bool,
        _duration: f64,
    ) {
        self.inner
            .scroll_to_horizontal_offset(scroll_view, offset, false, 0.0);
    }

    pub fn scroll_by_one_item_forward(
        &mut self,
        scroll_view: Option<&mut ScrollView>,
        forward: bool,
    ) {
        self.inner
            .scroll_by_one_item_forward(scroll_view, forward, true);
    }

    pub fn can_scroll_backward(&self, scroll_view: Option<&ScrollView>) -> bool {
        self.inner.can_scroll_backward(scroll_view)
    }

    pub fn can_scroll_forward(&self, scroll_view: Option<&ScrollView>) -> bool {
        self.inner.can_scroll_forward(scroll_view)
    }
}

/// Port of `VLCCarouselViewTest` (`XCTestCase`) from `VLCCarouselViewTest.m`.
#[derive(Debug, Clone, Default)]
pub struct VlcCarouselViewTest {
    pub window_open: bool,
    pub window_bounds: Rect,
    pub scroll_view: Option<ScrollView>,
    pub carousel_view: Option<VlcCarouselViewTestNonanimatedView>,
    pub layout: Option<CollectionViewFlowLayout>,
    pub data_source: Option<VlcCarouselViewTestDataSource>,
}

fn assert_near(actual: f64, expected: f64, accuracy: f64, label: &str) -> VlcResult<()> {
    if (actual - expected).abs() <= accuracy {
        Ok(())
    } else {
        Err(VlcError::Generic(format!(
            "{label}: expected {expected} +/- {accuracy}, got {actual}"
        )))
    }
}

fn assert_flag(actual: bool, expected: bool, label: &str) -> VlcResult<()> {
    if actual == expected {
        Ok(())
    } else {
        Err(VlcError::Generic(format!(
            "{label}: expected {expected}, got {actual}"
        )))
    }
}

impl VlcCarouselViewTest {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `-[VLCCarouselViewTest setUp]`.
    pub fn set_up(&mut self) {
        self.window_open = false;
        self.window_bounds = Rect::zero();
    }

    /// Mirrors `-[VLCCarouselViewTest tearDown]`.
    pub fn tear_down(&mut self) {
        self.window_open = false;
        self.carousel_view = None;
        self.scroll_view = None;
        self.layout = None;
        self.data_source = None;
    }

    /// Mirrors `-[VLCCarouselViewTest configureWithItemCount:leadingInset:trailingInset:]`.
    pub fn configure_with_item_count(
        &mut self,
        item_count: usize,
        leading_inset: f64,
        trailing_inset: f64,
    ) -> VlcResult<()> {
        self.window_open = true;
        self.window_bounds = Rect::new(
            0.0,
            0.0,
            CAROUSEL_TEST_WINDOW_WIDTH,
            CAROUSEL_TEST_WINDOW_HEIGHT,
        );

        let mut scroll_view = ScrollView::new(self.window_bounds);
        scroll_view.automatically_adjusts_content_insets = false;
        scroll_view.set_content_insets(EdgeInsets::new(0.0, leading_inset, 0.0, trailing_inset));
        scroll_view.has_vertical_scroller = false;
        scroll_view.has_horizontal_scroller = false;

        let mut layout = CollectionViewFlowLayout {
            scroll_direction: ScrollDirection::Horizontal,
            item_size: Size::new(CAROUSEL_TEST_ITEM_SIZE, CAROUSEL_TEST_ITEM_SIZE),
            minimum_line_spacing: CAROUSEL_TEST_LINE_SPACING,
            minimum_interitem_spacing: CAROUSEL_TEST_LINE_SPACING,
            section_inset: EdgeInsets::new(
                0.0,
                CAROUSEL_TEST_SECTION_INSET,
                0.0,
                CAROUSEL_TEST_SECTION_INSET,
            ),
            ..CollectionViewFlowLayout::default()
        };

        let mut carousel_view = VlcCarouselViewTestNonanimatedView::new(scroll_view.bounds);
        carousel_view.inner.leading_item_inset = CAROUSEL_TEST_LEADING_ITEM_INSET;
        carousel_view
            .inner
            .register_item_identifier(CAROUSEL_TEST_ITEM_IDENTIFIER);

        let data_source = VlcCarouselViewTestDataSource::new(item_count);
        for item in 0..item_count {
            let _ = data_source.item_for_represented_object_at_index_path(
                &carousel_view.inner.registered_identifiers,
                IndexPath::for_item_in_section(item, 0),
            )?;
        }

        layout.prepare_layout(item_count);
        carousel_view.inner.layout = Some(layout.clone());
        carousel_view.inner.data_source = Some(data_source.clone());
        carousel_view.inner.reload_data();

        let content_width = (scroll_view.bounds.width() - leading_inset - trailing_inset).max(0.0);
        let doc_width = content_width.max(layout.collection_view_content_size().width);
        let doc_frame = Rect::new(0.0, 0.0, doc_width, CAROUSEL_TEST_WINDOW_HEIGHT);
        carousel_view
            .inner
            .set_frame(doc_frame, Some(&mut scroll_view));

        scroll_view
            .content_view
            .scroll_to_point(Point::new(-leading_inset, 0.0));
        scroll_view.reflect_scrolled_clip_view();

        self.layout = Some(layout);
        self.data_source = Some(data_source);
        self.carousel_view = Some(carousel_view);
        self.scroll_view = Some(scroll_view);
        Ok(())
    }

    fn require_components(
        &mut self,
    ) -> VlcResult<(
        &mut ScrollView,
        &mut VlcCarouselViewTestNonanimatedView,
        &CollectionViewFlowLayout,
    )> {
        let sv = self
            .scroll_view
            .as_mut()
            .ok_or_else(|| VlcError::NoObj)?;
        let cv = self
            .carousel_view
            .as_mut()
            .ok_or_else(|| VlcError::NoObj)?;
        let layout = self.layout.as_ref().ok_or_else(|| VlcError::NoObj)?;
        Ok((sv, cv, layout))
    }

    /// Mirrors `-[VLCCarouselViewTest testArrowNavigationKeepsNextCardOutsideLeadingSidebar]`.
    pub fn test_arrow_navigation_keeps_next_card_outside_leading_sidebar(
        &mut self,
    ) -> VlcResult<()> {
        self.configure_with_item_count(10, 200.0, 0.0)?;
        let (sv, cv, layout) = self.require_components()?;

        assert_near(
            sv.document_visible_rect().min_x(),
            -200.0,
            CAROUSEL_TEST_ACCURACY,
            "initial visible min_x",
        )?;
        assert_flag(
            cv.can_scroll_backward(Some(sv)),
            false,
            "initial canScrollBackward",
        )?;
        assert_flag(
            cv.can_scroll_forward(Some(sv)),
            true,
            "initial canScrollForward",
        )?;

        cv.scroll_by_one_item_forward(Some(sv), true);
        let offset = sv.document_visible_rect().min_x();
        let first_frame = layout
            .layout_attributes_for_item_at_index_path(IndexPath::for_item_in_section(0, 0))
            .ok_or(VlcError::NoObj)?
            .frame;
        let second_frame = layout
            .layout_attributes_for_item_at_index_path(IndexPath::for_item_in_section(1, 0))
            .ok_or(VlcError::NoObj)?
            .frame;

        assert_near(offset, -12.0, CAROUSEL_TEST_ACCURACY, "offset after forward")?;
        assert_near(
            second_frame.min_x() - offset,
            208.0,
            CAROUSEL_TEST_ACCURACY,
            "second card clearance",
        )?;
        assert_near(
            first_frame.min_x() - offset,
            20.0,
            CAROUSEL_TEST_ACCURACY,
            "first card offset",
        )?;
        assert_flag(
            cv.can_scroll_backward(Some(sv)),
            true,
            "canScrollBackward after forward",
        )?;

        cv.scroll_by_one_item_forward(Some(sv), false);
        assert_near(
            sv.document_visible_rect().min_x(),
            -200.0,
            CAROUSEL_TEST_ACCURACY,
            "offset after backward",
        )?;
        assert_flag(
            cv.can_scroll_backward(Some(sv)),
            false,
            "canScrollBackward after backward",
        )?;
        Ok(())
    }

    /// Mirrors `-[VLCCarouselViewTest testScrollingHonorsLeadingAndTrailingNativeBounds]`.
    pub fn test_scrolling_honors_leading_and_trailing_native_bounds(&mut self) -> VlcResult<()> {
        self.configure_with_item_count(10, 200.0, 120.0)?;
        let (sv, cv, layout) = self.require_components()?;

        cv.scroll_to_horizontal_offset(sv, 100_000.0, false, 0.0);
        let offset = sv.document_visible_rect().min_x();
        let last_frame = layout
            .layout_attributes_for_item_at_index_path(IndexPath::for_item_in_section(9, 0))
            .ok_or(VlcError::NoObj)?
            .frame;
        assert_near(offset, 1208.0, CAROUSEL_TEST_ACCURACY, "trailing clamp offset")?;
        assert_near(
            last_frame.max_x() - offset,
            672.0,
            CAROUSEL_TEST_ACCURACY,
            "last card trailing edge",
        )?;
        assert_flag(
            cv.can_scroll_backward(Some(sv)),
            true,
            "canScrollBackward at trailing edge",
        )?;
        assert_flag(
            cv.can_scroll_forward(Some(sv)),
            false,
            "canScrollForward at trailing edge",
        )?;

        cv.scroll_to_horizontal_offset(sv, -100_000.0, false, 0.0);
        assert_near(
            sv.document_visible_rect().min_x(),
            -200.0,
            CAROUSEL_TEST_ACCURACY,
            "leading clamp offset",
        )?;
        assert_flag(
            cv.can_scroll_backward(Some(sv)),
            false,
            "canScrollBackward at leading edge",
        )?;
        assert_flag(
            cv.can_scroll_forward(Some(sv)),
            true,
            "canScrollForward at leading edge",
        )?;
        Ok(())
    }

    /// Mirrors `-[VLCCarouselViewTest testArrowNavigationWithoutSidebarInsets]`.
    pub fn test_arrow_navigation_without_sidebar_insets(&mut self) -> VlcResult<()> {
        self.configure_with_item_count(10, 0.0, 0.0)?;
        let (sv, cv, _) = self.require_components()?;

        cv.scroll_by_one_item_forward(Some(sv), true);
        assert_near(
            sv.document_visible_rect().min_x(),
            188.0,
            CAROUSEL_TEST_ACCURACY,
            "forward without insets",
        )?;
        assert_flag(
            cv.can_scroll_backward(Some(sv)),
            true,
            "canScrollBackward without insets",
        )?;

        cv.scroll_by_one_item_forward(Some(sv), false);
        assert_near(
            sv.document_visible_rect().min_x(),
            0.0,
            CAROUSEL_TEST_ACCURACY,
            "backward without insets",
        )?;
        assert_flag(
            cv.can_scroll_backward(Some(sv)),
            false,
            "canScrollBackward back at origin",
        )?;
        Ok(())
    }

    /// Mirrors `-[VLCCarouselViewTest testShortDocumentCannotScroll]`.
    pub fn test_short_document_cannot_scroll(&mut self) -> VlcResult<()> {
        self.configure_with_item_count(1, 200.0, 120.0)?;
        let (sv, cv, _) = self.require_components()?;

        assert_flag(
            cv.can_scroll_backward(Some(sv)),
            false,
            "short doc canScrollBackward",
        )?;
        assert_flag(
            cv.can_scroll_forward(Some(sv)),
            false,
            "short doc canScrollForward",
        )?;
        cv.scroll_by_one_item_forward(Some(sv), true);
        assert_near(
            sv.document_visible_rect().min_x(),
            -200.0,
            CAROUSEL_TEST_ACCURACY,
            "short doc offset unchanged",
        )?;
        Ok(())
    }

    /// Mirrors `-[VLCCarouselViewTest testEmptyDocumentCannotScrollEvenWithStaleFrame]`.
    pub fn test_empty_document_cannot_scroll_even_with_stale_frame(&mut self) -> VlcResult<()> {
        self.configure_with_item_count(0, 200.0, 120.0)?;
        let (sv, cv, _) = self.require_components()?;

        cv.inner.set_frame(
            Rect::new(0.0, 0.0, 1888.0, CAROUSEL_TEST_WINDOW_HEIGHT),
            Some(sv),
        );
        assert_flag(
            cv.can_scroll_backward(Some(sv)),
            false,
            "empty doc canScrollBackward",
        )?;
        assert_flag(
            cv.can_scroll_forward(Some(sv)),
            false,
            "empty doc canScrollForward",
        )?;
        cv.scroll_by_one_item_forward(Some(sv), true);
        assert_near(
            sv.document_visible_rect().min_x(),
            -200.0,
            CAROUSEL_TEST_ACCURACY,
            "empty doc offset unchanged",
        )?;
        Ok(())
    }

    /// Mirrors `-[VLCCarouselViewTest testDetachedCarouselCannotScroll]`.
    pub fn test_detached_carousel_cannot_scroll(&self) -> VlcResult<()> {
        let carousel_view = VlcCarouselView::new(Rect::zero());
        assert_flag(
            carousel_view.can_scroll_backward(None),
            false,
            "detached canScrollBackward",
        )?;
        assert_flag(
            carousel_view.can_scroll_forward(None),
            false,
            "detached canScrollForward",
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_navigation_respects_leading_sidebar_inset() {
        let mut tc = VlcCarouselViewTest::new();
        tc.set_up();
        tc.test_arrow_navigation_keeps_next_card_outside_leading_sidebar()
            .expect("arrow navigation with leading sidebar inset should match expected offsets");
        assert_eq!(
            tc.carousel_view
                .as_ref()
                .and_then(|v| v.inner.last_scroll_animation),
            Some((false, 0.0))
        );
        tc.tear_down();
        assert!(!tc.window_open);
        assert!(tc.carousel_view.is_none());
    }

    #[test]
    fn scrolling_clamps_to_leading_and_trailing_native_bounds() {
        let mut tc = VlcCarouselViewTest::new();
        tc.set_up();
        tc.test_scrolling_honors_leading_and_trailing_native_bounds()
            .expect("horizontal scrolling should clamp to native leading and trailing insets");
        tc.tear_down();
    }

    #[test]
    fn arrow_navigation_works_without_sidebar_insets() {
        let mut tc = VlcCarouselViewTest::new();
        tc.set_up();
        tc.test_arrow_navigation_without_sidebar_insets()
            .expect("arrow navigation without sidebar insets should step by 188pt");
        tc.tear_down();
    }

    #[test]
    fn short_empty_and_detached_carousels_cannot_scroll() {
        let mut tc = VlcCarouselViewTest::new();
        tc.set_up();
        tc.test_short_document_cannot_scroll()
            .expect("single-item carousel fitting within viewport must not scroll");
        tc.tear_down();

        tc.set_up();
        tc.test_empty_document_cannot_scroll_even_with_stale_frame()
            .expect("empty carousel must not scroll even with stale wide frame");
        tc.tear_down();

        tc.test_detached_carousel_cannot_scroll()
            .expect("detached carousel without scroll view must not scroll");
    }

    #[test]
    fn datasource_and_nonanimated_override_validate_inputs() {
        let ds = VlcCarouselViewTestDataSource::new(2);
        let mut registered = HashSet::new();
        let unregistered = ds.item_for_represented_object_at_index_path(
            &registered,
            IndexPath::for_item_in_section(0, 0),
        );
        assert!(matches!(unregistered, Err(VlcError::NotFound(_))));

        registered.insert(CAROUSEL_TEST_ITEM_IDENTIFIER.to_string());
        let oob = ds.item_for_represented_object_at_index_path(
            &registered,
            IndexPath::for_item_in_section(2, 0),
        );
        assert!(matches!(oob, Err(VlcError::InvalidArg(_))));

        let ok_item = ds
            .item_for_represented_object_at_index_path(
                &registered,
                IndexPath::for_item_in_section(1, 0),
            )
            .expect("valid index path should produce a test item");
        assert_eq!(ok_item.view_frame.size, Size::new(180.0, 180.0));
    }
}
