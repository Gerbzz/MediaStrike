//! Pure-Rust port of `videolan/vlc` `src/playlist/player.c`.
//!
//! Provenance:
//! - Upstream file: `src/playlist/player.c` (plus tightly coupled internal playlist/player
//!   contracts from `src/playlist/player.h`, `src/playlist/playlist.h`, `src/playlist/control.h`,
//!   and `src/playlist/notify.h`).
//! - Upstream copyright: Copyright (C) 2018 VLC authors and VideoLAN.
//! - License: LGPL-2.1-or-later.
//!
//! Bridges `VlcPlaylist` and `VlcPlayer`: initializes and destroys the owned player instance,
//! attaches the player listener callbacks that keep playlist cursor/state synchronized with
//! playback events, forwards transport controls (`start`, `stop`, `pause`, `resume`), and
//! manages `VlcPlaylistMediaStoppedAction` (`Continue`, `Stop`, `Exit`).

use crate::prelude::*;
use std::collections::VecDeque;

/// Lock mode passed to `vlc_player_new` (mirrors `enum vlc_player_lock_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerLockType {
    /// Standard non-reentrant player/playlist shared lock (`VLC_PLAYER_LOCK_NORMAL`).
    #[default]
    Normal,
    /// Reentrant lock mode (`VLC_PLAYER_LOCK_REENTRANT`).
    Reentrant,
}

/// Playback state of `VlcPlayer` (mirrors `enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Playlist repeat mode (mirrors `enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playlist playback order (mirrors `enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Action taken when a media finishes / stops (mirrors `enum vlc_playlist_media_stopped_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistMediaStoppedAction {
    /// Continue to the next media if available, or stop otherwise.
    #[default]
    Continue,
    /// Stop playback even when a next media exists.
    Stop,
    /// Request application shutdown (`libvlc_Quit`) when player reaches `Stopped`.
    Exit,
}

/// Media item descriptor (mirrors `input_item_t` fields used by playlist/player).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new(id: u64, uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id,
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }
}

/// Tree node of subitems discovered during playback or preparsing (mirrors `input_item_node_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemNode {
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    pub fn new(item: InputItem) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    pub fn with_children(mut self, children: Vec<InputItemNode>) -> Self {
        self.children = children;
        self
    }
}

/// Playlist entry wrapping an `InputItem` with a unique playlist item ID (mirrors `vlc_playlist_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlaylistItem {
    pub id: u64,
    pub media: InputItem,
}

impl VlcPlaylistItem {
    pub fn new(id: u64, media: InputItem) -> Self {
        Self { id, media }
    }
}

/// Snapshot of playlist cursor and navigation flags before an update (mirrors `struct vlc_playlist_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcPlaylistState {
    pub current: Option<usize>,
    pub has_prev: bool,
    pub has_next: bool,
}

/// Events emitted to playlist listeners (mirrors `struct vlc_playlist_callbacks`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcPlaylistEvent {
    ItemsReset {
        count: usize,
    },
    ItemsAdded {
        index: usize,
        count: usize,
    },
    ItemsUpdated {
        index: usize,
        count: usize,
    },
    CurrentIndexChanged {
        index: Option<usize>,
    },
    HasPrevChanged {
        has_prev: bool,
    },
    HasNextChanged {
        has_next: bool,
    },
    MediaStoppedActionChanged {
        action: VlcPlaylistMediaStoppedAction,
    },
}

/// Opaque handle to a registered player listener (mirrors `struct vlc_player_listener_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcPlayerListenerId(pub u64);

/// Opaque handle to a registered playlist listener (mirrors `struct vlc_playlist_listener_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcPlaylistListenerId(pub u64);

/// Callback flags indicating which player callbacks are active (mirrors `struct vlc_player_cbs`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcPlayerCallbacks {
    pub on_current_media_changed: bool,
    pub on_state_changed: bool,
    pub on_media_meta_changed: bool,
    pub on_length_changed: bool,
    pub on_media_subitems_changed: bool,
}

/// Static callback table equivalent to `player_callbacks` in `src/playlist/player.c`.
pub const PLAYER_CALLBACKS: VlcPlayerCallbacks = VlcPlayerCallbacks {
    on_current_media_changed: true,
    on_state_changed: true,
    on_media_meta_changed: true,
    on_length_changed: true,
    on_media_subitems_changed: true,
};

/// Minimal parent VLC object / libvlc instance handle (mirrors `vlc_object_t` / `libvlc_int_t`).
#[derive(Debug, Clone, Default)]
pub struct VlcObject {
    pub name: String,
    pub quit_requested: bool,
    pub quit_count: usize,
    pub fail_listener_registration: bool,
    pub fail_player_creation: bool,
}

impl VlcObject {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            quit_requested: false,
            quit_count: 0,
            fail_listener_registration: false,
            fail_player_creation: false,
        }
    }

    /// Mirrors `libvlc_Quit(vlc_object_instance(player))`.
    pub fn quit(&mut self) {
        self.quit_requested = true;
        self.quit_count += 1;
    }
}

/// Minimal randomizer state tracking selected/history/upcoming item IDs (mirrors `struct randomizer`).
#[derive(Debug, Clone, Default)]
pub struct PlaylistRandomizer {
    pub items: Vec<u64>,
    pub history: Vec<u64>,
    pub next_queue: VecDeque<u64>,
    pub loop_enabled: bool,
}

impl PlaylistRandomizer {
    pub fn add(&mut self, item_id: u64) {
        if !self.items.contains(&item_id) {
            self.items.push(item_id);
            self.next_queue.push_back(item_id);
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.history.clear();
        self.next_queue.clear();
    }

    /// Mirrors `randomizer_Select`: marks `item_id` as the active selected item.
    pub fn select(&mut self, item_id: u64) {
        if !self.items.contains(&item_id) {
            self.items.push(item_id);
        }
        self.next_queue.retain(|&id| id != item_id);
        if self.history.last().copied() != Some(item_id) {
            self.history.push(item_id);
        }
    }

    pub fn has_prev(&self) -> bool {
        self.history.len() > 1
    }

    pub fn has_next(&self) -> bool {
        if !self.next_queue.is_empty() {
            return true;
        }
        self.loop_enabled && !self.items.is_empty()
    }

    pub fn peek_next(&self) -> Option<u64> {
        if let Some(&id) = self.next_queue.front() {
            return Some(id);
        }
        if self.loop_enabled {
            return self.items.first().copied();
        }
        None
    }
}

/// Pure-Rust `vlc_player_t` model supporting lock ownership, state transitions,
/// current/next media tracking, and listener registration.
#[derive(Debug, Clone)]
pub struct VlcPlayer {
    pub lock_type: VlcPlayerLockType,
    lock_depth: usize,
    pub state: VlcPlayerState,
    pub current_media: Option<InputItem>,
    pub next_media: Option<InputItem>,
    listeners: Vec<(VlcPlayerListenerId, VlcPlayerCallbacks)>,
    next_listener_id: u64,
    pub libvlc: VlcObject,
    pub fail_next_add_listener: bool,
}

impl VlcPlayer {
    /// Mirrors `vlc_player_New(parent, lock_type)`.
    pub fn new(parent: &VlcObject, lock_type: VlcPlayerLockType) -> Option<Self> {
        if parent.fail_player_creation {
            return None;
        }
        Some(Self {
            lock_type,
            lock_depth: 0,
            state: VlcPlayerState::Stopped,
            current_media: None,
            next_media: None,
            listeners: Vec::new(),
            next_listener_id: 1,
            libvlc: parent.clone(),
            fail_next_add_listener: parent.fail_listener_registration,
        })
    }

    /// Mirrors `vlc_player_Lock`.
    pub fn lock(&mut self) -> VlcResult<()> {
        if self.lock_type == VlcPlayerLockType::Normal && self.lock_depth > 0 {
            return Err(VlcError::Generic(
                "non-reentrant player lock already held".to_owned(),
            ));
        }
        self.lock_depth += 1;
        Ok(())
    }

    /// Mirrors `vlc_player_Unlock`.
    pub fn unlock(&mut self) -> VlcResult<()> {
        if self.lock_depth == 0 {
            return Err(VlcError::Generic("player lock is not held".to_owned()));
        }
        self.lock_depth -= 1;
        Ok(())
    }

    /// Mirrors `vlc_player_assert_locked`.
    pub fn is_locked(&self) -> bool {
        self.lock_depth > 0
    }

    /// Mirrors `vlc_player_AddListener`.
    pub fn add_listener(&mut self, cbs: VlcPlayerCallbacks) -> Option<VlcPlayerListenerId> {
        if !self.is_locked() || self.fail_next_add_listener {
            return None;
        }
        let id = VlcPlayerListenerId(self.next_listener_id);
        self.next_listener_id += 1;
        self.listeners.push((id, cbs));
        Some(id)
    }

    /// Mirrors `vlc_player_RemoveListener`.
    pub fn remove_listener(&mut self, listener_id: VlcPlayerListenerId) -> bool {
        if !self.is_locked() {
            return false;
        }
        let before = self.listeners.len();
        self.listeners.retain(|(id, _)| *id != listener_id);
        self.listeners.len() != before
    }

    pub fn listener_count(&self) -> usize {
        self.listeners.len()
    }

    /// Mirrors `vlc_player_GetCurrentMedia`.
    pub fn get_current_media(&self) -> Option<&InputItem> {
        self.current_media.as_ref()
    }

    /// Mirrors `vlc_player_SetCurrentMedia`.
    pub fn set_current_media(&mut self, media: Option<InputItem>) -> VlcResult<()> {
        self.current_media = media;
        Ok(())
    }

    /// Mirrors `vlc_player_SetNextMedia`.
    pub fn set_next_media(&mut self, media: Option<InputItem>) {
        self.next_media = media;
    }

    /// Mirrors `vlc_player_Start`.
    pub fn start(&mut self) -> VlcResult<()> {
        if self.current_media.is_none() {
            return Err(VlcError::Generic("no current media to start".to_owned()));
        }
        self.state = VlcPlayerState::Started;
        self.state = VlcPlayerState::Playing;
        Ok(())
    }

    /// Mirrors `vlc_player_Stop`.
    pub fn stop(&mut self) {
        if self.state != VlcPlayerState::Stopped {
            self.state = VlcPlayerState::Stopping;
            self.state = VlcPlayerState::Stopped;
        }
    }

    /// Mirrors `vlc_player_Pause`.
    pub fn pause(&mut self) {
        if matches!(self.state, VlcPlayerState::Playing | VlcPlayerState::Started) {
            self.state = VlcPlayerState::Paused;
        }
    }

    /// Mirrors `vlc_player_Resume`.
    pub fn resume(&mut self) {
        if self.state == VlcPlayerState::Paused {
            self.state = VlcPlayerState::Playing;
        }
    }

    /// Mirrors `vlc_object_instance(player)`.
    pub fn object_instance_mut(&mut self) -> &mut VlcObject {
        &mut self.libvlc
    }
}

/// Registered playlist listener entry storing recorded events.
#[derive(Debug, Clone)]
struct PlaylistListenerEntry {
    id: VlcPlaylistListenerId,
    events: Vec<VlcPlaylistEvent>,
}

/// Pure-Rust `vlc_playlist_t` state needed by `src/playlist/player.c` and its tests.
#[derive(Debug, Clone)]
pub struct VlcPlaylist {
    pub player: Option<VlcPlayer>,
    pub player_listener: Option<VlcPlayerListenerId>,
    pub stopped_action: VlcPlaylistMediaStoppedAction,
    pub items: Vec<VlcPlaylistItem>,
    pub randomizer: PlaylistRandomizer,
    pub current: Option<usize>,
    pub has_prev: bool,
    pub has_next: bool,
    pub repeat: VlcPlaylistPlaybackRepeat,
    pub order: VlcPlaylistPlaybackOrder,
    listeners: Vec<PlaylistListenerEntry>,
    next_listener_id: u64,
    idgen: u64,
}

impl Default for VlcPlaylist {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPlaylist {
    pub fn new() -> Self {
        Self {
            player: None,
            player_listener: None,
            stopped_action: VlcPlaylistMediaStoppedAction::Continue,
            items: Vec::new(),
            randomizer: PlaylistRandomizer::default(),
            current: None,
            has_prev: false,
            has_next: false,
            repeat: VlcPlaylistPlaybackRepeat::None,
            order: VlcPlaylistPlaybackOrder::Normal,
            listeners: Vec::new(),
            next_listener_id: 1,
            idgen: 1,
        }
    }

    /// Registers a playlist listener to capture `VlcPlaylistEvent`s.
    pub fn add_listener(&mut self) -> VlcPlaylistListenerId {
        let id = VlcPlaylistListenerId(self.next_listener_id);
        self.next_listener_id += 1;
        self.listeners.push(PlaylistListenerEntry {
            id,
            events: Vec::new(),
        });
        id
    }

    /// Returns all events observed by a given listener.
    pub fn listener_events(&self, id: VlcPlaylistListenerId) -> &[VlcPlaylistEvent] {
        self.listeners
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| entry.events.as_slice())
            .unwrap_or(&[])
    }

    /// Clears recorded events for a given listener.
    pub fn clear_listener_events(&mut self, id: VlcPlaylistListenerId) {
        if let Some(entry) = self.listeners.iter_mut().find(|e| e.id == id) {
            entry.events.clear();
        }
    }

    fn emit_event(&mut self, event: VlcPlaylistEvent) {
        for listener in &mut self.listeners {
            listener.events.push(event.clone());
        }
    }

    /// Appends a media item to the playlist and updates navigation flags.
    pub fn push_media(&mut self, media: InputItem) -> u64 {
        let item_id = self.idgen;
        self.idgen += 1;
        let item = VlcPlaylistItem::new(item_id, media);
        let index = self.items.len();
        self.items.push(item);
        if self.order == VlcPlaylistPlaybackOrder::Random {
            self.randomizer.add(item_id);
        }
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();
        self.emit_event(VlcPlaylistEvent::ItemsAdded { index, count: 1 });
        item_id
    }

    /// Mirrors `vlc_playlist_Lock` (delegates to shared `player` lock).
    pub fn lock(&mut self) -> VlcResult<()> {
        let player = self
            .player
            .as_mut()
            .ok_or(VlcError::NoObj)?;
        player.lock()
    }

    /// Mirrors `vlc_playlist_Unlock`.
    pub fn unlock(&mut self) -> VlcResult<()> {
        let player = self
            .player
            .as_mut()
            .ok_or(VlcError::NoObj)?;
        player.unlock()
    }

    /// Mirrors `vlc_playlist_AssertLocked`: playlist and player share the same lock.
    pub fn assert_locked(&self) {
        let locked = self.player.as_ref().is_some_and(VlcPlayer::is_locked);
        assert!(locked, "playlist/player lock must be held");
    }

    /// Mirrors `vlc_playlist_IndexOfMedia`.
    pub fn index_of_media(&self, media: &InputItem) -> Option<usize> {
        self.items.iter().position(|item| item.media.id == media.id)
    }

    /// Mirrors `vlc_playlist_IndexOf`.
    pub fn index_of_id(&self, item_id: u64) -> Option<usize> {
        self.items.iter().position(|item| item.id == item_id)
    }

    /// Mirrors `vlc_playlist_ComputeHasPrev`.
    pub fn compute_has_prev(&self) -> bool {
        match self.order {
            VlcPlaylistPlaybackOrder::Normal => {
                let Some(current) = self.current else {
                    return false;
                };
                if self.repeat == VlcPlaylistPlaybackRepeat::All {
                    !self.items.is_empty()
                } else {
                    current > 0
                }
            }
            VlcPlaylistPlaybackOrder::Random => self.randomizer.has_prev(),
        }
    }

    /// Mirrors `vlc_playlist_ComputeHasNext`.
    pub fn compute_has_next(&self) -> bool {
        match self.order {
            VlcPlaylistPlaybackOrder::Normal => {
                if self.repeat == VlcPlaylistPlaybackRepeat::All {
                    !self.items.is_empty()
                } else {
                    match self.current {
                        None => !self.items.is_empty(),
                        Some(current) => current + 1 < self.items.len(),
                    }
                }
            }
            VlcPlaylistPlaybackOrder::Random => {
                if self.repeat == VlcPlaylistPlaybackRepeat::All {
                    !self.items.is_empty()
                } else {
                    self.randomizer.has_next()
                }
            }
        }
    }

    fn get_next_index(&self) -> Option<usize> {
        match self.order {
            VlcPlaylistPlaybackOrder::Normal => match self.repeat {
                VlcPlaylistPlaybackRepeat::None | VlcPlaylistPlaybackRepeat::Current => {
                    match self.current {
                        None if !self.items.is_empty() => Some(0),
                        Some(cur) if cur + 1 < self.items.len() => Some(cur + 1),
                        _ => None,
                    }
                }
                VlcPlaylistPlaybackRepeat::All => {
                    if self.items.is_empty() {
                        None
                    } else {
                        match self.current {
                            None => Some(0),
                            Some(cur) => Some((cur + 1) % self.items.len()),
                        }
                    }
                }
            },
            VlcPlaylistPlaybackOrder::Random => self
                .randomizer
                .peek_next()
                .and_then(|id| self.index_of_id(id)),
        }
    }

    fn get_next_media_index(&self) -> Option<usize> {
        if self.repeat == VlcPlaylistPlaybackRepeat::Current {
            return self.current;
        }
        if !self.compute_has_next() {
            return None;
        }
        self.get_next_index()
    }

    /// Mirrors `vlc_playlist_UpdateNextMedia`.
    pub fn update_next_media(&mut self) {
        self.assert_locked();
        let next_media = match self.stopped_action {
            VlcPlaylistMediaStoppedAction::Continue | VlcPlaylistMediaStoppedAction::Exit => self
                .get_next_media_index()
                .and_then(|idx| self.items.get(idx))
                .map(|item| item.media.clone()),
            VlcPlaylistMediaStoppedAction::Stop => None,
        };
        if let Some(player) = self.player.as_mut() {
            player.set_next_media(next_media);
        }
    }

    /// Mirrors `vlc_playlist_state_Save`.
    pub fn save_state(&self) -> VlcPlaylistState {
        VlcPlaylistState {
            current: self.current,
            has_prev: self.has_prev,
            has_next: self.has_next,
        }
    }

    /// Mirrors `vlc_playlist_state_NotifyChanges`.
    pub fn notify_state_changes(&mut self, saved: &VlcPlaylistState) {
        if saved.current != self.current {
            self.emit_event(VlcPlaylistEvent::CurrentIndexChanged {
                index: self.current,
            });
        }
        if saved.has_prev != self.has_prev {
            self.emit_event(VlcPlaylistEvent::HasPrevChanged {
                has_prev: self.has_prev,
            });
        }
        if saved.has_next != self.has_next {
            self.emit_event(VlcPlaylistEvent::HasNextChanged {
                has_next: self.has_next,
            });
        }
    }

    /// Mirrors `vlc_playlist_NotifyMediaUpdated`.
    pub fn notify_media_updated(&mut self, media: &InputItem) {
        self.assert_locked();
        if let Some(index) = self.index_of_media(media) {
            if let Some(item) = self.items.get_mut(index) {
                item.media = media.clone();
            }
            self.emit_event(VlcPlaylistEvent::ItemsUpdated { index, count: 1 });
        }
    }

    /// Mirrors `vlc_playlist_ExpandItemFromNode`.
    pub fn expand_item_from_node(&mut self, subitems: &InputItemNode) -> VlcResult<()> {
        self.assert_locked();
        let target_index = self
            .index_of_media(&subitems.item)
            .or(self.current)
            .ok_or_else(|| VlcError::NotFound("media to expand not in playlist".to_owned()))?;

        let mut flat = Vec::new();
        collect_node_children(subitems, &mut flat);
        if flat.is_empty() {
            return Ok(());
        }

        let insert_at = target_index + 1;
        let count = flat.len();
        let mut new_items = Vec::with_capacity(count);
        for media in flat {
            let id = self.idgen;
            self.idgen += 1;
            if self.order == VlcPlaylistPlaybackOrder::Random {
                self.randomizer.add(id);
            }
            new_items.push(VlcPlaylistItem::new(id, media));
        }

        self.items.splice(insert_at..insert_at, new_items);

        let saved = self.save_state();
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();
        self.emit_event(VlcPlaylistEvent::ItemsAdded {
            index: insert_at,
            count,
        });
        self.notify_state_changes(&saved);
        self.update_next_media();
        Ok(())
    }
}

fn collect_node_children(node: &InputItemNode, out: &mut Vec<InputItem>) {
    for child in &node.children {
        out.push(child.item.clone());
        collect_node_children(child, out);
    }
}

/// Callback: `player_on_current_media_changed` from `src/playlist/player.c`.
///
/// Keeps `playlist->current`, `has_prev`, `has_next`, randomizer selection, and
/// `next_media` synchronized whenever the player's active media changes.
pub fn player_on_current_media_changed(
    playlist: &mut VlcPlaylist,
    new_media: Option<&InputItem>,
) {
    /* the playlist and the player share the lock */
    playlist.assert_locked();

    let current_media_id = playlist
        .current
        .and_then(|idx| playlist.items.get(idx))
        .map(|item| item.media.id);

    if new_media.map(|m| m.id) == current_media_id {
        playlist.update_next_media();
        return;
    }

    let index = if let Some(media) = new_media {
        let found = playlist.index_of_media(media);
        if let Some(idx) = found {
            if playlist.order == VlcPlaylistPlaybackOrder::Random {
                let item_id = playlist.items[idx].id;
                playlist.randomizer.select(item_id);
            }
        }
        found
    } else {
        None
    };

    let state = playlist.save_state();

    playlist.current = index;
    playlist.has_prev = playlist.compute_has_prev();
    playlist.has_next = playlist.compute_has_next();

    playlist.notify_state_changes(&state);
    playlist.update_next_media();
}

/// Callback: `on_player_state_changed` from `src/playlist/player.c`.
///
/// Invokes `libvlc_Quit` when the player stops and `stopped_action == Exit`.
pub fn on_player_state_changed(playlist: &mut VlcPlaylist, new_state: VlcPlayerState) {
    if new_state == VlcPlayerState::Stopped
        && playlist.stopped_action == VlcPlaylistMediaStoppedAction::Exit
    {
        if let Some(player) = playlist.player.as_mut() {
            player.object_instance_mut().quit();
        }
    }
}

/// Callback: `on_player_media_meta_changed` from `src/playlist/player.c`.
pub fn on_player_media_meta_changed(playlist: &mut VlcPlaylist, media: &InputItem) {
    /* the playlist and the player share the lock */
    playlist.assert_locked();
    playlist.notify_media_updated(media);
}

/// Callback: `on_player_media_length_changed` from `src/playlist/player.c`.
pub fn on_player_media_length_changed(
    playlist: &mut VlcPlaylist,
    new_length: VlcTick,
) -> VlcResult<()> {
    /* the playlist and the player share the lock */
    playlist.assert_locked();

    let mut media = playlist
        .player
        .as_ref()
        .and_then(|p| p.get_current_media())
        .cloned()
        .ok_or_else(|| VlcError::NoObj)?;

    media.duration = new_length;
    if let Some(player) = playlist.player.as_mut() {
        player.current_media = Some(media.clone());
    }
    playlist.notify_media_updated(&media);
    Ok(())
}

/// Callback: `on_player_media_subitems_changed` from `src/playlist/player.c`.
pub fn on_player_media_subitems_changed(
    playlist: &mut VlcPlaylist,
    _media: &InputItem,
    subitems: &InputItemNode,
) -> VlcResult<()> {
    playlist.expand_item_from_node(subitems)
}

/// Initializes the playlist's player and registers the playlist player callbacks.
///
/// Mirrors `vlc_playlist_PlayerInit(vlc_playlist_t *playlist, vlc_object_t *parent)`.
pub fn vlc_playlist_player_init(playlist: &mut VlcPlaylist, parent: &VlcObject) -> bool {
    let Some(mut player) = VlcPlayer::new(parent, VlcPlayerLockType::Normal) else {
        return false;
    };

    if player.lock().is_err() {
        return false;
    }

    playlist.player = Some(player);
    /* the playlist and the player share the lock */
    playlist.assert_locked();

    let listener = playlist
        .player
        .as_mut()
        .and_then(|p| p.add_listener(PLAYER_CALLBACKS));

    if let Some(p) = playlist.player.as_mut() {
        let _ = p.unlock();
    }

    match listener {
        Some(listener_id) => {
            playlist.player_listener = Some(listener_id);
            true
        }
        None => {
            playlist.player = None;
            playlist.player_listener = None;
            false
        }
    }
}

/// Removes the player listener and destroys the playlist's player instance.
///
/// Mirrors `vlc_playlist_PlayerDestroy(vlc_playlist_t *playlist)`.
pub fn vlc_playlist_player_destroy(playlist: &mut VlcPlaylist) {
    if let Some(mut player) = playlist.player.take() {
        if player.lock().is_ok() {
            if let Some(listener_id) = playlist.player_listener.take() {
                player.remove_listener(listener_id);
            }
            let _ = player.unlock();
        }
    }
    playlist.player_listener = None;
}

/// Returns an immutable reference to the playlist's underlying player.
///
/// Mirrors `vlc_playlist_GetPlayer(vlc_playlist_t *playlist)`.
pub fn vlc_playlist_get_player(playlist: &VlcPlaylist) -> Option<&VlcPlayer> {
    playlist.player.as_ref()
}

/// Returns a mutable reference to the playlist's underlying player.
pub fn vlc_playlist_get_player_mut(playlist: &mut VlcPlaylist) -> Option<&mut VlcPlayer> {
    playlist.player.as_mut()
}

/// Starts playback on the playlist's player.
///
/// Mirrors `vlc_playlist_Start(vlc_playlist_t *playlist)`.
pub fn vlc_playlist_start(playlist: &mut VlcPlaylist) -> VlcResult<()> {
    let player = playlist.player.as_mut().ok_or(VlcError::NoObj)?;
    player.start()
}

/// Stops playback on the playlist's player.
///
/// Mirrors `vlc_playlist_Stop(vlc_playlist_t *playlist)`.
pub fn vlc_playlist_stop(playlist: &mut VlcPlaylist) {
    if let Some(player) = playlist.player.as_mut() {
        player.stop();
        on_player_state_changed(playlist, VlcPlayerState::Stopped);
    }
}

/// Pauses playback on the playlist's player.
///
/// Mirrors `vlc_playlist_Pause(vlc_playlist_t *playlist)`.
pub fn vlc_playlist_pause(playlist: &mut VlcPlaylist) {
    if let Some(player) = playlist.player.as_mut() {
        player.pause();
    }
}

/// Resumes playback on the playlist's player.
///
/// Mirrors `vlc_playlist_Resume(vlc_playlist_t *playlist)`.
pub fn vlc_playlist_resume(playlist: &mut VlcPlaylist) {
    if let Some(player) = playlist.player.as_mut() {
        player.resume();
    }
}

/// Sets the media-stopped action, updates the player's next media, and notifies listeners.
///
/// Mirrors `vlc_playlist_SetMediaStoppedAction(vlc_playlist_t *, enum vlc_playlist_media_stopped_action)`.
pub fn vlc_playlist_set_media_stopped_action(
    playlist: &mut VlcPlaylist,
    action: VlcPlaylistMediaStoppedAction,
) {
    playlist.assert_locked();
    playlist.stopped_action = action;
    playlist.update_next_media();
    playlist.emit_event(VlcPlaylistEvent::MediaStoppedActionChanged { action });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_destroy_lifecycle_and_failure_cleanup() {
        let mut playlist = VlcPlaylist::new();
        let parent = VlcObject::new("test-root");

        assert!(vlc_playlist_player_init(&mut playlist, &parent));
        let player = vlc_playlist_get_player(&playlist).expect("player initialized");
        assert_eq!(player.listener_count(), 1);
        assert!(!player.is_locked(), "init must unlock player before returning");

        vlc_playlist_player_destroy(&mut playlist);
        assert!(vlc_playlist_get_player(&playlist).is_none());
        assert!(playlist.player_listener.is_none());

        let mut failing_parent = VlcObject::new("fail-listener");
        failing_parent.fail_listener_registration = true;
        assert!(!vlc_playlist_player_init(&mut playlist, &failing_parent));
        assert!(vlc_playlist_get_player(&playlist).is_none());
    }

    #[test]
    fn current_media_changed_updates_cursor_flags_and_next_media() {
        let mut playlist = VlcPlaylist::new();
        let parent = VlcObject::new("test");
        assert!(vlc_playlist_player_init(&mut playlist, &parent));
        let lid = playlist.add_listener();

        let m1 = InputItem::new(101, "file:///a.mp4", "Track A");
        let m2 = InputItem::new(102, "file:///b.mp4", "Track B");
        let m3 = InputItem::new(103, "file:///c.mp4", "Track C");
        playlist.push_media(m1.clone());
        playlist.push_media(m2.clone());
        playlist.push_media(m3.clone());
        playlist.clear_listener_events(lid);

        playlist.lock().unwrap();

        // Transition to index 0 -> has_prev=false, has_next=true, next_media=m2
        player_on_current_media_changed(&mut playlist, Some(&m1));
        assert_eq!(playlist.current, Some(0));
        assert!(!playlist.has_prev);
        assert!(playlist.has_next);
        assert_eq!(
            vlc_playlist_get_player(&playlist)
                .and_then(|p| p.next_media.as_ref())
                .map(|m| m.id),
            Some(102)
        );
        assert_eq!(
            playlist.listener_events(lid),
            &[VlcPlaylistEvent::CurrentIndexChanged { index: Some(0) }]
        );

        // Same media again -> no index notification, next media still updated
        playlist.clear_listener_events(lid);
        player_on_current_media_changed(&mut playlist, Some(&m1));
        assert!(playlist.listener_events(lid).is_empty());

        // Move to index 1 -> has_prev=true, has_next=true, next_media=m3
        player_on_current_media_changed(&mut playlist, Some(&m2));
        assert_eq!(playlist.current, Some(1));
        assert!(playlist.has_prev);
        assert!(playlist.has_next);
        assert_eq!(
            vlc_playlist_get_player(&playlist)
                .and_then(|p| p.next_media.as_ref())
                .map(|m| m.id),
            Some(103)
        );
        assert_eq!(
            playlist.listener_events(lid),
            &[
                VlcPlaylistEvent::CurrentIndexChanged { index: Some(1) },
                VlcPlaylistEvent::HasPrevChanged { has_prev: true },
            ]
        );

        // Clear current media -> current=None, has_prev=false
        playlist.clear_listener_events(lid);
        player_on_current_media_changed(&mut playlist, None);
        assert_eq!(playlist.current, None);
        assert!(!playlist.has_prev);

        playlist.unlock().unwrap();
        vlc_playlist_player_destroy(&mut playlist);
    }

    #[test]
    fn media_stopped_action_controls_next_media_and_exit() {
        let mut playlist = VlcPlaylist::new();
        let parent = VlcObject::new("test");
        assert!(vlc_playlist_player_init(&mut playlist, &parent));
        let lid = playlist.add_listener();

        let m1 = InputItem::new(1, "file:///1.mkv", "One");
        let m2 = InputItem::new(2, "file:///2.mkv", "Two");
        playlist.push_media(m1.clone());
        playlist.push_media(m2.clone());

        playlist.lock().unwrap();
        player_on_current_media_changed(&mut playlist, Some(&m1));
        assert_eq!(
            vlc_playlist_get_player(&playlist)
                .and_then(|p| p.next_media.as_ref())
                .map(|m| m.id),
            Some(2)
        );

        playlist.clear_listener_events(lid);
        vlc_playlist_set_media_stopped_action(&mut playlist, VlcPlaylistMediaStoppedAction::Stop);
        assert!(
            vlc_playlist_get_player(&playlist)
                .and_then(|p| p.next_media.as_ref())
                .is_none(),
            "Stop action must clear player next_media"
        );
        assert_eq!(
            playlist.listener_events(lid),
            &[VlcPlaylistEvent::MediaStoppedActionChanged {
                action: VlcPlaylistMediaStoppedAction::Stop
            }]
        );

        // Stopping under Stop action does NOT quit libvlc
        on_player_state_changed(&mut playlist, VlcPlayerState::Stopped);
        assert!(!vlc_playlist_get_player(&playlist).unwrap().libvlc.quit_requested);

        // Exit action preloads next_media and quits when player reaches Stopped
        vlc_playlist_set_media_stopped_action(&mut playlist, VlcPlaylistMediaStoppedAction::Exit);
        assert_eq!(
            vlc_playlist_get_player(&playlist)
                .and_then(|p| p.next_media.as_ref())
                .map(|m| m.id),
            Some(2)
        );
        on_player_state_changed(&mut playlist, VlcPlayerState::Playing);
        assert!(!vlc_playlist_get_player(&playlist).unwrap().libvlc.quit_requested);
        on_player_state_changed(&mut playlist, VlcPlayerState::Stopped);
        assert!(vlc_playlist_get_player(&playlist).unwrap().libvlc.quit_requested);

        playlist.unlock().unwrap();
        vlc_playlist_player_destroy(&mut playlist);
    }

    #[test]
    fn meta_length_and_subitems_callbacks_update_playlist() {
        let mut playlist = VlcPlaylist::new();
        let parent = VlcObject::new("test");
        assert!(vlc_playlist_player_init(&mut playlist, &parent));
        let lid = playlist.add_listener();

        let mut root_media = InputItem::new(10, "file:///dir.m3u", "Root");
        playlist.push_media(root_media.clone());

        playlist.lock().unwrap();
        playlist
            .player
            .as_mut()
            .unwrap()
            .set_current_media(Some(root_media.clone()))
            .unwrap();
        player_on_current_media_changed(&mut playlist, Some(&root_media));
        playlist.clear_listener_events(lid);

        // Meta update
        root_media.meta.set("title", "Updated Root");
        on_player_media_meta_changed(&mut playlist, &root_media);
        assert_eq!(playlist.items[0].media.meta.get("title"), Some("Updated Root"));

        // Length update
        let len = vlc_tick_from_sec(42);
        on_player_media_length_changed(&mut playlist, len).unwrap();
        assert_eq!(playlist.items[0].media.duration, len);
        assert_eq!(
            playlist.listener_events(lid),
            &[
                VlcPlaylistEvent::ItemsUpdated { index: 0, count: 1 },
                VlcPlaylistEvent::ItemsUpdated { index: 0, count: 1 },
            ]
        );

        // Subitems expansion
        let sub = InputItemNode::new(root_media.clone()).with_children(vec![
            InputItemNode::new(InputItem::new(11, "file:///sub1.mp3", "Sub 1")),
            InputItemNode::new(InputItem::new(12, "file:///sub2.mp3", "Sub 2")),
        ]);
        on_player_media_subitems_changed(&mut playlist, &root_media, &sub).unwrap();
        assert_eq!(playlist.items.len(), 3);
        assert_eq!(playlist.items[1].media.id, 11);
        assert_eq!(playlist.items[2].media.id, 12);
        assert!(playlist.has_next);

        playlist.unlock().unwrap();
        vlc_playlist_player_destroy(&mut playlist);
    }

    #[test]
    fn transport_controls_and_random_mode_selection() {
        let mut playlist = VlcPlaylist::new();
        playlist.order = VlcPlaylistPlaybackOrder::Random;
        let parent = VlcObject::new("test");
        assert!(vlc_playlist_player_init(&mut playlist, &parent));

        let m1 = InputItem::new(1, "file:///1.flac", "1");
        let m2 = InputItem::new(2, "file:///2.flac", "2");
        let id1 = playlist.push_media(m1.clone());
        let id2 = playlist.push_media(m2.clone());

        playlist.lock().unwrap();
        playlist
            .player
            .as_mut()
            .unwrap()
            .set_current_media(Some(m1.clone()))
            .unwrap();
        player_on_current_media_changed(&mut playlist, Some(&m1));
        assert!(playlist.randomizer.history.contains(&id1));
        assert!(playlist.randomizer.next_queue.contains(&id2));
        playlist.unlock().unwrap();

        vlc_playlist_start(&mut playlist).unwrap();
        assert_eq!(
            vlc_playlist_get_player(&playlist).unwrap().state,
            VlcPlayerState::Playing
        );

        vlc_playlist_pause(&mut playlist);
        assert_eq!(
            vlc_playlist_get_player(&playlist).unwrap().state,
            VlcPlayerState::Paused
        );

        vlc_playlist_resume(&mut playlist);
        assert_eq!(
            vlc_playlist_get_player(&playlist).unwrap().state,
            VlcPlayerState::Playing
        );

        vlc_playlist_stop(&mut playlist);
        assert_eq!(
            vlc_playlist_get_player(&playlist).unwrap().state,
            VlcPlayerState::Stopped
        );

        vlc_playlist_player_destroy(&mut playlist);
    }
}
