//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/audio-library/VLCLibraryAlbumTableCellView.h`
//!
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Upstream author: Felix Paul Kühne <fkuehne # videolan -dot- org>
//!
//! Licensed under the GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`; upstream VLC macOS interface module, alongside
//! `LGPL-2.1-or-later` / `GPL-2.0-or-later` project provenance).
//!
//! Declares the `VLCLibraryAlbumTableCellView` cell interface used in the
//! macOS audio library album table view, including cell/column identifiers,
//! height computation (`defaultHeight` / `heightForAlbum:` / `height`),
//! Interface Builder outlets, `VLCLibraryTableCellViewProtocol` conformance,
//! and playback/detail `IBAction` entry points.

use std::fmt;

use crate::prelude::*;

/// Upstream VLC source path for this header.
pub const UPSTREAM_HEADER_PATH: &str =
    "modules/gui/macosx/library/audio-library/VLCLibraryAlbumTableCellView.h";

/// Objective-C `#import` dependency declared by this header.
pub const PROTOCOL_HEADER_PATH: &str = "library/VLCLibraryTableCellViewProtocol.h";

/// Objective-C class name declared by this `@interface`.
pub const CLASS_NAME: &str = "VLCLibraryAlbumTableCellView";

/// Objective-C superclass name (`NSTableCellView`).
pub const SUPERCLASS_NAME: &str = "NSTableCellView";

/// Extern identifier (`extern NSString * const VLCAudioLibraryCellIdentifier`).
pub const VLC_AUDIO_LIBRARY_CELL_IDENTIFIER: &str = "VLCAudioLibraryCellIdentifier";

/// Extern column identifier (`extern NSString * const VLCLibraryAlbumTableCellTableViewColumnIdentifier`).
pub const VLC_LIBRARY_ALBUM_TABLE_CELL_TABLE_VIEW_COLUMN_IDENTIFIER: &str =
    "VLCLibraryAlbumTableCellTableViewColumnIdentifier";

/// Default row height in points (`VLCLibraryAlbumTableCellViewDefaultHeight = 168.0`).
pub const VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT: f64 = 168.0;

/// Standard VLC macOS layout spacing constants (`VLCUIUnits`) used in cell height calculation.
pub const LARGE_SPACING: f64 = 16.0;
pub const MEDIUM_SPACING: f64 = 8.0;
pub const SMALL_SPACING: f64 = 4.0;
pub const DEFAULT_TRACK_ROW_HEIGHT: f64 = 32.0;
pub const DEFAULT_TRACK_INTERCELL_SPACING: f64 = 2.0;

/// 2D point/size geometry mirroring Cocoa `CGSize` / `NSRect` dimensions.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ViewSize {
    pub width: f64,
    pub height: f64,
}

impl ViewSize {
    /// Creates a new `ViewSize` with the given `width` and `height`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Pure-Rust representation of a Cocoa `NSTextField` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsTextField {
    pub string_value: String,
    pub placeholder_string: String,
    pub frame_size: ViewSize,
    pub hidden: bool,
    pub font_name: String,
}

impl NsTextField {
    /// Creates a text field with the specified height and default empty text.
    pub fn with_height(height: f64) -> Self {
        Self {
            frame_size: ViewSize::new(0.0, height),
            ..Self::default()
        }
    }
}

/// Pure-Rust representation of a Cocoa `NSButton` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsButton {
    pub title: String,
    pub tool_tip: String,
    pub accessibility_label: String,
    pub action_selector: String,
    pub frame_size: ViewSize,
    pub hidden: bool,
    pub enabled: bool,
}

impl NsButton {
    /// Creates an enabled button with the specified height.
    pub fn with_height(height: f64) -> Self {
        Self {
            frame_size: ViewSize::new(0.0, height),
            enabled: true,
            ..Self::default()
        }
    }
}

/// Pure-Rust representation of `@class VLCImageView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcImageView {
    pub image_mrl: Option<String>,
    pub frame_size: ViewSize,
    pub content_gravity: String,
}

impl VlcImageView {
    /// Creates an image view with square dimensions.
    pub fn square(side: f64) -> Self {
        Self {
            image_mrl: None,
            frame_size: ViewSize::new(side, side),
            content_gravity: String::from("resizeAspectFill"),
        }
    }
}

/// Pure-Rust representation of `@class VLCTrackingView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcTrackingView {
    pub views_to_hide: Vec<String>,
    pub mouse_inside: bool,
}

/// Pure-Rust representation of `@class VLCMediaLibraryAlbum`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMediaLibraryAlbum {
    pub album_id: i64,
    pub title: String,
    pub artist_name: String,
    pub artist_id: i64,
    pub genre_name: String,
    pub genre_id: i64,
    pub summary: String,
    pub release_year: u32,
    pub number_of_tracks: usize,
    pub duration: VlcTick,
    pub artwork_mrl: Option<String>,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryAlbum {
    /// Creates a new album descriptor with the given ID, title, and track count.
    pub fn new(album_id: i64, title: impl Into<String>, number_of_tracks: usize) -> Self {
        Self {
            album_id,
            title: title.into(),
            number_of_tracks,
            duration: VLC_TICK_INVALID,
            ..Self::default()
        }
    }
}

/// Pure-Rust representation of `@class VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryRepresentedItem {
    pub item_id: i64,
    pub display_string: String,
    pub detail_string: String,
    pub duration: VlcTick,
    pub album: Option<VlcMediaLibraryAlbum>,
    pub meta: VlcMeta,
}

impl VlcLibraryRepresentedItem {
    /// Creates a represented item backed by a `VlcMediaLibraryAlbum`.
    pub fn from_album(album: VlcMediaLibraryAlbum) -> Self {
        Self {
            item_id: album.album_id,
            display_string: album.title.clone(),
            detail_string: album.summary.clone(),
            duration: album.duration,
            meta: album.meta.clone(),
            album: Some(album),
        }
    }
}

/// Pure-Rust equivalent of `@protocol VLCLibraryTableCellViewProtocol<NSObject>`.
pub trait VlcLibraryTableCellViewProtocol {
    /// Mirrors `- (void)setRepresentedItem:(VLCLibraryRepresentedItem *)representedItem;`.
    fn set_represented_item(&mut self, represented_item: Option<VlcLibraryRepresentedItem>);
}

/// Action kind dispatched by the cell's four `IBAction` methods.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AlbumCellActionKind {
    PlayInstantly,
    AddToPlayQueue,
    PrimaryDetail,
    SecondaryDetail,
}

impl fmt::Display for AlbumCellActionKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PlayInstantly => write!(f, "playInstantly:"),
            Self::AddToPlayQueue => write!(f, "addToPlayQueue:"),
            Self::PrimaryDetail => write!(f, "primaryDetailAction:"),
            Self::SecondaryDetail => write!(f, "secondaryDetailAction:"),
        }
    }
}

/// Event emitted when an `IBAction` on [`VlcLibraryAlbumTableCellView`] is triggered.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AlbumCellActionEvent {
    pub action: AlbumCellActionKind,
    pub item_id: i64,
    pub target_id: Option<i64>,
    pub sender: Option<String>,
}

/// Pure-Rust interface corresponding to Objective-C
/// `@interface VLCLibraryAlbumTableCellView : NSTableCellView<VLCLibraryTableCellViewProtocol>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryAlbumTableCellView {
    pub identifier: String,
    pub frame_size: ViewSize,
    pub tracking_view: VlcTrackingView,
    pub represented_image_view: VlcImageView,
    pub album_name_text_field: NsTextField,
    pub artist_name_text_button: NsButton,
    pub genre_name_text_button: NsButton,
    pub summary_text_field: NsTextField,
    pub year_text_field: NsTextField,
    pub play_instantly_button: NsButton,
    pub add_to_play_queue_button: NsButton,
    represented_item: Option<VlcLibraryRepresentedItem>,
    tracks_table_attached: bool,
    track_row_height: f64,
    track_intercell_spacing: f64,
    dispatched_actions: Vec<AlbumCellActionEvent>,
}

impl Default for VlcLibraryAlbumTableCellView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryAlbumTableCellView {
    /// Creates a new `VLCLibraryAlbumTableCellView` initialized with default macOS nib metrics.
    pub fn new() -> Self {
        let mut artist_button = NsButton::with_height(19.0);
        artist_button.action_selector = String::from("primaryDetailAction:");

        let mut genre_button = NsButton::with_height(17.0);
        genre_button.action_selector = String::from("secondaryDetailAction:");

        let mut play_button = NsButton::with_height(28.0);
        play_button.tool_tip = String::from("Play");
        play_button.accessibility_label = String::from("Play");
        play_button.action_selector = String::from("playInstantly:");

        let mut queue_button = NsButton::with_height(28.0);
        queue_button.tool_tip = String::from("Append to Play Queue");
        queue_button.accessibility_label = String::from("Append to Play Queue");
        queue_button.action_selector = String::from("addToPlayQueue:");

        Self {
            identifier: String::from(VLC_AUDIO_LIBRARY_CELL_IDENTIFIER),
            frame_size: ViewSize::new(600.0, VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT),
            tracking_view: VlcTrackingView {
                views_to_hide: vec![
                    String::from("playInstantlyButton"),
                    String::from("addToPlayQueueButton"),
                ],
                mouse_inside: false,
            },
            represented_image_view: VlcImageView::square(100.0),
            album_name_text_field: NsTextField::with_height(22.0),
            artist_name_text_button: artist_button,
            genre_name_text_button: genre_button,
            summary_text_field: NsTextField::with_height(16.0),
            year_text_field: NsTextField::with_height(16.0),
            play_instantly_button: play_button,
            add_to_play_queue_button: queue_button,
            represented_item: None,
            tracks_table_attached: true,
            track_row_height: DEFAULT_TRACK_ROW_HEIGHT,
            track_intercell_spacing: DEFAULT_TRACK_INTERCELL_SPACING,
            dispatched_actions: Vec::new(),
        }
    }

    /// Mirrors `+ (CGFloat)defaultHeight;`.
    pub const fn default_height() -> f64 {
        VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT
    }

    /// Mirrors `+ (CGFloat)heightForAlbum:(VLCMediaLibraryAlbum *)album;`.
    pub fn height_for_album(album: Option<&VlcMediaLibraryAlbum>) -> f64 {
        let number_of_tracks = album.map_or(0, |a| a.number_of_tracks);
        let tracks_height =
            (number_of_tracks as f64) * (DEFAULT_TRACK_ROW_HEIGHT + DEFAULT_TRACK_INTERCELL_SPACING);

        // Prototype nib heights matching default view geometry.
        let prototype = Self::new();
        let artwork_and_secondary_labels_height = prototype.artwork_and_secondary_labels_height();
        let title_and_table_view_height = LARGE_SPACING
            + prototype.album_name_text_field.frame_size.height
            + SMALL_SPACING
            + prototype.artist_name_text_button.frame_size.height
            + MEDIUM_SPACING
            + tracks_height
            + LARGE_SPACING;

        title_and_table_view_height
            .max(artwork_and_secondary_labels_height)
            .max(Self::default_height())
    }

    /// Mirrors `@property (readonly) CGFloat height;`.
    /// Returns `-1.0` when `representedItem` is unset (`nil`), matching upstream behavior.
    pub fn height(&self) -> f64 {
        let Some(item) = self.represented_item.as_ref() else {
            return -1.0;
        };

        let artwork_and_secondary_labels_height = self.artwork_and_secondary_labels_height();
        if !self.tracks_table_attached {
            return artwork_and_secondary_labels_height;
        }

        let Some(album) = item.album.as_ref() else {
            return -1.0;
        };

        let expected_table_view_height = (album.number_of_tracks as f64)
            * (self.track_row_height + self.track_intercell_spacing);

        let title_and_table_view_height = LARGE_SPACING
            + self.album_name_text_field.frame_size.height
            + SMALL_SPACING
            + self.artist_name_text_button.frame_size.height
            + MEDIUM_SPACING
            + expected_table_view_height
            + LARGE_SPACING;

        title_and_table_view_height.max(artwork_and_secondary_labels_height)
    }

    /// Returns the currently assigned `representedItem`.
    pub fn represented_item(&self) -> Option<&VlcLibraryRepresentedItem> {
        self.represented_item.as_ref()
    }

    /// Configures whether the embedded tracks table view is attached (`_tracksTableView != nil`).
    pub fn set_tracks_table_attached(&mut self, attached: bool) {
        self.tracks_table_attached = attached;
    }

    /// Returns the history of dispatched `IBAction` events for inspection/testing.
    pub fn dispatched_actions(&self) -> &[AlbumCellActionEvent] {
        &self.dispatched_actions
    }

    /// Mirrors `- (IBAction)playInstantly:(id)sender;`.
    pub fn play_instantly(&mut self, sender: Option<&str>) -> VlcResult<AlbumCellActionEvent> {
        self.dispatch_action(AlbumCellActionKind::PlayInstantly, sender)
    }

    /// Mirrors `- (IBAction)addToPlayQueue:(id)sender;`.
    pub fn add_to_play_queue(&mut self, sender: Option<&str>) -> VlcResult<AlbumCellActionEvent> {
        self.dispatch_action(AlbumCellActionKind::AddToPlayQueue, sender)
    }

    /// Mirrors `- (IBAction)primaryDetailAction:(id)sender;`.
    pub fn primary_detail_action(&mut self, sender: Option<&str>) -> VlcResult<AlbumCellActionEvent> {
        self.dispatch_action(AlbumCellActionKind::PrimaryDetail, sender)
    }

    /// Mirrors `- (IBAction)secondaryDetailAction:(id)sender;`.
    pub fn secondary_detail_action(
        &mut self,
        sender: Option<&str>,
    ) -> VlcResult<AlbumCellActionEvent> {
        self.dispatch_action(AlbumCellActionKind::SecondaryDetail, sender)
    }

    fn artwork_and_secondary_labels_height(&self) -> f64 {
        LARGE_SPACING
            + self.represented_image_view.frame_size.height
            + MEDIUM_SPACING
            + self.summary_text_field.frame_size.height
            + SMALL_SPACING
            + self.year_text_field.frame_size.height
            + LARGE_SPACING
    }

    fn apply_album_outlets(&mut self, album: Option<&VlcMediaLibraryAlbum>) {
        match album {
            Some(album) => {
                self.album_name_text_field.string_value = album.title.clone();
                self.artist_name_text_button.title = album.artist_name.clone();
                self.artist_name_text_button.hidden = album.artist_name.is_empty();
                self.genre_name_text_button.title = album.genre_name.clone();
                self.genre_name_text_button.hidden = album.genre_name.is_empty();
                self.summary_text_field.string_value = album.summary.clone();
                if album.release_year > 0 {
                    self.year_text_field.string_value = album.release_year.to_string();
                    self.year_text_field.hidden = false;
                } else {
                    self.year_text_field.string_value.clear();
                    self.year_text_field.hidden = true;
                }
                self.represented_image_view.image_mrl = album.artwork_mrl.clone();
            }
            None => {
                self.album_name_text_field.string_value.clear();
                self.artist_name_text_button.title.clear();
                self.artist_name_text_button.hidden = true;
                self.genre_name_text_button.title.clear();
                self.genre_name_text_button.hidden = true;
                self.summary_text_field.string_value.clear();
                self.year_text_field.string_value.clear();
                self.year_text_field.hidden = true;
                self.represented_image_view.image_mrl = None;
            }
        }
    }

    fn dispatch_action(
        &mut self,
        action: AlbumCellActionKind,
        sender: Option<&str>,
    ) -> VlcResult<AlbumCellActionEvent> {
        let item = self.represented_item.as_ref().ok_or(VlcError::NoObj)?;
        let target_id = match action {
            AlbumCellActionKind::PlayInstantly | AlbumCellActionKind::AddToPlayQueue => {
                Some(item.item_id)
            }
            AlbumCellActionKind::PrimaryDetail => item.album.as_ref().map(|a| a.artist_id),
            AlbumCellActionKind::SecondaryDetail => item.album.as_ref().map(|a| a.genre_id),
        };
        let event = AlbumCellActionEvent {
            action,
            item_id: item.item_id,
            target_id,
            sender: sender.map(str::to_owned),
        };
        self.dispatched_actions.push(event.clone());
        Ok(event)
    }
}

impl VlcLibraryTableCellViewProtocol for VlcLibraryAlbumTableCellView {
    fn set_represented_item(&mut self, represented_item: Option<VlcLibraryRepresentedItem>) {
        let album_snapshot = represented_item.as_ref().and_then(|item| item.album.clone());
        self.represented_item = represented_item;
        self.apply_album_outlets(album_snapshot.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_and_default_height_match_upstream() {
        assert_eq!(VLC_AUDIO_LIBRARY_CELL_IDENTIFIER, "VLCAudioLibraryCellIdentifier");
        assert_eq!(
            VLC_LIBRARY_ALBUM_TABLE_CELL_TABLE_VIEW_COLUMN_IDENTIFIER,
            "VLCLibraryAlbumTableCellTableViewColumnIdentifier"
        );
        assert_eq!(
            VlcLibraryAlbumTableCellView::default_height(),
            VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT
        );
        assert_eq!(VlcLibraryAlbumTableCellView::default_height(), 168.0);
    }

    #[test]
    fn height_for_album_scales_with_track_count() {
        let small_album = VlcMediaLibraryAlbum::new(1, "EP", 1);
        let large_album = VlcMediaLibraryAlbum::new(2, "Double Album", 12);

        let small_height = VlcLibraryAlbumTableCellView::height_for_album(Some(&small_album));
        let large_height = VlcLibraryAlbumTableCellView::height_for_album(Some(&large_album));
        let nil_height = VlcLibraryAlbumTableCellView::height_for_album(None);

        assert!(small_height >= VlcLibraryAlbumTableCellView::default_height());
        assert!(nil_height >= VlcLibraryAlbumTableCellView::default_height());
        assert!(large_height > small_height);
    }

    #[test]
    fn cell_height_and_outlets_update_via_protocol() {
        let mut cell = VlcLibraryAlbumTableCellView::new();
        assert_eq!(cell.height(), -1.0);

        let mut album = VlcMediaLibraryAlbum::new(42, "Kind of Blue", 5);
        album.artist_name = String::from("Miles Davis");
        album.artist_id = 100;
        album.genre_name = String::from("Jazz");
        album.genre_id = 200;
        album.summary = String::from("5 tracks, 45 min");
        album.release_year = 1959;
        album.duration = vlc_tick_from_sec(2700);
        album.artwork_mrl = Some(String::from("file:///covers/kind_of_blue.jpg"));

        cell.set_represented_item(Some(VlcLibraryRepresentedItem::from_album(album)));
        assert_eq!(cell.album_name_text_field.string_value, "Kind of Blue");
        assert_eq!(cell.artist_name_text_button.title, "Miles Davis");
        assert_eq!(cell.genre_name_text_button.title, "Jazz");
        assert_eq!(cell.year_text_field.string_value, "1959");
        assert!(!cell.year_text_field.hidden);
        assert!(cell.height() > 0.0);

        cell.set_represented_item(None);
        assert_eq!(cell.height(), -1.0);
        assert!(cell.album_name_text_field.string_value.is_empty());
        assert!(cell.year_text_field.hidden);
    }

    #[test]
    fn ibactions_require_represented_item_and_record_targets() {
        let mut cell = VlcLibraryAlbumTableCellView::new();
        assert_eq!(cell.play_instantly(Some("button")), Err(VlcError::NoObj));

        let mut album = VlcMediaLibraryAlbum::new(7, "Time Out", 7);
        album.artist_id = 77;
        album.genre_id = 88;
        cell.set_represented_item(Some(VlcLibraryRepresentedItem::from_album(album)));

        let play_evt = cell.play_instantly(Some("playInstantlyButton")).unwrap();
        let queue_evt = cell.add_to_play_queue(Some("addToPlayQueueButton")).unwrap();
        let primary_evt = cell.primary_detail_action(Some("artistButton")).unwrap();
        let secondary_evt = cell.secondary_detail_action(Some("genreButton")).unwrap();

        assert_eq!(play_evt.target_id, Some(7));
        assert_eq!(queue_evt.target_id, Some(7));
        assert_eq!(primary_evt.target_id, Some(77));
        assert_eq!(secondary_evt.target_id, Some(88));
        assert_eq!(cell.dispatched_actions().len(), 4);
    }
}
