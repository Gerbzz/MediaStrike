//! Pure-Rust port of `modules/gui/macosx/windows/addons/VLCAddonsWindowController.h`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2014 VideoLAN and authors
//! Author: Felix Paul Kühne <fkuehne # videolan.org>
//!
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later).

use crate::prelude::*;

/// Addon category selectable in `_typeSwitcher` (`NSPopUpButton`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AddonType {
    #[default]
    All,
    Skin,
    PlaylistParser,
    ServiceDiscovery,
    Interface,
    Extension,
    Unknown(u32),
}

/// Representation of a single addon entry displayed in `_addonsTable`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AddonEntry {
    pub uuid: String,
    pub addon_type: AddonType,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub installed: bool,
    pub installable: bool,
}

impl AddonEntry {
    pub fn new(
        uuid: impl Into<String>,
        addon_type: AddonType,
        name: impl Into<String>,
        author: impl Into<String>,
        version: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            uuid: uuid.into(),
            addon_type,
            name: name.into(),
            author: author.into(),
            version: version.into(),
            description: description.into(),
            installed: false,
            installable: true,
        }
    }
}

/// Action mode of `_installButton` (`NSButton`) based on selection state.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InstallButtonMode {
    #[default]
    Disabled,
    Install,
    Uninstall,
}

/// Pure-Rust state model mirroring `_installButton` (`NSButton`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InstallButtonState {
    pub enabled: bool,
    pub mode: InstallButtonMode,
    pub title: String,
}

/// Pure-Rust state model mirroring `_typeSwitcher` (`NSPopUpButton`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TypeSwitcherState {
    pub selected_type: AddonType,
    pub available_types: Vec<AddonType>,
}

impl Default for TypeSwitcherState {
    fn default() -> Self {
        Self {
            selected_type: AddonType::All,
            available_types: vec![
                AddonType::All,
                AddonType::Skin,
                AddonType::PlaylistParser,
                AddonType::ServiceDiscovery,
                AddonType::Interface,
                AddonType::Extension,
            ],
        }
    }
}

/// Pure-Rust state model mirroring `_addonsTable` (`NSTableView`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AddonsTableState {
    pub entries: Vec<AddonEntry>,
    pub filtered_indices: Vec<usize>,
    pub selected_filtered_row: Option<usize>,
}

impl AddonsTableState {
    pub fn selected_entry(&self) -> Option<&AddonEntry> {
        let row = self.selected_filtered_row?;
        let idx = *self.filtered_indices.get(row)?;
        self.entries.get(idx)
    }

    pub fn selected_entry_mut(&mut self) -> Option<&mut AddonEntry> {
        let row = self.selected_filtered_row?;
        let idx = *self.filtered_indices.get(row)?;
        self.entries.get_mut(idx)
    }

    pub fn visible_count(&self) -> usize {
        self.filtered_indices.len()
    }
}

/// Pure-Rust interface corresponding to the `IBAction` methods declared on
/// `VLCAddonsWindowController` in `VLCAddonsWindowController.h`.
pub trait VlcAddonsWindowActions {
    /// `- (IBAction)switchType:(id)sender;`
    fn switch_type(&mut self, addon_type: AddonType) -> VlcResult<()>;

    /// `- (IBAction)toggleLocalCheckbox:(id)sender;`
    fn toggle_local_checkbox(&mut self, local_only: bool) -> VlcResult<()>;

    /// `- (IBAction)downloadCatalog:(id)sender;`
    fn download_catalog(&mut self) -> VlcResult<()>;

    /// `- (IBAction)installSelection:(id)sender;`
    fn install_selection(&mut self) -> VlcResult<()>;

    /// `- (IBAction)uninstallSelection:(id)sender;`
    fn uninstall_selection(&mut self) -> VlcResult<()>;
}

/// Pure-Rust controller state mirroring `@interface VLCAddonsWindowController : NSWindowController`
/// and all 10 `IBOutlet` fields from `VLCAddonsWindowController.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcAddonsWindowController {
    /// `IBOutlet NSPopUpButton *_typeSwitcher;`
    pub type_switcher: TypeSwitcherState,
    /// `IBOutlet NSButton *_localAddonsOnlyCheckbox;`
    pub local_addons_only_checkbox: bool,
    /// `IBOutlet NSButton *_downloadCatalogButton;` (enabled state)
    pub download_catalog_button_enabled: bool,
    /// `IBOutlet NSTableView *_addonsTable;`
    pub addons_table: AddonsTableState,
    /// `IBOutlet NSProgressIndicator *_spinner;` (animating / visible state)
    pub spinner_animating: bool,
    /// `IBOutlet NSTextField *_name;`
    pub name: String,
    /// `IBOutlet NSTextField *_author;`
    pub author: String,
    /// `IBOutlet NSTextField *_version;`
    pub version: String,
    /// `IBOutlet NSTextView *_description;`
    pub description: String,
    /// `IBOutlet NSButton *_installButton;`
    pub install_button: InstallButtonState,
    /// Tracks whether a catalog download request has been initiated.
    pub catalog_download_requested: bool,
}

impl Default for VlcAddonsWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcAddonsWindowController {
    /// Creates a new `VlcAddonsWindowController` with default outlet states.
    pub fn new() -> Self {
        Self {
            type_switcher: TypeSwitcherState::default(),
            local_addons_only_checkbox: false,
            download_catalog_button_enabled: true,
            addons_table: AddonsTableState::default(),
            spinner_animating: false,
            name: String::new(),
            author: String::new(),
            version: String::new(),
            description: String::new(),
            install_button: InstallButtonState::default(),
            catalog_download_requested: false,
        }
    }

    /// Replaces the addon list in `_addonsTable`, reapplies active filters,
    /// and synchronizes detail outlets.
    pub fn set_addons(&mut self, entries: Vec<AddonEntry>) {
        self.addons_table.entries = entries;
        self.addons_table.selected_filtered_row = None;
        self.rebuild_filtered_rows();
    }

    /// Selects a visible row in `_addonsTable` and updates the detail outlets
    /// (`_name`, `_author`, `_version`, `_description`, `_installButton`).
    pub fn select_row(&mut self, row: Option<usize>) -> VlcResult<()> {
        if let Some(r) = row {
            if r >= self.addons_table.filtered_indices.len() {
                return Err(VlcError::InvalidArg(format!(
                    "row index {r} out of bounds (visible count: {})",
                    self.addons_table.filtered_indices.len()
                )));
            }
        }
        self.addons_table.selected_filtered_row = row;
        self.sync_selection_outlets();
        Ok(())
    }

    /// Marks an active catalog download as completed, updating `_spinner` and
    /// `_downloadCatalogButton`.
    pub fn complete_catalog_download(&mut self, entries: Option<Vec<AddonEntry>>) {
        self.spinner_animating = false;
        self.download_catalog_button_enabled = true;
        self.catalog_download_requested = false;
        if let Some(new_entries) = entries {
            self.set_addons(new_entries);
        }
    }

    /// Recomputes `filtered_indices` from `type_switcher.selected_type` and
    /// `local_addons_only_checkbox`.
    fn rebuild_filtered_rows(&mut self) {
        let selected_type = self.type_switcher.selected_type;
        let local_only = self.local_addons_only_checkbox;

        self.addons_table.filtered_indices = self
            .addons_table
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                let matches_type =
                    selected_type == AddonType::All || entry.addon_type == selected_type;
                let matches_local = !local_only || entry.installed;
                matches_type && matches_local
            })
            .map(|(idx, _)| idx)
            .collect();

        if self.addons_table.filtered_indices.is_empty() {
            self.addons_table.selected_filtered_row = None;
        } else if let Some(row) = self.addons_table.selected_filtered_row {
            if row >= self.addons_table.filtered_indices.len() {
                self.addons_table.selected_filtered_row = Some(0);
            }
        }

        self.sync_selection_outlets();
    }

    /// Synchronizes `_name`, `_author`, `_version`, `_description`, and
    /// `_installButton` to match the current `_addonsTable` selection.
    fn sync_selection_outlets(&mut self) {
        if let Some(entry) = self.addons_table.selected_entry().cloned() {
            self.name = entry.name;
            self.author = entry.author;
            self.version = entry.version;
            self.description = entry.description;
            self.install_button = if entry.installed {
                InstallButtonState {
                    enabled: true,
                    mode: InstallButtonMode::Uninstall,
                    title: "Uninstall".to_string(),
                }
            } else if entry.installable {
                InstallButtonState {
                    enabled: true,
                    mode: InstallButtonMode::Install,
                    title: "Install".to_string(),
                }
            } else {
                InstallButtonState {
                    enabled: false,
                    mode: InstallButtonMode::Disabled,
                    title: "Install".to_string(),
                }
            };
        } else {
            self.name.clear();
            self.author.clear();
            self.version.clear();
            self.description.clear();
            self.install_button = InstallButtonState {
                enabled: false,
                mode: InstallButtonMode::Disabled,
                title: String::new(),
            };
        }
    }
}

impl VlcAddonsWindowActions for VlcAddonsWindowController {
    fn switch_type(&mut self, addon_type: AddonType) -> VlcResult<()> {
        if !self.type_switcher.available_types.contains(&addon_type)
            && !matches!(addon_type, AddonType::Unknown(_))
        {
            return Err(VlcError::InvalidArg("unsupported addon type".to_string()));
        }
        self.type_switcher.selected_type = addon_type;
        self.addons_table.selected_filtered_row = None;
        self.rebuild_filtered_rows();
        Ok(())
    }

    fn toggle_local_checkbox(&mut self, local_only: bool) -> VlcResult<()> {
        self.local_addons_only_checkbox = local_only;
        self.addons_table.selected_filtered_row = None;
        self.rebuild_filtered_rows();
        Ok(())
    }

    fn download_catalog(&mut self) -> VlcResult<()> {
        if self.spinner_animating {
            return Err(VlcError::Generic(
                "catalog download already in progress".to_string(),
            ));
        }
        self.spinner_animating = true;
        self.download_catalog_button_enabled = false;
        self.catalog_download_requested = true;
        Ok(())
    }

    fn install_selection(&mut self) -> VlcResult<()> {
        let entry = self
            .addons_table
            .selected_entry_mut()
            .ok_or_else(|| VlcError::NotFound("no addon selected".to_string()))?;
        if entry.installed {
            return Err(VlcError::Generic("addon is already installed".to_string()));
        }
        if !entry.installable {
            return Err(VlcError::Unsupported(
                "selected addon is not installable".to_string(),
            ));
        }
        entry.installed = true;
        self.sync_selection_outlets();
        Ok(())
    }

    fn uninstall_selection(&mut self) -> VlcResult<()> {
        let entry = self
            .addons_table
            .selected_entry_mut()
            .ok_or_else(|| VlcError::NotFound("no addon selected".to_string()))?;
        if !entry.installed {
            return Err(VlcError::Generic("addon is not installed".to_string()));
        }
        entry.installed = false;
        self.rebuild_filtered_rows();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_addons() -> Vec<AddonEntry> {
        let mut ext = AddonEntry::new(
            "ext-1",
            AddonType::Extension,
            "Subtitle Finder",
            "VideoLAN",
            "1.2.0",
            "Searches online subtitles",
        );
        ext.installed = true;

        let skin = AddonEntry::new(
            "skin-1",
            AddonType::Skin,
            "Dark Minimal",
            "Community",
            "0.9.1",
            "Minimal dark skin",
        );

        vec![ext, skin]
    }

    #[test]
    fn type_and_local_filtering_updates_table_and_outlets() {
        let mut ctrl = VlcAddonsWindowController::new();
        ctrl.set_addons(sample_addons());
        assert_eq!(ctrl.addons_table.visible_count(), 2);

        ctrl.switch_type(AddonType::Skin).unwrap();
        assert_eq!(ctrl.addons_table.visible_count(), 1);
        ctrl.select_row(Some(0)).unwrap();
        assert_eq!(ctrl.name, "Dark Minimal");
        assert_eq!(ctrl.author, "Community");
        assert_eq!(ctrl.version, "0.9.1");
        assert_eq!(ctrl.install_button.mode, InstallButtonMode::Install);

        ctrl.toggle_local_checkbox(true).unwrap();
        assert_eq!(ctrl.addons_table.visible_count(), 0);
        assert!(ctrl.name.is_empty());
        assert_eq!(ctrl.install_button.mode, InstallButtonMode::Disabled);
    }

    #[test]
    fn install_and_uninstall_selection_transitions() {
        let mut ctrl = VlcAddonsWindowController::new();
        ctrl.set_addons(sample_addons());
        ctrl.select_row(Some(1)).unwrap();
        assert_eq!(ctrl.install_button.mode, InstallButtonMode::Install);

        ctrl.install_selection().unwrap();
        assert_eq!(ctrl.install_button.mode, InstallButtonMode::Uninstall);
        assert!(ctrl.install_selection().is_err());

        ctrl.uninstall_selection().unwrap();
        assert_eq!(ctrl.install_button.mode, InstallButtonMode::Install);
        assert!(ctrl.uninstall_selection().is_err());
    }

    #[test]
    fn download_catalog_toggles_spinner_and_button() {
        let mut ctrl = VlcAddonsWindowController::new();
        assert!(ctrl.download_catalog_button_enabled);
        assert!(!ctrl.spinner_animating);

        ctrl.download_catalog().unwrap();
        assert!(!ctrl.download_catalog_button_enabled);
        assert!(ctrl.spinner_animating);
        assert!(ctrl.catalog_download_requested);
        assert!(ctrl.download_catalog().is_err());

        ctrl.complete_catalog_download(Some(sample_addons()));
        assert!(ctrl.download_catalog_button_enabled);
        assert!(!ctrl.spinner_animating);
        assert!(!ctrl.catalog_download_requested);
        assert_eq!(ctrl.addons_table.visible_count(), 2);
    }
}
