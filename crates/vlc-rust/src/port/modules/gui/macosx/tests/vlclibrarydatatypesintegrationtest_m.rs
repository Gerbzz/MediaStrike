//! Pure-Rust port of `modules/gui/macosx/tests/VLCLibraryDataTypesIntegrationTest.m`
//! from `videolan/vlc`.
//!
//! Upstream file: `modules/gui/macosx/tests/VLCLibraryDataTypesIntegrationTest.m`
//! Upstream copyright: Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//! License: GPL-2.0-or-later (compatible with LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Models the macOS media-library wrapper integration suite: persisted media items,
//! pasteboard serialization round-trips, artist/album/genre/show/group/movie entities
//! and relationships, search provider filtering (audio vs. default), per-item playback
//! preferences, playlist mutation/position-removal semantics, and trash handling.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::prelude::*;

/// VLC success status code (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Built-in media library ID for "Unknown Artist".
pub const UNKNOWN_ARTIST_ID: i64 = 1;

/// Built-in media library ID for "Various Artist".
pub const VARIOUS_ARTISTS_ID: i64 = 2;

/// Built-in media library ID for the unnamed/unknown show.
pub const UNKNOWN_SHOW_ID: i64 = 1;

/// Default integration external media MRL.
pub const INTEGRATION_MEDIA_MRL: &str = "mock://macosx-datatypes-integration";

/// Pasteboard binary framing magic header.
const PASTEBOARD_MAGIC: &[u8; 8] = b"VLCPB001";

/// Media category (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    Stream,
    External,
}

impl VlcMlMediaType {
    /// Maps the media library type to core `EsCategory`.
    pub const fn to_es_category(self) -> EsCategory {
        match self {
            Self::Video => EsCategory::Video,
            Self::Audio => EsCategory::Audio,
            Self::Stream | Self::External => EsCategory::Data,
            Self::Unknown => EsCategory::Unknown,
        }
    }

    const fn to_u8(self) -> u8 {
        match self {
            Self::Unknown => 0,
            Self::Video => 1,
            Self::Audio => 2,
            Self::Stream => 3,
            Self::External => 4,
        }
    }

    const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Unknown),
            1 => Some(Self::Video),
            2 => Some(Self::Audio),
            3 => Some(Self::Stream),
            4 => Some(Self::External),
            _ => None,
        }
    }
}

/// Media subtype (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaSubType {
    #[default]
    Unknown,
    ShowEpisode,
    Movie,
    AlbumTrack,
}

impl VlcMlMediaSubType {
    const fn to_u8(self) -> u8 {
        match self {
            Self::Unknown => 0,
            Self::ShowEpisode => 1,
            Self::Movie => 2,
            Self::AlbumTrack => 3,
        }
    }

    const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Unknown),
            1 => Some(Self::ShowEpisode),
            2 => Some(Self::Movie),
            3 => Some(Self::AlbumTrack),
            _ => None,
        }
    }
}

/// Playlist filter type (`vlc_ml_playlist_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlPlaylistType {
    #[default]
    All,
    Audio,
    Video,
}

/// Kind of entity returned by `VLCLibrarySearchProvider`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibraryItemKind {
    MediaItem,
    Artist,
    Album,
    Genre,
    Show,
    Group,
    Movie,
    Playlist,
}

/// Common interface mirroring `VLCMediaLibraryItemProtocol`.
pub trait MediaLibraryItem {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn favorited(&self) -> bool;
    fn item_kind(&self) -> LibraryItemKind;
}

/// Backing file descriptor (`VLCMediaLibraryFile`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaLibraryFile {
    pub file_url: String,
    pub path: String,
}

impl MediaLibraryFile {
    pub fn from_file_path(path: impl Into<String>) -> Self {
        let path = path.into();
        let file_url = if path.starts_with("file://") {
            path.clone()
        } else {
            format!("file://{path}")
        };
        Self { file_url, path }
    }

    pub fn from_url(url: impl Into<String>) -> Self {
        let file_url = url.into();
        let path = file_url
            .strip_prefix("file://")
            .unwrap_or(&file_url)
            .to_string();
        Self { file_url, path }
    }
}

/// Input item metadata projection (`VLCInputItem`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputItem {
    pub mrl: String,
    pub show_name: Option<String>,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new(mrl: impl Into<String>) -> Self {
        let mrl = mrl.into();
        let mut meta = VlcMeta::new();
        meta.set("mrl", mrl.clone());
        Self {
            mrl,
            show_name: None,
            meta,
        }
    }

    pub fn with_show_name(mut self, show_name: impl Into<String>) -> Self {
        let name = show_name.into();
        self.meta.set("show_name", name.clone());
        self.show_name = Some(name);
        self
    }

    /// Last path component of the MRL.
    pub fn last_path_component(&self) -> &str {
        self.mrl.rsplit('/').next().unwrap_or(&self.mrl)
    }

    /// URI scheme of the MRL, if present.
    pub fn scheme(&self) -> Option<&str> {
        self.mrl.split_once("://").map(|(scheme, _)| scheme)
    }
}

/// Show episode attributes (`VLCMediaLibraryShowEpisode`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ShowEpisodeInfo {
    pub show_id: i64,
    pub season_number: u32,
    pub episode_number: u32,
}

/// Movie record (`VLCMediaLibraryMovie`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Movie {
    pub library_id: i64,
    pub title: String,
    pub summary: String,
    pub imdb_id: String,
    pub favorited: bool,
}

impl MediaLibraryItem for Movie {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn item_kind(&self) -> LibraryItemKind {
        LibraryItemKind::Movie
    }
}

impl Movie {
    pub fn for_library_id(lib: &MediaLibrary, library_id: i64) -> Option<Self> {
        lib.get_movie(library_id)
    }

    pub fn media_items(&self, lib: &MediaLibrary) -> Vec<MediaItem> {
        lib.get_media_item(self.library_id).into_iter().collect()
    }

    pub fn first_media_item(&self, lib: &MediaLibrary) -> Option<MediaItem> {
        self.media_items(lib).into_iter().next()
    }

    pub fn set_favorite(&mut self, lib: &mut MediaLibrary, favorite: bool) -> i32 {
        let status = lib.set_media_favorite(self.library_id, favorite);
        if status == VLC_SUCCESS {
            self.favorited = favorite;
        }
        status
    }

    pub fn toggle_favorite(&mut self, lib: &mut MediaLibrary) -> i32 {
        let next = !self.favorited;
        self.set_favorite(lib, next)
    }

    pub fn reveal_in_finder(&self, lib: &mut MediaLibrary) {
        if let Some(item) = self.first_media_item(lib) {
            item.reveal_in_finder(lib);
        }
    }

    pub fn move_to_trash(&self, lib: &mut MediaLibrary) {
        for item in self.media_items(lib) {
            item.move_to_trash(lib);
        }
    }
}

/// Persisted media item (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct MediaItem {
    pub library_id: i64,
    pub title: String,
    pub media_type: VlcMlMediaType,
    pub media_sub_type: VlcMlMediaSubType,
    pub duration: VlcTick,
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub group_id: i64,
    pub show_episode: Option<ShowEpisodeInfo>,
    pub movie: Option<Movie>,
    pub files: Vec<MediaLibraryFile>,
    pub input_item: InputItem,
    pub rating: i32,
    pub favorited: bool,
    pub last_playback_rate: f32,
    pub last_aspect_ratio: String,
    pub last_title: i32,
    pub last_chapter: i32,
    pub last_program: i32,
    pub last_video_track: i32,
    pub last_zoom: String,
    pub last_crop: String,
    pub last_deinterlace_filter: String,
    pub last_video_filters: String,
    pub last_audio_track: i32,
    pub last_gain: f32,
    pub last_audio_delay: i64,
    pub last_subtitle_track: i32,
    pub last_subtitle_delay: i64,
}

impl MediaLibraryItem for MediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn item_kind(&self) -> LibraryItemKind {
        LibraryItemKind::MediaItem
    }
}

impl MediaItem {
    pub fn for_library_id(lib: &MediaLibrary, library_id: i64) -> Option<Self> {
        lib.get_media_item(library_id)
    }

    pub fn for_url(lib: &MediaLibrary, url: Option<&str>) -> Option<Self> {
        let mrl = url?;
        lib.get_media_item_by_url(mrl)
    }

    pub fn with_stream_url(lib: &mut MediaLibrary, url: Option<&str>) -> Option<Self> {
        let mrl = url?;
        let id = lib.create_stream_media(mrl);
        if id == 0 {
            None
        } else {
            lib.get_media_item(id)
        }
    }

    pub fn with_external_url(lib: &mut MediaLibrary, url: Option<&str>) -> Option<Self> {
        let mrl = url?;
        let id = lib.create_external_media(mrl, VlcMlMediaType::External);
        if id == 0 {
            None
        } else {
            lib.get_media_item(id)
        }
    }

    /// Serializes a slice of media items for pasteboard round-tripping.
    pub fn to_pasteboard_data(items: &[Self]) -> Vec<u8> {
        let mut out = Vec::with_capacity(16 + items.len() * 8);
        out.extend_from_slice(PASTEBOARD_MAGIC);
        out.extend_from_slice(&(items.len() as u64).to_le_bytes());
        for item in items {
            out.extend_from_slice(&item.library_id.to_le_bytes());
            out.push(item.media_type.to_u8());
            out.push(item.media_sub_type.to_u8());
        }
        out
    }

    /// Deserializes pasteboard items by validating framing and hydrating from the library.
    pub fn from_pasteboard_data(data: &[u8], lib: &MediaLibrary) -> VlcResult<Vec<Self>> {
        if data.len() < 16 || &data[..8] != PASTEBOARD_MAGIC {
            return Err(VlcError::InvalidArg("invalid pasteboard magic header".into()));
        }
        let count = u64::from_le_bytes(
            data[8..16]
                .try_into()
                .map_err(|_| VlcError::InvalidArg("truncated pasteboard count".into()))?,
        ) as usize;
        let record_len = 10;
        let expected_len = 16usize
            .checked_add(count.saturating_mul(record_len))
            .ok_or_else(|| VlcError::InvalidArg("pasteboard length overflow".into()))?;
        if data.len() != expected_len {
            return Err(VlcError::InvalidArg("pasteboard payload length mismatch".into()));
        }

        let mut decoded = Vec::with_capacity(count);
        for idx in 0..count {
            let offset = 16 + idx * record_len;
            let library_id = i64::from_le_bytes(
                data[offset..offset + 8]
                    .try_into()
                    .map_err(|_| VlcError::InvalidArg("truncated pasteboard id".into()))?,
            );
            let media_type = VlcMlMediaType::from_u8(data[offset + 8])
                .ok_or_else(|| VlcError::InvalidArg("invalid media_type tag".into()))?;
            let media_sub_type = VlcMlMediaSubType::from_u8(data[offset + 9])
                .ok_or_else(|| VlcError::InvalidArg("invalid media_sub_type tag".into()))?;
            if let Some(mut item) = lib.get_media_item(library_id) {
                item.media_type = media_type;
                item.media_sub_type = media_sub_type;
                decoded.push(item);
            }
        }
        Ok(decoded)
    }

    pub fn primary_detail_string(&self, lib: &MediaLibrary) -> String {
        if let Some(ep) = &self.show_episode {
            if let Some(show) = lib.get_show(ep.show_id) {
                return show.name;
            }
        }
        if let Some(artist) = lib.get_artist(self.artist_id) {
            return artist.name;
        }
        String::new()
    }

    pub fn secondary_detail_string(&self, lib: &MediaLibrary) -> String {
        if let Some(genre) = lib.get_genre(self.genre_id) {
            return genre.name;
        }
        String::new()
    }

    pub fn set_rating(&mut self, lib: &mut MediaLibrary, rating: i32) {
        self.rating = rating;
        lib.set_media_rating(self.library_id, rating);
    }

    pub fn set_favorite(&mut self, lib: &mut MediaLibrary, favorite: bool) -> i32 {
        let status = lib.set_media_favorite(self.library_id, favorite);
        if status == VLC_SUCCESS {
            self.favorited = favorite;
        }
        status
    }

    pub fn toggle_favorite(&mut self, lib: &mut MediaLibrary) -> i32 {
        let next = !self.favorited;
        self.set_favorite(lib, next)
    }

    pub fn set_last_playback_rate(&mut self, lib: &mut MediaLibrary, rate: f32) {
        self.last_playback_rate = rate;
        lib.update_media_prefs(self.library_id, |m| m.last_playback_rate = rate);
    }

    pub fn set_last_aspect_ratio(&mut self, lib: &mut MediaLibrary, ratio: impl Into<String>) {
        let ratio = ratio.into();
        self.last_aspect_ratio = ratio.clone();
        lib.update_media_prefs(self.library_id, |m| m.last_aspect_ratio = ratio);
    }

    pub fn set_last_title(&mut self, lib: &mut MediaLibrary, title: i32) {
        self.last_title = title;
        lib.update_media_prefs(self.library_id, |m| m.last_title = title);
    }

    pub fn set_last_chapter(&mut self, lib: &mut MediaLibrary, chapter: i32) {
        self.last_chapter = chapter;
        lib.update_media_prefs(self.library_id, |m| m.last_chapter = chapter);
    }

    pub fn set_last_program(&mut self, lib: &mut MediaLibrary, program: i32) {
        self.last_program = program;
        lib.update_media_prefs(self.library_id, |m| m.last_program = program);
    }

    pub fn set_last_video_track(&mut self, lib: &mut MediaLibrary, track: i32) {
        self.last_video_track = track;
        lib.update_media_prefs(self.library_id, |m| m.last_video_track = track);
    }

    pub fn set_last_zoom(&mut self, lib: &mut MediaLibrary, zoom: impl Into<String>) {
        let zoom = zoom.into();
        self.last_zoom = zoom.clone();
        lib.update_media_prefs(self.library_id, |m| m.last_zoom = zoom);
    }

    pub fn set_last_crop(&mut self, lib: &mut MediaLibrary, crop: impl Into<String>) {
        let crop = crop.into();
        self.last_crop = crop.clone();
        lib.update_media_prefs(self.library_id, |m| m.last_crop = crop);
    }

    pub fn set_last_deinterlace_filter(
        &mut self,
        lib: &mut MediaLibrary,
        filter: impl Into<String>,
    ) {
        let filter = filter.into();
        self.last_deinterlace_filter = filter.clone();
        lib.update_media_prefs(self.library_id, |m| m.last_deinterlace_filter = filter);
    }

    pub fn set_last_video_filters(&mut self, lib: &mut MediaLibrary, filters: impl Into<String>) {
        let filters = filters.into();
        self.last_video_filters = filters.clone();
        lib.update_media_prefs(self.library_id, |m| m.last_video_filters = filters);
    }

    pub fn set_last_audio_track(&mut self, lib: &mut MediaLibrary, track: i32) {
        self.last_audio_track = track;
        lib.update_media_prefs(self.library_id, |m| m.last_audio_track = track);
    }

    pub fn set_last_gain(&mut self, lib: &mut MediaLibrary, gain: f32) {
        self.last_gain = gain;
        lib.update_media_prefs(self.library_id, |m| m.last_gain = gain);
    }

    pub fn set_last_audio_delay(&mut self, lib: &mut MediaLibrary, delay: i64) {
        self.last_audio_delay = delay;
        lib.update_media_prefs(self.library_id, |m| m.last_audio_delay = delay);
    }

    pub fn set_last_subtitle_track(&mut self, lib: &mut MediaLibrary, track: i32) {
        self.last_subtitle_track = track;
        lib.update_media_prefs(self.library_id, |m| m.last_subtitle_track = track);
    }

    pub fn set_last_subtitle_delay(&mut self, lib: &mut MediaLibrary, delay: i64) {
        self.last_subtitle_delay = delay;
        lib.update_media_prefs(self.library_id, |m| m.last_subtitle_delay = delay);
    }

    pub fn reveal_in_finder(&self, lib: &mut MediaLibrary) {
        lib.appkit_state.did_reveal = true;
    }

    pub fn move_to_trash(&self, lib: &mut MediaLibrary) {
        for file in &self.files {
            let _ = lib.move_file_to_trash(&file.file_url);
        }
        lib.appkit_state.did_reload = true;
    }
}

/// Artist record (`VLCMediaLibraryArtist`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Artist {
    pub library_id: i64,
    pub name: String,
    pub favorited: bool,
}

impl MediaLibraryItem for Artist {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn item_kind(&self) -> LibraryItemKind {
        LibraryItemKind::Artist
    }
}

impl Artist {
    pub fn with_id(lib: &MediaLibrary, library_id: i64) -> Option<Self> {
        lib.get_artist(library_id)
    }

    pub fn artists(&self) -> Vec<Artist> {
        vec![self.clone()]
    }

    pub fn media_items(&self, lib: &MediaLibrary) -> Vec<MediaItem> {
        lib.media_items_for_artist(self.library_id)
    }

    pub fn albums(&self, lib: &MediaLibrary) -> Vec<Album> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for item in self.media_items(lib) {
            if item.album_id > 0 && seen.insert(item.album_id) {
                if let Some(album) = lib.get_album(item.album_id) {
                    out.push(album);
                }
            }
        }
        out
    }

    pub fn genres(&self, lib: &MediaLibrary) -> Vec<Genre> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for item in self.media_items(lib) {
            if item.genre_id > 0 && seen.insert(item.genre_id) {
                if let Some(genre) = lib.get_genre(item.genre_id) {
                    out.push(genre);
                }
            }
        }
        out
    }

    pub fn secondary_actionable_detail_library_item(&self, lib: &MediaLibrary) -> Option<Genre> {
        self.genres(lib).into_iter().next()
    }

    pub fn secondary_detail_string(&self, lib: &MediaLibrary) -> String {
        self.secondary_actionable_detail_library_item(lib)
            .map(|g| g.name)
            .unwrap_or_default()
    }

    pub fn enumerate_media_items_with_block<F>(&self, lib: &MediaLibrary, mut f: F)
    where
        F: FnMut(&MediaItem, &mut bool),
    {
        let mut stop = false;
        for item in &self.media_items(lib) {
            f(item, &mut stop);
            if stop {
                break;
            }
        }
    }

    pub fn iterate_media_items_with_block<F>(&self, lib: &MediaLibrary, mut f: F)
    where
        F: FnMut(&MediaItem),
    {
        for item in &self.media_items(lib) {
            f(item);
        }
    }

    pub fn set_favorite(&mut self, lib: &mut MediaLibrary, favorite: bool) -> i32 {
        let status = lib.set_artist_favorite(self.library_id, favorite);
        if status == VLC_SUCCESS {
            self.favorited = favorite;
        }
        status
    }

    pub fn toggle_favorite(&mut self, lib: &mut MediaLibrary) -> i32 {
        let next = !self.favorited;
        self.set_favorite(lib, next)
    }

    pub fn move_to_trash(&self, lib: &mut MediaLibrary) {
        for item in self.media_items(lib) {
            item.move_to_trash(lib);
        }
    }
}

/// Album record (`VLCMediaLibraryAlbum`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Album {
    pub library_id: i64,
    pub title: String,
    pub artist_id: i64,
    pub favorited: bool,
}

impl MediaLibraryItem for Album {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn item_kind(&self) -> LibraryItemKind {
        LibraryItemKind::Album
    }
}

impl Album {
    pub fn with_id(lib: &MediaLibrary, library_id: i64) -> Option<Self> {
        lib.get_album(library_id)
    }

    pub fn albums(&self) -> Vec<Album> {
        vec![self.clone()]
    }

    pub fn media_items(&self, lib: &MediaLibrary) -> Vec<MediaItem> {
        lib.media_items_for_album(self.library_id)
    }

    pub fn artists(&self, lib: &MediaLibrary) -> Vec<Artist> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for item in self.media_items(lib) {
            if item.artist_id > 0 && seen.insert(item.artist_id) {
                if let Some(artist) = lib.get_artist(item.artist_id) {
                    out.push(artist);
                }
            }
        }
        out
    }

    pub fn genres(&self, lib: &MediaLibrary) -> Vec<Genre> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for item in self.media_items(lib) {
            if item.genre_id > 0 && seen.insert(item.genre_id) {
                if let Some(genre) = lib.get_genre(item.genre_id) {
                    out.push(genre);
                }
            }
        }
        out
    }

    pub fn primary_actionable_detail_library_item(&self, lib: &MediaLibrary) -> Option<Artist> {
        lib.get_artist(self.artist_id)
    }

    pub fn secondary_actionable_detail_library_item(&self, lib: &MediaLibrary) -> Option<Genre> {
        self.genres(lib).into_iter().next()
    }

    pub fn secondary_detail_string(&self, lib: &MediaLibrary) -> String {
        self.secondary_actionable_detail_library_item(lib)
            .map(|g| g.name)
            .unwrap_or_default()
    }

    pub fn set_favorite(&mut self, lib: &mut MediaLibrary, favorite: bool) -> i32 {
        let status = lib.set_album_favorite(self.library_id, favorite);
        if status == VLC_SUCCESS {
            self.favorited = favorite;
        }
        status
    }

    pub fn toggle_favorite(&mut self, lib: &mut MediaLibrary) -> i32 {
        let next = !self.favorited;
        self.set_favorite(lib, next)
    }

    pub fn move_to_trash(&self, lib: &mut MediaLibrary) {
        for item in self.media_items(lib) {
            item.move_to_trash(lib);
        }
    }
}

/// Genre record (`VLCMediaLibraryGenre`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Genre {
    pub library_id: i64,
    pub name: String,
    pub favorited: bool,
}

impl MediaLibraryItem for Genre {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn item_kind(&self) -> LibraryItemKind {
        LibraryItemKind::Genre
    }
}

impl Genre {
    pub fn with_id(lib: &MediaLibrary, library_id: i64) -> Option<Self> {
        lib.get_genre(library_id)
    }

    pub fn genres(&self) -> Vec<Genre> {
        vec![self.clone()]
    }

    pub fn media_items(&self, lib: &MediaLibrary) -> Vec<MediaItem> {
        lib.media_items_for_genre(self.library_id)
    }

    pub fn artists(&self, lib: &MediaLibrary) -> Vec<Artist> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for item in self.media_items(lib) {
            if item.artist_id > 0 && seen.insert(item.artist_id) {
                if let Some(artist) = lib.get_artist(item.artist_id) {
                    out.push(artist);
                }
            }
        }
        out
    }

    pub fn albums(&self, lib: &MediaLibrary) -> Vec<Album> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for item in self.media_items(lib) {
            if item.album_id > 0 && seen.insert(item.album_id) {
                if let Some(album) = lib.get_album(item.album_id) {
                    out.push(album);
                }
            }
        }
        out
    }

    pub fn set_favorite(&mut self, lib: &mut MediaLibrary, favorite: bool) -> i32 {
        let status = lib.set_genre_favorite(self.library_id, favorite);
        if status == VLC_SUCCESS {
            self.favorited = favorite;
        }
        status
    }

    pub fn toggle_favorite(&mut self, lib: &mut MediaLibrary) -> i32 {
        let next = !self.favorited;
        self.set_favorite(lib, next)
    }

    pub fn move_to_trash(&self, lib: &mut MediaLibrary) {
        for item in self.media_items(lib) {
            item.move_to_trash(lib);
        }
    }
}

/// Show record (`VLCMediaLibraryShow`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Show {
    pub library_id: i64,
    pub name: String,
    pub favorited: bool,
}

impl MediaLibraryItem for Show {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn item_kind(&self) -> LibraryItemKind {
        LibraryItemKind::Show
    }
}

impl Show {
    pub fn with_library_id(lib: &MediaLibrary, library_id: i64) -> Option<Self> {
        lib.get_show(library_id)
    }

    pub fn episodes(&self, lib: &MediaLibrary) -> Vec<MediaItem> {
        lib.media_items_for_show(self.library_id)
    }

    pub fn media_items(&self, lib: &MediaLibrary) -> Vec<MediaItem> {
        self.episodes(lib)
    }

    pub fn set_favorite(&mut self, lib: &mut MediaLibrary, favorite: bool) -> i32 {
        let status = lib.set_show_favorite(self.library_id, favorite);
        if status == VLC_SUCCESS {
            self.favorited = favorite;
        }
        status
    }

    pub fn toggle_favorite(&mut self, lib: &mut MediaLibrary) -> i32 {
        let next = !self.favorited;
        self.set_favorite(lib, next)
    }

    pub fn move_to_trash(&self, lib: &mut MediaLibrary) {
        for ep in self.episodes(lib) {
            ep.move_to_trash(lib);
        }
    }
}

/// Group record (`VLCMediaLibraryGroup`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Group {
    pub library_id: i64,
    pub display_string: String,
    pub favorited: bool,
}

impl MediaLibraryItem for Group {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn item_kind(&self) -> LibraryItemKind {
        LibraryItemKind::Group
    }
}

impl Group {
    pub fn with_id(lib: &MediaLibrary, library_id: i64) -> Option<Self> {
        lib.get_group(library_id)
    }

    pub fn media_items(&self, lib: &MediaLibrary) -> Vec<MediaItem> {
        lib.media_items_for_group(self.library_id)
    }

    pub fn first_media_item(&self, lib: &MediaLibrary) -> Option<MediaItem> {
        self.media_items(lib).into_iter().next()
    }

    pub fn set_favorite(&mut self, lib: &mut MediaLibrary, favorite: bool) -> i32 {
        let status = lib.set_group_favorite(self.library_id, favorite);
        if status == VLC_SUCCESS {
            self.favorited = favorite;
        }
        status
    }

    pub fn toggle_favorite(&mut self, lib: &mut MediaLibrary) -> i32 {
        let next = !self.favorited;
        self.set_favorite(lib, next)
    }

    pub fn move_to_trash(&self, lib: &mut MediaLibrary) {
        for item in self.media_items(lib) {
            item.move_to_trash(lib);
        }
    }
}

/// Persisted playlist wrapper (`VLCMediaLibraryPlaylist`) with local media cache.
#[derive(Debug, Clone, PartialEq)]
pub struct Playlist {
    pub library_id: i64,
    pub name: String,
    pub mrl: Option<String>,
    pub favorited: bool,
    pub cached_media_items: Option<Vec<MediaItem>>,
}

impl MediaLibraryItem for Playlist {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn item_kind(&self) -> LibraryItemKind {
        LibraryItemKind::Playlist
    }
}

impl Playlist {
    pub fn for_library_id(lib: &MediaLibrary, library_id: i64) -> Option<Self> {
        lib.get_playlist(library_id)
    }

    pub fn number_of_media(&self, lib: &MediaLibrary) -> usize {
        self.media_items_readonly(lib).len()
    }

    pub fn media_items(&mut self, lib: &MediaLibrary) -> Vec<MediaItem> {
        if let Some(cached) = &self.cached_media_items {
            return cached.clone();
        }
        let items = lib.playlist_media_items(self.library_id);
        self.cached_media_items = Some(items.clone());
        items
    }

    pub fn media_items_readonly(&self, lib: &MediaLibrary) -> Vec<MediaItem> {
        if let Some(cached) = &self.cached_media_items {
            return cached.clone();
        }
        lib.playlist_media_items(self.library_id)
    }

    pub fn append_media_items(&mut self, lib: &mut MediaLibrary, items: &[MediaItem]) -> bool {
        let ids: Vec<i64> = items.iter().map(|i| i.library_id).collect();
        if lib.playlist_append(self.library_id, &ids) == VLC_SUCCESS {
            self.cached_media_items = None;
            true
        } else {
            false
        }
    }

    pub fn rename_to(&mut self, lib: &mut MediaLibrary, new_name: &str) -> bool {
        if lib.playlist_rename(self.library_id, new_name) == VLC_SUCCESS {
            self.name = new_name.to_string();
            true
        } else {
            false
        }
    }

    pub fn remove_media_items_at_positions(
        &mut self,
        lib: &mut MediaLibrary,
        positions: &[usize],
    ) -> bool {
        if positions.is_empty() {
            return true;
        }
        if lib.playlist_remove_at_positions(self.library_id, positions) == VLC_SUCCESS {
            self.cached_media_items = None;
            true
        } else {
            false
        }
    }

    pub fn set_favorite(&mut self, lib: &mut MediaLibrary, favorite: bool) -> i32 {
        let status = lib.set_playlist_favorite(self.library_id, favorite);
        if status == VLC_SUCCESS {
            self.favorited = favorite;
        }
        status
    }

    pub fn toggle_favorite(&mut self, lib: &mut MediaLibrary) -> i32 {
        let next = !self.favorited;
        self.set_favorite(lib, next)
    }

    /// Moves a file-backed playlist file to trash if present on disk, and always removes
    /// the playlist entry from the media library.
    pub fn move_to_trash(&self, lib: &mut MediaLibrary) {
        if let Some(mrl) = &self.mrl {
            if mrl.starts_with("file://") && lib.vfs_file_exists(mrl) {
                let _ = lib.move_file_to_trash(mrl);
            }
        }
        let _ = lib.playlist_delete(self.library_id);
    }
}

/// Search provider mode (`VLCLibrarySearchProvider`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SearchProviderScope {
    AudioMedia,
    AllMedia,
    Albums,
    Artists,
    Genres,
    AudioPlaylists,
    AllPlaylists,
}

/// Boxed polymorphic search result item matching `id<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Clone, PartialEq)]
pub enum SearchResultItem {
    MediaItem(MediaItem),
    Artist(Artist),
    Album(Album),
    Genre(Genre),
    Show(Show),
    Playlist(Playlist),
}

impl SearchResultItem {
    pub fn display_string(&self) -> &str {
        match self {
            Self::MediaItem(v) => v.display_string(),
            Self::Artist(v) => v.display_string(),
            Self::Album(v) => v.display_string(),
            Self::Genre(v) => v.display_string(),
            Self::Show(v) => v.display_string(),
            Self::Playlist(v) => v.display_string(),
        }
    }

    pub fn item_kind(&self) -> LibraryItemKind {
        match self {
            Self::MediaItem(_) => LibraryItemKind::MediaItem,
            Self::Artist(_) => LibraryItemKind::Artist,
            Self::Album(_) => LibraryItemKind::Album,
            Self::Genre(_) => LibraryItemKind::Genre,
            Self::Show(_) => LibraryItemKind::Show,
            Self::Playlist(_) => LibraryItemKind::Playlist,
        }
    }
}

/// Search provider instance (`VLCLibrarySearchProvider`).
#[derive(Debug, Clone)]
pub struct SearchProvider {
    pub scope: SearchProviderScope,
    pub results: Vec<SearchResultItem>,
}

impl SearchProvider {
    pub fn new(scope: SearchProviderScope) -> Self {
        Self {
            scope,
            results: Vec::new(),
        }
    }

    pub fn audio_providers() -> Vec<Self> {
        vec![
            Self::new(SearchProviderScope::AudioMedia),
            Self::new(SearchProviderScope::Albums),
            Self::new(SearchProviderScope::Artists),
            Self::new(SearchProviderScope::Genres),
            Self::new(SearchProviderScope::AudioPlaylists),
        ]
    }

    pub fn default_providers() -> Vec<Self> {
        vec![
            Self::new(SearchProviderScope::AllMedia),
            Self::new(SearchProviderScope::Albums),
            Self::new(SearchProviderScope::Artists),
            Self::new(SearchProviderScope::Genres),
            Self::new(SearchProviderScope::AllPlaylists),
        ]
    }

    pub fn search_for_string(&mut self, lib: &MediaLibrary, pattern: &str) {
        let needle = pattern.to_lowercase();
        let mut out = Vec::new();
        match self.scope {
            SearchProviderScope::AudioMedia => {
                for item in lib.media_items.values() {
                    if item.media_type == VlcMlMediaType::Audio
                        && item.title.to_lowercase().contains(&needle)
                    {
                        out.push(SearchResultItem::MediaItem(item.clone()));
                    }
                }
            }
            SearchProviderScope::AllMedia => {
                for item in lib.media_items.values() {
                    if item.title.to_lowercase().contains(&needle) {
                        out.push(SearchResultItem::MediaItem(item.clone()));
                    }
                }
            }
            SearchProviderScope::Albums => {
                for album in lib.albums.values() {
                    if album.title.to_lowercase().contains(&needle) {
                        out.push(SearchResultItem::Album(album.clone()));
                    }
                }
            }
            SearchProviderScope::Artists => {
                for artist in lib.artists.values() {
                    if artist.name.to_lowercase().contains(&needle) {
                        out.push(SearchResultItem::Artist(artist.clone()));
                    }
                }
            }
            SearchProviderScope::Genres => {
                for genre in lib.genres.values() {
                    if genre.name.to_lowercase().contains(&needle) {
                        out.push(SearchResultItem::Genre(genre.clone()));
                    }
                }
            }
            SearchProviderScope::AudioPlaylists => {
                for stored in lib.playlists.values() {
                    let pl = &stored.playlist;
                    if !pl.name.to_lowercase().contains(&needle) {
                        continue;
                    }
                    let items = lib.playlist_media_items(pl.library_id);
                    let is_audio_only = !items.is_empty()
                        && items
                            .iter()
                            .all(|m| m.media_type == VlcMlMediaType::Audio);
                    if is_audio_only {
                        out.push(SearchResultItem::Playlist(pl.clone()));
                    }
                }
            }
            SearchProviderScope::AllPlaylists => {
                for stored in lib.playlists.values() {
                    let pl = &stored.playlist;
                    if pl.name.to_lowercase().contains(&needle) {
                        out.push(SearchResultItem::Playlist(pl.clone()));
                    }
                }
            }
        }
        self.results = out;
    }
}

/// Virtual trash state (`VLCLibraryDataTypesTest*Trash*`).
#[derive(Debug, Clone, Default)]
pub struct TrashState {
    pub should_fail: bool,
    pub trashed_source_urls: Vec<String>,
    pub trash_destination_urls: Vec<String>,
}

impl TrashState {
    pub fn reset(&mut self) {
        self.should_fail = false;
        self.trashed_source_urls.clear();
        self.trash_destination_urls.clear();
    }
}

/// Mocked AppKit UI state (`VLCInputItemTest*`).
#[derive(Debug, Clone, Default)]
pub struct AppKitTestState {
    pub did_reload: bool,
    pub did_reveal: bool,
}

impl AppKitTestState {
    pub fn reset(&mut self) {
        self.did_reload = false;
        self.did_reveal = false;
    }
}

#[derive(Debug, Clone)]
struct StoredPlaylist {
    playlist: Playlist,
    media_ids: Vec<i64>,
}

/// Deterministic in-memory `vlc_medialibrary_t` + VFS backing the integration tests.
#[derive(Debug, Clone)]
pub struct MediaLibrary {
    pub started: bool,
    next_id: i64,
    pub integration_media_id: i64,
    pub factory_audio_id: Option<i64>,
    pub factory_video_id: Option<i64>,
    pub factory_movie_id: Option<i64>,
    pub factory_album_id: Option<i64>,
    pub factory_artist_id: Option<i64>,
    pub factory_genre_id: Option<i64>,
    pub factory_show_id: Option<i64>,
    pub factory_group_id: Option<i64>,
    pub media_items: BTreeMap<i64, MediaItem>,
    pub artists: BTreeMap<i64, Artist>,
    pub albums: BTreeMap<i64, Album>,
    pub genres: BTreeMap<i64, Genre>,
    pub shows: BTreeMap<i64, Show>,
    pub groups: BTreeMap<i64, Group>,
    playlists: BTreeMap<i64, StoredPlaylist>,
    vfs_files: HashSet<String>,
    pub trash_state: TrashState,
    pub appkit_state: AppKitTestState,
}

impl Default for MediaLibrary {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaLibrary {
    pub fn new() -> Self {
        Self {
            started: false,
            next_id: 100,
            integration_media_id: 0,
            factory_audio_id: None,
            factory_video_id: None,
            factory_movie_id: None,
            factory_album_id: None,
            factory_artist_id: None,
            factory_genre_id: None,
            factory_show_id: None,
            factory_group_id: None,
            media_items: BTreeMap::new(),
            artists: BTreeMap::new(),
            albums: BTreeMap::new(),
            genres: BTreeMap::new(),
            shows: BTreeMap::new(),
            groups: BTreeMap::new(),
            playlists: BTreeMap::new(),
            vfs_files: HashSet::new(),
            trash_state: TrashState::default(),
            appkit_state: AppKitTestState::default(),
        }
    }

    fn alloc_id(&mut self) -> i64 {
        self.next_id += 1;
        self.next_id
    }

    fn normalize_file_key(url_or_path: &str) -> String {
        url_or_path
            .strip_prefix("file://")
            .unwrap_or(url_or_path)
            .to_string()
    }

    pub fn vfs_create_file(&mut self, url_or_path: &str) {
        self.vfs_files.insert(Self::normalize_file_key(url_or_path));
    }

    pub fn vfs_remove_file(&mut self, url_or_path: &str) {
        self.vfs_files.remove(&Self::normalize_file_key(url_or_path));
    }

    pub fn vfs_file_exists(&self, url_or_path: &str) -> bool {
        self.vfs_files
            .contains(&Self::normalize_file_key(url_or_path))
    }

    pub fn move_file_to_trash(&mut self, file_url: &str) -> VlcResult<String> {
        self.trash_state
            .trashed_source_urls
            .push(file_url.to_string());
        if self.trash_state.should_fail {
            return Err(VlcError::Io("simulated trash failure".into()));
        }
        let src_key = Self::normalize_file_key(file_url);
        self.vfs_files.remove(&src_key);
        let filename = src_key.rsplit('/').next().unwrap_or("trashed");
        let dest_path = format!("/Trash/{filename}");
        let dest_url = format!("file://{dest_path}");
        self.vfs_files.insert(dest_path);
        self.trash_state
            .trash_destination_urls
            .push(dest_url.clone());
        Ok(dest_url)
    }

    /// Starts the integration media library and seeds baseline entities.
    pub fn start(&mut self) -> bool {
        *self = Self::new();
        self.started = true;

        self.artists.insert(
            UNKNOWN_ARTIST_ID,
            Artist {
                library_id: UNKNOWN_ARTIST_ID,
                name: "Unknown Artist".to_string(),
                favorited: false,
            },
        );
        self.artists.insert(
            VARIOUS_ARTISTS_ID,
            Artist {
                library_id: VARIOUS_ARTISTS_ID,
                name: "Various Artist".to_string(),
                favorited: false,
            },
        );
        self.shows.insert(
            UNKNOWN_SHOW_ID,
            Show {
                library_id: UNKNOWN_SHOW_ID,
                name: String::new(),
                favorited: false,
            },
        );

        let id = self.create_external_media(INTEGRATION_MEDIA_MRL, VlcMlMediaType::External);
        self.integration_media_id = id;
        id > 0
    }

    pub fn stop(&mut self) {
        self.started = false;
    }

    pub fn prepare_factory_fixtures(&mut self) -> bool {
        if self.factory_audio_id.is_some()
            && self.factory_video_id.is_some()
            && self.factory_show_id.is_some()
            && self.factory_group_id.is_some()
        {
            return true;
        }

        let artist_id = self.alloc_id();
        self.artists.insert(
            artist_id,
            Artist {
                library_id: artist_id,
                name: "Factory Artist".to_string(),
                favorited: false,
            },
        );
        self.factory_artist_id = Some(artist_id);

        let album_id = self.alloc_id();
        self.albums.insert(
            album_id,
            Album {
                library_id: album_id,
                title: "Factory Album".to_string(),
                artist_id,
                favorited: false,
            },
        );
        self.factory_album_id = Some(album_id);

        let genre_id = self.alloc_id();
        self.genres.insert(
            genre_id,
            Genre {
                library_id: genre_id,
                name: "Rock".to_string(),
                favorited: false,
            },
        );
        self.factory_genre_id = Some(genre_id);

        let show_id = self.alloc_id();
        self.shows.insert(
            show_id,
            Show {
                library_id: show_id,
                name: "Factory Show".to_string(),
                favorited: false,
            },
        );
        self.factory_show_id = Some(show_id);

        let group_id = self.alloc_id();
        self.groups.insert(
            group_id,
            Group {
                library_id: group_id,
                display_string: "Factory Show S01E01".to_string(),
                favorited: false,
            },
        );
        self.factory_group_id = Some(group_id);

        let audio_path = "/tmp/vlc-integration/Factory Track.mp3";
        self.vfs_create_file(audio_path);
        let audio_id = self.alloc_id();
        let mut audio_item = Self::default_media_item(
            audio_id,
            "Factory Track",
            &format!("file://{audio_path}"),
            VlcMlMediaType::Audio,
            VlcMlMediaSubType::AlbumTrack,
        );
        audio_item.artist_id = artist_id;
        audio_item.album_id = album_id;
        audio_item.genre_id = genre_id;
        audio_item.duration = vlc_tick_from_ms(180_000);
        audio_item.files = vec![MediaLibraryFile::from_file_path(audio_path)];
        self.media_items.insert(audio_id, audio_item);
        self.factory_audio_id = Some(audio_id);

        let video_path = "/tmp/vlc-integration/Factory Show S01E01.mp4";
        self.vfs_create_file(video_path);
        let video_id = self.alloc_id();
        let mut video_item = Self::default_media_item(
            video_id,
            "Factory Show S01E01",
            &format!("file://{video_path}"),
            VlcMlMediaType::Video,
            VlcMlMediaSubType::ShowEpisode,
        );
        video_item.group_id = group_id;
        video_item.show_episode = Some(ShowEpisodeInfo {
            show_id,
            season_number: 1,
            episode_number: 1,
        });
        video_item.input_item =
            InputItem::new(format!("file://{video_path}")).with_show_name("Factory Show");
        video_item.files = vec![MediaLibraryFile::from_file_path(video_path)];
        self.media_items.insert(video_id, video_item);
        self.factory_video_id = Some(video_id);

        true
    }

    pub fn prepare_movie_fixture(&mut self) -> bool {
        if let Some(movie_id) = self.factory_movie_id {
            if self.media_items.contains_key(&movie_id) {
                return true;
            }
        }
        let movie_id = self.alloc_id();
        let movie_path = "/tmp/vlc-integration/Factory Movie.mp4";
        self.vfs_create_file(movie_path);
        let movie_info = Movie {
            library_id: movie_id,
            title: "Factory Movie".to_string(),
            summary: "Factory movie summary".to_string(),
            imdb_id: "tt1234567".to_string(),
            favorited: false,
        };
        let mut item = Self::default_media_item(
            movie_id,
            "Factory Movie",
            &format!("file://{movie_path}"),
            VlcMlMediaType::Video,
            VlcMlMediaSubType::Movie,
        );
        item.movie = Some(movie_info);
        item.files = vec![MediaLibraryFile::from_file_path(movie_path)];
        self.media_items.insert(movie_id, item);
        self.factory_movie_id = Some(movie_id);
        true
    }

    fn default_media_item(
        library_id: i64,
        title: &str,
        mrl: &str,
        media_type: VlcMlMediaType,
        media_sub_type: VlcMlMediaSubType,
    ) -> MediaItem {
        MediaItem {
            library_id,
            title: title.to_string(),
            media_type,
            media_sub_type,
            duration: VLC_TICK_INVALID,
            artist_id: 0,
            album_id: 0,
            genre_id: 0,
            group_id: 0,
            show_episode: None,
            movie: None,
            files: Vec::new(),
            input_item: InputItem::new(mrl),
            rating: 0,
            favorited: false,
            last_playback_rate: 1.0,
            last_aspect_ratio: String::new(),
            last_title: -1,
            last_chapter: -1,
            last_program: -1,
            last_video_track: -1,
            last_zoom: String::new(),
            last_crop: String::new(),
            last_deinterlace_filter: String::new(),
            last_video_filters: String::new(),
            last_audio_track: -1,
            last_gain: 1.0,
            last_audio_delay: 0,
            last_subtitle_track: -1,
            last_subtitle_delay: 0,
        }
    }

    pub fn create_external_media(&mut self, mrl: &str, media_type: VlcMlMediaType) -> i64 {
        let id = self.alloc_id();
        let item = Self::default_media_item(
            id,
            mrl,
            mrl,
            media_type,
            VlcMlMediaSubType::Unknown,
        );
        self.media_items.insert(id, item);
        id
    }

    pub fn create_stream_media(&mut self, mrl: &str) -> i64 {
        self.create_external_media(mrl, VlcMlMediaType::Stream)
    }

    pub fn remove_stream(&mut self, library_id: i64) -> i32 {
        if self.media_items.remove(&library_id).is_some() {
            for pl in self.playlists.values_mut() {
                pl.media_ids.retain(|&id| id != library_id);
            }
            VLC_SUCCESS
        } else {
            -1
        }
    }

    pub fn get_media_item(&self, library_id: i64) -> Option<MediaItem> {
        self.media_items.get(&library_id).cloned()
    }

    pub fn get_media_item_by_url(&self, mrl: &str) -> Option<MediaItem> {
        self.media_items
            .values()
            .find(|item| item.input_item.mrl == mrl)
            .cloned()
    }

    pub fn get_movie(&self, library_id: i64) -> Option<Movie> {
        let item = self.media_items.get(&library_id)?;
        let mut movie = item.movie.clone()?;
        movie.favorited = item.favorited;
        Some(movie)
    }

    pub fn get_artist(&self, library_id: i64) -> Option<Artist> {
        self.artists.get(&library_id).cloned()
    }

    pub fn get_album(&self, library_id: i64) -> Option<Album> {
        self.albums.get(&library_id).cloned()
    }

    pub fn get_genre(&self, library_id: i64) -> Option<Genre> {
        self.genres.get(&library_id).cloned()
    }

    pub fn get_show(&self, library_id: i64) -> Option<Show> {
        self.shows.get(&library_id).cloned()
    }

    pub fn get_group(&self, library_id: i64) -> Option<Group> {
        self.groups.get(&library_id).cloned()
    }

    pub fn media_items_for_artist(&self, artist_id: i64) -> Vec<MediaItem> {
        self.media_items
            .values()
            .filter(|m| m.artist_id == artist_id)
            .cloned()
            .collect()
    }

    pub fn media_items_for_album(&self, album_id: i64) -> Vec<MediaItem> {
        self.media_items
            .values()
            .filter(|m| m.album_id == album_id)
            .cloned()
            .collect()
    }

    pub fn media_items_for_genre(&self, genre_id: i64) -> Vec<MediaItem> {
        self.media_items
            .values()
            .filter(|m| m.genre_id == genre_id)
            .cloned()
            .collect()
    }

    pub fn media_items_for_show(&self, show_id: i64) -> Vec<MediaItem> {
        self.media_items
            .values()
            .filter(|m| m.show_episode.as_ref().is_some_and(|e| e.show_id == show_id))
            .cloned()
            .collect()
    }

    pub fn media_items_for_group(&self, group_id: i64) -> Vec<MediaItem> {
        self.media_items
            .values()
            .filter(|m| m.group_id == group_id)
            .cloned()
            .collect()
    }

    pub fn set_media_rating(&mut self, library_id: i64, rating: i32) {
        if let Some(m) = self.media_items.get_mut(&library_id) {
            m.rating = rating;
        }
    }

    pub fn update_media_prefs<F: FnOnce(&mut MediaItem)>(&mut self, library_id: i64, f: F) {
        if let Some(m) = self.media_items.get_mut(&library_id) {
            f(m);
        }
    }

    pub fn set_media_favorite(&mut self, library_id: i64, favorite: bool) -> i32 {
        if let Some(m) = self.media_items.get_mut(&library_id) {
            m.favorited = favorite;
            if let Some(movie) = &mut m.movie {
                movie.favorited = favorite;
            }
            VLC_SUCCESS
        } else {
            -1
        }
    }

    pub fn set_artist_favorite(&mut self, library_id: i64, favorite: bool) -> i32 {
        if let Some(a) = self.artists.get_mut(&library_id) {
            a.favorited = favorite;
            VLC_SUCCESS
        } else {
            -1
        }
    }

    pub fn set_album_favorite(&mut self, library_id: i64, favorite: bool) -> i32 {
        if let Some(a) = self.albums.get_mut(&library_id) {
            a.favorited = favorite;
            VLC_SUCCESS
        } else {
            -1
        }
    }

    pub fn set_genre_favorite(&mut self, library_id: i64, favorite: bool) -> i32 {
        if let Some(g) = self.genres.get_mut(&library_id) {
            g.favorited = favorite;
            VLC_SUCCESS
        } else {
            -1
        }
    }

    pub fn set_show_favorite(&mut self, library_id: i64, favorite: bool) -> i32 {
        if let Some(s) = self.shows.get_mut(&library_id) {
            s.favorited = favorite;
            VLC_SUCCESS
        } else {
            -1
        }
    }

    pub fn set_group_favorite(&mut self, library_id: i64, favorite: bool) -> i32 {
        if let Some(g) = self.groups.get_mut(&library_id) {
            g.favorited = favorite;
            VLC_SUCCESS
        } else {
            -1
        }
    }

    pub fn create_playlist(&mut self, name: &str) -> i64 {
        let id = self.alloc_id();
        let playlist = Playlist {
            library_id: id,
            name: name.to_string(),
            mrl: None,
            favorited: false,
            cached_media_items: None,
        };
        self.playlists.insert(
            id,
            StoredPlaylist {
                playlist,
                media_ids: Vec::new(),
            },
        );
        id
    }

    pub fn get_playlist(&self, library_id: i64) -> Option<Playlist> {
        self.playlists
            .get(&library_id)
            .map(|stored| stored.playlist.clone())
    }

    pub fn list_playlists(&self, _filter: VlcMlPlaylistType) -> Vec<Playlist> {
        self.playlists
            .values()
            .map(|s| s.playlist.clone())
            .collect()
    }

    pub fn playlist_media_items(&self, library_id: i64) -> Vec<MediaItem> {
        let Some(stored) = self.playlists.get(&library_id) else {
            return Vec::new();
        };
        stored
            .media_ids
            .iter()
            .filter_map(|id| self.media_items.get(id).cloned())
            .collect()
    }

    pub fn playlist_append(&mut self, library_id: i64, media_ids: &[i64]) -> i32 {
        let Some(stored) = self.playlists.get_mut(&library_id) else {
            return -1;
        };
        stored.media_ids.extend_from_slice(media_ids);
        VLC_SUCCESS
    }

    pub fn playlist_rename(&mut self, library_id: i64, new_name: &str) -> i32 {
        let Some(stored) = self.playlists.get_mut(&library_id) else {
            return -1;
        };
        stored.playlist.name = new_name.to_string();
        VLC_SUCCESS
    }

    /// Removes media entries by 0-based indices, folding consecutive/unsorted/duplicate
    /// positions safely while ignoring out-of-range indices.
    pub fn playlist_remove_at_positions(&mut self, library_id: i64, positions: &[usize]) -> i32 {
        let Some(stored) = self.playlists.get_mut(&library_id) else {
            return -1;
        };
        let len = stored.media_ids.len();
        let unique_sorted: BTreeSet<usize> =
            positions.iter().copied().filter(|&p| p < len).collect();
        for pos in unique_sorted.into_iter().rev() {
            stored.media_ids.remove(pos);
        }
        VLC_SUCCESS
    }

    pub fn set_playlist_favorite(&mut self, library_id: i64, favorite: bool) -> i32 {
        if let Some(stored) = self.playlists.get_mut(&library_id) {
            stored.playlist.favorited = favorite;
            VLC_SUCCESS
        } else {
            -1
        }
    }

    pub fn playlist_delete(&mut self, library_id: i64) -> i32 {
        if self.playlists.remove(&library_id).is_some() {
            VLC_SUCCESS
        } else {
            -1
        }
    }
}

/// Ported integration test suite matching `VLCLibraryDataTypesIntegrationTest`.
#[derive(Debug)]
pub struct VlcLibraryDataTypesIntegrationTest {
    pub lib: MediaLibrary,
}

impl Default for VlcLibraryDataTypesIntegrationTest {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryDataTypesIntegrationTest {
    pub fn new() -> Self {
        let mut suite = Self {
            lib: MediaLibrary::new(),
        };
        assert!(suite.lib.start());
        suite
    }

    pub fn tear_down(&mut self) {
        self.lib.trash_state.reset();
        self.lib.appkit_state.reset();
    }

    pub fn file_urls_for_media_items(&self, media_items: &[MediaItem]) -> Vec<String> {
        let mut urls = Vec::new();
        for item in media_items {
            for file in &item.files {
                urls.push(file.file_url.clone());
            }
        }
        urls
    }

    pub fn assert_media_items_are_trashed(&self, media_items: &[MediaItem]) {
        let expected_urls = self.file_urls_for_media_items(media_items);
        assert!(!expected_urls.is_empty());
        let expected_set: HashSet<&String> = expected_urls.iter().collect();
        let trashed_set: HashSet<&String> =
            self.lib.trash_state.trashed_source_urls.iter().collect();
        assert_eq!(trashed_set, expected_set);

        for url in &expected_urls {
            assert!(!self.lib.vfs_file_exists(url));
        }

        let dest_urls = &self.lib.trash_state.trash_destination_urls;
        assert_eq!(dest_urls.len(), expected_urls.len());
        for url in dest_urls {
            assert!(self.lib.vfs_file_exists(url));
        }
    }

    pub fn integration_media_item(&self) -> MediaItem {
        MediaItem::for_library_id(&self.lib, self.lib.integration_media_id)
            .expect("integration media item must exist")
    }

    pub fn integration_playlist(&mut self) -> Playlist {
        let playlist_id = self.lib.create_playlist("Integration Playlist");
        assert_ne!(playlist_id, 0);
        Playlist::for_library_id(&self.lib, playlist_id).expect("playlist must resolve")
    }

    pub fn playlist_with_library_id_and_mrl(
        &self,
        library_id: i64,
        mrl: &str,
    ) -> Option<Playlist> {
        let playlists = self.lib.list_playlists(VlcMlPlaylistType::All);
        playlists.into_iter().find_map(|mut p| {
            if p.library_id == library_id {
                p.mrl = Some(mrl.to_string());
                Some(p)
            } else {
                None
            }
        })
    }

    pub fn factory_audio_track(&mut self) -> MediaItem {
        assert!(self.lib.prepare_factory_fixtures());
        let id = self.lib.factory_audio_id.expect("audio fixture id");
        MediaItem::for_library_id(&self.lib, id).expect("audio track")
    }

    pub fn factory_video_episode(&mut self) -> MediaItem {
        assert!(self.lib.prepare_factory_fixtures());
        let id = self.lib.factory_video_id.expect("video fixture id");
        MediaItem::for_library_id(&self.lib, id).expect("video episode")
    }

    pub fn factory_movie(&mut self) -> Movie {
        assert!(self.lib.prepare_movie_fixture());
        let id = self.lib.factory_movie_id.expect("movie fixture id");
        Movie::for_library_id(&self.lib, id).expect("movie fixture")
    }

    pub fn factory_album(&mut self) -> Album {
        let track = self.factory_audio_track();
        Album::with_id(&self.lib, track.album_id).expect("factory album")
    }

    pub fn factory_genre(&mut self) -> Genre {
        let track = self.factory_audio_track();
        Genre::with_id(&self.lib, track.genre_id).expect("factory genre")
    }

    pub fn factory_artist(&mut self) -> Artist {
        let track = self.factory_audio_track();
        Artist::with_id(&self.lib, track.artist_id).expect("factory artist")
    }

    pub fn factory_show(&mut self) -> Show {
        assert!(self.lib.prepare_factory_fixtures());
        let id = self.lib.factory_show_id.expect("show fixture id");
        Show::with_library_id(&self.lib, id).expect("factory show")
    }

    pub fn factory_group(&mut self) -> Group {
        assert!(self.lib.prepare_factory_fixtures());
        let id = self.lib.factory_group_id.expect("group fixture id");
        Group::with_id(&self.lib, id).expect("factory group")
    }

    pub fn search_results_from_providers(
        &self,
        mut providers: Vec<SearchProvider>,
        pattern: &str,
    ) -> Vec<SearchResultItem> {
        let mut results = Vec::new();
        for provider in &mut providers {
            provider.search_for_string(&self.lib, pattern);
            results.extend(provider.results.clone());
        }
        results
    }

    pub fn create_search_playlist(&mut self, name: &str, media_ids: &[i64]) -> i64 {
        let playlist_id = self.lib.create_playlist(name);
        if playlist_id == 0 {
            return 0;
        }
        if self.lib.playlist_append(playlist_id, media_ids) == VLC_SUCCESS {
            playlist_id
        } else {
            0
        }
    }

    pub fn test_audio_search_excludes_video_and_mixed_playlists(&mut self) {
        let audio_id = self.factory_audio_track().library_id;
        let video_id = self.factory_video_episode().library_id;
        let audio_playlist_id = self.create_search_playlist("Factory Audio Playlist", &[audio_id]);
        let mixed_playlist_id =
            self.create_search_playlist("Factory Mixed Playlist", &[audio_id, video_id]);
        assert!(audio_playlist_id > 0);
        assert!(mixed_playlist_id > 0);

        let audio_results =
            self.search_results_from_providers(SearchProvider::audio_providers(), "Factory");
        let audio_titles: HashSet<&str> =
            audio_results.iter().map(|r| r.display_string()).collect();
        assert!(audio_titles.contains("Factory Track"));
        assert!(audio_titles.contains("Factory Album"));
        assert!(audio_titles.contains("Factory Artist"));
        assert!(audio_titles.contains("Factory Audio Playlist"));
        assert!(!audio_titles.contains("Factory Mixed Playlist"));
        for item in &audio_results {
            assert_ne!(item.item_kind(), LibraryItemKind::Group);
            if let SearchResultItem::MediaItem(media) = item {
                assert_eq!(media.media_type, VlcMlMediaType::Audio);
            }
        }

        let genre_results =
            self.search_results_from_providers(SearchProvider::audio_providers(), "Rock");
        assert!(genre_results.iter().any(|r| r.display_string() == "Rock"));

        let default_results =
            self.search_results_from_providers(SearchProvider::default_providers(), "Factory");
        assert!(default_results
            .iter()
            .any(|r| r.display_string() == "Factory Mixed Playlist"));
        for item in &default_results {
            assert_ne!(item.item_kind(), LibraryItemKind::Group);
        }
        assert!(default_results.iter().any(|item| {
            matches!(
                item,
                SearchResultItem::MediaItem(m) if m.media_type == VlcMlMediaType::Video
            )
        }));

        self.lib.playlist_delete(audio_playlist_id);
        self.lib.playlist_delete(mixed_playlist_id);
    }

    pub fn test_media_item_and_entity_factories(&mut self) {
        let item = self.integration_media_item();
        assert_eq!(item.library_id, self.lib.integration_media_id);
        assert_eq!(item.input_item.mrl, INTEGRATION_MEDIA_MRL);

        let data = MediaItem::to_pasteboard_data(std::slice::from_ref(&item));
        let decoded = MediaItem::from_pasteboard_data(&data, &self.lib).expect("decode pasteboard");
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].library_id, item.library_id);

        assert!(MediaItem::for_library_id(&self.lib, i64::MAX).is_none());
        let by_url = MediaItem::for_url(&self.lib, Some(INTEGRATION_MEDIA_MRL))
            .expect("resolve by integration url");
        assert_eq!(by_url.library_id, self.lib.integration_media_id);
        assert!(MediaItem::for_url(&self.lib, Some("mock://macosx-datatypes-unknown")).is_none());
        assert!(MediaItem::for_url(&self.lib, None).is_none());

        assert!(Artist::with_id(&self.lib, i64::MAX).is_none());
        let unknown_artist = Artist::with_id(&self.lib, UNKNOWN_ARTIST_ID).expect("unknown artist");
        assert_eq!(unknown_artist.name, "Unknown Artist");
        let various_artist =
            Artist::with_id(&self.lib, VARIOUS_ARTISTS_ID).expect("various artists");
        assert_eq!(various_artist.name, "Various Artist");

        let track = self.factory_audio_track();
        assert!(Album::with_id(&self.lib, i64::MAX).is_none());
        let album = Album::with_id(&self.lib, track.album_id).expect("album");
        assert_eq!(album.title, "Factory Album");

        assert!(Genre::with_id(&self.lib, i64::MAX).is_none());
        let genre = Genre::with_id(&self.lib, track.genre_id).expect("genre");
        assert_eq!(genre.name, "Rock");

        assert!(Show::with_library_id(&self.lib, i64::MAX).is_none());
        let unknown_show = Show::with_library_id(&self.lib, UNKNOWN_SHOW_ID).expect("unknown show");
        assert_eq!(unknown_show.name, "");
        let show = self.factory_show();
        assert_eq!(show.name, "Factory Show");

        assert!(Group::with_id(&self.lib, i64::MAX).is_none());
        let group = self.factory_group();
        assert_eq!(group.display_string, "Factory Show S01E01");

        assert!(Playlist::for_library_id(&self.lib, i64::MAX).is_none());
    }

    pub fn test_entity_relationships_and_detail_strings(&mut self) {
        let track = self.factory_audio_track();
        let artist = self.factory_artist();
        let album = self.factory_album();
        let genre = self.factory_genre();
        let episode = self.factory_video_episode();
        let show = self.factory_show();
        let group = self.factory_group();
        let movie = self.factory_movie();

        assert_eq!(artist.artists().len(), 1);
        assert_eq!(artist.artists()[0].library_id, artist.library_id);
        assert_eq!(artist.albums(&self.lib)[0].library_id, track.album_id);
        assert_eq!(artist.genres(&self.lib)[0].library_id, track.genre_id);
        assert_eq!(artist.media_items(&self.lib)[0].library_id, track.library_id);
        assert_eq!(
            artist
                .secondary_actionable_detail_library_item(&self.lib)
                .unwrap()
                .library_id,
            track.genre_id
        );
        assert_eq!(artist.secondary_detail_string(&self.lib), "Rock");

        let mut enum_count = 0usize;
        let mut enum_id = 0i64;
        artist.enumerate_media_items_with_block(&self.lib, |item, _stop| {
            enum_count += 1;
            enum_id = item.library_id;
        });
        assert_eq!(enum_count, 1);
        assert_ne!(enum_id, 0);

        let mut iter_count = 0usize;
        artist.iterate_media_items_with_block(&self.lib, |item| {
            assert_eq!(item.library_id, track.library_id);
            iter_count += 1;
        });
        assert_eq!(iter_count, 1);

        assert_eq!(album.artists(&self.lib)[0].library_id, track.artist_id);
        assert_eq!(album.albums()[0].library_id, album.library_id);
        assert_eq!(album.genres(&self.lib)[0].library_id, track.genre_id);
        assert_eq!(album.media_items(&self.lib)[0].library_id, track.library_id);
        assert_eq!(
            album
                .primary_actionable_detail_library_item(&self.lib)
                .unwrap()
                .library_id,
            album.artist_id
        );
        assert_eq!(
            album
                .secondary_actionable_detail_library_item(&self.lib)
                .unwrap()
                .library_id,
            track.genre_id
        );
        assert_eq!(album.secondary_detail_string(&self.lib), "Rock");
        assert_eq!(track.secondary_detail_string(&self.lib), "Rock");

        assert_eq!(genre.artists(&self.lib)[0].library_id, track.artist_id);
        assert_eq!(genre.albums(&self.lib)[0].library_id, track.album_id);
        assert_eq!(genre.genres()[0].library_id, genre.library_id);
        assert_eq!(genre.media_items(&self.lib)[0].library_id, track.library_id);

        let episodes = show.episodes(&self.lib);
        assert_eq!(episodes.len(), 1);
        assert_eq!(episodes[0].library_id, episode.library_id);
        assert_eq!(
            episodes[0].show_episode.as_ref().unwrap().season_number,
            episode.show_episode.as_ref().unwrap().season_number
        );
        assert_eq!(show.media_items(&self.lib).len(), episodes.len());
        assert_eq!(episode.primary_detail_string(&self.lib), "Factory Show");
        assert_eq!(
            episode.input_item.show_name.as_deref(),
            Some("Factory Show")
        );

        assert_eq!(group.media_items(&self.lib)[0].library_id, episode.library_id);
        assert_eq!(
            group.first_media_item(&self.lib).unwrap().library_id,
            group.media_items(&self.lib)[0].library_id
        );

        let movie_items = movie.media_items(&self.lib);
        assert_eq!(movie_items.len(), 1);
        assert_eq!(movie_items[0].library_id, movie.library_id);
        assert_eq!(movie_items[0].input_item.scheme(), Some("file"));
        assert_eq!(
            movie_items[0].input_item.last_path_component(),
            "Factory Movie.mp4"
        );
        assert!(self.lib.vfs_file_exists(&movie_items[0].input_item.mrl));
        assert_eq!(movie_items[0].media_sub_type, VlcMlMediaSubType::Movie);
        assert_eq!(movie_items[0].movie.as_ref().unwrap().library_id, movie.library_id);
        assert_eq!(movie.summary, "Factory movie summary");
        assert_eq!(movie.imdb_id, "tt1234567");
        assert_eq!(
            movie.first_media_item(&self.lib).unwrap().library_id,
            movie_items[0].library_id
        );
    }

    pub fn test_stream_external_rating_favorites_and_preferences(&mut self) {
        assert!(MediaItem::with_stream_url(&mut self.lib, None).is_none());
        let stream_url = "mock://macosx-datatypes-stream";
        let stream = MediaItem::with_stream_url(&mut self.lib, Some(stream_url)).expect("stream");
        assert!(stream.library_id > 0);
        let refreshed_stream =
            MediaItem::for_library_id(&self.lib, stream.library_id).expect("refreshed stream");
        assert_eq!(refreshed_stream.input_item.mrl, stream_url);
        assert_eq!(self.lib.remove_stream(stream.library_id), VLC_SUCCESS);

        assert!(MediaItem::with_external_url(&mut self.lib, None).is_none());
        let ext_url = "mock://macosx-datatypes-external-url";
        let ext = MediaItem::with_external_url(&mut self.lib, Some(ext_url)).expect("external");
        assert!(ext.library_id > 0);
        assert_eq!(self.lib.remove_stream(ext.library_id), VLC_SUCCESS);
        assert!(MediaItem::for_library_id(&self.lib, ext.library_id).is_none());

        let mut item = self.integration_media_item();
        item.set_rating(&mut self.lib, 1);
        assert_eq!(self.integration_media_item().rating, 1);
        item.set_rating(&mut self.lib, 4);
        assert_eq!(self.integration_media_item().rating, 4);

        let second_id = self
            .lib
            .create_external_media("mock://macosx-datatypes-rating-isolation", VlcMlMediaType::External);
        let mut second = MediaItem::for_library_id(&self.lib, second_id).unwrap();
        item.set_rating(&mut self.lib, 2);
        second.set_rating(&mut self.lib, 5);
        assert_eq!(
            MediaItem::for_library_id(&self.lib, item.library_id)
                .unwrap()
                .rating,
            2
        );
        assert_eq!(
            MediaItem::for_library_id(&self.lib, second.library_id)
                .unwrap()
                .rating,
            5
        );
        self.lib.remove_stream(second_id);

        assert_eq!(item.set_favorite(&mut self.lib, true), VLC_SUCCESS);
        assert!(self.integration_media_item().favorited);
        assert_eq!(item.toggle_favorite(&mut self.lib), VLC_SUCCESS);
        assert!(!self.integration_media_item().favorited);
        assert_eq!(item.toggle_favorite(&mut self.lib), VLC_SUCCESS);
        assert!(self.integration_media_item().favorited);

        let mut movie = self.factory_movie();
        assert_eq!(movie.set_favorite(&mut self.lib, true), VLC_SUCCESS);
        assert!(self.factory_movie().favorited);
        assert_eq!(movie.toggle_favorite(&mut self.lib), VLC_SUCCESS);
        assert!(!self.factory_movie().favorited);

        let mut artist = self.factory_artist();
        assert_eq!(artist.set_favorite(&mut self.lib, true), VLC_SUCCESS);
        assert!(Artist::with_id(&self.lib, artist.library_id).unwrap().favorited);
        assert_eq!(artist.toggle_favorite(&mut self.lib), VLC_SUCCESS);
        assert!(!Artist::with_id(&self.lib, artist.library_id).unwrap().favorited);

        let mut album = self.factory_album();
        assert_eq!(album.set_favorite(&mut self.lib, true), VLC_SUCCESS);
        assert!(Album::with_id(&self.lib, album.library_id).unwrap().favorited);
        assert_eq!(album.toggle_favorite(&mut self.lib), VLC_SUCCESS);
        assert!(!Album::with_id(&self.lib, album.library_id).unwrap().favorited);

        let mut genre = self.factory_genre();
        assert_eq!(genre.set_favorite(&mut self.lib, true), VLC_SUCCESS);
        assert!(Genre::with_id(&self.lib, genre.library_id).unwrap().favorited);
        assert_eq!(genre.toggle_favorite(&mut self.lib), VLC_SUCCESS);
        assert!(!Genre::with_id(&self.lib, genre.library_id).unwrap().favorited);

        let mut show = self.factory_show();
        assert_eq!(show.set_favorite(&mut self.lib, true), VLC_SUCCESS);
        assert!(Show::with_library_id(&self.lib, show.library_id).unwrap().favorited);
        assert_eq!(show.toggle_favorite(&mut self.lib), VLC_SUCCESS);
        assert!(!Show::with_library_id(&self.lib, show.library_id).unwrap().favorited);

        let mut group = self.factory_group();
        assert_eq!(group.set_favorite(&mut self.lib, true), VLC_SUCCESS);
        assert!(Group::with_id(&self.lib, group.library_id).unwrap().favorited);
        assert_eq!(group.toggle_favorite(&mut self.lib), VLC_SUCCESS);
        assert!(!Group::with_id(&self.lib, group.library_id).unwrap().favorited);

        item.set_last_playback_rate(&mut self.lib, 0.75);
        item.set_last_aspect_ratio(&mut self.lib, "16:9");
        item.set_last_title(&mut self.lib, 8);
        item.set_last_chapter(&mut self.lib, 11);
        item.set_last_program(&mut self.lib, 5);
        item.set_last_video_track(&mut self.lib, 9);
        item.set_last_zoom(&mut self.lib, "2.0");
        item.set_last_crop(&mut self.lib, "4:3");
        item.set_last_deinterlace_filter(&mut self.lib, "bwdif");
        item.set_last_video_filters(&mut self.lib, "grayscale");
        item.set_last_audio_track(&mut self.lib, 8);
        item.set_last_gain(&mut self.lib, 0.75);
        item.set_last_audio_delay(&mut self.lib, -240);
        item.set_last_subtitle_track(&mut self.lib, 10);
        item.set_last_subtitle_delay(&mut self.lib, 160);

        let refreshed = self.integration_media_item();
        assert!((refreshed.last_playback_rate - 0.75).abs() < 0.001);
        assert_eq!(refreshed.last_aspect_ratio, "16:9");
        assert_eq!(refreshed.last_title, 8);
        assert_eq!(refreshed.last_chapter, 11);
        assert_eq!(refreshed.last_program, 5);
        assert_eq!(refreshed.last_video_track, 9);
        assert_eq!(refreshed.last_zoom, "2.0");
        assert_eq!(refreshed.last_crop, "4:3");
        assert_eq!(refreshed.last_deinterlace_filter, "bwdif");
        assert_eq!(refreshed.last_video_filters, "grayscale");
        assert_eq!(refreshed.last_audio_track, 8);
        assert!((refreshed.last_gain - 0.75).abs() < 0.001);
        assert_eq!(refreshed.last_audio_delay, -240);
        assert_eq!(refreshed.last_subtitle_track, 10);
        assert_eq!(refreshed.last_subtitle_delay, 160);
    }

    pub fn test_playlist_lifecycle_and_trash_edge_cases(&mut self) {
        let mut playlist = self.integration_playlist();
        let first = self.integration_media_item();
        assert_eq!(playlist.media_items(&self.lib).len(), 0);

        assert!(playlist.append_media_items(&mut self.lib, std::slice::from_ref(&first)));
        assert_eq!(playlist.media_items(&self.lib).len(), 1);
        assert_eq!(playlist.number_of_media(&self.lib), 1);

        assert!(playlist.rename_to(&mut self.lib, "Renamed Integration Playlist"));
        assert_eq!(
            Playlist::for_library_id(&self.lib, playlist.library_id)
                .unwrap()
                .display_string(),
            "Renamed Integration Playlist"
        );

        assert_eq!(playlist.set_favorite(&mut self.lib, true), VLC_SUCCESS);
        assert!(Playlist::for_library_id(&self.lib, playlist.library_id).unwrap().favorited);
        assert_eq!(playlist.toggle_favorite(&mut self.lib), VLC_SUCCESS);
        assert!(!Playlist::for_library_id(&self.lib, playlist.library_id).unwrap().favorited);

        let id2 = self
            .lib
            .create_external_media("mock://macosx-datatypes-removal-2", VlcMlMediaType::External);
        let id3 = self
            .lib
            .create_external_media("mock://macosx-datatypes-removal-3", VlcMlMediaType::External);
        let id4 = self
            .lib
            .create_external_media("mock://macosx-datatypes-removal-4", VlcMlMediaType::External);
        let second = MediaItem::for_library_id(&self.lib, id2).unwrap();
        let third = MediaItem::for_library_id(&self.lib, id3).unwrap();
        let fourth = MediaItem::for_library_id(&self.lib, id4).unwrap();

        assert!(playlist.append_media_items(&mut self.lib, &[second, third, fourth]));
        assert_eq!(playlist.media_items(&self.lib).len(), 4);

        // No positions leaves unchanged
        playlist.remove_media_items_at_positions(&mut self.lib, &[]);
        assert_eq!(playlist.media_items(&self.lib).len(), 4);

        // Out of range ignored
        playlist.remove_media_items_at_positions(&mut self.lib, &[99]);
        assert_eq!(playlist.media_items(&self.lib).len(), 4);

        // Unsorted non-contiguous removal [3, 1] leaves [first, third]
        playlist.remove_media_items_at_positions(&mut self.lib, &[3, 1]);
        let remaining = playlist.media_items(&self.lib);
        assert_eq!(remaining.len(), 2);
        assert_eq!(remaining[0].library_id, first.library_id);
        assert_eq!(remaining[1].library_id, id3);

        // Duplicate positions treated as one selection [1, 1] leaves [first]
        playlist.remove_media_items_at_positions(&mut self.lib, &[1, 1]);
        let remaining2 = playlist.media_items(&self.lib);
        assert_eq!(remaining2.len(), 1);
        assert_eq!(remaining2[0].library_id, first.library_id);

        // File-backed playlist move_to_trash failure still deletes playlist
        let failing_path = "/tmp/vlc-datatypes-failing-playlist.m3u";
        self.lib.vfs_create_file(failing_path);
        let failing_pl = self
            .playlist_with_library_id_and_mrl(playlist.library_id, &format!("file://{failing_path}"))
            .unwrap();
        self.lib.trash_state.reset();
        self.lib.trash_state.should_fail = true;
        failing_pl.move_to_trash(&mut self.lib);
        assert!(self.lib.vfs_file_exists(failing_path));
        assert!(self.lib.trash_state.trash_destination_urls.is_empty());
        assert!(Playlist::for_library_id(&self.lib, playlist.library_id).is_none());

        self.lib.vfs_remove_file(failing_path);
        self.lib.remove_stream(id2);
        self.lib.remove_stream(id3);
        self.lib.remove_stream(id4);
    }

    pub fn test_entity_move_to_trash_and_reveal(&mut self) {
        let movie = self.factory_movie();
        self.lib.appkit_state.reset();
        movie.reveal_in_finder(&mut self.lib);
        assert!(self.lib.appkit_state.did_reveal);

        let movie_items = movie.media_items(&self.lib);
        self.lib.appkit_state.reset();
        self.lib.trash_state.reset();
        movie.move_to_trash(&mut self.lib);
        self.assert_media_items_are_trashed(&movie_items);
        assert!(self.lib.appkit_state.did_reload);

        let artist = self.factory_artist();
        let artist_items = artist.media_items(&self.lib);
        self.lib.appkit_state.reset();
        self.lib.trash_state.reset();
        artist.move_to_trash(&mut self.lib);
        self.assert_media_items_are_trashed(&artist_items);
        assert!(self.lib.appkit_state.did_reload);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_factory_resolution_and_relationships() {
        let mut suite = VlcLibraryDataTypesIntegrationTest::new();
        suite.test_media_item_and_entity_factories();
        suite.test_entity_relationships_and_detail_strings();
        suite.tear_down();
    }

    #[test]
    fn test_audio_and_default_search_filtering() {
        let mut suite = VlcLibraryDataTypesIntegrationTest::new();
        suite.test_audio_search_excludes_video_and_mixed_playlists();
        suite.tear_down();
    }

    #[test]
    fn test_preferences_favorites_and_pasteboard_roundtrip() {
        let mut suite = VlcLibraryDataTypesIntegrationTest::new();
        suite.test_stream_external_rating_favorites_and_preferences();
        suite.tear_down();
    }

    #[test]
    fn test_playlist_lifecycle_and_consecutive_position_removal() {
        let mut suite = VlcLibraryDataTypesIntegrationTest::new();
        suite.test_playlist_lifecycle_and_trash_edge_cases();

        // Explicit check for consecutive position folding [1, 2]
        let mut pl = suite.integration_playlist();
        let id1 = suite.lib.integration_media_id;
        let id2 = suite
            .lib
            .create_external_media("mock://consecutive-2", VlcMlMediaType::External);
        let id3 = suite
            .lib
            .create_external_media("mock://consecutive-3", VlcMlMediaType::External);
        let id4 = suite
            .lib
            .create_external_media("mock://consecutive-4", VlcMlMediaType::External);
        let items: Vec<MediaItem> = [id1, id2, id3, id4]
            .into_iter()
            .map(|id| MediaItem::for_library_id(&suite.lib, id).unwrap())
            .collect();
        assert!(pl.append_media_items(&mut suite.lib, &items));
        pl.remove_media_items_at_positions(&mut suite.lib, &[1, 2]);
        let after = pl.media_items(&suite.lib);
        assert_eq!(after.len(), 2);
        assert_eq!(after[0].library_id, id1);
        assert_eq!(after[1].library_id, id4);
    }

    #[test]
    fn test_move_to_trash_and_pasteboard_error_paths() {
        let mut suite = VlcLibraryDataTypesIntegrationTest::new();
        suite.test_entity_move_to_trash_and_reveal();

        // Corrupt pasteboard payloads must fail cleanly without panicking.
        assert!(MediaItem::from_pasteboard_data(b"bad", &suite.lib).is_err());
        assert_eq!(
            VlcMlMediaType::Audio.to_es_category(),
            EsCategory::Audio
        );
    }
}
