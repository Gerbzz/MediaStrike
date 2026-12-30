//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlartist.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/medialibrary/mlartist.hpp` (~46 LOC)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Upstream license: GPL-2.0-or-later (within VLC's LGPL-2.1-or-later / GPL-2.0-or-later codebase)
//!
//! Exposes pure-Rust equivalents of `MLArtist` (inheriting `MLItem` / `MLItemId`)
//! and the supporting medialibrary descriptor types (`VlcMlArtist`, `VlcMlThumbnail`,
//! `VlcMlThumbnailSize`, `VlcMlThumbnailStatus`, `VlcMlParentType`) needed to
//! construct and query an artist item without raw C pointers or Qt FFI.

use std::fmt;
use std::str::FromStr;

use crate::prelude::*;

/// Sentinel invalid media-library item identifier (`INVALID_MLITEMID_ID` in `mlqmltypes.hpp`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Number of thumbnail slots per media-library entity (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// Media-library parent entity type (`enum vlc_ml_parent_type`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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
    /// Returns the upstream VLC C enumerator name for serialization (`MLItemId::toString`).
    pub const fn as_vlc_name(self) -> &'static str {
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

    /// Parses an upstream VLC parent-type string (`ml_parent_map` in `mlqmltypes.hpp`).
    pub fn from_vlc_name(name: &str) -> Self {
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

/// Media-library thumbnail size index (`enum vlc_ml_thumbnail_size_t`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailSize {
    #[default]
    Small = 0,
    Banner = 1,
}

/// Media-library thumbnail generation status (`enum vlc_ml_thumbnail_status_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing = 0,
    Available = 1,
    Failure = 2,
    PersistentFailure = 3,
    Crash = 4,
}

/// Media-library thumbnail descriptor (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: Option<String>,
    pub status: VlcMlThumbnailStatus,
}

impl VlcMlThumbnail {
    /// Creates an available thumbnail pointing to `mrl`.
    pub fn available(mrl: impl Into<String>) -> Self {
        Self {
            mrl: Some(mrl.into()),
            status: VlcMlThumbnailStatus::Available,
        }
    }
}

/// Pure-Rust representation of `vlc_ml_artist_t`.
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

/// Typed media-library identifier (`MLItemId` in `mlqmltypes.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MLItemId {
    pub id: i64,
    pub parent_type: VlcMlParentType,
}

impl MLItemId {
    /// Constructs a new `MLItemId` from a numeric ID and parent type.
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    /// Returns `true` when `id != INVALID_MLITEMID_ID`.
    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    /// Returns `true` when `parent_type != VlcMlParentType::Unknown`.
    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }
}

impl Ord for MLItemId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.id
            .cmp(&other.id)
            .then_with(|| (self.parent_type as u32).cmp(&(other.parent_type as u32)))
    }
}

impl PartialOrd for MLItemId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for MLItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.parent_type.as_vlc_name(), self.id)
    }
}

impl FromStr for MLItemId {
    type Err = VlcError;

    /// Parses `"<TYPE> - <ID>"` matching `MLItemId::fromString` in `mlqmltypes.hpp`.
    fn from_str(serialized_id: &str) -> VlcResult<Self> {
        let mut parts = serialized_id.split('-');
        let Some(type_part) = parts.next() else {
            return Err(VlcError::InvalidArg("empty MLItemId string".to_string()));
        };
        let Some(id_part) = parts.next() else {
            return Err(VlcError::InvalidArg(format!(
                "missing '-' separator in MLItemId: {serialized_id}"
            )));
        };
        if parts.next().is_some() {
            return Err(VlcError::InvalidArg(format!(
                "unexpected extra '-' in MLItemId: {serialized_id}"
            )));
        }

        let item_id = id_part.trim().parse::<i64>().map_err(|_| {
            VlcError::InvalidArg(format!("invalid numeric id in MLItemId: {serialized_id}"))
        })?;

        Ok(Self::new(item_id, VlcMlParentType::from_vlc_name(type_part)))
    }
}

/// Base class for Qt medialibrary items (`MLItem` in `mlqmltypes.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MLItem {
    m_id: MLItemId,
}

impl MLItem {
    /// Constructs an `MLItem` wrapping `id`.
    pub const fn new(id: MLItemId) -> Self {
        Self { m_id: id }
    }

    /// Returns the item's `MLItemId` (`MLItem::getId`).
    pub const fn get_id(&self) -> MLItemId {
        self.m_id
    }
}

/// Pure-Rust port of `MLArtist` (`class MLArtist : public MLItem`).
///
/// Mirrors the header declaration in `modules/gui/qt/medialibrary/mlartist.hpp`
/// and field extraction in `mlartist.cpp`:
/// - `MLItem(MLItemId(data.id, VLC_ML_PARENT_ARTIST))`
/// - `m_name` from `psz_name`
/// - `m_shortBio` from `psz_shortbio`
/// - `m_cover` from `thumbnails[VLC_ML_THUMBNAIL_SMALL].psz_mrl`
/// - `m_nbAlbums` from `i_nb_album`
/// - `m_nbTracks` from `i_nb_tracks`
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MLArtist {
    base: MLItem,
    m_name: String,
    m_short_bio: String,
    m_cover: String,
    m_nb_albums: u32,
    m_nb_tracks: u32,
}

impl MLArtist {
    /// Constructs an `MLArtist` from a `VlcMlArtist` record (`MLArtist::MLArtist(const vlc_ml_artist_t*)`).
    pub fn new(data: &VlcMlArtist) -> Self {
        Self {
            base: MLItem::new(MLItemId::new(data.id, VlcMlParentType::Artist)),
            m_name: data.name.clone().unwrap_or_default(),
            m_short_bio: data.shortbio.clone().unwrap_or_default(),
            m_cover: data.thumbnails[VlcMlThumbnailSize::Small as usize]
                .mrl
                .clone()
                .unwrap_or_default(),
            m_nb_albums: data.nb_album,
            m_nb_tracks: data.nb_tracks,
        }
    }

    /// Checked constructor mirroring `assert(_data)` for optional upstream pointers.
    pub fn try_new(data: Option<&VlcMlArtist>) -> VlcResult<Self> {
        let artist = data.ok_or_else(|| {
            VlcError::InvalidArg("MLArtist requires a non-null vlc_ml_artist_t".to_string())
        })?;
        Ok(Self::new(artist))
    }

    /// Returns the inherited base `MLItem` view.
    pub const fn as_ml_item(&self) -> &MLItem {
        &self.base
    }

    /// Returns the artist's medialibrary identifier (`MLItem::getId`).
    pub const fn get_id(&self) -> MLItemId {
        self.base.get_id()
    }

    /// Returns the artist's display name (`MLArtist::getName`).
    pub fn get_name(&self) -> &str {
        &self.m_name
    }

    /// Returns the artist's short biography (`MLArtist::getShortBio`).
    pub fn get_short_bio(&self) -> &str {
        &self.m_short_bio
    }

    /// Returns the artist's small thumbnail MRL (`MLArtist::getCover`).
    pub fn get_cover(&self) -> &str {
        &self.m_cover
    }

    /// Returns the number of albums associated with this artist (`MLArtist::getNbAlbums`).
    pub const fn get_nb_albums(&self) -> u32 {
        self.m_nb_albums
    }

    /// Returns the number of tracks associated with this artist (`MLArtist::getNbTracks`).
    pub const fn get_nb_tracks(&self) -> u32 {
        self.m_nb_tracks
    }
}

impl From<&VlcMlArtist> for MLArtist {
    fn from(data: &VlcMlArtist) -> Self {
        Self::new(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artist_constructs_and_exposes_fields() {
        let raw = VlcMlArtist {
            id: 42,
            name: Some("The VideoLAN Quartet".to_string()),
            shortbio: Some("Chamber ensemble for codec testing.".to_string()),
            thumbnails: [
                VlcMlThumbnail::available("file:///covers/artist_42_small.jpg"),
                VlcMlThumbnail::available("file:///covers/artist_42_banner.jpg"),
            ],
            mb_id: Some("mbid-42".to_string()),
            nb_album: 3,
            nb_tracks: 27,
            nb_present_tracks: 25,
            is_favorite: true,
        };

        let artist = MLArtist::new(&raw);
        assert_eq!(artist.get_id(), MLItemId::new(42, VlcMlParentType::Artist));
        assert!(artist.get_id().is_valid());
        assert!(artist.get_id().has_parent());
        assert_eq!(artist.get_name(), "The VideoLAN Quartet");
        assert_eq!(artist.get_short_bio(), "Chamber ensemble for codec testing.");
        assert_eq!(artist.get_cover(), "file:///covers/artist_42_small.jpg");
        assert_eq!(artist.get_nb_albums(), 3);
        assert_eq!(artist.get_nb_tracks(), 27);
    }

    #[test]
    fn artist_handles_missing_strings_and_null_input() {
        let empty = VlcMlArtist {
            id: 7,
            ..VlcMlArtist::default()
        };
        let artist = MLArtist::from(&empty);
        assert_eq!(artist.get_name(), "");
        assert_eq!(artist.get_short_bio(), "");
        assert_eq!(artist.get_cover(), "");
        assert_eq!(artist.get_nb_albums(), 0);
        assert_eq!(artist.get_nb_tracks(), 0);

        let err = MLArtist::try_new(None).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn ml_item_id_roundtrips_display_and_parse() {
        let id = MLItemId::new(99, VlcMlParentType::Artist);
        let formatted = id.to_string();
        assert_eq!(formatted, "VLC_ML_PARENT_ARTIST - 99");
        let parsed: MLItemId = formatted.parse().expect("valid MLItemId");
        assert_eq!(parsed, id);

        let invalid = MLItemId::default();
        assert!(!invalid.is_valid());
        assert!(!invalid.has_parent());
        assert!(MLItemId::from_str("VLC_ML_PARENT_ARTIST - notanumber").is_err());
    }
}
