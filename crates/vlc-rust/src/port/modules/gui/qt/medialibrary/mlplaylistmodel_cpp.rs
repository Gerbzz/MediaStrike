//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlplaylistmodel.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/medialibrary/mlplaylistmodel.cpp` (with companion
//!   declarations from `modules/gui/qt/medialibrary/mlplaylistmodel.hpp`,
//!   `modules/gui/qt/medialibrary/mlplaylistmedia.hpp`,
//!   `modules/gui/qt/medialibrary/mlbasemodel.hpp`,
//!   `modules/gui/qt/medialibrary/mlqmltypes.hpp`,
//!   `modules/gui/qt/medialibrary/mlhelper.cpp`, and `include/vlc_media_library.h`).
//! - Copyright (C) 2021 VLC authors and VideoLAN.
//! - Licensed under the GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   / GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later` for
//!   core media library headers).

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Base numeric offset matching `Qt::UserRole` (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Sentinel invalid media-library item identifier (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Thumbnail width requested by `MLPlaylistModel::generateThumbnail` (pixels).
pub const PLAYLIST_THUMBNAIL_WIDTH: u32 = 512;

/// Thumbnail height requested by `MLPlaylistModel::generateThumbnail` (pixels).
pub const PLAYLIST_THUMBNAIL_HEIGHT: u32 = 320;

/// Normalized media position requested by `MLPlaylistModel::generateThumbnail`.
pub const PLAYLIST_THUMBNAIL_POSITION: f32 = 0.15;

/// Qt item data roles exposed by `MLPlaylistModel` (`MLPlaylistModel::Role`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum MLPlaylistModelRole {
    MediaId = QT_USER_ROLE + 1,
    MediaIsNew = QT_USER_ROLE + 2,
    MediaTitle = QT_USER_ROLE + 3,
    MediaThumbnail = QT_USER_ROLE + 4,
    MediaDuration = QT_USER_ROLE + 5,
    MediaProgress = QT_USER_ROLE + 6,
    MediaPlaycount = QT_USER_ROLE + 7,
    MediaResolution = QT_USER_ROLE + 8,
    MediaChannel = QT_USER_ROLE + 9,
    MediaMrl = QT_USER_ROLE + 10,
    MediaDisplayMrl = QT_USER_ROLE + 11,
    MediaVideoTrack = QT_USER_ROLE + 12,
    MediaAudioTrack = QT_USER_ROLE + 13,
    MediaTitleFirstSymbol = QT_USER_ROLE + 14,
}

impl MLPlaylistModelRole {
    /// All roles in declaration order.
    pub const ALL: [Self; 14] = [
        Self::MediaId,
        Self::MediaIsNew,
        Self::MediaTitle,
        Self::MediaThumbnail,
        Self::MediaDuration,
        Self::MediaProgress,
        Self::MediaPlaycount,
        Self::MediaResolution,
        Self::MediaChannel,
        Self::MediaMrl,
        Self::MediaDisplayMrl,
        Self::MediaVideoTrack,
        Self::MediaAudioTrack,
        Self::MediaTitleFirstSymbol,
    ];

    /// Converts a raw `i32` Qt role identifier into [`MLPlaylistModelRole`].
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
            x if x == Self::MediaId as i32 => Some(Self::MediaId),
            x if x == Self::MediaIsNew as i32 => Some(Self::MediaIsNew),
            x if x == Self::MediaTitle as i32 => Some(Self::MediaTitle),
            x if x == Self::MediaThumbnail as i32 => Some(Self::MediaThumbnail),
            x if x == Self::MediaDuration as i32 => Some(Self::MediaDuration),
            x if x == Self::MediaProgress as i32 => Some(Self::MediaProgress),
            x if x == Self::MediaPlaycount as i32 => Some(Self::MediaPlaycount),
            x if x == Self::MediaResolution as i32 => Some(Self::MediaResolution),
            x if x == Self::MediaChannel as i32 => Some(Self::MediaChannel),
            x if x == Self::MediaMrl as i32 => Some(Self::MediaMrl),
            x if x == Self::MediaDisplayMrl as i32 => Some(Self::MediaDisplayMrl),
            x if x == Self::MediaVideoTrack as i32 => Some(Self::MediaVideoTrack),
            x if x == Self::MediaAudioTrack as i32 => Some(Self::MediaAudioTrack),
            x if x == Self::MediaTitleFirstSymbol as i32 => Some(Self::MediaTitleFirstSymbol),
            _ => None,
        }
    }

    /// Returns the QML role name matching `MLPlaylistModel::roleNames()`.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::MediaId => "id",
            Self::MediaIsNew => "isNew",
            Self::MediaTitle => "title",
            Self::MediaThumbnail => "thumbnail",
            Self::MediaDuration => "duration",
            Self::MediaProgress => "progress",
            Self::MediaPlaycount => "playcount",
            Self::MediaResolution => "resolution_name",
            Self::MediaChannel => "channel",
            Self::MediaMrl => "mrl",
            Self::MediaDisplayMrl => "display_mrl",
            Self::MediaAudioTrack => "audioDesc",
            Self::MediaVideoTrack => "videoDesc",
            Self::MediaTitleFirstSymbol => "title_first_symbol",
        }
    }
}

/// Parent entity kind (`enum vlc_ml_parent_type`).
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

/// Media type (`enum vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// Thumbnail size slot (`enum vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlThumbnailSize {
    #[default]
    Small = 0,
    Banner = 1,
}

/// Thumbnail availability status (`enum vlc_ml_thumbnail_status_t`).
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

/// Sorting criteria for media library queries (`enum vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlSortingCriteria {
    #[default]
    Default = 0,
    Alpha = 1,
    Duration = 2,
    InsertionDate = 3,
    LastModificationDate = 4,
    ReleaseDate = 5,
    FileSize = 6,
    Artist = 7,
    PlayCount = 8,
    Album = 9,
    FileName = 10,
    TrackNumber = 11,
    Rating = 12,
    TrackNumberAlbumReleaseYear = 13,
}

/// Typed identifier for a Qt medialibrary item (`MLItemId` in `mlqmltypes.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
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
    /// Creates a new [`MlItemId`].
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
        let prefix = match self.parent_type {
            VlcMlParentType::Unknown => "UNKNOWN",
            VlcMlParentType::Album => "VLC_ML_PARENT_ALBUM",
            VlcMlParentType::Artist => "VLC_ML_PARENT_ARTIST",
            VlcMlParentType::Show => "VLC_ML_PARENT_SHOW",
            VlcMlParentType::Genre => "VLC_ML_PARENT_GENRE",
            VlcMlParentType::Group => "VLC_ML_PARENT_GROUP",
            VlcMlParentType::Folder => "VLC_ML_PARENT_FOLDER",
            VlcMlParentType::Playlist => "VLC_ML_PARENT_PLAYLIST",
        };
        write!(f, "{prefix} - {}", self.id)
    }
}

/// Media library event types handled by `MLPlaylistModel::onVlcMlEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlEventType {
    MediaUpdated,
    MediaDeleted,
    PlaylistUpdated,
    PlaylistDeleted,
    Other(u32),
}

/// Event payload passed to `MLPlaylistModel::onVlcMlEvent` (`MLEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MlEvent {
    pub event_type: VlcMlEventType,
    pub entity_id: i64,
}

impl MlEvent {
    /// Creates a new [`MlEvent`].
    pub const fn new(event_type: VlcMlEventType, entity_id: i64) -> Self {
        Self {
            event_type,
            entity_id,
        }
    }
}

/// Query parameters for media library requests (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    pub pattern: Option<String>,
    pub nb_results: u32,
    pub offset: u32,
    pub sort: VlcMlSortingCriteria,
    pub desc: bool,
    pub favorite_only: bool,
    pub public_only: bool,
}

/// Video track description (`VideoDescription` in `mlvideo.hpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoDescription {
    pub codec: String,
    pub language: String,
    pub fps: u32,
}

/// Audio track description (`AudioDescription` in `mlvideo.hpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioDescription {
    pub codec: String,
    pub language: String,
    pub nb_channels: u32,
    pub sample_rate: u32,
}

/// Media entry stored in `MLPlaylistModel` (`MLPlaylistMedia`).
#[derive(Debug, Clone, PartialEq)]
pub struct MlPlaylistMedia {
    pub id: MlItemId,
    pub media_type: VlcMlMediaType,
    pub is_new: bool,
    pub title: String,
    pub small_cover: String,
    pub small_cover_status: VlcMlThumbnailStatus,
    pub duration: VlcTick,
    pub progress: f64,
    pub play_count: u32,
    pub resolution_name: String,
    pub channel: String,
    pub mrl: String,
    pub display_mrl: String,
    pub video_tracks: Vec<VideoDescription>,
    pub audio_tracks: Vec<AudioDescription>,
}

impl Default for MlPlaylistMedia {
    fn default() -> Self {
        Self {
            id: MlItemId::default(),
            media_type: VlcMlMediaType::Unknown,
            is_new: false,
            title: String::new(),
            small_cover: String::new(),
            small_cover_status: VlcMlThumbnailStatus::Missing,
            duration: VLC_TICK_INVALID,
            progress: 0.0,
            play_count: 0,
            resolution_name: String::new(),
            channel: String::new(),
            mrl: String::new(),
            display_mrl: String::new(),
            video_tracks: Vec::new(),
            audio_tracks: Vec::new(),
        }
    }
}

impl MlPlaylistMedia {
    /// Creates a new [`MlPlaylistMedia`] with the given media identifier and MRL.
    pub fn new(id: i64, mrl: impl Into<String>, title: impl Into<String>) -> Self {
        let mrl_str = mrl.into();
        Self {
            id: MlItemId::new(id, VlcMlParentType::Unknown),
            mrl: mrl_str.clone(),
            display_mrl: mrl_str,
            title: title.into(),
            ..Self::default()
        }
    }

    /// Updates the small cover thumbnail MRL and status (`MLPlaylistMedia::setSmallCover`).
    pub fn set_small_cover(
        &mut self,
        thumbnail: impl Into<String>,
        status: VlcMlThumbnailStatus,
    ) {
        self.small_cover = thumbnail.into();
        self.small_cover_status = status;
    }

    /// Returns `(mrl, status)` for the small cover (`MLPlaylistMedia::smallCover`).
    pub fn small_cover(&self) -> (&str, VlcMlThumbnailStatus) {
        (&self.small_cover, self.small_cover_status)
    }
}

/// Typed return value mirroring `QVariant` returned by `MLPlaylistModel::itemRoleData`.
#[derive(Debug, Clone, PartialEq)]
pub enum RoleValue {
    Invalid,
    Id(MlItemId),
    Bool(bool),
    String(String),
    Duration(VlcTick),
    Progress(f64),
    PlayCount(u32),
    VideoTracks(Vec<VideoDescription>),
    AudioTracks(Vec<AudioDescription>),
}

/// Input media item passed to `MLPlaylistModel::insert` (`vlc::playlist::Media`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistInputMedia {
    pub uri: String,
}

impl PlaylistInputMedia {
    /// Creates a new input media descriptor for `uri`.
    pub fn new(uri: impl Into<String>) -> Self {
        Self { uri: uri.into() }
    }
}

/// Split move ranges before and after the destination index (`MLPlaylistModel::HighLowRanges`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct HighLowRanges {
    pub low_to: usize,
    pub high_to: usize,
    pub low_ranges: Vec<(usize, usize)>,
    pub low_range_it: usize,
    pub high_ranges: Vec<(usize, usize)>,
    pub high_range_it: usize,
}

/// Signals emitted by `MLPlaylistModel`.
#[derive(Debug, Clone, PartialEq)]
pub enum ModelSignal {
    TransactionPendingChanged(bool),
    ResetRequested,
    DataChanged {
        first_row: usize,
        last_row: usize,
        roles: Vec<MLPlaylistModelRole>,
    },
    ThumbnailGenerationRequested {
        media_id: i64,
        size: VlcMlThumbnailSize,
        width: u32,
        height: u32,
        position: f32,
    },
}

/// Media library backend interface corresponding to `vlc_medialibrary_t` C calls
/// used in `mlplaylistmodel.cpp`.
pub trait PlaylistMediaLib {
    /// Looks up a media item by MRL (`vlc_ml_get_media_by_mrl`).
    fn get_media_by_mrl(&mut self, uri: &str) -> Option<MlPlaylistMedia>;

    /// Registers a new external media item (`vlc_ml_new_external_media`).
    fn new_external_media(&mut self, uri: &str) -> Option<MlPlaylistMedia>;

    /// Inserts `media_ids` into `playlist_id` at position `at` (`vlc_ml_playlist_insert`).
    fn playlist_insert(&mut self, playlist_id: i64, media_ids: &[i64], at: usize)
        -> VlcResult<()>;

    /// Moves `nb_element` items in `playlist_id` from `from` to `to` (`vlc_ml_playlist_move`).
    fn playlist_move(
        &mut self,
        playlist_id: i64,
        from: usize,
        to: usize,
        nb_element: usize,
    ) -> VlcResult<()>;

    /// Removes `nb_element` items from `playlist_id` starting at `pos` (`vlc_ml_playlist_remove`).
    fn playlist_remove(&mut self, playlist_id: i64, pos: usize, nb_element: usize)
        -> VlcResult<()>;

    /// Requests asynchronous thumbnail generation (`vlc_ml_media_generate_thumbnail`).
    fn media_generate_thumbnail(
        &mut self,
        media_id: i64,
        size: VlcMlThumbnailSize,
        width: u32,
        height: u32,
        position: f32,
    );

    /// Counts items in `playlist_id` matching `query_params` (`vlc_ml_count_playlist_media`).
    fn count_playlist_media(&self, playlist_id: i64, query_params: &VlcMlQueryParams) -> usize;

    /// Lists items in `playlist_id` matching `query_params` (`vlc_ml_list_playlist_media`).
    fn list_playlist_media(
        &self,
        playlist_id: i64,
        query_params: &VlcMlQueryParams,
    ) -> Vec<MlPlaylistMedia>;

    /// Loads a single media item by numeric ID (`vlc_ml_get_media`).
    fn get_media(&self, media_id: i64) -> Option<MlPlaylistMedia>;
}

/// Loader implementation for playlist media items (`MLPlaylistModel::Loader`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MLPlaylistModelLoader {
    pub parent: MlItemId,
}

impl MLPlaylistModelLoader {
    /// Creates a new loader bound to `parent`.
    pub const fn new(parent: MlItemId) -> Self {
        Self { parent }
    }

    /// Returns the total number of media items in the playlist (`Loader::count`).
    pub fn count(&self, ml: &dyn PlaylistMediaLib, query_params: &VlcMlQueryParams) -> usize {
        ml.count_playlist_media(self.parent.id, query_params)
    }

    /// Loads playlist media items (`Loader::load`).
    pub fn load(
        &self,
        ml: &dyn PlaylistMediaLib,
        query_params: &VlcMlQueryParams,
    ) -> Vec<MlPlaylistMedia> {
        ml.list_playlist_media(self.parent.id, query_params)
    }

    /// Loads a single media item by `MlItemId` (`Loader::loadItemById`).
    pub fn load_item_by_id(
        &self,
        ml: &dyn PlaylistMediaLib,
        item_id: MlItemId,
    ) -> VlcResult<Option<MlPlaylistMedia>> {
        if item_id.parent_type != VlcMlParentType::Unknown {
            return Err(VlcError::InvalidArg(
                "MLPlaylistModel::Loader::loadItemById expects VLC_ML_PARENT_UNKNOWN".to_owned(),
            ));
        }
        Ok(ml.get_media(item_id.id))
    }
}

/// Returns the grouping symbol used by `MEDIA_TITLE_FIRST_SYMBOL` (`getFirstSymbol` in `mlhelper.cpp`).
pub fn get_first_symbol(text: &str) -> String {
    match text.chars().next() {
        Some(ch) if ch.is_alphabetic() => ch.to_uppercase().collect(),
        _ => "#".to_owned(),
    }
}

/// Model representing the contents of a media-library playlist (`MLPlaylistModel`).
#[derive(Debug, Clone, Default)]
pub struct MLPlaylistModel {
    parent_id: MlItemId,
    transaction_pending: bool,
    reset_after_transaction: bool,
    need_reset: bool,
    cache: Vec<MlPlaylistMedia>,
    signals: Vec<ModelSignal>,
}

impl MLPlaylistModel {
    /// Creates a new [`MLPlaylistModel`] with the specified parent playlist ID.
    pub fn new(parent_id: MlItemId) -> Self {
        Self {
            parent_id,
            ..Self::default()
        }
    }

    /// Returns the model's parent playlist identifier (`parentId()`).
    pub const fn parent_id(&self) -> MlItemId {
        self.parent_id
    }

    /// Updates the model's parent playlist identifier.
    pub fn set_parent_id(&mut self, parent_id: MlItemId) {
        self.parent_id = parent_id;
    }

    /// Returns whether a mutating playlist transaction is in flight (`transactionPending()`).
    pub const fn transaction_pending(&self) -> bool {
        self.transaction_pending
    }

    /// Returns whether a reset was deferred until the active transaction finishes.
    pub const fn reset_after_transaction(&self) -> bool {
        self.reset_after_transaction
    }

    /// Returns whether `insert` marked `m_need_reset`.
    pub const fn need_reset(&self) -> bool {
        self.need_reset
    }

    /// Returns a slice of cached playlist media items.
    pub fn cached_items(&self) -> &[MlPlaylistMedia] {
        &self.cache
    }

    /// Replaces the cached playlist items (e.g. after `MLPlaylistModelLoader::load`).
    pub fn set_cached_items(&mut self, items: Vec<MlPlaylistMedia>) {
        self.cache = items;
    }

    /// Returns all recorded signals emitted by the model.
    pub fn signals(&self) -> &[ModelSignal] {
        &self.signals
    }

    /// Drains and returns all recorded signals emitted by the model.
    pub fn take_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Inserts `items` into the playlist at position `at` (`MLPlaylistModel::insert`).
    pub fn insert(
        &mut self,
        ml: &mut dyn PlaylistMediaLib,
        items: &[PlaylistInputMedia],
        at: usize,
    ) -> VlcResult<()> {
        let id = self.parent_id.id;
        if id == INVALID_MLITEMID_ID {
            return Err(VlcError::InvalidArg(
                "MLPlaylistModel::insert requires a valid parent playlist id".to_owned(),
            ));
        }

        if self.transaction_pending {
            return Ok(());
        }

        self.set_transaction_pending(true);

        let mut media_id_list = Vec::with_capacity(items.len());
        let mut resolved_medias = Vec::with_capacity(items.len());

        for media in items {
            let ml_media = ml
                .get_media_by_mrl(&media.uri)
                .or_else(|| ml.new_external_media(&media.uri));
            let Some(ml_media) = ml_media else {
                continue;
            };
            media_id_list.push(ml_media.id.id);
            resolved_medias.push(ml_media);
        }

        if !media_id_list.is_empty() {
            if let Err(err) = ml.playlist_insert(id, &media_id_list, at) {
                self.end_transaction();
                return Err(err);
            }
            self.insert_item_list_in_cache(resolved_medias, at);
            self.need_reset = true;
        }

        self.end_transaction();
        Ok(())
    }

    /// Moves items at `indexes` to destination row `to` (`MLPlaylistModel::move`).
    pub fn move_items(
        &mut self,
        ml: &mut dyn PlaylistMediaLib,
        indexes: &[usize],
        to: usize,
    ) -> VlcResult<()> {
        if indexes.is_empty() || self.transaction_pending {
            return Ok(());
        }

        let id = self.parent_id.id;
        if id == INVALID_MLITEMID_ID {
            return Err(VlcError::InvalidArg(
                "MLPlaylistModel::move requires a valid parent playlist id".to_owned(),
            ));
        }

        // Get ranges in ascending order.
        let range_list = Self::get_sorted_rows_ranges(indexes, true);
        if range_list.is_empty() {
            return Ok(());
        }

        // Split ranges between those above and those below the destination.
        let mut high_low_ranges = HighLowRanges {
            low_to: to,
            high_to: to,
            low_ranges: Vec::new(),
            low_range_it: 0,
            high_ranges: Vec::new(),
            high_range_it: 0,
        };

        for (first, second) in range_list {
            if second + 1 < to {
                high_low_ranges.low_ranges.push((first, second));
            } else if first > to {
                high_low_ranges.high_ranges.push((first, second));
            } else {
                // Range overlaps destination; it does not need to be moved.
                high_low_ranges.low_to = first;
                high_low_ranges.high_to = second;
            }
        }
        high_low_ranges.low_range_it = high_low_ranges.low_ranges.len();
        high_low_ranges.high_range_it = 0;

        self.set_transaction_pending(true);
        let result = self.move_impl(ml, id, high_low_ranges);
        if result.is_err() {
            self.end_transaction();
        }
        result
    }

    fn move_impl(
        &mut self,
        ml: &mut dyn PlaylistMediaLib,
        playlist_id: i64,
        mut ranges: HighLowRanges,
    ) -> VlcResult<()> {
        while ranges.low_range_it > 0 {
            let (low, high) = ranges.low_ranges[ranges.low_range_it - 1];
            debug_assert!(low <= high);
            let nb_element = high - low + 1;
            let ml_to = ranges.low_to.saturating_sub(1);
            ml.playlist_move(playlist_id, low, ml_to, nb_element)?;
            let new_to = ranges.low_to - nb_element;
            self.move_range_in_cache(low, high, ranges.low_to);
            ranges.low_to = new_to;
            ranges.low_range_it -= 1;
        }

        while ranges.high_range_it < ranges.high_ranges.len() {
            let (low, high) = ranges.high_ranges[ranges.high_range_it];
            debug_assert!(low <= high);
            let nb_element = high - low + 1;
            ml.playlist_move(playlist_id, low, ranges.high_to, nb_element)?;
            let new_to = ranges.high_to + nb_element;
            self.move_range_in_cache(low, high, ranges.high_to);
            ranges.high_to = new_to;
            ranges.high_range_it += 1;
        }

        self.end_transaction();
        Ok(())
    }

    /// Removes items at `indexes` from the playlist (`MLPlaylistModel::remove`).
    pub fn remove(
        &mut self,
        ml: &mut dyn PlaylistMediaLib,
        indexes: &[usize],
    ) -> VlcResult<()> {
        if indexes.is_empty() || self.transaction_pending {
            return Ok(());
        }

        let id = self.parent_id.id;
        if id == INVALID_MLITEMID_ID {
            return Err(VlcError::InvalidArg(
                "MLPlaylistModel::remove requires a valid parent playlist id".to_owned(),
            ));
        }

        // Get ranges in decreasing order to avoid invalidating lower indices.
        let range_list = Self::get_sorted_rows_ranges(indexes, false);
        if range_list.is_empty() {
            return Ok(());
        }

        self.set_transaction_pending(true);
        let result = self.remove_impl(ml, id, &range_list);
        if result.is_err() {
            self.end_transaction();
        }
        result
    }

    fn remove_impl(
        &mut self,
        ml: &mut dyn PlaylistMediaLib,
        playlist_id: i64,
        range_list: &[(usize, usize)],
    ) -> VlcResult<()> {
        for &(first, second) in range_list {
            let count = second - first + 1;
            ml.playlist_remove(playlist_id, first, count)?;
            self.delete_range_in_cache(first, second);
        }
        self.end_transaction();
        Ok(())
    }

    fn end_transaction(&mut self) {
        self.set_transaction_pending(false);
    }

    fn set_transaction_pending(&mut self, value: bool) {
        if self.transaction_pending == value {
            return;
        }

        self.transaction_pending = value;

        if !value && self.reset_after_transaction {
            self.reset_after_transaction = false;
            self.signals.push(ModelSignal::ResetRequested);
        }

        self.signals
            .push(ModelSignal::TransactionPendingChanged(value));
    }

    /// Returns the role name mapping (`MLPlaylistModel::roleNames`).
    pub fn role_names() -> HashMap<i32, &'static str> {
        MLPlaylistModelRole::ALL
            .iter()
            .map(|&role| (role as i32, role.role_name()))
            .collect()
    }

    /// Extracts role data for `item` (`MLPlaylistModel::itemRoleData`).
    ///
    /// When `role` is [`MLPlaylistModelRole::MediaThumbnail`], and `item` is a video
    /// whose small thumbnail status is `Missing` or `Failure`, this triggers thumbnail
    /// generation via `ml` (if provided) and records a
    /// [`ModelSignal::ThumbnailGenerationRequested`] signal.
    pub fn item_role_data(
        &mut self,
        ml: Option<&mut dyn PlaylistMediaLib>,
        item: &MlPlaylistMedia,
        role: i32,
    ) -> RoleValue {
        let Some(role_kind) = MLPlaylistModelRole::from_i32(role) else {
            return RoleValue::Invalid;
        };

        match role_kind {
            MLPlaylistModelRole::MediaId => RoleValue::Id(item.id),
            MLPlaylistModelRole::MediaIsNew => RoleValue::Bool(item.is_new),
            MLPlaylistModelRole::MediaTitle => RoleValue::String(item.title.clone()),
            MLPlaylistModelRole::MediaThumbnail => {
                let (thumbnail, status) = item.small_cover();
                if item.media_type == VlcMlMediaType::Video
                    && matches!(
                        status,
                        VlcMlThumbnailStatus::Missing | VlcMlThumbnailStatus::Failure
                    )
                {
                    self.generate_thumbnail(ml, item.id);
                }
                RoleValue::String(thumbnail.to_owned())
            }
            MLPlaylistModelRole::MediaDuration => RoleValue::Duration(item.duration),
            MLPlaylistModelRole::MediaProgress => RoleValue::Progress(item.progress),
            MLPlaylistModelRole::MediaPlaycount => RoleValue::PlayCount(item.play_count),
            MLPlaylistModelRole::MediaResolution => RoleValue::String(item.resolution_name.clone()),
            MLPlaylistModelRole::MediaChannel => RoleValue::String(item.channel.clone()),
            MLPlaylistModelRole::MediaMrl => RoleValue::String(item.mrl.clone()),
            MLPlaylistModelRole::MediaDisplayMrl => RoleValue::String(item.display_mrl.clone()),
            MLPlaylistModelRole::MediaVideoTrack => {
                RoleValue::VideoTracks(item.video_tracks.clone())
            }
            MLPlaylistModelRole::MediaAudioTrack => {
                RoleValue::AudioTracks(item.audio_tracks.clone())
            }
            MLPlaylistModelRole::MediaTitleFirstSymbol => {
                RoleValue::String(get_first_symbol(&item.title))
            }
        }
    }

    /// Maps a QML sort column name to `vlc_ml_sorting_criteria_t` (`MLPlaylistModel::nameToCriteria`).
    pub fn name_to_criteria(name: &str) -> VlcMlSortingCriteria {
        match name {
            "id" => VlcMlSortingCriteria::Default,
            "title" => VlcMlSortingCriteria::Alpha,
            "duration" => VlcMlSortingCriteria::Duration,
            "playcount" => VlcMlSortingCriteria::PlayCount,
            _ => VlcMlSortingCriteria::Default,
        }
    }

    /// Constructs the loader associated with this model (`MLPlaylistModel::createMLLoader`).
    pub const fn create_ml_loader(&self) -> MLPlaylistModelLoader {
        MLPlaylistModelLoader::new(self.parent_id)
    }

    /// Handles media library events (`MLPlaylistModel::onVlcMlEvent`).
    pub fn on_vlc_ml_event(&mut self, ml: Option<&dyn PlaylistMediaLib>, event: &MlEvent) {
        match event.event_type {
            VlcMlEventType::MediaUpdated => {
                let item_id = MlItemId::new(event.entity_id, VlcMlParentType::Unknown);
                self.update_item_in_cache(ml, item_id);
            }
            VlcMlEventType::PlaylistUpdated => {
                let item_id = MlItemId::new(event.entity_id, VlcMlParentType::Playlist);
                if self.parent_id == item_id {
                    if self.transaction_pending {
                        self.reset_after_transaction = true;
                    } else {
                        self.signals.push(ModelSignal::ResetRequested);
                    }
                }
            }
            VlcMlEventType::MediaDeleted => {
                let item_id = MlItemId::new(event.entity_id, VlcMlParentType::Unknown);
                self.delete_item_in_cache(item_id);
            }
            VlcMlEventType::PlaylistDeleted => {
                let item_id = MlItemId::new(event.entity_id, VlcMlParentType::Playlist);
                if self.parent_id == item_id {
                    self.cache.clear();
                    self.signals.push(ModelSignal::ResetRequested);
                }
            }
            VlcMlEventType::Other(_) => {}
        }
    }

    /// Updates a cached item's thumbnail after async generation (`MLPlaylistModel::thumbnailUpdated`).
    pub fn thumbnail_updated(
        &mut self,
        row: usize,
        mrl: impl Into<String>,
        status: VlcMlThumbnailStatus,
    ) -> VlcResult<()> {
        let Some(item) = self.cache.get_mut(row) else {
            return Err(VlcError::InvalidArg(format!(
                "thumbnail_updated row {row} out of bounds (len={})",
                self.cache.len()
            )));
        };
        item.set_small_cover(mrl, status);
        self.signals.push(ModelSignal::DataChanged {
            first_row: row,
            last_row: row,
            roles: vec![MLPlaylistModelRole::MediaThumbnail],
        });
        Ok(())
    }

    /// Groups row indices into contiguous inclusive `(low, high)` ranges (`MLPlaylistModel::getSortedRowsRanges`).
    pub fn get_sorted_rows_ranges(indexes: &[usize], asc: bool) -> Vec<(usize, usize)> {
        if indexes.is_empty() {
            return Vec::new();
        }

        let mut rows: Vec<usize> = indexes.to_vec();
        rows.sort_unstable();
        rows.dedup();

        let mut range_list = Vec::new();
        let mut low = rows[0];
        let mut high = rows[0];

        for &value in &rows[1..] {
            if value != high + 1 {
                range_list.push((low, high));
                low = value;
            }
            high = value;
        }
        range_list.push((low, high));

        if !asc {
            range_list.reverse();
        }

        range_list
    }

    /// Requests thumbnail generation for `item_id` (`MLPlaylistModel::generateThumbnail`).
    pub fn generate_thumbnail(
        &mut self,
        ml: Option<&mut dyn PlaylistMediaLib>,
        item_id: MlItemId,
    ) {
        if let Some(media_lib) = ml {
            media_lib.media_generate_thumbnail(
                item_id.id,
                VlcMlThumbnailSize::Small,
                PLAYLIST_THUMBNAIL_WIDTH,
                PLAYLIST_THUMBNAIL_HEIGHT,
                PLAYLIST_THUMBNAIL_POSITION,
            );
        }
        self.signals.push(ModelSignal::ThumbnailGenerationRequested {
            media_id: item_id.id,
            size: VlcMlThumbnailSize::Small,
            width: PLAYLIST_THUMBNAIL_WIDTH,
            height: PLAYLIST_THUMBNAIL_HEIGHT,
            position: PLAYLIST_THUMBNAIL_POSITION,
        });
    }

    fn insert_item_list_in_cache(&mut self, items: Vec<MlPlaylistMedia>, position: usize) {
        let insert_at = position.min(self.cache.len());
        self.cache.splice(insert_at..insert_at, items);
    }

    fn move_range_in_cache(&mut self, first: usize, last: usize, to: usize) {
        if first > last || last >= self.cache.len() {
            return;
        }
        if first <= to && to <= last {
            return;
        }
        let clamped_to = to.min(self.cache.len());
        let moved: Vec<MlPlaylistMedia> = self.cache.drain(first..=last).collect();
        let insert_at = if clamped_to < first {
            clamped_to
        } else {
            clamped_to - moved.len()
        };
        self.cache.splice(insert_at..insert_at, moved);
    }

    fn delete_range_in_cache(&mut self, first: usize, last: usize) {
        if first > last || last >= self.cache.len() {
            return;
        }
        self.cache.drain(first..=last);
    }

    fn update_item_in_cache(&mut self, ml: Option<&dyn PlaylistMediaLib>, item_id: MlItemId) {
        let Some(pos) = self.cache.iter().position(|item| item.id == item_id) else {
            return;
        };
        if let Some(media_lib) = ml {
            if let Some(updated) = media_lib.get_media(item_id.id) {
                self.cache[pos] = updated;
            }
        }
        self.signals.push(ModelSignal::DataChanged {
            first_row: pos,
            last_row: pos,
            roles: Vec::new(),
        });
    }

    fn delete_item_in_cache(&mut self, item_id: MlItemId) {
        if let Some(pos) = self.cache.iter().position(|item| item.id == item_id) {
            self.cache.remove(pos);
            self.signals.push(ModelSignal::ResetRequested);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockPlaylistMediaLib {
        next_id: i64,
        media_by_id: HashMap<i64, MlPlaylistMedia>,
        playlists: HashMap<i64, Vec<i64>>,
        generated_thumbnails: Vec<(i64, VlcMlThumbnailSize, u32, u32, f32)>,
    }

    impl MockPlaylistMediaLib {
        fn new() -> Self {
            Self {
                next_id: 100,
                ..Self::default()
            }
        }

        fn seed_playlist(&mut self, playlist_id: i64, items: Vec<MlPlaylistMedia>) {
            let mut ids = Vec::with_capacity(items.len());
            for item in items {
                ids.push(item.id.id);
                self.media_by_id.insert(item.id.id, item);
            }
            self.playlists.insert(playlist_id, ids);
        }
    }

    impl PlaylistMediaLib for MockPlaylistMediaLib {
        fn get_media_by_mrl(&mut self, uri: &str) -> Option<MlPlaylistMedia> {
            self.media_by_id.values().find(|m| m.mrl == uri).cloned()
        }

        fn new_external_media(&mut self, uri: &str) -> Option<MlPlaylistMedia> {
            self.next_id += 1;
            let media = MlPlaylistMedia::new(self.next_id, uri, uri);
            self.media_by_id.insert(media.id.id, media.clone());
            Some(media)
        }

        fn playlist_insert(
            &mut self,
            playlist_id: i64,
            media_ids: &[i64],
            at: usize,
        ) -> VlcResult<()> {
            let list = self.playlists.entry(playlist_id).or_default();
            let pos = at.min(list.len());
            list.splice(pos..pos, media_ids.iter().copied());
            Ok(())
        }

        fn playlist_move(
            &mut self,
            playlist_id: i64,
            from: usize,
            to: usize,
            nb_element: usize,
        ) -> VlcResult<()> {
            let list = self.playlists.entry(playlist_id).or_default();
            let end = from + nb_element;
            let moved: Vec<i64> = list.drain(from..end).collect();
            let insert_at = if to < from {
                to
            } else {
                (to + 1).saturating_sub(moved.len()).min(list.len())
            };
            list.splice(insert_at..insert_at, moved);
            Ok(())
        }

        fn playlist_remove(
            &mut self,
            playlist_id: i64,
            pos: usize,
            nb_element: usize,
        ) -> VlcResult<()> {
            let list = self.playlists.entry(playlist_id).or_default();
            list.drain(pos..pos + nb_element);
            Ok(())
        }

        fn media_generate_thumbnail(
            &mut self,
            media_id: i64,
            size: VlcMlThumbnailSize,
            width: u32,
            height: u32,
            position: f32,
        ) {
            self.generated_thumbnails
                .push((media_id, size, width, height, position));
        }

        fn count_playlist_media(&self, playlist_id: i64, _query_params: &VlcMlQueryParams) -> usize {
            self.playlists.get(&playlist_id).map_or(0, Vec::len)
        }

        fn list_playlist_media(
            &self,
            playlist_id: i64,
            _query_params: &VlcMlQueryParams,
        ) -> Vec<MlPlaylistMedia> {
            self.playlists
                .get(&playlist_id)
                .into_iter()
                .flatten()
                .filter_map(|id| self.media_by_id.get(id).cloned())
                .collect()
        }

        fn get_media(&self, media_id: i64) -> Option<MlPlaylistMedia> {
            self.media_by_id.get(&media_id).cloned()
        }
    }

    #[test]
    fn sorted_rows_ranges_and_criteria_mapping() {
        assert_eq!(
            MLPlaylistModel::get_sorted_rows_ranges(&[5, 1, 2, 3, 7, 8, 2], true),
            vec![(1, 3), (5, 5), (7, 8)]
        );
        assert_eq!(
            MLPlaylistModel::get_sorted_rows_ranges(&[5, 1, 2, 3, 7, 8], false),
            vec![(7, 8), (5, 5), (1, 3)]
        );
        assert_eq!(
            MLPlaylistModel::name_to_criteria("id"),
            VlcMlSortingCriteria::Default
        );
        assert_eq!(
            MLPlaylistModel::name_to_criteria("title"),
            VlcMlSortingCriteria::Alpha
        );
        assert_eq!(
            MLPlaylistModel::name_to_criteria("duration"),
            VlcMlSortingCriteria::Duration
        );
        assert_eq!(
            MLPlaylistModel::name_to_criteria("playcount"),
            VlcMlSortingCriteria::PlayCount
        );
        assert_eq!(
            MLPlaylistModel::name_to_criteria("unknown"),
            VlcMlSortingCriteria::Default
        );
    }

    #[test]
    fn insert_move_and_remove_sync_cache_and_ml() {
        let playlist_id = MlItemId::new(42, VlcMlParentType::Playlist);
        let mut ml = MockPlaylistMediaLib::new();
        ml.seed_playlist(
            42,
            vec![
                MlPlaylistMedia::new(1, "file:///a.mp4", "A"),
                MlPlaylistMedia::new(2, "file:///b.mp4", "B"),
                MlPlaylistMedia::new(3, "file:///c.mp4", "C"),
                MlPlaylistMedia::new(4, "file:///d.mp4", "D"),
            ],
        );

        let mut model = MLPlaylistModel::new(playlist_id);
        let loader = model.create_ml_loader();
        let loaded = loader.load(&ml, &VlcMlQueryParams::default());
        assert_eq!(loader.count(&ml, &VlcMlQueryParams::default()), 4);
        model.set_cached_items(loaded);

        // Move rows [0, 2] before index 4 -> [B, D, A, C].
        model.move_items(&mut ml, &[2, 0], 4).unwrap();
        let titles: Vec<&str> = model.cached_items().iter().map(|m| m.title.as_str()).collect();
        assert_eq!(titles, vec!["B", "D", "A", "C"]);
        assert_eq!(ml.playlists.get(&42).unwrap(), &vec![2, 4, 1, 3]);
        assert!(!model.transaction_pending());

        // Insert a new external media at index 1.
        model
            .insert(&mut ml, &[PlaylistInputMedia::new("file:///ext.mp4")], 1)
            .unwrap();
        assert!(model.need_reset());
        assert_eq!(model.cached_items().len(), 5);
        assert_eq!(model.cached_items()[1].mrl, "file:///ext.mp4");

        // Remove indices [1, 3, 4] -> keeps [B, D].
        model.remove(&mut ml, &[1, 3, 4]).unwrap();
        let remaining: Vec<&str> = model.cached_items().iter().map(|m| m.title.as_str()).collect();
        assert_eq!(remaining, vec!["B", "D"]);

        // Move high range [1] ("D") before index 0 -> [D, B].
        model.move_items(&mut ml, &[1], 0).unwrap();
        let reordered: Vec<&str> = model.cached_items().iter().map(|m| m.title.as_str()).collect();
        assert_eq!(reordered, vec!["D", "B"]);
        assert_eq!(ml.playlists.get(&42).unwrap(), &vec![4, 2]);
    }

    #[test]
    fn roles_thumbnail_generation_and_deferred_playlist_reset() {
        let role_map = MLPlaylistModel::role_names();
        assert_eq!(role_map.len(), 14);
        assert_eq!(
            role_map.get(&(MLPlaylistModelRole::MediaTitle as i32)),
            Some(&"title")
        );
        assert_eq!(
            role_map.get(&(MLPlaylistModelRole::MediaTitleFirstSymbol as i32)),
            Some(&"title_first_symbol")
        );

        let mut ml = MockPlaylistMediaLib::new();
        let mut video = MlPlaylistMedia::new(7, "file:///movie.mkv", "inception");
        video.media_type = VlcMlMediaType::Video;
        video.duration = vlc_tick_from_sec(120);
        video.small_cover_status = VlcMlThumbnailStatus::Missing;

        let playlist_id = MlItemId::new(9, VlcMlParentType::Playlist);
        let mut model = MLPlaylistModel::new(playlist_id);
        model.set_cached_items(vec![video.clone()]);

        assert_eq!(
            model.item_role_data(None, &video, MLPlaylistModelRole::MediaTitleFirstSymbol as i32),
            RoleValue::String("I".to_owned())
        );
        assert_eq!(
            model.item_role_data(None, &video, MLPlaylistModelRole::MediaDuration as i32),
            RoleValue::Duration(vlc_tick_from_sec(120))
        );
        assert_eq!(
            model.item_role_data(Some(&mut ml), &video, MLPlaylistModelRole::MediaThumbnail as i32),
            RoleValue::String(String::new())
        );
        assert_eq!(
            ml.generated_thumbnails,
            vec![(7, VlcMlThumbnailSize::Small, 512, 320, 0.15)]
        );

        model
            .thumbnail_updated(0, "file:///thumb.png", VlcMlThumbnailStatus::Available)
            .unwrap();
        assert_eq!(model.cached_items()[0].small_cover, "file:///thumb.png");

        // Deferred reset while a transaction is pending.
        model.set_transaction_pending(true);
        model.on_vlc_ml_event(None, &MlEvent::new(VlcMlEventType::PlaylistUpdated, 9));
        assert!(model.reset_after_transaction());
        model.take_signals();
        model.end_transaction();
        assert_eq!(
            model.signals(),
            &[
                ModelSignal::ResetRequested,
                ModelSignal::TransactionPendingChanged(false),
            ]
        );
    }
}
