//! Pure-Rust port of `videolan/vlc` `src/playlist/content.c`.
//!
//! Upstream provenance:
//! - File: `src/playlist/content.c` (and companion declarations from `content.h`,
//!   `playlist.h`, `item.h`, `notify.h`, `control.h`, `preparse.h`, `randomizer.h`,
//!   and `include/vlc_playlist.h`)
//! - Copyright (C) 2018 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GPL-2.0-or-later.

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Preparser option bitflags mirroring `<vlc_preparser.h>`.
pub const VLC_PREPARSER_TYPE_PARSE: u32 = 0x01;
pub const VLC_PREPARSER_TYPE_FETCHMETA_LOCAL: u32 = 0x02;
pub const VLC_PREPARSER_OPTION_SUBITEMS: u32 = 0x04;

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

/// Preparsing recursion depth (`enum vlc_playlist_preparsing`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPreparsing {
    #[default]
    Disabled,
    Enabled,
    Collapse,
    Recursive,
}

/// Action to execute when a media stops (`enum vlc_playlist_media_stopped_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistMediaStoppedAction {
    #[default]
    Continue,
    Stop,
    Exit,
}

/// Input item media type (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Media item (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub url: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub item_type: InputItemType,
    pub is_net: bool,
    pub preparsed: bool,
}

impl InputItem {
    pub fn new(url: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            item_type: InputItemType::File,
            is_net: false,
            preparsed: false,
        }
    }
}

/// Preparser request handle (`vlc_preparser_req`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPreparserReq {
    pub item: Arc<InputItem>,
    pub options: u32,
    pub cancelled: bool,
}

impl VlcPreparserReq {
    pub fn new(item: Arc<InputItem>, options: u32) -> Self {
        Self {
            item,
            options,
            cancelled: false,
        }
    }
}

/// Preparser queue/controller (`vlc_preparser_t`).
#[derive(Debug, Default)]
pub struct VlcPreparser {
    pub requests: Vec<Arc<Mutex<VlcPreparserReq>>>,
    pub cancel_all_calls: usize,
    pub cancel_req_calls: usize,
}

impl VlcPreparser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn submit(&mut self, req: Arc<Mutex<VlcPreparserReq>>) -> VlcResult<()> {
        self.requests.push(req);
        Ok(())
    }

    pub fn cancel(&mut self, req: &Arc<Mutex<VlcPreparserReq>>) {
        self.cancel_req_calls += 1;
        if let Ok(mut guard) = req.lock() {
            guard.cancelled = true;
        }
        self.requests.retain(|r| !Arc::ptr_eq(r, req));
    }

    pub fn cancel_all(&mut self) {
        self.cancel_all_calls += 1;
        for req in self.requests.drain(..) {
            if let Ok(mut guard) = req.lock() {
                guard.cancelled = true;
            }
        }
    }
}

/// Player endpoint state (`vlc_player_t`) updated by playlist content changes.
#[derive(Debug, Default)]
pub struct VlcPlayer {
    pub current_media: Option<Arc<InputItem>>,
    pub next_media: Option<Arc<InputItem>>,
    pub set_current_calls: usize,
    pub set_next_calls: usize,
}

impl VlcPlayer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_current_media(&mut self, media: Option<Arc<InputItem>>) -> VlcResult<()> {
        self.set_current_calls += 1;
        self.current_media = media;
        Ok(())
    }

    pub fn set_next_media(&mut self, media: Option<Arc<InputItem>>) {
        self.set_next_calls += 1;
        self.next_media = media;
    }
}

/// Playlist item (`vlc_playlist_item_t`).
#[derive(Debug)]
pub struct VlcPlaylistItem {
    pub media: Arc<InputItem>,
    pub id: u64,
    pub preparser_req: Mutex<Option<Arc<Mutex<VlcPreparserReq>>>>,
}

impl VlcPlaylistItem {
    pub fn new(media: Arc<InputItem>, id: u64) -> Self {
        Self {
            media,
            id,
            preparser_req: Mutex::new(None),
        }
    }

    pub fn media(&self) -> &Arc<InputItem> {
        &self.media
    }

    pub fn id(&self) -> u64 {
        self.id
    }
}

/// Randomizer helper (`struct randomizer`) managing on-demand Fisher-Yates playback.
#[derive(Debug, Clone)]
pub struct PlaylistRandomizer {
    pub items: Vec<Arc<VlcPlaylistItem>>,
    pub loop_mode: bool,
    pub head: usize,
    pub next: usize,
    pub history: usize,
    rng_state: u64,
}

impl Default for PlaylistRandomizer {
    fn default() -> Self {
        Self::new()
    }
}

impl PlaylistRandomizer {
    const NOT_SAME_BEFORE: usize = 1;

    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            loop_mode: false,
            head: 0,
            next: 0,
            history: 0,
            rng_state: 0x9E37_79B9_7F4A_7C15,
        }
    }

    pub fn with_seed(seed: u64) -> Self {
        let mut r = Self::new();
        r.rng_state = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        r
    }

    fn next_rand(&mut self) -> usize {
        // SplitMix64 step for deterministic, fast, lock-free pseudo-randomness.
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) as usize
    }

    pub fn set_loop(&mut self, loop_mode: bool) {
        self.loop_mode = loop_mode;
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.head = 0;
        self.next = 0;
        self.history = 0;
    }

    pub fn add(&mut self, items: &[Arc<VlcPlaylistItem>]) {
        if items.is_empty() {
            return;
        }
        self.items
            .splice(self.history..self.history, items.iter().cloned());
        if self.next > self.history {
            self.next += items.len();
        }
        self.history += items.len();
    }

    pub fn remove(&mut self, items: &[Arc<VlcPlaylistItem>]) {
        for item in items {
            if let Some(index) = self.items.iter().position(|entry| Arc::ptr_eq(entry, item)) {
                self.remove_at(index);
            }
        }
    }

    fn remove_at(&mut self, mut index: usize) {
        if index < self.next {
            self.next -= 1;
        }
        if index < self.head {
            self.items[index..self.head].rotate_left(1);
            self.head -= 1;
            index = self.head;
        }
        if index < self.history {
            self.items.swap(index, self.history - 1);
            index = self.history - 1;
            self.history -= 1;
        }
        self.items.remove(index);
    }

    pub fn has_prev(&self) -> bool {
        if !self.loop_mode {
            return self.next > 1;
        }
        if self.items.is_empty() {
            return false;
        }
        (self.next + self.items.len() - self.history) % self.items.len() != 1
    }

    pub fn has_next(&self) -> bool {
        self.loop_mode || self.next < self.items.len()
    }

    fn determine_one(&mut self, avoid_last_n: usize) {
        let range_len = self.items.len() - self.head - avoid_last_n;
        let selected = self.head + (self.next_rand() % range_len);
        self.items.swap(self.head, selected);
        if self.head == self.history {
            self.history += 1;
        }
        self.head += 1;
    }

    fn auto_reshuffle(&mut self) {
        debug_assert!(!self.items.is_empty());
        self.head = 0;
        self.next = 0;
        self.history = 0;
        let mut avoid_last_n = Self::NOT_SAME_BEFORE.min(self.items.len() - 1);
        while avoid_last_n > 0 {
            self.determine_one(avoid_last_n);
            avoid_last_n -= 1;
        }
    }

    pub fn peek_next(&mut self) -> Option<Arc<VlcPlaylistItem>> {
        if !self.has_next() || self.items.is_empty() {
            return None;
        }
        if self.next == self.items.len() && self.next == self.history {
            self.auto_reshuffle();
        }
        if self.next == self.head {
            self.determine_one(0);
        }
        self.items.get(self.next).cloned()
    }
}

/// Listener callback interface (`struct vlc_playlist_callbacks`).
pub trait VlcPlaylistCallbacks {
    fn on_items_reset(&mut self, _items: &[Arc<VlcPlaylistItem>]) {}
    fn on_items_added(&mut self, _index: usize, _items: &[Arc<VlcPlaylistItem>]) {}
    fn on_items_moved(&mut self, _index: usize, _count: usize, _target: usize) {}
    fn on_items_removed(&mut self, _index: usize, _count: usize) {}
    fn on_items_updated(&mut self, _index: usize, _items: &[Arc<VlcPlaylistItem>]) {}
    fn on_playback_repeat_changed(&mut self, _repeat: VlcPlaylistPlaybackRepeat) {}
    fn on_playback_order_changed(&mut self, _order: VlcPlaylistPlaybackOrder) {}
    fn on_current_index_changed(&mut self, _index: isize) {}
    fn on_has_prev_changed(&mut self, _has_prev: bool) {}
    fn on_has_next_changed(&mut self, _has_next: bool) {}
    fn on_media_stopped_action_changed(&mut self, _action: VlcPlaylistMediaStoppedAction) {}
}

/// Snapshot of playlist cursor/navigation flags (`struct vlc_playlist_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcPlaylistState {
    pub current: isize,
    pub has_prev: bool,
    pub has_next: bool,
}

pub type VlcPlaylistListenerId = u64;

/// Core playlist structure (`struct vlc_playlist`).
pub struct VlcPlaylist {
    pub player: VlcPlayer,
    pub parser: Option<VlcPreparser>,
    pub stopped_action: VlcPlaylistMediaStoppedAction,
    pub recursive: VlcPlaylistPreparsing,
    pub items: Vec<Arc<VlcPlaylistItem>>,
    pub randomizer: PlaylistRandomizer,
    pub current: isize,
    pub has_prev: bool,
    pub has_next: bool,
    pub repeat: VlcPlaylistPlaybackRepeat,
    pub order: VlcPlaylistPlaybackOrder,
    pub idgen: u64,
    listeners: Vec<(VlcPlaylistListenerId, Arc<Mutex<dyn VlcPlaylistCallbacks + Send>>)>,
    next_listener_id: VlcPlaylistListenerId,
}

impl Default for VlcPlaylist {
    fn default() -> Self {
        Self::new(VlcPlaylistPreparsing::Disabled, false)
    }
}

impl VlcPlaylist {
    pub fn new(recursive: VlcPlaylistPreparsing, enable_parser: bool) -> Self {
        Self {
            player: VlcPlayer::new(),
            parser: if enable_parser {
                Some(VlcPreparser::new())
            } else {
                None
            },
            stopped_action: VlcPlaylistMediaStoppedAction::Continue,
            recursive,
            items: Vec::new(),
            randomizer: PlaylistRandomizer::new(),
            current: -1,
            has_prev: false,
            has_next: false,
            repeat: VlcPlaylistPlaybackRepeat::None,
            order: VlcPlaylistPlaybackOrder::Normal,
            idgen: 0,
            listeners: Vec::new(),
            next_listener_id: 1,
        }
    }

    pub fn add_listener(
        &mut self,
        callbacks: Arc<Mutex<dyn VlcPlaylistCallbacks + Send>>,
        notify_current_state: bool,
    ) -> VlcPlaylistListenerId {
        let id = self.next_listener_id;
        self.next_listener_id += 1;
        if notify_current_state {
            if let Ok(mut cb) = callbacks.lock() {
                cb.on_items_reset(&self.items);
                cb.on_playback_repeat_changed(self.repeat);
                cb.on_playback_order_changed(self.order);
                cb.on_current_index_changed(self.current);
                cb.on_has_prev_changed(self.has_prev);
                cb.on_has_next_changed(self.has_next);
                cb.on_media_stopped_action_changed(self.stopped_action);
            }
        }
        self.listeners.push((id, callbacks));
        id
    }

    pub fn remove_listener(&mut self, id: VlcPlaylistListenerId) {
        self.listeners.retain(|(entry_id, _)| *entry_id != id);
    }

    pub fn set_playback_order(&mut self, order: VlcPlaylistPlaybackOrder) {
        if self.order == order {
            return;
        }
        self.order = order;
        if self.order == VlcPlaylistPlaybackOrder::Random {
            debug_assert_eq!(self.randomizer.count(), 0);
            if !self.items.is_empty() {
                self.randomizer.add(&self.items);
            }
            let loop_mode = self.repeat == VlcPlaylistPlaybackRepeat::All;
            self.randomizer.set_loop(loop_mode);
        } else {
            self.randomizer.clear();
        }
        let state = vlc_playlist_state_Save(self);
        self.has_prev = vlc_playlist_ComputeHasPrev(self);
        self.has_next = vlc_playlist_ComputeHasNext(self);
        notify_listeners(self, |cb| cb.on_playback_order_changed(self.order));
        vlc_playlist_state_NotifyChanges(self, &state);
    }

    pub fn set_playback_repeat(&mut self, repeat: VlcPlaylistPlaybackRepeat) {
        if self.repeat == repeat {
            return;
        }
        self.repeat = repeat;
        if self.order == VlcPlaylistPlaybackOrder::Random {
            let loop_mode = self.repeat == VlcPlaylistPlaybackRepeat::All;
            self.randomizer.set_loop(loop_mode);
        }
        let state = vlc_playlist_state_Save(self);
        self.has_prev = vlc_playlist_ComputeHasPrev(self);
        self.has_next = vlc_playlist_ComputeHasNext(self);
        notify_listeners(self, |cb| cb.on_playback_repeat_changed(self.repeat));
        vlc_playlist_state_NotifyChanges(self, &state);
    }

    pub fn set_current_index(&mut self, index: isize) {
        let state = vlc_playlist_state_Save(self);
        self.current = index;
        self.has_prev = vlc_playlist_ComputeHasPrev(self);
        self.has_next = vlc_playlist_ComputeHasNext(self);
        vlc_playlist_state_NotifyChanges(self, &state);
    }
}

fn notify_listeners<F>(playlist: &VlcPlaylist, mut f: F)
where
    F: FnMut(&mut dyn VlcPlaylistCallbacks),
{
    for (_, listener) in &playlist.listeners {
        if let Ok(mut cb) = listener.lock() {
            f(&mut *cb);
        }
    }
}

fn cancel_item_preparse(parser: Option<&mut VlcPreparser>, item: &VlcPlaylistItem) {
    if let Some(parser) = parser {
        if let Ok(mut guard) = item.preparser_req.lock() {
            if let Some(req) = guard.take() {
                parser.cancel(&req);
            }
        }
    }
}

pub fn vlc_playlist_state_Save(playlist: &VlcPlaylist) -> VlcPlaylistState {
    VlcPlaylistState {
        current: playlist.current,
        has_prev: playlist.has_prev,
        has_next: playlist.has_next,
    }
}

pub fn vlc_playlist_state_NotifyChanges(
    playlist: &VlcPlaylist,
    saved_state: &VlcPlaylistState,
) {
    if saved_state.current != playlist.current {
        let current = playlist.current;
        notify_listeners(playlist, |cb| cb.on_current_index_changed(current));
    }
    if saved_state.has_prev != playlist.has_prev {
        let has_prev = playlist.has_prev;
        notify_listeners(playlist, |cb| cb.on_has_prev_changed(has_prev));
    }
    if saved_state.has_next != playlist.has_next {
        let has_next = playlist.has_next;
        notify_listeners(playlist, |cb| cb.on_has_next_changed(has_next));
    }
}

pub fn vlc_playlist_ComputeHasPrev(playlist: &VlcPlaylist) -> bool {
    match playlist.order {
        VlcPlaylistPlaybackOrder::Normal => {
            if playlist.current == -1 {
                false
            } else if playlist.repeat == VlcPlaylistPlaybackRepeat::All {
                !playlist.items.is_empty()
            } else {
                playlist.current > 0
            }
        }
        VlcPlaylistPlaybackOrder::Random => playlist.randomizer.has_prev(),
    }
}

pub fn vlc_playlist_ComputeHasNext(playlist: &VlcPlaylist) -> bool {
    match playlist.order {
        VlcPlaylistPlaybackOrder::Normal => {
            if playlist.repeat == VlcPlaylistPlaybackRepeat::All {
                !playlist.items.is_empty()
            } else {
                playlist.current < (playlist.items.len() as isize) - 1
            }
        }
        VlcPlaylistPlaybackOrder::Random => {
            if playlist.repeat == VlcPlaylistPlaybackRepeat::All {
                !playlist.items.is_empty()
            } else {
                playlist.randomizer.has_next()
            }
        }
    }
}

pub fn vlc_playlist_SetCurrentMedia(playlist: &mut VlcPlaylist, index: isize) -> VlcResult<()> {
    let media = if index != -1 {
        playlist
            .items
            .get(index as usize)
            .map(|item| Arc::clone(&item.media))
    } else {
        None
    };
    playlist.player.set_current_media(media)
}

fn vlc_playlist_GetNextMediaIndex(playlist: &mut VlcPlaylist) -> isize {
    if playlist.repeat == VlcPlaylistPlaybackRepeat::Current {
        return playlist.current;
    }
    if !vlc_playlist_ComputeHasNext(playlist) {
        return -1;
    }
    match playlist.order {
        VlcPlaylistPlaybackOrder::Normal => match playlist.repeat {
            VlcPlaylistPlaybackRepeat::None | VlcPlaylistPlaybackRepeat::Current => {
                debug_assert!(playlist.current < (playlist.items.len() as isize) - 1);
                playlist.current + 1
            }
            VlcPlaylistPlaybackRepeat::All => {
                debug_assert!(!playlist.items.is_empty());
                (playlist.current + 1) % (playlist.items.len() as isize)
            }
        },
        VlcPlaylistPlaybackOrder::Random => {
            if let Some(next_item) = playlist.randomizer.peek_next() {
                vlc_playlist_IndexOf(playlist, &next_item)
            } else {
                -1
            }
        }
    }
}

pub fn vlc_playlist_UpdateNextMedia(playlist: &mut VlcPlaylist) {
    let media = match playlist.stopped_action {
        VlcPlaylistMediaStoppedAction::Continue | VlcPlaylistMediaStoppedAction::Exit => {
            let index = vlc_playlist_GetNextMediaIndex(playlist);
            if index != -1 {
                playlist
                    .items
                    .get(index as usize)
                    .map(|item| Arc::clone(&item.media))
            } else {
                None
            }
        }
        VlcPlaylistMediaStoppedAction::Stop => None,
    };
    playlist.player.set_next_media(media);
}

pub fn vlc_playlist_AutoPreparse(
    playlist: &mut VlcPlaylist,
    index: usize,
    mut parse_subitems: bool,
) {
    let Some(item) = playlist.items.get(index).cloned() else {
        return;
    };
    let Some(parser) = playlist.parser.as_mut() else {
        return;
    };
    if item.media.preparsed {
        return;
    }
    match playlist.recursive {
        VlcPlaylistPreparsing::Disabled => return,
        VlcPlaylistPreparsing::Enabled => parse_subitems = false,
        VlcPlaylistPreparsing::Collapse => {}
        VlcPlaylistPreparsing::Recursive => parse_subitems = true,
    }
    if item.media.is_net {
        return;
    }
    match item.media.item_type {
        InputItemType::Node
        | InputItemType::File
        | InputItemType::Directory
        | InputItemType::Playlist => {}
        _ => return,
    }

    let mut options = VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL;
    if parse_subitems {
        options |= VLC_PREPARSER_OPTION_SUBITEMS;
    }

    let req = Arc::new(Mutex::new(VlcPreparserReq::new(
        Arc::clone(&item.media),
        options,
    )));
    if let Ok(mut guard) = item.preparser_req.lock() {
        debug_assert!(guard.is_none());
        *guard = Some(Arc::clone(&req));
    }

    if parser.submit(req).is_err() {
        if let Ok(mut guard) = item.preparser_req.lock() {
            *guard = None;
        }
    }
}

/// Clear all items from the playlist vector without resetting state or notifying.
pub fn vlc_playlist_ClearItems(playlist: &mut VlcPlaylist) {
    playlist.items.clear();
}

fn vlc_playlist_ItemsReset(playlist: &mut VlcPlaylist) {
    if playlist.order == VlcPlaylistPlaybackOrder::Random {
        playlist.randomizer.clear();
    }

    let state = vlc_playlist_state_Save(playlist);

    playlist.current = -1;
    playlist.has_prev = vlc_playlist_ComputeHasPrev(playlist);
    playlist.has_next = vlc_playlist_ComputeHasNext(playlist);

    notify_listeners(playlist, |cb| cb.on_items_reset(&playlist.items));
    vlc_playlist_state_NotifyChanges(playlist, &state);
}

fn vlc_playlist_ItemsInserted(
    playlist: &mut VlcPlaylist,
    index: usize,
    count: usize,
    subitems: bool,
) {
    if playlist.order == VlcPlaylistPlaybackOrder::Random {
        playlist
            .randomizer
            .add(&playlist.items[index..index + count]);
    }

    let state = vlc_playlist_state_Save(playlist);

    if playlist.current >= index as isize {
        playlist.current += count as isize;
    }
    playlist.has_prev = vlc_playlist_ComputeHasPrev(playlist);
    playlist.has_next = vlc_playlist_ComputeHasNext(playlist);

    notify_listeners(playlist, |cb| {
        cb.on_items_added(index, &playlist.items[index..index + count])
    });
    vlc_playlist_state_NotifyChanges(playlist, &state);

    for i in index..index + count {
        vlc_playlist_AutoPreparse(playlist, i, subitems);
    }
}

fn vlc_playlist_ItemsMoved(
    playlist: &mut VlcPlaylist,
    index: usize,
    count: usize,
    target: usize,
) {
    let state = vlc_playlist_state_Save(playlist);

    if playlist.current != -1 {
        let current = playlist.current as usize;
        if index < target {
            if current >= index && current < index + count {
                // current item belongs to the moved block
                playlist.current += (target - index) as isize;
            } else if current >= index + count && current < target + count {
                // current item was shifted backwards to the moved block
                playlist.current -= count as isize;
            }
        } else if current >= index && current < index + count {
            // current item belongs to the moved block
            playlist.current -= (index - target) as isize;
        } else if current >= target && current < index {
            // current item was shifted forward to the moved block
            playlist.current += count as isize;
        }
    }

    playlist.has_prev = vlc_playlist_ComputeHasPrev(playlist);
    playlist.has_next = vlc_playlist_ComputeHasNext(playlist);

    notify_listeners(playlist, |cb| cb.on_items_moved(index, count, target));
    vlc_playlist_state_NotifyChanges(playlist, &state);
}

fn vlc_playlist_ItemsRemoving(playlist: &mut VlcPlaylist, index: usize, count: usize) {
    if playlist.order == VlcPlaylistPlaybackOrder::Random {
        playlist
            .randomizer
            .remove(&playlist.items[index..index + count]);
    }
}

/// Update playlist state after removing a slice; returns whether the current media changed.
fn vlc_playlist_ItemsRemoved(playlist: &mut VlcPlaylist, index: usize, count: usize) -> bool {
    let state = vlc_playlist_state_Save(playlist);

    let mut current_media_changed = false;
    if playlist.current != -1 {
        let current = playlist.current as usize;
        if current >= index && current < index + count {
            // current item has been removed
            if index + count < playlist.items.len() {
                // select the first item after the removed block
                playlist.current = index as isize;
            } else {
                // no more items
                playlist.current = -1;
            }
            current_media_changed = true;
        } else if current >= index + count {
            playlist.current -= count as isize;
        }
    }

    playlist.has_prev = vlc_playlist_ComputeHasPrev(playlist);
    playlist.has_next = vlc_playlist_ComputeHasNext(playlist);

    notify_listeners(playlist, |cb| cb.on_items_removed(index, count));
    vlc_playlist_state_NotifyChanges(playlist, &state);

    current_media_changed
}

fn vlc_playlist_ItemReplaced(playlist: &mut VlcPlaylist, index: usize) {
    let state = vlc_playlist_state_Save(playlist);

    playlist.has_prev = vlc_playlist_ComputeHasPrev(playlist);
    playlist.has_next = vlc_playlist_ComputeHasNext(playlist);

    notify_listeners(playlist, |cb| {
        cb.on_items_updated(index, &playlist.items[index..index + 1])
    });
    vlc_playlist_state_NotifyChanges(playlist, &state);

    vlc_playlist_AutoPreparse(playlist, index, false);
}

/// Return the number of items in the playlist.
pub fn vlc_playlist_Count(playlist: &VlcPlaylist) -> usize {
    playlist.items.len()
}

/// Return the playlist item at `index`, if in range.
pub fn vlc_playlist_Get(playlist: &VlcPlaylist, index: usize) -> Option<&Arc<VlcPlaylistItem>> {
    playlist.items.get(index)
}

/// Return the index of `item` by instance identity, or `-1` if not found.
pub fn vlc_playlist_IndexOf(playlist: &VlcPlaylist, item: &VlcPlaylistItem) -> isize {
    playlist
        .items
        .iter()
        .position(|entry| std::ptr::eq(&**entry, item))
        .map_or(-1, |idx| idx as isize)
}

/// Return the index of the first playlist item referencing `media`, or `-1` if not found.
pub fn vlc_playlist_IndexOfMedia(playlist: &VlcPlaylist, media: &InputItem) -> isize {
    playlist
        .items
        .iter()
        .position(|entry| std::ptr::eq(&*entry.media, media))
        .map_or(-1, |idx| idx as isize)
}

/// Return the index of the playlist item with `id`, or `-1` if not found.
pub fn vlc_playlist_IndexOfId(playlist: &VlcPlaylist, id: u64) -> isize {
    playlist
        .items
        .iter()
        .position(|entry| entry.id == id)
        .map_or(-1, |idx| idx as isize)
}

/// Clear the playlist, cancelling pending preparsing and resetting player current media.
pub fn vlc_playlist_Clear(playlist: &mut VlcPlaylist) {
    let _ = playlist.player.set_current_media(None);

    if let Some(parser) = playlist.parser.as_mut() {
        parser.cancel_all();
    }

    vlc_playlist_ClearItems(playlist);
    vlc_playlist_ItemsReset(playlist);
}

fn vlc_playlist_MediaToItems(
    playlist: &mut VlcPlaylist,
    media: &[Arc<InputItem>],
) -> Vec<Arc<VlcPlaylistItem>> {
    let mut items = Vec::with_capacity(media.len());
    for m in media {
        let id = playlist.idgen;
        playlist.idgen += 1;
        items.push(Arc::new(VlcPlaylistItem::new(Arc::clone(m), id)));
    }
    items
}

/// Insert a slice of media items at `index` (must be `<= vlc_playlist_Count`).
pub fn vlc_playlist_Insert(
    playlist: &mut VlcPlaylist,
    index: usize,
    media: &[Arc<InputItem>],
) -> VlcResult<()> {
    if index > playlist.items.len() {
        return Err(VlcError::InvalidArg(format!(
            "insert index {index} out of bounds (len {})",
            playlist.items.len()
        )));
    }
    if media.is_empty() {
        return Ok(());
    }

    let count = media.len();
    let new_items = vlc_playlist_MediaToItems(playlist, media);
    playlist.items.splice(index..index, new_items);

    vlc_playlist_ItemsInserted(playlist, index, count, true);
    vlc_playlist_UpdateNextMedia(playlist);

    Ok(())
}

/// Insert a single media item at `index`.
pub fn vlc_playlist_InsertOne(
    playlist: &mut VlcPlaylist,
    index: usize,
    media: Arc<InputItem>,
) -> VlcResult<()> {
    vlc_playlist_Insert(playlist, index, &[media])
}

/// Append a slice of media items at the end of the playlist.
pub fn vlc_playlist_Append(playlist: &mut VlcPlaylist, media: &[Arc<InputItem>]) -> VlcResult<()> {
    let size = vlc_playlist_Count(playlist);
    vlc_playlist_Insert(playlist, size, media)
}

/// Append a single media item at the end of the playlist.
pub fn vlc_playlist_AppendOne(playlist: &mut VlcPlaylist, media: Arc<InputItem>) -> VlcResult<()> {
    vlc_playlist_Append(playlist, &[media])
}

/// Move a slice `[index .. index + count]` so its new start index is `target`.
pub fn vlc_playlist_Move(playlist: &mut VlcPlaylist, index: usize, count: usize, target: usize) {
    assert!(
        index
            .checked_add(count)
            .is_some_and(|end| end <= playlist.items.len())
    );
    assert!(
        target
            .checked_add(count)
            .is_some_and(|end| end <= playlist.items.len())
    );
    if count == 0 {
        return;
    }

    if index < target {
        playlist.items[index..target + count].rotate_left(count);
    } else if index > target {
        playlist.items[target..index + count].rotate_right(count);
    }

    vlc_playlist_ItemsMoved(playlist, index, count, target);
    vlc_playlist_UpdateNextMedia(playlist);
}

/// Move a single item at `index` to `target`.
pub fn vlc_playlist_MoveOne(playlist: &mut VlcPlaylist, index: usize, target: usize) {
    vlc_playlist_Move(playlist, index, 1, target);
}

/// Remove `count` items starting at `index`.
pub fn vlc_playlist_Remove(playlist: &mut VlcPlaylist, index: usize, count: usize) {
    assert!(index < playlist.items.len());
    assert!(
        index
            .checked_add(count)
            .is_some_and(|end| end <= playlist.items.len())
    );
    if count == 0 {
        return;
    }

    vlc_playlist_ItemsRemoving(playlist, index, count);

    for item in &playlist.items[index..index + count] {
        cancel_item_preparse(playlist.parser.as_mut(), item);
    }

    playlist.items.drain(index..index + count);

    let current_media_changed = vlc_playlist_ItemsRemoved(playlist, index, count);
    if current_media_changed {
        let current = playlist.current;
        let _ = vlc_playlist_SetCurrentMedia(playlist, current);
    } else {
        vlc_playlist_UpdateNextMedia(playlist);
    }
}

/// Remove a single item at `index`.
pub fn vlc_playlist_RemoveOne(playlist: &mut VlcPlaylist, index: usize) {
    vlc_playlist_Remove(playlist, index, 1);
}

fn vlc_playlist_Replace(
    playlist: &mut VlcPlaylist,
    index: usize,
    media: Arc<InputItem>,
) -> VlcResult<()> {
    if index >= playlist.items.len() {
        return Err(VlcError::InvalidArg(format!(
            "replace index {index} out of bounds (len {})",
            playlist.items.len()
        )));
    }

    let id = playlist.idgen;
    playlist.idgen += 1;
    let item = Arc::new(VlcPlaylistItem::new(media, id));

    if playlist.order == VlcPlaylistPlaybackOrder::Random {
        let old_slice = [Arc::clone(&playlist.items[index])];
        playlist.randomizer.remove(&old_slice);
        let new_slice = [Arc::clone(&item)];
        playlist.randomizer.add(&new_slice);
    }

    cancel_item_preparse(playlist.parser.as_mut(), &playlist.items[index]);
    playlist.items[index] = item;

    vlc_playlist_ItemReplaced(playlist, index);
    Ok(())
}

/// Expand the item at `index`, replacing it with `media` (or removing it if `media` is empty).
pub fn vlc_playlist_Expand(
    playlist: &mut VlcPlaylist,
    index: usize,
    media: &[Arc<InputItem>],
) -> VlcResult<()> {
    if index >= playlist.items.len() {
        return Err(VlcError::InvalidArg(format!(
            "expand index {index} out of bounds (len {})",
            playlist.items.len()
        )));
    }

    if media.is_empty() {
        vlc_playlist_RemoveOne(playlist, index);
    } else {
        vlc_playlist_Replace(playlist, index, Arc::clone(&media[0]))?;

        if media.len() > 1 {
            let extra_items = vlc_playlist_MediaToItems(playlist, &media[1..]);
            let extra_count = extra_items.len();
            playlist.items.splice(index + 1..index + 1, extra_items);
            vlc_playlist_ItemsInserted(playlist, index + 1, extra_count, false);
        }

        if index as isize == playlist.current {
            let current = playlist.current;
            let _ = vlc_playlist_SetCurrentMedia(playlist, current);
        } else {
            vlc_playlist_UpdateNextMedia(playlist);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct TestCallbacks {
        events: Vec<String>,
    }

    impl VlcPlaylistCallbacks for TestCallbacks {
        fn on_items_reset(&mut self, items: &[Arc<VlcPlaylistItem>]) {
            self.events.push(format!("reset:{}", items.len()));
        }

        fn on_items_added(&mut self, index: usize, items: &[Arc<VlcPlaylistItem>]) {
            self.events.push(format!("added:{index}:{}", items.len()));
        }

        fn on_items_moved(&mut self, index: usize, count: usize, target: usize) {
            self.events.push(format!("moved:{index}:{count}:{target}"));
        }

        fn on_items_removed(&mut self, index: usize, count: usize) {
            self.events.push(format!("removed:{index}:{count}"));
        }

        fn on_items_updated(&mut self, index: usize, items: &[Arc<VlcPlaylistItem>]) {
            self.events.push(format!("updated:{index}:{}", items.len()));
        }

        fn on_current_index_changed(&mut self, index: isize) {
            self.events.push(format!("current:{index}"));
        }

        fn on_has_prev_changed(&mut self, has_prev: bool) {
            self.events.push(format!("has_prev:{has_prev}"));
        }

        fn on_has_next_changed(&mut self, has_next: bool) {
            self.events.push(format!("has_next:{has_next}"));
        }
    }

    fn make_media(n: usize) -> Vec<Arc<InputItem>> {
        (0..n)
            .map(|i| Arc::new(InputItem::new(format!("vlc://item-{i}"), format!("item-{i}"))))
            .collect()
    }

    #[test]
    fn insert_and_lookup_indices() {
        let mut pl = VlcPlaylist::default();
        let cb = Arc::new(Mutex::new(TestCallbacks::default()));
        pl.add_listener(cb.clone(), false);

        let media = make_media(5);
        vlc_playlist_Append(&mut pl, &media[0..3]).unwrap();
        vlc_playlist_InsertOne(&mut pl, 1, Arc::clone(&media[3])).unwrap();
        vlc_playlist_Insert(&mut pl, 2, &media[4..5]).unwrap();

        assert_eq!(vlc_playlist_Count(&pl), 5);
        assert_eq!(vlc_playlist_IndexOfMedia(&pl, &media[0]), 0);
        assert_eq!(vlc_playlist_IndexOfMedia(&pl, &media[3]), 1);
        assert_eq!(vlc_playlist_IndexOfMedia(&pl, &media[4]), 2);
        assert_eq!(vlc_playlist_IndexOfMedia(&pl, &media[1]), 3);
        assert_eq!(vlc_playlist_IndexOfMedia(&pl, &media[2]), 4);

        let third = Arc::clone(vlc_playlist_Get(&pl, 2).unwrap());
        assert_eq!(vlc_playlist_IndexOf(&pl, &third), 2);
        assert_eq!(vlc_playlist_IndexOfId(&pl, third.id()), 2);
        assert_eq!(vlc_playlist_IndexOfId(&pl, 9999), -1);

        let unrelated = InputItem::new("vlc://other", "other");
        assert_eq!(vlc_playlist_IndexOfMedia(&pl, &unrelated), -1);

        let events = &cb.lock().unwrap().events;
        assert!(events.contains(&"added:0:3".to_string()));
        assert!(events.contains(&"added:1:1".to_string()));
        assert!(events.contains(&"added:2:1".to_string()));
        assert!(events.contains(&"has_next:true".to_string()));
    }

    #[test]
    fn move_updates_order_and_current_index() {
        let mut pl = VlcPlaylist::default();
        let media = make_media(10);
        vlc_playlist_Append(&mut pl, &media).unwrap();

        // Set current inside moved block {3,4,5,6}, move to target 5.
        pl.set_current_index(4);
        vlc_playlist_Move(&mut pl, 3, 4, 5);
        assert_eq!(pl.current, 6);
        assert!(Arc::ptr_eq(&vlc_playlist_Get(&pl, 6).unwrap().media, &media[4]));
        assert!(Arc::ptr_eq(&vlc_playlist_Get(&pl, 3).unwrap().media, &media[7]));
        assert!(Arc::ptr_eq(&vlc_playlist_Get(&pl, 5).unwrap().media, &media[3]));

        // Move back to original position; current moves with it.
        vlc_playlist_Move(&mut pl, 5, 4, 3);
        assert_eq!(pl.current, 4);
        assert!(Arc::ptr_eq(&vlc_playlist_Get(&pl, 4).unwrap().media, &media[4]));

        // Current shifted forward when a later slice moves before it.
        pl.set_current_index(2);
        vlc_playlist_MoveOne(&mut pl, 5, 1);
        assert_eq!(pl.current, 3);
        assert!(Arc::ptr_eq(&vlc_playlist_Get(&pl, 3).unwrap().media, &media[2]));
    }

    #[test]
    fn remove_and_clear_update_current_and_preparser() {
        let mut pl = VlcPlaylist::new(VlcPlaylistPreparsing::Enabled, true);
        let cb = Arc::new(Mutex::new(TestCallbacks::default()));
        pl.add_listener(cb.clone(), false);

        let media = make_media(5);
        vlc_playlist_Append(&mut pl, &media).unwrap();
        assert_eq!(pl.parser.as_ref().unwrap().requests.len(), 5);

        pl.set_current_index(3);
        // Remove before current -> current shifts left by count.
        vlc_playlist_Remove(&mut pl, 0, 2);
        assert_eq!(vlc_playlist_Count(&pl), 3);
        assert_eq!(pl.current, 1);
        assert_eq!(pl.parser.as_ref().unwrap().cancel_req_calls, 2);

        // Remove current at index 1 when index + count < new len? (1+1 < 2 is false, so -1).
        vlc_playlist_RemoveOne(&mut pl, 1);
        assert_eq!(vlc_playlist_Count(&pl), 2);
        assert_eq!(pl.current, -1);
        assert!(pl.player.current_media.is_none());

        // Clear remaining items.
        vlc_playlist_Clear(&mut pl);
        assert_eq!(vlc_playlist_Count(&pl), 0);
        assert_eq!(pl.current, -1);
        assert!(!pl.has_prev);
        assert!(!pl.has_next);
        assert_eq!(pl.parser.as_ref().unwrap().cancel_all_calls, 1);

        let events = &cb.lock().unwrap().events;
        assert!(events.contains(&"removed:0:2".to_string()));
        assert!(events.contains(&"reset:0".to_string()));
    }

    #[test]
    fn expand_replaces_and_inserts_subitems() {
        let mut pl = VlcPlaylist::default();
        let media = make_media(6);
        vlc_playlist_Append(&mut pl, &media[0..3]).unwrap();
        pl.set_current_index(1);

        // Expand index 1 into 3 items: replaces [1] with media[3], inserts media[4..6].
        vlc_playlist_Expand(&mut pl, 1, &media[3..6]).unwrap();
        assert_eq!(vlc_playlist_Count(&pl), 5);
        assert_eq!(pl.current, 1);
        assert!(Arc::ptr_eq(&vlc_playlist_Get(&pl, 0).unwrap().media, &media[0]));
        assert!(Arc::ptr_eq(&vlc_playlist_Get(&pl, 1).unwrap().media, &media[3]));
        assert!(Arc::ptr_eq(&vlc_playlist_Get(&pl, 2).unwrap().media, &media[4]));
        assert!(Arc::ptr_eq(&vlc_playlist_Get(&pl, 3).unwrap().media, &media[5]));
        assert!(Arc::ptr_eq(&vlc_playlist_Get(&pl, 4).unwrap().media, &media[2]));
        assert!(Arc::ptr_eq(
            pl.player.current_media.as_ref().unwrap(),
            &media[3]
        ));

        // Expand with empty slice removes that item.
        vlc_playlist_Expand(&mut pl, 4, &[]).unwrap();
        assert_eq!(vlc_playlist_Count(&pl), 4);
    }

    #[test]
    fn random_order_content_operations() {
        let mut pl = VlcPlaylist::default();
        pl.set_playback_order(VlcPlaylistPlaybackOrder::Random);

        let media = make_media(4);
        vlc_playlist_Append(&mut pl, &media[0..3]).unwrap();
        assert_eq!(pl.randomizer.count(), 3);
        assert!(pl.has_next);

        // Replace via single-item expand keeps randomizer synchronized.
        vlc_playlist_Expand(&mut pl, 1, &media[3..4]).unwrap();
        assert_eq!(pl.randomizer.count(), 3);

        // Remove one updates randomizer too.
        vlc_playlist_RemoveOne(&mut pl, 0);
        assert_eq!(pl.randomizer.count(), 2);

        // Clear resets randomizer.
        vlc_playlist_Clear(&mut pl);
        assert_eq!(pl.randomizer.count(), 0);
        assert!(!pl.has_next);
        assert!(!pl.has_prev);
    }
}
