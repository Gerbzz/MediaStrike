//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/playlist/playlist_controller.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/playlist/playlist_controller.cpp` (with paired
//!   declarations from `playlist_controller.hpp` and `playlist_controller_p.hpp`)
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`) /
//!   GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//! - Copyright (C) 2019 VLC authors and VideoLAN

use std::cmp::Ordering;
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Playback repeat mode (`PlaylistController::PlaybackRepeat` / `vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum PlaybackRepeat {
    #[default]
    None = 0,
    Current = 1,
    All = 2,
}

impl PlaybackRepeat {
    /// Convert from raw VLC integer representation.
    pub const fn from_raw(value: i64) -> Self {
        match value {
            1 => Self::Current,
            2 => Self::All,
            _ => Self::None,
        }
    }

    /// Convert to raw VLC integer representation.
    pub const fn as_raw(self) -> i64 {
        self as i64
    }
}

/// Playback order (`vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum PlaybackOrder {
    #[default]
    Normal = 0,
    Random = 1,
}

impl PlaybackOrder {
    /// Convert from raw VLC integer representation.
    pub const fn from_raw(value: i64) -> Self {
        match value {
            1 => Self::Random,
            _ => Self::Normal,
        }
    }

    /// Convert to raw VLC integer representation.
    pub const fn as_raw(self) -> i64 {
        self as i64
    }
}

/// Playlist sort key (`PlaylistController::SortKey` / `vlc_playlist_sort_key`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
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

/// Playlist sort order (`PlaylistController::SortOrder` / `vlc_playlist_sort_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum SortOrder {
    #[default]
    Asc = 0,
    Desc = 1,
}

/// Action executed when media playback stops (`PlaylistController::MediaStopAction`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum MediaStopAction {
    #[default]
    Continue = 0,
    Stop = 1,
    Exit = 2,
}

/// Sort criterion (`struct vlc_playlist_sort_criterion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlaylistSortCriterion {
    pub key: SortKey,
    pub order: SortOrder,
}

impl PlaylistSortCriterion {
    /// Create a new sort criterion.
    pub const fn new(key: SortKey, order: SortOrder) -> Self {
        Self { key, order }
    }
}

/// Entry in `PlaylistController::getSortKeyTitleList()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SortKeyTitleEntry {
    pub criteria: SortKey,
    pub text: &'static str,
}

/// Static table matching `PlaylistControllerPrivate::fillSortKeyTitleList()`.
pub const SORT_KEY_TITLE_LIST: [SortKeyTitleEntry; 13] = [
    SortKeyTitleEntry {
        criteria: SortKey::Title,
        text: "Title",
    },
    SortKeyTitleEntry {
        criteria: SortKey::Duration,
        text: "Duration",
    },
    SortKeyTitleEntry {
        criteria: SortKey::Artist,
        text: "Artist",
    },
    SortKeyTitleEntry {
        criteria: SortKey::Album,
        text: "Album",
    },
    SortKeyTitleEntry {
        criteria: SortKey::AlbumArtist,
        text: "Album Artist",
    },
    SortKeyTitleEntry {
        criteria: SortKey::Genre,
        text: "Genre",
    },
    SortKeyTitleEntry {
        criteria: SortKey::Date,
        text: "Date",
    },
    SortKeyTitleEntry {
        criteria: SortKey::TrackNumber,
        text: "Track Number",
    },
    SortKeyTitleEntry {
        criteria: SortKey::DiscNumber,
        text: "Disc Number",
    },
    SortKeyTitleEntry {
        criteria: SortKey::Url,
        text: "URL",
    },
    SortKeyTitleEntry {
        criteria: SortKey::Rating,
        text: "Rating",
    },
    SortKeyTitleEntry {
        criteria: SortKey::FileSize,
        text: "File size",
    },
    SortKeyTitleEntry {
        criteria: SortKey::FileModified,
        text: "File modified",
    },
];

/// Media descriptor (`vlc::playlist::Media` / `input_item_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Media {
    pub uri: String,
    pub name: String,
    pub options: Vec<String>,
    pub meta: VlcMeta,
    pub duration: VlcTick,
    pub track_number: i64,
    pub disc_number: i64,
    pub rating: i64,
    pub file_size: u64,
    pub file_modified: i64,
}

impl Media {
    /// Create a media item with a URI and display name.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            options: Vec::new(),
            meta: VlcMeta::new(),
            duration: VLC_TICK_INVALID,
            track_number: 0,
            disc_number: 0,
            rating: 0,
            file_size: 0,
            file_modified: 0,
        }
    }

    /// Create a media item with options (matching `Media::setMediaOptions`).
    pub fn with_options(
        uri: impl Into<String>,
        name: impl Into<String>,
        options: Vec<String>,
    ) -> Self {
        let mut media = Self::new(uri, name);
        media.set_media_options(options);
        media
    }

    /// Unescape colon-escaped options and attach them to the media item.
    pub fn set_media_options(&mut self, options: Vec<String>) {
        self.options = options
            .into_iter()
            .map(|opt| colon_unescape(&opt))
            .collect();
    }

    /// Returns `true` when this media holds a valid non-empty URI.
    pub fn is_valid(&self) -> bool {
        !self.uri.is_empty()
    }

    /// Resolve effective title (metadata `"title"`, falling back to `name` then `uri`).
    pub fn effective_title(&self) -> &str {
        self.meta
            .get("title")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if !self.name.is_empty() {
                    self.name.as_str()
                } else {
                    self.uri.as_str()
                }
            })
    }
}

/// Playlist item wrapper (`vlc::playlist::PlaylistItem` / `vlc_playlist_item_t`).
///
/// Mirrors the Qt `PlaylistItem` cached snapshot so UI consumers can inspect
/// item properties without locking the core playlist.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlaylistItem {
    pub id: u64,
    pub media: Media,
    pub selected: bool,
    pub preparsed: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork: String,
    pub duration: VlcTick,
    pub url: String,
}

impl PlaylistItem {
    /// Construct a `PlaylistItem` with a unique item id and synchronized cached fields.
    pub fn new(id: u64, media: Media) -> Self {
        let mut item = Self {
            id,
            media,
            selected: false,
            preparsed: false,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            artwork: String::new(),
            duration: VLC_TICK_INVALID,
            url: String::new(),
        };
        item.sync();
        item
    }

    /// Synchronize cached UI metadata fields from `self.media`.
    pub fn sync(&mut self) {
        self.title = self.media.effective_title().to_string();
        self.artist = self.media.meta.get("artist").unwrap_or("").to_string();
        self.album = self.media.meta.get("album").unwrap_or("").to_string();
        self.artwork = self.media.meta.get("artwork_url").unwrap_or("").to_string();
        self.duration = self.media.duration;
        self.url = self.media.uri.clone();
    }

    /// Returns `true` if the item wraps a valid playlist entry.
    pub fn is_valid(&self) -> bool {
        self.id != 0 && self.media.is_valid()
    }

    /// Return the underlying media input item.
    pub fn input_item(&self) -> &Media {
        &self.media
    }
}

/// Input variant accepted by `to_media_list` (mirrors `QVariantList` entries).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MediaSource {
    Url(String),
    Text(String),
    InputItem(Media),
    PlaylistItem(PlaylistItem),
    Invalid,
}

/// Unescape VLC colon escapes (`\:`) used in media options.
fn colon_unescape(option: &str) -> String {
    let mut out = String::with_capacity(option.len());
    let mut chars = option.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&':') {
            chars.next();
            out.push(':');
        } else {
            out.push(c);
        }
    }
    out
}

/// Extract URI scheme if valid per RFC 3986 (`ALPHA *( ALPHA / DIGIT / "+" / "-" / "." ) ":"`).
fn extract_uri_scheme(input: &str) -> Option<&str> {
    let colon_pos = input.find(':')?;
    let scheme = &input[..colon_pos];
    let mut bytes = scheme.bytes();
    let first = bytes.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    if bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.')) {
        Some(scheme)
    } else {
        None
    }
}

/// Check if an input string looks like a Windows drive path (`C:\...` or `C:/...`).
fn is_windows_drive_path(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

fn percent_encode_uri_path(input: &str, preserve_drive_colon: bool) -> String {
    let mut out = String::with_capacity(input.len());
    for (idx, byte) in input.bytes().enumerate() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/')
            || (preserve_drive_colon && idx == 1 && byte == b':');
        if keep {
            out.push(byte as char);
        } else {
            out.push('%');
            let hi = (byte >> 4) & 0x0f;
            let lo = byte & 0x0f;
            out.push(char::from_digit(hi as u32, 16).unwrap().to_ascii_uppercase());
            out.push(char::from_digit(lo as u32, 16).unwrap().to_ascii_uppercase());
        }
    }
    out
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = (bytes[i + 1] as char).to_digit(16)?;
            let lo = (bytes[i + 2] as char).to_digit(16)?;
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Convert a filesystem path to a `file://` URI (mirrors `vlc_path2uri`).
pub fn vlc_path_to_uri(path: &str) -> Option<String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(unc_rest) = trimmed.strip_prefix("\\\\") {
        let normalized = unc_rest.replace('\\', "/");
        if normalized.is_empty() {
            return None;
        }
        return Some(format!(
            "file://{}",
            percent_encode_uri_path(&normalized, false)
        ));
    }

    let slash_path = trimmed.replace('\\', "/");
    if is_windows_drive_path(&slash_path) {
        let encoded = percent_encode_uri_path(&slash_path, true);
        return Some(format!("file:///{encoded}"));
    }

    if slash_path.starts_with('/') {
        let encoded = percent_encode_uri_path(&slash_path, false);
        return Some(format!("file://{encoded}"));
    }

    let abs = std::env::current_dir().ok()?.join(trimmed);
    let abs_str = abs.to_string_lossy().replace('\\', "/");
    if is_windows_drive_path(&abs_str) {
        let encoded = percent_encode_uri_path(&abs_str, true);
        Some(format!("file:///{encoded}"))
    } else if abs_str.starts_with('/') {
        let encoded = percent_encode_uri_path(&abs_str, false);
        Some(format!("file://{encoded}"))
    } else {
        let encoded = percent_encode_uri_path(&abs_str, false);
        Some(format!("file:///{encoded}"))
    }
}

/// Convert a `file://` URI back into a local filesystem path (mirrors `vlc_uri2path`).
pub fn vlc_uri_to_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let without_query = rest.split(['?', '#']).next().unwrap_or(rest);
    let decoded = percent_decode(without_query)?;

    if let Some(after_slash) = decoded.strip_prefix('/') {
        if is_windows_drive_path(after_slash) {
            return Some(after_slash.to_string());
        }
        return Some(decoded);
    }

    if decoded.is_empty() {
        return None;
    }

    // UNC host/share form: file://server/share/file -> \\server\share\file
    Some(format!("\\\\{}", decoded.replace('/', "\\")))
}

/// Extract the filename component from an MRL/URI (akin to `QUrl::fileName()`).
fn uri_file_name(uri: &str) -> String {
    let no_frag = uri.split('#').next().unwrap_or(uri);
    let no_query = no_frag.split('?').next().unwrap_or(no_frag);
    let path_part = if let Some(scheme) = extract_uri_scheme(no_query) {
        let after_scheme = &no_query[scheme.len() + 1..];
        if let Some(after_slashes) = after_scheme.strip_prefix("//") {
            match after_slashes.find('/') {
                Some(idx) => &after_slashes[idx + 1..],
                None => "",
            }
        } else {
            after_scheme
        }
    } else {
        no_query
    };

    let trimmed = path_part.trim_end_matches('/');
    let raw_name = trimmed.rsplit('/').next().unwrap_or("");
    percent_decode(raw_name).unwrap_or_else(|| raw_name.to_string())
}

/// Convert mixed QVariant-like sources into validated `Media` objects.
///
/// Mirrors `vlc::playlist::toMediaList(const QVariantList &sources)` in
/// `modules/gui/qt/playlist/playlist_controller.cpp`.
pub fn to_media_list(sources: &[MediaSource]) -> Vec<Media> {
    let mut media_list = Vec::with_capacity(sources.len());

    for source in sources {
        let media = match source {
            MediaSource::Text(raw_text) => {
                let input = raw_text.trim();
                if input.is_empty() {
                    Media::default()
                } else {
                    let mut mrl = input.to_string();
                    let scheme_missing = if is_windows_drive_path(input) {
                        true
                    } else {
                        extract_uri_scheme(input).is_none()
                    };

                    if scheme_missing {
                        match vlc_path_to_uri(input) {
                            Some(converted) => mrl = converted,
                            None => mrl.clear(),
                        }
                    }

                    if mrl.is_empty() || extract_uri_scheme(&mrl).is_none() {
                        Media::default()
                    } else {
                        let name = uri_file_name(&mrl);
                        Media::new(mrl, name)
                    }
                }
            }
            MediaSource::Url(url) => {
                let mrl = url.trim();
                if mrl.is_empty() || extract_uri_scheme(mrl).is_none() {
                    Media::default()
                } else {
                    let name = uri_file_name(mrl);
                    Media::new(mrl, name)
                }
            }
            MediaSource::InputItem(item) => item.clone(),
            MediaSource::PlaylistItem(item) => item.media.clone(),
            MediaSource::Invalid => Media::default(),
        };

        if media.is_valid() {
            media_list.push(media);
        }
    }

    media_list
}

/// Events emitted by `PlaylistController` (mirrors Qt signals in `playlist_controller.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub enum PlaylistEvent {
    CurrentItemChanged,
    HasNextChanged(bool),
    HasPrevChanged(bool),
    RandomChanged(bool),
    MediaStopActionChanged(MediaStopAction),
    RepeatModeChanged(PlaybackRepeat),
    IsEmptyChanged(bool),
    CountChanged(usize),
    SortKeyChanged,
    SortOrderChanged,
    CurrentIndexChanged(isize),
    ItemsReset(Vec<PlaylistItem>),
    ItemsAdded {
        index: usize,
        items: Vec<PlaylistItem>,
    },
    ItemsMoved {
        index: usize,
        count: usize,
        target: usize,
    },
    ItemsRemoved {
        index: usize,
        count: usize,
    },
    ItemsUpdated {
        index: usize,
        items: Vec<PlaylistItem>,
    },
    InitializedChanged,
    ExploreRequested(PathBuf),
}

/// Async UI-thread callback notification queued by core playlist callbacks.
#[derive(Debug, Clone)]
enum AsyncPlaylistNotification {
    ItemsReset {
        playlist_id: u64,
        items: Vec<PlaylistItem>,
        total_count: usize,
    },
    ItemsAdded {
        playlist_id: u64,
        index: usize,
        items: Vec<PlaylistItem>,
        total_count: usize,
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
        total_count: usize,
    },
    ItemsUpdated {
        playlist_id: u64,
        index: usize,
        items: Vec<PlaylistItem>,
    },
    PlaybackRepeatChanged {
        playlist_id: u64,
        repeat: PlaybackRepeat,
    },
    PlaybackOrderChanged {
        playlist_id: u64,
        order: PlaybackOrder,
    },
    CurrentIndexChanged {
        playlist_id: u64,
        index: isize,
        item: PlaylistItem,
    },
    HasPrevChanged {
        playlist_id: u64,
        has_prev: bool,
    },
    HasNextChanged {
        playlist_id: u64,
        has_next: bool,
    },
    MediaStoppedActionChanged {
        playlist_id: u64,
        action: MediaStopAction,
    },
    Initialized,
}

type ListenerQueue = Arc<Mutex<VecDeque<AsyncPlaylistNotification>>>;

struct RegisteredListener {
    id: u64,
    playlist_id: u64,
    queue: ListenerQueue,
}

/// Core thread-safe playlist model (`vlc_playlist_t` + associated `vlc_player_t` state).
#[derive(Debug)]
pub struct VlcPlaylist {
    id: u64,
    items: Vec<PlaylistItem>,
    current_index: isize,
    repeat: PlaybackRepeat,
    order: PlaybackOrder,
    media_stop_action: MediaStopAction,
    has_prev: bool,
    has_next: bool,
    player_started: bool,
    player_paused: bool,
    player_time: VlcTick,
    player_pos: f32,
    next_item_id: u64,
    next_listener_id: u64,
    rng_state: u64,
    config_ints: HashMap<String, i64>,
    listeners: Vec<RegisteredListener>,
}

impl std::fmt::Debug for RegisteredListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RegisteredListener")
            .field("id", &self.id)
            .field("playlist_id", &self.playlist_id)
            .finish()
    }
}

impl Default for VlcPlaylist {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPlaylist {
    /// Create a new empty `VlcPlaylist` instance.
    pub fn new() -> Self {
        Self {
            id: 1,
            items: Vec::new(),
            current_index: -1,
            repeat: PlaybackRepeat::None,
            order: PlaybackOrder::Normal,
            media_stop_action: MediaStopAction::Continue,
            has_prev: false,
            has_next: false,
            player_started: false,
            player_paused: false,
            player_time: VLC_TICK_INVALID,
            player_pos: 0.0,
            next_item_id: 1,
            next_listener_id: 1,
            rng_state: 0x9E37_79B9_7F4A_7C15,
            config_ints: HashMap::new(),
            listeners: Vec::new(),
        }
    }

    /// Unique identifier for this playlist instance.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Number of items in the playlist (`vlc_playlist_Count`).
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Get item at `index` (`vlc_playlist_Get`).
    pub fn get(&self, index: usize) -> Option<&PlaylistItem> {
        self.items.get(index)
    }

    /// Get all items currently stored in the playlist.
    pub fn items(&self) -> &[PlaylistItem] {
        &self.items
    }

    /// Get current item index (`-1` if none).
    pub fn current_index(&self) -> isize {
        self.current_index
    }

    /// Whether the underlying player is started (`vlc_player_IsStarted`).
    pub fn is_player_started(&self) -> bool {
        self.player_started
    }

    /// Whether the underlying player is paused.
    pub fn is_player_paused(&self) -> bool {
        self.player_paused
    }

    /// Current playback time (`vlc_player_GetTime`).
    pub fn player_time(&self) -> VlcTick {
        self.player_time
    }

    /// Set playback time for player simulation/testing.
    pub fn set_player_time(&mut self, time: VlcTick) {
        self.player_time = time;
    }

    /// Current normalized position `[0.0, 1.0]`.
    pub fn player_pos(&self) -> f32 {
        self.player_pos
    }

    /// Read persisted integer config value (`config_GetInt`).
    pub fn config_get_int(&self, key: &str) -> Option<i64> {
        self.config_ints.get(key).copied()
    }

    /// Persist integer config value (`config_PutInt`).
    pub fn config_put_int(&mut self, key: &str, value: i64) {
        self.config_ints.insert(key.to_string(), value);
    }

    fn compute_has_prev_next(&self) -> (bool, bool) {
        let len = self.items.len();
        if len == 0 {
            return (false, false);
        }
        if self.repeat == PlaybackRepeat::All {
            return (true, true);
        }
        if self.order == PlaybackOrder::Random {
            return (len > 1, len > 1 || self.current_index < 0);
        }
        if self.current_index < 0 {
            return (false, true);
        }
        let idx = self.current_index as usize;
        (idx > 0, idx + 1 < len)
    }

    fn notify_all(&self, event: AsyncPlaylistNotification) {
        for listener in &self.listeners {
            if let Ok(mut queue) = listener.queue.lock() {
                queue.push_back(event.clone());
            }
        }
    }

    fn update_prev_next(&mut self) {
        let (new_prev, new_next) = self.compute_has_prev_next();
        if new_prev != self.has_prev {
            self.has_prev = new_prev;
            self.notify_all(AsyncPlaylistNotification::HasPrevChanged {
                playlist_id: self.id,
                has_prev: new_prev,
            });
        }
        if new_next != self.has_next {
            self.has_next = new_next;
            self.notify_all(AsyncPlaylistNotification::HasNextChanged {
                playlist_id: self.id,
                has_next: new_next,
            });
        }
    }

    fn set_current_index_internal(&mut self, index: isize) {
        if self.current_index != index {
            self.current_index = index;
            let item = if index >= 0 {
                self.items.get(index as usize).cloned().unwrap_or_default()
            } else {
                PlaylistItem::default()
            };
            self.notify_all(AsyncPlaylistNotification::CurrentIndexChanged {
                playlist_id: self.id,
                index,
                item,
            });
        }
        self.update_prev_next();
    }

    fn add_listener(&mut self, queue: ListenerQueue, notify_current_state: bool) -> u64 {
        let listener_id = self.next_listener_id;
        self.next_listener_id += 1;

        let listener = RegisteredListener {
            id: listener_id,
            playlist_id: self.id,
            queue: Arc::clone(&queue),
        };

        if notify_current_state {
            let current_item = if self.current_index >= 0 {
                self.items
                    .get(self.current_index as usize)
                    .cloned()
                    .unwrap_or_default()
            } else {
                PlaylistItem::default()
            };

            if let Ok(mut q) = listener.queue.lock() {
                q.push_back(AsyncPlaylistNotification::ItemsReset {
                    playlist_id: self.id,
                    items: self.items.clone(),
                    total_count: self.items.len(),
                });
                q.push_back(AsyncPlaylistNotification::PlaybackRepeatChanged {
                    playlist_id: self.id,
                    repeat: self.repeat,
                });
                q.push_back(AsyncPlaylistNotification::PlaybackOrderChanged {
                    playlist_id: self.id,
                    order: self.order,
                });
                q.push_back(AsyncPlaylistNotification::CurrentIndexChanged {
                    playlist_id: self.id,
                    index: self.current_index,
                    item: current_item,
                });
                q.push_back(AsyncPlaylistNotification::HasPrevChanged {
                    playlist_id: self.id,
                    has_prev: self.has_prev,
                });
                q.push_back(AsyncPlaylistNotification::HasNextChanged {
                    playlist_id: self.id,
                    has_next: self.has_next,
                });
                q.push_back(AsyncPlaylistNotification::MediaStoppedActionChanged {
                    playlist_id: self.id,
                    action: self.media_stop_action,
                });
            }
        }

        self.listeners.push(listener);
        listener_id
    }

    fn remove_listener(&mut self, listener_id: u64) {
        self.listeners.retain(|l| l.id != listener_id);
    }

    /// Append media items (`vlc_playlist_Append`).
    pub fn append(&mut self, media: &[Media]) -> VlcResult<()> {
        let index = self.items.len();
        self.request_insert(index, media)
    }

    /// Insert media items at `index` (`vlc_playlist_RequestInsert`).
    pub fn request_insert(&mut self, index: usize, media: &[Media]) -> VlcResult<()> {
        if media.is_empty() {
            return Ok(());
        }
        let clamped_index = index.min(self.items.len());
        let mut added = Vec::with_capacity(media.len());
        for m in media {
            let item_id = self.next_item_id;
            self.next_item_id += 1;
            added.push(PlaylistItem::new(item_id, m.clone()));
        }

        self.items
            .splice(clamped_index..clamped_index, added.clone());

        if self.current_index >= 0 && (self.current_index as usize) >= clamped_index {
            let new_idx = self.current_index + added.len() as isize;
            self.current_index = new_idx;
            let item = self.items.get(new_idx as usize).cloned().unwrap_or_default();
            self.notify_all(AsyncPlaylistNotification::CurrentIndexChanged {
                playlist_id: self.id,
                index: new_idx,
                item,
            });
        }

        self.notify_all(AsyncPlaylistNotification::ItemsAdded {
            playlist_id: self.id,
            index: clamped_index,
            items: added,
            total_count: self.items.len(),
        });
        self.update_prev_next();
        Ok(())
    }

    fn resolve_item_index(&self, item_id: u64, hint: usize) -> Option<usize> {
        if self.items.get(hint).is_some_and(|it| it.id == item_id) {
            return Some(hint);
        }
        self.items.iter().position(|it| it.id == item_id)
    }

    /// Move items to `target` (`vlc_playlist_RequestMove`).
    pub fn request_move(
        &mut self,
        items: &[PlaylistItem],
        target: usize,
        index_hint: isize,
    ) -> VlcResult<()> {
        if items.is_empty() || self.items.is_empty() {
            return Ok(());
        }

        let mut indices = Vec::with_capacity(items.len());
        let base_hint = if index_hint >= 0 {
            index_hint as usize
        } else {
            0
        };
        for (offset, item) in items.iter().enumerate() {
            if let Some(pos) = self.resolve_item_index(item.id, base_hint + offset) {
                if !indices.contains(&pos) {
                    indices.push(pos);
                }
            }
        }
        if indices.is_empty() {
            return Ok(());
        }
        indices.sort_unstable();

        // Contiguous block move following VLC's slice semantics
        let first_idx = indices[0];
        let count = indices.len();
        let current_item_id = if self.current_index >= 0 {
            self.items.get(self.current_index as usize).map(|it| it.id)
        } else {
            None
        };

        let mut moved = Vec::with_capacity(count);
        for &idx in indices.iter().rev() {
            moved.push(self.items.remove(idx));
        }
        moved.reverse();

        let clamped_target = target.min(self.items.len());
        self.items.splice(clamped_target..clamped_target, moved);

        self.notify_all(AsyncPlaylistNotification::ItemsMoved {
            playlist_id: self.id,
            index: first_idx,
            count,
            target: clamped_target,
        });

        if let Some(cur_id) = current_item_id {
            if let Some(new_cur) = self.items.iter().position(|it| it.id == cur_id) {
                self.set_current_index_internal(new_cur as isize);
            } else {
                self.update_prev_next();
            }
        } else {
            self.update_prev_next();
        }
        Ok(())
    }

    /// Remove items (`vlc_playlist_RequestRemove`).
    pub fn request_remove(&mut self, items: &[PlaylistItem], index_hint: isize) -> VlcResult<()> {
        if items.is_empty() || self.items.is_empty() {
            return Ok(());
        }

        let mut indices = Vec::with_capacity(items.len());
        let base_hint = if index_hint >= 0 {
            index_hint as usize
        } else {
            0
        };
        for (offset, item) in items.iter().enumerate() {
            if let Some(pos) = self.resolve_item_index(item.id, base_hint + offset) {
                if !indices.contains(&pos) {
                    indices.push(pos);
                }
            }
        }
        if indices.is_empty() {
            return Ok(());
        }
        indices.sort_unstable();

        let current_item_id = if self.current_index >= 0 {
            self.items.get(self.current_index as usize).map(|it| it.id)
        } else {
            None
        };

        // Group contiguous ranges from back to front so indices stay valid.
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        for &idx in &indices {
            if let Some(last) = ranges.last_mut() {
                if last.0 + last.1 == idx {
                    last.1 += 1;
                    continue;
                }
            }
            ranges.push((idx, 1));
        }

        for &(start, count) in ranges.iter().rev() {
            self.items.drain(start..start + count);
            self.notify_all(AsyncPlaylistNotification::ItemsRemoved {
                playlist_id: self.id,
                index: start,
                count,
                total_count: self.items.len(),
            });
        }

        let next_current = current_item_id
            .and_then(|cid| self.items.iter().position(|it| it.id == cid))
            .map(|pos| pos as isize)
            .unwrap_or(-1);
        self.set_current_index_internal(next_current);
        Ok(())
    }

    /// Update an item's media metadata and emit `on_items_updated`.
    pub fn update_item(&mut self, index: usize, media: Media) -> VlcResult<()> {
        let item = self
            .items
            .get_mut(index)
            .ok_or_else(|| VlcError::InvalidArg(format!("playlist index {index} out of range")))?;
        item.media = media;
        item.preparsed = true;
        item.sync();
        let updated = item.clone();
        self.notify_all(AsyncPlaylistNotification::ItemsUpdated {
            playlist_id: self.id,
            index,
            items: vec![updated],
        });
        Ok(())
    }

    /// Clear all items (`vlc_playlist_Clear`).
    pub fn clear(&mut self) {
        self.items.clear();
        self.player_started = false;
        self.player_paused = false;
        self.player_time = VLC_TICK_INVALID;
        self.player_pos = 0.0;
        self.current_index = -1;
        self.notify_all(AsyncPlaylistNotification::ItemsReset {
            playlist_id: self.id,
            items: Vec::new(),
            total_count: 0,
        });
        self.notify_all(AsyncPlaylistNotification::CurrentIndexChanged {
            playlist_id: self.id,
            index: -1,
            item: PlaylistItem::default(),
        });
        self.update_prev_next();
    }

    /// Shuffle items (`vlc_playlist_Shuffle`).
    pub fn shuffle(&mut self) {
        if self.items.len() <= 1 {
            return;
        }
        let current_item_id = if self.current_index >= 0 {
            self.items.get(self.current_index as usize).map(|it| it.id)
        } else {
            None
        };

        for i in (1..self.items.len()).rev() {
            // xorshift64*
            let mut x = self.rng_state;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.rng_state = x;
            let j = ((x.wrapping_mul(0x2545_F491_4F6C_DD1D)) as usize) % (i + 1);
            self.items.swap(i, j);
        }

        self.notify_all(AsyncPlaylistNotification::ItemsReset {
            playlist_id: self.id,
            items: self.items.clone(),
            total_count: self.items.len(),
        });

        let new_index = current_item_id
            .and_then(|cid| self.items.iter().position(|it| it.id == cid))
            .map(|p| p as isize)
            .unwrap_or(-1);
        self.set_current_index_internal(new_index);
    }

    /// Sort items using VLC sort criteria (`vlc_playlist_Sort`).
    pub fn sort(&mut self, criteria: &[PlaylistSortCriterion]) {
        if criteria.is_empty() || self.items.len() <= 1 {
            return;
        }

        let current_item_id = if self.current_index >= 0 {
            self.items.get(self.current_index as usize).map(|it| it.id)
        } else {
            None
        };

        self.items.sort_by(|a, b| {
            for crit in criteria {
                let ord = compare_items_by_key(a, b, crit.key);
                let directed = match crit.order {
                    SortOrder::Asc => ord,
                    SortOrder::Desc => ord.reverse(),
                };
                if directed != Ordering::Equal {
                    return directed;
                }
            }
            Ordering::Equal
        });

        self.notify_all(AsyncPlaylistNotification::ItemsReset {
            playlist_id: self.id,
            items: self.items.clone(),
            total_count: self.items.len(),
        });

        let new_index = current_item_id
            .and_then(|cid| self.items.iter().position(|it| it.id == cid))
            .map(|p| p as isize)
            .unwrap_or(-1);
        self.set_current_index_internal(new_index);
    }

    /// Set current item index (`vlc_playlist_GoTo`).
    pub fn go_to(&mut self, index: isize) -> VlcResult<()> {
        if index < -1 || (index >= 0 && (index as usize) >= self.items.len()) {
            return Err(VlcError::InvalidArg(format!(
                "invalid playlist index {index}"
            )));
        }
        self.set_current_index_internal(index);
        Ok(())
    }

    /// Start playback (`vlc_playlist_Start`).
    pub fn start(&mut self) -> VlcResult<()> {
        if self.items.is_empty() {
            return Err(VlcError::Generic("playlist is empty".to_string()));
        }
        if self.current_index < 0 {
            self.set_current_index_internal(0);
        }
        self.player_started = true;
        self.player_paused = false;
        Ok(())
    }

    /// Pause playback (`vlc_playlist_Pause`).
    pub fn pause(&mut self) {
        if self.player_started {
            self.player_paused = true;
        }
    }

    /// Toggle pause (`vlc_player_TogglePause`).
    pub fn toggle_pause(&mut self) {
        if self.player_started {
            self.player_paused = !self.player_paused;
        }
    }

    /// Stop playback (`vlc_playlist_Stop`).
    pub fn stop(&mut self) {
        self.player_started = false;
        self.player_paused = false;
        self.player_time = VLC_TICK_INVALID;
        self.player_pos = 0.0;
    }

    /// Jump to normalized position (`vlc_player_JumpPos`).
    pub fn jump_pos(&mut self, pos: f32) {
        self.player_pos = pos.clamp(0.0, 1.0);
        if pos <= 0.0 {
            self.player_time = VLC_TICK_0;
        }
    }

    /// Advance to next item (`vlc_playlist_Next`).
    pub fn next(&mut self) -> VlcResult<()> {
        let len = self.items.len();
        if len == 0 {
            return Err(VlcError::Generic("playlist is empty".to_string()));
        }
        if self.current_index < 0 {
            self.set_current_index_internal(0);
            return Ok(());
        }
        let next_idx = self.current_index as usize + 1;
        if next_idx < len {
            self.set_current_index_internal(next_idx as isize);
            Ok(())
        } else if self.repeat == PlaybackRepeat::All {
            self.set_current_index_internal(0);
            Ok(())
        } else {
            Err(VlcError::Eof)
        }
    }

    /// Move to previous item (`vlc_playlist_Prev`).
    pub fn prev(&mut self) -> VlcResult<()> {
        let len = self.items.len();
        if len == 0 {
            return Err(VlcError::Generic("playlist is empty".to_string()));
        }
        if self.current_index > 0 {
            self.set_current_index_internal(self.current_index - 1);
            Ok(())
        } else if self.repeat == PlaybackRepeat::All {
            self.set_current_index_internal((len - 1) as isize);
            Ok(())
        } else {
            Err(VlcError::Eof)
        }
    }

    /// Get current playback repeat mode (`vlc_playlist_GetPlaybackRepeat`).
    pub fn playback_repeat(&self) -> PlaybackRepeat {
        self.repeat
    }

    /// Set playback repeat mode (`vlc_playlist_SetPlaybackRepeat`).
    pub fn set_playback_repeat(&mut self, repeat: PlaybackRepeat) {
        if self.repeat != repeat {
            self.repeat = repeat;
            self.notify_all(AsyncPlaylistNotification::PlaybackRepeatChanged {
                playlist_id: self.id,
                repeat,
            });
            self.update_prev_next();
        }
    }

    /// Get current playback order (`vlc_playlist_GetPlaybackOrder`).
    pub fn playback_order(&self) -> PlaybackOrder {
        self.order
    }

    /// Set playback order (`vlc_playlist_SetPlaybackOrder`).
    pub fn set_playback_order(&mut self, order: PlaybackOrder) {
        if self.order != order {
            self.order = order;
            self.notify_all(AsyncPlaylistNotification::PlaybackOrderChanged {
                playlist_id: self.id,
                order,
            });
            self.update_prev_next();
        }
    }

    /// Get media stopped action (`vlc_playlist_GetMediaStoppedAction`).
    pub fn media_stopped_action(&self) -> MediaStopAction {
        self.media_stop_action
    }

    /// Set media stopped action (`vlc_playlist_SetMediaStoppedAction`).
    pub fn set_media_stopped_action(&mut self, action: MediaStopAction) {
        if self.media_stop_action != action {
            self.media_stop_action = action;
            self.notify_all(AsyncPlaylistNotification::MediaStoppedActionChanged {
                playlist_id: self.id,
                action,
            });
        }
    }

    /// Format playlist contents as M3U8 (`vlc_playlist_Export(..., "export-m3u8")`).
    pub fn export_m3u8_string(&self) -> String {
        let mut out = String::from("#EXTM3U\n");
        for item in &self.items {
            let secs = if item.duration > VLC_TICK_INVALID {
                sec_from_vlc_tick(item.duration)
            } else {
                -1
            };
            out.push_str(&format!("#EXTINF:{},{}\n", secs, item.title));
            out.push_str(&item.url);
            out.push('\n');
        }
        out
    }

    /// Write playlist as M3U8 file (`vlc_playlist_Export`).
    pub fn export_m3u8(&self, file_name: &str) -> VlcResult<()> {
        let content = self.export_m3u8_string();
        fs::write(file_name, content).map_err(|e| VlcError::Io(e.to_string()))
    }
}

fn compare_items_by_key(a: &PlaylistItem, b: &PlaylistItem, key: SortKey) -> Ordering {
    match key {
        SortKey::Title => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
        SortKey::Duration => a.duration.cmp(&b.duration),
        SortKey::Artist => a.artist.to_lowercase().cmp(&b.artist.to_lowercase()),
        SortKey::Album => a.album.to_lowercase().cmp(&b.album.to_lowercase()),
        SortKey::AlbumArtist => a
            .media
            .meta
            .get("album_artist")
            .unwrap_or("")
            .to_lowercase()
            .cmp(
                &b.media
                    .meta
                    .get("album_artist")
                    .unwrap_or("")
                    .to_lowercase(),
            ),
        SortKey::Genre => a
            .media
            .meta
            .get("genre")
            .unwrap_or("")
            .to_lowercase()
            .cmp(&b.media.meta.get("genre").unwrap_or("").to_lowercase()),
        SortKey::Date => a
            .media
            .meta
            .get("date")
            .unwrap_or("")
            .cmp(b.media.meta.get("date").unwrap_or("")),
        SortKey::TrackNumber => a.media.track_number.cmp(&b.media.track_number),
        SortKey::DiscNumber => a.media.disc_number.cmp(&b.media.disc_number),
        SortKey::Url => a.url.cmp(&b.url),
        SortKey::Rating => a.media.rating.cmp(&b.media.rating),
        SortKey::FileSize => a.media.file_size.cmp(&b.media.file_size),
        SortKey::FileModified => a.media.file_modified.cmp(&b.media.file_modified),
        SortKey::None => Ordering::Equal,
    }
}

/// Private state of `PlaylistController` (`vlc::playlist::PlaylistControllerPrivate`).
struct PlaylistControllerPrivate {
    playlist_id: u64,
    listener_id: Option<u64>,
    async_queue: ListenerQueue,

    initialized: bool,
    current_index: isize,
    current_item: PlaylistItem,
    has_next: bool,
    has_prev: bool,
    repeat: PlaybackRepeat,
    random: bool,
    media_stop_action: MediaStopAction,
    empty: bool,
    count: usize,
    sort_key: SortKey,
    sort_order: SortOrder,
}

impl PlaylistControllerPrivate {
    fn new(playlist_id: u64) -> Self {
        Self {
            playlist_id,
            listener_id: None,
            async_queue: Arc::new(Mutex::new(VecDeque::new())),
            initialized: false,
            current_index: -1,
            current_item: PlaylistItem::default(),
            has_next: false,
            has_prev: false,
            repeat: PlaybackRepeat::None,
            random: false,
            media_stop_action: MediaStopAction::Continue,
            empty: true,
            count: 0,
            sort_key: SortKey::None,
            sort_order: SortOrder::Asc,
        }
    }
}

/// Qt-style playlist controller (`vlc::playlist::PlaylistController`).
///
/// Bridges `VlcPlaylist` thread-safe core operations with asynchronous UI state
/// updates and signal events.
pub struct PlaylistController {
    playlist: Arc<Mutex<VlcPlaylist>>,
    d: PlaylistControllerPrivate,
    pending_events: Vec<PlaylistEvent>,
}

impl PlaylistController {
    /// Create a controller bound to `playlist` and register its listener.
    pub fn new(playlist: Arc<Mutex<VlcPlaylist>>) -> Self {
        let playlist_id = {
            let guard = playlist.lock().expect("playlist mutex poisoned");
            guard.id()
        };
        let mut d = PlaylistControllerPrivate::new(playlist_id);
        let queue = Arc::clone(&d.async_queue);

        {
            let mut guard = playlist.lock().expect("playlist mutex poisoned");
            let listener_id = guard.add_listener(queue, true);
            d.listener_id = Some(listener_id);
        }

        // Queue `initializedChanged` after initial state callbacks (matches C++ lines 414-417).
        if let Ok(mut q) = d.async_queue.lock() {
            q.push_back(AsyncPlaylistNotification::Initialized);
        }

        Self {
            playlist,
            d,
            pending_events: Vec::new(),
        }
    }

    /// Process all queued asynchronous playlist callbacks and return emitted events.
    pub fn process_pending_events(&mut self) -> Vec<PlaylistEvent> {
        let drained: Vec<AsyncPlaylistNotification> = {
            let mut q = self
                .d
                .async_queue
                .lock()
                .expect("async queue mutex poisoned");
            q.drain(..).collect()
        };

        let mut events = std::mem::take(&mut self.pending_events);

        for note in drained {
            match note {
                AsyncPlaylistNotification::ItemsReset {
                    playlist_id,
                    items,
                    total_count,
                } => {
                    if self.d.playlist_id != playlist_id {
                        continue;
                    }
                    let empty = items.is_empty();
                    if self.d.empty != empty {
                        self.d.empty = empty;
                        events.push(PlaylistEvent::IsEmptyChanged(empty));
                        if empty {
                            self.reset_sort_key_into(&mut events);
                        }
                    }
                    events.push(PlaylistEvent::ItemsReset(items));
                    if total_count != self.d.count {
                        self.d.count = total_count;
                        events.push(PlaylistEvent::CountChanged(total_count));
                    }
                }
                AsyncPlaylistNotification::ItemsAdded {
                    playlist_id,
                    index,
                    items,
                    total_count,
                } => {
                    if self.d.playlist_id != playlist_id {
                        continue;
                    }
                    if self.d.empty && !items.is_empty() {
                        self.d.empty = false;
                        events.push(PlaylistEvent::IsEmptyChanged(false));
                    }
                    events.push(PlaylistEvent::ItemsAdded { index, items });
                    // Connected in constructor: itemsAdded -> resetSortKey
                    self.reset_sort_key_into(&mut events);
                    if total_count != self.d.count {
                        self.d.count = total_count;
                        events.push(PlaylistEvent::CountChanged(total_count));
                    }
                }
                AsyncPlaylistNotification::ItemsMoved {
                    playlist_id,
                    index,
                    count,
                    target,
                } => {
                    if self.d.playlist_id != playlist_id {
                        continue;
                    }
                    events.push(PlaylistEvent::ItemsMoved {
                        index,
                        count,
                        target,
                    });
                    // Connected in constructor: itemsMoved -> resetSortKey
                    self.reset_sort_key_into(&mut events);
                }
                AsyncPlaylistNotification::ItemsRemoved {
                    playlist_id,
                    index,
                    count,
                    total_count,
                } => {
                    if self.d.playlist_id != playlist_id {
                        continue;
                    }
                    let empty = total_count == 0;
                    if self.d.empty != empty {
                        self.d.empty = empty;
                        events.push(PlaylistEvent::IsEmptyChanged(empty));
                        if empty {
                            self.reset_sort_key_into(&mut events);
                        }
                    }
                    events.push(PlaylistEvent::ItemsRemoved { index, count });
                    if total_count != self.d.count {
                        self.d.count = total_count;
                        events.push(PlaylistEvent::CountChanged(total_count));
                    }
                }
                AsyncPlaylistNotification::ItemsUpdated {
                    playlist_id,
                    index,
                    items,
                } => {
                    if self.d.playlist_id != playlist_id {
                        continue;
                    }
                    let len = items.len();
                    events.push(PlaylistEvent::ItemsUpdated {
                        index,
                        items: items.clone(),
                    });
                    if self.d.current_index != -1 {
                        let current_index = self.d.current_index as usize;
                        if current_index >= index && current_index < index + len {
                            let new_current_item = items[current_index - index].clone();
                            let prev_id = self.d.current_item.id;
                            let new_id = new_current_item.id;
                            self.d.current_item = new_current_item;
                            if prev_id != new_id {
                                events.push(PlaylistEvent::CurrentItemChanged);
                            }
                        }
                    }
                }
                AsyncPlaylistNotification::PlaybackRepeatChanged {
                    playlist_id,
                    repeat,
                } => {
                    if self.d.playlist_id != playlist_id {
                        continue;
                    }
                    if self.d.repeat != repeat {
                        self.d.repeat = repeat;
                        events.push(PlaylistEvent::RepeatModeChanged(repeat));
                    }
                }
                AsyncPlaylistNotification::PlaybackOrderChanged { playlist_id, order } => {
                    if self.d.playlist_id != playlist_id {
                        continue;
                    }
                    let is_random = order == PlaybackOrder::Random;
                    if self.d.random != is_random {
                        self.d.random = is_random;
                        events.push(PlaylistEvent::RandomChanged(is_random));
                    }
                }
                AsyncPlaylistNotification::CurrentIndexChanged {
                    playlist_id,
                    index,
                    item,
                } => {
                    if self.d.playlist_id != playlist_id {
                        continue;
                    }
                    if self.d.current_index != index {
                        self.d.current_index = index;
                        events.push(PlaylistEvent::CurrentIndexChanged(index));
                    }
                    if self.d.current_item.id != item.id {
                        self.d.current_item = item;
                        events.push(PlaylistEvent::CurrentItemChanged);
                    }
                }
                AsyncPlaylistNotification::HasPrevChanged {
                    playlist_id,
                    has_prev,
                } => {
                    if self.d.playlist_id != playlist_id {
                        continue;
                    }
                    if self.d.has_prev != has_prev {
                        self.d.has_prev = has_prev;
                        events.push(PlaylistEvent::HasPrevChanged(has_prev));
                    }
                }
                AsyncPlaylistNotification::HasNextChanged {
                    playlist_id,
                    has_next,
                } => {
                    if self.d.playlist_id != playlist_id {
                        continue;
                    }
                    if self.d.has_next != has_next {
                        self.d.has_next = has_next;
                        events.push(PlaylistEvent::HasNextChanged(has_next));
                    }
                }
                AsyncPlaylistNotification::MediaStoppedActionChanged {
                    playlist_id,
                    action,
                } => {
                    if self.d.playlist_id != playlist_id {
                        continue;
                    }
                    if self.d.media_stop_action != action {
                        self.d.media_stop_action = action;
                        events.push(PlaylistEvent::MediaStopActionChanged(action));
                    }
                }
                AsyncPlaylistNotification::Initialized => {
                    self.d.initialized = true;
                    events.push(PlaylistEvent::InitializedChanged);
                }
            }
        }

        events
    }

    fn reset_sort_key_into(&mut self, events: &mut Vec<PlaylistEvent>) {
        self.d.sort_key = SortKey::None;
        events.push(PlaylistEvent::SortKeyChanged);
    }

    /// Return the currently active `PlaylistItem`.
    pub fn get_current_item(&self) -> &PlaylistItem {
        &self.d.current_item
    }

    /// Append mixed media sources (`PlaylistController::append(QVariantList, bool)`).
    pub fn append_sources(
        &mut self,
        source_list: &[MediaSource],
        start_playing: bool,
    ) -> VlcResult<()> {
        let media = to_media_list(source_list);
        self.append(&media, start_playing)
    }

    /// Append a single media source (`PlaylistController::append(QVariant, bool)`).
    pub fn append_source(&mut self, source: MediaSource, start_playing: bool) -> VlcResult<()> {
        self.append_sources(&[source], start_playing)
    }

    /// Insert mixed media sources at `index` (`PlaylistController::insert(unsigned, QVariantList, bool)`).
    pub fn insert_sources(
        &mut self,
        index: usize,
        source_list: &[MediaSource],
        start_playing: bool,
    ) -> VlcResult<()> {
        let media = to_media_list(source_list);
        self.insert(index, &media, start_playing)
    }

    /// Append validated `Media` items (`PlaylistController::append(QVector<Media>, bool)`).
    pub fn append(&mut self, media: &[Media], start_playing: bool) -> VlcResult<()> {
        if media.is_empty() {
            return Ok(());
        }
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.append(media)?;
        if start_playing {
            let play_index = guard.count() as isize - media.len() as isize;
            if guard.go_to(play_index).is_ok() {
                let _ = guard.start();
            }
        }
        Ok(())
    }

    /// Insert validated `Media` items at `index` (`PlaylistController::insert(size_t, QVector<Media>, bool)`).
    pub fn insert(&mut self, index: usize, media: &[Media], start_playing: bool) -> VlcResult<()> {
        if media.is_empty() {
            return Ok(());
        }
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.request_insert(index, media)?;
        if start_playing && guard.go_to(index as isize).is_ok() {
            let _ = guard.start();
        }
        Ok(())
    }

    /// Move items to `target` (`PlaylistController::move`).
    pub fn move_items(
        &mut self,
        items: &[PlaylistItem],
        target: usize,
        index_hint: isize,
    ) -> VlcResult<()> {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.request_move(items, target, index_hint)
    }

    /// Remove items (`PlaylistController::remove`).
    pub fn remove(&mut self, items: &[PlaylistItem], index_hint: isize) -> VlcResult<()> {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.request_remove(items, index_hint)
    }

    /// Shuffle the playlist (`PlaylistController::shuffle`).
    pub fn shuffle(&mut self) {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.shuffle();
    }

    /// Sort using explicit criteria (`PlaylistController::sort(QVector<vlc_playlist_sort_criterion>)`).
    pub fn sort_criteria(&mut self, criteria: &[PlaylistSortCriterion]) {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.sort(criteria);
    }

    /// Sort with explicit key and order (`PlaylistController::sort(SortKey, SortOrder)`).
    pub fn sort_with_order(&mut self, key: SortKey, order: SortOrder) {
        if key != SortKey::None {
            self.set_sort_key(key);
        }
        self.set_sort_order(order);
        self.sort();
    }

    /// Sort by key, toggling sort order if already active (`PlaylistController::sort(SortKey)`).
    pub fn sort_by_key(&mut self, key: SortKey) {
        if key == SortKey::None {
            return;
        }
        if self.get_sort_key() != key {
            self.set_sort_order(SortOrder::Asc);
            self.set_sort_key(key);
        } else {
            self.switch_sort_order();
        }
        self.sort();
    }

    /// Sort using currently configured `sortKey` and `sortOrder` (`PlaylistController::sort(void)`).
    pub fn sort(&mut self) {
        if self.d.sort_key == SortKey::None {
            return;
        }
        let crit = PlaylistSortCriterion::new(self.d.sort_key, self.d.sort_order);
        self.sort_criteria(&[crit]);
    }

    /// Resolve the containing local directory of `item` and queue an explore event
    /// (`PlaylistController::explore`).
    pub fn explore(&mut self, item: &PlaylistItem) -> Option<PathBuf> {
        if !item.is_valid() {
            return None;
        }
        let uri = &item.media.uri;
        if uri.is_empty() {
            return None;
        }
        let path_str = vlc_uri_to_path(uri)?;
        let containing_dir = Path::new(&path_str).parent()?.to_path_buf();
        if !containing_dir.is_dir() {
            return None;
        }
        self.pending_events
            .push(PlaylistEvent::ExploreRequested(containing_dir.clone()));
        Some(containing_dir)
    }

    /// Export playlist to M3U8 file (`PlaylistController::serialize`).
    pub fn serialize(&self, file_name: &str) -> VlcResult<()> {
        let guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.export_m3u8(file_name)
    }

    /// Current item index (`PlaylistController::currentIndex`).
    pub fn current_index(&self) -> isize {
        self.d.current_index
    }

    /// Start playback (`PlaylistController::play`).
    pub fn play(&mut self) -> VlcResult<()> {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.start()
    }

    /// Pause playback (`PlaylistController::pause`).
    pub fn pause(&mut self) {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.pause();
    }

    /// Stop playback (`PlaylistController::stop`).
    pub fn stop(&mut self) {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.stop();
    }

    /// Advance to next item (`PlaylistController::next`).
    pub fn next(&mut self) -> VlcResult<()> {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.next()
    }

    /// Move to previous item (`PlaylistController::prev`).
    pub fn prev(&mut self) -> VlcResult<()> {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.prev()
    }

    /// Move to previous item if stopped or within first 10ms, otherwise seek to start
    /// (`PlaylistController::prevOrReset`).
    pub fn prev_or_reset(&mut self) {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        let mut seek = false;
        if !guard.is_player_started() || guard.player_time() < vlc_tick_from_ms(10) {
            if guard.prev().is_ok() {
                let _ = guard.start();
            }
        } else {
            seek = true;
        }
        if seek {
            guard.jump_pos(0.0);
        }
    }

    /// Toggle play/pause (`PlaylistController::togglePlayPause`).
    pub fn toggle_play_pause(&mut self) {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        if guard.is_player_started() {
            guard.toggle_pause();
        } else {
            let _ = guard.start();
        }
    }

    /// Toggle random playback order and persist `"random"` config (`PlaylistController::toggleRandom`).
    pub fn toggle_random(&mut self) {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        let new_order = if self.d.random {
            PlaybackOrder::Normal
        } else {
            PlaybackOrder::Random
        };
        guard.set_playback_order(new_order);
        guard.config_put_int("random", new_order.as_raw());
    }

    /// Cycle repeat mode (`None -> All -> Current -> None`) and persist `"repeat"` config
    /// (`PlaylistController::toggleRepeatMode`).
    pub fn toggle_repeat_mode(&mut self) {
        let new_repeat = {
            let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
            let next_repeat = match guard.playback_repeat() {
                PlaybackRepeat::None => PlaybackRepeat::All,
                PlaybackRepeat::All => PlaybackRepeat::Current,
                PlaybackRepeat::Current => PlaybackRepeat::None,
            };
            guard.set_playback_repeat(next_repeat);
            next_repeat
        };
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.config_put_int("repeat", new_repeat.as_raw());
    }

    /// Clear all items (`PlaylistController::clear`).
    pub fn clear(&mut self) {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.clear();
    }

    /// Jump to `index` and optionally start playback (`PlaylistController::goTo`).
    pub fn go_to(&mut self, index: usize, start_playing: bool) {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        let count = guard.count();
        if count == 0 || index > count - 1 {
            return;
        }
        let _ = guard.go_to(index as isize);
        if start_playing {
            let _ = guard.start();
        }
    }

    /// Whether random playback is enabled (`PlaylistController::isRandom`).
    pub fn is_random(&self) -> bool {
        self.d.random
    }

    /// Set random playback order (`PlaylistController::setRandom`).
    pub fn set_random(&mut self, random: bool) {
        let guard = self.playlist.lock();
        let mut guard = guard.expect("playlist mutex poisoned");
        guard.set_playback_order(if random {
            PlaybackOrder::Random
        } else {
            PlaybackOrder::Normal
        });
    }

    /// Access the underlying `Arc<Mutex<VlcPlaylist>>` (`PlaylistController::getPlaylist`).
    pub fn get_playlist(&self) -> Arc<Mutex<VlcPlaylist>> {
        Arc::clone(&self.playlist)
    }

    /// Reset sort key to `SortKey::None` and queue `SortKeyChanged` (`PlaylistController::resetSortKey`).
    pub fn reset_sort_key(&mut self) {
        self.d.sort_key = SortKey::None;
        self.pending_events.push(PlaylistEvent::SortKeyChanged);
    }

    /// Current repeat mode (`PlaylistController::getRepeatMode`).
    pub fn get_repeat_mode(&self) -> PlaybackRepeat {
        self.d.repeat
    }

    /// Set repeat mode (`PlaylistController::setRepeatMode`).
    pub fn set_repeat_mode(&mut self, mode: PlaybackRepeat) {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.set_playback_repeat(mode);
    }

    /// Current media stop action (`PlaylistController::getMediaStopAction`).
    pub fn get_media_stop_action(&self) -> MediaStopAction {
        self.d.media_stop_action
    }

    /// Set media stop action (`PlaylistController::setMediaStopAction`).
    pub fn set_media_stop_action(&mut self, action: MediaStopAction) {
        let mut guard = self.playlist.lock().expect("playlist mutex poisoned");
        guard.set_media_stopped_action(action);
    }

    /// Whether playlist is empty (`PlaylistController::isEmpty`).
    pub fn is_empty(&self) -> bool {
        self.d.empty
    }

    /// Cached item count (`PlaylistController::count`).
    pub fn count(&self) -> usize {
        debug_assert!(self.d.count <= i32::MAX as usize);
        self.d.count
    }

    /// Set sort key (`PlaylistController::setSortKey`).
    pub fn set_sort_key(&mut self, sort_key: SortKey) {
        if sort_key == self.d.sort_key {
            return;
        }
        self.d.sort_key = sort_key;
        self.pending_events.push(PlaylistEvent::SortKeyChanged);
    }

    /// Set sort order (`PlaylistController::setSortOrder`).
    pub fn set_sort_order(&mut self, sort_order: SortOrder) {
        if sort_order == self.d.sort_order {
            return;
        }
        self.d.sort_order = sort_order;
        self.pending_events.push(PlaylistEvent::SortOrderChanged);
    }

    /// Flip sort order between `Asc` and `Desc` (`PlaylistController::switchSortOrder`).
    pub fn switch_sort_order(&mut self) {
        let next_order = match self.d.sort_order {
            SortOrder::Asc => SortOrder::Desc,
            SortOrder::Desc => SortOrder::Asc,
        };
        self.d.sort_order = next_order;
        self.pending_events.push(PlaylistEvent::SortOrderChanged);
    }

    /// Current sort key (`PlaylistController::getSortKey`).
    pub fn get_sort_key(&self) -> SortKey {
        self.d.sort_key
    }

    /// Current sort order (`PlaylistController::getSortOrder`).
    pub fn get_sort_order(&self) -> SortOrder {
        self.d.sort_order
    }

    /// Whether a next item is available (`PlaylistController::hasNext`).
    pub fn has_next(&self) -> bool {
        self.d.has_next
    }

    /// Whether a previous item is available (`PlaylistController::hasPrev`).
    pub fn has_prev(&self) -> bool {
        self.d.has_prev
    }

    /// Human-readable sort key list (`PlaylistController::getSortKeyTitleList`).
    pub fn get_sort_key_title_list(&self) -> &'static [SortKeyTitleEntry] {
        &SORT_KEY_TITLE_LIST
    }

    /// Whether initial async synchronization has completed (`PlaylistController::isInitialized`).
    pub fn is_initialized(&self) -> bool {
        self.d.initialized
    }
}

impl Drop for PlaylistController {
    fn drop(&mut self) {
        if let Some(listener_id) = self.d.listener_id.take() {
            if let Ok(mut guard) = self.playlist.lock() {
                guard.remove_listener(listener_id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_to_media_list_and_uri_roundtrip() {
        let existing = Media::new("https://example.com/stream.m3u8", "Live Stream");
        let item = PlaylistItem::new(42, Media::new("file:///tmp/track%201.flac", "track 1.flac"));
        let sources = vec![
            MediaSource::Text("  /media/video/movie clip.mp4  ".to_string()),
            MediaSource::Text(r"C:\Music\song.mp3".to_string()),
            MediaSource::Url("http://localhost:8080/live.ts?token=1".to_string()),
            MediaSource::InputItem(existing.clone()),
            MediaSource::PlaylistItem(item),
            MediaSource::Text("   ".to_string()),
            MediaSource::Invalid,
        ];

        let list = to_media_list(&sources);
        assert_eq!(list.len(), 5);
        assert_eq!(list[0].uri, "file:///media/video/movie%20clip.mp4");
        assert_eq!(list[0].name, "movie clip.mp4");
        assert_eq!(list[1].uri, "file:///C:/Music/song.mp3");
        assert_eq!(list[1].name, "song.mp3");
        assert_eq!(list[2].uri, "http://localhost:8080/live.ts?token=1");
        assert_eq!(list[2].name, "live.ts");
        assert_eq!(list[3], existing);
        assert_eq!(list[4].name, "track 1.flac");

        assert_eq!(
            vlc_uri_to_path("file:///C:/Music/song.mp3").as_deref(),
            Some("C:/Music/song.mp3")
        );
        assert_eq!(
            vlc_uri_to_path("file:///media/video/movie%20clip.mp4").as_deref(),
            Some("/media/video/movie clip.mp4")
        );
    }

    #[test]
    fn test_controller_initialization_append_and_goto() {
        let playlist = Arc::new(Mutex::new(VlcPlaylist::new()));
        let mut ctrl = PlaylistController::new(Arc::clone(&playlist));

        assert!(!ctrl.is_initialized());
        let init_events = ctrl.process_pending_events();
        assert!(ctrl.is_initialized());
        assert!(ctrl.is_empty());
        assert_eq!(ctrl.count(), 0);
        assert!(init_events.contains(&PlaylistEvent::InitializedChanged));

        ctrl.append_sources(
            &[
                MediaSource::Url("file:///a.mp3".to_string()),
                MediaSource::Url("file:///b.mp3".to_string()),
            ],
            true,
        )
        .unwrap();

        let events = ctrl.process_pending_events();
        assert!(!ctrl.is_empty());
        assert_eq!(ctrl.count(), 2);
        assert_eq!(ctrl.current_index(), 0);
        assert_eq!(ctrl.get_current_item().title, "a.mp3");
        assert!(ctrl.has_next());
        assert!(!ctrl.has_prev());
        assert!(events.contains(&PlaylistEvent::IsEmptyChanged(false)));
        assert!(events.contains(&PlaylistEvent::CountChanged(2)));
        assert!(events.contains(&PlaylistEvent::SortKeyChanged));

        ctrl.go_to(1, false);
        let _ = ctrl.process_pending_events();
        assert_eq!(ctrl.current_index(), 1);
        assert_eq!(ctrl.get_current_item().title, "b.mp3");
        assert!(ctrl.has_prev());
        assert!(!ctrl.has_next());
    }

    #[test]
    fn test_repeat_random_toggles_and_prev_or_reset() {
        let playlist = Arc::new(Mutex::new(VlcPlaylist::new()));
        let mut ctrl = PlaylistController::new(Arc::clone(&playlist));
        let _ = ctrl.process_pending_events();

        ctrl.append(
            &[
                Media::new("file:///one.mkv", "One"),
                Media::new("file:///two.mkv", "Two"),
            ],
            false,
        )
        .unwrap();
        let _ = ctrl.process_pending_events();

        // Cycle None -> All -> Current -> None
        assert_eq!(ctrl.get_repeat_mode(), PlaybackRepeat::None);
        ctrl.toggle_repeat_mode();
        let _ = ctrl.process_pending_events();
        assert_eq!(ctrl.get_repeat_mode(), PlaybackRepeat::All);

        ctrl.toggle_repeat_mode();
        let _ = ctrl.process_pending_events();
        assert_eq!(ctrl.get_repeat_mode(), PlaybackRepeat::Current);

        ctrl.toggle_repeat_mode();
        let _ = ctrl.process_pending_events();
        assert_eq!(ctrl.get_repeat_mode(), PlaybackRepeat::None);

        ctrl.toggle_random();
        let _ = ctrl.process_pending_events();
        assert!(ctrl.is_random());
        assert_eq!(
            playlist.lock().unwrap().config_get_int("random"),
            Some(PlaybackOrder::Random.as_raw())
        );

        // prev_or_reset seeks when playback time >= 10ms, otherwise steps back.
        ctrl.go_to(1, true);
        let _ = ctrl.process_pending_events();
        {
            let mut guard = playlist.lock().unwrap();
            guard.set_player_time(vlc_tick_from_ms(50));
            guard.jump_pos(0.5);
        }
        ctrl.prev_or_reset();
        let _ = ctrl.process_pending_events();
        assert_eq!(ctrl.current_index(), 1);
        assert_eq!(playlist.lock().unwrap().player_pos(), 0.0);

        playlist
            .lock()
            .unwrap()
            .set_player_time(vlc_tick_from_ms(5));
        ctrl.prev_or_reset();
        let _ = ctrl.process_pending_events();
        assert_eq!(ctrl.current_index(), 0);
    }

    #[test]
    fn test_sorting_and_reset_sort_key_on_move() {
        let playlist = Arc::new(Mutex::new(VlcPlaylist::new()));
        let mut ctrl = PlaylistController::new(Arc::clone(&playlist));
        let _ = ctrl.process_pending_events();

        assert_eq!(ctrl.get_sort_key_title_list().len(), 13);
        assert_eq!(ctrl.get_sort_key(), SortKey::None);
        assert_eq!(ctrl.get_sort_order(), SortOrder::Asc);

        ctrl.append(
            &[
                Media::new("file:///z.mp3", "Zebra"),
                Media::new("file:///a.mp3", "Alpha"),
                Media::new("file:///m.mp3", "Mango"),
            ],
            false,
        )
        .unwrap();
        let _ = ctrl.process_pending_events();

        ctrl.sort_by_key(SortKey::Title);
        let _ = ctrl.process_pending_events();
        assert_eq!(ctrl.get_sort_key(), SortKey::Title);
        assert_eq!(ctrl.get_sort_order(), SortOrder::Asc);
        {
            let guard = playlist.lock().unwrap();
            assert_eq!(guard.get(0).unwrap().title, "Alpha");
            assert_eq!(guard.get(1).unwrap().title, "Mango");
            assert_eq!(guard.get(2).unwrap().title, "Zebra");
        }

        // Calling sort_by_key again with the same key flips Asc -> Desc.
        ctrl.sort_by_key(SortKey::Title);
        let _ = ctrl.process_pending_events();
        assert_eq!(ctrl.get_sort_order(), SortOrder::Desc);
        let first_item = {
            let guard = playlist.lock().unwrap();
            assert_eq!(guard.get(0).unwrap().title, "Zebra");
            assert_eq!(guard.get(2).unwrap().title, "Alpha");
            guard.get(0).unwrap().clone()
        };

        // Moving items resets sort_key to SortKey::None via itemsMoved connection.
        ctrl.move_items(&[first_item], 2, 0).unwrap();
        let events = ctrl.process_pending_events();
        assert_eq!(ctrl.get_sort_key(), SortKey::None);
        assert!(events.contains(&PlaylistEvent::SortKeyChanged));
    }

    #[test]
    fn test_serialize_m3u8_remove_and_clear() {
        let playlist = Arc::new(Mutex::new(VlcPlaylist::new()));
        let mut ctrl = PlaylistController::new(Arc::clone(&playlist));
        let _ = ctrl.process_pending_events();

        let mut m1 = Media::new("file:///track1.ogg", "Track 1");
        m1.duration = vlc_tick_from_sec(125);
        let m2 = Media::new("file:///track2.ogg", "Track 2");
        ctrl.append(&[m1, m2], false).unwrap();
        let _ = ctrl.process_pending_events();

        let m3u8 = playlist.lock().unwrap().export_m3u8_string();
        assert!(m3u8.starts_with("#EXTM3U\n"));
        assert!(m3u8.contains("#EXTINF:125,Track 1\nfile:///track1.ogg\n"));
        assert!(m3u8.contains("#EXTINF:-1,Track 2\nfile:///track2.ogg\n"));

        let item0 = playlist.lock().unwrap().get(0).unwrap().clone();
        ctrl.remove(&[item0], 0).unwrap();
        let _ = ctrl.process_pending_events();
        assert_eq!(ctrl.count(), 1);
        assert!(!ctrl.is_empty());

        ctrl.clear();
        let events = ctrl.process_pending_events();
        assert_eq!(ctrl.count(), 0);
        assert!(ctrl.is_empty());
        assert!(events.contains(&PlaylistEvent::IsEmptyChanged(true)));
        assert!(events.contains(&PlaylistEvent::CountChanged(0)));
    }
}
