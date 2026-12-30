//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlaudio.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/medialibrary/mlaudio.cpp` (with companion
//!   declarations from `modules/gui/qt/medialibrary/mlaudio.hpp`,
//!   `modules/gui/qt/medialibrary/mlmedia.hpp`,
//!   `modules/gui/qt/medialibrary/mlqmltypes.hpp`,
//!   `modules/gui/qt/util/vlctick.hpp`, and `include/vlc_media_library.h`).
//! - Copyright (C) 2019-2024 VLC authors and VideoLAN.
//! - Licensed under the GNU General Public License as published by the Free
//!   Software Foundation; either version 2 of the License, or (at your option)
//!   any later version (`GPL-2.0-or-later`) / `LGPL-2.1-or-later` for core headers.

use std::collections::HashMap;
use std::fmt;
use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Sentinel ID representing an invalid media library item (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Number of thumbnail variants per media library entity (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// Media library parent entity kind (`enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u32)]
pub enum VlcMlParentType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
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

/// Typed media library item identifier (`MLItemId` in `mlqmltypes.hpp`).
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
        self.id.cmp(&other.id)
    }
}

impl PartialOrd for MLItemId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for MLItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.parent_type.as_c_name(), self.id)
    }
}

impl MLItemId {
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }

    /// Parses a serialized `MLItemId` formatted as `"<TYPE> - <id>"`.
    pub fn from_serialized(serialized_id: &str) -> Self {
        let mut parts = serialized_id.split('-');
        let Some(type_part) = parts.next() else {
            return Self::default();
        };
        let Some(id_part) = parts.next() else {
            return Self::default();
        };
        if parts.next().is_some() {
            return Self::default();
        }
        let Ok(item_id) = id_part.trim().parse::<i64>() else {
            return Self::default();
        };
        Self::new(item_id, VlcMlParentType::from_c_name(type_part))
    }
}

/// Media library media kind (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// Media library media subtype (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

/// Media library file role (`vlc_ml_file_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlFileType {
    #[default]
    Unknown = 0,
    Main = 1,
    Part = 2,
    Soundtrack = 3,
    Subtitle = 4,
    Playlist = 5,
}

/// Thumbnail size slot (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcMlThumbnailSize {
    #[default]
    Small = 0,
    Banner = 1,
}

/// Thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing = 0,
    Available = 1,
    Failure = 2,
    PersistentFailure = 3,
    Crash = 4,
}

/// Media library thumbnail descriptor (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: Option<String>,
    pub status: VlcMlThumbnailStatus,
}

/// Media library file descriptor (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFile {
    pub mrl: Option<String>,
    pub size: i64,
    pub last_modification_date: i64,
    pub file_type: VlcMlFileType,
    pub is_external: bool,
    pub is_removable: bool,
    pub is_present: bool,
}

/// Album-track union payload on `vlc_ml_media_t::album_track`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbumTrack {
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_nb: i32,
    pub disc_nb: i32,
}

/// Media library album descriptor (`vlc_ml_album_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub artist: Option<String>,
    pub artist_id: i64,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub nb_discs: u32,
    /// Duration in milliseconds (`i_duration`).
    pub duration: i64,
    pub year: u32,
    pub is_favorite: bool,
}

/// Media library artist descriptor (`vlc_ml_artist_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlArtist {
    pub id: i64,
    pub name: Option<String>,
    pub shortbio: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub mb_id: Option<String>,
    pub nb_album: u32,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub is_favorite: bool,
}

/// Media library media descriptor (`vlc_ml_media_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub subtype: VlcMlMediaSubtype,
    pub files: Vec<VlcMlFile>,
    pub year: i32,
    /// Duration in milliseconds (`i_duration`).
    pub duration: i64,
    pub playcount: u32,
    pub progress: f64,
    /// Unix epoch seconds (`i_last_played_date`).
    pub last_played_date: i64,
    pub title: Option<String>,
    pub filename: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub is_favorite: bool,
    pub is_public: bool,
    pub album_track: VlcMlAlbumTrack,
}

/// Safe query interface mirroring `vlc_medialibrary_t` lookup calls used by `MLAudio`.
pub trait VlcMediaLibrary {
    /// Looks up an album record by ID (`vlc_ml_get_album`).
    fn get_album(&self, album_id: i64) -> Option<VlcMlAlbum>;

    /// Looks up an artist record by ID (`vlc_ml_get_artist`).
    fn get_artist(&self, artist_id: i64) -> Option<VlcMlArtist>;
}

/// In-memory `VlcMediaLibrary` implementation for deterministic queries and testing.
#[derive(Debug, Clone, Default)]
pub struct InMemoryMediaLibrary {
    albums: HashMap<i64, VlcMlAlbum>,
    artists: HashMap<i64, VlcMlArtist>,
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
    fn get_album(&self, album_id: i64) -> Option<VlcMlAlbum> {
        self.albums.get(&album_id).cloned()
    }

    fn get_artist(&self, artist_id: i64) -> Option<VlcMlArtist> {
        self.artists.get(&artist_id).cloned()
    }
}

/// Duration wrapper mirroring `VLCDuration` (`modules/gui/qt/util/vlctick.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VLCDuration {
    ticks: VlcTick,
    valid: bool,
}

impl VLCDuration {
    pub const fn invalid() -> Self {
        Self {
            ticks: 0,
            valid: false,
        }
    }

    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks, valid: true }
    }

    pub const fn from_ms(ms: i64) -> Self {
        Self::from_ticks(vlc_tick_from_ms(ms))
    }

    pub const fn valid(self) -> bool {
        self.valid
    }

    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    pub const fn as_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.ticks)
    }

    pub const fn as_seconds(self) -> i64 {
        sec_from_vlc_tick(self.ticks)
    }

    pub fn to_secf(self) -> f64 {
        self.ticks as f64 / CLOCK_FREQ as f64
    }

    /// Computes playback position at normalized progress ratio (`m_duration * m_progress`).
    pub fn scale_to_time(self, ratio: f64) -> VLCTime {
        if !self.valid || !ratio.is_finite() || ratio < 0.0 {
            return VLCTime::invalid();
        }
        let scaled = (self.ticks as f64 * ratio).round();
        if !scaled.is_finite() {
            return VLCTime::invalid();
        }
        VLCTime::from_ticks(scaled as VlcTick)
    }
}

/// Playback timestamp wrapper mirroring `VLCTime` (`modules/gui/qt/util/vlctick.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VLCTime {
    ticks: VlcTick,
    valid: bool,
}

impl VLCTime {
    pub const fn invalid() -> Self {
        Self {
            ticks: 0,
            valid: false,
        }
    }

    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks, valid: true }
    }

    pub const fn valid(self) -> bool {
        self.valid
    }

    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    pub const fn as_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.ticks)
    }

    pub const fn as_seconds(self) -> i64 {
        sec_from_vlc_tick(self.ticks)
    }
}

/// Cached thumbnail state on `MLMedia` (`MLMedia::MLThumbnail`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MLThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

impl MLThumbnail {
    fn from_raw(raw: &VlcMlThumbnail) -> Self {
        let mrl = if raw.status == VlcMlThumbnailStatus::Available {
            raw.mrl.clone().unwrap_or_default()
        } else {
            String::new()
        };
        Self {
            mrl,
            status: raw.status,
        }
    }
}

/// Base Qt medialibrary media item (`MLMedia` in `modules/gui/qt/medialibrary/mlmedia.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct MLMedia {
    id: MLItemId,
    title: String,
    file_name: String,
    small_thumbnail: MLThumbnail,
    banner_thumbnail: MLThumbnail,
    duration: VLCDuration,
    progress: f64,
    play_count: u32,
    mrl: String,
    media_type: VlcMlMediaType,
    is_favorite: bool,
    last_played_date: i64,
}

impl Default for MLMedia {
    fn default() -> Self {
        Self {
            id: MLItemId::default(),
            title: String::new(),
            file_name: String::new(),
            small_thumbnail: MLThumbnail::default(),
            banner_thumbnail: MLThumbnail::default(),
            duration: VLCDuration::invalid(),
            progress: 0.0,
            play_count: 0,
            mrl: String::new(),
            media_type: VlcMlMediaType::Unknown,
            is_favorite: false,
            last_played_date: 0,
        }
    }
}

impl MLMedia {
    /// Constructs an `MLMedia` base item from `VlcMlMedia` (`MLMedia::MLMedia`).
    pub fn new(media: &VlcMlMedia) -> Self {
        let mrl = media
            .files
            .iter()
            .find(|file| file.file_type == VlcMlFileType::Main)
            .and_then(|file| file.mrl.clone())
            .unwrap_or_default();

        Self {
            id: MLItemId::new(media.id, VlcMlParentType::Unknown),
            title: media.title.clone().unwrap_or_default(),
            file_name: media.filename.clone().unwrap_or_default(),
            small_thumbnail: MLThumbnail::from_raw(
                &media.thumbnails[VlcMlThumbnailSize::Small as usize],
            ),
            banner_thumbnail: MLThumbnail::from_raw(
                &media.thumbnails[VlcMlThumbnailSize::Banner as usize],
            ),
            duration: VLCDuration::from_ms(media.duration),
            progress: media.progress,
            play_count: media.playcount,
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

    pub const fn duration(&self) -> VLCDuration {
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

    pub fn progress_time(&self) -> VLCTime {
        self.duration.scale_to_time(self.progress)
    }

    pub const fn valid(&self) -> bool {
        self.id.id != INVALID_MLITEMID_ID
    }
}

/// Qt medialibrary audio track item (`MLAudio` in `modules/gui/qt/medialibrary/mlaudio.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct MLAudio {
    base: MLMedia,
    album_title: String,
    artist: String,
    track_number: u32,
    disc_number: u32,
    album_id: i64,
}

impl MLAudio {
    /// Constructs an `MLAudio` from a media library handle and `VlcMlMedia` record
    /// (`MLAudio::MLAudio(vlc_medialibrary_t* _ml, const vlc_ml_media_t* _data)`).
    ///
    /// Returns `VlcError::InvalidArg` if `data.media_type != VlcMlMediaType::Audio`.
    pub fn new(ml: &dyn VlcMediaLibrary, data: &VlcMlMedia) -> VlcResult<Self> {
        if data.media_type != VlcMlMediaType::Audio {
            return Err(VlcError::InvalidArg(
                "MLAudio requires media_type == VlcMlMediaType::Audio".to_owned(),
            ));
        }

        let base = MLMedia::new(data);
        let track_number = data.album_track.track_nb as u32;
        let disc_number = data.album_track.disc_nb as u32;

        let mut album_id = INVALID_MLITEMID_ID;
        let mut album_title = String::new();
        if data.album_track.album_id != 0 {
            if let Some(album) = ml.get_album(data.album_track.album_id) {
                album_id = album.id;
                album_title = album.title.unwrap_or_default();
            }
        }

        let mut artist_name = String::new();
        if data.album_track.artist_id != 0 {
            if let Some(artist) = ml.get_artist(data.album_track.artist_id) {
                artist_name = artist.name.unwrap_or_default();
            }
        }

        Ok(Self {
            base,
            album_title,
            artist: artist_name,
            track_number,
            disc_number,
            album_id,
        })
    }

    /// Checked constructor handling nullable `const vlc_ml_media_t*` inputs.
    pub fn try_new(ml: &dyn VlcMediaLibrary, data: Option<&VlcMlMedia>) -> VlcResult<Self> {
        let media = data.ok_or_else(|| {
            VlcError::InvalidArg("vlc_ml_media_t pointer must not be null".to_owned())
        })?;
        Self::new(ml, media)
    }

    /// Returns the owning album item identifier (`MLAudio::getAlbumId`).
    pub const fn get_album_id(&self) -> MLItemId {
        MLItemId::new(self.album_id, VlcMlParentType::Album)
    }

    /// Returns the album title (`MLAudio::getAlbumTitle`).
    pub fn get_album_title(&self) -> &str {
        &self.album_title
    }

    /// Returns the artist display name (`MLAudio::getArtist`).
    pub fn get_artist(&self) -> &str {
        &self.artist
    }

    /// Returns the 1-based track number within the disc/album (`MLAudio::getTrackNumber`).
    pub const fn get_track_number(&self) -> u32 {
        self.track_number
    }

    /// Returns the disc number (`MLAudio::getDiscNumber`).
    pub const fn get_disc_number(&self) -> u32 {
        self.disc_number
    }

    /// Returns a reference to the underlying `MLMedia` base fields.
    pub const fn as_media(&self) -> &MLMedia {
        &self.base
    }
}

impl Deref for MLAudio {
    type Target = MLMedia;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for MLAudio {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_audio_media(album_id: i64, artist_id: i64) -> VlcMlMedia {
        VlcMlMedia {
            id: 101,
            media_type: VlcMlMediaType::Audio,
            subtype: VlcMlMediaSubtype::AlbumTrack,
            files: vec![VlcMlFile {
                mrl: Some("file:///music/so_what.flac".to_owned()),
                size: 38_000_000,
                last_modification_date: 1_700_000_000,
                file_type: VlcMlFileType::Main,
                is_external: false,
                is_removable: false,
                is_present: true,
            }],
            year: 1959,
            duration: 562_000,
            playcount: 4,
            progress: 0.5,
            last_played_date: 1_700_001_000,
            title: Some("So What".to_owned()),
            filename: Some("so_what.flac".to_owned()),
            thumbnails: [
                VlcMlThumbnail {
                    mrl: Some("file:///covers/kind_of_blue.jpg".to_owned()),
                    status: VlcMlThumbnailStatus::Available,
                },
                VlcMlThumbnail {
                    mrl: Some("file:///covers/unavailable_banner.jpg".to_owned()),
                    status: VlcMlThumbnailStatus::Missing,
                },
            ],
            is_favorite: true,
            is_public: true,
            album_track: VlcMlAlbumTrack {
                artist_id,
                album_id,
                genre_id: 3,
                track_nb: 1,
                disc_nb: 1,
            },
        }
    }

    #[test]
    fn constructs_audio_with_resolved_album_and_artist() {
        let mut ml = InMemoryMediaLibrary::new();
        ml.insert_album(VlcMlAlbum {
            id: 55,
            title: Some("Kind of Blue".to_owned()),
            ..VlcMlAlbum::default()
        });
        ml.insert_artist(VlcMlArtist {
            id: 12,
            name: Some("Miles Davis".to_owned()),
            ..VlcMlArtist::default()
        });

        let media = sample_audio_media(55, 12);
        let mut audio = MLAudio::new(&ml, &media).expect("audio construction should succeed");

        assert_eq!(audio.get_album_id(), MLItemId::new(55, VlcMlParentType::Album));
        assert!(audio.get_album_id().is_valid());
        assert!(audio.get_album_id().has_parent());
        assert_eq!(audio.get_album_title(), "Kind of Blue");
        assert_eq!(audio.get_artist(), "Miles Davis");
        assert_eq!(audio.get_track_number(), 1);
        assert_eq!(audio.get_disc_number(), 1);

        assert!(audio.valid());
        assert_eq!(audio.get_id(), MLItemId::new(101, VlcMlParentType::Unknown));
        assert_eq!(audio.title(), "So What");
        assert_eq!(audio.file_name(), "so_what.flac");
        assert_eq!(audio.mrl(), "file:///music/so_what.flac");
        assert_eq!(audio.duration().as_milliseconds(), 562_000);
        assert_eq!(audio.progress_time().as_milliseconds(), 281_000);
        assert_eq!(
            audio.small_cover(),
            ("file:///covers/kind_of_blue.jpg", VlcMlThumbnailStatus::Available)
        );
        assert_eq!(audio.banner_cover(), ("", VlcMlThumbnailStatus::Missing));
        assert!(audio.is_favorite());
        audio.set_is_favorite(false);
        assert!(!audio.is_favorite());
    }

    #[test]
    fn skips_lookup_when_album_or_artist_ids_are_zero_or_missing() {
        let ml = InMemoryMediaLibrary::new();

        let zero_ids = sample_audio_media(0, 0);
        let audio_zero = MLAudio::new(&ml, &zero_ids).expect("zero IDs are allowed");
        assert_eq!(
            audio_zero.get_album_id(),
            MLItemId::new(INVALID_MLITEMID_ID, VlcMlParentType::Album)
        );
        assert!(!audio_zero.get_album_id().is_valid());
        assert_eq!(audio_zero.get_album_title(), "");
        assert_eq!(audio_zero.get_artist(), "");

        let missing_records = sample_audio_media(999, 888);
        let audio_missing =
            MLAudio::new(&ml, &missing_records).expect("missing album/artist falls back safely");
        assert!(!audio_missing.get_album_id().is_valid());
        assert_eq!(audio_missing.get_album_title(), "");
        assert_eq!(audio_missing.get_artist(), "");
    }

    #[test]
    fn handles_null_strings_in_resolved_album_and_artist() {
        let mut ml = InMemoryMediaLibrary::new();
        ml.insert_album(VlcMlAlbum {
            id: 77,
            title: None,
            ..VlcMlAlbum::default()
        });
        ml.insert_artist(VlcMlArtist {
            id: 88,
            name: None,
            ..VlcMlArtist::default()
        });

        let media = sample_audio_media(77, 88);
        let audio = MLAudio::new(&ml, &media).expect("null metadata strings should default empty");
        assert_eq!(audio.get_album_id(), MLItemId::new(77, VlcMlParentType::Album));
        assert_eq!(audio.get_album_title(), "");
        assert_eq!(audio.get_artist(), "");
    }

    #[test]
    fn rejects_null_or_non_audio_media() {
        let ml = InMemoryMediaLibrary::new();

        let null_err = MLAudio::try_new(&ml, None).unwrap_err();
        assert!(matches!(null_err, VlcError::InvalidArg(_)));

        let mut video_media = sample_audio_media(0, 0);
        video_media.media_type = VlcMlMediaType::Video;
        let type_err = MLAudio::new(&ml, &video_media).unwrap_err();
        assert!(matches!(type_err, VlcError::InvalidArg(_)));
    }
}
