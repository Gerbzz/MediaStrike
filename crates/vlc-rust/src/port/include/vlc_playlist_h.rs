//! Pure-Rust port of `videolan/vlc` `include/vlc_playlist.h`.
//!
//! Upstream source: `videolan/vlc` — `include/vlc_playlist.h`
//! Copyright (C) 2018 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).
//!
//! A VLC playlist manages an ordered list of [`VlcPlaylistItem`] entries (each
//! wrapping an [`InputItem`] media), playback order & repeat modes, a current
//! item cursor with `has_prev` / `has_next` tracking, sorting/shuffling,
//! thread-safe locking, desynchronized UI `request_*` conflict-resolution
//! helpers, ordered listener callbacks, player state transitions, and playlist
//! export (M3U/M3U8/XSPF).

use std::cmp::Ordering;
use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::prelude::*;

static NEXT_ITEM_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_LISTENER_ID: AtomicU64 = AtomicU64::new(1);

/// Playback repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcPlaylistPlaybackRepeat {
    #[default]
    None = 0,
    Current = 1,
    All = 2,
}

/// Playback order mode (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcPlaylistPlaybackOrder {
    #[default]
    Normal = 0,
    Random = 1,
}

/// Sort key for playlist items (`enum vlc_playlist_sort_key`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcPlaylistSortKey {
    Title = 0,
    Duration = 1,
    Artist = 2,
    Album = 3,
    AlbumArtist = 4,
    Genre = 5,
    Date = 6,
    TrackNumber = 7,
    DiscNumber = 8,
    Url = 9,
    Rating = 10,
    FileSize = 11,
    FileModified = 12,
}

/// Sort direction (`enum vlc_playlist_sort_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcPlaylistSortOrder {
    #[default]
    Ascending = 0,
    Descending = 1,
}

/// Single sort criterion (`struct vlc_playlist_sort_criterion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcPlaylistSortCriterion {
    pub key: VlcPlaylistSortKey,
    pub order: VlcPlaylistSortOrder,
}

impl VlcPlaylistSortCriterion {
    pub const fn new(key: VlcPlaylistSortKey, order: VlcPlaylistSortOrder) -> Self {
        Self { key, order }
    }
}

/// Preparsing depth (`enum vlc_playlist_preparsing`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcPlaylistPreparsing {
    /// Don't parse anything.
    Disabled = 0,
    /// Auto parse items but don't auto-parse sub items.
    #[default]
    Enabled = 1,
    /// Auto parse sub items of items (1 level depth).
    Collapse = 2,
    /// Auto parse all sub items recursively.
    Recursive = 3,
}

/// Action taken when a media finishes / stops (`enum vlc_playlist_media_stopped_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcPlaylistMediaStoppedAction {
    /// Continue (or stop if there is no next media), default behavior.
    #[default]
    Continue = 0,
    /// Stop, even if there is a next media to play.
    Stop = 1,
    /// Exit VLC.
    Exit = 2,
}

/// Playback state of the playlist's owned player.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// Self-contained representation of a VLC media (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub file_size: Option<u64>,
    pub file_modified: Option<i64>,
}

impl InputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration,
            meta: VlcMeta::new(),
            file_size: None,
            file_modified: None,
        }
    }

    /// Returns the display title (falling back from metadata `"title"` to `name`, then `uri`).
    pub fn title(&self) -> &str {
        self.meta
            .get("title")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if !self.name.is_empty() {
                    &self.name
                } else {
                    &self.uri
                }
            })
    }
}

/// Playlist entry wrapping an [`InputItem`] with a unique instance ID (`vlc_playlist_item_t`).
///
/// Use `Arc<VlcPlaylistItem>` (`clone()` / [`VlcPlaylistItem::hold`]) for
/// reference-counted ownership matching `vlc_playlist_item_Hold` /
/// `vlc_playlist_item_Release`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlaylistItem {
    id: u64,
    media: InputItem,
}

impl VlcPlaylistItem {
    /// Creates a new playlist item with a globally unique monotonically increasing ID.
    pub fn new(media: InputItem) -> Arc<Self> {
        let id = NEXT_ITEM_ID.fetch_add(1, AtomicOrdering::Relaxed);
        Arc::new(Self { id, media })
    }

    /// Increments the reference count (`vlc_playlist_item_Hold`).
    pub fn hold(self: &Arc<Self>) -> Arc<Self> {
        Arc::clone(self)
    }

    /// Returns the associated media (`vlc_playlist_item_GetMedia`).
    pub fn media(&self) -> &InputItem {
        &self.media
    }

    /// Returns a mutable reference to the associated media for metadata updates.
    pub fn media_mut(&mut self) -> &mut InputItem {
        &mut self.media
    }

    /// Returns the unique instance identifier (`vlc_playlist_item_GetId`).
    pub fn id(&self) -> u64 {
        self.id
    }
}

/// Opaque listener identifier returned by [`VlcPlaylistGuard::add_listener`]
/// (`vlc_playlist_listener_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcPlaylistListenerId(u64);

impl VlcPlaylistListenerId {
    pub fn as_u64(self) -> u64 {
        self.0
    }
}

/// Playlist event listener callbacks (`struct vlc_playlist_callbacks`).
///
/// All callbacks are invoked with the playlist lock held in exact event order.
/// Default implementations are no-ops so callers only override needed events.
pub trait VlcPlaylistCallbacks: Send {
    /// Called when the whole content has changed (clear, shuffle, sort, or initial state).
    fn on_items_reset(&mut self, _items: &[Arc<VlcPlaylistItem>]) {}

    /// Called when items have been inserted at `index`.
    fn on_items_added(&mut self, _index: usize, _items: &[Arc<VlcPlaylistItem>]) {}

    /// Called when `count` items starting at `index` moved to `target`.
    fn on_items_moved(&mut self, _index: usize, _count: usize, _target: usize) {}

    /// Called when `count` items starting at `index` were removed.
    fn on_items_removed(&mut self, _index: usize, _count: usize) {}

    /// Called when `count` items starting at `index` were updated (e.g. preparsing).
    fn on_items_updated(&mut self, _index: usize, _items: &[Arc<VlcPlaylistItem>]) {}

    /// Called when playback repeat mode changed.
    fn on_playback_repeat_changed(&mut self, _repeat: VlcPlaylistPlaybackRepeat) {}

    /// Called when playback order mode changed.
    fn on_playback_order_changed(&mut self, _order: VlcPlaylistPlaybackOrder) {}

    /// Called when the current item index changed (`None` corresponds to `-1`).
    fn on_current_index_changed(&mut self, _index: Option<usize>) {}

    /// Called when `has_prev` changed.
    fn on_has_prev_changed(&mut self, _has_prev: bool) {}

    /// Called when `has_next` changed.
    fn on_has_next_changed(&mut self, _has_next: bool) {}

    /// Called when the media-stopped action changed.
    fn on_media_stopped_action_changed(&mut self, _new_action: VlcPlaylistMediaStoppedAction) {}
}

struct ListenerEntry {
    id: VlcPlaylistListenerId,
    callbacks: Box<dyn VlcPlaylistCallbacks>,
}

/// Configuration used when constructing a playlist via [`VlcPlaylist::new`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlaylistConfig {
    pub preparsing: VlcPlaylistPreparsing,
    pub preparse_max_threads: u32,
    pub preparse_timeout: VlcTick,
}

impl Default for VlcPlaylistConfig {
    fn default() -> Self {
        Self {
            preparsing: VlcPlaylistPreparsing::Enabled,
            preparse_max_threads: 1,
            preparse_timeout: VLC_TICK_INVALID,
        }
    }
}

/// Deterministic xorshift64 PRNG for in-place shuffling and random order selection.
#[derive(Debug, Clone)]
struct RandomState {
    state: u64,
}

impl RandomState {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn next_range(&mut self, upper_exclusive: usize) -> usize {
        if upper_exclusive <= 1 {
            0
        } else {
            (self.next_u64() % (upper_exclusive as u64)) as usize
        }
    }
}

struct VlcPlaylistInner {
    config: VlcPlaylistConfig,
    items: Vec<Arc<VlcPlaylistItem>>,
    listeners: Vec<ListenerEntry>,
    repeat: VlcPlaylistPlaybackRepeat,
    order: VlcPlaylistPlaybackOrder,
    stopped_action: VlcPlaylistMediaStoppedAction,
    current_index: Option<usize>,
    has_prev: bool,
    has_next: bool,
    player_state: VlcPlayerState,
    rng: RandomState,
    random_history: Vec<u64>,
}

impl VlcPlaylistInner {
    fn compute_has_prev(&self) -> bool {
        let count = self.items.len();
        if count == 0 {
            return false;
        }
        match self.order {
            VlcPlaylistPlaybackOrder::Normal => match self.repeat {
                VlcPlaylistPlaybackRepeat::All => true,
                VlcPlaylistPlaybackRepeat::None | VlcPlaylistPlaybackRepeat::Current => {
                    matches!(self.current_index, Some(idx) if idx > 0)
                }
            },
            VlcPlaylistPlaybackOrder::Random => match self.repeat {
                VlcPlaylistPlaybackRepeat::All => true,
                VlcPlaylistPlaybackRepeat::None | VlcPlaylistPlaybackRepeat::Current => {
                    !self.random_history.is_empty()
                }
            },
        }
    }

    fn compute_has_next(&self) -> bool {
        let count = self.items.len();
        if count == 0 {
            return false;
        }
        match self.order {
            VlcPlaylistPlaybackOrder::Normal => match self.repeat {
                VlcPlaylistPlaybackRepeat::All => true,
                VlcPlaylistPlaybackRepeat::None | VlcPlaylistPlaybackRepeat::Current => {
                    match self.current_index {
                        Some(idx) => idx + 1 < count,
                        None => true,
                    }
                }
            },
            VlcPlaylistPlaybackOrder::Random => match self.repeat {
                VlcPlaylistPlaybackRepeat::All => true,
                VlcPlaylistPlaybackRepeat::None | VlcPlaylistPlaybackRepeat::Current => {
                    if self.current_index.is_none() {
                        true
                    } else {
                        count > 1 && self.random_history.len() + 1 < count
                    }
                }
            },
        }
    }

    fn sync_nav_flags_and_notify(&mut self, old_index: Option<usize>) {
        if self.current_index != old_index {
            for listener in &mut self.listeners {
                listener
                    .callbacks
                    .on_current_index_changed(self.current_index);
            }
        }
        let new_has_prev = self.compute_has_prev();
        if new_has_prev != self.has_prev {
            self.has_prev = new_has_prev;
            for listener in &mut self.listeners {
                listener.callbacks.on_has_prev_changed(new_has_prev);
            }
        }
        let new_has_next = self.compute_has_next();
        if new_has_next != self.has_next {
            self.has_next = new_has_next;
            for listener in &mut self.listeners {
                listener.callbacks.on_has_next_changed(new_has_next);
            }
        }
    }

    fn set_current_index(&mut self, new_index: Option<usize>) {
        let old = self.current_index;
        self.current_index = new_index;
        self.sync_nav_flags_and_notify(old);
    }

    fn update_current_by_id(&mut self, current_id: Option<u64>, old_index: Option<usize>) {
        self.current_index =
            current_id.and_then(|id| self.items.iter().position(|it| it.id() == id));
        self.sync_nav_flags_and_notify(old_index);
    }
}

/// Thread-safe VLC playlist (`vlc_playlist_t`).
///
/// The playlist and its owned player share the same internal mutex to prevent
/// lock-order inversion, matching `vlc_playlist_Lock` / `vlc_playlist_Unlock`.
#[derive(Clone)]
pub struct VlcPlaylist {
    inner: Arc<Mutex<VlcPlaylistInner>>,
}

impl fmt::Debug for VlcPlaylist {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcPlaylist").finish_non_exhaustive()
    }
}

/// Handle to the player owned by a [`VlcPlaylist`] (`vlc_player_t *`).
#[derive(Clone)]
pub struct VlcPlayerHandle {
    inner: Arc<Mutex<VlcPlaylistInner>>,
}

impl fmt::Debug for VlcPlayerHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcPlayerHandle").finish_non_exhaustive()
    }
}

impl VlcPlayerHandle {
    /// Returns the current playback state, acquiring the shared playlist lock.
    pub fn state(&self) -> VlcResult<VlcPlayerState> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playlist mutex poisoned".into()))?;
        Ok(guard.player_state)
    }

    /// Returns a cloned handle to the currently selected media item, if any.
    pub fn current_item(&self) -> VlcResult<Option<Arc<VlcPlaylistItem>>> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playlist mutex poisoned".into()))?;
        Ok(guard
            .current_index
            .and_then(|idx| guard.items.get(idx).cloned()))
    }
}

/// RAII lock guard for [`VlcPlaylist`] (`vlc_playlist_Lock` .. `vlc_playlist_Unlock`).
pub struct VlcPlaylistGuard<'a> {
    guard: MutexGuard<'a, VlcPlaylistInner>,
}

impl VlcPlaylist {
    /// Creates a new playlist (`vlc_playlist_New`).
    ///
    /// `preparse_max_threads` must be `>= 1` when preparsing is enabled.
    pub fn new(
        preparsing: VlcPlaylistPreparsing,
        preparse_max_threads: u32,
        preparse_timeout: VlcTick,
    ) -> VlcResult<Self> {
        if preparsing != VlcPlaylistPreparsing::Disabled && preparse_max_threads == 0 {
            return Err(VlcError::InvalidArg(
                "preparse_max_threads must be >= 1".into(),
            ));
        }
        let inner = VlcPlaylistInner {
            config: VlcPlaylistConfig {
                preparsing,
                preparse_max_threads,
                preparse_timeout,
            },
            items: Vec::new(),
            listeners: Vec::new(),
            repeat: VlcPlaylistPlaybackRepeat::None,
            order: VlcPlaylistPlaybackOrder::Normal,
            stopped_action: VlcPlaylistMediaStoppedAction::Continue,
            current_index: None,
            has_prev: false,
            has_next: false,
            player_state: VlcPlayerState::Stopped,
            rng: RandomState::new(0x517C_C1B7_2722_0A95),
            random_history: Vec::new(),
        };
        Ok(Self {
            inner: Arc::new(Mutex::new(inner)),
        })
    }

    /// Acquires the non-recursive playlist/player lock (`vlc_playlist_Lock`).
    pub fn lock(&self) -> VlcResult<VlcPlaylistGuard<'_>> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("playlist mutex poisoned".into()))?;
        Ok(VlcPlaylistGuard { guard })
    }

    /// Returns a handle to the player owned by this playlist (`vlc_playlist_GetPlayer`).
    pub fn get_player(&self) -> VlcPlayerHandle {
        VlcPlayerHandle {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<'a> VlcPlaylistGuard<'a> {
    /// Returns the playlist preparsing configuration.
    pub fn config(&self) -> &VlcPlaylistConfig {
        &self.guard.config
    }

    /// Registers a listener (`vlc_playlist_AddListener`).
    ///
    /// When `notify_current_state` is `true`, the new listener immediately
    /// receives the current playlist snapshot and properties.
    pub fn add_listener(
        &mut self,
        mut callbacks: Box<dyn VlcPlaylistCallbacks>,
        notify_current_state: bool,
    ) -> VlcPlaylistListenerId {
        let id = VlcPlaylistListenerId(NEXT_LISTENER_ID.fetch_add(1, AtomicOrdering::Relaxed));
        if notify_current_state {
            callbacks.on_items_reset(&self.guard.items);
            callbacks.on_playback_repeat_changed(self.guard.repeat);
            callbacks.on_playback_order_changed(self.guard.order);
            callbacks.on_current_index_changed(self.guard.current_index);
            callbacks.on_has_prev_changed(self.guard.has_prev);
            callbacks.on_has_next_changed(self.guard.has_next);
            callbacks.on_media_stopped_action_changed(self.guard.stopped_action);
        }
        self.guard.listeners.push(ListenerEntry { id, callbacks });
        id
    }

    /// Unregisters a previously added listener (`vlc_playlist_RemoveListener`).
    pub fn remove_listener(&mut self, id: VlcPlaylistListenerId) -> bool {
        let before = self.guard.listeners.len();
        self.guard.listeners.retain(|entry| entry.id != id);
        self.guard.listeners.len() < before
    }

    /// Sets the action executed when media stops (`vlc_playlist_SetMediaStoppedAction`).
    pub fn set_media_stopped_action(&mut self, action: VlcPlaylistMediaStoppedAction) {
        if self.guard.stopped_action == action {
            return;
        }
        self.guard.stopped_action = action;
        for listener in &mut self.guard.listeners {
            listener.callbacks.on_media_stopped_action_changed(action);
        }
    }

    /// Returns the configured media-stopped action.
    pub fn media_stopped_action(&self) -> VlcPlaylistMediaStoppedAction {
        self.guard.stopped_action
    }

    /// Returns the number of items (`vlc_playlist_Count`).
    pub fn count(&self) -> usize {
        self.guard.items.len()
    }

    /// Returns the item at `index` (`vlc_playlist_Get`).
    pub fn get(&self, index: usize) -> VlcResult<&Arc<VlcPlaylistItem>> {
        self.guard.items.get(index).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "playlist index {index} out of bounds (len {})",
                self.guard.items.len()
            ))
        })
    }

    /// Returns a slice of all items currently in the playlist.
    pub fn items(&self) -> &[Arc<VlcPlaylistItem>] {
        &self.guard.items
    }

    /// Clears all items from the playlist (`vlc_playlist_Clear`).
    pub fn clear(&mut self) {
        if self.guard.items.is_empty() && self.guard.current_index.is_none() {
            return;
        }
        let old_index = self.guard.current_index;
        self.guard.items.clear();
        self.guard.random_history.clear();
        self.guard.current_index = None;
        self.guard.player_state = VlcPlayerState::Stopped;
        let inner = &mut *self.guard;
        for listener in &mut inner.listeners {
            listener.callbacks.on_items_reset(&inner.items);
        }
        inner.sync_nav_flags_and_notify(old_index);
    }

    /// Inserts `media` items at `index` (`vlc_playlist_Insert`).
    ///
    /// Returns an error if `index > count()`.
    pub fn insert(&mut self, index: usize, media: Vec<InputItem>) -> VlcResult<()> {
        let len = self.guard.items.len();
        if index > len {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} out of bounds (len {len})"
            )));
        }
        if media.is_empty() {
            return Ok(());
        }
        let added_count = media.len();
        let new_items: Vec<Arc<VlcPlaylistItem>> =
            media.into_iter().map(VlcPlaylistItem::new).collect();
        self.guard
            .items
            .splice(index..index, new_items.iter().cloned());

        let old_index = self.guard.current_index;
        if let Some(cur) = self.guard.current_index {
            if cur >= index {
                self.guard.current_index = Some(cur + added_count);
            }
        }

        let inner = &mut *self.guard;
        let added_slice = &inner.items[index..index + added_count];
        for listener in &mut inner.listeners {
            listener.callbacks.on_items_added(index, added_slice);
        }
        inner.sync_nav_flags_and_notify(old_index);
        Ok(())
    }

    /// Inserts a single media at `index` (`vlc_playlist_InsertOne`).
    pub fn insert_one(&mut self, index: usize, media: InputItem) -> VlcResult<()> {
        self.insert(index, vec![media])
    }

    /// Appends `media` items to the end of the playlist (`vlc_playlist_Append`).
    pub fn append(&mut self, media: Vec<InputItem>) -> VlcResult<()> {
        let index = self.count();
        self.insert(index, media)
    }

    /// Appends a single media to the end of the playlist (`vlc_playlist_AppendOne`).
    pub fn append_one(&mut self, media: InputItem) -> VlcResult<()> {
        self.append(vec![media])
    }

    /// Moves `count` items starting at `index` so they start at `target` (`vlc_playlist_Move`).
    ///
    /// Both `index + count <= len` and `target + count <= len` must hold.
    pub fn move_items(&mut self, index: usize, count: usize, target: usize) -> VlcResult<()> {
        let len = self.guard.items.len();
        if index.checked_add(count).is_none_or(|end| end > len) {
            return Err(VlcError::InvalidArg(format!(
                "move slice {index}..+{count} out of bounds (len {len})"
            )));
        }
        if target.checked_add(count).is_none_or(|end| end > len) {
            return Err(VlcError::InvalidArg(format!(
                "move target {target}..+{count} out of bounds (len {len})"
            )));
        }
        if count == 0 || index == target {
            return Ok(());
        }

        let old_index = self.guard.current_index;
        let current_id = old_index.map(|i| self.guard.items[i].id());

        let moved: Vec<Arc<VlcPlaylistItem>> =
            self.guard.items.drain(index..index + count).collect();
        self.guard.items.splice(target..target, moved);

        for listener in &mut self.guard.listeners {
            listener.callbacks.on_items_moved(index, count, target);
        }
        self.guard.update_current_by_id(current_id, old_index);
        Ok(())
    }

    /// Moves a single item from `index` to `target` (`vlc_playlist_MoveOne`).
    pub fn move_one(&mut self, index: usize, target: usize) -> VlcResult<()> {
        self.move_items(index, 1, target)
    }

    /// Removes `count` items starting at `index` (`vlc_playlist_Remove`).
    pub fn remove(&mut self, index: usize, count: usize) -> VlcResult<()> {
        let len = self.guard.items.len();
        if index.checked_add(count).is_none_or(|end| end > len) {
            return Err(VlcError::InvalidArg(format!(
                "remove slice {index}..+{count} out of bounds (len {len})"
            )));
        }
        if count == 0 {
            return Ok(());
        }

        let old_index = self.guard.current_index;
        let removed_ids: HashSet<u64> = self.guard.items[index..index + count]
            .iter()
            .map(|it| it.id())
            .collect();
        self.guard.items.drain(index..index + count);
        self.guard
            .random_history
            .retain(|id| !removed_ids.contains(id));

        let new_len = self.guard.items.len();
        self.guard.current_index = match old_index {
            None => None,
            Some(cur) if cur < index => Some(cur),
            Some(cur) if cur >= index + count => Some(cur - count),
            Some(_) => {
                if index < new_len {
                    Some(index)
                } else {
                    None
                }
            }
        };
        if self.guard.current_index.is_none() {
            self.guard.player_state = VlcPlayerState::Stopped;
        }

        for listener in &mut self.guard.listeners {
            listener.callbacks.on_items_removed(index, count);
        }
        self.guard.sync_nav_flags_and_notify(old_index);
        Ok(())
    }

    /// Removes a single item at `index` (`vlc_playlist_RemoveOne`).
    pub fn remove_one(&mut self, index: usize) -> VlcResult<()> {
        self.remove(index, 1)
    }

    /// Notifies listeners that an item's media was updated at `index` (e.g. preparsing).
    pub fn update_item_media(&mut self, index: usize, media: InputItem) -> VlcResult<()> {
        let len = self.guard.items.len();
        let old = self
            .guard
            .items
            .get(index)
            .ok_or_else(|| VlcError::InvalidArg(format!("index {index} out of bounds (len {len})")))?;
        let updated = Arc::new(VlcPlaylistItem {
            id: old.id(),
            media,
        });
        self.guard.items[index] = updated;
        let inner = &mut *self.guard;
        let slice = &inner.items[index..index + 1];
        for listener in &mut inner.listeners {
            listener.callbacks.on_items_updated(index, slice);
        }
        Ok(())
    }

    /// Desynchronized insert request (`vlc_playlist_RequestInsert`).
    ///
    /// Inserts at `index` if in range, or appends if `index > count()`.
    pub fn request_insert(&mut self, index: usize, media: Vec<InputItem>) -> VlcResult<()> {
        let clamped = index.min(self.guard.items.len());
        self.insert(clamped, media)
    }

    /// Desynchronized move request by item identity (`vlc_playlist_RequestMove`).
    ///
    /// Resolves conflicts when the list changed before the lock was acquired.
    pub fn request_move(
        &mut self,
        items: &[Arc<VlcPlaylistItem>],
        target: usize,
        index_hint: Option<usize>,
    ) -> VlcResult<()> {
        if items.is_empty() {
            return Ok(());
        }
        let len = self.guard.items.len();
        let count = items.len();

        // Fast path: verify contiguous hint.
        if let Some(hint) = index_hint {
            if hint.checked_add(count).is_some_and(|end| end <= len)
                && self.guard.items[hint..hint + count]
                    .iter()
                    .zip(items.iter())
                    .all(|(a, b)| a.id() == b.id())
            {
                let clamped_target = target.min(len - count);
                return self.move_items(hint, count, clamped_target);
            }
        }

        // Check if items appear as a contiguous slice anywhere in the list.
        if let Some(first_pos) = self.index_of(&items[0]) {
            if first_pos.checked_add(count).is_some_and(|end| end <= len)
                && self.guard.items[first_pos..first_pos + count]
                    .iter()
                    .zip(items.iter())
                    .all(|(a, b)| a.id() == b.id())
            {
                let clamped_target = target.min(len - count);
                return self.move_items(first_pos, count, clamped_target);
            }
        }

        // General desynchronized fallback: gather existing requested items in order.
        let requested_ids: HashSet<u64> = items.iter().map(|it| it.id()).collect();
        let mut present: Vec<Arc<VlcPlaylistItem>> = Vec::new();
        for req in items {
            if let Some(idx) = self.index_of_id(req.id()) {
                present.push(Arc::clone(&self.guard.items[idx]));
            }
        }
        if present.is_empty() {
            return Ok(());
        }

        let old_index = self.guard.current_index;
        let current_id = old_index.map(|i| self.guard.items[i].id());

        self.guard
            .items
            .retain(|it| !requested_ids.contains(&it.id()));
        let clamped_target = target.min(self.guard.items.len());
        self.guard
            .items
            .splice(clamped_target..clamped_target, present);

        let inner = &mut *self.guard;
        for listener in &mut inner.listeners {
            listener.callbacks.on_items_reset(&inner.items);
        }
        inner.update_current_by_id(current_id, old_index);
        Ok(())
    }

    /// Desynchronized remove request by item identity (`vlc_playlist_RequestRemove`).
    pub fn request_remove(
        &mut self,
        items: &[Arc<VlcPlaylistItem>],
        index_hint: Option<usize>,
    ) -> VlcResult<()> {
        if items.is_empty() {
            return Ok(());
        }
        let len = self.guard.items.len();
        let count = items.len();

        if let Some(hint) = index_hint {
            if hint.checked_add(count).is_some_and(|end| end <= len)
                && self.guard.items[hint..hint + count]
                    .iter()
                    .zip(items.iter())
                    .all(|(a, b)| a.id() == b.id())
            {
                return self.remove(hint, count);
            }
        }

        let to_remove: HashSet<u64> = items.iter().map(|it| it.id()).collect();
        let mut indices: Vec<usize> = self
            .guard
            .items
            .iter()
            .enumerate()
            .filter_map(|(idx, it)| if to_remove.contains(&it.id()) { Some(idx) } else { None })
            .collect();
        if indices.is_empty() {
            return Ok(());
        }

        // Remove contiguous runs from back to front so earlier indices stay valid.
        while let Some(end_idx) = indices.pop() {
            let mut start_idx = end_idx;
            while let Some(&prev) = indices.last() {
                if prev + 1 == start_idx {
                    start_idx = prev;
                    indices.pop();
                } else {
                    break;
                }
            }
            self.remove(start_idx, end_idx - start_idx + 1)?;
        }
        Ok(())
    }

    /// Shuffles all playlist items in place (`vlc_playlist_Shuffle`).
    pub fn shuffle(&mut self) {
        let len = self.guard.items.len();
        if len <= 1 {
            return;
        }
        let old_index = self.guard.current_index;
        let current_id = old_index.map(|i| self.guard.items[i].id());

        for i in (1..len).rev() {
            let j = self.guard.rng.next_range(i + 1);
            self.guard.items.swap(i, j);
        }

        let inner = &mut *self.guard;
        for listener in &mut inner.listeners {
            listener.callbacks.on_items_reset(&inner.items);
        }
        inner.update_current_by_id(current_id, old_index);
    }

    /// Sorts the playlist by an ordered slice of criteria (`vlc_playlist_Sort`).
    pub fn sort(&mut self, criteria: &[VlcPlaylistSortCriterion]) -> VlcResult<()> {
        if criteria.is_empty() || self.guard.items.len() <= 1 {
            return Ok(());
        }
        let old_index = self.guard.current_index;
        let current_id = old_index.map(|i| self.guard.items[i].id());

        self.guard.items.sort_by(|a, b| compare_items(a, b, criteria));

        let inner = &mut *self.guard;
        for listener in &mut inner.listeners {
            listener.callbacks.on_items_reset(&inner.items);
        }
        inner.update_current_by_id(current_id, old_index);
        Ok(())
    }

    /// Returns the index of `item` (`vlc_playlist_IndexOf`).
    pub fn index_of(&self, item: &VlcPlaylistItem) -> Option<usize> {
        self.index_of_id(item.id())
    }

    /// Returns the index of the first item referencing `media` (`vlc_playlist_IndexOfMedia`).
    pub fn index_of_media(&self, media: &InputItem) -> Option<usize> {
        self.guard.items.iter().position(|it| it.media() == media)
    }

    /// Returns the index of the item with `id` (`vlc_playlist_IndexOfId`).
    pub fn index_of_id(&self, id: u64) -> Option<usize> {
        self.guard.items.iter().position(|it| it.id() == id)
    }

    /// Returns the playback repeat mode (`vlc_playlist_GetPlaybackRepeat`).
    pub fn playback_repeat(&self) -> VlcPlaylistPlaybackRepeat {
        self.guard.repeat
    }

    /// Returns the playback order mode (`vlc_playlist_GetPlaybackOrder`).
    pub fn playback_order(&self) -> VlcPlaylistPlaybackOrder {
        self.guard.order
    }

    /// Changes the playback repeat mode (`vlc_playlist_SetPlaybackRepeat`).
    pub fn set_playback_repeat(&mut self, repeat: VlcPlaylistPlaybackRepeat) {
        if self.guard.repeat == repeat {
            return;
        }
        self.guard.repeat = repeat;
        for listener in &mut self.guard.listeners {
            listener.callbacks.on_playback_repeat_changed(repeat);
        }
        let old = self.guard.current_index;
        self.guard.sync_nav_flags_and_notify(old);
    }

    /// Changes the playback order mode (`vlc_playlist_SetPlaybackOrder`).
    pub fn set_playback_order(&mut self, order: VlcPlaylistPlaybackOrder) {
        if self.guard.order == order {
            return;
        }
        self.guard.order = order;
        self.guard.random_history.clear();
        for listener in &mut self.guard.listeners {
            listener.callbacks.on_playback_order_changed(order);
        }
        let old = self.guard.current_index;
        self.guard.sync_nav_flags_and_notify(old);
    }

    /// Returns the current item index (`vlc_playlist_GetCurrentIndex`).
    pub fn current_index(&self) -> Option<usize> {
        self.guard.current_index
    }

    /// Returns whether a previous item is available (`vlc_playlist_HasPrev`).
    pub fn has_prev(&self) -> bool {
        self.guard.has_prev
    }

    /// Returns whether a next item is available (`vlc_playlist_HasNext`).
    pub fn has_next(&self) -> bool {
        self.guard.has_next
    }

    /// Advances to the previous item (`vlc_playlist_Prev`).
    pub fn prev(&mut self) -> VlcResult<()> {
        if !self.guard.has_prev {
            return Err(VlcError::Generic("no previous playlist item".into()));
        }
        let count = self.guard.items.len();
        let target = match self.guard.order {
            VlcPlaylistPlaybackOrder::Normal => match self.guard.current_index {
                Some(0) => count - 1,
                Some(idx) => idx - 1,
                None => return Err(VlcError::Generic("no previous playlist item".into())),
            },
            VlcPlaylistPlaybackOrder::Random => {
                if let Some(prev_id) = self.guard.random_history.pop() {
                    if let Some(pos) = self.index_of_id(prev_id) {
                        pos
                    } else {
                        self.guard.rng.next_range(count)
                    }
                } else {
                    self.guard.rng.next_range(count)
                }
            }
        };
        self.guard.set_current_index(Some(target));
        Ok(())
    }

    /// Advances to the next item (`vlc_playlist_Next`).
    pub fn next(&mut self) -> VlcResult<()> {
        if !self.guard.has_next {
            return Err(VlcError::Generic("no next playlist item".into()));
        }
        let count = self.guard.items.len();
        let target = match self.guard.order {
            VlcPlaylistPlaybackOrder::Normal => match self.guard.current_index {
                Some(idx) => (idx + 1) % count,
                None => 0,
            },
            VlcPlaylistPlaybackOrder::Random => {
                if let Some(cur) = self.guard.current_index {
                    let cur_id = self.guard.items[cur].id();
                    self.guard.random_history.push(cur_id);
                }
                if self.guard.repeat == VlcPlaylistPlaybackRepeat::All || count <= 1 {
                    let candidate = self.guard.rng.next_range(count);
                    if count > 1 && Some(candidate) == self.guard.current_index {
                        (candidate + 1) % count
                    } else {
                        candidate
                    }
                } else {
                    let mut seen: HashSet<u64> =
                        self.guard.random_history.iter().copied().collect();
                    if let Some(cur) = self.guard.current_index {
                        seen.insert(self.guard.items[cur].id());
                    }
                    let unplayed: Vec<usize> = self
                        .guard
                        .items
                        .iter()
                        .enumerate()
                        .filter_map(|(i, it)| if !seen.contains(&it.id()) { Some(i) } else { None })
                        .collect();
                    if unplayed.is_empty() {
                        return Err(VlcError::Generic("no next playlist item".into()));
                    }
                    let pick = self.guard.rng.next_range(unplayed.len());
                    unplayed[pick]
                }
            }
        };
        self.guard.set_current_index(Some(target));
        Ok(())
    }

    /// Jumps to `index` (`None` clears current item) (`vlc_playlist_GoTo`).
    pub fn go_to(&mut self, index: Option<usize>) -> VlcResult<()> {
        if let Some(idx) = index {
            let len = self.guard.items.len();
            if idx >= len {
                return Err(VlcError::InvalidArg(format!(
                    "go_to index {idx} out of bounds (len {len})"
                )));
            }
        }
        self.guard.random_history.clear();
        self.guard.set_current_index(index);
        Ok(())
    }

    /// Desynchronized "go to" request (`vlc_playlist_RequestGoTo`).
    pub fn request_go_to(
        &mut self,
        item: Option<&VlcPlaylistItem>,
        index_hint: Option<usize>,
    ) -> VlcResult<()> {
        let Some(target_item) = item else {
            return self.go_to(None);
        };
        if let Some(hint) = index_hint {
            if let Some(it) = self.guard.items.get(hint) {
                if it.id() == target_item.id() {
                    return self.go_to(Some(hint));
                }
            }
        }
        let idx = self
            .index_of_id(target_item.id())
            .ok_or_else(|| VlcError::NotFound("requested playlist item not found".into()))?;
        self.go_to(Some(idx))
    }

    /// Starts playback (`vlc_playlist_Start`).
    pub fn start(&mut self) -> VlcResult<()> {
        if self.guard.items.is_empty() {
            return Err(VlcError::Generic("cannot start empty playlist".into()));
        }
        if self.guard.current_index.is_none() {
            self.guard.set_current_index(Some(0));
        }
        self.guard.player_state = VlcPlayerState::Playing;
        Ok(())
    }

    /// Stops playback (`vlc_playlist_Stop`).
    pub fn stop(&mut self) {
        self.guard.player_state = VlcPlayerState::Stopped;
    }

    /// Pauses playback (`vlc_playlist_Pause`).
    pub fn pause(&mut self) {
        if self.guard.player_state == VlcPlayerState::Playing {
            self.guard.player_state = VlcPlayerState::Paused;
        }
    }

    /// Resumes playback (`vlc_playlist_Resume`).
    pub fn resume(&mut self) {
        if self.guard.player_state == VlcPlayerState::Paused {
            self.guard.player_state = VlcPlayerState::Playing;
        }
    }

    /// Jumps to `index` and starts playback (`vlc_playlist_PlayAt`).
    pub fn play_at(&mut self, index: usize) -> VlcResult<()> {
        self.go_to(Some(index))?;
        self.start()
    }

    /// Returns the current player state.
    pub fn player_state(&self) -> VlcPlayerState {
        self.guard.player_state
    }

    /// Formats the playlist contents as `"m3u"`, `"m3u8"`, or `"xspf"`.
    pub fn export_to_string(&self, export_type: &str) -> VlcResult<String> {
        match export_type.to_ascii_lowercase().as_str() {
            "m3u" | "m3u8" => {
                let mut out = String::from("#EXTM3U\n");
                for item in &self.guard.items {
                    let media = item.media();
                    let secs = if media.duration > 0 {
                        sec_from_vlc_tick(media.duration)
                    } else {
                        -1
                    };
                    out.push_str(&format!("#EXTINF:{secs},{}\n{}\n", media.title(), media.uri));
                }
                Ok(out)
            }
            "xspf" => {
                let mut out = String::from(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                     <playlist xmlns=\"http://xspf.org/ns/0/\" version=\"1\">\n\
                     \t<trackList>\n",
                );
                for item in &self.guard.items {
                    let media = item.media();
                    out.push_str("\t\t<track>\n");
                    out.push_str(&format!(
                        "\t\t\t<location>{}</location>\n",
                        xml_escape(&media.uri)
                    ));
                    out.push_str(&format!(
                        "\t\t\t<title>{}</title>\n",
                        xml_escape(media.title())
                    ));
                    if let Some(artist) = media.meta.get("artist") {
                        out.push_str(&format!(
                            "\t\t\t<creator>{}</creator>\n",
                            xml_escape(artist)
                        ));
                    }
                    if let Some(album) = media.meta.get("album") {
                        out.push_str(&format!(
                            "\t\t\t<album>{}</album>\n",
                            xml_escape(album)
                        ));
                    }
                    if media.duration > 0 {
                        out.push_str(&format!(
                            "\t\t\t<duration>{}</duration>\n",
                            ms_from_vlc_tick(media.duration)
                        ));
                    }
                    out.push_str("\t\t</track>\n");
                }
                out.push_str("\t</trackList>\n</playlist>\n");
                Ok(out)
            }
            other => Err(VlcError::Unsupported(format!(
                "unsupported playlist export format: {other}"
            ))),
        }
    }

    /// Exports the playlist to `filename` using `export_type` (`"m3u"`, `"m3u8"`, `"xspf"`)
    /// (`vlc_playlist_Export`).
    pub fn export(&self, filename: impl AsRef<Path>, export_type: &str) -> VlcResult<()> {
        let content = self.export_to_string(export_type)?;
        fs::write(filename.as_ref(), content)
            .map_err(|e| VlcError::Io(format!("failed to export playlist: {e}")))
    }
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

fn compare_opt_str(a: Option<&str>, b: Option<&str>) -> Ordering {
    match (a, b) {
        (Some(sa), Some(sb)) => sa.to_lowercase().cmp(&sb.to_lowercase()),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn compare_opt_num_meta(a: Option<&str>, b: Option<&str>) -> Ordering {
    let pa = a.and_then(|s| s.trim().parse::<i64>().ok());
    let pb = b.and_then(|s| s.trim().parse::<i64>().ok());
    match (pa, pb) {
        (Some(na), Some(nb)) => na.cmp(&nb),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => compare_opt_str(a, b),
    }
}

fn compare_items(
    a: &Arc<VlcPlaylistItem>,
    b: &Arc<VlcPlaylistItem>,
    criteria: &[VlcPlaylistSortCriterion],
) -> Ordering {
    let ma = a.media();
    let mb = b.media();
    for c in criteria {
        let ord = match c.key {
            VlcPlaylistSortKey::Title => {
                compare_opt_str(Some(ma.title()), Some(mb.title()))
            }
            VlcPlaylistSortKey::Duration => ma.duration.cmp(&mb.duration),
            VlcPlaylistSortKey::Artist => {
                compare_opt_str(ma.meta.get("artist"), mb.meta.get("artist"))
            }
            VlcPlaylistSortKey::Album => {
                compare_opt_str(ma.meta.get("album"), mb.meta.get("album"))
            }
            VlcPlaylistSortKey::AlbumArtist => {
                compare_opt_str(ma.meta.get("album_artist"), mb.meta.get("album_artist"))
            }
            VlcPlaylistSortKey::Genre => {
                compare_opt_str(ma.meta.get("genre"), mb.meta.get("genre"))
            }
            VlcPlaylistSortKey::Date => {
                compare_opt_str(ma.meta.get("date"), mb.meta.get("date"))
            }
            VlcPlaylistSortKey::TrackNumber => {
                compare_opt_num_meta(ma.meta.get("track_number"), mb.meta.get("track_number"))
            }
            VlcPlaylistSortKey::DiscNumber => {
                compare_opt_num_meta(ma.meta.get("disc_number"), mb.meta.get("disc_number"))
            }
            VlcPlaylistSortKey::Url => ma.uri.cmp(&mb.uri),
            VlcPlaylistSortKey::Rating => {
                compare_opt_num_meta(ma.meta.get("rating"), mb.meta.get("rating"))
            }
            VlcPlaylistSortKey::FileSize => ma.file_size.cmp(&mb.file_size),
            VlcPlaylistSortKey::FileModified => ma.file_modified.cmp(&mb.file_modified),
        };
        let directed = match c.order {
            VlcPlaylistSortOrder::Ascending => ord,
            VlcPlaylistSortOrder::Descending => ord.reverse(),
        };
        if directed != Ordering::Equal {
            return directed;
        }
    }
    Ordering::Equal
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc as StdArc, Mutex as StdMutex};

    #[derive(Default)]
    struct TestLog {
        events: Vec<String>,
    }

    struct TestListener {
        log: StdArc<StdMutex<TestLog>>,
    }

    impl VlcPlaylistCallbacks for TestListener {
        fn on_items_reset(&mut self, items: &[Arc<VlcPlaylistItem>]) {
            self.log
                .lock()
                .unwrap()
                .events
                .push(format!("reset:{}", items.len()));
        }

        fn on_items_added(&mut self, index: usize, items: &[Arc<VlcPlaylistItem>]) {
            self.log
                .lock()
                .unwrap()
                .events
                .push(format!("added:{index}:{}", items.len()));
        }

        fn on_items_moved(&mut self, index: usize, count: usize, target: usize) {
            self.log
                .lock()
                .unwrap()
                .events
                .push(format!("moved:{index}:{count}:{target}"));
        }

        fn on_items_removed(&mut self, index: usize, count: usize) {
            self.log
                .lock()
                .unwrap()
                .events
                .push(format!("removed:{index}:{count}"));
        }

        fn on_items_updated(&mut self, index: usize, items: &[Arc<VlcPlaylistItem>]) {
            self.log
                .lock()
                .unwrap()
                .events
                .push(format!("updated:{index}:{}", items.len()));
        }

        fn on_current_index_changed(&mut self, index: Option<usize>) {
            self.log
                .lock()
                .unwrap()
                .events
                .push(format!("current:{index:?}"));
        }

        fn on_has_prev_changed(&mut self, has_prev: bool) {
            self.log
                .lock()
                .unwrap()
                .events
                .push(format!("has_prev:{has_prev}"));
        }

        fn on_has_next_changed(&mut self, has_next: bool) {
            self.log
                .lock()
                .unwrap()
                .events
                .push(format!("has_next:{has_next}"));
        }
    }

    #[test]
    fn test_playlist_insert_move_remove_and_navigation() {
        let playlist = VlcPlaylist::new(VlcPlaylistPreparsing::Enabled, 2, 0).unwrap();
        let log = StdArc::new(StdMutex::new(TestLog::default()));
        let mut pl = playlist.lock().unwrap();
        let lid = pl.add_listener(
            Box::new(TestListener {
                log: StdArc::clone(&log),
            }),
            true,
        );

        pl.append(vec![
            InputItem::new("file:///a.mp3", "Alpha", vlc_tick_from_sec(10)),
            InputItem::new("file:///b.mp3", "Beta", vlc_tick_from_sec(20)),
            InputItem::new("file:///c.mp3", "Gamma", vlc_tick_from_sec(30)),
        ])
        .unwrap();
        assert_eq!(pl.count(), 3);
        assert!(pl.has_next());
        assert!(!pl.has_prev());

        pl.play_at(1).unwrap();
        assert_eq!(pl.current_index(), Some(1));
        assert_eq!(pl.player_state(), VlcPlayerState::Playing);
        assert!(pl.has_prev());
        assert!(pl.has_next());

        // Move "Beta" (at 1) to index 0; current_index tracks "Beta" -> Some(0).
        pl.move_one(1, 0).unwrap();
        assert_eq!(pl.get(0).unwrap().media().name, "Beta");
        assert_eq!(pl.current_index(), Some(0));
        assert!(!pl.has_prev());

        pl.set_playback_repeat(VlcPlaylistPlaybackRepeat::All);
        assert!(pl.has_prev());
        pl.prev().unwrap();
        assert_eq!(pl.current_index(), Some(2));
        pl.next().unwrap();
        assert_eq!(pl.current_index(), Some(0));

        assert!(pl.remove_listener(lid));
        let events = &log.lock().unwrap().events;
        assert!(events.contains(&"added:0:3".to_string()));
        assert!(events.contains(&"moved:1:1:0".to_string()));
    }

    #[test]
    fn test_desync_requests_and_sort() {
        let playlist = VlcPlaylist::new(VlcPlaylistPreparsing::Disabled, 0, 0).unwrap();
        let mut pl = playlist.lock().unwrap();

        let mut m1 = InputItem::new("file:///1.flac", "Track 1", vlc_tick_from_sec(180));
        m1.meta.set("track_number", "10");
        let mut m2 = InputItem::new("file:///2.flac", "Track 2", vlc_tick_from_sec(90));
        m2.meta.set("track_number", "2");
        let mut m3 = InputItem::new("file:///3.flac", "Track 3", vlc_tick_from_sec(240));
        m3.meta.set("track_number", "1");

        pl.request_insert(99, vec![m1, m2, m3]).unwrap();
        assert_eq!(pl.count(), 3);

        let item2 = pl.get(1).unwrap().hold();
        pl.request_go_to(Some(&item2), Some(0)).unwrap(); // stale hint, resolves by ID
        assert_eq!(pl.current_index(), Some(1));

        // Sort numerically by track_number ascending: 1, 2, 10.
        pl.sort(&[VlcPlaylistSortCriterion::new(
            VlcPlaylistSortKey::TrackNumber,
            VlcPlaylistSortOrder::Ascending,
        )])
        .unwrap();
        assert_eq!(pl.get(0).unwrap().media().name, "Track 3");
        assert_eq!(pl.get(1).unwrap().media().name, "Track 2");
        assert_eq!(pl.get(2).unwrap().media().name, "Track 1");
        assert_eq!(pl.current_index(), Some(1));

        // Desync remove using stale hint.
        pl.request_remove(&[item2], Some(0)).unwrap();
        assert_eq!(pl.count(), 2);
        assert_eq!(pl.get(0).unwrap().media().name, "Track 3");
        assert_eq!(pl.get(1).unwrap().media().name, "Track 1");
    }

    #[test]
    fn test_export_formats_and_shuffle() {
        let playlist = VlcPlaylist::new(VlcPlaylistPreparsing::Enabled, 1, 0).unwrap();
        let mut pl = playlist.lock().unwrap();
        let mut item = InputItem::new("https://example.com/a&b.mp3", "Song <One>", vlc_tick_from_ms(4500));
        item.meta.set("artist", "A & B");
        pl.append_one(item).unwrap();

        let m3u = pl.export_to_string("m3u8").unwrap();
        assert!(m3u.starts_with("#EXTM3U\n#EXTINF:4,Song <One>\nhttps://example.com/a&b.mp3"));

        let xspf = pl.export_to_string("xspf").unwrap();
        assert!(xspf.contains("<location>https://example.com/a&amp;b.mp3</location>"));
        assert!(xspf.contains("<title>Song &lt;One&gt;</title>"));
        assert!(xspf.contains("<creator>A &amp; B</creator>"));
        assert!(xspf.contains("<duration>4500</duration>"));
        assert!(pl.export_to_string("pls").is_err());

        pl.append_one(InputItem::new("file:///x.mp3", "X", vlc_tick_from_sec(1)))
            .unwrap();
        pl.go_to(Some(0)).unwrap();
        let current_id = pl.get(0).unwrap().id();
        pl.shuffle();
        let new_idx = pl.current_index().unwrap();
        assert_eq!(pl.get(new_idx).unwrap().id(), current_id);
    }

    #[test]
    fn test_random_order_and_player_handle() {
        let playlist = VlcPlaylist::new(VlcPlaylistPreparsing::Enabled, 1, 0).unwrap();
        let player = playlist.get_player();
        assert_eq!(player.state().unwrap(), VlcPlayerState::Stopped);

        {
            let mut pl = playlist.lock().unwrap();
            pl.append(vec![
                InputItem::new("file:///r1.mp3", "R1", vlc_tick_from_sec(10)),
                InputItem::new("file:///r2.mp3", "R2", vlc_tick_from_sec(10)),
                InputItem::new("file:///r3.mp3", "R3", vlc_tick_from_sec(10)),
            ])
            .unwrap();
            pl.set_playback_order(VlcPlaylistPlaybackOrder::Random);
            pl.start().unwrap();
            assert_eq!(pl.current_index(), Some(0));
            assert!(!pl.has_prev());
            assert!(pl.has_next());

            let first_id = pl.get(0).unwrap().id();
            pl.next().unwrap();
            assert!(pl.has_prev());
            pl.prev().unwrap();
            let back_idx = pl.current_index().unwrap();
            assert_eq!(pl.get(back_idx).unwrap().id(), first_id);

            pl.pause();
            assert_eq!(pl.player_state(), VlcPlayerState::Paused);
            pl.resume();
            assert_eq!(pl.player_state(), VlcPlayerState::Playing);
        }

        assert_eq!(player.state().unwrap(), VlcPlayerState::Playing);
        assert!(player.current_item().unwrap().is_some());
    }

    #[test]
    fn test_clear_update_and_desync_move_listeners() {
        let playlist = VlcPlaylist::new(VlcPlaylistPreparsing::Enabled, 1, 0).unwrap();
        let log = StdArc::new(StdMutex::new(TestLog::default()));
        let mut pl = playlist.lock().unwrap();
        pl.add_listener(
            Box::new(TestListener {
                log: StdArc::clone(&log),
            }),
            false,
        );

        pl.append(vec![
            InputItem::new("file:///a.mp3", "A", vlc_tick_from_sec(10)),
            InputItem::new("file:///b.mp3", "B", vlc_tick_from_sec(20)),
            InputItem::new("file:///c.mp3", "C", vlc_tick_from_sec(30)),
        ])
        .unwrap();
        pl.play_at(1).unwrap();

        pl.update_item_media(
            1,
            InputItem::new("file:///b.mp3", "B-Updated", vlc_tick_from_sec(25)),
        )
        .unwrap();
        assert_eq!(pl.get(1).unwrap().media().name, "B-Updated");

        // Non-contiguous desynchronized move fallback: [A (0), C (2)] -> target 1.
        let a = pl.get(0).unwrap().hold();
        let c = pl.get(2).unwrap().hold();
        pl.request_move(&[a, c], 1, Some(0)).unwrap();
        assert_eq!(pl.get(0).unwrap().media().name, "B-Updated");
        assert_eq!(pl.get(1).unwrap().media().name, "A");
        assert_eq!(pl.get(2).unwrap().media().name, "C");
        assert_eq!(pl.current_index(), Some(0));

        pl.sort(&[VlcPlaylistSortCriterion::new(
            VlcPlaylistSortKey::Title,
            VlcPlaylistSortOrder::Descending,
        )])
        .unwrap();
        pl.shuffle();
        pl.clear();
        assert_eq!(pl.count(), 0);
        assert_eq!(pl.current_index(), None);
        assert_eq!(pl.player_state(), VlcPlayerState::Stopped);

        let events = &log.lock().unwrap().events;
        assert!(events.contains(&"added:0:3".to_string()));
        assert!(events.contains(&"updated:1:1".to_string()));
        assert!(events.contains(&"reset:3".to_string()));
        assert!(events.contains(&"reset:0".to_string()));
    }
}
