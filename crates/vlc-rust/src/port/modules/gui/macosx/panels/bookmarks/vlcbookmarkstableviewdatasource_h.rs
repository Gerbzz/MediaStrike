//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/panels/bookmarks/VLCBookmarksTableViewDataSource.h`
//!
//! Upstream provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN (Claudio Cambra)
//! - Licensed under GNU GPL-2.0-or-later (and compatible with upstream VLC
//!   LGPL-2.1-or-later / GPL-2.0-or-later module licensing).
//!
//! Provides the macOS bookmarks table-view data source constants, bookmark
//! value model, column descriptors, `NSTableViewDataSource`-equivalent trait,
//! and stateful `VlcBookmarksTableViewDataSource` controller.

use std::collections::HashMap;

use crate::prelude::*;

/// Notification name posted whenever the data source updates its bookmark list.
pub const VLC_BOOKMARKS_DID_CHANGE_NOTIFICATION: &str = "VLCBookmarksDidChangeNotification";

/// Table cell view identifier for bookmark table cells.
pub const VLC_BOOKMARKS_TABLE_VIEW_CELL_IDENTIFIER: &str = "VLCBookmarksTableViewCellIdentifier";

/// Table column identifier for the bookmark name column.
pub const VLC_BOOKMARKS_TABLE_VIEW_NAME_TABLE_COLUMN_IDENTIFIER: &str = "name";

/// Table column identifier for the bookmark description column.
pub const VLC_BOOKMARKS_TABLE_VIEW_DESCRIPTION_TABLE_COLUMN_IDENTIFIER: &str = "description";

/// Table column identifier for the bookmark time-offset column.
pub const VLC_BOOKMARKS_TABLE_VIEW_TIME_TABLE_COLUMN_IDENTIFIER: &str = "time_offset";

/// Default name assigned when creating a new bookmark.
const DEFAULT_BOOKMARK_NAME: &str = "New bookmark";

/// Default description assigned when creating a new bookmark.
const DEFAULT_BOOKMARK_DESCRIPTION: &str = "Description of new bookmark.";

/// Typed representation of the columns exposed by `VLCBookmarksTableViewDataSource`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcBookmarkTableColumn {
    Name,
    Description,
    TimeOffset,
}

impl VlcBookmarkTableColumn {
    /// Parses an upstream `NSTableColumn` identifier string into a typed column.
    pub fn from_identifier(identifier: &str) -> Option<Self> {
        match identifier {
            VLC_BOOKMARKS_TABLE_VIEW_NAME_TABLE_COLUMN_IDENTIFIER => Some(Self::Name),
            VLC_BOOKMARKS_TABLE_VIEW_DESCRIPTION_TABLE_COLUMN_IDENTIFIER => Some(Self::Description),
            VLC_BOOKMARKS_TABLE_VIEW_TIME_TABLE_COLUMN_IDENTIFIER => Some(Self::TimeOffset),
            _ => None,
        }
    }

    /// Returns the canonical upstream `NSTableColumn` identifier string.
    pub const fn identifier(self) -> &'static str {
        match self {
            Self::Name => VLC_BOOKMARKS_TABLE_VIEW_NAME_TABLE_COLUMN_IDENTIFIER,
            Self::Description => VLC_BOOKMARKS_TABLE_VIEW_DESCRIPTION_TABLE_COLUMN_IDENTIFIER,
            Self::TimeOffset => VLC_BOOKMARKS_TABLE_VIEW_TIME_TABLE_COLUMN_IDENTIFIER,
        }
    }
}

/// Pure-Rust representation of the forward-declared `@class VLCBookmark`.
///
/// Stores bookmark metadata associated with a media library item, with
/// `bookmark_time` expressed in milliseconds (matching `MS_FROM_VLC_TICK`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcBookmark {
    pub media_library_item_id: i64,
    pub bookmark_time: i64,
    pub bookmark_name: String,
    pub bookmark_description: String,
}

impl VlcBookmark {
    /// Creates a new bookmark record from millisecond timestamp and text fields.
    pub fn new(
        media_library_item_id: i64,
        bookmark_time: i64,
        bookmark_name: impl Into<String>,
        bookmark_description: impl Into<String>,
    ) -> Self {
        Self {
            media_library_item_id,
            bookmark_time,
            bookmark_name: bookmark_name.into(),
            bookmark_description: bookmark_description.into(),
        }
    }

    /// Creates a bookmark record from a `VlcTick` playback position.
    pub fn from_tick(
        media_library_item_id: i64,
        tick: VlcTick,
        bookmark_name: impl Into<String>,
        bookmark_description: impl Into<String>,
    ) -> Self {
        Self::new(
            media_library_item_id,
            ms_from_vlc_tick(tick),
            bookmark_name,
            bookmark_description,
        )
    }

    /// Converts `bookmark_time` (milliseconds) back into a `VlcTick`.
    pub const fn time_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.bookmark_time)
    }

    /// Formats `bookmark_time` into `HH:MM:SS` or `MM:SS` at second resolution,
    /// matching `[NSString stringWithTime:bookmark.bookmarkTime / 1000]`.
    pub fn formatted_time(&self) -> String {
        let total_seconds = (self.bookmark_time / 1_000).max(0);
        let hours = total_seconds / 3_600;
        let minutes = (total_seconds % 3_600) / 60;
        let seconds = total_seconds % 60;
        if hours > 0 {
            format!("{hours:02}:{minutes:02}:{seconds:02}")
        } else {
            format!("{minutes:02}:{seconds:02}")
        }
    }

    /// Parses a user-entered time string (`SS`, `MM:SS`, or `HH:MM:SS`) into milliseconds.
    pub fn parse_time_ms(input: &str) -> VlcResult<i64> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty bookmark time string".to_string()));
        }

        let parts: Vec<&str> = trimmed.split(':').collect();
        let total_seconds: i64 = match parts.as_slice() {
            [secs] => secs
                .parse::<i64>()
                .map_err(|_| VlcError::InvalidArg(format!("invalid seconds value: {trimmed}")))?,
            [mins, secs] => {
                let m = mins.parse::<i64>().map_err(|_| {
                    VlcError::InvalidArg(format!("invalid minutes value: {trimmed}"))
                })?;
                let s = secs.parse::<i64>().map_err(|_| {
                    VlcError::InvalidArg(format!("invalid seconds value: {trimmed}"))
                })?;
                if m < 0 || !(0..60).contains(&s) {
                    return Err(VlcError::InvalidArg(format!(
                        "time components out of range: {trimmed}"
                    )));
                }
                m.saturating_mul(60).saturating_add(s)
            }
            [hours, mins, secs] => {
                let h = hours.parse::<i64>().map_err(|_| {
                    VlcError::InvalidArg(format!("invalid hours value: {trimmed}"))
                })?;
                let m = mins.parse::<i64>().map_err(|_| {
                    VlcError::InvalidArg(format!("invalid minutes value: {trimmed}"))
                })?;
                let s = secs.parse::<i64>().map_err(|_| {
                    VlcError::InvalidArg(format!("invalid seconds value: {trimmed}"))
                })?;
                if h < 0 || !(0..60).contains(&m) || !(0..60).contains(&s) {
                    return Err(VlcError::InvalidArg(format!(
                        "time components out of range: {trimmed}"
                    )));
                }
                h.saturating_mul(3_600)
                    .saturating_add(m.saturating_mul(60))
                    .saturating_add(s)
            }
            _ => {
                return Err(VlcError::InvalidArg(format!(
                    "unsupported time format: {trimmed}"
                )));
            }
        };

        if total_seconds < 0 {
            return Err(VlcError::InvalidArg(format!(
                "bookmark time cannot be negative: {trimmed}"
            )));
        }

        Ok(total_seconds.saturating_mul(1_000))
    }
}

/// Abstracts the media library bookmark persistence backend (`vlc_ml_*_bookmark`).
pub trait BookmarksLibraryStore {
    fn list_media_bookmarks(&self, library_item_id: i64) -> VlcResult<Vec<VlcBookmark>>;
    fn add_media_bookmark(&mut self, library_item_id: i64, bookmark_time_ms: i64) -> VlcResult<()>;
    fn update_media_bookmark(
        &mut self,
        library_item_id: i64,
        bookmark_time_ms: i64,
        name: &str,
        description: &str,
    ) -> VlcResult<()>;
    fn remove_media_bookmark(
        &mut self,
        library_item_id: i64,
        bookmark_time_ms: i64,
    ) -> VlcResult<()>;
    fn remove_all_media_bookmarks(&mut self, library_item_id: i64) -> VlcResult<()>;
}

/// Deterministic in-memory bookmark store modeling VLC media library bookmark storage.
#[derive(Debug, Default, Clone)]
pub struct InMemoryBookmarksStore {
    items: HashMap<i64, Vec<VlcBookmark>>,
}

impl InMemoryBookmarksStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl BookmarksLibraryStore for InMemoryBookmarksStore {
    fn list_media_bookmarks(&self, library_item_id: i64) -> VlcResult<Vec<VlcBookmark>> {
        if library_item_id <= 0 {
            return Err(VlcError::InvalidArg(
                "library_item_id must be positive".to_string(),
            ));
        }
        Ok(self
            .items
            .get(&library_item_id)
            .cloned()
            .unwrap_or_default())
    }

    fn add_media_bookmark(&mut self, library_item_id: i64, bookmark_time_ms: i64) -> VlcResult<()> {
        if library_item_id <= 0 || bookmark_time_ms < 0 {
            return Err(VlcError::InvalidArg(
                "invalid library_item_id or negative bookmark time".to_string(),
            ));
        }

        let entry = self.items.entry(library_item_id).or_default();
        if entry
            .iter()
            .any(|existing| existing.bookmark_time == bookmark_time_ms)
        {
            return Err(VlcError::Generic(format!(
                "bookmark at {bookmark_time_ms} ms already exists"
            )));
        }

        entry.push(VlcBookmark::new(
            library_item_id,
            bookmark_time_ms,
            String::new(),
            String::new(),
        ));
        entry.sort_by_key(|b| b.bookmark_time);
        Ok(())
    }

    fn update_media_bookmark(
        &mut self,
        library_item_id: i64,
        bookmark_time_ms: i64,
        name: &str,
        description: &str,
    ) -> VlcResult<()> {
        let entry = self.items.get_mut(&library_item_id).ok_or_else(|| {
            VlcError::NotFound(format!("no bookmarks for item {library_item_id}"))
        })?;

        let bookmark = entry
            .iter_mut()
            .find(|b| b.bookmark_time == bookmark_time_ms)
            .ok_or_else(|| {
                VlcError::NotFound(format!(
                    "bookmark at {bookmark_time_ms} ms not found for item {library_item_id}"
                ))
            })?;

        bookmark.bookmark_name = name.to_string();
        bookmark.bookmark_description = description.to_string();
        Ok(())
    }

    fn remove_media_bookmark(
        &mut self,
        library_item_id: i64,
        bookmark_time_ms: i64,
    ) -> VlcResult<()> {
        if let Some(entry) = self.items.get_mut(&library_item_id) {
            entry.retain(|b| b.bookmark_time != bookmark_time_ms);
        }
        Ok(())
    }

    fn remove_all_media_bookmarks(&mut self, library_item_id: i64) -> VlcResult<()> {
        self.items.remove(&library_item_id);
        Ok(())
    }
}

/// Lightweight observable state mirroring `@property (readwrite) NSTableView *tableView`
/// and `NSNotificationCenter` broadcasts.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct BookmarksTableViewHandle {
    pub identifier: Option<String>,
    pub reload_count: usize,
    pub posted_notifications: Vec<&'static str>,
}

impl BookmarksTableViewHandle {
    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    pub fn post_notification(&mut self, name: &'static str) {
        self.posted_notifications.push(name);
    }
}

/// Pure-Rust equivalent of Cocoa's `NSTableViewDataSource` protocol methods
/// implemented by `VLCBookmarksTableViewDataSource`.
pub trait NsTableViewDataSource {
    fn number_of_rows(&self) -> usize;
    fn object_value_for_table_column(&self, column_identifier: &str, row: isize) -> String;
    fn set_object_value_for_table_column(
        &mut self,
        value: &str,
        column_identifier: &str,
        row: isize,
    ) -> VlcResult<()>;
}

/// Pure-Rust port of `@interface VLCBookmarksTableViewDataSource : NSObject<NSTableViewDataSource>`.
pub struct VlcBookmarksTableViewDataSource {
    library_item_id: i64,
    bookmarks: Vec<VlcBookmark>,
    current_player_time: VlcTick,
    table_view: BookmarksTableViewHandle,
    store: Box<dyn BookmarksLibraryStore>,
}

impl Default for VlcBookmarksTableViewDataSource {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcBookmarksTableViewDataSource {
    /// Creates a new data source backed by an empty in-memory media library store.
    pub fn new() -> Self {
        Self::with_store(Box::new(InMemoryBookmarksStore::new()))
    }

    /// Creates a new data source backed by a custom [`BookmarksLibraryStore`].
    pub fn with_store(store: Box<dyn BookmarksLibraryStore>) -> Self {
        Self {
            library_item_id: -1,
            bookmarks: Vec::new(),
            current_player_time: -1,
            table_view: BookmarksTableViewHandle::default(),
            store,
        }
    }

    /// `@property (nonatomic, readonly) int64_t libraryItemId;`
    pub const fn library_item_id(&self) -> i64 {
        self.library_item_id
    }

    /// Updates the active media library item ID and refreshes the cached bookmarks list.
    pub fn set_library_item_id(&mut self, library_item_id: i64) -> VlcResult<()> {
        self.library_item_id = library_item_id;
        self.update_bookmarks()
    }

    /// Sets the current playback position (`VlcTick`) used by `can_add_bookmark` and `add_bookmark`.
    pub fn set_current_player_time(&mut self, time: VlcTick) {
        self.current_player_time = time;
    }

    /// `@property (readonly) NSArray<VLCBookmark *> *bookmarks;`
    pub fn bookmarks(&self) -> &[VlcBookmark] {
        &self.bookmarks
    }

    /// `@property (readonly) BOOL canAddBookmark;`
    pub const fn can_add_bookmark(&self) -> bool {
        self.library_item_id > 0 && self.current_player_time >= 0
    }

    /// `@property (readwrite) NSTableView *tableView;`
    pub const fn table_view(&self) -> &BookmarksTableViewHandle {
        &self.table_view
    }

    /// Mutable access to the bound table view handle.
    pub fn table_view_mut(&mut self) -> &mut BookmarksTableViewHandle {
        &mut self.table_view
    }

    /// `- (void)addBookmark;`
    pub fn add_bookmark(&mut self) -> VlcResult<()> {
        if !self.can_add_bookmark() {
            return Err(VlcError::InvalidArg(
                "cannot add bookmark without positive library_item_id and non-negative player time"
                    .to_string(),
            ));
        }

        let bookmark_time = ms_from_vlc_tick(self.current_player_time);
        self.store
            .add_media_bookmark(self.library_item_id, bookmark_time)?;
        self.store.update_media_bookmark(
            self.library_item_id,
            bookmark_time,
            DEFAULT_BOOKMARK_NAME,
            DEFAULT_BOOKMARK_DESCRIPTION,
        )?;

        self.update_bookmarks()
    }

    /// `- (void)editBookmark:(VLCBookmark *)editedBookmark originalBookmark:(VLCBookmark *)originalBookmark;`
    pub fn edit_bookmark(
        &mut self,
        edited_bookmark: &VlcBookmark,
        original_bookmark: &VlcBookmark,
    ) -> VlcResult<()> {
        if self.library_item_id <= 0 {
            return Err(VlcError::NoObj);
        }

        if original_bookmark.bookmark_time != edited_bookmark.bookmark_time {
            self.store
                .remove_media_bookmark(self.library_item_id, original_bookmark.bookmark_time)?;
            self.store
                .add_media_bookmark(self.library_item_id, edited_bookmark.bookmark_time)?;
        }

        self.store.update_media_bookmark(
            self.library_item_id,
            edited_bookmark.bookmark_time,
            &edited_bookmark.bookmark_name,
            &edited_bookmark.bookmark_description,
        )?;

        self.update_bookmarks()
    }

    /// `- (void)removeBookmarkWithTime:(const int64_t)bookmarkTime;`
    pub fn remove_bookmark_with_time(&mut self, bookmark_time: i64) -> VlcResult<()> {
        if self.library_item_id <= 0 {
            return Err(VlcError::NoObj);
        }

        self.store
            .remove_media_bookmark(self.library_item_id, bookmark_time)?;
        self.update_bookmarks()
    }

    /// `- (void)removeBookmark:(VLCBookmark *)bookmark;`
    pub fn remove_bookmark(&mut self, bookmark: &VlcBookmark) -> VlcResult<()> {
        self.remove_bookmark_with_time(bookmark.bookmark_time)
    }

    /// `- (void)clearBookmarks;`
    pub fn clear_bookmarks(&mut self) -> VlcResult<()> {
        if self.library_item_id <= 0 {
            return Err(VlcError::NoObj);
        }

        self.store
            .remove_all_media_bookmarks(self.library_item_id)?;
        self.update_bookmarks()
    }

    /// `- (void)updateBookmarks;`
    pub fn update_bookmarks(&mut self) -> VlcResult<()> {
        if self.library_item_id > 0 {
            self.bookmarks = self.store.list_media_bookmarks(self.library_item_id)?;
        } else {
            self.bookmarks.clear();
        }

        self.table_view.reload_data();
        self.table_view
            .post_notification(VLC_BOOKMARKS_DID_CHANGE_NOTIFICATION);
        Ok(())
    }

    /// `- (nullable VLCBookmark *)bookmarkForRow:(NSInteger)row;`
    pub fn bookmark_for_row(&self, row: isize) -> Option<&VlcBookmark> {
        if row < 0 {
            return None;
        }
        self.bookmarks.get(row as usize)
    }
}

impl NsTableViewDataSource for VlcBookmarksTableViewDataSource {
    fn number_of_rows(&self) -> usize {
        self.bookmarks.len()
    }

    fn object_value_for_table_column(&self, column_identifier: &str, row: isize) -> String {
        let Some(bookmark) = self.bookmark_for_row(row) else {
            return String::new();
        };

        match VlcBookmarkTableColumn::from_identifier(column_identifier) {
            Some(VlcBookmarkTableColumn::Name) => bookmark.bookmark_name.clone(),
            Some(VlcBookmarkTableColumn::Description) => bookmark.bookmark_description.clone(),
            Some(VlcBookmarkTableColumn::TimeOffset) => bookmark.formatted_time(),
            None => String::new(),
        }
    }

    fn set_object_value_for_table_column(
        &mut self,
        value: &str,
        column_identifier: &str,
        row: isize,
    ) -> VlcResult<()> {
        let original_bookmark = self
            .bookmark_for_row(row)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(format!("no bookmark at row {row}")))?;
        let mut edited_bookmark = original_bookmark.clone();

        match VlcBookmarkTableColumn::from_identifier(column_identifier) {
            Some(VlcBookmarkTableColumn::Name) => {
                edited_bookmark.bookmark_name = value.to_string();
            }
            Some(VlcBookmarkTableColumn::Description) => {
                edited_bookmark.bookmark_description = value.to_string();
            }
            Some(VlcBookmarkTableColumn::TimeOffset) => {
                edited_bookmark.bookmark_time = VlcBookmark::parse_time_ms(value)?;
            }
            None => {
                return Err(VlcError::InvalidArg(format!(
                    "unknown table column identifier: {column_identifier}"
                )));
            }
        }

        self.edit_bookmark(&edited_bookmark, &original_bookmark)?;
        self.table_view.reload_data();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_column_identifiers_match_upstream() {
        assert_eq!(
            VLC_BOOKMARKS_DID_CHANGE_NOTIFICATION,
            "VLCBookmarksDidChangeNotification"
        );
        assert_eq!(
            VLC_BOOKMARKS_TABLE_VIEW_CELL_IDENTIFIER,
            "VLCBookmarksTableViewCellIdentifier"
        );
        assert_eq!(
            VlcBookmarkTableColumn::from_identifier("name"),
            Some(VlcBookmarkTableColumn::Name)
        );
        assert_eq!(
            VlcBookmarkTableColumn::from_identifier("description"),
            Some(VlcBookmarkTableColumn::Description)
        );
        assert_eq!(
            VlcBookmarkTableColumn::from_identifier("time_offset"),
            Some(VlcBookmarkTableColumn::TimeOffset)
        );
        assert_eq!(VlcBookmarkTableColumn::from_identifier("unknown"), None);
    }

    #[test]
    fn add_edit_remove_and_clear_bookmarks_lifecycle() {
        let mut ds = VlcBookmarksTableViewDataSource::new();
        assert!(!ds.can_add_bookmark());
        assert_eq!(ds.library_item_id(), -1);
        assert_eq!(ds.bookmark_for_row(0), None);
        assert_eq!(ds.bookmark_for_row(-1), None);

        ds.set_library_item_id(42).expect("valid library item id");
        ds.set_current_player_time(vlc_tick_from_sec(75));
        assert!(ds.can_add_bookmark());

        ds.add_bookmark().expect("add bookmark at 75s");
        assert_eq!(ds.number_of_rows(), 1);
        let first = ds.bookmark_for_row(0).expect("row 0 exists").clone();
        assert_eq!(first.bookmark_time, 75_000);
        assert_eq!(first.bookmark_name, "New bookmark");
        assert_eq!(
            ds.object_value_for_table_column(
                VLC_BOOKMARKS_TABLE_VIEW_TIME_TABLE_COLUMN_IDENTIFIER,
                0
            ),
            "01:15"
        );

        ds.set_object_value_for_table_column(
            "Intro",
            VLC_BOOKMARKS_TABLE_VIEW_NAME_TABLE_COLUMN_IDENTIFIER,
            0,
        )
        .expect("rename bookmark");
        ds.set_object_value_for_table_column(
            "02:05",
            VLC_BOOKMARKS_TABLE_VIEW_TIME_TABLE_COLUMN_IDENTIFIER,
            0,
        )
        .expect("retime bookmark");

        let updated = ds.bookmark_for_row(0).expect("updated bookmark exists");
        assert_eq!(updated.bookmark_name, "Intro");
        assert_eq!(updated.bookmark_time, 125_000);
        assert_eq!(updated.time_tick(), vlc_tick_from_ms(125_000));

        ds.remove_bookmark_with_time(125_000)
            .expect("remove bookmark by time");
        assert_eq!(ds.number_of_rows(), 0);

        ds.set_current_player_time(vlc_tick_from_sec(10));
        ds.add_bookmark().expect("add second bookmark");
        assert_eq!(ds.number_of_rows(), 1);
        ds.clear_bookmarks().expect("clear bookmarks");
        assert_eq!(ds.number_of_rows(), 0);
        assert!(ds
            .table_view()
            .posted_notifications
            .contains(&VLC_BOOKMARKS_DID_CHANGE_NOTIFICATION));
    }

    #[test]
    fn bookmark_time_formatting_and_parsing_edge_cases() {
        let bm = VlcBookmark::from_tick(1, vlc_tick_from_sec(3_661), "Hour", "Over one hour");
        assert_eq!(bm.bookmark_time, 3_661_000);
        assert_eq!(bm.formatted_time(), "01:01:01");

        assert_eq!(VlcBookmark::parse_time_ms("45"), Ok(45_000));
        assert_eq!(VlcBookmark::parse_time_ms("01:30"), Ok(90_000));
        assert_eq!(VlcBookmark::parse_time_ms("01:01:01"), Ok(3_661_000));
        assert!(VlcBookmark::parse_time_ms("").is_err());
        assert!(VlcBookmark::parse_time_ms("01:99").is_err());
        assert!(VlcBookmark::parse_time_ms("-5").is_err());
    }
}
