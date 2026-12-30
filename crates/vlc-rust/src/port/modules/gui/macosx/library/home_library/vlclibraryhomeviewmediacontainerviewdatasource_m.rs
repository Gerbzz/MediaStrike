//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewMediaContainerViewDataSource.m`
//! (and its companion header `VLCLibraryHomeViewMediaContainerViewDataSource.h`).
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later
//! version (GPL-2.0-or-later) / compatible LGPL-2.1-or-later terms per the
//! upstream VLC repository.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Notification posted whenever the displayed collection array changes.
pub const VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION:
    &str = "VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification";

/// Default collection view item identifier used by the home library container.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCollectionViewItemIdentifier";

/// Nib name for the media item supplementary detail view.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_NIB: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailView";

/// Supplementary view kind for media item detail popovers/drawers.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";

/// Supplementary view reuse identifier for media item detail views.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";

/// Notification names observed by [`VlcLibraryHomeViewMediaContainerViewDataSource`].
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
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentlyAddedVideoMediaListReset";
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentlyAddedAudioMediaListReset";

/// Parent group classifications (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    VideoLibrary,
    RecentVideos,
    RecentlyAddedVideos,
    RecentlyAddedAudios,
    Other(i32),
}

/// Group descriptor (`VLCLibraryMediaCollectionViewGroupDescriptor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcLibraryMediaCollectionViewGroupDescriptor {
    pub group: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryMediaCollectionViewGroupDescriptor {
    pub const fn new(group: VlcMediaLibraryParentGroupType) -> Self {
        Self { group }
    }
}

/// Media item model (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// Represented item wrapper (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryRepresentedItem {
    pub item: Option<VlcMediaLibraryMediaItem>,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    pub fn new(
        item: Option<VlcMediaLibraryMediaItem>,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self { item, parent_type }
    }
}

/// Collection view scroll direction (`NSCollectionViewScrollDirection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcCollectionViewScrollDirection {
    #[default]
    Vertical,
    Horizontal,
}

/// Flow layout configuration (`VLCLibraryCollectionViewFlowLayout`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryCollectionViewFlowLayout {
    pub scroll_direction: VlcCollectionViewScrollDirection,
}

/// Zero-based section/item index path (`NSIndexPath`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VlcIndexPath {
    pub section: usize,
    pub item: usize,
}

impl VlcIndexPath {
    pub const fn for_item(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Collection view item produced by `itemForRepresentedObjectAtIndexPath:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryCollectionViewItem {
    pub identifier: String,
    pub index_path: VlcIndexPath,
    pub represented_item: VlcLibraryRepresentedItem,
}

/// Supplementary detail view produced by `viewForSupplementaryElementOfKind:atIndexPath:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryCollectionViewMediaItemSupplementaryDetailView {
    pub kind: String,
    pub identifier: String,
    pub index_path: VlcIndexPath,
    pub represented_item: VlcLibraryRepresentedItem,
    pub selected_item: Option<VlcLibraryCollectionViewItem>,
    pub layout_scroll_direction: Option<VlcCollectionViewScrollDirection>,
}

/// Backing library model lists queried during background reloads (`VLCLibraryModel`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcLibraryModel {
    pub list_of_recently_added_video_media: Vec<VlcMediaLibraryMediaItem>,
    pub list_of_recently_added_audio_media: Vec<VlcMediaLibraryMediaItem>,
    pub list_of_video_media: Vec<VlcMediaLibraryMediaItem>,
    pub list_of_recent_media: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcLibraryModel {
    /// Returns the media list corresponding to `group`, or `None` if unsupported.
    pub fn media_list_for_group(
        &self,
        group: VlcMediaLibraryParentGroupType,
    ) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        match group {
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos => {
                Some(self.list_of_recently_added_video_media.clone())
            }
            VlcMediaLibraryParentGroupType::RecentlyAddedAudios => {
                Some(self.list_of_recently_added_audio_media.clone())
            }
            VlcMediaLibraryParentGroupType::VideoLibrary => {
                Some(self.list_of_video_media.clone())
            }
            VlcMediaLibraryParentGroupType::RecentVideos => Some(self.list_of_recent_media.clone()),
            VlcMediaLibraryParentGroupType::Unknown | VlcMediaLibraryParentGroupType::Other(_) => {
                None
            }
        }
    }
}

/// Pending media item mutation recorded while an async reload is in flight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcPendingMediaChange {
    Updated(VlcMediaLibraryMediaItem),
    Deleted,
}

/// Ticket representing an in-flight asynchronous reload dispatched off the main thread.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcReloadTicket {
    pub generation: u64,
    pub group: VlcMediaLibraryParentGroupType,
}

/// Registered supplementary view metadata in the collection view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcRegisteredSupplementaryNib {
    pub nib_name: String,
    pub kind: String,
    pub identifier: String,
}

/// Lightweight pure-Rust representation of an `NSCollectionView` target.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcCollectionView {
    pub collection_view_layout: Option<VlcLibraryCollectionViewFlowLayout>,
    pub data_source_attached: bool,
    pub registered_item_identifiers: HashSet<String>,
    pub registered_supplementary_nibs: Vec<VlcRegisteredSupplementaryNib>,
    pub reload_count: u64,
    pub reloaded_index_paths: Vec<VlcIndexPath>,
    pub deleted_index_paths: Vec<VlcIndexPath>,
    pub existing_items: HashMap<VlcIndexPath, VlcLibraryCollectionViewItem>,
}

impl VlcCollectionView {
    pub fn new(layout: Option<VlcLibraryCollectionViewFlowLayout>) -> Self {
        Self {
            collection_view_layout: layout,
            ..Self::default()
        }
    }

    pub fn register_item_identifier(&mut self, identifier: impl Into<String>) {
        self.registered_item_identifiers.insert(identifier.into());
    }

    pub fn register_supplementary_nib(
        &mut self,
        nib_name: impl Into<String>,
        kind: impl Into<String>,
        identifier: impl Into<String>,
    ) {
        self.registered_supplementary_nibs
            .push(VlcRegisteredSupplementaryNib {
                nib_name: nib_name.into(),
                kind: kind.into(),
                identifier: identifier.into(),
            });
    }

    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    pub fn reload_items_at_index_paths(&mut self, paths: &[VlcIndexPath]) {
        self.reloaded_index_paths.extend_from_slice(paths);
    }

    pub fn delete_items_at_index_paths(&mut self, paths: &[VlcIndexPath]) {
        self.deleted_index_paths.extend_from_slice(paths);
    }

    pub fn item_at_index_path(&self, path: VlcIndexPath) -> Option<&VlcLibraryCollectionViewItem> {
        self.existing_items.get(&path)
    }
}

/// Notifications understood by the data source observer methods.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcLibraryNotification {
    VideoMediaListReset,
    AllCachesDropped,
    VideoMediaItemUpdated(VlcMediaLibraryMediaItem),
    VideoMediaItemDeleted(VlcMediaLibraryMediaItem),
    RecentsMediaListReset,
    RecentsMediaItemUpdated(VlcMediaLibraryMediaItem),
    RecentsMediaItemDeleted(VlcMediaLibraryMediaItem),
    RecentlyAddedVideoMediaListReset,
    RecentlyAddedAudioMediaListReset,
    Unknown(String),
}

impl VlcLibraryNotification {
    /// Returns the upstream `NSNotificationName` string for this notification.
    pub fn name(&self) -> &str {
        match self {
            Self::VideoMediaListReset => VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET,
            Self::AllCachesDropped => VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED,
            Self::VideoMediaItemUpdated(_) => VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED,
            Self::VideoMediaItemDeleted(_) => VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED,
            Self::RecentsMediaListReset => VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET,
            Self::RecentsMediaItemUpdated(_) => VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_UPDATED,
            Self::RecentsMediaItemDeleted(_) => VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED,
            Self::RecentlyAddedVideoMediaListReset => {
                VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_LIST_RESET
            }
            Self::RecentlyAddedAudioMediaListReset => {
                VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET
            }
            Self::Unknown(name) => name.as_str(),
        }
    }
}

/// Pure-Rust port of `VLCLibraryHomeViewMediaContainerViewDataSource`.
#[derive(Debug, Clone)]
pub struct VlcLibraryHomeViewMediaContainerViewDataSource {
    pub collection_view: Option<VlcCollectionView>,
    pub collection_view_item_identifier: String,
    group_descriptor: Option<VlcLibraryMediaCollectionViewGroupDescriptor>,
    pub parent_cell_id: Option<u64>,
    collection_view_flow_layout: Option<VlcLibraryCollectionViewFlowLayout>,
    library_model: Option<VlcLibraryModel>,
    reload_generation: u64,
    pending_media_changes: Option<HashMap<i64, VlcPendingMediaChange>>,
    collection_array: Vec<VlcMediaLibraryMediaItem>,
    connected: bool,
    displayed_collection_changed_count: u64,
}

impl Default for VlcLibraryHomeViewMediaContainerViewDataSource {
    fn default() -> Self {
        Self::new(None)
    }
}

impl VlcLibraryHomeViewMediaContainerViewDataSource {
    /// Mirrors `-[VLCLibraryHomeViewMediaContainerViewDataSource init]`.
    pub fn new(library_model: Option<VlcLibraryModel>) -> Self {
        let mut this = Self {
            collection_view: None,
            collection_view_item_identifier: VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER
                .to_string(),
            group_descriptor: None,
            parent_cell_id: None,
            collection_view_flow_layout: None,
            library_model,
            reload_generation: 0,
            pending_media_changes: None,
            collection_array: Vec::new(),
            connected: false,
            displayed_collection_changed_count: 0,
        };
        this.connect();
        this
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    pub fn reload_generation(&self) -> u64 {
        self.reload_generation
    }

    pub fn collection_array(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.collection_array
    }

    pub fn group_descriptor(&self) -> Option<VlcLibraryMediaCollectionViewGroupDescriptor> {
        self.group_descriptor
    }

    pub fn library_model(&self) -> Option<&VlcLibraryModel> {
        self.library_model.as_ref()
    }

    pub fn set_library_model(&mut self, library_model: Option<VlcLibraryModel>) {
        self.library_model = library_model;
    }

    pub fn displayed_collection_changed_count(&self) -> u64 {
        self.displayed_collection_changed_count
    }

    /// Mirrors `-[VLCLibraryHomeViewMediaContainerViewDataSource indexOfMediaItemInCollection:]`.
    pub fn index_of_media_item_in_collection(&self, library_id: i64) -> Option<usize> {
        self.collection_array
            .iter()
            .position(|item| item.library_id == library_id)
    }

    /// Mirrors `-[VLCLibraryHomeViewMediaContainerViewDataSource connect]`.
    pub fn connect(&mut self) {
        self.connected = true;
        let _ = self.reload_data();
    }

    /// Mirrors `-[VLCLibraryHomeViewMediaContainerViewDataSource disconnect]`.
    pub fn disconnect(&mut self) {
        self.reload_generation = self.reload_generation.saturating_add(1);
        self.pending_media_changes = None;
        self.connected = false;
    }

    /// Mirrors `-[VLCLibraryHomeViewMediaContainerViewDataSource setGroupDescriptor:]`.
    ///
    /// Ignores `None` without modifying the current group descriptor.
    pub fn set_group_descriptor(
        &mut self,
        group_descriptor: Option<VlcLibraryMediaCollectionViewGroupDescriptor>,
    ) {
        let Some(descriptor) = group_descriptor else {
            return;
        };
        self.group_descriptor = Some(descriptor);
        let _ = self.reload_data();
    }

    /// Mirrors `-[VLCLibraryHomeViewMediaContainerViewDataSource setup]`.
    pub fn setup(&mut self) -> VlcResult<()> {
        let collection_view = self
            .collection_view
            .as_mut()
            .ok_or_else(|| VlcError::NoObj)?;
        self.collection_view_flow_layout = collection_view.collection_view_layout;
        collection_view.data_source_attached = true;
        collection_view.register_item_identifier(VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER);
        collection_view.register_supplementary_nib(
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_NIB,
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER,
        );
        Ok(())
    }

    /// Begins the main-thread phase of `reloadData`, returning a [`VlcReloadTicket`]
    /// if both `collection_view` and `group_descriptor` are set.
    pub fn begin_reload(&mut self) -> Option<VlcReloadTicket> {
        self.collection_view.as_ref()?;
        let descriptor = self.group_descriptor?;

        self.reload_generation = self.reload_generation.saturating_add(1);
        self.pending_media_changes = Some(HashMap::new());
        Some(VlcReloadTicket {
            generation: self.reload_generation,
            group: descriptor.group,
        })
    }

    /// Completes the main-thread reconciliation phase of `reloadData` for `ticket`.
    ///
    /// Returns `true` if `ticket` matched the active `reload_generation` and updated
    /// `collection_array`, or `false` if the reload was superseded or cancelled.
    pub fn apply_reload_snapshot(
        &mut self,
        ticket: VlcReloadTicket,
        snapshot: Option<Vec<VlcMediaLibraryMediaItem>>,
    ) -> bool {
        let Some(new_collection_array) = snapshot else {
            return false;
        };
        if ticket.generation != self.reload_generation {
            return false;
        }

        let pending = self.pending_media_changes.take().unwrap_or_default();
        let mut updated_items = Vec::with_capacity(new_collection_array.len());
        for item in new_collection_array {
            match pending.get(&item.library_id) {
                Some(VlcPendingMediaChange::Deleted) => continue,
                Some(VlcPendingMediaChange::Updated(replacement)) => {
                    updated_items.push(replacement.clone());
                }
                None => updated_items.push(item),
            }
        }

        self.collection_array = updated_items;
        if let Some(cv) = self.collection_view.as_mut() {
            cv.reload_data();
        }
        self.notify_displayed_collection_changed();
        true
    }

    /// Synchronous convenience equivalent of `-[VLCLibraryHomeViewMediaContainerViewDataSource reloadData]`.
    pub fn reload_data(&mut self) -> bool {
        let Some(ticket) = self.begin_reload() else {
            return false;
        };
        let snapshot = self
            .library_model
            .as_ref()
            .and_then(|model| model.media_list_for_group(ticket.group));
        self.apply_reload_snapshot(ticket, snapshot)
    }

    /// Mirrors `-[VLCLibraryHomeViewMediaContainerViewDataSource notifyDisplayedCollectionChanged]`.
    pub fn notify_displayed_collection_changed(&mut self) {
        self.displayed_collection_changed_count =
            self.displayed_collection_changed_count.saturating_add(1);
    }

    /// Mirrors `-[VLCLibraryHomeViewMediaContainerViewDataSource reloadDataForMediaItem:]`.
    pub fn reload_data_for_media_item(&mut self, media_item: VlcMediaLibraryMediaItem) {
        if let Some(pending) = self.pending_media_changes.as_mut() {
            pending.insert(
                media_item.library_id,
                VlcPendingMediaChange::Updated(media_item.clone()),
            );
        }

        let Some(media_item_index) = self.index_of_media_item_in_collection(media_item.library_id)
        else {
            return;
        };

        self.collection_array[media_item_index] = media_item;
        let index_path = VlcIndexPath::for_item(media_item_index, 0);
        if let Some(cv) = self.collection_view.as_mut() {
            cv.reload_items_at_index_paths(&[index_path]);
        }
        self.notify_displayed_collection_changed();
    }

    /// Mirrors `-[VLCLibraryHomeViewMediaContainerViewDataSource deleteDataForMediaItem:]`.
    pub fn delete_data_for_media_item(&mut self, media_item: &VlcMediaLibraryMediaItem) {
        if let Some(pending) = self.pending_media_changes.as_mut() {
            pending.insert(media_item.library_id, VlcPendingMediaChange::Deleted);
        }

        let Some(media_item_index) = self.index_of_media_item_in_collection(media_item.library_id)
        else {
            return;
        };

        self.collection_array.remove(media_item_index);
        let index_path = VlcIndexPath::for_item(media_item_index, 0);
        if let Some(cv) = self.collection_view.as_mut() {
            cv.delete_items_at_index_paths(&[index_path]);
        }
        self.notify_displayed_collection_changed();
    }

    /// Dispatches a library notification to the matching observer handler when connected.
    pub fn handle_notification(&mut self, notification: VlcLibraryNotification) {
        if !self.connected {
            return;
        }
        let Some(group) = self.group_descriptor.map(|d| d.group) else {
            return;
        };

        match notification {
            VlcLibraryNotification::VideoMediaListReset => {
                if group == VlcMediaLibraryParentGroupType::VideoLibrary {
                    let _ = self.reload_data();
                }
            }
            VlcLibraryNotification::AllCachesDropped => {
                if matches!(
                    group,
                    VlcMediaLibraryParentGroupType::VideoLibrary
                        | VlcMediaLibraryParentGroupType::RecentlyAddedVideos
                        | VlcMediaLibraryParentGroupType::RecentlyAddedAudios
                ) {
                    let _ = self.reload_data();
                }
            }
            VlcLibraryNotification::VideoMediaItemUpdated(item) => {
                if group == VlcMediaLibraryParentGroupType::VideoLibrary {
                    self.reload_data_for_media_item(item);
                }
            }
            VlcLibraryNotification::VideoMediaItemDeleted(item) => {
                if group == VlcMediaLibraryParentGroupType::VideoLibrary {
                    self.delete_data_for_media_item(&item);
                }
            }
            VlcLibraryNotification::RecentsMediaListReset => {
                if group == VlcMediaLibraryParentGroupType::RecentVideos {
                    let _ = self.reload_data();
                }
            }
            VlcLibraryNotification::RecentsMediaItemUpdated(item) => {
                if group == VlcMediaLibraryParentGroupType::RecentVideos {
                    self.reload_data_for_media_item(item);
                }
            }
            VlcLibraryNotification::RecentsMediaItemDeleted(item) => {
                if group == VlcMediaLibraryParentGroupType::RecentVideos {
                    self.delete_data_for_media_item(&item);
                }
            }
            VlcLibraryNotification::RecentlyAddedVideoMediaListReset => {
                if group == VlcMediaLibraryParentGroupType::RecentlyAddedVideos {
                    let _ = self.reload_data();
                }
            }
            VlcLibraryNotification::RecentlyAddedAudioMediaListReset => {
                if group == VlcMediaLibraryParentGroupType::RecentlyAddedAudios {
                    let _ = self.reload_data();
                }
            }
            VlcLibraryNotification::Unknown(_) => {}
        }
    }

    /// Mirrors `numberOfSectionsInCollectionView:`.
    pub fn number_of_sections_in_collection_view(&self) -> usize {
        1
    }

    /// Mirrors `collectionView:numberOfItemsInSection:`.
    pub fn number_of_items_in_section(&self, _section: usize) -> usize {
        if self.library_model.is_none() {
            return 0;
        }
        self.collection_array.len()
    }

    /// Mirrors `collectionView:itemForRepresentedObjectAtIndexPath:`.
    pub fn item_for_represented_object_at_index_path(
        &self,
        index_path: VlcIndexPath,
    ) -> VlcResult<VlcLibraryCollectionViewItem> {
        let item = self
            .library_item_at_index_path(Some(index_path))
            .cloned()
            .ok_or_else(|| {
                VlcError::InvalidArg(format!(
                    "index path ({}, {}) out of bounds",
                    index_path.section, index_path.item
                ))
            })?;
        let parent_type = self
            .group_descriptor
            .map(|d| d.group)
            .unwrap_or(VlcMediaLibraryParentGroupType::Unknown);
        let represented_item = VlcLibraryRepresentedItem::new(Some(item), parent_type);
        Ok(VlcLibraryCollectionViewItem {
            identifier: self.collection_view_item_identifier.clone(),
            index_path,
            represented_item,
        })
    }

    /// Mirrors `collectionView:viewForSupplementaryElementOfKind:atIndexPath:`.
    pub fn view_for_supplementary_element_of_kind(
        &self,
        kind: &str,
        index_path: VlcIndexPath,
    ) -> VlcResult<Option<VlcLibraryCollectionViewMediaItemSupplementaryDetailView>> {
        if kind != VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND {
            return Ok(None);
        }

        let item = self
            .library_item_at_index_path(Some(index_path))
            .cloned()
            .ok_or_else(|| {
                VlcError::InvalidArg(format!(
                    "index path ({}, {}) out of bounds",
                    index_path.section, index_path.item
                ))
            })?;
        let parent_type = self
            .group_descriptor
            .map(|d| d.group)
            .unwrap_or(VlcMediaLibraryParentGroupType::Unknown);
        let represented_item = VlcLibraryRepresentedItem::new(Some(item), parent_type);

        let selected_item = self
            .collection_view
            .as_ref()
            .and_then(|cv| cv.item_at_index_path(index_path))
            .cloned();
        let layout_scroll_direction = self
            .collection_view
            .as_ref()
            .and_then(|cv| cv.collection_view_layout)
            .map(|layout| layout.scroll_direction);

        Ok(Some(
            VlcLibraryCollectionViewMediaItemSupplementaryDetailView {
                kind: kind.to_string(),
                identifier:
                    VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER
                        .to_string(),
                index_path,
                represented_item,
                selected_item,
                layout_scroll_direction,
            },
        ))
    }

    /// Mirrors `libraryItemAtIndexPath:forCollectionView:`.
    pub fn library_item_at_index_path(
        &self,
        index_path: Option<VlcIndexPath>,
    ) -> Option<&VlcMediaLibraryMediaItem> {
        let index_path = index_path?;
        if index_path.section != 0 || index_path.item >= self.collection_array.len() {
            return None;
        }
        self.collection_array.get(index_path.item)
    }

    /// Mirrors `indexPathForLibraryItem:`.
    pub fn index_path_for_library_item(
        &self,
        library_item: Option<&VlcMediaLibraryMediaItem>,
    ) -> Option<VlcIndexPath> {
        let library_item = library_item?;
        let idx = self.index_of_media_item_in_collection(library_item.library_id)?;
        Some(VlcIndexPath::for_item(idx, 0))
    }

    /// Mirrors `representedItemsAtIndexPaths:forCollectionView:`.
    pub fn represented_items_at_index_paths(
        &self,
        index_paths: &[VlcIndexPath],
    ) -> Vec<VlcLibraryRepresentedItem> {
        let parent_type = self
            .group_descriptor
            .map(|d| d.group)
            .unwrap_or(VlcMediaLibraryParentGroupType::Unknown);
        index_paths
            .iter()
            .map(|&index_path| {
                let library_item = self.library_item_at_index_path(Some(index_path)).cloned();
                VlcLibraryRepresentedItem::new(library_item, parent_type)
            })
            .collect()
    }

    /// Mirrors `supplementaryDetailViewKind`.
    pub fn supplementary_detail_view_kind(&self) -> &'static str {
        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_model() -> VlcLibraryModel {
        VlcLibraryModel {
            list_of_video_media: vec![
                VlcMediaLibraryMediaItem::new(10, "Video A").with_duration(vlc_tick_from_sec(120)),
                VlcMediaLibraryMediaItem::new(20, "Video B").with_duration(vlc_tick_from_sec(240)),
                VlcMediaLibraryMediaItem::new(30, "Video C").with_duration(vlc_tick_from_sec(360)),
            ],
            list_of_recent_media: vec![VlcMediaLibraryMediaItem::new(40, "Recent 1")],
            list_of_recently_added_video_media: vec![VlcMediaLibraryMediaItem::new(50, "Added V")],
            list_of_recently_added_audio_media: vec![VlcMediaLibraryMediaItem::new(60, "Added A")],
        }
    }

    #[test]
    fn setup_and_reload_populate_collection_and_views() {
        let mut ds = VlcLibraryHomeViewMediaContainerViewDataSource::new(Some(sample_model()));
        ds.collection_view = Some(VlcCollectionView::new(Some(
            VlcLibraryCollectionViewFlowLayout {
                scroll_direction: VlcCollectionViewScrollDirection::Horizontal,
            },
        )));
        ds.setup().expect("setup should succeed with collection view");
        ds.set_group_descriptor(Some(VlcLibraryMediaCollectionViewGroupDescriptor::new(
            VlcMediaLibraryParentGroupType::VideoLibrary,
        )));

        assert_eq!(ds.number_of_sections_in_collection_view(), 1);
        assert_eq!(ds.number_of_items_in_section(0), 3);
        assert_eq!(ds.displayed_collection_changed_count(), 1);
        assert_eq!(
            ds.supplementary_detail_view_kind(),
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );

        let path = VlcIndexPath::for_item(1, 0);
        let item_view = ds
            .item_for_represented_object_at_index_path(path)
            .expect("item at index 1 should exist");
        assert_eq!(item_view.represented_item.item.as_ref().unwrap().library_id, 20);
        assert_eq!(
            item_view.represented_item.parent_type,
            VlcMediaLibraryParentGroupType::VideoLibrary
        );

        let supp = ds
            .view_for_supplementary_element_of_kind(
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
                path,
            )
            .expect("supplementary query should succeed")
            .expect("detail kind should return supplementary view");
        assert_eq!(
            supp.layout_scroll_direction,
            Some(VlcCollectionViewScrollDirection::Horizontal)
        );
        assert!(ds
            .view_for_supplementary_element_of_kind("OtherKind", path)
            .unwrap()
            .is_none());
    }

    #[test]
    fn pending_changes_reconciled_after_inflight_reload_and_stale_generation_ignored() {
        let mut ds = VlcLibraryHomeViewMediaContainerViewDataSource::new(Some(sample_model()));
        ds.collection_view = Some(VlcCollectionView::default());
        ds.set_group_descriptor(Some(VlcLibraryMediaCollectionViewGroupDescriptor::new(
            VlcMediaLibraryParentGroupType::VideoLibrary,
        )));

        // Start reload #2 in flight, then mutate items 10 and 20 before snapshot lands.
        let ticket_old = ds.begin_reload().expect("reload ticket");
        ds.reload_data_for_media_item(VlcMediaLibraryMediaItem::new(10, "Video A Updated"));
        ds.delete_data_for_media_item(&VlcMediaLibraryMediaItem::new(20, "Video B"));

        let snapshot = ds
            .library_model()
            .unwrap()
            .media_list_for_group(ticket_old.group);
        assert!(ds.apply_reload_snapshot(ticket_old, snapshot));

        let ids: Vec<i64> = ds.collection_array().iter().map(|i| i.library_id).collect();
        assert_eq!(ids, vec![10, 30]);
        assert_eq!(ds.collection_array()[0].title, "Video A Updated");

        // Stale generation ticket must be discarded when disconnect() bumps generation.
        let stale_ticket = ds.begin_reload().expect("reload ticket");
        ds.disconnect();
        assert!(!ds.apply_reload_snapshot(
            stale_ticket,
            Some(vec![VlcMediaLibraryMediaItem::new(99, "Stale")])
        ));
        assert_eq!(ds.collection_array().len(), 2);
    }

    #[test]
    fn notifications_filter_by_group_and_index_path_bounds_checked() {
        let mut ds = VlcLibraryHomeViewMediaContainerViewDataSource::new(Some(sample_model()));
        ds.collection_view = Some(VlcCollectionView::default());
        ds.set_group_descriptor(Some(VlcLibraryMediaCollectionViewGroupDescriptor::new(
            VlcMediaLibraryParentGroupType::RecentVideos,
        )));
        assert_eq!(ds.collection_array().len(), 1);

        // VideoLibrary notification should be ignored when descriptor is RecentVideos.
        ds.handle_notification(VlcLibraryNotification::VideoMediaItemDeleted(
            VlcMediaLibraryMediaItem::new(40, "Recent 1"),
        ));
        assert_eq!(ds.collection_array().len(), 1);

        // Recents update & delete notifications apply to RecentVideos.
        ds.handle_notification(VlcLibraryNotification::RecentsMediaItemUpdated(
            VlcMediaLibraryMediaItem::new(40, "Recent 1 Renamed"),
        ));
        assert_eq!(ds.collection_array()[0].title, "Recent 1 Renamed");

        assert!(ds
            .library_item_at_index_path(Some(VlcIndexPath::for_item(0, 1)))
            .is_none());
        assert!(ds
            .library_item_at_index_path(Some(VlcIndexPath::for_item(5, 0)))
            .is_none());
        assert_eq!(
            ds.index_path_for_library_item(Some(&VlcMediaLibraryMediaItem::new(40, ""))),
            Some(VlcIndexPath::for_item(0, 0))
        );
    }
}
