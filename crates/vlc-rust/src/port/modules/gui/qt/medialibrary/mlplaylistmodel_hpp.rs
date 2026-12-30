//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlplaylistmodel.hpp`.
//!
//! Copyright (C) 2021 VLC authors and VideoLAN
//!
//! This module preserves the upstream GPL-2.0-or-later / LGPL-2.1-or-later
//! provenance and faithfully ports the `MLPlaylistModel` interface, Qt item
//! roles, sorting criteria mapping, transaction lifecycle, contiguous row-range
//! grouping (`getSortedRowsRanges`, `HighLowRanges`), and `Loader` contract
//! into self-contained safe Rust.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::prelude::*;

/// Qt `Qt::DisplayRole` constant (`0`).
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Qt `Qt::UserRole` constant (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Default thumbnail width generated for playlist video items.
pub const PLAYLIST_THUMBNAIL_WIDTH: u32 = 512;

/// Default thumbnail height generated for playlist video items.
pub const PLAYLIST_THUMBNAIL_HEIGHT: u32 = 320;

/// Default normalized seek position for playlist thumbnail generation.
pub const PLAYLIST_THUMBNAIL_POSITION: f32 = 0.15;

/// Model roles exposed by `MLPlaylistModel` (`MLPlaylistModel::Role`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum PlaylistRole {
    MediaId = QT_USER_ROLE + 1,
    MediaIsNew,
    MediaTitle,
    MediaThumbnail,
    MediaDuration,
    MediaProgress,
    MediaPlayCount,
    MediaResolution,
    MediaChannel,
    MediaMrl,
    MediaDisplayMrl,
    MediaVideoTrack,
    MediaAudioTrack,
    MediaTitleFirstSymbol,
}

impl PlaylistRole {
    /// All roles defined by `MLPlaylistModel::Role` in declaration order.
    pub const ALL: [Self; 14] = [
        Self::MediaId,
        Self::MediaIsNew,
        Self::MediaTitle,
        Self::MediaThumbnail,
        Self::MediaDuration,
        Self::MediaProgress,
        Self::MediaPlayCount,
        Self::MediaResolution,
        Self::MediaChannel,
        Self::MediaMrl,
        Self::MediaDisplayMrl,
        Self::MediaVideoTrack,
        Self::MediaAudioTrack,
        Self::MediaTitleFirstSymbol,
    ];

    /// Converts a raw integer role identifier to `PlaylistRole`.
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
            x if x == Self::MediaId as i32 => Some(Self::MediaId),
            x if x == Self::MediaIsNew as i32 => Some(Self::MediaIsNew),
            x if x == Self::MediaTitle as i32 => Some(Self::MediaTitle),
            x if x == Self::MediaThumbnail as i32 => Some(Self::MediaThumbnail),
            x if x == Self::MediaDuration as i32 => Some(Self::MediaDuration),
            x if x == Self::MediaProgress as i32 => Some(Self::MediaProgress),
            x if x == Self::MediaPlayCount as i32 => Some(Self::MediaPlayCount),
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

    /// Returns the numeric Qt role identifier.
    pub const fn as_i32(self) -> i32 {
        self as i32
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
            Self::MediaPlayCount => "playcount",
            Self::MediaResolution => "resolution_name",
            Self::MediaChannel => "channel",
            Self::MediaMrl => "mrl",
            Self::MediaDisplayMrl => "display_mrl",
            Self::MediaVideoTrack => "videoDesc",
            Self::MediaAudioTrack => "audioDesc",
            Self::MediaTitleFirstSymbol => "title_first_symbol",
        }
    }
}

/// Parent entity type (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

/// MediaLibrary item identifier (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlItemId {
    pub id: i64,
    pub item_type: MlParentType,
}

impl MlItemId {
    pub const fn new(id: i64, item_type: MlParentType) -> Self {
        Self { id, item_type }
    }
}

/// MediaLibrary sorting criteria (`vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlSortingCriteria {
    #[default]
    Default,
    Alpha,
    Duration,
    InsertionDate,
    LastModificationDate,
    ReleaseDate,
    FileSize,
    Artist,
    PlayCount,
    Album,
    Filename,
    TrackNumber,
    TrackId,
    NbVideo,
    NbAudio,
    NbMedia,
}

/// MediaLibrary media type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    Crash,
    PersistentFailure,
}

/// Query parameters passed to MediaLibrary loaders (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlQueryParams {
    pub desc: bool,
    pub nb_results: u32,
    pub offset: u32,
    pub sort: MlSortingCriteria,
    pub pattern: Option<String>,
}

/// MediaLibrary event kind (`MLEvent::i_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlEventType {
    MediaUpdated,
    PlaylistUpdated,
    PlaylistDeleted,
    MediaDeleted,
    Other(u32),
}

/// Event delivered by the MediaLibrary backend (`MLEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlEvent {
    pub event_type: MlEventType,
    pub entity_id: i64,
}

/// Playlist media item data model (`MLPlaylistMedia` / `MLItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct MlPlaylistMedia {
    pub id: MlItemId,
    pub media_type: MlMediaType,
    pub is_new: bool,
    pub title: String,
    pub thumbnail_mrl: String,
    pub thumbnail_status: MlThumbnailStatus,
    pub duration: VlcTick,
    pub progress: f32,
    pub play_count: i64,
    pub resolution_name: String,
    pub channel: String,
    pub mrl: String,
    pub display_mrl: String,
    pub video_desc: String,
    pub audio_desc: String,
}

impl Default for MlPlaylistMedia {
    fn default() -> Self {
        Self {
            id: MlItemId::default(),
            media_type: MlMediaType::Unknown,
            is_new: false,
            title: String::new(),
            thumbnail_mrl: String::new(),
            thumbnail_status: MlThumbnailStatus::Missing,
            duration: VLC_TICK_INVALID,
            progress: 0.0,
            play_count: 0,
            resolution_name: String::new(),
            channel: String::new(),
            mrl: String::new(),
            display_mrl: String::new(),
            video_desc: String::new(),
            audio_desc: String::new(),
        }
    }
}

impl MlPlaylistMedia {
    /// Returns the item's `MLItemId`.
    pub const fn get_id(&self) -> MlItemId {
        self.id
    }

    /// Updates the small cover MRL and status (`MLPlaylistMedia::setSmallCover`).
    pub fn set_small_cover(&mut self, mrl: impl Into<String>, status: MlThumbnailStatus) {
        self.thumbnail_mrl = mrl.into();
        self.thumbnail_status = status;
    }

    /// Returns the first display symbol of `title`, mirroring `getFirstSymbol`.
    pub fn title_first_symbol(&self) -> String {
        first_symbol_for_title(&self.title)
    }
}

/// Computes the alphabetical index symbol for a media title (`getFirstSymbol`).
pub fn first_symbol_for_title(title: &str) -> String {
    match title.trim_start().chars().next() {
        Some(ch) if ch.is_alphabetic() => ch.to_uppercase().collect(),
        Some(ch) if ch.is_ascii_digit() => "#".to_string(),
        Some(_) | None => "#".to_string(),
    }
}

/// Input descriptor for inserting media into a playlist (`vlc::playlist::Media`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistMediaInput {
    pub uri: String,
    pub title: Option<String>,
}

impl PlaylistMediaInput {
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            title: None,
        }
    }
}

/// Signals emitted by `MlPlaylistModel` corresponding to Qt signals.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PlaylistModelSignal {
    TransactionPendingChanged(bool),
    ResetRequested,
    DataChanged {
        row: usize,
        roles: Vec<PlaylistRole>,
    },
}

/// Contiguous row ranges split around a move destination (`MLPlaylistModel::HighLowRanges`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct HighLowRanges {
    pub low_to: usize,
    pub high_to: usize,
    pub low_ranges: Vec<(usize, usize)>,
    pub low_range_it: usize,
    pub high_ranges: Vec<(usize, usize)>,
    pub high_range_it: usize,
}

impl HighLowRanges {
    /// Splits ascending contiguous ranges into those strictly before and strictly after `to`.
    ///
    /// Mirrors the splitting loop in `MLPlaylistModel::move`:
    /// - Ranges ending strictly before `to - 1` go into `low_ranges`
    /// - Ranges starting strictly after `to` go into `high_ranges`
    /// - A range overlapping `to` anchors `low_to` / `high_to` and is not moved
    pub fn from_sorted_ranges(range_list: &[(usize, usize)], to: usize) -> Self {
        let mut ranges = Self {
            low_to: to,
            high_to: to,
            low_ranges: Vec::new(),
            low_range_it: 0,
            high_ranges: Vec::new(),
            high_range_it: 0,
        };

        for &(first, second) in range_list {
            if second + 1 < to {
                ranges.low_ranges.push((first, second));
            } else if first > to {
                ranges.high_ranges.push((first, second));
            } else {
                // Range overlaps destination, so it does not need to be moved.
                ranges.low_to = first;
                ranges.high_to = second;
            }
        }

        ranges.low_range_it = ranges.low_ranges.len();
        ranges.high_range_it = 0;
        ranges
    }
}

/// Abstract MediaLibrary backend operations used by `MlPlaylistModel` and `MlPlaylistLoader`.
pub trait MlPlaylistBackend {
    fn get_or_create_media_by_mrl(&mut self, input: &PlaylistMediaInput) -> VlcResult<MlPlaylistMedia>;
    fn playlist_insert(&mut self, playlist_id: i64, media_ids: &[i64], at: usize) -> VlcResult<()>;
    fn playlist_move(&mut self, playlist_id: i64, from: usize, to: usize, count: usize) -> VlcResult<()>;
    fn playlist_remove(&mut self, playlist_id: i64, index: usize, count: usize) -> VlcResult<()>;
    fn count_playlist_media(&self, playlist_id: i64, query_params: &MlQueryParams) -> VlcResult<usize>;
    fn list_playlist_media(&self, playlist_id: i64, query_params: &MlQueryParams) -> VlcResult<Vec<MlPlaylistMedia>>;
    fn get_media_by_id(&self, media_id: MlItemId) -> VlcResult<Option<MlPlaylistMedia>>;
    fn generate_thumbnail(
        &mut self,
        media_id: i64,
        width: u32,
        height: u32,
        position: f32,
    ) -> VlcResult<()>;
}

/// Pure-Rust in-memory MediaLibrary store implementing `MlPlaylistBackend`.
#[derive(Debug, Clone, Default)]
pub struct InMemoryPlaylistBackend {
    next_media_id: i64,
    media_by_id: HashMap<i64, MlPlaylistMedia>,
    media_id_by_mrl: HashMap<String, i64>,
    playlists: HashMap<i64, Vec<i64>>,
    pub thumbnail_requests: Vec<(i64, u32, u32, f32)>,
}

impl InMemoryPlaylistBackend {
    pub fn new() -> Self {
        Self {
            next_media_id: 1,
            ..Self::default()
        }
    }

    pub fn insert_existing_media(&mut self, media: MlPlaylistMedia) {
        let id = media.id.id;
        if id >= self.next_media_id {
            self.next_media_id = id + 1;
        }
        self.media_id_by_mrl.insert(media.mrl.clone(), id);
        self.media_by_id.insert(id, media);
    }

    pub fn set_playlist_items(&mut self, playlist_id: i64, media_ids: Vec<i64>) {
        self.playlists.insert(playlist_id, media_ids);
    }

    pub fn playlist_ids(&self, playlist_id: i64) -> &[i64] {
        self.playlists
            .get(&playlist_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

impl MlPlaylistBackend for InMemoryPlaylistBackend {
    fn get_or_create_media_by_mrl(&mut self, input: &PlaylistMediaInput) -> VlcResult<MlPlaylistMedia> {
        if let Some(&id) = self.media_id_by_mrl.get(&input.uri)
            && let Some(existing) = self.media_by_id.get(&id)
        {
            return Ok(existing.clone());
        }

        let id = self.next_media_id;
        self.next_media_id += 1;

        let title = input
            .title
            .clone()
            .unwrap_or_else(|| input.uri.rsplit('/').next().unwrap_or(&input.uri).to_string());

        let media = MlPlaylistMedia {
            id: MlItemId::new(id, MlParentType::Unknown),
            title,
            mrl: input.uri.clone(),
            display_mrl: input.uri.clone(),
            ..MlPlaylistMedia::default()
        };

        self.media_id_by_mrl.insert(input.uri.clone(), id);
        self.media_by_id.insert(id, media.clone());
        Ok(media)
    }

    fn playlist_insert(&mut self, playlist_id: i64, media_ids: &[i64], at: usize) -> VlcResult<()> {
        let entries = self.playlists.entry(playlist_id).or_default();
        let insert_at = at.min(entries.len());
        entries.splice(insert_at..insert_at, media_ids.iter().copied());
        Ok(())
    }

    fn playlist_move(&mut self, playlist_id: i64, from: usize, to: usize, count: usize) -> VlcResult<()> {
        if count == 0 {
            return Ok(());
        }
        let entries = self
            .playlists
            .get_mut(&playlist_id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist {playlist_id}")))?;
        let high = from
            .checked_add(count - 1)
            .ok_or_else(|| VlcError::InvalidArg("move range overflow".to_string()))?;
        if high >= entries.len() {
            return Err(VlcError::InvalidArg("move source out of bounds".to_string()));
        }

        // In vlc_ml_playlist_move, `to` is the target index after removal/insertion:
        // when moving downward (to >= from), `moveImpl` passes `low_to - 1`;
        // when moving upward (to < from), `moveImpl` passes `high_to`.
        let mut moved: Vec<i64> = entries.drain(from..=high).collect();
        let insert_idx = if to > from {
            to.saturating_sub(count - 1).min(entries.len())
        } else {
            to.min(entries.len())
        };
        entries.splice(insert_idx..insert_idx, moved.drain(..));
        Ok(())
    }

    fn playlist_remove(&mut self, playlist_id: i64, index: usize, count: usize) -> VlcResult<()> {
        if count == 0 {
            return Ok(());
        }
        let entries = self
            .playlists
            .get_mut(&playlist_id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist {playlist_id}")))?;
        let end = index
            .checked_add(count)
            .ok_or_else(|| VlcError::InvalidArg("remove range overflow".to_string()))?;
        if end > entries.len() {
            return Err(VlcError::InvalidArg("remove range out of bounds".to_string()));
        }
        entries.drain(index..end);
        Ok(())
    }

    fn count_playlist_media(&self, playlist_id: i64, _query_params: &MlQueryParams) -> VlcResult<usize> {
        Ok(self.playlists.get(&playlist_id).map_or(0, Vec::len))
    }

    fn list_playlist_media(&self, playlist_id: i64, query_params: &MlQueryParams) -> VlcResult<Vec<MlPlaylistMedia>> {
        let mut items: Vec<MlPlaylistMedia> = self
            .playlists
            .get(&playlist_id)
            .into_iter()
            .flatten()
            .filter_map(|id| self.media_by_id.get(id).cloned())
            .collect();

        if let Some(pattern) = &query_params.pattern
            && !pattern.is_empty()
        {
            let needle = pattern.to_lowercase();
            items.retain(|m| m.title.to_lowercase().contains(&needle));
        }

        match query_params.sort {
            MlSortingCriteria::Alpha => {
                items.sort_by(|a, b| a.title.cmp(&b.title));
            }
            MlSortingCriteria::Duration => {
                items.sort_by_key(|m| m.duration);
            }
            MlSortingCriteria::PlayCount => {
                items.sort_by_key(|m| m.play_count);
            }
            _ => {}
        }

        if query_params.desc {
            items.reverse();
        }

        let offset = (query_params.offset as usize).min(items.len());
        let sliced = if query_params.nb_results == 0 {
            items.into_iter().skip(offset).collect()
        } else {
            items
                .into_iter()
                .skip(offset)
                .take(query_params.nb_results as usize)
                .collect()
        };

        Ok(sliced)
    }

    fn get_media_by_id(&self, media_id: MlItemId) -> VlcResult<Option<MlPlaylistMedia>> {
        if media_id.item_type != MlParentType::Unknown {
            return Err(VlcError::InvalidArg(
                "loadItemById expects MlParentType::Unknown".to_string(),
            ));
        }
        Ok(self.media_by_id.get(&media_id.id).cloned())
    }

    fn generate_thumbnail(
        &mut self,
        media_id: i64,
        width: u32,
        height: u32,
        position: f32,
    ) -> VlcResult<()> {
        self.thumbnail_requests
            .push((media_id, width, height, position));
        Ok(())
    }
}

/// Loader operations trait (`MLListCacheLoader::MLOp`).
pub trait MlListCacheOp {
    fn count(&self, backend: &dyn MlPlaylistBackend, query_params: &MlQueryParams) -> VlcResult<usize>;
    fn load(&self, backend: &dyn MlPlaylistBackend, query_params: &MlQueryParams) -> VlcResult<Vec<MlPlaylistMedia>>;
    fn load_item_by_id(
        &self,
        backend: &dyn MlPlaylistBackend,
        item_id: MlItemId,
    ) -> VlcResult<Option<MlPlaylistMedia>>;
}

/// Cache loader for a playlist (`MLPlaylistModel::Loader`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MlPlaylistLoader {
    pub parent_id: MlItemId,
}

impl MlPlaylistLoader {
    pub const fn new(parent_id: MlItemId) -> Self {
        Self { parent_id }
    }
}

impl MlListCacheOp for MlPlaylistLoader {
    fn count(&self, backend: &dyn MlPlaylistBackend, query_params: &MlQueryParams) -> VlcResult<usize> {
        backend.count_playlist_media(self.parent_id.id, query_params)
    }

    fn load(&self, backend: &dyn MlPlaylistBackend, query_params: &MlQueryParams) -> VlcResult<Vec<MlPlaylistMedia>> {
        backend.list_playlist_media(self.parent_id.id, query_params)
    }

    fn load_item_by_id(
        &self,
        backend: &dyn MlPlaylistBackend,
        item_id: MlItemId,
    ) -> VlcResult<Option<MlPlaylistMedia>> {
        if item_id.item_type != MlParentType::Unknown {
            return Err(VlcError::InvalidArg(
                "MLPlaylistModel::Loader::loadItemById requires VLC_ML_PARENT_UNKNOWN".to_string(),
            ));
        }
        backend.get_media_by_id(item_id)
    }
}

/// Qt-independent pure-Rust port of `MLPlaylistModel`.
pub struct MlPlaylistModel {
    parent_id: MlItemId,
    items: Vec<MlPlaylistMedia>,
    transaction_pending: bool,
    reset_after_transaction: bool,
    need_reset: bool,
    pending_thumbnail_requests: Mutex<Vec<MlItemId>>,
    emitted_signals: Vec<PlaylistModelSignal>,
}

impl Default for MlPlaylistModel {
    fn default() -> Self {
        Self::new(MlItemId::new(0, MlParentType::Playlist))
    }
}

impl MlPlaylistModel {
    /// Creates a new `MlPlaylistModel` bound to `parent_id` (`MLPlaylistModel::MLPlaylistModel`).
    pub fn new(parent_id: MlItemId) -> Self {
        Self {
            parent_id,
            items: Vec::new(),
            transaction_pending: false,
            reset_after_transaction: false,
            need_reset: false,
            pending_thumbnail_requests: Mutex::new(Vec::new()),
            emitted_signals: Vec::new(),
        }
    }

    /// Returns the parent playlist identifier (`MLBaseModel::parentId`).
    pub const fn parent_id(&self) -> MlItemId {
        self.parent_id
    }

    /// Returns whether an asynchronous playlist transaction is pending (`transactionPending()`).
    pub const fn transaction_pending(&self) -> bool {
        self.transaction_pending
    }

    /// Returns whether a model reset is needed after insert (`m_need_reset`).
    pub const fn need_reset(&self) -> bool {
        self.need_reset
    }

    /// Returns the currently cached playlist items.
    pub fn items(&self) -> &[MlPlaylistMedia] {
        &self.items
    }

    /// Replaces the cached playlist items (e.g., after `create_ml_loader().load(...)`).
    pub fn set_cached_items(&mut self, items: Vec<MlPlaylistMedia>) {
        self.items = items;
    }

    /// Drains recorded model signals emitted since the last call.
    pub fn take_signals(&mut self) -> Vec<PlaylistModelSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    /// Drains thumbnail generation requests queued during `item_role_data`.
    pub fn take_pending_thumbnail_requests(&self) -> Vec<MlItemId> {
        match self.pending_thumbnail_requests.lock() {
            Ok(mut guard) => std::mem::take(&mut *guard),
            Err(poisoned) => std::mem::take(&mut *poisoned.into_inner()),
        }
    }

    /// Flushes queued thumbnail requests to `backend`.
    pub fn flush_thumbnail_requests(&self, backend: &mut dyn MlPlaylistBackend) -> VlcResult<()> {
        for item_id in self.take_pending_thumbnail_requests() {
            backend.generate_thumbnail(
                item_id.id,
                PLAYLIST_THUMBNAIL_WIDTH,
                PLAYLIST_THUMBNAIL_HEIGHT,
                PLAYLIST_THUMBNAIL_POSITION,
            )?;
        }
        Ok(())
    }

    /// Inserts `items` into the playlist at row `at` (`MLPlaylistModel::insert`).
    pub fn insert(
        &mut self,
        backend: &mut dyn MlPlaylistBackend,
        items: &[PlaylistMediaInput],
        at: usize,
    ) -> VlcResult<()> {
        let playlist_id = self.require_playlist_id()?;
        if self.transaction_pending {
            return Ok(());
        }

        self.set_transaction_pending(true);

        let mut media_ids = Vec::with_capacity(items.len());
        let mut resolved = Vec::with_capacity(items.len());
        for input in items {
            if let Ok(media) = backend.get_or_create_media_by_mrl(input) {
                media_ids.push(media.id.id);
                resolved.push(media);
            }
        }

        if !media_ids.is_empty() {
            if let Err(err) = backend.playlist_insert(playlist_id, &media_ids, at) {
                self.end_transaction();
                return Err(err);
            }
            self.insert_item_list_in_cache(resolved, at);
            self.need_reset = true;
        }

        self.end_transaction();
        Ok(())
    }

    /// Moves the specified row `indexes` before row `to` (`MLPlaylistModel::move`).
    pub fn move_rows(
        &mut self,
        backend: &mut dyn MlPlaylistBackend,
        indexes: &[usize],
        to: usize,
    ) -> VlcResult<()> {
        if indexes.is_empty() || self.transaction_pending {
            return Ok(());
        }

        let playlist_id = self.require_playlist_id()?;
        let range_list = Self::get_sorted_rows_ranges(indexes, true);
        if range_list.is_empty() {
            return Ok(());
        }

        let ranges = HighLowRanges::from_sorted_ranges(&range_list, to);
        self.set_transaction_pending(true);
        let result = self.move_impl(backend, playlist_id, ranges);
        if result.is_err() {
            self.end_transaction();
        }
        result
    }

    /// Removes the specified row `indexes` from the playlist (`MLPlaylistModel::remove`).
    pub fn remove(
        &mut self,
        backend: &mut dyn MlPlaylistBackend,
        indexes: &[usize],
    ) -> VlcResult<()> {
        if indexes.is_empty() || self.transaction_pending {
            return Ok(());
        }

        let playlist_id = self.require_playlist_id()?;
        // Decreasing order avoids invalidating earlier indices during sequential removal.
        let range_list = Self::get_sorted_rows_ranges(indexes, false);
        if range_list.is_empty() {
            return Ok(());
        }

        self.set_transaction_pending(true);
        let result = self.remove_impl(backend, playlist_id, &range_list, 0);
        if result.is_err() {
            self.end_transaction();
        }
        result
    }

    /// Returns the role ID -> role name map (`MLPlaylistModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        PlaylistRole::ALL
            .iter()
            .map(|&role| (role.as_i32(), role.role_name()))
            .collect()
    }

    /// Returns the role data value for `item` and `role` (`MLPlaylistModel::itemRoleData`).
    pub fn item_role_data(&self, item: &MlPlaylistMedia, role: i32) -> VlcValue {
        let Some(playlist_role) = PlaylistRole::from_i32(role) else {
            return VlcValue::Void;
        };

        match playlist_role {
            PlaylistRole::MediaId => VlcValue::Int(item.get_id().id),
            PlaylistRole::MediaIsNew => VlcValue::Bool(item.is_new),
            PlaylistRole::MediaTitle => VlcValue::String(item.title.clone()),
            PlaylistRole::MediaThumbnail => {
                if item.media_type == MlMediaType::Video
                    && matches!(
                        item.thumbnail_status,
                        MlThumbnailStatus::Missing | MlThumbnailStatus::Failure
                    )
                {
                    self.generate_thumbnail(item.get_id());
                }
                VlcValue::String(item.thumbnail_mrl.clone())
            }
            PlaylistRole::MediaDuration => VlcValue::Int(item.duration),
            PlaylistRole::MediaProgress => VlcValue::Float(item.progress),
            PlaylistRole::MediaPlayCount => VlcValue::Int(item.play_count),
            PlaylistRole::MediaResolution => VlcValue::String(item.resolution_name.clone()),
            PlaylistRole::MediaChannel => VlcValue::String(item.channel.clone()),
            PlaylistRole::MediaMrl => VlcValue::String(item.mrl.clone()),
            PlaylistRole::MediaDisplayMrl => VlcValue::String(item.display_mrl.clone()),
            PlaylistRole::MediaVideoTrack => VlcValue::String(item.video_desc.clone()),
            PlaylistRole::MediaAudioTrack => VlcValue::String(item.audio_desc.clone()),
            PlaylistRole::MediaTitleFirstSymbol => VlcValue::String(item.title_first_symbol()),
        }
    }

    /// Maps a QML sort role name to `MlSortingCriteria` (`MLPlaylistModel::nameToCriteria`).
    pub fn name_to_criteria(&self, name: &str) -> MlSortingCriteria {
        match name {
            "id" => MlSortingCriteria::Default,
            "title" => MlSortingCriteria::Alpha,
            "duration" => MlSortingCriteria::Duration,
            "playcount" => MlSortingCriteria::PlayCount,
            _ => MlSortingCriteria::Default,
        }
    }

    /// Creates a loader bound to this model's parent playlist (`MLPlaylistModel::createMLLoader`).
    pub fn create_ml_loader(&self) -> MlPlaylistLoader {
        MlPlaylistLoader::new(self.parent_id)
    }

    /// Handles MediaLibrary change events (`MLPlaylistModel::onVlcMlEvent`).
    pub fn on_vlc_ml_event(
        &mut self,
        event: &MlEvent,
        backend: Option<&dyn MlPlaylistBackend>,
    ) -> VlcResult<()> {
        match event.event_type {
            MlEventType::MediaUpdated => {
                let item_id = MlItemId::new(event.entity_id, MlParentType::Unknown);
                if let Some(store) = backend
                    && let Some(updated) = store.get_media_by_id(item_id)?
                {
                    for (row, cached) in self.items.iter_mut().enumerate() {
                        if cached.id == item_id {
                            *cached = updated.clone();
                            self.emitted_signals.push(PlaylistModelSignal::DataChanged {
                                row,
                                roles: Vec::new(),
                            });
                        }
                    }
                }
            }
            MlEventType::PlaylistUpdated => {
                let item_id = MlItemId::new(event.entity_id, MlParentType::Playlist);
                if self.parent_id == item_id {
                    if self.transaction_pending {
                        self.reset_after_transaction = true;
                    } else {
                        self.emitted_signals
                            .push(PlaylistModelSignal::ResetRequested);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Updates a cached item's thumbnail after async generation (`MLPlaylistModel::thumbnailUpdated`).
    pub fn thumbnail_updated(&mut self, row: usize, mrl: &str, status: MlThumbnailStatus) {
        if let Some(item) = self.items.get_mut(row) {
            item.set_small_cover(mrl, status);
            self.emitted_signals.push(PlaylistModelSignal::DataChanged {
                row,
                roles: vec![PlaylistRole::MediaThumbnail],
            });
        }
    }

    /// Groups row indices into contiguous `(low, high)` ranges (`MLPlaylistModel::getSortedRowsRanges`).
    ///
    /// When `asc` is `true`, ranges are sorted ascending; when `false`, descending.
    pub fn get_sorted_rows_ranges(indexes: &[usize], asc: bool) -> Vec<(usize, usize)> {
        if indexes.is_empty() {
            return Vec::new();
        }

        let mut rows = indexes.to_vec();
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

    fn require_playlist_id(&self) -> VlcResult<i64> {
        if self.parent_id.id <= 0 {
            return Err(VlcError::InvalidArg(
                "MLPlaylistModel requires a valid positive playlist parentId".to_string(),
            ));
        }
        Ok(self.parent_id.id)
    }

    fn remove_impl(
        &mut self,
        backend: &mut dyn MlPlaylistBackend,
        playlist_id: i64,
        range_list: &[(usize, usize)],
        index: usize,
    ) -> VlcResult<()> {
        if index >= range_list.len() {
            self.end_transaction();
            return Ok(());
        }

        let (first, second) = range_list[index];
        let count = second.saturating_sub(first) + 1;
        backend.playlist_remove(playlist_id, first, count)?;
        self.delete_range_in_cache(first, second);
        self.remove_impl(backend, playlist_id, range_list, index + 1)
    }

    fn move_impl(
        &mut self,
        backend: &mut dyn MlPlaylistBackend,
        playlist_id: i64,
        mut ranges: HighLowRanges,
    ) -> VlcResult<()> {
        if ranges.low_range_it > 0 {
            let (low, high) = ranges.low_ranges[ranges.low_range_it - 1];
            let nb_element = high.saturating_sub(low) + 1;
            let backend_to = ranges.low_to.saturating_sub(1);
            backend.playlist_move(playlist_id, low, backend_to, nb_element)?;
            self.move_range_in_cache(low, high, ranges.low_to);
            ranges.low_to = ranges.low_to.saturating_sub(nb_element);
            ranges.low_range_it -= 1;
            self.move_impl(backend, playlist_id, ranges)
        } else if ranges.high_range_it < ranges.high_ranges.len() {
            let (low, high) = ranges.high_ranges[ranges.high_range_it];
            let nb_element = high.saturating_sub(low) + 1;
            backend.playlist_move(playlist_id, low, ranges.high_to, nb_element)?;
            self.move_range_in_cache(low, high, ranges.high_to);
            ranges.high_to = ranges.high_to.saturating_add(nb_element);
            ranges.high_range_it += 1;
            self.move_impl(backend, playlist_id, ranges)
        } else {
            self.end_transaction();
            Ok(())
        }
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
            self.emitted_signals
                .push(PlaylistModelSignal::ResetRequested);
        }

        self.emitted_signals
            .push(PlaylistModelSignal::TransactionPendingChanged(value));
    }

    fn generate_thumbnail(&self, item_id: MlItemId) {
        match self.pending_thumbnail_requests.lock() {
            Ok(mut guard) => guard.push(item_id),
            Err(poisoned) => poisoned.into_inner().push(item_id),
        }
    }

    fn insert_item_list_in_cache(&mut self, new_items: Vec<MlPlaylistMedia>, at: usize) {
        let insert_at = at.min(self.items.len());
        self.items.splice(insert_at..insert_at, new_items);
    }

    fn delete_range_in_cache(&mut self, first: usize, last: usize) {
        if first >= self.items.len() || first > last {
            return;
        }
        let end = (last + 1).min(self.items.len());
        self.items.drain(first..end);
    }

    fn move_range_in_cache(&mut self, low: usize, high: usize, to: usize) {
        if low > high || high >= self.items.len() {
            return;
        }
        let count = high - low + 1;
        let clamped_to = to.min(self.items.len());
        if clamped_to <= low {
            self.items[clamped_to..=high].rotate_right(count);
        } else if clamped_to > high + 1 {
            self.items[low..clamped_to].rotate_left(count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_media(id: i64, title: &str, media_type: MlMediaType) -> MlPlaylistMedia {
        MlPlaylistMedia {
            id: MlItemId::new(id, MlParentType::Unknown),
            media_type,
            is_new: id % 2 == 0,
            title: title.to_string(),
            thumbnail_mrl: format!("file:///thumbs/{id}.jpg"),
            thumbnail_status: MlThumbnailStatus::Missing,
            duration: vlc_tick_from_sec(id * 10),
            progress: 0.25,
            play_count: id,
            resolution_name: "1080p".to_string(),
            channel: "Stereo".to_string(),
            mrl: format!("file:///media/{title}.mkv"),
            display_mrl: format!("{title}.mkv"),
            video_desc: "H264".to_string(),
            audio_desc: "AAC".to_string(),
        }
    }

    #[test]
    fn role_names_and_sorting_criteria_match_upstream() {
        let model = MlPlaylistModel::new(MlItemId::new(10, MlParentType::Playlist));
        let names = model.role_names();
        assert_eq!(names.len(), 14);
        assert_eq!(names.get(&(QT_USER_ROLE + 1)), Some(&"id"));
        assert_eq!(names.get(&(PlaylistRole::MediaTitle as i32)), Some(&"title"));
        assert_eq!(names.get(&(PlaylistRole::MediaVideoTrack as i32)), Some(&"videoDesc"));
        assert_eq!(names.get(&(PlaylistRole::MediaAudioTrack as i32)), Some(&"audioDesc"));
        assert_eq!(
            names.get(&(PlaylistRole::MediaTitleFirstSymbol as i32)),
            Some(&"title_first_symbol")
        );

        assert_eq!(model.name_to_criteria("id"), MlSortingCriteria::Default);
        assert_eq!(model.name_to_criteria("title"), MlSortingCriteria::Alpha);
        assert_eq!(model.name_to_criteria("duration"), MlSortingCriteria::Duration);
        assert_eq!(model.name_to_criteria("playcount"), MlSortingCriteria::PlayCount);
        assert_eq!(model.name_to_criteria("unknown"), MlSortingCriteria::Default);
    }

    #[test]
    fn sorted_rows_ranges_and_high_low_split() {
        let asc = MlPlaylistModel::get_sorted_rows_ranges(&[5, 2, 3, 2, 0, 6], true);
        assert_eq!(asc, vec![(0, 0), (2, 3), (5, 6)]);

        let desc = MlPlaylistModel::get_sorted_rows_ranges(&[5, 2, 3, 0, 6], false);
        assert_eq!(desc, vec![(5, 6), (2, 3), (0, 0)]);

        let split = HighLowRanges::from_sorted_ranges(&[(0, 1), (3, 4), (7, 8)], 4);
        assert_eq!(split.low_ranges, vec![(0, 1)]);
        assert_eq!(split.high_ranges, vec![(7, 8)]);
        assert_eq!(split.low_to, 3);
        assert_eq!(split.high_to, 4);
        assert_eq!(split.low_range_it, 1);
        assert_eq!(split.high_range_it, 0);
    }

    #[test]
    fn insert_move_and_remove_preserve_cache_and_backend_order() {
        let playlist_id = MlItemId::new(42, MlParentType::Playlist);
        let mut backend = InMemoryPlaylistBackend::new();
        let mut model = MlPlaylistModel::new(playlist_id);

        let inputs = vec![
            PlaylistMediaInput::new("file:///a.mp4"),
            PlaylistMediaInput::new("file:///b.mp4"),
            PlaylistMediaInput::new("file:///c.mp4"),
            PlaylistMediaInput::new("file:///d.mp4"),
            PlaylistMediaInput::new("file:///e.mp4"),
        ];
        model.insert(&mut backend, &inputs, 0).expect("insert succeeds");
        assert!(!model.transaction_pending());
        assert!(model.need_reset());
        assert_eq!(backend.playlist_ids(42), &[1, 2, 3, 4, 5]);

        // Move rows [0, 2] before index 4 -> [b, d, a, c, e]
        model.move_rows(&mut backend, &[0, 2], 4).expect("move succeeds");
        let cached_ids: Vec<i64> = model.items().iter().map(|m| m.id.id).collect();
        assert_eq!(cached_ids, vec![2, 4, 1, 3, 5]);
        assert_eq!(backend.playlist_ids(42), &[2, 4, 1, 3, 5]);

        // Move rows [2, 4] before index 0 -> [a, e, b, d, c]
        model.move_rows(&mut backend, &[2, 4], 0).expect("move up succeeds");
        let cached_ids: Vec<i64> = model.items().iter().map(|m| m.id.id).collect();
        assert_eq!(cached_ids, vec![1, 5, 2, 4, 3]);
        assert_eq!(backend.playlist_ids(42), &[1, 5, 2, 4, 3]);

        // Remove non-contiguous rows [1, 3, 4] -> [1, 2]
        model.remove(&mut backend, &[1, 3, 4]).expect("remove succeeds");
        let cached_ids: Vec<i64> = model.items().iter().map(|m| m.id.id).collect();
        assert_eq!(cached_ids, vec![1, 2]);
        assert_eq!(backend.playlist_ids(42), &[1, 2]);
    }

    #[test]
    fn item_role_data_thumbnail_request_and_ml_events() {
        let playlist_id = MlItemId::new(7, MlParentType::Playlist);
        let mut backend = InMemoryPlaylistBackend::new();
        let media = sample_media(9, "alpha", MlMediaType::Video);
        backend.insert_existing_media(media.clone());
        backend.set_playlist_items(7, vec![9]);

        let mut model = MlPlaylistModel::new(playlist_id);
        let loader = model.create_ml_loader();
        assert_eq!(loader.count(&backend, &MlQueryParams::default()).unwrap(), 1);
        let loaded = loader.load(&backend, &MlQueryParams::default()).unwrap();
        model.set_cached_items(loaded);

        let thumb = model.item_role_data(&model.items()[0], PlaylistRole::MediaThumbnail.as_i32());
        assert_eq!(thumb, VlcValue::String("file:///thumbs/9.jpg".to_string()));
        model.flush_thumbnail_requests(&mut backend).unwrap();
        assert_eq!(
            backend.thumbnail_requests,
            vec![(9, PLAYLIST_THUMBNAIL_WIDTH, PLAYLIST_THUMBNAIL_HEIGHT, PLAYLIST_THUMBNAIL_POSITION)]
        );

        let sym = model.item_role_data(&model.items()[0], PlaylistRole::MediaTitleFirstSymbol.as_i32());
        assert_eq!(sym, VlcValue::String("A".to_string()));

        model.thumbnail_updated(0, "file:///thumbs/9_ready.jpg", MlThumbnailStatus::Available);
        let signals = model.take_signals();
        assert_eq!(
            signals,
            vec![PlaylistModelSignal::DataChanged {
                row: 0,
                roles: vec![PlaylistRole::MediaThumbnail],
            }]
        );

        model
            .on_vlc_ml_event(
                &MlEvent {
                    event_type: MlEventType::PlaylistUpdated,
                    entity_id: 7,
                },
                Some(&backend),
            )
            .unwrap();
        assert_eq!(model.take_signals(), vec![PlaylistModelSignal::ResetRequested]);
    }
}
