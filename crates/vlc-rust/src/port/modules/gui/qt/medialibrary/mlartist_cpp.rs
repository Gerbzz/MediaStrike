//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlartist.cpp`
//! (with associated declarations from `mlartist.hpp`, `mlqmltypes.hpp`, and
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

/// Upstream `vlc_ml_artist_t` record from `include/vlc_media_library.h`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlArtist {
    pub i_id: i64,
    pub psz_name: Option<String>,
    pub psz_shortbio: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub psz_mb_id: Option<String>,
    pub i_nb_album: u32,
    pub i_nb_tracks: u32,
    pub i_nb_present_tracks: u32,
    pub b_is_favorite: bool,
}

/// Qt medialibrary artist item (`MLArtist` in `mlartist.hpp` / `mlartist.cpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MLArtist {
    m_id: MLItemId,
    m_name: String,
    m_short_bio: String,
    m_cover: String,
    m_nb_albums: u32,
    m_nb_tracks: u32,
}

impl MLArtist {
    /// Constructs an `MLArtist` from a `VlcMlArtist` record, matching
    /// `MLArtist::MLArtist(const vlc_ml_artist_t* _data)`.
    pub fn new(data: &VlcMlArtist) -> Self {
        let small_idx = VlcMlThumbnailSize::Small as usize;
        Self {
            m_id: MLItemId::new(data.i_id, VlcMlParentType::Artist),
            m_name: data.psz_name.clone().unwrap_or_default(),
            m_short_bio: data.psz_shortbio.clone().unwrap_or_default(),
            m_cover: data.thumbnails[small_idx]
                .psz_mrl
                .clone()
                .unwrap_or_default(),
            m_nb_albums: data.i_nb_album,
            m_nb_tracks: data.i_nb_tracks,
        }
    }

    /// Checked constructor mirroring the upstream `assert(_data)` guard for
    /// nullable `const vlc_ml_artist_t*` pointers.
    pub fn try_new(data: Option<&VlcMlArtist>) -> VlcResult<Self> {
        let artist = data.ok_or_else(|| {
            VlcError::InvalidArg("vlc_ml_artist_t pointer must not be null".to_owned())
        })?;
        Ok(Self::new(artist))
    }

    /// Returns the item's `MLItemId` (`MLItem::getId()`).
    pub const fn get_id(&self) -> MLItemId {
        self.m_id
    }

    /// Returns the artist display name (`MLArtist::getName()`).
    pub fn get_name(&self) -> &str {
        &self.m_name
    }

    /// Returns the artist short biography (`MLArtist::getShortBio()`).
    pub fn get_short_bio(&self) -> &str {
        &self.m_short_bio
    }

    /// Returns the small thumbnail MRL (`MLArtist::getCover()`).
    pub fn get_cover(&self) -> &str {
        &self.m_cover
    }

    /// Returns the number of albums for this artist (`MLArtist::getNbAlbums()`).
    pub const fn get_nb_albums(&self) -> u32 {
        self.m_nb_albums
    }

    /// Returns the number of tracks for this artist (`MLArtist::getNbTracks()`).
    pub const fn get_nb_tracks(&self) -> u32 {
        self.m_nb_tracks
    }
}

impl From<&VlcMlArtist> for MLArtist {
    fn from(data: &VlcMlArtist) -> Self {
        Self::new(data)
    }
}

impl TryFrom<Option<&VlcMlArtist>> for MLArtist {
    type Error = VlcError;

    fn try_from(data: Option<&VlcMlArtist>) -> VlcResult<Self> {
        Self::try_new(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructs_artist_with_populated_fields() {
        let raw = VlcMlArtist {
            i_id: 42,
            psz_name: Some("Johann Sebastian Bach".to_owned()),
            psz_shortbio: Some("Baroque composer".to_owned()),
            thumbnails: [
                VlcMlThumbnail {
                    psz_mrl: Some("file:///covers/bach_small.jpg".to_owned()),
                    i_status: VlcMlThumbnailStatus::Available,
                },
                VlcMlThumbnail {
                    psz_mrl: Some("file:///covers/bach_banner.jpg".to_owned()),
                    i_status: VlcMlThumbnailStatus::Available,
                },
            ],
            psz_mb_id: Some("mb-123".to_owned()),
            i_nb_album: 18,
            i_nb_tracks: 215,
            i_nb_present_tracks: 200,
            b_is_favorite: true,
        };

        let artist = MLArtist::new(&raw);
        assert_eq!(artist.get_id(), MLItemId::new(42, VlcMlParentType::Artist));
        assert!(artist.get_id().is_valid());
        assert!(artist.get_id().has_parent());
        assert_eq!(artist.get_name(), "Johann Sebastian Bach");
        assert_eq!(artist.get_short_bio(), "Baroque composer");
        assert_eq!(artist.get_cover(), "file:///covers/bach_small.jpg");
        assert_eq!(artist.get_nb_albums(), 18);
        assert_eq!(artist.get_nb_tracks(), 215);
    }

    #[test]
    fn handles_missing_optional_strings_like_qstring_from_utf8_null() {
        let raw = VlcMlArtist {
            i_id: 7,
            psz_name: None,
            psz_shortbio: None,
            thumbnails: Default::default(),
            psz_mb_id: None,
            i_nb_album: 0,
            i_nb_tracks: 3,
            i_nb_present_tracks: 3,
            b_is_favorite: false,
        };

        let artist = MLArtist::from(&raw);
        assert_eq!(artist.get_id(), MLItemId::new(7, VlcMlParentType::Artist));
        assert_eq!(artist.get_name(), "");
        assert_eq!(artist.get_short_bio(), "");
        assert_eq!(artist.get_cover(), "");
        assert_eq!(artist.get_nb_albums(), 0);
        assert_eq!(artist.get_nb_tracks(), 3);
    }

    #[test]
    fn try_new_rejects_null_artist_pointer() {
        let err = MLArtist::try_new(None).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn item_id_roundtrip_serialization() {
        let id = MLItemId::new(99, VlcMlParentType::Artist);
        let serialized = id.to_string();
        assert_eq!(serialized, "VLC_ML_PARENT_ARTIST - 99");
        assert_eq!(MLItemId::from_serialized(&serialized), id);
        assert!(!MLItemId::from_serialized("bad").is_valid());
    }
}
