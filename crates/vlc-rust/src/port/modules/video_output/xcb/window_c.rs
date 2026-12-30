//! Pure-Rust port of `videolan/vlc` `modules/video_output/xcb/window.c`.
//!
//! Original upstream file: `modules/video_output/xcb/window.c`
//! Copyright © 2009 Rémi Denis-Courmont (VLC media player)
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`).
//!
//! Provides the X11/XCB video output window provider (`vout window`) and the
//! embedded drawable (`embed-xid`) provider, including ICCCM/EWMH property
//! setup, RandR multi-monitor tracking, ICC profile lookup, XKB keyboard state
//! handling, cursor auto-hide timing, and busy-drawable serialization.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

/// X11 atom identifier (`xcb_atom_t`).
pub type XcbAtom = u32;
/// X11 window / drawable identifier (`xcb_window_t`).
pub type XcbWindow = u32;
/// X11 cursor identifier (`xcb_cursor_t`).
pub type XcbCursor = u32;
/// X11 pixmap identifier (`xcb_pixmap_t`).
pub type XcbPixmap = u32;
/// X RandR CRTC identifier (`xcb_randr_crtc_t`).
pub type XcbRandrCrtc = u32;

/// Null XCB atom (`XCB_ATOM_NONE`).
pub const XCB_ATOM_NONE: XcbAtom = 0;
/// Built-in X11 `CARDINAL` atom (`XCB_ATOM_CARDINAL`).
pub const XCB_ATOM_CARDINAL: XcbAtom = 6;
/// Built-in X11 `XA_STRING` atom.
pub const XA_STRING: XcbAtom = 31;
/// Built-in X11 `XA_WM_HINTS` atom.
pub const XA_WM_HINTS: XcbAtom = 35;
/// Built-in X11 `XA_WM_CLIENT_MACHINE` atom.
pub const XA_WM_CLIENT_MACHINE: XcbAtom = 36;
/// Built-in X11 `XA_WM_ICON_NAME` atom.
pub const XA_WM_ICON_NAME: XcbAtom = 37;
/// Built-in X11 `XA_WM_NAME` atom.
pub const XA_WM_NAME: XcbAtom = 39;
/// Built-in X11 `XA_WM_CLASS` atom.
pub const XA_WM_CLASS: XcbAtom = 67;

/// Empty/default cursor (`XCB_CURSOR_NONE`).
pub const XCB_CURSOR_NONE: XcbCursor = 0;

/// Property replace mode (`XCB_PROP_MODE_REPLACE`).
pub const XCB_PROP_MODE_REPLACE: u8 = 0;
/// InputOutput window class (`XCB_WINDOW_CLASS_INPUT_OUTPUT`).
pub const XCB_WINDOW_CLASS_INPUT_OUTPUT: u16 = 1;

/// XCB event codes.
pub const XCB_KEY_PRESS: u8 = 2;
pub const XCB_KEY_RELEASE: u8 = 3;
pub const XCB_BUTTON_PRESS: u8 = 4;
pub const XCB_BUTTON_RELEASE: u8 = 5;
pub const XCB_MOTION_NOTIFY: u8 = 6;
pub const XCB_DESTROY_NOTIFY: u8 = 17;
pub const XCB_UNMAP_NOTIFY: u8 = 18;
pub const XCB_MAP_NOTIFY: u8 = 19;
pub const XCB_REPARENT_NOTIFY: u8 = 21;
pub const XCB_CONFIGURE_NOTIFY: u8 = 22;
pub const XCB_PROPERTY_NOTIFY: u8 = 28;
pub const XCB_CLIENT_MESSAGE: u8 = 33;
pub const XCB_MAPPING_NOTIFY: u8 = 34;

/// XCB event masks.
pub const XCB_EVENT_MASK_KEY_PRESS: u32 = 1 << 0;
pub const XCB_EVENT_MASK_BUTTON_PRESS: u32 = 1 << 2;
pub const XCB_EVENT_MASK_BUTTON_RELEASE: u32 = 1 << 3;
pub const XCB_EVENT_MASK_POINTER_MOTION: u32 = 1 << 6;
pub const XCB_EVENT_MASK_STRUCTURE_NOTIFY: u32 = 1 << 17;
pub const XCB_EVENT_MASK_SUBSTRUCTURE_NOTIFY: u32 = 1 << 19;
pub const XCB_EVENT_MASK_SUBSTRUCTURE_REDIRECT: u32 = 1 << 20;
pub const XCB_EVENT_MASK_PROPERTY_CHANGE: u32 = 1 << 22;

/// XCB RandR sub-event codes.
pub const XCB_RANDR_NOTIFY: u8 = 1;
pub const XCB_RANDR_NOTIFY_CRTC_CHANGE: u8 = 0;
pub const XCB_RANDR_NOTIFY_RESOURCE_CHANGE: u8 = 5;

/// XCB XKB sub-event codes (`pad0`).
pub const XCB_XKB_NEW_KEYBOARD_NOTIFY: u8 = 0;
pub const XCB_XKB_MAP_NOTIFY: u8 = 1;
pub const XCB_XKB_STATE_NOTIFY: u8 = 2;

/// EWMH `_NET_WM_STATE` actions.
pub const NET_WM_STATE_REMOVE: u32 = 0;
pub const NET_WM_STATE_ADD: u32 = 1;
pub const NET_WM_STATE_TOGGLE: u32 = 2;

/// VLC window type for X11 window handles (`VLC_WINDOW_TYPE_XID`).
pub const VLC_WINDOW_TYPE_XID: u32 = 1;

/// VLC window stacking state bitflags (`VLC_WINDOW_STATE_*`).
pub const VLC_WINDOW_STATE_ABOVE: u32 = 1 << 0;
pub const VLC_WINDOW_STATE_BELOW: u32 = 1 << 1;

/// Sentinel for an unmapped key (`KEY_UNSET`).
pub const KEY_UNSET: u32 = 0;

/// Maximum `_ICC_PROFILE` property length in 32-bit units (128 MiB).
pub const ICC_MAX_PROPERTY_LENGTH_WORDS: u32 = 32 * 1024 * 1024;

/// Static ICCCM `WM_HINTS` payload: flags=Input|State, input=True, state=Normal.
pub const ICCCM_WM_HINTS: [u32; 8] = [3, 1, 1, 0, 0, 0, 0, 0];

/// Static `_MOTIF_WM_HINTS` payload disabling window decorations.
pub const MOTIF_WM_HINTS_UNDECORATED: [u32; 5] = [2, 0, 0, 0, 0];

/// ICCCM `WM_CLASS` property payload (`"vlc\0Vlc"`).
pub const ICCCM_WM_CLASS: &[u8] = b"vlc\0Vlc";

/// Module option descriptions matching upstream `vlc_module_begin()`.
pub const DISPLAY_OPTION: &str = "x11-display";
pub const DISPLAY_TEXT: &str = "X11 display";
pub const DISPLAY_LONGTEXT: &str = "Video will be rendered with this X11 display. If empty, the default display will be used.";

pub const XID_OPTION: &str = "drawable-xid";
pub const XID_TEXT: &str = "X11 window ID";
pub const XID_LONGTEXT: &str = "Video will be embedded in this pre-existing window. If zero, a new window will be created.";

pub const MODULE_CAPABILITY: &str = "vout window";
pub const MODULE_SHORTNAME: &str = "X window";
pub const MODULE_DESCRIPTION: &str = "X11 video window (XCB)";
pub const MODULE_PRIORITY: i32 = 10;

pub const EMBED_SHORTNAME: &str = "Drawable";
pub const EMBED_DESCRIPTION: &str = "Embedded window video";
pub const EMBED_PRIORITY: i32 = 70;
pub const EMBED_SHORTCUT: &str = "embed-xid";

/// Configuration passed to `Enable` / `EmEnable` (`vlc_window_cfg_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

impl Default for VlcWindowCfg {
    fn default() -> Self {
        Self {
            is_fullscreen: false,
            is_decorated: true,
            width: 0,
            height: 0,
        }
    }
}

/// RandR CRTC display geometry tracked by `vout_window_sys_t::displays`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayGeometry {
    pub crtc: XcbRandrCrtc,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// ICC color profile payload (`struct vlc_icc_profile_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcIccProfile {
    pub data: Vec<u8>,
}

/// XKB keyboard extension state tracked inside `vout_window_sys_t::xkb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct XkbState {
    pub base_event: u8,
    pub ctx_initialized: bool,
    pub map_loaded: bool,
    pub base_mods: u8,
    pub latched_mods: u8,
    pub locked_mods: u8,
    pub base_group: i16,
    pub latched_group: i16,
    pub locked_group: i16,
}

/// Events reported from the X11 window to VLC (`vlc_window_Report*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowReport {
    Size { width: u32, height: u32 },
    MouseMoved { x: i32, y: i32 },
    MousePressed { button: u32 },
    MouseReleased { button: u32 },
    KeyPress { vlc_key: u32 },
    Close,
    IccProfile(Option<VlcIccProfile>),
}

/// Inbound X11 / XCB events processed by [`XcbWindowProvider::process_event`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XcbEvent {
    KeyPress {
        keycode: u8,
        vlc_key: u32,
    },
    KeyRelease,
    ButtonPress {
        detail: u8,
    },
    ButtonRelease {
        detail: u8,
    },
    MotionNotify {
        event_x: i16,
        event_y: i16,
    },
    ConfigureNotify {
        x: i16,
        y: i16,
        width: u16,
        height: u16,
    },
    DestroyNotify,
    UnmapNotify,
    MapNotify,
    ReparentNotify,
    MappingNotify,
    PropertyNotify {
        atom: XcbAtom,
    },
    XkbEvent {
        response_type: u8,
        pad0: u8,
        base_mods: u8,
        latched_mods: u8,
        locked_mods: u8,
        base_group: i16,
        latched_group: i16,
        locked_group: i16,
    },
    RandrEvent {
        response_type: u8,
        sub_code: u8,
        crtc: XcbRandrCrtc,
        x: i16,
        y: i16,
        width: u16,
        height: u16,
        updated_displays: Vec<DisplayGeometry>,
    },
    Unknown {
        response_type: u8,
    },
}

/// Outbound X11 protocol operations issued by the window module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum X11Request {
    CreateWindow {
        window: XcbWindow,
        parent: XcbWindow,
        event_mask: u32,
    },
    MapWindow(XcbWindow),
    UnmapWindow(XcbWindow),
    ConfigureWindowSize {
        window: XcbWindow,
        width: u32,
        height: u32,
    },
    ChangePropertyBytes {
        window: XcbWindow,
        property: XcbAtom,
        prop_type: XcbAtom,
        format: u8,
        data: Vec<u8>,
    },
    ChangePropertyU32 {
        window: XcbWindow,
        property: XcbAtom,
        prop_type: XcbAtom,
        data: Vec<u32>,
    },
    DeleteProperty {
        window: XcbWindow,
        property: XcbAtom,
    },
    SendClientMessage {
        root: XcbWindow,
        window: XcbWindow,
        msg_type: XcbAtom,
        data32: [u32; 5],
    },
    ChangeWindowCursor {
        window: XcbWindow,
        cursor: XcbCursor,
    },
    ChangeRootEventMask {
        root: XcbWindow,
        mask: u32,
    },
    Flush,
}

/// Configuration options read via `var_Inherit*` during window creation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XcbWindowOptions {
    pub x11_display: Option<String>,
    pub drawable_xid: XcbWindow,
    pub video_title: Option<String>,
    pub keyboard_events: bool,
    pub mouse_events: bool,
    pub mouse_hide_timeout_ms: i64,
    pub hostname: String,
    pub has_randr: bool,
    pub has_xkb: bool,
    pub xkb_base_event: u8,
    pub randr_first_event: u8,
    pub initial_displays: Vec<DisplayGeometry>,
    pub initial_geometry: (i16, i16, u16, u16),
    pub initial_pointer: (i16, i16),
}

impl Default for XcbWindowOptions {
    fn default() -> Self {
        Self {
            x11_display: None,
            drawable_xid: 0,
            video_title: None,
            keyboard_events: true,
            mouse_events: true,
            mouse_hide_timeout_ms: 1000,
            hostname: String::from("localhost"),
            has_randr: true,
            has_xkb: true,
            xkb_base_event: 85,
            randr_first_event: 89,
            initial_displays: Vec::new(),
            initial_geometry: (0, 0, 640, 480),
            initial_pointer: (0, 0),
        }
    }
}

/// In-memory X11 server state mirroring atoms, properties, and emitted requests.
#[derive(Debug, Clone)]
pub struct X11ServerState {
    pub root: XcbWindow,
    pub next_id: u32,
    pub connection_error: bool,
    pub valid_windows: HashMap<XcbWindow, XcbWindow>,
    pub atoms: HashMap<String, XcbAtom>,
    pub next_atom_id: XcbAtom,
    pub icc_properties: HashMap<XcbAtom, Vec<u8>>,
    pub requests: Vec<X11Request>,
}

impl Default for X11ServerState {
    fn default() -> Self {
        let root = 0x0000_0100;
        let mut valid_windows = HashMap::new();
        valid_windows.insert(root, root);
        Self {
            root,
            next_id: 0x0020_0001,
            connection_error: false,
            valid_windows,
            atoms: HashMap::new(),
            next_atom_id: 200,
            icc_properties: HashMap::new(),
            requests: Vec::new(),
        }
    }
}

impl X11ServerState {
    /// Generates a fresh X11 resource ID (`xcb_generate_id`).
    pub fn generate_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        id
    }

    /// Interns an atom name (`intern_string` / `get_atom`).
    pub fn intern_atom(&mut self, name: &str) -> XcbAtom {
        if let Some(&atom) = self.atoms.get(name) {
            return atom;
        }
        let atom = self.next_atom_id;
        self.next_atom_id = self.next_atom_id.saturating_add(1);
        self.atoms.insert(name.to_owned(), atom);
        atom
    }

    /// Registers an existing window ID for embedded (`EmOpen`) testing.
    pub fn register_external_window(&mut self, window: XcbWindow) {
        self.valid_windows.insert(window, self.root);
    }

    /// Creates a 1x1 blank cursor (`CursorCreate`).
    pub fn create_blank_cursor(&mut self) -> XcbCursor {
        let _pixmap: XcbPixmap = self.generate_id();
        self.generate_id()
    }
}

/// Global busy-drawable registry replacing `static vlc_mutex_t serializer` + `"xid-in-use"`.
fn drawable_registry() -> &'static Mutex<Vec<XcbWindow>> {
    static REGISTRY: OnceLock<Mutex<Vec<XcbWindow>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(Vec::new()))
}

/// Acquires an X11 drawable ID so overlapping video tracks do not reuse it (`AcquireDrawable`).
pub fn acquire_drawable(window: XcbWindow) -> VlcResult<()> {
    if window == 0 {
        return Err(VlcError::InvalidArg("drawable window ID cannot be 0".into()));
    }
    let mut guard = drawable_registry()
        .lock()
        .map_err(|_| VlcError::Generic("drawable serializer lock poisoned".into()))?;
    if guard.contains(&window) {
        return Err(VlcError::Generic(format!(
            "X11 drawable 0x{window:08x} is busy"
        )));
    }
    guard.push(window);
    Ok(())
}

/// Releases a previously acquired X11 drawable ID (`ReleaseDrawable`).
pub fn release_drawable(window: XcbWindow) -> VlcResult<()> {
    let mut guard = drawable_registry()
        .lock()
        .map_err(|_| VlcError::Generic("drawable serializer lock poisoned".into()))?;
    if let Some(pos) = guard.iter().position(|&id| id == window) {
        guard.remove(pos);
        Ok(())
    } else {
        Err(VlcError::NotFound(format!(
            "X11 drawable 0x{window:08x} was not acquired"
        )))
    }
}

/// Window internal state matching `vout_window_sys_t`.
#[derive(Debug, Clone)]
pub struct VoutWindowSys {
    pub root: XcbWindow,
    pub wm_state: XcbAtom,
    pub wm_state_above: XcbAtom,
    pub wm_state_below: XcbAtom,
    pub wm_state_fullscreen: XcbAtom,
    pub motif_wm_hints: XcbAtom,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub last_reported_x: i32,
    pub last_reported_y: i32,
    pub last_reported_width: u32,
    pub last_reported_height: u32,
    pub event_randr: u8,
    pub displays: Vec<DisplayGeometry>,
    pub current_display: Option<usize>,
    pub icc_atom: XcbAtom,
    pub xkb: XkbState,
    pub blank_cursor: XcbCursor,
    pub cursor_lifetime: VlcTick,
    pub cursor_deadline: Option<VlcTick>,
    pub cursor_hidden: bool,
    pub embedded: bool,
    pub ready: bool,
}

/// Pure-Rust representation of `vlc_window_t` for the XCB window provider.
#[derive(Debug, Clone)]
pub struct XcbWindowProvider {
    pub window_type: u32,
    pub handle_xid: XcbWindow,
    pub display_name: Option<String>,
    pub sys: VoutWindowSys,
    pub x11: X11ServerState,
    pub reports: Vec<WindowReport>,
}

impl XcbWindowProvider {
    /// Opens a standalone X11 window (`Open` + `OpenCommon`).
    pub fn open(options: XcbWindowOptions, mut server: X11ServerState) -> VlcResult<Self> {
        if server.connection_error {
            return Err(VlcError::Io("X11 connection error".into()));
        }

        let mut event_mask = XCB_EVENT_MASK_POINTER_MOTION | XCB_EVENT_MASK_STRUCTURE_NOTIFY;
        if options.keyboard_events {
            event_mask |= XCB_EVENT_MASK_KEY_PRESS;
        }
        if options.mouse_events {
            event_mask |= XCB_EVENT_MASK_BUTTON_PRESS | XCB_EVENT_MASK_BUTTON_RELEASE;
        }

        let window = server.generate_id();
        let root = server.root;
        server.valid_windows.insert(window, root);
        server.requests.push(X11Request::CreateWindow {
            window,
            parent: root,
            event_mask,
        });

        Self::open_common(
            options.x11_display.clone(),
            server,
            root,
            window,
            event_mask,
            0,
            false,
            &options,
        )
    }

    /// Wraps a pre-existing X11 drawable (`EmOpen` + `OpenCommon`).
    pub fn open_embedded(
        options: XcbWindowOptions,
        mut server: X11ServerState,
    ) -> VlcResult<Self> {
        let window = options.drawable_xid;
        if window == 0 {
            return Err(VlcError::InvalidArg("drawable-xid is zero".into()));
        }
        acquire_drawable(window)?;

        if server.connection_error {
            let _ = release_drawable(window);
            return Err(VlcError::Io("X11 connection error".into()));
        }

        let root = match server.valid_windows.get(&window).copied() {
            Some(r) => r,
            None => {
                let _ = release_drawable(window);
                return Err(VlcError::NotFound(format!(
                    "bad X11 window 0x{window:08x}"
                )));
            }
        };

        let mut value = XCB_EVENT_MASK_POINTER_MOTION | XCB_EVENT_MASK_STRUCTURE_NOTIFY;
        if options.keyboard_events {
            value |= XCB_EVENT_MASK_KEY_PRESS;
        }
        if options.mouse_events {
            value |= XCB_EVENT_MASK_BUTTON_PRESS | XCB_EVENT_MASK_BUTTON_RELEASE;
        }

        let evroot = if root == window { value } else { 0 };
        match Self::open_common(None, server, root, window, value, evroot, true, &options) {
            Ok(provider) => Ok(provider),
            Err(err) => {
                let _ = release_drawable(window);
                Err(err)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn open_common(
        display_name: Option<String>,
        mut server: X11ServerState,
        root: XcbWindow,
        window: XcbWindow,
        events: u32,
        mut evroot: u32,
        embedded: bool,
        options: &XcbWindowOptions,
    ) -> VlcResult<Self> {
        let mut xkb = XkbState::default();
        if (events & XCB_EVENT_MASK_KEY_PRESS) != 0 && options.has_xkb {
            xkb.base_event = options.xkb_base_event;
            xkb.ctx_initialized = true;
            xkb.map_loaded = true;
        }

        let mut event_randr = 0u8;
        if options.has_randr {
            event_randr = options.randr_first_event.saturating_add(XCB_RANDR_NOTIFY);
            evroot |= XCB_EVENT_MASK_PROPERTY_CHANGE;
            server.requests.push(X11Request::ChangeRootEventMask {
                root,
                mask: evroot,
            });
        }

        // ICCCM properties
        Self::set_ascii_prop(&mut server, window, XA_WM_NAME, "VLC media player");
        Self::set_ascii_prop(&mut server, window, XA_WM_ICON_NAME, "VLC");
        Self::set_wm_hints(&mut server, window);
        server.requests.push(X11Request::ChangePropertyBytes {
            window,
            property: XA_WM_CLASS,
            prop_type: XA_STRING,
            format: 8,
            data: ICCCM_WM_CLASS.to_vec(),
        });
        Self::set_hostname_prop(&mut server, window, &options.hostname);

        // EWMH properties
        let utf8 = server.intern_atom("UTF8_STRING");
        let net_wm_name = server.intern_atom("_NET_WM_NAME");
        let net_wm_icon_name = server.intern_atom("_NET_WM_ICON_NAME");
        let wm_window_role = server.intern_atom("WM_WINDOW_ROLE");
        let wm_state = server.intern_atom("_NET_WM_STATE");
        let wm_state_above = server.intern_atom("_NET_WM_STATE_ABOVE");
        let wm_state_below = server.intern_atom("_NET_WM_STATE_BELOW");
        let wm_state_fullscreen = server.intern_atom("_NET_WM_STATE_FULLSCREEN");
        let motif_wm_hints = server.intern_atom("_MOTIF_WM_HINTS");

        let title = options
            .video_title
            .as_deref()
            .unwrap_or("VLC media player");
        Self::set_string(&mut server, window, utf8, net_wm_name, title);
        Self::set_string(&mut server, window, utf8, net_wm_icon_name, "VLC");
        Self::set_ascii_prop(&mut server, window, wm_window_role, "vlc-video");

        let blank_cursor = server.create_blank_cursor();
        let cursor_lifetime = vlc_tick_from_ms(options.mouse_hide_timeout_ms.max(0));

        let sys = VoutWindowSys {
            root,
            wm_state,
            wm_state_above,
            wm_state_below,
            wm_state_fullscreen,
            motif_wm_hints,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            last_reported_x: 0,
            last_reported_y: 0,
            last_reported_width: 0,
            last_reported_height: 0,
            event_randr,
            displays: options.initial_displays.clone(),
            current_display: None,
            icc_atom: XCB_ATOM_NONE,
            xkb,
            blank_cursor,
            cursor_lifetime,
            cursor_deadline: None,
            cursor_hidden: false,
            embedded,
            ready: false,
        };

        let mut provider = Self {
            window_type: VLC_WINDOW_TYPE_XID,
            handle_xid: window,
            display_name,
            sys,
            x11: server,
            reports: Vec::new(),
        };

        // Emulate initial pointer & geometry query at thread startup before signaling ready.
        let (px, py) = options.initial_pointer;
        provider.reports.push(WindowReport::MouseMoved {
            x: px as i32,
            y: py as i32,
        });

        let (gx, gy, gw, gh) = options.initial_geometry;
        provider.sys.x = gx as i32;
        provider.sys.y = gy as i32;
        provider.sys.width = gw as u32;
        provider.sys.height = gh as u32;
        provider.update_geometry();
        provider.sys.ready = true;

        Ok(provider)
    }

    /// Sets an X11 string property (`set_string`).
    fn set_string(
        server: &mut X11ServerState,
        window: XcbWindow,
        prop_type: XcbAtom,
        atom: XcbAtom,
        value: &str,
    ) {
        server.requests.push(X11Request::ChangePropertyBytes {
            window,
            property: atom,
            prop_type,
            format: 8,
            data: value.as_bytes().to_vec(),
        });
    }

    /// Sets an ASCII X11 string property (`set_ascii_prop`).
    fn set_ascii_prop(
        server: &mut X11ServerState,
        window: XcbWindow,
        atom: XcbAtom,
        value: &str,
    ) {
        Self::set_string(server, window, XA_STRING, atom, value);
    }

    /// Sets ICCCM `WM_HINTS` (`set_wm_hints`).
    fn set_wm_hints(server: &mut X11ServerState, window: XcbWindow) {
        server.requests.push(X11Request::ChangePropertyU32 {
            window,
            property: XA_WM_HINTS,
            prop_type: XA_WM_HINTS,
            data: ICCCM_WM_HINTS.to_vec(),
        });
    }

    /// Sets ICCCM `WM_CLIENT_MACHINE` (`set_hostname_prop`).
    fn set_hostname_prop(server: &mut X11ServerState, window: XcbWindow, hostname: &str) {
        if !hostname.is_empty() {
            Self::set_ascii_prop(server, window, XA_WM_CLIENT_MACHINE, hostname);
        }
    }

    /// Enables and maps the window (`Enable` or `EmEnable`).
    pub fn enable(&mut self, cfg: &VlcWindowCfg) -> VlcResult<()> {
        if self.sys.embedded {
            self.change_wm_state(cfg.is_fullscreen, self.sys.wm_state_fullscreen);
            return Ok(());
        }

        if cfg.is_decorated {
            self.x11.requests.push(X11Request::DeleteProperty {
                window: self.handle_xid,
                property: self.sys.motif_wm_hints,
            });
        } else {
            self.x11.requests.push(X11Request::ChangePropertyU32 {
                window: self.handle_xid,
                property: self.sys.motif_wm_hints,
                prop_type: self.sys.motif_wm_hints,
                data: MOTIF_WM_HINTS_UNDECORATED.to_vec(),
            });
        }

        self.x11
            .requests
            .push(X11Request::MapWindow(self.handle_xid));
        self.sys.ready = true;
        Ok(())
    }

    /// Unmaps the standalone window (`Disable`).
    pub fn disable(&mut self) {
        if !self.sys.embedded {
            self.x11
                .requests
                .push(X11Request::UnmapWindow(self.handle_xid));
            self.x11.requests.push(X11Request::Flush);
        }
    }

    /// Resizes the X11 window (`Resize`).
    pub fn resize(&mut self, width: u32, height: u32) {
        self.x11.requests.push(X11Request::ConfigureWindowSize {
            window: self.handle_xid,
            width,
            height,
        });
        self.x11.requests.push(X11Request::Flush);
    }

    /// Sends an EWMH `_NET_WM_STATE` client message (`change_wm_state`).
    pub fn change_wm_state(&mut self, on: bool, state: XcbAtom) {
        let action = if on {
            NET_WM_STATE_ADD
        } else {
            NET_WM_STATE_REMOVE
        };
        self.x11.requests.push(X11Request::SendClientMessage {
            root: self.sys.root,
            window: self.handle_xid,
            msg_type: self.sys.wm_state,
            data32: [action, state, 0, 1, 0],
        });
    }

    /// Sets window stacking state (`SetState`: above / below).
    pub fn set_state(&mut self, state: u32) {
        let above = (state & VLC_WINDOW_STATE_ABOVE) != 0;
        let below = (state & VLC_WINDOW_STATE_BELOW) != 0;
        self.change_wm_state(above, self.sys.wm_state_above);
        self.change_wm_state(below, self.sys.wm_state_below);
        self.x11.requests.push(X11Request::Flush);
    }

    /// Enters fullscreen mode (`SetFullscreen`).
    pub fn set_fullscreen(&mut self, _idstr: Option<&str>) {
        self.change_wm_state(true, self.sys.wm_state_fullscreen);
        self.x11.requests.push(X11Request::Flush);
    }

    /// Exits fullscreen mode (`UnsetFullscreen`).
    pub fn unset_fullscreen(&mut self) {
        self.change_wm_state(false, self.sys.wm_state_fullscreen);
        self.x11.requests.push(X11Request::Flush);
    }

    /// Returns the index of the closest display to `(xpos, ypos)`, or `None` if empty (`DisplayForCoords`).
    pub fn display_for_coords(&self, xpos: i32, ypos: i32) -> Option<usize> {
        if self.sys.displays.is_empty() {
            return None;
        }

        let mut best: Option<(i32, usize)> = None;
        for (i, d) in self.sys.displays.iter().enumerate() {
            let x_max = d.x.saturating_add(d.width.max(0));
            let y_max = d.y.saturating_add(d.height.max(0));
            let xclip = xpos.clamp(d.x, x_max);
            let yclip = ypos.clamp(d.y, y_max);
            let delta = (xpos - xclip).abs() + (ypos - yclip).abs();
            if delta == 0 {
                return Some(i);
            }
            match best {
                None => best = Some((delta, i)),
                Some((best_delta, _)) if delta < best_delta => best = Some((delta, i)),
                _ => {}
            }
        }
        best.map(|(_, idx)| idx)
    }

    /// Reads the root `_ICC_PROFILE*` property and reports it (`UpdateICCProfile`).
    pub fn update_icc_profile(&mut self) {
        if self.sys.icc_atom == XCB_ATOM_NONE {
            self.reports.push(WindowReport::IccProfile(None));
            return;
        }

        match self.x11.icc_properties.get(&self.sys.icc_atom) {
            Some(bytes) if !bytes.is_empty() => {
                self.reports
                    .push(WindowReport::IccProfile(Some(VlcIccProfile {
                        data: bytes.clone(),
                    })));
            }
            _ => {
                self.reports.push(WindowReport::IccProfile(None));
            }
        }
    }

    /// Updates `_ICC_PROFILE[_N]` atom when the window moves to a different display (`DisplayChanged`).
    pub fn display_changed(&mut self, new_display: usize) {
        let icc_prop = if new_display > 0 {
            format!("_ICC_PROFILE_{new_display}")
        } else {
            String::from("_ICC_PROFILE")
        };
        self.sys.icc_atom = self.x11.intern_atom(&icc_prop);
        self.update_icc_profile();
    }

    /// Reports geometry changes and checks display boundary crossings (`UpdateGeometry`).
    pub fn update_geometry(&mut self) {
        if self.sys.width != self.sys.last_reported_width
            || self.sys.height != self.sys.last_reported_height
        {
            self.reports.push(WindowReport::Size {
                width: self.sys.width,
                height: self.sys.height,
            });
            self.sys.last_reported_width = self.sys.width;
            self.sys.last_reported_height = self.sys.height;
        }

        if self.sys.x != self.sys.last_reported_x || self.sys.y != self.sys.last_reported_y {
            let xcenter = self.sys.x.saturating_add((self.sys.width >> 1) as i32);
            let ycenter = self.sys.y.saturating_add((self.sys.height >> 1) as i32);
            if let Some(disp) = self.display_for_coords(xcenter, ycenter) {
                if Some(disp) != self.sys.current_display {
                    self.sys.current_display = Some(disp);
                    self.display_changed(disp);
                }
            }
            self.sys.last_reported_x = self.sys.x;
            self.sys.last_reported_y = self.sys.y;
        }
    }

    /// Handles an XKB extension event (`ProcessKeyboardEvent`).
    fn process_keyboard_event(
        &mut self,
        pad0: u8,
        base_mods: u8,
        latched_mods: u8,
        locked_mods: u8,
        base_group: i16,
        latched_group: i16,
        locked_group: i16,
    ) {
        match pad0 {
            XCB_XKB_NEW_KEYBOARD_NOTIFY | XCB_XKB_MAP_NOTIFY => {
                self.sys.xkb.map_loaded = true;
            }
            XCB_XKB_STATE_NOTIFY if self.sys.xkb.map_loaded => {
                self.sys.xkb.base_mods = base_mods;
                self.sys.xkb.latched_mods = latched_mods;
                self.sys.xkb.locked_mods = locked_mods;
                self.sys.xkb.base_group = base_group;
                self.sys.xkb.latched_group = latched_group;
                self.sys.xkb.locked_group = locked_group;
            }
            _ => {}
        }
    }

    /// Handles an X RandR notification (`ProcessRandREvent`).
    fn process_randr_event(
        &mut self,
        sub_code: u8,
        crtc: XcbRandrCrtc,
        x: i16,
        y: i16,
        width: u16,
        height: u16,
        updated_displays: Vec<DisplayGeometry>,
    ) {
        match sub_code {
            XCB_RANDR_NOTIFY_RESOURCE_CHANGE => {
                self.sys.displays = updated_displays;
                self.sys.current_display = None;
            }
            XCB_RANDR_NOTIFY_CRTC_CHANGE => {
                for disp in &mut self.sys.displays {
                    if disp.crtc == crtc {
                        disp.x = x as i32;
                        disp.y = y as i32;
                        disp.width = width as i32;
                        disp.height = height as i32;
                        break;
                    }
                }
            }
            _ => {}
        }
    }

    /// Processes a single X11 event, returning `true` if the cursor should be shown (`ProcessEvent`).
    pub fn process_event(&mut self, ev: XcbEvent) -> bool {
        match ev {
            XcbEvent::KeyPress { vlc_key, .. } => {
                if self.sys.xkb.ctx_initialized && vlc_key != KEY_UNSET {
                    self.reports.push(WindowReport::KeyPress { vlc_key });
                }
                false
            }
            XcbEvent::KeyRelease
            | XcbEvent::UnmapNotify
            | XcbEvent::ReparentNotify
            | XcbEvent::MappingNotify => false,
            XcbEvent::ButtonPress { detail } => {
                let button = detail.saturating_sub(1) as u32;
                self.reports.push(WindowReport::MousePressed { button });
                true
            }
            XcbEvent::ButtonRelease { detail } => {
                let button = detail.saturating_sub(1) as u32;
                self.reports.push(WindowReport::MouseReleased { button });
                true
            }
            XcbEvent::MotionNotify { event_x, event_y } => {
                self.reports.push(WindowReport::MouseMoved {
                    x: event_x as i32,
                    y: event_y as i32,
                });
                true
            }
            XcbEvent::ConfigureNotify {
                x,
                y,
                width,
                height,
            } => {
                self.sys.x = x as i32;
                self.sys.y = y as i32;
                self.sys.width = width as u32;
                self.sys.height = height as u32;
                false
            }
            XcbEvent::DestroyNotify => {
                self.reports.push(WindowReport::Close);
                false
            }
            XcbEvent::MapNotify => true,
            XcbEvent::PropertyNotify { atom } => {
                if atom == self.sys.icc_atom {
                    self.update_icc_profile();
                }
                false
            }
            XcbEvent::XkbEvent {
                response_type,
                pad0,
                base_mods,
                latched_mods,
                locked_mods,
                base_group,
                latched_group,
                locked_group,
            } => {
                if self.sys.xkb.ctx_initialized && response_type == self.sys.xkb.base_event {
                    self.process_keyboard_event(
                        pad0,
                        base_mods,
                        latched_mods,
                        locked_mods,
                        base_group,
                        latched_group,
                        locked_group,
                    );
                }
                false
            }
            XcbEvent::RandrEvent {
                response_type,
                sub_code,
                crtc,
                x,
                y,
                width,
                height,
                updated_displays,
            } => {
                if self.sys.event_randr != 0 && response_type == self.sys.event_randr {
                    self.process_randr_event(
                        sub_code,
                        crtc,
                        x,
                        y,
                        width,
                        height,
                        updated_displays,
                    );
                }
                false
            }
            XcbEvent::Unknown { .. } => false,
        }
    }

    /// Computes the next `poll()` timeout in milliseconds from the cursor auto-hide deadline.
    pub fn poll_timeout_ms(&self, now: VlcTick) -> i32 {
        match self.sys.cursor_deadline {
            None => -1,
            Some(deadline) => {
                let delay = deadline.saturating_sub(now);
                if delay > 0 {
                    ms_from_vlc_tick(delay).min(i32::MAX as i64) as i32
                } else {
                    0
                }
            }
        }
    }

    /// Processes a batch of events and updates cursor visibility/deadline (`Thread` loop iteration).
    pub fn process_events_at(&mut self, events: Vec<XcbEvent>, now: VlcTick) -> VlcResult<()> {
        if self.x11.connection_error {
            return Err(VlcError::Io("X server failure".into()));
        }

        if events.is_empty() {
            if let Some(deadline) = self.sys.cursor_deadline {
                if now >= deadline {
                    self.x11.requests.push(X11Request::ChangeWindowCursor {
                        window: self.handle_xid,
                        cursor: self.sys.blank_cursor,
                    });
                    self.x11.requests.push(X11Request::Flush);
                    self.sys.cursor_deadline = None;
                    self.sys.cursor_hidden = true;
                }
            }
            return Ok(());
        }

        let mut show_cursor = false;
        for ev in events {
            if self.process_event(ev) {
                show_cursor = true;
            }
        }

        self.update_geometry();

        if show_cursor {
            self.x11.requests.push(X11Request::ChangeWindowCursor {
                window: self.handle_xid,
                cursor: XCB_CURSOR_NONE,
            });
            self.x11.requests.push(X11Request::Flush);
            self.sys.cursor_hidden = false;
            self.sys.cursor_deadline = Some(now.saturating_add(self.sys.cursor_lifetime));
        }

        Ok(())
    }

    /// Closes the window and releases any acquired embedded drawable (`Close` / `EmClose`).
    pub fn close(mut self) -> VlcResult<()> {
        self.sys.xkb.map_loaded = false;
        self.sys.xkb.ctx_initialized = false;
        self.sys.displays.clear();
        if self.sys.embedded {
            release_drawable(self.handle_xid)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_sets_icccm_and_ewmh_properties_and_initial_geometry() {
        let mut opts = XcbWindowOptions::default();
        opts.video_title = Some("Test Clip".into());
        opts.hostname = "workstation".into();
        opts.initial_geometry = (10, 20, 1280, 720);
        opts.initial_pointer = (100, 150);

        let wnd = XcbWindowProvider::open(opts, X11ServerState::default()).unwrap();
        assert_eq!(wnd.window_type, VLC_WINDOW_TYPE_XID);
        assert!(wnd.sys.ready);
        assert!(wnd.reports.contains(&WindowReport::MouseMoved { x: 100, y: 150 }));
        assert!(wnd.reports.contains(&WindowReport::Size {
            width: 1280,
            height: 720,
        }));
        assert!(wnd.x11.requests.iter().any(|req| matches!(
            req,
            X11Request::ChangePropertyBytes {
                property,
                data,
                ..
            } if *property == XA_WM_NAME && data == b"VLC media player"
        )));
        assert!(wnd.x11.requests.iter().any(|req| matches!(
            req,
            X11Request::ChangePropertyBytes { data, .. } if data == b"Test Clip"
        )));

        wnd.close().unwrap();
    }

    #[test]
    fn display_boundary_crossing_updates_icc_profile() {
        let mut server = X11ServerState::default();
        let icc_primary = server.intern_atom("_ICC_PROFILE");
        let icc_secondary = server.intern_atom("_ICC_PROFILE_1");
        server.icc_properties.insert(icc_primary, vec![1, 2, 3]);
        server.icc_properties.insert(icc_secondary, vec![9, 8, 7, 6]);

        let mut opts = XcbWindowOptions::default();
        opts.initial_displays = vec![
            DisplayGeometry {
                crtc: 1,
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            DisplayGeometry {
                crtc: 2,
                x: 1920,
                y: 0,
                width: 1920,
                height: 1080,
            },
        ];
        opts.initial_geometry = (100, 100, 800, 600);

        let mut wnd = XcbWindowProvider::open(opts, server).unwrap();
        assert_eq!(wnd.sys.current_display, Some(0));
        assert!(wnd.reports.contains(&WindowReport::IccProfile(Some(
            VlcIccProfile {
                data: vec![1, 2, 3],
            }
        ))));

        // Move window center into second display (x=2000 + 400 = 2400).
        wnd.process_events_at(
            vec![XcbEvent::ConfigureNotify {
                x: 2000,
                y: 100,
                width: 800,
                height: 600,
            }],
            VLC_TICK_0,
        )
        .unwrap();

        assert_eq!(wnd.sys.current_display, Some(1));
        assert!(wnd.reports.contains(&WindowReport::IccProfile(Some(
            VlcIccProfile {
                data: vec![9, 8, 7, 6],
            }
        ))));

        wnd.close().unwrap();
    }

    #[test]
    fn cursor_auto_hide_and_mouse_button_mapping() {
        let mut opts = XcbWindowOptions::default();
        opts.mouse_hide_timeout_ms = 500;
        let mut wnd = XcbWindowProvider::open(opts, X11ServerState::default()).unwrap();

        let t0 = VLC_TICK_0 + vlc_tick_from_ms(1000);
        wnd.process_events_at(vec![XcbEvent::ButtonPress { detail: 1 }], t0)
            .unwrap();
        assert!(wnd.reports.contains(&WindowReport::MousePressed { button: 0 }));
        assert!(!wnd.sys.cursor_hidden);
        assert_eq!(wnd.poll_timeout_ms(t0 + vlc_tick_from_ms(200)), 300);

        // Advance past deadline with no events to trigger cursor hide.
        wnd.process_events_at(Vec::new(), t0 + vlc_tick_from_ms(500))
            .unwrap();
        assert!(wnd.sys.cursor_hidden);
        assert_eq!(wnd.poll_timeout_ms(t0 + vlc_tick_from_ms(600)), -1);

        wnd.close().unwrap();
    }

    #[test]
    fn embedded_drawable_prevents_overlap_and_releases_on_close() {
        let mut server = X11ServerState::default();
        let xid: XcbWindow = 0x0044_5566;
        server.register_external_window(xid);

        let mut opts = XcbWindowOptions::default();
        opts.drawable_xid = xid;

        let wnd1 = XcbWindowProvider::open_embedded(opts.clone(), server.clone()).unwrap();
        assert!(XcbWindowProvider::open_embedded(opts.clone(), server.clone()).is_err());

        wnd1.close().unwrap();

        let wnd2 = XcbWindowProvider::open_embedded(opts, server).unwrap();
        wnd2.close().unwrap();
    }
}
