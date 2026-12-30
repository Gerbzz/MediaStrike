//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/audio-library/VLCLibraryAllAudioGroupsMediaLibraryItem.h`.
//!
//! Upstream source:
//! `modules/gui/macosx/library/audio-library/VLCLibraryAllAudioGroupsMediaLibraryItem.h`
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Grouping category used to classify and order media library items,
/// mirroring `VLCMediaLibraryParentGroupType` from `library/VLCLibraryDataTypes.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(usize)]
pub enum VLCMediaLibraryParentGroupType {
    /// `VLC_ML_PARENT_UNKNOWN`
    #[default]
    Unknown = 0,
    /// `VLC_ML_PARENT_ALBUM`
    Album = 1,
    /// `VLC_ML_PARENT_ARTIST`
    Artist = 2,
    /// `VLC_ML_PARENT_SHOW`
    Show = 3,
    /// `VLC_ML_PARENT_GENRE`
    Genre = 4,
    /// `VLC_ML_PARENT_GROUP`
    Group = 5,
    /// `VLC_ML_PARENT_FOLDER`
    Folder = 6,
    /// `VLC_ML_PARENT_PLAYLIST`
    Playlist = 7,
    /// `VLCMediaLibraryParentGroupTypeAudioLibrary`
    AudioLibrary = 8,
    /// `VLCMediaLibraryParentGroupTypeRecentAudios`
    RecentAudios = 9,
    /// `VLCMediaLibraryParentGroupTypeRecentVideos`
    RecentVideos = 10,
    /// `VLCMediaLibraryParentGroupTypeVideoLibrary`
    VideoLibrary = 11,
    /// `VLCMediaLibraryParentGroupTypeRecentlyAddedVideos`
    RecentlyAddedVideos = 12,
    /// `VLCMediaLibraryParentGroupTypeRecentlyAddedAudios`
    RecentlyAddedAudios = 13,
    /// `VLCMediaLibraryParentGroupTypeFavoriteAudios`
    FavoriteAudios = 14,
    /// `VLCMediaLibraryParentGroupTypeMostPlayedAudios`
    MostPlayedAudios = 15,
    /// `VLCMediaLibraryParentGroupTypeAllFavorites`
    AllFavorites = 16,
}

/// Lightweight pure-Rust representation of a media library item entry
/// (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VLCMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_number: i32,
    pub disc_number: i32,
    pub play_count: u32,
    pub duration: VlcTick,
    pub mrl: String,
    pub favorited: bool,
}

impl VLCMediaLibraryMediaItem {
    /// Creates a new media item descriptor with basic identifiers and title.
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            ..Self::default()
        }
    }
}

/// Lightweight pure-Rust representation of `VLCMediaLibraryArtist`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VLCMediaLibraryArtist {
    pub library_id: i64,
    pub name: String,
    pub number_of_albums: u32,
    pub number_of_tracks: u32,
}

/// Lightweight pure-Rust representation of `VLCMediaLibraryGenre`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VLCMediaLibraryGenre {
    pub library_id: i64,
    pub name: String,
    pub number_of_tracks: u32,
}

/// Lightweight pure-Rust representation of `VLCMediaLibraryAlbum`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VLCMediaLibraryAlbum {
    pub library_id: i64,
    pub title: String,
    pub artist_name: String,
    pub artist_id: i64,
    pub year: u32,
    pub media_items: Vec<VLCMediaLibraryMediaItem>,
}

/// Common properties and iteration methods for media library items,
/// mirroring `@protocol VLCMediaLibraryItemProtocol`.
pub trait VLCMediaLibraryItemProtocol {
    fn library_id(&self) -> i64;
    fn small_artwork_generated(&self) -> bool;
    fn small_artwork_mrl(&self) -> &str;
    fn display_string(&self) -> &str;
    fn is_file_backed(&self) -> bool;
    fn primary_detail_string(&self) -> &str;
    fn secondary_detail_string(&self) -> Option<&str>;
    fn duration_string(&self) -> &str;
    fn first_media_item(&self) -> Option<&VLCMediaLibraryMediaItem>;
    fn media_items(&self) -> &[VLCMediaLibraryMediaItem];
    fn labels(&self) -> &[String];
    fn favorited(&self) -> bool;

    fn enumerate_media_items_with_block(
        &self,
        media_item_block: &mut dyn FnMut(&VLCMediaLibraryMediaItem, &mut bool),
    );

    fn iterate_media_items_with_block(
        &self,
        media_item_block: &mut dyn FnMut(&VLCMediaLibraryMediaItem),
    ) {
        self.enumerate_media_items_with_block(&mut |item, _stop| {
            media_item_block(item);
        });
    }
}

/// Extended protocol for audio group items (artists, albums, genres, and
/// "All Audio" aggregate groups), mirroring `@protocol VLCMediaLibraryAudioGroupProtocol`.
pub trait VLCMediaLibraryAudioGroupProtocol: VLCMediaLibraryItemProtocol {
    fn number_of_tracks(&self) -> u32;
    fn artists(&self) -> &[VLCMediaLibraryArtist];
    fn albums(&self) -> &[VLCMediaLibraryAlbum];
    fn genres(&self) -> &[VLCMediaLibraryGenre];
    fn matching_parent_type(&self) -> VLCMediaLibraryParentGroupType;
}

/// Superclass for synthetic/aggregate library items, mirroring
/// `@interface VLCMediaLibraryDummyItem : NSObject<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VLCMediaLibraryDummyItem {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: String,
    pub display_string: String,
    pub is_file_backed: bool,
    pub primary_detail_string: String,
    pub secondary_detail_string: Option<String>,
    pub duration_string: String,
    pub media_items: Vec<VLCMediaLibraryMediaItem>,
    pub labels: Vec<String>,
    pub favorited: bool,
}

impl VLCMediaLibraryDummyItem {
    /// Port of `- (instancetype)initWithDisplayString:withPrimaryDetailString:withSecondaryDetailString:`.
    pub fn init_with_display_string_and_details(
        display_string: impl Into<String>,
        primary_detail_string: Option<String>,
        secondary_detail_string: Option<String>,
    ) -> Self {
        Self {
            display_string: display_string.into(),
            primary_detail_string: primary_detail_string.unwrap_or_default(),
            secondary_detail_string,
            ..Self::default()
        }
    }

    /// Port of `- (instancetype)initWithDisplayString:withMediaItems:`.
    pub fn init_with_display_string_and_media_items(
        display_string: impl Into<String>,
        media_items: Vec<VLCMediaLibraryMediaItem>,
    ) -> Self {
        Self {
            display_string: display_string.into(),
            media_items,
            ..Self::default()
        }
    }
}

impl VLCMediaLibraryItemProtocol for VLCMediaLibraryDummyItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn small_artwork_generated(&self) -> bool {
        self.small_artwork_generated
    }

    fn small_artwork_mrl(&self) -> &str {
        &self.small_artwork_mrl
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn is_file_backed(&self) -> bool {
        self.is_file_backed
    }

    fn primary_detail_string(&self) -> &str {
        &self.primary_detail_string
    }

    fn secondary_detail_string(&self) -> Option<&str> {
        self.secondary_detail_string.as_deref()
    }

    fn duration_string(&self) -> &str {
        &self.duration_string
    }

    fn first_media_item(&self) -> Option<&VLCMediaLibraryMediaItem> {
        self.media_items.first()
    }

    fn media_items(&self) -> &[VLCMediaLibraryMediaItem] {
        &self.media_items
    }

    fn labels(&self) -> &[String] {
        &self.labels
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn enumerate_media_items_with_block(
        &self,
        media_item_block: &mut dyn FnMut(&VLCMediaLibraryMediaItem, &mut bool),
    ) {
        let mut stop = false;
        for item in &self.media_items {
            if stop {
                break;
            }
            media_item_block(item, &mut stop);
        }
    }
}

/// Pure-Rust port of
/// `@interface VLCLibraryAllAudioGroupsMediaLibraryItem : VLCMediaLibraryDummyItem<VLCMediaLibraryAudioGroupProtocol>`.
///
/// Represents the aggregate "All Audio" group entry in the macOS audio library UI,
/// holding albums, artists, genres, and ordered audio media items according to a
/// requested `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryAllAudioGroupsMediaLibraryItem {
    base: VLCMediaLibraryDummyItem,
    number_of_tracks: u32,
    artists: Vec<VLCMediaLibraryArtist>,
    albums: Vec<VLCMediaLibraryAlbum>,
    genres: Vec<VLCMediaLibraryGenre>,
    matching_parent_type: VLCMediaLibraryParentGroupType,
    requested_parent_type: VLCMediaLibraryParentGroupType,
}

impl VLCLibraryAllAudioGroupsMediaLibraryItem {
    /// Port of `- (nullable instancetype)initWithDisplayString:(NSString *)displayString;`.
    ///
    /// Delegates to `init_with_display_string_according_to_parent_type` with
    /// [`VLCMediaLibraryParentGroupType::AudioLibrary`]. Returns `None` if
    /// `display_string` is empty.
    pub fn init_with_display_string(display_string: impl Into<String>) -> Option<Self> {
        Self::init_with_display_string_according_to_parent_type(
            display_string,
            VLCMediaLibraryParentGroupType::AudioLibrary,
        )
    }

    /// Port of
    /// `- (nullable instancetype)initWithDisplayString:(NSString *)displayString accordingToParentType:(VLCMediaLibraryParentGroupType)parentType;`.
    ///
    /// Returns `None` if `display_string` is empty. `parent_type` affects how items
    /// are ordered while `matching_parent_type` stays
    /// [`VLCMediaLibraryParentGroupType::AudioLibrary`].
    pub fn init_with_display_string_according_to_parent_type(
        display_string: impl Into<String>,
        parent_type: VLCMediaLibraryParentGroupType,
    ) -> Option<Self> {
        Self::with_library_snapshot(
            display_string,
            parent_type,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        )
    }

    /// Initializes a `VLCLibraryAllAudioGroupsMediaLibraryItem` from a concrete audio
    /// library snapshot (albums, artists, genres, and media items), ordering
    /// `media_items` according to `parent_type` and computing the localized-style
    /// `"N album(s), M song(s)"` primary detail string.
    pub fn with_library_snapshot(
        display_string: impl Into<String>,
        parent_type: VLCMediaLibraryParentGroupType,
        albums: Vec<VLCMediaLibraryAlbum>,
        artists: Vec<VLCMediaLibraryArtist>,
        genres: Vec<VLCMediaLibraryGenre>,
        mut media_items: Vec<VLCMediaLibraryMediaItem>,
    ) -> Option<Self> {
        let display = display_string.into();
        if display.is_empty() {
            return None;
        }

        order_media_items_for_parent_type(&mut media_items, parent_type);
        let number_of_tracks = u32::try_from(media_items.len()).unwrap_or(u32::MAX);
        let primary_detail_string =
            format_audio_group_detail_string(albums.len(), media_items.len());

        let mut base = VLCMediaLibraryDummyItem::init_with_display_string_and_details(
            display,
            Some(primary_detail_string),
            None,
        );
        base.media_items = media_items;

        Some(Self {
            base,
            number_of_tracks,
            artists,
            albums,
            genres,
            matching_parent_type: VLCMediaLibraryParentGroupType::AudioLibrary,
            requested_parent_type: parent_type,
        })
    }

    /// Returns the `VLCMediaLibraryParentGroupType` requested at initialization,
    /// which governs media item ordering.
    pub fn requested_parent_type(&self) -> VLCMediaLibraryParentGroupType {
        self.requested_parent_type
    }

    /// Returns a shared reference to the underlying `VLCMediaLibraryDummyItem` base.
    pub fn as_dummy_item(&self) -> &VLCMediaLibraryDummyItem {
        &self.base
    }

    /// Validates that internal counts and invariants remain consistent.
    pub fn validate(&self) -> VlcResult<()> {
        if self.base.display_string.is_empty() {
            return Err(VlcError::InvalidArg(
                "display_string must not be empty".to_string(),
            ));
        }
        if self.matching_parent_type != VLCMediaLibraryParentGroupType::AudioLibrary {
            return Err(VlcError::InvalidArg(
                "matching_parent_type must be AudioLibrary".to_string(),
            ));
        }
        Ok(())
    }
}

impl VLCMediaLibraryItemProtocol for VLCLibraryAllAudioGroupsMediaLibraryItem {
    fn library_id(&self) -> i64 {
        self.base.library_id()
    }

    fn small_artwork_generated(&self) -> bool {
        self.base.small_artwork_generated()
    }

    fn small_artwork_mrl(&self) -> &str {
        self.base.small_artwork_mrl()
    }

    fn display_string(&self) -> &str {
        self.base.display_string()
    }

    fn is_file_backed(&self) -> bool {
        self.base.is_file_backed()
    }

    fn primary_detail_string(&self) -> &str {
        self.base.primary_detail_string()
    }

    fn secondary_detail_string(&self) -> Option<&str> {
        self.base.secondary_detail_string()
    }

    fn duration_string(&self) -> &str {
        self.base.duration_string()
    }

    fn first_media_item(&self) -> Option<&VLCMediaLibraryMediaItem> {
        self.base.first_media_item()
    }

    fn media_items(&self) -> &[VLCMediaLibraryMediaItem] {
        self.base.media_items()
    }

    fn labels(&self) -> &[String] {
        self.base.labels()
    }

    fn favorited(&self) -> bool {
        self.base.favorited()
    }

    fn enumerate_media_items_with_block(
        &self,
        media_item_block: &mut dyn FnMut(&VLCMediaLibraryMediaItem, &mut bool),
    ) {
        let mut should_stop = false;
        if !self.albums.is_empty() {
            for album in &self.albums {
                if should_stop {
                    break;
                }
                for item in &album.media_items {
                    if should_stop {
                        break;
                    }
                    let mut stop = false;
                    media_item_block(item, &mut stop);
                    if stop {
                        should_stop = true;
                    }
                }
            }
        } else {
            self.base.enumerate_media_items_with_block(media_item_block);
        }
    }
}

impl VLCMediaLibraryAudioGroupProtocol for VLCLibraryAllAudioGroupsMediaLibraryItem {
    fn number_of_tracks(&self) -> u32 {
        self.number_of_tracks
    }

    fn artists(&self) -> &[VLCMediaLibraryArtist] {
        &self.artists
    }

    fn albums(&self) -> &[VLCMediaLibraryAlbum] {
        &self.albums
    }

    fn genres(&self) -> &[VLCMediaLibraryGenre] {
        &self.genres
    }

    fn matching_parent_type(&self) -> VLCMediaLibraryParentGroupType {
        self.matching_parent_type
    }
}

/// Orders `media_items` according to the requested `VLCMediaLibraryParentGroupType`.
pub fn order_media_items_for_parent_type(
    media_items: &mut [VLCMediaLibraryMediaItem],
    parent_type: VLCMediaLibraryParentGroupType,
) {
    match parent_type {
        VLCMediaLibraryParentGroupType::Album => {
            media_items.sort_by_key(|item| {
                (
                    item.album_id,
                    item.disc_number,
                    item.track_number,
                    item.library_id,
                )
            });
        }
        VLCMediaLibraryParentGroupType::Artist => {
            media_items.sort_by_key(|item| {
                (
                    item.artist_id,
                    item.album_id,
                    item.disc_number,
                    item.track_number,
                    item.library_id,
                )
            });
        }
        VLCMediaLibraryParentGroupType::Genre => {
            media_items.sort_by_key(|item| {
                (
                    item.genre_id,
                    item.album_id,
                    item.disc_number,
                    item.track_number,
                    item.library_id,
                )
            });
        }
        VLCMediaLibraryParentGroupType::MostPlayedAudios => {
            media_items.sort_by(|a, b| {
                b.play_count
                    .cmp(&a.play_count)
                    .then_with(|| a.library_id.cmp(&b.library_id))
            });
        }
        VLCMediaLibraryParentGroupType::FavoriteAudios
        | VLCMediaLibraryParentGroupType::AllFavorites => {
            media_items.sort_by(|a, b| {
                b.favorited
                    .cmp(&a.favorited)
                    .then_with(|| a.library_id.cmp(&b.library_id))
            });
        }
        VLCMediaLibraryParentGroupType::RecentAudios
        | VLCMediaLibraryParentGroupType::RecentlyAddedAudios => {
            media_items.sort_by(|a, b| b.library_id.cmp(&a.library_id));
        }
        _ => {}
    }
}

/// Formats the `"<N> album(s), <M> song(s)"` primary detail string used by
/// `VLCLibraryAllAudioGroupsMediaLibraryItem`.
pub fn format_audio_group_detail_string(album_count: usize, song_count: usize) -> String {
    let album_unit = if album_count == 1 { "album" } else { "albums" };
    let song_unit = if song_count == 1 { "song" } else { "songs" };
    format!("{album_count} {album_unit}, {song_count} {song_unit}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_display_string_defaults_to_audio_library_and_rejects_empty() {
        assert!(VLCLibraryAllAudioGroupsMediaLibraryItem::init_with_display_string("").is_none());

        let item = VLCLibraryAllAudioGroupsMediaLibraryItem::init_with_display_string("All Audio")
            .expect("non-empty display string should initialize");

        assert_eq!(item.display_string(), "All Audio");
        assert_eq!(
            item.matching_parent_type(),
            VLCMediaLibraryParentGroupType::AudioLibrary
        );
        assert_eq!(
            item.requested_parent_type(),
            VLCMediaLibraryParentGroupType::AudioLibrary
        );
        assert_eq!(item.primary_detail_string(), "0 albums, 0 songs");
        assert_eq!(item.secondary_detail_string(), None);
        assert_eq!(item.number_of_tracks(), 0);
        assert!(item.validate().is_ok());
    }

    #[test]
    fn parent_type_affects_media_item_ordering() {
        let mut t1 = VLCMediaLibraryMediaItem::new(10, "Track B");
        t1.album_id = 2;
        t1.track_number = 2;
        t1.play_count = 3;

        let mut t2 = VLCMediaLibraryMediaItem::new(11, "Track A");
        t2.album_id = 1;
        t2.track_number = 1;
        t2.play_count = 9;

        let by_album = VLCLibraryAllAudioGroupsMediaLibraryItem::with_library_snapshot(
            "All Audio",
            VLCMediaLibraryParentGroupType::Album,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            vec![t1.clone(), t2.clone()],
        )
        .expect("should initialize");
        assert_eq!(
            by_album
                .media_items()
                .iter()
                .map(|m| m.library_id)
                .collect::<Vec<_>>(),
            vec![11, 10]
        );
        assert_eq!(
            by_album.matching_parent_type(),
            VLCMediaLibraryParentGroupType::AudioLibrary
        );
        assert_eq!(
            by_album.requested_parent_type(),
            VLCMediaLibraryParentGroupType::Album
        );

        let by_recent = VLCLibraryAllAudioGroupsMediaLibraryItem::with_library_snapshot(
            "All Audio",
            VLCMediaLibraryParentGroupType::RecentAudios,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            vec![t1, t2],
        )
        .expect("should initialize");
        assert_eq!(
            by_recent
                .media_items()
                .iter()
                .map(|m| m.library_id)
                .collect::<Vec<_>>(),
            vec![11, 10]
        );
    }

    #[test]
    fn enumerate_and_iterate_respect_stop_flag_across_albums() {
        let album1 = VLCMediaLibraryAlbum {
            library_id: 1,
            title: "First".to_string(),
            media_items: vec![
                VLCMediaLibraryMediaItem::new(101, "One"),
                VLCMediaLibraryMediaItem::new(102, "Two"),
            ],
            ..VLCMediaLibraryAlbum::default()
        };
        let album2 = VLCMediaLibraryAlbum {
            library_id: 2,
            title: "Second".to_string(),
            media_items: vec![VLCMediaLibraryMediaItem::new(201, "Three")],
            ..VLCMediaLibraryAlbum::default()
        };

        let all_items = vec![
            VLCMediaLibraryMediaItem::new(101, "One"),
            VLCMediaLibraryMediaItem::new(102, "Two"),
            VLCMediaLibraryMediaItem::new(201, "Three"),
        ];

        let group = VLCLibraryAllAudioGroupsMediaLibraryItem::with_library_snapshot(
            "All Audio",
            VLCMediaLibraryParentGroupType::AudioLibrary,
            vec![album1, album2],
            vec![VLCMediaLibraryArtist {
                library_id: 1,
                name: "Artist".to_string(),
                number_of_albums: 2,
                number_of_tracks: 3,
            }],
            Vec::new(),
            all_items,
        )
        .expect("should initialize");

        assert_eq!(group.primary_detail_string(), "2 albums, 3 songs");
        assert_eq!(group.number_of_tracks(), 3);
        assert_eq!(group.albums().len(), 2);
        assert_eq!(group.artists().len(), 1);

        let mut iterated = Vec::new();
        group.iterate_media_items_with_block(&mut |item| {
            iterated.push(item.library_id);
        });
        assert_eq!(iterated, vec![101, 102, 201]);

        let mut stopped_early = Vec::new();
        group.enumerate_media_items_with_block(&mut |item, stop| {
            stopped_early.push(item.library_id);
            if item.library_id == 102 {
                *stop = true;
            }
        });
        assert_eq!(stopped_early, vec![101, 102]);
    }

    #[test]
    fn detail_string_handles_singular_and_plural_counts() {
        assert_eq!(format_audio_group_detail_string(1, 1), "1 album, 1 song");
        assert_eq!(format_audio_group_detail_string(1, 4), "1 album, 4 songs");
        assert_eq!(format_audio_group_detail_string(3, 1), "3 albums, 1 song");
    }
}
