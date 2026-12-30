//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_popup.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/x11/x11_popup.cpp`
//!   (with interface declarations from `modules/gui/skins2/x11/x11_popup.hpp`
//!   and `modules/gui/skins2/src/os_popup.hpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Author: Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC provenance)

use std::collections::BTreeMap;

use crate::prelude::*;

/// Fallback value returned by upstream `X11Popup::getPosFromId` when no item
/// mapping is registered (`return 0;`).
pub const X11_POPUP_DEFAULT_ID_RETURN: i32 = 0;

/// Opaque safe identifier representing an upstream `intf_thread_t *` handle.
pub type IntfHandle = usize;

/// Opaque X11 `Window` identifier (`XID`).
pub type X11Window = u64;

/// Base trait mirroring upstream `SkinObject` (`modules/gui/skins2/src/skin_common.hpp`).
pub trait SkinObject {
    /// Returns the owning interface handle (`SkinObject::getIntf()`).
    fn get_intf(&self) -> IntfHandle;
}

/// Abstract OS popup interface mirroring `OSPopup` in `modules/gui/skins2/src/os_popup.hpp`.
pub trait OsPopup: SkinObject {
    /// Show the popup menu at the given (absolute) coordinates.
    fn show(&mut self, x_pos: i32, y_pos: i32);

    /// Hide the popup menu.
    fn hide(&mut self);

    /// Append or insert a new menu item with the given label at position `pos`.
    fn add_item(&mut self, label: &str, pos: i32);

    /// Create a dummy menu item to separate sections at position `pos`.
    fn add_separator(&mut self, pos: i32);

    /// Return the position of the item identified by the given `id`.
    fn get_pos_from_id(&self, id: i32) -> i32;
}

/// Lightweight safe encapsulation of an X11 display context (`X11Display &rDisplay`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct X11Display {
    /// Synthetic or native display connection handle (`Display *`).
    display_id: usize,
    /// Main parent window ID (`Window m_mainWindow`).
    main_window: X11Window,
    /// Pixel byte size reported by the X11 visual (`m_pixelSize`).
    pixel_size: i32,
}

impl X11Display {
    /// Creates a new `X11Display` descriptor.
    pub const fn new(display_id: usize, main_window: X11Window, pixel_size: i32) -> Self {
        Self {
            display_id,
            main_window,
            pixel_size,
        }
    }

    /// Returns the display identifier (`X11Display::getDisplay()`).
    pub const fn display_id(&self) -> usize {
        self.display_id
    }

    /// Returns the main window handle (`X11Display::getMainWindow()`).
    pub const fn main_window(&self) -> X11Window {
        self.main_window
    }

    /// Returns the pixel size in bytes (`X11Display::getPixelSize()`).
    pub const fn pixel_size(&self) -> i32 {
        self.pixel_size
    }
}

/// Kind of entry stored in an [`X11Popup`] menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum X11PopupEntryKind {
    /// Clickable text menu entry (`addItem`).
    Item { label: String },
    /// Visual section separator (`addSeparator`).
    Separator,
}

/// Single entry registered inside [`X11Popup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X11PopupEntry {
    /// Assigned item identifier.
    pub id: i32,
    /// Logical menu position `pos`.
    pub pos: i32,
    /// Entry payload (label or separator).
    pub kind: X11PopupEntryKind,
}

impl X11PopupEntry {
    /// Returns the item label if this entry is not a separator.
    pub fn label(&self) -> Option<&str> {
        match &self.kind {
            X11PopupEntryKind::Item { label } => Some(label.as_str()),
            X11PopupEntryKind::Separator => None,
        }
    }

    /// Returns `true` if this entry is a separator.
    pub const fn is_separator(&self) -> bool {
        matches!(self.kind, X11PopupEntryKind::Separator)
    }
}

/// X11 implementation of `OSPopup` (`class X11Popup : public OSPopup`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X11Popup {
    /// Owning interface handle (`intf_thread_t *pIntf` passed to `OSPopup`).
    intf: IntfHandle,
    /// Associated X11 display context (`X11Display &rDisplay`).
    display: X11Display,
    /// Whether the popup menu is currently visible.
    visible: bool,
    /// Coordinates passed to the most recent `show(xPos, yPos)` call.
    last_coords: Option<(i32, i32)>,
    /// Next unique menu item identifier to allocate.
    next_id: i32,
    /// Menu entries ordered by logical position `pos`.
    entries: Vec<X11PopupEntry>,
    /// Mapping from assigned item `id` back to logical menu position `pos`.
    id_to_pos: BTreeMap<i32, i32>,
}

impl X11Popup {
    /// Constructs a new `X11Popup` (`X11Popup::X11Popup( intf_thread_t *pIntf, X11Display &rDisplay )`).
    pub fn new(intf: IntfHandle, display: X11Display) -> Self {
        Self {
            intf,
            display,
            visible: false,
            last_coords: None,
            next_id: 1,
            entries: Vec::new(),
            id_to_pos: BTreeMap::new(),
        }
    }

    /// Returns the associated [`X11Display`] reference.
    pub const fn display(&self) -> &X11Display {
        &self.display
    }

    /// Returns whether the popup menu is currently visible.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns the `(x_pos, y_pos)` coordinates from the most recent `show` call, if any.
    pub const fn last_coords(&self) -> Option<(i32, i32)> {
        self.last_coords
    }

    /// Returns the slice of registered menu entries in menu order.
    pub fn entries(&self) -> &[X11PopupEntry] {
        &self.entries
    }

    /// Show the popup menu at the given absolute screen coordinates (`X11Popup::show`).
    pub fn show(&mut self, x_pos: i32, y_pos: i32) {
        self.visible = true;
        self.last_coords = Some((x_pos, y_pos));
    }

    /// Hide the popup menu (`X11Popup::hide`).
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Append/insert a new menu item with `label` at position `pos` (`X11Popup::addItem`).
    pub fn add_item(&mut self, label: &str, pos: i32) {
        let _ = self.insert_entry(
            pos,
            X11PopupEntryKind::Item {
                label: label.to_owned(),
            },
        );
    }

    /// Fallible variant of [`Self::add_item`] validating `pos >= 0` and returning the assigned ID.
    pub fn try_add_item(&mut self, label: &str, pos: i32) -> VlcResult<i32> {
        if pos < 0 {
            return Err(VlcError::InvalidArg(format!(
                "popup item position {pos} must be non-negative"
            )));
        }
        Ok(self.insert_entry(
            pos,
            X11PopupEntryKind::Item {
                label: label.to_owned(),
            },
        ))
    }

    /// Create a dummy menu item to separate sections at position `pos` (`X11Popup::addSeparator`).
    pub fn add_separator(&mut self, pos: i32) {
        let _ = self.insert_entry(pos, X11PopupEntryKind::Separator);
    }

    /// Fallible variant of [`Self::add_separator`] validating `pos >= 0` and returning the assigned ID.
    pub fn try_add_separator(&mut self, pos: i32) -> VlcResult<i32> {
        if pos < 0 {
            return Err(VlcError::InvalidArg(format!(
                "popup separator position {pos} must be non-negative"
            )));
        }
        Ok(self.insert_entry(pos, X11PopupEntryKind::Separator))
    }

    /// Return the position of the item identified by `id` (`X11Popup::getPosFromId`).
    ///
    /// Returns [`X11_POPUP_DEFAULT_ID_RETURN`] (`0`) when `id` is not registered,
    /// preserving upstream `x11_popup.cpp` fallback behavior.
    pub fn get_pos_from_id(&self, id: i32) -> i32 {
        self.id_to_pos
            .get(&id)
            .copied()
            .unwrap_or(X11_POPUP_DEFAULT_ID_RETURN)
    }

    /// Checked lookup returning `VlcError::NotFound` if `id` is unknown.
    pub fn checked_pos_from_id(&self, id: i32) -> VlcResult<i32> {
        self.id_to_pos
            .get(&id)
            .copied()
            .ok_or_else(|| VlcError::NotFound(format!("x11 popup item id {id} not found")))
    }

    /// Clears all menu entries and resets visibility state.
    pub fn clear(&mut self) {
        self.visible = false;
        self.last_coords = None;
        self.entries.clear();
        self.id_to_pos.clear();
        self.next_id = 1;
    }

    fn insert_entry(&mut self, pos: i32, kind: X11PopupEntryKind) -> i32 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.id_to_pos.insert(id, pos);
        let insert_idx = self
            .entries
            .iter()
            .position(|entry| entry.pos > pos)
            .unwrap_or(self.entries.len());
        self.entries
            .insert(insert_idx, X11PopupEntry { id, pos, kind });
        id
    }
}

impl SkinObject for X11Popup {
    fn get_intf(&self) -> IntfHandle {
        self.intf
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

impl Drop for X11Popup {
    /// Mirrors `X11Popup::~X11Popup()`.
    fn drop(&mut self) {
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_binds_intf_and_display_with_hidden_initial_state() {
        let display = X11Display::new(0x10, 0x200, 4);
        let popup = X11Popup::new(42, display);

        assert_eq!(popup.get_intf(), 42);
        assert_eq!(popup.display().display_id(), 0x10);
        assert_eq!(popup.display().main_window(), 0x200);
        assert_eq!(popup.display().pixel_size(), 4);
        assert!(!popup.is_visible());
        assert_eq!(popup.last_coords(), None);
        assert!(popup.entries().is_empty());
        assert_eq!(popup.get_pos_from_id(99), X11_POPUP_DEFAULT_ID_RETURN);
    }

    #[test]
    fn show_and_hide_update_visibility_and_last_coordinates() {
        let mut popup = X11Popup::new(7, X11Display::default());

        popup.show(160, 240);
        assert!(popup.is_visible());
        assert_eq!(popup.last_coords(), Some((160, 240)));

        popup.hide();
        assert!(!popup.is_visible());
        assert_eq!(popup.last_coords(), Some((160, 240)));
    }

    #[test]
    fn items_and_separators_insert_ordered_by_position_and_resolve_ids() {
        let mut popup = X11Popup::new(1, X11Display::default());
        let quit_id = popup.try_add_item("Quit", 3).expect("valid pos");
        let open_id = popup.try_add_item("Open", 0).expect("valid pos");
        let sep_id = popup.try_add_separator(1).expect("valid pos");
        let play_id = popup.try_add_item("Play", 2).expect("valid pos");

        assert_eq!(popup.entries().len(), 4);
        assert_eq!(popup.entries()[0].label(), Some("Open"));
        assert_eq!(popup.entries()[0].pos, 0);
        assert!(popup.entries()[1].is_separator());
        assert_eq!(popup.entries()[1].pos, 1);
        assert_eq!(popup.entries()[2].label(), Some("Play"));
        assert_eq!(popup.entries()[2].pos, 2);
        assert_eq!(popup.entries()[3].label(), Some("Quit"));
        assert_eq!(popup.entries()[3].pos, 3);

        assert_eq!(popup.get_pos_from_id(open_id), 0);
        assert_eq!(popup.get_pos_from_id(sep_id), 1);
        assert_eq!(popup.get_pos_from_id(play_id), 2);
        assert_eq!(popup.get_pos_from_id(quit_id), 3);
        assert_eq!(popup.checked_pos_from_id(quit_id), Ok(3));
        assert!(matches!(
            popup.checked_pos_from_id(999),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(
            popup.try_add_item("Invalid", -1),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn trait_object_dispatch_and_clear_reset_state() {
        let mut popup = X11Popup::new(15, X11Display::new(1, 2, 4));
        {
            let os_popup: &mut dyn OsPopup = &mut popup;
            assert_eq!(os_popup.get_intf(), 15);
            os_popup.add_item("Pause", 4);
            os_popup.add_separator(2);
            os_popup.show(50, 75);
            assert_eq!(os_popup.get_pos_from_id(1), 4);
            os_popup.hide();
        }

        assert!(!popup.is_visible());
        assert_eq!(popup.entries().len(), 2);

        popup.clear();
        assert!(popup.entries().is_empty());
        assert_eq!(popup.last_coords(), None);
        assert_eq!(popup.get_pos_from_id(1), 0);
    }
}
