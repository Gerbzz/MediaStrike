//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_text.cpp`
//! (and its companion interface `modules/gui/skins2/controls/ctrl_text.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/controls/ctrl_text.cpp` (~402 LOC)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière, Erwan Tulou
//! - License: GPL-2.0-or-later (compatible with MediaStrike `LGPL-2.1-or-later` / `GPL-2.0-or-later` VLC port)
//!
//! Implements the skins2 scrolling/static text control (`CtrlText`), including its
//! finite state machine (`FSM`) for automatic and manual mouse-dragged horizontal
//! scrolling, double-buffered circular text bitmap wrapping (`SEPARATOR_STRING`),
//! clipping/alignment rendering (`draw`), hit testing (`mouse_over`), and timer-driven
//! scroll ticks (`MOVING_TEXT_STEP`, `MOVING_TEXT_DELAY`).

#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};

use crate::prelude::*;

/// Horizontal pixel step per timer tick during automatic scrolling (`MOVING_TEXT_STEP`).
pub const MOVING_TEXT_STEP: i32 = 1;

/// Timer delay in milliseconds between scroll updates (`MOVING_TEXT_DELAY`).
pub const MOVING_TEXT_DELAY: i32 = 30;

/// Timer delay represented as a `VlcTick` microsecond interval (`30 ms`).
pub const MOVING_TEXT_DELAY_TICK: VlcTick = vlc_tick_from_ms(MOVING_TEXT_DELAY as i64);

/// Separator inserted between the two copies of text in the circular scroll bitmap (`SEPARATOR_STRING`).
pub const SEPARATOR_STRING: &str = "   ";

/// Sentinel color value indicating `set_text` should keep the existing color (`0xFFFFFFFF`).
pub const COLOR_UNCHANGED: u32 = 0xFFFF_FFFF;

/// Text horizontal alignment mode (`CtrlText::Align_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Align {
    /// Align text to the left edge of the control (`kLeft`).
    #[default]
    Left,
    /// Center text horizontally within the control (`kCenter`).
    Center,
    /// Align text to the right edge of the control (`kRight`).
    Right,
}

/// Text scrolling mode (`CtrlText::Scrolling_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Scrolling {
    /// Scroll automatically when wider than the control; user may pause/drag manually (`kAutomatic`).
    #[default]
    Automatic,
    /// Allow only manual mouse-drag scrolling (`kManual`).
    Manual,
    /// Disable scrolling (`kNone`).
    None,
}

/// Axis-aligned integer rectangle matching VLC skins2 `rect` (`utils/position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    /// Construct a rectangle from origin `(x, y)` and dimensions `(width, height)`.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Return `true` if `rect2` is fully enclosed within `rect1` (`rect::isIncluded`).
    pub const fn is_included(rect2: Self, rect1: Self) -> bool {
        rect2.x >= rect1.x
            && rect2.x + rect2.width <= rect1.x + rect1.width
            && rect2.y >= rect1.y
            && rect2.y + rect2.height <= rect1.y + rect1.height
    }

    /// Return `true` if two rectangles have no overlapping pixels (`rect::areDisjunct`).
    pub const fn are_disjunct(rect2: Self, rect1: Self) -> bool {
        rect2.y + rect2.height - 1 < rect1.y
            || rect2.y > rect1.y + rect1.height - 1
            || rect2.x > rect1.x + rect1.width - 1
            || rect2.x + rect2.width - 1 < rect1.x
    }

    /// Compute the intersection of `rect1` and `rect2`, if non-empty (`rect::intersect`).
    pub fn intersect(rect1: Self, rect2: Self) -> Option<Self> {
        if Self::are_disjunct(rect1, rect2) {
            return None;
        }
        let left = rect1.x.max(rect2.x);
        let right = (rect1.x + rect1.width - 1).min(rect2.x + rect2.width - 1);
        let top = rect1.y.max(rect2.y);
        let bottom = (rect1.y + rect1.height - 1).min(rect2.y + rect2.height - 1);
        let out = Self::new(left, top, right - left + 1, bottom - top + 1);
        if out.width > 0 && out.height > 0 {
            Some(out)
        } else {
            None
        }
    }
}

/// Control bounding box in the parent layout (`Position` / `GenericRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PositionRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl PositionRect {
    /// Create a new control layout position.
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

/// Rendered bitmap produced by a [`GenericFont`] (`GenericBitmap` / `BitmapImpl`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextBitmap {
    pub width: i32,
    pub height: i32,
    /// Linear BGRA pixel buffer (`4 * width * height` bytes when populated).
    pub data: Vec<u8>,
    /// Text string rendered into this bitmap.
    pub text: String,
    /// ARGB/RGBA color passed to `draw_string`.
    pub color: u32,
}

impl TextBitmap {
    /// Construct a `TextBitmap` with explicit dimensions and zeroed BGRA storage if needed.
    pub fn new(width: i32, height: i32, text: impl Into<String>, color: u32) -> Self {
        Self {
            width: width.max(0),
            height: height.max(0),
            data: Vec::new(),
            text: text.into(),
            color,
        }
    }

    /// Construct a `TextBitmap` with pre-populated BGRA pixel data.
    pub fn with_data(
        width: i32,
        height: i32,
        data: Vec<u8>,
        text: impl Into<String>,
        color: u32,
    ) -> Self {
        Self {
            width: width.max(0),
            height: height.max(0),
            data,
            text: text.into(),
            color,
        }
    }

    pub const fn width(&self) -> i32 {
        self.width
    }

    pub const fn height(&self) -> i32 {
        self.height
    }
}

/// Font rasterizer abstraction corresponding to `GenericFont`.
pub trait GenericFont {
    /// Render `text` in `color`, truncating with `"..."` if `max_width != -1`.
    fn draw_string(&self, text: &str, color: u32, max_width: i32) -> Option<TextBitmap>;

    /// Font nominal size in pixels/points.
    fn size(&self) -> i32;
}

/// Simple fixed-advance monospace font useful for headless rendering and testing.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MonospaceFont {
    pub char_width: i32,
    pub line_height: i32,
}

impl MonospaceFont {
    pub const fn new(char_width: i32, line_height: i32) -> Self {
        Self {
            char_width,
            line_height,
        }
    }
}

impl GenericFont for MonospaceFont {
    fn draw_string(&self, text: &str, color: u32, max_width: i32) -> Option<TextBitmap> {
        let mut width = (text.chars().count() as i32).saturating_mul(self.char_width.max(0));
        if max_width >= 0 && width > max_width {
            width = max_width;
        }
        Some(TextBitmap::new(width, self.line_height.max(0), text, color))
    }

    fn size(&self) -> i32 {
        self.line_height
    }
}

/// Graphics target abstraction corresponding to `OSGraphics`.
pub trait OsGraphics {
    /// Blit a sub-rectangle of `source` onto the target graphics surface.
    #[allow(clippy::too_many_arguments)]
    fn draw_bitmap(
        &mut self,
        source: &TextBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    );
}

/// Recorded draw operation emitted by [`OsGraphics`] implementations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DrawCall {
    pub text: String,
    pub color: u32,
    pub x_src: i32,
    pub y_src: i32,
    pub x_dest: i32,
    pub y_dest: i32,
    pub width: i32,
    pub height: i32,
    pub blend: bool,
}

/// Headless `OsGraphics` implementation that logs every `draw_bitmap` invocation.
#[derive(Debug, Default, Clone)]
pub struct RecordingGraphics {
    pub calls: Vec<DrawCall>,
}

impl OsGraphics for RecordingGraphics {
    fn draw_bitmap(
        &mut self,
        source: &TextBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    ) {
        self.calls.push(DrawCall {
            text: source.text.clone(),
            color: source.color,
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
            blend,
        });
    }
}

/// Timer abstraction corresponding to `OSTimer`.
pub trait OsTimer {
    /// Start (or restart) the timer with `delay_ms`; if `one_shot` is `false`, repeats.
    fn start(&mut self, delay_ms: i32, one_shot: bool);

    /// Stop the timer if running.
    fn stop(&mut self);

    /// Whether the timer is currently active.
    fn is_running(&self) -> bool;
}

/// Default in-process timer state tracker corresponding to an `OSTimer` handle.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct TextTimer {
    pub running: bool,
    pub delay_ms: i32,
    pub one_shot: bool,
}

impl OsTimer for TextTimer {
    fn start(&mut self, delay_ms: i32, one_shot: bool) {
        self.running = true;
        self.delay_ms = delay_ms;
        self.one_shot = one_shot;
    }

    fn stop(&mut self) {
        self.running = false;
    }

    fn is_running(&self) -> bool {
        self.running
    }
}

/// Input event forwarded to [`CtrlText::handle_event`] (`EvtGeneric` / `EvtMouse`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextEvent {
    pub name: String,
    pub x_pos: i32,
    pub y_pos: i32,
}

impl TextEvent {
    /// Create an event with an arbitrary skins2 event string and mouse coordinates.
    pub fn new(name: impl Into<String>, x_pos: i32, y_pos: i32) -> Self {
        Self {
            name: name.into(),
            x_pos,
            y_pos,
        }
    }

    pub fn enter() -> Self {
        Self::new("enter", 0, 0)
    }

    pub fn leave() -> Self {
        Self::new("leave", 0, 0)
    }

    pub fn mouse_left_down(x_pos: i32, y_pos: i32) -> Self {
        Self::new("mouse:left:down", x_pos, y_pos)
    }

    pub fn mouse_left_up(x_pos: i32, y_pos: i32) -> Self {
        Self::new("mouse:left:up", x_pos, y_pos)
    }

    pub fn motion(x_pos: i32, y_pos: i32) -> Self {
        Self::new("motion", x_pos, y_pos)
    }
}

/// Internal FSM transition callback corresponding to `CtrlText`'s `DEFINE_CALLBACK` classes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TextCommand {
    /// `CtrlText::CmdToManual`
    ToManual,
    /// `CtrlText::CmdManualMoving`
    ManualMoving,
    /// `CtrlText::CmdManualStill`
    ManualStill,
    /// `CtrlText::CmdMove`
    Move,
}

/// Finite State Machine matching `FSM` (`utils/fsm.hpp` / `utils/fsm.cpp`).
#[derive(Debug, Clone, Default)]
pub struct TextFsm {
    current_state: String,
    states: BTreeSet<String>,
    transitions: BTreeMap<(String, String), (String, Option<TextCommand>)>,
}

impl TextFsm {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a valid state (`FSM::addState`).
    pub fn add_state(&mut self, state: impl Into<String>) {
        self.states.insert(state.into());
    }

    /// Register a transition from `state1` on `event` to `state2` (`FSM::addTransition`).
    pub fn add_transition(
        &mut self,
        state1: &str,
        event: &str,
        state2: &str,
        cmd: Option<TextCommand>,
    ) -> VlcResult<()> {
        if !self.states.contains(state1) || !self.states.contains(state2) {
            return Err(VlcError::InvalidArg(format!(
                "FSM: ignoring transition between invalid states ({state1} -> {state2})"
            )));
        }
        let key = (state1.to_string(), event.to_string());
        if self.transitions.contains_key(&key) {
            return Err(VlcError::InvalidArg(format!(
                "FSM: transition already exists ({state1}, {event})"
            )));
        }
        self.transitions.insert(key, (state2.to_string(), cmd));
        Ok(())
    }

    /// Retrieve the current state name (`FSM::getState`).
    pub fn state(&self) -> &str {
        &self.current_state
    }

    /// Force the current state if registered (`FSM::setState`).
    pub fn set_state(&mut self, state: &str) -> VlcResult<()> {
        if !self.states.contains(state) {
            return Err(VlcError::InvalidArg(format!(
                "FSM: trying to set an invalid state ({state})"
            )));
        }
        self.current_state.clear();
        self.current_state.push_str(state);
        Ok(())
    }

    /// Match a transition for `event` (falling back along `:` prefixes per `FSM::handleTransition`),
    /// update the current state, and return the callback command if one is attached.
    pub fn handle_transition(&mut self, event: &str) -> Option<TextCommand> {
        let mut candidate = event;
        let found = loop {
            let key = (self.current_state.clone(), candidate.to_string());
            if let Some(target) = self.transitions.get(&key) {
                break Some(target.clone());
            }
            match candidate.rfind(':') {
                Some(idx) => candidate = &candidate[..idx],
                None => break None,
            }
        }?;

        self.current_state = found.0;
        found.1
    }
}

/// Which pre-rendered bitmap is currently active (`m_pCurrImg` in `CtrlText`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
enum CurrentImage {
    #[default]
    None,
    Single,
    Double,
}

/// Layout repaint request emitted via `CtrlGeneric::notifyLayout`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct LayoutNotification {
    pub width: i32,
    pub height: i32,
}

/// Pure-Rust port of `CtrlText` (`modules/gui/skins2/controls/ctrl_text.cpp`).
pub struct CtrlText<F: GenericFont = MonospaceFont, T: OsTimer = TextTimer> {
    fsm: TextFsm,
    text: String,
    help: String,
    font: F,
    color: u32,
    scroll_mode: Scrolling,
    alignment: Align,
    visible: bool,
    focus: bool,
    position: Option<PositionRect>,
    img: Option<TextBitmap>,
    img_double: Option<TextBitmap>,
    curr_img: CurrentImage,
    x_pos: i32,
    x_offset: i32,
    timer: T,
    last_event: Option<TextEvent>,
    mouse_captured: bool,
    layout_notifications: Vec<LayoutNotification>,
}

impl<F: GenericFont, T: OsTimer> CtrlText<F, T> {
    /// Construct a new text control (`CtrlText::CtrlText`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        initial_text: impl Into<String>,
        font: F,
        help: impl Into<String>,
        color: u32,
        visible: bool,
        focus: bool,
        scroll_mode: Scrolling,
        alignment: Align,
        timer: T,
    ) -> Self {
        let mut fsm = TextFsm::new();

        // States
        fsm.add_state("still");
        fsm.add_state("moving");
        fsm.add_state("manual1");
        fsm.add_state("manual2");
        fsm.add_state("outStill");
        fsm.add_state("outMoving");

        // Transitions
        let _ = fsm.add_transition("still", "leave", "outStill", None);
        let _ = fsm.add_transition("outStill", "enter", "still", None);
        match scroll_mode {
            Scrolling::Manual => {
                let _ = fsm.add_transition(
                    "still",
                    "mouse:left:down",
                    "manual1",
                    Some(TextCommand::ToManual),
                );
                let _ = fsm.add_transition(
                    "manual1",
                    "mouse:left:up",
                    "still",
                    Some(TextCommand::ManualStill),
                );
                let _ = fsm.add_transition("manual1", "motion", "manual1", Some(TextCommand::Move));
            }
            Scrolling::Automatic => {
                let _ = fsm.add_transition(
                    "still",
                    "mouse:left:down",
                    "manual1",
                    Some(TextCommand::ToManual),
                );
                let _ = fsm.add_transition(
                    "manual1",
                    "mouse:left:up",
                    "moving",
                    Some(TextCommand::ManualMoving),
                );
                let _ = fsm.add_transition(
                    "moving",
                    "mouse:left:down",
                    "manual2",
                    Some(TextCommand::ToManual),
                );
                let _ = fsm.add_transition(
                    "manual2",
                    "mouse:left:up",
                    "still",
                    Some(TextCommand::ManualStill),
                );
                let _ = fsm.add_transition("manual1", "motion", "manual1", Some(TextCommand::Move));
                let _ = fsm.add_transition("manual2", "motion", "manual2", Some(TextCommand::Move));
                let _ = fsm.add_transition("moving", "leave", "outMoving", None);
                let _ = fsm.add_transition("outMoving", "enter", "moving", None);
            }
            Scrolling::None => {}
        }

        // Initial state
        let init_state = if scroll_mode != Scrolling::Automatic {
            "outStill"
        } else {
            "outMoving"
        };
        let _ = fsm.set_state(init_state);

        let text = initial_text.into();
        let mut ctrl = Self {
            fsm,
            text: text.clone(),
            help: help.into(),
            font,
            color,
            scroll_mode,
            alignment,
            visible,
            focus,
            position: None,
            img: None,
            img_double: None,
            curr_img: CurrentImage::None,
            x_pos: 0,
            x_offset: 0,
            timer,
            last_event: None,
            mouse_captured: false,
            layout_notifications: Vec::new(),
        };

        // Initialize pictures
        ctrl.set_pictures(&text);
        ctrl
    }

    /// Return the skins2 RTTI control type string (`CtrlText::getType`).
    pub const fn get_type(&self) -> &'static str {
        "text"
    }

    /// Current FSM state name.
    pub fn state(&self) -> &str {
        self.fsm.state()
    }

    /// Current text string.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Current text color.
    pub const fn color(&self) -> u32 {
        self.color
    }

    /// Current horizontal scroll offset (`m_xPos`).
    pub const fn x_pos(&self) -> i32 {
        self.x_pos
    }

    /// Current help text.
    pub fn help_text(&self) -> &str {
        &self.help
    }

    /// Whether the control is visible (`CtrlGeneric::isVisible`).
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Whether the control accepts focus.
    pub const fn is_focus(&self) -> bool {
        self.focus
    }

    /// Update focus state.
    pub fn set_focus(&mut self, focus: bool) {
        self.focus = focus;
    }

    /// Whether the control currently holds mouse capture.
    pub const fn is_mouse_captured(&self) -> bool {
        self.mouse_captured
    }

    /// Access the underlying timer.
    pub const fn timer(&self) -> &T {
        &self.timer
    }

    /// Access the control position in the layout, if assigned.
    pub const fn position(&self) -> Option<&PositionRect> {
        self.position.as_ref()
    }

    /// Drain recorded layout repaint notifications.
    pub fn take_layout_notifications(&mut self) -> Vec<LayoutNotification> {
        std::mem::take(&mut self.layout_notifications)
    }

    /// Set the layout position and refresh context (`CtrlGeneric::setLayout` + `onPositionChange`).
    pub fn set_position(&mut self, position: PositionRect) {
        self.position = Some(position);
        self.on_position_change();
    }

    /// Handle an incoming skins2 event (`CtrlText::handleEvent`).
    pub fn handle_event(&mut self, event: &TextEvent) {
        self.last_event = Some(event.clone());
        if let Some(cmd) = self.fsm.handle_transition(&event.name) {
            match cmd {
                TextCommand::ToManual => self.cmd_to_manual(),
                TextCommand::ManualMoving => self.cmd_manual_moving(),
                TextCommand::ManualStill => self.cmd_manual_still(),
                TextCommand::Move => self.cmd_move(),
            }
        }
    }

    /// Check whether local coordinates `(x, y)` fall inside the control (`CtrlText::mouseOver`).
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        if !self.focus {
            return false;
        }
        if self.curr_image_ref().is_none() {
            return false;
        }
        let Some(pos) = self.position else {
            return false;
        };
        x >= 0 && x < pos.width() && y >= 0 && y < pos.height()
    }

    /// Draw the control onto `graphics` clipped to `(x_dest, y_dest, w, h)` (`CtrlText::draw`).
    pub fn draw(
        &self,
        graphics: &mut dyn OsGraphics,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
    ) {
        let clip = Rect::new(x_dest, y_dest, w, h);
        let Some(pos) = self.position else {
            return;
        };
        let Some(curr_img) = self.curr_image_ref() else {
            return;
        };

        // Compute the dimensions to draw
        let width = (curr_img.width() + self.x_pos).min(pos.width());
        let height = curr_img.height().min(pos.height());

        // Draw the current image
        if width > 0 && height > 0 {
            let offset = if self.alignment == Align::Left {
                0
            } else if self.alignment == Align::Right && width < pos.width() {
                // The text is shorter than the width of the control, so align right
                pos.width() - width
            } else if self.alignment == Align::Center && width < pos.width() {
                // The text is shorter than the width of the control, so center it
                (pos.width() - width) / 2
            } else {
                0
            };

            let region = Rect::new(pos.left() + offset, pos.top(), width, height);
            if let Some(inter) = Rect::intersect(region, clip) {
                graphics.draw_bitmap(
                    curr_img,
                    -self.x_pos + inter.x - region.x,
                    inter.y - region.y,
                    inter.x,
                    inter.y,
                    inter.width,
                    inter.height,
                    true,
                );
            }
        }
    }

    /// Set the text and optionally the color (`0xFFFFFFFF` preserves existing color)
    /// (`CtrlText::setText`).
    pub fn set_text(&mut self, text: impl Into<String>, color: u32) {
        if color != COLOR_UNCHANGED {
            self.color = color;
        }
        self.text = text.into();
        self.on_variable_update();
    }

    /// Observer callback when the observed `VarText` changes (`CtrlText::onUpdate(Subject<VarText>&)`).
    pub fn on_variable_update(&mut self) {
        if self.visible {
            let current = self.text.clone();
            self.set_pictures(&current);
            self.update_context();
            if let Some(pos) = self.position {
                self.notify_layout(pos.width(), pos.height());
            }
        }
    }

    /// Observer callback when the visibility `VarBool` changes (`CtrlText::onUpdate(Subject<VarBool>&)`).
    pub fn on_visibility_update(&mut self, visible: bool) {
        self.visible = visible;
        if self.visible {
            let current = self.text.clone();
            self.set_pictures(&current);
            self.update_context();
        }
        if let Some(pos) = self.position {
            self.notify_layout(pos.width(), pos.height());
        }
    }

    /// Timer tick callback advancing automatic horizontal scroll (`CtrlText::CmdUpdateText::execute`).
    pub fn on_timer_tick(&mut self) {
        self.x_pos -= MOVING_TEXT_STEP;
        self.adjust_x_pos();
        if let Some(pos) = self.position {
            self.notify_layout(pos.width(), pos.height());
        }
    }

    /// Handle position update (`CtrlText::onPositionChange`).
    pub fn on_position_change(&mut self) {
        self.update_context();
    }

    /// Handle layout resize (`CtrlText::onResize`).
    pub fn on_resize(&mut self, new_position: PositionRect) {
        self.position = Some(new_position);
        self.update_context();
    }

    /// Initialize single and double-separated text bitmaps (`CtrlText::setPictures`).
    fn set_pictures(&mut self, text: &str) {
        self.img = self.font.draw_string(text, self.color, -1);
        if self.img.is_none() {
            return;
        }
        let double_string_with_sep = format!("{text}{SEPARATOR_STRING}{text}");
        self.img_double = self.font.draw_string(&double_string_with_sep, self.color, -1);
    }

    /// Synchronize active image, scroll timer, and alignment offset (`CtrlText::updateContext`).
    fn update_context(&mut self) {
        let Some(pos) = self.position else {
            return;
        };
        let Some(img) = self.img.as_ref() else {
            return;
        };
        let img_width = img.width();

        if img_width < pos.width() {
            self.curr_img = CurrentImage::Single;
            // When the control becomes wide enough for the text to display,
            // make sure to stop any scrolling effect
            self.timer.stop();
            self.x_pos = 0;
        } else {
            self.curr_img = CurrentImage::Double;
        }

        // If the control is in the moving state, automatically start or stop the timer accordingly
        let state = self.fsm.state();
        if state == "moving" || state == "outMoving" {
            if self.curr_img == CurrentImage::Double {
                self.timer.start(MOVING_TEXT_DELAY, false);
            } else {
                self.timer.stop();
            }
        }

        // Compute alignment
        if self.alignment == Align::Right && pos.width() < img_width {
            self.x_pos = pos.width() - img_width;
        } else if self.alignment == Align::Center && pos.width() < img_width {
            self.x_pos = (pos.width() - img_width) / 2;
        } else {
            self.x_pos = 0;
        }
    }

    fn cmd_to_manual(&mut self) {
        let evt_x = self.last_event.as_ref().map_or(0, |e| e.x_pos);
        self.x_offset = evt_x - self.x_pos;
        self.timer.stop();
        self.mouse_captured = true;
    }

    fn cmd_manual_moving(&mut self) {
        self.mouse_captured = false;
        if self.curr_img == CurrentImage::Double {
            self.timer.start(MOVING_TEXT_DELAY, false);
        }
    }

    fn cmd_manual_still(&mut self) {
        self.mouse_captured = false;
    }

    fn cmd_move(&mut self) {
        let evt_x = self.last_event.as_ref().map_or(0, |e| e.x_pos);
        if self.curr_img == CurrentImage::Double {
            self.x_pos = evt_x - self.x_offset;
            self.adjust_x_pos();
            if let Some(pos) = self.position {
                self.notify_layout(pos.width(), pos.height());
            }
        }
    }

    fn adjust_x_pos(&mut self) {
        let mut pos = self.x_pos;
        self.adjust(&mut pos);
        self.x_pos = pos;
    }

    /// Wrap `position` into `(-(period - 1)..=0)` (`CtrlText::adjust`).
    pub fn adjust(&self, position: &mut i32) {
        let (Some(img), Some(img_double)) = (self.img.as_ref(), self.img_double.as_ref()) else {
            return;
        };

        let period = img_double.width() - img.width();
        if period <= 0 {
            return;
        }

        // `img_double.width() - img.width()` is the period of the bitmap;
        // remember that the string used to generate `img_double` is `"foo   foo"`.
        *position %= period;
        if *position > 0 {
            *position -= period;
        }
    }

    fn curr_image_ref(&self) -> Option<&TextBitmap> {
        match self.curr_img {
            CurrentImage::None => None,
            CurrentImage::Single => self.img.as_ref(),
            CurrentImage::Double => self.img_double.as_ref(),
        }
    }

    fn notify_layout(&mut self, width: i32, height: i32) {
        self.layout_notifications
            .push(LayoutNotification { width, height });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ctrl(text: &str, scroll: Scrolling, align: Align) -> CtrlText {
        let font = MonospaceFont::new(10, 16);
        let mut ctrl = CtrlText::new(
            text,
            font,
            "help",
            0x00FF_FFFF,
            true,
            true,
            scroll,
            align,
            TextTimer::default(),
        );
        ctrl.set_position(PositionRect::new(10, 20, 50, 20));
        ctrl
    }

    #[test]
    fn automatic_scroll_fsm_and_timer_wrapping() {
        // "HelloWorld" = 10 chars * 10px = 100px > control width 50px
        let mut ctrl = make_ctrl("HelloWorld", Scrolling::Automatic, Align::Left);
        assert_eq!(ctrl.get_type(), "text");
        assert_eq!(ctrl.state(), "outMoving");
        assert!(ctrl.timer().is_running());
        assert_eq!(ctrl.timer().delay_ms, MOVING_TEXT_DELAY);

        // Period is ("HelloWorld   HelloWorld" = 230) - ("HelloWorld" = 100) = 130px.
        // Advance 130 ticks of 1px and verify wrap back to 0.
        for _ in 0..130 {
            ctrl.on_timer_tick();
        }
        assert_eq!(ctrl.x_pos(), 0);

        // Enter -> moving -> left down -> manual2 (stops timer & captures mouse)
        ctrl.handle_event(&TextEvent::enter());
        assert_eq!(ctrl.state(), "moving");
        ctrl.handle_event(&TextEvent::mouse_left_down(25, 5));
        assert_eq!(ctrl.state(), "manual2");
        assert!(!ctrl.timer().is_running());
        assert!(ctrl.is_mouse_captured());

        // Drag right by +10px; positive x_pos wraps into negative period (-120)
        ctrl.handle_event(&TextEvent::motion(35, 5));
        assert_eq!(ctrl.x_pos(), -120);

        // Release mouse -> transitions to "still" and releases mouse capture
        ctrl.handle_event(&TextEvent::mouse_left_up(35, 5));
        assert_eq!(ctrl.state(), "still");
        assert!(!ctrl.is_mouse_captured());
        assert!(!ctrl.timer().is_running());
    }

    #[test]
    fn short_text_stops_scroll_and_draws_aligned() {
        // "Hi" = 2 chars * 10px = 20px < control width 50px
        let ctrl = make_ctrl("Hi", Scrolling::Automatic, Align::Center);
        assert!(!ctrl.timer().is_running());
        assert_eq!(ctrl.x_pos(), 0);

        let mut gfx = RecordingGraphics::default();
        ctrl.draw(&mut gfx, 0, 0, 200, 200);
        assert_eq!(gfx.calls.len(), 1);
        let call = &gfx.calls[0];
        // Centered: left=10, offset=(50 - 20)/2 = 15 => x_dest = 25, width = 20, height = 16
        assert_eq!(call.x_dest, 25);
        assert_eq!(call.y_dest, 20);
        assert_eq!(call.width, 20);
        assert_eq!(call.height, 16);
        assert_eq!(call.x_src, 0);
        assert_eq!(call.y_src, 0);
        assert!(call.blend);
    }

    #[test]
    fn set_text_color_sentinel_visibility_and_hit_testing() {
        let mut ctrl = make_ctrl("Short", Scrolling::Manual, Align::Right);
        assert_eq!(ctrl.state(), "outStill");
        assert!(ctrl.mouse_over(0, 0));
        assert!(ctrl.mouse_over(49, 19));
        assert!(!ctrl.mouse_over(50, 19));
        assert!(!ctrl.mouse_over(-1, 0));

        // 0xFFFFFFFF keeps existing color
        ctrl.set_text("UpdatedLongText", COLOR_UNCHANGED);
        assert_eq!(ctrl.color(), 0x00FF_FFFF);
        assert_eq!(ctrl.text(), "UpdatedLongText");
        // "UpdatedLongText" is 150px > 50px, Align::Right sets initial x_pos = 50 - 150 = -100
        assert_eq!(ctrl.x_pos(), -100);

        // Visibility off suppresses picture regeneration on set_text until visible again
        ctrl.on_visibility_update(false);
        ctrl.set_text("Hidden", 0x0011_2233);
        assert_eq!(ctrl.color(), 0x0011_2233);

        ctrl.set_focus(false);
        assert!(!ctrl.mouse_over(10, 10));
    }

    #[test]
    fn fsm_colon_prefix_fallback_and_rect_intersection() {
        let mut ctrl = make_ctrl("LongScrollableString", Scrolling::Manual, Align::Left);
        ctrl.handle_event(&TextEvent::enter());
        assert_eq!(ctrl.state(), "still");
        // Modifier suffix falls back to "mouse:left:down" per FSM::handleTransition
        ctrl.handle_event(&TextEvent::new("mouse:left:down:ctrl", 12, 4));
        assert_eq!(ctrl.state(), "manual1");

        let r1 = Rect::new(10, 20, 30, 15);
        let r2 = Rect::new(25, 25, 20, 20);
        assert_eq!(Rect::intersect(r1, r2), Some(Rect::new(25, 25, 15, 10)));
        assert!(Rect::are_disjunct(
            Rect::new(0, 0, 10, 10),
            Rect::new(10, 0, 10, 10)
        ));
    }
}
