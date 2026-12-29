//! Pure-Rust port of `videolan/vlc` `src/playlist/test.c`.
//!
//! Copyright (C) 2018 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.
//!
//! Self-contained playlist test suite and verification harness covering
//! insertion, movement, removal, clearing, subtree expansion, listener
//! notifications, prev/next/goto navigation, request conflict adaptation,
//! randomizer integration, Fisher-Yates shuffling, and stable multi-key sorting.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

use crate::prelude::*;

/// Playback repeat mode (`enum vlc_playlist_playback_repeat`).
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

/// Sort key (`enum vlc_playlist_sort_key`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SortKey {
    Title,
    Duration,
    Artist,
    Album,
    AlbumArtist,
    Genre,
    Date,
    TrackNumber,
    DiscNumber,
    Url,
    Rating,
    FileSize,
    FileModified,
}

/// Sort direction (`enum vlc_playlist_sort_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SortOrder {
    Ascending,
    Descending,
}

/// Sort criterion (`struct vlc_playlist_sort_criterion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SortCriterion {
    pub key: SortKey,
    pub order: SortOrder,
}

/// Preparsing depth (`enum vlc_playlist_preparsing`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PreparsingMode {
    #[default]
    Disabled,
    Enabled,
    Collapse,
    Recursive,
}

/// Action when a media is stopped (`enum vlc_playlist_media_stopped_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MediaStoppedAction {
    #[default]
    Continue,
    Stop,
    Exit,
}

/// Minimal `input_item_t` representation used by the playlist test harness.
#[derive(Debug, Clone)]
pub struct InputItem {
    pub url: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new input item (`input_item_New`).
    pub fn new(url: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Reference-counted handle to an [`InputItem`].
pub type InputItemHandle = Rc<RefCell<InputItem>>;

/// Hierarchical subtree node (`input_item_node_t`) used by `test_expand_item`.
#[derive(Debug, Clone)]
pub struct InputItemNode {
    pub item: InputItemHandle,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Creates a root node (`input_item_node_Create`).
    pub fn new(item: InputItemHandle) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    /// Appends a child media item and returns a mutable reference to the child node
    /// (`input_item_node_AppendItem`).
    pub fn append_item(&mut self, item: InputItemHandle) -> &mut InputItemNode {
        self.children.push(InputItemNode::new(item));
        let last = self.children.len() - 1;
        &mut self.children[last]
    }

    /// Collects all descendant items in pre-order depth-first traversal
    /// (`vlc_playlist_CollectChildren`).
    pub fn collect_children(&self, out: &mut Vec<InputItemHandle>) {
        for child in &self.children {
            out.push(Rc::clone(&child.item));
            child.collect_children(out);
        }
    }
}

/// Playlist entry (`vlc_playlist_item_t`).
#[derive(Debug, Clone)]
pub struct PlaylistItem {
    pub media: InputItemHandle,
    pub id: u64,
}

/// Reference-counted handle to a [`PlaylistItem`].
pub type PlaylistItemHandle = Rc<PlaylistItem>;

impl PlaylistItem {
    /// Creates a new playlist item (`vlc_playlist_item_New`).
    pub fn new(media: InputItemHandle, id: u64) -> PlaylistItemHandle {
        Rc::new(Self { media, id })
    }
}

/// Snapshot of playlist navigation state (`struct playlist_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PlaylistState {
    pub playlist_size: usize,
    pub current: isize,
    pub has_prev: bool,
    pub has_next: bool,
}

impl PlaylistState {
    /// Captures the current observable state (`playlist_state_init`).
    pub fn from_playlist(playlist: &Playlist) -> Self {
        Self {
            playlist_size: playlist.count(),
            current: playlist.current_index(),
            has_prev: playlist.has_prev(),
            has_next: playlist.has_next(),
        }
    }
}

/// Report recorded by `on_items_reset` (`struct items_reset_report`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ItemsResetReport {
    pub count: usize,
    pub state: PlaylistState,
}

/// Report recorded by `on_items_added` (`struct items_added_report`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ItemsAddedReport {
    pub index: usize,
    pub count: usize,
    pub state: PlaylistState,
}

/// Report recorded by `on_items_moved` (`struct items_moved_report`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ItemsMovedReport {
    pub index: usize,
    pub count: usize,
    pub target: usize,
    pub state: PlaylistState,
}

/// Report recorded by `on_items_removed` (`struct items_removed_report`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ItemsRemovedReport {
    pub index: usize,
    pub count: usize,
    pub state: PlaylistState,
}

/// Report recorded by `on_playback_repeat_changed` (`struct playback_repeat_changed_report`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaybackRepeatChangedReport {
    pub repeat: PlaybackRepeat,
}

/// Report recorded by `on_playback_order_changed` (`struct playback_order_changed_report`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaybackOrderChangedReport {
    pub order: PlaybackOrder,
}

/// Report recorded by `on_current_index_changed` (`struct current_index_changed_report`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CurrentIndexChangedReport {
    pub current: isize,
}

/// Report recorded by `on_has_prev_changed` (`struct has_prev_changed_report`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct HasPrevChangedReport {
    pub has_prev: bool,
}

/// Report recorded by `on_has_next_changed` (`struct has_next_changed_report`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct HasNextChangedReport {
    pub has_next: bool,
}

/// Aggregated callback trace (`struct callback_ctx`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CallbackCtx {
    pub vec_items_reset: Vec<ItemsResetReport>,
    pub vec_items_added: Vec<ItemsAddedReport>,
    pub vec_items_moved: Vec<ItemsMovedReport>,
    pub vec_items_removed: Vec<ItemsRemovedReport>,
    pub vec_playback_order_changed: Vec<PlaybackOrderChangedReport>,
    pub vec_playback_repeat_changed: Vec<PlaybackRepeatChangedReport>,
    pub vec_current_index_changed: Vec<CurrentIndexChangedReport>,
    pub vec_has_prev_changed: Vec<HasPrevChangedReport>,
    pub vec_has_next_changed: Vec<HasNextChangedReport>,
}

impl CallbackCtx {
    /// Creates an empty callback context (`CALLBACK_CTX_INITIALIZER`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears all recorded callback reports (`callback_ctx_reset`).
    pub fn reset(&mut self) {
        self.vec_items_reset.clear();
        self.vec_items_added.clear();
        self.vec_items_moved.clear();
        self.vec_items_removed.clear();
        self.vec_playback_repeat_changed.clear();
        self.vec_playback_order_changed.clear();
        self.vec_current_index_changed.clear();
        self.vec_has_prev_changed.clear();
        self.vec_has_next_changed.clear();
    }
}

/// Bitmask-style configuration selecting which callbacks a test listener records.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct CallbackMask {
    pub items_reset: bool,
    pub items_added: bool,
    pub items_moved: bool,
    pub items_removed: bool,
    pub playback_repeat_changed: bool,
    pub playback_order_changed: bool,
    pub current_index_changed: bool,
    pub has_prev_changed: bool,
    pub has_next_changed: bool,
}

/// Listener callbacks interface (`struct vlc_playlist_callbacks`).
pub trait PlaylistCallbacks {
    fn on_items_reset(&mut self, _playlist: &Playlist, _items: &[PlaylistItemHandle]) {}
    fn on_items_added(
        &mut self,
        _playlist: &Playlist,
        _index: usize,
        _items: &[PlaylistItemHandle],
    ) {
    }
    fn on_items_moved(&mut self, _playlist: &Playlist, _index: usize, _count: usize, _target: usize) {
    }
    fn on_items_removed(&mut self, _playlist: &Playlist, _index: usize, _count: usize) {}
    fn on_items_updated(
        &mut self,
        _playlist: &Playlist,
        _index: usize,
        _items: &[PlaylistItemHandle],
    ) {
    }
    fn on_playback_repeat_changed(&mut self, _playlist: &Playlist, _repeat: PlaybackRepeat) {}
    fn on_playback_order_changed(&mut self, _playlist: &Playlist, _order: PlaybackOrder) {}
    fn on_current_index_changed(&mut self, _playlist: &Playlist, _index: isize) {}
    fn on_has_prev_changed(&mut self, _playlist: &Playlist, _has_prev: bool) {}
    fn on_has_next_changed(&mut self, _playlist: &Playlist, _has_next: bool) {}
}

/// Recording listener mirroring the C `callback_on_*` functions.
#[derive(Debug, Clone)]
pub struct CallbackRecorder {
    ctx: Rc<RefCell<CallbackCtx>>,
    mask: CallbackMask,
}

impl CallbackRecorder {
    pub fn new(ctx: Rc<RefCell<CallbackCtx>>, mask: CallbackMask) -> Self {
        Self { ctx, mask }
    }
}

impl PlaylistCallbacks for CallbackRecorder {
    fn on_items_reset(&mut self, playlist: &Playlist, items: &[PlaylistItemHandle]) {
        if self.mask.items_reset {
            self.ctx.borrow_mut().vec_items_reset.push(ItemsResetReport {
                count: items.len(),
                state: PlaylistState::from_playlist(playlist),
            });
        }
    }

    fn on_items_added(
        &mut self,
        playlist: &Playlist,
        index: usize,
        items: &[PlaylistItemHandle],
    ) {
        if self.mask.items_added {
            self.ctx.borrow_mut().vec_items_added.push(ItemsAddedReport {
                index,
                count: items.len(),
                state: PlaylistState::from_playlist(playlist),
            });
        }
    }

    fn on_items_moved(&mut self, playlist: &Playlist, index: usize, count: usize, target: usize) {
        if self.mask.items_moved {
            self.ctx.borrow_mut().vec_items_moved.push(ItemsMovedReport {
                index,
                count,
                target,
                state: PlaylistState::from_playlist(playlist),
            });
        }
    }

    fn on_items_removed(&mut self, playlist: &Playlist, index: usize, count: usize) {
        if self.mask.items_removed {
            self.ctx
                .borrow_mut()
                .vec_items_removed
                .push(ItemsRemovedReport {
                    index,
                    count,
                    state: PlaylistState::from_playlist(playlist),
                });
        }
    }

    fn on_playback_repeat_changed(&mut self, _playlist: &Playlist, repeat: PlaybackRepeat) {
        if self.mask.playback_repeat_changed {
            self.ctx
                .borrow_mut()
                .vec_playback_repeat_changed
                .push(PlaybackRepeatChangedReport { repeat });
        }
    }

    fn on_playback_order_changed(&mut self, _playlist: &Playlist, order: PlaybackOrder) {
        if self.mask.playback_order_changed {
            self.ctx
                .borrow_mut()
                .vec_playback_order_changed
                .push(PlaybackOrderChangedReport { order });
        }
    }

    fn on_current_index_changed(&mut self, _playlist: &Playlist, index: isize) {
        if self.mask.current_index_changed {
            self.ctx
                .borrow_mut()
                .vec_current_index_changed
                .push(CurrentIndexChangedReport { current: index });
        }
    }

    fn on_has_prev_changed(&mut self, _playlist: &Playlist, has_prev: bool) {
        if self.mask.has_prev_changed {
            self.ctx
                .borrow_mut()
                .vec_has_prev_changed
                .push(HasPrevChangedReport { has_prev });
        }
    }

    fn on_has_next_changed(&mut self, _playlist: &Playlist, has_next: bool) {
        if self.mask.has_next_changed {
            self.ctx
                .borrow_mut()
                .vec_has_next_changed
                .push(HasNextChangedReport { has_next });
        }
    }
}

/// Deterministic XorShift64 PRNG so shuffle and randomizer tests stay pure Rust.
#[derive(Debug, Clone)]
struct Prng64 {
    state: u64,
}

impl Prng64 {
    const fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn next_bounded(&mut self, bound: usize) -> usize {
        debug_assert!(bound > 0);
        (self.next_u64() % bound as u64) as usize
    }
}

/// On-demand Fisher-Yates randomizer (`struct randomizer`).
#[derive(Debug, Clone)]
pub struct Randomizer {
    items: Vec<PlaylistItemHandle>,
    rng: Prng64,
    loop_mode: bool,
    head: usize,
    next: usize,
    history: usize,
}

impl Default for Randomizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Randomizer {
    const NOT_SAME_BEFORE: usize = 1;

    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            rng: Prng64::new(0x517C_C1B7_2722_0A95),
            loop_mode: false,
            head: 0,
            next: 0,
            history: 0,
        }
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

    fn index_of(&self, item: &PlaylistItemHandle) -> Option<usize> {
        self.items.iter().position(|entry| Rc::ptr_eq(entry, item))
    }

    fn determine_one(&mut self, avoid_last_n: usize) {
        assert!(self.head < self.items.len());
        assert!(self.items.len() - self.head > avoid_last_n);
        let range_len = self.items.len() - self.head - avoid_last_n;
        let selected = self.head + self.rng.next_bounded(range_len);
        self.items.swap(self.head, selected);
        if self.head == self.history {
            self.history += 1;
        }
        self.head += 1;
    }

    fn auto_reshuffle(&mut self) {
        assert!(!self.items.is_empty());
        self.head = 0;
        self.next = 0;
        self.history = 0;
        let mut avoid_last_n = Self::NOT_SAME_BEFORE.min(self.items.len() - 1);
        while avoid_last_n > 0 {
            self.determine_one(avoid_last_n);
            avoid_last_n -= 1;
        }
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
        if self.loop_mode {
            !self.items.is_empty()
        } else {
            self.next < self.items.len()
        }
    }

    pub fn peek_prev(&self) -> Option<PlaylistItemHandle> {
        if !self.has_prev() {
            return None;
        }
        let idx = (self.next + self.items.len() - 2) % self.items.len();
        Some(Rc::clone(&self.items[idx]))
    }

    pub fn peek_next(&mut self) -> Option<PlaylistItemHandle> {
        if !self.has_next() {
            return None;
        }
        if self.next == self.items.len() && self.next == self.history {
            assert!(self.loop_mode);
            self.auto_reshuffle();
        }
        if self.next == self.head {
            self.determine_one(0);
        }
        Some(Rc::clone(&self.items[self.next]))
    }

    pub fn prev(&mut self) -> Option<PlaylistItemHandle> {
        let item = self.peek_prev()?;
        self.next = if self.next > 0 {
            self.next - 1
        } else {
            self.items.len() - 1
        };
        Some(item)
    }

    pub fn next_item(&mut self) -> Option<PlaylistItemHandle> {
        let item = self.peek_next()?;
        self.next += 1;
        if self.next == self.items.len() && self.next != self.head {
            self.next = 0;
        }
        Some(item)
    }

    pub fn add(&mut self, items: &[PlaylistItemHandle]) {
        let insert_at = self.history;
        self.items
            .splice(insert_at..insert_at, items.iter().cloned());
        if self.next > self.history {
            self.next += items.len();
        }
        self.history += items.len();
    }

    pub fn select(&mut self, item: &PlaylistItemHandle) {
        let mut index = self
            .index_of(item)
            .expect("selected item must exist in randomizer");
        let selected = Rc::clone(&self.items[index]);
        if self.history > 0 && index >= self.history {
            if index > self.history {
                self.items[self.history..=index].rotate_right(1);
                index = self.history;
            }
            self.history = (self.history + 1) % self.items.len();
        }

        if index >= self.head {
            self.items[index] = Rc::clone(&self.items[self.head]);
            self.items[self.head] = selected;
            self.head += 1;
        } else if index < self.items.len() - 1 {
            self.items[index..self.head].rotate_left(1);
            self.items[self.head - 1] = selected;
        }
        self.next = self.head;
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
            self.items[index] = Rc::clone(&self.items[self.history - 1]);
            index = self.history - 1;
            self.history -= 1;
        }
        self.items.remove(index);
    }

    pub fn remove(&mut self, items: &[PlaylistItemHandle]) {
        for item in items {
            if let Some(idx) = self.index_of(item) {
                self.remove_at(idx);
            }
        }
    }
}

/// Moves a contiguous slice `[index..index + count]` to start at `target`
/// (`vlc_vector_move_slice`).
pub fn move_slice<T>(vec: &mut Vec<T>, index: usize, count: usize, target: usize) {
    assert!(index + count <= vec.len());
    assert!(target + count <= vec.len());
    if count == 0 || index == target {
        return;
    }
    let moved: Vec<T> = vec.drain(index..index + count).collect();
    let mut tail = vec.split_off(target);
    vec.extend(moved);
    vec.append(&mut tail);
}

/// Opaque listener handle (`vlc_playlist_listener_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ListenerId(usize);

struct ListenerEntry {
    id: usize,
    callbacks: Rc<RefCell<dyn PlaylistCallbacks>>,
}

#[derive(Debug, Copy, Clone)]
struct SavedState {
    current: isize,
    has_prev: bool,
    has_next: bool,
}

/// Self-contained pure-Rust VLC playlist (`vlc_playlist_t`) supporting all
/// operations exercised by `src/playlist/test.c`.
pub struct Playlist {
    pub recursive: PreparsingMode,
    pub stopped_action: MediaStoppedAction,
    pub items: Vec<PlaylistItemHandle>,
    pub randomizer: Randomizer,
    pub current: isize,
    pub has_prev: bool,
    pub has_next: bool,
    pub repeat: PlaybackRepeat,
    pub order: PlaybackOrder,
    listeners: Vec<ListenerEntry>,
    next_listener_id: usize,
    idgen: u64,
    rng: Prng64,
}

impl Default for Playlist {
    fn default() -> Self {
        Self::new(PreparsingMode::Disabled)
    }
}

impl Playlist {
    /// Creates a new playlist (`vlc_playlist_New`).
    pub fn new(recursive: PreparsingMode) -> Self {
        Self {
            recursive,
            stopped_action: MediaStoppedAction::Continue,
            items: Vec::new(),
            randomizer: Randomizer::new(),
            current: -1,
            has_prev: false,
            has_next: false,
            repeat: PlaybackRepeat::None,
            order: PlaybackOrder::Normal,
            listeners: Vec::new(),
            next_listener_id: 1,
            idgen: 0,
            rng: Prng64::new(0xA409_3822_299F_31D0),
        }
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }

    pub fn get(&self, index: usize) -> &PlaylistItemHandle {
        &self.items[index]
    }

    pub fn index_of(&self, item: &PlaylistItemHandle) -> isize {
        self.items
            .iter()
            .position(|entry| Rc::ptr_eq(entry, item))
            .map(|idx| idx as isize)
            .unwrap_or(-1)
    }

    pub fn index_of_media(&self, media: &InputItemHandle) -> isize {
        self.items
            .iter()
            .position(|entry| Rc::ptr_eq(&entry.media, media))
            .map(|idx| idx as isize)
            .unwrap_or(-1)
    }

    pub fn current_index(&self) -> isize {
        self.current
    }

    pub fn has_prev(&self) -> bool {
        self.has_prev
    }

    pub fn has_next(&self) -> bool {
        self.has_next
    }

    pub fn playback_repeat(&self) -> PlaybackRepeat {
        self.repeat
    }

    pub fn playback_order(&self) -> PlaybackOrder {
        self.order
    }

    fn save_state(&self) -> SavedState {
        SavedState {
            current: self.current,
            has_prev: self.has_prev,
            has_next: self.has_next,
        }
    }

    fn listener_snapshot(&self) -> Vec<Rc<RefCell<dyn PlaylistCallbacks>>> {
        self.listeners
            .iter()
            .map(|entry| Rc::clone(&entry.callbacks))
            .collect()
    }

    fn notify_state_changes(&self, saved: SavedState) {
        let listeners = self.listener_snapshot();
        if saved.current != self.current {
            for cb in &listeners {
                cb.borrow_mut()
                    .on_current_index_changed(self, self.current);
            }
        }
        if saved.has_prev != self.has_prev {
            for cb in &listeners {
                cb.borrow_mut().on_has_prev_changed(self, self.has_prev);
            }
        }
        if saved.has_next != self.has_next {
            for cb in &listeners {
                cb.borrow_mut().on_has_next_changed(self, self.has_next);
            }
        }
    }

    fn compute_has_prev(&self) -> bool {
        match self.order {
            PlaybackOrder::Normal => {
                if self.current == -1 {
                    false
                } else if self.repeat == PlaybackRepeat::All {
                    !self.items.is_empty()
                } else {
                    self.current > 0
                }
            }
            PlaybackOrder::Random => self.randomizer.has_prev(),
        }
    }

    fn compute_has_next(&self) -> bool {
        match self.order {
            PlaybackOrder::Normal => {
                if self.repeat == PlaybackRepeat::All {
                    !self.items.is_empty()
                } else {
                    self.current < (self.items.len() as isize) - 1
                }
            }
            PlaybackOrder::Random => {
                if self.repeat == PlaybackRepeat::All {
                    !self.items.is_empty()
                } else {
                    self.randomizer.has_next()
                }
            }
        }
    }

    fn get_prev_index(&self) -> usize {
        match self.order {
            PlaybackOrder::Normal => match self.repeat {
                PlaybackRepeat::None | PlaybackRepeat::Current => (self.current - 1) as usize,
                PlaybackRepeat::All => {
                    if self.current == 0 {
                        self.items.len() - 1
                    } else {
                        (self.current - 1) as usize
                    }
                }
            },
            PlaybackOrder::Random => {
                let prev = self
                    .randomizer
                    .peek_prev()
                    .expect("previous item must exist");
                let idx = self.index_of(&prev);
                assert!(idx >= 0);
                idx as usize
            }
        }
    }

    fn get_next_index(&mut self) -> usize {
        match self.order {
            PlaybackOrder::Normal => match self.repeat {
                PlaybackRepeat::None | PlaybackRepeat::Current => {
                    assert!(self.current < (self.items.len() as isize) - 1);
                    (self.current + 1) as usize
                }
                PlaybackRepeat::All => {
                    assert!(!self.items.is_empty());
                    ((self.current + 1) as usize) % self.items.len()
                }
            },
            PlaybackOrder::Random => {
                let next = self.randomizer.peek_next().expect("next item must exist");
                let idx = self.index_of(&next);
                assert!(idx >= 0);
                idx as usize
            }
        }
    }

    fn set_current_index(&mut self, index: isize) {
        let saved = self.save_state();
        self.current = index;
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();
        self.notify_state_changes(saved);
    }

    /// Registers a listener (`vlc_playlist_AddListener`).
    pub fn add_listener(
        &mut self,
        callbacks: Rc<RefCell<dyn PlaylistCallbacks>>,
        notify_current_state: bool,
    ) -> ListenerId {
        let id = self.next_listener_id;
        self.next_listener_id += 1;
        self.listeners.push(ListenerEntry {
            id,
            callbacks: Rc::clone(&callbacks),
        });
        if notify_current_state {
            let mut cb = callbacks.borrow_mut();
            cb.on_items_reset(self, &self.items);
            cb.on_playback_repeat_changed(self, self.repeat);
            cb.on_playback_order_changed(self, self.order);
            cb.on_current_index_changed(self, self.current);
            cb.on_has_prev_changed(self, self.has_prev);
            cb.on_has_next_changed(self, self.has_next);
        }
        ListenerId(id)
    }

    /// Removes a previously registered listener (`vlc_playlist_RemoveListener`).
    pub fn remove_listener(&mut self, id: ListenerId) {
        self.listeners.retain(|entry| entry.id != id.0);
    }

    fn media_to_items(&mut self, media: &[InputItemHandle]) -> Vec<PlaylistItemHandle> {
        media
            .iter()
            .map(|m| {
                let id = self.idgen;
                self.idgen += 1;
                PlaylistItem::new(Rc::clone(m), id)
            })
            .collect()
    }

    fn items_inserted(&mut self, index: usize, count: usize) {
        if self.order == PlaybackOrder::Random {
            let added = self.items[index..index + count].to_vec();
            self.randomizer.add(&added);
        }
        let saved = self.save_state();
        if self.current >= index as isize {
            self.current += count as isize;
        }
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();

        let listeners = self.listener_snapshot();
        for cb in &listeners {
            cb.borrow_mut()
                .on_items_added(self, index, &self.items[index..index + count]);
        }
        self.notify_state_changes(saved);
    }

    /// Appends one media item (`vlc_playlist_AppendOne`).
    pub fn append_one(&mut self, media: InputItemHandle) -> VlcResult<()> {
        let len = self.items.len();
        self.insert(len, &[media])
    }

    /// Appends multiple media items (`vlc_playlist_Append`).
    pub fn append(&mut self, media: &[InputItemHandle]) -> VlcResult<()> {
        let len = self.items.len();
        self.insert(len, media)
    }

    /// Inserts one media item at `index` (`vlc_playlist_InsertOne`).
    pub fn insert_one(&mut self, index: usize, media: InputItemHandle) -> VlcResult<()> {
        self.insert(index, &[media])
    }

    /// Inserts media items at `index` (`vlc_playlist_Insert`).
    pub fn insert(&mut self, index: usize, media: &[InputItemHandle]) -> VlcResult<()> {
        assert!(index <= self.items.len());
        let new_items = self.media_to_items(media);
        let count = new_items.len();
        self.items.splice(index..index, new_items);
        self.items_inserted(index, count);
        Ok(())
    }

    /// Moves a slice of items (`vlc_playlist_Move`).
    pub fn move_items(&mut self, index: usize, count: usize, target: usize) {
        assert!(index + count <= self.items.len());
        assert!(target + count <= self.items.len());
        move_slice(&mut self.items, index, count, target);

        let saved = self.save_state();
        if self.current != -1 {
            let cur = self.current as usize;
            if index < target {
                if cur >= index && cur < index + count {
                    self.current += (target - index) as isize;
                } else if cur >= index + count && cur < target + count {
                    self.current -= count as isize;
                }
            } else if cur >= index && cur < index + count {
                self.current -= (index - target) as isize;
            } else if cur >= target && cur < index {
                self.current += count as isize;
            }
        }
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();

        let listeners = self.listener_snapshot();
        for cb in &listeners {
            cb.borrow_mut().on_items_moved(self, index, count, target);
        }
        self.notify_state_changes(saved);
    }

    /// Removes one item at `index` (`vlc_playlist_RemoveOne`).
    pub fn remove_one(&mut self, index: usize) {
        self.remove(index, 1);
    }

    /// Removes `count` items starting at `index` (`vlc_playlist_Remove`).
    pub fn remove(&mut self, index: usize, count: usize) {
        assert!(index < self.items.len());
        assert!(index + count <= self.items.len());

        if self.order == PlaybackOrder::Random {
            let removing = self.items[index..index + count].to_vec();
            self.randomizer.remove(&removing);
        }
        self.items.drain(index..index + count);

        let saved = self.save_state();
        if self.current != -1 {
            let cur = self.current as usize;
            if cur >= index && cur < index + count {
                if index < self.items.len() {
                    self.current = index as isize;
                } else {
                    self.current = -1;
                }
            } else if cur >= index + count {
                self.current -= count as isize;
            }
        }
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();

        let listeners = self.listener_snapshot();
        for cb in &listeners {
            cb.borrow_mut().on_items_removed(self, index, count);
        }
        self.notify_state_changes(saved);
    }

    /// Clears all items (`vlc_playlist_Clear`).
    pub fn clear(&mut self) {
        self.items.clear();
        if self.order == PlaybackOrder::Random {
            self.randomizer.clear();
        }
        let saved = self.save_state();
        self.current = -1;
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();

        let listeners = self.listener_snapshot();
        for cb in &listeners {
            cb.borrow_mut().on_items_reset(self, &self.items);
        }
        self.notify_state_changes(saved);
    }

    fn replace(&mut self, index: usize, media: InputItemHandle) {
        assert!(index < self.items.len());
        let id = self.idgen;
        self.idgen += 1;
        let item = PlaylistItem::new(media, id);
        if self.order == PlaybackOrder::Random {
            let old = Rc::clone(&self.items[index]);
            self.randomizer.remove(&[old]);
            self.randomizer.add(&[Rc::clone(&item)]);
        }
        self.items[index] = item;

        let saved = self.save_state();
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();
        let listeners = self.listener_snapshot();
        for cb in &listeners {
            cb.borrow_mut()
                .on_items_updated(self, index, &self.items[index..=index]);
        }
        self.notify_state_changes(saved);
    }

    /// Expands an item into its flattened subtree (`vlc_playlist_ExpandItem`).
    pub fn expand_item(&mut self, index: usize, node: &InputItemNode) -> VlcResult<()> {
        assert!(index < self.items.len());
        let mut flatten = Vec::new();
        node.collect_children(&mut flatten);
        if flatten.is_empty() {
            self.remove_one(index);
            return Ok(());
        }
        self.replace(index, Rc::clone(&flatten[0]));
        if flatten.len() > 1 {
            let tail = self.media_to_items(&flatten[1..]);
            let tail_len = tail.len();
            self.items.splice(index + 1..index + 1, tail);
            self.items_inserted(index + 1, tail_len);
        }
        Ok(())
    }

    /// Sets playback repeat mode (`vlc_playlist_SetPlaybackRepeat`).
    pub fn set_playback_repeat(&mut self, repeat: PlaybackRepeat) {
        if self.repeat == repeat {
            return;
        }
        self.repeat = repeat;
        if self.order == PlaybackOrder::Random {
            self.randomizer
                .set_loop(self.repeat == PlaybackRepeat::All);
        }
        let saved = self.save_state();
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();
        let listeners = self.listener_snapshot();
        for cb in &listeners {
            cb.borrow_mut()
                .on_playback_repeat_changed(self, self.repeat);
        }
        self.notify_state_changes(saved);
    }

    /// Sets playback order (`vlc_playlist_SetPlaybackOrder`).
    pub fn set_playback_order(&mut self, order: PlaybackOrder) {
        if self.order == order {
            return;
        }
        self.order = order;
        if self.order == PlaybackOrder::Random {
            assert_eq!(self.randomizer.count(), 0);
            if !self.items.is_empty() {
                self.randomizer.add(&self.items);
            }
            self.randomizer
                .set_loop(self.repeat == PlaybackRepeat::All);
        } else {
            self.randomizer.clear();
        }
        let saved = self.save_state();
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();
        let listeners = self.listener_snapshot();
        for cb in &listeners {
            cb.borrow_mut().on_playback_order_changed(self, self.order);
        }
        self.notify_state_changes(saved);
    }

    /// Selects the previous item (`vlc_playlist_Prev`).
    pub fn prev(&mut self) -> VlcResult<()> {
        if !self.compute_has_prev() {
            return Err(VlcError::Generic("no previous item".to_string()));
        }
        let index = self.get_prev_index();
        if self.order == PlaybackOrder::Random {
            let selected = self.randomizer.prev().expect("previous item must exist");
            assert!(Rc::ptr_eq(&selected, &self.items[index]));
        }
        self.set_current_index(index as isize);
        Ok(())
    }

    /// Selects the next item (`vlc_playlist_Next`).
    pub fn next(&mut self) -> VlcResult<()> {
        if !self.compute_has_next() {
            return Err(VlcError::Generic("no next item".to_string()));
        }
        let index = self.get_next_index();
        if self.order == PlaybackOrder::Random {
            let selected = self.randomizer.next_item().expect("next item must exist");
            assert!(Rc::ptr_eq(&selected, &self.items[index]));
        }
        self.set_current_index(index as isize);
        Ok(())
    }

    /// Jumps directly to `index` or deselects when `-1` (`vlc_playlist_GoTo`).
    pub fn go_to(&mut self, index: isize) -> VlcResult<()> {
        if index < -1 || (index >= 0 && (index as usize) >= self.items.len()) {
            return Err(VlcError::InvalidArg(format!(
                "playlist index {index} out of bounds"
            )));
        }
        if index != -1 && self.order == PlaybackOrder::Random {
            let item = Rc::clone(&self.items[index as usize]);
            self.randomizer.select(&item);
        }
        self.set_current_index(index);
        Ok(())
    }

    /// Clamps `index` to playlist size and inserts (`vlc_playlist_RequestInsert`).
    pub fn request_insert(&mut self, index: usize, media: &[InputItemHandle]) -> VlcResult<()> {
        let clamped = index.min(self.items.len());
        self.insert(clamped, media)
    }

    fn find_real_index(&self, item: &PlaylistItemHandle, index_hint: isize) -> isize {
        if index_hint >= 0 && (index_hint as usize) < self.items.len() {
            if Rc::ptr_eq(item, &self.items[index_hint as usize]) {
                return index_hint;
            }
        }
        self.index_of(item)
    }

    fn find_indices(&self, items: &[PlaylistItemHandle], mut index_hint: isize) -> Vec<usize> {
        let mut indices = Vec::with_capacity(items.len());
        for item in items {
            let real_index = self.find_real_index(item, index_hint);
            if real_index != -1 {
                indices.push(real_index as usize);
                index_hint = real_index + 1;
            }
        }
        indices
    }

    fn remove_by_slices(&mut self, sorted_indices: &[usize]) {
        if sorted_indices.is_empty() {
            return;
        }
        let mut last_index = sorted_indices[sorted_indices.len() - 1];
        let mut slice_size = 1;
        for &index in sorted_indices[..sorted_indices.len() - 1].iter().rev() {
            if index == last_index - 1 {
                slice_size += 1;
            } else {
                self.remove(last_index, slice_size);
                slice_size = 1;
            }
            last_index = index;
        }
        self.remove(last_index, slice_size);
    }

    fn regroup(&mut self, indices: &mut [usize], head_index: usize) -> usize {
        let mut head = indices[head_index];
        if head_index == 0 {
            return head;
        }
        let mut slice_size = 1;
        let mut last_index = indices[head_index - 1];
        for i in (1..head_index).rev() {
            let mut index = indices[i - 1];
            if index == last_index - 1 {
                slice_size += 1;
            } else {
                assert_ne!(last_index, head);
                if last_index < head {
                    assert!(head >= slice_size);
                    head -= slice_size;
                    for item in &mut indices[..=i] {
                        if *item >= last_index + slice_size && *item < head {
                            *item -= slice_size;
                        }
                    }
                } else {
                    for item in &mut indices[..=i] {
                        if *item >= head && *item < last_index {
                            *item += slice_size;
                        }
                    }
                }
                index = indices[i - 1];
                self.move_items(last_index, slice_size, head);
                slice_size = 1;
            }
            last_index = index;
        }
        if last_index < head {
            assert!(head >= slice_size);
            head -= slice_size;
        }
        self.move_items(last_index, slice_size, head);
        head
    }

    fn move_by_slices(&mut self, indices: &mut [usize], target: usize) {
        let count = indices.len();
        assert!(count > 0);
        let mut i = count - 1;
        while i > 0 {
            if indices[i - 1] != indices[i] - 1 {
                break;
            }
            i -= 1;
        }
        let head = self.regroup(indices, i);
        if head != target {
            self.move_items(head, count, target);
        }
    }

    /// Resolves and removes `items` in minimal contiguous slices (`vlc_playlist_RequestRemove`).
    pub fn request_remove(
        &mut self,
        items: &[PlaylistItemHandle],
        index_hint: isize,
    ) -> VlcResult<()> {
        let mut indices = self.find_indices(items, index_hint);
        if !indices.is_empty() {
            indices.sort_unstable();
            self.remove_by_slices(&indices);
        }
        Ok(())
    }

    /// Resolves and moves `items` to `target` preserving requested order (`vlc_playlist_RequestMove`).
    pub fn request_move(
        &mut self,
        items: &[PlaylistItemHandle],
        mut target: usize,
        index_hint: isize,
    ) -> VlcResult<()> {
        let mut indices = self.find_indices(items, index_hint);
        let move_count = indices.len();
        if move_count > 0 {
            let size = self.count();
            assert!(size >= move_count);
            if target + move_count > size {
                target = size - move_count;
            }
            self.move_by_slices(&mut indices, target);
        }
        Ok(())
    }

    /// Resolves `item` using optional `index_hint` and selects it (`vlc_playlist_RequestGoTo`).
    pub fn request_go_to(
        &mut self,
        item: Option<&PlaylistItemHandle>,
        index_hint: isize,
    ) -> VlcResult<()> {
        let real_index = match item {
            Some(it) => self.find_real_index(it, index_hint),
            None => -1,
        };
        self.go_to(real_index)
    }

    /// Fisher-Yates shuffle (`vlc_playlist_Shuffle`).
    pub fn shuffle(&mut self) {
        if self.items.len() < 2 {
            return;
        }
        let current_item = if self.current != -1 {
            Some(Rc::clone(&self.items[self.current as usize]))
        } else {
            None
        };

        for i in (1..self.items.len()).rev() {
            let selected = self.rng.next_bounded(i + 1);
            self.items.swap(i, selected);
        }

        let mut saved = None;
        if let Some(ref cur) = current_item {
            saved = Some(self.save_state());
            self.current = self.index_of(cur);
            self.has_prev = self.compute_has_prev();
            self.has_next = self.compute_has_next();
        }

        let listeners = self.listener_snapshot();
        for cb in &listeners {
            cb.borrow_mut().on_items_reset(self, &self.items);
        }
        if let Some(s) = saved {
            self.notify_state_changes(s);
        }
    }

    /// Stable multi-criterion sort (`vlc_playlist_Sort`).
    pub fn sort(&mut self, criteria: &[SortCriterion]) -> VlcResult<()> {
        assert!(!criteria.is_empty());
        let current_item = if self.current != -1 {
            Some(Rc::clone(&self.items[self.current as usize]))
        } else {
            None
        };

        let mut metas: Vec<SortMeta> = self
            .items
            .iter()
            .enumerate()
            .map(|(idx, item)| SortMeta::from_item(idx, item))
            .collect();

        metas.sort_by(|a, b| compare_sort_meta(a, b, criteria));

        for (i, meta) in metas.into_iter().enumerate() {
            self.items[i] = meta.item;
        }

        let mut saved = None;
        if let Some(ref cur) = current_item {
            saved = Some(self.save_state());
            self.current = self.index_of(cur);
            self.has_prev = self.compute_has_prev();
            self.has_next = self.compute_has_next();
        }

        let listeners = self.listener_snapshot();
        for cb in &listeners {
            cb.borrow_mut().on_items_reset(self, &self.items);
        }
        if let Some(s) = saved {
            self.notify_state_changes(s);
        }
        Ok(())
    }
}

struct SortMeta {
    item: PlaylistItemHandle,
    index: usize,
    title_or_name: String,
    duration: VlcTick,
    artist: Option<String>,
    album: Option<String>,
    album_artist: Option<String>,
    genre: Option<String>,
    url: Option<String>,
    date: Option<i64>,
    track_number: Option<i64>,
    disc_number: Option<i64>,
    rating: Option<i64>,
}

impl SortMeta {
    fn from_item(index: usize, item: &PlaylistItemHandle) -> Self {
        let media = item.media.borrow();
        let title_or_name = media
            .meta
            .get("Title")
            .filter(|s| !s.is_empty())
            .unwrap_or(media.name.as_str())
            .to_string();
        let duration = if media.duration <= 0 {
            0
        } else {
            media.duration
        };
        Self {
            item: Rc::clone(item),
            index,
            title_or_name,
            duration,
            artist: media.meta.get("Artist").map(str::to_string),
            album: media.meta.get("Album").map(str::to_string),
            album_artist: media.meta.get("AlbumArtist").map(str::to_string),
            genre: media.meta.get("Genre").map(str::to_string),
            url: media.meta.get("URL").map(str::to_string),
            date: media.meta.get("Date").and_then(|s| s.parse::<i64>().ok()),
            track_number: media
                .meta
                .get("TrackNumber")
                .and_then(|s| s.parse::<i64>().ok()),
            disc_number: media
                .meta
                .get("DiscNumber")
                .and_then(|s| s.parse::<i64>().ok()),
            rating: media.meta.get("Rating").and_then(|s| s.parse::<i64>().ok()),
        }
    }
}

fn compare_ascii_ci(a: &str, b: &str) -> Ordering {
    for (ca, cb) in a.bytes().zip(b.bytes()) {
        let ord = ca.to_ascii_lowercase().cmp(&cb.to_ascii_lowercase());
        if ord != Ordering::Equal {
            return ord;
        }
    }
    a.len().cmp(&b.len())
}

fn compare_filename_str(a: &str, b: &str) -> Ordering {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let (mut i, mut j) = (0, 0);
    while i < ab.len() && j < bb.len() {
        if ab[i].is_ascii_digit() && bb[j].is_ascii_digit() {
            let mut ia = i;
            while ia < ab.len() && ab[ia] == b'0' {
                ia += 1;
            }
            let mut jb = j;
            while jb < bb.len() && bb[jb] == b'0' {
                jb += 1;
            }
            let mut ea = ia;
            while ea < ab.len() && ab[ea].is_ascii_digit() {
                ea += 1;
            }
            let mut eb = jb;
            while eb < bb.len() && bb[eb].is_ascii_digit() {
                eb += 1;
            }
            let len_ord = (ea - ia).cmp(&(eb - jb));
            if len_ord != Ordering::Equal {
                return len_ord;
            }
            let num_ord = ab[ia..ea].cmp(&bb[jb..eb]);
            if num_ord != Ordering::Equal {
                return num_ord;
            }
            let zero_ord = (ia - i).cmp(&(jb - j));
            if zero_ord != Ordering::Equal {
                return zero_ord;
            }
            i = ea;
            j = eb;
        } else {
            let ord = ab[i]
                .to_ascii_lowercase()
                .cmp(&bb[j].to_ascii_lowercase());
            if ord != Ordering::Equal {
                return ord;
            }
            i += 1;
            j += 1;
        }
    }
    ab.len().cmp(&bb.len())
}

fn compare_opt_str(a: Option<&str>, b: Option<&str>, natural: bool) -> Ordering {
    match (a, b) {
        (Some(sa), Some(sb)) => {
            if natural {
                compare_filename_str(sa, sb)
            } else {
                compare_ascii_ci(sa, sb)
            }
        }
        (None, None) => Ordering::Equal,
        (Some(_), None) => Ordering::Greater,
        (None, Some(_)) => Ordering::Less,
    }
}

fn compare_meta_by_key(a: &SortMeta, b: &SortMeta, key: SortKey) -> Ordering {
    match key {
        SortKey::Title => compare_filename_str(&a.title_or_name, &b.title_or_name),
        SortKey::Duration => a.duration.cmp(&b.duration),
        SortKey::Artist => compare_opt_str(a.artist.as_deref(), b.artist.as_deref(), false),
        SortKey::Album => compare_opt_str(a.album.as_deref(), b.album.as_deref(), true),
        SortKey::AlbumArtist => {
            compare_opt_str(a.album_artist.as_deref(), b.album_artist.as_deref(), false)
        }
        SortKey::Genre => compare_opt_str(a.genre.as_deref(), b.genre.as_deref(), false),
        SortKey::Date => a.date.cmp(&b.date),
        SortKey::TrackNumber => a.track_number.cmp(&b.track_number),
        SortKey::DiscNumber => a.disc_number.cmp(&b.disc_number),
        SortKey::Url => compare_opt_str(a.url.as_deref(), b.url.as_deref(), true),
        SortKey::Rating => a.rating.cmp(&b.rating),
        SortKey::FileSize | SortKey::FileModified => Ordering::Equal,
    }
}

fn compare_sort_meta(a: &SortMeta, b: &SortMeta, criteria: &[SortCriterion]) -> Ordering {
    for criterion in criteria {
        let ord = compare_meta_by_key(a, b, criterion.key);
        if ord != Ordering::Equal {
            return match criterion.order {
                SortOrder::Ascending => ord,
                SortOrder::Descending => ord.reverse(),
            };
        }
    }
    a.index.cmp(&b.index)
}

/// Creates a dummy media item (`CreateDummyMedia`).
pub fn create_dummy_media(num: usize) -> InputItemHandle {
    Rc::new(RefCell::new(InputItem::new(
        format!("vlc://item-{num}"),
        format!("item-{num}"),
    )))
}

/// Creates `count` dummy media items (`CreateDummyMediaArray`).
pub fn create_dummy_media_array(count: usize) -> Vec<InputItemHandle> {
    (0..count).map(create_dummy_media).collect()
}

fn expect_at(playlist: &Playlist, index: usize, media: &[InputItemHandle], id: usize) {
    assert!(
        Rc::ptr_eq(&playlist.get(index).media, &media[id]),
        "expected media[{id}] at index {index}"
    );
}

fn register_recorder(
    playlist: &mut Playlist,
    mask: CallbackMask,
    notify_current_state: bool,
) -> (Rc<RefCell<CallbackCtx>>, ListenerId) {
    let ctx = Rc::new(RefCell::new(CallbackCtx::new()));
    let recorder = Rc::new(RefCell::new(CallbackRecorder::new(Rc::clone(&ctx), mask)));
    let listener = playlist.add_listener(recorder, notify_current_state);
    (ctx, listener)
}

/// Port of `test_append` (`src/playlist/test.c`).
pub fn test_append() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);

    for item in &media[..5] {
        assert_eq!(playlist.append_one(Rc::clone(item)), Ok(()));
    }
    assert_eq!(playlist.append(&media[5..]), Ok(()));

    assert_eq!(playlist.count(), 10);
    for i in 0..10 {
        expect_at(&playlist, i, &media, i);
    }
}

/// Port of `test_insert` (`src/playlist/test.c`).
pub fn test_insert() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(15);

    assert_eq!(playlist.append(&media[..5]), Ok(()));
    for i in 0..5 {
        assert_eq!(playlist.insert_one(2, Rc::clone(&media[i + 5])), Ok(()));
    }
    assert_eq!(playlist.insert(6, &media[10..15]), Ok(()));

    assert_eq!(playlist.count(), 15);
    expect_at(&playlist, 0, &media, 0);
    expect_at(&playlist, 1, &media, 1);
    expect_at(&playlist, 2, &media, 9);
    expect_at(&playlist, 3, &media, 8);
    expect_at(&playlist, 4, &media, 7);
    expect_at(&playlist, 5, &media, 6);
    expect_at(&playlist, 6, &media, 10);
    expect_at(&playlist, 7, &media, 11);
    expect_at(&playlist, 8, &media, 12);
    expect_at(&playlist, 9, &media, 13);
    expect_at(&playlist, 10, &media, 14);
    expect_at(&playlist, 11, &media, 5);
    expect_at(&playlist, 12, &media, 2);
    expect_at(&playlist, 13, &media, 3);
    expect_at(&playlist, 14, &media, 4);
}

/// Port of `test_move` (`src/playlist/test.c`).
pub fn test_move() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);
    assert_eq!(playlist.append(&media), Ok(()));

    playlist.move_items(3, 4, 5);
    expect_at(&playlist, 0, &media, 0);
    expect_at(&playlist, 1, &media, 1);
    expect_at(&playlist, 2, &media, 2);
    expect_at(&playlist, 3, &media, 7);
    expect_at(&playlist, 4, &media, 8);
    expect_at(&playlist, 5, &media, 3);
    expect_at(&playlist, 6, &media, 4);
    expect_at(&playlist, 7, &media, 5);
    expect_at(&playlist, 8, &media, 6);
    expect_at(&playlist, 9, &media, 9);

    playlist.move_items(5, 4, 3);
    for i in 0..10 {
        expect_at(&playlist, i, &media, i);
    }
}

/// Port of `test_remove` (`src/playlist/test.c`).
pub fn test_remove() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);
    assert_eq!(playlist.append(&media), Ok(()));

    for _ in 0..3 {
        playlist.remove_one(2);
    }
    playlist.remove(3, 2);

    assert_eq!(playlist.count(), 5);
    expect_at(&playlist, 0, &media, 0);
    expect_at(&playlist, 1, &media, 1);
    expect_at(&playlist, 2, &media, 5);
    expect_at(&playlist, 3, &media, 8);
    expect_at(&playlist, 4, &media, 9);
}

/// Port of `test_clear` (`src/playlist/test.c`).
pub fn test_clear() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);
    assert_eq!(playlist.append(&media), Ok(()));
    assert_eq!(playlist.count(), 10);

    playlist.clear();
    assert_eq!(playlist.count(), 0);
}

/// Port of `test_expand_item` (`src/playlist/test.c`).
pub fn test_expand_item() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(16);
    assert_eq!(playlist.append(&media[..10]), Ok(()));

    let item_to_expand = Rc::clone(&playlist.items[8].media);
    let mut root = InputItemNode::new(item_to_expand);
    for i in 0..4 {
        root.append_item(Rc::clone(&media[i + 10]));
    }
    for i in 0..2 {
        root.children[2].append_item(Rc::clone(&media[i + 14]));
    }

    playlist.current = 8;
    playlist.has_prev = true;
    playlist.has_next = true;

    assert_eq!(playlist.expand_item(8, &root), Ok(()));
    assert_eq!(playlist.count(), 15);
    expect_at(&playlist, 7, &media, 7);
    expect_at(&playlist, 8, &media, 10);
    expect_at(&playlist, 9, &media, 11);
    expect_at(&playlist, 10, &media, 12);
    expect_at(&playlist, 11, &media, 14);
    expect_at(&playlist, 12, &media, 15);
    expect_at(&playlist, 13, &media, 13);
    expect_at(&playlist, 14, &media, 9);
    assert_eq!(playlist.current, 8);
}

/// Port of `test_items_added_callbacks` (`src/playlist/test.c`).
pub fn test_items_added_callbacks() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);

    let mask = CallbackMask {
        items_added: true,
        current_index_changed: true,
        has_prev_changed: true,
        has_next_changed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    assert_eq!(playlist.append_one(Rc::clone(&media[0])), Ok(()));
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_added.len(), 1);
        assert_eq!(c.vec_items_added[0].index, 0);
        assert_eq!(c.vec_items_added[0].count, 1);
        assert_eq!(c.vec_items_added[0].state.playlist_size, 1);
        assert_eq!(c.vec_items_added[0].state.current, -1);
        assert!(!c.vec_items_added[0].state.has_prev);
        assert!(c.vec_items_added[0].state.has_next);
        assert_eq!(c.vec_current_index_changed.len(), 0);
        assert_eq!(c.vec_has_prev_changed.len(), 0);
        assert_eq!(c.vec_has_next_changed.len(), 1);
        assert!(c.vec_has_next_changed[0].has_next);
    }

    ctx.borrow_mut().reset();
    playlist.current = 0;
    playlist.has_prev = false;
    playlist.has_next = false;

    assert_eq!(playlist.insert(0, &media[1..5]), Ok(()));
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_added.len(), 1);
        assert_eq!(c.vec_items_added[0].index, 0);
        assert_eq!(c.vec_items_added[0].count, 4);
        assert_eq!(c.vec_items_added[0].state.playlist_size, 5);
        assert_eq!(c.vec_items_added[0].state.current, 4);
        assert!(c.vec_items_added[0].state.has_prev);
        assert!(!c.vec_items_added[0].state.has_next);
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, 4);
        assert_eq!(c.vec_has_prev_changed.len(), 1);
        assert!(c.vec_has_prev_changed[0].has_prev);
        assert_eq!(c.vec_has_next_changed.len(), 0);
    }

    ctx.borrow_mut().reset();
    assert_eq!(playlist.append(&media[5..10]), Ok(()));
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_added.len(), 1);
        assert_eq!(c.vec_items_added[0].index, 5);
        assert_eq!(c.vec_items_added[0].count, 5);
        assert_eq!(c.vec_items_added[0].state.playlist_size, 10);
        assert_eq!(c.vec_items_added[0].state.current, 4);
        assert!(c.vec_items_added[0].state.has_prev);
        assert!(c.vec_items_added[0].state.has_next);
        assert_eq!(c.vec_current_index_changed.len(), 0);
        assert_eq!(c.vec_has_prev_changed.len(), 0);
        assert_eq!(c.vec_has_next_changed.len(), 1);
        assert!(c.vec_has_next_changed[0].has_next);
    }

    playlist.remove_listener(listener);
}

/// Port of `test_items_moved_callbacks` (`src/playlist/test.c`).
pub fn test_items_moved_callbacks() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);
    assert_eq!(playlist.append(&media), Ok(()));

    let mask = CallbackMask {
        items_moved: true,
        current_index_changed: true,
        has_prev_changed: true,
        has_next_changed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    playlist.move_items(2, 3, 5);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_moved.len(), 1);
        assert_eq!(c.vec_items_moved[0].index, 2);
        assert_eq!(c.vec_items_moved[0].count, 3);
        assert_eq!(c.vec_items_moved[0].target, 5);
        assert_eq!(c.vec_items_moved[0].state.playlist_size, 10);
        assert_eq!(c.vec_items_moved[0].state.current, -1);
        assert!(!c.vec_items_moved[0].state.has_prev);
        assert!(c.vec_items_moved[0].state.has_next);
        assert_eq!(c.vec_current_index_changed.len(), 0);
        assert_eq!(c.vec_has_prev_changed.len(), 0);
        assert_eq!(c.vec_has_next_changed.len(), 0);
    }

    playlist.current = 3;
    playlist.has_prev = true;
    playlist.has_next = true;
    ctx.borrow_mut().reset();

    playlist.move_items(1, 3, 5);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_moved.len(), 1);
        assert_eq!(c.vec_items_moved[0].index, 1);
        assert_eq!(c.vec_items_moved[0].count, 3);
        assert_eq!(c.vec_items_moved[0].target, 5);
        assert_eq!(c.vec_items_moved[0].state.playlist_size, 10);
        assert_eq!(c.vec_items_moved[0].state.current, 7);
        assert!(c.vec_items_moved[0].state.has_prev);
        assert!(c.vec_items_moved[0].state.has_next);
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, 7);
        assert_eq!(c.vec_has_prev_changed.len(), 0);
        assert_eq!(c.vec_has_next_changed.len(), 0);
    }

    ctx.borrow_mut().reset();
    playlist.move_items(0, 7, 1);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_moved.len(), 1);
        assert_eq!(c.vec_items_moved[0].index, 0);
        assert_eq!(c.vec_items_moved[0].count, 7);
        assert_eq!(c.vec_items_moved[0].target, 1);
        assert_eq!(c.vec_items_moved[0].state.playlist_size, 10);
        assert_eq!(c.vec_items_moved[0].state.current, 0);
        assert!(!c.vec_items_moved[0].state.has_prev);
        assert!(c.vec_items_moved[0].state.has_next);
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, 0);
        assert_eq!(c.vec_has_prev_changed.len(), 1);
        assert!(!c.vec_has_prev_changed[0].has_prev);
        assert_eq!(c.vec_has_next_changed.len(), 0);
    }

    ctx.borrow_mut().reset();
    playlist.current = 5;
    playlist.has_prev = true;
    playlist.has_next = true;
    playlist.move_items(6, 2, 3);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_moved.len(), 1);
        assert_eq!(c.vec_items_moved[0].index, 6);
        assert_eq!(c.vec_items_moved[0].count, 2);
        assert_eq!(c.vec_items_moved[0].target, 3);
        assert_eq!(c.vec_items_moved[0].state.playlist_size, 10);
        assert_eq!(c.vec_items_moved[0].state.current, 7);
        assert!(c.vec_items_moved[0].state.has_prev);
        assert!(c.vec_items_moved[0].state.has_next);
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, 7);
        assert_eq!(c.vec_has_prev_changed.len(), 0);
        assert_eq!(c.vec_has_next_changed.len(), 0);
    }

    playlist.remove_listener(listener);
}

/// Port of `test_items_removed_callbacks` (`src/playlist/test.c`).
pub fn test_items_removed_callbacks() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);
    assert_eq!(playlist.append(&media), Ok(()));

    let mask = CallbackMask {
        items_removed: true,
        current_index_changed: true,
        has_prev_changed: true,
        has_next_changed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    playlist.remove_one(4);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_removed.len(), 1);
        assert_eq!(c.vec_items_removed[0].index, 4);
        assert_eq!(c.vec_items_removed[0].count, 1);
        assert_eq!(c.vec_items_removed[0].state.playlist_size, 9);
        assert_eq!(c.vec_items_removed[0].state.current, -1);
        assert!(!c.vec_items_removed[0].state.has_prev);
        assert!(c.vec_items_removed[0].state.has_next);
        assert_eq!(c.vec_current_index_changed.len(), 0);
        assert_eq!(c.vec_has_prev_changed.len(), 0);
        assert_eq!(c.vec_has_next_changed.len(), 0);
    }

    playlist.current = 7;
    playlist.has_prev = true;
    playlist.has_next = true;
    ctx.borrow_mut().reset();

    playlist.remove(2, 4);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_removed.len(), 1);
        assert_eq!(c.vec_items_removed[0].index, 2);
        assert_eq!(c.vec_items_removed[0].count, 4);
        assert_eq!(c.vec_items_removed[0].state.playlist_size, 5);
        assert_eq!(c.vec_items_removed[0].state.current, 3);
        assert!(c.vec_items_removed[0].state.has_prev);
        assert!(c.vec_items_removed[0].state.has_next);
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, 3);
        assert_eq!(c.vec_has_prev_changed.len(), 0);
        assert_eq!(c.vec_has_next_changed.len(), 0);
    }

    ctx.borrow_mut().reset();
    playlist.remove(0, 5);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_removed.len(), 1);
        assert_eq!(c.vec_items_removed[0].index, 0);
        assert_eq!(c.vec_items_removed[0].count, 5);
        assert_eq!(c.vec_items_removed[0].state.playlist_size, 0);
        assert_eq!(c.vec_items_removed[0].state.current, -1);
        assert!(!c.vec_items_removed[0].state.has_prev);
        assert!(!c.vec_items_removed[0].state.has_next);
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, -1);
        assert_eq!(c.vec_has_prev_changed.len(), 1);
        assert!(!c.vec_has_prev_changed[0].has_prev);
        assert_eq!(c.vec_has_next_changed.len(), 1);
        assert!(!c.vec_has_next_changed[0].has_next);
    }

    playlist.remove_listener(listener);
}

/// Port of `test_items_reset_callbacks` (`src/playlist/test.c`).
pub fn test_items_reset_callbacks() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);
    assert_eq!(playlist.append(&media), Ok(()));

    let mask = CallbackMask {
        items_reset: true,
        current_index_changed: true,
        has_prev_changed: true,
        has_next_changed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);
    ctx.borrow_mut().reset();

    playlist.current = 9;
    playlist.has_prev = true;
    playlist.has_next = false;
    playlist.clear();

    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_reset.len(), 1);
        assert_eq!(c.vec_items_reset[0].count, 0);
        assert_eq!(c.vec_items_reset[0].state.playlist_size, 0);
        assert_eq!(c.vec_items_reset[0].state.current, -1);
        assert!(!c.vec_items_reset[0].state.has_prev);
        assert!(!c.vec_items_reset[0].state.has_next);
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, -1);
        assert_eq!(c.vec_has_prev_changed.len(), 1);
        assert!(!c.vec_has_prev_changed[0].has_prev);
        assert_eq!(c.vec_has_next_changed.len(), 0);
    }

    playlist.remove_listener(listener);
}

/// Port of `test_playback_repeat_changed_callbacks` (`src/playlist/test.c`).
pub fn test_playback_repeat_changed_callbacks() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    playlist.repeat = PlaybackRepeat::None;

    let mask = CallbackMask {
        playback_repeat_changed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    playlist.set_playback_repeat(PlaybackRepeat::All);
    assert_eq!(playlist.playback_repeat(), PlaybackRepeat::All);

    let c = ctx.borrow();
    assert_eq!(c.vec_playback_repeat_changed.len(), 1);
    assert_eq!(
        c.vec_playback_repeat_changed[0].repeat,
        PlaybackRepeat::All
    );
    drop(c);

    playlist.remove_listener(listener);
}

/// Port of `test_playback_order_changed_callbacks` (`src/playlist/test.c`).
pub fn test_playback_order_changed_callbacks() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    playlist.order = PlaybackOrder::Normal;

    let mask = CallbackMask {
        playback_order_changed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    playlist.set_playback_order(PlaybackOrder::Random);
    assert_eq!(playlist.playback_order(), PlaybackOrder::Random);

    let c = ctx.borrow();
    assert_eq!(c.vec_playback_order_changed.len(), 1);
    assert_eq!(
        c.vec_playback_order_changed[0].order,
        PlaybackOrder::Random
    );
    drop(c);

    playlist.remove_listener(listener);
}

/// Port of `test_callbacks_on_add_listener` (`src/playlist/test.c`).
pub fn test_callbacks_on_add_listener() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);
    assert_eq!(playlist.append(&media), Ok(()));

    playlist.set_playback_repeat(PlaybackRepeat::All);
    playlist.set_playback_order(PlaybackOrder::Normal);
    assert_eq!(playlist.go_to(5), Ok(()));

    let mask = CallbackMask {
        items_reset: true,
        playback_repeat_changed: true,
        playback_order_changed: true,
        current_index_changed: true,
        has_prev_changed: true,
        has_next_changed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, true);

    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_reset.len(), 1);
        assert_eq!(c.vec_items_reset[0].count, 10);
        assert_eq!(c.vec_playback_repeat_changed.len(), 1);
        assert_eq!(
            c.vec_playback_repeat_changed[0].repeat,
            PlaybackRepeat::All
        );
        assert_eq!(c.vec_playback_order_changed.len(), 1);
        assert_eq!(
            c.vec_playback_order_changed[0].order,
            PlaybackOrder::Normal
        );
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, 5);
        assert_eq!(c.vec_has_prev_changed.len(), 1);
        assert!(c.vec_has_prev_changed[0].has_prev);
        assert_eq!(c.vec_has_next_changed.len(), 1);
        assert!(c.vec_has_next_changed[0].has_next);
    }

    playlist.remove_listener(listener);
}

/// Port of `test_index_of` (`src/playlist/test.c`).
pub fn test_index_of() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);
    assert_eq!(playlist.append(&media[..9]), Ok(()));

    assert_eq!(playlist.index_of_media(&media[4]), 4);
    assert_eq!(playlist.index_of_media(&media[9]), -1);

    let item = Rc::clone(playlist.get(4));
    assert_eq!(playlist.index_of(&item), 4);
    playlist.remove_one(4);
    assert_eq!(playlist.index_of(&item), -1);
}

/// Port of `test_prev` (`src/playlist/test.c`).
pub fn test_prev() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(4);
    assert_eq!(playlist.append(&media[..3]), Ok(()));

    let mask = CallbackMask {
        current_index_changed: true,
        has_prev_changed: true,
        has_next_changed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    playlist.current = 2;
    playlist.has_prev = true;
    playlist.has_next = false;

    assert!(playlist.has_prev());
    assert_eq!(playlist.prev(), Ok(()));
    assert_eq!(playlist.current, 1);
    assert!(playlist.has_prev);
    assert!(playlist.has_next);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, 1);
        assert_eq!(c.vec_has_prev_changed.len(), 0);
        assert_eq!(c.vec_has_next_changed.len(), 1);
        assert!(c.vec_has_next_changed[0].has_next);
    }

    ctx.borrow_mut().reset();
    assert!(playlist.has_prev());
    assert_eq!(playlist.prev(), Ok(()));
    assert_eq!(playlist.current, 0);
    assert!(!playlist.has_prev);
    assert!(playlist.has_next);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, 0);
        assert_eq!(c.vec_has_prev_changed.len(), 1);
        assert!(!c.vec_has_prev_changed[0].has_prev);
        assert_eq!(c.vec_has_next_changed.len(), 0);
    }

    assert!(!playlist.has_prev());
    assert!(matches!(playlist.prev(), Err(VlcError::Generic(_))));

    playlist.remove_listener(listener);
}

/// Port of `test_next` (`src/playlist/test.c`).
pub fn test_next() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(3);
    assert_eq!(playlist.append(&media), Ok(()));

    let mask = CallbackMask {
        current_index_changed: true,
        has_prev_changed: true,
        has_next_changed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    playlist.current = 0;
    playlist.has_prev = false;
    playlist.has_next = true;

    assert!(playlist.has_next());
    assert_eq!(playlist.next(), Ok(()));
    assert_eq!(playlist.current, 1);
    assert!(playlist.has_prev);
    assert!(playlist.has_next);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, 1);
        assert_eq!(c.vec_has_prev_changed.len(), 1);
        assert!(c.vec_has_prev_changed[0].has_prev);
        assert_eq!(c.vec_has_next_changed.len(), 0);
    }

    ctx.borrow_mut().reset();
    assert!(playlist.has_next());
    assert_eq!(playlist.next(), Ok(()));
    assert_eq!(playlist.current, 2);
    assert!(playlist.has_prev);
    assert!(!playlist.has_next);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, 2);
        assert_eq!(c.vec_has_prev_changed.len(), 0);
        assert_eq!(c.vec_has_next_changed.len(), 1);
        assert!(!c.vec_has_next_changed[0].has_next);
    }

    assert!(!playlist.has_next());
    assert!(matches!(playlist.next(), Err(VlcError::Generic(_))));

    playlist.remove_listener(listener);
}

/// Port of `test_goto` (`src/playlist/test.c`).
pub fn test_goto() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);
    assert_eq!(playlist.append(&media), Ok(()));

    let mask = CallbackMask {
        current_index_changed: true,
        has_prev_changed: true,
        has_next_changed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    assert_eq!(playlist.go_to(4), Ok(()));
    assert_eq!(playlist.current, 4);
    assert!(playlist.has_prev);
    assert!(playlist.has_next);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, 4);
        assert_eq!(c.vec_has_prev_changed.len(), 1);
        assert!(c.vec_has_prev_changed[0].has_prev);
        assert_eq!(c.vec_has_next_changed.len(), 0);
    }

    ctx.borrow_mut().reset();
    assert_eq!(playlist.go_to(4), Ok(()));
    assert_eq!(playlist.current, 4);
    assert!(playlist.has_prev);
    assert!(playlist.has_next);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_current_index_changed.len(), 0);
        assert_eq!(c.vec_has_prev_changed.len(), 0);
        assert_eq!(c.vec_has_next_changed.len(), 0);
    }

    ctx.borrow_mut().reset();
    assert_eq!(playlist.go_to(0), Ok(()));
    assert_eq!(playlist.current, 0);
    assert!(!playlist.has_prev);
    assert!(playlist.has_next);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, 0);
        assert_eq!(c.vec_has_prev_changed.len(), 1);
        assert!(!c.vec_has_prev_changed[0].has_prev);
        assert_eq!(c.vec_has_next_changed.len(), 0);
    }

    ctx.borrow_mut().reset();
    assert_eq!(playlist.go_to(9), Ok(()));
    assert_eq!(playlist.current, 9);
    assert!(playlist.has_prev);
    assert!(!playlist.has_next);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, 9);
        assert_eq!(c.vec_has_prev_changed.len(), 1);
        assert!(c.vec_has_prev_changed[0].has_prev);
        assert_eq!(c.vec_has_next_changed.len(), 1);
        assert!(!c.vec_has_next_changed[0].has_next);
    }

    ctx.borrow_mut().reset();
    assert_eq!(playlist.go_to(-1), Ok(()));
    assert_eq!(playlist.current, -1);
    assert!(!playlist.has_prev);
    assert!(playlist.has_next);
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, -1);
        assert_eq!(c.vec_has_prev_changed.len(), 1);
        assert!(!c.vec_has_prev_changed[0].has_prev);
        assert_eq!(c.vec_has_next_changed.len(), 1);
        assert!(c.vec_has_next_changed[0].has_next);
    }

    playlist.remove_listener(listener);
}

/// Port of `test_request_insert` (`src/playlist/test.c`).
pub fn test_request_insert() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(5);
    assert_eq!(playlist.append(&media[..3]), Ok(()));

    let mask = CallbackMask {
        items_added: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    assert_eq!(playlist.request_insert(10, &media[3..5]), Ok(()));
    assert_eq!(playlist.count(), 5);
    for i in 0..5 {
        expect_at(&playlist, i, &media, i);
    }
    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_added.len(), 1);
        assert_eq!(c.vec_items_added[0].index, 3);
        assert_eq!(c.vec_items_added[0].count, 2);
        assert_eq!(c.vec_items_added[0].state.playlist_size, 5);
    }

    playlist.remove_listener(listener);
}

/// Port of `test_request_remove_with_matching_hint` (`src/playlist/test.c`).
pub fn test_request_remove_with_matching_hint() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);
    assert_eq!(playlist.append(&media), Ok(()));

    let mask = CallbackMask {
        items_removed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    let items_to_remove = vec![
        Rc::clone(playlist.get(3)),
        Rc::clone(playlist.get(4)),
        Rc::clone(playlist.get(5)),
        Rc::clone(playlist.get(6)),
    ];
    assert_eq!(playlist.request_remove(&items_to_remove, 3), Ok(()));
    assert_eq!(playlist.count(), 6);
    expect_at(&playlist, 0, &media, 0);
    expect_at(&playlist, 1, &media, 1);
    expect_at(&playlist, 2, &media, 2);
    expect_at(&playlist, 3, &media, 7);
    expect_at(&playlist, 4, &media, 8);
    expect_at(&playlist, 5, &media, 9);

    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_removed.len(), 1);
        assert_eq!(c.vec_items_removed[0].index, 3);
        assert_eq!(c.vec_items_removed[0].count, 4);
        assert_eq!(c.vec_items_removed[0].state.playlist_size, 6);
    }

    playlist.remove_listener(listener);
}

/// Port of `test_request_remove_without_hint` (`src/playlist/test.c`).
pub fn test_request_remove_without_hint() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);
    assert_eq!(playlist.append(&media), Ok(()));

    let mask = CallbackMask {
        items_removed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    let items_to_remove = vec![
        Rc::clone(playlist.get(3)),
        Rc::clone(playlist.get(4)),
        Rc::clone(playlist.get(5)),
        Rc::clone(playlist.get(6)),
    ];
    assert_eq!(playlist.request_remove(&items_to_remove, -1), Ok(()));
    assert_eq!(playlist.count(), 6);
    expect_at(&playlist, 0, &media, 0);
    expect_at(&playlist, 1, &media, 1);
    expect_at(&playlist, 2, &media, 2);
    expect_at(&playlist, 3, &media, 7);
    expect_at(&playlist, 4, &media, 8);
    expect_at(&playlist, 5, &media, 9);

    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_removed.len(), 1);
        assert_eq!(c.vec_items_removed[0].index, 3);
        assert_eq!(c.vec_items_removed[0].count, 4);
        assert_eq!(c.vec_items_removed[0].state.playlist_size, 6);
    }

    playlist.remove_listener(listener);
}

/// Port of `test_request_remove_adapt` (`src/playlist/test.c`).
pub fn test_request_remove_adapt() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(11);
    assert_eq!(playlist.append(&media[..10]), Ok(()));

    let mask = CallbackMask {
        items_removed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    let dummy = PlaylistItem::new(Rc::clone(&media[10]), 0);
    let items_to_remove = vec![
        Rc::clone(playlist.get(3)),
        Rc::clone(playlist.get(2)),
        Rc::clone(playlist.get(6)),
        Rc::clone(playlist.get(9)),
        Rc::clone(playlist.get(1)),
        dummy,
        Rc::clone(playlist.get(8)),
    ];

    assert_eq!(playlist.request_remove(&items_to_remove, 3), Ok(()));
    assert_eq!(playlist.count(), 4);
    expect_at(&playlist, 0, &media, 0);
    expect_at(&playlist, 1, &media, 4);
    expect_at(&playlist, 2, &media, 5);
    expect_at(&playlist, 3, &media, 7);

    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_removed.len(), 3);
        assert_eq!(c.vec_items_removed[0].index, 8);
        assert_eq!(c.vec_items_removed[0].count, 2);
        assert_eq!(c.vec_items_removed[0].state.playlist_size, 8);

        assert_eq!(c.vec_items_removed[1].index, 6);
        assert_eq!(c.vec_items_removed[1].count, 1);
        assert_eq!(c.vec_items_removed[1].state.playlist_size, 7);

        assert_eq!(c.vec_items_removed[2].index, 1);
        assert_eq!(c.vec_items_removed[2].count, 3);
        assert_eq!(c.vec_items_removed[2].state.playlist_size, 4);
    }

    playlist.remove_listener(listener);
}

/// Port of `test_request_move_with_matching_hint` (`src/playlist/test.c`).
pub fn test_request_move_with_matching_hint() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);
    assert_eq!(playlist.append(&media), Ok(()));

    let mask = CallbackMask {
        items_moved: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    let items_to_move = vec![
        Rc::clone(playlist.get(5)),
        Rc::clone(playlist.get(6)),
        Rc::clone(playlist.get(7)),
        Rc::clone(playlist.get(8)),
    ];
    assert_eq!(playlist.request_move(&items_to_move, 2, 5), Ok(()));

    assert_eq!(playlist.count(), 10);
    expect_at(&playlist, 0, &media, 0);
    expect_at(&playlist, 1, &media, 1);
    expect_at(&playlist, 2, &media, 5);
    expect_at(&playlist, 3, &media, 6);
    expect_at(&playlist, 4, &media, 7);
    expect_at(&playlist, 5, &media, 8);
    expect_at(&playlist, 6, &media, 2);
    expect_at(&playlist, 7, &media, 3);
    expect_at(&playlist, 8, &media, 4);
    expect_at(&playlist, 9, &media, 9);

    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_moved.len(), 1);
        assert_eq!(c.vec_items_moved[0].index, 5);
        assert_eq!(c.vec_items_moved[0].count, 4);
        assert_eq!(c.vec_items_moved[0].state.playlist_size, 10);
    }

    playlist.remove_listener(listener);
}

/// Port of `test_request_move_without_hint` (`src/playlist/test.c`).
pub fn test_request_move_without_hint() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);
    assert_eq!(playlist.append(&media), Ok(()));

    let mask = CallbackMask {
        items_moved: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    let items_to_move = vec![
        Rc::clone(playlist.get(5)),
        Rc::clone(playlist.get(6)),
        Rc::clone(playlist.get(7)),
        Rc::clone(playlist.get(8)),
    ];
    assert_eq!(playlist.request_move(&items_to_move, 2, -1), Ok(()));
    assert_eq!(playlist.count(), 10);
    expect_at(&playlist, 0, &media, 0);
    expect_at(&playlist, 1, &media, 1);
    expect_at(&playlist, 2, &media, 5);
    expect_at(&playlist, 3, &media, 6);
    expect_at(&playlist, 4, &media, 7);
    expect_at(&playlist, 5, &media, 8);
    expect_at(&playlist, 6, &media, 2);
    expect_at(&playlist, 7, &media, 3);
    expect_at(&playlist, 8, &media, 4);
    expect_at(&playlist, 9, &media, 9);

    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_moved.len(), 1);
        assert_eq!(c.vec_items_moved[0].index, 5);
        assert_eq!(c.vec_items_moved[0].count, 4);
        assert_eq!(c.vec_items_moved[0].state.playlist_size, 10);
    }

    let item = Rc::clone(playlist.get(3));
    assert_eq!(playlist.request_move(&[item], 42, -1), Ok(()));
    expect_at(&playlist, 0, &media, 0);
    expect_at(&playlist, 1, &media, 1);
    expect_at(&playlist, 2, &media, 5);
    expect_at(&playlist, 3, &media, 7);
    expect_at(&playlist, 4, &media, 8);
    expect_at(&playlist, 5, &media, 2);
    expect_at(&playlist, 6, &media, 3);
    expect_at(&playlist, 7, &media, 4);
    expect_at(&playlist, 8, &media, 9);
    expect_at(&playlist, 9, &media, 6);

    playlist.remove_listener(listener);
}

/// Port of `test_request_move_adapt` (`src/playlist/test.c`).
pub fn test_request_move_adapt() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(16);
    assert_eq!(playlist.append(&media[..15]), Ok(()));

    let mask = CallbackMask {
        items_moved: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    let dummy = PlaylistItem::new(Rc::clone(&media[15]), 0);
    let items_to_move = vec![
        Rc::clone(playlist.get(7)),
        Rc::clone(playlist.get(8)),
        Rc::clone(playlist.get(5)),
        Rc::clone(playlist.get(12)),
        dummy,
        Rc::clone(playlist.get(3)),
        Rc::clone(playlist.get(13)),
        Rc::clone(playlist.get(14)),
        Rc::clone(playlist.get(1)),
    ];

    assert_eq!(playlist.request_move(&items_to_move, 3, 2), Ok(()));
    assert_eq!(playlist.count(), 15);
    expect_at(&playlist, 0, &media, 0);
    expect_at(&playlist, 1, &media, 2);
    expect_at(&playlist, 2, &media, 4);
    expect_at(&playlist, 3, &media, 7);
    expect_at(&playlist, 4, &media, 8);
    expect_at(&playlist, 5, &media, 5);
    expect_at(&playlist, 6, &media, 12);
    expect_at(&playlist, 7, &media, 3);
    expect_at(&playlist, 8, &media, 13);
    expect_at(&playlist, 9, &media, 14);
    expect_at(&playlist, 10, &media, 1);
    expect_at(&playlist, 11, &media, 6);
    expect_at(&playlist, 12, &media, 9);
    expect_at(&playlist, 13, &media, 10);
    expect_at(&playlist, 14, &media, 11);

    let c = ctx.borrow();
    assert_eq!(c.vec_items_moved.len(), 6);
    let mut vec: Vec<i32> = (0..15).map(|i| i * 10).collect();
    for report in &c.vec_items_moved {
        move_slice(&mut vec, report.index, report.count, report.target);
    }
    assert_eq!(
        vec,
        vec![0, 20, 40, 70, 80, 50, 120, 30, 130, 140, 10, 60, 90, 100, 110]
    );
    drop(c);

    playlist.remove_listener(listener);
}

/// Port of `test_request_move_to_end_adapt` (`src/playlist/test.c`).
pub fn test_request_move_to_end_adapt() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(16);
    assert_eq!(playlist.append(&media[..15]), Ok(()));

    let mask = CallbackMask {
        items_moved: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    let dummy = PlaylistItem::new(Rc::clone(&media[15]), 0);
    let items_to_move = vec![
        Rc::clone(playlist.get(7)),
        Rc::clone(playlist.get(8)),
        Rc::clone(playlist.get(5)),
        Rc::clone(playlist.get(12)),
        dummy,
        Rc::clone(playlist.get(3)),
        Rc::clone(playlist.get(13)),
        Rc::clone(playlist.get(14)),
        Rc::clone(playlist.get(1)),
    ];

    assert_eq!(playlist.request_move(&items_to_move, 20, 2), Ok(()));
    assert_eq!(playlist.count(), 15);
    expect_at(&playlist, 0, &media, 0);
    expect_at(&playlist, 1, &media, 2);
    expect_at(&playlist, 2, &media, 4);
    expect_at(&playlist, 3, &media, 6);
    expect_at(&playlist, 4, &media, 9);
    expect_at(&playlist, 5, &media, 10);
    expect_at(&playlist, 6, &media, 11);
    expect_at(&playlist, 7, &media, 7);
    expect_at(&playlist, 8, &media, 8);
    expect_at(&playlist, 9, &media, 5);
    expect_at(&playlist, 10, &media, 12);
    expect_at(&playlist, 11, &media, 3);
    expect_at(&playlist, 12, &media, 13);
    expect_at(&playlist, 13, &media, 14);
    expect_at(&playlist, 14, &media, 1);

    let c = ctx.borrow();
    assert_eq!(c.vec_items_moved.len(), 6);
    let mut vec: Vec<i32> = (0..15).map(|i| i * 10).collect();
    for report in &c.vec_items_moved {
        move_slice(&mut vec, report.index, report.count, report.target);
    }
    assert_eq!(
        vec,
        vec![0, 20, 40, 60, 90, 100, 110, 70, 80, 50, 120, 30, 130, 140, 10]
    );
    drop(c);

    playlist.remove_listener(listener);
}

fn run_request_goto_with_hint(index_hint: isize) {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);
    assert_eq!(playlist.append(&media), Ok(()));

    let mask = CallbackMask {
        current_index_changed: true,
        has_prev_changed: true,
        has_next_changed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    let item = Rc::clone(playlist.get(4));
    assert_eq!(playlist.request_go_to(Some(&item), index_hint), Ok(()));
    assert_eq!(playlist.current, 4);
    assert!(playlist.has_prev);
    assert!(playlist.has_next);

    {
        let c = ctx.borrow();
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, 4);
        assert_eq!(c.vec_has_prev_changed.len(), 1);
        assert!(c.vec_has_prev_changed[0].has_prev);
        assert_eq!(c.vec_has_next_changed.len(), 0);
    }

    playlist.remove_listener(listener);
}

/// Port of `test_request_goto_with_matching_hint` (`src/playlist/test.c`).
pub fn test_request_goto_with_matching_hint() {
    run_request_goto_with_hint(4);
}

/// Port of `test_request_goto_without_hint` (`src/playlist/test.c`).
pub fn test_request_goto_without_hint() {
    run_request_goto_with_hint(-1);
}

/// Port of `test_request_goto_adapt` (`src/playlist/test.c`).
pub fn test_request_goto_adapt() {
    run_request_goto_with_hint(7);
}

/// Port of `test_random` (`src/playlist/test.c`).
pub fn test_random() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(6);
    assert_eq!(playlist.append(&media[..5]), Ok(()));

    let mask = CallbackMask {
        current_index_changed: true,
        has_prev_changed: true,
        has_next_changed: true,
        ..CallbackMask::default()
    };
    let (_ctx, listener) = register_recorder(&mut playlist, mask, false);

    assert!(!playlist.has_prev());
    assert!(playlist.has_next());

    for _ in 0..3 {
        assert!(playlist.has_next());
        assert_eq!(playlist.next(), Ok(()));
    }

    assert!(playlist.has_prev());
    playlist.set_playback_order(PlaybackOrder::Random);
    assert!(!playlist.has_prev());

    let mut selected = [false; 5];
    for _ in 0..5 {
        assert!(playlist.has_next());
        assert_eq!(playlist.next(), Ok(()));
        let index = playlist.current_index();
        assert_ne!(index, -1);
        let idx = index as usize;
        assert!(!selected[idx]);
        selected[idx] = true;
    }

    assert!(!playlist.has_next());

    assert_eq!(playlist.append_one(Rc::clone(&media[5])), Ok(()));
    assert!(playlist.has_next());
    assert_eq!(playlist.next(), Ok(()));
    assert_eq!(playlist.current_index(), 5);
    assert!(!playlist.has_next());

    playlist.remove_one(5);
    playlist.set_playback_repeat(PlaybackRepeat::All);
    assert!(playlist.has_next());

    selected = [false; 5];
    for _ in 0..5 {
        assert!(playlist.has_next());
        assert_eq!(playlist.next(), Ok(()));
        let index = playlist.current_index();
        assert_ne!(index, -1);
        let idx = index as usize;
        assert!(!selected[idx]);
        selected[idx] = true;
    }

    assert!(playlist.has_next());

    for _ in 0..3 {
        assert!(playlist.has_next());
        assert_eq!(playlist.next(), Ok(()));
    }

    selected = [false; 5];
    let mut actual = [0isize; 5];
    let current = playlist.current_index();
    assert_ne!(current, -1);
    actual[4] = current;

    for i in (0..=3).rev() {
        assert!(playlist.has_prev());
        assert_eq!(playlist.prev(), Ok(()));
        let index = playlist.current_index();
        assert_ne!(index, -1);
        actual[i] = index;
        let idx = index as usize;
        assert!(!selected[idx]);
        selected[idx] = true;
    }

    assert!(!playlist.has_prev());

    for item_idx in &actual[1..5] {
        assert!(playlist.has_next());
        assert_eq!(playlist.next(), Ok(()));
        let index = playlist.current_index();
        assert_ne!(index, -1);
        assert_eq!(index, *item_idx);
    }

    assert!(playlist.has_next());
    playlist.remove_listener(listener);
}

/// Port of `test_shuffle` (`src/playlist/test.c`).
pub fn test_shuffle() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = create_dummy_media_array(10);
    assert_eq!(playlist.append(&media), Ok(()));

    let mask = CallbackMask {
        items_reset: true,
        current_index_changed: true,
        has_prev_changed: true,
        has_next_changed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    playlist.current = 4;
    playlist.has_prev = true;
    playlist.has_next = true;

    playlist.shuffle();

    let index = playlist.index_of_media(&media[4]);
    assert_ne!(index, -1);
    assert_eq!(index, playlist.current);

    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_reset.len(), 1);
        assert_eq!(c.vec_items_reset[0].count, 10);
        assert_eq!(c.vec_items_reset[0].state.playlist_size, 10);
        assert_eq!(c.vec_items_reset[0].state.current, index);
        assert_eq!(c.vec_items_reset[0].state.has_prev, index > 0);
        assert_eq!(c.vec_items_reset[0].state.has_next, index < 9);

        if index == 4 {
            assert_eq!(c.vec_current_index_changed.len(), 0);
        } else {
            assert_eq!(c.vec_current_index_changed.len(), 1);
            assert_eq!(c.vec_current_index_changed[0].current, index);
        }

        if index == 0 {
            assert!(!playlist.has_prev);
            assert_eq!(c.vec_has_prev_changed.len(), 1);
            assert!(!c.vec_has_prev_changed[0].has_prev);
        } else {
            assert!(playlist.has_prev);
            assert_eq!(c.vec_has_prev_changed.len(), 0);
        }

        if index == 9 {
            assert!(!playlist.has_next);
            assert_eq!(c.vec_has_next_changed.len(), 1);
            assert!(!c.vec_has_next_changed[0].has_next);
        } else {
            assert!(playlist.has_next);
            assert_eq!(c.vec_has_next_changed.len(), 0);
        }
    }

    playlist.remove_listener(listener);
}

fn create_media_with_duration(num: usize, duration: VlcTick) -> InputItemHandle {
    let media = create_dummy_media(num);
    media.borrow_mut().duration = duration;
    media
}

/// Port of `test_sort` (`src/playlist/test.c`).
pub fn test_sort() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = vec![
        create_media_with_duration(4, 42),
        create_media_with_duration(1, 5),
        create_media_with_duration(6, 100),
        create_media_with_duration(2, 1),
        create_media_with_duration(1, 8),
        create_media_with_duration(4, 23),
        create_media_with_duration(3, 60),
        create_media_with_duration(3, 40),
        create_media_with_duration(0, 42),
        create_media_with_duration(5, 42),
    ];
    assert_eq!(playlist.append(&media), Ok(()));

    let mask = CallbackMask {
        items_reset: true,
        current_index_changed: true,
        has_prev_changed: true,
        has_next_changed: true,
        ..CallbackMask::default()
    };
    let (ctx, listener) = register_recorder(&mut playlist, mask, false);

    playlist.current = 0;
    playlist.has_prev = false;
    playlist.has_next = true;

    let criteria1 = [
        SortCriterion {
            key: SortKey::Title,
            order: SortOrder::Ascending,
        },
        SortCriterion {
            key: SortKey::Duration,
            order: SortOrder::Ascending,
        },
    ];
    assert_eq!(playlist.sort(&criteria1), Ok(()));

    expect_at(&playlist, 0, &media, 8);
    expect_at(&playlist, 1, &media, 1);
    expect_at(&playlist, 2, &media, 4);
    expect_at(&playlist, 3, &media, 3);
    expect_at(&playlist, 4, &media, 7);
    expect_at(&playlist, 5, &media, 6);
    expect_at(&playlist, 6, &media, 5);
    expect_at(&playlist, 7, &media, 0);
    expect_at(&playlist, 8, &media, 9);
    expect_at(&playlist, 9, &media, 2);

    let index = playlist.index_of_media(&media[0]);
    assert_eq!(index, 7);
    assert_eq!(playlist.current, 7);

    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_reset.len(), 1);
        assert_eq!(c.vec_items_reset[0].count, 10);
        assert_eq!(c.vec_items_reset[0].state.playlist_size, 10);
        assert_eq!(c.vec_items_reset[0].state.current, 7);
        assert!(c.vec_items_reset[0].state.has_prev);
        assert!(c.vec_items_reset[0].state.has_next);
        assert_eq!(c.vec_current_index_changed.len(), 1);
        assert_eq!(c.vec_current_index_changed[0].current, 7);
        assert_eq!(c.vec_has_prev_changed.len(), 1);
        assert!(c.vec_has_prev_changed[0].has_prev);
        assert_eq!(c.vec_has_next_changed.len(), 0);
    }

    ctx.borrow_mut().reset();
    let criteria2 = [
        SortCriterion {
            key: SortKey::Duration,
            order: SortOrder::Descending,
        },
        SortCriterion {
            key: SortKey::Title,
            order: SortOrder::Ascending,
        },
    ];
    assert_eq!(playlist.sort(&criteria2), Ok(()));

    expect_at(&playlist, 0, &media, 2);
    expect_at(&playlist, 1, &media, 6);
    expect_at(&playlist, 2, &media, 8);
    expect_at(&playlist, 3, &media, 0);
    expect_at(&playlist, 4, &media, 9);
    expect_at(&playlist, 5, &media, 7);
    expect_at(&playlist, 6, &media, 5);
    expect_at(&playlist, 7, &media, 4);
    expect_at(&playlist, 8, &media, 1);
    expect_at(&playlist, 9, &media, 3);

    {
        let c = ctx.borrow();
        assert_eq!(c.vec_items_reset.len(), 1);
        assert_eq!(c.vec_items_reset[0].count, 10);
        assert_eq!(c.vec_items_reset[0].state.playlist_size, 10);
    }

    playlist.remove_listener(listener);
}

/// Port of `test_stable_sort` (`src/playlist/test.c`).
pub fn test_stable_sort() {
    let mut playlist = Playlist::new(PreparsingMode::Disabled);
    let media = vec![
        create_media_with_duration(1, 10),
        create_media_with_duration(1, 20),
        create_media_with_duration(1, 30),
        create_media_with_duration(3, 10),
        create_media_with_duration(3, 20),
        create_media_with_duration(3, 30),
        create_media_with_duration(4, 10),
        create_media_with_duration(2, 20),
        create_media_with_duration(2, 30),
        create_media_with_duration(2, 10),
    ];
    assert_eq!(playlist.append(&media), Ok(()));

    let criteria = [
        SortCriterion {
            key: SortKey::Title,
            order: SortOrder::Ascending,
        },
        SortCriterion {
            key: SortKey::Duration,
            order: SortOrder::Ascending,
        },
    ];

    assert_eq!(playlist.sort(&criteria[1..2]), Ok(()));
    expect_at(&playlist, 0, &media, 0);
    expect_at(&playlist, 1, &media, 3);
    expect_at(&playlist, 2, &media, 6);
    expect_at(&playlist, 3, &media, 9);
    expect_at(&playlist, 4, &media, 1);
    expect_at(&playlist, 5, &media, 4);
    expect_at(&playlist, 6, &media, 7);
    expect_at(&playlist, 7, &media, 2);
    expect_at(&playlist, 8, &media, 5);
    expect_at(&playlist, 9, &media, 8);

    assert_eq!(playlist.sort(&criteria[0..1]), Ok(()));
    expect_at(&playlist, 0, &media, 0);
    expect_at(&playlist, 1, &media, 1);
    expect_at(&playlist, 2, &media, 2);
    expect_at(&playlist, 3, &media, 9);
    expect_at(&playlist, 4, &media, 7);
    expect_at(&playlist, 5, &media, 8);
    expect_at(&playlist, 6, &media, 3);
    expect_at(&playlist, 7, &media, 4);
    expect_at(&playlist, 8, &media, 5);
    expect_at(&playlist, 9, &media, 6);

    playlist.shuffle();
    assert_eq!(playlist.sort(&criteria), Ok(()));
    expect_at(&playlist, 0, &media, 0);
    expect_at(&playlist, 1, &media, 1);
    expect_at(&playlist, 2, &media, 2);
    expect_at(&playlist, 3, &media, 9);
    expect_at(&playlist, 4, &media, 7);
    expect_at(&playlist, 5, &media, 8);
    expect_at(&playlist, 6, &media, 3);
    expect_at(&playlist, 7, &media, 4);
    expect_at(&playlist, 8, &media, 5);
    expect_at(&playlist, 9, &media, 6);
}

/// Runs the entire `src/playlist/test.c` test matrix (`main`).
pub fn run_all_tests() -> VlcResult<()> {
    test_append();
    test_insert();
    test_move();
    test_remove();
    test_clear();
    test_expand_item();
    test_items_added_callbacks();
    test_items_moved_callbacks();
    test_items_removed_callbacks();
    test_items_reset_callbacks();
    test_playback_repeat_changed_callbacks();
    test_playback_order_changed_callbacks();
    test_callbacks_on_add_listener();
    test_index_of();
    test_prev();
    test_next();
    test_goto();
    test_request_insert();
    test_request_remove_with_matching_hint();
    test_request_remove_without_hint();
    test_request_remove_adapt();
    test_request_move_with_matching_hint();
    test_request_move_without_hint();
    test_request_move_adapt();
    test_request_move_to_end_adapt();
    test_request_goto_with_matching_hint();
    test_request_goto_without_hint();
    test_request_goto_adapt();
    test_random();
    test_shuffle();
    test_sort();
    test_stable_sort();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_content_and_lookup_tests() {
        test_append();
        test_insert();
        test_move();
        test_remove();
        test_clear();
        test_expand_item();
        test_index_of();
    }

    #[test]
    fn playlist_listener_callback_tests() {
        test_items_added_callbacks();
        test_items_moved_callbacks();
        test_items_removed_callbacks();
        test_items_reset_callbacks();
        test_playback_repeat_changed_callbacks();
        test_playback_order_changed_callbacks();
        test_callbacks_on_add_listener();
    }

    #[test]
    fn playlist_navigation_and_request_tests() {
        test_prev();
        test_next();
        test_goto();
        test_request_insert();
        test_request_remove_with_matching_hint();
        test_request_remove_without_hint();
        test_request_remove_adapt();
        test_request_move_with_matching_hint();
        test_request_move_without_hint();
        test_request_move_adapt();
        test_request_move_to_end_adapt();
        test_request_goto_with_matching_hint();
        test_request_goto_without_hint();
        test_request_goto_adapt();
    }

    #[test]
    fn playlist_random_shuffle_and_sort_tests() {
        test_random();
        test_shuffle();
        test_sort();
        test_stable_sort();
    }

    #[test]
    fn playlist_edge_cases_and_ticks() {
        let mut playlist = Playlist::new(PreparsingMode::Disabled);
        assert!(matches!(playlist.go_to(0), Err(VlcError::InvalidArg(_))));
        assert!(matches!(playlist.go_to(-2), Err(VlcError::InvalidArg(_))));

        // Natural numeric sorting and tick durations using crate::prelude helpers.
        let m10 = create_media_with_duration(10, vlc_tick_from_ms(250));
        let m2 = create_media_with_duration(2, vlc_tick_from_ms(500));
        assert_eq!(playlist.append(&[m10, m2]), Ok(()));
        playlist
            .sort(&[SortCriterion {
                key: SortKey::Title,
                order: SortOrder::Ascending,
            }])
            .unwrap();
        assert_eq!(playlist.get(0).media.borrow().name, "item-2");
        assert_eq!(playlist.get(1).media.borrow().name, "item-10");
        assert_eq!(ms_from_vlc_tick(playlist.get(0).media.borrow().duration), 500);
    }
}
