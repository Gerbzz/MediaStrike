//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/csdmenu_wayland.c`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/util/csdmenu_wayland.c` (with declarations from
//!   `modules/gui/qt/util/csdmenu_wayland.h` and `modules/gui/qt/util/csdmenu_module.h`)
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (GNU General Public License v2.0 or later)
//!
//! Implements the Wayland client-side decoration (CSD) window system menu
//! backend for Qt, discovering `xdg_wm_base` via a dedicated `wl_event_queue`
//! registry roundtrip and forwarding window menu popup requests to
//! `xdg_toplevel_show_window_menu`.

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Wayland global interface name bound for XDG shell window management.
pub const XDG_WM_BASE_INTERFACE: &str = "xdg_wm_base";

/// Window state bitflags matching `qt_csd_menu_window_state`.
pub const QT_CSD_WINDOW_FULLSCREEN: u32 = 1 << 0;
pub const QT_CSD_WINDOW_MAXIMIZED: u32 = 1 << 1;
pub const QT_CSD_WINDOW_MINIMIZED: u32 = 1 << 2;
pub const QT_CSD_WINDOW_FIXED_SIZE: u32 = 1 << 3;

/// Target windowing platform matching `qt_csd_menu_platform`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtCsdMenuPlatform {
    #[default]
    Unknown,
    Wayland,
    X11,
    Windows,
}

/// Bitmask describing current top-level window state (`qt_csd_menu_window_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtCsdMenuWindowState(pub u32);

impl QtCsdMenuWindowState {
    pub const EMPTY: Self = Self(0);
    pub const FULLSCREEN: Self = Self(QT_CSD_WINDOW_FULLSCREEN);
    pub const MAXIMIZED: Self = Self(QT_CSD_WINDOW_MAXIMIZED);
    pub const MINIMIZED: Self = Self(QT_CSD_WINDOW_MINIMIZED);
    pub const FIXED_SIZE: Self = Self(QT_CSD_WINDOW_FIXED_SIZE);

    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }
}

/// Opaque Wayland seat handle (`struct wl_seat`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct WlSeat {
    pub id: u32,
    pub name: String,
}

impl WlSeat {
    pub fn new(id: u32, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

/// Opaque XDG toplevel handle (`struct xdg_toplevel`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct XdgToplevel {
    pub id: u32,
    pub app_id: Option<String>,
}

impl XdgToplevel {
    pub fn new(id: u32) -> Self {
        Self { id, app_id: None }
    }

    pub fn with_app_id(id: u32, app_id: impl Into<String>) -> Self {
        Self {
            id,
            app_id: Some(app_id.into()),
        }
    }
}

/// Bound `xdg_wm_base` protocol object (`struct xdg_wm_base`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct XdgWmBase {
    pub id: u32,
    pub version: u32,
}

/// Wayland event queue handle (`struct wl_event_queue`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlEventQueue {
    pub id: u64,
}

/// Global entry advertised by `wl_registry` during a roundtrip.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct WlRegistryGlobal {
    pub id: u32,
    pub interface: String,
    pub version: u32,
}

/// Recorded `xdg_toplevel_show_window_menu` invocation for inspection/dispatch.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WlWindowMenuRequest {
    pub toplevel_id: u32,
    pub seat_id: Option<u32>,
    pub serial: u32,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Default)]
struct WlDisplayState {
    next_global_id: u32,
    next_queue_id: u64,
    globals: Vec<WlRegistryGlobal>,
    removed_globals: Vec<u32>,
    active_queues: Vec<u64>,
    destroyed_queues: Vec<u64>,
    bound_wm_bases: Vec<XdgWmBase>,
    destroyed_wm_bases: Vec<u32>,
    menu_requests: Vec<WlWindowMenuRequest>,
}

/// Pure-Rust representation of a Wayland display connection (`struct wl_display`).
#[derive(Debug, Clone, Default)]
pub struct WlDisplay {
    state: Arc<Mutex<WlDisplayState>>,
}

impl WlDisplay {
    /// Creates an empty Wayland display connection with no advertised globals.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a Wayland display connection pre-populated with `xdg_wm_base`.
    pub fn with_xdg_wm_base(version: u32) -> Self {
        let display = Self::new();
        display.add_global(XDG_WM_BASE_INTERFACE, version);
        display
    }

    /// Advertises a global interface on this display's registry and returns its numeric id.
    pub fn add_global(&self, interface: impl Into<String>, version: u32) -> u32 {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.next_global_id = guard.next_global_id.saturating_add(1);
        let id = guard.next_global_id;
        guard.globals.push(WlRegistryGlobal {
            id,
            interface: interface.into(),
            version,
        });
        id
    }

    /// Marks a previously advertised global as removed.
    pub fn remove_global(&self, id: u32) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.globals.retain(|g| g.id != id);
        if !guard.removed_globals.contains(&id) {
            guard.removed_globals.push(id);
        }
    }

    /// Models `wl_display_create_queue`.
    pub fn create_queue(&self) -> WlEventQueue {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.next_queue_id = guard.next_queue_id.saturating_add(1);
        let id = guard.next_queue_id;
        guard.active_queues.push(id);
        WlEventQueue { id }
    }

    /// Models `wl_event_queue_destroy`.
    pub fn destroy_event_queue(&self, queue: WlEventQueue) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.active_queues.retain(|&q| q != queue.id);
        if !guard.destroyed_queues.contains(&queue.id) {
            guard.destroyed_queues.push(queue.id);
        }
    }

    /// Models `wl_proxy_create_wrapper(display)`.
    pub fn create_proxy_wrapper(&self) -> WlProxyWrapper {
        WlProxyWrapper {
            display: self.clone(),
            queue: None,
        }
    }

    /// Models `xdg_wm_base_destroy`.
    pub fn destroy_xdg_wm_base(&self, wm_base: &XdgWmBase) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.destroyed_wm_bases.contains(&wm_base.id) {
            guard.destroyed_wm_bases.push(wm_base.id);
        }
    }

    /// Models `xdg_toplevel_show_window_menu`.
    pub fn show_window_menu(
        &self,
        toplevel: &XdgToplevel,
        seat: Option<&WlSeat>,
        serial: u32,
        x: i32,
        y: i32,
    ) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.menu_requests.push(WlWindowMenuRequest {
            toplevel_id: toplevel.id,
            seat_id: seat.map(|s| s.id),
            serial,
            x,
            y,
        });
    }

    /// Returns all recorded `xdg_toplevel_show_window_menu` requests.
    pub fn window_menu_requests(&self) -> Vec<WlWindowMenuRequest> {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.menu_requests.clone()
    }

    /// Returns whether the given event queue has been destroyed.
    pub fn is_queue_destroyed(&self, queue: WlEventQueue) -> bool {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.destroyed_queues.contains(&queue.id)
    }

    /// Returns whether the given `xdg_wm_base` id has been destroyed.
    pub fn is_wm_base_destroyed(&self, wm_base_id: u32) -> bool {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.destroyed_wm_bases.contains(&wm_base_id)
    }

    fn snapshot_globals(&self) -> Vec<WlRegistryGlobal> {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.globals.clone()
    }

    fn snapshot_removed_globals(&self) -> Vec<u32> {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.removed_globals.clone()
    }

    fn bind_wm_base(&self, id: u32, version: u32) -> Option<XdgWmBase> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let matches = guard
            .globals
            .iter()
            .any(|g| g.id == id && g.interface == XDG_WM_BASE_INTERFACE);
        if !matches {
            return None;
        }
        let wm_base = XdgWmBase { id, version };
        guard.bound_wm_bases.push(wm_base.clone());
        Some(wm_base)
    }
}

/// Models `wl_proxy` wrapper used to bind a registry to a dedicated `wl_event_queue`.
#[derive(Debug, Clone)]
pub struct WlProxyWrapper {
    display: WlDisplay,
    queue: Option<WlEventQueue>,
}

impl WlProxyWrapper {
    /// Models `wl_proxy_set_queue`.
    pub fn set_queue(&mut self, queue: WlEventQueue) {
        self.queue = Some(queue);
    }

    /// Models `wl_display_get_registry`.
    pub fn get_registry(&self) -> WlRegistry {
        WlRegistry {
            display: self.display.clone(),
            queue: self.queue,
        }
    }

    /// Models `wl_proxy_wrapper_destroy`.
    pub fn destroy(self) {}
}

/// Models `struct wl_registry` attached to a display and optional queue.
#[derive(Debug, Clone)]
pub struct WlRegistry {
    display: WlDisplay,
    queue: Option<WlEventQueue>,
}

impl WlRegistry {
    /// Models `wl_registry_bind(..., &xdg_wm_base_interface, version)`.
    pub fn bind_xdg_wm_base(&self, id: u32, version: u32) -> Option<XdgWmBase> {
        self.display.bind_wm_base(id, version)
    }

    /// Returns the queue assigned via proxy wrapper, if any.
    pub fn queue(&self) -> Option<WlEventQueue> {
        self.queue
    }

    /// Models `wl_registry_destroy`.
    pub fn destroy(self) {}
}

/// Dispatches `wl_registry_listener` callbacks (`csd_registry_cbs`) for a roundtrip.
pub fn wl_display_roundtrip_queue(
    display: &WlDisplay,
    queue: WlEventQueue,
    registry: &WlRegistry,
    menu: &mut QtCsdMenu,
) {
    let is_active = {
        let guard = display.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.active_queues.contains(&queue.id)
    };
    if !is_active {
        return;
    }

    let globals = display.snapshot_globals();
    for global in &globals {
        csd_registry_global_cb(menu, registry, global.id, &global.interface, global.version);
    }

    let removed = display.snapshot_removed_globals();
    for id in removed {
        csd_registry_global_remove_cb(menu, registry, id);
    }
}

/// Wayland-specific initialization info (`info->data.wayland`).
#[derive(Debug, Clone, Default)]
pub struct QtCsdMenuWaylandInfo {
    pub display: Option<WlDisplay>,
    pub toplevel: Option<XdgToplevel>,
}

/// X11-specific initialization info (`info->data.x11`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct QtCsdMenuX11Info {
    pub connection_id: usize,
    pub root_window: u32,
}

/// Windows-specific initialization info (`info->data.windows`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct QtCsdMenuWindowsInfo {
    pub hwnd: usize,
}

/// Platform-dependent union payload in `qt_csd_menu_info`.
#[derive(Debug, Clone)]
pub enum QtCsdMenuPlatformData {
    None,
    Wayland(QtCsdMenuWaylandInfo),
    X11(QtCsdMenuX11Info),
    Windows(QtCsdMenuWindowsInfo),
}

impl Default for QtCsdMenuPlatformData {
    fn default() -> Self {
        Self::None
    }
}

/// Window initialization descriptor matching `qt_csd_menu_info`.
#[derive(Debug, Clone, Default)]
pub struct QtCsdMenuInfo {
    pub platform: QtCsdMenuPlatform,
    pub data: QtCsdMenuPlatformData,
    pub is_rtl: bool,
}

impl QtCsdMenuInfo {
    /// Convenience constructor for Wayland initialization info.
    pub fn wayland(display: Option<WlDisplay>, toplevel: Option<XdgToplevel>) -> Self {
        Self {
            platform: QtCsdMenuPlatform::Wayland,
            data: QtCsdMenuPlatformData::Wayland(QtCsdMenuWaylandInfo { display, toplevel }),
            is_rtl: false,
        }
    }
}

/// Wayland-specific popup event payload (`event->data.wayland`).
#[derive(Debug, Clone, Default)]
pub struct QtCsdMenuWaylandEvent {
    pub seat: Option<WlSeat>,
    pub serial: u32,
}

/// X11-specific popup event payload (`event->data.x11`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct QtCsdMenuX11Event {
    pub window: u32,
}

/// Win32-specific popup event payload (`event->data.win32`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct QtCsdMenuWin32Event {
    pub hwnd: usize,
}

/// Platform-dependent union payload in `qt_csd_menu_event`.
#[derive(Debug, Clone)]
pub enum QtCsdMenuEventData {
    None,
    Wayland(QtCsdMenuWaylandEvent),
    X11(QtCsdMenuX11Event),
    Win32(QtCsdMenuWin32Event),
}

impl Default for QtCsdMenuEventData {
    fn default() -> Self {
        Self::None
    }
}

/// Popup trigger event matching `qt_csd_menu_event`.
#[derive(Debug, Clone, Default)]
pub struct QtCsdMenuEvent {
    pub platform: QtCsdMenuPlatform,
    pub data: QtCsdMenuEventData,
    pub x: i32,
    pub y: i32,
    pub window_state: QtCsdMenuWindowState,
}

impl QtCsdMenuEvent {
    /// Convenience constructor for a Wayland popup menu event.
    pub fn wayland(
        seat: Option<WlSeat>,
        serial: u32,
        x: i32,
        y: i32,
        window_state: QtCsdMenuWindowState,
    ) -> Self {
        Self {
            platform: QtCsdMenuPlatform::Wayland,
            data: QtCsdMenuEventData::Wayland(QtCsdMenuWaylandEvent { seat, serial }),
            x,
            y,
            window_state,
        }
    }
}

/// Private state matching `csd_menu_priv_t`.
#[derive(Debug, Clone)]
pub struct CsdMenuPriv {
    pub display: WlDisplay,
    pub queue: Option<WlEventQueue>,
    pub wm_base: Option<XdgWmBase>,
    pub toplevel: Option<XdgToplevel>,
}

/// Module instance matching `qt_csd_menu_t`.
#[derive(Debug, Default)]
pub struct QtCsdMenu {
    pub p_sys: Option<CsdMenuPriv>,
    pub has_popup: bool,
    pub logs: Vec<String>,
}

impl QtCsdMenu {
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens the Wayland CSD menu backend (`WaylandCSDMenuOpen`).
    pub fn open(&mut self, info: &QtCsdMenuInfo) -> VlcResult<()> {
        wayland_csd_menu_open(self, info)
    }

    /// Triggers the window menu popup (`CSDMenuPopup`).
    pub fn popup(&mut self, event: &QtCsdMenuEvent) -> bool {
        csd_menu_popup(self, event)
    }

    /// Closes the Wayland CSD menu backend (`WaylandCSDMenuClose`).
    pub fn close(&mut self) {
        wayland_csd_menu_close(self);
    }

    /// Returns `true` when the module is initialized with a bound popup handler.
    pub fn is_open(&self) -> bool {
        self.has_popup && self.p_sys.is_some()
    }

    /// Returns a reference to the private backend state, if open.
    pub fn priv_state(&self) -> Option<&CsdMenuPriv> {
        self.p_sys.as_ref()
    }

    /// Returns diagnostic log messages recorded by this menu instance.
    pub fn logs(&self) -> &[String] {
        &self.logs
    }
}

impl Drop for QtCsdMenu {
    fn drop(&mut self) {
        if self.p_sys.is_some() {
            wayland_csd_menu_close(self);
        }
    }
}

/// Registry global advertisement callback (`csd_registry_global_cb`).
pub fn csd_registry_global_cb(
    obj: &mut QtCsdMenu,
    registry: &WlRegistry,
    id: u32,
    iface: &str,
    version: u32,
) {
    if iface == XDG_WM_BASE_INTERFACE
        && let Some(sys) = obj.p_sys.as_mut()
    {
        sys.wm_base = registry.bind_xdg_wm_base(id, version);
    }
}

/// Registry global removal callback (`csd_registry_global_remove_cb`).
pub fn csd_registry_global_remove_cb(
    _data: &mut QtCsdMenu,
    _registry: &WlRegistry,
    _id: u32,
) {
}

/// Shows the Wayland window system menu at `(event.x, event.y)` (`CSDMenuPopup`).
pub fn csd_menu_popup(menu: &mut QtCsdMenu, event: &QtCsdMenuEvent) -> bool {
    if !menu.has_popup || event.platform != QtCsdMenuPlatform::Wayland {
        return false;
    }

    let Some(sys) = menu.p_sys.as_ref() else {
        return false;
    };
    let Some(toplevel) = sys.toplevel.as_ref() else {
        return false;
    };
    let QtCsdMenuEventData::Wayland(wl_event) = &event.data else {
        return false;
    };

    sys.display.show_window_menu(
        toplevel,
        wl_event.seat.as_ref(),
        wl_event.serial,
        event.x,
        event.y,
    );
    true
}

/// Destroys bound `xdg_wm_base` and `wl_event_queue` resources (`WaylandCSDMenuClose`).
pub fn wayland_csd_menu_close(menu: &mut QtCsdMenu) {
    if let Some(sys) = menu.p_sys.take() {
        if let Some(wm_base) = sys.wm_base.as_ref() {
            sys.display.destroy_xdg_wm_base(wm_base);
        }
        if let Some(queue) = sys.queue {
            sys.display.destroy_event_queue(queue);
        }
    }
    menu.has_popup = false;
}

/// Opens and initializes the Wayland CSD menu module (`WaylandCSDMenuOpen`).
pub fn wayland_csd_menu_open(menu: &mut QtCsdMenu, info: &QtCsdMenuInfo) -> VlcResult<()> {
    if info.platform != QtCsdMenuPlatform::Wayland {
        return Err(VlcError::Generic(
            "CSD menu platform is not Wayland".to_string(),
        ));
    }

    let QtCsdMenuPlatformData::Wayland(wl_info) = &info.data else {
        menu.logs
            .push("wayland display or surface not provided".to_string());
        return Err(VlcError::Generic(
            "wayland display or surface not provided".to_string(),
        ));
    };

    let (Some(display), Some(toplevel)) = (wl_info.display.clone(), wl_info.toplevel.clone())
    else {
        menu.logs
            .push("wayland display or surface not provided".to_string());
        return Err(VlcError::Generic(
            "wayland display or surface not provided".to_string(),
        ));
    };

    // Replace any previously open backend cleanly.
    if menu.p_sys.is_some() {
        wayland_csd_menu_close(menu);
    }

    let queue = display.create_queue();
    menu.p_sys = Some(CsdMenuPriv {
        display: display.clone(),
        queue: Some(queue),
        wm_base: None,
        toplevel: None,
    });

    let mut wrapper = display.create_proxy_wrapper();
    wrapper.set_queue(queue);
    let registry = wrapper.get_registry();
    wrapper.destroy();

    wl_display_roundtrip_queue(&display, queue, &registry, menu);
    registry.destroy();

    let wm_base_found = menu
        .p_sys
        .as_ref()
        .is_some_and(|sys| sys.wm_base.is_some());
    if !wm_base_found {
        menu.logs.push("wm_base not found".to_string());
        wayland_csd_menu_close(menu);
        return Err(VlcError::Generic("wm_base not found".to_string()));
    }

    if let Some(sys) = menu.p_sys.as_mut() {
        sys.toplevel = Some(toplevel);
    }
    menu.has_popup = true;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_popup_and_close_wayland_menu_succeeds() {
        let display = WlDisplay::with_xdg_wm_base(5);
        let toplevel = XdgToplevel::with_app_id(10, "org.videolan.VLC");
        let seat = WlSeat::new(3, "seat0");
        let info = QtCsdMenuInfo::wayland(Some(display.clone()), Some(toplevel));

        let mut menu = QtCsdMenu::new();
        assert!(wayland_csd_menu_open(&mut menu, &info).is_ok());
        assert!(menu.is_open());

        let (wm_base_id, queue) = {
            let sys = menu.priv_state().expect("private state must be initialized");
            let wm_base = sys.wm_base.as_ref().expect("xdg_wm_base must be bound");
            assert_eq!(wm_base.version, 5);
            (wm_base.id, sys.queue.expect("event queue must exist"))
        };

        let event = QtCsdMenuEvent::wayland(
            Some(seat),
            42,
            120,
            48,
            QtCsdMenuWindowState::MAXIMIZED,
        );
        assert!(csd_menu_popup(&mut menu, &event));

        let requests = display.window_menu_requests();
        assert_eq!(
            requests,
            vec![WlWindowMenuRequest {
                toplevel_id: 10,
                seat_id: Some(3),
                serial: 42,
                x: 120,
                y: 48,
            }]
        );

        wayland_csd_menu_close(&mut menu);
        assert!(!menu.is_open());
        assert!(display.is_wm_base_destroyed(wm_base_id));
        assert!(display.is_queue_destroyed(queue));
    }

    #[test]
    fn open_rejects_non_wayland_platform() {
        let info = QtCsdMenuInfo {
            platform: QtCsdMenuPlatform::X11,
            data: QtCsdMenuPlatformData::X11(QtCsdMenuX11Info {
                connection_id: 1,
                root_window: 99,
            }),
            is_rtl: false,
        };

        let mut menu = QtCsdMenu::new();
        let err = wayland_csd_menu_open(&mut menu, &info).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(!menu.is_open());
        assert!(menu.priv_state().is_none());
    }

    #[test]
    fn open_rejects_missing_display_or_toplevel() {
        let display = WlDisplay::with_xdg_wm_base(3);
        let toplevel = XdgToplevel::new(7);

        let mut menu_missing_display = QtCsdMenu::new();
        let err1 = wayland_csd_menu_open(
            &mut menu_missing_display,
            &QtCsdMenuInfo::wayland(None, Some(toplevel)),
        )
        .unwrap_err();
        assert!(matches!(err1, VlcError::Generic(_)));
        assert!(menu_missing_display
            .logs()
            .iter()
            .any(|l| l == "wayland display or surface not provided"));

        let mut menu_missing_toplevel = QtCsdMenu::new();
        let err2 = wayland_csd_menu_open(
            &mut menu_missing_toplevel,
            &QtCsdMenuInfo::wayland(Some(display), None),
        )
        .unwrap_err();
        assert!(matches!(err2, VlcError::Generic(_)));
        assert!(!menu_missing_toplevel.is_open());
    }

    #[test]
    fn open_cleans_up_queue_when_wm_base_missing() {
        let display = WlDisplay::new();
        display.add_global("wl_compositor", 6);
        let toplevel = XdgToplevel::new(1);
        let info = QtCsdMenuInfo::wayland(Some(display.clone()), Some(toplevel));

        let mut menu = QtCsdMenu::new();
        let err = wayland_csd_menu_open(&mut menu, &info).unwrap_err();
        assert_eq!(err, VlcError::Generic("wm_base not found".to_string()));
        assert!(!menu.is_open());
        assert!(menu.logs().iter().any(|l| l == "wm_base not found"));
        assert!(display.is_queue_destroyed(WlEventQueue { id: 1 }));
    }

    #[test]
    fn popup_returns_false_without_toplevel_or_wayland_event() {
        let display = WlDisplay::with_xdg_wm_base(4);
        let toplevel = XdgToplevel::new(2);
        let mut menu = QtCsdMenu::new();
        wayland_csd_menu_open(
            &mut menu,
            &QtCsdMenuInfo::wayland(Some(display.clone()), Some(toplevel)),
        )
        .unwrap();

        let wrong_platform = QtCsdMenuEvent {
            platform: QtCsdMenuPlatform::Windows,
            data: QtCsdMenuEventData::Win32(QtCsdMenuWin32Event { hwnd: 0x1234 }),
            x: 10,
            y: 20,
            window_state: QtCsdMenuWindowState::EMPTY,
        };
        assert!(!csd_menu_popup(&mut menu, &wrong_platform));

        if let Some(sys) = menu.p_sys.as_mut() {
            sys.toplevel = None;
        }
        let wayland_evt =
            QtCsdMenuEvent::wayland(None, 7, 15, 25, QtCsdMenuWindowState::FIXED_SIZE);
        assert!(!csd_menu_popup(&mut menu, &wayland_evt));
        assert!(display.window_menu_requests().is_empty());
    }
}
