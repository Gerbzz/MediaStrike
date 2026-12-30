//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/top_window.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/top_window.hpp` (companion implementation in `top_window.cpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Provides `TopWindow` (and `TopWindowPtr` / `CountedPtr`), handling top-level
//! skinned window state, layout switching, mouse capture, focus tracking,
//! drag-and-drop routing, tooltip updates, and OS event dispatch.

use std::cell::RefCell;
use std::rc::Rc;

use crate::prelude::*;

/// VLC hotkey code for mouse wheel up (`KEY_MOUSEWHEELUP`).
pub const KEY_MOUSEWHEELUP: i32 = 0x00F0_0000;

/// VLC hotkey code for mouse wheel down (`KEY_MOUSEWHEELDOWN`).
pub const KEY_MOUSEWHEELDOWN: i32 = 0x00F1_0000;

/// Reference-counted smart pointer mirroring `CountedPtr<T>` from `utils/pointer.hpp`.
pub type CountedPtr<T> = Rc<RefCell<T>>;

/// Reference-counted handle to a [`TopWindow`] (`typedef CountedPtr<TopWindow> TopWindowPtr`).
pub type TopWindowPtr = CountedPtr<TopWindow>;

/// Unique identifier for a control within a layout (`CtrlGeneric*`).
pub type ControlId = usize;

/// Unique identifier for a layout (`GenericLayout*`).
pub type LayoutId = usize;

/// Unique identifier for a window registered in the window manager.
pub type WindowId = usize;

/// Window kind mirroring `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Boolean skin variable mirroring `VarBool` / `VarBoolImpl`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VarBool {
    value: bool,
}

impl VarBool {
    /// Creates a new boolean skin variable with the given initial state.
    pub const fn new(value: bool) -> Self {
        Self { value }
    }

    /// Reads the current boolean value.
    pub const fn get(&self) -> bool {
        self.value
    }

    /// Updates the boolean value.
    pub fn set(&mut self, value: bool) {
        self.value = value;
    }

    /// Converts the variable state into a [`VlcValue`].
    pub const fn to_vlc_value(&self) -> VlcValue {
        VlcValue::Bool(self.value)
    }
}

/// Rectangular region used for window refresh invalidation and bounds.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    /// Creates a new rectangle.
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }
}

/// Mouse button action mirroring `EvtMouse::ActionType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MouseAction {
    Down,
    Up,
    DblClick,
}

/// Key state mirroring `EvtKey::ActionType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KeyState {
    Down,
    Up,
}

/// Scroll direction mirroring `EvtScroll::Direction_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ScrollDirection {
    Up,
    Down,
}

/// Focus change event (`EvtFocus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EvtFocus {
    pub focus: bool,
}

/// Popup menu event (`EvtMenu`).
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

/// Mouse button event (`EvtMouse`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EvtMouse {
    pub x_pos: i32,
    pub y_pos: i32,
    pub button: i32,
    pub action: MouseAction,
    pub mod_flags: i32,
}

/// Mouse leave event (`EvtLeave`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EvtLeave;

/// Mouse enter event (`EvtEnter`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EvtEnter;

/// Keyboard event (`EvtKey`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EvtKey {
    pub key: i32,
    pub mod_flags: i32,
    pub state: KeyState,
}

impl EvtKey {
    /// Returns the combined key and modifier bitmask (`getModKey()`).
    pub const fn mod_key(&self) -> i32 {
        self.key | self.mod_flags
    }
}

/// Mouse wheel scroll event (`EvtScroll`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EvtScroll {
    pub x_pos: i32,
    pub y_pos: i32,
    pub direction: ScrollDirection,
    pub mod_flags: i32,
}

/// Drag-and-drop commit event (`EvtDragDrop`).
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

/// Polymorphic skin event mirroring `EvtGeneric` subclasses.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum EvtGeneric {
    Focus(EvtFocus),
    Menu(EvtMenu),
    Motion(EvtMotion),
    Mouse(EvtMouse),
    Leave(EvtLeave),
    Enter(EvtEnter),
    Key(EvtKey),
    Scroll(EvtScroll),
    DragDrop(EvtDragDrop),
    DragOver(EvtDragOver),
    DragLeave(EvtDragLeave),
}

/// Representation of a layered skin control (`CtrlGeneric`) within a layout.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ControlDescriptor {
    pub id: ControlId,
    pub control_type: String,
    pub bounds: Option<Rect>,
    pub visible: bool,
    pub focusable: bool,
    pub scrollable: bool,
    pub help_text: String,
    pub tooltip_text: String,
    pub received_events: Vec<EvtGeneric>,
}

impl ControlDescriptor {
    /// Creates a new visible control at the given rectangle.
    pub fn new(id: ControlId, control_type: impl Into<String>, bounds: Rect) -> Self {
        Self {
            id,
            control_type: control_type.into(),
            bounds: Some(bounds),
            visible: true,
            focusable: false,
            scrollable: false,
            help_text: String::new(),
            tooltip_text: String::new(),
            received_events: Vec::new(),
        }
    }

    /// Checks whether a control-relative `(x_rel, y_rel)` point hits this control.
    pub fn mouse_over(&self, x_rel: i32, y_rel: i32) -> bool {
        match self.bounds {
            Some(r) => x_rel >= 0 && y_rel >= 0 && x_rel < r.width && y_rel < r.height,
            None => false,
        }
    }

    /// Dispatches an event to this control (`handleEvent`).
    pub fn handle_event(&mut self, evt: EvtGeneric) {
        self.received_events.push(evt);
    }
}

/// Representation of a window layout (`GenericLayout`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LayoutDescriptor {
    pub id: LayoutId,
    pub width: i32,
    pub height: i32,
    pub original_width: i32,
    pub original_height: i32,
    pub active: VarBool,
    pub shown: bool,
    pub has_image_mask: bool,
    pub window_id: Option<WindowId>,
    pub controls: Vec<ControlDescriptor>,
}

impl LayoutDescriptor {
    /// Creates a new layout with identical current and original dimensions.
    pub fn new(id: LayoutId, width: i32, height: i32) -> Self {
        Self {
            id,
            width,
            height,
            original_width: width,
            original_height: height,
            active: VarBool::new(false),
            shown: false,
            has_image_mask: true,
            window_id: None,
            controls: Vec::new(),
        }
    }

    /// Checks whether this layout shares the same original size as `other`
    /// (`isTightlyCoupledWith`).
    pub const fn is_tightly_coupled_with(&self, other: &Self) -> bool {
        self.original_width == other.original_width
            && self.original_height == other.original_height
    }

    /// Resizes the layout dimensions.
    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }

    /// Notifies the layout that it is being shown (`onShow`).
    pub fn on_show(&mut self) {
        self.shown = true;
    }

    /// Notifies the layout that it is being hidden (`onHide`).
    pub fn on_hide(&mut self) {
        self.shown = false;
    }
}

/// Coordinator interface mirroring `WindowManager` and VLC playlist/dialog hooks
/// called by `TopWindow`.
pub trait WindowManagerSink {
    fn register_window(&mut self, window_id: WindowId);
    fn unregister_window(&mut self, window_id: WindowId);
    fn raise(&mut self, window_id: WindowId);
    fn show_tooltip(&mut self);
    fn hide_tooltip(&mut self);
    fn on_window_hidden(&mut self);
    fn has_active_popup(&self) -> bool;
    fn handle_popup_menu_event(&mut self, evt: &EvtMenu);
    fn set_help_text(&mut self, text: &str);
    fn set_tooltip_text(&mut self, text: &str);
    fn send_key(&mut self, mod_key: i32);
    fn try_add_associated_subtitle(&mut self, path: &str) -> bool;
    fn add_playlist_item(&mut self, path: &str, play_on_drop: bool);
}

/// Default in-memory `WindowManager` implementation for standalone and test use.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DefaultWindowManager {
    pub registered_windows: Vec<WindowId>,
    pub raised_windows: Vec<WindowId>,
    pub active_popup: bool,
    pub popup_menu_events: Vec<EvtMenu>,
    pub tooltip_visible: bool,
    pub tooltip_text: String,
    pub help_text: String,
    pub hidden_notifications: u32,
    pub sent_hotkeys: Vec<i32>,
    pub subtitle_extensions: Vec<String>,
    pub added_subtitles: Vec<String>,
    pub added_playlist_items: Vec<(String, bool)>,
}

impl DefaultWindowManager {
    /// Creates a new `DefaultWindowManager` with standard subtitle extensions.
    pub fn new() -> Self {
        Self {
            subtitle_extensions: vec!["srt".to_string(), "ass".to_string(), "vtt".to_string()],
            ..Self::default()
        }
    }
}

impl WindowManagerSink for DefaultWindowManager {
    fn register_window(&mut self, window_id: WindowId) {
        if !self.registered_windows.contains(&window_id) {
            self.registered_windows.push(window_id);
        }
    }

    fn unregister_window(&mut self, window_id: WindowId) {
        self.registered_windows.retain(|&id| id != window_id);
    }

    fn raise(&mut self, window_id: WindowId) {
        self.raised_windows.push(window_id);
    }

    fn show_tooltip(&mut self) {
        self.tooltip_visible = true;
    }

    fn hide_tooltip(&mut self) {
        self.tooltip_visible = false;
    }

    fn on_window_hidden(&mut self) {
        self.hidden_notifications = self.hidden_notifications.saturating_add(1);
    }

    fn has_active_popup(&self) -> bool {
        self.active_popup
    }

    fn handle_popup_menu_event(&mut self, evt: &EvtMenu) {
        self.popup_menu_events.push(*evt);
    }

    fn set_help_text(&mut self, text: &str) {
        self.help_text.clear();
        self.help_text.push_str(text);
    }

    fn set_tooltip_text(&mut self, text: &str) {
        self.tooltip_text.clear();
        self.tooltip_text.push_str(text);
    }

    fn send_key(&mut self, mod_key: i32) {
        self.sent_hotkeys.push(mod_key);
    }

    fn try_add_associated_subtitle(&mut self, path: &str) -> bool {
        let is_sub = path
            .rsplit('.')
            .next()
            .map(|ext| {
                self.subtitle_extensions
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(ext))
            })
            .unwrap_or(false);
        if is_sub {
            self.added_subtitles.push(path.to_string());
        }
        is_sub
    }

    fn add_playlist_item(&mut self, path: &str, play_on_drop: bool) {
        self.added_playlist_items
            .push((path.to_string(), play_on_drop));
    }
}

/// Top-level skinned window (`TopWindow` inheriting `GenericWindow`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TopWindow {
    // GenericWindow base state
    id: WindowId,
    window_type: WindowType,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    drag_drop: bool,
    var_visible: VarBool,
    inner_shown: bool,
    shape_updates: u32,
    dirty_rects: Vec<Rect>,

    // TopWindow state
    initial_visibility: bool,
    play_on_drop: bool,
    active_layout: Option<LayoutDescriptor>,
    last_hit_control: Option<ControlId>,
    capturing_control: Option<ControlId>,
    focus_control: Option<ControlId>,
    drag_control: Option<ControlId>,
    var_maximized: VarBool,
}

impl TopWindow {
    /// Constructs a new `TopWindow` and registers it with `window_manager`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: WindowId,
        x_pos: i32,
        y_pos: i32,
        window_manager: &mut dyn WindowManagerSink,
        drag_drop: bool,
        play_on_drop: bool,
        visible: bool,
        window_type: WindowType,
    ) -> Self {
        window_manager.register_window(id);
        Self {
            id,
            window_type,
            left: x_pos,
            top: y_pos,
            width: 0,
            height: 0,
            drag_drop,
            var_visible: VarBool::new(false),
            inner_shown: false,
            shape_updates: 0,
            dirty_rects: Vec::new(),
            initial_visibility: visible,
            play_on_drop,
            active_layout: None,
            last_hit_control: None,
            capturing_control: None,
            focus_control: None,
            drag_control: None,
            var_maximized: VarBool::new(false),
        }
    }

    /// Wraps a `TopWindow` in a reference-counted [`TopWindowPtr`].
    pub fn into_ptr(self) -> TopWindowPtr {
        Rc::new(RefCell::new(self))
    }

    /// Unregisters this window from `window_manager` (mirroring `~TopWindow()`).
    pub fn unregister(&self, window_manager: &mut dyn WindowManagerSink) {
        window_manager.unregister_window(self.id);
    }

    /// Returns the window identifier.
    pub const fn id(&self) -> WindowId {
        self.id
    }

    /// Returns the window type (`GenericWindow::getType()`).
    pub const fn window_type(&self) -> WindowType {
        self.window_type
    }

    /// Returns whether drag-and-drop was enabled on construction.
    pub const fn drag_drop_enabled(&self) -> bool {
        self.drag_drop
    }

    /// Returns the X coordinate (`getLeft()`).
    pub const fn left(&self) -> i32 {
        self.left
    }

    /// Returns the Y coordinate (`getTop()`).
    pub const fn top(&self) -> i32 {
        self.top
    }

    /// Returns the window width (`getWidth()`).
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns the window height (`getHeight()`).
    pub const fn height(&self) -> i32 {
        self.height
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

    /// Returns the visibility variable (`getVisibleVar()`).
    pub const fn get_visible_var(&self) -> &VarBool {
        &self.var_visible
    }

    /// Returns a mutable reference to the visibility variable.
    pub fn get_visible_var_mut(&mut self) -> &mut VarBool {
        &mut self.var_visible
    }

    /// Returns the maximized variable (`getMaximizedVar()`).
    pub const fn get_maximized_var(&self) -> &VarBool {
        &self.var_maximized
    }

    /// Returns a mutable reference to the maximized variable.
    pub fn get_maximized_var_mut(&mut self) -> &mut VarBool {
        &mut self.var_maximized
    }

    /// Returns the initial visibility status (`getInitialVisibility()`).
    pub const fn get_initial_visibility(&self) -> bool {
        self.initial_visibility
    }

    /// Returns whether the window is currently shown internally.
    pub const fn is_inner_shown(&self) -> bool {
        self.inner_shown
    }

    /// Returns the number of shape updates applied via [`Self::update_shape`].
    pub const fn shape_updates(&self) -> u32 {
        self.shape_updates
    }

    /// Returns the dirty rectangles recorded by [`Self::refresh`].
    pub fn dirty_rects(&self) -> &[Rect] {
        &self.dirty_rects
    }

    /// Clears recorded dirty rectangles after compositing.
    pub fn clear_dirty_rects(&mut self) {
        self.dirty_rects.clear();
    }

    /// Processes any [`EvtGeneric`] variant.
    pub fn process_event(
        &mut self,
        evt: &EvtGeneric,
        window_manager: &mut dyn WindowManagerSink,
    ) -> VlcResult<()> {
        match evt {
            EvtGeneric::Focus(e) => {
                self.process_focus(e);
                Ok(())
            }
            EvtGeneric::Menu(e) => self.process_menu(e, window_manager),
            EvtGeneric::Motion(e) => {
                self.process_motion(e, window_manager);
                Ok(())
            }
            EvtGeneric::Mouse(e) => {
                self.process_mouse(e, window_manager);
                Ok(())
            }
            EvtGeneric::Leave(e) => {
                self.process_leave(e, window_manager);
                Ok(())
            }
            EvtGeneric::Enter(_) => Ok(()),
            EvtGeneric::Key(e) => {
                self.process_key(e, window_manager);
                Ok(())
            }
            EvtGeneric::Scroll(e) => {
                self.process_scroll(e, window_manager);
                Ok(())
            }
            EvtGeneric::DragDrop(e) => {
                self.process_drag_drop(e, window_manager);
                Ok(())
            }
            EvtGeneric::DragOver(e) => {
                self.process_drag_over(e);
                Ok(())
            }
            EvtGeneric::DragLeave(e) => {
                self.process_drag_leave(e);
                Ok(())
            }
        }
    }

    /// Processes focus events (`processEvent(EvtFocus&)`).
    pub fn process_focus(&mut self, _evt: &EvtFocus) {
        // Upstream TopWindow::processEvent(EvtFocus&) is an intentional no-op.
    }

    /// Processes popup menu events (`processEvent(EvtMenu&)`).
    pub fn process_menu(
        &mut self,
        evt: &EvtMenu,
        window_manager: &mut dyn WindowManagerSink,
    ) -> VlcResult<()> {
        if !window_manager.has_active_popup() {
            return Err(VlcError::NoObj);
        }
        window_manager.handle_popup_menu_event(evt);
        Ok(())
    }

    /// Processes pointer motion events (`processEvent(EvtMotion&)`).
    pub fn process_motion(
        &mut self,
        evt: &EvtMotion,
        window_manager: &mut dyn WindowManagerSink,
    ) {
        let rel_x = evt.x_pos - self.left;
        let rel_y = evt.y_pos - self.top;

        let new_hit = self.find_hit_control(rel_x, rel_y, window_manager);
        self.set_last_hit(new_hit);

        if let Some(hit_id) = new_hit {
            if let Some(help) = self
                .find_control(hit_id)
                .map(|ctrl| ctrl.help_text.clone())
            {
                window_manager.set_help_text(&help);
            }
        }

        if let Some(active_id) = self.capturing_control.or(new_hit) {
            self.dispatch_to_control(
                active_id,
                EvtGeneric::Motion(EvtMotion {
                    x_pos: rel_x,
                    y_pos: rel_y,
                }),
            );
        }
    }

    /// Processes mouse button events (`processEvent(EvtMouse&)`).
    pub fn process_mouse(
        &mut self,
        evt: &EvtMouse,
        window_manager: &mut dyn WindowManagerSink,
    ) {
        let new_hit = self.find_hit_control(evt.x_pos, evt.y_pos, window_manager);
        self.set_last_hit(new_hit);

        if evt.action == MouseAction::Down {
            window_manager.raise(self.id);

            if self.focus_control != new_hit {
                if let Some(prev_focus) = self.focus_control.take() {
                    self.dispatch_to_control(
                        prev_focus,
                        EvtGeneric::Focus(EvtFocus { focus: false }),
                    );
                }

                if let Some(hit_id) = new_hit {
                    let focusable = self
                        .find_control(hit_id)
                        .is_some_and(|ctrl| ctrl.focusable);
                    if focusable {
                        self.focus_control = Some(hit_id);
                        self.dispatch_to_control(
                            hit_id,
                            EvtGeneric::Focus(EvtFocus { focus: true }),
                        );
                    }
                }
            }
        }

        if let Some(active_id) = self.capturing_control.or(new_hit) {
            self.dispatch_to_control(active_id, EvtGeneric::Mouse(*evt));
        }
    }

    /// Processes pointer leave events (`processEvent(EvtLeave&)`).
    pub fn process_leave(
        &mut self,
        _evt: &EvtLeave,
        window_manager: &mut dyn WindowManagerSink,
    ) {
        self.set_last_hit(None);
        if self.capturing_control.is_none() {
            window_manager.hide_tooltip();
        }
    }

    /// Processes keyboard events (`processEvent(EvtKey&)`).
    pub fn process_key(&mut self, evt: &EvtKey, window_manager: &mut dyn WindowManagerSink) {
        if let Some(focus_id) = self.focus_control {
            self.dispatch_to_control(focus_id, EvtGeneric::Key(*evt));
            return;
        }

        if evt.state == KeyState::Down {
            window_manager.send_key(evt.mod_key());
        }
    }

    /// Processes scroll wheel events (`processEvent(EvtScroll&)`).
    pub fn process_scroll(
        &mut self,
        evt: &EvtScroll,
        window_manager: &mut dyn WindowManagerSink,
    ) {
        window_manager.raise(self.id);

        let new_hit = self.find_hit_control(evt.x_pos, evt.y_pos, window_manager);
        self.set_last_hit(new_hit);

        let hit_control = self.capturing_control.or(new_hit);
        let scrollable = hit_control
            .and_then(|id| self.find_control(id))
            .is_some_and(|ctrl| ctrl.scrollable);

        if scrollable {
            if let Some(ctrl_id) = hit_control {
                self.dispatch_to_control(ctrl_id, EvtGeneric::Scroll(*evt));
            }
        } else {
            let wheel_key = match evt.direction {
                ScrollDirection::Up => KEY_MOUSEWHEELUP,
                ScrollDirection::Down => KEY_MOUSEWHEELDOWN,
            };
            window_manager.send_key(wheel_key | evt.mod_flags);
        }
    }

    /// Processes drag-and-drop commit events (`processEvent(EvtDragDrop&)`).
    pub fn process_drag_drop(
        &mut self,
        evt: &EvtDragDrop,
        window_manager: &mut dyn WindowManagerSink,
    ) {
        let rel_x = evt.x_pos - self.left;
        let rel_y = evt.y_pos - self.top;

        let hit_control = self.find_hit_control(rel_x, rel_y, window_manager);
        let is_tree = hit_control
            .and_then(|id| self.find_control(id))
            .is_some_and(|ctrl| ctrl.control_type == "tree");

        if is_tree {
            if let Some(ctrl_id) = hit_control {
                self.dispatch_to_control(
                    ctrl_id,
                    EvtGeneric::DragDrop(EvtDragDrop {
                        x_pos: rel_x,
                        y_pos: rel_y,
                        files: evt.files.clone(),
                    }),
                );
            }
        } else {
            let mut is_subtitle = false;
            if evt.files.len() == 1 {
                is_subtitle = window_manager.try_add_associated_subtitle(&evt.files[0]);
            }
            if !is_subtitle {
                for (idx, file) in evt.files.iter().enumerate() {
                    let play_now = self.play_on_drop && idx == 0;
                    window_manager.add_playlist_item(file, play_now);
                }
            }
        }

        self.drag_control = None;
    }

    /// Processes drag-over hover events (`processEvent(EvtDragOver&)`).
    pub fn process_drag_over(&mut self, evt: &EvtDragOver) {
        let rel_x = evt.x_pos - self.left;
        let rel_y = evt.y_pos - self.top;

        let hit_control = self.find_hit_control_geometry_only(rel_x, rel_y);

        if let Some(prev_drag) = self.drag_control {
            if Some(prev_drag) != hit_control {
                self.dispatch_to_control(prev_drag, EvtGeneric::DragLeave(EvtDragLeave));
            }
        }

        self.drag_control = hit_control;

        if let Some(cur_drag) = self.drag_control {
            self.dispatch_to_control(
                cur_drag,
                EvtGeneric::DragOver(EvtDragOver {
                    x_pos: rel_x,
                    y_pos: rel_y,
                }),
            );
        }
    }

    /// Processes drag-leave events (`processEvent(EvtDragLeave&)`).
    pub fn process_drag_leave(&mut self, _evt: &EvtDragLeave) {
        if let Some(drag_id) = self.drag_control.take() {
            self.dispatch_to_control(drag_id, EvtGeneric::DragLeave(EvtDragLeave));
        }
    }

    /// Forwards an event directly to a specific control (`forwardEvent`).
    pub fn forward_event(&mut self, evt: &EvtGeneric, ctrl_id: ControlId) -> VlcResult<()> {
        if self.find_control(ctrl_id).is_none() {
            return Err(VlcError::NotFound(format!("control {ctrl_id}")));
        }
        self.dispatch_to_control(ctrl_id, evt.clone());
        Ok(())
    }

    /// Marks an area of the window for refresh (`refresh`).
    pub fn refresh(&mut self, left: i32, top: i32, width: i32, height: i32) {
        if self.active_layout.is_some() {
            self.dirty_rects.push(Rect::new(left, top, width, height));
        }
    }

    /// Returns the active layout (`getActiveLayout()`).
    pub fn get_active_layout(&self) -> VlcResult<&LayoutDescriptor> {
        self.active_layout.as_ref().ok_or(VlcError::NoObj)
    }

    /// Returns a mutable reference to the active layout.
    pub fn get_active_layout_mut(&mut self) -> VlcResult<&mut LayoutDescriptor> {
        self.active_layout.as_mut().ok_or(VlcError::NoObj)
    }

    /// Updates the window shape mask from the active layout (`updateShape()`).
    pub fn update_shape(&mut self) -> bool {
        if let Some(layout) = &self.active_layout {
            if layout.has_image_mask {
                self.shape_updates = self.shape_updates.saturating_add(1);
                return true;
            }
        }
        false
    }

    /// Called by a control that wants to capture the mouse (`onControlCapture`).
    pub fn on_control_capture(&mut self, ctrl_id: ControlId) {
        self.capturing_control = Some(ctrl_id);
    }

    /// Called by a control that wants to release the mouse (`onControlRelease`).
    pub fn on_control_release(
        &mut self,
        ctrl_id: ControlId,
        window_manager: &mut dyn WindowManagerSink,
    ) -> VlcResult<()> {
        let result = if self.capturing_control == Some(ctrl_id) {
            self.capturing_control = None;
            Ok(())
        } else {
            Err(VlcError::InvalidArg(format!(
                "control {ctrl_id} had not captured the mouse"
            )))
        };

        if let Some(hit_id) = self.last_hit_control {
            if hit_id != ctrl_id {
                self.dispatch_to_control(hit_id, EvtGeneric::Enter(EvtEnter));
                window_manager.hide_tooltip();
                if let Some(tip) = self
                    .find_control(hit_id)
                    .map(|c| c.tooltip_text.clone())
                    .filter(|s| !s.is_empty())
                {
                    window_manager.set_tooltip_text(&tip);
                    window_manager.show_tooltip();
                }
            }
        }

        result
    }

    /// Called by a control when its tooltip text changed (`onTooltipChange`).
    pub fn on_tooltip_change(
        &self,
        ctrl_id: ControlId,
        window_manager: &mut dyn WindowManagerSink,
    ) {
        if self.last_hit_control == Some(ctrl_id) {
            if let Some(ctrl) = self.find_control(ctrl_id) {
                if !ctrl.tooltip_text.is_empty() {
                    window_manager.set_tooltip_text(&ctrl.tooltip_text);
                    window_manager.show_tooltip();
                } else {
                    window_manager.hide_tooltip();
                }
            }
        }
    }

    /// Called when the window is destroyed by the window manager (`onDestroyed`).
    pub fn on_destroyed(&mut self, window_manager: &mut dyn WindowManagerSink) {
        self.var_visible.set(false);
        self.inner_shown = false;
        window_manager.on_window_hidden();
    }

    /// Actually shows the window (`innerShow`, called by visibility observer / WM).
    pub fn inner_show(&mut self) {
        if let Some(layout) = &mut self.active_layout {
            layout.on_show();
        }
        self.inner_shown = true;
        self.var_visible.set(true);
    }

    /// Actually hides the window (`innerHide`, called by visibility observer / WM).
    pub fn inner_hide(&mut self) {
        if let Some(layout) = &mut self.active_layout {
            layout.on_hide();
        }
        self.inner_shown = false;
        self.var_visible.set(false);
    }

    /// Changes the active layout (`setActiveLayout`, used by `WindowManager`).
    pub fn set_active_layout(&mut self, mut layout: LayoutDescriptor) {
        let is_visible = self.var_visible.get();
        if let Some(mut prev) = self.active_layout.take() {
            if is_visible {
                prev.on_hide();
            }
            prev.active.set(false);

            if layout.is_tightly_coupled_with(&prev) {
                layout.resize(prev.width, prev.height);
            }
        }

        layout.window_id = Some(self.id);
        let new_w = layout.width;
        let new_h = layout.height;
        self.resize(new_w, new_h);
        layout.active.set(true);

        if is_visible {
            layout.on_show();
        }

        // Clear stale control references tied to the previous layout.
        self.last_hit_control = None;
        self.capturing_control = None;
        self.focus_control = None;
        self.drag_control = None;

        self.active_layout = Some(layout);
    }

    /// Returns the currently capturing control, if any.
    pub const fn capturing_control(&self) -> Option<ControlId> {
        self.capturing_control
    }

    /// Returns the currently focused control, if any.
    pub const fn focus_control(&self) -> Option<ControlId> {
        self.focus_control
    }

    /// Returns the last hit control, if any.
    pub const fn last_hit_control(&self) -> Option<ControlId> {
        self.last_hit_control
    }

    /// Returns the control currently hovered by drag-and-drop, if any.
    pub const fn drag_control(&self) -> Option<ControlId> {
        self.drag_control
    }

    /// Finds the uppermost visible control hit at `(x_pos, y_pos)` without
    /// emitting enter/tooltip events (used during drag-over).
    fn find_hit_control_geometry_only(&self, x_pos: i32, y_pos: i32) -> Option<ControlId> {
        let layout = self.active_layout.as_ref()?;
        for ctrl in layout.controls.iter().rev() {
            if let Some(bounds) = ctrl.bounds {
                let x_rel = x_pos - bounds.left;
                let y_rel = y_pos - bounds.top;
                if ctrl.visible && ctrl.mouse_over(x_rel, y_rel) {
                    return Some(ctrl.id);
                }
            }
        }
        None
    }

    /// Finds the uppermost control hit by the pointer and sends it an enter
    /// event and tooltip update if newly entered (`findHitControl`).
    fn find_hit_control(
        &mut self,
        x_pos: i32,
        y_pos: i32,
        window_manager: &mut dyn WindowManagerSink,
    ) -> Option<ControlId> {
        let new_hit = self.find_hit_control_geometry_only(x_pos, y_pos);

        if let Some(hit_id) = new_hit {
            if Some(hit_id) != self.last_hit_control
                && (self.capturing_control.is_none() || self.capturing_control == Some(hit_id))
            {
                self.dispatch_to_control(hit_id, EvtGeneric::Enter(EvtEnter));

                if self.capturing_control.is_none() {
                    window_manager.hide_tooltip();
                    if let Some(tip) = self
                        .find_control(hit_id)
                        .map(|c| c.tooltip_text.clone())
                        .filter(|s| !s.is_empty())
                    {
                        window_manager.set_tooltip_text(&tip);
                        window_manager.show_tooltip();
                    }
                }
            }
        }

        new_hit
    }

    /// Updates `last_hit_control` and dispatches a leave event to the left
    /// control if needed (`setLastHit`).
    fn set_last_hit(&mut self, new_hit_control: Option<ControlId>) {
        if let Some(old_id) = self.last_hit_control {
            if new_hit_control != Some(old_id)
                && (self.capturing_control.is_none() || self.capturing_control == Some(old_id))
            {
                self.dispatch_to_control(old_id, EvtGeneric::Leave(EvtLeave));
            }
        }

        self.last_hit_control = new_hit_control;
    }

    fn find_control(&self, ctrl_id: ControlId) -> Option<&ControlDescriptor> {
        self.active_layout
            .as_ref()?
            .controls
            .iter()
            .find(|c| c.id == ctrl_id)
    }

    fn dispatch_to_control(&mut self, ctrl_id: ControlId, evt: EvtGeneric) {
        if let Some(layout) = &mut self.active_layout {
            if let Some(ctrl) = layout.controls.iter_mut().find(|c| c.id == ctrl_id) {
                ctrl.handle_event(evt);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_window(wm: &mut DefaultWindowManager) -> TopWindow {
        let mut win = TopWindow::new(
            1,
            100,
            50,
            wm,
            true,
            true,
            true,
            WindowType::TopWindow,
        );
        let mut layout = LayoutDescriptor::new(10, 400, 300);

        let mut bg = ControlDescriptor::new(1, "panel", Rect::new(0, 0, 400, 300));
        bg.scrollable = false;

        let mut btn = ControlDescriptor::new(2, "button", Rect::new(20, 20, 80, 30));
        btn.focusable = true;
        btn.scrollable = true;
        btn.help_text = "Play button".to_string();
        btn.tooltip_text = "Play".to_string();

        layout.controls.push(bg);
        layout.controls.push(btn);
        win.set_active_layout(layout);
        win
    }

    #[test]
    fn registration_layout_coupling_and_visibility() {
        let mut wm = DefaultWindowManager::new();
        let mut win = make_test_window(&mut wm);

        assert_eq!(wm.registered_windows, vec![1]);
        assert!(win.get_initial_visibility());
        assert_eq!(win.width(), 400);
        assert_eq!(win.height(), 300);
        assert!(win.get_active_layout().unwrap().active.get());

        win.inner_show();
        assert!(win.is_inner_shown());
        assert!(win.get_visible_var().get());
        assert!(win.get_active_layout().unwrap().shown);

        // Resize current layout, then switch to a tightly coupled layout with matching original size.
        win.get_active_layout_mut().unwrap().resize(640, 480);
        let mut layout2 = LayoutDescriptor::new(11, 400, 300);
        layout2.original_width = 400;
        layout2.original_height = 300;
        win.set_active_layout(layout2);

        assert_eq!(win.width(), 640);
        assert_eq!(win.height(), 480);
        assert!(win.get_active_layout().unwrap().shown);
        assert!(win.update_shape());
        assert_eq!(win.shape_updates(), 1);

        win.on_destroyed(&mut wm);
        assert!(!win.get_visible_var().get());
        assert_eq!(wm.hidden_notifications, 1);
        win.unregister(&mut wm);
        assert!(wm.registered_windows.is_empty());
    }

    #[test]
    fn motion_hit_testing_tooltip_and_capture_release() {
        let mut wm = DefaultWindowManager::new();
        let mut win = make_test_window(&mut wm);

        // Window is at (100, 50); button is at (20, 20, 80, 30) -> screen (125, 75) hits button 2.
        win.process_motion(&EvtMotion { x_pos: 125, y_pos: 75 }, &mut wm);
        assert_eq!(win.last_hit_control(), Some(2));
        assert_eq!(wm.help_text, "Play button");
        assert_eq!(wm.tooltip_text, "Play");
        assert!(wm.tooltip_visible);

        // Capture mouse on control 1, then move over control 2: events still go to control 1.
        win.on_control_capture(1);
        win.process_motion(&EvtMotion { x_pos: 110, y_pos: 60 }, &mut wm);
        win.process_motion(&EvtMotion { x_pos: 130, y_pos: 80 }, &mut wm);
        assert_eq!(win.last_hit_control(), Some(2));

        // Release control 1: enters control 2 and refreshes tooltip.
        win.on_control_release(1, &mut wm).unwrap();
        assert_eq!(win.capturing_control(), None);
        assert!(wm.tooltip_visible);

        // Invalid release returns an error.
        assert!(win.on_control_release(99, &mut wm).is_err());
    }

    #[test]
    fn mouse_focus_key_and_scroll_routing() {
        let mut wm = DefaultWindowManager::new();
        let mut win = make_test_window(&mut wm);

        // Down on focusable button (control 2) raises window and focuses control 2.
        win.process_mouse(
            &EvtMouse {
                x_pos: 30,
                y_pos: 30,
                button: 1,
                action: MouseAction::Down,
                mod_flags: 0,
            },
            &mut wm,
        );
        assert_eq!(wm.raised_windows, vec![1]);
        assert_eq!(win.focus_control(), Some(2));

        // Key event routes to focused control 2 instead of global hotkeys.
        win.process_key(
            &EvtKey {
                key: 32,
                mod_flags: 0,
                state: KeyState::Down,
            },
            &mut wm,
        );
        assert!(wm.sent_hotkeys.is_empty());

        // Scroll on non-scrollable control 1 sends hotkey to window manager.
        win.process_scroll(
            &EvtScroll {
                x_pos: 5,
                y_pos: 5,
                direction: ScrollDirection::Up,
                mod_flags: 0x04,
            },
            &mut wm,
        );
        assert_eq!(wm.sent_hotkeys, vec![KEY_MOUSEWHEELUP | 0x04]);
    }

    #[test]
    fn drag_drop_subtitle_and_playlist_fallback() {
        let mut wm = DefaultWindowManager::new();
        let mut win = make_test_window(&mut wm);

        // Single subtitle file is routed as an associated subtitle.
        win.process_drag_drop(
            &EvtDragDrop {
                x_pos: 110,
                y_pos: 60,
                files: vec!["movie.srt".to_string()],
            },
            &mut wm,
        );
        assert_eq!(wm.added_subtitles, vec!["movie.srt"]);
        assert!(wm.added_playlist_items.is_empty());

        // Multiple media files go to playlist with playOnDrop on the first item only.
        win.process_drag_drop(
            &EvtDragDrop {
                x_pos: 110,
                y_pos: 60,
                files: vec!["track1.mkv".to_string(), "track2.mkv".to_string()],
            },
            &mut wm,
        );
        assert_eq!(
            wm.added_playlist_items,
            vec![
                ("track1.mkv".to_string(), true),
                ("track2.mkv".to_string(), false),
            ]
        );
    }

    #[test]
    fn menu_error_when_no_popup_and_counted_ptr() {
        let mut wm = DefaultWindowManager::new();
        let ptr: TopWindowPtr = make_test_window(&mut wm).into_ptr();

        {
            let mut w = ptr.borrow_mut();
            assert_eq!(
                w.process_menu(&EvtMenu { item_id: 7 }, &mut wm),
                Err(VlcError::NoObj)
            );
            wm.active_popup = true;
            assert_eq!(w.process_menu(&EvtMenu { item_id: 7 }, &mut wm), Ok(()));
            assert_eq!(wm.popup_menu_events, vec![EvtMenu { item_id: 7 }]);

            w.refresh(1, 2, 30, 40);
            assert_eq!(w.dirty_rects(), &[Rect::new(1, 2, 30, 40)]);
        }
    }
}
