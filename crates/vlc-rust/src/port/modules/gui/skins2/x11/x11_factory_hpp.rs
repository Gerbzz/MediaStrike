//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_factory.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/x11/x11_factory.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later workspace)
//!
//! Provides `X11Factory` (the X11 concrete implementation of `OSFactory`), `PtrMap`
//! (an ordered associative pointer map whose read-only lookups never insert missing
//! entries), and supporting X11 skins2 window/cursor/monitor types.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use crate::prelude::*;

/// X11 `Window` identifier (`XID`, 0 represents `None`).
pub type X11WindowId = u64;

/// X11 `Cursor` identifier (`XID`, 0 represents `None`).
pub type X11CursorId = u64;

/// Sentinel X11 `None` resource identifier.
pub const X11_NONE: u64 = 0;

/// Default directory separator on X11/POSIX platforms.
pub const X11_DIR_SEPARATOR: &str = "/";

/// Cursor shapes supported by `OSFactory::CursorType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum CursorType {
    #[default]
    DefaultArrow,
    ResizeNS,
    ResizeWE,
    ResizeNWSE,
    ResizeNESW,
    NoCursor,
}

/// Window classification matching `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Axis-aligned rectangle matching `SkinsRect`.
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

    pub const fn left(&self) -> i32 {
        self.left
    }

    pub const fn top(&self) -> i32 {
        self.top
    }

    pub const fn right(&self) -> i32 {
        self.right
    }

    pub const fn bottom(&self) -> i32 {
        self.bottom
    }

    pub const fn width(&self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    pub const fn height(&self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }

    /// Returns `true` if `(x, y)` lies inside `[left, right) x [top, bottom)`.
    pub const fn contains_point(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// Monitor geometry descriptor returned by `get_monitor_info`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MonitorGeometry {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl MonitorGeometry {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn to_rect(&self) -> SkinsRect {
        SkinsRect::new(
            self.x,
            self.y,
            self.x.saturating_add(self.width),
            self.y.saturating_add(self.height),
        )
    }
}

/// Associative container mirroring `X11Factory::ptrmap<K, V>`.
///
/// Built on `BTreeMap` (ordered like `std::map`): read-only lookups (`get`)
/// return `None` when a key is absent without inserting a default entry,
/// while `get_or_insert_default` provides mutable auto-insertion semantics
/// mirroring non-const `operator[]`.
#[derive(Debug)]
pub struct PtrMap<K, V> {
    map: BTreeMap<K, V>,
}

impl<K: Ord, V> Default for PtrMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Ord, V> PtrMap<K, V> {
    /// Creates an empty `PtrMap`.
    pub fn new() -> Self {
        Self {
            map: BTreeMap::new(),
        }
    }

    /// Non-inserting lookup matching `operator[](K k) const` returning `NULL` on miss.
    pub fn get(&self, key: &K) -> Option<&V> {
        self.map.get(key)
    }

    /// Mutable lookup that does not insert on miss.
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        self.map.get_mut(key)
    }

    /// Mutable lookup or default insertion matching non-const `operator[](K k)`.
    pub fn get_or_insert_default(&mut self, key: K) -> &mut V
    where
        V: Default,
    {
        self.map.entry(key).or_default()
    }

    /// Inserts or replaces the value for `key`, returning the previous entry if any.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.map.insert(key, value)
    }

    /// Removes the entry for `key`, returning it if present.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        self.map.remove(key)
    }

    /// Returns `true` if `key` exists in the map.
    pub fn contains_key(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }

    /// Number of stored entries.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Returns `true` if the map contains no entries.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Removes all entries.
    pub fn clear(&mut self) {
        self.map.clear();
    }
}

/// Lightweight reference metadata for a `GenericWindow`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct GenericWindowRef {
    pub id: u64,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub window_type: WindowType,
    pub os_window_id: Option<X11WindowId>,
}

/// Lightweight reference metadata for an `X11DragDrop` handler.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct X11DragDropRef {
    pub window_id: X11WindowId,
    pub play_on_drop: bool,
}

/// Opaque command descriptor mirroring `CmdGeneric`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CmdGenericRef {
    pub command_name: String,
    pub command_id: u64,
}

/// Handle to an `OSGraphics` instance created by `OSFactory::createOSGraphics`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsGraphicsHandle {
    pub id: u64,
    pub width: i32,
    pub height: i32,
}

/// Handle to the singleton `OSLoop` instance.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsLoopHandle {
    pub id: u64,
    pub running: bool,
}

/// Handle to an `OSTimer` instance created by `OSFactory::createOSTimer`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsTimerHandle {
    pub id: u64,
    pub command: CmdGenericRef,
    pub interval: VlcTick,
    pub one_shot: bool,
}

/// Handle to an `OSWindow` instance created by `OSFactory::createOSWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsWindowHandle {
    pub x11_window: X11WindowId,
    pub generic_window_id: u64,
    pub parent_window: Option<X11WindowId>,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub window_type: WindowType,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// Handle to an `OSTooltip` instance.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsTooltipHandle {
    pub id: u64,
}

/// Handle to an `OSPopup` instance.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsPopupHandle {
    pub id: u64,
}

/// State representing the X11 display connection (`X11Display`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X11DisplayState {
    pub display_name: String,
    pub screen: i32,
    pub main_window: X11WindowId,
    pub gc_id: u64,
    pub colormap_id: u64,
    pub initialized: bool,
}

impl Default for X11DisplayState {
    fn default() -> Self {
        Self {
            display_name: String::new(),
            screen: 0,
            main_window: X11_NONE,
            gc_id: 0,
            colormap_id: 0,
            initialized: false,
        }
    }
}

/// State representing the X11 timer event loop (`X11TimerLoop`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct X11TimerLoopState {
    pub active_timers: Vec<OsTimerHandle>,
    pub connection_fd: i32,
    pub next_deadline: VlcTick,
}

/// Abstract OS factory interface matching `OSFactory` in `os_factory.hpp`.
pub trait OsFactory {
    fn init(&mut self) -> bool;
    fn create_os_graphics(&mut self, width: i32, height: i32) -> VlcResult<OsGraphicsHandle>;
    fn get_os_loop(&mut self) -> VlcResult<OsLoopHandle>;
    fn destroy_os_loop(&mut self);
    fn minimize(&mut self);
    fn restore(&mut self);
    fn add_in_tray(&mut self);
    fn remove_from_tray(&mut self);
    fn add_in_task_bar(&mut self);
    fn remove_from_task_bar(&mut self);
    fn create_os_timer(&mut self, cmd: CmdGenericRef) -> VlcResult<OsTimerHandle>;
    fn create_os_window(
        &mut self,
        window: &GenericWindowRef,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<&OsWindowHandle>,
        window_type: WindowType,
    ) -> VlcResult<OsWindowHandle>;
    fn create_os_tooltip(&mut self) -> VlcResult<OsTooltipHandle>;
    fn create_os_popup(&mut self) -> VlcResult<OsPopupHandle>;
    fn get_dir_separator(&self) -> &str;
    fn get_resource_path(&self) -> &[String];
    fn get_screen_width(&self) -> i32;
    fn get_screen_height(&self) -> i32;
    fn get_monitor_info_by_window(&self, window: Option<&OsWindowHandle>) -> MonitorGeometry;
    fn get_monitor_info_by_screen(&self, num_screen: i32) -> MonitorGeometry;
    fn get_default_geometry(&self) -> (i32, i32);
    fn get_work_area(&self, window: &GenericWindowRef) -> SkinsRect;
    fn get_mouse_pos(&self) -> (i32, i32);
    fn change_cursor(&self, cursor_type: CursorType) -> VlcResult<()>;
    fn rm_dir(&mut self, path: &str) -> VlcResult<()>;
}

/// Concrete X11 factory used to instantiate X11-specific skins2 objects (`X11Factory`).
#[derive(Debug)]
pub struct X11Factory {
    /// Map to find the `GenericWindowRef` associated with an `X11WindowId` (`m_windowMap`).
    pub window_map: PtrMap<X11WindowId, GenericWindowRef>,
    /// Map to find the DnD object (`X11DragDropRef`) associated with an `X11WindowId` (`m_dndMap`).
    pub dnd_map: PtrMap<X11WindowId, X11DragDropRef>,

    /// Interface thread identifier (`pIntf`).
    intf_id: u64,
    /// X11 display state (`m_pDisplay`).
    display: Option<X11DisplayState>,
    /// Timer loop (`m_pTimerLoop`).
    timer_loop: Option<X11TimerLoopState>,
    /// Directory separator (`m_dirSep`).
    dir_sep: String,
    /// Resource search paths (`m_resourcePath`).
    resource_path: Vec<String>,
    /// Screen dimensions (`m_screenWidth`, `m_screenHeight`).
    screen_width: i32,
    screen_height: i32,
    /// Cursor cache (`mutable std::map<CursorType_t, Cursor> mCursors`).
    cursors: Mutex<BTreeMap<CursorType, X11CursorId>>,
    /// Window currently under the mouse pointer (`mPointerWindow`).
    pointer_window: X11WindowId,
    /// Embedded video output window (`mVoutWindow`).
    vout_window: X11WindowId,
    /// Blank/invisible cursor handle (`mEmptyCursor`).
    empty_cursor: X11CursorId,

    // Runtime state backing deterministic OS factory operations.
    initialized: bool,
    os_loop: Option<OsLoopHandle>,
    minimized: bool,
    in_tray: bool,
    in_task_bar: bool,
    monitors: Vec<MonitorGeometry>,
    work_area_override: Option<SkinsRect>,
    mouse_pos: (i32, i32),
    active_cursor: Mutex<CursorType>,
    next_id: u64,
}

impl X11Factory {
    /// Constructs a new uninitialized `X11Factory` bound to `intf_id`.
    pub fn new(intf_id: u64) -> Self {
        Self {
            window_map: PtrMap::new(),
            dnd_map: PtrMap::new(),
            intf_id,
            display: None,
            timer_loop: None,
            dir_sep: X11_DIR_SEPARATOR.to_string(),
            resource_path: Vec::new(),
            screen_width: 0,
            screen_height: 0,
            cursors: Mutex::new(BTreeMap::new()),
            pointer_window: X11_NONE,
            vout_window: X11_NONE,
            empty_cursor: X11_NONE,
            initialized: false,
            os_loop: None,
            minimized: false,
            in_tray: false,
            in_task_bar: true,
            monitors: Vec::new(),
            work_area_override: None,
            mouse_pos: (0, 0),
            active_cursor: Mutex::new(CursorType::DefaultArrow),
            next_id: 1,
        }
    }

    /// Returns the owning interface thread identifier (`pIntf`).
    pub const fn intf_id(&self) -> u64 {
        self.intf_id
    }

    /// Returns `true` after `init()` succeeds.
    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Returns the X11 display state if initialized (`m_pDisplay`).
    pub const fn display(&self) -> Option<&X11DisplayState> {
        self.display.as_ref()
    }

    /// Get the timer loop (`X11Factory::getTimerLoop`).
    pub const fn get_timer_loop(&self) -> Option<&X11TimerLoopState> {
        self.timer_loop.as_ref()
    }

    /// Mutable access to the X11 timer loop.
    pub fn get_timer_loop_mut(&mut self) -> Option<&mut X11TimerLoopState> {
        self.timer_loop.as_mut()
    }

    /// Retain current window where the mouse pointer lies (`X11Factory::setPointerWindow`).
    pub fn set_pointer_window(&mut self, win: X11WindowId) {
        self.pointer_window = win;
    }

    /// Returns the retained pointer window (`mPointerWindow`).
    pub const fn pointer_window(&self) -> X11WindowId {
        self.pointer_window
    }

    /// Sets the video output window (`mVoutWindow`).
    pub fn set_vout_window(&mut self, win: X11WindowId) {
        self.vout_window = win;
    }

    /// Returns the video output window (`mVoutWindow`).
    pub const fn vout_window(&self) -> X11WindowId {
        self.vout_window
    }

    /// Returns the cached X11 cursor ID for `cursor_type`, if populated.
    pub fn cursor_id(&self, cursor_type: CursorType) -> Option<X11CursorId> {
        self.cursors
            .lock()
            .ok()
            .and_then(|map| map.get(&cursor_type).copied())
    }

    /// Returns the active cursor type most recently set via `change_cursor`.
    pub fn active_cursor(&self) -> CursorType {
        self.active_cursor
            .lock()
            .map(|c| *c)
            .unwrap_or(CursorType::DefaultArrow)
    }

    /// Returns the empty cursor handle (`mEmptyCursor`).
    pub const fn empty_cursor(&self) -> X11CursorId {
        self.empty_cursor
    }

    /// Configures screen dimensions (`m_screenWidth`, `m_screenHeight`).
    pub fn set_screen_geometry(&mut self, width: i32, height: i32) {
        self.screen_width = width.max(0);
        self.screen_height = height.max(0);
    }

    /// Configures detected monitor geometries.
    pub fn set_monitors(&mut self, monitors: Vec<MonitorGeometry>) {
        self.monitors = monitors;
    }

    /// Appends a directory to the skins2 resource path list (`m_resourcePath`).
    pub fn add_resource_path(&mut self, path: impl Into<String>) {
        self.resource_path.push(path.into());
    }

    /// Updates cached pointer coordinates for `get_mouse_pos`.
    pub fn set_mouse_pos(&mut self, x: i32, y: i32) {
        self.mouse_pos = (x, y);
    }

    /// Sets an explicit work-area override (e.g. `_NET_WORKAREA`).
    pub fn set_work_area_override(&mut self, rect: Option<SkinsRect>) {
        self.work_area_override = rect;
    }

    /// Returns tray/taskbar/minimized visibility flags.
    pub const fn is_minimized(&self) -> bool {
        self.minimized
    }

    pub const fn is_in_tray(&self) -> bool {
        self.in_tray
    }

    pub const fn is_in_task_bar(&self) -> bool {
        self.in_task_bar
    }

    /// Populates `mCursors` and `mEmptyCursor` (`X11Factory::initCursors`).
    fn init_cursors(&mut self) {
        let empty = self.alloc_id();
        self.empty_cursor = empty;

        if let Ok(mut cursors) = self.cursors.lock() {
            cursors.clear();
            let types = [
                CursorType::DefaultArrow,
                CursorType::ResizeNS,
                CursorType::ResizeWE,
                CursorType::ResizeNWSE,
                CursorType::ResizeNESW,
            ];
            for (idx, cursor_type) in types.into_iter().enumerate() {
                // Non-zero synthetic X11 cursor resource IDs.
                cursors.insert(cursor_type, empty.saturating_add((idx as u64) + 1));
            }
            cursors.insert(CursorType::NoCursor, empty);
        }
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }
}

impl OsFactory for X11Factory {
    fn init(&mut self) -> bool {
        if self.initialized {
            return true;
        }
        let main_win = self.alloc_id();
        let gc_id = self.alloc_id();
        let colormap_id = self.alloc_id();
        self.display = Some(X11DisplayState {
            display_name: ":0".to_string(),
            screen: 0,
            main_window: main_win,
            gc_id,
            colormap_id,
            initialized: true,
        });
        self.timer_loop = Some(X11TimerLoopState::default());
        if self.screen_width == 0 && self.screen_height == 0 {
            self.screen_width = 1920;
            self.screen_height = 1080;
        }
        if self.monitors.is_empty() {
            self.monitors.push(MonitorGeometry::new(
                0,
                0,
                self.screen_width,
                self.screen_height,
            ));
        }
        self.init_cursors();
        self.initialized = true;
        true
    }

    fn create_os_graphics(&mut self, width: i32, height: i32) -> VlcResult<OsGraphicsHandle> {
        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid OSGraphics dimensions: {width}x{height}"
            )));
        }
        let id = self.alloc_id();
        Ok(OsGraphicsHandle { id, width, height })
    }

    fn get_os_loop(&mut self) -> VlcResult<OsLoopHandle> {
        if !self.initialized {
            return Err(VlcError::Generic(
                "X11Factory must be initialized before acquiring OSLoop".to_string(),
            ));
        }
        if let Some(ref existing) = self.os_loop {
            return Ok(existing.clone());
        }
        let handle = OsLoopHandle {
            id: self.alloc_id(),
            running: true,
        };
        self.os_loop = Some(handle.clone());
        Ok(handle)
    }

    fn destroy_os_loop(&mut self) {
        self.os_loop = None;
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

    fn create_os_timer(&mut self, cmd: CmdGenericRef) -> VlcResult<OsTimerHandle> {
        let id = self.alloc_id();
        let timer = OsTimerHandle {
            id,
            command: cmd,
            interval: VLC_TICK_INVALID,
            one_shot: false,
        };
        if let Some(ref mut timer_loop) = self.timer_loop {
            timer_loop.active_timers.push(timer.clone());
        }
        Ok(timer)
    }

    fn create_os_window(
        &mut self,
        window: &GenericWindowRef,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<&OsWindowHandle>,
        window_type: WindowType,
    ) -> VlcResult<OsWindowHandle> {
        if !self.initialized {
            return Err(VlcError::Generic(
                "X11Factory must be initialized before creating OSWindow".to_string(),
            ));
        }
        let x11_window = self.alloc_id();
        let mut stored_win = window.clone();
        stored_win.window_type = window_type;
        stored_win.os_window_id = Some(x11_window);
        self.window_map.insert(x11_window, stored_win);

        if drag_drop {
            self.dnd_map.insert(
                x11_window,
                X11DragDropRef {
                    window_id: x11_window,
                    play_on_drop,
                },
            );
        }

        if window_type == WindowType::VoutWindow {
            self.vout_window = x11_window;
        }

        Ok(OsWindowHandle {
            x11_window,
            generic_window_id: window.id,
            parent_window: parent.map(|p| p.x11_window),
            drag_drop,
            play_on_drop,
            window_type,
            left: window.left,
            top: window.top,
            width: window.width,
            height: window.height,
        })
    }

    fn create_os_tooltip(&mut self) -> VlcResult<OsTooltipHandle> {
        if !self.initialized {
            return Err(VlcError::Generic(
                "X11Factory must be initialized before creating OSTooltip".to_string(),
            ));
        }
        Ok(OsTooltipHandle {
            id: self.alloc_id(),
        })
    }

    fn create_os_popup(&mut self) -> VlcResult<OsPopupHandle> {
        if !self.initialized {
            return Err(VlcError::Generic(
                "X11Factory must be initialized before creating OSPopup".to_string(),
            ));
        }
        Ok(OsPopupHandle {
            id: self.alloc_id(),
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

    fn get_monitor_info_by_window(&self, window: Option<&OsWindowHandle>) -> MonitorGeometry {
        if let Some(win) = window {
            let cx = win.left.saturating_add(win.width / 2);
            let cy = win.top.saturating_add(win.height / 2);
            for mon in &self.monitors {
                if mon.to_rect().contains_point(cx, cy) {
                    return *mon;
                }
            }
        }
        self.get_monitor_info_by_screen(0)
    }

    fn get_monitor_info_by_screen(&self, num_screen: i32) -> MonitorGeometry {
        if num_screen >= 0 {
            if let Some(mon) = self.monitors.get(num_screen as usize) {
                return *mon;
            }
        }
        MonitorGeometry::new(0, 0, self.screen_width, self.screen_height)
    }

    fn get_default_geometry(&self) -> (i32, i32) {
        let mon = self.get_monitor_info_by_screen(0);
        if mon.width > 0 && mon.height > 0 {
            (mon.width, mon.height)
        } else {
            (self.screen_width, self.screen_height)
        }
    }

    fn get_work_area(&self, window: &GenericWindowRef) -> SkinsRect {
        if let Some(rect) = self.work_area_override {
            return rect;
        }
        let cx = window.left.saturating_add(window.width / 2);
        let cy = window.top.saturating_add(window.height / 2);
        for mon in &self.monitors {
            let rect = mon.to_rect();
            if rect.contains_point(cx, cy) {
                return rect;
            }
        }
        SkinsRect::new(0, 0, self.screen_width, self.screen_height)
    }

    fn get_mouse_pos(&self) -> (i32, i32) {
        self.mouse_pos
    }

    fn change_cursor(&self, cursor_type: CursorType) -> VlcResult<()> {
        let cursors = self
            .cursors
            .lock()
            .map_err(|_| VlcError::Generic("cursor map lock poisoned".to_string()))?;
        if !cursors.contains_key(&cursor_type) {
            return Err(VlcError::NotFound(format!(
                "cursor type {cursor_type:?} is not initialized"
            )));
        }
        if let Ok(mut active) = self.active_cursor.lock() {
            *active = cursor_type;
        }
        Ok(())
    }

    fn rm_dir(&mut self, path: &str) -> VlcResult<()> {
        if path.is_empty() {
            return Err(VlcError::InvalidArg("empty directory path".to_string()));
        }
        let p = Path::new(path);
        if !p.exists() {
            return Ok(());
        }
        std::fs::remove_dir_all(p).map_err(|e| VlcError::Io(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ptrmap_read_does_not_insert_missing_entries() {
        let mut map: PtrMap<X11WindowId, GenericWindowRef> = PtrMap::new();
        assert!(map.is_empty());
        assert_eq!(map.get(&42), None);
        assert!(map.is_empty(), "const lookup must not insert a node");

        let slot = map.get_or_insert_default(42);
        slot.id = 7;
        assert_eq!(map.len(), 1);
        assert_eq!(map.get(&42).map(|w| w.id), Some(7));
        assert!(map.remove(&42).is_some());
        assert!(map.is_empty());
    }

    #[test]
    fn x11_factory_init_cursors_and_window_maps() {
        let mut factory = X11Factory::new(99);
        assert!(!factory.is_initialized());
        assert!(factory.init());
        assert!(factory.is_initialized());
        assert_eq!(factory.intf_id(), 99);
        assert_eq!(factory.get_dir_separator(), "/");
        assert!(factory.empty_cursor() != X11_NONE);
        assert_eq!(
            factory.cursor_id(CursorType::NoCursor),
            Some(factory.empty_cursor())
        );

        let gw = GenericWindowRef {
            id: 10,
            left: 100,
            top: 200,
            width: 640,
            height: 480,
            window_type: WindowType::TopWindow,
            os_window_id: None,
        };
        let os_win = factory
            .create_os_window(&gw, true, true, None, WindowType::VoutWindow)
            .expect("create_os_window should succeed");

        assert_eq!(factory.vout_window(), os_win.x11_window);
        assert_eq!(
            factory.window_map.get(&os_win.x11_window).map(|w| w.id),
            Some(10)
        );
        assert_eq!(
            factory
                .dnd_map
                .get(&os_win.x11_window)
                .map(|d| d.play_on_drop),
            Some(true)
        );

        factory.set_pointer_window(os_win.x11_window);
        assert_eq!(factory.pointer_window(), os_win.x11_window);

        factory
            .change_cursor(CursorType::ResizeNWSE)
            .expect("initialized cursor must succeed");
        assert_eq!(factory.active_cursor(), CursorType::ResizeNWSE);
    }

    #[test]
    fn monitor_work_area_and_state_toggles() {
        let mut factory = X11Factory::new(1);
        factory.set_screen_geometry(3840, 1080);
        factory.set_monitors(vec![
            MonitorGeometry::new(0, 0, 1920, 1080),
            MonitorGeometry::new(1920, 0, 1920, 1080),
        ]);
        assert!(factory.init());

        let right_win = GenericWindowRef {
            id: 2,
            left: 2000,
            top: 100,
            width: 400,
            height: 300,
            window_type: WindowType::TopWindow,
            os_window_id: None,
        };
        let area = factory.get_work_area(&right_win);
        assert_eq!(area, SkinsRect::new(1920, 0, 3840, 1080));
        assert_eq!(area.width(), 1920);
        assert_eq!(area.height(), 1080);

        let mon1 = factory.get_monitor_info_by_screen(1);
        assert_eq!(mon1, MonitorGeometry::new(1920, 0, 1920, 1080));

        factory.minimize();
        assert!(factory.is_minimized());
        factory.restore();
        assert!(!factory.is_minimized());

        factory.add_in_tray();
        assert!(factory.is_in_tray());
        factory.remove_from_tray();
        assert!(!factory.is_in_tray());
    }

    #[test]
    fn timer_loop_and_rm_dir_validation() {
        let mut factory = X11Factory::new(5);
        assert!(factory.init());

        let os_loop = factory.get_os_loop().expect("get_os_loop");
        assert!(os_loop.running);
        factory.destroy_os_loop();

        let timer = factory
            .create_os_timer(CmdGenericRef {
                command_name: "refresh".to_string(),
                command_id: 3,
            })
            .expect("create_os_timer");
        assert_eq!(
            factory
                .get_timer_loop()
                .map(|t| t.active_timers.len()),
            Some(1)
        );
        assert_eq!(timer.command.command_name, "refresh");

        assert!(matches!(factory.rm_dir(""), Err(VlcError::InvalidArg(_))));
    }
}
