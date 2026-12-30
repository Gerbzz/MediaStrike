//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlplaylist.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/medialibrary/mlplaylist.hpp` (and `mlplaylist.cpp` / `mlqmltypes.hpp`)
//! - Copyright (C) 2019-2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (within VLC's LGPL-2.1-or-later / GPL-2.0-or-later codebase)
//!
//! Provides self-contained pure-Rust equivalents of `MLPlaylist` (inheriting
//! `MLItem` / `MLItemId`), `VLCDuration`, and `vlc_ml_playlist_t` without raw C
//! pointers or Qt/QML FFI.

use std::fmt;
use std::str::FromStr;

use crate::prelude::*;

/// Sentinel invalid medialibrary item identifier (`INVALID_MLITEMID_ID` in `mlqmltypes.hpp`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Medialibrary parent entity type (`enum vlc_ml_parent_type`).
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
    /// Returns the upstream VLC C enumerator symbol name (`MLItemId::toString`).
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

impl fmt::Display for VlcMlParentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_vlc_name())
    }
}

/// Unique medialibrary item identifier (`MLItemId` in `mlqmltypes.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MLItemId {
    pub id: i64,
    pub parent_type: VlcMlParentType,
}

/// Snake/Pascal alias matching Rust naming conventions.
pub type MlItemId = MLItemId;

impl MLItemId {
    /// Constructs a new `MLItemId` from a numeric ID and parent type.
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    /// Returns `true` when `id != INVALID_MLITEMID_ID` (`MLItemId::isValid`).
    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    /// Returns `true` when `parent_type != VlcMlParentType::Unknown` (`MLItemId::hasParent`).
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

/// Snake/Pascal alias matching Rust naming conventions.
pub type MlItem = MLItem;

impl MLItem {
    /// Constructs an `MLItem` wrapping `id` (`MLItem::MLItem`).
    pub const fn new(id: MLItemId) -> Self {
        Self { m_id: id }
    }

    /// Returns the item's `MLItemId` (`MLItem::getId`).
    pub const fn get_id(&self) -> MLItemId {
        self.m_id
    }
}

/// Qt duration wrapper (`VLCDuration` in `util/vlctick.hpp`) backed by `VlcTick`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct VLCDuration {
    ticks: VlcTick,
    valid: bool,
}

/// Snake/Pascal alias matching Rust naming conventions.
pub type VlcDuration = VLCDuration;

impl Default for VLCDuration {
    fn default() -> Self {
        Self::invalid()
    }
}

impl VLCDuration {
    /// Constructs an invalid `VLCDuration` (`VLCDuration::VLCDuration()`).
    pub const fn invalid() -> Self {
        Self {
            ticks: VLC_TICK_INVALID,
            valid: false,
        }
    }

    /// Constructs a valid `VLCDuration` from raw `VlcTick` units (`VLCDuration(vlc_tick_t)`).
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

/// Raw medialibrary playlist descriptor (`vlc_ml_playlist_t` in `include/vlc_media_library.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlPlaylist {
    /// Playlist identifier (`i_id`).
    pub id: i64,
    /// Playlist display name (`psz_name`).
    pub name: Option<String>,
    /// Playlist MRL (`psz_mrl`).
    pub mrl: Option<String>,
    /// Playlist artwork MRL (`psz_artwork_mrl`).
    pub artwork_mrl: Option<String>,
    /// Total media count (`i_nb_media`).
    pub nb_media: u32,
    /// Video item count (`i_nb_video`).
    pub nb_video: u32,
    /// Audio item count (`i_nb_audio`).
    pub nb_audio: u32,
    /// Unknown-type item count (`i_nb_unknown`).
    pub nb_unknown: u32,
    /// Present media count (`i_nb_present_media`).
    pub nb_present_media: u32,
    /// Present video item count (`i_nb_present_video`).
    pub nb_present_video: u32,
    /// Present audio item count (`i_nb_present_audio`).
    pub nb_present_audio: u32,
    /// Present unknown-type item count (`i_nb_present_unknown`).
    pub nb_present_unknown: u32,
    /// Playlist creation timestamp (`i_creation_date`).
    pub creation_date: u32,
    /// Sum of member durations in milliseconds (`i_duration`).
    pub duration_ms: i64,
    /// Count of items with unknown duration (`i_nb_duration_unknown`).
    pub nb_duration_unknown: u32,
    /// Read-only playlist flag (`b_is_read_only`).
    pub is_read_only: bool,
    /// Favorite playlist flag (`b_is_favorite`).
    pub is_favorite: bool,
}

/// Medialibrary playlist view model (`class MLPlaylist : public MLItem`).
///
/// Mirrors `modules/gui/qt/medialibrary/mlplaylist.hpp` and its constructor/accessors
/// in `mlplaylist.cpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MLPlaylist {
    base: MLItem,
    m_name: String,
    m_duration: i64,
    m_count: u32,
    m_nb_audio: u32,
    m_nb_video: u32,
    m_nb_unknown: u32,
}

/// Snake/Pascal alias matching Rust naming conventions.
pub type MlPlaylist = MLPlaylist;

impl Default for MLPlaylist {
    fn default() -> Self {
        Self::new(&VlcMlPlaylist::default())
    }
}

impl MLPlaylist {
    /// Constructs an `MLPlaylist` from a `vlc_ml_playlist_t` record (`MLPlaylist::MLPlaylist`).
    pub fn new(data: &VlcMlPlaylist) -> Self {
        Self {
            base: MLItem::new(MLItemId::new(data.id, VlcMlParentType::Playlist)),
            m_name: data.name.clone().unwrap_or_default(),
            m_duration: data.duration_ms,
            m_count: data.nb_media,
            m_nb_audio: data.nb_audio,
            m_nb_video: data.nb_video,
            m_nb_unknown: data.nb_unknown,
        }
    }

    /// Checked constructor mirroring null-pointer validation for optional C pointers.
    pub fn try_new(data: Option<&VlcMlPlaylist>) -> VlcResult<Self> {
        let playlist = data.ok_or_else(|| {
            VlcError::InvalidArg("MLPlaylist requires a non-null vlc_ml_playlist_t".to_string())
        })?;
        Ok(Self::new(playlist))
    }

    /// Returns a reference to the inherited `MLItem` base.
    pub const fn as_ml_item(&self) -> &MLItem {
        &self.base
    }

    /// Returns the inherited `MLItemId` (`MLItem::getId`).
    pub const fn get_id(&self) -> MLItemId {
        self.base.get_id()
    }

    /// Returns the playlist name (`MLPlaylist::getName`).
    pub fn get_name(&self) -> &str {
        &self.m_name
    }

    /// Updates the playlist name (`MLPlaylist::setName`).
    pub fn set_name(&mut self, name: impl Into<String>) {
        self.m_name = name.into();
    }

    /// Returns the playlist duration (`MLPlaylist::getDuration`).
    pub const fn get_duration(&self) -> VLCDuration {
        VLCDuration::from_ms(self.m_duration)
    }

    /// Returns the total media item count (`MLPlaylist::getCount`).
    pub const fn get_count(&self) -> u32 {
        self.m_count
    }

    /// Returns the audio item count (`MLPlaylist::getNbAudio`).
    pub const fn get_nb_audio(&self) -> u32 {
        self.m_nb_audio
    }

    /// Returns the video item count (`MLPlaylist::getNbVideo`).
    pub const fn get_nb_video(&self) -> u32 {
        self.m_nb_video
    }

    /// Returns the unknown-media item count (`MLPlaylist::getNbUnknown`).
    pub const fn get_nb_unknown(&self) -> u32 {
        self.m_nb_unknown
    }
}

impl From<&VlcMlPlaylist> for MLPlaylist {
    fn from(data: &VlcMlPlaylist) -> Self {
        Self::new(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_constructs_and_exposes_all_fields() {
        let raw = VlcMlPlaylist {
            id: 42,
            name: Some("Road Trip Mix".to_string()),
            mrl: Some("file:///playlists/roadtrip.m3u8".to_string()),
            artwork_mrl: None,
            nb_media: 12,
            nb_video: 3,
            nb_audio: 8,
            nb_unknown: 1,
            duration_ms: 3_723_000,
            ..Default::default()
        };

        let playlist = MLPlaylist::new(&raw);

        assert_eq!(playlist.get_id(), MLItemId::new(42, VlcMlParentType::Playlist));
        assert!(playlist.get_id().is_valid());
        assert!(playlist.get_id().has_parent());
        assert_eq!(playlist.get_name(), "Road Trip Mix");
        assert_eq!(playlist.get_count(), 12);
        assert_eq!(playlist.get_nb_audio(), 8);
        assert_eq!(playlist.get_nb_video(), 3);
        assert_eq!(playlist.get_nb_unknown(), 1);
        assert!(playlist.get_duration().valid());
        assert_eq!(playlist.get_duration().as_milliseconds(), 3_723_000);
        assert_eq!(playlist.get_duration().format_hms(), "01:02:03");
    }

    #[test]
    fn playlist_set_name_updates_and_handles_missing_name() {
        let raw = VlcMlPlaylist {
            id: 7,
            name: None,
            duration_ms: 95_000,
            ..Default::default()
        };
        let mut playlist = MLPlaylist::from(&raw);
        assert_eq!(playlist.get_name(), "");

        playlist.set_name("Late Night Synth");
        assert_eq!(playlist.get_name(), "Late Night Synth");
        assert_eq!(playlist.get_duration().format_hms(), "01:35");
    }

    #[test]
    fn try_new_rejects_none_and_item_id_roundtrips() {
        let err = MLPlaylist::try_new(None).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let id = MLItemId::new(99, VlcMlParentType::Playlist);
        let serialized = id.to_string();
        assert_eq!(serialized, "VLC_ML_PARENT_PLAYLIST - 99");
        assert_eq!(MLItemId::from_str(&serialized).unwrap(), id);
        assert!(!MLItemId::default().is_valid());
        assert!(!MLItemId::default().has_parent());
    }
}
