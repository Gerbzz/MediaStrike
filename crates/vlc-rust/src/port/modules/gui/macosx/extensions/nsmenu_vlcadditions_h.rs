//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/extensions/NSMenu+VLCAdditions.h`
//!
//! Upstream file: `NSMenu+ItemAddition.h: MacOS X interface module`
//! Copyright (C) 2020 VLC authors and VideoLAN
//! Author: Felix Paul Kühne <fkuehne at videolan dot org>
//!
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later; MediaStrike dual provenance
//! LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;

/// macOS major version where `NSMenu.itemArray` became directly writable.
pub const MACOS_ITEM_ARRAY_WRITABLE_MIN_MAJOR: u32 = 10;

/// macOS minor version where `NSMenu.itemArray` became directly writable (10.14+).
pub const MACOS_ITEM_ARRAY_WRITABLE_MIN_MINOR: u32 = 14;

/// Pure-Rust representation of AppKit `NSMenuItem` used by `NSMenu (VLCAdditions)`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsMenuItem {
    /// Display title of the menu item.
    pub title: String,
    /// Optional selector / action identifier triggered when activated.
    pub action: Option<String>,
    /// Keyboard shortcut string (empty if none).
    pub key_equivalent: String,
    /// Application-defined integer tag.
    pub tag: isize,
    /// Whether the menu item is enabled for user interaction.
    pub enabled: bool,
    /// Whether this entry acts as a visual separator item.
    pub is_separator: bool,
    /// Optional typed value analogous to `representedObject`.
    pub represented_object: Option<VlcValue>,
    /// Optional nested submenu attached to this item.
    pub submenu: Option<Box<NsMenu>>,
}

impl NsMenuItem {
    /// Creates a standard enabled menu item with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            action: None,
            key_equivalent: String::new(),
            tag: 0,
            enabled: true,
            is_separator: false,
            represented_object: None,
            submenu: None,
        }
    }

    /// Creates a menu item with title, optional action selector, and key equivalent.
    pub fn with_action(
        title: impl Into<String>,
        action: Option<impl Into<String>>,
        key_equivalent: impl Into<String>,
    ) -> Self {
        Self {
            title: title.into(),
            action: action.map(Into::into),
            key_equivalent: key_equivalent.into(),
            tag: 0,
            enabled: true,
            is_separator: false,
            represented_object: None,
            submenu: None,
        }
    }

    /// Creates a separator menu item (`[NSMenuItem separatorItem]`).
    pub fn separator() -> Self {
        Self {
            title: String::new(),
            action: None,
            key_equivalent: String::new(),
            tag: 0,
            enabled: false,
            is_separator: true,
            represented_object: None,
            submenu: None,
        }
    }

    /// Assigns an integer tag and returns the updated item.
    pub fn with_tag(mut self, tag: isize) -> Self {
        self.tag = tag;
        self
    }

    /// Sets the enabled state and returns the updated item.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Attaches a `VlcValue` as the item's represented object.
    pub fn with_represented_object(mut self, value: VlcValue) -> Self {
        self.represented_object = Some(value);
        self
    }

    /// Attaches a submenu to this menu item.
    pub fn with_submenu(mut self, submenu: NsMenu) -> Self {
        self.submenu = Some(Box::new(submenu));
        self
    }
}

/// Pure-Rust representation of AppKit `NSMenu`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsMenu {
    /// Title of the menu.
    pub title: String,
    /// Ordered list of menu items (`itemArray`).
    items: Vec<NsMenuItem>,
    /// Mirrors `NSMenu.autoenablesItems` (defaults to `true` in AppKit).
    pub autoenables_items: bool,
}

impl NsMenu {
    /// Creates an empty menu with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            items: Vec::new(),
            autoenables_items: true,
        }
    }

    /// Appends a single menu item (`-[NSMenu addItem:]`).
    pub fn add_item(&mut self, item: NsMenuItem) {
        self.items.push(item);
    }

    /// Inserts a menu item at `index` (`-[NSMenu insertItem:atIndex:]`).
    pub fn insert_item(&mut self, item: NsMenuItem, index: usize) -> VlcResult<()> {
        if index > self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "menu item index {index} out of bounds (len {})",
                self.items.len()
            )));
        }
        self.items.insert(index, item);
        Ok(())
    }

    /// Returns a read-only view of the menu items (`-[NSMenu itemArray]`).
    pub fn item_array(&self) -> &[NsMenuItem] {
        &self.items
    }

    /// Returns the number of items in the menu (`-[NSMenu numberOfItems]`).
    pub fn number_of_items(&self) -> usize {
        self.items.len()
    }

    /// Returns the item at `index`, if present (`-[NSMenu itemAtIndex:]`).
    pub fn item_at(&self, index: usize) -> Option<&NsMenuItem> {
        self.items.get(index)
    }

    /// Returns the first item matching `tag` (`-[NSMenu itemWithTag:]`).
    pub fn item_with_tag(&self, tag: isize) -> Option<&NsMenuItem> {
        self.items.iter().find(|item| item.tag == tag)
    }

    /// Returns the first non-separator item matching `title` (`-[NSMenu itemWithTitle:]`).
    pub fn item_with_title(&self, title: &str) -> Option<&NsMenuItem> {
        self.items
            .iter()
            .find(|item| !item.is_separator && item.title == title)
    }

    /// Removes all items from the menu (`-[NSMenu removeAllItems]`).
    pub fn remove_all_items(&mut self) {
        self.items.clear();
    }
}

/// Objective-C type alias matching `NSMenu`.
pub type NSMenu = NsMenu;

/// Objective-C type alias matching `NSMenuItem`.
pub type NSMenuItem = NsMenuItem;

/// Extension trait corresponding to `@interface NSMenu (VLCAdditions)`.
///
/// Upstream note: `NSMenu`'s property `itemArray` becomes writable in macOS 10.14
/// and above only, so `addMenuItemsFromArray:` is provided as a convenience
/// method to append multiple entries in order.
pub trait NsMenuVlcAdditions {
    /// Appends all entries from `array` in order (`-[NSMenu addMenuItemsFromArray:]`).
    fn add_menu_items_from_array(&mut self, array: &[NsMenuItem]);

    /// Appends all entries from an optional slice, treating `None` as a no-op
    /// (matching the upstream `if (!array) return;` guard for Objective-C `nil`).
    fn add_menu_items_from_optional_array(&mut self, array: Option<&[NsMenuItem]>) {
        if let Some(items) = array {
            self.add_menu_items_from_array(items);
        }
    }

    /// Appends owned menu items from any iterator without cloning.
    fn add_menu_items_from_iter<I>(&mut self, items: I)
    where
        I: IntoIterator<Item = NsMenuItem>;
}

impl NsMenuVlcAdditions for NsMenu {
    fn add_menu_items_from_array(&mut self, array: &[NsMenuItem]) {
        self.items.reserve(array.len());
        for item in array {
            self.add_item(item.clone());
        }
    }

    fn add_menu_items_from_iter<I>(&mut self, items: I)
    where
        I: IntoIterator<Item = NsMenuItem>,
    {
        for item in items {
            self.add_item(item);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_menu_items_from_array_preserves_order_and_existing_items() {
        let mut menu = NsMenu::new("Playback");
        menu.add_item(NsMenuItem::new("Play").with_tag(1));

        let batch = [
            NsMenuItem::with_action("Pause", Some("pause:"), " "),
            NsMenuItem::separator(),
            NsMenuItem::new("Stop")
                .with_tag(3)
                .with_represented_object(VlcValue::Int(42)),
        ];

        menu.add_menu_items_from_array(&batch);

        assert_eq!(menu.number_of_items(), 4);
        let items = menu.item_array();
        assert_eq!(items[0].title, "Play");
        assert_eq!(items[1].title, "Pause");
        assert_eq!(items[1].action.as_deref(), Some("pause:"));
        assert_eq!(items[1].key_equivalent, " ");
        assert!(items[2].is_separator);
        assert_eq!(items[3].title, "Stop");
        assert_eq!(items[3].represented_object, Some(VlcValue::Int(42)));
        assert_eq!(menu.item_with_tag(3).map(|i| i.title.as_str()), Some("Stop"));
    }

    #[test]
    fn add_menu_items_from_optional_array_handles_none_and_empty() {
        let mut menu = NsMenu::new("File");
        menu.add_item(NsMenuItem::new("Open"));

        menu.add_menu_items_from_optional_array(None);
        menu.add_menu_items_from_array(&[]);
        assert_eq!(menu.number_of_items(), 1);

        let extra = [NsMenuItem::new("Close")];
        menu.add_menu_items_from_optional_array(Some(&extra));
        assert_eq!(menu.number_of_items(), 2);
        assert_eq!(menu.item_at(1).map(|i| i.title.as_str()), Some("Close"));
    }

    #[test]
    fn insert_and_lookup_edge_cases_and_macos_version_constants() {
        assert_eq!(MACOS_ITEM_ARRAY_WRITABLE_MIN_MAJOR, 10);
        assert_eq!(MACOS_ITEM_ARRAY_WRITABLE_MIN_MINOR, 14);

        let mut menu: NSMenu = NSMenu::new("Audio");
        menu.add_menu_items_from_iter(vec![
            NSMenuItem::new("Mute"),
            NSMenuItem::separator(),
            NSMenuItem::new("Volume Up"),
        ]);

        assert!(menu.insert_item(NSMenuItem::new("Volume Down"), 2).is_ok());
        assert_eq!(menu.number_of_items(), 4);
        assert!(matches!(
            menu.insert_item(NSMenuItem::new("Invalid"), 99),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(menu.item_with_title("").is_none());
        assert_eq!(
            menu.item_with_title("Volume Down").map(|i| i.title.as_str()),
            Some("Volume Down")
        );

        menu.remove_all_items();
        assert_eq!(menu.number_of_items(), 0);
    }
}
