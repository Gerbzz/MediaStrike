//! Pure-Rust port of `videolan/vlc` `modules/video_output/wayland/xdg-shell.c`.
//!
//! Desktop shell surface provider module for VLC media player (Wayland `xdg_wm_base`
//! / `xdg_toplevel` / `zxdg_decoration_manager_v1` and legacy `wl_shell` fallback).
//!
//! # Provenance & License
//! - Upstream file: `modules/video_output/wayland/xdg-shell.c` (~870 LOC)
//! - Upstream copyright: Copyright © 2014, 2017 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!   / GNU General Public License v2.0 or later (`GPL-2.0-or-later`), matching `videolan/vlc`.

use std::cmp;
use std::collections::HashMap;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// Window type identifier matching `VLC_WINDOW_TYPE_WAYLAND`.
pub const VLC_WINDOW_TYPE_WAYLAND: &str = "wayland";

/// Module capability string (`"vout window"`).
pub const MODULE_CAPABILITY: &str = "vout window";

/// Module capability score when compiled with `XDG_SHELL`.
pub const XDG_SHELL_PRIORITY: u32 = 20;

/// Module capability score when compiled with legacy `wl_shell`.
pub const WL_SHELL_PRIORITY: u32 = 10;

/// Short name and description for XDG shell mode.
pub const XDG_SHELL_SHORTNAME: &str = "XDG shell";
pub const XDG_SHELL_DESCRIPTION: &str = "XDG shell surface";

/// Short name and description for legacy WL shell mode.
pub const WL_SHELL_SHORTNAME: &str = "WL shell";
pub const WL_SHELL_DESCRIPTION: &str = "Wayland shell surface";

/// Option name for Wayland display (`"wl-display"`).
pub const CFG_WL_DISPLAY: &str = "wl-display";
pub const DISPLAY_TEXT: &str = "Wayland display";
pub const DISPLAY_LONGTEXT: &str = "Video will be rendered with this Wayland display. If empty, the default display will be used.";

/// Option name for fullscreen output (`"wl-output"`).
pub const CFG_WL_OUTPUT: &str = "wl-output";
pub const OUTPUT_TEXT: &str = "Fullscreen output";
pub const OUTPUT_LONGTEXT: &str = "Fullscreen mode with use the output with this name by default.";

/// Option name for video title (`"video-title"`).
pub const CFG_VIDEO_TITLE: &str = "video-title";

/// Option name for Wayland `app_id` (`"app-id"`).
pub const CFG_APP_ID: &str = "app-id";

/// Default window title fallback (`_("VLC media player")`).
pub const DEFAULT_WINDOW_TITLE: &str = "VLC media player";

/// Default cursor theme size and pointer name (`wl_cursor_theme_load(NULL, 32, ...)` / `"left_ptr"`).
pub const DEFAULT_CURSOR_SIZE: u32 = 32;
pub const DEFAULT_CURSOR_NAME: &str = "left_ptr";

/// Version bound corresponding to `XDG_TOPLEVEL_CONFIGURE_BOUNDS_SINCE_VERSION`.
pub const XDG_TOPLEVEL_CONFIGURE_BOUNDS_SINCE_VERSION: u32 = 4;

/// Maximum `xdg_wm_base` version bound (`VLC_XDG_WM_BASE_VERSION`).
pub const VLC_XDG_WM_BASE_VERSION: u32 = XDG_TOPLEVEL_CONFIGURE_BOUNDS_SINCE_VERSION;

/// Active shell protocol mode (`#ifdef XDG_SHELL` vs `#else`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ShellProtocol {
    #[default]
    XdgShell,
    WlShell,
}

/// XDG toplevel state values (`enum xdg_toplevel_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum XdgToplevelState {
    Maximized,
    Fullscreen,
    Resizing,
    Activated,
    TiledLeft,
    TiledRight,
    TiledTop,
    TiledBottom,
    Suspended,
    Unknown(u32),
}

impl XdgToplevelState {
    pub const fn from_raw(raw: u32) -> Self {
        match raw {
            1 => Self::Maximized,
            2 => Self::Fullscreen,
            3 => Self::Resizing,
            4 => Self::Activated,
            5 => Self::TiledLeft,
            6 => Self::TiledRight,
            7 => Self::TiledTop,
            8 => Self::TiledBottom,
            9 => Self::Suspended,
            other => Self::Unknown(other),
        }
    }

    pub const fn to_raw(self) -> u32 {
        match self {
            Self::Maximized => 1,
            Self::Fullscreen => 2,
            Self::Resizing => 3,
            Self::Activated => 4,
            Self::TiledLeft => 5,
            Self::TiledRight => 6,
            Self::TiledTop => 7,
            Self::TiledBottom => 8,
            Self::Suspended => 9,
            Self::Unknown(raw) => raw,
        }
    }
}

/// Decoration mode values (`enum zxdg_toplevel_decoration_v1_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum DecorationMode {
    ClientSide = 1,
    ServerSide = 2,
}

impl DecorationMode {
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            1 => Some(Self::ClientSide),
            2 => Some(Self::ServerSide),
            _ => None,
        }
    }
}

/// Module descriptor metadata mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub priority: u32,
    pub options: Vec<ModuleOption>,
}

/// Module option specification.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ModuleOption {
    pub name: &'static str,
    pub text: &'static str,
    pub longtext: &'static str,
    pub volatile: bool,
    pub integer_range: Option<(u32, u32)>,
}

/// Returns the VLC module descriptor for the selected shell protocol.
pub fn module_descriptor(protocol: ShellProtocol) -> ModuleDescriptor {
    let (shortname, description, priority) = match protocol {
        ShellProtocol::XdgShell => (XDG_SHELL_SHORTNAME, XDG_SHELL_DESCRIPTION, XDG_SHELL_PRIORITY),
        ShellProtocol::WlShell => (WL_SHELL_SHORTNAME, WL_SHELL_DESCRIPTION, WL_SHELL_PRIORITY),
    };
    ModuleDescriptor {
        shortname,
        description,
        capability: MODULE_CAPABILITY,
        priority,
        options: vec![
            ModuleOption {
                name: CFG_WL_DISPLAY,
                text: DISPLAY_TEXT,
                longtext: DISPLAY_LONGTEXT,
                volatile: false,
                integer_range: None,
            },
            ModuleOption {
                name: CFG_WL_OUTPUT,
                text: OUTPUT_TEXT,
                longtext: OUTPUT_LONGTEXT,
                volatile: true,
                integer_range: Some((0, u32::MAX)),
            },
        ],
    }
}

/// Global registry handler target (`global_handlers[]`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RegistryHandlerKind {
    WlCompositor,
    WlOutput,
    WlSeat,
    WlShell,
    WlShm,
    XdgWmBase,
    XdgDecorationManager,
}

/// Entry in the sorted `global_handlers[]` table.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RegistryHandler {
    pub iface: &'static str,
    pub kind: RegistryHandlerKind,
    pub max_version: u32,
}

/// Sorted registry handlers for `XDG_SHELL` builds (kept in ASCII lexicographical order for `bsearch`).
pub const GLOBAL_HANDLERS_XDG: &[RegistryHandler] = &[
    RegistryHandler {
        iface: "wl_compositor",
        kind: RegistryHandlerKind::WlCompositor,
        max_version: 2,
    },
    RegistryHandler {
        iface: "wl_output",
        kind: RegistryHandlerKind::WlOutput,
        max_version: 4,
    },
    RegistryHandler {
        iface: "wl_seat",
        kind: RegistryHandlerKind::WlSeat,
        max_version: u32::MAX,
    },
    RegistryHandler {
        iface: "wl_shm",
        kind: RegistryHandlerKind::WlShm,
        max_version: 1,
    },
    RegistryHandler {
        iface: "xdg_wm_base",
        kind: RegistryHandlerKind::XdgWmBase,
        max_version: VLC_XDG_WM_BASE_VERSION,
    },
    RegistryHandler {
        iface: "zxdg_decoration_manager_v1",
        kind: RegistryHandlerKind::XdgDecorationManager,
        max_version: 1,
    },
];

/// Sorted registry handlers for legacy `wl_shell` builds.
pub const GLOBAL_HANDLERS_WL: &[RegistryHandler] = &[
    RegistryHandler {
        iface: "wl_compositor",
        kind: RegistryHandlerKind::WlCompositor,
        max_version: 2,
    },
    RegistryHandler {
        iface: "wl_output",
        kind: RegistryHandlerKind::WlOutput,
        max_version: 4,
    },
    RegistryHandler {
        iface: "wl_seat",
        kind: RegistryHandlerKind::WlSeat,
        max_version: u32::MAX,
    },
    RegistryHandler {
        iface: "wl_shell",
        kind: RegistryHandlerKind::WlShell,
        max_version: 1,
    },
    RegistryHandler {
        iface: "wl_shm",
        kind: RegistryHandlerKind::WlShm,
        max_version: 1,
    },
];

/// Looks up a global handler by interface name using binary search (`bsearch` parity).
pub fn find_global_handler(
    protocol: ShellProtocol,
    iface: &str,
) -> Option<&'static RegistryHandler> {
    let table = match protocol {
        ShellProtocol::XdgShell => GLOBAL_HANDLERS_XDG,
        ShellProtocol::WlShell => GLOBAL_HANDLERS_WL,
    };
    table
        .binary_search_by_key(&iface, |entry| entry.iface)
        .ok()
        .map(|idx| &table[idx])
}

/// Dimensions pair used for `set`, `wm`, and `bounds` in `vout_window_sys_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WindowDimensions {
    pub width: u32,
    pub height: u32,
}

/// Latch state updated during `xdg_toplevel_configure` before `xdg_surface_configure` commits.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WmLatchState {
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
}

/// Window-manager-negotiated size and configuration synchronization state (`sys->wm`).
#[derive(Debug)]
pub struct WmState {
    pub width: u32,
    pub height: u32,
    pub latch: WmLatchState,
    configured: Mutex<bool>,
    configured_cv: Condvar,
}

impl Default for WmState {
    fn default() -> Self {
        Self::new()
    }
}

impl WmState {
    pub fn new() -> Self {
        Self {
            width: 0,
            height: 0,
            latch: WmLatchState::default(),
            configured: Mutex::new(false),
            configured_cv: Condvar::new(),
        }
    }

    /// Posts `sys->wm.configured` (`vlc_sem_post(&sys->wm.configured)`).
    pub fn post_configured(&self) {
        if let Ok(mut guard) = self.configured.lock() {
            *guard = true;
            self.configured_cv.notify_all();
        }
    }

    /// Returns whether the initial configure has been posted.
    pub fn is_configured(&self) -> bool {
        self.configured.lock().map(|g| *g).unwrap_or(false)
    }

    /// Resets the configured flag.
    pub fn reset_configured(&self) {
        if let Ok(mut guard) = self.configured.lock() {
            *guard = false;
        }
    }

    /// Waits for `sys->wm.configured` with a bounded timeout (`vlc_sem_wait` safe equivalent).
    pub fn wait_configured(&self, timeout: Duration) -> VlcResult<()> {
        let guard = self
            .configured
            .lock()
            .map_err(|_| VlcError::Generic("wm.configured mutex poisoned".to_string()))?;
        if *guard {
            return Ok(());
        }
        let (guard, wait_res) = self
            .configured_cv
            .wait_timeout_while(guard, timeout, |done| !*done)
            .map_err(|_| VlcError::Generic("wm.configured condvar poisoned".to_string()))?;
        if *guard {
            Ok(())
        } else if wait_res.timed_out() {
            Err(VlcError::Timeout)
        } else {
            Err(VlcError::Generic("configure wait interrupted".to_string()))
        }
    }
}

/// Bound Wayland output tracked in `sys->outputs` (`output.h` interface).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WlOutputInfo {
    pub global_name: u32,
    pub version: u32,
    pub name: String,
    pub handle_id: u32,
}

/// Bound Wayland seat tracked in `sys->seats` (`input.h` interface).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WlSeatInfo {
    pub global_name: u32,
    pub version: u32,
    pub timeout_ms: Option<i32>,
    pub timed_out_count: u32,
}

/// Cursor image metadata (`struct wl_cursor_image`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WlCursorImage {
    pub width: u32,
    pub height: u32,
    pub hotspot_x: i32,
    pub hotspot_y: i32,
    pub buffer_id: u32,
}

/// Loaded cursor (`struct wl_cursor`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WlCursor {
    pub name: String,
    pub images: Vec<WlCursorImage>,
}

/// Loaded cursor theme (`struct wl_cursor_theme`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WlCursorTheme {
    pub size: u32,
    pub cursors: Vec<WlCursor>,
}

impl WlCursorTheme {
    pub fn default_with_left_ptr(size: u32) -> Self {
        Self {
            size,
            cursors: vec![WlCursor {
                name: DEFAULT_CURSOR_NAME.to_string(),
                images: vec![WlCursorImage {
                    width: 24,
                    height: 24,
                    hotspot_x: 4,
                    hotspot_y: 4,
                    buffer_id: 1,
                }],
            }],
        }
    }

    pub fn get_cursor(&self, name: &str) -> Option<&WlCursor> {
        self.cursors.iter().find(|c| c.name == name)
    }
}

/// Result returned by [`WaylandShellWindow::window_get_cursor`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CursorHotspot {
    pub surface_id: u32,
    pub hotspot_x: i32,
    pub hotspot_y: i32,
}

/// Window enable configuration (`vlc_window_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

/// Window configuration options passed at `Open()` time (replacing `var_Inherit*` globals).
#[derive(Debug, Clone, Default)]
pub struct WindowOpenEnv {
    pub vars: HashMap<String, VlcValue>,
    pub display_available: bool,
    pub available_globals: Vec<(u32, String, u32)>,
    pub cursor_theme_available: bool,
}

impl WindowOpenEnv {
    pub fn new() -> Self {
        Self {
            vars: HashMap::new(),
            display_available: true,
            available_globals: default_xdg_globals(),
            cursor_theme_available: true,
        }
    }

    pub fn inherit_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn inherit_u32(&self, name: &str) -> u32 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) if *v >= 0 => u32::try_from(*v).unwrap_or(u32::MAX),
            _ => 0,
        }
    }
}

/// Default set of Wayland globals for an XDG-capable compositor.
pub fn default_xdg_globals() -> Vec<(u32, String, u32)> {
    vec![
        (1, "wl_compositor".to_string(), 4),
        (2, "wl_shm".to_string(), 1),
        (3, "xdg_wm_base".to_string(), VLC_XDG_WM_BASE_VERSION),
        (4, "zxdg_decoration_manager_v1".to_string(), 1),
        (5, "wl_output".to_string(), 4),
        (6, "wl_seat".to_string(), 7),
    ]
}

/// Wayland protocol requests emitted by `xdg-shell.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum WaylandCommand {
    RegistryBind {
        name: u32,
        iface: String,
        version: u32,
    },
    CompositorCreateSurface {
        surface_id: u32,
    },
    XdgWmBaseGetSurface {
        xdg_surface_id: u32,
        wl_surface_id: u32,
    },
    XdgWmBasePong {
        serial: u32,
    },
    WlShellSurfacePong {
        serial: u32,
    },
    XdgSurfaceAckConfigure {
        serial: u32,
    },
    XdgSurfaceSetWindowGeometry {
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    },
    XdgToplevelSetMinSize {
        width: u32,
        height: u32,
    },
    XdgToplevelSetMaxSize {
        width: u32,
        height: u32,
    },
    XdgToplevelSetFullscreen {
        output_handle: Option<u32>,
    },
    XdgToplevelUnsetFullscreen,
    XdgToplevelSetTitle {
        title: String,
    },
    XdgToplevelSetAppId {
        app_id: String,
    },
    DecorationSetMode {
        mode: DecorationMode,
    },
    SurfaceAttach {
        surface_id: u32,
        buffer_id: u32,
        x: i32,
        y: i32,
    },
    SurfaceDamage {
        surface_id: u32,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    },
    SurfaceCommit {
        surface_id: u32,
    },
    DisplayFlush,
}

/// Events reported upward to `vlc_window_t` owner callbacks.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum WindowEvent {
    Resized {
        width: u32,
        height: u32,
        ack_serial: Option<u32>,
    },
    Closed,
    Fullscreen(Option<String>),
    Windowed,
    LogError(String),
    LogDebug(String),
}

/// Pending Wayland display event consumed by [`WaylandShellWindow::poll_step`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PendingDisplayEvent {
    XdgToplevelConfigure {
        width: i32,
        height: i32,
        states: Vec<u32>,
    },
    XdgToplevelClose,
    XdgToplevelConfigureBounds {
        width: i32,
        height: i32,
    },
    XdgSurfaceConfigure {
        serial: u32,
    },
    XdgWmBasePing {
        serial: u32,
    },
    XdgDecorationConfigure {
        mode: u32,
    },
    WlShellSurfaceConfigure {
        edges: u32,
        width: i32,
        height: i32,
    },
    WlShellSurfacePing {
        serial: u32,
    },
    WlShellSurfacePopupDone,
    GlobalAdd {
        name: u32,
        iface: String,
        version: u32,
    },
    GlobalRemove {
        name: u32,
    },
}

/// Pure-Rust representation of `vout_window_sys_t` + `vlc_window_t` state.
#[derive(Debug)]
pub struct WaylandShellWindow {
    pub protocol: ShellProtocol,
    pub window_type: &'static str,
    pub display_name: Option<String>,
    pub registry_id: Option<u32>,
    pub compositor_id: Option<u32>,
    pub shm_id: Option<u32>,
    pub wm_base_id: Option<u32>,
    pub wl_surface_id: Option<u32>,
    pub xdg_surface_id: Option<u32>,
    pub xdg_toplevel_id: Option<u32>,
    pub deco_manager_id: Option<u32>,
    pub deco_id: Option<u32>,
    pub default_output: u32,
    pub set: WindowDimensions,
    pub wm: WmState,
    pub bounds: WindowDimensions,
    pub outputs: Vec<WlOutputInfo>,
    pub seats: Vec<WlSeatInfo>,
    pub cursor_theme: Option<WlCursorTheme>,
    pub cursor: Option<WlCursor>,
    pub cursor_surface_id: Option<u32>,
    pub title: String,
    pub app_id: Option<String>,
    pub commands: Vec<WaylandCommand>,
    pub events: Vec<WindowEvent>,
    pub pending_events: Vec<PendingDisplayEvent>,
    pub lock: Mutex<()>,
    next_object_id: u32,
    is_open: bool,
}

impl WaylandShellWindow {
    /// Opens and initializes a Wayland shell surface (`Open()`).
    pub fn open(protocol: ShellProtocol, env: &WindowOpenEnv) -> VlcResult<Self> {
        if !env.display_available {
            return Err(VlcError::Generic(
                "failed to connect to Wayland display".to_string(),
            ));
        }

        let display_name = env.inherit_string(CFG_WL_DISPLAY).map(ToOwned::to_owned);
        let default_output = env.inherit_u32(CFG_WL_OUTPUT);

        let mut win = Self {
            protocol,
            window_type: VLC_WINDOW_TYPE_WAYLAND,
            display_name,
            registry_id: Some(1),
            compositor_id: None,
            shm_id: None,
            wm_base_id: None,
            wl_surface_id: None,
            xdg_surface_id: None,
            xdg_toplevel_id: None,
            deco_manager_id: None,
            deco_id: None,
            default_output,
            set: WindowDimensions::default(),
            wm: WmState::new(),
            bounds: WindowDimensions::default(),
            outputs: Vec::new(),
            seats: Vec::new(),
            cursor_theme: None,
            cursor: None,
            cursor_surface_id: None,
            title: DEFAULT_WINDOW_TITLE.to_string(),
            app_id: None,
            commands: Vec::new(),
            events: Vec::new(),
            pending_events: Vec::new(),
            lock: Mutex::new(()),
            next_object_id: 100,
            is_open: true,
        };

        // Roundtrip registry enumeration
        for (name, iface, vers) in &env.available_globals {
            win.registry_global_cb(*name, iface, *vers);
        }

        if win.compositor_id.is_none() || win.wm_base_id.is_none() {
            win.close();
            return Err(VlcError::Generic(
                "required Wayland globals (wl_compositor / shell) missing".to_string(),
            ));
        }

        // Create wl_surface
        let wl_surface_id = win.alloc_object_id();
        win.wl_surface_id = Some(wl_surface_id);
        win.commands.push(WaylandCommand::CompositorCreateSurface {
            surface_id: wl_surface_id,
        });

        // Create xdg_surface / wl_shell_surface
        let xdg_surface_id = win.alloc_object_id();
        win.xdg_surface_id = Some(xdg_surface_id);
        win.commands.push(WaylandCommand::XdgWmBaseGetSurface {
            xdg_surface_id,
            wl_surface_id,
        });

        // Create xdg_toplevel (in legacy wl_shell, toplevel aliases shell_surface)
        let toplevel_id = match protocol {
            ShellProtocol::XdgShell => win.alloc_object_id(),
            ShellProtocol::WlShell => xdg_surface_id,
        };
        win.xdg_toplevel_id = Some(toplevel_id);

        // Set title and optional app_id
        let title = env
            .inherit_string(CFG_VIDEO_TITLE)
            .unwrap_or(DEFAULT_WINDOW_TITLE)
            .to_string();
        win.title = title.clone();
        win.commands.push(WaylandCommand::XdgToplevelSetTitle { title });

        if let Some(app_id) = env.inherit_string(CFG_APP_ID) {
            win.app_id = Some(app_id.to_string());
            win.commands.push(WaylandCommand::XdgToplevelSetAppId {
                app_id: app_id.to_string(),
            });
        }

        // Load cursor theme and cursor surface if wl_shm is available
        if win.shm_id.is_some() {
            if env.cursor_theme_available {
                let theme = WlCursorTheme::default_with_left_ptr(DEFAULT_CURSOR_SIZE);
                win.cursor = theme.get_cursor(DEFAULT_CURSOR_NAME).cloned();
                win.cursor_theme = Some(theme);
            }
            let cursor_surface_id = win.alloc_object_id();
            win.cursor_surface_id = Some(cursor_surface_id);
            win.commands.push(WaylandCommand::CompositorCreateSurface {
                surface_id: cursor_surface_id,
            });
        }

        if win.cursor.is_none() {
            win.events
                .push(WindowEvent::LogError("failed to load cursor".to_string()));
        }

        // Bind optional server-side decoration object
        if protocol == ShellProtocol::XdgShell && win.deco_manager_id.is_some() {
            win.deco_id = Some(win.alloc_object_id());
        }

        Ok(win)
    }

    fn alloc_object_id(&mut self) -> u32 {
        let id = self.next_object_id;
        self.next_object_id = self.next_object_id.saturating_add(1);
        id
    }

    /// Destroys the Wayland shell surface (`Close()`).
    pub fn close(&mut self) {
        if !self.is_open {
            return;
        }
        self.seats.clear();
        self.outputs.clear();
        self.deco_id = None;
        self.deco_manager_id = None;
        self.cursor_surface_id = None;
        self.cursor = None;
        self.cursor_theme = None;
        self.xdg_toplevel_id = None;
        self.xdg_surface_id = None;
        self.wm_base_id = None;
        self.wl_surface_id = None;
        self.shm_id = None;
        self.compositor_id = None;
        self.registry_id = None;
        self.is_open = false;
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    fn resize_ack_to(
        protocol: ShellProtocol,
        commands: &mut Vec<WaylandCommand>,
        width: u32,
        height: u32,
        serial: Option<u32>,
    ) {
        if protocol == ShellProtocol::XdgShell {
            if let Some(s) = serial {
                commands.push(WaylandCommand::XdgSurfaceAckConfigure { serial: s });
            }
            commands.push(WaylandCommand::XdgSurfaceSetWindowGeometry {
                x: 0,
                y: 0,
                width,
                height,
            });
        }
    }

    fn report_size_locked(
        protocol: ShellProtocol,
        wm: &WmState,
        bounds: WindowDimensions,
        set: WindowDimensions,
        events: &mut Vec<WindowEvent>,
        commands: &mut Vec<WaylandCommand>,
        serial: Option<u32>,
    ) -> (u32, u32) {
        let (width, height) = if wm.width != 0 && wm.height != 0 {
            (wm.width, wm.height)
        } else if bounds.width != 0
            && bounds.height != 0
            && (bounds.width < set.width || bounds.height < set.height)
        {
            (bounds.width, bounds.height)
        } else {
            (set.width, set.height)
        };

        events.push(WindowEvent::Resized {
            width,
            height,
            ack_serial: serial,
        });
        Self::resize_ack_to(protocol, commands, width, height, serial);
        (width, height)
    }

    /// `ResizeAck()` callback invoked by the vout owner after `Resized`.
    pub fn resize_ack(&mut self, width: u32, height: u32, serial: Option<u32>) {
        Self::resize_ack_to(self.protocol, &mut self.commands, width, height, serial);
    }

    /// Reports the effective surface size to the window owner (`ReportSize()`).
    ///
    /// Mirrors the exact precedence in `xdg-shell.c`:
    /// 1. Non-zero `sys->wm` dimensions (compositor-mandated size)
    /// 2. Non-zero `sys->bounds` if smaller than `sys->set` on either axis
    /// 3. Requested `sys->set` dimensions
    pub fn report_size(&mut self, serial: Option<u32>) -> (u32, u32) {
        Self::report_size_locked(
            self.protocol,
            &self.wm,
            self.bounds,
            self.set,
            &mut self.events,
            &mut self.commands,
            serial,
        )
    }

    /// Updates the requested window size (`Resize()`).
    pub fn resize(&mut self, width: u32, height: u32) {
        if self.protocol == ShellProtocol::XdgShell {
            // The minimum size must be smaller or equal to the maximum size at all times.
            self.commands.push(WaylandCommand::XdgToplevelSetMinSize {
                width: 0,
                height: 0,
            });
            self.commands
                .push(WaylandCommand::XdgToplevelSetMaxSize { width, height });
            self.commands
                .push(WaylandCommand::XdgToplevelSetMinSize { width, height });
        }

        if let Ok(_guard) = self.lock.lock() {
            self.set.width = width;
            self.set.height = height;
            Self::report_size_locked(
                self.protocol,
                &self.wm,
                self.bounds,
                self.set,
                &mut self.events,
                &mut self.commands,
                None,
            );
        }
        self.commands.push(WaylandCommand::DisplayFlush);
    }

    /// Requests exiting fullscreen (`UnsetFullscreen()`).
    pub fn unset_fullscreen(&mut self) {
        self.commands
            .push(WaylandCommand::XdgToplevelUnsetFullscreen);
        self.commands.push(WaylandCommand::DisplayFlush);
    }

    /// Requests entering fullscreen on `idstr`, or `default_output`, or compositor default (`SetFullscreen()`).
    pub fn set_fullscreen(&mut self, idstr: Option<&str>) {
        let output_handle = if let Some(name) = idstr {
            self.outputs
                .iter()
                .find(|o| o.name == name)
                .map(|o| o.handle_id)
        } else if self.default_output != 0 {
            self.outputs
                .iter()
                .find(|o| o.global_name == self.default_output)
                .map(|o| o.handle_id)
        } else {
            None
        };

        self.commands
            .push(WaylandCommand::XdgToplevelSetFullscreen { output_handle });
        self.commands.push(WaylandCommand::DisplayFlush);
    }

    /// Sets client-side or server-side window decoration mode (`SetDecoration()`).
    pub fn set_decoration(&mut self, decorated: bool) {
        if self.protocol != ShellProtocol::XdgShell {
            return;
        }
        let mode = if decorated {
            DecorationMode::ServerSide
        } else {
            DecorationMode::ClientSide
        };
        if self.deco_id.is_some() {
            self.commands
                .push(WaylandCommand::DecorationSetMode { mode });
        } else if mode != DecorationMode::ClientSide {
            self.events.push(WindowEvent::LogError(
                "server-side decoration not supported".to_string(),
            ));
        }
    }

    /// Enables the surface with the given window configuration (`Enable()`).
    ///
    /// If `wait_timeout` is `Some(dur)` in `XdgShell` mode, waits up to `dur` for `wm.configured`.
    /// Passing `None` skips blocking on `wm.configured` when driven single-threadedly.
    pub fn enable(
        &mut self,
        cfg: &VlcWindowCfg,
        wait_timeout: Option<Duration>,
    ) -> VlcResult<()> {
        if cfg.is_fullscreen {
            self.commands
                .push(WaylandCommand::XdgToplevelSetFullscreen { output_handle: None });
        } else {
            self.commands
                .push(WaylandCommand::XdgToplevelUnsetFullscreen);
        }

        match self.protocol {
            ShellProtocol::XdgShell => {
                self.set_decoration(cfg.is_decorated);
            }
            ShellProtocol::WlShell => {
                if cfg.is_decorated {
                    return Err(VlcError::Generic(
                        "decorations not supported in wl_shell".to_string(),
                    ));
                }
            }
        }

        self.resize(cfg.width, cfg.height);
        if let Some(surface_id) = self.wl_surface_id {
            self.commands
                .push(WaylandCommand::SurfaceCommit { surface_id });
        }
        self.commands.push(WaylandCommand::DisplayFlush);

        if self.protocol == ShellProtocol::XdgShell {
            if let Some(timeout) = wait_timeout {
                self.wm.wait_configured(timeout)?;
            }
        }

        Ok(())
    }

    /// Handles `xdg_toplevel.configure` (`xdg_toplevel_configure_cb()`).
    pub fn xdg_toplevel_configure_cb(&mut self, width: i32, height: i32, states: &[u32]) {
        self.events.push(WindowEvent::LogDebug(format!(
            "new configuration: {width}x{height}"
        )));

        self.wm.latch.width = width.max(0) as u32;
        self.wm.latch.height = height.max(0) as u32;
        self.wm.latch.fullscreen = false;

        for &raw_state in states {
            self.events
                .push(WindowEvent::LogDebug(format!(" - state 0x{raw_state:04X}")));
            if XdgToplevelState::from_raw(raw_state) == XdgToplevelState::Fullscreen {
                self.wm.latch.fullscreen = true;
            }
        }
    }

    /// Handles `xdg_toplevel.close` (`xdg_toplevel_close_cb()`).
    pub fn xdg_toplevel_close_cb(&mut self) {
        self.events.push(WindowEvent::Closed);
    }

    /// Handles `xdg_toplevel.configure_bounds` (`xdg_toplevel_configure_bounds_cb()`).
    pub fn xdg_toplevel_configure_bounds_cb(&mut self, width: i32, height: i32) {
        self.events.push(WindowEvent::LogDebug(format!(
            "window configure bounds: {width}x{height}"
        )));
        self.bounds.width = width.max(0) as u32;
        self.bounds.height = height.max(0) as u32;
    }

    /// Handles `xdg_surface.configure` (`xdg_surface_configure_cb()`).
    pub fn xdg_surface_configure_cb(&mut self, serial: u32) {
        if self.wm.latch.fullscreen {
            self.events.push(WindowEvent::Fullscreen(None));
        } else {
            self.events.push(WindowEvent::Windowed);
        }

        if let Ok(_guard) = self.lock.lock() {
            self.wm.width = self.wm.latch.width;
            self.wm.height = self.wm.latch.height;
            Self::report_size_locked(
                self.protocol,
                &self.wm,
                self.bounds,
                self.set,
                &mut self.events,
                &mut self.commands,
                Some(serial),
            );
        }

        self.wm.post_configured();
    }

    /// Handles `xdg_wm_base.ping` (`xdg_wm_base_ping_cb()`).
    pub fn xdg_wm_base_ping_cb(&mut self, serial: u32) {
        self.commands
            .push(WaylandCommand::XdgWmBasePong { serial });
    }

    /// Handles `zxdg_toplevel_decoration_v1.configure` (`xdg_toplevel_decoration_configure_cb()`).
    pub fn xdg_toplevel_decoration_configure_cb(&mut self, mode: u32) {
        self.events.push(WindowEvent::LogDebug(format!(
            "new decoration mode: {mode}"
        )));
    }

    /// Handles legacy `wl_shell_surface.configure` (`wl_shell_surface_configure_cb()`).
    pub fn wl_shell_surface_configure_cb(&mut self, _edges: u32, width: i32, height: i32) {
        self.events.push(WindowEvent::LogDebug(format!(
            "new configuration: {width}x{height}"
        )));
        self.events.push(WindowEvent::Resized {
            width: width.max(0) as u32,
            height: height.max(0) as u32,
            ack_serial: None,
        });
    }

    /// Handles legacy `wl_shell_surface.ping` (`wl_shell_surface_ping_cb()`).
    pub fn wl_shell_surface_ping_cb(&mut self, serial: u32) {
        self.commands
            .push(WaylandCommand::WlShellSurfacePong { serial });
    }

    /// Handles legacy `wl_shell_surface.popup_done` (`wl_shell_surface_popup_done_cb()`).
    pub fn wl_shell_surface_popup_done_cb(&mut self) {}

    /// Handles `wl_registry.global` (`registry_global_cb()`).
    pub fn registry_global_cb(&mut self, name: u32, iface: &str, vers: u32) {
        self.events.push(WindowEvent::LogDebug(format!(
            "global {name:3}: {iface} version {vers}"
        )));

        let Some(handler) = find_global_handler(self.protocol, iface) else {
            return;
        };
        let version = cmp::min(vers, handler.max_version);

        match handler.kind {
            RegistryHandlerKind::WlCompositor => {
                if self.compositor_id.is_none() {
                    self.compositor_id = Some(name);
                    self.commands.push(WaylandCommand::RegistryBind {
                        name,
                        iface: iface.to_string(),
                        version,
                    });
                }
            }
            RegistryHandlerKind::WlOutput => {
                let handle_id = self.alloc_object_id();
                self.outputs.push(WlOutputInfo {
                    global_name: name,
                    version,
                    name: format!("output-{name}"),
                    handle_id,
                });
                self.commands.push(WaylandCommand::RegistryBind {
                    name,
                    iface: iface.to_string(),
                    version,
                });
            }
            RegistryHandlerKind::WlSeat => {
                self.seats.push(WlSeatInfo {
                    global_name: name,
                    version,
                    timeout_ms: None,
                    timed_out_count: 0,
                });
                self.commands.push(WaylandCommand::RegistryBind {
                    name,
                    iface: iface.to_string(),
                    version,
                });
            }
            RegistryHandlerKind::WlShell => {
                if self.wm_base_id.is_none() {
                    self.wm_base_id = Some(name);
                    self.commands.push(WaylandCommand::RegistryBind {
                        name,
                        iface: iface.to_string(),
                        version,
                    });
                }
            }
            RegistryHandlerKind::WlShm => {
                if self.shm_id.is_none() {
                    self.shm_id = Some(name);
                    self.commands.push(WaylandCommand::RegistryBind {
                        name,
                        iface: iface.to_string(),
                        version,
                    });
                }
            }
            RegistryHandlerKind::XdgWmBase => {
                if self.wm_base_id.is_none() {
                    self.wm_base_id = Some(name);
                    self.commands.push(WaylandCommand::RegistryBind {
                        name,
                        iface: iface.to_string(),
                        version,
                    });
                }
            }
            RegistryHandlerKind::XdgDecorationManager => {
                if self.deco_manager_id.is_none() {
                    self.deco_manager_id = Some(name);
                    self.commands.push(WaylandCommand::RegistryBind {
                        name,
                        iface: iface.to_string(),
                        version,
                    });
                }
            }
        }
    }

    /// Handles `wl_registry.global_remove` (`registry_global_remove_cb()`).
    pub fn registry_global_remove_cb(&mut self, name: u32) {
        self.events
            .push(WindowEvent::LogDebug(format!("global remove {name:3}")));

        if let Some(pos) = self.seats.iter().position(|s| s.global_name == name) {
            self.seats.remove(pos);
            return;
        }

        if let Some(pos) = self.outputs.iter().position(|o| o.global_name == name) {
            self.outputs.remove(pos);
        }
    }

    /// Attaches the pointer cursor image to the cursor surface and returns its hotspot (`window_get_cursor()`).
    pub fn window_get_cursor(&mut self) -> Option<CursorHotspot> {
        let cursor = self.cursor.as_ref()?;
        let img = cursor.images.first()?;
        let hotspot_x = img.hotspot_x;
        let hotspot_y = img.hotspot_y;
        let buffer_id = img.buffer_id;
        let width = img.width;
        let height = img.height;

        let surface_id = self.cursor_surface_id?;
        self.commands.push(WaylandCommand::SurfaceAttach {
            surface_id,
            buffer_id,
            x: 0,
            y: 0,
        });
        self.commands.push(WaylandCommand::SurfaceDamage {
            surface_id,
            x: 0,
            y: 0,
            width,
            height,
        });
        self.commands
            .push(WaylandCommand::SurfaceCommit { surface_id });

        Some(CursorHotspot {
            surface_id,
            hotspot_x,
            hotspot_y,
        })
    }

    /// Computes the next seat key-repeat timeout (`seat_next_timeout(&sys->seats)`).
    pub fn seat_next_timeout(&self) -> i32 {
        self.seats
            .iter()
            .filter_map(|s| s.timeout_ms)
            .min()
            .unwrap_or(-1)
    }

    /// Triggers seat key-repeat timeout handling (`seat_timeout(&sys->seats)`).
    pub fn seat_timeout(&mut self) {
        for seat in &mut self.seats {
            if seat.timeout_ms.is_some() {
                seat.timed_out_count = seat.timed_out_count.saturating_add(1);
            }
        }
    }

    /// Executes a single iteration of the background Wayland event loop (`Thread()`).
    ///
    /// Mirrors: flush -> compute `seat_next_timeout` -> poll -> if timed out run `seat_timeout` ->
    /// read & dispatch pending events. Returns the number of events dispatched.
    pub fn poll_step(&mut self, poll_timed_out: bool) -> usize {
        self.commands.push(WaylandCommand::DisplayFlush);
        let _timeout = self.seat_next_timeout();

        if poll_timed_out {
            self.seat_timeout();
        }

        let batch: Vec<PendingDisplayEvent> = self.pending_events.drain(..).collect();
        let count = batch.len();
        for ev in batch {
            match ev {
                PendingDisplayEvent::XdgToplevelConfigure {
                    width,
                    height,
                    states,
                } => self.xdg_toplevel_configure_cb(width, height, &states),
                PendingDisplayEvent::XdgToplevelClose => self.xdg_toplevel_close_cb(),
                PendingDisplayEvent::XdgToplevelConfigureBounds { width, height } => {
                    self.xdg_toplevel_configure_bounds_cb(width, height)
                }
                PendingDisplayEvent::XdgSurfaceConfigure { serial } => {
                    self.xdg_surface_configure_cb(serial)
                }
                PendingDisplayEvent::XdgWmBasePing { serial } => self.xdg_wm_base_ping_cb(serial),
                PendingDisplayEvent::XdgDecorationConfigure { mode } => {
                    self.xdg_toplevel_decoration_configure_cb(mode)
                }
                PendingDisplayEvent::WlShellSurfaceConfigure {
                    edges,
                    width,
                    height,
                } => self.wl_shell_surface_configure_cb(edges, width, height),
                PendingDisplayEvent::WlShellSurfacePing { serial } => {
                    self.wl_shell_surface_ping_cb(serial)
                }
                PendingDisplayEvent::WlShellSurfacePopupDone => {
                    self.wl_shell_surface_popup_done_cb()
                }
                PendingDisplayEvent::GlobalAdd {
                    name,
                    iface,
                    version,
                } => self.registry_global_cb(name, &iface, version),
                PendingDisplayEvent::GlobalRemove { name } => {
                    self.registry_global_remove_cb(name)
                }
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_handlers_are_sorted_and_searchable() {
        for pair in GLOBAL_HANDLERS_XDG.windows(2) {
            assert!(pair[0].iface < pair[1].iface);
        }
        for pair in GLOBAL_HANDLERS_WL.windows(2) {
            assert!(pair[0].iface < pair[1].iface);
        }

        let wm = find_global_handler(ShellProtocol::XdgShell, "xdg_wm_base")
            .expect("xdg_wm_base should be present");
        assert_eq!(wm.max_version, VLC_XDG_WM_BASE_VERSION);

        assert!(find_global_handler(ShellProtocol::XdgShell, "wl_shell").is_none());
        let wl = find_global_handler(ShellProtocol::WlShell, "wl_shell")
            .expect("wl_shell should be present in WlShell mode");
        assert_eq!(wl.max_version, 1);
    }

    #[test]
    fn open_enable_and_configure_size_precedence() {
        let mut env = WindowOpenEnv::new();
        env.vars.insert(
            CFG_VIDEO_TITLE.to_string(),
            VlcValue::String("Custom Player".to_string()),
        );
        env.vars
            .insert(CFG_APP_ID.to_string(), VlcValue::String("org.videolan.VLC".to_string()));

        let mut win = WaylandShellWindow::open(ShellProtocol::XdgShell, &env)
            .expect("open should succeed with default globals");
        assert!(win.is_open());
        assert_eq!(win.title, "Custom Player");
        assert_eq!(win.app_id.as_deref(), Some("org.videolan.VLC"));

        let cfg = VlcWindowCfg {
            is_fullscreen: false,
            is_decorated: true,
            width: 1280,
            height: 720,
        };
        win.enable(&cfg, None).expect("enable should succeed");
        assert!(win.commands.contains(&WaylandCommand::DecorationSetMode {
            mode: DecorationMode::ServerSide
        }));
        assert!(win.events.contains(&WindowEvent::Resized {
            width: 1280,
            height: 720,
            ack_serial: None,
        }));

        // Configure bounds clamp requested size when wm size is 0x0
        win.xdg_toplevel_configure_bounds_cb(1024, 600);
        win.xdg_toplevel_configure_cb(0, 0, &[]);
        win.xdg_surface_configure_cb(42);
        assert!(win.wm.is_configured());
        assert!(win.events.contains(&WindowEvent::Resized {
            width: 1024,
            height: 600,
            ack_serial: Some(42),
        }));
        assert!(win
            .commands
            .contains(&WaylandCommand::XdgSurfaceAckConfigure { serial: 42 }));

        // Non-zero wm size overrides bounds and set size, and fullscreen state is reported
        win.xdg_toplevel_configure_cb(1920, 1080, &[XdgToplevelState::Fullscreen.to_raw()]);
        win.xdg_surface_configure_cb(43);
        assert!(win.events.contains(&WindowEvent::Fullscreen(None)));
        assert!(win.events.contains(&WindowEvent::Resized {
            width: 1920,
            height: 1080,
            ack_serial: Some(43),
        }));

        win.close();
        assert!(!win.is_open());
    }

    #[test]
    fn cursor_ping_and_global_removal() {
        let env = WindowOpenEnv::new();
        let mut win = WaylandShellWindow::open(ShellProtocol::XdgShell, &env).unwrap();

        let hotspot = win
            .window_get_cursor()
            .expect("default cursor should be loaded");
        assert_eq!(hotspot.hotspot_x, 4);
        assert_eq!(hotspot.hotspot_y, 4);

        win.pending_events
            .push(PendingDisplayEvent::XdgWmBasePing { serial: 99 });
        win.pending_events
            .push(PendingDisplayEvent::GlobalRemove { name: 6 }); // seat
        win.pending_events
            .push(PendingDisplayEvent::GlobalRemove { name: 5 }); // output
        win.pending_events
            .push(PendingDisplayEvent::XdgToplevelClose);

        let dispatched = win.poll_step(false);
        assert_eq!(dispatched, 4);
        assert!(win
            .commands
            .contains(&WaylandCommand::XdgWmBasePong { serial: 99 }));
        assert!(win.seats.is_empty());
        assert!(win.outputs.is_empty());
        assert!(win.events.contains(&WindowEvent::Closed));
    }

    #[test]
    fn wl_shell_rejects_decorations_and_handles_timeout() {
        let mut env = WindowOpenEnv::new();
        env.available_globals = vec![
            (1, "wl_compositor".to_string(), 2),
            (2, "wl_shell".to_string(), 1),
        ];
        let mut win = WaylandShellWindow::open(ShellProtocol::WlShell, &env).unwrap();
        let err = win
            .enable(
                &VlcWindowCfg {
                    is_fullscreen: false,
                    is_decorated: true,
                    width: 640,
                    height: 480,
                },
                None,
            )
            .expect_err("wl_shell must reject server-side decorations");
        assert!(matches!(err, VlcError::Generic(_)));

        // Non-blocking timeout check returns Timeout when not yet configured
        let wait_err = win
            .wm
            .wait_configured(Duration::from_millis(1))
            .expect_err("unconfigured wm should time out");
        assert_eq!(wait_err, VlcError::Timeout);
    }
}
