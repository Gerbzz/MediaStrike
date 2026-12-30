//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/menus/renderers/VLCRendererMenuController.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/menus/renderers/VLCRendererMenuController.m` (~227 LOC)
//!   and its interface `VLCRendererMenuController.h`
//! - Copyright (C) 2016-2018 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Implements the macOS renderer menu controller state machine: loading renderer
//! discovery modules, starting/stopping discovery, inserting/removing renderer
//! menu items with capability icons and styled type suffixes, preserving the
//! currently selected renderer across removal/re-addition, validating menu item
//! enablement, and dispatching renderer selection to the player controller.

use std::ops::Range;

use crate::prelude::*;

/// Renderer supports audio output (`VLC_RENDERER_CAN_AUDIO`).
pub const VLC_RENDERER_CAN_AUDIO: u32 = 0x0001;

/// Renderer supports video output (`VLC_RENDERER_CAN_VIDEO`).
pub const VLC_RENDERER_CAN_VIDEO: u32 = 0x0002;

/// Baseline offset applied to the user-readable renderer type suffix (`NSBaselineOffsetAttributeName`).
pub const RENDERER_TYPE_BASELINE_OFFSET: i32 = 2;

/// Bold system font size in points applied to the user-readable renderer type suffix.
pub const RENDERER_TYPE_FONT_SIZE_PT: f32 = 8.0;

/// Control state corresponding to AppKit `NSControlStateValueOff` / `NSControlStateValueOn`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlState {
    #[default]
    Off,
    On,
}

/// Sidebar icon assigned to a renderer menu item based on capability flags.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RendererIcon {
    /// `NSImage.VLCSidebarMovieImage` when `VLC_RENDERER_CAN_VIDEO` is set.
    SidebarMovie,
    /// `NSImage.VLCSidebarMusicImage` when `VLC_RENDERER_CAN_VIDEO` is not set.
    SidebarMusic,
}

/// Menu item selector action mirroring `@selector(selectRenderer:)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RendererMenuAction {
    SelectRenderer,
}

/// Representation of a discovered renderer (`VLCRendererItem` / `vlc_renderer_item_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RendererItem {
    pub identifier: String,
    pub name: String,
    pub renderer_type: String,
    pub user_readable_type: String,
    pub icon_uri: String,
    pub capability_flags: u32,
}

impl RendererItem {
    /// Creates a new renderer item description.
    pub fn new(
        identifier: impl Into<String>,
        name: impl Into<String>,
        renderer_type: impl Into<String>,
        user_readable_type: impl Into<String>,
        icon_uri: impl Into<String>,
        capability_flags: u32,
    ) -> Self {
        Self {
            identifier: identifier.into(),
            name: name.into(),
            renderer_type: renderer_type.into(),
            user_readable_type: user_readable_type.into(),
            icon_uri: icon_uri.into(),
            capability_flags,
        }
    }

    /// Returns `true` if `VLC_RENDERER_CAN_AUDIO` is set.
    pub fn can_audio(&self) -> bool {
        (self.capability_flags & VLC_RENDERER_CAN_AUDIO) != 0
    }

    /// Returns `true` if `VLC_RENDERER_CAN_VIDEO` is set.
    pub fn can_video(&self) -> bool {
        (self.capability_flags & VLC_RENDERER_CAN_VIDEO) != 0
    }

    /// Selects the sidebar icon matching `item.capabilityFlags & VLC_RENDERER_CAN_VIDEO`.
    pub fn icon(&self) -> RendererIcon {
        if self.can_video() {
            RendererIcon::SidebarMovie
        } else {
            RendererIcon::SidebarMusic
        }
    }
}

/// Attributed menu item title formatting `"<name> <userReadableType>"` with
/// superscript-style attributes on the trailing type substring.
#[derive(Debug, Clone, PartialEq)]
pub struct RendererAttributedTitle {
    pub unformatted: String,
    pub type_range: Option<Range<usize>>,
    pub baseline_offset: i32,
    pub bold_font_size: f32,
}

impl RendererAttributedTitle {
    /// Builds the formatted title and locates the last occurrence (`NSBackwardsSearch`)
    /// of `item.user_readable_type` inside `"<name> <userReadableType>"`.
    pub fn format_for_item(item: &RendererItem) -> Self {
        let unformatted = format!("{} {}", item.name, item.user_readable_type);
        let type_range = if item.user_readable_type.is_empty() {
            None
        } else {
            unformatted
                .rfind(&item.user_readable_type)
                .map(|start| start..start + item.user_readable_type.len())
        };

        Self {
            unformatted,
            type_range,
            baseline_offset: RENDERER_TYPE_BASELINE_OFFSET,
            bold_font_size: RENDERER_TYPE_FONT_SIZE_PT,
        }
    }

    /// Creates a plain, unstyled menu title (used for static/none menu items).
    pub fn plain(title: impl Into<String>) -> Self {
        Self {
            unformatted: title.into(),
            type_range: None,
            baseline_offset: 0,
            bold_font_size: 0.0,
        }
    }
}

/// Representation of an `NSMenuItem` managed inside `_rendererMenu`.
#[derive(Debug, Clone, PartialEq)]
pub struct RendererMenuItem {
    pub id: u64,
    pub is_none_item: bool,
    pub title: RendererAttributedTitle,
    pub enabled: bool,
    pub state: ControlState,
    pub key_equivalent: String,
    pub image: Option<RendererIcon>,
    pub action: Option<RendererMenuAction>,
    pub represented_object: Option<RendererItem>,
}

/// Specification pair `(name, longname)` returned by `vlc_rd_get_names`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RendererDiscoverySpec {
    pub name: String,
    pub long_name: String,
}

impl RendererDiscoverySpec {
    pub fn new(name: impl Into<String>, long_name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            long_name: long_name.into(),
        }
    }
}

/// Representation of a `VLCRendererDiscovery` instance owned by the controller.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RendererDiscovery {
    pub name: String,
    pub long_name: String,
    pub discovery_started: bool,
}

impl RendererDiscovery {
    /// Initializes a discovery handle from `(name, longname)`.
    pub fn new(name: impl Into<String>, long_name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            long_name: long_name.into(),
            discovery_started: false,
        }
    }

    /// Starts the discovery module (`-startDiscovery`).
    pub fn start_discovery(&mut self) -> bool {
        self.discovery_started = true;
        true
    }

    /// Stops the discovery module (`-stopDiscovery`); stopping when already stopped is a no-op.
    pub fn stop_discovery(&mut self) {
        self.discovery_started = false;
    }
}

/// Delegate trait mirroring `VLCRendererDiscoveryDelegate`.
pub trait RendererDiscoveryDelegate {
    fn added_renderer_item(&mut self, item: RendererItem, sender_name: &str);
    fn removed_renderer_item(&mut self, item: &RendererItem, sender_name: &str);
}

/// Controller class for the macOS renderer selection menu (`VLCRendererMenuController`).
#[derive(Debug, Clone)]
pub struct VlcRendererMenuController {
    renderer_discoveries: Vec<RendererDiscovery>,
    renderer_items: Vec<RendererItem>,
    is_discovery_enabled: bool,
    renderer_menu: Vec<RendererMenuItem>,
    renderer_menu_item_attached: bool,
    renderer_menu_item_enabled: bool,
    renderer_none_item_id: u64,
    selected_item_id: Option<u64>,
    active_player_renderer: Option<RendererItem>,
    next_menu_item_id: u64,
}

impl Default for VlcRendererMenuController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcRendererMenuController {
    /// Initializes the menu controller (`-init`) with an empty discovery list,
    /// empty renderer items, discovery disabled, and a default "None" menu item.
    pub fn new() -> Self {
        let none_id = 1;
        let none_item = RendererMenuItem {
            id: none_id,
            is_none_item: true,
            title: RendererAttributedTitle::plain("None"),
            enabled: true,
            state: ControlState::Off,
            key_equivalent: String::new(),
            image: None,
            action: Some(RendererMenuAction::SelectRenderer),
            represented_object: None,
        };

        Self {
            renderer_discoveries: Vec::new(),
            renderer_items: Vec::new(),
            is_discovery_enabled: false,
            renderer_menu: vec![none_item],
            renderer_menu_item_attached: false,
            renderer_menu_item_enabled: false,
            renderer_none_item_id: none_id,
            selected_item_id: None,
            active_player_renderer: None,
            next_menu_item_id: none_id + 1,
        }
    }

    /// Initializes the controller and loads the given discovery specifications.
    pub fn with_discoveries(specs: VlcResult<Vec<RendererDiscoverySpec>>) -> VlcResult<Self> {
        let mut controller = Self::new();
        controller.load_renderer_discoveries(specs)?;
        Ok(controller)
    }

    /// Mirrors `-awakeFromNib`: selects the `_rendererNoneItem`.
    pub fn awake_from_nib(&mut self) {
        self.selected_item_id = Some(self.renderer_none_item_id);
        if let Some(none_item) = self.menu_item_mut(self.renderer_none_item_id) {
            none_item.state = ControlState::On;
        }
    }

    /// Mirrors `-setRendererMenuItem:`: attaches the parent menu item and updates enablement.
    pub fn set_renderer_menu_item(&mut self, attached: bool) {
        self.renderer_menu_item_attached = attached;
        self.update_renderer_menu_item_enablement();
    }

    /// Mirrors `-loadRendererDiscoveries` using the result of `vlc_rd_get_names`.
    pub fn load_renderer_discoveries(
        &mut self,
        specs_result: VlcResult<Vec<RendererDiscoverySpec>>,
    ) -> VlcResult<usize> {
        let specs = specs_result?;
        let count = specs.len();
        for spec in specs {
            if spec.name.is_empty() {
                return Err(VlcError::InvalidArg(
                    "renderer discovery name cannot be empty".to_string(),
                ));
            }
            self.renderer_discoveries
                .push(RendererDiscovery::new(spec.name, spec.long_name));
        }
        Ok(count)
    }

    /// Adds a discovered renderer item (`-addRendererItem:`) and updates the menu.
    ///
    /// If the item matches the currently selected menu item's identifier, the
    /// represented object is updated in place without inserting a duplicate item.
    pub fn add_renderer_item(&mut self, item: RendererItem) {
        self.renderer_items.push(item.clone());
        self.update_renderer_menu_item_enablement();

        if let Some(selected_id) = self.selected_item_id {
            if let Some(selected_menu_item) = self.menu_item_mut(selected_id) {
                if let Some(selected_rd_item) = selected_menu_item.represented_object.as_ref() {
                    if selected_rd_item.identifier == item.identifier {
                        selected_menu_item.represented_object = Some(item);
                        return;
                    }
                }
            }
        }

        let menu_item_id = self.allocate_menu_item_id();
        let title = RendererAttributedTitle::format_for_item(&item);
        let image = Some(item.icon());

        let menu_item = RendererMenuItem {
            id: menu_item_id,
            is_none_item: false,
            title,
            enabled: true,
            state: ControlState::Off,
            key_equivalent: String::new(),
            image,
            action: Some(RendererMenuAction::SelectRenderer),
            represented_object: Some(item),
        };

        let insert_idx = self
            .renderer_menu
            .iter()
            .position(|m| m.id == self.renderer_none_item_id)
            .map(|idx| idx + 1)
            .unwrap_or(self.renderer_menu.len());
        self.renderer_menu.insert(insert_idx, menu_item);
    }

    /// Removes a renderer item (`-removeRendererItem:`) and updates the menu.
    ///
    /// Matches upstream behavior by preserving the menu entry if it is currently
    /// `_selectedItem`.
    pub fn remove_renderer_item(&mut self, item: &RendererItem) {
        if let Some(pos) = self
            .renderer_items
            .iter()
            .position(|r| r.identifier == item.identifier)
        {
            self.renderer_items.remove(pos);
        }
        self.update_renderer_menu_item_enablement();

        if let Some(index) = self.renderer_menu.iter().position(|m| {
            m.represented_object
                .as_ref()
                .is_some_and(|r| r.identifier == item.identifier)
        }) {
            let menu_item_id = self.renderer_menu[index].id;
            if Some(menu_item_id) != self.selected_item_id {
                self.renderer_menu.remove(index);
            }
        }
    }

    /// Starts all loaded renderer discovery modules (`-startRendererDiscoveries`).
    pub fn start_renderer_discoveries(&mut self) {
        self.is_discovery_enabled = true;
        for dc in &mut self.renderer_discoveries {
            dc.start_discovery();
        }
    }

    /// Stops all loaded renderer discovery modules (`-stopRendererDiscoveries`).
    pub fn stop_renderer_discoveries(&mut self) {
        self.is_discovery_enabled = false;
        for dc in &mut self.renderer_discoveries {
            dc.stop_discovery();
        }
    }

    /// Updates `_rendererMenuItem.enabled = _rendererItems.count > 0` (`-updateRendererMenuItemEnablement`).
    pub fn update_renderer_menu_item_enablement(&mut self) {
        self.renderer_menu_item_enabled = !self.renderer_items.is_empty();
    }

    /// Validates whether a menu item should be enabled (`-validateMenuItem:`).
    pub fn validate_menu_item(&self, menu_item_id: u64) -> bool {
        let Some(menu_item) = self.menu_item(menu_item_id) else {
            return false;
        };

        if menu_item_id == self.renderer_none_item_id || menu_item.represented_object.is_some() {
            return self.is_discovery_enabled;
        }
        menu_item.enabled
    }

    /// Selects a renderer menu item (`-selectRenderer:`), updating menu item states
    /// and the active player controller renderer (or clearing it for `_rendererNoneItem`).
    pub fn select_renderer(&mut self, sender_id: u64) -> VlcResult<Option<RendererItem>> {
        let represented = {
            let Some(sender) = self.menu_item(sender_id) else {
                return Err(VlcError::NotFound(format!(
                    "renderer menu item {sender_id} not found"
                )));
            };
            sender.represented_object.clone()
        };

        if let Some(none_item) = self.menu_item_mut(self.renderer_none_item_id) {
            none_item.state = ControlState::Off;
        }

        if let Some(prev_selected_id) = self.selected_item_id {
            if let Some(prev_selected) = self.menu_item_mut(prev_selected_id) {
                prev_selected.state = ControlState::Off;
            }
        }

        if let Some(sender) = self.menu_item_mut(sender_id) {
            sender.state = ControlState::On;
        }
        self.selected_item_id = Some(sender_id);
        self.active_player_renderer = represented.clone();

        Ok(represented)
    }

    /// Toggles renderer discovery on or off (`-toggleRendererDiscovery:`).
    pub fn toggle_renderer_discovery(&mut self) {
        if self.is_discovery_enabled {
            self.stop_renderer_discoveries();
        } else {
            self.start_renderer_discoveries();
        }
    }

    /// Inserts an auxiliary static menu item (e.g., separator or toggle item)
    /// for testing or menu composition.
    pub fn insert_static_menu_item(&mut self, title: impl Into<String>, enabled: bool) -> u64 {
        let id = self.allocate_menu_item_id();
        self.renderer_menu.push(RendererMenuItem {
            id,
            is_none_item: false,
            title: RendererAttributedTitle::plain(title),
            enabled,
            state: ControlState::Off,
            key_equivalent: String::new(),
            image: None,
            action: None,
            represented_object: None,
        });
        id
    }

    /// Returns the ID of the `_rendererNoneItem` entry.
    pub fn renderer_none_item_id(&self) -> u64 {
        self.renderer_none_item_id
    }

    /// Returns the ID of the currently selected menu item, if any.
    pub fn selected_item_id(&self) -> Option<u64> {
        self.selected_item_id
    }

    /// Returns the renderer currently active on the player controller, if any.
    pub fn active_player_renderer(&self) -> Option<&RendererItem> {
        self.active_player_renderer.as_ref()
    }

    /// Returns whether renderer discovery is currently enabled.
    pub fn is_discovery_enabled(&self) -> bool {
        self.is_discovery_enabled
    }

    /// Returns whether the top-level renderer submenu item is enabled.
    pub fn is_renderer_menu_item_enabled(&self) -> bool {
        self.renderer_menu_item_enabled
    }

    /// Returns whether the top-level renderer menu item is attached.
    pub fn is_renderer_menu_item_attached(&self) -> bool {
        self.renderer_menu_item_attached
    }

    /// Returns the slice of loaded discovery modules.
    pub fn renderer_discoveries(&self) -> &[RendererDiscovery] {
        &self.renderer_discoveries
    }

    /// Returns the slice of currently tracked renderer items (`_rendererItems`).
    pub fn renderer_items(&self) -> &[RendererItem] {
        &self.renderer_items
    }

    /// Returns the ordered menu items in `_rendererMenu`.
    pub fn renderer_menu(&self) -> &[RendererMenuItem] {
        &self.renderer_menu
    }

    /// Looks up a menu item by ID.
    pub fn menu_item(&self, id: u64) -> Option<&RendererMenuItem> {
        self.renderer_menu.iter().find(|m| m.id == id)
    }

    fn menu_item_mut(&mut self, id: u64) -> Option<&mut RendererMenuItem> {
        self.renderer_menu.iter_mut().find(|m| m.id == id)
    }

    fn allocate_menu_item_id(&mut self) -> u64 {
        let id = self.next_menu_item_id;
        self.next_menu_item_id = self.next_menu_item_id.saturating_add(1);
        id
    }
}

impl RendererDiscoveryDelegate for VlcRendererMenuController {
    fn added_renderer_item(&mut self, item: RendererItem, _sender_name: &str) {
        self.add_renderer_item(item);
    }

    fn removed_renderer_item(&mut self, item: &RendererItem, _sender_name: &str) {
        self.remove_renderer_item(item);
    }
}

impl Drop for VlcRendererMenuController {
    /// Mirrors `-dealloc`: stops all active renderer discoveries.
    fn drop(&mut self) {
        self.stop_renderer_discoveries();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_video_renderer(id: &str, name: &str) -> RendererItem {
        RendererItem::new(
            id,
            name,
            "chromecast",
            "Chromecast",
            "",
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO,
        )
    }

    fn sample_audio_renderer(id: &str, name: &str) -> RendererItem {
        RendererItem::new(
            id,
            name,
            "chromecast",
            "Chromecast Audio",
            "",
            VLC_RENDERER_CAN_AUDIO,
        )
    }

    #[test]
    fn discovery_lifecycle_and_toggle() {
        let specs = vec![
            RendererDiscoverySpec::new("microdns_renderer", "mDNS Network Renderer"),
            RendererDiscoverySpec::new("sap", "SAP"),
        ];
        let mut ctrl = VlcRendererMenuController::with_discoveries(Ok(specs)).unwrap();
        ctrl.awake_from_nib();
        ctrl.set_renderer_menu_item(true);

        assert!(!ctrl.is_discovery_enabled());
        assert!(!ctrl.is_renderer_menu_item_enabled());
        assert_eq!(ctrl.renderer_discoveries().len(), 2);
        assert_eq!(ctrl.selected_item_id(), Some(ctrl.renderer_none_item_id()));
        assert!(!ctrl.validate_menu_item(ctrl.renderer_none_item_id()));

        ctrl.toggle_renderer_discovery();
        assert!(ctrl.is_discovery_enabled());
        assert!(
            ctrl.renderer_discoveries()
                .iter()
                .all(|d| d.discovery_started)
        );
        assert!(ctrl.validate_menu_item(ctrl.renderer_none_item_id()));

        ctrl.toggle_renderer_discovery();
        assert!(!ctrl.is_discovery_enabled());
        assert!(
            ctrl.renderer_discoveries()
                .iter()
                .all(|d| !d.discovery_started)
        );
    }

    #[test]
    fn add_item_formatting_icons_and_insertion_order() {
        let mut ctrl = VlcRendererMenuController::new();
        ctrl.awake_from_nib();

        let audio = sample_audio_renderer("id-audio", "Kitchen Chromecast");
        let video = sample_video_renderer("id-video", "Living Room");

        ctrl.added_renderer_item(audio.clone(), "microdns");
        ctrl.added_renderer_item(video.clone(), "microdns");

        assert!(ctrl.is_renderer_menu_item_enabled());
        assert_eq!(ctrl.renderer_items().len(), 2);

        // New items are inserted right after _rendererNoneItem (at index 1),
        // so the most recently added item (`video`) is at index 1 and `audio` at index 2.
        let menu = ctrl.renderer_menu();
        assert_eq!(menu.len(), 3);
        assert!(menu[0].is_none_item);
        assert_eq!(menu[1].represented_object.as_ref(), Some(&video));
        assert_eq!(menu[1].image, Some(RendererIcon::SidebarMovie));
        assert_eq!(menu[1].title.unformatted, "Living Room Chromecast");
        assert_eq!(
            menu[1].title.type_range,
            Some("Living Room ".len().."Living Room Chromecast".len())
        );
        assert_eq!(
            menu[1].title.baseline_offset,
            RENDERER_TYPE_BASELINE_OFFSET
        );
        assert_eq!(menu[1].title.bold_font_size, RENDERER_TYPE_FONT_SIZE_PT);

        assert_eq!(menu[2].represented_object.as_ref(), Some(&audio));
        assert_eq!(menu[2].image, Some(RendererIcon::SidebarMusic));
    }

    #[test]
    fn select_renderer_and_preserve_selected_on_remove_and_readd() {
        let mut ctrl = VlcRendererMenuController::new();
        ctrl.awake_from_nib();
        ctrl.start_renderer_discoveries();

        let item1 = sample_video_renderer("dev-1", "TV");
        let item2 = sample_audio_renderer("dev-2", "Speaker");
        ctrl.add_renderer_item(item1.clone());
        ctrl.add_renderer_item(item2.clone());

        let tv_menu_id = ctrl
            .renderer_menu()
            .iter()
            .find(|m| m.represented_object.as_ref() == Some(&item1))
            .unwrap()
            .id;

        let selected = ctrl.select_renderer(tv_menu_id).unwrap();
        assert_eq!(selected.as_ref(), Some(&item1));
        assert_eq!(ctrl.active_player_renderer(), Some(&item1));
        assert_eq!(
            ctrl.menu_item(ctrl.renderer_none_item_id()).unwrap().state,
            ControlState::Off
        );
        assert_eq!(ctrl.menu_item(tv_menu_id).unwrap().state, ControlState::On);

        // Removing the non-selected item removes it from the menu; removing the
        // selected item removes it from _rendererItems but keeps the menu entry.
        ctrl.removed_renderer_item(&item2, "microdns");
        ctrl.removed_renderer_item(&item1, "microdns");
        assert!(ctrl.renderer_items().is_empty());
        assert!(!ctrl.is_renderer_menu_item_enabled());
        assert_eq!(ctrl.renderer_menu().len(), 2);
        assert!(ctrl.menu_item(tv_menu_id).is_some());

        // Re-adding an item with the same identifier refreshes the selected menu item's
        // represented object in place without creating a duplicate menu entry.
        let updated_item1 = sample_video_renderer("dev-1", "TV Updated");
        ctrl.add_renderer_item(updated_item1.clone());
        assert_eq!(ctrl.renderer_menu().len(), 2);
        assert_eq!(
            ctrl.menu_item(tv_menu_id)
                .unwrap()
                .represented_object
                .as_ref(),
            Some(&updated_item1)
        );

        // Selecting the "None" item clears the active player renderer.
        let cleared = ctrl.select_renderer(ctrl.renderer_none_item_id()).unwrap();
        assert!(cleared.is_none());
        assert!(ctrl.active_player_renderer().is_none());
        assert_eq!(ctrl.menu_item(tv_menu_id).unwrap().state, ControlState::Off);
        assert_eq!(
            ctrl.menu_item(ctrl.renderer_none_item_id()).unwrap().state,
            ControlState::On
        );
    }

    #[test]
    fn validate_menu_item_distinguishes_renderer_and_static_items() {
        let mut ctrl = VlcRendererMenuController::new();
        ctrl.awake_from_nib();
        let static_enabled_id = ctrl.insert_static_menu_item("Scan", true);
        let static_disabled_id = ctrl.insert_static_menu_item("Unavailable", false);
        ctrl.add_renderer_item(sample_video_renderer("r1", "Projector"));

        let renderer_menu_id = ctrl.renderer_menu()[1].id;

        // While discovery is stopped, none & renderer items validate false, static items keep their own flag.
        assert!(!ctrl.validate_menu_item(ctrl.renderer_none_item_id()));
        assert!(!ctrl.validate_menu_item(renderer_menu_id));
        assert!(ctrl.validate_menu_item(static_enabled_id));
        assert!(!ctrl.validate_menu_item(static_disabled_id));
        assert!(!ctrl.validate_menu_item(9999));

        ctrl.start_renderer_discoveries();
        assert!(ctrl.validate_menu_item(ctrl.renderer_none_item_id()));
        assert!(ctrl.validate_menu_item(renderer_menu_id));
    }
}
