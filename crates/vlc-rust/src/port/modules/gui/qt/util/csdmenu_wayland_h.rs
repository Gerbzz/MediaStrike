//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/csdmenu_wayland.h`.
//!
//! Upstream file: `modules/gui/qt/util/csdmenu_wayland.h`
//! Upstream license: GPL-2.0-or-later (Copyright (C) 2024 VLC authors and VideoLAN).
//! Crate license: LGPL-2.1-or-later.
//!
//! Declares the Wayland Client-Side Decoration (CSD) window menu module
//! entry points (`WaylandCSDMenuOpen` and `WaylandCSDMenuClose`) along with
//! the pure-Rust representations of the shared CSD menu types from
//! `modules/gui/qt/util/csdmenu_module.h`.

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Upstream C guard symbol from `csdmenu_wayland.h`.
pub const CSDMENU_WAYLAND_HPP: bool = true;

/// Return code conventions matching VLC's `VLC_SUCCESS` / `VLC_EGENERIC` / `VLC_ENOMEM`.
pub const VLC_SUCCESS: i32 = 0;
pub const VLC_EGENERIC: i32 = -1;
pub const VLC_ENOMEM: i32 = -2;

/// Opaque native handle identifier (`0` denotes a null/absent handle).
pub type OpaqueHandle = u64;

/// Supported windowing platforms for Qt CSD menu integration (`qt_csd_menu_platform`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum QtCsdMenuPlatform {
    #[default]
    Unknown = 0,
    Wayland = 1,
    X11 = 2,
    Windows = 3,
}

pub type qt_csd_menu_platform = QtCsdMenuPlatform;

pub const QT_CSD_PLATFORM_UNKNOWN: QtCsdMenuPlatform = QtCsdMenuPlatform::Unknown;
pub const QT_CSD_PLATFORM_WAYLAND: QtCsdMenuPlatform = QtCsdMenuPlatform::Wayland;
pub const QT_CSD_PLATFORM_X11: QtCsdMenuPlatform = QtCsdMenuPlatform::X11;
pub const QT_CSD_PLATFORM_WINDOWS: QtCsdMenuPlatform = QtCsdMenuPlatform::Windows;

/// Bitmask flags describing the target window state (`qt_csd_menu_window_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtCsdMenuWindowState(pub u32);

pub type qt_csd_menu_window_state = QtCsdMenuWindowState;

impl QtCsdMenuWindowState {
    pub const FULLSCREEN: u32 = 1 << 0;
    pub const MAXIMIZED: u32 = 1 << 1;
    pub const MINIMIZED: u32 = 1 << 2;
    pub const FIXED_SIZE: u32 = 1 << 3;

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, flag: u32) -> bool {
        (self.0 & flag) == flag
    }

    pub fn insert(&mut self, flag: u32) {
        self.0 |= flag;
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

pub const QT_CSD_WINDOW_FULLSCREEN: u32 = QtCsdMenuWindowState::FULLSCREEN;
pub const QT_CSD_WINDOW_MAXIMIZED: u32 = QtCsdMenuWindowState::MAXIMIZED;
pub const QT_CSD_WINDOW_MINIMIZED: u32 = QtCsdMenuWindowState::MINIMIZED;
pub const QT_CSD_WINDOW_FIXED_SIZE: u32 = QtCsdMenuWindowState::FIXED_SIZE;

/// Callback invoked when the CSD window menu visibility changes (`notifyMenuVisibleCallback`).
pub type NotifyMenuVisibleCallback = Arc<dyn Fn(bool) + Send + Sync>;

/// Wayland window initialization handles (`info->data.wayland`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WaylandWindowInfo {
    pub display: OpaqueHandle,
    pub toplevel: OpaqueHandle,
    /// Indicates whether `xdg_wm_base` is advertised by the Wayland registry.
    /// Defaults to `true` when constructed with valid handles via [`Self::new`].
    pub has_xdg_wm_base: bool,
}

impl WaylandWindowInfo {
    pub const fn new(display: OpaqueHandle, toplevel: OpaqueHandle) -> Self {
        Self {
            display,
            toplevel,
            has_xdg_wm_base: display != 0 && toplevel != 0,
        }
    }
}

/// X11 window initialization handles (`info->data.x11`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct X11WindowInfo {
    pub connection: OpaqueHandle,
    pub rootwindow: u32,
}

/// Windows window initialization handle (`info->data.windows`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WindowsWindowInfo {
    pub hwnd: OpaqueHandle,
}

/// Platform-specific initialization payload in `qt_csd_menu_info`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum QtCsdPlatformInfoData {
    None,
    Wayland(WaylandWindowInfo),
    X11(X11WindowInfo),
    Windows(WindowsWindowInfo),
}

impl Default for QtCsdPlatformInfoData {
    fn default() -> Self {
        Self::None
    }
}

/// Window information passed when opening a CSD menu backend (`qt_csd_menu_info`).
#[derive(Clone, Default)]
pub struct QtCsdMenuInfo {
    pub platform: QtCsdMenuPlatform,
    pub data: QtCsdPlatformInfoData,
    pub is_rtl: bool,
    pub notify_menu_visible: Option<NotifyMenuVisibleCallback>,
}

pub type qt_csd_menu_info = QtCsdMenuInfo;

impl fmt::Debug for QtCsdMenuInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QtCsdMenuInfo")
            .field("platform", &self.platform)
            .field("data", &self.data)
            .field("is_rtl", &self.is_rtl)
            .field("has_notify_callback", &self.notify_menu_visible.is_some())
            .finish()
    }
}

impl QtCsdMenuInfo {
    /// Builds a Wayland `qt_csd_menu_info` descriptor.
    pub fn wayland(display: OpaqueHandle, toplevel: OpaqueHandle, is_rtl: bool) -> Self {
        Self {
            platform: QtCsdMenuPlatform::Wayland,
            data: QtCsdPlatformInfoData::Wayland(WaylandWindowInfo::new(display, toplevel)),
            is_rtl,
            notify_menu_visible: None,
        }
    }
}

/// Wayland event trigger payload (`event->data.wayland`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WaylandEventData {
    pub seat: OpaqueHandle,
    pub serial: u32,
}

/// X11 event trigger payload (`event->data.x11`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct X11EventData {
    pub window: u32,
}

/// Win32 event trigger payload (`event->data.win32`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Win32EventData {
    pub hwnd: OpaqueHandle,
}

/// Platform-specific event payload in `qt_csd_menu_event`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum QtCsdPlatformEventData {
    None,
    Wayland(WaylandEventData),
    X11(X11EventData),
    Win32(Win32EventData),
}

impl Default for QtCsdPlatformEventData {
    fn default() -> Self {
        Self::None
    }
}

/// Popup request event passed to `qt_csd_menu_t::popup` (`qt_csd_menu_event`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct QtCsdMenuEvent {
    pub platform: QtCsdMenuPlatform,
    pub data: QtCsdPlatformEventData,
    pub x: i32,
    pub y: i32,
    pub window_state: QtCsdMenuWindowState,
}

pub type qt_csd_menu_event = QtCsdMenuEvent;

impl QtCsdMenuEvent {
    /// Creates a Wayland window-menu popup event.
    pub const fn wayland(
        seat: OpaqueHandle,
        serial: u32,
        x: i32,
        y: i32,
        window_state: QtCsdMenuWindowState,
    ) -> Self {
        Self {
            platform: QtCsdMenuPlatform::Wayland,
            data: QtCsdPlatformEventData::Wayland(WaylandEventData { seat, serial }),
            x,
            y,
            window_state,
        }
    }
}

/// Minimal pure-Rust representation of `struct vlc_object_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcObject {
    pub object_type: String,
    pub messages: Vec<String>,
}

pub type vlc_object_t = VlcObject;

impl VlcObject {
    pub fn new(object_type: impl Into<String>) -> Self {
        Self {
            object_type: object_type.into(),
            messages: Vec::new(),
        }
    }

    pub fn log_msg(&mut self, msg: impl Into<String>) {
        self.messages.push(msg.into());
    }
}

/// Recorded `xdg_toplevel_show_window_menu` dispatch for inspection/testing.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WaylandShowWindowMenuRequest {
    pub toplevel: OpaqueHandle,
    pub seat: OpaqueHandle,
    pub serial: u32,
    pub x: i32,
    pub y: i32,
}

/// Private Wayland backend state (`csd_menu_priv_t` in `csdmenu_wayland.c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct WaylandCsdMenuSys {
    pub display: OpaqueHandle,
    pub queue_active: bool,
    pub wm_base_bound: bool,
    pub toplevel: OpaqueHandle,
    pub last_popup_request: Option<WaylandShowWindowMenuRequest>,
}

/// Function pointer type matching `bool (*popup)(qt_csd_menu_t*, qt_csd_menu_event*)`.
pub type QtCsdPopupFn = fn(&mut QtCsdMenu, &QtCsdMenuEvent) -> bool;

/// Pure-Rust representation of `struct qt_csd_menu_t`.
#[derive(Clone, Default)]
pub struct QtCsdMenu {
    pub obj: VlcObject,
    pub sys: Option<WaylandCsdMenuSys>,
    pub popup_fn: Option<QtCsdPopupFn>,
    pub notify_menu_visible: Option<NotifyMenuVisibleCallback>,
}

pub type qt_csd_menu_t = QtCsdMenu;

impl fmt::Debug for QtCsdMenu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QtCsdMenu")
            .field("obj", &self.obj)
            .field("sys", &self.sys)
            .field("has_popup_fn", &self.popup_fn.is_some())
            .field("has_notify_callback", &self.notify_menu_visible.is_some())
            .finish()
    }
}

impl QtCsdMenu {
    pub fn new() -> Self {
        Self {
            obj: VlcObject::new("qt_csd_menu"),
            sys: None,
            popup_fn: None,
            notify_menu_visible: None,
        }
    }

    /// Invokes the bound `popup` callback if the module is open.
    pub fn popup(&mut self, event: &QtCsdMenuEvent) -> bool {
        match self.popup_fn {
            Some(f) => f(self, event),
            None => false,
        }
    }
}

/// Signature alias matching `typedef int (*qt_csd_menu_open)(qt_csd_menu_t*, qt_csd_menu_info*)`.
pub type QtCsdMenuOpenFn = fn(&mut QtCsdMenu, &QtCsdMenuInfo) -> i32;

/// Wayland `CSDMenuPopup` implementation bound by [`WaylandCSDMenuOpen`].
fn csd_menu_popup_wayland(menu: &mut QtCsdMenu, event: &QtCsdMenuEvent) -> bool {
    if event.platform != QtCsdMenuPlatform::Wayland {
        return false;
    }

    let wayland_event = match event.data {
        QtCsdPlatformEventData::Wayland(w) => w,
        _ => return false,
    };

    let Some(sys) = menu.sys.as_mut() else {
        return false;
    };

    if sys.toplevel == 0 || !sys.wm_base_bound {
        return false;
    }

    sys.last_popup_request = Some(WaylandShowWindowMenuRequest {
        toplevel: sys.toplevel,
        seat: wayland_event.seat,
        serial: wayland_event.serial,
        x: event.x,
        y: event.y,
    });

    if let Some(cb) = &menu.notify_menu_visible {
        cb(true);
    }

    true
}

/// Opens and binds the Wayland CSD window menu backend (`WaylandCSDMenuOpen`).
///
/// Mirrors `int WaylandCSDMenuOpen(qt_csd_menu_t* obj, qt_csd_menu_info* info)`:
/// - Returns `VLC_SUCCESS` (`0`) on success after binding the Wayland `xdg_wm_base`
///   registry state and installing the `popup` callback.
/// - Returns `VLC_EGENERIC` (`-1`) if `info.platform` is not Wayland, if `display`
///   or `toplevel` is null (`0`), or if `xdg_wm_base` is unavailable.
pub fn WaylandCSDMenuOpen(obj: &mut QtCsdMenu, info: &QtCsdMenuInfo) -> i32 {
    if info.platform != QtCsdMenuPlatform::Wayland {
        return VLC_EGENERIC;
    }

    let wayland_info = match info.data {
        QtCsdPlatformInfoData::Wayland(w) => w,
        _ => {
            obj.obj.log_msg("wayland display or surface not provided");
            return VLC_EGENERIC;
        }
    };

    if wayland_info.display == 0 || wayland_info.toplevel == 0 {
        obj.obj.log_msg("wayland display or surface not provided");
        return VLC_EGENERIC;
    }

    let mut sys = WaylandCsdMenuSys {
        display: wayland_info.display,
        queue_active: true,
        wm_base_bound: wayland_info.has_xdg_wm_base,
        toplevel: 0,
        last_popup_request: None,
    };

    if !sys.wm_base_bound {
        obj.obj.log_msg("wm_base not found");
        obj.sys = Some(sys);
        WaylandCSDMenuClose(obj);
        return VLC_EGENERIC;
    }

    sys.toplevel = wayland_info.toplevel;
    obj.sys = Some(sys);
    obj.popup_fn = Some(csd_menu_popup_wayland);
    obj.notify_menu_visible = info.notify_menu_visible.clone();

    VLC_SUCCESS
}

/// Idiomatic `VlcResult` wrapper around [`WaylandCSDMenuOpen`].
pub fn wayland_csd_menu_open(obj: &mut QtCsdMenu, info: &QtCsdMenuInfo) -> VlcResult<()> {
    match WaylandCSDMenuOpen(obj, info) {
        VLC_SUCCESS => Ok(()),
        VLC_ENOMEM => Err(VlcError::NoMem),
        _ => Err(VlcError::Generic(
            obj.obj
                .messages
                .last()
                .cloned()
                .unwrap_or_else(|| "WaylandCSDMenuOpen failed".to_string()),
        )),
    }
}

/// Closes the Wayland CSD window menu backend and releases its queue/wm_base state
/// (`WaylandCSDMenuClose`).
///
/// Mirrors `void WaylandCSDMenuClose(vlc_object_t* obj)`.
pub fn WaylandCSDMenuClose(obj: &mut QtCsdMenu) {
    if let Some(mut sys) = obj.sys.take() {
        sys.wm_base_bound = false;
        sys.queue_active = false;
        sys.toplevel = 0;
        sys.display = 0;
    }
    obj.popup_fn = None;
    obj.notify_menu_visible = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn rejects_non_wayland_platform() {
        let mut menu = QtCsdMenu::new();
        let info = QtCsdMenuInfo {
            platform: QT_CSD_PLATFORM_X11,
            data: QtCsdPlatformInfoData::X11(X11WindowInfo {
                connection: 1,
                rootwindow: 42,
            }),
            ..QtCsdMenuInfo::default()
        };

        assert_eq!(WaylandCSDMenuOpen(&mut menu, &info), VLC_EGENERIC);
        assert!(menu.sys.is_none());
        assert!(menu.popup_fn.is_none());
    }

    #[test]
    fn rejects_missing_display_or_toplevel_and_missing_wm_base() {
        let mut menu = QtCsdMenu::new();
        let missing_handles = QtCsdMenuInfo::wayland(0, 100, false);
        assert_eq!(WaylandCSDMenuOpen(&mut menu, &missing_handles), VLC_EGENERIC);
        assert!(menu.sys.is_none());

        let mut no_wm_base = QtCsdMenuInfo::wayland(10, 20, false);
        if let QtCsdPlatformInfoData::Wayland(ref mut w) = no_wm_base.data {
            w.has_xdg_wm_base = false;
        }
        assert!(wayland_csd_menu_open(&mut menu, &no_wm_base).is_err());
        assert!(menu.sys.is_none());
        assert!(menu.obj.messages.iter().any(|m| m.contains("wm_base")));
    }

    #[test]
    fn open_popup_and_close_lifecycle() {
        let visible_flag = Arc::new(AtomicBool::new(false));
        let visible_clone = Arc::clone(&visible_flag);

        let mut menu = QtCsdMenu::new();
        let mut info = QtCsdMenuInfo::wayland(0x1001, 0x2002, true);
        info.notify_menu_visible = Some(Arc::new(move |visible| {
            visible_clone.store(visible, Ordering::SeqCst);
        }));

        assert_eq!(WaylandCSDMenuOpen(&mut menu, &info), VLC_SUCCESS);
        assert!(menu.sys.as_ref().is_some_and(|s| s.wm_base_bound && s.queue_active));

        let mut state = QtCsdMenuWindowState::empty();
        state.insert(QT_CSD_WINDOW_MAXIMIZED);
        assert!(state.contains(QT_CSD_WINDOW_MAXIMIZED));
        assert!(!state.contains(QT_CSD_WINDOW_FULLSCREEN));

        let event = QtCsdMenuEvent::wayland(0x3003, 77, 120, 48, state);
        assert!(menu.popup(&event));
        assert!(visible_flag.load(Ordering::SeqCst));
        assert_eq!(
            menu.sys.as_ref().and_then(|s| s.last_popup_request),
            Some(WaylandShowWindowMenuRequest {
                toplevel: 0x2002,
                seat: 0x3003,
                serial: 77,
                x: 120,
                y: 48,
            })
        );

        WaylandCSDMenuClose(&mut menu);
        assert!(menu.sys.is_none());
        assert!(menu.popup_fn.is_none());
        assert!(!menu.popup(&event));
    }
}
