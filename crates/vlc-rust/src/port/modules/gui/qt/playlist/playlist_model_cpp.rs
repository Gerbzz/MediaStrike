//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/playlist/playlist_model.cpp`
//! (with declarations from `playlist_model.hpp` and `playlist_model_p.hpp`).
//!
//! Upstream provenance:
//! - `modules/gui/qt/playlist/playlist_model.cpp` & `playlist_model.hpp`:
//!   Copyright (C) 2019 VLC authors and VideoLAN, GPL-2.0-or-later.
//! - `modules/gui/qt/playlist/playlist_model_p.hpp`:
//!   Copyright (C) 2018 VLC authors and VideoLAN, LGPL-2.1-or-later.
//!
//! Implements `PlaylistListModel` (Qt `QAbstractListModel` adapter over the core
//! `vlc_playlist_t` play queue), including role mapping, duration aggregation,
//! pre/post drag-and-drop target index calculation, stale-playlist callback
//! filtering, and incremental row reset/insert/move/remove/update notifications.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use crate::prelude::*;

/// Qt `DisplayRole` constant (`0`).
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Qt `UserRole` base constant (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Data roles exposed by `PlaylistListModel` (`PlaylistListModel::Roles`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum PlaylistRole {
    Title = QT_DISPLAY_ROLE,
    Filter = QT_USER_ROLE,
    Duration = QT_USER_ROLE + 1,
    IsCurrent = QT_USER_ROLE + 2,
    Artist = QT_USER_ROLE + 3,
    Album = QT_USER_ROLE + 4,
    Artwork = QT_USER_ROLE + 5,
    Url = QT_USER_ROLE + 6,
    Preparsed = QT_USER_ROLE + 7,
}

impl PlaylistRole {
    /// Converts a raw Qt role integer to `PlaylistRole`, if recognized.
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
            QT_DISPLAY_ROLE => Some(Self::Title),
            x if x == QT_USER_ROLE => Some(Self::Filter),
            x if x == QT_USER_ROLE + 1 => Some(Self::Duration),
            x if x == QT_USER_ROLE + 2 => Some(Self::IsCurrent),
            x if x == QT_USER_ROLE + 3 => Some(Self::Artist),
            x if x == QT_USER_ROLE + 4 => Some(Self::Album),
            x if x == QT_USER_ROLE + 5 => Some(Self::Artwork),
            x if x == QT_USER_ROLE + 6 => Some(Self::Url),
            x if x == QT_USER_ROLE + 7 => Some(Self::Preparsed),
            _ => None,
        }
    }

    /// Returns the QML role name matching `PlaylistListModel::roleNames()`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Filter => "filter",
            Self::Preparsed => "preparsed",
            Self::Title => "title",
            Self::Duration => "duration",
            Self::IsCurrent => "isCurrent",
            Self::Artist => "artist",
            Self::Album => "album",
            Self::Artwork => "artwork",
            Self::Url => "url",
        }
    }
}

/// Duration wrapper matching `VLCDuration` (`util/vlctick.hpp` / `vlctick.cpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcDuration {
    ticks: VlcTick,
    valid: bool,
}

impl VlcDuration {
    /// Constructs an invalid zero duration (`VLCDuration()`).
    pub const fn invalid() -> Self {
        Self {
            ticks: 0,
            valid: false,
        }
    }

    /// Constructs a valid duration from VLC ticks (`VLCDuration(vlc_tick_t)`).
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks, valid: true }
    }

    /// Constructs a valid duration from milliseconds (`VLCDuration::fromMS`).
    pub const fn from_ms(ms: i64) -> Self {
        Self::from_ticks(vlc_tick_from_ms(ms))
    }

    /// Returns whether this duration holds a valid value.
    pub const fn valid(self) -> bool {
        self.valid
    }

    /// Returns the underlying tick count (`VLCTick::toVLCTick`).
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    /// Returns duration in milliseconds (`asMilliseconds()`).
    pub const fn as_milliseconds(self) -> i64 {
        ms_from_vlc_tick(self.ticks)
    }

    /// Returns duration in seconds (`asSeconds()`).
    pub const fn as_seconds(self) -> i64 {
        sec_from_vlc_tick(self.ticks)
    }

    /// Accumulates another duration (`VLCDuration::operator+=`).
    pub fn add_assign(&mut self, rhs: Self) {
        self.valid |= rhs.valid;
        self.ticks = self.ticks.saturating_add(rhs.ticks);
    }

    /// Subtracts another duration (`VLCDuration::operator-=`).
    pub fn sub_assign(&mut self, rhs: Self) {
        self.valid |= rhs.valid;
        self.ticks = self.ticks.saturating_sub(rhs.ticks);
    }
}

/// Shared reference to an input media item (`SharedInputItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SharedInputItem {
    pub media_id: u64,
    pub title: String,
    pub url: String,
    pub duration: VlcDuration,
}

/// Cached playlist item wrapper matching `vlc::playlist::PlaylistItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistItem {
    pub raw_id: Option<u64>,
    pub media: Option<SharedInputItem>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork: String,
    pub url: String,
    pub duration: VlcDuration,
    pub preparsed: bool,
    pub selected: bool,
    pub meta: VlcMeta,
}

impl Default for PlaylistItem {
    fn default() -> Self {
        Self {
            raw_id: None,
            media: None,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            artwork: String::new(),
            url: String::new(),
            duration: VlcDuration::invalid(),
            preparsed: false,
            selected: false,
            meta: VlcMeta::new(),
        }
    }
}

impl PlaylistItem {
    /// Creates a new `PlaylistItem` with a unique raw item ID and media handle.
    pub fn new(raw_id: u64, title: impl Into<String>, duration: VlcDuration) -> Self {
        let title_str = title.into();
        let media = SharedInputItem {
            media_id: raw_id,
            title: title_str.clone(),
            url: String::new(),
            duration,
        };
        Self {
            raw_id: Some(raw_id),
            media: Some(media),
            title: title_str,
            duration,
            ..Self::default()
        }
    }

    pub fn raw(&self) -> Option<u64> {
        self.raw_id
    }

    pub fn media(&self) -> Option<&SharedInputItem> {
        self.media.as_ref()
    }

    pub fn get_title(&self) -> &str {
        &self.title
    }

    pub fn get_artist(&self) -> &str {
        &self.artist
    }

    pub fn get_album(&self) -> &str {
        &self.album
    }

    pub fn get_artwork(&self) -> &str {
        &self.artwork
    }

    pub fn get_url(&self) -> &str {
        &self.url
    }

    pub const fn get_duration(&self) -> VlcDuration {
        self.duration
    }

    pub const fn preparsed(&self) -> bool {
        self.preparsed
    }
}

/// Typed return value matching Qt `QVariant` returned by `PlaylistListModel::data`.
#[derive(Debug, Clone, PartialEq)]
pub enum PlaylistVariant {
    Empty,
    String(String),
    Bool(bool),
    Duration(VlcDuration),
    SharedInputItem(SharedInputItem),
}

impl PlaylistVariant {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub const fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub const fn as_duration(&self) -> Option<VlcDuration> {
        match self {
            Self::Duration(d) => Some(*d),
            _ => None,
        }
    }
}

/// Signals emitted by `PlaylistListModel` (`QAbstractListModel` + Qt signals).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PlaylistModelSignal {
    BeginResetModel,
    EndResetModel,
    BeginInsertRows {
        first: usize,
        last: usize,
    },
    EndInsertRows,
    BeginMoveRows {
        source_first: usize,
        source_last: usize,
        destination_row: usize,
    },
    EndMoveRows,
    BeginRemoveRows {
        first: usize,
        last: usize,
    },
    EndRemoveRows,
    DataChanged {
        first: usize,
        last: usize,
        roles: Vec<i32>,
    },
    PlaylistChanged(Option<u64>),
    CurrentIndexChanged(isize),
    CountChanged(usize),
}

/// Asynchronous playlist callback payload queued from C core callbacks onto the UI thread.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PlaylistCallbackEvent {
    ItemsReset {
        playlist_id: u64,
        items: Vec<PlaylistItem>,
    },
    ItemsAdded {
        playlist_id: u64,
        index: usize,
        items: Vec<PlaylistItem>,
    },
    ItemsMoved {
        playlist_id: u64,
        index: usize,
        count: usize,
        target: usize,
    },
    ItemsRemoved {
        playlist_id: u64,
        index: usize,
        count: usize,
    },
    ItemsUpdated {
        playlist_id: u64,
        index: usize,
        items: Vec<PlaylistItem>,
    },
    CurrentItemChanged {
        playlist_id: u64,
        index: isize,
    },
}

/// Opaque listener registration handle (`vlc_playlist_listener_id *`).
pub type PlaylistListenerId = u64;

/// Core playlist interface mirroring `vlc_playlist_t` operations used by `playlist_model.cpp`.
pub trait PlaylistBackend {
    /// Unique identifier of this playlist instance (`vlc_playlist_t *` identity).
    fn id(&self) -> u64;

    /// Registers a callback sink (`vlc_playlist_AddListener(..., notify_immediately)`).
    fn add_listener(
        &mut self,
        sink: Box<dyn FnMut(PlaylistCallbackEvent)>,
        notify_immediately: bool,
    ) -> PlaylistListenerId;

    /// Unregisters a previously added listener (`vlc_playlist_RemoveListener`).
    fn remove_listener(&mut self, listener_id: PlaylistListenerId);

    /// Requests removal of items (`vlc_playlist_RequestRemove`).
    fn request_remove(&mut self, item_ids: &[u64], index_hint: usize) -> VlcResult<()>;

    /// Requests moving items (`vlc_playlist_RequestMove`).
    fn request_move(
        &mut self,
        item_ids: &[u64],
        target: usize,
        index_hint: usize,
    ) -> VlcResult<()>;
}

/// Pure-Rust in-memory `vlc_playlist_t` implementation supporting listener registration,
/// synchronized item state, and remove/move request handling.
#[derive(Default)]
pub struct CorePlaylist {
    id: u64,
    items: Vec<PlaylistItem>,
    current_index: isize,
    next_listener_id: PlaylistListenerId,
    listeners: Vec<(PlaylistListenerId, Box<dyn FnMut(PlaylistCallbackEvent)>)>,
}

impl CorePlaylist {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            items: Vec::new(),
            current_index: -1,
            next_listener_id: 1,
            listeners: Vec::new(),
        }
    }

    pub fn items(&self) -> &[PlaylistItem] {
        &self.items
    }

    pub fn current_index(&self) -> isize {
        self.current_index
    }

    /// Replaces the playlist contents and notifies listeners (`on_items_reset`).
    pub fn reset(&mut self, items: Vec<PlaylistItem>) {
        self.items = items.clone();
        self.current_index = if self.items.is_empty() { -1 } else { 0 };
        let id = self.id;
        self.notify(PlaylistCallbackEvent::ItemsReset {
            playlist_id: id,
            items,
        });
        let cur = self.current_index;
        self.notify(PlaylistCallbackEvent::CurrentItemChanged {
            playlist_id: id,
            index: cur,
        });
    }

    /// Inserts items at `index` and notifies listeners (`on_items_added`).
    pub fn insert(&mut self, index: usize, items: Vec<PlaylistItem>) -> VlcResult<()> {
        if index > self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} out of bounds (len={})",
                self.items.len()
            )));
        }
        if items.is_empty() {
            return Ok(());
        }
        let added = items.clone();
        let count = added.len();
        self.items.splice(index..index, items);
        if self.current_index >= 0 && (self.current_index as usize) >= index {
            self.current_index += count as isize;
        }
        let id = self.id;
        self.notify(PlaylistCallbackEvent::ItemsAdded {
            playlist_id: id,
            index,
            items: added,
        });
        Ok(())
    }

    /// Updates items starting at `index` and notifies listeners (`on_items_updated`).
    pub fn update(&mut self, index: usize, items: Vec<PlaylistItem>) -> VlcResult<()> {
        if index.saturating_add(items.len()) > self.items.len() {
            return Err(VlcError::InvalidArg(
                "update range out of bounds".to_string(),
            ));
        }
        if items.is_empty() {
            return Ok(());
        }
        for (offset, item) in items.iter().enumerate() {
            self.items[index + offset] = item.clone();
        }
        let id = self.id;
        self.notify(PlaylistCallbackEvent::ItemsUpdated {
            playlist_id: id,
            index,
            items,
        });
        Ok(())
    }

    /// Sets the current playing item index (`on_current_index_changed`).
    pub fn set_current_index(&mut self, index: isize) -> VlcResult<()> {
        if index < -1 || (index >= 0 && (index as usize) >= self.items.len()) {
            return Err(VlcError::InvalidArg(format!(
                "current index {index} out of bounds"
            )));
        }
        self.current_index = index;
        let id = self.id;
        self.notify(PlaylistCallbackEvent::CurrentItemChanged {
            playlist_id: id,
            index,
        });
        Ok(())
    }

    fn notify(&mut self, event: PlaylistCallbackEvent) {
        for (_, cb) in &mut self.listeners {
            cb(event.clone());
        }
    }
}

impl PlaylistBackend for CorePlaylist {
    fn id(&self) -> u64 {
        self.id
    }

    fn add_listener(
        &mut self,
        mut sink: Box<dyn FnMut(PlaylistCallbackEvent)>,
        notify_immediately: bool,
    ) -> PlaylistListenerId {
        let listener_id = self.next_listener_id;
        self.next_listener_id += 1;

        if notify_immediately {
            sink(PlaylistCallbackEvent::ItemsReset {
                playlist_id: self.id,
                items: self.items.clone(),
            });
            if self.current_index != -1 {
                sink(PlaylistCallbackEvent::CurrentItemChanged {
                    playlist_id: self.id,
                    index: self.current_index,
                });
            }
        }

        self.listeners.push((listener_id, sink));
        listener_id
    }

    fn remove_listener(&mut self, listener_id: PlaylistListenerId) {
        self.listeners.retain(|(id, _)| *id != listener_id);
    }

    fn request_remove(&mut self, item_ids: &[u64], _index_hint: usize) -> VlcResult<()> {
        if item_ids.is_empty() {
            return Ok(());
        }

        // Remove matching items in contiguous slices from back to front or one-by-one.
        for &target_id in item_ids {
            if let Some(pos) = self.items.iter().position(|it| it.raw() == Some(target_id)) {
                self.items.remove(pos);
                let id = self.id;
                self.notify(PlaylistCallbackEvent::ItemsRemoved {
                    playlist_id: id,
                    index: pos,
                    count: 1,
                });

                if self.current_index >= 0 {
                    let cur = self.current_index as usize;
                    if cur == pos {
                        self.current_index = -1;
                        self.notify(PlaylistCallbackEvent::CurrentItemChanged {
                            playlist_id: id,
                            index: -1,
                        });
                    } else if cur > pos {
                        self.current_index -= 1;
                        let new_cur = self.current_index;
                        self.notify(PlaylistCallbackEvent::CurrentItemChanged {
                            playlist_id: id,
                            index: new_cur,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    fn request_move(
        &mut self,
        item_ids: &[u64],
        target: usize,
        _index_hint: usize,
    ) -> VlcResult<()> {
        if item_ids.is_empty() {
            return Ok(());
        }
        let len = self.items.len();
        if target >= len {
            return Err(VlcError::InvalidArg(format!(
                "move target {target} out of bounds (len={len})"
            )));
        }

        // Locate contiguous or non-contiguous indices matching `item_ids`.
        let mut indices = Vec::with_capacity(item_ids.len());
        for &id in item_ids {
            let pos = self
                .items
                .iter()
                .position(|it| it.raw() == Some(id))
                .ok_or_else(|| VlcError::NotFound(format!("playlist item {id} not found")))?;
            indices.push(pos);
        }
        indices.sort_unstable();

        // Check if contiguous slice move (common drag-and-drop case)
        let is_contiguous = indices
            .windows(2)
            .all(|w| w[1] == w[0] + 1);

        if is_contiguous {
            let index = indices[0];
            let count = indices.len();
            if target + count > len {
                return Err(VlcError::InvalidArg(
                    "contiguous move target exceeds playlist length".to_string(),
                ));
            }
            if index != target {
                if index < target {
                    self.items[index..target + count].rotate_left(count);
                } else {
                    self.items[target..index + count].rotate_left(index - target);
                }
                let id = self.id;
                self.notify(PlaylistCallbackEvent::ItemsMoved {
                    playlist_id: id,
                    index,
                    count,
                    target,
                });
            }
            return Ok(());
        }

        // General non-contiguous move: remove from old positions, insert at `target`.
        let mut extracted = Vec::with_capacity(indices.len());
        for &pos in indices.iter().rev() {
            extracted.push(self.items.remove(pos));
        }
        extracted.reverse();
        let insert_at = target.min(self.items.len());
        self.items.splice(insert_at..insert_at, extracted);
        let reset_items = self.items.clone();
        let id = self.id;
        self.notify(PlaylistCallbackEvent::ItemsReset {
            playlist_id: id,
            items: reset_items,
        });
        Ok(())
    }
}

/// Returns the target position *after* the move has been applied, knowing the
/// index *before* the move and the sorted list of indexes to move.
///
/// Mirrors `getMovePostTarget` in `modules/gui/qt/playlist/playlist_model.cpp`:
/// the core playlist interprets the move target as the index of the (first)
/// item *after* the move, whereas drag-and-drop supplies the index *before*
/// the move.
pub fn get_move_post_target(sorted_indexes_to_move: &[usize], pre_target: usize) -> usize {
    let mut post_target = pre_target;
    for &index in sorted_indexes_to_move {
        if index >= pre_target {
            break;
        }
        post_target = post_target.saturating_sub(1);
    }
    post_target
}

/// Shared queued callback inbox mirroring `PlaylistListModelPrivate::callAsync`.
type AsyncQueue = Rc<RefCell<VecDeque<PlaylistCallbackEvent>>>;

/// Pure-Rust port of `vlc::playlist::PlaylistListModel` (`PlaylistListModelPrivate` + public API).
pub struct PlaylistListModel {
    playlist: Option<Rc<RefCell<dyn PlaylistBackend>>>,
    playlist_id: Option<u64>,
    listener_id: Option<PlaylistListenerId>,
    async_queue: AsyncQueue,

    /* access only from the UI thread */
    items: Vec<PlaylistItem>,
    current: isize,
    duration: VlcDuration,

    signals: Vec<PlaylistModelSignal>,
}

impl Default for PlaylistListModel {
    fn default() -> Self {
        Self::new()
    }
}

impl PlaylistListModel {
    /// Creates an empty `PlaylistListModel` with no attached playlist.
    pub fn new() -> Self {
        Self {
            playlist: None,
            playlist_id: None,
            listener_id: None,
            async_queue: Rc::new(RefCell::new(VecDeque::new())),
            items: Vec::new(),
            current: -1,
            duration: VlcDuration::invalid(),
            signals: Vec::new(),
        }
    }

    /// Creates a `PlaylistListModel` attached to an initial `PlaylistBackend`.
    pub fn with_playlist(playlist: Rc<RefCell<dyn PlaylistBackend>>) -> Self {
        let mut model = Self::new();
        model.set_playlist(Some(playlist));
        model
    }

    /// Returns the role ID -> QML role name map (`PlaylistListModel::roleNames`).
    pub fn role_names() -> HashMap<i32, &'static str> {
        HashMap::from([
            (PlaylistRole::Filter as i32, PlaylistRole::Filter.as_str()),
            (
                PlaylistRole::Preparsed as i32,
                PlaylistRole::Preparsed.as_str(),
            ),
            (PlaylistRole::Title as i32, PlaylistRole::Title.as_str()),
            (
                PlaylistRole::Duration as i32,
                PlaylistRole::Duration.as_str(),
            ),
            (
                PlaylistRole::IsCurrent as i32,
                PlaylistRole::IsCurrent.as_str(),
            ),
            (PlaylistRole::Artist as i32, PlaylistRole::Artist.as_str()),
            (PlaylistRole::Album as i32, PlaylistRole::Album.as_str()),
            (PlaylistRole::Artwork as i32, PlaylistRole::Artwork.as_str()),
            (PlaylistRole::Url as i32, PlaylistRole::Url.as_str()),
        ])
    }

    /// Returns the number of rows in the model (`PlaylistListModel::rowCount`).
    pub fn row_count(&self) -> usize {
        if self.playlist.is_none() {
            0
        } else {
            self.items.len()
        }
    }

    /// Returns the aggregated playlist duration (`PlaylistListModel::getDuration`).
    pub const fn get_duration(&self) -> VlcDuration {
        self.duration
    }

    /// Returns the item at `index` (`PlaylistListModel::itemAt`).
    pub fn item_at(&self, index: usize) -> Option<&PlaylistItem> {
        self.items.get(index)
    }

    /// Returns the current playing item index, or `-1` if none (`getCurrentIndex`).
    pub const fn get_current_index(&self) -> isize {
        self.current
    }

    /// Returns the currently attached playlist backend, if any (`getPlaylist`).
    pub fn get_playlist(&self) -> Option<Rc<RefCell<dyn PlaylistBackend>>> {
        self.playlist.as_ref().map(Rc::clone)
    }

    /// Attaches or detaches a playlist backend (`PlaylistListModel::setPlaylist`).
    ///
    /// Automatically unregisters any previous listener, attaches a new listener
    /// with `notify_immediately = true`, and flushes queued initialization events.
    pub fn set_playlist(&mut self, playlist: Option<Rc<RefCell<dyn PlaylistBackend>>>) {
        if let (Some(prev_pl), Some(listener_id)) = (self.playlist.take(), self.listener_id.take())
        {
            prev_pl.borrow_mut().remove_listener(listener_id);
        }
        self.playlist_id = None;

        if let Some(pl) = playlist {
            let id = pl.borrow().id();
            let queue = Rc::clone(&self.async_queue);
            let listener_id = pl.borrow_mut().add_listener(
                Box::new(move |ev| {
                    queue.borrow_mut().push_back(ev);
                }),
                true,
            );
            self.playlist = Some(pl);
            self.playlist_id = Some(id);
            self.listener_id = Some(listener_id);
        }

        let new_id = self.playlist_id;
        self.signals
            .push(PlaylistModelSignal::PlaylistChanged(new_id));
        self.process_pending_events();
    }

    /// Drains and processes all queued `callAsync` callback events on the UI thread.
    ///
    /// Events originating from a previously detached playlist (`playlist_id != self.playlist_id`)
    /// are ignored, matching the `if (that->m_playlist != playlist) return;` guard in C++.
    pub fn process_pending_events(&mut self) {
        loop {
            let next = self.async_queue.borrow_mut().pop_front();
            let Some(event) = next else {
                break;
            };
            self.dispatch_callback_event(event);
        }
    }

    /// Enqueues a raw callback event (simulating an async C callback) without immediately flushing.
    pub fn enqueue_callback_event(&self, event: PlaylistCallbackEvent) {
        self.async_queue.borrow_mut().push_back(event);
    }

    fn dispatch_callback_event(&mut self, event: PlaylistCallbackEvent) {
        match event {
            PlaylistCallbackEvent::ItemsReset { playlist_id, items } => {
                if self.playlist_id != Some(playlist_id) {
                    return;
                }
                self.on_items_reset(items);
            }
            PlaylistCallbackEvent::ItemsAdded {
                playlist_id,
                index,
                items,
            } => {
                if self.playlist_id != Some(playlist_id) {
                    return;
                }
                self.on_items_added(items, index);
            }
            PlaylistCallbackEvent::ItemsMoved {
                playlist_id,
                index,
                count,
                target,
            } => {
                if self.playlist_id != Some(playlist_id) {
                    return;
                }
                self.on_items_moved(index, count, target);
            }
            PlaylistCallbackEvent::ItemsRemoved {
                playlist_id,
                index,
                count,
            } => {
                if self.playlist_id != Some(playlist_id) {
                    return;
                }
                self.on_items_removed(index, count);
            }
            PlaylistCallbackEvent::ItemsUpdated {
                playlist_id,
                index,
                items,
            } => {
                if self.playlist_id != Some(playlist_id) {
                    return;
                }
                self.on_items_updated(index, items);
            }
            PlaylistCallbackEvent::CurrentItemChanged { playlist_id, index } => {
                if self.playlist_id != Some(playlist_id) {
                    return;
                }
                self.on_current_item_changed(index);
            }
        }
    }

    fn on_items_reset(&mut self, new_content: Vec<PlaylistItem>) {
        self.signals.push(PlaylistModelSignal::BeginResetModel);
        self.items = new_content;
        self.signals.push(PlaylistModelSignal::EndResetModel);

        self.duration = VlcDuration::invalid();
        for item in &self.items {
            self.duration.add_assign(item.get_duration());
        }

        self.signals
            .push(PlaylistModelSignal::CountChanged(self.items.len()));
    }

    fn on_items_added(&mut self, added: Vec<PlaylistItem>, index: usize) {
        let count = added.len();
        if count == 0 || index > self.items.len() {
            return;
        }

        self.signals.push(PlaylistModelSignal::BeginInsertRows {
            first: index,
            last: index + count - 1,
        });
        for item in &added {
            self.duration.add_assign(item.get_duration());
        }
        self.items.splice(index..index, added);
        self.signals.push(PlaylistModelSignal::EndInsertRows);

        self.signals
            .push(PlaylistModelSignal::CountChanged(self.items.len()));
    }

    fn on_items_moved(&mut self, index: usize, count: usize, target: usize) {
        if count == 0 || index + count > self.items.len() || target + count > self.items.len() {
            return;
        }

        let mut qt_target = target;
        if qt_target > index {
            // Qt interprets the target index as the index of the insertion *before*
            // the move, while the playlist core interprets it as the new index of
            // the slice *after* the move.
            qt_target += count;
        }

        self.signals.push(PlaylistModelSignal::BeginMoveRows {
            source_first: index,
            source_last: index + count - 1,
            destination_row: qt_target,
        });

        if index < target {
            self.items[index..target + count].rotate_left(count);
        } else if target < index {
            self.items[target..index + count].rotate_left(index - target);
        }

        self.signals.push(PlaylistModelSignal::EndMoveRows);
    }

    fn on_items_removed(&mut self, index: usize, count: usize) {
        if count == 0 || index + count > self.items.len() {
            return;
        }

        for i in index..index + count {
            self.duration.sub_assign(self.items[i].get_duration());
        }

        self.signals.push(PlaylistModelSignal::BeginRemoveRows {
            first: index,
            last: index + count - 1,
        });
        self.items.drain(index..index + count);
        self.signals.push(PlaylistModelSignal::EndRemoveRows);

        // Maybe we removed the only valid elements.
        if self.duration.to_vlc_tick() == 0 && self.duration.valid() {
            self.duration = VlcDuration::invalid();
            for item in &self.items {
                self.duration.add_assign(item.get_duration());
            }
        }

        self.signals
            .push(PlaylistModelSignal::CountChanged(self.items.len()));
    }

    fn on_items_updated(&mut self, index: usize, updated: Vec<PlaylistItem>) {
        let count = updated.len();
        if count == 0 || index + count > self.items.len() {
            return;
        }
        for (i, item) in updated.into_iter().enumerate() {
            self.items[index + i] = item; // sync metadata
        }
        self.notify_items_changed(index, count, &[]);
    }

    fn on_current_item_changed(&mut self, index: isize) {
        let old_current = self.current;
        self.current = index;
        if old_current >= 0 && (old_current as usize) < self.items.len() {
            self.notify_items_changed(
                old_current as usize,
                1,
                &[PlaylistRole::IsCurrent as i32],
            );
        }
        if index >= 0 && (index as usize) < self.items.len() {
            self.notify_items_changed(index as usize, 1, &[PlaylistRole::IsCurrent as i32]);
        }
        self.signals
            .push(PlaylistModelSignal::CurrentIndexChanged(index));
    }

    fn notify_items_changed(&mut self, idx: usize, count: usize, roles: &[i32]) {
        if count == 0 {
            return;
        }
        self.signals.push(PlaylistModelSignal::DataChanged {
            first: idx,
            last: idx + count - 1,
            roles: roles.to_vec(),
        });
    }

    /// Requests removal of items at `indexes` (`PlaylistListModel::removeItems`).
    pub fn remove_items(&mut self, indexes: &[usize]) -> VlcResult<()> {
        let Some(pl) = self.playlist.as_ref().map(Rc::clone) else {
            return Ok(());
        };
        if indexes.is_empty() {
            return Ok(());
        }

        let mut items_to_remove = Vec::with_capacity(indexes.len());
        for &index in indexes {
            let item = self.items.get(index).ok_or_else(|| {
                VlcError::InvalidArg(format!("remove index {index} out of bounds"))
            })?;
            let raw_id = item.raw().ok_or_else(|| {
                VlcError::InvalidArg(format!("playlist item at {index} has no raw id"))
            })?;
            items_to_remove.push(raw_id);
        }

        pl.borrow_mut()
            .request_remove(&items_to_remove, indexes[0])?;
        self.process_pending_events();
        Ok(())
    }

    fn move_items(
        &mut self,
        sorted_indexes: &[usize],
        mut target: usize,
        is_pre_target: bool,
    ) -> VlcResult<()> {
        let Some(pl) = self.playlist.as_ref().map(Rc::clone) else {
            return Ok(());
        };
        if sorted_indexes.is_empty() {
            return Ok(());
        }

        let mut items_to_move = Vec::with_capacity(sorted_indexes.len());
        for &index in sorted_indexes {
            let item = self.items.get(index).ok_or_else(|| {
                VlcError::InvalidArg(format!("move index {index} out of bounds"))
            })?;
            let raw_id = item.raw().ok_or_else(|| {
                VlcError::InvalidArg(format!("playlist item at {index} has no raw id"))
            })?;
            items_to_move.push(raw_id);
        }

        if is_pre_target {
            target = get_move_post_target(sorted_indexes, target);
        }

        pl.borrow_mut()
            .request_move(&items_to_move, target, sorted_indexes[0])?;
        self.process_pending_events();
        Ok(())
    }

    /// Moves items at `sorted_indexes` to drag-and-drop pre-move target `pre_target`
    /// (`PlaylistListModel::moveItemsPre`).
    pub fn move_items_pre(&mut self, sorted_indexes: &[usize], pre_target: usize) -> VlcResult<()> {
        self.move_items(sorted_indexes, pre_target, true)
    }

    /// Moves items at `sorted_indexes` to post-move target `post_target`
    /// (`PlaylistListModel::moveItemsPost`).
    pub fn move_items_post(
        &mut self,
        sorted_indexes: &[usize],
        post_target: usize,
    ) -> VlcResult<()> {
        self.move_items(sorted_indexes, post_target, false)
    }

    /// Returns `SharedInputItem` values for all valid `indexes`
    /// (`PlaylistListModel::getItemsForIndexes`).
    pub fn get_items_for_indexes(&self, indexes: &[isize]) -> Vec<SharedInputItem> {
        let mut out = Vec::new();
        for &index in indexes {
            if index < 0 || (index as usize) >= self.items.len() {
                continue;
            }
            let item = &self.items[index as usize];
            if item.raw().is_none() {
                continue;
            }
            if let Some(media) = item.media() {
                out.push(media.clone());
            }
        }
        out
    }

    /// Queries item data for `(row, role)` (`PlaylistListModel::data`).
    pub fn data(&self, row: isize, role: i32) -> PlaylistVariant {
        if self.playlist.is_none() {
            return PlaylistVariant::Empty;
        }
        if row < 0 || (row as usize) >= self.items.len() {
            return PlaylistVariant::Empty;
        }
        let item = &self.items[row as usize];

        match PlaylistRole::from_i32(role) {
            Some(PlaylistRole::Filter) => {
                let title = self.data(row, PlaylistRole::Title as i32);
                let artist = self.data(row, PlaylistRole::Artist as i32);
                let album = self.data(row, PlaylistRole::Album as i32);
                PlaylistVariant::String(format!(
                    "{}\n{}\n{}",
                    title.as_str().unwrap_or(""),
                    artist.as_str().unwrap_or(""),
                    album.as_str().unwrap_or("")
                ))
            }
            Some(PlaylistRole::Title) => PlaylistVariant::String(item.get_title().to_string()),
            Some(PlaylistRole::IsCurrent) => PlaylistVariant::Bool(row == self.current),
            Some(PlaylistRole::Duration) => PlaylistVariant::Duration(item.get_duration()),
            Some(PlaylistRole::Artist) => PlaylistVariant::String(item.get_artist().to_string()),
            Some(PlaylistRole::Album) => PlaylistVariant::String(item.get_album().to_string()),
            Some(PlaylistRole::Artwork) => PlaylistVariant::String(item.get_artwork().to_string()),
            Some(PlaylistRole::Url) => PlaylistVariant::String(item.get_url().to_string()),
            Some(PlaylistRole::Preparsed) => PlaylistVariant::Bool(item.preparsed()),
            None => PlaylistVariant::Empty,
        }
    }

    /// Drains recorded model signals for inspection in tests or UI bindings.
    pub fn take_signals(&mut self) -> Vec<PlaylistModelSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Returns a slice of recorded signals without draining.
    pub fn signals(&self) -> &[PlaylistModelSignal] {
        &self.signals
    }
}

impl Drop for PlaylistListModel {
    fn drop(&mut self) {
        if let (Some(pl), Some(listener_id)) = (self.playlist.take(), self.listener_id.take()) {
            pl.borrow_mut().remove_listener(listener_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_item(id: u64, title: &str, artist: &str, album: &str, ms: i64) -> PlaylistItem {
        let mut item = PlaylistItem::new(id, title, VlcDuration::from_ms(ms));
        item.artist = artist.to_string();
        item.album = album.to_string();
        item.url = format!("file:///media/{id}.mp3");
        item.preparsed = true;
        item
    }

    #[test]
    fn role_names_and_data_roles() {
        let names = PlaylistListModel::role_names();
        assert_eq!(names.len(), 9);
        assert_eq!(names.get(&(PlaylistRole::Title as i32)), Some(&"title"));
        assert_eq!(names.get(&(PlaylistRole::Filter as i32)), Some(&"filter"));
        assert_eq!(
            names.get(&(PlaylistRole::IsCurrent as i32)),
            Some(&"isCurrent")
        );

        let pl = Rc::new(RefCell::new(CorePlaylist::new(1)));
        pl.borrow_mut().reset(vec![
            make_item(10, "Track A", "Artist 1", "Album X", 2_500),
            make_item(11, "Track B", "Artist 2", "Album Y", 3_500),
        ]);

        let model = PlaylistListModel::with_playlist(pl);
        assert_eq!(model.row_count(), 2);
        assert_eq!(model.get_current_index(), 0);
        assert_eq!(model.get_duration(), VlcDuration::from_ms(6_000));
        assert_eq!(
            model.data(0, PlaylistRole::Filter as i32),
            PlaylistVariant::String("Track A\nArtist 1\nAlbum X".to_string())
        );
        assert_eq!(
            model.data(0, PlaylistRole::IsCurrent as i32),
            PlaylistVariant::Bool(true)
        );
        assert_eq!(
            model.data(1, PlaylistRole::IsCurrent as i32),
            PlaylistVariant::Bool(false)
        );
        assert_eq!(model.data(99, PlaylistRole::Title as i32), PlaylistVariant::Empty);
    }

    #[test]
    fn move_items_pre_and_post_target_rotation() {
        assert_eq!(get_move_post_target(&[0, 1], 4), 2);
        assert_eq!(get_move_post_target(&[2, 3], 1), 1);

        let pl = Rc::new(RefCell::new(CorePlaylist::new(2)));
        pl.borrow_mut().reset(vec![
            make_item(1, "A", "", "", 1_000),
            make_item(2, "B", "", "", 1_000),
            make_item(3, "C", "", "", 1_000),
            make_item(4, "D", "", "", 1_000),
        ]);

        let mut model =
            PlaylistListModel::with_playlist(Rc::clone(&pl) as Rc<RefCell<dyn PlaylistBackend>>);
        model.take_signals();

        // Drag items [0, 1] ("A", "B") before index 4 -> postTarget = 2 -> ["C", "D", "A", "B"]
        model.move_items_pre(&[0, 1], 4).expect("move_items_pre");
        let titles: Vec<&str> = (0..model.row_count())
            .map(|i| model.item_at(i).unwrap().get_title())
            .collect();
        assert_eq!(titles, vec!["C", "D", "A", "B"]);

        let signals = model.take_signals();
        assert!(matches!(
            signals.first(),
            Some(PlaylistModelSignal::BeginMoveRows {
                source_first: 0,
                source_last: 1,
                destination_row: 4,
            })
        ));
    }

    #[test]
    fn remove_recalculates_duration_validity_and_updates_current() {
        let pl = Rc::new(RefCell::new(CorePlaylist::new(3)));
        pl.borrow_mut().reset(vec![
            make_item(1, "Valid", "", "", 1_000),
            PlaylistItem::new(2, "UnknownDuration", VlcDuration::invalid()),
        ]);

        let mut model =
            PlaylistListModel::with_playlist(Rc::clone(&pl) as Rc<RefCell<dyn PlaylistBackend>>);
        assert!(model.get_duration().valid());
        assert_eq!(model.get_duration().as_milliseconds(), 1_000);

        model.remove_items(&[0]).expect("remove_items");
        assert_eq!(model.row_count(), 1);
        assert_eq!(model.get_current_index(), -1);
        // Removing the only valid-duration element resets duration back to invalid.
        assert!(!model.get_duration().valid());
        assert_eq!(model.get_duration().to_vlc_tick(), 0);
    }

    #[test]
    fn stale_playlist_async_events_are_ignored_and_get_items_for_indexes_skips_invalid() {
        let pl1 = Rc::new(RefCell::new(CorePlaylist::new(100)));
        let pl2 = Rc::new(RefCell::new(CorePlaylist::new(200)));
        pl2.borrow_mut()
            .reset(vec![make_item(50, "OnlyInPl2", "", "", 500)]);

        let mut model =
            PlaylistListModel::with_playlist(Rc::clone(&pl1) as Rc<RefCell<dyn PlaylistBackend>>);
        model.enqueue_callback_event(PlaylistCallbackEvent::ItemsReset {
            playlist_id: 100,
            items: vec![make_item(99, "StaleFromPl1", "", "", 9_999)],
        });

        // Switch playlist before processing pending queue: stale pl1 event must be ignored.
        model.set_playlist(Some(Rc::clone(&pl2) as Rc<RefCell<dyn PlaylistBackend>>));
        assert_eq!(model.row_count(), 1);
        assert_eq!(model.item_at(0).unwrap().get_title(), "OnlyInPl2");

        let media_items = model.get_items_for_indexes(&[-1, 0, 5]);
        assert_eq!(media_items.len(), 1);
        assert_eq!(media_items[0].media_id, 50);
    }
}
