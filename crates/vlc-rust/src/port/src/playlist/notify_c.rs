//! Pure-Rust port of `videolan/vlc` `src/playlist/notify.c`
//! (and supporting types from `src/playlist/notify.h`, `src/playlist/playlist.h`,
//! `src/playlist/item.h`, and `include/vlc_playlist.h`).
//!
//! Copyright (C) 2018 VLC authors and VideoLAN
//!
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later, matching upstream
//! `videolan/vlc`.

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Playback repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcPlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playback order mode (`enum vlc_playlist_playback_order`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcPlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Action executed when a media stops (`enum vlc_playlist_media_stopped_action`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcPlaylistMediaStoppedAction {
    #[default]
    Continue,
    Stop,
    Exit,
}

/// Minimal pure-Rust representation of `input_item_t` referenced by playlist items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub id: u64,
    pub name: String,
    pub uri: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new(id: u64, name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            uri: uri.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Playlist entry (`struct vlc_playlist_item`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlaylistItem {
    pub id: u64,
    pub media: Arc<InputItem>,
}

impl VlcPlaylistItem {
    pub fn new(id: u64, media: Arc<InputItem>) -> Self {
        Self { id, media }
    }
}

/// Opaque identifier for a registered playlist listener (`vlc_playlist_listener_id *`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VlcPlaylistListenerId(u64);

impl VlcPlaylistListenerId {
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Saved snapshot of playlist navigation state (`struct vlc_playlist_state`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VlcPlaylistState {
    pub current: Option<usize>,
    pub has_prev: bool,
    pub has_next: bool,
}

impl VlcPlaylistState {
    /// Save the current navigation state of `playlist` (`vlc_playlist_state_Save`).
    pub fn save(playlist: &VlcPlaylist) -> Self {
        Self {
            current: playlist.current,
            has_prev: playlist.has_prev,
            has_next: playlist.has_next,
        }
    }

    /// Notify listeners for any state fields that differ from `self`
    /// (`vlc_playlist_state_NotifyChanges`).
    pub fn notify_changes(&self, playlist: &VlcPlaylist) {
        if self.current != playlist.current {
            playlist.notify_current_index_changed(playlist.current);
        }
        if self.has_prev != playlist.has_prev {
            playlist.notify_has_prev_changed(playlist.has_prev);
        }
        if self.has_next != playlist.has_next {
            playlist.notify_has_next_changed(playlist.has_next);
        }
    }
}

pub type ItemsResetCb = Arc<dyn Fn(&VlcPlaylist, &[VlcPlaylistItem]) + Send + Sync>;
pub type ItemsAddedCb = Arc<dyn Fn(&VlcPlaylist, usize, &[VlcPlaylistItem]) + Send + Sync>;
pub type ItemsMovedCb = Arc<dyn Fn(&VlcPlaylist, usize, usize, usize) + Send + Sync>;
pub type ItemsRemovedCb = Arc<dyn Fn(&VlcPlaylist, usize, usize) + Send + Sync>;
pub type ItemsUpdatedCb = Arc<dyn Fn(&VlcPlaylist, usize, &[VlcPlaylistItem]) + Send + Sync>;
pub type PlaybackRepeatChangedCb =
    Arc<dyn Fn(&VlcPlaylist, VlcPlaylistPlaybackRepeat) + Send + Sync>;
pub type PlaybackOrderChangedCb =
    Arc<dyn Fn(&VlcPlaylist, VlcPlaylistPlaybackOrder) + Send + Sync>;
pub type CurrentIndexChangedCb = Arc<dyn Fn(&VlcPlaylist, Option<usize>) + Send + Sync>;
pub type HasPrevChangedCb = Arc<dyn Fn(&VlcPlaylist, bool) + Send + Sync>;
pub type HasNextChangedCb = Arc<dyn Fn(&VlcPlaylist, bool) + Send + Sync>;
pub type MediaStoppedActionChangedCb =
    Arc<dyn Fn(&VlcPlaylist, VlcPlaylistMediaStoppedAction) + Send + Sync>;

/// Playlist event callback table (`struct vlc_playlist_callbacks`).
///
/// Any field set to `None` is skipped during notification, mirroring nullable
/// C function pointers in `vlc_playlist_callbacks`.
#[derive(Clone, Default)]
pub struct VlcPlaylistCallbacks {
    pub on_items_reset: Option<ItemsResetCb>,
    pub on_items_added: Option<ItemsAddedCb>,
    pub on_items_moved: Option<ItemsMovedCb>,
    pub on_items_removed: Option<ItemsRemovedCb>,
    pub on_items_updated: Option<ItemsUpdatedCb>,
    pub on_playback_repeat_changed: Option<PlaybackRepeatChangedCb>,
    pub on_playback_order_changed: Option<PlaybackOrderChangedCb>,
    pub on_current_index_changed: Option<CurrentIndexChangedCb>,
    pub on_has_prev_changed: Option<HasPrevChangedCb>,
    pub on_has_next_changed: Option<HasNextChangedCb>,
    pub on_media_stopped_action_changed: Option<MediaStoppedActionChangedCb>,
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

#[derive(Clone, Debug)]
struct VlcPlaylistListener {
    id: VlcPlaylistListenerId,
    callbacks: VlcPlaylistCallbacks,
}

/// Core playlist state and listener registry (`struct vlc_playlist`).
#[derive(Debug, Default)]
pub struct VlcPlaylist {
    pub stopped_action: VlcPlaylistMediaStoppedAction,
    pub items: Vec<VlcPlaylistItem>,
    pub current: Option<usize>,
    pub has_prev: bool,
    pub has_next: bool,
    pub repeat: VlcPlaylistPlaybackRepeat,
    pub order: VlcPlaylistPlaybackOrder,
    listeners: Vec<VlcPlaylistListener>,
    listener_idgen: u64,
    item_idgen: u64,
}

impl VlcPlaylist {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append a media item and return its assigned playlist item ID.
    pub fn push_media(&mut self, media: Arc<InputItem>) -> u64 {
        self.item_idgen = self.item_idgen.wrapping_add(1);
        let id = self.item_idgen;
        self.items.push(VlcPlaylistItem::new(id, media));
        id
    }

    /// Return the index of the first item referencing `media` (`vlc_playlist_IndexOfMedia`).
    pub fn index_of_media(&self, media: &Arc<InputItem>) -> Option<usize> {
        self.items
            .iter()
            .position(|item| Arc::ptr_eq(&item.media, media))
    }

    /// Notify a single listener of the full current playlist state
    /// (`vlc_playlist_NotifyCurrentState`).
    fn notify_current_state(&self, listener: &VlcPlaylistListener) {
        let cbs = &listener.callbacks;
        if let Some(ref cb) = cbs.on_items_reset {
            cb(self, &self.items);
        }
        if let Some(ref cb) = cbs.on_playback_repeat_changed {
            cb(self, self.repeat);
        }
        if let Some(ref cb) = cbs.on_playback_order_changed {
            cb(self, self.order);
        }
        if let Some(ref cb) = cbs.on_current_index_changed {
            cb(self, self.current);
        }
        if let Some(ref cb) = cbs.on_has_prev_changed {
            cb(self, self.has_prev);
        }
        if let Some(ref cb) = cbs.on_has_next_changed {
            cb(self, self.has_next);
        }
        if let Some(ref cb) = cbs.on_media_stopped_action_changed {
            cb(self, self.stopped_action);
        }
    }

    /// Register a playlist listener (`vlc_playlist_AddListener`).
    ///
    /// When `notify_current_state` is `true`, the new listener immediately
    /// receives the full current state in upstream order.
    pub fn add_listener(
        &mut self,
        callbacks: VlcPlaylistCallbacks,
        notify_current_state: bool,
    ) -> VlcPlaylistListenerId {
        self.listener_idgen = self.listener_idgen.wrapping_add(1);
        let id = VlcPlaylistListenerId(self.listener_idgen);
        self.listeners.push(VlcPlaylistListener { id, callbacks });

        if notify_current_state {
            if let Some(listener) = self.listeners.last() {
                self.notify_current_state(listener);
            }
        }

        id
    }

    /// Remove a previously registered playlist listener (`vlc_playlist_RemoveListener`).
    pub fn remove_listener(&mut self, id: VlcPlaylistListenerId) -> VlcResult<()> {
        let pos = self
            .listeners
            .iter()
            .position(|listener| listener.id == id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist listener {}", id.raw())))?;
        self.listeners.remove(pos);
        Ok(())
    }

    /// Return the number of currently registered listeners.
    pub fn listener_count(&self) -> usize {
        self.listeners.len()
    }

    /// Save the current navigation state (`vlc_playlist_state_Save`).
    pub fn state_save(&self) -> VlcPlaylistState {
        VlcPlaylistState::save(self)
    }

    /// Notify listeners of differences between `saved_state` and the current
    /// playlist state (`vlc_playlist_state_NotifyChanges`).
    pub fn state_notify_changes(&self, saved_state: &VlcPlaylistState) {
        saved_state.notify_changes(self);
    }

    /// Return `true` if any registered listener handles `on_items_updated`
    /// (`vlc_playlist_HasItemUpdatedListeners`).
    pub fn has_item_updated_listeners(&self) -> bool {
        self.listeners
            .iter()
            .any(|listener| listener.callbacks.on_items_updated.is_some())
    }

    /// Notify listeners that `media` metadata was updated
    /// (`vlc_playlist_NotifyMediaUpdated`).
    pub fn notify_media_updated(&self, media: &Arc<InputItem>) {
        if !self.has_item_updated_listeners() {
            // No need to find the index if there are no listeners.
            return;
        }

        // The player typically sends events for the current item, so check
        // `current` first to avoid a linear search in the common case.
        let current_match = self
            .current
            .and_then(|cur| self.items.get(cur).map(|item| (cur, item)))
            .filter(|(_, item)| Arc::ptr_eq(&item.media, media))
            .map(|(cur, _)| cur);

        let index = match current_match.or_else(|| self.index_of_media(media)) {
            Some(idx) => idx,
            None => return,
        };

        self.notify_items_updated(index, &self.items[index..=index]);
    }

    fn notify_all<F>(&self, mut f: F)
    where
        F: FnMut(&VlcPlaylistCallbacks),
    {
        for listener in &self.listeners {
            f(&listener.callbacks);
        }
    }

    pub fn notify_items_reset(&self, items: &[VlcPlaylistItem]) {
        self.notify_all(|cbs| {
            if let Some(ref cb) = cbs.on_items_reset {
                cb(self, items);
            }
        });
    }

    pub fn notify_items_added(&self, index: usize, items: &[VlcPlaylistItem]) {
        self.notify_all(|cbs| {
            if let Some(ref cb) = cbs.on_items_added {
                cb(self, index, items);
            }
        });
    }

    pub fn notify_items_moved(&self, index: usize, count: usize, target: usize) {
        self.notify_all(|cbs| {
            if let Some(ref cb) = cbs.on_items_moved {
                cb(self, index, count, target);
            }
        });
    }

    pub fn notify_items_removed(&self, index: usize, count: usize) {
        self.notify_all(|cbs| {
            if let Some(ref cb) = cbs.on_items_removed {
                cb(self, index, count);
            }
        });
    }

    pub fn notify_items_updated(&self, index: usize, items: &[VlcPlaylistItem]) {
        self.notify_all(|cbs| {
            if let Some(ref cb) = cbs.on_items_updated {
                cb(self, index, items);
            }
        });
    }

    pub fn notify_playback_repeat_changed(&self, repeat: VlcPlaylistPlaybackRepeat) {
        self.notify_all(|cbs| {
            if let Some(ref cb) = cbs.on_playback_repeat_changed {
                cb(self, repeat);
            }
        });
    }

    pub fn notify_playback_order_changed(&self, order: VlcPlaylistPlaybackOrder) {
        self.notify_all(|cbs| {
            if let Some(ref cb) = cbs.on_playback_order_changed {
                cb(self, order);
            }
        });
    }

    pub fn notify_current_index_changed(&self, index: Option<usize>) {
        self.notify_all(|cbs| {
            if let Some(ref cb) = cbs.on_current_index_changed {
                cb(self, index);
            }
        });
    }

    pub fn notify_has_prev_changed(&self, has_prev: bool) {
        self.notify_all(|cbs| {
            if let Some(ref cb) = cbs.on_has_prev_changed {
                cb(self, has_prev);
            }
        });
    }

    pub fn notify_has_next_changed(&self, has_next: bool) {
        self.notify_all(|cbs| {
            if let Some(ref cb) = cbs.on_has_next_changed {
                cb(self, has_next);
            }
        });
    }

    pub fn notify_media_stopped_action_changed(&self, action: VlcPlaylistMediaStoppedAction) {
        self.notify_all(|cbs| {
            if let Some(ref cb) = cbs.on_media_stopped_action_changed {
                cb(self, action);
            }
        });
    }
}

/// Free-function wrapper matching `vlc_playlist_AddListener`.
pub fn vlc_playlist_add_listener(
    playlist: &mut VlcPlaylist,
    callbacks: VlcPlaylistCallbacks,
    notify_current_state: bool,
) -> VlcPlaylistListenerId {
    playlist.add_listener(callbacks, notify_current_state)
}

/// Free-function wrapper matching `vlc_playlist_RemoveListener`.
pub fn vlc_playlist_remove_listener(
    playlist: &mut VlcPlaylist,
    listener: VlcPlaylistListenerId,
) -> VlcResult<()> {
    playlist.remove_listener(listener)
}

/// Free-function wrapper matching `vlc_playlist_state_Save`.
pub fn vlc_playlist_state_save(playlist: &VlcPlaylist) -> VlcPlaylistState {
    VlcPlaylistState::save(playlist)
}

/// Free-function wrapper matching `vlc_playlist_state_NotifyChanges`.
pub fn vlc_playlist_state_notify_changes(
    playlist: &VlcPlaylist,
    saved_state: &VlcPlaylistState,
) {
    saved_state.notify_changes(playlist);
}

/// Free-function wrapper matching `vlc_playlist_NotifyMediaUpdated`.
pub fn vlc_playlist_notify_media_updated(playlist: &VlcPlaylist, media: &Arc<InputItem>) {
    playlist.notify_media_updated(media);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Event {
        Reset(Vec<u64>),
        Repeat(VlcPlaylistPlaybackRepeat),
        Order(VlcPlaylistPlaybackOrder),
        Current(Option<usize>),
        HasPrev(bool),
        HasNext(bool),
        StoppedAction(VlcPlaylistMediaStoppedAction),
        Updated(usize, Vec<u64>),
    }

    fn recording_callbacks(
        log: Arc<Mutex<Vec<Event>>>,
        include_updated: bool,
    ) -> VlcPlaylistCallbacks {
        let l1 = Arc::clone(&log);
        let l2 = Arc::clone(&log);
        let l3 = Arc::clone(&log);
        let l4 = Arc::clone(&log);
        let l5 = Arc::clone(&log);
        let l6 = Arc::clone(&log);
        let l7 = Arc::clone(&log);
        let l8 = Arc::clone(&log);

        VlcPlaylistCallbacks {
            on_items_reset: Some(Arc::new(move |_, items| {
                l1.lock()
                    .unwrap()
                    .push(Event::Reset(items.iter().map(|i| i.id).collect()));
            })),
            on_playback_repeat_changed: Some(Arc::new(move |_, r| {
                l2.lock().unwrap().push(Event::Repeat(r));
            })),
            on_playback_order_changed: Some(Arc::new(move |_, o| {
                l3.lock().unwrap().push(Event::Order(o));
            })),
            on_current_index_changed: Some(Arc::new(move |_, idx| {
                l4.lock().unwrap().push(Event::Current(idx));
            })),
            on_has_prev_changed: Some(Arc::new(move |_, v| {
                l5.lock().unwrap().push(Event::HasPrev(v));
            })),
            on_has_next_changed: Some(Arc::new(move |_, v| {
                l6.lock().unwrap().push(Event::HasNext(v));
            })),
            on_media_stopped_action_changed: Some(Arc::new(move |_, a| {
                l7.lock().unwrap().push(Event::StoppedAction(a));
            })),
            on_items_updated: if include_updated {
                Some(Arc::new(move |_, idx, items| {
                    l8.lock()
                        .unwrap()
                        .push(Event::Updated(idx, items.iter().map(|i| i.id).collect()));
                }))
            } else {
                None
            },
            ..Default::default()
        }
    }

    #[test]
    fn add_listener_notifies_current_state_in_upstream_order() {
        let mut playlist = VlcPlaylist::new();
        let m1 = Arc::new(InputItem::new(10, "Track 1", "file:///1.flac"));
        let m2 = Arc::new(InputItem::new(20, "Track 2", "file:///2.flac"));
        let id1 = playlist.push_media(m1);
        let id2 = playlist.push_media(m2);
        playlist.repeat = VlcPlaylistPlaybackRepeat::All;
        playlist.order = VlcPlaylistPlaybackOrder::Random;
        playlist.current = Some(1);
        playlist.has_prev = true;
        playlist.has_next = false;
        playlist.stopped_action = VlcPlaylistMediaStoppedAction::Stop;

        let events_with_state = Arc::new(Mutex::new(Vec::new()));
        let _l1 = vlc_playlist_add_listener(
            &mut playlist,
            recording_callbacks(Arc::clone(&events_with_state), false),
            true,
        );

        assert_eq!(
            *events_with_state.lock().unwrap(),
            vec![
                Event::Reset(vec![id1, id2]),
                Event::Repeat(VlcPlaylistPlaybackRepeat::All),
                Event::Order(VlcPlaylistPlaybackOrder::Random),
                Event::Current(Some(1)),
                Event::HasPrev(true),
                Event::HasNext(false),
                Event::StoppedAction(VlcPlaylistMediaStoppedAction::Stop),
            ]
        );

        let events_silent = Arc::new(Mutex::new(Vec::new()));
        let _l2 = vlc_playlist_add_listener(
            &mut playlist,
            recording_callbacks(Arc::clone(&events_silent), false),
            false,
        );
        assert!(events_silent.lock().unwrap().is_empty());
        assert_eq!(playlist.listener_count(), 2);
    }

    #[test]
    fn remove_listener_stops_delivery_and_rejects_missing_id() {
        let mut playlist = VlcPlaylist::new();
        let log1 = Arc::new(Mutex::new(Vec::new()));
        let log2 = Arc::new(Mutex::new(Vec::new()));

        let id1 = playlist.add_listener(recording_callbacks(Arc::clone(&log1), false), false);
        let id2 = playlist.add_listener(recording_callbacks(Arc::clone(&log2), false), false);

        vlc_playlist_remove_listener(&mut playlist, id1).unwrap();
        assert_eq!(playlist.listener_count(), 1);
        assert!(matches!(
            vlc_playlist_remove_listener(&mut playlist, id1),
            Err(VlcError::NotFound(_))
        ));

        playlist.notify_current_index_changed(Some(0));
        assert!(log1.lock().unwrap().is_empty());
        assert_eq!(*log2.lock().unwrap(), vec![Event::Current(Some(0))]);

        playlist.remove_listener(id2).unwrap();
        assert_eq!(playlist.listener_count(), 0);
    }

    #[test]
    fn state_save_and_notify_changes_emits_only_modified_fields() {
        let mut playlist = VlcPlaylist::new();
        playlist.current = Some(0);
        playlist.has_prev = false;
        playlist.has_next = true;

        let log = Arc::new(Mutex::new(Vec::new()));
        playlist.add_listener(recording_callbacks(Arc::clone(&log), false), false);

        let saved = vlc_playlist_state_save(&playlist);
        // No changes -> no notifications.
        vlc_playlist_state_notify_changes(&playlist, &saved);
        assert!(log.lock().unwrap().is_empty());

        // Mutate `current` and `has_next`, keep `has_prev` unchanged.
        playlist.current = None;
        playlist.has_next = false;
        vlc_playlist_state_notify_changes(&playlist, &saved);

        assert_eq!(
            *log.lock().unwrap(),
            vec![Event::Current(None), Event::HasNext(false)]
        );
    }

    #[test]
    fn notify_media_updated_respects_listener_presence_and_current_fast_path() {
        let mut playlist = VlcPlaylist::new();
        let m1 = Arc::new(InputItem::new(1, "A", "file:///a.mp3"));
        let m2 = Arc::new(InputItem::new(2, "B", "file:///b.mp3"));
        let unknown = Arc::new(InputItem::new(3, "C", "file:///c.mp3"));
        let id1 = playlist.push_media(Arc::clone(&m1));
        let id2 = playlist.push_media(Arc::clone(&m2));
        playlist.current = Some(1);

        // Listener without `on_items_updated`: `has_item_updated_listeners` is false.
        let log_no_upd = Arc::new(Mutex::new(Vec::new()));
        playlist.add_listener(recording_callbacks(Arc::clone(&log_no_upd), false), false);
        assert!(!playlist.has_item_updated_listeners());
        vlc_playlist_notify_media_updated(&playlist, &m2);
        assert!(log_no_upd.lock().unwrap().is_empty());

        // Listener with `on_items_updated`: current item fast-path and fallback linear search.
        let log_upd = Arc::new(Mutex::new(Vec::new()));
        playlist.add_listener(recording_callbacks(Arc::clone(&log_upd), true), false);
        assert!(playlist.has_item_updated_listeners());

        vlc_playlist_notify_media_updated(&playlist, &m2);
        vlc_playlist_notify_media_updated(&playlist, &m1);
        vlc_playlist_notify_media_updated(&playlist, &unknown);

        assert_eq!(
            *log_upd.lock().unwrap(),
            vec![Event::Updated(1, vec![id2]), Event::Updated(0, vec![id1])]
        );
    }
}
