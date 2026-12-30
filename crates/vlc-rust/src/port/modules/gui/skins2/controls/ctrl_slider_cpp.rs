//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_slider.cpp`
//! (and its paired declaration `ctrl_slider.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/controls/ctrl_slider.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière, Erwan Tulou
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC headers)

use std::collections::{BTreeMap, BTreeSet};

#[allow(unused_imports)]
use crate::prelude::*;

/// Computes the new percentage after a scroll step (`scroll` helper in `ctrl_slider.cpp`).
#[inline]
pub fn scroll(up: bool, pct: f32, step: f32) -> f32 {
    pct + if up { step } else { -step }
}

/// Axis-aligned integer rectangle mirroring `skins2` `rect` (`utils/position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default, Hash)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` if `inner` (`rect2`) is completely included in `outer` (`rect1`).
    pub const fn is_included(inner: &Self, outer: &Self) -> bool {
        inner.x >= outer.x
            && inner.x + inner.width <= outer.x + outer.width
            && inner.y >= outer.y
            && inner.y + inner.height <= outer.y + outer.height
    }

    /// Returns `true` if two rectangles are disjoint.
    pub const fn are_disjunct(rect2: &Self, rect1: &Self) -> bool {
        rect2.y + rect2.height - 1 < rect1.y
            || rect2.y > rect1.y + rect1.height - 1
            || rect2.x > rect1.x + rect1.width - 1
            || rect2.x + rect2.width - 1 < rect1.x
    }

    /// Returns the intersection of two rectangles, or `None` if disjoint/empty.
    pub fn intersect(rect1: &Self, rect2: &Self) -> Option<Self> {
        if Self::are_disjunct(rect1, rect2) {
            return None;
        }
        let left = rect1.x.max(rect2.x);
        let right = (rect1.x + rect1.width - 1).min(rect2.x + rect2.width - 1);
        let top = rect1.y.max(rect2.y);
        let bottom = (rect1.y + rect1.height - 1).min(rect2.y + rect2.height - 1);
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }

    /// Returns the bounding union of two rectangles, or `None` if resulting dimensions are non-positive.
    pub fn join(rect1: &Self, rect2: &Self) -> Option<Self> {
        let left = rect1.x.min(rect2.x);
        let right = (rect1.x + rect1.width - 1).max(rect2.x + rect2.width - 1);
        let top = rect1.y.min(rect2.y);
        let bottom = (rect1.y + rect1.height - 1).max(rect2.y + rect2.height - 1);
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }
}

/// Control bounding box (`Position` in `utils/position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ControlPosition {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl ControlPosition {
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }
}

/// Mouse button (`EvtMouse::ButtonType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

impl MouseButton {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Middle => "middle",
            Self::Right => "right",
        }
    }
}

/// Mouse button action (`EvtMouse::ActionType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MouseAction {
    Down,
    Up,
    DblClick,
}

impl MouseAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Up => "up",
            Self::DblClick => "dblclick",
        }
    }
}

/// Scroll direction (`EvtScroll::Direction_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ScrollDirection {
    Up,
    Down,
}

/// Input event dispatched to slider controls (`EvtGeneric` hierarchy).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SliderEvent {
    Enter,
    Leave,
    Motion {
        x: i32,
        y: i32,
    },
    Mouse {
        x: i32,
        y: i32,
        button: MouseButton,
        action: MouseAction,
    },
    Scroll {
        x: i32,
        y: i32,
        direction: ScrollDirection,
    },
    Custom(String),
}

impl SliderEvent {
    /// Returns the canonical FSM event string (`EvtGeneric::getAsString()`).
    pub fn as_string(&self) -> String {
        match self {
            Self::Enter => "enter".to_string(),
            Self::Leave => "leave".to_string(),
            Self::Motion { .. } => "motion".to_string(),
            Self::Mouse { button, action, .. } => {
                format!("mouse:{}:{}", button.as_str(), action.as_str())
            }
            Self::Scroll { .. } => "scroll".to_string(),
            Self::Custom(s) => s.clone(),
        }
    }
}

/// Percentage variable (`VarPercent`) observed by slider controls.
#[derive(Debug, Clone, PartialEq)]
pub struct VarPercent {
    value: f32,
    step: f32,
}

impl Default for VarPercent {
    fn default() -> Self {
        Self::new(0.0)
    }
}

impl VarPercent {
    pub const DEFAULT_STEP: f32 = 0.05;

    pub fn new(initial: f32) -> Self {
        Self {
            value: initial.clamp(0.0, 1.0),
            step: Self::DEFAULT_STEP,
        }
    }

    pub fn get(&self) -> f32 {
        self.value
    }

    /// Sets the value clamped to `[0.0, 1.0]` and returns whether it changed.
    pub fn set(&mut self, percentage: f32) -> bool {
        let clamped = if percentage.is_nan() {
            0.0
        } else {
            percentage.clamp(0.0, 1.0)
        };
        if (clamped - self.value).abs() > f32::EPSILON {
            self.value = clamped;
            true
        } else {
            false
        }
    }

    pub fn get_step(&self) -> f32 {
        self.step
    }

    pub fn set_step(&mut self, step: f32) {
        self.step = step;
    }

    pub fn increment(&mut self, num: i32) -> bool {
        self.set(self.value + (num as f32) * self.step)
    }
}

/// Curve abstraction matching `Bezier` methods used by `CtrlSliderCursor` and `CtrlSliderBg`.
pub trait SliderCurve {
    fn get_width(&self) -> i32;
    fn get_height(&self) -> i32;
    fn get_point(&self, t: f32) -> (i32, i32);
    fn get_nearest_percent(&self, x: i32, y: i32) -> f32;
    fn get_min_dist(&self, x: i32, y: i32, x_scale: f32, y_scale: f32) -> f32;
}

/// Pure-Rust Bezier curve implementation mirroring `skins2/utils/bezier.hpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct BezierCurve {
    points_x: Vec<i32>,
    points_y: Vec<i32>,
    percents: Vec<f32>,
    width: i32,
    height: i32,
}

impl BezierCurve {
    pub const MAX_BEZIER_POINT: usize = 1023;

    /// Builds a sampled Bezier curve from control point abscissas and ordinates.
    pub fn new(abscissas: &[f32], ordinates: &[f32]) -> VlcResult<Self> {
        if abscissas.len() != ordinates.len() || abscissas.is_empty() {
            return Err(VlcError::InvalidArg(
                "bezier control point arrays must be non-empty and equal length".to_string(),
            ));
        }

        let n = abscissas.len() - 1;
        let mut fact = Vec::with_capacity(abscissas.len());
        let mut acc = 1.0_f32;
        fact.push(1.0);
        for i in 1..=n {
            acc *= i as f32;
            fact.push(acc);
        }

        let mut points_x = Vec::with_capacity(Self::MAX_BEZIER_POINT + 1);
        let mut points_y = Vec::with_capacity(Self::MAX_BEZIER_POINT + 1);
        let mut percents = Vec::with_capacity(Self::MAX_BEZIER_POINT + 1);

        for step in 0..=Self::MAX_BEZIER_POINT {
            let t = step as f32 / Self::MAX_BEZIER_POINT as f32;
            let mut fx = 0.0_f32;
            let mut fy = 0.0_f32;
            for i in 0..=n {
                let binom = fact[n] / (fact[i] * fact[n - i]);
                let coeff = binom * t.powi(i as i32) * (1.0 - t).powi((n - i) as i32);
                fx += coeff * abscissas[i];
                fy += coeff * ordinates[i];
            }
            let ix = fx.round() as i32;
            let iy = fy.round() as i32;
            if points_x.last().copied() != Some(ix) || points_y.last().copied() != Some(iy) {
                points_x.push(ix);
                points_y.push(iy);
                percents.push(t);
            }
        }

        let width = points_x.iter().copied().max().unwrap_or(0);
        let height = points_y.iter().copied().max().unwrap_or(0);

        Ok(Self {
            points_x,
            points_y,
            percents,
            width,
            height,
        })
    }

    fn find_nearest_point(&self, x: i32, y: i32) -> usize {
        let mut best_idx = 0;
        let mut best_dist_sq = i64::MAX;
        for (idx, (&px, &py)) in self.points_x.iter().zip(self.points_y.iter()).enumerate() {
            let dx = (px - x) as i64;
            let dy = (py - y) as i64;
            let dist_sq = dx * dx + dy * dy;
            if dist_sq < best_dist_sq {
                best_dist_sq = dist_sq;
                best_idx = idx;
            }
        }
        best_idx
    }
}

impl SliderCurve for BezierCurve {
    fn get_width(&self) -> i32 {
        self.width
    }

    fn get_height(&self) -> i32 {
        self.height
    }

    fn get_point(&self, t: f32) -> (i32, i32) {
        let clamped = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
        if self.percents.is_empty() {
            return (0, 0);
        }
        let mut best_idx = 0;
        let mut best_diff = f32::MAX;
        for (idx, &p) in self.percents.iter().enumerate() {
            let diff = (p - clamped).abs();
            if diff <= best_diff {
                best_diff = diff;
                best_idx = idx;
            }
        }
        (self.points_x[best_idx], self.points_y[best_idx])
    }

    fn get_nearest_percent(&self, x: i32, y: i32) -> f32 {
        if self.percents.is_empty() {
            return 0.0;
        }
        let idx = self.find_nearest_point(x, y);
        self.percents[idx]
    }

    fn get_min_dist(&self, x: i32, y: i32, x_scale: f32, y_scale: f32) -> f32 {
        if self.points_x.is_empty() {
            return f32::MAX;
        }
        let idx = self.find_nearest_point(x, y);
        let dx = (self.points_x[idx] - x) as f32 * x_scale;
        let dy = (self.points_y[idx] - y) as f32 * y_scale;
        (dx * dx + dy * dy).sqrt()
    }
}

/// Bitmap/graphics surface descriptor used by slider cursor and background controls.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SliderBitmap {
    pub id: String,
    pub width: i32,
    pub height: i32,
    /// Optional alpha/hit mask (`width * height` booleans). When `None`, any coordinate inside
    /// `[0, width) x [0, height)` hits.
    pub hit_mask: Option<Vec<bool>>,
}

impl SliderBitmap {
    pub fn new(id: impl Into<String>, width: i32, height: i32) -> Self {
        Self {
            id: id.into(),
            width,
            height,
            hit_mask: None,
        }
    }

    pub fn with_hit_mask(mut self, mask: Vec<bool>) -> Self {
        self.hit_mask = Some(mask);
        self
    }

    /// Hit-tests `(x, y)` against this bitmap (`OSGraphics::hit`).
    pub fn hit(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return false;
        }
        if let Some(mask) = &self.hit_mask {
            let idx = (y as usize) * (self.width as usize) + (x as usize);
            mask.get(idx).copied().unwrap_or(false)
        } else {
            true
        }
    }
}

/// Scaled bitmap created by `CtrlSliderBg::setCurrentImage`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ScaledSliderBitmap {
    pub source_id: String,
    pub width: i32,
    pub height: i32,
}

/// Recorded draw operation emitted by `CtrlSliderCursor::draw` and `CtrlSliderBg::draw`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DrawOp {
    pub source_id: String,
    pub x_src: i32,
    pub y_src: i32,
    pub x_dest: i32,
    pub y_dest: i32,
    pub width: i32,
    pub height: i32,
}

/// Rendering target receiving clipped blit calls from `CtrlSliderCursor` and `CtrlSliderBg`.
pub trait SliderRenderTarget {
    fn draw_graphics(
        &mut self,
        source: &SliderBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    );

    fn draw_bitmap(
        &mut self,
        source: &ScaledSliderBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    );
}

/// Simple render target that records draw calls for inspection/testing.
#[derive(Debug, Default, Clone)]
pub struct RecordingRenderTarget {
    pub ops: Vec<DrawOp>,
}

impl SliderRenderTarget for RecordingRenderTarget {
    fn draw_graphics(
        &mut self,
        source: &SliderBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        self.ops.push(DrawOp {
            source_id: source.id.clone(),
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
        });
    }

    fn draw_bitmap(
        &mut self,
        source: &ScaledSliderBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        self.ops.push(DrawOp {
            source_id: source.source_id.clone(),
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
        });
    }
}

/// Layout invalidation notification (`CtrlGeneric::notifyLayout`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LayoutNotification {
    pub width: i32,
    pub height: i32,
    pub x_offset: i32,
    pub y_offset: i32,
}

/// Visual state of `CtrlSliderCursor` inside its FSM.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CursorImageState {
    Up,
    Over,
    Down,
}

/// Callback command identifier for `CtrlSliderCursor` FSM transitions.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CursorCommand {
    OverDown,
    DownOver,
    OverUp,
    UpOver,
    Move,
    Scroll,
}

/// Finite State Machine (`FSM` in `utils/fsm.hpp`) driving `CtrlSliderCursor`.
#[derive(Debug, Clone)]
pub struct SliderFsm {
    current_state: String,
    states: BTreeSet<String>,
    transitions: BTreeMap<(String, String), (String, Option<CursorCommand>)>,
}

impl Default for SliderFsm {
    fn default() -> Self {
        Self::new()
    }
}

impl SliderFsm {
    pub fn new() -> Self {
        Self {
            current_state: String::new(),
            states: BTreeSet::new(),
            transitions: BTreeMap::new(),
        }
    }

    pub fn add_state(&mut self, state: impl Into<String>) {
        self.states.insert(state.into());
    }

    pub fn add_transition(
        &mut self,
        state1: impl Into<String>,
        event: impl Into<String>,
        state2: impl Into<String>,
        cmd: Option<CursorCommand>,
    ) {
        self.transitions
            .insert((state1.into(), event.into()), (state2.into(), cmd));
    }

    pub fn state(&self) -> &str {
        &self.current_state
    }

    pub fn set_state(&mut self, state: impl Into<String>) {
        let s = state.into();
        if self.states.contains(&s) {
            self.current_state = s;
        }
    }

    /// Transitions state on `event` and returns the associated callback command if any.
    pub fn handle_transition(&mut self, event: &str) -> Option<CursorCommand> {
        let key = (self.current_state.clone(), event.to_string());
        if let Some((next_state, cmd)) = self.transitions.get(&key).cloned() {
            self.current_state = next_state;
            cmd
        } else {
            None
        }
    }
}

/// Cursor control of a slider (`CtrlSliderCursor` in `ctrl_slider.hpp/.cpp`).
#[derive(Debug, Clone)]
pub struct CtrlSliderCursor<C: SliderCurve> {
    fsm: SliderFsm,
    tooltip: String,
    help: String,
    visible: bool,
    width: i32,
    height: i32,
    position: ControlPosition,
    last_cursor_rect: Rect,
    x_offset: i32,
    y_offset: i32,
    last_event: Option<SliderEvent>,
    curve: C,
    img_up: Option<SliderBitmap>,
    img_over: Option<SliderBitmap>,
    img_down: Option<SliderBitmap>,
    current_img: CursorImageState,
    mouse_captured: bool,
    layout_updates: Vec<LayoutNotification>,
}

impl<C: SliderCurve> CtrlSliderCursor<C> {
    pub fn new(
        img_up: Option<SliderBitmap>,
        img_over: Option<SliderBitmap>,
        img_down: Option<SliderBitmap>,
        curve: C,
        visible: bool,
        tooltip: impl Into<String>,
        help: impl Into<String>,
    ) -> Self {
        let width = curve.get_width();
        let height = curve.get_height();

        let mut fsm = SliderFsm::new();
        fsm.add_state("up");
        fsm.add_state("over");
        fsm.add_state("down");

        fsm.add_transition("over", "mouse:left:down", "down", Some(CursorCommand::OverDown));
        fsm.add_transition("down", "mouse:left:up", "over", Some(CursorCommand::DownOver));
        fsm.add_transition("over", "leave", "up", Some(CursorCommand::OverUp));
        fsm.add_transition("up", "enter", "over", Some(CursorCommand::UpOver));
        fsm.add_transition("down", "motion", "down", Some(CursorCommand::Move));
        fsm.add_transition("over", "scroll", "over", Some(CursorCommand::Scroll));

        fsm.set_state("up");

        Self {
            fsm,
            tooltip: tooltip.into(),
            help: help.into(),
            visible,
            width,
            height,
            position: ControlPosition::new(0, 0, width, height),
            last_cursor_rect: Rect::default(),
            x_offset: 0,
            y_offset: 0,
            last_event: None,
            curve,
            img_up,
            img_over,
            img_down,
            current_img: CursorImageState::Up,
            mouse_captured: false,
            layout_updates: Vec::new(),
        }
    }

    pub fn is_scrollable(&self) -> bool {
        true
    }

    pub fn get_tooltip_text(&self) -> &str {
        &self.tooltip
    }

    pub fn get_help_text(&self) -> &str {
        &self.help
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn get_type(&self) -> &'static str {
        "slider_cursor"
    }

    pub fn fsm_state(&self) -> &str {
        self.fsm.state()
    }

    pub fn current_image_state(&self) -> CursorImageState {
        self.current_img
    }

    pub fn is_mouse_captured(&self) -> bool {
        self.mouse_captured
    }

    pub fn position(&self) -> ControlPosition {
        self.position
    }

    pub fn set_position(&mut self, pos: ControlPosition, var: &VarPercent) {
        self.position = pos;
        self.on_position_change(var);
    }

    pub fn last_cursor_rect(&self) -> Rect {
        self.last_cursor_rect
    }

    pub fn take_layout_updates(&mut self) -> Vec<LayoutNotification> {
        std::mem::take(&mut self.layout_updates)
    }

    pub fn curve(&self) -> &C {
        &self.curve
    }

    fn active_image(&self) -> Option<&SliderBitmap> {
        match self.current_img {
            CursorImageState::Up => self.img_up.as_ref(),
            CursorImageState::Over => self.img_over.as_ref(),
            CursorImageState::Down => self.img_down.as_ref(),
        }
    }

    /// Handles an incoming event through the cursor FSM (`CtrlSliderCursor::handleEvent`).
    pub fn handle_event(&mut self, event: SliderEvent, var: &mut VarPercent) {
        let evt_str = event.as_string();
        self.last_event = Some(event);
        if let Some(cmd) = self.fsm.handle_transition(&evt_str) {
            match cmd {
                CursorCommand::OverDown => self.cmd_over_down(var),
                CursorCommand::DownOver => self.cmd_down_over(var),
                CursorCommand::UpOver => self.cmd_up_over(var),
                CursorCommand::OverUp => self.cmd_over_up(var),
                CursorCommand::Move => self.cmd_move(var),
                CursorCommand::Scroll => self.cmd_scroll(var),
            }
        }
    }

    /// Checks whether `(x, y)` (control-relative) hits the cursor (`CtrlSliderCursor::mouseOver`).
    pub fn mouse_over(&self, x: i32, y: i32, var: &VarPercent) -> bool {
        let Some(img) = self.active_image() else {
            return false;
        };
        let (mut x_pos, mut y_pos) = self.curve.get_point(var.get());
        let (factor_x, factor_y) = self.get_resize_factors();
        x_pos = (x_pos as f32 * factor_x) as i32;
        y_pos = (y_pos as f32 * factor_y) as i32;

        img.hit(x - x_pos + img.width / 2, y - y_pos + img.height / 2)
    }

    /// Draws the cursor clipped to `(x_dest, y_dest, w, h)` (`CtrlSliderCursor::draw`).
    pub fn draw(
        &self,
        target: &mut dyn SliderRenderTarget,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
    ) {
        let Some(img) = self.active_image() else {
            return;
        };
        let clip = Rect::new(x_dest, y_dest, w, h);
        if let Some(inter) = Rect::intersect(&self.last_cursor_rect, &clip) {
            target.draw_graphics(
                img,
                inter.x - self.last_cursor_rect.x,
                inter.y - self.last_cursor_rect.y,
                inter.x,
                inter.y,
                inter.width,
                inter.height,
            );
        }
    }

    /// Called when the control position changes (`CtrlSliderCursor::onPositionChange`).
    pub fn on_position_change(&mut self, var: &VarPercent) {
        self.last_cursor_rect = self.get_current_cursor_rect(var);
    }

    /// Called when the control is resized (`CtrlSliderCursor::onResize`).
    pub fn on_resize(&mut self, var: &VarPercent) {
        self.on_position_change(var);
    }

    /// Notifies layout of the dirty rectangle (`CtrlSliderCursor::notifyLayout`).
    pub fn notify_layout(
        &mut self,
        width: i32,
        height: i32,
        x_offset: i32,
        y_offset: i32,
        var: &VarPercent,
    ) {
        if width > 0 && height > 0 {
            self.layout_updates.push(LayoutNotification {
                width,
                height,
                x_offset,
                y_offset,
            });
        } else {
            self.on_position_change(var);
            self.layout_updates.push(LayoutNotification {
                width: self.last_cursor_rect.width,
                height: self.last_cursor_rect.height,
                x_offset: self.last_cursor_rect.x - self.position.left,
                y_offset: self.last_cursor_rect.y - self.position.top,
            });
        }
    }

    /// Called when the observed `VarPercent` changes (`CtrlSliderCursor::onUpdate`).
    pub fn on_update(&mut self, var: &VarPercent) {
        self.refresh_layout(false, var);
    }

    /// Computes horizontal and vertical resize factors (`CtrlSliderCursor::getResizeFactors`).
    pub fn get_resize_factors(&self) -> (f32, f32) {
        let factor_x = if self.width > 0 {
            self.position.width as f32 / self.width as f32
        } else {
            1.0
        };
        let factor_y = if self.height > 0 {
            self.position.height as f32 / self.height as f32
        } else {
            1.0
        };
        (factor_x, factor_y)
    }

    /// Recomputes cursor rect and emits a joined dirty layout update (`CtrlSliderCursor::refreshLayout`).
    pub fn refresh_layout(&mut self, force: bool, var: &VarPercent) {
        let curr_rect = self.get_current_cursor_rect(var);
        if !force && curr_rect == self.last_cursor_rect {
            return;
        }
        if let Some(join) = Rect::join(&self.last_cursor_rect, &curr_rect) {
            self.last_cursor_rect = curr_rect;
            self.notify_layout(
                join.width,
                join.height,
                join.x - self.position.left,
                join.y - self.position.top,
                var,
            );
        }
    }

    /// Computes the cursor's current screen rectangle (`CtrlSliderCursor::getCurrentCursorRect`).
    pub fn get_current_cursor_rect(&self, var: &VarPercent) -> Rect {
        let (mut x_pos, mut y_pos) = self.curve.get_point(var.get());
        let (factor_x, factor_y) = self.get_resize_factors();
        x_pos = (x_pos as f32 * factor_x) as i32;
        y_pos = (y_pos as f32 * factor_y) as i32;

        let (img_w, img_h) = self
            .active_image()
            .map_or((0, 0), |img| (img.width, img.height));
        let x = self.position.left + x_pos - img_w / 2;
        let y = self.position.top + y_pos - img_h / 2;

        Rect::new(x, y, img_w, img_h)
    }

    fn cmd_over_down(&mut self, var: &VarPercent) {
        let (evt_x, evt_y) = match self.last_event {
            Some(SliderEvent::Mouse { x, y, .. }) => (x, y),
            _ => return,
        };
        let (factor_x, factor_y) = self.get_resize_factors();
        let (temp_x, temp_y) = self.curve.get_point(var.get());
        self.x_offset = evt_x - self.position.left - (temp_x as f32 * factor_x) as i32;
        self.y_offset = evt_y - self.position.top - (temp_y as f32 * factor_y) as i32;
        self.mouse_captured = true;

        if self.current_img == CursorImageState::Down {
            return;
        }
        self.current_img = CursorImageState::Down;
        self.refresh_layout(true, var);
    }

    fn cmd_down_over(&mut self, var: &VarPercent) {
        self.mouse_captured = false;
        if self.current_img == CursorImageState::Up {
            return;
        }
        self.current_img = CursorImageState::Up;
        self.refresh_layout(true, var);
    }

    fn cmd_up_over(&mut self, var: &VarPercent) {
        if self.current_img == CursorImageState::Over {
            return;
        }
        self.current_img = CursorImageState::Over;
        self.refresh_layout(true, var);
    }

    fn cmd_over_up(&mut self, var: &VarPercent) {
        if self.current_img == CursorImageState::Up {
            return;
        }
        self.current_img = CursorImageState::Up;
        self.refresh_layout(true, var);
    }

    fn cmd_move(&mut self, var: &mut VarPercent) {
        let (evt_x, evt_y) = match self.last_event {
            Some(SliderEvent::Motion { x, y }) => (x, y),
            _ => return,
        };
        let (factor_x, factor_y) = self.get_resize_factors();
        if factor_x == 0.0 || factor_y == 0.0 {
            return;
        }
        let rel_x = (evt_x - self.position.left - self.x_offset) as f32;
        let rel_y = (evt_y - self.position.top - self.y_offset) as f32;
        let rel_x_pond = (rel_x / factor_x) as i32;
        let rel_y_pond = (rel_y / factor_y) as i32;
        let percentage = self.curve.get_nearest_percent(rel_x_pond, rel_y_pond);
        var.set(percentage);
    }

    fn cmd_scroll(&mut self, var: &mut VarPercent) {
        let dir = match self.last_event {
            Some(SliderEvent::Scroll { direction, .. }) => direction,
            _ => return,
        };
        let next = scroll(dir == ScrollDirection::Up, var.get(), var.get_step());
        var.set(next);
    }
}

/// Slider background control (`CtrlSliderBg` in `ctrl_slider.hpp/.cpp`).
#[derive(Debug, Clone)]
pub struct CtrlSliderBg<C: SliderCurve> {
    thickness: i32,
    curve: C,
    width: i32,
    height: i32,
    position: ControlPosition,
    img_seq: Option<SliderBitmap>,
    scaled_bmp: Option<ScaledSliderBitmap>,
    nb_horiz: i32,
    nb_vert: i32,
    pad_horiz: i32,
    pad_vert: i32,
    bg_width: i32,
    bg_height: i32,
    frame_index: i32,
    visible: bool,
    help: String,
    has_cursor: bool,
    layout_updates: Vec<LayoutNotification>,
}

impl<C: SliderCurve> CtrlSliderBg<C> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        curve: C,
        var: &VarPercent,
        thickness: i32,
        background: Option<SliderBitmap>,
        nb_horiz: i32,
        nb_vert: i32,
        pad_horiz: i32,
        pad_vert: i32,
        visible: bool,
        help: impl Into<String>,
    ) -> Self {
        let width = curve.get_width();
        let height = curve.get_height();
        let nb_horiz = nb_horiz.max(1);
        let nb_vert = nb_vert.max(1);
        let frame_index = if background.is_some() {
            (var.get() * ((nb_horiz * nb_vert - 1) as f32)) as i32
        } else {
            0
        };

        Self {
            thickness,
            curve,
            width,
            height,
            position: ControlPosition::new(0, 0, width, height),
            img_seq: background,
            scaled_bmp: None,
            nb_horiz,
            nb_vert,
            pad_horiz,
            pad_vert,
            bg_width: 0,
            bg_height: 0,
            frame_index,
            visible,
            help: help.into(),
            has_cursor: false,
            layout_updates: Vec::new(),
        }
    }

    pub fn is_scrollable(&self) -> bool {
        true
    }

    pub fn get_type(&self) -> &'static str {
        "slider_bg"
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn get_help_text(&self) -> &str {
        &self.help
    }

    pub fn frame_index(&self) -> i32 {
        self.frame_index
    }

    pub fn scaled_bitmap(&self) -> Option<&ScaledSliderBitmap> {
        self.scaled_bmp.as_ref()
    }

    pub fn position(&self) -> ControlPosition {
        self.position
    }

    pub fn set_position(&mut self, pos: ControlPosition) {
        self.position = pos;
        self.on_position_change();
    }

    pub fn take_layout_updates(&mut self) -> Vec<LayoutNotification> {
        std::mem::take(&mut self.layout_updates)
    }

    /// Associates a cursor with this slider background (`CtrlSliderBg::associateCursor`).
    pub fn associate_cursor(&mut self) {
        self.has_cursor = true;
    }

    pub fn has_associated_cursor(&self) -> bool {
        self.has_cursor
    }

    /// Checks whether `(x, y)` (control-relative) is over the slider background (`CtrlSliderBg::mouseOver`).
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        let (factor_x, factor_y) = self.get_resize_factors();
        if self.scaled_bmp.is_some() {
            let width = self.bg_width - (self.pad_horiz as f32 * factor_x) as i32;
            let height = self.bg_height - (self.pad_vert as f32 * factor_y) as i32;
            x >= 0 && x < width && y >= 0 && y < height
        } else {
            if factor_x == 0.0 || factor_y == 0.0 {
                return false;
            }
            self.curve.get_min_dist(
                (x as f32 / factor_x) as i32,
                (y as f32 / factor_y) as i32,
                factor_x,
                factor_y,
            ) < self.thickness as f32
        }
    }

    /// Draws the active frame from the background image sequence (`CtrlSliderBg::draw`).
    pub fn draw(
        &self,
        target: &mut dyn SliderRenderTarget,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
    ) {
        let Some(scaled_bmp) = &self.scaled_bmp else {
            return;
        };
        if self.bg_width <= 0 || self.bg_height <= 0 {
            return;
        }

        let (factor_x, factor_y) = self.get_resize_factors();
        let x = self.bg_width * (self.frame_index % self.nb_horiz);
        let y = self.bg_height * (self.frame_index / self.nb_horiz);

        let region = Rect::new(
            self.position.left,
            self.position.top,
            self.bg_width - (self.pad_horiz as f32 * factor_x) as i32,
            self.bg_height - (self.pad_vert as f32 * factor_y) as i32,
        );
        let clip = Rect::new(x_dest, y_dest, w, h);
        if let Some(inter) = Rect::intersect(&region, &clip) {
            target.draw_bitmap(
                scaled_bmp,
                x + inter.x - region.x,
                y + inter.y - region.y,
                inter.x,
                inter.y,
                inter.width,
                inter.height,
            );
        }
    }

    /// Handles click and scroll events on the slider background (`CtrlSliderBg::handleEvent`).
    pub fn handle_event<CC: SliderCurve>(
        &mut self,
        event: &SliderEvent,
        var: &mut VarPercent,
        mut cursor: Option<&mut CtrlSliderCursor<CC>>,
    ) {
        let evt_str = event.as_string();
        if evt_str.contains("mouse:left:down") {
            let (x, y) = match *event {
                SliderEvent::Mouse { x, y, .. } => (x, y),
                _ => return,
            };
            let (factor_x, factor_y) = self.get_resize_factors();
            if factor_x != 0.0 && factor_y != 0.0 {
                let pct = self.curve.get_nearest_percent(
                    ((x - self.position.left) as f32 / factor_x) as i32,
                    ((y - self.position.top) as f32 / factor_y) as i32,
                );
                var.set(pct);
            }

            if self.has_cursor {
                if let Some(ref mut cur) = cursor {
                    cur.handle_event(SliderEvent::Enter, var);
                    cur.handle_event(
                        SliderEvent::Mouse {
                            x,
                            y,
                            button: MouseButton::Left,
                            action: MouseAction::Down,
                        },
                        var,
                    );
                }
            }
        } else if evt_str.contains("scroll") {
            if let SliderEvent::Scroll { direction, .. } = *event {
                let next = scroll(direction == ScrollDirection::Up, var.get(), var.get_step());
                var.set(next);
            }
        }
    }

    /// Called when the background position changes (`CtrlSliderBg::onPositionChange`).
    pub fn on_position_change(&mut self) {
        if self.img_seq.is_some() {
            self.set_current_image();
        }
    }

    /// Called when the background is resized (`CtrlSliderBg::onResize`).
    pub fn on_resize(&mut self) {
        if self.img_seq.is_some() {
            self.set_current_image();
        }
    }

    /// Notifies layout of the region to redraw (`CtrlSliderBg::notifyLayout`).
    pub fn notify_layout(&mut self, width: i32, height: i32, x_offset: i32, y_offset: i32) {
        if width > 0 && height > 0 {
            self.layout_updates.push(LayoutNotification {
                width,
                height,
                x_offset,
                y_offset,
            });
        } else {
            let (factor_x, factor_y) = self.get_resize_factors();
            let w = self.bg_width - (self.pad_horiz as f32 * factor_x) as i32;
            let h = self.bg_height - (self.pad_vert as f32 * factor_y) as i32;
            self.layout_updates.push(LayoutNotification {
                width: w,
                height: h,
                x_offset: 0,
                y_offset: 0,
            });
        }
    }

    /// Updates the displayed frame index when `VarPercent` changes (`CtrlSliderBg::onUpdate`).
    pub fn on_update(&mut self, var: &VarPercent) {
        if self.img_seq.is_none() {
            return;
        }
        let position = (var.get() * ((self.nb_horiz * self.nb_vert - 1) as f32)) as i32;
        if position == self.frame_index {
            return;
        }
        self.frame_index = position;
        self.notify_layout(-1, -1, 0, 0);
    }

    /// Computes horizontal and vertical resize factors (`CtrlSliderBg::getResizeFactors`).
    pub fn get_resize_factors(&self) -> (f32, f32) {
        let factor_x = if self.width > 0 {
            self.position.width as f32 / self.width as f32
        } else {
            1.0
        };
        let factor_y = if self.height > 0 {
            self.position.height as f32 / self.height as f32
        } else {
            1.0
        };
        (factor_x, factor_y)
    }

    /// Recomputes single-frame size and rescaled sprite sheet dimensions (`CtrlSliderBg::setCurrentImage`).
    pub fn set_current_image(&mut self) {
        let Some(img_seq) = &self.img_seq else {
            return;
        };
        let (factor_x, factor_y) = self.get_resize_factors();

        self.bg_width =
            ((img_seq.width + self.pad_horiz) as f32 * factor_x / self.nb_horiz as f32) as i32;
        self.bg_height =
            ((img_seq.height + self.pad_vert) as f32 * factor_y / self.nb_vert as f32) as i32;

        let width = self.bg_width * self.nb_horiz - (self.pad_horiz as f32 * factor_x) as i32;
        let height = self.bg_height * self.nb_vert - (self.pad_vert as f32 * factor_y) as i32;

        let needs_rebuild = match &self.scaled_bmp {
            Some(bmp) => bmp.width != width || bmp.height != height,
            None => true,
        };
        if needs_rebuild {
            self.scaled_bmp = Some(ScaledSliderBitmap {
                source_id: img_seq.id.clone(),
                width,
                height,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linear_curve() -> BezierCurve {
        BezierCurve::new(&[0.0, 100.0], &[10.0, 10.0]).expect("valid linear curve")
    }

    #[test]
    fn rect_intersect_and_join_match_upstream_inclusive_bounds() {
        let a = Rect::new(10, 20, 30, 40);
        let b = Rect::new(25, 35, 30, 40);
        assert_eq!(Rect::intersect(&a, &b), Some(Rect::new(25, 35, 15, 25)));
        assert_eq!(Rect::join(&a, &b), Some(Rect::new(10, 20, 45, 55)));

        let disjoint = Rect::new(100, 100, 10, 10);
        assert_eq!(Rect::intersect(&a, &disjoint), None);
        assert!(Rect::is_included(&Rect::new(15, 25, 10, 10), &a));
    }

    #[test]
    fn cursor_fsm_drag_scroll_and_draw_clipping() {
        let mut var = VarPercent::new(0.0);
        let mut cursor = CtrlSliderCursor::new(
            Some(SliderBitmap::new("up", 10, 10)),
            Some(SliderBitmap::new("over", 10, 10)),
            Some(SliderBitmap::new("down", 10, 10)),
            linear_curve(),
            true,
            "Seek",
            "Seek slider",
        );
        cursor.set_position(ControlPosition::new(10, 5, 100, 10), &var);
        assert_eq!(cursor.fsm_state(), "up");
        assert!(cursor.mouse_over(0, 10, &var));

        // Enter -> over, then scroll up by default step (0.05)
        cursor.handle_event(SliderEvent::Enter, &mut var);
        assert_eq!(cursor.fsm_state(), "over");
        assert_eq!(cursor.current_image_state(), CursorImageState::Over);

        cursor.handle_event(
            SliderEvent::Scroll {
                x: 10,
                y: 15,
                direction: ScrollDirection::Up,
            },
            &mut var,
        );
        assert!((var.get() - 0.05).abs() < 1e-6);

        // Press left mouse at current cursor center (10 + 5 = 15, 5 + 10 = 15) -> down & captured
        cursor.handle_event(
            SliderEvent::Mouse {
                x: 15,
                y: 15,
                button: MouseButton::Left,
                action: MouseAction::Down,
            },
            &mut var,
        );
        assert_eq!(cursor.fsm_state(), "down");
        assert!(cursor.is_mouse_captured());
        assert_eq!(cursor.current_image_state(), CursorImageState::Down);

        // Drag to x=60 => rel_x = 60 - 10 - 0 = 50 => 50%
        cursor.handle_event(SliderEvent::Motion { x: 60, y: 15 }, &mut var);
        assert!((var.get() - 0.5).abs() < 0.02);
        cursor.on_update(&var);

        let mut target = RecordingRenderTarget::default();
        cursor.draw(&mut target, 0, 0, 200, 200);
        assert_eq!(target.ops.len(), 1);
        assert_eq!(target.ops[0].source_id, "down");

        // Release -> back to over, mouse released
        cursor.handle_event(
            SliderEvent::Mouse {
                x: 60,
                y: 15,
                button: MouseButton::Left,
                action: MouseAction::Up,
            },
            &mut var,
        );
        assert_eq!(cursor.fsm_state(), "over");
        assert!(!cursor.is_mouse_captured());
        assert_eq!(cursor.current_image_state(), CursorImageState::Up);
    }

    #[test]
    fn slider_bg_image_sequence_click_forwarding_and_draw() {
        let mut var = VarPercent::new(0.0);
        let mut cursor = CtrlSliderCursor::new(
            Some(SliderBitmap::new("c_up", 8, 8)),
            Some(SliderBitmap::new("c_over", 8, 8)),
            Some(SliderBitmap::new("c_down", 8, 8)),
            linear_curve(),
            true,
            "",
            "",
        );
        cursor.set_position(ControlPosition::new(20, 10, 200, 20), &var);

        // 4x1 sprite sheet with 2px horizontal padding: 4 frames of 25x10 => width = 4*25 - 2 = 98
        let seq = SliderBitmap::new("bg_seq", 98, 10);
        let mut bg = CtrlSliderBg::new(
            linear_curve(),
            &var,
            5,
            Some(seq),
            4,
            1,
            2,
            0,
            true,
            "Volume",
        );
        bg.associate_cursor();
        bg.set_position(ControlPosition::new(20, 10, 200, 20));
        assert!(bg.scaled_bitmap().is_some());
        assert!(bg.mouse_over(10, 5));
        assert!(!bg.mouse_over(100, 5));

        // Click at x=120 (50% across 200px width starting at left=20)
        bg.handle_event(
            &SliderEvent::Mouse {
                x: 120,
                y: 20,
                button: MouseButton::Left,
                action: MouseAction::Down,
            },
            &mut var,
            Some(&mut cursor),
        );
        assert!((var.get() - 0.5).abs() < 0.02);
        // Forwarded enter + left-down transitions cursor to "down"
        assert_eq!(cursor.fsm_state(), "down");

        bg.on_update(&var);
        assert_eq!(bg.frame_index(), 1);

        let mut target = RecordingRenderTarget::default();
        bg.draw(&mut target, 20, 10, 50, 20);
        assert_eq!(target.ops.len(), 1);
        assert_eq!(target.ops[0].source_id, "bg_seq");
        assert_eq!(target.ops[0].x_src, 50);
    }

    #[test]
    fn slider_bg_without_bitmap_uses_curve_thickness_hit_test() {
        let var = VarPercent::new(0.25);
        let mut bg = CtrlSliderBg::new(linear_curve(), &var, 4, None, 1, 1, 0, 0, true, "");
        bg.set_position(ControlPosition::new(0, 0, 100, 10));
        assert!(bg.mouse_over(50, 12));
        assert!(!bg.mouse_over(50, 20));
    }
}
