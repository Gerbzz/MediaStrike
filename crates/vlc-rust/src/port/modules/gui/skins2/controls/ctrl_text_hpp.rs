//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_text.hpp`.
//!
//! Upstream provenance:
//! - Source path: `modules/gui/skins2/controls/ctrl_text.hpp` (with behavioral
//!   state-machine, layout, alignment, and scrolling rules from `ctrl_text.cpp`).
//! - Upstream copyright: (C) 2003 the VideoLAN team (Cyril Deguet, Olivier Teulière).
//! - Upstream license: GPL-2.0-or-later (compatible with MediaStrike's
//!   LGPL-2.1-or-later / GPL-2.0-or-later VLC port provenance).

use std::collections::{BTreeMap, BTreeSet};

use crate::prelude::{VlcError, VlcResult, VlcTick, vlc_tick_from_ms};

/// Default sentinel color passed to [`CtrlText::set_text`] indicating "keep existing color".
/// Mirrors `uint32_t color = 0xFFFFFFFF` in `CtrlText::setText`.
pub const DEFAULT_TEXT_COLOR: u32 = 0xFFFF_FFFF;

/// Custom RTTI type name returned by [`CtrlText::get_type`].
pub const CTRL_TEXT_TYPE: &str = "text";

/// Pixel step per timer tick when text is scrolling automatically (`MOVING_TEXT_STEP`).
pub const MOVING_TEXT_STEP: i32 = 1;

/// Scroll timer period in milliseconds (`MOVING_TEXT_DELAY`).
pub const MOVING_TEXT_DELAY_MS: i64 = 30;

/// Scroll timer period expressed as a VLC microsecond tick (`VlcTick`).
pub const MOVING_TEXT_DELAY_TICK: VlcTick = vlc_tick_from_ms(MOVING_TEXT_DELAY_MS);

/// Separator inserted between the two copies of text in the circular-scroll bitmap (`SEPARATOR_STRING`).
pub const SEPARATOR_STRING: &str = "   ";

/// Horizontal alignment of text within the control (`CtrlText::Align_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Align {
    /// Align text to the left edge (`kLeft`).
    #[default]
    Left,
    /// Center text horizontally (`kCenter`).
    Center,
    /// Align text to the right edge (`kRight`).
    Right,
}

/// Scrolling behavior mode of the text control (`CtrlText::Scrolling_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Scrolling {
    /// Scroll automatically when wider than the control; user may pause/resume or drag (`kAutomatic`).
    #[default]
    Automatic,
    /// Only manual mouse-drag scrolling is allowed (`kManual`).
    Manual,
    /// Scrolling is disabled (`kNone`).
    None,
}

/// Finite-state-machine states used by [`CtrlText`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum TextState {
    Still,
    Moving,
    Manual1,
    Manual2,
    OutStill,
    OutMoving,
}

impl TextState {
    /// Canonical upstream string identifier for this state.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Still => "still",
            Self::Moving => "moving",
            Self::Manual1 => "manual1",
            Self::Manual2 => "manual2",
            Self::OutStill => "outStill",
            Self::OutMoving => "outMoving",
        }
    }
}

/// Callback actions bound to [`CtrlText`] FSM transitions and timer ticks
/// (`DEFINE_CALLBACK` declarations in `ctrl_text.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TextCallback {
    /// `CmdToManual`: capture mouse, record drag offset, and stop automatic timer.
    ToManual,
    /// `CmdManualMoving`: release mouse and resume scroll timer if double bitmap is active.
    ManualMoving,
    /// `CmdManualStill`: release mouse and remain still.
    ManualStill,
    /// `CmdMove`: update horizontal scroll offset during mouse drag.
    Move,
    /// `CmdUpdateText`: advance automatic scroll by [`MOVING_TEXT_STEP`].
    UpdateText,
}

/// Skin input events handled by [`CtrlText::handle_event`] (`EvtGeneric` / `EvtMouse`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TextEvent {
    Enter,
    Leave,
    MouseLeftDown { x: i32, y: i32 },
    MouseLeftUp { x: i32, y: i32 },
    Motion { x: i32, y: i32 },
    Custom(String),
}

impl TextEvent {
    /// Returns the upstream FSM event string (matching `EvtGeneric::getAsString()`).
    pub fn as_str(&self) -> &str {
        match self {
            Self::Enter => "enter",
            Self::Leave => "leave",
            Self::MouseLeftDown { .. } => "mouse:left:down",
            Self::MouseLeftUp { .. } => "mouse:left:up",
            Self::Motion { .. } => "motion",
            Self::Custom(s) => s.as_str(),
        }
    }

    /// Returns the mouse X coordinate if this is a pointer event.
    pub const fn mouse_x(&self) -> Option<i32> {
        match *self {
            Self::MouseLeftDown { x, .. }
            | Self::MouseLeftUp { x, .. }
            | Self::Motion { x, .. } => Some(x),
            Self::Enter | Self::Leave | Self::Custom(_) => None,
        }
    }
}

/// Finite State Machine mirroring `FSM` (`utils/fsm.hpp`) specialized for string states/events
/// and [`TextCallback`] transition actions.
#[derive(Debug, Clone, Default)]
pub struct TextFsm {
    current_state: String,
    states: BTreeSet<String>,
    transitions: BTreeMap<(String, String), (String, Option<TextCallback>)>,
}

impl TextFsm {
    /// Creates an empty finite state machine.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a valid state name (`FSM::addState`).
    pub fn add_state(&mut self, state: impl Into<String>) {
        self.states.insert(state.into());
    }

    /// Registers a transition `(state1, event) -> (state2, callback)` (`FSM::addTransition`).
    pub fn add_transition(
        &mut self,
        state1: impl Into<String>,
        event: impl Into<String>,
        state2: impl Into<String>,
        callback: Option<TextCallback>,
    ) -> VlcResult<()> {
        let s1 = state1.into();
        let s2 = state2.into();
        if !self.states.contains(&s1) || !self.states.contains(&s2) {
            return Err(VlcError::InvalidArg(format!(
                "unknown FSM state in transition: {s1} -> {s2}"
            )));
        }
        self.transitions.insert((s1, event.into()), (s2, callback));
        Ok(())
    }

    /// Returns the current state name (`FSM::getState`).
    pub fn state(&self) -> &str {
        &self.current_state
    }

    /// Sets the current state directly (`FSM::setState`).
    pub fn set_state(&mut self, state: impl Into<String>) -> VlcResult<()> {
        let s = state.into();
        if !self.states.contains(&s) {
            return Err(VlcError::InvalidArg(format!("unknown FSM state: {s}")));
        }
        self.current_state = s;
        Ok(())
    }

    /// Applies an event transition if present and returns any associated callback.
    pub fn handle_transition(&mut self, event: &str) -> Option<TextCallback> {
        let key = (self.current_state.clone(), event.to_owned());
        if let Some((next_state, callback)) = self.transitions.get(&key).cloned() {
            self.current_state = next_state;
            callback
        } else {
            None
        }
    }
}

/// Axis-aligned rectangle mirroring skins2 `rect` and `Position` geometry.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TextRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl TextRect {
    /// Creates a new rectangle.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Computes the intersection of two rectangles (`rect::intersect`), returning `None` if empty.
    pub fn intersect(a: Self, b: Self) -> Option<Self> {
        let left = a.x.max(b.x);
        let top = a.y.max(b.y);
        let right = a.x.saturating_add(a.width).min(b.x.saturating_add(b.width));
        let bottom = a.y.saturating_add(a.height).min(b.y.saturating_add(b.height));
        let width = right - left;
        let height = bottom - top;
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }
}

/// Rendered text bitmap descriptor mirroring `GenericBitmap`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextBitmap {
    pub text: String,
    pub color: u32,
    pub width: i32,
    pub height: i32,
}

impl TextBitmap {
    /// Creates a new rendered bitmap descriptor.
    pub fn new(text: impl Into<String>, color: u32, width: i32, height: i32) -> Self {
        Self {
            text: text.into(),
            color,
            width: width.max(0),
            height: height.max(0),
        }
    }
}

/// Font rasterizer abstraction mirroring `GenericFont::drawString`.
pub trait TextRenderer {
    /// Renders `text` in ARGB `color`, returning `None` on empty/unrenderable text.
    fn draw_string(&self, text: &str, color: u32) -> Option<TextBitmap>;
}

/// Deterministic monospace font renderer suitable for headless layout and unit tests.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FixedFont {
    pub glyph_width: i32,
    pub glyph_height: i32,
}

impl Default for FixedFont {
    fn default() -> Self {
        Self {
            glyph_width: 8,
            glyph_height: 16,
        }
    }
}

impl TextRenderer for FixedFont {
    fn draw_string(&self, text: &str, color: u32) -> Option<TextBitmap> {
        let char_count = text.chars().count() as i32;
        let width = char_count.saturating_mul(self.glyph_width.max(0));
        let height = self.glyph_height.max(0);
        Some(TextBitmap::new(text, color, width, height))
    }
}

/// A single blit operation emitted by [`CtrlText::draw`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextBlit {
    pub bitmap_text: String,
    pub color: u32,
    pub x_src: i32,
    pub y_src: i32,
    pub x_dst: i32,
    pub y_dst: i32,
    pub width: i32,
    pub height: i32,
    pub blend: bool,
}

/// Graphics target abstraction mirroring `OSGraphics::drawBitmap`.
pub trait TextGraphics {
    /// Draws a sub-rectangle of `bitmap` at `(x_dst, y_dst)`.
    fn draw_bitmap(
        &mut self,
        bitmap: &TextBitmap,
        x_src: i32,
        y_src: i32,
        x_dst: i32,
        y_dst: i32,
        width: i32,
        height: i32,
        blend: bool,
    );
}

/// Recording [`TextGraphics`] implementation for deterministic verification.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct RecordedGraphics {
    pub blits: Vec<TextBlit>,
}

impl TextGraphics for RecordedGraphics {
    fn draw_bitmap(
        &mut self,
        bitmap: &TextBitmap,
        x_src: i32,
        y_src: i32,
        x_dst: i32,
        y_dst: i32,
        width: i32,
        height: i32,
        blend: bool,
    ) {
        self.blits.push(TextBlit {
            bitmap_text: bitmap.text.clone(),
            color: bitmap.color,
            x_src,
            y_src,
            x_dst,
            y_dst,
            width,
            height,
            blend,
        });
    }
}

/// Timer state mirroring `OSTimer` (`start` / `stop`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TextTimer {
    pub active: bool,
    pub delay_ms: i64,
    pub delay_tick: VlcTick,
    pub one_shot: bool,
}

impl TextTimer {
    /// Starts or restarts the timer with `delay_ms` and `one_shot` mode.
    pub fn start(&mut self, delay_ms: i64, one_shot: bool) {
        self.active = true;
        self.delay_ms = delay_ms.max(0);
        self.delay_tick = vlc_tick_from_ms(self.delay_ms);
        self.one_shot = one_shot;
    }

    /// Stops the timer.
    pub fn stop(&mut self) {
        self.active = false;
    }
}

/// Pure-Rust port of VLC's `CtrlText` (`modules/gui/skins2/controls/ctrl_text.hpp`).
///
/// Manages text rendering, alignment, automatic/manual circular scrolling,
/// mouse-drag interaction via [`TextFsm`], visibility/variable updates, and
/// timer-driven marquee advances.
#[derive(Debug, Clone)]
pub struct CtrlText {
    fsm: TextFsm,
    variable_text: String,
    last_event: Option<TextEvent>,
    color: u32,
    scroll_mode: Scrolling,
    alignment: Align,
    help: String,
    visible: bool,
    focusable: bool,
    position: Option<TextRect>,
    img: Option<TextBitmap>,
    img_double: Option<TextBitmap>,
    curr_is_double: bool,
    x_pos: i32,
    x_offset: i32,
    timer: TextTimer,
    mouse_captured: bool,
    layout_notifications: u64,
    last_notified_size: Option<(i32, i32)>,
}

impl CtrlText {
    /// Creates a new `CtrlText` control and initializes its FSM and initial bitmaps.
    ///
    /// Mirrors `CtrlText::CtrlText(...)` in `ctrl_text.hpp` / `ctrl_text.cpp`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        initial_text: impl Into<String>,
        renderer: &dyn TextRenderer,
        help: impl Into<String>,
        color: u32,
        visible: bool,
        focusable: bool,
        scroll_mode: Scrolling,
        alignment: Align,
    ) -> Self {
        let mut fsm = TextFsm::new();
        for state in [
            TextState::Still,
            TextState::Moving,
            TextState::Manual1,
            TextState::Manual2,
            TextState::OutStill,
            TextState::OutMoving,
        ] {
            fsm.add_state(state.as_str());
        }

        // Transitions are guaranteed valid because all states above were registered.
        let _ = fsm.add_transition("still", "leave", "outStill", None);
        let _ = fsm.add_transition("outStill", "enter", "still", None);

        match scroll_mode {
            Scrolling::Manual => {
                let _ = fsm.add_transition(
                    "still",
                    "mouse:left:down",
                    "manual1",
                    Some(TextCallback::ToManual),
                );
                let _ = fsm.add_transition(
                    "manual1",
                    "mouse:left:up",
                    "still",
                    Some(TextCallback::ManualStill),
                );
                let _ = fsm.add_transition(
                    "manual1",
                    "motion",
                    "manual1",
                    Some(TextCallback::Move),
                );
            }
            Scrolling::Automatic => {
                let _ = fsm.add_transition(
                    "still",
                    "mouse:left:down",
                    "manual1",
                    Some(TextCallback::ToManual),
                );
                let _ = fsm.add_transition(
                    "manual1",
                    "mouse:left:up",
                    "moving",
                    Some(TextCallback::ManualMoving),
                );
                let _ = fsm.add_transition(
                    "moving",
                    "mouse:left:down",
                    "manual2",
                    Some(TextCallback::ToManual),
                );
                let _ = fsm.add_transition(
                    "manual2",
                    "mouse:left:up",
                    "still",
                    Some(TextCallback::ManualStill),
                );
                let _ = fsm.add_transition(
                    "manual1",
                    "motion",
                    "manual1",
                    Some(TextCallback::Move),
                );
                let _ = fsm.add_transition(
                    "manual2",
                    "motion",
                    "manual2",
                    Some(TextCallback::Move),
                );
                let _ = fsm.add_transition("moving", "leave", "outMoving", None);
                let _ = fsm.add_transition("outMoving", "enter", "moving", None);
            }
            Scrolling::None => {}
        }

        let initial_state = if scroll_mode != Scrolling::Automatic {
            TextState::OutStill.as_str()
        } else {
            TextState::OutMoving.as_str()
        };
        let _ = fsm.set_state(initial_state);

        let initial_text = initial_text.into();
        let mut ctrl = Self {
            fsm,
            variable_text: initial_text.clone(),
            last_event: None,
            color,
            scroll_mode,
            alignment,
            help: help.into(),
            visible,
            focusable,
            position: None,
            img: None,
            img_double: None,
            curr_is_double: false,
            x_pos: 0,
            x_offset: 0,
            timer: TextTimer::default(),
            mouse_captured: false,
            layout_notifications: 0,
            last_notified_size: None,
        };
        ctrl.set_pictures(&initial_text, renderer);
        ctrl
    }

    /// Returns the custom RTTI control type (`"text"`).
    pub const fn get_type(&self) -> &'static str {
        CTRL_TEXT_TYPE
    }

    /// Returns the current FSM state string.
    pub fn state(&self) -> &str {
        self.fsm.state()
    }

    /// Returns the help string associated with this control.
    pub fn help_text(&self) -> &str {
        &self.help
    }

    /// Returns the current text string.
    pub fn text(&self) -> &str {
        &self.variable_text
    }

    /// Returns the current ARGB text color.
    pub const fn color(&self) -> u32 {
        self.color
    }

    /// Returns the configured scrolling mode.
    pub const fn scroll_mode(&self) -> Scrolling {
        self.scroll_mode
    }

    /// Returns the configured horizontal alignment.
    pub const fn alignment(&self) -> Align {
        self.alignment
    }

    /// Returns whether the control is visible.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns whether the control can gain focus (`m_pFocus`).
    pub const fn is_focusable(&self) -> bool {
        self.focusable
    }

    /// Sets whether the control can gain focus.
    pub fn set_focus(&mut self, focusable: bool) {
        self.focusable = focusable;
    }

    /// Returns the current layout position rectangle, if assigned.
    pub const fn position(&self) -> Option<TextRect> {
        self.position
    }

    /// Sets the control's layout position and invokes [`Self::on_position_change`].
    pub fn set_position(&mut self, pos: Option<TextRect>) {
        self.position = pos;
        self.on_position_change();
    }

    /// Updates the control's width and height (if positioned) and invokes [`Self::on_resize`].
    pub fn resize(&mut self, width: i32, height: i32) {
        if let Some(pos) = &mut self.position {
            pos.width = width;
            pos.height = height;
        }
        self.on_resize();
    }

    /// Returns the current horizontal scroll offset (`m_xPos`, always `<= 0` during scrolling).
    pub const fn x_pos(&self) -> i32 {
        self.x_pos
    }

    /// Returns the active timer state (`m_pTimer`).
    pub const fn timer(&self) -> TextTimer {
        self.timer
    }

    /// Returns whether the control currently holds mouse capture.
    pub const fn is_mouse_captured(&self) -> bool {
        self.mouse_captured
    }

    /// Returns how many times `notifyLayout` was triggered.
    pub const fn layout_notifications(&self) -> u64 {
        self.layout_notifications
    }

    /// Returns the `(width, height)` passed to the most recent `notifyLayout`.
    pub const fn last_notified_size(&self) -> Option<(i32, i32)> {
        self.last_notified_size
    }

    /// Returns a reference to the currently selected bitmap (`m_pCurrImg`).
    pub fn current_image(&self) -> Option<&TextBitmap> {
        if self.curr_is_double {
            self.img_double.as_ref()
        } else {
            self.img.as_ref()
        }
    }

    /// Handles an incoming event through the control's FSM (`CtrlText::handleEvent`).
    pub fn handle_event(&mut self, event: TextEvent) {
        self.last_event = Some(event.clone());
        if let Some(callback) = self.fsm.handle_transition(event.as_str()) {
            self.execute_callback(callback);
        }
    }

    /// Checks whether local coordinates `(x, y)` fall inside the control (`CtrlText::mouseOver`).
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        if !self.focusable {
            return false;
        }
        if self.current_image().is_some() {
            if let Some(pos) = self.position {
                return x >= 0 && x < pos.width && y >= 0 && y < pos.height;
            }
        }
        false
    }

    /// Draws the control onto `graphics` within clip `(x_dest, y_dest, w, h)` (`CtrlText::draw`).
    pub fn draw(
        &self,
        graphics: &mut dyn TextGraphics,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
    ) {
        let clip = TextRect::new(x_dest, y_dest, w, h);
        let Some(pos) = self.position else {
            return;
        };
        let Some(curr_img) = self.current_image() else {
            return;
        };

        let width = (curr_img.width + self.x_pos).min(pos.width);
        let height = curr_img.height.min(pos.height);
        if width > 0 && height > 0 {
            let offset = if self.alignment == Align::Left {
                0
            } else if self.alignment == Align::Right && width < pos.width {
                pos.width - width
            } else if self.alignment == Align::Center && width < pos.width {
                (pos.width - width) / 2
            } else {
                0
            };

            let region = TextRect::new(pos.x + offset, pos.y, width, height);
            if let Some(inter) = TextRect::intersect(region, clip) {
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

    /// Sets the control text and optional color, immediately updating observers
    /// (`CtrlText::setText`).
    pub fn set_text(
        &mut self,
        text: impl Into<String>,
        color: u32,
        renderer: &dyn TextRenderer,
    ) {
        if color != DEFAULT_TEXT_COLOR {
            self.color = color;
        }
        self.variable_text = text.into();
        self.on_var_text_update(renderer);
    }

    /// Notification handler when the observed text variable changes (`onUpdate(Subject<VarText>&)`).
    pub fn on_var_text_update(&mut self, renderer: &dyn TextRenderer) {
        if self.visible {
            let text = self.variable_text.clone();
            self.set_pictures(&text, renderer);
            self.update_context();
            if let Some(pos) = self.position {
                self.notify_layout(pos.width, pos.height);
            }
        }
    }

    /// Notification handler when the visibility variable changes (`onUpdate(Subject<VarBool>&)`).
    pub fn on_var_visible_update(&mut self, visible: bool, renderer: &dyn TextRenderer) {
        self.visible = visible;
        if self.visible {
            let text = self.variable_text.clone();
            self.set_pictures(&text, renderer);
            self.update_context();
        }
        if let Some(pos) = self.position {
            self.notify_layout(pos.width, pos.height);
        }
    }

    /// Advances the marquee scroll by one timer step (`CmdUpdateText::execute`).
    pub fn on_timer_tick(&mut self) {
        self.execute_callback(TextCallback::UpdateText);
    }

    /// Updates context when control position changes (`CtrlText::onPositionChange`).
    pub fn on_position_change(&mut self) {
        self.update_context();
    }

    /// Updates context when control dimensions change (`CtrlText::onResize`).
    pub fn on_resize(&mut self) {
        self.update_context();
    }

    /// Rebuilds the single (`m_pImg`) and circular double (`m_pImgDouble`) bitmaps
    /// (`CtrlText::setPictures`).
    fn set_pictures(&mut self, text: &str, renderer: &dyn TextRenderer) {
        self.img = renderer.draw_string(text, self.color);
        if self.img.is_none() {
            return;
        }
        let double_string = format!("{text}{SEPARATOR_STRING}{text}");
        self.img_double = renderer.draw_string(&double_string, self.color);
    }

    /// Reconciles active bitmap, scroll timer, and initial alignment offset (`CtrlText::updateContext`).
    fn update_context(&mut self) {
        let (Some(img), Some(pos)) = (self.img.as_ref(), self.position) else {
            return;
        };

        if img.width < pos.width {
            self.curr_is_double = false;
            self.timer.stop();
            self.x_pos = 0;
        } else {
            self.curr_is_double = true;
        }

        let state = self.fsm.state();
        if state == "moving" || state == "outMoving" {
            if self.curr_is_double {
                self.timer.start(MOVING_TEXT_DELAY_MS, false);
            } else {
                self.timer.stop();
            }
        }

        if self.alignment == Align::Right && pos.width < img.width {
            self.x_pos = pos.width - img.width;
        } else if self.alignment == Align::Center && pos.width < img.width {
            self.x_pos = (pos.width - img.width) / 2;
        } else {
            self.x_pos = 0;
        }
    }

    /// Wraps `position` into `(-period, 0]` where `period = img_double.width - img.width`
    /// (`CtrlText::adjust`).
    pub fn adjust(&self, position: &mut i32) {
        let (Some(img), Some(img_double)) = (self.img.as_ref(), self.img_double.as_ref()) else {
            return;
        };
        let period = img_double.width - img.width;
        if period <= 0 {
            *position = 0;
            return;
        }
        *position %= period;
        if *position > 0 {
            *position -= period;
        }
    }

    fn execute_callback(&mut self, callback: TextCallback) {
        match callback {
            TextCallback::ToManual => {
                let mouse_x = self
                    .last_event
                    .as_ref()
                    .and_then(TextEvent::mouse_x)
                    .unwrap_or(0);
                self.x_offset = mouse_x - self.x_pos;
                self.timer.stop();
                self.mouse_captured = true;
            }
            TextCallback::ManualMoving => {
                self.mouse_captured = false;
                if self.curr_is_double && self.img_double.is_some() {
                    self.timer.start(MOVING_TEXT_DELAY_MS, false);
                }
            }
            TextCallback::ManualStill => {
                self.mouse_captured = false;
            }
            TextCallback::Move => {
                if self.curr_is_double && self.img_double.is_some() {
                    let mouse_x = self
                        .last_event
                        .as_ref()
                        .and_then(TextEvent::mouse_x)
                        .unwrap_or(0);
                    let mut pos = mouse_x - self.x_offset;
                    self.adjust(&mut pos);
                    self.x_pos = pos;
                    if let Some(rect) = self.position {
                        self.notify_layout(rect.width, rect.height);
                    }
                }
            }
            TextCallback::UpdateText => {
                let mut pos = self.x_pos - MOVING_TEXT_STEP;
                self.adjust(&mut pos);
                self.x_pos = pos;
                if let Some(rect) = self.position {
                    self.notify_layout(rect.width, rect.height);
                }
            }
        }
    }

    fn notify_layout(&mut self, width: i32, height: i32) {
        self.layout_notifications += 1;
        self.last_notified_size = Some((width, height));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_scroll_fsm_and_timer_transitions() {
        let font = FixedFont::default(); // 8x16 glyphs
        let mut ctrl = CtrlText::new(
            "Now Playing: Long Track Title",
            &font,
            "Track title",
            0xFF11_2233,
            true,
            true,
            Scrolling::Automatic,
            Align::Left,
        );
        assert_eq!(ctrl.get_type(), "text");
        assert_eq!(ctrl.state(), "outMoving");

        // Control narrower than text -> activates double bitmap & 30ms scroll timer
        ctrl.set_position(Some(TextRect::new(10, 20, 80, 16)));
        assert!(ctrl.timer().active);
        assert_eq!(ctrl.timer().delay_ms, MOVING_TEXT_DELAY_MS);
        assert_eq!(ctrl.timer().delay_tick, MOVING_TEXT_DELAY_TICK);

        // Hover, press left button to enter manual2 (pauses timer, captures mouse), release to still
        ctrl.handle_event(TextEvent::Enter);
        assert_eq!(ctrl.state(), "moving");
        ctrl.handle_event(TextEvent::MouseLeftDown { x: 25, y: 8 });
        assert_eq!(ctrl.state(), "manual2");
        assert!(!ctrl.timer().active);
        assert!(ctrl.is_mouse_captured());

        ctrl.handle_event(TextEvent::MouseLeftUp { x: 25, y: 8 });
        assert_eq!(ctrl.state(), "still");
        assert!(!ctrl.is_mouse_captured());
        assert!(!ctrl.timer().active);

        // Drag from still -> manual1 -> release resumes moving and timer
        ctrl.handle_event(TextEvent::MouseLeftDown { x: 30, y: 8 });
        assert_eq!(ctrl.state(), "manual1");
        ctrl.handle_event(TextEvent::Motion { x: 20, y: 8 });
        assert_eq!(ctrl.x_pos(), -10);
        ctrl.handle_event(TextEvent::MouseLeftUp { x: 20, y: 8 });
        assert_eq!(ctrl.state(), "moving");
        assert!(ctrl.timer().active);
    }

    #[test]
    fn alignment_draw_and_default_color_preservation() {
        let font = FixedFont::default(); // "ABCD" = 32x16
        let mut ctrl = CtrlText::new(
            "ABCD",
            &font,
            "",
            0xFFAA_BBCC,
            true,
            true,
            Scrolling::None,
            Align::Center,
        );
        assert_eq!(ctrl.state(), "outStill");
        ctrl.set_position(Some(TextRect::new(100, 50, 80, 20)));
        assert!(!ctrl.timer().active);
        assert!(ctrl.mouse_over(0, 0));
        assert!(!ctrl.mouse_over(80, 0));

        // Center offset = (80 - 32) / 2 = 24 -> dst x = 124
        let mut gfx = RecordedGraphics::default();
        ctrl.draw(&mut gfx, 0, 0, 300, 300);
        assert_eq!(gfx.blits.len(), 1);
        assert_eq!(gfx.blits[0].x_dst, 124);
        assert_eq!(gfx.blits[0].y_dst, 50);
        assert_eq!(gfx.blits[0].width, 32);
        assert_eq!(gfx.blits[0].height, 16);

        // set_text with DEFAULT_TEXT_COLOR preserves existing color
        ctrl.set_text("XY", DEFAULT_TEXT_COLOR, &font);
        assert_eq!(ctrl.color(), 0xFFAA_BBCC);
        assert_eq!(ctrl.text(), "XY");
    }

    #[test]
    fn circular_scroll_adjust_and_timer_tick_wrap() {
        let font = FixedFont::default(); // 8px per char
        let mut ctrl = CtrlText::new(
            "1234567890",
            &font,
            "",
            0xFFFF_0000,
            true,
            false,
            Scrolling::Automatic,
            Align::Left,
        );
        ctrl.set_position(Some(TextRect::new(0, 0, 40, 16)));
        // Period = (10 + 3 + 10)*8 - 10*8 = 13 * 8 = 104
        let mut pos = 5;
        ctrl.adjust(&mut pos);
        assert_eq!(pos, -99);

        for _ in 0..104 {
            ctrl.on_timer_tick();
        }
        assert_eq!(ctrl.x_pos(), 0);
        assert_eq!(ctrl.layout_notifications(), 104);
    }

    #[test]
    fn manual_mode_and_visibility_updates() {
        let font = FixedFont::default();
        let mut ctrl = CtrlText::new(
            "Short",
            &font,
            "",
            0xFF00_FF00,
            false,
            true,
            Scrolling::Manual,
            Align::Right,
        );
        ctrl.set_position(Some(TextRect::new(0, 0, 100, 20)));
        // Hidden: text update does not notify layout
        ctrl.set_text("A very long string that overflows", 0xFF00_00FF, &font);
        assert_eq!(ctrl.layout_notifications(), 0);

        // Becoming visible triggers picture rebuild, context update, and layout notification
        ctrl.on_var_visible_update(true, &font);
        assert!(ctrl.is_visible());
        assert_eq!(ctrl.layout_notifications(), 1);
        assert_eq!(ctrl.last_notified_size(), Some((100, 20)));
        // Right alignment with overflowing text positions right edge at control width
        assert!(ctrl.x_pos() < 0);
        // Manual mode never starts the automatic timer
        assert!(!ctrl.timer().active);
    }
}
