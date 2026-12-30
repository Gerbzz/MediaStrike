//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_popup.cpp`.
//!
//! Upstream source: `modules/gui/skins2/win32/win32_popup.cpp`
//! (with interface declarations from `modules/gui/skins2/win32/win32_popup.hpp`
//! and `modules/gui/skins2/src/os_popup.hpp`).
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC provenance).

use std::collections::HashMap;

use crate::prelude::*;

/// Win32 `TrackPopupMenuEx` flag: left-align popup menu (`TPM_LEFTALIGN`).
pub const TPM_LEFTALIGN: u32 = 0x0000;
/// Win32 `TrackPopupMenuEx` flag: top-align popup menu (`TPM_TOPALIGN`).
pub const TPM_TOPALIGN: u32 = 0x0000;
/// Win32 `TrackPopupMenuEx` flag: allow selection with right mouse button (`TPM_RIGHTBUTTON`).
pub const TPM_RIGHTBUTTON: u32 = 0x0002;
/// Win32 `TrackPopupMenuEx` flag: prefer horizontal positioning (`TPM_HORIZONTAL`).
pub const TPM_HORIZONTAL: u32 = 0x0000;
/// Win32 `TrackPopupMenuEx` flag: disable menu animation (`TPM_NOANIMATION`).
pub const TPM_NOANIMATION: u32 = 0x4000;

/// Combined flags passed to `TrackPopupMenuEx` by `Win32Popup::show`.
pub const SHOW_POPUP_FLAGS: u32 =
    TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RIGHTBUTTON | TPM_HORIZONTAL | TPM_NOANIMATION;

/// Win32 window message sent by `Win32Popup::hide` (`WM_CANCELMODE`).
pub const WM_CANCELMODE: u32 = 0x001F;

/// Win32 `MENUITEMINFO::fMask` flag for `wID` (`MIIM_ID`).
pub const MIIM_ID: u32 = 0x0000_0002;
/// Win32 `MENUITEMINFO::fMask` flag for `dwTypeData` / `cch` (`MIIM_STRING`).
pub const MIIM_STRING: u32 = 0x0000_0040;
/// Win32 `MENUITEMINFO::fMask` flag for `fType` (`MIIM_FTYPE`).
pub const MIIM_FTYPE: u32 = 0x0000_0100;

/// Win32 `MENUITEMINFO::fType` value for text items (`MFT_STRING`).
pub const MFT_STRING: u32 = 0x0000_0000;
/// Win32 `MENUITEMINFO::fType` value for separator items (`MFT_SEPARATOR`).
pub const MFT_SEPARATOR: u32 = 0x0000_0800;

/// Sentinel returned by Win32 `GetMenuItemID` for invalid positions or submenus (`(UINT)-1`).
pub const INVALID_MENU_ITEM_ID: u32 = u32::MAX;

/// Opaque Win32 menu handle (`HMENU`).
pub type HMenu = usize;
/// Opaque Win32 window handle (`HWND`).
pub type HWnd = usize;

/// Converts a UTF-8 Rust `&str` into a NUL-terminated UTF-16 buffer,
/// mirroring `ToWide(rLabel.c_str())` from `<vlc_charset.h>`.
pub fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Decodes a NUL-terminated (or slice-bounded) UTF-16 buffer back to a UTF-8 `String`.
pub fn from_wide(wide: &[u16]) -> String {
    let end = wide.iter().position(|&unit| unit == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

/// Pure-Rust representation of Win32 `MENUITEMINFOW`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItemInfo {
    /// Size of the native `MENUITEMINFO` structure (`cbSize`).
    pub cb_size: u32,
    /// Bitmask of valid fields (`fMask`: `MIIM_ID`, `MIIM_STRING`, `MIIM_FTYPE`, ...).
    pub f_mask: u32,
    /// Item type (`fType`: `MFT_STRING` or `MFT_SEPARATOR`).
    pub f_type: u32,
    /// Application-defined item identifier (`wID`).
    pub w_id: u32,
    /// Wide UTF-16 NUL-terminated label payload (`dwTypeData`, mirrors `ToWide(...)`).
    pub dw_type_data: Vec<u16>,
    /// Label length (`cch`, matching `rLabel.size()` in upstream C++).
    pub cch: usize,
}

impl MenuItemInfo {
    /// Nominal Win32 `sizeof(MENUITEMINFOW)` on 64-bit targets (`80` bytes).
    pub const STRUCT_SIZE: u32 = 80;

    /// Builds a string menu item matching `Win32Popup::addItem`.
    pub fn string_item(label: &str, id: u32) -> Self {
        Self {
            cb_size: Self::STRUCT_SIZE,
            f_mask: MIIM_ID | MIIM_STRING,
            f_type: MFT_STRING,
            w_id: id,
            dw_type_data: to_wide(label),
            cch: label.len(),
        }
    }

    /// Builds a separator menu item matching `Win32Popup::addSeparator`.
    pub fn separator() -> Self {
        Self {
            cb_size: Self::STRUCT_SIZE,
            f_mask: MIIM_FTYPE,
            f_type: MFT_SEPARATOR,
            w_id: 0,
            dw_type_data: Vec::new(),
            cch: 0,
        }
    }

    /// Returns `true` when this item represents a separator (`MFT_SEPARATOR`).
    pub const fn is_separator(&self) -> bool {
        (self.f_mask & MIIM_FTYPE) != 0 && (self.f_type & MFT_SEPARATOR) != 0
    }

    /// Returns the decoded UTF-8 label if this is a string item.
    pub fn label(&self) -> Option<String> {
        if self.is_separator() || (self.f_mask & MIIM_STRING) == 0 {
            None
        } else {
            Some(from_wide(&self.dw_type_data))
        }
    }
}

/// Abstract OS popup interface mirroring `OSPopup` in `modules/gui/skins2/src/os_popup.hpp`.
pub trait OsPopup {
    /// Show the popup menu at the given absolute screen coordinates.
    fn show(&mut self, x_pos: i32, y_pos: i32);

    /// Hide the popup menu.
    fn hide(&mut self);

    /// Append/insert a new menu item with the given label at logical position `pos`.
    fn add_item(&mut self, label: &str, pos: i32);

    /// Create a dummy menu item to separate sections at logical position `pos`.
    fn add_separator(&mut self, pos: i32);

    /// Return the position of the item identified by the given id.
    fn get_pos_from_id(&self, id: i32) -> i32;
}

/// Safe Win32 menu/window API abstraction used by `Win32Popup`.
pub trait Win32MenuBackend {
    /// Mirrors Win32 `CreatePopupMenu()`. Returns `None` on failure.
    fn create_popup_menu(&mut self) -> Option<HMenu>;

    /// Mirrors Win32 `DestroyMenu(hMenu)`.
    fn destroy_menu(&mut self, h_menu: HMenu) -> bool;

    /// Mirrors Win32 `TrackPopupMenuEx(hMenu, uFlags, x, y, hWnd, NULL)`.
    fn track_popup_menu_ex(
        &mut self,
        h_menu: HMenu,
        flags: u32,
        x_pos: i32,
        y_pos: i32,
        h_wnd: HWnd,
    ) -> bool;

    /// Mirrors Win32 `SendMessage(hWnd, Msg, wParam, lParam)`.
    fn send_message(&mut self, h_wnd: HWnd, msg: u32, w_param: usize, l_param: isize) -> isize;

    /// Mirrors Win32 `InsertMenuItem(hMenu, item, fByPosition, lpmii)`.
    fn insert_menu_item(
        &mut self,
        h_menu: HMenu,
        item: u32,
        by_position: bool,
        info: &MenuItemInfo,
    ) -> bool;

    /// Mirrors Win32 `GetMenuItemCount(hMenu)`. Returns `-1` if `h_menu` is invalid.
    fn get_menu_item_count(&self, h_menu: HMenu) -> i32;

    /// Mirrors Win32 `GetMenuItemID(hMenu, nPos)`.
    /// Returns `INVALID_MENU_ITEM_ID` if `h_menu` or `n_pos` is invalid.
    fn get_menu_item_id(&self, h_menu: HMenu, n_pos: i32) -> u32;

    /// Records a diagnostic error message (mirrors `msg_Err(getIntf(), ...)`).
    fn log_err(&mut self, intf_id: u64, message: &str);
}

/// Recorded window/menu interaction for inspection and deterministic testing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuBackendEvent {
    Created {
        h_menu: HMenu,
    },
    Destroyed {
        h_menu: HMenu,
    },
    Shown {
        h_menu: HMenu,
        flags: u32,
        x_pos: i32,
        y_pos: i32,
        h_wnd: HWnd,
    },
    SentMessage {
        h_wnd: HWnd,
        msg: u32,
        w_param: usize,
        l_param: isize,
    },
    InsertedItem {
        h_menu: HMenu,
        index: u32,
        by_position: bool,
        w_id: u32,
        is_separator: bool,
    },
    Error {
        intf_id: u64,
        message: String,
    },
}

/// In-memory `Win32MenuBackend` implementing Win32 popup menu state transitions in pure Rust.
#[derive(Debug)]
pub struct InMemoryMenuBackend {
    next_handle: HMenu,
    menus: HashMap<HMenu, Vec<MenuItemInfo>>,
    active_menu: Option<(HMenu, HWnd, i32, i32)>,
    fail_create: bool,
    events: Vec<MenuBackendEvent>,
}

impl Default for InMemoryMenuBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryMenuBackend {
    /// Creates an empty in-memory Win32 menu backend.
    pub fn new() -> Self {
        Self {
            next_handle: 1,
            menus: HashMap::new(),
            active_menu: None,
            fail_create: false,
            events: Vec::new(),
        }
    }

    /// Configures whether subsequent `create_popup_menu` calls fail (returning `None`).
    pub fn set_fail_create(&mut self, fail: bool) {
        self.fail_create = fail;
    }

    /// Returns the items currently stored in `h_menu`, if alive.
    pub fn menu_items(&self, h_menu: HMenu) -> Option<&[MenuItemInfo]> {
        self.menus.get(&h_menu).map(Vec::as_slice)
    }

    /// Returns the currently displayed `(h_menu, h_wnd, x_pos, y_pos)` if a popup is active.
    pub const fn active_menu(&self) -> Option<(HMenu, HWnd, i32, i32)> {
        self.active_menu
    }

    /// Returns the recorded trace of backend operations and errors.
    pub fn events(&self) -> &[MenuBackendEvent] {
        &self.events
    }
}

impl Win32MenuBackend for InMemoryMenuBackend {
    fn create_popup_menu(&mut self) -> Option<HMenu> {
        if self.fail_create {
            return None;
        }
        let h_menu = self.next_handle;
        self.next_handle = self.next_handle.saturating_add(1);
        self.menus.insert(h_menu, Vec::new());
        self.events.push(MenuBackendEvent::Created { h_menu });
        Some(h_menu)
    }

    fn destroy_menu(&mut self, h_menu: HMenu) -> bool {
        let removed = self.menus.remove(&h_menu).is_some();
        if removed {
            if let Some((active_menu, _, _, _)) = self.active_menu {
                if active_menu == h_menu {
                    self.active_menu = None;
                }
            }
            self.events.push(MenuBackendEvent::Destroyed { h_menu });
        }
        removed
    }

    fn track_popup_menu_ex(
        &mut self,
        h_menu: HMenu,
        flags: u32,
        x_pos: i32,
        y_pos: i32,
        h_wnd: HWnd,
    ) -> bool {
        if !self.menus.contains_key(&h_menu) {
            return false;
        }
        self.active_menu = Some((h_menu, h_wnd, x_pos, y_pos));
        self.events.push(MenuBackendEvent::Shown {
            h_menu,
            flags,
            x_pos,
            y_pos,
            h_wnd,
        });
        true
    }

    fn send_message(&mut self, h_wnd: HWnd, msg: u32, w_param: usize, l_param: isize) -> isize {
        if msg == WM_CANCELMODE {
            if let Some((_, active_wnd, _, _)) = self.active_menu {
                if active_wnd == h_wnd {
                    self.active_menu = None;
                }
            }
        }
        self.events.push(MenuBackendEvent::SentMessage {
            h_wnd,
            msg,
            w_param,
            l_param,
        });
        0
    }

    fn insert_menu_item(
        &mut self,
        h_menu: HMenu,
        item: u32,
        by_position: bool,
        info: &MenuItemInfo,
    ) -> bool {
        let Some(entries) = self.menus.get_mut(&h_menu) else {
            return false;
        };

        let insert_idx = if by_position {
            (item as usize).min(entries.len())
        } else {
            entries
                .iter()
                .position(|entry| !entry.is_separator() && entry.w_id == item)
                .unwrap_or(entries.len())
        };

        entries.insert(insert_idx, info.clone());
        self.events.push(MenuBackendEvent::InsertedItem {
            h_menu,
            index: item,
            by_position,
            w_id: info.w_id,
            is_separator: info.is_separator(),
        });
        true
    }

    fn get_menu_item_count(&self, h_menu: HMenu) -> i32 {
        match self.menus.get(&h_menu) {
            Some(entries) => i32::try_from(entries.len()).unwrap_or(i32::MAX),
            None => -1,
        }
    }

    fn get_menu_item_id(&self, h_menu: HMenu, n_pos: i32) -> u32 {
        if n_pos < 0 {
            return INVALID_MENU_ITEM_ID;
        }
        let Some(entries) = self.menus.get(&h_menu) else {
            return INVALID_MENU_ITEM_ID;
        };
        let Some(entry) = entries.get(n_pos as usize) else {
            return INVALID_MENU_ITEM_ID;
        };
        if entry.is_separator() {
            0
        } else {
            entry.w_id
        }
    }

    fn log_err(&mut self, intf_id: u64, message: &str) {
        self.events.push(MenuBackendEvent::Error {
            intf_id,
            message: message.to_owned(),
        });
    }
}

/// Pure-Rust port of `Win32Popup` (`class Win32Popup : public OSPopup`).
pub struct Win32Popup<B: Win32MenuBackend = InMemoryMenuBackend> {
    /// Owning interface identifier (`intf_thread_t *pIntf` in `SkinObject`).
    intf_id: u64,
    /// Menu handle (`HMENU m_hMenu`), `None` if `CreatePopupMenu` failed.
    h_menu: Option<HMenu>,
    /// Associated window handle receiving menu events (`HWND m_hWnd`).
    h_wnd: HWnd,
    /// Menu backend mediating Win32 menu/window operations.
    backend: B,
    /// Last error recorded during construction or operation.
    last_error: Option<String>,
}

impl Win32Popup<InMemoryMenuBackend> {
    /// Constructs a `Win32Popup` backed by an in-memory Win32 menu model.
    pub fn with_in_memory_backend(intf_id: u64, h_associated_window: HWnd) -> Self {
        Self::new(intf_id, h_associated_window, InMemoryMenuBackend::new())
    }
}

impl<B: Win32MenuBackend> Win32Popup<B> {
    /// Mirrors `Win32Popup::Win32Popup( intf_thread_t *pIntf, HWND hAssociatedWindow )`.
    ///
    /// If `CreatePopupMenu` returns `None`, logs `"CreatePopupMenu failed"` via the backend
    /// and leaves `menu_handle()` as `None`, matching upstream behavior.
    pub fn new(intf_id: u64, h_associated_window: HWnd, mut backend: B) -> Self {
        let h_menu = backend.create_popup_menu();
        let mut last_error = None;
        if h_menu.is_none() {
            let msg = "CreatePopupMenu failed";
            backend.log_err(intf_id, msg);
            last_error = Some(msg.to_owned());
        }

        Self {
            intf_id,
            h_menu,
            h_wnd: h_associated_window,
            backend,
            last_error,
        }
    }

    /// Fallible constructor returning `Err(VlcError::Generic)` when `CreatePopupMenu` fails.
    pub fn try_new(intf_id: u64, h_associated_window: HWnd, backend: B) -> VlcResult<Self> {
        let popup = Self::new(intf_id, h_associated_window, backend);
        if popup.h_menu.is_none() {
            return Err(VlcError::Generic(
                popup
                    .last_error
                    .clone()
                    .unwrap_or_else(|| "CreatePopupMenu failed".to_owned()),
            ));
        }
        Ok(popup)
    }

    /// Returns the owning `intf_thread_t` identifier (`getIntf()`).
    pub const fn intf_id(&self) -> u64 {
        self.intf_id
    }

    /// Returns the underlying menu handle (`m_hMenu`), if created.
    pub const fn menu_handle(&self) -> Option<HMenu> {
        self.h_menu
    }

    /// Returns the associated window handle (`m_hWnd`).
    pub const fn window_handle(&self) -> HWnd {
        self.h_wnd
    }

    /// Returns the last error logged by this popup, if any.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Returns a shared reference to the underlying backend.
    pub const fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the underlying backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Shows the popup menu and returns an error if the menu handle is invalid
    /// or `TrackPopupMenuEx` fails.
    pub fn try_show(&mut self, x_pos: i32, y_pos: i32) -> VlcResult<()> {
        let Some(h_menu) = self.h_menu else {
            return Err(VlcError::NoObj);
        };
        if self
            .backend
            .track_popup_menu_ex(h_menu, SHOW_POPUP_FLAGS, x_pos, y_pos, self.h_wnd)
        {
            Ok(())
        } else {
            Err(VlcError::Generic("TrackPopupMenuEx failed".to_owned()))
        }
    }

    /// Inserts a labeled menu item at logical position `pos`, returning an error on failure.
    pub fn try_add_item(&mut self, label: &str, pos: i32) -> VlcResult<()> {
        let Some(h_menu) = self.h_menu else {
            return Err(VlcError::NoObj);
        };
        let pos_u32 = pos as u32;
        let menu_item = MenuItemInfo::string_item(label, pos_u32);
        let insertion_point = self.find_insertion_point(pos_u32);
        if self
            .backend
            .insert_menu_item(h_menu, insertion_point, true, &menu_item)
        {
            Ok(())
        } else {
            Err(VlcError::Generic("InsertMenuItem failed".to_owned()))
        }
    }

    /// Inserts a separator item at logical position `pos`, returning an error on failure.
    pub fn try_add_separator(&mut self, pos: i32) -> VlcResult<()> {
        let Some(h_menu) = self.h_menu else {
            return Err(VlcError::NoObj);
        };
        let sep_item = MenuItemInfo::separator();
        let insertion_point = self.find_insertion_point(pos as u32);
        if self
            .backend
            .insert_menu_item(h_menu, insertion_point, true, &sep_item)
        {
            Ok(())
        } else {
            Err(VlcError::Generic("InsertMenuItem failed".to_owned()))
        }
    }

    /// Mirrors `Win32Popup::findInsertionPoint( unsigned int pos ) const`.
    ///
    /// Finds the insertion index such that once all items are added (in any order),
    /// each item's ID equals its final zero-based position in the menu.
    pub fn find_insertion_point(&self, pos: u32) -> u32 {
        let Some(h_menu) = self.h_menu else {
            return 0;
        };
        let count = self.backend.get_menu_item_count(h_menu);
        let mut i: i32 = 0;
        while i < count && self.backend.get_menu_item_id(h_menu, i) < pos {
            i += 1;
        }
        i as u32
    }
}

impl<B: Win32MenuBackend> OsPopup for Win32Popup<B> {
    fn show(&mut self, x_pos: i32, y_pos: i32) {
        if let Some(h_menu) = self.h_menu {
            let _ = self.backend.track_popup_menu_ex(
                h_menu,
                SHOW_POPUP_FLAGS,
                x_pos,
                y_pos,
                self.h_wnd,
            );
        }
    }

    fn hide(&mut self) {
        let _ = self.backend.send_message(self.h_wnd, WM_CANCELMODE, 0, 0);
    }

    fn add_item(&mut self, label: &str, pos: i32) {
        let _ = self.try_add_item(label, pos);
    }

    fn add_separator(&mut self, pos: i32) {
        let _ = self.try_add_separator(pos);
    }

    fn get_pos_from_id(&self, id: i32) -> i32 {
        id
    }
}

impl<B: Win32MenuBackend> Drop for Win32Popup<B> {
    fn drop(&mut self) {
        if let Some(h_menu) = self.h_menu.take() {
            let _ = self.backend.destroy_menu(h_menu);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn out_of_order_insertion_orders_items_and_separators() {
        let mut popup = Win32Popup::with_in_memory_backend(1, 0x1000);
        let h_menu = popup.menu_handle().expect("menu handle should be created");

        // Add items out of order, mirroring skins2 dynamic popup construction.
        popup.add_item("Quit", 3);
        popup.add_item("Open File...", 0);
        popup.add_item("Play", 2);
        popup.add_separator(1);

        let items = popup
            .backend()
            .menu_items(h_menu)
            .expect("menu should exist");
        assert_eq!(items.len(), 4);

        assert_eq!(items[0].label().as_deref(), Some("Open File..."));
        assert_eq!(items[0].w_id, 0);
        assert!(!items[0].is_separator());

        assert!(items[1].is_separator());
        assert_eq!(items[1].f_mask, MIIM_FTYPE);
        assert_eq!(items[1].f_type, MFT_SEPARATOR);

        assert_eq!(items[2].label().as_deref(), Some("Play"));
        assert_eq!(items[2].w_id, 2);

        assert_eq!(items[3].label().as_deref(), Some("Quit"));
        assert_eq!(items[3].w_id, 3);

        assert_eq!(popup.get_pos_from_id(2), 2);
    }

    #[test]
    fn show_and_hide_dispatch_expected_win32_flags_and_cancel_mode() {
        let mut popup = Win32Popup::with_in_memory_backend(42, 0xABCD);
        let h_menu = popup.menu_handle().expect("menu handle should exist");

        popup.show(120, 340);
        assert_eq!(
            popup.backend().active_menu(),
            Some((h_menu, 0xABCD, 120, 340))
        );
        assert!(popup.backend().events().contains(&MenuBackendEvent::Shown {
            h_menu,
            flags: SHOW_POPUP_FLAGS,
            x_pos: 120,
            y_pos: 340,
            h_wnd: 0xABCD,
        }));
        assert_eq!(SHOW_POPUP_FLAGS, 0x4002);

        popup.hide();
        assert_eq!(popup.backend().active_menu(), None);
        assert!(
            popup
                .backend()
                .events()
                .contains(&MenuBackendEvent::SentMessage {
                    h_wnd: 0xABCD,
                    msg: WM_CANCELMODE,
                    w_param: 0,
                    l_param: 0,
                })
        );
    }

    #[test]
    fn failed_create_logs_error_and_rejects_operations_cleanly() {
        let mut backend = InMemoryMenuBackend::new();
        backend.set_fail_create(true);

        let mut popup = Win32Popup::new(7, 0x55, backend);
        assert_eq!(popup.menu_handle(), None);
        assert_eq!(popup.last_error(), Some("CreatePopupMenu failed"));
        assert_eq!(popup.find_insertion_point(3), 0);
        assert_eq!(popup.try_show(10, 20), Err(VlcError::NoObj));
        assert_eq!(popup.try_add_item("Test", 0), Err(VlcError::NoObj));
        assert!(
            popup
                .backend()
                .events()
                .contains(&MenuBackendEvent::Error {
                    intf_id: 7,
                    message: "CreatePopupMenu failed".to_owned(),
                })
        );

        let mut fail_backend = InMemoryMenuBackend::new();
        fail_backend.set_fail_create(true);
        assert!(Win32Popup::try_new(7, 0x55, fail_backend).is_err());
    }

    #[test]
    fn wide_string_conversion_and_drop_cleanup() {
        use std::cell::RefCell;
        use std::rc::Rc;

        struct SharedBackend(Rc<RefCell<InMemoryMenuBackend>>);

        impl Win32MenuBackend for SharedBackend {
            fn create_popup_menu(&mut self) -> Option<HMenu> {
                self.0.borrow_mut().create_popup_menu()
            }
            fn destroy_menu(&mut self, h_menu: HMenu) -> bool {
                self.0.borrow_mut().destroy_menu(h_menu)
            }
            fn track_popup_menu_ex(
                &mut self,
                h_menu: HMenu,
                flags: u32,
                x_pos: i32,
                y_pos: i32,
                h_wnd: HWnd,
            ) -> bool {
                self.0
                    .borrow_mut()
                    .track_popup_menu_ex(h_menu, flags, x_pos, y_pos, h_wnd)
            }
            fn send_message(
                &mut self,
                h_wnd: HWnd,
                msg: u32,
                w_param: usize,
                l_param: isize,
            ) -> isize {
                self.0
                    .borrow_mut()
                    .send_message(h_wnd, msg, w_param, l_param)
            }
            fn insert_menu_item(
                &mut self,
                h_menu: HMenu,
                item: u32,
                by_position: bool,
                info: &MenuItemInfo,
            ) -> bool {
                self.0
                    .borrow_mut()
                    .insert_menu_item(h_menu, item, by_position, info)
            }
            fn get_menu_item_count(&self, h_menu: HMenu) -> i32 {
                self.0.borrow().get_menu_item_count(h_menu)
            }
            fn get_menu_item_id(&self, h_menu: HMenu, n_pos: i32) -> u32 {
                self.0.borrow().get_menu_item_id(h_menu, n_pos)
            }
            fn log_err(&mut self, intf_id: u64, message: &str) {
                self.0.borrow_mut().log_err(intf_id, message);
            }
        }

        let wide = to_wide("VLC ▶");
        assert_eq!(*wide.last().unwrap(), 0);
        assert_eq!(from_wide(&wide), "VLC ▶");

        let item = MenuItemInfo::string_item("Écouter", 5);
        assert_eq!(item.f_mask, MIIM_ID | MIIM_STRING);
        assert_eq!(item.w_id, 5);
        assert_eq!(item.cch, "Écouter".len());
        assert_eq!(item.label().as_deref(), Some("Écouter"));

        let shared = Rc::new(RefCell::new(InMemoryMenuBackend::new()));
        let h_menu = {
            let popup = Win32Popup::new(9, 0x99, SharedBackend(Rc::clone(&shared)));
            let h = popup.menu_handle().expect("created");
            assert_eq!(shared.borrow().get_menu_item_count(h), 0);
            h
        };
        assert_eq!(shared.borrow().get_menu_item_count(h_menu), -1);
        assert!(
            shared
                .borrow()
                .events()
                .contains(&MenuBackendEvent::Destroyed { h_menu })
        );
    }
}
