//! Pure-Rust port of `videolan/vlc` `src/playlist/notify.h`.
//!
//! Upstream provenance: `src/playlist/notify.h` (and companion notification
//! contract in `src/playlist/notify.c` / `include/vlc_playlist.h`),
//! Copyright (C) 2018 VLC authors and VideoLAN, licensed under
//! LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Provides playlist listener registration, state-snapshot diffing
//! (`vlc_playlist_state_Save` / `vlc_playlist_state_NotifyChanges`), locked
//! event dispatch (`vlc_playlist_Notify` / `vlc_playlist_NotifyListener`),
//! and media-update notification (`vlc_playlist_NotifyMediaUpdated`).

use crate::prelude::*;
use std::fmt;

/// Sentinel value indicating there is no current playlist item (`-1` in C `ssize_t`).
pub const VLC_PLAYLIST_NO_CURRENT: isize = -1;

/// Playback repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playback order mode (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Action taken when a media item finishes/stops (`enum vlc_playlist_media_stopped_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistMediaStoppedAction {
    #[default]
    Continue,
    Stop,
    Exit,
}

/// Lightweight pure-Rust representation of an `input_item_t` referenced by playlist items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaItem {
    pub media_id: u64,
    pub uri: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VlcMediaItem {
    pub fn new(media_id: u64, uri: impl Into<String>) -> Self {
        Self {
            media_id,
            uri: uri.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Playlist item entry (`vlc_playlist_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlaylistItem {
    pub item_id: u64,
    pub media: VlcMediaItem,
}

impl VlcPlaylistItem {
    pub fn new(item_id: u64, media: VlcMediaItem) -> Self {
        Self { item_id, media }
    }
}

/// Snapshot of mutable cursor and navigation flags (`struct vlc_playlist_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcPlaylistState {
    pub current: isize,
    pub has_prev: bool,
    pub has_next: bool,
}

impl Default for VlcPlaylistState {
    fn default() -> Self {
        Self {
            current: VLC_PLAYLIST_NO_CURRENT,
            has_prev: false,
            has_next: false,
        }
    }
}

impl VlcPlaylistState {
    pub const fn new(current: isize, has_prev: bool, has_next: bool) -> Self {
        Self {
            current,
            has_prev,
            has_next,
        }
    }

    /// Returns the current index as `Option<usize>` when `current >= 0`.
    pub fn current_index(self) -> Option<usize> {
        usize::try_from(self.current).ok()
    }
}

/// Opaque listener handle (`struct vlc_playlist_listener_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VlcPlaylistListenerId(pub u64);

/// Read-only view of playlist data passed to listener callbacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlaylistData {
    pub items: Vec<VlcPlaylistItem>,
    pub current: isize,
    pub has_prev: bool,
    pub has_next: bool,
    pub repeat: VlcPlaylistPlaybackRepeat,
    pub order: VlcPlaylistPlaybackOrder,
    pub stopped_action: VlcPlaylistMediaStoppedAction,
    pub locked: bool,
}

impl Default for VlcPlaylistData {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            current: VLC_PLAYLIST_NO_CURRENT,
            has_prev: false,
            has_next: false,
            repeat: VlcPlaylistPlaybackRepeat::None,
            order: VlcPlaylistPlaybackOrder::Normal,
            stopped_action: VlcPlaylistMediaStoppedAction::Continue,
            locked: false,
        }
    }
}

/// Events dispatched through `vlc_playlist_Notify` / `vlc_playlist_NotifyListener`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum VlcPlaylistEvent<'a> {
    ItemsReset(&'a [VlcPlaylistItem]),
    ItemsAdded {
        index: usize,
        items: &'a [VlcPlaylistItem],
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
        index: usize,
        items: &'a [VlcPlaylistItem],
    },
    PlaybackRepeatChanged(VlcPlaylistPlaybackRepeat),
    PlaybackOrderChanged(VlcPlaylistPlaybackOrder),
    CurrentIndexChanged(isize),
    HasPrevChanged(bool),
    HasNextChanged(bool),
    MediaStoppedActionChanged(VlcPlaylistMediaStoppedAction),
}

pub type OnItemsResetFn = Box<dyn FnMut(&VlcPlaylistData, &[VlcPlaylistItem])>;
pub type OnItemsSliceFn = Box<dyn FnMut(&VlcPlaylistData, usize, &[VlcPlaylistItem])>;
pub type OnItemsMovedFn = Box<dyn FnMut(&VlcPlaylistData, usize, usize, usize)>;
pub type OnItemsRemovedFn = Box<dyn FnMut(&VlcPlaylistData, usize, usize)>;
pub type OnRepeatChangedFn = Box<dyn FnMut(&VlcPlaylistData, VlcPlaylistPlaybackRepeat)>;
pub type OnOrderChangedFn = Box<dyn FnMut(&VlcPlaylistData, VlcPlaylistPlaybackOrder)>;
pub type OnCurrentIndexChangedFn = Box<dyn FnMut(&VlcPlaylistData, isize)>;
pub type OnBoolChangedFn = Box<dyn FnMut(&VlcPlaylistData, bool)>;
pub type OnStoppedActionChangedFn =
    Box<dyn FnMut(&VlcPlaylistData, VlcPlaylistMediaStoppedAction)>;

/// Listener callback table (`struct vlc_playlist_callbacks`).
#[derive(Default)]
pub struct VlcPlaylistCallbacks {
    pub on_items_reset: Option<OnItemsResetFn>,
    pub on_items_added: Option<OnItemsSliceFn>,
    pub on_items_moved: Option<OnItemsMovedFn>,
    pub on_items_removed: Option<OnItemsRemovedFn>,
    pub on_items_updated: Option<OnItemsSliceFn>,
    pub on_playback_repeat_changed: Option<OnRepeatChangedFn>,
    pub on_playback_order_changed: Option<OnOrderChangedFn>,
    pub on_current_index_changed: Option<OnCurrentIndexChangedFn>,
    pub on_has_prev_changed: Option<OnBoolChangedFn>,
    pub on_has_next_changed: Option<OnBoolChangedFn>,
    pub on_media_stopped_action_changed: Option<OnStoppedActionChangedFn>,
}

impl fmt::Debug for VlcPlaylistCallbacks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcPlaylistCallbacks")
            .field("on_items_reset", &self.on_items_reset.is_some())
            .field("on_items_added", &self.on_items_added.is_some())
            .field("on_items_moved", &self.on_items_moved.is_some())
            .field("on_items_removed", &self.on_items_removed.is_some())
            .field("on_items_updated", &self.on_items_updated.is_some())
            .field(
                "on_playback_repeat_changed",
                &self.on_playback_repeat_changed.is_some(),
            )
            .field(
                "on_playback_order_changed",
                &self.on_playback_order_changed.is_some(),
            )
            .field(
                "on_current_index_changed",
                &self.on_current_index_changed.is_some(),
            )
            .field("on_has_prev_changed", &self.on_has_prev_changed.is_some())
            .field("on_has_next_changed", &self.on_has_next_changed.is_some())
            .field(
                "on_media_stopped_action_changed",
                &self.on_media_stopped_action_changed.is_some(),
            )
            .finish()
    }
}

/// Registered listener entry corresponding to a `vlc_playlist_listener_id` node
/// in `vlc_playlist.listeners`.
#[derive(Debug)]
pub struct VlcPlaylistListener {
    pub id: VlcPlaylistListenerId,
    pub cbs: VlcPlaylistCallbacks,
}

impl VlcPlaylistListener {
    /// Dispatches a single event to this listener if the corresponding callback is set
    /// (`vlc_playlist_NotifyListener`).
    pub fn notify(&mut self, data: &VlcPlaylistData, event: VlcPlaylistEvent<'_>) -> bool {
        match event {
            VlcPlaylistEvent::ItemsReset(items) => {
                if let Some(cb) = self.cbs.on_items_reset.as_mut() {
                    cb(data, items);
                    return true;
                }
            }
            VlcPlaylistEvent::ItemsAdded { index, items } => {
                if let Some(cb) = self.cbs.on_items_added.as_mut() {
                    cb(data, index, items);
                    return true;
                }
            }
            VlcPlaylistEvent::ItemsMoved {
                index,
                count,
                target,
            } => {
                if let Some(cb) = self.cbs.on_items_moved.as_mut() {
                    cb(data, index, count, target);
                    return true;
                }
            }
            VlcPlaylistEvent::ItemsRemoved { index, count } => {
                if let Some(cb) = self.cbs.on_items_removed.as_mut() {
                    cb(data, index, count);
                    return true;
                }
            }
            VlcPlaylistEvent::ItemsUpdated { index, items } => {
                if let Some(cb) = self.cbs.on_items_updated.as_mut() {
                    cb(data, index, items);
                    return true;
                }
            }
            VlcPlaylistEvent::PlaybackRepeatChanged(repeat) => {
                if let Some(cb) = self.cbs.on_playback_repeat_changed.as_mut() {
                    cb(data, repeat);
                    return true;
                }
            }
            VlcPlaylistEvent::PlaybackOrderChanged(order) => {
                if let Some(cb) = self.cbs.on_playback_order_changed.as_mut() {
                    cb(data, order);
                    return true;
                }
            }
            VlcPlaylistEvent::CurrentIndexChanged(index) => {
                if let Some(cb) = self.cbs.on_current_index_changed.as_mut() {
                    cb(data, index);
                    return true;
                }
            }
            VlcPlaylistEvent::HasPrevChanged(has_prev) => {
                if let Some(cb) = self.cbs.on_has_prev_changed.as_mut() {
                    cb(data, has_prev);
                    return true;
                }
            }
            VlcPlaylistEvent::HasNextChanged(has_next) => {
                if let Some(cb) = self.cbs.on_has_next_changed.as_mut() {
                    cb(data, has_next);
                    return true;
                }
            }
            VlcPlaylistEvent::MediaStoppedActionChanged(action) => {
                if let Some(cb) = self.cbs.on_media_stopped_action_changed.as_mut() {
                    cb(data, action);
                    return true;
                }
            }
        }
        false
    }
}

/// Playlist notification coordinator (`vlc_playlist_t` notification subset).
#[derive(Debug, Default)]
pub struct VlcPlaylist {
    pub data: VlcPlaylistData,
    listeners: Vec<VlcPlaylistListener>,
    next_listener_id: u64,
}

impl VlcPlaylist {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn lock(&mut self) {
        self.data.locked = true;
    }

    pub fn unlock(&mut self) {
        self.data.locked = false;
    }

    pub fn is_locked(&self) -> bool {
        self.data.locked
    }

    /// Mirrors `vlc_playlist_AssertLocked(playlist)`.
    pub fn assert_locked(&self) -> VlcResult<()> {
        if self.data.locked {
            Ok(())
        } else {
            Err(VlcError::InvalidArg(
                "playlist must be locked before notification".to_owned(),
            ))
        }
    }

    /// Iterates over registered listeners in insertion order
    /// (`vlc_playlist_listener_foreach`).
    pub fn listeners(&self) -> impl Iterator<Item = &VlcPlaylistListener> {
        self.listeners.iter()
    }

    /// Registers a listener (`vlc_playlist_AddListener`), optionally emitting the full
    /// current playlist state immediately.
    pub fn add_listener(
        &mut self,
        cbs: VlcPlaylistCallbacks,
        notify_current_state: bool,
    ) -> VlcResult<VlcPlaylistListenerId> {
        self.assert_locked()?;
        self.next_listener_id = self.next_listener_id.saturating_add(1);
        let id = VlcPlaylistListenerId(self.next_listener_id);
        let mut entry = VlcPlaylistListener { id, cbs };
        if notify_current_state {
            Self::notify_current_state_for(&self.data, &mut entry);
        }
        self.listeners.push(entry);
        Ok(id)
    }

    /// Removes a previously registered listener (`vlc_playlist_RemoveListener`).
    pub fn remove_listener(&mut self, id: VlcPlaylistListenerId) -> VlcResult<bool> {
        self.assert_locked()?;
        if let Some(pos) = self.listeners.iter().position(|l| l.id == id) {
            self.listeners.remove(pos);
            Ok(true)
        } else {
            Err(VlcError::NotFound(format!(
                "playlist listener {:?} not found",
                id
            )))
        }
    }

    /// Dispatches an event to all registered listeners (`vlc_playlist_Notify`).
    /// Returns the number of listeners that had a callback registered for `event`.
    pub fn notify(&mut self, event: VlcPlaylistEvent<'_>) -> VlcResult<usize> {
        self.assert_locked()?;
        let mut invoked = 0usize;
        for listener in &mut self.listeners {
            if listener.notify(&self.data, event) {
                invoked += 1;
            }
        }
        Ok(invoked)
    }

    /// Dispatches an event to a single listener by ID (`vlc_playlist_NotifyListener`).
    pub fn notify_listener(
        &mut self,
        id: VlcPlaylistListenerId,
        event: VlcPlaylistEvent<'_>,
    ) -> VlcResult<bool> {
        self.assert_locked()?;
        let listener = self
            .listeners
            .iter_mut()
            .find(|l| l.id == id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist listener {:?} not found", id)))?;
        Ok(listener.notify(&self.data, event))
    }

    /// Returns `true` if any registered listener subscribes to `on_items_updated`.
    pub fn has_item_updated_listeners(&self) -> bool {
        self.listeners
            .iter()
            .any(|l| l.cbs.on_items_updated.is_some())
    }

    /// Finds the index of the first item matching `media_id`.
    pub fn index_of_media(&self, media_id: u64) -> Option<usize> {
        self.data
            .items
            .iter()
            .position(|item| item.media.media_id == media_id)
    }

    fn notify_current_state_for(data: &VlcPlaylistData, listener: &mut VlcPlaylistListener) {
        listener.notify(data, VlcPlaylistEvent::ItemsReset(&data.items));
        listener.notify(data, VlcPlaylistEvent::PlaybackRepeatChanged(data.repeat));
        listener.notify(data, VlcPlaylistEvent::PlaybackOrderChanged(data.order));
        listener.notify(data, VlcPlaylistEvent::CurrentIndexChanged(data.current));
        listener.notify(data, VlcPlaylistEvent::HasPrevChanged(data.has_prev));
        listener.notify(data, VlcPlaylistEvent::HasNextChanged(data.has_next));
        listener.notify(
            data,
            VlcPlaylistEvent::MediaStoppedActionChanged(data.stopped_action),
        );
    }
}

/// Saves `current`, `has_prev`, and `has_next` into `state` (`vlc_playlist_state_Save`).
pub fn vlc_playlist_state_save(playlist: &VlcPlaylist, state: &mut VlcPlaylistState) {
    state.current = playlist.data.current;
    state.has_prev = playlist.data.has_prev;
    state.has_next = playlist.data.has_next;
}

/// Compares `playlist` against `saved_state` and emits change notifications for any
/// modified fields (`vlc_playlist_state_NotifyChanges`).
///
/// Returns the number of state properties that changed and were notified.
pub fn vlc_playlist_state_notify_changes(
    playlist: &mut VlcPlaylist,
    saved_state: &VlcPlaylistState,
) -> VlcResult<usize> {
    playlist.assert_locked()?;
    let mut changed = 0usize;
    if saved_state.current != playlist.data.current {
        let current = playlist.data.current;
        playlist.notify(VlcPlaylistEvent::CurrentIndexChanged(current))?;
        changed += 1;
    }
    if saved_state.has_prev != playlist.data.has_prev {
        let has_prev = playlist.data.has_prev;
        playlist.notify(VlcPlaylistEvent::HasPrevChanged(has_prev))?;
        changed += 1;
    }
    if saved_state.has_next != playlist.data.has_next {
        let has_next = playlist.data.has_next;
        playlist.notify(VlcPlaylistEvent::HasNextChanged(has_next))?;
        changed += 1;
    }
    Ok(changed)
}

/// Notifies listeners when a media item's metadata/properties are updated
/// (`vlc_playlist_NotifyMediaUpdated`).
///
/// Skips searching if no listener registered `on_items_updated`, checks the
/// current item first as an O(1) fast path, and falls back to linear search.
/// Returns `Ok(Some(index))` if a notification was dispatched, or `Ok(None)` otherwise.
pub fn vlc_playlist_notify_media_updated(
    playlist: &mut VlcPlaylist,
    media_id: u64,
) -> VlcResult<Option<usize>> {
    playlist.assert_locked()?;
    if !playlist.has_item_updated_listeners() {
        return Ok(None);
    }

    let current_match = usize::try_from(playlist.data.current)
        .ok()
        .and_then(|idx| {
            playlist
                .data
                .items
                .get(idx)
                .filter(|item| item.media.media_id == media_id)
                .map(|_| idx)
        });

    let index = match current_match.or_else(|| playlist.index_of_media(media_id)) {
        Some(idx) => idx,
        None => return Ok(None),
    };

    let item_slice = [playlist.data.items[index].clone()];
    playlist.notify(VlcPlaylistEvent::ItemsUpdated {
        index,
        items: &item_slice,
    })?;
    Ok(Some(index))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn sample_playlist() -> VlcPlaylist {
        let mut pl = VlcPlaylist::new();
        pl.lock();
        pl.data.items = vec![
            VlcPlaylistItem::new(1, VlcMediaItem::new(100, "file:///a.mkv")),
            VlcPlaylistItem::new(2, VlcMediaItem::new(200, "file:///b.mkv")),
            VlcPlaylistItem::new(3, VlcMediaItem::new(300, "file:///c.mkv")),
        ];
        pl.data.current = 1;
        pl.data.has_prev = true;
        pl.data.has_next = true;
        pl
    }

    #[test]
    fn save_and_notify_changes_emits_only_modified_fields() {
        let mut pl = sample_playlist();
        let events = Rc::new(RefCell::new(Vec::<String>::new()));

        let mut cbs = VlcPlaylistCallbacks::default();
        let ev1 = Rc::clone(&events);
        cbs.on_current_index_changed = Some(Box::new(move |_, idx| {
            ev1.borrow_mut().push(format!("current:{idx}"));
        }));
        let ev2 = Rc::clone(&events);
        cbs.on_has_prev_changed = Some(Box::new(move |_, val| {
            ev2.borrow_mut().push(format!("has_prev:{val}"));
        }));
        let ev3 = Rc::clone(&events);
        cbs.on_has_next_changed = Some(Box::new(move |_, val| {
            ev3.borrow_mut().push(format!("has_next:{val}"));
        }));

        pl.add_listener(cbs, false).unwrap();

        let mut saved = VlcPlaylistState::default();
        vlc_playlist_state_save(&pl, &mut saved);
        assert_eq!(saved.current_index(), Some(1));

        // No changes -> 0 notifications.
        assert_eq!(vlc_playlist_state_notify_changes(&mut pl, &saved).unwrap(), 0);
        assert!(events.borrow().is_empty());

        // Change current and has_next, leave has_prev unchanged.
        pl.data.current = 2;
        pl.data.has_next = false;
        let changed = vlc_playlist_state_notify_changes(&mut pl, &saved).unwrap();
        assert_eq!(changed, 2);
        assert_eq!(
            *events.borrow(),
            vec!["current:2".to_owned(), "has_next:false".to_owned()]
        );
    }

    #[test]
    fn notify_media_updated_fast_path_and_listener_skip() {
        let mut pl = sample_playlist();

        // Without any on_items_updated listener, returns None even when media exists.
        let basic_id = pl
            .add_listener(VlcPlaylistCallbacks::default(), false)
            .unwrap();
        assert_eq!(vlc_playlist_notify_media_updated(&mut pl, 200).unwrap(), None);

        let updated_indices = Rc::new(RefCell::new(Vec::<(usize, u64)>::new()));
        let rec = Rc::clone(&updated_indices);
        let mut cbs = VlcPlaylistCallbacks::default();
        cbs.on_items_updated = Some(Box::new(move |_, idx, items| {
            rec.borrow_mut().push((idx, items[0].item_id));
        }));
        let upd_id = pl.add_listener(cbs, false).unwrap();

        // Current item fast path (media_id 200 at index 1).
        assert_eq!(
            vlc_playlist_notify_media_updated(&mut pl, 200).unwrap(),
            Some(1)
        );
        // Linear search fallback (media_id 300 at index 2).
        assert_eq!(
            vlc_playlist_notify_media_updated(&mut pl, 300).unwrap(),
            Some(2)
        );
        // Unknown media_id.
        assert_eq!(
            vlc_playlist_notify_media_updated(&mut pl, 999).unwrap(),
            None
        );

        assert_eq!(*updated_indices.borrow(), vec![(1, 2), (2, 3)]);

        assert!(pl.remove_listener(basic_id).unwrap());
        assert!(pl.remove_listener(upd_id).unwrap());
        assert!(!pl.has_item_updated_listeners());
    }

    #[test]
    fn add_listener_notify_current_state_and_lock_guard() {
        let mut pl = sample_playlist();
        pl.data.repeat = VlcPlaylistPlaybackRepeat::All;
        pl.data.order = VlcPlaylistPlaybackOrder::Random;
        pl.data.stopped_action = VlcPlaylistMediaStoppedAction::Stop;

        let log = Rc::new(RefCell::new(Vec::<String>::new()));
        let mut cbs = VlcPlaylistCallbacks::default();
        let l1 = Rc::clone(&log);
        cbs.on_items_reset = Some(Box::new(move |_, items| {
            l1.borrow_mut().push(format!("reset:{}", items.len()));
        }));
        let l2 = Rc::clone(&log);
        cbs.on_playback_repeat_changed = Some(Box::new(move |_, r| {
            l2.borrow_mut().push(format!("repeat:{r:?}"));
        }));
        let l3 = Rc::clone(&log);
        cbs.on_playback_order_changed = Some(Box::new(move |_, o| {
            l3.borrow_mut().push(format!("order:{o:?}"));
        }));
        let l4 = Rc::clone(&log);
        cbs.on_current_index_changed = Some(Box::new(move |_, i| {
            l4.borrow_mut().push(format!("current:{i}"));
        }));
        let l5 = Rc::clone(&log);
        cbs.on_media_stopped_action_changed = Some(Box::new(move |_, a| {
            l5.borrow_mut().push(format!("stopped:{a:?}"));
        }));

        pl.add_listener(cbs, true).unwrap();
        assert_eq!(
            *log.borrow(),
            vec![
                "reset:3",
                "repeat:All",
                "order:Random",
                "current:1",
                "stopped:Stop",
            ]
        );

        pl.unlock();
        assert!(pl.notify(VlcPlaylistEvent::HasPrevChanged(false)).is_err());
        assert!(vlc_playlist_notify_media_updated(&mut pl, 200).is_err());
    }
}
