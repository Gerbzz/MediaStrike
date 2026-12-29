//! Pure-Rust port of `videolan/vlc` `src/playlist/playlist.h`.
//!
//! Upstream provenance:
//! - File: `src/playlist/playlist.h`
//! - Copyright (C) 2018 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Defines the internal `VlcPlaylist` state structure (`struct vlc_playlist`),
//! playlist configuration enums, item vector and randomizer state, player lock
//! assertions (`vlc_playlist_assert_locked`), and mock player hooks used for
//! isolated playlist unit testing (`TEST_PLAYLIST`).

#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::prelude::*;

/// Sentinel value for `VlcPlaylist::current` when no item is selected (`-1` in C `ssize_t`).
pub const PLAYLIST_CURRENT_NONE: isize = -1;

/// Action taken when a media finishes or stops (`enum vlc_playlist_media_stopped_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistMediaStoppedAction {
    /// Continue to the next media (or stop if none), default behavior.
    #[default]
    Continue,
    /// Stop playback even if a next media is available.
    Stop,
    /// Exit the VLC instance.
    Exit,
}

/// Preparsing recursion depth for newly added playlist items (`enum vlc_playlist_preparsing`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPreparsing {
    /// Do not preparse items.
    #[default]
    Disabled,
    /// Auto-parse items without descending into sub-items.
    Enabled,
    /// Auto-parse sub-items to one level of depth.
    Collapse,
    /// Auto-parse all sub-items recursively.
    Recursive,
}

/// Playlist repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackRepeat {
    /// Play without repeating.
    #[default]
    None,
    /// Repeat the current item indefinitely.
    Current,
    /// Loop over the entire playlist.
    All,
}

/// Playlist playback ordering (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackOrder {
    /// Sequential order by index.
    #[default]
    Normal,
    /// Shuffled order managed by `PlaylistRandomizer`.
    Random,
}

/// Opaque input item representation (`input_item_t`) referenced by a playlist entry.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration,
            meta: VlcMeta::new(),
        }
    }
}

/// Playlist entry (`vlc_playlist_item_t`) pairing a unique playlist ID with its media.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlaylistItem {
    pub id: u64,
    pub media: InputItem,
}

impl VlcPlaylistItem {
    pub fn new(id: u64, media: InputItem) -> Self {
        Self { id, media }
    }
}

/// Vector of playlist items (`playlist_item_vector_t`).
pub type PlaylistItemVector = Vec<VlcPlaylistItem>;

/// Listener registration handle (`struct vlc_playlist_listener_id`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlaylistListenerId {
    pub id: u64,
    pub name: String,
    pub active: bool,
}

impl VlcPlaylistListenerId {
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            active: true,
        }
    }
}

/// Player listener token (`struct vlc_player_listener_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcPlayerListenerId(pub u64);

/// Preparser handle placeholder (`vlc_preparser_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPreparser {
    pub enabled: bool,
    pub recursive: VlcPlaylistPreparsing,
}

/// LibVLC instance handle placeholder (`libvlc_int_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibVlcInt {
    pub instance_id: u64,
}

/// Player lock and media handoff state (`vlc_player_t`).
///
/// Mirrors both real player lock tracking (`vlc_player_assert_locked`) and the
/// `TEST_PLAYLIST` mock macros (`vlc_player_New`, `vlc_player_Lock`,
/// `vlc_player_Unlock`, `vlc_player_AddListener`, `vlc_player_RemoveListener`,
/// `vlc_player_SetCurrentMedia`, `vlc_player_SetNextMedia`,
/// `vlc_player_osd_Message`).
#[derive(Debug)]
pub struct VlcPlayer {
    locked: AtomicBool,
    lock_depth: u32,
    next_listener_id: AtomicU64,
    active_listeners: Vec<VlcPlayerListenerId>,
    current_media: Option<InputItem>,
    next_media: Option<InputItem>,
    last_osd_message: Option<String>,
    mock_mode: bool,
}

impl Default for VlcPlayer {
    fn default() -> Self {
        Self::new(false)
    }
}

impl VlcPlayer {
    /// Creates a new player state (`vlc_player_New`).
    pub fn new(mock_mode: bool) -> Self {
        Self {
            locked: AtomicBool::new(false),
            lock_depth: 0,
            next_listener_id: AtomicU64::new(1),
            active_listeners: Vec::new(),
            current_media: None,
            next_media: None,
            last_osd_message: None,
            mock_mode,
        }
    }

    /// Creates a mock player matching `#ifdef TEST_PLAYLIST` in `playlist.h`.
    pub fn new_mock() -> Self {
        Self::new(true)
    }

    /// Acquires the player lock (`vlc_player_Lock`).
    pub fn lock(&mut self) {
        self.lock_depth = self.lock_depth.saturating_add(1);
        self.locked.store(true, Ordering::SeqCst);
    }

    /// Releases the player lock (`vlc_player_Unlock`).
    pub fn unlock(&mut self) -> VlcResult<()> {
        if self.lock_depth == 0 {
            return Err(VlcError::InvalidArg("player lock is not held".to_owned()));
        }
        self.lock_depth -= 1;
        if self.lock_depth == 0 {
            self.locked.store(false, Ordering::SeqCst);
        }
        Ok(())
    }

    /// Returns whether the player lock is currently held.
    pub fn is_locked(&self) -> bool {
        self.locked.load(Ordering::SeqCst)
    }

    /// Returns whether this player operates in `TEST_PLAYLIST` mock mode.
    pub fn is_mock(&self) -> bool {
        self.mock_mode
    }

    /// Asserts that the player lock is held (`vlc_player_assert_locked`).
    pub fn assert_locked(&self) {
        if !self.mock_mode {
            debug_assert!(self.is_locked(), "vlc_player lock must be held");
        }
    }

    /// Registers a player listener (`vlc_player_AddListener`).
    pub fn add_listener(&mut self) -> VlcPlayerListenerId {
        let id = VlcPlayerListenerId(self.next_listener_id.fetch_add(1, Ordering::Relaxed));
        self.active_listeners.push(id);
        id
    }

    /// Unregisters a player listener (`vlc_player_RemoveListener`).
    pub fn remove_listener(&mut self, listener: VlcPlayerListenerId) -> bool {
        if let Some(pos) = self.active_listeners.iter().position(|&x| x == listener) {
            self.active_listeners.swap_remove(pos);
            true
        } else {
            false
        }
    }

    /// Sets the current media (`vlc_player_SetCurrentMedia`).
    pub fn set_current_media(&mut self, media: Option<InputItem>) -> VlcResult<()> {
        self.current_media = media;
        Ok(())
    }

    /// Sets the next queued media (`vlc_player_SetNextMedia`).
    pub fn set_next_media(&mut self, media: Option<InputItem>) {
        self.next_media = media;
    }

    /// Records an OSD notification (`vlc_player_osd_Message`).
    pub fn osd_message(&mut self, message: impl Into<String>) {
        self.last_osd_message = Some(message.into());
    }

    pub fn current_media(&self) -> Option<&InputItem> {
        self.current_media.as_ref()
    }

    pub fn next_media(&self) -> Option<&InputItem> {
        self.next_media.as_ref()
    }

    pub fn last_osd_message(&self) -> Option<&str> {
        self.last_osd_message.as_deref()
    }
}

/// Randomizer state embedded in `struct vlc_playlist` (`struct randomizer`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistRandomizer {
    pub items: Vec<u64>,
    pub xsubi: [u16; 3],
    pub loop_enabled: bool,
    pub head: usize,
    pub next: usize,
    pub history: usize,
}

impl Default for PlaylistRandomizer {
    fn default() -> Self {
        Self::new()
    }
}

impl PlaylistRandomizer {
    /// Initializes an empty randomizer (`randomizer_Init`).
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            xsubi: [0x1234, 0x5678, 0x9abc],
            loop_enabled: false,
            head: 0,
            next: 0,
            history: 0,
        }
    }

    /// Clears all items and resets cursors (`randomizer_Clear`).
    pub fn clear(&mut self) {
        self.items.clear();
        self.head = 0;
        self.next = 0;
        self.history = 0;
    }

    /// Sets loop mode (`randomizer_SetLoop`).
    pub fn set_loop(&mut self, loop_enabled: bool) {
        self.loop_enabled = loop_enabled;
    }

    /// Returns the number of tracked items (`randomizer_Count`).
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Adds item IDs to the randomizer (`randomizer_Add`).
    pub fn add(&mut self, ids: &[u64]) {
        self.items.extend_from_slice(ids);
    }

    /// Removes item IDs from the randomizer (`randomizer_Remove`).
    pub fn remove(&mut self, ids: &[u64]) {
        self.items.retain(|id| !ids.contains(id));
        let len = self.items.len();
        if len == 0 {
            self.head = 0;
            self.next = 0;
            self.history = 0;
        } else {
            self.head %= len;
            self.next = self.next.min(len);
            self.history = self.history.min(len);
        }
    }

    /// Resets the random cycle using the internal 48-bit LCG state (`randomizer_Reshuffle`).
    pub fn reshuffle(&mut self) {
        let len = self.items.len();
        for i in (1..len).rev() {
            let r = self.next_rand() as usize % (i + 1);
            self.items.swap(i, r);
        }
        self.head = 0;
        self.next = 0;
        self.history = 0;
    }

    /// Indicates whether a previous item is available (`randomizer_HasPrev`).
    pub fn has_prev(&self) -> bool {
        if self.items.is_empty() {
            return false;
        }
        self.history > 0
    }

    /// Indicates whether a next item is available (`randomizer_HasNext`).
    pub fn has_next(&self) -> bool {
        if self.items.is_empty() {
            return false;
        }
        self.loop_enabled || self.next < self.items.len()
    }

    /// Advances the internal 48-bit linear congruential state (`nrand48`-style).
    fn next_rand(&mut self) -> u32 {
        let state = (self.xsubi[0] as u64)
            | ((self.xsubi[1] as u64) << 16)
            | ((self.xsubi[2] as u64) << 32);
        let next = state
            .wrapping_mul(0x5DEECE66D)
            .wrapping_add(0xB)
            & ((1u64 << 48) - 1);
        self.xsubi[0] = (next & 0xffff) as u16;
        self.xsubi[1] = ((next >> 16) & 0xffff) as u16;
        self.xsubi[2] = ((next >> 32) & 0xffff) as u16;
        (next >> 17) as u32
    }
}

/// Core internal playlist structure (`struct vlc_playlist`).
#[derive(Debug)]
pub struct VlcPlaylist {
    pub player: VlcPlayer,
    pub parser: Option<VlcPreparser>,
    pub libvlc: LibVlcInt,
    pub stopped_action: VlcPlaylistMediaStoppedAction,
    pub recursive: VlcPlaylistPreparsing,
    // All remaining fields are protected by the lock of the player.
    pub player_listener: Option<VlcPlayerListenerId>,
    pub items: PlaylistItemVector,
    pub randomizer: PlaylistRandomizer,
    pub current: isize,
    pub has_prev: bool,
    pub has_next: bool,
    pub listeners: Vec<VlcPlaylistListenerId>,
    pub repeat: VlcPlaylistPlaybackRepeat,
    pub order: VlcPlaylistPlaybackOrder,
    pub idgen: u64,
}

impl Default for VlcPlaylist {
    fn default() -> Self {
        Self::new(VlcPlayer::default(), None, LibVlcInt::default())
    }
}

impl VlcPlaylist {
    /// Creates a new `VlcPlaylist` initialized to empty state.
    pub fn new(
        mut player: VlcPlayer,
        parser: Option<VlcPreparser>,
        libvlc: LibVlcInt,
    ) -> Self {
        let player_listener = Some(player.add_listener());
        Self {
            player,
            parser,
            libvlc,
            stopped_action: VlcPlaylistMediaStoppedAction::Continue,
            recursive: VlcPlaylistPreparsing::Disabled,
            player_listener,
            items: Vec::new(),
            randomizer: PlaylistRandomizer::new(),
            current: PLAYLIST_CURRENT_NONE,
            has_prev: false,
            has_next: false,
            listeners: Vec::new(),
            repeat: VlcPlaylistPlaybackRepeat::None,
            order: VlcPlaylistPlaybackOrder::Normal,
            idgen: 0,
        }
    }

    /// Asserts that the playlist's player lock is held (`vlc_playlist_AssertLocked`).
    ///
    /// In debug builds without mock mode (`!NDEBUG && !TEST_PLAYLIST`), this checks
    /// `self.player.assert_locked()`. In release or `TEST_PLAYLIST` mock mode it
    /// is a no-op, matching `playlist.h`.
    #[inline]
    pub fn assert_locked(&self) {
        #[cfg(debug_assertions)]
        {
            if !self.player.is_mock() {
                self.player.assert_locked();
            }
        }
    }

    /// Non-panicking lock check returning `Err(VlcError::InvalidArg)` when unlocked
    /// in non-mock mode.
    pub fn check_locked(&self) -> VlcResult<()> {
        if !self.player.is_mock() && !self.player.is_locked() {
            return Err(VlcError::InvalidArg(
                "playlist accessed without player lock".to_owned(),
            ));
        }
        Ok(())
    }

    /// Generates the next monotonic playlist item ID (`idgen`).
    pub fn next_item_id(&mut self) -> u64 {
        self.idgen = self.idgen.wrapping_add(1);
        self.idgen
    }

    /// Returns the currently selected item index if valid.
    pub fn current_index(&self) -> Option<usize> {
        if self.current >= 0 {
            let idx = self.current as usize;
            if idx < self.items.len() {
                return Some(idx);
            }
        }
        None
    }

    /// Appends a media item (requiring the player lock in non-mock mode) and
    /// updates `has_prev`/`has_next`.
    pub fn push_media(&mut self, media: InputItem) -> VlcResult<u64> {
        self.check_locked()?;
        let id = self.next_item_id();
        self.items.push(VlcPlaylistItem::new(id, media));
        self.randomizer.add(&[id]);
        self.recompute_navigation();
        Ok(id)
    }

    /// Sets the active item index (or `PLAYLIST_CURRENT_NONE` for none) and
    /// updates navigation flags.
    pub fn set_current(&mut self, index: isize) -> VlcResult<()> {
        self.check_locked()?;
        if index != PLAYLIST_CURRENT_NONE
            && (index < 0 || (index as usize) >= self.items.len())
        {
            return Err(VlcError::InvalidArg(format!(
                "playlist index {index} out of bounds (len={})",
                self.items.len()
            )));
        }
        self.current = index;
        self.recompute_navigation();
        Ok(())
    }

    /// Updates repeat mode and synchronizes randomizer loop state.
    pub fn set_repeat(&mut self, repeat: VlcPlaylistPlaybackRepeat) -> VlcResult<()> {
        self.check_locked()?;
        self.repeat = repeat;
        self.randomizer
            .set_loop(matches!(repeat, VlcPlaylistPlaybackRepeat::All));
        self.recompute_navigation();
        Ok(())
    }

    /// Updates playback order and reshuffles when switching to `Random`.
    pub fn set_order(&mut self, order: VlcPlaylistPlaybackOrder) -> VlcResult<()> {
        self.check_locked()?;
        self.order = order;
        if order == VlcPlaylistPlaybackOrder::Random {
            self.randomizer.reshuffle();
        }
        self.recompute_navigation();
        Ok(())
    }

    /// Updates `has_prev` and `has_next` consistently with `order`, `repeat`, and `current`.
    pub fn recompute_navigation(&mut self) {
        let len = self.items.len();
        if len == 0 {
            self.current = PLAYLIST_CURRENT_NONE;
            self.has_prev = false;
            self.has_next = false;
            return;
        }

        match self.order {
            VlcPlaylistPlaybackOrder::Normal => {
                let Some(cur) = self.current_index() else {
                    self.has_prev = false;
                    self.has_next = len > 0;
                    return;
                };
                match self.repeat {
                    VlcPlaylistPlaybackRepeat::None | VlcPlaylistPlaybackRepeat::Current => {
                        self.has_prev = cur > 0;
                        self.has_next = cur + 1 < len;
                    }
                    VlcPlaylistPlaybackRepeat::All => {
                        self.has_prev = true;
                        self.has_next = true;
                    }
                }
            }
            VlcPlaylistPlaybackOrder::Random => {
                self.has_prev = self.randomizer.has_prev();
                self.has_next = self.randomizer.has_next();
            }
        }
    }

    /// Clears all items and resets `current`, `randomizer`, `has_prev`, and `has_next`.
    pub fn clear(&mut self) -> VlcResult<()> {
        self.check_locked()?;
        self.items.clear();
        self.randomizer.clear();
        self.current = PLAYLIST_CURRENT_NONE;
        self.has_prev = false;
        self.has_next = false;
        Ok(())
    }
}

/// Free-function wrapper matching `vlc_playlist_AssertLocked(vlc_playlist_t *playlist)`.
#[inline]
pub fn vlc_playlist_assert_locked(playlist: &VlcPlaylist) {
    playlist.assert_locked();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_playlist_state_and_enums() {
        let pl = VlcPlaylist::default();
        assert_eq!(pl.stopped_action, VlcPlaylistMediaStoppedAction::Continue);
        assert_eq!(pl.recursive, VlcPlaylistPreparsing::Disabled);
        assert_eq!(pl.repeat, VlcPlaylistPlaybackRepeat::None);
        assert_eq!(pl.order, VlcPlaylistPlaybackOrder::Normal);
        assert_eq!(pl.current, PLAYLIST_CURRENT_NONE);
        assert_eq!(pl.current_index(), None);
        assert!(!pl.has_prev);
        assert!(!pl.has_next);
        assert_eq!(pl.idgen, 0);
        assert!(pl.player_listener.is_some());
    }

    #[test]
    fn player_lock_guard_enforced_in_non_mock_mode() {
        let mut pl = VlcPlaylist::default();
        let err = pl
            .push_media(InputItem::new("file:///a.mp4", "A", vlc_tick_from_sec(10)))
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        pl.player.lock();
        vlc_playlist_assert_locked(&pl);
        let id = pl
            .push_media(InputItem::new("file:///a.mp4", "A", vlc_tick_from_sec(10)))
            .unwrap();
        assert_eq!(id, 1);
        assert_eq!(pl.items.len(), 1);
        pl.player.unlock().unwrap();
        assert!(!pl.player.is_locked());
    }

    #[test]
    fn mock_player_and_navigation_transitions() {
        let mock_player = VlcPlayer::new_mock();
        let mut pl = VlcPlaylist::new(mock_player, None, LibVlcInt { instance_id: 42 });
        // Mock mode matches TEST_PLAYLIST: operations and assert_locked succeed without explicit lock.
        vlc_playlist_assert_locked(&pl);
        let id1 = pl
            .push_media(InputItem::new("file:///1.mp3", "Track 1", vlc_tick_from_ms(120_000)))
            .unwrap();
        let id2 = pl
            .push_media(InputItem::new("file:///2.mp3", "Track 2", vlc_tick_from_ms(180_000)))
            .unwrap();
        assert_eq!((id1, id2), (1, 2));
        assert!(pl.has_next);
        assert!(!pl.has_prev);

        pl.set_current(0).unwrap();
        assert_eq!(pl.current_index(), Some(0));
        assert!(!pl.has_prev);
        assert!(pl.has_next);

        pl.set_current(1).unwrap();
        assert!(pl.has_prev);
        assert!(!pl.has_next);

        pl.set_repeat(VlcPlaylistPlaybackRepeat::All).unwrap();
        assert!(pl.has_prev);
        assert!(pl.has_next);
        assert!(pl.randomizer.loop_enabled);

        pl.clear().unwrap();
        assert_eq!(pl.current, PLAYLIST_CURRENT_NONE);
        assert!(!pl.has_prev);
        assert!(!pl.has_next);
    }

    #[test]
    fn randomizer_and_player_media_hooks() {
        let mut pl = VlcPlaylist::new(VlcPlayer::new_mock(), None, LibVlcInt::default());
        pl.push_media(InputItem::new("file:///x.flac", "X", VLC_TICK_0))
            .unwrap();
        pl.push_media(InputItem::new("file:///y.flac", "Y", VLC_TICK_0))
            .unwrap();
        pl.set_order(VlcPlaylistPlaybackOrder::Random).unwrap();
        assert_eq!(pl.randomizer.count(), 2);
        assert!(pl.has_next);
        assert!(!pl.has_prev);

        let media = InputItem::new("file:///x.flac", "X", vlc_tick_from_sec(5));
        pl.player.set_current_media(Some(media.clone())).unwrap();
        pl.player.set_next_media(Some(media.clone()));
        pl.player.osd_message("Playing X");
        assert_eq!(pl.player.current_media(), Some(&media));
        assert_eq!(pl.player.next_media(), Some(&media));
        assert_eq!(pl.player.last_osd_message(), Some("Playing X"));
    }
}
