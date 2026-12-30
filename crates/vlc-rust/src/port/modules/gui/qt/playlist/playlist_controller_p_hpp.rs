//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/playlist/playlist_controller_p.hpp`.
//!
//! Upstream provenance:
//! - Source path: `modules/gui/qt/playlist/playlist_controller_p.hpp`
//! - Upstream copyright: Copyright (C) 2019 VLC authors and VideoLAN
//! - Upstream license: GPL-2.0-or-later (compatible with crate `LGPL-2.1-or-later` / `GPL-2.0-or-later` distribution)
//!
//! Provides the private controller state (`PlaylistControllerPrivate`), sort-key title
//! table (`fill_sort_key_title_list`), queued object-thread async dispatch (`call_async`),
//! and self-contained playlist controller enums/handles referenced by the upstream header.

use std::collections::{HashMap, VecDeque};
use std::fmt;

use crate::prelude::*;

/// Opaque handle identifying the public `PlaylistController` (`PlaylistController * const q_ptr`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlaylistControllerId(pub usize);

/// Opaque handle referencing a core `vlc_playlist_t` instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlaylistHandle(pub usize);

/// Opaque handle referencing a registered `vlc_playlist_listener_id`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlaylistListenerId(pub usize);

/// Playback repeat mode (`PlaylistController::PlaybackRepeat` / `enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum PlaybackRepeat {
    #[default]
    None = 0,
    Current = 1,
    All = 2,
}

impl TryFrom<i64> for PlaybackRepeat {
    type Error = VlcError;

    fn try_from(value: i64) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Current),
            2 => Ok(Self::All),
            _ => Err(VlcError::InvalidArg(format!("invalid PlaybackRepeat value: {value}"))),
        }
    }
}

impl fmt::Display for PlaybackRepeat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::None => "none",
            Self::Current => "current",
            Self::All => "all",
        };
        f.write_str(label)
    }
}

/// Playlist sort criteria (`PlaylistController::SortKey` / `enum vlc_playlist_sort_key`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum SortKey {
    Title = 0,
    Duration = 1,
    Artist = 2,
    Album = 3,
    AlbumArtist = 4,
    Genre = 5,
    Date = 6,
    TrackNumber = 7,
    DiscNumber = 8,
    Url = 9,
    Rating = 10,
    FileSize = 11,
    FileModified = 12,
    #[default]
    None = 13,
}

impl SortKey {
    /// Returns the human-readable UI label matching `fillSortKeyTitleList()` in upstream.
    pub const fn title(self) -> Option<&'static str> {
        match self {
            Self::Title => Some("Title"),
            Self::Duration => Some("Duration"),
            Self::Artist => Some("Artist"),
            Self::Album => Some("Album"),
            Self::AlbumArtist => Some("Album Artist"),
            Self::Genre => Some("Genre"),
            Self::Date => Some("Date"),
            Self::TrackNumber => Some("Track Number"),
            Self::DiscNumber => Some("Disc Number"),
            Self::Url => Some("URL"),
            Self::Rating => Some("Rating"),
            Self::FileSize => Some("File size"),
            Self::FileModified => Some("File modified"),
            Self::None => None,
        }
    }
}

impl TryFrom<i64> for SortKey {
    type Error = VlcError;

    fn try_from(value: i64) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Title),
            1 => Ok(Self::Duration),
            2 => Ok(Self::Artist),
            3 => Ok(Self::Album),
            4 => Ok(Self::AlbumArtist),
            5 => Ok(Self::Genre),
            6 => Ok(Self::Date),
            7 => Ok(Self::TrackNumber),
            8 => Ok(Self::DiscNumber),
            9 => Ok(Self::Url),
            10 => Ok(Self::Rating),
            11 => Ok(Self::FileSize),
            12 => Ok(Self::FileModified),
            13 => Ok(Self::None),
            _ => Err(VlcError::InvalidArg(format!("invalid SortKey value: {value}"))),
        }
    }
}

impl fmt::Display for SortKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.title() {
            Some(label) => f.write_str(label),
            None => f.write_str("None"),
        }
    }
}

/// Playlist sort direction (`PlaylistController::SortOrder` / `enum vlc_playlist_sort_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum SortOrder {
    #[default]
    Asc = 0,
    Desc = 1,
}

impl SortOrder {
    /// Returns the opposite sort order.
    pub const fn toggled(self) -> Self {
        match self {
            Self::Asc => Self::Desc,
            Self::Desc => Self::Asc,
        }
    }
}

impl TryFrom<i64> for SortOrder {
    type Error = VlcError;

    fn try_from(value: i64) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Asc),
            1 => Ok(Self::Desc),
            _ => Err(VlcError::InvalidArg(format!("invalid SortOrder value: {value}"))),
        }
    }
}

impl fmt::Display for SortOrder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Asc => f.write_str("ascending"),
            Self::Desc => f.write_str("descending"),
        }
    }
}

/// Action taken when the current media stops (`PlaylistController::MediaStopAction`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum MediaStopAction {
    #[default]
    Continue = 0,
    Stop = 1,
    Exit = 2,
}

impl TryFrom<i64> for MediaStopAction {
    type Error = VlcError;

    fn try_from(value: i64) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Continue),
            1 => Ok(Self::Stop),
            2 => Ok(Self::Exit),
            _ => Err(VlcError::InvalidArg(format!("invalid MediaStopAction value: {value}"))),
        }
    }
}

impl fmt::Display for MediaStopAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Continue => "continue",
            Self::Stop => "stop",
            Self::Exit => "exit",
        };
        f.write_str(label)
    }
}

/// Snapshot of a `vlc::playlist::PlaylistItem` held by `PlaylistControllerPrivate::m_currentItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistItem {
    pub id: Option<u64>,
    pub title: String,
    pub url: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub valid: bool,
}

impl Default for PlaylistItem {
    fn default() -> Self {
        Self {
            id: None,
            title: String::new(),
            url: String::new(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            valid: false,
        }
    }
}

impl PlaylistItem {
    /// Creates a valid playlist item snapshot.
    pub fn new(id: u64, title: impl Into<String>, url: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            id: Some(id),
            title: title.into(),
            url: url.into(),
            duration,
            meta: VlcMeta::new(),
            valid: true,
        }
    }

    /// Returns whether this item represents a bound playlist entry.
    pub const fn is_valid(&self) -> bool {
        self.valid
    }
}

/// Entry in `PlaylistControllerPrivate::sortKeyTitleList` (`QVariantMap` with `"criteria"` and `"text"`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SortKeyTitleEntry {
    pub criteria: SortKey,
    pub text: &'static str,
}

impl SortKeyTitleEntry {
    pub const fn new(criteria: SortKey, text: &'static str) -> Self {
        Self { criteria, text }
    }

    /// Materializes the entry as a key/value map matching `QVariantMap` (`"criteria"`, `"text"`).
    pub fn to_variant_map(&self) -> HashMap<&'static str, VlcValue> {
        let mut map = HashMap::with_capacity(2);
        map.insert("criteria", VlcValue::Int(self.criteria as i64));
        map.insert("text", VlcValue::String(self.text.to_owned()));
        map
    }
}

enum QueuedCall {
    Plain(Box<dyn FnOnce() + 'static>),
    Mut(Box<dyn FnOnce(&mut PlaylistControllerPrivate) + 'static>),
}

/// Private implementation state of `vlc::playlist::PlaylistController` (`PlaylistControllerPrivate`).
///
/// Mirrors `Q_DISABLE_COPY(PlaylistControllerPrivate)` and `PlaylistControllerPrivate() = delete`
/// by omitting `Copy`/`Clone`/`Default` and requiring `PlaylistControllerPrivate::new`.
pub struct PlaylistControllerPrivate {
    pub q_ptr: PlaylistControllerId,
    pub m_playlist: Option<PlaylistHandle>,
    pub m_listener: Option<PlaylistListenerId>,
    pub m_initialized: bool,
    pub m_current_index: isize,
    pub m_current_item: PlaylistItem,
    pub m_has_next: bool,
    pub m_has_prev: bool,
    pub m_repeat: PlaybackRepeat,
    pub m_random: bool,
    pub m_media_stop_action: MediaStopAction,
    pub m_empty: bool,
    pub m_count: usize,
    pub m_sort_key: SortKey,
    pub m_sort_order: SortOrder,
    pub sort_key_title_list: Vec<SortKeyTitleEntry>,
    async_queue: VecDeque<QueuedCall>,
}

impl PlaylistControllerPrivate {
    /// Constructs `PlaylistControllerPrivate(PlaylistController* playlistController, vlc_playlist_t *playlist)`
    /// with upstream default member values and populates `sort_key_title_list`.
    pub fn new(playlist_controller: PlaylistControllerId, playlist: Option<PlaylistHandle>) -> Self {
        let mut this = Self {
            q_ptr: playlist_controller,
            m_playlist: playlist,
            m_listener: None,
            m_initialized: false,
            m_current_index: -1,
            m_current_item: PlaylistItem::default(),
            m_has_next: false,
            m_has_prev: false,
            m_repeat: PlaybackRepeat::None,
            m_random: false,
            m_media_stop_action: MediaStopAction::Continue,
            m_empty: true,
            m_count: 0,
            m_sort_key: SortKey::None,
            m_sort_order: SortOrder::Asc,
            sort_key_title_list: Vec::with_capacity(13),
            async_queue: VecDeque::new(),
        };
        this.fill_sort_key_title_list();
        this
    }

    /// Returns the owning controller handle (`Q_Q(PlaylistController)`).
    pub const fn q_func(&self) -> PlaylistControllerId {
        self.q_ptr
    }

    /// Queues a nullary function to run on the controller's object thread (`callAsync`).
    pub fn call_async<F>(&mut self, fun: F)
    where
        F: FnOnce() + 'static,
    {
        self.async_queue.push_back(QueuedCall::Plain(Box::new(fun)));
    }

    /// Queues a state-mutating callback to run on the controller's object thread.
    pub fn call_async_mut<F>(&mut self, fun: F)
    where
        F: FnOnce(&mut Self) + 'static,
    {
        self.async_queue.push_back(QueuedCall::Mut(Box::new(fun)));
    }

    /// Returns the number of pending queued callbacks.
    pub fn pending_async_count(&self) -> usize {
        self.async_queue.len()
    }

    /// Executes all currently queued callbacks in FIFO order and returns how many ran.
    pub fn drain_async(&mut self) -> usize {
        let batch = std::mem::take(&mut self.async_queue);
        let ran = batch.len();
        for task in batch {
            match task {
                QueuedCall::Plain(fun) => fun(),
                QueuedCall::Mut(fun) => fun(self),
            }
        }
        ran
    }

    /// Returns `sort_key_title_list` converted to `QVariantMap`-equivalent `VlcValue` maps.
    pub fn sort_key_title_variants(&self) -> Vec<HashMap<&'static str, VlcValue>> {
        self.sort_key_title_list
            .iter()
            .map(SortKeyTitleEntry::to_variant_map)
            .collect()
    }

    /// Looks up the localized display title for a `SortKey` in `sort_key_title_list`.
    pub fn find_sort_key_title(&self, key: SortKey) -> Option<&'static str> {
        self.sort_key_title_list
            .iter()
            .find(|entry| entry.criteria == key)
            .map(|entry| entry.text)
    }

    /// Updates `m_count` and `m_empty`, resetting `m_current_index` to `-1` if out of bounds.
    pub fn update_count(&mut self, count: usize) {
        self.m_count = count;
        self.m_empty = count == 0;
        if self.m_current_index >= 0 && (self.m_current_index as usize) >= count {
            self.m_current_index = -1;
            self.m_current_item = PlaylistItem::default();
        }
    }

    /// Sets `m_current_index`, accepting `-1` (no current item) or `0..m_count as isize`.
    pub fn set_current_index(&mut self, index: isize) -> VlcResult<()> {
        if index < -1 {
            return Err(VlcError::InvalidArg(format!(
                "current index {index} cannot be less than -1"
            )));
        }
        if index >= 0 && (index as usize) >= self.m_count {
            return Err(VlcError::InvalidArg(format!(
                "current index {index} out of bounds for count {}",
                self.m_count
            )));
        }
        self.m_current_index = index;
        if index == -1 {
            self.m_current_item = PlaylistItem::default();
        }
        Ok(())
    }

    /// Populates `sort_key_title_list` in the exact upstream order and spelling (`fillSortKeyTitleList`).
    fn fill_sort_key_title_list(&mut self) {
        self.sort_key_title_list.clear();
        let mut filler = |key: SortKey, text: &'static str| {
            self.sort_key_title_list.push(SortKeyTitleEntry::new(key, text));
        };

        filler(SortKey::Title, "Title");
        filler(SortKey::Duration, "Duration");
        filler(SortKey::Artist, "Artist");
        filler(SortKey::Album, "Album");
        filler(SortKey::AlbumArtist, "Album Artist");
        filler(SortKey::Genre, "Genre");
        filler(SortKey::Date, "Date");
        filler(SortKey::TrackNumber, "Track Number");
        filler(SortKey::DiscNumber, "Disc Number");
        filler(SortKey::Url, "URL");
        filler(SortKey::Rating, "Rating");
        filler(SortKey::FileSize, "File size");
        filler(SortKey::FileModified, "File modified");
    }
}

impl Drop for PlaylistControllerPrivate {
    fn drop(&mut self) {
        self.m_listener = None;
        self.m_playlist = None;
        self.async_queue.clear();
    }
}

impl fmt::Debug for PlaylistControllerPrivate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlaylistControllerPrivate")
            .field("q_ptr", &self.q_ptr)
            .field("m_playlist", &self.m_playlist)
            .field("m_listener", &self.m_listener)
            .field("m_initialized", &self.m_initialized)
            .field("m_current_index", &self.m_current_index)
            .field("m_current_item", &self.m_current_item)
            .field("m_has_next", &self.m_has_next)
            .field("m_has_prev", &self.m_has_prev)
            .field("m_repeat", &self.m_repeat)
            .field("m_random", &self.m_random)
            .field("m_media_stop_action", &self.m_media_stop_action)
            .field("m_empty", &self.m_empty)
            .field("m_count", &self.m_count)
            .field("m_sort_key", &self.m_sort_key)
            .field("m_sort_order", &self.m_sort_order)
            .field("sort_key_title_list", &self.sort_key_title_list)
            .field("pending_async_calls", &self.async_queue.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn test_initial_state_defaults() {
        let controller = PlaylistControllerId(42);
        let playlist = PlaylistHandle(7);
        let p = PlaylistControllerPrivate::new(controller, Some(playlist));

        assert_eq!(p.q_func(), controller);
        assert_eq!(p.m_playlist, Some(playlist));
        assert_eq!(p.m_listener, None);
        assert!(!p.m_initialized);
        assert_eq!(p.m_current_index, -1);
        assert!(!p.m_current_item.is_valid());
        assert_eq!(p.m_current_item.duration, VLC_TICK_INVALID);
        assert!(!p.m_has_next);
        assert!(!p.m_has_prev);
        assert_eq!(p.m_repeat, PlaybackRepeat::None);
        assert!(!p.m_random);
        assert_eq!(p.m_media_stop_action, MediaStopAction::Continue);
        assert!(p.m_empty);
        assert_eq!(p.m_count, 0);
        assert_eq!(p.m_sort_key, SortKey::None);
        assert_eq!(p.m_sort_order, SortOrder::Asc);
    }

    #[test]
    fn test_sort_key_title_list_exact_order_and_variants() {
        let p = PlaylistControllerPrivate::new(PlaylistControllerId(1), None);
        let expected = [
            (SortKey::Title, "Title"),
            (SortKey::Duration, "Duration"),
            (SortKey::Artist, "Artist"),
            (SortKey::Album, "Album"),
            (SortKey::AlbumArtist, "Album Artist"),
            (SortKey::Genre, "Genre"),
            (SortKey::Date, "Date"),
            (SortKey::TrackNumber, "Track Number"),
            (SortKey::DiscNumber, "Disc Number"),
            (SortKey::Url, "URL"),
            (SortKey::Rating, "Rating"),
            (SortKey::FileSize, "File size"),
            (SortKey::FileModified, "File modified"),
        ];

        assert_eq!(p.sort_key_title_list.len(), expected.len());
        for (entry, (exp_key, exp_text)) in p.sort_key_title_list.iter().zip(expected.iter()) {
            assert_eq!(entry.criteria, *exp_key);
            assert_eq!(entry.text, *exp_text);
            assert_eq!(p.find_sort_key_title(*exp_key), Some(*exp_text));
        }
        assert_eq!(p.find_sort_key_title(SortKey::None), None);

        let variants = p.sort_key_title_variants();
        assert_eq!(variants.len(), 13);
        assert_eq!(
            variants[4].get("criteria"),
            Some(&VlcValue::Int(SortKey::AlbumArtist as i64))
        );
        assert_eq!(
            variants[4].get("text"),
            Some(&VlcValue::String("Album Artist".to_owned()))
        );
        assert_eq!(
            variants[12].get("text"),
            Some(&VlcValue::String("File modified".to_owned()))
        );
    }

    #[test]
    fn test_call_async_fifo_dispatch() {
        let mut p = PlaylistControllerPrivate::new(PlaylistControllerId(10), Some(PlaylistHandle(99)));
        let log = Rc::new(RefCell::new(Vec::new()));

        let log1 = Rc::clone(&log);
        p.call_async(move || {
            log1.borrow_mut().push("first");
        });
        p.call_async_mut(|state| {
            state.m_initialized = true;
            state.m_random = true;
        });
        let log2 = Rc::clone(&log);
        p.call_async(move || {
            log2.borrow_mut().push("third");
        });

        assert_eq!(p.pending_async_count(), 3);
        let ran = p.drain_async();
        assert_eq!(ran, 3);
        assert_eq!(p.pending_async_count(), 0);
        assert_eq!(&*log.borrow(), &["first", "third"]);
        assert!(p.m_initialized);
        assert!(p.m_random);
    }

    #[test]
    fn test_enum_conversions_and_index_bounds() {
        assert_eq!(PlaybackRepeat::try_from(2), Ok(PlaybackRepeat::All));
        assert!(PlaybackRepeat::try_from(99).is_err());

        assert_eq!(SortKey::try_from(9), Ok(SortKey::Url));
        assert_eq!(SortKey::try_from(13), Ok(SortKey::None));
        assert!(SortKey::try_from(-1).is_err());

        assert_eq!(SortOrder::Asc.toggled(), SortOrder::Desc);
        assert_eq!(SortOrder::try_from(1), Ok(SortOrder::Desc));
        assert!(SortOrder::try_from(2).is_err());

        assert_eq!(MediaStopAction::try_from(1), Ok(MediaStopAction::Stop));
        assert!(MediaStopAction::try_from(3).is_err());

        let mut p = PlaylistControllerPrivate::new(PlaylistControllerId(2), None);
        assert!(p.set_current_index(0).is_err());
        assert!(p.set_current_index(-2).is_err());

        p.update_count(3);
        assert!(!p.m_empty);
        assert!(p.set_current_index(2).is_ok());
        p.m_current_item = PlaylistItem::new(1, "Track 1", "file:///track1.mp3", vlc_tick_from_sec(120));
        assert!(p.m_current_item.is_valid());

        p.update_count(2);
        assert_eq!(p.m_current_index, -1);
        assert!(!p.m_current_item.is_valid());
    }
}
