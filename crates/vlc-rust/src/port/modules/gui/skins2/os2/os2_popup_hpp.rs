//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/os2/os2_popup.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/os2/os2_popup.hpp`
//! - Copyright (C) 2003, 2013 the VideoLAN team
//! - Authors: Olivier Teulière <ipkiss@via.ecp.fr>,
//!   KO Myung-Hun <komh@chollian.net>
//! - License: GPL-2.0-or-later (compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later crate provenance)
//!
//! Declares [`OS2Popup`], the OS/2 Presentation Manager implementation of the
//! skins2 [`OsPopup`] interface (`OSPopup` in `os_popup.hpp`), along with
//! deterministic insertion-point calculation and menu item state management in
//! 100% safe pure Rust.

use crate::prelude::*;

/// Opaque OS/2 window/menu handle (`HWND`).
pub type Hwnd = usize;

/// Null OS/2 window/menu handle (`NULLHANDLE`).
pub const NULLHANDLE: Hwnd = 0;

/// Minimal interface context mirroring `intf_thread_t` / `SkinObject` ownership.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SkinIntf {
    pub id: u64,
    pub name: String,
}

impl SkinIntf {
    /// Creates a new `SkinIntf` descriptor.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

impl Default for SkinIntf {
    fn default() -> Self {
        Self {
            id: 0,
            name: "skins2".to_string(),
        }
    }
}

/// Base trait for OS-specific popup menus mirroring `OSPopup` (`os_popup.hpp`).
pub trait OsPopup {
    /// Show the popup menu at the given (absolute) coordinates.
    fn show(&mut self, x_pos: i32, y_pos: i32);

    /// Hide the popup menu.
    fn hide(&mut self);

    /// Append a new menu item with the given label to the popup menu at `pos`.
    fn add_item(&mut self, label: &str, pos: i32);

    /// Create a dummy menu item to separate sections at `pos`.
    fn add_separator(&mut self, pos: i32);

    /// Return the position of the item identified by the given `id`.
    fn get_pos_from_id(&self, id: i32) -> i32;
}

/// Style of an OS/2 popup menu entry (`MIS_TEXT` vs `MIS_SEPARATOR`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MenuItemStyle {
    /// Standard text menu item (`MIS_TEXT`).
    Text,
    /// Section separator item (`MIS_SEPARATOR`).
    Separator,
}

/// An entry stored in an [`OS2Popup`] menu (`MENUITEM`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Os2MenuItem {
    /// Menu item identifier (`MENUITEM::id`, equal to `pos` for text items and `0` for separators).
    pub id: i32,
    /// Menu item style (`MIS_TEXT` or `MIS_SEPARATOR`).
    pub style: MenuItemStyle,
    /// Display label (empty for separators).
    pub label: String,
}

/// OS/2 implementation of `OSPopup` (`class OS2Popup : public OSPopup`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OS2Popup {
    /// Base `SkinObject` interface context (`pIntf`).
    intf: SkinIntf,
    /// Menu handle (`m_hMenu`).
    m_h_menu: Hwnd,
    /// Handle of the window which will receive the menu events (`m_hWnd`).
    m_h_wnd: Hwnd,
    /// Ordered menu items managed by the popup menu.
    items: Vec<Os2MenuItem>,
    /// Whether the popup menu is currently visible.
    visible: bool,
    /// Most recent absolute `(xPos, yPos)` passed to [`OS2Popup::show`].
    last_position: Option<(i32, i32)>,
}

/// Idiomatic Rust casing alias for [`OS2Popup`].
pub type Os2Popup = OS2Popup;

impl OS2Popup {
    /// Constructs an `OS2Popup` bound to `associated_window`, mirroring
    /// `OS2Popup( intf_thread_t *pIntf, HWND hAssociatedWindow )`.
    pub fn new(intf: SkinIntf, associated_window: Hwnd) -> Self {
        let menu_handle = if associated_window == NULLHANDLE {
            1
        } else {
            associated_window.saturating_add(1)
        };
        Self {
            intf,
            m_h_menu: menu_handle,
            m_h_wnd: associated_window,
            items: Vec::new(),
            visible: false,
            last_position: None,
        }
    }

    /// Constructs an `OS2Popup` with an explicit menu handle (`m_hMenu`),
    /// returning an error if `menu_handle` is [`NULLHANDLE`].
    pub fn with_menu_handle(
        intf: SkinIntf,
        associated_window: Hwnd,
        menu_handle: Hwnd,
    ) -> VlcResult<Self> {
        if menu_handle == NULLHANDLE {
            return Err(VlcError::InvalidArg(
                "OS2Popup menu handle cannot be NULLHANDLE".to_string(),
            ));
        }
        Ok(Self {
            intf,
            m_h_menu: menu_handle,
            m_h_wnd: associated_window,
            items: Vec::new(),
            visible: false,
            last_position: None,
        })
    }

    /// Returns the `SkinObject` interface context (`getIntf()`).
    pub fn get_intf(&self) -> &SkinIntf {
        &self.intf
    }

    /// Returns the popup menu handle (`m_hMenu`).
    pub fn menu_handle(&self) -> Hwnd {
        self.m_h_menu
    }

    /// Returns the associated owner/event-target window handle (`m_hWnd`).
    pub fn window_handle(&self) -> Hwnd {
        self.m_h_wnd
    }

    /// Returns `true` if the popup menu is currently shown.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns the last `(x_pos, y_pos)` coordinates passed to [`OS2Popup::show`].
    pub fn last_position(&self) -> Option<(i32, i32)> {
        self.last_position
    }

    /// Returns the current ordered slice of menu items.
    pub fn items(&self) -> &[Os2MenuItem] {
        &self.items
    }

    /// Releases the menu handle and clears menu items, mirroring `~OS2Popup()`.
    pub fn destroy(&mut self) {
        self.items.clear();
        self.visible = false;
        self.m_h_menu = NULLHANDLE;
    }

    /// Show the popup menu at the given (absolute) coordinates.
    pub fn show(&mut self, x_pos: i32, y_pos: i32) {
        if self.m_h_menu == NULLHANDLE {
            return;
        }
        self.last_position = Some((x_pos, y_pos));
        self.visible = true;
    }

    /// Hide the popup menu.
    pub fn hide(&mut self) {
        if self.m_h_menu == NULLHANDLE {
            return;
        }
        self.visible = false;
    }

    /// Append a new menu item with the given label to the popup menu at `pos`.
    pub fn add_item(&mut self, label: &str, pos: i32) {
        if self.m_h_menu == NULLHANDLE {
            return;
        }
        let target_pos = pos.max(0) as u32;
        let insert_idx = self.find_insertion_point(target_pos) as usize;
        self.items.insert(
            insert_idx,
            Os2MenuItem {
                id: pos,
                style: MenuItemStyle::Text,
                label: label.to_string(),
            },
        );
    }

    /// Create a dummy menu item to separate sections at `pos`.
    pub fn add_separator(&mut self, pos: i32) {
        if self.m_h_menu == NULLHANDLE {
            return;
        }
        let target_pos = pos.max(0) as u32;
        let insert_idx = self.find_insertion_point(target_pos) as usize;
        self.items.insert(
            insert_idx,
            Os2MenuItem {
                id: 0,
                style: MenuItemStyle::Separator,
                label: String::new(),
            },
        );
    }

    /// Return the position of the item identified by the given `id`.
    ///
    /// Mirrors `virtual int getPosFromId( int id ) const { return id; }`.
    pub fn get_pos_from_id(&self, id: i32) -> i32 {
        id
    }

    /// Find the item index before which to insert another item so that the newly
    /// added item is at position `pos` when the whole menu has been built,
    /// without assuming insertion order (`findInsertionPoint( unsigned int pos ) const`).
    pub fn find_insertion_point(&self, pos: u32) -> u32 {
        let mut i = 0usize;
        while i < self.items.len() {
            let item_id = self.items[i].id.max(0) as u32;
            if item_id >= pos {
                break;
            }
            i += 1;
        }
        i as u32
    }
}

impl OsPopup for OS2Popup {
    fn show(&mut self, x_pos: i32, y_pos: i32) {
        OS2Popup::show(self, x_pos, y_pos);
    }

    fn hide(&mut self) {
        OS2Popup::hide(self);
    }

    fn add_item(&mut self, label: &str, pos: i32) {
        OS2Popup::add_item(self, label, pos);
    }

    fn add_separator(&mut self, pos: i32) {
        OS2Popup::add_separator(self, pos);
    }

    fn get_pos_from_id(&self, id: i32) -> i32 {
        OS2Popup::get_pos_from_id(self, id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_and_handles_preserve_state() {
        let intf = SkinIntf::new(42, "os2_skins2");
        let popup = OS2Popup::new(intf.clone(), 0x1234);

        assert_eq!(popup.get_intf(), &intf);
        assert_eq!(popup.window_handle(), 0x1234);
        assert_ne!(popup.menu_handle(), NULLHANDLE);
        assert!(!popup.is_visible());
        assert_eq!(popup.last_position(), None);

        let err = Os2Popup::with_menu_handle(intf, 0x1234, NULLHANDLE)
            .expect_err("NULLHANDLE menu handle must be rejected");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn out_of_order_insertions_and_separators_maintain_final_order() {
        let mut popup = OS2Popup::new(SkinIntf::default(), 0x100);

        popup.add_item("Quit", 3);
        popup.add_item("Open", 0);
        popup.add_item("Preferences", 2);
        popup.add_separator(1);

        let summary: Vec<(i32, MenuItemStyle, &str)> = popup
            .items()
            .iter()
            .map(|item| (item.id, item.style, item.label.as_str()))
            .collect();

        assert_eq!(
            summary,
            vec![
                (0, MenuItemStyle::Text, "Open"),
                (0, MenuItemStyle::Separator, ""),
                (2, MenuItemStyle::Text, "Preferences"),
                (3, MenuItemStyle::Text, "Quit"),
            ]
        );
        assert_eq!(popup.find_insertion_point(2), 2);
        assert_eq!(popup.find_insertion_point(10), 4);
    }

    #[test]
    fn show_hide_and_get_pos_from_id_via_trait() {
        let mut popup = OS2Popup::new(SkinIntf::default(), 0x200);
        let iface: &mut dyn OsPopup = &mut popup;

        iface.add_item("Play", 5);
        assert_eq!(iface.get_pos_from_id(5), 5);
        assert_eq!(iface.get_pos_from_id(-1), -1);

        iface.show(320, 240);
        assert!(popup.is_visible());
        assert_eq!(popup.last_position(), Some((320, 240)));

        popup.hide();
        assert!(!popup.is_visible());
        assert_eq!(popup.last_position(), Some((320, 240)));

        popup.destroy();
        assert_eq!(popup.menu_handle(), NULLHANDLE);
        assert!(popup.items().is_empty());
    }
}
