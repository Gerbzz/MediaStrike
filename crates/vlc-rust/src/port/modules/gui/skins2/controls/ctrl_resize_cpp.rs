//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_resize.cpp`
//! (and its companion interface `modules/gui/skins2/controls/ctrl_resize.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/controls/ctrl_resize.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later)

use crate::prelude::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// FSM state name when the pointer is outside the resize handle (`"out"`).
pub const STATE_OUT: &str = "out";
/// FSM state name when the pointer is hovering over the handle (`"still"`).
pub const STATE_STILL: &str = "still";
/// FSM state name while actively dragging to resize (`"resize"`).
pub const STATE_RESIZE: &str = "resize";

/// Trigger event string when the pointer enters the control (`"enter"`).
pub const EVT_ENTER: &str = "enter";
/// Trigger event string when the pointer leaves the control (`"leave"`).
pub const EVT_LEAVE: &str = "leave";
/// Trigger event string when the pointer moves (`"motion"`).
pub const EVT_MOTION: &str = "motion";
/// Trigger event string for releasing the left mouse button (`"mouse:left:up:none"`).
pub const EVT_MOUSE_LEFT_UP: &str = "mouse:left:up:none";
/// Trigger event string for pressing the left mouse button (`"mouse:left:down:none"`).
pub const EVT_MOUSE_LEFT_DOWN: &str = "mouse:left:down:none";

/// Command type string returned by `CmdResize::getType()` (`"resize"`).
pub const CMD_TYPE_RESIZE: &str = "resize";

/// Opaque interface handle token corresponding to `intf_thread_t *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct SkinIntfId(pub usize);

impl SkinIntfId {
    /// Creates an interface handle identifier from a raw numeric token.
    pub const fn new(id: usize) -> Self {
        Self(id)
    }

    /// Returns the underlying numeric token.
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

/// Resize direction enum mirroring `WindowManager::Direction_t`
/// from `modules/gui/skins2/src/window_manager.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ResizeDirection {
    /// East edge resize (`kResizeE`).
    ResizeE,
    /// South-East corner resize (`kResizeSE`).
    ResizeSE,
    /// South edge resize (`kResizeS`).
    ResizeS,
    /// No active resize direction (`kNone`).
    #[default]
    None,
}

/// OS cursor shapes mirroring `OSFactory::CursorType_t`
/// from `modules/gui/skins2/src/os_factory.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CursorType {
    /// Standard arrow cursor (`kDefaultArrow`).
    #[default]
    DefaultArrow,
    /// North-South vertical resize cursor (`kResizeNS`).
    ResizeNS,
    /// West-East horizontal resize cursor (`kResizeWE`).
    ResizeWE,
    /// North-West to South-East diagonal resize cursor (`kResizeNWSE`).
    ResizeNWSE,
    /// North-East to South-West diagonal resize cursor (`kResizeNESW`).
    ResizeNESW,
    /// Hidden cursor (`kNoCursor`).
    NoCursor,
}

/// Control bounding rectangle mirroring `Position` from `utils/position.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ResizePosition {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl ResizePosition {
    /// Creates a validated control position rectangle.
    ///
    /// Returns [`VlcError::InvalidArg`] if `width` or `height` is negative.
    pub fn new(left: i32, top: i32, width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "control dimensions must be non-negative, got {width}x{height}"
            )));
        }
        Ok(Self {
            left,
            top,
            width,
            height,
        })
    }

    /// Returns `true` if `(x, y)` lies within `[left, left + width) x [top, top + height)`.
    pub const fn contains(&self, x: i32, y: i32) -> bool {
        if self.width <= 0 || self.height <= 0 {
            return false;
        }
        let right = self.left.saturating_add(self.width);
        let bottom = self.top.saturating_add(self.height);
        x >= self.left && x < right && y >= self.top && y < bottom
    }
}

/// Skins2 UI event payload passed to `CtrlResize::handle_event`.
///
/// Mirrors `EvtGeneric`, `EvtMouse`, and `EvtMotion` in `modules/gui/skins2/events/`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ResizeEvent {
    /// Generic non-positional event (e.g., `"enter"`, `"leave"`).
    Generic { event_str: String },
    /// Mouse button event (`EvtMouse`) carrying `(x_pos, y_pos)` and event string.
    Mouse {
        event_str: String,
        x_pos: i32,
        y_pos: i32,
    },
    /// Pointer motion event (`EvtMotion`) carrying `(x_pos, y_pos)` and event string.
    Motion {
        event_str: String,
        x_pos: i32,
        y_pos: i32,
    },
}

impl ResizeEvent {
    /// Constructs a generic event (`EvtGeneric`).
    pub fn generic(event_str: impl Into<String>) -> Self {
        Self::Generic {
            event_str: event_str.into(),
        }
    }

    /// Constructs a mouse button event (`EvtMouse`).
    pub fn mouse(event_str: impl Into<String>, x_pos: i32, y_pos: i32) -> Self {
        Self::Mouse {
            event_str: event_str.into(),
            x_pos,
            y_pos,
        }
    }

    /// Constructs a pointer motion event (`EvtMotion`).
    pub fn motion(x_pos: i32, y_pos: i32) -> Self {
        Self::Motion {
            event_str: EVT_MOTION.to_string(),
            x_pos,
            y_pos,
        }
    }

    /// Returns the skins2 event string (`EvtGeneric::getAsString()`).
    pub fn as_str(&self) -> &str {
        match self {
            Self::Generic { event_str }
            | Self::Mouse { event_str, .. }
            | Self::Motion { event_str, .. } => event_str,
        }
    }

    /// Returns `(x_pos, y_pos)` for mouse or motion events.
    pub const fn coords(&self) -> Option<(i32, i32)> {
        match *self {
            Self::Mouse { x_pos, y_pos, .. } | Self::Motion { x_pos, y_pos, .. } => {
                Some((x_pos, y_pos))
            }
            Self::Generic { .. } => None,
        }
    }
}

/// Callback actions bound to the `CtrlResize` finite state machine.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ResizeTransitionAction {
    /// `CtrlResize::CmdOutStill::execute` (`"out"` + `"enter"` -> `"still"`).
    OutStill,
    /// `CtrlResize::CmdStillOut::execute` (`"still"` + `"leave"` -> `"out"`).
    StillOut,
    /// `CtrlResize::CmdStillStill::execute` (`"still"` + `"motion"` -> `"still"`).
    StillStill,
    /// `CtrlResize::CmdStillResize::execute` (`"still"` + `"mouse:left:down:none"` -> `"resize"`).
    StillResize,
    /// `CtrlResize::CmdResizeStill::execute` (`"resize"` + `"mouse:left:up:none"` -> `"still"`).
    ResizeStill,
    /// `CtrlResize::CmdResizeResize::execute` (`"resize"` + `"motion"` -> `"resize"`).
    ResizeResize,
}

/// Finite State Machine mirroring `FSM` from `modules/gui/skins2/utils/fsm.hpp`.
#[derive(Debug, Clone)]
pub struct ResizeFsm {
    intf: Option<SkinIntfId>,
    current_state: String,
    states: BTreeSet<String>,
    transitions: BTreeMap<(String, String), (String, Option<ResizeTransitionAction>)>,
}

impl ResizeFsm {
    /// Creates an empty FSM associated with `intf`.
    pub fn new(intf: Option<SkinIntfId>) -> Self {
        Self {
            intf,
            current_state: String::new(),
            states: BTreeSet::new(),
            transitions: BTreeMap::new(),
        }
    }

    /// Returns the owning interface token.
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.intf
    }

    /// Registers a state name (`FSM::addState`).
    pub fn add_state(&mut self, state: impl Into<String>) {
        self.states.insert(state.into());
    }

    /// Registers a transition `(state1, event) -> (state2, action)` (`FSM::addTransition`).
    pub fn add_transition(
        &mut self,
        state1: impl Into<String>,
        event: impl Into<String>,
        state2: impl Into<String>,
        action: Option<ResizeTransitionAction>,
    ) {
        self.transitions
            .insert((state1.into(), event.into()), (state2.into(), action));
    }

    /// Returns the current state name (`FSM::getState`).
    pub fn get_state(&self) -> &str {
        &self.current_state
    }

    /// Sets the current state directly (`FSM::setState`).
    pub fn set_state(&mut self, state: impl Into<String>) -> VlcResult<()> {
        let next = state.into();
        if !self.states.contains(&next) {
            return Err(VlcError::InvalidArg(format!("unknown FSM state: {next}")));
        }
        self.current_state = next;
        Ok(())
    }

    /// Evaluates a transition for `event` from the current state (`FSM::handleTransition`).
    ///
    /// Returns the associated [`ResizeTransitionAction`] if a transition matched.
    pub fn handle_transition(&mut self, event: &str) -> Option<ResizeTransitionAction> {
        let key = (self.current_state.clone(), event.to_string());
        if let Some((next_state, action)) = self.transitions.get(&key).cloned() {
            if self.states.contains(&next_state) {
                self.current_state = next_state;
            }
            return action;
        }
        None
    }
}

/// Asynchronous resize command mirroring `CmdResize` from `commands/cmd_resize.hpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CmdResize {
    pub intf: Option<SkinIntfId>,
    pub layout_id: usize,
    pub width: i32,
    pub height: i32,
}

impl CmdResize {
    /// Creates a new resize command (`CmdResize`).
    pub const fn new(
        intf: Option<SkinIntfId>,
        layout_id: usize,
        width: i32,
        height: i32,
    ) -> Self {
        Self {
            intf,
            layout_id,
            width,
            height,
        }
    }

    /// Returns the upstream command type identifier (`"resize"`).
    pub const fn get_type(&self) -> &'static str {
        CMD_TYPE_RESIZE
    }
}

/// Asynchronous command queue mirroring `AsyncQueue` for `CmdResize` coalescing.
///
/// Upstream `CtrlResize::CmdResizeResize::execute` pushes `CmdResize` to `AsyncQueue`
/// so duplicate resize commands for the same layout can be trashed/coalesced.
#[derive(Debug, Clone, Default)]
pub struct ResizeAsyncQueue {
    queue: VecDeque<CmdResize>,
}

impl ResizeAsyncQueue {
    /// Creates an empty asynchronous command queue.
    pub fn new() -> Self {
        Self::default()
    }

    /// Pushes a `CmdResize`, replacing any existing queued `CmdResize` for the same
    /// `layout_id` so stale intermediate resize events are trashed (matching upstream `AsyncQueue`).
    pub fn push_coalesced(&mut self, cmd: CmdResize) {
        self.queue.retain(|existing| existing.layout_id != cmd.layout_id);
        self.queue.push_back(cmd);
    }

    /// Pushes a `CmdResize` without coalescing.
    pub fn push_raw(&mut self, cmd: CmdResize) {
        self.queue.push_back(cmd);
    }

    /// Pops the next queued command.
    pub fn pop(&mut self) -> Option<CmdResize> {
        self.queue.pop_front()
    }

    /// Returns the number of pending commands in the queue.
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// Returns `true` if no commands are queued.
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

/// Minimal graphics surface abstraction matching `OSGraphics` in `CtrlResize::draw`.
pub trait ResizeGraphicsTarget {
    /// Blits/draws the control region `(x_dest, y_dest, w, h)`.
    fn draw_region(&mut self, x_dest: i32, y_dest: i32, w: i32, h: i32);
}

/// Decorated flat control interface (`CtrlFlat &m_rCtrl`) wrapped by `CtrlResize`.
pub trait DecoratedFlatCtrl {
    /// Checks whether `(x, y)` is over the decorated control (`mouseOver`).
    fn mouse_over(&self, x: i32, y: i32) -> bool;

    /// Draws the decorated control (`draw`).
    fn draw(
        &mut self,
        image: &mut dyn ResizeGraphicsTarget,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
    );

    /// Sets the layout and position on the decorated control (`setLayout`).
    fn set_layout(&mut self, layout_id: usize, position: ResizePosition);

    /// Detaches the decorated control from its layout (`unsetLayout`).
    fn unset_layout(&mut self);

    /// Returns the position of the decorated control in its layout (`getPosition`).
    fn get_position(&self) -> Option<&ResizePosition>;

    /// Notifies the decorated control of a resize (`onResize`).
    fn on_resize(&mut self);

    /// Forwards a skins2 event to the decorated control (`handleEvent`).
    fn handle_event(&mut self, event: &ResizeEvent);

    /// Returns the custom RTTI type string (`getType`).
    fn get_type(&self) -> &str;
}

/// Layout abstraction (`GenericLayout &m_rLayout`) resized by `CtrlResize`.
pub trait ResizeLayout {
    /// Stable identifier for this layout.
    fn layout_id(&self) -> usize;

    /// Current layout width (`getWidth()`).
    fn get_width(&self) -> i32;

    /// Current layout height (`getHeight()`).
    fn get_height(&self) -> i32;
}

/// Window manager abstraction (`WindowManager &m_rWindowManager`).
pub trait ResizeWindowManager {
    /// Begins an interactive resize (`startResize(rLayout, direction)`).
    fn start_resize(&mut self, layout_id: usize, direction: ResizeDirection);

    /// Ends the current interactive resize (`stopResize()`).
    fn stop_resize(&mut self);
}

/// OS cursor sink abstraction (`OSFactory::instance(pIntf)->changeCursor(...)`).
pub trait ResizeCursorSink {
    /// Changes the active pointer cursor (`changeCursor`).
    fn change_cursor(&mut self, cursor: CursorType);
}

/// Mouse capture sink abstraction (`captureMouse` / `releaseMouse` on `CtrlGeneric`).
pub trait MouseCaptureSink {
    /// Captures pointer input when resizing starts (`captureMouse`).
    fn capture_mouse(&mut self);

    /// Releases pointer capture when resizing ends (`releaseMouse`).
    fn release_mouse(&mut self);
}

/// Environment bundle passed during `CtrlResize::handle_event` execution.
pub struct ResizeContext<'a, WM, L, C, M>
where
    WM: ResizeWindowManager,
    L: ResizeLayout,
    C: ResizeCursorSink,
    M: MouseCaptureSink,
{
    pub window_manager: &'a mut WM,
    pub layout: &'a L,
    pub cursor_sink: &'a mut C,
    pub mouse_capture: &'a mut M,
    pub async_queue: &'a mut ResizeAsyncQueue,
}

/// Control decorator for resizing windows (`class CtrlResize: public CtrlFlat`).
///
/// Faithfully ports `modules/gui/skins2/controls/ctrl_resize.cpp`:
/// - Initializes a 3-state FSM (`"out"`, `"still"`, `"resize"`) starting in `"still"`.
/// - Registers all 6 state transitions for hover cursor feedback and drag-resizing.
/// - Delegates `mouseOver`, `draw`, `setLayout`, `unsetLayout`, `getPosition`,
///   `onResize`, and `getType` to the decorated `CtrlFlat`.
/// - Emits coalesced `CmdResize` commands onto `AsyncQueue` during `"resize"` motion.
#[derive(Debug, Clone)]
pub struct CtrlResize<Ctrl> {
    intf: Option<SkinIntfId>,
    help: String,
    visible: Option<bool>,
    layout_id: Option<usize>,
    position: Option<ResizePosition>,
    fsm: ResizeFsm,
    ctrl: Ctrl,
    last_event: Option<ResizeEvent>,
    x_pos: i32,
    y_pos: i32,
    direction: ResizeDirection,
    width: i32,
    height: i32,
}

impl<Ctrl> CtrlResize<Ctrl>
where
    Ctrl: DecoratedFlatCtrl,
{
    /// Constructs a `CtrlResize` decorator mirroring `CtrlResize::CtrlResize(...)`.
    pub fn new(
        intf: Option<SkinIntfId>,
        ctrl: Ctrl,
        help: impl Into<String>,
        visible: Option<bool>,
        direction: ResizeDirection,
    ) -> Self {
        let mut fsm = ResizeFsm::new(intf);

        // States
        fsm.add_state(STATE_OUT);
        fsm.add_state(STATE_STILL);
        fsm.add_state(STATE_RESIZE);

        // Transitions
        fsm.add_transition(
            STATE_OUT,
            EVT_ENTER,
            STATE_STILL,
            Some(ResizeTransitionAction::OutStill),
        );
        fsm.add_transition(
            STATE_STILL,
            EVT_LEAVE,
            STATE_OUT,
            Some(ResizeTransitionAction::StillOut),
        );
        fsm.add_transition(
            STATE_STILL,
            EVT_MOTION,
            STATE_STILL,
            Some(ResizeTransitionAction::StillStill),
        );
        fsm.add_transition(
            STATE_RESIZE,
            EVT_MOUSE_LEFT_UP,
            STATE_STILL,
            Some(ResizeTransitionAction::ResizeStill),
        );
        fsm.add_transition(
            STATE_STILL,
            EVT_MOUSE_LEFT_DOWN,
            STATE_RESIZE,
            Some(ResizeTransitionAction::StillResize),
        );
        fsm.add_transition(
            STATE_RESIZE,
            EVT_MOTION,
            STATE_RESIZE,
            Some(ResizeTransitionAction::ResizeResize),
        );

        let _ = fsm.set_state(STATE_STILL);

        Self {
            intf,
            help: help.into(),
            visible,
            layout_id: None,
            position: None,
            fsm,
            ctrl,
            last_event: None,
            x_pos: 0,
            y_pos: 0,
            direction,
            width: 0,
            height: 0,
        }
    }

    /// Maps a [`ResizeDirection`] to its [`CursorType`] (`CtrlResize::changeCursor`).
    pub const fn cursor_for_direction(direction: ResizeDirection) -> CursorType {
        match direction {
            ResizeDirection::None => CursorType::DefaultArrow,
            ResizeDirection::ResizeSE => CursorType::ResizeNWSE,
            ResizeDirection::ResizeS => CursorType::ResizeNS,
            ResizeDirection::ResizeE => CursorType::ResizeWE,
        }
    }

    /// Updates the OS cursor via `cursor_sink` based on `direction` (`CtrlResize::changeCursor`).
    pub fn change_cursor<C: ResizeCursorSink>(&self, cursor_sink: &mut C, direction: ResizeDirection) {
        cursor_sink.change_cursor(Self::cursor_for_direction(direction));
    }

    /// Returns the owning interface token (`getIntf()`).
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.intf
    }

    /// Returns the help text (`getHelpText()`).
    pub fn get_help_text(&self) -> &str {
        &self.help
    }

    /// Returns `true` if visible (`isVisible()`).
    pub const fn is_visible(&self) -> bool {
        match self.visible {
            Some(v) => v,
            None => true,
        }
    }

    /// Updates the visibility override, if any.
    pub fn set_visible(&mut self, visible: Option<bool>) {
        self.visible = visible;
    }

    /// Returns the current FSM state string (`"out"`, `"still"`, or `"resize"`).
    pub fn fsm_state(&self) -> &str {
        self.fsm.get_state()
    }

    /// Returns the configured resize direction (`m_direction`).
    pub const fn direction(&self) -> ResizeDirection {
        self.direction
    }

    /// Returns the anchor click coordinates `(m_xPos, m_yPos)` recorded at drag start.
    pub const fn drag_origin(&self) -> (i32, i32) {
        (self.x_pos, self.y_pos)
    }

    /// Returns the pre-resize layout dimensions `(m_width, m_height)` captured at drag start.
    pub const fn initial_layout_size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    /// Returns a reference to the decorated control (`m_rCtrl`).
    pub const fn decorated(&self) -> &Ctrl {
        &self.ctrl
    }

    /// Returns a mutable reference to the decorated control (`m_rCtrl`).
    pub fn decorated_mut(&mut self) -> &mut Ctrl {
        &mut self.ctrl
    }

    /// Checks whether `(x, y)` lies inside the decorated control (`CtrlResize::mouseOver`).
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        self.ctrl.mouse_over(x, y)
    }

    /// Draws the decorated control onto `image` (`CtrlResize::draw`).
    pub fn draw(
        &mut self,
        image: &mut dyn ResizeGraphicsTarget,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
    ) {
        self.ctrl.draw(image, x_dest, y_dest, w, h);
    }

    /// Sets the layout and position on both this control and the decorated control
    /// (`CtrlResize::setLayout`).
    pub fn set_layout(&mut self, layout_id: usize, position: ResizePosition) {
        self.layout_id = Some(layout_id);
        self.position = Some(position);
        self.ctrl.set_layout(layout_id, position);
    }

    /// Detaches the decorated control and this control from the layout
    /// (`CtrlResize::unsetLayout`).
    pub fn unset_layout(&mut self) {
        self.ctrl.unset_layout();
        self.layout_id = None;
        self.position = None;
    }

    /// Returns the position of the decorated control in its layout (`CtrlResize::getPosition`).
    pub fn get_position(&self) -> Option<&ResizePosition> {
        self.ctrl.get_position()
    }

    /// Forwards resize notification to the decorated control (`CtrlResize::onResize`).
    pub fn on_resize(&mut self) {
        self.ctrl.on_resize();
    }

    /// Returns the custom RTTI type of the decorated control (`CtrlResize::getType`).
    pub fn get_type(&self) -> &str {
        self.ctrl.get_type()
    }

    /// Handles a skins2 UI event (`CtrlResize::handleEvent`), returning an error if
    /// a positional transition (`StillResize` / `ResizeResize`) received an event
    /// without mouse/motion coordinates.
    pub fn try_handle_event<WM, L, C, M>(
        &mut self,
        event: &ResizeEvent,
        ctx: &mut ResizeContext<'_, WM, L, C, M>,
    ) -> VlcResult<()>
    where
        WM: ResizeWindowManager,
        L: ResizeLayout,
        C: ResizeCursorSink,
        M: MouseCaptureSink,
    {
        self.last_event = Some(event.clone());
        let prev_state = self.fsm.get_state().to_string();
        let action = self.fsm.handle_transition(event.as_str());

        let result = match action {
            Some(ResizeTransitionAction::OutStill) => {
                self.change_cursor(ctx.cursor_sink, self.direction);
                Ok(())
            }
            Some(ResizeTransitionAction::StillOut) => {
                self.change_cursor(ctx.cursor_sink, ResizeDirection::None);
                Ok(())
            }
            Some(ResizeTransitionAction::StillStill) => {
                self.change_cursor(ctx.cursor_sink, self.direction);
                Ok(())
            }
            Some(ResizeTransitionAction::StillResize) => {
                if let Some((x, y)) = event.coords() {
                    self.change_cursor(ctx.cursor_sink, self.direction);
                    self.x_pos = x;
                    self.y_pos = y;
                    ctx.mouse_capture.capture_mouse();
                    self.width = ctx.layout.get_width();
                    self.height = ctx.layout.get_height();
                    ctx.window_manager
                        .start_resize(ctx.layout.layout_id(), self.direction);
                    Ok(())
                } else {
                    let _ = self.fsm.set_state(prev_state);
                    Err(VlcError::InvalidArg(
                        "StillResize requires mouse coordinates".to_string(),
                    ))
                }
            }
            Some(ResizeTransitionAction::ResizeStill) => {
                self.change_cursor(ctx.cursor_sink, ResizeDirection::None);
                ctx.mouse_capture.release_mouse();
                ctx.window_manager.stop_resize();
                Ok(())
            }
            Some(ResizeTransitionAction::ResizeResize) => {
                if let Some((x, y)) = event.coords() {
                    self.change_cursor(ctx.cursor_sink, self.direction);
                    let new_width = self.width.saturating_add(x.saturating_sub(self.x_pos));
                    let new_height = self.height.saturating_add(y.saturating_sub(self.y_pos));
                    let cmd = CmdResize::new(
                        self.intf,
                        ctx.layout.layout_id(),
                        new_width,
                        new_height,
                    );
                    ctx.async_queue.push_coalesced(cmd);
                    Ok(())
                } else {
                    let _ = self.fsm.set_state(prev_state);
                    Err(VlcError::InvalidArg(
                        "ResizeResize requires motion coordinates".to_string(),
                    ))
                }
            }
            None => Ok(()),
        };

        // Transmit the event to the decorated control
        self.ctrl.handle_event(event);
        result
    }

    /// Handles a skins2 UI event (`CtrlResize::handleEvent`), ignoring any malformed
    /// non-positional event while still forwarding to the decorated control.
    pub fn handle_event<WM, L, C, M>(
        &mut self,
        event: &ResizeEvent,
        ctx: &mut ResizeContext<'_, WM, L, C, M>,
    ) where
        WM: ResizeWindowManager,
        L: ResizeLayout,
        C: ResizeCursorSink,
        M: MouseCaptureSink,
    {
        let _ = self.try_handle_event(event, ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockFlatCtrl {
        pos: Option<ResizePosition>,
        layout_id: Option<usize>,
        draws: Vec<(i32, i32, i32, i32)>,
        forwarded_events: Vec<String>,
        resize_count: usize,
        ctrl_type: &'static str,
    }

    impl MockFlatCtrl {
        fn new(ctrl_type: &'static str) -> Self {
            Self {
                ctrl_type,
                ..Self::default()
            }
        }
    }

    impl DecoratedFlatCtrl for MockFlatCtrl {
        fn mouse_over(&self, x: i32, y: i32) -> bool {
            self.pos.as_ref().is_some_and(|p| p.contains(x, y))
        }

        fn draw(
            &mut self,
            image: &mut dyn ResizeGraphicsTarget,
            x_dest: i32,
            y_dest: i32,
            w: i32,
            h: i32,
        ) {
            self.draws.push((x_dest, y_dest, w, h));
            image.draw_region(x_dest, y_dest, w, h);
        }

        fn set_layout(&mut self, layout_id: usize, position: ResizePosition) {
            self.layout_id = Some(layout_id);
            self.pos = Some(position);
        }

        fn unset_layout(&mut self) {
            self.layout_id = None;
            self.pos = None;
        }

        fn get_position(&self) -> Option<&ResizePosition> {
            self.pos.as_ref()
        }

        fn on_resize(&mut self) {
            self.resize_count += 1;
        }

        fn handle_event(&mut self, event: &ResizeEvent) {
            self.forwarded_events.push(event.as_str().to_string());
        }

        fn get_type(&self) -> &str {
            self.ctrl_type
        }
    }

    #[derive(Default)]
    struct MockGraphics {
        regions: Vec<(i32, i32, i32, i32)>,
    }

    impl ResizeGraphicsTarget for MockGraphics {
        fn draw_region(&mut self, x_dest: i32, y_dest: i32, w: i32, h: i32) {
            self.regions.push((x_dest, y_dest, w, h));
        }
    }

    struct MockLayout {
        id: usize,
        width: i32,
        height: i32,
    }

    impl ResizeLayout for MockLayout {
        fn layout_id(&self) -> usize {
            self.id
        }

        fn get_width(&self) -> i32 {
            self.width
        }

        fn get_height(&self) -> i32 {
            self.height
        }
    }

    #[derive(Default)]
    struct MockWindowManager {
        started: Vec<(usize, ResizeDirection)>,
        stopped: usize,
    }

    impl ResizeWindowManager for MockWindowManager {
        fn start_resize(&mut self, layout_id: usize, direction: ResizeDirection) {
            self.started.push((layout_id, direction));
        }

        fn stop_resize(&mut self) {
            self.stopped += 1;
        }
    }

    #[derive(Default)]
    struct MockCursorSink {
        history: Vec<CursorType>,
    }

    impl ResizeCursorSink for MockCursorSink {
        fn change_cursor(&mut self, cursor: CursorType) {
            self.history.push(cursor);
        }
    }

    #[derive(Default)]
    struct MockMouseCapture {
        captures: usize,
        releases: usize,
    }

    impl MouseCaptureSink for MockMouseCapture {
        fn capture_mouse(&mut self) {
            self.captures += 1;
        }

        fn release_mouse(&mut self) {
            self.releases += 1;
        }
    }

    #[test]
    fn cursor_mapping_matches_upstream_directions() {
        assert_eq!(
            CtrlResize::<MockFlatCtrl>::cursor_for_direction(ResizeDirection::None),
            CursorType::DefaultArrow
        );
        assert_eq!(
            CtrlResize::<MockFlatCtrl>::cursor_for_direction(ResizeDirection::ResizeSE),
            CursorType::ResizeNWSE
        );
        assert_eq!(
            CtrlResize::<MockFlatCtrl>::cursor_for_direction(ResizeDirection::ResizeS),
            CursorType::ResizeNS
        );
        assert_eq!(
            CtrlResize::<MockFlatCtrl>::cursor_for_direction(ResizeDirection::ResizeE),
            CursorType::ResizeWE
        );
    }

    #[test]
    fn decorator_delegates_layout_hit_test_draw_and_rtti() {
        let mut resize = CtrlResize::new(
            Some(SkinIntfId::new(7)),
            MockFlatCtrl::new("image"),
            "Resize corner",
            None,
            ResizeDirection::ResizeSE,
        );

        assert_eq!(resize.fsm_state(), STATE_STILL);
        assert_eq!(resize.get_type(), "image");
        assert!(resize.is_visible());

        let pos = ResizePosition::new(100, 80, 16, 16).unwrap();
        resize.set_layout(42, pos);
        assert_eq!(resize.get_position(), Some(&pos));
        assert!(resize.mouse_over(100, 80));
        assert!(resize.mouse_over(115, 95));
        assert!(!resize.mouse_over(116, 95));

        let mut gfx = MockGraphics::default();
        resize.draw(&mut gfx, 100, 80, 16, 16);
        assert_eq!(gfx.regions, vec![(100, 80, 16, 16)]);

        resize.on_resize();
        assert_eq!(resize.decorated().resize_count, 1);

        resize.unset_layout();
        assert_eq!(resize.get_position(), None);
        assert!(!resize.mouse_over(105, 85));
    }

    #[test]
    fn fsm_drag_resize_lifecycle_and_async_coalescing() {
        let mut resize = CtrlResize::new(
            Some(SkinIntfId::new(1)),
            MockFlatCtrl::new("resize_handle"),
            "Resize",
            Some(true),
            ResizeDirection::ResizeSE,
        );

        let layout = MockLayout {
            id: 3,
            width: 300,
            height: 200,
        };
        let mut wm = MockWindowManager::default();
        let mut cursors = MockCursorSink::default();
        let mut mouse = MockMouseCapture::default();
        let mut queue = ResizeAsyncQueue::new();

        let mut ctx = ResizeContext {
            window_manager: &mut wm,
            layout: &layout,
            cursor_sink: &mut cursors,
            mouse_capture: &mut mouse,
            async_queue: &mut queue,
        };

        // Leave -> Out -> Enter -> Still -> Motion -> Still
        resize.handle_event(&ResizeEvent::generic(EVT_LEAVE), &mut ctx);
        assert_eq!(resize.fsm_state(), STATE_OUT);
        resize.handle_event(&ResizeEvent::generic(EVT_ENTER), &mut ctx);
        assert_eq!(resize.fsm_state(), STATE_STILL);
        resize.handle_event(&ResizeEvent::motion(10, 10), &mut ctx);
        assert_eq!(resize.fsm_state(), STATE_STILL);

        // Start drag at (50, 60)
        resize.handle_event(
            &ResizeEvent::mouse(EVT_MOUSE_LEFT_DOWN, 50, 60),
            &mut ctx,
        );
        assert_eq!(resize.fsm_state(), STATE_RESIZE);
        assert_eq!(resize.drag_origin(), (50, 60));
        assert_eq!(resize.initial_layout_size(), (300, 200));

        // Multiple motion events coalesce into a single pending CmdResize
        resize.handle_event(&ResizeEvent::motion(65, 70), &mut ctx);
        resize.handle_event(&ResizeEvent::motion(80, 95), &mut ctx);
        assert_eq!(resize.fsm_state(), STATE_RESIZE);
        assert_eq!(ctx.async_queue.len(), 1);

        let cmd = ctx.async_queue.pop().unwrap();
        assert_eq!(cmd.get_type(), CMD_TYPE_RESIZE);
        assert_eq!(cmd.layout_id, 3);
        assert_eq!(cmd.width, 330);
        assert_eq!(cmd.height, 235);

        // Release mouse button ends resize
        resize.handle_event(
            &ResizeEvent::mouse(EVT_MOUSE_LEFT_UP, 80, 95),
            &mut ctx,
        );
        assert_eq!(resize.fsm_state(), STATE_STILL);

        assert_eq!(wm.started, vec![(3, ResizeDirection::ResizeSE)]);
        assert_eq!(wm.stopped, 1);
        assert_eq!(mouse.captures, 1);
        assert_eq!(mouse.releases, 1);
        assert_eq!(
            cursors.history,
            vec![
                CursorType::DefaultArrow,
                CursorType::ResizeNWSE,
                CursorType::ResizeNWSE,
                CursorType::ResizeNWSE,
                CursorType::ResizeNWSE,
                CursorType::ResizeNWSE,
                CursorType::DefaultArrow,
            ]
        );
        assert_eq!(resize.decorated().forwarded_events.len(), 7);
    }

    #[test]
    fn positional_transition_without_coords_returns_invalid_arg() {
        let mut resize = CtrlResize::new(
            None,
            MockFlatCtrl::new("handle"),
            "",
            None,
            ResizeDirection::ResizeE,
        );
        let layout = MockLayout {
            id: 9,
            width: 120,
            height: 40,
        };
        let mut wm = MockWindowManager::default();
        let mut cursors = MockCursorSink::default();
        let mut mouse = MockMouseCapture::default();
        let mut queue = ResizeAsyncQueue::new();
        let mut ctx = ResizeContext {
            window_manager: &mut wm,
            layout: &layout,
            cursor_sink: &mut cursors,
            mouse_capture: &mut mouse,
            async_queue: &mut queue,
        };

        let err = resize
            .try_handle_event(&ResizeEvent::generic(EVT_MOUSE_LEFT_DOWN), &mut ctx)
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        // Event is still forwarded to the decorated control as in upstream CtrlResize::handleEvent
        assert_eq!(
            resize.decorated().forwarded_events,
            vec![EVT_MOUSE_LEFT_DOWN.to_string()]
        );
    }
}
