//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/vout_window.cpp`.
//!
//! Video output window (`VoutWindow`) implementation for the Skins2 interface,
//! managing reparenting between an embedded `CtrlVideo` control and the
//! fallback main vout window, asynchronous resize compression
//! (`vlc_wasync_resize_compressor_t`), hotkey/scroll forwarding to dialogs,
//! mouse motion/button translation to `vlc_window_ReportMouse*`, and the
//! one-shot cursor auto-hide timer (`CmdHideMouse`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/src/vout_window.cpp` (and `vout_window.hpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Author: Cyril Deguet <asmax@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use crate::prelude::*;

/// Modifier mask from `vlc_actions.h` (`KEY_MODIFIER`).
pub const KEY_MODIFIER: i32 = 0xFF00_0000_u32 as i32;
/// Alt key modifier mask (`KEY_MODIFIER_ALT`).
pub const KEY_MODIFIER_ALT: i32 = 0x0100_0000;
/// Shift key modifier mask (`KEY_MODIFIER_SHIFT`).
pub const KEY_MODIFIER_SHIFT: i32 = 0x0200_0000;
/// Control key modifier mask (`KEY_MODIFIER_CTRL`).
pub const KEY_MODIFIER_CTRL: i32 = 0x0400_0000;
/// Meta key modifier mask (`KEY_MODIFIER_META`).
pub const KEY_MODIFIER_META: i32 = 0x0800_0000;
/// Command key modifier mask (`KEY_MODIFIER_COMMAND`).
pub const KEY_MODIFIER_COMMAND: i32 = 0x1000_0000;

/// Mouse wheel up key code (`KEY_MOUSEWHEELUP` in `vlc_actions.h`).
pub const KEY_MOUSEWHEELUP: i32 = 0x00F0_0000;
/// Mouse wheel down key code (`KEY_MOUSEWHEELDOWN` in `vlc_actions.h`).
pub const KEY_MOUSEWHEELDOWN: i32 = 0x00F1_0000;

/// Unmapped mouse button index.
pub const MOUSE_BUTTON_NONE: i32 = -1;
/// Left mouse button index (`MOUSE_BUTTON_LEFT`).
pub const MOUSE_BUTTON_LEFT: i32 = 0;
/// Center/middle mouse button index (`MOUSE_BUTTON_CENTER`).
pub const MOUSE_BUTTON_CENTER: i32 = 1;
/// Right mouse button index (`MOUSE_BUTTON_RIGHT`).
pub const MOUSE_BUTTON_RIGHT: i32 = 2;

/// Default value of `"mouse-hide-timeout"` in milliseconds when unset.
pub const DEFAULT_MOUSE_HIDE_TIMEOUT_MS: i32 = 1_000;

/// Window kind tag corresponding to `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GenericWindowType {
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Rectangular layout coordinates (`Position` in Skins2).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Position {
    /// Creates a new `Position`.
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    pub const fn left(&self) -> i32 {
        self.left
    }

    pub const fn top(&self) -> i32 {
        self.top
    }

    pub const fn width(&self) -> i32 {
        self.width
    }

    pub const fn height(&self) -> i32 {
        self.height
    }
}

/// Descriptor for a parent `GenericWindow` referenced by `VoutWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ParentWindowRef {
    pub id: u64,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl ParentWindowRef {
    /// Creates a parent window reference with explicit geometry.
    pub const fn new(id: u64, left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            id,
            left,
            top,
            width,
            height,
        }
    }

    pub const fn get_left(&self) -> i32 {
        self.left
    }

    pub const fn get_top(&self) -> i32 {
        self.top
    }
}

/// Descriptor for an embedded `CtrlVideo` control attached to `VoutWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CtrlVideo {
    pub id: u64,
    pub position: Position,
    pub window: ParentWindowRef,
}

impl CtrlVideo {
    /// Creates a new `CtrlVideo` descriptor.
    pub const fn new(id: u64, position: Position, window: ParentWindowRef) -> Self {
        Self {
            id,
            position,
            window,
        }
    }

    pub const fn get_position(&self) -> &Position {
        &self.position
    }

    pub const fn get_window(&self) -> &ParentWindowRef {
        &self.window
    }
}

/// Opaque handle representing a core `vlc_window_t` instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcWindowHandle(pub u64);

impl VlcWindowHandle {
    /// Returns `true` when the handle represents a valid non-null window.
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

/// Key press/release state (`EvtKey::ActionType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EvtKeyState {
    Down,
    Up,
}

/// Keyboard event (`EvtKey`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EvtKey {
    pub key: i32,
    pub state: EvtKeyState,
    pub modifiers: i32,
}

impl EvtKey {
    pub const fn new(key: i32, state: EvtKeyState, modifiers: i32) -> Self {
        Self {
            key,
            state,
            modifiers,
        }
    }

    pub const fn key_state(&self) -> EvtKeyState {
        self.state
    }

    pub const fn mod_key(&self) -> i32 {
        self.key | self.modifiers
    }
}

/// Mouse wheel scroll direction (`EvtScroll::Direction_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EvtScrollDirection {
    Up,
    Down,
}

/// Mouse wheel scroll event (`EvtScroll`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EvtScroll {
    pub x: i32,
    pub y: i32,
    pub direction: EvtScrollDirection,
    pub modifiers: i32,
}

impl EvtScroll {
    pub const fn new(x: i32, y: i32, direction: EvtScrollDirection, modifiers: i32) -> Self {
        Self {
            x,
            y,
            direction,
            modifiers,
        }
    }

    pub const fn direction(&self) -> EvtScrollDirection {
        self.direction
    }

    pub const fn modifiers(&self) -> i32 {
        self.modifiers
    }
}

/// Mouse motion event (`EvtMotion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EvtMotion {
    pub x: i32,
    pub y: i32,
}

impl EvtMotion {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub const fn x_pos(&self) -> i32 {
        self.x
    }

    pub const fn y_pos(&self) -> i32 {
        self.y
    }
}

/// Mouse button kind (`EvtMouse::ButtonType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EvtMouseButton {
    Left,
    Middle,
    Right,
}

/// Mouse button action (`EvtMouse::ActionType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EvtMouseAction {
    Down,
    Up,
    DblClick,
}

/// Mouse button event (`EvtMouse`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EvtMouse {
    pub x: i32,
    pub y: i32,
    pub button: EvtMouseButton,
    pub action: EvtMouseAction,
    pub modifiers: i32,
}

impl EvtMouse {
    pub const fn new(
        x: i32,
        y: i32,
        button: EvtMouseButton,
        action: EvtMouseAction,
        modifiers: i32,
    ) -> Self {
        Self {
            x,
            y,
            button,
            action,
            modifiers,
        }
    }

    pub const fn button(&self) -> EvtMouseButton {
        self.button
    }

    pub const fn action(&self) -> EvtMouseAction {
        self.action
    }
}

/// Events reported to `vlc_window_t` (`vlc_window_ReportMouse*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcWindowMouseEvent {
    Moved { x: i32, y: i32 },
    Pressed { button: i32 },
    Released { button: i32 },
    DoubleClick { button: i32 },
}

/// Reparenting record mirroring `GenericWindow::setParent` -> `OSWindow::reparent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ReparentRecord {
    pub parent_id: Option<u64>,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// State of the Skins2 `OSTimer` owned by `VoutWindow`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OsTimerState {
    pub active: bool,
    pub delay_ms: i32,
    pub one_shot: bool,
}

impl OsTimerState {
    /// Starts the timer with `delay_ms` period and `one_shot` mode.
    pub fn start(&mut self, delay_ms: i32, one_shot: bool) {
        self.delay_ms = delay_ms;
        self.one_shot = one_shot;
        self.active = true;
    }

    /// Stops/disarms the timer.
    pub fn stop(&mut self) {
        self.active = false;
    }
}

/// Asynchronous resize compressor (`vlc_wasync_resize_compressor_t`).
///
/// Coalesces rapid `report_size` requests into sequential `vlc_window_ReportSize`
/// updates when `flush_callback` executes.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WasyncResizeCompressor {
    pub initialized: bool,
    pub destroyed: bool,
    pub window: VlcWindowHandle,
    pub requested_width: u32,
    pub requested_height: u32,
    pub current_width: u32,
    pub current_height: u32,
    pub resizing: bool,
    pub timer_scheduled: bool,
    pub reported_sizes: Vec<(u32, u32)>,
}

impl WasyncResizeCompressor {
    /// Initializes the resize compressor for `window` (`vlc_wasync_resize_compressor_init`).
    pub fn init(window: VlcWindowHandle) -> VlcResult<Self> {
        if !window.is_valid() {
            return Err(VlcError::InvalidArg(
                "vlc_window handle must be valid".to_string(),
            ));
        }
        Ok(Self {
            initialized: true,
            destroyed: false,
            window,
            requested_width: 0,
            requested_height: 0,
            current_width: 0,
            current_height: 0,
            resizing: false,
            timer_scheduled: false,
            reported_sizes: Vec::new(),
        })
    }

    /// Queues a new target size (`vlc_wasync_resize_compressor_reportSize`).
    pub fn report_size(&mut self, width: u32, height: u32) {
        if self.destroyed || !self.initialized {
            return;
        }
        self.requested_width = width;
        self.requested_height = height;
        if !self.resizing {
            self.timer_scheduled = true;
            self.resizing = true;
        }
    }

    /// Executes the async timer callback (`wasync_resize_compressor_callback`),
    /// emitting `vlc_window_ReportSize` for the latest requested dimensions.
    pub fn flush_callback(&mut self) -> Vec<(u32, u32)> {
        if self.destroyed || !self.initialized {
            return Vec::new();
        }
        self.timer_scheduled = false;
        let mut emitted = Vec::new();
        while self.requested_width != self.current_width
            || self.requested_height != self.current_height
        {
            let w = self.requested_width;
            let h = self.requested_height;
            self.reported_sizes.push((w, h));
            emitted.push((w, h));
            self.current_width = w;
            self.current_height = h;
        }
        self.resizing = false;
        emitted
    }

    /// Disarms any pending resize notification (`vlc_wasync_resize_compressor_dropOrWait`).
    pub fn drop_or_wait(&mut self) {
        self.timer_scheduled = false;
        self.resizing = false;
    }

    /// Destroys the compressor (`vlc_wasync_resize_compressor_destroy`).
    pub fn destroy(&mut self) {
        if !self.destroyed {
            self.drop_or_wait();
            self.destroyed = true;
        }
    }
}

/// Command callback corresponding to `VoutWindow::CmdHideMouse`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CmdHideMouse;

impl CmdHideMouse {
    /// Executes `m_pParent->hideMouse(true)`.
    pub fn execute(&self, parent: &mut VoutWindow) {
        parent.hide_mouse(true);
    }
}

/// Configuration values queried during `VoutWindow` construction.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VoutWindowConfig {
    /// Inherited value of `"mouse-hide-timeout"` in milliseconds.
    pub mouse_hide_timeout_ms: i32,
}

impl Default for VoutWindowConfig {
    fn default() -> Self {
        Self {
            mouse_hide_timeout_ms: DEFAULT_MOUSE_HIDE_TIMEOUT_MS,
        }
    }
}

/// Skins2 video output window (`VoutWindow`) ported from `vout_window.cpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutWindow {
    window_type: GenericWindowType,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    visible: bool,
    wnd: VlcWindowHandle,
    original_width: i32,
    original_height: i32,
    ctrl_video: Option<CtrlVideo>,
    parent_window: Option<ParentWindowRef>,
    timer: OsTimerState,
    mouse_hide_timeout: i32,
    cmd_hide_mouse: CmdHideMouse,
    compressor: WasyncResizeCompressor,
    mouse_hidden: bool,
    config_updated_for: Vec<VlcWindowHandle>,
    reparent_log: Vec<ReparentRecord>,
    sent_keys: Vec<i32>,
    mouse_events: Vec<VlcWindowMouseEvent>,
    hide_mouse_calls: Vec<(VlcWindowHandle, bool)>,
}

impl VoutWindow {
    /// Constructs a new `VoutWindow` (`VoutWindow::VoutWindow`).
    ///
    /// Mirrors upstream initialization:
    /// - Initializes `GenericWindow` at `(0, 0)` with `GenericWindow::VoutWindow`
    /// - Validates `pWnd` (`assert(m_pWnd != nullptr)`)
    /// - Calls `updateWindowConfiguration(m_pWnd)`
    /// - Creates `OSTimer` bound to `CmdHideMouse`
    /// - Initializes `WasyncResizeCompressor` (`vlc_wasync_resize_compressor_init`)
    pub fn new(
        wnd: VlcWindowHandle,
        width: i32,
        height: i32,
        parent: Option<ParentWindowRef>,
        config: VoutWindowConfig,
    ) -> VlcResult<Self> {
        if !wnd.is_valid() {
            return Err(VlcError::InvalidArg(
                "VoutWindow requires a valid vlc_window handle".to_string(),
            ));
        }
        let compressor = WasyncResizeCompressor::init(wnd)?;
        Ok(Self {
            window_type: GenericWindowType::VoutWindow,
            left: 0,
            top: 0,
            width: 0,
            height: 0,
            visible: false,
            wnd,
            original_width: width,
            original_height: height,
            ctrl_video: None,
            parent_window: parent,
            timer: OsTimerState::default(),
            mouse_hide_timeout: config.mouse_hide_timeout_ms,
            cmd_hide_mouse: CmdHideMouse,
            compressor,
            mouse_hidden: false,
            config_updated_for: vec![wnd],
            reparent_log: Vec::new(),
            sent_keys: Vec::new(),
            mouse_events: Vec::new(),
            hide_mouse_calls: Vec::new(),
        })
    }

    /// Returns the underlying `vlc_window_t` handle.
    pub const fn vlc_window(&self) -> VlcWindowHandle {
        self.wnd
    }

    /// Returns the window type identifier (`VoutWindow::getType()` -> `"Vout"`).
    pub const fn get_type_name(&self) -> &'static str {
        "Vout"
    }

    /// Returns the `GenericWindow` enum type (`GenericWindow::VoutWindow`).
    pub const fn window_type(&self) -> GenericWindowType {
        self.window_type
    }

    /// Returns the current parent window (`VoutWindow::getWindow()`).
    pub const fn get_window(&self) -> Option<&ParentWindowRef> {
        self.parent_window.as_ref()
    }

    /// Returns the attached `CtrlVideo` (`VoutWindow::getCtrlVideo()`).
    pub const fn get_ctrl_video(&self) -> Option<&CtrlVideo> {
        self.ctrl_video.as_ref()
    }

    /// Returns the original video width (`getOriginalWidth`).
    pub const fn original_width(&self) -> i32 {
        self.original_width
    }

    /// Returns the original video height (`getOriginalHeight`).
    pub const fn original_height(&self) -> i32 {
        self.original_height
    }

    /// Sets the original video width (`setOriginalWidth`).
    pub fn set_original_width(&mut self, width: i32) {
        self.original_width = width;
    }

    /// Sets the original video height (`setOriginalHeight`).
    pub fn set_original_height(&mut self, height: i32) {
        self.original_height = height;
    }

    pub const fn left(&self) -> i32 {
        self.left
    }

    pub const fn top(&self) -> i32 {
        self.top
    }

    pub const fn width(&self) -> i32 {
        self.width
    }

    pub const fn height(&self) -> i32 {
        self.height
    }

    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    pub const fn is_mouse_hidden(&self) -> bool {
        self.mouse_hidden
    }

    pub const fn mouse_hide_timeout(&self) -> i32 {
        self.mouse_hide_timeout
    }

    pub const fn timer(&self) -> &OsTimerState {
        &self.timer
    }

    pub const fn compressor(&self) -> &WasyncResizeCompressor {
        &self.compressor
    }

    /// Shows the window (`GenericWindow::show`).
    pub fn show(&mut self) {
        self.visible = true;
    }

    /// Hides the window (`GenericWindow::hide`).
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Moves the window (`GenericWindow::move`).
    pub fn move_to(&mut self, left: i32, top: i32) {
        self.left = left;
        self.top = top;
    }

    /// Updates window configuration (`GenericWindow::updateWindowConfiguration`).
    pub fn update_window_configuration(&mut self, wnd: VlcWindowHandle) {
        self.config_updated_for.push(wnd);
    }

    /// Reparents the window (`GenericWindow::setParent`).
    fn set_parent(&mut self, parent: ParentWindowRef, x: i32, y: i32, w: i32, h: i32) {
        self.left = x;
        self.top = y;
        if w > 0 {
            self.width = w;
        }
        if h > 0 {
            self.height = h;
        }
        let parent_id = parent.id;
        self.parent_window = Some(parent);
        self.reparent_log.push(ReparentRecord {
            parent_id: Some(parent_id),
            left: self.left,
            top: self.top,
            width: self.width,
            height: self.height,
        });
    }

    /// Attaches or detaches a `CtrlVideo` control (`VoutWindow::setCtrlVideo`).
    ///
    /// When `ctrl_video` is `Some`, hides the window, reparents into the control's
    /// window at `(left, top, width, height)`, resizes, and shows the window.
    /// When `ctrl_video` is `None`, hides the window, reparents back to
    /// `main_vout_window` (`VoutManager::getVoutMainWindow()`), and shows it.
    pub fn set_ctrl_video(
        &mut self,
        ctrl_video: Option<CtrlVideo>,
        main_vout_window: &ParentWindowRef,
    ) {
        if let Some(ref ctrl) = ctrl_video {
            self.hide();
            let pos = ctrl.get_position();
            let x = pos.left();
            let y = pos.top();
            let w = pos.width();
            let h = pos.height();

            self.set_parent(ctrl.get_window().clone(), x, y, w, h);
            self.resize(w, h);
            self.show();
        } else {
            self.hide();
            self.set_parent(main_vout_window.clone(), 0, 0, -1, -1);
            self.show();
        }

        self.ctrl_video = ctrl_video;
    }

    /// Resizes the window (`VoutWindow::resize`).
    ///
    /// Calls `GenericWindow::resize(width, height)` (which ignores zero
    /// dimensions) and forwards `(width, height)` to
    /// `vlc_wasync_resize_compressor_reportSize`.
    pub fn resize(&mut self, width: i32, height: i32) {
        if width != 0 && height != 0 {
            self.width = width;
            self.height = height;
        }
        let report_w = width.max(0) as u32;
        let report_h = height.max(0) as u32;
        self.compressor.report_size(report_w, report_h);
    }

    /// Flushes any compressed resize requests queued in `WasyncResizeCompressor`.
    pub fn flush_resize_compressor(&mut self) -> Vec<(u32, u32)> {
        self.compressor.flush_callback()
    }

    /// Processes a keyboard event (`VoutWindow::processEvent(EvtKey&)`).
    ///
    /// Only triggers a dialog hotkey action when the key is pressed (`Down`).
    pub fn process_key_event(&mut self, evt: &EvtKey) {
        if evt.key_state() == EvtKeyState::Down {
            self.sent_keys.push(evt.mod_key());
        }
    }

    /// Processes a scroll event (`VoutWindow::processEvent(EvtScroll&)`).
    pub fn process_scroll_event(&mut self, evt: &EvtScroll) {
        let wheel_key = match evt.direction() {
            EvtScrollDirection::Up => KEY_MOUSEWHEELUP,
            EvtScrollDirection::Down => KEY_MOUSEWHEELDOWN,
        };
        self.sent_keys.push(wheel_key | evt.modifiers());
    }

    /// Processes a mouse motion event (`VoutWindow::processEvent(EvtMotion&)`).
    ///
    /// Translates coordinates relative to `m_pParentWindow` and this window,
    /// reports `vlc_window_ReportMouseMoved`, and resets the hide-mouse timer.
    pub fn process_motion_event(&mut self, evt: &EvtMotion) {
        let (parent_left, parent_top) = self
            .parent_window
            .as_ref()
            .map(|p| (p.get_left(), p.get_top()))
            .unwrap_or((0, 0));
        let x = evt.x_pos() - parent_left - self.left;
        let y = evt.y_pos() - parent_top - self.top;

        self.mouse_events.push(VlcWindowMouseEvent::Moved { x, y });
        self.show_mouse();
    }

    /// Processes a mouse button event (`VoutWindow::processEvent(EvtMouse&)`).
    pub fn process_mouse_event(&mut self, evt: &EvtMouse) {
        let button = match evt.button() {
            EvtMouseButton::Left => MOUSE_BUTTON_LEFT,
            EvtMouseButton::Middle => MOUSE_BUTTON_CENTER,
            EvtMouseButton::Right => MOUSE_BUTTON_RIGHT,
        };

        let reported = match evt.action() {
            EvtMouseAction::Down => VlcWindowMouseEvent::Pressed { button },
            EvtMouseAction::Up => VlcWindowMouseEvent::Released { button },
            EvtMouseAction::DblClick => VlcWindowMouseEvent::DoubleClick { button },
        };
        self.mouse_events.push(reported);
        self.show_mouse();
    }

    /// Shows the cursor and (re)starts the one-shot hide timer (`VoutWindow::showMouse`).
    pub fn show_mouse(&mut self) {
        self.timer.start(self.mouse_hide_timeout, true);
        self.hide_mouse(false);
    }

    /// Requests hiding or showing the cursor via `VoutManager::hideMouseWnd`.
    pub fn hide_mouse(&mut self, hide: bool) {
        self.mouse_hidden = hide;
        self.hide_mouse_calls.push((self.wnd, hide));
    }

    /// Simulates the hide-mouse one-shot timer firing (`CmdHideMouse::execute`).
    pub fn trigger_hide_mouse_timer(&mut self) {
        if !self.timer.active {
            return;
        }
        if self.timer.one_shot {
            self.timer.stop();
        }
        let cmd = self.cmd_hide_mouse;
        cmd.execute(self);
    }

    /// Returns all hotkey values dispatched via `dialogs->sendKey`.
    pub fn sent_keys(&self) -> &[i32] {
        &self.sent_keys
    }

    /// Drains all hotkey values dispatched via `dialogs->sendKey`.
    pub fn drain_sent_keys(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.sent_keys)
    }

    /// Returns all `vlc_window_ReportMouse*` events emitted.
    pub fn mouse_events(&self) -> &[VlcWindowMouseEvent] {
        &self.mouse_events
    }

    /// Drains all `vlc_window_ReportMouse*` events emitted.
    pub fn drain_mouse_events(&mut self) -> Vec<VlcWindowMouseEvent> {
        std::mem::take(&mut self.mouse_events)
    }

    /// Returns all `hideMouseWnd` calls emitted.
    pub fn hide_mouse_calls(&self) -> &[(VlcWindowHandle, bool)] {
        &self.hide_mouse_calls
    }

    /// Returns all reparent operations recorded by `set_ctrl_video`.
    pub fn reparent_log(&self) -> &[ReparentRecord] {
        &self.reparent_log
    }

    /// Returns the history of window handles passed to `updateWindowConfiguration`.
    pub fn config_updated_for(&self) -> &[VlcWindowHandle] {
        &self.config_updated_for
    }
}

impl Drop for VoutWindow {
    fn drop(&mut self) {
        self.compressor.destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_main_window() -> ParentWindowRef {
        ParentWindowRef::new(1, 0, 0, 1280, 720)
    }

    fn sample_ctrl_video() -> CtrlVideo {
        let skin_win = ParentWindowRef::new(42, 100, 50, 800, 600);
        CtrlVideo::new(7, Position::new(16, 24, 640, 360), skin_win)
    }

    #[test]
    fn rejects_invalid_window_and_initializes_defaults() {
        let err = VoutWindow::new(
            VlcWindowHandle(0),
            640,
            480,
            None,
            VoutWindowConfig::default(),
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let mut win = VoutWindow::new(
            VlcWindowHandle(99),
            1920,
            1080,
            Some(sample_main_window()),
            VoutWindowConfig {
                mouse_hide_timeout_ms: 1500,
            },
        )
        .unwrap();

        assert_eq!(win.get_type_name(), "Vout");
        assert_eq!(win.window_type(), GenericWindowType::VoutWindow);
        assert_eq!(win.original_width(), 1920);
        assert_eq!(win.original_height(), 1080);
        win.set_original_width(1280);
        win.set_original_height(720);
        assert_eq!(win.original_width(), 1280);
        assert_eq!(win.original_height(), 720);
        assert_eq!(win.config_updated_for(), &[VlcWindowHandle(99)]);
        assert!(win.compressor().initialized);
        assert!(!win.compressor().destroyed);
    }

    #[test]
    fn set_ctrl_video_attaches_resizes_and_detaches() {
        let main_win = sample_main_window();
        let ctrl = sample_ctrl_video();
        let mut win = VoutWindow::new(
            VlcWindowHandle(10),
            640,
            360,
            Some(main_win.clone()),
            VoutWindowConfig::default(),
        )
        .unwrap();

        win.set_ctrl_video(Some(ctrl.clone()), &main_win);
        assert!(win.is_visible());
        assert_eq!(win.left(), 16);
        assert_eq!(win.top(), 24);
        assert_eq!(win.width(), 640);
        assert_eq!(win.height(), 360);
        assert_eq!(win.get_window().map(|w| w.id), Some(42));
        assert_eq!(win.get_ctrl_video().map(|c| c.id), Some(7));

        let flushed = win.flush_resize_compressor();
        assert_eq!(flushed, vec![(640, 360)]);

        win.set_ctrl_video(None, &main_win);
        assert!(win.is_visible());
        assert_eq!(win.left(), 0);
        assert_eq!(win.top(), 0);
        assert_eq!(win.width(), 640);
        assert_eq!(win.height(), 360);
        assert_eq!(win.get_window().map(|w| w.id), Some(1));
        assert!(win.get_ctrl_video().is_none());
    }

    #[test]
    fn resize_compressor_coalesces_updates_and_skips_zero_geometry() {
        let mut win = VoutWindow::new(
            VlcWindowHandle(11),
            320,
            240,
            Some(sample_main_window()),
            VoutWindowConfig::default(),
        )
        .unwrap();

        win.resize(400, 300);
        win.resize(800, 600);
        win.resize(1280, 720);
        assert_eq!(win.width(), 1280);
        assert_eq!(win.height(), 720);
        assert!(win.compressor().resizing);

        let emitted = win.flush_resize_compressor();
        assert_eq!(emitted, vec![(1280, 720)]);
        assert!(!win.compressor().resizing);

        // Zero width or height preserves GenericWindow dimensions while still reporting to compressor.
        win.resize(0, 720);
        assert_eq!(win.width(), 1280);
        assert_eq!(win.height(), 720);
        assert_eq!(win.flush_resize_compressor(), vec![(0, 720)]);
    }

    #[test]
    fn input_events_translate_hotkeys_scroll_motion_and_buttons() {
        let ctrl = sample_ctrl_video();
        let main_win = sample_main_window();
        let mut win = VoutWindow::new(
            VlcWindowHandle(12),
            640,
            360,
            Some(main_win.clone()),
            VoutWindowConfig::default(),
        )
        .unwrap();
        win.set_ctrl_video(Some(ctrl), &main_win);

        // Only Key Down dispatches to dialogs.
        win.process_key_event(&EvtKey::new(0x20, EvtKeyState::Up, KEY_MODIFIER_CTRL));
        win.process_key_event(&EvtKey::new(0x20, EvtKeyState::Down, KEY_MODIFIER_CTRL));
        win.process_scroll_event(&EvtScroll::new(
            10,
            10,
            EvtScrollDirection::Up,
            KEY_MODIFIER_SHIFT,
        ));
        win.process_scroll_event(&EvtScroll::new(
            10,
            10,
            EvtScrollDirection::Down,
            KEY_MODIFIER_ALT,
        ));

        assert_eq!(
            win.drain_sent_keys(),
            vec![
                0x20 | KEY_MODIFIER_CTRL,
                KEY_MOUSEWHEELUP | KEY_MODIFIER_SHIFT,
                KEY_MOUSEWHEELDOWN | KEY_MODIFIER_ALT,
            ]
        );

        // Parent is at (100, 50) and VoutWindow is at (16, 24) -> subtract (116, 74).
        win.process_motion_event(&EvtMotion::new(216, 174));
        win.process_mouse_event(&EvtMouse::new(
            216,
            174,
            EvtMouseButton::Left,
            EvtMouseAction::Down,
            0,
        ));
        win.process_mouse_event(&EvtMouse::new(
            216,
            174,
            EvtMouseButton::Middle,
            EvtMouseAction::Up,
            0,
        ));
        win.process_mouse_event(&EvtMouse::new(
            216,
            174,
            EvtMouseButton::Right,
            EvtMouseAction::DblClick,
            0,
        ));

        assert_eq!(
            win.drain_mouse_events(),
            vec![
                VlcWindowMouseEvent::Moved { x: 100, y: 100 },
                VlcWindowMouseEvent::Pressed {
                    button: MOUSE_BUTTON_LEFT
                },
                VlcWindowMouseEvent::Released {
                    button: MOUSE_BUTTON_CENTER
                },
                VlcWindowMouseEvent::DoubleClick {
                    button: MOUSE_BUTTON_RIGHT
                },
            ]
        );
    }

    #[test]
    fn mouse_auto_hide_timer_shows_then_hides_cursor() {
        let mut win = VoutWindow::new(
            VlcWindowHandle(13),
            640,
            360,
            None,
            VoutWindowConfig {
                mouse_hide_timeout_ms: 2_000,
            },
        )
        .unwrap();

        win.show_mouse();
        assert!(win.timer().active);
        assert!(win.timer().one_shot);
        assert_eq!(win.timer().delay_ms, 2_000);
        assert!(!win.is_mouse_hidden());

        win.trigger_hide_mouse_timer();
        assert!(!win.timer().active);
        assert!(win.is_mouse_hidden());
        assert_eq!(
            win.hide_mouse_calls(),
            &[(VlcWindowHandle(13), false), (VlcWindowHandle(13), true)]
        );
    }
}
