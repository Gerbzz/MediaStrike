//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/playqueue/VLCPlayQueueItem.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/playqueue/VLCPlayQueueItem.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later
//!
//! Models the macOS play queue item interface (`VLCPlayQueueItem`) and its
//! pasteboard drag-and-drop identifier (`VLCPlaylistItemPasteboardType`)
//! using safe, self-contained Rust types.

use std::fmt;

use crate::prelude::*;

/// Pasteboard UTI used when dragging and dropping `VLCPlayQueueItem` rows.
pub const VLC_PLAYLIST_ITEM_PASTEBOARD_TYPE: &str = "org.videolan.vlc.playlistitemtype";

/// Upstream Objective-C symbol alias for [`VLC_PLAYLIST_ITEM_PASTEBOARD_TYPE`].
#[allow(non_upper_case_globals)]
pub const VLCPlaylistItemPasteboardType: &str = VLC_PLAYLIST_ITEM_PASTEBOARD_TYPE;

/// Standard metadata key names used when reading `VlcMeta` fields.
pub const META_KEY_ARTIST: &str = "artist";
pub const META_KEY_ALBUM: &str = "album";
pub const META_KEY_ARTWORK_URL: &str = "artwork_url";

/// Pure-Rust representation of `input_item_t` / `VLCInputItem` referenced by
/// `VLCPlayQueueItem.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItem {
    pub name: String,
    pub uri: Option<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl Default for VlcInputItem {
    fn default() -> Self {
        Self {
            name: String::new(),
            uri: None,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

impl VlcInputItem {
    /// Creates a new input item with the given display name and optional URI.
    pub fn new(name: impl Into<String>, uri: Option<String>) -> Self {
        Self {
            name: name.into(),
            uri,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Pure-Rust representation of `VLCMediaLibraryMediaItem` referenced by
/// `VLCPlayQueueItem.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryMediaItem {
    pub mrl: String,
    pub title: String,
    pub duration: VlcTick,
    pub artist: Option<String>,
    pub album: Option<String>,
}

/// Pure-Rust representation of `vlc_playlist_item_t` wrapped by
/// [`VLCPlayQueueItem`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPlaylistItem {
    pub id: u64,
    pub media: Option<VlcInputItem>,
}

impl VlcPlaylistItem {
    /// Creates a playlist item with the given unique ID and optional media.
    pub fn new(id: u64, media: Option<VlcInputItem>) -> Self {
        Self { id, media }
    }

    /// Returns the unique playlist item identifier (`vlc_playlist_item_GetId`).
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Returns the underlying input item (`vlc_playlist_item_GetMedia`).
    pub fn media(&self) -> Option<&VlcInputItem> {
        self.media.as_ref()
    }
}

/// Pure-Rust port of `@interface VLCPlayQueueItem` from
/// `modules/gui/macosx/playqueue/VLCPlayQueueItem.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCPlayQueueItem {
    playlist_item: VlcPlaylistItem,
    pub title: String,
    pub duration: VlcTick,
    pub artist_name: Option<String>,
    pub album_name: Option<String>,
    artwork_url: Option<String>,
}

/// Snake-case/PascalCase Rust alias for [`VLCPlayQueueItem`].
pub type VlcPlayQueueItem = VLCPlayQueueItem;

impl VLCPlayQueueItem {
    /// Initializes a play queue item from a [`VlcPlaylistItem`] and populates
    /// its cached metadata representation (`initWithPlaylistItem:`).
    pub fn init_with_playlist_item(playlist_item: VlcPlaylistItem) -> Self {
        let mut item = Self {
            playlist_item,
            title: String::new(),
            duration: VLC_TICK_INVALID,
            artist_name: None,
            album_name: None,
            artwork_url: None,
        };
        item.update_representation();
        item
    }

    /// Convenience constructor equivalent to [`Self::init_with_playlist_item`].
    pub fn new(playlist_item: VlcPlaylistItem) -> Self {
        Self::init_with_playlist_item(playlist_item)
    }

    /// Returns the wrapped `vlc_playlist_item_t` (`@property (readonly) playlistItem`).
    pub const fn playlist_item(&self) -> &VlcPlaylistItem {
        &self.playlist_item
    }

    /// Returns a mutable reference to the wrapped playlist item so callers can
    /// update underlying media before invoking [`Self::update_representation`].
    pub fn playlist_item_mut(&mut self) -> &mut VlcPlaylistItem {
        &mut self.playlist_item
    }

    /// Returns the unique item identifier (`@property (readonly) uint64_t uniqueID`).
    pub const fn unique_id(&self) -> u64 {
        self.playlist_item.id()
    }

    /// Returns the item's URI string if present (`@property (readonly, copy, nullable) NSURL *url`).
    pub fn url(&self) -> Option<&str> {
        self.playlist_item
            .media()
            .and_then(|media| media.uri.as_deref())
    }

    /// Returns the local filesystem path when the item's URL uses the `file://`
    /// scheme (`@property (readonly, copy, nullable) NSString *path`).
    pub fn path(&self) -> Option<String> {
        self.url().and_then(uri_to_path)
    }

    /// Returns a cloned [`VlcInputItem`] if the playlist item has associated
    /// media (`@property (readonly, nullable) VLCInputItem *inputItem`).
    pub fn input_item(&self) -> Option<VlcInputItem> {
        self.playlist_item.media().cloned()
    }

    /// Constructs a corresponding [`VlcMediaLibraryMediaItem`] when the item
    /// has a valid URL (`@property (readonly, nullable) VLCMediaLibraryMediaItem *mediaLibraryItem`).
    pub fn media_library_item(&self) -> Option<VlcMediaLibraryMediaItem> {
        let mrl = self.url()?.to_owned();
        Some(VlcMediaLibraryMediaItem {
            mrl,
            title: self.title.clone(),
            duration: self.duration,
            artist: self.artist_name.clone(),
            album: self.album_name.clone(),
        })
    }

    /// Returns the cached artwork URL if available (`@property (readonly) NSURL *artworkURL`).
    pub fn artwork_url(&self) -> Option<&str> {
        self.artwork_url.as_deref()
    }

    /// Refreshes cached title, duration, artist, album, and artwork URL from
    /// the underlying playlist item's media (`- (void)updateRepresentation`).
    pub fn update_representation(&mut self) {
        let Some(media) = self.playlist_item.media() else {
            return;
        };

        self.title = media.name.clone();
        self.duration = media.duration;
        self.artist_name = lookup_meta(&media.meta, &[META_KEY_ARTIST, "Artist", "vlc_meta_Artist"]);
        self.album_name = lookup_meta(&media.meta, &[META_KEY_ALBUM, "Album", "vlc_meta_Album"]);

        self.artwork_url = lookup_meta(
            &media.meta,
            &[META_KEY_ARTWORK_URL, "ArtworkURL", "vlc_meta_ArtworkURL"],
        )
        .filter(|url| url.len() > 1);
    }
}

impl fmt::Display for VLCPlayQueueItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "item #{}, title: {} duration {}",
            self.unique_id(),
            self.title,
            self.duration
        )
    }
}

fn lookup_meta(meta: &VlcMeta, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|key| meta.get(key))
        .map(ToOwned::to_owned)
}

/// Converts a `file://` URI into a percent-decoded filesystem path, matching
/// VLC's `vlc_uri2path` behavior for local URLs.
pub fn uri_to_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let raw_path = if let Some(after_localhost) = rest.strip_prefix("localhost/") {
        format!("/{after_localhost}")
    } else if rest.starts_with('/') {
        rest.to_owned()
    } else {
        return None;
    };

    Some(percent_decode(&raw_path))
}

fn percent_decode(input: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input_item() -> VlcInputItem {
        let mut item = VlcInputItem::new(
            "Track One",
            Some("file:///Users/demo/Music/My%20Song.flac".to_string()),
        );
        item.duration = vlc_tick_from_sec(185);
        item.meta.set(META_KEY_ARTIST, "Example Artist");
        item.meta.set(META_KEY_ALBUM, "Example Album");
        item.meta
            .set(META_KEY_ARTWORK_URL, "file:///Users/demo/cover.jpg");
        item
    }

    #[test]
    fn init_with_playlist_item_populates_representation() {
        let playlist_item = VlcPlaylistItem::new(42, Some(sample_input_item()));
        let pq_item = VLCPlayQueueItem::init_with_playlist_item(playlist_item);

        assert_eq!(pq_item.unique_id(), 42);
        assert_eq!(pq_item.title, "Track One");
        assert_eq!(pq_item.duration, vlc_tick_from_sec(185));
        assert_eq!(pq_item.artist_name.as_deref(), Some("Example Artist"));
        assert_eq!(pq_item.album_name.as_deref(), Some("Example Album"));
        assert_eq!(
            pq_item.artwork_url(),
            Some("file:///Users/demo/cover.jpg")
        );
        assert_eq!(
            pq_item.url(),
            Some("file:///Users/demo/Music/My%20Song.flac")
        );
        assert!(pq_item.input_item().is_some());

        let ml_item = pq_item.media_library_item().expect("media library item");
        assert_eq!(ml_item.title, "Track One");
        assert_eq!(ml_item.mrl, "file:///Users/demo/Music/My%20Song.flac");
    }

    #[test]
    fn artwork_url_requires_length_gt_one_and_update_refreshes() {
        let mut media = sample_input_item();
        media.meta.set(META_KEY_ARTWORK_URL, "x");
        let mut pq_item = VLCPlayQueueItem::new(VlcPlaylistItem::new(7, Some(media)));
        assert_eq!(pq_item.artwork_url(), None);

        if let Some(m) = pq_item.playlist_item_mut().media.as_mut() {
            m.name = "Track One (Remastered)".to_string();
            m.duration = vlc_tick_from_sec(200);
            m.meta
                .set(META_KEY_ARTWORK_URL, "https://cdn.example/art.png");
        }
        pq_item.update_representation();

        assert_eq!(pq_item.title, "Track One (Remastered)");
        assert_eq!(pq_item.duration, vlc_tick_from_sec(200));
        assert_eq!(pq_item.artwork_url(), Some("https://cdn.example/art.png"));
    }

    #[test]
    fn file_url_converts_to_path_and_remote_url_returns_none() {
        let local = VLCPlayQueueItem::new(VlcPlaylistItem::new(
            1,
            Some(VlcInputItem::new(
                "Local",
                Some("file://localhost/tmp/Test%20File.mp3".to_string()),
            )),
        ));
        assert_eq!(local.path().as_deref(), Some("/tmp/Test File.mp3"));

        let remote = VLCPlayQueueItem::new(VlcPlaylistItem::new(
            2,
            Some(VlcInputItem::new(
                "Stream",
                Some("https://example.org/live.m3u8".to_string()),
            )),
        ));
        assert_eq!(remote.url(), Some("https://example.org/live.m3u8"));
        assert_eq!(remote.path(), None);
    }

    #[test]
    fn pasteboard_type_and_readwrite_properties_work() {
        assert_eq!(
            VLCPlaylistItemPasteboardType,
            "org.videolan.vlc.playlistitemtype"
        );
        assert_eq!(
            VLC_PLAYLIST_ITEM_PASTEBOARD_TYPE,
            VLCPlaylistItemPasteboardType
        );

        let mut pq_item = VLCPlayQueueItem::new(VlcPlaylistItem::default());
        assert_eq!(pq_item.unique_id(), 0);
        assert_eq!(pq_item.url(), None);
        assert_eq!(pq_item.path(), None);
        assert_eq!(pq_item.media_library_item(), None);

        pq_item.title = "Custom Title".to_string();
        pq_item.duration = vlc_tick_from_ms(12_500);
        pq_item.artist_name = Some("Artist".to_string());
        pq_item.album_name = Some("Album".to_string());

        assert_eq!(
            pq_item.to_string(),
            "item #0, title: Custom Title duration 12500000"
        );
    }
}
