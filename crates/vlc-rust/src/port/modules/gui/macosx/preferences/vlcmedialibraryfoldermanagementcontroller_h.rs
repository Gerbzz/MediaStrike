//! Pure-Rust port of `modules/gui/macosx/preferences/VLCMediaLibraryFolderManagementController.h` from `videolan/vlc`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2008-2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan dot org>
//!            David Fuhrmann <dfuhrmann # videolan dot org>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!
//! Declares the macOS Media Library folder management preferences controller
//! (`VLCMediaLibraryFolderManagementController`), its AppKit `IBOutlet`
//! properties (`view`, action buttons, `libraryFolderTableView`, and table
//! columns), its `NSTableViewDelegate` / `NSTableViewDataSource` contracts,
//! and its `setupControls` / `IBAction` (`addFolder:`, `removeFolder:`,
//! `banFolder:`, `reloadFolder:`) interface.

use crate::prelude::*;

/// Checkmark glyph displayed in the `Present` and `Banned` table columns.
pub const FOLDER_STATUS_YES: &str = "✔";
/// Cross glyph displayed in the `Present` and `Banned` table columns.
pub const FOLDER_STATUS_NO: &str = "✘";

/// Default column identifier for the folder name column.
pub const COLUMN_ID_NAME: &str = "name";
/// Default column identifier for the folder path/location column.
pub const COLUMN_ID_PATH: &str = "path";
/// Default column identifier for the folder presence status column.
pub const COLUMN_ID_PRESENT: &str = "present";
/// Default column identifier for the folder banned status column.
pub const COLUMN_ID_BANNED: &str = "banned";

/// Pure-Rust representation of an AppKit `NSView` outlet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NSView {
    pub identifier: String,
    pub hidden: bool,
}

impl NSView {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSButton` outlet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NSButton {
    pub title: String,
    pub enabled: bool,
    pub target_action: Option<String>,
}

impl Default for NSButton {
    fn default() -> Self {
        Self {
            title: String::new(),
            enabled: true,
            target_action: None,
        }
    }
}

impl NSButton {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            enabled: true,
            target_action: None,
        }
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_action(&mut self, action: impl Into<String>) {
        self.target_action = Some(action.into());
    }
}

/// Pure-Rust representation of an AppKit `NSTableColumn` outlet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NSTableColumn {
    pub identifier: String,
    pub title: String,
}

impl NSTableColumn {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            title: String::new(),
        }
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn title(&self) -> &str {
        &self.title
    }
}

/// Pure-Rust representation of an AppKit `NSTableView` outlet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NSTableView {
    pub selected_row: isize,
    pub delegate_attached: bool,
    pub data_source_attached: bool,
    pub reload_count: usize,
}

impl NSTableView {
    pub fn new() -> Self {
        Self {
            selected_row: -1,
            delegate_attached: false,
            data_source_attached: false,
            reload_count: 0,
        }
    }

    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    pub fn select_row(&mut self, row: isize) {
        self.selected_row = row;
    }

    pub fn clear_selection(&mut self) {
        self.selected_row = -1;
    }
}

/// Pure-Rust model of a monitored Media Library folder entry point (`VLCMediaLibraryEntryPoint`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaLibraryEntryPoint {
    pub mrl: String,
    pub decoded_mrl: String,
    pub is_present: bool,
    pub is_banned: bool,
}

impl MediaLibraryEntryPoint {
    /// Creates a monitored folder entry from a path or `file://` MRL.
    pub fn new(mrl: impl Into<String>, is_present: bool, is_banned: bool) -> Self {
        let raw = mrl.into();
        let decoded_mrl = decode_file_mrl(&raw);
        Self {
            mrl: raw,
            decoded_mrl,
            is_present,
            is_banned,
        }
    }

    /// Returns the last path component of `decoded_mrl`, matching `[entryPoint.decodedMRL lastPathComponent]`.
    pub fn name(&self) -> &str {
        let trimmed = self.decoded_mrl.trim_end_matches(['/', '\\']);
        if trimmed.is_empty() {
            return if self.decoded_mrl.is_empty() {
                ""
            } else {
                "/"
            };
        }
        trimmed
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(trimmed)
    }
}

/// Actions dispatched to the backing Media Library controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderManagementEvent {
    Added(String),
    Removed(String),
    Banned(String),
    Unbanned(String),
    Reloaded(String),
}

/// Protocol contract mirroring `NSTableViewDataSource` for `VLCMediaLibraryFolderManagementController`.
pub trait NSTableViewDataSource {
    fn number_of_rows_in_table_view(&self) -> usize;
    fn table_view_object_value_for_table_column(&self, column: &NSTableColumn, row: isize) -> String;
}

/// Protocol contract mirroring `NSTableViewDelegate` for `VLCMediaLibraryFolderManagementController`.
pub trait NSTableViewDelegate {
    fn table_view_selection_did_change(&mut self);
}

/// Pure-Rust port of `@interface VLCMediaLibraryFolderManagementController : NSObject <NSTableViewDelegate, NSTableViewDataSource>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryFolderManagementController {
    /// `@property (readwrite, strong) IBOutlet NSView *view;`
    pub view: NSView,
    /// `@property (readwrite, weak) IBOutlet NSButton *addFolderButton;`
    pub add_folder_button: NSButton,
    /// `@property (readwrite, weak) IBOutlet NSTableView *libraryFolderTableView;`
    pub library_folder_table_view: NSTableView,
    /// `@property (readwrite, weak) IBOutlet NSTableColumn *nameTableColumn;`
    pub name_table_column: NSTableColumn,
    /// `@property (readwrite, weak) IBOutlet NSTableColumn *pathTableColumn;`
    pub path_table_column: NSTableColumn,
    /// `@property (readwrite, weak) IBOutlet NSTableColumn *presentTableColumn;`
    pub present_table_column: NSTableColumn,
    /// `@property (readwrite, weak) IBOutlet NSTableColumn *bannedTableColumn;`
    pub banned_table_column: NSTableColumn,
    /// `@property (readwrite, weak) IBOutlet NSButton *removeFolderButton;`
    pub remove_folder_button: NSButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *banFolderButton;`
    pub ban_folder_button: NSButton,
    /// `@property (readwrite, weak) IBOutlet NSButton *reloadFolderButton;`
    pub reload_folder_button: NSButton,

    cached_folder_list: Vec<MediaLibraryEntryPoint>,
    events: Vec<FolderManagementEvent>,
}

/// Objective-C class name alias matching `VLCMediaLibraryFolderManagementController`.
pub type VLCMediaLibraryFolderManagementController = VlcMediaLibraryFolderManagementController;

impl Default for VlcMediaLibraryFolderManagementController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMediaLibraryFolderManagementController {
    /// Creates a controller with default outlets and an empty monitored-folder cache.
    pub fn new() -> Self {
        Self {
            view: NSView::new("VLCMediaLibraryFolderManagementView"),
            add_folder_button: NSButton::default(),
            library_folder_table_view: NSTableView::new(),
            name_table_column: NSTableColumn::new(COLUMN_ID_NAME),
            path_table_column: NSTableColumn::new(COLUMN_ID_PATH),
            present_table_column: NSTableColumn::new(COLUMN_ID_PRESENT),
            banned_table_column: NSTableColumn::new(COLUMN_ID_BANNED),
            remove_folder_button: NSButton::default(),
            ban_folder_button: NSButton::default(),
            reload_folder_button: NSButton::default(),
            cached_folder_list: Vec::new(),
            events: Vec::new(),
        }
    }

    /// Replaces the cached monitored-folder list (mirrors `listOfMonitoredFoldersUpdated:`).
    pub fn set_monitored_folders(&mut self, folders: Vec<MediaLibraryEntryPoint>) {
        self.cached_folder_list = folders;
        if self.library_folder_table_view.selected_row >= self.cached_folder_list.len() as isize {
            self.library_folder_table_view.clear_selection();
        }
        self.library_folder_table_view.reload_data();
        self.update_folder_button_state();
    }

    /// Returns the cached list of monitored Media Library folders.
    pub fn monitored_folders(&self) -> &[MediaLibraryEntryPoint] {
        &self.cached_folder_list
    }

    /// Returns the recorded controller events (`Added`, `Removed`, `Banned`, `Unbanned`, `Reloaded`).
    pub fn events(&self) -> &[FolderManagementEvent] {
        &self.events
    }

    /// Clears recorded controller events.
    pub fn clear_events(&mut self) {
        self.events.clear();
    }

    /// Returns the currently selected folder entry point, if the table selection is valid.
    pub fn selected_entry_point(&self) -> Option<&MediaLibraryEntryPoint> {
        let row = self.library_folder_table_view.selected_row;
        if row < 0 {
            return None;
        }
        self.cached_folder_list.get(row as usize)
    }

    /// Selects a table row and refreshes dependent button states.
    pub fn select_row(&mut self, row: isize) {
        self.library_folder_table_view.select_row(row);
        self.table_view_selection_did_change();
    }

    /// Updates `banFolderButton`, `removeFolderButton`, and `reloadFolderButton` based on selection.
    pub fn update_folder_button_state(&mut self) {
        match self.selected_entry_point() {
            None => {
                self.ban_folder_button.set_enabled(false);
                self.remove_folder_button.set_enabled(false);
                self.reload_folder_button.set_enabled(false);
            }
            Some(entry) => {
                let is_banned = entry.is_banned;
                self.ban_folder_button.set_enabled(true);
                self.remove_folder_button.set_enabled(true);
                self.reload_folder_button.set_enabled(true);
                self.ban_folder_button.set_title(if is_banned {
                    "Unban Folder"
                } else {
                    "Ban Folder"
                });
            }
        }
    }

    /// Port of `- (void)setupControls;`.
    pub fn setup_controls(&mut self) {
        self.add_folder_button.set_title("Add Folder...");
        self.ban_folder_button.set_title("Ban Folder");
        self.remove_folder_button.set_title("Remove Folder");
        self.reload_folder_button.set_title("Reload Folder");

        self.name_table_column.set_title("Name");
        self.present_table_column.set_title("Present");
        self.banned_table_column.set_title("Banned");
        self.path_table_column.set_title("Location");

        self.ban_folder_button.set_enabled(false);
        self.remove_folder_button.set_enabled(false);
        self.reload_folder_button.set_enabled(false);

        self.library_folder_table_view.delegate_attached = true;
        self.library_folder_table_view.data_source_attached = true;

        self.add_folder_button.set_action("addFolder:");
        self.ban_folder_button.set_action("banFolder:");
        self.remove_folder_button.set_action("removeFolder:");
        self.reload_folder_button.set_action("reloadFolder:");
    }

    /// Port of `- (IBAction)addFolder:(id)sender;` for one or more selected folder URLs/MRLs.
    pub fn add_folder(&mut self, urls: &[&str]) -> VlcResult<usize> {
        let mut added_count = 0usize;
        for &raw in urls {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err(VlcError::InvalidArg("folder URL cannot be empty".to_string()));
            }
            let normalized = normalize_folder_mrl(trimmed);
            if !self
                .cached_folder_list
                .iter()
                .any(|entry| entry.mrl == normalized)
            {
                self.cached_folder_list
                    .push(MediaLibraryEntryPoint::new(normalized.clone(), true, false));
                self.events.push(FolderManagementEvent::Added(normalized));
                added_count += 1;
            }
        }
        if added_count > 0 {
            self.library_folder_table_view.reload_data();
            self.update_folder_button_state();
        }
        Ok(added_count)
    }

    /// Port of `- (IBAction)removeFolder:(id)sender;`.
    pub fn remove_folder(&mut self) -> Option<MediaLibraryEntryPoint> {
        let row = self.library_folder_table_view.selected_row;
        if row < 0 {
            return None;
        }
        let idx = row as usize;
        if idx >= self.cached_folder_list.len() {
            return None;
        }
        let removed = self.cached_folder_list.remove(idx);
        self.events
            .push(FolderManagementEvent::Removed(removed.mrl.clone()));

        if self.cached_folder_list.is_empty() {
            self.library_folder_table_view.clear_selection();
        } else if idx >= self.cached_folder_list.len() {
            self.library_folder_table_view
                .select_row((self.cached_folder_list.len() - 1) as isize);
        }
        self.library_folder_table_view.reload_data();
        self.update_folder_button_state();
        Some(removed)
    }

    /// Port of `- (IBAction)banFolder:(id)sender;`.
    pub fn ban_folder(&mut self) -> bool {
        let row = self.library_folder_table_view.selected_row;
        if row < 0 {
            return false;
        }
        let idx = row as usize;
        let Some(entry) = self.cached_folder_list.get_mut(idx) else {
            return false;
        };

        entry.is_banned = !entry.is_banned;
        let event = if entry.is_banned {
            FolderManagementEvent::Banned(entry.mrl.clone())
        } else {
            FolderManagementEvent::Unbanned(entry.mrl.clone())
        };
        self.events.push(event);
        self.library_folder_table_view.reload_data();
        self.update_folder_button_state();
        true
    }

    /// Port of `- (IBAction)reloadFolder:(id)sender;`.
    pub fn reload_folder(&mut self) -> bool {
        let Some(entry) = self.selected_entry_point() else {
            return false;
        };
        let mrl = entry.mrl.clone();
        self.events.push(FolderManagementEvent::Reloaded(mrl));
        true
    }
}

impl NSTableViewDataSource for VlcMediaLibraryFolderManagementController {
    fn number_of_rows_in_table_view(&self) -> usize {
        self.cached_folder_list.len()
    }

    fn table_view_object_value_for_table_column(&self, column: &NSTableColumn, row: isize) -> String {
        if row < 0 {
            return String::new();
        }
        let Some(entry) = self.cached_folder_list.get(row as usize) else {
            return String::new();
        };

        if column.identifier == self.name_table_column.identifier {
            entry.name().to_string()
        } else if column.identifier == self.present_table_column.identifier {
            if entry.is_present {
                FOLDER_STATUS_YES.to_string()
            } else {
                FOLDER_STATUS_NO.to_string()
            }
        } else if column.identifier == self.banned_table_column.identifier {
            if entry.is_banned {
                FOLDER_STATUS_YES.to_string()
            } else {
                FOLDER_STATUS_NO.to_string()
            }
        } else {
            entry.decoded_mrl.clone()
        }
    }
}

impl NSTableViewDelegate for VlcMediaLibraryFolderManagementController {
    fn table_view_selection_did_change(&mut self) {
        self.update_folder_button_state();
    }
}

fn normalize_folder_mrl(input: &str) -> String {
    if input.contains("://") {
        input.to_string()
    } else {
        format!("file://{input}")
    }
}

fn decode_file_mrl(mrl: &str) -> String {
    let stripped = mrl.strip_prefix("file://").unwrap_or(mrl);
    percent_decode_utf8(stripped)
}

fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| input.to_string())
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_controls_initializes_titles_actions_and_disabled_buttons() {
        let mut ctrl = VLCMediaLibraryFolderManagementController::new();
        ctrl.setup_controls();

        assert_eq!(ctrl.add_folder_button.title(), "Add Folder...");
        assert_eq!(ctrl.ban_folder_button.title(), "Ban Folder");
        assert_eq!(ctrl.remove_folder_button.title(), "Remove Folder");
        assert_eq!(ctrl.reload_folder_button.title(), "Reload Folder");

        assert_eq!(ctrl.name_table_column.title(), "Name");
        assert_eq!(ctrl.present_table_column.title(), "Present");
        assert_eq!(ctrl.banned_table_column.title(), "Banned");
        assert_eq!(ctrl.path_table_column.title(), "Location");

        assert!(ctrl.add_folder_button.is_enabled());
        assert!(!ctrl.ban_folder_button.is_enabled());
        assert!(!ctrl.remove_folder_button.is_enabled());
        assert!(!ctrl.reload_folder_button.is_enabled());
        assert!(ctrl.library_folder_table_view.delegate_attached);
        assert!(ctrl.library_folder_table_view.data_source_attached);
    }

    #[test]
    fn add_folder_and_table_data_source_render_columns() {
        let mut ctrl = VLCMediaLibraryFolderManagementController::new();
        ctrl.setup_controls();

        assert!(ctrl.add_folder(&[""]).is_err());

        let added = ctrl
            .add_folder(&[
                "file:///Users/alice/Music%20Library",
                "/Users/alice/Movies",
                "file:///Users/alice/Music%20Library",
            ])
            .unwrap();
        assert_eq!(added, 2);
        assert_eq!(ctrl.number_of_rows_in_table_view(), 2);

        let name_col = ctrl.name_table_column.clone();
        let path_col = ctrl.path_table_column.clone();
        let present_col = ctrl.present_table_column.clone();
        let banned_col = ctrl.banned_table_column.clone();

        assert_eq!(
            ctrl.table_view_object_value_for_table_column(&name_col, 0),
            "Music Library"
        );
        assert_eq!(
            ctrl.table_view_object_value_for_table_column(&path_col, 0),
            "/Users/alice/Music Library"
        );
        assert_eq!(
            ctrl.table_view_object_value_for_table_column(&present_col, 0),
            FOLDER_STATUS_YES
        );
        assert_eq!(
            ctrl.table_view_object_value_for_table_column(&banned_col, 0),
            FOLDER_STATUS_NO
        );
        assert_eq!(
            ctrl.table_view_object_value_for_table_column(&name_col, -1),
            ""
        );
        assert_eq!(
            ctrl.table_view_object_value_for_table_column(&name_col, 99),
            ""
        );
    }

    #[test]
    fn ban_reload_and_remove_folder_update_selection_and_button_states() {
        let mut ctrl = VLCMediaLibraryFolderManagementController::new();
        ctrl.setup_controls();
        ctrl.set_monitored_folders(vec![
            MediaLibraryEntryPoint::new("file:///Volumes/Media/Films", true, false),
            MediaLibraryEntryPoint::new("file:///Volumes/Offline/Music", false, true),
        ]);

        assert!(!ctrl.ban_folder());
        assert!(!ctrl.reload_folder());
        assert!(ctrl.remove_folder().is_none());

        ctrl.select_row(0);
        assert!(ctrl.ban_folder_button.is_enabled());
        assert!(ctrl.remove_folder_button.is_enabled());
        assert!(ctrl.reload_folder_button.is_enabled());
        assert_eq!(ctrl.ban_folder_button.title(), "Ban Folder");

        assert!(ctrl.ban_folder());
        assert!(ctrl.monitored_folders()[0].is_banned);
        assert_eq!(ctrl.ban_folder_button.title(), "Unban Folder");

        assert!(ctrl.reload_folder());
        let removed = ctrl.remove_folder().unwrap();
        assert_eq!(removed.name(), "Films");
        assert_eq!(ctrl.monitored_folders().len(), 1);
        assert_eq!(ctrl.ban_folder_button.title(), "Unban Folder");

        let last_removed = ctrl.remove_folder().unwrap();
        assert_eq!(last_removed.name(), "Music");
        assert!(!ctrl.ban_folder_button.is_enabled());
        assert!(!ctrl.remove_folder_button.is_enabled());
        assert!(!ctrl.reload_folder_button.is_enabled());
        assert_eq!(
            ctrl.events(),
            &[
                FolderManagementEvent::Banned("file:///Volumes/Media/Films".to_string()),
                FolderManagementEvent::Reloaded("file:///Volumes/Media/Films".to_string()),
                FolderManagementEvent::Removed("file:///Volumes/Media/Films".to_string()),
                FolderManagementEvent::Removed("file:///Volumes/Offline/Music".to_string()),
            ]
        );
    }
}
