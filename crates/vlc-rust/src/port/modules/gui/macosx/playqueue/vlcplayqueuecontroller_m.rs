//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/playqueue/VLCPlayQueueController.m`
//! (and accompanying declarations from `VLCPlayQueueController.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/playqueue/VLCPlayQueueController.m`
//! - Copyright (C) 2019-2026 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Notification name posted when the playlist playback order changes.
pub const VLC_PLAYBACK_ORDER_CHANGED: &str = "VLCPlaybackOrderChanged";
/// Notification name posted when the playlist repeat mode changes.
pub const VLC_PLAYBACK_REPEAT_CHANGED: &str = "VLCPlaybackRepeatChanged";
/// Notification name posted when availability of a previous item changes.
pub const VLC_PLAYBACK_HAS_PREVIOUS_CHANGED: &str = "VLCPlaybackHasPreviousChanged";
/// Notification name posted when availability of a next item changes.
pub const VLC_PLAYBACK_HAS_NEXT_CHANGED: &str = "VLCPlaybackHasNextChanged";
/// Notification name posted when the current play queue item index changes.
pub const VLC_PLAY_QUEUE_CURRENT_ITEM_INDEX_CHANGED: &str = "VLCPlayQueueCurrentItemIndexChanged";
/// Notification name posted when items are added to the play queue.
pub const VLC_PLAY_QUEUE_ITEMS_ADDED: &str = "VLCPlayQueueItemsAdded";
/// Notification name posted when items are removed from the play queue.
pub const VLC_PLAY_QUEUE_ITEMS_REMOVED: &str = "VLCPlayQueueItemsRemoved";

/// UserDefaults key controlling library play queue mode.
pub const VLC_LIBRARY_PLAY_QUEUE_MODE_DEFAULTS_KEY: &str = "VLCLibraryPlayQueueMode";

/// Sentinel insertion index equivalent to `NSUIntegerMax` for appending at the end.
pub const VLC_PLAY_QUEUE_APPEND_INDEX: usize = usize::MAX;

/// Trusted input option flag (`VLC_INPUT_OPTION_TRUSTED`).
pub const VLC_INPUT_OPTION_TRUSTED: u32 = 0x2;

/// Playlist repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Action taken when media playback stops (`enum vlc_playlist_media_stopped_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistMediaStoppedAction {
    #[default]
    Continue,
    Stop,
    Exit,
}

/// Key used for sorting playlist items (`enum vlc_playlist_sort_key`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistSortKey {
    #[default]
    Title,
    Duration,
    Artist,
    Album,
    AlbumArtist,
    Genre,
    Date,
    TrackNumber,
    DiscNumber,
    Url,
    Rating,
    FileSize,
    FileModified,
}

/// Sort direction (`enum vlc_playlist_sort_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistSortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Combined sort criterion (`struct vlc_playlist_sort_criterion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcPlaylistSortCriterion {
    pub key: VlcPlaylistSortKey,
    pub order: VlcPlaylistSortOrder,
}

/// Player transport state tracked alongside the playlist.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaybackState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// Optical or disc-folder volume type detected for removable local paths.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVolumeType {
    AudioCd,
    Dvd,
    AudioDvd,
    Vcd,
    Svcd,
    Bd,
    VideoTsFolder,
    BdmvFolder,
    Unknown,
}

/// Metadata used to construct a new `VlcInputItem` (`VLCOpenInputMetadata`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcOpenInputMetadata {
    pub mrl_string: String,
    pub item_name: Option<String>,
    pub playback_options: Vec<String>,
}

impl VlcOpenInputMetadata {
    /// Create metadata for a given MRL/URL string.
    pub fn new(mrl_string: impl Into<String>) -> Self {
        Self {
            mrl_string: mrl_string.into(),
            item_name: None,
            playback_options: Vec::new(),
        }
    }

    /// Create metadata from a local filesystem path (`file://` MRL).
    pub fn with_path(path: &str) -> Self {
        let mrl = if path.contains("://") {
            path.to_string()
        } else {
            format!("file://{path}")
        };
        Self::new(mrl)
    }
}

/// Description of a supported playlist export format (`VLCPlaylistExportModuleDescription`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlaylistExportModuleDescription {
    pub human_readable_name: String,
    pub file_extension: String,
    pub module_name: String,
}

/// An input media item (`input_item_t` / `VLCInputItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcInputItem {
    pub uri: String,
    pub name: Option<String>,
    pub duration: VlcTick,
    pub options: Vec<(String, u32)>,
    pub meta: VlcMeta,
    pub file_size: u64,
    pub file_modified: i64,
}

impl VlcInputItem {
    /// Construct a new input item with URI and optional display name.
    pub fn new(uri: impl Into<String>, name: Option<String>) -> Self {
        Self {
            uri: uri.into(),
            name,
            duration: VLC_TICK_INVALID,
            options: Vec::new(),
            meta: VlcMeta::new(),
            file_size: 0,
            file_modified: 0,
        }
    }

    /// Attach a playback option with flags (`input_item_AddOption`).
    pub fn add_option(&mut self, option: impl Into<String>, flags: u32) {
        self.options.push((option.into(), flags));
    }

    /// Resolve effective title for display and sorting.
    pub fn display_title(&self) -> &str {
        if let Some(title) = self.meta.get("title") {
            if !title.is_empty() {
                return title;
            }
        }
        if let Some(name) = self.name.as_deref() {
            if !name.is_empty() {
                return name;
            }
        }
        &self.uri
    }
}

/// Playlist entry pairing a unique stable ID with an input item (`vlc_playlist_item_t` / `VLCPlayQueueItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayQueueItem {
    pub unique_id: i64,
    pub input_item: VlcInputItem,
}

impl VlcPlayQueueItem {
    pub fn new(unique_id: i64, input_item: VlcInputItem) -> Self {
        Self {
            unique_id,
            input_item,
        }
    }
}

/// Cached UI model of the playlist (`VLCPlayQueueModel`).
#[derive(Debug, Clone, Default)]
pub struct VlcPlayQueueModel {
    items: Vec<VlcPlayQueueItem>,
}

impl VlcPlayQueueModel {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Clear all cached items (`dropExistingData`).
    pub fn drop_existing_data(&mut self) {
        self.items.clear();
    }

    /// Append items to the model (`addItems:`).
    pub fn add_items(&mut self, items: Vec<VlcPlayQueueItem>) {
        self.items.extend(items);
    }

    /// Insert items at a specified index (`addItems:atIndex:count:`).
    pub fn add_items_at_index(&mut self, items: Vec<VlcPlayQueueItem>, insertion_index: usize) {
        let clamped = insertion_index.min(self.items.len());
        self.items.splice(clamped..clamped, items);
    }

    /// Move `count` items starting at `index` to `target` (`moveItemAtIndex:toTarget:`).
    pub fn move_items(&mut self, index: usize, target: usize, count: usize) {
        if count == 0 || index >= self.items.len() {
            return;
        }
        let end = (index + count).min(self.items.len());
        let drained: Vec<VlcPlayQueueItem> = self.items.drain(index..end).collect();
        let insert_at = target.min(self.items.len());
        self.items.splice(insert_at..insert_at, drained);
    }

    /// Remove `count` items starting at `index` (`removeItemsInRange:`).
    pub fn remove_items_in_range(&mut self, index: usize, count: usize) {
        if count == 0 || index >= self.items.len() {
            return;
        }
        let end = (index + count).min(self.items.len());
        self.items.drain(index..end);
    }

    /// Replace an existing item (`replaceItemAtIndex:withItem:`).
    pub fn replace_item_at_index(&mut self, index: usize, item: VlcPlayQueueItem) {
        if let Some(slot) = self.items.get_mut(index) {
            *slot = item;
        }
    }

    /// Return a reference to the item at `index`.
    pub fn play_queue_item_at_index(&self, index: usize) -> Option<&VlcPlayQueueItem> {
        self.items.get(index)
    }

    /// Return total number of items in the cached model.
    pub fn number_of_play_queue_items(&self) -> usize {
        self.items.len()
    }

    /// Slice view of all cached items.
    pub fn items(&self) -> &[VlcPlayQueueItem] {
        &self.items
    }
}

/// UI data source state (`VLCPlayQueueDataSource`).
#[derive(Debug, Clone, Default)]
pub struct VlcPlayQueueDataSourceState {
    pub selected_row: usize,
    pub update_count: usize,
    pub last_inserted: Option<(usize, usize)>,
    pub last_updated: Option<(usize, usize)>,
    pub scroll_to_current_count: usize,
}

/// Volume probe metadata for removable optical media resolution in `createInputItemBasedOnMetadata:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLocalVolumeInfo {
    pub is_directory: bool,
    pub is_removable: bool,
    pub is_writable: bool,
    pub volume_type: VlcVolumeType,
    pub bsd_node: String,
    pub display_name: String,
}

/// Media-library stream record used for remembering recent non-file streams.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryStream {
    pub id: i64,
    pub mrl: String,
    pub played: bool,
}

/// Environment/preferences abstraction replacing macOS globals and core hooks.
#[derive(Debug, Clone)]
pub struct VlcPlayQueueEnvironment {
    pub playlist_autostart: bool,
    pub macosx_autoplay: bool,
    pub macosx_recentitems: bool,
    pub library_play_queue_mode: bool,
    pub recent_documents: Vec<String>,
    pub last_opened_timestamps: HashMap<String, i64>,
    pub media_library_available: bool,
    pub media_library_streams: Vec<VlcMediaLibraryStream>,
    pub local_volumes: HashMap<String, VlcLocalVolumeInfo>,
    pub notifications: Vec<String>,
}

impl Default for VlcPlayQueueEnvironment {
    fn default() -> Self {
        Self {
            playlist_autostart: false,
            macosx_autoplay: true,
            macosx_recentitems: true,
            library_play_queue_mode: false,
            recent_documents: Vec::new(),
            last_opened_timestamps: HashMap::new(),
            media_library_available: true,
            media_library_streams: Vec::new(),
            local_volumes: HashMap::new(),
            notifications: Vec::new(),
        }
    }
}

/// Asynchronous playlist callback event matching `struct vlc_playlist_callbacks`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcPlaylistCallbackEvent {
    ItemsReset(Vec<VlcPlayQueueItem>),
    ItemsAdded {
        index: usize,
        items: Vec<VlcPlayQueueItem>,
    },
    ItemsMoved {
        index: usize,
        count: usize,
        target: usize,
    },
    ItemsRemoved {
        index: usize,
        count: usize,
    },
    ItemsUpdated {
        first_updated_index: usize,
        items: Vec<VlcPlayQueueItem>,
    },
    PlaybackRepeatChanged(VlcPlaylistPlaybackRepeat),
    PlaybackOrderChanged(VlcPlaylistPlaybackOrder),
    CurrentItemIndexChanged(Option<usize>),
    HasPreviousChanged(bool),
    HasNextChanged(bool),
    MediaStoppedActionChanged(VlcPlaylistMediaStoppedAction),
}

/// Core playlist backend (`vlc_playlist_t`) with synchronized state and pending callback log.
#[derive(Debug, Default)]
pub struct VlcPlaylist {
    inner: Mutex<VlcPlaylistInner>,
}

#[derive(Debug)]
struct VlcPlaylistInner {
    items: Vec<VlcPlayQueueItem>,
    next_id: i64,
    current_index: Option<usize>,
    playback_order: VlcPlaylistPlaybackOrder,
    playback_repeat: VlcPlaylistPlaybackRepeat,
    stopped_action: VlcPlaylistMediaStoppedAction,
    playback_state: VlcPlaybackState,
    listener_registered: bool,
    pending_events: Vec<VlcPlaylistCallbackEvent>,
    last_export: Option<(String, String)>,
}

impl Default for VlcPlaylistInner {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            next_id: 1,
            current_index: None,
            playback_order: VlcPlaylistPlaybackOrder::Normal,
            playback_repeat: VlcPlaylistPlaybackRepeat::None,
            stopped_action: VlcPlaylistMediaStoppedAction::Continue,
            playback_state: VlcPlaybackState::Stopped,
            listener_registered: false,
            pending_events: Vec::new(),
            last_export: None,
        }
    }
}

impl VlcPlaylist {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn count(&self) -> usize {
        self.inner
            .lock()
            .map(|g| g.items.len())
            .unwrap_or(0)
    }

    pub fn playback_order(&self) -> VlcPlaylistPlaybackOrder {
        self.inner
            .lock()
            .map(|g| g.playback_order)
            .unwrap_or_default()
    }

    pub fn playback_repeat(&self) -> VlcPlaylistPlaybackRepeat {
        self.inner
            .lock()
            .map(|g| g.playback_repeat)
            .unwrap_or_default()
    }

    pub fn playback_state(&self) -> VlcPlaybackState {
        self.inner
            .lock()
            .map(|g| g.playback_state)
            .unwrap_or_default()
    }

    pub fn current_index(&self) -> Option<usize> {
        self.inner.lock().ok().and_then(|g| g.current_index)
    }

    pub fn media_stopped_action(&self) -> VlcPlaylistMediaStoppedAction {
        self.inner
            .lock()
            .map(|g| g.stopped_action)
            .unwrap_or_default()
    }

    pub fn is_listener_registered(&self) -> bool {
        self.inner
            .lock()
            .map(|g| g.listener_registered)
            .unwrap_or(false)
    }

    pub fn last_export(&self) -> Option<(String, String)> {
        self.inner.lock().ok().and_then(|g| g.last_export.clone())
    }

    fn compute_has_prev(
        len: usize,
        current: Option<usize>,
        repeat: VlcPlaylistPlaybackRepeat,
    ) -> bool {
        if len == 0 {
            return false;
        }
        match current {
            None => false,
            Some(idx) => match repeat {
                VlcPlaylistPlaybackRepeat::None | VlcPlaylistPlaybackRepeat::Current => idx > 0,
                VlcPlaylistPlaybackRepeat::All => len > 0,
            },
        }
    }

    fn compute_has_next(
        len: usize,
        current: Option<usize>,
        repeat: VlcPlaylistPlaybackRepeat,
    ) -> bool {
        if len == 0 {
            return false;
        }
        match current {
            None => false,
            Some(idx) => match repeat {
                VlcPlaylistPlaybackRepeat::None | VlcPlaylistPlaybackRepeat::Current => {
                    idx + 1 < len
                }
                VlcPlaylistPlaybackRepeat::All => len > 0,
            },
        }
    }

    fn push_nav_updates(inner: &mut VlcPlaylistInner) {
        let len = inner.items.len();
        let has_prev = Self::compute_has_prev(len, inner.current_index, inner.playback_repeat);
        let has_next = Self::compute_has_next(len, inner.current_index, inner.playback_repeat);
        inner
            .pending_events
            .push(VlcPlaylistCallbackEvent::HasPreviousChanged(has_prev));
        inner
            .pending_events
            .push(VlcPlaylistCallbackEvent::HasNextChanged(has_next));
    }

    fn register_listener(&self) -> (VlcPlaylistPlaybackOrder, VlcPlaylistPlaybackRepeat) {
        let mut inner = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        inner.listener_registered = true;
        if !inner.items.is_empty() {
            let snapshot = inner.items.clone();
            inner
                .pending_events
                .push(VlcPlaylistCallbackEvent::ItemsReset(snapshot));
        }
        (inner.playback_order, inner.playback_repeat)
    }

    fn remove_listener(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.listener_registered = false;
        }
    }

    fn insert_one(&self, insertion_index: usize, input: VlcInputItem) -> VlcResult<usize> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playlist lock poisoned".into()))?;
        let idx = insertion_index.min(inner.items.len());
        let id = inner.next_id;
        inner.next_id += 1;
        let item = VlcPlayQueueItem::new(id, input);
        inner.items.insert(idx, item.clone());
        if let Some(cur) = inner.current_index {
            if idx <= cur {
                let updated_index = Some(cur + 1);
                inner.current_index = updated_index;
                inner
                    .pending_events
                    .push(VlcPlaylistCallbackEvent::CurrentItemIndexChanged(
                        updated_index,
                    ));
            }
        }
        inner
            .pending_events
            .push(VlcPlaylistCallbackEvent::ItemsAdded {
                index: idx,
                items: vec![item],
            });
        Self::push_nav_updates(&mut inner);
        Ok(idx)
    }

    fn play_at(&self, index: usize) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playlist lock poisoned".into()))?;
        if index >= inner.items.len() {
            return Err(VlcError::Generic(format!(
                "index {index} out of bounds (len={})",
                inner.items.len()
            )));
        }
        inner.current_index = Some(index);
        inner.playback_state = VlcPlaybackState::Playing;
        inner
            .pending_events
            .push(VlcPlaylistCallbackEvent::CurrentItemIndexChanged(Some(
                index,
            )));
        Self::push_nav_updates(&mut inner);
        Ok(())
    }

    fn prev(&self) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playlist lock poisoned".into()))?;
        let len = inner.items.len();
        if len == 0 {
            return Err(VlcError::Generic("playlist is empty".into()));
        }
        let next_idx = match inner.current_index {
            Some(i) if i > 0 => i - 1,
            Some(0) if inner.playback_repeat == VlcPlaylistPlaybackRepeat::All => len - 1,
            _ => return Err(VlcError::Generic("no previous playlist item".into())),
        };
        inner.current_index = Some(next_idx);
        inner.playback_state = VlcPlaybackState::Playing;
        inner
            .pending_events
            .push(VlcPlaylistCallbackEvent::CurrentItemIndexChanged(Some(
                next_idx,
            )));
        Self::push_nav_updates(&mut inner);
        Ok(())
    }

    fn next(&self) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playlist lock poisoned".into()))?;
        let len = inner.items.len();
        if len == 0 {
            return Err(VlcError::Generic("playlist is empty".into()));
        }
        let next_idx = match inner.current_index {
            Some(i) if i + 1 < len => i + 1,
            Some(_) if inner.playback_repeat == VlcPlaylistPlaybackRepeat::All => 0,
            None => 0,
            _ => return Err(VlcError::Generic("no next playlist item".into())),
        };
        inner.current_index = Some(next_idx);
        inner.playback_state = VlcPlaybackState::Playing;
        inner
            .pending_events
            .push(VlcPlaylistCallbackEvent::CurrentItemIndexChanged(Some(
                next_idx,
            )));
        Self::push_nav_updates(&mut inner);
        Ok(())
    }

    fn stop(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.playback_state = VlcPlaybackState::Stopped;
        }
    }

    fn pause(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            if inner.playback_state == VlcPlaybackState::Playing {
                inner.playback_state = VlcPlaybackState::Paused;
            }
        }
    }

    fn resume(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            if inner.playback_state == VlcPlaybackState::Paused {
                inner.playback_state = VlcPlaybackState::Playing;
            }
        }
    }

    fn move_by_id(&self, unique_id: i64, target: usize) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playlist lock poisoned".into()))?;
        let src_index = inner
            .items
            .iter()
            .position(|it| it.unique_id == unique_id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist item id {unique_id}")))?;
        let item = inner.items.remove(src_index);
        let dst = target.min(inner.items.len());
        inner.items.insert(dst, item);
        if let Some(cur) = inner.current_index {
            let updated_index = Some(if cur == src_index {
                dst
            } else if src_index < cur && cur <= dst {
                cur - 1
            } else if dst <= cur && cur < src_index {
                cur + 1
            } else {
                cur
            });
            inner.current_index = updated_index;
            inner
                .pending_events
                .push(VlcPlaylistCallbackEvent::CurrentItemIndexChanged(
                    updated_index,
                ));
        }
        inner
            .pending_events
            .push(VlcPlaylistCallbackEvent::ItemsMoved {
                index: src_index,
                count: 1,
                target: dst,
            });
        Self::push_nav_updates(&mut inner);
        Ok(())
    }

    fn remove_indexes(&self, indexes: &BTreeSet<usize>) {
        if indexes.is_empty() {
            return;
        }
        if let Ok(mut inner) = self.inner.lock() {
            // Remove descending in contiguous runs so indices remain valid and events stay accurate.
            let sorted: Vec<usize> = indexes
                .iter()
                .copied()
                .filter(|&i| i < inner.items.len())
                .collect();
            if sorted.is_empty() {
                return;
            }
            for &idx in sorted.iter().rev() {
                inner.items.remove(idx);
                if let Some(cur) = inner.current_index {
                    if cur == idx {
                        inner.current_index = None;
                    } else if idx < cur {
                        inner.current_index = Some(cur - 1);
                    }
                }
            }
            // Coalesce contiguous runs in descending order for notifications.
            let mut runs: Vec<(usize, usize)> = Vec::new();
            for &idx in &sorted {
                if let Some(last) = runs.last_mut() {
                    if last.0 + last.1 == idx {
                        last.1 += 1;
                        continue;
                    }
                }
                runs.push((idx, 1));
            }
            for (start, count) in runs.into_iter().rev() {
                inner
                    .pending_events
                    .push(VlcPlaylistCallbackEvent::ItemsRemoved {
                        index: start,
                        count,
                    });
            }
            let current_index = inner.current_index;
            inner
                .pending_events
                .push(VlcPlaylistCallbackEvent::CurrentItemIndexChanged(
                    current_index,
                ));
            Self::push_nav_updates(&mut inner);
        }
    }

    fn clear(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.items.clear();
            inner.current_index = None;
            inner.playback_state = VlcPlaybackState::Stopped;
            inner
                .pending_events
                .push(VlcPlaylistCallbackEvent::ItemsReset(Vec::new()));
            inner
                .pending_events
                .push(VlcPlaylistCallbackEvent::CurrentItemIndexChanged(None));
            Self::push_nav_updates(&mut inner);
        }
    }

    fn sort(&self, criterion: VlcPlaylistSortCriterion) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playlist lock poisoned".into()))?;
        let current_id = inner
            .current_index
            .and_then(|idx| inner.items.get(idx))
            .map(|it| it.unique_id);

        inner.items.sort_by(|a, b| {
            let ord = compare_items_by_key(&a.input_item, &b.input_item, criterion.key);
            match criterion.order {
                VlcPlaylistSortOrder::Ascending => ord,
                VlcPlaylistSortOrder::Descending => ord.reverse(),
            }
        });

        if let Some(id) = current_id {
            let updated_index = inner.items.iter().position(|it| it.unique_id == id);
            inner.current_index = updated_index;
            inner
                .pending_events
                .push(VlcPlaylistCallbackEvent::CurrentItemIndexChanged(
                    updated_index,
                ));
        }
        let snapshot = inner.items.clone();
        inner
            .pending_events
            .push(VlcPlaylistCallbackEvent::ItemsReset(snapshot));
        Self::push_nav_updates(&mut inner);
        Ok(())
    }

    fn set_playback_order(&self, order: VlcPlaylistPlaybackOrder) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.playback_order = order;
            inner
                .pending_events
                .push(VlcPlaylistCallbackEvent::PlaybackOrderChanged(order));
        }
    }

    fn set_playback_repeat(&self, repeat: VlcPlaylistPlaybackRepeat) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.playback_repeat = repeat;
            inner
                .pending_events
                .push(VlcPlaylistCallbackEvent::PlaybackRepeatChanged(repeat));
            Self::push_nav_updates(&mut inner);
        }
    }

    fn set_media_stopped_action(&self, action: VlcPlaylistMediaStoppedAction) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.stopped_action = action;
            inner
                .pending_events
                .push(VlcPlaylistCallbackEvent::MediaStoppedActionChanged(action));
        }
    }

    fn current_media(&self) -> Option<VlcInputItem> {
        let inner = self.inner.lock().ok()?;
        let idx = inner.current_index?;
        inner.items.get(idx).map(|it| it.input_item.clone())
    }

    fn export(&self, path: &str, module_name: &str) -> VlcResult<String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playlist lock poisoned".into()))?;
        let content = format_playlist_export(&inner.items, module_name)?;
        inner.last_export = Some((path.to_string(), module_name.to_string()));
        Ok(content)
    }

    fn drain_events(&self) -> Vec<VlcPlaylistCallbackEvent> {
        match self.inner.lock() {
            Ok(mut inner) => std::mem::take(&mut inner.pending_events),
            Err(_) => Vec::new(),
        }
    }
}

fn compare_items_by_key(a: &VlcInputItem, b: &VlcInputItem, key: VlcPlaylistSortKey) -> std::cmp::Ordering {
    let meta_str = |item: &VlcInputItem, k: &str| -> String {
        item.meta.get(k).unwrap_or("").to_lowercase()
    };
    let meta_num = |item: &VlcInputItem, k: &str| -> i64 {
        item.meta
            .get(k)
            .and_then(|v| v.trim().parse::<i64>().ok())
            .unwrap_or(0)
    };
    match key {
        VlcPlaylistSortKey::Title => a
            .display_title()
            .to_lowercase()
            .cmp(&b.display_title().to_lowercase()),
        VlcPlaylistSortKey::Duration => a.duration.cmp(&b.duration),
        VlcPlaylistSortKey::Artist => meta_str(a, "artist").cmp(&meta_str(b, "artist")),
        VlcPlaylistSortKey::Album => meta_str(a, "album").cmp(&meta_str(b, "album")),
        VlcPlaylistSortKey::AlbumArtist => {
            meta_str(a, "album_artist").cmp(&meta_str(b, "album_artist"))
        }
        VlcPlaylistSortKey::Genre => meta_str(a, "genre").cmp(&meta_str(b, "genre")),
        VlcPlaylistSortKey::Date => meta_str(a, "date").cmp(&meta_str(b, "date")),
        VlcPlaylistSortKey::TrackNumber => {
            meta_num(a, "track_number").cmp(&meta_num(b, "track_number"))
        }
        VlcPlaylistSortKey::DiscNumber => {
            meta_num(a, "disc_number").cmp(&meta_num(b, "disc_number"))
        }
        VlcPlaylistSortKey::Url => a.uri.cmp(&b.uri),
        VlcPlaylistSortKey::Rating => meta_num(a, "rating").cmp(&meta_num(b, "rating")),
        VlcPlaylistSortKey::FileSize => a.file_size.cmp(&b.file_size),
        VlcPlaylistSortKey::FileModified => a.file_modified.cmp(&b.file_modified),
    }
}

fn format_playlist_export(items: &[VlcPlayQueueItem], module_name: &str) -> VlcResult<String> {
    match module_name {
        "export-m3u" | "export-m3u8" => {
            let mut out = String::from("#EXTM3U\n");
            for item in items {
                let secs = if item.input_item.duration > 0 {
                    sec_from_vlc_tick(item.input_item.duration)
                } else {
                    -1
                };
                out.push_str(&format!(
                    "#EXTINF:{},{}\n{}\n",
                    secs,
                    item.input_item.display_title(),
                    item.input_item.uri
                ));
            }
            Ok(out)
        }
        "export-xspf" => {
            let mut out = String::from(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<playlist version=\"1\" xmlns=\"http://xspf.org/ns/0/\">\n  <trackList>\n",
            );
            for item in items {
                out.push_str("    <track>\n      <location>");
                out.push_str(&xml_escape(&item.input_item.uri));
                out.push_str("</location>\n      <title>");
                out.push_str(&xml_escape(item.input_item.display_title()));
                out.push_str("</title>\n    </track>\n");
            }
            out.push_str("  </trackList>\n</playlist>\n");
            Ok(out)
        }
        "export-html" => {
            let mut out = String::from("<!DOCTYPE html><html><body><ol>\n");
            for item in items {
                out.push_str("  <li>");
                out.push_str(&xml_escape(item.input_item.display_title()));
                out.push_str("</li>\n");
            }
            out.push_str("</ol></body></html>\n");
            Ok(out)
        }
        other => Err(VlcError::Unsupported(format!(
            "unsupported playlist export module: {other}"
        ))),
    }
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Pure-Rust macOS Play Queue Controller (`VLCPlayQueueController`).
#[derive(Debug)]
pub struct VlcPlayQueueController {
    playlist: Arc<VlcPlaylist>,
    pub play_queue_model: VlcPlayQueueModel,
    pub play_queue_data_source: VlcPlayQueueDataSourceState,
    pub current_play_queue_index: Option<usize>,
    pub has_previous_play_queue_item: bool,
    pub has_next_play_queue_item: bool,
    playback_repeat: VlcPlaylistPlaybackRepeat,
    playback_order: VlcPlaylistPlaybackOrder,
    library_play_queue_mode: bool,
    action_after_stop: VlcPlaylistMediaStoppedAction,
    pub unsorted: bool,
    pub last_sort_key: VlcPlaylistSortKey,
    pub last_sort_order: VlcPlaylistSortOrder,
    pub environment: VlcPlayQueueEnvironment,
    sleep_observer_registered: bool,
    listener_active: bool,
    next_ml_stream_id: i64,
}

impl VlcPlayQueueController {
    /// Initialize controller with an existing playlist (`initWithPlaylist:`).
    pub fn init_with_playlist(
        playlist: Arc<VlcPlaylist>,
        environment: VlcPlayQueueEnvironment,
    ) -> Self {
        let (order, repeat) = playlist.register_listener();
        let library_mode = environment.library_play_queue_mode;

        let mut controller = Self {
            playlist,
            play_queue_model: VlcPlayQueueModel::new(),
            play_queue_data_source: VlcPlayQueueDataSourceState::default(),
            current_play_queue_index: None,
            has_previous_play_queue_item: false,
            has_next_play_queue_item: false,
            playback_repeat: repeat,
            playback_order: order,
            library_play_queue_mode: library_mode,
            action_after_stop: VlcPlaylistMediaStoppedAction::Continue,
            unsorted: true,
            last_sort_key: VlcPlaylistSortKey::Title,
            last_sort_order: VlcPlaylistSortOrder::Ascending,
            environment,
            sleep_observer_registered: false,
            listener_active: true,
            next_ml_stream_id: 1,
        };
        controller.flush_playlist_events();
        controller
    }

    /// Access the underlying playlist.
    pub fn playlist(&self) -> &Arc<VlcPlaylist> {
        &self.playlist
    }

    /// Current playback repeat mode.
    pub fn playback_repeat(&self) -> VlcPlaylistPlaybackRepeat {
        self.playback_repeat
    }

    /// Current playback order.
    pub fn playback_order(&self) -> VlcPlaylistPlaybackOrder {
        self.playback_order
    }

    /// Whether library play queue mode is enabled.
    pub fn library_play_queue_mode(&self) -> bool {
        self.library_play_queue_mode
    }

    /// Action executed after media stops.
    pub fn action_after_stop(&self) -> VlcPlaylistMediaStoppedAction {
        self.action_after_stop
    }

    /// Whether the sleep notification observer is currently registered.
    pub fn is_sleep_observer_registered(&self) -> bool {
        self.sleep_observer_registered
    }

    /// Whether the core playlist listener is active.
    pub fn is_listener_active(&self) -> bool {
        self.listener_active
    }

    /// Handle application launch (`applicationDidFinishLaunching:`).
    pub fn application_did_finish_launching(&mut self) -> VlcResult<()> {
        self.sleep_observer_registered = true;
        if self.environment.playlist_autostart
            && self.play_queue_model.number_of_play_queue_items() > 0
        {
            self.start_play_queue()?;
        }
        Ok(())
    }

    /// Handle application termination (`applicationWillTerminate:`).
    pub fn application_will_terminate(&mut self) {
        if self.listener_active {
            self.playlist.remove_listener();
            self.listener_active = false;
        }
        self.sleep_observer_registered = false;
    }

    /// Handle system sleep notification (`computerWillSleep:`).
    pub fn computer_will_sleep(&mut self) {
        self.pause_playback();
    }

    /// Process all queued core playlist callbacks on the controller's main-thread model.
    pub fn flush_playlist_events(&mut self) {
        let events = self.playlist.drain_events();
        for event in events {
            match event {
                VlcPlaylistCallbackEvent::ItemsReset(items) => {
                    self.play_queue_reset_with_items(items);
                }
                VlcPlaylistCallbackEvent::ItemsAdded { index, items } => {
                    let count = items.len();
                    self.play_queue_added(items, index, count);
                }
                VlcPlaylistCallbackEvent::ItemsMoved {
                    index,
                    count,
                    target,
                } => {
                    self.play_queue_moved_index(index, target, count);
                }
                VlcPlaylistCallbackEvent::ItemsRemoved { index, count } => {
                    self.play_queue_removed_items_at_index(index, count);
                }
                VlcPlaylistCallbackEvent::ItemsUpdated {
                    first_updated_index,
                    items,
                } => {
                    self.play_queue_updated_for_index(first_updated_index, &items);
                }
                VlcPlaylistCallbackEvent::PlaybackRepeatChanged(repeat) => {
                    self.play_queue_playback_repeat_updated(repeat);
                }
                VlcPlaylistCallbackEvent::PlaybackOrderChanged(order) => {
                    self.play_queue_playback_order_updated(order);
                }
                VlcPlaylistCallbackEvent::CurrentItemIndexChanged(idx) => {
                    self.current_play_queue_item_index_changed(idx);
                }
                VlcPlaylistCallbackEvent::HasPreviousChanged(has_prev) => {
                    self.play_queue_has_previous_item(has_prev);
                }
                VlcPlaylistCallbackEvent::HasNextChanged(has_next) => {
                    self.play_queue_has_next_item(has_next);
                }
                VlcPlaylistCallbackEvent::MediaStoppedActionChanged(action) => {
                    self.stop_action_changed(action);
                }
            }
        }
    }

    // --- Callback forwarders ---

    pub fn play_queue_reset_with_items(&mut self, items: Vec<VlcPlayQueueItem>) {
        self.play_queue_model.drop_existing_data();
        self.play_queue_model.add_items(items);
        self.play_queue_data_source.update_count += 1;
    }

    pub fn play_queue_added(
        &mut self,
        items: Vec<VlcPlayQueueItem>,
        insertion_index: usize,
        number_of_items: usize,
    ) {
        self.play_queue_model
            .add_items_at_index(items, insertion_index);
        self.play_queue_data_source.last_inserted = Some((insertion_index, number_of_items));
        self.environment
            .notifications
            .push(VLC_PLAY_QUEUE_ITEMS_ADDED.to_string());
    }

    pub fn play_queue_moved_index(&mut self, index: usize, target: usize, count: usize) {
        self.play_queue_model.move_items(index, target, count);
        self.play_queue_data_source.update_count += 1;
    }

    pub fn play_queue_removed_items_at_index(&mut self, index: usize, number_of_items: usize) {
        self.play_queue_model
            .remove_items_in_range(index, number_of_items);
        self.play_queue_data_source.update_count += 1;
        self.environment
            .notifications
            .push(VLC_PLAY_QUEUE_ITEMS_REMOVED.to_string());
    }

    pub fn play_queue_updated_for_index(
        &mut self,
        first_updated_index: usize,
        items: &[VlcPlayQueueItem],
    ) {
        for (i, item) in items.iter().enumerate() {
            let replace_index = first_updated_index + i;
            if replace_index < self.play_queue_model.number_of_play_queue_items() {
                self.play_queue_model
                    .replace_item_at_index(replace_index, item.clone());
            }
        }
        self.play_queue_data_source.last_updated = Some((first_updated_index, items.len()));
    }

    pub fn play_queue_playback_repeat_updated(
        &mut self,
        current_repeat_mode: VlcPlaylistPlaybackRepeat,
    ) {
        self.playback_repeat = current_repeat_mode;
        self.environment
            .notifications
            .push(VLC_PLAYBACK_REPEAT_CHANGED.to_string());
    }

    pub fn play_queue_playback_order_updated(&mut self, current_order: VlcPlaylistPlaybackOrder) {
        self.playback_order = current_order;
        self.environment
            .notifications
            .push(VLC_PLAYBACK_ORDER_CHANGED.to_string());
    }

    pub fn current_play_queue_item_index_changed(&mut self, index: Option<usize>) {
        self.current_play_queue_index = index;
        self.play_queue_data_source.scroll_to_current_count += 1;
        self.environment
            .notifications
            .push(VLC_PLAY_QUEUE_CURRENT_ITEM_INDEX_CHANGED.to_string());
    }

    pub fn play_queue_has_previous_item(&mut self, has_previous: bool) {
        self.has_previous_play_queue_item = has_previous;
        self.environment
            .notifications
            .push(VLC_PLAYBACK_HAS_PREVIOUS_CHANGED.to_string());
    }

    pub fn play_queue_has_next_item(&mut self, has_next: bool) {
        self.has_next_play_queue_item = has_next;
        self.environment
            .notifications
            .push(VLC_PLAYBACK_HAS_NEXT_CHANGED.to_string());
    }

    pub fn stop_action_changed(&mut self, stopped_action: VlcPlaylistMediaStoppedAction) {
        self.action_after_stop = stopped_action;
    }

    // --- UI controller actions ---

    /// Append items to the play queue using `macosx-autoplay` (`addPlayQueueItems:`).
    pub fn add_play_queue_items(&mut self, items: &[VlcOpenInputMetadata]) {
        let autoplay = self.environment.macosx_autoplay;
        self.add_play_queue_items_at_position(items, VLC_PLAY_QUEUE_APPEND_INDEX, autoplay);
    }

    /// Insert metadata-described items at `insertion_index` (`addPlayQueueItems:atPosition:startPlayback:`).
    pub fn add_play_queue_items_at_position(
        &mut self,
        item_array: &[VlcOpenInputMetadata],
        mut insertion_index: usize,
        start_playback: bool,
    ) {
        for (i, item_metadata) in item_array.iter().enumerate() {
            let Some(p_input) = self.create_input_item_based_on_metadata(item_metadata) else {
                continue;
            };
            let actual_index = if insertion_index == VLC_PLAY_QUEUE_APPEND_INDEX {
                self.playlist.count()
            } else {
                insertion_index
            };

            if let Ok(inserted_at) = self.playlist.insert_one(actual_index, p_input) {
                if i == 0 && start_playback {
                    let _ = self.playlist.play_at(inserted_at);
                }
            }

            if insertion_index != VLC_PLAY_QUEUE_APPEND_INDEX {
                insertion_index += 1;
            }
        }
        self.flush_playlist_events();
    }

    /// Insert an already-constructed `VlcInputItem` (`addInputItem:atPosition:startPlayback:`).
    pub fn add_input_item_at_position(
        &mut self,
        input_item: VlcInputItem,
        insertion_index: usize,
        start_playback: bool,
    ) -> VlcResult<()> {
        let target_index = if insertion_index == VLC_PLAY_QUEUE_APPEND_INDEX {
            self.playlist.count()
        } else {
            insertion_index
        };
        let actual = self.playlist.insert_one(target_index, input_item)?;
        if start_playback {
            self.playlist.play_at(actual)?;
        }
        self.flush_playlist_events();
        Ok(())
    }

    /// Move item with `unique_id` to `target` (`moveItemWithID:toPosition:`).
    pub fn move_item_with_id_to_position(&mut self, unique_id: i64, target: usize) -> VlcResult<()> {
        self.playlist.move_by_id(unique_id, target)?;
        self.flush_playlist_events();
        Ok(())
    }

    /// Remove items at the specified indexes (`removeItemsAtIndexes:`).
    pub fn remove_items_at_indexes(&mut self, indexes: &BTreeSet<usize>) {
        if indexes.is_empty() {
            return;
        }
        self.playlist.remove_indexes(indexes);
        self.flush_playlist_events();
    }

    /// Clear all items from the play queue (`clearPlayQueue`).
    pub fn clear_play_queue(&mut self) {
        self.playlist.clear();
        self.flush_playlist_events();
    }

    /// Sort the playlist by `sort_key` and `sort_order` (`sortByKey:andOrder:`).
    pub fn sort_by_key_and_order(
        &mut self,
        sort_key: VlcPlaylistSortKey,
        sort_order: VlcPlaylistSortOrder,
    ) -> VlcResult<()> {
        let criterion = VlcPlaylistSortCriterion {
            key: sort_key,
            order: sort_order,
        };
        self.playlist.sort(criterion)?;
        self.last_sort_key = sort_key;
        self.last_sort_order = sort_order;
        self.unsorted = false;
        self.flush_playlist_events();
        Ok(())
    }

    /// Start playback at `play_queue_data_source.selected_row` (`startPlayQueue`).
    pub fn start_play_queue(&mut self) -> VlcResult<()> {
        let row = self.play_queue_data_source.selected_row;
        self.play_item_at_index(row)
    }

    /// Play the previous item (`playPreviousItem`).
    pub fn play_previous_item(&mut self) -> VlcResult<()> {
        self.playlist.prev()?;
        self.flush_playlist_events();
        Ok(())
    }

    /// Play item at `index` (`playItemAtIndex:`).
    pub fn play_item_at_index(&mut self, index: usize) -> VlcResult<()> {
        self.playlist.play_at(index)?;
        self.flush_playlist_events();
        Ok(())
    }

    /// Play the next item (`playNextItem`).
    pub fn play_next_item(&mut self) -> VlcResult<()> {
        self.playlist.next()?;
        self.flush_playlist_events();
        Ok(())
    }

    /// Stop playback (`stopPlayback`).
    pub fn stop_playback(&mut self) {
        self.playlist.stop();
    }

    /// Pause playback (`pausePlayback`).
    pub fn pause_playback(&mut self) {
        self.playlist.pause();
    }

    /// Resume playback (`resumePlayback`).
    pub fn resume_playback(&mut self) {
        self.playlist.resume();
    }

    /// Toggle between normal and random playback order (`toggleShuffle`).
    pub fn toggle_shuffle(&mut self) {
        let next = match self.playback_order {
            VlcPlaylistPlaybackOrder::Random => VlcPlaylistPlaybackOrder::Normal,
            VlcPlaylistPlaybackOrder::Normal => VlcPlaylistPlaybackOrder::Random,
        };
        self.set_playback_order(next);
    }

    /// Cycle repeat mode: `None -> Current -> All -> None` (`cycleRepeatMode`).
    pub fn cycle_repeat_mode(&mut self) {
        let next = match self.playback_repeat {
            VlcPlaylistPlaybackRepeat::None => VlcPlaylistPlaybackRepeat::Current,
            VlcPlaylistPlaybackRepeat::Current => VlcPlaylistPlaybackRepeat::All,
            VlcPlaylistPlaybackRepeat::All => VlcPlaylistPlaybackRepeat::None,
        };
        self.set_playback_repeat(next);
    }

    /// Set playback order (`setPlaybackOrder:`).
    pub fn set_playback_order(&mut self, playback_order: VlcPlaylistPlaybackOrder) {
        self.play_queue_playback_order_updated(playback_order);
        self.playlist.set_playback_order(playback_order);
        self.flush_playlist_events();
    }

    /// Set playback repeat mode (`setPlaybackRepeat:`).
    pub fn set_playback_repeat(&mut self, playback_repeat: VlcPlaylistPlaybackRepeat) {
        self.play_queue_playback_repeat_updated(playback_repeat);
        self.playlist.set_playback_repeat(playback_repeat);
        self.flush_playlist_events();
    }

    /// Set library play queue mode and persist to defaults (`setLibraryPlayQueueMode:`).
    pub fn set_library_play_queue_mode(&mut self, library_play_queue_mode: bool) {
        self.library_play_queue_mode = library_play_queue_mode;
        self.environment.library_play_queue_mode = library_play_queue_mode;
    }

    /// Set stopped action (`setActionAfterStop:`).
    pub fn set_action_after_stop(&mut self, action_after_stop: VlcPlaylistMediaStoppedAction) {
        self.stop_action_changed(action_after_stop);
        self.playlist.set_media_stopped_action(action_after_stop);
        self.flush_playlist_events();
    }

    /// Return the currently playing input item (`currentlyPlayingInputItem`).
    pub fn currently_playing_input_item(&self) -> Option<VlcInputItem> {
        self.playlist.current_media()
    }

    /// Record last-opened timestamp for local file URLs (`updateLastOpenedDate:`).
    pub fn update_last_opened_date(&mut self, url: &str) {
        if let Some(path) = extract_file_url_path(url) {
            let secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            self.environment
                .last_opened_timestamps
                .insert(path.to_string(), secs);
        }
    }

    /// Construct a `VlcInputItem` from `VlcOpenInputMetadata` (`createInputItemBasedOnMetadata:`).
    pub fn create_input_item_based_on_metadata(
        &mut self,
        item_metadata: &VlcOpenInputMetadata,
    ) -> Option<VlcInputItem> {
        let mut uri = item_metadata.mrl_string.clone();
        if uri.is_empty() {
            return None;
        }
        let is_file_url = uri.starts_with("file://");
        let file_path = extract_file_url_path(&uri).map(str::to_string);

        let mut item = if let (true, Some(path)) = (is_file_url, file_path.as_deref()) {
            if let Some(vol) = self.environment.local_volumes.get(path) {
                if vol.is_directory && vol.is_removable && !vol.is_writable {
                    uri = match vol.volume_type {
                        VlcVolumeType::Dvd => format!("dvdnav://{}", vol.bsd_node),
                        VlcVolumeType::AudioDvd => format!("dvda://{}", vol.bsd_node),
                        VlcVolumeType::VideoTsFolder => format!("dvdnav://{path}"),
                        VlcVolumeType::AudioCd => format!("cdda://{}", vol.bsd_node),
                        VlcVolumeType::Vcd => format!("vcd://{}#0:0", vol.bsd_node),
                        VlcVolumeType::Svcd => format!("vcd://{}@0:0", vol.bsd_node),
                        VlcVolumeType::Bd | VlcVolumeType::BdmvFolder => format!("bluray://{path}"),
                        VlcVolumeType::Unknown => uri,
                    };
                    VlcInputItem::new(uri.clone(), Some(vol.display_name.clone()))
                } else {
                    VlcInputItem::new(uri.clone(), item_metadata.item_name.clone())
                }
            } else {
                VlcInputItem::new(uri.clone(), item_metadata.item_name.clone())
            }
        } else {
            VlcInputItem::new(uri.clone(), item_metadata.item_name.clone())
        };

        for opt in &item_metadata.playback_options {
            item.add_option(opt.clone(), VLC_INPUT_OPTION_TRUSTED);
        }

        // Recent documents menu
        if self.environment.macosx_recentitems && is_file_url {
            self.environment
                .recent_documents
                .push(item_metadata.mrl_string.clone());
            self.update_last_opened_date(&item_metadata.mrl_string);
        }

        // Recent streams menu (non-file URLs)
        if !is_file_url && self.environment.media_library_available {
            if let Some(existing) = self
                .environment
                .media_library_streams
                .iter_mut()
                .find(|s| s.mrl == uri)
            {
                existing.played = true;
            } else {
                let id = self.next_ml_stream_id;
                self.next_ml_stream_id += 1;
                self.environment
                    .media_library_streams
                    .push(VlcMediaLibraryStream {
                        id,
                        mrl: uri,
                        played: true,
                    });
            }
        }

        Some(item)
    }

    /// Return the supported playlist export module descriptions (`availablePlaylistExportModules`).
    pub fn available_playlist_export_modules(&self) -> Vec<VlcPlaylistExportModuleDescription> {
        vec![
            VlcPlaylistExportModuleDescription {
                human_readable_name: "XSPF playlist".to_string(),
                file_extension: "xspf".to_string(),
                module_name: "export-xspf".to_string(),
            },
            VlcPlaylistExportModuleDescription {
                human_readable_name: "M3U playlist".to_string(),
                file_extension: "m3u".to_string(),
                module_name: "export-m3u".to_string(),
            },
            VlcPlaylistExportModuleDescription {
                human_readable_name: "M3U8 playlist".to_string(),
                file_extension: "m3u8".to_string(),
                module_name: "export-m3u8".to_string(),
            },
            VlcPlaylistExportModuleDescription {
                human_readable_name: "HTML playlist".to_string(),
                file_extension: "html".to_string(),
                module_name: "export-html".to_string(),
            },
        ]
    }

    /// Export the playlist using the selected export module (`exportPlaylistToPath:exportModule:`).
    pub fn export_playlist_to_path(
        &self,
        path: &str,
        export_module: &VlcPlaylistExportModuleDescription,
    ) -> VlcResult<String> {
        self.playlist.export(path, &export_module.module_name)
    }
}

fn extract_file_url_path(url: &str) -> Option<&str> {
    url.strip_prefix("file://")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shuffle_and_repeat_cycle_match_upstream_state_machine() {
        let playlist = VlcPlaylist::new();
        let mut controller =
            VlcPlayQueueController::init_with_playlist(playlist, VlcPlayQueueEnvironment::default());

        assert_eq!(controller.playback_order(), VlcPlaylistPlaybackOrder::Normal);
        controller.toggle_shuffle();
        assert_eq!(controller.playback_order(), VlcPlaylistPlaybackOrder::Random);
        controller.toggle_shuffle();
        assert_eq!(controller.playback_order(), VlcPlaylistPlaybackOrder::Normal);

        assert_eq!(controller.playback_repeat(), VlcPlaylistPlaybackRepeat::None);
        controller.cycle_repeat_mode();
        assert_eq!(
            controller.playback_repeat(),
            VlcPlaylistPlaybackRepeat::Current
        );
        controller.cycle_repeat_mode();
        assert_eq!(controller.playback_repeat(), VlcPlaylistPlaybackRepeat::All);
        controller.cycle_repeat_mode();
        assert_eq!(controller.playback_repeat(), VlcPlaylistPlaybackRepeat::None);
    }

    #[test]
    fn add_sort_move_remove_and_playback_navigation() {
        let playlist = VlcPlaylist::new();
        let mut env = VlcPlayQueueEnvironment::default();
        env.macosx_autoplay = false;
        let mut controller = VlcPlayQueueController::init_with_playlist(playlist, env);

        let mut a = VlcOpenInputMetadata::with_path("/tmp/zeta.mp4");
        a.item_name = Some("Zeta".to_string());
        let mut b = VlcOpenInputMetadata::with_path("/tmp/alpha.mp4");
        b.item_name = Some("Alpha".to_string());
        b.playback_options.push(":no-video".to_string());

        controller.add_play_queue_items(&[a, b]);
        assert_eq!(controller.play_queue_model.number_of_play_queue_items(), 2);
        assert!(controller.unsorted);

        controller
            .sort_by_key_and_order(VlcPlaylistSortKey::Title, VlcPlaylistSortOrder::Ascending)
            .unwrap();
        assert!(!controller.unsorted);
        assert_eq!(
            controller
                .play_queue_model
                .play_queue_item_at_index(0)
                .unwrap()
                .input_item
                .display_title(),
            "Alpha"
        );

        controller.play_item_at_index(0).unwrap();
        assert_eq!(controller.current_play_queue_index, Some(0));
        assert!(controller.has_next_play_queue_item);
        assert!(!controller.has_previous_play_queue_item);

        controller.play_next_item().unwrap();
        assert_eq!(controller.current_play_queue_index, Some(1));
        assert!(controller.has_previous_play_queue_item);
        assert!(!controller.has_next_play_queue_item);

        let err = controller.play_item_at_index(99);
        assert!(err.is_err());

        let mut remove_set = BTreeSet::new();
        remove_set.insert(0);
        controller.remove_items_at_indexes(&remove_set);
        assert_eq!(controller.play_queue_model.number_of_play_queue_items(), 1);
    }

    #[test]
    fn optical_media_mrl_rewriting_and_stream_ml_tracking() {
        let playlist = VlcPlaylist::new();
        let mut env = VlcPlayQueueEnvironment::default();
        env.local_volumes.insert(
            "/Volumes/MY_DVD".to_string(),
            VlcLocalVolumeInfo {
                is_directory: true,
                is_removable: true,
                is_writable: false,
                volume_type: VlcVolumeType::Dvd,
                bsd_node: "/dev/rdisk4".to_string(),
                display_name: "MY_DVD".to_string(),
            },
        );
        let mut controller = VlcPlayQueueController::init_with_playlist(playlist, env);

        let dvd_meta = VlcOpenInputMetadata::new("file:///Volumes/MY_DVD");
        let dvd_item = controller
            .create_input_item_based_on_metadata(&dvd_meta)
            .unwrap();
        assert_eq!(dvd_item.uri, "dvdnav:///dev/rdisk4");
        assert_eq!(dvd_item.name.as_deref(), Some("MY_DVD"));
        assert!(controller
            .environment
            .last_opened_timestamps
            .contains_key("/Volumes/MY_DVD"));

        let stream_meta = VlcOpenInputMetadata::new("https://example.org/live.m3u8");
        let _ = controller
            .create_input_item_based_on_metadata(&stream_meta)
            .unwrap();
        assert_eq!(controller.environment.media_library_streams.len(), 1);
        assert!(controller.environment.media_library_streams[0].played);
    }

    #[test]
    fn export_modules_and_m3u_xspf_formatting() {
        let playlist = VlcPlaylist::new();
        let mut controller =
            VlcPlayQueueController::init_with_playlist(playlist, VlcPlayQueueEnvironment::default());
        let mut item = VlcInputItem::new("https://example.org/video.mkv", Some("Sample & Test".into()));
        item.duration = vlc_tick_from_sec(42);
        controller
            .add_input_item_at_position(item, VLC_PLAY_QUEUE_APPEND_INDEX, false)
            .unwrap();

        let modules = controller.available_playlist_export_modules();
        assert_eq!(modules.len(), 4);

        let m3u = controller
            .export_playlist_to_path("/tmp/out.m3u", &modules[1])
            .unwrap();
        assert!(m3u.contains("#EXTM3U"));
        assert!(m3u.contains("#EXTINF:42,Sample & Test"));

        let xspf = controller
            .export_playlist_to_path("/tmp/out.xspf", &modules[0])
            .unwrap();
        assert!(xspf.contains("<title>Sample &amp; Test</title>"));
    }
}
