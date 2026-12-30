//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_move.hpp`.
//!
//! Upstream source: `modules/gui/skins2/controls/ctrl_move.hpp` (and its
//! companion method contracts in `ctrl_move.cpp`).
//!
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>,
//!          Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! Licensed under the GNU General Public License v2.0 or later
//! (GPL-2.0-or-later) / GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) as part of the MediaStrike VLC pure-Rust port.

use std::collections::{BTreeMap, BTreeSet};

use crate::prelude::*;

/// FSM state identifier when the decorated control is actively moving its window.
pub const STATE_MOVING: &str = "moving";

/// FSM state identifier when the decorated control is idle / stationary.
pub const STATE_STILL: &str = "still";

/// Event string triggering the transition from `still` to `moving`.
pub const EVENT_MOUSE_LEFT_DOWN: &str = "mouse:left:down:none";

/// Event string triggering the transition from `moving` to `still`.
pub const EVENT_MOUSE_LEFT_UP: &str = "mouse:left:up:none";

/// Event string triggering movement updates while in the `moving` state.
pub const EVENT_MOTION: &str = "motion";

/// Callback command type name matching `DEFINE_CALLBACK( CtrlMove, MovingMoving )`.
pub const CMD_MOVING_MOVING: &str = "CmdCtrlMoveMovingMoving";

/// Callback command type name matching `DEFINE_CALLBACK( CtrlMove, StillMoving )`.
pub const CMD_STILL_MOVING: &str = "CmdCtrlMoveStillMoving";

/// Callback command type name matching `DEFINE_CALLBACK( CtrlMove, MovingStill )`.
pub const CMD_MOVING_STILL: &str = "CmdCtrlMoveMovingStill";

/// Rectangular geometry of a control within a `GenericLayout` (`Position`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Position {
    /// Creates a new `Position` from top-left coordinates and dimensions.
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    /// Returns `true` if `(x, y)` lies inside the rectangle `[left, left + width) x [top, top + height)`.
    pub const fn contains(&self, x: i32, y: i32) -> bool {
        if self.width <= 0 || self.height <= 0 {
            return false;
        }
        let right = self.left.saturating_add(self.width);
        let bottom = self.top.saturating_add(self.height);
        x >= self.left && x < right && y >= self.top && y < bottom
    }
}

/// Abstracted layout container associated with a control (`GenericLayout`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GenericLayout {
    pub id: u64,
    pub width: i32,
    pub height: i32,
    pub mouse_captured: bool,
}

impl GenericLayout {
    /// Creates a layout with the given identifier and size.
    pub const fn new(id: u64, width: i32, height: i32) -> Self {
        Self {
            id,
            width,
            height,
            mouse_captured: false,
        }
    }
}

/// Offscreen graphics surface passed to `draw` (`OSGraphics`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OSGraphics {
    pub width: i32,
    pub height: i32,
    pub draw_calls: Vec<DrawRect>,
}

impl OSGraphics {
    /// Creates a graphics target with the given dimensions.
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            draw_calls: Vec::new(),
        }
    }

    /// Records a blit/draw operation onto this surface.
    pub fn record_draw(&mut self, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        self.draw_calls.push(DrawRect {
            x_dest,
            y_dest,
            w,
            h,
        });
    }
}

/// Recorded draw rectangle for `OSGraphics`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawRect {
    pub x_dest: i32,
    pub y_dest: i32,
    pub w: i32,
    pub h: i32,
}

/// Observable boolean skin variable (`VarBool`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarBool {
    pub name: String,
    pub value: bool,
}

impl VarBool {
    /// Creates a named boolean variable.
    pub fn new(name: impl Into<String>, value: bool) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }

    /// Returns the current boolean value.
    pub const fn get(&self) -> bool {
        self.value
    }

    /// Updates the boolean value.
    pub fn set(&mut self, value: bool) {
        self.value = value;
    }
}

/// Event representation matching `EvtGeneric`, `EvtMouse`, and `EvtMotion`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvtGeneric {
    pub event_string: String,
    pub x_pos: i32,
    pub y_pos: i32,
}

impl EvtGeneric {
    /// Creates a generic skin event with its string descriptor and pointer coordinates.
    pub fn new(event_string: impl Into<String>, x_pos: i32, y_pos: i32) -> Self {
        Self {
            event_string: event_string.into(),
            x_pos,
            y_pos,
        }
    }

    /// Creates a left mouse-button down event (`mouse:left:down:none`).
    pub fn mouse_left_down(x_pos: i32, y_pos: i32) -> Self {
        Self::new(EVENT_MOUSE_LEFT_DOWN, x_pos, y_pos)
    }

    /// Creates a left mouse-button up event (`mouse:left:up:none`).
    pub fn mouse_left_up(x_pos: i32, y_pos: i32) -> Self {
        Self::new(EVENT_MOUSE_LEFT_UP, x_pos, y_pos)
    }

    /// Creates a pointer motion event (`motion`).
    pub fn motion(x_pos: i32, y_pos: i32) -> Self {
        Self::new(EVENT_MOTION, x_pos, y_pos)
    }

    /// Returns the string representation (`EvtGeneric::getAsString()`).
    pub fn get_as_string(&self) -> &str {
        &self.event_string
    }

    /// Returns the X pointer coordinate (`EvtMouse::getXPos()` / `EvtMotion::getXPos()`).
    pub const fn get_x_pos(&self) -> i32 {
        self.x_pos
    }

    /// Returns the Y pointer coordinate (`EvtMouse::getYPos()` / `EvtMotion::getYPos()`).
    pub const fn get_y_pos(&self) -> i32 {
        self.y_pos
    }
}

/// Callback actions generated by `CtrlMove`'s finite state machine (`DEFINE_CALLBACK`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CtrlMoveCallback {
    /// Transition `"still"` -> `"moving"` on `"mouse:left:down:none"`.
    StillMoving,
    /// Self-transition `"moving"` -> `"moving"` on `"motion"`.
    MovingMoving,
    /// Transition `"moving"` -> `"still"` on `"mouse:left:up:none"`.
    MovingStill,
}

impl CtrlMoveCallback {
    /// Returns the upstream command RTTI type name (`CmdGeneric::getType()`).
    pub const fn command_type(self) -> &'static str {
        match self {
            Self::StillMoving => CMD_STILL_MOVING,
            Self::MovingMoving => CMD_MOVING_MOVING,
            Self::MovingStill => CMD_MOVING_STILL,
        }
    }
}

/// Generic command contract mirroring `CmdGeneric`.
pub trait CmdGeneric {
    /// Executes the command's action.
    fn execute(&mut self);

    /// Returns the RTTI type string of the command.
    fn get_type(&self) -> &str {
        ""
    }

    /// Checks whether this command may be dropped during queue reduction.
    fn check_remove(&self) -> bool {
        true
    }
}

/// Finite State Machine mirroring `FSM` (`modules/gui/skins2/utils/fsm.hpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fsm<C: Copy> {
    current_state: String,
    states: BTreeSet<String>,
    transitions: BTreeMap<(String, String), (String, Option<C>)>,
}

impl<C: Copy> Default for Fsm<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: Copy> Fsm<C> {
    /// Creates an empty FSM with no states or transitions.
    pub fn new() -> Self {
        Self {
            current_state: String::new(),
            states: BTreeSet::new(),
            transitions: BTreeMap::new(),
        }
    }

    /// Registers a state name in the machine (`FSM::addState`).
    pub fn add_state(&mut self, state: impl Into<String>) {
        self.states.insert(state.into());
    }

    /// Registers a transition `(state1, event) -> (state2, cmd)` (`FSM::addTransition`).
    pub fn add_transition(
        &mut self,
        state1: impl Into<String>,
        event: impl Into<String>,
        state2: impl Into<String>,
        cmd: Option<C>,
    ) -> VlcResult<()> {
        let s1 = state1.into();
        let ev = event.into();
        let s2 = state2.into();
        if !self.states.contains(&s1) || !self.states.contains(&s2) {
            return Err(VlcError::InvalidArg(format!(
                "transition references unregistered state: {s1} -> {s2}"
            )));
        }
        self.transitions.insert((s1, ev), (s2, cmd));
        Ok(())
    }

    /// Returns the current state name (`FSM::getState`).
    pub fn get_state(&self) -> &str {
        &self.current_state
    }

    /// Forces the current state without executing a transition (`FSM::setState`).
    pub fn set_state(&mut self, state: impl AsRef<str>) -> VlcResult<()> {
        let s = state.as_ref();
        if !self.states.contains(s) {
            return Err(VlcError::InvalidArg(format!("unknown FSM state: {s}")));
        }
        self.current_state = s.to_owned();
        Ok(())
    }

    /// Looks up `(current_state, event)`, updates `current_state` if matched, and returns the callback.
    pub fn handle_transition(&mut self, event: &str) -> Option<C> {
        let key = (self.current_state.clone(), event.to_owned());
        let (next_state, cmd) = self.transitions.get(&key)?.clone();
        self.current_state = next_state;
        cmd
    }
}

/// Top-level skin window interface mirroring `TopWindow` methods used by `CtrlMove`.
pub trait TopWindow {
    /// Returns the window's current left coordinate (`TopWindow::getLeft`).
    fn get_left(&self) -> i32;

    /// Returns the window's current top coordinate (`TopWindow::getTop`).
    fn get_top(&self) -> i32;

    /// Moves the window to `(left, top)`.
    fn move_to(&mut self, left: i32, top: i32);
}

/// Window manager interface mirroring `WindowManager` methods used by `CtrlMove`.
pub trait WindowManager<W: TopWindow> {
    /// Begins an interactive move operation on `window` (`WindowManager::startMove`).
    fn start_move(&mut self, window: &mut W);

    /// Moves `window` to `(x, y)` during an active drag (`WindowManager::move`).
    fn move_window(&mut self, window: &mut W, x: i32, y: i32);

    /// Ends the current interactive move operation (`WindowManager::stopMove`).
    fn stop_move(&mut self);
}

/// Flat control contract mirroring `CtrlGeneric` / `CtrlFlat`.
pub trait CtrlFlat {
    /// Handles an incoming skin event (`CtrlGeneric::handleEvent`).
    fn handle_event(&mut self, event: &EvtGeneric);

    /// Returns `true` if `(x, y)` falls within the control (`CtrlGeneric::mouseOver`).
    fn mouse_over(&self, x: i32, y: i32) -> bool;

    /// Draws the control onto `image` (`CtrlGeneric::draw`).
    fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32);

    /// Binds the control to `layout` and `position` (`CtrlGeneric::setLayout`).
    fn set_layout(&mut self, layout: Option<GenericLayout>, position: Position);

    /// Detaches the control from its current layout (`CtrlGeneric::unsetLayout`).
    fn unset_layout(&mut self);

    /// Returns the current layout position, if set (`CtrlGeneric::getPosition`).
    fn get_position(&self) -> Option<&Position>;

    /// Notifies the control that its layout was resized (`CtrlGeneric::onResize`).
    fn on_resize(&mut self);

    /// Returns the custom RTTI control type string (`CtrlGeneric::getType`).
    fn get_type(&self) -> String;

    /// Returns the control's help text (`CtrlGeneric::getHelpText`).
    fn get_help_text(&self) -> &str {
        ""
    }

    /// Returns `true` if the control is currently visible (`CtrlGeneric::isVisible`).
    fn is_visible(&self) -> bool {
        true
    }
}

/// Concrete `TopWindow` implementation storing window origin and dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SkinTopWindow {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl SkinTopWindow {
    /// Creates a top-level window at `(left, top)` with size `(width, height)`.
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }
}

impl TopWindow for SkinTopWindow {
    fn get_left(&self) -> i32 {
        self.left
    }

    fn get_top(&self) -> i32 {
        self.top
    }

    fn move_to(&mut self, left: i32, top: i32) {
        self.left = left;
        self.top = top;
    }
}

/// Concrete `WindowManager` implementation tracking active drag state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SkinWindowManager {
    pub moving: bool,
    pub move_count: u64,
}

impl SkinWindowManager {
    /// Creates an idle `SkinWindowManager`.
    pub const fn new() -> Self {
        Self {
            moving: false,
            move_count: 0,
        }
    }
}

impl<W: TopWindow> WindowManager<W> for SkinWindowManager {
    fn start_move(&mut self, _window: &mut W) {
        self.moving = true;
    }

    fn move_window(&mut self, window: &mut W, x: i32, y: i32) {
        if self.moving {
            window.move_to(x, y);
            self.move_count = self.move_count.saturating_add(1);
        }
    }

    fn stop_move(&mut self) {
        self.moving = false;
    }
}

/// Concrete `CtrlFlat` implementation representing a rectangular flat control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlatControl {
    pub control_type: String,
    pub help: String,
    pub visible: Option<VarBool>,
    pub layout: Option<GenericLayout>,
    pub position: Option<Position>,
    pub received_events: Vec<String>,
    pub resize_count: u64,
}

impl FlatControl {
    /// Creates a flat control with the given RTTI type and help text.
    pub fn new(
        control_type: impl Into<String>,
        help: impl Into<String>,
        visible: Option<VarBool>,
    ) -> Self {
        Self {
            control_type: control_type.into(),
            help: help.into(),
            visible,
            layout: None,
            position: None,
            received_events: Vec::new(),
            resize_count: 0,
        }
    }
}

impl CtrlFlat for FlatControl {
    fn handle_event(&mut self, event: &EvtGeneric) {
        self.received_events.push(event.get_as_string().to_owned());
    }

    fn mouse_over(&self, x: i32, y: i32) -> bool {
        self.position.is_some_and(|pos| pos.contains(x, y))
    }

    fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        if self.is_visible() {
            image.record_draw(x_dest, y_dest, w, h);
        }
    }

    fn set_layout(&mut self, layout: Option<GenericLayout>, position: Position) {
        self.layout = layout;
        self.position = Some(position);
    }

    fn unset_layout(&mut self) {
        self.layout = None;
        self.position = None;
    }

    fn get_position(&self) -> Option<&Position> {
        self.position.as_ref()
    }

    fn on_resize(&mut self) {
        self.resize_count = self.resize_count.saturating_add(1);
    }

    fn get_type(&self) -> String {
        self.control_type.clone()
    }

    fn get_help_text(&self) -> &str {
        &self.help
    }

    fn is_visible(&self) -> bool {
        self.visible.as_ref().is_none_or(VarBool::get)
    }
}

/// Control decorator for moving top-level skin windows (`CtrlMove`).
///
/// Wraps a decorated `CtrlFlat`, intercepting mouse down/motion/up transitions
/// through a finite state machine to drag the associated `TopWindow` via
/// `WindowManager`, while delegating rendering, hit-testing, layout, resize,
/// and events to the inner control.
#[derive(Debug, Clone)]
pub struct CtrlMove<C, W, M>
where
    C: CtrlFlat,
    W: TopWindow,
    M: WindowManager<W>,
{
    fsm: Fsm<CtrlMoveCallback>,
    window_manager: M,
    ctrl: C,
    window: W,
    last_event: Option<EvtGeneric>,
    x_pos: i32,
    y_pos: i32,
    layout: Option<GenericLayout>,
    position: Option<Position>,
    help: String,
    visible: Option<VarBool>,
    mouse_captured: bool,
}

impl<C, W, M> CtrlMove<C, W, M>
where
    C: CtrlFlat,
    W: TopWindow,
    M: WindowManager<W>,
{
    /// Constructs a new `CtrlMove` decorator and initializes its `"still"` / `"moving"` FSM.
    pub fn new(
        window_manager: M,
        ctrl: C,
        window: W,
        help: impl Into<String>,
        visible: Option<VarBool>,
    ) -> Self {
        let mut fsm = Fsm::new();
        fsm.add_state(STATE_MOVING);
        fsm.add_state(STATE_STILL);

        // The states were just registered above, so these transitions are infallible.
        let _ = fsm.add_transition(
            STATE_MOVING,
            EVENT_MOUSE_LEFT_UP,
            STATE_STILL,
            Some(CtrlMoveCallback::MovingStill),
        );
        let _ = fsm.add_transition(
            STATE_STILL,
            EVENT_MOUSE_LEFT_DOWN,
            STATE_MOVING,
            Some(CtrlMoveCallback::StillMoving),
        );
        let _ = fsm.add_transition(
            STATE_MOVING,
            EVENT_MOTION,
            STATE_MOVING,
            Some(CtrlMoveCallback::MovingMoving),
        );
        let _ = fsm.set_state(STATE_STILL);

        Self {
            fsm,
            window_manager,
            ctrl,
            window,
            last_event: None,
            x_pos: 0,
            y_pos: 0,
            layout: None,
            position: None,
            help: help.into(),
            visible,
            mouse_captured: false,
        }
    }

    /// Returns the current FSM state (`"still"` or `"moving"`).
    pub fn state(&self) -> &str {
        self.fsm.get_state()
    }

    /// Returns `true` if the control currently holds mouse capture.
    pub const fn is_mouse_captured(&self) -> bool {
        self.mouse_captured
    }

    /// Returns the anchor click coordinates `(m_xPos, m_yPos)` that began the current/last move.
    pub const fn anchor_pos(&self) -> (i32, i32) {
        (self.x_pos, self.y_pos)
    }

    /// Returns the most recently received event, if any (`m_pEvt`).
    pub fn last_event(&self) -> Option<&EvtGeneric> {
        self.last_event.as_ref()
    }

    /// Returns a shared reference to the decorated control (`m_rCtrl`).
    pub const fn control(&self) -> &C {
        &self.ctrl
    }

    /// Returns a mutable reference to the decorated control (`m_rCtrl`).
    pub fn control_mut(&mut self) -> &mut C {
        &mut self.ctrl
    }

    /// Returns a shared reference to the moved window (`m_rWindow`).
    pub const fn window(&self) -> &W {
        &self.window
    }

    /// Returns a mutable reference to the moved window (`m_rWindow`).
    pub fn window_mut(&mut self) -> &mut W {
        &mut self.window
    }

    /// Returns a shared reference to the window manager (`m_rWindowManager`).
    pub const fn window_manager(&self) -> &M {
        &self.window_manager
    }

    /// Returns a mutable reference to the window manager (`m_rWindowManager`).
    pub fn window_manager_mut(&mut self) -> &mut M {
        &mut self.window_manager
    }

    /// Handles an incoming event, updating the move FSM and forwarding to the inner control.
    pub fn handle_event(&mut self, event: &EvtGeneric) {
        self.last_event = Some(event.clone());
        if let Some(callback) = self.fsm.handle_transition(event.get_as_string()) {
            self.execute_callback(callback, event);
        }
        // Transmit the event to the decorated control, matching upstream ctrl_move.cpp.
        self.ctrl.handle_event(event);
    }

    /// Checks whether `(x, y)` is inside the decorated control.
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        self.ctrl.mouse_over(x, y)
    }

    /// Draws the decorated control on the given graphics surface.
    pub fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        self.ctrl.draw(image, x_dest, y_dest, w, h);
    }

    /// Sets the position and associated layout on both this control and the decorated control.
    pub fn set_layout(&mut self, layout: Option<GenericLayout>, position: Position) {
        self.layout = layout.clone();
        self.position = Some(position);
        self.ctrl.set_layout(layout, position);
    }

    /// Clears the layout on the decorated control and this control.
    pub fn unset_layout(&mut self) {
        self.ctrl.unset_layout();
        self.layout = None;
        self.position = None;
    }

    /// Returns the position of the decorated control in its layout, if any.
    pub fn get_position(&self) -> Option<&Position> {
        self.ctrl.get_position()
    }

    /// Forwards resize notification to the decorated control.
    pub fn on_resize(&mut self) {
        self.ctrl.on_resize();
    }

    /// Returns the RTTI type of the decorated control (`m_rCtrl.getType()`).
    pub fn get_type(&self) -> String {
        self.ctrl.get_type()
    }

    /// Captures mouse input in the associated layout (`CtrlGeneric::captureMouse`).
    fn capture_mouse(&mut self) {
        self.mouse_captured = true;
        if let Some(layout) = self.layout.as_mut() {
            layout.mouse_captured = true;
        }
    }

    /// Releases mouse input in the associated layout (`CtrlGeneric::releaseMouse`).
    fn release_mouse(&mut self) {
        self.mouse_captured = false;
        if let Some(layout) = self.layout.as_mut() {
            layout.mouse_captured = false;
        }
    }

    /// Executes the state-machine callback corresponding to `MovingMoving`, `StillMoving`, or `MovingStill`.
    fn execute_callback(&mut self, callback: CtrlMoveCallback, event: &EvtGeneric) {
        match callback {
            CtrlMoveCallback::StillMoving => {
                self.x_pos = event.get_x_pos();
                self.y_pos = event.get_y_pos();
                self.capture_mouse();
                self.window_manager.start_move(&mut self.window);
            }
            CtrlMoveCallback::MovingMoving => {
                let x_new_left = event
                    .get_x_pos()
                    .saturating_sub(self.x_pos)
                    .saturating_add(self.window.get_left());
                let y_new_top = event
                    .get_y_pos()
                    .saturating_sub(self.y_pos)
                    .saturating_add(self.window.get_top());
                self.window_manager
                    .move_window(&mut self.window, x_new_left, y_new_top);
            }
            CtrlMoveCallback::MovingStill => {
                self.release_mouse();
                self.window_manager.stop_move();
            }
        }
    }
}

impl<C, W, M> CtrlFlat for CtrlMove<C, W, M>
where
    C: CtrlFlat,
    W: TopWindow,
    M: WindowManager<W>,
{
    fn handle_event(&mut self, event: &EvtGeneric) {
        CtrlMove::handle_event(self, event);
    }

    fn mouse_over(&self, x: i32, y: i32) -> bool {
        CtrlMove::mouse_over(self, x, y)
    }

    fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        CtrlMove::draw(self, image, x_dest, y_dest, w, h);
    }

    fn set_layout(&mut self, layout: Option<GenericLayout>, position: Position) {
        CtrlMove::set_layout(self, layout, position);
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

    fn get_type(&self) -> String {
        CtrlMove::get_type(self)
    }

    fn get_help_text(&self) -> &str {
        &self.help
    }

    fn is_visible(&self) -> bool {
        self.visible.as_ref().is_none_or(VarBool::get)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_fsm_drags_window_and_restores_still_state() {
        let ctrl = FlatControl::new("image", "Drag window", None);
        let window = SkinTopWindow::new(100, 200, 640, 480);
        let wm = SkinWindowManager::new();
        let mut mover = CtrlMove::new(wm, ctrl, window, "Move handle", None);

        assert_eq!(mover.state(), STATE_STILL);
        assert!(!mover.is_mouse_captured());
        assert_eq!(mover.get_type(), "image");

        // Motion while still should not move the window.
        mover.handle_event(&EvtGeneric::motion(50, 60));
        assert_eq!(mover.state(), STATE_STILL);
        assert_eq!((mover.window().get_left(), mover.window().get_top()), (100, 200));

        // Left button down enters "moving", captures mouse, records anchor (20, 30).
        mover.handle_event(&EvtGeneric::mouse_left_down(20, 30));
        assert_eq!(mover.state(), STATE_MOVING);
        assert!(mover.is_mouse_captured());
        assert!(mover.window_manager().moving);
        assert_eq!(mover.anchor_pos(), (20, 30));

        // Motion delta (+15, -10) shifts window from (100, 200) to (115, 190).
        mover.handle_event(&EvtGeneric::motion(35, 20));
        assert_eq!(mover.state(), STATE_MOVING);
        assert_eq!((mover.window().get_left(), mover.window().get_top()), (115, 190));

        // Left button up returns to "still" and releases mouse capture.
        mover.handle_event(&EvtGeneric::mouse_left_up(35, 20));
        assert_eq!(mover.state(), STATE_STILL);
        assert!(!mover.is_mouse_captured());
        assert!(!mover.window_manager().moving);

        // Events are forwarded to the decorated control.
        assert_eq!(
            mover.control().received_events,
            vec![
                EVENT_MOTION,
                EVENT_MOUSE_LEFT_DOWN,
                EVENT_MOTION,
                EVENT_MOUSE_LEFT_UP
            ]
        );
    }

    #[test]
    fn layout_hit_testing_draw_and_resize_delegate_to_decorated_control() {
        let ctrl = FlatControl::new("panel", "Inner", Some(VarBool::new("vis", true)));
        let mut mover = CtrlMove::new(
            SkinWindowManager::new(),
            ctrl,
            SkinTopWindow::new(0, 0, 320, 240),
            "Outer",
            None,
        );

        let pos = Position::new(10, 20, 100, 40);
        mover.set_layout(Some(GenericLayout::new(1, 320, 240)), pos);
        assert_eq!(mover.get_position(), Some(&pos));
        assert!(mover.mouse_over(10, 20));
        assert!(mover.mouse_over(109, 59));
        assert!(!mover.mouse_over(110, 60));

        let mut gfx = OSGraphics::new(320, 240);
        mover.draw(&mut gfx, 10, 20, 100, 40);
        assert_eq!(
            gfx.draw_calls,
            vec![DrawRect {
                x_dest: 10,
                y_dest: 20,
                w: 100,
                h: 40,
            }]
        );

        mover.on_resize();
        assert_eq!(mover.control().resize_count, 1);

        mover.unset_layout();
        assert_eq!(mover.get_position(), None);
        assert!(!mover.mouse_over(15, 25));
    }

    #[test]
    fn fsm_rejects_unregistered_states_and_transitions() {
        let mut fsm: Fsm<CtrlMoveCallback> = Fsm::new();
        fsm.add_state(STATE_STILL);
        assert!(fsm
            .add_transition(
                STATE_STILL,
                EVENT_MOUSE_LEFT_DOWN,
                STATE_MOVING,
                Some(CtrlMoveCallback::StillMoving),
            )
            .is_err());
        assert!(fsm.set_state("nonexistent").is_err());
        assert_eq!(
            CtrlMoveCallback::MovingMoving.command_type(),
            CMD_MOVING_MOVING
        );
    }
}
