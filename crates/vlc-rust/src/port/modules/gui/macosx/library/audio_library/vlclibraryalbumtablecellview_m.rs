//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/audio-library/VLCLibraryAlbumTableCellView.m`.
//!
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Upstream author: Felix Paul Kühne <fkuehne # videolan -dot- org>
//!
//! Preserves upstream license provenance (GPL-2.0-or-later / LGPL-2.1-or-later).

use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Cell identifier for audio library album rows (`VLCAudioLibraryCellIdentifier`).
pub const VLC_AUDIO_LIBRARY_CELL_IDENTIFIER: &str = "VLCAudioLibraryCellIdentifier";

/// Table view identifier for the nested tracks table inside an album cell
/// (`VLCLibraryAlbumTableCellTableViewIdentifier`).
pub const VLC_LIBRARY_ALBUM_TABLE_CELL_TABLE_VIEW_IDENTIFIER: &str =
    "VLCLibraryAlbumTableCellTableViewIdentifier";

/// Table column identifier for the nested tracks table
/// (`VLCLibraryAlbumTableCellTableViewColumnIdentifier`).
pub const VLC_LIBRARY_ALBUM_TABLE_CELL_TABLE_VIEW_COLUMN_IDENTIFIER: &str =
    "VLCLibraryAlbumTableCellTableViewColumnIdentifier";

/// Default minimum height of `VLCLibraryAlbumTableCellView` in points
/// (`VLCLibraryAlbumTableCellViewDefaultHeight`).
pub const VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT: f64 = 168.0;

/// Vertical intercell spacing between track rows (`VLCLibraryInternalMediaItemIntercellSpacing`).
pub const VLC_LIBRARY_INTERNAL_MEDIA_ITEM_INTERCELL_SPACING: f64 = 2.0;

/// Row height of each track entry (`VLCLibraryInternalMediaItemRowHeight`).
pub const VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT: f64 = 40.0;

/// Spacing unit constants mirrored from `VLCUIUnits`.
pub const VLC_UI_LARGE_SPACING: f64 = 16.0;
pub const VLC_UI_MEDIUM_SPACING: f64 = 8.0;
pub const VLC_UI_SMALL_SPACING: f64 = 4.0;
pub const VLC_UI_SMALL_PLAYBACK_CONTROL_BUTTON_SIZE: f64 = 32.0;

/// Multiplier applied to `largeSpacing` in `expectedTableViewWidth`.
const EXPECTED_TABLE_VIEW_WIDTH_SPACING_MULTIPLIER: f64 = 3.75;

/// Notification name emitted when an album model updates (`VLCLibraryModelAlbumUpdated`).
pub const VLC_LIBRARY_MODEL_ALBUM_UPDATED: &str = "VLCLibraryModelAlbumUpdated";

/// Notification name emitted when an AppKit table view selection is changing
/// (`NSTableViewSelectionIsChangingNotification`).
pub const NS_TABLE_VIEW_SELECTION_IS_CHANGING_NOTIFICATION: &str =
    "NSTableViewSelectionIsChangingNotification";

/// Localized accessibility/tooltip labels and SF symbol identifiers.
pub const TOOLTIP_PLAY: &str = "Play";
pub const TOOLTIP_APPEND_TO_PLAY_QUEUE: &str = "Append to Play Queue";
pub const SYMBOL_PLAY_FILL: &str = "play.fill";
pub const SYMBOL_ELLIPSIS: &str = "ellipsis";

/// Target macOS version for availability-gated appearance configuration.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct MacOsVersion {
    pub major: u16,
    pub minor: u16,
}

impl MacOsVersion {
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    pub const fn at_least(self, major: u16, minor: u16) -> bool {
        self.major > major || (self.major == major && self.minor >= minor)
    }
}

impl Default for MacOsVersion {
    fn default() -> Self {
        Self::new(26, 0)
    }
}

/// 2D point/size geometry mirrored from Cocoa `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle mirrored from Cocoa `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn size(self) -> Size {
        Size::new(self.width, self.height)
    }
}

/// Semantic AppKit / VLC colors referenced by `VLCLibraryAlbumTableCellView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcUiColor {
    Default,
    VlcAccentColor,
    SecondaryLabelColor,
    TertiaryLabelColor,
    ClearColor,
}

/// Semantic fonts referenced by `VLCLibraryAlbumTableCellView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcUiFont {
    Default,
    LibrarySubsectionHeader,
    LibrarySubsectionSubheader,
}

/// Button bezel style (`NSBezelStyle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ButtonBezelStyle {
    #[default]
    Default,
    Glass,
}

/// Button border shape (`NSControlBorderShape`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlBorderShape {
    #[default]
    Default,
    Circle,
    Capsule,
}

/// Image scaling mode (`NSImageScaling`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ImageScaling {
    #[default]
    None,
    ProportionallyDown,
    ProportionallyUpOrDown,
}

/// Control size (`NSControlSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlSize {
    #[default]
    Regular,
    Small,
}

/// Scroll elasticity (`NSScrollElasticity`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScrollElasticity {
    #[default]
    Automatic,
    None,
    Allowed,
}

/// Table view visual style (`NSTableViewStyle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TableViewStyle {
    #[default]
    Automatic,
    FullWidth,
}

/// Table view grid mask (`NSTableViewGridLineStyle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TableGridStyle {
    #[default]
    None,
    SolidHorizontalGridLine,
}

/// Table view row size style (`NSTableViewRowSizeStyle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TableRowSizeStyle {
    #[default]
    Default,
    Custom,
}

/// Scroll wheel routing result for `VlcNonScrollableScrollView`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum ScrollWheelOutcome {
    ForwardedToNextResponder { delta_x: f64, delta_y: f64 },
}

/// Pure-Rust port of `VLCNonScrollableScrollView` (`NSScrollView` subclass that
/// forwards scroll wheel events to its next responder rather than consuming them).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcNonScrollableScrollView {
    pub frame: Rect,
    pub has_border: bool,
    pub has_vertical_scroller: bool,
    pub has_horizontal_scroller: bool,
    pub draws_background: bool,
    pub vertical_scroll_elasticity: ScrollElasticity,
    pub horizontal_scroll_elasticity: ScrollElasticity,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub height_constraint: f64,
    pub height_constraint_active: bool,
    pub forwarded_scroll_events: usize,
}

impl Default for VlcNonScrollableScrollView {
    fn default() -> Self {
        Self {
            frame: Rect::default(),
            has_border: false,
            has_vertical_scroller: false,
            has_horizontal_scroller: false,
            draws_background: false,
            vertical_scroll_elasticity: ScrollElasticity::None,
            horizontal_scroll_elasticity: ScrollElasticity::None,
            translates_autoresizing_mask_into_constraints: false,
            height_constraint: 0.0,
            height_constraint_active: false,
            forwarded_scroll_events: 0,
        }
    }
}

impl VlcNonScrollableScrollView {
    /// Mirrors `-[VLCNonScrollableScrollView scrollWheel:]`: passes the scroll
    /// event to `nextResponder` instead of handling it.
    pub fn scroll_wheel(&mut self, delta_x: f64, delta_y: f64) -> ScrollWheelOutcome {
        self.forwarded_scroll_events = self.forwarded_scroll_events.saturating_add(1);
        ScrollWheelOutcome::ForwardedToNextResponder { delta_x, delta_y }
    }
}

/// Parent group context (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MediaLibraryParentGroupType {
    #[default]
    Unknown,
    AudioLibrary,
    Album,
    Artist,
    Genre,
}

/// Track media item stored inside an album (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub track_number: u32,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl MediaLibraryMediaItem {
    pub fn new(library_id: i64, title: impl Into<String>, track_number: u32, duration: VlcTick) -> Self {
        Self {
            library_id,
            title: title.into(),
            track_number,
            duration,
            meta: VlcMeta::new(),
        }
    }
}

/// Album metadata model (`VLCMediaLibraryAlbum`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaLibraryAlbum {
    pub library_id: i64,
    pub display_string: String,
    pub artist_name: String,
    pub genre_string: String,
    pub year: i32,
    pub summary: String,
    pub duration_string: String,
    pub number_of_tracks: usize,
    pub primary_actionable_detail: bool,
    pub secondary_actionable_detail: bool,
    pub primary_actionable_detail_library_id: Option<i64>,
    pub secondary_actionable_detail_library_id: Option<i64>,
    pub media_items: Vec<MediaLibraryMediaItem>,
}

impl MediaLibraryAlbum {
    pub fn new(library_id: i64, display_string: impl Into<String>) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            artist_name: String::new(),
            genre_string: String::new(),
            year: 0,
            summary: String::new(),
            duration_string: String::new(),
            number_of_tracks: 0,
            primary_actionable_detail: false,
            secondary_actionable_detail: false,
            primary_actionable_detail_library_id: None,
            secondary_actionable_detail_library_id: None,
            media_items: Vec::new(),
        }
    }

    pub fn effective_track_count(&self) -> usize {
        if self.number_of_tracks > 0 {
            self.number_of_tracks
        } else {
            self.media_items.len()
        }
    }
}

/// Library item payload held inside `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryItem {
    Album(MediaLibraryAlbum),
    MediaItem(MediaLibraryMediaItem),
}

impl LibraryItem {
    pub fn library_id(&self) -> i64 {
        match self {
            Self::Album(album) => album.library_id,
            Self::MediaItem(item) => item.library_id,
        }
    }

    pub fn as_album(&self) -> Option<&MediaLibraryAlbum> {
        match self {
            Self::Album(album) => Some(album),
            Self::MediaItem(_) => None,
        }
    }
}

/// Represented library item wrapper (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryRepresentedItem {
    pub item: LibraryItem,
    pub parent_type: MediaLibraryParentGroupType,
}

impl LibraryRepresentedItem {
    pub fn from_album(album: MediaLibraryAlbum, parent_type: MediaLibraryParentGroupType) -> Self {
        Self {
            item: LibraryItem::Album(album),
            parent_type,
        }
    }

    pub fn from_media_item(
        media_item: MediaLibraryMediaItem,
        parent_type: MediaLibraryParentGroupType,
    ) -> Self {
        Self {
            item: LibraryItem::MediaItem(media_item),
            parent_type,
        }
    }

    pub fn library_id(&self) -> i64 {
        self.item.library_id()
    }
}

/// Prototype layout dimensions used by `+[VLCLibraryAlbumTableCellView heightForAlbum:]`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct AlbumPrototypeMetrics {
    pub album_name_height: f64,
    pub artist_name_height: f64,
    pub image_height: f64,
    pub summary_height: f64,
    pub year_height: f64,
}

impl Default for AlbumPrototypeMetrics {
    fn default() -> Self {
        Self {
            album_name_height: 20.0,
            artist_name_height: 16.0,
            image_height: 100.0,
            summary_height: 16.0,
            year_height: 16.0,
        }
    }
}

/// State for an AppKit `NSTextField` outlet.
#[derive(Debug, Clone, PartialEq)]
pub struct TextFieldState {
    pub frame: Rect,
    pub string_value: String,
    pub int_value: i32,
    pub font: VlcUiFont,
    pub hidden: bool,
}

impl Default for TextFieldState {
    fn default() -> Self {
        Self {
            frame: Rect::default(),
            string_value: String::new(),
            int_value: 0,
            font: VlcUiFont::Default,
            hidden: false,
        }
    }
}

/// State for an AppKit `NSButton` outlet.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonState {
    pub title: String,
    pub frame: Rect,
    pub font: VlcUiFont,
    pub action_selector: Option<&'static str>,
    pub tool_tip: String,
    pub accessibility_label: String,
    pub hidden: bool,
    pub enabled: bool,
    pub bordered: bool,
    pub bezel_style: ButtonBezelStyle,
    pub border_shape: ControlBorderShape,
    pub system_symbol_name: Option<String>,
    pub image_scaling: ImageScaling,
    pub control_size: ControlSize,
    pub content_tint_color: VlcUiColor,
    pub width_constraint: Option<f64>,
    pub height_constraint: Option<f64>,
}

impl Default for ButtonState {
    fn default() -> Self {
        Self {
            title: String::new(),
            frame: Rect::default(),
            font: VlcUiFont::Default,
            action_selector: None,
            tool_tip: String::new(),
            accessibility_label: String::new(),
            hidden: false,
            enabled: true,
            bordered: false,
            bezel_style: ButtonBezelStyle::Default,
            border_shape: ControlBorderShape::Default,
            system_symbol_name: None,
            image_scaling: ImageScaling::None,
            control_size: ControlSize::Regular,
            content_tint_color: VlcUiColor::Default,
            width_constraint: None,
            height_constraint: None,
        }
    }
}

/// State for an `VLCImageView` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ImageViewState {
    pub frame: Rect,
    pub image_key: Option<String>,
}

/// State for `VLCTrackingView` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TrackingViewState {
    pub views_to_hide: Vec<&'static str>,
}

/// State for an AppKit `NSTableColumn`.
#[derive(Debug, Clone, PartialEq)]
pub struct TableColumnState {
    pub identifier: String,
    pub width: f64,
    pub max_width: f64,
}

impl TableColumnState {
    pub fn new(identifier: impl Into<String>, width: f64) -> Self {
        Self {
            identifier: identifier.into(),
            width,
            max_width: f32::MAX as f64,
        }
    }
}

/// State for the nested `VLCLibraryTableView` displaying album tracks.
#[derive(Debug, Clone, PartialEq)]
pub struct TracksTableViewState {
    pub instance_id: u64,
    pub identifier: String,
    pub allows_multiple_selection: bool,
    pub has_header_view: bool,
    pub style: TableViewStyle,
    pub grid_style_mask: TableGridStyle,
    pub intercell_spacing: Size,
    pub row_size_style: TableRowSizeStyle,
    pub uses_automatic_row_heights: bool,
    pub row_height: f64,
    pub background_color: VlcUiColor,
    pub columns: Vec<TableColumnState>,
    pub selected_rows: Vec<usize>,
    pub clicked_row: Option<isize>,
    pub double_action_selector: Option<&'static str>,
    pub reload_count: usize,
}

impl TracksTableViewState {
    pub fn new(instance_id: u64) -> Self {
        Self {
            instance_id,
            identifier: String::new(),
            allows_multiple_selection: false,
            has_header_view: true,
            style: TableViewStyle::Automatic,
            grid_style_mask: TableGridStyle::None,
            intercell_spacing: Size::new(3.0, 2.0),
            row_size_style: TableRowSizeStyle::Default,
            uses_automatic_row_heights: true,
            row_height: 17.0,
            background_color: VlcUiColor::Default,
            columns: Vec::new(),
            selected_rows: Vec::new(),
            clicked_row: None,
            double_action_selector: None,
            reload_count: 0,
        }
    }

    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    pub fn deselect_all(&mut self) {
        self.selected_rows.clear();
    }
}

/// Internal tracks data source state (`VLCLibraryItemInternalMediaItemsDataSource`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TracksDataSourceState {
    pub represented_album_id: Option<i64>,
    pub pending_generation: u64,
    pub loaded_tracks_count: usize,
}

/// Outcome returned by cell interaction actions (`playInstantly`, `addToPlayQueue`,
/// `primaryDetailAction`, `secondaryDetailAction`, `tracksTableViewDoubleClickAction`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CellActionOutcome {
    Play(LibraryRepresentedItem),
    Queue(LibraryRepresentedItem),
    PresentLibraryItem { library_id: i64 },
}

impl fmt::Display for CellActionOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Play(item) => write!(f, "Play(library_id={})", item.library_id()),
            Self::Queue(item) => write!(f, "Queue(library_id={})", item.library_id()),
            Self::PresentLibraryItem { library_id } => {
                write!(f, "PresentLibraryItem(library_id={library_id})")
            }
        }
    }
}

/// Pure-Rust representation of `VLCLibraryAlbumTableCellView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryAlbumTableCellView {
    pub frame: Rect,
    pub macos_version: MacOsVersion,
    pub tracking_view: TrackingViewState,
    pub represented_image_view: ImageViewState,
    pub album_name_text_field: TextFieldState,
    pub artist_name_text_button: ButtonState,
    pub genre_name_text_button: ButtonState,
    pub summary_text_field: TextFieldState,
    pub year_text_field: TextFieldState,
    pub play_instantly_button: ButtonState,
    pub add_to_play_queue_button: ButtonState,
    pub tracks_scroll_view: Option<VlcNonScrollableScrollView>,
    pub tracks_table_view: Option<TracksTableViewState>,
    pub tracks_data_source: TracksDataSourceState,
    pub layout_visual_constraints: Vec<String>,
    pub observed_notifications: Vec<&'static str>,
    pub library_controller_bound: bool,
    protected_represented_item: Option<LibraryRepresentedItem>,
    thumbnail_request_generation: u64,
    tracks_request_generation: u64,
    table_instance_id: u64,
}

impl Default for VlcLibraryAlbumTableCellView {
    fn default() -> Self {
        Self::new(1)
    }
}

impl VlcLibraryAlbumTableCellView {
    /// Creates a new un-awakened cell view instance with default geometry.
    pub fn new(table_instance_id: u64) -> Self {
        let prototype = AlbumPrototypeMetrics::default();
        Self {
            frame: Rect::new(0.0, 0.0, 640.0, VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT),
            macos_version: MacOsVersion::default(),
            tracking_view: TrackingViewState::default(),
            represented_image_view: ImageViewState {
                frame: Rect::new(0.0, 0.0, 100.0, prototype.image_height),
                image_key: None,
            },
            album_name_text_field: TextFieldState {
                frame: Rect::new(0.0, 0.0, 300.0, prototype.album_name_height),
                ..TextFieldState::default()
            },
            artist_name_text_button: ButtonState {
                frame: Rect::new(0.0, 0.0, 200.0, prototype.artist_name_height),
                ..ButtonState::default()
            },
            genre_name_text_button: ButtonState::default(),
            summary_text_field: TextFieldState {
                frame: Rect::new(0.0, 0.0, 100.0, prototype.summary_height),
                ..TextFieldState::default()
            },
            year_text_field: TextFieldState {
                frame: Rect::new(0.0, 0.0, 100.0, prototype.year_height),
                ..TextFieldState::default()
            },
            play_instantly_button: ButtonState::default(),
            add_to_play_queue_button: ButtonState::default(),
            tracks_scroll_view: None,
            tracks_table_view: None,
            tracks_data_source: TracksDataSourceState::default(),
            layout_visual_constraints: Vec::new(),
            observed_notifications: Vec::new(),
            library_controller_bound: false,
            protected_represented_item: None,
            thumbnail_request_generation: 0,
            tracks_request_generation: 0,
            table_instance_id,
        }
    }

    /// Mirrors `+[VLCLibraryAlbumTableCellView defaultHeight]`.
    pub const fn default_height() -> f64 {
        VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT
    }

    /// Mirrors `+[VLCLibraryAlbumTableCellView heightForAlbum:]` using explicit prototype metrics.
    pub fn height_for_album(
        album: &MediaLibraryAlbum,
        prototype: &AlbumPrototypeMetrics,
    ) -> f64 {
        let artwork_and_secondary_labels_height = VLC_UI_LARGE_SPACING
            + prototype.image_height
            + VLC_UI_MEDIUM_SPACING
            + prototype.summary_height
            + VLC_UI_SMALL_SPACING
            + prototype.year_height
            + VLC_UI_LARGE_SPACING;

        let number_of_tracks = album.effective_track_count() as f64;
        let tracks_height = number_of_tracks
            * (VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT
                + VLC_LIBRARY_INTERNAL_MEDIA_ITEM_INTERCELL_SPACING);

        let title_and_table_view_height = VLC_UI_LARGE_SPACING
            + prototype.album_name_height
            + VLC_UI_SMALL_SPACING
            + prototype.artist_name_height
            + VLC_UI_MEDIUM_SPACING
            + tracks_height
            + VLC_UI_LARGE_SPACING;

        title_and_table_view_height
            .max(artwork_and_secondary_labels_height)
            .max(VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT)
    }

    /// Convenience variant of `height_for_album` using default prototype metrics.
    pub fn height_for_album_default(album: &MediaLibraryAlbum) -> f64 {
        Self::height_for_album(album, &AlbumPrototypeMetrics::default())
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView height]`.
    pub fn height(&self) -> f64 {
        if self.protected_represented_item.is_none() {
            return -1.0;
        }

        let artwork_and_secondary_labels_height = VLC_UI_LARGE_SPACING
            + self.represented_image_view.frame.height
            + VLC_UI_MEDIUM_SPACING
            + self.summary_text_field.frame.height
            + VLC_UI_SMALL_SPACING
            + self.year_text_field.frame.height
            + VLC_UI_LARGE_SPACING;

        if self.tracks_table_view.is_none() {
            return artwork_and_secondary_labels_height;
        }

        let title_and_table_view_height = VLC_UI_LARGE_SPACING
            + self.album_name_text_field.frame.height
            + VLC_UI_SMALL_SPACING
            + self.artist_name_text_button.frame.height
            + VLC_UI_MEDIUM_SPACING
            + self.expected_table_view_height()
            + VLC_UI_LARGE_SPACING;

        if title_and_table_view_height > artwork_and_secondary_labels_height {
            title_and_table_view_height
        } else {
            artwork_and_secondary_labels_height
        }
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView expectedTableViewWidth]`.
    pub fn expected_table_view_width(&self) -> f64 {
        self.frame.width
            - self.represented_image_view.frame.width
            - VLC_UI_LARGE_SPACING * EXPECTED_TABLE_VIEW_WIDTH_SPACING_MULTIPLIER
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView expectedTableViewHeight]`.
    pub fn expected_table_view_height(&self) -> f64 {
        let Some(represented_item) = &self.protected_represented_item else {
            return -1.0;
        };
        let Some(album) = represented_item.item.as_album() else {
            return -1.0;
        };

        let intercell_height = self
            .tracks_table_view
            .as_ref()
            .map_or(0.0, |table| table.intercell_spacing.height);
        let number_of_tracks = album.effective_track_count() as f64;
        number_of_tracks * (VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT + intercell_height)
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView awakeFromNib]`.
    pub fn awake_from_nib(&mut self) {
        self.setup_tracks_table_view();

        self.album_name_text_field.font = VlcUiFont::LibrarySubsectionHeader;
        self.artist_name_text_button.font = VlcUiFont::LibrarySubsectionSubheader;
        self.genre_name_text_button.font = VlcUiFont::LibrarySubsectionSubheader;
        self.artist_name_text_button.action_selector = Some("primaryDetailAction:");
        self.genre_name_text_button.action_selector = Some("secondaryDetailAction:");

        self.tracking_view.views_to_hide = vec!["playInstantlyButton", "addToPlayQueueButton"];

        self.play_instantly_button.tool_tip = TOOLTIP_PLAY.to_string();
        self.play_instantly_button.accessibility_label = TOOLTIP_PLAY.to_string();
        self.add_to_play_queue_button.tool_tip = TOOLTIP_APPEND_TO_PLAY_QUEUE.to_string();
        self.add_to_play_queue_button.accessibility_label =
            TOOLTIP_APPEND_TO_PLAY_QUEUE.to_string();

        if self.macos_version.at_least(26, 0) {
            self.play_instantly_button.bordered = true;
            self.play_instantly_button.bezel_style = ButtonBezelStyle::Glass;
            self.play_instantly_button.border_shape = ControlBorderShape::Circle;
            self.play_instantly_button.system_symbol_name = Some(SYMBOL_PLAY_FILL.to_string());
            self.play_instantly_button.image_scaling = ImageScaling::ProportionallyDown;
            self.play_instantly_button.control_size = ControlSize::Small;

            self.add_to_play_queue_button.bordered = true;
            self.add_to_play_queue_button.bezel_style = ButtonBezelStyle::Glass;
            self.add_to_play_queue_button.border_shape = ControlBorderShape::Capsule;
            self.add_to_play_queue_button.system_symbol_name = Some(SYMBOL_ELLIPSIS.to_string());
            self.add_to_play_queue_button.image_scaling = ImageScaling::ProportionallyUpOrDown;
            self.add_to_play_queue_button.control_size = ControlSize::Small;
        }

        let button_size = VLC_UI_SMALL_PLAYBACK_CONTROL_BUTTON_SIZE;
        self.play_instantly_button.width_constraint = Some(button_size);
        self.play_instantly_button.height_constraint = Some(button_size);
        self.add_to_play_queue_button.width_constraint = Some(button_size);
        self.add_to_play_queue_button.height_constraint = Some(button_size);

        if self.macos_version.at_least(10, 14) {
            self.artist_name_text_button.content_tint_color = VlcUiColor::VlcAccentColor;
            self.genre_name_text_button.content_tint_color = VlcUiColor::SecondaryLabelColor;
        }

        self.prepare_for_reuse();
        self.register_notification(VLC_LIBRARY_MODEL_ALBUM_UPDATED);
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView setupTracksTableView]`.
    pub fn setup_tracks_table_view(&mut self) {
        let mut scroll_view = VlcNonScrollableScrollView {
            frame: Rect::default(),
            has_border: false,
            has_vertical_scroller: false,
            has_horizontal_scroller: false,
            draws_background: false,
            vertical_scroll_elasticity: ScrollElasticity::None,
            horizontal_scroll_elasticity: ScrollElasticity::None,
            translates_autoresizing_mask_into_constraints: false,
            height_constraint: 0.0,
            height_constraint_active: true,
            forwarded_scroll_events: 0,
        };

        let mut table_view = TracksTableViewState::new(self.table_instance_id);
        table_view.identifier = VLC_LIBRARY_ALBUM_TABLE_CELL_TABLE_VIEW_IDENTIFIER.to_string();
        table_view.allows_multiple_selection = true;
        table_view.has_header_view = false;

        let column_width = self.expected_table_view_width();
        let column = TableColumnState::new(
            VLC_LIBRARY_ALBUM_TABLE_CELL_TABLE_VIEW_COLUMN_IDENTIFIER,
            column_width,
        );
        table_view.columns.push(column);

        if self.macos_version.at_least(11, 0) {
            table_view.style = TableViewStyle::FullWidth;
        }
        table_view.grid_style_mask = TableGridStyle::SolidHorizontalGridLine;
        table_view.intercell_spacing.height = VLC_LIBRARY_INTERNAL_MEDIA_ITEM_INTERCELL_SPACING;
        table_view.row_size_style = TableRowSizeStyle::Custom;
        table_view.uses_automatic_row_heights = false;
        table_view.row_height = VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT;
        table_view.background_color = VlcUiColor::ClearColor;
        table_view.double_action_selector = Some("tracksTableViewDoubleClickAction:");

        scroll_view.height_constraint = 0.0;
        scroll_view.height_constraint_active = true;

        self.layout_visual_constraints = vec![
            format!(
                "H:|-{}-[representedImageView]-{}-[tracksScrollView]-{}-|",
                VLC_UI_LARGE_SPACING, VLC_UI_LARGE_SPACING, VLC_UI_LARGE_SPACING
            ),
            format!(
                "V:|-{}-[albumNameTextField]-{}-[artistNameTextButton]-{}-[tracksScrollView]->={}-|",
                VLC_UI_LARGE_SPACING,
                VLC_UI_SMALL_SPACING,
                VLC_UI_MEDIUM_SPACING,
                VLC_UI_LARGE_SPACING
            ),
        ];

        self.tracks_scroll_view = Some(scroll_view);
        self.tracks_table_view = Some(table_view);
        self.register_notification(NS_TABLE_VIEW_SELECTION_IS_CHANGING_NOTIFICATION);
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView prepareForReuse]`.
    pub fn prepare_for_reuse(&mut self) {
        self.represented_image_view.image_key = None;
        self.album_name_text_field.string_value.clear();
        self.artist_name_text_button.title.clear();
        self.genre_name_text_button.title.clear();
        self.year_text_field.string_value.clear();
        self.year_text_field.int_value = 0;
        self.summary_text_field.string_value.clear();
        self.year_text_field.hidden = false;
        self.play_instantly_button.hidden = true;
        self.add_to_play_queue_button.hidden = true;

        if self.macos_version.at_least(10, 14) {
            self.artist_name_text_button.content_tint_color = VlcUiColor::VlcAccentColor;
            self.genre_name_text_button.content_tint_color = VlcUiColor::SecondaryLabelColor;
        }

        self.tracks_data_source.represented_album_id = None;
        self.tracks_data_source.loaded_tracks_count = 0;
        if let Some(scroll_view) = &mut self.tracks_scroll_view {
            scroll_view.height_constraint = 0.0;
        }
        if let Some(table_view) = &mut self.tracks_table_view {
            table_view.reload_data();
        }
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView updateTracksScrollViewHeight]`.
    pub fn update_tracks_scroll_view_height(&mut self) {
        let height = self.expected_table_view_height().max(0.0);
        if let Some(scroll_view) = &mut self.tracks_scroll_view {
            scroll_view.height_constraint = height;
        }
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView handleAlbumUpdated:]`.
    /// Returns `Ok(true)` if the updated album matched and refreshed the cell.
    pub fn handle_album_updated(&mut self, updated_album: &MediaLibraryAlbum) -> VlcResult<bool> {
        let Some(current) = &self.protected_represented_item else {
            return Ok(false);
        };
        if current.library_id() != updated_album.library_id {
            return Ok(false);
        }

        let updated_item =
            LibraryRepresentedItem::from_album(updated_album.clone(), current.parent_type);
        self.set_represented_item(Some(updated_item))?;
        Ok(true)
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView setFrameSize:]`.
    pub fn set_frame_size(&mut self, size: Size) {
        self.frame.width = size.width;
        self.frame.height = size.height;

        let expected_width = self.expected_table_view_width();
        if let Some(table_view) = &mut self.tracks_table_view
            && let Some(column) = table_view.columns.first_mut()
        {
            column.width = expected_width;
        }
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView playInstantly:]`.
    pub fn play_instantly(&self) -> Option<CellActionOutcome> {
        self.protected_represented_item
            .clone()
            .map(CellActionOutcome::Play)
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView addToPlayQueue:]`.
    pub fn add_to_play_queue(&self) -> Option<CellActionOutcome> {
        self.protected_represented_item
            .clone()
            .map(CellActionOutcome::Queue)
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView primaryDetailAction:]`.
    pub fn primary_detail_action(&self) -> Option<CellActionOutcome> {
        let album = self.protected_represented_item.as_ref()?.item.as_album()?;
        if !album.primary_actionable_detail {
            return None;
        }
        album
            .primary_actionable_detail_library_id
            .map(|library_id| CellActionOutcome::PresentLibraryItem { library_id })
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView secondaryDetailAction:]`.
    pub fn secondary_detail_action(&self) -> Option<CellActionOutcome> {
        let album = self.protected_represented_item.as_ref()?.item.as_album()?;
        if !album.secondary_actionable_detail {
            return None;
        }
        album
            .secondary_actionable_detail_library_id
            .map(|library_id| CellActionOutcome::PresentLibraryItem { library_id })
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView representedItem]`.
    pub fn represented_item(&self) -> Option<&LibraryRepresentedItem> {
        self.protected_represented_item.as_ref()
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView setRepresentedItem:]`.
    ///
    /// Returns `(thumbnail_generation, tracks_generation)` tokens that can be
    /// passed to `complete_thumbnail_fetch` and `complete_tracks_load` to model
    /// the weak-self async completion handlers safely.
    pub fn set_represented_item(
        &mut self,
        represented_item: Option<LibraryRepresentedItem>,
    ) -> VlcResult<Option<(u64, u64)>> {
        let Some(item) = represented_item else {
            return Ok(None);
        };

        let album = item.item.as_album().ok_or_else(|| {
            VlcError::InvalidArg("Represented item should be a medialibraryalbum!".to_string())
        })?;

        self.album_name_text_field.string_value = album.display_string.clone();
        self.artist_name_text_button.title = album.artist_name.clone();
        self.genre_name_text_button.title = album.genre_string.clone();

        if album.year > 0 {
            self.year_text_field.int_value = album.year;
            self.year_text_field.string_value = album.year.to_string();
            self.year_text_field.hidden = false;
        } else {
            self.year_text_field.hidden = true;
        }

        if !album.summary.is_empty() {
            self.summary_text_field.string_value = album.summary.clone();
        } else {
            self.summary_text_field.string_value = album.duration_string.clone();
        }

        let primary_actionable = album.primary_actionable_detail;
        let secondary_actionable = album.secondary_actionable_detail;
        self.artist_name_text_button.enabled = primary_actionable;
        self.genre_name_text_button.enabled = secondary_actionable;

        if self.macos_version.at_least(10, 14) {
            self.artist_name_text_button.content_tint_color = if primary_actionable {
                VlcUiColor::VlcAccentColor
            } else {
                VlcUiColor::SecondaryLabelColor
            };
            self.genre_name_text_button.content_tint_color = if secondary_actionable {
                VlcUiColor::SecondaryLabelColor
            } else {
                VlcUiColor::TertiaryLabelColor
            };
        }

        let album_id = album.library_id;
        let track_count = album.media_items.len();
        self.protected_represented_item = Some(item);

        self.update_tracks_scroll_view_height();

        self.thumbnail_request_generation = self.thumbnail_request_generation.saturating_add(1);
        self.tracks_request_generation = self.tracks_request_generation.saturating_add(1);
        self.tracks_data_source.represented_album_id = Some(album_id);
        self.tracks_data_source.pending_generation = self.tracks_request_generation;
        self.tracks_data_source.loaded_tracks_count = track_count;

        Ok(Some((
            self.thumbnail_request_generation,
            self.tracks_request_generation,
        )))
    }

    /// Completes an async thumbnail lookup if the cell still represents the same album
    /// and generation. Mirrors the `thumbnailForLibraryItem:withCompletion:` guard.
    pub fn complete_thumbnail_fetch(
        &mut self,
        album_library_id: i64,
        generation: u64,
        thumbnail_key: String,
    ) -> bool {
        let matches_album = self
            .protected_represented_item
            .as_ref()
            .and_then(|r| r.item.as_album())
            .is_some_and(|a| a.library_id == album_library_id);

        if !matches_album || generation != self.thumbnail_request_generation {
            return false;
        }

        self.represented_image_view.image_key = Some(thumbnail_key);
        true
    }

    /// Completes an async tracks data-source load if the generation is still current.
    /// Mirrors `[_tracksDataSource setRepresentedItem:album withCompletion:]`.
    pub fn complete_tracks_load(&mut self, generation: u64) -> bool {
        if generation != self.tracks_request_generation {
            return false;
        }

        if let Some(table_view) = &mut self.tracks_table_view {
            table_view.reload_data();
        }
        self.update_tracks_scroll_view_height();
        true
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView tracksTableViewDoubleClickAction:]`.
    pub fn tracks_table_view_double_click_action(&mut self) -> Option<CellActionOutcome> {
        self.library_controller_bound = true;

        let clicked_row = self.tracks_table_view.as_ref()?.clicked_row?;
        if clicked_row < 0 {
            return None;
        }

        let album = self.protected_represented_item.as_ref()?.item.as_album()?;
        let row_idx = clicked_row as usize;
        let media_item = album.media_items.get(row_idx)?.clone();

        Some(CellActionOutcome::Play(
            LibraryRepresentedItem::from_media_item(media_item, MediaLibraryParentGroupType::Album),
        ))
    }

    /// Mirrors `-[VLCLibraryAlbumTableCellView handleTableViewSelectionIsChanging:]`.
    /// Returns `Ok(true)` when another album cell's tracks table selection changed and
    /// caused this cell's tracks table to deselect all rows.
    pub fn handle_table_view_selection_is_changing(
        &mut self,
        source_instance_id: u64,
        source_identifier: &str,
    ) -> VlcResult<bool> {
        if source_identifier.is_empty() {
            return Err(VlcError::InvalidArg(
                "Table view selection changing notification should carry valid table view"
                    .to_string(),
            ));
        }

        let Some(table_view) = &mut self.tracks_table_view else {
            return Ok(false);
        };

        if source_instance_id != table_view.instance_id
            && source_identifier == VLC_LIBRARY_ALBUM_TABLE_CELL_TABLE_VIEW_IDENTIFIER
        {
            table_view.deselect_all();
            return Ok(true);
        }

        Ok(false)
    }

    fn register_notification(&mut self, name: &'static str) {
        if !self.observed_notifications.contains(&name) {
            self.observed_notifications.push(name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_album(id: i64, track_count: usize) -> MediaLibraryAlbum {
        let mut album = MediaLibraryAlbum::new(id, "Kind of Blue");
        album.artist_name = "Miles Davis".to_string();
        album.genre_string = "Jazz".to_string();
        album.year = 1959;
        album.duration_string = "45:44".to_string();
        album.number_of_tracks = track_count;
        album.primary_actionable_detail = true;
        album.secondary_actionable_detail = true;
        album.primary_actionable_detail_library_id = Some(101);
        album.secondary_actionable_detail_library_id = Some(202);
        album.media_items = (0..track_count)
            .map(|i| {
                MediaLibraryMediaItem::new(
                    1000 + i as i64,
                    format!("Track {}", i + 1),
                    (i + 1) as u32,
                    vlc_tick_from_sec(180),
                )
            })
            .collect();
        album
    }

    #[test]
    fn test_height_calculations_and_expected_dimensions() {
        assert_eq!(VlcLibraryAlbumTableCellView::default_height(), 168.0);

        let small_album = sample_album(1, 1);
        // Artwork + secondary labels: 16 + 100 + 8 + 16 + 4 + 16 + 16 = 176.0
        assert_eq!(
            VlcLibraryAlbumTableCellView::height_for_album_default(&small_album),
            176.0
        );

        let compact_prototype = AlbumPrototypeMetrics {
            image_height: 80.0,
            ..AlbumPrototypeMetrics::default()
        };
        // Artwork + secondary labels = 156.0, title + 1 track = 122.0 -> clamped to 168.0
        assert_eq!(
            VlcLibraryAlbumTableCellView::height_for_album(&small_album, &compact_prototype),
            168.0
        );

        let large_album = sample_album(2, 10);
        // 16 + 20 + 4 + 16 + 8 + 10*(40+2) + 16 = 500.0
        assert_eq!(
            VlcLibraryAlbumTableCellView::height_for_album_default(&large_album),
            500.0
        );

        let mut cell = VlcLibraryAlbumTableCellView::new(1);
        // Without represented item, height and expected table view height return -1.0
        assert_eq!(cell.height(), -1.0);
        assert_eq!(cell.expected_table_view_height(), -1.0);

        cell.awake_from_nib();
        cell.set_frame_size(Size::new(600.0, 200.0));
        // 600 - 100 - 16*3.75 = 440.0
        assert_eq!(cell.expected_table_view_width(), 440.0);
        assert_eq!(
            cell.tracks_table_view.as_ref().unwrap().columns[0].width,
            440.0
        );
    }

    #[test]
    fn test_awake_from_nib_prepare_for_reuse_and_scroll_forwarding() {
        let mut cell = VlcLibraryAlbumTableCellView::new(7);
        cell.macos_version = MacOsVersion::new(26, 0);
        cell.awake_from_nib();

        assert_eq!(cell.play_instantly_button.bezel_style, ButtonBezelStyle::Glass);
        assert_eq!(
            cell.play_instantly_button.border_shape,
            ControlBorderShape::Circle
        );
        assert_eq!(
            cell.add_to_play_queue_button.border_shape,
            ControlBorderShape::Capsule
        );
        assert_eq!(cell.play_instantly_button.width_constraint, Some(32.0));
        assert!(cell.play_instantly_button.hidden);
        assert!(cell.add_to_play_queue_button.hidden);
        assert!(!cell.year_text_field.hidden);
        assert_eq!(
            cell.observed_notifications,
            vec![
                NS_TABLE_VIEW_SELECTION_IS_CHANGING_NOTIFICATION,
                VLC_LIBRARY_MODEL_ALBUM_UPDATED
            ]
        );

        let scroll = cell.tracks_scroll_view.as_mut().unwrap();
        assert_eq!(
            scroll.scroll_wheel(0.0, -12.0),
            ScrollWheelOutcome::ForwardedToNextResponder {
                delta_x: 0.0,
                delta_y: -12.0
            }
        );
        assert_eq!(scroll.forwarded_scroll_events, 1);
    }

    #[test]
    fn test_set_represented_item_and_async_stale_guards() {
        let mut cell = VlcLibraryAlbumTableCellView::new(1);
        cell.awake_from_nib();

        // Non-album item returns InvalidArg (mirrors NSAssert)
        let track_only = LibraryRepresentedItem::from_media_item(
            MediaLibraryMediaItem::new(99, "Solo", 1, vlc_tick_from_sec(60)),
            MediaLibraryParentGroupType::AudioLibrary,
        );
        assert!(cell.set_represented_item(Some(track_only)).is_err());

        let mut album = sample_album(42, 4);
        album.year = 0;
        album.summary.clear();
        album.secondary_actionable_detail = false;

        let tokens = cell
            .set_represented_item(Some(LibraryRepresentedItem::from_album(
                album,
                MediaLibraryParentGroupType::AudioLibrary,
            )))
            .unwrap()
            .unwrap();

        assert_eq!(cell.album_name_text_field.string_value, "Kind of Blue");
        assert_eq!(cell.artist_name_text_button.title, "Miles Davis");
        assert_eq!(cell.summary_text_field.string_value, "45:44");
        assert!(cell.year_text_field.hidden);
        assert!(cell.artist_name_text_button.enabled);
        assert!(!cell.genre_name_text_button.enabled);
        assert_eq!(
            cell.genre_name_text_button.content_tint_color,
            VlcUiColor::TertiaryLabelColor
        );

        // Stale thumbnail / tracks completions are rejected; current ones apply
        assert!(!cell.complete_thumbnail_fetch(42, tokens.0 + 1, "stale.png".into()));
        assert!(cell.complete_thumbnail_fetch(42, tokens.0, "cover42.png".into()));
        assert_eq!(
            cell.represented_image_view.image_key.as_deref(),
            Some("cover42.png")
        );

        let initial_reloads = cell.tracks_table_view.as_ref().unwrap().reload_count;
        assert!(!cell.complete_tracks_load(tokens.1 + 1));
        assert!(cell.complete_tracks_load(tokens.1));
        assert_eq!(
            cell.tracks_table_view.as_ref().unwrap().reload_count,
            initial_reloads + 1
        );
        // 4 * (40 + 2) = 168.0
        assert_eq!(
            cell.tracks_scroll_view.as_ref().unwrap().height_constraint,
            168.0
        );
    }

    #[test]
    fn test_actions_album_updates_and_selection_clearing() {
        let mut cell = VlcLibraryAlbumTableCellView::new(10);
        cell.awake_from_nib();

        let album = sample_album(55, 3);
        cell.set_represented_item(Some(LibraryRepresentedItem::from_album(
            album.clone(),
            MediaLibraryParentGroupType::Artist,
        )))
        .unwrap();

        assert_eq!(
            cell.primary_detail_action(),
            Some(CellActionOutcome::PresentLibraryItem { library_id: 101 })
        );
        assert_eq!(
            cell.secondary_detail_action(),
            Some(CellActionOutcome::PresentLibraryItem { library_id: 202 })
        );
        assert!(matches!(cell.play_instantly(), Some(CellActionOutcome::Play(_))));
        assert!(matches!(
            cell.add_to_play_queue(),
            Some(CellActionOutcome::Queue(_))
        ));

        // Double click row 1 plays track 2 with Album parent group
        cell.tracks_table_view.as_mut().unwrap().clicked_row = Some(1);
        match cell.tracks_table_view_double_click_action() {
            Some(CellActionOutcome::Play(item)) => {
                assert_eq!(item.library_id(), 1001);
                assert_eq!(item.parent_type, MediaLibraryParentGroupType::Album);
            }
            other => panic!("unexpected double-click outcome: {other:?}"),
        }

        // Unrelated album update is ignored; matching album update refreshes fields
        let other_album = sample_album(999, 1);
        assert!(!cell.handle_album_updated(&other_album).unwrap());

        let mut updated_album = album;
        updated_album.display_string = "Kind of Blue (Deluxe)".to_string();
        assert!(cell.handle_album_updated(&updated_album).unwrap());
        assert_eq!(
            cell.album_name_text_field.string_value,
            "Kind of Blue (Deluxe)"
        );

        // Selection changing on another album tracks table clears our selection
        cell.tracks_table_view.as_mut().unwrap().selected_rows = vec![0, 2];
        assert!(!cell
            .handle_table_view_selection_is_changing(
                10,
                VLC_LIBRARY_ALBUM_TABLE_CELL_TABLE_VIEW_IDENTIFIER
            )
            .unwrap());
        assert_eq!(cell.tracks_table_view.as_ref().unwrap().selected_rows, vec![0, 2]);

        assert!(cell
            .handle_table_view_selection_is_changing(
                11,
                VLC_LIBRARY_ALBUM_TABLE_CELL_TABLE_VIEW_IDENTIFIER
            )
            .unwrap());
        assert!(cell
            .tracks_table_view
            .as_ref()
            .unwrap()
            .selected_rows
            .is_empty());
    }
}
