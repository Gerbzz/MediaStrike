//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewBaseCarouselContainerView.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/home-library/VLCLibraryHomeViewBaseCarouselContainerView.h`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later / GPL-2.0-or-later upstream provenance)
//!
//! Declares [`VlcLibraryHomeViewBaseCarouselContainerView`] (along with its
//! [`VlcLibraryHomeViewContainerView`] protocol trait, [`VlcLibraryCollectionViewDataSource`]
//! trait, and supporting AppKit/VLC view descriptors) mirroring the shared base
//! carousel container view interface for the macOS home library view.

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Objective-C runtime class name declared in `VLCLibraryHomeViewBaseCarouselContainerView.h`.
pub const VLC_LIBRARY_HOME_VIEW_BASE_CAROUSEL_CONTAINER_VIEW_CLASS: &str =
    "VLCLibraryHomeViewBaseCarouselContainerView";

/// Direct Objective-C superclass (`NSView`).
pub const VLC_LIBRARY_HOME_VIEW_BASE_CAROUSEL_CONTAINER_VIEW_SUPERCLASS: &str = "NSView";

/// Protocol conformed to by the container (`VLCLibraryHomeViewContainerView`).
pub const VLC_LIBRARY_HOME_VIEW_CONTAINER_PROTOCOL: &str = "VLCLibraryHomeViewContainerView";

/// Mirrors the `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` scope of the header.
pub const VLC_LIBRARY_HOME_VIEW_BASE_CAROUSEL_NONNULL_ASSUMED: bool = true;

/// Default carousel item height from `VLCUIUnits.carouselViewItemViewHeight`.
pub const VLC_CAROUSEL_DEFAULT_ITEM_HEIGHT: f64 = 180.0;

/// Default number of carousel rows configured during `setup`.
pub const VLC_CAROUSEL_DEFAULT_NUMBER_OF_ROWS: usize = 1;

/// Medium UI spacing (`VLCUIUnits.mediumSpacing`, 8 pt).
pub const VLC_CAROUSEL_MEDIUM_SPACING: f64 = 8.0;

/// Large UI spacing (`VLCUIUnits.largeSpacing`, 16 pt).
pub const VLC_CAROUSEL_LARGE_SPACING: f64 = 16.0;

/// Default item identifier registered on the carousel collection view.
pub const VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// Pure-Rust representation of `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CarouselSize {
    pub width: f64,
    pub height: f64,
}

impl CarouselSize {
    /// Creates a new [`CarouselSize`].
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Pure-Rust representation of `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CarouselEdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl CarouselEdgeInsets {
    /// Creates edge insets with explicit margins.
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }
}

/// Collection view scroll direction (`NSCollectionViewScrollDirection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CarouselScrollDirection {
    #[default]
    Horizontal,
    Vertical,
}

/// Pure-Rust representation of `NSLayoutConstraint` entries stored in
/// `constraintsWithSuperview`.
#[derive(Debug, Clone, PartialEq)]
pub struct CarouselLayoutConstraint {
    pub identifier: String,
    pub constant: f64,
    pub active: bool,
}

impl CarouselLayoutConstraint {
    /// Creates a new layout constraint descriptor.
    pub fn new(identifier: impl Into<String>, constant: f64, active: bool) -> Self {
        Self {
            identifier: identifier.into(),
            constant,
            active,
        }
    }
}

/// Minimal pure-Rust representation of AppKit's `NSButton`.
#[derive(Debug, Clone, PartialEq)]
pub struct CarouselButton {
    pub title: String,
    pub image_name: Option<String>,
    pub hidden: bool,
    pub action_selector: Option<String>,
    pub width: f64,
    pub height: f64,
}

impl Default for CarouselButton {
    fn default() -> Self {
        Self {
            title: String::new(),
            image_name: None,
            hidden: false,
            action_selector: None,
            width: 0.0,
            height: 0.0,
        }
    }
}

impl CarouselButton {
    /// Creates a carousel navigation button with an image name, action selector, and square size.
    pub fn navigation(
        image_name: impl Into<String>,
        action_selector: impl Into<String>,
        size: f64,
    ) -> Self {
        Self {
            title: String::new(),
            image_name: Some(image_name.into()),
            hidden: true,
            action_selector: Some(action_selector.into()),
            width: size,
            height: size,
        }
    }
}

/// Minimal pure-Rust representation of `NSNotification`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CarouselNotification {
    pub name: String,
    pub object_id: Option<String>,
}

impl CarouselNotification {
    /// Creates a new [`CarouselNotification`].
    pub fn new(name: impl Into<String>, object_id: Option<impl Into<String>>) -> Self {
        Self {
            name: name.into(),
            object_id: object_id.map(Into::into),
        }
    }
}

/// Pure-Rust representation of `VLCLibraryHomeViewSectionHeaderView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewSectionHeaderView {
    pub title: String,
    pub item_count: usize,
    pub navigable: bool,
    pub library_button: CarouselButton,
}

impl Default for VlcLibraryHomeViewSectionHeaderView {
    fn default() -> Self {
        Self {
            title: String::new(),
            item_count: 0,
            navigable: true,
            library_button: CarouselButton::default(),
        }
    }
}

/// Pure-Rust representation of `VLCSubScrollView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcSubScrollView {
    pub scroll_self: bool,
    pub scroll_parent_y: bool,
    pub force_hide_vertical_scroller: bool,
    pub force_hide_horizontal_scroller: bool,
    pub automatically_adjusts_content_insets: bool,
    pub draws_background: bool,
    pub height_constraint: Option<f64>,
}

impl Default for VlcSubScrollView {
    fn default() -> Self {
        Self {
            scroll_self: true,
            scroll_parent_y: true,
            force_hide_vertical_scroller: true,
            force_hide_horizontal_scroller: true,
            automatically_adjusts_content_insets: true,
            draws_background: false,
            height_constraint: None,
        }
    }
}

/// Pure-Rust representation of `VLCLibraryCollectionViewFlowLayout`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionViewFlowLayout {
    pub scroll_direction: CarouselScrollDirection,
    pub section_inset: CarouselEdgeInsets,
    pub minimum_line_spacing: f64,
    pub minimum_interitem_spacing: f64,
    pub invalidated_count: u64,
}

impl Default for VlcLibraryCollectionViewFlowLayout {
    fn default() -> Self {
        Self {
            scroll_direction: CarouselScrollDirection::Horizontal,
            section_inset: CarouselEdgeInsets::new(
                0.0,
                VLC_CAROUSEL_MEDIUM_SPACING,
                0.0,
                VLC_CAROUSEL_MEDIUM_SPACING,
            ),
            minimum_line_spacing: VLC_CAROUSEL_MEDIUM_SPACING,
            minimum_interitem_spacing: VLC_CAROUSEL_MEDIUM_SPACING,
            invalidated_count: 0,
        }
    }
}

impl VlcLibraryCollectionViewFlowLayout {
    /// Marks the flow layout as invalidated (`invalidateLayout`).
    pub fn invalidate_layout(&mut self) {
        self.invalidated_count = self.invalidated_count.saturating_add(1);
    }
}

/// Pure-Rust representation of `VLCLibraryCollectionViewDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionViewDelegate {
    pub dynamic_item_sizing: bool,
    pub static_item_size: CarouselSize,
}

impl Default for VlcLibraryCollectionViewDelegate {
    fn default() -> Self {
        Self {
            dynamic_item_sizing: false,
            static_item_size: CarouselSize::new(
                VLC_CAROUSEL_DEFAULT_ITEM_HEIGHT,
                VLC_CAROUSEL_DEFAULT_ITEM_HEIGHT,
            ),
        }
    }
}

/// Pure-Rust representation of `VLCLibraryCarouselView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCarouselView {
    pub selectable: bool,
    pub posts_frame_changed_notifications: bool,
    pub registered_item_identifiers: Vec<String>,
    pub item_count: usize,
    pub visible_capacity: usize,
    pub current_index: usize,
}

impl Default for VlcLibraryCarouselView {
    fn default() -> Self {
        Self {
            selectable: false,
            posts_frame_changed_notifications: true,
            registered_item_identifiers: vec![
                VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER.to_string(),
            ],
            item_count: 0,
            visible_capacity: 1,
            current_index: 0,
        }
    }
}

impl VlcLibraryCarouselView {
    /// Creates a new [`VlcLibraryCarouselView`] with default carousel settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Updates the total item count and clamps `current_index` to valid scroll bounds.
    pub fn set_item_count(&mut self, item_count: usize) {
        self.item_count = item_count;
        let max_index = self.max_scroll_index();
        if self.current_index > max_index {
            self.current_index = max_index;
        }
    }

    /// Updates the visible item slot capacity (clamped to at least `1`).
    pub fn set_visible_capacity(&mut self, visible_capacity: usize) {
        self.visible_capacity = visible_capacity.max(1);
        let max_index = self.max_scroll_index();
        if self.current_index > max_index {
            self.current_index = max_index;
        }
    }

    /// Returns whether the carousel can scroll backward (`canScrollBackward`).
    pub fn can_scroll_backward(&self) -> bool {
        self.current_index > 0
    }

    /// Returns whether the carousel can scroll forward (`canScrollForward`).
    pub fn can_scroll_forward(&self) -> bool {
        self.current_index < self.max_scroll_index()
    }

    /// Scrolls by one item forward or backward (`scrollByOneItemForward:`).
    pub fn scroll_by_one_item_forward(&mut self, forward: bool) -> bool {
        if forward {
            if !self.can_scroll_forward() {
                return false;
            }
            self.current_index += 1;
            true
        } else {
            if !self.can_scroll_backward() {
                return false;
            }
            self.current_index -= 1;
            true
        }
    }

    fn max_scroll_index(&self) -> usize {
        self.item_count.saturating_sub(self.visible_capacity.max(1))
    }
}

/// Protocol trait mirroring `VLCLibraryCollectionViewDataSource`.
pub trait VlcLibraryCollectionViewDataSource: fmt::Debug + Send + Sync {
    /// Connects the data source to its backing library notifications (`connect`).
    fn connect(&mut self);

    /// Disconnects the data source from its backing library notifications (`disconnect`).
    fn disconnect(&mut self);

    /// Reloads items from the underlying library model (`reloadData`).
    fn reload_data(&mut self);

    /// Returns the number of items in `section` (`collectionView:numberOfItemsInSection:`).
    fn number_of_items_in_section(&self, section: usize) -> usize;

    /// Returns whether the data source is currently connected.
    fn is_connected(&self) -> bool {
        false
    }
}

/// Protocol trait mirroring `@protocol VLCLibraryHomeViewContainerView <NSObject>`.
pub trait VlcLibraryHomeViewContainerView {
    /// Constraints linking this container to its superview (`constraintsWithSuperview`).
    fn constraints_with_superview(&self) -> &[CarouselLayoutConstraint];

    /// Updates `constraintsWithSuperview`.
    fn set_constraints_with_superview(&mut self, constraints: Vec<CarouselLayoutConstraint>);

    /// Connects the container view and its data source (`connect`).
    fn connect(&mut self);

    /// Disconnects the container view and its data source (`disconnect`).
    fn disconnect(&mut self);
}

/// Subclass customization hooks declared by `VLCLibraryHomeViewBaseCarouselContainerView.h`.
pub trait VlcLibraryHomeViewBaseCarouselContainerSubclass {
    /// Provides and attaches the subclass-specific data source (`setupDataSource`).
    fn setup_data_source(&mut self, container: &mut VlcLibraryHomeViewBaseCarouselContainerView);

    /// Handles the header library button action (`openLibrary:`).
    fn open_library(
        &mut self,
        container: &VlcLibraryHomeViewBaseCarouselContainerView,
    ) -> VlcResult<()>;

    /// Creates the collection view used by shared carousel setup (`newCollectionView`).
    fn new_collection_view(&self) -> VlcLibraryCarouselView {
        VlcLibraryCarouselView::new()
    }

    /// Optional notification name broadcast by the data source when its items change
    /// (`displayedCollectionChangedNotification`).
    fn displayed_collection_changed_notification(&self) -> Option<&'static str> {
        None
    }
}

/// Pure-Rust representation of
/// `@interface VLCLibraryHomeViewBaseCarouselContainerView : NSView<VLCLibraryHomeViewContainerView>`.
#[derive(Debug, Clone)]
pub struct VlcLibraryHomeViewBaseCarouselContainerView {
    constraints_with_superview: Vec<CarouselLayoutConstraint>,
    header_view: VlcLibraryHomeViewSectionHeaderView,
    scroll_view: VlcSubScrollView,
    collection_view: VlcLibraryCarouselView,
    collection_view_delegate: VlcLibraryCollectionViewDelegate,
    collection_view_layout: VlcLibraryCollectionViewFlowLayout,
    left_button: CarouselButton,
    right_button: CarouselButton,
    data_source: Option<Arc<Mutex<dyn VlcLibraryCollectionViewDataSource + Send + Sync>>>,
    displayed_collection_changed_notification: Option<String>,
    item_height: f64,
    number_of_rows: usize,
    is_setup: bool,
    is_connected: bool,
    observed_notification: Option<String>,
}

/// Exact-case upstream type alias for `VLCLibraryHomeViewBaseCarouselContainerView`.
#[allow(non_camel_case_types)]
pub type VLCLibraryHomeViewBaseCarouselContainerView = VlcLibraryHomeViewBaseCarouselContainerView;

impl Default for VlcLibraryHomeViewBaseCarouselContainerView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewBaseCarouselContainerView {
    /// Creates and sets up a new [`VlcLibraryHomeViewBaseCarouselContainerView`].
    pub fn new() -> Self {
        let mut instance = Self {
            constraints_with_superview: Vec::new(),
            header_view: VlcLibraryHomeViewSectionHeaderView::default(),
            scroll_view: VlcSubScrollView::default(),
            collection_view: VlcLibraryCarouselView::default(),
            collection_view_delegate: VlcLibraryCollectionViewDelegate::default(),
            collection_view_layout: VlcLibraryCollectionViewFlowLayout::default(),
            left_button: CarouselButton::navigation(
                "NSGoLeftTemplate",
                "scrollLeft:",
                VLC_CAROUSEL_LARGE_SPACING,
            ),
            right_button: CarouselButton::navigation(
                "NSGoRightTemplate",
                "scrollRight:",
                VLC_CAROUSEL_LARGE_SPACING,
            ),
            data_source: None,
            displayed_collection_changed_notification: None,
            item_height: VLC_CAROUSEL_DEFAULT_ITEM_HEIGHT,
            number_of_rows: VLC_CAROUSEL_DEFAULT_NUMBER_OF_ROWS,
            is_setup: false,
            is_connected: false,
            observed_notification: None,
        };
        instance.setup();
        instance
    }

    /// Runs the shared carousel container setup (`- (void)setup`):
    /// builds the view hierarchy, initializes the data source if unset,
    /// wires the header button, and connects observers.
    pub fn setup(&mut self) {
        self.setup_view();
        if self.data_source.is_none() {
            self.setup_data_source();
        }
        self.setup_header();
        self.connect();
    }

    /// Runs setup with a concrete subclass provider supplying data source,
    /// custom collection view, and notification name.
    pub fn setup_with_subclass<S: VlcLibraryHomeViewBaseCarouselContainerSubclass>(
        &mut self,
        subclass: &mut S,
    ) {
        if !self.is_setup {
            self.collection_view = subclass.new_collection_view();
            self.setup_view();
        }
        self.displayed_collection_changed_notification = subclass
            .displayed_collection_changed_notification()
            .map(str::to_string);
        if self.data_source.is_none() {
            subclass.setup_data_source(self);
        }
        self.setup_header();
        self.connect();
    }

    /// Base data-source hook (`- (void)setupDataSource`). Subclasses override to assign `data_source`.
    pub fn setup_data_source(&mut self) {}

    /// Configures the section header's library button target/action (`- (void)setupHeader`).
    pub fn setup_header(&mut self) {
        self.header_view.library_button.action_selector = Some("openLibrary:".to_string());
    }

    /// Base `openLibrary:` handler (`- (void)openLibrary:(id)sender`).
    ///
    /// Upstream calls `[self doesNotRecognizeSelector:_cmd]`, requiring subclasses to override.
    pub fn open_library(&self, _sender: Option<&str>) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "openLibrary: must be implemented by a VLCLibraryHomeViewBaseCarouselContainerView subclass"
                .to_string(),
        ))
    }

    /// Creates the collection view configured by the shared carousel setup (`- (VLCLibraryCarouselView *)newCollectionView`).
    pub fn new_collection_view(&self) -> VlcLibraryCarouselView {
        VlcLibraryCarouselView::new()
    }

    /// Reloads the attached data source (`- (void)reloadData`).
    pub fn reload_data(&mut self) -> VlcResult<()> {
        let Some(ds_arc) = self.data_source.as_ref() else {
            return Ok(());
        };
        let mut ds = ds_arc
            .lock()
            .map_err(|_| VlcError::Generic("carousel data source lock poisoned".to_string()))?;
        ds.reload_data();
        Ok(())
    }

    /// Handles `displayedCollectionChanged:` notifications by syncing the section header
    /// item count, collection view item count, and navigation button visibility.
    pub fn displayed_collection_changed(&mut self, _notification: Option<&CarouselNotification>) {
        let count = self
            .data_source
            .as_ref()
            .and_then(|ds_arc| ds_arc.lock().ok())
            .map(|ds| ds.number_of_items_in_section(0))
            .unwrap_or(0);
        self.header_view.item_count = count;
        self.collection_view.set_item_count(count);
        self.update_carousel_button_visibility();
    }

    /// Returns the section header view (`@property (readonly) VLCLibraryHomeViewSectionHeaderView *headerView`).
    pub fn header_view(&self) -> &VlcLibraryHomeViewSectionHeaderView {
        &self.header_view
    }

    /// Returns a mutable reference to the section header view.
    pub fn header_view_mut(&mut self) -> &mut VlcLibraryHomeViewSectionHeaderView {
        &mut self.header_view
    }

    /// Returns the sub-scroll view (`@property (readonly) VLCSubScrollView *scrollView`).
    pub fn scroll_view(&self) -> &VlcSubScrollView {
        &self.scroll_view
    }

    /// Returns the carousel collection view (`@property (readonly) VLCLibraryCarouselView *collectionView`).
    pub fn collection_view(&self) -> &VlcLibraryCarouselView {
        &self.collection_view
    }

    /// Returns a mutable reference to the carousel collection view.
    pub fn collection_view_mut(&mut self) -> &mut VlcLibraryCarouselView {
        &mut self.collection_view
    }

    /// Returns the collection view delegate (`@property (readonly) VLCLibraryCollectionViewDelegate *collectionViewDelegate`).
    pub fn collection_view_delegate(&self) -> &VlcLibraryCollectionViewDelegate {
        &self.collection_view_delegate
    }

    /// Returns the collection view flow layout (`@property (readonly) VLCLibraryCollectionViewFlowLayout *collectionViewLayout`).
    pub fn collection_view_layout(&self) -> &VlcLibraryCollectionViewFlowLayout {
        &self.collection_view_layout
    }

    /// Returns the left scroll button (`@property (readonly) NSButton *leftButton`).
    pub fn left_button(&self) -> &CarouselButton {
        &self.left_button
    }

    /// Returns the right scroll button (`@property (readonly) NSButton *rightButton`).
    pub fn right_button(&self) -> &CarouselButton {
        &self.right_button
    }

    /// Returns the attached data source (`@property (readonly) NSObject<VLCLibraryCollectionViewDataSource> *dataSource`).
    pub fn data_source(
        &self,
    ) -> Option<&Arc<Mutex<dyn VlcLibraryCollectionViewDataSource + Send + Sync>>> {
        self.data_source.as_ref()
    }

    /// Attaches or clears the carousel data source.
    pub fn set_data_source(
        &mut self,
        data_source: Option<Arc<Mutex<dyn VlcLibraryCollectionViewDataSource + Send + Sync>>>,
    ) {
        self.data_source = data_source;
    }

    /// Returns the notification name observed for collection updates
    /// (`@property (readonly, nullable) NSNotificationName displayedCollectionChangedNotification`).
    pub fn displayed_collection_changed_notification(&self) -> Option<&str> {
        self.displayed_collection_changed_notification.as_deref()
    }

    /// Sets the notification name observed for collection updates.
    pub fn set_displayed_collection_changed_notification(
        &mut self,
        notification_name: Option<impl Into<String>>,
    ) {
        self.displayed_collection_changed_notification = notification_name.map(Into::into);
    }

    /// Returns the configured item height (`@property (readwrite, nonatomic) CGFloat itemHeight`).
    pub const fn item_height(&self) -> f64 {
        self.item_height
    }

    /// Updates `itemHeight`, synchronizes `collectionViewDelegate.staticItemSize.height`,
    /// and recalculates the carousel scroll view height.
    pub fn set_item_height(&mut self, item_height: f64) {
        if !item_height.is_finite() || item_height < 0.0 || item_height == self.item_height {
            return;
        }
        self.item_height = item_height;
        self.collection_view_delegate.static_item_size = CarouselSize::new(
            self.collection_view_delegate.static_item_size.width,
            item_height,
        );
        self.update_carousel_view_height();
    }

    /// Returns the configured row count (`@property (readwrite, nonatomic) NSUInteger numberOfRows`).
    pub const fn number_of_rows(&self) -> usize {
        self.number_of_rows
    }

    /// Updates `numberOfRows` (clamped to at least `1`) and recalculates the carousel height.
    pub fn set_number_of_rows(&mut self, number_of_rows: usize) {
        self.number_of_rows = number_of_rows.max(1);
        self.update_carousel_view_height();
    }

    /// Returns whether the container is currently connected to its data source.
    pub const fn is_connected(&self) -> bool {
        self.is_connected
    }

    /// Returns the notification name currently registered for observation while connected.
    pub fn observed_notification(&self) -> Option<&str> {
        self.observed_notification.as_deref()
    }

    /// Scrolls one item backward (`scrollLeft:`) and refreshes navigation button visibility.
    pub fn scroll_left(&mut self) -> bool {
        let moved = self.collection_view.scroll_by_one_item_forward(false);
        self.update_carousel_button_visibility();
        moved
    }

    /// Scrolls one item forward (`scrollRight:`) and refreshes navigation button visibility.
    pub fn scroll_right(&mut self) -> bool {
        let moved = self.collection_view.scroll_by_one_item_forward(true);
        self.update_carousel_button_visibility();
        moved
    }

    /// Recomputes `scroll_view.height_constraint` and invalidates the flow layout.
    pub fn update_carousel_view_height(&mut self) {
        let rows = self.number_of_rows.max(1);
        let height = (rows as f64) * self.item_height
            + ((rows - 1) as f64) * self.collection_view_layout.minimum_interitem_spacing;
        self.scroll_view.height_constraint = Some(height);
        self.collection_view_layout.invalidate_layout();
    }

    /// Updates `left_button.hidden` and `right_button.hidden` from collection scroll capability.
    pub fn update_carousel_button_visibility(&mut self) {
        self.left_button.hidden = !self.collection_view.can_scroll_backward();
        self.right_button.hidden = !self.collection_view.can_scroll_forward();
    }

    fn setup_view(&mut self) {
        if self.is_setup {
            return;
        }
        self.is_setup = true;

        self.collection_view_layout.scroll_direction = CarouselScrollDirection::Horizontal;
        self.collection_view_layout.section_inset = CarouselEdgeInsets::new(
            0.0,
            VLC_CAROUSEL_MEDIUM_SPACING,
            0.0,
            VLC_CAROUSEL_MEDIUM_SPACING,
        );
        self.collection_view_layout.minimum_line_spacing = VLC_CAROUSEL_MEDIUM_SPACING;
        self.collection_view_layout.minimum_interitem_spacing = VLC_CAROUSEL_MEDIUM_SPACING;

        self.collection_view.posts_frame_changed_notifications = true;
        self.collection_view.selectable = false;

        self.collection_view_delegate.dynamic_item_sizing = false;
        self.collection_view_delegate.static_item_size =
            CarouselSize::new(self.item_height, self.item_height);

        self.scroll_view.scroll_self = true;
        self.scroll_view.scroll_parent_y = true;
        self.scroll_view.force_hide_vertical_scroller = true;
        self.scroll_view.force_hide_horizontal_scroller = true;
        self.scroll_view.automatically_adjusts_content_insets = true;
        self.scroll_view.draws_background = false;

        self.item_height = VLC_CAROUSEL_DEFAULT_ITEM_HEIGHT;
        self.number_of_rows = VLC_CAROUSEL_DEFAULT_NUMBER_OF_ROWS;
        self.update_carousel_view_height();
        self.update_carousel_button_visibility();
    }
}

impl VlcLibraryHomeViewContainerView for VlcLibraryHomeViewBaseCarouselContainerView {
    fn constraints_with_superview(&self) -> &[CarouselLayoutConstraint] {
        &self.constraints_with_superview
    }

    fn set_constraints_with_superview(&mut self, constraints: Vec<CarouselLayoutConstraint>) {
        self.constraints_with_superview = constraints;
    }

    fn connect(&mut self) {
        if self.data_source.is_none() {
            return;
        }
        self.disconnect();
        self.observed_notification = self.displayed_collection_changed_notification.clone();
        if let Some(ds_arc) = self.data_source.as_ref() {
            if let Ok(mut ds) = ds_arc.lock() {
                ds.connect();
            }
        }
        self.is_connected = true;
        self.displayed_collection_changed(None);
    }

    fn disconnect(&mut self) {
        self.observed_notification = None;
        if let Some(ds_arc) = self.data_source.as_ref() {
            if let Ok(mut ds) = ds_arc.lock() {
                ds.disconnect();
            }
        }
        self.is_connected = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockCarouselDataSource {
        items: usize,
        connected: bool,
        reload_calls: usize,
    }

    impl VlcLibraryCollectionViewDataSource for MockCarouselDataSource {
        fn connect(&mut self) {
            self.connected = true;
        }

        fn disconnect(&mut self) {
            self.connected = false;
        }

        fn reload_data(&mut self) {
            self.reload_calls += 1;
        }

        fn number_of_items_in_section(&self, section: usize) -> usize {
            if section == 0 { self.items } else { 0 }
        }

        fn is_connected(&self) -> bool {
            self.connected
        }
    }

    #[test]
    fn header_metadata_and_defaults_match_upstream() {
        assert_eq!(
            VLC_LIBRARY_HOME_VIEW_BASE_CAROUSEL_CONTAINER_VIEW_CLASS,
            "VLCLibraryHomeViewBaseCarouselContainerView"
        );
        assert_eq!(
            VLC_LIBRARY_HOME_VIEW_BASE_CAROUSEL_CONTAINER_VIEW_SUPERCLASS,
            "NSView"
        );
        assert_eq!(
            VLC_LIBRARY_HOME_VIEW_CONTAINER_PROTOCOL,
            "VLCLibraryHomeViewContainerView"
        );
        assert!(VLC_LIBRARY_HOME_VIEW_BASE_CAROUSEL_NONNULL_ASSUMED);

        let view = VLCLibraryHomeViewBaseCarouselContainerView::new();
        assert_eq!(view.item_height(), VLC_CAROUSEL_DEFAULT_ITEM_HEIGHT);
        assert_eq!(view.number_of_rows(), VLC_CAROUSEL_DEFAULT_NUMBER_OF_ROWS);
        assert_eq!(
            view.collection_view_layout().scroll_direction,
            CarouselScrollDirection::Horizontal
        );
        assert_eq!(
            view.header_view().library_button.action_selector.as_deref(),
            Some("openLibrary:")
        );
        assert_eq!(view.left_button().width, VLC_CAROUSEL_LARGE_SPACING);
        assert_eq!(view.right_button().height, VLC_CAROUSEL_LARGE_SPACING);
        assert!(view.left_button().hidden);
        assert!(view.right_button().hidden);
    }

    #[test]
    fn item_height_and_number_of_rows_update_carousel_height() {
        let mut view = VlcLibraryHomeViewBaseCarouselContainerView::new();
        assert_eq!(view.scroll_view().height_constraint, Some(180.0));

        view.set_number_of_rows(0);
        assert_eq!(view.number_of_rows(), 1);

        view.set_number_of_rows(2);
        assert_eq!(view.number_of_rows(), 2);
        assert_eq!(view.scroll_view().height_constraint, Some(368.0));

        view.set_item_height(220.0);
        assert_eq!(view.item_height(), 220.0);
        assert_eq!(view.collection_view_delegate().static_item_size.height, 220.0);
        assert_eq!(view.scroll_view().height_constraint, Some(448.0));

        // Non-finite or negative heights are ignored safely.
        view.set_item_height(-10.0);
        view.set_item_height(f64::NAN);
        assert_eq!(view.item_height(), 220.0);
    }

    #[test]
    fn connect_reload_and_scrolling_sync_header_and_buttons() {
        let ds = Arc::new(Mutex::new(MockCarouselDataSource {
            items: 3,
            connected: false,
            reload_calls: 0,
        }));

        let mut view = VlcLibraryHomeViewBaseCarouselContainerView::new();
        view.collection_view_mut().set_visible_capacity(2);
        view.set_displayed_collection_changed_notification(Some(
            "VLCLibraryHomeViewCollectionChanged",
        ));
        view.set_data_source(Some(ds.clone()));
        view.connect();

        assert!(view.is_connected());
        assert_eq!(
            view.observed_notification(),
            Some("VLCLibraryHomeViewCollectionChanged")
        );
        assert_eq!(view.header_view().item_count, 3);
        assert!(view.left_button().hidden);
        assert!(!view.right_button().hidden);

        assert!(view.reload_data().is_ok());
        assert_eq!(ds.lock().expect("lock").reload_calls, 1);
        assert!(ds.lock().expect("lock").is_connected());

        assert!(view.scroll_right());
        assert!(!view.left_button().hidden);
        assert!(view.right_button().hidden);

        assert!(view.scroll_left());
        assert!(view.left_button().hidden);
        assert!(!view.right_button().hidden);

        view.disconnect();
        assert!(!view.is_connected());
        assert_eq!(view.observed_notification(), None);
        assert!(!ds.lock().expect("lock").is_connected());
    }

    #[test]
    fn base_open_library_returns_unsupported_and_constraints_roundtrip() {
        let mut view = VlcLibraryHomeViewBaseCarouselContainerView::new();
        assert!(matches!(
            view.open_library(None),
            Err(VlcError::Unsupported(_))
        ));

        let fresh = view.new_collection_view();
        assert_eq!(fresh.item_count, 0);
        assert!(!fresh.selectable);

        view.set_constraints_with_superview(vec![CarouselLayoutConstraint::new(
            "leadingAnchor",
            0.0,
            true,
        )]);
        assert_eq!(view.constraints_with_superview().len(), 1);
        assert_eq!(
            view.constraints_with_superview()[0].identifier,
            "leadingAnchor"
        );
    }
}
