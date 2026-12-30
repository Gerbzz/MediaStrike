//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_move.cpp`
//! (and its companion declaration `modules/gui/skins2/controls/ctrl_move.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Implements the skins2 `CtrlMove` decorator control, which wraps a `CtrlFlat`
//! control and drives a two-state finite state machine (`"still"` / `"moving"`)
//! to initiate, update, and finish window dragging through a `WindowManager`.

use std::collections::{BTreeMap, BTreeSet};

use crate::prelude::*;

/// FSM state identifier when the window is not being dragged (`"still"`).
pub const STATE_STILL: &str = "still";

/// FSM state identifier when the window is actively being dragged (`"moving"`).
pub const STATE_MOVING: &str = "moving";

/// Event string that transitions `CtrlMove` from `"still"` to `"moving"`.
pub const EVT_MOUSE_LEFT_DOWN_NONE: &str = "mouse:left:down:none";

/// Event string that transitions `CtrlMove` from `"moving"` back to `"still"`.
pub const EVT_MOUSE_LEFT_UP_NONE: &str = "mouse:left:up:none";

/// Event string that drives window repositioning while in `"moving"`.
pub const EVT_MOTION: &str = "motion";

/// Mouse buttons corresponding to `EvtMouse::ButtonType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

impl MouseButton {
    /// Canonical lowercase button token used in skins2 event strings.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Middle => "middle",
            Self::Right => "right",
        }
    }
}

/// Mouse button actions corresponding to `EvtMouse::ActionType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MouseAction {
    Down,
    Up,
    DblClick,
}

impl MouseAction {
    /// Canonical lowercase action token used in skins2 event strings.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Up => "up",
            Self::DblClick => "dblclick",
        }
    }
}

/// Keyboard modifier bitflags corresponding to `EvtInput` modifiers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct KeyModifiers(pub u8);

impl KeyModifiers {
    pub const NONE: Self = Self(0);
    pub const ALT: Self = Self(1 << 0);
    pub const CTRL: Self = Self(1 << 1);
    pub const SHIFT: Self = Self(1 << 2);
    pub const META: Self = Self(1 << 3);

    /// Format modifier suffix matching skins2 `EvtInput::getModList` / event strings.
    pub fn as_str(self) -> String {
        if self.0 == 0 {
            return "none".to_owned();
        }
        let mut parts = Vec::new();
        if self.0 & Self::CTRL.0 != 0 {
            parts.push("ctrl");
        }
        if self.0 & Self::ALT.0 != 0 {
            parts.push("alt");
        }
        if self.0 & Self::SHIFT.0 != 0 {
            parts.push("shift");
        }
        if self.0 & Self::META.0 != 0 {
            parts.push("meta");
        }
        if parts.is_empty() {
            "none".to_owned()
        } else {
            parts.join(",")
        }
    }
}

/// Mouse button event corresponding to `EvtMouse`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EvtMouse {
    pub x_pos: i32,
    pub y_pos: i32,
    pub button: MouseButton,
    pub action: MouseAction,
    pub modifiers: KeyModifiers,
}

impl EvtMouse {
    /// Construct a new mouse button event (`EvtMouse`).
    pub const fn new(
        x_pos: i32,
        y_pos: i32,
        button: MouseButton,
        action: MouseAction,
        modifiers: KeyModifiers,
    ) -> Self {
        Self {
            x_pos,
            y_pos,
            button,
            action,
            modifiers,
        }
    }

    /// Return the mouse X coordinate relative to the window (`getXPos`).
    pub const fn x_pos(&self) -> i32 {
        self.x_pos
    }

    /// Return the mouse Y coordinate relative to the window (`getYPos`).
    pub const fn y_pos(&self) -> i32 {
        self.y_pos
    }

    /// Return the canonical skins2 event string (`getAsString`).
    pub fn get_as_string(&self) -> String {
        format!(
            "mouse:{}:{}:{}",
            self.button.as_str(),
            self.action.as_str(),
            self.modifiers.as_str()
        )
    }
}

/// Mouse motion event corresponding to `EvtMotion`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EvtMotion {
    pub x_pos: i32,
    pub y_pos: i32,
}

impl EvtMotion {
    /// Construct a new motion event (`EvtMotion`).
    pub const fn new(x_pos: i32, y_pos: i32) -> Self {
        Self { x_pos, y_pos }
    }

    /// Return the pointer X coordinate relative to the window (`getXPos`).
    pub const fn x_pos(&self) -> i32 {
        self.x_pos
    }

    /// Return the pointer Y coordinate relative to the window (`getYPos`).
    pub const fn y_pos(&self) -> i32 {
        self.y_pos
    }

    /// Return the canonical skins2 event string (`"motion"`).
    pub const fn get_as_string(&self) -> &'static str {
        EVT_MOTION
    }
}

/// Event abstraction corresponding to `EvtGeneric` and its subclasses used by `CtrlMove`.
pub trait EvtGeneric {
    /// Return the skins2 event string representation (`EvtGeneric::getAsString`).
    fn get_as_string(&self) -> String;

    /// Downcast to [`EvtMouse`] when this event is a mouse button event.
    fn as_mouse(&self) -> Option<&EvtMouse> {
        None
    }

    /// Downcast to [`EvtMotion`] when this event is a pointer motion event.
    fn as_motion(&self) -> Option<&EvtMotion> {
        None
    }
}

impl EvtGeneric for EvtMouse {
    fn get_as_string(&self) -> String {
        EvtMouse::get_as_string(self)
    }

    fn as_mouse(&self) -> Option<&EvtMouse> {
        Some(self)
    }
}

impl EvtGeneric for EvtMotion {
    fn get_as_string(&self) -> String {
        EvtMotion::get_as_string(self).to_owned()
    }

    fn as_motion(&self) -> Option<&EvtMotion> {
        Some(self)
    }
}

/// Enum wrapper implementing [`EvtGeneric`] for concrete skins2 events.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SkinEvent {
    Mouse(EvtMouse),
    Motion(EvtMotion),
    Custom(String),
}

impl EvtGeneric for SkinEvent {
    fn get_as_string(&self) -> String {
        match self {
            Self::Mouse(e) => e.get_as_string(),
            Self::Motion(e) => e.get_as_string().to_owned(),
            Self::Custom(s) => s.clone(),
        }
    }

    fn as_mouse(&self) -> Option<&EvtMouse> {
        match self {
            Self::Mouse(e) => Some(e),
            _ => None,
        }
    }

    fn as_motion(&self) -> Option<&EvtMotion> {
        match self {
            Self::Motion(e) => Some(e),
            _ => None,
        }
    }
}

/// Control bounding position within a layout (`Position`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Position {
    /// Create a new `Position`.
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }
}

/// Graphics surface abstraction corresponding to `OSGraphics`.
pub trait OsGraphics {
    /// Width of the graphics surface in pixels.
    fn width(&self) -> i32;

    /// Height of the graphics surface in pixels.
    fn height(&self) -> i32;

    /// Record or perform a draw operation at `(x_dest, y_dest, w, h)`.
    fn draw_region(&mut self, tag: &str, x_dest: i32, y_dest: i32, w: i32, h: i32);
}

/// Top-level window abstraction corresponding to `TopWindow`.
pub trait TopWindow {
    /// Return the window's left screen coordinate (`TopWindow::getLeft`).
    fn left(&self) -> i32;

    /// Return the window's top screen coordinate (`TopWindow::getTop`).
    fn top(&self) -> i32;

    /// Move the window to `(left, top)`.
    fn move_to(&mut self, left: i32, top: i32);

    /// Capture mouse input on this window (`captureMouse`).
    fn capture_mouse(&mut self) {}

    /// Release mouse input capture on this window (`releaseMouse`).
    fn release_mouse(&mut self) {}
}

/// Window manager abstraction corresponding to `WindowManager`.
pub trait WindowManager {
    /// Notify the manager that a move is initiated for `window` (`startMove`).
    fn start_move(&mut self, window: &mut dyn TopWindow);

    /// Move `window` to `(left, top)` (`move`).
    fn move_window(&mut self, window: &mut dyn TopWindow, left: i32, top: i32);

    /// Notify the manager that the current move ended (`stopMove`).
    fn stop_move(&mut self);
}

/// Concrete `TopWindow` implementation suitable for skins2 hosting and unit tests.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SkinTopWindow {
    pub left: i32,
    pub top: i32,
    pub mouse_captured: bool,
}

impl SkinTopWindow {
    /// Create a `SkinTopWindow` positioned at `(left, top)`.
    pub const fn new(left: i32, top: i32) -> Self {
        Self {
            left,
            top,
            mouse_captured: false,
        }
    }
}

impl TopWindow for SkinTopWindow {
    fn left(&self) -> i32 {
        self.left
    }

    fn top(&self) -> i32 {
        self.top
    }

    fn move_to(&mut self, left: i32, top: i32) {
        self.left = left;
        self.top = top;
    }

    fn capture_mouse(&mut self) {
        self.mouse_captured = true;
    }

    fn release_mouse(&mut self) {
        self.mouse_captured = false;
    }
}

/// Concrete `WindowManager` implementation tracking move lifecycle and window coordinates.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SkinWindowManager {
    pub is_moving: bool,
    pub start_move_calls: usize,
    pub move_calls: usize,
    pub stop_move_calls: usize,
    pub last_moved_to: Option<(i32, i32)>,
}

impl SkinWindowManager {
    /// Create a new `SkinWindowManager`.
    pub const fn new() -> Self {
        Self {
            is_moving: false,
            start_move_calls: 0,
            move_calls: 0,
            stop_move_calls: 0,
            last_moved_to: None,
        }
    }
}

impl WindowManager for SkinWindowManager {
    fn start_move(&mut self, _window: &mut dyn TopWindow) {
        self.is_moving = true;
        self.start_move_calls += 1;
    }

    fn move_window(&mut self, window: &mut dyn TopWindow, left: i32, top: i32) {
        window.move_to(left, top);
        self.move_calls += 1;
        self.last_moved_to = Some((left, top));
    }

    fn stop_move(&mut self) {
        self.is_moving = false;
        self.stop_move_calls += 1;
    }
}

/// Decorated control interface corresponding to `CtrlGeneric` / `CtrlFlat`.
pub trait CtrlFlat {
    /// Handle an incoming event (`CtrlGeneric::handleEvent`).
    fn handle_event(&mut self, event: &dyn EvtGeneric);

    /// Check whether `(x, y)` lies inside the control (`CtrlGeneric::mouseOver`).
    fn mouse_over(&self, x: i32, y: i32) -> bool;

    /// Draw the control onto `image` (`CtrlGeneric::draw`).
    fn draw(&mut self, image: &mut dyn OsGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32);

    /// Associate a layout identifier and position with the control (`CtrlGeneric::setLayout`).
    fn set_layout(&mut self, layout_id: Option<usize>, position: Position);

    /// Disassociate the current layout from the control (`CtrlGeneric::unsetLayout`).
    fn unset_layout(&mut self);

    /// Return the position of the control in the layout, if any (`CtrlGeneric::getPosition`).
    fn get_position(&self) -> Option<&Position>;

    /// Notification invoked when the parent layout is resized (`CtrlGeneric::onResize`).
    fn on_resize(&mut self);

    /// Custom RTTI control type name (`CtrlGeneric::getType`).
    fn get_type(&self) -> &str;
}

/// Transition callback identifier executed by `CtrlMove`'s FSM.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MoveTransitionCmd {
    StillMoving,
    MovingMoving,
    MovingStill,
}

/// Finite State Machine matching `FSM` (`utils/fsm.hpp`) parameterized by transition command IDs.
#[derive(Debug, Clone, Default)]
pub struct MoveFsm {
    current_state: String,
    states: BTreeSet<String>,
    transitions: BTreeMap<(String, String), (String, Option<MoveTransitionCmd>)>,
}

impl MoveFsm {
    /// Create an empty `MoveFsm`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a state in the FSM (`FSM::addState`).
    pub fn add_state(&mut self, state: impl Into<String>) {
        self.states.insert(state.into());
    }

    /// Register a transition `(state1, event) -> (state2, cmd)` (`FSM::addTransition`).
    pub fn add_transition(
        &mut self,
        state1: impl Into<String>,
        event: impl Into<String>,
        state2: impl Into<String>,
        cmd: Option<MoveTransitionCmd>,
    ) -> VlcResult<()> {
        let s1 = state1.into();
        let s2 = state2.into();
        if !self.states.contains(&s1) {
            return Err(VlcError::InvalidArg(format!(
                "unknown source state: {s1}"
            )));
        }
        if !self.states.contains(&s2) {
            return Err(VlcError::InvalidArg(format!(
                "unknown target state: {s2}"
            )));
        }
        self.transitions.insert((s1, event.into()), (s2, cmd));
        Ok(())
    }

    /// Return the current state name (`FSM::getState`).
    pub fn state(&self) -> &str {
        &self.current_state
    }

    /// Force the current state (`FSM::setState`).
    pub fn set_state(&mut self, state: impl Into<String>) -> VlcResult<()> {
        let s = state.into();
        if !self.states.contains(&s) {
            return Err(VlcError::InvalidArg(format!("unknown state: {s}")));
        }
        self.current_state = s;
        Ok(())
    }

    /// Apply a transition matching `(current_state, event)` and return the callback command, if any.
    pub fn handle_transition(&mut self, event: &str) -> Option<MoveTransitionCmd> {
        let key = (self.current_state.clone(), event.to_owned());
        if let Some((next_state, cmd)) = self.transitions.get(&key) {
            self.current_state = next_state.clone();
            *cmd
        } else {
            None
        }
    }
}

/// Control for moving top-level skin windows (`CtrlMove`).
///
/// Mirrors `modules/gui/skins2/controls/ctrl_move.cpp`:
/// - Decorates an inner `CtrlFlat` control (`m_rCtrl`) for hit-testing, drawing,
///   layout management, resizing, and RTTI type reporting.
/// - Drives a two-state FSM (`"still"` <-> `"moving"`) on `"mouse:left:down:none"`,
///   `"motion"`, and `"mouse:left:up:none"` to initiate, update, and stop dragging
///   the target `TopWindow` via `WindowManager`.
pub struct CtrlMove<C, W, M> {
    fsm: MoveFsm,
    window_manager: M,
    ctrl: C,
    window: W,
    layout_id: Option<usize>,
    position: Option<Position>,
    x_pos: i32,
    y_pos: i32,
    mouse_captured: bool,
    help: String,
    visible: Option<bool>,
}

impl<C, W, M> CtrlMove<C, W, M>
where
    C: CtrlFlat,
    W: TopWindow,
    M: WindowManager,
{
    /// Construct a new `CtrlMove` (`CtrlMove::CtrlMove`).
    ///
    /// Initializes `m_xPos = 0`, `m_yPos = 0`, registers `"moving"` and `"still"`
    /// states, registers the three drag transitions, and sets the initial state
    /// to `"still"`.
    pub fn new(
        window_manager: M,
        ctrl: C,
        window: W,
        help: impl Into<String>,
        visible: Option<bool>,
    ) -> Self {
        let mut fsm = MoveFsm::new();

        // States
        fsm.add_state(STATE_MOVING);
        fsm.add_state(STATE_STILL);

        // Transitions
        let _ = fsm.add_transition(
            STATE_MOVING,
            EVT_MOUSE_LEFT_UP_NONE,
            STATE_STILL,
            Some(MoveTransitionCmd::MovingStill),
        );
        let _ = fsm.add_transition(
            STATE_STILL,
            EVT_MOUSE_LEFT_DOWN_NONE,
            STATE_MOVING,
            Some(MoveTransitionCmd::StillMoving),
        );
        let _ = fsm.add_transition(
            STATE_MOVING,
            EVT_MOTION,
            STATE_MOVING,
            Some(MoveTransitionCmd::MovingMoving),
        );

        let _ = fsm.set_state(STATE_STILL);

        Self {
            fsm,
            window_manager,
            ctrl,
            window,
            layout_id: None,
            position: None,
            x_pos: 0,
            y_pos: 0,
            mouse_captured: false,
            help: help.into(),
            visible,
        }
    }

    /// Return the current FSM state (`"still"` or `"moving"`).
    pub fn state(&self) -> &str {
        self.fsm.state()
    }

    /// Stored anchor X coordinate from the drag-start click (`m_xPos`).
    pub const fn anchor_x(&self) -> i32 {
        self.x_pos
    }

    /// Stored anchor Y coordinate from the drag-start click (`m_yPos`).
    pub const fn anchor_y(&self) -> i32 {
        self.y_pos
    }

    /// Whether mouse capture is currently active on behalf of this control.
    pub const fn is_mouse_captured(&self) -> bool {
        self.mouse_captured
    }

    /// Help text associated with this control (`CtrlGeneric::getHelpText`).
    pub fn help_text(&self) -> &str {
        &self.help
    }

    /// Whether the control is visible (`CtrlGeneric::isVisible`).
    pub const fn is_visible(&self) -> bool {
        match self.visible {
            Some(v) => v,
            None => true,
        }
    }

    /// Layout identifier stored on this `CtrlMove` (`CtrlGeneric::m_pLayout`).
    pub const fn own_layout_id(&self) -> Option<usize> {
        self.layout_id
    }

    /// Position stored on this `CtrlMove` (`CtrlGeneric::m_pPosition`).
    pub const fn own_position(&self) -> Option<&Position> {
        self.position.as_ref()
    }

    /// Borrow the decorated control.
    pub const fn ctrl(&self) -> &C {
        &self.ctrl
    }

    /// Mutably borrow the decorated control.
    pub fn ctrl_mut(&mut self) -> &mut C {
        &mut self.ctrl
    }

    /// Borrow the target top window.
    pub const fn window(&self) -> &W {
        &self.window
    }

    /// Mutably borrow the target top window.
    pub fn window_mut(&mut self) -> &mut W {
        &mut self.window
    }

    /// Borrow the window manager.
    pub const fn window_manager(&self) -> &M {
        &self.window_manager
    }

    /// Mutably borrow the window manager.
    pub fn window_manager_mut(&mut self) -> &mut M {
        &mut self.window_manager
    }

    /// Check whether coordinates are inside the decorated control (`CtrlMove::mouseOver`).
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        self.ctrl.mouse_over(x, y)
    }

    /// Draw the decorated control on `image` (`CtrlMove::draw`).
    pub fn draw(&mut self, image: &mut dyn OsGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        self.ctrl.draw(image, x_dest, y_dest, w, h);
    }

    /// Set the position and associated layout of both `CtrlMove` and the decorated control
    /// (`CtrlMove::setLayout`).
    pub fn set_layout(&mut self, layout_id: Option<usize>, position: Position) {
        self.layout_id = layout_id;
        self.position = Some(position);
        // Set the layout of the decorated control as well
        self.ctrl.set_layout(layout_id, position);
    }

    /// Unset the layout of the decorated control and then `CtrlMove` (`CtrlMove::unsetLayout`).
    pub fn unset_layout(&mut self) {
        self.ctrl.unset_layout();
        self.layout_id = None;
        self.position = None;
    }

    /// Get the position of the decorated control in the layout, if any (`CtrlMove::getPosition`).
    pub fn get_position(&self) -> Option<&Position> {
        self.ctrl.get_position()
    }

    /// Forward layout resize notification to the decorated control (`CtrlMove::onResize`).
    pub fn on_resize(&mut self) {
        self.ctrl.on_resize();
    }

    /// Return the custom RTTI control type from the decorated control (`CtrlMove::getType`).
    pub fn get_type(&self) -> &str {
        self.ctrl.get_type()
    }

    /// Handle an event: run the FSM transition and forward the event to the decorated control
    /// (`CtrlMove::handleEvent`).
    pub fn handle_event(&mut self, event: &dyn EvtGeneric) {
        let evt_str = event.get_as_string();
        if let Some(cmd) = self.fsm.handle_transition(&evt_str) {
            match cmd {
                MoveTransitionCmd::StillMoving => self.cmd_still_moving_execute(event),
                MoveTransitionCmd::MovingMoving => self.cmd_moving_moving_execute(event),
                MoveTransitionCmd::MovingStill => self.cmd_moving_still_execute(),
            }
        }
        // Transmit the event to the decorated control
        self.ctrl.handle_event(event);
    }

    fn capture_mouse(&mut self) {
        self.mouse_captured = true;
        self.window.capture_mouse();
    }

    fn release_mouse(&mut self) {
        self.mouse_captured = false;
        self.window.release_mouse();
    }

    /// `CtrlMove::CmdStillMoving::execute`
    fn cmd_still_moving_execute(&mut self, event: &dyn EvtGeneric) {
        if let Some(evt_mouse) = event.as_mouse() {
            self.x_pos = evt_mouse.x_pos();
            self.y_pos = evt_mouse.y_pos();
        }
        self.capture_mouse();
        self.window_manager.start_move(&mut self.window);
    }

    /// `CtrlMove::CmdMovingMoving::execute`
    fn cmd_moving_moving_execute(&mut self, event: &dyn EvtGeneric) {
        if let Some(evt_motion) = event.as_motion() {
            let x_new_left = evt_motion.x_pos() - self.x_pos + self.window.left();
            let y_new_top = evt_motion.y_pos() - self.y_pos + self.window.top();
            self.window_manager
                .move_window(&mut self.window, x_new_left, y_new_top);
        }
    }

    /// `CtrlMove::CmdMovingStill::execute`
    fn cmd_moving_still_execute(&mut self) {
        self.release_mouse();
        self.window_manager.stop_move();
    }
}

impl<C, W, M> CtrlFlat for CtrlMove<C, W, M>
where
    C: CtrlFlat,
    W: TopWindow,
    M: WindowManager,
{
    fn handle_event(&mut self, event: &dyn EvtGeneric) {
        CtrlMove::handle_event(self, event);
    }

    fn mouse_over(&self, x: i32, y: i32) -> bool {
        CtrlMove::mouse_over(self, x, y)
    }

    fn draw(&mut self, image: &mut dyn OsGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        CtrlMove::draw(self, image, x_dest, y_dest, w, h);
    }

    fn set_layout(&mut self, layout_id: Option<usize>, position: Position) {
        CtrlMove::set_layout(self, layout_id, position);
    }

    fn unset_layout(&mut self) {
        CtrlMove::unset_layout(self);
    }

    fn get_position(&self) -> Option<&Position> {
        CtrlMove::get_position(self)
    }

    fn on_resize(&mut self) {
        CtrlMove::on_resize(self);
    }

    fn get_type(&self) -> &str {
        CtrlMove::get_type(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockGraphics {
        draws: Vec<(String, i32, i32, i32, i32)>,
    }

    impl OsGraphics for MockGraphics {
        fn width(&self) -> i32 {
            800
        }

        fn height(&self) -> i32 {
            600
        }

        fn draw_region(&mut self, tag: &str, x_dest: i32, y_dest: i32, w: i32, h: i32) {
            self.draws.push((tag.to_owned(), x_dest, y_dest, w, h));
        }
    }

    #[derive(Debug, Default)]
    struct MockCtrlFlat {
        layout_id: Option<usize>,
        position: Option<Position>,
        resized: usize,
        received_events: Vec<String>,
    }

    impl CtrlFlat for MockCtrlFlat {
        fn handle_event(&mut self, event: &dyn EvtGeneric) {
            self.received_events.push(event.get_as_string());
        }

        fn mouse_over(&self, x: i32, y: i32) -> bool {
            let Some(pos) = self.position else {
                return false;
            };
            x >= pos.left
                && x < pos.left + pos.width
                && y >= pos.top
                && y < pos.top + pos.height
        }

        fn draw(&mut self, image: &mut dyn OsGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
            image.draw_region("mock_flat", x_dest, y_dest, w, h);
        }

        fn set_layout(&mut self, layout_id: Option<usize>, position: Position) {
            self.layout_id = layout_id;
            self.position = Some(position);
        }

        fn unset_layout(&mut self) {
            self.layout_id = None;
            self.position = None;
        }

        fn get_position(&self) -> Option<&Position> {
            self.position.as_ref()
        }

        fn on_resize(&mut self) {
            self.resized += 1;
        }

        fn get_type(&self) -> &str {
            "image"
        }
    }

    #[test]
    fn initial_state_and_drag_lifecycle_move_window() {
        let wm = SkinWindowManager::new();
        let ctrl = MockCtrlFlat::default();
        let win = SkinTopWindow::new(100, 200);
        let mut mover = CtrlMove::new(wm, ctrl, win, "Drag window", None);

        assert_eq!(mover.state(), STATE_STILL);
        assert_eq!(mover.anchor_x(), 0);
        assert_eq!(mover.anchor_y(), 0);
        assert!(!mover.is_mouse_captured());
        assert!(mover.is_visible());

        // Motion while still must not move the window.
        mover.handle_event(&EvtMotion::new(50, 60));
        assert_eq!(mover.state(), STATE_STILL);
        assert_eq!(mover.window().left(), 100);
        assert_eq!(mover.window().top(), 200);
        assert_eq!(mover.window_manager().move_calls, 0);

        // Left button down without modifiers enters "moving", captures mouse, starts move.
        let down = EvtMouse::new(20, 30, MouseButton::Left, MouseAction::Down, KeyModifiers::NONE);
        mover.handle_event(&down);
        assert_eq!(mover.state(), STATE_MOVING);
        assert_eq!(mover.anchor_x(), 20);
        assert_eq!(mover.anchor_y(), 30);
        assert!(mover.is_mouse_captured());
        assert!(mover.window().mouse_captured);
        assert!(mover.window_manager().is_moving);
        assert_eq!(mover.window_manager().start_move_calls, 1);

        // Motion during drag moves window by delta (35 - 20 = +15, 10 - 30 = -20).
        mover.handle_event(&EvtMotion::new(35, 10));
        assert_eq!(mover.state(), STATE_MOVING);
        assert_eq!(mover.window().left(), 115);
        assert_eq!(mover.window().top(), 180);
        assert_eq!(mover.window_manager().move_calls, 1);
        assert_eq!(mover.window_manager().last_moved_to, Some((115, 180)));

        // Left button up returns to "still", releases mouse, stops move.
        let up = EvtMouse::new(35, 10, MouseButton::Left, MouseAction::Up, KeyModifiers::NONE);
        mover.handle_event(&up);
        assert_eq!(mover.state(), STATE_STILL);
        assert!(!mover.is_mouse_captured());
        assert!(!mover.window().mouse_captured);
        assert!(!mover.window_manager().is_moving);
        assert_eq!(mover.window_manager().stop_move_calls, 1);
    }

    #[test]
    fn decorated_control_delegation_and_layout_propagation() {
        let mut mover = CtrlMove::new(
            SkinWindowManager::new(),
            MockCtrlFlat::default(),
            SkinTopWindow::new(0, 0),
            "Move handle",
            Some(false),
        );

        assert!(!mover.is_visible());
        assert_eq!(mover.get_type(), "image");
        assert!(mover.get_position().is_none());

        let pos = Position::new(10, 15, 120, 24);
        mover.set_layout(Some(7), pos);
        assert_eq!(mover.own_layout_id(), Some(7));
        assert_eq!(mover.own_position(), Some(&pos));
        assert_eq!(mover.ctrl().layout_id, Some(7));
        assert_eq!(mover.get_position(), Some(&pos));
        assert!(mover.mouse_over(10, 15));
        assert!(!mover.mouse_over(130, 15));

        let mut gfx = MockGraphics::default();
        mover.draw(&mut gfx, 10, 15, 120, 24);
        assert_eq!(gfx.draws, vec![("mock_flat".to_owned(), 10, 15, 120, 24)]);

        mover.on_resize();
        assert_eq!(mover.ctrl().resized, 1);

        mover.unset_layout();
        assert_eq!(mover.own_layout_id(), None);
        assert!(mover.own_position().is_none());
        assert_eq!(mover.ctrl().layout_id, None);
        assert!(mover.get_position().is_none());
    }

    #[test]
    fn modified_or_right_click_does_not_start_move_but_forwards_event() {
        let mut mover = CtrlMove::new(
            SkinWindowManager::new(),
            MockCtrlFlat::default(),
            SkinTopWindow::new(50, 50),
            "",
            None,
        );

        let ctrl_click = EvtMouse::new(5, 5, MouseButton::Left, MouseAction::Down, KeyModifiers::CTRL);
        let right_click = EvtMouse::new(5, 5, MouseButton::Right, MouseAction::Down, KeyModifiers::NONE);

        mover.handle_event(&ctrl_click);
        mover.handle_event(&right_click);

        assert_eq!(mover.state(), STATE_STILL);
        assert!(!mover.is_mouse_captured());
        assert_eq!(mover.window_manager().start_move_calls, 0);
        assert_eq!(
            mover.ctrl().received_events,
            vec!["mouse:left:down:ctrl", "mouse:right:down:none"]
        );
    }

    #[test]
    fn fsm_rejects_unknown_states_and_transitions() {
        let mut fsm = MoveFsm::new();
        fsm.add_state(STATE_STILL);
        assert!(fsm
            .add_transition(STATE_STILL, EVT_MOTION, "missing", None)
            .is_err());
        assert!(fsm.set_state("missing").is_err());
        assert!(fsm.set_state(STATE_STILL).is_ok());
        assert_eq!(fsm.state(), STATE_STILL);
    }
}
