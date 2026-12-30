//! Pure-Rust port of upstream `videolan/vlc` header `modules/gui/qt/util/csdmenu_x11.h`.
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Declares the X11 Client-Side Decoration (CSD) window menu opener (`X11CSDMenuOpen`)
//! and the self-contained pure-Rust equivalents of the module interface types from
//! `csdmenu_module.h` required by this header contract.

use std::fmt;

use crate::prelude::*;

/// X11 EWMH/GTK atom used to request the window manager to display the window menu.
pub const GTK_SHOW_WINDOW_MENU_ATOM_NAME: &str = "_GTK_SHOW_WINDOW_MENU";

/// XCB client message response type (`XCB_CLIENT_MESSAGE`).
pub const XCB_CLIENT_MESSAGE: u8 = 33;

/// XCB event mask bits used when sending the `_GTK_SHOW_WINDOW_MENU` client message
/// (`XCB_EVENT_MASK_SUBSTRUCTURE_REDIRECT | XCB_EVENT_MASK_SUBSTRUCTURE_NOTIFY`).
pub const XCB_EVENT_MASK_SUBSTRUCTURE_REDIRECT: u32 = 1 << 20;
pub const XCB_EVENT_MASK_SUBSTRUCTURE_NOTIFY: u32 = 1 << 19;
pub const X11_CSD_MENU_EVENT_MASK: u32 =
    XCB_EVENT_MASK_SUBSTRUCTURE_REDIRECT | XCB_EVENT_MASK_SUBSTRUCTURE_NOTIFY;

/// XCB timestamp constant (`XCB_CURRENT_TIME`).
pub const XCB_CURRENT_TIME: u32 = 0;

/// Platform identifier corresponding to `qt_csd_menu_platform`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtCsdMenuPlatform {
    #[default]
    Unknown,
    Wayland,
    X11,
    Windows,
}

/// Window state bitflags corresponding to `qt_csd_menu_window_state`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtCsdMenuWindowState(pub u32);

impl QtCsdMenuWindowState {
    pub const FULLSCREEN: Self = Self(1 << 0);
    pub const MAXIMIZED: Self = Self(1 << 1);
    pub const MINIMIZED: Self = Self(1 << 2);
    pub const FIXED_SIZE: Self = Self(1 << 3);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Safe pure-Rust representation of an X11 `xcb_client_message_event_t` (format 32).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct X11ClientMessageEvent {
    pub response_type: u8,
    pub format: u8,
    pub sequence: u16,
    pub window: u32,
    pub message_type: u32,
    pub data32: [u32; 5],
}

impl X11ClientMessageEvent {
    /// Builds a `_GTK_SHOW_WINDOW_MENU` client message for `(x, y)` on `window`.
    pub fn show_window_menu(atom: u32, window: u32, x: i32, y: i32) -> Self {
        Self {
            response_type: XCB_CLIENT_MESSAGE,
            format: 32,
            sequence: 0,
            window,
            message_type: atom,
            data32: [0, x as u32, y as u32, 0, 0],
        }
    }
}

/// Safe trait abstracting the XCB operations required by `X11CSDMenuOpen` and `CSDMenuPopup`.
pub trait X11CsdBackend: fmt::Debug {
    /// Interns an X11 atom by name, returning `0` if unavailable.
    fn intern_atom(&mut self, name: &str) -> u32;

    /// Returns `true` if `root_window` advertises support for `atom` via `_NET_SUPPORTED`.
    fn wm_net_support(&self, root_window: u32, atom: u32) -> bool;

    /// Ungrabs the pointer before transferring interaction to the window manager.
    fn ungrab_pointer(&mut self, time: u32);

    /// Sends a client message event to `destination_window` with `event_mask`.
    fn send_client_message(
        &mut self,
        propagate: bool,
        destination_window: u32,
        event_mask: u32,
        event: X11ClientMessageEvent,
    );
}

/// Platform-specific initialization payload corresponding to `qt_csd_menu_info::data`.
#[derive(Debug, Default)]
pub enum QtCsdPlatformInfo {
    #[default]
    Unknown,
    X11 {
        connection: Option<Box<dyn X11CsdBackend>>,
        root_window: u32,
    },
    Wayland {
        display_id: usize,
        toplevel_id: usize,
    },
    Windows {
        hwnd: usize,
    },
}

/// Initialization parameters corresponding to `qt_csd_menu_info`.
#[derive(Debug, Default)]
pub struct QtCsdMenuInfo {
    pub platform: QtCsdMenuPlatform,
    pub data: QtCsdPlatformInfo,
    pub is_rtl: bool,
}

impl QtCsdMenuInfo {
    /// Creates an X11 `QtCsdMenuInfo` descriptor.
    pub fn for_x11(connection: Box<dyn X11CsdBackend>, root_window: u32, is_rtl: bool) -> Self {
        Self {
            platform: QtCsdMenuPlatform::X11,
            data: QtCsdPlatformInfo::X11 {
                connection: Some(connection),
                root_window,
            },
            is_rtl,
        }
    }
}

/// Platform-specific popup event payload corresponding to `qt_csd_menu_event::data`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum QtCsdPlatformEventData {
    Unknown,
    X11 { window: u32 },
    Wayland { seat_id: usize, serial: u32 },
    Win32 { hwnd: usize },
}

/// Popup request corresponding to `qt_csd_menu_event`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct QtCsdMenuEvent {
    pub platform: QtCsdMenuPlatform,
    pub data: QtCsdPlatformEventData,
    pub x: i32,
    pub y: i32,
    pub window_state: QtCsdMenuWindowState,
}

impl QtCsdMenuEvent {
    /// Creates an X11 CSD menu popup event.
    pub fn for_x11(window: u32, x: i32, y: i32, window_state: QtCsdMenuWindowState) -> Self {
        Self {
            platform: QtCsdMenuPlatform::X11,
            data: QtCsdPlatformEventData::X11 { window },
            x,
            y,
            window_state,
        }
    }
}

/// Private state for an opened X11 CSD menu (`csd_menu_priv_t`).
#[derive(Debug)]
pub struct X11CsdMenuState {
    pub connection: Box<dyn X11CsdBackend>,
    pub gtk_show_window_menu_atom: u32,
    pub root_window: u32,
}

/// Opened CSD menu handle corresponding to `qt_csd_menu_t`.
#[derive(Debug, Default)]
pub struct QtCsdMenu {
    pub sys: Option<X11CsdMenuState>,
}

impl QtCsdMenu {
    /// Creates an uninitialized CSD menu handle.
    pub fn new() -> Self {
        Self { sys: None }
    }

    /// Dispatches a CSD window menu popup request (`CSDMenuPopup`).
    pub fn popup(&mut self, event: &QtCsdMenuEvent) -> VlcResult<bool> {
        if event.platform != QtCsdMenuPlatform::X11 {
            return Err(VlcError::InvalidArg(
                "X11 CSD menu popup requires QT_CSD_PLATFORM_X11".to_string(),
            ));
        }

        let window = match event.data {
            QtCsdPlatformEventData::X11 { window } if window != 0 => window,
            QtCsdPlatformEventData::X11 { .. } => {
                return Err(VlcError::InvalidArg(
                    "X11 CSD menu event has zero window ID".to_string(),
                ));
            }
            _ => {
                return Err(VlcError::InvalidArg(
                    "CSD menu event payload does not match X11".to_string(),
                ));
            }
        };

        let sys = self.sys.as_mut().ok_or_else(|| {
            VlcError::Generic("X11 CSD menu handle is not initialized".to_string())
        })?;

        let msg = X11ClientMessageEvent::show_window_menu(
            sys.gtk_show_window_menu_atom,
            window,
            event.x,
            event.y,
        );
        sys.connection.ungrab_pointer(XCB_CURRENT_TIME);
        sys.connection
            .send_client_message(false, sys.root_window, X11_CSD_MENU_EVENT_MASK, msg);

        Ok(true)
    }
}

/// Opens and initializes an X11 CSD menu module (`X11CSDMenuOpen`).
///
/// Validates that `info` targets `QtCsdMenuPlatform::X11` with a valid backend connection
/// and non-zero `root_window`, interns `_GTK_SHOW_WINDOW_MENU`, verifies `_NET_SUPPORTED`,
/// and attaches the initialized `X11CsdMenuState` to `menu`.
pub fn x11_csd_menu_open(menu: &mut QtCsdMenu, info: &mut QtCsdMenuInfo) -> VlcResult<()> {
    menu.sys = None;

    if info.platform != QtCsdMenuPlatform::X11 {
        return Err(VlcError::Generic(
            "platform is not QT_CSD_PLATFORM_X11".to_string(),
        ));
    }

    let (connection, root_window) = match &mut info.data {
        QtCsdPlatformInfo::X11 {
            connection,
            root_window,
        } if *root_window != 0 => match connection.take() {
            Some(conn) => (conn, *root_window),
            None => {
                return Err(VlcError::Generic(
                    "X11 connection or root window missing".to_string(),
                ));
            }
        },
        _ => {
            return Err(VlcError::Generic(
                "X11 connection or root window missing".to_string(),
            ));
        }
    };

    let mut conn = connection;
    let atom = conn.intern_atom(GTK_SHOW_WINDOW_MENU_ATOM_NAME);
    if atom == 0 || !conn.wm_net_support(root_window, atom) {
        if let QtCsdPlatformInfo::X11 { connection, .. } = &mut info.data {
            *connection = Some(conn);
        }
        return Err(VlcError::Generic(
            "window manager does not support _GTK_SHOW_WINDOW_MENU".to_string(),
        ));
    }

    menu.sys = Some(X11CsdMenuState {
        connection: conn,
        gtk_show_window_menu_atom: atom,
        root_window,
    });

    Ok(())
}

/// C-style alias matching the upstream declaration name `X11CSDMenuOpen`.
#[allow(non_snake_case)]
pub fn X11CSDMenuOpen(obj: &mut QtCsdMenu, info: &mut QtCsdMenuInfo) -> VlcResult<()> {
    x11_csd_menu_open(obj, info)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Debug, Default)]
    struct MockLog {
        ungrabbed_times: Vec<u32>,
        sent_messages: Vec<(bool, u32, u32, X11ClientMessageEvent)>,
        last_interned_name: Option<String>,
    }

    #[derive(Debug, Clone)]
    struct MockX11Backend {
        atom_id: u32,
        net_supported: bool,
        log: Arc<Mutex<MockLog>>,
    }

    impl MockX11Backend {
        fn new(atom_id: u32, net_supported: bool) -> (Self, Arc<Mutex<MockLog>>) {
            let log = Arc::new(Mutex::new(MockLog::default()));
            (
                Self {
                    atom_id,
                    net_supported,
                    log: Arc::clone(&log),
                },
                log,
            )
        }
    }

    impl X11CsdBackend for MockX11Backend {
        fn intern_atom(&mut self, name: &str) -> u32 {
            self.log.lock().unwrap().last_interned_name = Some(name.to_string());
            self.atom_id
        }

        fn wm_net_support(&self, _root_window: u32, atom: u32) -> bool {
            self.net_supported && atom != 0
        }

        fn ungrab_pointer(&mut self, time: u32) {
            self.log.lock().unwrap().ungrabbed_times.push(time);
        }

        fn send_client_message(
            &mut self,
            propagate: bool,
            destination_window: u32,
            event_mask: u32,
            event: X11ClientMessageEvent,
        ) {
            self.log
                .lock()
                .unwrap()
                .sent_messages
                .push((propagate, destination_window, event_mask, event));
        }
    }

    #[test]
    fn open_rejects_non_x11_platform() {
        let mut menu = QtCsdMenu::new();
        let mut info = QtCsdMenuInfo {
            platform: QtCsdMenuPlatform::Wayland,
            data: QtCsdPlatformInfo::Wayland {
                display_id: 1,
                toplevel_id: 2,
            },
            is_rtl: false,
        };

        let res = X11CSDMenuOpen(&mut menu, &mut info);
        assert!(res.is_err());
        assert!(menu.sys.is_none());
    }

    #[test]
    fn open_rejects_missing_connection_or_zero_root_window() {
        let mut menu = QtCsdMenu::new();
        let mut info_no_conn = QtCsdMenuInfo {
            platform: QtCsdMenuPlatform::X11,
            data: QtCsdPlatformInfo::X11 {
                connection: None,
                root_window: 0x100,
            },
            is_rtl: false,
        };
        assert!(X11CSDMenuOpen(&mut menu, &mut info_no_conn).is_err());

        let (backend, _) = MockX11Backend::new(42, true);
        let mut info_zero_root = QtCsdMenuInfo::for_x11(Box::new(backend), 0, false);
        assert!(X11CSDMenuOpen(&mut menu, &mut info_zero_root).is_err());
    }

    #[test]
    fn open_rejects_unsupported_wm_or_zero_atom() {
        let mut menu = QtCsdMenu::new();

        let (backend_zero_atom, _) = MockX11Backend::new(0, true);
        let mut info_zero_atom = QtCsdMenuInfo::for_x11(Box::new(backend_zero_atom), 0x10, false);
        assert!(X11CSDMenuOpen(&mut menu, &mut info_zero_atom).is_err());
        assert!(menu.sys.is_none());

        let (backend_no_support, _) = MockX11Backend::new(77, false);
        let mut info_no_support =
            QtCsdMenuInfo::for_x11(Box::new(backend_no_support), 0x10, false);
        assert!(X11CSDMenuOpen(&mut menu, &mut info_no_support).is_err());
        assert!(menu.sys.is_none());
    }

    #[test]
    fn open_and_popup_sends_gtk_show_window_menu_client_message() {
        let mut menu = QtCsdMenu::new();
        let (backend, log) = MockX11Backend::new(345, true);
        let mut info = QtCsdMenuInfo::for_x11(Box::new(backend), 0xAA, false);

        assert_eq!(X11CSDMenuOpen(&mut menu, &mut info), Ok(()));
        assert!(menu.sys.is_some());

        let event = QtCsdMenuEvent::for_x11(
            0xBB,
            120,
            45,
            QtCsdMenuWindowState::MAXIMIZED.union(QtCsdMenuWindowState::FIXED_SIZE),
        );
        assert!(event.window_state.contains(QtCsdMenuWindowState::MAXIMIZED));
        assert_eq!(menu.popup(&event), Ok(true));

        let expected = X11ClientMessageEvent::show_window_menu(345, 0xBB, 120, 45);
        assert_eq!(expected.response_type, XCB_CLIENT_MESSAGE);
        assert_eq!(expected.format, 32);
        assert_eq!(expected.data32, [0, 120, 45, 0, 0]);

        let guard = log.lock().unwrap();
        assert_eq!(
            guard.last_interned_name.as_deref(),
            Some(GTK_SHOW_WINDOW_MENU_ATOM_NAME)
        );
        assert_eq!(guard.ungrabbed_times, vec![XCB_CURRENT_TIME]);
        assert_eq!(
            guard.sent_messages,
            vec![(false, 0xAA, X11_CSD_MENU_EVENT_MASK, expected)]
        );
    }

    #[test]
    fn popup_rejects_invalid_events_and_uninitialized_menu() {
        let mut uninit = QtCsdMenu::new();
        let valid_event = QtCsdMenuEvent::for_x11(0xBB, 10, 20, QtCsdMenuWindowState::default());
        assert!(uninit.popup(&valid_event).is_err());

        let (backend, _) = MockX11Backend::new(345, true);
        let mut info = QtCsdMenuInfo::for_x11(Box::new(backend), 0xAA, false);
        assert_eq!(X11CSDMenuOpen(&mut uninit, &mut info), Ok(()));

        let zero_win = QtCsdMenuEvent::for_x11(0, 10, 20, QtCsdMenuWindowState::default());
        assert!(matches!(uninit.popup(&zero_win), Err(VlcError::InvalidArg(_))));

        let wayland_event = QtCsdMenuEvent {
            platform: QtCsdMenuPlatform::Wayland,
            data: QtCsdPlatformEventData::Wayland {
                seat_id: 1,
                serial: 2,
            },
            x: 10,
            y: 20,
            window_state: QtCsdMenuWindowState::default(),
        };
        assert!(matches!(
            uninit.popup(&wayland_event),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
