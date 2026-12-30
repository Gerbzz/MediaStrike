//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlfolder.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/medialibrary/mlfolder.hpp` (and `mlfolder.cpp`)
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - Author: Benjamin Arnaud <bunjee@omega.gg>
//! - License: GPL-2.0-or-later (within VLC's LGPL-2.1-or-later / GPL-2.0-or-later codebase)
//!
//! Provides self-contained pure-Rust equivalents of `MLFolder` (inheriting
//! `MLItem` / `MLItemId`), `VLCDuration`, and `vlc_ml_folder_t` without raw C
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

/// Raw medialibrary folder descriptor (`vlc_ml_folder_t` in `include/vlc_media_library.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFolder {
    /// Folder identifier (`i_id`).
    pub id: i64,
    /// Folder display name (`psz_name`).
    pub name: Option<String>,
    /// Folder MRL; `None` when `present` is `false` (`psz_mrl`).
    pub mrl: Option<String>,
    /// Total media count (`i_nb_media`).
    pub nb_media: u32,
    /// Video item count (`i_nb_video`).
    pub nb_video: u32,
    /// Audio item count (`i_nb_audio`).
    pub nb_audio: u32,
    /// Sum of member durations in milliseconds (`i_duration`).
    pub duration_ms: i64,
    /// Folder favorite flag (`b_is_favorite`).
    pub is_favorite: bool,
    /// Folder presence state (`b_present`).
    pub present: bool,
    /// Folder exclusion/banned state (`b_banned`).
    pub banned: bool,
}

/// Medialibrary folder view model (`class MLFolder : public MLItem`).
///
/// Mirrors `modules/gui/qt/medialibrary/mlfolder.hpp` and its constructor/accessors
/// in `mlfolder.cpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MLFolder {
    base: MLItem,
    m_present: bool,
    m_banned: bool,
    m_title: String,
    m_mrl: String,
    m_duration: i64,
    m_count: u32,
    m_audio_count: u32,
    m_video_count: u32,
}

/// Snake/Pascal alias matching Rust naming conventions.
pub type MlFolder = MLFolder;

impl Default for MLFolder {
    fn default() -> Self {
        Self::new(&VlcMlFolder::default())
    }
}

impl MLFolder {
    /// Constructs an `MLFolder` from a `vlc_ml_folder_t` record (`MLFolder::MLFolder`).
    pub fn new(data: &VlcMlFolder) -> Self {
        Self {
            base: MLItem::new(MLItemId::new(data.id, VlcMlParentType::Folder)),
            m_present: data.present,
            m_banned: data.banned,
            m_title: data.name.clone().unwrap_or_default(),
            m_mrl: data.mrl.clone().unwrap_or_default(),
            m_duration: data.duration_ms,
            m_count: data.nb_media,
            m_audio_count: data.nb_audio,
            m_video_count: data.nb_video,
        }
    }

    /// Checked constructor mirroring null-pointer validation for optional C pointers.
    pub fn try_new(data: Option<&VlcMlFolder>) -> VlcResult<Self> {
        let folder = data.ok_or_else(|| {
            VlcError::InvalidArg("MLFolder requires a non-null vlc_ml_folder_t".to_string())
        })?;
        Ok(Self::new(folder))
    }

    /// Returns a reference to the inherited `MLItem` base.
    pub const fn as_ml_item(&self) -> &MLItem {
        &self.base
    }

    /// Returns the inherited `MLItemId` (`MLItem::getId`).
    pub const fn get_id(&self) -> MLItemId {
        self.base.get_id()
    }

    /// Returns whether the folder is currently present on storage (`MLFolder::isPresent`).
    pub const fn is_present(&self) -> bool {
        self.m_present
    }

    /// Returns whether the folder has been excluded/banned by the user (`MLFolder::isBanned`).
    pub const fn is_banned(&self) -> bool {
        self.m_banned
    }

    /// Returns the folder display title (`MLFolder::getTitle`).
    pub fn get_title(&self) -> &str {
        &self.m_title
    }

    /// Returns the folder MRL (`MLFolder::getMRL`).
    pub fn get_mrl(&self) -> &str {
        &self.m_mrl
    }

    /// Returns the aggregate duration of all media in the folder (`MLFolder::getDuration`).
    pub const fn get_duration(&self) -> VLCDuration {
        VLCDuration::from_ms(self.m_duration)
    }

    /// Returns the total media item count in the folder (`MLFolder::getCount`).
    pub const fn get_count(&self) -> u32 {
        self.m_count
    }

    /// Returns the audio item count in the folder (`MLFolder::getAudioCount`).
    pub const fn get_audio_count(&self) -> u32 {
        self.m_audio_count
    }

    /// Returns the video item count in the folder (`MLFolder::getVideoCount`).
    pub const fn get_video_count(&self) -> u32 {
        self.m_video_count
    }
}

impl From<&VlcMlFolder> for MLFolder {
    fn from(data: &VlcMlFolder) -> Self {
        Self::new(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_constructs_and_exposes_all_fields() {
        let raw = VlcMlFolder {
            id: 17,
            name: Some("Concerts".to_string()),
            mrl: Some("file:///media/Concerts".to_string()),
            nb_media: 12,
            nb_video: 4,
            nb_audio: 8,
            duration_ms: 5_432_000,
            is_favorite: true,
            present: true,
            banned: false,
        };

        let folder = MLFolder::new(&raw);
        assert_eq!(folder.get_id(), MLItemId::new(17, VlcMlParentType::Folder));
        assert!(folder.get_id().is_valid());
        assert!(folder.get_id().has_parent());
        assert_eq!(folder.as_ml_item().get_id(), folder.get_id());
        assert!(folder.is_present());
        assert!(!folder.is_banned());
        assert_eq!(folder.get_title(), "Concerts");
        assert_eq!(folder.get_mrl(), "file:///media/Concerts");
        assert_eq!(folder.get_count(), 12);
        assert_eq!(folder.get_audio_count(), 8);
        assert_eq!(folder.get_video_count(), 4);

        let dur = folder.get_duration();
        assert!(dur.valid());
        assert_eq!(dur.as_milliseconds(), 5_432_000);
        assert_eq!(dur.as_seconds(), 5_432);
        assert_eq!(dur.to_vlc_tick(), vlc_tick_from_ms(5_432_000));
        assert_eq!(dur.format_hms(), "01:30:32");
    }

    #[test]
    fn folder_handles_absent_banned_and_null_fields() {
        let raw = VlcMlFolder {
            id: 33,
            name: None,
            mrl: None,
            nb_media: 0,
            nb_video: 0,
            nb_audio: 0,
            duration_ms: 0,
            is_favorite: false,
            present: false,
            banned: true,
        };

        let folder = MLFolder::from(&raw);
        assert!(!folder.is_present());
        assert!(folder.is_banned());
        assert_eq!(folder.get_title(), "");
        assert_eq!(folder.get_mrl(), "");
        assert_eq!(folder.get_count(), 0);
        assert_eq!(folder.get_audio_count(), 0);
        assert_eq!(folder.get_video_count(), 0);
        assert_eq!(folder.get_duration().as_milliseconds(), 0);

        let err = MLFolder::try_new(None).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn folder_item_id_roundtrips_display_and_parse() {
        let id = MLItemId::new(256, VlcMlParentType::Folder);
        let text = id.to_string();
        assert_eq!(text, "VLC_ML_PARENT_FOLDER - 256");

        let parsed: MLItemId = text.parse().expect("valid MLItemId string");
        assert_eq!(parsed, id);

        let default_id = MLItemId::default();
        assert!(!default_id.is_valid());
        assert!(!default_id.has_parent());
        assert!(MLItemId::from_str("VLC_ML_PARENT_FOLDER").is_err());
        assert!(MLItemId::from_str("VLC_ML_PARENT_FOLDER - abc").is_err());
    }

    #[test]
    fn duration_handles_invalid_and_subhour_formatting() {
        let invalid = VLCDuration::invalid();
        assert!(!invalid.valid());
        assert_eq!(invalid.to_vlc_tick(), VLC_TICK_INVALID);
        assert_eq!(invalid.format_hms(), "--:--");

        let short = VLCDuration::from_ms(125_000);
        assert!(short.valid());
        assert_eq!(short.as_seconds(), 125);
        assert_eq!(short.format_hms(), "02:05");
    }
}
