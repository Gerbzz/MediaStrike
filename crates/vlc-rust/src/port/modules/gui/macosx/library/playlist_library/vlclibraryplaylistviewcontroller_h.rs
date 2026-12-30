//! Pure-Rust port of `modules/gui/macosx/library/playlist-library/VLCLibraryPlaylistViewController.h`.
//!
//! Upstream `videolan/vlc` provenance:
//! - Path: `modules/gui/macosx/library/playlist-library/VLCLibraryPlaylistViewController.h`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later
//!
//! Declares `VLCLibraryPlaylistViewController`, a subclass of
//! `VLCLibraryAbstractMediaLibrarySegmentViewController` conforming to
//! `NSSplitViewDelegate`. It owns the split-pane master/detail table views,
//! collection grid view, data source, view delegates, and detail header view
//! for the macOS media library playlists segment.

use crate::prelude::*;

/// Pure-Rust mirror of `enum vlc_ml_playlist_type_t` from `include/vlc_media_library.h`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlPlaylistType {
    /// `VLC_ML_PLAYLIST_TYPE_ALL`: Playlist containing any kind of tracks.
    #[default]
    All = 0,
    /// `VLC_ML_PLAYLIST_TYPE_AUDIO`: Playlist containing at least one audio track.
    Audio = 1,
    /// `VLC_ML_PLAYLIST_TYPE_VIDEO`: Playlist containing at least one video track.
    Video = 2,
    /// `VLC_ML_PLAYLIST_TYPE_AUDIO_ONLY`: Playlist containing audio tracks only.
    AudioOnly = 3,
    /// `VLC_ML_PLAYLIST_TYPE_VIDEO_ONLY`: Playlist containing video tracks only.
    VideoOnly = 4,
}

impl VlcMlPlaylistType {
    /// Converts a raw `vlc_ml_playlist_type_t` discriminant into `Self`.
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::All),
            1 => Some(Self::Audio),
            2 => Some(Self::Video),
            3 => Some(Self::AudioOnly),
            4 => Some(Self::VideoOnly),
            _ => None,
        }
    }

    /// Returns the raw C enum discriminant.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns the upstream placeholder message associated with this playlist type.
    pub const fn placeholder_message(self) -> &'static str {
        match self {
            Self::All => {
                "Your playlists will appear here.\nGo to the Browse section to add playlists you love."
            }
            Self::Audio | Self::AudioOnly => {
                "Your music playlists will appear here.\nGo to the Browse section to add playlists you love."
            }
            Self::Video | Self::VideoOnly => {
                "Your video playlists will appear here.\nGo to the Browse section to add playlists you love."
            }
        }
    }
}

impl TryFrom<i32> for VlcMlPlaylistType {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown vlc_ml_playlist_type_t discriminant: {value}"))
        })
    }
}

/// Placeholder image size constraint dimension inherited from
/// `VLCLibraryAbstractMediaLibrarySegmentViewController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaylistLayoutAttribute {
    Width,
    Height,
}

/// Pure-Rust value model of an `NSLayoutConstraint` for placeholder sizing.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistLayoutConstraint {
    pub attribute: PlaylistLayoutAttribute,
    pub constant: f64,
    pub multiplier: f64,
    pub active: bool,
}

impl PlaylistLayoutConstraint {
    /// Creates an active fixed-dimension constraint with multiplier `0.0`.
    pub const fn fixed(attribute: PlaylistLayoutAttribute, constant: f64) -> Self {
        Self {
            attribute,
            constant,
            multiplier: 0.0,
            active: true,
        }
    }
}

/// Default square placeholder image dimension (149 pt) used by the playlist controller.
pub const PLAYLIST_PLACEHOLDER_IMAGE_SIZE: f64 = 149.0;

/// View mode segment for presenting playlists (list split view vs. grid collection view).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistViewMode {
    #[default]
    List,
    Grid,
}

/// Divider style mirroring `NSSplitViewDividerStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SplitViewDividerStyle {
    Thick,
    #[default]
    Thin,
    PaneSplitter,
}

/// Lightweight view state mirroring `NSView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistView {
    pub identifier: String,
    pub hidden: bool,
    pub subviews: Vec<String>,
}

impl PlaylistView {
    /// Creates a new visible view with the given identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
            subviews: Vec::new(),
        }
    }
}

/// Lightweight split-view state mirroring `NSSplitView`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistSplitView {
    pub identifier: String,
    pub vertical: bool,
    pub divider_style: SplitViewDividerStyle,
    pub hidden: bool,
    pub arranged_subviews: Vec<String>,
    pub divider_position: f64,
}

impl PlaylistSplitView {
    /// Creates the default vertical thin-divider two-pane split view.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            vertical: true,
            divider_style: SplitViewDividerStyle::Thin,
            hidden: false,
            arranged_subviews: Vec::new(),
            divider_position: 240.0,
        }
    }
}

/// Lightweight scroll-view state mirroring `NSScrollView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistScrollView {
    pub identifier: String,
    pub document_view_identifier: String,
    pub hidden: bool,
}

impl PlaylistScrollView {
    /// Creates a scroll view wrapping `document_view_identifier`.
    pub fn with_document_view(
        identifier: impl Into<String>,
        document_view_identifier: impl Into<String>,
    ) -> Self {
        Self {
            identifier: identifier.into(),
            document_view_identifier: document_view_identifier.into(),
            hidden: false,
        }
    }
}

/// Pure-Rust representation of `VLCLibraryTableView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryTableView {
    pub identifier: String,
    pub column_identifiers: Vec<String>,
    pub allows_empty_selection: bool,
    pub allows_multiple_selection: bool,
    pub has_header_view: bool,
    pub row_height: f64,
    pub dragged_types: Vec<String>,
}

impl VlcLibraryTableView {
    /// Creates a table view configured with default VLC library properties.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            column_identifiers: Vec::new(),
            allows_empty_selection: true,
            allows_multiple_selection: false,
            has_header_view: true,
            row_height: 50.0,
            dragged_types: Vec::new(),
        }
    }
}

/// Pure-Rust representation of `VLCLibraryCollectionView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryCollectionView {
    pub identifier: String,
    pub selectable: bool,
    pub allows_multiple_selection: bool,
    pub allows_empty_selection: bool,
}

impl VlcLibraryCollectionView {
    /// Creates a selectable collection view configured for playlist items.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            selectable: true,
            allows_multiple_selection: true,
            allows_empty_selection: true,
        }
    }
}

/// Pure-Rust representation of `VLCLibraryHeaderView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHeaderView {
    pub padded: bool,
    pub hides_title: bool,
    pub title: Option<String>,
    pub detail: Option<String>,
}

impl Default for VlcLibraryHeaderView {
    fn default() -> Self {
        Self {
            padded: true,
            hides_title: true,
            title: None,
            detail: None,
        }
    }
}

/// Pure-Rust representation of `VLCLibraryPlaylistDataSource`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryPlaylistDataSource {
    pub playlist_type: VlcMlPlaylistType,
    pub connected: bool,
    pub reload_count: usize,
    pub playlist_count: usize,
    pub filter_string: String,
    pub active_playlist_title: Option<String>,
    pub master_table_view_id: Option<String>,
    pub detail_table_view_id: Option<String>,
    pub collection_view_ids: Vec<String>,
}

impl VlcLibraryPlaylistDataSource {
    /// Connects the data source to media library notifications.
    pub fn connect(&mut self) {
        self.connected = true;
    }

    /// Disconnects the data source from media library notifications.
    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    /// Reloads cached playlist data from the library model.
    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }
}

/// Pure-Rust representation of `VLCLibraryCollectionViewDelegate`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryCollectionViewDelegate {
    pub collection_view_id: String,
}

impl VlcLibraryCollectionViewDelegate {
    /// Binds the delegate to a collection view identifier.
    pub fn with_collection_view(collection_view_id: impl Into<String>) -> Self {
        Self {
            collection_view_id: collection_view_id.into(),
        }
    }
}

/// Pure-Rust representation of `VLCLibraryMasterDetailViewTableViewDelegate`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryMasterDetailViewTableViewDelegate {
    pub selected_master_row: Option<usize>,
}

/// Pure-Rust representation of `VLCLibraryTwoPaneSplitViewDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryTwoPaneSplitViewDelegate {
    pub default_split_ratio: f64,
    pub min_master_width: f64,
    pub max_master_width: f64,
    pub resets_applied: usize,
}

impl Default for VlcLibraryTwoPaneSplitViewDelegate {
    fn default() -> Self {
        Self {
            default_split_ratio: 0.25,
            min_master_width: 180.0,
            max_master_width: 480.0,
            resets_applied: 0,
        }
    }
}

impl VlcLibraryTwoPaneSplitViewDelegate {
    /// Resets the split view divider to the default master pane width.
    pub fn reset_default_split(&mut self, split_view: &mut PlaylistSplitView, total_width: f64) {
        let proposed = (total_width * self.default_split_ratio)
            .clamp(self.min_master_width, self.max_master_width);
        split_view.divider_position = proposed;
        self.resets_applied = self.resets_applied.saturating_add(1);
    }
}

/// Pure-Rust representation of a `VLCLibraryWindow` reference passed to
/// `initWithLibraryWindow:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryWindowRef {
    pub identifier: String,
}

impl VlcLibraryWindowRef {
    /// Creates a library window reference with the given identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
        }
    }
}

impl Default for VlcLibraryWindowRef {
    fn default() -> Self {
        Self::new("VLCLibraryWindow")
    }
}

impl From<&str> for VlcLibraryWindowRef {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for VlcLibraryWindowRef {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

/// Protocol mirror of Cocoa's `NSSplitViewDelegate` conformed to by
/// `VLCLibraryPlaylistViewController`.
pub trait SplitViewDelegate {
    /// Mirrors `splitView:canCollapseSubview:`.
    fn can_collapse_subview(&self, subview_index: usize) -> bool;

    /// Mirrors `splitView:constrainMinCoordinate:ofSubviewAt:`.
    fn constrain_min_coordinate(&self, proposed_min: f64, divider_index: usize) -> f64;

    /// Mirrors `splitView:constrainMaxCoordinate:ofSubviewAt:`.
    fn constrain_max_coordinate(&self, proposed_max: f64, divider_index: usize) -> f64;
}

/// High-level presentation state produced by `presentPlaylistsView` /
/// `presentPlaylistsViewForPlaylistType:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresentedPlaylistContent {
    None,
    ListView,
    CollectionGridView,
    NoResults,
    Placeholder {
        playlist_type: VlcMlPlaylistType,
        message: &'static str,
    },
}

/// Trait mirroring the public Objective-C interface of
/// `VLCLibraryPlaylistViewController`.
pub trait VlcLibraryPlaylistViewControllerInterface: SplitViewDelegate {
    fn library_view(&self) -> &PlaylistView;
    fn list_view_split_view(&self) -> &PlaylistSplitView;
    fn master_table_view_scroll_view(&self) -> &PlaylistScrollView;
    fn master_table_view(&self) -> &VlcLibraryTableView;
    fn detail_table_view_scroll_view(&self) -> &PlaylistScrollView;
    fn detail_table_view(&self) -> &VlcLibraryTableView;
    fn collection_view_scroll_view(&self) -> &PlaylistScrollView;
    fn collection_view(&self) -> &VlcLibraryCollectionView;
    fn data_source(&self) -> &VlcLibraryPlaylistDataSource;
    fn collection_view_delegate(&self) -> &VlcLibraryCollectionViewDelegate;
    fn table_view_delegate(&self) -> &VlcLibraryMasterDetailViewTableViewDelegate;
    fn split_view_delegate(&self) -> &VlcLibraryTwoPaneSplitViewDelegate;
    fn detail_table_header_view(&self) -> &VlcLibraryHeaderView;

    /// Mirrors `- (void)presentPlaylistsView;`.
    fn present_playlists_view(&mut self);

    /// Mirrors `- (void)presentPlaylistsViewForPlaylistType:(enum vlc_ml_playlist_type_t)playlistType;`.
    fn present_playlists_view_for_playlist_type(&mut self, playlist_type: VlcMlPlaylistType);
}

/// Pure-Rust implementation of the `VLCLibraryPlaylistViewController` interface.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryPlaylistViewController {
    library_window: VlcLibraryWindowRef,
    connected: bool,
    placeholder_constraints: [PlaylistLayoutConstraint; 2],
    view_mode: PlaylistViewMode,
    presented_content: PresentedPlaylistContent,

    library_view: PlaylistView,
    list_view_split_view: PlaylistSplitView,
    master_table_view_scroll_view: PlaylistScrollView,
    master_table_view: VlcLibraryTableView,
    detail_table_view_scroll_view: PlaylistScrollView,
    detail_table_view: VlcLibraryTableView,
    collection_view_scroll_view: PlaylistScrollView,
    collection_view: VlcLibraryCollectionView,

    data_source: VlcLibraryPlaylistDataSource,
    collection_view_delegate: VlcLibraryCollectionViewDelegate,
    table_view_delegate: VlcLibraryMasterDetailViewTableViewDelegate,
    split_view_delegate: VlcLibraryTwoPaneSplitViewDelegate,
    detail_table_header_view: VlcLibraryHeaderView,
}

impl Default for VlcLibraryPlaylistViewController {
    fn default() -> Self {
        Self::init_with_library_window(VlcLibraryWindowRef::default())
    }
}

impl VlcLibraryPlaylistViewController {
    /// Mirrors `- (instancetype)initWithLibraryWindow:(VLCLibraryWindow *)libraryWindow;`.
    pub fn init_with_library_window(library_window: impl Into<VlcLibraryWindowRef>) -> Self {
        let collection_view = VlcLibraryCollectionView::new("playlistCollectionView");
        let collection_view_delegate =
            VlcLibraryCollectionViewDelegate::with_collection_view(&collection_view.identifier);
        let collection_view_scroll_view = PlaylistScrollView::with_document_view(
            "playlistCollectionViewScrollView",
            &collection_view.identifier,
        );

        let mut master_table_view = VlcLibraryTableView::new("playlistMasterTableView");
        master_table_view.column_identifiers.push("playlists".to_owned());
        master_table_view.has_header_view = false;
        master_table_view.allows_empty_selection = false;

        let mut detail_table_view = VlcLibraryTableView::new("playlistDetailTableView");
        detail_table_view
            .column_identifiers
            .push("selectedPlaylist".to_owned());
        detail_table_view.allows_multiple_selection = true;
        detail_table_view
            .dragged_types
            .push("VLCMediaLibraryMediaItemUTI".to_owned());

        let master_table_view_scroll_view = PlaylistScrollView::with_document_view(
            "playlistMasterTableViewScrollView",
            &master_table_view.identifier,
        );
        let detail_table_view_scroll_view = PlaylistScrollView::with_document_view(
            "playlistDetailTableViewScrollView",
            &detail_table_view.identifier,
        );

        let mut list_view_split_view = PlaylistSplitView::new("playlistListViewSplitView");
        list_view_split_view
            .arranged_subviews
            .push(master_table_view_scroll_view.identifier.clone());
        list_view_split_view
            .arranged_subviews
            .push(detail_table_view_scroll_view.identifier.clone());

        let mut library_view = PlaylistView::new("playlistLibraryView");
        library_view
            .subviews
            .push(collection_view_scroll_view.identifier.clone());
        library_view
            .subviews
            .push(list_view_split_view.identifier.clone());

        let mut data_source = VlcLibraryPlaylistDataSource::default();
        data_source
            .collection_view_ids
            .push(collection_view.identifier.clone());
        data_source.master_table_view_id = Some(master_table_view.identifier.clone());
        data_source.detail_table_view_id = Some(detail_table_view.identifier.clone());

        Self {
            library_window: library_window.into(),
            connected: false,
            placeholder_constraints: [
                PlaylistLayoutConstraint::fixed(
                    PlaylistLayoutAttribute::Width,
                    PLAYLIST_PLACEHOLDER_IMAGE_SIZE,
                ),
                PlaylistLayoutConstraint::fixed(
                    PlaylistLayoutAttribute::Height,
                    PLAYLIST_PLACEHOLDER_IMAGE_SIZE,
                ),
            ],
            view_mode: PlaylistViewMode::List,
            presented_content: PresentedPlaylistContent::None,
            library_view,
            list_view_split_view,
            master_table_view_scroll_view,
            master_table_view,
            detail_table_view_scroll_view,
            detail_table_view,
            collection_view_scroll_view,
            collection_view,
            data_source,
            collection_view_delegate,
            table_view_delegate: VlcLibraryMasterDetailViewTableViewDelegate::default(),
            split_view_delegate: VlcLibraryTwoPaneSplitViewDelegate::default(),
            detail_table_header_view: VlcLibraryHeaderView::default(),
        }
    }

    /// Returns the owning `VLCLibraryWindow` reference.
    pub fn library_window(&self) -> &VlcLibraryWindowRef {
        &self.library_window
    }

    /// Inherited `@property (readonly) BOOL connected;`.
    pub fn connected(&self) -> bool {
        self.connected
    }

    /// Inherited `- (void)connect;`.
    pub fn connect(&mut self) {
        self.data_source.connect();
        self.connected = true;
    }

    /// Inherited `- (void)disconnect;`.
    pub fn disconnect(&mut self) {
        self.data_source.disconnect();
        self.connected = false;
    }

    /// Inherited `@property (readonly) NSArray<NSLayoutConstraint *> *placeholderImageViewSizeConstraints;`.
    pub fn placeholder_image_view_size_constraints(&self) -> &[PlaylistLayoutConstraint] {
        &self.placeholder_constraints
    }

    /// Inherited `@property (readonly) id<VLCLibraryDataSource> currentDataSource;`.
    pub fn current_data_source(&self) -> &VlcLibraryPlaylistDataSource {
        &self.data_source
    }

    /// Inherited `- (nullable NSString *)toolbarSectionTitleForView:(nullable NSView *)view;`.
    pub fn toolbar_section_title_for_view(&self, view_identifier: Option<&str>) -> Option<&str> {
        let id = view_identifier?;
        if id != self.library_view.identifier || self.list_view_split_view.hidden {
            return None;
        }
        self.data_source.active_playlist_title.as_deref()
    }

    /// Returns the currently configured view mode (list or grid).
    pub fn view_mode(&self) -> PlaylistViewMode {
        self.view_mode
    }

    /// Sets the view mode segment (`List` vs `Grid`).
    pub fn set_view_mode(&mut self, view_mode: PlaylistViewMode) {
        self.view_mode = view_mode;
    }

    /// Updates the modeled playlist count used when presenting the view.
    pub fn set_playlist_count(&mut self, count: usize) {
        self.data_source.playlist_count = count;
    }

    /// Updates the modeled search filter string used when presenting an empty result set.
    pub fn set_filter_string(&mut self, filter: impl Into<String>) {
        self.data_source.filter_string = filter.into();
    }

    /// Updates the active selected playlist title displayed in the toolbar/header.
    pub fn set_active_playlist_title(&mut self, title: Option<String>) {
        self.data_source.active_playlist_title = title.clone();
        self.detail_table_header_view.title = title;
    }

    /// Returns the most recently presented playlist content state.
    pub fn presented_content(&self) -> &PresentedPlaylistContent {
        &self.presented_content
    }

    /// Mirrors `@property (readonly) NSView *libraryView;`.
    pub fn library_view(&self) -> &PlaylistView {
        &self.library_view
    }

    /// Mirrors `@property (readonly) NSSplitView *listViewSplitView;`.
    pub fn list_view_split_view(&self) -> &PlaylistSplitView {
        &self.list_view_split_view
    }

    /// Mirrors `@property (readonly) NSScrollView *masterTableViewScrollView;`.
    pub fn master_table_view_scroll_view(&self) -> &PlaylistScrollView {
        &self.master_table_view_scroll_view
    }

    /// Mirrors `@property (readonly) VLCLibraryTableView *masterTableView;`.
    pub fn master_table_view(&self) -> &VlcLibraryTableView {
        &self.master_table_view
    }

    /// Mirrors `@property (readonly) NSScrollView *detailTableViewScrollView;`.
    pub fn detail_table_view_scroll_view(&self) -> &PlaylistScrollView {
        &self.detail_table_view_scroll_view
    }

    /// Mirrors `@property (readonly) VLCLibraryTableView *detailTableView;`.
    pub fn detail_table_view(&self) -> &VlcLibraryTableView {
        &self.detail_table_view
    }

    /// Mirrors `@property (readonly) NSScrollView *collectionViewScrollView;`.
    pub fn collection_view_scroll_view(&self) -> &PlaylistScrollView {
        &self.collection_view_scroll_view
    }

    /// Mirrors `@property (readonly) VLCLibraryCollectionView *collectionView;`.
    pub fn collection_view(&self) -> &VlcLibraryCollectionView {
        &self.collection_view
    }

    /// Mirrors `@property (readonly) VLCLibraryPlaylistDataSource *dataSource;`.
    pub fn data_source(&self) -> &VlcLibraryPlaylistDataSource {
        &self.data_source
    }

    /// Mirrors `@property (readonly) VLCLibraryCollectionViewDelegate *collectionViewDelegate;`.
    pub fn collection_view_delegate(&self) -> &VlcLibraryCollectionViewDelegate {
        &self.collection_view_delegate
    }

    /// Mirrors `@property (readonly) VLCLibraryMasterDetailViewTableViewDelegate *tableViewDelegate;`.
    pub fn table_view_delegate(&self) -> &VlcLibraryMasterDetailViewTableViewDelegate {
        &self.table_view_delegate
    }

    /// Mirrors `@property (readonly) VLCLibraryTwoPaneSplitViewDelegate *splitViewDelegate;`.
    pub fn split_view_delegate(&self) -> &VlcLibraryTwoPaneSplitViewDelegate {
        &self.split_view_delegate
    }

    /// Mirrors `@property (readonly) VLCLibraryHeaderView *detailTableHeaderView;`.
    pub fn detail_table_header_view(&self) -> &VlcLibraryHeaderView {
        &self.detail_table_header_view
    }

    /// Mirrors `- (void)presentPlaylistsView;`.
    pub fn present_playlists_view(&mut self) {
        self.data_source.reload_data();

        if self.data_source.playlist_count > 0 {
            let grid_mode = self.view_mode == PlaylistViewMode::Grid;
            self.list_view_split_view.hidden = grid_mode;
            self.collection_view_scroll_view.hidden = !grid_mode;

            if grid_mode {
                self.presented_content = PresentedPlaylistContent::CollectionGridView;
            } else {
                self.split_view_delegate
                    .reset_default_split(&mut self.list_view_split_view, 960.0);
                self.presented_content = PresentedPlaylistContent::ListView;
            }
        } else if !self.data_source.filter_string.is_empty() {
            self.presented_content = PresentedPlaylistContent::NoResults;
        } else {
            let playlist_type = self.data_source.playlist_type;
            self.presented_content = PresentedPlaylistContent::Placeholder {
                playlist_type,
                message: playlist_type.placeholder_message(),
            };
        }
    }

    /// Mirrors `- (void)presentPlaylistsViewForPlaylistType:(enum vlc_ml_playlist_type_t)playlistType;`.
    pub fn present_playlists_view_for_playlist_type(&mut self, playlist_type: VlcMlPlaylistType) {
        self.data_source.playlist_type = playlist_type;
        self.present_playlists_view();
    }
}

impl SplitViewDelegate for VlcLibraryPlaylistViewController {
    fn can_collapse_subview(&self, _subview_index: usize) -> bool {
        false
    }

    fn constrain_min_coordinate(&self, proposed_min: f64, divider_index: usize) -> f64 {
        if divider_index == 0 {
            proposed_min.max(self.split_view_delegate.min_master_width)
        } else {
            proposed_min
        }
    }

    fn constrain_max_coordinate(&self, proposed_max: f64, divider_index: usize) -> f64 {
        if divider_index == 0 {
            proposed_max.min(self.split_view_delegate.max_master_width)
        } else {
            proposed_max
        }
    }
}

impl VlcLibraryPlaylistViewControllerInterface for VlcLibraryPlaylistViewController {
    fn library_view(&self) -> &PlaylistView {
        self.library_view()
    }

    fn list_view_split_view(&self) -> &PlaylistSplitView {
        self.list_view_split_view()
    }

    fn master_table_view_scroll_view(&self) -> &PlaylistScrollView {
        self.master_table_view_scroll_view()
    }

    fn master_table_view(&self) -> &VlcLibraryTableView {
        self.master_table_view()
    }

    fn detail_table_view_scroll_view(&self) -> &PlaylistScrollView {
        self.detail_table_view_scroll_view()
    }

    fn detail_table_view(&self) -> &VlcLibraryTableView {
        self.detail_table_view()
    }

    fn collection_view_scroll_view(&self) -> &PlaylistScrollView {
        self.collection_view_scroll_view()
    }

    fn collection_view(&self) -> &VlcLibraryCollectionView {
        self.collection_view()
    }

    fn data_source(&self) -> &VlcLibraryPlaylistDataSource {
        self.data_source()
    }

    fn collection_view_delegate(&self) -> &VlcLibraryCollectionViewDelegate {
        self.collection_view_delegate()
    }

    fn table_view_delegate(&self) -> &VlcLibraryMasterDetailViewTableViewDelegate {
        self.table_view_delegate()
    }

    fn split_view_delegate(&self) -> &VlcLibraryTwoPaneSplitViewDelegate {
        self.split_view_delegate()
    }

    fn detail_table_header_view(&self) -> &VlcLibraryHeaderView {
        self.detail_table_header_view()
    }

    fn present_playlists_view(&mut self) {
        self.present_playlists_view()
    }

    fn present_playlists_view_for_playlist_type(&mut self, playlist_type: VlcMlPlaylistType) {
        self.present_playlists_view_for_playlist_type(playlist_type)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_type_roundtrip_and_placeholder_messages() {
        for (raw, expected) in [
            (0, VlcMlPlaylistType::All),
            (1, VlcMlPlaylistType::Audio),
            (2, VlcMlPlaylistType::Video),
            (3, VlcMlPlaylistType::AudioOnly),
            (4, VlcMlPlaylistType::VideoOnly),
        ] {
            let parsed = VlcMlPlaylistType::try_from(raw).expect("valid playlist type");
            assert_eq!(parsed, expected);
            assert_eq!(parsed.as_raw(), raw);
            assert!(!parsed.placeholder_message().is_empty());
        }

        assert!(VlcMlPlaylistType::try_from(-1).is_err());
        assert!(VlcMlPlaylistType::try_from(99).is_err());
        assert_eq!(
            VlcMlPlaylistType::Audio.placeholder_message(),
            VlcMlPlaylistType::AudioOnly.placeholder_message()
        );
        assert_eq!(
            VlcMlPlaylistType::Video.placeholder_message(),
            VlcMlPlaylistType::VideoOnly.placeholder_message()
        );
    }

    #[test]
    fn init_with_library_window_wires_all_readonly_views_and_delegates() {
        let controller = VlcLibraryPlaylistViewController::init_with_library_window("MainWindow");

        assert_eq!(controller.library_window().identifier, "MainWindow");
        assert!(!controller.connected());
        assert_eq!(controller.placeholder_image_view_size_constraints().len(), 2);
        assert_eq!(
            controller.master_table_view().column_identifiers,
            vec!["playlists"]
        );
        assert_eq!(
            controller.detail_table_view().column_identifiers,
            vec!["selectedPlaylist"]
        );
        assert!(!controller.master_table_view().allows_empty_selection);
        assert!(controller.detail_table_view().allows_multiple_selection);
        assert!(controller.collection_view().selectable);
        assert_eq!(
            controller.collection_view_delegate().collection_view_id,
            controller.collection_view().identifier
        );
        assert_eq!(
            controller.list_view_split_view().arranged_subviews,
            vec![
                controller.master_table_view_scroll_view().identifier.clone(),
                controller.detail_table_view_scroll_view().identifier.clone(),
            ]
        );
        assert!(controller.detail_table_header_view().hides_title);
    }

    #[test]
    fn present_playlists_view_handles_list_grid_filter_and_placeholder_states() {
        let mut controller = VlcLibraryPlaylistViewController::default();

        controller.present_playlists_view_for_playlist_type(VlcMlPlaylistType::AudioOnly);
        assert_eq!(controller.data_source().playlist_type, VlcMlPlaylistType::AudioOnly);
        assert_eq!(controller.data_source().reload_count, 1);
        assert_eq!(
            controller.presented_content(),
            &PresentedPlaylistContent::Placeholder {
                playlist_type: VlcMlPlaylistType::AudioOnly,
                message: VlcMlPlaylistType::AudioOnly.placeholder_message(),
            }
        );

        controller.set_filter_string("ambient");
        controller.present_playlists_view();
        assert_eq!(controller.presented_content(), &PresentedPlaylistContent::NoResults);

        controller.set_playlist_count(3);
        controller.set_view_mode(PlaylistViewMode::List);
        controller.set_active_playlist_title(Some("Focus Mix".to_owned()));
        controller.present_playlists_view();
        assert_eq!(controller.presented_content(), &PresentedPlaylistContent::ListView);
        assert!(!controller.list_view_split_view().hidden);
        assert!(controller.collection_view_scroll_view().hidden);
        assert_eq!(
            controller.toolbar_section_title_for_view(Some(&controller.library_view().identifier)),
            Some("Focus Mix")
        );

        controller.set_view_mode(PlaylistViewMode::Grid);
        controller.present_playlists_view();
        assert_eq!(
            controller.presented_content(),
            &PresentedPlaylistContent::CollectionGridView
        );
        assert!(controller.list_view_split_view().hidden);
        assert!(!controller.collection_view_scroll_view().hidden);
        assert_eq!(
            controller.toolbar_section_title_for_view(Some(&controller.library_view().identifier)),
            None
        );
    }

    #[test]
    fn connect_disconnect_and_split_view_delegate_constraints_work() {
        let mut controller = VlcLibraryPlaylistViewController::default();
        controller.connect();
        assert!(controller.connected());
        assert!(controller.current_data_source().connected);

        controller.disconnect();
        assert!(!controller.connected());
        assert!(!controller.current_data_source().connected);

        assert!(!controller.can_collapse_subview(0));
        assert_eq!(controller.constrain_min_coordinate(50.0, 0), 180.0);
        assert_eq!(controller.constrain_max_coordinate(900.0, 0), 480.0);
        assert_eq!(controller.constrain_min_coordinate(250.0, 0), 250.0);
    }
}
