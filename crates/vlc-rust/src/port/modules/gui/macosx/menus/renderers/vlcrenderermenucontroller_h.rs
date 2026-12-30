//! Pure-Rust port of `modules/gui/macosx/menus/renderers/VLCRendererMenuController.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/menus/renderers/VLCRendererMenuController.h`
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - Author: Marvin Scholz <epirat07 at gmail dot com>
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (GPL-2.0-or-later; compatible with upstream VLC LGPL-2.1-or-later
//!   / GPL-2.0-or-later licensing).

use crate::prelude::*;

/// Renderer capability flag indicating audio playback support (`VLC_RENDERER_CAN_AUDIO`).
pub const VLC_RENDERER_CAN_AUDIO: u32 = 1 << 0;

/// Renderer capability flag indicating video playback support (`VLC_RENDERER_CAN_VIDEO`).
pub const VLC_RENDERER_CAN_VIDEO: u32 = 1 << 1;

/// Selection state of a macOS menu item (`NSControlStateValue`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MenuControlState {
    #[default]
    Off,
    On,
    Mixed,
}

/// Representation of a discovered renderer item (`VLCRendererItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcRendererItem {
    pub name: String,
    pub identifier: String,
    pub renderer_type: String,
    pub user_readable_type: String,
    pub icon_uri: String,
    pub capability_flags: u32,
}

impl VlcRendererItem {
    /// Creates a validated renderer item descriptor.
    pub fn new(
        name: impl Into<String>,
        identifier: impl Into<String>,
        renderer_type: impl Into<String>,
        user_readable_type: impl Into<String>,
        icon_uri: impl Into<String>,
        capability_flags: u32,
    ) -> VlcResult<Self> {
        let name = name.into();
        let identifier = identifier.into();
        if name.trim().is_empty() {
            return Err(VlcError::InvalidArg("renderer name must not be empty".to_owned()));
        }
        if identifier.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer identifier must not be empty".to_owned(),
            ));
        }
        Ok(Self {
            name,
            identifier,
            renderer_type: renderer_type.into(),
            user_readable_type: user_readable_type.into(),
            icon_uri: icon_uri.into(),
            capability_flags,
        })
    }

    /// Returns `true` if the renderer supports audio output.
    pub const fn can_audio(&self) -> bool {
        (self.capability_flags & VLC_RENDERER_CAN_AUDIO) != 0
    }

    /// Returns `true` if the renderer supports video output.
    pub const fn can_video(&self) -> bool {
        (self.capability_flags & VLC_RENDERER_CAN_VIDEO) != 0
    }

    /// Formats the menu title combining the renderer name and user-readable type.
    pub fn formatted_title(&self) -> String {
        if self.user_readable_type.is_empty() {
            self.name.clone()
        } else {
            format!("{} {}", self.name, self.user_readable_type)
        }
    }
}

/// Metadata and lifecycle state for a renderer discovery source (`VLCRendererDiscovery`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcRendererDiscoveryInfo {
    pub name: String,
    pub long_name: String,
    pub discovery_started: bool,
}

impl VlcRendererDiscoveryInfo {
    /// Creates a new stopped renderer discovery descriptor.
    pub fn new(name: impl Into<String>, long_name: impl Into<String>) -> VlcResult<Self> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer discovery name must not be empty".to_owned(),
            ));
        }
        Ok(Self {
            name,
            long_name: long_name.into(),
            discovery_started: false,
        })
    }

    /// Marks the discovery module as started.
    pub fn start_discovery(&mut self) -> bool {
        self.discovery_started = true;
        true
    }

    /// Marks the discovery module as stopped.
    pub fn stop_discovery(&mut self) {
        self.discovery_started = false;
    }
}

/// Pure-Rust representation of an `NSMenuItem` entry managed by the renderer controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RendererMenuItem {
    pub id: u64,
    pub title: String,
    pub enabled: bool,
    pub state: MenuControlState,
    pub represented_renderer: Option<VlcRendererItem>,
}

impl RendererMenuItem {
    /// Creates a new menu item with the given identifier and title.
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            enabled: true,
            state: MenuControlState::Off,
            represented_renderer: None,
        }
    }
}

/// Pure-Rust representation of an `NSMenu` containing renderer menu items.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RendererMenu {
    items: Vec<RendererMenuItem>,
    next_id: u64,
}

impl RendererMenu {
    /// Creates an empty renderer menu.
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            next_id: 1,
        }
    }

    /// Allocates a unique item ID and appends a new menu item.
    pub fn add_item(
        &mut self,
        title: impl Into<String>,
        represented_renderer: Option<VlcRendererItem>,
    ) -> u64 {
        let id = self.allocate_id();
        let mut item = RendererMenuItem::new(id, title);
        item.represented_renderer = represented_renderer;
        self.items.push(item);
        id
    }

    /// Allocates a unique item ID and inserts a new menu item at `index` (clamped to `len()`).
    pub fn insert_item(
        &mut self,
        index: usize,
        title: impl Into<String>,
        represented_renderer: Option<VlcRendererItem>,
    ) -> u64 {
        let id = self.allocate_id();
        let mut item = RendererMenuItem::new(id, title);
        item.represented_renderer = represented_renderer;
        let clamped = index.min(self.items.len());
        self.items.insert(clamped, item);
        id
    }

    /// Removes the menu item with the specified ID, returning it if present.
    pub fn remove_item_by_id(&mut self, id: u64) -> Option<RendererMenuItem> {
        let pos = self.items.iter().position(|item| item.id == id)?;
        Some(self.items.remove(pos))
    }

    /// Returns the index of the menu item with the given ID.
    pub fn index_of_id(&self, id: u64) -> Option<usize> {
        self.items.iter().position(|item| item.id == id)
    }

    /// Returns the index of the menu item representing the given renderer identifier.
    pub fn index_of_renderer_identifier(&self, identifier: &str) -> Option<usize> {
        self.items.iter().position(|item| {
            item.represented_renderer
                .as_ref()
                .is_some_and(|r| r.identifier == identifier)
        })
    }

    /// Returns an immutable reference to a menu item by ID.
    pub fn item(&self, id: u64) -> Option<&RendererMenuItem> {
        self.items.iter().find(|item| item.id == id)
    }

    /// Returns a mutable reference to a menu item by ID.
    pub fn item_mut(&mut self, id: u64) -> Option<&mut RendererMenuItem> {
        self.items.iter_mut().find(|item| item.id == id)
    }

    /// Returns a slice of all menu items in menu order.
    pub fn items(&self) -> &[RendererMenuItem] {
        &self.items
    }

    fn allocate_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }
}

/// Delegate protocol (`VLCRendererDiscoveryDelegate`) receiving renderer add/remove events.
pub trait VlcRendererDiscoveryDelegate {
    /// Invoked when a `VlcRendererItem` is discovered (`addedRendererItem:from:`).
    fn added_renderer_item(
        &mut self,
        item: VlcRendererItem,
        sender: &VlcRendererDiscoveryInfo,
    ) -> VlcResult<()>;

    /// Invoked when a `VlcRendererItem` disappears (`removedRendererItem:from:`).
    fn removed_renderer_item(
        &mut self,
        item: &VlcRendererItem,
        sender: &VlcRendererDiscoveryInfo,
    ) -> VlcResult<()>;
}

/// Controller class for the renderer selection menu (`VLCRendererMenuController`).
///
/// Mirrors the public properties and methods declared in
/// `VLCRendererMenuController.h` (`rendererMenu`, `rendererMenuItem`,
/// `rendererNoneItem`, `rendererItems`, `startRendererDiscoveries`,
/// `stopRendererDiscoveries`, `updateRendererMenuItemEnablement`,
/// `selectRenderer:`) as well as conformance to `VLCRendererDiscoveryDelegate`.
#[derive(Debug, Clone)]
pub struct VlcRendererMenuController {
    renderer_menu: RendererMenu,
    renderer_menu_item: Option<RendererMenuItem>,
    renderer_none_item_id: Option<u64>,
    selected_item_id: Option<u64>,
    renderer_items: Vec<VlcRendererItem>,
    discoveries: Vec<VlcRendererDiscoveryInfo>,
    is_discovery_enabled: bool,
    active_player_renderer: Option<VlcRendererItem>,
}

impl Default for VlcRendererMenuController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcRendererMenuController {
    /// Creates a new `VlcRendererMenuController` with an empty renderer list and disabled discovery.
    pub fn new() -> Self {
        Self {
            renderer_menu: RendererMenu::new(),
            renderer_menu_item: None,
            renderer_none_item_id: None,
            selected_item_id: None,
            renderer_items: Vec::new(),
            discoveries: Vec::new(),
            is_discovery_enabled: false,
            active_player_renderer: None,
        }
    }

    /// Returns a reference to `@property rendererMenu`.
    pub fn renderer_menu(&self) -> &RendererMenu {
        &self.renderer_menu
    }

    /// Returns a mutable reference to `@property rendererMenu`.
    pub fn renderer_menu_mut(&mut self) -> &mut RendererMenu {
        &mut self.renderer_menu
    }

    /// Replaces `@property rendererMenu` and resets item references if needed.
    pub fn set_renderer_menu(&mut self, menu: RendererMenu) {
        self.renderer_menu = menu;
        if let Some(none_id) = self.renderer_none_item_id {
            if self.renderer_menu.item(none_id).is_none() {
                self.renderer_none_item_id = None;
            }
        }
        if let Some(sel_id) = self.selected_item_id {
            if self.renderer_menu.item(sel_id).is_none() {
                self.selected_item_id = self.renderer_none_item_id;
            }
        }
    }

    /// Returns `@property rendererMenuItem`.
    pub fn renderer_menu_item(&self) -> Option<&RendererMenuItem> {
        self.renderer_menu_item.as_ref()
    }

    /// Sets `@property rendererMenuItem` and refreshes its enablement state.
    pub fn set_renderer_menu_item(&mut self, item: Option<RendererMenuItem>) {
        self.renderer_menu_item = item;
        self.update_renderer_menu_item_enablement();
    }

    /// Returns `@property rendererNoneItem`.
    pub fn renderer_none_item(&self) -> Option<&RendererMenuItem> {
        self.renderer_none_item_id
            .and_then(|id| self.renderer_menu.item(id))
    }

    /// Sets `@property rendererNoneItem` to an item ID existing in `rendererMenu`.
    ///
    /// If no item is currently selected, the "None" item becomes the initial
    /// selected item (matching `awakeFromNib` in `VLCRendererMenuController.m`).
    pub fn set_renderer_none_item(&mut self, item_id: Option<u64>) -> VlcResult<()> {
        if let Some(id) = item_id {
            if self.renderer_menu.item(id).is_none() {
                return Err(VlcError::NotFound(format!(
                    "rendererNoneItem id {id} not present in rendererMenu"
                )));
            }
            if self.selected_item_id.is_none() {
                self.selected_item_id = Some(id);
                if let Some(item) = self.renderer_menu.item_mut(id) {
                    item.state = MenuControlState::On;
                }
            }
        }
        self.renderer_none_item_id = item_id;
        Ok(())
    }

    /// Returns `@property (readonly) rendererItems`.
    pub fn renderer_items(&self) -> &[VlcRendererItem] {
        &self.renderer_items
    }

    /// Returns whether renderer discoveries are currently enabled.
    pub const fn is_discovery_enabled(&self) -> bool {
        self.is_discovery_enabled
    }

    /// Returns the currently selected menu item ID, if any.
    pub const fn selected_item_id(&self) -> Option<u64> {
        self.selected_item_id
    }

    /// Returns the renderer currently bound to the player controller, or `None` for local playback.
    pub fn active_player_renderer(&self) -> Option<&VlcRendererItem> {
        self.active_player_renderer.as_ref()
    }

    /// Registers a renderer discovery backend module with the controller.
    pub fn register_discovery(
        &mut self,
        name: impl Into<String>,
        long_name: impl Into<String>,
    ) -> VlcResult<()> {
        let mut info = VlcRendererDiscoveryInfo::new(name, long_name)?;
        if self.is_discovery_enabled {
            info.start_discovery();
        }
        self.discoveries.push(info);
        Ok(())
    }

    /// Returns all registered discovery descriptors.
    pub fn discoveries(&self) -> &[VlcRendererDiscoveryInfo] {
        &self.discoveries
    }

    /// Starts all registered renderer discoveries (`- (void)startRendererDiscoveries`).
    pub fn start_renderer_discoveries(&mut self) {
        self.is_discovery_enabled = true;
        for discovery in &mut self.discoveries {
            discovery.start_discovery();
        }
    }

    /// Stops all registered renderer discoveries (`- (void)stopRendererDiscoveries`).
    pub fn stop_renderer_discoveries(&mut self) {
        self.is_discovery_enabled = false;
        for discovery in &mut self.discoveries {
            discovery.stop_discovery();
        }
    }

    /// Updates `rendererMenuItem.enabled` based on whether any renderers exist
    /// (`- (void)updateRendererMenuItemEnablement`).
    pub fn update_renderer_menu_item_enablement(&mut self) {
        if let Some(menu_item) = &mut self.renderer_menu_item {
            menu_item.enabled = !self.renderer_items.is_empty();
        }
    }

    /// Selects a renderer menu item (`- (void)selectRenderer:(NSMenuItem *)sender`).
    ///
    /// Updates radio-button check states on `rendererNoneItem`, the previously
    /// selected item, and `sender_id`, and updates the active player renderer.
    pub fn select_renderer(&mut self, sender_id: u64) -> VlcResult<Option<&VlcRendererItem>> {
        if self.renderer_menu.item(sender_id).is_none() {
            return Err(VlcError::NotFound(format!(
                "menu item {sender_id} not found in rendererMenu"
            )));
        }

        if let Some(none_id) = self.renderer_none_item_id {
            if let Some(none_item) = self.renderer_menu.item_mut(none_id) {
                none_item.state = MenuControlState::Off;
            }
        }

        if let Some(prev_id) = self.selected_item_id {
            if let Some(prev_item) = self.renderer_menu.item_mut(prev_id) {
                prev_item.state = MenuControlState::Off;
            }
        }

        let represented = {
            let sender = self
                .renderer_menu
                .item_mut(sender_id)
                .ok_or_else(|| VlcError::NotFound(format!("menu item {sender_id} not found")))?;
            sender.state = MenuControlState::On;
            sender.represented_renderer.clone()
        };

        self.selected_item_id = Some(sender_id);
        self.active_player_renderer = represented;
        Ok(self.active_player_renderer.as_ref())
    }

    /// Validates whether a menu item should be enabled (`- (BOOL)validateMenuItem:`).
    pub fn validate_menu_item(&self, item_id: u64) -> bool {
        if Some(item_id) == self.renderer_none_item_id {
            return self.is_discovery_enabled;
        }
        match self.renderer_menu.item(item_id) {
            Some(item) if item.represented_renderer.is_some() => self.is_discovery_enabled,
            Some(item) => item.enabled,
            None => false,
        }
    }

    /// Toggles renderer discovery between started and stopped (`toggleRendererDiscovery:`).
    pub fn toggle_renderer_discovery(&mut self) {
        if self.is_discovery_enabled {
            self.stop_renderer_discoveries();
        } else {
            self.start_renderer_discoveries();
        }
    }

    fn add_renderer_item(&mut self, item: VlcRendererItem) {
        let formatted_title = item.formatted_title();
        self.renderer_items.push(item.clone());
        self.update_renderer_menu_item_enablement();

        // If the newly discovered item matches the currently selected item's identifier,
        // refresh its represented object in place rather than inserting a duplicate row.
        if let Some(sel_id) = self.selected_item_id {
            if let Some(selected_menu_item) = self.renderer_menu.item_mut(sel_id) {
                let matches_selected = selected_menu_item
                    .represented_renderer
                    .as_ref()
                    .is_some_and(|rd| rd.identifier == item.identifier);
                if matches_selected {
                    selected_menu_item.represented_renderer = Some(item);
                    return;
                }
            }
        }

        let insert_idx = self
            .renderer_none_item_id
            .and_then(|none_id| self.renderer_menu.index_of_id(none_id))
            .map_or(0, |idx| idx + 1);

        self.renderer_menu
            .insert_item(insert_idx, formatted_title, Some(item));
    }

    fn remove_renderer_item(&mut self, item: &VlcRendererItem) {
        if let Some(pos) = self
            .renderer_items
            .iter()
            .position(|existing| existing.identifier == item.identifier)
        {
            self.renderer_items.remove(pos);
        }
        self.update_renderer_menu_item_enablement();

        if let Some(index) = self
            .renderer_menu
            .index_of_renderer_identifier(&item.identifier)
        {
            let candidate_id = self.renderer_menu.items().get(index).map(|m| m.id);
            if let Some(id) = candidate_id {
                if Some(id) != self.selected_item_id {
                    self.renderer_menu.remove_item_by_id(id);
                }
            }
        }
    }
}

impl VlcRendererDiscoveryDelegate for VlcRendererMenuController {
    fn added_renderer_item(
        &mut self,
        item: VlcRendererItem,
        _sender: &VlcRendererDiscoveryInfo,
    ) -> VlcResult<()> {
        self.add_renderer_item(item);
        Ok(())
    }

    fn removed_renderer_item(
        &mut self,
        item: &VlcRendererItem,
        _sender: &VlcRendererDiscoveryInfo,
    ) -> VlcResult<()> {
        self.remove_renderer_item(item);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_discovery() -> VlcRendererDiscoveryInfo {
        VlcRendererDiscoveryInfo::new("microdns", "mDNS Network Discovery").unwrap()
    }

    #[test]
    fn discovery_lifecycle_and_enablement() {
        let mut ctrl = VlcRendererMenuController::new();
        ctrl.register_discovery("microdns", "mDNS Network Discovery")
            .unwrap();
        ctrl.set_renderer_menu_item(Some(RendererMenuItem::new(100, "Renderer")));

        assert!(!ctrl.is_discovery_enabled());
        assert!(!ctrl.renderer_menu_item().unwrap().enabled);

        ctrl.start_renderer_discoveries();
        assert!(ctrl.is_discovery_enabled());
        assert!(ctrl.discoveries().iter().all(|d| d.discovery_started));

        let sender = sample_discovery();
        let chromecast = VlcRendererItem::new(
            "Living Room TV",
            "cc-01",
            "chromecast",
            "Chromecast",
            "icon://cc",
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO,
        )
        .unwrap();
        assert!(chromecast.can_audio());
        assert!(chromecast.can_video());

        ctrl.added_renderer_item(chromecast, &sender).unwrap();
        assert_eq!(ctrl.renderer_items().len(), 1);
        assert!(ctrl.renderer_menu_item().unwrap().enabled);

        ctrl.stop_renderer_discoveries();
        assert!(!ctrl.is_discovery_enabled());
        assert!(ctrl.discoveries().iter().all(|d| !d.discovery_started));
    }

    #[test]
    fn select_renderer_updates_menu_state_and_preserves_selected_on_remove() {
        let mut ctrl = VlcRendererMenuController::new();
        let none_id = ctrl.renderer_menu_mut().add_item("None", None);
        ctrl.set_renderer_none_item(Some(none_id)).unwrap();
        ctrl.start_renderer_discoveries();

        let sender = sample_discovery();
        let item = VlcRendererItem::new(
            "Kitchen Speaker",
            "airplay-01",
            "airplay",
            "AirPlay",
            "",
            VLC_RENDERER_CAN_AUDIO,
        )
        .unwrap();

        ctrl.added_renderer_item(item.clone(), &sender).unwrap();
        let item_menu_id = ctrl
            .renderer_menu()
            .items()
            .iter()
            .find(|m| {
                m.represented_renderer
                    .as_ref()
                    .is_some_and(|r| r.identifier == "airplay-01")
            })
            .unwrap()
            .id;

        assert!(ctrl.validate_menu_item(none_id));
        assert!(ctrl.validate_menu_item(item_menu_id));

        let active = ctrl.select_renderer(item_menu_id).unwrap();
        assert_eq!(active.unwrap().identifier, "airplay-01");
        assert_eq!(
            ctrl.renderer_menu().item(none_id).unwrap().state,
            MenuControlState::Off
        );
        assert_eq!(
            ctrl.renderer_menu().item(item_menu_id).unwrap().state,
            MenuControlState::On
        );

        // Removing the currently selected renderer removes it from renderer_items
        // while keeping the active menu row intact until the user switches back.
        ctrl.removed_renderer_item(&item, &sender).unwrap();
        assert!(ctrl.renderer_items().is_empty());
        assert!(ctrl.renderer_menu().item(item_menu_id).is_some());

        // Switching back to "None" clears the active player renderer.
        let cleared = ctrl.select_renderer(none_id).unwrap();
        assert!(cleared.is_none());
        assert_eq!(
            ctrl.renderer_menu().item(none_id).unwrap().state,
            MenuControlState::On
        );
    }

    #[test]
    fn readded_selected_renderer_updates_in_place_without_duplicate_menu_item() {
        let mut ctrl = VlcRendererMenuController::new();
        let none_id = ctrl.renderer_menu_mut().add_item("None", None);
        ctrl.set_renderer_none_item(Some(none_id)).unwrap();
        ctrl.start_renderer_discoveries();

        let sender = sample_discovery();
        let v1 = VlcRendererItem::new(
            "Studio",
            "id-42",
            "chromecast",
            "Chromecast",
            "icon://v1",
            VLC_RENDERER_CAN_AUDIO,
        )
        .unwrap();
        ctrl.added_renderer_item(v1, &sender).unwrap();

        let menu_id = ctrl
            .renderer_menu()
            .items()
            .iter()
            .find(|m| m.represented_renderer.is_some())
            .unwrap()
            .id;
        ctrl.select_renderer(menu_id).unwrap();

        let v2 = VlcRendererItem::new(
            "Studio",
            "id-42",
            "chromecast",
            "Chromecast",
            "icon://v2",
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO,
        )
        .unwrap();
        ctrl.added_renderer_item(v2, &sender).unwrap();

        assert_eq!(ctrl.renderer_menu().items().len(), 2);
        let updated = ctrl
            .renderer_menu()
            .item(menu_id)
            .unwrap()
            .represented_renderer
            .as_ref()
            .unwrap();
        assert_eq!(updated.icon_uri, "icon://v2");
        assert!(updated.can_video());
    }
}
