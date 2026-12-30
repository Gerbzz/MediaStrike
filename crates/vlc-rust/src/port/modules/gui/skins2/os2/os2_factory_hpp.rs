//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/os2/os2_factory.hpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/skins2/os2/os2_factory.hpp`
//! - Copyright (C) 2003, 2013 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière, KO Myung-Hun
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Defines [`Os2Factory`], the OS/2 Presentation Manager implementation of the
//! skins2 [`OsFactory`] interface, along with OS/2 handle aliases, cursor and
//! window type enumerations, monitor/work-area geometry types, and window
//! procedure dispatch logic.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::Path;

use crate::prelude::*;

/// OS/2 Presentation Manager window handle (`HWND`).
pub type Hwnd = usize;
/// OS/2 module handle (`HMODULE`).
pub type HModule = usize;
/// OS/2 anchor-block handle (`HAB`).
pub type Hab = usize;
/// OS/2 message-queue handle (`HMQ`).
pub type Hmq = usize;
/// OS/2 window procedure token (`PFNWP`).
pub type PfnWp = usize;
/// OS/2 message parameter (`MPARAM`).
pub type MParam = usize;
/// OS/2 message result (`MRESULT`).
pub type MResult = usize;

/// Null OS/2 handle sentinel (`NULLHANDLE`).
pub const NULL_HANDLE: usize = 0;

/// Default OS/2 directory separator (`m_dirSep`).
pub const OS2_DIR_SEPARATOR: &str = "\\";
/// Registered OS/2 Presentation Manager window class name for skins2.
pub const OS2_WINDOW_CLASS: &str = "SkinWindowClass";
/// Default OS/2 parent frame title.
pub const OS2_APP_NAME: &str = "VLC Media Player";
/// Default OS/2 icon resource identifier.
pub const OS2_ICON_NAME: &str = "VLC_ICON";

/// OS/2 PM message constants handled by `OS2FrameProc` / `OS2Proc`.
pub const WM_SYSCOMMAND: u32 = 0x0021;
pub const WM_ADJUSTWINDOWPOS: u32 = 0x0025;

/// OS/2 `WM_SYSCOMMAND` command codes (`SHORT1FROMMP(mp1)`).
pub const SC_RESTORE: u16 = 0x8008;
pub const SC_MINIMIZE: u16 = 0x800A;
pub const SC_CLOSE: u16 = 0x8004;

/// OS/2 `SWP_*` window-positioning flags used for minimize/restore propagation.
pub const SWP_MINIMIZE: usize = 0x0000_0400;
pub const SWP_RESTORE: usize = 0x0000_1000;

/// OS/2 system pointer (`SPTR_*`) IDs.
pub const SPTR_ARROW: i32 = 1;
pub const SPTR_SIZENWSE: i32 = 6;
pub const SPTR_SIZENESW: i32 = 7;
pub const SPTR_SIZEWE: i32 = 8;
pub const SPTR_SIZENS: i32 = 9;

/// Cursor shapes defined by `OSFactory::CursorType_t`.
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
    /// Returns the corresponding OS/2 `SPTR_*` system pointer identifier, if any.
    pub const fn os2_pointer_id(self) -> Option<i32> {
        match self {
            Self::DefaultArrow => Some(SPTR_ARROW),
            Self::ResizeNs => Some(SPTR_SIZENS),
            Self::ResizeWe => Some(SPTR_SIZEWE),
            Self::ResizeNwse => Some(SPTR_SIZENWSE),
            Self::ResizeNesw => Some(SPTR_SIZENESW),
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

/// Rectangle representing a screen work area (`SkinsRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SkinsRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl SkinsRect {
    /// Creates a new `SkinsRect`.
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    /// Right coordinate (`left + width`).
    pub const fn right(self) -> i32 {
        self.left.saturating_add(self.width)
    }

    /// Bottom coordinate (`top + height`).
    pub const fn bottom(self) -> i32 {
        self.top.saturating_add(self.height)
    }
}

/// Monitor geometry returned by `OSFactory::getMonitorInfo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MonitorInfo {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Handle to a graphics surface instantiated by `createOSGraphics`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OsGraphicsHandle {
    pub id: usize,
    pub width: i32,
    pub height: i32,
}

/// Handle to the singleton OS event loop returned by `getOSLoop`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OsLoopHandle {
    pub intf_id: u64,
    pub active: bool,
}

/// Handle to a timer instantiated by `createOSTimer`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OsTimerHandle {
    pub id: usize,
    pub cmd_id: u64,
    pub parent_client_window: Hwnd,
}

/// Handle to an OS window instantiated by `createOSWindow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OsWindowHandle {
    pub hwnd: Hwnd,
    pub generic_window_id: u64,
    pub parent_hwnd: Hwnd,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub window_type: WindowType,
}

/// Handle to a tooltip instantiated by `createOSTooltip`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OsTooltipHandle {
    pub id: usize,
    pub parent_client_window: Hwnd,
}

/// Handle to a popup menu instantiated by `createOSPopup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OsPopupHandle {
    pub id: usize,
    pub owner_hwnd: Hwnd,
}

/// Abstract factory interface mirrored from `OSFactory` (`src/os_factory.hpp`).
pub trait OsFactory {
    /// Initializes the OS factory; returns `Ok(false)` if initialization fails.
    fn init(&mut self) -> VlcResult<bool>;

    /// Instantiates an `OSGraphics` surface with the requested dimensions.
    fn create_os_graphics(&mut self, width: i32, height: i32) -> VlcResult<OsGraphicsHandle>;

    /// Returns the singleton `OSLoop` handle.
    fn get_os_loop(&mut self) -> VlcResult<OsLoopHandle>;

    /// Destroys the singleton `OSLoop` instance.
    fn destroy_os_loop(&mut self);

    /// Minimizes all skins2 windows.
    fn minimize(&mut self);

    /// Restores minimized skins2 windows.
    fn restore(&mut self);

    /// Adds an icon to the system tray.
    fn add_in_tray(&mut self);

    /// Removes the icon from the system tray.
    fn remove_from_tray(&mut self);

    /// Shows the task in the taskbar / switch list.
    fn add_in_task_bar(&mut self);

    /// Removes the task from the taskbar / switch list.
    fn remove_from_task_bar(&mut self);

    /// Instantiates an `OSTimer` bound to `cmd_id`.
    fn create_os_timer(&mut self, cmd_id: u64) -> VlcResult<OsTimerHandle>;

    /// Instantiates an `OSWindow` associated with a `GenericWindow`.
    fn create_os_window(
        &mut self,
        window_id: u64,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<Hwnd>,
        window_type: WindowType,
    ) -> VlcResult<OsWindowHandle>;

    /// Instantiates an `OSTooltip`.
    fn create_os_tooltip(&mut self) -> VlcResult<OsTooltipHandle>;

    /// Instantiates an `OSPopup`.
    fn create_os_popup(&mut self) -> VlcResult<OsPopupHandle>;

    /// Returns the platform directory separator.
    fn dir_separator(&self) -> &str;

    /// Returns the ordered skin resource search paths.
    fn resource_path(&self) -> &[String];

    /// Returns the primary screen width in pixels.
    fn screen_width(&self) -> i32;

    /// Returns the primary screen height in pixels.
    fn screen_height(&self) -> i32;

    /// Returns monitor geometry for the given window.
    fn monitor_info_for_window(&self, window: Option<Hwnd>) -> MonitorInfo;

    /// Returns monitor geometry for the zero-based screen index.
    fn monitor_info_for_screen(&self, num_screen: i32) -> MonitorInfo;

    /// Returns the desktop work area (excluding taskbars) for the given window.
    fn work_area(&self, window_id: u64) -> SkinsRect;

    /// Returns the mouse pointer position in top-left screen coordinates.
    fn mouse_pos(&self) -> (i32, i32);

    /// Changes the active mouse cursor.
    fn change_cursor(&self, cursor_type: CursorType);

    /// Recursively deletes a directory and all of its contents.
    fn rm_dir(&mut self, path: &Path) -> VlcResult<()>;
}

/// Pure-Rust port of `OS2Factory` (`modules/gui/skins2/os2/os2_factory.hpp`).
#[derive(Debug)]
pub struct Os2Factory {
    /// Map to find the `GenericWindow` identifier associated with an `HWND` (`m_windowMap`).
    pub window_map: BTreeMap<Hwnd, u64>,

    /// Interface thread identifier (`pIntf`).
    intf_id: u64,
    /// Handle of the module instance (`m_hInst`).
    h_inst: HModule,
    /// Handle of anchor-block (`m_hab`).
    hab: Hab,
    /// Handle of message queue (`m_hmq`).
    hmq: Hmq,
    /// Handle of the parent frame window (`m_hParentWindow`).
    h_parent_window: Hwnd,
    /// Handle of the client window of the parent window (`m_hParentClientWindow`).
    h_parent_client_window: Hwnd,
    /// Window procedure token of the old frame window (`m_pfnwpOldFrameProc`).
    pfnwp_old_frame_proc: PfnWp,
    /// Active cursor type (`mutable CursorType_t m_cursorType`).
    cursor_type: Cell<CursorType>,
    /// Directory separator (`m_dirSep`).
    dir_sep: String,
    /// Resource search paths (`m_resourcePath`).
    resource_path: Vec<String>,

    /// Initialization and PM window state tracked cleanly without raw OS handles.
    initialized: bool,
    minimized: bool,
    in_tray: bool,
    in_task_bar: bool,
    loop_active: bool,
    quit_requested: bool,
    screen_width_px: i32,
    screen_height_px: i32,
    mouse_ptl_x: i32,
    mouse_ptl_y: i32,
    next_handle: usize,
}

impl Os2Factory {
    /// Constructs a new `Os2Factory` for the given interface thread ID.
    pub fn new(intf_id: u64) -> Self {
        Self {
            window_map: BTreeMap::new(),
            intf_id,
            h_inst: NULL_HANDLE,
            hab: NULL_HANDLE,
            hmq: NULL_HANDLE,
            h_parent_window: NULL_HANDLE,
            h_parent_client_window: NULL_HANDLE,
            pfnwp_old_frame_proc: NULL_HANDLE,
            cursor_type: Cell::new(CursorType::DefaultArrow),
            dir_sep: OS2_DIR_SEPARATOR.to_string(),
            resource_path: Vec::new(),
            initialized: false,
            minimized: false,
            in_tray: false,
            in_task_bar: true,
            loop_active: false,
            quit_requested: false,
            screen_width_px: 1920,
            screen_height_px: 1080,
            mouse_ptl_x: 0,
            mouse_ptl_y: 0,
            next_handle: 1,
        }
    }

    fn alloc_handle(&mut self) -> usize {
        let h = self.next_handle;
        self.next_handle = self.next_handle.saturating_add(1).max(1);
        h
    }

    /// Initializes the factory with optional user and system data directories,
    /// populating `resource_path` in the exact order used by upstream `OS2Factory::init`.
    pub fn init_with_dirs(
        &mut self,
        user_data_dir: Option<&str>,
        pkg_data_dir: Option<&str>,
    ) -> VlcResult<bool> {
        self.hab = self.alloc_handle();
        self.hmq = self.alloc_handle();
        self.h_parent_window = self.alloc_handle();
        self.h_parent_client_window = self.alloc_handle();
        self.initialized = true;

        self.change_cursor(CursorType::DefaultArrow);

        self.resource_path.clear();
        if let Some(datadir) = user_data_dir.filter(|s| !s.is_empty()) {
            self.resource_path.push(format!("{datadir}\\skins"));
        }
        if let Some(datadir) = pkg_data_dir.filter(|s| !s.is_empty()) {
            self.resource_path.push(format!("{datadir}\\skins"));
            self.resource_path.push(format!("{datadir}\\skins2"));
            self.resource_path.push(format!("{datadir}\\share\\skins"));
            self.resource_path.push(format!("{datadir}\\share\\skins2"));
            self.resource_path.push(format!("{datadir}\\vlc\\skins"));
            self.resource_path.push(format!("{datadir}\\vlc\\skins2"));
        }

        Ok(true)
    }

    /// Returns the interface thread identifier (`pIntf`).
    pub const fn intf_id(&self) -> u64 {
        self.intf_id
    }

    /// Returns the parent client window handle (`getParentWindow` -> `m_hParentClientWindow`).
    pub const fn parent_window(&self) -> Hwnd {
        self.h_parent_client_window
    }

    /// Returns the parent frame window handle (`m_hParentWindow`).
    pub const fn parent_frame_window(&self) -> Hwnd {
        self.h_parent_window
    }

    /// Returns the module instance handle (`m_hInst`).
    pub const fn module_instance(&self) -> HModule {
        self.h_inst
    }

    /// Returns the anchor-block handle (`m_hab`).
    pub const fn hab(&self) -> Hab {
        self.hab
    }

    /// Returns the message-queue handle (`m_hmq`).
    pub const fn hmq(&self) -> Hmq {
        self.hmq
    }

    /// Returns the current cursor type (`getCursorType`).
    pub fn cursor_type(&self) -> CursorType {
        self.cursor_type.get()
    }

    /// Returns whether `init` has completed.
    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Returns whether all windows are currently minimized.
    pub const fn is_minimized(&self) -> bool {
        self.minimized
    }

    /// Returns whether the icon is currently registered in the system tray.
    pub const fn is_in_tray(&self) -> bool {
        self.in_tray
    }

    /// Returns whether the application entry is visible in the taskbar switch list.
    pub const fn is_in_task_bar(&self) -> bool {
        self.in_task_bar
    }

    /// Returns whether `SC_CLOSE` requested application termination.
    pub const fn is_quit_requested(&self) -> bool {
        self.quit_requested
    }

    /// Sets simulated primary display dimensions (must be positive).
    pub fn set_screen_size(&mut self, width: i32, height: i32) -> VlcResult<()> {
        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(
                "screen dimensions must be positive".to_string(),
            ));
        }
        self.screen_width_px = width;
        self.screen_height_px = height;
        Ok(())
    }

    /// Sets the OS/2 Presentation Manager pointer coordinates (`POINTL`, bottom-left origin).
    pub fn set_os2_pointer_pos(&mut self, ptl_x: i32, ptl_y: i32) {
        self.mouse_ptl_x = ptl_x;
        self.mouse_ptl_y = ptl_y;
    }

    /// Frame window procedure (`OS2Factory::OS2FrameProc`).
    pub fn os2_frame_proc(
        &mut self,
        _hwnd: Hwnd,
        msg: u32,
        mp1: MParam,
        _mp2: MParam,
    ) -> MResult {
        if msg == WM_ADJUSTWINDOWPOS {
            if (mp1 & SWP_MINIMIZE) != 0 {
                self.minimized = true;
            } else if (mp1 & SWP_RESTORE) != 0 {
                self.minimized = false;
            }
        } else if msg == WM_SYSCOMMAND {
            let cmd = (mp1 & 0xFFFF) as u16;
            match cmd {
                SC_CLOSE => {
                    self.quit_requested = true;
                    return 0;
                }
                SC_MINIMIZE => {
                    self.minimize();
                    return 0;
                }
                SC_RESTORE => {
                    self.restore();
                    return 0;
                }
                _ => {}
            }
        }
        self.pfnwp_old_frame_proc
    }

    /// Client window procedure (`OS2Factory::OS2Proc`).
    pub fn os2_proc(
        &mut self,
        hwnd: Hwnd,
        _msg: u32,
        _mp1: MParam,
        _mp2: MParam,
    ) -> MResult {
        if !self.initialized {
            return 0;
        }

        if self.pfnwp_old_frame_proc == NULL_HANDLE && self.h_parent_window != NULL_HANDLE {
            self.pfnwp_old_frame_proc = self.alloc_handle();
        }

        if hwnd != self.parent_window() && self.window_map.contains_key(&hwnd) && self.loop_active {
            return 1;
        }

        0
    }
}

impl OsFactory for Os2Factory {
    fn init(&mut self) -> VlcResult<bool> {
        self.init_with_dirs(None, None)
    }

    fn create_os_graphics(&mut self, width: i32, height: i32) -> VlcResult<OsGraphicsHandle> {
        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(
                "OSGraphics width and height must be positive".to_string(),
            ));
        }
        Ok(OsGraphicsHandle {
            id: self.alloc_handle(),
            width,
            height,
        })
    }

    fn get_os_loop(&mut self) -> VlcResult<OsLoopHandle> {
        self.loop_active = true;
        Ok(OsLoopHandle {
            intf_id: self.intf_id,
            active: true,
        })
    }

    fn destroy_os_loop(&mut self) {
        self.loop_active = false;
    }

    fn minimize(&mut self) {
        self.minimized = true;
    }

    fn restore(&mut self) {
        self.minimized = false;
    }

    fn add_in_tray(&mut self) {
        self.in_tray = true;
    }

    fn remove_from_tray(&mut self) {
        self.in_tray = false;
    }

    fn add_in_task_bar(&mut self) {
        self.in_task_bar = true;
    }

    fn remove_from_task_bar(&mut self) {
        self.in_task_bar = false;
    }

    fn create_os_timer(&mut self, cmd_id: u64) -> VlcResult<OsTimerHandle> {
        Ok(OsTimerHandle {
            id: self.alloc_handle(),
            cmd_id,
            parent_client_window: self.h_parent_client_window,
        })
    }

    fn create_os_window(
        &mut self,
        window_id: u64,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<Hwnd>,
        window_type: WindowType,
    ) -> VlcResult<OsWindowHandle> {
        let hwnd = self.alloc_handle();
        self.window_map.insert(hwnd, window_id);
        Ok(OsWindowHandle {
            hwnd,
            generic_window_id: window_id,
            parent_hwnd: parent.unwrap_or(self.h_parent_client_window),
            drag_drop,
            play_on_drop,
            window_type,
        })
    }

    fn create_os_tooltip(&mut self) -> VlcResult<OsTooltipHandle> {
        Ok(OsTooltipHandle {
            id: self.alloc_handle(),
            parent_client_window: self.h_parent_client_window,
        })
    }

    fn create_os_popup(&mut self) -> VlcResult<OsPopupHandle> {
        let Some(&owner_hwnd) = self.window_map.keys().next() else {
            return Err(VlcError::NoObj);
        };
        Ok(OsPopupHandle {
            id: self.alloc_handle(),
            owner_hwnd,
        })
    }

    fn dir_separator(&self) -> &str {
        &self.dir_sep
    }

    fn resource_path(&self) -> &[String] {
        &self.resource_path
    }

    fn screen_width(&self) -> i32 {
        self.screen_width_px
    }

    fn screen_height(&self) -> i32 {
        self.screen_height_px
    }

    fn monitor_info_for_window(&self, _window: Option<Hwnd>) -> MonitorInfo {
        MonitorInfo {
            x: 0,
            y: 0,
            width: self.screen_width_px,
            height: self.screen_height_px,
        }
    }

    fn monitor_info_for_screen(&self, _num_screen: i32) -> MonitorInfo {
        MonitorInfo {
            x: 0,
            y: 0,
            width: self.screen_width_px,
            height: self.screen_height_px,
        }
    }

    fn work_area(&self, _window_id: u64) -> SkinsRect {
        SkinsRect::new(0, 0, self.screen_width_px, self.screen_height_px)
    }

    fn mouse_pos(&self) -> (i32, i32) {
        // OS/2 Presentation Manager uses bottom-left origin; invert Y to top-left.
        let inverted_y = (self.screen_height_px - 1).saturating_sub(self.mouse_ptl_y);
        (self.mouse_ptl_x, inverted_y)
    }

    fn change_cursor(&self, cursor_type: CursorType) {
        self.cursor_type.set(cursor_type);
    }

    fn rm_dir(&mut self, path: &Path) -> VlcResult<()> {
        if path.as_os_str().is_empty() {
            return Err(VlcError::InvalidArg("empty directory path".to_string()));
        }
        if !path.exists() {
            return Ok(());
        }
        std::fs::remove_dir_all(path).map_err(|e| VlcError::Io(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_state_and_dir_separator() {
        let factory = Os2Factory::new(42);
        assert_eq!(factory.intf_id(), 42);
        assert_eq!(factory.dir_separator(), "\\");
        assert_eq!(factory.cursor_type(), CursorType::DefaultArrow);
        assert_eq!(factory.parent_window(), NULL_HANDLE);
        assert!(factory.window_map.is_empty());
        assert!(!factory.is_initialized());
    }

    #[test]
    fn test_init_and_resource_paths() {
        let mut factory = Os2Factory::new(1);
        let ok = factory
            .init_with_dirs(Some("C:\\Users\\vlc"), Some("C:\\VLC"))
            .expect("init should succeed");
        assert!(ok);
        assert!(factory.is_initialized());
        assert_ne!(factory.hab(), NULL_HANDLE);
        assert_ne!(factory.hmq(), NULL_HANDLE);
        assert_ne!(factory.parent_frame_window(), NULL_HANDLE);
        assert_ne!(factory.parent_window(), NULL_HANDLE);
        assert_eq!(
            factory.resource_path(),
            &[
                "C:\\Users\\vlc\\skins",
                "C:\\VLC\\skins",
                "C:\\VLC\\skins2",
                "C:\\VLC\\share\\skins",
                "C:\\VLC\\share\\skins2",
                "C:\\VLC\\vlc\\skins",
                "C:\\VLC\\vlc\\skins2",
            ]
        );
    }

    #[test]
    fn test_cursor_and_mouse_y_inversion() {
        let mut factory = Os2Factory::new(7);
        factory.set_screen_size(1280, 720).unwrap();
        factory.set_os2_pointer_pos(300, 100);
        assert_eq!(factory.mouse_pos(), (300, 619));

        factory.change_cursor(CursorType::ResizeNwse);
        assert_eq!(factory.cursor_type(), CursorType::ResizeNwse);
        assert_eq!(CursorType::ResizeNwse.os2_pointer_id(), Some(SPTR_SIZENWSE));
        assert_eq!(CursorType::NoCursor.os2_pointer_id(), None);
    }

    #[test]
    fn test_window_popup_and_frame_proc_transitions() {
        let mut factory = Os2Factory::new(9);
        factory.init().unwrap();

        // Popup requires at least one window in window_map.
        assert_eq!(factory.create_os_popup(), Err(VlcError::NoObj));

        let win = factory
            .create_os_window(100, true, false, None, WindowType::TopWindow)
            .unwrap();
        assert_eq!(factory.window_map.get(&win.hwnd), Some(&100));

        let popup = factory.create_os_popup().unwrap();
        assert_eq!(popup.owner_hwnd, win.hwnd);

        // Subclass on first OS2Proc dispatch and route child window when loop is active.
        factory.get_os_loop().unwrap();
        assert_eq!(factory.os2_proc(win.hwnd, 0, 0, 0), 1);

        // WM_SYSCOMMAND minimize / restore / close.
        assert_eq!(
            factory.os2_frame_proc(factory.parent_frame_window(), WM_SYSCOMMAND, SC_MINIMIZE as usize, 0),
            0
        );
        assert!(factory.is_minimized());

        assert_eq!(
            factory.os2_frame_proc(factory.parent_frame_window(), WM_SYSCOMMAND, SC_RESTORE as usize, 0),
            0
        );
        assert!(!factory.is_minimized());

        assert_eq!(
            factory.os2_frame_proc(factory.parent_frame_window(), WM_SYSCOMMAND, SC_CLOSE as usize, 0),
            0
        );
        assert!(factory.is_quit_requested());
    }

    #[test]
    fn test_rm_dir_validation_and_recursive_delete() {
        let mut factory = Os2Factory::new(11);
        assert!(matches!(
            factory.rm_dir(Path::new("")),
            Err(VlcError::InvalidArg(_))
        ));

        let base = std::env::temp_dir().join(format!(
            "vlc_rust_os2_factory_test_{}",
            std::process::id()
        ));
        let nested = base.join("sub");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("skin.xml"), b"<Theme/>").unwrap();

        factory.rm_dir(&base).unwrap();
        assert!(!base.exists());
        // Missing directory returns Ok(()) cleanly like upstream vlc_opendir check.
        factory.rm_dir(&base).unwrap();
    }
}
