//! Pure-Rust port of `modules/gui/macosx/tests/VLCLibraryHistoryDataSourceTest.m`
//! from `videolan/vlc`.
//!
//! Preserves upstream GPL-2.0-or-later / LGPL-2.1-or-later provenance:
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::prelude::*;

/// Collection view supplementary element identifier matching the macOS history fixture.
pub const VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER: &str =
    "VLCLibrarySupplementaryElementViewIdentifier";

/// Pasteboard UTI used when dragging media library items from the history table view.
pub const VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI: &str = "org.videolan.vlc.medialibrary.mediaitem";

const SECONDS_PER_DAY: i64 = 86_400;

/// Media library item classification (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Parent group type for library represented items (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    AudioRoot,
    VideoRoot,
}

/// Segment selector for library view mode (`VLCLibraryViewModeSegment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryViewModeSegment {
    #[default]
    Grid,
    List,
}

#[derive(Debug, Clone, Copy, Default)]
struct PersistentPreferencesBacking {
    history_library_view_mode: VlcLibraryViewModeSegment,
    favorites_library_view_mode: VlcLibraryViewModeSegment,
}

thread_local! {
    static PERSISTENT_PREFERENCES_STORE: RefCell<PersistentPreferencesBacking> =
        RefCell::new(PersistentPreferencesBacking::default());
}

/// Persistent view-mode preferences (`VLCLibraryWindowPersistentPreferences`).
#[derive(Debug, Clone, Copy, Default)]
pub struct VlcLibraryWindowPersistentPreferences;

impl VlcLibraryWindowPersistentPreferences {
    /// Creates a handle to the persistent view-mode preference store.
    pub fn new() -> Self {
        Self
    }

    /// Resets the thread-local preference backing to defaults (used in test setup/teardown).
    pub fn reset_for_test() {
        PERSISTENT_PREFERENCES_STORE.with(|store| {
            *store.borrow_mut() = PersistentPreferencesBacking::default();
        });
    }

    /// Returns the persisted history library view mode (defaults to `Grid`).
    pub fn history_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        PERSISTENT_PREFERENCES_STORE.with(|store| store.borrow().history_library_view_mode)
    }

    /// Updates the persisted history library view mode independently of favorites.
    pub fn set_history_library_view_mode(&self, mode: VlcLibraryViewModeSegment) {
        PERSISTENT_PREFERENCES_STORE.with(|store| {
            store.borrow_mut().history_library_view_mode = mode;
        });
    }

    /// Returns the persisted favorites library view mode.
    pub fn favorites_library_view_mode(&self) -> VlcLibraryViewModeSegment {
        PERSISTENT_PREFERENCES_STORE.with(|store| store.borrow().favorites_library_view_mode)
    }

    /// Updates the persisted favorites library view mode independently of history.
    pub fn set_favorites_library_view_mode(&self, mode: VlcLibraryViewModeSegment) {
        PERSISTENT_PREFERENCES_STORE.with(|store| {
            store.borrow_mut().favorites_library_view_mode = mode;
        });
    }
}

/// Section/item coordinates mirroring `NSIndexPath`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    /// Creates a new `IndexPath` for the given `item` in `section`.
    pub const fn for_item_in_section(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Mock media library item (`VLCLibraryHistoryDataSourceTestMedia`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryHistoryDataSourceTestMedia {
    pub identifier: i64,
    pub media_type: VlcMlMediaType,
    pub played_date: i64,
}

impl VlcLibraryHistoryDataSourceTestMedia {
    /// Constructs a test media item with the given library ID, media type, and Unix timestamp.
    pub const fn new(identifier: i64, media_type: VlcMlMediaType, played_date: i64) -> Self {
        Self {
            identifier,
            media_type,
            played_date,
        }
    }

    /// Returns `lastPlayedDate` in Unix seconds.
    pub const fn last_played_date(&self) -> i64 {
        self.played_date
    }

    /// Returns `lastPlayedDate` converted to a `VlcTick`.
    pub const fn last_played_tick(&self) -> VlcTick {
        vlc_tick_from_sec(self.played_date)
    }

    /// Returns the media library item identifier (`libraryID`).
    pub const fn library_id(&self) -> i64 {
        self.identifier
    }

    /// Returns the media type (`mediaType`).
    pub const fn media_type(&self) -> VlcMlMediaType {
        self.media_type
    }
}

/// Mock library model (`VLCLibraryHistoryDataSourceTestModel`).
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryHistoryDataSourceTestModel {
    pub list_of_history_media: Vec<VlcLibraryHistoryDataSourceTestMedia>,
}

/// Collection view flow layout tracking detail expansion (`VLCLibraryCollectionViewFlowLayout`).
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryCollectionViewFlowLayout {
    pub selected_index_path: Option<IndexPath>,
}

impl VlcLibraryCollectionViewFlowLayout {
    /// Creates a standard layout with no expanded detail section.
    pub fn standard_layout() -> Self {
        Self::default()
    }

    /// Expands the detail section for the given index path.
    pub fn expand_detail_section_at_index(&mut self, index_path: IndexPath) {
        self.selected_index_path = Some(index_path);
    }

    /// Resets the layout's expansion state.
    pub fn reset_layout(&mut self) {
        self.selected_index_path = None;
    }
}

/// Deterministic mock collection view (`VLCLibraryHistoryDataSourceTestCollection`).
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryHistoryDataSourceTestCollection {
    pub collection_view_layout: Option<VlcLibraryCollectionViewFlowLayout>,
    pub selection_index_paths: BTreeSet<IndexPath>,
    pub reload_count: usize,
}

impl VlcLibraryHistoryDataSourceTestCollection {
    /// Creates an empty collection view mock.
    pub fn new() -> Self {
        Self::default()
    }

    /// Increments `reload_count`.
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    /// Removes `paths` from `selection_index_paths`.
    pub fn deselect_items_at_index_paths(&mut self, paths: &BTreeSet<IndexPath>) {
        for path in paths {
            self.selection_index_paths.remove(path);
        }
    }

    /// Replaces `selection_index_paths` with `paths`.
    pub fn select_items_at_index_paths(&mut self, paths: BTreeSet<IndexPath>) {
        self.selection_index_paths = paths;
    }
}

/// Deterministic mock table view (`VLCLibraryHistoryDataSourceTestTable`).
#[derive(Debug, Clone)]
pub struct VlcLibraryHistoryDataSourceTestTable {
    pub selected_row_indexes: BTreeSet<usize>,
    pub clicked_row: Option<isize>,
    pub reload_count: usize,
}

impl Default for VlcLibraryHistoryDataSourceTestTable {
    fn default() -> Self {
        Self {
            selected_row_indexes: BTreeSet::new(),
            clicked_row: None,
            reload_count: 0,
        }
    }
}

impl VlcLibraryHistoryDataSourceTestTable {
    /// Creates an empty table view mock with no clicked or selected row.
    pub fn new() -> Self {
        Self::default()
    }

    /// Increments `reload_count`.
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    /// Updates `selected_row_indexes`, extending or replacing the existing selection.
    pub fn select_row_indexes(&mut self, indexes: &BTreeSet<usize>, extend: bool) {
        if !extend {
            self.selected_row_indexes.clear();
        }
        self.selected_row_indexes.extend(indexes.iter().copied());
    }
}

/// Drag pasteboard payload (`NSPasteboardItem`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PasteboardItem {
    payloads: HashMap<String, Vec<u8>>,
}

impl PasteboardItem {
    /// Returns the raw payload bytes registered for `uti`, if present.
    pub fn data_for_type(&self, uti: &str) -> Option<&[u8]> {
        self.payloads.get(uti).map(Vec::as_slice)
    }
}

/// Header group descriptor backing a represented date section header.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryGroupHeaderItem {
    pub display_string: String,
    pub media_items: Vec<VlcLibraryHistoryDataSourceTestMedia>,
    pub primary_detail_string: String,
}

impl VlcLibraryGroupHeaderItem {
    /// Iterates over the section's ordered media items in display order.
    pub fn iterate_media_items_with_block<F>(&self, mut block: F)
    where
        F: FnMut(&VlcLibraryHistoryDataSourceTestMedia),
    {
        for item in &self.media_items {
            block(item);
        }
    }
}

/// Represented item returned for a date group header row (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedHeader {
    pub item: VlcLibraryGroupHeaderItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

/// Represented item constructed when playing a clicked media row (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedMedia {
    pub item: VlcLibraryHistoryDataSourceTestMedia,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

/// A single date-grouped history section ordered newest-first.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryHistorySection {
    pub day_bucket: i64,
    pub title: String,
    pub items: Vec<VlcLibraryHistoryDataSourceTestMedia>,
}

/// Flattened row mapping for the history table view.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum TableRowEntry {
    Header { section: usize },
    Media { section: usize, item: usize },
}

/// Pure-Rust model of `VLCLibraryHistoryDataSource` coordinating grouped table and collection views.
#[derive(Debug, Clone)]
pub struct VlcLibraryHistoryDataSource {
    pub model: VlcLibraryHistoryDataSourceTestModel,
    pub collection: VlcLibraryHistoryDataSourceTestCollection,
    pub table: VlcLibraryHistoryDataSourceTestTable,
    pub sections: Vec<VlcLibraryHistorySection>,
    pub current_parent_type: VlcMediaLibraryParentGroupType,
    table_view_active: bool,
    connected: bool,
    table_rows: Vec<TableRowEntry>,
    reference_day_bucket: i64,
}

impl Default for VlcLibraryHistoryDataSource {
    fn default() -> Self {
        Self {
            model: VlcLibraryHistoryDataSourceTestModel::default(),
            collection: VlcLibraryHistoryDataSourceTestCollection::new(),
            table: VlcLibraryHistoryDataSourceTestTable::new(),
            sections: Vec::new(),
            current_parent_type: VlcMediaLibraryParentGroupType::Unknown,
            table_view_active: false,
            connected: false,
            table_rows: Vec::new(),
            reference_day_bucket: 0,
        }
    }
}

impl VlcLibraryHistoryDataSource {
    /// Creates a disconnected history data source with default state.
    pub fn new(reference_day_epoch_sec: i64) -> Self {
        Self {
            reference_day_bucket: day_bucket_from_epoch(reference_day_epoch_sec),
            ..Self::default()
        }
    }

    /// Connects the data source to its model and performs the initial load.
    pub fn connect(&mut self) {
        self.connected = true;
        self.reload_data();
    }

    /// Disconnects the data source and clears cached section state.
    pub fn disconnect(&mut self) {
        self.connected = false;
        self.sections.clear();
        self.table_rows.clear();
    }

    /// Returns whether the table view is currently the active presentation mode.
    pub const fn is_table_view_active(&self) -> bool {
        self.table_view_active
    }

    /// Switches between collection and table views, transferring only the currently active view's selection.
    pub fn set_table_view_active(&mut self, active: bool) {
        if active == self.table_view_active {
            return;
        }
        if active {
            let selected_ids = self.selected_ids_from_collection();
            let new_rows = self.rows_for_media_ids(&selected_ids);
            self.table.selected_row_indexes = new_rows;
        } else {
            let selected_ids = self.selected_ids_from_table();
            let new_paths = self.index_paths_for_media_ids(&selected_ids);
            self.collection.selection_index_paths = new_paths;
        }
        self.table_view_active = active;
    }

    /// Reloads history sections from the model, preserving active selection and expanded detail by media ID.
    pub fn reload_data(&mut self) {
        let active_selected_ids = if self.table_view_active {
            self.selected_ids_from_table()
        } else {
            self.selected_ids_from_collection()
        };

        let expanded_detail_id = self
            .collection
            .collection_view_layout
            .as_ref()
            .and_then(|layout| layout.selected_index_path)
            .and_then(|path| self.library_item_at_index_path(path))
            .map(VlcLibraryHistoryDataSourceTestMedia::library_id);

        self.rebuild_sections();

        let new_rows = self.rows_for_media_ids(&active_selected_ids);
        let new_paths = self.index_paths_for_media_ids(&active_selected_ids);
        self.table.selected_row_indexes = new_rows;
        self.collection.selection_index_paths = new_paths;

        let new_expanded_path =
            expanded_detail_id.and_then(|id| self.index_path_for_media_id(id));
        if let Some(layout) = self.collection.collection_view_layout.as_mut() {
            layout.selected_index_path = new_expanded_path;
        }

        self.table.reload_data();
        self.collection.reload_data();
    }

    /// Handles `VLCLibraryModelHistoryMediaListReset` notifications from the library model.
    pub fn post_history_media_list_reset(&mut self) {
        if self.connected {
            self.reload_data();
        }
    }

    /// Returns the total number of rows (date headers + media rows) in the table view.
    pub fn number_of_rows_in_table_view(&self) -> usize {
        self.table_rows.len()
    }

    /// Returns `true` if `row` is a valid date group header row.
    pub fn is_header_row(&self, row: isize) -> bool {
        matches!(self.row_entry(row), Some(TableRowEntry::Header { .. }))
    }

    /// Returns the localized/formatted section title for a header row (or `None` if invalid/non-header).
    pub fn title_for_row(&self, row: isize) -> Option<&str> {
        match self.row_entry(row)? {
            TableRowEntry::Header { section } => self.sections.get(section).map(|s| s.title.as_str()),
            TableRowEntry::Media { .. } => None,
        }
    }

    /// Returns the media item at `row` for the table view, or `None` for invalid or header rows.
    pub fn library_item_at_row(&self, row: isize) -> Option<&VlcLibraryHistoryDataSourceTestMedia> {
        match self.row_entry(row)? {
            TableRowEntry::Media { section, item } => {
                self.sections.get(section).and_then(|s| s.items.get(item))
            }
            TableRowEntry::Header { .. } => None,
        }
    }

    /// Returns the media item at `path` for the collection view, or `None` if out of range.
    pub fn library_item_at_index_path(
        &self,
        path: IndexPath,
    ) -> Option<&VlcLibraryHistoryDataSourceTestMedia> {
        self.sections
            .get(path.section)
            .and_then(|s| s.items.get(path.item))
    }

    /// Finds the table row index corresponding to `item` (matched by `library_id`), if present.
    pub fn row_for_library_item(&self, item: &VlcLibraryHistoryDataSourceTestMedia) -> Option<usize> {
        self.row_for_media_id(item.library_id())
    }

    /// Finds the collection `IndexPath` corresponding to `item` (matched by `library_id`), if present.
    pub fn index_path_for_library_item(
        &self,
        item: &VlcLibraryHistoryDataSourceTestMedia,
    ) -> Option<IndexPath> {
        self.index_path_for_media_id(item.library_id())
    }

    /// Builds a pasteboard drag payload for a valid media row; returns `None` for invalid/header rows.
    pub fn pasteboard_writer_for_row(&self, row: isize) -> Option<PasteboardItem> {
        let item = self.library_item_at_row(row)?;
        let mut payloads = HashMap::new();
        payloads.insert(
            VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI.to_string(),
            item.library_id().to_le_bytes().to_vec(),
        );
        Some(PasteboardItem { payloads })
    }

    /// Builds the represented header item for a header row, exposing ordered media and item count.
    pub fn represented_item_for_header_row(
        &self,
        row: isize,
    ) -> Option<VlcLibraryRepresentedHeader> {
        let section_index = match self.row_entry(row)? {
            TableRowEntry::Header { section } => section,
            TableRowEntry::Media { .. } => return None,
        };
        let section = self.sections.get(section_index)?;
        let count = section.items.len();
        let primary_detail_string = if count == 1 {
            "1 item".to_string()
        } else {
            format!("{count} items")
        };
        Some(VlcLibraryRepresentedHeader {
            item: VlcLibraryGroupHeaderItem {
                display_string: section.title.clone(),
                media_items: section.items.clone(),
                primary_detail_string,
            },
            parent_type: self.current_parent_type,
        })
    }

    /// Handles double-click playback on the table view; ignores non-table senders, headers, and invalid rows.
    pub fn double_click_action(
        &self,
        sender_is_table: bool,
        played: &mut Vec<VlcLibraryRepresentedMedia>,
    ) -> VlcResult<()> {
        if !sender_is_table {
            return Err(VlcError::InvalidArg("double-click sender is not tableView".into()));
        }
        let Some(clicked_row) = self.table.clicked_row else {
            return Err(VlcError::InvalidArg("no clicked row set".into()));
        };
        let Some(media) = self.library_item_at_row(clicked_row) else {
            return Err(VlcError::NotFound(format!(
                "row {clicked_row} is not a playable media row"
            )));
        };
        played.push(VlcLibraryRepresentedMedia {
            item: media.clone(),
            parent_type: self.current_parent_type,
        });
        Ok(())
    }

    fn rebuild_sections(&mut self) {
        let mut sorted = self.model.list_of_history_media.clone();
        sorted.sort_by(|a, b| {
            b.last_played_date()
                .cmp(&a.last_played_date())
                .then_with(|| b.library_id().cmp(&a.library_id()))
        });

        let mut grouped: BTreeMap<i64, Vec<VlcLibraryHistoryDataSourceTestMedia>> = BTreeMap::new();
        for item in sorted {
            let bucket = day_bucket_from_epoch(item.last_played_date());
            grouped.entry(bucket).or_default().push(item);
        }

        self.sections.clear();
        self.table_rows.clear();

        for (day_bucket, items) in grouped.into_iter().rev() {
            let section_idx = self.sections.len();
            let title = format_day_section_title(day_bucket, self.reference_day_bucket);
            self.table_rows.push(TableRowEntry::Header {
                section: section_idx,
            });
            for item_idx in 0..items.len() {
                self.table_rows.push(TableRowEntry::Media {
                    section: section_idx,
                    item: item_idx,
                });
            }
            self.sections.push(VlcLibraryHistorySection {
                day_bucket,
                title,
                items,
            });
        }
    }

    fn row_entry(&self, row: isize) -> Option<TableRowEntry> {
        if row < 0 {
            return None;
        }
        self.table_rows.get(row as usize).copied()
    }

    fn selected_ids_from_table(&self) -> Vec<i64> {
        self.table
            .selected_row_indexes
            .iter()
            .filter_map(|&row| isize::try_from(row).ok())
            .filter_map(|row| self.library_item_at_row(row))
            .map(VlcLibraryHistoryDataSourceTestMedia::library_id)
            .collect()
    }

    fn selected_ids_from_collection(&self) -> Vec<i64> {
        self.collection
            .selection_index_paths
            .iter()
            .filter_map(|&path| self.library_item_at_index_path(path))
            .map(VlcLibraryHistoryDataSourceTestMedia::library_id)
            .collect()
    }

    fn row_for_media_id(&self, id: i64) -> Option<usize> {
        self.table_rows.iter().position(|entry| match *entry {
            TableRowEntry::Media { section, item } => self
                .sections
                .get(section)
                .and_then(|s| s.items.get(item))
                .is_some_and(|m| m.library_id() == id),
            TableRowEntry::Header { .. } => false,
        })
    }

    fn index_path_for_media_id(&self, id: i64) -> Option<IndexPath> {
        for (section_idx, section) in self.sections.iter().enumerate() {
            for (item_idx, item) in section.items.iter().enumerate() {
                if item.library_id() == id {
                    return Some(IndexPath::for_item_in_section(item_idx, section_idx));
                }
            }
        }
        None
    }

    fn rows_for_media_ids(&self, ids: &[i64]) -> BTreeSet<usize> {
        ids.iter()
            .filter_map(|&id| self.row_for_media_id(id))
            .collect()
    }

    fn index_paths_for_media_ids(&self, ids: &[i64]) -> BTreeSet<IndexPath> {
        ids.iter()
            .filter_map(|&id| self.index_path_for_media_id(id))
            .collect()
    }
}

const fn day_bucket_from_epoch(epoch_sec: i64) -> i64 {
    epoch_sec.div_euclid(SECONDS_PER_DAY)
}

fn format_day_section_title(day_bucket: i64, reference_day_bucket: i64) -> String {
    let delta = reference_day_bucket - day_bucket;
    if delta == 0 {
        "Today".to_string()
    } else if delta == 1 {
        "Yesterday".to_string()
    } else if delta > 1 {
        format!("{delta} days ago")
    } else {
        format!("Day {day_bucket}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct HistoryFixture {
        source: VlcLibraryHistoryDataSource,
        media: Vec<VlcLibraryHistoryDataSourceTestMedia>,
        today: i64,
    }

    impl HistoryFixture {
        fn new() -> Self {
            VlcLibraryWindowPersistentPreferences::reset_for_test();
            // Noon on a fixed UTC day so +60s stays in the same day bucket.
            let today = 20_500 * SECONDS_PER_DAY + 12 * 3_600;
            let yesterday = today - SECONDS_PER_DAY;
            let older = today - 5 * SECONDS_PER_DAY;

            let media = vec![
                VlcLibraryHistoryDataSourceTestMedia::new(1, VlcMlMediaType::Audio, today),
                VlcLibraryHistoryDataSourceTestMedia::new(2, VlcMlMediaType::Video, today + 60),
                VlcLibraryHistoryDataSourceTestMedia::new(3, VlcMlMediaType::Unknown, yesterday),
                VlcLibraryHistoryDataSourceTestMedia::new(4, VlcMlMediaType::Audio, older),
            ];

            let mut source = VlcLibraryHistoryDataSource::new(today);
            source.model.list_of_history_media = vec![
                media[3].clone(),
                media[0].clone(),
                media[2].clone(),
                media[1].clone(),
            ];
            source.connect();

            Self {
                source,
                media,
                today,
            }
        }

        fn select_table_item(&mut self, item: &VlcLibraryHistoryDataSourceTestMedia) {
            let row = self
                .source
                .row_for_library_item(item)
                .expect("item must exist in table");
            self.source.table.selected_row_indexes = BTreeSet::from([row]);
        }

        fn select_collection_item(&mut self, item: &VlcLibraryHistoryDataSourceTestMedia) {
            let path = self
                .source
                .index_path_for_library_item(item)
                .expect("item must exist in collection");
            self.source.collection.selection_index_paths = BTreeSet::from([path]);
        }
    }

    #[test]
    fn test_history_view_mode_defaults_and_persists_independently() {
        VlcLibraryWindowPersistentPreferences::reset_for_test();
        let preferences = VlcLibraryWindowPersistentPreferences::new();
        assert_eq!(
            preferences.history_library_view_mode(),
            VlcLibraryViewModeSegment::Grid
        );

        preferences.set_favorites_library_view_mode(VlcLibraryViewModeSegment::Grid);
        preferences.set_history_library_view_mode(VlcLibraryViewModeSegment::List);

        let restored = VlcLibraryWindowPersistentPreferences::new();
        assert_eq!(
            restored.history_library_view_mode(),
            VlcLibraryViewModeSegment::List
        );
        assert_eq!(
            restored.favorites_library_view_mode(),
            VlcLibraryViewModeSegment::Grid
        );

        restored.set_history_library_view_mode(VlcLibraryViewModeSegment::Grid);
        restored.set_favorites_library_view_mode(VlcLibraryViewModeSegment::List);
        assert_eq!(
            preferences.history_library_view_mode(),
            VlcLibraryViewModeSegment::Grid
        );
        assert_eq!(
            preferences.favorites_library_view_mode(),
            VlcLibraryViewModeSegment::List
        );
    }

    #[test]
    fn test_table_rows_date_groups_headers_and_drag_payloads() {
        let fixture = HistoryFixture::new();
        let source = &fixture.source;

        assert_eq!(source.number_of_rows_in_table_view(), 7);
        assert_eq!(source.sections.len(), 3);
        assert_eq!(
            source.current_parent_type,
            VlcMediaLibraryParentGroupType::Unknown
        );

        for row in [0_isize, 3, 5] {
            assert!(source.is_header_row(row));
            assert!(!source.title_for_row(row).unwrap_or("").is_empty());
            assert!(source.library_item_at_row(row).is_none());
            assert!(source.pasteboard_writer_for_row(row).is_none());
        }

        let expected = [
            &fixture.media[1],
            &fixture.media[0],
            &fixture.media[2],
            &fixture.media[3],
        ];
        for (idx, row) in [1_isize, 2, 4, 6].into_iter().enumerate() {
            assert!(!source.is_header_row(row));
            assert_eq!(source.library_item_at_row(row), Some(expected[idx]));
            assert_eq!(source.row_for_library_item(expected[idx]), Some(row as usize));
        }

        for invalid_row in [-1_isize, 7, isize::MAX] {
            assert!(source.pasteboard_writer_for_row(invalid_row).is_none());
            assert!(source.library_item_at_row(invalid_row).is_none());
            assert!(source.represented_item_for_header_row(invalid_row).is_none());
        }

        let writer = source
            .pasteboard_writer_for_row(4)
            .expect("valid media row must produce pasteboard payload");
        assert!(writer.data_for_type(VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI).is_some());

        let missing = VlcLibraryHistoryDataSourceTestMedia::new(
            99,
            VlcMlMediaType::Audio,
            fixture.today,
        );
        assert!(source.row_for_library_item(&missing).is_none());
        assert_eq!(
            sec_from_vlc_tick(fixture.media[0].last_played_tick()),
            fixture.today
        );

        let expected_groups = [
            vec![fixture.media[1].clone(), fixture.media[0].clone()],
            vec![fixture.media[2].clone()],
            vec![fixture.media[3].clone()],
        ];
        for (idx, row) in [0_isize, 3, 5].into_iter().enumerate() {
            let header = source
                .represented_item_for_header_row(row)
                .expect("header row must yield represented item");
            assert_eq!(
                Some(header.item.display_string.as_str()),
                source.title_for_row(row)
            );
            assert_eq!(header.item.media_items, expected_groups[idx]);
            let expected_detail = if expected_groups[idx].len() == 1 {
                "1 item".to_string()
            } else {
                format!("{} items", expected_groups[idx].len())
            };
            assert_eq!(header.item.primary_detail_string, expected_detail);
            assert_eq!(header.parent_type, VlcMediaLibraryParentGroupType::Unknown);

            let mut iterated = Vec::new();
            header
                .item
                .iterate_media_items_with_block(|item| iterated.push(item.clone()));
            assert_eq!(iterated, expected_groups[idx]);
        }
    }

    #[test]
    fn test_double_click_and_mode_switch_selection_transfer() {
        let mut fixture = HistoryFixture::new();
        let mut played = Vec::new();

        for row in [-1_isize, 0, 3, 5, 7] {
            fixture.source.table.clicked_row = Some(row);
            assert!(fixture.source.double_click_action(true, &mut played).is_err());
        }
        fixture.source.table.clicked_row = Some(4);
        assert!(fixture.source.double_click_action(false, &mut played).is_err());
        assert!(played.is_empty());

        fixture
            .source
            .double_click_action(true, &mut played)
            .expect("valid clicked media row should play");
        assert_eq!(played.len(), 1);
        assert_eq!(played[0].item, fixture.media[2]);
        assert_eq!(
            played[0].parent_type,
            VlcMediaLibraryParentGroupType::Unknown
        );

        let item1 = fixture.media[1].clone();
        let item2 = fixture.media[2].clone();
        fixture.select_collection_item(&item1);
        fixture.source.set_table_view_active(true);
        assert_eq!(fixture.source.table.selected_row_indexes, BTreeSet::from([1]));

        fixture.select_table_item(&item2);
        fixture.source.set_table_view_active(false);
        let expected_path = fixture
            .source
            .index_path_for_library_item(&item2)
            .expect("item2 index path");
        assert_eq!(
            fixture.source.collection.selection_index_paths,
            BTreeSet::from([expected_path])
        );

        fixture.source.collection.selection_index_paths.clear();
        fixture.source.set_table_view_active(true);
        assert!(fixture.source.table.selected_row_indexes.is_empty());
    }

    #[test]
    fn test_replay_tracks_table_selection_and_expanded_detail_by_media_id() {
        let mut fixture = HistoryFixture::new();
        fixture.source.set_table_view_active(true);
        let item2 = fixture.media[2].clone();
        fixture.select_table_item(&item2);

        let replayed_id3 = VlcLibraryHistoryDataSourceTestMedia::new(
            3,
            VlcMlMediaType::Unknown,
            fixture.today + 120,
        );
        fixture.source.model.list_of_history_media = vec![
            fixture.media[0].clone(),
            fixture.media[1].clone(),
            replayed_id3.clone(),
            fixture.media[3].clone(),
        ];
        fixture.source.post_history_media_list_reset();

        assert_eq!(fixture.source.sections.len(), 2);
        assert_eq!(fixture.source.row_for_library_item(&replayed_id3), Some(1));
        assert_eq!(fixture.source.table.selected_row_indexes, BTreeSet::from([1]));
        let top_path = IndexPath::for_item_in_section(0, 0);
        assert_eq!(
            fixture.source.collection.selection_index_paths,
            BTreeSet::from([top_path])
        );
        fixture.source.set_table_view_active(false);
        assert_eq!(
            fixture.source.collection.selection_index_paths,
            BTreeSet::from([top_path])
        );

        // Fresh fixture for expanded detail tracking across replay.
        let mut detail_fixture = HistoryFixture::new();
        let mut layout = VlcLibraryCollectionViewFlowLayout::standard_layout();
        let older = detail_fixture.media[3].clone();
        detail_fixture.select_collection_item(&older);
        let original_path = *detail_fixture
            .source
            .collection
            .selection_index_paths
            .iter()
            .next()
            .expect("selected index path");
        layout.expand_detail_section_at_index(original_path);
        assert_eq!(
            layout.selected_index_path,
            Some(IndexPath::for_item_in_section(0, 2))
        );
        detail_fixture.source.collection.collection_view_layout = Some(layout);

        let replayed_older = VlcLibraryHistoryDataSourceTestMedia::new(
            older.library_id(),
            older.media_type(),
            detail_fixture.today + 120,
        );
        detail_fixture.source.model.list_of_history_media = vec![
            detail_fixture.media[0].clone(),
            detail_fixture.media[1].clone(),
            detail_fixture.media[2].clone(),
            replayed_older.clone(),
        ];
        detail_fixture.source.post_history_media_list_reset();

        let new_path = IndexPath::for_item_in_section(0, 0);
        assert_eq!(
            detail_fixture.source.collection.selection_index_paths,
            BTreeSet::from([new_path])
        );
        assert_eq!(
            detail_fixture
                .source
                .collection
                .collection_view_layout
                .as_ref()
                .and_then(|l| l.selected_index_path),
            Some(new_path)
        );
        assert_eq!(
            detail_fixture.source.library_item_at_index_path(new_path),
            Some(&replayed_older)
        );
    }

    #[test]
    fn test_reload_ignores_stale_hidden_selection_and_clearing_empties_headers() {
        let mut fixture = HistoryFixture::new();
        let item2 = fixture.media[2].clone();
        let item0 = fixture.media[0].clone();
        let item1 = fixture.media[1].clone();

        fixture.source.set_table_view_active(true);
        fixture.select_table_item(&item2);
        fixture.source.set_table_view_active(false);
        fixture.select_collection_item(&item0);
        fixture.source.reload_data();

        let item0_row = fixture
            .source
            .row_for_library_item(&item0)
            .expect("item0 row");
        let item0_path = fixture
            .source
            .index_path_for_library_item(&item0)
            .expect("item0 path");
        assert_eq!(
            fixture.source.table.selected_row_indexes,
            BTreeSet::from([item0_row])
        );
        assert_eq!(
            fixture.source.collection.selection_index_paths,
            BTreeSet::from([item0_path])
        );

        fixture.source.set_table_view_active(true);
        fixture.select_table_item(&item0);
        fixture.source.model.list_of_history_media = vec![item1];
        fixture.source.reload_data();
        assert!(fixture.source.table.selected_row_indexes.is_empty());
        assert!(fixture.source.collection.selection_index_paths.is_empty());
        assert_eq!(fixture.source.number_of_rows_in_table_view(), 2);

        fixture.source.model.list_of_history_media.clear();
        fixture.source.reload_data();
        assert_eq!(fixture.source.number_of_rows_in_table_view(), 0);
        assert_eq!(fixture.source.sections.len(), 0);
    }
}
