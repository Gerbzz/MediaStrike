//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/playqueue/VLCPlayQueueModel.m`
//! (and its companion interface `VLCPlayQueueModel.h`).
//!
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Upstream authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! Upstream license: GPL-2.0-or-later / LGPL-2.1-or-later (MediaStrike `vlc-rust` port).

use std::ops::Range;

use crate::prelude::*;

/// Pasteboard type identifier for macOS play queue items (`VLCPlaylistItemPasteboardType`).
pub const VLC_PLAYLIST_ITEM_PASTEBOARD_TYPE: &str = "org.videolan.vlc.playlistitemtype";

/// Pure-Rust representation of a macOS play queue entry (`VLCPlayQueueItem`).
///
/// Holds both the backing media state (`name`, `source_duration`, `uri`, `meta`)
/// and the cached UI representation (`title`, `duration`, `artist_name`,
/// `album_name`, `artwork_url`) refreshed via [`VlcPlayQueueItem::update_representation`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayQueueItem {
    unique_id: u64,
    name: String,
    source_duration: VlcTick,
    uri: Option<String>,
    meta: VlcMeta,
    title: String,
    duration: VlcTick,
    artist_name: Option<String>,
    album_name: Option<String>,
    artwork_url: Option<String>,
}

/// Upstream Objective-C symbol alias for [`VlcPlayQueueItem`].
#[allow(non_camel_case_types)]
pub type VLCPlayQueueItem = VlcPlayQueueItem;

impl VlcPlayQueueItem {
    /// Creates a new play queue item and initializes its cached representation.
    pub fn new(unique_id: u64, name: impl Into<String>, duration: VlcTick) -> Self {
        let name = name.into();
        let mut item = Self {
            unique_id,
            title: name.clone(),
            name,
            source_duration: duration,
            duration,
            uri: None,
            meta: VlcMeta::new(),
            artist_name: None,
            album_name: None,
            artwork_url: None,
        };
        item.update_representation();
        item
    }

    /// Attaches a media URI (e.g. `file:///...` or `https://...`).
    pub fn with_uri(mut self, uri: impl Into<String>) -> Self {
        self.uri = Some(uri.into());
        self
    }

    /// Attaches initial metadata and refreshes the cached representation.
    pub fn with_meta(mut self, meta: VlcMeta) -> Self {
        self.meta = meta;
        self.update_representation();
        self
    }

    /// Returns the playlist item unique ID (`vlc_playlist_item_GetId`).
    pub fn unique_id(&self) -> u64 {
        self.unique_id
    }

    /// Returns the cached display title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Updates the cached display title directly.
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    /// Returns the cached duration in `VlcTick` units.
    pub fn duration(&self) -> VlcTick {
        self.duration
    }

    /// Updates the cached duration directly.
    pub fn set_duration(&mut self, duration: VlcTick) {
        self.duration = duration;
    }

    /// Returns the cached artist name, if present.
    pub fn artist_name(&self) -> Option<&str> {
        self.artist_name.as_deref()
    }

    /// Updates the cached artist name directly.
    pub fn set_artist_name(&mut self, artist: Option<String>) {
        self.artist_name = artist;
    }

    /// Returns the cached album name, if present.
    pub fn album_name(&self) -> Option<&str> {
        self.album_name.as_deref()
    }

    /// Updates the cached album name directly.
    pub fn set_album_name(&mut self, album: Option<String>) {
        self.album_name = album;
    }

    /// Returns the cached artwork URL string, if present.
    pub fn artwork_url(&self) -> Option<&str> {
        self.artwork_url.as_deref()
    }

    /// Returns the raw media URL string (`VLCPlayQueueItem.url`).
    pub fn url(&self) -> Option<&str> {
        self.uri.as_deref()
    }

    /// Converts a `file://` URI into a local filesystem path (`VLCPlayQueueItem.path`).
    pub fn path(&self) -> Option<String> {
        let uri = self.uri.as_deref()?;
        let rest = uri.strip_prefix("file://")?;
        let path_part = rest.strip_prefix("localhost").unwrap_or(rest);
        if !path_part.starts_with('/') {
            return None;
        }
        Some(percent_decode(path_part))
    }

    /// Updates the underlying source name used on the next [`Self::update_representation`].
    pub fn set_source_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }

    /// Updates the underlying source duration used on the next [`Self::update_representation`].
    pub fn set_source_duration(&mut self, duration: VlcTick) {
        self.source_duration = duration;
    }

    /// Updates a metadata field on the underlying media item (`VlcMeta`).
    pub fn set_source_meta(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.meta.set(key, value);
    }

    /// Refreshes cached presentation fields from the underlying media item and metadata,
    /// matching `[VLCPlayQueueItem updateRepresentation]`.
    pub fn update_representation(&mut self) {
        self.title = self.name.clone();
        self.duration = self.source_duration;
        self.artist_name = self.meta.get("Artist").map(str::to_owned);
        self.album_name = self.meta.get("Album").map(str::to_owned);
        self.artwork_url = self
            .meta
            .get("ArtworkURL")
            .filter(|s| s.len() > 1)
            .map(str::to_owned);
    }
}

impl Default for VlcPlayQueueItem {
    fn default() -> Self {
        Self::new(0, String::new(), VLC_TICK_INVALID)
    }
}

/// Pure-Rust port of `VLCPlayQueueModel` from `modules/gui/macosx/playqueue/VLCPlayQueueModel.m`.
///
/// Manages the ordered list of [`VlcPlayQueueItem`] entries displayed by the macOS
/// play queue UI and supports batch insertion, reordering, range removal, item refresh,
/// and replacement.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcPlayQueueModel {
    play_queue_controller_id: Option<u64>,
    play_queue_array: Vec<VlcPlayQueueItem>,
}

/// Upstream Objective-C symbol alias for [`VlcPlayQueueModel`].
#[allow(non_camel_case_types)]
pub type VLCPlayQueueModel = VlcPlayQueueModel;

impl VlcPlayQueueModel {
    /// Creates an empty play queue model (`-[VLCPlayQueueModel init]`).
    pub fn new() -> Self {
        Self {
            play_queue_controller_id: None,
            play_queue_array: Vec::new(),
        }
    }

    /// Returns the associated controller identifier, if set (`playQueueController`).
    pub fn play_queue_controller_id(&self) -> Option<u64> {
        self.play_queue_controller_id
    }

    /// Assigns the associated controller identifier (`setPlayQueueController:`).
    pub fn set_play_queue_controller_id(&mut self, controller_id: Option<u64>) {
        self.play_queue_controller_id = controller_id;
    }

    /// Returns the number of items in the play queue (`numberOfPlayQueueItems`).
    pub fn number_of_play_queue_items(&self) -> usize {
        self.play_queue_array.len()
    }

    /// Returns a read-only slice of all play queue items.
    pub fn play_queue_items(&self) -> &[VlcPlayQueueItem] {
        &self.play_queue_array
    }

    /// Returns an owned snapshot copy of the play queue items (`-[VLCPlayQueueModel playQueueItems]`).
    pub fn play_queue_items_copy(&self) -> Vec<VlcPlayQueueItem> {
        self.play_queue_array.clone()
    }

    /// Removes all items from the play queue (`-[VLCPlayQueueModel dropExistingData]`).
    pub fn drop_existing_data(&mut self) {
        self.play_queue_array.clear();
    }

    /// Returns the item at `index`, or `None` if `index < 0` or out of bounds
    /// (`-[VLCPlayQueueModel playQueueItemAtIndex:]`).
    pub fn play_queue_item_at_index(&self, index: isize) -> Option<&VlcPlayQueueItem> {
        if index < 0 {
            return None;
        }
        self.play_queue_array.get(index as usize)
    }

    /// Appends items to the end of the play queue (`-[VLCPlayQueueModel addItems:]`).
    pub fn add_items(&mut self, items: impl IntoIterator<Item = VlcPlayQueueItem>) {
        self.play_queue_array.extend(items);
    }

    /// Inserts `count` items from `items` starting at `index`
    /// (`-[VLCPlayQueueModel addItems:atIndex:count:]`).
    pub fn add_items_at_index(
        &mut self,
        items: &[VlcPlayQueueItem],
        index: usize,
        count: usize,
    ) -> VlcResult<()> {
        if count > items.len() {
            return Err(VlcError::InvalidArg(format!(
                "count ({count}) exceeds input slice length ({})",
                items.len()
            )));
        }
        if index > self.play_queue_array.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert index ({index}) out of bounds for len {}",
                self.play_queue_array.len()
            )));
        }
        self.play_queue_array
            .splice(index..index, items[..count].iter().cloned());
        Ok(())
    }

    /// Moves an item from `index` to `target` using `NSMutableArray` remove-then-insert
    /// semantics (`-[VLCPlayQueueModel moveItemAtIndex:toTarget:]`).
    pub fn move_item_at_index(&mut self, index: usize, target: usize) -> VlcResult<()> {
        let len = self.play_queue_array.len();
        if index >= len {
            return Err(VlcError::InvalidArg(format!(
                "source index ({index}) out of bounds for len {len}"
            )));
        }
        // After removing at `index`, array length is `len - 1`, so valid insertion
        // targets are `0..=len - 1` (i.e. `target < len`).
        if target >= len {
            return Err(VlcError::InvalidArg(format!(
                "target index ({target}) out of bounds for len {len}"
            )));
        }
        let item = self.play_queue_array.remove(index);
        self.play_queue_array.insert(target, item);
        Ok(())
    }

    /// Removes all items in `range` (`-[VLCPlayQueueModel removeItemsInRange:]`).
    pub fn remove_items_in_range(&mut self, range: Range<usize>) -> VlcResult<()> {
        let len = self.play_queue_array.len();
        if range.start > range.end || range.end > len {
            return Err(VlcError::InvalidArg(format!(
                "invalid removal range {}..{} for len {len}",
                range.start, range.end
            )));
        }
        self.play_queue_array.drain(range);
        Ok(())
    }

    /// Refreshes the cached representation of the item at `index`
    /// (`-[VLCPlayQueueModel updateItemAtIndex:]`).
    pub fn update_item_at_index(&mut self, index: usize) -> VlcResult<()> {
        let len = self.play_queue_array.len();
        let item = self.play_queue_array.get_mut(index).ok_or_else(|| {
            VlcError::InvalidArg(format!("update index ({index}) out of bounds for len {len}"))
        })?;
        item.update_representation();
        Ok(())
    }

    /// Replaces the item at `index` with `new_item`
    /// (`-[VLCPlayQueueModel replaceItemAtIndex:withItem:]`).
    pub fn replace_item_at_index(
        &mut self,
        index: usize,
        new_item: VlcPlayQueueItem,
    ) -> VlcResult<()> {
        let len = self.play_queue_array.len();
        let slot = self.play_queue_array.get_mut(index).ok_or_else(|| {
            VlcError::InvalidArg(format!("replace index ({index}) out of bounds for len {len}"))
        })?;
        *slot = new_item;
        Ok(())
    }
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

    fn sample_item(id: u64, title: &str, secs: i64) -> VlcPlayQueueItem {
        VlcPlayQueueItem::new(id, title, vlc_tick_from_sec(secs))
    }

    #[test]
    fn test_add_query_copy_and_drop() {
        let mut model = VlcPlayQueueModel::new();
        assert_eq!(model.number_of_play_queue_items(), 0);
        assert!(model.play_queue_item_at_index(0).is_none());
        assert!(model.play_queue_item_at_index(-1).is_none());

        model.add_items([
            sample_item(1, "Track A", 120),
            sample_item(2, "Track B", 240),
        ]);
        assert_eq!(model.number_of_play_queue_items(), 2);
        assert_eq!(
            model.play_queue_item_at_index(1).map(VlcPlayQueueItem::title),
            Some("Track B")
        );
        assert!(model.play_queue_item_at_index(2).is_none());

        let snapshot = model.play_queue_items_copy();
        assert_eq!(snapshot.len(), 2);

        model.drop_existing_data();
        assert_eq!(model.number_of_play_queue_items(), 0);
        assert_eq!(snapshot.len(), 2);
    }

    #[test]
    fn test_insert_move_and_remove_range() {
        let mut model = VlcPlayQueueModel::new();
        model.add_items([sample_item(1, "A", 10), sample_item(4, "D", 40)]);

        let inserted = [sample_item(2, "B", 20), sample_item(3, "C", 30)];
        model.add_items_at_index(&inserted, 1, 2).unwrap();
        let ids: Vec<u64> = model.play_queue_items().iter().map(|i| i.unique_id()).collect();
        assert_eq!(ids, vec![1, 2, 3, 4]);

        // Move index 0 ("A") to target 2 -> [B, C, A, D]
        model.move_item_at_index(0, 2).unwrap();
        let ids: Vec<u64> = model.play_queue_items().iter().map(|i| i.unique_id()).collect();
        assert_eq!(ids, vec![2, 3, 1, 4]);

        // Remove middle two items (1..3) -> [B, D]
        model.remove_items_in_range(1..3).unwrap();
        let ids: Vec<u64> = model.play_queue_items().iter().map(|i| i.unique_id()).collect();
        assert_eq!(ids, vec![2, 4]);

        assert!(model.move_item_at_index(5, 0).is_err());
        assert!(model.remove_items_in_range(1..5).is_err());
    }

    #[test]
    fn test_update_and_replace_item() {
        let mut model = VlcPlayQueueModel::new();
        let mut item = sample_item(10, "Old Title", 60);
        item.set_source_name("New Title");
        item.set_source_duration(vlc_tick_from_sec(95));
        item.set_source_meta("Artist", "VideoLAN Ensemble");
        item.set_source_meta("Album", "Open Codecs");
        item.set_source_meta("ArtworkURL", "x"); // len == 1 should be ignored
        model.add_items([item]);

        model.update_item_at_index(0).unwrap();
        let updated = model.play_queue_item_at_index(0).unwrap();
        assert_eq!(updated.title(), "New Title");
        assert_eq!(updated.duration(), vlc_tick_from_sec(95));
        assert_eq!(updated.artist_name(), Some("VideoLAN Ensemble"));
        assert_eq!(updated.album_name(), Some("Open Codecs"));
        assert_eq!(updated.artwork_url(), None);

        let replacement = sample_item(11, "Replacement", 180)
            .with_uri("https://example.org/stream.mkv");
        model.replace_item_at_index(0, replacement).unwrap();
        assert_eq!(model.play_queue_item_at_index(0).unwrap().unique_id(), 11);
        assert!(model.replace_item_at_index(1, sample_item(12, "Bad", 0)).is_err());
    }

    #[test]
    fn test_uri_and_path_decoding() {
        let local = sample_item(1, "Movie", 300)
            .with_uri("file:///Users/demo/My%20Videos/clip%231.mp4");
        assert_eq!(
            local.url(),
            Some("file:///Users/demo/My%20Videos/clip%231.mp4")
        );
        assert_eq!(
            local.path().as_deref(),
            Some("/Users/demo/My Videos/clip#1.mp4")
        );

        let remote = sample_item(2, "Stream", 0).with_uri("https://example.org/live.m3u8");
        assert_eq!(remote.path(), None);
        assert_eq!(VLC_PLAYLIST_ITEM_PASTEBOARD_TYPE, "org.videolan.vlc.playlistitemtype");
    }
}
