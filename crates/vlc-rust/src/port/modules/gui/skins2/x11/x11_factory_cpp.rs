//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_factory.cpp`
//! (and its interface contract from `modules/gui/skins2/x11/x11_factory.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/x11/x11_factory.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

use crate::prelude::*;

/// Sentinel X11 resource identifier equivalent to Xlib's `None` (`0`).
pub const X11_NONE: u64 = 0;

/// Default POSIX/X11 directory separator used by `X11Factory`.
pub const X11_DIR_SEPARATOR: &str = "/";

/// Relative fallback skins2 data path appended during initialization.
pub const X11_SHARE_SKINS2_DIR: &str = "share/skins2";

/// X11 window identifier (`Window`).
pub type X11WindowId = u64;

/// X11 cursor identifier (`Cursor`).
pub type X11CursorId = u64;

/// X11 atom identifier (`Atom`).
pub type X11Atom = u64;

/// Cursor types defined by `OSFactory::CursorType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum CursorType {
    DefaultArrow,
    ResizeNS,
    ResizeWE,
    ResizeNWSE,
    ResizeNESW,
    NoCursor,
}

/// Mapping from `OSFactory::CursorType_t` to Xcursor library names,
/// matching the static `cursors[]` table in `X11Factory::initCursors`.
pub const CURSOR_THEME_NAMES: &[(CursorType, &str)] = &[
    (CursorType::DefaultArrow, "left_ptr"),
    (CursorType::ResizeNWSE, "bottom_right_corner"),
    (CursorType::ResizeNS, "bottom_side"),
    (CursorType::ResizeWE, "right_side"),
    (CursorType::ResizeNESW, "bottom_left_corner"),
];

/// Window classification defined by `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Rectangular bounds matching `SkinsRect` (`left`, `top`, `right`, `bottom`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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

/// Axis-aligned rectangle with origin and size (`XRectangle` / X11 geometry).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct X11Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl X11Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Computes intersection area in pixels with another rectangle, matching
    /// `XUnionRectWithRegion` + `XIntersectRegion` + `XClipBox`.
    pub fn intersection_area(&self, other: &Self) -> u64 {
        let x1 = self.x.max(other.x);
        let y1 = self.y.max(other.y);
        let x2 = (self.x.saturating_add(self.width)).min(other.x.saturating_add(other.width));
        let y2 = (self.y.saturating_add(self.height)).min(other.y.saturating_add(other.height));
        let w = (x2 - x1).max(0) as u64;
        let h = (y2 - y1).max(0) as u64;
        w.saturating_mul(h)
    }
}

/// Xinerama monitor descriptor matching `XineramaScreenInfo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct XineramaScreenInfo {
    pub screen_number: i32,
    pub x_org: i16,
    pub y_org: i16,
    pub width: i16,
    pub height: i16,
}

impl XineramaScreenInfo {
    pub const fn as_rect(&self) -> X11Rect {
        X11Rect {
            x: self.x_org as i32,
            y: self.y_org as i32,
            width: self.width as i32,
            height: self.height as i32,
        }
    }
}

/// Generic window metadata tracked by `X11Factory::m_windowMap`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericWindowInfo {
    pub window_id: X11WindowId,
    pub window_type: WindowType,
}

/// Drag-and-drop handler entry tracked by `X11Factory::m_dndMap`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11DragDropInfo {
    pub window_id: X11WindowId,
    pub play_on_drop: bool,
}

/// Associative container mirroring `X11Factory::ptrmap<K, V>`:
/// immutable lookup yields `Option<&V>` without inserting default entries.
#[derive(Debug, Clone)]
pub struct PtrMap<K: Ord, V> {
    inner: BTreeMap<K, V>,
}

impl<K: Ord, V> Default for PtrMap<K, V> {
    fn default() -> Self {
        Self {
            inner: BTreeMap::new(),
        }
    }
}

impl<K: Ord, V> PtrMap<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.inner.insert(key, value)
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.inner.get(key)
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        self.inner.get_mut(key)
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        self.inner.remove(key)
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

/// Model of `X11Display` state queried and mutated by `X11Factory`.
#[derive(Debug, Clone)]
pub struct X11Display {
    pub intf_name: String,
    pub connected: bool,
    pub connection_number: i32,
    pub default_screen: i32,
    pub display_width: i32,
    pub display_height: i32,
    pub root_window: X11WindowId,
    pub main_window: X11WindowId,
    pub net_workarea_atom: X11Atom,
    pub net_workarea_rect: Option<[i32; 4]>,
    pub xinerama_screens: Vec<XineramaScreenInfo>,
    pub window_geometries: HashMap<X11WindowId, X11Rect>,
    pub mouse_pos: (i32, i32),
    pub iconified_windows: Vec<X11WindowId>,
    pub defined_cursors: HashMap<X11WindowId, X11CursorId>,
    pub freed_cursors: Vec<X11CursorId>,
    next_cursor_id: X11CursorId,
}

impl Default for X11Display {
    fn default() -> Self {
        Self {
            intf_name: String::from("skins2"),
            connected: true,
            connection_number: 3,
            default_screen: 0,
            display_width: 1920,
            display_height: 1080,
            root_window: 1,
            main_window: 2,
            net_workarea_atom: X11_NONE,
            net_workarea_rect: None,
            xinerama_screens: Vec::new(),
            window_geometries: HashMap::new(),
            mouse_pos: (0, 0),
            iconified_windows: Vec::new(),
            defined_cursors: HashMap::new(),
            freed_cursors: Vec::new(),
            next_cursor_id: 100,
        }
    }
}

impl X11Display {
    pub fn new(intf_name: impl Into<String>) -> Self {
        Self {
            intf_name: intf_name.into(),
            ..Self::default()
        }
    }

    pub fn is_valid(&self) -> bool {
        self.connected
    }

    pub fn alloc_cursor(&mut self) -> X11CursorId {
        let id = self.next_cursor_id;
        self.next_cursor_id = self.next_cursor_id.saturating_add(1);
        id
    }

    pub fn free_cursor(&mut self, cursor: X11CursorId) {
        if cursor != X11_NONE {
            self.freed_cursors.push(cursor);
        }
    }

    pub fn define_cursor(&mut self, window: X11WindowId, cursor: X11CursorId) {
        if window != X11_NONE {
            self.defined_cursors.insert(window, cursor);
        }
    }

    pub fn iconify_main_window(&mut self) {
        if self.main_window != X11_NONE {
            self.iconified_windows.push(self.main_window);
        }
    }
}

/// Timer loop state (`X11TimerLoop`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11TimerLoop {
    pub intf_name: String,
    pub connection_number: i32,
}

/// Singleton event loop handle (`X11Loop`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11Loop {
    pub intf_name: String,
    pub connection_number: i32,
}

/// Offscreen graphics surface handle (`X11Graphics`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11Graphics {
    pub intf_name: String,
    pub width: i32,
    pub height: i32,
}

/// X11 timer handle (`X11Timer`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11Timer {
    pub intf_name: String,
    pub command_name: String,
}

/// X11 native window handle (`X11Window`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11Window {
    pub intf_name: String,
    pub drawable: X11WindowId,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub parent: Option<X11WindowId>,
    pub window_type: WindowType,
}

/// X11 tooltip handle (`X11Tooltip`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11Tooltip {
    pub intf_name: String,
}

/// X11 popup menu handle (`X11Popup`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11Popup {
    pub intf_name: String,
}

/// Initialization environment supplied to `X11Factory::init`, mirroring
/// `vlc_xlib_init`, `config_GetUserDir`, `config_GetSysPath`, and X11 display setup.
#[derive(Debug, Clone)]
pub struct X11InitEnv {
    pub xlib_init_ok: bool,
    pub user_data_dir: Option<String>,
    pub sys_skins_dir: Option<String>,
    pub display: X11Display,
}

impl Default for X11InitEnv {
    fn default() -> Self {
        Self {
            xlib_init_ok: true,
            user_data_dir: None,
            sys_skins_dir: None,
            display: X11Display::default(),
        }
    }
}

/// Pure-Rust port of VLC's `X11Factory` (`OSFactory` implementation for X11).
#[derive(Debug)]
pub struct X11Factory {
    pub intf_name: String,
    /// Map to find the `GenericWindow` associated to an `X11Window`.
    pub window_map: PtrMap<X11WindowId, GenericWindowInfo>,
    /// Map to find the DnD object (`X11DragDrop`) associated to an `X11Window`.
    pub dnd_map: PtrMap<X11WindowId, X11DragDropInfo>,
    display: Option<X11Display>,
    timer_loop: Option<X11TimerLoop>,
    os_loop: Option<X11Loop>,
    dir_sep: String,
    resource_path: Vec<String>,
    screen_width: i32,
    screen_height: i32,
    cursors: BTreeMap<CursorType, X11CursorId>,
    pointer_window: X11WindowId,
    vout_window: X11WindowId,
    empty_cursor: X11CursorId,
    diagnostics: Vec<String>,
}

impl X11Factory {
    /// Constructs an uninitialized `X11Factory` (call `init` before use).
    pub fn new(intf_name: impl Into<String>) -> Self {
        Self {
            intf_name: intf_name.into(),
            window_map: PtrMap::new(),
            dnd_map: PtrMap::new(),
            display: None,
            timer_loop: None,
            os_loop: None,
            dir_sep: String::from(X11_DIR_SEPARATOR),
            resource_path: Vec::new(),
            screen_width: 0,
            screen_height: 0,
            cursors: BTreeMap::new(),
            pointer_window: X11_NONE,
            vout_window: X11_NONE,
            empty_cursor: X11_NONE,
            diagnostics: Vec::new(),
        }
    }

    /// Releases the empty cursor and tears down timer loop & display state
    /// (mirrors `X11Factory::~X11Factory`).
    pub fn shutdown(&mut self) {
        if self.empty_cursor != X11_NONE {
            if let Some(display) = self.display.as_mut() {
                display.free_cursor(self.empty_cursor);
            }
            self.empty_cursor = X11_NONE;
        }
        self.timer_loop = None;
        self.os_loop = None;
        self.display = None;
    }

    /// Initializes Xlib threading, display connection, timer loop, resource search
    /// paths, monitor geometry, Xinerama diagnostics, and cursors.
    pub fn init(&mut self, env: X11InitEnv) -> VlcResult<()> {
        if !env.xlib_init_ok {
            let msg = "initializing xlib for multi-threading failed";
            self.diagnostics.push(msg.to_string());
            return Err(VlcError::Generic(msg.to_string()));
        }

        if !env.display.is_valid() {
            self.display = Some(env.display);
            return Err(VlcError::Generic(
                "X11 display connection failed".to_string(),
            ));
        }

        let conn_num = env.display.connection_number;
        self.display = Some(env.display);
        self.timer_loop = Some(X11TimerLoop {
            intf_name: self.intf_name.clone(),
            connection_number: conn_num,
        });

        self.resource_path.clear();
        if let Some(user_dir) = env.user_data_dir {
            self.resource_path.push(format!("{user_dir}/skins2"));
        }
        self.resource_path.push(X11_SHARE_SKINS2_DIR.to_string());
        if let Some(sys_dir) = env.sys_skins_dir {
            self.resource_path.push(sys_dir);
        }

        let (w, h) = self.get_default_geometry()?;
        self.screen_width = w;
        self.screen_height = h;

        if let Some(display) = &self.display {
            let screens = &display.xinerama_screens;
            if !screens.is_empty() {
                self.diagnostics
                    .push(format!("number of monitors detected : {}", screens.len()));
                for (i, info) in screens.iter().enumerate() {
                    self.diagnostics.push(format!(
                        "  monitor #{} : {}x{} at +{}+{}",
                        i, info.width, info.height, info.x_org, info.y_org
                    ));
                }
            }
        }

        self.init_cursors()?;
        Ok(())
    }

    pub fn create_os_graphics(&self, width: i32, height: i32) -> VlcResult<X11Graphics> {
        if self.display.is_none() {
            return Err(VlcError::NoObj);
        }
        Ok(X11Graphics {
            intf_name: self.intf_name.clone(),
            width,
            height,
        })
    }

    pub fn get_os_loop(&mut self) -> VlcResult<&X11Loop> {
        let display = self.display.as_ref().ok_or(VlcError::NoObj)?;
        if self.os_loop.is_none() {
            self.os_loop = Some(X11Loop {
                intf_name: self.intf_name.clone(),
                connection_number: display.connection_number,
            });
        }
        self.os_loop.as_ref().ok_or(VlcError::NoObj)
    }

    pub fn destroy_os_loop(&mut self) {
        self.os_loop = None;
    }

    pub fn minimize(&mut self) {
        if let Some(display) = self.display.as_mut() {
            display.iconify_main_window();
        }
    }

    pub fn restore(&mut self) {
        // TODO (matches upstream X11Factory::restore)
    }

    pub fn add_in_tray(&mut self) {
        // TODO (matches upstream X11Factory::addInTray)
    }

    pub fn remove_from_tray(&mut self) {
        // TODO (matches upstream X11Factory::removeFromTray)
    }

    pub fn add_in_task_bar(&mut self) {
        // TODO (matches upstream X11Factory::addInTaskBar)
    }

    pub fn remove_from_task_bar(&mut self) {
        // TODO (matches upstream X11Factory::removeFromTaskBar)
    }

    pub fn create_os_timer(&self, command_name: impl Into<String>) -> X11Timer {
        X11Timer {
            intf_name: self.intf_name.clone(),
            command_name: command_name.into(),
        }
    }

    pub fn create_os_window(
        &mut self,
        drawable: X11WindowId,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<X11WindowId>,
        window_type: WindowType,
    ) -> VlcResult<X11Window> {
        if self.display.is_none() {
            return Err(VlcError::NoObj);
        }
        self.window_map.insert(
            drawable,
            GenericWindowInfo {
                window_id: drawable,
                window_type,
            },
        );
        if drag_drop {
            self.dnd_map.insert(
                drawable,
                X11DragDropInfo {
                    window_id: drawable,
                    play_on_drop,
                },
            );
        }
        Ok(X11Window {
            intf_name: self.intf_name.clone(),
            drawable,
            drag_drop,
            play_on_drop,
            parent,
            window_type,
        })
    }

    pub fn create_os_tooltip(&self) -> VlcResult<X11Tooltip> {
        if self.display.is_none() {
            return Err(VlcError::NoObj);
        }
        Ok(X11Tooltip {
            intf_name: self.intf_name.clone(),
        })
    }

    pub fn create_os_popup(&self) -> VlcResult<X11Popup> {
        if self.display.is_none() {
            return Err(VlcError::NoObj);
        }
        Ok(X11Popup {
            intf_name: self.intf_name.clone(),
        })
    }

    pub fn dir_separator(&self) -> &str {
        &self.dir_sep
    }

    pub fn resource_path(&self) -> &[String] {
        &self.resource_path
    }

    pub fn screen_width(&self) -> i32 {
        self.screen_width
    }

    pub fn screen_height(&self) -> i32 {
        self.screen_height
    }

    pub fn timer_loop(&self) -> Option<&X11TimerLoop> {
        self.timer_loop.as_ref()
    }

    pub fn display(&self) -> Option<&X11Display> {
        self.display.as_ref()
    }

    pub fn display_mut(&mut self) -> Option<&mut X11Display> {
        self.display.as_mut()
    }

    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// Determines the monitor where `window_id` mostly resides (largest
    /// intersecting surface via Xinerama). Falls back to default screen bounds.
    pub fn get_monitor_info_for_window(&self, window_id: X11WindowId) -> (i32, i32, i32, i32) {
        let mut out_x = 0;
        let mut out_y = 0;
        let mut out_w = self.screen_width;
        let mut out_h = self.screen_height;

        let Some(display) = self.display.as_ref() else {
            return (out_x, out_y, out_w, out_h);
        };

        let win_rect = display
            .window_geometries
            .get(&window_id)
            .copied()
            .unwrap_or_default();

        let mut max_surface: u64 = 0;
        for screen in &display.xinerama_screens {
            let mon_rect = screen.as_rect();
            let surf = win_rect.intersection_area(&mon_rect);
            if surf > max_surface {
                max_surface = surf;
                out_x = screen.x_org as i32;
                out_y = screen.y_org as i32;
                out_w = screen.width as i32;
                out_h = screen.height as i32;
            }
        }

        (out_x, out_y, out_w, out_h)
    }

    /// Returns geometry `(x, y, width, height)` for the requested 0-based
    /// Xinerama screen index, or default screen dimensions if unavailable.
    pub fn get_monitor_info_by_index(&self, num_screen: i32) -> (i32, i32, i32, i32) {
        let mut out_x = 0;
        let mut out_y = 0;
        let mut out_w = self.screen_width;
        let mut out_h = self.screen_height;

        if num_screen >= 0 {
            if let Some(display) = self.display.as_ref() {
                if let Some(screen) = display.xinerama_screens.get(num_screen as usize) {
                    out_x = screen.x_org as i32;
                    out_y = screen.y_org as i32;
                    out_w = screen.width as i32;
                    out_h = screen.height as i32;
                }
            }
        }

        (out_x, out_y, out_w, out_h)
    }

    /// Determines default screen width and height, preferring the Xinerama
    /// monitor anchored at `(0, 0)` over the full virtual screen.
    pub fn get_default_geometry(&self) -> VlcResult<(i32, i32)> {
        let display = self.display.as_ref().ok_or(VlcError::NoObj)?;
        let mut width = display.display_width;
        let mut height = display.display_height;

        for screen in &display.xinerama_screens {
            if screen.x_org == 0 && screen.y_org == 0 {
                width = screen.width as i32;
                height = screen.height as i32;
                break;
            }
        }

        Ok((width, height))
    }

    /// Computes the usable work area (screen area minus panels/taskbars)
    /// for the monitor containing `window_id`.
    pub fn get_work_area(&self, window_id: X11WindowId) -> SkinsRect {
        let (mon_x, mon_y, mon_w, mon_h) = self.get_monitor_info_for_window(window_id);

        let mut x = 0;
        let mut y = 0;
        let mut w = self.screen_width;
        let mut h = self.screen_height;

        if let Some(display) = self.display.as_ref() {
            if display.net_workarea_atom != X11_NONE {
                if let Some([wx, wy, ww, wh]) = display.net_workarea_rect {
                    x = wx;
                    y = wy;
                    w = ww;
                    h = wh;
                }
            }
        }

        let mut left = x.max(mon_x);
        let mut top = y.max(mon_y);
        let mut right = (x + w).min(mon_x + mon_w);
        let mut bottom = (y + h).min(mon_y + mon_h);

        if left >= right || top >= bottom {
            left = mon_x;
            top = mon_y;
            right = mon_x + mon_w;
            bottom = mon_y + mon_h;
        }

        SkinsRect::new(left, top, right, bottom)
    }

    /// Returns the current root-relative mouse coordinates `(x, y)`.
    pub fn get_mouse_pos(&self) -> (i32, i32) {
        self.display
            .as_ref()
            .map(|d| d.mouse_pos)
            .unwrap_or((0, 0))
    }

    /// Removes all entries inside `path` and then removes `path` itself,
    /// mirroring `X11Factory::rmDir` (skipping `.` and `..`, attempting
    /// directory removal first and falling back to file unlink).
    pub fn rm_dir(&self, path: &Path) -> VlcResult<()> {
        let entries = match fs::read_dir(path) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(VlcError::Io(e.to_string())),
        };

        for entry_res in entries {
            let entry = entry_res.map_err(|e| VlcError::Io(e.to_string()))?;
            let name = entry.file_name();
            if name == "." || name == ".." {
                continue;
            }
            let entry_path = entry.path();
            if fs::remove_dir(&entry_path).is_err() {
                let _ = fs::remove_file(&entry_path);
            }
        }

        let _ = fs::remove_dir(path);
        Ok(())
    }

    /// Changes the X11 cursor on either the active vout window (for `NoCursor`)
    /// or the current pointer window.
    pub fn change_cursor(&mut self, cursor_type: CursorType) {
        let Some(&cursor) = self.cursors.get(&cursor_type) else {
            return;
        };
        let win = if cursor_type == CursorType::NoCursor {
            self.vout_window
        } else {
            self.pointer_window
        };
        if win != X11_NONE {
            if let Some(display) = self.display.as_mut() {
                display.define_cursor(win, cursor);
            }
        }
    }

    /// Loads default theme cursors and creates the 1x1 empty cursor.
    fn init_cursors(&mut self) -> VlcResult<()> {
        let display = self.display.as_mut().ok_or(VlcError::NoObj)?;
        for &(cursor_type, _name) in CURSOR_THEME_NAMES {
            let cursor_id = display.alloc_cursor();
            self.cursors.insert(cursor_type, cursor_id);
        }

        let empty = display.alloc_cursor();
        self.empty_cursor = empty;
        self.cursors.insert(CursorType::NoCursor, empty);
        Ok(())
    }

    /// Retains the current window under the mouse pointer and records it as
    /// the vout window when its `GenericWindow` type is `VoutWindow`.
    pub fn set_pointer_window(&mut self, win: X11WindowId) {
        if let Some(info) = self.window_map.get(&win) {
            if info.window_type == WindowType::VoutWindow {
                self.vout_window = win;
            }
        }
        self.pointer_window = win;
    }

    pub fn pointer_window(&self) -> X11WindowId {
        self.pointer_window
    }

    pub fn vout_window(&self) -> X11WindowId {
        self.vout_window
    }

    pub fn empty_cursor(&self) -> X11CursorId {
        self.empty_cursor
    }

    pub fn cursor_for(&self, cursor_type: CursorType) -> Option<X11CursorId> {
        self.cursors.get(&cursor_type).copied()
    }
}

impl Drop for X11Factory {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_dual_monitor_env() -> X11InitEnv {
        let mut display = X11Display::new("skins2-test");
        display.display_width = 3840;
        display.display_height = 1080;
        display.net_workarea_atom = 42;
        display.net_workarea_rect = Some([0, 24, 3840, 1020]);
        display.xinerama_screens = vec![
            XineramaScreenInfo {
                screen_number: 0,
                x_org: 0,
                y_org: 0,
                width: 1920,
                height: 1080,
            },
            XineramaScreenInfo {
                screen_number: 1,
                x_org: 1920,
                y_org: 0,
                width: 1920,
                height: 1080,
            },
        ];
        // Window 100 straddles monitors, mostly on monitor 1 (x=1820..2220 => 100px on 0, 300px on 1)
        display
            .window_geometries
            .insert(100, X11Rect::new(1820, 100, 400, 300));
        X11InitEnv {
            xlib_init_ok: true,
            user_data_dir: Some("/home/vlc/.local/share/vlc".to_string()),
            sys_skins_dir: Some("/usr/share/vlc/skins2".to_string()),
            display,
        }
    }

    #[test]
    fn init_populates_paths_geometry_and_cursors() {
        let mut factory = X11Factory::new("skins2");
        assert_eq!(factory.dir_separator(), "/");

        factory
            .init(make_dual_monitor_env())
            .expect("init should succeed");

        assert_eq!(
            factory.resource_path(),
            &[
                "/home/vlc/.local/share/vlc/skins2".to_string(),
                "share/skins2".to_string(),
                "/usr/share/vlc/skins2".to_string(),
            ]
        );
        assert_eq!(factory.screen_width(), 1920);
        assert_eq!(factory.screen_height(), 1080);
        assert_ne!(factory.empty_cursor(), X11_NONE);
        for &(ct, _) in CURSOR_THEME_NAMES {
            assert!(factory.cursor_for(ct).is_some());
        }
        assert_eq!(
            factory.cursor_for(CursorType::NoCursor),
            Some(factory.empty_cursor())
        );

        let empty_id = factory.empty_cursor();
        factory.shutdown();
        assert_eq!(factory.empty_cursor(), X11_NONE);
        assert_ne!(empty_id, X11_NONE);
    }

    #[test]
    fn init_fails_when_xlib_thread_init_fails() {
        let mut factory = X11Factory::new("skins2");
        let mut env = make_dual_monitor_env();
        env.xlib_init_ok = false;

        let err = factory.init(env).expect_err("must fail without xlib threads");
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn monitor_info_and_work_area_clamping() {
        let mut factory = X11Factory::new("skins2");
        factory.init(make_dual_monitor_env()).unwrap();

        // Window 100 overlaps monitor 1 more than monitor 0
        assert_eq!(
            factory.get_monitor_info_for_window(100),
            (1920, 0, 1920, 1080)
        );
        assert_eq!(factory.get_monitor_info_by_index(0), (0, 0, 1920, 1080));
        assert_eq!(factory.get_monitor_info_by_index(1), (1920, 0, 1920, 1080));
        assert_eq!(factory.get_monitor_info_by_index(-1), (0, 0, 1920, 1080));
        assert_eq!(factory.get_monitor_info_by_index(99), (0, 0, 1920, 1080));

        // Work area clamped to monitor 1 with top=24, bottom=1044
        let wa = factory.get_work_area(100);
        assert_eq!(wa, SkinsRect::new(1920, 24, 3840, 1044));

        // Disjoint _NET_WORKAREA must fall back to full monitor 1 bounds
        factory.display_mut().unwrap().net_workarea_rect = Some([0, 0, 800, 600]);
        let fallback_wa = factory.get_work_area(100);
        assert_eq!(fallback_wa, SkinsRect::new(1920, 0, 3840, 1080));
    }

    #[test]
    fn pointer_window_cursor_routing_and_rm_dir() {
        let mut factory = X11Factory::new("skins2");
        factory.init(make_dual_monitor_env()).unwrap();

        let _top = factory
            .create_os_window(10, true, false, None, WindowType::TopWindow)
            .unwrap();
        let _vout = factory
            .create_os_window(20, false, false, Some(10), WindowType::VoutWindow)
            .unwrap();

        factory.set_pointer_window(20);
        assert_eq!(factory.pointer_window(), 20);
        assert_eq!(factory.vout_window(), 20);

        factory.set_pointer_window(10);
        assert_eq!(factory.pointer_window(), 10);
        assert_eq!(factory.vout_window(), 20);

        factory.change_cursor(CursorType::DefaultArrow);
        factory.change_cursor(CursorType::NoCursor);
        let disp = factory.display().unwrap();
        assert_eq!(
            disp.defined_cursors.get(&10).copied(),
            factory.cursor_for(CursorType::DefaultArrow)
        );
        assert_eq!(
            disp.defined_cursors.get(&20).copied(),
            factory.cursor_for(CursorType::NoCursor)
        );

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let temp_dir = std::env::temp_dir().join(format!(
            "vlc_x11_factory_test_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(temp_dir.join("empty_sub")).unwrap();
        fs::write(temp_dir.join("skin.xml"), b"<Theme/>").unwrap();

        factory.rm_dir(&temp_dir).unwrap();
        assert!(!temp_dir.exists());
    }
}
