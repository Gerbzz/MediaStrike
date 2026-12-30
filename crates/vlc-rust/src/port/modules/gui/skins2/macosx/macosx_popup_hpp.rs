//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_popup.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/macosx/macosx_popup.hpp`
//! - Copyright (C) 2026 the VideoLAN team
//! - Authors: Fletcher Holt <fletcherholt649@gmail.com>, Felix Paul Kühne <fkuehne@videolan.org>
//! - License: GPL-2.0-or-later (within VLC / MediaStrike LGPL-2.1-or-later & GPL-2.0-or-later codebase)

use std::collections::BTreeMap;

use crate::prelude::*;

/// Pure-Rust representation of a skins2 `OSPopup` interface (`os_popup.hpp`).
pub trait OsPopup {
    /// Show the popup menu at the given absolute screen coordinates `(x_pos, y_pos)`.
    fn show(&mut self, x_pos: i32, y_pos: i32);

    /// Hide the popup menu (cancel active menu tracking).
    fn hide(&mut self);

    /// Append or insert a new menu item with the given label and skins2 position `pos`.
    fn add_item(&mut self, label: &str, pos: i32);

    /// Create a separator menu item at `pos` (or append if out of bounds).
    fn add_separator(&mut self, pos: i32);

    /// Return the skins2 position associated with the menu item identified by `id`,
    /// or `-1` if no such item ID is present.
    fn get_pos_from_id(&self, id: i32) -> i32;
}

/// Pure-Rust model of an Objective-C `NSMenuItem` entry inside `MacOSXPopup`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NsMenuItem {
    /// Item title (empty for separator items).
    pub title: String,
    /// Tag assigned to the item (stores the skins2 `pos` value).
    pub tag: i32,
    /// Whether the item is enabled.
    pub enabled: bool,
    /// Whether this entry is a menu separator (`[NSMenuItem separatorItem]`).
    pub is_separator: bool,
}

impl NsMenuItem {
    /// Construct a standard enabled menu item with the given title and tag.
    pub fn new(title: impl Into<String>, tag: i32) -> Self {
        Self {
            title: title.into(),
            tag,
            enabled: true,
            is_separator: false,
        }
    }

    /// Construct a separator menu item.
    pub fn separator() -> Self {
        Self {
            title: String::new(),
            tag: -1,
            enabled: false,
            is_separator: true,
        }
    }
}

/// Pure-Rust model of an Objective-C `NSMenu` managed by `MacOSXPopup`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NsMenu {
    pub title: String,
    pub autoenables_items: bool,
    pub items: Vec<NsMenuItem>,
    pub is_tracking: bool,
    pub last_location: Option<(i32, i32)>,
}

impl Default for NsMenu {
    fn default() -> Self {
        Self::new("")
    }
}

impl NsMenu {
    /// Create a new `NsMenu` with `autoenables_items = false`, matching `MacOSXPopup`.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            autoenables_items: false,
            items: Vec::new(),
            is_tracking: false,
            last_location: None,
        }
    }

    /// Number of items currently in the menu (`[NSMenu numberOfItems]`).
    pub fn number_of_items(&self) -> usize {
        self.items.len()
    }

    /// Insert an item at `index` if `0 <= index < number_of_items`, or append otherwise.
    /// Returns the resulting index of the inserted/appended item.
    pub fn insert_or_append(&mut self, item: NsMenuItem, pos: i32) -> usize {
        if pos >= 0 && (pos as usize) < self.items.len() {
            let idx = pos as usize;
            self.items.insert(idx, item);
            idx
        } else {
            self.items.push(item);
            self.items.len() - 1
        }
    }

    /// Cancel active popup menu tracking (`[NSMenu cancelTracking]`).
    pub fn cancel_tracking(&mut self) {
        self.is_tracking = false;
    }
}

/// Pure-Rust model of `VLCPopupMenuTarget` (captures selected item tag on activation).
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
    /// Initialize target with `selected_tag = -1`.
    pub const fn new() -> Self {
        Self { selected_tag: -1 }
    }

    /// Return the currently recorded selected tag (`-1` if none selected).
    pub const fn selected_tag(&self) -> i32 {
        self.selected_tag
    }

    /// Set the selected tag explicitly (used e.g. to reset to `-1` before showing).
    pub fn set_selected_tag(&mut self, tag: i32) {
        self.selected_tag = tag;
    }

    /// Handle menu item activation (`- (void)menuItemSelected:(id)sender`).
    pub fn menu_item_selected(&mut self, sender: &NsMenuItem) {
        if !sender.is_separator && sender.enabled {
            self.selected_tag = sender.tag;
        }
    }
}

/// macOS implementation of `OSPopup` (`MacOSXPopup` in `macosx_popup.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MacOSXPopup {
    /// Opaque interface handle (`intf_thread_t *`).
    intf_id: usize,
    /// The popup menu (`NSMenu *m_pMenu`).
    menu: NsMenu,
    /// Menu action target (`VLCPopupMenuTarget *m_pTarget`).
    target: VlcPopupMenuTarget,
    /// Map of item IDs (menu indices) to skins2 positions (`std::map<int, int> m_idPosMap`).
    id_pos_map: BTreeMap<i32, i32>,
    /// Logical main-screen height used when converting top-left skins2 Y to Cocoa bottom-left Y.
    screen_height: i32,
    /// Timestamp of the last `show` invocation in VLC ticks (`VlcTick`).
    last_shown_tick: VlcTick,
}

impl MacOSXPopup {
    /// Construct a new `MacOSXPopup` bound to the given VLC interface ID (`intf_thread_t *pIntf`).
    pub fn new(intf_id: usize) -> Self {
        Self {
            intf_id,
            menu: NsMenu::new(""),
            target: VlcPopupMenuTarget::new(),
            id_pos_map: BTreeMap::new(),
            screen_height: 0,
            last_shown_tick: VLC_TICK_INVALID,
        }
    }

    /// Construct a `MacOSXPopup` with an explicit main-screen height for coordinate flipping.
    pub fn with_screen_height(intf_id: usize, screen_height: i32) -> VlcResult<Self> {
        if screen_height < 0 {
            return Err(VlcError::InvalidArg(
                "screen_height must be non-negative".to_string(),
            ));
        }
        let mut popup = Self::new(intf_id);
        popup.screen_height = screen_height;
        Ok(popup)
    }

    /// Return the associated VLC interface identifier.
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Read-only access to the underlying `NsMenu`.
    pub const fn menu(&self) -> &NsMenu {
        &self.menu
    }

    /// Read-only access to the `VlcPopupMenuTarget`.
    pub const fn target(&self) -> &VlcPopupMenuTarget {
        &self.target
    }

    /// Read-only access to the `id -> pos` map (`m_idPosMap`).
    pub const fn id_pos_map(&self) -> &BTreeMap<i32, i32> {
        &self.id_pos_map
    }

    /// Convert a top-left skins2 `(x_pos, y_pos)` coordinate into Cocoa screen coordinates
    /// (`y = screen_height - y_pos`) when `screen_height > 0`, or preserve `y_pos` otherwise.
    pub const fn to_cocoa_location(&self, x_pos: i32, y_pos: i32) -> (i32, i32) {
        let y = if self.screen_height > 0 {
            self.screen_height.saturating_sub(y_pos)
        } else {
            y_pos
        };
        (x_pos, y)
    }

    /// Simulate selecting the menu item at `index`, updating `VlcPopupMenuTarget` and
    /// returning the selected tag if a valid enabled non-separator item was triggered.
    pub fn trigger_item(&mut self, index: usize) -> Option<i32> {
        let item = self.menu.items.get(index)?;
        self.target.menu_item_selected(item);
        self.menu.cancel_tracking();
        if self.target.selected_tag() >= 0 {
            Some(self.target.selected_tag())
        } else {
            None
        }
    }

    /// Return the timestamp (`VlcTick`) of the last `show` call.
    pub const fn last_shown_tick(&self) -> VlcTick {
        self.last_shown_tick
    }

    /// Record a show timestamp (`VlcTick`).
    pub fn set_last_shown_tick(&mut self, tick: VlcTick) {
        self.last_shown_tick = tick;
    }
}

impl Default for MacOSXPopup {
    fn default() -> Self {
        Self::new(0)
    }
}

impl OsPopup for MacOSXPopup {
    fn show(&mut self, x_pos: i32, y_pos: i32) {
        self.target.set_selected_tag(-1);
        let location = self.to_cocoa_location(x_pos, y_pos);
        self.menu.last_location = Some(location);
        self.menu.is_tracking = true;
        if self.last_shown_tick == VLC_TICK_INVALID {
            self.last_shown_tick = VLC_TICK_0;
        }
    }

    fn hide(&mut self) {
        self.menu.cancel_tracking();
    }

    fn add_item(&mut self, label: &str, pos: i32) {
        let item = NsMenuItem::new(label, pos);
        let idx = self.menu.insert_or_append(item, pos);
        self.id_pos_map.insert(idx as i32, pos);
    }

    fn add_separator(&mut self, pos: i32) {
        let separator = NsMenuItem::separator();
        self.menu.insert_or_append(separator, pos);
    }

    fn get_pos_from_id(&self, id: i32) -> i32 {
        self.id_pos_map.get(&id).copied().unwrap_or(-1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_items_separators_and_lookup_pos() {
        let mut popup = MacOSXPopup::new(42);
        assert_eq!(popup.intf_id(), 42);
        assert!(!popup.menu().autoenables_items);
        assert_eq!(popup.get_pos_from_id(0), -1);

        popup.add_item("Play", 0);
        popup.add_item("Pause", 1);
        popup.add_separator(2);
        popup.add_item("Quit", 10);

        assert_eq!(popup.menu().number_of_items(), 4);
        assert_eq!(popup.get_pos_from_id(0), 0);
        assert_eq!(popup.get_pos_from_id(1), 1);
        assert!(popup.menu().items[2].is_separator);
        assert_eq!(popup.get_pos_from_id(2), -1);
        assert_eq!(popup.get_pos_from_id(3), 10);
    }

    #[test]
    fn insert_at_existing_position_and_trigger_selection() {
        let mut popup = MacOSXPopup::new(1);
        popup.add_item("First", 0);
        popup.add_item("Third", 2);
        // Insert at index 1 (between First and Third)
        popup.add_item("Second", 1);

        assert_eq!(popup.menu().items[0].title, "First");
        assert_eq!(popup.menu().items[1].title, "Second");
        assert_eq!(popup.menu().items[2].title, "Third");
        assert_eq!(popup.get_pos_from_id(1), 1);

        popup.show(120, 240);
        assert!(popup.menu().is_tracking);
        assert_eq!(popup.target().selected_tag(), -1);

        let selected = popup.trigger_item(1);
        assert_eq!(selected, Some(1));
        assert_eq!(popup.target().selected_tag(), 1);
        assert!(!popup.menu().is_tracking);
    }

    #[test]
    fn show_hide_and_cocoa_coordinate_conversion() {
        assert!(MacOSXPopup::with_screen_height(1, -10).is_err());

        let mut popup = MacOSXPopup::with_screen_height(7, 1080).expect("valid height");
        popup.show(300, 200);
        assert!(popup.menu().is_tracking);
        assert_eq!(popup.menu().last_location, Some((300, 880)));
        assert_eq!(popup.last_shown_tick(), VLC_TICK_0);

        popup.hide();
        assert!(!popup.menu().is_tracking);
    }

    #[test]
    fn separator_cannot_be_selected_by_target() {
        let mut popup = MacOSXPopup::new(0);
        popup.add_separator(0);
        popup.show(10, 10);

        assert_eq!(popup.trigger_item(0), None);
        assert_eq!(popup.target().selected_tag(), -1);
    }
}
