//! Pure-Rust port of `modules/gui/macosx/library/home-library/VLCLibraryHomeViewMediaContainerViewDataSource.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/library/home-library/VLCLibraryHomeViewMediaContainerViewDataSource.h`
//! - Copyright (C) 2022 VLC authors and VideoLAN (Claudio Cambra)
//! - License: GPL-2.0-or-later (compatible with VLC core LGPL-2.1-or-later)
//!
//! This module provides a self-contained, safe pure-Rust representation of the
//! macOS home-library media container collection view data source interface,
//! its notification constant, group descriptor, collection view registration state,
//! and `VLCLibraryCollectionViewDataSource` protocol contract.

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Notification posted when the displayed collection of the media collection view
/// data source changes.
///
/// Mirrors `VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification`.
pub const VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION:
    &str = "VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification";

/// Default collection view item reuse identifier used by home-library media grids.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str = "VLCLibraryCollectionViewItemIdentifier";

/// Supplementary view kind and identifier for media item detail popovers/drawers.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";

/// Pure-Rust equivalent of Cocoa's `NSUserInterfaceItemIdentifier`.
pub type NsUserInterfaceItemIdentifier = String;

/// Aspect ratio category for collection view sections (`VLCLibraryCollectionViewItemAspectRatio`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    #[default]
    Default,
    Video,
    Audio,
}

/// Parent group category for media library home sections (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    VideoLibrary,
    RecentVideos,
    RecentlyAddedVideos,
    RecentlyAddedAudios,
    AudioLibrary,
}

/// Self-contained representation of `VLCLibraryMediaCollectionViewGroupDescriptor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct VlcLibraryMediaCollectionViewGroupDescriptor {
    pub group: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryMediaCollectionViewGroupDescriptor {
    /// Creates a new group descriptor for the specified parent group type.
    pub const fn new(group: VlcMediaLibraryParentGroupType) -> Self {
        Self { group }
    }
}

/// Self-contained representation of `VLCLibraryHomeViewVideoGridContainerView`.
///
/// Serves as the parent container reference (`parentCell`) for the data source.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryHomeViewVideoGridContainerView {
    pub identifier: String,
    pub is_collapsed: bool,
}

impl VlcLibraryHomeViewVideoGridContainerView {
    /// Creates a new container view reference with the given identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            is_collapsed: false,
        }
    }
}

/// Section/item coordinate mirroring Cocoa's `NSIndexPath`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Default)]
pub struct NsIndexPath {
    pub section: usize,
    pub item: usize,
}

impl NsIndexPath {
    /// Equivalent to `[NSIndexPath indexPathForItem:item inSection:section]`.
    pub const fn for_item_in_section(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Self-contained media item model mirroring `VLCMediaLibraryMediaItem` /
/// `id<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl Default for VlcMediaLibraryMediaItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            title: String::new(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

impl VlcMediaLibraryMediaItem {
    /// Constructs a new media library item with an identifier and display title.
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Represented item wrapper mirroring `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryMediaItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    /// Equivalent to `[[VLCLibraryRepresentedItem alloc] initWithItem:item parentType:parentType]`.
    pub fn new(
        item: VlcMediaLibraryMediaItem,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self { item, parent_type }
    }
}

/// Lightweight, deterministic representation of an `NSCollectionView` target.
///
/// Tracks registered item classes/nibs, data source binding, and reload/delete
/// events triggered by [`VlcLibraryHomeViewMediaContainerViewDataSource`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsCollectionView {
    pub is_data_source_attached: bool,
    pub registered_item_identifiers: Vec<NsUserInterfaceItemIdentifier>,
    pub registered_supplementary_views: Vec<(String, NsUserInterfaceItemIdentifier)>,
    pub reload_count: usize,
    pub last_reloaded_index_paths: Vec<NsIndexPath>,
    pub last_deleted_index_paths: Vec<NsIndexPath>,
}

impl NsCollectionView {
    /// Creates a new detached `NsCollectionView`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a class identifier for collection view items.
    pub fn register_item_identifier(&mut self, identifier: impl Into<String>) {
        let id = identifier.into();
        if !self.registered_item_identifiers.contains(&id) {
            self.registered_item_identifiers.push(id);
        }
    }

    /// Registers a nib/view for a supplementary element kind and identifier.
    pub fn register_supplementary_view(
        &mut self,
        kind: impl Into<String>,
        identifier: impl Into<String>,
    ) {
        let entry = (kind.into(), identifier.into());
        if !self.registered_supplementary_views.contains(&entry) {
            self.registered_supplementary_views.push(entry);
        }
    }

    /// Marks the entire collection view as reloaded.
    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    /// Records partial item reloads at the supplied index paths.
    pub fn reload_items_at_index_paths(&mut self, index_paths: &[NsIndexPath]) {
        self.last_reloaded_index_paths = index_paths.to_vec();
    }

    /// Records item deletions at the supplied index paths.
    pub fn delete_items_at_index_paths(&mut self, index_paths: &[NsIndexPath]) {
        self.last_deleted_index_paths = index_paths.to_vec();
    }
}

/// Pure-Rust trait mirroring the `<VLCLibraryCollectionViewDataSource>` Objective-C protocol.
pub trait VlcLibraryCollectionViewDataSource {
    /// Returns the supplementary detail view kind string for this data source.
    fn supplementary_detail_view_kind(&self) -> &'static str;

    /// Returns the number of sections in the collection view.
    fn number_of_sections(&self) -> usize;

    /// Returns the number of items in the specified section.
    fn number_of_items_in_section(&self, section: usize) -> usize;

    /// Returns the media item at `index_path`, if valid.
    fn library_item_at_index_path(
        &self,
        index_path: NsIndexPath,
    ) -> Option<&VlcMediaLibraryMediaItem>;

    /// Returns the index path for the given `library_item`, if present.
    fn index_path_for_library_item(
        &self,
        library_item: &VlcMediaLibraryMediaItem,
    ) -> Option<NsIndexPath>;

    /// Builds represented items for a set of index paths.
    fn represented_items_at_index_paths(
        &self,
        index_paths: &HashSet<NsIndexPath>,
    ) -> Vec<VlcLibraryRepresentedItem>;

    /// Reloads the backing collection from the active group's library snapshot.
    fn reload_data(&mut self) -> VlcResult<()>;

    /// Optional aspect ratio query for a section.
    fn aspect_ratio_for_section(&self, _section: usize) -> VlcLibraryCollectionViewItemAspectRatio {
        VlcLibraryCollectionViewItemAspectRatio::Default
    }
}

/// Pending media change recorded while an asynchronous snapshot reload is in flight.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PendingMediaChange {
    Updated(VlcMediaLibraryMediaItem),
    Deleted,
}

/// Pure-Rust port of `VLCLibraryHomeViewMediaContainerViewDataSource`.
///
/// Mirrors the header properties (`collectionView`, `collectionViewItemIdentifier`,
/// `groupDescriptor`, `parentCell`) and methods (`setup`, `reloadData`) along
/// with the `VLCLibraryCollectionViewDataSource` contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHomeViewMediaContainerViewDataSource {
    /// Target collection view (`@property (readwrite, weak) NSCollectionView *collectionView`).
    pub collection_view: Option<NsCollectionView>,
    /// Reuse identifier (`@property (readwrite, copy) NSUserInterfaceItemIdentifier collectionViewItemIdentifier`).
    pub collection_view_item_identifier: NsUserInterfaceItemIdentifier,
    /// Descriptor specifying which home-library group is displayed
    /// (`@property (readwrite, assign, nonatomic) VLCLibraryMediaCollectionViewGroupDescriptor *groupDescriptor`).
    pub group_descriptor: Option<VlcLibraryMediaCollectionViewGroupDescriptor>,
    /// Parent grid container cell (`@property (readwrite, assign) VLCLibraryHomeViewVideoGridContainerView *parentCell`).
    pub parent_cell: Option<VlcLibraryHomeViewVideoGridContainerView>,

    collection_array: Vec<VlcMediaLibraryMediaItem>,
    model_buckets: HashMap<VlcMediaLibraryParentGroupType, Vec<VlcMediaLibraryMediaItem>>,
    reload_generation: usize,
    pending_media_changes: Option<HashMap<i64, PendingMediaChange>>,
    posted_notifications: Vec<&'static str>,
}

impl Default for VlcLibraryHomeViewMediaContainerViewDataSource {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewMediaContainerViewDataSource {
    /// Creates a new data source with default item identifier and empty collections.
    pub fn new() -> Self {
        Self {
            collection_view: None,
            collection_view_item_identifier: VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER
                .to_string(),
            group_descriptor: None,
            parent_cell: None,
            collection_array: Vec::new(),
            model_buckets: HashMap::new(),
            reload_generation: 0,
            pending_media_changes: None,
            posted_notifications: Vec::new(),
        }
    }

    /// Configures the attached collection view (`- (void)setup`).
    ///
    /// Attaches this data source to `collection_view` and registers both the
    /// collection item identifier and the media item supplementary detail view.
    pub fn setup(&mut self) -> VlcResult<()> {
        let collection_view = self.collection_view.as_mut().ok_or_else(|| {
            VlcError::InvalidArg("collection_view must be set before setup()".to_string())
        })?;

        collection_view.is_data_source_attached = true;
        collection_view.register_item_identifier(self.collection_view_item_identifier.clone());
        collection_view.register_supplementary_view(
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
        );
        Ok(())
    }

    /// Sets the group descriptor and triggers a reload when valid, matching
    /// `- (void)setGroupDescriptor:`.
    pub fn set_group_descriptor(
        &mut self,
        group_descriptor: VlcLibraryMediaCollectionViewGroupDescriptor,
    ) -> VlcResult<()> {
        self.group_descriptor = Some(group_descriptor);
        self.reload_data()
    }

    /// Populates the backing model items for a specific parent group type.
    pub fn set_model_items_for_group(
        &mut self,
        group: VlcMediaLibraryParentGroupType,
        items: Vec<VlcMediaLibraryMediaItem>,
    ) {
        self.model_buckets.insert(group, items);
    }

    /// Returns a slice of the currently displayed media items.
    pub fn collection_array(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.collection_array
    }

    /// Returns all notification names posted during the lifetime of this data source.
    pub fn posted_notifications(&self) -> &[&'static str] {
        &self.posted_notifications
    }

    /// Clears recorded notification history (useful between test/dispatch cycles).
    pub fn clear_posted_notifications(&mut self) {
        self.posted_notifications.clear();
    }

    /// Finds the index of a media item in the displayed collection by `library_id`.
    pub fn index_of_media_item_in_collection(&self, library_id: i64) -> Option<usize> {
        self.collection_array
            .iter()
            .position(|item| item.library_id == library_id)
    }

    /// Begins a staged reload pass, returning the generation token.
    pub fn begin_staged_reload(&mut self) -> VlcResult<usize> {
        if self.collection_view.is_none() || self.group_descriptor.is_none() {
            return Err(VlcError::InvalidArg(
                "collection_view and group_descriptor must be set before reload_data()".to_string(),
            ));
        }
        self.reload_generation = self.reload_generation.saturating_add(1);
        self.pending_media_changes = Some(HashMap::new());
        Ok(self.reload_generation)
    }

    /// Completes a staged reload pass for `generation`, merging any pending updates
    /// or deletions that arrived while the snapshot was being prepared.
    pub fn finish_staged_reload(
        &mut self,
        generation: usize,
        snapshot: Vec<VlcMediaLibraryMediaItem>,
    ) -> VlcResult<bool> {
        if generation != self.reload_generation {
            return Ok(false);
        }

        let pending = self.pending_media_changes.take().unwrap_or_default();
        let mut updated_items = Vec::with_capacity(snapshot.len());
        for item in snapshot {
            match pending.get(&item.library_id) {
                Some(PendingMediaChange::Deleted) => continue,
                Some(PendingMediaChange::Updated(replacement)) => {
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
        Ok(true)
    }

    /// Reloads data for a single updated media item and notifies observers.
    pub fn reload_data_for_media_item(&mut self, media_item: VlcMediaLibraryMediaItem) {
        if let Some(pending) = self.pending_media_changes.as_mut() {
            pending.insert(
                media_item.library_id,
                PendingMediaChange::Updated(media_item.clone()),
            );
        }

        let Some(idx) = self.index_of_media_item_in_collection(media_item.library_id) else {
            return;
        };

        self.collection_array[idx] = media_item;
        if let Some(cv) = self.collection_view.as_mut() {
            cv.reload_items_at_index_paths(&[NsIndexPath::for_item_in_section(idx, 0)]);
        }
        self.notify_displayed_collection_changed();
    }

    /// Removes a deleted media item from the displayed collection and notifies observers.
    pub fn delete_data_for_media_item(&mut self, library_id: i64) {
        if let Some(pending) = self.pending_media_changes.as_mut() {
            pending.insert(library_id, PendingMediaChange::Deleted);
        }

        let Some(idx) = self.index_of_media_item_in_collection(library_id) else {
            return;
        };

        self.collection_array.remove(idx);
        if let Some(cv) = self.collection_view.as_mut() {
            cv.delete_items_at_index_paths(&[NsIndexPath::for_item_in_section(idx, 0)]);
        }
        self.notify_displayed_collection_changed();
    }

    /// Reloads data (`- (void)reloadData`) synchronously from the configured group's bucket.
    pub fn reload_data(&mut self) -> VlcResult<()> {
        let group = self
            .group_descriptor
            .ok_or_else(|| VlcError::InvalidArg("group_descriptor is not set".to_string()))?
            .group;

        let snapshot = match group {
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos
            | VlcMediaLibraryParentGroupType::RecentlyAddedAudios
            | VlcMediaLibraryParentGroupType::VideoLibrary
            | VlcMediaLibraryParentGroupType::RecentVideos => self
                .model_buckets
                .get(&group)
                .cloned()
                .unwrap_or_default(),
            VlcMediaLibraryParentGroupType::Unknown
            | VlcMediaLibraryParentGroupType::AudioLibrary => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported home view media container group: {group:?}"
                )));
            }
        };

        let generation = self.begin_staged_reload()?;
        let _ = self.finish_staged_reload(generation, snapshot)?;
        Ok(())
    }

    fn notify_displayed_collection_changed(&mut self) {
        self.posted_notifications.push(
            VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
        );
    }
}

impl VlcLibraryCollectionViewDataSource for VlcLibraryHomeViewMediaContainerViewDataSource {
    fn supplementary_detail_view_kind(&self) -> &'static str {
        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
    }

    fn number_of_sections(&self) -> usize {
        1
    }

    fn number_of_items_in_section(&self, section: usize) -> usize {
        if section != 0 {
            return 0;
        }
        self.collection_array.len()
    }

    fn library_item_at_index_path(
        &self,
        index_path: NsIndexPath,
    ) -> Option<&VlcMediaLibraryMediaItem> {
        if index_path.section != 0 {
            return None;
        }
        self.collection_array.get(index_path.item)
    }

    fn index_path_for_library_item(
        &self,
        library_item: &VlcMediaLibraryMediaItem,
    ) -> Option<NsIndexPath> {
        self.index_of_media_item_in_collection(library_item.library_id)
            .map(|idx| NsIndexPath::for_item_in_section(idx, 0))
    }

    fn represented_items_at_index_paths(
        &self,
        index_paths: &HashSet<NsIndexPath>,
    ) -> Vec<VlcLibraryRepresentedItem> {
        let parent_type = self
            .group_descriptor
            .map(|d| d.group)
            .unwrap_or(VlcMediaLibraryParentGroupType::Unknown);

        let mut sorted_paths: Vec<NsIndexPath> = index_paths.iter().copied().collect();
        sorted_paths.sort();

        sorted_paths
            .into_iter()
            .filter_map(|path| {
                self.library_item_at_index_path(path)
                    .cloned()
                    .map(|item| VlcLibraryRepresentedItem::new(item, parent_type))
            })
            .collect()
    }

    fn reload_data(&mut self) -> VlcResult<()> {
        VlcLibraryHomeViewMediaContainerViewDataSource::reload_data(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_notification_constant_and_defaults() {
        assert_eq!(
            VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
            "VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification"
        );

        let ds = VlcLibraryHomeViewMediaContainerViewDataSource::new();
        assert!(ds.collection_view.is_none());
        assert!(ds.group_descriptor.is_none());
        assert!(ds.parent_cell.is_none());
        assert_eq!(
            ds.collection_view_item_identifier,
            VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER
        );
        assert_eq!(ds.number_of_sections(), 1);
        assert_eq!(ds.number_of_items_in_section(0), 0);
        assert_eq!(
            ds.supplementary_detail_view_kind(),
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );
    }

    #[test]
    fn test_setup_requires_collection_view_and_registers_views() {
        let mut ds = VlcLibraryHomeViewMediaContainerViewDataSource::new();
        assert!(matches!(ds.setup(), Err(VlcError::InvalidArg(_))));

        ds.collection_view = Some(NsCollectionView::new());
        ds.collection_view_item_identifier = "CustomMediaCell".to_string();
        ds.parent_cell = Some(VlcLibraryHomeViewVideoGridContainerView::new("VideoGrid"));
        ds.setup().expect("setup should succeed with collection_view");

        let cv = ds.collection_view.as_ref().expect("collection_view present");
        assert!(cv.is_data_source_attached);
        assert_eq!(
            cv.registered_item_identifiers,
            vec!["CustomMediaCell".to_string()]
        );
        assert_eq!(
            cv.registered_supplementary_views,
            vec![(
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND.to_string(),
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND.to_string(),
            )]
        );
    }

    #[test]
    fn test_reload_data_and_group_descriptor_filtering() {
        let mut ds = VlcLibraryHomeViewMediaContainerViewDataSource::new();
        ds.collection_view = Some(NsCollectionView::new());
        ds.setup().expect("setup");

        let mut clip_a = VlcMediaLibraryMediaItem::new(101, "Clip A");
        clip_a.duration = vlc_tick_from_sec(12);
        let clip_b = VlcMediaLibraryMediaItem::new(102, "Clip B");

        ds.set_model_items_for_group(
            VlcMediaLibraryParentGroupType::VideoLibrary,
            vec![clip_a.clone(), clip_b.clone()],
        );

        ds.set_group_descriptor(VlcLibraryMediaCollectionViewGroupDescriptor::new(
            VlcMediaLibraryParentGroupType::VideoLibrary,
        ))
        .expect("reload should succeed");

        assert_eq!(ds.number_of_items_in_section(0), 2);
        assert_eq!(ds.number_of_items_in_section(1), 0);
        assert_eq!(
            ds.collection_view.as_ref().map(|c| c.reload_count),
            Some(1)
        );
        assert_eq!(
            ds.posted_notifications(),
            &[VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION]
        );

        let paths: HashSet<NsIndexPath> = [
            NsIndexPath::for_item_in_section(1, 0),
            NsIndexPath::for_item_in_section(0, 0),
        ]
        .into_iter()
        .collect();
        let represented = ds.represented_items_at_index_paths(&paths);
        assert_eq!(represented.len(), 2);
        assert_eq!(represented[0].item.library_id, 101);
        assert_eq!(
            represented[0].parent_type,
            VlcMediaLibraryParentGroupType::VideoLibrary
        );
        assert_eq!(represented[1].item.library_id, 102);

        // Unsupported group returns Unsupported error.
        let err = ds
            .set_group_descriptor(VlcLibraryMediaCollectionViewGroupDescriptor::new(
                VlcMediaLibraryParentGroupType::Unknown,
            ))
            .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn test_staged_reload_merges_pending_updates_and_deletions() {
        let mut ds = VlcLibraryHomeViewMediaContainerViewDataSource::new();
        ds.collection_view = Some(NsCollectionView::new());
        ds.group_descriptor = Some(VlcLibraryMediaCollectionViewGroupDescriptor::new(
            VlcMediaLibraryParentGroupType::RecentVideos,
        ));
        ds.setup().expect("setup");

        let item1 = VlcMediaLibraryMediaItem::new(1, "First");
        let item2 = VlcMediaLibraryMediaItem::new(2, "Second");
        let item3 = VlcMediaLibraryMediaItem::new(3, "Third");

        let gen1 = ds.begin_staged_reload().expect("begin gen1");
        let mut updated_item2 = item2.clone();
        updated_item2.title = "Second (Updated)".to_string();
        ds.reload_data_for_media_item(updated_item2.clone());
        ds.delete_data_for_media_item(1);

        let applied = ds
            .finish_staged_reload(gen1, vec![item1.clone(), item2, item3.clone()])
            .expect("finish gen1");
        assert!(applied);
        assert_eq!(ds.collection_array(), &[updated_item2.clone(), item3.clone()]);

        // Stale generation should be ignored.
        let stale = ds
            .finish_staged_reload(gen1.saturating_sub(1), vec![item1])
            .expect("stale check");
        assert!(!stale);

        assert_eq!(
            ds.index_path_for_library_item(&item3),
            Some(NsIndexPath::for_item_in_section(1, 0))
        );
        assert_eq!(
            ds.library_item_at_index_path(NsIndexPath::for_item_in_section(0, 0)),
            Some(&updated_item2)
        );
    }
}
