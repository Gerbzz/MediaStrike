//! Pure-Rust port of `modules/gui/macosx/tests/VLCLibraryHomeVideoCarouselLayoutTest.m`
//! from `videolan/vlc` — Two-row Home carousel layout tests.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later / LGPL-2.1-or-later provenance preserved from `videolan/vlc`).

use crate::prelude::*;

/// Collection view item reuse identifier used in `VLCLibraryHomeVideoCarouselLayoutTest`.
pub const VLC_HOME_LAYOUT_TEST_ITEM_IDENTIFIER: &str = "VLCHomeLayoutTestItem";

/// Number of mock items provided by the test data source (`VLCHomeLayoutTestItemCount`).
pub const VLC_HOME_LAYOUT_TEST_ITEM_COUNT: usize = 5;

/// Standard VLC macOS UI spacing units (`VLCUIUnits`).
pub const VLC_UI_UNITS_MEDIUM_SPACING: f64 = 8.0;
pub const VLC_UI_UNITS_LARGE_SPACING: f64 = 16.0;

/// Carousel item height and 16:9 video item width (`VLCUIUnits`).
pub const VLC_UI_UNITS_CAROUSEL_VIEW_ITEM_VIEW_HEIGHT: f64 = 180.0;
pub const VLC_UI_UNITS_CAROUSEL_VIEW_VIDEO_ITEM_VIEW_WIDTH: f64 =
    VLC_UI_UNITS_CAROUSEL_VIEW_ITEM_VIEW_HEIGHT / 9.0 * 16.0;

/// Default test window dimensions `(900, 450)`.
pub const VLC_HOME_LAYOUT_DEFAULT_WINDOW_WIDTH: f64 = 900.0;
pub const VLC_HOME_LAYOUT_DEFAULT_WINDOW_HEIGHT: f64 = 450.0;

/// Accuracy threshold used by `XCTAssertEqualWithAccuracy(..., .01)`.
pub const LAYOUT_ASSERT_ACCURACY: f64 = 0.01;

/// 2D point mirroring `NSPoint` / `CGPoint`.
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

/// 2D size mirroring `NSSize` / `CGSize`.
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

/// 2D rectangle mirroring `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LayoutRect {
    pub origin: LayoutPoint,
    pub size: LayoutSize,
}

impl LayoutRect {
    pub const fn zero() -> Self {
        Self {
            origin: LayoutPoint::new(0.0, 0.0),
            size: LayoutSize::new(0.0, 0.0),
        }
    }

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: LayoutPoint::new(x, y),
            size: LayoutSize::new(width, height),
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
}

/// Edge insets mirroring `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LayoutEdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl LayoutEdgeInsets {
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }
}

/// Collection view flow scroll direction mirroring `NSCollectionViewScrollDirection`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScrollDirection {
    Vertical,
    #[default]
    Horizontal,
}

/// Section + item index mirroring `NSIndexPath`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    pub const fn for_item(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Item layout attributes mirroring `NSCollectionViewLayoutAttributes`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CollectionViewLayoutAttributes {
    pub index_path: IndexPath,
    pub frame: LayoutRect,
}

/// Mock collection view item mirroring `VLCHomeLayoutTestItem : NSCollectionViewItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeLayoutTestItem {
    pub identifier: String,
    pub index_path: IndexPath,
    pub view_frame: LayoutRect,
}

impl HomeLayoutTestItem {
    pub fn new(index_path: IndexPath) -> Self {
        Self {
            identifier: VLC_HOME_LAYOUT_TEST_ITEM_IDENTIFIER.to_string(),
            index_path,
            view_frame: LayoutRect::zero(),
        }
    }

    /// Mirrors `-[VLCHomeLayoutTestItem loadView]`.
    pub fn load_view(&mut self) {
        self.view_frame = LayoutRect::zero();
    }
}

/// Flow layout engine mirroring `VLCLibraryCollectionViewFlowLayout` configured for the
/// home carousel container.
#[derive(Debug, Clone, PartialEq)]
pub struct CarouselCollectionViewFlowLayout {
    pub scroll_direction: ScrollDirection,
    pub section_inset: LayoutEdgeInsets,
    pub minimum_line_spacing: f64,
    pub minimum_interitem_spacing: f64,
    pub item_size: LayoutSize,
    pub item_count: usize,
    pub bounds: LayoutRect,
    invalidated: bool,
    cached_content_size: LayoutSize,
    cached_attributes: Vec<CollectionViewLayoutAttributes>,
}

impl Default for CarouselCollectionViewFlowLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl CarouselCollectionViewFlowLayout {
    pub fn new() -> Self {
        let inset = VLC_UI_UNITS_MEDIUM_SPACING;
        Self {
            scroll_direction: ScrollDirection::Horizontal,
            section_inset: LayoutEdgeInsets::new(0.0, inset, 0.0, inset),
            minimum_line_spacing: VLC_UI_UNITS_MEDIUM_SPACING,
            minimum_interitem_spacing: VLC_UI_UNITS_MEDIUM_SPACING,
            item_size: LayoutSize::new(
                VLC_UI_UNITS_CAROUSEL_VIEW_ITEM_VIEW_HEIGHT,
                VLC_UI_UNITS_CAROUSEL_VIEW_ITEM_VIEW_HEIGHT,
            ),
            item_count: 0,
            bounds: LayoutRect::zero(),
            invalidated: true,
            cached_content_size: LayoutSize::default(),
            cached_attributes: Vec::new(),
        }
    }

    pub fn invalidate_layout(&mut self) {
        self.invalidated = true;
    }

    /// Computes item frames and total `collectionViewContentSize`.
    pub fn prepare_layout(&mut self) -> VlcResult<()> {
        if self.item_size.width <= 0.0 || self.item_size.height <= 0.0 {
            return Err(VlcError::InvalidArg(
                "carousel item_size dimensions must be positive".to_string(),
            ));
        }

        self.cached_attributes.clear();
        self.cached_attributes.reserve(self.item_count);

        match self.scroll_direction {
            ScrollDirection::Horizontal => {
                let available_height =
                    (self.bounds.height() - self.section_inset.top - self.section_inset.bottom)
                        .max(0.0);
                let step_y = self.item_size.height + self.minimum_interitem_spacing;
                let rows_per_column =
                    ((available_height + self.minimum_interitem_spacing + 1e-6) / step_y).floor()
                        as usize;
                let rows_per_column = rows_per_column.max(1);
                let step_x = self.item_size.width + self.minimum_line_spacing;

                for index in 0..self.item_count {
                    let col = index / rows_per_column;
                    let row = index % rows_per_column;
                    let x = self.section_inset.left + (col as f64) * step_x;
                    let y = self.section_inset.top + (row as f64) * step_y;
                    self.cached_attributes.push(CollectionViewLayoutAttributes {
                        index_path: IndexPath::for_item(index, 0),
                        frame: LayoutRect::new(x, y, self.item_size.width, self.item_size.height),
                    });
                }

                let content_width = if self.item_count == 0 {
                    self.section_inset.left + self.section_inset.right
                } else {
                    let cols = self.item_count.div_ceil(rows_per_column);
                    self.section_inset.left
                        + self.section_inset.right
                        + (cols as f64) * self.item_size.width
                        + ((cols - 1) as f64) * self.minimum_line_spacing
                };
                let content_height = if self.item_count == 0 {
                    self.section_inset.top + self.section_inset.bottom
                } else {
                    let used_rows = rows_per_column.min(self.item_count);
                    self.section_inset.top
                        + self.section_inset.bottom
                        + (used_rows as f64) * self.item_size.height
                        + ((used_rows - 1) as f64) * self.minimum_interitem_spacing
                };

                self.cached_content_size = LayoutSize::new(content_width, content_height);
            }
            ScrollDirection::Vertical => {
                let available_width =
                    (self.bounds.width() - self.section_inset.left - self.section_inset.right)
                        .max(0.0);
                let step_x = self.item_size.width + self.minimum_interitem_spacing;
                let items_per_row =
                    ((available_width + self.minimum_interitem_spacing + 1e-6) / step_x).floor()
                        as usize;
                let items_per_row = items_per_row.max(1);
                let step_y = self.item_size.height + self.minimum_line_spacing;

                for index in 0..self.item_count {
                    let row = index / items_per_row;
                    let col = index % items_per_row;
                    let x = self.section_inset.left + (col as f64) * step_x;
                    let y = self.section_inset.top + (row as f64) * step_y;
                    self.cached_attributes.push(CollectionViewLayoutAttributes {
                        index_path: IndexPath::for_item(index, 0),
                        frame: LayoutRect::new(x, y, self.item_size.width, self.item_size.height),
                    });
                }

                let content_height = if self.item_count == 0 {
                    self.section_inset.top + self.section_inset.bottom
                } else {
                    let rows = self.item_count.div_ceil(items_per_row);
                    self.section_inset.top
                        + self.section_inset.bottom
                        + (rows as f64) * self.item_size.height
                        + ((rows - 1) as f64) * self.minimum_line_spacing
                };
                let content_width = if self.item_count == 0 {
                    self.section_inset.left + self.section_inset.right
                } else {
                    let used_cols = items_per_row.min(self.item_count);
                    self.section_inset.left
                        + self.section_inset.right
                        + (used_cols as f64) * self.item_size.width
                        + ((used_cols - 1) as f64) * self.minimum_interitem_spacing
                };

                self.cached_content_size = LayoutSize::new(content_width, content_height);
            }
        }

        self.invalidated = false;
        Ok(())
    }

    pub fn collection_view_content_size(&self) -> LayoutSize {
        self.cached_content_size
    }

    pub fn layout_attributes_for_item_at(
        &self,
        index_path: IndexPath,
    ) -> VlcResult<&CollectionViewLayoutAttributes> {
        if index_path.section != 0 {
            return Err(VlcError::NotFound(format!(
                "section {} out of range",
                index_path.section
            )));
        }
        self.cached_attributes
            .get(index_path.item)
            .ok_or_else(|| VlcError::NotFound(format!("item {} out of range", index_path.item)))
    }
}

/// Scroll view state mirroring `VLCSubScrollView` inside the carousel container.
#[derive(Debug, Clone, PartialEq)]
pub struct CarouselScrollView {
    pub content_bounds: LayoutRect,
    pub scroll_offset_x: f64,
    pub scroll_self: bool,
    pub scroll_parent_y: bool,
    pub force_hide_vertical_scroller: bool,
    pub force_hide_horizontal_scroller: bool,
    pub automatically_adjusts_content_insets: bool,
    pub draws_background: bool,
}

impl Default for CarouselScrollView {
    fn default() -> Self {
        Self {
            content_bounds: LayoutRect::zero(),
            scroll_offset_x: 0.0,
            scroll_self: true,
            scroll_parent_y: true,
            force_hide_vertical_scroller: true,
            force_hide_horizontal_scroller: true,
            automatically_adjusts_content_insets: true,
            draws_background: false,
        }
    }
}

/// Pure-Rust model of `VLCLibraryHomeViewBaseCarouselContainerView`.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeCarouselContainerView {
    pub header_title: String,
    pub header_item_count: usize,
    item_height: f64,
    number_of_rows: usize,
    static_item_size: LayoutSize,
    pub layout: CarouselCollectionViewFlowLayout,
    pub scroll_view: CarouselScrollView,
    pub height_constraint: f64,
    pub registered_item_identifier: Option<String>,
    pub left_button_hidden: bool,
    pub right_button_hidden: bool,
}

impl Default for HomeCarouselContainerView {
    fn default() -> Self {
        Self::new()
    }
}

impl HomeCarouselContainerView {
    /// Mirrors `-[VLCLibraryHomeViewBaseCarouselContainerView setupView]`.
    pub fn new() -> Self {
        let item_height = VLC_UI_UNITS_CAROUSEL_VIEW_ITEM_VIEW_HEIGHT;
        let mut container = Self {
            header_title: String::new(),
            header_item_count: 0,
            item_height,
            number_of_rows: 1,
            static_item_size: LayoutSize::new(item_height, item_height),
            layout: CarouselCollectionViewFlowLayout::new(),
            scroll_view: CarouselScrollView::default(),
            height_constraint: 0.0,
            registered_item_identifier: None,
            left_button_hidden: true,
            right_button_hidden: true,
        };
        container.update_carousel_view_height();
        container
    }

    pub fn item_height(&self) -> f64 {
        self.item_height
    }

    pub fn number_of_rows(&self) -> usize {
        self.number_of_rows
    }

    pub fn static_item_size(&self) -> LayoutSize {
        self.static_item_size
    }

    pub fn set_static_item_size(&mut self, size: LayoutSize) {
        self.static_item_size = size;
        self.layout.item_size = size;
        self.item_height = size.height;
        self.update_carousel_view_height();
    }

    pub fn set_item_height(&mut self, item_height: f64) {
        if (item_height - self.item_height).abs() <= f64::EPSILON {
            return;
        }
        self.item_height = item_height;
        self.static_item_size.height = item_height;
        self.layout.item_size = self.static_item_size;
        self.update_carousel_view_height();
    }

    /// Mirrors `-[VLCLibraryHomeViewBaseCarouselContainerView setNumberOfRows:]`.
    pub fn set_number_of_rows(&mut self, number_of_rows: usize) {
        self.number_of_rows = number_of_rows.max(1);
        self.update_carousel_view_height();
    }

    /// Mirrors `-[VLCLibraryHomeViewBaseCarouselContainerView updateCarouselViewHeight]`.
    pub fn update_carousel_view_height(&mut self) {
        let rows = self.number_of_rows as f64;
        self.height_constraint = rows * self.item_height
            + (rows - 1.0) * self.layout.minimum_interitem_spacing;
        self.layout.invalidate_layout();
    }

    pub fn update_carousel_button_visibility(&mut self) {
        let content_width = self.layout.collection_view_content_size().width;
        let visible_width = self.scroll_view.content_bounds.width();
        self.left_button_hidden = self.scroll_view.scroll_offset_x <= 0.0;
        self.right_button_hidden =
            self.scroll_view.scroll_offset_x + visible_width >= content_width - LAYOUT_ASSERT_ACCURACY;
    }

    /// Applies layout constraints for the given container width and prepares collection view attributes.
    pub fn layout_subtree_if_needed(&mut self, container_width: f64) -> VlcResult<()> {
        if container_width <= 0.0 {
            return Err(VlcError::InvalidArg(
                "container_width must be positive".to_string(),
            ));
        }

        // In VLCLibraryHomeViewBaseCarouselContainerView, scrollView extends by
        // VLCUIUnits.mediumSpacing beyond both leading and trailing container edges.
        let scroll_width = container_width + 2.0 * VLC_UI_UNITS_MEDIUM_SPACING;
        self.scroll_view.content_bounds = LayoutRect::new(0.0, 0.0, scroll_width, self.height_constraint);
        self.layout.bounds = self.scroll_view.content_bounds;
        self.layout.item_size = self.static_item_size;
        self.layout.prepare_layout()?;
        self.update_carousel_button_visibility();
        Ok(())
    }
}

/// Mock window mirroring `NSWindow` in `VLCLibraryHomeVideoCarouselLayoutTest`.
#[derive(Debug, Clone, PartialEq)]
pub struct MockWindow {
    pub content_bounds: LayoutRect,
    pub released_when_closed: bool,
    pub is_open: bool,
}

impl MockWindow {
    pub fn new(width: f64, height: f64) -> Self {
        Self {
            content_bounds: LayoutRect::new(0.0, 0.0, width, height),
            released_when_closed: false,
            is_open: true,
        }
    }

    pub fn set_content_size(&mut self, size: LayoutSize) {
        self.content_bounds.size = size;
    }

    pub fn close(&mut self) {
        self.is_open = false;
    }
}

/// Check floating-point equality within `LAYOUT_ASSERT_ACCURACY` (`0.01`).
fn assert_approx_eq(actual: f64, expected: f64, label: &str) -> VlcResult<()> {
    let diff = (actual - expected).abs();
    if diff > LAYOUT_ASSERT_ACCURACY {
        return Err(VlcError::Generic(format!(
            "{label}: expected {expected:.4}, got {actual:.4} (diff {diff:.4} > {LAYOUT_ASSERT_ACCURACY})"
        )));
    }
    Ok(())
}

/// Pure-Rust port of `VLCLibraryHomeVideoCarouselLayoutTest`.
#[derive(Debug, Clone, Default)]
pub struct HomeVideoCarouselLayoutTestHarness {
    pub container: Option<HomeCarouselContainerView>,
    pub window: Option<MockWindow>,
    pub item_count: usize,
}

impl HomeVideoCarouselLayoutTestHarness {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `-[VLCLibraryHomeVideoCarouselLayoutTest setUp]`.
    pub fn set_up(&mut self) {
        let mut container = HomeCarouselContainerView::new();
        container.header_title = "Recent videos".to_string();
        container.set_static_item_size(LayoutSize::new(
            VLC_UI_UNITS_CAROUSEL_VIEW_VIDEO_ITEM_VIEW_WIDTH,
            VLC_UI_UNITS_CAROUSEL_VIEW_ITEM_VIEW_HEIGHT,
        ));
        container.registered_item_identifier =
            Some(VLC_HOME_LAYOUT_TEST_ITEM_IDENTIFIER.to_string());

        let window = MockWindow::new(
            VLC_HOME_LAYOUT_DEFAULT_WINDOW_WIDTH,
            VLC_HOME_LAYOUT_DEFAULT_WINDOW_HEIGHT,
        );

        self.item_count = VLC_HOME_LAYOUT_TEST_ITEM_COUNT;
        self.container = Some(container);
        self.window = Some(window);
    }

    /// Mirrors the teardown block registered in `setUp`.
    pub fn tear_down(&mut self) {
        if let Some(ref mut window) = self.window {
            window.close();
        }
        self.container = None;
        self.window = None;
    }

    /// Mirrors `-[VLCLibraryHomeVideoCarouselLayoutTest collectionView:numberOfItemsInSection:]`.
    pub fn number_of_items_in_section(&self, section: usize) -> usize {
        if section == 0 {
            self.item_count
        } else {
            0
        }
    }

    /// Mirrors `-[VLCLibraryHomeVideoCarouselLayoutTest collectionView:itemForRepresentedObjectAtIndexPath:]`.
    pub fn item_for_represented_object_at(&self, index_path: IndexPath) -> VlcResult<HomeLayoutTestItem> {
        if index_path.section != 0 || index_path.item >= self.item_count {
            return Err(VlcError::NotFound(format!(
                "index path ({}, {}) out of bounds",
                index_path.section, index_path.item
            )));
        }
        let mut item = HomeLayoutTestItem::new(index_path);
        item.load_view();
        Ok(item)
    }

    /// Mirrors `[_container.collectionView reloadData]`.
    pub fn reload_data(&mut self) -> VlcResult<()> {
        let count = self.number_of_items_in_section(0);
        let container = self
            .container
            .as_mut()
            .ok_or(VlcError::NoObj)?;
        container.header_item_count = count;
        container.layout.item_count = count;
        container.layout.invalidate_layout();
        Ok(())
    }

    /// Mirrors `-[VLCLibraryHomeVideoCarouselLayoutTest layoutContainer]`.
    pub fn layout_container(&mut self) -> VlcResult<()> {
        let window_width = self
            .window
            .as_ref()
            .ok_or(VlcError::NoObj)?
            .content_bounds
            .width();
        let container = self.container.as_mut().ok_or(VlcError::NoObj)?;
        container.layout_subtree_if_needed(window_width)?;
        container.layout_subtree_if_needed(window_width)
    }

    /// Mirrors `-[VLCLibraryHomeVideoCarouselLayoutTest frameForItem:]`.
    pub fn frame_for_item(&self, item: usize) -> VlcResult<LayoutRect> {
        let container = self.container.as_ref().ok_or(VlcError::NoObj)?;
        let path = IndexPath::for_item(item, 0);
        let attrs = container.layout.layout_attributes_for_item_at(path)?;
        Ok(attrs.frame)
    }

    /// Mirrors `-[VLCLibraryHomeVideoCarouselLayoutTest assertTwoRows]`.
    pub fn assert_two_rows(&self) -> VlcResult<()> {
        let container = self.container.as_ref().ok_or(VlcError::NoObj)?;
        let item_size = container.static_item_size();
        let interitem_spacing = container.layout.minimum_interitem_spacing;
        let line_spacing = container.layout.minimum_line_spacing;
        let expected_height = item_size.height * 2.0 + interitem_spacing;

        assert_approx_eq(
            container.scroll_view.content_bounds.height(),
            expected_height,
            "scrollView.contentView.bounds.height",
        )?;
        assert_approx_eq(
            container.layout.collection_view_content_size().height,
            expected_height,
            "collectionViewContentSize.height",
        )?;

        let first = self.frame_for_item(0)?;
        let second = self.frame_for_item(1)?;
        let third = self.frame_for_item(2)?;
        let fourth = self.frame_for_item(3)?;
        let fifth = self.frame_for_item(4)?;
        let first_column_x = container.layout.section_inset.left;

        assert_approx_eq(first.min_x(), first_column_x, "first.min_x")?;
        assert_approx_eq(first.min_x(), second.min_x(), "first.min_x == second.min_x")?;
        assert_approx_eq(
            (first.min_y() - second.min_y()).abs(),
            item_size.height + interitem_spacing,
            "|first.min_y - second.min_y|",
        )?;
        assert_approx_eq(
            third.min_x(),
            first.min_x() + item_size.width + line_spacing,
            "third.min_x",
        )?;
        assert_approx_eq(third.min_x(), fourth.min_x(), "third.min_x == fourth.min_x")?;
        assert_approx_eq(third.min_y(), first.min_y(), "third.min_y == first.min_y")?;
        assert_approx_eq(fourth.min_y(), second.min_y(), "fourth.min_y == second.min_y")?;
        assert_approx_eq(
            fifth.min_x(),
            third.min_x() + item_size.width + line_spacing,
            "fifth.min_x",
        )?;

        for index in 0..VLC_HOME_LAYOUT_TEST_ITEM_COUNT {
            let frame = self.frame_for_item(index)?;
            assert_approx_eq(frame.width(), item_size.width, "item frame width")?;
            assert_approx_eq(frame.height(), item_size.height, "item frame height")?;
            if frame.min_y() < 0.0 || frame.max_y() > expected_height {
                return Err(VlcError::Generic(format!(
                    "item {index} y bounds [{:.2}, {:.2}] outside [0.0, {:.2}]",
                    frame.min_y(),
                    frame.max_y(),
                    expected_height
                )));
            }
        }

        Ok(())
    }

    /// Mirrors `-[VLCLibraryHomeVideoCarouselLayoutTest testCarouselLayoutUpdatesWithRowCountAndWindowWidth]`.
    pub fn run_carousel_layout_updates_with_row_count_and_window_width(&mut self) -> VlcResult<()> {
        let initial_rows = self
            .container
            .as_ref()
            .ok_or(VlcError::NoObj)?
            .number_of_rows();
        if initial_rows != 1 {
            return Err(VlcError::Generic(format!(
                "expected initial number_of_rows == 1, got {initial_rows}"
            )));
        }

        self.reload_data()?;
        self.layout_container()?;

        {
            let container = self.container.as_ref().ok_or(VlcError::NoObj)?;
            assert_approx_eq(
                container.scroll_view.content_bounds.height(),
                container.item_height(),
                "1-row scrollView height",
            )?;
        }
        let item0 = self.frame_for_item(0)?;
        let item1 = self.frame_for_item(1)?;
        assert_approx_eq(item0.min_y(), item1.min_y(), "1-row item0.min_y == item1.min_y")?;
        if item1.min_x() <= item0.min_x() {
            return Err(VlcError::Generic(
                "expected item1.min_x > item0.min_x in 1-row layout".to_string(),
            ));
        }

        self.container
            .as_mut()
            .ok_or(VlcError::NoObj)?
            .set_number_of_rows(2);
        self.layout_container()?;
        self.assert_two_rows()?;

        let window_height = self
            .window
            .as_ref()
            .ok_or(VlcError::NoObj)?
            .content_bounds
            .height();
        for width in [520.0, 1200.0, 900.0] {
            self.window
                .as_mut()
                .ok_or(VlcError::NoObj)?
                .set_content_size(LayoutSize::new(width, window_height));
            self.layout_container()?;
            self.assert_two_rows()?;
        }

        self.container
            .as_mut()
            .ok_or(VlcError::NoObj)?
            .set_number_of_rows(1);
        self.layout_container()?;

        {
            let container = self.container.as_ref().ok_or(VlcError::NoObj)?;
            assert_approx_eq(
                container.scroll_view.content_bounds.height(),
                container.item_height(),
                "restored 1-row scrollView height",
            )?;
        }
        let item0_after = self.frame_for_item(0)?;
        let item1_after = self.frame_for_item(1)?;
        assert_approx_eq(
            item0_after.min_y(),
            item1_after.min_y(),
            "restored 1-row item0.min_y == item1.min_y",
        )?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_carousel_layout_updates_with_row_count_and_window_width() {
        let mut harness = HomeVideoCarouselLayoutTestHarness::new();
        harness.set_up();
        let result = harness.run_carousel_layout_updates_with_row_count_and_window_width();
        assert!(result.is_ok(), "carousel layout test failed: {result:?}");
        harness.tear_down();
        assert!(harness.container.is_none());
        assert!(harness.window.is_none());
    }

    #[test]
    fn test_carousel_constants_and_row_clamping() {
        assert_eq!(VLC_HOME_LAYOUT_TEST_ITEM_IDENTIFIER, "VLCHomeLayoutTestItem");
        assert_eq!(VLC_HOME_LAYOUT_TEST_ITEM_COUNT, 5);
        assert!((VLC_UI_UNITS_CAROUSEL_VIEW_ITEM_VIEW_HEIGHT - 180.0).abs() < 1e-9);
        assert!((VLC_UI_UNITS_CAROUSEL_VIEW_VIDEO_ITEM_VIEW_WIDTH - 320.0).abs() < 1e-9);

        let mut container = HomeCarouselContainerView::new();
        assert_eq!(container.number_of_rows(), 1);
        container.set_number_of_rows(0);
        assert_eq!(container.number_of_rows(), 1);
        container.set_item_height(200.0);
        assert!((container.height_constraint - 200.0).abs() < 1e-9);
        container.set_number_of_rows(2);
        assert!((container.height_constraint - 408.0).abs() < 1e-9);
    }

    #[test]
    fn test_item_lookup_bounds_and_vertical_layout() {
        let mut harness = HomeVideoCarouselLayoutTestHarness::new();
        harness.set_up();
        harness.reload_data().unwrap();
        harness.layout_container().unwrap();

        assert!(harness.frame_for_item(5).is_err());
        assert!(matches!(
            harness.item_for_represented_object_at(IndexPath::for_item(0, 0)),
            Ok(item) if item.identifier == VLC_HOME_LAYOUT_TEST_ITEM_IDENTIFIER
        ));
        assert!(harness
            .item_for_represented_object_at(IndexPath::for_item(0, 1))
            .is_err());

        let mut layout = CarouselCollectionViewFlowLayout::new();
        layout.scroll_direction = ScrollDirection::Vertical;
        layout.item_size = LayoutSize::new(100.0, 50.0);
        layout.minimum_interitem_spacing = 10.0;
        layout.minimum_line_spacing = 12.0;
        layout.section_inset = LayoutEdgeInsets::new(0.0, 8.0, 0.0, 8.0);
        layout.bounds = LayoutRect::new(0.0, 0.0, 230.0, 400.0);
        layout.item_count = 3;
        layout.prepare_layout().unwrap();

        let f0 = layout.layout_attributes_for_item_at(IndexPath::for_item(0, 0)).unwrap().frame;
        let f1 = layout.layout_attributes_for_item_at(IndexPath::for_item(1, 0)).unwrap().frame;
        let f2 = layout.layout_attributes_for_item_at(IndexPath::for_item(2, 0)).unwrap().frame;
        assert!((f0.min_y() - f1.min_y()).abs() < 1e-6);
        assert!((f1.min_x() - (f0.min_x() + 110.0)).abs() < 1e-6);
        assert!((f2.min_y() - (f0.min_y() + 62.0)).abs() < 1e-6);
    }

    #[test]
    fn test_scroll_button_visibility_and_empty_collection() {
        let mut harness = HomeVideoCarouselLayoutTestHarness::new();
        harness.set_up();
        harness.item_count = 0;
        harness.reload_data().unwrap();
        harness.layout_container().unwrap();

        let container = harness.container.as_ref().unwrap();
        assert!(container.left_button_hidden);
        assert!(container.right_button_hidden);
        assert!((container.layout.collection_view_content_size().width - 16.0).abs() < 1e-6);

        harness.item_count = VLC_HOME_LAYOUT_TEST_ITEM_COUNT;
        harness.reload_data().unwrap();
        harness.layout_container().unwrap();
        let container = harness.container.as_ref().unwrap();
        assert!(container.left_button_hidden);
        assert!(!container.right_button_hidden);
    }
}
