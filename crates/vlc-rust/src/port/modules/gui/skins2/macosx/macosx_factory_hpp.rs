//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_factory.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/macosx/macosx_factory.hpp`
//! - Copyright (C) 2026 the VideoLAN team
//! - Authors: Fletcher Holt, Felix Paul Kühne
//! - License: GPL-2.0-or-later

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use crate::prelude::*;

/// Directory separator on macOS (`m_dirSep`).
pub const MACOSX_DIR_SEPARATOR: &str = "/";

/// Cursor shapes supported by `OSFactory::CursorType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum CursorType {
    #[default]
    DefaultArrow = 0,
    ResizeNS = 1,
    ResizeWE = 2,
    ResizeNWSE = 3,
    ResizeNESW = 4,
    NoCursor = 5,
}

impl CursorType {
    fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::DefaultArrow,
            1 => Self::ResizeNS,
            2 => Self::ResizeWE,
            3 => Self::ResizeNWSE,
            4 => Self::ResizeNESW,
            5 => Self::NoCursor,
            _ => Self::DefaultArrow,
        }
    }

    /// Maps a cursor type to the macOS `NSCursor` kind used by `MacOSXFactory`.
    pub const fn macos_cursor_name(self) -> &'static str {
        match self {
            Self::DefaultArrow => "arrowCursor",
            Self::ResizeNS => "resizeUpDownCursor",
            Self::ResizeWE => "resizeLeftRightCursor",
            // macOS lacks diagonal resize cursors; upstream falls back to crosshair.
            Self::ResizeNWSE | Self::ResizeNESW => "crosshairCursor",
            Self::NoCursor => "hidden",
        }
    }
}

/// Window types corresponding to `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Activation policy corresponding to `NSApplicationActivationPolicy`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ActivationPolicy {
    #[default]
    Regular,
    Accessory,
}

/// Axis-aligned rectangle mirroring `SkinsRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinsRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl SkinsRect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn width(&self) -> i32 {
        self.right - self.left
    }

    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Monitor geometry in skin coordinates (origin at top-left of the primary screen).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MonitorInfo {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Cocoa screen frame and visible work area in bottom-left origin coordinates.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct CocoaScreen {
    pub frame_x: i32,
    pub frame_y: i32,
    pub frame_width: i32,
    pub frame_height: i32,
    pub visible_x: i32,
    pub visible_y: i32,
    pub visible_width: i32,
    pub visible_height: i32,
}

impl Default for CocoaScreen {
    fn default() -> Self {
        Self {
            frame_x: 0,
            frame_y: 0,
            frame_width: 1920,
            frame_height: 1080,
            visible_x: 0,
            visible_y: 0,
            visible_width: 1920,
            visible_height: 1055,
        }
    }
}

impl CocoaScreen {
    /// Converts a Cocoa bottom-left rectangle into skin top-left coordinates.
    pub const fn cocoa_rect_to_skin(
        main_screen_height: i32,
        origin_x: i32,
        origin_y: i32,
        width: i32,
        height: i32,
    ) -> MonitorInfo {
        MonitorInfo {
            x: origin_x,
            y: main_screen_height - origin_y - height,
            width,
            height,
        }
    }

    /// Converts the screen's full frame into skin coordinates.
    pub const fn to_monitor_info(&self, main_screen_height: i32) -> MonitorInfo {
        Self::cocoa_rect_to_skin(
            main_screen_height,
            self.frame_x,
            self.frame_y,
            self.frame_width,
            self.frame_height,
        )
    }

    /// Converts the screen's visible frame (work area) into a `SkinsRect`.
    pub const fn to_work_area(&self, main_screen_height: i32) -> SkinsRect {
        let m = Self::cocoa_rect_to_skin(
            main_screen_height,
            self.visible_x,
            self.visible_y,
            self.visible_width,
            self.visible_height,
        );
        SkinsRect::new(m.x, m.y, m.x + m.width, m.y + m.height)
    }
}

/// Pure-Rust representation of `GenericWindow` referenced by `MacOSXFactory`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericWindow {
    pub id: usize,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub window_type: WindowType,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub visible: bool,
}

impl GenericWindow {
    pub fn new(
        id: usize,
        left: i32,
        top: i32,
        drag_drop: bool,
        play_on_drop: bool,
        window_type: WindowType,
    ) -> Self {
        Self {
            id,
            left,
            top,
            width: 0,
            height: 0,
            window_type,
            drag_drop,
            play_on_drop,
            visible: false,
        }
    }
}

/// Pure-Rust representation of `OSGraphics` (`MacOSXGraphics`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OSGraphics {
    pub intf_id: usize,
    pub width: i32,
    pub height: i32,
}

/// Pure-Rust representation of the singleton `OSLoop` (`MacOSXLoop`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OSLoop {
    pub intf_id: usize,
    pub running: bool,
}

/// Pure-Rust representation of `CmdGeneric`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CmdGeneric {
    pub name: String,
}

impl CmdGeneric {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// Pure-Rust representation of `OSTimer` (`MacOSXTimer`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OSTimer {
    pub intf_id: usize,
    pub cmd: CmdGeneric,
    pub interval: VlcTick,
    pub one_shot: bool,
    pub active: bool,
}

/// Pure-Rust representation of `OSWindow` (`MacOSXWindow`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OSWindow {
    pub handle: usize,
    pub generic_window_id: usize,
    pub parent_handle: Option<usize>,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub window_type: WindowType,
    pub screen_index: usize,
    pub visible: bool,
    pub miniaturized: bool,
}

/// Pure-Rust representation of `OSTooltip` (`MacOSXTooltip`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OSTooltip {
    pub intf_id: usize,
    pub text: String,
    pub visible: bool,
}

/// Pure-Rust representation of `OSPopup` (`MacOSXPopup`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OSPopup {
    pub intf_id: usize,
    pub items: Vec<String>,
}

/// Abstract factory interface corresponding to `OSFactory` in `os_factory.hpp`.
pub trait OSFactory {
    fn init(&mut self) -> bool;
    fn create_os_graphics(&self, width: i32, height: i32) -> OSGraphics;
    fn get_os_loop(&mut self) -> &mut OSLoop;
    fn destroy_os_loop(&mut self);
    fn create_os_timer(&self, cmd: CmdGeneric) -> OSTimer;
    fn minimize(&mut self);
    fn restore(&mut self);
    fn add_in_tray(&mut self);
    fn remove_from_tray(&mut self);
    fn add_in_task_bar(&mut self);
    fn remove_from_task_bar(&mut self);
    fn create_os_window(
        &mut self,
        window: GenericWindow,
        drag_drop: bool,
        play_on_drop: bool,
        parent_handle: Option<usize>,
        window_type: WindowType,
    ) -> OSWindow;
    fn create_os_tooltip(&self) -> OSTooltip;
    fn create_os_popup(&self) -> OSPopup;
    fn get_dir_separator(&self) -> &str;
    fn get_resource_path(&self) -> &[String];
    fn get_screen_width(&self) -> i32;
    fn get_screen_height(&self) -> i32;
    fn get_monitor_info_window(&self, window: Option<&OSWindow>) -> MonitorInfo;
    fn get_monitor_info_screen(&self, num_screen: i32) -> MonitorInfo;
    fn get_work_area(&self, window: &GenericWindow) -> SkinsRect;
    fn get_mouse_pos(&self) -> (i32, i32);
    fn change_cursor(&self, cursor_type: CursorType);
    fn rm_dir(&self, path: &str) -> VlcResult<()>;
}

/// Class used to instantiate macOS-specific skins2 objects (`MacOSXFactory`).
#[derive(Debug)]
pub struct MacOSXFactory {
    /// Interface thread identifier (`intf_thread_t*`).
    intf_id: usize,
    /// Map to find the `GenericWindow` associated with a native window handle (`m_windowMap`).
    pub window_map: BTreeMap<usize, GenericWindow>,
    /// Directory separator (`m_dirSep`).
    dir_sep: String,
    /// Ordered list of skin resource search paths (`m_resourcePath`).
    resource_path: Vec<String>,
    /// Singleton event loop instance managed by `get_os_loop` / `destroy_os_loop`.
    os_loop: Option<OSLoop>,
    /// Tracked native windows for minimize / restore orchestration.
    windows: BTreeMap<usize, OSWindow>,
    next_window_handle: usize,
    initialized: bool,
    activation_policy: ActivationPolicy,
    in_tray: bool,
    screens: Vec<CocoaScreen>,
    cocoa_mouse_pos: (i32, i32),
    cursor_hidden: AtomicBool,
    current_cursor: AtomicU8,
}

impl MacOSXFactory {
    /// Constructs a new `MacOSXFactory` bound to `intf_id`, populating default resource paths.
    pub fn new(intf_id: usize) -> Self {
        Self::with_directories(intf_id, None, None, None)
    }

    /// Constructs a `MacOSXFactory` with optional user data, system data, and app bundle paths.
    pub fn with_directories(
        intf_id: usize,
        user_data_dir: Option<&str>,
        sys_data_dir: Option<&str>,
        bundle_resource_path: Option<&str>,
    ) -> Self {
        let mut resource_path = vec!["share/skins2".to_string()];

        if let Some(dir) = user_data_dir.filter(|s| !s.is_empty()) {
            resource_path.push(format!("{dir}/skins"));
            resource_path.push(format!("{dir}/skins2"));
        }
        if let Some(dir) = sys_data_dir.filter(|s| !s.is_empty()) {
            resource_path.push(format!("{dir}/skins"));
            resource_path.push(format!("{dir}/skins2"));
        }
        if let Some(dir) = bundle_resource_path.filter(|s| !s.is_empty()) {
            resource_path.push(format!("{dir}/share/skins"));
            resource_path.push(format!("{dir}/share/skins2"));
        }

        Self {
            intf_id,
            window_map: BTreeMap::new(),
            dir_sep: MACOSX_DIR_SEPARATOR.to_string(),
            resource_path,
            os_loop: None,
            windows: BTreeMap::new(),
            next_window_handle: 1,
            initialized: false,
            activation_policy: ActivationPolicy::Regular,
            in_tray: false,
            screens: vec![CocoaScreen::default()],
            cocoa_mouse_pos: (0, 0),
            cursor_hidden: AtomicBool::new(false),
            current_cursor: AtomicU8::new(CursorType::DefaultArrow as u8),
        }
    }

    /// Returns the associated interface thread identifier.
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Returns whether `init()` has completed.
    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Returns the current macOS application activation policy.
    pub const fn activation_policy(&self) -> ActivationPolicy {
        self.activation_policy
    }

    /// Returns whether the Dock/tray item state is active.
    pub const fn is_in_tray(&self) -> bool {
        self.in_tray
    }

    /// Configures available Cocoa displays (index 0 is treated as mainScreen).
    pub fn set_screens(&mut self, screens: Vec<CocoaScreen>) {
        if screens.is_empty() {
            self.screens = vec![CocoaScreen::default()];
        } else {
            self.screens = screens;
        }
    }

    /// Sets the current Cocoa mouse position (origin at bottom-left of mainScreen).
    pub fn set_cocoa_mouse_pos(&mut self, x: i32, y: i32) {
        self.cocoa_mouse_pos = (x, y);
    }

    /// Sets visibility and miniaturization state for a tracked native window.
    pub fn set_window_state(&mut self, handle: usize, visible: bool, miniaturized: bool) -> bool {
        if let Some(win) = self.windows.get_mut(&handle) {
            win.visible = visible;
            win.miniaturized = miniaturized;
            if let Some(gw) = self.window_map.get_mut(&handle) {
                gw.visible = visible;
            }
            true
        } else {
            false
        }
    }

    /// Looks up a tracked native window by handle.
    pub fn get_window(&self, handle: usize) -> Option<&OSWindow> {
        self.windows.get(&handle)
    }

    /// Returns whether the cursor is currently hidden.
    pub fn is_cursor_hidden(&self) -> bool {
        self.cursor_hidden.load(Ordering::Relaxed)
    }

    /// Returns the active cursor type.
    pub fn current_cursor(&self) -> CursorType {
        CursorType::from_u8(self.current_cursor.load(Ordering::Relaxed))
    }

    fn main_screen(&self) -> CocoaScreen {
        self.screens.first().copied().unwrap_or_default()
    }

    /// Initialization method (`MacOSXFactory::init`).
    pub fn init(&mut self) -> bool {
        self.activation_policy = ActivationPolicy::Regular;
        self.initialized = true;
        true
    }

    /// Instantiates an `OSGraphics` object (`MacOSXFactory::createOSGraphics`).
    pub fn create_os_graphics(&self, width: i32, height: i32) -> OSGraphics {
        OSGraphics {
            intf_id: self.intf_id,
            width: width.max(0),
            height: height.max(0),
        }
    }

    /// Gets the singleton `OSLoop` instance (`MacOSXFactory::getOSLoop`).
    pub fn get_os_loop(&mut self) -> &mut OSLoop {
        let intf_id = self.intf_id;
        self.os_loop.get_or_insert_with(|| OSLoop {
            intf_id,
            running: true,
        })
    }

    /// Destroys the singleton `OSLoop` instance (`MacOSXFactory::destroyOSLoop`).
    pub fn destroy_os_loop(&mut self) {
        self.os_loop = None;
    }

    /// Instantiates an `OSTimer` with the given command (`MacOSXFactory::createOSTimer`).
    pub fn create_os_timer(&self, cmd: CmdGeneric) -> OSTimer {
        OSTimer {
            intf_id: self.intf_id,
            cmd,
            interval: VLC_TICK_INVALID,
            one_shot: false,
            active: false,
        }
    }

    /// Minimizes all visible, non-miniaturized windows (`MacOSXFactory::minimize`).
    pub fn minimize(&mut self) {
        for win in self.windows.values_mut() {
            if win.visible && !win.miniaturized {
                win.miniaturized = true;
            }
        }
    }

    /// Restores all miniaturized windows (`MacOSXFactory::restore`).
    pub fn restore(&mut self) {
        for win in self.windows.values_mut() {
            if win.miniaturized {
                win.miniaturized = false;
            }
        }
    }

    /// Adds an icon in the system tray (`MacOSXFactory::addInTray`).
    pub fn add_in_tray(&mut self) {
        self.in_tray = true;
    }

    /// Removes the icon from the system tray (`MacOSXFactory::removeFromTray`).
    pub fn remove_from_tray(&mut self) {
        self.in_tray = false;
    }

    /// Shows the task in the task bar / Dock (`MacOSXFactory::addInTaskBar`).
    pub fn add_in_task_bar(&mut self) {
        self.activation_policy = ActivationPolicy::Regular;
    }

    /// Removes the task from the task bar / Dock (`MacOSXFactory::removeFromTaskBar`).
    pub fn remove_from_task_bar(&mut self) {
        self.activation_policy = ActivationPolicy::Accessory;
    }

    /// Instantiates an `OSWindow` and registers it in `window_map` (`MacOSXFactory::createOSWindow`).
    pub fn create_os_window(
        &mut self,
        window: GenericWindow,
        drag_drop: bool,
        play_on_drop: bool,
        parent_handle: Option<usize>,
        window_type: WindowType,
    ) -> OSWindow {
        let handle = self.next_window_handle;
        self.next_window_handle = self.next_window_handle.saturating_add(1);

        let generic_window_id = window.id;
        let visible = window.visible;
        self.window_map.insert(handle, window);

        let os_win = OSWindow {
            handle,
            generic_window_id,
            parent_handle,
            drag_drop,
            play_on_drop,
            window_type,
            screen_index: 0,
            visible,
            miniaturized: false,
        };
        self.windows.insert(handle, os_win.clone());
        os_win
    }

    /// Instantiates an `OSTooltip` (`MacOSXFactory::createOSTooltip`).
    pub fn create_os_tooltip(&self) -> OSTooltip {
        OSTooltip {
            intf_id: self.intf_id,
            text: String::new(),
            visible: false,
        }
    }

    /// Instantiates an `OSPopup` (`MacOSXFactory::createOSPopup`).
    pub fn create_os_popup(&self) -> OSPopup {
        OSPopup {
            intf_id: self.intf_id,
            items: Vec::new(),
        }
    }

    /// Gets the directory separator (`MacOSXFactory::getDirSeparator`).
    pub fn get_dir_separator(&self) -> &str {
        &self.dir_sep
    }

    /// Gets the resource path list (`MacOSXFactory::getResourcePath`).
    pub fn get_resource_path(&self) -> &[String] {
        &self.resource_path
    }

    /// Gets the main screen width (`MacOSXFactory::getScreenWidth`).
    pub fn get_screen_width(&self) -> i32 {
        self.main_screen().frame_width
    }

    /// Gets the main screen height (`MacOSXFactory::getScreenHeight`).
    pub fn get_screen_height(&self) -> i32 {
        self.main_screen().frame_height
    }

    /// Gets monitor information for a given `OSWindow` (`MacOSXFactory::getMonitorInfo(OSWindow*, ...)`).
    pub fn get_monitor_info_window(&self, window: Option<&OSWindow>) -> MonitorInfo {
        let main = self.main_screen();
        let screen = window
            .and_then(|w| self.screens.get(w.screen_index).copied())
            .unwrap_or(main);
        screen.to_monitor_info(main.frame_height)
    }

    /// Gets monitor information for a screen index (`MacOSXFactory::getMonitorInfo(int, ...)`).
    pub fn get_monitor_info_screen(&self, num_screen: i32) -> MonitorInfo {
        let main = self.main_screen();
        let screen = usize::try_from(num_screen)
            .ok()
            .and_then(|idx| self.screens.get(idx).copied())
            .unwrap_or(main);
        screen.to_monitor_info(main.frame_height)
    }

    /// Gets the work area (screen area without menu bar/Dock) (`MacOSXFactory::getWorkArea`).
    pub fn get_work_area(&self, _window: &GenericWindow) -> SkinsRect {
        let main = self.main_screen();
        main.to_work_area(main.frame_height)
    }

    /// Gets the mouse position in skin top-left coordinates (`MacOSXFactory::getMousePos`).
    pub fn get_mouse_pos(&self) -> (i32, i32) {
        let main_h = self.main_screen().frame_height;
        (self.cocoa_mouse_pos.0, main_h - self.cocoa_mouse_pos.1)
    }

    /// Changes the cursor (`MacOSXFactory::changeCursor`).
    pub fn change_cursor(&self, cursor_type: CursorType) {
        if cursor_type == CursorType::NoCursor {
            self.cursor_hidden.store(true, Ordering::Relaxed);
            self.current_cursor
                .store(CursorType::NoCursor as u8, Ordering::Relaxed);
            return;
        }

        if self.cursor_hidden.load(Ordering::Relaxed) {
            self.cursor_hidden.store(false, Ordering::Relaxed);
        }
        self.current_cursor
            .store(cursor_type as u8, Ordering::Relaxed);
    }

    /// Deletes a directory recursively (`MacOSXFactory::rmDir`).
    pub fn rm_dir(&self, path: &str) -> VlcResult<()> {
        if path.is_empty() {
            return Err(VlcError::InvalidArg("empty path".to_string()));
        }
        let target = Path::new(path);
        if !target.exists() {
            return Err(VlcError::NotFound(path.to_string()));
        }
        if target.is_dir() {
            std::fs::remove_dir_all(target).map_err(|e| VlcError::Io(e.to_string()))
        } else {
            std::fs::remove_file(target).map_err(|e| VlcError::Io(e.to_string()))
        }
    }
}

impl OSFactory for MacOSXFactory {
    fn init(&mut self) -> bool {
        MacOSXFactory::init(self)
    }

    fn create_os_graphics(&self, width: i32, height: i32) -> OSGraphics {
        MacOSXFactory::create_os_graphics(self, width, height)
    }

    fn get_os_loop(&mut self) -> &mut OSLoop {
        MacOSXFactory::get_os_loop(self)
    }

    fn destroy_os_loop(&mut self) {
        MacOSXFactory::destroy_os_loop(self)
    }

    fn create_os_timer(&self, cmd: CmdGeneric) -> OSTimer {
        MacOSXFactory::create_os_timer(self, cmd)
    }

    fn minimize(&mut self) {
        MacOSXFactory::minimize(self)
    }

    fn restore(&mut self) {
        MacOSXFactory::restore(self)
    }

    fn add_in_tray(&mut self) {
        MacOSXFactory::add_in_tray(self)
    }

    fn remove_from_tray(&mut self) {
        MacOSXFactory::remove_from_tray(self)
    }

    fn add_in_task_bar(&mut self) {
        MacOSXFactory::add_in_task_bar(self)
    }

    fn remove_from_task_bar(&mut self) {
        MacOSXFactory::remove_from_task_bar(self)
    }

    fn create_os_window(
        &mut self,
        window: GenericWindow,
        drag_drop: bool,
        play_on_drop: bool,
        parent_handle: Option<usize>,
        window_type: WindowType,
    ) -> OSWindow {
        MacOSXFactory::create_os_window(
            self,
            window,
            drag_drop,
            play_on_drop,
            parent_handle,
            window_type,
        )
    }

    fn create_os_tooltip(&self) -> OSTooltip {
        MacOSXFactory::create_os_tooltip(self)
    }

    fn create_os_popup(&self) -> OSPopup {
        MacOSXFactory::create_os_popup(self)
    }

    fn get_dir_separator(&self) -> &str {
        MacOSXFactory::get_dir_separator(self)
    }

    fn get_resource_path(&self) -> &[String] {
        MacOSXFactory::get_resource_path(self)
    }

    fn get_screen_width(&self) -> i32 {
        MacOSXFactory::get_screen_width(self)
    }

    fn get_screen_height(&self) -> i32 {
        MacOSXFactory::get_screen_height(self)
    }

    fn get_monitor_info_window(&self, window: Option<&OSWindow>) -> MonitorInfo {
        MacOSXFactory::get_monitor_info_window(self, window)
    }

    fn get_monitor_info_screen(&self, num_screen: i32) -> MonitorInfo {
        MacOSXFactory::get_monitor_info_screen(self, num_screen)
    }

    fn get_work_area(&self, window: &GenericWindow) -> SkinsRect {
        MacOSXFactory::get_work_area(self, window)
    }

    fn get_mouse_pos(&self) -> (i32, i32) {
        MacOSXFactory::get_mouse_pos(self)
    }

    fn change_cursor(&self, cursor_type: CursorType) {
        MacOSXFactory::change_cursor(self, cursor_type)
    }

    fn rm_dir(&self, path: &str) -> VlcResult<()> {
        MacOSXFactory::rm_dir(self, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_paths_and_init_match_macosx_conventions() {
        let mut factory = MacOSXFactory::with_directories(
            42,
            Some("/Users/test/Library/Application Support/org.videolan.vlc"),
            Some("/usr/local/share/vlc"),
            Some("/Applications/VLC.app/Contents/Resources"),
        );

        assert_eq!(factory.intf_id(), 42);
        assert_eq!(factory.get_dir_separator(), "/");
        assert!(!factory.is_initialized());
        assert!(factory.init());
        assert!(factory.is_initialized());
        assert_eq!(factory.activation_policy(), ActivationPolicy::Regular);

        assert_eq!(
            factory.get_resource_path(),
            &[
                "share/skins2",
                "/Users/test/Library/Application Support/org.videolan.vlc/skins",
                "/Users/test/Library/Application Support/org.videolan.vlc/skins2",
                "/usr/local/share/vlc/skins",
                "/usr/local/share/vlc/skins2",
                "/Applications/VLC.app/Contents/Resources/share/skins",
                "/Applications/VLC.app/Contents/Resources/share/skins2",
            ]
        );

        factory.remove_from_task_bar();
        assert_eq!(factory.activation_policy(), ActivationPolicy::Accessory);
        factory.add_in_task_bar();
        assert_eq!(factory.activation_policy(), ActivationPolicy::Regular);
    }

    #[test]
    fn cocoa_to_skin_coordinate_conversions() {
        let mut factory = MacOSXFactory::new(1);
        factory.set_screens(vec![
            CocoaScreen {
                frame_x: 0,
                frame_y: 0,
                frame_width: 1920,
                frame_height: 1080,
                visible_x: 0,
                visible_y: 70, // 70px Dock at bottom
                visible_width: 1920,
                visible_height: 985, // 25px menu bar at top
            },
            CocoaScreen {
                frame_x: 1920,
                frame_y: 100,
                frame_width: 1280,
                frame_height: 720,
                visible_x: 1920,
                visible_y: 100,
                visible_width: 1280,
                visible_height: 720,
            },
        ]);

        assert_eq!(factory.get_screen_width(), 1920);
        assert_eq!(factory.get_screen_height(), 1080);

        let gw = GenericWindow::new(7, 0, 0, true, false, WindowType::TopWindow);
        let work = factory.get_work_area(&gw);
        assert_eq!(work, SkinsRect::new(0, 25, 1920, 1010));
        assert_eq!(work.width(), 1920);
        assert_eq!(work.height(), 985);

        // Secondary monitor: y = 1080 - 100 - 720 = 260
        let sec = factory.get_monitor_info_screen(1);
        assert_eq!(
            sec,
            MonitorInfo {
                x: 1920,
                y: 260,
                width: 1280,
                height: 720,
            }
        );
        // Out-of-bounds falls back to mainScreen
        assert_eq!(
            factory.get_monitor_info_screen(99),
            MonitorInfo {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            }
        );

        factory.set_cocoa_mouse_pos(500, 200);
        assert_eq!(factory.get_mouse_pos(), (500, 880));
    }

    #[test]
    fn window_map_minimize_restore_and_cursor_state() {
        let mut factory = MacOSXFactory::new(9);
        let gw1 = GenericWindow::new(10, 0, 0, true, true, WindowType::TopWindow);
        let gw2 = GenericWindow::new(11, 10, 20, false, false, WindowType::VoutWindow);

        let w1 = factory.create_os_window(gw1, true, true, None, WindowType::TopWindow);
        let w2 = factory.create_os_window(gw2, false, false, Some(w1.handle), WindowType::VoutWindow);

        assert_eq!(factory.window_map.len(), 2);
        assert_eq!(factory.window_map.get(&w1.handle).map(|w| w.id), Some(10));
        assert_eq!(w2.parent_handle, Some(w1.handle));

        assert!(factory.set_window_state(w1.handle, true, false));
        assert!(factory.set_window_state(w2.handle, false, false));

        factory.minimize();
        assert!(factory.get_window(w1.handle).unwrap().miniaturized);
        // Invisible window is not miniaturized
        assert!(!factory.get_window(w2.handle).unwrap().miniaturized);

        factory.restore();
        assert!(!factory.get_window(w1.handle).unwrap().miniaturized);

        factory.change_cursor(CursorType::NoCursor);
        assert!(factory.is_cursor_hidden());
        assert_eq!(factory.current_cursor(), CursorType::NoCursor);

        factory.change_cursor(CursorType::ResizeNS);
        assert!(!factory.is_cursor_hidden());
        assert_eq!(factory.current_cursor(), CursorType::ResizeNS);
        assert_eq!(CursorType::ResizeNWSE.macos_cursor_name(), "crosshairCursor");
    }

    #[test]
    fn os_loop_singleton_and_rm_dir_behavior() {
        let mut factory = MacOSXFactory::new(3);
        assert!(factory.get_os_loop().running);
        factory.destroy_os_loop();
        assert!(factory.get_os_loop().running);

        let err = factory.rm_dir("").unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let tmp_dir = std::env::temp_dir().join(format!(
            "mediastrike_macosx_factory_rmdir_test_{}",
            std::process::id()
        ));
        let nested = tmp_dir.join("sub");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("skin.xml"), b"<Theme/>").unwrap();

        factory.rm_dir(tmp_dir.to_str().unwrap()).unwrap();
        assert!(!tmp_dir.exists());
    }
}
