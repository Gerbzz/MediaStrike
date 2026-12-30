//! Pure-Rust port of `videolan/vlc` header `modules/gui/qt/util/csdmenu_win32.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/csdmenu_win32.h` (approx. 33 LOC)
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (GPL-2.0-or-later; upstream VLC core also permits LGPL-2.1-or-later
//!   for library components).
//!
//! This module provides the pure-Rust Win32 Client-Side Decoration (CSD) system
//! menu entry-point declaration (`QtWin32CSDMenuOpen`) and its self-contained
//! interface types (`QtCsdMenu`, `QtCsdMenuInfo`, `QtCsdMenuEvent`,
//! `QtCsdMenuPlatform`, `QtCsdWindowState`), matching the C contract defined by
//! `csdmenu_win32.h` and `csdmenu_module.h`.

use std::any::Any;
use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};
use std::sync::Arc;

use crate::prelude::*;

/// Upstream C header include guard (`#define CSDMENU_WIN32_H`).
pub const CSDMENU_WIN32_H_GUARD: &str = "CSDMENU_WIN32_H";

/// Upstream VLC return code equivalents for `int QtWin32CSDMenuOpen(...)`.
pub const VLC_SUCCESS_CODE: i32 = 0;
pub const VLC_EGENERIC_CODE: i32 = -1;
pub const VLC_ENOMEM_CODE: i32 = -12;

/// Target windowing platform for Qt CSD system menus (`qt_csd_menu_platform`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtCsdMenuPlatform {
    #[default]
    Unknown = 0,
    Wayland = 1,
    X11 = 2,
    Windows = 3,
}

/// Bitmask of CSD window state flags (`qt_csd_menu_window_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtCsdWindowState(u32);

impl QtCsdWindowState {
    pub const NONE: Self = Self(0);
    pub const FULLSCREEN: Self = Self(1 << 0);
    pub const MAXIMIZED: Self = Self(1 << 1);
    pub const MINIMIZED: Self = Self(1 << 2);
    pub const FIXED_SIZE: Self = Self(1 << 3);

    const ALL_MASK: u32 =
        Self::FULLSCREEN.0 | Self::MAXIMIZED.0 | Self::MINIMIZED.0 | Self::FIXED_SIZE.0;

    /// Creates a state value from raw bits, masking to known flags.
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & Self::ALL_MASK)
    }

    /// Returns the underlying bitmask.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns `true` if any bit in `other` is set in `self`.
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    /// Sets the flags in `other`.
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Clears the flags in `other`.
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

impl BitOr for QtCsdWindowState {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for QtCsdWindowState {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for QtCsdWindowState {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for QtCsdWindowState {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

/// Callback invoked when the CSD menu transitions between visible and hidden
/// (`notifyMenuVisibleCallback`).
pub type NotifyMenuVisibleCallback = Arc<dyn Fn(bool) + Send + Sync>;

/// Platform-specific window handles passed during menu initialization
/// (`qt_csd_menu_info::data`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtCsdPlatformInfo {
    #[default]
    Unknown,
    X11 {
        connection: usize,
        root_window: u32,
    },
    Wayland {
        display: usize,
        toplevel: usize,
    },
    Windows {
        hwnd: usize,
    },
}

/// Platform-dependent metadata for opening a Qt CSD menu (`qt_csd_menu_info`).
#[derive(Clone, Default)]
pub struct QtCsdMenuInfo {
    pub platform: QtCsdMenuPlatform,
    pub data: QtCsdPlatformInfo,
    pub is_rtl: bool,
    pub notify_menu_visible: Option<NotifyMenuVisibleCallback>,
    pub user_data_tag: usize,
}

impl QtCsdMenuInfo {
    /// Creates an info descriptor configured for Win32 (`QT_CSD_PLATFORM_WINDOWS`).
    pub fn for_windows(hwnd: usize, is_rtl: bool) -> Self {
        Self {
            platform: QtCsdMenuPlatform::Windows,
            data: QtCsdPlatformInfo::Windows { hwnd },
            is_rtl,
            notify_menu_visible: None,
            user_data_tag: 0,
        }
    }

    /// Attaches a visibility notification callback.
    pub fn with_visibility_callback<F>(mut self, cb: F) -> Self
    where
        F: Fn(bool) + Send + Sync + 'static,
    {
        self.notify_menu_visible = Some(Arc::new(cb));
        self
    }
}

impl fmt::Debug for QtCsdMenuInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QtCsdMenuInfo")
            .field("platform", &self.platform)
            .field("data", &self.data)
            .field("is_rtl", &self.is_rtl)
            .field("has_notify_menu_visible", &self.notify_menu_visible.is_some())
            .field("user_data_tag", &self.user_data_tag)
            .finish()
    }
}

/// Platform-specific handles attached to a popup event (`qt_csd_menu_event::data`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtCsdPlatformEvent {
    #[default]
    Unknown,
    Wayland {
        seat: usize,
        serial: u32,
    },
    X11 {
        window: u32,
    },
    Win32 {
        hwnd: usize,
    },
}

/// Popup event descriptor delivered to `qt_csd_menu_t::popup` (`qt_csd_menu_event`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtCsdMenuEvent {
    pub platform: QtCsdMenuPlatform,
    pub data: QtCsdPlatformEvent,
    pub x: i32,
    pub y: i32,
    pub window_state: QtCsdWindowState,
}

impl QtCsdMenuEvent {
    /// Creates a Win32 CSD menu popup event at screen coordinates `(x, y)`.
    pub const fn for_windows(hwnd: usize, x: i32, y: i32, window_state: QtCsdWindowState) -> Self {
        Self {
            platform: QtCsdMenuPlatform::Windows,
            data: QtCsdPlatformEvent::Win32 { hwnd },
            x,
            y,
            window_state,
        }
    }
}

/// Win32 system menu alignment derived from `isRtl`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Win32MenuAlignment {
    LeftAlign,
    RightAlign,
}

impl Win32MenuAlignment {
    pub const fn from_rtl(is_rtl: bool) -> Self {
        if is_rtl {
            Self::RightAlign
        } else {
            Self::LeftAlign
        }
    }
}

/// Enablement state of standard Win32 system menu commands for a CSD window.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Win32SystemMenuItems {
    pub move_enabled: bool,
    pub size_enabled: bool,
    pub restore_enabled: bool,
    pub minimize_enabled: bool,
    pub maximize_enabled: bool,
    pub close_enabled: bool,
}

impl Win32SystemMenuItems {
    /// Computes which system menu entries are enabled from `window_state`,
    /// mirroring the Win32 CSD menu rules.
    pub const fn from_window_state(state: QtCsdWindowState) -> Self {
        let max_or_full =
            state.intersects(QtCsdWindowState::FULLSCREEN) || state.intersects(QtCsdWindowState::MAXIMIZED);
        let fixed_size = state.intersects(QtCsdWindowState::FIXED_SIZE);

        Self {
            move_enabled: !max_or_full,
            size_enabled: !max_or_full && !fixed_size,
            restore_enabled: max_or_full && !fixed_size,
            minimize_enabled: true,
            maximize_enabled: !max_or_full && !fixed_size,
            close_enabled: true,
        }
    }
}

/// Private Win32 CSD menu state stored in `QtCsdMenu::sys`.
#[derive(Clone, Default)]
pub struct QtCsdWin32MenuState {
    pub is_rtl: bool,
    pub notify_menu_visible: Option<NotifyMenuVisibleCallback>,
    pub user_data_tag: usize,
    pub last_alignment: Option<Win32MenuAlignment>,
    pub last_menu_items: Option<Win32SystemMenuItems>,
    pub last_coords: Option<(i32, i32)>,
    pub last_hwnd: usize,
}

impl fmt::Debug for QtCsdWin32MenuState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QtCsdWin32MenuState")
            .field("is_rtl", &self.is_rtl)
            .field("has_notify_menu_visible", &self.notify_menu_visible.is_some())
            .field("user_data_tag", &self.user_data_tag)
            .field("last_alignment", &self.last_alignment)
            .field("last_menu_items", &self.last_menu_items)
            .field("last_coords", &self.last_coords)
            .field("last_hwnd", &self.last_hwnd)
            .finish()
    }
}

/// Function pointer signature for showing a CSD popup menu (`qt_csd_menu_t::popup`).
pub type QtCsdPopupFn = fn(&mut QtCsdMenu, &QtCsdMenuEvent) -> bool;

/// Function pointer signature for opening a CSD menu backend (`qt_csd_menu_open`).
pub type QtCsdMenuOpenFn = fn(&mut QtCsdMenu, &QtCsdMenuInfo) -> VlcResult<()>;

/// Qt CSD menu object instance (`qt_csd_menu_t`).
#[derive(Default)]
pub struct QtCsdMenu {
    pub object_name: String,
    pub sys: Option<Box<dyn Any + Send + Sync>>,
    pub popup: Option<QtCsdPopupFn>,
}

impl QtCsdMenu {
    /// Creates an uninitialized `QtCsdMenu` object.
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            sys: None,
            popup: None,
        }
    }

    /// Invokes the attached `popup` handler if configured.
    pub fn show_popup(&mut self, event: &QtCsdMenuEvent) -> bool {
        match self.popup {
            Some(handler) => handler(self, event),
            None => false,
        }
    }

    /// Returns a reference to the Win32 private state if attached.
    pub fn win32_state(&self) -> Option<&QtCsdWin32MenuState> {
        self.sys
            .as_deref()
            .and_then(|any| any.downcast_ref::<QtCsdWin32MenuState>())
    }

    /// Returns a mutable reference to the Win32 private state if attached.
    pub fn win32_state_mut(&mut self) -> Option<&mut QtCsdWin32MenuState> {
        self.sys
            .as_deref_mut()
            .and_then(|any| any.downcast_mut::<QtCsdWin32MenuState>())
    }
}

impl fmt::Debug for QtCsdMenu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QtCsdMenu")
            .field("object_name", &self.object_name)
            .field("has_sys", &self.sys.is_some())
            .field("has_popup", &self.popup.is_some())
            .finish()
    }
}

fn win32_csd_popup(menu: &mut QtCsdMenu, event: &QtCsdMenuEvent) -> bool {
    if event.platform != QtCsdMenuPlatform::Windows {
        return false;
    }

    let hwnd = match event.data {
        QtCsdPlatformEvent::Win32 { hwnd } if hwnd != 0 => hwnd,
        _ => return false,
    };

    let Some(state) = menu.win32_state_mut() else {
        return false;
    };

    let alignment = Win32MenuAlignment::from_rtl(state.is_rtl);
    let items = Win32SystemMenuItems::from_window_state(event.window_state);
    let notify = state.notify_menu_visible.clone();

    state.last_alignment = Some(alignment);
    state.last_menu_items = Some(items);
    state.last_coords = Some((event.x, event.y));
    state.last_hwnd = hwnd;

    if let Some(cb) = &notify {
        cb(true);
    }
    if let Some(cb) = &notify {
        cb(false);
    }

    true
}

/// Pure-Rust port of `int QtWin32CSDMenuOpen(qt_csd_menu_t* obj, qt_csd_menu_info* info)`.
///
/// Validates that `info.platform == QtCsdMenuPlatform::Windows`, initializes the
/// Win32 private menu state on `obj`, and registers the popup handler.
#[allow(non_snake_case)]
pub fn QtWin32CSDMenuOpen(obj: &mut QtCsdMenu, info: &QtCsdMenuInfo) -> VlcResult<()> {
    if info.platform != QtCsdMenuPlatform::Windows {
        return Err(VlcError::Generic(format!(
            "QtWin32CSDMenuOpen requires Windows platform, got {:?}",
            info.platform
        )));
    }

    let state = QtCsdWin32MenuState {
        is_rtl: info.is_rtl,
        notify_menu_visible: info.notify_menu_visible.clone(),
        user_data_tag: info.user_data_tag,
        last_alignment: None,
        last_menu_items: None,
        last_coords: None,
        last_hwnd: match info.data {
            QtCsdPlatformInfo::Windows { hwnd } => hwnd,
            _ => 0,
        },
    };

    obj.sys = Some(Box::new(state));
    obj.popup = Some(win32_csd_popup);
    Ok(())
}

/// C-compatible status-code wrapper around [`QtWin32CSDMenuOpen`].
#[allow(non_snake_case)]
pub fn QtWin32CSDMenuOpenCode(obj: &mut QtCsdMenu, info: &QtCsdMenuInfo) -> i32 {
    match QtWin32CSDMenuOpen(obj, info) {
        Ok(()) => VLC_SUCCESS_CODE,
        Err(VlcError::NoMem) => VLC_ENOMEM_CODE,
        Err(_) => VLC_EGENERIC_CODE,
    }
}

/// Upstream C type aliases matching `csdmenu_win32.h` and `csdmenu_module.h`.
pub type qt_csd_menu_platform = QtCsdMenuPlatform;
pub type qt_csd_menu_window_state = QtCsdWindowState;
pub type qt_csd_menu_info = QtCsdMenuInfo;
pub type qt_csd_menu_event = QtCsdMenuEvent;
pub type qt_csd_menu_t = QtCsdMenu;
pub type qt_csd_menu_open = QtCsdMenuOpenFn;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn open_rejects_non_windows_platform() {
        let mut menu = QtCsdMenu::new("csd_test");
        let info = QtCsdMenuInfo {
            platform: QtCsdMenuPlatform::Wayland,
            ..Default::default()
        };

        let res = QtWin32CSDMenuOpen(&mut menu, &info);
        assert!(matches!(res, Err(VlcError::Generic(_))));
        assert!(menu.sys.is_none());
        assert!(menu.popup.is_none());
        assert_eq!(QtWin32CSDMenuOpenCode(&mut menu, &info), VLC_EGENERIC_CODE);
    }

    #[test]
    fn open_initializes_win32_menu_and_notifies_visibility() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let events_clone = Arc::clone(&events);

        let mut menu = QtCsdMenu::new("csd_win32");
        let info = QtCsdMenuInfo::for_windows(0x1234, true).with_visibility_callback(move |vis| {
            events_clone.lock().unwrap().push(vis);
        });

        assert_eq!(QtWin32CSDMenuOpenCode(&mut menu, &info), VLC_SUCCESS_CODE);
        assert!(menu.popup.is_some());

        let ev = QtCsdMenuEvent::for_windows(0x1234, 120, 48, QtCsdWindowState::NONE);
        assert!(menu.show_popup(&ev));

        let recorded = events.lock().unwrap().clone();
        assert_eq!(recorded, vec![true, false]);

        let state = menu.win32_state().expect("win32 state must exist");
        assert_eq!(state.last_alignment, Some(Win32MenuAlignment::RightAlign));
        assert_eq!(state.last_coords, Some((120, 48)));
        assert_eq!(state.last_hwnd, 0x1234);
    }

    #[test]
    fn popup_rejects_null_hwnd_or_wrong_platform() {
        let mut menu = QtCsdMenu::new("csd_win32");
        let info = QtCsdMenuInfo::for_windows(0xABCD, false);
        QtWin32CSDMenuOpen(&mut menu, &info).unwrap();

        let null_hwnd_ev = QtCsdMenuEvent::for_windows(0, 10, 20, QtCsdWindowState::NONE);
        assert!(!menu.show_popup(&null_hwnd_ev));

        let x11_ev = QtCsdMenuEvent {
            platform: QtCsdMenuPlatform::X11,
            data: QtCsdPlatformEvent::X11 { window: 42 },
            x: 10,
            y: 20,
            window_state: QtCsdWindowState::NONE,
        };
        assert!(!menu.show_popup(&x11_ev));
    }

    #[test]
    fn window_state_computes_system_menu_items_correctly() {
        let normal = Win32SystemMenuItems::from_window_state(QtCsdWindowState::NONE);
        assert!(normal.move_enabled);
        assert!(normal.size_enabled);
        assert!(!normal.restore_enabled);
        assert!(normal.minimize_enabled);
        assert!(normal.maximize_enabled);
        assert!(normal.close_enabled);

        let maximized = Win32SystemMenuItems::from_window_state(QtCsdWindowState::MAXIMIZED);
        assert!(!maximized.move_enabled);
        assert!(!maximized.size_enabled);
        assert!(maximized.restore_enabled);
        assert!(maximized.minimize_enabled);
        assert!(!maximized.maximize_enabled);
        assert!(maximized.close_enabled);

        let fixed_full = Win32SystemMenuItems::from_window_state(
            QtCsdWindowState::FULLSCREEN | QtCsdWindowState::FIXED_SIZE,
        );
        assert!(!fixed_full.move_enabled);
        assert!(!fixed_full.size_enabled);
        assert!(!fixed_full.restore_enabled);
        assert!(fixed_full.minimize_enabled);
        assert!(!fixed_full.maximize_enabled);
        assert!(fixed_full.close_enabled);
    }
}
