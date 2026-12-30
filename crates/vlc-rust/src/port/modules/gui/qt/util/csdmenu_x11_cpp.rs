//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/csdmenu_x11.cpp`.
//!
//! Upstream provenance: VideoLAN VLC (`modules/gui/qt/util/csdmenu_x11.cpp`),
//! Copyright (C) 2024 VLC authors and VideoLAN,
//! licensed under GPL-2.0-or-later / LGPL-2.1-or-later.
//!
//! Implements the X11 Client-Side Decoration (CSD) system window menu backend
//! using the `_GTK_SHOW_WINDOW_MENU` EWMH/GTK client message protocol:
//! - Validates `QT_CSD_PLATFORM_X11`, non-null X11 connection, and non-zero root window.
//! - Interns `_GTK_SHOW_WINDOW_MENU` and verifies EWMH `_NET_SUPPORTING_WM_CHECK`
//!   and `_NET_SUPPORTED` window manager support.
//! - Ungrabs the pointer (`XCB_CURRENT_TIME`) and sends an `XCB_CLIENT_MESSAGE`
//!   to the root window with `SubstructureRedirect | SubstructureNotify`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// X11 atom name used to request the window manager to open the window menu.
pub const GTK_SHOW_WINDOW_MENU_ATOM: &str = "_GTK_SHOW_WINDOW_MENU";
/// EWMH root property listing supported window manager protocol atoms.
pub const NET_SUPPORTED_ATOM: &str = "_NET_SUPPORTED";
/// EWMH property on root and WM check window identifying the active WM.
pub const NET_SUPPORTING_WM_CHECK_ATOM: &str = "_NET_SUPPORTING_WM_CHECK";

/// Null X11 resource / atom identifier (`XCB_NONE`).
pub const XCB_NONE: u32 = 0;
/// Current server timestamp constant (`XCB_CURRENT_TIME`).
pub const XCB_CURRENT_TIME: u32 = 0;
/// X11 event response type for client messages (`XCB_CLIENT_MESSAGE`).
pub const XCB_CLIENT_MESSAGE: u8 = 33;
/// Client message 32-bit data format (`format = 32`).
pub const XCB_CLIENT_MESSAGE_FORMAT_32: u8 = 32;
/// Event mask bit for substructure notify (`XCB_EVENT_MASK_SUBSTRUCTURE_NOTIFY`).
pub const XCB_EVENT_MASK_SUBSTRUCTURE_NOTIFY: u32 = 1 << 19;
/// Event mask bit for substructure redirect (`XCB_EVENT_MASK_SUBSTRUCTURE_REDIRECT`).
pub const XCB_EVENT_MASK_SUBSTRUCTURE_REDIRECT: u32 = 1 << 20;
/// Combined event mask passed to `xcb_send_event` by `CSDMenuPopup`.
pub const X11_CSD_POPUP_EVENT_MASK: u32 =
    XCB_EVENT_MASK_SUBSTRUCTURE_REDIRECT | XCB_EVENT_MASK_SUBSTRUCTURE_NOTIFY;

/// Raw bit constants matching `qt_csd_menu_window_state`.
pub const QT_CSD_WINDOW_FULLSCREEN: u32 = 1 << 0;
pub const QT_CSD_WINDOW_MAXIMIZED: u32 = 1 << 1;
pub const QT_CSD_WINDOW_MINIMIZED: u32 = 1 << 2;
pub const QT_CSD_WINDOW_FIXED_SIZE: u32 = 1 << 3;

/// X11 atom identifier (`xcb_atom_t`).
pub type XcbAtom = u32;
/// X11 window identifier (`xcb_window_t`).
pub type XcbWindow = u32;

/// Windowing platform identifier (`qt_csd_menu_platform`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum QtCsdMenuPlatform {
    #[default]
    Unknown = 0,
    Wayland = 1,
    X11 = 2,
    Windows = 3,
}

pub const QT_CSD_PLATFORM_UNKNOWN: QtCsdMenuPlatform = QtCsdMenuPlatform::Unknown;
pub const QT_CSD_PLATFORM_WAYLAND: QtCsdMenuPlatform = QtCsdMenuPlatform::Wayland;
pub const QT_CSD_PLATFORM_X11: QtCsdMenuPlatform = QtCsdMenuPlatform::X11;
pub const QT_CSD_PLATFORM_WINDOWS: QtCsdMenuPlatform = QtCsdMenuPlatform::Windows;

/// Bitmask of CSD window state flags (`qt_csd_menu_window_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(transparent)]
pub struct QtCsdMenuWindowState(pub u32);

impl QtCsdMenuWindowState {
    pub const NONE: Self = Self(0);
    pub const FULLSCREEN: Self = Self(QT_CSD_WINDOW_FULLSCREEN);
    pub const MAXIMIZED: Self = Self(QT_CSD_WINDOW_MAXIMIZED);
    pub const MINIMIZED: Self = Self(QT_CSD_WINDOW_MINIMIZED);
    pub const FIXED_SIZE: Self = Self(QT_CSD_WINDOW_FIXED_SIZE);

    /// Returns `true` if all flags in `other` are set.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Safe Rust representation of `xcb_client_message_event_t` (32 bytes on the wire).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XcbClientMessageEvent {
    pub response_type: u8,
    pub format: u8,
    pub sequence: u16,
    pub window: XcbWindow,
    pub msg_type: XcbAtom,
    pub data32: [u32; 5],
}

impl XcbClientMessageEvent {
    /// Builds the `_GTK_SHOW_WINDOW_MENU` client message for `(window, x, y)`.
    pub const fn new_gtk_show_window_menu(
        gtk_show_window_menu_atom: XcbAtom,
        window: XcbWindow,
        x: i32,
        y: i32,
    ) -> Self {
        Self {
            response_type: XCB_CLIENT_MESSAGE,
            format: XCB_CLIENT_MESSAGE_FORMAT_32,
            sequence: 0,
            window,
            msg_type: gtk_show_window_menu_atom,
            data32: [0, x as u32, y as u32, 0, 0],
        }
    }

    /// Serializes this event into the 32-byte X11 little-endian wire format.
    pub fn to_wire_le_bytes(&self) -> [u8; 32] {
        let mut buf = [0u8; 32];
        buf[0] = self.response_type;
        buf[1] = self.format;
        buf[2..4].copy_from_slice(&self.sequence.to_le_bytes());
        buf[4..8].copy_from_slice(&self.window.to_le_bytes());
        buf[8..12].copy_from_slice(&self.msg_type.to_le_bytes());
        for (idx, word) in self.data32.iter().enumerate() {
            let start = 12 + idx * 4;
            buf[start..start + 4].copy_from_slice(&word.to_le_bytes());
        }
        buf
    }

    /// Deserializes a 32-byte X11 little-endian wire client message event.
    pub fn from_wire_le_bytes(buf: &[u8; 32]) -> Self {
        let mut data32 = [0u32; 5];
        for (idx, slot) in data32.iter_mut().enumerate() {
            let start = 12 + idx * 4;
            *slot = u32::from_le_bytes([buf[start], buf[start + 1], buf[start + 2], buf[start + 3]]);
        }
        Self {
            response_type: buf[0],
            format: buf[1],
            sequence: u16::from_le_bytes([buf[2], buf[3]]),
            window: u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]),
            msg_type: u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]),
            data32,
        }
    }
}

/// Recorded `xcb_send_event` client message dispatch.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct X11SentEvent {
    pub propagate: bool,
    pub destination: XcbWindow,
    pub event_mask: u32,
    pub event: XcbClientMessageEvent,
}

/// Abstraction over the XCB connection operations required by `csdmenu_x11.cpp`
/// and `vlc::getInternAtom` / `vlc::wmNetSupport`.
pub trait X11Connection: Send {
    /// Interns `name`; when `only_if_exists` is true, returns `XCB_NONE` if absent.
    fn intern_atom(&mut self, only_if_exists: bool, name: &str) -> XcbAtom;

    /// Reads a single 32-bit `XcbWindow`/`u32` property from `window`.
    fn get_window_property_u32(&mut self, window: XcbWindow, atom: XcbAtom) -> Option<u32>;

    /// Reads an `ATOM[]` property list from `window`.
    fn get_atom_list_property(&mut self, window: XcbWindow, atom: XcbAtom) -> Vec<XcbAtom>;

    /// Releases any active pointer grab (`xcb_ungrab_pointer`).
    fn ungrab_pointer(&mut self, time: u32);

    /// Sends a client message event (`xcb_send_event`).
    fn send_client_message(
        &mut self,
        propagate: bool,
        destination: XcbWindow,
        event_mask: u32,
        event: XcbClientMessageEvent,
    );
}

/// Mirrors `vlc::getInternAtom(conn, atomName)` (`only_if_exists = true`).
pub fn get_intern_atom(conn: &mut dyn X11Connection, atom_name: &str) -> XcbAtom {
    conn.intern_atom(true, atom_name)
}

/// Mirrors `supportWMCheck(conn, rootWindow)` from `compositor_x11_utils.cpp`.
pub fn support_wm_check(conn: &mut dyn X11Connection, root_window: XcbWindow) -> bool {
    if root_window == XCB_NONE {
        return false;
    }
    let atom = get_intern_atom(conn, NET_SUPPORTING_WM_CHECK_ATOM);
    if atom == XCB_NONE {
        return false;
    }
    let wm_window = conn.get_window_property_u32(root_window, atom).unwrap_or(XCB_NONE);
    if wm_window == XCB_NONE {
        return false;
    }
    let wm_window_prop = conn.get_window_property_u32(wm_window, atom).unwrap_or(XCB_NONE);
    wm_window == wm_window_prop
}

/// Mirrors `getNetSupportedList(conn, rootWindow)` from `compositor_x11_utils.cpp`.
pub fn get_net_supported_list(
    conn: &mut dyn X11Connection,
    root_window: XcbWindow,
) -> Vec<XcbAtom> {
    let net_supported_atom = get_intern_atom(conn, NET_SUPPORTED_ATOM);
    if net_supported_atom == XCB_NONE {
        return Vec::new();
    }
    conn.get_atom_list_property(root_window, net_supported_atom)
}

/// Mirrors `vlc::wmNetSupport(conn, rootWindow, atom)` from `compositor_x11_utils.cpp`.
pub fn wm_net_support(
    conn: &mut dyn X11Connection,
    root_window: XcbWindow,
    atom: XcbAtom,
) -> bool {
    if !support_wm_check(conn, root_window) {
        return false;
    }
    let net_supported = get_net_supported_list(conn, root_window);
    net_supported.contains(&atom)
}

/// In-memory pure-Rust X11/EWMH connection model for deterministic testing and emulation.
#[derive(Debug, Clone)]
pub struct InMemoryX11Connection {
    next_atom: XcbAtom,
    atoms: HashMap<String, XcbAtom>,
    u32_props: HashMap<(XcbWindow, XcbAtom), u32>,
    atom_list_props: HashMap<(XcbWindow, XcbAtom), Vec<XcbAtom>>,
    pub ungrab_pointer_calls: Vec<u32>,
    pub sent_events: Vec<X11SentEvent>,
}

impl Default for InMemoryX11Connection {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryX11Connection {
    /// Creates an empty X11 connection state with atom IDs starting at 1.
    pub fn new() -> Self {
        Self {
            next_atom: 1,
            atoms: HashMap::new(),
            u32_props: HashMap::new(),
            atom_list_props: HashMap::new(),
            ungrab_pointer_calls: Vec::new(),
            sent_events: Vec::new(),
        }
    }

    /// Registers or returns an existing atom ID.
    pub fn define_atom(&mut self, name: &str) -> XcbAtom {
        if let Some(&atom) = self.atoms.get(name) {
            return atom;
        }
        let atom = self.next_atom;
        self.next_atom = self.next_atom.saturating_add(1);
        self.atoms.insert(name.to_string(), atom);
        atom
    }

    /// Sets a 32-bit window property `(window, atom) = value`.
    pub fn set_u32_property(&mut self, window: XcbWindow, atom: XcbAtom, value: u32) {
        self.u32_props.insert((window, atom), value);
    }

    /// Sets an `ATOM[]` property `(window, atom) = atoms`.
    pub fn set_atom_list_property(
        &mut self,
        window: XcbWindow,
        atom: XcbAtom,
        atoms: Vec<XcbAtom>,
    ) {
        self.atom_list_props.insert((window, atom), atoms);
    }

    /// Configures standard EWMH support on `root_window` with `wm_window` and
    /// the provided supported atom names.
    pub fn configure_ewmh(
        &mut self,
        root_window: XcbWindow,
        wm_window: XcbWindow,
        supported_atom_names: &[&str],
    ) {
        let check_atom = self.define_atom(NET_SUPPORTING_WM_CHECK_ATOM);
        let net_supported_atom = self.define_atom(NET_SUPPORTED_ATOM);
        self.set_u32_property(root_window, check_atom, wm_window);
        self.set_u32_property(wm_window, check_atom, wm_window);
        let supported_atoms: Vec<XcbAtom> = supported_atom_names
            .iter()
            .map(|name| self.define_atom(name))
            .collect();
        self.set_atom_list_property(root_window, net_supported_atom, supported_atoms);
    }
}

impl X11Connection for InMemoryX11Connection {
    fn intern_atom(&mut self, only_if_exists: bool, name: &str) -> XcbAtom {
        if let Some(&atom) = self.atoms.get(name) {
            atom
        } else if only_if_exists {
            XCB_NONE
        } else {
            self.define_atom(name)
        }
    }

    fn get_window_property_u32(&mut self, window: XcbWindow, atom: XcbAtom) -> Option<u32> {
        self.u32_props.get(&(window, atom)).copied()
    }

    fn get_atom_list_property(&mut self, window: XcbWindow, atom: XcbAtom) -> Vec<XcbAtom> {
        self.atom_list_props
            .get(&(window, atom))
            .cloned()
            .unwrap_or_default()
    }

    fn ungrab_pointer(&mut self, time: u32) {
        self.ungrab_pointer_calls.push(time);
    }

    fn send_client_message(
        &mut self,
        propagate: bool,
        destination: XcbWindow,
        event_mask: u32,
        event: XcbClientMessageEvent,
    ) {
        self.sent_events.push(X11SentEvent {
            propagate,
            destination,
            event_mask,
            event,
        });
    }
}

/// X11-specific fields of `qt_csd_menu_info::data.x11`.
#[derive(Clone, Default)]
pub struct X11MenuInfo {
    pub connection: Option<Arc<Mutex<dyn X11Connection>>>,
    pub root_window: XcbWindow,
}

/// Safe Rust representation of `qt_csd_menu_info`.
#[derive(Clone, Default)]
pub struct QtCsdMenuInfo {
    pub platform: QtCsdMenuPlatform,
    pub x11: X11MenuInfo,
    pub is_rtl: bool,
}

/// X11-specific fields of `qt_csd_menu_event::data.x11`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct X11MenuEvent {
    pub window: XcbWindow,
}

/// Safe Rust representation of `qt_csd_menu_event`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct QtCsdMenuEvent {
    pub platform: QtCsdMenuPlatform,
    pub x11: X11MenuEvent,
    pub x: i32,
    pub y: i32,
    pub window_state: QtCsdMenuWindowState,
}

/// Private state (`csd_menu_priv_t`) stored in `qt_csd_menu_t::p_sys`.
pub struct CsdMenuPriv {
    pub connection: Arc<Mutex<dyn X11Connection>>,
    pub gtk_show_window_menu_atom: XcbAtom,
    pub root_window: XcbWindow,
}

/// Module instance (`qt_csd_menu_t`).
#[derive(Default)]
pub struct QtCsdMenu {
    pub sys: Option<CsdMenuPriv>,
    pub warnings: Vec<String>,
    popup_enabled: bool,
}

impl QtCsdMenu {
    /// Creates an uninitialized `QtCsdMenu` instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if `X11CSDMenuOpen` succeeded and bound the popup handler.
    pub fn is_open(&self) -> bool {
        self.popup_enabled && self.sys.is_some()
    }

    /// Invokes the bound `CSDMenuPopup` handler.
    pub fn popup(&mut self, event: &QtCsdMenuEvent) -> VlcResult<bool> {
        csd_menu_popup(self, event)
    }

    fn warn(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }
}

/// Mirrors static `CSDMenuPopup(qt_csd_menu_t* p_this, qt_csd_menu_event* event)`.
///
/// Validates `event.platform == QT_CSD_PLATFORM_X11`, ungrabs the pointer with
/// `XCB_CURRENT_TIME`, and sends `_GTK_SHOW_WINDOW_MENU` as an
/// `XCB_CLIENT_MESSAGE` to `sys.root_window`.
pub fn csd_menu_popup(menu: &mut QtCsdMenu, event: &QtCsdMenuEvent) -> VlcResult<bool> {
    if !menu.popup_enabled {
        return Err(VlcError::Generic("CSD menu popup handler not initialized".to_string()));
    }
    let sys = menu
        .sys
        .as_ref()
        .ok_or_else(|| VlcError::Generic("CSD menu private state missing".to_string()))?;

    if event.platform != QT_CSD_PLATFORM_X11 {
        return Err(VlcError::InvalidArg(format!(
            "expected QT_CSD_PLATFORM_X11, got {:?}",
            event.platform
        )));
    }

    let x11event = XcbClientMessageEvent::new_gtk_show_window_menu(
        sys.gtk_show_window_menu_atom,
        event.x11.window,
        event.x,
        event.y,
    );

    let mut conn = sys
        .connection
        .lock()
        .map_err(|_| VlcError::Generic("X11 connection lock poisoned".to_string()))?;
    // Ungrab pointer to allow the window manager to grab it.
    conn.ungrab_pointer(XCB_CURRENT_TIME);
    conn.send_client_message(false, sys.root_window, X11_CSD_POPUP_EVENT_MASK, x11event);
    Ok(true)
}

/// Mirrors `X11CSDMenuOpen(qt_csd_menu_t* p_this, qt_csd_menu_info* info)`.
pub fn x11_csd_menu_open(menu: &mut QtCsdMenu, info: &QtCsdMenuInfo) -> VlcResult<()> {
    menu.sys = None;
    menu.popup_enabled = false;

    if info.platform != QT_CSD_PLATFORM_X11 {
        return Err(VlcError::Generic("unsupported CSD menu platform".to_string()));
    }

    let connection = match &info.x11.connection {
        Some(conn) if info.x11.root_window != XCB_NONE => Arc::clone(conn),
        _ => {
            menu.warn("X11 connection or root window missing");
            return Err(VlcError::Generic(
                "X11 connection or root window missing".to_string(),
            ));
        }
    };

    let gtk_show_window_menu_atom = {
        let mut conn = connection
            .lock()
            .map_err(|_| VlcError::Generic("X11 connection lock poisoned".to_string()))?;

        let atom = get_intern_atom(&mut *conn, GTK_SHOW_WINDOW_MENU_ATOM);
        if atom == XCB_NONE {
            return Err(VlcError::Generic(
                "_GTK_SHOW_WINDOW_MENU atom unavailable".to_string(),
            ));
        }

        if !wm_net_support(&mut *conn, info.x11.root_window, atom) {
            return Err(VlcError::Generic(
                "window manager does not support _GTK_SHOW_WINDOW_MENU".to_string(),
            ));
        }
        atom
    };

    menu.sys = Some(CsdMenuPriv {
        connection,
        gtk_show_window_menu_atom,
        root_window: info.x11.root_window,
    });
    menu.popup_enabled = true;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_rejects_non_x11_and_missing_connection_or_root() {
        let mut menu = QtCsdMenu::new();
        let non_x11 = QtCsdMenuInfo {
            platform: QT_CSD_PLATFORM_WAYLAND,
            ..Default::default()
        };
        assert!(x11_csd_menu_open(&mut menu, &non_x11).is_err());
        assert!(menu.warnings.is_empty());
        assert!(!menu.is_open());

        let missing_conn = QtCsdMenuInfo {
            platform: QT_CSD_PLATFORM_X11,
            x11: X11MenuInfo {
                connection: None,
                root_window: 0x100,
            },
            is_rtl: false,
        };
        assert!(x11_csd_menu_open(&mut menu, &missing_conn).is_err());
        assert_eq!(menu.warnings, vec!["X11 connection or root window missing"]);

        let conn: Arc<Mutex<dyn X11Connection>> = Arc::new(Mutex::new(InMemoryX11Connection::new()));
        let missing_root = QtCsdMenuInfo {
            platform: QT_CSD_PLATFORM_X11,
            x11: X11MenuInfo {
                connection: Some(conn),
                root_window: XCB_NONE,
            },
            is_rtl: false,
        };
        assert!(x11_csd_menu_open(&mut menu, &missing_root).is_err());
        assert_eq!(menu.warnings.len(), 2);
        assert!(menu.sys.is_none());
    }

    #[test]
    fn open_and_popup_sends_gtk_show_window_menu_event() {
        let root_window = 0x0000_0100;
        let wm_window = 0x0000_0200;
        let target_window = 0x0042_0001;

        let conn = Arc::new(Mutex::new(InMemoryX11Connection::new()));
        let expected_atom = {
            let mut guard = conn.lock().unwrap();
            guard.configure_ewmh(root_window, wm_window, &[GTK_SHOW_WINDOW_MENU_ATOM]);
            guard.intern_atom(true, GTK_SHOW_WINDOW_MENU_ATOM)
        };
        assert_ne!(expected_atom, XCB_NONE);

        let conn_dyn: Arc<Mutex<dyn X11Connection>> = conn.clone();
        let info = QtCsdMenuInfo {
            platform: QT_CSD_PLATFORM_X11,
            x11: X11MenuInfo {
                connection: Some(conn_dyn),
                root_window,
            },
            is_rtl: false,
        };

        let mut menu = QtCsdMenu::new();
        assert!(x11_csd_menu_open(&mut menu, &info).is_ok());
        assert!(menu.is_open());

        let event = QtCsdMenuEvent {
            platform: QT_CSD_PLATFORM_X11,
            x11: X11MenuEvent {
                window: target_window,
            },
            x: 120,
            y: -24,
            window_state: QtCsdMenuWindowState::MAXIMIZED,
        };
        assert_eq!(menu.popup(&event), Ok(true));

        let guard = conn.lock().unwrap();
        assert_eq!(guard.ungrab_pointer_calls, vec![XCB_CURRENT_TIME]);
        assert_eq!(guard.sent_events.len(), 1);
        let sent = guard.sent_events[0];
        assert!(!sent.propagate);
        assert_eq!(sent.destination, root_window);
        assert_eq!(sent.event_mask, X11_CSD_POPUP_EVENT_MASK);
        assert_eq!(sent.event.response_type, XCB_CLIENT_MESSAGE);
        assert_eq!(sent.event.format, XCB_CLIENT_MESSAGE_FORMAT_32);
        assert_eq!(sent.event.sequence, 0);
        assert_eq!(sent.event.window, target_window);
        assert_eq!(sent.event.msg_type, expected_atom);
        assert_eq!(sent.event.data32, [0, 120, (-24i32) as u32, 0, 0]);
    }

    #[test]
    fn wm_net_support_requires_valid_supporting_wm_check() {
        let root_window = 0x10;
        let wm_window = 0x20;
        let mut conn = InMemoryX11Connection::new();
        let check_atom = conn.define_atom(NET_SUPPORTING_WM_CHECK_ATOM);
        let net_supported_atom = conn.define_atom(NET_SUPPORTED_ATOM);
        let gtk_menu_atom = conn.define_atom(GTK_SHOW_WINDOW_MENU_ATOM);

        conn.set_u32_property(root_window, check_atom, wm_window);
        conn.set_atom_list_property(root_window, net_supported_atom, vec![gtk_menu_atom]);

        // Missing self-referential _NET_SUPPORTING_WM_CHECK on wm_window -> false.
        assert!(!wm_net_support(&mut conn, root_window, gtk_menu_atom));

        // Mismatched value on wm_window -> false.
        conn.set_u32_property(wm_window, check_atom, wm_window + 1);
        assert!(!wm_net_support(&mut conn, root_window, gtk_menu_atom));

        // Matching value on wm_window -> true.
        conn.set_u32_property(wm_window, check_atom, wm_window);
        assert!(wm_net_support(&mut conn, root_window, gtk_menu_atom));

        // Unlisted atom -> false.
        let other_atom = conn.define_atom("_NET_WM_ACTION_MOVE");
        assert!(!wm_net_support(&mut conn, root_window, other_atom));
    }

    #[test]
    fn client_message_wire_roundtrip() {
        let msg = XcbClientMessageEvent::new_gtk_show_window_menu(42, 0x1234_5678, 640, 480);
        let bytes = msg.to_wire_le_bytes();
        assert_eq!(bytes[0], XCB_CLIENT_MESSAGE);
        assert_eq!(bytes[1], XCB_CLIENT_MESSAGE_FORMAT_32);
        let decoded = XcbClientMessageEvent::from_wire_le_bytes(&bytes);
        assert_eq!(decoded, msg);
    }
}
