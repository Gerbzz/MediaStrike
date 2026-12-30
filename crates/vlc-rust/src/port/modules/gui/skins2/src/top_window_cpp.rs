//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/top_window.cpp`
//! (and `top_window.hpp` contract).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/src/top_window.cpp` (~569 LOC)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per VideoLAN VLC upstream)

use crate::prelude::*;
use std::collections::{HashMap, HashSet};

/// VLC key code for mouse wheel up (`KEY_MOUSEWHEELUP` from `include/vlc_actions.h`).
pub const KEY_MOUSEWHEELUP: u32 = 0x00F0_0000;
/// VLC key code for mouse wheel down (`KEY_MOUSEWHEELDOWN` from `include/vlc_actions.h`).
pub const KEY_MOUSEWHEELDOWN: u32 = 0x00F1_0000;
/// VLC modifier masks (`include/vlc_actions.h`).
pub const KEY_MODIFIER_ALT: u32 = 0x0100_0000;
pub const KEY_MODIFIER_SHIFT: u32 = 0x0200_0000;
pub const KEY_MODIFIER_CTRL: u32 = 0x0400_0000;
pub const KEY_MODIFIER_META: u32 = 0x0800_0000;
pub const KEY_MODIFIER_COMMAND: u32 = 0x1000_0000;

/// Identifier for a top-level skins2 window.
pub type WindowId = usize;
/// Identifier for a skin layout (`GenericLayout`).
pub type LayoutId = usize;
/// Identifier for a skin control (`CtrlGeneric`).
pub type ControlId = usize;
/// Identifier for a popup menu (`Popup`).
pub type PopupId = usize;

/// Top-level window kind (`GenericWindow::WindowType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Control bounding rectangle relative to its parent layout (`Position`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Position {
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    /// Checks whether control-relative coordinates `(x_rel, y_rel)` fall within `[0, width) x [0, height)`.
    pub const fn contains_rel(&self, x_rel: i32, y_rel: i32) -> bool {
        x_rel >= 0 && y_rel >= 0 && x_rel < self.width && y_rel < self.height
    }
}

/// Rectangular blit parameters for `OSGraphics::copyToWindow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BlitRect {
    pub src_left: i32,
    pub src_top: i32,
    pub width: i32,
    pub height: i32,
    pub dst_left: i32,
    pub dst_top: i32,
}

/// Focus change event (`EvtFocus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EvtFocus {
    pub focus: bool,
}

/// Menu selection event (`EvtMenu`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EvtMenu {
    pub item_id: i32,
}

/// Pointer motion event (`EvtMotion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EvtMotion {
    pub x_pos: i32,
    pub y_pos: i32,
}

/// Pointer enter event (`EvtEnter`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EvtEnter;

/// Pointer leave event (`EvtLeave`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EvtLeave;

/// Mouse button action (`EvtMouse::ActionType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MouseAction {
    Down,
    Up,
    DblClick,
}

/// Mouse button event (`EvtMouse`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EvtMouse {
    pub x_pos: i32,
    pub y_pos: i32,
    pub button: i32,
    pub action: MouseAction,
    pub mod_mask: u32,
}

/// Key press/release state (`EvtKey::ActionType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KeyState {
    Down,
    Up,
}

/// Keyboard event (`EvtKey`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EvtKey {
    pub mod_key: u32,
    pub key_state: KeyState,
}

/// Mouse wheel scroll direction (`EvtScroll::Direction_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ScrollDirection {
    Up,
    Down,
}

/// Mouse wheel scroll event (`EvtScroll`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EvtScroll {
    pub x_pos: i32,
    pub y_pos: i32,
    pub direction: ScrollDirection,
    pub mod_mask: u32,
}

/// Drag-and-drop drop event (`EvtDragDrop`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EvtDragDrop {
    pub x_pos: i32,
    pub y_pos: i32,
    pub files: Vec<String>,
}

/// Drag-and-drop hover event (`EvtDragOver`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EvtDragOver {
    pub x_pos: i32,
    pub y_pos: i32,
}

/// Drag-and-drop leave event (`EvtDragLeave`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EvtDragLeave;

/// Generic skins2 event dispatched to controls (`EvtGeneric`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum EvtGeneric {
    Focus(EvtFocus),
    Menu(EvtMenu),
    Motion(EvtMotion),
    Enter(EvtEnter),
    Leave(EvtLeave),
    Mouse(EvtMouse),
    Key(EvtKey),
    Scroll(EvtScroll),
    DragDrop(EvtDragDrop),
    DragOver(EvtDragOver),
    DragLeave(EvtDragLeave),
}

/// Control entry with z-order layer (`LayeredControl`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LayeredControl {
    pub control_id: ControlId,
    pub layer: i32,
}

/// Log severity emitted by `TopWindow` diagnostics (`msg_Warn`, `msg_Dbg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Debug,
    Warn,
}

/// Host environment interface encapsulating `WindowManager`, `VarManager`,
/// `GenericLayout`, `CtrlGeneric`, `OSWindow`, `OSGraphics`, `Dialogs`, and player/playlist bridges.
pub trait TopWindowHost {
    /// Registers a window with `WindowManager`.
    fn register_window(&mut self, window_id: WindowId);
    /// Unregisters a window from `WindowManager`.
    fn unregister_window(&mut self, window_id: WindowId);
    /// Registers the window's `maximized` boolean variable in `VarManager`.
    fn register_maximized_var(&mut self, window_id: WindowId, initial: bool);
    /// Returns the currently active popup menu, if any.
    fn active_popup(&self) -> Option<PopupId>;
    /// Forwards an `EvtMenu` to the active popup.
    fn handle_popup_event(&mut self, popup_id: PopupId, evt: EvtMenu);
    /// Raises the window in the window manager stack.
    fn raise_window(&mut self, window_id: WindowId);
    /// Shows the global tooltip window using the current tooltip text variable.
    fn show_tooltip(&mut self);
    /// Hides the global tooltip window.
    fn hide_tooltip(&mut self);
    /// Updates `VarManager::getHelpText()`.
    fn set_help_text(&mut self, text: &str);
    /// Updates `VarManager::getTooltipText()`.
    fn set_tooltip_text(&mut self, text: &str);
    /// Notifies `WindowManager::onWindowHidden()`.
    fn on_window_hidden(&mut self);

    /// Shows the underlying `OSWindow`.
    fn os_window_show(&mut self, window_id: WindowId);
    /// Hides the underlying `OSWindow`.
    fn os_window_hide(&mut self, window_id: WindowId);
    /// Resizes the underlying `OSWindow`.
    fn os_window_resize(&mut self, window_id: WindowId, width: i32, height: i32);

    /// Returns ordered `LayeredControl` entries in a layout.
    fn layout_controls(&self, layout_id: LayoutId) -> Vec<LayeredControl>;
    /// Returns current `(width, height)` of a layout.
    fn layout_size(&self, layout_id: LayoutId) -> (i32, i32);
    /// Checks `new_layout.isTightlyCoupledWith(prev_layout)`.
    fn layouts_tightly_coupled(&self, new_layout: LayoutId, prev_layout: LayoutId) -> bool;
    /// Resizes a layout (`GenericLayout::resize`).
    fn resize_layout(&mut self, layout_id: LayoutId, width: i32, height: i32);
    /// Associates a layout with a parent `TopWindow`.
    fn set_layout_window(&mut self, layout_id: LayoutId, window_id: Option<WindowId>);
    /// Sets the active flag (`getActiveVar().set(...)`) on a layout.
    fn set_layout_active(&mut self, layout_id: LayoutId, active: bool);
    /// Notifies `GenericLayout::onShow()`.
    fn layout_on_show(&mut self, layout_id: LayoutId);
    /// Notifies `GenericLayout::onHide()`.
    fn layout_on_hide(&mut self, layout_id: LayoutId);
    /// Copies a rectangle from the layout image to the OS window (`copyToWindow`).
    fn copy_layout_image_to_window(
        &mut self,
        layout_id: LayoutId,
        window_id: WindowId,
        rect: BlitRect,
    );
    /// Applies the layout image alpha/shape mask to the OS window (`applyMaskToWindow`).
    fn apply_layout_mask_to_window(&mut self, layout_id: LayoutId, window_id: WindowId);

    /// Returns control type tag (e.g. `"tree"`, `"button"`).
    fn control_type(&self, ctrl_id: ControlId) -> &str;
    /// Returns control position in its layout, or `None` if unset.
    fn control_position(&self, ctrl_id: ControlId) -> Option<Position>;
    /// Returns whether the control is visible.
    fn is_control_visible(&self, ctrl_id: ControlId) -> bool;
    /// Returns whether `(x_rel, y_rel)` hits the control.
    fn control_mouse_over(&self, ctrl_id: ControlId, x_rel: i32, y_rel: i32) -> bool;
    /// Returns whether the control can receive keyboard focus.
    fn is_control_focusable(&self, ctrl_id: ControlId) -> bool;
    /// Returns whether the control consumes scroll wheel events.
    fn is_control_scrollable(&self, ctrl_id: ControlId) -> bool;
    /// Returns the control's status/help text.
    fn control_help_text(&self, ctrl_id: ControlId) -> &str;
    /// Returns the control's tooltip text.
    fn control_tooltip_text(&self, ctrl_id: ControlId) -> &str;
    /// Dispatches an event to a control (`CtrlGeneric::handleEvent`).
    fn handle_control_event(&mut self, ctrl_id: ControlId, evt: EvtGeneric);

    /// Forwards an unhandled hotkey / wheel key code to `Dialogs::sendKey`.
    fn send_key(&mut self, mod_key: u32);
    /// Locks the playlist/player, attempts `vlc_player_AddAssociatedMedia(SPU_ES, path, true, true, true)`,
    /// unlocks, and returns `true` if recognized and added as a subtitle.
    fn try_add_associated_subtitle(&mut self, path: &str) -> bool;
    /// Executes `CmdAddItem(path, play_on_drop)`.
    fn add_playlist_item(&mut self, path: &str, play_on_drop: bool);
    /// Emits a diagnostic log message (`msg_Dbg` / `msg_Warn`).
    fn log(&mut self, level: LogLevel, msg: &str);
}

/// Top-level skinned window (`TopWindow`, inheriting `GenericWindow`).
#[derive(Debug, Clone)]
pub struct TopWindow {
    id: WindowId,
    window_type: WindowType,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    drag_drop: bool,
    play_on_drop: bool,
    initial_visibility: bool,
    visible: bool,
    maximized: bool,
    active_layout: Option<LayoutId>,
    last_hit_control: Option<ControlId>,
    capturing_control: Option<ControlId>,
    focus_control: Option<ControlId>,
    drag_control: Option<ControlId>,
}

impl TopWindow {
    /// Creates and registers a `TopWindow` (`TopWindow::TopWindow`).
    #[allow(clippy::too_many_arguments)]
    pub fn new<H: TopWindowHost>(
        id: WindowId,
        left: i32,
        top: i32,
        drag_drop: bool,
        play_on_drop: bool,
        visible: bool,
        window_type: WindowType,
        host: &mut H,
    ) -> Self {
        host.register_window(id);
        host.register_maximized_var(id, false);
        Self {
            id,
            window_type,
            left,
            top,
            width: 0,
            height: 0,
            drag_drop,
            play_on_drop,
            initial_visibility: visible,
            visible: false,
            maximized: false,
            active_layout: None,
            last_hit_control: None,
            capturing_control: None,
            focus_control: None,
            drag_control: None,
        }
    }

    /// Destructor equivalent (`TopWindow::~TopWindow`), unregistering from `WindowManager`.
    pub fn destroy<H: TopWindowHost>(&mut self, host: &mut H) {
        host.unregister_window(self.id);
    }

    pub const fn id(&self) -> WindowId {
        self.id
    }

    pub const fn window_type(&self) -> WindowType {
        self.window_type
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

    pub const fn drag_drop_enabled(&self) -> bool {
        self.drag_drop
    }

    pub const fn initial_visibility(&self) -> bool {
        self.initial_visibility
    }

    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    pub const fn is_maximized(&self) -> bool {
        self.maximized
    }

    pub fn set_maximized(&mut self, maximized: bool) {
        self.maximized = maximized;
    }

    pub const fn active_layout(&self) -> Option<LayoutId> {
        self.active_layout
    }

    pub const fn last_hit_control(&self) -> Option<ControlId> {
        self.last_hit_control
    }

    pub const fn capturing_control(&self) -> Option<ControlId> {
        self.capturing_control
    }

    pub const fn focus_control(&self) -> Option<ControlId> {
        self.focus_control
    }

    pub const fn drag_control(&self) -> Option<ControlId> {
        self.drag_control
    }

    /// Moves the window (`GenericWindow::move`).
    pub fn move_to(&mut self, left: i32, top: i32) {
        self.left = left;
        self.top = top;
    }

    /// Resizes the window (`GenericWindow::resize`).
    pub fn resize<H: TopWindowHost>(&mut self, width: i32, height: i32, host: &mut H) {
        self.width = width;
        self.height = height;
        host.os_window_resize(self.id, width, height);
    }

    /// Raises the window (`GenericWindow::raise`).
    pub fn raise<H: TopWindowHost>(&self, host: &mut H) {
        host.raise_window(self.id);
    }

    /// Processes focus events (`TopWindow::processEvent(EvtFocus&)`).
    pub fn process_focus(&mut self, _evt: &EvtFocus) {
        // Intentional no-op matching upstream TopWindow::processEvent(EvtFocus&)
    }

    /// Processes popup menu events (`TopWindow::processEvent(EvtMenu&)`).
    pub fn process_menu<H: TopWindowHost>(&mut self, evt: &EvtMenu, host: &mut H) {
        match host.active_popup() {
            Some(popup_id) => host.handle_popup_event(popup_id, *evt),
            None => host.log(LogLevel::Warn, "unexpected menu event, ignoring"),
        }
    }

    /// Processes mouse motion events (`TopWindow::processEvent(EvtMotion&)`).
    pub fn process_motion<H: TopWindowHost>(&mut self, evt: &EvtMotion, host: &mut H) {
        let rel_x = evt.x_pos - self.left;
        let rel_y = evt.y_pos - self.top;

        let new_hit = self.find_hit_control(rel_x, rel_y, host);
        self.set_last_hit(new_hit, host);

        if let Some(hit_id) = new_hit {
            let help = host.control_help_text(hit_id).to_owned();
            host.set_help_text(&help);
        }

        let active_control = self.capturing_control.or(new_hit);
        if let Some(ctrl_id) = active_control {
            host.handle_control_event(
                ctrl_id,
                EvtGeneric::Motion(EvtMotion {
                    x_pos: rel_x,
                    y_pos: rel_y,
                }),
            );
        }
    }

    /// Processes pointer leave events (`TopWindow::processEvent(EvtLeave&)`).
    pub fn process_leave<H: TopWindowHost>(&mut self, _evt: &EvtLeave, host: &mut H) {
        self.set_last_hit(None, host);
        if self.capturing_control.is_none() {
            host.hide_tooltip();
        }
    }

    /// Processes mouse button events (`TopWindow::processEvent(EvtMouse&)`).
    pub fn process_mouse<H: TopWindowHost>(&mut self, evt: &EvtMouse, host: &mut H) {
        let new_hit = self.find_hit_control(evt.x_pos, evt.y_pos, host);
        self.set_last_hit(new_hit, host);

        if evt.action == MouseAction::Down {
            host.raise_window(self.id);

            if self.focus_control != new_hit {
                if let Some(prev_focus) = self.focus_control.take() {
                    host.handle_control_event(
                        prev_focus,
                        EvtGeneric::Focus(EvtFocus { focus: false }),
                    );
                }

                if let Some(hit_id) = new_hit {
                    if host.is_control_focusable(hit_id) {
                        self.focus_control = Some(hit_id);
                        host.handle_control_event(
                            hit_id,
                            EvtGeneric::Focus(EvtFocus { focus: true }),
                        );
                    }
                }
            }
        }

        let active_control = self.capturing_control.or(new_hit);
        if let Some(ctrl_id) = active_control {
            host.handle_control_event(ctrl_id, EvtGeneric::Mouse(*evt));
        }
    }

    /// Processes keyboard events (`TopWindow::processEvent(EvtKey&)`).
    pub fn process_key<H: TopWindowHost>(&mut self, evt: &EvtKey, host: &mut H) {
        if let Some(focus_id) = self.focus_control {
            host.handle_control_event(focus_id, EvtGeneric::Key(*evt));
            return;
        }

        if evt.key_state == KeyState::Down {
            host.send_key(evt.mod_key);
        }
    }

    /// Processes mouse scroll wheel events (`TopWindow::processEvent(EvtScroll&)`).
    pub fn process_scroll<H: TopWindowHost>(&mut self, evt: &EvtScroll, host: &mut H) {
        self.raise(host);

        let new_hit = self.find_hit_control(evt.x_pos, evt.y_pos, host);
        self.set_last_hit(new_hit, host);

        let hit_control = self.capturing_control.or(new_hit);
        if let Some(ctrl_id) = hit_control.filter(|&id| host.is_control_scrollable(id)) {
            host.handle_control_event(ctrl_id, EvtGeneric::Scroll(*evt));
        } else {
            let base = match evt.direction {
                ScrollDirection::Up => KEY_MOUSEWHEELUP,
                ScrollDirection::Down => KEY_MOUSEWHEELDOWN,
            };
            host.send_key(base | evt.mod_mask);
        }
    }

    /// Processes drag-and-drop drop events (`TopWindow::processEvent(EvtDragDrop&)`).
    pub fn process_drag_drop<H: TopWindowHost>(&mut self, evt: &EvtDragDrop, host: &mut H) {
        let x_pos = evt.x_pos - self.left;
        let y_pos = evt.y_pos - self.top;

        let hit_control = self.find_hit_control(x_pos, y_pos, host);
        if let Some(ctrl_id) = hit_control.filter(|&id| host.control_type(id) == "tree") {
            host.handle_control_event(
                ctrl_id,
                EvtGeneric::DragDrop(EvtDragDrop {
                    x_pos,
                    y_pos,
                    files: evt.files.clone(),
                }),
            );
        } else {
            let mut is_subtitle = false;
            if evt.files.len() == 1 {
                is_subtitle = host.try_add_associated_subtitle(&evt.files[0]);
            }

            if !is_subtitle {
                for (idx, file) in evt.files.iter().enumerate() {
                    host.log(LogLevel::Debug, &format!("Dropped item: {file}"));
                    let play_on_drop = self.play_on_drop && idx == 0;
                    host.add_playlist_item(file, play_on_drop);
                }
            }
        }

        self.drag_control = None;
    }

    /// Processes drag-over hover events (`TopWindow::processEvent(EvtDragOver&)`).
    pub fn process_drag_over<H: TopWindowHost>(&mut self, evt: &EvtDragOver, host: &mut H) {
        let x_pos = evt.x_pos - self.left;
        let y_pos = evt.y_pos - self.top;

        let hit_control = self.find_hit_control(x_pos, y_pos, host);

        if let Some(prev_drag) = self.drag_control {
            if Some(prev_drag) != hit_control {
                host.handle_control_event(prev_drag, EvtGeneric::DragLeave(EvtDragLeave));
            }
        }

        self.drag_control = hit_control;

        if let Some(curr_drag) = self.drag_control {
            host.handle_control_event(
                curr_drag,
                EvtGeneric::DragOver(EvtDragOver { x_pos, y_pos }),
            );
        }
    }

    /// Processes drag-leave events (`TopWindow::processEvent(EvtDragLeave&)`).
    pub fn process_drag_leave<H: TopWindowHost>(&mut self, _evt: &EvtDragLeave, host: &mut H) {
        if let Some(curr_drag) = self.drag_control.take() {
            host.handle_control_event(curr_drag, EvtGeneric::DragLeave(EvtDragLeave));
        }
    }

    /// Forwards an arbitrary event directly to a control (`TopWindow::forwardEvent`).
    pub fn forward_event<H: TopWindowHost>(
        &self,
        evt: EvtGeneric,
        ctrl_id: ControlId,
        host: &mut H,
    ) {
        host.handle_control_event(ctrl_id, evt);
    }

    /// Copies a dirty rectangle from the active layout backing image to the OS window (`TopWindow::refresh`).
    pub fn refresh<H: TopWindowHost>(
        &self,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        host: &mut H,
    ) {
        if let Some(layout_id) = self.active_layout {
            host.copy_layout_image_to_window(
                layout_id,
                self.id,
                BlitRect {
                    src_left: left,
                    src_top: top,
                    width,
                    height,
                    dst_left: left,
                    dst_top: top,
                },
            );
        }
    }

    /// Switches the active layout for this window (`TopWindow::setActiveLayout`).
    pub fn set_active_layout<H: TopWindowHost>(&mut self, layout_id: LayoutId, host: &mut H) {
        let is_visible = self.visible;
        if let Some(prev_id) = self.active_layout {
            if is_visible {
                host.layout_on_hide(prev_id);
            }
            host.set_layout_active(prev_id, false);

            if host.layouts_tightly_coupled(layout_id, prev_id) {
                let (prev_w, prev_h) = host.layout_size(prev_id);
                host.resize_layout(layout_id, prev_w, prev_h);
            }
        }

        host.set_layout_window(layout_id, Some(self.id));
        self.active_layout = Some(layout_id);

        let (w, h) = host.layout_size(layout_id);
        self.resize(w, h, host);

        host.set_layout_active(layout_id, true);

        if is_visible {
            host.layout_on_show(layout_id);
        }
    }

    /// Returns the active layout ID or `VlcError::NoObj` if none is attached (`TopWindow::getActiveLayout`).
    pub fn get_active_layout(&self) -> VlcResult<LayoutId> {
        self.active_layout.ok_or(VlcError::NoObj)
    }

    /// Shows the window after notifying its active layout (`TopWindow::innerShow`).
    pub fn inner_show<H: TopWindowHost>(&mut self, host: &mut H) {
        if let Some(layout_id) = self.active_layout {
            host.layout_on_show(layout_id);
        }
        self.visible = true;
        host.os_window_show(self.id);
    }

    /// Hides the window after notifying its active layout (`TopWindow::innerHide`).
    pub fn inner_hide<H: TopWindowHost>(&mut self, host: &mut H) {
        if let Some(layout_id) = self.active_layout {
            host.layout_on_hide(layout_id);
        }
        self.visible = false;
        host.os_window_hide(self.id);
    }

    /// Updates the non-rectangular window shape mask from the active layout (`TopWindow::updateShape`).
    pub fn update_shape<H: TopWindowHost>(&self, host: &mut H) {
        if let Some(layout_id) = self.active_layout {
            host.apply_layout_mask_to_window(layout_id, self.id);
        }
    }

    /// Marks `ctrl_id` as capturing the mouse (`TopWindow::onControlCapture`).
    pub fn on_control_capture(&mut self, ctrl_id: ControlId) {
        self.capturing_control = Some(ctrl_id);
    }

    /// Releases mouse capture from `ctrl_id` (`TopWindow::onControlRelease`).
    pub fn on_control_release<H: TopWindowHost>(&mut self, ctrl_id: ControlId, host: &mut H) {
        if self.capturing_control == Some(ctrl_id) {
            self.capturing_control = None;
        } else {
            host.log(LogLevel::Debug, "control had not captured the mouse");
        }

        if let Some(last_hit) = self.last_hit_control {
            if last_hit != ctrl_id {
                host.handle_control_event(last_hit, EvtGeneric::Enter(EvtEnter));

                host.hide_tooltip();
                let tip_text = host.control_tooltip_text(last_hit).to_owned();
                if !tip_text.is_empty() {
                    host.set_tooltip_text(&tip_text);
                    host.show_tooltip();
                }
            }
        }
    }

    /// Updates or hides the tooltip when the currently hovered control updates its tooltip text (`TopWindow::onTooltipChange`).
    pub fn on_tooltip_change<H: TopWindowHost>(&self, ctrl_id: ControlId, host: &mut H) {
        if self.last_hit_control == Some(ctrl_id) {
            let tip_text = host.control_tooltip_text(ctrl_id).to_owned();
            if !tip_text.is_empty() {
                host.set_tooltip_text(&tip_text);
                host.show_tooltip();
            } else {
                host.hide_tooltip();
            }
        }
    }

    /// Finds the topmost visible control hit at `(x_pos, y_pos)` and dispatches enter/tooltip updates (`TopWindow::findHitControl`).
    pub fn find_hit_control<H: TopWindowHost>(
        &self,
        x_pos: i32,
        y_pos: i32,
        host: &mut H,
    ) -> Option<ControlId> {
        let layout_id = self.active_layout?;
        let controls = host.layout_controls(layout_id);

        let mut new_hit: Option<ControlId> = None;

        for layered in controls.iter().rev() {
            let ctrl_id = layered.control_id;
            if let Some(pos) = host.control_position(ctrl_id) {
                let x_rel = x_pos - pos.left;
                let y_rel = y_pos - pos.top;

                if host.is_control_visible(ctrl_id) && host.control_mouse_over(ctrl_id, x_rel, y_rel)
                {
                    new_hit = Some(ctrl_id);
                    break;
                }
            } else {
                host.log(LogLevel::Debug, "control at NULL position");
            }
        }

        if let Some(hit_id) = new_hit {
            if Some(hit_id) != self.last_hit_control
                && (self.capturing_control.is_none() || self.capturing_control == Some(hit_id))
            {
                host.handle_control_event(hit_id, EvtGeneric::Enter(EvtEnter));

                if self.capturing_control.is_none() {
                    host.hide_tooltip();
                    let tip_text = host.control_tooltip_text(hit_id).to_owned();
                    if !tip_text.is_empty() {
                        host.set_tooltip_text(&tip_text);
                        host.show_tooltip();
                    }
                }
            }
        }

        new_hit
    }

    /// Updates `last_hit_control` and sends `EvtLeave` to the previous hovered control if needed (`TopWindow::setLastHit`).
    pub fn set_last_hit<H: TopWindowHost>(
        &mut self,
        new_hit: Option<ControlId>,
        host: &mut H,
    ) {
        if let Some(last_id) = self.last_hit_control {
            if new_hit != Some(last_id)
                && (self.capturing_control.is_none() || self.capturing_control == Some(last_id))
            {
                host.handle_control_event(last_id, EvtGeneric::Leave(EvtLeave));
            }
        }

        self.last_hit_control = new_hit;
    }

    /// Handles OS/WM window destruction (`TopWindow::onDestroyed`).
    pub fn on_destroyed<H: TopWindowHost>(&mut self, host: &mut H) {
        self.visible = false;
        host.on_window_hidden();
    }
}

/// Concrete in-memory control state for pure-Rust skins2 execution and testing.
#[derive(Debug, Clone)]
pub struct ControlRecord {
    pub id: ControlId,
    pub ctrl_type: String,
    pub position: Option<Position>,
    pub visible: bool,
    pub focusable: bool,
    pub scrollable: bool,
    pub help_text: String,
    pub tooltip_text: String,
    pub received_events: Vec<EvtGeneric>,
}

impl ControlRecord {
    pub fn new(id: ControlId, ctrl_type: impl Into<String>, position: Option<Position>) -> Self {
        Self {
            id,
            ctrl_type: ctrl_type.into(),
            position,
            visible: true,
            focusable: false,
            scrollable: false,
            help_text: String::new(),
            tooltip_text: String::new(),
            received_events: Vec::new(),
        }
    }
}

/// Concrete in-memory layout state (`GenericLayout`) for pure-Rust skins2 execution and testing.
#[derive(Debug, Clone)]
pub struct LayoutRecord {
    pub id: LayoutId,
    pub original_width: i32,
    pub original_height: i32,
    pub width: i32,
    pub height: i32,
    pub active: bool,
    pub visible: bool,
    pub has_image: bool,
    pub window_id: Option<WindowId>,
    pub controls: Vec<LayeredControl>,
}

impl LayoutRecord {
    pub fn new(id: LayoutId, width: i32, height: i32) -> Self {
        Self {
            id,
            original_width: width,
            original_height: height,
            width,
            height,
            active: false,
            visible: false,
            has_image: true,
            window_id: None,
            controls: Vec::new(),
        }
    }

    pub fn add_control(&mut self, control_id: ControlId, layer: i32) {
        let insert_idx = self
            .controls
            .iter()
            .position(|c| layer < c.layer)
            .unwrap_or(self.controls.len());
        self.controls
            .insert(insert_idx, LayeredControl { control_id, layer });
    }
}

/// Recorded playlist item queued by drag-and-drop (`CmdAddItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QueuedMediaItem {
    pub path: String,
    pub play_on_drop: bool,
}

/// Self-contained in-memory `TopWindowHost` implementation modeling `WindowManager`,
/// `VarManager`, `Dialogs`, `GenericLayout`, `CtrlGeneric`, and player/playlist bridges.
#[derive(Debug, Default)]
pub struct SkinsHost {
    pub registered_windows: HashSet<WindowId>,
    pub maximized_vars: HashMap<WindowId, bool>,
    pub active_popup: Option<PopupId>,
    pub popup_events: Vec<(PopupId, EvtMenu)>,
    pub raised_windows: Vec<WindowId>,
    pub shown_windows: HashSet<WindowId>,
    pub resized_windows: Vec<(WindowId, i32, i32)>,
    pub tooltip_visible: bool,
    pub help_text: String,
    pub tooltip_text: String,
    pub window_hidden_notifications: usize,
    pub blits: Vec<(LayoutId, WindowId, BlitRect)>,
    pub masked_windows: Vec<(LayoutId, WindowId)>,
    pub layouts: HashMap<LayoutId, LayoutRecord>,
    pub controls: HashMap<ControlId, ControlRecord>,
    pub sent_keys: Vec<u32>,
    pub subtitle_extensions: HashSet<String>,
    pub attached_subtitles: Vec<(EsCategory, String)>,
    pub playlist_items: Vec<QueuedMediaItem>,
    pub logs: Vec<(LogLevel, String)>,
}

impl SkinsHost {
    pub fn new() -> Self {
        let mut host = Self::default();
        for ext in ["srt", "ass", "ssa", "vtt", "sub"] {
            host.subtitle_extensions.insert(ext.to_owned());
        }
        host
    }

    pub fn insert_layout(&mut self, layout: LayoutRecord) {
        self.layouts.insert(layout.id, layout);
    }

    pub fn insert_control(&mut self, control: ControlRecord) {
        self.controls.insert(control.id, control);
    }
}

impl TopWindowHost for SkinsHost {
    fn register_window(&mut self, window_id: WindowId) {
        self.registered_windows.insert(window_id);
    }

    fn unregister_window(&mut self, window_id: WindowId) {
        self.registered_windows.remove(&window_id);
    }

    fn register_maximized_var(&mut self, window_id: WindowId, initial: bool) {
        self.maximized_vars.insert(window_id, initial);
    }

    fn active_popup(&self) -> Option<PopupId> {
        self.active_popup
    }

    fn handle_popup_event(&mut self, popup_id: PopupId, evt: EvtMenu) {
        self.popup_events.push((popup_id, evt));
    }

    fn raise_window(&mut self, window_id: WindowId) {
        self.raised_windows.push(window_id);
    }

    fn show_tooltip(&mut self) {
        self.tooltip_visible = true;
    }

    fn hide_tooltip(&mut self) {
        self.tooltip_visible = false;
    }

    fn set_help_text(&mut self, text: &str) {
        self.help_text = text.to_owned();
    }

    fn set_tooltip_text(&mut self, text: &str) {
        self.tooltip_text = text.to_owned();
    }

    fn on_window_hidden(&mut self) {
        self.window_hidden_notifications += 1;
    }

    fn os_window_show(&mut self, window_id: WindowId) {
        self.shown_windows.insert(window_id);
    }

    fn os_window_hide(&mut self, window_id: WindowId) {
        self.shown_windows.remove(&window_id);
    }

    fn os_window_resize(&mut self, window_id: WindowId, width: i32, height: i32) {
        self.resized_windows.push((window_id, width, height));
    }

    fn layout_controls(&self, layout_id: LayoutId) -> Vec<LayeredControl> {
        self.layouts
            .get(&layout_id)
            .map(|l| l.controls.clone())
            .unwrap_or_default()
    }

    fn layout_size(&self, layout_id: LayoutId) -> (i32, i32) {
        self.layouts
            .get(&layout_id)
            .map(|l| (l.width, l.height))
            .unwrap_or((0, 0))
    }

    fn layouts_tightly_coupled(&self, new_layout: LayoutId, prev_layout: LayoutId) -> bool {
        match (self.layouts.get(&new_layout), self.layouts.get(&prev_layout)) {
            (Some(a), Some(b)) => {
                a.original_width == b.original_width && a.original_height == b.original_height
            }
            _ => false,
        }
    }

    fn resize_layout(&mut self, layout_id: LayoutId, width: i32, height: i32) {
        if let Some(layout) = self.layouts.get_mut(&layout_id) {
            layout.width = width;
            layout.height = height;
        }
    }

    fn set_layout_window(&mut self, layout_id: LayoutId, window_id: Option<WindowId>) {
        if let Some(layout) = self.layouts.get_mut(&layout_id) {
            layout.window_id = window_id;
        }
    }

    fn set_layout_active(&mut self, layout_id: LayoutId, active: bool) {
        if let Some(layout) = self.layouts.get_mut(&layout_id) {
            layout.active = active;
        }
    }

    fn layout_on_show(&mut self, layout_id: LayoutId) {
        if let Some(layout) = self.layouts.get_mut(&layout_id) {
            layout.visible = true;
        }
    }

    fn layout_on_hide(&mut self, layout_id: LayoutId) {
        if let Some(layout) = self.layouts.get_mut(&layout_id) {
            layout.visible = false;
        }
    }

    fn copy_layout_image_to_window(
        &mut self,
        layout_id: LayoutId,
        window_id: WindowId,
        rect: BlitRect,
    ) {
        if self
            .layouts
            .get(&layout_id)
            .is_some_and(|l| l.has_image)
        {
            self.blits.push((layout_id, window_id, rect));
        }
    }

    fn apply_layout_mask_to_window(&mut self, layout_id: LayoutId, window_id: WindowId) {
        if self
            .layouts
            .get(&layout_id)
            .is_some_and(|l| l.has_image)
        {
            self.masked_windows.push((layout_id, window_id));
        }
    }

    fn control_type(&self, ctrl_id: ControlId) -> &str {
        self.controls
            .get(&ctrl_id)
            .map(|c| c.ctrl_type.as_str())
            .unwrap_or("")
    }

    fn control_position(&self, ctrl_id: ControlId) -> Option<Position> {
        self.controls.get(&ctrl_id).and_then(|c| c.position)
    }

    fn is_control_visible(&self, ctrl_id: ControlId) -> bool {
        self.controls.get(&ctrl_id).is_some_and(|c| c.visible)
    }

    fn control_mouse_over(&self, ctrl_id: ControlId, x_rel: i32, y_rel: i32) -> bool {
        self.controls
            .get(&ctrl_id)
            .and_then(|c| c.position)
            .is_some_and(|pos| pos.contains_rel(x_rel, y_rel))
    }

    fn is_control_focusable(&self, ctrl_id: ControlId) -> bool {
        self.controls.get(&ctrl_id).is_some_and(|c| c.focusable)
    }

    fn is_control_scrollable(&self, ctrl_id: ControlId) -> bool {
        self.controls.get(&ctrl_id).is_some_and(|c| c.scrollable)
    }

    fn control_help_text(&self, ctrl_id: ControlId) -> &str {
        self.controls
            .get(&ctrl_id)
            .map(|c| c.help_text.as_str())
            .unwrap_or("")
    }

    fn control_tooltip_text(&self, ctrl_id: ControlId) -> &str {
        self.controls
            .get(&ctrl_id)
            .map(|c| c.tooltip_text.as_str())
            .unwrap_or("")
    }

    fn handle_control_event(&mut self, ctrl_id: ControlId, evt: EvtGeneric) {
        if let Some(ctrl) = self.controls.get_mut(&ctrl_id) {
            ctrl.received_events.push(evt);
        }
    }

    fn send_key(&mut self, mod_key: u32) {
        self.sent_keys.push(mod_key);
    }

    fn try_add_associated_subtitle(&mut self, path: &str) -> bool {
        let ext = path
            .rsplit('.')
            .next()
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if !path.contains('.') || !self.subtitle_extensions.contains(&ext) {
            return false;
        }
        self.attached_subtitles
            .push((EsCategory::Spu, path.to_owned()));
        true
    }

    fn add_playlist_item(&mut self, path: &str, play_on_drop: bool) {
        self.playlist_items.push(QueuedMediaItem {
            path: path.to_owned(),
            play_on_drop,
        });
    }

    fn log(&mut self, level: LogLevel, msg: &str) {
        self.logs.push((level, msg.to_owned()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_window_with_layout() -> (TopWindow, SkinsHost) {
        let mut host = SkinsHost::new();
        let mut layout = LayoutRecord::new(1, 400, 300);

        let mut bg = ControlRecord::new(10, "image", Some(Position::new(0, 0, 400, 300)));
        bg.help_text = "Background".to_owned();

        let mut btn = ControlRecord::new(11, "button", Some(Position::new(50, 40, 100, 30)));
        btn.focusable = true;
        btn.help_text = "Play button".to_owned();
        btn.tooltip_text = "Play".to_owned();

        let null_pos = ControlRecord::new(12, "text", None);

        layout.add_control(10, 0);
        layout.add_control(11, 1);
        layout.add_control(12, 2);

        host.insert_control(bg);
        host.insert_control(btn);
        host.insert_control(null_pos);
        host.insert_layout(layout);

        let mut win = TopWindow::new(1, 100, 200, true, true, true, WindowType::TopWindow, &mut host);
        win.set_active_layout(1, &mut host);
        (win, host)
    }

    #[test]
    fn hit_testing_motion_tooltip_and_leave() {
        let (mut win, mut host) = setup_window_with_layout();

        // Screen coords (160, 250) -> window-relative (60, 50) -> hits button 11 (layer 1)
        win.process_motion(
            &EvtMotion {
                x_pos: 160,
                y_pos: 250,
            },
            &mut host,
        );

        assert_eq!(win.last_hit_control(), Some(11));
        assert_eq!(host.help_text, "Play button");
        assert_eq!(host.tooltip_text, "Play");
        assert!(host.tooltip_visible);
        assert!(host.logs.iter().any(|(lvl, m)| *lvl == LogLevel::Debug && m == "control at NULL position"));

        let btn_events = &host.controls[&11].received_events;
        assert_eq!(
            btn_events,
            &vec![
                EvtGeneric::Enter(EvtEnter),
                EvtGeneric::Motion(EvtMotion {
                    x_pos: 60,
                    y_pos: 50
                }),
            ]
        );

        // Leaving window sends Leave to control 11 and hides tooltip
        win.process_leave(&EvtLeave, &mut host);
        assert_eq!(win.last_hit_control(), None);
        assert!(!host.tooltip_visible);
        assert_eq!(
            host.controls[&11].received_events.last(),
            Some(&EvtGeneric::Leave(EvtLeave))
        );
    }

    #[test]
    fn mouse_focus_capture_and_release() {
        let (mut win, mut host) = setup_window_with_layout();

        // Click on focusable button 11
        win.process_mouse(
            &EvtMouse {
                x_pos: 60,
                y_pos: 50,
                button: 1,
                action: MouseAction::Down,
                mod_mask: 0,
            },
            &mut host,
        );
        assert_eq!(host.raised_windows, vec![1]);
        assert_eq!(win.focus_control(), Some(11));
        assert!(host.controls[&11]
            .received_events
            .contains(&EvtGeneric::Focus(EvtFocus { focus: true })));

        // Control 10 captures mouse; motion over button 11 goes to capturing control 10
        win.on_control_capture(10);
        win.process_motion(
            &EvtMotion {
                x_pos: 160,
                y_pos: 250,
            },
            &mut host,
        );
        assert_eq!(win.last_hit_control(), Some(11));
        assert_eq!(
            host.controls[&10].received_events.last(),
            Some(&EvtGeneric::Motion(EvtMotion {
                x_pos: 60,
                y_pos: 50
            }))
        );

        // Releasing capture from 10 sends Enter to hovered control 11 and shows tooltip
        win.on_control_release(10, &mut host);
        assert_eq!(win.capturing_control(), None);
        assert!(host.tooltip_visible);
        assert_eq!(host.tooltip_text, "Play");
        assert_eq!(
            host.controls[&11].received_events.last(),
            Some(&EvtGeneric::Enter(EvtEnter))
        );
    }

    #[test]
    fn key_and_scroll_routing() {
        let (mut win, mut host) = setup_window_with_layout();

        // No focus control -> key down forwarded to dialogs
        win.process_key(
            &EvtKey {
                mod_key: b'p' as u32,
                key_state: KeyState::Down,
            },
            &mut host,
        );
        assert_eq!(host.sent_keys, vec![b'p' as u32]);

        // Focus button 11 -> key forwarded to control instead of dialogs
        win.process_mouse(
            &EvtMouse {
                x_pos: 60,
                y_pos: 50,
                button: 1,
                action: MouseAction::Down,
                mod_mask: 0,
            },
            &mut host,
        );
        win.process_key(
            &EvtKey {
                mod_key: b'x' as u32,
                key_state: KeyState::Down,
            },
            &mut host,
        );
        assert_eq!(host.sent_keys, vec![b'p' as u32]);
        assert_eq!(
            host.controls[&11].received_events.last(),
            Some(&EvtGeneric::Key(EvtKey {
                mod_key: b'x' as u32,
                key_state: KeyState::Down
            }))
        );

        // Non-scrollable control -> wheel up/down ORed with mod_mask sent to dialogs
        win.process_scroll(
            &EvtScroll {
                x_pos: 60,
                y_pos: 50,
                direction: ScrollDirection::Up,
                mod_mask: KEY_MODIFIER_CTRL,
            },
            &mut host,
        );
        assert_eq!(
            host.sent_keys,
            vec![b'p' as u32, KEY_MOUSEWHEELUP | KEY_MODIFIER_CTRL]
        );

        // Make button 11 scrollable -> wheel event handled by control
        host.controls.get_mut(&11).expect("ctrl 11").scrollable = true;
        win.process_scroll(
            &EvtScroll {
                x_pos: 60,
                y_pos: 50,
                direction: ScrollDirection::Down,
                mod_mask: 0,
            },
            &mut host,
        );
        assert_eq!(host.sent_keys.len(), 2);
        assert_eq!(
            host.controls[&11].received_events.last(),
            Some(&EvtGeneric::Scroll(EvtScroll {
                x_pos: 60,
                y_pos: 50,
                direction: ScrollDirection::Down,
                mod_mask: 0
            }))
        );
    }

    #[test]
    fn drag_and_drop_subtitle_playlist_and_tree() {
        let (mut win, mut host) = setup_window_with_layout();

        let mut tree = ControlRecord::new(13, "tree", Some(Position::new(200, 100, 150, 150)));
        tree.visible = true;
        host.insert_control(tree);
        host.layouts.get_mut(&1).expect("layout 1").add_control(13, 3);

        // Drag over tree then leave
        win.process_drag_over(
            &EvtDragOver {
                x_pos: 310,
                y_pos: 310,
            },
            &mut host,
        );
        assert_eq!(win.drag_control(), Some(13));
        win.process_drag_leave(&EvtDragLeave, &mut host);
        assert_eq!(win.drag_control(), None);

        // Drop onto tree -> forwarded to tree control with window-relative coords
        win.process_drag_drop(
            &EvtDragDrop {
                x_pos: 310,
                y_pos: 310,
                files: vec!["track1.flac".to_owned()],
            },
            &mut host,
        );
        assert_eq!(
            host.controls[&13].received_events.last(),
            Some(&EvtGeneric::DragDrop(EvtDragDrop {
                x_pos: 210,
                y_pos: 110,
                files: vec!["track1.flac".to_owned()],
            }))
        );

        // Single subtitle dropped on non-tree -> attached as SPU, not queued
        win.process_drag_drop(
            &EvtDragDrop {
                x_pos: 110,
                y_pos: 210,
                files: vec!["movie.srt".to_owned()],
            },
            &mut host,
        );
        assert_eq!(
            host.attached_subtitles,
            vec![(EsCategory::Spu, "movie.srt".to_owned())]
        );
        assert!(host.playlist_items.is_empty());

        // Multiple media items -> play_on_drop true only for the first
        win.process_drag_drop(
            &EvtDragDrop {
                x_pos: 110,
                y_pos: 210,
                files: vec!["a.mkv".to_owned(), "b.mkv".to_owned()],
            },
            &mut host,
        );
        assert_eq!(
            host.playlist_items,
            vec![
                QueuedMediaItem {
                    path: "a.mkv".to_owned(),
                    play_on_drop: true,
                },
                QueuedMediaItem {
                    path: "b.mkv".to_owned(),
                    play_on_drop: false,
                },
            ]
        );
    }

    #[test]
    fn layout_coupling_visibility_refresh_menu_and_destroy() {
        let (mut win, mut host) = setup_window_with_layout();
        win.inner_show(&mut host);
        assert!(win.is_visible());
        assert!(host.layouts[&1].visible);
        assert!(host.shown_windows.contains(&1));

        // Resize active layout 1, then switch to tightly coupled layout 2 (same original 400x300)
        host.resize_layout(1, 640, 480);
        let layout2 = LayoutRecord::new(2, 400, 300);
        host.insert_layout(layout2);

        win.set_active_layout(2, &mut host);
        assert_eq!(win.get_active_layout(), Ok(2));
        assert!(!host.layouts[&1].active);
        assert!(!host.layouts[&1].visible);
        assert!(host.layouts[&2].active);
        assert!(host.layouts[&2].visible);
        assert_eq!(host.layout_size(2), (640, 480));
        assert_eq!(win.width(), 640);
        assert_eq!(win.height(), 480);

        // Refresh, update shape, menu warning without popup, and destroy
        win.refresh(10, 20, 100, 50, &mut host);
        assert_eq!(host.blits.len(), 1);
        win.update_shape(&mut host);
        assert_eq!(host.masked_windows, vec![(2, 1)]);

        win.process_menu(&EvtMenu { item_id: 7 }, &mut host);
        assert!(host
            .logs
            .iter()
            .any(|(lvl, m)| *lvl == LogLevel::Warn && m == "unexpected menu event, ignoring"));

        win.on_destroyed(&mut host);
        assert!(!win.is_visible());
        assert_eq!(host.window_hidden_notifications, 1);

        win.destroy(&mut host);
        assert!(!host.registered_windows.contains(&1));
    }
}
