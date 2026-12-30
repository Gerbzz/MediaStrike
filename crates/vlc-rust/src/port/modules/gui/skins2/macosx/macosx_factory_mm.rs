//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_factory.mm`
//! (and its paired class declaration in `macosx_factory.hpp` / `os_factory.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/macosx/macosx_factory.mm`
//! - Copyright (C) 2026 the VideoLAN team
//! - Authors: Fletcher Holt, Felix Paul Kühne
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later /
//!   LGPL-2.1-or-later licensing provenance)

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::prelude::*;

/// macOS directory separator (`MacOSXFactory::m_dirSep`).
pub const MACOSX_DIR_SEPARATOR: &str = "/";

/// Default relative skins2 resource path for development builds.
pub const DEFAULT_DEV_RESOURCE_PATH: &str = "share/skins2";

/// Cursor shapes exposed by `OSFactory::CursorType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CursorType {
    DefaultArrow,
    ResizeNs,
    ResizeWe,
    ResizeNwse,
    ResizeNesw,
    NoCursor,
}

/// Concrete macOS `NSCursor` representation mapped by `MacOSXFactory::changeCursor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MacOsCursor {
    Arrow,
    ResizeUpDown,
    ResizeLeftRight,
    /// macOS has no direct diagonal resize cursor equivalents in standard AppKit APIs;
    /// upstream `MacOSXFactory::changeCursor` maps NWSE/NESW to `crosshairCursor`.
    Crosshair,
    Hidden,
}

/// Mirrors `NSApplicationActivationPolicy` transitions in `MacOSXFactory`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ActivationPolicy {
    Regular,
    Accessory,
}

/// Mirrors `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowType {
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Log severity emitted by `MacOSXFactory` (`msg_Dbg` / `msg_Warn`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Debug,
    Warning,
}

/// Recorded VLC interface log message.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Axis-aligned rectangle matching `SkinsRect` (`utils/position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinsRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl SkinsRect {
    /// Creates a new `SkinsRect` with `(left, top, right, bottom)` bounds.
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
}

/// Cocoa `NSRect` in bottom-left origin coordinates.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CocoaRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl CocoaRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Cocoa `NSPoint` in bottom-left origin coordinates.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CocoaPoint {
    pub x: f64,
    pub y: f64,
}

impl CocoaPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Snapshot of an `NSScreen`'s full frame and visible work-area frame.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ScreenInfo {
    pub frame: CocoaRect,
    pub visible_frame: CocoaRect,
}

impl ScreenInfo {
    pub const fn new(frame: CocoaRect, visible_frame: CocoaRect) -> Self {
        Self {
            frame,
            visible_frame,
        }
    }
}

/// Monitor geometry converted into top-left skins2 coordinates.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MonitorInfo {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Configuration paths used to populate `MacOsFactory::resource_path()`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ResourcePathConfig {
    /// Mirrors `config_GetUserDir(VLC_USERDATA_DIR)`.
    pub user_data_dir: Option<String>,
    /// Mirrors `config_GetSysPath(VLC_PKG_DATA_DIR, NULL)`.
    pub pkg_data_dir: Option<String>,
    /// Mirrors `[[NSBundle mainBundle] resourcePath]`.
    pub bundle_resource_path: Option<String>,
}

/// Pure-Rust representation of `MacOSXGraphics`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MacOsGraphics {
    pub intf_id: u64,
    pub width: i32,
    pub height: i32,
}

/// Pure-Rust representation of singleton `MacOSXLoop`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MacOsLoop {
    pub intf_id: u64,
    pub active: bool,
}

/// Descriptor for a `CmdGeneric` command bound to an `OSTimer`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CommandDescriptor {
    pub id: u64,
    pub name: String,
}

impl CommandDescriptor {
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

/// Pure-Rust representation of `MacOSXTimer`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MacOsTimer {
    pub intf_id: u64,
    pub command: CommandDescriptor,
}

/// Descriptor of a `GenericWindow` passed to `create_os_window`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericWindowDescriptor {
    pub id: u64,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub window_type: WindowType,
}

/// Pure-Rust representation of `MacOSXWindow` / `NSWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MacOsWindow {
    pub id: u64,
    pub intf_id: u64,
    pub generic_window_id: u64,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub parent_id: Option<u64>,
    pub window_type: WindowType,
    pub visible: bool,
    pub miniaturized: bool,
    pub screen_index: Option<usize>,
}

/// Pure-Rust representation of `MacOSXTooltip`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MacOsTooltip {
    pub intf_id: u64,
}

/// Pure-Rust representation of `MacOSXPopup`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MacOsPopup {
    pub intf_id: u64,
}

/// Simulated or captured AppKit display/application state for pure-Rust execution.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayServerState {
    pub screens: Vec<ScreenInfo>,
    pub main_screen_index: usize,
    pub mouse_location: CocoaPoint,
    pub app_initialized: bool,
    pub activation_policy: Option<ActivationPolicy>,
}

impl Default for DisplayServerState {
    fn default() -> Self {
        Self {
            screens: vec![ScreenInfo::new(
                CocoaRect::new(0.0, 0.0, 1920.0, 1080.0),
                CocoaRect::new(0.0, 0.0, 1920.0, 1055.0),
            )],
            main_screen_index: 0,
            mouse_location: CocoaPoint::default(),
            app_initialized: false,
            activation_policy: None,
        }
    }
}

/// Pure-Rust port of `MacOSXFactory` (`modules/gui/skins2/macosx/macosx_factory.mm`).
#[derive(Debug)]
pub struct MacOsFactory {
    intf_id: u64,
    dir_sep: String,
    resource_path: Vec<String>,
    /// Map to find the `GenericWindow` id associated with an `NSWindow` id (`m_windowMap`).
    window_map: BTreeMap<u64, u64>,
    windows: Vec<MacOsWindow>,
    next_window_id: u64,
    os_loop: Option<MacOsLoop>,
    display: DisplayServerState,
    cursor_hidden: AtomicBool,
    current_cursor: Mutex<MacOsCursor>,
    logs: Vec<LogEntry>,
}

impl MacOsFactory {
    /// Constructs a `MacOsFactory` using environment-derived resource paths if present.
    pub fn new(intf_id: u64) -> Self {
        let config = ResourcePathConfig {
            user_data_dir: std::env::var("VLC_USERDATA_DIR").ok(),
            pkg_data_dir: std::env::var("VLC_PKG_DATA_DIR").ok(),
            bundle_resource_path: std::env::var("VLC_MACOSX_BUNDLE_RESOURCE_PATH").ok(),
        };
        Self::with_config(intf_id, &config, DisplayServerState::default())
    }

    /// Constructs a `MacOsFactory` with explicit resource paths and display state.
    pub fn with_config(
        intf_id: u64,
        paths: &ResourcePathConfig,
        display: DisplayServerState,
    ) -> Self {
        let mut resource_path = Vec::new();
        // Relative path for development builds (CWD is the build directory)
        resource_path.push(DEFAULT_DEV_RESOURCE_PATH.to_string());

        if let Some(datadir) = paths.user_data_dir.as_deref().filter(|s| !s.is_empty()) {
            resource_path.push(format!("{datadir}/skins"));
            resource_path.push(format!("{datadir}/skins2"));
        }

        if let Some(datadir) = paths.pkg_data_dir.as_deref().filter(|s| !s.is_empty()) {
            resource_path.push(format!("{datadir}/skins"));
            resource_path.push(format!("{datadir}/skins2"));
        }

        // Add the app bundle resource path (for packaged .app bundles)
        if let Some(bundle_path) = paths
            .bundle_resource_path
            .as_deref()
            .filter(|s| !s.is_empty())
        {
            resource_path.push(format!("{bundle_path}/share/skins"));
            resource_path.push(format!("{bundle_path}/share/skins2"));
        }

        Self {
            intf_id,
            dir_sep: MACOSX_DIR_SEPARATOR.to_string(),
            resource_path,
            window_map: BTreeMap::new(),
            windows: Vec::new(),
            next_window_id: 1,
            os_loop: None,
            display,
            cursor_hidden: AtomicBool::new(false),
            current_cursor: Mutex::new(MacOsCursor::Arrow),
            logs: Vec::new(),
        }
    }

    /// Returns the associated VLC interface thread identifier (`getIntf()`).
    pub const fn intf_id(&self) -> u64 {
        self.intf_id
    }

    /// Initialization method (`MacOSXFactory::init`).
    pub fn init(&mut self) -> bool {
        self.display.app_initialized = true;
        self.display.activation_policy = Some(ActivationPolicy::Regular);
        true
    }

    /// Instantiates a `MacOsGraphics` object (`MacOSXFactory::createOSGraphics`).
    pub fn create_os_graphics(&self, width: i32, height: i32) -> VlcResult<MacOsGraphics> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative graphics dimensions: {width}x{height}"
            )));
        }
        Ok(MacOsGraphics {
            intf_id: self.intf_id,
            width,
            height,
        })
    }

    /// Gets or initializes the singleton `MacOsLoop` (`MacOSXFactory::getOSLoop`).
    pub fn get_os_loop(&mut self) -> &mut MacOsLoop {
        let intf_id = self.intf_id;
        self.os_loop.get_or_insert_with(|| MacOsLoop {
            intf_id,
            active: true,
        })
    }

    /// Destroys the singleton `MacOsLoop` (`MacOSXFactory::destroyOSLoop`).
    pub fn destroy_os_loop(&mut self) {
        self.os_loop = None;
    }

    /// Minimizes all visible, non-miniaturized windows (`MacOSXFactory::minimize`).
    pub fn minimize(&mut self) {
        for window in &mut self.windows {
            if window.visible && !window.miniaturized {
                window.miniaturized = true;
            }
        }
    }

    /// Restores all miniaturized windows (`MacOSXFactory::restore`).
    pub fn restore(&mut self) {
        for window in &mut self.windows {
            if window.miniaturized {
                window.miniaturized = false;
            }
        }
    }

    /// Tray integration note (`MacOSXFactory::addInTray`).
    pub fn add_in_tray(&mut self) {
        // macOS uses the Dock icon and menu bar status items
        self.log_debug("addInTray() called - macOS uses Dock");
    }

    /// Tray removal note (`MacOSXFactory::removeFromTray`).
    pub fn remove_from_tray(&mut self) {
        self.log_debug("removeFromTray() called - macOS uses Dock");
    }

    /// Shows the application in the Dock/taskbar (`MacOSXFactory::addInTaskBar`).
    pub fn add_in_task_bar(&mut self) {
        self.display.activation_policy = Some(ActivationPolicy::Regular);
    }

    /// Hides the application from the Dock/taskbar (`MacOSXFactory::removeFromTaskBar`).
    pub fn remove_from_task_bar(&mut self) {
        self.display.activation_policy = Some(ActivationPolicy::Accessory);
    }

    /// Instantiates a `MacOsTimer` (`MacOSXFactory::createOSTimer`).
    pub fn create_os_timer(&self, cmd: CommandDescriptor) -> MacOsTimer {
        MacOsTimer {
            intf_id: self.intf_id,
            command: cmd,
        }
    }

    /// Instantiates a `MacOsWindow` and registers it in `window_map` (`MacOSXFactory::createOSWindow`).
    pub fn create_os_window(
        &mut self,
        window: &GenericWindowDescriptor,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<u64>,
        window_type: WindowType,
    ) -> MacOsWindow {
        let id = self.next_window_id;
        self.next_window_id += 1;
        let os_win = MacOsWindow {
            id,
            intf_id: self.intf_id,
            generic_window_id: window.id,
            drag_drop,
            play_on_drop,
            parent_id: parent,
            window_type,
            visible: false,
            miniaturized: false,
            screen_index: Some(self.display.main_screen_index),
        };
        self.window_map.insert(id, window.id);
        self.windows.push(os_win.clone());
        os_win
    }

    /// Instantiates a `MacOsTooltip` (`MacOSXFactory::createOSTooltip`).
    pub fn create_os_tooltip(&self) -> MacOsTooltip {
        MacOsTooltip {
            intf_id: self.intf_id,
        }
    }

    /// Instantiates a `MacOsPopup` (`MacOSXFactory::createOSPopup`).
    pub fn create_os_popup(&self) -> MacOsPopup {
        MacOsPopup {
            intf_id: self.intf_id,
        }
    }

    /// Returns the directory separator (`MacOSXFactory::getDirSeparator`).
    pub fn get_dir_separator(&self) -> &str {
        &self.dir_sep
    }

    /// Returns the ordered resource search path (`MacOSXFactory::getResourcePath`).
    pub fn get_resource_path(&self) -> &[String] {
        &self.resource_path
    }

    /// Returns the main screen width (`MacOSXFactory::getScreenWidth`).
    pub fn get_screen_width(&self) -> i32 {
        self.main_screen()
            .map(|s| s.frame.width as i32)
            .unwrap_or(0)
    }

    /// Returns the main screen height (`MacOSXFactory::getScreenHeight`).
    pub fn get_screen_height(&self) -> i32 {
        self.main_screen()
            .map(|s| s.frame.height as i32)
            .unwrap_or(0)
    }

    /// Returns monitor geometry for the screen hosting `window` (`MacOSXFactory::getMonitorInfo`).
    pub fn get_monitor_info_for_window(&self, window: Option<&MacOsWindow>) -> MonitorInfo {
        let screen = window
            .and_then(|w| w.screen_index)
            .and_then(|idx| self.display.screens.get(idx))
            .or_else(|| self.main_screen());

        self.monitor_info_from_screen(screen)
    }

    /// Returns monitor geometry for screen index `num_screen` (`MacOSXFactory::getMonitorInfo`).
    pub fn get_monitor_info_by_index(&self, num_screen: i32) -> MonitorInfo {
        let screen = if num_screen >= 0 {
            self.display
                .screens
                .get(num_screen as usize)
                .or_else(|| self.main_screen())
        } else {
            self.main_screen()
        };

        self.monitor_info_from_screen(screen)
    }

    /// Returns the usable desktop work area in top-left skin coordinates (`MacOSXFactory::getWorkArea`).
    pub fn get_work_area(&self, _window: &GenericWindowDescriptor) -> SkinsRect {
        let Some(main) = self.main_screen() else {
            return SkinsRect::default();
        };

        // Convert from Cocoa coordinates (origin at bottom-left)
        // to skin coordinates (origin at top-left)
        let x = main.visible_frame.x as i32;
        let y = (main.frame.height - main.visible_frame.y - main.visible_frame.height) as i32;
        let w = main.visible_frame.width as i32;
        let h = main.visible_frame.height as i32;

        SkinsRect::new(x, y, x + w, y + h)
    }

    /// Returns mouse coordinates in top-left skin coordinates (`MacOSXFactory::getMousePos`).
    pub fn get_mouse_pos(&self) -> (i32, i32) {
        let main_height = self.main_screen().map(|s| s.frame.height).unwrap_or(0.0);
        let x = self.display.mouse_location.x as i32;
        // Convert from Cocoa coordinates
        let y = (main_height - self.display.mouse_location.y) as i32;
        (x, y)
    }

    /// Updates the active cursor and tracks hidden/visible transitions (`MacOSXFactory::changeCursor`).
    pub fn change_cursor(&self, cursor_type: CursorType) {
        let cursor = match cursor_type {
            CursorType::DefaultArrow => MacOsCursor::Arrow,
            CursorType::ResizeNs => MacOsCursor::ResizeUpDown,
            CursorType::ResizeWe => MacOsCursor::ResizeLeftRight,
            // macOS doesn't have a direct equivalent, use crosshair
            CursorType::ResizeNwse | CursorType::ResizeNesw => MacOsCursor::Crosshair,
            CursorType::NoCursor => {
                if !self.cursor_hidden.swap(true, Ordering::SeqCst) {
                    let mut guard = self
                        .current_cursor
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    *guard = MacOsCursor::Hidden;
                }
                return;
            }
        };

        if self.cursor_hidden.swap(false, Ordering::SeqCst) {
            // Mirror `[NSCursor unhide]` before `[cursor set]`
        }

        let mut guard = self
            .current_cursor
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *guard = cursor;
    }

    /// Recursively removes a directory or file (`MacOSXFactory::rmDir`).
    pub fn rm_dir(&mut self, path: impl AsRef<Path>) -> VlcResult<()> {
        let path = path.as_ref();
        if path.as_os_str().is_empty() {
            let msg = "empty path".to_string();
            self.log_warning(format!("Failed to remove directory: {msg}"));
            return Err(VlcError::InvalidArg(msg));
        }

        let result = match std::fs::symlink_metadata(path) {
            Ok(meta) if meta.file_type().is_dir() => std::fs::remove_dir_all(path),
            Ok(_) => std::fs::remove_file(path),
            Err(err) => Err(err),
        };

        if let Err(err) = result {
            self.log_warning(format!("Failed to remove directory: {err}"));
            return Err(VlcError::Io(err.to_string()));
        }

        Ok(())
    }

    /// Returns a read-only view of `m_windowMap`.
    pub fn window_map(&self) -> &BTreeMap<u64, u64> {
        &self.window_map
    }

    /// Returns mutable access to tracked windows (for testing/integration).
    pub fn windows_mut(&mut self) -> &mut [MacOsWindow] {
        &mut self.windows
    }

    /// Returns read-only access to tracked windows.
    pub fn windows(&self) -> &[MacOsWindow] {
        &self.windows
    }

    /// Returns the current display state.
    pub fn display_state(&self) -> &DisplayServerState {
        &self.display
    }

    /// Returns mutable access to the display state.
    pub fn display_state_mut(&mut self) -> &mut DisplayServerState {
        &mut self.display
    }

    /// Returns whether the cursor is currently hidden.
    pub fn is_cursor_hidden(&self) -> bool {
        self.cursor_hidden.load(Ordering::SeqCst)
    }

    /// Returns the last set `MacOsCursor`.
    pub fn current_cursor(&self) -> MacOsCursor {
        *self
            .current_cursor
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    /// Returns recorded diagnostic messages.
    pub fn logs(&self) -> &[LogEntry] {
        &self.logs
    }

    fn main_screen(&self) -> Option<&ScreenInfo> {
        self.display
            .screens
            .get(self.display.main_screen_index)
            .or_else(|| self.display.screens.first())
    }

    fn monitor_info_from_screen(&self, screen: Option<&ScreenInfo>) -> MonitorInfo {
        let Some(screen) = screen else {
            return MonitorInfo::default();
        };
        let main_height = self
            .main_screen()
            .map(|s| s.frame.height)
            .unwrap_or(screen.frame.height);
        MonitorInfo {
            x: screen.frame.x as i32,
            y: (main_height - screen.frame.y - screen.frame.height) as i32,
            width: screen.frame.width as i32,
            height: screen.frame.height as i32,
        }
    }

    fn log_debug(&mut self, message: impl Into<String>) {
        self.logs.push(LogEntry {
            level: LogLevel::Debug,
            message: message.into(),
        });
    }

    fn log_warning(&mut self, message: impl Into<String>) {
        self.logs.push(LogEntry {
            level: LogLevel::Warning,
            message: message.into(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_path_order_and_init_policy() {
        let cfg = ResourcePathConfig {
            user_data_dir: Some("/Users/vlc/Library/Application Support/org.videolan.vlc".into()),
            pkg_data_dir: Some("/usr/local/share/vlc".into()),
            bundle_resource_path: Some("/Applications/VLC.app/Contents/Resources".into()),
        };

        let mut factory = MacOsFactory::with_config(42, &cfg, DisplayServerState::default());
        assert_eq!(factory.get_dir_separator(), "/");
        assert_eq!(
            factory.get_resource_path(),
            &[
                "share/skins2",
                "/Users/vlc/Library/Application Support/org.videolan.vlc/skins",
                "/Users/vlc/Library/Application Support/org.videolan.vlc/skins2",
                "/usr/local/share/vlc/skins",
                "/usr/local/share/vlc/skins2",
                "/Applications/VLC.app/Contents/Resources/share/skins",
                "/Applications/VLC.app/Contents/Resources/share/skins2",
            ]
        );

        assert!(factory.init());
        assert!(factory.display_state().app_initialized);
        assert_eq!(
            factory.display_state().activation_policy,
            Some(ActivationPolicy::Regular)
        );
        factory.remove_from_task_bar();
        assert_eq!(
            factory.display_state().activation_policy,
            Some(ActivationPolicy::Accessory)
        );
        factory.add_in_task_bar();
        assert_eq!(
            factory.display_state().activation_policy,
            Some(ActivationPolicy::Regular)
        );
    }

    #[test]
    fn cocoa_to_skins_coordinate_conversions() {
        let display = DisplayServerState {
            screens: vec![
                ScreenInfo::new(
                    CocoaRect::new(0.0, 0.0, 1920.0, 1080.0),
                    CocoaRect::new(0.0, 64.0, 1920.0, 991.0),
                ),
                ScreenInfo::new(
                    CocoaRect::new(1920.0, 0.0, 1280.0, 720.0),
                    CocoaRect::new(1920.0, 0.0, 1280.0, 695.0),
                ),
            ],
            main_screen_index: 0,
            mouse_location: CocoaPoint::new(250.0, 900.0),
            app_initialized: false,
            activation_policy: None,
        };

        let factory = MacOsFactory::with_config(1, &ResourcePathConfig::default(), display);
        assert_eq!(factory.get_screen_width(), 1920);
        assert_eq!(factory.get_screen_height(), 1080);

        let dummy_win = GenericWindowDescriptor {
            id: 10,
            left: 0,
            top: 0,
            width: 800,
            height: 600,
            window_type: WindowType::TopWindow,
        };
        let work_area = factory.get_work_area(&dummy_win);
        assert_eq!(work_area, SkinsRect::new(0, 25, 1920, 1016));
        assert_eq!(work_area.width(), 1920);
        assert_eq!(work_area.height(), 991);

        assert_eq!(factory.get_mouse_pos(), (250, 180));
        assert_eq!(
            factory.get_monitor_info_by_index(1),
            MonitorInfo {
                x: 1920,
                y: 360,
                width: 1280,
                height: 720,
            }
        );
        // Out-of-range monitor index falls back to mainScreen
        assert_eq!(
            factory.get_monitor_info_by_index(99),
            MonitorInfo {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            }
        );
    }

    #[test]
    fn cursor_state_machine_and_window_minimize_restore() {
        let mut factory = MacOsFactory::new(7);
        factory.change_cursor(CursorType::ResizeNwse);
        assert!(!factory.is_cursor_hidden());
        assert_eq!(factory.current_cursor(), MacOsCursor::Crosshair);

        factory.change_cursor(CursorType::NoCursor);
        assert!(factory.is_cursor_hidden());
        assert_eq!(factory.current_cursor(), MacOsCursor::Hidden);

        factory.change_cursor(CursorType::ResizeNs);
        assert!(!factory.is_cursor_hidden());
        assert_eq!(factory.current_cursor(), MacOsCursor::ResizeUpDown);

        let desc_a = GenericWindowDescriptor {
            id: 100,
            left: 10,
            top: 20,
            width: 400,
            height: 300,
            window_type: WindowType::TopWindow,
        };
        let desc_b = GenericWindowDescriptor {
            id: 200,
            left: 30,
            top: 40,
            width: 200,
            height: 150,
            window_type: WindowType::VoutWindow,
        };

        let w1 = factory.create_os_window(&desc_a, true, false, None, WindowType::TopWindow);
        let w2 =
            factory.create_os_window(&desc_b, false, true, Some(w1.id), WindowType::VoutWindow);
        assert_eq!(factory.window_map().get(&w1.id), Some(&100));
        assert_eq!(factory.window_map().get(&w2.id), Some(&200));

        // Only visible, non-miniaturized windows get miniaturized.
        factory.windows_mut()[0].visible = true;
        factory.windows_mut()[1].visible = false;
        factory.minimize();
        assert!(factory.windows()[0].miniaturized);
        assert!(!factory.windows()[1].miniaturized);

        factory.restore();
        assert!(!factory.windows()[0].miniaturized);
        assert!(!factory.windows()[1].miniaturized);
    }

    #[test]
    fn rm_dir_removes_nested_tree_and_logs_error_on_missing_path() {
        let mut factory = MacOsFactory::new(9);
        let unique = format!(
            "vlc_macosx_factory_test_{}_{}",
            std::process::id(),
            factory.intf_id()
        );
        let root = std::env::temp_dir().join(unique);
        let nested = root.join("sub");
        std::fs::create_dir_all(&nested).expect("create temp dir");
        std::fs::write(nested.join("skin.xml"), b"<Theme/>").expect("write temp file");

        factory.rm_dir(&root).expect("rm_dir should succeed");
        assert!(!root.exists());

        let err = factory.rm_dir(&root).expect_err("missing path should err");
        assert!(matches!(err, VlcError::Io(_)));
        assert_eq!(factory.logs().last().map(|l| l.level), Some(LogLevel::Warning));
    }
}
