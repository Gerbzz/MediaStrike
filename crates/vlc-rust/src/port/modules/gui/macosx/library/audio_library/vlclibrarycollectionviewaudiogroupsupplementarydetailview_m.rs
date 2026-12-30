//! Pure-Rust port of `videolan/vlc` upstream file:
//! `modules/gui/macosx/library/audio-library/VLCLibraryCollectionViewAudioGroupSupplementaryDetailView.m`
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/library/audio-library/VLCLibraryCollectionViewAudioGroupSupplementaryDetailView.m`
//! - Original author: Claudio Cambra <claudio.cambra@gmail.com>
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later compatibility for `vlc-rust`
//!
//! Implements `VLCLibraryCollectionViewAudioGroupSupplementaryDetailView`, the macOS
//! library collection view supplementary detail panel for audio groups (artists,
//! albums, and genres), wiring its albums table data source and delegate, subsection
//! header font, `NSNotificationCenter` update observers, and representation refresh.

use std::fmt;

use crate::prelude::*;

/// Collection view supplementary view reuse identifier
/// (`VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier`).
pub const VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier";

/// Collection view supplementary element kind
/// (`VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewKind`).
pub const VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier";

/// Notification name emitted when a media library album is updated (`VLCLibraryModelAlbumUpdated`).
pub const VLC_LIBRARY_MODEL_ALBUM_UPDATED: &str = "VLCLibraryModelAlbumUpdated";

/// Notification name emitted when a media library artist is updated (`VLCLibraryModelArtistUpdated`).
pub const VLC_LIBRARY_MODEL_ARTIST_UPDATED: &str = "VLCLibraryModelArtistUpdated";

/// Notification name emitted when a media library genre is updated (`VLCLibraryModelGenreUpdated`).
pub const VLC_LIBRARY_MODEL_GENRE_UPDATED: &str = "VLCLibraryModelGenreUpdated";

/// Selector registered with `NSNotificationCenter` in `awakeFromNib`.
pub const HANDLE_AUDIO_GROUP_UPDATED_SELECTOR: &str = "handleAudioGroupUpdated:";

/// Semantic font tokens matching `NSFont+VLCAdditions`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryFont {
    #[default]
    Default,
    LibrarySubsectionHeaderFont,
}

/// Parent container context preserved across item updates (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MediaLibraryParentGroupType {
    #[default]
    Unknown,
    Album,
    Artist,
    Show,
    Genre,
    Group,
    Folder,
    Playlist,
    AudioLibrary,
    RecentAudios,
    RecentVideos,
    VideoLibrary,
    RecentlyAddedVideos,
    RecentlyAddedAudios,
    FavoriteAudios,
    MostPlayedAudios,
    AllFavorites,
}

/// Concrete media library audio-group kind conforming to `VLCMediaLibraryAudioGroupProtocol`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioGroupKind {
    #[default]
    Artist,
    Album,
    Genre,
    AllAudioGroups,
}

/// Rust counterpart of Objective-C `@protocol VLCMediaLibraryAudioGroupProtocol`.
pub trait VlcMediaLibraryAudioGroupProtocol {
    /// Returns the media library item identifier (`libraryID`).
    fn library_id(&self) -> i64;

    /// Returns the formatted title shown in the detail header (`displayString`).
    fn display_string(&self) -> &str;

    /// Returns the total track count (`numberOfTracks`).
    fn number_of_tracks(&self) -> u32;

    /// Returns the matching parent group type (`matchingParentType`).
    fn matching_parent_type(&self) -> MediaLibraryParentGroupType;
}

/// Pure-Rust representation of a media library audio group (`VLCMediaLibraryArtist`,
/// `VLCMediaLibraryAlbum`, `VLCMediaLibraryGenre`, or `VLCAbstractMediaLibraryAudioGroup`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaLibraryAudioGroup {
    pub library_id: i64,
    pub kind: AudioGroupKind,
    pub display_string: String,
    pub number_of_tracks: u32,
    pub album_titles: Vec<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl Default for MediaLibraryAudioGroup {
    fn default() -> Self {
        Self {
            library_id: 0,
            kind: AudioGroupKind::Artist,
            display_string: String::new(),
            number_of_tracks: 0,
            album_titles: Vec::new(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

impl MediaLibraryAudioGroup {
    /// Creates a new audio group with the given library ID, kind, and display string.
    pub fn new(
        library_id: i64,
        kind: AudioGroupKind,
        display_string: impl Into<String>,
    ) -> Self {
        Self {
            library_id,
            kind,
            display_string: display_string.into(),
            number_of_tracks: 0,
            album_titles: Vec::new(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Returns total duration in whole seconds, or `0` if invalid/unset.
    pub fn duration_seconds(&self) -> i64 {
        if self.duration <= VLC_TICK_INVALID {
            0
        } else {
            sec_from_vlc_tick(self.duration).max(0)
        }
    }
}

impl VlcMediaLibraryAudioGroupProtocol for MediaLibraryAudioGroup {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn number_of_tracks(&self) -> u32 {
        self.number_of_tracks
    }

    fn matching_parent_type(&self) -> MediaLibraryParentGroupType {
        match self.kind {
            AudioGroupKind::Artist => MediaLibraryParentGroupType::Artist,
            AudioGroupKind::Album => MediaLibraryParentGroupType::Album,
            AudioGroupKind::Genre => MediaLibraryParentGroupType::Genre,
            AudioGroupKind::AllAudioGroups => MediaLibraryParentGroupType::AudioLibrary,
        }
    }
}

/// Pure-Rust representation of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryRepresentedItem {
    pub item: Option<MediaLibraryAudioGroup>,
    pub parent_type: MediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    /// Mirrors `[[VLCLibraryRepresentedItem alloc] initWithItem:item parentType:parentType]`.
    pub fn new(item: MediaLibraryAudioGroup, parent_type: MediaLibraryParentGroupType) -> Self {
        Self {
            item: Some(item),
            parent_type,
        }
    }

    /// Constructs a represented item whose inner item may be `None` (for assertion/guard testing).
    pub fn with_optional_item(
        item: Option<MediaLibraryAudioGroup>,
        parent_type: MediaLibraryParentGroupType,
    ) -> Self {
        Self { item, parent_type }
    }

    /// Returns a reference to the represented audio group, if present.
    pub fn item(&self) -> Option<&MediaLibraryAudioGroup> {
        self.item.as_ref()
    }

    /// Returns the parent group type.
    pub fn parent_type(&self) -> MediaLibraryParentGroupType {
        self.parent_type
    }
}

/// State model for `NSTextField` (`_audioGroupNameTextField`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextFieldState {
    pub string_value: String,
    pub font: VlcLibraryFont,
}

/// State model for `NSTableView` (`_audioGroupAlbumsTableView`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableViewState {
    pub identifier: String,
    pub has_data_source: bool,
    pub has_delegate: bool,
}

impl Default for TableViewState {
    fn default() -> Self {
        Self {
            identifier: String::from("audioGroupAlbumsTableView"),
            has_data_source: false,
            has_delegate: false,
        }
    }
}

/// State model for `NSClipView` (`tableClipView`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClipViewState {
    pub draws_background: bool,
}

/// State model for `NSScrollView` (`tableScrollView`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScrollViewState {
    pub has_vertical_scroller: bool,
    pub has_horizontal_scroller: bool,
}

/// Owned state mirror of `VLCLibraryAudioGroupDataSource` wired in `awakeFromNib`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryAudioGroupDataSource {
    pub represented_audio_group: Option<MediaLibraryAudioGroup>,
    pub table_views: Vec<String>,
}

/// Owned state mirror of `VLCLibraryAudioGroupTableViewDelegate` wired in `awakeFromNib`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryAudioGroupTableViewDelegate {
    pub attached: bool,
}

/// Recorded `NSNotificationCenter` observer registration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationObserver {
    pub name: String,
    pub selector: String,
}

/// Notification object payload carried by `NSNotification.object`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationObject {
    /// An object conforming to `VLCMediaLibraryAudioGroupProtocol`.
    AudioGroup(MediaLibraryAudioGroup),
    /// Any other object not conforming to `VLCMediaLibraryAudioGroupProtocol`.
    NonAudioGroup {
        library_id: i64,
        description: String,
    },
}

/// Pure-Rust representation of `NSNotification` delivered to `handleAudioGroupUpdated:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioGroupNotification {
    pub name: String,
    pub object: Option<NotificationObject>,
}

impl AudioGroupNotification {
    /// Creates a notification carrying a conforming audio group object.
    pub fn with_audio_group(
        name: impl Into<String>,
        audio_group: MediaLibraryAudioGroup,
    ) -> Self {
        Self {
            name: name.into(),
            object: Some(NotificationObject::AudioGroup(audio_group)),
        }
    }

    /// Creates a notification with `object: nil`.
    pub fn without_object(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            object: None,
        }
    }

    /// Creates a notification carrying a non-audio-group object.
    pub fn with_non_audio_group(
        name: impl Into<String>,
        library_id: i64,
        description: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            object: Some(NotificationObject::NonAudioGroup {
                library_id,
                description: description.into(),
            }),
        }
    }
}

/// Pure-Rust port of `VLCLibraryCollectionViewAudioGroupSupplementaryDetailView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryCollectionViewAudioGroupSupplementaryDetailView {
    pub audio_group_name_text_field: TextFieldState,
    pub audio_group_albums_table_view: TableViewState,
    pub table_clip_view: ClipViewState,
    pub table_scroll_view: ScrollViewState,
    represented_item: Option<VlcLibraryRepresentedItem>,
    audio_group_albums_data_source: Option<VlcLibraryAudioGroupDataSource>,
    audio_group_albums_table_view_delegate: Option<VlcLibraryAudioGroupTableViewDelegate>,
    observers: Vec<NotificationObserver>,
}

impl VlcLibraryCollectionViewAudioGroupSupplementaryDetailView {
    /// Creates a new un-awoken supplementary detail view instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the collection view reuse identifier.
    pub const fn identifier(&self) -> &'static str {
        VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER
    }

    /// Returns the collection view supplementary element kind.
    pub const fn kind(&self) -> &'static str {
        VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND
    }

    /// Returns the currently represented item, if assigned.
    pub fn represented_item(&self) -> Option<&VlcLibraryRepresentedItem> {
        self.represented_item.as_ref()
    }

    /// Returns the albums table data source, if initialized via `awake_from_nib`.
    pub fn audio_group_albums_data_source(&self) -> Option<&VlcLibraryAudioGroupDataSource> {
        self.audio_group_albums_data_source.as_ref()
    }

    /// Returns the albums table delegate, if initialized via `awake_from_nib`.
    pub fn audio_group_albums_table_view_delegate(
        &self,
    ) -> Option<&VlcLibraryAudioGroupTableViewDelegate> {
        self.audio_group_albums_table_view_delegate.as_ref()
    }

    /// Returns the registered `NSNotificationCenter` observers.
    pub fn observers(&self) -> &[NotificationObserver] {
        &self.observers
    }

    /// Mirrors `-[VLCLibraryCollectionViewAudioGroupSupplementaryDetailView awakeFromNib]`.
    ///
    /// Instantiates the data source and table delegate, binds them to
    /// `audio_group_albums_table_view`, registers the table view with the data source,
    /// applies `VLCLibrarySubsectionHeaderFont` to `audio_group_name_text_field`, and
    /// observes album, artist, and genre update notifications.
    pub fn awake_from_nib(&mut self) {
        let mut data_source = VlcLibraryAudioGroupDataSource::default();
        let delegate = VlcLibraryAudioGroupTableViewDelegate { attached: true };

        self.audio_group_albums_table_view.has_data_source = true;
        self.audio_group_albums_table_view.has_delegate = true;
        data_source.table_views = vec![self.audio_group_albums_table_view.identifier.clone()];

        self.audio_group_albums_data_source = Some(data_source);
        self.audio_group_albums_table_view_delegate = Some(delegate);

        self.audio_group_name_text_field.font = VlcLibraryFont::LibrarySubsectionHeaderFont;

        self.observers = vec![
            NotificationObserver {
                name: VLC_LIBRARY_MODEL_ALBUM_UPDATED.to_string(),
                selector: HANDLE_AUDIO_GROUP_UPDATED_SELECTOR.to_string(),
            },
            NotificationObserver {
                name: VLC_LIBRARY_MODEL_ARTIST_UPDATED.to_string(),
                selector: HANDLE_AUDIO_GROUP_UPDATED_SELECTOR.to_string(),
            },
            NotificationObserver {
                name: VLC_LIBRARY_MODEL_GENRE_UPDATED.to_string(),
                selector: HANDLE_AUDIO_GROUP_UPDATED_SELECTOR.to_string(),
            },
        ];
    }

    /// Sets `representedItem` (inherited from `VLCLibraryCollectionViewSupplementaryDetailView`)
    /// and invokes `update_representation()`.
    pub fn set_represented_item(
        &mut self,
        represented_item: Option<VlcLibraryRepresentedItem>,
    ) -> VlcResult<()> {
        self.represented_item = represented_item;
        self.update_representation()
    }

    /// Mirrors `-[VLCLibraryCollectionViewAudioGroupSupplementaryDetailView handleAudioGroupUpdated:]`.
    ///
    /// Returns `Err(VlcError::InvalidArg)` when `notification` is `None` (mirroring
    /// `NSParameterAssert(notification)`). Returns `Ok(false)` when `represented_item` is
    /// unset, `notification.object` is `None`, or `notification.object` does not conform
    /// to `VLCMediaLibraryAudioGroupProtocol`. Returns `Ok(true)` when the represented
    /// item is updated and `update_representation()` succeeds.
    pub fn handle_audio_group_updated(
        &mut self,
        notification: Option<&AudioGroupNotification>,
    ) -> VlcResult<bool> {
        let Some(notification) = notification else {
            return Err(VlcError::InvalidArg(
                "notification must not be nil".to_string(),
            ));
        };

        let Some(current_parent_type) = self
            .represented_item
            .as_ref()
            .map(VlcLibraryRepresentedItem::parent_type)
        else {
            return Ok(false);
        };

        let Some(NotificationObject::AudioGroup(audio_group)) = notification.object.as_ref() else {
            return Ok(false);
        };

        let represented_item =
            VlcLibraryRepresentedItem::new(audio_group.clone(), current_parent_type);
        self.set_represented_item(Some(represented_item))?;
        Ok(true)
    }

    /// Mirrors `-[VLCLibraryCollectionViewAudioGroupSupplementaryDetailView updateRepresentation]`.
    ///
    /// Validates that `represented_item` and its inner `audio_group` are present, then
    /// updates `audio_group_name_text_field.string_value` and
    /// `audio_group_albums_data_source.represented_audio_group`.
    pub fn update_representation(&mut self) -> VlcResult<()> {
        let represented_item = self.represented_item.as_ref().ok_or_else(|| {
            VlcError::InvalidArg("no media item assigned for collection view item".to_string())
        })?;
        let audio_group = represented_item.item().ok_or_else(|| {
            VlcError::InvalidArg("audio group should not be nil!".to_string())
        })?;

        self.audio_group_name_text_field.string_value = audio_group.display_string().to_string();
        if let Some(data_source) = self.audio_group_albums_data_source.as_mut() {
            data_source.represented_audio_group = Some(audio_group.clone());
        }

        Ok(())
    }
}

impl fmt::Display for VlcLibraryCollectionViewAudioGroupSupplementaryDetailView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCLibraryCollectionViewAudioGroupSupplementaryDetailView(title={:?}, observers={})",
            self.audio_group_name_text_field.string_value,
            self.observers.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_and_awake_from_nib_wiring() {
        assert_eq!(
            VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER,
            "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier"
        );
        assert_eq!(
            VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER,
            VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );

        let mut view = VlcLibraryCollectionViewAudioGroupSupplementaryDetailView::new();
        assert_eq!(
            view.identifier(),
            VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER
        );
        assert_eq!(
            view.kind(),
            VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );

        view.awake_from_nib();

        assert!(view.audio_group_albums_table_view.has_data_source);
        assert!(view.audio_group_albums_table_view.has_delegate);
        assert_eq!(
            view.audio_group_name_text_field.font,
            VlcLibraryFont::LibrarySubsectionHeaderFont
        );

        let ds = view
            .audio_group_albums_data_source()
            .expect("data source should be initialized");
        assert_eq!(
            ds.table_views,
            vec![view.audio_group_albums_table_view.identifier.clone()]
        );
        assert!(
            view.audio_group_albums_table_view_delegate()
                .expect("delegate should be initialized")
                .attached
        );

        let observer_names: Vec<&str> =
            view.observers().iter().map(|o| o.name.as_str()).collect();
        assert_eq!(
            observer_names,
            vec![
                VLC_LIBRARY_MODEL_ALBUM_UPDATED,
                VLC_LIBRARY_MODEL_ARTIST_UPDATED,
                VLC_LIBRARY_MODEL_GENRE_UPDATED,
            ]
        );
        assert!(
            view.observers()
                .iter()
                .all(|o| o.selector == HANDLE_AUDIO_GROUP_UPDATED_SELECTOR)
        );
    }

    #[test]
    fn set_represented_item_updates_text_field_and_data_source() {
        let mut view = VlcLibraryCollectionViewAudioGroupSupplementaryDetailView::new();
        view.awake_from_nib();

        let err = view.update_representation().unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let empty_item =
            VlcLibraryRepresentedItem::with_optional_item(None, MediaLibraryParentGroupType::Artist);
        let err_nil_group = view.set_represented_item(Some(empty_item)).unwrap_err();
        assert!(matches!(err_nil_group, VlcError::InvalidArg(_)));

        let mut group = MediaLibraryAudioGroup::new(42, AudioGroupKind::Artist, "Daft Punk");
        group.number_of_tracks = 28;
        group.album_titles = vec!["Discovery".to_string(), "Homework".to_string()];

        let represented =
            VlcLibraryRepresentedItem::new(group.clone(), MediaLibraryParentGroupType::AudioLibrary);
        view.set_represented_item(Some(represented))
            .expect("valid audio group representation should succeed");

        assert_eq!(view.audio_group_name_text_field.string_value, "Daft Punk");
        let ds_group = view
            .audio_group_albums_data_source()
            .and_then(|ds| ds.represented_audio_group.as_ref())
            .expect("data source should receive representedAudioGroup");
        assert_eq!(ds_group, &group);
    }

    #[test]
    fn handle_audio_group_updated_guards_and_preserves_parent_type() {
        let mut view = VlcLibraryCollectionViewAudioGroupSupplementaryDetailView::new();
        view.awake_from_nib();

        assert!(matches!(
            view.handle_audio_group_updated(None),
            Err(VlcError::InvalidArg(_))
        ));

        let initial_group = MediaLibraryAudioGroup::new(7, AudioGroupKind::Genre, "Electronic");
        let update_notif = AudioGroupNotification::with_audio_group(
            VLC_LIBRARY_MODEL_GENRE_UPDATED,
            initial_group.clone(),
        );
        // No represented_item yet -> ignored cleanly.
        assert_eq!(view.handle_audio_group_updated(Some(&update_notif)), Ok(false));

        view.set_represented_item(Some(VlcLibraryRepresentedItem::new(
            initial_group,
            MediaLibraryParentGroupType::Genre,
        )))
        .unwrap();

        let nil_obj_notif = AudioGroupNotification::without_object(VLC_LIBRARY_MODEL_ALBUM_UPDATED);
        assert_eq!(view.handle_audio_group_updated(Some(&nil_obj_notif)), Ok(false));

        let non_group_notif = AudioGroupNotification::with_non_audio_group(
            VLC_LIBRARY_MODEL_ARTIST_UPDATED,
            99,
            "VLCMediaLibraryMediaItem",
        );
        assert_eq!(view.handle_audio_group_updated(Some(&non_group_notif)), Ok(false));
        assert_eq!(view.audio_group_name_text_field.string_value, "Electronic");

        let refreshed_group =
            MediaLibraryAudioGroup::new(7, AudioGroupKind::Genre, "Electronic & Synth");
        let valid_notif = AudioGroupNotification::with_audio_group(
            VLC_LIBRARY_MODEL_GENRE_UPDATED,
            refreshed_group.clone(),
        );
        assert_eq!(view.handle_audio_group_updated(Some(&valid_notif)), Ok(true));

        let current = view.represented_item().expect("represented item present");
        assert_eq!(current.parent_type(), MediaLibraryParentGroupType::Genre);
        assert_eq!(current.item(), Some(&refreshed_group));
        assert_eq!(
            view.audio_group_name_text_field.string_value,
            "Electronic & Synth"
        );
        assert_eq!(
            view.audio_group_albums_data_source()
                .and_then(|ds| ds.represented_audio_group.as_ref()),
            Some(&refreshed_group)
        );
    }

    #[test]
    fn audio_group_metadata_and_duration_formatting() {
        let mut album = MediaLibraryAudioGroup::new(101, AudioGroupKind::Album, "Random Access");
        album.number_of_tracks = 13;
        album.duration = vlc_tick_from_sec(4464);
        album.meta.set("artist", "Daft Punk");

        assert_eq!(album.library_id(), 101);
        assert_eq!(album.display_string(), "Random Access");
        assert_eq!(album.number_of_tracks(), 13);
        assert_eq!(
            album.matching_parent_type(),
            MediaLibraryParentGroupType::Album
        );
        assert_eq!(album.duration_seconds(), 4464);
        assert_eq!(album.meta.get("artist"), Some("Daft Punk"));
    }
}
