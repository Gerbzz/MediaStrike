//! Pure-Rust port of `videolan/vlc` `src/playlist/shuffle.c`.
//!
//! Upstream provenance:
//! - File: `src/playlist/shuffle.c` (and internal playlist state contracts from
//!   `src/playlist/playlist.h`, `src/playlist/control.h`, `src/playlist/notify.h`)
//! - Copyright (C) 2018 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Implements Fisher-Yates playlist shuffling (`vlc_playlist_Shuffle`) with a
//! 48-bit linear congruential generator matching POSIX `nrand48(xsubi)`,
//! preserving the current item cursor, recomputing `has_prev`/`has_next`
//! navigation flags, and dispatching `on_items_reset` and state-change
//! notifications to registered playlist listeners.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::{VLC_TICK_INVALID, VlcError, VlcMeta, VlcResult, VlcTick};

/// POSIX 48-bit LCG multiplier (`0x5DEECE66D`).
const NRAND48_MULT: u64 = 0x5DEE_CE66_D;
/// POSIX 48-bit LCG additive constant (`0xB`).
const NRAND48_ADD: u64 = 0xB;
/// Mask for 48-bit state (`2^48 - 1`).
const NRAND48_MASK: u64 = (1_u64 << 48) - 1;

/// Repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Pure-Rust 48-bit LCG matching POSIX `nrand48(unsigned short xsubi[3])`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Nrand48 {
    state: u64,
}

impl Nrand48 {
    /// Construct from a 3x16-bit seed array `xsubi[3]` (little-endian word order).
    pub const fn from_xsubi(xsubi: [u16; 3]) -> Self {
        let state = ((xsubi[2] as u64) << 32) | ((xsubi[1] as u64) << 16) | (xsubi[0] as u64);
        Self {
            state: state & NRAND48_MASK,
        }
    }

    /// Export the current 48-bit state as `xsubi[3]`.
    pub const fn to_xsubi(&self) -> [u16; 3] {
        [
            (self.state & 0xFFFF) as u16,
            ((self.state >> 16) & 0xFFFF) as u16,
            ((self.state >> 32) & 0xFFFF) as u16,
        ]
    }

    /// Seed from standard-library runtime entropy (`vlc_rand_bytes(xsubi, sizeof(xsubi))`).
    pub fn from_entropy() -> Self {
        let mut hasher = RandomState::new().build_hasher();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        hasher.write_u128(nanos);
        let h1 = hasher.finish();

        let mut hasher2 = RandomState::new().build_hasher();
        hasher2.write_u64(h1);
        let h2 = hasher2.finish();

        let xsubi = [
            (h1 & 0xFFFF) as u16,
            ((h1 >> 16) & 0xFFFF) as u16,
            (h2 & 0xFFFF) as u16,
        ];
        Self::from_xsubi(xsubi)
    }

    /// Advance the 48-bit LCG and return a non-negative 31-bit integer in `[0, 2^31 - 1]`.
    pub fn next_u31(&mut self) -> u32 {
        self.state = self
            .state
            .wrapping_mul(NRAND48_MULT)
            .wrapping_add(NRAND48_ADD)
            & NRAND48_MASK;
        (self.state >> 17) as u32
    }
}

/// Playlist item (`vlc_playlist_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlaylistItem {
    pub id: u64,
    pub title: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VlcPlaylistItem {
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Saved snapshot of playlist cursor and navigation flags (`struct vlc_playlist_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaylistState {
    pub current: Option<usize>,
    pub has_prev: bool,
    pub has_next: bool,
}

/// Notification events emitted by `vlc_playlist_Shuffle` and state diffing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistEvent {
    ItemsReset(Vec<u64>),
    CurrentIndexChanged(Option<usize>),
    HasPrevChanged(bool),
    HasNextChanged(bool),
}

/// Listener callbacks mirroring `struct vlc_playlist_callbacks`.
pub trait PlaylistCallbacks {
    fn on_items_reset(&mut self, _items: &[VlcPlaylistItem]) {}
    fn on_current_index_changed(&mut self, _current: Option<usize>) {}
    fn on_has_prev_changed(&mut self, _has_prev: bool) {}
    fn on_has_next_changed(&mut self, _has_next: bool) {}
}

/// Playlist container (`struct vlc_playlist`).
pub struct VlcPlaylist {
    pub items: Vec<VlcPlaylistItem>,
    pub current: Option<usize>,
    pub has_prev: bool,
    pub has_next: bool,
    pub repeat: PlaybackRepeat,
    pub order: PlaybackOrder,
    pub randomizer_has_prev: bool,
    pub randomizer_has_next: bool,
    pub idgen: u64,
    pub locked: bool,
    listeners: Vec<Box<dyn PlaylistCallbacks>>,
}

impl Default for VlcPlaylist {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPlaylist {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            current: None,
            has_prev: false,
            has_next: false,
            repeat: PlaybackRepeat::None,
            order: PlaybackOrder::Normal,
            randomizer_has_prev: false,
            randomizer_has_next: false,
            idgen: 0,
            locked: true,
            listeners: Vec::new(),
        }
    }

    /// Append a new item with a monotonically increasing playlist item ID.
    pub fn push_media(&mut self, title: impl Into<String>) -> u64 {
        let id = self.idgen;
        self.idgen = self.idgen.wrapping_add(1);
        self.items.push(VlcPlaylistItem::new(id, title));
        self.has_prev = vlc_playlist_compute_has_prev(self);
        self.has_next = vlc_playlist_compute_has_next(self);
        id
    }

    /// Set the current item index, validating bounds and refreshing navigation flags.
    pub fn set_current(&mut self, index: Option<usize>) -> VlcResult<()> {
        if let Some(idx) = index {
            if idx >= self.items.len() {
                return Err(VlcError::InvalidArg(format!(
                    "playlist index {idx} out of bounds (len={})",
                    self.items.len()
                )));
            }
        }
        self.current = index;
        self.has_prev = vlc_playlist_compute_has_prev(self);
        self.has_next = vlc_playlist_compute_has_next(self);
        Ok(())
    }

    /// Register a notification callback listener.
    pub fn add_listener(&mut self, listener: Box<dyn PlaylistCallbacks>) {
        self.listeners.push(listener);
    }

    fn assert_locked(&self) {
        assert!(self.locked, "vlc_playlist_AssertLocked: playlist is not locked");
    }
}

/// Port of `vlc_playlist_IndexOf` (matches by unique playlist item ID).
pub fn vlc_playlist_index_of(playlist: &VlcPlaylist, item_id: u64) -> Option<usize> {
    playlist.assert_locked();
    playlist.items.iter().position(|item| item.id == item_id)
}

/// Port of `vlc_playlist_ComputeHasPrev`.
pub fn vlc_playlist_compute_has_prev(playlist: &VlcPlaylist) -> bool {
    playlist.assert_locked();
    match playlist.order {
        PlaybackOrder::Normal => {
            let Some(current) = playlist.current else {
                return false;
            };
            if playlist.repeat == PlaybackRepeat::All {
                !playlist.items.is_empty()
            } else {
                current > 0
            }
        }
        PlaybackOrder::Random => playlist.randomizer_has_prev,
    }
}

/// Port of `vlc_playlist_ComputeHasNext`.
pub fn vlc_playlist_compute_has_next(playlist: &VlcPlaylist) -> bool {
    playlist.assert_locked();
    match playlist.order {
        PlaybackOrder::Normal => {
            if playlist.repeat == PlaybackRepeat::All {
                return !playlist.items.is_empty();
            }
            match playlist.current {
                None => !playlist.items.is_empty(),
                Some(current) => current + 1 < playlist.items.len(),
            }
        }
        PlaybackOrder::Random => {
            if playlist.repeat == PlaybackRepeat::All {
                !playlist.items.is_empty()
            } else {
                playlist.randomizer_has_next
            }
        }
    }
}

/// Port of `vlc_playlist_state_Save`.
pub fn vlc_playlist_state_save(playlist: &VlcPlaylist) -> PlaylistState {
    PlaylistState {
        current: playlist.current,
        has_prev: playlist.has_prev,
        has_next: playlist.has_next,
    }
}

/// Port of `vlc_playlist_state_NotifyChanges`.
pub fn vlc_playlist_state_notify_changes(
    playlist: &mut VlcPlaylist,
    saved_state: &PlaylistState,
) {
    playlist.assert_locked();
    if saved_state.current != playlist.current {
        for listener in &mut playlist.listeners {
            listener.on_current_index_changed(playlist.current);
        }
    }
    if saved_state.has_prev != playlist.has_prev {
        for listener in &mut playlist.listeners {
            listener.on_has_prev_changed(playlist.has_prev);
        }
    }
    if saved_state.has_next != playlist.has_next {
        for listener in &mut playlist.listeners {
            listener.on_has_next_changed(playlist.has_next);
        }
    }
}

fn notify_items_reset(playlist: &mut VlcPlaylist) {
    playlist.assert_locked();
    let items_snapshot = &playlist.items;
    for listener in &mut playlist.listeners {
        listener.on_items_reset(items_snapshot);
    }
}

/// Port of `vlc_playlist_Shuffle` using runtime entropy for `xsubi[3]`.
pub fn vlc_playlist_shuffle(playlist: &mut VlcPlaylist) {
    let mut prng = Nrand48::from_entropy();
    vlc_playlist_shuffle_with_prng(playlist, &mut prng);
}

/// Deterministic variant of `vlc_playlist_Shuffle` seeded with `xsubi[3]`.
pub fn vlc_playlist_shuffle_with_seed(playlist: &mut VlcPlaylist, xsubi: [u16; 3]) {
    let mut prng = Nrand48::from_xsubi(xsubi);
    vlc_playlist_shuffle_with_prng(playlist, &mut prng);
}

fn vlc_playlist_shuffle_with_prng(playlist: &mut VlcPlaylist, prng: &mut Nrand48) {
    playlist.assert_locked();
    if playlist.items.len() < 2 {
        // Upstream note: `size_t` is unsigned, so the `size - 1` loop would be
        // incorrect for < 2 items; also no reset notification is emitted.
        return;
    }

    let current_id = playlist
        .current
        .and_then(|idx| playlist.items.get(idx))
        .map(|item| item.id);

    // Fisher-Yates shuffle
    for i in (1..playlist.items.len()).rev() {
        let selected = (prng.next_u31() as usize) % (i + 1);
        playlist.items.swap(i, selected);
    }

    let saved_state = if let Some(id) = current_id {
        let state = vlc_playlist_state_save(playlist);
        playlist.current = vlc_playlist_index_of(playlist, id);
        playlist.has_prev = vlc_playlist_compute_has_prev(playlist);
        playlist.has_next = vlc_playlist_compute_has_next(playlist);
        Some(state)
    } else {
        None
    };

    notify_items_reset(playlist);
    if let Some(state) = saved_state {
        vlc_playlist_state_notify_changes(playlist, &state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct EventRecorder {
        events: Arc<Mutex<Vec<PlaylistEvent>>>,
    }

    impl PlaylistCallbacks for EventRecorder {
        fn on_items_reset(&mut self, items: &[VlcPlaylistItem]) {
            let ids = items.iter().map(|item| item.id).collect();
            self.events
                .lock()
                .expect("events lock poisoned")
                .push(PlaylistEvent::ItemsReset(ids));
        }

        fn on_current_index_changed(&mut self, current: Option<usize>) {
            self.events
                .lock()
                .expect("events lock poisoned")
                .push(PlaylistEvent::CurrentIndexChanged(current));
        }

        fn on_has_prev_changed(&mut self, has_prev: bool) {
            self.events
                .lock()
                .expect("events lock poisoned")
                .push(PlaylistEvent::HasPrevChanged(has_prev));
        }

        fn on_has_next_changed(&mut self, has_next: bool) {
            self.events
                .lock()
                .expect("events lock poisoned")
                .push(PlaylistEvent::HasNextChanged(has_next));
        }
    }

    #[test]
    fn shuffle_noop_when_fewer_than_two_items() {
        let events = Arc::new(Mutex::new(Vec::new()));

        let mut empty = VlcPlaylist::new();
        empty.add_listener(Box::new(EventRecorder {
            events: Arc::clone(&events),
        }));
        vlc_playlist_shuffle_with_seed(&mut empty, [1, 2, 3]);
        assert!(empty.items.is_empty());
        assert!(events.lock().unwrap().is_empty());

        let mut single = VlcPlaylist::new();
        single.push_media("track-0");
        single.set_current(Some(0)).unwrap();
        single.add_listener(Box::new(EventRecorder {
            events: Arc::clone(&events),
        }));
        vlc_playlist_shuffle_with_seed(&mut single, [1, 2, 3]);
        assert_eq!(single.items.len(), 1);
        assert_eq!(single.current, Some(0));
        assert!(events.lock().unwrap().is_empty());
    }

    #[test]
    fn shuffle_two_items_moves_current_and_notifies_all_state_changes() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let mut playlist = VlcPlaylist::new();
        let id0 = playlist.push_media("track-0");
        let id1 = playlist.push_media("track-1");
        playlist.set_current(Some(0)).unwrap();
        assert!(!playlist.has_prev);
        assert!(playlist.has_next);

        playlist.add_listener(Box::new(EventRecorder {
            events: Arc::clone(&events),
        }));

        // With seed [0, 0, 0], first nrand48 output is (0xB >> 17) == 0,
        // so i=1 swaps index 1 with selected=0, moving track-0 to index 1.
        vlc_playlist_shuffle_with_seed(&mut playlist, [0, 0, 0]);

        assert_eq!(playlist.items[0].id, id1);
        assert_eq!(playlist.items[1].id, id0);
        assert_eq!(playlist.current, Some(1));
        assert!(playlist.has_prev);
        assert!(!playlist.has_next);

        let recorded = events.lock().unwrap();
        assert_eq!(
            *recorded,
            vec![
                PlaylistEvent::ItemsReset(vec![id1, id0]),
                PlaylistEvent::CurrentIndexChanged(Some(1)),
                PlaylistEvent::HasPrevChanged(true),
                PlaylistEvent::HasNextChanged(false),
            ]
        );
    }

    #[test]
    fn shuffle_preserves_items_and_updates_current_cursor_and_flags() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let mut playlist = VlcPlaylist::new();
        for i in 0..8 {
            playlist.push_media(format!("track-{i}"));
        }
        playlist.set_current(Some(0)).unwrap();
        assert!(!playlist.has_prev);
        assert!(playlist.has_next);

        let current_id = playlist.items[0].id;
        playlist.add_listener(Box::new(EventRecorder {
            events: Arc::clone(&events),
        }));

        vlc_playlist_shuffle_with_seed(&mut playlist, [0x1234, 0x5678, 0x9abc]);

        // Permutation check: all 8 unique IDs remain present.
        let mut ids: Vec<u64> = playlist.items.iter().map(|it| it.id).collect();
        ids.sort_unstable();
        assert_eq!(ids, (0..8).collect::<Vec<u64>>());

        // Current cursor still points to the same item ID.
        let new_idx = playlist.current.expect("current index should remain set");
        assert_eq!(playlist.items[new_idx].id, current_id);
        assert_eq!(playlist.has_prev, new_idx > 0);
        assert_eq!(playlist.has_next, new_idx + 1 < playlist.items.len());

        // First emitted notification is ItemsReset, followed only by changed state fields.
        let recorded = events.lock().unwrap();
        assert!(matches!(recorded.first(), Some(PlaylistEvent::ItemsReset(v)) if v.len() == 8));
        if new_idx != 0 {
            assert!(recorded.contains(&PlaylistEvent::CurrentIndexChanged(Some(new_idx))));
            assert!(recorded.contains(&PlaylistEvent::HasPrevChanged(true)));
        } else {
            assert!(!recorded.contains(&PlaylistEvent::CurrentIndexChanged(Some(0))));
        }
    }

    #[test]
    fn shuffle_without_current_emits_only_items_reset() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let mut playlist = VlcPlaylist::new();
        for i in 0..5 {
            playlist.push_media(format!("track-{i}"));
        }
        assert_eq!(playlist.current, None);
        playlist.add_listener(Box::new(EventRecorder {
            events: Arc::clone(&events),
        }));

        vlc_playlist_shuffle(&mut playlist);

        assert_eq!(playlist.current, None);
        let recorded = events.lock().unwrap();
        assert_eq!(recorded.len(), 1);
        assert!(matches!(&recorded[0], PlaylistEvent::ItemsReset(v) if v.len() == 5));
    }

    #[test]
    fn nrand48_matches_posix_lcg_sequence_and_bounds() {
        let mut rng = Nrand48::from_xsubi([0x330E, 0xABCD, 0x1234]);
        assert_eq!(rng.to_xsubi(), [0x330E, 0xABCD, 0x1234]);

        // Verify exact POSIX 48-bit recurrence:
        // state_0 = 0x1234_ABCD_330E
        // state_1 = (0x5DEECE66D * state_0 + 0xB) & ((1 << 48) - 1)
        let state_0: u64 = 0x1234_ABCD_330E;
        let expected_state_1 = (state_0.wrapping_mul(0x5DEE_CE66_D).wrapping_add(0xB))
            & ((1_u64 << 48) - 1);
        let expected_out_1 = (expected_state_1 >> 17) as u32;

        assert_eq!(rng.next_u31(), expected_out_1);
        for _ in 0..64 {
            let v = rng.next_u31();
            assert!(v < (1_u32 << 31));
        }
    }
}
