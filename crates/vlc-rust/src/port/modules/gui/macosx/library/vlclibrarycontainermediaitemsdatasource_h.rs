//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryContainerMediaItemsDataSource.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryContainerMediaItemsDataSource.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (`GPL-2.0-or-later`); compatible with upstream VLC
//!   `LGPL-2.1-or-later` / `GPL-2.0-or-later` licensing.
//!
//! Upstream `VLCLibraryContainerMediaItemsDataSource.h` declares:
//! ```objc
//! @interface VLCLibraryContainerMediaItemsDataSource : VLCLibraryItemInternalMediaItemsDataSource
//! @end
//! ```
//! This module faithfully ports that interface together with its inherited
//! `VLCLibraryItemInternalMediaItemsDataSource` and `VLCLibraryTableViewDataSource`
//! contracts into self-contained, safe pure Rust.

use std::collections::HashMap;
use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Standard table row height for internal media items (`VLCLibraryInternalMediaItemRowHeight`).
pub const VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT: f64 = 40.0;

/// Parent group category for a library view (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    AudioRoot,
    VideoRoot,
    Album,
    Artist,
    Genre,
    Playlist,
    Group,
    Show,
    Folder,
}

/// Concrete media library item class discriminator mirroring the upstream Objective-C
/// hierarchy (`VLCMediaLibraryMediaItem`, `VLCMediaLibraryAlbum`, `VLCMediaLibraryPlaylist`,
/// `VLCMediaLibraryShow`, `VLCMediaLibraryGroup`, `VLCMediaLibraryFolder`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryItemKind {
    #[default]
    MediaItem,
    Album,
    Artist,
    Genre,
    Playlist,
    Group,
    Show,
    Folder,
}

/// Protocol surface for media library items (`VLCMediaLibraryItemProtocol`).
pub trait VlcMediaLibraryItemProtocol {
    fn library_id(&self) -> i64;
    fn item_kind(&self) -> VlcMediaLibraryItemKind;
    fn display_string(&self) -> &str;
    fn primary_detail_string(&self) -> &str;
    fn media_items(&self) -> &[VlcMediaLibraryMediaItem];
}

/// Playable media item entry (`VLCMediaLibraryMediaItem`) returned inside containers.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub detail: String,
    pub duration: VlcTick,
    pub last_position: f32,
    pub play_count: u32,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryMediaItem {
    /// Creates a new media item with default playback state.
    pub fn new(library_id: i64, title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            detail: detail.into(),
            duration: VLC_TICK_INVALID,
            last_position: 0.0,
            play_count: 0,
            meta: VlcMeta::new(),
        }
    }

    /// Sets the item duration in `VlcTick` units.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Updates playback state fields from a newer snapshot (`updatePlaybackStateFromMediaItem:`).
    pub fn update_playback_state_from(&mut self, updated: &Self) {
        if self.library_id != updated.library_id {
            return;
        }
        self.last_position = updated.last_position;
        self.play_count = updated.play_count;
        self.duration = updated.duration;
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn item_kind(&self) -> VlcMediaLibraryItemKind {
        VlcMediaLibraryItemKind::MediaItem
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn primary_detail_string(&self) -> &str {
        &self.detail
    }

    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &[]
    }
}

/// Concrete container/media library item implementing [`VlcMediaLibraryItemProtocol`].
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryItem {
    pub library_id: i64,
    pub kind: VlcMediaLibraryItemKind,
    pub display_string: String,
    pub primary_detail_string: String,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcMediaLibraryItem {
    /// Creates a new library item of the given kind.
    pub fn new(
        library_id: i64,
        kind: VlcMediaLibraryItemKind,
        display_string: impl Into<String>,
        primary_detail_string: impl Into<String>,
    ) -> Self {
        Self {
            library_id,
            kind,
            display_string: display_string.into(),
            primary_detail_string: primary_detail_string.into(),
            media_items: Vec::new(),
        }
    }

    /// Attaches child media items and returns `self`.
    pub fn with_media_items(mut self, media_items: Vec<VlcMediaLibraryMediaItem>) -> Self {
        self.media_items = media_items;
        self
    }

    /// Converts a leaf [`VlcMediaLibraryMediaItem`] into a [`VlcMediaLibraryItem`].
    pub fn from_media_item(media_item: &VlcMediaLibraryMediaItem) -> Self {
        Self {
            library_id: media_item.library_id,
            kind: VlcMediaLibraryItemKind::MediaItem,
            display_string: media_item.title.clone(),
            primary_detail_string: media_item.detail.clone(),
            media_items: Vec::new(),
        }
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn item_kind(&self) -> VlcMediaLibraryItemKind {
        self.kind
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn primary_detail_string(&self) -> &str {
        &self.primary_detail_string
    }

    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.media_items
    }
}

/// Wrapper pairing a library item with its parent context and row position
/// (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub parent_item: Option<VlcMediaLibraryItem>,
    pub position_in_parent: Option<usize>,
}

impl VlcLibraryRepresentedItem {
    /// Initializes a represented item (`initWithItem:parentType:parentItem:positionInParent:`).
    pub fn new(
        item: VlcMediaLibraryItem,
        parent_type: VlcMediaLibraryParentGroupType,
        parent_item: Option<VlcMediaLibraryItem>,
        position_in_parent: Option<usize>,
    ) -> Self {
        Self {
            item,
            parent_type,
            parent_item,
            position_in_parent,
        }
    }
}

/// Table view data source contract (`VLCLibraryTableViewDataSource`).
pub trait VlcLibraryTableViewDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;

    fn parent_item_for_table_view(&self) -> Option<&VlcMediaLibraryItem> {
        None
    }

    fn number_of_rows_in_table_view(&self) -> usize;

    fn library_item_at_row(&self, row: usize) -> Option<&VlcMediaLibraryMediaItem>;

    fn row_for_library_item(&self, library_item: &dyn VlcMediaLibraryItemProtocol) -> Option<usize>;

    fn represented_item_at_row(&self, row: usize) -> Option<VlcLibraryRepresentedItem> {
        let media_item = self.library_item_at_row(row)?;
        Some(VlcLibraryRepresentedItem::new(
            VlcMediaLibraryItem::from_media_item(media_item),
            self.current_parent_type(),
            self.parent_item_for_table_view().cloned(),
            Some(row),
        ))
    }
}

/// Base data source for presenting internal media items belonging to a parent
/// library item (`VLCLibraryItemInternalMediaItemsDataSource`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryItemInternalMediaItemsDataSource {
    represented_item: Option<VlcMediaLibraryItem>,
    internal_media_items: Vec<VlcMediaLibraryMediaItem>,
    pending_media_updates: Option<HashMap<i64, VlcMediaLibraryMediaItem>>,
    active_fetch_token: u64,
}

impl VlcLibraryItemInternalMediaItemsDataSource {
    /// Creates an empty internal media items data source.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the currently represented parent library item (`representedItem`).
    pub fn represented_item(&self) -> Option<&VlcMediaLibraryItem> {
        self.represented_item.as_ref()
    }

    /// Returns the loaded internal media items slice.
    pub fn internal_media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.internal_media_items
    }

    /// Clears or sets the represented item without a completion handler
    /// (`setRepresentedItem:`).
    pub fn set_represented_item(&mut self, item: Option<VlcMediaLibraryItem>) {
        self.set_represented_item_with_completion(item, None::<fn()>);
    }

    /// Sets the represented item, applies any buffered media updates recorded
    /// during the fetch cycle, and invokes `completion_handler` when provided
    /// (`setRepresentedItem:withCompletion:`).
    pub fn set_represented_item_with_completion<F>(
        &mut self,
        item: Option<VlcMediaLibraryItem>,
        completion_handler: Option<F>,
    ) where
        F: FnOnce(),
    {
        let Some(parent_item) = item else {
            self.pending_media_updates = None;
            self.represented_item = None;
            self.internal_media_items.clear();
            return;
        };

        let token = self.begin_fetch();
        let media_items = parent_item.media_items.clone();
        let _ = self.finish_fetch(token, parent_item, media_items);

        if let Some(cb) = completion_handler {
            cb();
        }
    }

    /// Starts a fetch cycle, returning a monotonic token used to discard stale
    /// asynchronous completions.
    pub fn begin_fetch(&mut self) -> u64 {
        self.active_fetch_token = self.active_fetch_token.saturating_add(1);
        self.pending_media_updates = Some(HashMap::new());
        self.active_fetch_token
    }

    /// Publishes fetched media items if `fetch_token` still matches the active fetch.
    pub fn finish_fetch(
        &mut self,
        fetch_token: u64,
        parent_item: VlcMediaLibraryItem,
        mut fetched_items: Vec<VlcMediaLibraryMediaItem>,
    ) -> VlcResult<()> {
        if self.pending_media_updates.is_none() || fetch_token != self.active_fetch_token {
            return Err(VlcError::Generic("stale media fetch discarded".to_string()));
        }

        if let Some(updates) = self.pending_media_updates.take() {
            for media_item in &mut fetched_items {
                if let Some(update) = updates.get(&media_item.library_id) {
                    media_item.update_playback_state_from(update);
                }
            }
        }

        self.represented_item = Some(parent_item);
        self.internal_media_items = fetched_items;
        Ok(())
    }

    /// Handles a media item update notification (`mediaItemUpdated:`), buffering
    /// it for any active fetch and updating matching displayed rows in place.
    pub fn media_item_updated(&mut self, updated: &VlcMediaLibraryMediaItem) {
        if let Some(pending) = self.pending_media_updates.as_mut() {
            pending.insert(updated.library_id, updated.clone());
        }
        for item in &mut self.internal_media_items {
            if item.library_id == updated.library_id {
                item.update_playback_state_from(updated);
            }
        }
    }
}

impl VlcLibraryTableViewDataSource for VlcLibraryItemInternalMediaItemsDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        match self.represented_item.as_ref().map(|item| item.kind) {
            Some(VlcMediaLibraryItemKind::Playlist) => VlcMediaLibraryParentGroupType::Playlist,
            _ => VlcMediaLibraryParentGroupType::Album,
        }
    }

    fn parent_item_for_table_view(&self) -> Option<&VlcMediaLibraryItem> {
        let item = self.represented_item.as_ref()?;
        if item.kind == VlcMediaLibraryItemKind::Playlist {
            Some(item)
        } else {
            None
        }
    }

    fn number_of_rows_in_table_view(&self) -> usize {
        if self.represented_item.is_none() {
            0
        } else {
            self.internal_media_items.len()
        }
    }

    fn library_item_at_row(&self, row: usize) -> Option<&VlcMediaLibraryMediaItem> {
        self.internal_media_items.get(row)
    }

    fn row_for_library_item(&self, library_item: &dyn VlcMediaLibraryItemProtocol) -> Option<usize> {
        let target_id = library_item.library_id();
        self.internal_media_items
            .iter()
            .position(|item| item.library_id == target_id)
    }
}

/// Safe pure-Rust port of `@interface VLCLibraryContainerMediaItemsDataSource`
/// declared in `modules/gui/macosx/library/VLCLibraryContainerMediaItemsDataSource.h`.
///
/// Subclasses [`VlcLibraryItemInternalMediaItemsDataSource`] for container items
/// (such as shows, groups, folders, or playlists), exposing the represented item
/// as the table's parent item and resolving `Show` parent grouping when applicable.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryContainerMediaItemsDataSource {
    base: VlcLibraryItemInternalMediaItemsDataSource,
}

impl VlcLibraryContainerMediaItemsDataSource {
    /// Creates an empty container media items data source.
    pub fn new() -> Self {
        Self {
            base: VlcLibraryItemInternalMediaItemsDataSource::new(),
        }
    }

    /// Creates a container data source initialized with a represented item.
    pub fn with_represented_item(item: VlcMediaLibraryItem) -> Self {
        let mut ds = Self::new();
        ds.set_represented_item(Some(item));
        ds
    }

    /// Returns a shared reference to the underlying [`VlcLibraryItemInternalMediaItemsDataSource`].
    pub fn as_base(&self) -> &VlcLibraryItemInternalMediaItemsDataSource {
        &self.base
    }

    /// Returns a mutable reference to the underlying [`VlcLibraryItemInternalMediaItemsDataSource`].
    pub fn as_base_mut(&mut self) -> &mut VlcLibraryItemInternalMediaItemsDataSource {
        &mut self.base
    }
}

impl Deref for VlcLibraryContainerMediaItemsDataSource {
    type Target = VlcLibraryItemInternalMediaItemsDataSource;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for VlcLibraryContainerMediaItemsDataSource {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl VlcLibraryTableViewDataSource for VlcLibraryContainerMediaItemsDataSource {
    /// Returns [`VlcMediaLibraryParentGroupType::Show`] when the represented
    /// item is a show; otherwise delegates to the base data source.
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        if let Some(item) = self.base.represented_item() {
            if item.kind == VlcMediaLibraryItemKind::Show {
                return VlcMediaLibraryParentGroupType::Show;
            }
        }
        self.base.current_parent_type()
    }

    /// Always returns the currently represented container item (`self.representedItem`).
    fn parent_item_for_table_view(&self) -> Option<&VlcMediaLibraryItem> {
        self.base.represented_item()
    }

    fn number_of_rows_in_table_view(&self) -> usize {
        self.base.number_of_rows_in_table_view()
    }

    fn library_item_at_row(&self, row: usize) -> Option<&VlcMediaLibraryMediaItem> {
        self.base.library_item_at_row(row)
    }

    fn row_for_library_item(&self, library_item: &dyn VlcMediaLibraryItemProtocol) -> Option<usize> {
        self.base.row_for_library_item(library_item)
    }

    fn represented_item_at_row(&self, row: usize) -> Option<VlcLibraryRepresentedItem> {
        let media_item = self.library_item_at_row(row)?;
        Some(VlcLibraryRepresentedItem::new(
            VlcMediaLibraryItem::from_media_item(media_item),
            self.current_parent_type(),
            self.base.represented_item().cloned(),
            Some(row),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_episode(id: i64, title: &str, secs: i64) -> VlcMediaLibraryMediaItem {
        VlcMediaLibraryMediaItem::new(id, title, "Episode")
            .with_duration(vlc_tick_from_sec(secs))
    }

    #[test]
    fn row_height_constant_and_empty_lifecycle() {
        assert_eq!(VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT, 40.0);

        let mut ds = VlcLibraryContainerMediaItemsDataSource::new();
        assert_eq!(ds.number_of_rows_in_table_view(), 0);
        assert!(ds.represented_item().is_none());
        assert!(ds.parent_item_for_table_view().is_none());
        assert!(ds.represented_item_at_row(0).is_none());

        let show = VlcMediaLibraryItem::new(10, VlcMediaLibraryItemKind::Show, "Sci-Fi", "2 eps")
            .with_media_items(vec![
                sample_episode(101, "Pilot", 2_700),
                sample_episode(102, "Orbit", 2_820),
            ]);

        let mut completed = false;
        ds.set_represented_item_with_completion(Some(show), Some(|| completed = true));
        assert!(completed);
        assert_eq!(ds.number_of_rows_in_table_view(), 2);

        ds.set_represented_item(None);
        assert_eq!(ds.number_of_rows_in_table_view(), 0);
        assert!(ds.represented_item().is_none());
        assert!(ds.internal_media_items().is_empty());
    }

    #[test]
    fn show_and_container_parent_resolution_differs_from_base() {
        let show = VlcMediaLibraryItem::new(1, VlcMediaLibraryItemKind::Show, "Series", "1 ep")
            .with_media_items(vec![sample_episode(11, "Ep 1", 1_200)]);
        let container_show = VlcLibraryContainerMediaItemsDataSource::with_represented_item(show);
        assert_eq!(
            container_show.current_parent_type(),
            VlcMediaLibraryParentGroupType::Show
        );
        assert_eq!(
            container_show.parent_item_for_table_view().map(|p| p.library_id),
            Some(1)
        );

        let folder = VlcMediaLibraryItem::new(2, VlcMediaLibraryItemKind::Folder, "Clips", "1 item")
            .with_media_items(vec![sample_episode(21, "Clip 1", 60)]);
        let container_folder =
            VlcLibraryContainerMediaItemsDataSource::with_represented_item(folder.clone());
        assert_eq!(
            container_folder.current_parent_type(),
            VlcMediaLibraryParentGroupType::Album
        );
        assert_eq!(
            container_folder
                .parent_item_for_table_view()
                .map(|p| p.library_id),
            Some(2)
        );

        let mut base = VlcLibraryItemInternalMediaItemsDataSource::new();
        base.set_represented_item(Some(folder));
        assert!(base.parent_item_for_table_view().is_none());

        let playlist =
            VlcMediaLibraryItem::new(3, VlcMediaLibraryItemKind::Playlist, "Mix", "1 item")
                .with_media_items(vec![sample_episode(31, "Track 1", 180)]);
        let container_playlist =
            VlcLibraryContainerMediaItemsDataSource::with_represented_item(playlist);
        assert_eq!(
            container_playlist.current_parent_type(),
            VlcMediaLibraryParentGroupType::Playlist
        );
    }

    #[test]
    fn represented_item_at_row_and_row_lookup() {
        let ep1 = sample_episode(501, "Episode 1", 1_500);
        let ep2 = sample_episode(502, "Episode 2", 1_650);
        let show = VlcMediaLibraryItem::new(50, VlcMediaLibraryItemKind::Show, "Show", "2 eps")
            .with_media_items(vec![ep1.clone(), ep2.clone()]);

        let ds = VlcLibraryContainerMediaItemsDataSource::with_represented_item(show);
        assert_eq!(ds.row_for_library_item(&ep2), Some(1));
        assert!(ds.library_item_at_row(2).is_none());
        assert!(ds.represented_item_at_row(2).is_none());

        let represented = ds
            .represented_item_at_row(1)
            .expect("row 1 should produce a represented item");
        assert_eq!(represented.item.library_id, 502);
        assert_eq!(represented.item.display_string, "Episode 2");
        assert_eq!(represented.parent_type, VlcMediaLibraryParentGroupType::Show);
        assert_eq!(
            represented.parent_item.as_ref().map(|p| p.library_id),
            Some(50)
        );
        assert_eq!(represented.position_in_parent, Some(1));
    }

    #[test]
    fn pending_and_live_media_updates_sync_playback_state() {
        let mut ds = VlcLibraryContainerMediaItemsDataSource::new();
        let token1 = ds.begin_fetch();
        let token2 = ds.begin_fetch();

        let mut buffered_update = sample_episode(701, "Chapter 1", 900);
        buffered_update.last_position = 0.75;
        buffered_update.play_count = 3;
        ds.media_item_updated(&buffered_update);

        let show = VlcMediaLibraryItem::new(70, VlcMediaLibraryItemKind::Show, "Doc", "1 ep");
        let stale = ds.finish_fetch(token1, show.clone(), vec![sample_episode(701, "Chapter 1", 900)]);
        assert!(stale.is_err());

        ds.finish_fetch(token2, show, vec![sample_episode(701, "Chapter 1", 900)])
            .expect("active fetch should succeed");

        let item = ds.library_item_at_row(0).expect("row 0 present");
        assert_eq!(item.last_position, 0.75);
        assert_eq!(item.play_count, 3);

        let mut live_update = sample_episode(701, "Chapter 1", 950);
        live_update.last_position = 1.0;
        live_update.play_count = 4;
        ds.media_item_updated(&live_update);

        let updated_item = ds.library_item_at_row(0).expect("row 0 present");
        assert_eq!(updated_item.last_position, 1.0);
        assert_eq!(updated_item.play_count, 4);
        assert_eq!(updated_item.duration, vlc_tick_from_sec(950));
    }
}
