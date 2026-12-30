//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/os2/os2_window.cpp`
//! (and matching declarations from `modules/gui/skins2/os2/os2_window.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2003, 2013 the VideoLAN team
//! Authors: Cyril Deguet, Olivier Teulière, KO Myung-Hun
//! Licensed under GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! LGPL-2.1-or-later as part of VideoLAN VLC.

use std::collections::HashMap;

use crate::prelude::*;

/// Window title passed to `WinCreateStdWindow` in upstream `OS2Window::OS2Window`.
pub const VLC_WINDOW_NAME: &str = "VlC Media Player";
/// Window class name passed to `WinCreateStdWindow` in upstream `OS2Window::OS2Window`.
pub const VLC_WINDOW_CLASS: &str = "SkinWindowClass";

/// OS/2 Presentation Manager handle type (`HWND` / `HMODULE`).
pub type Os2Hwnd = u32;
pub type Os2Hmodule = u32;

/// OS/2 Presentation Manager well-known handle and flag constants.
pub const NULLHANDLE: Os2Hwnd = 0;
pub const HWND_DESKTOP: Os2Hwnd = 1;
pub const HWND_TOP: Os2Hwnd = 3;
pub const HWND_BOTTOM: Os2Hwnd = 4;

pub const QW_PARENT: u32 = 5;

pub const WS_CLIPCHILDREN: u32 = 0x2000_0000;
pub const WS_CLIPSIBLINGS: u32 = 0x1000_0000;

pub const SWP_SIZE: u32 = 0x0001;
pub const SWP_MOVE: u32 = 0x0002;
pub const SWP_ZORDER: u32 = 0x0004;
pub const SWP_SHOW: u32 = 0x0008;
pub const SWP_ACTIVATE: u32 = 0x0080;

/// Window type mirroring `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowType {
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// OS/2 Presentation Manager rectangle (`RECTL`) using bottom-left origin coordinates.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rectl {
    pub x_left: i32,
    pub y_bottom: i32,
    pub x_right: i32,
    pub y_top: i32,
}

impl Rectl {
    pub const fn new(x_left: i32, y_bottom: i32, x_right: i32, y_top: i32) -> Self {
        Self {
            x_left,
            y_bottom,
            x_right,
            y_top,
        }
    }

    /// Converts a top-down `(y, height)` range inside a container whose height is
    /// `container_top` (`rcl.yTop`) into an OS/2 bottom-up `y` coordinate:
    /// `(yTop - 1) - (y + h - 1)`.
    pub const fn invert_top_down_y(container_top: i32, top: i32, height: i32) -> i32 {
        (container_top - 1) - (top + height - 1)
    }
}

/// Mirrors `vlc_window_type` for `OS2Window::setOSHandle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    Invalid,
    Hwnd,
}

/// Minimal pure-Rust representation of `vlc_window_t` populated by `set_os_handle`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcWindowDescriptor {
    pub kind: VlcWindowType,
    pub has_double_click: bool,
    pub handle_hwnd: Os2Hwnd,
}

impl Default for VlcWindowDescriptor {
    fn default() -> Self {
        Self {
            kind: VlcWindowType::Invalid,
            has_double_click: false,
            handle_hwnd: NULLHANDLE,
        }
    }
}

/// Internal record of a Presentation Manager window managed by `InMemoryOs2PmHost`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PmWindowState {
    pub hwnd: Os2Hwnd,
    pub hwnd_client: Os2Hwnd,
    pub parent: Os2Hwnd,
    pub owner: Os2Hwnd,
    pub style: u32,
    pub frame_flags: u32,
    pub class_name: String,
    pub title: String,
    pub h_inst: Os2Hmodule,
    pub rect: Rectl,
    pub visible: bool,
    pub active: bool,
    pub z_order_insert_after: Os2Hwnd,
    pub window_ptr_slot0: usize,
    pub invalidated_rects: Vec<Rectl>,
    pub update_count: u32,
    pub destroyed: bool,
}

/// Abstraction over OS/2 Presentation Manager (`Win*`) and `OS2Factory` window registry calls.
pub trait Os2PmHost {
    fn factory_parent_window(&self) -> Os2Hwnd;
    fn vout_main_os_window_handle(&self) -> Option<Os2Hwnd>;

    #[allow(clippy::too_many_arguments)]
    fn win_create_std_window(
        &mut self,
        parent: Os2Hwnd,
        style: u32,
        frame_flags: &mut u32,
        class_name: &str,
        title: &str,
        client_style: u32,
        h_inst: Os2Hmodule,
        res_id: u32,
    ) -> Option<(Os2Hwnd, Os2Hwnd)>;

    fn win_set_owner(&mut self, hwnd: Os2Hwnd, owner: Os2Hwnd) -> bool;
    fn win_set_window_ptr(&mut self, hwnd: Os2Hwnd, index: i32, ptr_id: usize) -> bool;
    fn register_window(&mut self, hwnd_client: Os2Hwnd, generic_window_id: usize);
    fn unregister_window(&mut self, hwnd_client: Os2Hwnd);

    fn win_destroy_window(&mut self, hwnd: Os2Hwnd) -> bool;
    fn win_set_parent(&mut self, hwnd: Os2Hwnd, new_parent: Os2Hwnd, redraw: bool) -> bool;
    fn win_get_last_error(&self) -> u32;
    fn win_query_window(&self, hwnd: Os2Hwnd, code: u32) -> Os2Hwnd;
    fn win_query_window_rect(&self, hwnd: Os2Hwnd) -> Option<Rectl>;
    fn win_set_window_pos(
        &mut self,
        hwnd: Os2Hwnd,
        insert_behind: Os2Hwnd,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> bool;
    fn win_invalidate_rect(&mut self, hwnd: Os2Hwnd, rect: Rectl, include_children: bool) -> bool;
    fn win_update_window(&mut self, hwnd: Os2Hwnd) -> bool;
    fn win_show_window(&mut self, hwnd: Os2Hwnd, show: bool) -> bool;
    fn log_error(&mut self, message: &str);
}

/// Deterministic in-memory OS/2 Presentation Manager host for pure-Rust execution & verification.
#[derive(Debug, Clone)]
pub struct InMemoryOs2PmHost {
    next_handle: Os2Hwnd,
    pub factory_root_window: Os2Hwnd,
    pub vout_main_window_handle: Option<Os2Hwnd>,
    pub windows: HashMap<Os2Hwnd, PmWindowState>,
    pub client_to_frame: HashMap<Os2Hwnd, Os2Hwnd>,
    pub window_map: HashMap<Os2Hwnd, Option<usize>>,
    pub last_error: u32,
    pub fail_next_create: bool,
    pub fail_next_set_parent: bool,
    pub error_logs: Vec<String>,
}

impl Default for InMemoryOs2PmHost {
    fn default() -> Self {
        let mut windows = HashMap::new();
        windows.insert(
            HWND_DESKTOP,
            PmWindowState {
                hwnd: HWND_DESKTOP,
                hwnd_client: HWND_DESKTOP,
                parent: NULLHANDLE,
                owner: NULLHANDLE,
                style: 0,
                frame_flags: 0,
                class_name: String::from("#Desktop"),
                title: String::new(),
                h_inst: 0,
                rect: Rectl::new(0, 0, 1920, 1080),
                visible: true,
                active: false,
                z_order_insert_after: NULLHANDLE,
                window_ptr_slot0: 0,
                invalidated_rects: Vec::new(),
                update_count: 0,
                destroyed: false,
            },
        );
        Self {
            next_handle: 100,
            factory_root_window: 10,
            vout_main_window_handle: None,
            windows,
            client_to_frame: HashMap::new(),
            window_map: HashMap::new(),
            last_error: 0,
            fail_next_create: false,
            fail_next_set_parent: false,
            error_logs: Vec::new(),
        }
    }
}

impl InMemoryOs2PmHost {
    pub fn new(factory_root_window: Os2Hwnd) -> Self {
        let mut host = Self::default();
        host.factory_root_window = factory_root_window;
        host.windows.insert(
            factory_root_window,
            PmWindowState {
                hwnd: factory_root_window,
                hwnd_client: factory_root_window,
                parent: HWND_DESKTOP,
                owner: NULLHANDLE,
                style: 0,
                frame_flags: 0,
                class_name: String::from("FactoryRoot"),
                title: String::new(),
                h_inst: 0,
                rect: Rectl::new(0, 0, 1280, 720),
                visible: false,
                active: false,
                z_order_insert_after: NULLHANDLE,
                window_ptr_slot0: 0,
                invalidated_rects: Vec::new(),
                update_count: 0,
                destroyed: false,
            },
        );
        host
    }

    fn resolve_frame_handle(&self, hwnd: Os2Hwnd) -> Os2Hwnd {
        if self.windows.contains_key(&hwnd) {
            hwnd
        } else {
            self.client_to_frame.get(&hwnd).copied().unwrap_or(hwnd)
        }
    }
}

impl Os2PmHost for InMemoryOs2PmHost {
    fn factory_parent_window(&self) -> Os2Hwnd {
        self.factory_root_window
    }

    fn vout_main_os_window_handle(&self) -> Option<Os2Hwnd> {
        self.vout_main_window_handle
    }

    fn win_create_std_window(
        &mut self,
        parent: Os2Hwnd,
        style: u32,
        frame_flags: &mut u32,
        class_name: &str,
        title: &str,
        _client_style: u32,
        h_inst: Os2Hmodule,
        _res_id: u32,
    ) -> Option<(Os2Hwnd, Os2Hwnd)> {
        if self.fail_next_create {
            self.fail_next_create = false;
            self.last_error = 0x1001;
            return None;
        }
        let hwnd = self.next_handle;
        let hwnd_client = self.next_handle + 1;
        self.next_handle = self.next_handle.saturating_add(2);

        let state = PmWindowState {
            hwnd,
            hwnd_client,
            parent,
            owner: NULLHANDLE,
            style,
            frame_flags: *frame_flags,
            class_name: class_name.to_owned(),
            title: title.to_owned(),
            h_inst,
            rect: Rectl::default(),
            visible: false,
            active: false,
            z_order_insert_after: NULLHANDLE,
            window_ptr_slot0: 0,
            invalidated_rects: Vec::new(),
            update_count: 0,
            destroyed: false,
        };
        self.windows.insert(hwnd, state);
        self.client_to_frame.insert(hwnd_client, hwnd);
        Some((hwnd, hwnd_client))
    }

    fn win_set_owner(&mut self, hwnd: Os2Hwnd, owner: Os2Hwnd) -> bool {
        if let Some(w) = self.windows.get_mut(&hwnd) {
            w.owner = owner;
            true
        } else {
            false
        }
    }

    fn win_set_window_ptr(&mut self, hwnd: Os2Hwnd, index: i32, ptr_id: usize) -> bool {
        let frame = self.resolve_frame_handle(hwnd);
        if index == 0 {
            if let Some(w) = self.windows.get_mut(&frame) {
                w.window_ptr_slot0 = ptr_id;
                return true;
            }
        }
        false
    }

    fn register_window(&mut self, hwnd_client: Os2Hwnd, generic_window_id: usize) {
        self.window_map.insert(hwnd_client, Some(generic_window_id));
    }

    fn unregister_window(&mut self, hwnd_client: Os2Hwnd) {
        self.window_map.insert(hwnd_client, None);
    }

    fn win_destroy_window(&mut self, hwnd: Os2Hwnd) -> bool {
        if let Some(w) = self.windows.get_mut(&hwnd) {
            w.destroyed = true;
            w.visible = false;
            true
        } else {
            false
        }
    }

    fn win_set_parent(&mut self, hwnd: Os2Hwnd, new_parent: Os2Hwnd, _redraw: bool) -> bool {
        if self.fail_next_set_parent {
            self.fail_next_set_parent = false;
            self.last_error = 0x1002;
            return false;
        }
        if let Some(w) = self.windows.get_mut(&hwnd) {
            w.parent = new_parent;
            true
        } else {
            self.last_error = 0x1003;
            false
        }
    }

    fn win_get_last_error(&self) -> u32 {
        self.last_error
    }

    fn win_query_window(&self, hwnd: Os2Hwnd, code: u32) -> Os2Hwnd {
        if code == QW_PARENT {
            self.windows
                .get(&hwnd)
                .map(|w| w.parent)
                .unwrap_or(NULLHANDLE)
        } else {
            NULLHANDLE
        }
    }

    fn win_query_window_rect(&self, hwnd: Os2Hwnd) -> Option<Rectl> {
        let frame = self.resolve_frame_handle(hwnd);
        self.windows.get(&frame).map(|w| w.rect)
    }

    fn win_set_window_pos(
        &mut self,
        hwnd: Os2Hwnd,
        insert_behind: Os2Hwnd,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> bool {
        let Some(w) = self.windows.get_mut(&hwnd) else {
            return false;
        };
        if flags & SWP_ZORDER != 0 {
            w.z_order_insert_after = insert_behind;
        }
        if flags & SWP_SHOW != 0 {
            w.visible = true;
        }
        if flags & SWP_ACTIVATE != 0 {
            w.active = true;
        }
        let cur_w = w.rect.x_right - w.rect.x_left;
        let cur_h = w.rect.y_top - w.rect.y_bottom;
        let new_x = if flags & SWP_MOVE != 0 { x } else { w.rect.x_left };
        let new_y = if flags & SWP_MOVE != 0 { y } else { w.rect.y_bottom };
        let new_w = if flags & SWP_SIZE != 0 { cx } else { cur_w };
        let new_h = if flags & SWP_SIZE != 0 { cy } else { cur_h };
        w.rect = Rectl::new(new_x, new_y, new_x + new_w, new_y + new_h);
        true
    }

    fn win_invalidate_rect(&mut self, hwnd: Os2Hwnd, rect: Rectl, _include_children: bool) -> bool {
        let frame = self.resolve_frame_handle(hwnd);
        if let Some(w) = self.windows.get_mut(&frame) {
            w.invalidated_rects.push(rect);
            true
        } else {
            false
        }
    }

    fn win_update_window(&mut self, hwnd: Os2Hwnd) -> bool {
        let frame = self.resolve_frame_handle(hwnd);
        if let Some(w) = self.windows.get_mut(&frame) {
            w.update_count = w.update_count.saturating_add(1);
            true
        } else {
            false
        }
    }

    fn win_show_window(&mut self, hwnd: Os2Hwnd, show: bool) -> bool {
        if let Some(w) = self.windows.get_mut(&hwnd) {
            w.visible = show;
            true
        } else {
            false
        }
    }

    fn log_error(&mut self, message: &str) {
        self.error_logs.push(message.to_owned());
    }
}

/// Parameters passed to construct an [`Os2Window`], matching `OS2Window::OS2Window`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Os2WindowConfig {
    pub intf_id: usize,
    pub generic_window_id: usize,
    pub h_inst: Os2Hmodule,
    pub parent_window_handle: Os2Hwnd,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub parent_os2_handle: Option<Os2Hwnd>,
    pub window_type: WindowType,
}

/// OS/2 Presentation Manager implementation of VLC skins2 `OSWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Os2Window {
    hwnd: Os2Hwnd,
    hwnd_client: Os2Hwnd,
    hwnd_parent: Os2Hwnd,
    drag_drop: bool,
    play_on_drop: bool,
    is_layered: bool,
    parent_os2_handle: Option<Os2Hwnd>,
    window_type: WindowType,
}

impl Os2Window {
    /// Constructs and registers an OS/2 skin window via `host`, faithfully porting
    /// `OS2Window::OS2Window`.
    pub fn create(host: &mut dyn Os2PmHost, cfg: Os2WindowConfig) -> VlcResult<Self> {
        let _unused_parent = cfg.parent_window_handle;
        let mut frame_flags: u32 = 0;

        let (hwnd, hwnd_client, hwnd_parent) = match cfg.window_type {
            WindowType::VoutWindow => {
                let parent_handle = cfg.parent_os2_handle.ok_or_else(|| {
                    VlcError::InvalidArg(
                        "VoutWindow requires a parent OS2Window handle".to_owned(),
                    )
                })?;
                let created = host.win_create_std_window(
                    parent_handle,
                    WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                    &mut frame_flags,
                    VLC_WINDOW_CLASS,
                    VLC_WINDOW_NAME,
                    0,
                    cfg.h_inst,
                    0,
                );
                let (h, hc) = match created {
                    Some(pair) => pair,
                    None => {
                        host.log_error("CreateWindow failed");
                        return Err(VlcError::Generic("CreateWindow failed".to_owned()));
                    }
                };
                (h, hc, parent_handle)
            }
            WindowType::FullscreenWindow => {
                let created = host.win_create_std_window(
                    HWND_DESKTOP,
                    WS_CLIPCHILDREN,
                    &mut frame_flags,
                    VLC_WINDOW_CLASS,
                    VLC_WINDOW_NAME,
                    0,
                    cfg.h_inst,
                    0,
                );
                let (h, hc) = match created {
                    Some(pair) => pair,
                    None => {
                        host.log_error("CreateWindow failed");
                        return Err(VlcError::Generic("CreateWindow failed".to_owned()));
                    }
                };
                let owner = host.factory_parent_window();
                host.win_set_owner(h, owner);
                (h, hc, NULLHANDLE)
            }
            WindowType::FscWindow => {
                let parent_handle = host.vout_main_os_window_handle().ok_or_else(|| {
                    VlcError::NoObj
                })?;
                let created = host.win_create_std_window(
                    HWND_DESKTOP,
                    WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                    &mut frame_flags,
                    VLC_WINDOW_CLASS,
                    VLC_WINDOW_NAME,
                    0,
                    cfg.h_inst,
                    0,
                );
                let (h, hc) = match created {
                    Some(pair) => pair,
                    None => {
                        host.log_error("CreateWindow failed");
                        return Err(VlcError::Generic("CreateWindow failed".to_owned()));
                    }
                };
                host.win_set_owner(h, parent_handle);
                (h, hc, parent_handle)
            }
            WindowType::TopWindow => {
                let owner = host.factory_parent_window();
                let created = host.win_create_std_window(
                    HWND_DESKTOP,
                    WS_CLIPCHILDREN,
                    &mut frame_flags,
                    VLC_WINDOW_CLASS,
                    VLC_WINDOW_NAME,
                    0,
                    cfg.h_inst,
                    0,
                );
                let (h, hc) = match created {
                    Some(pair) => pair,
                    None => {
                        host.log_error("CreateWindow failed");
                        return Err(VlcError::Generic("CreateWindow failed".to_owned()));
                    }
                };
                host.win_set_owner(h, owner);
                (h, hc, NULLHANDLE)
            }
        };

        // Store the interface thread identifier and register the GenericWindow mapping.
        host.win_set_window_ptr(hwnd_client, 0, cfg.intf_id);
        host.register_window(hwnd_client, cfg.generic_window_id);

        Ok(Self {
            hwnd,
            hwnd_client,
            hwnd_parent,
            drag_drop: cfg.drag_drop,
            play_on_drop: cfg.play_on_drop,
            is_layered: false,
            parent_os2_handle: cfg.parent_os2_handle,
            window_type: cfg.window_type,
        })
    }

    /// Destroys the underlying Presentation Manager window and clears the factory map,
    /// mirroring `OS2Window::~OS2Window`.
    pub fn destroy(&mut self, host: &mut dyn Os2PmHost) {
        host.unregister_window(self.hwnd_client);
        if self.hwnd != NULLHANDLE {
            host.win_destroy_window(self.hwnd);
            self.hwnd = NULLHANDLE;
        }
    }

    /// Reparents the window and translates top-down `(x, y, w, h)` to OS/2 PM coordinates,
    /// mirroring `OS2Window::reparent`.
    pub fn reparent(
        &mut self,
        host: &mut dyn Os2PmHost,
        parent_client_hwnd: Os2Hwnd,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> VlcResult<()> {
        if !host.win_set_parent(self.hwnd, parent_client_hwnd, true) {
            let err = host.win_get_last_error();
            host.log_error(&format!("SetParent failed ({err:x})"));
        }

        let rcl_parent = host
            .win_query_window_rect(parent_client_hwnd)
            .ok_or(VlcError::NoObj)?;
        self.hwnd_parent = parent_client_hwnd;

        let inverted_y = Rectl::invert_top_down_y(rcl_parent.y_top, y, h);
        host.win_set_window_pos(
            self.hwnd,
            NULLHANDLE,
            x,
            inverted_y,
            w,
            h,
            SWP_MOVE | SWP_SIZE,
        );
        Ok(())
    }

    /// Invalidates a top-down `(x, y, w, h)` rectangle on the client window and triggers
    /// an update, mirroring `OS2Window::invalidateRect`.
    pub fn invalidate_rect(
        &self,
        host: &mut dyn Os2PmHost,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> bool {
        let Some(rcl) = host.win_query_window_rect(self.hwnd) else {
            return false;
        };
        let inverted_y = Rectl::invert_top_down_y(rcl.y_top, y, h);
        let target = Rectl::new(x, inverted_y, x + w, inverted_y + h);
        host.win_invalidate_rect(self.hwnd_client, target, true);
        host.win_update_window(self.hwnd_client);
        true
    }

    /// Shows and activates the window with type-specific Z-order placement,
    /// mirroring `OS2Window::show`.
    pub fn show(&self, host: &mut dyn Os2PmHost) {
        match self.window_type {
            WindowType::VoutWindow => {
                host.win_set_window_pos(self.hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_ZORDER);
            }
            WindowType::FullscreenWindow => {
                host.win_set_window_pos(self.hwnd, HWND_TOP, 0, 0, 0, 0, SWP_ZORDER);
            }
            WindowType::TopWindow | WindowType::FscWindow => {}
        }
        host.win_set_window_pos(self.hwnd, NULLHANDLE, 0, 0, 0, 0, SWP_SHOW | SWP_ACTIVATE);
    }

    /// Hides the window, mirroring `OS2Window::hide`.
    pub fn hide(&self, host: &mut dyn Os2PmHost) {
        host.win_show_window(self.hwnd, false);
    }

    /// Moves and resizes the window using parent bottom-up coordinate inversion,
    /// mirroring `OS2Window::moveResize`.
    pub fn move_resize(
        &self,
        host: &mut dyn Os2PmHost,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
    ) {
        let parent = host.win_query_window(self.hwnd, QW_PARENT);
        let rcl_parent = host.win_query_window_rect(parent).unwrap_or_default();
        let bottom = Rectl::invert_top_down_y(rcl_parent.y_top, top, height);
        host.win_set_window_pos(
            self.hwnd,
            NULLHANDLE,
            left,
            bottom,
            width,
            height,
            SWP_MOVE | SWP_SIZE,
        );
    }

    /// Raises the window to the top and shows it, mirroring `OS2Window::raise`.
    pub fn raise(&self, host: &mut dyn Os2PmHost) {
        host.win_set_window_pos(self.hwnd, HWND_TOP, 0, 0, 0, 0, SWP_ZORDER | SWP_SHOW);
    }

    /// Sets window opacity (unsupported on OS/2 Presentation Manager; intentional no-op).
    pub fn set_opacity(&self, _value: u8) {}

    /// Toggles always-on-top behavior (upstream brings window to top when `on_top` is true).
    pub fn toggle_on_top(&self, host: &mut dyn Os2PmHost, on_top: bool) {
        host.win_set_window_pos(
            self.hwnd,
            HWND_TOP,
            0,
            0,
            0,
            0,
            if on_top { SWP_ZORDER } else { 0 },
        );
    }

    /// Returns the client window handle (`OS2Window::getHandle`).
    pub const fn get_handle(&self) -> Os2Hwnd {
        self.hwnd_client
    }

    /// Returns the frame window handle.
    pub const fn frame_handle(&self) -> Os2Hwnd {
        self.hwnd
    }

    /// Returns the stored parent window handle.
    pub const fn parent_handle(&self) -> Os2Hwnd {
        self.hwnd_parent
    }

    /// Returns whether drag-and-drop is enabled.
    pub const fn drag_drop_enabled(&self) -> bool {
        self.drag_drop
    }

    /// Returns whether play-on-drop is enabled.
    pub const fn play_on_drop_enabled(&self) -> bool {
        self.play_on_drop
    }

    /// Returns whether the window is marked layered.
    pub const fn is_layered(&self) -> bool {
        self.is_layered
    }

    /// Returns the configured parent `Os2Window` handle, if any.
    pub const fn parent_os2_handle(&self) -> Option<Os2Hwnd> {
        self.parent_os2_handle
    }

    /// Returns the window type.
    pub const fn window_type(&self) -> WindowType {
        self.window_type
    }

    /// Populates a `vlc_window_t` descriptor, mirroring `OS2Window::setOSHandle`.
    pub fn set_os_handle(&self, wnd: &mut VlcWindowDescriptor) {
        wnd.kind = VlcWindowType::Hwnd;
        wnd.has_double_click = true;
        wnd.handle_hwnd = self.get_handle();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_cfg(window_type: WindowType, parent_os2_handle: Option<Os2Hwnd>) -> Os2WindowConfig {
        Os2WindowConfig {
            intf_id: 42,
            generic_window_id: 77,
            h_inst: 0x0040_0000,
            parent_window_handle: 0,
            drag_drop: true,
            play_on_drop: false,
            parent_os2_handle,
            window_type,
        }
    }

    #[test]
    fn create_all_window_types_and_destroy_clears_map() {
        let mut host = InMemoryOs2PmHost::new(10);

        let mut top = Os2Window::create(&mut host, make_cfg(WindowType::TopWindow, None))
            .expect("TopWindow should succeed");
        let top_state = &host.windows[&top.frame_handle()];
        assert_eq!(top_state.parent, HWND_DESKTOP);
        assert_eq!(top_state.owner, 10);
        assert_eq!(top_state.style, WS_CLIPCHILDREN);
        assert_eq!(top_state.class_name, VLC_WINDOW_CLASS);
        assert_eq!(top_state.title, VLC_WINDOW_NAME);
        assert_eq!(top_state.window_ptr_slot0, 42);
        assert_eq!(host.window_map.get(&top.get_handle()), Some(&Some(77)));

        let vout = Os2Window::create(
            &mut host,
            make_cfg(WindowType::VoutWindow, Some(top.get_handle())),
        )
        .expect("VoutWindow should succeed");
        let vout_state = &host.windows[&vout.frame_handle()];
        assert_eq!(vout_state.parent, top.get_handle());
        assert_eq!(vout_state.style, WS_CLIPCHILDREN | WS_CLIPSIBLINGS);

        host.vout_main_window_handle = Some(vout.get_handle());
        let fsc = Os2Window::create(&mut host, make_cfg(WindowType::FscWindow, None))
            .expect("FscWindow should succeed");
        let fsc_state = &host.windows[&fsc.frame_handle()];
        assert_eq!(fsc_state.parent, HWND_DESKTOP);
        assert_eq!(fsc_state.owner, vout.get_handle());
        assert_eq!(fsc_state.style, WS_CLIPCHILDREN | WS_CLIPSIBLINGS);

        let fs = Os2Window::create(&mut host, make_cfg(WindowType::FullscreenWindow, None))
            .expect("FullscreenWindow should succeed");
        assert_eq!(host.windows[&fs.frame_handle()].owner, 10);

        let mut desc = VlcWindowDescriptor::default();
        top.set_os_handle(&mut desc);
        assert_eq!(desc.kind, VlcWindowType::Hwnd);
        assert!(desc.has_double_click);
        assert_eq!(desc.handle_hwnd, top.get_handle());

        let top_frame = top.frame_handle();
        top.destroy(&mut host);
        assert_eq!(top.frame_handle(), NULLHANDLE);
        assert_eq!(host.window_map.get(&top.get_handle()), Some(&None));
        assert!(host.windows[&top_frame].destroyed);
    }

    #[test]
    fn coordinate_inversion_reparent_move_resize_and_invalidate() {
        let mut host = InMemoryOs2PmHost::new(10);
        let parent = Os2Window::create(&mut host, make_cfg(WindowType::TopWindow, None)).unwrap();
        parent.move_resize(&mut host, 0, 0, 800, 600);
        // Explicitly set desktop-relative rect height = 600 on parent for clean calculation.
        host.windows.get_mut(&parent.frame_handle()).unwrap().rect = Rectl::new(0, 0, 800, 600);

        let mut child = Os2Window::create(
            &mut host,
            make_cfg(WindowType::VoutWindow, Some(parent.get_handle())),
        )
        .unwrap();

        // Top-down (x=20, y=50, w=200, h=100) inside parent yTop=600 -> bottom = (600-1)-(50+100-1) = 450.
        child
            .reparent(&mut host, parent.get_handle(), 20, 50, 200, 100)
            .unwrap();
        let child_rect = host.windows[&child.frame_handle()].rect;
        assert_eq!(child_rect, Rectl::new(20, 450, 220, 550));

        // Move/resize top-down (left=10, top=10, width=100, height=40) inside parent yTop=600 -> bottom = 550.
        child.move_resize(&mut host, 10, 10, 100, 40);
        let moved_rect = host.windows[&child.frame_handle()].rect;
        assert_eq!(moved_rect, Rectl::new(10, 550, 110, 590));

        // Invalidate top-down subrect (5, 10, 30, 20) inside child yTop=590 -> inv_y = (590-1)-(10+20-1) = 560.
        assert!(child.invalidate_rect(&mut host, 5, 10, 30, 20));
        let state = &host.windows[&child.frame_handle()];
        assert_eq!(state.invalidated_rects, vec![Rectl::new(5, 560, 35, 580)]);
        assert_eq!(state.update_count, 1);
    }

    #[test]
    fn show_hide_raise_toggle_on_top_and_error_handling() {
        let mut host = InMemoryOs2PmHost::new(10);
        let top = Os2Window::create(&mut host, make_cfg(WindowType::TopWindow, None)).unwrap();
        let vout = Os2Window::create(
            &mut host,
            make_cfg(WindowType::VoutWindow, Some(top.get_handle())),
        )
        .unwrap();

        vout.show(&mut host);
        let vstate = &host.windows[&vout.frame_handle()];
        assert!(vstate.visible);
        assert!(vstate.active);
        assert_eq!(vstate.z_order_insert_after, HWND_BOTTOM);

        vout.hide(&mut host);
        assert!(!host.windows[&vout.frame_handle()].visible);

        vout.raise(&mut host);
        assert!(host.windows[&vout.frame_handle()].visible);
        assert_eq!(host.windows[&vout.frame_handle()].z_order_insert_after, HWND_TOP);

        top.toggle_on_top(&mut host, false);
        assert_eq!(host.windows[&top.frame_handle()].z_order_insert_after, NULLHANDLE);
        top.toggle_on_top(&mut host, true);
        assert_eq!(host.windows[&top.frame_handle()].z_order_insert_after, HWND_TOP);
        top.set_opacity(128);

        host.fail_next_create = true;
        let err = Os2Window::create(&mut host, make_cfg(WindowType::TopWindow, None)).unwrap_err();
        assert_eq!(err, VlcError::Generic("CreateWindow failed".to_owned()));
        assert_eq!(host.error_logs, vec!["CreateWindow failed".to_owned()]);
    }
}
