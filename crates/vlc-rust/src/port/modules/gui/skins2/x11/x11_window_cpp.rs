//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_window.cpp`
//! (with companion interface declarations from `x11_window.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/x11/x11_window.cpp` (~392 LOC)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (upstream skins2 X11 window module)
//!
//! This module provides a self-contained, 100% safe Rust implementation of the
//! X11 skins2 window lifecycle, EWMH/Motif/Xdnd property configuration,
//! reparenting, opacity, fullscreen/always-on-top ClientMessage dispatch,
//! and area invalidation logic.

#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// X11 Window identifier (`Window`).
pub type XWindowId = u64;

/// X11 Atom identifier (`Atom`).
pub type XAtom = u64;

/// X11 Colormap identifier (`Colormap`).
pub type XColormap = u64;

/// Sentinel X11 `None` atom / window ID.
pub const ATOM_NONE: XAtom = 0;

/// Built-in X11 predefined atoms (`<X11/Xatom.h>`).
pub const XA_ATOM: XAtom = 4;
pub const XA_CARDINAL: XAtom = 6;
pub const XA_STRING: XAtom = 31;

/// Motif WM hints atom name and decoration flag.
pub const MOTIF_WM_HINTS_ATOM_NAME: &str = "_MOTIF_WM_HINTS";
pub const MWM_HINTS_DECORATIONS: u64 = 2;

/// Xdnd protocol atom name and supported version.
pub const XDND_AWARE_ATOM_NAME: &str = "XdndAware";
pub const XDND_VERSION: u8 = 5;

/// Default X11 WM class hint values for VLC skins2 windows.
pub const VLC_WM_CLASS_NAME: &str = "vlc";
pub const VLC_WM_CLASS_CLASS: &str = "Vlc";

/// X11 window classes (`InputOutput`, `CopyFromParent`).
pub const INPUT_OUTPUT: u32 = 1;
pub const COPY_FROM_PARENT: u64 = 0;

/// `XSetWindowAttributes` value mask flags.
pub const CW_BACK_PIXEL: u64 = 1 << 1;
pub const CW_BACKING_STORE: u64 = 1 << 6;
pub const CW_OVERRIDE_REDIRECT: u64 = 1 << 9;
pub const CW_EVENT_MASK: u64 = 1 << 11;

/// Backing store mode `Always`.
pub const BACKING_STORE_ALWAYS: i32 = 2;

/// X11 event mask flags (`<X11/X.h>`).
pub const KEY_PRESS_MASK: i64 = 1 << 0;
pub const BUTTON_PRESS_MASK: i64 = 1 << 2;
pub const BUTTON_RELEASE_MASK: i64 = 1 << 3;
pub const LEAVE_WINDOW_MASK: i64 = 1 << 5;
pub const POINTER_MOTION_MASK: i64 = 1 << 6;
pub const EXPOSURE_MASK: i64 = 1 << 15;
pub const STRUCTURE_NOTIFY_MASK: i64 = 1 << 17;
pub const SUBSTRUCTURE_NOTIFY_MASK: i64 = 1 << 19;
pub const SUBSTRUCTURE_REDIRECT_MASK: i64 = 1 << 20;
pub const FOCUS_CHANGE_MASK: i64 = 1 << 21;

/// Standard skins2 event mask selected on created `X11Window` instances.
pub const X11_WINDOW_EVENT_MASK: i64 = EXPOSURE_MASK
    | KEY_PRESS_MASK
    | POINTER_MOTION_MASK
    | BUTTON_PRESS_MASK
    | BUTTON_RELEASE_MASK
    | LEAVE_WINDOW_MASK
    | FOCUS_CHANGE_MASK
    | STRUCTURE_NOTIFY_MASK;

/// `XClientMessageEvent` type constant (`ClientMessage`).
pub const X_CLIENT_MESSAGE: i32 = 33;

/// Property replacement mode (`PropModeReplace`).
pub const PROP_MODE_REPLACE: u8 = 0;

/// VLC window handle type for X11 (`VLC_WINDOW_TYPE_XID`).
pub const VLC_WINDOW_TYPE_XID: u32 = 1;

/// Skins2 window role (`GenericWindow::WindowType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

impl WindowType {
    /// Returns the window title suffix used in `"VLC (<type>)"`.
    pub const fn title_suffix(self) -> &'static str {
        match self {
            Self::TopWindow => "TopWindow",
            Self::VoutWindow => "VoutWindow",
            Self::FullscreenWindow => "Fullscreen",
            Self::FscWindow => "FscWindow",
        }
    }
}

/// Attributes passed to `XCreateWindow` (`XSetWindowAttributes`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct XSetWindowAttributes {
    pub event_mask: i64,
    pub background_pixel: u64,
    pub backing_store: i32,
    pub override_redirect: bool,
}

/// Motif window manager hints payload (`_MOTIF_WM_HINTS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MotifWmHints {
    pub flags: u64,
    pub functions: u64,
    pub decorations: u64,
    pub input_mode: i64,
    pub status: u64,
}

/// X11 class hint (`XClassHint`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XClassHint {
    pub res_name: String,
    pub res_class: String,
}

impl Default for XClassHint {
    fn default() -> Self {
        Self {
            res_name: VLC_WM_CLASS_NAME.to_string(),
            res_class: VLC_WM_CLASS_CLASS.to_string(),
        }
    }
}

/// X11 window manager hints (`XWMHints`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XWmHints {
    pub flags: i64,
    pub input: bool,
    pub initial_state: i32,
    pub window_group: XWindowId,
}

/// EWMH client message payload (`XClientMessageEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct XClientMessageEvent {
    pub event_type: i32,
    pub message_type: XAtom,
    pub window: XWindowId,
    pub format: i32,
    pub data: [i64; 5],
}

/// Stored X11 property value on a window.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum XPropertyValue {
    MotifHints(MotifWmHints),
    Atoms(Vec<XAtom>),
    Cardinals(Vec<u32>),
    Bytes(Vec<u8>),
}

/// Recorded X11 window property entry.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XWindowProperty {
    pub property_type: XAtom,
    pub format: u8,
    pub value: XPropertyValue,
}

/// `vlc_window_t` X11 OS handle representation (`X11Window::setOSHandle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcWindowHandle {
    pub window_type: u32,
    pub has_double_click: bool,
    pub xid: XWindowId,
}

/// Pre-interned EWMH atoms held by `X11Display`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct X11EwmhAtoms {
    pub net_wm_supported: XAtom,
    pub net_wm_window_type: XAtom,
    pub net_wm_window_type_normal: XAtom,
    pub net_wm_state: XAtom,
    pub net_wm_state_fullscreen: XAtom,
    pub net_wm_state_above: XAtom,
    pub net_wm_stays_on_top: XAtom,
    pub net_wm_window_opacity: XAtom,
    pub net_wm_pid: XAtom,
}

impl Default for X11EwmhAtoms {
    fn default() -> Self {
        Self {
            net_wm_supported: 100,
            net_wm_window_type: 101,
            net_wm_window_type_normal: 102,
            net_wm_state: 103,
            net_wm_state_fullscreen: 104,
            net_wm_state_above: 105,
            net_wm_stays_on_top: 106,
            net_wm_window_opacity: 107,
            net_wm_pid: 108,
        }
    }
}

/// Captured geometry and state for a window inside the headless X11 backend.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11WindowRecord {
    pub id: XWindowId,
    pub parent: XWindowId,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub valuemask: u64,
    pub attributes: XSetWindowAttributes,
    pub event_mask: i64,
    pub colormap: Option<XColormap>,
    pub title: String,
    pub transient_for: Option<XWindowId>,
    pub class_hint: Option<XClassHint>,
    pub wm_hints: Option<XWmHints>,
    pub client_machine: Option<String>,
    pub properties: HashMap<XAtom, XWindowProperty>,
    pub mapped: bool,
    pub z_order: i32,
    pub invalidated_rects: Vec<(i32, i32, i32, i32, bool)>,
    pub destroyed: bool,
}

/// Recorded `XSendEvent` invocation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SentXEvent {
    pub target_window: XWindowId,
    pub propagate: bool,
    pub event_mask: i64,
    pub event: XClientMessageEvent,
}

/// Pure-Rust X11 server state backing `X11Display` and `X11Window` operations.
#[derive(Debug)]
pub struct X11ServerState {
    pub root_window: XWindowId,
    pub main_window: XWindowId,
    pub default_screen: i32,
    pub black_pixel: u64,
    pub next_window_id: XWindowId,
    pub next_atom_id: XAtom,
    pub atoms: HashMap<String, XAtom>,
    pub windows: HashMap<XWindowId, X11WindowRecord>,
    pub sent_events: Vec<SentXEvent>,
    pub sync_count: u64,
    pub next_z_order: i32,
}

impl Default for X11ServerState {
    fn default() -> Self {
        Self::new()
    }
}

impl X11ServerState {
    /// Initializes a clean X11 server model with a root window and offscreen main window.
    pub fn new() -> Self {
        let root_window = 1;
        let main_window = 2;
        let mut windows = HashMap::new();
        windows.insert(
            root_window,
            X11WindowRecord {
                id: root_window,
                parent: 0,
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                valuemask: 0,
                attributes: XSetWindowAttributes::default(),
                event_mask: 0,
                colormap: None,
                title: "Root".to_string(),
                transient_for: None,
                class_hint: None,
                wm_hints: None,
                client_machine: None,
                properties: HashMap::new(),
                mapped: true,
                z_order: 0,
                invalidated_rects: Vec::new(),
                destroyed: false,
            },
        );
        windows.insert(
            main_window,
            X11WindowRecord {
                id: main_window,
                parent: root_window,
                x: 0,
                y: 0,
                width: 1,
                height: 1,
                valuemask: 0,
                attributes: XSetWindowAttributes::default(),
                event_mask: 0,
                colormap: None,
                title: "VLC".to_string(),
                transient_for: None,
                class_hint: None,
                wm_hints: Some(XWmHints {
                    flags: 1,
                    input: true,
                    initial_state: 1,
                    window_group: main_window,
                }),
                client_machine: None,
                properties: HashMap::new(),
                mapped: false,
                z_order: 1,
                invalidated_rects: Vec::new(),
                destroyed: false,
            },
        );
        Self {
            root_window,
            main_window,
            default_screen: 0,
            black_pixel: 0,
            next_window_id: 10,
            next_atom_id: 200,
            atoms: HashMap::new(),
            windows,
            sent_events: Vec::new(),
            sync_count: 0,
            next_z_order: 2,
        }
    }

    pub fn intern_atom(&mut self, name: &str) -> XAtom {
        if let Some(&atom) = self.atoms.get(name) {
            return atom;
        }
        let atom = self.next_atom_id;
        self.next_atom_id += 1;
        self.atoms.insert(name.to_string(), atom);
        atom
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_window(
        &mut self,
        parent: XWindowId,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        valuemask: u64,
        attr: XSetWindowAttributes,
    ) -> XWindowId {
        let id = self.next_window_id;
        self.next_window_id += 1;
        let z = self.next_z_order;
        self.next_z_order += 1;
        self.windows.insert(
            id,
            X11WindowRecord {
                id,
                parent,
                x,
                y,
                width,
                height,
                valuemask,
                attributes: attr,
                event_mask: attr.event_mask,
                colormap: None,
                title: String::new(),
                transient_for: None,
                class_hint: None,
                wm_hints: None,
                client_machine: None,
                properties: HashMap::new(),
                mapped: false,
                z_order: z,
                invalidated_rects: Vec::new(),
                destroyed: false,
            },
        );
        id
    }
}

/// Encapsulates X11 display state and EWMH capabilities (`X11Display`).
#[derive(Debug, Clone)]
pub struct X11Display {
    pub pixel_size: i32,
    pub colormap: XColormap,
    pub ewmh: X11EwmhAtoms,
    pub server: Arc<Mutex<X11ServerState>>,
}

impl Default for X11Display {
    fn default() -> Self {
        Self::new(4, 1)
    }
}

impl X11Display {
    pub fn new(pixel_size: i32, colormap: XColormap) -> Self {
        Self {
            pixel_size,
            colormap,
            ewmh: X11EwmhAtoms::default(),
            server: Arc::new(Mutex::new(X11ServerState::new())),
        }
    }

    pub fn default_root_window(&self) -> VlcResult<XWindowId> {
        let guard = self
            .server
            .lock()
            .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;
        Ok(guard.root_window)
    }

    pub fn default_screen(&self) -> VlcResult<i32> {
        let guard = self
            .server
            .lock()
            .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;
        Ok(guard.default_screen)
    }

    pub fn black_pixel(&self, _screen: i32) -> VlcResult<u64> {
        let guard = self
            .server
            .lock()
            .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;
        Ok(guard.black_pixel)
    }

    pub fn main_window(&self) -> VlcResult<XWindowId> {
        let guard = self
            .server
            .lock()
            .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;
        Ok(guard.main_window)
    }
}

/// Drag-and-drop registration descriptor (`X11DragDrop`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11DragDrop {
    pub window: XWindowId,
    pub play_on_drop: bool,
    pub generic_window_id: u64,
}

impl X11DragDrop {
    pub fn new(window: XWindowId, play_on_drop: bool, generic_window_id: u64) -> Self {
        Self {
            window,
            play_on_drop,
            generic_window_id,
        }
    }
}

/// Skins2 X11 factory window/DnD registry (`X11Factory::m_windowMap` / `m_dndMap`).
#[derive(Debug, Default)]
pub struct X11WindowRegistry {
    pub window_map: HashMap<XWindowId, Option<u64>>,
    pub dnd_map: HashMap<XWindowId, Option<X11DragDrop>>,
    pub vout_main_drawable: Option<XWindowId>,
}

/// X11 implementation of `OSWindow` (`X11Window`).
#[derive(Debug)]
pub struct X11Window {
    display: X11Display,
    wnd: XWindowId,
    wnd_parent: XWindowId,
    drag_drop: bool,
    drop_target: Option<X11DragDrop>,
    window_type: WindowType,
    registry: Arc<Mutex<X11WindowRegistry>>,
    destroyed: bool,
}

impl X11Window {
    /// Creates and configures a new X11 skins2 window matching `X11Window::X11Window`.
    pub fn new(
        generic_window_id: u64,
        display: X11Display,
        registry: Arc<Mutex<X11WindowRegistry>>,
        drag_drop: bool,
        play_on_drop: bool,
        parent_window: Option<&X11Window>,
        window_type: WindowType,
    ) -> VlcResult<Self> {
        let mut attr = XSetWindowAttributes::default();
        let mut valuemask: u64;
        let name_type: &str;
        let wnd_parent: XWindowId;

        if window_type == WindowType::FullscreenWindow {
            wnd_parent = display.default_root_window()?;
            let screen = display.default_screen()?;

            attr.event_mask = EXPOSURE_MASK | STRUCTURE_NOTIFY_MASK;
            attr.background_pixel = display.black_pixel(screen)?;
            attr.backing_store = BACKING_STORE_ALWAYS;
            valuemask = CW_BACKING_STORE | CW_BACK_PIXEL | CW_EVENT_MASK;

            if display.ewmh.net_wm_state_fullscreen == ATOM_NONE {
                attr.override_redirect = true;
                valuemask |= CW_OVERRIDE_REDIRECT;
            }

            name_type = WindowType::FullscreenWindow.title_suffix();
        } else if window_type == WindowType::VoutWindow {
            let parent = parent_window.ok_or_else(|| {
                VlcError::InvalidArg("VoutWindow requires a parent X11Window".to_string())
            })?;
            wnd_parent = parent.wnd;
            let screen = display.default_screen()?;

            attr.event_mask = EXPOSURE_MASK | STRUCTURE_NOTIFY_MASK;
            attr.backing_store = BACKING_STORE_ALWAYS;
            attr.background_pixel = display.black_pixel(screen)?;
            valuemask = CW_BACKING_STORE | CW_BACK_PIXEL | CW_EVENT_MASK;

            name_type = WindowType::VoutWindow.title_suffix();
        } else if window_type == WindowType::FscWindow {
            wnd_parent = display.default_root_window()?;
            attr.event_mask = EXPOSURE_MASK | STRUCTURE_NOTIFY_MASK;
            valuemask = CW_EVENT_MASK;

            name_type = WindowType::FscWindow.title_suffix();
        } else {
            wnd_parent = display.default_root_window()?;
            attr.event_mask = EXPOSURE_MASK | STRUCTURE_NOTIFY_MASK;
            valuemask = CW_EVENT_MASK;

            name_type = WindowType::TopWindow.title_suffix();
        }

        let wnd = {
            let mut srv = display
                .server
                .lock()
                .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;

            // Create the window: XCreateWindow(..., -10, 0, 10, 10, 0, 0, InputOutput, CopyFromParent, valuemask, &attr)
            let wnd = srv.create_window(wnd_parent, -10, 0, 10, 10, valuemask, attr);
            srv.sync_count += 1;

            if display.pixel_size == 1 {
                if let Some(rec) = srv.windows.get_mut(&wnd) {
                    rec.colormap = Some(display.colormap);
                }
            }

            if let Some(rec) = srv.windows.get_mut(&wnd) {
                rec.event_mask = X11_WINDOW_EVENT_MASK;
            }

            // Changing decorations via _MOTIF_WM_HINTS
            let hints_atom = srv.intern_atom(MOTIF_WM_HINTS_ATOM_NAME);
            let motif_wm_hints = MotifWmHints {
                flags: MWM_HINTS_DECORATIONS,
                functions: 0,
                decorations: 0,
                input_mode: 0,
                status: 0,
            };
            if let Some(rec) = srv.windows.get_mut(&wnd) {
                rec.properties.insert(
                    hints_atom,
                    XWindowProperty {
                        property_type: hints_atom,
                        format: 32,
                        value: XPropertyValue::MotifHints(motif_wm_hints),
                    },
                );
            }

            wnd
        };

        // Store a pointer on the generic window in the factory map
        {
            let mut reg = registry
                .lock()
                .map_err(|_| VlcError::Generic("X11 registry lock poisoned".to_string()))?;
            reg.window_map.insert(wnd, Some(generic_window_id));
        }

        // Drag & drop
        let mut drop_target = None;
        if drag_drop {
            let target = X11DragDrop::new(wnd, play_on_drop, generic_window_id);
            {
                let mut srv = display
                    .server
                    .lock()
                    .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;
                let xdnd_atom = srv.intern_atom(XDND_AWARE_ATOM_NAME);
                if let Some(rec) = srv.windows.get_mut(&wnd) {
                    rec.properties.insert(
                        xdnd_atom,
                        XWindowProperty {
                            property_type: XA_ATOM,
                            format: 32,
                            value: XPropertyValue::Bytes(vec![XDND_VERSION]),
                        },
                    );
                }
            }
            {
                let mut reg = registry
                    .lock()
                    .map_err(|_| VlcError::Generic("X11 registry lock poisoned".to_string()))?;
                reg.dnd_map.insert(wnd, Some(target.clone()));
            }
            drop_target = Some(target);
        }

        // Determine transient-for target window
        let transient_for_wnd = if window_type == WindowType::FscWindow {
            let vout_main = {
                let reg = registry
                    .lock()
                    .map_err(|_| VlcError::Generic("X11 registry lock poisoned".to_string()))?;
                reg.vout_main_drawable
            };
            match vout_main {
                Some(w) => w,
                None => display.main_window()?,
            }
        } else {
            display.main_window()?
        };

        // EWMH PID check: upstream asserts NET_WM_PID != None
        if display.ewmh.net_wm_pid == ATOM_NONE {
            return Err(VlcError::InvalidArg(
                "NET_WM_PID atom must not be None".to_string(),
            ));
        }

        let name_window = format!("VLC ({name_type})");
        let hostname = detect_client_hostname();
        let pid = std::process::id();

        {
            let mut srv = display
                .server
                .lock()
                .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;

            let main_wnd = srv.main_window;
            let main_wm_hints = srv
                .windows
                .get(&main_wnd)
                .and_then(|w| w.wm_hints.clone());

            if let Some(rec) = srv.windows.get_mut(&wnd) {
                rec.title = name_window;
                rec.transient_for = Some(transient_for_wnd);
                rec.class_hint = Some(XClassHint::default());
                if let Some(wm) = main_wm_hints {
                    rec.wm_hints = Some(wm);
                }
                if let Some(host) = hostname {
                    rec.client_machine = Some(host);
                }
                rec.properties.insert(
                    display.ewmh.net_wm_pid,
                    XWindowProperty {
                        property_type: XA_CARDINAL,
                        format: 32,
                        value: XPropertyValue::Cardinals(vec![pid]),
                    },
                );
                if display.ewmh.net_wm_window_type != ATOM_NONE
                    && window_type == WindowType::FullscreenWindow
                {
                    rec.properties.insert(
                        display.ewmh.net_wm_window_type,
                        XWindowProperty {
                            property_type: XA_ATOM,
                            format: 32,
                            value: XPropertyValue::Atoms(vec![
                                display.ewmh.net_wm_window_type_normal,
                            ]),
                        },
                    );
                }
            }
        }

        Ok(Self {
            display,
            wnd,
            wnd_parent,
            drag_drop,
            drop_target,
            window_type,
            registry,
            destroyed: false,
        })
    }

    /// Returns the underlying X11 window ID (`getDrawable`).
    pub const fn drawable(&self) -> XWindowId {
        self.wnd
    }

    /// Returns the current parent X11 window ID.
    pub const fn parent_drawable(&self) -> XWindowId {
        self.wnd_parent
    }

    /// Returns the skins2 window type.
    pub const fn window_type(&self) -> WindowType {
        self.window_type
    }

    /// Returns whether drag & drop is enabled on this window.
    pub const fn has_drag_drop(&self) -> bool {
        self.drag_drop
    }

    /// Populates the `vlc_window_t` OS handle metadata (`setOSHandle`).
    pub const fn os_handle(&self) -> VlcWindowHandle {
        VlcWindowHandle {
            window_type: VLC_WINDOW_TYPE_XID,
            has_double_click: true,
            xid: self.wnd,
        }
    }

    /// Reparents the window and optionally resizes it (`X11Window::reparent`).
    pub fn reparent(
        &mut self,
        parent: Option<&X11Window>,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> VlcResult<()> {
        let new_parent = match parent {
            Some(p) => p.wnd,
            None => self.display.default_root_window()?,
        };

        let mut srv = self
            .display
            .server
            .lock()
            .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;
        if let Some(rec) = srv.windows.get_mut(&self.wnd) {
            rec.parent = new_parent;
            rec.x = x;
            rec.y = y;
            if w != 0 && h != 0 {
                rec.width = w;
                rec.height = h;
            }
        }
        self.wnd_parent = new_parent;
        Ok(())
    }

    /// Maps and arranges the window according to its `WindowType` (`X11Window::show`).
    pub fn show(&self) -> VlcResult<()> {
        match self.window_type {
            WindowType::VoutWindow => {
                let mut srv = self
                    .display
                    .server
                    .lock()
                    .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;
                if let Some(rec) = srv.windows.get_mut(&self.wnd) {
                    rec.z_order = 0;
                    rec.mapped = true;
                }
                Ok(())
            }
            WindowType::FullscreenWindow => {
                self.map_raised()?;
                self.set_fullscreen()?;
                self.toggle_on_top(true)?;
                Ok(())
            }
            WindowType::FscWindow => {
                self.map_raised()?;
                self.toggle_on_top(true)?;
                Ok(())
            }
            WindowType::TopWindow => self.map_raised(),
        }
    }

    /// Unmaps the window (`X11Window::hide`).
    pub fn hide(&self) -> VlcResult<()> {
        let mut srv = self
            .display
            .server
            .lock()
            .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;
        if let Some(rec) = srv.windows.get_mut(&self.wnd) {
            rec.mapped = false;
        }
        Ok(())
    }

    /// Moves and optionally resizes the window (`X11Window::moveResize`).
    pub fn move_resize(&self, left: i32, top: i32, width: i32, height: i32) -> VlcResult<()> {
        let mut srv = self
            .display
            .server
            .lock()
            .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;
        if let Some(rec) = srv.windows.get_mut(&self.wnd) {
            rec.x = left;
            rec.y = top;
            if width != 0 && height != 0 {
                rec.width = width;
                rec.height = height;
            }
        }
        Ok(())
    }

    /// Raises the window to the top of the stacking order (`X11Window::raise`).
    pub fn raise(&self) -> VlcResult<()> {
        let mut srv = self
            .display
            .server
            .lock()
            .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;
        let z = srv.next_z_order;
        srv.next_z_order += 1;
        if let Some(rec) = srv.windows.get_mut(&self.wnd) {
            rec.z_order = z;
        }
        Ok(())
    }

    /// Sets window opacity (`0` = transparent, `255` = opaque) via `_NET_WM_WINDOW_OPACITY`.
    pub fn set_opacity(&self, value: u8) -> VlcResult<()> {
        let atom = self.display.ewmh.net_wm_window_opacity;
        if atom == ATOM_NONE {
            return Ok(());
        }

        let mut srv = self
            .display
            .server
            .lock()
            .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;
        if let Some(rec) = srv.windows.get_mut(&self.wnd) {
            if value == 255 {
                rec.properties.remove(&atom);
            } else {
                let opacity: u32 = (value as u32) * (u32::MAX / 255);
                rec.properties.insert(
                    atom,
                    XWindowProperty {
                        property_type: XA_CARDINAL,
                        format: 32,
                        value: XPropertyValue::Cardinals(vec![opacity]),
                    },
                );
            }
        }
        srv.sync_count += 1;
        Ok(())
    }

    /// Requests EWMH fullscreen state (`X11Window::setFullscreen`).
    pub fn set_fullscreen(&self) -> VlcResult<()> {
        let fs_atom = self.display.ewmh.net_wm_state_fullscreen;
        if fs_atom == ATOM_NONE {
            return Ok(());
        }
        self.send_net_wm_state_message(1, fs_atom)
    }

    /// Toggles always-on-top / above EWMH state (`X11Window::toggleOnTop`).
    pub fn toggle_on_top(&self, on_top: bool) -> VlcResult<()> {
        if self.display.ewmh.net_wm_stays_on_top != ATOM_NONE {
            self.send_net_wm_state_message(
                i64::from(on_top),
                self.display.ewmh.net_wm_stays_on_top,
            )?;
        } else if self.display.ewmh.net_wm_state_above != ATOM_NONE {
            self.send_net_wm_state_message(
                i64::from(on_top),
                self.display.ewmh.net_wm_state_above,
            )?;
        }
        Ok(())
    }

    /// Invalidates a rectangular region of the window (`X11Window::invalidateRect`).
    pub fn invalidate_rect(&self, x: i32, y: i32, w: i32, h: i32) -> VlcResult<bool> {
        let mut srv = self
            .display
            .server
            .lock()
            .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;
        if let Some(rec) = srv.windows.get_mut(&self.wnd) {
            rec.invalidated_rects.push((x, y, w, h, true));
        }
        Ok(true)
    }

    /// Explicitly destroys the window and clears registry entries (also called on `Drop`).
    pub fn destroy(&mut self) {
        if self.destroyed {
            return;
        }
        self.destroyed = true;

        if let Ok(mut reg) = self.registry.lock() {
            reg.window_map.insert(self.wnd, None);
            reg.dnd_map.insert(self.wnd, None);
        }
        self.drop_target = None;

        if let Ok(mut srv) = self.display.server.lock() {
            if let Some(rec) = srv.windows.get_mut(&self.wnd) {
                rec.destroyed = true;
                rec.mapped = false;
            }
            srv.sync_count += 1;
        }
    }

    fn map_raised(&self) -> VlcResult<()> {
        let mut srv = self
            .display
            .server
            .lock()
            .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;
        let z = srv.next_z_order;
        srv.next_z_order += 1;
        if let Some(rec) = srv.windows.get_mut(&self.wnd) {
            rec.mapped = true;
            rec.z_order = z;
        }
        Ok(())
    }

    fn send_net_wm_state_message(&self, action: i64, state_atom: XAtom) -> VlcResult<()> {
        let mut srv = self
            .display
            .server
            .lock()
            .map_err(|_| VlcError::Generic("X11 server lock poisoned".to_string()))?;
        let root = srv.root_window;
        let event = XClientMessageEvent {
            event_type: X_CLIENT_MESSAGE,
            message_type: self.display.ewmh.net_wm_state,
            window: self.wnd,
            format: 32,
            data: [action, state_atom as i64, 0, 0, 0],
        };
        srv.sent_events.push(SentXEvent {
            target_window: root,
            propagate: false,
            event_mask: SUBSTRUCTURE_NOTIFY_MASK | SUBSTRUCTURE_REDIRECT_MASK,
            event,
        });
        Ok(())
    }
}

impl Drop for X11Window {
    fn drop(&mut self) {
        self.destroy();
    }
}

fn detect_client_hostname() -> Option<String> {
    std::env::var("HOSTNAME")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("COMPUTERNAME").ok().filter(|s| !s.is_empty()))
        .or_else(|| Some("localhost".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_display_and_registry() -> (X11Display, Arc<Mutex<X11WindowRegistry>>) {
        (
            X11Display::new(1, 42),
            Arc::new(Mutex::new(X11WindowRegistry::default())),
        )
    }

    #[test]
    fn creates_top_window_with_motif_xdnd_and_ewmh_properties() {
        let (display, registry) = new_display_and_registry();
        let win = X11Window::new(
            77,
            display.clone(),
            Arc::clone(&registry),
            true,
            true,
            None,
            WindowType::TopWindow,
        )
        .expect("TopWindow creation should succeed");

        let wnd_id = win.drawable();
        assert_eq!(win.os_handle().xid, wnd_id);
        assert!(win.os_handle().has_double_click);

        {
            let reg = registry.lock().unwrap();
            assert_eq!(reg.window_map.get(&wnd_id), Some(&Some(77)));
            assert!(matches!(
                reg.dnd_map.get(&wnd_id),
                Some(Some(dnd)) if dnd.play_on_drop && dnd.generic_window_id == 77
            ));
        }

        {
            let srv = display.server.lock().unwrap();
            let rec = srv.windows.get(&wnd_id).unwrap();
            assert_eq!(rec.title, "VLC (TopWindow)");
            assert_eq!(rec.colormap, Some(42));
            assert_eq!(rec.event_mask, X11_WINDOW_EVENT_MASK);
            assert_eq!(rec.transient_for, Some(srv.main_window));
            assert_eq!(
                rec.class_hint,
                Some(XClassHint {
                    res_name: "vlc".to_string(),
                    res_class: "Vlc".to_string(),
                })
            );
            let motif_atom = srv.atoms[MOTIF_WM_HINTS_ATOM_NAME];
            assert_eq!(
                rec.properties[&motif_atom].value,
                XPropertyValue::MotifHints(MotifWmHints {
                    flags: MWM_HINTS_DECORATIONS,
                    functions: 0,
                    decorations: 0,
                    input_mode: 0,
                    status: 0,
                })
            );
            let xdnd_atom = srv.atoms[XDND_AWARE_ATOM_NAME];
            assert_eq!(
                rec.properties[&xdnd_atom].value,
                XPropertyValue::Bytes(vec![XDND_VERSION])
            );
            assert!(rec.properties.contains_key(&display.ewmh.net_wm_pid));
        }

        drop(win);
        let reg = registry.lock().unwrap();
        assert_eq!(reg.window_map.get(&wnd_id), Some(&None));
        assert_eq!(reg.dnd_map.get(&wnd_id), Some(&None));
    }

    #[test]
    fn fullscreen_show_and_override_redirect_fallback() {
        let (mut display, registry) = new_display_and_registry();
        display.pixel_size = 4;

        let fs_win = X11Window::new(
            1,
            display.clone(),
            Arc::clone(&registry),
            false,
            false,
            None,
            WindowType::FullscreenWindow,
        )
        .unwrap();

        fs_win.show().unwrap();
        {
            let srv = display.server.lock().unwrap();
            let rec = &srv.windows[&fs_win.drawable()];
            assert!(rec.mapped);
            assert!(!rec.attributes.override_redirect);
            assert_eq!(
                rec.properties[&display.ewmh.net_wm_window_type].value,
                XPropertyValue::Atoms(vec![display.ewmh.net_wm_window_type_normal])
            );
            assert_eq!(srv.sent_events.len(), 2);
            assert_eq!(
                srv.sent_events[0].event.data[1],
                display.ewmh.net_wm_state_fullscreen as i64
            );
            assert_eq!(
                srv.sent_events[1].event.data[1],
                display.ewmh.net_wm_stays_on_top as i64
            );
        }

        // When _NET_WM_STATE_FULLSCREEN is None, override_redirect must be enabled
        display.ewmh.net_wm_state_fullscreen = ATOM_NONE;
        let fallback_fs = X11Window::new(
            2,
            display.clone(),
            registry,
            false,
            false,
            None,
            WindowType::FullscreenWindow,
        )
        .unwrap();
        let srv = display.server.lock().unwrap();
        let rec = &srv.windows[&fallback_fs.drawable()];
        assert!(rec.attributes.override_redirect);
        assert_ne!(rec.valuemask & CW_OVERRIDE_REDIRECT, 0);
    }

    #[test]
    fn opacity_reparent_move_resize_and_invalidate_rect() {
        let (display, registry) = new_display_and_registry();
        let parent = X11Window::new(
            10,
            display.clone(),
            Arc::clone(&registry),
            false,
            false,
            None,
            WindowType::TopWindow,
        )
        .unwrap();
        let mut child = X11Window::new(
            11,
            display.clone(),
            Arc::clone(&registry),
            false,
            false,
            Some(&parent),
            WindowType::VoutWindow,
        )
        .unwrap();

        child.set_opacity(128).unwrap();
        {
            let srv = display.server.lock().unwrap();
            let prop = &srv.windows[&child.drawable()].properties[&display.ewmh.net_wm_window_opacity];
            assert_eq!(
                prop.value,
                XPropertyValue::Cardinals(vec![128u32 * (u32::MAX / 255)])
            );
        }

        child.set_opacity(255).unwrap();
        {
            let srv = display.server.lock().unwrap();
            assert!(!srv.windows[&child.drawable()]
                .properties
                .contains_key(&display.ewmh.net_wm_window_opacity));
        }

        child.move_resize(20, 30, 640, 480).unwrap();
        child.move_resize(50, 60, 0, 0).unwrap();
        child.reparent(None, 5, 10, 320, 240).unwrap();
        assert!(child.invalidate_rect(1, 2, 100, 50).unwrap());

        let srv = display.server.lock().unwrap();
        let rec = &srv.windows[&child.drawable()];
        assert_eq!(rec.parent, srv.root_window);
        assert_eq!((rec.x, rec.y, rec.width, rec.height), (5, 10, 320, 240));
        assert_eq!(rec.invalidated_rects, vec![(1, 2, 100, 50, true)]);
    }
}
