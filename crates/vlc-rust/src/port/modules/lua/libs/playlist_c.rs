//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/playlist.c` (~617 LOC).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/lua/libs/playlist.c`
//! - Copyright (C) 2007-2011 the VideoLAN team (Author: Antoine Cellerier)
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Exposes VLC playlist and player controls to Lua scripts (`vlc.playlist.*`),
//! including navigation (`prev`, `next`, `skip`, `gotoitem`, `play`, `pause`, `stop`),
//! queue mutation (`add`, `enqueue`, `delete`, `move`, `clear`), playback modes
//! (`repeat`, `loop`, `random`, `get_repeat`, `get_loop`, `get_random`),
//! inspection (`get`, `list`, `current`, `current_item`, `status`), and
//! sorting/shuffling (`sort`).

#![allow(dead_code)]

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Playlist repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Playlist sort key (`enum vlc_playlist_sort_key`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaylistSortKey {
    Title,
    Artist,
    Genre,
    Duration,
    Album,
}

impl PlaylistSortKey {
    /// Port of `vlc_sort_key_from_string`.
    pub fn from_str_key(keyname: &str) -> Option<Self> {
        match keyname {
            "title" => Some(Self::Title),
            "artist" => Some(Self::Artist),
            "genre" => Some(Self::Genre),
            "duration" => Some(Self::Duration),
            "album" => Some(Self::Album),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Artist => "artist",
            Self::Genre => "genre",
            Self::Duration => "duration",
            Self::Album => "album",
        }
    }
}

/// Playlist sort direction (`enum vlc_playlist_sort_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistSortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Playlist sort criterion (`struct vlc_playlist_sort_criterion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlaylistSortCriterion {
    pub key: PlaylistSortKey,
    pub order: PlaylistSortOrder,
}

/// Player state (`enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
    Unknown,
}

impl PlayerState {
    /// Maps player state to the string literal returned by `vlclua_playlist_status`.
    pub const fn as_lua_str(self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Started => "started",
            Self::Playing => "playing",
            Self::Paused => "paused",
            Self::Stopping => "stopping",
            Self::Unknown => "unknown",
        }
    }
}

/// Media item backing a playlist entry (`input_item_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: Option<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: None,
            duration: -1,
            meta: VlcMeta::new(),
        }
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        let title = title.into();
        self.meta.set("title", title.clone());
        self.name = Some(title);
        self
    }

    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Port of `input_item_GetTitleFbName`: returns title metadata, explicit name,
    /// or the trailing filename/URI fallback.
    pub fn title_fb_name(&self) -> String {
        if let Some(title) = self.meta.get("title").filter(|s| !s.is_empty()) {
            return title.to_string();
        }
        if let Some(name) = self.name.as_deref().filter(|s| !s.is_empty()) {
            return name.to_string();
        }
        self.uri
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.uri)
            .to_string()
    }
}

/// Entry stored inside a `Playlist` (`vlc_playlist_item_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistItem {
    pub id: u64,
    pub media: InputItem,
}

/// Table snapshot produced by `push_playlist_item`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistItemTable {
    pub id: u64,
    pub name: String,
    pub path: String,
    pub duration: f64,
    pub meta: VlcMeta,
}

/// Floating-point seconds helper matching `secf_from_vlc_tick`.
pub fn secf_from_vlc_tick(tick: VlcTick) -> f64 {
    tick as f64 / CLOCK_FREQ as f64
}

/// Port of `push_playlist_item`.
pub fn push_playlist_item(item: &PlaylistItem) -> PlaylistItemTable {
    let duration = if item.media.duration < 0 {
        -1.0
    } else {
        secf_from_vlc_tick(item.media.duration)
    };
    PlaylistItemTable {
        id: item.id,
        name: item.media.title_fb_name(),
        path: item.media.uri.clone(),
        duration,
        meta: item.media.meta.clone(),
    }
}

#[derive(Debug, Clone)]
struct PlaylistInner {
    items: Vec<PlaylistItem>,
    current_index: Option<usize>,
    playback_repeat: PlaylistPlaybackRepeat,
    playback_order: PlaylistPlaybackOrder,
    player_state: PlayerState,
    next_id: u64,
    rng_state: u64,
}

impl Default for PlaylistInner {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            current_index: None,
            playback_repeat: PlaylistPlaybackRepeat::None,
            playback_order: PlaylistPlaybackOrder::Normal,
            player_state: PlayerState::Stopped,
            next_id: 1,
            rng_state: 0x9E37_79B9_7F4A_7C15,
        }
    }
}

impl PlaylistInner {
    fn next_rand(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        x
    }

    fn count(&self) -> usize {
        self.items.len()
    }

    fn index_of_id(&self, id: u64) -> Option<usize> {
        self.items.iter().position(|item| item.id == id)
    }

    fn go_to(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist index {index} out of bounds (len={})",
                self.items.len()
            )));
        }
        self.current_index = Some(index);
        Ok(())
    }

    fn play_at(&mut self, index: usize) -> VlcResult<()> {
        self.go_to(index)?;
        self.player_state = PlayerState::Playing;
        Ok(())
    }

    fn start(&mut self) {
        if self.current_index.is_some() {
            self.player_state = PlayerState::Playing;
        }
    }

    fn stop(&mut self) {
        self.player_state = PlayerState::Stopped;
    }

    fn clear(&mut self) {
        self.items.clear();
        self.current_index = None;
        self.player_state = PlayerState::Stopped;
    }

    fn prev(&mut self) {
        if self.items.is_empty() {
            self.current_index = None;
            return;
        }
        match self.current_index {
            Some(idx) if idx > 0 => self.current_index = Some(idx - 1),
            Some(_) => {
                if self.playback_repeat == PlaylistPlaybackRepeat::All {
                    self.current_index = Some(self.items.len() - 1);
                }
            }
            None => self.current_index = Some(self.items.len() - 1),
        }
    }

    fn next(&mut self) {
        if self.items.is_empty() {
            self.current_index = None;
            return;
        }
        match self.current_index {
            Some(idx) if idx + 1 < self.items.len() => self.current_index = Some(idx + 1),
            Some(_) => {
                if self.playback_repeat == PlaylistPlaybackRepeat::All {
                    self.current_index = Some(0);
                }
            }
            None => self.current_index = Some(0),
        }
    }

    fn append_one(&mut self, media: InputItem) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.items.push(PlaylistItem { id, media });
        id
    }

    fn remove_one(&mut self, index: usize) -> VlcResult<PlaylistItem> {
        if index >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist index {index} out of bounds"
            )));
        }
        let removed = self.items.remove(index);
        self.current_index = match self.current_index {
            Some(cur) if cur == index => None,
            Some(cur) if cur > index => Some(cur - 1),
            other => other,
        };
        Ok(removed)
    }

    fn move_one(&mut self, from: usize, to: usize) -> VlcResult<()> {
        if from >= self.items.len() || to >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist move indices ({from} -> {to}) out of bounds (len={})",
                self.items.len()
            )));
        }
        if from == to {
            return Ok(());
        }
        let item = self.items.remove(from);
        self.items.insert(to, item);

        self.current_index = match self.current_index {
            Some(cur) if cur == from => Some(to),
            Some(cur) if from < to && cur > from && cur <= to => Some(cur - 1),
            Some(cur) if from > to && cur >= to && cur < from => Some(cur + 1),
            other => other,
        };
        Ok(())
    }

    fn shuffle(&mut self) {
        let len = self.items.len();
        if len <= 1 {
            return;
        }
        let current_id = self.current_index.and_then(|i| self.items.get(i).map(|x| x.id));
        for i in (1..len).rev() {
            let j = (self.next_rand() as usize) % (i + 1);
            self.items.swap(i, j);
        }
        if let Some(cid) = current_id {
            self.current_index = self.index_of_id(cid);
        }
    }

    fn sort(&mut self, criteria: &[PlaylistSortCriterion]) -> VlcResult<()> {
        if criteria.is_empty() {
            return Ok(());
        }
        let current_id = self.current_index.and_then(|i| self.items.get(i).map(|x| x.id));
        self.items.sort_by(|a, b| {
            for c in criteria {
                let cmp = compare_items(a, b, c.key);
                let ordered = match c.order {
                    PlaylistSortOrder::Ascending => cmp,
                    PlaylistSortOrder::Descending => cmp.reverse(),
                };
                if ordered != Ordering::Equal {
                    return ordered;
                }
            }
            Ordering::Equal
        });
        if let Some(cid) = current_id {
            self.current_index = self.index_of_id(cid);
        }
        Ok(())
    }
}

fn compare_items(a: &PlaylistItem, b: &PlaylistItem, key: PlaylistSortKey) -> Ordering {
    match key {
        PlaylistSortKey::Title => a
            .media
            .title_fb_name()
            .to_lowercase()
            .cmp(&b.media.title_fb_name().to_lowercase()),
        PlaylistSortKey::Artist => {
            let ka = a.media.meta.get("artist").unwrap_or("").to_lowercase();
            let kb = b.media.meta.get("artist").unwrap_or("").to_lowercase();
            ka.cmp(&kb)
        }
        PlaylistSortKey::Genre => {
            let ka = a.media.meta.get("genre").unwrap_or("").to_lowercase();
            let kb = b.media.meta.get("genre").unwrap_or("").to_lowercase();
            ka.cmp(&kb)
        }
        PlaylistSortKey::Album => {
            let ka = a.media.meta.get("album").unwrap_or("").to_lowercase();
            let kb = b.media.meta.get("album").unwrap_or("").to_lowercase();
            ka.cmp(&kb)
        }
        PlaylistSortKey::Duration => a.media.duration.cmp(&b.media.duration),
    }
}

/// Thread-safe handle to a VLC playlist (`vlc_playlist_t *`).
#[derive(Debug, Clone, Default)]
pub struct Playlist {
    inner: Arc<Mutex<PlaylistInner>>,
}

impl Playlist {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock_inner(&self) -> VlcResult<std::sync::MutexGuard<'_, PlaylistInner>> {
        self.inner
            .lock()
            .map_err(|_| VlcError::Generic("playlist mutex poisoned".to_string()))
    }

    pub fn count(&self) -> VlcResult<usize> {
        Ok(self.lock_inner()?.count())
    }

    pub fn append_one(&self, media: InputItem) -> VlcResult<u64> {
        Ok(self.lock_inner()?.append_one(media))
    }

    pub fn get(&self, index: usize) -> VlcResult<Option<PlaylistItem>> {
        Ok(self.lock_inner()?.items.get(index).cloned())
    }

    pub fn index_of_id(&self, id: u64) -> VlcResult<Option<usize>> {
        Ok(self.lock_inner()?.index_of_id(id))
    }

    pub fn current_index(&self) -> VlcResult<Option<usize>> {
        Ok(self.lock_inner()?.current_index)
    }

    pub fn player_state(&self) -> VlcResult<PlayerState> {
        Ok(self.lock_inner()?.player_state)
    }

    pub fn set_player_state(&self, state: PlayerState) -> VlcResult<()> {
        self.lock_inner()?.player_state = state;
        Ok(())
    }

    pub fn playback_repeat(&self) -> VlcResult<PlaylistPlaybackRepeat> {
        Ok(self.lock_inner()?.playback_repeat)
    }

    pub fn playback_order(&self) -> VlcResult<PlaylistPlaybackOrder> {
        Ok(self.lock_inner()?.playback_order)
    }
}

/// Lua argument/return value modeled for the playlist bindings.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaArg {
    Nil,
    Bool(bool),
    Integer(i64),
    Number(f64),
    String(String),
    Item(InputItem),
    ItemList(Vec<InputItem>),
    ItemTable(PlaylistItemTable),
    ItemTableList(Vec<PlaylistItemTable>),
}

/// Lua state context holding the bound playlist (`vlclua_set_playlist_internal`).
#[derive(Debug, Default)]
pub struct LuaPlaylistState {
    playlist: Option<Playlist>,
    objects: HashMap<&'static str, Playlist>,
}

impl LuaPlaylistState {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Port of `vlclua_set_playlist_internal`.
pub fn vlclua_set_playlist_internal(state: &mut LuaPlaylistState, playlist: Playlist) {
    state.objects.insert("vlclua_set_playlist_internal", playlist.clone());
    state.playlist = Some(playlist);
}

/// Port of `vlclua_get_playlist_internal`.
pub fn vlclua_get_playlist_internal(state: &LuaPlaylistState) -> VlcResult<&Playlist> {
    state
        .playlist
        .as_ref()
        .or_else(|| state.objects.get("vlclua_set_playlist_internal"))
        .ok_or(VlcError::NoObj)
}

/// Port of `take_bool`: returns `true` iff string equals `"on"`.
pub fn take_bool(s: &str) -> bool {
    s == "on"
}

fn check_integer(args: &[LuaArg], idx: usize) -> VlcResult<i64> {
    match args.get(idx) {
        Some(LuaArg::Integer(v)) => Ok(*v),
        Some(LuaArg::Number(v)) => Ok(*v as i64),
        _ => Err(VlcError::InvalidArg(format!(
            "expected integer at argument {}",
            idx + 1
        ))),
    }
}

fn check_u64(args: &[LuaArg], idx: usize) -> VlcResult<u64> {
    let val = check_integer(args, idx)?;
    u64::try_from(val).map_err(|_| {
        VlcError::InvalidArg(format!("expected non-negative id at argument {}", idx + 1))
    })
}

fn check_string(args: &[LuaArg], idx: usize) -> VlcResult<&str> {
    match args.get(idx) {
        Some(LuaArg::String(s)) => Ok(s.as_str()),
        _ => Err(VlcError::InvalidArg(format!(
            "expected string at argument {}",
            idx + 1
        ))),
    }
}

/// Port of `vlclua_playlist_prev`.
pub fn vlclua_playlist_prev(state: &mut LuaPlaylistState) -> VlcResult<()> {
    let playlist = vlclua_get_playlist_internal(state)?;
    playlist.lock_inner()?.prev();
    Ok(())
}

/// Port of `vlclua_playlist_next`.
pub fn vlclua_playlist_next(state: &mut LuaPlaylistState) -> VlcResult<()> {
    let playlist = vlclua_get_playlist_internal(state)?;
    playlist.lock_inner()?.next();
    Ok(())
}

/// Port of `vlclua_playlist_skip`.
pub fn vlclua_playlist_skip(state: &mut LuaPlaylistState, n: i64) -> VlcResult<()> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let mut inner = playlist.lock_inner()?;
    let count = inner.count();
    if count == 0 {
        return Ok(());
    }
    let steps = n.unsigned_abs().min(count as u64 * 2 + 1);
    if n < 0 {
        for _ in 0..steps {
            inner.prev();
        }
    } else {
        for _ in 0..steps {
            inner.next();
        }
    }
    Ok(())
}

/// Port of `vlclua_playlist_play`.
pub fn vlclua_playlist_play(state: &mut LuaPlaylistState) -> VlcResult<()> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let mut inner = playlist.lock_inner()?;
    if inner.current_index.is_none() && inner.count() > 0 {
        inner.go_to(0)?;
    }
    inner.start();
    Ok(())
}

/// Port of `vlclua_playlist_pause` (toggle pause/resume).
pub fn vlclua_playlist_pause(state: &mut LuaPlaylistState) -> VlcResult<()> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let mut inner = playlist.lock_inner()?;
    if inner.player_state != PlayerState::Paused {
        inner.player_state = PlayerState::Paused;
    } else {
        inner.player_state = PlayerState::Playing;
    }
    Ok(())
}

/// Port of `vlclua_playlist_stop`.
pub fn vlclua_playlist_stop(state: &mut LuaPlaylistState) -> VlcResult<()> {
    let playlist = vlclua_get_playlist_internal(state)?;
    playlist.lock_inner()?.stop();
    Ok(())
}

/// Port of `vlclua_playlist_clear`.
pub fn vlclua_playlist_clear(state: &mut LuaPlaylistState) -> VlcResult<()> {
    let playlist = vlclua_get_playlist_internal(state)?;
    playlist.lock_inner()?.clear();
    Ok(())
}

/// Port of `vlclua_playlist_repeat_`.
fn vlclua_playlist_repeat_mode(
    state: &mut LuaPlaylistState,
    arg: Option<&str>,
    enabled_mode: PlaylistPlaybackRepeat,
) -> VlcResult<bool> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let mut inner = playlist.lock_inner()?;
    let enable = match arg {
        None => inner.playback_repeat != enabled_mode,
        Some(s) => take_bool(s),
    };
    inner.playback_repeat = if enable {
        enabled_mode
    } else {
        PlaylistPlaybackRepeat::None
    };
    Ok(enable)
}

/// Port of `vlclua_playlist_repeat`.
pub fn vlclua_playlist_repeat(
    state: &mut LuaPlaylistState,
    args: &[LuaArg],
) -> VlcResult<bool> {
    if args.len() > 1 {
        return Err(VlcError::InvalidArg("too many arguments".to_string()));
    }
    let arg = if args.is_empty() {
        None
    } else {
        Some(check_string(args, 0)?)
    };
    vlclua_playlist_repeat_mode(state, arg, PlaylistPlaybackRepeat::Current)
}

/// Port of `vlclua_playlist_loop`.
pub fn vlclua_playlist_loop(
    state: &mut LuaPlaylistState,
    args: &[LuaArg],
) -> VlcResult<bool> {
    if args.len() > 1 {
        return Err(VlcError::InvalidArg("too many arguments".to_string()));
    }
    let arg = if args.is_empty() {
        None
    } else {
        Some(check_string(args, 0)?)
    };
    vlclua_playlist_repeat_mode(state, arg, PlaylistPlaybackRepeat::All)
}

/// Port of `vlclua_playlist_get_repeat`.
pub fn vlclua_playlist_get_repeat(state: &LuaPlaylistState) -> VlcResult<bool> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let inner = playlist.lock_inner()?;
    Ok(inner.playback_repeat != PlaylistPlaybackRepeat::None)
}

/// Port of `vlclua_playlist_get_loop`.
pub fn vlclua_playlist_get_loop(state: &LuaPlaylistState) -> VlcResult<bool> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let inner = playlist.lock_inner()?;
    Ok(inner.playback_repeat == PlaylistPlaybackRepeat::All)
}

/// Port of `vlclua_playlist_random`.
pub fn vlclua_playlist_random(
    state: &mut LuaPlaylistState,
    args: &[LuaArg],
) -> VlcResult<bool> {
    if args.len() > 1 {
        return Err(VlcError::InvalidArg("too many arguments".to_string()));
    }
    let arg = if args.is_empty() {
        None
    } else {
        Some(check_string(args, 0)?)
    };
    let playlist = vlclua_get_playlist_internal(state)?;
    let mut inner = playlist.lock_inner()?;
    let enable = match arg {
        None => inner.playback_order != PlaylistPlaybackOrder::Random,
        Some(s) => take_bool(s),
    };
    inner.playback_order = if enable {
        PlaylistPlaybackOrder::Random
    } else {
        PlaylistPlaybackOrder::Normal
    };
    Ok(enable)
}

/// Port of `vlclua_playlist_get_random`.
pub fn vlclua_playlist_get_random(state: &LuaPlaylistState) -> VlcResult<bool> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let inner = playlist.lock_inner()?;
    Ok(inner.playback_order == PlaylistPlaybackOrder::Random)
}

/// Port of `vlclua_playlist_gotoitem`.
pub fn vlclua_playlist_gotoitem(state: &mut LuaPlaylistState, id: u64) -> VlcResult<()> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let mut inner = playlist.lock_inner()?;
    let Some(index) = inner.index_of_id(id) else {
        return Err(VlcError::NotFound(format!("playlist item {id} not found")));
    };
    inner.go_to(index)
}

/// Port of `vlclua_playlist_delete`.
pub fn vlclua_playlist_delete(state: &mut LuaPlaylistState, id: u64) -> VlcResult<()> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let mut inner = playlist.lock_inner()?;
    let Some(index) = inner.index_of_id(id) else {
        return Err(VlcError::NotFound(format!("playlist item {id} not found")));
    };
    inner.remove_one(index)?;
    Ok(())
}

/// Port of `vlclua_playlist_move`.
///
/// Moves `item_id` immediately after `target_id`.
pub fn vlclua_playlist_move(
    state: &mut LuaPlaylistState,
    item_id: u64,
    target_id: u64,
) -> VlcResult<()> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let mut inner = playlist.lock_inner()?;
    let item_index = inner
        .index_of_id(item_id)
        .ok_or_else(|| VlcError::NotFound(format!("playlist item {item_id} not found")))?;
    let target_index = inner
        .index_of_id(target_id)
        .ok_or_else(|| VlcError::NotFound(format!("target item {target_id} not found")))?;

    // If the current item was before the target, moving it shifts the target item by one.
    let new_index = if item_index <= target_index {
        target_index
    } else {
        target_index + 1
    };
    inner.move_one(item_index, new_index)
}

/// Port of `vlclua_playlist_add_common`.
pub fn vlclua_playlist_add_common(
    state: &mut LuaPlaylistState,
    items: &[InputItem],
    play: bool,
) -> VlcResult<usize> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let mut inner = playlist.lock_inner()?;
    let mut count = 0usize;
    for item in items {
        inner.append_one(item.clone());
        count += 1;
        if play {
            let last = inner.count() - 1;
            inner.play_at(last)?;
        }
    }
    Ok(count)
}

/// Port of `vlclua_playlist_add`.
pub fn vlclua_playlist_add(
    state: &mut LuaPlaylistState,
    items: &[InputItem],
) -> VlcResult<usize> {
    vlclua_playlist_add_common(state, items, true)
}

/// Port of `vlclua_playlist_enqueue`.
pub fn vlclua_playlist_enqueue(
    state: &mut LuaPlaylistState,
    items: &[InputItem],
) -> VlcResult<usize> {
    vlclua_playlist_add_common(state, items, false)
}

/// Port of `vlclua_playlist_get`.
pub fn vlclua_playlist_get(
    state: &LuaPlaylistState,
    item_id: u64,
) -> VlcResult<Option<PlaylistItemTable>> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let inner = playlist.lock_inner()?;
    let item = inner
        .index_of_id(item_id)
        .and_then(|idx| inner.items.get(idx))
        .map(push_playlist_item);
    Ok(item)
}

/// Port of `vlclua_playlist_list`.
pub fn vlclua_playlist_list(state: &LuaPlaylistState) -> VlcResult<Vec<PlaylistItemTable>> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let inner = playlist.lock_inner()?;
    Ok(inner.items.iter().map(push_playlist_item).collect())
}

/// Port of `vlclua_playlist_current`.
pub fn vlclua_playlist_current(state: &LuaPlaylistState) -> VlcResult<i64> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let inner = playlist.lock_inner()?;
    let id = inner
        .current_index
        .and_then(|idx| inner.items.get(idx))
        .map(|item| item.id as i64)
        .unwrap_or(-1);
    Ok(id)
}

/// Port of `vlclua_playlist_current_item`.
pub fn vlclua_playlist_current_item(
    state: &LuaPlaylistState,
) -> VlcResult<Option<PlaylistItemTable>> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let inner = playlist.lock_inner()?;
    let item = inner
        .current_index
        .and_then(|idx| inner.items.get(idx))
        .map(push_playlist_item);
    Ok(item)
}

/// Port of `vlclua_playlist_sort`.
pub fn vlclua_playlist_sort(
    state: &mut LuaPlaylistState,
    keyname: &str,
    descending: bool,
) -> VlcResult<()> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let mut inner = playlist.lock_inner()?;
    if keyname == "random" {
        inner.shuffle();
        return Ok(());
    }
    let key = PlaylistSortKey::from_str_key(keyname)
        .ok_or_else(|| VlcError::InvalidArg("Invalid search key.".to_string()))?;
    let order = if descending {
        PlaylistSortOrder::Descending
    } else {
        PlaylistSortOrder::Ascending
    };
    inner.sort(&[PlaylistSortCriterion { key, order }])
}

/// Port of `vlclua_playlist_status`.
pub fn vlclua_playlist_status(state: &LuaPlaylistState) -> VlcResult<&'static str> {
    let playlist = vlclua_get_playlist_internal(state)?;
    let inner = playlist.lock_inner()?;
    Ok(inner.player_state.as_lua_str())
}

/// Descriptor entry mirroring `luaL_Reg` in `vlclua_playlist_reg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LuaRegEntry {
    pub name: &'static str,
    pub func: fn(&mut LuaPlaylistState, &[LuaArg]) -> VlcResult<Vec<LuaArg>>,
}

fn wrap_prev(state: &mut LuaPlaylistState, _args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    vlclua_playlist_prev(state)?;
    Ok(Vec::new())
}

fn wrap_next(state: &mut LuaPlaylistState, _args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    vlclua_playlist_next(state)?;
    Ok(Vec::new())
}

fn wrap_skip(state: &mut LuaPlaylistState, args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    let n = check_integer(args, 0)?;
    vlclua_playlist_skip(state, n)?;
    Ok(Vec::new())
}

fn wrap_play(state: &mut LuaPlaylistState, _args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    vlclua_playlist_play(state)?;
    Ok(Vec::new())
}

fn wrap_pause(state: &mut LuaPlaylistState, _args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    vlclua_playlist_pause(state)?;
    Ok(Vec::new())
}

fn wrap_stop(state: &mut LuaPlaylistState, _args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    vlclua_playlist_stop(state)?;
    Ok(Vec::new())
}

fn wrap_clear(state: &mut LuaPlaylistState, _args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    vlclua_playlist_clear(state)?;
    Ok(Vec::new())
}

fn wrap_repeat(state: &mut LuaPlaylistState, args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    let b = vlclua_playlist_repeat(state, args)?;
    Ok(vec![LuaArg::Bool(b)])
}

fn wrap_loop(state: &mut LuaPlaylistState, args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    let b = vlclua_playlist_loop(state, args)?;
    Ok(vec![LuaArg::Bool(b)])
}

fn wrap_random(state: &mut LuaPlaylistState, args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    let b = vlclua_playlist_random(state, args)?;
    Ok(vec![LuaArg::Bool(b)])
}

fn wrap_get_repeat(state: &mut LuaPlaylistState, _args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    Ok(vec![LuaArg::Bool(vlclua_playlist_get_repeat(state)?)])
}

fn wrap_get_loop(state: &mut LuaPlaylistState, _args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    Ok(vec![LuaArg::Bool(vlclua_playlist_get_loop(state)?)])
}

fn wrap_get_random(state: &mut LuaPlaylistState, _args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    Ok(vec![LuaArg::Bool(vlclua_playlist_get_random(state)?)])
}

fn wrap_gotoitem(state: &mut LuaPlaylistState, args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    let id = check_u64(args, 0)?;
    vlclua_playlist_gotoitem(state, id)?;
    Ok(vec![LuaArg::Integer(0)])
}

fn wrap_add(state: &mut LuaPlaylistState, args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    let items = match args.first() {
        Some(LuaArg::ItemList(list)) => list.as_slice(),
        Some(LuaArg::Item(single)) => std::slice::from_ref(single),
        _ => return Ok(Vec::new()),
    };
    let count = vlclua_playlist_add(state, items)?;
    Ok(vec![LuaArg::Integer(count as i64)])
}

fn wrap_enqueue(state: &mut LuaPlaylistState, args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    let items = match args.first() {
        Some(LuaArg::ItemList(list)) => list.as_slice(),
        Some(LuaArg::Item(single)) => std::slice::from_ref(single),
        _ => return Ok(Vec::new()),
    };
    let count = vlclua_playlist_enqueue(state, items)?;
    Ok(vec![LuaArg::Integer(count as i64)])
}

fn wrap_get(state: &mut LuaPlaylistState, args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    let id = check_u64(args, 0)?;
    match vlclua_playlist_get(state, id)? {
        Some(item) => Ok(vec![LuaArg::ItemTable(item)]),
        None => Ok(vec![LuaArg::Nil]),
    }
}

fn wrap_list(state: &mut LuaPlaylistState, _args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    Ok(vec![LuaArg::ItemTableList(vlclua_playlist_list(state)?)])
}

fn wrap_current(state: &mut LuaPlaylistState, _args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    Ok(vec![LuaArg::Integer(vlclua_playlist_current(state)?)])
}

fn wrap_current_item(state: &mut LuaPlaylistState, _args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    match vlclua_playlist_current_item(state)? {
        Some(item) => Ok(vec![LuaArg::ItemTable(item)]),
        None => Ok(vec![LuaArg::Nil]),
    }
}

fn wrap_sort(state: &mut LuaPlaylistState, args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    let keyname = check_string(args, 0)?;
    let descending = match args.get(1) {
        Some(LuaArg::Bool(b)) => *b,
        None | Some(LuaArg::Nil) => false,
        _ => {
            return Err(VlcError::InvalidArg(
                "expected optional boolean at argument 2".to_string(),
            ));
        }
    };
    vlclua_playlist_sort(state, keyname, descending)?;
    Ok(vec![LuaArg::Integer(0)])
}

fn wrap_status(state: &mut LuaPlaylistState, _args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    Ok(vec![LuaArg::String(
        vlclua_playlist_status(state)?.to_string(),
    )])
}

fn wrap_delete(state: &mut LuaPlaylistState, args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    let id = check_u64(args, 0)?;
    vlclua_playlist_delete(state, id)?;
    Ok(vec![LuaArg::Integer(0)])
}

fn wrap_move(state: &mut LuaPlaylistState, args: &[LuaArg]) -> VlcResult<Vec<LuaArg>> {
    let item_id = check_u64(args, 0)?;
    let target_id = check_u64(args, 1)?;
    vlclua_playlist_move(state, item_id, target_id)?;
    Ok(vec![LuaArg::Integer(0)])
}

/// Port of `vlclua_playlist_reg`.
pub const VLCLUA_PLAYLIST_REG: &[LuaRegEntry] = &[
    LuaRegEntry { name: "prev", func: wrap_prev },
    LuaRegEntry { name: "next", func: wrap_next },
    LuaRegEntry { name: "skip", func: wrap_skip },
    LuaRegEntry { name: "play", func: wrap_play },
    LuaRegEntry { name: "pause", func: wrap_pause },
    LuaRegEntry { name: "stop", func: wrap_stop },
    LuaRegEntry { name: "clear", func: wrap_clear },
    LuaRegEntry { name: "repeat", func: wrap_repeat },
    LuaRegEntry { name: "repeat_", func: wrap_repeat },
    LuaRegEntry { name: "loop", func: wrap_loop },
    LuaRegEntry { name: "random", func: wrap_random },
    LuaRegEntry { name: "get_repeat", func: wrap_get_repeat },
    LuaRegEntry { name: "get_loop", func: wrap_get_loop },
    LuaRegEntry { name: "get_random", func: wrap_get_random },
    LuaRegEntry { name: "goto", func: wrap_gotoitem },
    LuaRegEntry { name: "gotoitem", func: wrap_gotoitem },
    LuaRegEntry { name: "add", func: wrap_add },
    LuaRegEntry { name: "enqueue", func: wrap_enqueue },
    LuaRegEntry { name: "get", func: wrap_get },
    LuaRegEntry { name: "list", func: wrap_list },
    LuaRegEntry { name: "current", func: wrap_current },
    LuaRegEntry { name: "current_item", func: wrap_current_item },
    LuaRegEntry { name: "sort", func: wrap_sort },
    LuaRegEntry { name: "status", func: wrap_status },
    LuaRegEntry { name: "delete", func: wrap_delete },
    LuaRegEntry { name: "move", func: wrap_move },
];

/// Port of `luaopen_playlist`: registers the `"playlist"` library dispatch table.
pub fn luaopen_playlist() -> HashMap<&'static str, fn(&mut LuaPlaylistState, &[LuaArg]) -> VlcResult<Vec<LuaArg>>> {
    let mut table = HashMap::with_capacity(VLCLUA_PLAYLIST_REG.len());
    for entry in VLCLUA_PLAYLIST_REG {
        table.insert(entry.name, entry.func);
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_state() -> LuaPlaylistState {
        let mut state = LuaPlaylistState::new();
        vlclua_set_playlist_internal(&mut state, Playlist::new());
        state
    }

    #[test]
    fn enqueue_add_and_navigation() {
        let mut state = make_state();
        assert_eq!(vlclua_playlist_current(&state).unwrap(), -1);
        assert_eq!(vlclua_playlist_status(&state).unwrap(), "stopped");

        let a = InputItem::new("file:///a.mp4")
            .with_title("Alpha")
            .with_duration(vlc_tick_from_sec(10));
        let b = InputItem::new("file:///b.mp4")
            .with_title("Beta")
            .with_duration(vlc_tick_from_sec(20));

        assert_eq!(vlclua_playlist_enqueue(&mut state, &[a]).unwrap(), 1);
        assert_eq!(vlclua_playlist_status(&state).unwrap(), "stopped");
        assert_eq!(vlclua_playlist_current(&state).unwrap(), -1);

        // `play` starts at index 0 when nothing is selected yet.
        vlclua_playlist_play(&mut state).unwrap();
        assert_eq!(vlclua_playlist_current(&state).unwrap(), 1);
        assert_eq!(vlclua_playlist_status(&state).unwrap(), "playing");

        // `add` appends and immediately plays the last added item.
        assert_eq!(vlclua_playlist_add(&mut state, &[b]).unwrap(), 1);
        assert_eq!(vlclua_playlist_current(&state).unwrap(), 2);

        vlclua_playlist_pause(&mut state).unwrap();
        assert_eq!(vlclua_playlist_status(&state).unwrap(), "paused");
        vlclua_playlist_pause(&mut state).unwrap();
        assert_eq!(vlclua_playlist_status(&state).unwrap(), "playing");

        vlclua_playlist_prev(&mut state).unwrap();
        assert_eq!(vlclua_playlist_current(&state).unwrap(), 1);
        vlclua_playlist_skip(&mut state, 1).unwrap();
        assert_eq!(vlclua_playlist_current(&state).unwrap(), 2);
    }

    #[test]
    fn repeat_loop_and_random_toggles() {
        let mut state = make_state();
        assert!(!vlclua_playlist_get_repeat(&state).unwrap());
        assert!(!vlclua_playlist_get_loop(&state).unwrap());
        assert!(!vlclua_playlist_get_random(&state).unwrap());

        assert!(vlclua_playlist_repeat(&mut state, &[]).unwrap());
        assert!(vlclua_playlist_get_repeat(&state).unwrap());
        assert!(!vlclua_playlist_get_loop(&state).unwrap());

        assert!(vlclua_playlist_loop(&mut state, &[LuaArg::String("on".into())]).unwrap());
        assert!(vlclua_playlist_get_repeat(&state).unwrap());
        assert!(vlclua_playlist_get_loop(&state).unwrap());

        assert!(!vlclua_playlist_loop(&mut state, &[LuaArg::String("off".into())]).unwrap());
        assert!(!vlclua_playlist_get_repeat(&state).unwrap());

        assert!(vlclua_playlist_random(&mut state, &[]).unwrap());
        assert!(vlclua_playlist_get_random(&state).unwrap());
        assert!(vlclua_playlist_random(&mut state, &[LuaArg::String("no".into())]).is_ok());
        assert!(!vlclua_playlist_get_random(&state).unwrap());
    }

    #[test]
    fn move_delete_and_sort_preserve_ids() {
        let mut state = make_state();
        let items = vec![
            InputItem::new("file:///c.mp3").with_title("Charlie").with_duration(vlc_tick_from_sec(30)),
            InputItem::new("file:///a.mp3").with_title("Alpha").with_duration(vlc_tick_from_sec(10)),
            InputItem::new("file:///b.mp3").with_title("Bravo").with_duration(vlc_tick_from_sec(20)),
        ];
        vlclua_playlist_enqueue(&mut state, &items).unwrap();
        vlclua_playlist_gotoitem(&mut state, 1).unwrap();
        assert_eq!(vlclua_playlist_current(&state).unwrap(), 1);

        // Move id=1 after id=3 -> order [2, 3, 1].
        vlclua_playlist_move(&mut state, 1, 3).unwrap();
        let ids: Vec<u64> = vlclua_playlist_list(&state)
            .unwrap()
            .into_iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(ids, vec![2, 3, 1]);
        assert_eq!(vlclua_playlist_current(&state).unwrap(), 1);

        // Sort by duration descending -> order [1 (30s), 3 (20s), 2 (10s)].
        vlclua_playlist_sort(&mut state, "duration", true).unwrap();
        let sorted_ids: Vec<u64> = vlclua_playlist_list(&state)
            .unwrap()
            .into_iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(sorted_ids, vec![1, 3, 2]);
        assert!(vlclua_playlist_sort(&mut state, "invalid_key", false).is_err());

        vlclua_playlist_delete(&mut state, 3).unwrap();
        assert!(vlclua_playlist_get(&state, 3).unwrap().is_none());
        assert_eq!(vlclua_playlist_list(&state).unwrap().len(), 2);
    }

    #[test]
    fn registration_table_dispatches_all_entries() {
        let reg = luaopen_playlist();
        assert!(reg.contains_key("repeat_"));
        assert!(reg.contains_key("gotoitem"));
        assert!(reg.contains_key("status"));
        assert_eq!(reg.len(), VLCLUA_PLAYLIST_REG.len());

        let mut state = make_state();
        let out = reg["status"](&mut state, &[]).unwrap();
        assert_eq!(out, vec![LuaArg::String("stopped".to_string())]);
    }
}
