//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryCollectionViewMediaItemListSupplementaryDetailView.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2021-2022 VLC authors and VideoLAN
//! Upstream authors: Samuel Bassaly, Claudio Cambra
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later) / LGPL-2.1-or-later compatibility for the `vlc-rust` port.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Reuse identifier for `VLCLibraryCollectionViewMediaItemListSupplementaryDetailView`.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewIdentifier";

/// Supplementary element kind for `VLCLibraryCollectionViewMediaItemListSupplementaryDetailView`.
/// Matches upstream `VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewKind`.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewIdentifier";

/// Notification name emitted when a media library album is updated.
pub const VLC_LIBRARY_MODEL_ALBUM_UPDATED: &str = "VLCLibraryModelAlbumUpdated";
/// Notification name emitted when a media library artist is updated.
pub const VLC_LIBRARY_MODEL_ARTIST_UPDATED: &str = "VLCLibraryModelArtistUpdated";
/// Notification name emitted when a media library genre is updated.
pub const VLC_LIBRARY_MODEL_GENRE_UPDATED: &str = "VLCLibraryModelGenreUpdated";
/// Notification name emitted when a media library playlist is updated.
pub const VLC_LIBRARY_MODEL_PLAYLIST_UPDATED: &str = "VLCLibraryModelPlaylistUpdated";

/// Standard row height (`VLCLibraryInternalMediaItemRowHeight`) for the internal tracks table.
pub const VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT: f64 = 40.0;

/// Semantic macOS font tokens used by the supplementary detail view.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryFont {
    #[default]
    Default,
    LibrarySubsectionHeaderFont,
    LibrarySubsectionSubheaderFont,
}

/// Semantic macOS color tokens used by the supplementary detail view.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryColor {
    #[default]
    Default,
    VlcAccentColor,
    SecondaryLabelColor,
    TertiaryLabelColor,
}

/// Media library item class category used to mirror `isKindOfClass:` checks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MediaLibraryItemKind {
    #[default]
    Unknown,
    Album,
    Artist,
    Genre,
    Playlist,
    MediaItem,
}

/// Parent group context preserved across item updates (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MediaLibraryParentType {
    #[default]
    Unknown,
    AudioLibrary,
    VideoLibrary,
    Album,
    Artist,
    Genre,
    Playlist,
}

/// Lightweight track entry displayed in the internal media-item table view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaLibraryTrack {
    pub library_id: i64,
    pub title: String,
    pub duration: VlcTick,
    pub track_number: u32,
    pub meta: VlcMeta,
}

impl MediaLibraryTrack {
    /// Creates a new track entry.
    pub fn new(library_id: i64, title: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            library_id,
            title: title.into(),
            duration,
            track_number: 0,
            meta: VlcMeta::new(),
        }
    }
}

/// Representation of an item conforming to `VLCMediaLibraryItemProtocol`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaLibraryItem {
    pub library_id: i64,
    pub kind: MediaLibraryItemKind,
    pub display_string: String,
    pub primary_detail_string: String,
    pub secondary_detail_string: String,
    pub duration_string: String,
    pub year: i32,
    pub media_items: Vec<MediaLibraryTrack>,
    pub primary_actionable_detail: bool,
    pub secondary_actionable_detail: bool,
    pub primary_actionable_detail_item_id: Option<i64>,
    pub primary_actionable_detail_kind: Option<MediaLibraryItemKind>,
    pub secondary_actionable_detail_item_id: Option<i64>,
    pub secondary_actionable_detail_kind: Option<MediaLibraryItemKind>,
    pub artwork_key: Option<String>,
}

impl Default for MediaLibraryItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            kind: MediaLibraryItemKind::Unknown,
            display_string: String::new(),
            primary_detail_string: String::new(),
            secondary_detail_string: String::new(),
            duration_string: String::new(),
            year: 0,
            media_items: Vec::new(),
            primary_actionable_detail: false,
            secondary_actionable_detail: false,
            primary_actionable_detail_item_id: None,
            primary_actionable_detail_kind: None,
            secondary_actionable_detail_item_id: None,
            secondary_actionable_detail_kind: None,
            artwork_key: None,
        }
    }
}

impl MediaLibraryItem {
    /// Checks class-family compatibility mirroring `[self.representedItem.item.class isKindOfClass:item.class]`.
    pub fn is_same_kind_as(&self, other: &Self) -> bool {
        self.kind == other.kind && self.kind != MediaLibraryItemKind::Unknown
    }

    /// Formats the `"year · duration"` summary string following `updateRepresentation`.
    pub fn format_year_and_duration(&self) -> String {
        let mut components: Vec<String> = Vec::with_capacity(2);
        if self.kind == MediaLibraryItemKind::Album && self.year != 0 {
            components.push(self.year.to_string());
        }
        if self.media_items.len() > 1 {
            components.push(self.duration_string.clone());
        }
        components.join(" \u{00b7} ")
    }
}

/// Wrapper equivalent to `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryRepresentedItem {
    pub item: MediaLibraryItem,
    pub parent_type: MediaLibraryParentType,
}

impl LibraryRepresentedItem {
    /// Initializes a represented item with its parent group type.
    pub fn new(item: MediaLibraryItem, parent_type: MediaLibraryParentType) -> Self {
        Self { item, parent_type }
    }
}

/// Notification payload equivalent to `NSNotification` for library model updates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryItemNotification {
    pub name: String,
    pub object: Option<MediaLibraryItem>,
}

impl LibraryItemNotification {
    /// Creates a new model-update notification.
    pub fn new(name: impl Into<String>, object: Option<MediaLibraryItem>) -> Self {
        Self {
            name: name.into(),
            object,
        }
    }
}

/// State of an `NSTextField` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextFieldState {
    pub string_value: String,
    pub font: VlcLibraryFont,
}

/// State of an `NSButton` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ButtonState {
    pub title: String,
    pub font: VlcLibraryFont,
    pub action: Option<String>,
    pub enabled: bool,
    pub content_tint_color: Option<VlcLibraryColor>,
    pub bezel_color: Option<VlcLibraryColor>,
}

/// State of a `VLCImageView` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImageViewState {
    pub image_key: Option<String>,
    pub image_byte_len: usize,
}

/// Internal data source equivalent to `VLCLibraryItemInternalMediaItemsDataSource`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryItemInternalMediaItemsDataSource {
    pub represented_item_id: Option<i64>,
    pub tracks: Vec<MediaLibraryTrack>,
}

impl LibraryItemInternalMediaItemsDataSource {
    /// Updates the data source with the tracks from `item`.
    pub fn set_represented_item(&mut self, item: &MediaLibraryItem) {
        self.represented_item_id = Some(item.library_id);
        self.tracks = item.media_items.clone();
    }
}

/// Table view delegate equivalent to `VLCLibraryAlbumTracksTableViewDelegate`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryAlbumTracksTableViewDelegate {
    pub configured: bool,
}

/// State of the `NSTableView` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TableViewState {
    pub has_data_source: bool,
    pub has_delegate: bool,
    pub row_height: f64,
    pub reload_count: usize,
}

/// Playback actions emitted by `playAction:` and `enqueueAction:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibraryPlaybackAction {
    Play {
        library_id: i64,
        parent_type: MediaLibraryParentType,
    },
    Enqueue {
        library_id: i64,
        parent_type: MediaLibraryParentType,
    },
}

/// Navigation target emitted by `primaryDetailAction:` and `secondaryDetailAction:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct LibraryWindowPresentation {
    pub library_id: i64,
    pub kind: MediaLibraryItemKind,
}

/// Pure-Rust model of `VLCLibraryCollectionViewMediaItemListSupplementaryDetailView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryCollectionViewMediaItemListSupplementaryDetailView {
    pub title_text_field: TextFieldState,
    pub primary_detail_text_button: ButtonState,
    pub secondary_detail_text_button: ButtonState,
    pub year_and_duration_text_field: TextFieldState,
    pub artwork_image_view: ImageViewState,
    pub table_view: TableViewState,
    pub play_button: ButtonState,
    pub enqueue_button: ButtonState,
    pub represented_item: Option<LibraryRepresentedItem>,
    pub tracks_data_source: LibraryItemInternalMediaItemsDataSource,
    pub tracks_table_view_delegate: LibraryAlbumTracksTableViewDelegate,
    pub registered_notifications: Vec<&'static str>,
    pub play_enqueue_configured: bool,
    pub playback_actions: Vec<LibraryPlaybackAction>,
    pub presented_items: Vec<LibraryWindowPresentation>,
}

impl Default for VLCLibraryCollectionViewMediaItemListSupplementaryDetailView {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryCollectionViewMediaItemListSupplementaryDetailView {
    /// Constructs a new unawakened supplementary detail view.
    pub fn new() -> Self {
        Self {
            title_text_field: TextFieldState::default(),
            primary_detail_text_button: ButtonState::default(),
            secondary_detail_text_button: ButtonState::default(),
            year_and_duration_text_field: TextFieldState::default(),
            artwork_image_view: ImageViewState::default(),
            table_view: TableViewState::default(),
            play_button: ButtonState::default(),
            enqueue_button: ButtonState::default(),
            represented_item: None,
            tracks_data_source: LibraryItemInternalMediaItemsDataSource::default(),
            tracks_table_view_delegate: LibraryAlbumTracksTableViewDelegate::default(),
            registered_notifications: Vec::new(),
            play_enqueue_configured: false,
            playback_actions: Vec::new(),
            presented_items: Vec::new(),
        }
    }

    /// Mirrors `- (void)awakeFromNib`.
    pub fn awake_from_nib(&mut self) {
        self.tracks_data_source = LibraryItemInternalMediaItemsDataSource::default();
        self.tracks_table_view_delegate = LibraryAlbumTracksTableViewDelegate { configured: true };

        self.table_view.has_data_source = true;
        self.table_view.has_delegate = true;
        self.table_view.row_height = VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT;

        self.title_text_field.font = VlcLibraryFont::LibrarySubsectionHeaderFont;
        self.primary_detail_text_button.font = VlcLibraryFont::LibrarySubsectionSubheaderFont;
        self.secondary_detail_text_button.font = VlcLibraryFont::LibrarySubsectionSubheaderFont;

        self.primary_detail_text_button.action = Some("primaryDetailAction:".to_string());
        self.secondary_detail_text_button.action = Some("secondaryDetailAction:".to_string());

        self.primary_detail_text_button.content_tint_color = Some(VlcLibraryColor::VlcAccentColor);
        self.secondary_detail_text_button.content_tint_color =
            Some(VlcLibraryColor::SecondaryLabelColor);

        self.play_button.bezel_color = Some(VlcLibraryColor::VlcAccentColor);
        self.play_enqueue_configured = true;

        self.registered_notifications = vec![
            VLC_LIBRARY_MODEL_ALBUM_UPDATED,
            VLC_LIBRARY_MODEL_ARTIST_UPDATED,
            VLC_LIBRARY_MODEL_GENRE_UPDATED,
            VLC_LIBRARY_MODEL_PLAYLIST_UPDATED,
        ];
    }

    /// Sets `represented_item` and refreshes view state when present.
    pub fn set_represented_item(
        &mut self,
        represented_item: Option<LibraryRepresentedItem>,
    ) -> VlcResult<()> {
        self.represented_item = represented_item;
        if self.represented_item.is_some() {
            self.update_representation()?;
        }
        Ok(())
    }

    /// Mirrors `- (void)handleItemUpdated:(NSNotification *)notification`.
    ///
    /// Returns `Ok(true)` if the notification matched the currently represented item
    /// and triggered an update, or `Ok(false)` if ignored.
    pub fn handle_item_updated(
        &mut self,
        notification: &LibraryItemNotification,
    ) -> VlcResult<bool> {
        let Some(current) = &self.represented_item else {
            return Ok(false);
        };
        let Some(incoming) = &notification.object else {
            return Ok(false);
        };
        if !current.item.is_same_kind_as(incoming)
            || current.item.library_id != incoming.library_id
        {
            return Ok(false);
        }

        let updated = LibraryRepresentedItem::new(incoming.clone(), current.parent_type);
        self.set_represented_item(Some(updated))?;
        Ok(true)
    }

    /// Mirrors `- (void)updateRepresentation`.
    pub fn update_representation(&mut self) -> VlcResult<()> {
        let item = self
            .represented_item
            .as_ref()
            .map(|r| r.item.clone())
            .ok_or(VlcError::NoObj)?;

        self.title_text_field.string_value = item.display_string.clone();
        self.primary_detail_text_button.title = item.primary_detail_string.clone();
        self.secondary_detail_text_button.title = item.secondary_detail_string.clone();

        self.year_and_duration_text_field.string_value = item.format_year_and_duration();

        let primary_actionable = item.primary_actionable_detail;
        let secondary_actionable = item.secondary_actionable_detail;

        self.primary_detail_text_button.enabled = primary_actionable;
        self.secondary_detail_text_button.enabled = secondary_actionable;

        self.primary_detail_text_button.content_tint_color = Some(if primary_actionable {
            VlcLibraryColor::VlcAccentColor
        } else {
            VlcLibraryColor::SecondaryLabelColor
        });
        self.secondary_detail_text_button.content_tint_color = Some(if secondary_actionable {
            VlcLibraryColor::SecondaryLabelColor
        } else {
            VlcLibraryColor::TertiaryLabelColor
        });

        self.tracks_data_source.set_represented_item(&item);
        self.table_view.reload_count = self.table_view.reload_count.saturating_add(1);

        Ok(())
    }

    /// Completes an asynchronous thumbnail lookup if the view still represents the same item.
    ///
    /// Mirrors the `weakSelf` / `weakSelf.representedItem.item != item` guard in `updateRepresentation`.
    pub fn apply_thumbnail_completion(
        &mut self,
        item_id: i64,
        item_kind: MediaLibraryItemKind,
        thumbnail_key: impl Into<String>,
        image_byte_len: usize,
    ) -> bool {
        let Some(current) = &self.represented_item else {
            return false;
        };
        if current.item.library_id != item_id || current.item.kind != item_kind {
            return false;
        }
        self.artwork_image_view = ImageViewState {
            image_key: Some(thumbnail_key.into()),
            image_byte_len,
        };
        true
    }

    /// Mirrors `- (IBAction)playAction:(id)sender`.
    pub fn play_action(&mut self) -> VlcResult<()> {
        let represented = self.represented_item.as_ref().ok_or(VlcError::NoObj)?;
        self.playback_actions.push(LibraryPlaybackAction::Play {
            library_id: represented.item.library_id,
            parent_type: represented.parent_type,
        });
        Ok(())
    }

    /// Mirrors `- (IBAction)enqueueAction:(id)sender`.
    pub fn enqueue_action(&mut self) -> VlcResult<()> {
        let represented = self.represented_item.as_ref().ok_or(VlcError::NoObj)?;
        self.playback_actions.push(LibraryPlaybackAction::Enqueue {
            library_id: represented.item.library_id,
            parent_type: represented.parent_type,
        });
        Ok(())
    }

    /// Mirrors `- (IBAction)primaryDetailAction:(id)sender`.
    pub fn primary_detail_action(&mut self) -> Option<LibraryWindowPresentation> {
        let item = &self.represented_item.as_ref()?.item;
        if !item.primary_actionable_detail {
            return None;
        }
        let target_id = item.primary_actionable_detail_item_id?;
        let target_kind = item
            .primary_actionable_detail_kind
            .unwrap_or(MediaLibraryItemKind::Unknown);
        let presentation = LibraryWindowPresentation {
            library_id: target_id,
            kind: target_kind,
        };
        self.presented_items.push(presentation);
        Some(presentation)
    }

    /// Mirrors `- (IBAction)secondaryDetailAction:(id)sender`.
    pub fn secondary_detail_action(&mut self) -> Option<LibraryWindowPresentation> {
        let item = &self.represented_item.as_ref()?.item;
        if !item.secondary_actionable_detail {
            return None;
        }
        let target_id = item.secondary_actionable_detail_item_id?;
        let target_kind = item
            .secondary_actionable_detail_kind
            .unwrap_or(MediaLibraryItemKind::Unknown);
        let presentation = LibraryWindowPresentation {
            library_id: target_id,
            kind: target_kind,
        };
        self.presented_items.push(presentation);
        Some(presentation)
    }
}

impl fmt::Display for VLCLibraryCollectionViewMediaItemListSupplementaryDetailView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCLibraryCollectionViewMediaItemListSupplementaryDetailView(id={:?}, title={:?})",
            self.represented_item.as_ref().map(|r| r.item.library_id),
            self.title_text_field.string_value
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_album(year: i32, track_count: usize) -> MediaLibraryItem {
        let tracks = (1..=track_count)
            .map(|idx| {
                MediaLibraryTrack::new(
                    100 + idx as i64,
                    format!("Track {idx}"),
                    vlc_tick_from_sec(180),
                )
            })
            .collect();
        MediaLibraryItem {
            library_id: 42,
            kind: MediaLibraryItemKind::Album,
            display_string: "Kind of Blue".to_string(),
            primary_detail_string: "Miles Davis".to_string(),
            secondary_detail_string: "Jazz".to_string(),
            duration_string: "45:44".to_string(),
            year,
            media_items: tracks,
            primary_actionable_detail: true,
            secondary_actionable_detail: false,
            primary_actionable_detail_item_id: Some(7),
            primary_actionable_detail_kind: Some(MediaLibraryItemKind::Artist),
            secondary_actionable_detail_item_id: Some(9),
            secondary_actionable_detail_kind: Some(MediaLibraryItemKind::Genre),
            artwork_key: Some("album_42".to_string()),
        }
    }

    #[test]
    fn awake_from_nib_wires_outlets_and_notifications() {
        let mut view = VLCLibraryCollectionViewMediaItemListSupplementaryDetailView::new();
        view.awake_from_nib();

        assert_eq!(
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER,
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );
        assert!(view.table_view.has_data_source);
        assert!(view.table_view.has_delegate);
        assert_eq!(
            view.table_view.row_height,
            VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT
        );
        assert_eq!(
            view.title_text_field.font,
            VlcLibraryFont::LibrarySubsectionHeaderFont
        );
        assert_eq!(
            view.primary_detail_text_button.action.as_deref(),
            Some("primaryDetailAction:")
        );
        assert_eq!(
            view.secondary_detail_text_button.action.as_deref(),
            Some("secondaryDetailAction:")
        );
        assert_eq!(
            view.play_button.bezel_color,
            Some(VlcLibraryColor::VlcAccentColor)
        );
        assert!(view.play_enqueue_configured);
        assert_eq!(
            view.registered_notifications,
            vec![
                VLC_LIBRARY_MODEL_ALBUM_UPDATED,
                VLC_LIBRARY_MODEL_ARTIST_UPDATED,
                VLC_LIBRARY_MODEL_GENRE_UPDATED,
                VLC_LIBRARY_MODEL_PLAYLIST_UPDATED,
            ]
        );
    }

    #[test]
    fn update_representation_formats_year_duration_and_tints() {
        let mut view = VLCLibraryCollectionViewMediaItemListSupplementaryDetailView::new();
        view.awake_from_nib();

        assert_eq!(view.update_representation(), Err(VlcError::NoObj));

        let album = sample_album(1959, 5);
        view.set_represented_item(Some(LibraryRepresentedItem::new(
            album,
            MediaLibraryParentType::AudioLibrary,
        )))
        .expect("representation update should succeed");

        assert_eq!(view.title_text_field.string_value, "Kind of Blue");
        assert_eq!(view.primary_detail_text_button.title, "Miles Davis");
        assert_eq!(view.secondary_detail_text_button.title, "Jazz");
        assert_eq!(
            view.year_and_duration_text_field.string_value,
            "1959 \u{00b7} 45:44"
        );
        assert!(view.primary_detail_text_button.enabled);
        assert!(!view.secondary_detail_text_button.enabled);
        assert_eq!(
            view.primary_detail_text_button.content_tint_color,
            Some(VlcLibraryColor::VlcAccentColor)
        );
        assert_eq!(
            view.secondary_detail_text_button.content_tint_color,
            Some(VlcLibraryColor::TertiaryLabelColor)
        );
        assert_eq!(view.tracks_data_source.tracks.len(), 5);
        assert_eq!(view.table_view.reload_count, 1);

        // Single-track album with year == 0 produces empty summary.
        let sparse_album = sample_album(0, 1);
        assert_eq!(sparse_album.format_year_and_duration(), "");
    }

    #[test]
    fn handle_item_updated_and_stale_thumbnail_guard() {
        let mut view = VLCLibraryCollectionViewMediaItemListSupplementaryDetailView::new();
        view.awake_from_nib();

        let album = sample_album(1959, 3);
        view.set_represented_item(Some(LibraryRepresentedItem::new(
            album,
            MediaLibraryParentType::Artist,
        )))
        .unwrap();

        // Wrong kind with same ID must be ignored.
        let mut wrong_kind = sample_album(1960, 3);
        wrong_kind.kind = MediaLibraryItemKind::Artist;
        let ignored = view
            .handle_item_updated(&LibraryItemNotification::new(
                VLC_LIBRARY_MODEL_ARTIST_UPDATED,
                Some(wrong_kind),
            ))
            .unwrap();
        assert!(!ignored);
        assert_eq!(view.year_and_duration_text_field.string_value, "1959 \u{00b7} 45:44");

        // Matching kind & ID updates representation while preserving parent_type.
        let mut updated_album = sample_album(1961, 4);
        updated_album.display_string = "Kind of Blue (Remastered)".to_string();
        let applied = view
            .handle_item_updated(&LibraryItemNotification::new(
                VLC_LIBRARY_MODEL_ALBUM_UPDATED,
                Some(updated_album),
            ))
            .unwrap();
        assert!(applied);
        assert_eq!(
            view.title_text_field.string_value,
            "Kind of Blue (Remastered)"
        );
        assert_eq!(
            view.represented_item.as_ref().unwrap().parent_type,
            MediaLibraryParentType::Artist
        );

        // Stale thumbnail callback for another item must be ignored.
        assert!(!view.apply_thumbnail_completion(999, MediaLibraryItemKind::Album, "stale", 1024));
        assert_eq!(view.artwork_image_view.image_key, None);
        assert!(view.apply_thumbnail_completion(42, MediaLibraryItemKind::Album, "album_42", 2048));
        assert_eq!(
            view.artwork_image_view.image_key.as_deref(),
            Some("album_42")
        );
    }

    #[test]
    fn playback_and_detail_actions_respect_actionable_flags() {
        let mut view = VLCLibraryCollectionViewMediaItemListSupplementaryDetailView::new();
        view.set_represented_item(Some(LibraryRepresentedItem::new(
            sample_album(1959, 2),
            MediaLibraryParentType::AudioLibrary,
        )))
        .unwrap();

        view.play_action().unwrap();
        view.enqueue_action().unwrap();
        assert_eq!(
            view.playback_actions,
            vec![
                LibraryPlaybackAction::Play {
                    library_id: 42,
                    parent_type: MediaLibraryParentType::AudioLibrary,
                },
                LibraryPlaybackAction::Enqueue {
                    library_id: 42,
                    parent_type: MediaLibraryParentType::AudioLibrary,
                },
            ]
        );

        let primary = view.primary_detail_action();
        assert_eq!(
            primary,
            Some(LibraryWindowPresentation {
                library_id: 7,
                kind: MediaLibraryItemKind::Artist,
            })
        );
        // secondary_actionable_detail is false on sample_album
        assert_eq!(view.secondary_detail_action(), None);
        assert_eq!(view.presented_items.len(), 1);
    }
}
