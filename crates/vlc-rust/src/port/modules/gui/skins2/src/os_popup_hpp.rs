//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/os_popup.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/src/os_popup.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Defines the `OsPopup` interface (mirroring C++ `OSPopup : public SkinObject`)
//! for OS-specific popup context menus in VLC's skins2 module, together with
//! safe Rust base state and an in-memory popup menu model.

use std::collections::HashMap;

use crate::prelude::*;

/// Opaque safe identifier representing an upstream `intf_thread_t *` handle.
pub type IntfHandle = usize;

/// Base trait mirroring upstream `SkinObject` (`modules/gui/skins2/src/skin_common.hpp`).
pub trait SkinObject {
    /// Returns the owning interface handle (`SkinObject::getIntf()`).
    fn get_intf(&self) -> IntfHandle;
}

/// Reusable base state for types implementing [`SkinObject`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SkinObjectState {
    intf: IntfHandle,
}

impl SkinObjectState {
    /// Creates a new `SkinObjectState` bound to the given interface handle.
    pub const fn new(intf: IntfHandle) -> Self {
        Self { intf }
    }

    /// Returns the bound interface handle.
    pub const fn intf(&self) -> IntfHandle {
        self.intf
    }
}

impl SkinObject for SkinObjectState {
    fn get_intf(&self) -> IntfHandle {
        self.intf
    }
}

/// Base trait for OS-specific popup windows, mirroring `OSPopup` in
/// `modules/gui/skins2/src/os_popup.hpp`.
pub trait OsPopup: SkinObject {
    /// Show the popup menu at the given (absolute) screen coordinates.
    ///
    /// Mirrors `virtual void show( int xPos, int yPos ) = 0`.
    fn show(&mut self, x_pos: i32, y_pos: i32);

    /// Hide the popup menu.
    ///
    /// Mirrors `virtual void hide() = 0`.
    fn hide(&mut self);

    /// Append a new menu item with the given label at `pos` in the popup menu.
    ///
    /// Mirrors `virtual void addItem( const std::string &rLabel, int pos ) = 0`.
    fn add_item(&mut self, label: &str, pos: i32);

    /// Create a dummy menu item to separate sections at `pos`.
    ///
    /// Mirrors `virtual void addSeparator( int pos ) = 0`.
    fn add_separator(&mut self, pos: i32);

    /// Return the position of the item identified by the given `id`, or `-1` if
    /// no item matches `id`.
    ///
    /// Mirrors `virtual int getPosFromId( int id ) const = 0`.
    fn get_pos_from_id(&self, id: i32) -> i32;
}

/// Entry kind inside an [`OsPopup`] menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopupEntryKind {
    /// Standard labeled menu item.
    Item { label: String },
    /// Section separator item.
    Separator,
}

/// Recorded popup menu entry pairing an assigned item ID, menu position, and kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopupEntry {
    pub id: i32,
    pub pos: i32,
    pub kind: PopupEntryKind,
}

/// Safe pure-Rust in-memory implementation of [`OsPopup`] and [`SkinObject`].
///
/// Tracks popup visibility, absolute anchor coordinates, menu entries, and the
/// `id -> pos` mapping required by [`OsPopup::get_pos_from_id`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryOsPopup {
    skin: SkinObjectState,
    visible: bool,
    x_pos: i32,
    y_pos: i32,
    next_id: i32,
    entries: Vec<PopupEntry>,
    id_to_pos: HashMap<i32, i32>,
}

impl MemoryOsPopup {
    /// Constructs a new hidden popup menu bound to `intf` (mirrors the
    /// protected `OSPopup( intf_thread_t *pIntf )` constructor).
    pub fn new(intf: IntfHandle) -> Self {
        Self {
            skin: SkinObjectState::new(intf),
            visible: false,
            x_pos: 0,
            y_pos: 0,
            next_id: 1,
            entries: Vec::new(),
            id_to_pos: HashMap::new(),
        }
    }

    /// Returns whether the popup menu is currently visible.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns the last `(x_pos, y_pos)` coordinates passed to [`OsPopup::show`].
    pub const fn coords(&self) -> (i32, i32) {
        (self.x_pos, self.y_pos)
    }

    /// Returns all entries currently registered in the popup menu.
    pub fn entries(&self) -> &[PopupEntry] {
        &self.entries
    }

    /// Checked lookup returning `VlcError::NotFound` when `id` is unknown.
    pub fn checked_pos_from_id(&self, id: i32) -> VlcResult<i32> {
        self.id_to_pos
            .get(&id)
            .copied()
            .ok_or_else(|| VlcError::NotFound(format!("popup item id {id} not found")))
    }

    /// Clears all menu entries and hides the popup menu.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.id_to_pos.clear();
        self.next_id = 1;
        self.visible = false;
    }

    fn allocate_id(&mut self) -> i32 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }
}

impl Default for MemoryOsPopup {
    fn default() -> Self {
        Self::new(0)
    }
}

impl SkinObject for MemoryOsPopup {
    fn get_intf(&self) -> IntfHandle {
        self.skin.get_intf()
    }
}

impl OsPopup for MemoryOsPopup {
    fn show(&mut self, x_pos: i32, y_pos: i32) {
        self.x_pos = x_pos;
        self.y_pos = y_pos;
        self.visible = true;
    }

    fn hide(&mut self) {
        self.visible = false;
    }

    fn add_item(&mut self, label: &str, pos: i32) {
        let id = self.allocate_id();
        self.id_to_pos.insert(id, pos);
        self.entries.push(PopupEntry {
            id,
            pos,
            kind: PopupEntryKind::Item {
                label: label.to_owned(),
            },
        });
    }

    fn add_separator(&mut self, pos: i32) {
        let id = self.allocate_id();
        self.id_to_pos.insert(id, pos);
        self.entries.push(PopupEntry {
            id,
            pos,
            kind: PopupEntryKind::Separator,
        });
    }

    fn get_pos_from_id(&self, id: i32) -> i32 {
        self.id_to_pos.get(&id).copied().unwrap_or(-1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_and_hide_track_visibility_and_coordinates() {
        let mut popup = MemoryOsPopup::new(42);
        assert_eq!(popup.get_intf(), 42);
        assert!(!popup.is_visible());
        assert_eq!(popup.coords(), (0, 0));

        popup.show(320, 240);
        assert!(popup.is_visible());
        assert_eq!(popup.coords(), (320, 240));

        popup.hide();
        assert!(!popup.is_visible());
        assert_eq!(popup.coords(), (320, 240));
    }

    #[test]
    fn add_items_separators_and_lookup_pos_from_id() {
        let mut popup = MemoryOsPopup::default();
        popup.add_item("Play", 0);
        popup.add_separator(1);
        popup.add_item("Quit", 2);

        assert_eq!(popup.entries().len(), 3);
        assert_eq!(
            popup.entries()[0],
            PopupEntry {
                id: 1,
                pos: 0,
                kind: PopupEntryKind::Item {
                    label: "Play".to_string()
                }
            }
        );
        assert_eq!(
            popup.entries()[1],
            PopupEntry {
                id: 2,
                pos: 1,
                kind: PopupEntryKind::Separator
            }
        );
        assert_eq!(popup.get_pos_from_id(1), 0);
        assert_eq!(popup.get_pos_from_id(2), 1);
        assert_eq!(popup.get_pos_from_id(3), 2);
        assert_eq!(popup.get_pos_from_id(999), -1);
    }

    #[test]
    fn checked_lookup_and_clear_reset_state() {
        let mut popup = MemoryOsPopup::new(7);
        popup.add_item("Preferences", 5);
        assert_eq!(popup.checked_pos_from_id(1), Ok(5));
        assert!(matches!(
            popup.checked_pos_from_id(99),
            Err(VlcError::NotFound(_))
        ));

        popup.show(10, 20);
        popup.clear();
        assert!(!popup.is_visible());
        assert!(popup.entries().is_empty());
        assert_eq!(popup.get_pos_from_id(1), -1);
    }
}
