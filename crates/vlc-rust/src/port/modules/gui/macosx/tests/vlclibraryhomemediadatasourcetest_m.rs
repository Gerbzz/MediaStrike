//! Pure-Rust port of `modules/gui/macosx/tests/VLCLibraryHomeMediaDataSourceTest.m`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/tests/VLCLibraryHomeMediaDataSourceTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)

use std::collections::{BTreeSet, HashMap};

use crate::prelude::*;

/// Collection view item identifier matching upstream `VLCLibraryCollectionViewItemIdentifier`.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCollectionViewItemIdentifier";

/// Supplementary detail view identifier matching upstream
/// `VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier`.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";

/// Notification emitted when a data source updates its displayed collection.
pub const VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION:
    &str = "VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification";

/// Notification emitted when the recently added video list resets.
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentlyAddedVideoMediaListReset";

/// Notification emitted when the recently added audio list resets.
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentlyAddedAudioMediaListReset";

/// Notification emitted when all library model caches are dropped.
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";

/// Upstream `5 * NSEC_PER_SEC` / `timeout: 5.` snapshot expectation bound in VLC ticks.
pub const SNAPSHOT_WAIT_TIMEOUT: VlcTick = vlc_tick_from_sec(5);

/// Media library item category (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

impl From<VlcMlMediaType> for EsCategory {
    fn from(media_type: VlcMlMediaType) -> Self {
        match media_type {
            VlcMlMediaType::Unknown => EsCategory::Unknown,
            VlcMlMediaType::Video => EsCategory::Video,
            VlcMlMediaType::Audio => EsCategory::Audio,
        }
    }
}

/// Parent group type for home-view media containers (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMediaLibraryParentGroupType {
    RecentlyAddedVideos,
    RecentlyAddedAudios,
}

impl VlcMediaLibraryParentGroupType {
    /// Returns the media type serviced by this home parent group.
    pub const fn media_type(self) -> VlcMlMediaType {
        match self {
            Self::RecentlyAddedVideos => VlcMlMediaType::Video,
            Self::RecentlyAddedAudios => VlcMlMediaType::Audio,
        }
    }
}

/// Collection view index path (`NSIndexPath` section + item).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct VlcIndexPath {
    pub section: usize,
    pub item: usize,
}

impl VlcIndexPath {
    /// Creates an index path for `(item, section)` matching `[NSIndexPath indexPathForItem:inSection:]`.
    pub const fn for_item_in_section(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Test media item stub (`VLCHomeDataSourceTestMediaItem`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcHomeDataSourceTestMediaItem {
    pub library_id: i64,
    pub media_type: VlcMlMediaType,
}

/// Constructs a test media item matching `VLCHomeDataSourceMediaItem(libraryID, type)`.
pub fn vlc_home_data_source_media_item(
    library_id: i64,
    media_type: VlcMlMediaType,
) -> VlcHomeDataSourceTestMediaItem {
    VlcHomeDataSourceTestMediaItem {
        library_id,
        media_type,
    }
}

/// Represented item pairing a media item with its parent group context (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcHomeDataSourceTestMediaItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

/// Collection view card stub (`VLCHomeDataSourceTestCard`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcHomeDataSourceTestCard {
    pub identifier: String,
    pub represented_item: Option<VlcLibraryRepresentedItem>,
}

/// Group descriptor configuring a home media data source
/// (`VLCLibraryMediaCollectionViewGroupDescriptor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcLibraryMediaCollectionViewGroupDescriptor {
    pub library_group: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryMediaCollectionViewGroupDescriptor {
    /// Initializes a descriptor with the given library parent group.
    pub const fn with_library_group(library_group: VlcMediaLibraryParentGroupType) -> Self {
        Self { library_group }
    }
}

/// Collection view test double (`VLCHomeDataSourceTestCollection`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcHomeDataSourceTestCollection {
    pub reload_count: usize,
    pub data_source_connected: bool,
}

impl VlcHomeDataSourceTestCollection {
    /// Records a collection reload (`- (void)reloadData`).
    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    /// Creates a blank card for `identifier` at `_index_path`
    /// (`- (NSCollectionViewItem *)makeItemWithIdentifier:forIndexPath:`).
    pub fn make_item_with_identifier(
        &self,
        identifier: &str,
        _index_path: VlcIndexPath,
    ) -> VlcHomeDataSourceTestCard {
        VlcHomeDataSourceTestCard {
            identifier: identifier.to_string(),
            represented_item: None,
        }
    }
}

/// Result of querying a snapshot from `VlcHomeDataSourceTestModel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SnapshotFetch {
    Immediate(Vec<VlcHomeDataSourceTestMediaItem>),
    Held(Vec<VlcHomeDataSourceTestMediaItem>),
}

/// In-flight snapshot ticket held by a gated read (`dispatch_semaphore_t` equivalent).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HeldSnapshot {
    pub target: SourceRole,
    pub media_type: VlcMlMediaType,
    pub generation: u64,
    pub items: Vec<VlcHomeDataSourceTestMediaItem>,
}

/// Mock library model (`VLCHomeDataSourceTestModel`).
#[derive(Debug, Clone, Default)]
pub struct VlcHomeDataSourceTestModel {
    pub video_items: Vec<VlcHomeDataSourceTestMediaItem>,
    pub audio_items: Vec<VlcHomeDataSourceTestMediaItem>,
    pub read_type: Option<VlcMlMediaType>,
    pub read_captured: bool,
    pub video_reads: usize,
    pub audio_reads: usize,
}

impl VlcHomeDataSourceTestModel {
    /// Creates an empty test model.
    pub fn new() -> Self {
        Self::default()
    }

    /// Snapshots items for `media_type`, tracking read counts and optional gating
    /// (`- (NSArray<VLCMediaLibraryMediaItem *> *)snapshotForType:`).
    pub fn snapshot_for_type(&mut self, media_type: VlcMlMediaType) -> SnapshotFetch {
        let items = match media_type {
            VlcMlMediaType::Video => {
                self.video_reads = self.video_reads.saturating_add(1);
                self.video_items.clone()
            }
            VlcMlMediaType::Audio | VlcMlMediaType::Unknown => {
                self.audio_reads = self.audio_reads.saturating_add(1);
                self.audio_items.clone()
            }
        };

        if self.read_type == Some(media_type) {
            self.read_type = None;
            self.read_captured = true;
            SnapshotFetch::Held(items)
        } else {
            SnapshotFetch::Immediate(items)
        }
    }

    /// Queries recently added video media (`- (NSArray *)listOfRecentlyAddedVideoMedia`).
    pub fn list_of_recently_added_video_media(&mut self) -> SnapshotFetch {
        self.snapshot_for_type(VlcMlMediaType::Video)
    }

    /// Queries recently added audio media (`- (NSArray *)listOfRecentlyAddedAudioMedia`).
    pub fn list_of_recently_added_audio_media(&mut self) -> SnapshotFetch {
        self.snapshot_for_type(VlcMlMediaType::Audio)
    }
}

/// Identifies a home-library typed data source within the test harness.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SourceRole {
    Video,
    Audio,
}

/// Notifications observed by home-library media container data sources.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibraryNotification {
    RecentlyAddedVideoMediaListReset,
    RecentlyAddedAudioMediaListReset,
    AllCachesDropped,
}

impl LibraryNotification {
    /// Returns the upstream notification name string.
    pub const fn name(self) -> &'static str {
        match self {
            Self::RecentlyAddedVideoMediaListReset => {
                VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_LIST_RESET
            }
            Self::RecentlyAddedAudioMediaListReset => {
                VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET
            }
            Self::AllCachesDropped => VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED,
        }
    }
}

/// Pure-Rust behavioral model of `VLCLibraryHomeViewMediaContainerViewDataSource`.
#[derive(Debug, Clone)]
pub struct VlcLibraryHomeViewMediaContainerViewDataSource {
    pub collection_view: Option<VlcHomeDataSourceTestCollection>,
    group_descriptor: Option<VlcLibraryMediaCollectionViewGroupDescriptor>,
    displayed_items: Vec<VlcHomeDataSourceTestMediaItem>,
    connected: bool,
    dirty_while_disconnected: bool,
    reload_generation: u64,
    displayed_change_notifications: usize,
}

impl Default for VlcLibraryHomeViewMediaContainerViewDataSource {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewMediaContainerViewDataSource {
    /// Creates a connected data source with an empty displayed collection.
    pub fn new() -> Self {
        Self {
            collection_view: None,
            group_descriptor: None,
            displayed_items: Vec::new(),
            connected: true,
            dirty_while_disconnected: false,
            reload_generation: 0,
            displayed_change_notifications: 0,
        }
    }

    /// Returns whether the data source is currently connected.
    pub const fn is_connected(&self) -> bool {
        self.connected
    }

    /// Returns the current reload generation counter used to reject stale async snapshots.
    pub const fn reload_generation(&self) -> u64 {
        self.reload_generation
    }

    /// Returns how many `DisplayedCollectionChanged` notifications have been emitted.
    pub const fn displayed_change_notifications(&self) -> usize {
        self.displayed_change_notifications
    }

    /// Returns the active group descriptor, if configured.
    pub const fn group_descriptor(&self) -> Option<VlcLibraryMediaCollectionViewGroupDescriptor> {
        self.group_descriptor
    }

    /// Configures `group_descriptor` and triggers an initial reload when connected.
    pub fn set_group_descriptor(
        &mut self,
        descriptor: VlcLibraryMediaCollectionViewGroupDescriptor,
        model: &mut VlcHomeDataSourceTestModel,
        role: SourceRole,
    ) -> Option<HeldSnapshot> {
        self.group_descriptor = Some(descriptor);
        if self.connected {
            self.reload_data(model, role)
        } else {
            self.dirty_while_disconnected = true;
            None
        }
    }

    /// Connects the data source, reloading any snapshots missed while disconnected.
    pub fn connect(
        &mut self,
        model: &mut VlcHomeDataSourceTestModel,
        role: SourceRole,
    ) -> Option<HeldSnapshot> {
        self.connected = true;
        if let Some(cv) = self.collection_view.as_mut() {
            cv.data_source_connected = true;
        }
        if self.dirty_while_disconnected || self.group_descriptor.is_some() {
            self.dirty_while_disconnected = false;
            self.reload_data(model, role)
        } else {
            None
        }
    }

    /// Disconnects the data source and invalidates any in-flight snapshot reloads.
    pub fn disconnect(&mut self) {
        self.connected = false;
        // Bumping the generation guarantees any pending in-flight snapshot is rejected on arrival.
        self.reload_generation = self.reload_generation.saturating_add(1);
        if let Some(cv) = self.collection_view.as_mut() {
            cv.data_source_connected = false;
        }
    }

    /// Starts a snapshot reload for the configured group descriptor.
    pub fn reload_data(
        &mut self,
        model: &mut VlcHomeDataSourceTestModel,
        role: SourceRole,
    ) -> Option<HeldSnapshot> {
        let group = self.group_descriptor?.library_group;
        if !self.connected {
            self.dirty_while_disconnected = true;
            return None;
        }

        self.reload_generation = self.reload_generation.saturating_add(1);
        let generation = self.reload_generation;
        let media_type = group.media_type();
        let fetch = match media_type {
            VlcMlMediaType::Video => model.list_of_recently_added_video_media(),
            VlcMlMediaType::Audio | VlcMlMediaType::Unknown => {
                model.list_of_recently_added_audio_media()
            }
        };

        match fetch {
            SnapshotFetch::Immediate(items) => {
                self.apply_snapshot(generation, items);
                None
            }
            SnapshotFetch::Held(items) => Some(HeldSnapshot {
                target: role,
                media_type,
                generation,
                items,
            }),
        }
    }

    /// Handles a model notification, refreshing only if this source subscribes to it.
    pub fn handle_notification(
        &mut self,
        notification: LibraryNotification,
        model: &mut VlcHomeDataSourceTestModel,
        role: SourceRole,
    ) -> Option<HeldSnapshot> {
        let Some(desc) = self.group_descriptor else {
            return None;
        };
        let relevant = match (desc.library_group, notification) {
            (
                VlcMediaLibraryParentGroupType::RecentlyAddedVideos,
                LibraryNotification::RecentlyAddedVideoMediaListReset,
            )
            | (
                VlcMediaLibraryParentGroupType::RecentlyAddedAudios,
                LibraryNotification::RecentlyAddedAudioMediaListReset,
            )
            | (_, LibraryNotification::AllCachesDropped) => true,
            _ => false,
        };

        if !relevant {
            return None;
        }

        if !self.connected {
            self.dirty_while_disconnected = true;
            return None;
        }

        self.reload_data(model, role)
    }

    /// Completes a held asynchronous snapshot if the source is still connected and the
    /// generation has not been superseded. Returns `true` when applied.
    pub fn complete_held_snapshot(&mut self, held: HeldSnapshot) -> bool {
        self.apply_snapshot(held.generation, held.items)
    }

    fn apply_snapshot(
        &mut self,
        generation: u64,
        items: Vec<VlcHomeDataSourceTestMediaItem>,
    ) -> bool {
        if !self.connected || generation != self.reload_generation {
            return false;
        }
        self.displayed_items = items;
        if let Some(cv) = self.collection_view.as_mut() {
            cv.reload_data();
        }
        self.displayed_change_notifications =
            self.displayed_change_notifications.saturating_add(1);
        true
    }

    /// Returns the number of items in `section` (`-collectionView:numberOfItemsInSection:`).
    pub fn number_of_items_in_section(&self, section: usize) -> usize {
        if section == 0 {
            self.displayed_items.len()
        } else {
            0
        }
    }

    /// Returns the media item at `index_path` (`-libraryItemAtIndexPath:forCollectionView:`).
    pub fn library_item_at_index_path(
        &self,
        index_path: VlcIndexPath,
    ) -> VlcResult<&VlcHomeDataSourceTestMediaItem> {
        if index_path.section != 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid section {}",
                index_path.section
            )));
        }
        self.displayed_items.get(index_path.item).ok_or_else(|| {
            VlcError::NotFound(format!("no item at index {}", index_path.item))
        })
    }

    /// Builds a collection view card for `index_path`
    /// (`-collectionView:itemForRepresentedObjectAtIndexPath:`).
    pub fn item_for_represented_object_at_index_path(
        &self,
        index_path: VlcIndexPath,
    ) -> VlcResult<VlcHomeDataSourceTestCard> {
        let item = self.library_item_at_index_path(index_path)?.clone();
        let parent_type = self
            .group_descriptor
            .ok_or_else(|| VlcError::NoObj)?
            .library_group;
        let mut card = self
            .collection_view
            .as_ref()
            .map(|cv| {
                cv.make_item_with_identifier(VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER, index_path)
            })
            .unwrap_or_else(|| VlcHomeDataSourceTestCard {
                identifier: VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER.to_string(),
                represented_item: None,
            });
        card.represented_item = Some(VlcLibraryRepresentedItem { item, parent_type });
        Ok(card)
    }

    /// Returns represented items for the requested set of index paths
    /// (`-representedItemsAtIndexPaths:forCollectionView:`).
    pub fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<VlcIndexPath>,
    ) -> VlcResult<Vec<VlcLibraryRepresentedItem>> {
        let parent_type = self
            .group_descriptor
            .ok_or(VlcError::NoObj)?
            .library_group;
        let mut out = Vec::with_capacity(index_paths.len());
        for &path in index_paths {
            let item = self.library_item_at_index_path(path)?.clone();
            out.push(VlcLibraryRepresentedItem { item, parent_type });
        }
        Ok(out)
    }

    /// Finds the index path of `item` by `library_id` (`-indexPathForLibraryItem:`).
    pub fn index_path_for_library_item(
        &self,
        item: &VlcHomeDataSourceTestMediaItem,
    ) -> Option<VlcIndexPath> {
        self.displayed_items
            .iter()
            .position(|candidate| candidate.library_id == item.library_id)
            .map(|idx| VlcIndexPath::for_item_in_section(idx, 0))
    }

    /// Returns the currently displayed `library_id` sequence in order.
    pub fn displayed_ids(&self) -> Vec<i64> {
        self.displayed_items.iter().map(|i| i.library_id).collect()
    }
}

/// Test fixture mirroring `VLCLibraryHomeMediaDataSourceTest`.
#[derive(Debug, Clone)]
pub struct VlcLibraryHomeMediaDataSourceTestHarness {
    pub model: VlcHomeDataSourceTestModel,
    pub video_source: VlcLibraryHomeViewMediaContainerViewDataSource,
    pub audio_source: VlcLibraryHomeViewMediaContainerViewDataSource,
    pub descriptors: HashMap<
        VlcMediaLibraryParentGroupType,
        VlcLibraryMediaCollectionViewGroupDescriptor,
    >,
}

impl Default for VlcLibraryHomeMediaDataSourceTestHarness {
    fn default() -> Self {
        Self::set_up()
    }
}

impl VlcLibraryHomeMediaDataSourceTestHarness {
    /// Mirrors `- (void)setUp` from `VLCLibraryHomeMediaDataSourceTest.m`.
    pub fn set_up() -> Self {
        let mut model = VlcHomeDataSourceTestModel::new();
        model.video_items = vec![
            vlc_home_data_source_media_item(20, VlcMlMediaType::Video),
            vlc_home_data_source_media_item(30, VlcMlMediaType::Video),
        ];
        model.audio_items = vec![
            vlc_home_data_source_media_item(10, VlcMlMediaType::Audio),
            vlc_home_data_source_media_item(40, VlcMlMediaType::Audio),
        ];

        let mut video_source = VlcLibraryHomeViewMediaContainerViewDataSource::new();
        video_source.collection_view = Some(VlcHomeDataSourceTestCollection {
            reload_count: 0,
            data_source_connected: true,
        });

        let mut audio_source = VlcLibraryHomeViewMediaContainerViewDataSource::new();
        audio_source.collection_view = Some(VlcHomeDataSourceTestCollection {
            reload_count: 0,
            data_source_connected: true,
        });

        let mut harness = Self {
            model,
            video_source,
            audio_source,
            descriptors: HashMap::new(),
        };
        harness.configure_source(
            SourceRole::Video,
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos,
        );
        harness.configure_source(
            SourceRole::Audio,
            VlcMediaLibraryParentGroupType::RecentlyAddedAudios,
        );
        harness
    }

    /// Configures a data source with a group descriptor (`-configureSource:group:`).
    pub fn configure_source(
        &mut self,
        role: SourceRole,
        group: VlcMediaLibraryParentGroupType,
    ) {
        let descriptor =
            VlcLibraryMediaCollectionViewGroupDescriptor::with_library_group(group);
        self.descriptors.insert(group, descriptor);
        match role {
            SourceRole::Video => {
                let _ = self
                    .video_source
                    .set_group_descriptor(descriptor, &mut self.model, role);
            }
            SourceRole::Audio => {
                let _ = self
                    .audio_source
                    .set_group_descriptor(descriptor, &mut self.model, role);
            }
        }
    }

    /// Returns a reference to the requested source.
    pub fn source(&self, role: SourceRole) -> &VlcLibraryHomeViewMediaContainerViewDataSource {
        match role {
            SourceRole::Video => &self.video_source,
            SourceRole::Audio => &self.audio_source,
        }
    }

    /// Returns a mutable reference to the requested source.
    pub fn source_mut(
        &mut self,
        role: SourceRole,
    ) -> &mut VlcLibraryHomeViewMediaContainerViewDataSource {
        match role {
            SourceRole::Video => &mut self.video_source,
            SourceRole::Audio => &mut self.audio_source,
        }
    }

    /// Returns displayed `library_id`s for `role` (`-displayedIDsForSource:`).
    pub fn displayed_ids_for_source(&self, role: SourceRole) -> Vec<i64> {
        let src = self.source(role);
        let count = src.number_of_items_in_section(0);
        let mut ids = Vec::with_capacity(count);
        for index in 0..count {
            if let Ok(item) =
                src.library_item_at_index_path(VlcIndexPath::for_item_in_section(index, 0))
            {
                ids.push(item.library_id);
            }
        }
        ids
    }

    /// Broadcasts a notification to both sources.
    pub fn post_notification(&mut self, notification: LibraryNotification) {
        let _ = self.video_source.handle_notification(
            notification,
            &mut self.model,
            SourceRole::Video,
        );
        let _ = self.audio_source.handle_notification(
            notification,
            &mut self.model,
            SourceRole::Audio,
        );
    }

    /// Holds the next snapshot read for `role` (`-holdNextSnapshotForSource:`).
    pub fn hold_next_snapshot_for_source(&mut self, role: SourceRole) -> Option<HeldSnapshot> {
        self.model.read_captured = false;
        self.model.read_type = Some(match role {
            SourceRole::Video => VlcMlMediaType::Video,
            SourceRole::Audio => VlcMlMediaType::Audio,
        });
        match role {
            SourceRole::Video => self
                .video_source
                .reload_data(&mut self.model, SourceRole::Video),
            SourceRole::Audio => self
                .audio_source
                .reload_data(&mut self.model, SourceRole::Audio),
        }
    }

    /// Releases a held snapshot back to its originating source.
    pub fn release_held_snapshot(&mut self, held: HeldSnapshot) -> bool {
        match held.target {
            SourceRole::Video => self.video_source.complete_held_snapshot(held),
            SourceRole::Audio => self.audio_source.complete_held_snapshot(held),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_recently_added_typed_sources_keep_query_order_and_playback_context() {
        let harness = VlcLibraryHomeMediaDataSourceTestHarness::set_up();
        assert_eq!(SNAPSHOT_WAIT_TIMEOUT, 5 * CLOCK_FREQ);
        assert_eq!(
            LibraryNotification::AllCachesDropped.name(),
            VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED
        );

        for role in [SourceRole::Video, SourceRole::Audio] {
            let videos = role == SourceRole::Video;
            let items = if videos {
                &harness.model.video_items
            } else {
                &harness.model.audio_items
            };
            let group = if videos {
                VlcMediaLibraryParentGroupType::RecentlyAddedVideos
            } else {
                VlcMediaLibraryParentGroupType::RecentlyAddedAudios
            };
            let expected_ids = if videos { vec![20, 30] } else { vec![10, 40] };
            assert_eq!(harness.displayed_ids_for_source(role), expected_ids);

            let source = harness.source(role);
            for (index, expected_item) in items.iter().enumerate() {
                let path = VlcIndexPath::for_item_in_section(index, 0);
                let card = source
                    .item_for_represented_object_at_index_path(path)
                    .expect("card should exist");
                let rep = card.represented_item.expect("represented item");
                assert_eq!(&rep.item, expected_item);
                assert_eq!(rep.parent_type, group);

                let mut paths = BTreeSet::new();
                paths.insert(path);
                let actions = source
                    .represented_items_at_index_paths(&paths)
                    .expect("represented items");
                assert_eq!(actions.len(), 1);
                assert_eq!(&actions[0].item, expected_item);
                assert_eq!(actions[0].parent_type, group);
                assert_eq!(source.index_path_for_library_item(expected_item), Some(path));
            }
        }
    }

    #[test]
    fn test_typed_notifications_refresh_only_their_source_and_cache_drop_refreshes_both() {
        let mut harness = VlcLibraryHomeMediaDataSourceTestHarness::set_up();
        harness.model.video_items = vec![vlc_home_data_source_media_item(50, VlcMlMediaType::Video)];
        harness.model.audio_items = vec![vlc_home_data_source_media_item(60, VlcMlMediaType::Audio)];

        let audio_reads_before = harness.model.audio_reads;
        let video_notifs_before = harness.video_source.displayed_change_notifications();
        let audio_notifs_before = harness.audio_source.displayed_change_notifications();
        harness.post_notification(LibraryNotification::RecentlyAddedVideoMediaListReset);
        assert_eq!(harness.displayed_ids_for_source(SourceRole::Video), vec![50]);
        assert_eq!(
            harness.displayed_ids_for_source(SourceRole::Audio),
            vec![10, 40]
        );
        assert_eq!(harness.model.audio_reads, audio_reads_before);
        assert_eq!(
            harness.video_source.displayed_change_notifications(),
            video_notifs_before + 1
        );
        assert_eq!(
            harness.audio_source.displayed_change_notifications(),
            audio_notifs_before
        );

        let video_reads_before = harness.model.video_reads;
        let audio_notifs_before = harness.audio_source.displayed_change_notifications();
        harness.post_notification(LibraryNotification::RecentlyAddedAudioMediaListReset);
        assert_eq!(harness.displayed_ids_for_source(SourceRole::Audio), vec![60]);
        assert_eq!(harness.model.video_reads, video_reads_before);
        assert_eq!(
            harness.audio_source.displayed_change_notifications(),
            audio_notifs_before + 1
        );

        harness.model.video_items.clear();
        harness.model.audio_items.clear();
        let video_notifs_before = harness.video_source.displayed_change_notifications();
        let audio_notifs_before = harness.audio_source.displayed_change_notifications();
        harness.post_notification(LibraryNotification::AllCachesDropped);
        assert!(harness.displayed_ids_for_source(SourceRole::Video).is_empty());
        assert!(harness.displayed_ids_for_source(SourceRole::Audio).is_empty());
        assert_eq!(
            harness.video_source.displayed_change_notifications(),
            video_notifs_before + 1
        );
        assert_eq!(
            harness.audio_source.displayed_change_notifications(),
            audio_notifs_before + 1
        );
    }

    #[test]
    fn test_recently_added_reconnect_loads_both_typed_snapshots_missed_while_disconnected() {
        let mut harness = VlcLibraryHomeMediaDataSourceTestHarness::set_up();
        harness.video_source.disconnect();
        harness.audio_source.disconnect();

        harness.model.video_items = vec![harness.model.video_items.last().cloned().unwrap()];
        harness.model.audio_items = vec![harness.model.audio_items.last().cloned().unwrap()];

        let video_notifs_before = harness.video_source.displayed_change_notifications();
        let audio_notifs_before = harness.audio_source.displayed_change_notifications();
        harness.post_notification(LibraryNotification::RecentlyAddedVideoMediaListReset);
        harness.post_notification(LibraryNotification::RecentlyAddedAudioMediaListReset);
        assert_eq!(
            harness.video_source.displayed_change_notifications(),
            video_notifs_before
        );
        assert_eq!(
            harness.audio_source.displayed_change_notifications(),
            audio_notifs_before
        );
        assert_eq!(
            harness.displayed_ids_for_source(SourceRole::Video),
            vec![20, 30]
        );
        assert_eq!(
            harness.displayed_ids_for_source(SourceRole::Audio),
            vec![10, 40]
        );

        let _ = harness
            .video_source
            .connect(&mut harness.model, SourceRole::Video);
        let _ = harness
            .audio_source
            .connect(&mut harness.model, SourceRole::Audio);
        assert_eq!(
            harness.video_source.displayed_change_notifications(),
            video_notifs_before + 1
        );
        assert_eq!(
            harness.audio_source.displayed_change_notifications(),
            audio_notifs_before + 1
        );
        assert_eq!(harness.displayed_ids_for_source(SourceRole::Video), vec![30]);
        assert_eq!(harness.displayed_ids_for_source(SourceRole::Audio), vec![40]);
    }

    #[test]
    fn test_recently_added_disconnect_rejects_both_typed_pending_snapshots() {
        let mut harness = VlcLibraryHomeMediaDataSourceTestHarness::set_up();
        for role in [SourceRole::Video, SourceRole::Audio] {
            let original_ids = harness.displayed_ids_for_source(role);
            let held = harness
                .hold_next_snapshot_for_source(role)
                .expect("snapshot should be held");
            assert!(harness.model.read_captured);

            harness.source_mut(role).disconnect();
            let notifs_before = harness.source(role).displayed_change_notifications();
            let applied = harness.release_held_snapshot(held);
            assert!(!applied);
            assert_eq!(
                harness.source(role).displayed_change_notifications(),
                notifs_before
            );
            assert_eq!(harness.displayed_ids_for_source(role), original_ids);
        }
    }

    #[test]
    fn test_recently_added_newer_typed_reload_rejects_older_snapshot() {
        let mut harness = VlcLibraryHomeMediaDataSourceTestHarness::set_up();
        for role in [SourceRole::Video, SourceRole::Audio] {
            let held = harness
                .hold_next_snapshot_for_source(role)
                .expect("older snapshot should be held");
            assert!(harness.model.read_captured);

            if role == SourceRole::Video {
                harness.model.video_items =
                    vec![vlc_home_data_source_media_item(50, VlcMlMediaType::Video)];
            } else {
                harness.model.audio_items =
                    vec![vlc_home_data_source_media_item(60, VlcMlMediaType::Audio)];
            }

            let notifs_before_latest = harness.source(role).displayed_change_notifications();
            let latest = match role {
                SourceRole::Video => harness
                    .video_source
                    .reload_data(&mut harness.model, SourceRole::Video),
                SourceRole::Audio => harness
                    .audio_source
                    .reload_data(&mut harness.model, SourceRole::Audio),
            };
            assert!(latest.is_none());
            assert_eq!(
                harness.source(role).displayed_change_notifications(),
                notifs_before_latest + 1
            );

            let expected_ids = if role == SourceRole::Video {
                vec![50]
            } else {
                vec![60]
            };
            assert_eq!(harness.displayed_ids_for_source(role), expected_ids);

            let notifs_before_late = harness.source(role).displayed_change_notifications();
            let applied = harness.release_held_snapshot(held);
            assert!(!applied);
            assert_eq!(
                harness.source(role).displayed_change_notifications(),
                notifs_before_late
            );
            assert_eq!(harness.displayed_ids_for_source(role), expected_ids);
        }
    }
}
