//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/os_factory.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/src/os_factory.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (VLC media player)

#[allow(unused_imports)]
use crate::prelude::*;
use std::cell::Cell;
use std::fmt;
use std::path::Path;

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
    /// Returns the upstream C++ enumerator name.
    pub const fn upstream_name(self) -> &'static str {
        match self {
            Self::DefaultArrow => "kDefaultArrow",
            Self::ResizeNS => "kResizeNS",
            Self::ResizeWE => "kResizeWE",
            Self::ResizeNWSE => "kResizeNWSE",
            Self::ResizeNESW => "kResizeNESW",
            Self::NoCursor => "kNoCursor",
        }
    }
}

impl fmt::Display for CursorType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.upstream_name())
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

/// Rectangle coordinates mirroring `SkinsRect` from `utils/position.hpp`.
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

    /// Returns `true` when `(x, y)` lies inside `[left, right) x [top, bottom)`.
    pub const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// Monitor geometry returned by `OSFactory::getMonitorInfo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MonitorInfo {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl MonitorInfo {
    /// Creates a new monitor geometry record.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Converts monitor position and dimensions into a `SkinsRect`.
    pub const fn to_skins_rect(self) -> SkinsRect {
        SkinsRect::new(
            self.x,
            self.y,
            self.x.saturating_add(self.width),
            self.y.saturating_add(self.height),
        )
    }
}

/// Minimal interface thread handle mirroring `intf_thread_t` used by `SkinObject`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IntfThread {
    pub id: u64,
    pub name: String,
}

impl IntfThread {
    /// Creates a new interface thread descriptor.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

/// Command callback interface mirroring `CmdGeneric` for `OSTimer`.
pub trait CmdGeneric: fmt::Debug {
    /// Returns the command identifier/type name.
    fn get_type(&self) -> &str;

    /// Executes the command.
    fn execute(&mut self);
}

/// Simple named command implementing `CmdGeneric`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NamedCommand {
    pub kind: String,
    pub executions: u64,
}

impl NamedCommand {
    /// Creates a named command with zero executions.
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

/// Forward-declared bitmap surface (`OSBitmap`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsBitmap {
    pub width: i32,
    pub height: i32,
    pub pixels_bgra: Vec<u8>,
}

impl OsBitmap {
    /// Creates an empty transparent BGRA bitmap.
    pub fn try_new(width: i32, height: i32) -> VlcResult<Self> {
        let len = checked_bgra_len(width, height)?;
        Ok(Self {
            width,
            height,
            pixels_bgra: vec![0; len],
        })
    }
}

/// Offscreen graphics surface created by `OSFactory::createOSGraphics`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsGraphics {
    pub width: i32,
    pub height: i32,
    pub pixels_bgra: Vec<u8>,
}

impl OsGraphics {
    /// Allocates an offscreen BGRA graphics buffer of `width x height`.
    pub fn try_new(width: i32, height: i32) -> VlcResult<Self> {
        let len = checked_bgra_len(width, height)?;
        Ok(Self {
            width,
            height,
            pixels_bgra: vec![0; len],
        })
    }

    /// Clears the graphics surface to transparent black.
    pub fn clear(&mut self) {
        self.pixels_bgra.fill(0);
    }
}

/// Platform event loop singleton state (`OSLoop`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsLoop {
    pub running: bool,
    pub exited: bool,
    pub iterations: u64,
}

impl Default for OsLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl OsLoop {
    /// Creates an idle event loop instance.
    pub const fn new() -> Self {
        Self {
            running: false,
            exited: false,
            iterations: 0,
        }
    }

    /// Starts the loop state.
    pub fn run_step(&mut self) {
        if !self.exited {
            self.running = true;
            self.iterations = self.iterations.saturating_add(1);
        }
    }

    /// Requests loop termination.
    pub fn exit(&mut self) {
        self.running = false;
        self.exited = true;
    }
}

/// Window descriptor passed to `OSFactory::createOSWindow` and `getWorkArea`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericWindow {
    pub id: u64,
    pub window_type: WindowType,
    pub rect: SkinsRect,
    pub drag_drop: bool,
    pub play_on_drop: bool,
}

impl GenericWindow {
    /// Creates a generic window description.
    pub const fn new(
        id: u64,
        window_type: WindowType,
        rect: SkinsRect,
        drag_drop: bool,
        play_on_drop: bool,
    ) -> Self {
        Self {
            id,
            window_type,
            rect,
            drag_drop,
            play_on_drop,
        }
    }
}

/// OS window instance created by `OSFactory::createOSWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsWindow {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub window_type: WindowType,
    pub rect: SkinsRect,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub visible: bool,
    pub minimized: bool,
}

impl OsWindow {
    /// Moves and resizes the window.
    pub fn move_resize(&mut self, left: i32, top: i32, width: i32, height: i32) {
        let w = width.max(0);
        let h = height.max(0);
        self.rect = SkinsRect::new(left, top, left.saturating_add(w), top.saturating_add(h));
    }
}

/// OS tooltip instance created by `OSFactory::createOSTooltip`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct OsTooltip {
    pub visible: bool,
    pub x: i32,
    pub y: i32,
    pub text: String,
}

impl OsTooltip {
    /// Shows the tooltip at `(x, y)` with `text`.
    pub fn show(&mut self, x: i32, y: i32, text: impl Into<String>) {
        self.x = x;
        self.y = y;
        self.text = text.into();
        self.visible = true;
    }

    /// Hides the tooltip.
    pub fn hide(&mut self) {
        self.visible = false;
    }
}

/// Entry inside an `OsPopup` menu.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PopupEntry {
    Item { id: i32, label: String, enabled: bool },
    Separator,
}

/// OS popup menu instance created by `OSFactory::createOSPopup`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct OsPopup {
    pub visible: bool,
    pub x: i32,
    pub y: i32,
    pub entries: Vec<PopupEntry>,
}

impl OsPopup {
    /// Appends a menu item to the popup.
    pub fn add_item(&mut self, id: i32, label: impl Into<String>, enabled: bool) {
        self.entries.push(PopupEntry::Item {
            id,
            label: label.into(),
            enabled,
        });
    }

    /// Appends a separator line to the popup.
    pub fn add_separator(&mut self) {
        self.entries.push(PopupEntry::Separator);
    }

    /// Shows the popup at `(x, y)`.
    pub fn show(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
        self.visible = true;
    }

    /// Hides the popup.
    pub fn hide(&mut self) {
        self.visible = false;
    }
}

/// OS timer created by `OSFactory::createOSTimer`.
#[derive(Debug)]
pub struct OsTimer {
    command: Box<dyn CmdGeneric>,
    interval: VlcTick,
    one_shot: bool,
    running: bool,
}

impl OsTimer {
    /// Creates an idle timer bound to `command`.
    pub fn new(command: Box<dyn CmdGeneric>) -> Self {
        Self {
            command,
            interval: VLC_TICK_INVALID,
            one_shot: false,
            running: false,
        }
    }

    /// Starts the timer with `delay_ms` milliseconds (`OSTimer::start`).
    pub fn start(&mut self, delay_ms: i32, one_shot: bool) -> VlcResult<()> {
        if delay_ms <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "timer delay must be positive, got {delay_ms}"
            )));
        }
        self.interval = vlc_tick_from_ms(i64::from(delay_ms));
        self.one_shot = one_shot;
        self.running = true;
        Ok(())
    }

    /// Stops the timer (`OSTimer::stop`).
    pub fn stop(&mut self) {
        self.running = false;
    }

    /// Fires the bound command when the timer is active.
    pub fn fire(&mut self) -> bool {
        if !self.running {
            return false;
        }
        self.command.execute();
        if self.one_shot {
            self.running = false;
        }
        true
    }

    /// Returns whether the timer is currently active.
    pub const fn is_running(&self) -> bool {
        self.running
    }

    /// Returns the configured interval in VLC ticks.
    pub const fn interval(&self) -> VlcTick {
        self.interval
    }

    /// Returns the bound command type name.
    pub fn command_type(&self) -> &str {
        self.command.get_type()
    }
}

/// Abstract factory trait mirroring `OSFactory` in `modules/gui/skins2/src/os_factory.hpp`.
pub trait OsFactory {
    /// Returns the owning interface thread ID (`SkinObject::getIntf()`).
    fn intf_id(&self) -> u64;

    /// Initialization hook overloaded by concrete factories (`OSFactory::init`).
    fn init(&mut self) -> bool {
        true
    }

    /// Instantiates an `OSGraphics` surface (`createOSGraphics`).
    fn create_os_graphics(&mut self, width: i32, height: i32) -> VlcResult<OsGraphics>;

    /// Returns the singleton `OSLoop` (`getOSLoop`).
    fn get_os_loop(&mut self) -> VlcResult<&mut OsLoop>;

    /// Destroys the singleton `OSLoop` (`destroyOSLoop`).
    fn destroy_os_loop(&mut self);

    /// Minimizes all windows (`minimize`).
    fn minimize(&mut self);

    /// Restores minimized windows (`restore`).
    fn restore(&mut self);

    /// Adds an icon to the system tray (`addInTray`).
    fn add_in_tray(&mut self);

    /// Removes the icon from the system tray (`removeFromTray`).
    fn remove_from_tray(&mut self);

    /// Shows the task in the taskbar (`addInTaskBar`).
    fn add_in_task_bar(&mut self);

    /// Removes the task from the taskbar (`removeFromTaskBar`).
    fn remove_from_task_bar(&mut self);

    /// Instantiates an `OSTimer` bound to `cmd` (`createOSTimer`).
    fn create_os_timer(&mut self, cmd: Box<dyn CmdGeneric>) -> VlcResult<OsTimer>;

    /// Instantiates an `OSWindow` (`createOSWindow`).
    fn create_os_window(
        &mut self,
        window: &GenericWindow,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<&OsWindow>,
        window_type: WindowType,
    ) -> VlcResult<OsWindow>;

    /// Instantiates an `OSTooltip` (`createOSTooltip`).
    fn create_os_tooltip(&mut self) -> VlcResult<OsTooltip>;

    /// Instantiates an `OSPopup` (`createOSPopup`).
    fn create_os_popup(&mut self) -> VlcResult<OsPopup>;

    /// Returns the platform directory separator (`getDirSeparator`).
    fn get_dir_separator(&self) -> &str;

    /// Returns the resource search paths (`getResourcePath`).
    fn get_resource_path(&self) -> &[String];

    /// Returns the primary screen width in pixels (`getScreenWidth`).
    fn get_screen_width(&self) -> i32;

    /// Returns the primary screen height in pixels (`getScreenHeight`).
    fn get_screen_height(&self) -> i32;

    /// Returns monitor geometry for the given `OSWindow` (`getMonitorInfo(OSWindow*, ...)`).
    fn get_monitor_info_for_window(&self, window: &OsWindow) -> VlcResult<MonitorInfo>;

    /// Returns monitor geometry for screen index `num` (`getMonitorInfo(int, ...)`).
    fn get_monitor_info_by_index(&self, num: usize) -> VlcResult<MonitorInfo>;

    /// Returns the desktop work area (excluding taskbars) for `window` (`getWorkArea`).
    fn get_work_area(&self, window: &GenericWindow) -> SkinsRect;

    /// Returns the current mouse pointer coordinates `(x, y)` (`getMousePos`).
    fn get_mouse_pos(&self) -> (i32, i32);

    /// Changes the active cursor shape (`changeCursor`).
    fn change_cursor(&self, cursor_type: CursorType);

    /// Recursively deletes a directory (`rmDir`).
    fn rm_dir(&mut self, path: &str) -> VlcResult<()>;
}

/// Singleton lifecycle holder mirroring `OSFactory::instance` and `OSFactory::destroy`.
#[derive(Default)]
pub struct OsFactorySingleton {
    instance: Option<Box<dyn OsFactory>>,
}

impl OsFactorySingleton {
    /// Creates an uninitialized singleton holder.
    pub fn new() -> Self {
        Self { instance: None }
    }

    /// Initializes and returns the singleton factory (`OSFactory::instance`), returning `None` if `init()` fails.
    pub fn instance<F, B>(
        &mut self,
        intf: &IntfThread,
        builder: B,
    ) -> Option<&mut (dyn OsFactory + 'static)>
    where
        F: OsFactory + 'static,
        B: FnOnce(&IntfThread) -> F,
    {
        if self.instance.is_none() {
            let mut factory = Box::new(builder(intf));
            if factory.init() {
                self.instance = Some(factory);
            }
        }
        self.instance.as_deref_mut()
    }

    /// Returns the active singleton factory if already initialized.
    pub fn get(&self) -> Option<&(dyn OsFactory + 'static)> {
        self.instance.as_deref()
    }

    /// Returns a mutable reference to the active singleton factory if initialized.
    pub fn get_mut(&mut self) -> Option<&mut (dyn OsFactory + 'static)> {
        self.instance.as_deref_mut()
    }

    /// Destroys the singleton factory (`OSFactory::destroy`).
    pub fn destroy(&mut self) {
        self.instance = None;
    }
}

/// Pure-Rust deterministic `OsFactory` implementation for headless execution and tests.
#[derive(Debug)]
pub struct HeadlessOsFactory {
    intf_id: u64,
    init_should_succeed: bool,
    os_loop: Option<OsLoop>,
    minimized: bool,
    in_tray: bool,
    in_task_bar: bool,
    dir_separator: String,
    resource_paths: Vec<String>,
    monitors: Vec<MonitorInfo>,
    work_area_insets: (i32, i32, i32, i32),
    mouse_pos: (i32, i32),
    cursor: Cell<CursorType>,
    next_window_id: u64,
}

impl HeadlessOsFactory {
    /// Creates a new headless factory with a default 1920x1080 monitor.
    pub fn new(intf: &IntfThread) -> Self {
        let dir_separator = std::path::MAIN_SEPARATOR.to_string();
        Self {
            intf_id: intf.id,
            init_should_succeed: true,
            os_loop: None,
            minimized: false,
            in_tray: false,
            in_task_bar: true,
            dir_separator,
            resource_paths: vec!["skins".to_string(), "share/skins2".to_string()],
            monitors: vec![MonitorInfo::new(0, 0, 1920, 1080)],
            work_area_insets: (0, 0, 0, 40),
            mouse_pos: (0, 0),
            cursor: Cell::new(CursorType::DefaultArrow),
            next_window_id: 1,
        }
    }

    /// Configures whether `init()` succeeds.
    pub fn with_init_result(mut self, succeed: bool) -> Self {
        self.init_should_succeed = succeed;
        self
    }

    /// Replaces the monitor table.
    pub fn set_monitors(&mut self, monitors: Vec<MonitorInfo>) {
        self.monitors = monitors;
    }

    /// Sets the taskbar/work-area insets `(left, top, right, bottom)`.
    pub fn set_work_area_insets(&mut self, left: i32, top: i32, right: i32, bottom: i32) {
        self.work_area_insets = (left, top, right, bottom);
    }

    /// Updates the reported mouse position.
    pub fn set_mouse_pos(&mut self, x: i32, y: i32) {
        self.mouse_pos = (x, y);
    }

    /// Returns the current cursor type.
    pub fn current_cursor(&self) -> CursorType {
        self.cursor.get()
    }

    /// Returns whether windows are currently minimized.
    pub const fn is_minimized(&self) -> bool {
        self.minimized
    }

    /// Returns whether the tray icon is registered.
    pub const fn is_in_tray(&self) -> bool {
        self.in_tray
    }

    /// Returns whether the task is shown in the taskbar.
    pub const fn is_in_task_bar(&self) -> bool {
        self.in_task_bar
    }

    fn monitor_for_rect(&self, rect: SkinsRect) -> MonitorInfo {
        let cx = rect.left.saturating_add(rect.width() / 2);
        let cy = rect.top.saturating_add(rect.height() / 2);
        self.monitors
            .iter()
            .copied()
            .find(|m| m.to_skins_rect().contains(cx, cy))
            .or_else(|| self.monitors.first().copied())
            .unwrap_or_else(|| MonitorInfo::new(0, 0, 0, 0))
    }
}

impl OsFactory for HeadlessOsFactory {
    fn intf_id(&self) -> u64 {
        self.intf_id
    }

    fn init(&mut self) -> bool {
        self.init_should_succeed
    }

    fn create_os_graphics(&mut self, width: i32, height: i32) -> VlcResult<OsGraphics> {
        OsGraphics::try_new(width, height)
    }

    fn get_os_loop(&mut self) -> VlcResult<&mut OsLoop> {
        Ok(self.os_loop.get_or_insert_with(OsLoop::new))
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

    fn create_os_timer(&mut self, cmd: Box<dyn CmdGeneric>) -> VlcResult<OsTimer> {
        Ok(OsTimer::new(cmd))
    }

    fn create_os_window(
        &mut self,
        window: &GenericWindow,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<&OsWindow>,
        window_type: WindowType,
    ) -> VlcResult<OsWindow> {
        let id = self.next_window_id;
        self.next_window_id = self.next_window_id.saturating_add(1);
        Ok(OsWindow {
            id,
            parent_id: parent.map(|p| p.id),
            window_type,
            rect: window.rect,
            drag_drop,
            play_on_drop,
            visible: false,
            minimized: self.minimized,
        })
    }

    fn create_os_tooltip(&mut self) -> VlcResult<OsTooltip> {
        Ok(OsTooltip::default())
    }

    fn create_os_popup(&mut self) -> VlcResult<OsPopup> {
        Ok(OsPopup::default())
    }

    fn get_dir_separator(&self) -> &str {
        &self.dir_separator
    }

    fn get_resource_path(&self) -> &[String] {
        &self.resource_paths
    }

    fn get_screen_width(&self) -> i32 {
        self.monitors.first().map_or(0, |m| m.width)
    }

    fn get_screen_height(&self) -> i32 {
        self.monitors.first().map_or(0, |m| m.height)
    }

    fn get_monitor_info_for_window(&self, window: &OsWindow) -> VlcResult<MonitorInfo> {
        if self.monitors.is_empty() {
            return Err(VlcError::NotFound("no monitors configured".to_string()));
        }
        Ok(self.monitor_for_rect(window.rect))
    }

    fn get_monitor_info_by_index(&self, num: usize) -> VlcResult<MonitorInfo> {
        self.monitors
            .get(num)
            .copied()
            .ok_or_else(|| VlcError::NotFound(format!("monitor index {num} out of range")))
    }

    fn get_work_area(&self, window: &GenericWindow) -> SkinsRect {
        let monitor = self.monitor_for_rect(window.rect);
        let (il, it, ir, ib) = self.work_area_insets;
        let full = monitor.to_skins_rect();
        let left = full.left.saturating_add(il);
        let top = full.top.saturating_add(it);
        let right = full.right.saturating_sub(ir).max(left);
        let bottom = full.bottom.saturating_sub(ib).max(top);
        SkinsRect::new(left, top, right, bottom)
    }

    fn get_mouse_pos(&self) -> (i32, i32) {
        self.mouse_pos
    }

    fn change_cursor(&self, cursor_type: CursorType) {
        self.cursor.set(cursor_type);
    }

    fn rm_dir(&mut self, path: &str) -> VlcResult<()> {
        if path.is_empty() {
            return Err(VlcError::InvalidArg("directory path is empty".to_string()));
        }
        let target = Path::new(path);
        if !target.exists() {
            return Err(VlcError::NotFound(path.to_string()));
        }
        if !target.is_dir() {
            return Err(VlcError::InvalidArg(format!(
                "path is not a directory: {path}"
            )));
        }
        std::fs::remove_dir_all(target).map_err(|e| VlcError::Io(e.to_string()))
    }
}

fn checked_bgra_len(width: i32, height: i32) -> VlcResult<usize> {
    if width <= 0 || height <= 0 {
        return Err(VlcError::InvalidArg(format!(
            "invalid surface dimensions {width}x{height}"
        )));
    }
    let pixels = (width as usize)
        .checked_mul(height as usize)
        .ok_or(VlcError::NoMem)?;
    pixels.checked_mul(4).ok_or(VlcError::NoMem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn singleton_honors_init_failure_and_destroy() {
        let intf = IntfThread::new(7, "skins2");
        let mut singleton = OsFactorySingleton::new();

        // Failed init() must discard the instance and return None.
        assert!(
            singleton
                .instance(&intf, |i| HeadlessOsFactory::new(i).with_init_result(false))
                .is_none()
        );
        assert!(singleton.get().is_none());

        // Successful init() caches the singleton for the interface thread.
        let factory = singleton
            .instance(&intf, HeadlessOsFactory::new)
            .expect("factory init should succeed");
        assert_eq!(factory.intf_id(), 7);
        assert_eq!(factory.get_screen_width(), 1920);
        assert_eq!(factory.get_screen_height(), 1080);

        let factory_mut = singleton.get_mut().expect("singleton should be initialized");
        factory_mut.minimize();
        factory_mut.restore();
        assert_eq!(factory_mut.intf_id(), 7);

        singleton.destroy();
        assert!(singleton.get().is_none());
        assert!(singleton.get_mut().is_none());
    }

    #[test]
    fn monitors_work_area_and_cursor_state() {
        let intf = IntfThread::new(1, "skins2");
        let mut factory = HeadlessOsFactory::new(&intf);
        factory.set_monitors(vec![
            MonitorInfo::new(0, 0, 1920, 1080),
            MonitorInfo::new(1920, 0, 1280, 1024),
        ]);
        factory.set_work_area_insets(0, 24, 0, 48);

        let win_desc = GenericWindow::new(
            10,
            WindowType::TopWindow,
            SkinsRect::new(2000, 100, 2400, 400),
            true,
            false,
        );
        let os_win = factory
            .create_os_window(&win_desc, true, false, None, WindowType::TopWindow)
            .expect("window creation succeeds");
        let mon = factory
            .get_monitor_info_for_window(&os_win)
            .expect("monitor lookup succeeds");
        assert_eq!(mon, MonitorInfo::new(1920, 0, 1280, 1024));

        let work = factory.get_work_area(&win_desc);
        assert_eq!(work, SkinsRect::new(1920, 24, 3200, 976));

        assert_eq!(factory.current_cursor(), CursorType::DefaultArrow);
        factory.change_cursor(CursorType::ResizeNWSE);
        assert_eq!(factory.current_cursor(), CursorType::ResizeNWSE);
        assert_eq!(CursorType::ResizeNWSE.upstream_name(), "kResizeNWSE");
    }

    #[test]
    fn timer_loop_graphics_and_rm_dir() {
        let intf = IntfThread::new(2, "skins2");
        let mut factory = HeadlessOsFactory::new(&intf);

        // Graphics allocation validates positive dimensions.
        assert!(factory.create_os_graphics(0, 10).is_err());
        let gfx = factory.create_os_graphics(4, 3).expect("valid surface");
        assert_eq!(gfx.pixels_bgra.len(), 4 * 3 * 4);

        // Event loop lifecycle.
        {
            let lp = factory.get_os_loop().expect("loop created");
            lp.run_step();
            assert!(lp.running);
            lp.exit();
            assert!(lp.exited);
        }
        factory.destroy_os_loop();
        assert_eq!(factory.get_os_loop().expect("fresh loop").iterations, 0);

        // Timer lifecycle with VlcTick conversion.
        let mut timer = factory
            .create_os_timer(Box::new(NamedCommand::new("refresh")))
            .expect("timer created");
        assert!(timer.start(0, true).is_err());
        timer.start(25, true).expect("valid timer start");
        assert_eq!(ms_from_vlc_tick(timer.interval()), 25);
        assert!(timer.fire());
        assert!(!timer.is_running());

        // Recursive directory removal inside a unique temp directory.
        let temp_dir = std::env::temp_dir().join(format!(
            "vlc_rust_os_factory_hpp_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp_dir);
        let nested = temp_dir.join("sub");
        std::fs::create_dir_all(&nested).expect("create temp dir");
        std::fs::write(nested.join("skin.xml"), b"<Theme/>").expect("write temp file");
        let path_str = temp_dir.to_string_lossy().into_owned();
        factory.rm_dir(&path_str).expect("rm_dir removes tree");
        assert!(!temp_dir.exists());
    }
}
