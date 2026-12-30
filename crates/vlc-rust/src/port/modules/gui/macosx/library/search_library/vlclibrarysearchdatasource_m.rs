//! Pure-Rust port of `modules/gui/macosx/library/search-library/VLCLibrarySearchDataSource.m`
//! (and companion header `VLCLibrarySearchDataSource.h`) from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/search-library/VLCLibrarySearchDataSource.m`
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)

use std::collections::HashMap;

use crate::prelude::*;

/// Notification posted whenever `VlcLibrarySearchDataSource` finishes reloading its data.
pub const VLC_LIBRARY_SEARCH_DATA_SOURCE_DID_RELOAD_NOTIFICATION: &str =
    "VLCLibrarySearchDataSourceDidReloadNotification";

/// Notification name emitted by a search provider when its results update.
pub const VLC_LIBRARY_SEARCH_PROVIDER_RESULTS_UPDATED: &str =
    "VLCLibrarySearchProviderResultsUpdated";

/// Collection view item reuse identifier.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCollectionViewItemIdentifier";

/// Collection view section header supplementary view reuse identifier.
pub const VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER: &str =
    "VLCLibrarySupplementaryElementViewIdentifier";

/// AppKit section header supplementary element kind.
pub const NS_COLLECTION_ELEMENT_KIND_SECTION_HEADER: &str =
    "NSCollectionElementKindSectionHeader";

/// Supplementary detail view kind for a single media item.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";

/// Supplementary detail view kind for an album / media item list.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewKind";

/// Supplementary detail view kind for an audio group.
pub const VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewKind";

/// View mode segment mirroring `VLCLibraryViewModeSegment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(isize)]
pub enum VlcLibraryViewModeSegment {
    SmallestSentinel = -1,
    #[default]
    Grid = 0,
    List = 1,
    LargestSentinel = 2,
}

/// Parent group type mirroring `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown = 0,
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

/// Concrete item classification used for supplementary detail view kind resolution.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryItemKind {
    #[default]
    MediaItem,
    Album,
    AudioGroup,
    DummyGroup,
}

/// Lightweight representation of `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryMediaItem {
    /// Creates a new media item with the given library ID and title.
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Representation of an item conforming to `VLCMediaLibraryItemProtocol`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryItem {
    pub library_id: i64,
    pub display_string: String,
    pub kind: VlcLibraryItemKind,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryItem {
    /// Creates a media library item with the given kind and underlying media items.
    pub fn new(
        library_id: i64,
        display_string: impl Into<String>,
        kind: VlcLibraryItemKind,
        media_items: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            kind,
            media_items,
            meta: VlcMeta::new(),
        }
    }

    /// Iterates over all media items contained by this item (`iterateMediaItemsWithBlock:`).
    pub fn iterate_media_items<F>(&self, mut f: F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem),
    {
        for item in &self.media_items {
            f(item);
        }
    }
}

/// Synthetic parent item grouping all media items for a search provider (`VLCMediaLibraryDummyItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryDummyItem {
    pub display_string: String,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcMediaLibraryDummyItem {
    /// Creates a dummy parent item with a display title and flattened media items.
    pub fn new(
        display_string: impl Into<String>,
        media_items: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        Self {
            display_string: display_string.into(),
            media_items,
        }
    }

    /// Converts this dummy group into a `VlcMediaLibraryItem`.
    pub fn as_library_item(&self) -> VlcMediaLibraryItem {
        VlcMediaLibraryItem::new(
            0,
            self.display_string.clone(),
            VlcLibraryItemKind::DummyGroup,
            self.media_items.clone(),
        )
    }
}

/// Represented item pairing an underlying library item with its parent context (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub parent_item: Option<VlcMediaLibraryDummyItem>,
    pub position_in_parent: usize,
}

impl VlcLibraryRepresentedItem {
    /// Mirrors `initWithItem:parentType:`.
    pub fn new(item: VlcMediaLibraryItem, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self {
            item,
            parent_type,
            parent_item: None,
            position_in_parent: 0,
        }
    }

    /// Mirrors `initWithItem:parentType:parentItem:positionInParent:`.
    pub fn with_parent(
        item: VlcMediaLibraryItem,
        parent_type: VlcMediaLibraryParentGroupType,
        parent_item: Option<VlcMediaLibraryDummyItem>,
        position_in_parent: usize,
    ) -> Self {
        Self {
            item,
            parent_type,
            parent_item,
            position_in_parent,
        }
    }
}

/// One row in the flattened table view model (`VLCLibrarySearchFlattenedRow`).
///
/// A row is either a section header (`item_index == -1`) or a media item within a provider's results.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcLibrarySearchFlattenedRow {
    pub is_header: bool,
    pub provider_index: usize,
    /// `-1` for header rows.
    pub item_index: isize,
}

impl VlcLibrarySearchFlattenedRow {
    /// Mirrors `+[VLCLibrarySearchFlattenedRow headerForProvider:]`.
    pub const fn header_for_provider(provider_index: usize) -> Self {
        Self {
            is_header: true,
            provider_index,
            item_index: -1,
        }
    }

    /// Mirrors `+[VLCLibrarySearchFlattenedRow itemAtIndex:forProvider:]`.
    pub const fn item_at_index(index: isize, provider_index: usize) -> Self {
        Self {
            is_header: false,
            provider_index,
            item_index: index,
        }
    }
}

/// Section/item coordinate mirroring `NSIndexPath` for `NSCollectionView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcIndexPath {
    pub section: usize,
    pub item: usize,
}

impl VlcIndexPath {
    /// Creates an index path for a section and item index.
    pub const fn new(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Pasteboard payload produced for a table row (`NSPasteboardItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPasteboardItem {
    pub library_id: i64,
    pub display_string: String,
}

/// Collection view item descriptor produced by `collectionView:itemForRepresentedObjectAtIndexPath:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcCollectionViewItemData {
    pub identifier: &'static str,
    pub index_path: VlcIndexPath,
    pub represented_item: VlcLibraryRepresentedItem,
}

/// Supplementary view produced by `collectionView:viewForSupplementaryElementOfKind:atIndexPath:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcSupplementaryElement {
    SectionHeader {
        identifier: &'static str,
        title: String,
    },
    DetailView {
        kind: &'static str,
        represented_item: VlcLibraryRepresentedItem,
        selected_item_index_path: VlcIndexPath,
    },
}

/// Search provider backing one section of library search results (`VLCLibrarySearchProvider`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibrarySearchProvider {
    pub display_title: String,
    pub results: Vec<VlcMediaLibraryItem>,
    pub last_query: Option<String>,
    corpus: Vec<VlcMediaLibraryItem>,
}

impl VlcLibrarySearchProvider {
    /// Creates a provider with a display title and pre-populated or searchable corpus items.
    pub fn new(display_title: impl Into<String>, corpus: Vec<VlcMediaLibraryItem>) -> Self {
        Self {
            display_title: display_title.into(),
            results: Vec::new(),
            last_query: None,
            corpus,
        }
    }

    /// Creates a provider with already-materialized results (useful for snapshots and tests).
    pub fn with_results(
        display_title: impl Into<String>,
        results: Vec<VlcMediaLibraryItem>,
    ) -> Self {
        Self {
            display_title: display_title.into(),
            corpus: results.clone(),
            results,
            last_query: None,
        }
    }

    /// Default providers corresponding to `[VLCLibrarySearchProvider defaultProviders]`.
    pub fn default_providers() -> Vec<Self> {
        vec![
            Self::new("Videos", Vec::new()),
            Self::new("Albums", Vec::new()),
            Self::new("Artists", Vec::new()),
            Self::new("Genres", Vec::new()),
            Self::new("Songs", Vec::new()),
            Self::new("Playlists", Vec::new()),
        ]
    }

    /// Filters the provider's corpus case-insensitively by `query`, mirroring `searchForString:`.
    pub fn search_for_string(&mut self, query: &str) {
        self.last_query = Some(query.to_owned());
        let trimmed = query.trim();
        if trimmed.is_empty() {
            self.results.clear();
            return;
        }
        let needle = trimmed.to_lowercase();
        self.results = self
            .corpus
            .iter()
            .filter(|item| item.display_string.to_lowercase().contains(&needle))
            .cloned()
            .collect();
    }

    /// Clears the active search results (`clearSearch`).
    pub fn clear_search(&mut self) {
        self.last_query = None;
        self.results.clear();
    }
}

/// Bookkeeping for the attached collection view and table view state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcSearchViewState {
    pub has_collection_view: bool,
    pub collection_layout_reset_count: usize,
    pub collection_selection_index_paths: Vec<VlcIndexPath>,
    pub collection_reload_count: usize,
    pub table_deselect_all_count: usize,
    pub table_reload_count: usize,
    pub did_reload_notification_count: usize,
}

/// Data source aggregating results from multiple `VlcLibrarySearchProvider` instances
/// for both grid (`NSCollectionView`) and list (`NSTableView`) presentation.
#[derive(Debug, Clone)]
pub struct VlcLibrarySearchDataSource {
    providers: Vec<VlcLibrarySearchProvider>,
    visible_provider_indices: Vec<usize>,
    flattened_rows: Vec<VlcLibrarySearchFlattenedRow>,
    cached_provider_parent_items: HashMap<String, VlcMediaLibraryDummyItem>,
    pending_provider_count: usize,
    clearing_search: bool,
    connected: bool,
    searching: bool,
    view_mode: VlcLibraryViewModeSegment,
    pub view_state: VlcSearchViewState,
}

impl Default for VlcLibrarySearchDataSource {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibrarySearchDataSource {
    /// Initializes a data source with `VlcLibrarySearchProvider::default_providers()`.
    pub fn new() -> Self {
        Self::with_providers(VlcLibrarySearchProvider::default_providers())
    }

    /// Initializes a data source with an explicit list of search providers (`initWithProviders:`).
    pub fn with_providers(providers: Vec<VlcLibrarySearchProvider>) -> Self {
        let mut ds = Self {
            providers,
            visible_provider_indices: Vec::new(),
            flattened_rows: Vec::new(),
            cached_provider_parent_items: HashMap::new(),
            pending_provider_count: 0,
            clearing_search: false,
            connected: false,
            searching: false,
            view_mode: VlcLibraryViewModeSegment::Grid,
            view_state: VlcSearchViewState {
                has_collection_view: true,
                ..VlcSearchViewState::default()
            },
        };
        ds.connect();
        ds
    }

    /// Connects notification observers for all providers (idempotent).
    pub fn connect(&mut self) {
        if self.connected {
            return;
        }
        self.connected = true;
    }

    /// Disconnects notification observers.
    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    /// Returns whether notification observation is active.
    pub const fn is_connected(&self) -> bool {
        self.connected
    }

    /// Returns whether a search is currently awaiting provider updates.
    pub const fn is_searching(&self) -> bool {
        self.searching
    }

    /// Returns the active view mode segment.
    pub const fn view_mode(&self) -> VlcLibraryViewModeSegment {
        self.view_mode
    }

    /// Returns the underlying providers slice.
    pub fn providers(&self) -> &[VlcLibrarySearchProvider] {
        &self.providers
    }

    /// Mutable access to providers for updating asynchronous search results.
    pub fn providers_mut(&mut self) -> &mut [VlcLibrarySearchProvider] {
        &mut self.providers
    }

    /// Handles `VLCLibrarySearchProviderResultsUpdated` (`providerResultsUpdated:`).
    pub fn provider_results_updated(&mut self) {
        if self.clearing_search {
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

    fn post_did_reload_notification(&mut self) {
        self.view_state.did_reload_notification_count += 1;
    }

    /// Computes indices of providers that currently have non-empty results.
    pub fn visible_provider_indices(&self) -> Vec<usize> {
        self.providers
            .iter()
            .enumerate()
            .filter_map(|(idx, provider)| (!provider.results.is_empty()).then_some(idx))
            .collect()
    }

    /// Builds flattened header + item rows for the provided visible provider indices.
    pub fn flattened_rows_for_visible_indices(
        &self,
        visible_indices: &[usize],
    ) -> Vec<VlcLibrarySearchFlattenedRow> {
        let mut rows = Vec::new();
        for &provider_index in visible_indices {
            if let Some(provider) = self.providers.get(provider_index) {
                rows.push(VlcLibrarySearchFlattenedRow::header_for_provider(
                    provider_index,
                ));
                for item_index in 0..provider.results.len() {
                    rows.push(VlcLibrarySearchFlattenedRow::item_at_index(
                        item_index as isize,
                        provider_index,
                    ));
                }
            }
        }
        rows
    }

    /// Reloads visible provider indices, flattened rows (in list mode), and view state (`reloadData`).
    pub fn reload_data(&mut self) {
        self.view_state.collection_layout_reset_count += 1;
        self.view_state.collection_selection_index_paths.clear();
        self.view_state.table_deselect_all_count += 1;

        self.visible_provider_indices = self.visible_provider_indices();
        self.cached_provider_parent_items.clear();

        if self.view_mode == VlcLibraryViewModeSegment::Grid {
            self.view_state.collection_reload_count += 1;
        } else {
            self.flattened_rows =
                self.flattened_rows_for_visible_indices(&self.visible_provider_indices);
            self.view_state.table_reload_count += 1;
        }

        self.post_did_reload_notification();
    }

    /// Dispatches a search string across all providers (`searchForString:`).
    pub fn search_for_string(&mut self, query: &str) {
        self.pending_provider_count = self.providers.len();
        self.searching = self.pending_provider_count > 0;
        for provider in &mut self.providers {
            provider.search_for_string(query);
        }
    }

    /// Clears all provider searches while suppressing intermediate reload notifications (`clearSearch`).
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

    /// Sets the view mode and reloads data if it changed (`setViewMode:`).
    pub fn set_view_mode(&mut self, view_mode: VlcLibraryViewModeSegment) {
        if self.view_mode == view_mode {
            return;
        }
        self.view_mode = view_mode;
        self.reload_data();
    }

    /// Returns the provider corresponding to a visible collection view section (`providerForVisibleSection:`).
    pub fn provider_for_visible_section(
        &self,
        visible_section: usize,
    ) -> VlcResult<&VlcLibrarySearchProvider> {
        let &provider_index = self.visible_provider_indices.get(visible_section).ok_or_else(
            || {
                VlcError::InvalidArg(format!(
                    "visibleSection {visible_section} out of range ({})",
                    self.visible_provider_indices.len()
                ))
            },
        )?;
        self.providers.get(provider_index).ok_or_else(|| {
            VlcError::InvalidArg(format!("providerIndex {provider_index} out of range"))
        })
    }

    /// Returns (and caches) a `VlcMediaLibraryDummyItem` aggregating all media items for a provider.
    pub fn dummy_parent_item_for_provider(
        &mut self,
        provider_index: usize,
    ) -> VlcResult<VlcMediaLibraryDummyItem> {
        let (title, media_items) = {
            let provider = self.providers.get(provider_index).ok_or_else(|| {
                VlcError::InvalidArg(format!("providerIndex {provider_index} out of range"))
            })?;
            if let Some(cached) = self.cached_provider_parent_items.get(&provider.display_title) {
                return Ok(cached.clone());
            }
            let mut media_items = Vec::new();
            for item in &provider.results {
                item.iterate_media_items(|media_item| {
                    media_items.push(media_item.clone());
                });
            }
            (provider.display_title.clone(), media_items)
        };

        let dummy = VlcMediaLibraryDummyItem::new(title.clone(), media_items);
        self.cached_provider_parent_items
            .insert(title, dummy.clone());
        Ok(dummy)
    }

    /// Computes the cumulative media item offset preceding `result_index` within a provider.
    pub fn flattened_media_item_offset_for_result_index(
        &self,
        result_index: usize,
        provider: &VlcLibrarySearchProvider,
    ) -> usize {
        provider
            .results
            .iter()
            .take(result_index)
            .map(|item| item.media_items.len())
            .sum()
    }

    /// Builds a `VlcLibraryRepresentedItem` for a provider result at `position`.
    pub fn represented_item_for_item(
        &mut self,
        item: VlcMediaLibraryItem,
        position: usize,
        provider_index: usize,
    ) -> VlcResult<VlcLibraryRepresentedItem> {
        let parent_item = self.dummy_parent_item_for_provider(provider_index)?;
        let provider = self.providers.get(provider_index).ok_or_else(|| {
            VlcError::InvalidArg(format!("providerIndex {provider_index} out of range"))
        })?;
        let flattened_position =
            self.flattened_media_item_offset_for_result_index(position, provider);
        Ok(VlcLibraryRepresentedItem::with_parent(
            item,
            VlcMediaLibraryParentGroupType::Unknown,
            Some(parent_item),
            flattened_position,
        ))
    }

    /// Mirrors `currentParentType`.
    pub const fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Unknown
    }

    /// Mirrors `libraryItemAtRow:forTableView:`.
    pub fn library_item_at_row(&self, row: usize) -> VlcResult<&VlcMediaLibraryItem> {
        let flat_row = self.flattened_rows.get(row).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "row {row} out of range ({})",
                self.flattened_rows.len()
            ))
        })?;
        if flat_row.is_header || flat_row.item_index < 0 {
            return Err(VlcError::InvalidArg(format!(
                "row {row} is a header row and has no library item"
            )));
        }
        let provider = self.providers.get(flat_row.provider_index).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "providerIndex {} out of range",
                flat_row.provider_index
            ))
        })?;
        provider
            .results
            .get(flat_row.item_index as usize)
            .ok_or_else(|| {
                VlcError::InvalidArg(format!(
                    "itemIndex {} out of range for provider {}",
                    flat_row.item_index, flat_row.provider_index
                ))
            })
    }

    /// Mirrors `representedItemAtRow:forTableView:`.
    pub fn represented_item_at_row(&mut self, row: usize) -> VlcResult<VlcLibraryRepresentedItem> {
        if self.is_header_row(row)? {
            return self.represented_item_for_header_row(row);
        }
        let flat_row = self.flattened_rows[row];
        let item_index = usize::try_from(flat_row.item_index)
            .map_err(|_| VlcError::InvalidArg(format!("negative itemIndex {}", flat_row.item_index)))?;
        let item = self
            .providers
            .get(flat_row.provider_index)
            .and_then(|p| p.results.get(item_index))
            .cloned()
            .ok_or_else(|| VlcError::NotFound(format!("item missing at row {row}")))?;
        self.represented_item_for_item(item, item_index, flat_row.provider_index)
    }

    /// Mirrors `rowForLibraryItem:` returning `None` in place of `NSNotFound`.
    pub fn row_for_library_item(&self, library_id: i64) -> Option<usize> {
        for (i, flat_row) in self.flattened_rows.iter().enumerate() {
            if flat_row.is_header || flat_row.item_index < 0 {
                continue;
            }
            if let Some(provider) = self.providers.get(flat_row.provider_index) {
                if let Some(item) = provider.results.get(flat_row.item_index as usize) {
                    if item.library_id == library_id {
                        return Some(i);
                    }
                }
            }
        }
        None
    }

    /// Mirrors `isHeaderRow:`.
    pub fn is_header_row(&self, row: usize) -> VlcResult<bool> {
        self.flattened_rows
            .get(row)
            .map(|flat_row| flat_row.is_header)
            .ok_or_else(|| {
                VlcError::InvalidArg(format!(
                    "row {row} out of range ({})",
                    self.flattened_rows.len()
                ))
            })
    }

    /// Mirrors `titleForRow:`.
    pub fn title_for_row(&self, row: usize) -> VlcResult<&str> {
        let flat_row = self.flattened_rows.get(row).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "row {row} out of range ({})",
                self.flattened_rows.len()
            ))
        })?;
        self.providers
            .get(flat_row.provider_index)
            .map(|p| p.display_title.as_str())
            .ok_or_else(|| {
                VlcError::InvalidArg(format!(
                    "providerIndex {} out of range",
                    flat_row.provider_index
                ))
            })
    }

    /// Mirrors `representedItemForHeaderRow:`.
    pub fn represented_item_for_header_row(
        &mut self,
        row: usize,
    ) -> VlcResult<VlcLibraryRepresentedItem> {
        if !self.is_header_row(row)? {
            return Err(VlcError::InvalidArg(format!("row {row} is not a header row")));
        }
        let provider_index = self.flattened_rows[row].provider_index;
        let has_results = self
            .providers
            .get(provider_index)
            .map(|p| !p.results.is_empty())
            .unwrap_or(false);
        if !has_results {
            return Err(VlcError::InvalidArg(format!(
                "header row {row} references provider {provider_index} with no results"
            )));
        }
        let group_item = self.dummy_parent_item_for_provider(provider_index)?;
        Ok(VlcLibraryRepresentedItem::new(
            group_item.as_library_item(),
            VlcMediaLibraryParentGroupType::Unknown,
        ))
    }

    /// Mirrors `numberOfRowsInTableView:`.
    pub fn number_of_rows_in_table_view(&self) -> usize {
        self.flattened_rows.len()
    }

    /// Mirrors `tableView:pasteboardWriterForRow:`.
    pub fn pasteboard_writer_for_row(&self, row: usize) -> VlcResult<Option<VlcPasteboardItem>> {
        if self.is_header_row(row)? {
            return Ok(None);
        }
        let item = self.library_item_at_row(row)?;
        Ok(Some(VlcPasteboardItem {
            library_id: item.library_id,
            display_string: item.display_string.clone(),
        }))
    }

    /// Mirrors `numberOfSectionsInCollectionView:`.
    pub fn number_of_sections_in_collection_view(&self) -> usize {
        self.visible_provider_indices.len()
    }

    /// Mirrors `collectionView:numberOfItemsInSection:`.
    pub fn number_of_items_in_section(&self, section: usize) -> usize {
        self.provider_for_visible_section(section)
            .map(|p| p.results.len())
            .unwrap_or(0)
    }

    /// Mirrors `collectionView:itemForRepresentedObjectAtIndexPath:`.
    pub fn collection_view_item_for_index_path(
        &mut self,
        index_path: VlcIndexPath,
    ) -> VlcResult<VlcCollectionViewItemData> {
        let provider_index = *self
            .visible_provider_indices
            .get(index_path.section)
            .ok_or_else(|| {
                VlcError::InvalidArg(format!("section {} out of range", index_path.section))
            })?;
        let item = self
            .library_item_at_index_path(index_path)
            .cloned()
            .ok_or_else(|| {
                VlcError::NotFound(format!(
                    "no item at section {} item {}",
                    index_path.section, index_path.item
                ))
            })?;
        let represented_item =
            self.represented_item_for_item(item, index_path.item, provider_index)?;
        Ok(VlcCollectionViewItemData {
            identifier: VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER,
            index_path,
            represented_item,
        })
    }

    /// Mirrors `collectionView:viewForSupplementaryElementOfKind:atIndexPath:`.
    pub fn supplementary_element_for_kind(
        &mut self,
        kind: &str,
        index_path: VlcIndexPath,
    ) -> VlcResult<Option<VlcSupplementaryElement>> {
        if kind == NS_COLLECTION_ELEMENT_KIND_SECTION_HEADER {
            let provider = self.provider_for_visible_section(index_path.section)?;
            return Ok(Some(VlcSupplementaryElement::SectionHeader {
                identifier: VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER,
                title: provider.display_title.clone(),
            }));
        }

        let matched_kind = if kind == VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND {
            Some(VlcLibraryCollectionViewDetailKind::MediaItem)
        } else if kind == VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND {
            Some(VlcLibraryCollectionViewDetailKind::MediaItemList)
        } else if kind == VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND {
            Some(VlcLibraryCollectionViewDetailKind::AudioGroup)
        } else {
            None
        };

        if let Some(detail_kind) = matched_kind {
            let provider_index = *self
                .visible_provider_indices
                .get(index_path.section)
                .ok_or_else(|| {
                    VlcError::InvalidArg(format!("section {} out of range", index_path.section))
                })?;
            let item = self
                .library_item_at_index_path(index_path)
                .cloned()
                .ok_or_else(|| {
                    VlcError::NotFound(format!(
                        "no item at section {} item {}",
                        index_path.section, index_path.item
                    ))
                })?;
            let represented_item =
                self.represented_item_for_item(item, index_path.item, provider_index)?;
            return Ok(Some(VlcSupplementaryElement::DetailView {
                kind: detail_kind.as_str(),
                represented_item,
                selected_item_index_path: index_path,
            }));
        }

        Ok(None)
    }

    /// Mirrors `supplementaryDetailViewKind`.
    pub fn supplementary_detail_view_kind(&self) -> &'static str {
        if !self.view_state.has_collection_view {
            return VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND;
        }
        let Some(&selected_index_path) = self.view_state.collection_selection_index_paths.first() else {
            return VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND;
        };
        let Some(item) = self.library_item_at_index_path(selected_index_path) else {
            return VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND;
        };
        match item.kind {
            VlcLibraryItemKind::Album => {
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND
            }
            VlcLibraryItemKind::AudioGroup => {
                VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND
            }
            VlcLibraryItemKind::MediaItem | VlcLibraryItemKind::DummyGroup => {
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
            }
        }
    }

    /// Mirrors `libraryItemAtIndexPath:forCollectionView:`.
    pub fn library_item_at_index_path(
        &self,
        index_path: VlcIndexPath,
    ) -> Option<&VlcMediaLibraryItem> {
        let provider = self.provider_for_visible_section(index_path.section).ok()?;
        provider.results.get(index_path.item)
    }

    /// Mirrors `indexPathForLibraryItem:`.
    pub fn index_path_for_library_item(&self, library_id: i64) -> Option<VlcIndexPath> {
        for (visible_index, &provider_index) in self.visible_provider_indices.iter().enumerate() {
            let provider = self.providers.get(provider_index)?;
            for (item_index, item) in provider.results.iter().enumerate() {
                if item.library_id == library_id {
                    return Some(VlcIndexPath::new(item_index, visible_index));
                }
            }
        }
        None
    }

    /// Mirrors `representedItemsAtIndexPaths:forCollectionView:`.
    pub fn represented_items_at_index_paths(
        &mut self,
        index_paths: &[VlcIndexPath],
    ) -> VlcResult<Vec<VlcLibraryRepresentedItem>> {
        let mut represented_items = Vec::with_capacity(index_paths.len());
        for &index_path in index_paths {
            if let Some(library_item) = self.library_item_at_index_path(index_path).cloned() {
                let &provider_index = self
                    .visible_provider_indices
                    .get(index_path.section)
                    .ok_or_else(|| {
                        VlcError::InvalidArg(format!("section {} out of range", index_path.section))
                    })?;
                let represented =
                    self.represented_item_for_item(library_item, index_path.item, provider_index)?;
                represented_items.push(represented);
            }
        }
        Ok(represented_items)
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum VlcLibraryCollectionViewDetailKind {
    MediaItem,
    MediaItemList,
    AudioGroup,
}

impl VlcLibraryCollectionViewDetailKind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::MediaItem => {
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
            }
            Self::MediaItemList => {
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND
            }
            Self::AudioGroup => {
                VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_providers() -> Vec<VlcLibrarySearchProvider> {
        let p0 = VlcLibrarySearchProvider::new(
            "Videos",
            vec![
                VlcMediaLibraryItem::new(
                    101,
                    "Big Buck Bunny",
                    VlcLibraryItemKind::MediaItem,
                    vec![VlcMediaLibraryMediaItem::new(101, "Big Buck Bunny")],
                ),
                VlcMediaLibraryItem::new(
                    102,
                    "Elephants Dream",
                    VlcLibraryItemKind::MediaItem,
                    vec![VlcMediaLibraryMediaItem::new(102, "Elephants Dream")],
                ),
            ],
        );
        let p1 = VlcLibrarySearchProvider::new(
            "Albums",
            vec![
                VlcMediaLibraryItem::new(
                    201,
                    "Bunny Soundtrack",
                    VlcLibraryItemKind::Album,
                    vec![
                        VlcMediaLibraryMediaItem::new(2011, "Track 1"),
                        VlcMediaLibraryMediaItem::new(2012, "Track 2"),
                    ],
                ),
                VlcMediaLibraryItem::new(
                    202,
                    "Second Bunny Mix",
                    VlcLibraryItemKind::Album,
                    vec![VlcMediaLibraryMediaItem::new(2021, "Track 3")],
                ),
            ],
        );
        let p2 = VlcLibrarySearchProvider::new(
            "Artists",
            vec![VlcMediaLibraryItem::new(
                301,
                "Blender Foundation",
                VlcLibraryItemKind::AudioGroup,
                vec![VlcMediaLibraryMediaItem::new(3011, "Theme")],
            )],
        );
        vec![p0, p1, p2]
    }

    #[test]
    fn search_state_machine_and_clear_suppression() {
        let mut ds = VlcLibrarySearchDataSource::with_providers(sample_providers());
        assert!(ds.is_connected());
        assert!(!ds.is_searching());

        ds.search_for_string("bunny");
        assert!(ds.is_searching());

        ds.provider_results_updated();
        assert!(ds.is_searching());
        ds.provider_results_updated();
        assert!(ds.is_searching());
        ds.provider_results_updated();
        assert!(!ds.is_searching());

        assert_eq!(ds.number_of_sections_in_collection_view(), 2);
        assert_eq!(ds.number_of_items_in_section(0), 1);
        assert_eq!(ds.number_of_items_in_section(1), 2);
        assert_eq!(ds.view_state.did_reload_notification_count, 3);

        ds.clear_search();
        assert!(!ds.is_searching());
        assert_eq!(ds.number_of_sections_in_collection_view(), 0);
        assert_eq!(ds.view_state.did_reload_notification_count, 4);

        ds.disconnect();
        assert!(!ds.is_connected());
    }

    #[test]
    fn flattened_table_rows_offsets_and_pasteboard() {
        let mut ds = VlcLibrarySearchDataSource::with_providers(sample_providers());
        ds.set_view_mode(VlcLibraryViewModeSegment::List);
        ds.search_for_string("bunny");
        for _ in 0..3 {
            ds.provider_results_updated();
        }

        // Section 0 ("Videos"): header + 1 item; Section 1 ("Albums"): header + 2 items => 5 rows
        assert_eq!(ds.number_of_rows_in_table_view(), 5);
        assert_eq!(ds.is_header_row(0), Ok(true));
        assert_eq!(ds.is_header_row(1), Ok(false));
        assert_eq!(ds.is_header_row(2), Ok(true));
        assert_eq!(ds.title_for_row(0), Ok("Videos"));
        assert_eq!(ds.title_for_row(2), Ok("Albums"));
        assert_eq!(ds.pasteboard_writer_for_row(0), Ok(None));
        assert_eq!(
            ds.pasteboard_writer_for_row(1).unwrap().unwrap().library_id,
            101
        );

        assert_eq!(ds.row_for_library_item(101), Some(1));
        assert_eq!(ds.row_for_library_item(202), Some(4));
        assert_eq!(ds.row_for_library_item(9999), None);

        // Second album item ("Second Bunny Mix") starts after 2 tracks from "Bunny Soundtrack".
        let rep = ds.represented_item_at_row(4).unwrap();
        assert_eq!(rep.item.library_id, 202);
        assert_eq!(rep.position_in_parent, 2);
        assert_eq!(rep.parent_type, VlcMediaLibraryParentGroupType::Unknown);
        assert_eq!(rep.parent_item.as_ref().unwrap().media_items.len(), 3);

        // Header represented item exposes the dummy group item.
        let header_rep = ds.represented_item_at_row(2).unwrap();
        assert_eq!(header_rep.item.kind, VlcLibraryItemKind::DummyGroup);
        assert_eq!(header_rep.item.media_items.len(), 3);
    }

    #[test]
    fn collection_view_index_paths_and_supplementary_kinds() {
        let mut ds = VlcLibrarySearchDataSource::with_providers(sample_providers());
        ds.search_for_string("e"); // matches Elephants Dream, Second Bunny Mix, Blender Foundation
        for _ in 0..3 {
            ds.provider_results_updated();
        }

        // p0: Elephants Dream (102), p1: Second Bunny Mix (202, Album), p2: Blender Foundation (301, AudioGroup)
        assert_eq!(ds.number_of_sections_in_collection_view(), 3);
        let idx_301 = ds.index_path_for_library_item(301).unwrap();
        assert_eq!(idx_301, VlcIndexPath::new(0, 2));

        // No selection -> default media item detail kind.
        assert_eq!(
            ds.supplementary_detail_view_kind(),
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );

        // Select Album -> list detail kind.
        ds.view_state.collection_selection_index_paths = vec![VlcIndexPath::new(0, 1)];
        assert_eq!(
            ds.supplementary_detail_view_kind(),
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );

        // Select AudioGroup -> audio group detail kind.
        ds.view_state.collection_selection_index_paths = vec![idx_301];
        assert_eq!(
            ds.supplementary_detail_view_kind(),
            VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );

        let header = ds
            .supplementary_element_for_kind(
                NS_COLLECTION_ELEMENT_KIND_SECTION_HEADER,
                VlcIndexPath::new(0, 2),
            )
            .unwrap()
            .unwrap();
        assert!(matches!(
            header,
            VlcSupplementaryElement::SectionHeader { title, .. } if title == "Artists"
        ));

        let batch = ds
            .represented_items_at_index_paths(&[
                VlcIndexPath::new(0, 0),
                VlcIndexPath::new(0, 2),
                VlcIndexPath::new(5, 9), // out-of-bounds skipped cleanly
            ])
            .unwrap();
        assert_eq!(batch.len(), 2);
        assert_eq!(batch[0].item.library_id, 102);
        assert_eq!(batch[1].item.library_id, 301);
    }

    #[test]
    fn view_mode_noop_and_bounds_errors() {
        let mut ds = VlcLibrarySearchDataSource::with_providers(sample_providers());
        let initial_reloads = ds.view_state.did_reload_notification_count;
        ds.set_view_mode(VlcLibraryViewModeSegment::Grid);
        assert_eq!(ds.view_state.did_reload_notification_count, initial_reloads);

        ds.set_view_mode(VlcLibraryViewModeSegment::List);
        assert_eq!(
            ds.view_state.did_reload_notification_count,
            initial_reloads + 1
        );

        assert!(ds.library_item_at_row(0).is_err());
        assert!(ds.is_header_row(0).is_err());
        assert!(ds.provider_for_visible_section(0).is_err());
    }
}
