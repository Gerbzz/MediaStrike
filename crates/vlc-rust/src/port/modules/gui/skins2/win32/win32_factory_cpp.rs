//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_factory.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/win32/win32_factory.cpp` (and `win32_factory.hpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per VideoLAN VLC licensing)
//!
//! Provides the Win32 OS factory for the `skins2` interface: hidden parent
//! window creation, window class registration, system tray icon and taskbar
//! visibility management, multi-monitor enumeration and work-area queries,
//! mouse/cursor helpers, skins resource search path assembly, Win32 window
//! procedure dispatch (`Win32Proc`), and recursive directory deletion.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::prelude::*;

/// Base application message offset (`WM_APP`).
pub const WM_APP: u32 = 0x8000;
/// Custom message for system tray notifications (`WM_APP + 1`).
pub const MY_WM_TRAYACTION: u32 = WM_APP + 1;

/// Win32 system command message (`WM_SYSCOMMAND`).
pub const WM_SYSCOMMAND: u32 = 0x0112;
/// Left mouse button down (`WM_LBUTTONDOWN`).
pub const WM_LBUTTONDOWN: isize = 0x0201;
/// Left mouse button double-click (`WM_LBUTTONDBLCLK`).
pub const WM_LBUTTONDBLCLK: isize = 0x0203;
/// Right mouse button down (`WM_RBUTTONDOWN`).
pub const WM_RBUTTONDOWN: isize = 0x0204;

/// System command mask (`wParam & 0xFFF0`).
pub const SYSCOMMAND_MASK: usize = 0xFFF0;
/// Minimize system command (`SC_MINIMIZE`).
pub const SC_MINIMIZE: usize = 0xF020;
/// Close system command (`SC_CLOSE`).
pub const SC_CLOSE: usize = 0xF060;
/// Restore system command (`SC_RESTORE`).
pub const SC_RESTORE: usize = 0xF120;

/// Window class double-click style (`CS_DBLCLKS`).
pub const CS_DBLCLKS: u32 = 0x0008;

/// Extended window style: tool window (`WS_EX_TOOLWINDOW`).
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
/// Extended window style: taskbar application window (`WS_EX_APPWINDOW`).
pub const WS_EX_APPWINDOW: u32 = 0x0004_0000;
/// Extended window style: layered window (`WS_EX_LAYERED`).
pub const WS_EX_LAYERED: u32 = 0x0008_0000;

/// Window style: pop-up window (`WS_POPUP`).
pub const WS_POPUP: u32 = 0x8000_0000;
/// Window style: system menu (`WS_SYSMENU`).
pub const WS_SYSMENU: u32 = 0x0008_0000;
/// Window style: minimize box (`WS_MINIMIZEBOX`).
pub const WS_MINIMIZEBOX: u32 = 0x0002_0000;

/// `ShowWindow` hide command (`SW_HIDE`).
pub const SW_HIDE: i32 = 0;
/// `ShowWindow` show command (`SW_SHOW`).
pub const SW_SHOW: i32 = 5;
/// `ShowWindow` minimize command (`SW_MINIMIZE`).
pub const SW_MINIMIZE: i32 = 6;
/// `ShowWindow` restore command (`SW_RESTORE`).
pub const SW_RESTORE: i32 = 9;

/// `NOTIFYICONDATA` flag: callback message valid (`NIF_MESSAGE`).
pub const NIF_MESSAGE: u32 = 0x0000_0001;
/// `NOTIFYICONDATA` flag: icon handle valid (`NIF_ICON`).
pub const NIF_ICON: u32 = 0x0000_0002;
/// `NOTIFYICONDATA` flag: tooltip text valid (`NIF_TIP`).
pub const NIF_TIP: u32 = 0x0000_0004;

/// `Shell_NotifyIcon` command: add icon (`NIM_ADD`).
pub const NIM_ADD: u32 = 0x0000_0000;
/// `Shell_NotifyIcon` command: delete icon (`NIM_DELETE`).
pub const NIM_DELETE: u32 = 0x0000_0002;

/// `GetSystemMetrics` index: primary screen width (`SM_CXSCREEN`).
pub const SM_CXSCREEN: i32 = 0;
/// `GetSystemMetrics` index: primary screen height (`SM_CYSCREEN`).
pub const SM_CYSCREEN: i32 = 1;
/// `MonitorFromWindow` fallback mode (`MONITOR_DEFAULTTONEAREST`).
pub const MONITOR_DEFAULTTONEAREST: u32 = 2;
/// `SystemParametersInfo` action: query primary work area (`SPI_GETWORKAREA`).
pub const SPI_GETWORKAREA: u32 = 0x0030;

/// `SHFileOperationW` operation: recursive delete (`FO_DELETE`).
pub const FO_DELETE: u32 = 0x0003;
/// `SHFileOperationW` flag: silent (`FOF_SILENT`).
pub const FOF_SILENT: u16 = 0x0004;
/// `SHFileOperationW` flag: no confirmation (`FOF_NOCONFIRMATION`).
pub const FOF_NOCONFIRMATION: u16 = 0x0010;
/// `SHFileOperationW` flag: no error UI (`FOF_NOERRORUI`).
pub const FOF_NOERRORUI: u16 = 0x0400;

/// Standard Win32 cursor resource IDs.
pub const IDC_ARROW: u32 = 32512;
pub const IDC_SIZENWSE: u32 = 32642;
pub const IDC_SIZENESW: u32 = 32643;
pub const IDC_SIZEWE: u32 = 32644;
pub const IDC_SIZENS: u32 = 32645;

/// Default window caption for the hidden parent window and tray tooltip.
pub const VLC_WINDOW_TITLE: &str = "VLC Media Player";
/// Resource identifier for the VLC application icon.
pub const VLC_ICON_NAME: &str = "VLC_ICON";
/// Registered Win32 window class name for skins2 windows.
pub const VLC_WINDOW_CLASS: &str = "SkinWindowClass";
/// Tray icon identifier (`m_trayIcon.uID = 42`).
pub const TRAY_ICON_UID: u32 = 42;
/// Windows directory separator used by `Win32Factory`.
pub const WIN32_DIR_SEPARATOR: &str = "\\";
/// Initial off-screen X coordinate of the hidden parent window.
pub const PARENT_WINDOW_INITIAL_X: i32 = -200;
/// Initial off-screen Y coordinate of the hidden parent window.
pub const PARENT_WINDOW_INITIAL_Y: i32 = -200;

/// Opaque Win32 window handle (`HWND`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct Hwnd(pub u64);

/// Opaque Win32 module instance handle (`HINSTANCE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct HInstance(pub u64);

/// Opaque Win32 display monitor handle (`HMONITOR`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct HMonitor(pub u64);

/// Opaque Win32 cursor handle (`HCURSOR`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct HCursor(pub u64);

/// Opaque Win32 icon handle (`HICON`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct HIcon(pub u64);

/// Cursor types defined by `OSFactory::CursorType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CursorType {
    #[default]
    DefaultArrow,
    ResizeNs,
    ResizeWe,
    ResizeNwse,
    ResizeNesw,
    NoCursor,
}

impl CursorType {
    /// Returns the Win32 standard cursor resource identifier (`IDC_*`), or
    /// `None` for `NoCursor`.
    pub const fn cursor_resource_id(self) -> Option<u32> {
        match self {
            Self::DefaultArrow => Some(IDC_ARROW),
            Self::ResizeNwse => Some(IDC_SIZENWSE),
            Self::ResizeNs => Some(IDC_SIZENS),
            Self::ResizeWe => Some(IDC_SIZEWE),
            Self::ResizeNesw => Some(IDC_SIZENESW),
            Self::NoCursor => None,
        }
    }
}

/// Window categories defined by `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Axis-aligned screen/work-area rectangle mirroring `SkinsRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinsRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl SkinsRect {
    /// Creates a new `SkinsRect` from edge coordinates.
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn left(self) -> i32 {
        self.left
    }

    pub const fn top(self) -> i32 {
        self.top
    }

    pub const fn right(self) -> i32 {
        self.right
    }

    pub const fn bottom(self) -> i32 {
        self.bottom
    }

    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }

    /// Computes intersection area in pixels^2 with another rectangle.
    pub fn intersection_area(self, other: Self) -> i64 {
        let x_overlap = (self.right.min(other.right) - self.left.max(other.left)).max(0) as i64;
        let y_overlap = (self.bottom.min(other.bottom) - self.top.max(other.top)).max(0) as i64;
        x_overlap * y_overlap
    }

    /// Computes minimum squared Euclidean distance between two rectangles.
    pub fn distance_sq_to(self, other: Self) -> i64 {
        let dx = if self.right < other.left {
            (other.left - self.right) as i64
        } else if other.right < self.left {
            (self.left - other.right) as i64
        } else {
            0
        };
        let dy = if self.bottom < other.top {
            (other.top - self.bottom) as i64
        } else if other.bottom < self.top {
            (self.top - other.bottom) as i64
        } else {
            0
        };
        dx * dx + dy * dy
    }
}

/// Display monitor descriptor mirroring `MONITORINFO`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MonitorInfo {
    pub handle: HMonitor,
    pub monitor_rect: SkinsRect,
    pub work_rect: SkinsRect,
    pub primary: bool,
}

impl MonitorInfo {
    /// Creates a monitor descriptor whose work area defaults to `monitor_rect`.
    pub const fn new(handle: HMonitor, monitor_rect: SkinsRect, work_rect: SkinsRect, primary: bool) -> Self {
        Self {
            handle,
            monitor_rect,
            work_rect,
            primary,
        }
    }
}

/// System tray icon state mirroring `NOTIFYICONDATA`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TrayIconData {
    pub hwnd: Hwnd,
    pub uid: u32,
    pub flags: u32,
    pub callback_message: u32,
    pub icon: Option<HIcon>,
    pub tip: String,
    pub added_in_tray: bool,
}

/// Registered Win32 window class description mirroring `WNDCLASS`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WindowClassSpec {
    pub style: u32,
    pub class_name: String,
    pub menu_name: Option<String>,
    pub cursor: Option<HCursor>,
    pub icon: Option<HIcon>,
    pub instance: HInstance,
}

/// Tracked Win32 window record for parent and child windows.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WindowRecord {
    pub hwnd: Hwnd,
    pub window_id: u64,
    pub class_name: String,
    pub title: String,
    pub style: u32,
    pub ex_style: u32,
    pub rect: SkinsRect,
    pub visible: bool,
    pub minimized: bool,
    pub user_data_attached: bool,
}

/// Graphics buffer created by `Win32Factory::createOSGraphics`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsGraphics {
    pub width: i32,
    pub height: i32,
}

/// Timer object created by `Win32Factory::createOSTimer`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsTimer {
    pub command_id: u64,
    pub parent_hwnd: Hwnd,
}

/// Window object created by `Win32Factory::createOSWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsWindow {
    pub hwnd: Hwnd,
    pub window_id: u64,
    pub instance: HInstance,
    pub parent_hwnd: Hwnd,
    pub owner_window: Option<Hwnd>,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub window_type: WindowType,
    pub rect: SkinsRect,
}

/// Tooltip object created by `Win32Factory::createOSTooltip`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsTooltip {
    pub instance: HInstance,
    pub parent_hwnd: Hwnd,
}

/// Popup menu object created by `Win32Factory::createOSPopup`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsPopup {
    pub target_hwnd: Hwnd,
}

/// Event-loop message forwarded by `Win32Proc` to `Win32Loop`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WindowMessage {
    pub hwnd: Hwnd,
    pub msg: u32,
    pub w_param: usize,
    pub l_param: isize,
}

/// Singleton Win32 event loop state (`Win32Loop`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OsLoop {
    pub active: bool,
    pub processed_events: Vec<WindowMessage>,
}

impl OsLoop {
    /// Processes a window message forwarded from `Win32Proc`.
    pub fn process_event(&mut self, hwnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> isize {
        self.processed_events.push(WindowMessage {
            hwnd,
            msg,
            w_param,
            l_param,
        });
        0
    }
}

/// Side-effect commands triggered by `Win32Proc` or `Win32Factory`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FactoryCommand {
    Quit,
    HideTooltip,
    RaiseAllWindows,
    HidePopupMenu,
    ShowPopupMenu,
    RestoreWindows,
}

/// Return status from `Win32Factory::win32_proc`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ProcOutcome {
    Handled(isize),
    ForwardedToLoop(isize),
    DefWindowProc,
}

/// Log severity level matching `msg_Dbg` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Error,
}

/// Diagnostic log entry emitted during factory operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Pure-Rust Win32 host environment configuration used by `Win32Factory`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Win32Platform {
    pub module_handle: Option<HInstance>,
    pub registered_classes: BTreeMap<String, WindowClassSpec>,
    pub allow_register_class: bool,
    pub allow_create_parent_window: bool,
    pub skins2_systray: bool,
    pub skins2_taskbar: bool,
    pub user_data_dir: Option<String>,
    pub sys_data_dir: Option<String>,
    pub monitors: Vec<MonitorInfo>,
    pub primary_screen_width: i32,
    pub primary_screen_height: i32,
    pub global_work_area: SkinsRect,
    pub cursor_pos: (i32, i32),
}

impl Default for Win32Platform {
    fn default() -> Self {
        let primary_rect = SkinsRect::new(0, 0, 1920, 1080);
        let primary_work = SkinsRect::new(0, 0, 1920, 1040);
        Self {
            module_handle: Some(HInstance(1)),
            registered_classes: BTreeMap::new(),
            allow_register_class: true,
            allow_create_parent_window: true,
            skins2_systray: false,
            skins2_taskbar: false,
            user_data_dir: None,
            sys_data_dir: None,
            monitors: vec![MonitorInfo::new(HMonitor(1), primary_rect, primary_work, true)],
            primary_screen_width: 1920,
            primary_screen_height: 1080,
            global_work_area: primary_work,
            cursor_pos: (0, 0),
        }
    }
}

/// Win32 implementation of the `skins2` `OSFactory`.
#[derive(Debug, Clone)]
pub struct Win32Factory {
    platform: Win32Platform,
    h_inst: Option<HInstance>,
    h_parent_window: Option<Hwnd>,
    parent_window_state: Option<WindowRecord>,
    tray_icon: TrayIconData,
    dir_sep: String,
    resource_path: Vec<String>,
    monitor_list: Vec<HMonitor>,
    window_map: BTreeMap<Hwnd, WindowRecord>,
    os_loop: Option<OsLoop>,
    ole_initialized: bool,
    intf_attached: bool,
    current_cursor: Option<HCursor>,
    next_hwnd_id: u64,
    dispatched_commands: Vec<FactoryCommand>,
    logs: Vec<LogEntry>,
}

impl Win32Factory {
    /// Constructs a new `Win32Factory` (mirrors `Win32Factory::Win32Factory`).
    pub fn new(platform: Win32Platform) -> Self {
        Self {
            platform,
            h_inst: None,
            h_parent_window: None,
            parent_window_state: None,
            tray_icon: TrayIconData::default(),
            dir_sep: WIN32_DIR_SEPARATOR.to_string(),
            resource_path: Vec::new(),
            monitor_list: Vec::new(),
            window_map: BTreeMap::new(),
            os_loop: None,
            ole_initialized: false,
            intf_attached: true,
            current_cursor: None,
            next_hwnd_id: 100,
            dispatched_commands: Vec::new(),
            logs: Vec::new(),
        }
    }

    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.logs.push(LogEntry {
            level,
            message: message.into(),
        });
    }

    fn load_icon(&self, instance: Option<HInstance>, icon_name: &str) -> Option<HIcon> {
        if icon_name == VLC_ICON_NAME {
            let base = instance.map(|h| h.0).unwrap_or(0);
            Some(HIcon(base.saturating_add(1000)))
        } else {
            None
        }
    }

    fn load_cursor(&self, resource_id: u32) -> HCursor {
        HCursor(u64::from(resource_id))
    }

    /// Initializes the Win32 factory (`Win32Factory::init`).
    pub fn init(&mut self) -> VlcResult<()> {
        self.h_inst = self.platform.module_handle;
        if self.h_inst.is_none() {
            self.log(LogLevel::Error, "Cannot get module handle");
        }

        let class_spec = WindowClassSpec {
            style: CS_DBLCLKS,
            class_name: VLC_WINDOW_CLASS.to_string(),
            menu_name: None,
            cursor: Some(self.load_cursor(IDC_ARROW)),
            icon: self.load_icon(self.h_inst, VLC_ICON_NAME),
            instance: self.h_inst.unwrap_or_default(),
        };

        if !self.platform.registered_classes.contains_key(VLC_WINDOW_CLASS) {
            if self.platform.allow_register_class {
                self.platform
                    .registered_classes
                    .insert(VLC_WINDOW_CLASS.to_string(), class_spec);
            } else {
                self.log(LogLevel::Error, "cannot register window class");
                return Err(VlcError::Generic("cannot register window class".to_string()));
            }
        }

        if !self.platform.allow_create_parent_window {
            self.log(LogLevel::Error, "cannot create parent window");
            return Err(VlcError::Generic("cannot create parent window".to_string()));
        }

        let parent_hwnd = Hwnd(self.next_hwnd_id);
        self.next_hwnd_id += 1;
        self.h_parent_window = Some(parent_hwnd);

        self.parent_window_state = Some(WindowRecord {
            hwnd: parent_hwnd,
            window_id: 0,
            class_name: VLC_WINDOW_CLASS.to_string(),
            title: VLC_WINDOW_TITLE.to_string(),
            style: WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
            ex_style: WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            rect: SkinsRect::new(
                PARENT_WINDOW_INITIAL_X,
                PARENT_WINDOW_INITIAL_Y,
                PARENT_WINDOW_INITIAL_X,
                PARENT_WINDOW_INITIAL_Y,
            ),
            visible: true,
            minimized: false,
            user_data_attached: true,
        });

        self.tray_icon = TrayIconData {
            hwnd: parent_hwnd,
            uid: TRAY_ICON_UID,
            flags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            callback_message: MY_WM_TRAYACTION,
            icon: self.load_icon(self.h_inst, VLC_ICON_NAME),
            tip: VLC_WINDOW_TITLE.to_string(),
            added_in_tray: false,
        };

        if self.platform.skins2_systray {
            self.add_in_tray();
        }
        if self.platform.skins2_taskbar {
            self.add_in_task_bar();
        }

        self.ole_initialized = true;

        self.resource_path.clear();
        if let Some(datadir) = &self.platform.user_data_dir {
            self.resource_path.push(format!("{datadir}\\skins"));
        }
        if let Some(datadir) = &self.platform.sys_data_dir {
            self.resource_path.push(format!("{datadir}\\skins"));
            self.resource_path.push(format!("{datadir}\\skins2"));
            self.resource_path.push(format!("{datadir}\\share\\skins"));
            self.resource_path.push(format!("{datadir}\\share\\skins2"));
        }

        self.monitor_list.clear();
        Self::monitor_enum_proc(&self.platform.monitors, &mut self.monitor_list);
        let monitor_logs: Vec<String> = self
            .monitor_list
            .iter()
            .enumerate()
            .filter_map(|(num, hmon)| {
                self.platform
                    .monitors
                    .iter()
                    .find(|m| m.handle == *hmon)
                    .map(|mi| {
                        format!(
                            "monitor #{}, {}x{} at +{}+{}",
                            num,
                            mi.monitor_rect.width(),
                            mi.monitor_rect.height(),
                            mi.monitor_rect.left,
                            mi.monitor_rect.top
                        )
                    })
            })
            .collect();
        for line in monitor_logs {
            self.log(LogLevel::Debug, line);
        }

        Ok(())
    }

    /// Releases OLE, removes the tray icon, and destroys the hidden parent window
    /// (`Win32Factory::~Win32Factory`).
    pub fn shutdown(&mut self) {
        self.ole_initialized = false;
        self.remove_from_tray();
        self.h_parent_window = None;
        self.parent_window_state = None;
    }

    /// Callback equivalent of `Win32Factory::MonitorEnumProc`.
    pub fn monitor_enum_proc(monitors: &[MonitorInfo], list: &mut Vec<HMonitor>) -> bool {
        for monitor in monitors {
            list.push(monitor.handle);
        }
        true
    }

    /// Creates an `OSGraphics` surface (`Win32Factory::createOSGraphics`).
    pub fn create_os_graphics(&self, width: i32, height: i32) -> VlcResult<OsGraphics> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid graphics dimensions: {width}x{height}"
            )));
        }
        Ok(OsGraphics { width, height })
    }

    /// Returns the singleton `OSLoop` instance (`Win32Factory::getOSLoop`).
    pub fn get_os_loop(&mut self) -> &mut OsLoop {
        if self.os_loop.is_none() {
            self.os_loop = Some(OsLoop {
                active: true,
                processed_events: Vec::new(),
            });
        }
        self.os_loop.as_mut().expect("os_loop initialized above")
    }

    /// Destroys the singleton `OSLoop` instance (`Win32Factory::destroyOSLoop`).
    pub fn destroy_os_loop(&mut self) {
        self.os_loop = None;
    }

    /// Minimizes all skin windows after hiding any visible tooltip
    /// (`Win32Factory::minimize`).
    pub fn minimize(&mut self) {
        self.dispatched_commands.push(FactoryCommand::HideTooltip);
        if let Some(parent) = &mut self.parent_window_state {
            parent.minimized = true;
        }
    }

    /// Restores minimized skin windows (`Win32Factory::restore`).
    pub fn restore(&mut self) {
        if let Some(parent) = &mut self.parent_window_state {
            parent.minimized = false;
            parent.visible = true;
        }
    }

    /// Adds the VLC icon to the system tray (`Win32Factory::addInTray`).
    pub fn add_in_tray(&mut self) {
        if self.h_parent_window.is_some() {
            self.tray_icon.added_in_tray = true;
        }
    }

    /// Removes the VLC icon from the system tray (`Win32Factory::removeFromTray`).
    pub fn remove_from_tray(&mut self) {
        self.tray_icon.added_in_tray = false;
    }

    /// Shows the parent window on the Windows taskbar (`Win32Factory::addInTaskBar`).
    pub fn add_in_task_bar(&mut self) {
        if let Some(parent) = &mut self.parent_window_state {
            parent.visible = false;
            parent.ex_style = WS_EX_LAYERED | WS_EX_APPWINDOW;
            parent.visible = true;
        }
    }

    /// Removes the parent window from the Windows taskbar (`Win32Factory::removeFromTaskBar`).
    pub fn remove_from_task_bar(&mut self) {
        if let Some(parent) = &mut self.parent_window_state {
            parent.visible = false;
            parent.ex_style = WS_EX_LAYERED | WS_EX_TOOLWINDOW;
            parent.visible = true;
        }
    }

    /// Creates an `OSTimer` bound to the parent window (`Win32Factory::createOSTimer`).
    pub fn create_os_timer(&self, command_id: u64) -> VlcResult<OsTimer> {
        let parent_hwnd = self
            .h_parent_window
            .ok_or_else(|| VlcError::NoObj)?;
        Ok(OsTimer {
            command_id,
            parent_hwnd,
        })
    }

    /// Creates and registers an `OSWindow` (`Win32Factory::createOSWindow`).
    #[allow(clippy::too_many_arguments)]
    pub fn create_os_window(
        &mut self,
        window_id: u64,
        title: impl Into<String>,
        rect: SkinsRect,
        drag_drop: bool,
        play_on_drop: bool,
        owner_window: Option<Hwnd>,
        window_type: WindowType,
    ) -> VlcResult<OsWindow> {
        let parent_hwnd = self.h_parent_window.ok_or(VlcError::NoObj)?;
        let hwnd = Hwnd(self.next_hwnd_id);
        self.next_hwnd_id += 1;
        let title_str = title.into();

        self.window_map.insert(
            hwnd,
            WindowRecord {
                hwnd,
                window_id,
                class_name: VLC_WINDOW_CLASS.to_string(),
                title: title_str,
                style: WS_POPUP,
                ex_style: WS_EX_LAYERED,
                rect,
                visible: false,
                minimized: false,
                user_data_attached: true,
            },
        );

        Ok(OsWindow {
            hwnd,
            window_id,
            instance: self.h_inst.unwrap_or_default(),
            parent_hwnd,
            owner_window,
            drag_drop,
            play_on_drop,
            window_type,
            rect,
        })
    }

    /// Removes a child window from the `HWND -> GenericWindow` lookup map.
    pub fn unregister_window(&mut self, hwnd: Hwnd) -> Option<WindowRecord> {
        self.window_map.remove(&hwnd)
    }

    /// Creates an `OSTooltip` bound to the module instance and parent window
    /// (`Win32Factory::createOSTooltip`).
    pub fn create_os_tooltip(&self) -> VlcResult<OsTooltip> {
        let parent_hwnd = self.h_parent_window.ok_or(VlcError::NoObj)?;
        Ok(OsTooltip {
            instance: self.h_inst.unwrap_or_default(),
            parent_hwnd,
        })
    }

    /// Creates an `OSPopup` bound to the first registered window handle
    /// (`Win32Factory::createOSPopup`).
    pub fn create_os_popup(&mut self) -> VlcResult<OsPopup> {
        if let Some((&first_hwnd, _)) = self.window_map.iter().next() {
            Ok(OsPopup {
                target_hwnd: first_hwnd,
            })
        } else {
            self.log(LogLevel::Error, "no window has been created before the popup!");
            Err(VlcError::NoObj)
        }
    }

    /// Returns the directory separator (`Win32Factory::getDirSeparator`).
    pub fn dir_separator(&self) -> &str {
        &self.dir_sep
    }

    /// Returns the ordered list of skins resource directories
    /// (`Win32Factory::getResourcePath`).
    pub fn resource_path(&self) -> &[String] {
        &self.resource_path
    }

    /// Returns primary screen width (`GetSystemMetrics(SM_CXSCREEN)`).
    pub fn screen_width(&self) -> i32 {
        self.platform.primary_screen_width
    }

    /// Returns primary screen height (`GetSystemMetrics(SM_CYSCREEN)`).
    pub fn screen_height(&self) -> i32 {
        self.platform.primary_screen_height
    }

    /// Resolves the nearest monitor (`MONITOR_DEFAULTTONEAREST`) for a window rect.
    fn nearest_monitor(&self, rect: SkinsRect) -> Option<&MonitorInfo> {
        if self.platform.monitors.is_empty() {
            return None;
        }
        let mut best: Option<(&MonitorInfo, i64, i64)> = None;
        for mon in &self.platform.monitors {
            let area = rect.intersection_area(mon.monitor_rect);
            let dist = rect.distance_sq_to(mon.monitor_rect);
            match best {
                None => best = Some((mon, area, dist)),
                Some((_, best_area, best_dist)) => {
                    if area > best_area || (area == best_area && dist < best_dist) {
                        best = Some((mon, area, dist));
                    }
                }
            }
        }
        best.map(|(mon, _, _)| mon)
    }

    /// Returns `(x, y, width, height)` for the monitor nearest to `window`
    /// (`Win32Factory::getMonitorInfo(OSWindow*, ...)`).
    pub fn monitor_info_for_window(&self, window: &OsWindow) -> (i32, i32, i32, i32) {
        let rect = self
            .window_map
            .get(&window.hwnd)
            .map(|w| w.rect)
            .unwrap_or(window.rect);
        if let Some(mi) = self.nearest_monitor(rect) {
            (
                mi.monitor_rect.left,
                mi.monitor_rect.top,
                mi.monitor_rect.width(),
                mi.monitor_rect.height(),
            )
        } else {
            (0, 0, self.screen_width(), self.screen_height())
        }
    }

    /// Returns `(x, y, width, height)` for monitor index `num_screen`
    /// (`Win32Factory::getMonitorInfo(int, ...)`).
    pub fn monitor_info_by_index(&self, num_screen: usize) -> (i32, i32, i32, i32) {
        if let Some(hmon) = self.monitor_list.get(num_screen) {
            if let Some(mi) = self.platform.monitors.iter().find(|m| m.handle == *hmon) {
                return (
                    mi.monitor_rect.left,
                    mi.monitor_rect.top,
                    mi.monitor_rect.width(),
                    mi.monitor_rect.height(),
                );
            }
        }
        (0, 0, self.screen_width(), self.screen_height())
    }

    /// Returns the monitor work area excluding taskbars for `window`
    /// (`Win32Factory::getWorkArea`).
    pub fn work_area(&self, window: &OsWindow) -> SkinsRect {
        let rect = self
            .window_map
            .get(&window.hwnd)
            .map(|w| w.rect)
            .unwrap_or(window.rect);
        if let Some(mi) = self.nearest_monitor(rect) {
            mi.work_rect
        } else {
            self.platform.global_work_area
        }
    }

    /// Returns the current cursor position `(x, y)` (`Win32Factory::getMousePos`).
    pub fn mouse_pos(&self) -> (i32, i32) {
        self.platform.cursor_pos
    }

    /// Sets the active cursor (`Win32Factory::changeCursor`).
    pub fn change_cursor(&mut self, cursor_type: CursorType) {
        self.current_cursor = cursor_type
            .cursor_resource_id()
            .map(|id| self.load_cursor(id));
    }

    /// Recursively deletes a directory (`Win32Factory::rmDir`).
    pub fn rm_dir(&self, path: &Path) -> VlcResult<()> {
        if !path.exists() {
            return Ok(());
        }
        fs::remove_dir_all(path).map_err(|e| VlcError::Io(e.to_string()))
    }

    /// Dispatches a Win32 window message (`Win32Factory::Win32Proc`).
    pub fn win32_proc(
        &mut self,
        hwnd: Hwnd,
        u_msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> ProcOutcome {
        if !self.intf_attached {
            return ProcOutcome::DefWindowProc;
        }

        if Some(hwnd) == self.h_parent_window {
            if u_msg == WM_SYSCOMMAND {
                let cmd = w_param & SYSCOMMAND_MASK;
                if cmd == SC_CLOSE {
                    self.dispatched_commands.push(FactoryCommand::Quit);
                    return ProcOutcome::Handled(0);
                } else if cmd == SC_MINIMIZE {
                    self.minimize();
                    return ProcOutcome::Handled(0);
                } else if cmd == SC_RESTORE {
                    self.restore();
                    return ProcOutcome::Handled(0);
                } else {
                    self.log(LogLevel::Debug, format!("WM_SYSCOMMAND {}", cmd as i32));
                }
            } else if u_msg == MY_WM_TRAYACTION {
                if l_param == WM_LBUTTONDOWN {
                    self.dispatched_commands
                        .push(FactoryCommand::RaiseAllWindows);
                    self.dispatched_commands.push(FactoryCommand::HidePopupMenu);
                    return ProcOutcome::Handled(0);
                } else if l_param == WM_RBUTTONDOWN {
                    self.dispatched_commands.push(FactoryCommand::ShowPopupMenu);
                    return ProcOutcome::Handled(0);
                } else if l_param == WM_LBUTTONDBLCLK {
                    self.dispatched_commands.push(FactoryCommand::RestoreWindows);
                    return ProcOutcome::Handled(0);
                }
            }
        } else if self.window_map.contains_key(&hwnd) {
            if let Some(os_loop) = &mut self.os_loop {
                let res = os_loop.process_event(hwnd, u_msg, w_param, l_param);
                return ProcOutcome::ForwardedToLoop(res);
            }
        }

        ProcOutcome::DefWindowProc
    }

    pub fn parent_window(&self) -> Option<Hwnd> {
        self.h_parent_window
    }

    pub fn parent_window_state(&self) -> Option<&WindowRecord> {
        self.parent_window_state.as_ref()
    }

    pub fn tray_icon(&self) -> &TrayIconData {
        &self.tray_icon
    }

    pub fn is_ole_initialized(&self) -> bool {
        self.ole_initialized
    }

    pub fn current_cursor(&self) -> Option<HCursor> {
        self.current_cursor
    }

    pub fn dispatched_commands(&self) -> &[FactoryCommand] {
        &self.dispatched_commands
    }

    pub fn logs(&self) -> &[LogEntry] {
        &self.logs
    }

    pub fn registered_class(&self, name: &str) -> Option<&WindowClassSpec> {
        self.platform.registered_classes.get(name)
    }

    pub fn set_intf_attached(&mut self, attached: bool) {
        self.intf_attached = attached;
    }

    pub fn monitor_list(&self) -> &[HMonitor] {
        &self.monitor_list
    }
}

impl Drop for Win32Factory {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_monitor_platform() -> Win32Platform {
        Win32Platform {
            skins2_systray: true,
            skins2_taskbar: true,
            user_data_dir: Some("C:\\Users\\vlc\\AppData\\Roaming\\vlc".to_string()),
            sys_data_dir: Some("C:\\Program Files\\VideoLAN\\VLC".to_string()),
            monitors: vec![
                MonitorInfo::new(
                    HMonitor(10),
                    SkinsRect::new(0, 0, 1920, 1080),
                    SkinsRect::new(0, 0, 1920, 1040),
                    true,
                ),
                MonitorInfo::new(
                    HMonitor(20),
                    SkinsRect::new(1920, 0, 3840, 1080),
                    SkinsRect::new(1920, 40, 3840, 1080),
                    false,
                ),
            ],
            ..Win32Platform::default()
        }
    }

    #[test]
    fn init_sets_up_parent_tray_taskbar_paths_and_monitors() {
        let mut factory = Win32Factory::new(two_monitor_platform());
        factory.init().expect("init succeeds");

        let parent_hwnd = factory.parent_window().expect("parent hwnd created");
        let parent_state = factory.parent_window_state().expect("parent state");
        assert_eq!(parent_state.title, VLC_WINDOW_TITLE);
        assert_eq!(parent_state.ex_style, WS_EX_LAYERED | WS_EX_APPWINDOW);
        assert_eq!(factory.tray_icon().uid, TRAY_ICON_UID);
        assert_eq!(factory.tray_icon().callback_message, MY_WM_TRAYACTION);
        assert!(factory.tray_icon().added_in_tray);
        assert_eq!(factory.tray_icon().hwnd, parent_hwnd);
        assert!(factory.is_ole_initialized());
        assert_eq!(factory.dir_separator(), "\\");
        assert_eq!(
            factory.resource_path(),
            &[
                "C:\\Users\\vlc\\AppData\\Roaming\\vlc\\skins",
                "C:\\Program Files\\VideoLAN\\VLC\\skins",
                "C:\\Program Files\\VideoLAN\\VLC\\skins2",
                "C:\\Program Files\\VideoLAN\\VLC\\share\\skins",
                "C:\\Program Files\\VideoLAN\\VLC\\share\\skins2",
            ]
        );
        assert_eq!(factory.monitor_list(), &[HMonitor(10), HMonitor(20)]);
        assert_eq!(factory.logs().len(), 2);

        factory.shutdown();
        assert!(!factory.is_ole_initialized());
        assert!(!factory.tray_icon().added_in_tray);
        assert!(factory.parent_window().is_none());
    }

    #[test]
    fn win32_proc_dispatches_parent_and_child_messages() {
        let mut factory = Win32Factory::new(two_monitor_platform());
        factory.init().expect("init");
        let parent = factory.parent_window().expect("parent");
        let child = factory
            .create_os_window(
                1,
                "Main",
                SkinsRect::new(100, 100, 500, 400),
                true,
                false,
                None,
                WindowType::TopWindow,
            )
            .expect("child window");

        assert_eq!(
            factory.win32_proc(parent, WM_SYSCOMMAND, SC_MINIMIZE | 0x0001, 0),
            ProcOutcome::Handled(0)
        );
        assert!(factory.parent_window_state().unwrap().minimized);

        assert_eq!(
            factory.win32_proc(parent, WM_SYSCOMMAND, SC_RESTORE, 0),
            ProcOutcome::Handled(0)
        );
        assert!(!factory.parent_window_state().unwrap().minimized);

        assert_eq!(
            factory.win32_proc(parent, MY_WM_TRAYACTION, 0, WM_LBUTTONDOWN),
            ProcOutcome::Handled(0)
        );
        assert_eq!(
            factory.win32_proc(parent, MY_WM_TRAYACTION, 0, WM_RBUTTONDOWN),
            ProcOutcome::Handled(0)
        );
        assert_eq!(
            factory.win32_proc(parent, MY_WM_TRAYACTION, 0, WM_LBUTTONDBLCLK),
            ProcOutcome::Handled(0)
        );
        assert_eq!(
            factory.win32_proc(parent, WM_SYSCOMMAND, SC_CLOSE, 0),
            ProcOutcome::Handled(0)
        );

        assert_eq!(
            factory.dispatched_commands(),
            &[
                FactoryCommand::HideTooltip,
                FactoryCommand::RaiseAllWindows,
                FactoryCommand::HidePopupMenu,
                FactoryCommand::ShowPopupMenu,
                FactoryCommand::RestoreWindows,
                FactoryCommand::Quit,
            ]
        );

        let _ = factory.get_os_loop();
        assert_eq!(
            factory.win32_proc(child.hwnd, 0x000F, 1, 2),
            ProcOutcome::ForwardedToLoop(0)
        );
        assert_eq!(factory.get_os_loop().processed_events.len(), 1);

        factory.set_intf_attached(false);
        assert_eq!(
            factory.win32_proc(parent, WM_SYSCOMMAND, SC_CLOSE, 0),
            ProcOutcome::DefWindowProc
        );
    }

    #[test]
    fn monitor_queries_work_area_and_popup_require_registered_windows() {
        let mut factory = Win32Factory::new(two_monitor_platform());
        factory.init().expect("init");

        assert_eq!(factory.create_os_popup(), Err(VlcError::NoObj));

        let win_second_mon = factory
            .create_os_window(
                2,
                "Secondary",
                SkinsRect::new(2000, 100, 2400, 500),
                false,
                false,
                None,
                WindowType::TopWindow,
            )
            .expect("window on second monitor");

        assert_eq!(
            factory.monitor_info_for_window(&win_second_mon),
            (1920, 0, 1920, 1080)
        );
        assert_eq!(
            factory.work_area(&win_second_mon),
            SkinsRect::new(1920, 40, 3840, 1080)
        );
        assert_eq!(factory.monitor_info_by_index(0), (0, 0, 1920, 1080));
        assert_eq!(factory.monitor_info_by_index(1), (1920, 0, 1920, 1080));
        assert_eq!(factory.monitor_info_by_index(99), (0, 0, 1920, 1080));

        let popup = factory.create_os_popup().expect("popup uses first hwnd");
        assert_eq!(popup.target_hwnd, win_second_mon.hwnd);
    }

    #[test]
    fn cursor_taskbar_toggle_and_rm_dir_behave_correctly() {
        let mut factory = Win32Factory::new(two_monitor_platform());
        factory.init().expect("init");

        factory.remove_from_task_bar();
        assert_eq!(
            factory.parent_window_state().unwrap().ex_style,
            WS_EX_LAYERED | WS_EX_TOOLWINDOW
        );
        factory.add_in_task_bar();
        assert_eq!(
            factory.parent_window_state().unwrap().ex_style,
            WS_EX_LAYERED | WS_EX_APPWINDOW
        );

        factory.change_cursor(CursorType::ResizeNwse);
        assert_eq!(factory.current_cursor(), Some(HCursor(IDC_SIZENWSE as u64)));
        factory.change_cursor(CursorType::NoCursor);
        assert_eq!(factory.current_cursor(), None);

        let base = std::env::temp_dir().join(format!(
            "vlc_rust_win32_factory_test_{}",
            std::process::id()
        ));
        let nested = base.join("sub");
        fs::create_dir_all(&nested).expect("create nested temp dir");
        fs::write(nested.join("theme.xml"), b"<Theme/>").expect("write temp file");

        factory.rm_dir(&base).expect("rm_dir removes tree");
        assert!(!base.exists());
        factory.rm_dir(&base).expect("rm_dir on missing dir is ok");
    }
}
