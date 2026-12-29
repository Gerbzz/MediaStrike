//! Pure-Rust port of `videolan/vlc` `src/playlist/control.c`.
//!
//! Upstream provenance:
//! - Source: `src/playlist/control.c` (with supporting contracts from `src/playlist/control.h`,
//!   `src/playlist/playlist.h`, `src/playlist/notify.h`, `include/vlc_playlist.h`, and
//!   `src/playlist/randomizer.c`)
//! - Copyright (C) 2018 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::fmt;

use crate::prelude::*;

/// Playlist repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaybackRepeat {
    /// Do not repeat (`VLC_PLAYLIST_PLAYBACK_REPEAT_NONE`).
    #[default]
    None,
    /// Repeat the current item (`VLC_PLAYLIST_PLAYBACK_REPEAT_CURRENT`).
    Current,
    /// Repeat the entire playlist (`VLC_PLAYLIST_PLAYBACK_REPEAT_ALL`).
    All,
}

impl PlaybackRepeat {
    /// Human-readable OSD state label matching upstream `vlc_playlist_PlaybackRepeatChanged`.
    pub const fn osd_label(self) -> &'static str {
        match self {
            Self::None => "Off",
            Self::All => "All",
            Self::Current => "One",
        }
    }
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaybackOrder {
    /// Sequential order (`VLC_PLAYLIST_PLAYBACK_ORDER_NORMAL`).
    #[default]
    Normal,
    /// Shuffled random order (`VLC_PLAYLIST_PLAYBACK_ORDER_RANDOM`).
    Random,
}

impl PlaybackOrder {
    /// Human-readable OSD state label matching upstream `vlc_playlist_PlaybackOrderChanged`.
    pub const fn osd_label(self) -> &'static str {
        match self {
            Self::Normal => "Off",
            Self::Random => "On",
        }
    }
}

/// Action taken when a media item stops (`enum vlc_playlist_media_stopped_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MediaStoppedAction {
    /// Continue to the next media item if available (`VLC_PLAYLIST_MEDIA_STOPPED_CONTINUE`).
    #[default]
    Continue,
    /// Stop playback even if a next media item exists (`VLC_PLAYLIST_MEDIA_STOPPED_STOP`).
    Stop,
    /// Exit after stopping (`VLC_PLAYLIST_MEDIA_STOPPED_EXIT`).
    Exit,
}

/// Minimal media descriptor (`input_item_t`) attached to a playlist item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaItem {
    pub uri: String,
    pub title: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl MediaItem {
    pub fn new(uri: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            title: title.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Playlist entry (`vlc_playlist_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistItem {
    pub id: u64,
    pub media: MediaItem,
}

impl PlaylistItem {
    pub fn new(id: u64, media: MediaItem) -> Self {
        Self { id, media }
    }
}

/// Snapshot of playlist navigation state (`struct vlc_playlist_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PlaylistState {
    pub current: Option<usize>,
    pub has_prev: bool,
    pub has_next: bool,
}

/// Events emitted by playlist control transitions (`struct vlc_playlist_callbacks`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PlaylistEvent {
    PlaybackRepeatChanged(PlaybackRepeat),
    PlaybackOrderChanged(PlaybackOrder),
    CurrentIndexChanged(Option<usize>),
    HasPrevChanged(bool),
    HasNextChanged(bool),
}

/// Observer receiving playlist control notifications (`vlc_playlist_listener_id`).
pub trait PlaylistListener {
    fn on_event(&mut self, event: &PlaylistEvent);
}

/// Recording listener useful for UI bridges and tests.
#[derive(Debug, Clone, Default)]
pub struct RecordingListener {
    pub events: Vec<PlaylistEvent>,
}

impl PlaylistListener for RecordingListener {
    fn on_event(&mut self, event: &PlaylistEvent) {
        self.events.push(event.clone());
    }
}

/// Player control sink invoked by `vlc_playlist_control` operations.
pub trait PlayerControl {
    /// Set the active media on the player (`vlc_player_SetCurrentMedia`).
    fn set_current_media(&mut self, media: Option<&MediaItem>) -> VlcResult<()>;

    /// Set the queued next media on the player (`vlc_player_SetNextMedia`).
    fn set_next_media(&mut self, media: Option<&MediaItem>);

    /// Display an OSD status message (`vlc_player_osd_Message`).
    fn osd_message(&mut self, message: &str);
}

/// Default in-memory `PlayerControl` tracking current/next media URIs and OSD messages.
#[derive(Debug, Clone, Default)]
pub struct BufferedPlayer {
    pub current_media: Option<MediaItem>,
    pub next_media: Option<MediaItem>,
    pub osd_messages: Vec<String>,
    pub fail_next_set_current: bool,
}

impl PlayerControl for BufferedPlayer {
    fn set_current_media(&mut self, media: Option<&MediaItem>) -> VlcResult<()> {
        if self.fail_next_set_current {
            self.fail_next_set_current = false;
            return Err(VlcError::Generic("player rejected current media".to_owned()));
        }
        self.current_media = media.cloned();
        Ok(())
    }

    fn set_next_media(&mut self, media: Option<&MediaItem>) {
        self.next_media = media.cloned();
    }

    fn osd_message(&mut self, message: &str) {
        self.osd_messages.push(message.to_owned());
    }
}

/// Incremental Fisher-Yates playlist randomizer (`struct randomizer`).
///
/// Mirrors the invariants of VLC's `src/playlist/randomizer.c`:
/// - Never selects an item twice within a cycle
/// - Preserves backward history across `prev` / `next`
/// - Avoids repeating the last item of a cycle as the first item of the next cycle when looping
#[derive(Debug, Clone)]
pub struct PlaylistRandomizer {
    items: Vec<u64>,
    rng_state: u64,
    loop_enabled: bool,
    head: usize,
    next: usize,
    history: usize,
}

impl Default for PlaylistRandomizer {
    fn default() -> Self {
        Self::with_seed(0x5EED_CAFE_1234_5678)
    }
}

impl PlaylistRandomizer {
    const NOT_SAME_BEFORE: usize = 1;

    /// Create a randomizer with an explicit non-zero PRNG seed.
    pub fn with_seed(seed: u64) -> Self {
        Self {
            items: Vec::new(),
            rng_state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
            loop_enabled: false,
            head: 0,
            next: 0,
            history: 0,
        }
    }

    fn next_rand(&mut self) -> u64 {
        // SplitMix64 step for deterministic, dependency-free PRNG.
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Return the number of items managed by the randomizer (`randomizer_Count`).
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Enable or disable loop mode (`randomizer_SetLoop`).
    pub fn set_loop(&mut self, loop_enabled: bool) {
        self.loop_enabled = loop_enabled;
    }

    /// Clear all items and reset cursors (`randomizer_Clear`).
    pub fn clear(&mut self) {
        self.items.clear();
        self.head = 0;
        self.next = 0;
        self.history = 0;
    }

    /// Add item IDs at the current history boundary (`randomizer_Add`).
    pub fn add(&mut self, ids: &[u64]) {
        if ids.is_empty() {
            return;
        }
        self.items.splice(self.history..self.history, ids.iter().copied());
        if self.next > self.history {
            self.next += ids.len();
        }
        self.history += ids.len();
    }

    fn determine_one(&mut self, avoid_last_n: usize) {
        let len = self.items.len();
        debug_assert!(self.head < len);
        debug_assert!(len - self.head > avoid_last_n);
        let range_len = len - self.head - avoid_last_n;
        let selected = self.head + ((self.next_rand() as usize) % range_len);
        if selected >= self.history {
            self.items[self.history..=selected].rotate_right(1);
            self.items.swap(self.head, self.history);
            self.history += 1;
        } else {
            self.items.swap(self.head, selected);
        }
        self.head += 1;
    }

    fn auto_reshuffle(&mut self) {
        if self.items.is_empty() {
            return;
        }
        self.head = 0;
        self.next = 0;
        self.history = 0;
        let mut avoid_last_n = Self::NOT_SAME_BEFORE.min(self.items.len() - 1);
        while avoid_last_n > 0 {
            self.determine_one(avoid_last_n);
            avoid_last_n -= 1;
        }
    }

    /// Indicate whether a previous item is available (`randomizer_HasPrev`).
    pub fn has_prev(&self) -> bool {
        if !self.loop_enabled {
            return self.next > 1;
        }
        let len = self.items.len();
        if len == 0 {
            return false;
        }
        (self.next + len - self.history) % len != 1
    }

    /// Indicate whether a next item is available (`randomizer_HasNext`).
    pub fn has_next(&self) -> bool {
        !self.items.is_empty() && (self.loop_enabled || self.next < self.items.len())
    }

    /// Peek at the previous item ID without advancing (`randomizer_PeekPrev`).
    pub fn peek_prev(&self) -> Option<u64> {
        if !self.has_prev() {
            return None;
        }
        let len = self.items.len();
        let index = (self.next + len - 2) % len;
        self.items.get(index).copied()
    }

    /// Peek at the next item ID without advancing `next` (`randomizer_PeekNext`).
    pub fn peek_next(&mut self) -> Option<u64> {
        if !self.has_next() {
            return None;
        }
        if self.next == self.items.len() && self.next == self.history {
            self.auto_reshuffle();
        }
        if self.next == self.head {
            self.determine_one(0);
        }
        self.items.get(self.next).copied()
    }

    /// Step backward to the previous item ID (`randomizer_Prev`).
    pub fn prev(&mut self) -> Option<u64> {
        let item = self.peek_prev()?;
        self.next = if self.next > 0 {
            self.next - 1
        } else {
            self.items.len() - 1
        };
        Some(item)
    }

    /// Step forward to the next item ID (`randomizer_Next`).
    pub fn next(&mut self) -> Option<u64> {
        let item = self.peek_next()?;
        self.next += 1;
        if self.next == self.items.len() && self.next != self.head {
            self.next = 0;
        }
        Some(item)
    }

    /// Force-select a specific item ID (`randomizer_Select`).
    pub fn select(&mut self, item_id: u64) -> VlcResult<()> {
        let mut index = self
            .items
            .iter()
            .position(|&id| id == item_id)
            .ok_or_else(|| VlcError::NotFound(format!("randomizer item {item_id}")))?;
        let len = self.items.len();

        if self.history > 0 && index >= self.history {
            if index > self.history {
                self.items[self.history..=index].rotate_right(1);
                index = self.history;
            }
            self.history = (self.history + 1) % len;
        }

        if index >= self.head {
            self.items.swap(index, self.head);
            self.head += 1;
        } else if index < len - 1 {
            self.items[index..self.head].rotate_left(1);
        }

        self.next = self.head;
        Ok(())
    }
}

/// Core playlist playback controller (`vlc_playlist_t` control state & methods).
///
/// Exclusive `&mut self` access in Rust models the upstream `vlc_playlist_AssertLocked`
/// invariant statically at compile time.
pub struct PlaylistController<P: PlayerControl = BufferedPlayer, L: PlaylistListener = RecordingListener>
{
    pub player: P,
    pub listener: L,
    items: Vec<PlaylistItem>,
    randomizer: PlaylistRandomizer,
    current: Option<usize>,
    has_prev: bool,
    has_next: bool,
    repeat: PlaybackRepeat,
    order: PlaybackOrder,
    stopped_action: MediaStoppedAction,
    idgen: u64,
}

impl Default for PlaylistController<BufferedPlayer, RecordingListener> {
    fn default() -> Self {
        Self::new(BufferedPlayer::default(), RecordingListener::default())
    }
}

impl<P: PlayerControl + fmt::Debug, L: PlaylistListener + fmt::Debug> fmt::Debug
    for PlaylistController<P, L>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlaylistController")
            .field("items_len", &self.items.len())
            .field("current", &self.current)
            .field("has_prev", &self.has_prev)
            .field("has_next", &self.has_next)
            .field("repeat", &self.repeat)
            .field("order", &self.order)
            .field("stopped_action", &self.stopped_action)
            .field("player", &self.player)
            .field("listener", &self.listener)
            .finish()
    }
}

impl<P: PlayerControl, L: PlaylistListener> PlaylistController<P, L> {
    /// Create a new playlist controller with the given player sink and event listener.
    pub fn new(player: P, listener: L) -> Self {
        Self {
            player,
            listener,
            items: Vec::new(),
            randomizer: PlaylistRandomizer::default(),
            current: None,
            has_prev: false,
            has_next: false,
            repeat: PlaybackRepeat::None,
            order: PlaybackOrder::Normal,
            stopped_action: MediaStoppedAction::Continue,
            idgen: 1,
        }
    }

    /// Create a new playlist controller with a deterministic randomizer seed.
    pub fn with_seed(player: P, listener: L, seed: u64) -> Self {
        let mut ctrl = Self::new(player, listener);
        ctrl.randomizer = PlaylistRandomizer::with_seed(seed);
        ctrl
    }

    /// Append media items to the playlist, syncing randomizer and navigation flags.
    pub fn push_media(&mut self, media_items: impl IntoIterator<Item = MediaItem>) {
        let mut new_ids = Vec::new();
        for media in media_items {
            let id = self.idgen;
            self.idgen = self.idgen.wrapping_add(1);
            self.items.push(PlaylistItem::new(id, media));
            new_ids.push(id);
        }
        if self.order == PlaybackOrder::Random && !new_ids.is_empty() {
            self.randomizer.add(&new_ids);
        }
        let state = self.save_state();
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();
        self.notify_state_changes(&state);
    }

    /// Read-only access to the playlist items.
    pub fn items(&self) -> &[PlaylistItem] {
        &self.items
    }

    /// Set the media-stopped action (`vlc_playlist_SetMediaStoppedAction`).
    pub fn set_media_stopped_action(&mut self, action: MediaStoppedAction) {
        self.stopped_action = action;
    }

    /// Get the current media-stopped action.
    pub fn media_stopped_action(&self) -> MediaStoppedAction {
        self.stopped_action
    }

    /// `vlc_playlist_GetPlaybackRepeat`.
    pub fn get_playback_repeat(&self) -> PlaybackRepeat {
        self.repeat
    }

    /// `vlc_playlist_GetPlaybackOrder`.
    pub fn get_playback_order(&self) -> PlaybackOrder {
        self.order
    }

    /// `vlc_playlist_SetPlaybackRepeat`.
    pub fn set_playback_repeat(&mut self, repeat: PlaybackRepeat) {
        if self.repeat == repeat {
            return;
        }
        self.repeat = repeat;
        self.playback_repeat_changed();
    }

    /// `vlc_playlist_SetPlaybackOrder`.
    pub fn set_playback_order(&mut self, order: PlaybackOrder) {
        if self.order == order {
            return;
        }
        self.order = order;
        self.playback_order_changed();
    }

    /// `vlc_playlist_SetCurrentMedia`.
    pub fn set_current_media(&mut self, index: Option<usize>) -> VlcResult<()> {
        let media = match index {
            Some(idx) => {
                let item = self.items.get(idx).ok_or_else(|| {
                    VlcError::InvalidArg(format!(
                        "playlist index {idx} out of bounds (len={})",
                        self.items.len()
                    ))
                })?;
                Some(&item.media)
            }
            None => None,
        };
        self.player.set_current_media(media)
    }

    /// `vlc_playlist_ComputeHasPrev`.
    pub fn compute_has_prev(&self) -> bool {
        match self.order {
            PlaybackOrder::Normal => self.normal_order_has_prev(),
            PlaybackOrder::Random => self.random_order_has_prev(),
        }
    }

    /// `vlc_playlist_ComputeHasNext`.
    pub fn compute_has_next(&self) -> bool {
        match self.order {
            PlaybackOrder::Normal => self.normal_order_has_next(),
            PlaybackOrder::Random => self.random_order_has_next(),
        }
    }

    /// `vlc_playlist_GetCurrentIndex`.
    pub fn get_current_index(&self) -> Option<usize> {
        self.current
    }

    /// `vlc_playlist_HasPrev`.
    pub fn has_prev(&self) -> bool {
        self.has_prev
    }

    /// `vlc_playlist_HasNext`.
    pub fn has_next(&self) -> bool {
        self.has_next
    }

    /// `vlc_playlist_Prev`.
    pub fn prev(&mut self) -> VlcResult<()> {
        if !self.compute_has_prev() {
            return Err(VlcError::Generic("no previous playlist item".to_owned()));
        }

        let index = self.get_prev_index()?;
        self.set_current_media(Some(index))?;

        if self.order == PlaybackOrder::Random {
            let selected = self.randomizer.prev();
            debug_assert_eq!(selected, Some(self.items[index].id));
        }

        self.set_current_index(Some(index));
        self.player.osd_message("Previous");
        Ok(())
    }

    /// `vlc_playlist_Next`.
    pub fn next(&mut self) -> VlcResult<()> {
        if !self.compute_has_next() {
            return Err(VlcError::Generic("no next playlist item".to_owned()));
        }

        let index = self.get_next_index()?;
        self.set_current_media(Some(index))?;

        if self.order == PlaybackOrder::Random {
            let selected = self.randomizer.next();
            debug_assert_eq!(selected, Some(self.items[index].id));
        }

        self.set_current_index(Some(index));
        self.player.osd_message("Next");
        Ok(())
    }

    /// `vlc_playlist_GoTo`.
    pub fn go_to(&mut self, index: Option<usize>) -> VlcResult<()> {
        if let Some(idx) = index {
            if idx >= self.items.len() {
                return Err(VlcError::InvalidArg(format!(
                    "playlist index {idx} out of bounds (len={})",
                    self.items.len()
                )));
            }
        }

        self.set_current_media(index)?;

        if let Some(idx) = index {
            if self.order == PlaybackOrder::Random {
                let id = self.items[idx].id;
                self.randomizer.select(id)?;
            }
        }

        self.set_current_index(index);
        Ok(())
    }

    /// `vlc_playlist_UpdateNextMedia`.
    pub fn update_next_media(&mut self) {
        let media = match self.stopped_action {
            MediaStoppedAction::Continue | MediaStoppedAction::Exit => {
                self.get_next_media_index()
                    .and_then(|idx| self.items.get(idx))
                    .map(|item| &item.media)
            }
            MediaStoppedAction::Stop => None,
        };
        self.player.set_next_media(media);
    }

    fn save_state(&self) -> PlaylistState {
        PlaylistState {
            current: self.current,
            has_prev: self.has_prev,
            has_next: self.has_next,
        }
    }

    fn notify_state_changes(&mut self, saved: &PlaylistState) {
        if saved.current != self.current {
            self.listener
                .on_event(&PlaylistEvent::CurrentIndexChanged(self.current));
        }
        if saved.has_prev != self.has_prev {
            self.listener
                .on_event(&PlaylistEvent::HasPrevChanged(self.has_prev));
        }
        if saved.has_next != self.has_next {
            self.listener
                .on_event(&PlaylistEvent::HasNextChanged(self.has_next));
        }
    }

    fn set_current_index(&mut self, index: Option<usize>) {
        let state = self.save_state();
        self.current = index;
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();
        self.notify_state_changes(&state);
    }

    fn playback_order_changed(&mut self) {
        if self.order == PlaybackOrder::Random {
            debug_assert_eq!(self.randomizer.count(), 0);
            if !self.items.is_empty() {
                let ids: Vec<u64> = self.items.iter().map(|item| item.id).collect();
                self.randomizer.add(&ids);
            }
            let loop_mode = self.repeat == PlaybackRepeat::All;
            self.randomizer.set_loop(loop_mode);
        } else {
            self.randomizer.clear();
        }

        let state = self.save_state();
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();

        self.listener
            .on_event(&PlaylistEvent::PlaybackOrderChanged(self.order));
        self.notify_state_changes(&state);

        let msg = format!("Random: {}", self.order.osd_label());
        self.player.osd_message(&msg);
    }

    fn playback_repeat_changed(&mut self) {
        if self.order == PlaybackOrder::Random {
            let loop_mode = self.repeat == PlaybackRepeat::All;
            self.randomizer.set_loop(loop_mode);
        }

        let state = self.save_state();
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();

        self.listener
            .on_event(&PlaylistEvent::PlaybackRepeatChanged(self.repeat));
        self.notify_state_changes(&state);

        let msg = format!("Loop: {}", self.repeat.osd_label());
        self.player.osd_message(&msg);
    }

    fn normal_order_has_prev(&self) -> bool {
        let Some(current) = self.current else {
            return false;
        };
        if self.repeat == PlaybackRepeat::All {
            return !self.items.is_empty();
        }
        current > 0
    }

    fn normal_order_get_prev_index(&self) -> VlcResult<usize> {
        let current = self
            .current
            .ok_or_else(|| VlcError::Generic("no current playlist item".to_owned()))?;
        match self.repeat {
            PlaybackRepeat::None | PlaybackRepeat::Current => current
                .checked_sub(1)
                .ok_or_else(|| VlcError::Generic("no previous item".to_owned())),
            PlaybackRepeat::All => {
                if self.items.is_empty() {
                    return Err(VlcError::Generic("playlist is empty".to_owned()));
                }
                if current == 0 {
                    Ok(self.items.len() - 1)
                } else {
                    Ok(current - 1)
                }
            }
        }
    }

    fn normal_order_has_next(&self) -> bool {
        if self.repeat == PlaybackRepeat::All {
            return !self.items.is_empty();
        }
        match self.current {
            None => !self.items.is_empty(),
            Some(current) => current + 1 < self.items.len(),
        }
    }

    fn normal_order_get_next_index(&self) -> VlcResult<usize> {
        match self.repeat {
            PlaybackRepeat::None | PlaybackRepeat::Current => match self.current {
                None => {
                    if self.items.is_empty() {
                        Err(VlcError::Generic("playlist is empty".to_owned()))
                    } else {
                        Ok(0)
                    }
                }
                Some(current) => {
                    if current + 1 < self.items.len() {
                        Ok(current + 1)
                    } else {
                        Err(VlcError::Generic("no next item".to_owned()))
                    }
                }
            },
            PlaybackRepeat::All => {
                if self.items.is_empty() {
                    return Err(VlcError::Generic("playlist is empty".to_owned()));
                }
                Ok(match self.current {
                    None => 0,
                    Some(current) => (current + 1) % self.items.len(),
                })
            }
        }
    }

    fn random_order_has_prev(&self) -> bool {
        self.randomizer.has_prev()
    }

    fn random_order_get_prev_index(&self) -> VlcResult<usize> {
        let prev_id = self
            .randomizer
            .peek_prev()
            .ok_or_else(|| VlcError::Generic("no previous random item".to_owned()))?;
        self.index_of_id(prev_id)
    }

    fn random_order_has_next(&self) -> bool {
        if self.repeat == PlaybackRepeat::All {
            return !self.items.is_empty();
        }
        self.randomizer.has_next()
    }

    fn random_order_get_next_index(&mut self) -> VlcResult<usize> {
        let next_id = self
            .randomizer
            .peek_next()
            .ok_or_else(|| VlcError::Generic("no next random item".to_owned()))?;
        self.index_of_id(next_id)
    }

    fn index_of_id(&self, id: u64) -> VlcResult<usize> {
        self.items
            .iter()
            .position(|item| item.id == id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist item id {id}")))
    }

    fn get_prev_index(&self) -> VlcResult<usize> {
        match self.order {
            PlaybackOrder::Normal => self.normal_order_get_prev_index(),
            PlaybackOrder::Random => self.random_order_get_prev_index(),
        }
    }

    fn get_next_index(&mut self) -> VlcResult<usize> {
        match self.order {
            PlaybackOrder::Normal => self.normal_order_get_next_index(),
            PlaybackOrder::Random => self.random_order_get_next_index(),
        }
    }

    fn get_next_media_index(&mut self) -> Option<usize> {
        if self.repeat == PlaybackRepeat::Current {
            return self.current;
        }
        if !self.compute_has_next() {
            return None;
        }
        self.get_next_index().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_media(n: usize) -> Vec<MediaItem> {
        (0..n)
            .map(|i| MediaItem::new(format!("file:///track_{i}.mkv"), format!("Track {i}")))
            .collect()
    }

    #[test]
    fn normal_order_navigation_and_repeat_modes() {
        let mut pl = PlaylistController::default();
        assert!(!pl.has_prev());
        assert!(!pl.has_next());
        assert!(pl.next().is_err());

        pl.push_media(sample_media(3));
        assert!(!pl.has_prev());
        assert!(pl.has_next());

        pl.next().unwrap();
        assert_eq!(pl.get_current_index(), Some(0));
        assert!(!pl.has_prev());
        assert!(pl.has_next());

        pl.next().unwrap();
        assert_eq!(pl.get_current_index(), Some(1));
        assert!(pl.has_prev());
        assert!(pl.has_next());

        pl.next().unwrap();
        assert_eq!(pl.get_current_index(), Some(2));
        assert!(pl.has_prev());
        assert!(!pl.has_next());
        assert!(pl.next().is_err());

        // Repeat All wraps forward from last -> 0 and backward from 0 -> last.
        pl.set_playback_repeat(PlaybackRepeat::All);
        assert!(pl.has_next());
        pl.next().unwrap();
        assert_eq!(pl.get_current_index(), Some(0));
        assert!(pl.has_prev());
        pl.prev().unwrap();
        assert_eq!(pl.get_current_index(), Some(2));
    }

    #[test]
    fn random_order_visits_all_items_once_and_supports_prev_and_goto() {
        let mut pl = PlaylistController::with_seed(
            BufferedPlayer::default(),
            RecordingListener::default(),
            42,
        );
        pl.push_media(sample_media(5));
        pl.set_playback_order(PlaybackOrder::Random);
        assert_eq!(
            pl.player.osd_messages.last().map(String::as_str),
            Some("Random: On")
        );

        let mut visited = Vec::new();
        while pl.has_next() {
            pl.next().unwrap();
            visited.push(pl.get_current_index().unwrap());
        }
        assert_eq!(visited.len(), 5);
        let mut sorted = visited.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, vec![0, 1, 2, 3, 4]);

        // Stepping back yields the reverse of the visited random order.
        pl.prev().unwrap();
        assert_eq!(pl.get_current_index(), Some(visited[3]));
        pl.prev().unwrap();
        assert_eq!(pl.get_current_index(), Some(visited[2]));

        // Explicit GoTo updates current index and clears cleanly when passing None.
        pl.go_to(Some(0)).unwrap();
        assert_eq!(pl.get_current_index(), Some(0));
        pl.go_to(None).unwrap();
        assert_eq!(pl.get_current_index(), None);
        assert!(pl.player.current_media.is_none());
    }

    #[test]
    fn update_next_media_respects_repeat_current_and_stopped_action() {
        let mut pl = PlaylistController::default();
        pl.push_media(sample_media(2));
        pl.go_to(Some(0)).unwrap();

        // Continue action queues item 1.
        pl.update_next_media();
        assert_eq!(
            pl.player.next_media.as_ref().map(|m| m.uri.as_str()),
            Some("file:///track_1.mkv")
        );

        // Repeat Current queues item 0 itself.
        pl.set_playback_repeat(PlaybackRepeat::Current);
        pl.update_next_media();
        assert_eq!(
            pl.player.next_media.as_ref().map(|m| m.uri.as_str()),
            Some("file:///track_0.mkv")
        );

        // Stop action clears queued next media regardless of repeat.
        pl.set_media_stopped_action(MediaStoppedAction::Stop);
        pl.update_next_media();
        assert!(pl.player.next_media.is_none());
    }

    #[test]
    fn failed_player_transition_preserves_playlist_state_and_emits_no_change() {
        let mut pl = PlaylistController::default();
        pl.push_media(sample_media(2));
        pl.go_to(Some(0)).unwrap();
        let events_before = pl.listener.events.len();

        pl.player.fail_next_set_current = true;
        assert!(pl.next().is_err());
        assert_eq!(pl.get_current_index(), Some(0));
        assert_eq!(pl.listener.events.len(), events_before);
    }

    #[test]
    fn repeat_and_order_notifications_and_osd_labels() {
        let mut pl = PlaylistController::default();
        pl.push_media(sample_media(2));
        // Position at the last item so has_prev is true and has_next is false.
        pl.go_to(Some(1)).unwrap();
        pl.listener.events.clear();

        // Setting the same repeat is a no-op.
        pl.set_playback_repeat(PlaybackRepeat::None);
        assert!(pl.listener.events.is_empty());

        pl.set_playback_repeat(PlaybackRepeat::All);
        assert_eq!(
            pl.listener.events,
            vec![
                PlaylistEvent::PlaybackRepeatChanged(PlaybackRepeat::All),
                PlaylistEvent::HasNextChanged(true),
            ]
        );
        assert_eq!(
            pl.player.osd_messages,
            vec!["Loop: All".to_owned()]
        );
    }
}
