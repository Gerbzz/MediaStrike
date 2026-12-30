//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/playlist/playlist_controller.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/playlist/playlist_controller.hpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Upstream license: GPL-2.0-or-later (crate provenance: LGPL-2.1-or-later)
//!
//! This module provides a self-contained pure-Rust model of the Qt playlist
//! controller interface (`PlaylistController`, `MainPlaylistController`,
//! `toMediaList`, `vlc_playlist_locker`, and associated playback/sort enums and
//! signal events) using only `std` and `crate::prelude::*`.

use std::cmp::Ordering;
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use crate::prelude::*;

/// Minimum playback elapsed threshold before `prev_or_reset` rewinds instead of
/// jumping to the previous playlist entry (`VLC_TICK_FROM_MS(10)`).
pub const PREV_OR_RESET_THRESHOLD: VlcTick = vlc_tick_from_ms(10);

/// Playback repeat mode (`PlaylistController::PlaybackRepeat`, mirroring
/// `enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum PlaybackRepeat {
    #[default]
    None = 0,
    Current = 1,
    All = 2,
}

impl PlaybackRepeat {
    pub const PLAYBACK_REPEAT_NONE: Self = Self::None;
    pub const PLAYBACK_REPEAT_CURRENT: Self = Self::Current;
    pub const PLAYBACK_REPEAT_ALL: Self = Self::All;

    /// Cycles `None -> All -> Current -> None` matching `PlaylistController::toggleRepeatMode`.
    pub const fn toggled(self) -> Self {
        match self {
            Self::None => Self::All,
            Self::All => Self::Current,
            Self::Current => Self::None,
        }
    }
}

impl TryFrom<i32> for PlaybackRepeat {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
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
        let s = match self {
            Self::None => "none",
            Self::Current => "current",
            Self::All => "all",
        };
        f.write_str(s)
    }
}

/// Playlist sort key (`PlaylistController::SortKey`, mirroring
/// `enum vlc_playlist_sort_key` plus `SORT_KEY_NONE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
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
    pub const SORT_KEY_TITLE: Self = Self::Title;
    pub const SORT_KEY_DURATION: Self = Self::Duration;
    pub const SORT_KEY_ARTIST: Self = Self::Artist;
    pub const SORT_KEY_ALBUM: Self = Self::Album;
    pub const SORT_KEY_ALBUM_ARTIST: Self = Self::AlbumArtist;
    pub const SORT_KEY_GENRE: Self = Self::Genre;
    pub const SORT_KEY_DATE: Self = Self::Date;
    pub const SORT_KEY_TRACK_NUMBER: Self = Self::TrackNumber;
    pub const SORT_KEY_DISC_NUMBER: Self = Self::DiscNumber;
    pub const SORT_KEY_URL: Self = Self::Url;
    pub const SORT_KEY_RATING: Self = Self::Rating;
    pub const SORT_KEY_FILE_SIZE: Self = Self::FileSize;
    pub const SORT_KEY_FILE_MODIFIED: Self = Self::FileModified;
    pub const SORT_KEY_NONE: Self = Self::None;

    /// All active sort keys in the exact display order used by `fillSortKeyTitleList()`.
    pub const ALL_SORTABLE: [Self; 13] = [
        Self::Title,
        Self::Duration,
        Self::Artist,
        Self::Album,
        Self::AlbumArtist,
        Self::Genre,
        Self::Date,
        Self::TrackNumber,
        Self::DiscNumber,
        Self::Url,
        Self::Rating,
        Self::FileSize,
        Self::FileModified,
    ];

    /// Human-readable title for the sort key, or `None` for `SortKey::None`.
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

impl TryFrom<i32> for SortKey {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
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

/// Sort direction (`PlaylistController::SortOrder`, mirroring
/// `enum vlc_playlist_sort_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum SortOrder {
    #[default]
    Asc = 0,
    Desc = 1,
}

impl SortOrder {
    pub const SORT_ORDER_ASC: Self = Self::Asc;
    pub const SORT_ORDER_DESC: Self = Self::Desc;

    /// Returns the opposite sort direction (`Asc <-> Desc`).
    pub const fn switched(self) -> Self {
        match self {
            Self::Asc => Self::Desc,
            Self::Desc => Self::Asc,
        }
    }
}

impl TryFrom<i32> for SortOrder {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Asc),
            1 => Ok(Self::Desc),
            _ => Err(VlcError::InvalidArg(format!("invalid SortOrder value: {value}"))),
        }
    }
}

/// Action executed when a media finishes or stops (`PlaylistController::MediaStopAction`,
/// mirroring `enum vlc_playlist_media_stopped_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum MediaStopAction {
    #[default]
    Continue = 0,
    Stop = 1,
    Exit = 2,
}

impl MediaStopAction {
    pub const MEDIA_STOPPED_CONTINUE: Self = Self::Continue;
    pub const MEDIA_STOPPED_STOP: Self = Self::Stop;
    pub const MEDIA_STOPPED_EXIT: Self = Self::Exit;
}

impl TryFrom<i32> for MediaStopAction {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Continue),
            1 => Ok(Self::Stop),
            2 => Ok(Self::Exit),
            _ => Err(VlcError::InvalidArg(format!("invalid MediaStopAction value: {value}"))),
        }
    }
}

/// Sort criterion entry (`struct vlc_playlist_sort_criterion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SortCriterion {
    pub key: SortKey,
    pub order: SortOrder,
}

impl SortCriterion {
    pub const fn new(key: SortKey, order: SortOrder) -> Self {
        Self { key, order }
    }
}

/// Entry in `PlaylistController::sortKeyTitleList` (`criteria` + `text`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SortKeyTitleEntry {
    pub criteria: SortKey,
    pub text: &'static str,
}

/// Player state tracked by the playlist's attached player.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaybackState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// Media descriptor (`vlc::playlist::Media`) used for appending/inserting into
/// the playlist.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Media {
    pub uri: String,
    pub name: String,
    pub options: Vec<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub file_size: u64,
    pub file_modified: i64,
}

impl Media {
    /// Creates a new `Media` from URI and display name.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            options: Vec::new(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            file_size: 0,
            file_modified: 0,
        }
    }

    /// Creates a `Media` with trusted options.
    pub fn with_options(
        uri: impl Into<String>,
        name: impl Into<String>,
        options: Vec<String>,
    ) -> Self {
        let mut media = Self::new(uri, name);
        media.options = options;
        media
    }

    /// Returns `true` if the media carries a non-empty URI.
    pub fn is_valid(&self) -> bool {
        !self.uri.trim().is_empty()
    }
}

/// Cached UI playlist item (`PlaylistItem`) holding stable identity, selection state,
/// and cached metadata.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistItem {
    pub id: u64,
    pub selected: bool,
    pub preparsed: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub genre: String,
    pub date: String,
    pub track_number: String,
    pub disc_number: String,
    pub rating: String,
    pub artwork: String,
    pub duration: VlcTick,
    pub url: String,
    pub file_size: u64,
    pub file_modified: i64,
    pub options: Vec<String>,
}

impl Default for PlaylistItem {
    fn default() -> Self {
        Self {
            id: 0,
            selected: false,
            preparsed: false,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            album_artist: String::new(),
            genre: String::new(),
            date: String::new(),
            track_number: String::new(),
            disc_number: String::new(),
            rating: String::new(),
            artwork: String::new(),
            duration: VLC_TICK_INVALID,
            url: String::new(),
            file_size: 0,
            file_modified: 0,
            options: Vec::new(),
        }
    }
}

impl PlaylistItem {
    /// Constructs a `PlaylistItem` from an assigned unique ID and `Media`.
    pub fn from_media(id: u64, media: &Media) -> Self {
        let title = media
            .meta
            .get("title")
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| {
                if !media.name.is_empty() {
                    media.name.clone()
                } else {
                    extract_uri_filename(&media.uri)
                }
            });

        Self {
            id,
            selected: false,
            preparsed: false,
            title,
            artist: media.meta.get("artist").unwrap_or("").to_owned(),
            album: media.meta.get("album").unwrap_or("").to_owned(),
            album_artist: media.meta.get("album_artist").unwrap_or("").to_owned(),
            genre: media.meta.get("genre").unwrap_or("").to_owned(),
            date: media.meta.get("date").unwrap_or("").to_owned(),
            track_number: media.meta.get("track_number").unwrap_or("").to_owned(),
            disc_number: media.meta.get("disc_number").unwrap_or("").to_owned(),
            rating: media.meta.get("rating").unwrap_or("").to_owned(),
            artwork: media.meta.get("artwork_url").unwrap_or("").to_owned(),
            duration: media.duration,
            url: media.uri.clone(),
            file_size: media.file_size,
            file_modified: media.file_modified,
            options: media.options.clone(),
        }
    }

    /// Converts this item back into a `Media` descriptor.
    pub fn to_media(&self) -> Media {
        let mut meta = VlcMeta::new();
        if !self.title.is_empty() {
            meta.set("title", self.title.clone());
        }
        if !self.artist.is_empty() {
            meta.set("artist", self.artist.clone());
        }
        if !self.album.is_empty() {
            meta.set("album", self.album.clone());
        }
        if !self.album_artist.is_empty() {
            meta.set("album_artist", self.album_artist.clone());
        }
        if !self.genre.is_empty() {
            meta.set("genre", self.genre.clone());
        }
        if !self.date.is_empty() {
            meta.set("date", self.date.clone());
        }
        if !self.track_number.is_empty() {
            meta.set("track_number", self.track_number.clone());
        }
        if !self.disc_number.is_empty() {
            meta.set("disc_number", self.disc_number.clone());
        }
        if !self.rating.is_empty() {
            meta.set("rating", self.rating.clone());
        }
        if !self.artwork.is_empty() {
            meta.set("artwork_url", self.artwork.clone());
        }
        Media {
            uri: self.url.clone(),
            name: self.title.clone(),
            options: self.options.clone(),
            duration: self.duration,
            meta,
            file_size: self.file_size,
            file_modified: self.file_modified,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.id != 0 && !self.url.is_empty()
    }

    pub fn is_selected(&self) -> bool {
        self.selected
    }

    pub fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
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

    pub fn get_duration(&self) -> VlcTick {
        self.duration
    }

    pub fn get_url(&self) -> &str {
        &self.url
    }
}

/// Variant input accepted by `to_media_list` (mirrors `QVariantList` entries
/// accepted by `vlc::playlist::toMediaList`: `QUrl`, `QString`, `SharedInputItem`/`Media`,
/// and `PlaylistItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MediaSource {
    Url(String),
    Text(String),
    Media(Media),
    Item(PlaylistItem),
}

impl From<&str> for MediaSource {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl From<String> for MediaSource {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<Media> for MediaSource {
    fn from(value: Media) -> Self {
        Self::Media(value)
    }
}

impl From<PlaylistItem> for MediaSource {
    fn from(value: PlaylistItem) -> Self {
        Self::Item(value)
    }
}

fn has_valid_uri_scheme(s: &str) -> Option<&str> {
    let colon = s.find(':')?;
    if colon == 0 {
        return None;
    }
    let scheme = &s[..colon];
    let mut chars = scheme.bytes();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    if !chars.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.')) {
        return None;
    }
    // Treat Windows drive letters (`C:\...` or `C:/...`) as local paths, not URI schemes.
    if scheme.len() == 1
        && matches!(s.as_bytes().get(colon + 1), Some(b'\\') | Some(b'/'))
        && !s[colon + 1..].starts_with("//")
    {
        return None;
    }
    Some(scheme)
}

fn percent_encode_path_bytes(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for &b in raw.as_bytes() {
        let keep = b.is_ascii_alphanumeric()
            || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~' | b':');
        if keep {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(char::from_digit(((b >> 4) & 0x0f) as u32, 16).unwrap_or('0').to_ascii_uppercase());
            out.push(char::from_digit((b & 0x0f) as u32, 16).unwrap_or('0').to_ascii_uppercase());
        }
    }
    out
}

fn path_to_file_uri(input: &str) -> Option<String> {
    if input.is_empty() || input.contains('\0') {
        return None;
    }
    let normalized = input.replace('\\', "/");
    if normalized.starts_with('/') {
        Some(format!("file://{}", percent_encode_path_bytes(&normalized)))
    } else if normalized.len() >= 2
        && normalized.as_bytes()[0].is_ascii_alphabetic()
        && normalized.as_bytes()[1] == b':'
    {
        Some(format!("file:///{}", percent_encode_path_bytes(&normalized)))
    } else {
        Some(format!("file:///{}", percent_encode_path_bytes(&normalized)))
    }
}

fn extract_uri_filename(uri: &str) -> String {
    let without_fragment = uri.split('#').next().unwrap_or(uri);
    let without_query = without_fragment.split('?').next().unwrap_or(without_fragment);
    let trimmed = without_query.trim_end_matches('/');
    trimmed.rsplit('/').next().unwrap_or("").to_owned()
}

/// Converts heterogeneous UI media sources into validated [`Media`] entries
/// (`vlc::playlist::toMediaList` in `playlist_controller.hpp`).
pub fn to_media_list(sources: &[MediaSource]) -> Vec<Media> {
    let mut out = Vec::with_capacity(sources.len());
    for source in sources {
        let media = match source {
            MediaSource::Url(raw_url) => {
                let trimmed = raw_url.trim();
                if trimmed.is_empty() || has_valid_uri_scheme(trimmed).is_none() {
                    Media::default()
                } else {
                    Media::new(trimmed, extract_uri_filename(trimmed))
                }
            }
            MediaSource::Text(raw_text) => {
                let trimmed = raw_text.trim();
                if trimmed.is_empty() {
                    Media::default()
                } else if has_valid_uri_scheme(trimmed).is_some() {
                    Media::new(trimmed, extract_uri_filename(trimmed))
                } else if let Some(uri) = path_to_file_uri(trimmed) {
                    Media::new(uri.clone(), extract_uri_filename(&uri))
                } else {
                    Media::default()
                }
            }
            MediaSource::Media(m) => m.clone(),
            MediaSource::Item(item) => {
                if item.is_valid() {
                    item.to_media()
                } else {
                    Media::default()
                }
            }
        };
        if media.is_valid() {
            out.push(media);
        }
    }
    out
}

/// Core shared playlist state protected by [`Playlist`] / [`VlcPlaylistLocker`].
#[derive(Debug, Clone)]
pub struct PlaylistState {
    pub items: Vec<PlaylistItem>,
    pub current_index: isize,
    pub repeat_mode: PlaybackRepeat,
    pub random: bool,
    pub media_stop_action: MediaStopAction,
    pub playback_state: PlaybackState,
    pub current_time: VlcTick,
    next_id: u64,
    rng_state: u64,
}

impl Default for PlaylistState {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            current_index: -1,
            repeat_mode: PlaybackRepeat::None,
            random: false,
            media_stop_action: MediaStopAction::Continue,
            playback_state: PlaybackState::Stopped,
            current_time: VLC_TICK_INVALID,
            next_id: 1,
            rng_state: 0x9E37_79B9_7F4A_7C15,
        }
    }
}

impl PlaylistState {
    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    fn next_rand(&mut self) -> u64 {
        // SplitMix64 step for deterministic, dependency-free shuffling.
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn has_prev(&self) -> bool {
        if self.items.is_empty() || self.current_index < 0 {
            return false;
        }
        match self.repeat_mode {
            PlaybackRepeat::All => true,
            PlaybackRepeat::None | PlaybackRepeat::Current => self.current_index > 0,
        }
    }

    pub fn has_next(&self) -> bool {
        if self.items.is_empty() || self.current_index < 0 {
            return false;
        }
        match self.repeat_mode {
            PlaybackRepeat::All => true,
            PlaybackRepeat::None | PlaybackRepeat::Current => {
                (self.current_index as usize) + 1 < self.items.len()
            }
        }
    }

    pub fn current_item(&self) -> Option<&PlaylistItem> {
        if self.current_index < 0 {
            None
        } else {
            self.items.get(self.current_index as usize)
        }
    }
}

/// Thread-safe handle to the underlying core playlist (`class Playlist` in
/// `playlist_common.hpp`, referenced by `PlaylistController::getPlaylist`).
#[derive(Debug, Clone, Default)]
pub struct Playlist {
    inner: Arc<Mutex<PlaylistState>>,
}

impl Playlist {
    pub fn new() -> Self {
        Self::default()
    }

    /// Acquires the playlist lock (`vlc_playlist_locker`).
    pub fn lock(&self) -> VlcResult<VlcPlaylistLocker<'_>> {
        self.inner
            .lock()
            .map(VlcPlaylistLocker)
            .map_err(|_| VlcError::Generic("playlist mutex poisoned".to_owned()))
    }

    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

/// RAII playlist lock guard (`using vlc_playlist_locker = vlc_locker<...>`).
pub struct VlcPlaylistLocker<'a>(MutexGuard<'a, PlaylistState>);

impl<'a> std::ops::Deref for VlcPlaylistLocker<'a> {
    type Target = PlaylistState;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<'a> std::ops::DerefMut for VlcPlaylistLocker<'a> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

/// Qt-equivalent signals emitted by [`PlaylistController`].
#[derive(Debug, Clone, PartialEq)]
pub enum PlaylistSignal {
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
}

/// Pure-Rust port of `vlc::playlist::PlaylistController`.
#[derive(Debug)]
pub struct PlaylistController {
    playlist: Playlist,
    initialized: bool,
    current_index: isize,
    current_item: Option<PlaylistItem>,
    has_next: bool,
    has_prev: bool,
    repeat: PlaybackRepeat,
    random: bool,
    media_stop_action: MediaStopAction,
    empty: bool,
    count: usize,
    sort_key: SortKey,
    sort_order: SortOrder,
    sort_key_title_list: Vec<SortKeyTitleEntry>,
    signals: Vec<PlaylistSignal>,
}

impl PlaylistController {
    /// Creates a new `PlaylistController` bound to `playlist`, synchronizing
    /// initial cached state and emitting `InitializedChanged`.
    pub fn new(playlist: Playlist) -> VlcResult<Self> {
        let sort_key_title_list = SortKey::ALL_SORTABLE
            .iter()
            .filter_map(|&key| {
                key.title()
                    .map(|text| SortKeyTitleEntry { criteria: key, text })
            })
            .collect();

        let mut controller = Self {
            playlist,
            initialized: false,
            current_index: -1,
            current_item: None,
            has_next: false,
            has_prev: false,
            repeat: PlaybackRepeat::None,
            random: false,
            media_stop_action: MediaStopAction::Continue,
            empty: true,
            count: 0,
            sort_key: SortKey::None,
            sort_order: SortOrder::Asc,
            sort_key_title_list,
            signals: Vec::new(),
        };

        controller.sync_initial_state()?;
        controller.initialized = true;
        controller.emit(PlaylistSignal::InitializedChanged);
        Ok(controller)
    }

    fn emit(&mut self, signal: PlaylistSignal) {
        self.signals.push(signal);
    }

    /// Drains all queued signals emitted since the last drain.
    pub fn drain_signals(&mut self) -> Vec<PlaylistSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Inspects queued signals without clearing them.
    pub fn signals(&self) -> &[PlaylistSignal] {
        &self.signals
    }

    fn sync_initial_state(&mut self) -> VlcResult<()> {
        let (items, count, current_index, current_item, has_next, has_prev, repeat, random, action) = {
            let guard = self.playlist.lock()?;
            (
                guard.items.clone(),
                guard.count(),
                guard.current_index,
                guard.current_item().cloned(),
                guard.has_next(),
                guard.has_prev(),
                guard.repeat_mode,
                guard.random,
                guard.media_stop_action,
            )
        };

        self.empty = count == 0;
        self.count = count;
        self.current_index = current_index;
        self.current_item = current_item;
        self.has_next = has_next;
        self.has_prev = has_prev;
        self.repeat = repeat;
        self.random = random;
        self.media_stop_action = action;

        if !items.is_empty() {
            self.emit(PlaylistSignal::IsEmptyChanged(false));
            self.emit(PlaylistSignal::ItemsReset(items));
            self.emit(PlaylistSignal::CountChanged(count));
        }
        if current_index != -1 {
            self.emit(PlaylistSignal::CurrentIndexChanged(current_index));
            self.emit(PlaylistSignal::CurrentItemChanged);
        }
        if has_prev {
            self.emit(PlaylistSignal::HasPrevChanged(true));
        }
        if has_next {
            self.emit(PlaylistSignal::HasNextChanged(true));
        }
        Ok(())
    }

    fn sync_navigation_flags(&mut self, current_index: isize, current_item: Option<PlaylistItem>, has_prev: bool, has_next: bool) {
        if self.current_index != current_index {
            self.current_index = current_index;
            self.emit(PlaylistSignal::CurrentIndexChanged(current_index));
        }
        let item_changed = match (&self.current_item, &current_item) {
            (None, None) => false,
            (Some(a), Some(b)) => a.id != b.id || a != b,
            _ => true,
        };
        if item_changed {
            self.current_item = current_item;
            self.emit(PlaylistSignal::CurrentItemChanged);
        }
        if self.has_prev != has_prev {
            self.has_prev = has_prev;
            self.emit(PlaylistSignal::HasPrevChanged(has_prev));
        }
        if self.has_next != has_next {
            self.has_next = has_next;
            self.emit(PlaylistSignal::HasNextChanged(has_next));
        }
    }

    fn snapshot_navigation(&self) -> VlcResult<(isize, Option<PlaylistItem>, bool, bool)> {
        let guard = self.playlist.lock()?;
        Ok((
            guard.current_index,
            guard.current_item().cloned(),
            guard.has_prev(),
            guard.has_next(),
        ))
    }

    /// Starts playback (`PlaylistController::play`).
    pub fn play(&mut self) -> VlcResult<()> {
        {
            let mut guard = self.playlist.lock()?;
            if guard.items.is_empty() {
                return Ok(());
            }
            if guard.current_index < 0 {
                guard.current_index = 0;
            }
            guard.playback_state = PlaybackState::Playing;
        }
        let (idx, item, hp, hn) = self.snapshot_navigation()?;
        self.sync_navigation_flags(idx, item, hp, hn);
        Ok(())
    }

    /// Pauses playback (`PlaylistController::pause`).
    pub fn pause(&mut self) -> VlcResult<()> {
        let mut guard = self.playlist.lock()?;
        if guard.playback_state == PlaybackState::Playing {
            guard.playback_state = PlaybackState::Paused;
        }
        Ok(())
    }

    /// Stops playback (`PlaylistController::stop`).
    pub fn stop(&mut self) -> VlcResult<()> {
        let mut guard = self.playlist.lock()?;
        guard.playback_state = PlaybackState::Stopped;
        guard.current_time = VLC_TICK_INVALID;
        Ok(())
    }

    /// Advances to the next playlist item (`PlaylistController::next`).
    pub fn next(&mut self) -> VlcResult<()> {
        {
            let mut guard = self.playlist.lock()?;
            if guard.items.is_empty() || guard.current_index < 0 {
                return Err(VlcError::NotFound("no next playlist item".to_owned()));
            }
            let len = guard.items.len();
            let cur = guard.current_index as usize;
            let next_idx = if cur + 1 < len {
                cur + 1
            } else if guard.repeat_mode == PlaybackRepeat::All {
                0
            } else {
                return Err(VlcError::Eof);
            };
            guard.current_index = next_idx as isize;
            guard.current_time = VLC_TICK_0;
        }
        let (idx, item, hp, hn) = self.snapshot_navigation()?;
        self.sync_navigation_flags(idx, item, hp, hn);
        Ok(())
    }

    /// Moves to the previous playlist item (`PlaylistController::prev`).
    pub fn prev(&mut self) -> VlcResult<()> {
        {
            let mut guard = self.playlist.lock()?;
            if guard.items.is_empty() || guard.current_index < 0 {
                return Err(VlcError::NotFound("no previous playlist item".to_owned()));
            }
            let len = guard.items.len();
            let cur = guard.current_index as usize;
            let prev_idx = if cur > 0 {
                cur - 1
            } else if guard.repeat_mode == PlaybackRepeat::All {
                len - 1
            } else {
                return Err(VlcError::Eof);
            };
            guard.current_index = prev_idx as isize;
            guard.current_time = VLC_TICK_0;
        }
        let (idx, item, hp, hn) = self.snapshot_navigation()?;
        self.sync_navigation_flags(idx, item, hp, hn);
        Ok(())
    }

    /// Goes to the previous item if playback is not started or time < 10 ms,
    /// otherwise seeks back to the beginning (`PlaylistController::prevOrReset`).
    pub fn prev_or_reset(&mut self) -> VlcResult<()> {
        let should_prev = {
            let guard = self.playlist.lock()?;
            guard.playback_state == PlaybackState::Stopped
                || guard.current_time < PREV_OR_RESET_THRESHOLD
        };
        if should_prev {
            self.prev()?;
            self.play()?;
        } else {
            let mut guard = self.playlist.lock()?;
            guard.current_time = VLC_TICK_0;
        }
        Ok(())
    }

    /// Toggles pause if started, otherwise starts playback
    /// (`PlaylistController::togglePlayPause`).
    pub fn toggle_play_pause(&mut self) -> VlcResult<()> {
        let state = {
            let guard = self.playlist.lock()?;
            guard.playback_state
        };
        match state {
            PlaybackState::Playing => self.pause(),
            PlaybackState::Paused => {
                let mut guard = self.playlist.lock()?;
                guard.playback_state = PlaybackState::Playing;
                Ok(())
            }
            PlaybackState::Stopped => self.play(),
        }
    }

    /// Toggles random playback order (`PlaylistController::toggleRandom`).
    pub fn toggle_random(&mut self) -> VlcResult<()> {
        let new_random = !self.random;
        self.set_random(new_random)
    }

    /// Cycles repeat mode `None -> All -> Current -> None`
    /// (`PlaylistController::toggleRepeatMode`).
    pub fn toggle_repeat_mode(&mut self) -> VlcResult<()> {
        let current = {
            let guard = self.playlist.lock()?;
            guard.repeat_mode
        };
        self.set_repeat_mode(current.toggled())
    }

    /// Clears all items from the playlist (`PlaylistController::clear`).
    pub fn clear(&mut self) -> VlcResult<()> {
        {
            let mut guard = self.playlist.lock()?;
            guard.items.clear();
            guard.current_index = -1;
            guard.playback_state = PlaybackState::Stopped;
            guard.current_time = VLC_TICK_INVALID;
        }
        if !self.empty {
            self.empty = true;
            self.emit(PlaylistSignal::IsEmptyChanged(true));
            self.reset_sort_key();
        }
        self.emit(PlaylistSignal::ItemsReset(Vec::new()));
        if self.count != 0 {
            self.count = 0;
            self.emit(PlaylistSignal::CountChanged(0));
        }
        self.sync_navigation_flags(-1, None, false, false);
        Ok(())
    }

    /// Jumps to `index`, optionally starting playback (`PlaylistController::goTo`).
    pub fn go_to(&mut self, index: usize, start_playing: bool) -> VlcResult<()> {
        {
            let mut guard = self.playlist.lock()?;
            if index >= guard.items.len() {
                return Ok(());
            }
            guard.current_index = index as isize;
            guard.current_time = VLC_TICK_0;
            if start_playing {
                guard.playback_state = PlaybackState::Playing;
            }
        }
        let (idx, item, hp, hn) = self.snapshot_navigation()?;
        self.sync_navigation_flags(idx, item, hp, hn);
        Ok(())
    }

    /// Appends heterogeneous sources (`append(const QVariantList&, bool)`).
    pub fn append_sources(&mut self, sources: &[MediaSource], start_playing: bool) -> VlcResult<()> {
        self.append(to_media_list(sources), start_playing)
    }

    /// Appends a single source (`append(const QVariant&, bool)`).
    pub fn append_source(&mut self, source: MediaSource, start_playing: bool) -> VlcResult<()> {
        self.append(to_media_list(&[source]), start_playing)
    }

    /// Inserts heterogeneous sources at `index` (`insert(unsigned, const QVariantList&, bool)`).
    pub fn insert_sources(
        &mut self,
        index: usize,
        sources: &[MediaSource],
        start_playing: bool,
    ) -> VlcResult<()> {
        self.insert(index, to_media_list(sources), start_playing)
    }

    /// Appends [`Media`] items to the end of the playlist (`append(const QVector<Media>&, bool)`).
    pub fn append(&mut self, media: Vec<Media>, start_playing: bool) -> VlcResult<()> {
        if media.is_empty() {
            return Ok(());
        }
        let (insert_index, added, total_count) = {
            let mut guard = self.playlist.lock()?;
            let insert_index = guard.items.len();
            let mut added = Vec::with_capacity(media.len());
            for m in &media {
                let id = guard.alloc_id();
                added.push(PlaylistItem::from_media(id, m));
            }
            guard.items.extend(added.iter().cloned());
            let total_count = guard.items.len();
            if start_playing {
                guard.current_index = insert_index as isize;
                guard.playback_state = PlaybackState::Playing;
                guard.current_time = VLC_TICK_0;
            }
            (insert_index, added, total_count)
        };

        if self.empty && !added.is_empty() {
            self.empty = false;
            self.emit(PlaylistSignal::IsEmptyChanged(false));
        }
        self.emit(PlaylistSignal::ItemsAdded {
            index: insert_index,
            items: added,
        });
        self.reset_sort_key();
        if total_count != self.count {
            self.count = total_count;
            self.emit(PlaylistSignal::CountChanged(total_count));
        }
        let (idx, item, hp, hn) = self.snapshot_navigation()?;
        self.sync_navigation_flags(idx, item, hp, hn);
        Ok(())
    }

    /// Inserts [`Media`] items at `index` (`insert(size_t, const QVector<Media>&, bool)`).
    pub fn insert(&mut self, index: usize, media: Vec<Media>, start_playing: bool) -> VlcResult<()> {
        if media.is_empty() {
            return Ok(());
        }
        let (clamped_index, added, total_count) = {
            let mut guard = self.playlist.lock()?;
            let clamped = index.min(guard.items.len());
            let mut added = Vec::with_capacity(media.len());
            for m in &media {
                let id = guard.alloc_id();
                added.push(PlaylistItem::from_media(id, m));
            }
            guard.items.splice(clamped..clamped, added.iter().cloned());
            if guard.current_index >= 0 && (guard.current_index as usize) >= clamped {
                guard.current_index += added.len() as isize;
            }
            let total_count = guard.items.len();
            if start_playing {
                guard.current_index = clamped as isize;
                guard.playback_state = PlaybackState::Playing;
                guard.current_time = VLC_TICK_0;
            }
            (clamped, added, total_count)
        };

        if self.empty && !added.is_empty() {
            self.empty = false;
            self.emit(PlaylistSignal::IsEmptyChanged(false));
        }
        self.emit(PlaylistSignal::ItemsAdded {
            index: clamped_index,
            items: added,
        });
        self.reset_sort_key();
        if total_count != self.count {
            self.count = total_count;
            self.emit(PlaylistSignal::CountChanged(total_count));
        }
        let (idx, item, hp, hn) = self.snapshot_navigation()?;
        self.sync_navigation_flags(idx, item, hp, hn);
        Ok(())
    }

    /// Moves a slice of matching items to `target` (`move(const QVector<PlaylistItem>&, size_t, ssize_t)`).
    pub fn move_items(
        &mut self,
        items: &[PlaylistItem],
        target: usize,
        index_hint: isize,
    ) -> VlcResult<()> {
        if items.is_empty() {
            return Ok(());
        }
        let move_event = {
            let mut guard = self.playlist.lock()?;
            let len = guard.items.len();
            if len == 0 {
                return Ok(());
            }
            let start = find_slice_start(&guard.items, items, index_hint)
                .ok_or_else(|| VlcError::NotFound("items to move not found in playlist".to_owned()))?;
            let count = items.len();
            let clamped_target = target.min(len);
            if clamped_target == start || clamped_target == start + count {
                return Ok(());
            }

            let current_id = guard.current_item().map(|it| it.id);
            let moved: Vec<PlaylistItem> = guard.items.drain(start..start + count).collect();
            let insert_pos = if clamped_target > start {
                clamped_target.saturating_sub(count).min(guard.items.len())
            } else {
                clamped_target.min(guard.items.len())
            };
            guard.items.splice(insert_pos..insert_pos, moved);
            if let Some(cid) = current_id {
                guard.current_index = guard
                    .items
                    .iter()
                    .position(|it| it.id == cid)
                    .map(|p| p as isize)
                    .unwrap_or(-1);
            }
            (start, count, insert_pos)
        };

        self.emit(PlaylistSignal::ItemsMoved {
            index: move_event.0,
            count: move_event.1,
            target: move_event.2,
        });
        self.reset_sort_key();
        let (idx, item, hp, hn) = self.snapshot_navigation()?;
        self.sync_navigation_flags(idx, item, hp, hn);
        Ok(())
    }

    /// Removes matching items from the playlist (`remove(const QVector<PlaylistItem>&, ssize_t)`).
    pub fn remove_items(&mut self, items: &[PlaylistItem], index_hint: isize) -> VlcResult<()> {
        if items.is_empty() {
            return Ok(());
        }
        let (start, count, total_count) = {
            let mut guard = self.playlist.lock()?;
            let start = find_slice_start(&guard.items, items, index_hint)
                .ok_or_else(|| VlcError::NotFound("items to remove not found in playlist".to_owned()))?;
            let count = items.len();
            let current_id = guard.current_item().map(|it| it.id);
            guard.items.drain(start..start + count);
            if let Some(cid) = current_id {
                guard.current_index = guard
                    .items
                    .iter()
                    .position(|it| it.id == cid)
                    .map(|p| p as isize)
                    .unwrap_or(-1);
            }
            if guard.items.is_empty() {
                guard.playback_state = PlaybackState::Stopped;
                guard.current_time = VLC_TICK_INVALID;
            }
            (start, count, guard.items.len())
        };

        let is_empty = total_count == 0;
        if self.empty != is_empty {
            self.empty = is_empty;
            self.emit(PlaylistSignal::IsEmptyChanged(is_empty));
            if is_empty {
                self.reset_sort_key();
            }
        }
        self.emit(PlaylistSignal::ItemsRemoved { index: start, count });
        if total_count != self.count {
            self.count = total_count;
            self.emit(PlaylistSignal::CountChanged(total_count));
        }
        let (idx, item, hp, hn) = self.snapshot_navigation()?;
        self.sync_navigation_flags(idx, item, hp, hn);
        Ok(())
    }

    /// Shuffles all playlist items (`PlaylistController::shuffle`).
    pub fn shuffle(&mut self) -> VlcResult<()> {
        let items = {
            let mut guard = self.playlist.lock()?;
            let len = guard.items.len();
            if len <= 1 {
                return Ok(());
            }
            let current_id = guard.current_item().map(|it| it.id);
            for i in (1..len).rev() {
                let j = (guard.next_rand() as usize) % (i + 1);
                guard.items.swap(i, j);
            }
            if let Some(cid) = current_id {
                guard.current_index = guard
                    .items
                    .iter()
                    .position(|it| it.id == cid)
                    .map(|p| p as isize)
                    .unwrap_or(-1);
            }
            guard.items.clone()
        };
        self.emit(PlaylistSignal::ItemsReset(items));
        let (idx, item, hp, hn) = self.snapshot_navigation()?;
        self.sync_navigation_flags(idx, item, hp, hn);
        Ok(())
    }

    /// Sorts the playlist by an explicit slice of [`SortCriterion`]
    /// (`sort(const QVector<vlc_playlist_sort_criterion>&)`).
    pub fn sort_by_criteria(&mut self, criteria: &[SortCriterion]) -> VlcResult<()> {
        if criteria.is_empty() {
            return Ok(());
        }
        let items = {
            let mut guard = self.playlist.lock()?;
            let current_id = guard.current_item().map(|it| it.id);
            guard
                .items
                .sort_by(|a, b| compare_items_by_criteria(a, b, criteria));
            if let Some(cid) = current_id {
                guard.current_index = guard
                    .items
                    .iter()
                    .position(|it| it.id == cid)
                    .map(|p| p as isize)
                    .unwrap_or(-1);
            }
            guard.items.clone()
        };
        self.emit(PlaylistSignal::ItemsReset(items));
        let (idx, item, hp, hn) = self.snapshot_navigation()?;
        self.sync_navigation_flags(idx, item, hp, hn);
        Ok(())
    }

    /// Sets key/order and sorts (`sort(SortKey, SortOrder)`).
    pub fn sort_with(&mut self, key: SortKey, order: SortOrder) -> VlcResult<()> {
        if key != SortKey::None {
            self.set_sort_key(key);
        }
        self.set_sort_order(order);
        self.sort()
    }

    /// Sorts by `key`, toggling direction if `key` is already active (`sort(SortKey)`).
    pub fn sort_by_key(&mut self, key: SortKey) -> VlcResult<()> {
        if key == SortKey::None {
            return Ok(());
        }
        if self.get_sort_key() != key {
            self.set_sort_order(SortOrder::Asc);
            self.set_sort_key(key);
        } else {
            self.switch_sort_order();
        }
        self.sort()
    }

    /// Sorts using the controller's current `sort_key` and `sort_order` (`sort(void)`).
    pub fn sort(&mut self) -> VlcResult<()> {
        if self.sort_key == SortKey::None {
            return Ok(());
        }
        let criteria = [SortCriterion::new(self.sort_key, self.sort_order)];
        self.sort_by_criteria(&criteria)
    }

    /// Resolves the containing local directory URI/path for `item`
    /// (`PlaylistController::explore`).
    pub fn explore(&self, item: &PlaylistItem) -> VlcResult<String> {
        if !item.is_valid() {
            return Err(VlcError::InvalidArg("playlist item has no URL".to_owned()));
        }
        let path_str = file_uri_to_path(&item.url).ok_or_else(|| {
            VlcError::Unsupported(format!("cannot explore non-local URI: {}", item.url))
        })?;
        let parent = Path::new(&path_str)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| VlcError::NotFound("item has no parent directory".to_owned()))?;
        Ok(parent)
    }

    /// Formats the playlist contents in M3U8 format.
    pub fn export_m3u8(&self) -> VlcResult<String> {
        let guard = self.playlist.lock()?;
        let mut out = String::from("#EXTM3U\n");
        for item in &guard.items {
            let secs = if item.duration > VLC_TICK_INVALID {
                sec_from_vlc_tick(item.duration)
            } else {
                -1
            };
            let title = if item.title.is_empty() {
                item.url.as_str()
            } else {
                item.title.as_str()
            };
            out.push_str(&format!("#EXTINF:{secs},{title}\n{}\n", item.url));
        }
        Ok(out)
    }

    /// Exports the playlist as M3U8 to `file_name` (`PlaylistController::serialize`),
    /// returning the number of bytes written.
    pub fn serialize(&self, file_name: &str) -> VlcResult<usize> {
        if file_name.trim().is_empty() {
            return Err(VlcError::InvalidArg("fileName must not be empty".to_owned()));
        }
        let content = self.export_m3u8()?;
        let len = content.len();
        std::fs::write(file_name, content.as_bytes())
            .map_err(|e| VlcError::Io(format!("failed to write playlist '{file_name}': {e}")))?;
        Ok(len)
    }

    pub fn get_sort_key(&self) -> SortKey {
        self.sort_key
    }

    pub fn has_next(&self) -> bool {
        self.has_next
    }

    pub fn has_prev(&self) -> bool {
        self.has_prev
    }

    pub fn is_random(&self) -> bool {
        self.random
    }

    pub fn get_media_stop_action(&self) -> MediaStopAction {
        self.media_stop_action
    }

    pub fn get_repeat_mode(&self) -> PlaybackRepeat {
        self.repeat
    }

    pub fn is_empty(&self) -> bool {
        self.empty
    }

    pub fn count(&self) -> usize {
        self.count
    }

    pub fn current_index(&self) -> isize {
        self.current_index
    }

    pub fn get_sort_order(&self) -> SortOrder {
        self.sort_order
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub fn get_current_item(&self) -> Option<PlaylistItem> {
        self.current_item.clone()
    }

    pub fn set_random(&mut self, random: bool) -> VlcResult<()> {
        {
            let mut guard = self.playlist.lock()?;
            guard.random = random;
        }
        if self.random != random {
            self.random = random;
            self.emit(PlaylistSignal::RandomChanged(random));
        }
        Ok(())
    }

    pub fn set_media_stop_action(&mut self, action: MediaStopAction) -> VlcResult<()> {
        {
            let mut guard = self.playlist.lock()?;
            guard.media_stop_action = action;
        }
        if self.media_stop_action != action {
            self.media_stop_action = action;
            self.emit(PlaylistSignal::MediaStopActionChanged(action));
        }
        Ok(())
    }

    pub fn set_repeat_mode(&mut self, mode: PlaybackRepeat) -> VlcResult<()> {
        let (hp, hn) = {
            let mut guard = self.playlist.lock()?;
            guard.repeat_mode = mode;
            (guard.has_prev(), guard.has_next())
        };
        if self.repeat != mode {
            self.repeat = mode;
            self.emit(PlaylistSignal::RepeatModeChanged(mode));
        }
        if self.has_prev != hp {
            self.has_prev = hp;
            self.emit(PlaylistSignal::HasPrevChanged(hp));
        }
        if self.has_next != hn {
            self.has_next = hn;
            self.emit(PlaylistSignal::HasNextChanged(hn));
        }
        Ok(())
    }

    pub fn set_sort_key(&mut self, sort_key: SortKey) {
        if sort_key == self.sort_key {
            return;
        }
        self.sort_key = sort_key;
        self.emit(PlaylistSignal::SortKeyChanged);
    }

    pub fn set_sort_order(&mut self, sort_order: SortOrder) {
        if sort_order == self.sort_order {
            return;
        }
        self.sort_order = sort_order;
        self.emit(PlaylistSignal::SortOrderChanged);
    }

    pub fn switch_sort_order(&mut self) {
        self.sort_order = self.sort_order.switched();
        self.emit(PlaylistSignal::SortOrderChanged);
    }

    pub fn get_sort_key_title_list(&self) -> &[SortKeyTitleEntry] {
        &self.sort_key_title_list
    }

    pub fn get_playlist(&self) -> Playlist {
        self.playlist.clone()
    }

    pub fn reset_sort_key(&mut self) {
        self.sort_key = SortKey::None;
        self.emit(PlaylistSignal::SortKeyChanged);
    }

    /// Advances playback time on the underlying player state (helper for deterministic testing).
    pub fn set_playback_time(&mut self, time: VlcTick) -> VlcResult<()> {
        let mut guard = self.playlist.lock()?;
        guard.current_time = time;
        Ok(())
    }

    pub fn playback_state(&self) -> VlcResult<PlaybackState> {
        Ok(self.playlist.lock()?.playback_state)
    }
}

fn find_slice_start(
    haystack: &[PlaylistItem],
    needle: &[PlaylistItem],
    index_hint: isize,
) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    let matches_at = |start: usize| -> bool {
        haystack
            .get(start..start + needle.len())
            .is_some_and(|slice| slice.iter().zip(needle).all(|(a, b)| a.id == b.id))
    };
    if index_hint >= 0 && matches_at(index_hint as usize) {
        return Some(index_hint as usize);
    }
    (0..=haystack.len() - needle.len()).find(|&idx| matches_at(idx))
}

fn compare_items_by_criteria(
    a: &PlaylistItem,
    b: &PlaylistItem,
    criteria: &[SortCriterion],
) -> Ordering {
    for criterion in criteria {
        if criterion.key == SortKey::None {
            continue;
        }
        let ord = match criterion.key {
            SortKey::Title => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
            SortKey::Duration => a.duration.cmp(&b.duration),
            SortKey::Artist => a.artist.to_lowercase().cmp(&b.artist.to_lowercase()),
            SortKey::Album => a.album.to_lowercase().cmp(&b.album.to_lowercase()),
            SortKey::AlbumArtist => a
                .album_artist
                .to_lowercase()
                .cmp(&b.album_artist.to_lowercase()),
            SortKey::Genre => a.genre.to_lowercase().cmp(&b.genre.to_lowercase()),
            SortKey::Date => a.date.cmp(&b.date),
            SortKey::TrackNumber => compare_numeric_or_lex(&a.track_number, &b.track_number),
            SortKey::DiscNumber => compare_numeric_or_lex(&a.disc_number, &b.disc_number),
            SortKey::Url => a.url.cmp(&b.url),
            SortKey::Rating => compare_numeric_or_lex(&a.rating, &b.rating),
            SortKey::FileSize => a.file_size.cmp(&b.file_size),
            SortKey::FileModified => a.file_modified.cmp(&b.file_modified),
            SortKey::None => Ordering::Equal,
        };
        if ord != Ordering::Equal {
            return match criterion.order {
                SortOrder::Asc => ord,
                SortOrder::Desc => ord.reverse(),
            };
        }
    }
    Ordering::Equal
}

fn compare_numeric_or_lex(a: &str, b: &str) -> Ordering {
    match (a.trim().parse::<i64>(), b.trim().parse::<i64>()) {
        (Ok(na), Ok(nb)) => na.cmp(&nb),
        _ => a.cmp(b),
    }
}

fn file_uri_to_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let path = if rest.starts_with('/') {
        let trimmed = rest.strip_prefix('/').unwrap_or(rest);
        if trimmed.len() >= 2
            && trimmed.as_bytes()[0].is_ascii_alphabetic()
            && trimmed.as_bytes()[1] == b':'
        {
            trimmed
        } else {
            rest
        }
    } else {
        rest
    };
    Some(percent_decode_lossy(path))
}

fn percent_decode_lossy(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Singleton wrapper bound to the main playlist (`MainPlaylistController` in
/// `playlist_controller.hpp`).
pub struct MainPlaylistController;

static MAIN_PLAYLIST_CONTROLLER: OnceLock<Mutex<Option<PlaylistController>>> = OnceLock::new();

impl MainPlaylistController {
    fn slot() -> &'static Mutex<Option<PlaylistController>> {
        MAIN_PLAYLIST_CONTROLLER.get_or_init(|| Mutex::new(None))
    }

    /// Binds a [`PlaylistController`] as the main singleton instance.
    pub fn set_instance(controller: PlaylistController) -> VlcResult<()> {
        let mut guard = Self::slot()
            .lock()
            .map_err(|_| VlcError::Generic("MainPlaylistController mutex poisoned".to_owned()))?;
        *guard = Some(controller);
        Ok(())
    }

    /// Runs `f` with a shared reference to the bound singleton if present.
    pub fn with_instance<R>(f: impl FnOnce(Option<&PlaylistController>) -> R) -> VlcResult<R> {
        let guard = Self::slot()
            .lock()
            .map_err(|_| VlcError::Generic("MainPlaylistController mutex poisoned".to_owned()))?;
        Ok(f(guard.as_ref()))
    }

    /// Runs `f` with a mutable reference to the bound singleton if present.
    pub fn with_instance_mut<R>(
        f: impl FnOnce(Option<&mut PlaylistController>) -> R,
    ) -> VlcResult<R> {
        let mut guard = Self::slot()
            .lock()
            .map_err(|_| VlcError::Generic("MainPlaylistController mutex poisoned".to_owned()))?;
        Ok(f(guard.as_mut()))
    }

    /// Clears the singleton binding (primarily for lifecycle teardown/tests).
    pub fn clear_instance() -> VlcResult<()> {
        let mut guard = Self::slot()
            .lock()
            .map_err(|_| VlcError::Generic("MainPlaylistController mutex poisoned".to_owned()))?;
        *guard = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enums_and_title_list_match_upstream_contract() {
        assert_eq!(PlaybackRepeat::PLAYBACK_REPEAT_NONE as i32, 0);
        assert_eq!(PlaybackRepeat::PLAYBACK_REPEAT_CURRENT as i32, 1);
        assert_eq!(PlaybackRepeat::PLAYBACK_REPEAT_ALL as i32, 2);
        assert_eq!(PlaybackRepeat::None.toggled(), PlaybackRepeat::All);
        assert_eq!(PlaybackRepeat::All.toggled(), PlaybackRepeat::Current);
        assert_eq!(PlaybackRepeat::Current.toggled(), PlaybackRepeat::None);

        assert_eq!(SortOrder::SORT_ORDER_ASC.switched(), SortOrder::Desc);
        assert_eq!(SortOrder::SORT_ORDER_DESC.switched(), SortOrder::Asc);
        assert_eq!(MediaStopAction::try_from(2), Ok(MediaStopAction::Exit));
        assert!(SortKey::try_from(99).is_err());

        let ctrl = PlaylistController::new(Playlist::new()).unwrap();
        let titles = ctrl.get_sort_key_title_list();
        assert_eq!(titles.len(), 13);
        assert_eq!(titles[0].criteria, SortKey::Title);
        assert_eq!(titles[0].text, "Title");
        assert_eq!(titles[12].criteria, SortKey::FileModified);
        assert_eq!(titles[12].text, "File modified");
        assert!(ctrl.is_initialized());
        assert_eq!(ctrl.get_sort_key(), SortKey::None);
    }

    #[test]
    fn to_media_list_handles_urls_paths_and_invalid_entries() {
        let sources = vec![
            MediaSource::Url("https://example.org/media/song.flac".to_owned()),
            MediaSource::Text("   /tmp/my track.mp3  ".to_owned()),
            MediaSource::Text("   ".to_owned()),
            MediaSource::Url("not-a-valid-scheme".to_owned()),
            MediaSource::Item(PlaylistItem {
                id: 7,
                title: "Existing".to_owned(),
                url: "file:///music/existing.ogg".to_owned(),
                ..PlaylistItem::default()
            }),
        ];

        let list = to_media_list(&sources);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].uri, "https://example.org/media/song.flac");
        assert_eq!(list[0].name, "song.flac");
        assert_eq!(list[1].uri, "file:///tmp/my%20track.mp3");
        assert_eq!(list[1].name, "my%20track.mp3");
        assert_eq!(list[2].uri, "file:///music/existing.ogg");
        assert_eq!(list[2].name, "Existing");
    }

    #[test]
    fn playback_navigation_repeat_and_prev_or_reset() {
        let mut ctrl = PlaylistController::new(Playlist::new()).unwrap();
        ctrl.drain_signals();

        let m1 = Media::new("file:///a/one.mp3", "One");
        let m2 = Media::new("file:///a/two.mp3", "Two");
        ctrl.append(vec![m1, m2], true).unwrap();

        assert!(!ctrl.is_empty());
        assert_eq!(ctrl.count(), 2);
        assert_eq!(ctrl.current_index(), 0);
        assert!(ctrl.has_next());
        assert!(!ctrl.has_prev());
        assert_eq!(ctrl.playback_state().unwrap(), PlaybackState::Playing);

        ctrl.next().unwrap();
        assert_eq!(ctrl.current_index(), 1);
        assert!(ctrl.has_prev());
        assert!(!ctrl.has_next());

        // Above 10ms threshold: prev_or_reset rewinds instead of moving back.
        ctrl.set_playback_time(vlc_tick_from_ms(50)).unwrap();
        ctrl.prev_or_reset().unwrap();
        assert_eq!(ctrl.current_index(), 1);

        // Below 10ms threshold: prev_or_reset goes to previous item.
        ctrl.prev_or_reset().unwrap();
        assert_eq!(ctrl.current_index(), 0);

        ctrl.toggle_repeat_mode().unwrap();
        assert_eq!(ctrl.get_repeat_mode(), PlaybackRepeat::All);
        assert!(ctrl.has_prev());
        assert!(ctrl.has_next());
    }

    #[test]
    fn sort_move_remove_and_m3u8_export() {
        let mut ctrl = PlaylistController::new(Playlist::new()).unwrap();
        let mut m1 = Media::new("file:///dir/b.mp3", "Beta");
        m1.duration = vlc_tick_from_sec(30);
        let mut m2 = Media::new("file:///dir/a.mp3", "Alpha");
        m2.duration = vlc_tick_from_sec(12);
        let mut m3 = Media::new("file:///dir/c.mp3", "Gamma");
        m3.duration = vlc_tick_from_sec(45);

        ctrl.append(vec![m1, m2, m3], false).unwrap();
        ctrl.sort_by_key(SortKey::Title).unwrap();
        assert_eq!(ctrl.get_sort_key(), SortKey::Title);
        assert_eq!(ctrl.get_sort_order(), SortOrder::Asc);

        let m3u = ctrl.export_m3u8().unwrap();
        assert_eq!(
            m3u,
            "#EXTM3U\n#EXTINF:12,Alpha\nfile:///dir/a.mp3\n#EXTINF:30,Beta\nfile:///dir/b.mp3\n#EXTINF:45,Gamma\nfile:///dir/c.mp3\n"
        );

        // Calling sort_by_key with the same key flips to descending.
        ctrl.sort_by_key(SortKey::Title).unwrap();
        assert_eq!(ctrl.get_sort_order(), SortOrder::Desc);
        let first = ctrl.get_playlist().lock().unwrap().items[0].clone();
        assert_eq!(first.title, "Gamma");

        // Moving an item resets sort key to SortKey::None.
        ctrl.move_items(std::slice::from_ref(&first), 3, 0).unwrap();
        assert_eq!(ctrl.get_sort_key(), SortKey::None);
        assert_eq!(ctrl.explore(&first).unwrap(), "/dir");

        ctrl.remove_items(&[first], -1).unwrap();
        assert_eq!(ctrl.count(), 2);
    }

    #[test]
    fn main_playlist_controller_singleton_roundtrip() {
        let ctrl = PlaylistController::new(Playlist::new()).unwrap();
        MainPlaylistController::set_instance(ctrl).unwrap();
        let initialized = MainPlaylistController::with_instance(|c| {
            c.map(|inner| inner.is_initialized()).unwrap_or(false)
        })
        .unwrap();
        assert!(initialized);
        MainPlaylistController::clear_instance().unwrap();
        let empty = MainPlaylistController::with_instance(|c| c.is_none()).unwrap();
        assert!(empty);
    }
}
