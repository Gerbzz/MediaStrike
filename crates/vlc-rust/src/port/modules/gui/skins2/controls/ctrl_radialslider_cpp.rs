//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_radialslider.cpp`
//! (and its associated declarations in `ctrl_radialslider.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/controls/ctrl_radialslider.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later

use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Custom RTTI control type name returned by `CtrlRadialSlider::get_type`.
pub const CTRL_RADIAL_SLIDER_TYPE: &str = "radial_slider";

/// FSM state names matching upstream `CtrlRadialSlider`.
pub const STATE_UP: &str = "up";
pub const STATE_DOWN: &str = "down";

/// FSM event strings matching upstream `EvtMouse` / `EvtMotion`.
pub const EVENT_MOUSE_LEFT_DOWN: &str = "mouse:left:down";
pub const EVENT_MOUSE_LEFT_UP: &str = "mouse:left:up";
pub const EVENT_MOTION: &str = "motion";

/// Maximum normalized delta allowed per move event in blocking mode (half turn).
pub const BLOCKING_DELTA_LIMIT: f32 = 0.5;

/// 2D integer rectangle (`rect` from `skins2/utils/position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    /// Creates a new rectangle.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Computes the intersection of two rectangles, returning `None` if empty.
    pub fn intersect(r1: Rect, r2: Rect) -> Option<Rect> {
        if r1.width <= 0 || r1.height <= 0 || r2.width <= 0 || r2.height <= 0 {
            return None;
        }
        let x1 = r1.x.max(r2.x);
        let y1 = r1.y.max(r2.y);
        let x2 = (r1.x.saturating_add(r1.width)).min(r2.x.saturating_add(r2.width));
        let y2 = (r1.y.saturating_add(r1.height)).min(r2.y.saturating_add(r2.height));
        if x2 > x1 && y2 > y1 {
            Some(Rect::new(x1, y1, x2 - x1, y2 - y1))
        } else {
            None
        }
    }
}

/// Control position within its parent layout (`Position` from `skins2/utils/position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Position {
    pub left: i32,
    pub top: i32,
}

impl Position {
    /// Creates a position from left and top coordinates.
    pub const fn new(left: i32, top: i32) -> Self {
        Self { left, top }
    }

    /// Returns the left coordinate.
    pub const fn left(&self) -> i32 {
        self.left
    }

    /// Returns the top coordinate.
    pub const fn top(&self) -> i32 {
        self.top
    }
}

/// Normalized percentage variable in `[0.0, 1.0]` (`VarPercent`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VarPercent {
    value: f32,
}

impl Default for VarPercent {
    fn default() -> Self {
        Self { value: 0.0 }
    }
}

impl VarPercent {
    /// Creates a new `VarPercent`, clamping the initial value to `[0.0, 1.0]`.
    pub fn new(value: f32) -> Self {
        Self {
            value: clamp_unit(value),
        }
    }

    /// Returns the current percentage in `[0.0, 1.0]`.
    pub const fn get(&self) -> f32 {
        self.value
    }

    /// Sets the percentage, clamping to `[0.0, 1.0]`.
    /// Returns `true` if the stored value changed.
    pub fn set(&mut self, value: f32) -> bool {
        let clamped = clamp_unit(value);
        if self.value == clamped {
            return false;
        }
        self.value = clamped;
        true
    }
}

fn clamp_unit(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// Abstract graphics surface mirroring `OSGraphics` methods used by `CtrlRadialSlider`.
pub trait OsGraphics: Send + Sync {
    /// Checks whether `(x, y)` hits a non-transparent pixel on this graphics surface.
    fn hit(&self, x: i32, y: i32) -> bool;

    /// Copies a sub-rectangle from `src` onto `self`.
    fn draw_graphics(
        &mut self,
        src: &dyn OsGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    );

    /// Surface width in pixels.
    fn width(&self) -> i32;

    /// Surface height in pixels.
    fn height(&self) -> i32;
}

/// Recorded draw operation for deterministic rendering verification.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DrawOp {
    pub x_src: i32,
    pub y_src: i32,
    pub x_dest: i32,
    pub y_dest: i32,
    pub width: i32,
    pub height: i32,
}

/// In-memory `OsGraphics` surface supporting hit-testing and draw recording.
#[derive(Debug, Clone)]
pub struct MemoryGraphics {
    width: i32,
    height: i32,
    hit_mask: Vec<bool>,
    draw_ops: Vec<DrawOp>,
}

impl MemoryGraphics {
    /// Creates a surface of `width x height` pixels with uniform `default_hit` mask.
    pub fn new(width: i32, height: i32, default_hit: bool) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(
                "graphics dimensions must be non-negative".to_string(),
            ));
        }
        let len = (width as usize)
            .checked_mul(height as usize)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            width,
            height,
            hit_mask: vec![default_hit; len],
            draw_ops: Vec::new(),
        })
    }

    /// Sets the hit-test value for pixel `(x, y)`.
    pub fn set_hit(&mut self, x: i32, y: i32, is_hit: bool) -> VlcResult<()> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return Err(VlcError::InvalidArg(format!(
                "pixel ({x}, {y}) out of bounds ({}x{})",
                self.width, self.height
            )));
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        self.hit_mask[idx] = is_hit;
        Ok(())
    }

    /// Returns all recorded `draw_graphics` operations.
    pub fn draw_ops(&self) -> &[DrawOp] {
        &self.draw_ops
    }
}

impl OsGraphics for MemoryGraphics {
    fn hit(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return false;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        self.hit_mask.get(idx).copied().unwrap_or(false)
    }

    fn draw_graphics(
        &mut self,
        _src: &dyn OsGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        self.draw_ops.push(DrawOp {
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
        });
    }

    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }
}

/// Bitmap resource wrapper (`GenericBitmap`) holding dimensions and backing graphics.
#[derive(Clone)]
pub struct GenericBitmap {
    width: i32,
    height: i32,
    graphics: Arc<dyn OsGraphics>,
}

impl fmt::Debug for GenericBitmap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GenericBitmap")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish()
    }
}

impl GenericBitmap {
    /// Creates a `GenericBitmap` from a backing `OsGraphics` object.
    pub fn new(graphics: Arc<dyn OsGraphics>) -> VlcResult<Self> {
        let width = graphics.width();
        let height = graphics.height();
        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(
                "bitmap dimensions must be positive".to_string(),
            ));
        }
        Ok(Self {
            width,
            height,
            graphics,
        })
    }

    /// Returns the total bitmap width.
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns the total bitmap height.
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Returns a shared handle to the underlying graphics sequence.
    pub fn graphics(&self) -> Arc<dyn OsGraphics> {
        Arc::clone(&self.graphics)
    }
}

/// Input event dispatched to `CtrlRadialSlider::handle_event` (`EvtGeneric` / `EvtMouse`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SliderEvent {
    MouseLeftDown { x: i32, y: i32 },
    MouseLeftUp { x: i32, y: i32 },
    Motion { x: i32, y: i32 },
    Other { name: String },
}

impl SliderEvent {
    /// Returns the canonical event name string (`EvtGeneric::getAsString`).
    pub fn as_str(&self) -> &str {
        match self {
            Self::MouseLeftDown { .. } => EVENT_MOUSE_LEFT_DOWN,
            Self::MouseLeftUp { .. } => EVENT_MOUSE_LEFT_UP,
            Self::Motion { .. } => EVENT_MOTION,
            Self::Other { name } => name.as_str(),
        }
    }

    /// Returns the mouse coordinates if this is a mouse or motion event.
    pub const fn mouse_pos(&self) -> Option<(i32, i32)> {
        match *self {
            Self::MouseLeftDown { x, y }
            | Self::MouseLeftUp { x, y }
            | Self::Motion { x, y } => Some((x, y)),
            Self::Other { .. } => None,
        }
    }
}

/// Internal commands bound to `CtrlRadialSlider` FSM transitions.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SliderCommand {
    UpDown,
    DownUp,
    Move,
}

/// Finite state machine for `CtrlRadialSlider` (`FSM` from `skins2/utils/fsm.hpp`).
#[derive(Debug, Clone)]
pub struct RadialSliderFsm {
    states: HashSet<String>,
    transitions: HashMap<(String, String), (String, Option<SliderCommand>)>,
    current_state: String,
}

impl Default for RadialSliderFsm {
    fn default() -> Self {
        Self::new()
    }
}

impl RadialSliderFsm {
    /// Creates an empty FSM.
    pub fn new() -> Self {
        Self {
            states: HashSet::new(),
            transitions: HashMap::new(),
            current_state: String::new(),
        }
    }

    /// Registers a valid state name.
    pub fn add_state(&mut self, state: impl Into<String>) {
        self.states.insert(state.into());
    }

    /// Adds a state transition triggered by `event`.
    pub fn add_transition(
        &mut self,
        from: &str,
        event: &str,
        to: &str,
        command: Option<SliderCommand>,
    ) -> VlcResult<()> {
        if !self.states.contains(from) || !self.states.contains(to) {
            return Err(VlcError::InvalidArg(format!(
                "transition references unknown state: {from} -> {to}"
            )));
        }
        self.transitions
            .insert((from.to_string(), event.to_string()), (to.to_string(), command));
        Ok(())
    }

    /// Sets the current state.
    pub fn set_state(&mut self, state: &str) -> VlcResult<()> {
        if !self.states.contains(state) {
            return Err(VlcError::InvalidArg(format!("unknown FSM state: {state}")));
        }
        self.current_state = state.to_string();
        Ok(())
    }

    /// Returns the active state name.
    pub fn current_state(&self) -> &str {
        &self.current_state
    }

    /// Processes an incoming event string, updating state and returning any bound command.
    pub fn handle_transition(&mut self, event: &str) -> Option<SliderCommand> {
        let key = (self.current_state.clone(), event.to_string());
        if let Some((next_state, cmd)) = self.transitions.get(&key).cloned() {
            self.current_state = next_state;
            cmd
        } else {
            None
        }
    }
}

/// Radial slider control (`CtrlRadialSlider` from `skins2/controls/ctrl_radialslider.*`).
pub struct CtrlRadialSlider {
    fsm: RadialSliderFsm,
    num_img: i32,
    variable: VarPercent,
    min_angle: f32,
    max_angle: f32,
    position: i32,
    width: i32,
    height: i32,
    last_event: Option<SliderEvent>,
    img_seq: Arc<dyn OsGraphics>,
    ctrl_position: Option<Position>,
    help: String,
    visible: bool,
    mouse_captured: bool,
    layout_notifications: Vec<(i32, i32)>,
}

impl fmt::Debug for CtrlRadialSlider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CtrlRadialSlider")
            .field("state", &self.fsm.current_state())
            .field("num_img", &self.num_img)
            .field("variable", &self.variable.get())
            .field("min_angle", &self.min_angle)
            .field("max_angle", &self.max_angle)
            .field("position", &self.position)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("ctrl_position", &self.ctrl_position)
            .field("visible", &self.visible)
            .field("mouse_captured", &self.mouse_captured)
            .finish()
    }
}

impl CtrlRadialSlider {
    /// Creates a radial slider with `bmp_seq` stacked vertically into `num_img` equal sub-images.
    pub fn try_new(
        bmp_seq: &GenericBitmap,
        num_img: i32,
        variable: VarPercent,
        min_angle: f32,
        max_angle: f32,
        help: impl Into<String>,
        visible: bool,
    ) -> VlcResult<Self> {
        if num_img <= 0 {
            return Err(VlcError::InvalidArg(
                "num_img must be greater than zero".to_string(),
            ));
        }
        if !min_angle.is_finite() || !max_angle.is_finite() {
            return Err(VlcError::InvalidArg(
                "min_angle and max_angle must be finite".to_string(),
            ));
        }

        let mut fsm = RadialSliderFsm::new();
        fsm.add_state(STATE_UP);
        fsm.add_state(STATE_DOWN);
        fsm.add_transition(
            STATE_UP,
            EVENT_MOUSE_LEFT_DOWN,
            STATE_DOWN,
            Some(SliderCommand::UpDown),
        )?;
        fsm.add_transition(
            STATE_DOWN,
            EVENT_MOUSE_LEFT_UP,
            STATE_UP,
            Some(SliderCommand::DownUp),
        )?;
        fsm.add_transition(
            STATE_DOWN,
            EVENT_MOTION,
            STATE_DOWN,
            Some(SliderCommand::Move),
        )?;
        fsm.set_state(STATE_UP)?;

        let width = bmp_seq.width();
        let height = bmp_seq.height() / num_img;
        let img_seq = bmp_seq.graphics();

        let mut slider = Self {
            fsm,
            num_img,
            variable,
            min_angle,
            max_angle,
            position: 0,
            width,
            height,
            last_event: None,
            img_seq,
            ctrl_position: None,
            help: help.into(),
            visible,
            mouse_captured: false,
            layout_notifications: Vec::new(),
        };

        // Synchronize initial frame index if initial variable is non-zero.
        slider.on_update();
        slider.layout_notifications.clear();

        Ok(slider)
    }

    /// Returns `"radial_slider"` (custom RTTI type string).
    pub const fn get_type(&self) -> &'static str {
        CTRL_RADIAL_SLIDER_TYPE
    }

    /// Sets the control's layout position.
    pub fn set_ctrl_position(&mut self, pos: Option<Position>) {
        self.ctrl_position = pos;
    }

    /// Returns the control's layout position.
    pub const fn ctrl_position(&self) -> Option<Position> {
        self.ctrl_position
    }

    /// Returns the width of a single sub-image frame.
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns the height of a single sub-image frame.
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Returns the current sub-image index (`m_position`).
    pub const fn image_index(&self) -> i32 {
        self.position
    }

    /// Returns the current FSM state (`"up"` or `"down"`).
    pub fn state(&self) -> &str {
        self.fsm.current_state()
    }

    /// Returns the current normalized variable value in `[0.0, 1.0]`.
    pub const fn variable(&self) -> f32 {
        self.variable.get()
    }

    /// Sets the underlying variable and triggers `on_update`, matching observer notification.
    pub fn set_variable(&mut self, value: f32) {
        if self.variable.set(value) {
            self.on_update();
        }
    }

    /// Returns whether the slider currently holds mouse capture.
    pub const fn is_mouse_captured(&self) -> bool {
        self.mouse_captured
    }

    /// Returns the tooltip/help text.
    pub fn help(&self) -> &str {
        &self.help
    }

    /// Returns whether the control is visible.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Sets control visibility.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Drains pending layout invalidation `(width, height)` notifications.
    pub fn take_layout_notifications(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.layout_notifications)
    }

    /// Handles an incoming UI event via the FSM and executes any triggered command.
    pub fn handle_event(&mut self, event: SliderEvent) {
        let event_name = event.as_str().to_string();
        self.last_event = Some(event);

        if let Some(cmd) = self.fsm.handle_transition(&event_name) {
            match cmd {
                SliderCommand::UpDown => {
                    if let Some((x, y)) = self.last_event.as_ref().and_then(|e| e.mouse_pos()) {
                        // Change the position of the cursor, in non-blocking mode.
                        self.set_cursor(x, y, false);
                    }
                    self.capture_mouse();
                }
                SliderCommand::DownUp => {
                    self.release_mouse();
                }
                SliderCommand::Move => {
                    if let Some((x, y)) = self.last_event.as_ref().and_then(|e| e.mouse_pos()) {
                        // Change the position of the cursor, in blocking mode.
                        self.set_cursor(x, y, true);
                    }
                }
            }
        }
    }

    /// Checks whether local control coordinates `(x, y)` hit the active sub-image.
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        let y_offset = self.position.saturating_mul(self.height);
        self.img_seq.hit(x, y.saturating_add(y_offset))
    }

    /// Draws the active sub-image intersected with the destination clip rectangle.
    pub fn draw(&self, image: &mut dyn OsGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        let Some(pos) = self.ctrl_position else {
            return;
        };
        let region = Rect::new(pos.left(), pos.top(), self.width, self.height);
        let clip = Rect::new(x_dest, y_dest, w, h);
        if let Some(inter) = Rect::intersect(region, clip) {
            image.draw_graphics(
                self.img_seq.as_ref(),
                inter.x - region.x,
                inter.y - region.y + self.position * self.height,
                inter.x,
                inter.y,
                inter.width,
                inter.height,
            );
        }
    }

    /// Updates the frame index from the observed `VarPercent` and notifies layout if changed.
    pub fn on_update(&mut self) {
        let max_idx = self.num_img.saturating_sub(1);
        let position = ((self.variable.get() * max_idx as f32) as i32).clamp(0, max_idx);
        if position == self.position {
            return;
        }
        self.position = position;
        self.notify_layout(self.width, self.height);
    }

    /// Computes polar angle from `(pos_x, pos_y)` relative to control center and updates value.
    ///
    /// When `blocking` is `true`, jumps exceeding `0.5` normalized units (half turn) are ignored.
    pub fn set_cursor(&mut self, pos_x: i32, pos_y: i32, blocking: bool) {
        let Some(pos) = self.ctrl_position else {
            return;
        };

        // Compute the position relative to the center.
        let x = pos_x - pos.left() - self.width / 2;
        let y = pos_y - pos.top() - self.height / 2;

        // Compute the polar coordinates. angle is -(-j, OM).
        let dist_sq = (x as i64) * (x as i64) + (y as i64) * (y as i64);
        let r = (dist_sq as f32).sqrt();
        if r == 0.0 {
            return;
        }

        let mut angle = (y as f32 / r).clamp(-1.0, 1.0).acos();
        if x > 0 {
            angle = 2.0 * PI - angle;
        }

        let span = self.max_angle - self.min_angle;
        if span == 0.0 {
            return;
        }

        if angle >= self.min_angle && angle <= self.max_angle {
            let new_val = (angle - self.min_angle) / span;
            // Avoid too fast moves of the cursor if blocking mode.
            if !blocking || (self.variable.get() - new_val).abs() < BLOCKING_DELTA_LIMIT {
                self.set_variable(new_val);
            }
        }
    }

    fn capture_mouse(&mut self) {
        self.mouse_captured = true;
    }

    fn release_mouse(&mut self) {
        self.mouse_captured = false;
    }

    fn notify_layout(&mut self, width: i32, height: i32) {
        self.layout_notifications.push((width, height));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_slider(num_img: i32, min_angle: f32, max_angle: f32) -> CtrlRadialSlider {
        let gfx = Arc::new(MemoryGraphics::new(40, 40 * num_img, true).unwrap());
        let bmp = GenericBitmap::new(gfx).unwrap();
        let mut slider = CtrlRadialSlider::try_new(
            &bmp,
            num_img,
            VarPercent::new(0.0),
            min_angle,
            max_angle,
            "Volume",
            true,
        )
        .unwrap();
        slider.set_ctrl_position(Some(Position::new(100, 200)));
        slider
    }

    #[test]
    fn constructor_and_rtti_validation() {
        let gfx = Arc::new(MemoryGraphics::new(32, 320, true).unwrap());
        let bmp = GenericBitmap::new(gfx).unwrap();

        assert!(CtrlRadialSlider::try_new(
            &bmp,
            0,
            VarPercent::default(),
            0.0,
            2.0 * PI,
            "Bad",
            true
        )
        .is_err());

        let slider = make_slider(11, 0.0, 2.0 * PI);
        assert_eq!(slider.get_type(), "radial_slider");
        assert_eq!(slider.width(), 40);
        assert_eq!(slider.height(), 40);
        assert_eq!(slider.state(), "up");
        assert_eq!(slider.image_index(), 0);
    }

    #[test]
    fn polar_cursor_mapping_and_blocking_mode() {
        // Full 0..2*PI circle; center is at (100 + 20, 200 + 20) = (120, 220).
        let mut slider = make_slider(11, 0.0, 2.0 * PI);

        // Press left of center -> angle = PI/2 -> value = 0.25 -> frame = 2.
        slider.handle_event(SliderEvent::MouseLeftDown { x: 110, y: 220 });
        assert_eq!(slider.state(), "down");
        assert!(slider.is_mouse_captured());
        assert!((slider.variable() - 0.25).abs() < 1e-4);
        assert_eq!(slider.image_index(), 2);
        assert_eq!(slider.take_layout_notifications(), vec![(40, 40)]);

        // Motion into bottom-right quadrant -> angle > 3*PI/2 -> delta > 0.5 (blocked!).
        slider.handle_event(SliderEvent::Motion { x: 125, y: 230 });
        assert!((slider.variable() - 0.25).abs() < 1e-4);

        // Motion straight up -> angle = PI -> value = 0.5 (delta = 0.25 < 0.5, accepted).
        slider.handle_event(SliderEvent::Motion { x: 120, y: 210 });
        assert!((slider.variable() - 0.5).abs() < 1e-4);
        assert_eq!(slider.image_index(), 5);

        // Release mouse -> back to "up", mouse capture released.
        slider.handle_event(SliderEvent::MouseLeftUp { x: 120, y: 210 });
        assert_eq!(slider.state(), "up");
        assert!(!slider.is_mouse_captured());
    }

    #[test]
    fn draw_clips_and_offsets_by_active_subimage() {
        let mut slider = make_slider(5, 0.0, 2.0 * PI);
        slider.set_variable(0.5); // frame 2 -> y_src offset = 2 * 40 = 80

        let mut target = MemoryGraphics::new(300, 300, false).unwrap();
        // Clip overlaps [110..140, 205..250] with control region [100..140, 200..240].
        // Intersection is (110, 205, 30, 35).
        slider.draw(&mut target, 110, 205, 30, 45);
        assert_eq!(
            target.draw_ops(),
            &[DrawOp {
                x_src: 10,
                y_src: 5 + 80,
                x_dest: 110,
                y_dest: 205,
                width: 30,
                height: 35,
            }]
        );
    }

    #[test]
    fn mouse_over_uses_current_subimage_offset() {
        let mut gfx = MemoryGraphics::new(20, 40, false).unwrap();
        // Set hit pixel only in frame 1 (y = 20 + 5 = 25).
        gfx.set_hit(4, 25, true).unwrap();
        let bmp = GenericBitmap::new(Arc::new(gfx)).unwrap();

        let mut slider = CtrlRadialSlider::try_new(
            &bmp,
            2,
            VarPercent::new(0.0),
            0.0,
            2.0 * PI,
            "",
            true,
        )
        .unwrap();

        assert!(!slider.mouse_over(4, 5));
        slider.set_variable(1.0);
        assert_eq!(slider.image_index(), 1);
        assert!(slider.mouse_over(4, 5));
    }
}
