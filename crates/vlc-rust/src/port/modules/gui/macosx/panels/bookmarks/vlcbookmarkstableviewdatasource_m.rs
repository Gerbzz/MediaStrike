//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/panels/bookmarks/VLCBookmarksTableViewDataSource.m`.
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Upstream authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version (GPL-2.0-or-later / LGPL-2.1-or-later).

use std::collections::HashMap;

use crate::prelude::{VLC_TICK_INVALID, VlcError, VlcResult, VlcTick, ms_from_vlc_tick};

/// Notification posted whenever the bookmarks list is refreshed.
pub const VLC_BOOKMARKS_DID_CHANGE_NOTIFICATION: &str = "VLCBookmarksDidChangeNotification";

/// Cell identifier for bookmarks table view rows.
pub const VLC_BOOKMARKS_TABLE_VIEW_CELL_IDENTIFIER: &str = "VLCBookmarksTableViewCellIdentifier";

/// Column identifier for the bookmark name column.
pub const VLC_BOOKMARKS_TABLE_VIEW_NAME_TABLE_COLUMN_IDENTIFIER: &str = "name";

/// Column identifier for the bookmark description column.
pub const VLC_BOOKMARKS_TABLE_VIEW_DESCRIPTION_TABLE_COLUMN_IDENTIFIER: &str = "description";

/// Column identifier for the bookmark time offset column.
pub const VLC_BOOKMARKS_TABLE_VIEW_TIME_TABLE_COLUMN_IDENTIFIER: &str = "time_offset";

/// Default name assigned to newly created bookmarks.
pub const DEFAULT_NEW_BOOKMARK_NAME: &str = "New bookmark";

/// Default description assigned to newly created bookmarks.
pub const DEFAULT_NEW_BOOKMARK_DESCRIPTION: &str = "Description of new bookmark.";

/// Pure-Rust representation of `VLCBookmark` / `vlc_ml_bookmark_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcBookmark {
    pub media_library_item_id: i64,
    /// Bookmark offset in milliseconds (`MS_FROM_VLC_TICK`).
    pub bookmark_time: i64,
    pub bookmark_name: String,
    pub bookmark_description: String,
}

impl VlcBookmark {
    /// Creates a new bookmark record.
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
}

/// Media library event types handled by `bookmarksLibraryCallback`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum VlcMlEventType {
    BookmarksAdded,
    BookmarksDeleted,
    BookmarksUpdated,
    Other,
}

/// Event payload corresponding to `vlc_ml_event_t`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct VlcMlEvent {
    pub event_type: VlcMlEventType,
}

/// Typed representation of the bookmarks table view columns.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum BookmarkTableColumn {
    Name,
    Description,
    TimeOffset,
}

impl BookmarkTableColumn {
    /// Resolves a table column identifier string into a `BookmarkTableColumn`.
    pub fn from_identifier(identifier: &str) -> Option<Self> {
        match identifier {
            VLC_BOOKMARKS_TABLE_VIEW_NAME_TABLE_COLUMN_IDENTIFIER => Some(Self::Name),
            VLC_BOOKMARKS_TABLE_VIEW_DESCRIPTION_TABLE_COLUMN_IDENTIFIER => Some(Self::Description),
            VLC_BOOKMARKS_TABLE_VIEW_TIME_TABLE_COLUMN_IDENTIFIER => Some(Self::TimeOffset),
            _ => None,
        }
    }

    /// Returns the canonical column identifier string.
    pub const fn as_identifier(self) -> &'static str {
        match self {
            Self::Name => VLC_BOOKMARKS_TABLE_VIEW_NAME_TABLE_COLUMN_IDENTIFIER,
            Self::Description => VLC_BOOKMARKS_TABLE_VIEW_DESCRIPTION_TABLE_COLUMN_IDENTIFIER,
            Self::TimeOffset => VLC_BOOKMARKS_TABLE_VIEW_TIME_TABLE_COLUMN_IDENTIFIER,
        }
    }
}

/// Abstract media library bookmark storage backend mirroring `vlc_ml_*` C API calls.
pub trait MediaLibraryBookmarksBackend {
    fn media_item_id_for_url(&self, url: &str) -> Option<i64>;
    fn list_media_bookmarks(&self, media_id: i64) -> VlcResult<Vec<VlcBookmark>>;
    fn add_bookmark(&mut self, media_id: i64, time_ms: i64) -> VlcResult<()>;
    fn update_bookmark(
        &mut self,
        media_id: i64,
        time_ms: i64,
        name: &str,
        description: &str,
    ) -> VlcResult<()>;
    fn remove_bookmark(&mut self, media_id: i64, time_ms: i64) -> VlcResult<()>;
    fn remove_all_bookmarks(&mut self, media_id: i64) -> VlcResult<()>;
}

/// Self-contained in-memory media library backend for bookmarks.
#[derive(Debug, Default, Clone)]
pub struct InMemoryMediaLibraryBackend {
    url_to_id: HashMap<String, i64>,
    bookmarks_by_media: HashMap<i64, Vec<VlcBookmark>>,
}

impl InMemoryMediaLibraryBackend {
    /// Creates an empty in-memory media library backend.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a media item URL and its library ID.
    pub fn register_media_item(&mut self, url: impl Into<String>, media_id: i64) {
        self.url_to_id.insert(url.into(), media_id);
    }
}

impl MediaLibraryBookmarksBackend for InMemoryMediaLibraryBackend {
    fn media_item_id_for_url(&self, url: &str) -> Option<i64> {
        self.url_to_id.get(url).copied()
    }

    fn list_media_bookmarks(&self, media_id: i64) -> VlcResult<Vec<VlcBookmark>> {
        Ok(self
            .bookmarks_by_media
            .get(&media_id)
            .cloned()
            .unwrap_or_default())
    }

    fn add_bookmark(&mut self, media_id: i64, time_ms: i64) -> VlcResult<()> {
        if media_id <= 0 || time_ms < 0 {
            return Err(VlcError::InvalidArg(
                "media_id must be positive and time_ms must be non-negative".to_owned(),
            ));
        }

        let entries = self.bookmarks_by_media.entry(media_id).or_default();
        if entries.iter().any(|b| b.bookmark_time == time_ms) {
            return Err(VlcError::Generic(format!(
                "bookmark already exists at {time_ms} ms"
            )));
        }

        entries.push(VlcBookmark::new(media_id, time_ms, "", ""));
        entries.sort_by_key(|b| b.bookmark_time);
        Ok(())
    }

    fn update_bookmark(
        &mut self,
        media_id: i64,
        time_ms: i64,
        name: &str,
        description: &str,
    ) -> VlcResult<()> {
        let entries = self
            .bookmarks_by_media
            .get_mut(&media_id)
            .ok_or_else(|| VlcError::NotFound(format!("media item {media_id} not found")))?;

        let bookmark = entries
            .iter_mut()
            .find(|b| b.bookmark_time == time_ms)
            .ok_or_else(|| {
                VlcError::NotFound(format!(
                    "bookmark at {time_ms} ms not found for media {media_id}"
                ))
            })?;

        bookmark.bookmark_name = name.to_owned();
        bookmark.bookmark_description = description.to_owned();
        Ok(())
    }

    fn remove_bookmark(&mut self, media_id: i64, time_ms: i64) -> VlcResult<()> {
        if let Some(entries) = self.bookmarks_by_media.get_mut(&media_id) {
            entries.retain(|b| b.bookmark_time != time_ms);
        }
        Ok(())
    }

    fn remove_all_bookmarks(&mut self, media_id: i64) -> VlcResult<()> {
        if let Some(entries) = self.bookmarks_by_media.get_mut(&media_id) {
            entries.clear();
        }
        Ok(())
    }
}

/// Snapshot of the active player state used by `VLCBookmarksTableViewDataSource`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookmarkPlayerContext {
    pub current_media_url: Option<String>,
    pub time: VlcTick,
}

impl Default for BookmarkPlayerContext {
    fn default() -> Self {
        Self {
            current_media_url: None,
            time: VLC_TICK_INVALID,
        }
    }
}

/// Formats seconds into VLC macOS `stringWithTime:` style (`H:MM:SS`, `MM:SS`, or `--:--`).
pub fn format_bookmark_time_seconds(seconds: i64) -> String {
    if seconds > 0 {
        if seconds >= 3600 {
            format!(
                "{}:{:02}:{:02}",
                seconds / 3600,
                (seconds / 60) % 60,
                seconds % 60
            )
        } else {
            format!("{:02}:{:02}", (seconds / 60) % 60, seconds % 60)
        }
    } else {
        "--:--".to_owned()
    }
}

/// Formats a bookmark timestamp in milliseconds into a display string (`bookmarkTime / 1000`).
pub fn format_bookmark_time_ms(time_ms: i64) -> String {
    format_bookmark_time_seconds(time_ms / 1000)
}

/// Parses a colon-separated time string (`SS`, `MM:SS`, or `H:MM:SS`) into milliseconds,
/// matching `VLCTimeFormatter::getObjectValue:forString:errorDescription:`.
pub fn parse_bookmark_time_ms(input: &str) -> VlcResult<i64> {
    if input.is_empty() {
        return Err(VlcError::InvalidArg(
            "Cannot get bookmark time as invalid string format for time was received".to_owned(),
        ));
    }

    let components: Vec<&str> = input.split(':').collect();
    if components.len() > 3 {
        return Err(VlcError::InvalidArg(
            "Cannot get bookmark time as invalid string format for time was received".to_owned(),
        ));
    }

    let mut values = [0i64; 3];
    for (idx, part) in components.iter().enumerate() {
        let parsed = part.trim().parse::<i64>().map_err(|_| {
            VlcError::InvalidArg(
                "Cannot set bookmark time as invalid string format for time was received"
                    .to_owned(),
            )
        })?;
        if parsed < 0 {
            return Err(VlcError::InvalidArg(
                "Cannot set bookmark time as invalid string format for time was received"
                    .to_owned(),
            ));
        }
        values[idx] = parsed;
    }

    let total_seconds = match components.len() {
        1 => values[0],
        2 => values[0]
            .saturating_mul(60)
            .saturating_add(values[1]),
        3 => values[0]
            .saturating_mul(3600)
            .saturating_add(values[1].saturating_mul(60))
            .saturating_add(values[2]),
        _ => unreachable!("component length checked above"),
    };

    Ok(total_seconds.saturating_mul(1000))
}

/// Pure-Rust port of `VLCBookmarksTableViewDataSource`.
#[derive(Debug)]
pub struct VlcBookmarksTableViewDataSource<B: MediaLibraryBookmarksBackend = InMemoryMediaLibraryBackend>
{
    media_library: Option<B>,
    library_item_id: i64,
    bookmarks: Vec<VlcBookmark>,
    player: BookmarkPlayerContext,
    event_callback_registered: bool,
    pending_main_queue_updates: usize,
    reload_count: usize,
    notifications: Vec<&'static str>,
    last_error: Option<String>,
}

impl<B: MediaLibraryBookmarksBackend> VlcBookmarksTableViewDataSource<B> {
    /// Initializes the data source and runs `setup`.
    pub fn new(media_library: Option<B>, player: BookmarkPlayerContext) -> Self {
        let mut ds = Self {
            media_library,
            library_item_id: -1,
            bookmarks: Vec::new(),
            player,
            event_callback_registered: false,
            pending_main_queue_updates: 0,
            reload_count: 0,
            notifications: Vec::new(),
            last_error: None,
        };
        ds.setup();
        ds
    }

    /// Mirrors `-[VLCBookmarksTableViewDataSource setup]`.
    pub fn setup(&mut self) {
        self.update_library_item_id();
        if self.media_library.is_some() {
            self.event_callback_registered = true;
        }
    }

    /// Mirrors `-[VLCBookmarksTableViewDataSource applicationWillTerminate:]`.
    pub fn application_will_terminate(&mut self) {
        if self.event_callback_registered {
            self.event_callback_registered = false;
        }
        self.media_library = None;
    }

    /// Returns the currently resolved media library item ID (`-1` when unavailable).
    pub fn library_item_id(&self) -> i64 {
        self.library_item_id
    }

    /// Returns the cached bookmarks for the current media item.
    pub fn bookmarks(&self) -> &[VlcBookmark] {
        &self.bookmarks
    }

    /// Returns whether a media library event callback is currently registered.
    pub fn is_event_callback_registered(&self) -> bool {
        self.event_callback_registered
    }

    /// Returns the number of table view reload requests triggered.
    pub fn reload_count(&self) -> usize {
        self.reload_count
    }

    /// Returns the notifications posted by this data source.
    pub fn notifications(&self) -> &[&'static str] {
        &self.notifications
    }

    /// Returns the number of queued main-thread bookmark updates pending execution.
    pub fn pending_main_queue_updates(&self) -> usize {
        self.pending_main_queue_updates
    }

    /// Returns the most recent error message logged by the data source, if any.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Updates the cached player time.
    pub fn set_player_time(&mut self, time: VlcTick) {
        self.player.time = time;
    }

    /// Provides mutable access to the underlying media library backend, if attached.
    pub fn media_library_mut(&mut self) -> Option<&mut B> {
        self.media_library.as_mut()
    }

    /// Mirrors `bookmarksLibraryCallback`.
    pub fn handle_media_library_event(&mut self, event: VlcMlEvent) {
        if !self.event_callback_registered {
            return;
        }

        match event.event_type {
            VlcMlEventType::BookmarksAdded
            | VlcMlEventType::BookmarksDeleted
            | VlcMlEventType::BookmarksUpdated => {
                self.pending_main_queue_updates += 1;
            }
            VlcMlEventType::Other => {}
        }
    }

    /// Drains any main-queue bookmark refreshes queued by `handle_media_library_event`.
    pub fn flush_main_queue_updates(&mut self) {
        while self.pending_main_queue_updates > 0 {
            self.pending_main_queue_updates -= 1;
            self.update_bookmarks();
        }
    }

    /// Mirrors `-[VLCBookmarksTableViewDataSource updateLibraryItemId]`.
    pub fn update_library_item_id(&mut self) {
        self.library_item_id = match (&self.media_library, &self.player.current_media_url) {
            (Some(ml), Some(url)) => ml.media_item_id_for_url(url).unwrap_or(-1),
            _ => -1,
        };
        self.update_bookmarks();
    }

    /// Mirrors `-[VLCBookmarksTableViewDataSource updateBookmarks]`.
    pub fn update_bookmarks(&mut self) {
        self.bookmarks = match &self.media_library {
            Some(ml) if self.library_item_id > 0 => {
                ml.list_media_bookmarks(self.library_item_id)
                    .unwrap_or_default()
            }
            _ => Vec::new(),
        };

        self.reload_count += 1;
        self.notifications.push(VLC_BOOKMARKS_DID_CHANGE_NOTIFICATION);
    }

    /// Mirrors `-[VLCBookmarksTableViewDataSource currentMediaItemChanged:]`.
    pub fn current_media_item_changed(&mut self, url: Option<String>, time: VlcTick) {
        self.player.current_media_url = url;
        self.player.time = time;
        self.update_library_item_id();
    }

    /// Mirrors `-[VLCBookmarksTableViewDataSource numberOfRowsInTableView:]`.
    pub fn number_of_rows(&self) -> usize {
        self.bookmarks.len()
    }

    /// Mirrors `-[VLCBookmarksTableViewDataSource bookmarkForRow:]`.
    pub fn bookmark_for_row(&self, row: isize) -> Option<&VlcBookmark> {
        if row < 0 {
            return None;
        }
        self.bookmarks.get(row as usize)
    }

    /// Mirrors `-[VLCBookmarksTableViewDataSource tableView:objectValueForTableColumn:row:]`.
    pub fn object_value_for_column(&self, column_identifier: &str, row: isize) -> String {
        if self.bookmarks.is_empty() {
            return String::new();
        }

        let Some(bookmark) = self.bookmark_for_row(row) else {
            return String::new();
        };

        match BookmarkTableColumn::from_identifier(column_identifier) {
            Some(BookmarkTableColumn::Name) => bookmark.bookmark_name.clone(),
            Some(BookmarkTableColumn::Description) => bookmark.bookmark_description.clone(),
            Some(BookmarkTableColumn::TimeOffset) => format_bookmark_time_ms(bookmark.bookmark_time),
            None => String::new(),
        }
    }

    /// Mirrors `-[VLCBookmarksTableViewDataSource tableView:setObjectValue:forTableColumn:row:]`.
    pub fn set_object_value_for_column(
        &mut self,
        value: &str,
        column_identifier: &str,
        row: isize,
    ) {
        let Some(original_bookmark) = self.bookmark_for_row(row).cloned() else {
            return;
        };

        let mut edited_bookmark = original_bookmark.clone();
        match BookmarkTableColumn::from_identifier(column_identifier) {
            Some(BookmarkTableColumn::Name) => {
                edited_bookmark.bookmark_name = value.to_owned();
            }
            Some(BookmarkTableColumn::Description) => {
                edited_bookmark.bookmark_description = value.to_owned();
            }
            Some(BookmarkTableColumn::TimeOffset) => match parse_bookmark_time_ms(value) {
                Ok(parsed_ms) => {
                    edited_bookmark.bookmark_time = parsed_ms;
                    self.last_error = None;
                }
                Err(err) => {
                    self.last_error = Some(err.to_string());
                }
            },
            None => {}
        }

        self.edit_bookmark(&edited_bookmark, &original_bookmark);
        self.reload_count += 1;
    }

    /// Mirrors `-[VLCBookmarksTableViewDataSource canAddBookmark]`.
    pub fn can_add_bookmark(&self) -> bool {
        self.media_library.is_some() && self.library_item_id > 0 && self.player.time >= 0
    }

    /// Mirrors `-[VLCBookmarksTableViewDataSource addBookmark]`.
    pub fn add_bookmark(&mut self) {
        let time = self.player.time;
        if self.media_library.is_none() || self.library_item_id <= 0 || time < 0 {
            return;
        }

        let bookmark_time = ms_from_vlc_tick(time);
        let item_id = self.library_item_id;
        let Some(ml) = self.media_library.as_mut() else {
            return;
        };

        if ml.add_bookmark(item_id, bookmark_time).is_err() {
            return;
        }

        let _ = ml.update_bookmark(
            item_id,
            bookmark_time,
            DEFAULT_NEW_BOOKMARK_NAME,
            DEFAULT_NEW_BOOKMARK_DESCRIPTION,
        );

        self.update_bookmarks();
    }

    /// Mirrors `-[VLCBookmarksTableViewDataSource editBookmark:originalBookmark:]`.
    pub fn edit_bookmark(&mut self, bookmark: &VlcBookmark, original_bookmark: &VlcBookmark) {
        if self.media_library.is_none() || self.library_item_id <= 0 {
            return;
        }

        if original_bookmark.bookmark_time != bookmark.bookmark_time {
            self.remove_bookmark(original_bookmark);
            if let Some(ml) = self.media_library.as_mut() {
                let _ = ml.add_bookmark(self.library_item_id, bookmark.bookmark_time);
            }
        }

        if let Some(ml) = self.media_library.as_mut() {
            let _ = ml.update_bookmark(
                self.library_item_id,
                bookmark.bookmark_time,
                &bookmark.bookmark_name,
                &bookmark.bookmark_description,
            );
        }

        self.update_bookmarks();
    }

    /// Mirrors `-[VLCBookmarksTableViewDataSource removeBookmarkWithTime:]`.
    pub fn remove_bookmark_with_time(&mut self, bookmark_time: i64) {
        if self.media_library.is_none() || self.library_item_id <= 0 {
            return;
        }

        if let Some(ml) = self.media_library.as_mut() {
            let _ = ml.remove_bookmark(self.library_item_id, bookmark_time);
        }
        self.update_bookmarks();
    }

    /// Mirrors `-[VLCBookmarksTableViewDataSource removeBookmark:]`.
    pub fn remove_bookmark(&mut self, bookmark: &VlcBookmark) {
        self.remove_bookmark_with_time(bookmark.bookmark_time);
    }

    /// Mirrors `-[VLCBookmarksTableViewDataSource clearBookmarks]`.
    pub fn clear_bookmarks(&mut self) {
        if self.media_library.is_none() || self.library_item_id <= 0 {
            return;
        }

        if let Some(ml) = self.media_library.as_mut() {
            let _ = ml.remove_all_bookmarks(self.library_item_id);
        }
        self.update_bookmarks();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::vlc_tick_from_sec;

    #[test]
    fn time_formatting_and_parsing_match_vlc_formatter() {
        assert_eq!(format_bookmark_time_ms(0), "--:--");
        assert_eq!(format_bookmark_time_ms(65_000), "01:05");
        assert_eq!(format_bookmark_time_ms(3_661_000), "1:01:01");

        assert_eq!(parse_bookmark_time_ms("45").unwrap(), 45_000);
        assert_eq!(parse_bookmark_time_ms("02:15").unwrap(), 135_000);
        assert_eq!(parse_bookmark_time_ms("1:02:03").unwrap(), 3_723_000);
        assert!(parse_bookmark_time_ms("").is_err());
        assert!(parse_bookmark_time_ms("1:2:3:4").is_err());
        assert!(parse_bookmark_time_ms("invalid").is_err());
    }

    #[test]
    fn add_edit_remove_and_clear_bookmarks_lifecycle() {
        let mut backend = InMemoryMediaLibraryBackend::new();
        backend.register_media_item("file:///movie.mkv", 42);

        let player = BookmarkPlayerContext {
            current_media_url: Some("file:///movie.mkv".to_owned()),
            time: vlc_tick_from_sec(125),
        };
        let mut ds = VlcBookmarksTableViewDataSource::new(Some(backend), player);

        assert_eq!(ds.library_item_id(), 42);
        assert!(ds.can_add_bookmark());
        assert_eq!(ds.number_of_rows(), 0);

        ds.add_bookmark();
        assert_eq!(ds.number_of_rows(), 1);
        assert_eq!(
            ds.object_value_for_column(VLC_BOOKMARKS_TABLE_VIEW_NAME_TABLE_COLUMN_IDENTIFIER, 0),
            DEFAULT_NEW_BOOKMARK_NAME
        );
        assert_eq!(
            ds.object_value_for_column(
                VLC_BOOKMARKS_TABLE_VIEW_DESCRIPTION_TABLE_COLUMN_IDENTIFIER,
                0
            ),
            DEFAULT_NEW_BOOKMARK_DESCRIPTION
        );
        assert_eq!(
            ds.object_value_for_column(VLC_BOOKMARKS_TABLE_VIEW_TIME_TABLE_COLUMN_IDENTIFIER, 0),
            "02:05"
        );

        ds.set_object_value_for_column(
            "Intro End",
            VLC_BOOKMARKS_TABLE_VIEW_NAME_TABLE_COLUMN_IDENTIFIER,
            0,
        );
        ds.set_object_value_for_column(
            "03:10",
            VLC_BOOKMARKS_TABLE_VIEW_TIME_TABLE_COLUMN_IDENTIFIER,
            0,
        );
        assert_eq!(
            ds.object_value_for_column(VLC_BOOKMARKS_TABLE_VIEW_NAME_TABLE_COLUMN_IDENTIFIER, 0),
            "Intro End"
        );
        assert_eq!(
            ds.object_value_for_column(VLC_BOOKMARKS_TABLE_VIEW_TIME_TABLE_COLUMN_IDENTIFIER, 0),
            "03:10"
        );

        // Invalid time leaves existing time intact and records an error.
        ds.set_object_value_for_column(
            "not:a:valid:time",
            VLC_BOOKMARKS_TABLE_VIEW_TIME_TABLE_COLUMN_IDENTIFIER,
            0,
        );
        assert!(ds.last_error().is_some());
        assert_eq!(
            ds.object_value_for_column(VLC_BOOKMARKS_TABLE_VIEW_TIME_TABLE_COLUMN_IDENTIFIER, 0),
            "03:10"
        );

        ds.clear_bookmarks();
        assert_eq!(ds.number_of_rows(), 0);
    }

    #[test]
    fn media_library_events_and_termination_update_state() {
        let mut backend = InMemoryMediaLibraryBackend::new();
        backend.register_media_item("file:///clip.mp4", 7);

        let player = BookmarkPlayerContext {
            current_media_url: Some("file:///clip.mp4".to_owned()),
            time: -1,
        };
        let mut ds = VlcBookmarksTableViewDataSource::new(Some(backend), player);
        assert!(!ds.can_add_bookmark());
        assert!(ds.is_event_callback_registered());

        if let Some(ml) = ds.media_library_mut() {
            ml.add_bookmark(7, 10_000).unwrap();
            ml.update_bookmark(7, 10_000, "Chapter 1", "Opening").unwrap();
        }

        ds.handle_media_library_event(VlcMlEvent {
            event_type: VlcMlEventType::BookmarksAdded,
        });
        assert_eq!(ds.pending_main_queue_updates(), 1);

        ds.flush_main_queue_updates();
        assert_eq!(ds.pending_main_queue_updates(), 0);
        assert_eq!(ds.number_of_rows(), 1);
        assert_eq!(
            ds.notifications().last().copied(),
            Some(VLC_BOOKMARKS_DID_CHANGE_NOTIFICATION)
        );

        ds.current_media_item_changed(None, VLC_TICK_INVALID);
        assert_eq!(ds.library_item_id(), -1);
        assert_eq!(ds.number_of_rows(), 0);

        ds.application_will_terminate();
        assert!(!ds.is_event_callback_registered());
        assert!(!ds.can_add_bookmark());
    }
}
