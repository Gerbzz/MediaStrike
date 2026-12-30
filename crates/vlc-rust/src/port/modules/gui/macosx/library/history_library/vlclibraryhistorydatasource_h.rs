//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/history-library/VLCLibraryHistoryDataSource.h`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/library/history-library/VLCLibraryHistoryDataSource.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).
//!
//! Declares the data source interface and supporting view/section contracts for the macOS
//! media library playback history view (`VLCLibraryHistoryDataSource`), bridging both
//! collection view (`VLCLibraryCollectionViewDataSource`) and sectioned table view
//! (`VLCLibrarySectionedTableViewDataSource`) presentation modes plus lifecycle connection
//! (`VLCLibraryConnectableDataSource`).

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Identifier of the supplementary detail view kind for collection view media items.
pub const SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";

/// Sentinel index value mirroring Cocoa's `NSNotFound` for table header entries.
pub const INDEX_NOT_FOUND: usize = usize::MAX;

/// Number of seconds in a calendar day used for day-bucket grouping.
pub const SECONDS_PER_DAY: i64 = 86_400;

static NEXT_DATA_SOURCE_ID: AtomicU64 = AtomicU64::new(1);

/// Parent group category matching `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ParentGroupType {
    #[default]
    Unknown,
    AudioLibrary,
    VideoLibrary,
    History,
}

/// Section/item coordinates mirroring `NSIndexPath` for collection view items.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Flat row mapping entry for the sectioned table view.
///
/// Mirrors `_tableRows` in `VLCLibraryHistoryDataSource`, where header rows use
/// `item == NSNotFound` and media rows reference their collection view `IndexPath`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TableRowEntry {
    Header { section: usize },
    Item(IndexPath),
}

impl TableRowEntry {
    pub const fn section(self) -> usize {
        match self {
            Self::Header { section } => section,
            Self::Item(path) => path.section,
        }
    }

    pub const fn is_header(self) -> bool {
        matches!(self, Self::Header { .. })
    }
}

/// Common protocol contract mirroring `VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItem {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
}

/// Playback history media item record mirroring `VLCMediaLibraryMediaItem` fields
/// required by `VLCLibraryHistoryDataSource`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcHistoryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub played_at: VlcTick,
    pub duration: VlcTick,
    pub play_count: u32,
    pub meta: VlcMeta,
}

impl VlcHistoryMediaItem {
    pub fn new(library_id: i64, title: impl Into<String>, played_at: VlcTick) -> Self {
        Self {
            library_id,
            title: title.into(),
            played_at,
            duration: VLC_TICK_INVALID,
            play_count: 1,
            meta: VlcMeta::new(),
        }
    }
}

impl VlcMediaLibraryItem for VlcHistoryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }
}

/// Represented item wrapper mirroring `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryRepresentedItem {
    pub library_id: Option<i64>,
    pub display_string: String,
    pub parent_type: ParentGroupType,
    pub media_items: Vec<VlcHistoryMediaItem>,
}

impl VlcLibraryRepresentedItem {
    pub fn for_media_item(item: &VlcHistoryMediaItem, parent_type: ParentGroupType) -> Self {
        Self {
            library_id: Some(item.library_id),
            display_string: item.title.clone(),
            parent_type,
            media_items: vec![item.clone()],
        }
    }

    pub fn for_group(
        display_string: impl Into<String>,
        media_items: Vec<VlcHistoryMediaItem>,
        parent_type: ParentGroupType,
    ) -> Self {
        Self {
            library_id: None,
            display_string: display_string.into(),
            parent_type,
            media_items,
        }
    }
}

/// Day-grouped history section mirroring `VLCLibraryHistorySection`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHistorySection {
    pub day_index: i64,
    pub date_tick: VlcTick,
    pub media_items: Vec<VlcHistoryMediaItem>,
}

impl VlcLibraryHistorySection {
    /// Groups history media items into day-bucketed sections ordered from most recent
    /// to oldest, preserving relative order within the same day bucket.
    pub fn sections_for_media_items(items: &[VlcHistoryMediaItem]) -> Vec<Self> {
        let mut sections: Vec<Self> = Vec::new();
        for item in items {
            let day_index = day_bucket_from_tick(item.played_at);
            let date_tick = vlc_tick_from_sec(day_index.saturating_mul(SECONDS_PER_DAY));
            if let Some(existing) = sections.iter_mut().find(|s| s.day_index == day_index) {
                existing.media_items.push(item.clone());
            } else {
                sections.push(Self {
                    day_index,
                    date_tick,
                    media_items: vec![item.clone()],
                });
            }
        }
        sections.sort_by(|a, b| b.day_index.cmp(&a.day_index));
        sections
    }

    /// Formats the human-readable section title relative to `now_tick`.
    pub fn title_with_now(&self, now_tick: VlcTick) -> String {
        let today_index = day_bucket_from_tick(now_tick);
        let delta_days = today_index.saturating_sub(self.day_index);
        match delta_days {
            0 => "Today".to_string(),
            1 => "Yesterday".to_string(),
            d if d > 1 => format!("{d} days ago"),
            _ => format!("Day {}", self.day_index),
        }
    }
}

fn day_bucket_from_tick(tick: VlcTick) -> i64 {
    if tick <= VLC_TICK_INVALID {
        0
    } else {
        sec_from_vlc_tick(tick).div_euclid(SECONDS_PER_DAY)
    }
}

/// Library model snapshot backing `VLCLibraryModel *libraryModel`.
#[derive(Debug, Default, Clone)]
pub struct VlcLibraryModel {
    pub list_of_history_media: Vec<VlcHistoryMediaItem>,
    pub cache_revision: u64,
    pub played_item_ids: Vec<i64>,
}

impl VlcLibraryModel {
    pub fn new(history_media: Vec<VlcHistoryMediaItem>) -> Self {
        Self {
            list_of_history_media: history_media,
            cache_revision: 1,
            played_item_ids: Vec::new(),
        }
    }

    pub fn reset_history(&mut self, history_media: Vec<VlcHistoryMediaItem>) {
        self.list_of_history_media = history_media;
        self.cache_revision = self.cache_revision.saturating_add(1);
    }

    pub fn drop_all_caches(&mut self) {
        self.list_of_history_media.clear();
        self.cache_revision = self.cache_revision.saturating_add(1);
    }
}

/// Lightweight state mirror of `NSCollectionView` + `VLCLibraryCollectionViewFlowLayout`.
#[derive(Debug, Default, Clone)]
pub struct VlcCollectionViewState {
    pub data_source_id: Option<u64>,
    pub selection_index_paths: BTreeSet<IndexPath>,
    pub selected_layout_index_path: Option<IndexPath>,
    pub expanded_detail_index_path: Option<IndexPath>,
    pub reload_count: u64,
}

impl VlcCollectionViewState {
    pub fn bind_data_source(&mut self, data_source_id: u64) {
        self.data_source_id = Some(data_source_id);
    }

    pub fn reset_layout(&mut self) {
        self.selected_layout_index_path = None;
        self.expanded_detail_index_path = None;
    }

    pub fn expand_detail_section_at(&mut self, index_path: IndexPath) {
        self.selected_layout_index_path = Some(index_path);
        self.expanded_detail_index_path = Some(index_path);
    }
}

/// Lightweight state mirror of `NSTableView`.
#[derive(Debug, Default, Clone)]
pub struct VlcTableViewState {
    pub data_source_id: Option<u64>,
    pub selected_row_indexes: BTreeSet<usize>,
    pub clicked_row: Option<usize>,
    pub reload_count: u64,
}

impl VlcTableViewState {
    pub fn bind_data_source(&mut self, data_source_id: u64) {
        self.data_source_id = Some(data_source_id);
    }
}

/// Identifies the UI sender passed to `double_click_action`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DoubleClickSender {
    TableView,
    CollectionView,
    Other,
}

/// Base data source protocol mirroring `VLCLibraryDataSource`.
pub trait VlcLibraryDataSource {
    fn is_connected(&self) -> bool;
}

/// Connectable data source protocol mirroring `VLCLibraryConnectableDataSource`.
pub trait VlcLibraryConnectableDataSource: VlcLibraryDataSource {
    fn connect(&mut self) -> VlcResult<()>;
    fn disconnect(&mut self);
}

/// Collection view data source protocol mirroring `VLCLibraryCollectionViewDataSource`.
pub trait VlcLibraryCollectionViewDataSource: VlcLibraryDataSource {
    fn supplementary_detail_view_kind(&self) -> &'static str;
    fn number_of_sections_in_collection_view(&self) -> usize;
    fn number_of_items_in_section(&self, section: usize) -> usize;
    fn library_item_at_index_path(&self, index_path: IndexPath) -> Option<VlcHistoryMediaItem>;
    fn index_path_for_library_item(&self, library_id: i64) -> Option<IndexPath>;
    fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<IndexPath>,
    ) -> Vec<VlcLibraryRepresentedItem>;
    fn reload_data(&mut self) -> VlcResult<()>;
}

/// Table view data source protocol mirroring `VLCLibraryTableViewDataSource`.
pub trait VlcLibraryTableViewDataSource: VlcLibraryDataSource {
    fn current_parent_type(&self) -> ParentGroupType;
    fn number_of_rows_in_table_view(&self) -> usize;
    fn row_for_library_item(&self, library_id: i64) -> Option<usize>;
    fn library_item_at_row(&self, row: usize) -> Option<VlcHistoryMediaItem>;
}

/// Sectioned table view data source protocol mirroring `VLCLibrarySectionedTableViewDataSource`.
pub trait VlcLibrarySectionedTableViewDataSource: VlcLibraryTableViewDataSource {
    fn is_header_row(&self, row: usize) -> bool;
    fn title_for_row(&self, row: usize) -> String;
    fn represented_item_for_header_row(&self, row: usize) -> Option<VlcLibraryRepresentedItem>;
}

/// Pure-Rust port of `@interface VLCLibraryHistoryDataSource`.
pub struct VlcLibraryHistoryDataSource {
    id: u64,
    library_model: Option<Arc<Mutex<VlcLibraryModel>>>,
    collection_view: Option<Weak<Mutex<VlcCollectionViewState>>>,
    table_view: Option<Weak<Mutex<VlcTableViewState>>>,
    table_view_active: bool,
    sections: Vec<VlcLibraryHistorySection>,
    table_rows: Vec<TableRowEntry>,
    data_changed_handler: Option<Arc<dyn Fn() + Send + Sync>>,
    connected: bool,
    now_tick: VlcTick,
}

impl Default for VlcLibraryHistoryDataSource {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHistoryDataSource {
    /// Creates a new disconnected `VlcLibraryHistoryDataSource`.
    pub fn new() -> Self {
        Self {
            id: NEXT_DATA_SOURCE_ID.fetch_add(1, Ordering::Relaxed),
            library_model: None,
            collection_view: None,
            table_view: None,
            table_view_active: false,
            sections: Vec::new(),
            table_rows: Vec::new(),
            data_changed_handler: None,
            connected: false,
            now_tick: VLC_TICK_0,
        }
    }

    /// Creates a new data source with an explicit reference clock tick for deterministic section titles.
    pub fn with_now_tick(now_tick: VlcTick) -> Self {
        let mut ds = Self::new();
        ds.now_tick = now_tick;
        ds
    }

    /// Returns this data source's unique instance identifier.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns the strong reference to the current `VlcLibraryModel`.
    pub fn library_model(&self) -> Option<&Arc<Mutex<VlcLibraryModel>>> {
        self.library_model.as_ref()
    }

    /// Replaces `libraryModel`, preserving active connection state across the swap.
    pub fn set_library_model(
        &mut self,
        library_model: Option<Arc<Mutex<VlcLibraryModel>>>,
    ) -> VlcResult<()> {
        let reconnect = self.connected;
        self.disconnect();
        self.library_model = library_model;
        if reconnect {
            self.connect()?;
        }
        Ok(())
    }

    /// Sets the weak reference to the managed collection view.
    pub fn set_collection_view(&mut self, collection_view: Option<Weak<Mutex<VlcCollectionViewState>>>) {
        self.collection_view = collection_view;
    }

    /// Sets the weak reference to the managed table view.
    pub fn set_table_view(&mut self, table_view: Option<Weak<Mutex<VlcTableViewState>>>) {
        self.table_view = table_view;
    }

    /// Returns whether the sectioned table view is currently the active view mode.
    pub fn table_view_active(&self) -> bool {
        self.table_view_active
    }

    /// Switches between table view and collection view while preserving item selection.
    pub fn set_table_view_active(&mut self, table_view_active: bool) {
        if self.table_view_active == table_view_active {
            return;
        }
        let selected_ids = self.selected_media_ids();
        self.table_view_active = table_view_active;
        self.restore_selection_with_media_ids(&selected_ids);
    }

    /// Returns the currently loaded history sections (read-only).
    pub fn sections(&self) -> &[VlcLibraryHistorySection] {
        &self.sections
    }

    /// Sets the reference clock tick used when formatting section titles and reloading.
    pub fn set_now_tick(&mut self, now_tick: VlcTick) {
        self.now_tick = now_tick;
    }

    /// Sets or clears the callback invoked after `reload_data` finishes.
    pub fn set_data_changed_handler(
        &mut self,
        handler: Option<Arc<dyn Fn() + Send + Sync>>,
    ) {
        self.data_changed_handler = handler;
    }

    /// Connects to the library model and performs an initial reload.
    pub fn connect(&mut self) -> VlcResult<()> {
        if self.connected {
            return Ok(());
        }
        self.connected = true;
        self.reload_data()
    }

    /// Disconnects from library model change notifications.
    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    /// Reloads history sections and flattens table rows from `libraryModel`,
    /// preserving selection and expanded collection detail item when present.
    pub fn reload_data(&mut self) -> VlcResult<()> {
        let mut expanded_item_id: Option<i64> = None;

        if let Some(cv_weak) = &self.collection_view
            && let Some(cv_arc) = cv_weak.upgrade()
        {
            let cv = cv_arc
                .lock()
                .map_err(|_| VlcError::Generic("collection view lock poisoned".into()))?;
            if let Some(ds_id) = cv.data_source_id
                && ds_id != self.id
            {
                return Err(VlcError::InvalidArg(
                    "Cannot reload a collection view with a different data source".into(),
                ));
            }
            if let Some(expanded_path) = cv.selected_layout_index_path {
                expanded_item_id = self
                    .library_item_at_index_path(expanded_path)
                    .map(|item| item.library_id);
            }
        }

        if let Some(tv_weak) = &self.table_view
            && let Some(tv_arc) = tv_weak.upgrade()
        {
            let tv = tv_arc
                .lock()
                .map_err(|_| VlcError::Generic("table view lock poisoned".into()))?;
            if let Some(ds_id) = tv.data_source_id
                && ds_id != self.id
            {
                return Err(VlcError::InvalidArg(
                    "Cannot reload a table view with a different data source".into(),
                ));
            }
        }

        let selected_ids = self.selected_media_ids();

        if let Some(cv_weak) = &self.collection_view
            && let Some(cv_arc) = cv_weak.upgrade()
            && let Ok(mut cv) = cv_arc.lock()
        {
            cv.selection_index_paths.clear();
            cv.reset_layout();
        }

        let items = match &self.library_model {
            Some(model_arc) => {
                let model = model_arc
                    .lock()
                    .map_err(|_| VlcError::Generic("library model lock poisoned".into()))?;
                model.list_of_history_media.clone()
            }
            None => Vec::new(),
        };

        self.sections = VlcLibraryHistorySection::sections_for_media_items(&items);
        let mut rows = Vec::new();
        for (section_idx, section) in self.sections.iter().enumerate() {
            rows.push(TableRowEntry::Header {
                section: section_idx,
            });
            for item_idx in 0..section.media_items.len() {
                rows.push(TableRowEntry::Item(IndexPath::new(section_idx, item_idx)));
            }
        }
        self.table_rows = rows;

        if let Some(cv_weak) = &self.collection_view
            && let Some(cv_arc) = cv_weak.upgrade()
            && let Ok(mut cv) = cv_arc.lock()
        {
            cv.reload_count = cv.reload_count.saturating_add(1);
        }

        if let Some(tv_weak) = &self.table_view
            && let Some(tv_arc) = tv_weak.upgrade()
            && let Ok(mut tv) = tv_arc.lock()
        {
            tv.reload_count = tv.reload_count.saturating_add(1);
        }

        self.restore_selection_with_media_ids(&selected_ids);

        if !self.table_view_active
            && let Some(item_id) = expanded_item_id
            && let Some(restored_path) = self.index_path_for_library_item(item_id)
            && let Some(cv_weak) = &self.collection_view
            && let Some(cv_arc) = cv_weak.upgrade()
            && let Ok(mut cv) = cv_arc.lock()
            && cv.selection_index_paths.contains(&restored_path)
        {
            cv.expand_detail_section_at(restored_path);
        }

        if let Some(handler) = &self.data_changed_handler {
            handler();
        }
        Ok(())
    }

    /// Handles a double-click action on the table view, resolving and recording playback
    /// for the clicked item when `sender == DoubleClickSender::TableView`.
    pub fn double_click_action(
        &mut self,
        sender: DoubleClickSender,
    ) -> Option<VlcLibraryRepresentedItem> {
        if sender != DoubleClickSender::TableView {
            return None;
        }
        let clicked_row = self
            .table_view
            .as_ref()
            .and_then(Weak::upgrade)
            .and_then(|tv| tv.lock().ok().and_then(|guard| guard.clicked_row))?;

        let item = self.library_item_at_row(clicked_row)?;
        let represented =
            VlcLibraryRepresentedItem::for_media_item(&item, self.current_parent_type());
        if let Some(model_arc) = &self.library_model
            && let Ok(mut model) = model_arc.lock()
        {
            model.played_item_ids.push(item.library_id);
        }
        Some(represented)
    }

    fn selected_media_ids(&self) -> BTreeSet<i64> {
        let mut selected = BTreeSet::new();
        if self.table_view_active {
            let rows: Vec<usize> = self
                .table_view
                .as_ref()
                .and_then(Weak::upgrade)
                .and_then(|tv| {
                    tv.lock()
                        .ok()
                        .map(|guard| guard.selected_row_indexes.iter().copied().collect())
                })
                .unwrap_or_default();
            for row in rows {
                if let Some(item) = self.library_item_at_row(row) {
                    selected.insert(item.library_id);
                }
            }
        } else {
            let paths: Vec<IndexPath> = self
                .collection_view
                .as_ref()
                .and_then(Weak::upgrade)
                .and_then(|cv| {
                    cv.lock()
                        .ok()
                        .map(|guard| guard.selection_index_paths.iter().copied().collect())
                })
                .unwrap_or_default();
            for path in paths {
                if let Some(item) = self.library_item_at_index_path(path) {
                    selected.insert(item.library_id);
                }
            }
        }
        selected
    }

    fn restore_selection_with_media_ids(&self, selected_ids: &BTreeSet<i64>) {
        let mut selected_paths = BTreeSet::new();
        let mut selected_rows = BTreeSet::new();

        for (row, entry) in self.table_rows.iter().enumerate() {
            if let TableRowEntry::Item(path) = *entry
                && let Some(section) = self.sections.get(path.section)
                && let Some(item) = section.media_items.get(path.item)
                && selected_ids.contains(&item.library_id)
            {
                selected_paths.insert(path);
                selected_rows.insert(row);
            }
        }

        if let Some(cv_weak) = &self.collection_view
            && let Some(cv_arc) = cv_weak.upgrade()
            && let Ok(mut cv) = cv_arc.lock()
            && cv.selection_index_paths != selected_paths
        {
            cv.selection_index_paths = selected_paths;
        }

        if let Some(tv_weak) = &self.table_view
            && let Some(tv_arc) = tv_weak.upgrade()
            && let Ok(mut tv) = tv_arc.lock()
            && tv.selected_row_indexes != selected_rows
        {
            tv.selected_row_indexes = selected_rows;
        }
    }
}

impl Drop for VlcLibraryHistoryDataSource {
    fn drop(&mut self) {
        self.disconnect();
    }
}

impl VlcLibraryDataSource for VlcLibraryHistoryDataSource {
    fn is_connected(&self) -> bool {
        self.connected
    }
}

impl VlcLibraryConnectableDataSource for VlcLibraryHistoryDataSource {
    fn connect(&mut self) -> VlcResult<()> {
        VlcLibraryHistoryDataSource::connect(self)
    }

    fn disconnect(&mut self) {
        VlcLibraryHistoryDataSource::disconnect(self);
    }
}

impl VlcLibraryCollectionViewDataSource for VlcLibraryHistoryDataSource {
    fn supplementary_detail_view_kind(&self) -> &'static str {
        SUPPLEMENTARY_DETAIL_VIEW_KIND
    }

    fn number_of_sections_in_collection_view(&self) -> usize {
        self.sections.len()
    }

    fn number_of_items_in_section(&self, section: usize) -> usize {
        self.sections
            .get(section)
            .map_or(0, |s| s.media_items.len())
    }

    fn library_item_at_index_path(&self, index_path: IndexPath) -> Option<VlcHistoryMediaItem> {
        self.sections
            .get(index_path.section)
            .and_then(|s| s.media_items.get(index_path.item))
            .cloned()
    }

    fn index_path_for_library_item(&self, library_id: i64) -> Option<IndexPath> {
        for (section_idx, section) in self.sections.iter().enumerate() {
            if let Some(item_idx) = section
                .media_items
                .iter()
                .position(|item| item.library_id == library_id)
            {
                return Some(IndexPath::new(section_idx, item_idx));
            }
        }
        None
    }

    fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<IndexPath>,
    ) -> Vec<VlcLibraryRepresentedItem> {
        index_paths
            .iter()
            .filter_map(|&path| {
                self.library_item_at_index_path(path).map(|item| {
                    VlcLibraryRepresentedItem::for_media_item(&item, ParentGroupType::Unknown)
                })
            })
            .collect()
    }

    fn reload_data(&mut self) -> VlcResult<()> {
        VlcLibraryHistoryDataSource::reload_data(self)
    }
}

impl VlcLibraryTableViewDataSource for VlcLibraryHistoryDataSource {
    fn current_parent_type(&self) -> ParentGroupType {
        ParentGroupType::Unknown
    }

    fn number_of_rows_in_table_view(&self) -> usize {
        self.table_rows.len()
    }

    fn row_for_library_item(&self, library_id: i64) -> Option<usize> {
        let index_path = self.index_path_for_library_item(library_id)?;
        self.table_rows
            .iter()
            .position(|entry| *entry == TableRowEntry::Item(index_path))
    }

    fn library_item_at_row(&self, row: usize) -> Option<VlcHistoryMediaItem> {
        match self.table_rows.get(row).copied() {
            Some(TableRowEntry::Item(path)) => self.library_item_at_index_path(path),
            _ => None,
        }
    }
}

impl VlcLibrarySectionedTableViewDataSource for VlcLibraryHistoryDataSource {
    fn is_header_row(&self, row: usize) -> bool {
        matches!(self.table_rows.get(row), Some(TableRowEntry::Header { .. }))
    }

    fn title_for_row(&self, row: usize) -> String {
        match self.table_rows.get(row) {
            Some(TableRowEntry::Header { section }) => self
                .sections
                .get(*section)
                .map(|s| s.title_with_now(self.now_tick))
                .unwrap_or_default(),
            _ => String::new(),
        }
    }

    fn represented_item_for_header_row(&self, row: usize) -> Option<VlcLibraryRepresentedItem> {
        let section_idx = match self.table_rows.get(row) {
            Some(TableRowEntry::Header { section }) => *section,
            _ => return None,
        };
        let section = self.sections.get(section_idx)?;
        Some(VlcLibraryRepresentedItem::for_group(
            self.title_for_row(row),
            section.media_items.clone(),
            ParentGroupType::Unknown,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn tick_for_day(day: i64, offset_sec: i64) -> VlcTick {
        vlc_tick_from_sec(day * SECONDS_PER_DAY + offset_sec)
    }

    #[test]
    fn connect_groups_sections_and_invokes_data_changed_handler() {
        let now_tick = tick_for_day(100, 3_600);
        let items = vec![
            VlcHistoryMediaItem::new(10, "Clip Today", tick_for_day(100, 1_800)),
            VlcHistoryMediaItem::new(20, "Clip Yesterday", tick_for_day(99, 7_200)),
            VlcHistoryMediaItem::new(30, "Clip Today 2", tick_for_day(100, 900)),
        ];
        let model = Arc::new(Mutex::new(VlcLibraryModel::new(items)));
        let callback_hits = Arc::new(AtomicUsize::new(0));
        let callback_hits_clone = Arc::clone(&callback_hits);

        let mut ds = VlcLibraryHistoryDataSource::with_now_tick(now_tick);
        ds.set_library_model(Some(model)).unwrap();
        ds.set_data_changed_handler(Some(Arc::new(move || {
            callback_hits_clone.fetch_add(1, Ordering::SeqCst);
        })));

        assert!(!ds.is_connected());
        ds.connect().unwrap();
        assert!(ds.is_connected());
        assert_eq!(callback_hits.load(Ordering::SeqCst), 1);

        assert_eq!(ds.number_of_sections_in_collection_view(), 2);
        assert_eq!(ds.number_of_items_in_section(0), 2);
        assert_eq!(ds.number_of_items_in_section(1), 1);
        assert_eq!(ds.number_of_rows_in_table_view(), 5);

        assert!(ds.is_header_row(0));
        assert_eq!(ds.title_for_row(0), "Today");
        assert!(!ds.is_header_row(1));
        assert_eq!(ds.title_for_row(1), "");
        assert!(ds.is_header_row(3));
        assert_eq!(ds.title_for_row(3), "Yesterday");

        let header_group = ds.represented_item_for_header_row(0).unwrap();
        assert_eq!(header_group.display_string, "Today");
        assert_eq!(header_group.media_items.len(), 2);
        assert_eq!(ds.represented_item_for_header_row(1), None);
    }

    #[test]
    fn switching_active_view_and_reloading_preserves_selection() {
        let now_tick = tick_for_day(50, 1_000);
        let model = Arc::new(Mutex::new(VlcLibraryModel::new(vec![
            VlcHistoryMediaItem::new(101, "Alpha", tick_for_day(50, 500)),
            VlcHistoryMediaItem::new(202, "Beta", tick_for_day(49, 500)),
        ])));
        let collection_view = Arc::new(Mutex::new(VlcCollectionViewState::default()));
        let table_view = Arc::new(Mutex::new(VlcTableViewState::default()));

        let mut ds = VlcLibraryHistoryDataSource::with_now_tick(now_tick);
        collection_view.lock().unwrap().bind_data_source(ds.id());
        table_view.lock().unwrap().bind_data_source(ds.id());
        ds.set_library_model(Some(Arc::clone(&model))).unwrap();
        ds.set_collection_view(Some(Arc::downgrade(&collection_view)));
        ds.set_table_view(Some(Arc::downgrade(&table_view)));
        ds.connect().unwrap();

        let beta_path = ds.index_path_for_library_item(202).unwrap();
        assert_eq!(beta_path, IndexPath::new(1, 0));
        {
            let mut cv = collection_view.lock().unwrap();
            cv.selection_index_paths.insert(beta_path);
            cv.expand_detail_section_at(beta_path);
        }

        ds.set_table_view_active(true);
        let expected_beta_row = ds.row_for_library_item(202).unwrap();
        assert_eq!(expected_beta_row, 3);
        assert!(
            table_view
                .lock()
                .unwrap()
                .selected_row_indexes
                .contains(&expected_beta_row)
        );

        ds.set_table_view_active(false);
        // Prepending a newer day shifts Beta from section 1 to section 2, but ID selection survives.
        model.lock().unwrap().reset_history(vec![
            VlcHistoryMediaItem::new(303, "Gamma", tick_for_day(51, 100)),
            VlcHistoryMediaItem::new(101, "Alpha", tick_for_day(50, 500)),
            VlcHistoryMediaItem::new(202, "Beta", tick_for_day(49, 500)),
        ]);
        ds.reload_data().unwrap();

        let shifted_beta_path = ds.index_path_for_library_item(202).unwrap();
        assert_eq!(shifted_beta_path, IndexPath::new(2, 0));
        let cv = collection_view.lock().unwrap();
        assert!(cv.selection_index_paths.contains(&shifted_beta_path));
        assert_eq!(cv.expanded_detail_index_path, Some(shifted_beta_path));
    }

    #[test]
    fn double_click_action_plays_clicked_table_row_only_for_table_sender() {
        let model = Arc::new(Mutex::new(VlcLibraryModel::new(vec![
            VlcHistoryMediaItem::new(77, "Concert", tick_for_day(10, 42)),
        ])));
        let table_view = Arc::new(Mutex::new(VlcTableViewState {
            clicked_row: Some(1),
            ..Default::default()
        }));

        let mut ds = VlcLibraryHistoryDataSource::with_now_tick(tick_for_day(10, 100));
        table_view.lock().unwrap().bind_data_source(ds.id());
        ds.set_library_model(Some(Arc::clone(&model))).unwrap();
        ds.set_table_view(Some(Arc::downgrade(&table_view)));
        ds.connect().unwrap();

        assert_eq!(ds.double_click_action(DoubleClickSender::CollectionView), None);
        let played = ds
            .double_click_action(DoubleClickSender::TableView)
            .expect("expected item for clicked media row");
        assert_eq!(played.library_id, Some(77));
        assert_eq!(played.parent_type, ParentGroupType::Unknown);
        assert_eq!(model.lock().unwrap().played_item_ids, vec![77]);

        // Clicking a header row (row 0) does not trigger playback.
        table_view.lock().unwrap().clicked_row = Some(0);
        assert_eq!(ds.double_click_action(DoubleClickSender::TableView), None);
    }

    #[test]
    fn reload_rejects_mismatched_view_data_source_and_model_swap_keeps_connection() {
        let model_a = Arc::new(Mutex::new(VlcLibraryModel::new(vec![
            VlcHistoryMediaItem::new(1, "One", tick_for_day(5, 10)),
        ])));
        let model_b = Arc::new(Mutex::new(VlcLibraryModel::new(vec![
            VlcHistoryMediaItem::new(2, "Two", tick_for_day(5, 20)),
        ])));
        let foreign_cv = Arc::new(Mutex::new(VlcCollectionViewState {
            data_source_id: Some(999_999),
            ..Default::default()
        }));

        let mut ds = VlcLibraryHistoryDataSource::with_now_tick(tick_for_day(5, 30));
        ds.set_library_model(Some(model_a)).unwrap();
        ds.connect().unwrap();
        assert!(ds.is_connected());

        ds.set_library_model(Some(model_b)).unwrap();
        assert!(ds.is_connected());
        assert_eq!(
            ds.library_item_at_index_path(IndexPath::new(0, 0))
                .map(|m| m.library_id),
            Some(2)
        );
        assert_eq!(
            ds.supplementary_detail_view_kind(),
            SUPPLEMENTARY_DETAIL_VIEW_KIND
        );

        ds.set_collection_view(Some(Arc::downgrade(&foreign_cv)));
        let err = ds.reload_data().unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
