//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlalbum.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/medialibrary/mlalbum.cpp` (and companion
//!   declarations in `mlalbum.hpp`, `mlqmltypes.hpp`, `util/vlctick.hpp`,
//!   and `include/vlc_media_library.h`).
//! - Copyright (C) 2019 VLC authors and VideoLAN.
//! - Licensed under the GNU General Public License as published by the Free
//!   Software Foundation; either version 2 of the License, or (at your option)
//!   any later version (GPL-2.0-or-later) / LGPL-2.1-or-later for core headers.

use std::fmt;

use crate::prelude::*;

/// Sentinel ID representing an invalid media library item (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Number of thumbnail size slots in `vlc_ml_thumbnail_size_t` (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// Media library parent entity kind (`enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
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
    /// Returns the upstream C enum identifier string used by `MLItemId::toString`.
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
        match name {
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

/// Thumbnail size slot (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailSize {
    #[default]
    Small = 0,
    Banner = 1,
}

/// Thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing = 0,
    Available = 1,
    Failure = 2,
    PersistentFailure = 3,
    Crash = 4,
}

/// Media library thumbnail entry (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: Option<String>,
    pub status: VlcMlThumbnailStatus,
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
    /// Album duration in milliseconds (`i_duration`).
    pub duration: i64,
    pub year: u32,
    pub is_favorite: bool,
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

impl MLItemId {
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    pub const fn is_valid(&self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    pub const fn has_parent(&self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }

    /// Parses a serialized `MLItemId` formatted as `"<PARENT_TYPE> - <id>"`.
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

        Self::new(item_id, VlcMlParentType::from_c_name(type_part.trim()))
    }
}

impl fmt::Display for MLItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.parent_type.as_c_name(), self.id)
    }
}

/// Duration wrapper mirroring `VLCDuration` (`modules/gui/qt/util/vlctick.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VLCDuration {
    ticks: VlcTick,
    valid: bool,
}

impl VLCDuration {
    /// Constructs an invalid/unset `VLCDuration` (`VLCDuration::VLCDuration()`).
    pub const fn invalid() -> Self {
        Self {
            ticks: 0,
            valid: false,
        }
    }

    /// Constructs a valid `VLCDuration` from VLC microsecond ticks (`VLCDuration(vlc_tick_t)`).
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks, valid: true }
    }

    /// Constructs a `VLCDuration` from milliseconds (`VLCDuration::fromMS(int64_t ms)`).
    pub const fn from_ms(ms: i64) -> Self {
        Self::from_ticks(vlc_tick_from_ms(ms))
    }

    pub const fn valid(&self) -> bool {
        self.valid
    }

    pub const fn to_vlc_tick(&self) -> VlcTick {
        self.ticks
    }

    pub const fn as_milliseconds(&self) -> i64 {
        ms_from_vlc_tick(self.ticks)
    }

    pub const fn as_seconds(&self) -> i64 {
        sec_from_vlc_tick(self.ticks)
    }

    pub fn to_secf(&self) -> f64 {
        self.ticks as f64 / CLOCK_FREQ as f64
    }

    pub const fn to_milliseconds(&self) -> i64 {
        if self.valid {
            self.as_milliseconds()
        } else {
            0
        }
    }

    pub const fn to_seconds(&self) -> i64 {
        if self.valid {
            self.as_seconds()
        } else {
            0
        }
    }
}

/// Qt medialibrary album item (`MLAlbum` in `modules/gui/qt/medialibrary/mlalbum.cpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MLAlbum {
    id: MLItemId,
    title: String,
    release_year: u32,
    short_summary: String,
    cover: String,
    main_artist: String,
    other_artists: Vec<String>,
    nb_tracks: u32,
    /// Raw duration in milliseconds (`m_duration`).
    duration: i64,
}

impl MLAlbum {
    /// Constructs an `MLAlbum` from a `VlcMlAlbum` descriptor (`MLAlbum::MLAlbum`).
    pub fn new(data: &VlcMlAlbum) -> Self {
        let cover = data.thumbnails[VlcMlThumbnailSize::Small as usize]
            .mrl
            .clone()
            .unwrap_or_default();

        Self {
            id: MLItemId::new(data.id, VlcMlParentType::Album),
            title: data.title.clone().unwrap_or_default(),
            release_year: data.year,
            short_summary: data.summary.clone().unwrap_or_default(),
            cover,
            main_artist: data.artist.clone().unwrap_or_default(),
            other_artists: Vec::new(),
            nb_tracks: data.nb_tracks,
            duration: data.duration,
        }
    }

    /// Returns the item identifier (`MLItem::getId`).
    pub const fn get_id(&self) -> MLItemId {
        self.id
    }

    /// Returns the album title (`MLAlbum::getTitle`).
    pub fn get_title(&self) -> &str {
        &self.title
    }

    /// Returns the release year (`MLAlbum::getReleaseYear`).
    pub const fn get_release_year(&self) -> u32 {
        self.release_year
    }

    /// Returns the short summary (`MLAlbum::getShortSummary`).
    pub fn get_short_summary(&self) -> &str {
        &self.short_summary
    }

    /// Returns the small thumbnail cover MRL (`MLAlbum::getCover`).
    pub fn get_cover(&self) -> &str {
        &self.cover
    }

    /// Returns the main artist name (`MLAlbum::getArtist`).
    pub fn get_artist(&self) -> &str {
        &self.main_artist
    }

    /// Returns the list of secondary artists (`m_otherArtists`).
    pub fn get_other_artists(&self) -> &[String] {
        &self.other_artists
    }

    /// Returns the number of tracks in the album (`MLAlbum::getNbTracks`).
    pub const fn get_nb_tracks(&self) -> u32 {
        self.nb_tracks
    }

    /// Returns the album duration converted from milliseconds (`MLAlbum::getDuration`).
    pub const fn get_duration(&self) -> VLCDuration {
        VLCDuration::from_ms(self.duration)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructs_album_from_populated_data() {
        let data = VlcMlAlbum {
            id: 42,
            title: Some("Kind of Blue".to_string()),
            summary: Some("Classic modal jazz album".to_string()),
            thumbnails: [
                VlcMlThumbnail {
                    mrl: Some("file:///covers/small.jpg".to_string()),
                    status: VlcMlThumbnailStatus::Available,
                },
                VlcMlThumbnail {
                    mrl: Some("file:///covers/banner.jpg".to_string()),
                    status: VlcMlThumbnailStatus::Available,
                },
            ],
            artist: Some("Miles Davis".to_string()),
            artist_id: 7,
            nb_tracks: 5,
            nb_present_tracks: 5,
            nb_discs: 1,
            duration: 2_729_000,
            year: 1959,
            is_favorite: true,
        };

        let album = MLAlbum::new(&data);

        assert_eq!(album.get_id(), MLItemId::new(42, VlcMlParentType::Album));
        assert!(album.get_id().is_valid());
        assert!(album.get_id().has_parent());
        assert_eq!(album.get_title(), "Kind of Blue");
        assert_eq!(album.get_release_year(), 1959);
        assert_eq!(album.get_short_summary(), "Classic modal jazz album");
        assert_eq!(album.get_cover(), "file:///covers/small.jpg");
        assert_eq!(album.get_artist(), "Miles Davis");
        assert!(album.get_other_artists().is_empty());
        assert_eq!(album.get_nb_tracks(), 5);

        let dur = album.get_duration();
        assert!(dur.valid());
        assert_eq!(dur.as_milliseconds(), 2_729_000);
        assert_eq!(dur.as_seconds(), 2_729);
        assert_eq!(dur.to_vlc_tick(), vlc_tick_from_ms(2_729_000));
    }

    #[test]
    fn handles_missing_optional_strings_like_qstring_from_utf8_null() {
        let data = VlcMlAlbum {
            id: 0,
            ..VlcMlAlbum::default()
        };

        let album = MLAlbum::new(&data);

        assert_eq!(album.get_id(), MLItemId::new(0, VlcMlParentType::Album));
        assert!(!album.get_id().is_valid());
        assert_eq!(album.get_title(), "");
        assert_eq!(album.get_short_summary(), "");
        assert_eq!(album.get_cover(), "");
        assert_eq!(album.get_artist(), "");
        assert_eq!(album.get_release_year(), 0);
        assert_eq!(album.get_nb_tracks(), 0);
        assert_eq!(album.get_duration(), VLCDuration::from_ms(0));
    }

    #[test]
    fn ml_item_id_roundtrips_serialized_format() {
        let id = MLItemId::new(108, VlcMlParentType::Album);
        let serialized = id.to_string();
        assert_eq!(serialized, "VLC_ML_PARENT_ALBUM - 108");
        assert_eq!(MLItemId::from_serialized(&serialized), id);
        assert_eq!(
            MLItemId::from_serialized("invalid"),
            MLItemId::new(INVALID_MLITEMID_ID, VlcMlParentType::Unknown)
        );
    }
}
