//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/playlist/playlist_item.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/playlist/playlist_item.cpp` (and companion declarations in `playlist_item.hpp`)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (upstream Qt playlist module; part of the VLC tree licensed under
//!   LGPL-2.1-or-later / GPL-2.0-or-later).

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Placeholder duration for items with no known duration at creation time (`INPUT_DURATION_UNSET`).
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;

/// Item with a known indefinite duration, e.g. live/continuous source (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Metadata key matching `vlc_meta_Title`.
pub const VLC_META_TITLE: &str = "title";
/// Metadata key matching `vlc_meta_Artist`.
pub const VLC_META_ARTIST: &str = "artist";
/// Metadata key matching `vlc_meta_Album`.
pub const VLC_META_ALBUM: &str = "album";
/// Metadata key matching `vlc_meta_ArtworkURL`.
pub const VLC_META_ARTWORK_URL: &str = "artwork_url";

/// Pure-Rust representation of Qt `VLCDuration` (`modules/gui/qt/util/vlctick.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct VlcDuration {
    ticks: VlcTick,
    valid: bool,
}

impl Default for VlcDuration {
    fn default() -> Self {
        Self {
            ticks: VLC_TICK_INVALID,
            valid: false,
        }
    }
}

impl VlcDuration {
    /// Creates an unset/invalid duration (`VLCDuration{}`).
    pub const fn unset() -> Self {
        Self {
            ticks: VLC_TICK_INVALID,
            valid: false,
        }
    }

    /// Creates a valid duration from a `VlcTick` value (`VLCDuration(vlc_tick_t)`).
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks, valid: true }
    }

    /// Creates a duration from milliseconds (`VLCDuration::fromMS`).
    pub const fn from_ms(ms: i64) -> Self {
        Self::from_ticks(vlc_tick_from_ms(ms))
    }

    /// Converts a raw `input_item_t::i_duration` value into a `VlcDuration`,
    /// treating `INPUT_DURATION_UNSET` and `INPUT_DURATION_INDEFINITE` as invalid.
    pub const fn from_input_duration(duration: VlcTick) -> Self {
        if duration == INPUT_DURATION_INDEFINITE || duration == INPUT_DURATION_UNSET {
            Self::unset()
        } else {
            Self::from_ticks(duration)
        }
    }

    /// Returns whether this duration holds a valid finite value.
    pub const fn valid(self) -> bool {
        self.valid
    }

    /// Returns the underlying `VlcTick` value.
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    /// Returns the duration in whole milliseconds (truncated toward zero).
    pub const fn as_milliseconds(self) -> i64 {
        if self.valid {
            ms_from_vlc_tick(self.ticks)
        } else {
            0
        }
    }

    /// Returns the duration in whole seconds (truncated toward zero).
    pub const fn as_seconds(self) -> i64 {
        if self.valid {
            sec_from_vlc_tick(self.ticks)
        } else {
            0
        }
    }
}

/// Internal state of an upstream `input_item_t` guarded by `lock`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemState {
    pub name: Option<String>,
    pub uri: Option<String>,
    pub duration: VlcTick,
    pub meta: Option<VlcMeta>,
    pub preparsed: bool,
}

impl Default for InputItemState {
    fn default() -> Self {
        Self {
            name: None,
            uri: None,
            duration: INPUT_DURATION_UNSET,
            meta: None,
            preparsed: false,
        }
    }
}

/// Pure-Rust representation of `input_item_t` with its per-item mutex (`media->lock`).
#[derive(Debug, Default)]
pub struct InputItem {
    lock: Mutex<InputItemState>,
}

impl InputItem {
    /// Creates a new `InputItem` with the given name, URI, and duration.
    pub fn new(
        name: Option<String>,
        uri: Option<String>,
        duration: VlcTick,
    ) -> Self {
        Self {
            lock: Mutex::new(InputItemState {
                name,
                uri,
                duration,
                meta: None,
                preparsed: false,
            }),
        }
    }

    /// Attaches or replaces the metadata map on this input item.
    pub fn set_meta(&self, meta: Option<VlcMeta>) -> VlcResult<()> {
        let mut guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("input item mutex poisoned".to_string()))?;
        guard.meta = meta;
        Ok(())
    }

    /// Updates the preparsed flag (`input_item_IsPreparsed`).
    pub fn set_preparsed(&self, preparsed: bool) -> VlcResult<()> {
        let mut guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("input item mutex poisoned".to_string()))?;
        guard.preparsed = preparsed;
        Ok(())
    }

    /// Updates the duration, URI, or name under the item lock.
    pub fn update(
        &self,
        name: Option<String>,
        uri: Option<String>,
        duration: VlcTick,
    ) -> VlcResult<()> {
        let mut guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("input item mutex poisoned".to_string()))?;
        guard.name = name;
        guard.uri = uri;
        guard.duration = duration;
        Ok(())
    }

    /// Returns whether this item has been preparsed (`input_item_IsPreparsed`).
    pub fn is_preparsed(&self) -> bool {
        self.lock.lock().map(|g| g.preparsed).unwrap_or(false)
    }

    /// Reads a consistent snapshot of the locked `InputItemState`.
    pub fn snapshot(&self) -> VlcResult<InputItemState> {
        let guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("input item mutex poisoned".to_string()))?;
        Ok(guard.clone())
    }
}

/// Pure-Rust representation of `vlc_playlist_item_t` wrapping an `InputItem`.
#[derive(Debug)]
pub struct VlcPlaylistItem {
    media: Arc<InputItem>,
}

impl VlcPlaylistItem {
    /// Creates a new playlist item wrapping the given `InputItem`.
    pub fn new(media: Arc<InputItem>) -> Self {
        Self { media }
    }

    /// Returns the underlying media (`vlc_playlist_item_GetMedia`).
    pub fn media(&self) -> &Arc<InputItem> {
        &self.media
    }
}

/// Cached UI-thread snapshot fields (`PlaylistItem::Data`).
#[derive(Debug, Clone, Default)]
struct PlaylistItemData {
    item: Option<Arc<VlcPlaylistItem>>,
    selected: bool,
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    artwork: Option<String>,
    duration: VlcDuration,
    url: Option<String>,
}

/// Playlist item wrapper (`PlaylistItem`).
///
/// Holds both a reference-counted `VlcPlaylistItem` and cached metadata/duration
/// fields synchronized from the underlying `InputItem` while its lock is held,
/// so getters can read cached values without contention.
#[derive(Debug, Clone)]
pub struct PlaylistItem {
    d: Arc<Mutex<PlaylistItemData>>,
}

impl Default for PlaylistItem {
    fn default() -> Self {
        Self::new(None)
    }
}

impl PlaylistItem {
    /// Constructs a `PlaylistItem`, synchronizing cached metadata immediately
    /// when `item` is `Some`.
    pub fn new(item: Option<Arc<VlcPlaylistItem>>) -> Self {
        let mut data = PlaylistItemData::default();
        if let Some(ref playlist_item) = item {
            data.item = Some(Arc::clone(playlist_item));
        }
        let instance = Self {
            d: Arc::new(Mutex::new(data)),
        };
        if item.is_some() {
            let _ = instance.sync();
        }
        instance
    }

    /// Returns `true` if a backing `VlcPlaylistItem` is attached (`operator bool()`).
    pub fn is_valid(&self) -> bool {
        self.d
            .lock()
            .map(|guard| guard.item.is_some())
            .unwrap_or(false)
    }

    /// Returns the underlying `VlcPlaylistItem` handle (`PlaylistItem::raw()`).
    pub fn raw(&self) -> Option<Arc<VlcPlaylistItem>> {
        self.d.lock().ok().and_then(|guard| guard.item.clone())
    }

    /// Returns the underlying `InputItem` handle (`PlaylistItem::inputItem()`).
    pub fn input_item(&self) -> Option<Arc<InputItem>> {
        self.raw().map(|item| Arc::clone(item.media()))
    }

    /// Returns whether the backing media has been preparsed (`PlaylistItem::preparsed()`).
    pub fn preparsed(&self) -> bool {
        self.input_item()
            .map(|media| media.is_preparsed())
            .unwrap_or(false)
    }

    /// Returns whether this item is selected (`PlaylistItem::isSelected()`).
    pub fn is_selected(&self) -> bool {
        self.d.lock().map(|guard| guard.selected).unwrap_or(false)
    }

    /// Sets selection state (`PlaylistItem::setSelected(bool)`).
    pub fn set_selected(&self, selected: bool) {
        if let Ok(mut guard) = self.d.lock() {
            guard.selected = selected;
        }
    }

    /// Returns the cached title (`PlaylistItem::getTitle()`).
    pub fn get_title(&self) -> Option<String> {
        self.d.lock().ok().and_then(|guard| guard.title.clone())
    }

    /// Returns the cached artist (`PlaylistItem::getArtist()`).
    pub fn get_artist(&self) -> Option<String> {
        self.d.lock().ok().and_then(|guard| guard.artist.clone())
    }

    /// Returns the cached album (`PlaylistItem::getAlbum()`).
    pub fn get_album(&self) -> Option<String> {
        self.d.lock().ok().and_then(|guard| guard.album.clone())
    }

    /// Returns the cached artwork URL string (`PlaylistItem::getArtwork()`).
    pub fn get_artwork(&self) -> Option<String> {
        self.d.lock().ok().and_then(|guard| guard.artwork.clone())
    }

    /// Returns the cached duration (`PlaylistItem::getDuration()`).
    pub fn get_duration(&self) -> VlcDuration {
        self.d
            .lock()
            .map(|guard| guard.duration)
            .unwrap_or_default()
    }

    /// Returns the cached URL string (`PlaylistItem::getUrl()`).
    pub fn get_url(&self) -> Option<String> {
        self.d.lock().ok().and_then(|guard| guard.url.clone())
    }

    /// Synchronizes cached fields from the underlying `InputItem` (`PlaylistItem::sync()`).
    ///
    /// Locks the media snapshot without holding the `PlaylistItem` lock at the same time,
    /// clears indefinite/unset durations, copies URI and metadata fields, and falls back
    /// to `media.name` when no title metadata is present.
    pub fn sync(&self) -> VlcResult<()> {
        let media = self.input_item().ok_or(VlcError::NoObj)?;
        let snapshot = media.snapshot()?;

        let duration = VlcDuration::from_input_duration(snapshot.duration);
        let url = snapshot.uri;

        let mut title = None;
        let mut artist = None;
        let mut album = None;
        let mut artwork = None;

        if let Some(ref meta) = snapshot.meta {
            title = meta.get(VLC_META_TITLE).map(str::to_owned);
            artist = meta.get(VLC_META_ARTIST).map(str::to_owned);
            album = meta.get(VLC_META_ALBUM).map(str::to_owned);
            artwork = meta.get(VLC_META_ARTWORK_URL).map(str::to_owned);
        }

        if title.is_none() {
            // If there is no title, use the item name
            title = snapshot.name;
        }

        let mut guard = self
            .d
            .lock()
            .map_err(|_| VlcError::Generic("playlist item mutex poisoned".to_string()))?;
        guard.duration = duration;
        guard.url = url;
        guard.title = title;
        guard.artist = artist;
        guard.album = album;
        guard.artwork = artwork;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_playlist_item_defaults() {
        let item = PlaylistItem::new(None);
        assert!(!item.is_valid());
        assert!(!item.preparsed());
        assert!(!item.is_selected());
        assert_eq!(item.get_title(), None);
        assert_eq!(item.get_artist(), None);
        assert_eq!(item.get_album(), None);
        assert_eq!(item.get_artwork(), None);
        assert_eq!(item.get_url(), None);
        assert!(!item.get_duration().valid());
        assert_eq!(item.sync(), Err(VlcError::NoObj));

        item.set_selected(true);
        assert!(item.is_selected());
    }

    #[test]
    fn sync_populates_metadata_and_duration() {
        let media = Arc::new(InputItem::new(
            Some("fallback_name.mkv".to_string()),
            Some("file:///media/video.mkv".to_string()),
            vlc_tick_from_sec(125),
        ));
        let mut meta = VlcMeta::new();
        meta.set(VLC_META_TITLE, "Concert");
        meta.set(VLC_META_ARTIST, "Ensemble");
        meta.set(VLC_META_ALBUM, "Live 2026");
        meta.set(VLC_META_ARTWORK_URL, "file:///media/cover.jpg");
        media.set_meta(Some(meta)).unwrap();
        media.set_preparsed(true).unwrap();

        let pl_item = Arc::new(VlcPlaylistItem::new(Arc::clone(&media)));
        let item = PlaylistItem::new(Some(pl_item));

        assert!(item.is_valid());
        assert!(item.preparsed());
        assert_eq!(item.get_title().as_deref(), Some("Concert"));
        assert_eq!(item.get_artist().as_deref(), Some("Ensemble"));
        assert_eq!(item.get_album().as_deref(), Some("Live 2026"));
        assert_eq!(item.get_artwork().as_deref(), Some("file:///media/cover.jpg"));
        assert_eq!(item.get_url().as_deref(), Some("file:///media/video.mkv"));
        assert!(item.get_duration().valid());
        assert_eq!(item.get_duration().as_seconds(), 125);
        assert_eq!(item.get_duration().as_milliseconds(), 125_000);
    }

    #[test]
    fn sync_falls_back_to_name_and_handles_indefinite_unset_durations() {
        let media = Arc::new(InputItem::new(
            Some("Live Stream".to_string()),
            Some("https://example.org/live.m3u8".to_string()),
            INPUT_DURATION_INDEFINITE,
        ));
        let pl_item = Arc::new(VlcPlaylistItem::new(Arc::clone(&media)));
        let item = PlaylistItem::new(Some(pl_item));

        assert_eq!(item.get_title().as_deref(), Some("Live Stream"));
        assert!(!item.get_duration().valid());
        assert_eq!(item.get_duration(), VlcDuration::unset());

        // Switching to unset duration preserves invalid duration, while explicit ms works.
        media
            .update(
                Some("Updated Name".to_string()),
                Some("https://example.org/vod.mp4".to_string()),
                INPUT_DURATION_UNSET,
            )
            .unwrap();
        item.sync().unwrap();
        assert!(!item.get_duration().valid());
        assert_eq!(item.get_title().as_deref(), Some("Updated Name"));

        media
            .update(
                Some("Updated Name".to_string()),
                Some("https://example.org/vod.mp4".to_string()),
                vlc_tick_from_ms(4500),
            )
            .unwrap();
        item.sync().unwrap();
        assert!(item.get_duration().valid());
        assert_eq!(item.get_duration().as_milliseconds(), 4500);
    }

    #[test]
    fn cloned_playlist_item_shares_data_handle() {
        let media = Arc::new(InputItem::new(
            Some("Track 1".to_string()),
            Some("file:///track1.flac".to_string()),
            vlc_tick_from_sec(180),
        ));
        let item_a = PlaylistItem::new(Some(Arc::new(VlcPlaylistItem::new(media))));
        let item_b = item_a.clone();

        item_a.set_selected(true);
        assert!(item_b.is_selected());
        assert_eq!(item_b.get_title().as_deref(), Some("Track 1"));
    }
}
