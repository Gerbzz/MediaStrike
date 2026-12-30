//! Pure-Rust port of `modules/gui/macosx/playqueue/VLCPlayQueueController.h`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/gui/macosx/playqueue/VLCPlayQueueController.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later (with core playlist definitions from `include/vlc_playlist.h`, LGPL-2.1-or-later)

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Notification constants (VLCPlayQueueController.h lines 35-41)
// ---------------------------------------------------------------------------

/// Posted when the playlist playback order changes (`VLCPlaybackOrderChanged`).
pub const VLC_PLAYBACK_ORDER_CHANGED: &str = "VLCPlaybackOrderChanged";
/// Posted when the playlist repeat mode changes (`VLCPlaybackRepeatChanged`).
pub const VLC_PLAYBACK_REPEAT_CHANGED: &str = "VLCPlaybackRepeatChanged";
/// Posted when availability of a previous item changes (`VLCPlaybackHasPreviousChanged`).
pub const VLC_PLAYBACK_HAS_PREVIOUS_CHANGED: &str = "VLCPlaybackHasPreviousChanged";
/// Posted when availability of a next item changes (`VLCPlaybackHasNextChanged`).
pub const VLC_PLAYBACK_HAS_NEXT_CHANGED: &str = "VLCPlaybackHasNextChanged";
/// Posted when the current play queue item index changes (`VLCPlayQueueCurrentItemIndexChanged`).
pub const VLC_PLAY_QUEUE_CURRENT_ITEM_INDEX_CHANGED: &str = "VLCPlayQueueCurrentItemIndexChanged";
/// Posted when items are added to the play queue (`VLCPlayQueueItemsAdded`).
pub const VLC_PLAY_QUEUE_ITEMS_ADDED: &str = "VLCPlayQueueItemsAdded";
/// Posted when items are removed from the play queue (`VLCPlayQueueItemsRemoved`).
pub const VLC_PLAY_QUEUE_ITEMS_REMOVED: &str = "VLCPlayQueueItemsRemoved";
/// Defaults key for library play-queue mode (`VLCLibraryPlayQueueMode`).
pub const VLC_LIBRARY_PLAY_QUEUE_MODE_DEFAULTS_KEY: &str = "VLCLibraryPlayQueueMode";

/// Typed representation of notifications emitted by [`VlcPlayQueueController`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayQueueNotification {
    PlaybackOrderChanged,
    PlaybackRepeatChanged,
    PlaybackHasPreviousChanged,
    PlaybackHasNextChanged,
    CurrentItemIndexChanged,
    ItemsAdded,
    ItemsRemoved,
}

impl VlcPlayQueueNotification {
    /// Returns the exact Objective-C `NSString * const` notification name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PlaybackOrderChanged => VLC_PLAYBACK_ORDER_CHANGED,
            Self::PlaybackRepeatChanged => VLC_PLAYBACK_REPEAT_CHANGED,
            Self::PlaybackHasPreviousChanged => VLC_PLAYBACK_HAS_PREVIOUS_CHANGED,
            Self::PlaybackHasNextChanged => VLC_PLAYBACK_HAS_NEXT_CHANGED,
            Self::CurrentItemIndexChanged => VLC_PLAY_QUEUE_CURRENT_ITEM_INDEX_CHANGED,
            Self::ItemsAdded => VLC_PLAY_QUEUE_ITEMS_ADDED,
            Self::ItemsRemoved => VLC_PLAY_QUEUE_ITEMS_REMOVED,
        }
    }
}

impl fmt::Display for VlcPlayQueueNotification {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

// ---------------------------------------------------------------------------
// Core playlist enums referenced in VLCPlayQueueController.h (<vlc_playlist.h>)
// ---------------------------------------------------------------------------

/// Repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

impl VlcPlaylistPlaybackRepeat {
    /// Cycles `None -> Current -> All -> None` matching `-[VLCPlayQueueController cycleRepeatMode]`.
    pub const fn cycle(self) -> Self {
        match self {
            Self::None => Self::Current,
            Self::Current => Self::All,
            Self::All => Self::None,
        }
    }
}

/// Playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

impl VlcPlaylistPlaybackOrder {
    /// Toggles `Normal <-> Random` matching `-[VLCPlayQueueController toggleShuffle]`.
    pub const fn toggle(self) -> Self {
        match self {
            Self::Normal => Self::Random,
            Self::Random => Self::Normal,
        }
    }
}

/// Action to perform after playback of the current media stops (`enum vlc_playlist_media_stopped_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistMediaStoppedAction {
    /// Continue with the next item, or stop if none.
    #[default]
    Continue,
    /// Stop even if there is a next item.
    Stop,
    /// Quit VLC after stopping.
    Exit,
}

/// Sort key (`enum vlc_playlist_sort_key`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlaylistSortKey {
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

/// Sort order (`enum vlc_playlist_sort_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistSortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Sort criterion (`struct vlc_playlist_sort_criterion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcPlaylistSortCriterion {
    pub key: VlcPlaylistSortKey,
    pub order: VlcPlaylistSortOrder,
}

// ---------------------------------------------------------------------------
// Referenced interface / model types
// ---------------------------------------------------------------------------

/// Input metadata passed to `addPlayQueueItems` (`VLCOpenInputMetadata`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcOpenInputMetadata {
    pub mrl: String,
    pub item_name: Option<String>,
    pub playback_options: Vec<String>,
}

impl VlcOpenInputMetadata {
    pub fn new(mrl: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            item_name: None,
            playback_options: Vec::new(),
        }
    }

    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.item_name = Some(name.into());
        self
    }

    pub fn with_options(mut self, options: Vec<String>) -> Self {
        self.playback_options = options;
        self
    }
}

/// Input media item (`VLCInputItem` / `input_item_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputItem {
    pub uri: String,
    pub name: Option<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub options: Vec<String>,
    pub file_size: u64,
    pub file_modified: i64,
}

impl VlcInputItem {
    pub fn new(uri: impl Into<String>, name: Option<String>) -> Self {
        Self {
            uri: uri.into(),
            name,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            options: Vec::new(),
            file_size: 0,
            file_modified: 0,
        }
    }

    pub fn display_title(&self) -> &str {
        self.meta
            .get("title")
            .or(self.name.as_deref())
            .unwrap_or(&self.uri)
    }
}

/// Cached play-queue item (`VLCPlayQueueItem` wrapping `vlc_playlist_item_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayQueueItem {
    pub unique_id: i64,
    pub input_item: VlcInputItem,
}

/// Playlist model caching the contents of the controlled playlist (`VLCPlayQueueModel`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcPlayQueueModel {
    items: Vec<VlcPlayQueueItem>,
}

impl VlcPlayQueueModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn items(&self) -> &[VlcPlayQueueItem] {
        &self.items
    }

    pub fn get(&self, index: usize) -> Option<&VlcPlayQueueItem> {
        self.items.get(index)
    }

    pub fn index_of_id(&self, unique_id: i64) -> Option<usize> {
        self.items.iter().position(|item| item.unique_id == unique_id)
    }
}

/// Playback state tracked by [`VlcPlayerController`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerPlaybackState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// Player controller associated with the playlist (`VLCPlayerController`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcPlayerController {
    pub state: VlcPlayerPlaybackState,
    pub current_media: Option<VlcInputItem>,
}

/// Data source observer used to display the playlist (`VLCPlayQueueDataSource`).
pub trait VlcPlayQueueDataSource {
    fn selected_row(&self) -> Option<usize>;
    fn play_queue_updated(&mut self);
    fn play_queue_items_inserted_at_index(&mut self, index: usize, count: usize);
    fn play_queue_items_updated_at_index(&mut self, index: usize, count: usize);
    fn scroll_to_current_play_queue_item(&mut self);
}

/// Export module descriptor (`VLCPlaylistExportModuleDescription`, lines 245-251).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlaylistExportModuleDescription {
    pub human_readable_name: String,
    pub file_extension: String,
    pub module_name: String,
}

impl VlcPlaylistExportModuleDescription {
    pub fn new(
        human_readable_name: impl Into<String>,
        file_extension: impl Into<String>,
        module_name: impl Into<String>,
    ) -> Self {
        Self {
            human_readable_name: human_readable_name.into(),
            file_extension: file_extension.into(),
            module_name: module_name.into(),
        }
    }
}

/// Returns the built-in list of playlist export modules.
pub fn default_playlist_export_modules() -> Vec<VlcPlaylistExportModuleDescription> {
    vec![
        VlcPlaylistExportModuleDescription::new("XSPF playlist", "xspf", "export-xspf"),
        VlcPlaylistExportModuleDescription::new("M3U playlist", "m3u", "export-m3u"),
        VlcPlaylistExportModuleDescription::new("M3U8 playlist", "m3u8", "export-m3u8"),
        VlcPlaylistExportModuleDescription::new("HTML playlist", "html", "export-html"),
    ]
}

// ---------------------------------------------------------------------------
// VLCPlayQueueController (lines 43-243)
// ---------------------------------------------------------------------------

/// Controller bridging the core VLC playlist with the macOS play-queue model,
/// player state, and UI notifications.
#[derive(Debug, Clone)]
pub struct VlcPlayQueueController {
    play_queue_model: VlcPlayQueueModel,
    player_controller: VlcPlayerController,
    current_play_queue_index: Option<usize>,
    has_previous_play_queue_item: bool,
    has_next_play_queue_item: bool,
    playback_repeat: VlcPlaylistPlaybackRepeat,
    playback_order: VlcPlaylistPlaybackOrder,
    library_play_queue_mode: bool,
    action_after_stop: VlcPlaylistMediaStoppedAction,
    unsorted: bool,
    last_sort_key: Option<VlcPlaylistSortKey>,
    last_sort_order: Option<VlcPlaylistSortOrder>,
    next_unique_id: i64,
    rng_state: u64,
    notifications: Vec<VlcPlayQueueNotification>,
}

impl Default for VlcPlayQueueController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPlayQueueController {
    /// Initializes an empty `VlcPlayQueueController` (`initWithPlaylist:`).
    pub fn new() -> Self {
        Self {
            play_queue_model: VlcPlayQueueModel::new(),
            player_controller: VlcPlayerController::default(),
            current_play_queue_index: None,
            has_previous_play_queue_item: false,
            has_next_play_queue_item: false,
            playback_repeat: VlcPlaylistPlaybackRepeat::None,
            playback_order: VlcPlaylistPlaybackOrder::Normal,
            library_play_queue_mode: false,
            action_after_stop: VlcPlaylistMediaStoppedAction::Continue,
            unsorted: true,
            last_sort_key: None,
            last_sort_order: None,
            next_unique_id: 1,
            rng_state: 0x9E37_79B9_7F4A_7C15,
            notifications: Vec::new(),
        }
    }

    /// Playlist model caching the contents of the controlled playlist (`playQueueModel`).
    pub fn play_queue_model(&self) -> &VlcPlayQueueModel {
        &self.play_queue_model
    }

    /// Player controller associated with the playlist (`playerController`).
    pub fn player_controller(&self) -> &VlcPlayerController {
        &self.player_controller
    }

    /// Index of the current playlist item, or `None` if none (`currentPlayQueueIndex`).
    ///
    /// Note: a valid current index does not imply playback is currently active.
    pub fn current_play_queue_index(&self) -> Option<usize> {
        self.current_play_queue_index
    }

    /// Signed index matching the header contract (`-1` if none).
    pub fn current_play_queue_index_signed(&self) -> isize {
        match self.current_play_queue_index {
            Some(idx) => idx as isize,
            None => -1,
        }
    }

    /// Input item of the currently playing item, if any (`currentlyPlayingInputItem`).
    pub fn currently_playing_input_item(&self) -> Option<&VlcInputItem> {
        self.player_controller.current_media.as_ref()
    }

    /// Whether there is a previous item in the list (`hasPreviousPlayQueueItem`).
    pub fn has_previous_play_queue_item(&self) -> bool {
        self.has_previous_play_queue_item
    }

    /// Whether there is a next item in the list (`hasNextPlayQueueItem`).
    pub fn has_next_play_queue_item(&self) -> bool {
        self.has_next_play_queue_item
    }

    /// Current playback repeat mode (`playbackRepeat`).
    pub fn playback_repeat(&self) -> VlcPlaylistPlaybackRepeat {
        self.playback_repeat
    }

    /// Sets the playback repeat mode (`setPlaybackRepeat:`).
    pub fn set_playback_repeat(&mut self, repeat: VlcPlaylistPlaybackRepeat) {
        if self.playback_repeat != repeat {
            self.playback_repeat = repeat;
            self.notifications
                .push(VlcPlayQueueNotification::PlaybackRepeatChanged);
            self.recompute_nav_flags();
        }
    }

    /// Current playback order (`playbackOrder`).
    pub fn playback_order(&self) -> VlcPlaylistPlaybackOrder {
        self.playback_order
    }

    /// Sets the playback order (`setPlaybackOrder:`).
    pub fn set_playback_order(&mut self, order: VlcPlaylistPlaybackOrder) {
        if self.playback_order != order {
            self.playback_order = order;
            self.notifications
                .push(VlcPlayQueueNotification::PlaybackOrderChanged);
            self.recompute_nav_flags();
        }
    }

    /// Toggles shuffle mode between Normal and Random (`toggleShuffle`).
    pub fn toggle_shuffle(&mut self) {
        let next = self.playback_order.toggle();
        self.set_playback_order(next);
    }

    /// Cycles repeat mode `None -> Current -> All -> None` (`cycleRepeatMode`).
    pub fn cycle_repeat_mode(&mut self) {
        let next = self.playback_repeat.cycle();
        self.set_playback_repeat(next);
    }

    /// Library play-queue mode flag (`libraryPlayQueueMode`).
    pub fn library_play_queue_mode(&self) -> bool {
        self.library_play_queue_mode
    }

    /// Sets the library play-queue mode flag (`setLibraryPlayQueueMode:`).
    pub fn set_library_play_queue_mode(&mut self, enabled: bool) {
        self.library_play_queue_mode = enabled;
    }

    /// Action to perform after playback of the current media stops (`actionAfterStop`).
    pub fn action_after_stop(&self) -> VlcPlaylistMediaStoppedAction {
        self.action_after_stop
    }

    /// Sets the action to perform after playback stops (`setActionAfterStop:`).
    pub fn set_action_after_stop(&mut self, action: VlcPlaylistMediaStoppedAction) {
        self.action_after_stop = action;
    }

    /// Whether the playlist has not yet been explicitly sorted (`unsorted`).
    pub fn unsorted(&self) -> bool {
        self.unsorted
    }

    /// The last sort key used (`lastSortKey`).
    pub fn last_sort_key(&self) -> Option<VlcPlaylistSortKey> {
        self.last_sort_key
    }

    /// The last sort order used (`lastSortOrder`).
    pub fn last_sort_order(&self) -> Option<VlcPlaylistSortOrder> {
        self.last_sort_order
    }

    /// Returns the notifications emitted since the last [`Self::drain_notifications`] call.
    pub fn pending_notifications(&self) -> &[VlcPlayQueueNotification] {
        &self.notifications
    }

    /// Drains and returns all queued notifications in order.
    pub fn drain_notifications(&mut self) -> Vec<VlcPlayQueueNotification> {
        std::mem::take(&mut self.notifications)
    }

    /// Simplified version to add new items to the end of the current playlist (`addPlayQueueItems:`).
    pub fn add_play_queue_items(
        &mut self,
        items: &[VlcOpenInputMetadata],
        autoplay: bool,
    ) -> VlcResult<()> {
        self.add_play_queue_items_at_position(items, None, autoplay)
    }

    /// Adds new items to the playlist at `insertion_index` (`None` appends at end)
    /// (`addPlayQueueItems:atPosition:startPlayback:`).
    pub fn add_play_queue_items_at_position(
        &mut self,
        item_array: &[VlcOpenInputMetadata],
        mut insertion_index: Option<usize>,
        start_playback: bool,
    ) -> VlcResult<()> {
        for (i, meta) in item_array.iter().enumerate() {
            if meta.mrl.trim().is_empty() {
                return Err(VlcError::InvalidArg(
                    "open input metadata requires a non-empty MRL".to_string(),
                ));
            }
            let mut input = VlcInputItem::new(meta.mrl.clone(), meta.item_name.clone());
            input.options = meta.playback_options.clone();
            let should_start = i == 0 && start_playback;
            self.add_input_item(input, insertion_index, should_start)?;
            if let Some(ref mut idx) = insertion_index {
                *idx += 1;
            }
        }
        Ok(())
    }

    /// Adds a single `VlcInputItem` at `insertion_index` (`None` appends at end)
    /// (`addInputItem:atPosition:startPlayback:`), returning its assigned unique ID.
    pub fn add_input_item(
        &mut self,
        input_item: VlcInputItem,
        insertion_index: Option<usize>,
        start_playback: bool,
    ) -> VlcResult<i64> {
        let len = self.play_queue_model.items.len();
        let actual_index = match insertion_index {
            None => len,
            Some(idx) if idx <= len => idx,
            Some(idx) => {
                return Err(VlcError::InvalidArg(format!(
                    "insertion index {idx} out of bounds (len {len})"
                )));
            }
        };

        let unique_id = self.allocate_unique_id();
        self.play_queue_model.items.insert(
            actual_index,
            VlcPlayQueueItem {
                unique_id,
                input_item,
            },
        );

        if let Some(cur) = self.current_play_queue_index {
            if actual_index <= cur {
                self.set_current_index(Some(cur + 1));
            }
        }

        self.notifications
            .push(VlcPlayQueueNotification::ItemsAdded);
        self.recompute_nav_flags();

        if start_playback {
            self.play_item_at_index(actual_index)?;
        }
        Ok(unique_id)
    }

    /// Moves the item with `unique_id` to `target` (`moveItemWithID:toPosition:`).
    pub fn move_item_with_id(&mut self, unique_id: i64, target: usize) -> VlcResult<()> {
        let len = self.play_queue_model.items.len();
        if target >= len {
            return Err(VlcError::InvalidArg(format!(
                "target position {target} out of bounds (len {len})"
            )));
        }
        let old_index = self
            .play_queue_model
            .index_of_id(unique_id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist item id {unique_id}")))?;

        if old_index == target {
            return Ok(());
        }

        let item = self.play_queue_model.items.remove(old_index);
        self.play_queue_model.items.insert(target, item);

        if let Some(cur) = self.current_play_queue_index {
            let new_cur = if cur == old_index {
                target
            } else if old_index < cur && cur <= target {
                cur - 1
            } else if target <= cur && cur < old_index {
                cur + 1
            } else {
                cur
            };
            self.set_current_index(Some(new_cur));
        }

        self.recompute_nav_flags();
        Ok(())
    }

    /// Removes all items at the given indexes (`removeItemsAtIndexes:`).
    /// Returns the number of removed items.
    pub fn remove_items_at_indexes(&mut self, indexes: &[usize]) -> VlcResult<usize> {
        if indexes.is_empty() {
            return Ok(0);
        }

        let len = self.play_queue_model.items.len();
        let mut sorted = BTreeSet::new();
        for &idx in indexes {
            if idx >= len {
                return Err(VlcError::InvalidArg(format!(
                    "remove index {idx} out of bounds (len {len})"
                )));
            }
            sorted.insert(idx);
        }

        let prev_cur = self.current_play_queue_index;
        let mut current_removed = false;
        let mut removed_below_cur = 0usize;

        for &idx in sorted.iter().rev() {
            self.play_queue_model.items.remove(idx);
            if let Some(cur) = prev_cur {
                if idx == cur {
                    current_removed = true;
                } else if idx < cur {
                    removed_below_cur += 1;
                }
            }
        }

        if current_removed {
            self.set_current_index(None);
            self.player_controller.current_media = None;
            self.player_controller.state = VlcPlayerPlaybackState::Stopped;
        } else if let Some(cur) = prev_cur {
            self.set_current_index(Some(cur - removed_below_cur));
        }

        self.notifications
            .push(VlcPlayQueueNotification::ItemsRemoved);
        self.recompute_nav_flags();
        Ok(sorted.len())
    }

    /// Clears the entire playlist (`clearPlayQueue`).
    pub fn clear_play_queue(&mut self) {
        if self.play_queue_model.items.is_empty() {
            self.set_current_index(None);
            self.player_controller.current_media = None;
            self.player_controller.state = VlcPlayerPlaybackState::Stopped;
            self.recompute_nav_flags();
            return;
        }
        self.play_queue_model.items.clear();
        self.set_current_index(None);
        self.player_controller.current_media = None;
        self.player_controller.state = VlcPlayerPlaybackState::Stopped;
        self.notifications
            .push(VlcPlayQueueNotification::ItemsRemoved);
        self.recompute_nav_flags();
    }

    /// Sorts the playlist by `sort_key` and `sort_order` (`sortByKey:andOrder:`).
    pub fn sort_by_key_and_order(
        &mut self,
        sort_key: VlcPlaylistSortKey,
        sort_order: VlcPlaylistSortOrder,
    ) -> VlcResult<()> {
        let current_id = self
            .current_play_queue_index
            .and_then(|idx| self.play_queue_model.items.get(idx))
            .map(|item| item.unique_id);

        self.play_queue_model
            .items
            .sort_by(|a, b| compare_items(a, b, sort_key, sort_order));

        if let Some(id) = current_id {
            let new_idx = self.play_queue_model.index_of_id(id);
            self.set_current_index(new_idx);
        }

        self.last_sort_key = Some(sort_key);
        self.last_sort_order = Some(sort_order);
        self.unsorted = false;
        self.recompute_nav_flags();
        Ok(())
    }

    /// Starts playback of the playlist (`startPlayQueue`), preferring `selected_row`
    /// or index `0` if no row is selected.
    pub fn start_play_queue(&mut self, selected_row: Option<usize>) -> VlcResult<()> {
        if self.play_queue_model.items.is_empty() {
            return Err(VlcError::Generic("play queue is empty".to_string()));
        }
        let target = selected_row.unwrap_or(0);
        self.play_item_at_index(target)
    }

    /// Plays the item at `index` (`playItemAtIndex:`).
    pub fn play_item_at_index(&mut self, index: usize) -> VlcResult<()> {
        let item = self.play_queue_model.items.get(index).ok_or_else(|| {
            VlcError::Generic(format!(
                "index {index} out of bounds (len {})",
                self.play_queue_model.items.len()
            ))
        })?;
        let media = item.input_item.clone();
        self.set_current_index(Some(index));
        self.player_controller.current_media = Some(media);
        self.player_controller.state = VlcPlayerPlaybackState::Playing;
        self.recompute_nav_flags();
        Ok(())
    }

    /// Plays the previous item in the list if any (`playPreviousItem`).
    pub fn play_previous_item(&mut self) -> VlcResult<usize> {
        let len = self.play_queue_model.items.len();
        if len == 0 {
            return Err(VlcError::Eof);
        }
        let target = match self.current_play_queue_index {
            None => return Err(VlcError::Eof),
            Some(0) => {
                if self.playback_repeat == VlcPlaylistPlaybackRepeat::All {
                    len - 1
                } else {
                    return Err(VlcError::Eof);
                }
            }
            Some(idx) => idx - 1,
        };
        self.play_item_at_index(target)?;
        Ok(target)
    }

    /// Plays the next item in the list if any (`playNextItem`).
    pub fn play_next_item(&mut self) -> VlcResult<usize> {
        let len = self.play_queue_model.items.len();
        if len == 0 {
            return Err(VlcError::Eof);
        }

        let target = if self.playback_order == VlcPlaylistPlaybackOrder::Random && len > 1 {
            self.pick_random_next_index(len)
        } else {
            match self.current_play_queue_index {
                None => 0,
                Some(idx) if idx + 1 < len => idx + 1,
                Some(_) => {
                    if self.playback_repeat == VlcPlaylistPlaybackRepeat::All {
                        0
                    } else {
                        return Err(VlcError::Eof);
                    }
                }
            }
        };

        self.play_item_at_index(target)?;
        Ok(target)
    }

    /// Stops playback of the playlist (`stopPlayback`).
    pub fn stop_playback(&mut self) {
        self.player_controller.state = VlcPlayerPlaybackState::Stopped;
        self.player_controller.current_media = None;
    }

    /// Pauses playback of the playlist (`pausePlayback`).
    pub fn pause_playback(&mut self) {
        if self.player_controller.state == VlcPlayerPlaybackState::Playing {
            self.player_controller.state = VlcPlayerPlaybackState::Paused;
        }
    }

    /// Resumes playback of the playlist if paused (`resumePlayback`).
    pub fn resume_playback(&mut self) {
        if self.player_controller.state == VlcPlayerPlaybackState::Paused {
            self.player_controller.state = VlcPlayerPlaybackState::Playing;
        }
    }

    /// Returns the list of available playlist export modules (`availablePlaylistExportModules`).
    pub fn available_playlist_export_modules(&self) -> Vec<VlcPlaylistExportModuleDescription> {
        default_playlist_export_modules()
    }

    /// Formats the playlist content using the specified export module.
    pub fn format_playlist_export(
        &self,
        export_module: &VlcPlaylistExportModuleDescription,
    ) -> VlcResult<String> {
        match export_module.module_name.as_str() {
            "export-m3u" | "export-m3u8" => {
                let mut out = String::from("#EXTM3U\n");
                for item in &self.play_queue_model.items {
                    let secs = if item.input_item.duration > VLC_TICK_INVALID {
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
                for item in &self.play_queue_model.items {
                    out.push_str(&format!(
                        "    <track><location>{}</location><title>{}</title></track>\n",
                        xml_escape(&item.input_item.uri),
                        xml_escape(item.input_item.display_title())
                    ));
                }
                out.push_str("  </trackList>\n</playlist>\n");
                Ok(out)
            }
            "export-html" => {
                let mut out = String::from("<!DOCTYPE html><html><body><ol>\n");
                for item in &self.play_queue_model.items {
                    out.push_str(&format!(
                        "  <li><a href=\"{}\">{}</a></li>\n",
                        xml_escape(&item.input_item.uri),
                        xml_escape(item.input_item.display_title())
                    ));
                }
                out.push_str("</ol></body></html>\n");
                Ok(out)
            }
            other => Err(VlcError::Unsupported(format!(
                "unknown playlist export module: {other}"
            ))),
        }
    }

    /// Exports the playlist to `path` using `export_module` (`exportPlaylistToPath:exportModule:`).
    pub fn export_playlist_to_path(
        &self,
        path: &str,
        export_module: &VlcPlaylistExportModuleDescription,
    ) -> VlcResult<()> {
        if path.trim().is_empty() {
            return Err(VlcError::InvalidArg("export path must not be empty".to_string()));
        }
        let body = self.format_playlist_export(export_module)?;
        std::fs::write(path, body).map_err(|e| VlcError::Io(e.to_string()))
    }

    // -----------------------------------------------------------------------
    // Internal helpers
    // -----------------------------------------------------------------------

    fn allocate_unique_id(&mut self) -> i64 {
        let id = self.next_unique_id;
        self.next_unique_id = self.next_unique_id.saturating_add(1);
        id
    }

    fn set_current_index(&mut self, index: Option<usize>) {
        if self.current_play_queue_index != index {
            self.current_play_queue_index = index;
            self.notifications
                .push(VlcPlayQueueNotification::CurrentItemIndexChanged);
        }
    }

    fn recompute_nav_flags(&mut self) {
        let len = self.play_queue_model.items.len();
        let (has_prev, has_next) = if len == 0 {
            (false, false)
        } else {
            match self.current_play_queue_index {
                None => (false, true),
                Some(idx) => {
                    let wrap = self.playback_repeat == VlcPlaylistPlaybackRepeat::All;
                    (idx > 0 || wrap, idx + 1 < len || wrap)
                }
            }
        };

        if self.has_previous_play_queue_item != has_prev {
            self.has_previous_play_queue_item = has_prev;
            self.notifications
                .push(VlcPlayQueueNotification::PlaybackHasPreviousChanged);
        }
        if self.has_next_play_queue_item != has_next {
            self.has_next_play_queue_item = has_next;
            self.notifications
                .push(VlcPlayQueueNotification::PlaybackHasNextChanged);
        }
    }

    fn pick_random_next_index(&mut self, len: usize) -> usize {
        // SplitMix64 step for deterministic non-repeating random index selection.
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;

        let mut candidate = (z as usize) % len;
        if Some(candidate) == self.current_play_queue_index {
            candidate = (candidate + 1) % len;
        }
        candidate
    }
}

fn compare_items(
    a: &VlcPlayQueueItem,
    b: &VlcPlayQueueItem,
    key: VlcPlaylistSortKey,
    order: VlcPlaylistSortOrder,
) -> Ordering {
    let ord = match key {
        VlcPlaylistSortKey::Title => a
            .input_item
            .display_title()
            .cmp(b.input_item.display_title()),
        VlcPlaylistSortKey::Duration => a.input_item.duration.cmp(&b.input_item.duration),
        VlcPlaylistSortKey::Artist => meta_cmp(&a.input_item, &b.input_item, "artist"),
        VlcPlaylistSortKey::Album => meta_cmp(&a.input_item, &b.input_item, "album"),
        VlcPlaylistSortKey::AlbumArtist => meta_cmp(&a.input_item, &b.input_item, "album_artist"),
        VlcPlaylistSortKey::Genre => meta_cmp(&a.input_item, &b.input_item, "genre"),
        VlcPlaylistSortKey::Date => meta_cmp(&a.input_item, &b.input_item, "date"),
        VlcPlaylistSortKey::TrackNumber => {
            meta_numeric_cmp(&a.input_item, &b.input_item, "track_number")
        }
        VlcPlaylistSortKey::DiscNumber => {
            meta_numeric_cmp(&a.input_item, &b.input_item, "disc_number")
        }
        VlcPlaylistSortKey::Url => a.input_item.uri.cmp(&b.input_item.uri),
        VlcPlaylistSortKey::Rating => meta_numeric_cmp(&a.input_item, &b.input_item, "rating"),
        VlcPlaylistSortKey::FileSize => a.input_item.file_size.cmp(&b.input_item.file_size),
        VlcPlaylistSortKey::FileModified => {
            a.input_item.file_modified.cmp(&b.input_item.file_modified)
        }
    };

    match order {
        VlcPlaylistSortOrder::Ascending => ord,
        VlcPlaylistSortOrder::Descending => ord.reverse(),
    }
}

fn meta_cmp(a: &VlcInputItem, b: &VlcInputItem, key: &str) -> Ordering {
    a.meta.get(key).unwrap_or("").cmp(b.meta.get(key).unwrap_or(""))
}

fn meta_numeric_cmp(a: &VlcInputItem, b: &VlcInputItem, key: &str) -> Ordering {
    let av = a.meta.get(key).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
    let bv = b.meta.get(key).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
    av.cmp(&bv)
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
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

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_constants_and_mode_cycles() {
        assert_eq!(VLC_PLAYBACK_ORDER_CHANGED, "VLCPlaybackOrderChanged");
        assert_eq!(VLC_PLAYBACK_REPEAT_CHANGED, "VLCPlaybackRepeatChanged");
        assert_eq!(
            VlcPlayQueueNotification::ItemsAdded.as_str(),
            VLC_PLAY_QUEUE_ITEMS_ADDED
        );

        let mut ctrl = VlcPlayQueueController::new();
        assert_eq!(ctrl.current_play_queue_index_signed(), -1);
        assert!(ctrl.unsorted());

        ctrl.toggle_shuffle();
        assert_eq!(ctrl.playback_order(), VlcPlaylistPlaybackOrder::Random);
        ctrl.toggle_shuffle();
        assert_eq!(ctrl.playback_order(), VlcPlaylistPlaybackOrder::Normal);

        ctrl.cycle_repeat_mode();
        assert_eq!(ctrl.playback_repeat(), VlcPlaylistPlaybackRepeat::Current);
        ctrl.cycle_repeat_mode();
        assert_eq!(ctrl.playback_repeat(), VlcPlaylistPlaybackRepeat::All);
        ctrl.cycle_repeat_mode();
        assert_eq!(ctrl.playback_repeat(), VlcPlaylistPlaybackRepeat::None);
    }

    #[test]
    fn add_move_remove_and_navigation_state_transitions() {
        let mut ctrl = VlcPlayQueueController::new();
        let meta = vec![
            VlcOpenInputMetadata::new("file:///a.mp4").with_name("Alpha"),
            VlcOpenInputMetadata::new("file:///b.mp4").with_name("Beta"),
            VlcOpenInputMetadata::new("file:///c.mp4").with_name("Gamma"),
        ];
        ctrl.add_play_queue_items(&meta, true).unwrap();
        assert_eq!(ctrl.play_queue_model().len(), 3);
        assert_eq!(ctrl.current_play_queue_index(), Some(0));
        assert!(!ctrl.has_previous_play_queue_item());
        assert!(ctrl.has_next_play_queue_item());

        assert_eq!(ctrl.play_next_item().unwrap(), 1);
        assert!(ctrl.has_previous_play_queue_item());
        assert!(ctrl.has_next_play_queue_item());

        let beta_id = ctrl.play_queue_model().get(1).unwrap().unique_id;
        ctrl.move_item_with_id(beta_id, 2).unwrap();
        assert_eq!(ctrl.current_play_queue_index(), Some(2));
        assert!(!ctrl.has_next_play_queue_item());

        ctrl.set_playback_repeat(VlcPlaylistPlaybackRepeat::All);
        assert!(ctrl.has_next_play_queue_item());
        assert_eq!(ctrl.play_next_item().unwrap(), 0);

        assert_eq!(ctrl.remove_items_at_indexes(&[0]).unwrap(), 1);
        assert_eq!(ctrl.current_play_queue_index(), None);
        assert_eq!(ctrl.player_controller().state, VlcPlayerPlaybackState::Stopped);
    }

    #[test]
    fn sort_preserves_current_item_and_export_formats() {
        let mut ctrl = VlcPlayQueueController::new();
        let mut item1 = VlcInputItem::new("file:///z.mkv", Some("Zulu".to_string()));
        item1.duration = vlc_tick_from_sec(30);
        let mut item2 = VlcInputItem::new("file:///a.mkv", Some("Alpha".to_string()));
        item2.duration = vlc_tick_from_sec(10);

        ctrl.add_input_item(item1, None, true).unwrap();
        ctrl.add_input_item(item2, None, false).unwrap();
        assert_eq!(ctrl.current_play_queue_index(), Some(0));

        ctrl.sort_by_key_and_order(VlcPlaylistSortKey::Title, VlcPlaylistSortOrder::Ascending)
            .unwrap();
        assert!(!ctrl.unsorted());
        assert_eq!(ctrl.last_sort_key(), Some(VlcPlaylistSortKey::Title));
        assert_eq!(ctrl.last_sort_order(), Some(VlcPlaylistSortOrder::Ascending));
        assert_eq!(ctrl.current_play_queue_index(), Some(1));

        let modules = ctrl.available_playlist_export_modules();
        assert_eq!(modules.len(), 4);
        let m3u = ctrl.format_playlist_export(&modules[1]).unwrap();
        assert!(m3u.starts_with("#EXTM3U\n"));
        assert!(m3u.contains("#EXTINF:10,Alpha\nfile:///a.mkv\n"));
        assert!(m3u.contains("#EXTINF:30,Zulu\nfile:///z.mkv\n"));
    }

    #[test]
    fn playback_controls_and_error_cases() {
        let mut ctrl = VlcPlayQueueController::new();
        assert!(ctrl.start_play_queue(None).is_err());
        assert!(ctrl
            .add_play_queue_items(&[VlcOpenInputMetadata::new("   ")], false)
            .is_err());

        ctrl.add_play_queue_items(&[VlcOpenInputMetadata::new("file:///one.mp3")], true)
            .unwrap();
        assert_eq!(ctrl.player_controller().state, VlcPlayerPlaybackState::Playing);
        ctrl.pause_playback();
        assert_eq!(ctrl.player_controller().state, VlcPlayerPlaybackState::Paused);
        ctrl.resume_playback();
        assert_eq!(ctrl.player_controller().state, VlcPlayerPlaybackState::Playing);
        ctrl.stop_playback();
        assert_eq!(ctrl.player_controller().state, VlcPlayerPlaybackState::Stopped);

        ctrl.clear_play_queue();
        assert!(ctrl.play_queue_model().is_empty());
        assert_eq!(ctrl.current_play_queue_index_signed(), -1);
    }
}
