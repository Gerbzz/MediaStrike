//! Pure-Rust port of `modules/gui/macosx/tests/VLCLibraryHomeVideoDataSourceTest.m` from `videolan/vlc`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.
//!
//! You should have received a copy of the GNU General Public License
//! along with this program; if not, write to the Free Software
//! Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Notification name emitted whenever the displayed collection changes.
pub const VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION:
    &str = "VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification";

/// Notification names matching `VLCLibraryModel` notifications used by home video data sources.
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET: &str = "VLCLibraryModelVideoMediaListReset";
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
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";

/// Collection view item and supplementary detail view identifiers.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCollectionViewItemIdentifier";
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";

/// Default maximum wait duration for test synchronization gates (5 seconds in upstream).
pub const VLC_HOME_VIDEO_TEST_TIMEOUT: Duration = Duration::from_secs(5);

static NEXT_MEDIA_INSTANCE_ID: AtomicU64 = AtomicU64::new(1);

/// Parent group classifications matching `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    Album,
    Artist,
    Show,
    Genre,
    Group,
    Folder,
    Playlist,
    AudioLibrary,
    RecentAudios,
    RecentVideos,
    VideoLibrary,
    RecentlyAddedVideos,
    RecentlyAddedAudios,
    FavoriteAudios,
    MostPlayedAudios,
    AllFavorites,
}

/// Collection view index path `(section, item)` mirroring `NSIndexPath`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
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

/// Scroll direction matching `NSCollectionViewScrollDirection`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcCollectionViewScrollDirection {
    #[default]
    Vertical,
    Horizontal,
}

/// Mock media item (`VLCHomeVideoSourceTestMediaItem`) with controlled `library_id`.
///
/// Each constructed instance carries a unique `instance_id` so tests can verify
/// object identity replacement when an updated item with the same `library_id`
/// supersedes an older snapshot instance.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcHomeVideoSourceTestMediaItem {
    pub library_id: i64,
    pub instance_id: u64,
}

impl VlcHomeVideoSourceTestMediaItem {
    /// Allocates a controlled test media item with the given `library_id`.
    pub fn new(library_id: i64) -> Self {
        Self {
            library_id,
            instance_id: NEXT_MEDIA_INSTANCE_ID.fetch_add(1, Ordering::Relaxed),
        }
    }
}

/// Convenience constructor mirroring `VLCHomeVideoSourceMediaItem(int64_t libraryID)`.
pub fn vlc_home_video_source_media_item(library_id: i64) -> VlcHomeVideoSourceTestMediaItem {
    VlcHomeVideoSourceTestMediaItem::new(library_id)
}

/// Represented item pairing a media item with its parent group (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: Option<VlcHomeVideoSourceTestMediaItem>,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    /// Creates a new represented item wrapper.
    pub fn new(
        item: Option<VlcHomeVideoSourceTestMediaItem>,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self { item, parent_type }
    }
}

/// Mock collection view card item (`VLCHomeVideoSourceTestCard`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcHomeVideoSourceTestCard {
    pub represented_item: Option<VlcLibraryRepresentedItem>,
}

/// Mock supplementary detail view (`VLCHomeVideoSourceTestDetail`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcHomeVideoSourceTestDetail {
    pub represented_item: Option<VlcLibraryRepresentedItem>,
    pub selected_item: Option<VlcHomeVideoSourceTestCard>,
    pub layout_scroll_direction: VlcCollectionViewScrollDirection,
}

/// Mock collection view (`VLCHomeVideoSourceTestCollection`) recording incremental updates.
#[derive(Debug, Clone, Default)]
pub struct VlcHomeVideoSourceTestCollection {
    pub reloaded_index_paths: BTreeSet<VlcIndexPath>,
    pub deleted_index_paths: BTreeSet<VlcIndexPath>,
    pub reload_data_count: usize,
    pub scroll_direction: VlcCollectionViewScrollDirection,
}

impl VlcHomeVideoSourceTestCollection {
    /// Creates an empty mock collection view.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `-[VLCHomeVideoSourceTestCollection reloadData]`.
    pub fn reload_data(&mut self) {
        self.reload_data_count += 1;
    }

    /// Mirrors `-[VLCHomeVideoSourceTestCollection reloadItemsAtIndexPaths:]`.
    pub fn reload_items_at_index_paths(&mut self, index_paths: BTreeSet<VlcIndexPath>) {
        self.reloaded_index_paths = index_paths;
    }

    /// Mirrors `-[VLCHomeVideoSourceTestCollection deleteItemsAtIndexPaths:]`.
    pub fn delete_items_at_index_paths(&mut self, index_paths: BTreeSet<VlcIndexPath>) {
        self.deleted_index_paths = index_paths;
    }

    /// Mirrors `-[VLCHomeVideoSourceTestCollection makeItemWithIdentifier:forIndexPath:]`.
    pub fn make_item_with_identifier(
        &self,
        _identifier: &str,
        _index_path: VlcIndexPath,
    ) -> VlcHomeVideoSourceTestCard {
        VlcHomeVideoSourceTestCard::default()
    }

    /// Mirrors `-[VLCHomeVideoSourceTestCollection makeSupplementaryViewOfKind:withIdentifier:forIndexPath:]`.
    pub fn make_supplementary_view_of_kind(
        &self,
        _kind: &str,
        _identifier: &str,
        _index_path: VlcIndexPath,
    ) -> VlcHomeVideoSourceTestDetail {
        VlcHomeVideoSourceTestDetail::default()
    }

    /// Mirrors `-[VLCHomeVideoSourceTestCollection itemAtIndexPath:]` returning `nil`.
    pub fn item_at_index_path(&self, _index_path: VlcIndexPath) -> Option<VlcHomeVideoSourceTestCard> {
        None
    }
}

/// Group descriptor (`VLCLibraryMediaCollectionViewGroupDescriptor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcLibraryMediaCollectionViewGroupDescriptor {
    pub group: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryMediaCollectionViewGroupDescriptor {
    /// Initializes a group descriptor for `group`.
    pub const fn new(group: VlcMediaLibraryParentGroupType) -> Self {
        Self { group }
    }
}

/// Bounded binary synchronization gate replacing `dispatch_semaphore_t` in tests.
#[derive(Debug, Default)]
pub struct VlcTestSignalGate {
    signaled: Mutex<bool>,
    cv: Condvar,
}

impl VlcTestSignalGate {
    /// Creates a new unsignaled gate.
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            signaled: Mutex::new(false),
            cv: Condvar::new(),
        })
    }

    /// Signals the gate and wakes all waiting threads.
    pub fn signal(&self) {
        if let Ok(mut guard) = self.signaled.lock() {
            *guard = true;
            self.cv.notify_all();
        }
    }

    /// Waits up to `timeout` for the gate to be signaled.
    pub fn wait_timeout(&self, timeout: Duration) -> VlcResult<()> {
        let guard = self
            .signaled
            .lock()
            .map_err(|_| VlcError::Generic("gate mutex poisoned".to_owned()))?;
        let (guard, result) = self
            .cv
            .wait_timeout_while(guard, timeout, |signaled| !*signaled)
            .map_err(|_| VlcError::Generic("gate condvar wait failed".to_owned()))?;
        if *guard {
            Ok(())
        } else if result.timed_out() {
            Err(VlcError::Timeout)
        } else {
            Err(VlcError::Generic("gate wait interrupted".to_owned()))
        }
    }
}

struct TestModelState {
    recent_items: Vec<VlcHomeVideoSourceTestMediaItem>,
    video_items: Vec<VlcHomeVideoSourceTestMediaItem>,
    recently_added_video_items: Vec<VlcHomeVideoSourceTestMediaItem>,
    recently_added_audio_items: Vec<VlcHomeVideoSourceTestMediaItem>,
    read_gate: Option<Arc<VlcTestSignalGate>>,
    read_captured: Option<Box<dyn FnOnce() + Send>>,
}

/// Thread-safe mock library model (`VLCHomeVideoSourceTestModel`).
pub struct VlcHomeVideoSourceTestModel {
    inner: Mutex<TestModelState>,
}

impl Default for VlcHomeVideoSourceTestModel {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcHomeVideoSourceTestModel {
    /// Creates an empty mock model.
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(TestModelState {
                recent_items: Vec::new(),
                video_items: Vec::new(),
                recently_added_video_items: Vec::new(),
                recently_added_audio_items: Vec::new(),
                read_gate: None,
                read_captured: None,
            }),
        }
    }

    /// Sets `recent_items`.
    pub fn set_recent_items(&self, items: Vec<VlcHomeVideoSourceTestMediaItem>) {
        if let Ok(mut state) = self.inner.lock() {
            state.recent_items = items;
        }
    }

    /// Returns a copy of `recent_items`.
    pub fn recent_items(&self) -> Vec<VlcHomeVideoSourceTestMediaItem> {
        self.inner
            .lock()
            .map(|s| s.recent_items.clone())
            .unwrap_or_default()
    }

    /// Sets `video_items`.
    pub fn set_video_items(&self, items: Vec<VlcHomeVideoSourceTestMediaItem>) {
        if let Ok(mut state) = self.inner.lock() {
            state.video_items = items;
        }
    }

    /// Returns a copy of `video_items`.
    pub fn video_items(&self) -> Vec<VlcHomeVideoSourceTestMediaItem> {
        self.inner
            .lock()
            .map(|s| s.video_items.clone())
            .unwrap_or_default()
    }

    /// Arms a one-shot read gate and capture callback for `list_of_recent_media`.
    pub fn arm_read_gate<F>(&self, gate: Arc<VlcTestSignalGate>, on_captured: F)
    where
        F: FnOnce() + Send + 'static,
    {
        if let Ok(mut state) = self.inner.lock() {
            state.read_gate = Some(gate);
            state.read_captured = Some(Box::new(on_captured));
        }
    }

    /// Mirrors `-[VLCHomeVideoSourceTestModel listOfRecentMedia]`.
    ///
    /// Copies the snapshot under lock, invokes `read_captured` if armed, and
    /// waits on `read_gate` with a bounded timeout before returning.
    pub fn list_of_recent_media(&self) -> Vec<VlcHomeVideoSourceTestMediaItem> {
        let (items, gate, captured) = match self.inner.lock() {
            Ok(mut state) => {
                let items = state.recent_items.clone();
                let gate = state.read_gate.take();
                let captured = state.read_captured.take();
                (items, gate, captured)
            }
            Err(_) => return Vec::new(),
        };

        if let Some(cb) = captured {
            cb();
        }
        if let Some(gate) = gate {
            let _ = gate.wait_timeout(VLC_HOME_VIDEO_TEST_TIMEOUT);
        }
        items
    }

    /// Mirrors `-[VLCHomeVideoSourceTestModel listOfVideoMedia]`.
    pub fn list_of_video_media(&self) -> Vec<VlcHomeVideoSourceTestMediaItem> {
        self.video_items()
    }

    /// Returns recently added video media items.
    pub fn list_of_recently_added_video_media(&self) -> Vec<VlcHomeVideoSourceTestMediaItem> {
        self.inner
            .lock()
            .map(|s| s.recently_added_video_items.clone())
            .unwrap_or_default()
    }

    /// Returns recently added audio media items.
    pub fn list_of_recently_added_audio_media(&self) -> Vec<VlcHomeVideoSourceTestMediaItem> {
        self.inner
            .lock()
            .map(|s| s.recently_added_audio_items.clone())
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone)]
enum PendingMediaChange {
    Updated(VlcHomeVideoSourceTestMediaItem),
    Deleted,
}

/// Captured result of an asynchronous snapshot reload.
#[derive(Debug)]
pub struct PendingReloadSnapshot {
    pub generation: u64,
    pub items: Vec<VlcHomeVideoSourceTestMediaItem>,
}

/// Home view media container data source (`VLCLibraryHomeViewMediaContainerViewDataSource`)
/// modeled faithfully for deterministic verification of display indices, notifications,
/// and generation-guarded asynchronous reloads.
pub struct VlcLibraryHomeViewMediaContainerViewDataSource {
    library_model: Arc<VlcHomeVideoSourceTestModel>,
    pub collection_view_item_identifier: String,
    group_descriptor: Option<VlcLibraryMediaCollectionViewGroupDescriptor>,
    collection_array: Vec<VlcHomeVideoSourceTestMediaItem>,
    reload_generation: u64,
    pending_media_changes: Option<HashMap<i64, PendingMediaChange>>,
    connected: bool,
    displayed_collection_change_count: u64,
}

impl VlcLibraryHomeViewMediaContainerViewDataSource {
    /// Creates and connects a new data source backed by `library_model`.
    pub fn new(library_model: Arc<VlcHomeVideoSourceTestModel>) -> Self {
        Self {
            library_model,
            collection_view_item_identifier: VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER.to_owned(),
            group_descriptor: None,
            collection_array: Vec::new(),
            reload_generation: 0,
            pending_media_changes: None,
            connected: true,
            displayed_collection_change_count: 0,
        }
    }

    /// Disconnects notification observers and invalidates any in-flight reloads.
    pub fn disconnect(&mut self) {
        self.reload_generation = self.reload_generation.wrapping_add(1);
        self.pending_media_changes = None;
        self.connected = false;
    }

    /// Returns whether the data source is still connected.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Returns the total count of displayed collection change notifications emitted.
    pub fn displayed_collection_change_count(&self) -> u64 {
        self.displayed_collection_change_count
    }

    /// Sets the active `group_descriptor` and reloads immediately.
    pub fn set_group_descriptor(
        &mut self,
        group_descriptor: VlcLibraryMediaCollectionViewGroupDescriptor,
        collection_view: &mut VlcHomeVideoSourceTestCollection,
    ) {
        self.group_descriptor = Some(group_descriptor);
        self.reload_data(collection_view);
    }

    /// Returns the active group descriptor, if configured.
    pub fn group_descriptor(&self) -> Option<VlcLibraryMediaCollectionViewGroupDescriptor> {
        self.group_descriptor
    }

    /// Spawns a background snapshot read matching `-[VLCLibraryHomeViewMediaContainerViewDataSource reloadData]`.
    pub fn start_reload_async(&mut self) -> VlcResult<JoinHandle<PendingReloadSnapshot>> {
        if !self.connected {
            return Err(VlcError::NoObj);
        }
        let descriptor = self
            .group_descriptor
            .ok_or_else(|| VlcError::InvalidArg("missing group descriptor".to_owned()))?;
        self.reload_generation = self.reload_generation.wrapping_add(1);
        let generation = self.reload_generation;
        self.pending_media_changes = Some(HashMap::new());

        let model = Arc::clone(&self.library_model);
        let group = descriptor.group;
        let handle = thread::spawn(move || {
            let items = Self::fetch_items_for_group(&model, group);
            PendingReloadSnapshot { generation, items }
        });
        Ok(handle)
    }

    /// Completes a previously started reload on the main thread, dropping stale generations
    /// and replaying concurrent updates/deletions captured while the read was in flight.
    pub fn finish_reload_snapshot(
        &mut self,
        snapshot: PendingReloadSnapshot,
        collection_view: &mut VlcHomeVideoSourceTestCollection,
    ) -> bool {
        if !self.connected || snapshot.generation != self.reload_generation {
            return false;
        }

        let pending = self.pending_media_changes.take().unwrap_or_default();
        let mut updated_items = Vec::with_capacity(snapshot.items.len());
        for item in snapshot.items {
            match pending.get(&item.library_id) {
                Some(PendingMediaChange::Deleted) => continue,
                Some(PendingMediaChange::Updated(replacement)) => {
                    updated_items.push(replacement.clone());
                }
                None => updated_items.push(item),
            }
        }

        self.collection_array = updated_items;
        collection_view.reload_data();
        self.notify_displayed_collection_changed();
        true
    }

    /// Performs a full reload (start + await snapshot + apply) synchronously.
    pub fn reload_data(&mut self, collection_view: &mut VlcHomeVideoSourceTestCollection) {
        if let Ok(handle) = self.start_reload_async() {
            if let Ok(snapshot) = handle.join() {
                self.finish_reload_snapshot(snapshot, collection_view);
            }
        }
    }

    fn fetch_items_for_group(
        model: &VlcHomeVideoSourceTestModel,
        group: VlcMediaLibraryParentGroupType,
    ) -> Vec<VlcHomeVideoSourceTestMediaItem> {
        match group {
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos => {
                model.list_of_recently_added_video_media()
            }
            VlcMediaLibraryParentGroupType::RecentlyAddedAudios => {
                model.list_of_recently_added_audio_media()
            }
            VlcMediaLibraryParentGroupType::VideoLibrary => model.list_of_video_media(),
            VlcMediaLibraryParentGroupType::RecentVideos => model.list_of_recent_media(),
            _ => Vec::new(),
        }
    }

    fn notify_displayed_collection_changed(&mut self) {
        self.displayed_collection_change_count += 1;
    }

    fn index_of_media_item_in_collection(&self, library_id: i64) -> Option<usize> {
        self.collection_array
            .iter()
            .position(|item| item.library_id == library_id)
    }

    /// Dispatches a `VLCLibraryModel*` notification to the data source.
    pub fn post_notification(
        &mut self,
        name: &str,
        object: Option<&VlcHomeVideoSourceTestMediaItem>,
        collection_view: &mut VlcHomeVideoSourceTestCollection,
    ) {
        if !self.connected {
            return;
        }
        let Some(group) = self.group_descriptor.map(|d| d.group) else {
            return;
        };

        match name {
            VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET => {
                if group == VlcMediaLibraryParentGroupType::VideoLibrary {
                    self.reload_data(collection_view);
                }
            }
            VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED => {
                if group == VlcMediaLibraryParentGroupType::VideoLibrary {
                    if let Some(item) = object {
                        self.reload_data_for_media_item(item, collection_view);
                    }
                }
            }
            VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED => {
                if group == VlcMediaLibraryParentGroupType::VideoLibrary {
                    if let Some(item) = object {
                        self.delete_data_for_media_item(item, collection_view);
                    }
                }
            }
            VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET => {
                if group == VlcMediaLibraryParentGroupType::RecentVideos {
                    self.reload_data(collection_view);
                }
            }
            VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_UPDATED => {
                if group == VlcMediaLibraryParentGroupType::RecentVideos {
                    if let Some(item) = object {
                        self.reload_data_for_media_item(item, collection_view);
                    }
                }
            }
            VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED => {
                if group == VlcMediaLibraryParentGroupType::RecentVideos {
                    if let Some(item) = object {
                        self.delete_data_for_media_item(item, collection_view);
                    }
                }
            }
            VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_LIST_RESET => {
                if group == VlcMediaLibraryParentGroupType::RecentlyAddedVideos {
                    self.reload_data(collection_view);
                }
            }
            VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET => {
                if group == VlcMediaLibraryParentGroupType::RecentlyAddedAudios {
                    self.reload_data(collection_view);
                }
            }
            VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED => {
                if matches!(
                    group,
                    VlcMediaLibraryParentGroupType::VideoLibrary
                        | VlcMediaLibraryParentGroupType::RecentlyAddedVideos
                        | VlcMediaLibraryParentGroupType::RecentlyAddedAudios
                ) {
                    self.reload_data(collection_view);
                }
            }
            _ => {}
        }
    }

    fn reload_data_for_media_item(
        &mut self,
        media_item: &VlcHomeVideoSourceTestMediaItem,
        collection_view: &mut VlcHomeVideoSourceTestCollection,
    ) {
        if let Some(pending) = self.pending_media_changes.as_mut() {
            pending.insert(
                media_item.library_id,
                PendingMediaChange::Updated(media_item.clone()),
            );
        }
        let Some(index) = self.index_of_media_item_in_collection(media_item.library_id) else {
            return;
        };

        self.collection_array[index] = media_item.clone();
        let mut paths = BTreeSet::new();
        paths.insert(VlcIndexPath::for_item_in_section(index, 0));
        collection_view.reload_items_at_index_paths(paths);
        self.notify_displayed_collection_changed();
    }

    fn delete_data_for_media_item(
        &mut self,
        media_item: &VlcHomeVideoSourceTestMediaItem,
        collection_view: &mut VlcHomeVideoSourceTestCollection,
    ) {
        if let Some(pending) = self.pending_media_changes.as_mut() {
            pending.insert(media_item.library_id, PendingMediaChange::Deleted);
        }
        let Some(index) = self.index_of_media_item_in_collection(media_item.library_id) else {
            return;
        };

        self.collection_array.remove(index);
        let mut paths = BTreeSet::new();
        paths.insert(VlcIndexPath::for_item_in_section(index, 0));
        collection_view.delete_items_at_index_paths(paths);
        self.notify_displayed_collection_changed();
    }

    /// Mirrors `numberOfSectionsInCollectionView:`.
    pub fn number_of_sections_in_collection_view(
        &self,
        _collection_view: &VlcHomeVideoSourceTestCollection,
    ) -> usize {
        1
    }

    /// Mirrors `collectionView:numberOfItemsInSection:`.
    pub fn collection_view_number_of_items_in_section(
        &self,
        _collection_view: &VlcHomeVideoSourceTestCollection,
        _section: usize,
    ) -> usize {
        self.collection_array.len()
    }

    /// Mirrors `collectionView:itemForRepresentedObjectAtIndexPath:`.
    pub fn collection_view_item_for_represented_object_at_index_path(
        &self,
        collection_view: &VlcHomeVideoSourceTestCollection,
        index_path: VlcIndexPath,
    ) -> VlcResult<VlcHomeVideoSourceTestCard> {
        let item = self
            .library_item_at_index_path(index_path, collection_view)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(format!("invalid index path {:?}", index_path)))?;
        let parent_type = self
            .group_descriptor
            .map(|d| d.group)
            .unwrap_or(VlcMediaLibraryParentGroupType::Unknown);
        let mut view_item = collection_view
            .make_item_with_identifier(&self.collection_view_item_identifier, index_path);
        view_item.represented_item = Some(VlcLibraryRepresentedItem::new(Some(item), parent_type));
        Ok(view_item)
    }

    /// Mirrors `collectionView:viewForSupplementaryElementOfKind:atIndexPath:`.
    pub fn collection_view_view_for_supplementary_element_of_kind(
        &self,
        collection_view: &VlcHomeVideoSourceTestCollection,
        kind: &str,
        index_path: VlcIndexPath,
    ) -> Option<VlcHomeVideoSourceTestDetail> {
        if kind != VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND {
            return None;
        }
        let item = self
            .library_item_at_index_path(index_path, collection_view)
            .cloned()?;
        let parent_type = self
            .group_descriptor
            .map(|d| d.group)
            .unwrap_or(VlcMediaLibraryParentGroupType::Unknown);
        let mut detail = collection_view.make_supplementary_view_of_kind(
            kind,
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
            index_path,
        );
        detail.represented_item = Some(VlcLibraryRepresentedItem::new(Some(item), parent_type));
        detail.selected_item = collection_view.item_at_index_path(index_path);
        detail.layout_scroll_direction = collection_view.scroll_direction;
        Some(detail)
    }

    /// Mirrors `libraryItemAtIndexPath:forCollectionView:`.
    pub fn library_item_at_index_path(
        &self,
        index_path: VlcIndexPath,
        _collection_view: &VlcHomeVideoSourceTestCollection,
    ) -> Option<&VlcHomeVideoSourceTestMediaItem> {
        if index_path.section != 0 || index_path.item >= self.collection_array.len() {
            return None;
        }
        Some(&self.collection_array[index_path.item])
    }

    /// Mirrors `indexPathForLibraryItem:`.
    pub fn index_path_for_library_item(
        &self,
        library_item: &VlcHomeVideoSourceTestMediaItem,
    ) -> Option<VlcIndexPath> {
        self.index_of_media_item_in_collection(library_item.library_id)
            .map(|index| VlcIndexPath::for_item_in_section(index, 0))
    }

    /// Mirrors `representedItemsAtIndexPaths:forCollectionView:`.
    pub fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<VlcIndexPath>,
        collection_view: &VlcHomeVideoSourceTestCollection,
    ) -> Vec<VlcLibraryRepresentedItem> {
        let parent_type = self
            .group_descriptor
            .map(|d| d.group)
            .unwrap_or(VlcMediaLibraryParentGroupType::Unknown);
        index_paths
            .iter()
            .map(|&index_path| {
                let item = self
                    .library_item_at_index_path(index_path, collection_view)
                    .cloned();
                VlcLibraryRepresentedItem::new(item, parent_type)
            })
            .collect()
    }
}

/// Test fixture mirroring `VLCLibraryHomeVideoDataSourceTest` (`setUp` / `tearDown` / helpers).
pub struct VlcLibraryHomeVideoDataSourceTestHarness {
    pub model: Arc<VlcHomeVideoSourceTestModel>,
    pub collection: VlcHomeVideoSourceTestCollection,
    pub data_source: VlcLibraryHomeViewMediaContainerViewDataSource,
    pub group_descriptor: VlcLibraryMediaCollectionViewGroupDescriptor,
}

impl Default for VlcLibraryHomeVideoDataSourceTestHarness {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeVideoDataSourceTestHarness {
    /// Sets up the fixture with recent items `[10, 20, 30]` and video items `[40, 50, 60]`,
    /// then loads `RecentVideos` just like `-[VLCLibraryHomeVideoDataSourceTest setUp]`.
    pub fn new() -> Self {
        let model = Arc::new(VlcHomeVideoSourceTestModel::new());
        model.set_recent_items(vec![
            vlc_home_video_source_media_item(10),
            vlc_home_video_source_media_item(20),
            vlc_home_video_source_media_item(30),
        ]);
        model.set_video_items(vec![
            vlc_home_video_source_media_item(40),
            vlc_home_video_source_media_item(50),
            vlc_home_video_source_media_item(60),
        ]);

        let collection = VlcHomeVideoSourceTestCollection::new();
        let data_source = VlcLibraryHomeViewMediaContainerViewDataSource::new(Arc::clone(&model));
        let group_descriptor = VlcLibraryMediaCollectionViewGroupDescriptor::new(
            VlcMediaLibraryParentGroupType::RecentVideos,
        );

        let mut harness = Self {
            model,
            collection,
            data_source,
            group_descriptor,
        };
        harness.load_group(VlcMediaLibraryParentGroupType::RecentVideos);
        harness
    }

    /// Switches to `group` and waits for the reload to apply.
    pub fn load_group(&mut self, group: VlcMediaLibraryParentGroupType) {
        self.group_descriptor = VlcLibraryMediaCollectionViewGroupDescriptor::new(group);
        self.data_source
            .set_group_descriptor(self.group_descriptor, &mut self.collection);
    }

    /// Triggers a synchronous reload and awaits the displayed collection update.
    pub fn reload_source(&mut self) {
        self.data_source.reload_data(&mut self.collection);
    }

    /// Returns the `library_id` values currently displayed in section `0`.
    pub fn displayed_ids(&self) -> Vec<i64> {
        let count = self
            .data_source
            .collection_view_number_of_items_in_section(&self.collection, 0);
        let mut ids = Vec::with_capacity(count);
        for index in 0..count {
            let path = VlcIndexPath::for_item_in_section(index, 0);
            if let Some(item) = self
                .data_source
                .library_item_at_index_path(path, &self.collection)
            {
                ids.push(item.library_id);
            }
        }
        ids
    }
}

impl Drop for VlcLibraryHomeVideoDataSourceTestHarness {
    fn drop(&mut self) {
        self.data_source.disconnect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_display_indices_drive_cards_details_and_represented_item_actions() {
        let harness = VlcLibraryHomeVideoDataSourceTestHarness::new();
        let recent_items = harness.model.recent_items();

        let first_path = VlcIndexPath::for_item_in_section(0, 0);
        let second_path = VlcIndexPath::for_item_in_section(1, 0);
        assert_eq!(
            harness.data_source.index_path_for_library_item(&recent_items[0]),
            Some(first_path)
        );
        assert_eq!(
            harness.data_source.index_path_for_library_item(&recent_items[1]),
            Some(second_path)
        );

        let card = harness
            .data_source
            .collection_view_item_for_represented_object_at_index_path(
                &harness.collection,
                first_path,
            )
            .expect("card at first_path");
        assert_eq!(
            card.represented_item.as_ref().and_then(|r| r.item.as_ref()),
            Some(&recent_items[0])
        );

        let mut action_paths = BTreeSet::new();
        action_paths.insert(second_path);
        let actions = harness
            .data_source
            .represented_items_at_index_paths(&action_paths, &harness.collection);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].item.as_ref(), Some(&recent_items[1]));

        let detail = harness
            .data_source
            .collection_view_view_for_supplementary_element_of_kind(
                &harness.collection,
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
                first_path,
            )
            .expect("detail supplementary view at first_path");
        assert_eq!(
            detail.represented_item.as_ref().and_then(|r| r.item.as_ref()),
            Some(&recent_items[0])
        );

        let invalid_section = VlcIndexPath::for_item_in_section(0, 1);
        let invalid_item = VlcIndexPath::for_item_in_section(3, 0);
        assert!(
            harness
                .data_source
                .library_item_at_index_path(invalid_section, &harness.collection)
                .is_none()
        );
        assert!(
            harness
                .data_source
                .library_item_at_index_path(invalid_item, &harness.collection)
                .is_none()
        );
    }

    #[test]
    fn test_updates_and_deletions_use_display_indices() {
        let mut harness = VlcLibraryHomeVideoDataSourceTestHarness::new();
        let recent_items = harness.model.recent_items();

        let updated = vlc_home_video_source_media_item(20);
        harness.data_source.post_notification(
            VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_UPDATED,
            Some(&updated),
            &mut harness.collection,
        );
        let second_path = VlcIndexPath::for_item_in_section(1, 0);
        let expected_reloaded: BTreeSet<VlcIndexPath> = [second_path].into_iter().collect();
        assert_eq!(harness.collection.reloaded_index_paths, expected_reloaded);
        assert_eq!(
            harness
                .data_source
                .library_item_at_index_path(second_path, &harness.collection),
            Some(&updated)
        );

        harness.data_source.post_notification(
            VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED,
            Some(&recent_items[0]),
            &mut harness.collection,
        );
        let first_path = VlcIndexPath::for_item_in_section(0, 0);
        let expected_deleted: BTreeSet<VlcIndexPath> = [first_path].into_iter().collect();
        assert_eq!(harness.collection.deleted_index_paths, expected_deleted);
        assert_eq!(harness.displayed_ids(), vec![20, 30]);
        assert_eq!(
            harness
                .data_source
                .library_item_at_index_path(first_path, &harness.collection),
            Some(&updated)
        );
    }

    #[test]
    fn test_default_video_grid_displays_its_whole_snapshot() {
        let mut harness = VlcLibraryHomeVideoDataSourceTestHarness::new();
        harness.load_group(VlcMediaLibraryParentGroupType::VideoLibrary);
        assert_eq!(harness.displayed_ids(), vec![40, 50, 60]);

        let video_items = harness.model.video_items();
        harness.data_source.post_notification(
            VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED,
            Some(&video_items[1]),
            &mut harness.collection,
        );
        assert_eq!(harness.displayed_ids(), vec![40, 60]);
    }

    #[test]
    fn test_superseded_reload_cannot_restore_an_old_source() {
        let mut harness = VlcLibraryHomeVideoDataSourceTestHarness::new();
        let gate = VlcTestSignalGate::new();
        let captured = VlcTestSignalGate::new();
        let captured_clone = Arc::clone(&captured);
        harness.model.arm_read_gate(Arc::clone(&gate), move || {
            captured_clone.signal();
        });

        let stale_handle = harness
            .data_source
            .start_reload_async()
            .expect("stale reload starts");
        captured
            .wait_timeout(VLC_HOME_VIDEO_TEST_TIMEOUT)
            .expect("older recent snapshot captured");

        let recent_items = harness.model.recent_items();
        harness
            .model
            .set_recent_items(vec![recent_items[1].clone(), recent_items[2].clone()]);
        harness.reload_source();
        assert_eq!(harness.displayed_ids(), vec![20, 30]);

        let changes_before_stale = harness.data_source.displayed_collection_change_count();
        gate.signal();
        let stale_snapshot = stale_handle.join().expect("stale snapshot thread completes");
        let applied = harness
            .data_source
            .finish_reload_snapshot(stale_snapshot, &mut harness.collection);
        assert!(!applied);
        assert_eq!(
            harness.data_source.displayed_collection_change_count(),
            changes_before_stale
        );
        assert_eq!(harness.displayed_ids(), vec![20, 30]);
    }

    #[test]
    fn test_pending_reload_preserves_new_items_and_concurrent_updates_and_deletions() {
        let mut harness = VlcLibraryHomeVideoDataSourceTestHarness::new();
        let new_item = vlc_home_video_source_media_item(40);
        let mut next_recent = vec![new_item];
        next_recent.extend(harness.model.recent_items());
        harness.model.set_recent_items(next_recent);

        let gate = VlcTestSignalGate::new();
        let captured = VlcTestSignalGate::new();
        let captured_clone = Arc::clone(&captured);
        harness.model.arm_read_gate(Arc::clone(&gate), move || {
            captured_clone.signal();
        });

        let pending_handle = harness
            .data_source
            .start_reload_async()
            .expect("pending reload starts");
        captured
            .wait_timeout(VLC_HOME_VIDEO_TEST_TIMEOUT)
            .expect("pending recent snapshot captured");

        let updated = vlc_home_video_source_media_item(20);
        let current_recent = harness.model.recent_items();
        harness.data_source.post_notification(
            VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_UPDATED,
            Some(&updated),
            &mut harness.collection,
        );
        harness.data_source.post_notification(
            VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED,
            Some(&current_recent[1]),
            &mut harness.collection,
        );

        let changes_before = harness.data_source.displayed_collection_change_count();
        gate.signal();
        let snapshot = pending_handle.join().expect("pending reload completes");
        let applied = harness
            .data_source
            .finish_reload_snapshot(snapshot, &mut harness.collection);
        assert!(applied);
        assert!(
            harness.data_source.displayed_collection_change_count() > changes_before
        );
        assert_eq!(harness.displayed_ids(), vec![40, 20, 30]);

        let second_path = VlcIndexPath::for_item_in_section(1, 0);
        assert_eq!(
            harness
                .data_source
                .library_item_at_index_path(second_path, &harness.collection),
            Some(&updated)
        );
    }
}
