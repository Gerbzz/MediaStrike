//! Pure-Rust port of `modules/gui/macosx/library/history-library/VLCLibraryHistoryDataSource.m`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/history-library/VLCLibraryHistoryDataSource.m`
//! - Companion header: `modules/gui/macosx/library/history-library/VLCLibraryHistoryDataSource.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with `videolan/vlc` LGPL-2.1-or-later / GPL-2.0-or-later provenance.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashSet};
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Sentinel matching Cocoa `NSNotFound` used in `_tableRows` to mark section header rows.
pub const NS_NOT_FOUND: usize = usize::MAX;

/// Collection view item reuse identifier (`VLCLibraryCollectionViewItemIdentifier`).
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str = "VLCLibraryCollectionViewItemIdentifier";

/// Collection view section header reuse identifier (`VLCLibrarySupplementaryElementViewIdentifier`).
pub const VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER: &str =
    "VLCLibrarySupplementaryElementViewIdentifier";

/// Collection view supplementary detail kind
/// (`VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind`).
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";

/// Collection view supplementary detail identifier
/// (`VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier`).
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";

/// Notification name posted when the library model history list is reset
/// (`VLCLibraryModelHistoryMediaListReset`).
pub const VLC_LIBRARY_MODEL_HISTORY_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelHistoryMediaListReset";

/// Notification name posted when all library caches are dropped
/// (`VLCLibraryModelAllCachesDropped`).
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";

/// Section/item coordinate mirroring `NSIndexPath` in Cocoa collection/table views.
///
/// A section header row in the table view uses `item == NS_NOT_FOUND`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct HistoryIndexPath {
    pub section: usize,
    pub item: usize,
}

impl HistoryIndexPath {
    /// Creates a media item index path (`[NSIndexPath indexPathForItem:item inSection:section]`).
    pub const fn new(item: usize, section: usize) -> Self {
        Self { section, item }
    }

    /// Creates a section header marker (`[NSIndexPath indexPathForItem:NSNotFound inSection:section]`).
    pub const fn header(section: usize) -> Self {
        Self {
            section,
            item: NS_NOT_FOUND,
        }
    }

    /// Returns `true` when this index path represents a section header row.
    pub const fn is_header(self) -> bool {
        self.item == NS_NOT_FOUND
    }
}

impl Ord for HistoryIndexPath {
    fn cmp(&self, other: &Self) -> Ordering {
        self.section
            .cmp(&other.section)
            .then_with(|| self.item.cmp(&other.item))
    }
}

impl PartialOrd for HistoryIndexPath {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Parent group context mirroring `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ParentGroupType {
    #[default]
    Unknown,
    AudioLibrary,
    VideoLibrary,
    RecentMedia,
}

/// Media item metadata used by the macOS history library data source
/// (`VLCMediaLibraryMediaItem` / `id<VLCMediaLibraryItemProtocol>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryMediaItem {
    pub library_id: i64,
    /// Unix epoch timestamp in seconds (`lastPlayedDate`). Items with `<= 0` are omitted.
    pub last_played_date: i64,
    pub title: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl HistoryMediaItem {
    /// Creates a history media item with minimal required fields.
    pub fn new(library_id: i64, last_played_date: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            last_played_date,
            title: title.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Payload backing a `LibraryRepresentedItem` (either a single media item or a section dummy group).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepresentedItemContent {
    Media(HistoryMediaItem),
    DummyGroup {
        display_string: String,
        media_items: Vec<HistoryMediaItem>,
    },
}

/// Mirrors `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryRepresentedItem {
    pub content: RepresentedItemContent,
    pub parent_type: ParentGroupType,
}

impl LibraryRepresentedItem {
    /// Creates a represented item wrapping a single media item.
    pub fn with_media(item: HistoryMediaItem, parent_type: ParentGroupType) -> Self {
        Self {
            content: RepresentedItemContent::Media(item),
            parent_type,
        }
    }

    /// Creates a represented item wrapping a `VLCMediaLibraryDummyItem` section header group.
    pub fn with_dummy_group(
        display_string: impl Into<String>,
        media_items: Vec<HistoryMediaItem>,
        parent_type: ParentGroupType,
    ) -> Self {
        Self {
            content: RepresentedItemContent::DummyGroup {
                display_string: display_string.into(),
                media_items,
            },
            parent_type,
        }
    }

    /// Returns the playable library IDs associated with this represented item.
    pub fn playable_library_ids(&self) -> Vec<i64> {
        match &self.content {
            RepresentedItemContent::Media(item) => vec![item.library_id],
            RepresentedItemContent::DummyGroup { media_items, .. } => {
                media_items.iter().map(|item| item.library_id).collect()
            }
        }
    }
}

/// Pasteboard representation mirroring `NSPasteboardItem+VLCAdditions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryPasteboardItem {
    pub library_id: i64,
    pub title: String,
}

impl LibraryPasteboardItem {
    /// Creates a pasteboard item from a `HistoryMediaItem`.
    pub fn from_media_item(item: &HistoryMediaItem) -> Self {
        Self {
            library_id: item.library_id,
            title: item.title.clone(),
        }
    }
}

/// Supplementary view kinds supported by the history collection view.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SupplementaryElementKind {
    SectionHeader,
    MediaItemDetail,
}

impl SupplementaryElementKind {
    /// Parses an AppKit/VLC supplementary element kind string.
    pub fn from_kind_str(kind: &str) -> Option<Self> {
        match kind {
            "NSCollectionElementKindSectionHeader" => Some(Self::SectionHeader),
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND => {
                Some(Self::MediaItemDetail)
            }
            _ => None,
        }
    }
}

/// Collection view cell model mirroring `VLCLibraryCollectionViewItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionViewItemView {
    pub identifier: &'static str,
    pub index_path: HistoryIndexPath,
    pub represented_item: LibraryRepresentedItem,
    pub shows_mark_unplayed_button: bool,
}

/// Supplementary view model returned by `view_for_supplementary_element_of_kind`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SupplementaryView {
    Header {
        identifier: &'static str,
        index_path: HistoryIndexPath,
        string_value: String,
    },
    Detail {
        identifier: &'static str,
        index_path: HistoryIndexPath,
        represented_item: LibraryRepresentedItem,
        selected_item: Option<CollectionViewItemView>,
    },
}

/// Pure-Rust Gregorian calendar supporting local UTC offset day-bucketing and titles
/// (mirroring `NSCalendar` usage in `VLCLibraryHistoryDataSource` / `VLCLibraryHistorySection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct HistoryCalendar {
    /// Fixed offset from UTC in seconds (e.g. `0` for UTC, `-18000` for EST).
    pub utc_offset_secs: i64,
    /// First day of the week (`0` = Sunday .. `6` = Saturday). Defaults to `0` (Sunday).
    pub first_weekday: u8,
}

impl Default for HistoryCalendar {
    fn default() -> Self {
        Self {
            utc_offset_secs: 0,
            first_weekday: 0,
        }
    }
}

impl HistoryCalendar {
    /// Creates a calendar with a fixed UTC offset in seconds and Sunday as first weekday.
    pub const fn with_utc_offset(utc_offset_secs: i64) -> Self {
        Self {
            utc_offset_secs,
            first_weekday: 0,
        }
    }

    /// Returns the local day index (`days since 1970-01-01`) for a Unix timestamp.
    pub const fn day_index(&self, epoch_secs: i64) -> i64 {
        epoch_secs
            .saturating_add(self.utc_offset_secs)
            .div_euclid(86_400)
    }

    /// Returns the Unix timestamp (UTC) corresponding to local midnight (`00:00:00`).
    pub const fn start_of_day(&self, epoch_secs: i64) -> i64 {
        self.day_index(epoch_secs)
            .saturating_mul(86_400)
            .saturating_sub(self.utc_offset_secs)
    }

    /// Returns `true` if `lhs` and `rhs` fall on the same local calendar day.
    pub const fn is_same_day(&self, lhs_epoch_secs: i64, rhs_epoch_secs: i64) -> bool {
        self.day_index(lhs_epoch_secs) == self.day_index(rhs_epoch_secs)
    }

    /// Shifts a timestamp by `days` local calendar days.
    pub const fn add_days(&self, epoch_secs: i64, days: i64) -> i64 {
        epoch_secs.saturating_add(days.saturating_mul(86_400))
    }

    /// Returns `(year, month 1..=12, day 1..=31)` in this calendar's timezone.
    pub const fn civil_date(&self, epoch_secs: i64) -> (i64, u8, u8) {
        civil_from_days(self.day_index(epoch_secs))
    }

    /// Returns weekday index (`0` = Sunday .. `6` = Saturday).
    pub const fn weekday(&self, epoch_secs: i64) -> u8 {
        // 1970-01-01 (day_index = 0) was Thursday (4).
        (self.day_index(epoch_secs) + 4).rem_euclid(7) as u8
    }

    /// Returns `true` if `lhs` and `rhs` share the same civil year and week-of-year.
    pub fn is_same_week_of_year(&self, lhs_epoch_secs: i64, rhs_epoch_secs: i64) -> bool {
        let (ly, _, _) = self.civil_date(lhs_epoch_secs);
        let (ry, _, _) = self.civil_date(rhs_epoch_secs);
        if ly != ry {
            return false;
        }
        let first = self.first_weekday.min(6) as i64;
        let l_day = self.day_index(lhs_epoch_secs);
        let r_day = self.day_index(rhs_epoch_secs);
        let l_week_start = l_day - (self.weekday(lhs_epoch_secs) as i64 - first).rem_euclid(7);
        let r_week_start = r_day - (self.weekday(rhs_epoch_secs) as i64 - first).rem_euclid(7);
        l_week_start == r_week_start
    }

    /// Formats the weekday name (`"Sunday"`..`"Saturday"`).
    pub fn weekday_name(&self, epoch_secs: i64) -> &'static str {
        const WEEKDAYS: [&str; 7] = [
            "Sunday",
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
        ];
        WEEKDAYS[self.weekday(epoch_secs) as usize]
    }

    /// Formats a full calendar date string (matching `NSDateFormatterFullStyle` in en-US).
    pub fn format_full_date(&self, epoch_secs: i64) -> String {
        const MONTHS: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let (year, month, day) = self.civil_date(epoch_secs);
        let weekday = self.weekday_name(epoch_secs);
        let month_name = MONTHS[(month.saturating_sub(1) as usize).min(11)];
        format!("{weekday}, {month_name} {day}, {year}")
    }
}

/// Howard Hinnant's civil-from-days conversion (days since 1970-01-01).
const fn civil_from_days(days: i64) -> (i64, u8, u8) {
    let z = days.saturating_add(719_468);
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u8, d as u8)
}

/// Day-grouped history section mirroring `VLCLibraryHistorySection`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHistorySection {
    pub date_epoch_secs: i64,
    pub media_items: Vec<HistoryMediaItem>,
}

impl VlcLibraryHistorySection {
    /// Creates a section for a given local midnight timestamp and media items.
    pub fn new(date_epoch_secs: i64, media_items: Vec<HistoryMediaItem>) -> Self {
        Self {
            date_epoch_secs,
            media_items,
        }
    }

    /// Groups media items into day sections sorted newest-first, mirroring
    /// `[VLCLibraryHistorySection sectionsForMediaItems:calendar:]`.
    pub fn sections_for_media_items(
        media_items: &[HistoryMediaItem],
        calendar: &HistoryCalendar,
    ) -> Vec<Self> {
        let mut sorted_items: Vec<HistoryMediaItem> = media_items.to_vec();
        sorted_items.sort_by(|left, right| right.last_played_date.cmp(&left.last_played_date));

        let mut sections = Vec::new();
        let mut day_items: Vec<HistoryMediaItem> = Vec::new();
        let mut current_day: Option<i64> = None;

        for item in sorted_items {
            if item.last_played_date <= 0 {
                continue;
            }
            let item_day = calendar.start_of_day(item.last_played_date);
            if let Some(prev_day) = current_day {
                if prev_day != item_day {
                    sections.push(Self::new(prev_day, std::mem::take(&mut day_items)));
                }
            }
            current_day = Some(item_day);
            day_items.push(item);
        }

        if let Some(day) = current_day {
            if !day_items.is_empty() {
                sections.push(Self::new(day, day_items));
            }
        }

        sections
    }

    /// Computes the localized section header title for `now_epoch_secs`, mirroring
    /// `-[VLCLibraryHistorySection titleWithCalendar:now:]`.
    pub fn title_with_calendar(&self, calendar: &HistoryCalendar, now_epoch_secs: i64) -> String {
        if calendar.is_same_day(self.date_epoch_secs, now_epoch_secs) {
            return "Today".to_string();
        }
        let yesterday = calendar.add_days(now_epoch_secs, -1);
        if calendar.is_same_day(self.date_epoch_secs, yesterday) {
            return "Yesterday".to_string();
        }
        if calendar.is_same_week_of_year(self.date_epoch_secs, now_epoch_secs) {
            return calendar.weekday_name(self.date_epoch_secs).to_string();
        }
        calendar.format_full_date(self.date_epoch_secs)
    }
}

/// Library model snapshot mirroring `VLCLibraryModel.listOfHistoryMedia`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryLibraryModel {
    pub list_of_history_media: Vec<HistoryMediaItem>,
}

impl HistoryLibraryModel {
    /// Creates a library model containing the provided history media items.
    pub fn new(list_of_history_media: Vec<HistoryMediaItem>) -> Self {
        Self {
            list_of_history_media,
        }
    }
}

/// State mirror of `NSCollectionView` + `VLCLibraryCollectionViewFlowLayout`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryCollectionViewState {
    pub data_source_attached: bool,
    pub selection_index_paths: BTreeSet<HistoryIndexPath>,
    pub selected_detail_index_path: Option<HistoryIndexPath>,
    pub layout_reset_count: u64,
    pub reload_count: u64,
}

impl Default for HistoryCollectionViewState {
    fn default() -> Self {
        Self {
            data_source_attached: true,
            selection_index_paths: BTreeSet::new(),
            selected_detail_index_path: None,
            layout_reset_count: 0,
            reload_count: 0,
        }
    }
}

impl HistoryCollectionViewState {
    /// Mirrors `[layout resetLayout]`.
    pub fn reset_layout(&mut self) {
        self.selected_detail_index_path = None;
        self.layout_reset_count = self.layout_reset_count.saturating_add(1);
    }

    /// Mirrors `[layout expandDetailSectionAtIndex:restoredPath]`.
    pub fn expand_detail_section_at_index(&mut self, index_path: HistoryIndexPath) {
        self.selected_detail_index_path = Some(index_path);
    }
}

/// State mirror of `NSTableView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryTableViewState {
    pub data_source_attached: bool,
    pub selected_row_indexes: BTreeSet<usize>,
    pub clicked_row: Option<usize>,
    pub reload_count: u64,
}

impl Default for HistoryTableViewState {
    fn default() -> Self {
        Self {
            data_source_attached: true,
            selected_row_indexes: BTreeSet::new(),
            clicked_row: None,
            reload_count: 0,
        }
    }
}

/// Pure-Rust port of `VLCLibraryHistoryDataSource`.
///
/// Manages day-grouped history sections, flat table row mapping (where header rows
/// use `HistoryIndexPath::header(section)`), selection synchronization between table
/// and collection views, detail-drawer expansion preservation across reloads, and
/// library model change notifications.
pub struct VlcLibraryHistoryDataSource {
    connected: bool,
    subscribed_notifications: Vec<&'static str>,
    calendar: HistoryCalendar,
    now_epoch_secs: i64,
    table_rows: Vec<HistoryIndexPath>,
    sections: Vec<VlcLibraryHistorySection>,
    pub library_model: Option<HistoryLibraryModel>,
    pub collection_view: Option<HistoryCollectionViewState>,
    pub table_view: Option<HistoryTableViewState>,
    table_view_active: bool,
    data_changed_handler: Option<Box<dyn FnMut()>>,
    data_changed_notifications: u64,
    played_library_ids: Vec<i64>,
    last_played_represented_item: Option<LibraryRepresentedItem>,
}

impl fmt::Debug for VlcLibraryHistoryDataSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcLibraryHistoryDataSource")
            .field("connected", &self.connected)
            .field("subscribed_notifications", &self.subscribed_notifications)
            .field("calendar", &self.calendar)
            .field("now_epoch_secs", &self.now_epoch_secs)
            .field("table_rows", &self.table_rows)
            .field("sections", &self.sections)
            .field("library_model", &self.library_model)
            .field("collection_view", &self.collection_view)
            .field("table_view", &self.table_view)
            .field("table_view_active", &self.table_view_active)
            .field(
                "has_data_changed_handler",
                &self.data_changed_handler.is_some(),
            )
            .field(
                "data_changed_notifications",
                &self.data_changed_notifications,
            )
            .field("played_library_ids", &self.played_library_ids)
            .finish()
    }
}

impl Default for VlcLibraryHistoryDataSource {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for VlcLibraryHistoryDataSource {
    fn drop(&mut self) {
        self.disconnect();
    }
}

impl VlcLibraryHistoryDataSource {
    /// Mirrors `-[VLCLibraryHistoryDataSource init]`.
    pub fn new() -> Self {
        Self {
            connected: false,
            subscribed_notifications: Vec::new(),
            calendar: HistoryCalendar::default(),
            now_epoch_secs: current_unix_timestamp(),
            table_rows: Vec::new(),
            sections: Vec::new(),
            library_model: None,
            collection_view: None,
            table_view: None,
            table_view_active: false,
            data_changed_handler: None,
            data_changed_notifications: 0,
            played_library_ids: Vec::new(),
            last_played_represented_item: None,
        }
    }

    /// Returns whether the data source is currently connected to model notifications.
    pub const fn is_connected(&self) -> bool {
        self.connected
    }

    /// Returns the currently registered notification names.
    pub fn subscribed_notifications(&self) -> &[&'static str] {
        &self.subscribed_notifications
    }

    /// Returns the currently computed day-grouped sections.
    pub fn sections(&self) -> &[VlcLibraryHistorySection] {
        &self.sections
    }

    /// Returns the flattened table row index paths (headers have `item == NS_NOT_FOUND`).
    pub fn table_rows(&self) -> &[HistoryIndexPath] {
        &self.table_rows
    }

    /// Returns whether table view mode is active.
    pub const fn table_view_active(&self) -> bool {
        self.table_view_active
    }

    /// Returns the calendar snapshot used by the last reload.
    pub const fn calendar(&self) -> HistoryCalendar {
        self.calendar
    }

    /// Sets the calendar used for future sectioning and header title formatting.
    pub fn set_calendar(&mut self, calendar: HistoryCalendar) {
        self.calendar = calendar;
    }

    /// Returns the number of times `data_changed_handler` was triggered.
    pub const fn data_changed_notifications(&self) -> u64 {
        self.data_changed_notifications
    }

    /// Sets the optional `dataChangedHandler` callback.
    pub fn set_data_changed_handler<F>(&mut self, handler: Option<F>)
    where
        F: FnMut() + 'static,
    {
        self.data_changed_handler = handler.map(|f| Box::new(f) as Box<dyn FnMut()>);
    }

    /// Returns the sequence of library IDs played via `double_click_action`.
    pub fn played_library_ids(&self) -> &[i64] {
        &self.played_library_ids
    }

    /// Returns the most recently played represented item.
    pub fn last_played_represented_item(&self) -> Option<&LibraryRepresentedItem> {
        self.last_played_represented_item.as_ref()
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource setLibraryModel:]`.
    pub fn set_library_model(&mut self, library_model: Option<HistoryLibraryModel>) {
        let reconnect = self.connected;
        self.disconnect();
        self.library_model = library_model;
        if reconnect {
            self.connect();
        }
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource connect]`.
    pub fn connect(&mut self) {
        if self.connected {
            return;
        }
        self.connected = true;
        self.subscribed_notifications = vec![
            VLC_LIBRARY_MODEL_HISTORY_MEDIA_LIST_RESET,
            VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED,
        ];
        self.reload_data();
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource disconnect]`.
    pub fn disconnect(&mut self) {
        self.connected = false;
        self.subscribed_notifications.clear();
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource libraryModelChanged:]`.
    pub fn library_model_changed(&mut self, notification_name: &str) {
        if self.connected && self.subscribed_notifications.contains(&notification_name) {
            self.reload_data();
        }
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource selectedMediaIDs]`.
    pub fn selected_media_ids(&self) -> HashSet<i64> {
        let mut selected_ids = HashSet::new();
        if self.table_view_active {
            if let Some(table_view) = &self.table_view {
                for &row in &table_view.selected_row_indexes {
                    if let Some(item) = self.library_item_at_row(row as isize) {
                        selected_ids.insert(item.library_id);
                    }
                }
            }
        } else if let Some(collection_view) = &self.collection_view {
            for &index_path in &collection_view.selection_index_paths {
                if let Some(item) = self.library_item_at_index_path(index_path) {
                    selected_ids.insert(item.library_id);
                }
            }
        }
        selected_ids
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource restoreSelectionWithMediaIDs:]`.
    pub fn restore_selection_with_media_ids(&mut self, selected_ids: &HashSet<i64>) {
        let mut selected_paths = BTreeSet::new();
        let mut selected_rows = BTreeSet::new();

        for (row, &index_path) in self.table_rows.iter().enumerate() {
            if index_path.is_header() {
                continue;
            }
            if let Some(item) = self
                .sections
                .get(index_path.section)
                .and_then(|section| section.media_items.get(index_path.item))
            {
                if selected_ids.contains(&item.library_id) {
                    selected_paths.insert(index_path);
                    selected_rows.insert(row);
                }
            }
        }

        if let Some(collection_view) = &mut self.collection_view {
            if collection_view.selection_index_paths != selected_paths {
                collection_view.selection_index_paths = selected_paths;
            }
        }

        if let Some(table_view) = &mut self.table_view {
            if table_view.selected_row_indexes != selected_rows {
                table_view.selected_row_indexes = selected_rows;
            }
        }
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource setTableViewActive:]`.
    pub fn set_table_view_active(&mut self, table_view_active: bool) {
        if self.table_view_active == table_view_active {
            return;
        }
        let selected_ids = self.selected_media_ids();
        self.table_view_active = table_view_active;
        self.restore_selection_with_media_ids(&selected_ids);
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource reloadData]` using the current system time.
    pub fn reload_data(&mut self) {
        let now = current_unix_timestamp();
        let _ = self.try_reload_data_with_calendar_and_now(self.calendar, now);
    }

    /// Validates view attachment invariants (`NSAssert`s in `reloadData`) and reloads
    /// sections, table rows, selection, and expanded detail state using `calendar` and `now`.
    pub fn try_reload_data_with_calendar_and_now(
        &mut self,
        calendar: HistoryCalendar,
        now_epoch_secs: i64,
    ) -> VlcResult<()> {
        if let Some(collection_view) = &self.collection_view {
            if !collection_view.data_source_attached {
                return Err(VlcError::InvalidArg(
                    "Cannot reload a collection view with a different data source".to_string(),
                ));
            }
        }
        if let Some(table_view) = &self.table_view {
            if !table_view.data_source_attached {
                return Err(VlcError::InvalidArg(
                    "Cannot reload a table view with a different data source".to_string(),
                ));
            }
        }

        let expanded_item_id = self
            .collection_view
            .as_ref()
            .and_then(|cv| cv.selected_detail_index_path)
            .and_then(|path| self.library_item_at_index_path(path))
            .map(|item| item.library_id);

        let selected_ids = self.selected_media_ids();

        if let Some(collection_view) = &mut self.collection_view {
            collection_view.selection_index_paths.clear();
            collection_view.reset_layout();
        }

        self.calendar = calendar;
        self.now_epoch_secs = now_epoch_secs;

        let history_items: &[HistoryMediaItem] = self
            .library_model
            .as_ref()
            .map(|model| model.list_of_history_media.as_slice())
            .unwrap_or(&[]);
        self.sections =
            VlcLibraryHistorySection::sections_for_media_items(history_items, &self.calendar);

        let mut table_rows = Vec::new();
        for (section_index, section) in self.sections.iter().enumerate() {
            table_rows.push(HistoryIndexPath::header(section_index));
            for item_index in 0..section.media_items.len() {
                table_rows.push(HistoryIndexPath::new(item_index, section_index));
            }
        }
        self.table_rows = table_rows;

        if let Some(collection_view) = &mut self.collection_view {
            collection_view.reload_count = collection_view.reload_count.saturating_add(1);
        }
        if let Some(table_view) = &mut self.table_view {
            table_view.reload_count = table_view.reload_count.saturating_add(1);
        }

        self.restore_selection_with_media_ids(&selected_ids);

        if !self.table_view_active {
            if let Some(expanded_id) = expanded_item_id {
                if let Some(restored_path) = self.index_path_for_library_id(expanded_id) {
                    if let Some(collection_view) = &mut self.collection_view {
                        if collection_view.selection_index_paths.contains(&restored_path) {
                            collection_view.expand_detail_section_at_index(restored_path);
                        }
                    }
                }
            }
        }

        self.data_changed_notifications = self.data_changed_notifications.saturating_add(1);
        if let Some(handler) = &mut self.data_changed_handler {
            handler();
        }

        Ok(())
    }

    // -------------------------------------------------------------------------
    // Table view data source
    // -------------------------------------------------------------------------

    /// Mirrors `-[VLCLibraryHistoryDataSource numberOfRowsInTableView:]`.
    pub fn number_of_rows_in_table_view(&self) -> usize {
        self.table_rows.len()
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource isHeaderRow:]`.
    pub fn is_header_row(&self, row: isize) -> bool {
        if row < 0 {
            return false;
        }
        self.table_rows
            .get(row as usize)
            .is_some_and(|index_path| index_path.is_header())
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource titleForRow:]`.
    pub fn title_for_row(&self, row: isize) -> String {
        if !self.is_header_row(row) {
            return String::new();
        }
        let section_index = self.table_rows[row as usize].section;
        self.sections
            .get(section_index)
            .map(|section| section.title_with_calendar(&self.calendar, self.now_epoch_secs))
            .unwrap_or_default()
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource representedItemForHeaderRow:]`.
    pub fn represented_item_for_header_row(&self, row: isize) -> Option<LibraryRepresentedItem> {
        if !self.is_header_row(row) {
            return None;
        }
        let section_index = self.table_rows[row as usize].section;
        let section = self.sections.get(section_index)?;
        let title = self.title_for_row(row);
        Some(LibraryRepresentedItem::with_dummy_group(
            title,
            section.media_items.clone(),
            ParentGroupType::Unknown,
        ))
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource currentParentType]`.
    pub const fn current_parent_type(&self) -> ParentGroupType {
        ParentGroupType::Unknown
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource libraryItemAtRow:forTableView:]`.
    pub fn library_item_at_row(&self, row: isize) -> Option<&HistoryMediaItem> {
        if row < 0 || self.is_header_row(row) {
            return None;
        }
        let index_path = *self.table_rows.get(row as usize)?;
        self.library_item_at_index_path(index_path)
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource rowForLibraryItem:]`.
    pub fn row_for_library_item(&self, library_item: Option<&HistoryMediaItem>) -> usize {
        let Some(item) = library_item else {
            return NS_NOT_FOUND;
        };
        let Some(index_path) = self.index_path_for_library_id(item.library_id) else {
            return NS_NOT_FOUND;
        };
        self.table_rows
            .iter()
            .position(|&candidate| candidate == index_path)
            .unwrap_or(NS_NOT_FOUND)
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource tableView:pasteboardWriterForRow:]`.
    pub fn pasteboard_writer_for_row(&self, row: isize) -> Option<LibraryPasteboardItem> {
        self.library_item_at_row(row)
            .map(LibraryPasteboardItem::from_media_item)
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource doubleClickAction:]`.
    ///
    /// Pass `from_table_view = true` when invoked by `self.tableView`.
    pub fn double_click_action(&mut self, from_table_view: bool) {
        if !from_table_view {
            return;
        }
        let Some(clicked_row) = self.table_view.as_ref().and_then(|tv| tv.clicked_row) else {
            return;
        };
        let Some(item) = self.library_item_at_row(clicked_row as isize).cloned() else {
            return;
        };
        let represented_item =
            LibraryRepresentedItem::with_media(item.clone(), self.current_parent_type());
        self.played_library_ids.push(item.library_id);
        self.last_played_represented_item = Some(represented_item);
    }

    // -------------------------------------------------------------------------
    // Collection view data source
    // -------------------------------------------------------------------------

    /// Mirrors `-[VLCLibraryHistoryDataSource numberOfSectionsInCollectionView:]`.
    pub fn number_of_sections_in_collection_view(&self) -> usize {
        self.sections.len()
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource collectionView:numberOfItemsInSection:]`.
    pub fn number_of_items_in_section(&self, section: isize) -> usize {
        if section < 0 {
            return 0;
        }
        self.sections
            .get(section as usize)
            .map(|sec| sec.media_items.len())
            .unwrap_or(0)
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource libraryItemAtIndexPath:forCollectionView:]`.
    pub fn library_item_at_index_path(
        &self,
        index_path: HistoryIndexPath,
    ) -> Option<&HistoryMediaItem> {
        if index_path.is_header() {
            return None;
        }
        self.sections
            .get(index_path.section)
            .and_then(|section| section.media_items.get(index_path.item))
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource indexPathForLibraryItem:]`.
    pub fn index_path_for_library_item(
        &self,
        library_item: &HistoryMediaItem,
    ) -> Option<HistoryIndexPath> {
        self.index_path_for_library_id(library_item.library_id)
    }

    /// Finds the `HistoryIndexPath` for a given `library_id`.
    pub fn index_path_for_library_id(&self, library_id: i64) -> Option<HistoryIndexPath> {
        for (section_idx, section) in self.sections.iter().enumerate() {
            if let Some(item_idx) = section
                .media_items
                .iter()
                .position(|item| item.library_id == library_id)
            {
                return Some(HistoryIndexPath::new(item_idx, section_idx));
            }
        }
        None
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource representedItemsAtIndexPaths:forCollectionView:]`.
    pub fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<HistoryIndexPath>,
    ) -> Vec<LibraryRepresentedItem> {
        let mut items = Vec::new();
        for &index_path in index_paths {
            if let Some(item) = self.library_item_at_index_path(index_path) {
                items.push(LibraryRepresentedItem::with_media(
                    item.clone(),
                    ParentGroupType::Unknown,
                ));
            }
        }
        items
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource collectionView:itemForRepresentedObjectAtIndexPath:]`.
    pub fn item_for_represented_object_at_index_path(
        &self,
        index_path: HistoryIndexPath,
    ) -> Option<CollectionViewItemView> {
        let item = self.library_item_at_index_path(index_path)?.clone();
        Some(CollectionViewItemView {
            identifier: VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER,
            index_path,
            represented_item: LibraryRepresentedItem::with_media(item, ParentGroupType::Unknown),
            shows_mark_unplayed_button: true,
        })
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource collectionView:viewForSupplementaryElementOfKind:atIndexPath:]`.
    pub fn view_for_supplementary_element_of_kind(
        &self,
        kind: SupplementaryElementKind,
        index_path: HistoryIndexPath,
    ) -> Option<SupplementaryView> {
        match kind {
            SupplementaryElementKind::SectionHeader => {
                let section = self.sections.get(index_path.section)?;
                let string_value =
                    section.title_with_calendar(&self.calendar, self.now_epoch_secs);
                Some(SupplementaryView::Header {
                    identifier: VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER,
                    index_path,
                    string_value,
                })
            }
            SupplementaryElementKind::MediaItemDetail => {
                let item = self.library_item_at_index_path(index_path)?.clone();
                let selected_item = self.item_for_represented_object_at_index_path(index_path);
                Some(SupplementaryView::Detail {
                    identifier:
                        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER,
                    index_path,
                    represented_item: LibraryRepresentedItem::with_media(
                        item,
                        ParentGroupType::Unknown,
                    ),
                    selected_item,
                })
            }
        }
    }

    /// Mirrors `-[VLCLibraryHistoryDataSource supplementaryDetailViewKind]`.
    pub const fn supplementary_detail_view_kind(&self) -> &'static str {
        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
    }
}

fn current_unix_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_items() -> Vec<HistoryMediaItem> {
        // 2026-04-06 12:00:00 UTC = 1775476800 (Monday)
        // 2026-04-05 15:00:00 UTC = 1775401200 (Sunday, same week if first_weekday=0)
        // 2026-04-04 10:00:00 UTC = 1775296800 (Saturday, previous week)
        // 2026-04-06 08:00:00 UTC = 1775462400 (Monday)
        vec![
            HistoryMediaItem::new(101, 1_775_462_400, "Morning Clip"),
            HistoryMediaItem::new(102, 1_775_476_800, "Noon Documentary"),
            HistoryMediaItem::new(103, 1_775_401_200, "Yesterday Movie"),
            HistoryMediaItem::new(104, 1_775_296_800, "Last Week Talk"),
            HistoryMediaItem::new(105, 0, "Unplayed Should Be Skipped"),
        ]
    }

    #[test]
    fn test_sections_and_table_rows_grouping() {
        let now = 1_775_480_400; // 2026-04-06 13:00:00 UTC
        let mut ds = VlcLibraryHistoryDataSource::new();
        ds.library_model = Some(HistoryLibraryModel::new(sample_items()));
        ds.collection_view = Some(HistoryCollectionViewState::default());
        ds.table_view = Some(HistoryTableViewState::default());

        ds.try_reload_data_with_calendar_and_now(HistoryCalendar::default(), now)
            .expect("reload should succeed");

        assert_eq!(ds.number_of_sections_in_collection_view(), 3);
        assert_eq!(ds.number_of_items_in_section(0), 2);
        assert_eq!(ds.number_of_items_in_section(1), 1);
        assert_eq!(ds.number_of_items_in_section(2), 1);
        assert_eq!(ds.number_of_items_in_section(-1), 0);

        // 3 headers + 4 items = 7 table rows
        assert_eq!(ds.number_of_rows_in_table_view(), 7);
        assert!(ds.is_header_row(0));
        assert!(!ds.is_header_row(1));
        assert_eq!(ds.title_for_row(0), "Today");
        assert_eq!(ds.title_for_row(3), "Yesterday");
        assert_eq!(ds.title_for_row(5), "Saturday, April 4, 2026");
        assert_eq!(ds.title_for_row(1), "");

        // Newest item (102) appears first in section 0 (table row 1)
        assert_eq!(ds.library_item_at_row(1).map(|i| i.library_id), Some(102));
        assert_eq!(ds.library_item_at_row(2).map(|i| i.library_id), Some(101));
        assert_eq!(ds.row_for_library_item(None), NS_NOT_FOUND);
        assert_eq!(
            ds.row_for_library_item(ds.library_item_at_row(1)),
            1
        );
    }

    #[test]
    fn test_selection_sync_and_detail_expansion_preserved_on_reload() {
        let now = 1_775_480_400;
        let mut ds = VlcLibraryHistoryDataSource::new();
        ds.library_model = Some(HistoryLibraryModel::new(sample_items()));
        ds.collection_view = Some(HistoryCollectionViewState::default());
        ds.table_view = Some(HistoryTableViewState::default());
        ds.try_reload_data_with_calendar_and_now(HistoryCalendar::default(), now)
            .unwrap();

        // Select item 101 at (section 0, item 1) and expand its detail view
        let path_101 = ds.index_path_for_library_id(101).unwrap();
        let cv = ds.collection_view.as_mut().unwrap();
        cv.selection_index_paths.insert(path_101);
        cv.expand_detail_section_at_index(path_101);

        // Switch to table view active -> selection should sync to table row 2
        ds.set_table_view_active(true);
        assert_eq!(
            ds.table_view.as_ref().unwrap().selected_row_indexes,
            BTreeSet::from([2usize])
        );
        assert_eq!(ds.selected_media_ids(), HashSet::from([101]));

        // Switch back to collection view active and insert a newer item so 101 shifts index
        ds.set_table_view_active(false);
        ds.library_model
            .as_mut()
            .unwrap()
            .list_of_history_media
            .push(HistoryMediaItem::new(106, now - 60, "Latest Clip"));

        ds.try_reload_data_with_calendar_and_now(HistoryCalendar::default(), now)
            .unwrap();

        let shifted_101 = ds.index_path_for_library_id(101).unwrap();
        assert_eq!(shifted_101, HistoryIndexPath::new(2, 0));
        let cv = ds.collection_view.as_ref().unwrap();
        assert!(cv.selection_index_paths.contains(&shifted_101));
        assert_eq!(cv.selected_detail_index_path, Some(shifted_101));
    }

    #[test]
    fn test_connect_notifications_double_click_and_supplementary_views() {
        let now = 1_775_480_400;
        let mut ds = VlcLibraryHistoryDataSource::new();
        ds.collection_view = Some(HistoryCollectionViewState::default());
        ds.table_view = Some(HistoryTableViewState::default());
        ds.set_library_model(Some(HistoryLibraryModel::new(sample_items())));
        assert!(!ds.is_connected());

        ds.connect();
        assert!(ds.is_connected());
        assert_eq!(
            ds.subscribed_notifications(),
            &[
                VLC_LIBRARY_MODEL_HISTORY_MEDIA_LIST_RESET,
                VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED,
            ]
        );

        let before_reloads = ds.data_changed_notifications();
        ds.library_model_changed("UnrelatedNotification");
        assert_eq!(ds.data_changed_notifications(), before_reloads);

        ds.library_model_changed(VLC_LIBRARY_MODEL_HISTORY_MEDIA_LIST_RESET);
        assert_eq!(ds.data_changed_notifications(), before_reloads + 1);

        // Reload deterministically for supplementary & double-click assertions
        ds.try_reload_data_with_calendar_and_now(HistoryCalendar::default(), now)
            .unwrap();
        let header = ds
            .view_for_supplementary_element_of_kind(
                SupplementaryElementKind::SectionHeader,
                HistoryIndexPath::new(0, 0),
            )
            .unwrap();
        assert_eq!(
            header,
            SupplementaryView::Header {
                identifier: VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER,
                index_path: HistoryIndexPath::new(0, 0),
                string_value: "Today".to_string(),
            }
        );

        let item_view = ds
            .item_for_represented_object_at_index_path(HistoryIndexPath::new(0, 0))
            .unwrap();
        assert!(item_view.shows_mark_unplayed_button);
        assert_eq!(ds.supplementary_detail_view_kind(), VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND);

        ds.table_view.as_mut().unwrap().clicked_row = Some(1);
        ds.double_click_action(false);
        assert!(ds.played_library_ids().is_empty());
        ds.double_click_action(true);
        assert_eq!(ds.played_library_ids(), &[102]);
    }

    #[test]
    fn test_reload_rejects_mismatched_view_datasource() {
        let mut ds = VlcLibraryHistoryDataSource::new();
        ds.collection_view = Some(HistoryCollectionViewState {
            data_source_attached: false,
            ..Default::default()
        });

        let err = ds
            .try_reload_data_with_calendar_and_now(HistoryCalendar::default(), 1_775_480_400)
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
