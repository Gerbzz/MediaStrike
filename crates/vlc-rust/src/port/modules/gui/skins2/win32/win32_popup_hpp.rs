//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_popup.hpp`.
//!
//! Upstream source: `modules/gui/skins2/win32/win32_popup.hpp`
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC provenance).

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// Win32 `TrackPopupMenuEx` alignment and animation flags used by `Win32Popup::show`.
pub const TPM_LEFTALIGN: u32 = 0x0000;
pub const TPM_TOPALIGN: u32 = 0x0000;
pub const TPM_RIGHTBUTTON: u32 = 0x0002;
pub const TPM_HORIZONTAL: u32 = 0x0000;
pub const TPM_NOANIMATION: u32 = 0x4000;

/// Combined `TrackPopupMenuEx` flags used when displaying `Win32Popup`.
pub const WIN32_POPUP_TRACK_FLAGS: u32 =
    TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RIGHTBUTTON | TPM_HORIZONTAL | TPM_NOANIMATION;

/// Win32 window message sent to cancel an active popup menu (`WM_CANCELMODE`).
pub const WM_CANCELMODE: u32 = 0x001F;

/// Win32 `MENUITEMINFO::fMask` and `fType` constants.
pub const MIIM_ID: u32 = 0x0000_0002;
pub const MIIM_STRING: u32 = 0x0000_0040;
pub const MIIM_FTYPE: u32 = 0x0000_0100;
pub const MFT_STRING: u32 = 0x0000_0000;
pub const MFT_SEPARATOR: u32 = 0x0000_0800;

/// Monotonic generator for synthetic `HMENU` handles in pure Rust.
static NEXT_MENU_HANDLE: AtomicUsize = AtomicUsize::new(1);

/// Opaque Win32 window handle (`HWND`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Hwnd(pub usize);

impl Hwnd {
    pub const NULL: Self = Self(0);

    pub const fn new(raw: usize) -> Self {
        Self(raw)
    }

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Opaque Win32 menu handle (`HMENU`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct HMenu(pub usize);

impl HMenu {
    pub const NULL: Self = Self(0);

    pub const fn new(raw: usize) -> Self {
        Self(raw)
    }

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Kind of entry stored in a Win32 popup menu (`MFT_STRING` vs `MFT_SEPARATOR`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopupMenuItemKind {
    /// Clickable text menu entry (`MIIM_ID | MIIM_STRING`).
    Item { label: String },
    /// Visual section separator (`MIIM_FTYPE` with `MFT_SEPARATOR`).
    Separator,
}

/// Single entry inserted into `Win32Popup`'s underlying menu (`MENUITEMINFO`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopupMenuItem {
    /// Menu item identifier (`wID`), equal to the target logical position `pos`.
    pub id: u32,
    /// `MENUITEMINFO::fMask` bitmask.
    pub mask: u32,
    /// `MENUITEMINFO::fType` bitmask.
    pub item_type: u32,
    /// Entry payload (label or separator).
    pub kind: PopupMenuItemKind,
}

impl PopupMenuItem {
    /// Creates a labeled menu item entry (`addItem`).
    pub fn item(id: u32, label: impl Into<String>) -> Self {
        Self {
            id,
            mask: MIIM_ID | MIIM_STRING,
            item_type: MFT_STRING,
            kind: PopupMenuItemKind::Item {
                label: label.into(),
            },
        }
    }

    /// Creates a separator entry (`addSeparator`).
    pub fn separator(id: u32) -> Self {
        Self {
            id,
            mask: MIIM_FTYPE,
            item_type: MFT_SEPARATOR,
            kind: PopupMenuItemKind::Separator,
        }
    }

    /// Returns the item label if this entry is not a separator.
    pub fn label(&self) -> Option<&str> {
        match &self.kind {
            PopupMenuItemKind::Item { label } => Some(label.as_str()),
            PopupMenuItemKind::Separator => None,
        }
    }

    /// Returns `true` if this entry is a separator.
    pub const fn is_separator(&self) -> bool {
        matches!(self.kind, PopupMenuItemKind::Separator)
    }
}

/// Abstract `OSPopup` interface (`modules/gui/skins2/src/os_popup.hpp`).
pub trait OsPopup {
    /// Show the popup menu at the given (absolute) coordinates.
    fn show(&mut self, x_pos: i32, y_pos: i32);

    /// Hide the popup menu.
    fn hide(&mut self);

    /// Append a new menu item with the given label to the popup menu at `pos`.
    fn add_item(&mut self, label: &str, pos: i32);

    /// Create a dummy menu item to separate sections at `pos`.
    fn add_separator(&mut self, pos: i32);

    /// Return the position of the item identified by the given id.
    fn get_pos_from_id(&self, id: i32) -> i32;
}

/// Pure-Rust port of `Win32Popup` (`class Win32Popup: public OSPopup`).
#[derive(Debug)]
pub struct Win32Popup {
    /// Owning interface identifier (`intf_thread_t *pIntf` in `SkinObject`).
    intf_id: u64,
    /// Menu handle (`HMENU m_hMenu`).
    h_menu: HMenu,
    /// Handle of the window which will receive the menu events (`HWND m_hWnd`).
    h_wnd: Hwnd,
    /// Ordered items mirroring Win32 `HMENU` contents (`GetMenuItemCount` / `GetMenuItemID`).
    items: Vec<PopupMenuItem>,
    /// Whether the popup menu is currently displayed.
    visible: bool,
    /// Coordinates of the most recent `show(xPos, yPos)` call.
    last_show_coords: Option<(i32, i32)>,
    /// `TrackPopupMenuEx` flags used on the most recent `show` call.
    last_show_flags: u32,
    /// Number of `WM_CANCELMODE` hide notifications sent to `m_hWnd`.
    cancel_count: u32,
}

impl Win32Popup {
    /// Constructs a new `Win32Popup` (`Win32Popup( intf_thread_t *pIntf, HWND hAssociatedWindow )`).
    pub fn new(intf_id: u64, h_associated_window: Hwnd) -> Self {
        let raw_menu = NEXT_MENU_HANDLE.fetch_add(1, Ordering::Relaxed);
        Self::with_menu_handle(intf_id, h_associated_window, HMenu::new(raw_menu))
    }

    /// Constructs a `Win32Popup` with an explicit `HMenu` handle.
    pub fn with_menu_handle(intf_id: u64, h_associated_window: Hwnd, h_menu: HMenu) -> Self {
        Self {
            intf_id,
            h_menu,
            h_wnd: h_associated_window,
            items: Vec::new(),
            visible: false,
            last_show_coords: None,
            last_show_flags: 0,
            cancel_count: 0,
        }
    }

    /// Returns the owning interface identifier (`SkinObject::getIntf()`).
    pub const fn intf_id(&self) -> u64 {
        self.intf_id
    }

    /// Returns the popup menu handle (`m_hMenu`).
    pub const fn menu_handle(&self) -> HMenu {
        self.h_menu
    }

    /// Returns the associated window handle (`m_hWnd`).
    pub const fn associated_window(&self) -> Hwnd {
        self.h_wnd
    }

    /// Returns whether the popup menu is currently shown.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns the coordinates passed to the last `show` call, if any.
    pub const fn last_show_coords(&self) -> Option<(i32, i32)> {
        self.last_show_coords
    }

    /// Returns the `TrackPopupMenuEx` flags from the last `show` call.
    pub const fn last_show_flags(&self) -> u32 {
        self.last_show_flags
    }

    /// Returns how many times `hide()` has dispatched `WM_CANCELMODE`.
    pub const fn cancel_count(&self) -> u32 {
        self.cancel_count
    }

    /// Returns the current items in menu order.
    pub fn items(&self) -> &[PopupMenuItem] {
        &self.items
    }

    /// Validates that `m_hMenu` is non-null, returning a `VlcResult` for checked callers.
    pub fn check_menu_handle(&self) -> VlcResult<HMenu> {
        if self.h_menu.is_null() {
            Err(VlcError::Generic("CreatePopupMenu failed".to_owned()))
        } else {
            Ok(self.h_menu)
        }
    }

    /// Show the popup menu at the given (absolute) coordinates (`Win32Popup::show`).
    pub fn show(&mut self, x_pos: i32, y_pos: i32) {
        if self.h_menu.is_null() {
            return;
        }
        self.visible = true;
        self.last_show_coords = Some((x_pos, y_pos));
        self.last_show_flags = WIN32_POPUP_TRACK_FLAGS;
    }

    /// Hide the popup menu (`Win32Popup::hide` -> `SendMessage(m_hWnd, WM_CANCELMODE, 0, 0)`).
    pub fn hide(&mut self) {
        self.visible = false;
        self.cancel_count = self.cancel_count.saturating_add(1);
    }

    /// Append/insert a new menu item with the given label at position `pos` (`Win32Popup::addItem`).
    pub fn add_item(&mut self, label: &str, pos: i32) {
        let target_pos = Self::normalize_pos(pos);
        let idx = self.find_insertion_point(target_pos);
        self.items.insert(idx, PopupMenuItem::item(target_pos, label));
    }

    /// Create a dummy menu item to separate sections at position `pos` (`Win32Popup::addSeparator`).
    pub fn add_separator(&mut self, pos: i32) {
        let target_pos = Self::normalize_pos(pos);
        let idx = self.find_insertion_point(target_pos);
        self.items.insert(idx, PopupMenuItem::separator(target_pos));
    }

    /// Return the position of the item identified by the given id (`Win32Popup::getPosFromId`).
    pub const fn get_pos_from_id(&self, id: i32) -> i32 {
        id
    }

    /// Find the item index before which to insert another item so that the newly added item
    /// ends up at logical position `pos` once the whole menu has been built, regardless of
    /// insertion order (`Win32Popup::findInsertionPoint`).
    pub fn find_insertion_point(&self, pos: u32) -> usize {
        let mut i = 0usize;
        while i < self.items.len() && self.items[i].id < pos {
            i += 1;
        }
        i
    }

    const fn normalize_pos(pos: i32) -> u32 {
        if pos < 0 { 0 } else { pos as u32 }
    }
}

impl OsPopup for Win32Popup {
    fn show(&mut self, x_pos: i32, y_pos: i32) {
        Win32Popup::show(self, x_pos, y_pos);
    }

    fn hide(&mut self) {
        Win32Popup::hide(self);
    }

    fn add_item(&mut self, label: &str, pos: i32) {
        Win32Popup::add_item(self, label, pos);
    }

    fn add_separator(&mut self, pos: i32) {
        Win32Popup::add_separator(self, pos);
    }

    fn get_pos_from_id(&self, id: i32) -> i32 {
        Win32Popup::get_pos_from_id(self, id)
    }
}

impl Drop for Win32Popup {
    /// Mirrors `Win32Popup::~Win32Popup()` (`if (m_hMenu) DestroyMenu(m_hMenu);`).
    fn drop(&mut self) {
        self.items.clear();
        self.visible = false;
        self.h_menu = HMenu::NULL;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn out_of_order_insertion_builds_sorted_menu() {
        let mut popup = Win32Popup::new(1, Hwnd::new(0x1000));
        assert!(popup.check_menu_handle().is_ok());

        // Insert items and separator out of order; findInsertionPoint must order by pos.
        popup.add_item("Quit", 3);
        popup.add_separator(2);
        popup.add_item("Play", 0);
        popup.add_item("Pause", 1);

        assert_eq!(popup.items().len(), 4);
        assert_eq!(popup.items()[0].label(), Some("Play"));
        assert_eq!(popup.items()[0].id, 0);
        assert_eq!(popup.items()[1].label(), Some("Pause"));
        assert_eq!(popup.items()[1].id, 1);
        assert!(popup.items()[2].is_separator());
        assert_eq!(popup.items()[2].id, 2);
        assert_eq!(popup.items()[3].label(), Some("Quit"));
        assert_eq!(popup.items()[3].id, 3);
        assert_eq!(popup.get_pos_from_id(3), 3);
    }

    #[test]
    fn show_and_hide_track_coordinates_flags_and_cancel_count() {
        let mut popup = Win32Popup::new(7, Hwnd::new(0x2000));
        assert!(!popup.is_visible());
        assert_eq!(popup.last_show_coords(), None);

        popup.show(320, 240);
        assert!(popup.is_visible());
        assert_eq!(popup.last_show_coords(), Some((320, 240)));
        assert_eq!(popup.last_show_flags(), WIN32_POPUP_TRACK_FLAGS);

        popup.hide();
        assert!(!popup.is_visible());
        assert_eq!(popup.cancel_count(), 1);
    }

    #[test]
    fn null_menu_handle_rejects_show_and_reports_error() {
        let mut popup = Win32Popup::with_menu_handle(9, Hwnd::new(0x3000), HMenu::NULL);
        assert!(popup.check_menu_handle().is_err());

        popup.show(10, 20);
        assert!(!popup.is_visible());
        assert_eq!(popup.last_show_coords(), None);
    }

    #[test]
    fn trait_object_dispatch_matches_os_popup_contract() {
        let mut popup = Win32Popup::new(11, Hwnd::new(0x4000));
        let iface: &mut dyn OsPopup = &mut popup;
        iface.add_item("Open", 5);
        iface.add_item("Stream", 2);
        iface.show(100, 150);
        assert_eq!(iface.get_pos_from_id(5), 5);
        iface.hide();

        assert_eq!(popup.items()[0].label(), Some("Stream"));
        assert_eq!(popup.items()[1].label(), Some("Open"));
        assert!(!popup.is_visible());
        assert_eq!(popup.cancel_count(), 1);
    }
}
