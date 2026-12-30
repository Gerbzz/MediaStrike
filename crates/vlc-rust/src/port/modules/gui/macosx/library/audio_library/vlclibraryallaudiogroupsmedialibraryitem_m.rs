//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/audio-library/VLCLibraryAllAudioGroupsMediaLibraryItem.m`
//! (and its interface in `VLCLibraryAllAudioGroupsMediaLibraryItem.h`).
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//! License: GPL-2.0-or-later (compatible with LGPL-2.1-or-later / GPL-2.0-or-later upstream VLC provenance).

use std::collections::HashMap;

use crate::prelude::*;

/// Parent grouping discriminator mirroring `VLCMediaLibraryParentGroupType`
/// (`VLCLibraryDataTypes.h` / `vlc_ml_parent_type`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
    // Additional types over vlc_ml_parent_type
    AudioLibrary = 8,
    RecentAudios = 9,
    RecentVideos = 10,
    VideoLibrary = 11,
    RecentlyAddedVideos = 12,
    RecentlyAddedAudios = 13,
    FavoriteAudios = 14,
    MostPlayedAudios = 15,
    AllFavorites = 16,
}

/// Representation of `VLCMediaLibraryMediaItem` for audio library grouping and enumeration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub duration_ms: i64,
    pub duration_ticks: VlcTick,
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_number: i32,
    pub disc_number: i32,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryMediaItem {
    /// Creates a media item with the given library ID and title.
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            duration_ms: 0,
            duration_ticks: VLC_TICK_INVALID,
            artist_id: 0,
            album_id: 0,
            genre_id: 0,
            track_number: 0,
            disc_number: 0,
            meta: VlcMeta::new(),
        }
    }

    /// Sets the item duration in milliseconds and updates `duration_ticks`.
    pub fn with_duration_ms(mut self, duration_ms: i64) -> Self {
        self.duration_ms = duration_ms;
        self.duration_ticks = if duration_ms > 0 {
            vlc_tick_from_ms(duration_ms)
        } else {
            VLC_TICK_INVALID
        };
        self
    }
}

/// Common trait mirroring `VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItem {
    fn display_string(&self) -> &str;
    fn primary_detail_string(&self) -> Option<&str>;
    fn secondary_detail_string(&self) -> Option<&str>;
    fn media_items(&self) -> &[VlcMediaLibraryMediaItem];

    fn enumerate_media_items(
        &self,
        media_item_block: &mut dyn FnMut(&VlcMediaLibraryMediaItem, &mut bool),
    );

    fn iterate_media_items(&self, media_item_block: &mut dyn FnMut(&VlcMediaLibraryMediaItem)) {
        self.enumerate_media_items(&mut |item, _stop| {
            media_item_block(item);
        });
    }
}

/// Audio-group extension trait mirroring `VLCMediaLibraryAudioGroupProtocol`.
pub trait VlcMediaLibraryAudioGroup: VlcMediaLibraryItem {
    fn number_of_tracks(&self) -> usize;
    fn artists(&self) -> &[VlcMediaLibraryArtist];
    fn albums(&self) -> &[VlcMediaLibraryAlbum];
    fn genres(&self) -> &[VlcMediaLibraryGenre];
    fn matching_parent_type(&self) -> VlcMediaLibraryParentGroupType;
}

/// Representation of `VLCMediaLibraryArtist`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMediaLibraryArtist {
    pub library_id: i64,
    pub name: String,
    pub number_of_albums: u32,
    pub number_of_tracks: usize,
}

impl VlcMediaLibraryArtist {
    pub fn new(library_id: i64, name: impl Into<String>) -> Self {
        Self {
            library_id,
            name: name.into(),
            number_of_albums: 0,
            number_of_tracks: 0,
        }
    }
}

/// Representation of `VLCMediaLibraryGenre`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMediaLibraryGenre {
    pub library_id: i64,
    pub name: String,
    pub number_of_tracks: usize,
}

impl VlcMediaLibraryGenre {
    pub fn new(library_id: i64, name: impl Into<String>) -> Self {
        Self {
            library_id,
            name: name.into(),
            number_of_tracks: 0,
        }
    }
}

/// Representation of `VLCMediaLibraryAlbum` implementing `VlcMediaLibraryItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMediaLibraryAlbum {
    pub library_id: i64,
    pub title: String,
    pub artist_name: String,
    pub primary_detail_string: Option<String>,
    pub secondary_detail_string: Option<String>,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcMediaLibraryAlbum {
    pub fn new(
        library_id: i64,
        title: impl Into<String>,
        media_items: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        Self {
            library_id,
            title: title.into(),
            artist_name: String::new(),
            primary_detail_string: None,
            secondary_detail_string: None,
            media_items,
        }
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryAlbum {
    fn display_string(&self) -> &str {
        &self.title
    }

    fn primary_detail_string(&self) -> Option<&str> {
        self.primary_detail_string.as_deref()
    }

    fn secondary_detail_string(&self) -> Option<&str> {
        self.secondary_detail_string.as_deref()
    }

    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.media_items
    }

    fn enumerate_media_items(
        &self,
        media_item_block: &mut dyn FnMut(&VlcMediaLibraryMediaItem, &mut bool),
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

/// Base dummy media library item mirroring `VLCMediaLibraryDummyItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMediaLibraryDummyItem {
    pub display_string: String,
    pub primary_detail_string: Option<String>,
    pub secondary_detail_string: Option<String>,
}

impl VlcMediaLibraryDummyItem {
    pub fn new(
        display_string: impl Into<String>,
        primary_detail_string: Option<String>,
        secondary_detail_string: Option<String>,
    ) -> Self {
        Self {
            display_string: display_string.into(),
            primary_detail_string,
            secondary_detail_string,
        }
    }
}

/// Data source abstraction mirroring the properties queried from `VLCLibraryModel`.
pub trait VlcLibraryModelSource {
    fn list_of_albums(&self) -> Vec<VlcMediaLibraryAlbum>;
    fn list_of_artists(&self) -> Vec<VlcMediaLibraryArtist>;
    fn number_of_albums(&self) -> usize;
    fn list_of_media_items_for_parent_type(
        &self,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Vec<VlcMediaLibraryMediaItem>;
}

/// Concrete in-memory `VLCLibraryModel` snapshot implementing `VlcLibraryModelSource`.
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryModel {
    pub albums: Vec<VlcMediaLibraryAlbum>,
    pub artists: Vec<VlcMediaLibraryArtist>,
    pub media_items_by_parent_type: HashMap<VlcMediaLibraryParentGroupType, Vec<VlcMediaLibraryMediaItem>>,
    pub default_media_items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcLibraryModel {
    pub fn new(
        albums: Vec<VlcMediaLibraryAlbum>,
        artists: Vec<VlcMediaLibraryArtist>,
        default_media_items: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        Self {
            albums,
            artists,
            media_items_by_parent_type: HashMap::new(),
            default_media_items,
        }
    }

    /// Registers an explicit media item ordering for a specific `parent_type`.
    pub fn set_media_items_for_parent_type(
        &mut self,
        parent_type: VlcMediaLibraryParentGroupType,
        items: Vec<VlcMediaLibraryMediaItem>,
    ) {
        self.media_items_by_parent_type.insert(parent_type, items);
    }
}

impl VlcLibraryModelSource for VlcLibraryModel {
    fn list_of_albums(&self) -> Vec<VlcMediaLibraryAlbum> {
        self.albums.clone()
    }

    fn list_of_artists(&self) -> Vec<VlcMediaLibraryArtist> {
        self.artists.clone()
    }

    fn number_of_albums(&self) -> usize {
        self.albums.len()
    }

    fn list_of_media_items_for_parent_type(
        &self,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Vec<VlcMediaLibraryMediaItem> {
        self.media_items_by_parent_type
            .get(&parent_type)
            .cloned()
            .unwrap_or_else(|| self.default_media_items.clone())
    }
}

/// Formats singular/plural count labels matching VLC's `_NPS("%li <unit>", "%li <units>", count)`.
pub fn format_nps(count: usize, singular_unit: &str, plural_unit: &str) -> String {
    if count == 1 {
        format!("{count} {singular_unit}")
    } else {
        format!("{count} {plural_unit}")
    }
}

/// Port of `VLCLibraryAllAudioGroupsMediaLibraryItem`.
///
/// Aggregates all audio library albums, artists, genres, and tracks under a dummy
/// display item whose `primary_detail_string` summarizes album and song counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryAllAudioGroupsMediaLibraryItem {
    base: VlcMediaLibraryDummyItem,
    albums: Vec<VlcMediaLibraryAlbum>,
    artists: Vec<VlcMediaLibraryArtist>,
    genres: Vec<VlcMediaLibraryGenre>,
    number_of_tracks: usize,
    media_items: Vec<VlcMediaLibraryMediaItem>,
    matching_parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryAllAudioGroupsMediaLibraryItem {
    /// Mirrors `-[VLCLibraryAllAudioGroupsMediaLibraryItem initWithDisplayString:]`.
    ///
    /// Delegates to `with_display_string_and_parent_type` using
    /// `VlcMediaLibraryParentGroupType::AudioLibrary`.
    pub fn with_display_string<M: VlcLibraryModelSource + ?Sized>(
        display_string: impl Into<String>,
        library_model: &M,
    ) -> Self {
        Self::with_display_string_and_parent_type(
            display_string,
            VlcMediaLibraryParentGroupType::AudioLibrary,
            library_model,
        )
    }

    /// Mirrors `-[VLCLibraryAllAudioGroupsMediaLibraryItem initWithDisplayString:accordingToParentType:]`.
    ///
    /// `parent_type` controls the ordering/selection of `media_items` fetched from
    /// `library_model`, while `matching_parent_type` is always set to
    /// `VlcMediaLibraryParentGroupType::AudioLibrary`.
    pub fn with_display_string_and_parent_type<M: VlcLibraryModelSource + ?Sized>(
        display_string: impl Into<String>,
        parent_type: VlcMediaLibraryParentGroupType,
        library_model: &M,
    ) -> Self {
        let matching_parent_type = VlcMediaLibraryParentGroupType::AudioLibrary;
        let albums = library_model.list_of_albums();
        let artists = library_model.list_of_artists();
        let media_items = library_model.list_of_media_items_for_parent_type(parent_type);
        let number_of_tracks = media_items.len();

        let number_of_albums = library_model.number_of_albums();
        let album_string = format_nps(number_of_albums, "album", "albums");
        let song_string = format_nps(number_of_tracks, "song", "songs");
        let primary_detail_string = format!("{album_string}, {song_string}");

        let base = VlcMediaLibraryDummyItem::new(
            display_string,
            Some(primary_detail_string),
            None,
        );

        Self {
            base,
            albums,
            artists,
            genres: Vec::new(),
            number_of_tracks,
            media_items,
            matching_parent_type,
        }
    }

    /// Mirrors `-[VLCLibraryAllAudioGroupsMediaLibraryItem iterateMediaItemsWithBlock:]`.
    pub fn iterate_media_items_with_block<F>(&self, mut media_item_block: F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem),
    {
        self.enumerate_media_items_with_block(|item, _stop| {
            media_item_block(item);
        });
    }

    /// Mirrors `-[VLCLibraryAllAudioGroupsMediaLibraryItem enumerateMediaItemsWithBlock:]`.
    ///
    /// Iterates across `self.albums` in order, enumerating each album's media items.
    /// Setting `*stop = true` inside `media_item_block` halts both the current album
    /// and all subsequent albums.
    pub fn enumerate_media_items_with_block<F>(&self, mut media_item_block: F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem, &mut bool),
    {
        self.enumerate_media_items(&mut media_item_block);
    }

    /// Returns a reference to the underlying dummy item metadata.
    pub fn base(&self) -> &VlcMediaLibraryDummyItem {
        &self.base
    }
}

impl VlcMediaLibraryItem for VlcLibraryAllAudioGroupsMediaLibraryItem {
    fn display_string(&self) -> &str {
        &self.base.display_string
    }

    fn primary_detail_string(&self) -> Option<&str> {
        self.base.primary_detail_string.as_deref()
    }

    fn secondary_detail_string(&self) -> Option<&str> {
        self.base.secondary_detail_string.as_deref()
    }

    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.media_items
    }

    fn enumerate_media_items(
        &self,
        media_item_block: &mut dyn FnMut(&VlcMediaLibraryMediaItem, &mut bool),
    ) {
        let mut should_stop = false;
        for child_item in &self.albums {
            if should_stop {
                break;
            }
            child_item.enumerate_media_items(&mut |item, stop| {
                if should_stop {
                    *stop = true;
                    return;
                }
                media_item_block(item, stop);
                if *stop {
                    should_stop = true;
                }
            });
        }
    }
}

impl VlcMediaLibraryAudioGroup for VlcLibraryAllAudioGroupsMediaLibraryItem {
    fn number_of_tracks(&self) -> usize {
        self.number_of_tracks
    }

    fn artists(&self) -> &[VlcMediaLibraryArtist] {
        &self.artists
    }

    fn albums(&self) -> &[VlcMediaLibraryAlbum] {
        &self.albums
    }

    fn genres(&self) -> &[VlcMediaLibraryGenre] {
        &self.genres
    }

    fn matching_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.matching_parent_type
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_model() -> VlcLibraryModel {
        let t1 = VlcMediaLibraryMediaItem::new(1, "Track One").with_duration_ms(180_000);
        let t2 = VlcMediaLibraryMediaItem::new(2, "Track Two").with_duration_ms(210_000);
        let t3 = VlcMediaLibraryMediaItem::new(3, "Track Three").with_duration_ms(150_000);

        let album1 = VlcMediaLibraryAlbum::new(10, "Album A", vec![t1.clone(), t2.clone()]);
        let album2 = VlcMediaLibraryAlbum::new(11, "Album B", vec![t3.clone()]);
        let artist = VlcMediaLibraryArtist::new(20, "Artist X");

        let mut model = VlcLibraryModel::new(
            vec![album1, album2],
            vec![artist],
            vec![t1.clone(), t2.clone(), t3.clone()],
        );
        model.set_media_items_for_parent_type(
            VlcMediaLibraryParentGroupType::RecentAudios,
            vec![t3, t2, t1],
        );
        model
    }

    #[test]
    fn detail_string_singular_and_plural_formatting() {
        let empty_model = VlcLibraryModel::default();
        let empty_item =
            VlcLibraryAllAudioGroupsMediaLibraryItem::with_display_string("All Audio", &empty_model);
        assert_eq!(empty_item.display_string(), "All Audio");
        assert_eq!(empty_item.primary_detail_string(), Some("0 albums, 0 songs"));
        assert_eq!(empty_item.secondary_detail_string(), None);
        assert_eq!(empty_item.number_of_tracks(), 0);
        assert_eq!(
            empty_item.matching_parent_type(),
            VlcMediaLibraryParentGroupType::AudioLibrary
        );

        let t1 = VlcMediaLibraryMediaItem::new(1, "Solo Track");
        let single_model = VlcLibraryModel::new(
            vec![VlcMediaLibraryAlbum::new(1, "Solo Album", vec![t1.clone()])],
            vec![],
            vec![t1],
        );
        let single_item =
            VlcLibraryAllAudioGroupsMediaLibraryItem::with_display_string("All Audio", &single_model);
        assert_eq!(single_item.primary_detail_string(), Some("1 album, 1 song"));
        assert_eq!(single_item.number_of_tracks(), 1);
    }

    #[test]
    fn parent_type_affects_media_items_while_matching_type_remains_audio_library() {
        let model = sample_model();
        let item = VlcLibraryAllAudioGroupsMediaLibraryItem::with_display_string_and_parent_type(
            "Recent",
            VlcMediaLibraryParentGroupType::RecentAudios,
            &model,
        );

        assert_eq!(
            item.matching_parent_type(),
            VlcMediaLibraryParentGroupType::AudioLibrary
        );
        assert_eq!(item.primary_detail_string(), Some("2 albums, 3 songs"));
        assert_eq!(item.albums().len(), 2);
        assert_eq!(item.artists().len(), 1);
        assert!(item.genres().is_empty());
        assert_eq!(item.number_of_tracks(), 3);

        let ids: Vec<i64> = item.media_items().iter().map(|m| m.library_id).collect();
        assert_eq!(ids, vec![3, 2, 1]);
    }

    #[test]
    fn enumerate_media_items_propagates_stop_across_albums() {
        let model = sample_model();
        let item =
            VlcLibraryAllAudioGroupsMediaLibraryItem::with_display_string("All Audio", &model);

        let mut visited_all = Vec::new();
        item.iterate_media_items_with_block(|m| {
            visited_all.push(m.library_id);
        });
        assert_eq!(visited_all, vec![1, 2, 3]);

        let mut visited_until_stop = Vec::new();
        item.enumerate_media_items_with_block(|m, stop| {
            visited_until_stop.push(m.library_id);
            if m.library_id == 2 {
                *stop = true;
            }
        });
        assert_eq!(visited_until_stop, vec![1, 2]);
    }
}
