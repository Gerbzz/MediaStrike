//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlplaylist.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/medialibrary/mlplaylist.cpp` (with companion
//!   declarations from `modules/gui/qt/medialibrary/mlplaylist.hpp`,
//!   `modules/gui/qt/medialibrary/mlqmltypes.hpp`, `modules/gui/qt/util/vlctick.hpp`,
//!   and `include/vlc_media_library.h`).
//! - Copyright (C) 2019–2021 VLC authors and VideoLAN.
//! - Licensed under the GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   / GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later` for
//!   core media library headers).

use std::cmp::Ordering;
use std::fmt;

use crate::prelude::*;

/// Sentinel invalid media-library item identifier (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Helper mirroring VLC's Qt `qfu(const char*)`: converts an optional C string
/// into an owned UTF-8 `String`, returning an empty string for `None` (NULL).
#[inline]
pub fn qfu(s: Option<&str>) -> String {
    s.unwrap_or_default().to_owned()
}

/// Media library parent entity kind (`enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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
    /// Returns the upstream C enumerator string used by `MLItemId::toString`.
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

    /// Parses an upstream `VLC_ML_PARENT_*` enumerator string.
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

impl fmt::Display for VlcMlParentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_c_name())
    }
}

/// Playlist content filter kind (`enum vlc_ml_playlist_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlPlaylistType {
    /// Playlist containing any kind of tracks (`VLC_ML_PLAYLIST_TYPE_ALL`).
    #[default]
    All = 0,
    /// Playlist containing at least one audio track (`VLC_ML_PLAYLIST_TYPE_AUDIO`).
    Audio = 1,
    /// Playlist containing at least one video track (`VLC_ML_PLAYLIST_TYPE_VIDEO`).
    Video = 2,
    /// Playlist containing audio tracks only (`VLC_ML_PLAYLIST_TYPE_AUDIO_ONLY`).
    AudioOnly = 3,
    /// Playlist containing video tracks only (`VLC_ML_PLAYLIST_TYPE_VIDEO_ONLY`).
    VideoOnly = 4,
}

/// Typed identifier for a Qt medialibrary item (`MLItemId` in `mlqmltypes.hpp`).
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
    fn cmp(&self, other: &Self) -> Ordering {
        self.id.cmp(&other.id)
    }
}

impl PartialOrd for MLItemId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for MLItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.parent_type.as_c_name(), self.id)
    }
}

impl MLItemId {
    /// Constructs a new `MLItemId` from an item ID and parent type.
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    /// Returns `true` when `id != INVALID_MLITEMID_ID`.
    pub const fn is_valid(&self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    /// Returns `true` when `parent_type != VlcMlParentType::Unknown`.
    pub const fn has_parent(&self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }

    /// Parses a serialized `<TYPE> - <ID>` string (`MLItemId::fromString`).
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
        Self {
            id: item_id,
            parent_type: VlcMlParentType::from_c_name(raw_type.trim()),
        }
    }
}

/// Base wrapper mirroring `MLItem` (`modules/gui/qt/medialibrary/mlqmltypes.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MLItem {
    id: MLItemId,
}

impl MLItem {
    /// Creates an `MLItem` holding `id`.
    pub const fn new(id: MLItemId) -> Self {
        Self { id }
    }

    /// Returns the item's `MLItemId` (`MLItem::getId`).
    pub const fn get_id(&self) -> MLItemId {
        self.id
    }
}

/// Duration value object mirroring Qt `VLCDuration` (`modules/gui/qt/util/vlctick.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VLCDuration {
    ticks: VlcTick,
    valid: bool,
}

impl VLCDuration {
    /// Constructs an invalid `VLCDuration` (`VLCDuration()`).
    pub const fn invalid() -> Self {
        Self {
            ticks: 0,
            valid: false,
        }
    }

    /// Constructs a valid `VLCDuration` from raw `VlcTick` microseconds.
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks, valid: true }
    }

    /// Constructs a valid `VLCDuration` from milliseconds (`VLCDuration::fromMS`).
    pub const fn from_ms(ms: i64) -> Self {
        Self {
            ticks: vlc_tick_from_ms(ms),
            valid: true,
        }
    }

    /// Returns whether the duration holds a valid value (`VLCDuration::valid`).
    pub const fn valid(&self) -> bool {
        self.valid
    }

    /// Returns the underlying `VlcTick` value (`VLCTick::toVLCTick`).
    pub const fn to_vlc_tick(&self) -> VlcTick {
        self.ticks
    }

    /// Returns the duration in whole milliseconds (`VLCDuration::asMilliseconds`).
    pub const fn as_milliseconds(&self) -> i64 {
        ms_from_vlc_tick(self.ticks)
    }

    /// Returns the duration in whole seconds (`VLCDuration::asSeconds`).
    pub const fn as_seconds(&self) -> i64 {
        sec_from_vlc_tick(self.ticks)
    }

    /// Returns the duration in fractional seconds (`VLCDuration::toSecf`).
    pub fn to_secf(&self) -> f64 {
        self.ticks as f64 / CLOCK_FREQ as f64
    }
}

/// C medialibrary playlist descriptor (`vlc_ml_playlist_t` in `include/vlc_media_library.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlPlaylist {
    pub i_id: i64,
    pub psz_name: Option<String>,
    pub psz_mrl: Option<String>,
    pub psz_artwork_mrl: Option<String>,
    pub i_nb_media: u32,
    pub i_nb_video: u32,
    pub i_nb_audio: u32,
    pub i_nb_unknown: u32,
    pub i_nb_present_media: u32,
    pub i_nb_present_video: u32,
    pub i_nb_present_audio: u32,
    pub i_nb_present_unknown: u32,
    pub i_creation_date: u32,
    /// Total duration in milliseconds (`i_duration`).
    pub i_duration: i64,
    pub i_nb_duration_unknown: u32,
    pub b_is_read_only: bool,
    pub b_is_favorite: bool,
}

/// Qt medialibrary playlist item (`MLPlaylist` in `modules/gui/qt/medialibrary/mlplaylist.cpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MLPlaylist {
    base: MLItem,
    name: String,
    duration: i64,
    count: u32,
    nb_audio: u32,
    nb_video: u32,
    nb_unknown: u32,
}

impl MLPlaylist {
    /// Constructs an `MLPlaylist` from a `VlcMlPlaylist` descriptor
    /// (`MLPlaylist::MLPlaylist(const vlc_ml_playlist_t * data)`).
    pub fn new(data: &VlcMlPlaylist) -> Self {
        Self {
            base: MLItem::new(MLItemId::new(data.i_id, VlcMlParentType::Playlist)),
            name: qfu(data.psz_name.as_deref()),
            duration: data.i_duration,
            count: data.i_nb_media,
            nb_audio: data.i_nb_audio,
            nb_video: data.i_nb_video,
            nb_unknown: data.i_nb_unknown,
        }
    }

    /// Checked constructor returning `VlcError::InvalidArg` if `data` is `None`.
    pub fn try_from_raw(data: Option<&VlcMlPlaylist>) -> VlcResult<Self> {
        match data {
            Some(playlist) => Ok(Self::new(playlist)),
            None => Err(VlcError::InvalidArg(
                "MLPlaylist requires a non-null vlc_ml_playlist_t".to_owned(),
            )),
        }
    }

    /// Returns the medialibrary item ID (`MLItem::getId`).
    pub const fn get_id(&self) -> MLItemId {
        self.base.get_id()
    }

    /// Returns the playlist name (`MLPlaylist::getName`).
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// Sets the playlist name (`MLPlaylist::setName`).
    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }

    /// Returns the playlist duration as a `VLCDuration` (`MLPlaylist::getDuration`).
    pub const fn get_duration(&self) -> VLCDuration {
        VLCDuration::from_ms(self.duration)
    }

    /// Returns the total media item count (`MLPlaylist::getCount`).
    pub const fn get_count(&self) -> u32 {
        self.count
    }

    /// Returns the audio track count (`MLPlaylist::getNbAudio`).
    pub const fn get_nb_audio(&self) -> u32 {
        self.nb_audio
    }

    /// Returns the video track count (`MLPlaylist::getNbVideo`).
    pub const fn get_nb_video(&self) -> u32 {
        self.nb_video
    }

    /// Returns the unknown-type item count (`MLPlaylist::getNbUnknown`).
    pub const fn get_nb_unknown(&self) -> u32 {
        self.nb_unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_playlist() -> VlcMlPlaylist {
        VlcMlPlaylist {
            i_id: 42,
            psz_name: Some("Favorites".to_owned()),
            psz_mrl: Some("file:///playlists/favorites.m3u8".to_owned()),
            psz_artwork_mrl: None,
            i_nb_media: 12,
            i_nb_video: 3,
            i_nb_audio: 8,
            i_nb_unknown: 1,
            i_nb_present_media: 12,
            i_nb_present_video: 3,
            i_nb_present_audio: 8,
            i_nb_present_unknown: 1,
            i_creation_date: 1_700_000_000,
            i_duration: 185_500,
            i_nb_duration_unknown: 0,
            b_is_read_only: false,
            b_is_favorite: true,
        }
    }

    #[test]
    fn constructs_playlist_fields_and_parent_id() {
        let raw = sample_playlist();
        let pl = MLPlaylist::new(&raw);

        assert_eq!(
            pl.get_id(),
            MLItemId::new(42, VlcMlParentType::Playlist)
        );
        assert!(pl.get_id().is_valid());
        assert!(pl.get_id().has_parent());
        assert_eq!(pl.get_name(), "Favorites");
        assert_eq!(pl.get_count(), 12);
        assert_eq!(pl.get_nb_audio(), 8);
        assert_eq!(pl.get_nb_video(), 3);
        assert_eq!(pl.get_nb_unknown(), 1);
    }

    #[test]
    fn set_name_updates_and_none_name_defaults_to_empty() {
        let mut raw = sample_playlist();
        raw.psz_name = None;

        let mut pl = MLPlaylist::new(&raw);
        assert_eq!(pl.get_name(), "");

        pl.set_name("Late Night Mix");
        assert_eq!(pl.get_name(), "Late Night Mix");
    }

    #[test]
    fn get_duration_converts_milliseconds_to_vlc_duration() {
        let raw = sample_playlist();
        let pl = MLPlaylist::new(&raw);
        let dur = pl.get_duration();

        assert!(dur.valid());
        assert_eq!(dur.as_milliseconds(), 185_500);
        assert_eq!(dur.as_seconds(), 185);
        assert_eq!(dur.to_vlc_tick(), vlc_tick_from_ms(185_500));
        assert!((dur.to_secf() - 185.5).abs() < 1e-9);
    }

    #[test]
    fn mlitemid_serialization_roundtrip_and_try_from_raw() {
        let id = MLItemId::new(99, VlcMlParentType::Playlist);
        let serialized = id.to_string();
        assert_eq!(serialized, "VLC_ML_PARENT_PLAYLIST - 99");
        assert_eq!(MLItemId::from_serialized(&serialized), id);
        assert!(!MLItemId::default().is_valid());
        assert!(MLPlaylist::try_from_raw(None).is_err());
    }
}
