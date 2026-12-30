//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/addons/VLCAddonsWindowController.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/windows/addons/VLCAddonsWindowController.m`
//! - Copyright (C) 2014 VideoLAN and authors (Felix Paul Kühne)
//! - License: GPL-2.0-or-later (with `include/vlc_addons.h` under LGPL-2.1-or-later)
//!
//! Implements the macOS Addons Manager window controller state machine, addon
//! catalog/repository lifecycle, filtering by addon type and installation state,
//! table data source/delegate projections, HTML description formatting, and
//! install/uninstall action dispatch in 100% safe pure Rust.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Size in bytes of a binary VLC addon UUID (`ADDON_UUID_SIZE`).
pub const ADDON_UUID_SIZE: usize = 16;

/// String length of a formatted VLC addon UUID (`ADDON_UUID_PSZ_SIZE`).
pub const ADDON_UUID_STR_LEN: usize = ADDON_UUID_SIZE * 2 + 4;

/// Binary 16-byte addon identifier (`addon_uuid_t`).
pub type AddonUuid = [u8; ADDON_UUID_SIZE];

/// Default remote repository URI queried by `_findNewAddons`.
pub const ADDON_REPO_URI: &str = "repo://";

/// Upstream Interface Builder nib name (`initWithWindowNibName:@"AddonManager"`).
pub const WINDOW_NIB_NAME: &str = "AddonManager";

/// Upstream window frame autosave identifier (`setWindowFrameAutosaveName:@"addons"`).
pub const WINDOW_FRAME_AUTOSAVE_NAME: &str = "addons";

/// Tag value representing "All" addon categories in the type switcher popup.
pub const TYPE_FILTER_ALL: i32 = -1;

/// System font size in points applied to the rendered addon description (`11.0`).
pub const DESCRIPTION_FONT_SIZE_PT: f32 = 11.0;

/// Addon category (`addon_type_t` from `include/vlc_addons.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum AddonType {
    #[default]
    Unknown = 0,
    Extension = 1,
    PlaylistParser = 2,
    ServiceDiscovery = 3,
    Skin2 = 4,
    Plugin = 5,
    Interface = 6,
    Meta = 7,
    Other = 8,
}

impl AddonType {
    /// Converts a raw integer tag into an `AddonType`.
    pub const fn from_i32(value: i32) -> Self {
        match value {
            1 => Self::Extension,
            2 => Self::PlaylistParser,
            3 => Self::ServiceDiscovery,
            4 => Self::Skin2,
            5 => Self::Plugin,
            6 => Self::Interface,
            7 => Self::Meta,
            8 => Self::Other,
            _ => Self::Unknown,
        }
    }

    /// Returns the numeric `addon_type_t` value.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Addon installation lifecycle state (`addon_state_t` from `include/vlc_addons.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum AddonState {
    #[default]
    NotInstalled = 0,
    Installing = 1,
    Installed = 2,
    Uninstalling = 3,
}

/// Representation of a single addon row (`VLCAddonListItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AddonListItem {
    pub uuid: AddonUuid,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub installed: bool,
    pub addon_type: AddonType,
}

impl AddonListItem {
    /// Creates a new addon list item.
    pub fn new(
        uuid: AddonUuid,
        name: impl Into<String>,
        author: impl Into<String>,
        version: impl Into<String>,
        description: impl Into<String>,
        installed: bool,
        addon_type: AddonType,
    ) -> Self {
        Self {
            uuid,
            name: name.into(),
            author: author.into(),
            version: version.into(),
            description: description.into(),
            installed,
            addon_type,
        }
    }

    pub fn uuid(&self) -> &AddonUuid {
        &self.uuid
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn author(&self) -> &str {
        &self.author
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn is_installed(&self) -> bool {
        self.installed
    }

    pub fn addon_type(&self) -> AddonType {
        self.addon_type
    }
}

/// Events emitted by an `addons_manager_t` backend to the window controller.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum AddonsManagerEvent {
    AddonFound(AddonListItem),
    DiscoveryEnded,
    AddonChanged(AddonListItem),
}

/// Abstraction over VLC's `addons_manager_t` C API (`addons_manager_LoadCatalog`,
/// `addons_manager_Gather`, `addons_manager_Install`, `addons_manager_Remove`).
pub trait AddonsManagerBackend {
    /// Loads the catalog of locally installed addons (`addons_manager_LoadCatalog`).
    fn load_catalog(&mut self) -> VlcResult<Vec<AddonListItem>>;

    /// Gathers addons from the given repository or package URI (`addons_manager_Gather`).
    fn gather(&mut self, uri: &str) -> VlcResult<Vec<AddonsManagerEvent>>;

    /// Installs the addon identified by `uuid` (`addons_manager_Install`).
    fn install(&mut self, uuid: &AddonUuid) -> VlcResult<Vec<AddonsManagerEvent>>;

    /// Removes the addon identified by `uuid` (`addons_manager_Remove`).
    fn remove(&mut self, uuid: &AddonUuid) -> VlcResult<Vec<AddonsManagerEvent>>;
}

/// Pure-Rust in-memory addons manager backend suitable for headless hosts and tests.
#[derive(Debug, Clone, Default)]
pub struct InMemoryAddonsBackend {
    pub catalog: Vec<AddonListItem>,
    pub remote_repo: Vec<AddonListItem>,
    pub gathered_uris: Vec<String>,
}

impl InMemoryAddonsBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_entries(catalog: Vec<AddonListItem>, remote_repo: Vec<AddonListItem>) -> Self {
        Self {
            catalog,
            remote_repo,
            gathered_uris: Vec::new(),
        }
    }

    fn set_installed_state(&mut self, uuid: &AddonUuid, installed: bool) -> VlcResult<Vec<AddonsManagerEvent>> {
        let mut updated = None;
        for entry in &mut self.catalog {
            if &entry.uuid == uuid {
                entry.installed = installed;
                updated = Some(entry.clone());
                break;
            }
        }
        if updated.is_none() {
            for entry in &mut self.remote_repo {
                if &entry.uuid == uuid {
                    entry.installed = installed;
                    let cloned = entry.clone();
                    if installed {
                        self.catalog.push(cloned.clone());
                    }
                    updated = Some(cloned);
                    break;
                }
            }
        } else if !installed {
            self.catalog.retain(|item| &item.uuid != uuid || !item.installed);
            for entry in &mut self.remote_repo {
                if &entry.uuid == uuid {
                    entry.installed = false;
                }
            }
        }

        match updated {
            Some(entry) => Ok(vec![AddonsManagerEvent::AddonChanged(entry)]),
            None => Err(VlcError::NotFound(format_addon_uuid(uuid))),
        }
    }
}

impl AddonsManagerBackend for InMemoryAddonsBackend {
    fn load_catalog(&mut self) -> VlcResult<Vec<AddonListItem>> {
        Ok(self.catalog.clone())
    }

    fn gather(&mut self, uri: &str) -> VlcResult<Vec<AddonsManagerEvent>> {
        if uri.is_empty() {
            return Err(VlcError::InvalidArg("empty addon gather URI".to_owned()));
        }
        self.gathered_uris.push(uri.to_owned());

        let mut events: Vec<AddonsManagerEvent> = self
            .remote_repo
            .iter()
            .cloned()
            .map(AddonsManagerEvent::AddonFound)
            .collect();
        events.push(AddonsManagerEvent::DiscoveryEnded);
        Ok(events)
    }

    fn install(&mut self, uuid: &AddonUuid) -> VlcResult<Vec<AddonsManagerEvent>> {
        self.set_installed_state(uuid, true)
    }

    fn remove(&mut self, uuid: &AddonUuid) -> VlcResult<Vec<AddonsManagerEvent>> {
        self.set_installed_state(uuid, false)
    }
}

/// Entry in the category popup (`_typeSwitcher`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TypeSwitcherItem {
    pub title: String,
    pub tag: i32,
}

/// Action bound to `_installButton`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum InstallButtonAction {
    Install,
    Uninstall,
}

/// State of `_installButton`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InstallButtonState {
    pub hidden: bool,
    pub enabled: bool,
    pub title: String,
    pub action: InstallButtonAction,
}

impl Default for InstallButtonState {
    fn default() -> Self {
        Self {
            hidden: true,
            enabled: true,
            title: "Install".to_owned(),
            action: InstallButtonAction::Install,
        }
    }
}

/// Detail pane text outlets (`_name`, `_author`, `_version`, `_description`).
#[derive(Debug, Clone, PartialEq)]
pub struct AddonDetailsView {
    pub name: String,
    pub author: String,
    pub version: String,
    pub description_plain: String,
    pub description_html: String,
    pub font_size_pt: f32,
}

impl Default for AddonDetailsView {
    fn default() -> Self {
        Self {
            name: String::new(),
            author: String::new(),
            version: String::new(),
            description_plain: String::new(),
            description_html: String::new(),
            font_size_pt: DESCRIPTION_FONT_SIZE_PT,
        }
    }
}

/// Observable UI state mirroring the Cocoa IBOutlets of `VLCAddonsWindowController`.
#[derive(Debug, Clone, PartialEq)]
pub struct AddonsWindowUiState {
    pub window_nib_name: String,
    pub window_frame_autosave_name: String,
    pub window_title: String,
    pub type_switcher_items: Vec<TypeSwitcherItem>,
    pub selected_type_index: usize,
    pub local_addons_only_title: String,
    pub local_addons_only: bool,
    pub local_addons_only_hidden: bool,
    pub download_catalog_title: String,
    pub download_catalog_hidden: bool,
    pub spinner_animating: bool,
    pub spinner_uses_threaded_animation: bool,
    pub table_column_headers: BTreeMap<String, String>,
    pub selected_row: Option<usize>,
    pub details: AddonDetailsView,
    pub install_button: InstallButtonState,
    pub table_reload_count: u64,
    pub selection_notification_count: u64,
}

impl Default for AddonsWindowUiState {
    fn default() -> Self {
        Self {
            window_nib_name: WINDOW_NIB_NAME.to_owned(),
            window_frame_autosave_name: WINDOW_FRAME_AUTOSAVE_NAME.to_owned(),
            window_title: String::new(),
            type_switcher_items: Vec::new(),
            selected_type_index: 0,
            local_addons_only_title: String::new(),
            local_addons_only: false,
            local_addons_only_hidden: true,
            download_catalog_title: String::new(),
            download_catalog_hidden: false,
            spinner_animating: false,
            spinner_uses_threaded_animation: false,
            table_column_headers: BTreeMap::new(),
            selected_row: None,
            details: AddonDetailsView::default(),
            install_button: InstallButtonState::default(),
            table_reload_count: 0,
            selection_notification_count: 0,
        }
    }
}

/// Controller for the macOS Addons Manager window (`VLCAddonsWindowController`).
pub struct AddonsWindowController {
    manager: Option<Box<dyn AddonsManagerBackend>>,
    addons: Vec<AddonListItem>,
    displayed_addons: Vec<AddonListItem>,
    should_refresh_sidebar_on_addon_change: bool,
    ui: AddonsWindowUiState,
}

impl Default for AddonsWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl AddonsWindowController {
    /// Initializes a controller without an active manager until `window_did_load`
    /// (mirrors `- (id)init`).
    pub fn new() -> Self {
        Self {
            manager: None,
            addons: Vec::new(),
            displayed_addons: Vec::new(),
            should_refresh_sidebar_on_addon_change: false,
            ui: AddonsWindowUiState::default(),
        }
    }

    /// Initializes a controller with a preconfigured backend.
    pub fn with_backend(backend: Box<dyn AddonsManagerBackend>) -> Self {
        let mut ctrl = Self::new();
        ctrl.manager = Some(backend);
        ctrl
    }

    /// Populates UI controls, initializes the manager if missing, and loads
    /// locally installed addons (mirrors `- (void)windowDidLoad`).
    pub fn window_did_load(&mut self) -> VlcResult<()> {
        self.ui.type_switcher_items.clear();
        self.ui.type_switcher_items.push(TypeSwitcherItem {
            title: "All".to_owned(),
            tag: TYPE_FILTER_ALL,
        });
        // Note: no skins on OS X so far (`ADDON_SKIN2` omitted intentionally).
        self.ui.type_switcher_items.push(TypeSwitcherItem {
            title: "Playlist parsers".to_owned(),
            tag: AddonType::PlaylistParser.as_i32(),
        });
        self.ui.type_switcher_items.push(TypeSwitcherItem {
            title: "Service Discovery".to_owned(),
            tag: AddonType::ServiceDiscovery.as_i32(),
        });
        self.ui.type_switcher_items.push(TypeSwitcherItem {
            title: "Interfaces".to_owned(),
            tag: AddonType::Interface.as_i32(),
        });
        self.ui.type_switcher_items.push(TypeSwitcherItem {
            title: "Art and meta fetchers".to_owned(),
            tag: AddonType::Meta.as_i32(),
        });
        self.ui.type_switcher_items.push(TypeSwitcherItem {
            title: "Extensions".to_owned(),
            tag: AddonType::Extension.as_i32(),
        });
        self.ui.selected_type_index = 0;

        self.ui.local_addons_only_title = "Show Installed Only".to_owned();
        self.ui.local_addons_only = false;
        self.ui.download_catalog_title = "Find more addons online".to_owned();
        self.ui.spinner_uses_threaded_animation = true;

        self.update_install_button(false);
        self.ui.install_button.hidden = true;

        self.clear_details();
        self.ui.window_title = "Addons Manager".to_owned();

        self.ui.table_column_headers.insert("installed".to_owned(), "Installed".to_owned());
        self.ui.table_column_headers.insert("name".to_owned(), "Name".to_owned());
        self.ui.table_column_headers.insert("author".to_owned(), "Author".to_owned());
        self.ui.table_column_headers.insert("type".to_owned(), "Type".to_owned());

        if self.manager.is_none() {
            self.manager = Some(Box::new(InMemoryAddonsBackend::new()));
        }

        self.find_installed()
    }

    /// Switches the active category filter and refreshes the displayed table
    /// (mirrors `- (IBAction)switchType:(id)sender`).
    pub fn switch_type(&mut self, index: usize) {
        if index < self.ui.type_switcher_items.len() {
            self.ui.selected_type_index = index;
            self.refactor_data_model();
        }
    }

    /// Toggles the "Show Installed Only" filter and refreshes the displayed table
    /// (mirrors `- (IBAction)toggleLocalCheckbox:(id)sender`).
    pub fn toggle_local_checkbox(&mut self, installed_only: bool) {
        self.ui.local_addons_only = installed_only;
        self.refactor_data_model();
    }

    /// Starts remote catalog discovery, hides the download button, and reveals
    /// the local-only checkbox (mirrors `- (IBAction)downloadCatalog:(id)sender`).
    pub fn download_catalog(&mut self) -> VlcResult<()> {
        self.find_new_addons()?;
        self.ui.download_catalog_hidden = true;
        self.ui.local_addons_only_hidden = false;
        Ok(())
    }

    /// Installs the currently selected addon in `_addonsTable`
    /// (mirrors `- (IBAction)installSelection:(id)sender`).
    pub fn install_selection(&mut self) -> VlcResult<()> {
        let Some(row) = self.ui.selected_row else {
            return Ok(());
        };
        let Some(current_addon) = self.displayed_addons.get(row).cloned() else {
            return Ok(());
        };

        self.install_addon_with_id(current_addon.uuid, current_addon.addon_type)?;
        self.ui.install_button.enabled = false;
        Ok(())
    }

    /// Uninstalls the currently selected addon in `_addonsTable`
    /// (mirrors `- (IBAction)uninstallSelection:(id)sender`).
    pub fn uninstall_selection(&mut self) -> VlcResult<()> {
        let Some(row) = self.ui.selected_row else {
            return Ok(());
        };
        let Some(current_addon) = self.displayed_addons.get(row).cloned() else {
            return Ok(());
        };

        self.remove_addon_with_id(current_addon.uuid, current_addon.addon_type)?;
        self.ui.install_button.enabled = false;
        Ok(())
    }

    /// Updates `_installButton` visibility, title, and bound action
    /// (mirrors `- (void)updateInstallButton:(BOOL)b_is_installed`).
    pub fn update_install_button(&mut self, is_installed: bool) {
        self.ui.install_button.hidden = false;
        self.ui.install_button.enabled = true;
        if is_installed {
            self.ui.install_button.title = "Uninstall".to_owned();
            self.ui.install_button.action = InstallButtonAction::Uninstall;
        } else {
            self.ui.install_button.title = "Install".to_owned();
            self.ui.install_button.action = InstallButtonAction::Install;
        }
    }

    /// Returns the number of rows currently visible in the table
    /// (mirrors `- (NSInteger)numberOfRowsInTableView:(NSTableView *)aTableView`).
    pub fn number_of_rows_in_table_view(&self) -> usize {
        self.displayed_addons.len()
    }

    /// Updates the detail pane and install button for a newly selected row
    /// (mirrors `- (void)tableViewSelectionDidChange:(NSNotification *)aNotification`).
    pub fn table_view_selection_did_change(&mut self, selected_row: Option<usize>) {
        self.ui.selected_row = selected_row;

        let Some(row) = selected_row.filter(|&idx| idx < self.displayed_addons.len()) else {
            self.clear_details();
            self.ui.install_button.hidden = true;
            return;
        };

        let item = &self.displayed_addons[row];
        let description_html = format_html_description(&item.description);
        self.ui.details = AddonDetailsView {
            name: item.name.clone(),
            author: item.author.clone(),
            version: item.version.clone(),
            description_plain: item.description.clone(),
            description_html,
            font_size_pt: DESCRIPTION_FONT_SIZE_PT,
        };
        self.update_install_button(item.installed);
    }

    /// Returns the cell display string for a column identifier and row index
    /// (mirrors `- (id)tableView:objectValueForTableColumn:row:`).
    pub fn table_view_object_value(&self, column_identifier: &str, row_index: usize) -> &str {
        let Some(item) = self.displayed_addons.get(row_index) else {
            return "";
        };

        match column_identifier {
            "installed" => {
                if item.installed {
                    "✔"
                } else {
                    "✘"
                }
            }
            "name" => &item.name,
            _ => "",
        }
    }

    /// Adds a discovered addon entry, filtering out `ADDON_SKIN2`
    /// (mirrors `- (void)addAddon:(VLCAddonListItem *)entry`).
    pub fn add_addon(&mut self, entry: AddonListItem) {
        // No skin support on OS X so far.
        if entry.addon_type != AddonType::Skin2 {
            if let Some(existing) = self.addons.iter_mut().find(|item| item.uuid == entry.uuid) {
                *existing = entry;
            } else {
                self.addons.push(entry);
            }
        }
    }

    /// Handles completion of remote addon discovery
    /// (mirrors `- (void)discoveryEnded`).
    pub fn discovery_ended(&mut self) {
        self.refactor_data_model();
        self.ui.spinner_animating = false;
    }

    /// Handles an updated addon entry from the manager
    /// (mirrors `- (void)addonChanged:(VLCAddonListItem *)entry`).
    pub fn addon_changed(&mut self, entry: AddonListItem) {
        if let Some(existing) = self.addons.iter_mut().find(|item| item.uuid == entry.uuid) {
            *existing = entry;
        } else if entry.addon_type != AddonType::Skin2 {
            self.addons.push(entry);
        }
        self.refactor_data_model();
    }

    /// Rebuilds `_displayedAddons` from `_addons` using the active type tag and
    /// installed-only toggle (mirrors `- (void)_refactorDataModel`).
    pub fn refactor_data_model(&mut self) {
        let installed_only = self.ui.local_addons_only;
        let selected_tag = self
            .ui
            .type_switcher_items
            .get(self.ui.selected_type_index)
            .map(|item| item.tag)
            .unwrap_or(TYPE_FILTER_ALL);

        let mut filtered = Vec::with_capacity(self.addons.len());
        for item in &self.addons {
            let type_matches =
                selected_tag == TYPE_FILTER_ALL || item.addon_type.as_i32() == selected_tag;
            let install_matches = !installed_only || item.installed;
            if type_matches && install_matches {
                filtered.push(item.clone());
            }
        }

        self.displayed_addons = filtered;
        self.ui.table_reload_count = self.ui.table_reload_count.saturating_add(1);
        self.ui.selection_notification_count =
            self.ui.selection_notification_count.saturating_add(1);
        self.table_view_selection_did_change(self.ui.selected_row);
    }

    /// Starts discovering addons from `"repo://"` (mirrors `- (void)_findNewAddons`).
    pub fn find_new_addons(&mut self) -> VlcResult<()> {
        self.ui.spinner_animating = true;
        let Some(manager) = self.manager.as_mut() else {
            return Err(VlcError::NoObj);
        };
        let events = manager.gather(ADDON_REPO_URI)?;
        self.process_manager_events(events);
        Ok(())
    }

    /// Discovers a specific addon package URI (mirrors `- (void)_findDesignatedAddon:`).
    pub fn find_designated_addon(&mut self, uri: &str) -> VlcResult<()> {
        let Some(manager) = self.manager.as_mut() else {
            return Err(VlcError::NoObj);
        };
        let events = manager.gather(uri)?;
        self.process_manager_events(events);
        Ok(())
    }

    /// Loads locally installed addons from the catalog and refreshes the table
    /// (mirrors `- (void)_findInstalled`).
    pub fn find_installed(&mut self) -> VlcResult<()> {
        let Some(manager) = self.manager.as_mut() else {
            return Err(VlcError::NoObj);
        };
        let entries = manager.load_catalog()?;
        for entry in entries {
            self.add_addon(entry);
        }
        self.refactor_data_model();
        Ok(())
    }

    /// Installs an addon by UUID (mirrors `- (void)_installAddonWithID:type:`).
    pub fn install_addon_with_id(&mut self, uuid: AddonUuid, addon_type: AddonType) -> VlcResult<()> {
        if addon_type == AddonType::ServiceDiscovery {
            self.should_refresh_sidebar_on_addon_change = true;
        }
        let Some(manager) = self.manager.as_mut() else {
            return Err(VlcError::NoObj);
        };
        let events = manager.install(&uuid)?;
        self.process_manager_events(events);
        Ok(())
    }

    /// Removes an addon by UUID (mirrors `- (void)_removeAddonWithID:type:`).
    pub fn remove_addon_with_id(&mut self, uuid: AddonUuid, addon_type: AddonType) -> VlcResult<()> {
        if addon_type == AddonType::ServiceDiscovery {
            self.should_refresh_sidebar_on_addon_change = true;
        }
        let Some(manager) = self.manager.as_mut() else {
            return Err(VlcError::NoObj);
        };
        let events = manager.remove(&uuid)?;
        self.process_manager_events(events);
        Ok(())
    }

    /// Maps an `addon_type_t` integer to its localized display string
    /// (mirrors `- (NSString *)_getAddonType:(int)i_type`).
    pub const fn addon_type_label(addon_type: AddonType) -> &'static str {
        match addon_type {
            AddonType::Skin2 => "Skins",
            AddonType::PlaylistParser => "Playlist parsers",
            AddonType::ServiceDiscovery => "Service Discovery",
            AddonType::Extension => "Extensions",
            _ => "Unknown",
        }
    }

    /// Read-only access to the full addon list (`_addons`).
    pub fn addons(&self) -> &[AddonListItem] {
        &self.addons
    }

    /// Read-only access to the filtered addon list (`_displayedAddons`).
    pub fn displayed_addons(&self) -> &[AddonListItem] {
        &self.displayed_addons
    }

    /// Read-only access to the UI outlet state.
    pub fn ui(&self) -> &AddonsWindowUiState {
        &self.ui
    }

    /// Whether sidebar refresh was flagged by a service-discovery install/remove.
    pub fn should_refresh_sidebar_on_addon_change(&self) -> bool {
        self.should_refresh_sidebar_on_addon_change
    }

    fn process_manager_events(&mut self, events: Vec<AddonsManagerEvent>) {
        for event in events {
            match event {
                AddonsManagerEvent::AddonFound(entry) => self.add_addon(entry),
                AddonsManagerEvent::DiscoveryEnded => self.discovery_ended(),
                AddonsManagerEvent::AddonChanged(entry) => self.addon_changed(entry),
            }
        }
    }

    fn clear_details(&mut self) {
        self.ui.details.name.clear();
        self.ui.details.author.clear();
        self.ui.details.version.clear();
        self.ui.details.description_plain.clear();
        self.ui.details.description_html.clear();
    }
}

/// Wraps an addon description in the system-font CSS header and converts `\n` to `<br />`,
/// matching `tableViewSelectionDidChange:` in `VLCAddonsWindowController.m`.
pub fn format_html_description(raw_description: &str) -> String {
    let html_prefix = "<style>body{ font-family: -apple-system-body, -apple-system, HelveticaNeue, Arial, sans-serif; }</style>";
    let mut out = String::with_capacity(html_prefix.len() + raw_description.len());
    out.push_str(html_prefix);
    out.push_str(&raw_description.replace('\n', "<br />"));
    out
}

/// Parses a hyphenated 36-character UUID string into a 16-byte `AddonUuid`
/// (pure-Rust equivalent of `addons_uuid_read`).
pub fn parse_addon_uuid(text: &str) -> Option<AddonUuid> {
    let bytes = text.as_bytes();
    if bytes.len() < ADDON_UUID_STR_LEN {
        return None;
    }

    let mut uuid = [0u8; ADDON_UUID_SIZE];
    let mut i = 0usize;
    let mut j = 0usize;

    while i < ADDON_UUID_STR_LEN && j < ADDON_UUID_SIZE {
        if bytes[i] == b'-' {
            i += 1;
            continue;
        }
        if i + 1 >= bytes.len() {
            return None;
        }
        let hex_pair = std::str::from_utf8(&bytes[i..i + 2]).ok()?;
        uuid[j] = u8::from_str_radix(hex_pair, 16).ok()?;
        j += 1;
        i += 2;
    }

    if j == ADDON_UUID_SIZE {
        Some(uuid)
    } else {
        None
    }
}

/// Formats a 16-byte `AddonUuid` using the exact dash offsets from `addons_uuid_to_psz`
/// (`i == 4 || i == 7 || i == 9 || i == 11`).
pub fn format_addon_uuid(uuid: &AddonUuid) -> String {
    let mut out = String::with_capacity(ADDON_UUID_STR_LEN);
    for (i, byte) in uuid.iter().enumerate() {
        if i == 4 || i == 7 || i == 9 || i == 11 {
            out.push('-');
        }
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_uuid(seed: u8) -> AddonUuid {
        [
            seed, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
        ]
    }

    #[test]
    fn window_did_load_initializes_controls_and_excludes_skins() {
        let catalog = vec![
            AddonListItem::new(
                sample_uuid(1),
                "Subtitle Finder",
                "VideoLAN",
                "1.0",
                "Line 1\nLine 2",
                true,
                AddonType::Extension,
            ),
            AddonListItem::new(
                sample_uuid(2),
                "Dark Skin",
                "SkinAuthor",
                "2.0",
                "Skin",
                true,
                AddonType::Skin2,
            ),
        ];
        let backend = InMemoryAddonsBackend::with_entries(catalog, Vec::new());
        let mut controller = AddonsWindowController::with_backend(Box::new(backend));

        controller.window_did_load().expect("window_did_load should succeed");

        assert_eq!(controller.ui().window_title, "Addons Manager");
        assert_eq!(controller.ui().type_switcher_items.len(), 6);
        assert_eq!(controller.ui().type_switcher_items[0].tag, TYPE_FILTER_ALL);
        assert!(controller.ui().install_button.hidden);
        assert_eq!(controller.number_of_rows_in_table_view(), 1);
        assert_eq!(controller.table_view_object_value("installed", 0), "✔");
        assert_eq!(controller.table_view_object_value("name", 0), "Subtitle Finder");
        assert_eq!(controller.table_view_object_value("author", 0), "");
    }

    #[test]
    fn filtering_selection_and_install_uninstall_lifecycle() {
        let sd_uuid = sample_uuid(0xAA);
        let meta_uuid = sample_uuid(0xBB);
        let remote = vec![
            AddonListItem::new(
                sd_uuid,
                "Podcast Discovery",
                "Alice",
                "0.9",
                "Discover feeds\nautomatically",
                false,
                AddonType::ServiceDiscovery,
            ),
            AddonListItem::new(
                meta_uuid,
                "Cover Art Fetcher",
                "Bob",
                "1.2",
                "Fetches album art",
                true,
                AddonType::Meta,
            ),
        ];
        let backend = InMemoryAddonsBackend::with_entries(Vec::new(), remote);
        let mut controller = AddonsWindowController::with_backend(Box::new(backend));
        controller.window_did_load().unwrap();

        controller.download_catalog().unwrap();
        assert!(controller.ui().download_catalog_hidden);
        assert!(!controller.ui().local_addons_only_hidden);
        assert!(!controller.ui().spinner_animating);
        assert_eq!(controller.number_of_rows_in_table_view(), 2);

        // Select row 0 (ServiceDiscovery, not installed)
        controller.table_view_selection_did_change(Some(0));
        assert_eq!(controller.ui().details.name, "Podcast Discovery");
        assert!(controller.ui().details.description_html.contains("Discover feeds<br />automatically"));
        assert_eq!(controller.ui().install_button.title, "Install");
        assert_eq!(controller.ui().install_button.action, InstallButtonAction::Install);

        // Install selected service discovery addon -> flags sidebar refresh
        controller.install_selection().unwrap();
        assert!(controller.should_refresh_sidebar_on_addon_change());
        assert!(!controller.ui().install_button.enabled);
        assert_eq!(controller.table_view_object_value("installed", 0), "✔");

        // Filter to Meta only (index 4 in switcher)
        controller.switch_type(4);
        assert_eq!(controller.number_of_rows_in_table_view(), 1);
        assert_eq!(controller.table_view_object_value("name", 0), "Cover Art Fetcher");

        // Toggle installed-only and uninstall Cover Art Fetcher
        controller.toggle_local_checkbox(true);
        assert_eq!(controller.number_of_rows_in_table_view(), 1);
        controller.table_view_selection_did_change(Some(0));
        controller.uninstall_selection().unwrap();
        assert_eq!(controller.number_of_rows_in_table_view(), 0);
        assert!(controller.ui().install_button.hidden);
    }

    #[test]
    fn addon_type_labels_and_uuid_roundtrip() {
        assert_eq!(
            AddonsWindowController::addon_type_label(AddonType::Skin2),
            "Skins"
        );
        assert_eq!(
            AddonsWindowController::addon_type_label(AddonType::PlaylistParser),
            "Playlist parsers"
        );
        assert_eq!(
            AddonsWindowController::addon_type_label(AddonType::ServiceDiscovery),
            "Service Discovery"
        );
        assert_eq!(
            AddonsWindowController::addon_type_label(AddonType::Extension),
            "Extensions"
        );
        assert_eq!(
            AddonsWindowController::addon_type_label(AddonType::Meta),
            "Unknown"
        );

        let uuid = sample_uuid(0x42);
        let formatted = format_addon_uuid(&uuid);
        assert_eq!(formatted.len(), ADDON_UUID_STR_LEN);
        assert_eq!(parse_addon_uuid(&formatted), Some(uuid));
        assert_eq!(parse_addon_uuid("too-short"), None);
    }
}
