//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewBrowseCarouselContainerView.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/home-library/VLCLibraryHomeViewBrowseCarouselContainerView.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (`GPL-2.0-or-later`, compatible with upstream `LGPL-2.1-or-later` /
//!   `GPL-2.0-or-later` provenance).
//!
//! Upstream Objective-C header declares:
//! `@interface VLCLibraryHomeViewBrowseCarouselContainerView : VLCLibraryHomeViewBaseCarouselContainerView`
//! inside `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END`, importing
//! `library/home-library/VLCLibraryHomeViewBaseCarouselContainerView.h`.

use std::collections::BTreeSet;
use std::fmt;

use crate::prelude::*;

/// Objective-C runtime class name declared in `VLCLibraryHomeViewBrowseCarouselContainerView.h`.
pub const VLC_LIBRARY_HOME_VIEW_BROWSE_CAROUSEL_CONTAINER_VIEW_CLASS: &str =
    "VLCLibraryHomeViewBrowseCarouselContainerView";

/// Direct Objective-C superclass imported from
/// `library/home-library/VLCLibraryHomeViewBaseCarouselContainerView.h`.
pub const VLC_LIBRARY_HOME_VIEW_BROWSE_CAROUSEL_CONTAINER_VIEW_SUPERCLASS: &str =
    "VLCLibraryHomeViewBaseCarouselContainerView";

/// Conforming protocol adopted by the superclass (`VLCLibraryHomeViewContainerView.h`).
pub const VLC_LIBRARY_HOME_VIEW_CONTAINER_PROTOCOL: &str = "VLCLibraryHomeViewContainerView";

/// Reflects the `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` scope of the header.
pub const VLC_LIBRARY_HOME_VIEW_BROWSE_CAROUSEL_NONNULL_ASSUMED: bool = true;

/// Default reuse identifier registered for browse carousel items.
pub const VLC_LIBRARY_HOME_BROWSE_ITEM_IDENTIFIER: &str = "VLCLibraryHomeBrowseItem";

/// Default compact card height (`VLCUIUnits.libraryCompactCardSize.height` baseline).
pub const DEFAULT_BROWSE_CAROUSEL_ITEM_HEIGHT: f64 = 120.0;

/// Default compact card width (`VLCUIUnits.libraryCompactCardSize.width` baseline).
pub const DEFAULT_BROWSE_CAROUSEL_ITEM_WIDTH: f64 = 180.0;

/// Pure-Rust descriptor for an AppKit `NSLayoutConstraint` stored in
/// `VLCLibraryHomeViewContainerView.constraintsWithSuperview`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraintSpec {
    pub attribute: String,
    pub constant: f64,
    pub active: bool,
}

impl LayoutConstraintSpec {
    /// Creates an active layout constraint descriptor.
    pub fn new(attribute: impl Into<String>, constant: f64) -> Self {
        Self {
            attribute: attribute.into(),
            constant,
            active: true,
        }
    }
}

/// Pure-Rust representation of `NSSize` for carousel item sizing.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct BrowseCarouselSize {
    pub width: f64,
    pub height: f64,
}

impl Default for BrowseCarouselSize {
    fn default() -> Self {
        Self {
            width: DEFAULT_BROWSE_CAROUSEL_ITEM_WIDTH,
            height: DEFAULT_BROWSE_CAROUSEL_ITEM_HEIGHT,
        }
    }
}

impl BrowseCarouselSize {
    /// Creates a new size with `(width, height)`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns `true` when both dimensions are finite and non-negative.
    pub fn is_valid(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }
}

/// Pure-Rust representation of an AppKit `NSIndexPath` (`section`, `item`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct BrowseCarouselIndexPath {
    pub section: usize,
    pub item: usize,
}

impl BrowseCarouselIndexPath {
    /// Creates an index path for `(section, item)`.
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Pure-Rust state mirroring `VLCLibraryHomeViewSectionHeaderView`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SectionHeaderViewState {
    pub title: String,
    pub item_count: usize,
    pub action_bound: bool,
}

impl SectionHeaderViewState {
    /// Creates a header state with the given section title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            item_count: 0,
            action_bound: false,
        }
    }
}

/// Pure-Rust state mirroring the navigation `NSButton` controls (`leftButton` / `rightButton`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CarouselScrollButtonState {
    pub enabled: bool,
    pub hidden: bool,
}

impl CarouselScrollButtonState {
    /// Creates a button state with explicit `enabled` and `hidden` flags.
    pub const fn new(enabled: bool, hidden: bool) -> Self {
        Self { enabled, hidden }
    }
}

/// Pure-Rust state mirroring the owned `VLCLibraryCarouselView` /
/// `VLCLibraryHomeBrowseCarouselView` collection view.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowseCarouselCollectionViewState {
    pub registered_identifiers: BTreeSet<String>,
    pub selection_index_paths: BTreeSet<BrowseCarouselIndexPath>,
    pub item_count: usize,
    pub reload_count: u64,
    pub item_size: BrowseCarouselSize,
    pub data_source_bound: bool,
    pub delegate_bound: bool,
}

impl Default for BrowseCarouselCollectionViewState {
    fn default() -> Self {
        Self {
            registered_identifiers: BTreeSet::new(),
            selection_index_paths: BTreeSet::new(),
            item_count: 0,
            reload_count: 0,
            item_size: BrowseCarouselSize::default(),
            data_source_bound: false,
            delegate_bound: false,
        }
    }
}

impl BrowseCarouselCollectionViewState {
    /// Registers an item reuse identifier (`registerClass:forItemWithIdentifier:`).
    pub fn register_identifier(&mut self, identifier: impl Into<String>) {
        self.registered_identifiers.insert(identifier.into());
    }

    /// Clears selection index paths and increments the reload counter (`reloadData`).
    pub fn reload(&mut self, item_count: usize) {
        self.item_count = item_count;
        self.selection_index_paths.clear();
        self.reload_count = self.reload_count.saturating_add(1);
    }
}

/// Protocol contract mirroring `@protocol VLCLibraryHomeViewContainerView <NSObject>`
/// from `VLCLibraryHomeViewContainerView.h`.
pub trait VlcLibraryHomeViewContainerView {
    /// Constraints pinning this container view to its superview (`constraintsWithSuperview`).
    fn constraints_with_superview(&self) -> &[LayoutConstraintSpec];

    /// Replaces `constraintsWithSuperview`.
    fn set_constraints_with_superview(&mut self, constraints: Vec<LayoutConstraintSpec>);

    /// Connects observers and refreshes container state (`connect`).
    fn connect(&mut self);

    /// Disconnects observers (`disconnect`).
    fn disconnect(&mut self);
}

/// Inherited interface contract from `VLCLibraryHomeViewBaseCarouselContainerView.h`.
pub trait VlcLibraryHomeViewBaseCarouselContainerInterface: VlcLibraryHomeViewContainerView {
    /// Returns the section header view state (`headerView`).
    fn header_view(&self) -> &SectionHeaderViewState;

    /// Returns a mutable reference to the section header view state.
    fn header_view_mut(&mut self) -> &mut SectionHeaderViewState;

    /// Returns the owned carousel collection view state (`collectionView`).
    fn collection_view(&self) -> &BrowseCarouselCollectionViewState;

    /// Returns a mutable reference to the owned carousel collection view state.
    fn collection_view_mut(&mut self) -> &mut BrowseCarouselCollectionViewState;

    /// Returns the left scroll button state (`leftButton`).
    fn left_button(&self) -> &CarouselScrollButtonState;

    /// Returns the right scroll button state (`rightButton`).
    fn right_button(&self) -> &CarouselScrollButtonState;

    /// Optional notification name triggering reloads (`displayedCollectionChangedNotification`).
    fn displayed_collection_changed_notification(&self) -> Option<&str>;

    /// Configured item height (`itemHeight`).
    fn item_height(&self) -> f64;

    /// Updates `itemHeight`, validating that the height is finite and non-negative.
    fn set_item_height(&mut self, item_height: f64) -> VlcResult<()>;

    /// Number of carousel rows (`numberOfRows`).
    fn number_of_rows(&self) -> usize;

    /// Updates `numberOfRows`, requiring at least one row.
    fn set_number_of_rows(&mut self, number_of_rows: usize) -> VlcResult<()>;

    /// Initializes subviews, data source, and initial data (`setup`).
    fn setup(&mut self);

    /// Configures the data source binding (`setupDataSource`).
    fn setup_data_source(&mut self);

    /// Configures the section header (`setupHeader`).
    fn setup_header(&mut self);

    /// Opens the full library browse section (`openLibrary:`).
    fn open_library(&mut self);

    /// Instantiates a fresh carousel collection view (`newCollectionView`).
    fn new_collection_view(&self) -> BrowseCarouselCollectionViewState;

    /// Reloads items and updates header count and visibility (`reloadData`).
    fn reload_data(&mut self);

    /// Handles `displayedCollectionChanged:` notifications.
    fn displayed_collection_changed(&mut self, notification_name: Option<&str>);
}

/// Pure-Rust port of `@interface VLCLibraryHomeViewBrowseCarouselContainerView : VLCLibraryHomeViewBaseCarouselContainerView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewBrowseCarouselContainerView {
    constraints_with_superview: Vec<LayoutConstraintSpec>,
    header_view: SectionHeaderViewState,
    collection_view: BrowseCarouselCollectionViewState,
    left_button: CarouselScrollButtonState,
    right_button: CarouselScrollButtonState,
    displayed_collection_changed_notification: Option<String>,
    item_height: f64,
    number_of_rows: usize,
    hidden: bool,
    is_setup: bool,
    observing_bookmarks: bool,
    bookmarked_locations: Vec<String>,
    library_open_count: u64,
    last_browsed_mrl: Option<String>,
}

/// Type alias matching the exact Objective-C symbol spelling in `VLCLibraryHomeViewBrowseCarouselContainerView.h`.
pub type VLCLibraryHomeViewBrowseCarouselContainerView =
    VlcLibraryHomeViewBrowseCarouselContainerView;

impl Default for VlcLibraryHomeViewBrowseCarouselContainerView {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for VlcLibraryHomeViewBrowseCarouselContainerView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}(items={}, rows={}, item_height={:.1}, hidden={}, connected={})",
            VLC_LIBRARY_HOME_VIEW_BROWSE_CAROUSEL_CONTAINER_VIEW_CLASS,
            self.bookmarked_locations.len(),
            self.number_of_rows,
            self.item_height,
            self.hidden,
            self.observing_bookmarks
        )
    }
}

impl VlcLibraryHomeViewBrowseCarouselContainerView {
    /// Creates a new unconfigured browse carousel container view.
    pub fn new() -> Self {
        Self {
            constraints_with_superview: Vec::new(),
            header_view: SectionHeaderViewState::new("Browse"),
            collection_view: BrowseCarouselCollectionViewState::default(),
            left_button: CarouselScrollButtonState::new(false, true),
            right_button: CarouselScrollButtonState::new(false, true),
            displayed_collection_changed_notification: None,
            item_height: DEFAULT_BROWSE_CAROUSEL_ITEM_HEIGHT,
            number_of_rows: 1,
            hidden: true,
            is_setup: false,
            observing_bookmarks: false,
            bookmarked_locations: Vec::new(),
            library_open_count: 0,
            last_browsed_mrl: None,
        }
    }

    /// Creates a container view pre-populated with initial bookmarked MRL locations.
    pub fn with_bookmarked_locations<I, S>(locations: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut view = Self::new();
        view.bookmarked_locations = locations.into_iter().map(Into::into).collect();
        view.sync_visibility_and_counts();
        view
    }

    /// Returns whether the container view is currently hidden (`NSView.hidden`).
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Sets the hidden state explicitly.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
    }

    /// Returns `true` after `setup()` has been executed.
    pub fn is_setup(&self) -> bool {
        self.is_setup
    }

    /// Returns `true` while bookmark/defaults change notifications are connected.
    pub fn is_observing_bookmarks(&self) -> bool {
        self.observing_bookmarks
    }

    /// Returns the currently loaded bookmarked MRL locations.
    pub fn bookmarked_locations(&self) -> &[String] {
        &self.bookmarked_locations
    }

    /// Updates bookmarked locations and refreshes data if `observing_bookmarks` is active
    /// and the array changed.
    pub fn update_bookmarked_locations<I, S>(&mut self, locations: I) -> bool
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let next: Vec<String> = locations.into_iter().map(Into::into).collect();
        if self.bookmarked_locations == next {
            return false;
        }
        self.bookmarked_locations = next;
        if self.observing_bookmarks || self.is_setup {
            self.reload_data();
        } else {
            self.sync_visibility_and_counts();
        }
        true
    }

    /// Returns the MRL represented at `index_path`, validating section and bounds.
    pub fn item_mrl_at(&self, index_path: BrowseCarouselIndexPath) -> VlcResult<&str> {
        if index_path.section != 0 {
            return Err(VlcError::InvalidArg(format!(
                "browse carousel only has section 0, got {}",
                index_path.section
            )));
        }
        self.bookmarked_locations
            .get(index_path.item)
            .map(String::as_str)
            .ok_or_else(|| {
                VlcError::NotFound(format!(
                    "browse carousel item {} out of bounds (len={})",
                    index_path.item,
                    self.bookmarked_locations.len()
                ))
            })
    }

    /// Activates navigation to the bookmarked folder MRL at `index`.
    pub fn browse_bookmarked_location_at(&mut self, index: usize) -> VlcResult<&str> {
        let mrl = self
            .item_mrl_at(BrowseCarouselIndexPath::new(0, index))?
            .to_owned();
        self.last_browsed_mrl = Some(mrl);
        self.last_browsed_mrl
            .as_deref()
            .ok_or_else(|| VlcError::Generic(String::from("failed to record browsed MRL")))
    }

    /// Returns the most recently browsed MRL triggered from an item card.
    pub fn last_browsed_mrl(&self) -> Option<&str> {
        self.last_browsed_mrl.as_deref()
    }

    /// Number of times `open_library()` was triggered.
    pub fn library_open_count(&self) -> u64 {
        self.library_open_count
    }

    fn sync_visibility_and_counts(&mut self) {
        let count = self.bookmarked_locations.len();
        self.header_view.item_count = count;
        self.hidden = count == 0;
        let has_multiple = count > 1;
        self.left_button.hidden = count == 0;
        self.right_button.hidden = count == 0;
        self.left_button.enabled = false;
        self.right_button.enabled = has_multiple;
    }
}

impl VlcLibraryHomeViewContainerView for VlcLibraryHomeViewBrowseCarouselContainerView {
    fn constraints_with_superview(&self) -> &[LayoutConstraintSpec] {
        &self.constraints_with_superview
    }

    fn set_constraints_with_superview(&mut self, constraints: Vec<LayoutConstraintSpec>) {
        self.constraints_with_superview = constraints;
    }

    fn connect(&mut self) {
        self.observing_bookmarks = true;
        self.reload_data();
    }

    fn disconnect(&mut self) {
        self.observing_bookmarks = false;
    }
}

impl VlcLibraryHomeViewBaseCarouselContainerInterface
    for VlcLibraryHomeViewBrowseCarouselContainerView
{
    fn header_view(&self) -> &SectionHeaderViewState {
        &self.header_view
    }

    fn header_view_mut(&mut self) -> &mut SectionHeaderViewState {
        &mut self.header_view
    }

    fn collection_view(&self) -> &BrowseCarouselCollectionViewState {
        &self.collection_view
    }

    fn collection_view_mut(&mut self) -> &mut BrowseCarouselCollectionViewState {
        &mut self.collection_view
    }

    fn left_button(&self) -> &CarouselScrollButtonState {
        &self.left_button
    }

    fn right_button(&self) -> &CarouselScrollButtonState {
        &self.right_button
    }

    fn displayed_collection_changed_notification(&self) -> Option<&str> {
        self.displayed_collection_changed_notification.as_deref()
    }

    fn item_height(&self) -> f64 {
        self.item_height
    }

    fn set_item_height(&mut self, item_height: f64) -> VlcResult<()> {
        if !item_height.is_finite() || item_height < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid browse carousel item_height: {item_height}"
            )));
        }
        self.item_height = item_height;
        self.collection_view.item_size.height = item_height;
        Ok(())
    }

    fn number_of_rows(&self) -> usize {
        self.number_of_rows
    }

    fn set_number_of_rows(&mut self, number_of_rows: usize) -> VlcResult<()> {
        if number_of_rows == 0 {
            return Err(VlcError::InvalidArg(String::from(
                "number_of_rows must be at least 1",
            )));
        }
        self.number_of_rows = number_of_rows;
        Ok(())
    }

    fn setup(&mut self) {
        self.collection_view = self.new_collection_view();
        self.setup_header();
        self.setup_data_source();
        self.item_height = DEFAULT_BROWSE_CAROUSEL_ITEM_HEIGHT;
        self.collection_view.item_size = BrowseCarouselSize::new(
            DEFAULT_BROWSE_CAROUSEL_ITEM_WIDTH,
            self.item_height,
        );
        self.is_setup = true;
        self.reload_data();
    }

    fn setup_data_source(&mut self) {
        self.collection_view
            .register_identifier(VLC_LIBRARY_HOME_BROWSE_ITEM_IDENTIFIER);
        self.collection_view.data_source_bound = true;
        self.collection_view.delegate_bound = true;
    }

    fn setup_header(&mut self) {
        self.header_view.title = String::from("Browse");
        self.header_view.action_bound = true;
    }

    fn open_library(&mut self) {
        self.library_open_count = self.library_open_count.saturating_add(1);
    }

    fn new_collection_view(&self) -> BrowseCarouselCollectionViewState {
        BrowseCarouselCollectionViewState {
            item_size: BrowseCarouselSize::new(
                DEFAULT_BROWSE_CAROUSEL_ITEM_WIDTH,
                self.item_height,
            ),
            ..BrowseCarouselCollectionViewState::default()
        }
    }

    fn reload_data(&mut self) {
        let count = self.bookmarked_locations.len();
        self.collection_view.reload(count);
        self.sync_visibility_and_counts();
    }

    fn displayed_collection_changed(&mut self, notification_name: Option<&str>) {
        if let Some(name) = notification_name {
            self.displayed_collection_changed_notification = Some(name.to_owned());
        }
        self.reload_data();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_metadata_matches_upstream_objc_declaration() {
        assert_eq!(
            VLC_LIBRARY_HOME_VIEW_BROWSE_CAROUSEL_CONTAINER_VIEW_CLASS,
            "VLCLibraryHomeViewBrowseCarouselContainerView"
        );
        assert_eq!(
            VLC_LIBRARY_HOME_VIEW_BROWSE_CAROUSEL_CONTAINER_VIEW_SUPERCLASS,
            "VLCLibraryHomeViewBaseCarouselContainerView"
        );
        assert_eq!(
            VLC_LIBRARY_HOME_VIEW_CONTAINER_PROTOCOL,
            "VLCLibraryHomeViewContainerView"
        );
        assert!(VLC_LIBRARY_HOME_VIEW_BROWSE_CAROUSEL_NONNULL_ASSUMED);
    }

    #[test]
    fn setup_connect_and_reload_manage_visibility_and_selection() {
        let mut container = VLCLibraryHomeViewBrowseCarouselContainerView::new();
        assert!(container.is_hidden());
        assert!(!container.is_setup());
        assert!(!container.is_observing_bookmarks());

        container.set_constraints_with_superview(vec![
            LayoutConstraintSpec::new("leading", 0.0),
            LayoutConstraintSpec::new("trailing", 0.0),
        ]);
        assert_eq!(container.constraints_with_superview().len(), 2);

        container.setup();
        assert!(container.is_setup());
        assert_eq!(container.header_view().title, "Browse");
        assert!(container.collection_view().data_source_bound);
        assert!(container.collection_view().delegate_bound);
        assert!(container
            .collection_view()
            .registered_identifiers
            .contains(VLC_LIBRARY_HOME_BROWSE_ITEM_IDENTIFIER));
        assert!(container.is_hidden());

        container.connect();
        assert!(container.is_observing_bookmarks());

        container
            .collection_view_mut()
            .selection_index_paths
            .insert(BrowseCarouselIndexPath::new(0, 0));
        assert!(container.update_bookmarked_locations(["file:///Users/vlc/Movies", "smb://nas/media"]));
        assert!(!container.is_hidden());
        assert_eq!(container.header_view().item_count, 2);
        assert!(container.collection_view().selection_index_paths.is_empty());
        assert!(!container.update_bookmarked_locations(["file:///Users/vlc/Movies", "smb://nas/media"]));

        container.disconnect();
        assert!(!container.is_observing_bookmarks());
    }

    #[test]
    fn item_height_and_row_count_validate_inputs() {
        let mut container = VlcLibraryHomeViewBrowseCarouselContainerView::new();
        assert!(container.set_item_height(144.0).is_ok());
        assert_eq!(container.item_height(), 144.0);
        assert_eq!(container.collection_view().item_size.height, 144.0);

        assert!(matches!(
            container.set_item_height(-5.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            container.set_item_height(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));

        assert!(container.set_number_of_rows(2).is_ok());
        assert_eq!(container.number_of_rows(), 2);
        assert!(matches!(
            container.set_number_of_rows(0),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn mrl_lookup_and_browse_activation_enforce_bounds() {
        let mut container = VlcLibraryHomeViewBrowseCarouselContainerView::with_bookmarked_locations([
            "file:///tmp/music",
            "file:///tmp/videos",
        ]);

        assert_eq!(
            container
                .item_mrl_at(BrowseCarouselIndexPath::new(0, 1))
                .expect("valid index path"),
            "file:///tmp/videos"
        );
        assert!(matches!(
            container.item_mrl_at(BrowseCarouselIndexPath::new(1, 0)),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            container.item_mrl_at(BrowseCarouselIndexPath::new(0, 2)),
            Err(VlcError::NotFound(_))
        ));

        let browsed = container
            .browse_bookmarked_location_at(0)
            .expect("valid bookmark index");
        assert_eq!(browsed, "file:///tmp/music");
        assert_eq!(container.last_browsed_mrl(), Some("file:///tmp/music"));

        container.open_library();
        assert_eq!(container.library_open_count(), 1);
    }
}
