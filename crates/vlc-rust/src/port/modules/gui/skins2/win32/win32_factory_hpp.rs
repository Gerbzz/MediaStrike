//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_factory.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/win32/win32_factory.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (VLC media player)

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::Path;

use crate::prelude::*;

/// Win32 `WM_APP` base message identifier (`0x8000`).
pub const WM_APP: u32 = 0x8000;
/// Custom notification message used for the Windows system tray icon (`WM_APP + 1`).
pub const MY_WM_TRAYACTION: u32 = WM_APP + 1;

/// Win32 system command message (`WM_SYSCOMMAND`).
pub const WM_SYSCOMMAND: u32 = 0x0112;
/// Win32 left mouse button down message (`WM_LBUTTONDOWN`).
pub const WM_LBUTTONDOWN: u32 = 0x0201;
/// Win32 right mouse button down message (`WM_RBUTTONDOWN`).
pub const WM_RBUTTONDOWN: u32 = 0x0204;
/// Win32 left mouse button double-click message (`WM_LBUTTONDBLCLK`).
pub const WM_LBUTTONDBLCLK: u32 = 0x0203;

/// System command mask (`wParam & 0xFFF0`) for `WM_SYSCOMMAND`.
pub const SYSCOMMAND_MASK: usize = 0xFFF0;
/// System command `SC_MINIMIZE`.
pub const SC_MINIMIZE: usize = 0xF020;
/// System command `SC_CLOSE`.
pub const SC_CLOSE: usize = 0xF060;
/// System command `SC_RESTORE`.
pub const SC_RESTORE: usize = 0xF120;

/// Win32 extended window style `WS_EX_TOOLWINDOW`.
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
/// Win32 extended window style `WS_EX_APPWINDOW`.
pub const WS_EX_APPWINDOW: u32 = 0x0004_0000;
/// Win32 extended window style `WS_EX_LAYERED`.
pub const WS_EX_LAYERED: u32 = 0x0008_0000;

/// `NOTIFYICONDATA` flag: `NIF_MESSAGE`.
pub const NIF_MESSAGE: u32 = 0x0000_0001;
/// `NOTIFYICONDATA` flag: `NIF_ICON`.
pub const NIF_ICON: u32 = 0x0000_0002;
/// `NOTIFYICONDATA` flag: `NIF_TIP`.
pub const NIF_TIP: u32 = 0x0000_0004;

/// Default systray icon identifier (`m_trayIcon.uID = 42` in `Win32Factory::init`).
pub const DEFAULT_TRAY_ICON_ID: u32 = 42;

/// Default Win32 directory separator (`m_dirSep`).
pub const WIN32_DIR_SEPARATOR: &str = "\\";

/// Default Win32 skin application title (`VLC Media Player`).
pub const WIN32_VLC_APP_NAME: &str = "VLC Media Player";
/// Default Win32 skin icon resource name (`VLC_ICON`).
pub const WIN32_VLC_ICON_NAME: &str = "VLC_ICON";
/// Default Win32 skin window class name (`SkinWindowClass`).
pub const WIN32_SKIN_WINDOW_CLASS: &str = "SkinWindowClass";

/// Default primary screen width used when no host display metrics are attached.
pub const DEFAULT_SCREEN_WIDTH: i32 = 1920;
/// Default primary screen height used when no host display metrics are attached.
pub const DEFAULT_SCREEN_HEIGHT: i32 = 1080;

/// Opaque Win32 window handle (`HWND`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct Hwnd(pub u64);

impl Hwnd {
    /// Null window handle.
    pub const NULL: Self = Self(0);

    /// Returns `true` if the handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Opaque Win32 module instance handle (`HINSTANCE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct Hinstance(pub u64);

impl Hinstance {
    /// Null instance handle.
    pub const NULL: Self = Self(0);

    /// Returns `true` if the handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Opaque Win32 monitor handle (`HMONITOR`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct Hmonitor(pub u64);

impl Hmonitor {
    /// Null monitor handle.
    pub const NULL: Self = Self(0);

    /// Returns `true` if the handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Opaque Win32 device context handle (`HDC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct Hdc(pub u64);

impl Hdc {
    /// Null device context handle.
    pub const NULL: Self = Self(0);

    /// Returns `true` if the handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Opaque Win32 icon handle (`HICON`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct Hicon(pub u64);

/// Cursor shapes exposed by `OSFactory::CursorType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CursorType {
    /// Standard default pointer arrow (`kDefaultArrow`).
    #[default]
    DefaultArrow,
    /// Vertical north-south resize cursor (`kResizeNS`).
    ResizeNS,
    /// Horizontal west-east resize cursor (`kResizeWE`).
    ResizeWE,
    /// Diagonal north-west to south-east resize cursor (`kResizeNWSE`).
    ResizeNWSE,
    /// Diagonal north-east to south-west resize cursor (`kResizeNESW`).
    ResizeNESW,
    /// Hidden / blank cursor (`kNoCursor`).
    NoCursor,
}

impl CursorType {
    /// Returns the corresponding Win32 standard cursor resource identifier name.
    pub const fn win32_cursor_name(self) -> Option<&'static str> {
        match self {
            Self::DefaultArrow => Some("IDC_ARROW"),
            Self::ResizeNS => Some("IDC_SIZENS"),
            Self::ResizeWE => Some("IDC_SIZEWE"),
            Self::ResizeNWSE => Some("IDC_SIZENWSE"),
            Self::ResizeNESW => Some("IDC_SIZENESW"),
            Self::NoCursor => None,
        }
    }
}

/// Window categories mirroring `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Rectangle coordinates mirroring `SkinsRect` / Win32 `RECT`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinsRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl SkinsRect {
    /// Constructs a new `SkinsRect` from edge coordinates.
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Returns the rectangle width (`right - left`).
    pub const fn width(self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    /// Returns the rectangle height (`bottom - top`).
    pub const fn height(self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }

    /// Returns `true` if `(x, y)` lies within `[left, right) x [top, bottom)`.
    pub const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// Pure-Rust representation of Win32 `NOTIFYICONDATA` (`m_trayIcon`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NotifyIconData {
    pub cb_size: usize,
    pub hwnd: Hwnd,
    pub u_id: u32,
    pub u_flags: u32,
    pub u_callback_message: u32,
    pub h_icon: Hicon,
    pub sz_tip: String,
    pub added_to_tray: bool,
}

impl Default for NotifyIconData {
    fn default() -> Self {
        Self {
            cb_size: std::mem::size_of::<Self>(),
            hwnd: Hwnd::NULL,
            u_id: 0,
            u_flags: 0,
            u_callback_message: 0,
            h_icon: Hicon(0),
            sz_tip: String::new(),
            added_to_tray: false,
        }
    }
}

/// Monitor descriptor stored for `m_monitorList` and `getMonitorInfo` / `getWorkArea`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Win32MonitorInfo {
    pub handle: Hmonitor,
    pub monitor_rect: SkinsRect,
    pub work_rect: SkinsRect,
}

impl Win32MonitorInfo {
    /// Creates a monitor descriptor with explicit display and work-area rectangles.
    pub const fn new(handle: Hmonitor, monitor_rect: SkinsRect, work_rect: SkinsRect) -> Self {
        Self {
            handle,
            monitor_rect,
            work_rect,
        }
    }
}

/// Interface thread context mirroring `intf_thread_t` for `Win32Factory`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IntfThread {
    pub id: u64,
    pub name: String,
    pub systray_enabled: bool,
    pub taskbar_enabled: bool,
    pub user_data_dir: Option<String>,
    pub pkg_data_dir: Option<String>,
    pub quit_requested: bool,
}

impl Default for IntfThread {
    fn default() -> Self {
        Self {
            id: 1,
            name: String::from("skins2"),
            systray_enabled: true,
            taskbar_enabled: true,
            user_data_dir: None,
            pkg_data_dir: None,
            quit_requested: false,
        }
    }
}

impl IntfThread {
    /// Creates an interface thread handle with the specified id and name.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            ..Self::default()
        }
    }
}

/// Command callback interface mirroring `CmdGeneric` for `createOSTimer`.
pub trait CmdGeneric: fmt::Debug {
    /// Returns the command type identifier.
    fn get_type(&self) -> &str;

    /// Executes the command.
    fn execute(&mut self);
}

/// Concrete `CmdGeneric` implementation useful for timers and tests.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NamedCommand {
    pub kind: String,
    pub executions: u64,
}

impl NamedCommand {
    /// Creates a new named command.
    pub fn new(kind: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            executions: 0,
        }
    }
}

impl CmdGeneric for NamedCommand {
    fn get_type(&self) -> &str {
        &self.kind
    }

    fn execute(&mut self) {
        self.executions = self.executions.saturating_add(1);
    }
}

/// Generic skin window descriptor (`GenericWindow`) stored in `Win32Factory::m_windowMap`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericWindow {
    pub id: u64,
    pub hwnd: Hwnd,
    pub window_type: WindowType,
    pub rect: SkinsRect,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub visible: bool,
}

impl GenericWindow {
    /// Constructs a new `GenericWindow` descriptor.
    pub const fn new(
        id: u64,
        window_type: WindowType,
        rect: SkinsRect,
        drag_drop: bool,
        play_on_drop: bool,
    ) -> Self {
        Self {
            id,
            hwnd: Hwnd::NULL,
            window_type,
            rect,
            drag_drop,
            play_on_drop,
            visible: false,
        }
    }
}

/// Win32 graphics surface (`Win32Graphics` / `OSGraphics`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Win32Graphics {
    pub width: i32,
    pub height: i32,
    pub pixels_bgra: Vec<u8>,
}

impl Win32Graphics {
    /// Creates a Win32 offscreen BGRA graphics buffer of `width x height`.
    pub fn try_new(width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "Win32Graphics dimensions must be non-negative: {width}x{height}"
            )));
        }
        let pixels = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            width,
            height,
            pixels_bgra: vec![0; pixels],
        })
    }
}

/// Win32 event loop singleton (`Win32Loop` / `OSLoop`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Win32Loop {
    pub running: bool,
    pub exited: bool,
    pub dispatched_events: u64,
}

impl Win32Loop {
    /// Creates a new idle Win32 event loop state.
    pub const fn new() -> Self {
        Self {
            running: false,
            exited: false,
            dispatched_events: 0,
        }
    }

    /// Processes a single dispatched Win32 window message.
    pub fn process_event(&mut self, _hwnd: Hwnd, _msg: u32, _w_param: usize, _l_param: isize) -> isize {
        self.dispatched_events = self.dispatched_events.saturating_add(1);
        0
    }

    /// Marks the loop as exited.
    pub fn exit(&mut self) {
        self.running = false;
        self.exited = true;
    }
}

/// Win32 timer object (`Win32Timer` / `OSTimer`).
#[derive(Debug)]
pub struct Win32Timer {
    pub parent_window: Hwnd,
    pub interval: VlcTick,
    pub one_shot: bool,
    pub active: bool,
    pub command_type: String,
    command: Box<dyn CmdGeneric>,
}

impl Win32Timer {
    /// Creates a new `Win32Timer` bound to `parent_window` and `command`.
    pub fn new(parent_window: Hwnd, command: Box<dyn CmdGeneric>) -> Self {
        let command_type = command.get_type().to_owned();
        Self {
            parent_window,
            interval: VLC_TICK_INVALID,
            one_shot: false,
            active: false,
            command_type,
            command,
        }
    }

    /// Starts the timer with `interval` and `one_shot` mode.
    pub fn start(&mut self, interval: VlcTick, one_shot: bool) -> VlcResult<()> {
        if interval <= 0 {
            return Err(VlcError::InvalidArg(
                "timer interval must be positive".to_owned(),
            ));
        }
        self.interval = interval;
        self.one_shot = one_shot;
        self.active = true;
        Ok(())
    }

    /// Stops the timer.
    pub fn stop(&mut self) {
        self.active = false;
    }

    /// Fires the timer callback if active.
    pub fn trigger(&mut self) -> bool {
        if !self.active {
            return false;
        }
        self.command.execute();
        if self.one_shot {
            self.active = false;
        }
        true
    }
}

/// Win32 window implementation (`Win32Window` / `OSWindow`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Win32Window {
    pub handle: Hwnd,
    pub instance: Hinstance,
    pub parent_window: Hwnd,
    pub owner_window: Option<Hwnd>,
    pub window_type: WindowType,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub rect: SkinsRect,
    pub visible: bool,
}

/// Win32 tooltip implementation (`Win32Tooltip` / `OSTooltip`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Win32Tooltip {
    pub instance: Hinstance,
    pub parent_window: Hwnd,
    pub visible: bool,
    pub text: String,
    pub left: i32,
    pub top: i32,
}

/// Win32 popup menu implementation (`Win32Popup` / `OSPopup`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Win32Popup {
    pub target_window: Hwnd,
    pub items: Vec<(u32, String)>,
}

/// Abstract OS factory interface mirrored from `OSFactory` (`src/os_factory.hpp`).
pub trait OsFactory {
    /// Initializes the OS factory (`init`).
    fn init(&mut self) -> bool;

    /// Instantiates an `OSGraphics` surface (`createOSGraphics`).
    fn create_os_graphics(&mut self, width: i32, height: i32) -> VlcResult<Win32Graphics>;

    /// Returns the singleton `OSLoop` (`getOSLoop`).
    fn get_os_loop(&mut self) -> &mut Win32Loop;

    /// Destroys the singleton `OSLoop` (`destroyOSLoop`).
    fn destroy_os_loop(&mut self);

    /// Minimizes all skin windows (`minimize`).
    fn minimize(&mut self);

    /// Restores minimized skin windows (`restore`).
    fn restore(&mut self);

    /// Adds the tray icon (`addInTray`).
    fn add_in_tray(&mut self);

    /// Removes the tray icon (`removeFromTray`).
    fn remove_from_tray(&mut self);

    /// Shows the task in the taskbar (`addInTaskBar`).
    fn add_in_task_bar(&mut self);

    /// Removes the task from the taskbar (`removeFromTaskBar`).
    fn remove_from_task_bar(&mut self);

    /// Instantiates an `OSTimer` with the given command (`createOSTimer`).
    fn create_os_timer(&mut self, cmd: Box<dyn CmdGeneric>) -> Win32Timer;

    /// Instantiates an `OSWindow` (`createOSWindow`).
    fn create_os_window(
        &mut self,
        window: &mut GenericWindow,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<&Win32Window>,
        window_type: WindowType,
    ) -> Win32Window;

    /// Instantiates an `OSTooltip` (`createOSTooltip`).
    fn create_os_tooltip(&mut self) -> Win32Tooltip;

    /// Instantiates an `OSPopup` (`createOSPopup`).
    fn create_os_popup(&mut self) -> Option<Win32Popup>;

    /// Returns the directory separator (`getDirSeparator`).
    fn get_dir_separator(&self) -> &str;

    /// Returns the resource search path list (`getResourcePath`).
    fn get_resource_path(&self) -> &[String];

    /// Returns the primary screen width (`getScreenWidth`).
    fn get_screen_width(&self) -> i32;

    /// Returns the primary screen height (`getScreenHeight`).
    fn get_screen_height(&self) -> i32;

    /// Queries monitor geometry for a window (`getMonitorInfo(OSWindow*, ...)`).
    fn get_monitor_info_for_window(&self, window: &Win32Window) -> (i32, i32, i32, i32);

    /// Queries monitor geometry by 0-based screen index (`getMonitorInfo(int, ...)`).
    fn get_monitor_info_by_index(&self, num_screen: usize) -> (i32, i32, i32, i32);

    /// Returns the work area (monitor area excluding taskbars) (`getWorkArea`).
    fn get_work_area(&self, window: &GenericWindow) -> SkinsRect;

    /// Returns the current cursor position (`getMousePos`).
    fn get_mouse_pos(&self) -> (i32, i32);

    /// Changes the active cursor shape (`changeCursor`).
    fn change_cursor(&self, cursor_type: CursorType);

    /// Deletes a directory recursively (`rmDir`).
    fn rm_dir(&mut self, path: &str) -> VlcResult<()>;
}

/// Outcome recorded when `Win32Factory::win32_proc` handles a window message.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Win32ProcResult {
    /// Message handled directly by `Win32Factory` (returns `0`).
    Handled(isize),
    /// Dispatched to `Win32Loop::process_event`.
    DispatchedToLoop(isize),
    /// Delegated to `DefWindowProc`.
    DefaultProc(isize),
}

impl Win32ProcResult {
    /// Converts the structured outcome into a raw Win32 `LRESULT`.
    pub const fn lresult(self) -> isize {
        match self {
            Self::Handled(v) | Self::DispatchedToLoop(v) | Self::DefaultProc(v) => v,
        }
    }
}

/// Win32 concrete implementation of `OSFactory` (`Win32Factory` in `win32_factory.hpp`).
///
/// Mirrors every public and private member of upstream `Win32Factory`:
/// - `m_windowMap`: ordered map from `HWND` to `GenericWindow`
/// - `m_hInst`: instance handle (`HINSTANCE`)
/// - `m_hParentWindow`: invisible/layered owner window handle (`HWND`)
/// - `m_trayIcon`: system tray `NOTIFYICONDATA`
/// - `m_dirSep`: `"\\"`
/// - `m_resourcePath`: ordered skin resource search paths
/// - `m_monitorList`: enumerated display monitors (`HMONITOR` + rects)
#[derive(Debug)]
pub struct Win32Factory {
    intf: IntfThread,
    /// Map to find the `GenericWindow` associated with a `Win32Window` (`m_windowMap`).
    pub window_map: BTreeMap<Hwnd, GenericWindow>,
    /// Handle of the module instance (`m_hInst`).
    h_inst: Hinstance,
    /// Handle of the parent window (`m_hParentWindow`).
    h_parent_window: Hwnd,
    /// Extended style flags of the parent window (`GWL_EXSTYLE`).
    parent_ex_style: u32,
    /// Whether the parent window is minimized.
    parent_minimized: bool,
    /// Whether the parent window is visible.
    parent_visible: bool,
    /// Structure for the system tray (`m_trayIcon`).
    tray_icon: NotifyIconData,
    /// Directory separator (`m_dirSep`).
    dir_sep: String,
    /// Resource path (`m_resourcePath`).
    resource_path: Vec<String>,
    /// Monitors detected (`m_monitorList`).
    monitor_list: Vec<Win32MonitorInfo>,
    /// Singleton event loop instance (`Win32Loop`).
    os_loop: Option<Win32Loop>,
    /// Monotonic handle allocator for simulated Win32 windows/monitors.
    next_hwnd: u64,
    /// Primary screen dimensions (`SM_CXSCREEN` / `SM_CYSCREEN`).
    screen_width: i32,
    screen_height: i32,
    /// Cached pointer coordinates returned by `get_mouse_pos`.
    mouse_pos: (i32, i32),
    /// Currently selected cursor (`changeCursor` is `const` in upstream C++).
    active_cursor: Cell<CursorType>,
    /// Whether OLE drag-and-drop has been initialized.
    ole_initialized: bool,
    /// Whether initialization succeeded.
    initialized: bool,
    /// Count of popup raise / show / hide / restore UI actions triggered via `Win32Proc`.
    pub tray_action_events: Vec<u32>,
}

impl Win32Factory {
    /// Constructs a new `Win32Factory` bound to `intf` (`Win32Factory::Win32Factory`).
    pub fn new(intf: IntfThread) -> Self {
        Self {
            intf,
            window_map: BTreeMap::new(),
            h_inst: Hinstance::NULL,
            h_parent_window: Hwnd::NULL,
            parent_ex_style: WS_EX_TOOLWINDOW,
            parent_minimized: false,
            parent_visible: false,
            tray_icon: NotifyIconData::default(),
            dir_sep: WIN32_DIR_SEPARATOR.to_owned(),
            resource_path: Vec::new(),
            monitor_list: Vec::new(),
            os_loop: None,
            next_hwnd: 1,
            screen_width: DEFAULT_SCREEN_WIDTH,
            screen_height: DEFAULT_SCREEN_HEIGHT,
            mouse_pos: (0, 0),
            active_cursor: Cell::new(CursorType::DefaultArrow),
            ole_initialized: false,
            initialized: false,
            tray_action_events: Vec::new(),
        }
    }

    /// Returns the parent window handle (`getParentWindow`).
    pub const fn get_parent_window(&self) -> Hwnd {
        self.h_parent_window
    }

    /// Returns the module instance handle (`m_hInst`).
    pub const fn instance_handle(&self) -> Hinstance {
        self.h_inst
    }

    /// Returns a read-only reference to the tray icon descriptor (`m_trayIcon`).
    pub const fn tray_icon(&self) -> &NotifyIconData {
        &self.tray_icon
    }

    /// Returns the parent window extended style (`GWL_EXSTYLE`).
    pub const fn parent_ex_style(&self) -> u32 {
        self.parent_ex_style
    }

    /// Returns `true` if the parent window is currently minimized.
    pub const fn is_parent_minimized(&self) -> bool {
        self.parent_minimized
    }

    /// Returns `true` if the factory has been initialized (`init()`).
    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Returns `true` if OLE drag-and-drop is currently initialized.
    pub const fn is_ole_initialized(&self) -> bool {
        self.ole_initialized
    }

    /// Returns the most recently selected cursor (`changeCursor`).
    pub fn active_cursor(&self) -> CursorType {
        self.active_cursor.get()
    }

    /// Returns the interface thread descriptor.
    pub const fn intf(&self) -> &IntfThread {
        &self.intf
    }

    /// Updates primary screen dimensions for deterministic headless testing.
    pub fn set_screen_size(&mut self, width: i32, height: i32) {
        self.screen_width = width.max(1);
        self.screen_height = height.max(1);
    }

    /// Updates cached mouse pointer coordinates.
    pub fn set_mouse_pos(&mut self, x: i32, y: i32) {
        self.mouse_pos = (x, y);
    }

    /// Registers a display monitor in `m_monitorList`.
    pub fn add_monitor(&mut self, monitor: Win32MonitorInfo) {
        self.monitor_list.push(monitor);
    }

    /// Returns the list of detected monitors (`m_monitorList`).
    pub fn monitors(&self) -> &[Win32MonitorInfo] {
        &self.monitor_list
    }

    /// Releases OLE, tray icon, and parent window resources (mirrors `~Win32Factory`).
    pub fn shutdown(&mut self) {
        self.ole_initialized = false;
        self.remove_from_tray();
        self.h_parent_window = Hwnd::NULL;
        self.parent_visible = false;
        self.window_map.clear();
        self.initialized = false;
    }

    /// Windows procedure callback (`Win32Factory::Win32Proc`).
    ///
    /// Handles:
    /// - `m_hParentWindow` `WM_SYSCOMMAND`: `SC_CLOSE` (requests quit), `SC_MINIMIZE`, `SC_RESTORE`
    /// - `m_hParentWindow` `MY_WM_TRAYACTION`: `WM_LBUTTONDOWN`, `WM_RBUTTONDOWN`, `WM_LBUTTONDBLCLK`
    /// - Child windows present in `m_windowMap`: forwards to `Win32Loop::process_event`
    /// - Otherwise falls through to `DefWindowProc` (`Win32ProcResult::DefaultProc(0)`).
    pub fn win32_proc(
        factory: Option<&mut Win32Factory>,
        hwnd: Hwnd,
        u_msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> Win32ProcResult {
        let Some(factory) = factory else {
            return Win32ProcResult::DefaultProc(0);
        };

        if hwnd == factory.get_parent_window() && !hwnd.is_null() {
            if u_msg == WM_SYSCOMMAND {
                let cmd = w_param & SYSCOMMAND_MASK;
                if cmd == SC_CLOSE {
                    factory.intf.quit_requested = true;
                    return Win32ProcResult::Handled(0);
                } else if cmd == SC_MINIMIZE {
                    factory.minimize();
                    return Win32ProcResult::Handled(0);
                } else if cmd == SC_RESTORE {
                    factory.restore();
                    return Win32ProcResult::Handled(0);
                }
            } else if u_msg == MY_WM_TRAYACTION {
                let mouse_msg = (l_param as u64 & 0xFFFF_FFFF) as u32;
                if matches!(
                    mouse_msg,
                    WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_LBUTTONDBLCLK
                ) {
                    factory.tray_action_events.push(mouse_msg);
                    if mouse_msg == WM_LBUTTONDBLCLK {
                        factory.restore();
                    }
                    return Win32ProcResult::Handled(0);
                }
            }
        } else if factory.window_map.contains_key(&hwnd) {
            let os_loop = factory.get_os_loop();
            let res = os_loop.process_event(hwnd, u_msg, w_param, l_param);
            return Win32ProcResult::DispatchedToLoop(res);
        }

        Win32ProcResult::DefaultProc(0)
    }

    /// Monitor enumeration callback (`Win32Factory::MonitorEnumProc`).
    ///
    /// Appends `h_monitor` (and `lprc_monitor` when supplied) to `monitor_list` and returns `true` (`TRUE`).
    pub fn monitor_enum_proc(
        h_monitor: Hmonitor,
        _hdc_monitor: Hdc,
        lprc_monitor: Option<SkinsRect>,
        monitor_list: &mut Vec<Win32MonitorInfo>,
    ) -> bool {
        let rect = lprc_monitor.unwrap_or_else(|| {
            SkinsRect::new(0, 0, DEFAULT_SCREEN_WIDTH, DEFAULT_SCREEN_HEIGHT)
        });
        monitor_list.push(Win32MonitorInfo::new(h_monitor, rect, rect));
        true
    }

    fn alloc_hwnd(&mut self) -> Hwnd {
        let h = Hwnd(self.next_hwnd);
        self.next_hwnd = self.next_hwnd.saturating_add(1);
        h
    }

    fn build_default_resource_paths(&mut self) {
        self.resource_path.clear();
        if let Some(ref user_dir) = self.intf.user_data_dir {
            self.resource_path
                .push(format!("{user_dir}{}skins", self.dir_sep));
        }
        if let Some(ref pkg_dir) = self.intf.pkg_data_dir {
            self.resource_path
                .push(format!("{pkg_dir}{}skins", self.dir_sep));
            self.resource_path
                .push(format!("{pkg_dir}{}skins2", self.dir_sep));
            self.resource_path
                .push(format!("{pkg_dir}{}share{}skins", self.dir_sep, self.dir_sep));
            self.resource_path.push(format!(
                "{pkg_dir}{}share{}skins2",
                self.dir_sep, self.dir_sep
            ));
        }
    }
}

impl Drop for Win32Factory {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl OsFactory for Win32Factory {
    fn init(&mut self) -> bool {
        self.h_inst = Hinstance(1);
        if self.h_parent_window.is_null() {
            self.h_parent_window = self.alloc_hwnd();
        }
        self.parent_ex_style = WS_EX_TOOLWINDOW | WS_EX_LAYERED;
        self.parent_visible = true;
        self.parent_minimized = false;

        self.tray_icon = NotifyIconData {
            cb_size: std::mem::size_of::<NotifyIconData>(),
            hwnd: self.h_parent_window,
            u_id: DEFAULT_TRAY_ICON_ID,
            u_flags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            u_callback_message: MY_WM_TRAYACTION,
            h_icon: Hicon(1),
            sz_tip: WIN32_VLC_APP_NAME.to_owned(),
            added_to_tray: false,
        };

        if self.intf.systray_enabled {
            self.add_in_tray();
        }
        if self.intf.taskbar_enabled {
            self.add_in_task_bar();
        }

        self.ole_initialized = true;
        self.build_default_resource_paths();

        if self.monitor_list.is_empty() {
            let primary_rect = SkinsRect::new(0, 0, self.screen_width, self.screen_height);
            Self::monitor_enum_proc(
                Hmonitor(1),
                Hdc::NULL,
                Some(primary_rect),
                &mut self.monitor_list,
            );
        }

        self.initialized = true;
        true
    }

    fn create_os_graphics(&mut self, width: i32, height: i32) -> VlcResult<Win32Graphics> {
        Win32Graphics::try_new(width, height)
    }

    fn get_os_loop(&mut self) -> &mut Win32Loop {
        self.os_loop.get_or_insert_with(Win32Loop::new)
    }

    fn destroy_os_loop(&mut self) {
        self.os_loop = None;
    }

    fn minimize(&mut self) {
        self.parent_minimized = true;
    }

    fn restore(&mut self) {
        self.parent_minimized = false;
    }

    fn add_in_tray(&mut self) {
        self.tray_icon.added_to_tray = true;
    }

    fn remove_from_tray(&mut self) {
        self.tray_icon.added_to_tray = false;
    }

    fn add_in_task_bar(&mut self) {
        self.parent_ex_style = WS_EX_LAYERED | WS_EX_APPWINDOW;
        self.parent_visible = true;
    }

    fn remove_from_task_bar(&mut self) {
        self.parent_ex_style = WS_EX_LAYERED | WS_EX_TOOLWINDOW;
        self.parent_visible = true;
    }

    fn create_os_timer(&mut self, cmd: Box<dyn CmdGeneric>) -> Win32Timer {
        Win32Timer::new(self.h_parent_window, cmd)
    }

    fn create_os_window(
        &mut self,
        window: &mut GenericWindow,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<&Win32Window>,
        window_type: WindowType,
    ) -> Win32Window {
        let hwnd = self.alloc_hwnd();
        window.hwnd = hwnd;
        window.window_type = window_type;
        window.drag_drop = drag_drop;
        window.play_on_drop = play_on_drop;
        self.window_map.insert(hwnd, window.clone());

        Win32Window {
            handle: hwnd,
            instance: self.h_inst,
            parent_window: self.h_parent_window,
            owner_window: parent.map(|p| p.handle),
            window_type,
            drag_drop,
            play_on_drop,
            rect: window.rect,
            visible: window.visible,
        }
    }

    fn create_os_tooltip(&mut self) -> Win32Tooltip {
        Win32Tooltip {
            instance: self.h_inst,
            parent_window: self.h_parent_window,
            visible: false,
            text: String::new(),
            left: 0,
            top: 0,
        }
    }

    fn create_os_popup(&mut self) -> Option<Win32Popup> {
        let (&first_hwnd, _) = self.window_map.iter().next()?;
        Some(Win32Popup {
            target_window: first_hwnd,
            items: Vec::new(),
        })
    }

    fn get_dir_separator(&self) -> &str {
        &self.dir_sep
    }

    fn get_resource_path(&self) -> &[String] {
        &self.resource_path
    }

    fn get_screen_width(&self) -> i32 {
        self.screen_width
    }

    fn get_screen_height(&self) -> i32 {
        self.screen_height
    }

    fn get_monitor_info_for_window(&self, window: &Win32Window) -> (i32, i32, i32, i32) {
        let cx = window.rect.left.saturating_add(window.rect.width() / 2);
        let cy = window.rect.top.saturating_add(window.rect.height() / 2);
        if let Some(m) = self
            .monitor_list
            .iter()
            .find(|m| m.monitor_rect.contains(cx, cy))
            .or_else(|| self.monitor_list.first())
        {
            (
                m.monitor_rect.left,
                m.monitor_rect.top,
                m.monitor_rect.width(),
                m.monitor_rect.height(),
            )
        } else {
            (0, 0, self.screen_width, self.screen_height)
        }
    }

    fn get_monitor_info_by_index(&self, num_screen: usize) -> (i32, i32, i32, i32) {
        if let Some(m) = self.monitor_list.get(num_screen) {
            (
                m.monitor_rect.left,
                m.monitor_rect.top,
                m.monitor_rect.width(),
                m.monitor_rect.height(),
            )
        } else {
            (0, 0, self.screen_width, self.screen_height)
        }
    }

    fn get_work_area(&self, window: &GenericWindow) -> SkinsRect {
        let cx = window.rect.left.saturating_add(window.rect.width() / 2);
        let cy = window.rect.top.saturating_add(window.rect.height() / 2);
        if let Some(m) = self
            .monitor_list
            .iter()
            .find(|m| m.monitor_rect.contains(cx, cy))
            .or_else(|| self.monitor_list.first())
        {
            m.work_rect
        } else {
            SkinsRect::new(0, 0, self.screen_width, self.screen_height)
        }
    }

    fn get_mouse_pos(&self) -> (i32, i32) {
        self.mouse_pos
    }

    fn change_cursor(&self, cursor_type: CursorType) {
        self.active_cursor.set(cursor_type);
    }

    fn rm_dir(&mut self, path: &str) -> VlcResult<()> {
        let p = Path::new(path);
        if !p.exists() {
            return Ok(());
        }
        fs::remove_dir_all(p).map_err(|e| VlcError::Io(format!("rm_dir({path}) failed: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_configures_parent_tray_taskbar_and_paths() {
        let mut intf = IntfThread::new(7, "skins2");
        intf.user_data_dir = Some(String::from("C:\\Users\\VLC\\AppData"));
        intf.pkg_data_dir = Some(String::from("C:\\Program Files\\VideoLAN\\VLC"));

        let mut factory = Win32Factory::new(intf);
        assert_eq!(factory.get_dir_separator(), "\\");
        assert!(factory.get_parent_window().is_null());

        assert!(factory.init());
        assert!(factory.is_initialized());
        assert!(factory.is_ole_initialized());
        assert!(!factory.get_parent_window().is_null());
        assert_eq!(factory.tray_icon().u_id, DEFAULT_TRAY_ICON_ID);
        assert_eq!(factory.tray_icon().u_callback_message, MY_WM_TRAYACTION);
        assert!(factory.tray_icon().added_to_tray);
        assert_eq!(
            factory.parent_ex_style(),
            WS_EX_LAYERED | WS_EX_APPWINDOW
        );
        assert_eq!(factory.get_resource_path().len(), 5);
        assert_eq!(
            factory.get_resource_path()[0],
            "C:\\Users\\VLC\\AppData\\skins"
        );
    }

    #[test]
    fn win32_proc_dispatches_parent_and_mapped_child_windows() {
        let mut factory = Win32Factory::new(IntfThread::default());
        assert!(factory.init());
        let parent = factory.get_parent_window();

        let mut child_desc = GenericWindow::new(
            1,
            WindowType::TopWindow,
            SkinsRect::new(100, 100, 500, 400),
            true,
            false,
        );
        let child_win =
            factory.create_os_window(&mut child_desc, true, false, None, WindowType::TopWindow);

        assert_eq!(
            Win32Factory::win32_proc(Some(&mut factory), parent, WM_SYSCOMMAND, SC_MINIMIZE, 0),
            Win32ProcResult::Handled(0)
        );
        assert!(factory.is_parent_minimized());

        assert_eq!(
            Win32Factory::win32_proc(
                Some(&mut factory),
                parent,
                MY_WM_TRAYACTION,
                0,
                WM_LBUTTONDBLCLK as isize
            ),
            Win32ProcResult::Handled(0)
        );
        assert!(!factory.is_parent_minimized());

        assert_eq!(
            Win32Factory::win32_proc(Some(&mut factory), child_win.handle, 0x000F, 0, 0),
            Win32ProcResult::DispatchedToLoop(0)
        );
        assert_eq!(factory.get_os_loop().dispatched_events, 1);

        assert_eq!(
            Win32Factory::win32_proc(Some(&mut factory), parent, WM_SYSCOMMAND, SC_CLOSE, 0),
            Win32ProcResult::Handled(0)
        );
        assert!(factory.intf().quit_requested);
    }

    #[test]
    fn monitors_work_area_cursor_and_popup_lifecycle() {
        let mut factory = Win32Factory::new(IntfThread::default());
        assert!(factory.create_os_popup().is_none());
        assert!(factory.init());

        factory.add_monitor(Win32MonitorInfo::new(
            Hmonitor(2),
            SkinsRect::new(1920, 0, 3840, 1080),
            SkinsRect::new(1920, 0, 3840, 1040),
        ));

        assert_eq!(factory.get_monitor_info_by_index(1), (1920, 0, 1920, 1080));

        let mut gwin = GenericWindow::new(
            2,
            WindowType::TopWindow,
            SkinsRect::new(2000, 100, 2400, 400),
            false,
            false,
        );
        let os_win =
            factory.create_os_window(&mut gwin, false, false, None, WindowType::TopWindow);

        assert_eq!(
            factory.get_monitor_info_for_window(&os_win),
            (1920, 0, 1920, 1080)
        );
        assert_eq!(
            factory.get_work_area(&gwin),
            SkinsRect::new(1920, 0, 3840, 1040)
        );
        let popup = factory.create_os_popup().expect("popup after window");
        assert_eq!(popup.target_window, os_win.handle);

        factory.change_cursor(CursorType::ResizeNWSE);
        assert_eq!(factory.active_cursor(), CursorType::ResizeNWSE);
        assert_eq!(
            CursorType::ResizeNWSE.win32_cursor_name(),
            Some("IDC_SIZENWSE")
        );
    }

    #[test]
    fn graphics_and_timer_validate_inputs_and_execute() {
        let mut factory = Win32Factory::new(IntfThread::default());
        factory.init();

        assert!(factory.create_os_graphics(-1, 10).is_err());
        let gfx = factory.create_os_graphics(4, 3).expect("valid graphics");
        assert_eq!(gfx.pixels_bgra.len(), 4 * 3 * 4);

        let mut timer = factory.create_os_timer(Box::new(NamedCommand::new("tick")));
        assert!(timer.start(0, true).is_err());
        timer.start(vlc_tick_from_ms(50), true).expect("start timer");
        assert!(timer.trigger());
        assert!(!timer.active);
        assert!(!timer.trigger());
    }
}
