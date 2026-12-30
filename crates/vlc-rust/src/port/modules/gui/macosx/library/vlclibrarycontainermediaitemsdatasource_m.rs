//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryContainerMediaItemsDataSource.m`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/library/VLCLibraryContainerMediaItemsDataSource.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (within VLC's LGPL-2.1-or-later / GPL-2.0-or-later licensing)
//!
//! Provides a table-view data source for container media items in the macOS library UI
//! (such as shows, playlists, and albums), resolving parent group types and wrapping
//! row items into `VlcLibraryRepresentedItem` descriptors with parent context.

use std::sync::Arc;

use crate::prelude::*;

/// Parent group classification corresponding to `VLCMediaLibraryParentGroupType`
/// (`vlc_ml_parent_type` plus macOS library extensions).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u64)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
    AudioLibrary = 8,
    RecentAudios = 9,
    RecentVideos = 10,
    VideoLibrary = 11,
    RecentlyAddedVideos = 12,
    RecentlyAddedAudios = 13,
    FavoriteAudios = 14,
    MostPlayedAudios = 15,
    AllFavorites = 16,
}

/// Concrete media library item kind used for runtime type checks
/// (mirroring Objective-C `isKindOfClass:` checks on `VLCMediaLibraryShow`,
/// `VLCMediaLibraryPlaylist`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryItemKind {
    #[default]
    MediaItem,
    Album,
    Artist,
    Show,
    Genre,
    Group,
    Folder,
    Playlist,
}

/// Common interface corresponding to `VLCMediaLibraryItemProtocol`.
pub trait MediaLibraryItemProtocol {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn item_kind(&self) -> VlcMediaLibraryItemKind;
    fn media_items(&self) -> Vec<Arc<dyn MediaLibraryItemProtocol + Send + Sync>>;
}

/// Lightweight leaf media item corresponding to `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryMediaItem {
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }
}

impl MediaLibraryItemProtocol for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn item_kind(&self) -> VlcMediaLibraryItemKind {
        VlcMediaLibraryItemKind::MediaItem
    }

    fn media_items(&self) -> Vec<Arc<dyn MediaLibraryItemProtocol + Send + Sync>> {
        Vec::new()
    }
}

/// Container media library item (e.g. `VLCMediaLibraryShow`, `VLCMediaLibraryPlaylist`,
/// `VLCMediaLibraryAlbum`) holding child media items.
#[derive(Clone)]
pub struct VlcMediaLibraryContainerItem {
    pub library_id: i64,
    pub title: String,
    pub kind: VlcMediaLibraryItemKind,
    pub items: Vec<Arc<dyn MediaLibraryItemProtocol + Send + Sync>>,
}

impl VlcMediaLibraryContainerItem {
    pub fn new(
        library_id: i64,
        title: impl Into<String>,
        kind: VlcMediaLibraryItemKind,
        items: Vec<Arc<dyn MediaLibraryItemProtocol + Send + Sync>>,
    ) -> Self {
        Self {
            library_id,
            title: title.into(),
            kind,
            items,
        }
    }
}

impl MediaLibraryItemProtocol for VlcMediaLibraryContainerItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn item_kind(&self) -> VlcMediaLibraryItemKind {
        self.kind
    }

    fn media_items(&self) -> Vec<Arc<dyn MediaLibraryItemProtocol + Send + Sync>> {
        self.items.clone()
    }
}

/// Table view context handle corresponding to `NSTableView`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcTableView {
    pub identifier: String,
}

impl VlcTableView {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
        }
    }
}

/// Represented item descriptor corresponding to `VLCLibraryRepresentedItem`.
#[derive(Clone)]
pub struct VlcLibraryRepresentedItem {
    pub item: Arc<dyn MediaLibraryItemProtocol + Send + Sync>,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub parent_item: Option<Arc<dyn MediaLibraryItemProtocol + Send + Sync>>,
    pub position_in_parent: isize,
}

impl VlcLibraryRepresentedItem {
    /// Mirrors `-[VLCLibraryRepresentedItem initWithItem:parentType:]`.
    pub fn new(
        item: Arc<dyn MediaLibraryItemProtocol + Send + Sync>,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self {
            item,
            parent_type,
            parent_item: None,
            position_in_parent: -1,
        }
    }

    /// Mirrors `-[VLCLibraryRepresentedItem initWithItem:parentType:parentItem:positionInParent:]`.
    pub fn with_parent(
        item: Arc<dyn MediaLibraryItemProtocol + Send + Sync>,
        parent_type: VlcMediaLibraryParentGroupType,
        parent_item: Option<Arc<dyn MediaLibraryItemProtocol + Send + Sync>>,
        position_in_parent: isize,
    ) -> Self {
        Self {
            item,
            parent_type,
            parent_item,
            position_in_parent,
        }
    }
}

/// Base table-view data source corresponding to `VLCLibraryItemInternalMediaItemsDataSource`.
#[derive(Clone, Default)]
pub struct VlcLibraryItemInternalMediaItemsDataSource {
    internal_item: Option<Arc<dyn MediaLibraryItemProtocol + Send + Sync>>,
    internal_media_items: Vec<Arc<dyn MediaLibraryItemProtocol + Send + Sync>>,
}

impl VlcLibraryItemInternalMediaItemsDataSource {
    pub const ROW_HEIGHT: f64 = 40.0;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn represented_item(&self) -> Option<Arc<dyn MediaLibraryItemProtocol + Send + Sync>> {
        self.internal_item.clone()
    }

    pub fn set_represented_item(
        &mut self,
        represented_item: Option<Arc<dyn MediaLibraryItemProtocol + Send + Sync>>,
    ) {
        match represented_item {
            None => {
                self.internal_item = None;
                self.internal_media_items.clear();
            }
            Some(item) => {
                let media_items = item.media_items();
                self.internal_item = Some(item);
                self.internal_media_items = media_items;
            }
        }
    }

    pub fn number_of_rows_in_table_view(&self, _table_view: Option<&VlcTableView>) -> usize {
        if self.internal_item.is_none() {
            0
        } else {
            self.internal_media_items.len()
        }
    }

    pub fn library_item_at_row(
        &self,
        row: isize,
        _table_view: Option<&VlcTableView>,
    ) -> Option<Arc<dyn MediaLibraryItemProtocol + Send + Sync>> {
        if row < 0 {
            return None;
        }
        self.internal_media_items.get(row as usize).cloned()
    }

    pub fn row_for_library_item(
        &self,
        library_item: Option<&dyn MediaLibraryItemProtocol>,
    ) -> Option<usize> {
        let target = library_item?;
        let target_id = target.library_id();
        self.internal_media_items
            .iter()
            .position(|item| item.library_id() == target_id)
    }

    pub fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        if self
            .internal_item
            .as_ref()
            .is_some_and(|item| item.item_kind() == VlcMediaLibraryItemKind::Playlist)
        {
            return VlcMediaLibraryParentGroupType::Playlist;
        }
        VlcMediaLibraryParentGroupType::Album
    }

    pub fn parent_item_for_table_view(
        &self,
        _table_view: Option<&VlcTableView>,
    ) -> Option<Arc<dyn MediaLibraryItemProtocol + Send + Sync>> {
        self.internal_item
            .as_ref()
            .filter(|item| item.item_kind() == VlcMediaLibraryItemKind::Playlist)
            .cloned()
    }
}

/// Container media-items table-view data source corresponding to
/// `VLCLibraryContainerMediaItemsDataSource`.
#[derive(Clone, Default)]
pub struct VlcLibraryContainerMediaItemsDataSource {
    base: VlcLibraryItemInternalMediaItemsDataSource,
}

impl VlcLibraryContainerMediaItemsDataSource {
    pub fn new() -> Self {
        Self {
            base: VlcLibraryItemInternalMediaItemsDataSource::new(),
        }
    }

    pub fn represented_item(&self) -> Option<Arc<dyn MediaLibraryItemProtocol + Send + Sync>> {
        self.base.represented_item()
    }

    pub fn set_represented_item(
        &mut self,
        represented_item: Option<Arc<dyn MediaLibraryItemProtocol + Send + Sync>>,
    ) {
        self.base.set_represented_item(represented_item);
    }

    pub fn number_of_rows_in_table_view(&self, table_view: Option<&VlcTableView>) -> usize {
        self.base.number_of_rows_in_table_view(table_view)
    }

    pub fn library_item_at_row(
        &self,
        row: isize,
        table_view: Option<&VlcTableView>,
    ) -> Option<Arc<dyn MediaLibraryItemProtocol + Send + Sync>> {
        self.base.library_item_at_row(row, table_view)
    }

    pub fn row_for_library_item(
        &self,
        library_item: Option<&dyn MediaLibraryItemProtocol>,
    ) -> Option<usize> {
        self.base.row_for_library_item(library_item)
    }

    /// Mirrors `-[VLCLibraryContainerMediaItemsDataSource parentItemForTableView:]`.
    pub fn parent_item_for_table_view(
        &self,
        _table_view: Option<&VlcTableView>,
    ) -> Option<Arc<dyn MediaLibraryItemProtocol + Send + Sync>> {
        self.represented_item()
    }

    /// Mirrors `-[VLCLibraryContainerMediaItemsDataSource currentParentType]`.
    pub fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        if self
            .represented_item()
            .is_some_and(|item| item.item_kind() == VlcMediaLibraryItemKind::Show)
        {
            return VlcMediaLibraryParentGroupType::Show;
        }
        self.base.current_parent_type()
    }

    /// Mirrors `-[VLCLibraryContainerMediaItemsDataSource representedItemAtRow:forTableView:]`.
    pub fn represented_item_at_row(
        &self,
        row: isize,
        table_view: Option<&VlcTableView>,
    ) -> Option<VlcLibraryRepresentedItem> {
        let item = self.library_item_at_row(row, table_view)?;
        Some(VlcLibraryRepresentedItem::with_parent(
            item,
            self.current_parent_type(),
            self.represented_item(),
            row,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_episodes() -> Vec<Arc<dyn MediaLibraryItemProtocol + Send + Sync>> {
        vec![
            Arc::new(VlcMediaLibraryMediaItem::new(101, "Episode 1").with_duration(vlc_tick_from_sec(1800))),
            Arc::new(VlcMediaLibraryMediaItem::new(102, "Episode 2").with_duration(vlc_tick_from_sec(1950))),
        ]
    }

    #[test]
    fn show_container_resolves_show_parent_type_and_represented_item() {
        let mut ds = VlcLibraryContainerMediaItemsDataSource::new();
        let show = Arc::new(VlcMediaLibraryContainerItem::new(
            10,
            "Sample Show",
            VlcMediaLibraryItemKind::Show,
            sample_episodes(),
        ));
        let table = VlcTableView::new("container-table");
        ds.set_represented_item(Some(show));

        assert_eq!(ds.current_parent_type(), VlcMediaLibraryParentGroupType::Show);
        assert_eq!(ds.number_of_rows_in_table_view(Some(&table)), 2);

        let parent = ds
            .parent_item_for_table_view(Some(&table))
            .expect("show parent should be returned");
        assert_eq!(parent.library_id(), 10);

        let rep = ds
            .represented_item_at_row(1, Some(&table))
            .expect("row 1 should produce represented item");
        assert_eq!(rep.item.library_id(), 102);
        assert_eq!(rep.item.display_string(), "Episode 2");
        assert_eq!(rep.parent_type, VlcMediaLibraryParentGroupType::Show);
        assert_eq!(rep.position_in_parent, 1);
        assert_eq!(rep.parent_item.as_ref().map(|p| p.library_id()), Some(10));
    }

    #[test]
    fn non_show_containers_delegate_parent_type_to_super_and_preserve_parent_item() {
        let mut ds = VlcLibraryContainerMediaItemsDataSource::new();

        let playlist = Arc::new(VlcMediaLibraryContainerItem::new(
            20,
            "My Playlist",
            VlcMediaLibraryItemKind::Playlist,
            sample_episodes(),
        ));
        ds.set_represented_item(Some(playlist));
        assert_eq!(
            ds.current_parent_type(),
            VlcMediaLibraryParentGroupType::Playlist
        );
        assert_eq!(
            ds.parent_item_for_table_view(None).map(|p| p.library_id()),
            Some(20)
        );

        let album = Arc::new(VlcMediaLibraryContainerItem::new(
            30,
            "My Album",
            VlcMediaLibraryItemKind::Album,
            sample_episodes(),
        ));
        ds.set_represented_item(Some(album));
        assert_eq!(ds.current_parent_type(), VlcMediaLibraryParentGroupType::Album);
        assert_eq!(
            ds.parent_item_for_table_view(None).map(|p| p.library_id()),
            Some(30)
        );
        let rep = ds.represented_item_at_row(0, None).expect("row 0 exists");
        assert_eq!(rep.parent_type, VlcMediaLibraryParentGroupType::Album);
        assert_eq!(rep.parent_item.map(|p| p.library_id()), Some(30));
    }

    #[test]
    fn out_of_bounds_rows_and_empty_source_return_none() {
        let mut ds = VlcLibraryContainerMediaItemsDataSource::new();
        assert_eq!(ds.number_of_rows_in_table_view(None), 0);
        assert!(ds.parent_item_for_table_view(None).is_none());
        assert!(ds.represented_item_at_row(0, None).is_none());
        assert_eq!(ds.current_parent_type(), VlcMediaLibraryParentGroupType::Album);

        let show = Arc::new(VlcMediaLibraryContainerItem::new(
            40,
            "Empty-Bounds Show",
            VlcMediaLibraryItemKind::Show,
            sample_episodes(),
        ));
        ds.set_represented_item(Some(show));
        assert!(ds.represented_item_at_row(-1, None).is_none());
        assert!(ds.represented_item_at_row(2, None).is_none());

        let target = VlcMediaLibraryMediaItem::new(102, "Episode 2");
        assert_eq!(ds.row_for_library_item(Some(&target)), Some(1));

        ds.set_represented_item(None);
        assert_eq!(ds.number_of_rows_in_table_view(None), 0);
        assert!(ds.represented_item_at_row(0, None).is_none());
    }
}
