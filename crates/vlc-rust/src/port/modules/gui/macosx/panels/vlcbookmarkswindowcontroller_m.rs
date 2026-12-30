//! Pure-Rust port of `modules/gui/macosx/panels/VLCBookmarksWindowController.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2005-2015 VLC authors and VideoLAN
//! Original author: Felix Paul Kühne <fkuehne at videolan dot org>
//!
//! Upstream provenance: GPL-2.0-or-later (compatible with MediaStrike's
//! LGPL-2.1-or-later / GPL-2.0-or-later VLC port).
//!
//! Models the macOS Bookmarks window controller state machine, table data-source
//! bindings, window level synchronization, bookmark navigation (`VLC_TICK_FROM_MS`),
//! pasteboard copy formatting, and user-interface action validation.

use std::collections::BTreeSet;
use std::fmt;

use crate::prelude::*;

/// Nib name passed to `[super initWithWindowNibName:@"Bookmarks"]`.
pub const BOOKMARKS_WINDOW_NIB_NAME: &str = "Bookmarks";

/// Localized window title set in `windowDidLoad`.
pub const BOOKMARKS_WINDOW_TITLE: &str = "Bookmarks";

/// Tooltip and accessibility label for the Add Bookmark button.
pub const ADD_BOOKMARK_TOOLTIP: &str = "Add Bookmark";

/// Tooltip and accessibility label for the Remove Bookmark button.
pub const REMOVE_BOOKMARK_TOOLTIP: &str = "Remove Bookmark";

/// Tooltip and accessibility label for the Clear All Bookmarks button.
pub const CLEAR_BOOKMARKS_TOOLTIP: &str = "Clear All Bookmarks";

/// Table column identifier for bookmark name (`VLCBookmarksTableViewNameTableColumnIdentifier`).
pub const BOOKMARKS_COLUMN_NAME_ID: &str = "name";

/// Table column identifier for bookmark description (`VLCBookmarksTableViewDescriptionTableColumnIdentifier`).
pub const BOOKMARKS_COLUMN_DESCRIPTION_ID: &str = "description";

/// Table column identifier for bookmark time (`VLCBookmarksTableViewTimeTableColumnIdentifier`).
pub const BOOKMARKS_COLUMN_TIME_ID: &str = "time_offset";

/// Column header title for the Name column.
pub const BOOKMARKS_COLUMN_NAME_HEADER: &str = "Name";

/// Column header title for the Description column.
pub const BOOKMARKS_COLUMN_DESCRIPTION_HEADER: &str = "Description";

/// Column header title for the Time column.
pub const BOOKMARKS_COLUMN_TIME_HEADER: &str = "Time";

/// Cocoa notification name observed for window level updates (`VLCWindowShouldUpdateLevel`).
pub const NOTIFICATION_WINDOW_SHOULD_UPDATE_LEVEL: &str = "VLCWindowShouldUpdateLevel";

/// Notification `userInfo` key carrying the target window level (`VLCWindowLevelKey`).
pub const USER_INFO_WINDOW_LEVEL_KEY: &str = "VLCWindowLevelKey";

/// Cocoa KVC binding path for `clearButton` enabled state (`bookmarks.@count`).
pub const CLEAR_BUTTON_COUNT_BINDING_KEY_PATH: &str = "bookmarks.@count";

/// `NSWindowCollectionBehaviorFullScreenAuxiliary` bitflag (`1 << 8`).
pub const NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_AUXILIARY: u32 = 1 << 8;

/// Default name assigned to newly created bookmarks.
pub const DEFAULT_NEW_BOOKMARK_NAME: &str = "New bookmark";

/// Default description assigned to newly created bookmarks.
pub const DEFAULT_NEW_BOOKMARK_DESCRIPTION: &str = "Description of new bookmark.";

/// Representation of a single media bookmark (`VLCBookmark`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct BookmarkEntry {
    pub media_library_item_id: i64,
    /// Bookmark timestamp in milliseconds (`bookmarkTime`).
    pub bookmark_time_ms: i64,
    pub bookmark_name: String,
    pub bookmark_description: String,
}

impl BookmarkEntry {
    /// Creates a new bookmark entry.
    pub fn new(
        media_library_item_id: i64,
        bookmark_time_ms: i64,
        bookmark_name: impl Into<String>,
        bookmark_description: impl Into<String>,
    ) -> Self {
        Self {
            media_library_item_id,
            bookmark_time_ms,
            bookmark_name: bookmark_name.into(),
            bookmark_description: bookmark_description.into(),
        }
    }

    /// Converts `bookmark_time_ms` to `VlcTick` via `vlc_tick_from_ms`.
    pub const fn to_vlc_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.bookmark_time_ms)
    }

    /// Formats the bookmark's timestamp in seconds using `[NSString stringWithTime:]` rules.
    pub fn formatted_time(&self) -> String {
        format_time_seconds(self.bookmark_time_ms / 1000)
    }

    /// Formats the pasteboard entry `"<name> - <time>"` produced by `copy:`.
    pub fn format_for_pasteboard(&self) -> String {
        format!("{} - {}", self.bookmark_name, self.formatted_time())
    }
}

/// Formats an integer second count identically to `[NSString stringWithTime:]`
/// in `NSString+Helpers.m`.
///
/// - `time > 0 && time >= 3600` -> `"H:MM:SS"`
/// - `0 < time < 3600` -> `"MM:SS"`
/// - `time <= 0` -> `"--:--"`
pub fn format_time_seconds(time_sec: i64) -> String {
    if time_sec > 0 {
        if time_sec >= 3600 {
            format!(
                "{}:{:02}:{:02}",
                time_sec / 3600,
                (time_sec / 60) % 60,
                time_sec % 60
            )
        } else {
            format!("{:02}:{:02}", (time_sec / 60) % 60, time_sec % 60)
        }
    } else {
        "--:--".to_string()
    }
}

/// Self-contained model of `VLCBookmarksTableViewDataSource` used by
/// `VLCBookmarksWindowController`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct BookmarksDataSource {
    pub library_item_id: i64,
    pub bookmarks: Vec<BookmarkEntry>,
    pub table_bound: bool,
    pub reload_requests: usize,
}

impl BookmarksDataSource {
    /// Creates an empty bookmarks data source.
    pub fn new(library_item_id: i64) -> Self {
        Self {
            library_item_id,
            bookmarks: Vec::new(),
            table_bound: false,
            reload_requests: 0,
        }
    }

    /// Returns the bookmark at `row`, or `None` if `row < 0` or out of bounds.
    pub fn bookmark_for_row(&self, row: isize) -> Option<&BookmarkEntry> {
        if row < 0 {
            return None;
        }
        self.bookmarks.get(row as usize)
    }

    /// Adds a bookmark at `player_time` (`VlcTick`) if `player_time >= 0`.
    pub fn add_bookmark_at_tick(&mut self, player_time: VlcTick) -> VlcResult<&BookmarkEntry> {
        if self.library_item_id <= 0 {
            return Err(VlcError::NoObj);
        }
        if player_time < 0 {
            return Err(VlcError::InvalidArg(
                "cannot add bookmark at negative player time".to_string(),
            ));
        }

        let time_ms = ms_from_vlc_tick(player_time);
        self.bookmarks.push(BookmarkEntry::new(
            self.library_item_id,
            time_ms,
            DEFAULT_NEW_BOOKMARK_NAME,
            DEFAULT_NEW_BOOKMARK_DESCRIPTION,
        ));
        self.reload_requests += 1;
        Ok(self.bookmarks.last().expect("bookmark just pushed"))
    }

    /// Adds an already-constructed bookmark entry.
    pub fn add_entry(&mut self, entry: BookmarkEntry) {
        self.bookmarks.push(entry);
        self.reload_requests += 1;
    }

    /// Removes the first bookmark matching `bookmark` (`bookmark_time_ms` and `bookmark_name`).
    pub fn remove_bookmark(&mut self, bookmark: &BookmarkEntry) -> bool {
        if let Some(pos) = self.bookmarks.iter().position(|b| {
            b.bookmark_time_ms == bookmark.bookmark_time_ms
                && b.bookmark_name == bookmark.bookmark_name
        }) {
            self.bookmarks.remove(pos);
            self.reload_requests += 1;
            true
        } else {
            false
        }
    }

    /// Removes the bookmark at `row`, returning it if valid.
    pub fn remove_bookmark_at_row(&mut self, row: isize) -> Option<BookmarkEntry> {
        if row < 0 {
            return None;
        }
        let idx = row as usize;
        if idx >= self.bookmarks.len() {
            return None;
        }
        let removed = self.bookmarks.remove(idx);
        self.reload_requests += 1;
        Some(removed)
    }

    /// Clears all bookmarks from the data source.
    pub fn clear_bookmarks(&mut self) {
        self.bookmarks.clear();
        self.reload_requests += 1;
    }

    /// Returns whether any bookmarks exist.
    pub fn is_empty(&self) -> bool {
        self.bookmarks.is_empty()
    }

    /// Returns the number of bookmarks.
    pub fn len(&self) -> usize {
        self.bookmarks.len()
    }
}

/// UI button state mirroring `NSButton` outlets (`addButton`, `clearButton`, `editButton`, `removeButton`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct BookmarkButtonState {
    pub tool_tip: String,
    pub accessibility_label: String,
    pub enabled: bool,
    pub enabled_binding_key_path: Option<String>,
}

/// Table column descriptor mirroring `NSTableColumn` header setup.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BookmarkTableColumn {
    pub identifier: String,
    pub header_title: String,
}

impl BookmarkTableColumn {
    /// Creates a table column with identifier and empty header title.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            header_title: String::new(),
        }
    }
}

/// Actions validated or dispatched by `VLCBookmarksWindowController`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum BookmarkUiAction {
    ToggleWindow,
    Add,
    Clear,
    Remove,
    GoToBookmark,
    Copy,
    Other(String),
}

impl fmt::Display for BookmarkUiAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ToggleWindow => f.write_str("toggleWindow:"),
            Self::Add => f.write_str("add:"),
            Self::Clear => f.write_str("clear:"),
            Self::Remove => f.write_str("remove:"),
            Self::GoToBookmark => f.write_str("goToBookmark:"),
            Self::Copy => f.write_str("copy:"),
            Self::Other(name) => f.write_str(name),
        }
    }
}

/// State of the `NSTableView` outlet (`_dataTable`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BookmarksTableViewState {
    /// Selected row index (`-1` when no row is selected).
    pub selected_row: isize,
    /// Multi-selection index set (`selectedRowIndexes`).
    pub selected_row_indexes: BTreeSet<usize>,
    /// Columns configured on the table view.
    pub columns: Vec<BookmarkTableColumn>,
    /// Number of `reloadData` calls observed.
    pub reload_count: usize,
    /// Target double-click/row action configured in `windowDidLoad`.
    pub action: Option<BookmarkUiAction>,
    /// Whether `dataSource` is attached.
    pub has_data_source: bool,
    /// Whether `delegate` is attached.
    pub has_delegate: bool,
}

impl Default for BookmarksTableViewState {
    fn default() -> Self {
        Self {
            selected_row: -1,
            selected_row_indexes: BTreeSet::new(),
            columns: vec![
                BookmarkTableColumn::new(BOOKMARKS_COLUMN_NAME_ID),
                BookmarkTableColumn::new(BOOKMARKS_COLUMN_DESCRIPTION_ID),
                BookmarkTableColumn::new(BOOKMARKS_COLUMN_TIME_ID),
            ],
            reload_count: 0,
            action: None,
            has_data_source: false,
            has_delegate: false,
        }
    }
}

impl BookmarksTableViewState {
    /// Sets a single row selection (updates both `selected_row` and `selected_row_indexes`).
    pub fn select_row(&mut self, row: isize) {
        self.selected_row = row;
        self.selected_row_indexes.clear();
        if row >= 0 {
            self.selected_row_indexes.insert(row as usize);
        }
    }

    /// Sets multiple selected rows (used by `copy:` and `validateUserInterfaceItem:`).
    pub fn select_rows(&mut self, rows: impl IntoIterator<Item = usize>) {
        self.selected_row_indexes = rows.into_iter().collect();
        self.selected_row = self
            .selected_row_indexes
            .iter()
            .next()
            .map(|&idx| idx as isize)
            .unwrap_or(-1);
    }

    /// Clears all row selections.
    pub fn clear_selection(&mut self) {
        self.selected_row = -1;
        self.selected_row_indexes.clear();
    }

    /// Triggers `reloadData`.
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    /// Updates a column header title matching `identifier`, returning `true` if found.
    pub fn set_column_header_title(&mut self, identifier: &str, title: impl Into<String>) -> bool {
        if let Some(col) = self.columns.iter_mut().find(|c| c.identifier == identifier) {
            col.header_title = title.into();
            true
        } else {
            false
        }
    }
}

/// Window metadata mirroring `NSWindow` properties controlled by `VLCBookmarksWindowController`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct BookmarksWindowState {
    pub title: String,
    pub level: i64,
    pub visible: bool,
    pub key_and_front: bool,
    pub collection_behavior: u32,
}

/// Pure-Rust port of `VLCBookmarksWindowController`.
#[derive(Debug, Clone)]
pub struct VlcBookmarksWindowController {
    pub nib_name: String,
    pub window_loaded: bool,
    pub observing_window_level: bool,
    pub window: BookmarksWindowState,
    pub add_button: BookmarkButtonState,
    pub clear_button: BookmarkButtonState,
    pub edit_button: BookmarkButtonState,
    pub remove_button: BookmarkButtonState,
    pub data_table: BookmarksTableViewState,
    data_source: Option<BookmarksDataSource>,
    pub has_table_view_delegate: bool,
    /// Ordered history of seek ticks sent to `[playerController setTimeFast:]`.
    pub seek_history: Vec<VlcTick>,
    /// Objects written to `[NSPasteboard generalPasteboard]` by `copy:`.
    pub pasteboard_objects: Vec<String>,
}

impl Default for VlcBookmarksWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcBookmarksWindowController {
    /// Mirrors `-[VLCBookmarksWindowController init]`.
    pub fn new() -> Self {
        Self {
            nib_name: BOOKMARKS_WINDOW_NIB_NAME.to_string(),
            window_loaded: false,
            observing_window_level: true,
            window: BookmarksWindowState::default(),
            add_button: BookmarkButtonState::default(),
            clear_button: BookmarkButtonState::default(),
            edit_button: BookmarkButtonState::default(),
            remove_button: BookmarkButtonState::default(),
            data_table: BookmarksTableViewState::default(),
            data_source: None,
            has_table_view_delegate: false,
            seek_history: Vec::new(),
            pasteboard_objects: Vec::new(),
        }
    }

    /// Mirrors `-[VLCBookmarksWindowController dealloc]`.
    pub fn dealloc_cleanup(&mut self) {
        self.observing_window_level = false;
    }

    /// Lazy accessor mirroring `-[VLCBookmarksWindowController bookmarksDataSource]`.
    pub fn bookmarks_data_source(&mut self) -> &mut BookmarksDataSource {
        self.data_source
            .get_or_insert_with(|| BookmarksDataSource::new(1))
    }

    /// Immutable inspection of the data source if already initialized.
    pub fn data_source_ref(&self) -> Option<&BookmarksDataSource> {
        self.data_source.as_ref()
    }

    /// Synchronizes `clearButton` enabled state bound via `bookmarks.@count`.
    fn sync_clear_button_binding(&mut self) {
        let count = self
            .data_source
            .as_ref()
            .map(|ds| ds.bookmarks.len())
            .unwrap_or(0);
        self.clear_button.enabled = count > 0;
    }

    /// Mirrors `-[VLCBookmarksWindowController windowDidLoad]`.
    pub fn window_did_load(&mut self) {
        self.window_loaded = true;
        self.window.collection_behavior = NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_AUXILIARY;

        let _ = self.bookmarks_data_source();
        if let Some(ds) = self.data_source.as_mut() {
            ds.table_bound = true;
        }
        self.has_table_view_delegate = true;

        self.data_table.has_data_source = true;
        self.data_table.has_delegate = true;
        self.data_table.action = Some(BookmarkUiAction::GoToBookmark);

        self.window.title = BOOKMARKS_WINDOW_TITLE.to_string();

        self.add_button.tool_tip = ADD_BOOKMARK_TOOLTIP.to_string();
        self.add_button.accessibility_label = ADD_BOOKMARK_TOOLTIP.to_string();

        self.remove_button.tool_tip = REMOVE_BOOKMARK_TOOLTIP.to_string();
        self.remove_button.accessibility_label = REMOVE_BOOKMARK_TOOLTIP.to_string();

        self.clear_button.tool_tip = CLEAR_BOOKMARKS_TOOLTIP.to_string();
        self.clear_button.accessibility_label = CLEAR_BOOKMARKS_TOOLTIP.to_string();
        self.clear_button.enabled_binding_key_path =
            Some(CLEAR_BUTTON_COUNT_BINDING_KEY_PATH.to_string());
        self.sync_clear_button_binding();

        self.data_table
            .set_column_header_title(BOOKMARKS_COLUMN_NAME_ID, BOOKMARKS_COLUMN_NAME_HEADER);
        self.data_table.set_column_header_title(
            BOOKMARKS_COLUMN_DESCRIPTION_ID,
            BOOKMARKS_COLUMN_DESCRIPTION_HEADER,
        );
        self.data_table
            .set_column_header_title(BOOKMARKS_COLUMN_TIME_ID, BOOKMARKS_COLUMN_TIME_HEADER);
    }

    /// Mirrors `-[VLCBookmarksWindowController updateCocoaWindowLevel:]`.
    ///
    /// Returns `true` if the window level was updated.
    pub fn update_cocoa_window_level(&mut self, level: i64) -> bool {
        if self.window_loaded && self.window.visible && self.window.level != level {
            self.window.level = level;
            true
        } else {
            false
        }
    }

    /// Mirrors `-[VLCBookmarksWindowController toggleWindow:]`.
    pub fn toggle_window(&mut self, current_status_window_level: i64) {
        if self.window.visible {
            self.order_out();
        } else {
            self.show_window(current_status_window_level);
        }
    }

    /// Mirrors `-[VLCBookmarksWindowController showWindow:]`.
    pub fn show_window(&mut self, current_status_window_level: i64) {
        if !self.window_loaded {
            self.window_did_load();
        }
        self.window.level = current_status_window_level;
        self.window.visible = true;
        self.window.key_and_front = true;
    }

    /// Mirrors `[self.window orderOut:sender]`.
    pub fn order_out(&mut self) {
        self.window.visible = false;
        self.window.key_and_front = false;
    }

    /// Mirrors `-[VLCBookmarksWindowController inputChangedEvent:]`.
    pub fn input_changed_event(&mut self) {
        self.data_table.reload_data();
    }

    /// Mirrors `-[VLCBookmarksWindowController add:]`.
    pub fn add(&mut self, current_player_time: VlcTick) -> VlcResult<&BookmarkEntry> {
        let Some(ds) = self.data_source.as_mut() else {
            return Err(VlcError::NoObj);
        };
        let _ = ds.add_bookmark_at_tick(current_player_time)?;
        self.data_table.reload_data();
        self.sync_clear_button_binding();
        Ok(self
            .data_source
            .as_ref()
            .expect("checked above")
            .bookmarks
            .last()
            .expect("bookmark just added"))
    }

    /// Mirrors `-[VLCBookmarksWindowController clear:]`.
    pub fn clear(&mut self) {
        if let Some(ds) = self.data_source.as_mut() {
            ds.clear_bookmarks();
            self.data_table.reload_data();
        }
        self.sync_clear_button_binding();
    }

    /// Mirrors `-[VLCBookmarksWindowController goToBookmark:]`.
    ///
    /// Returns the `VlcTick` passed to `[playerController setTimeFast:]` when a valid
    /// bookmark row is selected, or `None` if no row / invalid row is selected.
    pub fn go_to_bookmark(&mut self) -> Option<VlcTick> {
        let selected_row = self.data_table.selected_row;
        if selected_row < 0 {
            return None;
        }

        let bookmark_tick = self
            .data_source
            .as_ref()
            .and_then(|ds| ds.bookmark_for_row(selected_row))
            .map(BookmarkEntry::to_vlc_tick)?;

        self.seek_history.push(bookmark_tick);
        Some(bookmark_tick)
    }

    /// Mirrors `-[VLCBookmarksWindowController remove:]`.
    ///
    /// Returns the removed bookmark if a valid row was selected.
    pub fn remove(&mut self) -> Option<BookmarkEntry> {
        let selected_row = self.data_table.selected_row;
        if selected_row < 0 {
            return None;
        }

        let removed = self
            .data_source
            .as_mut()
            .and_then(|ds| ds.remove_bookmark_at_row(selected_row));

        if removed.is_some() {
            self.data_table.reload_data();
            self.sync_clear_button_binding();
        }
        removed
    }

    /// Mirrors `-[VLCBookmarksWindowController copy:]`.
    ///
    /// Formats each selected bookmark as `"%@ - %@"` using `[NSString stringWithTime:bookmarkTime / 1000]`
    /// and writes each entry to `pasteboard_objects`. Returns the newly copied entries.
    pub fn copy_selected(&mut self) -> Vec<String> {
        let Some(ds) = self.data_source.as_ref() else {
            return Vec::new();
        };
        if ds.bookmarks.is_empty() {
            return Vec::new();
        }

        let mut copied = Vec::new();
        for &index in &self.data_table.selected_row_indexes {
            if index >= ds.bookmarks.len() {
                break;
            }
            let message = ds.bookmarks[index].format_for_pasteboard();
            self.pasteboard_objects.push(message.clone());
            copied.push(message);
        }
        copied
    }

    /// Mirrors `-[VLCBookmarksWindowController validateUserInterfaceItem:]`.
    pub fn validate_user_interface_item(&self, action: &BookmarkUiAction) -> bool {
        match action {
            BookmarkUiAction::Copy => !self.data_table.selected_row_indexes.is_empty(),
            _ => true,
        }
    }

    /// Mirrors `-[VLCBookmarksWindowController toggleRowDependentButtonsEnabled:]`.
    pub fn toggle_row_dependent_buttons_enabled(&mut self, enabled: bool) {
        self.remove_button.enabled = enabled;
    }
}

impl Drop for VlcBookmarksWindowController {
    fn drop(&mut self) {
        self.dealloc_cleanup();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_load_and_toggle_level_lifecycle() {
        let mut ctrl = VlcBookmarksWindowController::new();
        assert_eq!(ctrl.nib_name, "Bookmarks");
        assert!(ctrl.observing_window_level);
        assert!(!ctrl.window_loaded);

        // Level updates are ignored until loaded and visible.
        assert!(!ctrl.update_cocoa_window_level(10));

        ctrl.window_did_load();
        assert!(ctrl.window_loaded);
        assert_eq!(ctrl.window.title, "Bookmarks");
        assert_eq!(
            ctrl.window.collection_behavior,
            NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_AUXILIARY
        );
        assert_eq!(ctrl.add_button.tool_tip, "Add Bookmark");
        assert_eq!(ctrl.remove_button.accessibility_label, "Remove Bookmark");
        assert!(!ctrl.clear_button.enabled);
        assert_eq!(ctrl.data_table.columns[0].header_title, "Name");
        assert_eq!(ctrl.data_table.columns[1].header_title, "Description");
        assert_eq!(ctrl.data_table.columns[2].header_title, "Time");
        assert_eq!(ctrl.data_table.action, Some(BookmarkUiAction::GoToBookmark));

        ctrl.toggle_window(3);
        assert!(ctrl.window.visible);
        assert!(ctrl.window.key_and_front);
        assert_eq!(ctrl.window.level, 3);

        assert!(ctrl.update_cocoa_window_level(8));
        assert_eq!(ctrl.window.level, 8);
        assert!(!ctrl.update_cocoa_window_level(8));

        ctrl.toggle_window(3);
        assert!(!ctrl.window.visible);
        assert!(!ctrl.window.key_and_front);
    }

    #[test]
    fn add_go_to_remove_and_clear_bookmarks() {
        let mut ctrl = VlcBookmarksWindowController::new();
        ctrl.window_did_load();

        // Reject negative player time.
        assert!(ctrl.add(-1).is_err());

        // Add at 65_500 ms (65_500_000 ticks).
        let tick = vlc_tick_from_ms(65_500);
        ctrl.add(tick).expect("valid bookmark time");
        assert!(ctrl.clear_button.enabled);

        // No selection -> goToBookmark & remove are no-ops.
        assert_eq!(ctrl.go_to_bookmark(), None);
        assert_eq!(ctrl.remove(), None);

        ctrl.data_table.select_row(0);
        assert_eq!(ctrl.go_to_bookmark(), Some(vlc_tick_from_ms(65_500)));
        assert_eq!(ctrl.seek_history, vec![vlc_tick_from_ms(65_500)]);

        let removed = ctrl.remove().expect("row 0 removed");
        assert_eq!(removed.bookmark_time_ms, 65_500);
        assert!(!ctrl.clear_button.enabled);

        ctrl.add(vlc_tick_from_sec(12)).expect("second bookmark");
        assert!(ctrl.clear_button.enabled);
        ctrl.clear();
        assert!(!ctrl.clear_button.enabled);
        assert!(ctrl.data_source_ref().unwrap().is_empty());
    }

    #[test]
    fn copy_formatting_and_ui_validation() {
        let mut ctrl = VlcBookmarksWindowController::new();
        ctrl.window_did_load();

        assert!(!ctrl.validate_user_interface_item(&BookmarkUiAction::Copy));
        assert!(ctrl.validate_user_interface_item(&BookmarkUiAction::Clear));

        ctrl.bookmarks_data_source()
            .add_entry(BookmarkEntry::new(1, 0, "Start", ""));
        ctrl.bookmarks_data_source()
            .add_entry(BookmarkEntry::new(1, 125_000, "Intro", ""));
        ctrl.bookmarks_data_source()
            .add_entry(BookmarkEntry::new(1, 3_661_000, "Finale", ""));

        // Include an out-of-bounds index (99) to verify upstream break guard.
        ctrl.data_table.select_rows([0, 2, 99]);
        assert!(ctrl.validate_user_interface_item(&BookmarkUiAction::Copy));

        let copied = ctrl.copy_selected();
        assert_eq!(
            copied,
            vec![
                "Start - --:--".to_string(),
                "Finale - 1:01:01".to_string(),
            ]
        );
        assert_eq!(ctrl.pasteboard_objects, copied);

        ctrl.toggle_row_dependent_buttons_enabled(true);
        assert!(ctrl.remove_button.enabled);
        ctrl.toggle_row_dependent_buttons_enabled(false);
        assert!(!ctrl.remove_button.enabled);
    }

    #[test]
    fn input_changed_reloads_table_and_dealloc_clears_observer() {
        let mut ctrl = VlcBookmarksWindowController::new();
        ctrl.window_did_load();
        let before = ctrl.data_table.reload_count;
        ctrl.input_changed_event();
        assert_eq!(ctrl.data_table.reload_count, before + 1);

        ctrl.dealloc_cleanup();
        assert!(!ctrl.observing_window_level);
    }
}
