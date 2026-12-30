//! Pure-Rust port of `modules/gui/macosx/library/home-library/VLCLibraryHomeViewBaseCarouselContainerView.m`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/gui/macosx/library/home-library/VLCLibraryHomeViewBaseCarouselContainerView.m`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with VLC macOS interface module licensing;
//!   see upstream COPYING / COPYING.LIB for LGPL-2.1-or-later / GPL-2.0-or-later terms).

use std::collections::BTreeSet;

use crate::prelude::{VlcError, VlcResult};

/// Default medium spacing from `VLCUIUnits.mediumSpacing` (8 pt).
pub const MEDIUM_SPACING: f64 = 8.0;
/// Default large spacing from `VLCUIUnits.largeSpacing` (16 pt).
pub const LARGE_SPACING: f64 = 16.0;
/// Left section inset from `VLCUIUnits.collectionViewSectionInsets.left` (16 pt).
pub const COLLECTION_VIEW_SECTION_INSET_LEFT: f64 = 16.0;
/// Default carousel item height from `VLCUIUnits.carouselViewItemViewHeight` (180 pt).
pub const CAROUSEL_VIEW_ITEM_VIEW_HEIGHT: f64 = 180.0;

/// Reuse identifier registered for carousel items (`VLCLibraryCarouselCollectionViewItemIdentifier`).
pub const CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// AppKit notification posted when the scroll clip view bounds change.
pub const NS_VIEW_BOUNDS_DID_CHANGE_NOTIFICATION: &str = "NSViewBoundsDidChangeNotification";
/// AppKit notification posted when the collection view frame changes.
pub const NS_VIEW_FRAME_DID_CHANGE_NOTIFICATION: &str = "NSViewFrameDidChangeNotification";
/// Template image name for the backward carousel navigation button.
pub const NS_IMAGE_NAME_GO_LEFT_TEMPLATE: &str = "NSGoLeftTemplate";
/// Template image name for the forward carousel navigation button.
pub const NS_IMAGE_NAME_GO_RIGHT_TEMPLATE: &str = "NSGoRightTemplate";

/// 2D size in points (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    /// Creates a new `Size` (`NSMakeSize`).
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Edge insets in points (`NSEdgeInsets`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    /// Creates `EdgeInsets` (`NSEdgeInsetsMake`).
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
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ScrollDirection {
    #[default]
    Vertical,
    Horizontal,
}

/// Button bezel style (`NSBezelStyle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ButtonBezelStyle {
    #[default]
    Circular,
    Glass,
}

/// Control border shape (`NSControlBorderShape`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ControlBorderShape {
    #[default]
    Automatic,
    Circle,
}

/// Symbolic Auto Layout anchor identifier used by container constraints.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutAnchor {
    ContainerLeading,
    ContainerTrailing,
    ContainerTop,
    ContainerBottom,
    ContainerSafeLeading,
    ContainerSafeTrailing,
    HeaderLeading,
    HeaderTrailing,
    HeaderTop,
    HeaderBottom,
    ScrollLeading,
    ScrollTrailing,
    ScrollTop,
    ScrollBottom,
    ScrollCenterY,
    ScrollHeight,
    LeftButtonLeading,
    LeftButtonCenterY,
    LeftButtonWidth,
    LeftButtonHeight,
    RightButtonTrailing,
    RightButtonCenterY,
    RightButtonWidth,
    RightButtonHeight,
}

/// Activated Auto Layout constraint (`NSLayoutConstraint`).
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub first_anchor: LayoutAnchor,
    pub second_anchor: Option<LayoutAnchor>,
    pub constant: f64,
    pub active: bool,
}

impl LayoutConstraint {
    /// Creates an anchor-to-anchor equality constraint with a constant offset.
    pub const fn equal_to_anchor(
        first_anchor: LayoutAnchor,
        second_anchor: LayoutAnchor,
        constant: f64,
    ) -> Self {
        Self {
            first_anchor,
            second_anchor: Some(second_anchor),
            constant,
            active: true,
        }
    }

    /// Creates a constant dimension constraint (`constraintEqualToConstant:`).
    pub const fn equal_to_constant(first_anchor: LayoutAnchor, constant: f64) -> Self {
        Self {
            first_anchor,
            second_anchor: None,
            constant,
            active: true,
        }
    }
}

/// Notification observer target (`NSNotificationCenter` entry).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum NotificationSource {
    ScrollClipView,
    CollectionView,
    DataSource,
}

/// Registered notification observer (`NSNotificationCenter`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct NotificationObserver {
    pub name: String,
    pub selector: String,
    pub source: NotificationSource,
}

/// Navigation or library header button (`NSButton`).
#[derive(Debug, Clone, PartialEq)]
pub struct CarouselButton {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub image_name: Option<String>,
    pub action: Option<String>,
    pub hidden: bool,
    pub bordered: bool,
    pub bezel_style: ButtonBezelStyle,
    pub border_shape: ControlBorderShape,
}

impl Default for CarouselButton {
    fn default() -> Self {
        Self {
            translates_autoresizing_mask_into_constraints: true,
            image_name: None,
            action: None,
            hidden: false,
            bordered: false,
            bezel_style: ButtonBezelStyle::Circular,
            border_shape: ControlBorderShape::Automatic,
        }
    }
}

/// Section header view (`VLCLibraryHomeViewSectionHeaderView`).
#[derive(Debug, Clone, PartialEq)]
pub struct SectionHeaderView {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub title: String,
    pub item_count: usize,
    pub navigable: bool,
    pub library_button: CarouselButton,
}

impl Default for SectionHeaderView {
    fn default() -> Self {
        Self {
            translates_autoresizing_mask_into_constraints: true,
            title: String::new(),
            item_count: 0,
            navigable: true,
            library_button: CarouselButton::default(),
        }
    }
}

/// Flow layout configuration (`VLCLibraryCollectionViewFlowLayout`).
#[derive(Debug, Clone, PartialEq)]
pub struct CollectionViewFlowLayout {
    pub scroll_direction: ScrollDirection,
    pub section_inset: EdgeInsets,
    pub minimum_line_spacing: f64,
    pub minimum_interitem_spacing: f64,
    pub invalidation_count: usize,
}

impl Default for CollectionViewFlowLayout {
    fn default() -> Self {
        Self {
            scroll_direction: ScrollDirection::Vertical,
            section_inset: EdgeInsets::default(),
            minimum_line_spacing: 0.0,
            minimum_interitem_spacing: 0.0,
            invalidation_count: 0,
        }
    }
}

impl CollectionViewFlowLayout {
    /// Marks the layout as invalidated (`invalidateLayout`).
    pub fn invalidate_layout(&mut self) {
        self.invalidation_count = self.invalidation_count.saturating_add(1);
    }
}

/// Collection view delegate (`VLCLibraryCollectionViewDelegate`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CollectionViewDelegate {
    pub dynamic_item_sizing: bool,
    pub static_item_size: Size,
}

/// Embedded horizontal scroll view (`VLCSubScrollView`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubScrollView {
    pub scroll_self: bool,
    pub scroll_parent_y: bool,
    pub force_hide_vertical_scroller: bool,
    pub force_hide_horizontal_scroller: bool,
    pub automatically_adjusts_content_insets: bool,
    pub draws_background: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub content_view_posts_bounds_changed_notifications: bool,
}

impl Default for SubScrollView {
    fn default() -> Self {
        Self {
            scroll_self: false,
            scroll_parent_y: false,
            force_hide_vertical_scroller: false,
            force_hide_horizontal_scroller: false,
            automatically_adjusts_content_insets: false,
            draws_background: true,
            translates_autoresizing_mask_into_constraints: true,
            content_view_posts_bounds_changed_notifications: false,
        }
    }
}

/// Carousel collection view (`VLCLibraryCarouselView`).
#[derive(Debug, Clone, PartialEq)]
pub struct CarouselCollectionView {
    pub posts_frame_changed_notifications: bool,
    pub selectable: bool,
    pub registered_item_identifiers: Vec<String>,
    pub item_count: usize,
    pub visible_item_capacity: usize,
    pub scroll_index: usize,
}

impl Default for CarouselCollectionView {
    fn default() -> Self {
        Self {
            posts_frame_changed_notifications: false,
            selectable: true,
            registered_item_identifiers: Vec::new(),
            item_count: 0,
            visible_item_capacity: 1,
            scroll_index: 0,
        }
    }
}

impl CarouselCollectionView {
    /// Registers a collection view item class identifier.
    pub fn register_item_identifier(&mut self, identifier: impl Into<String>) {
        let id = identifier.into();
        if !self.registered_item_identifiers.contains(&id) {
            self.registered_item_identifiers.push(id);
        }
    }

    /// Maximum leading item index given `item_count` and `visible_item_capacity`.
    pub fn max_scroll_index(&self) -> usize {
        self.item_count.saturating_sub(self.visible_item_capacity.max(1))
    }

    /// Returns whether the carousel can scroll backward (`canScrollBackward`).
    pub fn can_scroll_backward(&self) -> bool {
        self.scroll_index > 0
    }

    /// Returns whether the carousel can scroll forward (`canScrollForward`).
    pub fn can_scroll_forward(&self) -> bool {
        self.scroll_index < self.max_scroll_index()
    }

    /// Scrolls by one item forward or backward (`scrollByOneItemForward:`).
    pub fn scroll_by_one_item_forward(&mut self, forward: bool) {
        if forward {
            let max_idx = self.max_scroll_index();
            if self.scroll_index < max_idx {
                self.scroll_index += 1;
            }
        } else {
            self.scroll_index = self.scroll_index.saturating_sub(1);
        }
    }
}

/// Protocol equivalent of `VLCLibraryCollectionViewDataSource`.
pub trait LibraryCollectionViewDataSource {
    /// Reloads backing model items (`reloadData`).
    fn reload_data(&mut self);
    /// Connects the data source to media library notifications (`connect`).
    fn connect(&mut self);
    /// Disconnects the data source (`disconnect`).
    fn disconnect(&mut self);
    /// Returns the number of items in `section` (`collectionView:numberOfItemsInSection:`).
    fn number_of_items_in_section(&self, section: usize) -> usize;
    /// Optional notification name emitted when the displayed collection changes.
    fn displayed_collection_changed_notification(&self) -> Option<&str> {
        None
    }
}

/// Protocol equivalent of `VLCLibraryHomeViewContainerView`.
pub trait LibraryHomeViewContainerView {
    /// Returns constraints linking this container to its superview.
    fn constraints_with_superview(&self) -> &[LayoutConstraint];
    /// Replaces constraints linking this container to its superview.
    fn set_constraints_with_superview(&mut self, constraints: Vec<LayoutConstraint>);
    /// Connects data source and observers (`connect`).
    fn connect(&mut self);
    /// Disconnects data source and observers (`disconnect`).
    fn disconnect(&mut self);
}

/// Pure-Rust representation of `VLCLibraryHomeViewBaseCarouselContainerView`.
///
/// Hosts a section header, an embedded horizontal scroll view containing a
/// `CarouselCollectionView`, and left/right navigation buttons whose visibility
/// tracks scroll boundaries.
pub struct LibraryHomeViewBaseCarouselContainerView {
    header_view: Option<SectionHeaderView>,
    scroll_view: SubScrollView,
    collection_view: CarouselCollectionView,
    collection_view_delegate: CollectionViewDelegate,
    collection_view_layout: CollectionViewFlowLayout,
    left_button: CarouselButton,
    right_button: CarouselButton,
    height_constraint: Option<LayoutConstraint>,
    constraints_with_superview: Vec<LayoutConstraint>,
    internal_constraints: Vec<LayoutConstraint>,
    observers: BTreeSet<NotificationObserver>,
    data_source: Option<Box<dyn LibraryCollectionViewDataSource>>,
    displayed_collection_changed_notification: Option<String>,
    item_height: f64,
    number_of_rows: usize,
    macos_26_or_later: bool,
}

impl Default for LibraryHomeViewBaseCarouselContainerView {
    fn default() -> Self {
        Self::new(false)
    }
}

impl LibraryHomeViewBaseCarouselContainerView {
    /// Creates an unconfigured container view (`macos_26_or_later` selects the
    /// `@available(macOS 26.0, *)` safe-area and glass-button layout branch).
    pub fn new(macos_26_or_later: bool) -> Self {
        Self {
            header_view: None,
            scroll_view: SubScrollView::default(),
            collection_view: CarouselCollectionView::default(),
            collection_view_delegate: CollectionViewDelegate::default(),
            collection_view_layout: CollectionViewFlowLayout::default(),
            left_button: CarouselButton::default(),
            right_button: CarouselButton::default(),
            height_constraint: None,
            constraints_with_superview: Vec::new(),
            internal_constraints: Vec::new(),
            observers: BTreeSet::new(),
            data_source: None,
            displayed_collection_changed_notification: None,
            item_height: 0.0,
            number_of_rows: 0,
            macos_26_or_later,
        }
    }

    /// Creates and runs full view initialization matching `-[VLCLibraryHomeViewBaseCarouselContainerView init]`.
    pub fn init(macos_26_or_later: bool) -> Self {
        let mut view = Self::new(macos_26_or_later);
        view.setup();
        view
    }

    /// Installs a data source before or during subclass `setupDataSource`.
    pub fn set_data_source(&mut self, data_source: Box<dyn LibraryCollectionViewDataSource>) {
        self.displayed_collection_changed_notification = data_source
            .displayed_collection_changed_notification()
            .map(str::to_owned);
        self.data_source = Some(data_source);
    }

    /// Sets the notification name observed on `data_source` for collection updates.
    pub fn set_displayed_collection_changed_notification(&mut self, name: Option<String>) {
        self.displayed_collection_changed_notification = name;
    }

    /// Returns the collection-changed notification name (`displayedCollectionChangedNotification`).
    pub fn displayed_collection_changed_notification(&self) -> Option<&str> {
        self.displayed_collection_changed_notification.as_deref()
    }

    /// Performs full setup (`setup`): view hierarchy, data source hook, header action, and connection.
    pub fn setup(&mut self) {
        self.setup_view();
        if self.data_source.is_none() {
            self.setup_data_source();
        }
        self.setup_header();
        self.connect();
    }

    /// Subclass hook for initializing `data_source` (`setupDataSource`).
    pub fn setup_data_source(&mut self) {}

    /// Configures the header view's library action (`setupHeader`).
    pub fn setup_header(&mut self) {
        if let Some(header) = &mut self.header_view {
            header.library_button.action = Some("openLibrary:".to_owned());
        }
    }

    /// Abstract subclass action (`openLibrary:`); returns `Unsupported` just as upstream invokes `doesNotRecognizeSelector:`.
    pub fn open_library(&self) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "VLCLibraryHomeViewBaseCarouselContainerView::open_library must be overridden by subclass"
                .to_owned(),
        ))
    }

    /// Builds subviews, layout constraints, buttons, and scroll/frame observers (`setupView`).
    pub fn setup_view(&mut self) {
        if self.header_view.is_some() {
            return;
        }

        let mut header = SectionHeaderView::default();
        header.translates_autoresizing_mask_into_constraints = false;
        self.header_view = Some(header);

        let (leading_anchor, trailing_anchor) = if self.macos_26_or_later {
            (
                LayoutAnchor::ContainerSafeLeading,
                LayoutAnchor::ContainerSafeTrailing,
            )
        } else {
            (
                LayoutAnchor::ContainerLeading,
                LayoutAnchor::ContainerTrailing,
            )
        };

        self.internal_constraints.extend([
            LayoutConstraint::equal_to_anchor(LayoutAnchor::HeaderLeading, leading_anchor, 0.0),
            LayoutConstraint::equal_to_anchor(LayoutAnchor::HeaderTrailing, trailing_anchor, 0.0),
            LayoutConstraint::equal_to_anchor(
                LayoutAnchor::HeaderTop,
                LayoutAnchor::ContainerTop,
                0.0,
            ),
        ]);

        let mut item_inset = MEDIUM_SPACING;
        if self.macos_26_or_later {
            item_inset += COLLECTION_VIEW_SECTION_INSET_LEFT;
        }

        self.collection_view_layout = CollectionViewFlowLayout {
            scroll_direction: ScrollDirection::Horizontal,
            section_inset: EdgeInsets::new(0.0, item_inset, 0.0, item_inset),
            minimum_line_spacing: MEDIUM_SPACING,
            minimum_interitem_spacing: MEDIUM_SPACING,
            invalidation_count: 0,
        };

        self.collection_view = self.new_collection_view();
        self.collection_view.posts_frame_changed_notifications = true;
        self.collection_view
            .register_item_identifier(CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER);
        self.collection_view.selectable = false;

        self.collection_view_delegate = CollectionViewDelegate {
            dynamic_item_sizing: false,
            static_item_size: Size::default(),
        };

        self.scroll_view = SubScrollView {
            scroll_self: true,
            scroll_parent_y: true,
            force_hide_vertical_scroller: true,
            force_hide_horizontal_scroller: true,
            automatically_adjusts_content_insets: true,
            draws_background: false,
            translates_autoresizing_mask_into_constraints: false,
            content_view_posts_bounds_changed_notifications: true,
        };

        self.internal_constraints.extend([
            LayoutConstraint::equal_to_anchor(
                LayoutAnchor::ContainerLeading,
                LayoutAnchor::ScrollLeading,
                MEDIUM_SPACING,
            ),
            LayoutConstraint::equal_to_anchor(
                LayoutAnchor::ContainerTrailing,
                LayoutAnchor::ScrollTrailing,
                -MEDIUM_SPACING,
            ),
            LayoutConstraint::equal_to_anchor(
                LayoutAnchor::ScrollTop,
                LayoutAnchor::HeaderBottom,
                MEDIUM_SPACING,
            ),
            LayoutConstraint::equal_to_anchor(
                LayoutAnchor::ContainerBottom,
                LayoutAnchor::ScrollBottom,
                0.0,
            ),
        ]);

        let button_size = LARGE_SPACING;
        let (left_button_anchor, right_button_anchor) = if self.macos_26_or_later {
            (leading_anchor, trailing_anchor)
        } else {
            (LayoutAnchor::ScrollLeading, LayoutAnchor::ScrollTrailing)
        };

        self.left_button = CarouselButton {
            translates_autoresizing_mask_into_constraints: false,
            image_name: Some(NS_IMAGE_NAME_GO_LEFT_TEMPLATE.to_owned()),
            action: Some("scrollLeft:".to_owned()),
            hidden: false,
            bordered: self.macos_26_or_later,
            bezel_style: if self.macos_26_or_later {
                ButtonBezelStyle::Glass
            } else {
                ButtonBezelStyle::Circular
            },
            border_shape: if self.macos_26_or_later {
                ControlBorderShape::Circle
            } else {
                ControlBorderShape::Automatic
            },
        };

        self.right_button = CarouselButton {
            translates_autoresizing_mask_into_constraints: false,
            image_name: Some(NS_IMAGE_NAME_GO_RIGHT_TEMPLATE.to_owned()),
            action: Some("scrollRight:".to_owned()),
            hidden: false,
            bordered: self.macos_26_or_later,
            bezel_style: if self.macos_26_or_later {
                ButtonBezelStyle::Glass
            } else {
                ButtonBezelStyle::Circular
            },
            border_shape: if self.macos_26_or_later {
                ControlBorderShape::Circle
            } else {
                ControlBorderShape::Automatic
            },
        };

        self.internal_constraints.extend([
            LayoutConstraint::equal_to_anchor(
                LayoutAnchor::LeftButtonLeading,
                left_button_anchor,
                0.0,
            ),
            LayoutConstraint::equal_to_anchor(
                LayoutAnchor::LeftButtonCenterY,
                LayoutAnchor::ScrollCenterY,
                0.0,
            ),
            LayoutConstraint::equal_to_constant(LayoutAnchor::LeftButtonWidth, button_size),
            LayoutConstraint::equal_to_constant(LayoutAnchor::LeftButtonHeight, button_size),
            LayoutConstraint::equal_to_anchor(
                LayoutAnchor::RightButtonTrailing,
                right_button_anchor,
                0.0,
            ),
            LayoutConstraint::equal_to_anchor(
                LayoutAnchor::RightButtonCenterY,
                LayoutAnchor::ScrollCenterY,
                0.0,
            ),
            LayoutConstraint::equal_to_constant(LayoutAnchor::RightButtonWidth, button_size),
            LayoutConstraint::equal_to_constant(LayoutAnchor::RightButtonHeight, button_size),
        ]);

        self.item_height = CAROUSEL_VIEW_ITEM_VIEW_HEIGHT;
        self.number_of_rows = 1;
        self.collection_view_delegate.static_item_size =
            Size::new(self.item_height, self.item_height);

        self.update_carousel_view_height();
        self.update_carousel_button_visibility();

        self.observers.insert(NotificationObserver {
            name: NS_VIEW_BOUNDS_DID_CHANGE_NOTIFICATION.to_owned(),
            selector: "scrollViewBoundsChanged:".to_owned(),
            source: NotificationSource::ScrollClipView,
        });
        self.observers.insert(NotificationObserver {
            name: NS_VIEW_FRAME_DID_CHANGE_NOTIFICATION.to_owned(),
            selector: "scrollViewBoundsChanged:".to_owned(),
            source: NotificationSource::CollectionView,
        });
    }

    /// Creates the collection view configured by the shared setup (`newCollectionView`).
    pub fn new_collection_view(&self) -> CarouselCollectionView {
        CarouselCollectionView::default()
    }

    /// Reloads the backing data source (`reloadData`).
    pub fn reload_data(&mut self) {
        if let Some(ds) = &mut self.data_source {
            ds.reload_data();
        }
    }

    /// Connects the container to its data source and collection change notifications (`connect`).
    pub fn connect(&mut self) {
        if self.data_source.is_none() {
            return;
        }

        self.disconnect();
        if let Some(notification_name) = self.displayed_collection_changed_notification.clone() {
            self.observers.insert(NotificationObserver {
                name: notification_name,
                selector: "displayedCollectionChanged:".to_owned(),
                source: NotificationSource::DataSource,
            });
        }
        if let Some(ds) = &mut self.data_source {
            ds.connect();
        }
        self.displayed_collection_changed();
    }

    /// Disconnects the data source and removes its collection change observer (`disconnect`).
    pub fn disconnect(&mut self) {
        if let (Some(notification_name), Some(_)) = (
            self.displayed_collection_changed_notification.as_ref(),
            self.data_source.as_ref(),
        ) {
            self.observers.retain(|obs| {
                !(obs.source == NotificationSource::DataSource && &obs.name == notification_name)
            });
        }
        if let Some(ds) = &mut self.data_source {
            ds.disconnect();
        }
    }

    /// Handles data source updates (`displayedCollectionChanged:`), refreshing item count and button visibility.
    pub fn displayed_collection_changed(&mut self) {
        let count = self
            .data_source
            .as_ref()
            .map_or(0, |ds| ds.number_of_items_in_section(0));
        if let Some(header) = &mut self.header_view {
            header.item_count = count;
        }
        self.collection_view.item_count = count;
        let max_idx = self.collection_view.max_scroll_index();
        if self.collection_view.scroll_index > max_idx {
            self.collection_view.scroll_index = max_idx;
        }
        self.update_carousel_button_visibility();
    }

    /// Recomputes and updates the scroll view height constraint (`updateCarouselViewHeight`).
    pub fn update_carousel_view_height(&mut self) {
        let rows = self.number_of_rows.max(1);
        let height = (rows as f64) * self.item_height
            + ((rows - 1) as f64) * self.collection_view_layout.minimum_interitem_spacing;
        match &mut self.height_constraint {
            None => {
                self.height_constraint = Some(LayoutConstraint::equal_to_constant(
                    LayoutAnchor::ScrollHeight,
                    height,
                ));
            }
            Some(constraint) => {
                constraint.constant = height;
            }
        }
        self.collection_view_layout.invalidate_layout();
    }

    /// Synchronizes left/right navigation button visibility with collection scroll bounds (`updateCarouselButtonVisibility`).
    pub fn update_carousel_button_visibility(&mut self) {
        self.left_button.hidden = !self.collection_view.can_scroll_backward();
        self.right_button.hidden = !self.collection_view.can_scroll_forward();
    }

    /// Notification handler for clip-view bounds or collection-view frame changes (`scrollViewBoundsChanged:`).
    pub fn scroll_view_bounds_changed(&mut self) {
        self.update_carousel_button_visibility();
    }

    /// Returns the configured item height (`itemHeight`).
    pub fn item_height(&self) -> f64 {
        self.item_height
    }

    /// Updates `itemHeight`, keeping delegate `staticItemSize.width` intact (`setItemHeight:`).
    pub fn set_item_height(&mut self, item_height: f64) {
        if item_height == self.item_height {
            return;
        }

        self.item_height = item_height;
        self.collection_view_delegate.static_item_size = Size::new(
            self.collection_view_delegate.static_item_size.width,
            item_height,
        );
        self.update_carousel_view_height();
    }

    /// Returns the number of carousel rows (`numberOfRows`).
    pub fn number_of_rows(&self) -> usize {
        self.number_of_rows
    }

    /// Updates `numberOfRows`, clamping to at least `1`, and recalculates carousel height (`setNumberOfRows:`).
    pub fn set_number_of_rows(&mut self, number_of_rows: usize) {
        self.number_of_rows = number_of_rows.max(1);
        self.update_carousel_view_height();
    }

    /// Scrolls the carousel backward by one item (`scrollLeft:`).
    pub fn scroll_left(&mut self) {
        self.collection_view.scroll_by_one_item_forward(false);
        self.update_carousel_button_visibility();
    }

    /// Scrolls the carousel forward by one item (`scrollRight:`).
    pub fn scroll_right(&mut self) {
        self.collection_view.scroll_by_one_item_forward(true);
        self.update_carousel_button_visibility();
    }

    /// Returns the header view if `setup_view` has run.
    pub fn header_view(&self) -> Option<&SectionHeaderView> {
        self.header_view.as_ref()
    }

    /// Returns a mutable reference to the header view if `setup_view` has run.
    pub fn header_view_mut(&mut self) -> Option<&mut SectionHeaderView> {
        self.header_view.as_mut()
    }

    /// Returns the embedded scroll view.
    pub fn scroll_view(&self) -> &SubScrollView {
        &self.scroll_view
    }

    /// Returns the carousel collection view.
    pub fn collection_view(&self) -> &CarouselCollectionView {
        &self.collection_view
    }

    /// Returns a mutable reference to the carousel collection view.
    pub fn collection_view_mut(&mut self) -> &mut CarouselCollectionView {
        &mut self.collection_view
    }

    /// Returns the collection view delegate.
    pub fn collection_view_delegate(&self) -> &CollectionViewDelegate {
        &self.collection_view_delegate
    }

    /// Returns the flow layout.
    pub fn collection_view_layout(&self) -> &CollectionViewFlowLayout {
        &self.collection_view_layout
    }

    /// Returns the backward scroll button.
    pub fn left_button(&self) -> &CarouselButton {
        &self.left_button
    }

    /// Returns the forward scroll button.
    pub fn right_button(&self) -> &CarouselButton {
        &self.right_button
    }

    /// Returns the managed height constraint, if created.
    pub fn height_constraint(&self) -> Option<&LayoutConstraint> {
        self.height_constraint.as_ref()
    }

    /// Returns activated internal Auto Layout constraints.
    pub fn internal_constraints(&self) -> &[LayoutConstraint] {
        &self.internal_constraints
    }

    /// Returns currently registered notification observers.
    pub fn observers(&self) -> &BTreeSet<NotificationObserver> {
        &self.observers
    }
}

impl Drop for LibraryHomeViewBaseCarouselContainerView {
    /// Mirrors `-[VLCLibraryHomeViewBaseCarouselContainerView dealloc]`.
    fn drop(&mut self) {
        self.observers.clear();
    }
}

impl LibraryHomeViewContainerView for LibraryHomeViewBaseCarouselContainerView {
    fn constraints_with_superview(&self) -> &[LayoutConstraint] {
        &self.constraints_with_superview
    }

    fn set_constraints_with_superview(&mut self, constraints: Vec<LayoutConstraint>) {
        self.constraints_with_superview = constraints;
    }

    fn connect(&mut self) {
        LibraryHomeViewBaseCarouselContainerView::connect(self);
    }

    fn disconnect(&mut self) {
        LibraryHomeViewBaseCarouselContainerView::disconnect(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDataSource {
        items: usize,
        reload_calls: usize,
        connect_calls: usize,
        disconnect_calls: usize,
    }

    impl MockDataSource {
        fn new(items: usize) -> Self {
            Self {
                items,
                reload_calls: 0,
                connect_calls: 0,
                disconnect_calls: 0,
            }
        }
    }

    impl LibraryCollectionViewDataSource for MockDataSource {
        fn reload_data(&mut self) {
            self.reload_calls += 1;
        }

        fn connect(&mut self) {
            self.connect_calls += 1;
        }

        fn disconnect(&mut self) {
            self.disconnect_calls += 1;
        }

        fn number_of_items_in_section(&self, section: usize) -> usize {
            if section == 0 { self.items } else { 0 }
        }

        fn displayed_collection_changed_notification(&self) -> Option<&str> {
            Some("MockCollectionChanged")
        }
    }

    #[test]
    fn setup_view_configures_defaults_constraints_and_macos26_styling() {
        let legacy = LibraryHomeViewBaseCarouselContainerView::init(false);
        assert_eq!(legacy.item_height(), CAROUSEL_VIEW_ITEM_VIEW_HEIGHT);
        assert_eq!(legacy.number_of_rows(), 1);
        assert_eq!(
            legacy.height_constraint().map(|c| c.constant),
            Some(CAROUSEL_VIEW_ITEM_VIEW_HEIGHT)
        );
        assert_eq!(
            legacy.collection_view_layout().section_inset,
            EdgeInsets::new(0.0, MEDIUM_SPACING, 0.0, MEDIUM_SPACING)
        );
        assert_eq!(legacy.left_button().bezel_style, ButtonBezelStyle::Circular);
        assert!(!legacy.left_button().bordered);
        assert!(legacy.left_button().hidden);
        assert!(legacy.right_button().hidden);
        assert_eq!(
            legacy.collection_view().registered_item_identifiers,
            vec![CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER.to_owned()]
        );
        assert!(legacy.open_library().is_err());

        let modern = LibraryHomeViewBaseCarouselContainerView::init(true);
        assert_eq!(
            modern.collection_view_layout().section_inset.left,
            MEDIUM_SPACING + COLLECTION_VIEW_SECTION_INSET_LEFT
        );
        assert_eq!(modern.left_button().bezel_style, ButtonBezelStyle::Glass);
        assert_eq!(modern.right_button().border_shape, ControlBorderShape::Circle);
        assert!(modern.right_button().bordered);
    }

    #[test]
    fn item_height_and_row_count_update_height_constraint_and_layout() {
        let mut view = LibraryHomeViewBaseCarouselContainerView::init(false);
        let initial_invalidations = view.collection_view_layout().invalidation_count;

        // Setting the same item height is a no-op.
        view.set_item_height(CAROUSEL_VIEW_ITEM_VIEW_HEIGHT);
        assert_eq!(
            view.collection_view_layout().invalidation_count,
            initial_invalidations
        );

        view.set_item_height(220.0);
        assert_eq!(
            view.collection_view_delegate().static_item_size,
            Size::new(CAROUSEL_VIEW_ITEM_VIEW_HEIGHT, 220.0)
        );
        assert_eq!(view.height_constraint().map(|c| c.constant), Some(220.0));

        // Clamps 0 rows to 1, and computes multi-row height with inter-item spacing.
        view.set_number_of_rows(0);
        assert_eq!(view.number_of_rows(), 1);
        view.set_number_of_rows(3);
        assert_eq!(view.number_of_rows(), 3);
        let expected = 3.0 * 220.0 + 2.0 * MEDIUM_SPACING;
        assert_eq!(view.height_constraint().map(|c| c.constant), Some(expected));
    }

    #[test]
    fn connect_disconnect_and_carousel_scroll_update_buttons_and_observers() {
        let mut view = LibraryHomeViewBaseCarouselContainerView::new(false);
        view.set_data_source(Box::new(MockDataSource::new(4)));
        view.setup();

        assert_eq!(view.header_view().map(|h| h.item_count), Some(4));
        assert_eq!(view.observers().len(), 3);

        view.collection_view_mut().visible_item_capacity = 2;
        view.update_carousel_button_visibility();
        assert!(view.left_button().hidden);
        assert!(!view.right_button().hidden);

        view.scroll_right();
        assert_eq!(view.collection_view().scroll_index, 1);
        assert!(!view.left_button().hidden);
        assert!(!view.right_button().hidden);

        view.scroll_right();
        assert_eq!(view.collection_view().scroll_index, 2);
        assert!(!view.left_button().hidden);
        assert!(view.right_button().hidden);

        view.scroll_left();
        assert_eq!(view.collection_view().scroll_index, 1);
        assert!(!view.left_button().hidden);
        assert!(!view.right_button().hidden);

        view.disconnect();
        assert_eq!(view.observers().len(), 2);
        view.reload_data();
    }
}
