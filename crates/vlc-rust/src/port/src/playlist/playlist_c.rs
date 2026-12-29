//! Pure-Rust port of `videolan/vlc` `src/playlist/playlist.c`.
//!
//! Upstream provenance:
//! - Source file: `src/playlist/playlist.c` (and accompanying internal contracts
//!   from `src/playlist/playlist.h`, `include/vlc_playlist.h`, and
//!   `include/vlc_preparser.h`)
//! - Copyright (C) 2018 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Provides playlist lifecycle (`vlc_playlist_new`, `vlc_playlist_delete`) and
//! playlist locking (`vlc_playlist_lock`, `vlc_playlist_unlock`), delegating
//! lock ownership to the underlying player instance.

use std::sync::{Condvar, Mutex};
use std::thread::{self, ThreadId};

#[allow(unused_imports)]
use crate::prelude::*;

/// Preparser type bitflags (`VLC_PREPARSER_TYPE_*` from `include/vlc_preparser.h`).
pub const VLC_PREPARSER_TYPE_PARSE: u32 = 0x01;
pub const VLC_PREPARSER_TYPE_FETCHMETA_LOCAL: u32 = 0x02;
pub const VLC_PREPARSER_TYPE_FETCHMETA_NET: u32 = 0x04;
pub const VLC_PREPARSER_TYPE_THUMBNAIL: u32 = 0x08;
pub const VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES: u32 = 0x10;
pub const VLC_PREPARSER_TYPE_FETCHMETA_ALL: u32 =
    VLC_PREPARSER_TYPE_FETCHMETA_LOCAL | VLC_PREPARSER_TYPE_FETCHMETA_NET;

/// Whether external-process preparsing is enabled by default (`HAVE_VLC_EXTERNAL_PREPARSER`).
pub const HAVE_VLC_EXTERNAL_PREPARSER: bool = false;

/// Preparsing depth (`enum vlc_playlist_preparsing`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPreparsing {
    /// Don't parse anything (`VLC_PLAYLIST_PREPARSING_DISABLED`).
    #[default]
    Disabled,
    /// Auto-parse items but don't auto-parse sub-items (`VLC_PLAYLIST_PREPARSING_ENABLED`).
    Enabled,
    /// Auto-parse sub-items of items, 1 level depth (`VLC_PLAYLIST_PREPARSING_COLLAPSE`).
    Collapse,
    /// Auto-parse all sub-items recursively (`VLC_PLAYLIST_PREPARSING_RECURSIVE`).
    Recursive,
}

/// Action taken when a media stops (`enum vlc_playlist_media_stopped_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistMediaStoppedAction {
    /// Continue (or stop if there is no next media); default behavior.
    #[default]
    Continue,
    /// Stop, even if there is a next media to play.
    Stop,
    /// Exit VLC.
    Exit,
}

/// Playlist playback repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Preparser creation configuration (`struct vlc_preparser_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcPreparserCfg {
    /// Combination of `VLC_PREPARSER_TYPE_*` flags.
    pub types: u32,
    /// Maximum number of parser threads (`0` for default = 1 thread).
    pub max_parser_threads: u32,
    /// Maximum number of thumbnailer threads (`0` for default = 1 thread).
    pub max_thumbnailer_threads: u32,
    /// Timeout for preparser/thumbnailer (`VLC_TICK_INVALID` / `0` for no limit).
    pub timeout: VlcTick,
    /// Whether the preparser uses an external process.
    pub external_process: bool,
}

impl Default for VlcPreparserCfg {
    fn default() -> Self {
        Self {
            types: 0,
            max_parser_threads: 0,
            max_thumbnailer_threads: 0,
            timeout: VLC_TICK_INVALID,
            external_process: HAVE_VLC_EXTERNAL_PREPARSER,
        }
    }
}

/// Parent context passed to `vlc_playlist_new` (`vlc_object_t *parent`).
///
/// Allows tests and callers to model preparser/player initialization failures
/// and capture diagnostic warnings emitted during playlist creation.
#[derive(Debug, Clone, Default)]
pub struct VlcObjectContext {
    pub name: String,
    pub allow_preparser: bool,
    pub allow_player_init: bool,
    pub warnings: Vec<String>,
}

impl VlcObjectContext {
    /// Creates a standard enabled parent object context.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            allow_preparser: true,
            allow_player_init: true,
            warnings: Vec::new(),
        }
    }

    fn msg_warn(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }
}

/// Preparser instance (`vlc_preparser_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPreparser {
    pub cfg: VlcPreparserCfg,
    pub deleted: bool,
}

/// Creates a preparser instance (`vlc_preparser_New`).
pub fn vlc_preparser_new(
    parent: &VlcObjectContext,
    cfg: &VlcPreparserCfg,
) -> Option<VlcPreparser> {
    if !parent.allow_preparser {
        return None;
    }
    Some(VlcPreparser {
        cfg: *cfg,
        deleted: false,
    })
}

/// Deletes a preparser instance (`vlc_preparser_Delete`).
pub fn vlc_preparser_delete(mut parser: VlcPreparser) {
    parser.deleted = true;
}

#[derive(Debug, Default)]
struct PlayerLockState {
    locked: bool,
    owner: Option<ThreadId>,
    depth: usize,
}

/// Reentrant-safe player lock and state (`vlc_player_t`).
#[derive(Debug, Default)]
pub struct VlcPlayer {
    lock_state: Mutex<PlayerLockState>,
    condvar: Condvar,
    pub destroyed: bool,
}

impl VlcPlayer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Acquires the player lock (`vlc_player_Lock`).
    pub fn lock(&self) {
        let current_thread = thread::current().id();
        let mut guard = self.lock_state.lock().unwrap_or_else(|e| e.into_inner());
        while guard.locked && guard.owner != Some(current_thread) {
            guard = self.condvar.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        guard.locked = true;
        guard.owner = Some(current_thread);
        guard.depth += 1;
    }

    /// Releases the player lock (`vlc_player_Unlock`).
    pub fn unlock(&self) {
        let current_thread = thread::current().id();
        let mut guard = self.lock_state.lock().unwrap_or_else(|e| e.into_inner());
        assert!(
            guard.locked && guard.owner == Some(current_thread) && guard.depth > 0,
            "vlc_player_Unlock called without holding the player lock on the current thread"
        );
        guard.depth -= 1;
        if guard.depth == 0 {
            guard.locked = false;
            guard.owner = None;
            self.condvar.notify_one();
        }
    }

    /// Returns `true` if the current thread currently holds the player lock.
    pub fn is_locked_by_current_thread(&self) -> bool {
        let current_thread = thread::current().id();
        let guard = self.lock_state.lock().unwrap_or_else(|e| e.into_inner());
        guard.locked && guard.owner == Some(current_thread) && guard.depth > 0
    }

    /// Asserts that the current thread holds the player lock (`vlc_player_assert_locked`).
    pub fn assert_locked(&self) {
        assert!(
            self.is_locked_by_current_thread(),
            "playlist/player lock must be held by the current thread"
        );
    }
}

/// Opaque player listener registration (`struct vlc_player_listener_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcPlayerListenerId(pub u64);

/// Opaque playlist listener registration (`vlc_playlist_listener_id`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlaylistListenerId {
    pub id: u64,
    pub label: String,
}

/// Playlist item entry (`vlc_playlist_item_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlaylistItem {
    pub id: u64,
    pub uri: String,
    pub meta: VlcMeta,
}

/// Playlist randomizer state (`struct randomizer` from `src/playlist/randomizer.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct Randomizer {
    pub items: Vec<u64>,
    pub xsubi: [u16; 3],
    pub loop_enabled: bool,
    pub head: usize,
    pub next: usize,
    pub history: usize,
    pub destroyed: bool,
}

impl Default for Randomizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Randomizer {
    /// Initializes an empty randomizer (`randomizer_Init`).
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            xsubi: [0; 3],
            loop_enabled: false,
            head: 0,
            next: 0,
            history: 0,
            destroyed: false,
        }
    }

    /// Destroys a randomizer (`randomizer_Destroy`).
    pub fn destroy(&mut self) {
        self.items.clear();
        self.head = 0;
        self.next = 0;
        self.history = 0;
        self.destroyed = true;
    }
}

/// Core VLC playlist (`struct vlc_playlist` / `vlc_playlist_t`).
#[derive(Debug)]
pub struct VlcPlaylist {
    pub player: Option<VlcPlayer>,
    pub parser: Option<VlcPreparser>,
    pub stopped_action: VlcPlaylistMediaStoppedAction,
    pub recursive: VlcPlaylistPreparsing,
    pub player_listener: Option<VlcPlayerListenerId>,
    pub items: Vec<VlcPlaylistItem>,
    pub randomizer: Randomizer,
    pub current: isize,
    pub has_prev: bool,
    pub has_next: bool,
    pub listeners: Vec<VlcPlaylistListenerId>,
    pub repeat: VlcPlaylistPlaybackRepeat,
    pub order: VlcPlaylistPlaybackOrder,
    pub idgen: u64,
}

/// RAII guard for `vlc_playlist_lock` / `vlc_playlist_unlock`.
pub struct VlcPlaylistLockGuard<'a> {
    playlist: &'a VlcPlaylist,
}

impl Drop for VlcPlaylistLockGuard<'_> {
    fn drop(&mut self) {
        vlc_playlist_unlock(self.playlist);
    }
}

/// Initializes the player attached to the playlist (`vlc_playlist_PlayerInit`).
pub fn vlc_playlist_player_init(
    playlist: &mut VlcPlaylist,
    parent: &VlcObjectContext,
) -> bool {
    if !parent.allow_player_init {
        return false;
    }
    playlist.player = Some(VlcPlayer::new());
    playlist.player_listener = Some(VlcPlayerListenerId(1));
    true
}

/// Destroys the player attached to the playlist (`vlc_playlist_PlayerDestroy`).
pub fn vlc_playlist_player_destroy(playlist: &mut VlcPlaylist) {
    playlist.player_listener = None;
    if let Some(mut player) = playlist.player.take() {
        player.destroyed = true;
    }
}

/// Clears all items from the playlist (`vlc_playlist_ClearItems`).
pub fn vlc_playlist_clear_items(playlist: &mut VlcPlaylist) {
    playlist.items.clear();
    playlist.current = -1;
    playlist.has_prev = false;
    playlist.has_next = false;
}

/// Creates and initializes a new playlist (`vlc_playlist_New`).
///
/// Mirrors `src/playlist/playlist.c`:
/// - When `rec != VlcPlaylistPreparsing::Disabled`, configures a preparser with
///   `VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL`,
///   `preparse_max_threads`, `preparse_timeout`, and `HAVE_VLC_EXTERNAL_PREPARSER`.
/// - If creating the preparser fails, logs a warning on `parent` and proceeds
///   with `parser = None`.
/// - Initializes the player via `vlc_playlist_player_init`; if that fails,
///   cleans up any created preparser and returns `Err(VlcError::Generic(...))`.
/// - Initializes `stopped_action`, `items`, `randomizer`, `current = -1`,
///   `has_prev = false`, `has_next = false`, `listeners`, `repeat`, `order`,
///   and `idgen = 0`.
pub fn vlc_playlist_new(
    parent: &mut VlcObjectContext,
    rec: VlcPlaylistPreparsing,
    preparse_max_threads: u32,
    preparse_timeout: VlcTick,
) -> VlcResult<VlcPlaylist> {
    let parser = if rec != VlcPlaylistPreparsing::Disabled {
        let cfg = VlcPreparserCfg {
            types: VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL,
            max_parser_threads: preparse_max_threads,
            max_thumbnailer_threads: 0,
            timeout: preparse_timeout,
            external_process: HAVE_VLC_EXTERNAL_PREPARSER,
        };
        let created = vlc_preparser_new(parent, &cfg);
        if created.is_none() {
            parent.msg_warn("cannot create the preparser, items will not be preparsed");
        }
        created
    } else {
        None
    };

    let mut playlist = VlcPlaylist {
        player: None,
        parser,
        stopped_action: VlcPlaylistMediaStoppedAction::Continue,
        recursive: rec,
        player_listener: None,
        items: Vec::new(),
        randomizer: Randomizer::new(),
        current: -1,
        has_prev: false,
        has_next: false,
        listeners: Vec::new(),
        repeat: VlcPlaylistPlaybackRepeat::None,
        order: VlcPlaylistPlaybackOrder::Normal,
        idgen: 0,
    };

    if !vlc_playlist_player_init(&mut playlist, parent) {
        if let Some(p) = playlist.parser.take() {
            vlc_preparser_delete(p);
        }
        return Err(VlcError::Generic(
            "failed to initialize playlist player".to_string(),
        ));
    }

    Ok(playlist)
}

/// Deletes a playlist and releases its resources (`vlc_playlist_Delete`).
///
/// Panics if any listeners are still registered (`assert!(playlist.listeners.is_empty())`),
/// matching `assert(vlc_list_is_empty(&playlist->listeners))` in upstream C.
pub fn vlc_playlist_delete(mut playlist: VlcPlaylist) {
    assert!(
        playlist.listeners.is_empty(),
        "vlc_playlist_delete called while listeners are still registered"
    );

    if let Some(parser) = playlist.parser.take() {
        vlc_preparser_delete(parser);
    }

    vlc_playlist_player_destroy(&mut playlist);
    playlist.randomizer.destroy();
    vlc_playlist_clear_items(&mut playlist);
}

/// Locks the playlist via its underlying player lock (`vlc_playlist_Lock`).
pub fn vlc_playlist_lock(playlist: &VlcPlaylist) {
    let player = playlist
        .player
        .as_ref()
        .expect("vlc_playlist_lock called on playlist without an initialized player");
    player.lock();
}

/// Unlocks the playlist via its underlying player lock (`vlc_playlist_Unlock`).
pub fn vlc_playlist_unlock(playlist: &VlcPlaylist) {
    let player = playlist
        .player
        .as_ref()
        .expect("vlc_playlist_unlock called on playlist without an initialized player");
    player.unlock();
}

impl VlcPlaylist {
    /// Convenience wrapper around `vlc_playlist_new`.
    pub fn new(
        parent: &mut VlcObjectContext,
        rec: VlcPlaylistPreparsing,
        preparse_max_threads: u32,
        preparse_timeout: VlcTick,
    ) -> VlcResult<Self> {
        vlc_playlist_new(parent, rec, preparse_max_threads, preparse_timeout)
    }

    /// Convenience wrapper around `vlc_playlist_delete`.
    pub fn delete(self) {
        vlc_playlist_delete(self);
    }

    /// Acquires the playlist lock (`vlc_playlist_Lock`).
    pub fn lock(&self) {
        vlc_playlist_lock(self);
    }

    /// Releases the playlist lock (`vlc_playlist_Unlock`).
    pub fn unlock(&self) {
        vlc_playlist_unlock(self);
    }

    /// Acquires an RAII guard that unlocks the playlist when dropped.
    pub fn lock_guard(&self) -> VlcPlaylistLockGuard<'_> {
        vlc_playlist_lock(self);
        VlcPlaylistLockGuard { playlist: self }
    }

    /// Asserts that the current thread holds the playlist lock (`vlc_playlist_AssertLocked`).
    pub fn assert_locked(&self) {
        if let Some(player) = &self.player {
            player.assert_locked();
        } else {
            panic!("playlist has no initialized player");
        }
    }

    /// Returns the current item index if valid (`current >= 0`).
    pub fn current_index(&self) -> Option<usize> {
        if self.current >= 0 {
            Some(self.current as usize)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_initializes_defaults_and_preparser_cfg() {
        let mut ctx = VlcObjectContext::new("test");
        let timeout = vlc_tick_from_sec(5);
        let playlist = vlc_playlist_new(&mut ctx, VlcPlaylistPreparsing::Enabled, 4, timeout)
            .expect("playlist creation should succeed");

        assert!(ctx.warnings.is_empty());
        assert_eq!(playlist.recursive, VlcPlaylistPreparsing::Enabled);
        assert_eq!(
            playlist.stopped_action,
            VlcPlaylistMediaStoppedAction::Continue
        );
        assert_eq!(playlist.current, -1);
        assert_eq!(playlist.current_index(), None);
        assert!(!playlist.has_prev);
        assert!(!playlist.has_next);
        assert!(playlist.items.is_empty());
        assert!(playlist.listeners.is_empty());
        assert_eq!(playlist.repeat, VlcPlaylistPlaybackRepeat::None);
        assert_eq!(playlist.order, VlcPlaylistPlaybackOrder::Normal);
        assert_eq!(playlist.idgen, 0);
        assert!(playlist.player.is_some());
        assert!(playlist.player_listener.is_some());

        let parser = playlist.parser.as_ref().expect("preparser should exist");
        assert_eq!(
            parser.cfg.types,
            VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL
        );
        assert_eq!(parser.cfg.max_parser_threads, 4);
        assert_eq!(parser.cfg.timeout, timeout);
        assert_eq!(parser.cfg.external_process, HAVE_VLC_EXTERNAL_PREPARSER);

        vlc_playlist_delete(playlist);
    }

    #[test]
    fn disabled_preparsing_and_preparser_failure_behavior() {
        let mut ctx = VlcObjectContext::new("test");
        let disabled = vlc_playlist_new(&mut ctx, VlcPlaylistPreparsing::Disabled, 2, 0)
            .expect("disabled preparser playlist should succeed");
        assert!(disabled.parser.is_none());
        assert!(ctx.warnings.is_empty());
        vlc_playlist_delete(disabled);

        // When preparser creation fails, playlist creation still succeeds with a warning.
        ctx.allow_preparser = false;
        let fallback = vlc_playlist_new(&mut ctx, VlcPlaylistPreparsing::Recursive, 2, 1000)
            .expect("playlist should still succeed when preparser fails");
        assert!(fallback.parser.is_none());
        assert_eq!(ctx.warnings.len(), 1);
        assert!(ctx.warnings[0].contains("cannot create the preparser"));
        vlc_playlist_delete(fallback);
    }

    #[test]
    fn player_init_failure_returns_error() {
        let mut ctx = VlcObjectContext::new("test");
        ctx.allow_player_init = false;
        let res = vlc_playlist_new(&mut ctx, VlcPlaylistPreparsing::Enabled, 1, 0);
        assert!(matches!(res, Err(VlcError::Generic(_))));
    }

    #[test]
    fn lock_and_unlock_track_ownership_and_reentrancy() {
        let mut ctx = VlcObjectContext::new("test");
        let playlist = vlc_playlist_new(&mut ctx, VlcPlaylistPreparsing::Disabled, 0, 0)
            .expect("playlist creation should succeed");

        let player = playlist.player.as_ref().unwrap();
        assert!(!player.is_locked_by_current_thread());

        vlc_playlist_lock(&playlist);
        playlist.assert_locked();
        assert!(player.is_locked_by_current_thread());

        // Reentrant lock via RAII guard
        {
            let _guard = playlist.lock_guard();
            assert!(player.is_locked_by_current_thread());
        }
        // Still locked once until outer unlock
        assert!(player.is_locked_by_current_thread());

        vlc_playlist_unlock(&playlist);
        assert!(!player.is_locked_by_current_thread());

        vlc_playlist_delete(playlist);
    }

    #[test]
    #[should_panic(expected = "listeners are still registered")]
    fn delete_panics_when_listeners_non_empty() {
        let mut ctx = VlcObjectContext::new("test");
        let mut playlist = vlc_playlist_new(&mut ctx, VlcPlaylistPreparsing::Disabled, 0, 0)
            .expect("playlist creation should succeed");
        playlist.listeners.push(VlcPlaylistListenerId {
            id: 1,
            label: "ui".to_string(),
        });
        vlc_playlist_delete(playlist);
    }
}
