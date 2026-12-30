//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/vout_manager.hpp`
//! (with behavioral contract from `modules/gui/skins2/src/vout_manager.cpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/vout_manager.hpp`
//! - Copyright (C) 2009 the VideoLAN team
//! - Author: Erwan Tulou <brezhoneg1 at yahoo.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use crate::prelude::*;

/// VLC key code for mouse wheel scroll up (`KEY_MOUSEWHEELUP` from `vlc_actions.h`).
pub const KEY_MOUSEWHEELUP: i32 = 0x00F0_0000;

/// VLC key code for mouse wheel scroll down (`KEY_MOUSEWHEELDOWN` from `vlc_actions.h`).
pub const KEY_MOUSEWHEELDOWN: i32 = 0x00F1_0000;

/// Initial off-screen X coordinate of `VoutMainWindow` (`move(-50, -50)`).
pub const VOUT_MAIN_WINDOW_DEFAULT_X: i32 = -50;

/// Initial off-screen Y coordinate of `VoutMainWindow` (`move(-50, -50)`).
pub const VOUT_MAIN_WINDOW_DEFAULT_Y: i32 = -50;

/// Initial width of `VoutMainWindow` (`resize(10, 10)`).
pub const VOUT_MAIN_WINDOW_DEFAULT_WIDTH: i32 = 10;

/// Initial height of `VoutMainWindow` (`resize(10, 10)`).
pub const VOUT_MAIN_WINDOW_DEFAULT_HEIGHT: i32 = 10;

/// Default unset dimension sentinel used by `SavedWnd`.
pub const SAVED_WND_UNSET_DIM: i32 = -1;

/// Opaque identifier mirroring a `struct vlc_window *` handle passed by the vout provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct VlcWindowId(pub u64);

impl VlcWindowId {
    /// Creates a new `VlcWindowId` from a numeric handle value.
    pub const fn new(id: u64) -> Self {
        Self(id)
    }
}

/// Axis-aligned integer rectangle for window and monitor geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl WindowRect {
    /// Creates a rectangle at `(x, y)` with dimensions `(width, height)`.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Cursor visibility state controlled by `VoutManager::hide_mouse_wnd` (`OSFactory::CursorType_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CursorKind {
    #[default]
    DefaultArrow,
    NoCursor,
}

/// Key transition direction (`EvtKey::ActionType_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum KeyAction {
    #[default]
    Down,
    Up,
}

/// Keyboard event forwarded to `VoutMainWindow::process_key_event` (`EvtKey`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtKey {
    pub key: i32,
    pub action: KeyAction,
    pub modifiers: i32,
}

impl EvtKey {
    /// Creates a keyboard event with key code, transition, and modifier bitmask.
    pub const fn new(key: i32, action: KeyAction, modifiers: i32) -> Self {
        Self {
            key,
            action,
            modifiers,
        }
    }

    /// Returns the base key code without modifiers (`EvtKey::getKey`).
    pub const fn get_key(&self) -> i32 {
        self.key
    }

    /// Returns the modifier bitmask (`EvtInput::getMod`).
    pub const fn get_mod(&self) -> i32 {
        self.modifiers
    }

    /// Returns the combined key code and modifier flags (`EvtKey::getModKey`).
    pub const fn get_mod_key(&self) -> i32 {
        self.key | self.modifiers
    }

    /// Returns the key action state (`EvtKey::getKeyState`).
    pub const fn get_key_state(&self) -> KeyAction {
        self.action
    }
}

/// Mouse wheel scroll direction (`EvtScroll::Direction_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ScrollDirection {
    #[default]
    Up,
    Down,
}

/// Mouse scroll event forwarded to `VoutMainWindow::process_scroll_event` (`EvtScroll`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtScroll {
    pub x_pos: i32,
    pub y_pos: i32,
    pub direction: ScrollDirection,
    pub modifiers: i32,
}

impl EvtScroll {
    /// Creates a scroll event at `(x_pos, y_pos)` with direction and modifiers.
    pub const fn new(x_pos: i32, y_pos: i32, direction: ScrollDirection, modifiers: i32) -> Self {
        Self {
            x_pos,
            y_pos,
            direction,
            modifiers,
        }
    }

    /// Returns the mouse X coordinate (`EvtScroll::getXPos`).
    pub const fn get_x_pos(&self) -> i32 {
        self.x_pos
    }

    /// Returns the mouse Y coordinate (`EvtScroll::getYPos`).
    pub const fn get_y_pos(&self) -> i32 {
        self.y_pos
    }

    /// Returns the scroll direction (`EvtScroll::getDirection`).
    pub const fn get_direction(&self) -> ScrollDirection {
        self.direction
    }

    /// Returns the modifier bitmask (`EvtInput::getMod`).
    pub const fn get_mod(&self) -> i32 {
        self.modifiers
    }
}

/// Observable boolean variable (`VarBool` / `Subject<VarBool>`) mirroring fullscreen state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarBool {
    pub id: u64,
    pub name: String,
    value: bool,
}

impl VarBool {
    /// Creates a named boolean variable with an initial value.
    pub fn new(id: u64, name: impl Into<String>, value: bool) -> Self {
        Self {
            id,
            name: name.into(),
            value,
        }
    }

    /// Returns the current boolean value (`VarBool::get`).
    pub const fn get(&self) -> bool {
        self.value
    }

    /// Sets the boolean value (`VarBool::set`).
    pub fn set(&mut self, value: bool) {
        self.value = value;
    }
}

/// Dedicated child/fullscreen video output window (`VoutWindow`) owned per `vlc_window`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoutWindow {
    pub wnd_id: VlcWindowId,
    pub original_width: i32,
    pub original_height: i32,
    pub rect: WindowRect,
    pub monitor_info: WindowRect,
    pub ctrl_video_id: Option<u64>,
}

impl VoutWindow {
    /// Creates a `VoutWindow` associated with `wnd_id` and initial dimensions.
    pub const fn new(wnd_id: VlcWindowId, width: i32, height: i32) -> Self {
        Self {
            wnd_id,
            original_width: width,
            original_height: height,
            rect: WindowRect::new(0, 0, width, height),
            monitor_info: WindowRect::new(0, 0, 1920, 1080),
            ctrl_video_id: None,
        }
    }

    /// Updates the original source width (`VoutWindow::setOriginalWidth`).
    pub fn set_original_width(&mut self, width: i32) {
        self.original_width = width;
    }

    /// Updates the original source height (`VoutWindow::setOriginalHeight`).
    pub fn set_original_height(&mut self, height: i32) {
        self.original_height = height;
    }

    /// Moves the window (`GenericWindow::move`).
    pub fn move_to(&mut self, x: i32, y: i32) {
        self.rect.x = x;
        self.rect.y = y;
    }

    /// Resizes the window (`GenericWindow::resize`).
    pub fn resize(&mut self, width: i32, height: i32) {
        self.rect.width = width;
        self.rect.height = height;
    }

    /// Returns the monitor bounds on which this window is currently displayed.
    pub const fn get_monitor_info(&self) -> WindowRect {
        self.monitor_info
    }

    /// Returns the attached `CtrlVideo` id, if any (`VoutWindow::getCtrlVideo`).
    pub const fn get_ctrl_video_id(&self) -> Option<u64> {
        self.ctrl_video_id
    }

    /// Sets or clears the attached `CtrlVideo` id (`VoutWindow::setCtrlVideo`).
    pub fn set_ctrl_video_id(&mut self, ctrl_id: Option<u64>) {
        self.ctrl_video_id = ctrl_id;
    }
}

/// Skin video control slot (`CtrlVideo`) managed by [`VoutManager`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CtrlVideo {
    pub id: u64,
    pub useable: bool,
    pub used: bool,
    pub position: WindowRect,
    pub attached_vout: Option<VlcWindowId>,
    pub requested_size: Option<(i32, i32)>,
}

impl CtrlVideo {
    /// Creates a new `CtrlVideo` with the given id, position, and usability flag.
    pub const fn new(id: u64, position: WindowRect, useable: bool) -> Self {
        Self {
            id,
            useable,
            used: false,
            position,
            attached_vout: None,
            requested_size: None,
        }
    }

    /// Returns `true` when the control is visible and eligible for video (`CtrlVideo::isUseable`).
    pub const fn is_useable(&self) -> bool {
        self.useable
    }

    /// Returns `true` when a `VoutWindow` is currently attached (`CtrlVideo::isUsed`).
    pub const fn is_used(&self) -> bool {
        self.used
    }

    /// Attaches a `VoutWindow` to this control (`CtrlVideo::attachVoutWindow`).
    pub fn attach_vout_window(
        &mut self,
        vout_window: &mut VoutWindow,
        width: i32,
        height: i32,
    ) {
        self.used = true;
        self.attached_vout = Some(vout_window.wnd_id);
        vout_window.set_ctrl_video_id(Some(self.id));
        if width >= 0 && height >= 0 {
            self.requested_size = Some((width, height));
        } else {
            self.requested_size = None;
        }
    }

    /// Detaches any currently attached `VoutWindow` (`CtrlVideo::detachVoutWindow`).
    pub fn detach_vout_window(&mut self, vout_window: Option<&mut VoutWindow>) {
        self.used = false;
        self.attached_vout = None;
        if let Some(vw) = vout_window {
            vw.set_ctrl_video_id(None);
        }
    }

    /// Resizes the control to accommodate updated video dimensions (`CtrlVideo::resizeControl`).
    pub fn resize_control(&mut self, width: i32, height: i32) {
        self.position.width = width;
        self.position.height = height;
    }
}

/// Fullscreen controller window handle (`FscWindow`) tracked by [`VoutManager`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FscWindow {
    pub rect: WindowRect,
}

impl FscWindow {
    /// Creates a new `FscWindow` with the given initial bounds.
    pub const fn new(rect: WindowRect) -> Self {
        Self { rect }
    }

    /// Repositions the fullscreen controller relative to the fullscreen monitor (`FscWindow::moveTo`).
    pub fn move_to(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.rect = WindowRect::new(x, y, width, height);
    }
}

/// Saved association between a `vlc_window`, its skin `VoutWindow`, an optional `CtrlVideo`,
/// and memorized dimensions across theme or layout transitions (`SavedWnd`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedWnd {
    pub p_wnd: VlcWindowId,
    pub vout_window: VoutWindow,
    pub ctrl_video_id: Option<u64>,
    pub height: i32,
    pub width: i32,
}

impl SavedWnd {
    /// Creates a `SavedWnd` entry (`SavedWnd::SavedWnd`).
    pub const fn new(
        p_wnd: VlcWindowId,
        vout_window: VoutWindow,
        ctrl_video_id: Option<u64>,
        height: i32,
        width: i32,
    ) -> Self {
        Self {
            p_wnd,
            vout_window,
            ctrl_video_id,
            height,
            width,
        }
    }

    /// Creates a `SavedWnd` entry with default `-1` saved dimensions.
    pub const fn with_default_size(
        p_wnd: VlcWindowId,
        vout_window: VoutWindow,
        ctrl_video_id: Option<u64>,
    ) -> Self {
        Self::new(
            p_wnd,
            vout_window,
            ctrl_video_id,
            SAVED_WND_UNSET_DIM,
            SAVED_WND_UNSET_DIM,
        )
    }
}

/// Top-level fullscreen video host window (`VoutMainWindow`, subclass of `GenericWindow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoutMainWindow {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub visible: bool,
    pub is_fullscreen_window: bool,
    pub sent_keys: Vec<i32>,
}

impl Default for VoutMainWindow {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl VoutMainWindow {
    /// Constructs a `VoutMainWindow`, sizing to `10x10` and moving to `(-50, -50)`.
    pub fn new(left: i32, top: i32) -> Self {
        let mut win = Self {
            left,
            top,
            width: 0,
            height: 0,
            visible: false,
            is_fullscreen_window: true,
            sent_keys: Vec::new(),
        };
        win.resize(
            VOUT_MAIN_WINDOW_DEFAULT_WIDTH,
            VOUT_MAIN_WINDOW_DEFAULT_HEIGHT,
        );
        win.move_to(VOUT_MAIN_WINDOW_DEFAULT_X, VOUT_MAIN_WINDOW_DEFAULT_Y);
        win
    }

    /// Moves the window (`GenericWindow::move`).
    pub fn move_to(&mut self, left: i32, top: i32) {
        self.left = left;
        self.top = top;
    }

    /// Resizes the window (`GenericWindow::resize`).
    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }

    /// Shows the fullscreen window (`GenericWindow::show`).
    pub fn show(&mut self) {
        self.visible = true;
    }

    /// Hides the fullscreen window (`GenericWindow::hide`).
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Forwards key-down events with modifiers as VLC hotkeys (`processEvent(EvtKey&)`).
    ///
    /// Returns the dispatched key code when `evt.get_key_state() == KeyAction::Down`.
    pub fn process_key_event(&mut self, evt: &EvtKey) -> Option<i32> {
        if evt.get_key_state() == KeyAction::Down {
            let key = evt.get_mod_key();
            self.sent_keys.push(key);
            Some(key)
        } else {
            None
        }
    }

    /// Converts mouse wheel scroll events into core hotkey codes (`processEvent(EvtScroll&)`).
    pub fn process_scroll_event(&mut self, evt: &EvtScroll) -> i32 {
        let mut i_vlck = 0;
        i_vlck |= evt.get_mod();
        i_vlck |= match evt.get_direction() {
            ScrollDirection::Up => KEY_MOUSEWHEELUP,
            ScrollDirection::Down => KEY_MOUSEWHEELDOWN,
        };
        self.sent_keys.push(i_vlck);
        i_vlck
    }
}

/// Singleton manager coordinating `vlc_window` providers, skin `CtrlVideo` slots,
/// theme/layout swaps, and fullscreen transitions (`VoutManager`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoutManager {
    ctrl_video_vec: Vec<CtrlVideo>,
    ctrl_video_vec_backup: Vec<CtrlVideo>,
    saved_wnd_vec: Vec<SavedWnd>,
    vout_main_window: VoutMainWindow,
    fsc_window: Option<FscWindow>,
    fullscreen_var: VarBool,
    cursor: CursorKind,
    monitors: Vec<WindowRect>,
    qt_fullscreen_screennumber: Option<i32>,
    next_ctrl_id: u64,
    last_activity_tick: VlcTick,
}

impl Default for VoutManager {
    fn default() -> Self {
        Self::new(1920, 1080)
    }
}

impl VoutManager {
    /// Initializes a `VoutManager` covering the primary screen `(screen_width, screen_height)`.
    pub fn new(screen_width: i32, screen_height: i32) -> Self {
        let mut vout_main_window = VoutMainWindow::new(0, 0);
        vout_main_window.move_to(0, 0);
        vout_main_window.resize(screen_width, screen_height);

        let primary_monitor = WindowRect::new(0, 0, screen_width, screen_height);

        Self {
            ctrl_video_vec: Vec::new(),
            ctrl_video_vec_backup: Vec::new(),
            saved_wnd_vec: Vec::new(),
            vout_main_window,
            fsc_window: None,
            fullscreen_var: VarBool::new(1, "vlc.fullscreen", false),
            cursor: CursorKind::DefaultArrow,
            monitors: vec![primary_monitor],
            qt_fullscreen_screennumber: None,
            next_ctrl_id: 1,
            last_activity_tick: VLC_TICK_INVALID,
        }
    }

    /// Configures available monitors for multi-screen fullscreen placement.
    pub fn set_monitors(&mut self, monitors: Vec<WindowRect>) {
        if !monitors.is_empty() {
            self.monitors = monitors;
        }
    }

    /// Sets the `qt-fullscreen-screennumber` preference (`None` or `< 0` means current monitor).
    pub fn set_qt_fullscreen_screennumber(&mut self, screen_num: Option<i32>) {
        self.qt_fullscreen_screennumber = screen_num;
    }

    /// Returns the observed fullscreen `VarBool`.
    pub const fn fullscreen_var(&self) -> &VarBool {
        &self.fullscreen_var
    }

    /// Returns the current cursor visibility state.
    pub const fn cursor(&self) -> CursorKind {
        self.cursor
    }

    /// Returns a slice of active saved windows.
    pub fn saved_windows(&self) -> &[SavedWnd] {
        &self.saved_wnd_vec
    }

    /// Returns registered `CtrlVideo` controls in the active theme.
    pub fn ctrl_videos(&self) -> &[CtrlVideo] {
        &self.ctrl_video_vec
    }

    /// Accepts a new `vlc_window` request from the vout window provider (`acceptWnd`).
    pub fn accept_wnd(&mut self, p_wnd: VlcWindowId, width: i32, height: i32) {
        let mut vout_window = VoutWindow::new(p_wnd, width, height);
        let best_ctrl_id = self.get_best_ctrl_video();

        if let Some(ctrl_id) = best_ctrl_id {
            if let Some(ctrl) = self.ctrl_video_vec.iter_mut().find(|c| c.id == ctrl_id) {
                ctrl.attach_vout_window(
                    &mut vout_window,
                    SAVED_WND_UNSET_DIM,
                    SAVED_WND_UNSET_DIM,
                );
            }
        } else {
            vout_window.set_ctrl_video_id(None);
        }

        self.saved_wnd_vec
            .push(SavedWnd::with_default_size(p_wnd, vout_window, best_ctrl_id));
    }

    /// Releases a `vlc_window` when the vout provider closes it (`releaseWnd`).
    ///
    /// Returns `true` if a matching window was found and removed.
    pub fn release_wnd(&mut self, p_wnd: VlcWindowId) -> bool {
        let mut removed = false;
        if let Some(idx) = self.saved_wnd_vec.iter().position(|s| s.p_wnd == p_wnd) {
            let mut entry = self.saved_wnd_vec.remove(idx);
            if let Some(ctrl_id) = entry.ctrl_video_id {
                if let Some(ctrl) = self.ctrl_video_vec.iter_mut().find(|c| c.id == ctrl_id) {
                    ctrl.detach_vout_window(Some(&mut entry.vout_window));
                }
            }
            removed = true;
        }

        // Force fullscreen to false so the user regains control.
        self.set_fullscreen_state(false);
        removed
    }

    /// Updates the size of an active `vlc_window` (`setSizeWnd`).
    pub fn set_size_wnd(&mut self, p_wnd: VlcWindowId, width: i32, height: i32) -> bool {
        if let Some(saved) = self.saved_wnd_vec.iter_mut().find(|s| s.p_wnd == p_wnd) {
            saved.vout_window.set_original_width(width);
            saved.vout_window.set_original_height(height);

            if let Some(ctrl_id) = saved.vout_window.get_ctrl_video_id() {
                if let Some(ctrl) = self.ctrl_video_vec.iter_mut().find(|c| c.id == ctrl_id) {
                    ctrl.resize_control(width, height);
                }
            }
            true
        } else {
            false
        }
    }

    /// Sets fullscreen mode for a `vlc_window` (`setFullscreenWnd`).
    pub fn set_fullscreen_wnd(&mut self, p_wnd: VlcWindowId, fullscreen: bool) {
        if fullscreen {
            self.configure_fullscreen(p_wnd);
        }
        self.set_fullscreen_state(fullscreen);
    }

    /// Shows or hides the mouse cursor for a `vlc_window` (`hideMouseWnd`).
    pub fn hide_mouse_wnd(&mut self, _p_wnd: VlcWindowId, hide: bool) {
        self.cursor = if hide {
            CursorKind::NoCursor
        } else {
            CursorKind::DefaultArrow
        };
    }

    /// Registers a `CtrlVideo` when building a theme (`registerCtrlVideo`).
    pub fn register_ctrl_video(&mut self, mut ctrl: CtrlVideo) -> u64 {
        if ctrl.id == 0 {
            ctrl.id = self.next_ctrl_id;
            self.next_ctrl_id += 1;
        } else if ctrl.id >= self.next_ctrl_id {
            self.next_ctrl_id = ctrl.id + 1;
        }
        let id = ctrl.id;
        self.ctrl_video_vec.push(ctrl);
        id
    }

    /// Registers the fullscreen controller window (`registerFSC`).
    pub fn register_fsc(&mut self, win: FscWindow) {
        self.fsc_window = Some(win);
    }

    /// Returns the registered fullscreen controller window (`getFscWindow`).
    pub const fn get_fsc_window(&self) -> Option<&FscWindow> {
        self.fsc_window.as_ref()
    }

    /// Returns a mutable reference to the registered fullscreen controller window.
    pub fn get_fsc_window_mut(&mut self) -> Option<&mut FscWindow> {
        self.fsc_window.as_mut()
    }

    /// Saves active vout attachments and backs up `CtrlVideo` list before theme reload (`saveVoutConfig`).
    pub fn save_vout_config(&mut self) {
        for saved in &mut self.saved_wnd_vec {
            if let Some(ctrl_id) = saved.ctrl_video_id {
                if let Some(ctrl) = self.ctrl_video_vec.iter_mut().find(|c| c.id == ctrl_id) {
                    ctrl.detach_vout_window(Some(&mut saved.vout_window));
                    saved.width = ctrl.position.width;
                    saved.height = ctrl.position.height;
                }
                saved.ctrl_video_id = None;
            }
        }

        self.ctrl_video_vec_backup = self.ctrl_video_vec.clone();
        self.ctrl_video_vec.clear();
    }

    /// Restores vout attachments after a theme change (`restoreVoutConfig`).
    pub fn restore_vout_config(&mut self, success: bool) {
        if !success {
            self.ctrl_video_vec = self.ctrl_video_vec_backup.clone();
        }

        for saved in &mut self.saved_wnd_vec {
            let best_id = self
                .ctrl_video_vec
                .iter()
                .find(|c| c.is_useable() && !c.is_used())
                .map(|c| c.id);

            if let Some(ctrl_id) = best_id {
                if let Some(ctrl) = self.ctrl_video_vec.iter_mut().find(|c| c.id == ctrl_id) {
                    ctrl.attach_vout_window(
                        &mut saved.vout_window,
                        SAVED_WND_UNSET_DIM,
                        SAVED_WND_UNSET_DIM,
                    );
                    saved.ctrl_video_id = Some(ctrl_id);
                }
            }
        }
    }

    /// Detaches any vout currently bound to `ctrl_id` when swapping layouts (`discardVout`).
    pub fn discard_vout(&mut self, ctrl_id: u64) {
        for saved in &mut self.saved_wnd_vec {
            if saved.ctrl_video_id == Some(ctrl_id) {
                if let Some(ctrl) = self.ctrl_video_vec.iter_mut().find(|c| c.id == ctrl_id) {
                    ctrl.detach_vout_window(Some(&mut saved.vout_window));
                    saved.width = ctrl.position.width;
                    saved.height = ctrl.position.height;
                }
                saved.ctrl_video_id = None;
                break;
            }
        }
    }

    /// Attaches the first unbound vout to `ctrl_id` when swapping layouts (`requestVout`).
    pub fn request_vout(&mut self, ctrl_id: u64) {
        for saved in &mut self.saved_wnd_vec {
            if saved.ctrl_video_id.is_none() {
                if let Some(ctrl) = self.ctrl_video_vec.iter_mut().find(|c| c.id == ctrl_id) {
                    ctrl.attach_vout_window(&mut saved.vout_window, saved.width, saved.height);
                    saved.ctrl_video_id = Some(ctrl_id);
                }
                break;
            }
        }
    }

    /// Returns the id of the first usable and unused `CtrlVideo` (`getBestCtrlVideo`).
    pub fn get_best_ctrl_video(&self) -> Option<u64> {
        self.ctrl_video_vec
            .iter()
            .find(|c| c.is_useable() && !c.is_used())
            .map(|c| c.id)
    }

    /// Returns an immutable reference to `VoutMainWindow` (`getVoutMainWindow`).
    pub const fn get_vout_main_window(&self) -> &VoutMainWindow {
        &self.vout_main_window
    }

    /// Returns a mutable reference to `VoutMainWindow`.
    pub fn get_vout_main_window_mut(&mut self) -> &mut VoutMainWindow {
        &mut self.vout_main_window
    }

    /// Returns `true` if at least one video output window is active (`hasVout`).
    pub fn has_vout(&self) -> bool {
        !self.saved_wnd_vec.is_empty()
    }

    /// Observer callback invoked when the fullscreen `VarBool` changes (`onUpdate`).
    pub fn on_update(&mut self, variable: &VarBool) {
        if variable.id == self.fullscreen_var.id {
            if variable.get() {
                self.vout_main_window.show();
            } else {
                self.vout_main_window.hide();
            }
        }
    }

    /// Reconfigures fullscreen geometry across monitors for `p_wnd` (`configureFullscreen`).
    pub fn configure_fullscreen(&mut self, p_wnd: VlcWindowId) -> bool {
        let Some(saved) = self.saved_wnd_vec.iter_mut().find(|s| s.p_wnd == p_wnd) else {
            return false;
        };

        let target_rect = match self.qt_fullscreen_screennumber {
            Some(idx) if idx >= 0 => self
                .monitors
                .get(idx as usize)
                .copied()
                .unwrap_or_else(|| saved.vout_window.get_monitor_info()),
            _ => saved.vout_window.get_monitor_info(),
        };

        self.vout_main_window.move_to(target_rect.x, target_rect.y);
        self.vout_main_window
            .resize(target_rect.width, target_rect.height);

        if let Some(fsc) = &mut self.fsc_window {
            fsc.move_to(
                target_rect.x,
                target_rect.y,
                target_rect.width,
                target_rect.height,
            );
        }

        saved.vout_window.move_to(target_rect.x, target_rect.y);
        saved
            .vout_window
            .resize(target_rect.width, target_rect.height);
        true
    }

    /// Records the latest vout management timestamp in `VlcTick`.
    pub fn set_last_activity_tick(&mut self, tick: VlcTick) {
        self.last_activity_tick = tick;
    }

    /// Returns the last recorded vout management timestamp in `VlcTick`.
    pub const fn last_activity_tick(&self) -> VlcTick {
        self.last_activity_tick
    }

    fn set_fullscreen_state(&mut self, fullscreen: bool) {
        self.fullscreen_var.set(fullscreen);
        let var_snapshot = self.fullscreen_var.clone();
        self.on_update(&var_snapshot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vout_main_window_defaults_and_events() {
        let mut win = VoutMainWindow::new(0, 0);
        assert_eq!(win.left, VOUT_MAIN_WINDOW_DEFAULT_X);
        assert_eq!(win.top, VOUT_MAIN_WINDOW_DEFAULT_Y);
        assert_eq!(win.width, VOUT_MAIN_WINDOW_DEFAULT_WIDTH);
        assert_eq!(win.height, VOUT_MAIN_WINDOW_DEFAULT_HEIGHT);
        assert!(win.is_fullscreen_window);

        let key_up = EvtKey::new(0x20, KeyAction::Up, 0x0100_0000);
        assert_eq!(win.process_key_event(&key_up), None);

        let key_down = EvtKey::new(0x20, KeyAction::Down, 0x0100_0000);
        assert_eq!(win.process_key_event(&key_down), Some(0x0100_0020));

        let scroll_up = EvtScroll::new(10, 20, ScrollDirection::Up, 0x0200_0000);
        assert_eq!(
            win.process_scroll_event(&scroll_up),
            0x0200_0000 | KEY_MOUSEWHEELUP
        );

        let scroll_down = EvtScroll::new(10, 20, ScrollDirection::Down, 0);
        assert_eq!(win.process_scroll_event(&scroll_down), KEY_MOUSEWHEELDOWN);
        assert_eq!(win.sent_keys.len(), 3);
    }

    #[test]
    fn accept_resize_and_release_wnd_lifecycle() {
        let mut mgr = VoutManager::new(1920, 1080);
        assert!(!mgr.has_vout());

        let ctrl_id = mgr.register_ctrl_video(CtrlVideo::new(
            0,
            WindowRect::new(10, 20, 640, 360),
            true,
        ));
        let wnd = VlcWindowId::new(42);
        mgr.accept_wnd(wnd, 800, 600);
        assert!(mgr.has_vout());
        assert_eq!(mgr.saved_windows()[0].ctrl_video_id, Some(ctrl_id));
        assert!(mgr.ctrl_videos()[0].is_used());

        assert!(mgr.set_size_wnd(wnd, 1280, 720));
        assert_eq!(mgr.saved_windows()[0].vout_window.original_width, 1280);
        assert_eq!(mgr.saved_windows()[0].vout_window.original_height, 720);
        assert_eq!(mgr.ctrl_videos()[0].position.width, 1280);
        assert_eq!(mgr.ctrl_videos()[0].position.height, 720);

        mgr.hide_mouse_wnd(wnd, true);
        assert_eq!(mgr.cursor(), CursorKind::NoCursor);
        mgr.hide_mouse_wnd(wnd, false);
        assert_eq!(mgr.cursor(), CursorKind::DefaultArrow);

        assert!(mgr.release_wnd(wnd));
        assert!(!mgr.has_vout());
        assert!(!mgr.ctrl_videos()[0].is_used());
        assert!(!mgr.fullscreen_var().get());
    }

    #[test]
    fn save_restore_and_layout_discard_request_preserve_dimensions() {
        let mut mgr = VoutManager::new(1920, 1080);
        let c1 = mgr.register_ctrl_video(CtrlVideo::new(
            1,
            WindowRect::new(0, 0, 720, 480),
            true,
        ));
        let wnd = VlcWindowId::new(99);
        mgr.accept_wnd(wnd, 640, 480);

        mgr.discard_vout(c1);
        assert_eq!(mgr.saved_windows()[0].ctrl_video_id, None);
        assert_eq!(mgr.saved_windows()[0].width, 720);
        assert_eq!(mgr.saved_windows()[0].height, 480);
        assert!(!mgr.ctrl_videos()[0].is_used());

        mgr.request_vout(c1);
        assert_eq!(mgr.saved_windows()[0].ctrl_video_id, Some(c1));
        assert_eq!(mgr.ctrl_videos()[0].requested_size, Some((720, 480)));

        mgr.save_vout_config();
        assert!(mgr.ctrl_videos().is_empty());
        assert_eq!(mgr.saved_windows()[0].ctrl_video_id, None);

        // Theme reload failed -> restore previous CtrlVideo list and reattach.
        mgr.restore_vout_config(false);
        assert_eq!(mgr.ctrl_videos().len(), 1);
        assert_eq!(mgr.saved_windows()[0].ctrl_video_id, Some(c1));
        assert!(mgr.ctrl_videos()[0].is_used());
    }

    #[test]
    fn fullscreen_configuration_moves_main_fsc_and_vout_windows() {
        let mut mgr = VoutManager::new(1920, 1080);
        mgr.set_monitors(vec![
            WindowRect::new(0, 0, 1920, 1080),
            WindowRect::new(1920, 0, 2560, 1440),
        ]);
        mgr.set_qt_fullscreen_screennumber(Some(1));
        mgr.register_fsc(FscWindow::new(WindowRect::new(0, 0, 400, 80)));

        let wnd = VlcWindowId::new(7);
        mgr.accept_wnd(wnd, 640, 360);
        mgr.set_fullscreen_wnd(wnd, true);

        assert!(mgr.fullscreen_var().get());
        assert!(mgr.get_vout_main_window().visible);
        assert_eq!(mgr.get_vout_main_window().left, 1920);
        assert_eq!(mgr.get_vout_main_window().width, 2560);
        assert_eq!(mgr.get_vout_main_window().height, 1440);
        assert_eq!(
            mgr.get_fsc_window().map(|f| f.rect),
            Some(WindowRect::new(1920, 0, 2560, 1440))
        );
        assert_eq!(
            mgr.saved_windows()[0].vout_window.rect,
            WindowRect::new(1920, 0, 2560, 1440)
        );

        mgr.set_fullscreen_wnd(wnd, false);
        assert!(!mgr.fullscreen_var().get());
        assert!(!mgr.get_vout_main_window().visible);
    }
}
