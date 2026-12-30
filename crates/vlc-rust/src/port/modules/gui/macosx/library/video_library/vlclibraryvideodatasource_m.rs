//! Pure-Rust port of `modules/gui/macosx/library/video-library/VLCLibraryVideoDataSource.m`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/video-library/VLCLibraryVideoDataSource.m`
//! - Header: `modules/gui/macosx/library/video-library/VLCLibraryVideoDataSource.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance)

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::prelude::*;

/// Notification emitted when the displayed video collection changes.
pub const VLC_LIBRARY_VIDEO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION: &str =
    "VLCLibraryVideoDataSourceDisplayedCollectionChangedNotification";

/// Notification names observed from `VLCLibraryModel`.
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET: &str = "VLCLibraryModelVideoMediaListReset";
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelVideoMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelVideoMediaItemDeleted";
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentsMediaListReset";
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelRecentsMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentsMediaItemDeleted";

/// Collection view identifiers and supplementary element kinds referenced by the data source.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCollectionViewItemIdentifier";
pub const VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER: &str =
    "VLCLibrarySupplementaryElementViewIdentifier";
pub const NS_COLLECTION_ELEMENT_KIND_SECTION_HEADER: &str =
    "NSCollectionElementKindSectionHeader";
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";

/// UTI identifier used when creating pasteboard items for media library items.
pub const VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI: &str = "org.videolan.vlc.medialibraryitem";

/// Parent group classification (`VLCMediaLibraryParentGroupType` in `VLCLibraryDataTypes.h`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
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

impl VlcMediaLibraryParentGroupType {
    /// Converts a raw `usize` value into a `VlcMediaLibraryParentGroupType`.
    pub const fn from_raw(raw: usize) -> Option<Self> {
        match raw {
            0 => Some(Self::Unknown),
            1 => Some(Self::Album),
            2 => Some(Self::Artist),
            3 => Some(Self::Show),
            4 => Some(Self::Genre),
            5 => Some(Self::Group),
            6 => Some(Self::Folder),
            7 => Some(Self::Playlist),
            8 => Some(Self::AudioLibrary),
            9 => Some(Self::RecentAudios),
            10 => Some(Self::RecentVideos),
            11 => Some(Self::VideoLibrary),
            12 => Some(Self::RecentlyAddedVideos),
            13 => Some(Self::RecentlyAddedAudios),
            14 => Some(Self::FavoriteAudios),
            15 => Some(Self::MostPlayedAudios),
            16 => Some(Self::AllFavorites),
            _ => None,
        }
    }
}

/// Common interface matching `VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItem {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
}

/// Pure-Rust representation of `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub display_string: String,
    pub duration: VlcTick,
    pub play_count: u32,
    pub mrl: String,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryMediaItem {
    /// Creates a new media item with the given library ID and display string.
    pub fn new(library_id: i64, display_string: impl Into<String>) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            duration: VLC_TICK_INVALID,
            play_count: 0,
            mrl: String::new(),
            meta: VlcMeta::new(),
        }
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }
}

/// Group header item mirroring `VLCMediaLibraryDummyItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryDummyItem {
    pub display_string: String,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcMediaLibraryDummyItem {
    /// Creates a dummy item for a header row containing a group's media items.
    pub fn new(
        display_string: impl Into<String>,
        media_items: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        Self {
            display_string: display_string.into(),
            media_items,
        }
    }
}

/// Inner item held by a `VlcLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcRepresentedItemPayload {
    Media(VlcMediaLibraryMediaItem),
    DummyGroup(VlcMediaLibraryDummyItem),
}

/// Pure-Rust equivalent of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcRepresentedItemPayload,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    /// Creates a new represented item with an item payload and parent group type.
    pub fn new(
        item: VlcRepresentedItemPayload,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self { item, parent_type }
    }
}

/// Collection view index path (`NSIndexPath` for `NSCollectionView`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VlcIndexPath {
    pub section: usize,
    pub item: usize,
}

impl VlcIndexPath {
    /// Creates an index path for `item` in `section`.
    pub const fn for_item_in_section(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Pasteboard entry produced by `pasteboard_writer_for_row`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPasteboardItem {
    pub uti: String,
    pub library_id: i64,
    pub display_string: String,
}

/// Collection view item produced by `collection_view_item_for_represented_object_at_index_path`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcCollectionViewItem {
    pub identifier: String,
    pub index_path: VlcIndexPath,
    pub represented_item: VlcLibraryRepresentedItem,
}

/// Section header supplementary view produced for `NSCollectionElementKindSectionHeader`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSupplementaryElementView {
    pub kind: String,
    pub identifier: String,
    pub index_path: VlcIndexPath,
    pub string_value: String,
}

/// Supplementary media item detail view produced for
/// `VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaItemSupplementaryDetailView {
    pub kind: String,
    pub identifier: String,
    pub index_path: VlcIndexPath,
    pub represented_item: VlcLibraryRepresentedItem,
    pub selected_item: Option<VlcCollectionViewItem>,
}

/// Tagged supplementary view returned by `collection_view_view_for_supplementary_element_of_kind`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcCollectionViewSupplementaryElement {
    SectionHeader(VlcSupplementaryElementView),
    MediaItemDetail(VlcMediaItemSupplementaryDetailView),
}

/// Represents one row in the flattened table view model (`VLCLibraryVideoFlattenedRow`).
/// A row is either a section header or a media item within a section.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcLibraryVideoFlattenedRow {
    pub is_header: bool,
    pub parent_type: VlcMediaLibraryParentGroupType,
    /// Item index within the group's array, or `-1` for header rows.
    pub item_index: isize,
}

impl VlcLibraryVideoFlattenedRow {
    /// Creates a header row for `group`.
    pub const fn header_for_group(group: VlcMediaLibraryParentGroupType) -> Self {
        Self {
            is_header: true,
            parent_type: group,
            item_index: -1,
        }
    }

    /// Creates an item row at `index` in `group`.
    pub const fn item_at_index_in_group(
        index: usize,
        group: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self {
            is_header: false,
            parent_type: group,
            item_index: index as isize,
        }
    }
}

/// Backing model trait mirroring `VLCLibraryModel` queries used by `VLCLibraryVideoDataSource`.
pub trait VlcLibraryModelSource {
    fn list_of_recent_media(&self) -> Vec<VlcMediaLibraryMediaItem>;
    fn list_of_video_media(&self) -> Vec<VlcMediaLibraryMediaItem>;
}

/// Simple in-memory implementation of `VlcLibraryModelSource`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InMemoryVlcLibraryModel {
    pub recent_media: Vec<VlcMediaLibraryMediaItem>,
    pub video_media: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcLibraryModelSource for InMemoryVlcLibraryModel {
    fn list_of_recent_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.recent_media.clone()
    }

    fn list_of_video_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.video_media.clone()
    }
}

/// Binding state for attached `NSTableView` / `NSCollectionView` instances.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VlcViewDataSourceBinding {
    #[default]
    Unbound,
    ThisDataSource,
    OtherDataSource,
}

/// Recorded UI and notification side-effects emitted by `VlcLibraryVideoDataSource`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcDataSourceEvent {
    FlowLayoutReset,
    TableViewReloadData,
    TableViewReloadRows {
        row_indexes: Vec<usize>,
        column_indexes: Vec<usize>,
    },
    CollectionViewReloadData,
    CollectionViewReloadItems(Vec<VlcIndexPath>),
    CollectionViewDeleteItems(Vec<VlcIndexPath>),
    NotificationPosted {
        name: String,
    },
}

/// Pure-Rust port of `VLCLibraryVideoDataSource`.
pub struct VlcLibraryVideoDataSource {
    recents_array: Vec<VlcMediaLibraryMediaItem>,
    library_array: Vec<VlcMediaLibraryMediaItem>,
    prior_num_video_sections: usize,
    flattened_rows: Vec<VlcLibraryVideoFlattenedRow>,
    library_model: Option<Arc<dyn VlcLibraryModelSource + Send + Sync>>,
    table_view_binding: VlcViewDataSourceBinding,
    collection_view_binding: VlcViewDataSourceBinding,
    observed_notifications: BTreeSet<&'static str>,
    events: Vec<VlcDataSourceEvent>,
}

impl Default for VlcLibraryVideoDataSource {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryVideoDataSource {
    /// Initializes a new `VlcLibraryVideoDataSource` and connects notification observers.
    pub fn new() -> Self {
        let mut ds = Self {
            recents_array: Vec::new(),
            library_array: Vec::new(),
            prior_num_video_sections: 0,
            flattened_rows: Vec::new(),
            library_model: None,
            table_view_binding: VlcViewDataSourceBinding::Unbound,
            collection_view_binding: VlcViewDataSourceBinding::Unbound,
            observed_notifications: BTreeSet::new(),
            events: Vec::new(),
        };
        ds.connect();
        ds
    }

    /// Sets the backing `VLCLibraryModel` source.
    pub fn set_library_model(
        &mut self,
        model: Option<Arc<dyn VlcLibraryModelSource + Send + Sync>>,
    ) {
        self.library_model = model;
    }

    /// Sets the table view data-source binding state (for safety checks during reloads).
    pub fn set_table_view_binding(&mut self, binding: VlcViewDataSourceBinding) {
        self.table_view_binding = binding;
    }

    /// Sets the collection view data-source binding state (for safety checks during reloads).
    pub fn set_collection_view_binding(&mut self, binding: VlcViewDataSourceBinding) {
        self.collection_view_binding = binding;
    }

    /// Returns the number of video sections observed during the last `number_of_sections_in_collection_view` call.
    pub fn prior_num_video_sections(&self) -> usize {
        self.prior_num_video_sections
    }

    /// Returns an immutable slice of the flattened rows.
    pub fn flattened_rows(&self) -> &[VlcLibraryVideoFlattenedRow] {
        &self.flattened_rows
    }

    /// Returns the currently registered model notification names.
    pub fn observed_notifications(&self) -> &BTreeSet<&'static str> {
        &self.observed_notifications
    }

    /// Drains and returns all recorded UI/notification events since the last drain.
    pub fn take_events(&mut self) -> Vec<VlcDataSourceEvent> {
        std::mem::take(&mut self.events)
    }

    /// Finds the index of the item with `library_id` in `array` (`indexOfMediaItem:inArray:`).
    pub fn index_of_media_item(
        library_id: i64,
        array: &[VlcMediaLibraryMediaItem],
    ) -> Option<usize> {
        array.iter().position(|item| item.library_id == library_id)
    }

    /// Registers notification observers on `NSNotificationCenter` and reloads data.
    pub fn connect(&mut self) {
        self.observed_notifications
            .insert(VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET);
        self.observed_notifications
            .insert(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED);
        self.observed_notifications
            .insert(VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED);
        self.observed_notifications
            .insert(VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED);
        self.observed_notifications
            .insert(VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET);
        self.observed_notifications
            .insert(VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_UPDATED);
        self.observed_notifications
            .insert(VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED);

        let _ = self.reload_data();
    }

    /// Unregisters all notification observers (`disconnect`).
    pub fn disconnect(&mut self) {
        self.observed_notifications.clear();
    }

    /// Dispatches a named notification if the data source is currently observing it.
    pub fn handle_notification(
        &mut self,
        notification_name: &str,
        media_item: Option<VlcMediaLibraryMediaItem>,
    ) -> VlcResult<()> {
        if !self.observed_notifications.contains(notification_name) {
            return Ok(());
        }

        match notification_name {
            VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET | VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED => {
                self.library_model_video_list_reset()
            }
            VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED => {
                let item = media_item.ok_or_else(|| {
                    VlcError::InvalidArg(
                        "Media item updated notification should carry valid media item".into(),
                    )
                })?;
                self.library_model_video_item_updated(item)
            }
            VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED => {
                let item = media_item.ok_or_else(|| {
                    VlcError::InvalidArg(
                        "Media item deleted notification should carry valid media item".into(),
                    )
                })?;
                self.library_model_video_item_deleted(item)
            }
            VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET => self.library_model_recents_list_reset(),
            VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_UPDATED => {
                let item = media_item.ok_or_else(|| {
                    VlcError::InvalidArg(
                        "Media item updated notification should carry valid media item".into(),
                    )
                })?;
                self.library_model_recents_item_updated(item)
            }
            VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED => {
                let item = media_item.ok_or_else(|| {
                    VlcError::InvalidArg(
                        "Media item deleted notification should carry valid media item".into(),
                    )
                })?;
                self.library_model_recents_item_deleted(item)
            }
            _ => Ok(()),
        }
    }

    pub fn library_model_video_list_reset(&mut self) -> VlcResult<()> {
        self.reload_data()
    }

    pub fn library_model_video_item_updated(
        &mut self,
        media_item: VlcMediaLibraryMediaItem,
    ) -> VlcResult<()> {
        self.reload_data_for_media_item(media_item, VlcMediaLibraryParentGroupType::VideoLibrary)
    }

    pub fn library_model_video_item_deleted(
        &mut self,
        media_item: VlcMediaLibraryMediaItem,
    ) -> VlcResult<()> {
        self.delete_data_for_media_item(media_item, VlcMediaLibraryParentGroupType::VideoLibrary)
    }

    pub fn library_model_recents_list_reset(&mut self) -> VlcResult<()> {
        self.reload_data()
    }

    pub fn library_model_recents_item_updated(
        &mut self,
        media_item: VlcMediaLibraryMediaItem,
    ) -> VlcResult<()> {
        self.reload_data_for_media_item(media_item, VlcMediaLibraryParentGroupType::RecentVideos)
    }

    pub fn library_model_recents_item_deleted(
        &mut self,
        media_item: VlcMediaLibraryMediaItem,
    ) -> VlcResult<()> {
        self.delete_data_for_media_item(media_item, VlcMediaLibraryParentGroupType::RecentVideos)
    }

    // MARK: - Flattened row model

    /// Returns the media item slice for `group` (`arrayForGroup:`).
    pub fn array_for_group(
        &self,
        group: VlcMediaLibraryParentGroupType,
    ) -> &[VlcMediaLibraryMediaItem] {
        match group {
            VlcMediaLibraryParentGroupType::RecentVideos => &self.recents_array,
            VlcMediaLibraryParentGroupType::VideoLibrary => &self.library_array,
            _ => &[],
        }
    }

    fn array_for_group_mut(
        &mut self,
        group: VlcMediaLibraryParentGroupType,
    ) -> Option<&mut Vec<VlcMediaLibraryMediaItem>> {
        match group {
            VlcMediaLibraryParentGroupType::RecentVideos => Some(&mut self.recents_array),
            VlcMediaLibraryParentGroupType::VideoLibrary => Some(&mut self.library_array),
            _ => None,
        }
    }

    /// Rebuilds the flattened row table from `_recentsArray` and `_libraryArray` (`rebuildFlattenedRows`).
    pub fn rebuild_flattened_rows(&mut self) {
        let mut rows = Vec::new();

        let recents_count = self.recents_array.len();
        if recents_count > 0 {
            rows.push(VlcLibraryVideoFlattenedRow::header_for_group(
                VlcMediaLibraryParentGroupType::RecentVideos,
            ));
            for i in 0..recents_count {
                rows.push(VlcLibraryVideoFlattenedRow::item_at_index_in_group(
                    i,
                    VlcMediaLibraryParentGroupType::RecentVideos,
                ));
            }
        }

        let library_count = self.library_array.len();
        if library_count > 0 {
            rows.push(VlcLibraryVideoFlattenedRow::header_for_group(
                VlcMediaLibraryParentGroupType::VideoLibrary,
            ));
            for i in 0..library_count {
                rows.push(VlcLibraryVideoFlattenedRow::item_at_index_in_group(
                    i,
                    VlcMediaLibraryParentGroupType::VideoLibrary,
                ));
            }
        }

        self.flattened_rows = rows;
    }

    /// Reloads recent and video media from `library_model` and notifies attached views (`reloadData`).
    pub fn reload_data(&mut self) -> VlcResult<()> {
        let Some(model) = self.library_model.as_ref() else {
            return Ok(());
        };

        self.events.push(VlcDataSourceEvent::FlowLayoutReset);

        self.recents_array = model.list_of_recent_media();
        self.library_array = model.list_of_video_media();

        self.rebuild_flattened_rows();

        if self.table_view_binding == VlcViewDataSourceBinding::OtherDataSource {
            return Err(VlcError::InvalidArg(
                "Cannot reload a table view with a different data source".into(),
            ));
        }
        self.events.push(VlcDataSourceEvent::TableViewReloadData);

        if self.collection_view_binding == VlcViewDataSourceBinding::OtherDataSource {
            return Err(VlcError::InvalidArg(
                "Cannot reload a collection view with a different data source".into(),
            ));
        }
        self.events
            .push(VlcDataSourceEvent::CollectionViewReloadData);

        self.events.push(VlcDataSourceEvent::NotificationPosted {
            name: VLC_LIBRARY_VIDEO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION.into(),
        });

        Ok(())
    }

    /// Finds the flattened row index for `item_index` within `group`
    /// (`flattenedRowIndexForItemIndex:inGroup:`).
    pub fn flattened_row_index_for_item_index(
        &self,
        item_index: usize,
        group: VlcMediaLibraryParentGroupType,
    ) -> Option<usize> {
        self.flattened_rows.iter().position(|flat_row| {
            !flat_row.is_header
                && flat_row.parent_type == group
                && flat_row.item_index == item_index as isize
        })
    }

    fn change_data_for_specific_media_item<F, C>(
        &mut self,
        media_item: &VlcMediaLibraryMediaItem,
        group: VlcMediaLibraryParentGroupType,
        array_operation: F,
        completion_handler: C,
    ) -> VlcResult<()>
    where
        F: FnOnce(&mut Vec<VlcMediaLibraryMediaItem>, usize),
        C: FnOnce(&mut Self, usize) -> VlcResult<()>,
    {
        let media_item_index = {
            let Some(group_array) = self.array_for_group_mut(group) else {
                return Ok(());
            };
            let Some(idx) = Self::index_of_media_item(media_item.library_id, group_array) else {
                return Ok(());
            };
            idx
        };

        // Find the flattened row index BEFORE mutating the arrays.
        let flat_row_index = self.flattened_row_index_for_item_index(media_item_index, group);

        if let Some(group_array) = self.array_for_group_mut(group) {
            array_operation(group_array, media_item_index);
        }
        self.rebuild_flattened_rows();

        completion_handler(self, media_item_index)?;

        // Targeted table view update using flattened row index.
        if let Some(row_idx) = flat_row_index {
            if self.table_view_binding == VlcViewDataSourceBinding::OtherDataSource {
                return Err(VlcError::InvalidArg(
                    "Cannot reload a table view with a different data source".into(),
                ));
            }
            self.events.push(VlcDataSourceEvent::TableViewReloadRows {
                row_indexes: vec![row_idx],
                column_indexes: vec![0],
            });
        }

        self.events.push(VlcDataSourceEvent::NotificationPosted {
            name: VLC_LIBRARY_VIDEO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION.into(),
        });

        Ok(())
    }

    /// Updates a specific media item in `group` and emits targeted view reloads
    /// (`reloadDataForMediaItem:inVideoGroup:`).
    pub fn reload_data_for_media_item(
        &mut self,
        media_item: VlcMediaLibraryMediaItem,
        group: VlcMediaLibraryParentGroupType,
    ) -> VlcResult<()> {
        let replacement = media_item.clone();
        self.change_data_for_specific_media_item(
            &media_item,
            group,
            move |media_array, idx| {
                media_array[idx] = replacement;
            },
            |this, item_idx| {
                if this.collection_view_binding == VlcViewDataSourceBinding::OtherDataSource {
                    return Err(VlcError::InvalidArg(
                        "Cannot reload a collection view with a different data source".into(),
                    ));
                }
                if let Some(section) = this.video_group_to_row(group) {
                    this.events
                        .push(VlcDataSourceEvent::CollectionViewReloadItems(vec![
                            VlcIndexPath::for_item_in_section(item_idx, section),
                        ]));
                }
                Ok(())
            },
        )
    }

    /// Deletes a specific media item from `group` and emits targeted view deletions
    /// (`deleteDataForMediaItem:inVideoGroup:`).
    pub fn delete_data_for_media_item(
        &mut self,
        media_item: VlcMediaLibraryMediaItem,
        group: VlcMediaLibraryParentGroupType,
    ) -> VlcResult<()> {
        self.change_data_for_specific_media_item(
            &media_item,
            group,
            |media_array, idx| {
                media_array.remove(idx);
            },
            |this, item_idx| {
                if this.collection_view_binding == VlcViewDataSourceBinding::OtherDataSource {
                    return Err(VlcError::InvalidArg(
                        "Cannot reload a collection view with a different data source".into(),
                    ));
                }
                if let Some(section) = this.video_group_to_row(group) {
                    this.events
                        .push(VlcDataSourceEvent::CollectionViewDeleteItems(vec![
                            VlcIndexPath::for_item_in_section(item_idx, section),
                        ]));
                }
                Ok(())
            },
        )
    }

    // MARK: - Public query methods

    /// Returns `true` if `row` is a valid flattened row index representing a section header (`isHeaderRow:`).
    pub fn is_header_row(&self, row: isize) -> bool {
        if row < 0 {
            return false;
        }
        self.flattened_rows
            .get(row as usize)
            .is_some_and(|r| r.is_header)
    }

    /// Returns the `VlcMediaLibraryParentGroupType` for flattened `row` (`parentTypeForRow:`).
    pub fn parent_type_for_row(&self, row: isize) -> VlcMediaLibraryParentGroupType {
        if row < 0 {
            return VlcMediaLibraryParentGroupType::Unknown;
        }
        self.flattened_rows
            .get(row as usize)
            .map_or(VlcMediaLibraryParentGroupType::Unknown, |r| r.parent_type)
    }

    /// Returns the section title for flattened `row` (`titleForRow:`).
    pub fn title_for_row(&self, row: isize) -> &'static str {
        self.title_for_video_group(self.parent_type_for_row(row))
    }

    /// Builds a `VlcLibraryRepresentedItem` for header `row` (`representedItemForHeaderRow:`).
    pub fn represented_item_for_header_row(
        &self,
        row: isize,
    ) -> Option<VlcLibraryRepresentedItem> {
        if !self.is_header_row(row) {
            return None;
        }

        let parent_type = self.parent_type_for_row(row);
        let group_array = self.array_for_group(parent_type);
        if group_array.is_empty() {
            return None;
        }

        let title = self.title_for_video_group(parent_type);
        let group_item = VlcMediaLibraryDummyItem::new(title, group_array.to_vec());
        Some(VlcLibraryRepresentedItem::new(
            VlcRepresentedItemPayload::DummyGroup(group_item),
            parent_type,
        ))
    }

    // MARK: - Table view data source (sectioned flat table)

    /// Returns `true` when there is at least one recent video item (`recentItemsPresent`).
    pub fn recent_items_present(&self) -> bool {
        !self.recents_array.is_empty()
    }

    /// Offset between 0-based collection view sections and `VlcMediaLibraryParentGroupType`
    /// (`rowToVideoGroupAdjustment`).
    pub fn row_to_video_group_adjustment(&self) -> usize {
        let first_entry = VlcMediaLibraryParentGroupType::RecentVideos as usize;
        if self.recent_items_present() {
            first_entry
        } else {
            first_entry + 1
        }
    }

    /// Maps a collection view section index to `VlcMediaLibraryParentGroupType` (`rowToVideoGroup:`).
    pub fn row_to_video_group(&self, row: isize) -> Option<VlcMediaLibraryParentGroupType> {
        let adj = self.row_to_video_group_adjustment() as isize;
        let raw = row.checked_add(adj)?;
        if raw < 0 {
            return None;
        }
        VlcMediaLibraryParentGroupType::from_raw(raw as usize)
    }

    /// Maps a `VlcMediaLibraryParentGroupType` to a 0-based collection view section index
    /// (`videoGroupToRow:`).
    pub fn video_group_to_row(
        &self,
        video_group: VlcMediaLibraryParentGroupType,
    ) -> Option<usize> {
        let adj = self.row_to_video_group_adjustment();
        (video_group as usize).checked_sub(adj)
    }

    /// Returns the total number of rows in the flattened table view (`numberOfRowsInTableView:`).
    pub fn number_of_rows_in_table_view(&self) -> usize {
        self.flattened_rows.len()
    }

    /// Creates a pasteboard item for `row`, or `None` for header/out-of-bounds rows
    /// (`tableView:pasteboardWriterForRow:`).
    pub fn pasteboard_writer_for_row(&self, row: isize) -> Option<VlcPasteboardItem> {
        if self.is_header_row(row) {
            return None;
        }
        let library_item = self.library_item_at_row(row)?;
        Some(VlcPasteboardItem {
            uti: VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI.into(),
            library_id: library_item.library_id(),
            display_string: library_item.display_string().to_owned(),
        })
    }

    /// Returns the media item at flattened table `row`, or `None` for header/out-of-bounds rows
    /// (`libraryItemAtRow:forTableView:`).
    pub fn library_item_at_row(&self, row: isize) -> Option<&VlcMediaLibraryMediaItem> {
        if row < 0 {
            return None;
        }
        let flat_row = self.flattened_rows.get(row as usize)?;
        if flat_row.is_header || flat_row.item_index < 0 {
            return None;
        }
        let group_array = self.array_for_group(flat_row.parent_type);
        group_array.get(flat_row.item_index as usize)
    }

    /// Finds the flattened table row index matching `library_id` (`rowForLibraryItem:`).
    pub fn row_for_library_item(&self, library_id: i64) -> Option<usize> {
        for (i, flat_row) in self.flattened_rows.iter().enumerate() {
            if flat_row.is_header || flat_row.item_index < 0 {
                continue;
            }
            let group_array = self.array_for_group(flat_row.parent_type);
            if group_array
                .get(flat_row.item_index as usize)
                .is_some_and(|item| item.library_id() == library_id)
            {
                return Some(i);
            }
        }
        None
    }

    /// Returns the default parent group type for the video data source (`currentParentType`).
    pub const fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::VideoLibrary
    }

    // MARK: - Collection view data source and delegation

    /// Returns the media item at `index_path` (`libraryItemAtIndexPath:forCollectionView:`).
    pub fn library_item_at_index_path(
        &self,
        index_path: VlcIndexPath,
    ) -> VlcResult<&VlcMediaLibraryMediaItem> {
        let group = self
            .row_to_video_group(index_path.section as isize)
            .ok_or_else(|| VlcError::InvalidArg("Unknown video group received".into()))?;
        match group {
            VlcMediaLibraryParentGroupType::RecentVideos => self
                .recents_array
                .get(index_path.item)
                .ok_or_else(|| VlcError::NotFound("Recent video index out of bounds".into())),
            VlcMediaLibraryParentGroupType::VideoLibrary => self
                .library_array
                .get(index_path.item)
                .ok_or_else(|| VlcError::NotFound("Video library index out of bounds".into())),
            _ => Err(VlcError::InvalidArg("Unknown video group received".into())),
        }
    }

    /// Returns the `VlcIndexPath` for a library item (`indexPathForLibraryItem:`).
    pub fn index_path_for_library_item(&self, library_id: i64) -> Option<VlcIndexPath> {
        let row = self.row_for_library_item(library_id)?;
        let section = self.video_group_to_row(VlcMediaLibraryParentGroupType::VideoLibrary)?;
        Some(VlcIndexPath::for_item_in_section(row, section))
    }

    /// Builds `VlcLibraryRepresentedItem` values for each `index_path` in `index_paths`
    /// (`representedItemsAtIndexPaths:forCollectionView:`).
    pub fn represented_items_at_index_paths(
        &self,
        index_paths: &[VlcIndexPath],
    ) -> VlcResult<Vec<VlcLibraryRepresentedItem>> {
        let mut represented_items = Vec::with_capacity(index_paths.len());
        for &index_path in index_paths {
            let parent_type = self
                .row_to_video_group(index_path.section as isize)
                .unwrap_or(VlcMediaLibraryParentGroupType::Unknown);
            let library_item = self.library_item_at_index_path(index_path)?.clone();
            represented_items.push(VlcLibraryRepresentedItem::new(
                VlcRepresentedItemPayload::Media(library_item),
                parent_type,
            ));
        }
        Ok(represented_items)
    }

    /// Returns the localized display title for `video_group` (`titleForVideoGroup:`).
    pub fn title_for_video_group(&self, video_group: VlcMediaLibraryParentGroupType) -> &'static str {
        match video_group {
            VlcMediaLibraryParentGroupType::RecentVideos => "Recents",
            VlcMediaLibraryParentGroupType::VideoLibrary => "Library",
            _ => "",
        }
    }

    /// Returns the number of collection view sections and updates `prior_num_video_sections`
    /// (`numberOfSectionsInCollectionView:`).
    pub fn number_of_sections_in_collection_view(&mut self) -> usize {
        self.prior_num_video_sections = if self.recent_items_present() { 2 } else { 1 };
        self.prior_num_video_sections
    }

    /// Returns the number of items in collection view `section`
    /// (`collectionView:numberOfItemsInSection:`).
    pub fn collection_view_number_of_items_in_section(&self, section: isize) -> Option<usize> {
        let group = self.row_to_video_group(section)?;
        match group {
            VlcMediaLibraryParentGroupType::RecentVideos => Some(self.recents_array.len()),
            VlcMediaLibraryParentGroupType::VideoLibrary => Some(self.library_array.len()),
            _ => None,
        }
    }

    /// Constructs a `VlcCollectionViewItem` for `index_path`
    /// (`collectionView:itemForRepresentedObjectAtIndexPath:`).
    pub fn collection_view_item_for_represented_object_at_index_path(
        &self,
        index_path: VlcIndexPath,
    ) -> VlcResult<VlcCollectionViewItem> {
        let parent_type = self
            .row_to_video_group(index_path.section as isize)
            .ok_or_else(|| VlcError::InvalidArg("Unknown video group received".into()))?;
        let item = self.library_item_at_index_path(index_path)?.clone();
        let represented_item =
            VlcLibraryRepresentedItem::new(VlcRepresentedItemPayload::Media(item), parent_type);
        Ok(VlcCollectionViewItem {
            identifier: VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER.into(),
            index_path,
            represented_item,
        })
    }

    /// Constructs a supplementary view for `kind` at `index_path`
    /// (`collectionView:viewForSupplementaryElementOfKind:atIndexPath:`).
    pub fn collection_view_view_for_supplementary_element_of_kind(
        &self,
        kind: &str,
        index_path: VlcIndexPath,
    ) -> VlcResult<Option<VlcCollectionViewSupplementaryElement>> {
        if kind == NS_COLLECTION_ELEMENT_KIND_SECTION_HEADER {
            let video_group = self
                .row_to_video_group(index_path.section as isize)
                .unwrap_or(VlcMediaLibraryParentGroupType::Unknown);
            let title = self.title_for_video_group(video_group);
            return Ok(Some(VlcCollectionViewSupplementaryElement::SectionHeader(
                VlcSupplementaryElementView {
                    kind: kind.to_owned(),
                    identifier: VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER.into(),
                    index_path,
                    string_value: title.to_owned(),
                },
            )));
        }

        if kind == VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND {
            let item = self.library_item_at_index_path(index_path)?.clone();
            let represented_item = VlcLibraryRepresentedItem::new(
                VlcRepresentedItemPayload::Media(item),
                self.current_parent_type(),
            );
            let selected_item = self
                .collection_view_item_for_represented_object_at_index_path(index_path)
                .ok();
            return Ok(Some(
                VlcCollectionViewSupplementaryElement::MediaItemDetail(
                    VlcMediaItemSupplementaryDetailView {
                        kind: kind.to_owned(),
                        identifier:
                            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
                                .into(),
                        index_path,
                        represented_item,
                        selected_item,
                    },
                ),
            ));
        }

        Ok(None)
    }

    /// Returns the supplementary detail view kind (`supplementaryDetailViewKind`).
    pub const fn supplementary_detail_view_kind(&self) -> &'static str {
        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_model(recents: Vec<(i64, &str)>, library: Vec<(i64, &str)>) -> Arc<InMemoryVlcLibraryModel> {
        Arc::new(InMemoryVlcLibraryModel {
            recent_media: recents
                .into_iter()
                .map(|(id, name)| VlcMediaLibraryMediaItem::new(id, name))
                .collect(),
            video_media: library
                .into_iter()
                .map(|(id, name)| VlcMediaLibraryMediaItem::new(id, name))
                .collect(),
        })
    }

    #[test]
    fn flattened_rows_and_group_mapping_with_and_without_recents() {
        let mut ds = VlcLibraryVideoDataSource::new();
        assert_eq!(ds.observed_notifications().len(), 7);

        ds.set_library_model(Some(sample_model(
            vec![(101, "Recent Clip")],
            vec![(201, "Movie A"), (202, "Movie B")],
        )));
        ds.reload_data().unwrap();

        assert_eq!(ds.number_of_sections_in_collection_view(), 2);
        assert_eq!(ds.prior_num_video_sections(), 2);
        assert_eq!(ds.number_of_rows_in_table_view(), 5);
        assert!(ds.is_header_row(0));
        assert_eq!(ds.title_for_row(0), "Recents");
        assert!(!ds.is_header_row(1));
        assert_eq!(ds.library_item_at_row(1).unwrap().library_id, 101);
        assert!(ds.is_header_row(2));
        assert_eq!(ds.title_for_row(2), "Library");
        assert_eq!(ds.library_item_at_row(4).unwrap().library_id, 202);
        assert_eq!(
            ds.row_to_video_group(0),
            Some(VlcMediaLibraryParentGroupType::RecentVideos)
        );
        assert_eq!(
            ds.video_group_to_row(VlcMediaLibraryParentGroupType::VideoLibrary),
            Some(1)
        );

        // Without recents, section 0 maps directly to VideoLibrary.
        ds.set_library_model(Some(sample_model(vec![], vec![(201, "Movie A")])));
        ds.reload_data().unwrap();
        assert_eq!(ds.number_of_sections_in_collection_view(), 1);
        assert_eq!(ds.number_of_rows_in_table_view(), 2);
        assert_eq!(
            ds.row_to_video_group(0),
            Some(VlcMediaLibraryParentGroupType::VideoLibrary)
        );
        assert_eq!(
            ds.video_group_to_row(VlcMediaLibraryParentGroupType::VideoLibrary),
            Some(0)
        );
    }

    #[test]
    fn targeted_update_and_delete_preserve_pre_mutation_flattened_row_and_emit_events() {
        let mut ds = VlcLibraryVideoDataSource::new();
        ds.set_library_model(Some(sample_model(
            vec![(10, "Recent 1")],
            vec![(20, "Video 1"), (30, "Video 2")],
        )));
        ds.reload_data().unwrap();
        let _ = ds.take_events();

        let mut updated = VlcMediaLibraryMediaItem::new(20, "Video 1 Remastered");
        updated.duration = vlc_tick_from_sec(120);
        ds.handle_notification(
            VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED,
            Some(updated),
        )
        .unwrap();

        assert_eq!(
            ds.library_item_at_row(3).unwrap().display_string,
            "Video 1 Remastered"
        );
        let events = ds.take_events();
        assert!(events.contains(&VlcDataSourceEvent::CollectionViewReloadItems(vec![
            VlcIndexPath::for_item_in_section(0, 1)
        ])));
        assert!(events.contains(&VlcDataSourceEvent::TableViewReloadRows {
            row_indexes: vec![3],
            column_indexes: vec![0],
        }));

        // Delete item 20 and verify flattened rows shrink and deletion index path matches.
        ds.handle_notification(
            VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED,
            Some(VlcMediaLibraryMediaItem::new(20, "")),
        )
        .unwrap();
        assert_eq!(ds.number_of_rows_in_table_view(), 4);
        assert_eq!(ds.library_item_at_row(3).unwrap().library_id, 30);
        let del_events = ds.take_events();
        assert!(del_events.contains(&VlcDataSourceEvent::CollectionViewDeleteItems(vec![
            VlcIndexPath::for_item_in_section(0, 1)
        ])));
    }

    #[test]
    fn header_represented_item_pasteboard_and_supplementary_views() {
        let mut ds = VlcLibraryVideoDataSource::new();
        ds.set_library_model(Some(sample_model(vec![], vec![(77, "Clip 77")])));
        ds.reload_data().unwrap();

        // Header row returns dummy represented item and no pasteboard writer.
        let header_rep = ds.represented_item_for_header_row(0).unwrap();
        assert_eq!(header_rep.parent_type, VlcMediaLibraryParentGroupType::VideoLibrary);
        assert!(ds.pasteboard_writer_for_row(0).is_none());

        let pb = ds.pasteboard_writer_for_row(1).unwrap();
        assert_eq!(pb.library_id, 77);
        assert_eq!(pb.display_string, "Clip 77");

        let idx_path = VlcIndexPath::for_item_in_section(0, 0);
        let header_view = ds
            .collection_view_view_for_supplementary_element_of_kind(
                NS_COLLECTION_ELEMENT_KIND_SECTION_HEADER,
                idx_path,
            )
            .unwrap()
            .unwrap();
        match header_view {
            VlcCollectionViewSupplementaryElement::SectionHeader(v) => {
                assert_eq!(v.string_value, "Library");
            }
            _ => panic!("expected section header supplementary view"),
        }

        let detail_view = ds
            .collection_view_view_for_supplementary_element_of_kind(
                ds.supplementary_detail_view_kind(),
                idx_path,
            )
            .unwrap()
            .unwrap();
        match detail_view {
            VlcCollectionViewSupplementaryElement::MediaItemDetail(v) => {
                assert_eq!(v.represented_item.parent_type, VlcMediaLibraryParentGroupType::VideoLibrary);
                assert!(v.selected_item.is_some());
            }
            _ => panic!("expected media item detail supplementary view"),
        }
    }

    #[test]
    fn disconnect_and_mismatched_view_binding_guards() {
        let mut ds = VlcLibraryVideoDataSource::new();
        ds.set_library_model(Some(sample_model(vec![], vec![(1, "Alpha")])));
        ds.disconnect();
        assert!(ds.observed_notifications().is_empty());

        // Notifications are ignored while disconnected.
        ds.handle_notification(VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET, None)
            .unwrap();
        assert_eq!(ds.number_of_rows_in_table_view(), 0);

        // Reconnect, then verify mismatched table view binding is caught cleanly.
        ds.connect();
        assert_eq!(ds.number_of_rows_in_table_view(), 2);
        ds.set_table_view_binding(VlcViewDataSourceBinding::OtherDataSource);
        assert!(ds.reload_data().is_err());
    }
}
