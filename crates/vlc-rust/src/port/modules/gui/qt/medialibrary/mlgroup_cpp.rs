//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlgroup.cpp`.
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2021 VLC authors and VideoLAN
//! Authors: Benjamin Arnaud <bunjee@omega.gg>
//! License: GPL-2.0-or-later

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Sentinel invalid media-library item identifier (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Media library parent entity kind (`enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

impl fmt::Display for VlcMlParentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Unknown => "UNKNOWN",
            Self::Album => "VLC_ML_PARENT_ALBUM",
            Self::Artist => "VLC_ML_PARENT_ARTIST",
            Self::Show => "VLC_ML_PARENT_SHOW",
            Self::Genre => "VLC_ML_PARENT_GENRE",
            Self::Group => "VLC_ML_PARENT_GROUP",
            Self::Folder => "VLC_ML_PARENT_FOLDER",
            Self::Playlist => "VLC_ML_PARENT_PLAYLIST",
        };
        f.write_str(name)
    }
}

/// Typed identifier for a Qt medialibrary item (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MLItemId {
    pub id: i64,
    pub parent_type: VlcMlParentType,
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
}

impl fmt::Display for MLItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.parent_type, self.id)
    }
}

/// Duration value object mirroring Qt `VLCDuration` (`modules/gui/qt/util/vlctick.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Default)]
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

    /// Constructs a valid `VLCDuration` from a millisecond count (`VLCDuration::fromMS`).
    pub const fn from_ms(ms: i64) -> Self {
        Self {
            ticks: vlc_tick_from_ms(ms),
            valid: true,
        }
    }

    pub const fn is_valid(&self) -> bool {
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
}

/// Timestamp wrapper mirroring `QDateTime::fromSecsSinceEpoch(i_creation_date)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct MLDateTime {
    secs_since_epoch: i64,
}

impl MLDateTime {
    pub const fn from_secs_since_epoch(secs: i64) -> Self {
        Self {
            secs_since_epoch: secs,
        }
    }

    pub const fn to_secs_since_epoch(&self) -> i64 {
        self.secs_since_epoch
    }

    pub fn to_system_time(&self) -> Option<SystemTime> {
        let dur = Duration::from_secs(self.secs_since_epoch.unsigned_abs());
        if self.secs_since_epoch >= 0 {
            UNIX_EPOCH.checked_add(dur)
        } else {
            UNIX_EPOCH.checked_sub(dur)
        }
    }
}

/// C medialibrary group descriptor (`vlc_ml_group_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlGroup {
    pub i_id: i64,
    pub psz_name: Option<String>,
    pub i_nb_total_media: u32,
    pub i_nb_video: u32,
    pub i_nb_audio: u32,
    pub i_nb_unknown: u32,
    pub i_nb_present_media: u32,
    pub i_nb_present_video: u32,
    pub i_nb_present_audio: u32,
    pub i_nb_present_unknown: u32,
    pub i_nb_seen: u32,
    pub i_nb_present_seen: u32,
    pub i_duration: i64,
    pub i_creation_date: i64,
    pub i_last_modification_date: i64,
}

/// Qt medialibrary group item (`MLGroup` in `modules/gui/qt/medialibrary/mlgroup.cpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MLGroup {
    m_id: MLItemId,
    m_title: String,
    m_duration: i64,
    m_date: MLDateTime,
    m_count: u32,
}

impl MLGroup {
    /// Constructs an `MLGroup` from a `vlc_ml_group_t` record (`MLGroup::MLGroup`).
    pub fn new(data: &VlcMlGroup) -> Self {
        Self {
            m_id: MLItemId::new(data.i_id, VlcMlParentType::Group),
            m_title: data.psz_name.clone().unwrap_or_default(),
            m_duration: data.i_duration,
            m_date: MLDateTime::from_secs_since_epoch(data.i_creation_date),
            m_count: data.i_nb_total_media,
        }
    }

    /// Checked constructor mirroring the upstream `assert(data)` null-pointer contract.
    pub fn try_new(data: Option<&VlcMlGroup>) -> VlcResult<Self> {
        let data = data.ok_or_else(|| {
            VlcError::InvalidArg("MLGroup requires non-null vlc_ml_group_t data".to_string())
        })?;
        Ok(Self::new(data))
    }

    /// Returns the inherited `MLItem` identifier (`MLItem::getId`).
    pub const fn get_id(&self) -> MLItemId {
        self.m_id
    }

    /// Returns the group title (`MLGroup::getTitle`).
    pub fn get_title(&self) -> &str {
        &self.m_title
    }

    /// Returns the total group duration (`MLGroup::getDuration`).
    pub const fn get_duration(&self) -> VLCDuration {
        VLCDuration::from_ms(self.m_duration)
    }

    /// Returns the group creation date (`MLGroup::getDate`).
    pub const fn get_date(&self) -> MLDateTime {
        self.m_date
    }

    /// Returns the total number of media items in the group (`MLGroup::getCount`).
    pub const fn get_count(&self) -> u32 {
        self.m_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructs_group_and_preserves_fields() {
        let raw = VlcMlGroup {
            i_id: 42,
            psz_name: Some("Documentaries".to_string()),
            i_nb_total_media: 12,
            i_duration: 3_600_500,
            i_creation_date: 1_700_000_000,
            ..VlcMlGroup::default()
        };

        let group = MLGroup::new(&raw);

        assert_eq!(group.get_id(), MLItemId::new(42, VlcMlParentType::Group));
        assert!(group.get_id().is_valid());
        assert!(group.get_id().has_parent());
        assert_eq!(group.get_id().to_string(), "VLC_ML_PARENT_GROUP - 42");
        assert_eq!(group.get_title(), "Documentaries");
        assert_eq!(group.get_count(), 12);

        let dur = group.get_duration();
        assert!(dur.is_valid());
        assert_eq!(dur.as_milliseconds(), 3_600_500);
        assert_eq!(dur.as_seconds(), 3_600);
        assert_eq!(dur.to_vlc_tick(), vlc_tick_from_ms(3_600_500));

        assert_eq!(group.get_date().to_secs_since_epoch(), 1_700_000_000);
    }

    #[test]
    fn handles_null_name_and_checked_null_input() {
        let err = MLGroup::try_new(None).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let raw = VlcMlGroup {
            i_id: 0,
            psz_name: None,
            i_nb_total_media: 0,
            i_duration: 0,
            i_creation_date: 0,
            ..VlcMlGroup::default()
        };

        let group = MLGroup::try_new(Some(&raw)).expect("valid group ref");
        assert!(!group.get_id().is_valid());
        assert_eq!(group.get_title(), "");
        assert_eq!(group.get_count(), 0);
        assert!(group.get_duration().is_valid());
        assert_eq!(group.get_duration().as_milliseconds(), 0);
    }

    #[test]
    fn date_conversions_handle_epoch_and_bounds() {
        let epoch = MLDateTime::from_secs_since_epoch(0);
        assert_eq!(epoch.to_system_time(), Some(UNIX_EPOCH));

        let positive = MLDateTime::from_secs_since_epoch(60);
        assert_eq!(
            positive.to_system_time(),
            Some(UNIX_EPOCH + Duration::from_secs(60))
        );

        let invalid_dur = VLCDuration::invalid();
        assert!(!invalid_dur.is_valid());
        assert_eq!(invalid_dur.to_vlc_tick(), 0);
    }
}
