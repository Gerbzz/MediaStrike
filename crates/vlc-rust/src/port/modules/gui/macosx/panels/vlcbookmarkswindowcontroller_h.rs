//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/panels/VLCBookmarksWindowController.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/panels/VLCBookmarksWindowController.h`
//! - Copyright (C) 2005, 2007, 2015 VLC authors and VideoLAN
//! - Authors: Felix Kühne <fkuehne at videolan dot org>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   (within the `videolan/vlc` repository alongside `LGPL-2.1-or-later` core headers).

use crate::prelude::*;

/// Upstream Objective-C class name declared in `VLCBookmarksWindowController.h`.
pub const OBJC_CLASS_NAME: &str = "VLCBookmarksWindowController";

/// Upstream forward-declared data source class name.
pub const OBJC_DATA_SOURCE_CLASS_NAME: &str = "VLCBookmarksTableViewDataSource";

/// Selector identifiers corresponding to the `IBAction` methods on `VLCBookmarksWindowController`.
pub const ACTION_TOGGLE_WINDOW: &str = "toggleWindow:";
pub const ACTION_ADD: &str = "add:";
pub const ACTION_CLEAR: &str = "clear:";
pub const ACTION_REMOVE: &str = "remove:";
pub const ACTION_GO_TO_BOOKMARK: &str = "goToBookmark:";

/// Pure-Rust representation of a media bookmark managed by the bookmarks panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcBookmark {
    pub name: String,
    pub time: VlcTick,
}

impl VlcBookmark {
    /// Creates a new bookmark with the given label and playback timestamp.
    pub fn new(name: impl Into<String>, time: VlcTick) -> Self {
        Self {
            name: name.into(),
            time,
        }
    }

    /// Formats the bookmark timestamp as `HH:MM:SS` when valid, or `--:--:--` if invalid.
    pub fn formatted_time(&self) -> String {
        if self.time <= VLC_TICK_INVALID {
            return "--:--:--".to_string();
        }
        let total_secs = sec_from_vlc_tick(self.time.max(0));
        let hours = total_secs / 3600;
        let minutes = (total_secs % 3600) / 60;
        let seconds = total_secs % 60;
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    }
}

/// Pure-Rust counterpart of forward-declared `VLCBookmarksTableViewDataSource`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcBookmarksTableViewDataSource {
    bookmarks: Vec<VlcBookmark>,
    selected_row: Option<usize>,
}

impl VlcBookmarksTableViewDataSource {
    /// Creates an empty bookmarks table data source.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all stored bookmarks in display order.
    pub fn bookmarks(&self) -> &[VlcBookmark] {
        &self.bookmarks
    }

    /// Returns the number of rows in the data source.
    pub fn row_count(&self) -> usize {
        self.bookmarks.len()
    }

    /// Returns `true` when no bookmarks are present.
    pub fn is_empty(&self) -> bool {
        self.bookmarks.is_empty()
    }

    /// Returns the currently selected table row index, if any.
    pub fn selected_row(&self) -> Option<usize> {
        self.selected_row
    }

    /// Returns the bookmark at the currently selected row, if valid.
    pub fn selected_bookmark(&self) -> Option<&VlcBookmark> {
        self.selected_row.and_then(|idx| self.bookmarks.get(idx))
    }

    /// Selects a table row by index, or clears the selection when `None`.
    pub fn set_selected_row(&mut self, row: Option<usize>) -> VlcResult<()> {
        match row {
            Some(idx) if idx >= self.bookmarks.len() => Err(VlcError::InvalidArg(format!(
                "bookmark row {idx} out of bounds (count = {})",
                self.bookmarks.len()
            ))),
            other => {
                self.selected_row = other;
                Ok(())
            }
        }
    }

    /// Appends a bookmark and returns its newly assigned row index.
    pub fn add_bookmark(&mut self, bookmark: VlcBookmark) -> VlcResult<usize> {
        if bookmark.time < VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg(
                "bookmark timestamp cannot be negative".to_string(),
            ));
        }
        let idx = self.bookmarks.len();
        self.bookmarks.push(bookmark);
        Ok(idx)
    }

    /// Updates the bookmark at `row`.
    pub fn update_bookmark(
        &mut self,
        row: usize,
        name: impl Into<String>,
        time: VlcTick,
    ) -> VlcResult<()> {
        if time < VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg(
                "bookmark timestamp cannot be negative".to_string(),
            ));
        }
        let entry = self
            .bookmarks
            .get_mut(row)
            .ok_or_else(|| VlcError::NotFound(format!("bookmark row {row}")))?;
        entry.name = name.into();
        entry.time = time;
        Ok(())
    }

    /// Removes the bookmark at `row` and adjusts the active selection.
    pub fn remove_bookmark(&mut self, row: usize) -> VlcResult<VlcBookmark> {
        if row >= self.bookmarks.len() {
            return Err(VlcError::NotFound(format!("bookmark row {row}")));
        }
        let removed = self.bookmarks.remove(row);
        self.selected_row = match self.selected_row {
            Some(_) if self.bookmarks.is_empty() => None,
            Some(sel) if sel == row => Some(row.min(self.bookmarks.len() - 1)),
            Some(sel) if sel > row => Some(sel - 1),
            other => other,
        };
        Ok(removed)
    }

    /// Removes all bookmarks and clears the row selection.
    pub fn clear(&mut self) {
        self.bookmarks.clear();
        self.selected_row = None;
    }
}

/// Pure-Rust state model for an `NSButton` outlet in `VLCBookmarksWindowController`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookmarkButtonOutlet {
    pub identifier: &'static str,
    pub enabled: bool,
}

impl BookmarkButtonOutlet {
    /// Creates a new button outlet model with an identifier and initial enabled flag.
    pub const fn new(identifier: &'static str, enabled: bool) -> Self {
        Self {
            identifier,
            enabled,
        }
    }
}

/// Pure-Rust state model for the `NSTableView *dataTable` outlet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BookmarksTableOutlet {
    pub row_count: usize,
    pub selected_row: Option<usize>,
}

/// Action dispatch enum corresponding to the `@interface VLCBookmarksWindowController` IBActions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookmarksWindowAction {
    ToggleWindow,
    Add { name: String, time: VlcTick },
    Clear,
    Remove,
    GoToBookmark,
}

/// Pure-Rust port of `@interface VLCBookmarksWindowController : NSWindowController`.
///
/// Manages the bookmarks table data source, window visibility, outlet states
/// (`addButton`, `clearButton`, `editButton`, `removeButton`, `dataTable`), and
/// bookmark lifecycle actions (`toggleWindow:`, `add:`, `clear:`, `remove:`,
/// `goToBookmark:`, `toggleRowDependentButtonsEnabled:`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcBookmarksWindowController {
    bookmarks_data_source: VlcBookmarksTableViewDataSource,
    /// `IBOutlet NSButton *addButton`
    pub add_button: BookmarkButtonOutlet,
    /// `IBOutlet NSButton *clearButton`
    pub clear_button: BookmarkButtonOutlet,
    /// `IBOutlet NSButton *editButton`
    pub edit_button: BookmarkButtonOutlet,
    /// `IBOutlet NSButton *removeButton`
    pub remove_button: BookmarkButtonOutlet,
    /// `IBOutlet NSTableView *dataTable`
    pub data_table: BookmarksTableOutlet,
    window_visible: bool,
    last_navigated_time: Option<VlcTick>,
}

impl Default for VlcBookmarksWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcBookmarksWindowController {
    /// Initializes a `VlcBookmarksWindowController` with default outlet states.
    pub fn new() -> Self {
        Self {
            bookmarks_data_source: VlcBookmarksTableViewDataSource::new(),
            add_button: BookmarkButtonOutlet::new("addButton", true),
            clear_button: BookmarkButtonOutlet::new("clearButton", false),
            edit_button: BookmarkButtonOutlet::new("editButton", false),
            remove_button: BookmarkButtonOutlet::new("removeButton", false),
            data_table: BookmarksTableOutlet::default(),
            window_visible: false,
            last_navigated_time: None,
        }
    }

    /// Readonly accessor matching `@property (nonatomic, readonly) VLCBookmarksTableViewDataSource *bookmarksDataSource`.
    pub fn bookmarks_data_source(&self) -> &VlcBookmarksTableViewDataSource {
        &self.bookmarks_data_source
    }

    /// Mutable accessor for synchronizing table data source updates with outlets.
    pub fn bookmarks_data_source_mut(&mut self) -> &mut VlcBookmarksTableViewDataSource {
        &mut self.bookmarks_data_source
    }

    /// Returns whether the bookmarks panel window is currently visible.
    pub fn is_window_visible(&self) -> bool {
        self.window_visible
    }

    /// Returns the timestamp targeted by the most recent `goToBookmark:` action, if any.
    pub fn last_navigated_time(&self) -> Option<VlcTick> {
        self.last_navigated_time
    }

    /// Mirrors `- (IBAction)toggleWindow:(id)sender;` by toggling panel visibility.
    pub fn toggle_window(&mut self) -> bool {
        self.window_visible = !self.window_visible;
        self.sync_outlets();
        self.window_visible
    }

    /// Mirrors `- (IBAction)add:(id)sender;` by appending a bookmark and selecting it.
    pub fn add(&mut self, name: impl Into<String>, time: VlcTick) -> VlcResult<usize> {
        if !self.add_button.enabled {
            return Err(VlcError::Unsupported(
                "addButton is disabled".to_string(),
            ));
        }
        let row = self
            .bookmarks_data_source
            .add_bookmark(VlcBookmark::new(name, time))?;
        self.bookmarks_data_source.set_selected_row(Some(row))?;
        self.sync_outlets();
        Ok(row)
    }

    /// Mirrors `- (IBAction)clear:(id)sender;` by clearing all bookmarks and resetting outlets.
    pub fn clear(&mut self) {
        self.bookmarks_data_source.clear();
        self.sync_outlets();
    }

    /// Mirrors `- (IBAction)remove:(id)sender;` by removing the currently selected bookmark.
    pub fn remove(&mut self) -> VlcResult<VlcBookmark> {
        let row = self
            .bookmarks_data_source
            .selected_row()
            .ok_or_else(|| VlcError::NotFound("no bookmark row selected".to_string()))?;
        let removed = self.bookmarks_data_source.remove_bookmark(row)?;
        self.sync_outlets();
        Ok(removed)
    }

    /// Mirrors `- (IBAction)goToBookmark:(id)sender;` by resolving the selected bookmark's timestamp.
    pub fn go_to_bookmark(&mut self) -> VlcResult<VlcTick> {
        let bookmark = self
            .bookmarks_data_source
            .selected_bookmark()
            .ok_or_else(|| VlcError::NotFound("no bookmark row selected".to_string()))?;
        let target = bookmark.time;
        if target <= VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg(
                "selected bookmark has an invalid timestamp".to_string(),
            ));
        }
        self.last_navigated_time = Some(target);
        Ok(target)
    }

    /// Mirrors `- (void)toggleRowDependentButtonsEnabled:(BOOL)enabled;`.
    ///
    /// Controls the row-dependent `editButton` and `removeButton` outlets.
    pub fn toggle_row_dependent_buttons_enabled(&mut self, enabled: bool) {
        self.edit_button.enabled = enabled;
        self.remove_button.enabled = enabled;
    }

    /// Updates the selected row on the table view and refreshes row-dependent button states.
    pub fn select_row(&mut self, row: Option<usize>) -> VlcResult<()> {
        self.bookmarks_data_source.set_selected_row(row)?;
        self.sync_outlets();
        Ok(())
    }

    /// Edits the currently selected bookmark's name and timestamp.
    pub fn edit_selected(&mut self, name: impl Into<String>, time: VlcTick) -> VlcResult<()> {
        if !self.edit_button.enabled {
            return Err(VlcError::Unsupported(
                "editButton is disabled".to_string(),
            ));
        }
        let row = self
            .bookmarks_data_source
            .selected_row()
            .ok_or_else(|| VlcError::NotFound("no bookmark row selected".to_string()))?;
        self.bookmarks_data_source.update_bookmark(row, name, time)?;
        self.sync_outlets();
        Ok(())
    }

    /// Dispatches a strongly typed `BookmarksWindowAction` against the controller.
    pub fn dispatch(&mut self, action: BookmarksWindowAction) -> VlcResult<()> {
        match action {
            BookmarksWindowAction::ToggleWindow => {
                self.toggle_window();
                Ok(())
            }
            BookmarksWindowAction::Add { name, time } => self.add(name, time).map(|_| ()),
            BookmarksWindowAction::Clear => {
                self.clear();
                Ok(())
            }
            BookmarksWindowAction::Remove => self.remove().map(|_| ()),
            BookmarksWindowAction::GoToBookmark => self.go_to_bookmark().map(|_| ()),
        }
    }

    fn sync_outlets(&mut self) {
        let count = self.bookmarks_data_source.row_count();
        let selected = self.bookmarks_data_source.selected_row();
        self.data_table.row_count = count;
        self.data_table.selected_row = selected;
        self.clear_button.enabled = count > 0;
        self.toggle_row_dependent_buttons_enabled(selected.is_some());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_and_toggle_window() {
        let mut controller = VlcBookmarksWindowController::new();
        assert!(!controller.is_window_visible());
        assert!(controller.add_button.enabled);
        assert!(!controller.clear_button.enabled);
        assert!(!controller.edit_button.enabled);
        assert!(!controller.remove_button.enabled);
        assert_eq!(controller.data_table.row_count, 0);
        assert_eq!(controller.data_table.selected_row, None);

        assert!(controller.toggle_window());
        assert!(controller.is_window_visible());
        assert!(!controller.toggle_window());
        assert!(!controller.is_window_visible());
    }

    #[test]
    fn add_select_edit_go_to_remove_and_clear_lifecycle() {
        let mut controller = VlcBookmarksWindowController::new();

        let t1 = vlc_tick_from_sec(125);
        let t2 = vlc_tick_from_sec(3661);
        let r0 = controller.add("Intro", t1).expect("add first bookmark");
        let r1 = controller.add("Climax", t2).expect("add second bookmark");
        assert_eq!((r0, r1), (0, 1));
        assert_eq!(controller.data_table.row_count, 2);
        assert_eq!(controller.data_table.selected_row, Some(1));
        assert!(controller.clear_button.enabled);
        assert!(controller.edit_button.enabled);
        assert!(controller.remove_button.enabled);

        let jumped = controller.go_to_bookmark().expect("goToBookmark");
        assert_eq!(jumped, t2);
        assert_eq!(controller.last_navigated_time(), Some(t2));
        assert_eq!(
            controller
                .bookmarks_data_source()
                .selected_bookmark()
                .map(VlcBookmark::formatted_time),
            Some("01:01:01".to_string())
        );

        controller
            .select_row(Some(0))
            .expect("select first bookmark");
        controller
            .edit_selected("Opening", vlc_tick_from_sec(90))
            .expect("edit selected");
        assert_eq!(
            controller.bookmarks_data_source().bookmarks()[0].name,
            "Opening"
        );

        let removed = controller.remove().expect("remove first");
        assert_eq!(removed.name, "Opening");
        assert_eq!(controller.data_table.row_count, 1);
        assert_eq!(controller.data_table.selected_row, Some(0));

        controller.clear();
        assert!(controller.bookmarks_data_source().is_empty());
        assert!(!controller.clear_button.enabled);
        assert!(!controller.edit_button.enabled);
        assert!(!controller.remove_button.enabled);
        assert_eq!(controller.data_table.selected_row, None);
    }

    #[test]
    fn toggle_row_dependent_buttons_and_error_guards() {
        let mut controller = VlcBookmarksWindowController::new();
        controller.toggle_row_dependent_buttons_enabled(true);
        assert!(controller.edit_button.enabled);
        assert!(controller.remove_button.enabled);

        controller.toggle_row_dependent_buttons_enabled(false);
        assert!(!controller.edit_button.enabled);
        assert!(!controller.remove_button.enabled);

        assert!(matches!(controller.remove(), Err(VlcError::NotFound(_))));
        assert!(matches!(
            controller.go_to_bookmark(),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(
            controller.select_row(Some(0)),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            controller.add("Invalid", -5),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn dispatch_handles_all_ib_actions() {
        let mut controller = VlcBookmarksWindowController::new();
        controller
            .dispatch(BookmarksWindowAction::ToggleWindow)
            .unwrap();
        assert!(controller.is_window_visible());

        controller
            .dispatch(BookmarksWindowAction::Add {
                name: "Chapter 1".to_string(),
                time: vlc_tick_from_ms(42_000),
            })
            .unwrap();
        controller
            .dispatch(BookmarksWindowAction::GoToBookmark)
            .unwrap();
        assert_eq!(controller.last_navigated_time(), Some(vlc_tick_from_sec(42)));

        controller.dispatch(BookmarksWindowAction::Remove).unwrap();
        assert_eq!(controller.data_table.row_count, 0);

        controller.dispatch(BookmarksWindowAction::Clear).unwrap();
        assert!(!controller.clear_button.enabled);
    }
}
