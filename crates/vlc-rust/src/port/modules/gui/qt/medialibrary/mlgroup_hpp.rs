//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlgroup.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/medialibrary/mlgroup.hpp` (and `mlgroup.cpp`)
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - Author: Benjamin Arnaud <bunjee@omega.gg>
//! - License: GPL-2.0-or-later (within VLC's LGPL-2.1-or-later / GPL-2.0-or-later codebase)
//!
//! Provides self-contained pure-Rust equivalents of `MLGroup` (inheriting
//! `MLItem` / `MLItemId`), `VLCDuration`, `QDateTime`, and `vlc_ml_group_t`
//! without raw C pointers or Qt/QML FFI.

use std::fmt;
use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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

/// Pure-Rust representation of Qt's `QDateTime` used by `MLGroup::getDate`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct QDateTime {
    secs_since_epoch: i64,
    valid: bool,
}

/// Snake/Pascal alias matching Rust naming conventions.
pub type MlDateTime = QDateTime;

impl Default for QDateTime {
    fn default() -> Self {
        Self::invalid()
    }
}

impl QDateTime {
    /// Constructs an invalid/null `QDateTime` (`QDateTime()`).
    pub const fn invalid() -> Self {
        Self {
            secs_since_epoch: 0,
            valid: false,
        }
    }

    /// Constructs a `QDateTime` from Unix epoch seconds (`QDateTime::fromSecsSinceEpoch`).
    pub const fn from_secs_since_epoch(secs: i64) -> Self {
        Self {
            secs_since_epoch: secs,
            valid: true,
        }
    }

    /// Returns `true` if this timestamp is valid (`QDateTime::isValid`).
    pub const fn is_valid(self) -> bool {
        self.valid
    }

    /// Returns seconds since Unix epoch (`QDateTime::toSecsSinceEpoch`).
    pub const fn to_secs_since_epoch(self) -> i64 {
        self.secs_since_epoch
    }

    /// Converts a valid `QDateTime` into a `std::time::SystemTime` if representable.
    pub fn to_system_time(self) -> Option<SystemTime> {
        if !self.valid {
            return None;
        }
        if self.secs_since_epoch >= 0 {
            UNIX_EPOCH.checked_add(Duration::from_secs(self.secs_since_epoch as u64))
        } else {
            UNIX_EPOCH.checked_sub(Duration::from_secs(self.secs_since_epoch.unsigned_abs()))
        }
    }

    /// Decomposes a valid timestamp into UTC `(year, month, day, hour, minute, second)`.
    pub const fn to_utc_ymdhms(self) -> Option<(i64, u8, u8, u8, u8, u8)> {
        if !self.valid {
            return None;
        }
        let days = self.secs_since_epoch.div_euclid(86_400);
        let rem = self.secs_since_epoch.rem_euclid(86_400);
        let hour = (rem / 3_600) as u8;
        let minute = ((rem % 3_600) / 60) as u8;
        let second = (rem % 60) as u8;

        // Civil calendar conversion from days since 1970-01-01 (Howard Hinnant algorithm).
        let z = days as i128 + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe as i128 + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u8;
        let year = (y + if month <= 2 { 1 } else { 0 }) as i64;

        Some((year, month, day, hour, minute, second))
    }

    /// Formats the timestamp as ISO-8601 UTC (`YYYY-MM-DDTHH:MM:SSZ`), or empty if invalid.
    pub fn format_iso_utc(self) -> String {
        let Some((year, month, day, hour, minute, second)) = self.to_utc_ymdhms() else {
            return String::new();
        };
        if year < 0 {
            let abs_year = year.unsigned_abs();
            format!("-{abs_year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
        } else {
            format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
        }
    }
}

impl fmt::Display for QDateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.valid {
            f.write_str("<invalid QDateTime>")
        } else {
            f.write_str(&self.format_iso_utc())
        }
    }
}

/// Raw medialibrary group descriptor (`vlc_ml_group_t` in `include/vlc_media_library.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlGroup {
    /// Group identifier (`i_id`).
    pub id: i64,
    /// Group display name (`psz_name`).
    pub name: Option<String>,
    /// Total media count (`i_nb_total_media`).
    pub nb_total_media: u32,
    /// Video item count (`i_nb_video`).
    pub nb_video: u32,
    /// Audio item count (`i_nb_audio`).
    pub nb_audio: u32,
    /// Unknown-type item count (`i_nb_unknown`).
    pub nb_unknown: u32,
    /// Present media count (`i_nb_present_media`).
    pub nb_present_media: u32,
    /// Present video count (`i_nb_present_video`).
    pub nb_present_video: u32,
    /// Present audio count (`i_nb_present_audio`).
    pub nb_present_audio: u32,
    /// Present unknown-type count (`i_nb_present_unknown`).
    pub nb_present_unknown: u32,
    /// Seen media count (`i_nb_seen`).
    pub nb_seen: u32,
    /// Present seen media count (`i_nb_present_seen`).
    pub nb_present_seen: u32,
    /// Group duration in milliseconds (`i_duration`).
    pub duration_ms: i64,
    /// Creation timestamp in seconds since Unix epoch (`i_creation_date`).
    pub creation_date: i64,
    /// Last modification timestamp in seconds since Unix epoch (`i_last_modification_date`).
    pub last_modification_date: i64,
}

/// Medialibrary group view model (`class MLGroup : public MLItem`).
///
/// Mirrors `modules/gui/qt/medialibrary/mlgroup.hpp` and its constructor/accessors
/// in `mlgroup.cpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MLGroup {
    base: MLItem,
    m_title: String,
    m_duration: i64,
    m_date: QDateTime,
    m_count: u32,
}

/// Snake/Pascal alias matching Rust naming conventions.
pub type MlGroup = MLGroup;

impl Default for MLGroup {
    fn default() -> Self {
        Self::new(&VlcMlGroup::default())
    }
}

impl MLGroup {
    /// Constructs an `MLGroup` from a `vlc_ml_group_t` record (`MLGroup::MLGroup`).
    pub fn new(data: &VlcMlGroup) -> Self {
        Self {
            base: MLItem::new(MLItemId::new(data.id, VlcMlParentType::Group)),
            m_title: data.name.clone().unwrap_or_default(),
            m_duration: data.duration_ms,
            m_date: QDateTime::from_secs_since_epoch(data.creation_date),
            m_count: data.nb_total_media,
        }
    }

    /// Checked constructor mirroring null-pointer validation for optional C pointers.
    pub fn try_new(data: Option<&VlcMlGroup>) -> VlcResult<Self> {
        let group = data.ok_or_else(|| {
            VlcError::InvalidArg("MLGroup requires a non-null vlc_ml_group_t".to_string())
        })?;
        Ok(Self::new(group))
    }

    /// Returns a reference to the inherited `MLItem` base.
    pub const fn as_ml_item(&self) -> &MLItem {
        &self.base
    }

    /// Returns the inherited `MLItemId` (`MLItem::getId`).
    pub const fn get_id(&self) -> MLItemId {
        self.base.get_id()
    }

    /// Returns the group title (`MLGroup::getTitle`).
    pub fn get_title(&self) -> &str {
        &self.m_title
    }

    /// Returns the group duration as `VLCDuration` (`MLGroup::getDuration`).
    pub const fn get_duration(&self) -> VLCDuration {
        VLCDuration::from_ms(self.m_duration)
    }

    /// Returns the group creation date (`MLGroup::getDate`).
    pub const fn get_date(&self) -> QDateTime {
        self.m_date
    }

    /// Returns the total media item count in the group (`MLGroup::getCount`).
    pub const fn get_count(&self) -> u32 {
        self.m_count
    }
}

impl From<&VlcMlGroup> for MLGroup {
    fn from(data: &VlcMlGroup) -> Self {
        Self::new(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_constructs_and_exposes_all_fields() {
        let raw = VlcMlGroup {
            id: 91,
            name: Some("Travel Clips".to_string()),
            nb_total_media: 14,
            nb_video: 14,
            nb_audio: 0,
            nb_unknown: 0,
            nb_present_media: 12,
            nb_present_video: 12,
            nb_present_audio: 0,
            nb_present_unknown: 0,
            nb_seen: 6,
            nb_present_seen: 5,
            duration_ms: 3_723_000,
            creation_date: 1_609_459_200,
            last_modification_date: 1_609_545_600,
        };

        let group = MLGroup::new(&raw);
        assert_eq!(group.get_id(), MLItemId::new(91, VlcMlParentType::Group));
        assert!(group.get_id().is_valid());
        assert!(group.get_id().has_parent());
        assert_eq!(group.as_ml_item().get_id(), group.get_id());
        assert_eq!(group.get_title(), "Travel Clips");
        assert_eq!(group.get_count(), 14);

        let dur = group.get_duration();
        assert!(dur.valid());
        assert_eq!(dur.as_milliseconds(), 3_723_000);
        assert_eq!(dur.as_seconds(), 3_723);
        assert_eq!(dur.to_vlc_tick(), vlc_tick_from_ms(3_723_000));
        assert_eq!(dur.format_hms(), "01:02:03");

        let date = group.get_date();
        assert!(date.is_valid());
        assert_eq!(date.to_secs_since_epoch(), 1_609_459_200);
        assert_eq!(date.format_iso_utc(), "2021-01-01T00:00:00Z");
    }

    #[test]
    fn group_handles_missing_name_and_try_new() {
        let raw = VlcMlGroup {
            id: 0,
            name: None,
            nb_total_media: 0,
            duration_ms: 0,
            creation_date: 0,
            ..VlcMlGroup::default()
        };

        let group = MLGroup::from(&raw);
        assert!(!group.get_id().is_valid());
        assert_eq!(group.get_id().parent_type, VlcMlParentType::Group);
        assert_eq!(group.get_title(), "");
        assert_eq!(group.get_count(), 0);
        assert_eq!(group.get_duration().as_milliseconds(), 0);
        assert_eq!(group.get_date().format_iso_utc(), "1970-01-01T00:00:00Z");

        assert_eq!(MLGroup::default(), group);
        let err = MLGroup::try_new(None).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn group_item_id_roundtrips_display_and_parse() {
        let id = MLItemId::new(512, VlcMlParentType::Group);
        let serialized = id.to_string();
        assert_eq!(serialized, "VLC_ML_PARENT_GROUP - 512");

        let parsed: MLItemId = serialized.parse().expect("valid MLItemId string");
        assert_eq!(parsed, id);

        let default_id = MLItemId::default();
        assert!(!default_id.is_valid());
        assert!(!default_id.has_parent());
        assert!(MLItemId::from_str("VLC_ML_PARENT_GROUP").is_err());
        assert!(MLItemId::from_str("VLC_ML_PARENT_GROUP - bad").is_err());
    }

    #[test]
    fn datetime_and_duration_edge_cases() {
        let invalid_dt = QDateTime::invalid();
        assert!(!invalid_dt.is_valid());
        assert_eq!(invalid_dt.to_utc_ymdhms(), None);
        assert_eq!(invalid_dt.to_system_time(), None);
        assert_eq!(invalid_dt.format_iso_utc(), "");

        // Leap day: 2024-02-29T12:34:56Z = 1709210096
        let leap = QDateTime::from_secs_since_epoch(1_709_210_096);
        assert_eq!(leap.to_utc_ymdhms(), Some((2024, 2, 29, 12, 34, 56)));
        assert_eq!(leap.format_iso_utc(), "2024-02-29T12:34:56Z");
        assert!(leap.to_system_time().is_some());

        // Pre-epoch: 1969-12-31T23:59:59Z = -1
        let pre_epoch = QDateTime::from_secs_since_epoch(-1);
        assert_eq!(pre_epoch.to_utc_ymdhms(), Some((1969, 12, 31, 23, 59, 59)));
        assert_eq!(pre_epoch.format_iso_utc(), "1969-12-31T23:59:59Z");

        let invalid_dur = VLCDuration::invalid();
        assert!(!invalid_dur.valid());
        assert_eq!(invalid_dur.to_vlc_tick(), VLC_TICK_INVALID);
        assert_eq!(invalid_dur.format_hms(), "--:--");
    }
}
