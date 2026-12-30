//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/playqueue/VLCPlayQueueItem.m`
//! (with interface declarations from `VLCPlayQueueItem.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/playqueue/VLCPlayQueueItem.m`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Pasteboard UTI used when dragging playlist items on macOS
/// (`VLCPlaylistItemPasteboardType`).
pub const VLC_PLAYLIST_ITEM_PASTEBOARD_TYPE: &str = "org.videolan.vlc.playlistitemtype";

/// Metadata key for artist name (`vlc_meta_Artist`).
pub const VLC_META_ARTIST: &str = "artist";

/// Metadata key for album name (`vlc_meta_Album`).
pub const VLC_META_ALBUM: &str = "album";

/// Metadata key for artwork URL (`vlc_meta_ArtworkURL`).
pub const VLC_META_ARTWORK_URL: &str = "artwork_url";

/// Pure-Rust representation of VLC's `input_item_t` / `VLCInputItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItem {
    pub name: String,
    pub uri: Option<String>,
    pub duration: VlcTick,
    pub meta: Option<VlcMeta>,
}

impl Default for VlcInputItem {
    fn default() -> Self {
        Self {
            name: String::new(),
            uri: None,
            duration: VLC_TICK_INVALID,
            meta: None,
        }
    }
}

impl VlcInputItem {
    /// Creates a new input item with the given display name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// Creates a new input item with name, optional URI, duration, and optional metadata.
    pub fn with_details(
        name: impl Into<String>,
        uri: Option<String>,
        duration: VlcTick,
        meta: Option<VlcMeta>,
    ) -> Self {
        Self {
            name: name.into(),
            uri,
            duration,
            meta,
        }
    }

    /// Returns the item's URI (`input_item_GetURI`).
    pub fn uri(&self) -> Option<&str> {
        self.uri.as_deref()
    }
}

/// Pure-Rust representation of VLC's reference-counted `vlc_playlist_item_t`.
#[derive(Debug, Clone)]
pub struct VlcPlaylistItem {
    id: u64,
    media: Option<Arc<Mutex<VlcInputItem>>>,
}

impl VlcPlaylistItem {
    /// Creates a new playlist item wrapping an optional thread-safe input item.
    pub fn new(id: u64, media: Option<Arc<Mutex<VlcInputItem>>>) -> Self {
        Self { id, media }
    }

    /// Returns the unique playlist item identifier (`vlc_playlist_item_GetId`).
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns the underlying input item handle (`vlc_playlist_item_GetMedia`).
    pub fn media(&self) -> Option<Arc<Mutex<VlcInputItem>>> {
        self.media.as_ref().map(Arc::clone)
    }
}

/// Pure-Rust representation of `VLCMediaLibraryMediaItem` looked up by URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryMediaItem {
    pub url: String,
}

impl VlcMediaLibraryMediaItem {
    /// Resolves a media library descriptor for the given URL (`mediaItemForURL:`).
    pub fn for_url(url: impl Into<String>) -> Option<Self> {
        let url = url.into();
        if url.is_empty() {
            None
        } else {
            Some(Self { url })
        }
    }
}

/// Converts a `file://` URI to a local filesystem path (`vlc_uri2path`).
///
/// Supports empty host (`file:///...`) and `localhost` (`file://localhost/...`),
/// strips any query (`?`) or fragment (`#`), percent-decodes `%XX` sequences,
/// and rejects embedded NUL bytes, malformed escapes, or non-`file` schemes.
pub fn vlc_uri2path(uri: &str) -> Option<String> {
    let prefix = uri.get(..7)?;
    if !prefix.eq_ignore_ascii_case("file://") {
        return None;
    }

    let after_scheme = &uri[7..];
    let without_suffix = after_scheme
        .split(['?', '#'])
        .next()
        .unwrap_or(after_scheme);

    let slash_pos = without_suffix.find('/')?;
    let host = &without_suffix[..slash_pos];
    if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
        return None;
    }

    let raw_path = &without_suffix[slash_pos..];
    percent_decode_utf8(raw_path)
}

fn percent_decode_utf8(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hi = *bytes.get(i + 1)?;
            let lo = *bytes.get(i + 2)?;
            let decoded = (hex_val(hi)? << 4) | hex_val(lo)?;
            if decoded == 0 {
                return None;
            }
            out.push(decoded);
            i += 3;
        } else {
            if bytes[i] == 0 {
                return None;
            }
            out.push(bytes[i]);
            i += 1;
        }
    }

    String::from_utf8(out).ok()
}

const fn hex_val(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Pure-Rust port of `VLCPlayQueueItem`.
///
/// Holds an `Arc<VlcPlaylistItem>` (mirroring `vlc_playlist_item_Hold` /
/// `vlc_playlist_item_Release`) and caches display metadata extracted from the
/// underlying `VlcInputItem`.
#[derive(Debug, Clone)]
pub struct VlcPlayQueueItem {
    playlist_item: Option<Arc<VlcPlaylistItem>>,
    pub title: String,
    pub duration: VlcTick,
    pub artist_name: Option<String>,
    pub album_name: Option<String>,
    artwork_url: Option<String>,
}

impl VlcPlayQueueItem {
    /// Initializes a play queue item from a playlist item and populates its
    /// cached representation (`initWithPlaylistItem:`).
    pub fn new(playlist_item: Arc<VlcPlaylistItem>) -> Self {
        let mut item = Self {
            playlist_item: Some(playlist_item),
            title: String::new(),
            duration: VLC_TICK_INVALID,
            artist_name: None,
            album_name: None,
            artwork_url: None,
        };
        let _ = item.update_representation();
        item
    }

    /// Fallible constructor returning an error when `playlist_item` is missing
    /// or its representation cannot be refreshed.
    pub fn try_new(playlist_item: Option<Arc<VlcPlaylistItem>>) -> VlcResult<Self> {
        let playlist_item = playlist_item.ok_or(VlcError::NoObj)?;
        let mut item = Self {
            playlist_item: Some(playlist_item),
            title: String::new(),
            duration: VLC_TICK_INVALID,
            artist_name: None,
            album_name: None,
            artwork_url: None,
        };
        item.update_representation()?;
        Ok(item)
    }

    /// Returns the retained playlist item (`playlistItem`).
    pub fn playlist_item(&self) -> Option<&Arc<VlcPlaylistItem>> {
        self.playlist_item.as_ref()
    }

    /// Returns the unique identifier of the underlying playlist item (`uniqueID`).
    pub fn unique_id(&self) -> u64 {
        self.playlist_item.as_ref().map_or(0, |item| item.id())
    }

    /// Returns the underlying input item (`inputItem`).
    pub fn input_item(&self) -> Option<Arc<Mutex<VlcInputItem>>> {
        self.playlist_item
            .as_ref()
            .and_then(|item| item.media())
    }

    /// Returns the associated media library descriptor for `self.url()` (`mediaLibraryItem`).
    pub fn media_library_item(&self) -> Option<VlcMediaLibraryMediaItem> {
        self.url().and_then(VlcMediaLibraryMediaItem::for_url)
    }

    /// Returns the cached artwork URL if present (`artworkURL`).
    pub fn artwork_url(&self) -> Option<&str> {
        self.artwork_url.as_deref()
    }

    /// Refreshes cached title, duration, artist, album, and artwork URL from the
    /// underlying input item (`updateRepresentation`).
    pub fn update_representation(&mut self) -> VlcResult<()> {
        let media_arc = self.input_item().ok_or(VlcError::NoObj)?;
        let media = media_arc
            .lock()
            .map_err(|_| VlcError::Generic("input item mutex poisoned".to_string()))?;

        self.title = media.name.clone();
        self.duration = media.duration;

        if let Some(ref meta) = media.meta {
            self.artist_name = meta.get(VLC_META_ARTIST).map(str::to_owned);
            self.album_name = meta.get(VLC_META_ALBUM).map(str::to_owned);

            if let Some(artwork) = meta.get(VLC_META_ARTWORK_URL) {
                if artwork.chars().count() > 1 {
                    self.artwork_url = Some(artwork.to_owned());
                }
            }
        }

        Ok(())
    }

    /// Returns the item's URI string if available (`url`).
    pub fn url(&self) -> Option<String> {
        let media_arc = self.input_item()?;
        let media = media_arc.lock().ok()?;
        let uri = media.uri()?.trim();
        if uri.is_empty() {
            None
        } else {
            Some(uri.to_owned())
        }
    }

    /// Returns the decoded local filesystem path if the item's URI is a `file://` URI (`path`).
    pub fn path(&self) -> Option<String> {
        self.url().and_then(|uri| vlc_uri2path(&uri))
    }
}

impl fmt::Display for VlcPlayQueueItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "item {:p}, title: {} duration {}",
            self, self.title, self.duration
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_sample_item(uri: Option<&str>, artwork: Option<&str>) -> VlcPlayQueueItem {
        let mut meta = VlcMeta::new();
        meta.set(VLC_META_ARTIST, "VLC Ensemble");
        meta.set(VLC_META_ALBUM, "Nightly Builds");
        if let Some(art) = artwork {
            meta.set(VLC_META_ARTWORK_URL, art);
        }

        let input = Arc::new(Mutex::new(VlcInputItem::with_details(
            "Track 01",
            uri.map(str::to_owned),
            vlc_tick_from_sec(185),
            Some(meta),
        )));
        let playlist_item = Arc::new(VlcPlaylistItem::new(42, Some(input)));
        VlcPlayQueueItem::new(playlist_item)
    }

    #[test]
    fn test_init_and_metadata_representation() {
        let item = make_sample_item(
            Some("file:///Users/demo/Music/Track%2001.flac"),
            Some("file:///Users/demo/Covers/cover.png"),
        );

        assert_eq!(VLC_PLAYLIST_ITEM_PASTEBOARD_TYPE, "org.videolan.vlc.playlistitemtype");
        assert_eq!(item.unique_id(), 42);
        assert_eq!(item.title, "Track 01");
        assert_eq!(item.duration, 185 * CLOCK_FREQ);
        assert_eq!(item.artist_name.as_deref(), Some("VLC Ensemble"));
        assert_eq!(item.album_name.as_deref(), Some("Nightly Builds"));
        assert_eq!(
            item.artwork_url(),
            Some("file:///Users/demo/Covers/cover.png")
        );
        assert_eq!(
            item.media_library_item().map(|m| m.url),
            Some("file:///Users/demo/Music/Track%2001.flac".to_string())
        );

        let desc = item.to_string();
        assert!(desc.contains("title: Track 01"));
        assert!(desc.contains("duration 185000000"));
    }

    #[test]
    fn test_artwork_url_length_threshold() {
        let short_art = make_sample_item(None, Some("/"));
        assert_eq!(short_art.artwork_url(), None);

        let empty_art = make_sample_item(None, Some(""));
        assert_eq!(empty_art.artwork_url(), None);

        let valid_art = make_sample_item(None, Some("ab"));
        assert_eq!(valid_art.artwork_url(), Some("ab"));
    }

    #[test]
    fn test_url_and_path_conversion() {
        let local_item = make_sample_item(Some("file:///Users/alice/My%20Video.mp4"), None);
        assert_eq!(
            local_item.url().as_deref(),
            Some("file:///Users/alice/My%20Video.mp4")
        );
        assert_eq!(
            local_item.path().as_deref(),
            Some("/Users/alice/My Video.mp4")
        );

        assert_eq!(
            vlc_uri2path("FILE://localhost/tmp/test%231.mkv?t=10#frag"),
            Some("/tmp/test#1.mkv".to_string())
        );
        assert_eq!(vlc_uri2path("https://example.org/stream.m3u8"), None);
        assert_eq!(vlc_uri2path("file://remote-host/share/file.mp3"), None);
        assert_eq!(vlc_uri2path("file:///bad%ZZescape.mp3"), None);
        assert_eq!(vlc_uri2path("file:///nul%00byte.mp3"), None);
    }

    #[test]
    fn test_live_update_representation_and_missing_media() {
        let mut item = make_sample_item(Some("https://example.org/live.ts"), None);
        assert_eq!(item.path(), None);

        {
            let media_arc = item.input_item().expect("media should exist");
            let mut media = media_arc.lock().expect("mutex should not be poisoned");
            media.name = "Updated Stream".to_string();
            media.duration = vlc_tick_from_ms(2_500);
            let mut new_meta = VlcMeta::new();
            new_meta.set(VLC_META_ARTIST, "New Artist");
            media.meta = Some(new_meta);
        }

        item.update_representation().expect("update should succeed");
        assert_eq!(item.title, "Updated Stream");
        assert_eq!(ms_from_vlc_tick(item.duration), 2_500);
        assert_eq!(item.artist_name.as_deref(), Some("New Artist"));
        assert_eq!(item.album_name, None);

        let err = VlcPlayQueueItem::try_new(None).unwrap_err();
        assert_eq!(err, VlcError::NoObj);
    }
}
