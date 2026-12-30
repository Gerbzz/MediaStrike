//! Pure-Rust port of `videolan/vlc` header `modules/gui/skins2/x11/x11_popup.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/x11/x11_popup.hpp`
//! - Copyright (C) 2003 the VideoLAN team (Olivier Teulière)
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use crate::prelude::*;

/// Lightweight descriptor representing an upstream `intf_thread_t` handle.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IntfThreadRef {
    /// Opaque interface thread identifier.
    pub id: usize,
    /// Human-readable interface module name (for example, `"skins2"`).
    pub module_name: String,
}

impl IntfThreadRef {
    /// Create a new interface thread reference.
    pub fn new(id: usize, module_name: impl Into<String>) -> Self {
        Self {
            id,
            module_name: module_name.into(),
        }
    }
}

/// Lightweight descriptor representing an upstream `X11Display` reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X11DisplayRef {
    /// X11 display connection string (for example, `":0"`).
    pub display_name: String,
    /// Default X11 screen index.
    pub screen: i32,
    /// Root window XID.
    pub root_window: u64,
}

impl Default for X11DisplayRef {
    fn default() -> Self {
        Self {
            display_name: ":0".to_string(),
            screen: 0,
            root_window: 0,
        }
    }
}

impl X11DisplayRef {
    /// Create a new X11 display descriptor.
    pub fn new(display_name: impl Into<String>, screen: i32, root_window: u64) -> Self {
        Self {
            display_name: display_name.into(),
            screen,
            root_window,
        }
    }
}

/// Kind of entry stored in an [`X11Popup`] menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum X11PopupEntryKind {
    /// Clickable menu item with a display label.
    Item { label: String },
    /// Visual separator dividing menu sections.
    Separator,
}

/// Single entry inside an [`X11Popup`] menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X11PopupEntry {
    /// Unique menu item identifier assigned when added.
    pub id: i32,
    /// Position index associated with this entry.
    pub pos: i32,
    /// Entry payload (labeled item or separator).
    pub kind: X11PopupEntryKind,
}

/// Rust counterpart of the abstract `OSPopup` base class from `os_popup.hpp`.
pub trait OsPopup {
    /// Show the popup menu at the given absolute `(x_pos, y_pos)` screen coordinates.
    fn show(&mut self, x_pos: i32, y_pos: i32);

    /// Hide the popup menu.
    fn hide(&mut self);

    /// Append or insert a new menu item with the given label at `pos`.
    fn add_item(&mut self, label: &str, pos: i32);

    /// Create a dummy menu item (separator) to separate sections at `pos`.
    fn add_separator(&mut self, pos: i32);

    /// Return the position of the item identified by `id`, or `-1` if not found.
    fn get_pos_from_id(&self, id: i32) -> i32;
}

/// X11 implementation of `OSPopup` (`class X11Popup: public OSPopup`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X11Popup {
    intf: IntfThreadRef,
    display: X11DisplayRef,
    visible: bool,
    x_pos: i32,
    y_pos: i32,
    next_id: i32,
    entries: Vec<X11PopupEntry>,
}

impl X11Popup {
    /// Construct a new `X11Popup` bound to `intf` and `display`.
    ///
    /// Mirrors `X11Popup::X11Popup( intf_thread_t *pIntf, X11Display & )`.
    pub fn new(intf: IntfThreadRef, display: X11DisplayRef) -> Self {
        Self {
            intf,
            display,
            visible: false,
            x_pos: 0,
            y_pos: 0,
            next_id: 1,
            entries: Vec::new(),
        }
    }

    /// Return the bound interface thread reference.
    pub fn intf(&self) -> &IntfThreadRef {
        &self.intf
    }

    /// Return the bound X11 display reference.
    pub fn display(&self) -> &X11DisplayRef {
        &self.display
    }

    /// Whether the popup menu is currently visible.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Current `(x, y)` coordinates where the popup was last shown.
    pub fn coords(&self) -> (i32, i32) {
        (self.x_pos, self.y_pos)
    }

    /// Return the popup coordinates as a [`VlcValue::Coords`].
    pub fn coords_value(&self) -> VlcValue {
        VlcValue::Coords {
            x: self.x_pos,
            y: self.y_pos,
        }
    }

    /// Ordered slice of popup menu entries.
    pub fn entries(&self) -> &[X11PopupEntry] {
        &self.entries
    }

    /// Number of entries (items and separators) currently in the popup.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the popup contains no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Look up an entry's position by its assigned item `id`.
    pub fn find_pos_from_id(&self, id: i32) -> Option<i32> {
        self.entries.iter().find(|e| e.id == id).map(|e| e.pos)
    }

    /// Look up an entry by its assigned item `id`.
    pub fn get_entry_by_id(&self, id: i32) -> Option<&X11PopupEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Insert a validated menu item at non-negative `pos`, returning its assigned ID.
    pub fn insert_item_checked(&mut self, label: impl Into<String>, pos: i32) -> VlcResult<i32> {
        if pos < 0 {
            return Err(VlcError::InvalidArg(format!(
                "popup item position must be non-negative, got {pos}"
            )));
        }
        Ok(self.push_entry(
            pos,
            X11PopupEntryKind::Item {
                label: label.into(),
            },
        ))
    }

    /// Insert a validated separator at non-negative `pos`, returning its assigned ID.
    pub fn insert_separator_checked(&mut self, pos: i32) -> VlcResult<i32> {
        if pos < 0 {
            return Err(VlcError::InvalidArg(format!(
                "popup separator position must be non-negative, got {pos}"
            )));
        }
        Ok(self.push_entry(pos, X11PopupEntryKind::Separator))
    }

    /// Show the popup menu at `(x_pos, y_pos)`.
    pub fn show(&mut self, x_pos: i32, y_pos: i32) {
        self.x_pos = x_pos;
        self.y_pos = y_pos;
        self.visible = true;
    }

    /// Hide the popup menu.
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Append or insert a menu item with `label` at `pos`.
    pub fn add_item(&mut self, label: &str, pos: i32) {
        let effective_pos = self.normalize_pos(pos);
        self.push_entry(
            effective_pos,
            X11PopupEntryKind::Item {
                label: label.to_string(),
            },
        );
    }

    /// Create a separator entry at `pos`.
    pub fn add_separator(&mut self, pos: i32) {
        let effective_pos = self.normalize_pos(pos);
        self.push_entry(effective_pos, X11PopupEntryKind::Separator);
    }

    /// Return the position of the item identified by `id`, or `-1` if absent.
    pub fn get_pos_from_id(&self, id: i32) -> i32 {
        self.find_pos_from_id(id).unwrap_or(-1)
    }

    fn normalize_pos(&self, pos: i32) -> i32 {
        if pos < 0 {
            self.entries.len() as i32
        } else {
            pos
        }
    }

    fn push_entry(&mut self, pos: i32, kind: X11PopupEntryKind) -> i32 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let insert_idx = self
            .entries
            .iter()
            .position(|existing| existing.pos > pos)
            .unwrap_or(self.entries.len());
        self.entries.insert(insert_idx, X11PopupEntry { id, pos, kind });
        id
    }
}

impl OsPopup for X11Popup {
    fn show(&mut self, x_pos: i32, y_pos: i32) {
        X11Popup::show(self, x_pos, y_pos);
    }

    fn hide(&mut self) {
        X11Popup::hide(self);
    }

    fn add_item(&mut self, label: &str, pos: i32) {
        X11Popup::add_item(self, label, pos);
    }

    fn add_separator(&mut self, pos: i32) {
        X11Popup::add_separator(self, pos);
    }

    fn get_pos_from_id(&self, id: i32) -> i32 {
        X11Popup::get_pos_from_id(self, id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_popup() -> X11Popup {
        X11Popup::new(
            IntfThreadRef::new(42, "skins2"),
            X11DisplayRef::new(":1", 0, 0x1000),
        )
    }

    #[test]
    fn show_and_hide_update_visibility_and_coords() {
        let mut popup = make_popup();
        assert!(!popup.is_visible());
        assert_eq!(popup.coords(), (0, 0));

        popup.show(120, 340);
        assert!(popup.is_visible());
        assert_eq!(popup.coords(), (120, 340));
        assert_eq!(popup.coords_value(), VlcValue::Coords { x: 120, y: 340 });

        popup.hide();
        assert!(!popup.is_visible());
        assert_eq!(popup.coords(), (120, 340));
    }

    #[test]
    fn add_items_and_separator_preserves_order_and_id_lookup() {
        let mut popup = make_popup();
        let play_id = popup.insert_item_checked("Play", 0).unwrap();
        let stop_id = popup.insert_item_checked("Stop", 2).unwrap();
        let sep_id = popup.insert_separator_checked(1).unwrap();

        assert_eq!(popup.len(), 3);
        assert_eq!(popup.get_pos_from_id(play_id), 0);
        assert_eq!(popup.get_pos_from_id(sep_id), 1);
        assert_eq!(popup.get_pos_from_id(stop_id), 2);
        assert_eq!(popup.get_pos_from_id(999), -1);

        assert_eq!(
            popup.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![play_id, sep_id, stop_id]
        );
        assert_eq!(
            popup.get_entry_by_id(sep_id).map(|e| &e.kind),
            Some(&X11PopupEntryKind::Separator)
        );
    }

    #[test]
    fn trait_object_dispatch_and_validation() {
        let mut popup = make_popup();
        assert!(matches!(
            popup.insert_item_checked("Bad", -1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            popup.insert_separator_checked(-5),
            Err(VlcError::InvalidArg(_))
        ));

        let iface: &mut dyn OsPopup = &mut popup;
        iface.add_item("Open File", -1);
        iface.add_separator(-1);
        iface.add_item("Quit", -1);
        iface.show(15, 25);

        assert_eq!(iface.get_pos_from_id(1), 0);
        assert_eq!(iface.get_pos_from_id(2), 1);
        assert_eq!(iface.get_pos_from_id(3), 2);
        iface.hide();
        assert!(!popup.is_visible());
    }
}
