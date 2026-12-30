//! Pure-Rust port of `modules/gui/macosx/library/search-library/VLCLibrarySearchDataSource.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Authors: Claudio Cambra `<developer@claudiocambra.com>`
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!
//! Defines the macOS library search data source interface (`VLCLibrarySearchDataSource`),
//! its reload notification identifier, view-mode segments, and the sectioned table /
//! collection-view data-source contracts.

use std::collections::{BTreeSet, HashMap};

use crate::prelude::*;

/// Notification name posted whenever [`VlcLibrarySearchDataSource::reload_data`] completes.
pub const VLC_LIBRARY_SEARCH_DATA_SOURCE_DID_RELOAD_NOTIFICATION: &str =
    "VLCLibrarySearchDataSourceDidReloadNotification";

/// Exact upstream notification symbol alias for `VLCLibrarySearchDataSourceDidReloadNotification`.
#[allow(non_upper_case_globals)]
pub const VLCLibrarySearchDataSourceDidReloadNotification: &str =
    VLC_LIBRARY_SEARCH_DATA_SOURCE_DID_RELOAD_NOTIFICATION;

/// Supplementary detail-view kind identifier for generic media items.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";

/// Supplementary detail-view kind identifier for albums / media-item lists.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewKind";

/// Supplementary detail-view kind identifier for audio groups.
pub const VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewKind";

/// Unique media-library item identifier (`libraryID`).
pub type LibraryItemId = i64;

/// View mode segments mirrored from `VLCLibraryViewModeSegment` (`VLCLibraryWindow.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(isize)]
pub enum VlcLibraryViewModeSegment {
    /// Lower sentinel (`VLCLibrarySmallestSentinelViewModeSegment = -1`).
    SmallestSentinel = -1,
    /// Grid collection-view presentation (`VLCLibraryGridViewModeSegment = 0`).
    #[default]
    Grid = 0,
    /// Sectioned list table-view presentation (`VLCLibraryListViewModeSegment = 1`).
    List = 1,
    /// Upper sentinel (`VLCLibraryLargestSentinelViewModeSegment = 2`).
    LargestSentinel = 2,
}

impl VlcLibraryViewModeSegment {
    /// Converts a raw integer segment index into a [`VlcLibraryViewModeSegment`].
    pub const fn from_raw(value: isize) -> Option<Self> {
        match value {
            -1 => Some(Self::SmallestSentinel),
            0 => Some(Self::Grid),
            1 => Some(Self::List),
            2 => Some(Self::LargestSentinel),
            _ => None,
        }
    }

    /// Returns `true` when the segment represents a selectable display mode (`Grid` or `List`).
    pub const fn is_valid_mode(self) -> bool {
        matches!(self, Self::Grid | Self::List)
    }
}

/// Classification of a media library item used to choose supplementary detail views.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibraryMediaKind {
    #[default]
    MediaItem,
    Album,
    AudioGroup,
}

/// Section/item coordinate mirroring `NSIndexPath` for `NSCollectionView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct LibraryIndexPath {
    pub section: usize,
    pub item: usize,
}

impl LibraryIndexPath {
    /// Constructs a new `(section, item)` index path.
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Searchable media-library entry mirroring `id<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibrarySearchItem {
    pub library_id: LibraryItemId,
    pub title: String,
    pub kind: LibraryMediaKind,
    pub media_item_count: usize,
}

impl LibrarySearchItem {
    /// Creates a new search result item with at least one underlying media item.
    pub fn new(
        library_id: LibraryItemId,
        title: impl Into<String>,
        kind: LibraryMediaKind,
        media_item_count: usize,
    ) -> Self {
        Self {
            library_id,
            title: title.into(),
            kind,
            media_item_count,
        }
    }
}

/// Represented wrapper mirroring `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: Option<LibrarySearchItem>,
    pub parent_title: String,
    pub position_in_parent: usize,
    pub is_group_header: bool,
}

/// Search provider contract mirroring `@class VLCLibrarySearchProvider`.
pub trait VlcLibrarySearchProvider {
    /// Display title shown in section headers for this provider.
    fn display_title(&self) -> &str;

    /// Current matched items held by this provider.
    fn results(&self) -> &[LibrarySearchItem];

    /// Begins searching this provider for `query`.
    fn search_for_string(&mut self, query: &str);

    /// Clears all active query results in this provider.
    fn clear_search(&mut self);
}

/// Default in-memory search provider implementation for standalone and tested usage.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BasicSearchProvider {
    display_title: String,
    catalog: Vec<LibrarySearchItem>,
    results: Vec<LibrarySearchItem>,
    last_query: Option<String>,
}

impl BasicSearchProvider {
    /// Creates a provider backed by an in-memory `catalog`.
    pub fn new(display_title: impl Into<String>, catalog: Vec<LibrarySearchItem>) -> Self {
        Self {
            display_title: display_title.into(),
            catalog,
            results: Vec::new(),
            last_query: None,
        }
    }

    /// Returns the most recent query string submitted to this provider, if any.
    pub fn last_query(&self) -> Option<&str> {
        self.last_query.as_deref()
    }
}

impl VlcLibrarySearchProvider for BasicSearchProvider {
    fn display_title(&self) -> &str {
        &self.display_title
    }

    fn results(&self) -> &[LibrarySearchItem] {
        &self.results
    }

    fn search_for_string(&mut self, query: &str) {
        self.last_query = Some(query.to_owned());
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            self.results.clear();
            return;
        }
        self.results = self
            .catalog
            .iter()
            .filter(|item| item.title.to_ascii_lowercase().contains(&needle))
            .cloned()
            .collect();
    }

    fn clear_search(&mut self) {
        self.last_query = None;
        self.results.clear();
    }
}

/// Weakly-coupled collection-view target state mirroring `NSCollectionView *collectionView`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LibraryCollectionViewState {
    pub selection_index_paths: BTreeSet<LibraryIndexPath>,
    pub reload_count: u64,
    pub layout_reset_count: u64,
}

/// Weakly-coupled table-view target state mirroring `NSTableView *tableView`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LibraryTableViewState {
    pub selected_rows: BTreeSet<usize>,
    pub reload_count: u64,
    pub deselect_all_count: u64,
}

/// Flattened row descriptor mirroring `VLCLibrarySearchFlattenedRow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LibrarySearchFlattenedRow {
    pub is_header: bool,
    pub provider_index: usize,
    pub item_index: Option<usize>,
}

impl LibrarySearchFlattenedRow {
    /// Constructs a section header row for `provider_index`.
    pub const fn header_for_provider(provider_index: usize) -> Self {
        Self {
            is_header: true,
            provider_index,
            item_index: None,
        }
    }

    /// Constructs a media item row at `item_index` within `provider_index`.
    pub const fn item_at_index(item_index: usize, provider_index: usize) -> Self {
        Self {
            is_header: false,
            provider_index,
            item_index: Some(item_index),
        }
    }
}

/// Base data-source lifecycle contract mirroring `@protocol VLCLibraryDataSource`.
pub trait VlcLibraryDataSource {
    /// Connects observers to underlying providers.
    fn connect(&mut self);

    /// Disconnects observers from underlying providers.
    fn disconnect(&mut self);

    /// Returns whether observers are currently connected.
    fn is_connected(&self) -> bool;
}

/// Collection-view data-source contract mirroring `@protocol VLCLibraryCollectionViewDataSource`.
pub trait VlcLibraryCollectionViewDataSource: VlcLibraryDataSource {
    /// Returns the supplementary detail view kind for the active selection.
    fn supplementary_detail_view_kind(&self) -> &'static str;

    /// Returns the number of visible provider sections.
    fn number_of_sections(&self) -> usize;

    /// Returns the number of items inside `section`.
    fn number_of_items_in_section(&self, section: usize) -> VlcResult<usize>;

    /// Looks up the item at `index_path`, returning `None` if out of range.
    fn library_item_at_index_path(&self, index_path: LibraryIndexPath) -> Option<&LibrarySearchItem>;

    /// Finds the index path of the first item matching `library_id`.
    fn index_path_for_library_item(&self, library_id: LibraryItemId) -> Option<LibraryIndexPath>;

    /// Builds represented items for every valid path in `index_paths`.
    fn represented_items_at_index_paths(
        &self,
        index_paths: &[LibraryIndexPath],
    ) -> Vec<VlcLibraryRepresentedItem>;

    /// Rebuilds cached indices/rows and notifies attached views.
    fn reload_data(&mut self);
}

/// Sectioned table-view data-source contract mirroring `@protocol VLCLibrarySectionedTableViewDataSource`.
pub trait VlcLibrarySectionedTableViewDataSource: VlcLibraryDataSource {
    /// Total number of flattened rows (headers + items).
    fn number_of_rows(&self) -> usize;

    /// Returns `true` if `row` is a section header.
    fn is_header_row(&self, row: usize) -> VlcResult<bool>;

    /// Returns the provider display title for `row`.
    fn title_for_row(&self, row: usize) -> VlcResult<&str>;

    /// Returns a represented group item when `row` is a header row.
    fn represented_item_for_header_row(
        &self,
        row: usize,
    ) -> VlcResult<Option<VlcLibraryRepresentedItem>>;

    /// Returns the media item at non-header `row`.
    fn library_item_at_row(&self, row: usize) -> VlcResult<&LibrarySearchItem>;

    /// Returns the represented item for `row` (header or media item).
    fn represented_item_at_row(&self, row: usize) -> VlcResult<VlcLibraryRepresentedItem>;

    /// Finds the flattened row index for `library_id`, if visible.
    fn row_for_library_item(&self, library_id: LibraryItemId) -> Option<usize>;
}

/// Pure-Rust port of `VLCLibrarySearchDataSource`.
#[derive(Debug, Clone)]
pub struct VlcLibrarySearchDataSource<P: VlcLibrarySearchProvider = BasicSearchProvider> {
    providers: Vec<P>,
    visible_provider_indices: Vec<usize>,
    flattened_rows: Vec<LibrarySearchFlattenedRow>,
    cached_provider_media_counts: HashMap<String, usize>,
    pending_provider_count: usize,
    clearing_search: bool,
    connected: bool,
    searching: bool,
    view_mode: VlcLibraryViewModeSegment,
    /// Optional attached collection view state (`@property collectionView`).
    pub collection_view: Option<LibraryCollectionViewState>,
    /// Optional attached table view state (`@property tableView`).
    pub table_view: Option<LibraryTableViewState>,
    did_reload_notification_count: u64,
}

impl<P: VlcLibrarySearchProvider> VlcLibrarySearchDataSource<P> {
    /// Initializes a search data source with `providers` and connects observers
    /// (`initWithProviders:`).
    pub fn with_providers(providers: Vec<P>) -> Self {
        let mut instance = Self {
            providers,
            visible_provider_indices: Vec::new(),
            flattened_rows: Vec::new(),
            cached_provider_media_counts: HashMap::new(),
            pending_provider_count: 0,
            clearing_search: false,
            connected: false,
            searching: false,
            view_mode: VlcLibraryViewModeSegment::Grid,
            collection_view: None,
            table_view: None,
            did_reload_notification_count: 0,
        };
        instance.connect();
        instance
    }

    /// Returns the current display mode (`@property viewMode`).
    pub const fn view_mode(&self) -> VlcLibraryViewModeSegment {
        self.view_mode
    }

    /// Updates the display mode and reloads data when the mode changes (`setViewMode:`).
    pub fn set_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        if self.view_mode == view_mode {
            return;
        }
        self.view_mode = view_mode;
        self.reload_data();
    }

    /// Returns `true` while one or more providers have pending search results (`@property searching`).
    pub const fn is_searching(&self) -> bool {
        self.searching
    }

    /// Returns the registered search providers.
    pub fn providers(&self) -> &[P] {
        &self.providers
    }

    /// Mutable access to registered search providers.
    pub fn providers_mut(&mut self) -> &mut [P] {
        &mut self.providers
    }

    /// Returns indices of providers that currently have non-empty results.
    pub fn visible_provider_indices(&self) -> &[usize] {
        &self.visible_provider_indices
    }

    /// Returns the flattened table-view rows computed for list mode.
    pub fn flattened_rows(&self) -> &[LibrarySearchFlattenedRow] {
        &self.flattened_rows
    }

    /// Returns how many times `VLCLibrarySearchDataSourceDidReloadNotification` has been emitted.
    pub const fn did_reload_notification_count(&self) -> u64 {
        self.did_reload_notification_count
    }

    /// Returns the cached total media-item count for a visible provider title.
    pub fn cached_provider_media_count(&self, display_title: &str) -> Option<usize> {
        self.cached_provider_media_counts.get(display_title).copied()
    }

    /// Starts a search across all providers (`searchForString:`).
    ///
    /// Sets `searching` to `true` when at least one provider exists and dispatches
    /// the query to each provider.
    pub fn search_for_string(&mut self, query: &str) {
        self.pending_provider_count = self.providers.len();
        self.searching = self.pending_provider_count > 0;
        for idx in 0..self.providers.len() {
            self.providers[idx].search_for_string(query);
            self.notify_provider_results_updated();
        }
    }

    /// Clears results across all providers and reloads (`clearSearch`).
    pub fn clear_search(&mut self) {
        self.pending_provider_count = 0;
        self.searching = false;
        self.clearing_search = true;
        for provider in &mut self.providers {
            provider.clear_search();
        }
        self.clearing_search = false;
        self.reload_data();
    }

    /// Processes a provider update notification (`providerResultsUpdated:`).
    pub fn notify_provider_results_updated(&mut self) {
        if self.clearing_search || !self.connected {
            return;
        }
        if self.pending_provider_count > 0 {
            self.pending_provider_count -= 1;
        }
        if self.pending_provider_count == 0 {
            self.searching = false;
        }
        self.reload_data();
    }

    /// Recomputes visible provider indices and flattened rows, resets selections,
    /// triggers view reloads, and increments the reload notification counter (`reloadData`).
    pub fn reload_data(&mut self) {
        if let Some(cv) = self.collection_view.as_mut() {
            cv.layout_reset_count = cv.layout_reset_count.saturating_add(1);
            cv.selection_index_paths.clear();
        }
        if let Some(tv) = self.table_view.as_mut() {
            tv.selected_rows.clear();
            tv.deselect_all_count = tv.deselect_all_count.saturating_add(1);
        }

        self.visible_provider_indices = self
            .providers
            .iter()
            .enumerate()
            .filter_map(|(idx, p)| (!p.results().is_empty()).then_some(idx))
            .collect();

        self.cached_provider_media_counts.clear();
        for &provider_idx in &self.visible_provider_indices {
            let provider = &self.providers[provider_idx];
            let total_media: usize = provider
                .results()
                .iter()
                .map(|item| item.media_item_count)
                .sum();
            self.cached_provider_media_counts
                .insert(provider.display_title().to_owned(), total_media);
        }

        if self.view_mode == VlcLibraryViewModeSegment::Grid {
            if let Some(cv) = self.collection_view.as_mut() {
                cv.reload_count = cv.reload_count.saturating_add(1);
            }
        } else {
            let mut rows = Vec::new();
            for &provider_idx in &self.visible_provider_indices {
                rows.push(LibrarySearchFlattenedRow::header_for_provider(provider_idx));
                let result_count = self.providers[provider_idx].results().len();
                for item_idx in 0..result_count {
                    rows.push(LibrarySearchFlattenedRow::item_at_index(
                        item_idx,
                        provider_idx,
                    ));
                }
            }
            self.flattened_rows = rows;
            if let Some(tv) = self.table_view.as_mut() {
                tv.reload_count = tv.reload_count.saturating_add(1);
            }
        }

        self.did_reload_notification_count = self.did_reload_notification_count.saturating_add(1);
    }

    fn provider_for_visible_section(&self, visible_section: usize) -> VlcResult<&P> {
        let &provider_idx = self.visible_provider_indices.get(visible_section).ok_or_else(|| {
            VlcError::InvalidArg(format!("visible section {visible_section} out of range"))
        })?;
        self.providers.get(provider_idx).ok_or_else(|| {
            VlcError::InvalidArg(format!("provider index {provider_idx} out of range"))
        })
    }

    fn flattened_media_item_offset(&self, result_index: usize, provider: &P) -> usize {
        provider
            .results()
            .iter()
            .take(result_index)
            .map(|item| item.media_item_count)
            .sum()
    }

    fn represented_item_for_result(
        &self,
        item: &LibrarySearchItem,
        position: usize,
        provider: &P,
    ) -> VlcLibraryRepresentedItem {
        VlcLibraryRepresentedItem {
            item: Some(item.clone()),
            parent_title: provider.display_title().to_owned(),
            position_in_parent: self.flattened_media_item_offset(position, provider),
            is_group_header: false,
        }
    }
}

impl<P: VlcLibrarySearchProvider> VlcLibraryDataSource for VlcLibrarySearchDataSource<P> {
    fn connect(&mut self) {
        self.connected = true;
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }

    fn is_connected(&self) -> bool {
        self.connected
    }
}

impl<P: VlcLibrarySearchProvider> VlcLibraryCollectionViewDataSource
    for VlcLibrarySearchDataSource<P>
{
    fn supplementary_detail_view_kind(&self) -> &'static str {
        let Some(cv) = self.collection_view.as_ref() else {
            return VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND;
        };
        let Some(&selected_path) = cv.selection_index_paths.iter().next() else {
            return VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND;
        };
        match self.library_item_at_index_path(selected_path).map(|i| i.kind) {
            Some(LibraryMediaKind::Album) => {
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND
            }
            Some(LibraryMediaKind::AudioGroup) => {
                VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND
            }
            _ => VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
        }
    }

    fn number_of_sections(&self) -> usize {
        self.visible_provider_indices.len()
    }

    fn number_of_items_in_section(&self, section: usize) -> VlcResult<usize> {
        Ok(self.provider_for_visible_section(section)?.results().len())
    }

    fn library_item_at_index_path(&self, index_path: LibraryIndexPath) -> Option<&LibrarySearchItem> {
        let &provider_idx = self.visible_provider_indices.get(index_path.section)?;
        let provider = self.providers.get(provider_idx)?;
        provider.results().get(index_path.item)
    }

    fn index_path_for_library_item(&self, library_id: LibraryItemId) -> Option<LibraryIndexPath> {
        for (visible_idx, &provider_idx) in self.visible_provider_indices.iter().enumerate() {
            let provider = self.providers.get(provider_idx)?;
            for (item_idx, item) in provider.results().iter().enumerate() {
                if item.library_id == library_id {
                    return Some(LibraryIndexPath::new(visible_idx, item_idx));
                }
            }
        }
        None
    }

    fn represented_items_at_index_paths(
        &self,
        index_paths: &[LibraryIndexPath],
    ) -> Vec<VlcLibraryRepresentedItem> {
        let mut out = Vec::with_capacity(index_paths.len());
        for &index_path in index_paths {
            if let Some(item) = self.library_item_at_index_path(index_path) {
                if let Ok(provider) = self.provider_for_visible_section(index_path.section) {
                    out.push(self.represented_item_for_result(item, index_path.item, provider));
                }
            }
        }
        out
    }

    fn reload_data(&mut self) {
        VlcLibrarySearchDataSource::reload_data(self);
    }
}

impl<P: VlcLibrarySearchProvider> VlcLibrarySectionedTableViewDataSource
    for VlcLibrarySearchDataSource<P>
{
    fn number_of_rows(&self) -> usize {
        self.flattened_rows.len()
    }

    fn is_header_row(&self, row: usize) -> VlcResult<bool> {
        let flat_row = self
            .flattened_rows
            .get(row)
            .ok_or_else(|| VlcError::InvalidArg(format!("row {row} out of range")))?;
        Ok(flat_row.is_header)
    }

    fn title_for_row(&self, row: usize) -> VlcResult<&str> {
        let flat_row = self
            .flattened_rows
            .get(row)
            .ok_or_else(|| VlcError::InvalidArg(format!("row {row} out of range")))?;
        let provider = self
            .providers
            .get(flat_row.provider_index)
            .ok_or_else(|| VlcError::NoObj)?;
        Ok(provider.display_title())
    }

    fn represented_item_for_header_row(
        &self,
        row: usize,
    ) -> VlcResult<Option<VlcLibraryRepresentedItem>> {
        let flat_row = self
            .flattened_rows
            .get(row)
            .ok_or_else(|| VlcError::InvalidArg(format!("row {row} out of range")))?;
        if !flat_row.is_header {
            return Err(VlcError::InvalidArg(format!("row {row} is not a header row")));
        }
        let provider = self
            .providers
            .get(flat_row.provider_index)
            .ok_or(VlcError::NoObj)?;
        if provider.results().is_empty() {
            return Ok(None);
        }
        Ok(Some(VlcLibraryRepresentedItem {
            item: None,
            parent_title: provider.display_title().to_owned(),
            position_in_parent: 0,
            is_group_header: true,
        }))
    }

    fn library_item_at_row(&self, row: usize) -> VlcResult<&LibrarySearchItem> {
        let flat_row = self
            .flattened_rows
            .get(row)
            .ok_or_else(|| VlcError::InvalidArg(format!("row {row} out of range")))?;
        let item_idx = flat_row
            .item_index
            .ok_or_else(|| VlcError::InvalidArg(format!("row {row} is a header row")))?;
        let provider = self
            .providers
            .get(flat_row.provider_index)
            .ok_or(VlcError::NoObj)?;
        provider
            .results()
            .get(item_idx)
            .ok_or_else(|| VlcError::NotFound(format!("item index {item_idx}")))
    }

    fn represented_item_at_row(&self, row: usize) -> VlcResult<VlcLibraryRepresentedItem> {
        if self.is_header_row(row)? {
            return self
                .represented_item_for_header_row(row)?
                .ok_or(VlcError::NoObj);
        }
        let flat_row = self.flattened_rows[row];
        let item_idx = flat_row
            .item_index
            .ok_or_else(|| VlcError::InvalidArg(format!("row {row} missing item index")))?;
        let provider = &self.providers[flat_row.provider_index];
        let item = provider
            .results()
            .get(item_idx)
            .ok_or_else(|| VlcError::NotFound(format!("item index {item_idx}")))?;
        Ok(self.represented_item_for_result(item, item_idx, provider))
    }

    fn row_for_library_item(&self, library_id: LibraryItemId) -> Option<usize> {
        for (row_idx, flat_row) in self.flattened_rows.iter().enumerate() {
            if flat_row.is_header {
                continue;
            }
            let item_idx = flat_row.item_index?;
            let provider = self.providers.get(flat_row.provider_index)?;
            if let Some(item) = provider.results().get(item_idx) {
                if item.library_id == library_id {
                    return Some(row_idx);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_providers() -> Vec<BasicSearchProvider> {
        vec![
            BasicSearchProvider::new(
                "Videos",
                vec![
                    LibrarySearchItem::new(101, "Big Buck Bunny", LibraryMediaKind::MediaItem, 1),
                    LibrarySearchItem::new(102, "Sintel Trailer", LibraryMediaKind::MediaItem, 1),
                ],
            ),
            BasicSearchProvider::new(
                "Albums",
                vec![
                    LibrarySearchItem::new(201, "Bunny Soundtrack", LibraryMediaKind::Album, 12),
                    LibrarySearchItem::new(202, "Ambient Mix", LibraryMediaKind::AudioGroup, 5),
                ],
            ),
        ]
    }

    #[test]
    fn constants_and_view_mode_sentinels_match_upstream() {
        assert_eq!(
            VLC_LIBRARY_SEARCH_DATA_SOURCE_DID_RELOAD_NOTIFICATION,
            "VLCLibrarySearchDataSourceDidReloadNotification"
        );
        assert_eq!(
            VLCLibrarySearchDataSourceDidReloadNotification,
            VLC_LIBRARY_SEARCH_DATA_SOURCE_DID_RELOAD_NOTIFICATION
        );
        assert_eq!(VlcLibraryViewModeSegment::SmallestSentinel as isize, -1);
        assert_eq!(VlcLibraryViewModeSegment::Grid as isize, 0);
        assert_eq!(VlcLibraryViewModeSegment::List as isize, 1);
        assert_eq!(VlcLibraryViewModeSegment::LargestSentinel as isize, 2);
        assert!(VlcLibraryViewModeSegment::Grid.is_valid_mode());
        assert!(!VlcLibraryViewModeSegment::SmallestSentinel.is_valid_mode());
        assert_eq!(
            VlcLibraryViewModeSegment::from_raw(1),
            Some(VlcLibraryViewModeSegment::List)
        );
        assert_eq!(VlcLibraryViewModeSegment::from_raw(99), None);
    }

    #[test]
    fn search_populates_sections_and_flattened_rows_in_list_mode() {
        let mut ds = VlcLibrarySearchDataSource::with_providers(sample_providers());
        ds.collection_view = Some(LibraryCollectionViewState::default());
        ds.table_view = Some(LibraryTableViewState::default());

        ds.set_view_mode(VlcLibraryViewModeSegment::List);
        ds.search_for_string("bunny");

        assert!(!ds.is_searching());
        assert_eq!(ds.number_of_sections(), 2);
        assert_eq!(ds.number_of_items_in_section(0).unwrap(), 1);
        assert_eq!(ds.number_of_items_in_section(1).unwrap(), 1);

        // List layout: [Videos header, Big Buck Bunny, Albums header, Bunny Soundtrack]
        assert_eq!(ds.number_of_rows(), 4);
        assert_eq!(ds.is_header_row(0), Ok(true));
        assert_eq!(ds.title_for_row(0), Ok("Videos"));
        assert_eq!(ds.is_header_row(1), Ok(false));
        assert_eq!(ds.library_item_at_row(1).unwrap().library_id, 101);
        assert_eq!(ds.row_for_library_item(201), Some(3));
        assert_eq!(
            ds.index_path_for_library_item(201),
            Some(LibraryIndexPath::new(1, 0))
        );
    }

    #[test]
    fn clear_search_resets_results_and_notifies_views() {
        let mut ds = VlcLibrarySearchDataSource::with_providers(sample_providers());
        ds.table_view = Some(LibraryTableViewState::default());
        ds.set_view_mode(VlcLibraryViewModeSegment::List);
        ds.search_for_string("bunny");
        assert_eq!(ds.number_of_rows(), 4);

        let before_notifications = ds.did_reload_notification_count();
        ds.clear_search();

        assert!(!ds.is_searching());
        assert_eq!(ds.number_of_sections(), 0);
        assert_eq!(ds.number_of_rows(), 0);
        assert_eq!(ds.did_reload_notification_count(), before_notifications + 1);
        assert!(ds.library_item_at_row(0).is_err());
    }

    #[test]
    fn supplementary_detail_view_kind_follows_selected_item_kind() {
        let mut ds = VlcLibrarySearchDataSource::with_providers(sample_providers());
        ds.collection_view = Some(LibraryCollectionViewState::default());
        ds.search_for_string("mix");

        assert_eq!(
            ds.supplementary_detail_view_kind(),
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );

        let path = ds.index_path_for_library_item(202).unwrap();
        ds.collection_view
            .as_mut()
            .unwrap()
            .selection_index_paths
            .insert(path);

        assert_eq!(
            ds.supplementary_detail_view_kind(),
            VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );
    }
}
