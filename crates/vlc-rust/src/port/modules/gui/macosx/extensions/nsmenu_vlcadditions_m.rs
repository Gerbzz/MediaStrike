//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSMenu+VLCAdditions.m`
//! (and its companion declaration in `NSMenu+VLCAdditions.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/extensions/NSMenu+VLCAdditions.m`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - Author: Felix Paul Kühne `<fkuehne at videolan dot org>`
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!
//! On macOS prior to 10.14, `NSMenu.itemArray` was read-only, so VLC's macOS
//! interface module added a category method `-[NSMenu(VLCAdditions) addMenuItemsFromArray:]`
//! that safely ignores `nil` arrays and appends each `NSMenuItem` in order.

use crate::prelude::*;

/// Pure-Rust representation of a macOS Cocoa `NSMenuItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsMenuItem {
    pub title: String,
    pub action: Option<String>,
    pub key_equivalent: String,
    pub tag: isize,
    pub enabled: bool,
    pub is_separator: bool,
    pub represented_object: Option<VlcValue>,
}

impl Default for NsMenuItem {
    fn default() -> Self {
        Self {
            title: String::new(),
            action: None,
            key_equivalent: String::new(),
            tag: 0,
            enabled: true,
            is_separator: false,
            represented_object: None,
        }
    }
}

impl NsMenuItem {
    /// Creates a new menu item mirroring `-[NSMenuItem initWithTitle:action:keyEquivalent:]`.
    pub fn new(
        title: impl Into<String>,
        action: Option<String>,
        key_equivalent: impl Into<String>,
    ) -> Self {
        Self {
            title: title.into(),
            action,
            key_equivalent: key_equivalent.into(),
            tag: 0,
            enabled: true,
            is_separator: false,
            represented_object: None,
        }
    }

    /// Creates a separator menu item mirroring `+[NSMenuItem separatorItem]`.
    pub fn separator() -> Self {
        Self {
            title: String::new(),
            action: None,
            key_equivalent: String::new(),
            tag: 0,
            enabled: false,
            is_separator: true,
            represented_object: None,
        }
    }

    /// Sets the integer tag on the menu item and returns `self`.
    pub fn with_tag(mut self, tag: isize) -> Self {
        self.tag = tag;
        self
    }

    /// Sets whether the menu item is enabled and returns `self`.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Associates a typed VLC value with the menu item (`representedObject`).
    pub fn with_represented_object(mut self, value: VlcValue) -> Self {
        self.represented_object = Some(value);
        self
    }
}

/// Pure-Rust representation of a macOS Cocoa `NSMenu`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NsMenu {
    title: String,
    items: Vec<NsMenuItem>,
}

impl NsMenu {
    /// Creates a new empty menu with the given title (`-[NSMenu initWithTitle:]`).
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            items: Vec::new(),
        }
    }

    /// Returns the menu's title (`-[NSMenu title]`).
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Sets the menu's title (`-[NSMenu setTitle:]`).
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    /// Appends a single menu item (`-[NSMenu addItem:]`).
    pub fn add_item(&mut self, item: NsMenuItem) {
        self.items.push(item);
    }

    /// Inserts a menu item at `index` (`-[NSMenu insertItem:atIndex:]`).
    pub fn insert_item(&mut self, item: NsMenuItem, index: usize) -> VlcResult<()> {
        if index > self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "menu item index {index} out of bounds for length {}",
                self.items.len()
            )));
        }
        self.items.insert(index, item);
        Ok(())
    }

    /// Returns an immutable slice of all items in the menu (`-[NSMenu itemArray]`).
    pub fn item_array(&self) -> &[NsMenuItem] {
        &self.items
    }

    /// Returns the number of items in the menu (`-[NSMenu numberOfItems]`).
    pub fn number_of_items(&self) -> usize {
        self.items.len()
    }

    /// Returns a reference to the item at `index`, if present (`-[NSMenu itemAtIndex:]`).
    pub fn item_at_index(&self, index: usize) -> Option<&NsMenuItem> {
        self.items.get(index)
    }

    /// Removes all items from the menu (`-[NSMenu removeAllItems]`).
    pub fn remove_all_items(&mut self) {
        self.items.clear();
    }

    /// Appends all owned items yielded by `items` in order.
    pub fn add_menu_items_from_iter<I>(&mut self, items: I)
    where
        I: IntoIterator<Item = NsMenuItem>,
    {
        for item in items {
            self.add_item(item);
        }
    }
}

/// Extension trait porting Objective-C category `NSMenu (VLCAdditions)`.
pub trait NsMenuVlcAdditions {
    /// Adds every item from `array` to the receiver via `add_item` in order.
    ///
    /// Mirrors `-[NSMenu(VLCAdditions) addMenuItemsFromArray:]`:
    /// if `array` is `None` (equivalent to `nil`), this returns immediately
    /// without modifying the menu.
    fn add_menu_items_from_array(&mut self, array: Option<&[NsMenuItem]>);
}

impl NsMenuVlcAdditions for NsMenu {
    fn add_menu_items_from_array(&mut self, array: Option<&[NsMenuItem]>) {
        let Some(items) = array else {
            return;
        };

        for item in items {
            self.add_item(item.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_menu_items_from_nil_is_noop() {
        let mut menu = NsMenu::new("Playback");
        menu.add_item(NsMenuItem::new("Play", Some("play:".into()), " "));
        let before = menu.item_array().to_vec();

        menu.add_menu_items_from_array(None);

        assert_eq!(menu.number_of_items(), 1);
        assert_eq!(menu.item_array(), before.as_slice());
    }

    #[test]
    fn add_menu_items_from_array_preserves_order_and_existing_items() {
        let mut menu = NsMenu::new("Audio");
        let existing = NsMenuItem::new("Mute", Some("mute:".into()), "m").with_tag(1);
        menu.add_item(existing.clone());

        let batch = vec![
            NsMenuItem::separator(),
            NsMenuItem::new("Increase Volume", Some("volumeUp:".into()), "+")
                .with_tag(2)
                .with_represented_object(VlcValue::Int(5)),
            NsMenuItem::new("Decrease Volume", Some("volumeDown:".into()), "-")
                .with_tag(3)
                .with_enabled(true),
        ];

        menu.add_menu_items_from_array(Some(&batch));

        assert_eq!(menu.number_of_items(), 4);
        assert_eq!(menu.item_at_index(0), Some(&existing));
        assert!(menu.item_at_index(1).is_some_and(|i| i.is_separator));
        assert_eq!(
            menu.item_at_index(2).and_then(|i| i.represented_object.as_ref()),
            Some(&VlcValue::Int(5))
        );
        assert_eq!(
            menu.item_at_index(3).map(|i| i.title.as_str()),
            Some("Decrease Volume")
        );
    }

    #[test]
    fn add_empty_array_and_bounds_checked_insert() {
        let mut menu = NsMenu::new("Video");
        menu.add_menu_items_from_array(Some(&[]));
        assert_eq!(menu.number_of_items(), 0);

        let err = menu
            .insert_item(NsMenuItem::new("Fullscreen", None, "f"), 1)
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        menu.insert_item(NsMenuItem::new("Fullscreen", None, "f"), 0)
            .expect("index 0 on empty menu must succeed");
        assert_eq!(menu.number_of_items(), 1);
    }
}
