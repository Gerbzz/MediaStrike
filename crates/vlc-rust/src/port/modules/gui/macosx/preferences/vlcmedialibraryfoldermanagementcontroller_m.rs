//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/preferences/VLCMediaLibraryFolderManagementController.m`
//! (and its interface contract in `VLCMediaLibraryFolderManagementController.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/preferences/VLCMediaLibraryFolderManagementController.m`
//! - Copyright (C) 2008-2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann
//! - License: GPL-2.0-or-later (compatible with VLC / MediaStrike upstream licensing)
//!
//! Manages the Media Library monitored folders table, selection state, and folder
//! actions (Add, Ban/Unban, Remove, Reload) for macOS preferences.

use crate::prelude::*;

/// Notification name emitted by `VLCLibraryModel` when the monitored folder list changes.
pub const VLC_LIBRARY_MODEL_LIST_OF_MONITORED_FOLDERS_UPDATED: &str =
    "VLCLibraryModelListOfMonitoredFoldersUpdated";

/// Checkmark indicator used in the "Present" and "Banned" table columns.
pub const FOLDER_STATUS_TRUE_GLYPH: &str = "✔";

/// Cross indicator used in the "Present" and "Banned" table columns.
pub const FOLDER_STATUS_FALSE_GLYPH: &str = "✘";

/// Default localized UI labels configured in `setupControls` and `updateFolderButtonState`.
pub const LABEL_ADD_FOLDER_BUTTON: &str = "Add Folder...";
pub const LABEL_ADD_FOLDER_PANEL_TITLE: &str = "Add Folder";
pub const LABEL_BAN_FOLDER: &str = "Ban Folder";
pub const LABEL_UNBAN_FOLDER: &str = "Unban Folder";
pub const LABEL_REMOVE_FOLDER: &str = "Remove Folder";
pub const LABEL_RELOAD_FOLDER: &str = "Reload Folder";
pub const LABEL_COLUMN_NAME: &str = "Name";
pub const LABEL_COLUMN_PRESENT: &str = "Present";
pub const LABEL_COLUMN_BANNED: &str = "Banned";
pub const LABEL_COLUMN_LOCATION: &str = "Location";

/// Pure-Rust representation of `VLCMediaLibraryEntryPoint`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcMediaLibraryEntryPoint {
    pub mrl: String,
    pub decoded_mrl: String,
    pub is_present: bool,
    pub is_banned: bool,
}

impl VlcMediaLibraryEntryPoint {
    /// Creates a new media library entry point descriptor.
    pub fn new(
        mrl: impl Into<String>,
        decoded_mrl: impl Into<String>,
        is_present: bool,
        is_banned: bool,
    ) -> Self {
        Self {
            mrl: mrl.into(),
            decoded_mrl: decoded_mrl.into(),
            is_present,
            is_banned,
        }
    }

    /// Returns the folder name (`[entryPoint.decodedMRL lastPathComponent]`).
    pub fn folder_name(&self) -> &str {
        last_path_component(&self.decoded_mrl)
    }
}

/// Returns the last path component following Cocoa `NSString.lastPathComponent` rules.
pub fn last_path_component(path: &str) -> &str {
    if path.is_empty() {
        return "";
    }
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        return "/";
    }
    match trimmed.rfind('/') {
        Some(idx) => &trimmed[idx + 1..],
        None => trimmed,
    }
}

/// Table columns displayed by `VLCMediaLibraryFolderManagementController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FolderTableColumn {
    Name,
    Present,
    Banned,
    Location,
}

/// Action selectors bound to the folder management buttons.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FolderAction {
    AddFolder,
    BanFolder,
    RemoveFolder,
    ReloadFolder,
}

/// State of an individual action button outlet.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FolderButtonState {
    pub title: String,
    pub enabled: bool,
    pub action: Option<FolderAction>,
}

/// Configuration for the folder selection `NSOpenPanel` in `addFolder:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OpenPanelRequest {
    pub title: String,
    pub can_choose_files: bool,
    pub can_choose_directories: bool,
    pub allows_multiple_selection: bool,
}

impl Default for OpenPanelRequest {
    fn default() -> Self {
        Self {
            title: LABEL_ADD_FOLDER_PANEL_TITLE.to_string(),
            can_choose_files: false,
            can_choose_directories: true,
            allows_multiple_selection: true,
        }
    }
}

/// Modal response returned by the folder open panel.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum OpenPanelResponse {
    Ok(Vec<String>),
    Cancel,
}

/// UI outlet state owned/updated by `VlcMediaLibraryFolderManagementController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FolderManagementControls {
    pub add_folder_button: FolderButtonState,
    pub ban_folder_button: FolderButtonState,
    pub remove_folder_button: FolderButtonState,
    pub reload_folder_button: FolderButtonState,
    pub name_column_title: String,
    pub present_column_title: String,
    pub banned_column_title: String,
    pub path_column_title: String,
    /// Mirrors `NSTableView.selectedRow` (`-1` when no row is selected).
    pub selected_row: isize,
    pub reload_count: usize,
    pub table_delegate_attached: bool,
    pub table_data_source_attached: bool,
}

impl Default for FolderManagementControls {
    fn default() -> Self {
        Self {
            add_folder_button: FolderButtonState {
                title: String::new(),
                enabled: true,
                action: None,
            },
            ban_folder_button: FolderButtonState::default(),
            remove_folder_button: FolderButtonState::default(),
            reload_folder_button: FolderButtonState::default(),
            name_column_title: String::new(),
            present_column_title: String::new(),
            banned_column_title: String::new(),
            path_column_title: String::new(),
            selected_row: -1,
            reload_count: 0,
            table_delegate_attached: false,
            table_data_source_attached: false,
        }
    }
}

/// Abstraction over `VLCLibraryController` + `VLCLibraryModel` for monitored folder operations.
pub trait MediaLibraryFolderBackend {
    fn list_of_monitored_folders(&self) -> Vec<VlcMediaLibraryEntryPoint>;
    fn add_folder_with_file_url(&mut self, file_url: &str) -> VlcResult<()>;
    fn ban_folder_with_file_url(&mut self, file_url: &str) -> VlcResult<()>;
    fn unban_folder_with_file_url(&mut self, file_url: &str) -> VlcResult<()>;
    fn remove_folder_with_file_url(&mut self, file_url: &str) -> VlcResult<()>;
    fn reload_folder_with_file_url(&mut self, file_url: &str) -> VlcResult<()>;
}

/// Self-contained in-memory backend modeling monitored library folders.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InMemoryLibraryFolderBackend {
    pub folders: Vec<VlcMediaLibraryEntryPoint>,
    pub reload_requests: Vec<String>,
}

impl InMemoryLibraryFolderBackend {
    pub fn new(folders: Vec<VlcMediaLibraryEntryPoint>) -> Self {
        Self {
            folders,
            reload_requests: Vec::new(),
        }
    }

    fn decode_file_url(file_url: &str) -> String {
        let stripped = file_url.strip_prefix("file://").unwrap_or(file_url);
        percent_decode_utf8(stripped)
    }
}

impl MediaLibraryFolderBackend for InMemoryLibraryFolderBackend {
    fn list_of_monitored_folders(&self) -> Vec<VlcMediaLibraryEntryPoint> {
        self.folders.clone()
    }

    fn add_folder_with_file_url(&mut self, file_url: &str) -> VlcResult<()> {
        if file_url.trim().is_empty() {
            return Err(VlcError::InvalidArg("file URL cannot be empty".to_string()));
        }
        if !self.folders.iter().any(|entry| entry.mrl == file_url) {
            let decoded = Self::decode_file_url(file_url);
            self.folders
                .push(VlcMediaLibraryEntryPoint::new(file_url, decoded, true, false));
        }
        Ok(())
    }

    fn ban_folder_with_file_url(&mut self, file_url: &str) -> VlcResult<()> {
        let entry = self
            .folders
            .iter_mut()
            .find(|entry| entry.mrl == file_url)
            .ok_or_else(|| VlcError::NotFound(file_url.to_string()))?;
        entry.is_banned = true;
        Ok(())
    }

    fn unban_folder_with_file_url(&mut self, file_url: &str) -> VlcResult<()> {
        let entry = self
            .folders
            .iter_mut()
            .find(|entry| entry.mrl == file_url)
            .ok_or_else(|| VlcError::NotFound(file_url.to_string()))?;
        entry.is_banned = false;
        Ok(())
    }

    fn remove_folder_with_file_url(&mut self, file_url: &str) -> VlcResult<()> {
        let before = self.folders.len();
        self.folders.retain(|entry| entry.mrl != file_url);
        if self.folders.len() == before {
            return Err(VlcError::NotFound(file_url.to_string()));
        }
        Ok(())
    }

    fn reload_folder_with_file_url(&mut self, file_url: &str) -> VlcResult<()> {
        if !self.folders.iter().any(|entry| entry.mrl == file_url) {
            return Err(VlcError::NotFound(file_url.to_string()));
        }
        self.reload_requests.push(file_url.to_string());
        Ok(())
    }
}

fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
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
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Controller managing Media Library monitored folder preferences.
///
/// Mirrors `VLCMediaLibraryFolderManagementController` in
/// `modules/gui/macosx/preferences/VLCMediaLibraryFolderManagementController.m`.
#[derive(Debug)]
pub struct VlcMediaLibraryFolderManagementController<B: MediaLibraryFolderBackend> {
    backend: B,
    cached_folder_list: Vec<VlcMediaLibraryEntryPoint>,
    controls: FolderManagementControls,
    observer_registered: bool,
}

impl<B: MediaLibraryFolderBackend> VlcMediaLibraryFolderManagementController<B> {
    /// Initializes the controller, caches the initial monitored folder list, and
    /// registers observation for `VLCLibraryModelListOfMonitoredFoldersUpdated`.
    pub fn new(backend: B) -> Self {
        let cached_folder_list = backend.list_of_monitored_folders();
        Self {
            backend,
            cached_folder_list,
            controls: FolderManagementControls::default(),
            observer_registered: true,
        }
    }

    /// Configures button titles, table column titles, initial disabled states,
    /// and target/action/delegate bindings (`setupControls`).
    pub fn setup_controls(&mut self) {
        self.controls.add_folder_button.title = LABEL_ADD_FOLDER_BUTTON.to_string();
        self.controls.ban_folder_button.title = LABEL_BAN_FOLDER.to_string();
        self.controls.remove_folder_button.title = LABEL_REMOVE_FOLDER.to_string();
        self.controls.reload_folder_button.title = LABEL_RELOAD_FOLDER.to_string();

        self.controls.name_column_title = LABEL_COLUMN_NAME.to_string();
        self.controls.present_column_title = LABEL_COLUMN_PRESENT.to_string();
        self.controls.banned_column_title = LABEL_COLUMN_BANNED.to_string();
        self.controls.path_column_title = LABEL_COLUMN_LOCATION.to_string();

        self.controls.ban_folder_button.enabled = false;
        self.controls.remove_folder_button.enabled = false;
        self.controls.reload_folder_button.enabled = false;

        self.controls.table_delegate_attached = true;
        self.controls.table_data_source_attached = true;

        self.controls.add_folder_button.action = Some(FolderAction::AddFolder);
        self.controls.ban_folder_button.action = Some(FolderAction::BanFolder);
        self.controls.remove_folder_button.action = Some(FolderAction::RemoveFolder);
        self.controls.reload_folder_button.action = Some(FolderAction::ReloadFolder);
    }

    /// Handles `VLCLibraryModelListOfMonitoredFoldersUpdated` notifications
    /// (`listOfMonitoredFoldersUpdated:`).
    pub fn list_of_monitored_folders_updated(&mut self) {
        self.cached_folder_list = self.backend.list_of_monitored_folders();
        self.controls.reload_count = self.controls.reload_count.saturating_add(1);
        self.update_folder_button_state();
    }

    /// Dispatches a named notification if the observer is still active.
    pub fn handle_notification(&mut self, notification_name: &str) {
        if self.observer_registered
            && notification_name == VLC_LIBRARY_MODEL_LIST_OF_MONITORED_FOLDERS_UPDATED
        {
            self.list_of_monitored_folders_updated();
        }
    }

    /// Returns the currently selected entry point if `selected_row` is in bounds
    /// (`selectedEntryPoint`).
    pub fn selected_entry_point(&self) -> Option<&VlcMediaLibraryEntryPoint> {
        let row = self.controls.selected_row;
        if row < 0 {
            return None;
        }
        self.cached_folder_list.get(row as usize)
    }

    /// Enables/disables action buttons and toggles the Ban/Unban button title
    /// based on the current selection (`updateFolderButtonState`).
    pub fn update_folder_button_state(&mut self) {
        let Some(entry_point) = self.selected_entry_point() else {
            self.controls.ban_folder_button.enabled = false;
            self.controls.remove_folder_button.enabled = false;
            self.controls.reload_folder_button.enabled = false;
            return;
        };

        let is_banned = entry_point.is_banned;
        self.controls.ban_folder_button.enabled = true;
        self.controls.remove_folder_button.enabled = true;
        self.controls.reload_folder_button.enabled = true;
        self.controls.ban_folder_button.title = if is_banned {
            LABEL_UNBAN_FOLDER.to_string()
        } else {
            LABEL_BAN_FOLDER.to_string()
        };
    }

    /// Runs a directory-only multi-selection `OpenPanelRequest` and adds every
    /// chosen folder URL to the library controller (`addFolder:`).
    pub fn add_folder_with_panel<F>(&mut self, open_panel: F) -> VlcResult<usize>
    where
        F: FnOnce(&OpenPanelRequest) -> OpenPanelResponse,
    {
        let request = OpenPanelRequest::default();
        match open_panel(&request) {
            OpenPanelResponse::Ok(urls) => {
                let mut added = 0usize;
                for url in &urls {
                    self.backend.add_folder_with_file_url(url)?;
                    added += 1;
                }
                Ok(added)
            }
            OpenPanelResponse::Cancel => Ok(0),
        }
    }

    /// Bans or unbans the currently selected monitored folder (`banFolder:`).
    /// Returns `Ok(false)` when no valid row is selected.
    pub fn ban_folder(&mut self) -> VlcResult<bool> {
        let Some(entry) = self.selected_entry_point() else {
            return Ok(false);
        };
        let mrl = entry.mrl.clone();
        let is_banned = entry.is_banned;

        if is_banned {
            self.backend.unban_folder_with_file_url(&mrl)?;
        } else {
            self.backend.ban_folder_with_file_url(&mrl)?;
        }
        Ok(true)
    }

    /// Removes the currently selected monitored folder (`removeFolder:`).
    /// Returns `Ok(false)` when no valid row is selected.
    pub fn remove_folder(&mut self) -> VlcResult<bool> {
        let Some(entry) = self.selected_entry_point() else {
            return Ok(false);
        };
        let mrl = entry.mrl.clone();
        self.backend.remove_folder_with_file_url(&mrl)?;
        Ok(true)
    }

    /// Reloads the currently selected monitored folder (`reloadFolder:`).
    /// Returns `Ok(false)` when no valid row is selected.
    pub fn reload_folder(&mut self) -> VlcResult<bool> {
        let Some(entry) = self.selected_entry_point() else {
            return Ok(false);
        };
        let mrl = entry.mrl.clone();
        self.backend.reload_folder_with_file_url(&mrl)?;
        Ok(true)
    }

    /// Returns the number of cached monitored folder rows (`numberOfRowsInTableView:`).
    pub fn number_of_rows(&self) -> usize {
        self.cached_folder_list.len()
    }

    /// Returns the cell display value for a given table column and row
    /// (`tableView:objectValueForTableColumn:row:`).
    pub fn object_value_for_table_column(
        &self,
        column: FolderTableColumn,
        row: isize,
    ) -> String {
        if row < 0 {
            return String::new();
        }
        let Some(entry_point) = self.cached_folder_list.get(row as usize) else {
            return String::new();
        };

        match column {
            FolderTableColumn::Name => entry_point.folder_name().to_string(),
            FolderTableColumn::Present => {
                if entry_point.is_present {
                    FOLDER_STATUS_TRUE_GLYPH.to_string()
                } else {
                    FOLDER_STATUS_FALSE_GLYPH.to_string()
                }
            }
            FolderTableColumn::Banned => {
                if entry_point.is_banned {
                    FOLDER_STATUS_TRUE_GLYPH.to_string()
                } else {
                    FOLDER_STATUS_FALSE_GLYPH.to_string()
                }
            }
            FolderTableColumn::Location => entry_point.decoded_mrl.clone(),
        }
    }

    /// Updates the selected row and refreshes button states
    /// (`tableViewSelectionDidChange:`).
    pub fn set_selected_row(&mut self, row: isize) {
        self.controls.selected_row = row;
        self.table_view_selection_did_change();
    }

    /// Reacts to table selection changes (`tableViewSelectionDidChange:`).
    pub fn table_view_selection_did_change(&mut self) {
        self.update_folder_button_state();
    }

    /// Returns the cached monitored folder list.
    pub fn cached_folders(&self) -> &[VlcMediaLibraryEntryPoint] {
        &self.cached_folder_list
    }

    /// Returns the current UI control state.
    pub fn controls(&self) -> &FolderManagementControls {
        &self.controls
    }

    /// Returns a shared reference to the underlying backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the underlying backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Returns whether the notification observer is currently registered.
    pub fn is_observer_registered(&self) -> bool {
        self.observer_registered
    }
}

impl<B: MediaLibraryFolderBackend> Drop for VlcMediaLibraryFolderManagementController<B> {
    fn drop(&mut self) {
        self.observer_registered = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_backend() -> InMemoryLibraryFolderBackend {
        InMemoryLibraryFolderBackend::new(vec![
            VlcMediaLibraryEntryPoint::new(
                "file:///Users/alice/Movies/",
                "/Users/alice/Movies/",
                true,
                false,
            ),
            VlcMediaLibraryEntryPoint::new(
                "file:///Volumes/Archive/Music",
                "/Volumes/Archive/Music",
                false,
                true,
            ),
        ])
    }

    #[test]
    fn setup_controls_initializes_titles_bindings_and_disabled_buttons() {
        let mut ctrl = VlcMediaLibraryFolderManagementController::new(sample_backend());
        ctrl.setup_controls();

        let ui = ctrl.controls();
        assert_eq!(ui.add_folder_button.title, "Add Folder...");
        assert_eq!(ui.ban_folder_button.title, "Ban Folder");
        assert_eq!(ui.remove_folder_button.title, "Remove Folder");
        assert_eq!(ui.reload_folder_button.title, "Reload Folder");
        assert_eq!(ui.name_column_title, "Name");
        assert_eq!(ui.present_column_title, "Present");
        assert_eq!(ui.banned_column_title, "Banned");
        assert_eq!(ui.path_column_title, "Location");
        assert!(!ui.ban_folder_button.enabled);
        assert!(!ui.remove_folder_button.enabled);
        assert!(!ui.reload_folder_button.enabled);
        assert!(ui.table_delegate_attached);
        assert!(ui.table_data_source_attached);
        assert_eq!(ui.add_folder_button.action, Some(FolderAction::AddFolder));
        assert_eq!(ui.ban_folder_button.action, Some(FolderAction::BanFolder));
        assert_eq!(ui.remove_folder_button.action, Some(FolderAction::RemoveFolder));
        assert_eq!(ui.reload_folder_button.action, Some(FolderAction::ReloadFolder));
        assert!(ctrl.is_observer_registered());
    }

    #[test]
    fn table_data_source_and_selection_state_match_upstream_logic() {
        let mut ctrl = VlcMediaLibraryFolderManagementController::new(sample_backend());
        ctrl.setup_controls();

        assert_eq!(ctrl.number_of_rows(), 2);
        assert_eq!(ctrl.object_value_for_table_column(FolderTableColumn::Name, -1), "");
        assert_eq!(ctrl.object_value_for_table_column(FolderTableColumn::Name, 99), "");

        assert_eq!(ctrl.object_value_for_table_column(FolderTableColumn::Name, 0), "Movies");
        assert_eq!(ctrl.object_value_for_table_column(FolderTableColumn::Present, 0), "✔");
        assert_eq!(ctrl.object_value_for_table_column(FolderTableColumn::Banned, 0), "✘");
        assert_eq!(
            ctrl.object_value_for_table_column(FolderTableColumn::Location, 0),
            "/Users/alice/Movies/"
        );

        assert_eq!(ctrl.object_value_for_table_column(FolderTableColumn::Name, 1), "Music");
        assert_eq!(ctrl.object_value_for_table_column(FolderTableColumn::Present, 1), "✘");
        assert_eq!(ctrl.object_value_for_table_column(FolderTableColumn::Banned, 1), "✔");

        ctrl.set_selected_row(0);
        assert!(ctrl.controls().ban_folder_button.enabled);
        assert_eq!(ctrl.controls().ban_folder_button.title, "Ban Folder");

        ctrl.set_selected_row(1);
        assert!(ctrl.controls().ban_folder_button.enabled);
        assert_eq!(ctrl.controls().ban_folder_button.title, "Unban Folder");

        ctrl.set_selected_row(-1);
        assert!(!ctrl.controls().ban_folder_button.enabled);
        assert!(!ctrl.controls().remove_folder_button.enabled);
        assert!(!ctrl.controls().reload_folder_button.enabled);
    }

    #[test]
    fn folder_actions_and_notifications_update_backend_and_cache() {
        let mut ctrl = VlcMediaLibraryFolderManagementController::new(sample_backend());
        ctrl.setup_controls();

        // No selection -> no-op returning Ok(false).
        assert_eq!(ctrl.ban_folder(), Ok(false));
        assert_eq!(ctrl.remove_folder(), Ok(false));
        assert_eq!(ctrl.reload_folder(), Ok(false));

        // Add folders via open panel request.
        let added = ctrl
            .add_folder_with_panel(|req| {
                assert_eq!(req.title, "Add Folder");
                assert!(!req.can_choose_files);
                assert!(req.can_choose_directories);
                assert!(req.allows_multiple_selection);
                OpenPanelResponse::Ok(vec!["file:///Users/alice/My%20Podcasts".to_string()])
            })
            .expect("panel add should succeed");
        assert_eq!(added, 1);

        // Model update notification reloads cache and refreshes buttons.
        ctrl.handle_notification(VLC_LIBRARY_MODEL_LIST_OF_MONITORED_FOLDERS_UPDATED);
        assert_eq!(ctrl.number_of_rows(), 3);
        assert_eq!(ctrl.controls().reload_count, 1);
        assert_eq!(
            ctrl.object_value_for_table_column(FolderTableColumn::Name, 2),
            "My Podcasts"
        );

        // Ban row 0, refresh, and verify button switches to "Unban Folder", then unban.
        ctrl.set_selected_row(0);
        assert_eq!(ctrl.ban_folder(), Ok(true));
        ctrl.handle_notification(VLC_LIBRARY_MODEL_LIST_OF_MONITORED_FOLDERS_UPDATED);
        assert_eq!(ctrl.controls().ban_folder_button.title, "Unban Folder");
        assert_eq!(ctrl.ban_folder(), Ok(true));
        ctrl.handle_notification(VLC_LIBRARY_MODEL_LIST_OF_MONITORED_FOLDERS_UPDATED);
        assert_eq!(ctrl.controls().ban_folder_button.title, "Ban Folder");

        // Reload and remove row 2.
        ctrl.set_selected_row(2);
        assert_eq!(ctrl.reload_folder(), Ok(true));
        assert_eq!(
            ctrl.backend().reload_requests,
            vec!["file:///Users/alice/My%20Podcasts".to_string()]
        );
        assert_eq!(ctrl.remove_folder(), Ok(true));
        ctrl.handle_notification(VLC_LIBRARY_MODEL_LIST_OF_MONITORED_FOLDERS_UPDATED);
        assert_eq!(ctrl.number_of_rows(), 2);
        assert!(!ctrl.controls().remove_folder_button.enabled);
    }

    #[test]
    fn last_path_component_handles_root_and_empty_paths() {
        assert_eq!(last_path_component(""), "");
        assert_eq!(last_path_component("/"), "/");
        assert_eq!(last_path_component("///"), "/");
        assert_eq!(last_path_component("SingleFolder"), "SingleFolder");
        assert_eq!(last_path_component("/a/b/c/"), "c");
    }
}
