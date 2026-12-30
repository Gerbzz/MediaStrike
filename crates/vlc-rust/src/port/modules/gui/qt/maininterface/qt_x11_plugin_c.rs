//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/qt_x11_plugin.c`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/maininterface/qt_x11_plugin.c`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later distribution)
//!
//! Declares the `"qtcsdmenu"` VLC module descriptor for Qt extra X11 features
//! (`QtX11`, capability score `10`) and exposes the safe pure-Rust entry contract
//! corresponding to `X11CSDMenuOpen`.

use crate::prelude::{VlcError, VlcResult};

/// Short name registered via `set_shortname(N_("QtX11"))`.
pub const MODULE_SHORTNAME: &str = "QtX11";

/// Description registered via `set_description(N_("Qt extra X11 features"))`.
pub const MODULE_DESCRIPTION: &str = "Qt extra X11 features";

/// Capability name registered via `set_capability("qtcsdmenu", 10)`.
pub const MODULE_CAPABILITY: &str = "qtcsdmenu";

/// Capability priority score registered via `set_capability("qtcsdmenu", 10)`.
pub const MODULE_SCORE: i32 = 10;

/// Upstream C callback symbol name registered via `set_callback(X11CSDMenuOpen)`.
pub const MODULE_CALLBACK_NAME: &str = "X11CSDMenuOpen";

/// Static VLC plugin module descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub callback_name: &'static str,
}

impl VlcModuleDescriptor {
    /// Returns whether this module provides the requested VLC capability.
    pub fn matches_capability(&self, capability: &str) -> bool {
        self.capability == capability && self.score > 0
    }
}

/// Returns the constant module descriptor defined by `modules/gui/qt/maininterface/qt_x11_plugin.c`.
pub const fn vlc_module_descriptor() -> VlcModuleDescriptor {
    VlcModuleDescriptor {
        shortname: MODULE_SHORTNAME,
        description: MODULE_DESCRIPTION,
        capability: MODULE_CAPABILITY,
        score: MODULE_SCORE,
        callback_name: MODULE_CALLBACK_NAME,
    }
}

/// Windowing platform identifier (`qt_csd_menu_platform` from `util/csdmenu_module.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtCsdPlatform {
    #[default]
    Unknown,
    Wayland,
    X11,
    Windows,
}

/// Window state bitmask (`qt_csd_menu_window_state` from `util/csdmenu_module.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtCsdWindowState(pub u32);

impl QtCsdWindowState {
    pub const NONE: Self = Self(0);
    pub const FULLSCREEN: Self = Self(1 << 0);
    pub const MAXIMIZED: Self = Self(1 << 1);
    pub const MINIMIZED: Self = Self(1 << 2);
    pub const FIXED_SIZE: Self = Self(1 << 3);

    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }
}

/// Window and platform information passed to `X11CSDMenuOpen` (`qt_csd_menu_info`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QtCsdMenuInfo {
    pub platform: QtCsdPlatform,
    pub x11_has_connection: bool,
    pub x11_root_window: u32,
    pub is_rtl: bool,
}

impl QtCsdMenuInfo {
    /// Constructs X11 CSD menu initialization info.
    pub const fn new_x11(x11_has_connection: bool, x11_root_window: u32, is_rtl: bool) -> Self {
        Self {
            platform: QtCsdPlatform::X11,
            x11_has_connection,
            x11_root_window,
            is_rtl,
        }
    }
}

/// Popup menu trigger event (`qt_csd_menu_event`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct QtCsdMenuEvent {
    pub platform: QtCsdPlatform,
    pub x11_window: u32,
    pub x: i32,
    pub y: i32,
    pub window_state: QtCsdWindowState,
}

/// Active state of a `qtcsdmenu` instance (`qt_csd_menu_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QtCsdMenu {
    pub opened: bool,
    pub root_window: u32,
    pub is_rtl: bool,
    pub menu_visible: bool,
    pub last_popup_coords: Option<(i32, i32)>,
}

impl QtCsdMenu {
    /// Creates an unopened `QtCsdMenu` handle.
    pub const fn new() -> Self {
        Self {
            opened: false,
            root_window: 0,
            is_rtl: false,
            menu_visible: false,
            last_popup_coords: None,
        }
    }

    /// Validates and records a popup request on an opened X11 CSD menu instance.
    pub fn popup(&mut self, event: &QtCsdMenuEvent) -> VlcResult<bool> {
        if !self.opened {
            return Err(VlcError::NoObj);
        }
        if event.platform != QtCsdPlatform::X11 {
            return Err(VlcError::Unsupported(
                "QtX11 CSD menu only handles X11 events".to_string(),
            ));
        }
        if event.x11_window == 0 {
            return Err(VlcError::InvalidArg(
                "X11 popup event requires a non-zero window ID".to_string(),
            ));
        }
        self.menu_visible = true;
        self.last_popup_coords = Some((event.x, event.y));
        Ok(true)
    }

    /// Marks the menu hidden when dismissed.
    pub fn hide(&mut self) {
        self.menu_visible = false;
    }
}

/// Entry-point callback corresponding to `int X11CSDMenuOpen(qt_csd_menu_t* obj, qt_csd_menu_info* info)`.
///
/// Validates that the caller targets `QtCsdPlatform::X11` with an active XCB connection
/// and non-zero root window, then initializes `menu`.
pub fn x11_csd_menu_open(menu: &mut QtCsdMenu, info: &QtCsdMenuInfo) -> VlcResult<()> {
    if info.platform != QtCsdPlatform::X11 {
        return Err(VlcError::Unsupported(
            "QtX11 qtcsdmenu module requires X11 platform".to_string(),
        ));
    }
    if !info.x11_has_connection {
        return Err(VlcError::InvalidArg(
            "X11CSDMenuOpen requires an active XCB connection".to_string(),
        ));
    }
    if info.x11_root_window == 0 {
        return Err(VlcError::InvalidArg(
            "X11CSDMenuOpen requires a non-zero X11 root window".to_string(),
        ));
    }

    menu.opened = true;
    menu.root_window = info.x11_root_window;
    menu.is_rtl = info.is_rtl;
    menu.menu_visible = false;
    menu.last_popup_coords = None;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_matches_upstream_qt_x11_plugin() {
        let desc = vlc_module_descriptor();
        assert_eq!(desc.shortname, "QtX11");
        assert_eq!(desc.description, "Qt extra X11 features");
        assert_eq!(desc.capability, "qtcsdmenu");
        assert_eq!(desc.score, 10);
        assert_eq!(desc.callback_name, "X11CSDMenuOpen");
        assert!(desc.matches_capability("qtcsdmenu"));
        assert!(!desc.matches_capability("interface"));
    }

    #[test]
    fn x11_csd_menu_open_validates_platform_and_connection() {
        let mut menu = QtCsdMenu::new();

        let wayland_info = QtCsdMenuInfo {
            platform: QtCsdPlatform::Wayland,
            ..QtCsdMenuInfo::default()
        };
        assert!(matches!(
            x11_csd_menu_open(&mut menu, &wayland_info),
            Err(VlcError::Unsupported(_))
        ));
        assert!(!menu.opened);

        let no_conn_info = QtCsdMenuInfo::new_x11(false, 0x0000_0100, false);
        assert!(matches!(
            x11_csd_menu_open(&mut menu, &no_conn_info),
            Err(VlcError::InvalidArg(_))
        ));

        let zero_root_info = QtCsdMenuInfo::new_x11(true, 0, false);
        assert!(matches!(
            x11_csd_menu_open(&mut menu, &zero_root_info),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn x11_csd_menu_open_and_popup_state_transitions() {
        let mut menu = QtCsdMenu::new();
        let info = QtCsdMenuInfo::new_x11(true, 0x0000_0400, true);
        assert_eq!(x11_csd_menu_open(&mut menu, &info), Ok(()));
        assert!(menu.opened);
        assert_eq!(menu.root_window, 0x0000_0400);
        assert!(menu.is_rtl);
        assert!(!menu.menu_visible);

        let event = QtCsdMenuEvent {
            platform: QtCsdPlatform::X11,
            x11_window: 0x0020_0001,
            x: 120,
            y: 42,
            window_state: QtCsdWindowState::MAXIMIZED,
        };
        assert!(event.window_state.contains(QtCsdWindowState::MAXIMIZED));
        assert!(!event.window_state.contains(QtCsdWindowState::FULLSCREEN));
        assert_eq!(menu.popup(&event), Ok(true));
        assert!(menu.menu_visible);
        assert_eq!(menu.last_popup_coords, Some((120, 42)));

        menu.hide();
        assert!(!menu.menu_visible);
    }
}
