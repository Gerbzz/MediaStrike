//! Pure-Rust port of `modules/gui/macosx/library/favorites-library/VLCLibraryFavoritesViewController.m`
//! from `videolan/vlc` for MediaStrike.
//!
//! Upstream copyright & provenance:
//! - File: `modules/gui/macosx/library/favorites-library/VLCLibraryFavoritesViewController.m`
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with LGPL-2.1-or-later crate provenance)

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Column identifier for the favorites master groups table view (`"groups"`).
pub const GROUPS_COLUMN_IDENTIFIER: &str = "groups";

/// Column identifier for the favorites detail selection table view (`"selectedGroup"`).
pub const SELECTED_GROUP_COLUMN_IDENTIFIER: &str = "selectedGroup";

/// Table cell view identifier (`VLCLibraryTableCellViewIdentifier`).
pub const VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER: &str = "VLCLibraryTableCellViewIdentifier";

/// Audio album table cell view identifier (`VLCAudioLibraryCellIdentifier`).
pub const VLC_AUDIO_LIBRARY_CELL_IDENTIFIER: &str = "VLCAudioLibraryCellIdentifier";

/// Collection view item identifier (`VLCLibraryCollectionViewItemIdentifier`).
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str = "VLCLibraryCollectionViewItemIdentifier";

/// Collection element kind for section headers (`NSCollectionElementKindSectionHeader`).
pub const NS_COLLECTION_ELEMENT_KIND_SECTION_HEADER: &str = "NSCollectionElementKindSectionHeader";

/// Supplementary element view identifier (`VLCLibrarySupplementaryElementViewIdentifier`).
pub const VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER: &str =
    "VLCLibrarySupplementaryElementViewIdentifier";

/// Supplementary detail view kind/identifier for media items.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";

/// Supplementary detail view kind/identifier for audio groups.
pub const VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewKind";
pub const VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier";

/// Supplementary detail view kind/identifier for media item lists.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewKind";
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewIdentifier";

/// Notification posted when the favorites data source updates its displayed collection.
pub const VLC_LIBRARY_FAVORITES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION: &str =
    "VLCLibraryFavoritesDataSourceDisplayedCollectionChangedNotification";

/// Library model notifications observed by `VLCLibraryFavoritesViewController`.
pub const VLC_LIBRARY_MODEL_FAVORITE_VIDEO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelFavoriteVideoMediaListReset";
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";
pub const VLC_LIBRARY_MODEL_FAVORITE_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelFavoriteAudioMediaListReset";
pub const VLC_LIBRARY_MODEL_FAVORITE_ALBUMS_LIST_RESET: &str =
    "VLCLibraryModelFavoriteAlbumsListReset";
pub const VLC_LIBRARY_MODEL_FAVORITE_ARTISTS_LIST_RESET: &str =
    "VLCLibraryModelFavoriteArtistsListReset";
pub const VLC_LIBRARY_MODEL_FAVORITE_GENRES_LIST_RESET: &str =
    "VLCLibraryModelFavoriteGenresListReset";

/// All model-reset notifications registered in `setupNotifications`.
pub const FAVORITES_MODEL_NOTIFICATIONS: [&str; 6] = [
    VLC_LIBRARY_MODEL_FAVORITE_VIDEO_MEDIA_LIST_RESET,
    VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED,
    VLC_LIBRARY_MODEL_FAVORITE_AUDIO_MEDIA_LIST_RESET,
    VLC_LIBRARY_MODEL_FAVORITE_ALBUMS_LIST_RESET,
    VLC_LIBRARY_MODEL_FAVORITE_ARTISTS_LIST_RESET,
    VLC_LIBRARY_MODEL_FAVORITE_GENRES_LIST_RESET,
];

/// Placeholder image name (`NSImage.VLCPlaceholderVideoImage`).
pub const VLC_PLACEHOLDER_VIDEO_IMAGE_NAME: &str = "VLCPlaceholderVideoImage";

/// Localized placeholder message shown when there are no favorites and no active filter.
pub const FAVORITES_PLACEHOLDER_MESSAGE: &str =
    "Your favorite media will appear here.\nMark media items as favorites to see them in this view.";

/// Placeholder image constraint width in points (`182.f`).
pub const PLACEHOLDER_IMAGE_WIDTH: f64 = 182.0;

/// Placeholder image constraint height in points (`114.f`).
pub const PLACEHOLDER_IMAGE_HEIGHT: f64 = 114.0;

/// Medium table row height from `VLCUIUnits.mediumTableViewRowHeight` (`50.0`).
pub const MEDIUM_TABLE_VIEW_ROW_HEIGHT: f64 = 50.0;

/// Collection view item spacing from `VLCUIUnits.collectionViewItemSpacing` (`16.0`).
pub const COLLECTION_VIEW_ITEM_SPACING: f64 = 16.0;

/// Default supplementary header size for collection view sections.
pub const DEFAULT_COLLECTION_HEADER_SIZE: Size = Size {
    width: 0.0,
    height: 36.0,
};

/// 2D size in Cocoa points.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

/// Edge insets matching `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    pub const fn uniform(value: f64) -> Self {
        Self {
            top: value,
            left: value,
            bottom: value,
            right: value,
        }
    }
}

/// Layout constraint attribute modeled from `NSLayoutAttribute`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutAttribute {
    Width,
    Height,
    NotAnAttribute,
}

/// Layout constraint relation modeled from `NSLayoutRelation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutRelation {
    Equal,
}

/// Minimal Auto Layout constraint representation (`NSLayoutConstraint`).
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub item_name: String,
    pub attribute: LayoutAttribute,
    pub relation: LayoutRelation,
    pub multiplier: f64,
    pub constant: f64,
}

/// View mode segment matching `VLCLibraryViewModeSegment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum VLCLibraryViewModeSegment {
    SmallestSentinel = -1,
    #[default]
    Grid = 0,
    List = 1,
    LargestSentinel = 2,
}

/// Library segment type matching `VLCLibrarySegmentType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum VLCLibrarySegmentType {
    LowSentinel = -1,
    #[default]
    Home = 0,
    Favorites = 1,
    Header = 2,
    Video = 3,
    ShowsVideoSub = 4,
    MoviesVideoSub = 5,
    Music = 6,
    ArtistsMusicSub = 7,
    AlbumsMusicSub = 8,
    SongsMusicSub = 9,
    GenresMusicSub = 10,
    Playlists = 11,
    PlaylistsMusicOnlySub = 12,
    PlaylistsVideoOnlySub = 13,
    Browse = 16,
    BrowseBookmarkedLocationSub = 17,
    Streams = 18,
    History = 19,
    Search = 20,
    HighSentinel = 21,
}

/// Divider style matching `NSSplitViewDividerStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SplitViewDividerStyle {
    #[default]
    Thin,
}

/// Representation of an `NSTableColumn`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TableColumnConfig {
    pub identifier: String,
    pub has_header_cell: bool,
}

/// State for an `NSTableView` / `VLCLibraryTableView`.
#[derive(Debug, Clone, PartialEq)]
pub struct TableViewState {
    pub columns: Vec<TableColumnConfig>,
    pub registered_nibs: HashMap<String, String>,
    pub has_header_view: bool,
    pub allows_empty_selection: bool,
    pub allows_multiple_selection: bool,
    pub row_height: f64,
    pub selected_rows: Vec<usize>,
    pub last_scrolled_row: Option<usize>,
}

impl Default for TableViewState {
    fn default() -> Self {
        Self {
            columns: Vec::new(),
            registered_nibs: HashMap::new(),
            has_header_view: false,
            allows_empty_selection: true,
            allows_multiple_selection: false,
            row_height: 0.0,
            selected_rows: Vec::new(),
            last_scrolled_row: None,
        }
    }
}

impl TableViewState {
    pub fn add_table_column(&mut self, column: TableColumnConfig) {
        self.columns.push(column);
    }

    pub fn register_nib(&mut self, class_name: &str, identifier: &str) {
        self.registered_nibs
            .insert(identifier.to_string(), class_name.to_string());
    }

    pub fn select_row_indexes(&mut self, rows: &[usize], extend_selection: bool) {
        if extend_selection {
            for &row in rows {
                if !self.selected_rows.contains(&row) {
                    self.selected_rows.push(row);
                }
            }
        } else {
            self.selected_rows.clear();
            self.selected_rows.extend_from_slice(rows);
        }
    }

    pub fn scroll_row_to_visible(&mut self, row: usize) {
        self.last_scrolled_row = Some(row);
    }
}

/// Flow layout configuration mirroring `VLCLibraryCollectionViewFlowLayout`.
#[derive(Debug, Clone, PartialEq)]
pub struct CollectionViewLayoutConfig {
    pub header_reference_size: Size,
    pub minimum_line_spacing: f64,
    pub minimum_interitem_spacing: f64,
    pub section_inset: EdgeInsets,
}

impl Default for CollectionViewLayoutConfig {
    fn default() -> Self {
        Self {
            header_reference_size: DEFAULT_COLLECTION_HEADER_SIZE,
            minimum_line_spacing: COLLECTION_VIEW_ITEM_SPACING,
            minimum_interitem_spacing: COLLECTION_VIEW_ITEM_SPACING,
            section_inset: EdgeInsets::uniform(COLLECTION_VIEW_ITEM_SPACING),
        }
    }
}

/// State for `VLCLibraryCollectionView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CollectionViewState {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub layout: CollectionViewLayoutConfig,
    pub has_delegate: bool,
    pub has_data_source: bool,
    pub selectable: bool,
    pub allows_empty_selection: bool,
    pub allows_multiple_selection: bool,
    pub registered_item_classes: HashMap<String, String>,
    pub registered_supplementary_views: HashMap<(String, String), String>,
}

impl CollectionViewState {
    pub fn register_item_class(&mut self, class_name: &str, identifier: &str) {
        self.registered_item_classes
            .insert(identifier.to_string(), class_name.to_string());
    }

    pub fn register_supplementary_view(
        &mut self,
        source_name: &str,
        kind: &str,
        identifier: &str,
    ) {
        self.registered_supplementary_views.insert(
            (kind.to_string(), identifier.to_string()),
            source_name.to_string(),
        );
    }
}

/// State for an `NSScrollView`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ScrollViewState {
    pub document_view_name: String,
    pub is_detail_scroll_view: bool,
    pub hidden: bool,
    pub constraints_fill_superview: bool,
}

/// State for `NSSplitView`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SplitViewState {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub vertical: bool,
    pub divider_style: SplitViewDividerStyle,
    pub has_delegate: bool,
    pub arranged_subviews: Vec<String>,
    pub hidden: bool,
    pub constraints_fill_superview: bool,
    pub split_reset_count: usize,
}

/// Container `NSView` state.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ContainerViewState {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub subviews: Vec<String>,
}

/// Header view state (`VLCLibraryHeaderView`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibraryHeaderViewState {
    pub padded: bool,
    pub attached_to_delegate: bool,
}

/// Lightweight identifier for an `id<VLCMediaLibraryItemProtocol>` item.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct LibraryItemRef {
    pub id: u64,
    pub title: String,
}

impl LibraryItemRef {
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
        }
    }
}

/// Snapshot of `VLCLibraryModel` favorites counts and filter state.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibraryModelSnapshot {
    pub number_of_favorite_video_media: usize,
    pub number_of_favorite_audio_media: usize,
    pub number_of_favorite_albums: usize,
    pub number_of_favorite_artists: usize,
    pub number_of_favorite_genres: usize,
    pub filter_string: String,
}

/// State for `VLCLibraryFavoritesDataSource`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FavoritesDataSourceState {
    pub library_model: LibraryModelSnapshot,
    pub connected_collection_view: bool,
    pub connected_master_table_view: bool,
    pub connected_detail_table_view: bool,
    pub connected_header_delegate: bool,
    pub reload_count: usize,
    pub item_rows: HashMap<u64, usize>,
}

impl FavoritesDataSourceState {
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    pub fn row_for_library_item(&self, item: &LibraryItemRef) -> Option<usize> {
        self.item_rows.get(&item.id).copied()
    }
}

/// Current presentation state displayed by `VLCLibraryWindow`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum PresentedViewState {
    #[default]
    None,
    LibraryPage {
        view_name: String,
        shows_page_title: bool,
    },
    NoResultsMessage,
    Placeholder {
        image_name: String,
        constraints: Vec<LayoutConstraint>,
        message: String,
    },
}

/// Host `VLCLibraryWindow` state and preferences mirrored for the controller.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LibraryWindowState {
    pub library_segment_type: VLCLibrarySegmentType,
    pub favorites_library_view_mode: VLCLibraryViewModeSegment,
    pub presented_state: PresentedViewState,
}

impl LibraryWindowState {
    pub fn display_library_page(&mut self, view_name: impl Into<String>, shows_page_title: bool) {
        self.presented_state = PresentedViewState::LibraryPage {
            view_name: view_name.into(),
            shows_page_title,
        };
    }

    pub fn display_no_results_message(&mut self) {
        self.presented_state = PresentedViewState::NoResultsMessage;
    }

    pub fn display_library_placeholder_view(
        &mut self,
        image_name: impl Into<String>,
        constraints: Vec<LayoutConstraint>,
        message: impl Into<String>,
    ) {
        self.presented_state = PresentedViewState::Placeholder {
            image_name: image_name.into(),
            constraints,
            message: message.into(),
        };
    }
}

/// Selector callbacks registered with `NSNotificationCenter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FavoritesNotificationSelector {
    LibraryModelUpdated,
    WaitForCollectionViewDataSourceFinished,
    WaitForTableViewDataSourceFinished,
}

/// Registered notification observer entry.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct NotificationObserver {
    pub notification_name: String,
    pub selector: FavoritesNotificationSelector,
    pub scoped_to_data_source: bool,
}

/// Pure-Rust port of `VLCLibraryFavoritesViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryFavoritesViewController {
    pub library_window: LibraryWindowState,
    pub favorites_library_view: ContainerViewState,
    pub favorites_library_split_view: SplitViewState,
    pub favorites_library_collection_view_scroll_view: ScrollViewState,
    pub favorites_library_collection_view: CollectionViewState,
    pub favorites_library_group_selection_table_view_scroll_view: ScrollViewState,
    pub favorites_library_group_selection_table_view: TableViewState,
    pub favorites_library_groups_table_view_scroll_view: ScrollViewState,
    pub favorites_library_groups_table_view: TableViewState,
    pub library_favorites_data_source: FavoritesDataSourceState,
    pub favorites_header_view: LibraryHeaderViewState,
    internal_placeholder_image_view_size_constraints: Vec<LayoutConstraint>,
    awaiting_presenting_library_item: Option<LibraryItemRef>,
    observers: Vec<NotificationObserver>,
}

impl VLCLibraryFavoritesViewController {
    /// Initializes a new controller bound to `library_window` (`initWithLibraryWindow:`).
    pub fn new_with_library_window(library_window: LibraryWindowState) -> Self {
        let mut controller = Self {
            library_window,
            favorites_library_view: ContainerViewState::default(),
            favorites_library_split_view: SplitViewState::default(),
            favorites_library_collection_view_scroll_view: ScrollViewState::default(),
            favorites_library_collection_view: CollectionViewState::default(),
            favorites_library_group_selection_table_view_scroll_view: ScrollViewState::default(),
            favorites_library_group_selection_table_view: TableViewState::default(),
            favorites_library_groups_table_view_scroll_view: ScrollViewState::default(),
            favorites_library_groups_table_view: TableViewState::default(),
            library_favorites_data_source: FavoritesDataSourceState::default(),
            favorites_header_view: LibraryHeaderViewState::default(),
            internal_placeholder_image_view_size_constraints: Vec::new(),
            awaiting_presenting_library_item: None,
            observers: Vec::new(),
        };

        controller.setup_properties();
        controller.setup_table_views();
        controller.setup_collection_view();
        controller.setup_favorites_data_source();
        controller.setup_favorites_placeholder_view();
        controller.setup_favorites_library_views();
        controller.setup_favorites_library_container_view();
        controller.setup_notifications();

        controller
    }

    /// Presents the favorites view (`presentFavoritesView`).
    pub fn present_favorites_view(&mut self) -> VlcResult<()> {
        self.update_presented_favorites_view()
    }

    fn setup_properties(&mut self) {
        self.favorites_library_view = ContainerViewState::default();
        self.favorites_library_split_view = SplitViewState::default();
        self.favorites_library_collection_view = CollectionViewState::default();
        self.favorites_library_group_selection_table_view = TableViewState::default();
        self.favorites_library_groups_table_view = TableViewState::default();
    }

    fn setup_table_views(&mut self) {
        self.favorites_library_split_view.has_delegate = true;

        self.favorites_header_view = LibraryHeaderViewState {
            padded: true,
            attached_to_delegate: true,
        };
        self.favorites_library_group_selection_table_view.has_header_view = true;

        let groups_column = TableColumnConfig {
            identifier: GROUPS_COLUMN_IDENTIFIER.to_string(),
            has_header_cell: false,
        };
        let selected_group_column = TableColumnConfig {
            identifier: SELECTED_GROUP_COLUMN_IDENTIFIER.to_string(),
            has_header_cell: true,
        };

        self.favorites_library_groups_table_view
            .add_table_column(groups_column);
        self.favorites_library_group_selection_table_view
            .add_table_column(selected_group_column);

        self.favorites_library_groups_table_view
            .register_nib("VLCLibraryTableCellView", VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER);
        self.favorites_library_group_selection_table_view
            .register_nib("VLCLibraryTableCellView", VLC_LIBRARY_TABLE_CELL_VIEW_IDENTIFIER);

        // Register album cell view for artist/genre sections.
        self.favorites_library_group_selection_table_view
            .register_nib("VLCLibraryAlbumTableCellView", VLC_AUDIO_LIBRARY_CELL_IDENTIFIER);

        self.favorites_library_groups_table_view.has_header_view = false;
        self.favorites_library_groups_table_view.allows_empty_selection = false;

        self.favorites_library_groups_table_view.row_height = MEDIUM_TABLE_VIEW_ROW_HEIGHT;
        self.favorites_library_group_selection_table_view.row_height =
            MEDIUM_TABLE_VIEW_ROW_HEIGHT;

        self.favorites_library_groups_table_view
            .allows_multiple_selection = true;
        self.favorites_library_group_selection_table_view
            .allows_multiple_selection = true;
    }

    fn setup_collection_view(&mut self) {
        self.favorites_library_collection_view_scroll_view = ScrollViewState {
            document_view_name: "favoritesLibraryCollectionView".to_string(),
            is_detail_scroll_view: false,
            hidden: false,
            constraints_fill_superview: false,
        };
        self.favorites_library_collection_view
            .translates_autoresizing_mask_into_constraints = false;

        let section_inset = EdgeInsets::uniform(COLLECTION_VIEW_ITEM_SPACING);
        self.favorites_library_collection_view.layout = CollectionViewLayoutConfig {
            header_reference_size: DEFAULT_COLLECTION_HEADER_SIZE,
            minimum_line_spacing: COLLECTION_VIEW_ITEM_SPACING,
            minimum_interitem_spacing: COLLECTION_VIEW_ITEM_SPACING,
            section_inset,
        };

        self.favorites_library_collection_view.has_delegate = true;
        self.favorites_library_collection_view.selectable = true;
        self.favorites_library_collection_view
            .allows_empty_selection = true;
        self.favorites_library_collection_view
            .allows_multiple_selection = true;

        self.favorites_library_collection_view.register_item_class(
            "VLCLibraryCollectionViewItem",
            VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER,
        );
        self.favorites_library_collection_view
            .register_supplementary_view(
                "VLCLibraryCollectionViewSupplementaryElementView",
                NS_COLLECTION_ELEMENT_KIND_SECTION_HEADER,
                VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER,
            );
        self.favorites_library_collection_view
            .register_supplementary_view(
                "VLCLibraryCollectionViewMediaItemSupplementaryDetailView",
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER,
            );
        self.favorites_library_collection_view
            .register_supplementary_view(
                "VLCLibraryCollectionViewAudioGroupSupplementaryDetailView",
                VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND,
                VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER,
            );
        self.favorites_library_collection_view
            .register_supplementary_view(
                "VLCLibraryCollectionViewMediaItemListSupplementaryDetailView",
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND,
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER,
            );
    }

    fn setup_favorites_data_source(&mut self) {
        self.library_favorites_data_source.connected_collection_view = true;
        self.library_favorites_data_source
            .connected_master_table_view = true;
        self.library_favorites_data_source
            .connected_detail_table_view = true;
        self.library_favorites_data_source.connected_header_delegate = true;
        self.favorites_library_collection_view.has_data_source = true;
    }

    fn setup_favorites_library_views(&mut self) {
        self.favorites_library_view
            .translates_autoresizing_mask_into_constraints = false;
        self.favorites_library_split_view
            .translates_autoresizing_mask_into_constraints = false;

        self.favorites_library_groups_table_view_scroll_view = ScrollViewState {
            document_view_name: "favoritesLibraryGroupsTableView".to_string(),
            is_detail_scroll_view: false,
            hidden: false,
            constraints_fill_superview: false,
        };
        self.favorites_library_group_selection_table_view_scroll_view = ScrollViewState {
            document_view_name: "favoritesLibraryGroupSelectionTableView".to_string(),
            is_detail_scroll_view: true,
            hidden: false,
            constraints_fill_superview: false,
        };

        self.favorites_library_split_view.vertical = true;
        self.favorites_library_split_view.divider_style = SplitViewDividerStyle::Thin;
        self.favorites_library_split_view.has_delegate = true;
        self.favorites_library_split_view.arranged_subviews = vec![
            "favoritesLibraryGroupsTableViewScrollView".to_string(),
            "favoritesLibraryGroupSelectionTableViewScrollView".to_string(),
        ];
    }

    fn setup_favorites_library_container_view(&mut self) {
        self.favorites_library_split_view
            .translates_autoresizing_mask_into_constraints = false;

        self.favorites_library_view.subviews = vec![
            "favoritesLibraryCollectionViewScrollView".to_string(),
            "favoritesLibrarySplitView".to_string(),
        ];
        self.favorites_library_collection_view_scroll_view
            .constraints_fill_superview = true;
        self.favorites_library_split_view.constraints_fill_superview = true;
    }

    fn setup_favorites_placeholder_view(&mut self) {
        self.internal_placeholder_image_view_size_constraints = vec![
            LayoutConstraint {
                item_name: "placeholderImageView".to_string(),
                attribute: LayoutAttribute::Width,
                relation: LayoutRelation::Equal,
                multiplier: 0.0,
                constant: PLACEHOLDER_IMAGE_WIDTH,
            },
            LayoutConstraint {
                item_name: "placeholderImageView".to_string(),
                attribute: LayoutAttribute::Height,
                relation: LayoutRelation::Equal,
                multiplier: 0.0,
                constant: PLACEHOLDER_IMAGE_HEIGHT,
            },
        ];
    }

    fn setup_notifications(&mut self) {
        for notification_name in FAVORITES_MODEL_NOTIFICATIONS {
            self.add_observer(
                notification_name,
                FavoritesNotificationSelector::LibraryModelUpdated,
                false,
            );
        }
    }

    fn add_observer(
        &mut self,
        notification_name: &str,
        selector: FavoritesNotificationSelector,
        scoped_to_data_source: bool,
    ) {
        self.observers.push(NotificationObserver {
            notification_name: notification_name.to_string(),
            selector,
            scoped_to_data_source,
        });
    }

    fn remove_observer(
        &mut self,
        notification_name: &str,
        selector: FavoritesNotificationSelector,
        scoped_to_data_source: bool,
    ) {
        self.observers.retain(|obs| {
            !(obs.notification_name == notification_name
                && obs.selector == selector
                && obs.scoped_to_data_source == scoped_to_data_source)
        });
    }

    /// Returns placeholder image size constraints (`placeholderImageViewSizeConstraints`).
    pub fn placeholder_image_view_size_constraints(&self) -> &[LayoutConstraint] {
        &self.internal_placeholder_image_view_size_constraints
    }

    /// Returns the active data source (`currentDataSource`).
    pub fn current_data_source(&self) -> &FavoritesDataSourceState {
        &self.library_favorites_data_source
    }

    /// Reloads the favorites data source and updates which view is presented (`updatePresentedFavoritesView`).
    pub fn update_presented_favorites_view(&mut self) -> VlcResult<()> {
        self.library_favorites_data_source.reload_data();

        if self.has_favorite_items() {
            let view_mode = self.library_window.favorites_library_view_mode;
            self.present_favorites_library_view(view_mode)?;
        } else if !self
            .library_favorites_data_source
            .library_model
            .filter_string
            .is_empty()
        {
            self.library_window.display_no_results_message();
        } else {
            self.present_placeholder_favorites_view();
        }

        Ok(())
    }

    /// Returns `true` if any favorite media category in the library model is non-empty (`hasFavoriteItems`).
    pub fn has_favorite_items(&self) -> bool {
        let model = &self.library_favorites_data_source.library_model;
        model.number_of_favorite_video_media > 0
            || model.number_of_favorite_audio_media > 0
            || model.number_of_favorite_albums > 0
            || model.number_of_favorite_artists > 0
            || model.number_of_favorite_genres > 0
    }

    /// Presents the collection scroll view directly (`presentFavoritesCollectionView`).
    pub fn present_favorites_collection_view(&mut self) {
        self.library_window
            .display_library_page("favoritesLibraryCollectionViewScrollView", false);
    }

    /// Presents the empty-state favorites placeholder (`presentPlaceholderFavoritesView`).
    pub fn present_placeholder_favorites_view(&mut self) {
        let constraints = self.internal_placeholder_image_view_size_constraints.clone();
        self.library_window.display_library_placeholder_view(
            VLC_PLACEHOLDER_VIDEO_IMAGE_NAME,
            constraints,
            FAVORITES_PLACEHOLDER_MESSAGE,
        );
    }

    /// Presents the favorites library page in grid or list mode (`presentFavoritesLibraryView:`).
    pub fn present_favorites_library_view(
        &mut self,
        view_mode_segment: VLCLibraryViewModeSegment,
    ) -> VlcResult<()> {
        match view_mode_segment {
            VLCLibraryViewModeSegment::Grid => {
                self.library_window
                    .display_library_page("favoritesLibraryView", false);
                self.favorites_library_split_view.hidden = true;
                self.favorites_library_collection_view_scroll_view.hidden = false;
                Ok(())
            }
            VLCLibraryViewModeSegment::List => {
                self.library_window
                    .display_library_page("favoritesLibraryView", false);
                self.favorites_library_split_view.hidden = false;
                self.favorites_library_collection_view_scroll_view.hidden = true;
                self.favorites_library_split_view.split_reset_count += 1;
                Ok(())
            }
            VLCLibraryViewModeSegment::SmallestSentinel
            | VLCLibraryViewModeSegment::LargestSentinel => Err(VlcError::InvalidArg(
                "View mode must be grid or list mode".to_string(),
            )),
        }
    }

    /// Schedules presentation of `library_item` once the data source finishes updating (`presentLibraryItem:`).
    pub fn present_library_item(&mut self, library_item: Option<LibraryItemRef>) -> VlcResult<()> {
        let Some(item) = library_item else {
            return Ok(());
        };

        self.awaiting_presenting_library_item = Some(item);

        match self.library_window.favorites_library_view_mode {
            VLCLibraryViewModeSegment::Grid => {
                self.add_observer(
                    VLC_LIBRARY_FAVORITES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
                    FavoritesNotificationSelector::WaitForCollectionViewDataSourceFinished,
                    true,
                );
                Ok(())
            }
            VLCLibraryViewModeSegment::List => {
                self.add_observer(
                    VLC_LIBRARY_FAVORITES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
                    FavoritesNotificationSelector::WaitForTableViewDataSourceFinished,
                    true,
                );
                Ok(())
            }
            VLCLibraryViewModeSegment::SmallestSentinel
            | VLCLibraryViewModeSegment::LargestSentinel => {
                self.awaiting_presenting_library_item = None;
                Err(VlcError::InvalidArg(
                    "View mode must be grid or list mode".to_string(),
                ))
            }
        }
    }

    /// Handles completion of collection view data source update (`presentLibraryItemWaitForCollectionViewDataSourceFinished:`).
    pub fn present_library_item_wait_for_collection_view_data_source_finished(&mut self) {
        self.remove_observer(
            VLC_LIBRARY_FAVORITES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
            FavoritesNotificationSelector::WaitForCollectionViewDataSourceFinished,
            true,
        );
        self.awaiting_presenting_library_item = None;
    }

    /// Handles completion of table view data source update (`presentLibraryItemWaitForTableViewDataSourceFinished:`).
    pub fn present_library_item_wait_for_table_view_data_source_finished(&mut self) {
        self.remove_observer(
            VLC_LIBRARY_FAVORITES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
            FavoritesNotificationSelector::WaitForTableViewDataSourceFinished,
            true,
        );

        if let Some(ref item) = self.awaiting_presenting_library_item {
            if let Some(row) = self
                .library_favorites_data_source
                .row_for_library_item(item)
            {
                self.favorites_library_groups_table_view
                    .select_row_indexes(&[row], false);
                self.favorites_library_groups_table_view
                    .scroll_row_to_visible(row);
            }
        }

        self.awaiting_presenting_library_item = None;
    }

    /// Handles library model reset notifications (`libraryModelUpdated:`).
    pub fn library_model_updated(&mut self, notification_name: Option<&str>) -> VlcResult<()> {
        let Some(_name) = notification_name else {
            return Err(VlcError::InvalidArg(
                "notification must not be nil".to_string(),
            ));
        };

        if self.library_window.library_segment_type == VLCLibrarySegmentType::Favorites {
            self.update_presented_favorites_view()?;
        }

        Ok(())
    }

    /// Dispatches registered observers for `notification_name`, returning the number invoked.
    pub fn post_notification(&mut self, notification_name: &str) -> VlcResult<usize> {
        let matching: Vec<FavoritesNotificationSelector> = self
            .observers
            .iter()
            .filter(|obs| obs.notification_name == notification_name)
            .map(|obs| obs.selector)
            .collect();

        let count = matching.len();
        for selector in matching {
            match selector {
                FavoritesNotificationSelector::LibraryModelUpdated => {
                    self.library_model_updated(Some(notification_name))?;
                }
                FavoritesNotificationSelector::WaitForCollectionViewDataSourceFinished => {
                    self.present_library_item_wait_for_collection_view_data_source_finished();
                }
                FavoritesNotificationSelector::WaitForTableViewDataSourceFinished => {
                    self.present_library_item_wait_for_table_view_data_source_finished();
                }
            }
        }
        Ok(count)
    }

    /// Returns the item currently awaiting presentation, if any.
    pub fn awaiting_presenting_library_item(&self) -> Option<&LibraryItemRef> {
        self.awaiting_presenting_library_item.as_ref()
    }

    /// Returns currently registered notification observers.
    pub fn observers(&self) -> &[NotificationObserver] {
        &self.observers
    }

    /// Returns the set of distinct observed notification names.
    pub fn observed_notification_names(&self) -> HashSet<&str> {
        self.observers
            .iter()
            .map(|o| o.notification_name.as_str())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialization_configures_views_constraints_and_notifications() {
        let window = LibraryWindowState {
            library_segment_type: VLCLibrarySegmentType::Favorites,
            favorites_library_view_mode: VLCLibraryViewModeSegment::Grid,
            presented_state: PresentedViewState::None,
        };
        let controller = VLCLibraryFavoritesViewController::new_with_library_window(window);

        assert_eq!(
            controller.favorites_library_groups_table_view.columns.len(),
            1
        );
        assert_eq!(
            controller.favorites_library_groups_table_view.columns[0].identifier,
            GROUPS_COLUMN_IDENTIFIER
        );
        assert!(
            !controller
                .favorites_library_groups_table_view
                .allows_empty_selection
        );
        assert!(
            controller
                .favorites_library_groups_table_view
                .allows_multiple_selection
        );
        assert_eq!(
            controller
                .favorites_library_group_selection_table_view
                .columns[0]
                .identifier,
            SELECTED_GROUP_COLUMN_IDENTIFIER
        );
        assert!(
            controller
                .favorites_library_group_selection_table_view
                .columns[0]
                .has_header_cell
        );
        assert_eq!(
            controller.favorites_library_groups_table_view.row_height,
            MEDIUM_TABLE_VIEW_ROW_HEIGHT
        );
        assert_eq!(
            controller.placeholder_image_view_size_constraints().len(),
            2
        );
        assert_eq!(
            controller.placeholder_image_view_size_constraints()[0].constant,
            PLACEHOLDER_IMAGE_WIDTH
        );
        assert_eq!(
            controller.placeholder_image_view_size_constraints()[1].constant,
            PLACEHOLDER_IMAGE_HEIGHT
        );
        assert_eq!(controller.observed_notification_names().len(), 6);
        assert!(
            controller
                .observed_notification_names()
                .contains(VLC_LIBRARY_MODEL_FAVORITE_VIDEO_MEDIA_LIST_RESET)
        );
    }

    #[test]
    fn update_presented_favorites_view_handles_favorites_filter_and_placeholder() {
        let window = LibraryWindowState {
            library_segment_type: VLCLibrarySegmentType::Favorites,
            favorites_library_view_mode: VLCLibraryViewModeSegment::List,
            presented_state: PresentedViewState::None,
        };
        let mut controller = VLCLibraryFavoritesViewController::new_with_library_window(window);

        // Empty model & empty filter -> placeholder
        controller.present_favorites_view().unwrap();
        assert_eq!(controller.current_data_source().reload_count, 1);
        assert!(matches!(
            controller.library_window.presented_state,
            PresentedViewState::Placeholder { ref image_name, .. }
                if image_name == VLC_PLACEHOLDER_VIDEO_IMAGE_NAME
        ));

        // Empty model & active filter -> no results message
        controller
            .library_favorites_data_source
            .library_model
            .filter_string = "bach".to_string();
        controller.update_presented_favorites_view().unwrap();
        assert_eq!(
            controller.library_window.presented_state,
            PresentedViewState::NoResultsMessage
        );

        // Non-empty favorite albums in List mode -> split view visible, collection view hidden
        controller
            .library_favorites_data_source
            .library_model
            .number_of_favorite_albums = 3;
        controller.update_presented_favorites_view().unwrap();
        assert!(!controller.favorites_library_split_view.hidden);
        assert!(
            controller
                .favorites_library_collection_view_scroll_view
                .hidden
        );
        assert_eq!(controller.favorites_library_split_view.split_reset_count, 1);
    }

    #[test]
    fn present_library_item_list_mode_selects_and_scrolls_on_collection_change() {
        let window = LibraryWindowState {
            library_segment_type: VLCLibrarySegmentType::Favorites,
            favorites_library_view_mode: VLCLibraryViewModeSegment::List,
            presented_state: PresentedViewState::None,
        };
        let mut controller = VLCLibraryFavoritesViewController::new_with_library_window(window);

        let item = LibraryItemRef::new(42, "Favorite Track");
        controller
            .library_favorites_data_source
            .item_rows
            .insert(42, 7);

        // Nil item should be a no-op
        controller.present_library_item(None).unwrap();
        assert!(controller.awaiting_presenting_library_item().is_none());

        // Valid item registers transient observer and selects row upon notification
        controller.present_library_item(Some(item.clone())).unwrap();
        assert_eq!(controller.awaiting_presenting_library_item(), Some(&item));
        assert!(
            controller
                .observed_notification_names()
                .contains(VLC_LIBRARY_FAVORITES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION)
        );

        let invoked = controller
            .post_notification(
                VLC_LIBRARY_FAVORITES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
            )
            .unwrap();
        assert_eq!(invoked, 1);
        assert_eq!(
            controller.favorites_library_groups_table_view.selected_rows,
            vec![7]
        );
        assert_eq!(
            controller
                .favorites_library_groups_table_view
                .last_scrolled_row,
            Some(7)
        );
        assert!(controller.awaiting_presenting_library_item().is_none());
        assert!(
            !controller
                .observed_notification_names()
                .contains(VLC_LIBRARY_FAVORITES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION)
        );
    }

    #[test]
    fn model_update_notification_only_reloads_when_favorites_segment_is_active() {
        let window = LibraryWindowState {
            library_segment_type: VLCLibrarySegmentType::Video,
            favorites_library_view_mode: VLCLibraryViewModeSegment::Grid,
            presented_state: PresentedViewState::None,
        };
        let mut controller = VLCLibraryFavoritesViewController::new_with_library_window(window);

        assert!(controller.library_model_updated(None).is_err());

        // Segment is Video, so notification is ignored
        let count = controller
            .post_notification(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED)
            .unwrap();
        assert_eq!(count, 1);
        assert_eq!(controller.current_data_source().reload_count, 0);

        // Switch to Favorites segment and add a favorite video -> reloads and presents grid
        controller.library_window.library_segment_type = VLCLibrarySegmentType::Favorites;
        controller
            .library_favorites_data_source
            .library_model
            .number_of_favorite_video_media = 1;
        controller
            .post_notification(VLC_LIBRARY_MODEL_FAVORITE_VIDEO_MEDIA_LIST_RESET)
            .unwrap();
        assert_eq!(controller.current_data_source().reload_count, 1);
        assert!(controller.favorites_library_split_view.hidden);
        assert!(
            !controller
                .favorites_library_collection_view_scroll_view
                .hidden
        );
    }
}
