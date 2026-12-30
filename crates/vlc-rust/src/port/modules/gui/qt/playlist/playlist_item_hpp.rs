//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/playlist/playlist_item.hpp`.
//!
//! Copyright (C) 2019 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! Upstream provenance: `modules/gui/qt/playlist/playlist_item.hpp`
//! (GPL-2.0-or-later / LGPL-2.1-or-later).

use std::mem::size_of;
use std::sync::{Arc, RwLock};

use crate::prelude::*;

/// Sentinel input duration indicating an indefinite/live stream (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Sentinel input duration indicating an unset duration (`INPUT_DURATION_UNSET`).
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;

/// Metadata key for item title (`vlc_meta_Title`).
pub const META_TITLE: &str = "title";
/// Metadata key for item artist (`vlc_meta_Artist`).
pub const META_ARTIST: &str = "artist";
/// Metadata key for item album (`vlc_meta_Album`).
pub const META_ALBUM: &str = "album";
/// Metadata key for item artwork URL (`vlc_meta_ArtworkURL`).
pub const META_ARTWORK_URL: &str = "artwork_url";

/// Duration value wrapper mirroring Qt's `VLCDuration` (`util/vlctick.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcDuration {
    ticks: VlcTick,
    valid: bool,
}

impl VlcDuration {
    /// Returns an invalid/unset `VlcDuration`.
    pub const fn invalid() -> Self {
        Self {
            ticks: VLC_TICK_INVALID,
            valid: false,
        }
    }

    /// Creates a valid `VlcDuration` from raw VLC ticks.
    pub const fn from_ticks(ticks: VlcTick) -> Self {
        Self { ticks, valid: true }
    }

    /// Creates a `VlcDuration` from milliseconds.
    pub const fn from_ms(ms: i64) -> Self {
        Self::from_ticks(vlc_tick_from_ms(ms))
    }

    /// Converts an `input_item_t::i_duration` value, mapping unset/indefinite
    /// sentinels to an invalid `VlcDuration`.
    pub const fn from_input_duration(duration: VlcTick) -> Self {
        if duration == INPUT_DURATION_INDEFINITE || duration == INPUT_DURATION_UNSET {
            Self::invalid()
        } else {
            Self::from_ticks(duration)
        }
    }

    /// Returns whether this duration holds a valid value.
    pub const fn valid(self) -> bool {
        self.valid
    }

    /// Returns the underlying `VlcTick` value.
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.ticks
    }

    /// Returns the duration in whole milliseconds.
    pub const fn as_ms(self) -> i64 {
        if self.valid {
            ms_from_vlc_tick(self.ticks)
        } else {
            0
        }
    }

    /// Returns the duration in whole seconds.
    pub const fn as_seconds(self) -> i64 {
        if self.valid {
            sec_from_vlc_tick(self.ticks)
        } else {
            0
        }
    }

    /// Returns the duration in fractional seconds.
    pub fn to_secf(self) -> f64 {
        if self.valid {
            self.ticks as f64 / CLOCK_FREQ as f64
        } else {
            0.0
        }
    }
}

/// Pure-Rust representation of `input_item_t` fields consumed by `PlaylistItem`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItem {
    pub name: String,
    pub uri: String,
    pub duration: VlcTick,
    pub preparsed: bool,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new `InputItem` with a URI and display name.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            duration: INPUT_DURATION_UNSET,
            preparsed: false,
            meta: VlcMeta::new(),
        }
    }

    /// Returns whether this input item has been preparsed (`input_item_IsPreparsed`).
    pub const fn is_preparsed(&self) -> bool {
        self.preparsed
    }

    /// Sets the preparsed state of this input item.
    pub fn set_preparsed(&mut self, preparsed: bool) {
        self.preparsed = preparsed;
    }
}

/// Pure-Rust representation of `vlc_playlist_item_t`.
#[derive(Debug)]
pub struct VlcPlaylistItem {
    media: Arc<RwLock<InputItem>>,
}

/// Reference-counted handle to a `VlcPlaylistItem` (`SharedPlaylistItem`).
pub type SharedPlaylistItem = Arc<VlcPlaylistItem>;

impl VlcPlaylistItem {
    /// Allocates a new shared playlist item wrapping `media`.
    pub fn new(media: InputItem) -> SharedPlaylistItem {
        Arc::new(Self {
            media: Arc::new(RwLock::new(media)),
        })
    }

    /// Wraps an existing shared `InputItem`.
    pub fn from_shared_media(media: Arc<RwLock<InputItem>>) -> SharedPlaylistItem {
        Arc::new(Self { media })
    }

    /// Returns the underlying media item (`vlc_playlist_item_GetMedia`).
    pub fn get_media(&self) -> Arc<RwLock<InputItem>> {
        Arc::clone(&self.media)
    }
}

#[derive(Debug, Default)]
struct PlaylistItemData {
    item: Option<SharedPlaylistItem>,
    selected: bool,
    title: String,
    artist: String,
    album: String,
    artwork: String,
    duration: VlcDuration,
    url: String,
}

/// Playlist item wrapper (`PlaylistItem` in `modules/gui/qt/playlist/playlist_item.hpp`).
///
/// Holds both the `SharedPlaylistItem` and cached metadata captured while the
/// play queue item is synchronized, so fields can be read without re-locking the
/// underlying `InputItem`. Cloning shares the underlying data (`QExplicitlySharedDataPointer`).
#[derive(Debug, Clone)]
pub struct PlaylistItem {
    d: Arc<RwLock<PlaylistItemData>>,
}

// Mirrors upstream `static_assert(sizeof(PlaylistItem) == sizeof(void *))`.
const _: () = assert!(size_of::<PlaylistItem>() == size_of::<*const ()>());

impl Default for PlaylistItem {
    fn default() -> Self {
        Self::new(None)
    }
}

impl PlaylistItem {
    /// Constructs a `PlaylistItem`, synchronizing cached metadata if `item` is `Some`.
    pub fn new(item: Option<SharedPlaylistItem>) -> Self {
        let has_item = item.is_some();
        let mut wrapper = Self {
            d: Arc::new(RwLock::new(PlaylistItemData {
                item,
                ..PlaylistItemData::default()
            })),
        };
        if has_item {
            let _ = wrapper.sync();
        }
        wrapper
    }

    /// Returns `true` if this wrapper references an underlying playlist item (`operator bool()`).
    pub fn is_valid(&self) -> bool {
        let guard = self.d.read().unwrap_or_else(|e| e.into_inner());
        guard.item.is_some()
    }

    /// Returns whether the underlying media item is preparsed.
    pub fn preparsed(&self) -> bool {
        let Some(media_lock) = self.input_item() else {
            return false;
        };
        let media = media_lock.read().unwrap_or_else(|e| e.into_inner());
        media.is_preparsed()
    }

    /// Returns a handle to the underlying `VlcPlaylistItem` (`raw()`).
    pub fn raw(&self) -> Option<SharedPlaylistItem> {
        let guard = self.d.read().unwrap_or_else(|e| e.into_inner());
        guard.item.as_ref().map(Arc::clone)
    }

    /// Returns a handle to the underlying `InputItem` (`inputItem()`).
    pub fn input_item(&self) -> Option<Arc<RwLock<InputItem>>> {
        self.raw().map(|item| item.get_media())
    }

    /// Returns whether this item is selected in the playlist model.
    pub fn is_selected(&self) -> bool {
        let guard = self.d.read().unwrap_or_else(|e| e.into_inner());
        guard.selected
    }

    /// Updates the selection flag on the shared item data.
    pub fn set_selected(&mut self, selected: bool) {
        let mut guard = self.d.write().unwrap_or_else(|e| e.into_inner());
        guard.selected = selected;
    }

    /// Returns the cached title (`getTitle()`).
    pub fn get_title(&self) -> String {
        let guard = self.d.read().unwrap_or_else(|e| e.into_inner());
        guard.title.clone()
    }

    /// Returns the cached artist (`getArtist()`).
    pub fn get_artist(&self) -> String {
        let guard = self.d.read().unwrap_or_else(|e| e.into_inner());
        guard.artist.clone()
    }

    /// Returns the cached album (`getAlbum()`).
    pub fn get_album(&self) -> String {
        let guard = self.d.read().unwrap_or_else(|e| e.into_inner());
        guard.album.clone()
    }

    /// Returns the cached artwork URL (`getArtwork()`).
    pub fn get_artwork(&self) -> String {
        let guard = self.d.read().unwrap_or_else(|e| e.into_inner());
        guard.artwork.clone()
    }

    /// Returns the cached duration (`getDuration()`).
    pub fn get_duration(&self) -> VlcDuration {
        let guard = self.d.read().unwrap_or_else(|e| e.into_inner());
        guard.duration
    }

    /// Returns the cached media URL (`getUrl()`).
    pub fn get_url(&self) -> String {
        let guard = self.d.read().unwrap_or_else(|e| e.into_inner());
        guard.url.clone()
    }

    /// Synchronizes cached metadata, URL, and duration from the underlying `InputItem`.
    pub fn sync(&mut self) -> VlcResult<()> {
        let Some(media_lock) = self.input_item() else {
            return Err(VlcError::NoObj);
        };

        let (duration, url, title, artist, album, artwork) = {
            let media = media_lock.read().unwrap_or_else(|e| e.into_inner());
            let duration = VlcDuration::from_input_duration(media.duration);
            let url = media.uri.clone();
            let title = match media.meta.get(META_TITLE) {
                Some(t) if !t.is_empty() => t.to_owned(),
                _ => media.name.clone(),
            };
            let artist = media.meta.get(META_ARTIST).unwrap_or_default().to_owned();
            let album = media.meta.get(META_ALBUM).unwrap_or_default().to_owned();
            let artwork = media
                .meta
                .get(META_ARTWORK_URL)
                .unwrap_or_default()
                .to_owned();
            (duration, url, title, artist, album, artwork)
        };

        let mut guard = self.d.write().unwrap_or_else(|e| e.into_inner());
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
    fn playlist_item_pointer_size_and_empty_state() {
        assert_eq!(size_of::<PlaylistItem>(), size_of::<*const ()>());

        let mut empty = PlaylistItem::default();
        assert!(!empty.is_valid());
        assert!(!empty.preparsed());
        assert!(empty.raw().is_none());
        assert!(empty.input_item().is_none());
        assert!(!empty.is_selected());
        assert_eq!(empty.get_title(), "");
        assert!(!empty.get_duration().valid());
        assert_eq!(empty.sync(), Err(VlcError::NoObj));
    }

    #[test]
    fn playlist_item_sync_and_title_fallback() {
        let mut media = InputItem::new("file:///music/track01.flac", "track01.flac");
        media.duration = vlc_tick_from_sec(125);
        media.meta.set(META_ARTIST, "VideoLAN Ensemble");
        media.meta.set(META_ALBUM, "Cone Sessions");
        media.meta.set(META_ARTWORK_URL, "file:///music/cover.jpg");

        let shared = VlcPlaylistItem::new(media);
        let item = PlaylistItem::new(Some(shared));

        assert!(item.is_valid());
        assert!(!item.preparsed());
        assert_eq!(item.get_url(), "file:///music/track01.flac");
        // No META_TITLE set -> falls back to InputItem::name
        assert_eq!(item.get_title(), "track01.flac");
        assert_eq!(item.get_artist(), "VideoLAN Ensemble");
        assert_eq!(item.get_album(), "Cone Sessions");
        assert_eq!(item.get_artwork(), "file:///music/cover.jpg");
        assert!(item.get_duration().valid());
        assert_eq!(item.get_duration().as_seconds(), 125);
    }

    #[test]
    fn playlist_item_explicit_sharing_and_resync() {
        let media = InputItem::new("https://example.org/stream.opus", "Live Stream");
        let shared = VlcPlaylistItem::new(media);

        let mut item_a = PlaylistItem::new(Some(shared));
        let item_b = item_a.clone();

        item_a.set_selected(true);
        assert!(item_b.is_selected());

        if let Some(media_lock) = item_a.input_item() {
            let mut m = media_lock.write().unwrap_or_else(|e| e.into_inner());
            m.meta.set(META_TITLE, "Evening Broadcast");
            m.duration = INPUT_DURATION_INDEFINITE;
            m.set_preparsed(true);
        }

        assert_eq!(item_a.sync(), Ok(()));
        assert_eq!(item_b.get_title(), "Evening Broadcast");
        assert!(!item_b.get_duration().valid());
        assert!(item_b.preparsed());
    }

    #[test]
    fn duration_conversions_and_sentinels() {
        assert!(!VlcDuration::from_input_duration(INPUT_DURATION_INDEFINITE).valid());
        assert!(!VlcDuration::from_input_duration(INPUT_DURATION_UNSET).valid());
        assert_eq!(VlcDuration::invalid().as_ms(), 0);
        assert_eq!(VlcDuration::invalid().to_secf(), 0.0);

        let d = VlcDuration::from_ms(2_500);
        assert!(d.valid());
        assert_eq!(d.as_ms(), 2_500);
        assert_eq!(d.as_seconds(), 2);
        assert!((d.to_secf() - 2.5).abs() < 1e-9);
    }
}
