//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlalbum.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/medialibrary/mlalbum.hpp` (and `mlalbum.cpp`)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (GNU General Public License v2.0 or later)

use std::fmt;
use std::str::FromStr;

use crate::prelude::*;

/// Sentinel invalid medialibrary item identifier (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Medialibrary parent entity type (`enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum MlParentType {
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

impl MlParentType {
    /// Returns the upstream VLC C enum symbol name.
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

    /// Parses an upstream VLC C enum symbol name into `MlParentType`.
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

impl fmt::Display for MlParentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_vlc_name())
    }
}

/// Unique medialibrary item identifier (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct MlItemId {
    pub id: i64,
    pub item_type: MlParentType,
}

impl Default for MlItemId {
    fn default() -> Self {
        Self {
            id: INVALID_MLITEMID_ID,
            item_type: MlParentType::Unknown,
        }
    }
}

impl MlItemId {
    /// Creates a new `MlItemId` with the given numeric ID and parent type.
    pub const fn new(id: i64, item_type: MlParentType) -> Self {
        Self { id, item_type }
    }

    /// Returns `true` when `id` is not `INVALID_MLITEMID_ID`.
    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    /// Returns `true` when `item_type` is not `MlParentType::Unknown`.
    pub const fn has_parent(self) -> bool {
        !matches!(self.item_type, MlParentType::Unknown)
    }
}

impl fmt::Display for MlItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.item_type.as_vlc_name(), self.id)
    }
}

impl FromStr for MlItemId {
    type Err = VlcError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut parts = s.splitn(2, '-');
        let raw_type = parts
            .next()
            .ok_or_else(|| VlcError::InvalidArg("missing MlItemId type".into()))?
            .trim();
        let raw_id = parts
            .next()
            .ok_or_else(|| VlcError::InvalidArg("missing MlItemId numeric id".into()))?
            .trim();
        let id = raw_id
            .parse::<i64>()
            .map_err(|e| VlcError::InvalidArg(format!("invalid MlItemId id: {e}")))?;
        Ok(Self::new(id, MlParentType::from_vlc_name(raw_type)))
    }
}

/// Base medialibrary item (`MLItem`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlItem {
    id: MlItemId,
}

impl MlItem {
    /// Constructs a new `MlItem` with the given identifier.
    pub const fn new(id: MlItemId) -> Self {
        Self { id }
    }

    /// Returns the item's `MlItemId` (`MLItem::getId`).
    pub const fn get_id(&self) -> MlItemId {
        self.id
    }
}

/// Thumbnail size index (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlThumbnailSize {
    Small = 0,
    Banner = 1,
}

/// Thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

/// Medialibrary thumbnail descriptor (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlThumbnail {
    pub mrl: Option<String>,
    pub status: MlThumbnailStatus,
}

impl MlThumbnail {
    /// Creates an available thumbnail descriptor from an MRL.
    pub fn available(mrl: impl Into<String>) -> Self {
        Self {
            mrl: Some(mrl.into()),
            status: MlThumbnailStatus::Available,
        }
    }
}

/// Raw medialibrary album record (`vlc_ml_album_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub thumbnails: [MlThumbnail; 2],
    pub artist: Option<String>,
    pub artist_id: i64,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub nb_discs: u32,
    /// Duration in milliseconds (`i_duration`).
    pub duration_ms: i64,
    pub year: u32,
    pub is_favorite: bool,
}

/// Qt duration wrapper (`VLCDuration`) backed by `VlcTick`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct VlcDuration {
    ticks: VlcTick,
    valid: bool,
}

impl Default for VlcDuration {
    fn default() -> Self {
        Self::invalid()
    }
}

impl VlcDuration {
    /// Constructs an invalid `VLCDuration` (`VLCDuration::VLCDuration()`).
    pub const fn invalid() -> Self {
        Self {
            ticks: VLC_TICK_INVALID,
            valid: false,
        }
    }

    /// Constructs a valid `VLCDuration` from raw `VlcTick` units.
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks, valid: true }
    }

    /// Constructs a `VLCDuration` from milliseconds (`VLCDuration::fromMS`).
    pub const fn from_ms(ms: i64) -> Self {
        Self::from_ticks(vlc_tick_from_ms(ms))
    }

    /// Returns `true` if this duration holds a valid timestamp (`VLCDuration::valid`).
    pub const fn valid(self) -> bool {
        self.valid
    }

    /// Returns the underlying `VlcTick` (`VLCTick::toVLCTick`).
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    /// Converts the duration to milliseconds (`VLCDuration::asMilliseconds`).
    pub const fn as_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.ticks)
    }

    /// Converts the duration to whole seconds (`VLCDuration::asSeconds`).
    pub const fn as_seconds(self) -> i64 {
        sec_from_vlc_tick(self.ticks)
    }

    /// Formats the duration as `MM:SS` or `HH:MM:SS` (`VLCTick::formatHMS`).
    pub fn format_hms(self) -> String {
        if !self.valid {
            return "--:--".to_string();
        }
        let total_sec = self.as_seconds().max(0);
        let sec = total_sec % 60;
        let min = (total_sec / 60) % 60;
        let hour = total_sec / 3600;
        if hour == 0 {
            format!("{min:02}:{sec:02}")
        } else {
            format!("{hour:02}:{min:02}:{sec:02}")
        }
    }
}

/// Medialibrary album view model (`MLAlbum`, inheriting `MLItem`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlAlbum {
    base: MlItem,
    title: String,
    release_year: u32,
    short_summary: String,
    cover: String,
    main_artist: String,
    other_artists: Vec<String>,
    nb_tracks: u32,
    duration_ms: i64,
}

/// Upstream C++ class name alias (`MLAlbum`).
pub type MLAlbum = MlAlbum;

impl MlAlbum {
    /// Constructs an `MLAlbum` from a `vlc_ml_album_t` record (`MLAlbum::MLAlbum`).
    pub fn new(data: &VlcMlAlbum) -> Self {
        let cover = data.thumbnails[MlThumbnailSize::Small as usize]
            .mrl
            .clone()
            .unwrap_or_default();

        Self {
            base: MlItem::new(MlItemId::new(data.id, MlParentType::Album)),
            title: data.title.clone().unwrap_or_default(),
            release_year: data.year,
            short_summary: data.summary.clone().unwrap_or_default(),
            cover,
            main_artist: data.artist.clone().unwrap_or_default(),
            other_artists: Vec::new(),
            nb_tracks: data.nb_tracks,
            duration_ms: data.duration_ms,
        }
    }

    /// Returns the inherited `MLItemId` (`MLItem::getId`).
    pub const fn get_id(&self) -> MlItemId {
        self.base.get_id()
    }

    /// Returns the album title (`MLAlbum::getTitle`).
    pub fn get_title(&self) -> &str {
        &self.title
    }

    /// Returns the album release year (`MLAlbum::getReleaseYear`).
    pub const fn get_release_year(&self) -> u32 {
        self.release_year
    }

    /// Returns the album summary (`MLAlbum::getShortSummary`).
    pub fn get_short_summary(&self) -> &str {
        &self.short_summary
    }

    /// Returns the small cover thumbnail MRL (`MLAlbum::getCover`).
    pub fn get_cover(&self) -> &str {
        &self.cover
    }

    /// Returns the main artist name (`MLAlbum::getArtist`).
    pub fn get_artist(&self) -> &str {
        &self.main_artist
    }

    /// Returns secondary/featured artists (`m_otherArtists`).
    pub fn get_other_artists(&self) -> &[String] {
        &self.other_artists
    }

    /// Appends a secondary artist to `m_otherArtists`.
    pub fn add_other_artist(&mut self, artist: impl Into<String>) {
        self.other_artists.push(artist.into());
    }

    /// Returns the track count (`MLAlbum::getNbTracks`).
    pub const fn get_nb_tracks(&self) -> u32 {
        self.nb_tracks
    }

    /// Returns the total album duration as `VLCDuration` (`MLAlbum::getDuration`).
    pub const fn get_duration(&self) -> VlcDuration {
        VlcDuration::from_ms(self.duration_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructs_album_from_vlc_ml_album() {
        let raw = VlcMlAlbum {
            id: 42,
            title: Some("Kind of Blue".to_string()),
            summary: Some("Modal jazz landmark".to_string()),
            thumbnails: [
                MlThumbnail::available("file:///covers/kob_small.jpg"),
                MlThumbnail::default(),
            ],
            artist: Some("Miles Davis".to_string()),
            artist_id: 7,
            nb_tracks: 5,
            nb_present_tracks: 5,
            nb_discs: 1,
            duration_ms: 2_725_000,
            year: 1959,
            is_favorite: true,
        };

        let album = MLAlbum::new(&raw);
        assert_eq!(album.get_id(), MlItemId::new(42, MlParentType::Album));
        assert!(album.get_id().is_valid());
        assert!(album.get_id().has_parent());
        assert_eq!(album.get_title(), "Kind of Blue");
        assert_eq!(album.get_release_year(), 1959);
        assert_eq!(album.get_short_summary(), "Modal jazz landmark");
        assert_eq!(album.get_cover(), "file:///covers/kob_small.jpg");
        assert_eq!(album.get_artist(), "Miles Davis");
        assert_eq!(album.get_nb_tracks(), 5);
        assert!(album.get_other_artists().is_empty());

        let dur = album.get_duration();
        assert!(dur.valid());
        assert_eq!(dur.as_milliseconds(), 2_725_000);
        assert_eq!(dur.as_seconds(), 2_725);
        assert_eq!(dur.to_vlc_tick(), vlc_tick_from_ms(2_725_000));
        assert_eq!(dur.format_hms(), "45:25");
    }

    #[test]
    fn handles_missing_optional_fields_and_other_artists() {
        let raw = VlcMlAlbum {
            id: 0,
            duration_ms: 0,
            ..VlcMlAlbum::default()
        };

        let mut album = MlAlbum::new(&raw);
        assert!(!album.get_id().is_valid());
        assert_eq!(album.get_id().item_type, MlParentType::Album);
        assert_eq!(album.get_title(), "");
        assert_eq!(album.get_short_summary(), "");
        assert_eq!(album.get_cover(), "");
        assert_eq!(album.get_artist(), "");
        assert_eq!(album.get_release_year(), 0);
        assert_eq!(album.get_nb_tracks(), 0);

        album.add_other_artist("John Coltrane");
        album.add_other_artist("Bill Evans");
        assert_eq!(album.get_other_artists(), &["John Coltrane", "Bill Evans"]);
    }

    #[test]
    fn ml_item_id_roundtrips_string_representation() {
        let id = MlItemId::new(128, MlParentType::Album);
        let serialized = id.to_string();
        assert_eq!(serialized, "VLC_ML_PARENT_ALBUM - 128");
        let parsed = MlItemId::from_str(&serialized).expect("valid serialized MlItemId");
        assert_eq!(parsed, id);

        let invalid = MlItemId::default();
        assert!(!invalid.is_valid());
        assert!(!invalid.has_parent());
        assert!(MlItemId::from_str("not-a-number").is_err());

        assert!(MlItemId::new(1, MlParentType::Album) < MlItemId::new(2, MlParentType::Album));
        assert!(MlItemId::new(1, MlParentType::Album) < MlItemId::new(1, MlParentType::Artist));
    }

    #[test]
    fn vlc_duration_invalid_and_hms_formatting() {
        let invalid = VlcDuration::invalid();
        assert!(!invalid.valid());
        assert_eq!(invalid.to_vlc_tick(), VLC_TICK_INVALID);
        assert_eq!(invalid.format_hms(), "--:--");

        let long = VlcDuration::from_ms(3_723_000);
        assert_eq!(long.format_hms(), "01:02:03");
    }
}
