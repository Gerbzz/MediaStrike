//! Pure-Rust port of upstream `videolan/vlc` source file:
//! `modules/gui/qt/medialibrary/mlfolder.cpp` (and its companion header
//! `modules/gui/qt/medialibrary/mlfolder.hpp`).
//!
//! Copyright (C) 2021 VLC authors and VideoLAN
//! Upstream author: Benjamin Arnaud <bunjee@omega.gg>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU General Public License for more details.

use std::fmt;
use std::str::FromStr;

use crate::prelude::*;

/// Sentinel ID for an invalid media-library item (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Parent entity kind in the VLC media library (`enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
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
    /// Returns the upstream C constant name for this parent type.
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

    /// Parses an upstream `VLC_ML_PARENT_*` identifier string.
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

/// Unique media-library item identifier (`MLItemId` from `mlqmltypes.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct MlItemId {
    pub id: i64,
    pub parent_type: VlcMlParentType,
}

impl Default for MlItemId {
    fn default() -> Self {
        Self {
            id: INVALID_MLITEMID_ID,
            parent_type: VlcMlParentType::Unknown,
        }
    }
}

impl MlItemId {
    /// Constructs a new `MlItemId` with the given numeric ID and parent type.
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

impl fmt::Display for MlItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.parent_type.as_vlc_name(), self.id)
    }
}

impl FromStr for MlItemId {
    type Err = VlcError;

    /// Parses `"<TYPE> - <ID>"` matching `MLItemId::fromString`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut parts = s.split('-');
        let Some(raw_type) = parts.next() else {
            return Err(VlcError::InvalidArg("missing parent type".to_string()));
        };
        let Some(raw_id) = parts.next() else {
            return Err(VlcError::InvalidArg("missing item id".to_string()));
        };
        if parts.next().is_some() {
            return Err(VlcError::InvalidArg("unexpected extra '-' in MLItemId".to_string()));
        }

        let item_id = raw_id
            .trim()
            .parse::<i64>()
            .map_err(|_| VlcError::InvalidArg(format!("invalid MLItemId integer: {raw_id}")))?;
        let parent_type = VlcMlParentType::from_vlc_name(raw_type);
        Ok(Self::new(item_id, parent_type))
    }
}

/// Duration wrapper matching `VLCDuration` (`modules/gui/qt/util/vlctick.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct VlcDuration {
    ticks: VlcTick,
    valid: bool,
}

impl VlcDuration {
    /// Creates an invalid/unset `VlcDuration` (`VLCDuration::VLCDuration()`).
    pub const fn invalid() -> Self {
        Self {
            ticks: 0,
            valid: false,
        }
    }

    /// Creates a valid `VlcDuration` from microsecond VLC ticks (`VLCDuration(vlc_tick_t)`).
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks, valid: true }
    }

    /// Creates a valid `VlcDuration` from milliseconds (`VLCDuration::fromMS(int64_t ms)`).
    pub const fn from_ms(ms: i64) -> Self {
        Self::from_ticks(vlc_tick_from_ms(ms))
    }

    /// Returns the underlying `VlcTick` value (`toVLCTick()`).
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    /// Returns the duration in milliseconds (`asMilliseconds()`).
    pub const fn as_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.ticks)
    }

    /// Returns the duration in whole seconds (`asSeconds()`).
    pub const fn as_seconds(self) -> i64 {
        sec_from_vlc_tick(self.ticks)
    }

    /// Returns `true` if this duration holds a valid value (`valid()`).
    pub const fn valid(self) -> bool {
        self.valid
    }
}

/// Raw C-struct analogue of `vlc_ml_folder_t` from `include/vlc_media_library.h`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFolderData {
    /// Folder ID in the media library (`i_id`).
    pub id: i64,
    /// Folder display name (`psz_name`).
    pub name: Option<String>,
    /// Folder MRL; `None` when not present (`psz_mrl`).
    pub mrl: Option<String>,
    /// Total media count (`i_nb_media`).
    pub nb_media: u32,
    /// Video count (`i_nb_video`).
    pub nb_video: u32,
    /// Audio count (`i_nb_audio`).
    pub nb_audio: u32,
    /// Sum of member durations in milliseconds (`i_duration`).
    pub duration_ms: i64,
    /// Whether the folder is marked favorite (`b_is_favorite`).
    pub is_favorite: bool,
    /// Whether the folder is currently present (`b_present`).
    pub present: bool,
    /// Whether the user excluded/banned this folder (`b_banned`).
    pub banned: bool,
}

/// Media-library folder item (`MLFolder` from `modules/gui/qt/medialibrary/mlfolder.cpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlFolder {
    id: MlItemId,
    present: bool,
    banned: bool,
    title: String,
    mrl: String,
    duration_ms: i64,
    count: u32,
    audio_count: u32,
    video_count: u32,
}

impl MlFolder {
    /// Constructs an `MlFolder` from `vlc_ml_folder_t` data (`MLFolder::MLFolder`).
    pub fn new(data: &VlcMlFolderData) -> Self {
        Self {
            id: MlItemId::new(data.id, VlcMlParentType::Folder),
            present: data.present,
            banned: data.banned,
            title: data.name.clone().unwrap_or_default(),
            mrl: data.mrl.clone().unwrap_or_default(),
            duration_ms: data.duration_ms,
            count: data.nb_media,
            audio_count: data.nb_audio,
            video_count: data.nb_video,
        }
    }

    /// Returns the `MLItemId` inherited from `MLItem::getId()`.
    pub const fn get_id(&self) -> MlItemId {
        self.id
    }

    /// Returns `true` if the folder is present (`MLFolder::isPresent`).
    pub const fn is_present(&self) -> bool {
        self.present
    }

    /// Returns `true` if the folder is banned (`MLFolder::isBanned`).
    pub const fn is_banned(&self) -> bool {
        self.banned
    }

    /// Returns the folder title (`MLFolder::getTitle`).
    pub fn get_title(&self) -> &str {
        &self.title
    }

    /// Returns the folder MRL (`MLFolder::getMRL`).
    pub fn get_mrl(&self) -> &str {
        &self.mrl
    }

    /// Returns the folder's total duration (`MLFolder::getDuration`).
    pub const fn get_duration(&self) -> VlcDuration {
        VlcDuration::from_ms(self.duration_ms)
    }

    /// Returns the total media item count (`MLFolder::getCount`).
    pub const fn get_count(&self) -> u32 {
        self.count
    }

    /// Returns the audio item count (`MLFolder::getAudioCount`).
    pub const fn get_audio_count(&self) -> u32 {
        self.audio_count
    }

    /// Returns the video item count (`MLFolder::getVideoCount`).
    pub const fn get_video_count(&self) -> u32 {
        self.video_count
    }
}

impl From<&VlcMlFolderData> for MlFolder {
    fn from(data: &VlcMlFolderData) -> Self {
        Self::new(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ml_folder_constructs_and_exposes_fields() {
        let raw = VlcMlFolderData {
            id: 42,
            name: Some("Music".to_string()),
            mrl: Some("file:///media/music".to_string()),
            nb_media: 12,
            nb_video: 2,
            nb_audio: 10,
            duration_ms: 95_000,
            is_favorite: false,
            present: true,
            banned: false,
        };

        let folder = MlFolder::new(&raw);

        assert_eq!(folder.get_id(), MlItemId::new(42, VlcMlParentType::Folder));
        assert!(folder.get_id().is_valid());
        assert!(folder.get_id().has_parent());
        assert!(folder.is_present());
        assert!(!folder.is_banned());
        assert_eq!(folder.get_title(), "Music");
        assert_eq!(folder.get_mrl(), "file:///media/music");
        assert_eq!(folder.get_count(), 12);
        assert_eq!(folder.get_audio_count(), 10);
        assert_eq!(folder.get_video_count(), 2);

        let dur = folder.get_duration();
        assert!(dur.valid());
        assert_eq!(dur.as_milliseconds(), 95_000);
        assert_eq!(dur.as_seconds(), 95);
        assert_eq!(dur.to_vlc_tick(), vlc_tick_from_ms(95_000));
    }

    #[test]
    fn ml_folder_handles_missing_strings_and_banned_offline_state() {
        let raw = VlcMlFolderData {
            id: 0,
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

        let folder = MlFolder::from(&raw);

        assert!(!folder.get_id().is_valid());
        assert_eq!(folder.get_id().parent_type, VlcMlParentType::Folder);
        assert!(!folder.is_present());
        assert!(folder.is_banned());
        assert_eq!(folder.get_title(), "");
        assert_eq!(folder.get_mrl(), "");
        assert_eq!(folder.get_duration(), VlcDuration::from_ms(0));
    }

    #[test]
    fn ml_item_id_roundtrips_with_folder_parent_type() {
        let id = MlItemId::new(108, VlcMlParentType::Folder);
        let serialized = id.to_string();
        assert_eq!(serialized, "VLC_ML_PARENT_FOLDER - 108");

        let parsed: MlItemId = serialized.parse().expect("valid serialized MlItemId");
        assert_eq!(parsed, id);

        let default_id = MlItemId::default();
        assert!(!default_id.is_valid());
        assert!(!default_id.has_parent());
    }
}
