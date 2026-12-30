//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlmedia.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlmedia.hpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (with foundational medialibrary/tick types
//!   referencing LGPL-2.1-or-later / GPL-2.0-or-later upstream headers).

use std::fmt;
use std::ops::Mul;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Sentinel ID for an invalid [`MLItemId`] (`INVALID_MLITEMID_ID` in `mlqmltypes.hpp`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Number of thumbnail slots per media item (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// Parent entity type for a media-library item (`enum vlc_ml_parent_type`).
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
    /// Returns the upstream C enum identifier string used by `MLItemId::toString`.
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

    /// Parses an upstream parent type name, returning [`Self::Unknown`] if unrecognized.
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

/// Identifier of a media-library item (`MLItemId` in `mlqmltypes.hpp`).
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

impl MLItemId {
    /// Creates a new [`MLItemId`] from an item ID and parent type.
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

    /// Parses a serialized `MLItemId` formatted as `"<PARENT_TYPE> - <ID>"`.
    pub fn parse_serialized(serialized_id: &str) -> Self {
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
        Self::new(item_id, VlcMlParentType::from_vlc_name(raw_type))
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
        write!(f, "{} - {}", self.parent_type.as_vlc_name(), self.id)
    }
}

/// Base media-library item wrapper (`MLItem` in `mlqmltypes.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MLItem {
    id: MLItemId,
}

impl MLItem {
    pub const fn new(id: MLItemId) -> Self {
        Self { id }
    }

    pub const fn get_id(&self) -> MLItemId {
        self.id
    }
}

/// Media type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// Media file role (`vlc_ml_file_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlFileType {
    #[default]
    Unknown = 0,
    Main = 1,
    Part = 2,
    Soundtrack = 3,
    Subtitle = 4,
    Playlist = 5,
}

/// Thumbnail size slot (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum VlcMlThumbnailSize {
    Small = 0,
    Banner = 1,
}

/// Thumbnail availability status (`vlc_ml_thumbnail_status_t`).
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

/// Raw thumbnail metadata (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: Option<String>,
    pub status: VlcMlThumbnailStatus,
}

/// Raw media file entry (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFile {
    pub mrl: String,
    pub size: i64,
    pub last_modification_date: i64,
    pub file_type: VlcMlFileType,
    pub external: bool,
    pub removable: bool,
    pub present: bool,
}

/// Raw media-library media record (`vlc_ml_media_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub files: Vec<VlcMlFile>,
    /// Duration in milliseconds.
    pub duration_ms: i64,
    pub progress: f64,
    pub playcount: u32,
    /// Last played UNIX timestamp in seconds.
    pub last_played_date: i64,
    pub title: Option<String>,
    pub filename: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub is_favorite: bool,
}

/// Duration wrapper matching `VLCDuration` (`modules/gui/qt/util/vlctick.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcDuration {
    ticks: VlcTick,
    valid: bool,
}

impl Default for VlcDuration {
    fn default() -> Self {
        Self {
            ticks: 0,
            valid: false,
        }
    }
}

impl VlcDuration {
    /// Constructs a valid duration from VLC ticks.
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks, valid: true }
    }

    /// Constructs a valid duration from milliseconds (`VLCDuration::fromMS`).
    pub const fn from_ms(ms: i64) -> Self {
        Self::from_ticks(vlc_tick_from_ms(ms))
    }

    /// Returns `true` if this duration holds a valid value.
    pub const fn valid(self) -> bool {
        self.valid
    }

    /// Returns the underlying tick count (`toVLCTick`).
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    /// Converts the duration to milliseconds.
    pub const fn as_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.ticks)
    }

    /// Converts the duration to whole seconds.
    pub const fn as_seconds(self) -> i64 {
        sec_from_vlc_tick(self.ticks)
    }
}

impl Mul<f64> for VlcDuration {
    type Output = Self;

    fn mul(self, factor: f64) -> Self::Output {
        if self.valid {
            Self::from_ticks((self.ticks as f64 * factor) as VlcTick)
        } else {
            Self::default()
        }
    }
}

/// Timestamp wrapper matching `VLCTime` (`modules/gui/qt/util/vlctick.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcTime {
    ticks: VlcTick,
}

impl Default for VlcTime {
    fn default() -> Self {
        Self {
            ticks: VLC_TICK_INVALID,
        }
    }
}

impl VlcTime {
    /// Constructs a `VlcTime` directly from a `VlcTick`.
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks }
    }

    /// Returns `true` when `ticks != VLC_TICK_INVALID`.
    pub const fn valid(self) -> bool {
        self.ticks != VLC_TICK_INVALID
    }

    /// Returns the underlying tick count (`toVLCTick`).
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    /// Converts the timestamp to milliseconds relative to `VLC_TICK_0`.
    pub const fn as_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.ticks - VLC_TICK_0)
    }

    /// Converts the timestamp to whole seconds relative to `VLC_TICK_0`.
    pub const fn as_seconds(self) -> i64 {
        sec_from_vlc_tick(self.ticks - VLC_TICK_0)
    }
}

impl From<VlcDuration> for VlcTime {
    fn from(duration: VlcDuration) -> Self {
        Self {
            ticks: VLC_TICK_0.saturating_add(duration.to_vlc_tick()),
        }
    }
}

/// Thumbnail MRL and availability status (`MLMedia::MLThumbnail`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MLThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

/// Qt MediaLibrary item representing a media entry (`MLMedia` in `mlmedia.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct MLMedia {
    item: MLItem,
    title: String,
    file_name: String,
    small_thumbnail: MLThumbnail,
    banner_thumbnail: MLThumbnail,
    duration: VlcDuration,
    progress: f64,
    play_count: i32,
    mrl: String,
    media_type: VlcMlMediaType,
    is_favorite: bool,
    last_played_date: i64,
}

impl Default for MLMedia {
    /// Constructs an invalid default `MLMedia` (`MLMedia() : MLItem {MLItemId()} {}`).
    fn default() -> Self {
        Self::new()
    }
}

impl MLMedia {
    /// Constructs an invalid empty `MLMedia` (`MLMedia()`).
    pub fn new() -> Self {
        Self {
            item: MLItem::new(MLItemId::default()),
            title: String::new(),
            file_name: String::new(),
            small_thumbnail: MLThumbnail::default(),
            banner_thumbnail: MLThumbnail::default(),
            duration: VlcDuration::default(),
            progress: 0.0,
            play_count: 0,
            mrl: String::new(),
            media_type: VlcMlMediaType::Unknown,
            is_favorite: false,
            last_played_date: 0,
        }
    }

    /// Constructs an `MLMedia` from an upstream [`VlcMlMedia`] record
    /// (`MLMedia(const vlc_ml_media_t *media)`).
    pub fn from_ml_media(media: &VlcMlMedia) -> Self {
        let get_thumbnail = |thumbnail: &VlcMlThumbnail| -> MLThumbnail {
            let mrl = if thumbnail.status == VlcMlThumbnailStatus::Available {
                thumbnail.mrl.clone().unwrap_or_default()
            } else {
                String::new()
            };
            MLThumbnail {
                mrl,
                status: thumbnail.status,
            }
        };

        let get_mrl = || -> String {
            for file in &media.files {
                if file.file_type == VlcMlFileType::Main {
                    return file.mrl.clone();
                }
            }
            String::new()
        };

        Self {
            item: MLItem::new(MLItemId::new(media.id, VlcMlParentType::Unknown)),
            title: media.title.clone().unwrap_or_default(),
            file_name: media.filename.clone().unwrap_or_default(),
            small_thumbnail: get_thumbnail(
                &media.thumbnails[VlcMlThumbnailSize::Small as usize],
            ),
            banner_thumbnail: get_thumbnail(
                &media.thumbnails[VlcMlThumbnailSize::Banner as usize],
            ),
            duration: VlcDuration::from_ms(media.duration_ms),
            progress: media.progress,
            play_count: media.playcount as i32,
            mrl: get_mrl(),
            media_type: media.media_type,
            is_favorite: media.is_favorite,
            last_played_date: media.last_played_date,
        }
    }

    /// Returns the item's [`MLItemId`] (`MLItem::getId`).
    pub const fn get_id(&self) -> MLItemId {
        self.item.get_id()
    }

    /// Returns the media title (`title()`).
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the media file name (`fileName()`).
    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    /// Returns the media duration (`duration()`).
    pub const fn duration(&self) -> VlcDuration {
        self.duration
    }

    /// Returns the playback progress in `[0.0, 1.0]` (`progress()`).
    pub const fn progress(&self) -> f64 {
        self.progress
    }

    /// Returns the play count (`playCount()`).
    pub const fn play_count(&self) -> i32 {
        self.play_count
    }

    /// Returns the encoded primary MRL string (`mrl()`).
    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    /// Returns the media type (`type()`).
    pub const fn media_type(&self) -> VlcMlMediaType {
        self.media_type
    }

    /// Alias matching the exact C++ method name `type()`.
    pub const fn r#type(&self) -> VlcMlMediaType {
        self.media_type
    }

    /// Returns whether this media is marked as favorite (`isFavorite()`).
    pub const fn is_favorite(&self) -> bool {
        self.is_favorite
    }

    /// Updates the favorite flag (`setIsFavorite()`).
    pub fn set_is_favorite(&mut self, is_favorite: bool) {
        self.is_favorite = is_favorite;
    }

    /// Returns the last-played timestamp in seconds since the UNIX epoch
    /// (`lastPlayedDate()`).
    pub const fn last_played_date(&self) -> i64 {
        self.last_played_date
    }

    /// Converts `last_played_date` to a `std::time::SystemTime` when non-negative.
    pub fn last_played_system_time(&self) -> Option<SystemTime> {
        if self.last_played_date < 0 {
            None
        } else {
            UNIX_EPOCH.checked_add(Duration::from_secs(self.last_played_date as u64))
        }
    }

    /// Returns the small cover MRL and optionally writes its thumbnail status
    /// (`smallCover(vlc_ml_thumbnail_status_t* status = nullptr)`).
    pub fn small_cover(&self, status: Option<&mut VlcMlThumbnailStatus>) -> &str {
        if let Some(out) = status {
            *out = self.small_thumbnail.status;
        }
        &self.small_thumbnail.mrl
    }

    /// Returns the banner cover MRL and optionally writes its thumbnail status
    /// (`bannerCover(vlc_ml_thumbnail_status_t* status = nullptr)`).
    pub fn banner_cover(&self, status: Option<&mut VlcMlThumbnailStatus>) -> &str {
        if let Some(out) = status {
            *out = self.banner_thumbnail.status;
        }
        &self.banner_thumbnail.mrl
    }

    /// Returns the current playback position as a [`VlcTime`] (`progressTime()`).
    pub fn progress_time(&self) -> VlcTime {
        VlcTime::from(self.duration * self.progress)
    }

    /// Returns `true` if this media has a valid non-zero ID (`valid()`).
    pub const fn valid(&self) -> bool {
        self.get_id().id != INVALID_MLITEMID_ID
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ml_media() -> VlcMlMedia {
        VlcMlMedia {
            id: 42,
            media_type: VlcMlMediaType::Video,
            files: vec![
                VlcMlFile {
                    mrl: "file:///media/movie.srt".to_string(),
                    file_type: VlcMlFileType::Subtitle,
                    ..VlcMlFile::default()
                },
                VlcMlFile {
                    mrl: "file:///media/movie.mkv".to_string(),
                    file_type: VlcMlFileType::Main,
                    ..VlcMlFile::default()
                },
            ],
            duration_ms: 120_000,
            progress: 0.25,
            playcount: 3,
            last_played_date: 1_700_000_000,
            title: Some("Sample Movie".to_string()),
            filename: Some("movie.mkv".to_string()),
            thumbnails: [
                VlcMlThumbnail {
                    mrl: Some("file:///thumbs/small.jpg".to_string()),
                    status: VlcMlThumbnailStatus::Available,
                },
                VlcMlThumbnail {
                    mrl: Some("file:///thumbs/ignored.jpg".to_string()),
                    status: VlcMlThumbnailStatus::Failure,
                },
            ],
            is_favorite: true,
        }
    }

    #[test]
    fn default_media_is_invalid() {
        let media = MLMedia::new();
        assert!(!media.valid());
        assert_eq!(media.get_id().id, INVALID_MLITEMID_ID);
        assert_eq!(media.get_id().parent_type, VlcMlParentType::Unknown);
        assert!(!media.duration().valid());
        assert_eq!(media.mrl(), "");
    }

    #[test]
    fn constructs_from_vlc_ml_media_and_selects_main_mrl_and_available_thumbnails() {
        let raw = sample_ml_media();
        let mut media = MLMedia::from_ml_media(&raw);

        assert!(media.valid());
        assert_eq!(media.get_id(), MLItemId::new(42, VlcMlParentType::Unknown));
        assert_eq!(media.title(), "Sample Movie");
        assert_eq!(media.file_name(), "movie.mkv");
        assert_eq!(media.mrl(), "file:///media/movie.mkv");
        assert_eq!(media.media_type(), VlcMlMediaType::Video);
        assert_eq!(media.r#type(), VlcMlMediaType::Video);
        assert_eq!(media.play_count(), 3);
        assert!(media.is_favorite());
        media.set_is_favorite(false);
        assert!(!media.is_favorite());
        assert_eq!(media.last_played_date(), 1_700_000_000);
        assert!(media.last_played_system_time().is_some());

        let mut small_status = VlcMlThumbnailStatus::Missing;
        assert_eq!(
            media.small_cover(Some(&mut small_status)),
            "file:///thumbs/small.jpg"
        );
        assert_eq!(small_status, VlcMlThumbnailStatus::Available);

        // Unavailable banner thumbnail must expose an empty MRL while preserving status.
        let mut banner_status = VlcMlThumbnailStatus::Missing;
        assert_eq!(media.banner_cover(Some(&mut banner_status)), "");
        assert_eq!(banner_status, VlcMlThumbnailStatus::Failure);
    }

    #[test]
    fn progress_time_scales_duration_accurately() {
        let raw = sample_ml_media();
        let media = MLMedia::from_ml_media(&raw);

        assert_eq!(media.duration().as_milliseconds(), 120_000);
        assert_eq!(media.duration().as_seconds(), 120);
        let pos = media.progress_time();
        assert!(pos.valid());
        assert_eq!(pos.as_milliseconds(), 30_000);
        assert_eq!(pos.as_seconds(), 30);
    }

    #[test]
    fn ml_item_id_roundtrip_and_validity() {
        let id = MLItemId::new(99, VlcMlParentType::Album);
        assert!(id.is_valid());
        assert!(id.has_parent());
        let formatted = id.to_string();
        assert_eq!(formatted, "VLC_ML_PARENT_ALBUM - 99");
        assert_eq!(MLItemId::parse_serialized(&formatted), id);
        assert!(!MLItemId::parse_serialized("bad").is_valid());
    }
}
