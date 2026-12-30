//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlgenre.cpp`
//! (with associated declarations from `mlgenre.hpp`, `mlqmltypes.hpp`, and
//! `include/vlc_media_library.h`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2019 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (`GPL-2.0-or-later`).

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Sentinel invalid media library item identifier (`INVALID_MLITEMID_ID`).
pub const INVALID_ML_ITEM_ID: i64 = 0;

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
    /// Upstream C enum identifier used in `MLItemId::toString()` / `fromString()`.
    pub const fn as_vlc_str(self) -> &'static str {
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

    /// Parses an upstream `VLC_ML_PARENT_*` tag string.
    pub fn from_vlc_str(s: &str) -> Self {
        match s.trim() {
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

/// Typed media library item identifier (`MLItemId` from `mlqmltypes.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MLItemId {
    pub id: i64,
    pub item_type: VlcMlParentType,
}

impl Default for MLItemId {
    fn default() -> Self {
        Self {
            id: INVALID_ML_ITEM_ID,
            item_type: VlcMlParentType::Unknown,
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
        write!(f, "{} - {}", self.item_type.as_vlc_str(), self.id)
    }
}

impl MLItemId {
    pub const fn new(id: i64, item_type: VlcMlParentType) -> Self {
        Self { id, item_type }
    }

    pub const fn is_valid(self) -> bool {
        self.id != INVALID_ML_ITEM_ID
    }

    pub const fn has_parent(self) -> bool {
        !matches!(self.item_type, VlcMlParentType::Unknown)
    }

    /// Parses a serialized `MLItemId` string formatted as `"<TYPE> - <id>"`.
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
        Self::new(item_id, VlcMlParentType::from_vlc_str(raw_type))
    }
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

/// Media library thumbnail entry (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub psz_mrl: Option<String>,
    pub i_status: VlcMlThumbnailStatus,
}

/// Upstream `vlc_ml_genre_t` record from `include/vlc_media_library.h`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlGenre {
    pub i_id: i64,
    pub psz_name: Option<String>,
    pub i_nb_tracks: usize,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub b_is_favorite: bool,
}

/// Qt medialibrary genre item (`MLGenre` in `mlgenre.hpp` / `mlgenre.cpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MLGenre {
    m_id: MLItemId,
    m_name: String,
    m_nb_tracks: u32,
}

impl MLGenre {
    /// Constructs an `MLGenre` from a `VlcMlGenre` record, matching
    /// `MLGenre::MLGenre(const vlc_ml_genre_t* _data)`.
    pub fn new(data: &VlcMlGenre) -> Self {
        Self {
            m_id: MLItemId::new(data.i_id, VlcMlParentType::Genre),
            m_name: data.psz_name.clone().unwrap_or_default(),
            m_nb_tracks: data.i_nb_tracks as u32,
        }
    }

    /// Checked constructor mirroring the upstream `assert(_data)` guard for
    /// nullable `const vlc_ml_genre_t*` pointers.
    pub fn try_new(data: Option<&VlcMlGenre>) -> VlcResult<Self> {
        let genre = data.ok_or_else(|| {
            VlcError::InvalidArg("vlc_ml_genre_t pointer must not be null".to_owned())
        })?;
        Ok(Self::new(genre))
    }

    /// Returns the item's `MLItemId` (`MLItem::getId()`).
    pub const fn get_id(&self) -> MLItemId {
        self.m_id
    }

    /// Returns the genre display name (`MLGenre::getName()`).
    pub fn get_name(&self) -> &str {
        &self.m_name
    }

    /// Returns the number of tracks for this genre (`MLGenre::getNbTracks()`).
    pub const fn get_nb_tracks(&self) -> u32 {
        self.m_nb_tracks
    }
}

impl From<&VlcMlGenre> for MLGenre {
    fn from(data: &VlcMlGenre) -> Self {
        Self::new(data)
    }
}

impl TryFrom<Option<&VlcMlGenre>> for MLGenre {
    type Error = VlcError;

    fn try_from(data: Option<&VlcMlGenre>) -> VlcResult<Self> {
        Self::try_new(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructs_genre_with_populated_fields() {
        let raw = VlcMlGenre {
            i_id: 12,
            psz_name: Some("Progressive Rock".to_owned()),
            i_nb_tracks: 87,
            thumbnails: [
                VlcMlThumbnail {
                    psz_mrl: Some("file:///covers/prog_small.jpg".to_owned()),
                    i_status: VlcMlThumbnailStatus::Available,
                },
                VlcMlThumbnail::default(),
            ],
            b_is_favorite: true,
        };

        let genre = MLGenre::new(&raw);
        assert_eq!(genre.get_id(), MLItemId::new(12, VlcMlParentType::Genre));
        assert!(genre.get_id().is_valid());
        assert!(genre.get_id().has_parent());
        assert_eq!(genre.get_name(), "Progressive Rock");
        assert_eq!(genre.get_nb_tracks(), 87);
    }

    #[test]
    fn handles_missing_optional_name_like_qstring_from_utf8_null() {
        let raw = VlcMlGenre {
            i_id: 3,
            psz_name: None,
            i_nb_tracks: 0,
            thumbnails: Default::default(),
            b_is_favorite: false,
        };

        let genre = MLGenre::from(&raw);
        assert_eq!(genre.get_id(), MLItemId::new(3, VlcMlParentType::Genre));
        assert_eq!(genre.get_name(), "");
        assert_eq!(genre.get_nb_tracks(), 0);
    }

    #[test]
    fn try_new_rejects_null_genre_pointer() {
        let err = MLGenre::try_new(None).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let raw = VlcMlGenre {
            i_id: 5,
            psz_name: Some("Jazz".to_owned()),
            i_nb_tracks: 14,
            ..Default::default()
        };
        let ok = MLGenre::try_from(Some(&raw)).expect("valid genre record");
        assert_eq!(ok.get_name(), "Jazz");
        assert_eq!(ok.get_nb_tracks(), 14);
    }

    #[test]
    fn genre_item_id_roundtrip_serialization() {
        let id = MLItemId::new(55, VlcMlParentType::Genre);
        let serialized = id.to_string();
        assert_eq!(serialized, "VLC_ML_PARENT_GENRE - 55");
        assert_eq!(MLItemId::from_serialized(&serialized), id);
        assert!(!MLItemId::from_serialized("invalid").is_valid());
    }
}
