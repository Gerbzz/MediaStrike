//! Pure-Rust port of `videolan/vlc` `lib/media_list_player.c`.
//!
//! Upstream provenance:
//! - Source file: `lib/media_list_player.c` (with path helpers from `lib/media_list_path.h`
//!   and public API contracts from `include/vlc/libvlc_media_list_player.h`)
//! - Copyright (C) 2007-2015 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

static NEXT_MEDIA_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_LISTENER_ID: AtomicU64 = AtomicU64::new(1);

/// Playback modes for a playlist (`libvlc_playback_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcPlaybackMode {
    /// Play items sequentially and stop at the end of the list.
    #[default]
    Default = 0,
    /// Loop back to the first item after the last item (and vice versa on `previous`).
    Loop = 1,
    /// Repeat the current item indefinitely.
    Repeat = 2,
}

/// Playback states for a media player / media list player (`libvlc_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcState {
    #[default]
    NothingSpecial = 0,
    Opening = 1,
    Buffering = 2,
    Playing = 3,
    Paused = 4,
    Stopped = 5,
    Stopping = 6,
    Error = 7,
}

/// Hierarchical index path inside a `MediaList` tree (`libvlc_media_list_path_t`).
///
/// Mirrors the `-1`-terminated `int *` path representation from `lib/media_list_path.h`.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct MediaListPath(Vec<usize>);

impl MediaListPath {
    /// Creates an empty path (`libvlc_media_list_path_empty`).
    pub fn empty() -> Self {
        Self(Vec::new())
    }

    /// Creates a root-level path `[index]` (`libvlc_media_list_path_with_root_index`).
    pub fn with_root_index(index: usize) -> Self {
        Self(vec![index])
    }

    /// Creates a path from a slice of indices.
    pub fn from_indices(indices: &[usize]) -> Self {
        Self(indices.to_vec())
    }

    /// Returns the path depth (`libvlc_media_list_path_depth`).
    pub fn depth(&self) -> usize {
        self.0.len()
    }

    /// Returns the underlying slice of indices.
    pub fn as_slice(&self) -> &[usize] {
        &self.0
    }

    /// Appends `index` in place (`libvlc_media_list_path_append`).
    pub fn append(&mut self, index: usize) {
        self.0.push(index);
    }

    /// Returns a copy of this path with `index` appended (`libvlc_media_list_path_copy_by_appending`).
    pub fn copy_by_appending(&self, index: usize) -> Self {
        let mut next = Vec::with_capacity(self.0.len() + 1);
        next.extend_from_slice(&self.0);
        next.push(index);
        Self(next)
    }

    /// Truncates the path to `new_depth` elements.
    pub fn truncate(&mut self, new_depth: usize) {
        self.0.truncate(new_depth);
    }
}

impl fmt::Display for MediaListPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, idx) in self.0.iter().enumerate() {
            if i > 0 {
                write!(f, "/")?;
            }
            write!(f, "{idx}")?;
        }
        Ok(())
    }
}

/// Formats an optional `MediaListPath` in the same style as `libvlc_media_list_path_dump`.
pub fn format_media_list_path(path: Option<&MediaListPath>) -> String {
    match path {
        None => "NULL path".to_string(),
        Some(p) => p.to_string(),
    }
}

#[derive(Debug)]
struct MediaItemInner {
    id: u64,
    mrl: String,
    duration: VlcTick,
    meta: Mutex<VlcMeta>,
    subitems: Mutex<Option<MediaList>>,
}

/// Reference-counted media descriptor (`libvlc_media_t`).
#[derive(Debug, Clone)]
pub struct MediaItem(Arc<MediaItemInner>);

impl PartialEq for MediaItem {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for MediaItem {}

impl MediaItem {
    /// Creates a new media item with the given MRL/location.
    pub fn new(mrl: impl Into<String>) -> Self {
        Self(Arc::new(MediaItemInner {
            id: NEXT_MEDIA_ID.fetch_add(1, Ordering::Relaxed),
            mrl: mrl.into(),
            duration: VLC_TICK_INVALID,
            meta: Mutex::new(VlcMeta::new()),
            subitems: Mutex::new(None),
        }))
    }

    /// Creates a new media item with an explicit duration in ticks.
    pub fn with_duration(mrl: impl Into<String>, duration: VlcTick) -> Self {
        Self(Arc::new(MediaItemInner {
            id: NEXT_MEDIA_ID.fetch_add(1, Ordering::Relaxed),
            mrl: mrl.into(),
            duration,
            meta: Mutex::new(VlcMeta::new()),
            subitems: Mutex::new(None),
        }))
    }

    /// Unique runtime identifier for this media instance.
    pub fn id(&self) -> u64 {
        self.0.id
    }

    /// Media resource locator.
    pub fn mrl(&self) -> &str {
        &self.0.mrl
    }

    /// Media duration in `VlcTick` (`VLC_TICK_INVALID` if unknown).
    pub fn duration(&self) -> VlcTick {
        self.0.duration
    }

    /// Sets a metadata key/value pair on this media item.
    pub fn set_meta(&self, key: impl Into<String>, val: impl Into<String>) {
        if let Ok(mut meta) = self.0.meta.lock() {
            meta.set(key, val);
        }
    }

    /// Reads a metadata value by key.
    pub fn get_meta(&self, key: &str) -> Option<String> {
        self.0
            .meta
            .lock()
            .ok()
            .and_then(|meta| meta.get(key).map(ToOwned::to_owned))
    }

    /// Returns the attached subitems list, if any (`libvlc_media_subitems`).
    pub fn subitems(&self) -> Option<MediaList> {
        self.0.subitems.lock().ok().and_then(|guard| guard.clone())
    }

    /// Replaces the subitems list attached to this media item.
    pub fn set_subitems(&self, subitems: Option<MediaList>) {
        if let Ok(mut guard) = self.0.subitems.lock() {
            *guard = subitems;
        }
    }

    /// Returns the existing subitems list or initializes an empty one.
    pub fn ensure_subitems(&self) -> MediaList {
        if let Ok(mut guard) = self.0.subitems.lock() {
            if let Some(existing) = guard.as_ref() {
                return existing.clone();
            }
            let created = MediaList::new();
            *guard = Some(created.clone());
            return created;
        }
        MediaList::new()
    }
}

/// Thread-safe hierarchical list of media items (`libvlc_media_list_t`).
#[derive(Debug, Clone, Default)]
pub struct MediaList {
    items: Arc<Mutex<Vec<MediaItem>>>,
}

impl MediaList {
    /// Creates an empty media list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a media list pre-populated with `items`.
    pub fn from_items(items: Vec<MediaItem>) -> Self {
        Self {
            items: Arc::new(Mutex::new(items)),
        }
    }

    /// Returns the number of direct items in this list (`libvlc_media_list_count`).
    pub fn count(&self) -> usize {
        self.items.lock().map(|g| g.len()).unwrap_or(0)
    }

    /// Returns `true` if the list contains no direct items.
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// Appends a media item to the end of the list.
    pub fn add_media(&self, item: MediaItem) {
        if let Ok(mut guard) = self.items.lock() {
            guard.push(item);
        }
    }

    /// Inserts a media item at `index`, clamping to `len` if needed.
    pub fn insert_media(&self, item: MediaItem, index: usize) {
        if let Ok(mut guard) = self.items.lock() {
            let idx = index.min(guard.len());
            guard.insert(idx, item);
        }
    }

    /// Removes and returns the item at `index`, if present.
    pub fn remove_index(&self, index: usize) -> Option<MediaItem> {
        self.items.lock().ok().and_then(|mut guard| {
            if index < guard.len() {
                Some(guard.remove(index))
            } else {
                None
            }
        })
    }

    /// Removes all items from this list.
    pub fn clear(&self) {
        if let Ok(mut guard) = self.items.lock() {
            guard.clear();
        }
    }

    /// Returns the item at `index` (`libvlc_media_list_item_at_index`).
    pub fn item_at_index(&self, index: usize) -> Option<MediaItem> {
        self.items
            .lock()
            .ok()
            .and_then(|guard| guard.get(index).cloned())
    }

    /// Returns a snapshot of the direct items in this list.
    fn items_snapshot(&self) -> Vec<MediaItem> {
        self.items
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    /// Finds the tree path of `searched` within `self` (`libvlc_media_list_path_of_item`).
    pub fn path_of_item(&self, searched: &MediaItem) -> Option<MediaListPath> {
        let root_path = MediaListPath::empty();
        get_path_rec(&root_path, self, searched)
    }

    /// Resolves the item at `path` (`libvlc_media_list_item_at_path`).
    pub fn item_at_path(&self, path: &MediaListPath) -> Option<MediaItem> {
        let indices = path.as_slice();
        if indices.is_empty() {
            return None;
        }
        let mut current_list = self.clone();
        for (i, &idx) in indices.iter().enumerate() {
            let item = current_list.item_at_index(idx)?;
            if i + 1 == indices.len() {
                return Some(item);
            }
            current_list = item.subitems()?;
        }
        None
    }

    /// Resolves the parent list containing the item at `path` (`libvlc_media_list_parentlist_at_path`).
    pub fn parentlist_at_path(&self, path: &MediaListPath) -> Option<MediaList> {
        let indices = path.as_slice();
        if indices.is_empty() {
            return None;
        }
        let mut current_list = self.clone();
        for (i, &idx) in indices.iter().enumerate() {
            if i + 1 == indices.len() {
                return Some(current_list);
            }
            let item = current_list.item_at_index(idx)?;
            current_list = item.subitems()?;
        }
        None
    }

    /// Resolves the subitems list of the item at `path` (`libvlc_media_list_sublist_at_path`).
    pub fn sublist_at_path(&self, path: &MediaListPath) -> Option<MediaList> {
        self.item_at_path(path).and_then(|item| item.subitems())
    }
}

fn get_path_rec(
    prefix: &MediaListPath,
    current_list: &MediaList,
    searched: &MediaItem,
) -> Option<MediaListPath> {
    let items = current_list.items_snapshot();
    for (i, item) in items.iter().enumerate() {
        if item == searched {
            return Some(prefix.copy_by_appending(i));
        }
        if let Some(subitems) = item.subitems() {
            let next_prefix = prefix.copy_by_appending(i);
            if let Some(found) = get_path_rec(&next_prefix, &subitems, searched) {
                return Some(found);
            }
        }
    }
    None
}

/// Callback hooks invoked by `MediaPlayer` (`libvlc_media_player_cbs`).
#[derive(Default)]
pub struct MediaPlayerCallbacks {
    pub on_current_media_changed: Option<Arc<dyn Fn(Option<MediaItem>) + Send + Sync>>,
    pub on_media_subitems_changed: Option<Arc<dyn Fn(Option<MediaItem>) + Send + Sync>>,
    pub on_state_changed: Option<Arc<dyn Fn(LibvlcState) + Send + Sync>>,
}

impl fmt::Debug for MediaPlayerCallbacks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MediaPlayerCallbacks")
            .field(
                "on_current_media_changed",
                &self.on_current_media_changed.is_some(),
            )
            .field(
                "on_media_subitems_changed",
                &self.on_media_subitems_changed.is_some(),
            )
            .field("on_state_changed", &self.on_state_changed.is_some())
            .finish()
    }
}

/// Internal listener trait mirroring `vlc_player_cbs`.
trait InternalPlayerListener: Send + Sync {
    fn on_current_media_changed(&self, new_media: Option<MediaItem>);
    fn on_media_subitems_changed(&self, media: Option<MediaItem>);
}

struct RegisteredListener {
    id: u64,
    listener: Weak<dyn InternalPlayerListener>,
}

#[derive(Debug)]
struct MediaPlayerState {
    current_media: Option<MediaItem>,
    next_media: Option<MediaItem>,
    state: LibvlcState,
    user_cbs: MediaPlayerCallbacks,
}

/// Underlying media player (`libvlc_media_player_t`).
#[derive(Clone)]
pub struct MediaPlayer {
    inner: Arc<MediaPlayerInner>,
}

struct MediaPlayerInner {
    state: Mutex<MediaPlayerState>,
    listeners: Mutex<Vec<RegisteredListener>>,
}

impl fmt::Debug for MediaPlayer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let guard = self.inner.state.lock();
        match guard {
            Ok(s) => f
                .debug_struct("MediaPlayer")
                .field("state", &s.state)
                .field("has_current_media", &s.current_media.is_some())
                .field("has_next_media", &s.next_media.is_some())
                .finish(),
            Err(_) => f.debug_struct("MediaPlayer").finish(),
        }
    }
}

impl Default for MediaPlayer {
    fn default() -> Self {
        Self::new(MediaPlayerCallbacks::default())
    }
}

impl MediaPlayer {
    /// Creates a new `MediaPlayer` with optional external callbacks.
    pub fn new(user_cbs: MediaPlayerCallbacks) -> Self {
        Self {
            inner: Arc::new(MediaPlayerInner {
                state: Mutex::new(MediaPlayerState {
                    current_media: None,
                    next_media: None,
                    state: LibvlcState::NothingSpecial,
                    user_cbs,
                }),
                listeners: Mutex::new(Vec::new()),
            }),
        }
    }

    fn add_internal_listener(&self, listener: Weak<dyn InternalPlayerListener>) -> u64 {
        let id = NEXT_LISTENER_ID.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut guard) = self.inner.listeners.lock() {
            guard.push(RegisteredListener { id, listener });
        }
        id
    }

    fn remove_internal_listener(&self, id: u64) {
        if let Ok(mut guard) = self.inner.listeners.lock() {
            guard.retain(|entry| entry.id != id);
        }
    }

    fn snapshot_internal_listeners(&self) -> Vec<Arc<dyn InternalPlayerListener>> {
        let mut active = Vec::new();
        if let Ok(mut guard) = self.inner.listeners.lock() {
            guard.retain(|entry| {
                if let Some(strong) = entry.listener.upgrade() {
                    active.push(strong);
                    true
                } else {
                    false
                }
            });
        }
        active
    }

    fn notify_current_media_changed(&self, media: Option<MediaItem>) {
        let user_cb = self
            .inner
            .state
            .lock()
            .ok()
            .and_then(|s| s.user_cbs.on_current_media_changed.clone());
        for listener in self.snapshot_internal_listeners() {
            listener.on_current_media_changed(media.clone());
        }
        if let Some(cb) = user_cb {
            cb(media);
        }
    }

    fn notify_state_changed(&self, new_state: LibvlcState) {
        let user_cb = self
            .inner
            .state
            .lock()
            .ok()
            .and_then(|s| s.user_cbs.on_state_changed.clone());
        if let Some(cb) = user_cb {
            cb(new_state);
        }
    }

    /// Notifies listeners that subitems of `media` changed (`on_media_subitems_changed`).
    pub fn notify_subitems_changed(&self, media: Option<MediaItem>) {
        let user_cb = self
            .inner
            .state
            .lock()
            .ok()
            .and_then(|s| s.user_cbs.on_media_subitems_changed.clone());
        for listener in self.snapshot_internal_listeners() {
            listener.on_media_subitems_changed(media.clone());
        }
        if let Some(cb) = user_cb {
            cb(media);
        }
    }

    /// Sets the current media (`libvlc_media_player_set_media`).
    pub fn set_media(&self, media: Option<MediaItem>) {
        if let Ok(mut guard) = self.inner.state.lock() {
            guard.current_media = media.clone();
            guard.next_media = None;
        }
        self.notify_current_media_changed(media);
    }

    /// Returns the current media (`libvlc_media_player_get_media`).
    pub fn media(&self) -> Option<MediaItem> {
        self.inner
            .state
            .lock()
            .ok()
            .and_then(|s| s.current_media.clone())
    }

    /// Queues the next media for gapless transition (`libvlc_media_player_set_next_media`).
    pub fn set_next_media(&self, media: Option<MediaItem>) {
        if let Ok(mut guard) = self.inner.state.lock() {
            guard.next_media = media;
        }
    }

    /// Returns the queued next media, if any.
    pub fn next_media(&self) -> Option<MediaItem> {
        self.inner
            .state
            .lock()
            .ok()
            .and_then(|s| s.next_media.clone())
    }

    /// Starts or resumes playback (`libvlc_media_player_play`).
    pub fn play(&self) {
        let changed = if let Ok(mut guard) = self.inner.state.lock() {
            if guard.current_media.is_some() {
                guard.state = LibvlcState::Playing;
                Some(LibvlcState::Playing)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(st) = changed {
            self.notify_state_changed(st);
        }
    }

    /// Toggles pause/resume (`libvlc_media_player_pause`).
    pub fn pause(&self) {
        let changed = if let Ok(mut guard) = self.inner.state.lock() {
            match guard.state {
                LibvlcState::Playing | LibvlcState::Opening | LibvlcState::Buffering => {
                    guard.state = LibvlcState::Paused;
                    Some(LibvlcState::Paused)
                }
                LibvlcState::Paused => {
                    guard.state = LibvlcState::Playing;
                    Some(LibvlcState::Playing)
                }
                _ => None,
            }
        } else {
            None
        };
        if let Some(st) = changed {
            self.notify_state_changed(st);
        }
    }

    /// Explicitly pauses (`do_pause != false`) or resumes (`do_pause == false`) (`libvlc_media_player_set_pause`).
    pub fn set_pause(&self, do_pause: bool) {
        let changed = if let Ok(mut guard) = self.inner.state.lock() {
            if do_pause {
                if guard.state == LibvlcState::Playing
                    || guard.state == LibvlcState::Opening
                    || guard.state == LibvlcState::Buffering
                {
                    guard.state = LibvlcState::Paused;
                    Some(LibvlcState::Paused)
                } else {
                    None
                }
            } else if guard.state == LibvlcState::Paused {
                guard.state = LibvlcState::Playing;
                Some(LibvlcState::Playing)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(st) = changed {
            self.notify_state_changed(st);
        }
    }

    /// Stops playback asynchronously (`libvlc_media_player_stop_async`).
    pub fn stop_async(&self) {
        if let Ok(mut guard) = self.inner.state.lock() {
            guard.state = LibvlcState::Stopped;
            guard.next_media = None;
        }
        self.notify_state_changed(LibvlcState::Stopped);
    }

    /// Returns current playback state (`libvlc_media_player_get_state`).
    pub fn state(&self) -> LibvlcState {
        self.inner
            .state
            .lock()
            .map(|s| s.state)
            .unwrap_or(LibvlcState::Error)
    }

    /// Returns `true` if the player is opening or playing (`libvlc_media_player_is_playing`).
    pub fn is_playing(&self) -> bool {
        let st = self.state();
        st == LibvlcState::Opening || st == LibvlcState::Playing
    }

    /// Simulates natural end-of-item transition to the queued `next_media`,
    /// or `Stopped` if no next media is queued.
    ///
    /// Returns the newly playing `MediaItem`, if any.
    pub fn advance_to_next_media(&self) -> Option<MediaItem> {
        let next = if let Ok(mut guard) = self.inner.state.lock() {
            let next = guard.next_media.take();
            guard.current_media = next.clone();
            if next.is_some() {
                guard.state = LibvlcState::Playing;
            } else {
                guard.state = LibvlcState::Stopped;
            }
            next
        } else {
            None
        };

        if let Some(ref item) = next {
            self.notify_current_media_changed(Some(item.clone()));
            self.notify_state_changed(LibvlcState::Playing);
        } else {
            self.notify_current_media_changed(None);
            self.notify_state_changed(LibvlcState::Stopped);
        }
        next
    }
}

#[derive(Debug, Default)]
struct MlpState {
    dead: bool,
    current_playing_item_path: Option<MediaListPath>,
    mlist: Option<MediaList>,
    playback_mode: LibvlcPlaybackMode,
}

impl MlpState {
    /// Computes the path to the next item in the media list tree (`get_next_path`).
    fn get_next_path(&self, b_loop: bool) -> Option<MediaListPath> {
        let mlist = self.mlist.as_ref()?;
        let Some(current_path) = self.current_playing_item_path.as_ref() else {
            if mlist.is_empty() {
                return None;
            }
            return Some(MediaListPath::with_root_index(0));
        };

        // If item has/gained a non-empty sublist, descend into its first item.
        if let Some(sublist) = mlist.sublist_at_path(current_path) {
            if !sublist.is_empty() {
                return Some(current_path.copy_by_appending(0));
            }
        }

        let mut depth = current_path.depth();
        let mut parent = mlist.parentlist_at_path(current_path)?;
        if depth < 1 {
            return None;
        }

        let mut indices = current_path.as_slice().to_vec();
        indices[depth - 1] += 1;

        while indices[depth - 1] >= parent.count() {
            depth -= 1;
            if depth == 0 {
                if b_loop {
                    return Some(MediaListPath::with_root_index(0));
                }
                return None;
            }
            indices.truncate(depth);
            indices[depth - 1] += 1;
            parent = mlist.parentlist_at_path(&MediaListPath::from_indices(&indices))?;
        }

        Some(MediaListPath::from_indices(&indices))
    }

    /// Returns the path of the last descendant of `current_item` (`find_last_item`).
    fn find_last_item(mlist: &MediaList, mut current_item: MediaListPath) -> MediaListPath {
        while let Some(sublist) = mlist.sublist_at_path(&current_item) {
            let count = sublist.count();
            if count == 0 {
                break;
            }
            current_item = current_item.copy_by_appending(count - 1);
        }
        current_item
    }

    /// Computes the path to the preceding item in the media list tree (`get_previous_path`).
    fn get_previous_path(&self, b_loop: bool) -> Option<MediaListPath> {
        let mlist = self.mlist.as_ref()?;
        let Some(current_path) = self.current_playing_item_path.as_ref() else {
            if mlist.is_empty() {
                return None;
            }
            return Some(MediaListPath::with_root_index(0));
        };

        let depth = current_path.depth();
        if depth < 1 {
            return None;
        }
        let parent = mlist.parentlist_at_path(current_path)?;

        let mut indices = current_path.as_slice().to_vec();
        if indices[depth - 1] == 0 {
            let new_depth = depth - 1;
            if new_depth == 0 {
                if b_loop {
                    let count = parent.count();
                    if count == 0 {
                        return None;
                    }
                    let last_root = MediaListPath::with_root_index(count - 1);
                    return Some(Self::find_last_item(mlist, last_root));
                }
                return None;
            }
            // Moving backward from the start of a sublist to its parent item.
            indices.truncate(new_depth);
            return Some(MediaListPath::from_indices(&indices));
        }

        indices[depth - 1] -= 1;
        let prev = MediaListPath::from_indices(&indices);
        Some(Self::find_last_item(mlist, prev))
    }

    /// Updates `current_playing_item_path` and resolves the media item at `path`
    /// (`set_current_playing_item`).
    fn set_current_playing_item(&mut self, path: Option<MediaListPath>) -> Option<MediaItem> {
        self.current_playing_item_path = path;
        let mlist = self.mlist.as_ref()?;
        let path_ref = self.current_playing_item_path.as_ref()?;
        mlist.item_at_path(path_ref)
    }

    /// Finds the next media item according to `playback_mode` (`find_next_media_locked`).
    fn find_next_media_locked(&self) -> Option<MediaItem> {
        let mlist = self.mlist.as_ref()?;
        let path = if self.playback_mode != LibvlcPlaybackMode::Repeat {
            let b_loop = self.playback_mode == LibvlcPlaybackMode::Loop;
            self.get_next_path(b_loop)
        } else {
            self.current_playing_item_path.clone()
        };
        path.and_then(|p| mlist.item_at_path(&p))
    }

    /// Appends media following `current_playing_item_path` until the end of the list
    /// or `stop_path` (`append_next_media_locked`).
    fn append_next_media_locked(
        &mut self,
        following: &mut Vec<MediaItem>,
        stop_path: Option<&MediaListPath>,
    ) {
        loop {
            let path = self.get_next_path(false);
            self.current_playing_item_path = path.clone();

            match (&path, stop_path) {
                (None, _) => return,
                (Some(p), Some(stop)) if p == stop => return,
                _ => {}
            }

            if let (Some(mlist), Some(p)) = (self.mlist.as_ref(), path.as_ref()) {
                if let Some(md) = mlist.item_at_path(p) {
                    following.push(md);
                }
            }
        }
    }

    /// Collects all media that would play after `current_playing_item_path` in playback order,
    /// wrapping around in loop mode (`get_following_media_locked`).
    fn get_following_media_locked(&mut self) -> Vec<MediaItem> {
        let mut following = Vec::new();
        let current = self.current_playing_item_path.clone();

        self.append_next_media_locked(&mut following, None);

        if self.playback_mode == LibvlcPlaybackMode::Loop {
            self.current_playing_item_path = None;
            self.append_next_media_locked(&mut following, current.as_ref());
        }

        self.current_playing_item_path = current;
        following
    }
}

struct MlpInner {
    state: Mutex<MlpState>,
    player: MediaPlayer,
    listener_id: Mutex<Option<u64>>,
}

impl InternalPlayerListener for MlpInner {
    fn on_current_media_changed(&self, new_media: Option<MediaItem>) {
        let next_md = if let Ok(mut state) = self.state.lock() {
            if state.dead {
                return;
            }
            let path = match (state.mlist.as_ref(), new_media.as_ref()) {
                (Some(mlist), Some(md)) => mlist.path_of_item(md),
                _ => None,
            };
            state.current_playing_item_path = path;
            state.find_next_media_locked()
        } else {
            return;
        };

        self.player.set_next_media(next_md);
    }

    fn on_media_subitems_changed(&self, media: Option<MediaItem>) {
        self.on_current_media_changed(media);
    }
}

/// Playlist player built on top of `MediaList` and `MediaPlayer`
/// (`libvlc_media_list_player_t`).
#[derive(Clone)]
pub struct MediaListPlayer {
    inner: Arc<MlpInner>,
}

impl fmt::Debug for MediaListPlayer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let guard = self.inner.state.lock();
        match guard {
            Ok(s) => f
                .debug_struct("MediaListPlayer")
                .field("playback_mode", &s.playback_mode)
                .field("current_playing_item_path", &s.current_playing_item_path)
                .field("has_media_list", &s.mlist.is_some())
                .finish(),
            Err(_) => f.debug_struct("MediaListPlayer").finish(),
        }
    }
}

impl Drop for MlpInner {
    fn drop(&mut self) {
        if let Ok(mut id_guard) = self.listener_id.lock() {
            if let Some(id) = id_guard.take() {
                self.player.remove_internal_listener(id);
            }
        }
    }
}

impl Default for MediaListPlayer {
    fn default() -> Self {
        Self::new()
    }
}

enum SetListAction {
    None,
    Stop,
    SetNext(Option<MediaItem>),
    SwitchToFollower(MediaItem),
}

impl MediaListPlayer {
    /// Creates a new `MediaListPlayer` with default callbacks (`libvlc_media_list_player_new`).
    pub fn new() -> Self {
        Self::with_callbacks(MediaPlayerCallbacks::default())
    }

    /// Creates a new `MediaListPlayer` with custom `MediaPlayerCallbacks`.
    pub fn with_callbacks(cbs: MediaPlayerCallbacks) -> Self {
        let player = MediaPlayer::new(cbs);
        let inner = Arc::new(MlpInner {
            state: Mutex::new(MlpState::default()),
            player: player.clone(),
            listener_id: Mutex::new(None),
        });
        let listener_obj: Arc<dyn InternalPlayerListener> = Arc::clone(&inner) as _;
        let weak = Arc::downgrade(&listener_obj);
        let listener_id = player.add_internal_listener(weak);
        if let Ok(mut id_guard) = inner.listener_id.lock() {
            *id_guard = Some(listener_id);
        }
        Self { inner }
    }

    /// Marks the player as dead and detaches its internal listener (`libvlc_media_list_player_release` semantics).
    pub fn release(&self) {
        if let Ok(mut state) = self.inner.state.lock() {
            state.dead = true;
            state.current_playing_item_path = None;
        }
        if let Ok(mut id_guard) = self.inner.listener_id.lock() {
            if let Some(id) = id_guard.take() {
                self.inner.player.remove_internal_listener(id);
            }
        }
    }

    /// Returns the underlying `MediaPlayer` (`libvlc_media_list_player_get_media_player`).
    pub fn media_player(&self) -> MediaPlayer {
        self.inner.player.clone()
    }

    /// Returns the currently associated `MediaList`, if any.
    pub fn media_list(&self) -> Option<MediaList> {
        self.inner
            .state
            .lock()
            .ok()
            .and_then(|s| s.mlist.clone())
    }

    /// Returns a copy of the current playing item's tree path, if any.
    pub fn current_playing_item_path(&self) -> Option<MediaListPath> {
        self.inner
            .state
            .lock()
            .ok()
            .and_then(|s| s.current_playing_item_path.clone())
    }

    /// Sets the media list associated with this player (`libvlc_media_list_player_set_media_list`).
    ///
    /// If the currently playing media is present in `new_list`, it keeps playing and
    /// the queued next media is updated for `new_list`. Otherwise, playback switches to
    /// the first surviving follower from the previous list, or stops if none exist.
    pub fn set_media_list(&self, new_list: MediaList) {
        let has_current_path = self
            .inner
            .state
            .lock()
            .map(|s| s.current_playing_item_path.is_some())
            .unwrap_or(false);

        let current_media = if has_current_path {
            self.inner.player.media()
        } else {
            None
        };

        let action = if let Ok(mut state) = self.inner.state.lock() {
            let following = if let Some(ref curr) = current_media {
                if new_list.path_of_item(curr).is_none() && state.mlist.is_some() {
                    state.get_following_media_locked()
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            };

            state.mlist = Some(new_list.clone());

            if let Some(ref curr) = current_media {
                let mut path = new_list.path_of_item(curr);
                let mut follower: Option<MediaItem> = None;

                if path.is_none() {
                    for candidate in &following {
                        if let Some(found_path) = new_list.path_of_item(candidate) {
                            follower = Some(candidate.clone());
                            path = Some(found_path);
                            break;
                        }
                    }
                }

                state.current_playing_item_path = path.clone();

                if path.is_none() {
                    SetListAction::Stop
                } else if let Some(next_item) = follower {
                    SetListAction::SwitchToFollower(next_item)
                } else {
                    let next_md = state.find_next_media_locked();
                    SetListAction::SetNext(next_md)
                }
            } else {
                SetListAction::None
            }
        } else {
            SetListAction::None
        };

        match action {
            SetListAction::None => {}
            SetListAction::Stop => self.stop_async(),
            SetListAction::SetNext(md) => self.inner.player.set_next_media(md),
            SetListAction::SwitchToFollower(follower) => {
                let was_playing = self.inner.player.is_playing();
                self.inner.player.set_media(Some(follower));
                if was_playing {
                    self.inner.player.play();
                }
            }
        }
    }

    /// Plays the media list (`libvlc_media_list_player_play`).
    ///
    /// If no item is currently selected, advances from the start via
    /// `set_relative_playlist_position_and_play(true)`.
    pub fn play(&self) -> VlcResult<()> {
        let has_current = self
            .inner
            .state
            .lock()
            .map(|s| s.current_playing_item_path.is_some())
            .unwrap_or(false);

        if !has_current {
            return self.set_relative_playlist_position_and_play(true);
        }
        self.inner.player.play();
        Ok(())
    }

    /// Toggles pause (`libvlc_media_list_player_pause`).
    pub fn pause(&self) {
        self.inner.player.pause();
    }

    /// Pauses (`do_pause == true`) or resumes (`do_pause == false`) (`libvlc_media_list_player_set_pause`).
    pub fn set_pause(&self, do_pause: bool) {
        self.inner.player.set_pause(do_pause);
    }

    /// Returns `true` if currently opening or playing (`libvlc_media_list_player_is_playing`).
    pub fn is_playing(&self) -> bool {
        let state = self.state();
        state == LibvlcState::Opening || state == LibvlcState::Playing
    }

    /// Returns current playback state (`libvlc_media_list_player_get_state`).
    pub fn state(&self) -> LibvlcState {
        self.inner.player.state()
    }

    /// Plays the root-level item at `index` (`libvlc_media_list_player_play_item_at_index`).
    pub fn play_item_at_index(&self, index: usize) -> VlcResult<()> {
        let new_media = if let Ok(mut state) = self.inner.state.lock() {
            let path = MediaListPath::with_root_index(index);
            state.set_current_playing_item(Some(path))
        } else {
            return Err(VlcError::Generic("failed to lock media list player".into()));
        };

        self.inner.player.set_media(new_media.clone());
        self.inner.player.play();

        if new_media.is_some() {
            Ok(())
        } else {
            Err(VlcError::NotFound(format!(
                "no media item at root index {index}"
            )))
        }
    }

    /// Plays a specific `MediaItem` belonging to the list (`libvlc_media_list_player_play_item`).
    pub fn play_item(&self, item: &MediaItem) -> VlcResult<()> {
        let new_media = if let Ok(mut state) = self.inner.state.lock() {
            let mlist = state
                .mlist
                .as_ref()
                .ok_or_else(|| VlcError::NoObj)?
                .clone();
            let path = mlist
                .path_of_item(item)
                .ok_or_else(|| VlcError::NotFound("Item not found in media list".into()))?;
            state.set_current_playing_item(Some(path))
        } else {
            return Err(VlcError::Generic("failed to lock media list player".into()));
        };

        self.inner.player.set_media(new_media.clone());
        self.inner.player.play();

        if new_media.is_some() {
            Ok(())
        } else {
            Err(VlcError::NotFound("Item not found in media list".into()))
        }
    }

    /// Stops playback asynchronously and clears the current path (`libvlc_media_list_player_stop_async`).
    pub fn stop_async(&self) {
        self.inner.player.stop_async();
        if let Ok(mut state) = self.inner.state.lock() {
            state.current_playing_item_path = None;
        }
    }

    fn set_relative_playlist_position_and_play(&self, next: bool) -> VlcResult<()> {
        let new_media = if let Ok(mut state) = self.inner.state.lock() {
            if state.mlist.is_none() {
                return Err(VlcError::NoObj);
            }
            let path = if state.playback_mode != LibvlcPlaybackMode::Repeat {
                let b_loop = state.playback_mode == LibvlcPlaybackMode::Loop;
                if next {
                    state.get_next_path(b_loop)
                } else {
                    state.get_previous_path(b_loop)
                }
            } else {
                state.current_playing_item_path.clone()
            };
            let Some(path) = path else {
                return Err(VlcError::Eof);
            };
            state.set_current_playing_item(Some(path))
        } else {
            return Err(VlcError::Generic("failed to lock media list player".into()));
        };

        let Some(media) = new_media else {
            return Err(VlcError::Eof);
        };

        self.inner.player.set_media(Some(media));
        self.inner.player.play();
        Ok(())
    }

    /// Plays the next item in the media list (`libvlc_media_list_player_next`).
    pub fn next(&self) -> VlcResult<()> {
        self.set_relative_playlist_position_and_play(true)
    }

    /// Plays the previous item in the media list (`libvlc_media_list_player_previous`).
    pub fn previous(&self) -> VlcResult<()> {
        self.set_relative_playlist_position_and_play(false)
    }

    /// Sets the playlist playback mode (`libvlc_media_list_player_set_playback_mode`).
    pub fn set_playback_mode(&self, mode: LibvlcPlaybackMode) {
        if let Ok(mut state) = self.inner.state.lock() {
            state.playback_mode = mode;
        }
        // Keep queued next_media in sync when mode changes mid-playback.
        let next_md = self
            .inner
            .state
            .lock()
            .ok()
            .and_then(|s| s.find_next_media_locked());
        if self.inner.player.media().is_some() {
            self.inner.player.set_next_media(next_md);
        }
    }

    /// Returns the active playlist playback mode.
    pub fn playback_mode(&self) -> LibvlcPlaybackMode {
        self.inner
            .state
            .lock()
            .map(|s| s.playback_mode)
            .unwrap_or(LibvlcPlaybackMode::Default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_nested_list() -> (MediaList, Vec<MediaItem>) {
        // Tree:
        // [0] A -> [0,0] A1 -> [0,0,0] A1a
        //       -> [0,1] A2
        // [1] B
        // [2] C -> [2,0] C1
        let a = MediaItem::new("file:///a.mp4");
        let a1 = MediaItem::new("file:///a1.mp4");
        let a1a = MediaItem::new("file:///a1a.mp4");
        let a2 = MediaItem::new("file:///a2.mp4");
        let b = MediaItem::new("file:///b.mp4");
        let c = MediaItem::new("file:///c.mp4");
        let c1 = MediaItem::new("file:///c1.mp4");

        a1.set_subitems(Some(MediaList::from_items(vec![a1a.clone()])));
        a.set_subitems(Some(MediaList::from_items(vec![a1.clone(), a2.clone()])));
        c.set_subitems(Some(MediaList::from_items(vec![c1.clone()])));

        let root = MediaList::from_items(vec![a.clone(), b.clone(), c.clone()]);
        (root, vec![a, a1, a1a, a2, b, c, c1])
    }

    #[test]
    fn test_tree_traversal_default_and_loop_next_previous() {
        let (list, items) = build_nested_list();
        let mlp = MediaListPlayer::new();
        mlp.set_media_list(list);

        let expected_mrls = [
            "file:///a.mp4",
            "file:///a1.mp4",
            "file:///a1a.mp4",
            "file:///a2.mp4",
            "file:///b.mp4",
            "file:///c.mp4",
            "file:///c1.mp4",
        ];

        for expected in expected_mrls {
            assert!(mlp.next().is_ok());
            assert_eq!(mlp.media_player().media().unwrap().mrl(), expected);
        }

        // End of list in Default mode returns Eof.
        assert_eq!(mlp.next(), Err(VlcError::Eof));

        // Walk backward from C1 back to A.
        for expected in expected_mrls.iter().rev().skip(1) {
            assert!(mlp.previous().is_ok());
            assert_eq!(mlp.media_player().media().unwrap().mrl(), *expected);
        }
        // Beginning of list in Default mode returns Eof on previous.
        assert_eq!(mlp.previous(), Err(VlcError::Eof));

        // Switch to Loop mode: previous from A wraps to deepest last descendant C1.
        mlp.set_playback_mode(LibvlcPlaybackMode::Loop);
        assert!(mlp.previous().is_ok());
        assert_eq!(mlp.media_player().media().as_ref(), Some(&items[6]));
        assert_eq!(
            mlp.current_playing_item_path(),
            Some(MediaListPath::from_indices(&[2, 0]))
        );

        // Next from C1 wraps to root [0] (A).
        assert!(mlp.next().is_ok());
        assert_eq!(mlp.media_player().media().as_ref(), Some(&items[0]));
        assert_eq!(
            mlp.current_playing_item_path(),
            Some(MediaListPath::with_root_index(0))
        );
    }

    #[test]
    fn test_repeat_mode_and_play_item_lookup() {
        let m1 = MediaItem::new("file:///1.mp4");
        let m2 = MediaItem::new("file:///2.mp4");
        let outsider = MediaItem::new("file:///outside.mp4");
        let list = MediaList::from_items(vec![m1.clone(), m2.clone()]);

        let mlp = MediaListPlayer::new();
        mlp.set_media_list(list);

        assert!(mlp.play_item_at_index(1).is_ok());
        assert_eq!(mlp.media_player().media().as_ref(), Some(&m2));
        assert!(mlp.is_playing());

        // Repeat mode keeps playing m2 on next/previous and queues m2 as next_media.
        mlp.set_playback_mode(LibvlcPlaybackMode::Repeat);
        assert_eq!(mlp.media_player().next_media().as_ref(), Some(&m2));
        assert!(mlp.next().is_ok());
        assert_eq!(mlp.media_player().media().as_ref(), Some(&m2));
        assert!(mlp.previous().is_ok());
        assert_eq!(mlp.media_player().media().as_ref(), Some(&m2));

        // Playing an item not in the list returns NotFound and leaves m2 intact.
        assert!(matches!(mlp.play_item(&outsider), Err(VlcError::NotFound(_))));
        assert_eq!(mlp.media_player().media().as_ref(), Some(&m2));

        // Out-of-bounds index returns NotFound.
        assert!(matches!(
            mlp.play_item_at_index(99),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn test_set_media_list_preserves_or_follows_next_item() {
        let m1 = MediaItem::new("file:///1.mp4");
        let m2 = MediaItem::new("file:///2.mp4");
        let m3 = MediaItem::new("file:///3.mp4");
        let m4 = MediaItem::new("file:///4.mp4");

        let mlp = MediaListPlayer::new();
        mlp.set_media_list(MediaList::from_items(vec![
            m1.clone(),
            m2.clone(),
            m3.clone(),
        ]));
        mlp.play_item(&m1).unwrap();
        assert_eq!(mlp.media_player().next_media().as_ref(), Some(&m2));

        // Branch 1: current media stays in new list -> keeps playing, next_media updates to m3.
        mlp.set_media_list(MediaList::from_items(vec![
            m4.clone(),
            m1.clone(),
            m3.clone(),
        ]));
        assert_eq!(mlp.media_player().media().as_ref(), Some(&m1));
        assert_eq!(
            mlp.current_playing_item_path(),
            Some(MediaListPath::with_root_index(1))
        );
        assert_eq!(mlp.media_player().next_media().as_ref(), Some(&m3));

        // Branch 2: current media removed, but follower m3 survives -> switches to m3 and keeps playing.
        mlp.set_media_list(MediaList::from_items(vec![m3.clone(), m4.clone()]));
        assert_eq!(mlp.media_player().media().as_ref(), Some(&m3));
        assert_eq!(
            mlp.current_playing_item_path(),
            Some(MediaListPath::with_root_index(0))
        );
        assert!(mlp.is_playing());
        assert_eq!(mlp.media_player().next_media().as_ref(), Some(&m4));

        // Branch 3: neither current media nor any follower survives -> stops playback.
        mlp.set_media_list(MediaList::from_items(vec![m1.clone()]));
        assert_eq!(mlp.state(), LibvlcState::Stopped);
        assert_eq!(mlp.current_playing_item_path(), None);
    }

    #[test]
    fn test_gapless_media_changed_and_subitems_changed_listener() {
        let m1 = MediaItem::new("file:///1.mp4");
        let m1_sub = MediaItem::new("file:///1_sub.mp4");
        let m2 = MediaItem::new("file:///2.mp4");

        let mlp = MediaListPlayer::new();
        mlp.set_media_list(MediaList::from_items(vec![m1.clone(), m2.clone()]));
        mlp.play().unwrap();
        assert_eq!(mlp.media_player().media().as_ref(), Some(&m1));
        assert_eq!(mlp.media_player().next_media().as_ref(), Some(&m2));

        // Dynamically attach subitems to m1 and notify subitems_changed: next_media becomes m1_sub.
        m1.set_subitems(Some(MediaList::from_items(vec![m1_sub.clone()])));
        mlp.media_player().notify_subitems_changed(Some(m1.clone()));
        assert_eq!(mlp.media_player().next_media().as_ref(), Some(&m1_sub));

        // Advancing to next media updates current path to [0, 0] and queues m2.
        let advanced = mlp.media_player().advance_to_next_media();
        assert_eq!(advanced.as_ref(), Some(&m1_sub));
        assert_eq!(
            mlp.current_playing_item_path(),
            Some(MediaListPath::from_indices(&[0, 0]))
        );
        assert_eq!(mlp.media_player().next_media().as_ref(), Some(&m2));
    }

    #[test]
    fn test_pause_stop_and_empty_list_edge_cases() {
        let mlp = MediaListPlayer::new();
        assert_eq!(mlp.play(), Err(VlcError::NoObj));
        assert!(!mlp.is_playing());
        assert_eq!(format_media_list_path(None), "NULL path");
        assert_eq!(
            format_media_list_path(Some(&MediaListPath::from_indices(&[1, 0, 3]))),
            "1/0/3"
        );

        let m1 = MediaItem::with_duration("file:///track.flac", vlc_tick_from_sec(120));
        assert_eq!(sec_from_vlc_tick(m1.duration()), 120);
        mlp.set_media_list(MediaList::from_items(vec![m1]));

        mlp.play().unwrap();
        assert_eq!(mlp.state(), LibvlcState::Playing);
        mlp.set_pause(true);
        assert_eq!(mlp.state(), LibvlcState::Paused);
        assert!(!mlp.is_playing());
        mlp.pause();
        assert_eq!(mlp.state(), LibvlcState::Playing);

        mlp.stop_async();
        assert_eq!(mlp.state(), LibvlcState::Stopped);
        assert_eq!(mlp.current_playing_item_path(), None);
    }
}
