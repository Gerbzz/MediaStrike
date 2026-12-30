//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/favorites-library/VLCLibraryFavoritesViewController.h`
//!
//! Copyright (C) 2025 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//! License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//!
//! Declares `VlcLibraryFavoritesViewController`, the macOS favorites-library segment
//! view controller extending `VLCLibraryAbstractMediaLibrarySegmentViewController` and
//! conforming to `VLCLibraryItemPresentingCapable`, along with pure-Rust interface types
//! for its forward-declared views, header, data source, and library window handle.

use std::collections::{BTreeMap, BTreeSet};

use crate::prelude::*;

/// Default placeholder image width (`182.0` pt) used by the favorites placeholder view.
pub const FAVORITES_PLACEHOLDER_IMAGE_WIDTH: f64 = 182.0;

/// Default placeholder image height (`114.0` pt) used by the favorites placeholder view.
pub const FAVORITES_PLACEHOLDER_IMAGE_HEIGHT: f64 = 114.0;

/// Default medium table row height (`44.0` pt) mirroring `VLCUIUnits.mediumTableViewRowHeight`.
pub const DEFAULT_MEDIUM_TABLE_ROW_HEIGHT: f64 = 44.0;

/// Empty-state placeholder message shown when no favorite media items exist and no filter is active.
pub const FAVORITES_EMPTY_PLACEHOLDER_MESSAGE: &str =
    "Your favorite media will appear here.\nMark media items as favorites to see them in this view.";

/// View mode segment for presenting favorites (`VLCLibraryViewModeSegment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FavoritesViewMode {
    #[default]
    Grid,
    List,
}

/// Kind of media library item presentable in the favorites library view.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FavoritesItemKind {
    #[default]
    Media,
    Album,
    Artist,
    Genre,
    VideoGroup,
}

/// Active presentation state displayed by the library window for the favorites segment.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FavoritesPresentedPage {
    #[default]
    EmptyPlaceholder,
    NoResults,
    CollectionGrid,
    SplitList,
}

/// Deferred presentation target while waiting for `VLCLibraryFavoritesDataSource` reload.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PendingPresentationMode {
    CollectionView,
    TableView,
}

/// Pure-Rust representation of `@protocol VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItemProtocol {
    /// Unique numeric identifier in the media library (`libraryID`).
    fn library_id(&self) -> i64;

    /// Primary display title (`displayString`).
    fn display_string(&self) -> &str;

    /// Category/kind of library item.
    fn item_kind(&self) -> FavoritesItemKind;

    /// Whether the item is currently marked as favorite.
    fn is_favorite(&self) -> bool;

    /// Media duration in VLC ticks (`VLC_TICK_INVALID` if unknown or group item).
    fn duration(&self) -> VlcTick {
        VLC_TICK_INVALID
    }
}

/// Concrete value representation of a `VLCMediaLibraryItemProtocol` item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FavoritesLibraryItem {
    pub library_id: i64,
    pub display_string: String,
    pub item_kind: FavoritesItemKind,
    pub is_favorite: bool,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl FavoritesLibraryItem {
    /// Creates a new favorite media library item descriptor.
    pub fn new(
        library_id: i64,
        display_string: impl Into<String>,
        item_kind: FavoritesItemKind,
    ) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            item_kind,
            is_favorite: true,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Sets the item's duration in VLC ticks.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Sets whether the item is marked as favorite.
    pub fn with_favorite(mut self, is_favorite: bool) -> Self {
        self.is_favorite = is_favorite;
        self
    }
}

impl VlcMediaLibraryItemProtocol for FavoritesLibraryItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn item_kind(&self) -> FavoritesItemKind {
        self.item_kind
    }

    fn is_favorite(&self) -> bool {
        self.is_favorite
    }

    fn duration(&self) -> VlcTick {
        self.duration
    }
}

/// Pure-Rust representation of `@protocol VLCLibraryItemPresentingCapable`.
pub trait VlcLibraryItemPresentingCapable {
    /// Presents the specified library item in the receiver's view hierarchy.
    ///
    /// Mirrors `- (void)presentLibraryItem:(id<VLCMediaLibraryItemProtocol>)libraryItem;`.
    fn present_library_item(
        &mut self,
        library_item: Option<&dyn VlcMediaLibraryItemProtocol>,
    ) -> VlcResult<()>;
}

/// Layout dimension constraint for placeholder image sizing.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct FavoritesLayoutConstraint {
    pub width: f64,
    pub height: f64,
}

impl Default for FavoritesLayoutConstraint {
    fn default() -> Self {
        Self {
            width: FAVORITES_PLACEHOLDER_IMAGE_WIDTH,
            height: FAVORITES_PLACEHOLDER_IMAGE_HEIGHT,
        }
    }
}

/// Pure-Rust view container model mirroring AppKit's `NSView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FavoritesView {
    pub identifier: String,
    pub hidden: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub subview_identifiers: Vec<String>,
}

impl FavoritesView {
    /// Creates a new view container with auto-layout enabled (`translates_autoresizing_mask_into_constraints = false`).
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
            translates_autoresizing_mask_into_constraints: false,
            subview_identifiers: Vec::new(),
        }
    }

    /// Appends a child view identifier if not already present.
    pub fn add_subview(&mut self, subview_id: impl Into<String>) {
        let subview_id = subview_id.into();
        if !self.subview_identifiers.iter().any(|existing| existing == &subview_id) {
            self.subview_identifiers.push(subview_id);
        }
    }
}

/// Pure-Rust split-view model mirroring AppKit's `NSSplitView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FavoritesSplitView {
    pub identifier: String,
    pub vertical: bool,
    pub thin_divider: bool,
    pub hidden: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub arranged_subview_ids: Vec<String>,
    pub split_reset_count: u64,
}

impl FavoritesSplitView {
    /// Creates a vertical thin-divider split view for master-detail favorites browsing.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            vertical: true,
            thin_divider: true,
            hidden: false,
            translates_autoresizing_mask_into_constraints: false,
            arranged_subview_ids: Vec::new(),
            split_reset_count: 0,
        }
    }

    /// Adds an arranged subview identifier to the split view.
    pub fn add_arranged_subview(&mut self, subview_id: impl Into<String>) {
        self.arranged_subview_ids.push(subview_id.into());
    }

    /// Resets the split divider to its default master/detail proportions.
    pub fn reset_default_split(&mut self) {
        self.split_reset_count = self.split_reset_count.saturating_add(1);
    }
}

/// Pure-Rust scroll-view model mirroring AppKit's `NSScrollView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FavoritesScrollView {
    pub identifier: String,
    pub document_view_id: String,
    pub hidden: bool,
    pub is_detail_scroll_view: bool,
}

impl FavoritesScrollView {
    /// Creates a scroll view wrapping the specified document view identifier.
    pub fn with_document_view(
        identifier: impl Into<String>,
        document_view_id: impl Into<String>,
        is_detail_scroll_view: bool,
    ) -> Self {
        Self {
            identifier: identifier.into(),
            document_view_id: document_view_id.into(),
            hidden: false,
            is_detail_scroll_view,
        }
    }
}

/// Pure-Rust representation of `VLCLibraryCollectionView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryCollectionView {
    pub identifier: String,
    pub selectable: bool,
    pub allows_empty_selection: bool,
    pub allows_multiple_selection: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub selected_indices: BTreeSet<usize>,
    pub registered_item_identifiers: Vec<String>,
    pub registered_supplementary_kinds: Vec<String>,
}

impl Default for VlcLibraryCollectionView {
    fn default() -> Self {
        Self {
            identifier: String::from("favoritesLibraryCollectionView"),
            selectable: true,
            allows_empty_selection: true,
            allows_multiple_selection: true,
            translates_autoresizing_mask_into_constraints: false,
            selected_indices: BTreeSet::new(),
            registered_item_identifiers: vec![String::from("VLCLibraryCollectionViewItemIdentifier")],
            registered_supplementary_kinds: vec![
                String::from("NSCollectionElementKindSectionHeader"),
                String::from("VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind"),
                String::from("VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewKind"),
                String::from("VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewKind"),
            ],
        }
    }
}

/// Pure-Rust representation of `NSTableView` / `VLCLibraryTableView`.
#[derive(Debug, Clone, PartialEq)]
pub struct FavoritesTableView {
    pub identifier: String,
    pub column_identifiers: Vec<String>,
    pub allows_empty_selection: bool,
    pub allows_multiple_selection: bool,
    pub has_header_view: bool,
    pub row_height: f64,
    pub selected_rows: BTreeSet<usize>,
    pub last_scrolled_row: Option<usize>,
}

impl FavoritesTableView {
    /// Creates a configured favorites table view with medium row height.
    pub fn new(
        identifier: impl Into<String>,
        column_identifier: impl Into<String>,
        allows_empty_selection: bool,
        has_header_view: bool,
    ) -> Self {
        Self {
            identifier: identifier.into(),
            column_identifiers: vec![column_identifier.into()],
            allows_empty_selection,
            allows_multiple_selection: true,
            has_header_view,
            row_height: DEFAULT_MEDIUM_TABLE_ROW_HEIGHT,
            selected_rows: BTreeSet::new(),
            last_scrolled_row: None,
        }
    }

    /// Selects a single row index (replacing existing selection unless `by_extending_selection` is true).
    pub fn select_row(&mut self, row: usize, by_extending_selection: bool) {
        if !by_extending_selection {
            self.selected_rows.clear();
        }
        self.selected_rows.insert(row);
    }

    /// Scrolls the table view so the specified row index is visible.
    pub fn scroll_row_to_visible(&mut self, row: usize) {
        self.last_scrolled_row = Some(row);
    }
}

/// Pure-Rust representation of `VLCLibraryHeaderView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHeaderView {
    pub title: String,
    pub padded: bool,
}

impl Default for VlcLibraryHeaderView {
    fn default() -> Self {
        Self::padded_header_view()
    }
}

impl VlcLibraryHeaderView {
    /// Mirrors `+[VLCLibraryHeaderView paddedHeaderView]`.
    pub fn padded_header_view() -> Self {
        Self {
            title: String::from("Favorites"),
            padded: true,
        }
    }
}

/// Favorite item counts across all media library categories queried by the view controller.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryFavoritesCounts {
    pub favorite_video_media: usize,
    pub favorite_audio_media: usize,
    pub favorite_albums: usize,
    pub favorite_artists: usize,
    pub favorite_genres: usize,
}

impl VlcLibraryFavoritesCounts {
    /// Returns `true` when at least one favorite item exists across any category.
    pub const fn has_favorites(self) -> bool {
        self.favorite_video_media > 0
            || self.favorite_audio_media > 0
            || self.favorite_albums > 0
            || self.favorite_artists > 0
            || self.favorite_genres > 0
    }

    /// Returns the total number of favorite entries across all categories.
    pub const fn total(self) -> usize {
        self.favorite_video_media
            .saturating_add(self.favorite_audio_media)
            .saturating_add(self.favorite_albums)
            .saturating_add(self.favorite_artists)
            .saturating_add(self.favorite_genres)
    }
}

/// Pure-Rust representation of `VLCLibraryFavoritesDataSource`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryFavoritesDataSource {
    pub counts: VlcLibraryFavoritesCounts,
    pub filter_string: String,
    pub items: BTreeMap<i64, FavoritesLibraryItem>,
    pub group_row_library_ids: Vec<i64>,
    pub connected: bool,
    pub reload_count: u64,
}

impl VlcLibraryFavoritesDataSource {
    /// Creates an empty favorites data source.
    pub fn new() -> Self {
        Self::default()
    }

    /// Connects the data source to library model updates.
    pub fn connect(&mut self) {
        self.connected = true;
    }

    /// Disconnects the data source from library model updates.
    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    /// Reloads cached favorite rows and increments the reload counter.
    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    /// Registers a favorite item and appends its ID to the group row order if absent.
    pub fn upsert_favorite_item(&mut self, item: FavoritesLibraryItem) {
        let library_id = item.library_id;
        self.items.insert(library_id, item);
        if !self.group_row_library_ids.contains(&library_id) {
            self.group_row_library_ids.push(library_id);
        }
    }

    /// Returns the table row index for a given library item ID, if present.
    pub fn row_for_library_item_id(&self, library_id: i64) -> Option<usize> {
        self.group_row_library_ids
            .iter()
            .position(|&id| id == library_id)
    }
}

/// Pure-Rust representation of `VLCLibraryWindow` as consumed by segment view controllers.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryWindow {
    pub window_id: String,
    pub is_favorites_segment_active: bool,
    pub favorites_view_mode: FavoritesViewMode,
    pub presented_page: FavoritesPresentedPage,
    pub shows_page_title: bool,
    pub placeholder_message: Option<String>,
    pub placeholder_constraints: Option<FavoritesLayoutConstraint>,
}

impl Default for VlcLibraryWindow {
    fn default() -> Self {
        Self::new("main_library_window")
    }
}

impl VlcLibraryWindow {
    /// Creates a new `VlcLibraryWindow` handle with the favorites segment initially inactive.
    pub fn new(window_id: impl Into<String>) -> Self {
        Self {
            window_id: window_id.into(),
            is_favorites_segment_active: false,
            favorites_view_mode: FavoritesViewMode::Grid,
            presented_page: FavoritesPresentedPage::EmptyPlaceholder,
            shows_page_title: false,
            placeholder_message: None,
            placeholder_constraints: None,
        }
    }

    /// Displays a library page inside the window.
    pub fn display_library_page(&mut self, page: FavoritesPresentedPage, shows_page_title: bool) {
        self.presented_page = page;
        self.shows_page_title = shows_page_title;
        self.placeholder_message = None;
        self.placeholder_constraints = None;
    }

    /// Displays the empty-search "no results" message.
    pub fn display_no_results_message(&mut self) {
        self.presented_page = FavoritesPresentedPage::NoResults;
        self.shows_page_title = false;
        self.placeholder_message = None;
        self.placeholder_constraints = None;
    }

    /// Displays the placeholder view with image constraints and message.
    pub fn display_library_placeholder_view(
        &mut self,
        constraints: FavoritesLayoutConstraint,
        message: impl Into<String>,
    ) {
        self.presented_page = FavoritesPresentedPage::EmptyPlaceholder;
        self.shows_page_title = false;
        self.placeholder_message = Some(message.into());
        self.placeholder_constraints = Some(constraints);
    }
}

/// Pure-Rust port of `@interface VLCLibraryFavoritesViewController`.
///
/// Inherits from `VLCLibraryAbstractMediaLibrarySegmentViewController` and conforms
/// to `VLCLibraryItemPresentingCapable`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryFavoritesViewController {
    library_window: VlcLibraryWindow,
    connected: bool,
    placeholder_image_view_size_constraints: FavoritesLayoutConstraint,

    // @property (readonly, strong) properties from VLCLibraryFavoritesViewController.h
    favorites_library_view: FavoritesView,
    favorites_library_split_view: FavoritesSplitView,
    favorites_library_collection_view_scroll_view: FavoritesScrollView,
    favorites_library_collection_view: VlcLibraryCollectionView,
    favorites_library_group_selection_table_view_scroll_view: FavoritesScrollView,
    favorites_library_group_selection_table_view: FavoritesTableView,
    favorites_library_groups_table_view_scroll_view: FavoritesScrollView,
    favorites_library_groups_table_view: FavoritesTableView,

    // @property (readwrite, strong) properties from VLCLibraryFavoritesViewController.h
    library_favorites_data_source: VlcLibraryFavoritesDataSource,
    favorites_header_view: VlcLibraryHeaderView,

    // Deferred item presentation state
    awaiting_presenting_library_id: Option<i64>,
    pending_presentation_mode: Option<PendingPresentationMode>,
}

impl VlcLibraryFavoritesViewController {
    /// Designated initializer mirroring `- (instancetype)initWithLibraryWindow:(VLCLibraryWindow *)libraryWindow;`.
    pub fn init_with_library_window(library_window: VlcLibraryWindow) -> Self {
        let favorites_library_collection_view = VlcLibraryCollectionView::default();
        let favorites_library_collection_view_scroll_view = FavoritesScrollView::with_document_view(
            "favoritesLibraryCollectionViewScrollView",
            &favorites_library_collection_view.identifier,
            false,
        );

        let favorites_library_groups_table_view = FavoritesTableView::new(
            "favoritesLibraryGroupsTableView",
            "groups",
            false,
            false,
        );
        let favorites_library_group_selection_table_view = FavoritesTableView::new(
            "favoritesLibraryGroupSelectionTableView",
            "selectedGroup",
            true,
            true,
        );

        let favorites_library_groups_table_view_scroll_view =
            FavoritesScrollView::with_document_view(
                "favoritesLibraryGroupsTableViewScrollView",
                &favorites_library_groups_table_view.identifier,
                false,
            );
        let favorites_library_group_selection_table_view_scroll_view =
            FavoritesScrollView::with_document_view(
                "favoritesLibraryGroupSelectionTableViewScrollView",
                &favorites_library_group_selection_table_view.identifier,
                true,
            );

        let mut favorites_library_split_view =
            FavoritesSplitView::new("favoritesLibrarySplitView");
        favorites_library_split_view
            .add_arranged_subview(&favorites_library_groups_table_view_scroll_view.identifier);
        favorites_library_split_view.add_arranged_subview(
            &favorites_library_group_selection_table_view_scroll_view.identifier,
        );

        let mut favorites_library_view = FavoritesView::new("favoritesLibraryView");
        favorites_library_view
            .add_subview(&favorites_library_collection_view_scroll_view.identifier);
        favorites_library_view.add_subview(&favorites_library_split_view.identifier);

        Self {
            library_window,
            connected: false,
            placeholder_image_view_size_constraints: FavoritesLayoutConstraint::default(),
            favorites_library_view,
            favorites_library_split_view,
            favorites_library_collection_view_scroll_view,
            favorites_library_collection_view,
            favorites_library_group_selection_table_view_scroll_view,
            favorites_library_group_selection_table_view,
            favorites_library_groups_table_view_scroll_view,
            favorites_library_groups_table_view,
            library_favorites_data_source: VlcLibraryFavoritesDataSource::new(),
            favorites_header_view: VlcLibraryHeaderView::padded_header_view(),
            awaiting_presenting_library_id: None,
            pending_presentation_mode: None,
        }
    }

    /// Mirrors `@property (readonly, weak) VLCLibraryWindow *libraryWindow;`.
    pub fn library_window(&self) -> &VlcLibraryWindow {
        &self.library_window
    }

    /// Mutable access to the associated `VlcLibraryWindow`.
    pub fn library_window_mut(&mut self) -> &mut VlcLibraryWindow {
        &mut self.library_window
    }

    /// Mirrors `@property (readonly) BOOL connected;` from the abstract media library base class.
    pub fn connected(&self) -> bool {
        self.connected
    }

    /// Mirrors `- (void)connect;` from `VLCLibraryAbstractMediaLibrarySegmentViewController`.
    pub fn connect(&mut self) {
        self.connected = true;
        self.library_favorites_data_source.connect();
    }

    /// Mirrors `- (void)disconnect;` from `VLCLibraryAbstractMediaLibrarySegmentViewController`.
    pub fn disconnect(&mut self) {
        self.connected = false;
        self.library_favorites_data_source.disconnect();
    }

    /// Mirrors `@property (readonly) NSArray<NSLayoutConstraint *> *placeholderImageViewSizeConstraints;`.
    pub fn placeholder_image_view_size_constraints(&self) -> FavoritesLayoutConstraint {
        self.placeholder_image_view_size_constraints
    }

    /// Mirrors `@property (readonly, strong) NSView *favoritesLibraryView;`.
    pub fn favorites_library_view(&self) -> &FavoritesView {
        &self.favorites_library_view
    }

    /// Mirrors `@property (readonly, strong) NSSplitView *favoritesLibrarySplitView;`.
    pub fn favorites_library_split_view(&self) -> &FavoritesSplitView {
        &self.favorites_library_split_view
    }

    /// Mirrors `@property (readonly, strong) NSScrollView *favoritesLibraryCollectionViewScrollView;`.
    pub fn favorites_library_collection_view_scroll_view(&self) -> &FavoritesScrollView {
        &self.favorites_library_collection_view_scroll_view
    }

    /// Mirrors `@property (readonly, strong) VLCLibraryCollectionView *favoritesLibraryCollectionView;`.
    pub fn favorites_library_collection_view(&self) -> &VlcLibraryCollectionView {
        &self.favorites_library_collection_view
    }

    /// Mirrors `@property (readonly, strong) NSScrollView *favoritesLibraryGroupSelectionTableViewScrollView;`.
    pub fn favorites_library_group_selection_table_view_scroll_view(&self) -> &FavoritesScrollView {
        &self.favorites_library_group_selection_table_view_scroll_view
    }

    /// Mirrors `@property (readonly, strong) NSTableView *favoritesLibraryGroupSelectionTableView;`.
    pub fn favorites_library_group_selection_table_view(&self) -> &FavoritesTableView {
        &self.favorites_library_group_selection_table_view
    }

    /// Mirrors `@property (readonly, strong) NSScrollView *favoritesLibraryGroupsTableViewScrollView;`.
    pub fn favorites_library_groups_table_view_scroll_view(&self) -> &FavoritesScrollView {
        &self.favorites_library_groups_table_view_scroll_view
    }

    /// Mirrors `@property (readonly, strong) NSTableView *favoritesLibraryGroupsTableView;`.
    pub fn favorites_library_groups_table_view(&self) -> &FavoritesTableView {
        &self.favorites_library_groups_table_view
    }

    /// Mirrors `@property (readwrite, strong) VLCLibraryFavoritesDataSource *libraryFavoritesDataSource;`.
    pub fn library_favorites_data_source(&self) -> &VlcLibraryFavoritesDataSource {
        &self.library_favorites_data_source
    }

    /// Mutable access to `libraryFavoritesDataSource`.
    pub fn library_favorites_data_source_mut(&mut self) -> &mut VlcLibraryFavoritesDataSource {
        &mut self.library_favorites_data_source
    }

    /// Replaces `libraryFavoritesDataSource`.
    pub fn set_library_favorites_data_source(
        &mut self,
        data_source: VlcLibraryFavoritesDataSource,
    ) {
        self.library_favorites_data_source = data_source;
    }

    /// Mirrors `@property (readwrite, strong) VLCLibraryHeaderView *favoritesHeaderView;`.
    pub fn favorites_header_view(&self) -> &VlcLibraryHeaderView {
        &self.favorites_header_view
    }

    /// Mutable access to `favoritesHeaderView`.
    pub fn favorites_header_view_mut(&mut self) -> &mut VlcLibraryHeaderView {
        &mut self.favorites_header_view
    }

    /// Replaces `favoritesHeaderView`.
    pub fn set_favorites_header_view(&mut self, header_view: VlcLibraryHeaderView) {
        self.favorites_header_view = header_view;
    }

    /// Returns `true` when any favorite video, audio, album, artist, or genre exists.
    pub fn has_favorite_items(&self) -> bool {
        self.library_favorites_data_source.counts.has_favorites()
            || !self.library_favorites_data_source.items.is_empty()
    }

    /// Presents the favorites view, reloading the data source and updating the library window
    /// to show either grid/list favorites, the no-results state, or the empty placeholder.
    ///
    /// Mirrors `- (void)presentFavoritesView;`.
    pub fn present_favorites_view(&mut self) -> FavoritesPresentedPage {
        self.library_favorites_data_source.reload_data();

        if self.has_favorite_items() {
            match self.library_window.favorites_view_mode {
                FavoritesViewMode::Grid => {
                    self.favorites_library_split_view.hidden = true;
                    self.favorites_library_collection_view_scroll_view.hidden = false;
                    self.library_window
                        .display_library_page(FavoritesPresentedPage::CollectionGrid, false);
                    FavoritesPresentedPage::CollectionGrid
                }
                FavoritesViewMode::List => {
                    self.favorites_library_split_view.hidden = false;
                    self.favorites_library_collection_view_scroll_view.hidden = true;
                    self.favorites_library_split_view.reset_default_split();
                    self.library_window
                        .display_library_page(FavoritesPresentedPage::SplitList, false);
                    FavoritesPresentedPage::SplitList
                }
            }
        } else if !self.library_favorites_data_source.filter_string.is_empty() {
            self.library_window.display_no_results_message();
            FavoritesPresentedPage::NoResults
        } else {
            self.library_window.display_library_placeholder_view(
                self.placeholder_image_view_size_constraints,
                FAVORITES_EMPTY_PLACEHOLDER_MESSAGE,
            );
            FavoritesPresentedPage::EmptyPlaceholder
        }
    }

    /// Queues presentation of a specific media library item according to the current view mode.
    ///
    /// Mirrors `- (void)presentLibraryItem:(id<VLCMediaLibraryItemProtocol>)libraryItem;`.
    pub fn present_library_item(
        &mut self,
        library_item: Option<&dyn VlcMediaLibraryItemProtocol>,
    ) -> VlcResult<()> {
        let Some(item) = library_item else {
            return Ok(());
        };

        self.awaiting_presenting_library_id = Some(item.library_id());
        self.pending_presentation_mode = Some(match self.library_window.favorites_view_mode {
            FavoritesViewMode::Grid => PendingPresentationMode::CollectionView,
            FavoritesViewMode::List => PendingPresentationMode::TableView,
        });
        Ok(())
    }

    /// Completes a pending item presentation once the data source signals collection update completion.
    ///
    /// Returns the selected table row index if in list mode and the item was found.
    pub fn complete_pending_presentation(&mut self) -> Option<usize> {
        let target_id = self.awaiting_presenting_library_id.take()?;
        let mode = self.pending_presentation_mode.take()?;

        match mode {
            PendingPresentationMode::CollectionView => None,
            PendingPresentationMode::TableView => {
                let row = self
                    .library_favorites_data_source
                    .row_for_library_item_id(target_id)?;
                self.favorites_library_groups_table_view
                    .select_row(row, false);
                self.favorites_library_groups_table_view
                    .scroll_row_to_visible(row);
                Some(row)
            }
        }
    }

    /// Handles library model reset notifications, refreshing the presented view only when
    /// the favorites segment is currently active in the owning library window.
    pub fn handle_library_model_updated(&mut self) -> Option<FavoritesPresentedPage> {
        if self.library_window.is_favorites_segment_active {
            Some(self.present_favorites_view())
        } else {
            None
        }
    }

    /// Returns the currently queued library item ID waiting for presentation, if any.
    pub fn awaiting_presenting_library_id(&self) -> Option<i64> {
        self.awaiting_presenting_library_id
    }

    /// Returns the active deferred presentation mode, if any.
    pub fn pending_presentation_mode(&self) -> Option<PendingPresentationMode> {
        self.pending_presentation_mode
    }
}

impl VlcLibraryItemPresentingCapable for VlcLibraryFavoritesViewController {
    fn present_library_item(
        &mut self,
        library_item: Option<&dyn VlcMediaLibraryItemProtocol>,
    ) -> VlcResult<()> {
        VlcLibraryFavoritesViewController::present_library_item(self, library_item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_properties_and_layout_hierarchy() {
        let window = VlcLibraryWindow::new("win-1");
        let controller = VlcLibraryFavoritesViewController::init_with_library_window(window);

        assert!(!controller.connected());
        assert_eq!(
            controller.placeholder_image_view_size_constraints(),
            FavoritesLayoutConstraint {
                width: 182.0,
                height: 114.0,
            }
        );
        assert_eq!(
            controller.favorites_library_view().subview_identifiers,
            vec![
                "favoritesLibraryCollectionViewScrollView",
                "favoritesLibrarySplitView"
            ]
        );
        assert_eq!(
            controller.favorites_library_split_view().arranged_subview_ids,
            vec![
                "favoritesLibraryGroupsTableViewScrollView",
                "favoritesLibraryGroupSelectionTableViewScrollView"
            ]
        );
        assert!(!controller.favorites_library_groups_table_view().allows_empty_selection);
        assert!(controller.favorites_library_groups_table_view().allows_multiple_selection);
        assert!(!controller.favorites_library_groups_table_view().has_header_view);
        assert!(controller.favorites_library_group_selection_table_view().has_header_view);
        assert!(controller.favorites_header_view().padded);
    }

    #[test]
    fn present_favorites_view_handles_placeholder_no_results_and_modes() {
        let mut window = VlcLibraryWindow::new("win-2");
        window.favorites_view_mode = FavoritesViewMode::Grid;
        let mut controller = VlcLibraryFavoritesViewController::init_with_library_window(window);

        // Empty + no filter -> placeholder
        assert_eq!(
            controller.present_favorites_view(),
            FavoritesPresentedPage::EmptyPlaceholder
        );
        assert_eq!(
            controller.library_window().placeholder_message.as_deref(),
            Some(FAVORITES_EMPTY_PLACEHOLDER_MESSAGE)
        );

        // Empty + active filter -> no results
        controller.library_favorites_data_source_mut().filter_string = "bach".to_owned();
        assert_eq!(
            controller.present_favorites_view(),
            FavoritesPresentedPage::NoResults
        );

        // Favorite items + Grid mode -> collection view visible, split view hidden
        controller
            .library_favorites_data_source_mut()
            .counts
            .favorite_audio_media = 3;
        assert_eq!(
            controller.present_favorites_view(),
            FavoritesPresentedPage::CollectionGrid
        );
        assert!(controller.favorites_library_split_view().hidden);
        assert!(!controller.favorites_library_collection_view_scroll_view().hidden);

        // Switch to List mode -> split view visible and reset
        controller.library_window_mut().favorites_view_mode = FavoritesViewMode::List;
        assert_eq!(
            controller.present_favorites_view(),
            FavoritesPresentedPage::SplitList
        );
        assert!(!controller.favorites_library_split_view().hidden);
        assert!(controller.favorites_library_collection_view_scroll_view().hidden);
        assert_eq!(controller.favorites_library_split_view().split_reset_count, 1);
    }

    #[test]
    fn present_library_item_and_connect_lifecycle() {
        let mut window = VlcLibraryWindow::new("win-3");
        window.favorites_view_mode = FavoritesViewMode::List;
        let mut controller = VlcLibraryFavoritesViewController::init_with_library_window(window);

        controller.connect();
        assert!(controller.connected());
        assert!(controller.library_favorites_data_source().connected);

        let item_a = FavoritesLibraryItem::new(101, "Track A", FavoritesItemKind::Media)
            .with_duration(vlc_tick_from_sec(180));
        let item_b = FavoritesLibraryItem::new(202, "Album B", FavoritesItemKind::Album);
        controller
            .library_favorites_data_source_mut()
            .upsert_favorite_item(item_a);
        controller
            .library_favorites_data_source_mut()
            .upsert_favorite_item(item_b.clone());

        // Presenting None is a no-op
        assert!(VlcLibraryItemPresentingCapable::present_library_item(&mut controller, None).is_ok());
        assert_eq!(controller.awaiting_presenting_library_id(), None);

        // Presenting item_b in List mode selects and scrolls to row 1 on completion
        assert!(
            VlcLibraryItemPresentingCapable::present_library_item(&mut controller, Some(&item_b))
                .is_ok()
        );
        assert_eq!(controller.awaiting_presenting_library_id(), Some(202));
        assert_eq!(
            controller.pending_presentation_mode(),
            Some(PendingPresentationMode::TableView)
        );

        let selected_row = controller.complete_pending_presentation();
        assert_eq!(selected_row, Some(1));
        assert!(controller
            .favorites_library_groups_table_view()
            .selected_rows
            .contains(&1));
        assert_eq!(
            controller
                .favorites_library_groups_table_view()
                .last_scrolled_row,
            Some(1)
        );
        assert_eq!(controller.awaiting_presenting_library_id(), None);

        controller.disconnect();
        assert!(!controller.connected());
        assert!(!controller.library_favorites_data_source().connected);
    }

    #[test]
    fn model_update_notification_refreshes_only_when_favorites_segment_active() {
        let window = VlcLibraryWindow::new("win-4");
        let mut controller = VlcLibraryFavoritesViewController::init_with_library_window(window);

        assert_eq!(controller.handle_library_model_updated(), None);
        assert_eq!(controller.library_favorites_data_source().reload_count, 0);

        controller.library_window_mut().is_favorites_segment_active = true;
        assert_eq!(
            controller.handle_library_model_updated(),
            Some(FavoritesPresentedPage::EmptyPlaceholder)
        );
        assert_eq!(controller.library_favorites_data_source().reload_count, 1);
    }
}
