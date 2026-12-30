//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlaudio.hpp`
//! (with initialization semantics from `modules/gui/qt/medialibrary/mlaudio.cpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlaudio.hpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (GNU General Public License v2 or later)

use std::collections::HashMap;
use std::fmt;
use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Sentinel invalid media library item ID (`INVALID_MLITEMID_ID` in `mlqmltypes.hpp`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Parent entity type in the VLC media library (`enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlParentType {
    #[default]
    Unknown,
    Album,
    Artist,
    Show,
    Genre,
    Group,
    Folder,
    Playlist,
}

impl VlcMlParentType {
    /// Returns the upstream C enum identifier string used by `MLItemId::toString()`.
    pub const fn as_c_name(self) -> &'static str {
        match self {
            Self::Unknown => "UNKNOWN",
            Self::Album => "VLC_ML_PARENT_ALBUM",
            Self::Artist => "VLC_ML_PARENT_ARTIST",
            Self::Show => "VLC_ML_PARENT_SHOW",
            Self::Genre => "VLC_ML_PARENT_GENRE",
            Self::Group => "VLC_ML_PARENT_GROUP",
            Self::Folder => "VLC_ML_PARENT_FOLDER",
            Self::Playlist => "VLC_ML_PARENT_PLAYLIST",
        }
    }

    /// Parses an upstream `VLC_ML_PARENT_*` identifier string.
    pub fn from_c_name(name: &str) -> Self {
        match name.trim() {
            "VLC_ML_PARENT_ALBUM" => Self::Album,
            "VLC_ML_PARENT_ARTIST" => Self::Artist,
            "VLC_ML_PARENT_SHOW" => Self::Show,
            "VLC_ML_PARENT_GENRE" => Self::Genre,
            "VLC_ML_PARENT_GROUP" => Self::Group,
            "VLC_ML_PARENT_FOLDER" => Self::Folder,
            "VLC_ML_PARENT_PLAYLIST" => Self::Playlist,
            _ => Self::Unknown,
        }
    }
}

/// Media library item identifier (`MLItemId` in `mlqmltypes.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MLItemId {
    pub id: i64,
    pub parent_type: VlcMlParentType,
}

impl Default for MLItemId {
    fn default() -> Self {
        Self {
            id: INVALID_MLITEMID_ID,
            parent_type: VlcMlParentType::Unknown,
        }
    }
}

impl Ord for MLItemId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.id
            .cmp(&other.id)
            .then_with(|| self.parent_type.as_c_name().cmp(other.parent_type.as_c_name()))
    }
}

impl PartialOrd for MLItemId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl MLItemId {
    /// Constructs a new `MLItemId`.
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    /// Returns `true` if `id != INVALID_MLITEMID_ID`.
    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    /// Returns `true` if `parent_type != VlcMlParentType::Unknown`.
    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }

    /// Parses a serialized `<TYPE> - <ID>` string produced by `Display` / `to_string()`.
    pub fn from_serialized(serialized_id: &str) -> Self {
        let mut parts = serialized_id.split('-');
        let Some(raw_type) = parts.next() else {
            return Self::default();
        };
        let Some(raw_id) = parts.next() else {
            return Self::default();
        };
        if parts.next().is_some() {
            return Self::default();
        }
        let Ok(item_id) = raw_id.trim().parse::<i64>() else {
            return Self::default();
        };
        Self::new(item_id, VlcMlParentType::from_c_name(raw_type))
    }
}

impl fmt::Display for MLItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.parent_type.as_c_name(), self.id)
    }
}

/// Media type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Media subtype (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown,
    ShowEpisode,
    Movie,
    AlbumTrack,
}

/// File role within a media library item (`vlc_ml_file_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlFileType {
    #[default]
    Unknown,
    Main,
    Part,
    Soundtrack,
    Subtitle,
    Playlist,
}

/// Thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

/// Thumbnail descriptor (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

/// File entry attached to a media item (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFile {
    pub mrl: String,
    pub size: i64,
    pub last_modification_date: i64,
    pub file_type: VlcMlFileType,
    pub external: bool,
    pub removable: bool,
    pub present: bool,
}

/// Album-track metadata on a `vlc_ml_media_t` (`album_track` union variant).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbumTrack {
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_nb: i32,
    pub disc_nb: i32,
}

/// Album record (`vlc_ml_album_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub title: String,
    pub summary: String,
    pub artist: String,
    pub artist_id: i64,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub nb_discs: u32,
    pub duration_ms: i64,
    pub year: u32,
    pub is_favorite: bool,
}

/// Artist record (`vlc_ml_artist_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlArtist {
    pub id: i64,
    pub name: String,
    pub shortbio: String,
    pub mb_id: String,
    pub nb_album: u32,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub is_favorite: bool,
}

/// Media item record (`vlc_ml_media_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub subtype: VlcMlMediaSubtype,
    pub files: Vec<VlcMlFile>,
    pub year: i32,
    /// Duration in milliseconds (`i_duration` in `vlc_ml_media_t`).
    pub duration_ms: i64,
    pub play_count: u32,
    pub progress: f64,
    pub last_played_date: i64,
    pub title: String,
    pub filename: String,
    pub small_thumbnail: VlcMlThumbnail,
    pub banner_thumbnail: VlcMlThumbnail,
    pub is_favorite: bool,
    pub is_public: bool,
    pub album_track: VlcMlAlbumTrack,
}

/// Read-only media library lookup abstraction (`vlc_medialibrary_t`).
pub trait VlcMediaLibrary {
    fn get_album(&self, id: i64) -> Option<VlcMlAlbum>;
    fn get_artist(&self, id: i64) -> Option<VlcMlArtist>;
}

/// In-memory `VlcMediaLibrary` backing store for pure-Rust callers and tests.
#[derive(Debug, Clone, Default)]
pub struct InMemoryMediaLibrary {
    pub albums: HashMap<i64, VlcMlAlbum>,
    pub artists: HashMap<i64, VlcMlArtist>,
}

impl InMemoryMediaLibrary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_album(&mut self, album: VlcMlAlbum) {
        self.albums.insert(album.id, album);
    }

    pub fn insert_artist(&mut self, artist: VlcMlArtist) {
        self.artists.insert(artist.id, artist);
    }
}

impl VlcMediaLibrary for InMemoryMediaLibrary {
    fn get_album(&self, id: i64) -> Option<VlcMlAlbum> {
        self.albums.get(&id).cloned()
    }

    fn get_artist(&self, id: i64) -> Option<VlcMlArtist> {
        self.artists.get(&id).cloned()
    }
}

/// Thumbnail state cached by `MLMedia` (`MLMedia::MLThumbnail`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MLThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

impl MLThumbnail {
    fn from_ml(thumbnail: &VlcMlThumbnail) -> Self {
        let mrl = if thumbnail.status == VlcMlThumbnailStatus::Available {
            thumbnail.mrl.clone()
        } else {
            String::new()
        };
        Self {
            mrl,
            status: thumbnail.status,
        }
    }
}

/// Base media item wrapper (`MLMedia` in `mlmedia.hpp`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MLMedia {
    id: MLItemId,
    title: String,
    file_name: String,
    small_thumbnail: MLThumbnail,
    banner_thumbnail: MLThumbnail,
    duration: VlcTick,
    progress: f64,
    play_count: u32,
    mrl: String,
    media_type: VlcMlMediaType,
    is_favorite: bool,
    last_played_date: i64,
}

impl MLMedia {
    /// Constructs an `MLMedia` from a `VlcMlMedia` record.
    pub fn from_ml_media(media: &VlcMlMedia) -> Self {
        let mrl = media
            .files
            .iter()
            .find(|f| f.file_type == VlcMlFileType::Main)
            .map(|f| f.mrl.clone())
            .unwrap_or_default();

        Self {
            id: MLItemId::new(media.id, VlcMlParentType::Unknown),
            title: media.title.clone(),
            file_name: media.filename.clone(),
            small_thumbnail: MLThumbnail::from_ml(&media.small_thumbnail),
            banner_thumbnail: MLThumbnail::from_ml(&media.banner_thumbnail),
            duration: vlc_tick_from_ms(media.duration_ms),
            progress: media.progress,
            play_count: media.play_count,
            mrl,
            media_type: media.media_type,
            is_favorite: media.is_favorite,
            last_played_date: media.last_played_date,
        }
    }

    pub const fn get_id(&self) -> MLItemId {
        self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub const fn duration(&self) -> VlcTick {
        self.duration
    }

    pub const fn progress(&self) -> f64 {
        self.progress
    }

    pub const fn play_count(&self) -> u32 {
        self.play_count
    }

    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    pub const fn media_type(&self) -> VlcMlMediaType {
        self.media_type
    }

    pub const fn is_favorite(&self) -> bool {
        self.is_favorite
    }

    pub fn set_is_favorite(&mut self, is_favorite: bool) {
        self.is_favorite = is_favorite;
    }

    pub const fn last_played_date(&self) -> i64 {
        self.last_played_date
    }

    pub fn small_cover(&self) -> (&str, VlcMlThumbnailStatus) {
        (&self.small_thumbnail.mrl, self.small_thumbnail.status)
    }

    pub fn banner_cover(&self) -> (&str, VlcMlThumbnailStatus) {
        (&self.banner_thumbnail.mrl, self.banner_thumbnail.status)
    }

    pub fn progress_time(&self) -> VlcTick {
        ((self.duration as f64) * self.progress) as VlcTick
    }

    pub const fn valid(&self) -> bool {
        self.id.id != INVALID_MLITEMID_ID
    }
}

/// Audio media item in the Qt medialibrary model (`MLAudio` in `mlaudio.hpp`).
///
/// Extends [`MLMedia`] with album, artist, track number, and disc number metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct MLAudio {
    media: MLMedia,
    album_title: String,
    artist: String,
    track_number: u32,
    disc_number: u32,
    album_id: i64,
}

impl Default for MLAudio {
    fn default() -> Self {
        Self {
            media: MLMedia::default(),
            album_title: String::new(),
            artist: String::new(),
            track_number: 0,
            disc_number: 0,
            album_id: INVALID_MLITEMID_ID,
        }
    }
}

impl Deref for MLAudio {
    type Target = MLMedia;

    fn deref(&self) -> &Self::Target {
        &self.media
    }
}

impl DerefMut for MLAudio {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.media
    }
}

impl MLAudio {
    /// Constructs an [`MLAudio`] from a `VlcMediaLibrary` handle and `VlcMlMedia` record
    /// (`MLAudio::MLAudio(vlc_medialibrary_t *_ml, const vlc_ml_media_t *_data)`).
    ///
    /// Returns [`VlcError::InvalidArg`] if `data.media_type != VlcMlMediaType::Audio`.
    pub fn new(ml: Option<&dyn VlcMediaLibrary>, data: &VlcMlMedia) -> VlcResult<Self> {
        if data.media_type != VlcMlMediaType::Audio {
            return Err(VlcError::InvalidArg(
                "MLAudio requires VlcMlMediaType::Audio".to_string(),
            ));
        }

        let media = MLMedia::from_ml_media(data);
        let track_number = data.album_track.track_nb.max(0) as u32;
        let disc_number = data.album_track.disc_nb.max(0) as u32;

        let mut album_id = INVALID_MLITEMID_ID;
        let mut album_title = String::new();
        if data.album_track.album_id != 0 {
            if let Some(library) = ml {
                if let Some(album) = library.get_album(data.album_track.album_id) {
                    album_id = album.id;
                    album_title = album.title;
                }
            }
        }

        let mut artist = String::new();
        if data.album_track.artist_id != 0 {
            if let Some(library) = ml {
                if let Some(artist_rec) = library.get_artist(data.album_track.artist_id) {
                    artist = artist_rec.name;
                }
            }
        }

        Ok(Self {
            media,
            album_title,
            artist,
            track_number,
            disc_number,
            album_id,
        })
    }

    /// Returns a reference to the base [`MLMedia`] data.
    pub const fn media(&self) -> &MLMedia {
        &self.media
    }

    /// Returns the album title (`MLAudio::getAlbumTitle()`).
    pub fn get_album_title(&self) -> &str {
        &self.album_title
    }

    /// Returns the artist name (`MLAudio::getArtist()`).
    pub fn get_artist(&self) -> &str {
        &self.artist
    }

    /// Returns the track number (`MLAudio::getTrackNumber()`).
    pub const fn get_track_number(&self) -> u32 {
        self.track_number
    }

    /// Returns the disc number (`MLAudio::getDiscNumber()`).
    pub const fn get_disc_number(&self) -> u32 {
        self.disc_number
    }

    /// Returns the album item ID (`MLAudio::getAlbumId()`).
    pub const fn get_album_id(&self) -> MLItemId {
        MLItemId::new(self.album_id, VlcMlParentType::Album)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_audio_media() -> VlcMlMedia {
        VlcMlMedia {
            id: 42,
            media_type: VlcMlMediaType::Audio,
            subtype: VlcMlMediaSubtype::AlbumTrack,
            files: vec![VlcMlFile {
                mrl: "file:///music/track01.flac".to_string(),
                file_type: VlcMlFileType::Main,
                present: true,
                ..Default::default()
            }],
            duration_ms: 215_000,
            progress: 0.5,
            play_count: 3,
            title: "Opening Theme".to_string(),
            filename: "track01.flac".to_string(),
            album_track: VlcMlAlbumTrack {
                artist_id: 7,
                album_id: 11,
                genre_id: 2,
                track_nb: 5,
                disc_nb: 2,
            },
            ..Default::default()
        }
    }

    #[test]
    fn constructs_ml_audio_with_album_and_artist_lookup() {
        let mut lib = InMemoryMediaLibrary::new();
        lib.insert_album(VlcMlAlbum {
            id: 11,
            title: "Soundtrack Vol. 1".to_string(),
            ..Default::default()
        });
        lib.insert_artist(VlcMlArtist {
            id: 7,
            name: "VLC Orchestra".to_string(),
            ..Default::default()
        });

        let raw = sample_audio_media();
        let audio = MLAudio::new(Some(&lib), &raw).expect("valid audio media");

        assert_eq!(audio.get_album_title(), "Soundtrack Vol. 1");
        assert_eq!(audio.get_artist(), "VLC Orchestra");
        assert_eq!(audio.get_track_number(), 5);
        assert_eq!(audio.get_disc_number(), 2);
        assert_eq!(
            audio.get_album_id(),
            MLItemId::new(11, VlcMlParentType::Album)
        );
        assert!(audio.get_album_id().is_valid());
        assert!(audio.get_album_id().has_parent());
        assert_eq!(audio.title(), "Opening Theme");
        assert_eq!(audio.mrl(), "file:///music/track01.flac");
        assert_eq!(audio.duration(), vlc_tick_from_ms(215_000));
        assert!(audio.valid());
    }

    #[test]
    fn rejects_non_audio_media() {
        let mut raw = sample_audio_media();
        raw.media_type = VlcMlMediaType::Video;

        let err = MLAudio::new(None, &raw).expect_err("non-audio media must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn missing_album_and_artist_preserve_invalid_album_id_and_empty_strings() {
        let lib = InMemoryMediaLibrary::new();
        let mut raw = sample_audio_media();
        raw.album_track.album_id = 0;
        raw.album_track.artist_id = 999;

        let audio = MLAudio::new(Some(&lib), &raw).expect("valid audio media");
        assert_eq!(audio.get_album_title(), "");
        assert_eq!(audio.get_artist(), "");
        assert_eq!(
            audio.get_album_id(),
            MLItemId::new(INVALID_MLITEMID_ID, VlcMlParentType::Album)
        );
        assert!(!audio.get_album_id().is_valid());
        assert!(audio.get_album_id().has_parent());
    }

    #[test]
    fn ml_item_id_round_trips_serialization() {
        let id = MLItemId::new(1234, VlcMlParentType::Album);
        let text = id.to_string();
        assert_eq!(text, "VLC_ML_PARENT_ALBUM - 1234");
        assert_eq!(MLItemId::from_serialized(&text), id);
        assert_eq!(MLItemId::from_serialized("bad"), MLItemId::default());
    }
}
