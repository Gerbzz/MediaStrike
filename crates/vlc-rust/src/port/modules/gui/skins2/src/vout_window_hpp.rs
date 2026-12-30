//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/vout_window.hpp`
//! (including behavioral contracts from `modules/gui/skins2/src/vout_window.cpp`
//! and `modules/video_output/wasync_resize_compressor.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/vout_window.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Author: Cyril Deguet <asmax@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Default cursor auto-hide timeout in milliseconds (`"mouse-hide-timeout"`).
pub const DEFAULT_MOUSE_HIDE_TIMEOUT_MS: i32 = 1000;

/// VLC keycode for mouse wheel up (`KEY_MOUSEWHEELUP` from `vlc_actions.h`).
pub const KEY_MOUSEWHEELUP: i32 = 0x00F0_0000;

/// VLC keycode for mouse wheel down (`KEY_MOUSEWHEELDOWN` from `vlc_actions.h`).
pub const KEY_MOUSEWHEELDOWN: i32 = 0x00F1_0000;

/// Window type tag returned by `VoutWindow::get_type()`.
pub const VOUT_WINDOW_TYPE_NAME: &str = "Vout";

/// Reference-counted handle to a [`VoutWindow`] (`CountedPtr<VoutWindow>` / `VoutWindowPtr`).
pub type VoutWindowPtr = Arc<Mutex<VoutWindow>>;

/// Axis-aligned integer rectangle representing window or monitor bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl WindowRect {
    /// Creates a new rectangle from `(x, y, width, height)`.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Monitor geometry returned by `VoutWindow::get_monitor_info`.
pub type MonitorInfo = WindowRect;

/// Parent or generic skins2 window descriptor (`GenericWindow*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericWindowRef {
    pub id: u64,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub visible: bool,
    pub monitor: MonitorInfo,
}

impl Default for GenericWindowRef {
    fn default() -> Self {
        Self {
            id: 0,
            left: 0,
            top: 0,
            width: 0,
            height: 0,
            visible: false,
            monitor: MonitorInfo::new(0, 0, 1920, 1080),
        }
    }
}

impl GenericWindowRef {
    /// Creates a generic window reference at `(left, top)` with size `(width, height)`.
    pub fn new(id: u64, left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            id,
            left,
            top,
            width,
            height,
            visible: false,
            monitor: MonitorInfo::new(0, 0, 1920, 1080),
        }
    }
}

/// Video control descriptor attached to a [`VoutWindow`] (`CtrlVideo*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CtrlVideo {
    pub id: u64,
    pub position: WindowRect,
    pub window: GenericWindowRef,
}

impl CtrlVideo {
    /// Creates a new `CtrlVideo` descriptor bound to a parent window and layout rectangle.
    pub fn new(id: u64, position: WindowRect, window: GenericWindowRef) -> Self {
        Self {
            id,
            position,
            window,
        }
    }
}

/// Events reported back to the underlying `vlc_window` handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VlcWindowReport {
    ConfigurationUpdated,
    Size { width: u32, height: u32 },
    MouseMoved { x: i32, y: i32 },
    MousePressed { button: i32 },
    MouseReleased { button: i32 },
    MouseDoubleClick { button: i32 },
    MouseHidden { hidden: bool },
}

/// Pure-Rust representation of `struct vlc_window` owned/referenced by [`VoutWindow`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcWindow {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub mouse_hidden: bool,
    pub configured: bool,
    pub reports: Vec<VlcWindowReport>,
}

impl Default for VlcWindow {
    fn default() -> Self {
        Self::new(1)
    }
}

impl VlcWindow {
    /// Creates a new `VlcWindow` handle with the given identifier.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            width: 0,
            height: 0,
            mouse_x: 0,
            mouse_y: 0,
            mouse_hidden: false,
            configured: false,
            reports: Vec::new(),
        }
    }

    /// Marks the native window configuration as updated (`updateWindowConfiguration`).
    pub fn update_configuration(&mut self) {
        self.configured = true;
        self.reports.push(VlcWindowReport::ConfigurationUpdated);
    }

    /// Reports a new window size (`vlc_window_ReportSize`).
    pub fn report_size(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        self.reports.push(VlcWindowReport::Size { width, height });
    }

    /// Reports relative pointer motion (`vlc_window_ReportMouseMoved`).
    pub fn report_mouse_moved(&mut self, x: i32, y: i32) {
        self.mouse_x = x;
        self.mouse_y = y;
        self.reports.push(VlcWindowReport::MouseMoved { x, y });
    }

    /// Reports a mouse button press (`vlc_window_ReportMousePressed`).
    pub fn report_mouse_pressed(&mut self, button: i32) {
        self.reports.push(VlcWindowReport::MousePressed { button });
    }

    /// Reports a mouse button release (`vlc_window_ReportMouseReleased`).
    pub fn report_mouse_released(&mut self, button: i32) {
        self.reports.push(VlcWindowReport::MouseReleased { button });
    }

    /// Reports a mouse button double click (`vlc_window_ReportMouseDoubleClick`).
    pub fn report_mouse_double_click(&mut self, button: i32) {
        self.reports
            .push(VlcWindowReport::MouseDoubleClick { button });
    }

    /// Updates cursor visibility state (`VoutManager::hideMouseWnd`).
    pub fn set_mouse_hidden(&mut self, hidden: bool) {
        self.mouse_hidden = hidden;
        self.reports.push(VlcWindowReport::MouseHidden { hidden });
    }
}

/// Key transition state (`EvtKey::ActionType_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyState {
    #[default]
    Down,
    Up,
}

/// Keyboard input event (`EvtKey`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtKey {
    pub mod_key: i32,
    pub state: KeyState,
}

impl EvtKey {
    /// Creates a new keyboard event.
    pub const fn new(mod_key: i32, state: KeyState) -> Self {
        Self { mod_key, state }
    }
}

/// Scroll direction (`EvtScroll::Direction_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrollDirection {
    #[default]
    Up,
    Down,
}

/// Scroll wheel event (`EvtScroll`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtScroll {
    pub direction: ScrollDirection,
    pub modifiers: i32,
}

impl EvtScroll {
    /// Creates a new scroll wheel event.
    pub const fn new(direction: ScrollDirection, modifiers: i32) -> Self {
        Self {
            direction,
            modifiers,
        }
    }
}

/// Pointer motion event (`EvtMotion`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtMotion {
    pub x: i32,
    pub y: i32,
}

impl EvtMotion {
    /// Creates a new pointer motion event at `(x, y)`.
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Mouse button identifier (`EvtMouse::ButtonType_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseButton {
    #[default]
    None,
    Left,
    Middle,
    Right,
}

impl MouseButton {
    /// Converts to VLC's `vlc_window` button index (`0=Left, 1=Middle, 2=Right, -1=None`).
    pub const fn to_vlc_button(self) -> i32 {
        match self {
            Self::Left => 0,
            Self::Middle => 1,
            Self::Right => 2,
            Self::None => -1,
        }
    }
}

/// Mouse button action (`EvtMouse::ActionType_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseAction {
    #[default]
    Down,
    Up,
    DblClick,
}

/// Mouse button event (`EvtMouse`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtMouse {
    pub button: MouseButton,
    pub action: MouseAction,
}

impl EvtMouse {
    /// Creates a new mouse button event.
    pub const fn new(button: MouseButton, action: MouseAction) -> Self {
        Self { button, action }
    }
}

/// Unified input event enum for [`VoutWindow::process_event`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoutInputEvent {
    Key(EvtKey),
    Scroll(EvtScroll),
    Motion(EvtMotion),
    Mouse(EvtMouse),
}

/// State model of `OSTimer` used by [`VoutWindow`] for auto-hiding the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OsTimer {
    running: bool,
    delay_ms: i32,
    one_shot: bool,
}

impl OsTimer {
    /// Creates a stopped timer.
    pub const fn new() -> Self {
        Self {
            running: false,
            delay_ms: 0,
            one_shot: false,
        }
    }

    /// Starts or restarts the timer (`OSTimer::start(delay, oneShot)`).
    pub fn start(&mut self, delay_ms: i32, one_shot: bool) {
        self.delay_ms = delay_ms.max(0);
        self.one_shot = one_shot;
        self.running = true;
    }

    /// Stops the timer (`OSTimer::stop()`).
    pub fn stop(&mut self) {
        self.running = false;
    }

    /// Returns `true` if the timer is active.
    pub const fn is_running(&self) -> bool {
        self.running
    }

    /// Returns the configured delay in milliseconds.
    pub const fn delay_ms(&self) -> i32 {
        self.delay_ms
    }

    /// Returns the configured delay as a [`VlcTick`].
    pub const fn delay_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.delay_ms as i64)
    }

    /// Returns whether the timer is configured as one-shot.
    pub const fn is_one_shot(&self) -> bool {
        self.one_shot
    }
}

/// Command callback generated by `DEFINE_CALLBACK(VoutWindow, HideMouse)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CmdHideMouse;

impl CmdHideMouse {
    /// Executes the `HideMouse` callback on the owning [`VoutWindow`].
    pub fn execute(&self, window: &mut VoutWindow) {
        window.hide_mouse(true);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct ResizeCompressorState {
    requested_width: u32,
    requested_height: u32,
    current_width: u32,
    current_height: u32,
    resizing: bool,
    timer_armed: bool,
}

/// Pure-Rust port of `vlc_wasync_resize_compressor_t` (`wasync_resize_compressor.h`).
///
/// Coalesces rapid resize requests before reporting the latest dimensions to `vlc_window`.
#[derive(Debug)]
pub struct WasyncResizeCompressor {
    state: Mutex<ResizeCompressorState>,
}

impl Default for WasyncResizeCompressor {
    fn default() -> Self {
        Self::new()
    }
}

impl WasyncResizeCompressor {
    /// Initializes a new resize compressor (`vlc_wasync_resize_compressor_init`).
    pub fn new() -> Self {
        Self {
            state: Mutex::new(ResizeCompressorState::default()),
        }
    }

    /// Records a requested resize (`vlc_wasync_resize_compressor_reportSize`).
    pub fn report_size(&self, width: u32, height: u32) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("resize compressor mutex poisoned".into()))?;
        guard.requested_width = width;
        guard.requested_height = height;
        if !guard.resizing {
            guard.timer_armed = true;
            guard.resizing = true;
        }
        Ok(())
    }

    /// Disarms any pending timer (`vlc_wasync_resize_compressor_dropOrWait`).
    pub fn drop_or_wait(&self) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("resize compressor mutex poisoned".into()))?;
        guard.timer_armed = false;
        guard.resizing = false;
        Ok(())
    }

    /// Flushes coalesced resize requests to `wnd` (`wasync_resize_compressor_callback`).
    pub fn flush(&self, wnd: &mut VlcWindow) -> VlcResult<()> {
        loop {
            let (w, h) = {
                let mut guard = self
                    .state
                    .lock()
                    .map_err(|_| VlcError::Generic("resize compressor mutex poisoned".into()))?;
                if guard.requested_width == guard.current_width
                    && guard.requested_height == guard.current_height
                {
                    guard.resizing = false;
                    guard.timer_armed = false;
                    return Ok(());
                }
                (guard.requested_width, guard.requested_height)
            };

            wnd.report_size(w, h);

            let mut guard = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("resize compressor mutex poisoned".into()))?;
            guard.current_width = w;
            guard.current_height = h;
        }
    }

    /// Returns `(requested_width, requested_height)`.
    pub fn requested_size(&self) -> (u32, u32) {
        self.state
            .lock()
            .map(|g| (g.requested_width, g.requested_height))
            .unwrap_or((0, 0))
    }

    /// Returns `(current_width, current_height)`.
    pub fn current_size(&self) -> (u32, u32) {
        self.state
            .lock()
            .map(|g| (g.current_width, g.current_height))
            .unwrap_or((0, 0))
    }

    /// Returns `true` if an async resize flush is currently pending/active.
    pub fn is_resizing(&self) -> bool {
        self.state.lock().map(|g| g.resizing).unwrap_or(false)
    }
}

/// Video output window (`class VoutWindow : private GenericWindow`).
///
/// Hosts a `vlc_window` inside either a skin `CtrlVideo` control or the fallback
/// `VoutManager` main vout window, handles input/hotkey forwarding, auto-hides
/// the mouse cursor via an `OSTimer`, and compresses async resize events.
#[derive(Debug)]
pub struct VoutWindow {
    // GenericWindow inherited geometry and visibility state
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    visible: bool,
    monitor: MonitorInfo,

    // VoutWindow fields from vout_window.hpp
    m_wnd: VlcWindow,
    original_width: i32,
    original_height: i32,
    m_ctrl_video: Option<CtrlVideo>,
    m_parent_window: Option<GenericWindowRef>,
    m_main_vout_window: Option<GenericWindowRef>,
    m_timer: OsTimer,
    mouse_hide_timeout: i32,
    m_cmd_hide_mouse: CmdHideMouse,
    m_compressor: WasyncResizeCompressor,

    // Recorded hotkeys sent to Dialogs::sendKey
    sent_keys: Vec<i32>,
}

impl VoutWindow {
    /// Constructs a new `VoutWindow` (`VoutWindow::VoutWindow(...)`).
    ///
    /// Configures `wnd` via `update_window_configuration` and initializes the
    /// cursor-hide timer and async resize compressor.
    pub fn new(
        mut wnd: VlcWindow,
        width: i32,
        height: i32,
        parent: Option<GenericWindowRef>,
        mouse_hide_timeout_ms: Option<i32>,
    ) -> Self {
        wnd.update_configuration();

        Self {
            left: 0,
            top: 0,
            width: width.max(0),
            height: height.max(0),
            visible: false,
            monitor: parent
                .as_ref()
                .map(|p| p.monitor)
                .unwrap_or_else(|| MonitorInfo::new(0, 0, 1920, 1080)),
            m_wnd: wnd,
            original_width: width,
            original_height: height,
            m_ctrl_video: None,
            m_parent_window: parent.clone(),
            m_main_vout_window: parent,
            m_timer: OsTimer::new(),
            mouse_hide_timeout: mouse_hide_timeout_ms.unwrap_or(DEFAULT_MOUSE_HIDE_TIMEOUT_MS),
            m_cmd_hide_mouse: CmdHideMouse,
            m_compressor: WasyncResizeCompressor::new(),
            sent_keys: Vec::new(),
        }
    }

    /// Sets the fallback main vout window used when `set_ctrl_video(None)` detaches the control.
    pub fn set_main_vout_window(&mut self, main_window: GenericWindowRef) {
        self.m_main_vout_window = Some(main_window);
    }

    /// Shows the window (`using GenericWindow::show`).
    pub fn show(&mut self) {
        self.visible = true;
    }

    /// Hides the window (`using GenericWindow::hide`).
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Returns whether the window is currently visible.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Moves the window to `(left, top)` (`using GenericWindow::move`).
    pub fn move_window(&mut self, left: i32, top: i32) {
        self.left = left;
        self.top = top;
    }

    /// Returns the window's left X coordinate.
    pub const fn get_left(&self) -> i32 {
        self.left
    }

    /// Returns the window's top Y coordinate.
    pub const fn get_top(&self) -> i32 {
        self.top
    }

    /// Returns the current window width.
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Returns the current window height.
    pub const fn get_height(&self) -> i32 {
        self.height
    }

    /// Updates `wnd` configuration (`using GenericWindow::updateWindowConfiguration`).
    pub fn update_window_configuration(&mut self) {
        self.m_wnd.update_configuration();
    }

    /// Returns the monitor geometry (`using GenericWindow::getMonitorInfo`).
    pub const fn get_monitor_info(&self) -> MonitorInfo {
        self.monitor
    }

    /// Sets monitor geometry for this window.
    pub fn set_monitor_info(&mut self, monitor: MonitorInfo) {
        self.monitor = monitor;
    }

    /// Returns the current parent window (`VoutWindow::getWindow()`).
    pub fn get_window(&self) -> Option<&GenericWindowRef> {
        self.m_parent_window.as_ref()
    }

    /// Processes any [`VoutInputEvent`] variant.
    pub fn process_event(&mut self, evt: VoutInputEvent) {
        match evt {
            VoutInputEvent::Key(k) => self.process_key_event(&k),
            VoutInputEvent::Scroll(s) => self.process_scroll_event(&s),
            VoutInputEvent::Motion(m) => self.process_motion_event(&m),
            VoutInputEvent::Mouse(m) => self.process_mouse_event(&m),
        }
    }

    /// Processes a keyboard hotkey event (`VoutWindow::processEvent(EvtKey&)`).
    ///
    /// Forwards key presses (on [`KeyState::Down`] only) to dialogs `sendKey`.
    pub fn process_key_event(&mut self, evt: &EvtKey) {
        if evt.state == KeyState::Down {
            self.sent_keys.push(evt.mod_key);
        }
    }

    /// Processes a scroll event (`VoutWindow::processEvent(EvtScroll&)`).
    pub fn process_scroll_event(&mut self, evt: &EvtScroll) {
        let base = match evt.direction {
            ScrollDirection::Up => KEY_MOUSEWHEELUP,
            ScrollDirection::Down => KEY_MOUSEWHEELDOWN,
        };
        let key = base | evt.modifiers;
        self.sent_keys.push(key);
    }

    /// Processes pointer motion (`VoutWindow::processEvent(EvtMotion&)`).
    ///
    /// Translates coordinates relative to `m_parent_window` and self `(left, top)`,
    /// reports mouse movement to `m_wnd`, and resets cursor visibility.
    pub fn process_motion_event(&mut self, evt: &EvtMotion) {
        let (parent_left, parent_top) = self
            .m_parent_window
            .as_ref()
            .map(|p| (p.left, p.top))
            .unwrap_or((0, 0));
        let x = evt.x - parent_left - self.left;
        let y = evt.y - parent_top - self.top;

        self.m_wnd.report_mouse_moved(x, y);
        self.show_mouse();
    }

    /// Processes mouse button events (`VoutWindow::processEvent(EvtMouse&)`).
    pub fn process_mouse_event(&mut self, evt: &EvtMouse) {
        let button = evt.button.to_vlc_button();
        match evt.action {
            MouseAction::Down => self.m_wnd.report_mouse_pressed(button),
            MouseAction::Up => self.m_wnd.report_mouse_released(button),
            MouseAction::DblClick => self.m_wnd.report_mouse_double_click(button),
        }
        self.show_mouse();
    }

    /// Attaches or detaches a [`CtrlVideo`] (`VoutWindow::setCtrlVideo(CtrlVideo*)`).
    pub fn set_ctrl_video(&mut self, ctrl_video: Option<CtrlVideo>) -> VlcResult<()> {
        match ctrl_video {
            Some(ctrl) => {
                self.hide();
                let pos = ctrl.position;
                self.left = pos.x;
                self.top = pos.y;
                self.m_parent_window = Some(ctrl.window.clone());
                self.monitor = ctrl.window.monitor;
                self.resize(pos.width, pos.height)?;
                self.show();
                self.m_ctrl_video = Some(ctrl);
            }
            None => {
                self.hide();
                self.m_parent_window = self.m_main_vout_window.clone();
                if let Some(parent) = &self.m_parent_window {
                    self.monitor = parent.monitor;
                }
                self.show();
                self.m_ctrl_video = None;
            }
        }
        Ok(())
    }

    /// Returns the attached [`CtrlVideo`], if any (`VoutWindow::getCtrlVideo()`).
    pub fn get_ctrl_video(&self) -> Option<&CtrlVideo> {
        self.m_ctrl_video.as_ref()
    }

    /// Returns the original width of the video output (`VoutWindow::getOriginalWidth()`).
    pub const fn get_original_width(&self) -> i32 {
        self.original_width
    }

    /// Returns the original height of the video output (`VoutWindow::getOriginalHeight()`).
    pub const fn get_original_height(&self) -> i32 {
        self.original_height
    }

    /// Sets the original width of the video output (`VoutWindow::setOriginalWidth(int)`).
    pub fn set_original_width(&mut self, width: i32) {
        self.original_width = width;
    }

    /// Sets the original height of the video output (`VoutWindow::setOriginalHeight(int)`).
    pub fn set_original_height(&mut self, height: i32) {
        self.original_height = height;
    }

    /// Resizes the window and schedules an async compressed size report (`VoutWindow::resize`).
    pub fn resize(&mut self, width: i32, height: i32) -> VlcResult<()> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid negative vout window dimensions: {width}x{height}"
            )));
        }
        self.width = width;
        self.height = height;
        self.m_compressor.report_size(width as u32, height as u32)
    }

    /// Flushes any pending compressed resize to the underlying `vlc_window`.
    pub fn flush_resize(&mut self) -> VlcResult<()> {
        self.m_compressor.flush(&mut self.m_wnd)
    }

    /// Disarms any pending async resize without delivering it.
    pub fn drop_pending_resize(&self) -> VlcResult<()> {
        self.m_compressor.drop_or_wait()
    }

    /// Shows the cursor and (re)starts the one-shot hide timer (`VoutWindow::showMouse()`).
    pub fn show_mouse(&mut self) {
        self.m_timer.start(self.mouse_hide_timeout, true);
        self.hide_mouse(false);
    }

    /// Hides or shows the cursor (`VoutWindow::hideMouse(bool)`).
    pub fn hide_mouse(&mut self, hide: bool) {
        self.m_wnd.set_mouse_hidden(hide);
    }

    /// Triggers the `HideMouse` timer callback (`CmdHideMouse::execute`).
    pub fn fire_hide_mouse_timer(&mut self) {
        if self.m_timer.is_one_shot() {
            self.m_timer.stop();
        }
        let cmd = self.m_cmd_hide_mouse;
        cmd.execute(self);
    }

    /// Returns the skins2 window type identifier (`VoutWindow::getType()` -> `"Vout"`).
    pub const fn get_type(&self) -> &'static str {
        VOUT_WINDOW_TYPE_NAME
    }

    /// Returns the underlying `VlcWindow` state.
    pub const fn vlc_window(&self) -> &VlcWindow {
        &self.m_wnd
    }

    /// Returns the cursor-hide timer state.
    pub const fn timer(&self) -> &OsTimer {
        &self.m_timer
    }

    /// Returns the resize compressor state.
    pub const fn compressor(&self) -> &WasyncResizeCompressor {
        &self.m_compressor
    }

    /// Returns all hotkeys dispatched via `process_key_event` / `process_scroll_event`.
    pub fn sent_keys(&self) -> &[i32] {
        &self.sent_keys
    }
}

impl Drop for VoutWindow {
    fn drop(&mut self) {
        let _ = self.m_compressor.drop_or_wait();
        self.m_timer.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_construction_original_size_and_type() {
        let parent = GenericWindowRef::new(10, 100, 50, 800, 600);
        let wnd = VlcWindow::new(42);
        let mut vout = VoutWindow::new(wnd, 1280, 720, Some(parent.clone()), Some(1500));

        assert_eq!(vout.get_type(), "Vout");
        assert_eq!(vout.get_original_width(), 1280);
        assert_eq!(vout.get_original_height(), 720);
        assert!(vout.vlc_window().configured);
        assert_eq!(vout.get_window(), Some(&parent));

        vout.set_original_width(1920);
        vout.set_original_height(1080);
        assert_eq!(vout.get_original_width(), 1920);
        assert_eq!(vout.get_original_height(), 1080);
    }

    #[test]
    fn test_ctrl_video_attach_detach_and_resize_compression() {
        let main_win = GenericWindowRef::new(1, 0, 0, 1024, 768);
        let ctrl_win = GenericWindowRef::new(2, 20, 40, 640, 480);
        let mut vout = VoutWindow::new(VlcWindow::new(7), 640, 480, Some(main_win.clone()), None);

        let ctrl = CtrlVideo::new(99, WindowRect::new(12, 16, 800, 450), ctrl_win.clone());
        vout.set_ctrl_video(Some(ctrl)).unwrap();

        assert!(vout.is_visible());
        assert_eq!(vout.get_left(), 12);
        assert_eq!(vout.get_top(), 16);
        assert_eq!(vout.get_width(), 800);
        assert_eq!(vout.get_height(), 450);
        assert_eq!(vout.get_window(), Some(&ctrl_win));
        assert!(vout.compressor().is_resizing());

        // Rapid consecutive resizes coalesce to the latest requested dimensions on flush.
        vout.resize(900, 500).unwrap();
        vout.resize(1024, 576).unwrap();
        assert_eq!(vout.compressor().requested_size(), (1024, 576));
        vout.flush_resize().unwrap();
        assert!(!vout.compressor().is_resizing());
        assert_eq!(vout.compressor().current_size(), (1024, 576));
        assert_eq!(vout.vlc_window().width, 1024);
        assert_eq!(vout.vlc_window().height, 576);

        // Detaching returns parent to main vout window.
        vout.set_ctrl_video(None).unwrap();
        assert!(vout.get_ctrl_video().is_none());
        assert_eq!(vout.get_window(), Some(&main_win));
    }

    #[test]
    fn test_mouse_events_and_cursor_hide_timer() {
        let parent = GenericWindowRef::new(3, 50, 25, 800, 600);
        let mut vout = VoutWindow::new(VlcWindow::new(5), 640, 360, Some(parent), Some(750));
        vout.move_window(10, 15);

        vout.process_event(VoutInputEvent::Motion(EvtMotion::new(160, 140)));
        assert_eq!(vout.vlc_window().mouse_x, 100);
        assert_eq!(vout.vlc_window().mouse_y, 100);
        assert!(!vout.vlc_window().mouse_hidden);
        assert!(vout.timer().is_running());
        assert_eq!(vout.timer().delay_tick(), vlc_tick_from_ms(750));

        vout.process_event(VoutInputEvent::Mouse(EvtMouse::new(
            MouseButton::Right,
            MouseAction::DblClick,
        )));
        assert!(
            vout.vlc_window()
                .reports
                .contains(&VlcWindowReport::MouseDoubleClick { button: 2 })
        );

        vout.fire_hide_mouse_timer();
        assert!(vout.vlc_window().mouse_hidden);
        assert!(!vout.timer().is_running());
    }

    #[test]
    fn test_key_and_scroll_events() {
        let mut vout = VoutWindow::new(VlcWindow::new(9), 320, 240, None, None);

        vout.process_event(VoutInputEvent::Key(EvtKey::new(0x0020, KeyState::Up)));
        vout.process_event(VoutInputEvent::Key(EvtKey::new(0x0020, KeyState::Down)));
        vout.process_event(VoutInputEvent::Scroll(EvtScroll::new(
            ScrollDirection::Up,
            0x0100_0000,
        )));
        vout.process_event(VoutInputEvent::Scroll(EvtScroll::new(
            ScrollDirection::Down,
            0,
        )));

        assert_eq!(
            vout.sent_keys(),
            &[0x0020, KEY_MOUSEWHEELUP | 0x0100_0000, KEY_MOUSEWHEELDOWN]
        );
    }

    #[test]
    fn test_negative_resize_rejected() {
        let mut vout = VoutWindow::new(VlcWindow::new(11), 640, 480, None, None);
        let err = vout.resize(-1, 480).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
