//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_resize.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/controls/ctrl_resize.hpp` (and state-machine wiring from `ctrl_resize.cpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::fmt;

use crate::prelude::*;

/// Direction of a window resize operation (`WindowManager::Direction_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Direction {
    /// East (horizontal right edge) resize.
    ResizeE,
    /// South-East (bottom-right corner) resize.
    ResizeSE,
    /// South (vertical bottom edge) resize.
    ResizeS,
    /// No resize / default cursor (`WindowManager::kNone`).
    #[default]
    None,
}

impl Direction {
    /// Maps a resize direction to the matching OS cursor type (`CtrlResize::changeCursor`).
    pub const fn cursor_type(self) -> CursorType {
        match self {
            Self::None => CursorType::DefaultArrow,
            Self::ResizeSE => CursorType::ResizeNWSE,
            Self::ResizeS => CursorType::ResizeNS,
            Self::ResizeE => CursorType::ResizeWE,
        }
    }
}

/// Cursor shapes used by `OSFactory::CursorType_t` in `CtrlResize::changeCursor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CursorType {
    #[default]
    DefaultArrow,
    ResizeNWSE,
    ResizeNS,
    ResizeWE,
}

/// Position and bounding rectangle of a control within a layout (`Position`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

    pub const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left
            && y >= self.top
            && x < self.left.saturating_add(self.width)
            && y < self.top.saturating_add(self.height)
    }
}

/// Graphics target passed to `CtrlResize::draw` (`OSGraphics`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OSGraphics {
    pub width: i32,
    pub height: i32,
    pub draw_calls: Vec<DrawRect>,
}

impl OSGraphics {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            draw_calls: Vec::new(),
        }
    }

    pub fn record_draw(&mut self, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        self.draw_calls.push(DrawRect {
            x_dest,
            y_dest,
            w,
            h,
        });
    }
}

/// Recorded draw operation on `OSGraphics`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DrawRect {
    pub x_dest: i32,
    pub y_dest: i32,
    pub w: i32,
    pub h: i32,
}

/// Event payload forwarded to `CtrlResize::handleEvent` (`EvtGeneric` / `EvtMouse` / `EvtMotion`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EvtGeneric {
    pub name: String,
    pub x_pos: i32,
    pub y_pos: i32,
}

impl EvtGeneric {
    pub fn new(name: impl Into<String>, x_pos: i32, y_pos: i32) -> Self {
        Self {
            name: name.into(),
            x_pos,
            y_pos,
        }
    }

    /// Mirrors `EvtGeneric::getAsString()`.
    pub fn as_string(&self) -> &str {
        &self.name
    }

    /// Mirrors `EvtMouse::getXPos()` / `EvtMotion::getXPos()`.
    pub const fn x_pos(&self) -> i32 {
        self.x_pos
    }

    /// Mirrors `EvtMouse::getYPos()` / `EvtMotion::getYPos()`.
    pub const fn y_pos(&self) -> i32 {
        self.y_pos
    }
}

/// Layout interface resized by `CtrlResize` (`GenericLayout`).
pub trait GenericLayout {
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    fn set_size(&mut self, width: i32, height: i32);
}

/// Basic in-memory layout implementation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SkinLayout {
    pub width: i32,
    pub height: i32,
}

impl SkinLayout {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

impl GenericLayout for SkinLayout {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn set_size(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }
}

/// Window manager & OS cursor/mouse-capture interface used by `CtrlResize`.
pub trait WindowManager {
    fn start_resize(&mut self, layout_width: i32, layout_height: i32, direction: Direction);
    fn stop_resize(&mut self);
    fn enqueue_resize(&mut self, new_width: i32, new_height: i32);
    fn change_cursor(&mut self, cursor: CursorType);
    fn capture_mouse(&mut self);
    fn release_mouse(&mut self);
}

/// Decorated flat control interface (`CtrlFlat` / `CtrlGeneric`).
pub trait CtrlFlat {
    fn handle_event(&mut self, event: &EvtGeneric);
    fn mouse_over(&self, x: i32, y: i32) -> bool;
    fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32);
    fn set_layout(&mut self, layout_size: Option<(i32, i32)>, position: Position);
    fn unset_layout(&mut self);
    fn get_position(&self) -> Option<&Position>;
    fn on_resize(&mut self);
    fn get_type(&self) -> &str;
}

/// States of the `CtrlResize` finite state machine (`"out"`, `"still"`, `"resize"`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ResizeState {
    Out,
    #[default]
    Still,
    Resize,
}

impl ResizeState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Out => "out",
            Self::Still => "still",
            Self::Resize => "resize",
        }
    }
}

impl fmt::Display for ResizeState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Callback identifiers defined in `ctrl_resize.hpp`:
/// `OutStill`, `StillOut`, `StillStill`, `StillResize`, `ResizeStill`, `ResizeResize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ResizeCallback {
    OutStill,
    StillOut,
    StillStill,
    StillResize,
    ResizeStill,
    ResizeResize,
}

/// Finite state machine (`FSM`) driving `CtrlResize` transitions.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ResizeFsm {
    state: ResizeState,
}

impl Default for ResizeFsm {
    fn default() -> Self {
        Self::new()
    }
}

impl ResizeFsm {
    /// Initializes the FSM in `"still"`, matching `m_fsm.setState( "still" )`.
    pub const fn new() -> Self {
        Self {
            state: ResizeState::Still,
        }
    }

    pub const fn state(&self) -> ResizeState {
        self.state
    }

    pub fn set_state(&mut self, state: ResizeState) {
        self.state = state;
    }

    /// Evaluates a transition for `event_name`, returning the callback to execute if matched.
    pub fn handle_transition(&mut self, event_name: &str) -> Option<ResizeCallback> {
        let (next_state, callback) = match (self.state, event_name) {
            (ResizeState::Out, "enter") => (ResizeState::Still, ResizeCallback::OutStill),
            (ResizeState::Still, "leave") => (ResizeState::Out, ResizeCallback::StillOut),
            (ResizeState::Still, "motion") => (ResizeState::Still, ResizeCallback::StillStill),
            (ResizeState::Still, "mouse:left:down:none") => {
                (ResizeState::Resize, ResizeCallback::StillResize)
            }
            (ResizeState::Resize, "mouse:left:up:none") => {
                (ResizeState::Still, ResizeCallback::ResizeStill)
            }
            (ResizeState::Resize, "motion") => (ResizeState::Resize, ResizeCallback::ResizeResize),
            _ => return None,
        };
        self.state = next_state;
        Some(callback)
    }
}

/// Control decorator for resizing skin windows (`CtrlResize`).
#[derive(Debug)]
pub struct CtrlResize<C: CtrlFlat, L: GenericLayout, W: WindowManager> {
    fsm: ResizeFsm,
    window_manager: W,
    ctrl: C,
    layout: L,
    help: String,
    visible: bool,
    last_event: Option<EvtGeneric>,
    x_pos: i32,
    y_pos: i32,
    direction: Direction,
    width: i32,
    height: i32,
    own_layout_attached: bool,
    own_position: Option<Position>,
}

impl<C: CtrlFlat, L: GenericLayout, W: WindowManager> CtrlResize<C, L, W> {
    /// Constructs a new `CtrlResize` decorator wrapping `ctrl` for `layout`.
    pub fn new(
        window_manager: W,
        ctrl: C,
        layout: L,
        help: impl Into<String>,
        visible: bool,
        direction: Direction,
    ) -> Self {
        Self {
            fsm: ResizeFsm::new(),
            window_manager,
            ctrl,
            layout,
            help: help.into(),
            visible,
            last_event: None,
            x_pos: 0,
            y_pos: 0,
            direction,
            width: 0,
            height: 0,
            own_layout_attached: false,
            own_position: None,
        }
    }

    /// Returns the current FSM state.
    pub const fn state(&self) -> ResizeState {
        self.fsm.state()
    }

    /// Returns the configured resize direction.
    pub const fn direction(&self) -> Direction {
        self.direction
    }

    /// Returns the help string associated with this control.
    pub fn help(&self) -> &str {
        &self.help
    }

    /// Returns whether the control is visible (`VarBool *pVisible`).
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Sets visibility (`VarBool`).
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Returns the last received event, if any.
    pub fn last_event(&self) -> Option<&EvtGeneric> {
        self.last_event.as_ref()
    }

    /// Returns the anchor click coordinates `(m_xPos, m_yPos)` recorded at resize start.
    pub const fn resize_origin(&self) -> (i32, i32) {
        (self.x_pos, self.y_pos)
    }

    /// Returns the pre-resize layout dimensions `(m_width, m_height)`.
    pub const fn initial_size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    /// Immutable access to the decorated `CtrlFlat`.
    pub const fn inner_ctrl(&self) -> &C {
        &self.ctrl
    }

    /// Mutable access to the decorated `CtrlFlat`.
    pub fn inner_ctrl_mut(&mut self) -> &mut C {
        &mut self.ctrl
    }

    /// Immutable access to the target `GenericLayout`.
    pub const fn layout(&self) -> &L {
        &self.layout
    }

    /// Mutable access to the target `GenericLayout`.
    pub fn layout_mut(&mut self) -> &mut L {
        &mut self.layout
    }

    /// Immutable access to the `WindowManager`.
    pub const fn window_manager(&self) -> &W {
        &self.window_manager
    }

    /// Mutable access to the `WindowManager`.
    pub fn window_manager_mut(&mut self) -> &mut W {
        &mut self.window_manager
    }

    /// Handle an incoming event (`CtrlResize::handleEvent`).
    pub fn handle_event(&mut self, event: &EvtGeneric) -> VlcResult<()> {
        self.last_event = Some(event.clone());
        if let Some(callback) = self.fsm.handle_transition(event.as_string()) {
            self.execute_callback(callback, event);
        }
        // Transmit the event to the decorated control.
        self.ctrl.handle_event(event);
        Ok(())
    }

    /// Check whether coordinates are inside the decorated control (`CtrlResize::mouseOver`).
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        self.ctrl.mouse_over(x, y)
    }

    /// Draw the control on the given graphics (`CtrlResize::draw`).
    pub fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        self.ctrl.draw(image, x_dest, y_dest, w, h);
    }

    /// Set the position and the associated layout of the decorated control (`CtrlResize::setLayout`).
    pub fn set_layout(&mut self, layout_size: Option<(i32, i32)>, position: Position) {
        self.own_layout_attached = layout_size.is_some();
        self.own_position = Some(position);
        self.ctrl.set_layout(layout_size, position);
    }

    /// Unset the layout of the decorated control and this decorator (`CtrlResize::unsetLayout`).
    pub fn unset_layout(&mut self) {
        self.ctrl.unset_layout();
        self.own_layout_attached = false;
        self.own_position = None;
    }

    /// Get the position of the decorated control in the layout, if any (`CtrlResize::getPosition`).
    pub fn get_position(&self) -> Option<&Position> {
        self.ctrl.get_position()
    }

    /// Method called when the control is resized (`CtrlResize::onResize`).
    pub fn on_resize(&mut self) {
        self.ctrl.on_resize();
    }

    /// Get the type of control (custom RTTI, `CtrlResize::getType`).
    pub fn get_type(&self) -> &str {
        self.ctrl.get_type()
    }

    /// Change the cursor based on the given direction (`CtrlResize::changeCursor`).
    fn change_cursor(&mut self, direction: Direction) {
        self.window_manager.change_cursor(direction.cursor_type());
    }

    fn execute_callback(&mut self, callback: ResizeCallback, event: &EvtGeneric) {
        match callback {
            ResizeCallback::OutStill => {
                self.change_cursor(self.direction);
            }
            ResizeCallback::StillOut => {
                self.change_cursor(Direction::None);
            }
            ResizeCallback::StillStill => {
                self.change_cursor(self.direction);
            }
            ResizeCallback::StillResize => {
                self.change_cursor(self.direction);
                self.x_pos = event.x_pos();
                self.y_pos = event.y_pos();
                self.window_manager.capture_mouse();
                self.width = self.layout.width();
                self.height = self.layout.height();
                self.window_manager
                    .start_resize(self.width, self.height, self.direction);
            }
            ResizeCallback::ResizeStill => {
                self.change_cursor(Direction::None);
                self.window_manager.release_mouse();
                self.window_manager.stop_resize();
            }
            ResizeCallback::ResizeResize => {
                self.change_cursor(self.direction);
                let new_width = self.width.saturating_add(event.x_pos() - self.x_pos);
                let new_height = self.height.saturating_add(event.y_pos() - self.y_pos);
                self.window_manager.enqueue_resize(new_width, new_height);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockCtrlFlat {
        type_name: String,
        position: Option<Position>,
        events: Vec<String>,
        resize_count: usize,
        layout_attached: bool,
    }

    impl MockCtrlFlat {
        fn new(type_name: &str) -> Self {
            Self {
                type_name: type_name.to_string(),
                position: None,
                events: Vec::new(),
                resize_count: 0,
                layout_attached: false,
            }
        }
    }

    impl CtrlFlat for MockCtrlFlat {
        fn handle_event(&mut self, event: &EvtGeneric) {
            self.events.push(event.as_string().to_string());
        }

        fn mouse_over(&self, x: i32, y: i32) -> bool {
            self.position.map_or(false, |pos| pos.contains(x, y))
        }

        fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
            image.record_draw(x_dest, y_dest, w, h);
        }

        fn set_layout(&mut self, layout_size: Option<(i32, i32)>, position: Position) {
            self.layout_attached = layout_size.is_some();
            self.position = Some(position);
        }

        fn unset_layout(&mut self) {
            self.layout_attached = false;
            self.position = None;
        }

        fn get_position(&self) -> Option<&Position> {
            self.position.as_ref()
        }

        fn on_resize(&mut self) {
            self.resize_count += 1;
        }

        fn get_type(&self) -> &str {
            &self.type_name
        }
    }

    #[derive(Debug, Default)]
    struct MockWindowManager {
        cursors: Vec<CursorType>,
        captured: bool,
        active_resize: Option<(i32, i32, Direction)>,
        queued_resizes: Vec<(i32, i32)>,
        stop_count: usize,
    }

    impl WindowManager for MockWindowManager {
        fn start_resize(&mut self, layout_width: i32, layout_height: i32, direction: Direction) {
            self.active_resize = Some((layout_width, layout_height, direction));
        }

        fn stop_resize(&mut self) {
            self.active_resize = None;
            self.stop_count += 1;
        }

        fn enqueue_resize(&mut self, new_width: i32, new_height: i32) {
            self.queued_resizes.push((new_width, new_height));
        }

        fn change_cursor(&mut self, cursor: CursorType) {
            self.cursors.push(cursor);
        }

        fn capture_mouse(&mut self) {
            self.captured = true;
        }

        fn release_mouse(&mut self) {
            self.captured = false;
        }
    }

    #[test]
    fn direction_maps_to_expected_cursor_types() {
        assert_eq!(Direction::None.cursor_type(), CursorType::DefaultArrow);
        assert_eq!(Direction::ResizeSE.cursor_type(), CursorType::ResizeNWSE);
        assert_eq!(Direction::ResizeS.cursor_type(), CursorType::ResizeNS);
        assert_eq!(Direction::ResizeE.cursor_type(), CursorType::ResizeWE);
    }

    #[test]
    fn fsm_resize_cycle_tracks_state_capture_and_dimensions() {
        let mut ctrl = CtrlResize::new(
            MockWindowManager::default(),
            MockCtrlFlat::new("image"),
            SkinLayout::new(320, 240),
            "Resize corner",
            true,
            Direction::ResizeSE,
        );

        assert_eq!(ctrl.state(), ResizeState::Still);

        ctrl.handle_event(&EvtGeneric::new("leave", 0, 0)).unwrap();
        assert_eq!(ctrl.state(), ResizeState::Out);
        assert_eq!(
            ctrl.window_manager().cursors.last().copied(),
            Some(CursorType::DefaultArrow)
        );

        ctrl.handle_event(&EvtGeneric::new("enter", 10, 10)).unwrap();
        assert_eq!(ctrl.state(), ResizeState::Still);
        assert_eq!(
            ctrl.window_manager().cursors.last().copied(),
            Some(CursorType::ResizeNWSE)
        );

        ctrl.handle_event(&EvtGeneric::new("mouse:left:down:none", 100, 120))
            .unwrap();
        assert_eq!(ctrl.state(), ResizeState::Resize);
        assert!(ctrl.window_manager().captured);
        assert_eq!(ctrl.resize_origin(), (100, 120));
        assert_eq!(ctrl.initial_size(), (320, 240));
        assert_eq!(
            ctrl.window_manager().active_resize,
            Some((320, 240, Direction::ResizeSE))
        );

        ctrl.handle_event(&EvtGeneric::new("motion", 145, 110))
            .unwrap();
        assert_eq!(ctrl.state(), ResizeState::Resize);
        assert_eq!(ctrl.window_manager().queued_resizes, vec![(365, 230)]);

        ctrl.handle_event(&EvtGeneric::new("mouse:left:up:none", 145, 110))
            .unwrap();
        assert_eq!(ctrl.state(), ResizeState::Still);
        assert!(!ctrl.window_manager().captured);
        assert_eq!(ctrl.window_manager().stop_count, 1);
        assert_eq!(
            ctrl.window_manager().cursors.last().copied(),
            Some(CursorType::DefaultArrow)
        );
    }

    #[test]
    fn decorator_delegates_layout_draw_hit_test_and_rtti() {
        let mut ctrl = CtrlResize::new(
            MockWindowManager::default(),
            MockCtrlFlat::new("panel"),
            SkinLayout::new(640, 480),
            "Resize east",
            true,
            Direction::ResizeE,
        );

        assert_eq!(ctrl.get_type(), "panel");
        assert!(ctrl.get_position().is_none());
        assert!(!ctrl.mouse_over(15, 15));

        let pos = Position::new(10, 10, 20, 30);
        ctrl.set_layout(Some((640, 480)), pos);
        assert_eq!(ctrl.get_position(), Some(&pos));
        assert!(ctrl.mouse_over(15, 20));
        assert!(!ctrl.mouse_over(30, 20));

        let mut gfx = OSGraphics::new(640, 480);
        ctrl.draw(&mut gfx, 10, 10, 20, 30);
        assert_eq!(
            gfx.draw_calls,
            vec![DrawRect {
                x_dest: 10,
                y_dest: 10,
                w: 20,
                h: 30
            }]
        );

        ctrl.on_resize();
        assert_eq!(ctrl.inner_ctrl().resize_count, 1);

        ctrl.unset_layout();
        assert!(ctrl.get_position().is_none());
    }

    #[test]
    fn unrecognized_events_do_not_mutate_state_and_forward_to_inner_ctrl() {
        let mut ctrl = CtrlResize::new(
            MockWindowManager::default(),
            MockCtrlFlat::new("button"),
            SkinLayout::new(100, 100),
            "",
            false,
            Direction::ResizeS,
        );

        ctrl.handle_event(&EvtGeneric::new("key:down:enter", 0, 0))
            .unwrap();
        assert_eq!(ctrl.state(), ResizeState::Still);
        assert_eq!(
            ctrl.inner_ctrl().events,
            vec!["key:down:enter".to_string()]
        );
    }
}
