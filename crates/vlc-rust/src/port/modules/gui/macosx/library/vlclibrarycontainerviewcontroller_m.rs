//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryContainerViewController.m`
//! (and its interface declaration in `VLCLibraryContainerViewController.h`).
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later), consistent with upstream `VLCLibraryContainerViewController.m`.

use std::fmt;

use crate::prelude::*;

/// Opacity of the drop shadow cast by the container header artwork (`ArtworkShadowOpacity`).
pub const ARTWORK_SHADOW_OPACITY: f64 = 0.22;

/// Collection view item reuse identifier (`VLCLibraryCollectionViewItemIdentifier`).
pub const LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str = "VLCLibraryCollectionViewItemIdentifier";

/// Collection view section header identifier (`VLCLibraryContainerHeaderIdentifier`).
pub const LIBRARY_CONTAINER_HEADER_IDENTIFIER: &str = "VLCLibraryContainerHeaderIdentifier";

/// Collection view section footer identifier for artist tracks (`VLCLibraryContainerTracksIdentifier`).
pub const LIBRARY_CONTAINER_TRACKS_IDENTIFIER: &str = "VLCLibraryContainerTracksIdentifier";

/// Table cell identifier for artist track rows (`VLCAudioLibrarySongCellIdentifier`).
pub const AUDIO_LIBRARY_SONG_CELL_IDENTIFIER: &str = "VLCAudioLibrarySongCellIdentifier";

/// Column identifier used in the artist tracks table view.
pub const ARTIST_TRACK_COLUMN_IDENTIFIER: &str = "artistTrack";

/// Column identifier used in the media items table view.
pub const MEDIA_ITEM_COLUMN_IDENTIFIER: &str = "mediaItem";

/// KVO key path observed on the albums data source for artist track updates.
pub const KVO_KEY_REPRESENTED_LIST_OF_ALBUMS: &str = "representedListOfAlbums";

/// Default tooltip for the primary header Play button.
pub const PLAY_TOOLTIP: &str = "Play";

/// Default tooltip for the header Append to Play Queue button.
pub const APPEND_TO_PLAY_QUEUE_TOOLTIP: &str = "Append to Play Queue";

/// macOS 11+ SF Symbol name for the Play button.
pub const PLAY_SYSTEM_SYMBOL: &str = "play.fill";

/// macOS 11+ SF Symbol name for the Append to Play Queue button.
pub const QUEUE_SYSTEM_SYMBOL: &str = "text.line.last.and.arrowtriangle.forward";

/// Separator string used to join additional metadata segments in the header.
pub const ADDITIONAL_DETAILS_SEPARATOR: &str = " \u{00b7} ";

/// Edge insets matching AppKit `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl Default for EdgeInsets {
    fn default() -> Self {
        Self {
            top: 0.0,
            left: 0.0,
            bottom: 0.0,
            right: 0.0,
        }
    }
}

/// 2D size matching AppKit `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ViewSize {
    pub width: f64,
    pub height: f64,
}

impl ViewSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle matching AppKit `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ViewRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl ViewRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Equivalent to AppKit `NSMaxY(rect)`.
    pub fn max_y(self) -> f64 {
        self.y + self.height
    }
}

/// Spacing, inset, and row-height metrics mirroring `VLCUIUnits` and library constants.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LibraryUiUnits {
    pub extra_small_spacing: f64,
    pub small_spacing: f64,
    pub medium_spacing: f64,
    pub large_spacing: f64,
    pub extra_large_spacing: f64,
    pub collection_view_section_insets: EdgeInsets,
    pub library_view_scroll_view_content_insets: EdgeInsets,
    pub internal_media_item_row_height: f64,
    pub video_library_table_view_row_height: f64,
    pub medium_table_view_row_height: f64,
    pub page_title_intrinsic_height: f64,
    pub subsection_header_intrinsic_height: f64,
    pub subsection_subheader_intrinsic_height: f64,
    pub small_subsection_subheader_intrinsic_height: f64,
    pub header_actions_fitting_height: f64,
}

impl Default for LibraryUiUnits {
    fn default() -> Self {
        Self {
            extra_small_spacing: 4.0,
            small_spacing: 5.0,
            medium_spacing: 10.0,
            large_spacing: 20.0,
            extra_large_spacing: 32.0,
            collection_view_section_insets: EdgeInsets {
                top: 16.0,
                left: 20.0,
                bottom: 16.0,
                right: 20.0,
            },
            library_view_scroll_view_content_insets: EdgeInsets {
                top: 10.0,
                left: 20.0,
                bottom: 20.0,
                right: 20.0,
            },
            internal_media_item_row_height: 32.0,
            video_library_table_view_row_height: 60.0,
            medium_table_view_row_height: 44.0,
            page_title_intrinsic_height: 28.0,
            subsection_header_intrinsic_height: 19.0,
            subsection_subheader_intrinsic_height: 16.0,
            small_subsection_subheader_intrinsic_height: 14.0,
            header_actions_fitting_height: 24.0,
        }
    }
}

/// Semantic fonts used inside `VLCLibraryContainerViewController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibraryFontRole {
    PageTitle,
    SubsectionHeader,
    SubsectionSubheader,
    SmallSubsectionSubheader,
}

/// Semantic colors used inside `VLCLibraryContainerViewController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibraryColorRole {
    Label,
    SecondaryLabel,
    Accent,
    Clear,
    ShadowBlackWithOpacity,
}

/// Line break truncation mode for container labels and link buttons.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LineBreakMode {
    TruncatingTail,
}

/// Content gravity for the container artwork view.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ImageContentGravity {
    ResizeAspectFill,
}

/// Layout priority for horizontal compression resistance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutPriority {
    DefaultLow,
    Required,
}

/// Stack view layout orientation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StackOrientation {
    Horizontal,
    Vertical,
}

/// Stack view cross-axis alignment.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutAlignment {
    Leading,
    CenterY,
}

/// Table view style mirroring `NSTableViewStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TableViewStyle {
    Automatic,
    FullWidth,
}

/// Table column autoresizing style mirroring `NSTableViewColumnAutoresizingStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TableColumnAutoresizingStyle {
    NoColumnAutoresizing,
    UniformColumnAutoresizingStyle,
}

/// Table view delegate specialization selected for the container's media table.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TableDelegateKind {
    ArtistTracks,
    AlbumDetailTracks,
    ShowEpisode,
    StandardLibrary,
}

/// Table view widget class selected for the container's media table.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TableViewKind {
    DetailTracks,
    StandardLibrary,
}

/// Action selector bound to a detail row or header control.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ContainerAction {
    Play,
    Queue,
    PlayMediaItem,
    OpenPrimaryDetail,
    OpenSecondaryDetail,
}

/// Shadow specification attached to the header artwork container.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ArtworkShadowSpec {
    pub blur_radius: f64,
    pub offset: ViewSize,
    pub color: LibraryColorRole,
    pub opacity: f64,
}

/// Visual state of the container header artwork view (`VLCLibraryContainerArtworkView`).
#[derive(Debug, Clone, PartialEq)]
pub struct ArtworkViewState {
    pub content_gravity: ImageContentGravity,
    pub crops_images_to_rounded_corners: bool,
    pub circular_artwork: bool,
    pub accessibility_element: bool,
    pub clips_to_bounds: bool,
    pub wants_layer: bool,
    pub shadow: ArtworkShadowSpec,
    pub aspect_ratio_1_to_1: bool,
    pub height_constraint: f64,
    pub image_id: Option<String>,
}

/// A label or clickable link subview inside `_detailsStack` or the title header.
#[derive(Debug, Clone, PartialEq)]
pub struct HeaderTextControl {
    pub text: String,
    pub font: LibraryFontRole,
    pub text_color: LibraryColorRole,
    pub line_break_mode: LineBreakMode,
    pub horizontal_compression_resistance: LayoutPriority,
    pub action: Option<ContainerAction>,
    pub bordered: bool,
    pub tool_tip: Option<String>,
    pub content_tint_color: Option<LibraryColorRole>,
    pub intrinsic_height: f64,
}

impl HeaderTextControl {
    /// Port of static `ContainerLabel(NSString *text, NSFont *font, NSColor *textColor)`.
    pub fn container_label(
        text: impl Into<String>,
        font: LibraryFontRole,
        text_color: LibraryColorRole,
        intrinsic_height: f64,
    ) -> Self {
        Self {
            text: text.into(),
            font,
            text_color,
            line_break_mode: LineBreakMode::TruncatingTail,
            horizontal_compression_resistance: LayoutPriority::DefaultLow,
            action: None,
            bordered: false,
            tool_tip: None,
            content_tint_color: None,
            intrinsic_height,
        }
    }

    /// Port of clickable detail link button creation in `addDetail:action:font:`.
    pub fn link_button(
        text: impl Into<String>,
        action: ContainerAction,
        font: LibraryFontRole,
        intrinsic_height: f64,
    ) -> Self {
        let label = text.into();
        Self {
            tool_tip: Some(label.clone()),
            text: label,
            font,
            text_color: LibraryColorRole::Accent,
            line_break_mode: LineBreakMode::TruncatingTail,
            horizontal_compression_resistance: LayoutPriority::DefaultLow,
            action: Some(action),
            bordered: false,
            content_tint_color: Some(LibraryColorRole::Accent),
            intrinsic_height,
        }
    }
}

/// Action button specification in the container header (`playButton`, `queueButton`).
#[derive(Debug, Clone, PartialEq)]
pub struct HeaderActionButton {
    pub symbol_name: &'static str,
    pub action: ContainerAction,
    pub bezel_color: Option<LibraryColorRole>,
    pub tool_tip: &'static str,
    pub accessibility_label: &'static str,
}

/// Configuration of the container's page header (`makePageHeaderWithLeadingInset:`).
#[derive(Debug, Clone, PartialEq)]
pub struct PageHeaderState {
    pub leading_inset: f64,
    pub trailing_inset: f64,
    pub clips_to_bounds: bool,
    pub has_separator: bool,
    pub separator_top_spacing: Option<f64>,
    pub title_field: Option<HeaderTextControl>,
    pub details_stack: Vec<HeaderTextControl>,
    pub details_spacing: f64,
    pub titles_spacing: f64,
    pub header_spacing: f64,
    pub header_alignment: LayoutAlignment,
    pub header_actions_height: f64,
    pub actions: [HeaderActionButton; 2],
    pub artwork: ArtworkViewState,
    pub fitting_size: ViewSize,
}

/// Configuration of the enclosing `NSScrollView`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScrollViewState {
    pub content_insets: EdgeInsets,
    pub scroller_insets: EdgeInsets,
    pub draws_background: bool,
    pub has_vertical_scroller: bool,
    pub autohides_scrollers: bool,
    pub pins_document_top_leading_trailing_to_clip: bool,
}

/// Concrete media library container item variant matching the Objective-C subclasses.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ContainerItemKind {
    Artist,
    Genre,
    Album { year: u32, number_of_tracks: u32 },
    Show,
    Playlist,
    Other,
}

impl ContainerItemKind {
    /// Returns `true` when the container displays an albums grid (`Artist` or `Genre`).
    pub const fn contains_albums(&self) -> bool {
        matches!(self, Self::Artist | Self::Genre)
    }

    /// Returns `true` for `VLCMediaLibraryArtist`.
    pub const fn is_artist(&self) -> bool {
        matches!(self, Self::Artist)
    }

    /// Returns `true` for `VLCMediaLibraryAlbum`.
    pub const fn is_album(&self) -> bool {
        matches!(self, Self::Album { .. })
    }

    /// Returns `true` for `VLCMediaLibraryShow`.
    pub const fn is_show(&self) -> bool {
        matches!(self, Self::Show)
    }

    /// Returns `true` for `VLCMediaLibraryPlaylist`.
    pub const fn is_playlist(&self) -> bool {
        matches!(self, Self::Playlist)
    }
}

/// Model backing an item conforming to `VLCMediaLibraryContainerItem` / `VLCMediaLibraryItemProtocol`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaLibraryContainerItem {
    pub library_id: i64,
    pub kind: ContainerItemKind,
    pub display_string: Option<String>,
    pub primary_detail_string: Option<String>,
    pub secondary_detail_string: Option<String>,
    pub primary_actionable_detail: bool,
    pub secondary_actionable_detail: bool,
    pub primary_actionable_detail_library_id: Option<i64>,
    pub secondary_actionable_detail_library_id: Option<i64>,
    pub duration_string: Option<String>,
    pub duration_ticks: Option<VlcTick>,
    pub container_updated_notification: String,
    pub container_deleted_notification: String,
}

impl MediaLibraryContainerItem {
    /// Builds a container item with default notification names for its library ID.
    pub fn new(library_id: i64, kind: ContainerItemKind, display_string: impl Into<String>) -> Self {
        Self {
            library_id,
            kind,
            display_string: Some(display_string.into()),
            primary_detail_string: None,
            secondary_detail_string: None,
            primary_actionable_detail: false,
            secondary_actionable_detail: false,
            primary_actionable_detail_library_id: None,
            secondary_actionable_detail_library_id: None,
            duration_string: None,
            duration_ticks: None,
            container_updated_notification: format!("VLCMediaLibraryContainerUpdated_{library_id}"),
            container_deleted_notification: format!("VLCMediaLibraryContainerDeleted_{library_id}"),
        }
    }
}

/// Port of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibraryRepresentedItem {
    pub item: MediaLibraryContainerItem,
    pub parent_type: u32,
    pub parent_item_id: Option<i64>,
    pub position_in_parent: usize,
}

impl LibraryRepresentedItem {
    pub fn new(
        item: MediaLibraryContainerItem,
        parent_type: u32,
        parent_item_id: Option<i64>,
        position_in_parent: usize,
    ) -> Self {
        Self {
            item,
            parent_type,
            parent_item_id,
            position_in_parent,
        }
    }
}

/// Lightweight summary of an album owned by an artist or genre container.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AlbumSummary {
    pub library_id: i64,
    pub title: String,
    pub tracks: Vec<MediaRowItem>,
}

/// Track or media item displayed in the container's table view.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaRowItem {
    pub library_id: i64,
    pub title: String,
    pub duration_ticks: VlcTick,
}

/// Notification payload for `containerDeleted:`.
///
/// Upstream comment: "Show and playlist deletions carry an ID. The other deletions carry the removed item."
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ContainerDeletedPayload {
    LibraryId(i64),
    RemovedItem(MediaLibraryContainerItem),
}

impl ContainerDeletedPayload {
    pub fn library_id(&self) -> i64 {
        match self {
            Self::LibraryId(id) => *id,
            Self::RemovedItem(item) => item.library_id,
        }
    }
}

/// Side-effect events emitted toward the owning `VLCLibraryWindow` or playback controller.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ContainerWindowEvent {
    UpdateLibraryToolbarSectionTitle,
    DismissLibraryContainers,
    PlayRepresentedItem { library_id: i64 },
    QueueRepresentedItem { library_id: i64 },
    PlayMediaItem { library_id: i64 },
    PresentLibraryItem { library_id: i64 },
    FocusCollectionView,
    FocusTableView,
}

/// State of the albums collection view data source (`VLCLibraryContainerAlbumsDataSource`).
#[derive(Debug, Clone, PartialEq)]
pub struct AlbumsDataSourceState {
    pub represented_audio_group_id: Option<i64>,
    pub represented_list_of_albums: Vec<AlbumSummary>,
    pub albums_generation: u64,
    pub has_track_list: bool,
    pub track_list_insets: EdgeInsets,
    pub header_reference_size: ViewSize,
    pub footer_reference_size: ViewSize,
    pub registered_item_identifier: &'static str,
    pub registered_header_identifier: &'static str,
    pub registered_footer_identifier: Option<&'static str>,
    pub collection_view_selectable: bool,
    pub background_color: LibraryColorRole,
    pub observing_albums_kvo: bool,
}

/// State of the table view and its data source / delegate.
#[derive(Debug, Clone, PartialEq)]
pub struct TableViewState {
    pub kind: TableViewKind,
    pub delegate_kind: TableDelegateKind,
    pub cell_view_identifier: Option<&'static str>,
    pub column_identifier: &'static str,
    pub row_height: f64,
    pub side_inset: f64,
    pub allows_multiple_selection: bool,
    pub floats_group_rows: bool,
    pub style: TableViewStyle,
    pub column_autoresizing_style: TableColumnAutoresizingStyle,
    pub background_color: LibraryColorRole,
    pub double_action: ContainerAction,
    pub rows: Vec<MediaRowItem>,
    pub height_constraint: f64,
}

impl TableViewState {
    pub fn number_of_rows(&self) -> usize {
        self.rows.len()
    }

    pub fn rect_of_row(&self, row: usize) -> Option<ViewRect> {
        if row >= self.rows.len() {
            return None;
        }
        Some(ViewRect::new(
            0.0,
            row as f64 * self.row_height,
            0.0,
            self.row_height,
        ))
    }

    pub fn total_content_height(&self) -> f64 {
        match self.rows.len().checked_sub(1) {
            Some(last_row) => self
                .rect_of_row(last_row)
                .map_or(0.0, |rect| rect.max_y()),
            None => 0.0,
        }
    }
}

/// Which content control currently holds first responder focus.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FocusTarget {
    CollectionView,
    TableView,
}

/// Pure-Rust port of `VLCLibraryContainerViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryContainerViewController {
    represented_item: LibraryRepresentedItem,
    represented_item_revision: u64,
    window_id: String,
    ui_units: LibraryUiUnits,
    view_loaded: bool,
    scroll_view: Option<ScrollViewState>,
    page_header: Option<PageHeaderState>,
    albums_data_source: Option<AlbumsDataSourceState>,
    table_view: Option<TableViewState>,
    is_media_items_table: bool,
    focused_target: Option<FocusTarget>,
    registered_notifications: Vec<String>,
    events: Vec<ContainerWindowEvent>,
}

impl LibraryContainerViewController {
    /// Port of `- (instancetype)initWithRepresentedItem:libraryWindow:`.
    ///
    /// Validates that `window_id` is non-empty (matching `NSParameterAssert(libraryWindow != nil)`)
    /// and registers the container update and deletion notification names.
    pub fn new(
        represented_item: LibraryRepresentedItem,
        window_id: impl Into<String>,
    ) -> VlcResult<Self> {
        let window_id = window_id.into();
        if window_id.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "libraryWindow identifier must not be empty".to_string(),
            ));
        }
        let registered_notifications = vec![
            represented_item.item.container_updated_notification.clone(),
            represented_item.item.container_deleted_notification.clone(),
        ];
        Ok(Self {
            represented_item,
            represented_item_revision: 1,
            window_id,
            ui_units: LibraryUiUnits::default(),
            view_loaded: false,
            scroll_view: None,
            page_header: None,
            albums_data_source: None,
            table_view: None,
            is_media_items_table: false,
            focused_target: None,
            registered_notifications,
            events: Vec::new(),
        })
    }

    /// Overrides the UI metric units (must be called before `load_view` to take layout effect).
    pub fn set_ui_units(&mut self, ui_units: LibraryUiUnits) {
        self.ui_units = ui_units;
    }

    pub fn ui_units(&self) -> LibraryUiUnits {
        self.ui_units
    }

    pub fn represented_item(&self) -> &LibraryRepresentedItem {
        &self.represented_item
    }

    pub fn window_id(&self) -> &str {
        &self.window_id
    }

    pub fn is_view_loaded(&self) -> bool {
        self.view_loaded
    }

    pub fn scroll_view(&self) -> Option<&ScrollViewState> {
        self.scroll_view.as_ref()
    }

    pub fn page_header(&self) -> Option<&PageHeaderState> {
        self.page_header.as_ref()
    }

    pub fn albums_data_source(&self) -> Option<&AlbumsDataSourceState> {
        self.albums_data_source.as_ref()
    }

    pub fn table_view(&self) -> Option<&TableViewState> {
        self.table_view.as_ref()
    }

    pub fn focused_target(&self) -> Option<FocusTarget> {
        self.focused_target
    }

    pub fn registered_notifications(&self) -> &[String] {
        &self.registered_notifications
    }

    /// Drains pending side-effect events emitted toward the library window.
    pub fn drain_events(&mut self) -> Vec<ContainerWindowEvent> {
        std::mem::take(&mut self.events)
    }

    /// Port of `- (BOOL)showsPageTitle`.
    ///
    /// Playlists hide the large page title in the header; all other container kinds show it.
    pub fn shows_page_title(&self) -> bool {
        !self.represented_item.item.kind.is_playlist()
    }

    /// Port of `- (void)loadView`.
    pub fn load_view(&mut self) {
        let contains_albums = self.represented_item.item.kind.contains_albums();
        let header_leading_inset = if contains_albums {
            self.ui_units.collection_view_section_insets.left
        } else {
            self.ui_units.extra_large_spacing
        };

        let page_header = self.make_page_header_with_leading_inset(header_leading_inset);
        self.page_header = Some(page_header);

        if contains_albums {
            self.setup_albums_grid();
        } else {
            self.setup_media_table_document();
        }

        let mut content_insets = self.ui_units.library_view_scroll_view_content_insets;
        content_insets.top += self.ui_units.medium_spacing;
        content_insets.left = 0.0;
        content_insets.right = 0.0;

        self.scroll_view = Some(ScrollViewState {
            content_insets,
            scroller_insets: EdgeInsets::default(),
            draws_background: false,
            has_vertical_scroller: true,
            autohides_scrollers: true,
            pins_document_top_leading_trailing_to_clip: !contains_albums,
        });

        self.view_loaded = true;
        self.update_contents();
    }

    /// Tears down KVO registrations mirroring `- (void)dealloc`.
    pub fn teardown(&mut self) {
        if let Some(albums) = self.albums_data_source.as_mut() {
            if albums.has_track_list {
                albums.observing_albums_kvo = false;
            }
        }
    }

    /// Port of `- (void)observeValueForKeyPath:ofObject:change:context:`.
    pub fn observe_key_path(&mut self, key_path: &str) -> Vec<MediaRowItem> {
        if self.albums_data_source.is_some() && key_path == KVO_KEY_REPRESENTED_LIST_OF_ALBUMS {
            self.reload_artist_tracks()
        } else {
            Vec::new()
        }
    }

    /// Computes and applies the artist track rows synchronously while guarding against stale albums snapshots.
    pub fn reload_artist_tracks(&mut self) -> Vec<MediaRowItem> {
        let Some(albums_ds) = self.albums_data_source.as_ref() else {
            return Vec::new();
        };
        let generation = albums_ds.albums_generation;
        let rows = Self::rows_for_albums(&albums_ds.represented_list_of_albums);
        self.display_artist_track_rows(rows.clone(), generation);
        rows
    }

    /// Port of `[VLCLibraryArtistTracksDataSource rowsForAlbums:albums]`.
    pub fn rows_for_albums(albums: &[AlbumSummary]) -> Vec<MediaRowItem> {
        let mut rows = Vec::new();
        for album in albums {
            rows.extend(album.tracks.iter().cloned());
        }
        rows
    }

    /// Updates the represented list of albums on the albums data source and triggers KVO reload if artist.
    pub fn set_represented_list_of_albums(&mut self, albums: Vec<AlbumSummary>) {
        let observing_kvo = match self.albums_data_source.as_mut() {
            Some(ds) => {
                ds.represented_list_of_albums = albums;
                ds.albums_generation = ds.albums_generation.saturating_add(1);
                ds.observing_albums_kvo
            }
            None => return,
        };
        if observing_kvo {
            let _ = self.observe_key_path(KVO_KEY_REPRESENTED_LIST_OF_ALBUMS);
        }
    }

    /// Port of `- (void)displayArtistTrackRows:forAlbums:`.
    ///
    /// Ignores the update if `albums_generation` no longer matches the current data source snapshot.
    pub fn display_artist_track_rows(&mut self, rows: Vec<MediaRowItem>, albums_generation: u64) -> bool {
        let Some(albums_ds) = self.albums_data_source.as_mut() else {
            return false;
        };
        if albums_generation != albums_ds.albums_generation {
            return false;
        }
        let Some(table) = self.table_view.as_mut() else {
            return false;
        };
        table.rows = rows;
        let height = table.total_content_height();
        albums_ds.footer_reference_size = ViewSize::new(0.0, height);
        true
    }

    /// Port of `- (void)containerUpdated:(NSNotification *)notification`.
    pub fn container_updated(&mut self, item: MediaLibraryContainerItem) -> bool {
        if item.library_id != self.represented_item.item.library_id {
            return false;
        }
        self.represented_item = LibraryRepresentedItem::new(
            item,
            self.represented_item.parent_type,
            self.represented_item.parent_item_id,
            self.represented_item.position_in_parent,
        );
        self.represented_item_revision = self.represented_item_revision.saturating_add(1);
        if self.view_loaded {
            self.update_contents();
            self.events
                .push(ContainerWindowEvent::UpdateLibraryToolbarSectionTitle);
        }
        true
    }

    /// Port of `- (void)containerDeleted:(NSNotification *)notification`.
    pub fn container_deleted(&mut self, payload: &ContainerDeletedPayload) -> bool {
        if payload.library_id() == self.represented_item.item.library_id {
            self.events
                .push(ContainerWindowEvent::DismissLibraryContainers);
            true
        } else {
            false
        }
    }

    /// Port of `- (void)updateContents`.
    pub fn update_contents(&mut self) {
        if !self.view_loaded {
            return;
        }
        let item = self.represented_item.item.clone();
        let units = self.ui_units;

        let mut details = Vec::new();
        let primary_detail = item.primary_detail_string.as_deref().unwrap_or("");
        let secondary_detail = item.secondary_detail_string.as_deref().unwrap_or("");

        if let Some(control) = Self::build_detail_control(
            primary_detail,
            item.primary_actionable_detail
                .then_some(ContainerAction::OpenPrimaryDetail),
            LibraryFontRole::SubsectionHeader,
            units.subsection_header_intrinsic_height,
        ) {
            details.push(control);
        }

        if let Some(control) = Self::build_detail_control(
            secondary_detail,
            item.secondary_actionable_detail
                .then_some(ContainerAction::OpenSecondaryDetail),
            LibraryFontRole::SubsectionSubheader,
            units.subsection_subheader_intrinsic_height,
        ) {
            details.push(control);
        }

        let mut additional_details: Vec<String> = Vec::new();
        if let ContainerItemKind::Album {
            year,
            number_of_tracks,
        } = item.kind
        {
            if year != 0 {
                additional_details.push(year.to_string());
            }
            additional_details.push(format_song_count(number_of_tracks));
        }

        let duration = item.duration_string.as_deref().unwrap_or("");
        if !duration.is_empty() && duration != primary_detail && duration != secondary_detail {
            additional_details.push(duration.to_string());
        }

        if !additional_details.is_empty() {
            details.push(HeaderTextControl::container_label(
                additional_details.join(ADDITIONAL_DETAILS_SEPARATOR),
                LibraryFontRole::SmallSubsectionSubheader,
                LibraryColorRole::SecondaryLabel,
                units.small_subsection_subheader_intrinsic_height,
            ));
        }

        if let Some(header) = self.page_header.as_mut() {
            if let Some(title_field) = header.title_field.as_mut() {
                title_field.text = item.display_string.clone().unwrap_or_default();
            }
            header.details_stack = details;

            let mut header_height = header.header_actions_height + units.medium_spacing;
            if let Some(title_field) = header.title_field.as_ref() {
                header_height += title_field.intrinsic_height + units.medium_spacing;
            }
            for detail in &header.details_stack {
                header_height += detail.intrinsic_height;
            }
            if header.details_stack.len() > 1 {
                header_height +=
                    (header.details_stack.len() - 1) as f64 * header.details_spacing;
            }
            header.artwork.height_constraint = header_height + 4.0 * units.large_spacing;

            let separator_height = if header.has_separator {
                units.large_spacing + 1.0
            } else {
                0.0
            };
            header.fitting_size = ViewSize::new(
                header.leading_inset + header.artwork.height_constraint + header.trailing_inset,
                header.artwork.height_constraint + separator_height,
            );
        }

        let header_fitting_size = self
            .page_header
            .as_ref()
            .map_or(ViewSize::default(), |h| h.fitting_size);

        if let Some(albums_ds) = self.albums_data_source.as_mut() {
            albums_ds.header_reference_size = header_fitting_size;
            albums_ds.represented_audio_group_id = Some(item.library_id);
        }
    }

    /// Applies an asynchronously loaded thumbnail if the represented item still matches.
    pub fn apply_thumbnail(
        &mut self,
        item_library_id: i64,
        expected_revision: u64,
        thumbnail_id: Option<String>,
    ) -> bool {
        if self.represented_item.item.library_id != item_library_id
            || self.represented_item_revision != expected_revision
        {
            return false;
        }
        if let Some(header) = self.page_header.as_mut() {
            header.artwork.image_id = thumbnail_id;
            true
        } else {
            false
        }
    }

    /// Replaces the media items table rows and calls `reload_media_table`.
    pub fn set_media_item_rows(&mut self, rows: Vec<MediaRowItem>) {
        if !self.is_media_items_table {
            return;
        }
        if let Some(table) = self.table_view.as_mut() {
            table.rows = rows;
        }
        self.reload_media_table();
    }

    /// Port of `- (void)reloadMediaTable`.
    pub fn reload_media_table(&mut self) {
        if let Some(table) = self.table_view.as_mut() {
            table.height_constraint = table.total_content_height();
        }
    }

    /// Port of `- (void)focusContents`.
    pub fn focus_contents(&mut self) -> FocusTarget {
        let target = if self.albums_data_source.is_some() {
            self.events.push(ContainerWindowEvent::FocusCollectionView);
            FocusTarget::CollectionView
        } else {
            self.events.push(ContainerWindowEvent::FocusTableView);
            FocusTarget::TableView
        };
        self.focused_target = Some(target);
        target
    }

    /// Port of `- (void)play:(id)sender`.
    pub fn play(&mut self) {
        self.events.push(ContainerWindowEvent::PlayRepresentedItem {
            library_id: self.represented_item.item.library_id,
        });
    }

    /// Port of `- (void)queue:(id)sender`.
    pub fn queue(&mut self) {
        self.events.push(ContainerWindowEvent::QueueRepresentedItem {
            library_id: self.represented_item.item.library_id,
        });
    }

    /// Port of `- (void)playMediaItem:(NSTableView *)tableView`.
    pub fn play_media_item(&mut self, clicked_row: usize) -> VlcResult<i64> {
        let Some(table) = self.table_view.as_ref() else {
            return Err(VlcError::NoObj);
        };
        let Some(row) = table.rows.get(clicked_row) else {
            return Err(VlcError::NotFound(format!(
                "no media item at row {clicked_row}"
            )));
        };
        let library_id = row.library_id;
        self.events
            .push(ContainerWindowEvent::PlayMediaItem { library_id });
        Ok(library_id)
    }

    /// Port of `- (void)openPrimaryDetail:(id)sender`.
    pub fn open_primary_detail(&mut self) -> VlcResult<i64> {
        let Some(library_id) = self
            .represented_item
            .item
            .primary_actionable_detail_library_id
        else {
            return Err(VlcError::NotFound(
                "primary actionable detail library item is unset".to_string(),
            ));
        };
        self.events
            .push(ContainerWindowEvent::PresentLibraryItem { library_id });
        Ok(library_id)
    }

    /// Port of `- (void)openSecondaryDetail:(id)sender`.
    pub fn open_secondary_detail(&mut self) -> VlcResult<i64> {
        let Some(library_id) = self
            .represented_item
            .item
            .secondary_actionable_detail_library_id
        else {
            return Err(VlcError::NotFound(
                "secondary actionable detail library item is unset".to_string(),
            ));
        };
        self.events
            .push(ContainerWindowEvent::PresentLibraryItem { library_id });
        Ok(library_id)
    }

    fn make_page_header_with_leading_inset(&self, leading_inset: f64) -> PageHeaderState {
        let units = self.ui_units;
        let is_artist = self.represented_item.item.kind.is_artist();
        let is_album = self.represented_item.item.kind.is_album();

        let title_field = if self.shows_page_title() {
            Some(HeaderTextControl::container_label(
                "",
                LibraryFontRole::PageTitle,
                LibraryColorRole::Label,
                units.page_title_intrinsic_height,
            ))
        } else {
            None
        };

        let title_height = title_field.as_ref().map_or(0.0, |field| {
            field.intrinsic_height + units.medium_spacing
        });
        let initial_artwork_height =
            title_height + units.header_actions_fitting_height + units.medium_spacing;

        let artwork = ArtworkViewState {
            content_gravity: ImageContentGravity::ResizeAspectFill,
            crops_images_to_rounded_corners: true,
            circular_artwork: is_artist,
            accessibility_element: false,
            clips_to_bounds: false,
            wants_layer: true,
            shadow: ArtworkShadowSpec {
                blur_radius: units.small_spacing,
                offset: ViewSize::new(0.0, -units.extra_small_spacing),
                color: LibraryColorRole::ShadowBlackWithOpacity,
                opacity: ARTWORK_SHADOW_OPACITY,
            },
            aspect_ratio_1_to_1: true,
            height_constraint: initial_artwork_height,
            image_id: None,
        };

        let actions = [
            HeaderActionButton {
                symbol_name: PLAY_SYSTEM_SYMBOL,
                action: ContainerAction::Play,
                bezel_color: Some(LibraryColorRole::Accent),
                tool_tip: PLAY_TOOLTIP,
                accessibility_label: PLAY_TOOLTIP,
            },
            HeaderActionButton {
                symbol_name: QUEUE_SYSTEM_SYMBOL,
                action: ContainerAction::Queue,
                bezel_color: None,
                tool_tip: APPEND_TO_PLAY_QUEUE_TOOLTIP,
                accessibility_label: APPEND_TO_PLAY_QUEUE_TOOLTIP,
            },
        ];

        PageHeaderState {
            leading_inset,
            trailing_inset: units.extra_large_spacing,
            clips_to_bounds: false,
            has_separator: !is_album,
            separator_top_spacing: (!is_album).then_some(units.large_spacing),
            title_field,
            details_stack: Vec::new(),
            details_spacing: units.extra_small_spacing,
            titles_spacing: units.medium_spacing,
            header_spacing: units.large_spacing,
            header_alignment: LayoutAlignment::CenterY,
            header_actions_height: units.header_actions_fitting_height,
            actions,
            artwork,
            fitting_size: ViewSize::new(
                leading_inset + initial_artwork_height + units.extra_large_spacing,
                initial_artwork_height,
            ),
        }
    }

    fn setup_albums_grid(&mut self) {
        let is_artist = self.represented_item.item.kind.is_artist();
        let section_insets = self.ui_units.collection_view_section_insets;
        let mut albums_ds = AlbumsDataSourceState {
            represented_audio_group_id: None,
            represented_list_of_albums: Vec::new(),
            albums_generation: 0,
            has_track_list: false,
            track_list_insets: EdgeInsets::default(),
            header_reference_size: ViewSize::default(),
            footer_reference_size: ViewSize::default(),
            registered_item_identifier: LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER,
            registered_header_identifier: LIBRARY_CONTAINER_HEADER_IDENTIFIER,
            registered_footer_identifier: None,
            collection_view_selectable: true,
            background_color: LibraryColorRole::Clear,
            observing_albums_kvo: false,
        };

        if is_artist {
            albums_ds.has_track_list = true;
            albums_ds.track_list_insets = section_insets;
            albums_ds.registered_footer_identifier = Some(LIBRARY_CONTAINER_TRACKS_IDENTIFIER);
            albums_ds.observing_albums_kvo = true;

            self.table_view = Some(TableViewState {
                kind: TableViewKind::DetailTracks,
                delegate_kind: TableDelegateKind::ArtistTracks,
                cell_view_identifier: Some(AUDIO_LIBRARY_SONG_CELL_IDENTIFIER),
                column_identifier: ARTIST_TRACK_COLUMN_IDENTIFIER,
                row_height: self.ui_units.internal_media_item_row_height,
                side_inset: section_insets.left,
                allows_multiple_selection: false,
                floats_group_rows: false,
                style: TableViewStyle::FullWidth,
                column_autoresizing_style: TableColumnAutoresizingStyle::UniformColumnAutoresizingStyle,
                background_color: LibraryColorRole::Clear,
                double_action: ContainerAction::PlayMediaItem,
                rows: Vec::new(),
                height_constraint: 0.0,
            });
        }

        self.albums_data_source = Some(albums_ds);
        self.is_media_items_table = false;
    }

    fn setup_media_table_document(&mut self) {
        let kind = &self.represented_item.item.kind;
        let is_album = kind.is_album();
        let is_show = kind.is_show();
        let units = self.ui_units;

        let (table_kind, delegate_kind, row_height, style, column_autoresizing_style, side_inset) =
            if is_album {
                (
                    TableViewKind::DetailTracks,
                    TableDelegateKind::AlbumDetailTracks,
                    units.internal_media_item_row_height,
                    TableViewStyle::FullWidth,
                    TableColumnAutoresizingStyle::NoColumnAutoresizing,
                    units.extra_large_spacing,
                )
            } else if is_show {
                (
                    TableViewKind::StandardLibrary,
                    TableDelegateKind::ShowEpisode,
                    units.video_library_table_view_row_height,
                    TableViewStyle::Automatic,
                    TableColumnAutoresizingStyle::UniformColumnAutoresizingStyle,
                    units.medium_spacing,
                )
            } else {
                (
                    TableViewKind::StandardLibrary,
                    TableDelegateKind::StandardLibrary,
                    units.medium_table_view_row_height,
                    TableViewStyle::Automatic,
                    TableColumnAutoresizingStyle::UniformColumnAutoresizingStyle,
                    units.medium_spacing,
                )
            };

        self.table_view = Some(TableViewState {
            kind: table_kind,
            delegate_kind,
            cell_view_identifier: None,
            column_identifier: MEDIA_ITEM_COLUMN_IDENTIFIER,
            row_height,
            side_inset,
            allows_multiple_selection: true,
            floats_group_rows: false,
            style,
            column_autoresizing_style,
            background_color: LibraryColorRole::Clear,
            double_action: ContainerAction::PlayMediaItem,
            rows: Vec::new(),
            height_constraint: 0.0,
        });
        self.albums_data_source = None;
        self.is_media_items_table = true;
    }

    fn build_detail_control(
        detail: &str,
        action: Option<ContainerAction>,
        font: LibraryFontRole,
        intrinsic_height: f64,
    ) -> Option<HeaderTextControl> {
        if detail.is_empty() {
            return None;
        }
        Some(match action {
            Some(act) => HeaderTextControl::link_button(detail, act, font, intrinsic_height),
            None => HeaderTextControl::container_label(
                detail,
                font,
                LibraryColorRole::SecondaryLabel,
                intrinsic_height,
            ),
        })
    }
}

impl fmt::Display for ContainerItemKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Artist => write!(f, "Artist"),
            Self::Genre => write!(f, "Genre"),
            Self::Album {
                year,
                number_of_tracks,
            } => write!(f, "Album({year}, {number_of_tracks} tracks)"),
            Self::Show => write!(f, "Show"),
            Self::Playlist => write!(f, "Playlist"),
            Self::Other => write!(f, "Other"),
        }
    }
}

/// Port of `_NPS("%u song", "%u songs", album.numberOfTracks)`.
pub fn format_song_count(count: u32) -> String {
    if count == 1 {
        "1 song".to_string()
    } else {
        format!("{count} songs")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_album_item() -> MediaLibraryContainerItem {
        let mut item = MediaLibraryContainerItem::new(
            42,
            ContainerItemKind::Album {
                year: 2024,
                number_of_tracks: 1,
            },
            "Midnight Horizon",
        );
        item.primary_detail_string = Some("Neon Ensemble".to_string());
        item.primary_actionable_detail = true;
        item.primary_actionable_detail_library_id = Some(7);
        item.secondary_detail_string = Some("Synthwave".to_string());
        item.secondary_actionable_detail = true;
        item.secondary_actionable_detail_library_id = Some(9);
        item.duration_string = Some("3 min".to_string());
        item.duration_ticks = Some(vlc_tick_from_sec(180));
        item
    }

    #[test]
    fn container_layout_variants_and_page_title_visibility() {
        let artist = MediaLibraryContainerItem::new(1, ContainerItemKind::Artist, "Artist A");
        let mut artist_vc =
            LibraryContainerViewController::new(LibraryRepresentedItem::new(artist, 0, None, 0), "win-1")
                .expect("valid window id");
        artist_vc.load_view();
        assert!(artist_vc.shows_page_title());
        let artist_header = artist_vc.page_header().expect("header");
        assert!(artist_header.artwork.circular_artwork);
        assert!(artist_header.has_separator);
        assert_eq!(
            artist_header.leading_inset,
            artist_vc.ui_units().collection_view_section_insets.left
        );
        assert!(artist_vc.albums_data_source().is_some());
        assert!(artist_vc.table_view().is_some());
        assert!(
            !artist_vc
                .scroll_view()
                .expect("scroll")
                .pins_document_top_leading_trailing_to_clip
        );

        let playlist = MediaLibraryContainerItem::new(2, ContainerItemKind::Playlist, "Favorites");
        let mut playlist_vc =
            LibraryContainerViewController::new(LibraryRepresentedItem::new(playlist, 0, None, 0), "win-1")
                .expect("valid window id");
        playlist_vc.load_view();
        assert!(!playlist_vc.shows_page_title());
        let playlist_header = playlist_vc.page_header().expect("header");
        assert!(playlist_header.title_field.is_none());
        assert!(playlist_header.has_separator);
        assert!(
            playlist_vc
                .scroll_view()
                .expect("scroll")
                .pins_document_top_leading_trailing_to_clip
        );
    }

    #[test]
    fn album_update_contents_builds_details_and_deduplicates_duration() {
        let mut album = make_album_item();
        // When duration equals secondary_detail_string, it should not be repeated.
        album.secondary_detail_string = Some("3 min".to_string());
        let mut vc =
            LibraryContainerViewController::new(LibraryRepresentedItem::new(album, 1, Some(7), 2), "win-1")
                .expect("valid");
        vc.load_view();

        let header = vc.page_header().expect("header");
        assert!(!header.has_separator);
        assert_eq!(
            header.title_field.as_ref().map(|t| t.text.as_str()),
            Some("Midnight Horizon")
        );
        assert_eq!(header.details_stack.len(), 3);
        assert_eq!(header.details_stack[0].action, Some(ContainerAction::OpenPrimaryDetail));
        assert_eq!(
            header.details_stack[1].action,
            Some(ContainerAction::OpenSecondaryDetail)
        );
        assert_eq!(header.details_stack[2].text, "2024 \u{00b7} 1 song");

        let table = vc.table_view().expect("album table");
        assert_eq!(table.kind, TableViewKind::DetailTracks);
        assert_eq!(table.delegate_kind, TableDelegateKind::AlbumDetailTracks);
        assert_eq!(
            table.column_autoresizing_style,
            TableColumnAutoresizingStyle::NoColumnAutoresizing
        );
    }

    #[test]
    fn notification_updates_and_deletions_match_library_id() {
        let item = make_album_item();
        let mut vc =
            LibraryContainerViewController::new(LibraryRepresentedItem::new(item, 3, Some(10), 1), "win-1")
                .expect("valid");
        vc.load_view();
        vc.drain_events();

        let unrelated = MediaLibraryContainerItem::new(999, ContainerItemKind::Album { year: 2020, number_of_tracks: 5 }, "Other");
        assert!(!vc.container_updated(unrelated));
        assert!(vc.drain_events().is_empty());

        let updated = MediaLibraryContainerItem::new(
            42,
            ContainerItemKind::Album {
                year: 2025,
                number_of_tracks: 4,
            },
            "Midnight Horizon (Deluxe)",
        );
        assert!(vc.container_updated(updated));
        assert_eq!(
            vc.page_header().expect("h").title_field.as_ref().map(|f| f.text.as_str()),
            Some("Midnight Horizon (Deluxe)")
        );
        assert_eq!(
            vc.drain_events(),
            vec![ContainerWindowEvent::UpdateLibraryToolbarSectionTitle]
        );

        assert!(!vc.container_deleted(&ContainerDeletedPayload::LibraryId(123)));
        assert!(vc.container_deleted(&ContainerDeletedPayload::LibraryId(42)));
        assert_eq!(
            vc.drain_events(),
            vec![ContainerWindowEvent::DismissLibraryContainers]
        );
    }

    #[test]
    fn artist_tracks_stale_guard_focus_and_actions() {
        let artist = MediaLibraryContainerItem::new(50, ContainerItemKind::Artist, "Aurora");
        let mut vc =
            LibraryContainerViewController::new(LibraryRepresentedItem::new(artist, 0, None, 0), "win-1")
                .expect("valid");
        vc.load_view();

        vc.set_represented_list_of_albums(vec![AlbumSummary {
            library_id: 100,
            title: "First".to_string(),
            tracks: vec![
                MediaRowItem {
                    library_id: 1001,
                    title: "Track 1".to_string(),
                    duration_ticks: vlc_tick_from_ms(120_000),
                },
                MediaRowItem {
                    library_id: 1002,
                    title: "Track 2".to_string(),
                    duration_ticks: vlc_tick_from_ms(150_000),
                },
            ],
        }]);

        // Stale generation (0) must be ignored.
        assert!(!vc.display_artist_track_rows(vec![], 0));
        assert_eq!(vc.table_view().expect("table").number_of_rows(), 2);
        assert_eq!(
            vc.albums_data_source().expect("albums").footer_reference_size.height,
            2.0 * vc.ui_units().internal_media_item_row_height
        );

        // Stale thumbnail revision must be ignored; current revision applies.
        assert!(!vc.apply_thumbnail(50, 99, Some("thumb_old".to_string())));
        assert!(vc.apply_thumbnail(50, 1, Some("thumb_new".to_string())));
        assert_eq!(
            vc.page_header().expect("header").artwork.image_id.as_deref(),
            Some("thumb_new")
        );

        assert_eq!(vc.focus_contents(), FocusTarget::CollectionView);
        vc.play();
        vc.queue();
        assert_eq!(vc.play_media_item(1).expect("row 1"), 1002);
        assert_eq!(
            vc.drain_events(),
            vec![
                ContainerWindowEvent::FocusCollectionView,
                ContainerWindowEvent::PlayRepresentedItem { library_id: 50 },
                ContainerWindowEvent::QueueRepresentedItem { library_id: 50 },
                ContainerWindowEvent::PlayMediaItem { library_id: 1002 },
            ]
        );

        vc.teardown();
        assert!(!vc.albums_data_source().expect("albums").observing_albums_kvo);
    }
}
