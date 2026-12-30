//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryAbstractGroupingDataSource.m`
//! (and its companion header `VLCLibraryAbstractGroupingDataSource.h`) from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryAbstractGroupingDataSource.m`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! This module implements the abstract grouping data source logic for macOS media library
//! master/detail table views and collection views, including incremental snapshot diffing,
//! selection preservation across reloads/deletions, pasteboard item creation, and header updates.

use std::sync::Arc;

use crate::prelude::*;

/// Collection view item reuse identifier (`VLCLibraryCollectionViewItemIdentifier`).
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCollectionViewItemIdentifier";

/// Sentinel library item ID indicating no selection or invalid item (`-1`).
pub const INVALID_LIBRARY_ID: i64 = -1;

/// Default single section index used by grouping collection views (`0`).
pub const DEFAULT_COLLECTION_SECTION: usize = 0;

/// Parent group category for represented media library items (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    /// Unknown or uninitialized parent group (`VLCMediaLibraryParentGroupTypeUnknown`).
    #[default]
    Unknown,
    /// Concrete parent group category identified by its upstream discriminant.
    Group(u32),
}

/// Collection view section aspect ratio policy (`VLCLibraryCollectionViewItemAspectRatio`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    /// Default collection view item aspect ratio (`VLCLibraryCollectionViewItemAspectRatioDefaultItem`).
    #[default]
    DefaultItem,
    /// Custom aspect ratio variant.
    Custom(u32),
}

/// Zero-based collection view index path (`NSIndexPath` item/section pair).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    /// Creates an `IndexPath` for `item` in `section` (`+[NSIndexPath indexPathForItem:inSection:]`).
    pub const fn for_item_in_section(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Abstract media library item interface (`VLCMediaLibraryItemProtocol`).
pub trait MediaLibraryItem: std::fmt::Debug + Send + Sync {
    /// Unique persistent media library identifier (`libraryID`).
    fn library_id(&self) -> i64;

    /// Primary display title (`displayString`).
    fn display_string(&self) -> &str;

    /// Secondary detail subtitle (`primaryDetailString`).
    fn primary_detail_string(&self) -> &str;

    /// Runtime class/type tag used to check class homogeneity (`isKindOfClass:`).
    fn type_tag(&self) -> &str;

    /// Child media items displayed in the detail table view (`mediaItems`).
    fn media_items(&self) -> &[Arc<dyn MediaLibraryItem>];
}

/// Concrete media library item implementation suitable for grouping data sources.
#[derive(Debug, Clone)]
pub struct BasicMediaLibraryItem {
    pub library_id: i64,
    pub display_string: String,
    pub primary_detail_string: String,
    pub type_tag: String,
    pub media_items: Vec<Arc<dyn MediaLibraryItem>>,
}

impl BasicMediaLibraryItem {
    /// Creates a new `BasicMediaLibraryItem` with no child media items.
    pub fn new(
        library_id: i64,
        display_string: impl Into<String>,
        primary_detail_string: impl Into<String>,
        type_tag: impl Into<String>,
    ) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            primary_detail_string: primary_detail_string.into(),
            type_tag: type_tag.into(),
            media_items: Vec::new(),
        }
    }

    /// Attaches child media items (`mediaItems`) to this group item.
    pub fn with_media_items(mut self, media_items: Vec<Arc<dyn MediaLibraryItem>>) -> Self {
        self.media_items = media_items;
        self
    }
}

impl MediaLibraryItem for BasicMediaLibraryItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn primary_detail_string(&self) -> &str {
        &self.primary_detail_string
    }

    fn type_tag(&self) -> &str {
        &self.type_tag
    }

    fn media_items(&self) -> &[Arc<dyn MediaLibraryItem>] {
        &self.media_items
    }
}

/// Lightweight handle representing a `VLCLibraryModel` instance for identity comparison.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VlcLibraryModel {
    pub model_id: u64,
    pub name: String,
}

impl VlcLibraryModel {
    /// Creates a new `VlcLibraryModel` handle.
    pub fn new(model_id: u64, name: impl Into<String>) -> Self {
        Self {
            model_id,
            name: name.into(),
        }
    }
}

/// Represented item pairing a media library item with its parent group type (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone)]
pub struct VlcLibraryRepresentedItem {
    pub item: Arc<dyn MediaLibraryItem>,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    /// Initializes a represented item (`-[VLCLibraryRepresentedItem initWithItem:parentType:]`).
    pub fn new(
        item: Arc<dyn MediaLibraryItem>,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self { item, parent_type }
    }
}

/// Collection view item returned by `item_for_represented_object_at_index_path` (`VLCLibraryCollectionViewItem`).
#[derive(Debug, Clone)]
pub struct VlcLibraryCollectionViewItem {
    pub identifier: String,
    pub index_path: IndexPath,
    pub represented_item: Option<VlcLibraryRepresentedItem>,
}

/// Drag-and-drop pasteboard representation of a media library item (`NSPasteboardItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasteboardItem {
    pub library_id: i64,
    pub display_string: String,
    pub primary_detail_string: String,
    pub type_tag: String,
}

impl PasteboardItem {
    /// Creates a pasteboard item from a media library item (`+[NSPasteboardItem pasteboardItemWithLibraryItem:]`).
    pub fn from_library_item(item: &dyn MediaLibraryItem) -> Self {
        Self {
            library_id: item.library_id(),
            display_string: item.display_string().to_owned(),
            primary_detail_string: item.primary_detail_string().to_owned(),
            type_tag: item.type_tag().to_owned(),
        }
    }
}

/// Table view state tracking identity, selection, and reload events (`NSTableView`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableViewState {
    pub id: u64,
    pub selected_row: Option<usize>,
    pub extending_selection: bool,
    pub reload_count: usize,
}

impl TableViewState {
    /// Creates a new `TableViewState` with the given unique view ID and no selection.
    pub const fn new(id: u64) -> Self {
        Self {
            id,
            selected_row: None,
            extending_selection: false,
            reload_count: 0,
        }
    }

    /// Triggers a table reload (`-[NSTableView reloadData]`).
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    /// Selects a single row index (`-[NSTableView selectRowIndexes:byExtendingSelection:]`).
    pub fn select_row(&mut self, row: usize, extend: bool) {
        self.selected_row = Some(row);
        self.extending_selection = extend;
    }

    /// Clears the current row selection.
    pub fn clear_selection(&mut self) {
        self.selected_row = None;
        self.extending_selection = false;
    }
}

/// Batch update operation recorded on `NSCollectionView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollectionBatchUpdate {
    DeleteItems(Vec<IndexPath>),
    ReloadItems(Vec<IndexPath>),
}

/// Collection view and flow layout state (`NSCollectionView` + `VLCLibraryCollectionViewFlowLayout`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionViewState {
    pub id: u64,
    pub layout_reset_count: usize,
    pub reload_count: usize,
    pub batch_updates: Vec<CollectionBatchUpdate>,
}

impl CollectionViewState {
    /// Creates a new `CollectionViewState` with the given unique view ID.
    pub const fn new(id: u64) -> Self {
        Self {
            id,
            layout_reset_count: 0,
            reload_count: 0,
            batch_updates: Vec::new(),
        }
    }

    /// Resets the flow layout (`-[VLCLibraryCollectionViewFlowLayout resetLayout]`).
    pub fn reset_layout(&mut self) {
        self.layout_reset_count += 1;
    }

    /// Reloads all collection view items (`-[NSCollectionView reloadData]`).
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    /// Records a batch deletion (`-[NSCollectionView deleteItemsAtIndexPaths:]`).
    pub fn perform_batch_delete(&mut self, index_paths: Vec<IndexPath>) {
        self.batch_updates
            .push(CollectionBatchUpdate::DeleteItems(index_paths));
    }

    /// Records a batch item reload (`-[NSCollectionView reloadItemsAtIndexPaths:]`).
    pub fn perform_batch_reload(&mut self, index_paths: Vec<IndexPath>) {
        self.batch_updates
            .push(CollectionBatchUpdate::ReloadItems(index_paths));
    }
}

/// Snapshot of a header update dispatched to `VLCLibraryGroupHeaderDelegate`.
#[derive(Debug, Clone)]
pub struct HeaderUpdateRecord {
    pub detail_table_id: u64,
    pub represented_item: Option<VlcLibraryRepresentedItem>,
    pub fallback_title: Option<String>,
    pub fallback_detail: Option<String>,
}

/// Delegate notified when the detail table header needs to reflect the master selection (`VLCLibraryGroupHeaderDelegate`).
pub trait LibraryGroupHeaderDelegate: Send + Sync {
    /// Updates the detail table header for the current master table selection.
    fn update_header_for_table_view(
        &mut self,
        detail_table_id: u64,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: Option<&str>,
        fallback_detail: Option<&str>,
    );
}

/// Recording header delegate useful for UI inspection and testing.
#[derive(Debug, Default, Clone)]
pub struct RecordingHeaderDelegate {
    pub updates: Vec<HeaderUpdateRecord>,
}

impl LibraryGroupHeaderDelegate for RecordingHeaderDelegate {
    fn update_header_for_table_view(
        &mut self,
        detail_table_id: u64,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: Option<&str>,
        fallback_detail: Option<&str>,
    ) {
        self.updates.push(HeaderUpdateRecord {
            detail_table_id,
            represented_item,
            fallback_title: fallback_title.map(str::to_owned),
            fallback_detail: fallback_detail.map(str::to_owned),
        });
    }
}

/// Subclass override contract for `VLCLibraryAbstractGroupingDataSource`.
pub trait GroupingDataSourceBackend {
    /// Returns the uncached source backing array (`-sourceBackingArray`).
    ///
    /// Base class behavior throws `doesNotRecognizeSelector:` (`VlcError::Unsupported`).
    fn source_backing_array(
        &self,
        _library_model: Option<&VlcLibraryModel>,
    ) -> VlcResult<Vec<Arc<dyn MediaLibraryItem>>> {
        Err(VlcError::Unsupported(
            "sourceBackingArray must be overridden by subclass".to_owned(),
        ))
    }

    /// Returns the parent group type (`-currentParentType`).
    ///
    /// Base class behavior throws `doesNotRecognizeSelector:` and falls back to `Unknown`.
    fn current_parent_type(&self) -> VlcResult<VlcMediaLibraryParentGroupType> {
        Err(VlcError::Unsupported(
            "currentParentType must be overridden by subclass".to_owned(),
        ))
    }
}

/// Default abstract backend mirroring calling `VLCLibraryAbstractGroupingDataSource` without subclass overrides.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnimplementedGroupingBackend;

impl GroupingDataSourceBackend for UnimplementedGroupingBackend {}

/// Outcome reported by `apply_snapshot_for_changed_item_id`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotApplyOutcome {
    /// Incremental single-item deletion was applied to the collection view.
    DeletedItemAtIndexPath(IndexPath),
    /// Incremental single-item reload was applied to the collection view.
    ReloadedItemAtIndexPath(IndexPath),
    /// Structural change could not be applied incrementally; full view reload was performed.
    FullReload,
}

/// Pure-Rust port of `VLCLibraryAbstractGroupingDataSource`.
///
/// Manages an immutable snapshot of media library grouping items (`backing_array_snapshot`),
/// coordinates master/detail `NSTableView`s and an `NSCollectionView`, and performs incremental
/// batch updates when single items are modified or deleted.
pub struct VlcLibraryAbstractGroupingDataSource<B: GroupingDataSourceBackend = UnimplementedGroupingBackend>
{
    backend: B,
    backing_array_snapshot: Vec<Arc<dyn MediaLibraryItem>>,
    pub library_model: Option<VlcLibraryModel>,
    pub collection_view: CollectionViewState,
    pub master_table_view: TableViewState,
    pub detail_table_view: TableViewState,
    pub header_delegate: Option<Box<dyn LibraryGroupHeaderDelegate>>,
}

impl<B: GroupingDataSourceBackend> VlcLibraryAbstractGroupingDataSource<B> {
    /// Creates a new grouping data source backed by `backend` with default view IDs (`1`, `2`, `3`).
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            backing_array_snapshot: Vec::new(),
            library_model: None,
            collection_view: CollectionViewState::new(1),
            master_table_view: TableViewState::new(2),
            detail_table_view: TableViewState::new(3),
            header_delegate: None,
        }
    }

    /// Returns a reference to the backing backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the backing backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    // -------------------------------------------------------------------------
    // Override points
    // -------------------------------------------------------------------------

    /// Returns the current cached backing array snapshot (`-backingArray`).
    pub fn backing_array(&self) -> &[Arc<dyn MediaLibraryItem>] {
        &self.backing_array_snapshot
    }

    /// Queries the subclass override for the fresh backing array (`-sourceBackingArray`).
    pub fn source_backing_array(&self) -> VlcResult<Vec<Arc<dyn MediaLibraryItem>>> {
        self.backend
            .source_backing_array(self.library_model.as_ref())
    }

    /// Queries the subclass override for the current parent group type (`-currentParentType`).
    pub fn current_parent_type(&self) -> VlcResult<VlcMediaLibraryParentGroupType> {
        self.backend.current_parent_type()
    }

    // -------------------------------------------------------------------------
    // Shared entry points
    // -------------------------------------------------------------------------

    /// Reloads the snapshot from `source_backing_array` and refreshes all bound views (`-reloadData`).
    pub fn reload_data(&mut self) -> VlcResult<()> {
        self.backing_array_snapshot = self.source_backing_array()?;
        self.collection_view.reset_layout();
        self.master_table_view.reload_data();
        self.detail_table_view.reload_data();
        self.collection_view.reload_data();
        self.update_header_in_table_view(
            self.detail_table_view.id,
            self.master_table_view.id,
        );
        Ok(())
    }

    /// Sets the library model; triggers `reload_data` only if the model changed (`-setLibraryModel:`).
    ///
    /// Returns `Ok(true)` if the model changed and views were reloaded, or `Ok(false)` if unchanged.
    pub fn set_library_model(
        &mut self,
        library_model: Option<VlcLibraryModel>,
    ) -> VlcResult<bool> {
        if self.library_model == library_model {
            return Ok(false);
        }
        self.library_model = library_model;
        self.reload_data()?;
        Ok(true)
    }

    /// Applies an incremental snapshot update for a changed or deleted item ID (`-applySnapshotForChangedItemID:isDeletion:`).
    pub fn apply_snapshot_for_changed_item_id(
        &mut self,
        library_id: i64,
        is_deletion: bool,
    ) -> VlcResult<SnapshotApplyOutcome> {
        let old_snapshot = self.backing_array_snapshot.clone();
        let new_snapshot = self.source_backing_array()?;
        let selected_row = self.master_table_view.selected_row;
        let selected_item_id = selected_row
            .and_then(|row| old_snapshot.get(row))
            .map(|item| item.library_id())
            .unwrap_or(INVALID_LIBRARY_ID);

        let old_ids = Self::backing_array_ids_for_snapshot(&old_snapshot);
        let new_ids = Self::backing_array_ids_for_snapshot(&new_snapshot);
        let old_index = old_ids.iter().position(|&id| id == library_id);
        let new_index = new_ids.iter().position(|&id| id == library_id);

        if is_deletion {
            let can_delete_item = old_index.is_some()
                && new_index.is_none()
                && old_snapshot.len() == new_snapshot.len().saturating_add(1)
                && Self::new_ids_equal_old_ids_without_id(
                    &new_ids,
                    &old_ids,
                    Some(library_id),
                );

            let Some(deleted_idx) = old_index.filter(|_| can_delete_item) else {
                self.reload_views_with_snapshot(
                    new_snapshot,
                    selected_row,
                    selected_item_id,
                );
                return Ok(SnapshotApplyOutcome::FullReload);
            };

            self.backing_array_snapshot = new_snapshot;
            self.collection_view.reset_layout();
            let index_path =
                IndexPath::for_item_in_section(deleted_idx, DEFAULT_COLLECTION_SECTION);
            self.collection_view.perform_batch_delete(vec![index_path]);
            self.reload_table_views_preserving_selection_item_id(
                selected_item_id,
                selected_row,
            );
            return Ok(SnapshotApplyOutcome::DeletedItemAtIndexPath(index_path));
        }

        let can_reload_item = old_index.is_some()
            && new_index.is_some()
            && old_index == new_index
            && old_ids == new_ids;

        let Some(reloaded_idx) = new_index.filter(|_| can_reload_item) else {
            self.reload_views_with_snapshot(new_snapshot, selected_row, selected_item_id);
            return Ok(SnapshotApplyOutcome::FullReload);
        };

        self.backing_array_snapshot = new_snapshot;
        let index_path =
            IndexPath::for_item_in_section(reloaded_idx, DEFAULT_COLLECTION_SECTION);
        self.collection_view.perform_batch_reload(vec![index_path]);
        self.reload_table_views_preserving_selection_item_id(
            selected_item_id,
            selected_row,
        );
        Ok(SnapshotApplyOutcome::ReloadedItemAtIndexPath(index_path))
    }

    // -------------------------------------------------------------------------
    // Utilities
    // -------------------------------------------------------------------------

    /// Returns the index of the first item matching `library_id` in `array` (`-indexOfMediaItem:inArray:`).
    pub fn index_of_media_item(
        library_id: i64,
        array: &[Arc<dyn MediaLibraryItem>],
    ) -> Option<usize> {
        array.iter().position(|item| item.library_id() == library_id)
    }

    /// Returns the row index for `library_item` in `backing_array` (`-rowForLibraryItem:`).
    pub fn row_for_library_item(
        &self,
        library_item: Option<&dyn MediaLibraryItem>,
    ) -> Option<usize> {
        let item = library_item?;
        Self::index_of_media_item(item.library_id(), self.backing_array())
    }

    /// Returns the row index for `library_id` in `backing_array` (`-rowForLibraryItemID:`).
    pub fn row_for_library_item_id(&self, library_id: i64) -> Option<usize> {
        Self::index_of_media_item(library_id, self.backing_array())
    }

    // -------------------------------------------------------------------------
    // Table view data source and delegation
    // -------------------------------------------------------------------------

    /// Returns the row count for `table_id` (`-numberOfRowsInTableView:`).
    pub fn number_of_rows_in_table_view(&self, table_id: u64) -> usize {
        if table_id == self.master_table_view.id {
            return self.backing_array().len();
        }

        let backing_items_count = self.backing_array().len();
        if table_id == self.detail_table_view.id && backing_items_count > 0 {
            if let Some(selected_master_row) = self.master_table_view.selected_row {
                if selected_master_row < backing_items_count {
                    return self.backing_array()[selected_master_row]
                        .media_items()
                        .len();
                }
            }
        }

        0
    }

    /// Creates a pasteboard item for `row` in `table_id` (`-tableView:pasteboardWriterForRow:`).
    pub fn pasteboard_writer_for_row(
        &self,
        table_id: u64,
        row: usize,
    ) -> Option<PasteboardItem> {
        let library_item = self.library_item_at_row(row, table_id)?;
        Some(PasteboardItem::from_library_item(library_item.as_ref()))
    }

    /// Returns the library item at `row` for `table_id` (`-libraryItemAtRow:forTableView:`).
    pub fn library_item_at_row(
        &self,
        row: usize,
        table_id: u64,
    ) -> Option<Arc<dyn MediaLibraryItem>> {
        if table_id == self.master_table_view.id {
            return self.backing_array().get(row).cloned();
        }

        if table_id == self.detail_table_view.id {
            if let Some(selected_master_row) = self.master_table_view.selected_row {
                if let Some(item) = self.backing_array().get(selected_master_row) {
                    return item.media_items().get(row).cloned();
                }
            }
        }

        None
    }

    /// Updates the detail table header based on the master table's selection (`-updateHeaderInTableView:forMasterSelection:`).
    pub fn update_header_in_table_view(
        &mut self,
        detail_table_id: u64,
        master_table_id: u64,
    ) {
        if self.header_delegate.is_none() {
            return;
        }

        let selected_row = if master_table_id == self.master_table_view.id {
            self.master_table_view.selected_row
        } else if master_table_id == self.detail_table_view.id {
            self.detail_table_view.selected_row
        } else {
            None
        };

        let mut represented_item: Option<VlcLibraryRepresentedItem> = None;
        let mut fallback_title: Option<String> = None;
        let mut fallback_detail: Option<String> = None;

        if let Some(row) = selected_row {
            if let Some(selected_item) = self.library_item_at_row(row, master_table_id) {
                let parent_type = self.current_parent_type().unwrap_or_default();
                fallback_title = Some(selected_item.display_string().to_owned());
                fallback_detail = Some(selected_item.primary_detail_string().to_owned());
                represented_item =
                    Some(VlcLibraryRepresentedItem::new(selected_item, parent_type));
            }
        }

        if let Some(delegate) = self.header_delegate.as_mut() {
            delegate.update_header_for_table_view(
                detail_table_id,
                represented_item,
                fallback_title.as_deref(),
                fallback_detail.as_deref(),
            );
        }
    }

    // -------------------------------------------------------------------------
    // Collection view data source and delegation
    // -------------------------------------------------------------------------

    /// Returns the number of collection view sections (`1`) (`-numberOfSectionsInCollectionView:`).
    pub const fn number_of_sections_in_collection_view(&self) -> usize {
        1
    }

    /// Returns the number of items in `section` (`-collectionView:numberOfItemsInSection:`).
    pub fn collection_view_number_of_items_in_section(&self, _section: usize) -> usize {
        self.backing_array().len()
    }

    /// Returns the aspect ratio policy for `section` (`-collectionView:aspectRatioForSection:`).
    pub const fn collection_view_aspect_ratio_for_section(
        &self,
        _section: usize,
    ) -> VlcLibraryCollectionViewItemAspectRatio {
        VlcLibraryCollectionViewItemAspectRatio::DefaultItem
    }

    /// Builds a collection view item for `index_path` (`-collectionView:itemForRepresentedObjectAtIndexPath:`).
    pub fn collection_view_item_for_represented_object_at_index_path(
        &self,
        index_path: IndexPath,
    ) -> VlcLibraryCollectionViewItem {
        let parent_type = self.current_parent_type().unwrap_or_default();
        let represented_item = self
            .library_item_at_index_path(index_path)
            .map(|item| VlcLibraryRepresentedItem::new(item, parent_type));
        VlcLibraryCollectionViewItem {
            identifier: VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER.to_owned(),
            index_path,
            represented_item,
        }
    }

    /// Returns the library item at `index_path` (`-libraryItemAtIndexPath:forCollectionView:`).
    pub fn library_item_at_index_path(
        &self,
        index_path: IndexPath,
    ) -> Option<Arc<dyn MediaLibraryItem>> {
        let items = self.backing_array();
        if index_path.section != DEFAULT_COLLECTION_SECTION || index_path.item >= items.len() {
            return None;
        }
        Some(Arc::clone(&items[index_path.item]))
    }

    /// Returns the index path for `library_item` if it matches the backing array's item type (`-indexPathForLibraryItem:`).
    pub fn index_path_for_library_item(
        &self,
        library_item: &dyn MediaLibraryItem,
    ) -> Option<IndexPath> {
        let first_item = self.backing_array().first()?;
        if library_item.type_tag() != first_item.type_tag() {
            return None;
        }

        let item_index = self.row_for_library_item(Some(library_item))?;
        Some(IndexPath::for_item_in_section(
            item_index,
            DEFAULT_COLLECTION_SECTION,
        ))
    }

    /// Returns represented items for all valid `index_paths` (`-representedItemsAtIndexPaths:forCollectionView:`).
    pub fn represented_items_at_index_paths(
        &self,
        index_paths: &[IndexPath],
    ) -> Vec<VlcLibraryRepresentedItem> {
        let parent_type = self.current_parent_type().unwrap_or_default();
        let mut represented_items = Vec::with_capacity(index_paths.len());

        for &index_path in index_paths {
            let Some(library_item) = self.library_item_at_index_path(index_path) else {
                continue;
            };
            represented_items.push(VlcLibraryRepresentedItem::new(library_item, parent_type));
        }

        represented_items
    }

    /// Returns the supplementary detail view kind if any (`-supplementaryDetailViewKind`).
    pub const fn supplementary_detail_view_kind(&self) -> Option<&'static str> {
        None
    }

    // -------------------------------------------------------------------------
    // Snapshot helpers
    // -------------------------------------------------------------------------

    /// Extracts ordered `libraryID` values from `snapshot` (`-backingArrayIDsForSnapshot:`).
    pub fn backing_array_ids_for_snapshot(snapshot: &[Arc<dyn MediaLibraryItem>]) -> Vec<i64> {
        snapshot.iter().map(|item| item.library_id()).collect()
    }

    /// Returns `true` if `old_ids` with `removed_id` omitted equals `new_ids` (`-newIDs:equalOldIDs:withoutID:`).
    pub fn new_ids_equal_old_ids_without_id(
        new_ids: &[i64],
        old_ids: &[i64],
        removed_id: Option<i64>,
    ) -> bool {
        let mut filtered_old_ids = Vec::with_capacity(old_ids.len());
        for &item_id in old_ids {
            if let Some(target_id) = removed_id {
                if item_id == target_id {
                    continue;
                }
            }
            filtered_old_ids.push(item_id);
        }
        filtered_old_ids == new_ids
    }

    /// Replaces the snapshot and performs a full reload across collection and table views (`-reloadViewsWithSnapshot:preservingSelectionRow:selectedItemID:`).
    pub fn reload_views_with_snapshot(
        &mut self,
        snapshot: Vec<Arc<dyn MediaLibraryItem>>,
        selected_row: Option<usize>,
        selected_item_id: i64,
    ) {
        self.backing_array_snapshot = snapshot;
        self.collection_view.reset_layout();
        self.collection_view.reload_data();
        self.reload_table_views_preserving_selection_item_id(selected_item_id, selected_row);
    }

    /// Reloads master and detail table views while restoring selection (`-reloadTableViewsPreservingSelectionItemID:fallbackRow:`).
    pub fn reload_table_views_preserving_selection_item_id(
        &mut self,
        selected_item_id: i64,
        fallback_row: Option<usize>,
    ) {
        self.master_table_view.reload_data();
        self.restore_master_selection_using_item_id(selected_item_id, fallback_row);
        self.detail_table_view.reload_data();
        self.update_header_in_table_view(
            self.detail_table_view.id,
            self.master_table_view.id,
        );
    }

    /// Restores the master table selection by `item_id` or clamped `fallback_row` (`-restoreMasterSelectionUsingItemID:fallbackRow:`).
    pub fn restore_master_selection_using_item_id(
        &mut self,
        item_id: i64,
        fallback_row: Option<usize>,
    ) {
        let mut row_to_select = if item_id != INVALID_LIBRARY_ID {
            self.row_for_library_item_id(item_id)
        } else {
            None
        };

        if row_to_select.is_none() {
            if let Some(fallback) = fallback_row {
                let count = self.backing_array().len();
                if count > 0 {
                    row_to_select = Some(fallback.min(count - 1));
                }
            }
        }

        if let Some(row) = row_to_select {
            self.master_table_view.select_row(row, false);
        } else {
            self.master_table_view.clear_selection();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Debug, Clone)]
    struct MockGroupingBackend {
        parent_type: VlcMediaLibraryParentGroupType,
        items: RefCell<Vec<Arc<dyn MediaLibraryItem>>>,
    }

    impl MockGroupingBackend {
        fn new(
            parent_type: VlcMediaLibraryParentGroupType,
            items: Vec<Arc<dyn MediaLibraryItem>>,
        ) -> Self {
            Self {
                parent_type,
                items: RefCell::new(items),
            }
        }

        fn set_items(&self, items: Vec<Arc<dyn MediaLibraryItem>>) {
            *self.items.borrow_mut() = items;
        }
    }

    impl GroupingDataSourceBackend for MockGroupingBackend {
        fn source_backing_array(
            &self,
            _library_model: Option<&VlcLibraryModel>,
        ) -> VlcResult<Vec<Arc<dyn MediaLibraryItem>>> {
            Ok(self.items.borrow().clone())
        }

        fn current_parent_type(&self) -> VlcResult<VlcMediaLibraryParentGroupType> {
            Ok(self.parent_type)
        }
    }

    fn make_group(id: i64, title: &str, children: &[i64]) -> Arc<dyn MediaLibraryItem> {
        let media_items = children
            .iter()
            .map(|&child_id| {
                Arc::new(BasicMediaLibraryItem::new(
                    child_id,
                    format!("Track {child_id}"),
                    format!("Detail {child_id}"),
                    "VLCMediaLibraryMediaItem",
                )) as Arc<dyn MediaLibraryItem>
            })
            .collect();
        Arc::new(
            BasicMediaLibraryItem::new(id, title, format!("{} tracks", children.len()), "VLCMediaLibraryAlbum")
                .with_media_items(media_items),
        )
    }

    #[test]
    fn abstract_base_rejects_unimplemented_overrides() {
        let mut ds = VlcLibraryAbstractGroupingDataSource::new(UnimplementedGroupingBackend);
        assert!(matches!(ds.source_backing_array(), Err(VlcError::Unsupported(_))));
        assert!(matches!(ds.current_parent_type(), Err(VlcError::Unsupported(_))));
        assert!(matches!(ds.reload_data(), Err(VlcError::Unsupported(_))));
        assert!(ds.backing_array().is_empty());
        assert_eq!(ds.number_of_sections_in_collection_view(), 1);
        assert_eq!(ds.supplementary_detail_view_kind(), None);
        assert_eq!(
            ds.collection_view_aspect_ratio_for_section(0),
            VlcLibraryCollectionViewItemAspectRatio::DefaultItem
        );
    }

    #[test]
    fn incremental_deletion_and_reload_preserve_selection() {
        let backend = MockGroupingBackend::new(
            VlcMediaLibraryParentGroupType::Group(2),
            vec![
                make_group(10, "Album A", &[101, 102]),
                make_group(20, "Album B", &[201]),
                make_group(30, "Album C", &[301, 302, 303]),
            ],
        );
        let mut ds = VlcLibraryAbstractGroupingDataSource::new(backend);
        ds.header_delegate = Some(Box::new(RecordingHeaderDelegate::default()));
        ds.reload_data().expect("initial reload succeeds");
        assert_eq!(ds.collection_view.layout_reset_count, 1);
        assert_eq!(ds.collection_view.reload_count, 1);

        // Select row 2 (Album C, id=30) and verify detail row count and pasteboard.
        ds.master_table_view.select_row(2, false);
        assert_eq!(ds.number_of_rows_in_table_view(ds.master_table_view.id), 3);
        assert_eq!(ds.number_of_rows_in_table_view(ds.detail_table_view.id), 3);
        let pb = ds
            .pasteboard_writer_for_row(ds.detail_table_view.id, 1)
            .expect("detail item exists");
        assert_eq!(pb.library_id, 302);

        // Update Album B (id=20) in place -> incremental reload batch update.
        ds.backend().set_items(vec![
            make_group(10, "Album A", &[101, 102]),
            make_group(20, "Album B Remastered", &[201, 202]),
            make_group(30, "Album C", &[301, 302, 303]),
        ]);
        let outcome = ds
            .apply_snapshot_for_changed_item_id(20, false)
            .expect("incremental reload succeeds");
        assert_eq!(
            outcome,
            SnapshotApplyOutcome::ReloadedItemAtIndexPath(IndexPath::for_item_in_section(1, 0))
        );
        assert_eq!(ds.master_table_view.selected_row, Some(2));

        // Delete Album B (id=20) -> incremental deletion batch update, selection follows Album C to row 1.
        ds.backend().set_items(vec![
            make_group(10, "Album A", &[101, 102]),
            make_group(30, "Album C", &[301, 302, 303]),
        ]);
        let del_outcome = ds
            .apply_snapshot_for_changed_item_id(20, true)
            .expect("incremental deletion succeeds");
        assert_eq!(
            del_outcome,
            SnapshotApplyOutcome::DeletedItemAtIndexPath(IndexPath::for_item_in_section(1, 0))
        );
        assert_eq!(ds.master_table_view.selected_row, Some(1));
        assert_eq!(ds.collection_view.batch_updates.len(), 2);
    }

    #[test]
    fn structural_change_falls_back_to_full_reload_and_clamps_selection() {
        let backend = MockGroupingBackend::new(
            VlcMediaLibraryParentGroupType::Group(1),
            vec![make_group(10, "One", &[1]), make_group(20, "Two", &[2])],
        );
        let mut ds = VlcLibraryAbstractGroupingDataSource::new(backend);
        ds.reload_data().expect("initial reload succeeds");
        ds.master_table_view.select_row(1, false); // id=20

        // Delete both id=20 and id=10 except a new id=99 -> cannot do incremental delete.
        ds.backend().set_items(vec![make_group(99, "Replacement", &[9])]);
        let outcome = ds
            .apply_snapshot_for_changed_item_id(20, true)
            .expect("fallback reload succeeds");
        assert_eq!(outcome, SnapshotApplyOutcome::FullReload);
        // Fallback row 1 clamped to 0.
        assert_eq!(ds.master_table_view.selected_row, Some(0));
        assert_eq!(ds.collection_view.reload_count, 2);

        // Emptying snapshot clears master selection cleanly.
        ds.backend().set_items(Vec::new());
        let empty_outcome = ds
            .apply_snapshot_for_changed_item_id(99, true)
            .expect("empty delete succeeds");
        assert_eq!(
            empty_outcome,
            SnapshotApplyOutcome::DeletedItemAtIndexPath(IndexPath::for_item_in_section(0, 0))
        );
        assert_eq!(ds.master_table_view.selected_row, None);
    }

    #[test]
    fn type_check_and_model_equality_guard() {
        let backend = MockGroupingBackend::new(
            VlcMediaLibraryParentGroupType::Group(4),
            vec![make_group(10, "Album A", &[101])],
        );
        let mut ds = VlcLibraryAbstractGroupingDataSource::new(backend);
        let model = VlcLibraryModel::new(7, "DefaultLibrary");

        assert!(ds.set_library_model(Some(model.clone())).expect("sets model"));
        assert!(!ds.set_library_model(Some(model)).expect("same model is no-op"));
        assert_eq!(ds.collection_view.reload_count, 1);

        let matching_item =
            BasicMediaLibraryItem::new(10, "Album A", "1 tracks", "VLCMediaLibraryAlbum");
        let mismatched_item =
            BasicMediaLibraryItem::new(10, "Track 10", "Detail", "VLCMediaLibraryMediaItem");

        assert_eq!(
            ds.index_path_for_library_item(&matching_item),
            Some(IndexPath::for_item_in_section(0, 0))
        );
        assert_eq!(ds.index_path_for_library_item(&mismatched_item), None);

        let represented = ds.represented_items_at_index_paths(&[
            IndexPath::for_item_in_section(0, 0),
            IndexPath::for_item_in_section(5, 0),
            IndexPath::for_item_in_section(0, 1),
        ]);
        assert_eq!(represented.len(), 1);
        assert_eq!(represented[0].item.library_id(), 10);
        assert_eq!(
            represented[0].parent_type,
            VlcMediaLibraryParentGroupType::Group(4)
        );
    }
}
