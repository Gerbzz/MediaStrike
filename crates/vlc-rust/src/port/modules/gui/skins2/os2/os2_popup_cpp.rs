//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/os2/os2_popup.cpp`
//! (and its companion header `modules/gui/skins2/os2/os2_popup.hpp`).
//!
//! Original C++ authors:
//! - Olivier Teulière <ipkiss@via.ecp.fr>
//! - KO Myung-Hun <komh@chollian.net>
//!
//! Copyright (C) 2003, 2013 the VideoLAN team
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (`GPL-2.0-or-later`).

use std::collections::HashMap;

use crate::prelude::*;

/// OS/2 Presentation Manager window/menu handle (`HWND`).
pub type Hwnd = usize;

/// Null OS/2 handle (`NULLHANDLE`).
pub const NULLHANDLE: Hwnd = 0;

/// OS/2 desktop window handle (`HWND_DESKTOP`).
pub const HWND_DESKTOP: Hwnd = 1;

/// OS/2 z-order top window constant (`HWND_TOP`).
pub const HWND_TOP: Hwnd = 0;

/// OS/2 menu window class (`WC_MENU`).
pub const WC_MENU: &str = "WC_MENU";

/// System value index for screen height (`SV_CYSCREEN`).
pub const SV_CYSCREEN: u32 = 21;

/// Window character message (`WM_CHAR`).
pub const WM_CHAR: u32 = 0x007a;

/// Virtual key flag for `WM_CHAR` (`KC_VIRTUALKEY`).
pub const KC_VIRTUALKEY: u16 = 0x0002;

/// Escape virtual key (`VK_ESC`).
pub const VK_ESC: u16 = 0x000f;

/// Menu message: insert item (`MM_INSERTITEM`).
pub const MM_INSERTITEM: u32 = 0x0180;

/// Menu message: query item count (`MM_QUERYITEMCOUNT`).
pub const MM_QUERYITEMCOUNT: u32 = 0x0184;

/// Menu message: item ID from position (`MM_ITEMIDFROMPOSITION`).
pub const MM_ITEMIDFROMPOSITION: u32 = 0x0195;

/// Menu item style: text (`MIS_TEXT`).
pub const MIS_TEXT: u16 = 0x0001;

/// Menu item style: separator (`MIS_SEPARATOR`).
pub const MIS_SEPARATOR: u16 = 0x0004;

/// Popup menu option: constrain horizontally (`PU_HCONSTRAIN`).
pub const PU_HCONSTRAIN: u32 = 0x0001;

/// Popup menu option: constrain vertically (`PU_VCONSTRAIN`).
pub const PU_VCONSTRAIN: u32 = 0x0002;

/// Popup menu option: no default item state (`PU_NONE`).
pub const PU_NONE: u32 = 0x0000;

/// Popup menu option: allow keyboard selection (`PU_KEYBOARD`).
pub const PU_KEYBOARD: u32 = 0x0040;

/// Popup menu option: allow mouse button 1 (`PU_MOUSEBUTTON1`).
pub const PU_MOUSEBUTTON1: u32 = 0x0004;

/// Popup menu option: allow mouse button 2 (`PU_MOUSEBUTTON2`).
pub const PU_MOUSEBUTTON2: u32 = 0x0008;

/// Default popup flags used by `OS2Popup::show`.
pub const OS2_POPUP_DEFAULT_FLAGS: u32 =
    PU_HCONSTRAIN | PU_VCONSTRAIN | PU_NONE | PU_KEYBOARD | PU_MOUSEBUTTON1 | PU_MOUSEBUTTON2;

/// Pack two 16-bit values into an OS/2 `MPARAM` (`MPFROM2SHORT`).
#[inline]
pub const fn mp_from_2short(low: u16, high: u16) -> u32 {
    (low as u32) | ((high as u32) << 16)
}

/// Extract the low 16-bit signed/unsigned word from an `MRESULT` (`SHORT1FROMMR`).
#[inline]
pub const fn short1_from_mr(mr: u32) -> u16 {
    (mr & 0xffff) as u16
}

/// OS/2 2D integer point (`POINTL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PointL {
    pub x: i32,
    pub y: i32,
}

/// OS/2 menu item descriptor (`MENUITEM`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MenuItem {
    pub i_position: u32,
    pub af_style: u16,
    pub af_attribute: u16,
    pub id: u16,
    pub hwnd_sub_menu: Hwnd,
    pub h_item: Hwnd,
    pub text: Option<String>,
}

impl Default for MenuItem {
    fn default() -> Self {
        Self {
            i_position: 0,
            af_style: 0,
            af_attribute: 0,
            id: 0,
            hwnd_sub_menu: NULLHANDLE,
            h_item: NULLHANDLE,
            text: None,
        }
    }
}

/// Abstract OS/2 Presentation Manager operations required by `Os2Popup`.
pub trait Os2WindowSystem {
    /// Mirrors `WinCreateWindow` for creating the popup menu window (`WC_MENU`).
    fn create_menu_window(&mut self, parent: Hwnd, owner: Hwnd, id: u32) -> Hwnd;

    /// Mirrors `WinDestroyWindow`.
    fn destroy_window(&mut self, hwnd: Hwnd) -> bool;

    /// Mirrors `WinQuerySysValue`.
    fn query_sys_value(&self, desktop: Hwnd, index: u32) -> i32;

    /// Mirrors `WinMapWindowPoints`.
    fn map_window_points(&self, from: Hwnd, to: Hwnd, points: &mut [PointL]) -> bool;

    /// Mirrors `WinPopupMenu`.
    #[allow(clippy::too_many_arguments)]
    fn popup_menu(
        &mut self,
        parent: Hwnd,
        owner: Hwnd,
        menu: Hwnd,
        x: i32,
        y: i32,
        id_item: u32,
        options: u32,
    ) -> bool;

    /// Mirrors `WinSendMsg(hMenu, WM_CHAR, mp1, mp2)`.
    fn send_char_msg(&mut self, hwnd: Hwnd, mp1: u32, mp2: u32) -> u32;

    /// Mirrors `WinSendMsg(hMenu, MM_INSERTITEM, &mi, label)`.
    fn insert_menu_item(&mut self, menu: Hwnd, item: MenuItem) -> i32;

    /// Mirrors `WinSendMsg(hMenu, MM_QUERYITEMCOUNT, 0, 0)`.
    fn query_menu_item_count(&self, menu: Hwnd) -> usize;

    /// Mirrors `WinSendMsg(hMenu, MM_ITEMIDFROMPOSITION, pos, 0)`.
    fn menu_item_id_from_position(&self, menu: Hwnd, pos: usize) -> u16;

    /// Mirrors `msg_Err(getIntf(), ...)`.
    fn log_error(&mut self, msg: &str);
}

/// Recorded window geometry and menu state for the pure-Rust OS/2 PM backend.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Os2MenuState {
    pub parent: Hwnd,
    pub owner: Hwnd,
    pub id: u32,
    pub items: Vec<MenuItem>,
    pub visible: bool,
    pub last_popup_coords: Option<PointL>,
    pub last_popup_flags: u32,
    pub last_char_msg: Option<(u32, u32)>,
}

/// Pure-Rust deterministic in-memory implementation of the OS/2 PM window/menu API.
#[derive(Debug, Clone)]
pub struct InMemoryOs2PmBackend {
    next_handle: Hwnd,
    screen_height: i32,
    fail_next_create: bool,
    window_origins: HashMap<Hwnd, PointL>,
    menus: HashMap<Hwnd, Os2MenuState>,
    error_log: Vec<String>,
}

impl Default for InMemoryOs2PmBackend {
    fn default() -> Self {
        Self::new(1080)
    }
}

impl InMemoryOs2PmBackend {
    /// Creates an in-memory OS/2 Presentation Manager backend with the given screen height.
    pub fn new(screen_height: i32) -> Self {
        let mut window_origins = HashMap::new();
        window_origins.insert(HWND_DESKTOP, PointL { x: 0, y: 0 });
        Self {
            next_handle: 100,
            screen_height,
            fail_next_create: false,
            window_origins,
            menus: HashMap::new(),
            error_log: Vec::new(),
        }
    }

    /// Registers a window handle and its bottom-left origin in desktop coordinates.
    pub fn register_window(&mut self, hwnd: Hwnd, origin: PointL) {
        self.window_origins.insert(hwnd, origin);
    }

    /// Forces the next `create_menu_window` call to return `NULLHANDLE`.
    pub fn set_fail_next_create(&mut self, fail: bool) {
        self.fail_next_create = fail;
    }

    /// Returns an immutable view of a managed menu by handle.
    pub fn menu(&self, menu: Hwnd) -> Option<&Os2MenuState> {
        self.menus.get(&menu)
    }

    /// Returns logged error messages.
    pub fn error_log(&self) -> &[String] {
        &self.error_log
    }
}

impl Os2WindowSystem for InMemoryOs2PmBackend {
    fn create_menu_window(&mut self, parent: Hwnd, owner: Hwnd, id: u32) -> Hwnd {
        if self.fail_next_create {
            self.fail_next_create = false;
            return NULLHANDLE;
        }
        let handle = self.next_handle;
        self.next_handle = self.next_handle.saturating_add(1);
        self.menus.insert(
            handle,
            Os2MenuState {
                parent,
                owner,
                id,
                items: Vec::new(),
                visible: false,
                last_popup_coords: None,
                last_popup_flags: 0,
                last_char_msg: None,
            },
        );
        handle
    }

    fn destroy_window(&mut self, hwnd: Hwnd) -> bool {
        self.menus.remove(&hwnd).is_some()
    }

    fn query_sys_value(&self, desktop: Hwnd, index: u32) -> i32 {
        if desktop == HWND_DESKTOP && index == SV_CYSCREEN {
            self.screen_height
        } else {
            0
        }
    }

    fn map_window_points(&self, from: Hwnd, to: Hwnd, points: &mut [PointL]) -> bool {
        let from_origin = self.window_origins.get(&from).copied().unwrap_or_default();
        let to_origin = self.window_origins.get(&to).copied().unwrap_or_default();
        let dx = from_origin.x - to_origin.x;
        let dy = from_origin.y - to_origin.y;
        for pt in points {
            pt.x += dx;
            pt.y += dy;
        }
        true
    }

    fn popup_menu(
        &mut self,
        _parent: Hwnd,
        _owner: Hwnd,
        menu: Hwnd,
        x: i32,
        y: i32,
        _id_item: u32,
        options: u32,
    ) -> bool {
        if let Some(state) = self.menus.get_mut(&menu) {
            state.visible = true;
            state.last_popup_coords = Some(PointL { x, y });
            state.last_popup_flags = options;
            true
        } else {
            false
        }
    }

    fn send_char_msg(&mut self, hwnd: Hwnd, mp1: u32, mp2: u32) -> u32 {
        if let Some(state) = self.menus.get_mut(&hwnd) {
            state.last_char_msg = Some((mp1, mp2));
            if mp1 == mp_from_2short(KC_VIRTUALKEY, 0) && mp2 == mp_from_2short(0, VK_ESC) {
                state.visible = false;
            }
            1
        } else {
            0
        }
    }

    fn insert_menu_item(&mut self, menu: Hwnd, item: MenuItem) -> i32 {
        let Some(state) = self.menus.get_mut(&menu) else {
            return -1;
        };
        let pos = (item.i_position as usize).min(state.items.len());
        state.items.insert(pos, item);
        pos as i32
    }

    fn query_menu_item_count(&self, menu: Hwnd) -> usize {
        self.menus.get(&menu).map_or(0, |m| m.items.len())
    }

    fn menu_item_id_from_position(&self, menu: Hwnd, pos: usize) -> u16 {
        self.menus
            .get(&menu)
            .and_then(|m| m.items.get(pos))
            .map_or(0, |item| item.id)
    }

    fn log_error(&mut self, msg: &str) {
        self.error_log.push(msg.to_owned());
    }
}

/// Abstract OS-specific popup menu interface (`OSPopup` in `os_popup.hpp`).
pub trait OsPopup {
    /// Show the popup menu at the given absolute coordinates.
    fn show(&mut self, x_pos: i32, y_pos: i32) -> VlcResult<()>;

    /// Hide the popup menu.
    fn hide(&mut self) -> VlcResult<()>;

    /// Append/insert a new menu item with the given label at logical position `pos`.
    fn add_item(&mut self, label: &str, pos: i32) -> VlcResult<()>;

    /// Create a dummy separator menu item at logical position `pos`.
    fn add_separator(&mut self, pos: i32) -> VlcResult<()>;

    /// Return the position of the item identified by the given id.
    fn get_pos_from_id(&self, id: i32) -> i32;
}

/// OS/2 implementation of `OSPopup` (`OS2Popup`).
#[derive(Debug)]
pub struct Os2Popup<B: Os2WindowSystem = InMemoryOs2PmBackend> {
    h_menu: Hwnd,
    h_wnd: Hwnd,
    backend: B,
}

impl Os2Popup<InMemoryOs2PmBackend> {
    /// Creates a new `Os2Popup` backed by the default in-memory OS/2 PM backend.
    pub fn new(associated_window: Hwnd) -> VlcResult<Self> {
        Self::with_backend(associated_window, InMemoryOs2PmBackend::default())
    }
}

impl<B: Os2WindowSystem> Os2Popup<B> {
    /// Creates a new `Os2Popup` attached to `associated_window` using `backend`.
    pub fn with_backend(associated_window: Hwnd, mut backend: B) -> VlcResult<Self> {
        let h_menu = backend.create_menu_window(associated_window, associated_window, 1);
        if h_menu == NULLHANDLE {
            backend.log_error("CreatePopupMenu failed");
            return Err(VlcError::Generic("CreatePopupMenu failed".to_owned()));
        }
        Ok(Self {
            h_menu,
            h_wnd: associated_window,
            backend,
        })
    }

    /// Returns the underlying OS/2 menu handle (`m_hMenu`).
    pub fn menu_handle(&self) -> Hwnd {
        self.h_menu
    }

    /// Returns the associated window handle (`m_hWnd`).
    pub fn window_handle(&self) -> Hwnd {
        self.h_wnd
    }

    /// Borrows the underlying OS/2 window system backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Mutably borrows the underlying OS/2 window system backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Finds the insertion index before which to insert an item with target `pos`
    /// so that when the full menu is built each item's ID matches its position.
    pub fn find_insertion_point(&self, pos: u32) -> u32 {
        let n_count = self.backend.query_menu_item_count(self.h_menu);
        let mut i = 0usize;
        while i < n_count
            && u32::from(self.backend.menu_item_id_from_position(self.h_menu, i)) < pos
        {
            i += 1;
        }
        i as u32
    }

    fn ensure_valid_menu(&self) -> VlcResult<()> {
        if self.h_menu == NULLHANDLE {
            Err(VlcError::NoObj)
        } else {
            Ok(())
        }
    }
}

impl<B: Os2WindowSystem> OsPopup for Os2Popup<B> {
    fn show(&mut self, x_pos: i32, y_pos: i32) -> VlcResult<()> {
        self.ensure_valid_menu()?;
        let cy_screen = self.backend.query_sys_value(HWND_DESKTOP, SV_CYSCREEN);
        let mut ptl = PointL {
            x: x_pos,
            y: (cy_screen - 1) - y_pos,
        };
        if !self
            .backend
            .map_window_points(HWND_DESKTOP, self.h_wnd, std::slice::from_mut(&mut ptl))
        {
            return Err(VlcError::Generic("WinMapWindowPoints failed".to_owned()));
        }
        if !self.backend.popup_menu(
            self.h_wnd,
            self.h_wnd,
            self.h_menu,
            ptl.x,
            ptl.y,
            0,
            OS2_POPUP_DEFAULT_FLAGS,
        ) {
            return Err(VlcError::Generic("WinPopupMenu failed".to_owned()));
        }
        Ok(())
    }

    fn hide(&mut self) -> VlcResult<()> {
        self.ensure_valid_menu()?;
        self.backend.send_char_msg(
            self.h_menu,
            mp_from_2short(KC_VIRTUALKEY, 0),
            mp_from_2short(0, VK_ESC),
        );
        Ok(())
    }

    fn add_item(&mut self, label: &str, pos: i32) -> VlcResult<()> {
        self.ensure_valid_menu()?;
        if pos < 0 || pos > i32::from(u16::MAX) {
            return Err(VlcError::InvalidArg(format!(
                "menu item position out of u16 range: {pos}"
            )));
        }
        let pos_u32 = pos as u32;
        let mi = MenuItem {
            i_position: self.find_insertion_point(pos_u32),
            af_style: MIS_TEXT,
            af_attribute: 0,
            id: pos as u16,
            hwnd_sub_menu: NULLHANDLE,
            h_item: NULLHANDLE,
            text: Some(label.to_owned()),
        };
        let inserted = self.backend.insert_menu_item(self.h_menu, mi);
        if inserted < 0 {
            return Err(VlcError::Generic("MM_INSERTITEM failed".to_owned()));
        }
        Ok(())
    }

    fn add_separator(&mut self, pos: i32) -> VlcResult<()> {
        self.ensure_valid_menu()?;
        if pos < 0 {
            return Err(VlcError::InvalidArg(format!(
                "separator position must be non-negative: {pos}"
            )));
        }
        let mi = MenuItem {
            i_position: self.find_insertion_point(pos as u32),
            af_style: MIS_SEPARATOR,
            af_attribute: 0,
            id: 0,
            hwnd_sub_menu: NULLHANDLE,
            h_item: NULLHANDLE,
            text: None,
        };
        let inserted = self.backend.insert_menu_item(self.h_menu, mi);
        if inserted < 0 {
            return Err(VlcError::Generic("MM_INSERTITEM separator failed".to_owned()));
        }
        Ok(())
    }

    fn get_pos_from_id(&self, id: i32) -> i32 {
        id
    }
}

impl<B: Os2WindowSystem> Drop for Os2Popup<B> {
    fn drop(&mut self) {
        if self.h_menu != NULLHANDLE {
            self.backend.destroy_window(self.h_menu);
            self.h_menu = NULLHANDLE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_out_of_order_insertion_matches_upstream_algorithm() {
        let mut popup = Os2Popup::new(42).expect("popup creation should succeed");
        popup.add_item("Third", 3).unwrap();
        popup.add_item("First", 0).unwrap();
        popup.add_separator(1).unwrap();
        popup.add_item("Second", 2).unwrap();

        let menu = popup.backend().menu(popup.menu_handle()).unwrap();
        assert_eq!(menu.items.len(), 4);
        assert_eq!(menu.items[0].text.as_deref(), Some("First"));
        assert_eq!(menu.items[0].id, 0);
        assert_eq!(menu.items[1].af_style, MIS_SEPARATOR);
        assert_eq!(menu.items[1].id, 0);
        assert_eq!(menu.items[2].text.as_deref(), Some("Second"));
        assert_eq!(menu.items[2].id, 2);
        assert_eq!(menu.items[3].text.as_deref(), Some("Third"));
        assert_eq!(menu.items[3].id, 3);
        assert_eq!(popup.get_pos_from_id(2), 2);
    }

    #[test]
    fn test_show_inverts_y_and_hide_sends_vk_esc() {
        let mut backend = InMemoryOs2PmBackend::new(1080);
        backend.register_window(77, PointL { x: 100, y: 200 });
        let mut popup = Os2Popup::with_backend(77, backend).unwrap();

        popup.show(250, 100).unwrap();
        {
            let state = popup.backend().menu(popup.menu_handle()).unwrap();
            assert!(state.visible);
            // Inverted desktop Y: (1080 - 1) - 100 = 979; mapped relative to (100, 200) -> (150, 779)
            assert_eq!(state.last_popup_coords, Some(PointL { x: 150, y: 779 }));
            assert_eq!(state.last_popup_flags, OS2_POPUP_DEFAULT_FLAGS);
        }

        popup.hide().unwrap();
        let state = popup.backend().menu(popup.menu_handle()).unwrap();
        assert!(!state.visible);
        assert_eq!(
            state.last_char_msg,
            Some((mp_from_2short(KC_VIRTUALKEY, 0), mp_from_2short(0, VK_ESC)))
        );
    }

    #[test]
    fn test_create_failure_and_invalid_position_errors() {
        let mut failing_backend = InMemoryOs2PmBackend::default();
        failing_backend.set_fail_next_create(true);
        let err = Os2Popup::with_backend(10, failing_backend).unwrap_err();
        assert_eq!(err, VlcError::Generic("CreatePopupMenu failed".to_owned()));

        let mut popup = Os2Popup::new(10).unwrap();
        assert!(matches!(popup.add_item("Bad", -1), Err(VlcError::InvalidArg(_))));
        assert!(matches!(
            popup.add_separator(-1),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
