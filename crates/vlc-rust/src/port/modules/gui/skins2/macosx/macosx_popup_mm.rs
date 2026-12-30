//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_popup.mm`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/skins2/macosx/macosx_popup.mm` (paired with `macosx_popup.hpp`)
//! - Copyright (C) 2026 the VideoLAN team
//! - Authors: Fletcher Holt, Felix Paul Kühne
//! - License: GPL-2.0-or-later (compatible with VLC skins2 / MediaStrike provenance;
//!   upstream core is LGPL-2.1-or-later, skins2 macOS module is GPL-2.0-or-later)
//!
//! Implements the macOS `OSPopup` popup menu adapter (`MacOSXPopup`) and its
//! menu action target (`VlcPopupMenuTarget`, mirroring `VLCPopupMenuTarget`),
//! managing item insertion, separators, ID-to-position mapping, Cocoa
//! bottom-left coordinate conversion, menu tracking cancellation, and `EvtMenu`
//! dispatch to the active key window in the factory window map.

use std::collections::{BTreeMap, HashMap};

#[allow(unused_imports)]
use crate::prelude::*;

/// Default logical screen height in points used when no NSScreen height is overridden.
pub const DEFAULT_SCREEN_HEIGHT: i32 = 1080;

/// Sentinel tag value indicating that no popup menu item has been selected.
pub const NO_SELECTED_TAG: i32 = -1;

/// Screen-space point (`NSPoint` integer coordinates) for positioning a popup menu.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PopupPoint {
    pub x: i32,
    pub y: i32,
}

impl PopupPoint {
    /// Creates a new `PopupPoint`.
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Converts top-left skins2 screen `y_pos` to Cocoa bottom-left `y` coordinate:
/// `y = screen_height - y_pos` (`[NSScreen mainScreen].frame.size.height - yPos`).
pub const fn cocoa_y_from_screen_y(screen_height: i32, y_pos: i32) -> i32 {
    screen_height.saturating_sub(y_pos)
}

/// Menu event dispatched when a popup menu item is selected (`EvtMenu`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EvtMenu {
    pub intf_id: usize,
    pub window_id: usize,
    pub item_id: i32,
}

impl EvtMenu {
    /// Constructs a new `EvtMenu` matching `EvtMenu( getIntf(), selectedTag )`
    /// targeted at `window_id`.
    pub const fn new(intf_id: usize, window_id: usize, item_id: i32) -> Self {
        Self {
            intf_id,
            window_id,
            item_id,
        }
    }
}

/// Mirror of `VLCPopupMenuTarget` capturing the selected `NSMenuItem` tag.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcPopupMenuTarget {
    selected_tag: i32,
}

impl Default for VlcPopupMenuTarget {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPopupMenuTarget {
    /// Initializes a target with `selected_tag = -1` (`NO_SELECTED_TAG`).
    pub const fn new() -> Self {
        Self {
            selected_tag: NO_SELECTED_TAG,
        }
    }

    /// Returns the currently selected tag (`-1` if none selected).
    pub const fn selected_tag(&self) -> i32 {
        self.selected_tag
    }

    /// Sets the selected tag directly.
    pub fn set_selected_tag(&mut self, tag: i32) {
        self.selected_tag = tag;
    }

    /// Action handler mirroring `- (void)menuItemSelected:(id)sender`.
    pub fn menu_item_selected(&mut self, sender: &PopupMenuItem) {
        if !sender.is_separator && sender.enabled {
            self.selected_tag = sender.tag;
        }
    }
}

/// Pure-Rust representation of an `NSMenuItem` or separator item.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PopupMenuItem {
    pub title: String,
    pub tag: i32,
    pub enabled: bool,
    pub is_separator: bool,
    pub has_target: bool,
    pub action: &'static str,
    pub key_equivalent: String,
}

impl PopupMenuItem {
    /// Creates an enabled action item targeting `VLCPopupMenuTarget::menuItemSelected:`.
    pub fn new(title: impl Into<String>, tag: i32) -> Self {
        Self {
            title: title.into(),
            tag,
            enabled: true,
            is_separator: false,
            has_target: true,
            action: "menuItemSelected:",
            key_equivalent: String::new(),
        }
    }

    /// Creates a menu separator item (`[NSMenuItem separatorItem]`).
    pub fn separator() -> Self {
        Self {
            title: String::new(),
            tag: NO_SELECTED_TAG,
            enabled: false,
            is_separator: true,
            has_target: false,
            action: "",
            key_equivalent: String::new(),
        }
    }
}

/// Pure-Rust representation of an `NSMenu` popup container.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PopupMenu {
    pub title: String,
    pub autoenables_items: bool,
    items: Vec<PopupMenuItem>,
    is_tracking: bool,
    last_location: Option<PopupPoint>,
}

impl Default for PopupMenu {
    fn default() -> Self {
        Self::new()
    }
}

impl PopupMenu {
    /// Creates an empty menu with `autoenables_items = false` (`setAutoenablesItems:NO`).
    pub fn new() -> Self {
        Self {
            title: String::new(),
            autoenables_items: false,
            items: Vec::new(),
            is_tracking: false,
            last_location: None,
        }
    }

    /// Returns the number of items currently in the menu (`numberOfItems`).
    pub fn number_of_items(&self) -> usize {
        self.items.len()
    }

    /// Returns a slice of all menu items in display order.
    pub fn items(&self) -> &[PopupMenuItem] {
        &self.items
    }

    /// Returns whether the menu is currently tracking (`show` active and not cancelled).
    pub const fn is_tracking(&self) -> bool {
        self.is_tracking
    }

    /// Returns the last Cocoa location passed to `popUpMenuPositioningItem`.
    pub const fn last_location(&self) -> Option<PopupPoint> {
        self.last_location
    }

    /// Inserts an item at `index`, clamping to `self.items.len()`.
    pub fn insert_item(&mut self, item: PopupMenuItem, index: usize) -> usize {
        let idx = index.min(self.items.len());
        self.items.insert(idx, item);
        idx
    }

    /// Appends an item to the end of the menu and returns its index (`indexOfItem:`).
    pub fn add_item(&mut self, item: PopupMenuItem) -> usize {
        let idx = self.items.len();
        self.items.push(item);
        idx
    }

    /// Cancels active menu tracking (`[m_pMenu cancelTracking]`).
    pub fn cancel_tracking(&mut self) {
        self.is_tracking = false;
    }

    /// Looks up an item by menu index.
    pub fn item_at(&self, index: usize) -> Option<&PopupMenuItem> {
        self.items.get(index)
    }
}

/// Host/factory state used during `MacOSXPopup::show` to resolve coordinates,
/// active key window, and the `MacOSXFactory::m_windowMap` dispatch target.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PopupHostContext {
    /// Main screen height in points (`[NSScreen mainScreen].frame.size.height`).
    pub screen_height: i32,
    /// Optional currently active key window token (`[NSApp keyWindow]`).
    pub key_window: Option<usize>,
    /// Mapping from native `NSWindow` handle tokens to skins2 `GenericWindow` IDs.
    pub window_map: HashMap<usize, usize>,
}

impl Default for PopupHostContext {
    fn default() -> Self {
        Self {
            screen_height: DEFAULT_SCREEN_HEIGHT,
            key_window: None,
            window_map: HashMap::new(),
        }
    }
}

/// Abstract base interface matching `OSPopup` in `modules/gui/skins2/src/os_popup.hpp`.
pub trait OsPopup {
    /// Show the popup menu at the given (absolute) coordinates.
    fn show(&mut self, x_pos: i32, y_pos: i32);

    /// Hide the popup menu.
    fn hide(&mut self);

    /// Append or insert a new menu item with the given label to the popup menu.
    fn add_item(&mut self, label: &str, pos: i32);

    /// Create a separator menu item at `pos` (or append if out of bounds).
    fn add_separator(&mut self, pos: i32);

    /// Return the position associated with the given item ID, or `-1` if absent.
    fn get_pos_from_id(&self, id: i32) -> i32;
}

/// macOS implementation of `OsPopup` (`MacOSXPopup`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MacOSXPopup {
    intf_id: usize,
    menu: Option<PopupMenu>,
    target: VlcPopupMenuTarget,
    id_pos_map: BTreeMap<i32, i32>,
    host: PopupHostContext,
    dispatched_events: Vec<EvtMenu>,
}

impl MacOSXPopup {
    /// Creates a new `MacOSXPopup` for the given interface handle (`intf_thread_t *`).
    pub fn new(intf_id: usize) -> Self {
        Self::with_context(intf_id, PopupHostContext::default())
    }

    /// Creates a new `MacOSXPopup` with an explicit host context.
    pub fn with_context(intf_id: usize, host: PopupHostContext) -> Self {
        Self {
            intf_id,
            menu: Some(PopupMenu::new()),
            target: VlcPopupMenuTarget::new(),
            id_pos_map: BTreeMap::new(),
            host,
            dispatched_events: Vec::new(),
        }
    }

    /// Returns the interface handle associated with this popup (`getIntf()`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Returns an immutable reference to the underlying `PopupMenu`, if alive.
    pub const fn menu(&self) -> Option<&PopupMenu> {
        self.menu.as_ref()
    }

    /// Returns an immutable reference to the `VlcPopupMenuTarget`.
    pub const fn target(&self) -> &VlcPopupMenuTarget {
        &self.target
    }

    /// Returns a mutable reference to the host context (screen height, key window, window map).
    pub fn host_mut(&mut self) -> &mut PopupHostContext {
        &mut self.host
    }

    /// Returns an immutable reference to the host context.
    pub const fn host(&self) -> &PopupHostContext {
        &self.host
    }

    /// Returns all `EvtMenu` events dispatched so far.
    pub fn dispatched_events(&self) -> &[EvtMenu] {
        &self.dispatched_events
    }

    /// Drains and returns all queued `EvtMenu` events.
    pub fn take_dispatched_events(&mut self) -> Vec<EvtMenu> {
        std::mem::take(&mut self.dispatched_events)
    }

    /// Releases the underlying menu and resets target state (mirrors `~MacOSXPopup`).
    pub fn destroy(&mut self) {
        self.menu = None;
        self.target = VlcPopupMenuTarget::new();
    }

    /// Shows the popup menu at `(x_pos, y_pos)` and runs `presenter` while the
    /// popup is open so a caller or UI host can inspect items, cancel tracking,
    /// or invoke `target.menu_item_selected(item)`.
    ///
    /// Returns `Some(EvtMenu)` if an item with `tag >= 0` was selected and the
    /// current key window resolves to a mapped `GenericWindow`, or `None` otherwise.
    pub fn show_with_presenter<F>(
        &mut self,
        x_pos: i32,
        y_pos: i32,
        mut presenter: F,
    ) -> Option<EvtMenu>
    where
        F: FnMut(&mut PopupMenu, PopupPoint, &mut VlcPopupMenuTarget),
    {
        let menu = self.menu.as_mut()?;

        // Reset selected tag
        self.target.set_selected_tag(NO_SELECTED_TAG);

        // Convert coordinates: y = [NSScreen mainScreen].frame.size.height - yPos
        let y = cocoa_y_from_screen_y(self.host.screen_height, y_pos);
        let location = PopupPoint::new(x_pos, y);

        menu.last_location = Some(location);
        menu.is_tracking = true;
        presenter(menu, location, &mut self.target);
        menu.is_tracking = false;

        // After menu dismissal, dispatch EvtMenu if an item was selected
        let selected_tag = self.target.selected_tag();
        if selected_tag >= 0 {
            if let Some(key_window) = self.host.key_window {
                if let Some(&window_id) = self.host.window_map.get(&key_window) {
                    let evt = EvtMenu::new(self.intf_id, window_id, selected_tag);
                    self.dispatched_events.push(evt);
                    return Some(evt);
                }
            }
        }
        None
    }

    /// Validates and adds an item, returning its assigned menu index or an error
    /// if the popup menu has already been destroyed.
    pub fn try_add_item(&mut self, label: &str, pos: i32) -> VlcResult<usize> {
        let menu = self
            .menu
            .as_mut()
            .ok_or_else(|| VlcError::NoObj)?;
        let item = PopupMenuItem::new(label, pos);
        let index = if pos >= 0 && (pos as usize) < menu.number_of_items() {
            menu.insert_item(item, pos as usize)
        } else {
            menu.add_item(item)
        };
        self.id_pos_map.insert(index as i32, pos);
        Ok(index)
    }
}

impl OsPopup for MacOSXPopup {
    fn show(&mut self, x_pos: i32, y_pos: i32) {
        let _ = self.show_with_presenter(x_pos, y_pos, |_menu, _loc, _target| {});
    }

    fn hide(&mut self) {
        if let Some(menu) = self.menu.as_mut() {
            menu.cancel_tracking();
        }
    }

    fn add_item(&mut self, label: &str, pos: i32) {
        let _ = self.try_add_item(label, pos);
    }

    fn add_separator(&mut self, pos: i32) {
        let Some(menu) = self.menu.as_mut() else {
            return;
        };
        let separator = PopupMenuItem::separator();
        if pos >= 0 && (pos as usize) < menu.number_of_items() {
            menu.insert_item(separator, pos as usize);
        } else {
            menu.add_item(separator);
        }
    }

    fn get_pos_from_id(&self, id: i32) -> i32 {
        self.id_pos_map.get(&id).copied().unwrap_or(-1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_starts_unselected_and_updates_on_item_selection() {
        let mut target = VlcPopupMenuTarget::new();
        assert_eq!(target.selected_tag(), NO_SELECTED_TAG);

        let item = PopupMenuItem::new("Play", 42);
        target.menu_item_selected(&item);
        assert_eq!(target.selected_tag(), 42);

        let separator = PopupMenuItem::separator();
        target.menu_item_selected(&separator);
        assert_eq!(target.selected_tag(), 42);
    }

    #[test]
    fn add_item_inserts_or_appends_and_tracks_id_pos_map() {
        let mut popup = MacOSXPopup::new(1);
        popup.add_item("First", 10);
        popup.add_item("Third", 30);
        // pos == 1 is within 0..2, so inserted at index 1 with pos value 1
        popup.add_item("Middle", 1);

        let menu = popup.menu().expect("menu should exist");
        assert_eq!(menu.number_of_items(), 3);
        assert_eq!(menu.item_at(0).unwrap().title, "First");
        assert_eq!(menu.item_at(1).unwrap().title, "Middle");
        assert_eq!(menu.item_at(2).unwrap().title, "Third");

        assert_eq!(popup.get_pos_from_id(0), 10);
        assert_eq!(popup.get_pos_from_id(1), 1);
        assert_eq!(popup.get_pos_from_id(99), -1);
    }

    #[test]
    fn add_separator_inserts_without_modifying_id_pos_map() {
        let mut popup = MacOSXPopup::new(7);
        popup.add_item("Open", 5);
        popup.add_separator(0);
        popup.add_separator(-1);

        let menu = popup.menu().expect("menu should exist");
        assert_eq!(menu.number_of_items(), 3);
        assert!(menu.item_at(0).unwrap().is_separator);
        assert_eq!(menu.item_at(1).unwrap().title, "Open");
        assert!(menu.item_at(2).unwrap().is_separator);

        // Only index 0 was recorded in id_pos_map when "Open" was added initially
        assert_eq!(popup.get_pos_from_id(0), 5);
        assert_eq!(popup.get_pos_from_id(2), -1);
    }

    #[test]
    fn show_flips_y_coordinate_and_dispatches_evt_menu_for_key_window() {
        let mut host = PopupHostContext {
            screen_height: 900,
            key_window: Some(0xABCD),
            window_map: HashMap::new(),
        };
        host.window_map.insert(0xABCD, 17);

        let mut popup = MacOSXPopup::with_context(3, host);
        popup.add_item("Preferences", 12);

        let mut observed_loc = None;
        let evt = popup.show_with_presenter(120, 250, |menu, loc, target| {
            observed_loc = Some(loc);
            assert!(menu.is_tracking());
            let item = menu.item_at(0).unwrap().clone();
            target.menu_item_selected(&item);
        });

        assert_eq!(observed_loc, Some(PopupPoint::new(120, 650)));
        assert_eq!(evt, Some(EvtMenu::new(3, 17, 12)));
        assert_eq!(popup.dispatched_events(), &[EvtMenu::new(3, 17, 12)]);
        assert!(!popup.menu().unwrap().is_tracking());
    }

    #[test]
    fn show_without_selection_or_mapped_window_does_not_dispatch_and_hide_cancels() {
        let mut popup = MacOSXPopup::new(9);
        popup.add_item("Quit", 4);

        // Hide cancels tracking without panicking
        popup.show_with_presenter(10, 20, |menu, _loc, _target| {
            assert!(menu.is_tracking());
            menu.cancel_tracking();
            assert!(!menu.is_tracking());
        });
        assert!(popup.dispatched_events().is_empty());

        // Selection with no mapped key window does not dispatch
        let evt = popup.show_with_presenter(10, 20, |menu, _loc, target| {
            target.menu_item_selected(menu.item_at(0).unwrap());
        });
        assert_eq!(evt, None);
        assert!(popup.dispatched_events().is_empty());

        popup.hide();
        popup.destroy();
        assert_eq!(popup.try_add_item("AfterDestroy", 0), Err(VlcError::NoObj));
    }
}
