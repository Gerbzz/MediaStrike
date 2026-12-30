//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryAbstractGroupingDataSource.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryAbstractGroupingDataSource.h`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing.
//!
//! This module provides pure-Rust equivalents of the Cocoa/AppKit grouping data
//! source interface (`VLCLibraryAbstractGroupingDataSource`), its parent
//! protocols (`VLCLibraryDataSource`, `VLCLibraryTableViewDataSource`,
//! `VLCLibraryMasterDetailViewTableViewDataSource`,
//! `VLCLibraryCollectionViewDataSource`, `VLCLibraryGroupHeaderDelegate`), and
//! the snapshot-diffing / selection-preserving backing state.

use std::collections::BTreeSet;

use crate::prelude::*;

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

/// Collection view item aspect ratio (`VLCLibraryCollectionViewItemAspectRatio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    #[default]
    DefaultItem,
    VideoItem,
}

/// Identifies a section and item index inside a collection view (`NSIndexPath`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct VlcIndexPath {
    pub section: usize,
    pub item: usize,
}

impl VlcIndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Identifies which table view in a master-detail layout is being queried.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcTableViewRole {
    Master,
    Detail,
}

/// Protocol surface for media library items (`VLCMediaLibraryItemProtocol`).
pub trait VlcMediaLibraryItemProtocol {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn primary_detail_string(&self) -> &str;
    fn media_items(&self) -> &[VlcMediaLibraryItem];
    fn item_kind(&self) -> &str;
}

/// Concrete pure-Rust media library item value implementing [`VlcMediaLibraryItemProtocol`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryItem {
    pub library_id: i64,
    pub item_kind: String,
    pub display_string: String,
    pub primary_detail_string: String,
    pub duration: VlcTick,
    pub media_items: Vec<VlcMediaLibraryItem>,
}

impl VlcMediaLibraryItem {
    pub fn new(
        library_id: i64,
        item_kind: impl Into<String>,
        display_string: impl Into<String>,
        primary_detail_string: impl Into<String>,
    ) -> Self {
        Self {
            library_id,
            item_kind: item_kind.into(),
            display_string: display_string.into(),
            primary_detail_string: primary_detail_string.into(),
            duration: VLC_TICK_INVALID,
            media_items: Vec::new(),
        }
    }

    pub fn with_media_items(mut self, items: Vec<VlcMediaLibraryItem>) -> Self {
        self.media_items = items;
        self
    }

    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn primary_detail_string(&self) -> &str {
        &self.primary_detail_string
    }

    fn media_items(&self) -> &[VlcMediaLibraryItem] {
        &self.media_items
    }

    fn item_kind(&self) -> &str {
        &self.item_kind
    }
}

/// Wrapper pairing a library item with its parent grouping context (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    pub fn new(item: VlcMediaLibraryItem, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self { item, parent_type }
    }
}

/// Handle representing a reference to `VLCLibraryModel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryModelHandle {
    pub model_id: u64,
    pub label: String,
}

impl VlcLibraryModelHandle {
    pub fn new(model_id: u64, label: impl Into<String>) -> Self {
        Self {
            model_id,
            label: label.into(),
        }
    }
}

/// Recorded batch update applied to a collection view during snapshot diffing.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CollectionBatchUpdate {
    FullReload,
    DeleteItems(Vec<VlcIndexPath>),
    ReloadItems(Vec<VlcIndexPath>),
}

/// Outcome returned by [`VlcLibraryAbstractGroupingDataSource::apply_snapshot_for_changed_item_id`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SnapshotApplyOutcome {
    FullReload,
    DeletedItem(VlcIndexPath),
    ReloadedItem(VlcIndexPath),
}

/// Pure-Rust representation of `NSTableView` state tracked by the data source.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcTableViewState {
    pub role: VlcTableViewRole,
    pub selected_row: Option<usize>,
    pub reload_count: u64,
}

impl VlcTableViewState {
    pub fn new(role: VlcTableViewRole) -> Self {
        Self {
            role,
            selected_row: None,
            reload_count: 0,
        }
    }

    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    pub fn select_row(&mut self, row: Option<usize>) {
        self.selected_row = row;
    }
}

/// Pure-Rust representation of `NSCollectionView` + `VLCLibraryCollectionViewFlowLayout` state.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcCollectionViewState {
    pub reload_count: u64,
    pub layout_reset_count: u64,
    pub batch_updates: Vec<CollectionBatchUpdate>,
}

impl VlcCollectionViewState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset_layout(&mut self) {
        self.layout_reset_count = self.layout_reset_count.saturating_add(1);
    }

    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
        self.batch_updates.push(CollectionBatchUpdate::FullReload);
    }

    pub fn delete_items_at_index_paths(&mut self, index_paths: Vec<VlcIndexPath>) {
        self.batch_updates
            .push(CollectionBatchUpdate::DeleteItems(index_paths));
    }

    pub fn reload_items_at_index_paths(&mut self, index_paths: Vec<VlcIndexPath>) {
        self.batch_updates
            .push(CollectionBatchUpdate::ReloadItems(index_paths));
    }
}

/// Delegate updating the detail table header (`VLCLibraryGroupHeaderDelegate`).
pub trait VlcLibraryGroupHeaderDelegate {
    fn update_header_for_table_view(
        &mut self,
        table_view: &VlcTableViewState,
        represented_item: Option<&VlcLibraryRepresentedItem>,
        fallback_title: Option<&str>,
        fallback_detail: Option<&str>,
    );
}

/// Base library data source lifecycle protocol (`VLCLibraryDataSource`).
pub trait VlcLibraryDataSource {
    fn connect(&mut self) {}
    fn disconnect(&mut self) {}
}

/// Table view data source protocol (`VLCLibraryTableViewDataSource`).
pub trait VlcLibraryTableViewDataSource: VlcLibraryDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;

    fn row_for_library_item(&self, library_item: &dyn VlcMediaLibraryItemProtocol) -> Option<usize>;

    fn library_item_at_row(
        &self,
        row: usize,
        table_role: Option<VlcTableViewRole>,
    ) -> Option<&VlcMediaLibraryItem>;

    fn number_of_rows_in_table_view(&self, table_role: VlcTableViewRole) -> usize;

    fn parent_item_for_table_view(
        &self,
        _table_role: VlcTableViewRole,
    ) -> Option<&VlcMediaLibraryItem> {
        None
    }

    fn represented_item_at_row(
        &self,
        row: usize,
        table_role: VlcTableViewRole,
    ) -> Option<VlcLibraryRepresentedItem> {
        let item = self.library_item_at_row(row, Some(table_role))?;
        Some(VlcLibraryRepresentedItem::new(
            item.clone(),
            self.current_parent_type(),
        ))
    }
}

/// Master-detail table view data source protocol (`VLCLibraryMasterDetailViewTableViewDataSource`).
pub trait VlcLibraryMasterDetailViewTableViewDataSource: VlcLibraryTableViewDataSource {
    fn master_table_view(&self) -> &VlcTableViewState;
    fn master_table_view_mut(&mut self) -> &mut VlcTableViewState;
    fn detail_table_view(&self) -> &VlcTableViewState;
    fn detail_table_view_mut(&mut self) -> &mut VlcTableViewState;
    fn update_header_in_detail_table_view(&mut self);
}

/// Collection view data source protocol (`VLCLibraryCollectionViewDataSource`).
pub trait VlcLibraryCollectionViewDataSource: VlcLibraryDataSource {
    fn supplementary_detail_view_kind(&self) -> Option<&str>;

    fn library_item_at_index_path(&self, index_path: VlcIndexPath) -> Option<&VlcMediaLibraryItem>;

    fn index_path_for_library_item(
        &self,
        library_item: &dyn VlcMediaLibraryItemProtocol,
    ) -> Option<VlcIndexPath>;

    fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<VlcIndexPath>,
    ) -> Vec<VlcLibraryRepresentedItem>;

    fn reload_data(&mut self) -> VlcResult<()>;

    fn number_of_sections_in_collection_view(&self) -> usize {
        1
    }

    fn number_of_items_in_section(&self, section: usize) -> usize;

    fn aspect_ratio_for_section(
        &self,
        _section: usize,
    ) -> VlcLibraryCollectionViewItemAspectRatio {
        VlcLibraryCollectionViewItemAspectRatio::DefaultItem
    }
}

/// Subclass override contract required by [`VlcLibraryAbstractGroupingDataSource`].
///
/// Mirrors the abstract methods `-sourceBackingArray` and `-currentParentType`
/// declared by `VLCLibraryAbstractGroupingDataSource`.
pub trait VlcLibraryGroupingSource {
    fn source_backing_array(&self) -> VlcResult<Vec<VlcMediaLibraryItem>>;
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;
}

/// Abstract grouping data source bridging master-detail table views and collection views
/// (`VLCLibraryAbstractGroupingDataSource`).
pub struct VlcLibraryAbstractGroupingDataSource<S: VlcLibraryGroupingSource> {
    source: S,
    library_model: Option<VlcLibraryModelHandle>,
    collection_view: VlcCollectionViewState,
    master_table_view: VlcTableViewState,
    detail_table_view: VlcTableViewState,
    header_delegate: Option<Box<dyn VlcLibraryGroupHeaderDelegate>>,
    backing_array_snapshot: Vec<VlcMediaLibraryItem>,
    connected: bool,
}

impl<S: VlcLibraryGroupingSource> VlcLibraryAbstractGroupingDataSource<S> {
    /// Creates a new grouping data source backed by `source`.
    pub fn new(source: S) -> Self {
        Self {
            source,
            library_model: None,
            collection_view: VlcCollectionViewState::new(),
            master_table_view: VlcTableViewState::new(VlcTableViewRole::Master),
            detail_table_view: VlcTableViewState::new(VlcTableViewRole::Detail),
            header_delegate: None,
            backing_array_snapshot: Vec::new(),
            connected: false,
        }
    }

    pub fn source(&self) -> &S {
        &self.source
    }

    pub fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    pub fn library_model(&self) -> Option<&VlcLibraryModelHandle> {
        self.library_model.as_ref()
    }

    /// Sets `library_model`; reloads views when the model changes.
    pub fn set_library_model(
        &mut self,
        library_model: Option<VlcLibraryModelHandle>,
    ) -> VlcResult<()> {
        if self.library_model == library_model {
            return Ok(());
        }
        self.library_model = library_model;
        self.reload_data()
    }

    pub fn collection_view(&self) -> &VlcCollectionViewState {
        &self.collection_view
    }

    pub fn collection_view_mut(&mut self) -> &mut VlcCollectionViewState {
        &mut self.collection_view
    }

    pub fn set_header_delegate(
        &mut self,
        header_delegate: Option<Box<dyn VlcLibraryGroupHeaderDelegate>>,
    ) {
        self.header_delegate = header_delegate;
    }

    pub fn has_header_delegate(&self) -> bool {
        self.header_delegate.is_some()
    }

    /// Returns the immutable snapshot of items currently backing the views (`backingArray`).
    pub fn backing_array(&self) -> &[VlcMediaLibraryItem] {
        &self.backing_array_snapshot
    }

    /// Queries the underlying source for a fresh backing array (`sourceBackingArray`).
    pub fn source_backing_array(&self) -> VlcResult<Vec<VlcMediaLibraryItem>> {
        self.source.source_backing_array()
    }

    /// Returns the row index matching `library_id` in [`Self::backing_array`].
    pub fn row_for_library_item_id(&self, library_id: i64) -> Option<usize> {
        Self::index_of_media_item(library_id, &self.backing_array_snapshot)
    }

    /// Applies an incremental snapshot update when a single item changes or is deleted
    /// (`applySnapshotForChangedItemID:isDeletion:`).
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
            .map(VlcMediaLibraryItem::library_id)
            .unwrap_or(-1);

        let old_ids = Self::backing_array_ids_for_snapshot(&old_snapshot);
        let new_ids = Self::backing_array_ids_for_snapshot(&new_snapshot);
        let old_index = old_ids.iter().position(|&id| id == library_id);
        let new_index = new_ids.iter().position(|&id| id == library_id);

        if is_deletion {
            let can_delete_item = old_index.is_some()
                && new_index.is_none()
                && old_snapshot.len() == new_snapshot.len().saturating_add(1)
                && Self::new_ids_equal_old_ids_without_id(&new_ids, &old_ids, library_id);

            if !can_delete_item {
                self.reload_views_with_snapshot(new_snapshot, selected_row, selected_item_id);
                return Ok(SnapshotApplyOutcome::FullReload);
            }

            let deleted_index = match old_index {
                Some(idx) => idx,
                None => {
                    return Err(VlcError::Generic(
                        "old_index missing despite deletion precondition".to_string(),
                    ));
                }
            };

            self.backing_array_snapshot = new_snapshot;
            self.collection_view.reset_layout();
            let index_path = VlcIndexPath::new(0, deleted_index);
            self.collection_view
                .delete_items_at_index_paths(vec![index_path]);
            self.reload_table_views_preserving_selection(selected_item_id, selected_row);
            return Ok(SnapshotApplyOutcome::DeletedItem(index_path));
        }

        let can_reload_item =
            old_index.is_some() && old_index == new_index && old_ids == new_ids;

        if !can_reload_item {
            self.reload_views_with_snapshot(new_snapshot, selected_row, selected_item_id);
            return Ok(SnapshotApplyOutcome::FullReload);
        }

        let reloaded_index = match new_index {
            Some(idx) => idx,
            None => {
                return Err(VlcError::Generic(
                    "new_index missing despite reload precondition".to_string(),
                ));
            }
        };

        self.backing_array_snapshot = new_snapshot;
        let index_path = VlcIndexPath::new(0, reloaded_index);
        self.collection_view
            .reload_items_at_index_paths(vec![index_path]);
        self.reload_table_views_preserving_selection(selected_item_id, selected_row);
        Ok(SnapshotApplyOutcome::ReloadedItem(index_path))
    }

    fn index_of_media_item(library_id: i64, items: &[VlcMediaLibraryItem]) -> Option<usize> {
        items.iter().position(|item| item.library_id == library_id)
    }

    fn backing_array_ids_for_snapshot(snapshot: &[VlcMediaLibraryItem]) -> Vec<i64> {
        snapshot.iter().map(|item| item.library_id).collect()
    }

    fn new_ids_equal_old_ids_without_id(
        new_ids: &[i64],
        old_ids: &[i64],
        removed_id: i64,
    ) -> bool {
        let mut filtered_old_ids = Vec::with_capacity(old_ids.len());
        for &item_id in old_ids {
            if item_id == removed_id {
                continue;
            }
            filtered_old_ids.push(item_id);
        }
        filtered_old_ids == new_ids
    }

    fn reload_views_with_snapshot(
        &mut self,
        snapshot: Vec<VlcMediaLibraryItem>,
        selected_row: Option<usize>,
        selected_item_id: i64,
    ) {
        self.backing_array_snapshot = snapshot;
        self.collection_view.reset_layout();
        self.collection_view.reload_data();
        self.reload_table_views_preserving_selection(selected_item_id, selected_row);
    }

    fn reload_table_views_preserving_selection(
        &mut self,
        selected_item_id: i64,
        fallback_row: Option<usize>,
    ) {
        self.master_table_view.reload_data();
        self.restore_master_selection_using_item_id(selected_item_id, fallback_row);
        self.detail_table_view.reload_data();
        self.update_header_in_detail_table_view();
    }

    fn restore_master_selection_using_item_id(
        &mut self,
        item_id: i64,
        fallback_row: Option<usize>,
    ) {
        let mut row_to_select = None;

        if item_id != -1 {
            row_to_select = self.row_for_library_item_id(item_id);
        }

        if row_to_select.is_none() {
            if let Some(fallback) = fallback_row {
                if !self.backing_array_snapshot.is_empty() {
                    row_to_select = Some(fallback.min(self.backing_array_snapshot.len() - 1));
                }
            }
        }

        if let Some(row) = row_to_select {
            self.master_table_view.select_row(Some(row));
        } else if self.backing_array_snapshot.is_empty() {
            self.master_table_view.select_row(None);
        }
    }
}

impl<S: VlcLibraryGroupingSource> VlcLibraryDataSource
    for VlcLibraryAbstractGroupingDataSource<S>
{
    fn connect(&mut self) {
        self.connected = true;
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }
}

impl<S: VlcLibraryGroupingSource> VlcLibraryTableViewDataSource
    for VlcLibraryAbstractGroupingDataSource<S>
{
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.source.current_parent_type()
    }

    fn row_for_library_item(&self, library_item: &dyn VlcMediaLibraryItemProtocol) -> Option<usize> {
        Self::index_of_media_item(library_item.library_id(), &self.backing_array_snapshot)
    }

    fn library_item_at_row(
        &self,
        row: usize,
        table_role: Option<VlcTableViewRole>,
    ) -> Option<&VlcMediaLibraryItem> {
        match table_role {
            Some(VlcTableViewRole::Master) => self.backing_array_snapshot.get(row),
            Some(VlcTableViewRole::Detail) => {
                let selected_master_row = self.master_table_view.selected_row?;
                let master_item = self.backing_array_snapshot.get(selected_master_row)?;
                master_item.media_items.get(row)
            }
            None => None,
        }
    }

    fn number_of_rows_in_table_view(&self, table_role: VlcTableViewRole) -> usize {
        match table_role {
            VlcTableViewRole::Master => self.backing_array_snapshot.len(),
            VlcTableViewRole::Detail => {
                let Some(selected_master_row) = self.master_table_view.selected_row else {
                    return 0;
                };
                self.backing_array_snapshot
                    .get(selected_master_row)
                    .map(|item| item.media_items.len())
                    .unwrap_or(0)
            }
        }
    }
}

impl<S: VlcLibraryGroupingSource> VlcLibraryMasterDetailViewTableViewDataSource
    for VlcLibraryAbstractGroupingDataSource<S>
{
    fn master_table_view(&self) -> &VlcTableViewState {
        &self.master_table_view
    }

    fn master_table_view_mut(&mut self) -> &mut VlcTableViewState {
        &mut self.master_table_view
    }

    fn detail_table_view(&self) -> &VlcTableViewState {
        &self.detail_table_view
    }

    fn detail_table_view_mut(&mut self) -> &mut VlcTableViewState {
        &mut self.detail_table_view
    }

    fn update_header_in_detail_table_view(&mut self) {
        let selected_row = self.master_table_view.selected_row;
        let parent_type = self.current_parent_type();

        let (represented_item, fallback_title, fallback_detail) = match selected_row
            .and_then(|row| self.backing_array_snapshot.get(row))
        {
            Some(selected_item) => (
                Some(VlcLibraryRepresentedItem::new(
                    selected_item.clone(),
                    parent_type,
                )),
                Some(selected_item.display_string.clone()),
                Some(selected_item.primary_detail_string.clone()),
            ),
            None => (None, None, None),
        };

        if let Some(delegate) = self.header_delegate.as_mut() {
            delegate.update_header_for_table_view(
                &self.detail_table_view,
                represented_item.as_ref(),
                fallback_title.as_deref(),
                fallback_detail.as_deref(),
            );
        }
    }
}

impl<S: VlcLibraryGroupingSource> VlcLibraryCollectionViewDataSource
    for VlcLibraryAbstractGroupingDataSource<S>
{
    fn supplementary_detail_view_kind(&self) -> Option<&str> {
        None
    }

    fn library_item_at_index_path(&self, index_path: VlcIndexPath) -> Option<&VlcMediaLibraryItem> {
        if index_path.section != 0 {
            return None;
        }
        self.backing_array_snapshot.get(index_path.item)
    }

    fn index_path_for_library_item(
        &self,
        library_item: &dyn VlcMediaLibraryItemProtocol,
    ) -> Option<VlcIndexPath> {
        let first_item = self.backing_array_snapshot.first()?;
        if library_item.item_kind() != first_item.item_kind() {
            return None;
        }
        let item_index = self.row_for_library_item(library_item)?;
        Some(VlcIndexPath::new(0, item_index))
    }

    fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<VlcIndexPath>,
    ) -> Vec<VlcLibraryRepresentedItem> {
        let parent_type = self.current_parent_type();
        let mut represented_items = Vec::with_capacity(index_paths.len());
        for &index_path in index_paths {
            if let Some(library_item) = self.library_item_at_index_path(index_path) {
                represented_items.push(VlcLibraryRepresentedItem::new(
                    library_item.clone(),
                    parent_type,
                ));
            }
        }
        represented_items
    }

    fn reload_data(&mut self) -> VlcResult<()> {
        self.backing_array_snapshot = self.source_backing_array()?;
        self.collection_view.reset_layout();
        self.master_table_view.reload_data();
        self.detail_table_view.reload_data();
        self.collection_view.reload_data();
        self.update_header_in_detail_table_view();
        Ok(())
    }

    fn number_of_items_in_section(&self, section: usize) -> usize {
        if section == 0 {
            self.backing_array_snapshot.len()
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct MockGroupingSource {
        items: Rc<RefCell<Vec<VlcMediaLibraryItem>>>,
        parent_type: VlcMediaLibraryParentGroupType,
    }

    impl VlcLibraryGroupingSource for MockGroupingSource {
        fn source_backing_array(&self) -> VlcResult<Vec<VlcMediaLibraryItem>> {
            Ok(self.items.borrow().clone())
        }

        fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
            self.parent_type
        }
    }

    struct RecordingHeaderDelegate {
        updates: Rc<RefCell<Vec<(Option<i64>, Option<String>, Option<String>)>>>,
    }

    impl VlcLibraryGroupHeaderDelegate for RecordingHeaderDelegate {
        fn update_header_for_table_view(
            &mut self,
            _table_view: &VlcTableViewState,
            represented_item: Option<&VlcLibraryRepresentedItem>,
            fallback_title: Option<&str>,
            fallback_detail: Option<&str>,
        ) {
            self.updates.borrow_mut().push((
                represented_item.map(|r| r.item.library_id),
                fallback_title.map(str::to_string),
                fallback_detail.map(str::to_string),
            ));
        }
    }

    fn sample_album(id: i64, title: &str, tracks: Vec<i64>) -> VlcMediaLibraryItem {
        let media = tracks
            .into_iter()
            .map(|tid| VlcMediaLibraryItem::new(tid, "media", format!("Track {tid}"), "3:00"))
            .collect();
        VlcMediaLibraryItem::new(id, "album", title, "Artist").with_media_items(media)
    }

    #[test]
    fn reload_data_and_master_detail_queries() {
        let items = Rc::new(RefCell::new(vec![
            sample_album(10, "Album A", vec![101, 102]),
            sample_album(20, "Album B", vec![201]),
        ]));
        let header_updates = Rc::new(RefCell::new(Vec::new()));

        let mut ds = VlcLibraryAbstractGroupingDataSource::new(MockGroupingSource {
            items: Rc::clone(&items),
            parent_type: VlcMediaLibraryParentGroupType::Album,
        });
        ds.set_header_delegate(Some(Box::new(RecordingHeaderDelegate {
            updates: Rc::clone(&header_updates),
        })));

        assert_eq!(ds.backing_array().len(), 0);
        ds.set_library_model(Some(VlcLibraryModelHandle::new(1, "default")))
            .expect("reload succeeds");
        assert_eq!(ds.backing_array().len(), 2);
        assert_eq!(ds.number_of_rows_in_table_view(VlcTableViewRole::Master), 2);
        assert_eq!(ds.number_of_rows_in_table_view(VlcTableViewRole::Detail), 0);

        ds.master_table_view_mut().select_row(Some(0));
        ds.update_header_in_detail_table_view();
        assert_eq!(ds.number_of_rows_in_table_view(VlcTableViewRole::Detail), 2);
        assert_eq!(
            ds.library_item_at_row(1, Some(VlcTableViewRole::Detail))
                .map(VlcMediaLibraryItem::library_id),
            Some(102)
        );
        assert_eq!(
            header_updates.borrow().last().cloned(),
            Some((Some(10), Some("Album A".to_string()), Some("Artist".to_string())))
        );
    }

    #[test]
    fn snapshot_deletion_and_in_place_reload_preserve_selection() {
        let items = Rc::new(RefCell::new(vec![
            sample_album(1, "One", vec![11]),
            sample_album(2, "Two", vec![21]),
            sample_album(3, "Three", vec![31]),
        ]));
        let mut ds = VlcLibraryAbstractGroupingDataSource::new(MockGroupingSource {
            items: Rc::clone(&items),
            parent_type: VlcMediaLibraryParentGroupType::Album,
        });
        ds.reload_data().expect("initial reload");
        ds.master_table_view_mut().select_row(Some(2)); // id 3 selected

        // Update item 2 in place -> incremental ReloadItems at index 1, selection stays on id 3 (row 2).
        items.borrow_mut()[1] = sample_album(2, "Two Updated", vec![21, 22]);
        let outcome = ds
            .apply_snapshot_for_changed_item_id(2, false)
            .expect("in-place reload");
        assert_eq!(
            outcome,
            SnapshotApplyOutcome::ReloadedItem(VlcIndexPath::new(0, 1))
        );
        assert_eq!(ds.master_table_view().selected_row, Some(2));
        assert_eq!(ds.backing_array()[1].display_string, "Two Updated");

        // Delete item 1 -> incremental DeleteItems at index 0, selection follows id 3 to row 1.
        items.borrow_mut().remove(0);
        let outcome = ds
            .apply_snapshot_for_changed_item_id(1, true)
            .expect("incremental deletion");
        assert_eq!(
            outcome,
            SnapshotApplyOutcome::DeletedItem(VlcIndexPath::new(0, 0))
        );
        assert_eq!(ds.master_table_view().selected_row, Some(1));
        assert_eq!(ds.backing_array().len(), 2);
    }

    #[test]
    fn collection_view_index_path_and_kind_matching() {
        let items = Rc::new(RefCell::new(vec![
            sample_album(5, "Five", vec![]),
            sample_album(6, "Six", vec![]),
        ]));
        let mut ds = VlcLibraryAbstractGroupingDataSource::new(MockGroupingSource {
            items,
            parent_type: VlcMediaLibraryParentGroupType::Album,
        });
        ds.reload_data().expect("reload");

        let matching = VlcMediaLibraryItem::new(6, "album", "Six", "Artist");
        let mismatched_kind = VlcMediaLibraryItem::new(6, "artist", "Six", "Artist");

        assert_eq!(
            ds.index_path_for_library_item(&matching),
            Some(VlcIndexPath::new(0, 1))
        );
        assert_eq!(ds.index_path_for_library_item(&mismatched_kind), None);

        let mut set = BTreeSet::new();
        set.insert(VlcIndexPath::new(0, 0));
        set.insert(VlcIndexPath::new(0, 99));
        let represented = ds.represented_items_at_index_paths(&set);
        assert_eq!(represented.len(), 1);
        assert_eq!(represented[0].item.library_id, 5);
        assert_eq!(
            represented[0].parent_type,
            VlcMediaLibraryParentGroupType::Album
        );
    }

    #[test]
    fn structural_reorder_falls_back_to_full_reload() {
        let items = Rc::new(RefCell::new(vec![
            sample_album(1, "One", vec![]),
            sample_album(2, "Two", vec![]),
        ]));
        let mut ds = VlcLibraryAbstractGroupingDataSource::new(MockGroupingSource {
            items: Rc::clone(&items),
            parent_type: VlcMediaLibraryParentGroupType::Artist,
        });
        ds.reload_data().expect("reload");
        ds.master_table_view_mut().select_row(Some(0));

        items.borrow_mut().reverse();
        let outcome = ds
            .apply_snapshot_for_changed_item_id(1, false)
            .expect("reorder fallback");
        assert_eq!(outcome, SnapshotApplyOutcome::FullReload);
        assert_eq!(ds.master_table_view().selected_row, Some(1));
    }
}
