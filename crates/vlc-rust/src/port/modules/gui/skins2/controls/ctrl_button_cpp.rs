//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_button.cpp`
//! (with declarations from `modules/gui/skins2/controls/ctrl_button.hpp`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - Upstream license: GPL-2.0-or-later
//! - Crate target license: LGPL-2.1-or-later / GPL-2.0-or-later compatible port.
//!
//! Implements the skins2 `CtrlButton` control:
//! - 5-state finite state machine (`up`, `down`, `upOver`, `downOver`, `hidden`)
//! - 13 transitions handling mouse press/double-click/release, hover enter/leave,
//!   and `special:hide` / `special:show`
//! - 3 animated bitmap slots (`m_imgUp`, `m_imgOver`, `m_imgDown`) with observer
//!   registration, animation start/stop, deduplication on equal bitmaps, and
//!   max-size layout invalidation (`notifyLayoutMaxSize`)
//! - Clipped drawing via `SkinRect::intersect`, pixel-accurate `mouse_over` hit
//!   testing, and `VarBool` visibility / active-layout animation restart.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

fn next_id() -> u64 {
    NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed)
}

/// Rectangular bounding box and intersection helpers (`rect` in `utils/position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SkinRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl SkinRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }

    /// Returns `true` if `inner` is fully contained within `outer`.
    pub const fn is_included(inner: Self, outer: Self) -> bool {
        inner.x >= outer.x
            && inner.x + inner.width <= outer.x + outer.width
            && inner.y >= outer.y
            && inner.y + inner.height <= outer.y + outer.height
    }

    /// Returns `true` if `r1` and `r2` have no overlapping pixels.
    pub const fn are_disjunct(r1: Self, r2: Self) -> bool {
        r1.y + r1.height - 1 < r2.y
            || r1.y > r2.y + r2.height - 1
            || r1.x > r2.x + r2.width - 1
            || r1.x + r1.width - 1 < r2.x
    }

    /// Computes the intersection of `r1` and `r2`, mirroring `rect::intersect`.
    pub fn intersect(r1: Self, r2: Self) -> Option<Self> {
        if Self::are_disjunct(r1, r2) {
            return None;
        }
        let left = r1.x.max(r2.x);
        let right = (r1.x + r1.width - 1).min(r2.x + r2.width - 1);
        let top = r1.y.max(r2.y);
        let bottom = (r1.y + r1.height - 1).min(r2.y + r2.height - 1);
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }

    /// Computes the bounding union of `r1` and `r2`, mirroring `rect::join`.
    pub fn join(r1: Self, r2: Self) -> Option<Self> {
        let left = r1.x.min(r2.x);
        let right = (r1.x + r1.width - 1).max(r2.x + r2.width - 1);
        let top = r1.y.min(r2.y);
        let bottom = (r1.y + r1.height - 1).max(r2.y + r2.height - 1);
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }
}

/// Control placement in layout coordinates (`Position` in `utils/position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ControlPosition {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl ControlPosition {
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self { left, top, width, height }
    }

    pub const fn as_rect(self) -> SkinRect {
        SkinRect::new(self.left, self.top, self.width, self.height)
    }
}

/// Command interface triggered by button clicks and FSM transitions (`CmdGeneric`).
pub trait CmdGeneric {
    fn execute(&mut self);
}

/// Observable boolean variable (`VarBool` in `utils/var_bool.hpp`).
#[derive(Debug, Clone)]
pub struct VarBool {
    inner: Rc<RefCell<VarBoolInner>>,
}

#[derive(Debug)]
struct VarBoolInner {
    id: u64,
    value: bool,
    observers: BTreeSet<u64>,
}

impl VarBool {
    pub fn new(initial: bool) -> Self {
        Self {
            inner: Rc::new(RefCell::new(VarBoolInner {
                id: next_id(),
                value: initial,
                observers: BTreeSet::new(),
            })),
        }
    }

    pub fn id(&self) -> u64 {
        self.inner.borrow().id
    }

    pub fn get(&self) -> bool {
        self.inner.borrow().value
    }

    pub fn set(&self, value: bool) {
        self.inner.borrow_mut().value = value;
    }

    pub fn add_observer(&self, observer_id: u64) {
        self.inner.borrow_mut().observers.insert(observer_id);
    }

    pub fn del_observer(&self, observer_id: u64) {
        self.inner.borrow_mut().observers.remove(&observer_id);
    }

    pub fn observer_count(&self) -> usize {
        self.inner.borrow().observers.len()
    }

    pub fn has_observer(&self, observer_id: u64) -> bool {
        self.inner.borrow().observers.contains(&observer_id)
    }
}

/// Bitmap descriptor (`GenericBitmap` surface metadata + optional hit mask).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BitmapSpec {
    /// Identity of the underlying `GenericBitmap` instance (`&m_rBitmap` in C++).
    pub bitmap_id: u64,
    pub width: i32,
    /// Total image height across all stacked animation frames.
    pub total_height: i32,
    pub nb_frames: i32,
    pub frame_rate: i32,
    pub nb_loops: i32,
    /// Optional row-major per-pixel hit mask of length `width * total_height`.
    pub hit_mask: Option<Vec<bool>>,
}

impl BitmapSpec {
    /// Creates a static single-frame bitmap descriptor.
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            bitmap_id: next_id(),
            width: width.max(0),
            total_height: height.max(0),
            nb_frames: 1,
            frame_rate: 0,
            nb_loops: 0,
            hit_mask: None,
        }
    }

    /// Creates an animated multi-frame bitmap descriptor.
    pub fn animated(
        width: i32,
        frame_height: i32,
        nb_frames: i32,
        frame_rate: i32,
        nb_loops: i32,
    ) -> Self {
        let frames = nb_frames.max(1);
        Self {
            bitmap_id: next_id(),
            width: width.max(0),
            total_height: frame_height.max(0).saturating_mul(frames),
            nb_frames: frames,
            frame_rate: frame_rate.max(0),
            nb_loops: nb_loops.max(0),
            hit_mask: None,
        }
    }

    /// Attaches an explicit hit-test alpha mask (`width * total_height` entries).
    pub fn with_hit_mask(mut self, mask: Vec<bool>) -> Self {
        self.hit_mask = Some(mask);
        self
    }
}

/// Animated bitmap wrapper (`AnimBitmap` in `src/anim_bitmap.cpp`).
#[derive(Debug, Clone)]
pub struct AnimBitmap {
    spec: BitmapSpec,
    cur_frame: i32,
    cur_loop: i32,
    running: bool,
    timer_interval_ms: Option<i32>,
    observers: BTreeSet<u64>,
}

impl PartialEq for AnimBitmap {
    /// Mirrors `AnimBitmap::operator==`: compares underlying bitmap identity and
    /// animation parameters rather than transient frame/loop state.
    fn eq(&self, other: &Self) -> bool {
        self.spec.bitmap_id == other.spec.bitmap_id
            && self.spec.nb_frames == other.spec.nb_frames
            && self.spec.frame_rate == other.spec.frame_rate
            && self.spec.nb_loops == other.spec.nb_loops
    }
}

impl Eq for AnimBitmap {}

impl AnimBitmap {
    pub fn new(spec: BitmapSpec) -> Self {
        Self {
            spec,
            cur_frame: 0,
            cur_loop: 0,
            running: false,
            timer_interval_ms: None,
            observers: BTreeSet::new(),
        }
    }

    pub fn width(&self) -> i32 {
        self.spec.width
    }

    pub fn height(&self) -> i32 {
        let frames = self.spec.nb_frames.max(1);
        self.spec.total_height / frames
    }

    pub fn is_anim_running(&self) -> bool {
        self.running
    }

    pub fn cur_frame(&self) -> i32 {
        self.cur_frame
    }

    pub fn timer_interval_ms(&self) -> Option<i32> {
        self.timer_interval_ms
    }

    pub fn add_observer(&mut self, observer_id: u64) {
        self.observers.insert(observer_id);
    }

    pub fn del_observer(&mut self, observer_id: u64) {
        self.observers.remove(&observer_id);
    }

    pub fn has_observer(&self, observer_id: u64) -> bool {
        self.observers.contains(&observer_id)
    }

    /// Starts the frame timer when `nb_frames > 1 && frame_rate > 0`.
    pub fn start_anim(&mut self) {
        if self.spec.nb_frames > 1 && self.spec.frame_rate > 0 {
            self.running = true;
            self.timer_interval_ms = Some((1000 / self.spec.frame_rate).max(1));
        }
    }

    /// Stops the frame timer and resets loop and frame counters to `0`.
    pub fn stop_anim(&mut self) {
        self.running = false;
        self.timer_interval_ms = None;
        self.cur_loop = 0;
        self.cur_frame = 0;
    }

    /// Advances to the next animation frame (`AnimBitmap::CmdNextFrame::execute`).
    pub fn advance_frame(&mut self) {
        let nb_frames = self.spec.nb_frames.max(1);
        self.cur_frame = (self.cur_frame + 1) % nb_frames;

        if self.spec.nb_loops > 0 && self.cur_frame == 0 {
            self.cur_loop += 1;
            if self.cur_loop == self.spec.nb_loops {
                self.stop_anim();
                self.cur_frame = nb_frames - 1;
            }
        }
    }

    /// Checks whether `(x, y)` hits a visible pixel in the current frame.
    pub fn hit(&self, x: i32, y: i32) -> bool {
        let frame_h = self.height();
        if x < 0 || x >= self.spec.width || y < 0 || y >= frame_h {
            return false;
        }
        let img_y = self.cur_frame.saturating_mul(frame_h) + y;
        if let Some(mask) = &self.spec.hit_mask {
            let idx = (img_y as usize)
                .saturating_mul(self.spec.width as usize)
                .saturating_add(x as usize);
            mask.get(idx).copied().unwrap_or(false)
        } else {
            img_y >= 0 && img_y < self.spec.total_height
        }
    }

    /// Draws the current frame region onto `graphics` (`AnimBitmap::draw`).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        graphics: &mut dyn OsGraphics,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
        x_offset: i32,
        y_offset: i32,
    ) {
        let frame_h = self.height();
        let y_src = frame_h.saturating_mul(self.cur_frame);
        graphics.draw_bitmap(
            self.spec.bitmap_id,
            x_offset,
            y_src + y_offset,
            x_dest,
            y_dest,
            w,
            h,
            true,
        );
    }
}

/// Target graphics surface (`OSGraphics`).
pub trait OsGraphics {
    #[allow(clippy::too_many_arguments)]
    fn draw_bitmap(
        &mut self,
        bitmap_id: u64,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        alpha: bool,
    );
}

/// Recorded draw call emitted by `CtrlButton::draw`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DrawCall {
    pub bitmap_id: u64,
    pub x_src: i32,
    pub y_src: i32,
    pub x_dest: i32,
    pub y_dest: i32,
    pub width: i32,
    pub height: i32,
    pub alpha: bool,
}

/// In-memory `OsGraphics` implementation for verification and headless rendering.
#[derive(Debug, Default, Clone)]
pub struct RecordingGraphics {
    pub calls: Vec<DrawCall>,
}

impl OsGraphics for RecordingGraphics {
    fn draw_bitmap(
        &mut self,
        bitmap_id: u64,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        alpha: bool,
    ) {
        self.calls.push(DrawCall {
            bitmap_id,
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
            alpha,
        });
    }
}

/// Layout sink notified on control repaints and mouse capture/release (`GenericLayout`).
pub trait GenericLayout {
    fn active_var(&self) -> &VarBool;
    fn on_control_update(
        &mut self,
        control_id: u64,
        width: i32,
        height: i32,
        x_offset: i32,
        y_offset: i32,
    );
    fn on_control_capture(&mut self, control_id: u64);
    fn on_control_release(&mut self, control_id: u64);
}

/// Button FSM states matching `CtrlButton` constructor (`"up"`, `"down"`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum ButtonState {
    Up,
    Down,
    UpOver,
    DownOver,
    Hidden,
}

impl ButtonState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::UpOver => "upOver",
            Self::DownOver => "downOver",
            Self::Hidden => "hidden",
        }
    }
}

/// Transition callbacks implemented in `ctrl_button.cpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ButtonAction {
    UpOverDownOver,
    DownOverUpOver,
    DownOverDown,
    DownDownOver,
    UpOverUp,
    UpUpOver,
    DownUp,
    UpHidden,
    HiddenUp,
}

/// Which of the three button image slots is currently active (`m_pImg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ButtonImageSlot {
    Up,
    Over,
    Down,
}

/// Generic Finite State Machine (`FSM` in `utils/fsm.cpp`) parameterized by callback action `A`.
#[derive(Debug, Clone)]
pub struct Fsm<A: Copy> {
    current_state: String,
    states: BTreeSet<String>,
    transitions: HashMap<(String, String), (String, Option<A>)>,
}

impl<A: Copy> Default for Fsm<A> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A: Copy> Fsm<A> {
    pub fn new() -> Self {
        Self {
            current_state: String::new(),
            states: BTreeSet::new(),
            transitions: HashMap::new(),
        }
    }

    pub fn add_state(&mut self, state: &str) {
        self.states.insert(state.to_owned());
    }

    pub fn add_transition(
        &mut self,
        state1: &str,
        event: &str,
        state2: &str,
        action: Option<A>,
    ) -> VlcResult<()> {
        if !self.states.contains(state1) || !self.states.contains(state2) {
            return Err(VlcError::InvalidArg(format!(
                "FSM: ignoring transition between invalid states ({state1} -> {state2})"
            )));
        }
        let key = (state1.to_owned(), event.to_owned());
        if self.transitions.contains_key(&key) {
            return Err(VlcError::InvalidArg(format!(
                "FSM: transition already exists for ({state1}, {event})"
            )));
        }
        self.transitions.insert(key, (state2.to_owned(), action));
        Ok(())
    }

    pub fn state(&self) -> &str {
        &self.current_state
    }

    pub fn set_state(&mut self, state: &str) -> VlcResult<()> {
        if !self.states.contains(state) {
            return Err(VlcError::InvalidArg(format!(
                "FSM: trying to set an invalid state ({state})"
            )));
        }
        self.current_state = state.to_owned();
        Ok(())
    }

    /// Matches `(current_state, event)` or falls back by trimming trailing `:suffix` parts.
    pub fn handle_transition(&mut self, event: &str) -> Option<Option<A>> {
        let mut candidate = event;
        loop {
            if let Some((next_state, action)) =
                self.transitions.get(&(self.current_state.clone(), candidate.to_owned()))
            {
                self.current_state = next_state.clone();
                return Some(*action);
            }
            match candidate.rfind(':') {
                Some(idx) => candidate = &candidate[..idx],
                None => return None,
            }
        }
    }
}

/// Button control ported from `modules/gui/skins2/controls/ctrl_button.cpp`.
pub struct CtrlButton {
    id: u64,
    fsm: Fsm<ButtonAction>,
    command: Rc<RefCell<dyn CmdGeneric>>,
    tooltip: String,
    help: String,
    visible: Option<VarBool>,
    layout: Option<Rc<RefCell<dyn GenericLayout>>>,
    position: Option<ControlPosition>,
    img_up: AnimBitmap,
    img_over: AnimBitmap,
    img_down: AnimBitmap,
    current_img: Option<ButtonImageSlot>,
}

impl CtrlButton {
    /// Creates a new `CtrlButton` with up/over/down bitmaps, click command, tooltip, help, and
    /// optional visibility variable (`CtrlButton::CtrlButton`).
    pub fn new(
        bmp_up: BitmapSpec,
        bmp_over: BitmapSpec,
        bmp_down: BitmapSpec,
        command: Rc<RefCell<dyn CmdGeneric>>,
        tooltip: impl Into<String>,
        help: impl Into<String>,
        visible: Option<VarBool>,
    ) -> Self {
        let id = next_id();
        if let Some(ref vis) = visible {
            vis.add_observer(id);
        }

        let mut fsm = Fsm::new();
        fsm.add_state("up");
        fsm.add_state("down");
        fsm.add_state("upOver");
        fsm.add_state("downOver");
        fsm.add_state("hidden");

        let _ = fsm.add_transition("upOver", "mouse:left:down", "downOver", Some(ButtonAction::UpOverDownOver));
        let _ = fsm.add_transition("upOver", "mouse:left:dblclick", "downOver", Some(ButtonAction::UpOverDownOver));
        let _ = fsm.add_transition("downOver", "mouse:left:up", "upOver", Some(ButtonAction::DownOverUpOver));
        let _ = fsm.add_transition("downOver", "leave", "down", Some(ButtonAction::DownOverDown));
        let _ = fsm.add_transition("down", "enter", "downOver", Some(ButtonAction::DownDownOver));
        let _ = fsm.add_transition("upOver", "leave", "up", Some(ButtonAction::UpOverUp));
        let _ = fsm.add_transition("up", "enter", "upOver", Some(ButtonAction::UpUpOver));
        let _ = fsm.add_transition("down", "mouse:left:up", "up", Some(ButtonAction::DownUp));
        let _ = fsm.add_transition("up", "special:hide", "hidden", Some(ButtonAction::UpHidden));
        let _ = fsm.add_transition("down", "special:hide", "hidden", Some(ButtonAction::UpHidden));
        let _ = fsm.add_transition("upOver", "special:hide", "hidden", Some(ButtonAction::UpHidden));
        let _ = fsm.add_transition("downOver", "special:hide", "hidden", Some(ButtonAction::UpHidden));
        let _ = fsm.add_transition("hidden", "special:show", "up", Some(ButtonAction::HiddenUp));
        let _ = fsm.set_state("up");

        let mut btn = Self {
            id,
            fsm,
            command,
            tooltip: tooltip.into(),
            help: help.into(),
            visible,
            layout: None,
            position: None,
            img_up: AnimBitmap::new(bmp_up),
            img_over: AnimBitmap::new(bmp_over),
            img_down: AnimBitmap::new(bmp_down),
            current_img: None,
        };
        btn.set_image(Some(ButtonImageSlot::Up));
        btn
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn state(&self) -> &str {
        self.fsm.state()
    }

    pub fn current_image_slot(&self) -> Option<ButtonImageSlot> {
        self.current_img
    }

    pub fn current_image(&self) -> Option<&AnimBitmap> {
        self.current_img.map(|slot| self.slot_ref(slot))
    }

    pub fn current_image_mut(&mut self) -> Option<&mut AnimBitmap> {
        self.current_img.map(|slot| self.slot_mut(slot))
    }

    pub fn get_tooltip_text(&self) -> &str {
        &self.tooltip
    }

    pub fn get_help_text(&self) -> &str {
        &self.help
    }

    pub fn get_type(&self) -> &'static str {
        "button"
    }

    pub fn is_visible(&self) -> bool {
        self.visible.as_ref().is_none_or(VarBool::get)
    }

    pub fn position(&self) -> Option<ControlPosition> {
        self.position
    }

    /// Associates a layout and position (`CtrlButton::setLayout`).
    pub fn set_layout(
        &mut self,
        layout: Rc<RefCell<dyn GenericLayout>>,
        position: ControlPosition,
    ) -> VlcResult<()> {
        if self.layout.is_some() {
            return Err(VlcError::InvalidArg(
                "CtrlButton::set_layout called while already attached to a layout".into(),
            ));
        }
        layout.borrow().active_var().add_observer(self.id);
        self.layout = Some(layout);
        self.position = Some(position);
        Ok(())
    }

    /// Detaches the layout and position (`CtrlButton::unsetLayout`).
    pub fn unset_layout(&mut self) -> VlcResult<()> {
        let Some(layout) = self.layout.take() else {
            return Err(VlcError::InvalidArg(
                "CtrlButton::unset_layout called without an attached layout".into(),
            ));
        };
        layout.borrow().active_var().del_observer(self.id);
        self.position = None;
        Ok(())
    }

    /// Feeds an event string into the button FSM (`CtrlButton::handleEvent`).
    pub fn handle_event(&mut self, event: &str) {
        if let Some(Some(action)) = self.fsm.handle_transition(event) {
            self.execute_action(action);
        }
    }

    /// Returns `true` if `(x, y)` hits the currently displayed image (`CtrlButton::mouseOver`).
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        self.current_image().is_some_and(|img| img.hit(x, y))
    }

    /// Draws the clipped control image onto `graphics` (`CtrlButton::draw`).
    pub fn draw(
        &self,
        graphics: &mut dyn OsGraphics,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
    ) {
        let Some(pos) = self.position else {
            return;
        };
        let Some(img) = self.current_image() else {
            return;
        };
        let region = pos.as_rect();
        let clip = SkinRect::new(x_dest, y_dest, w, h);
        if let Some(inter) = SkinRect::intersect(region, clip) {
            img.draw(
                graphics,
                inter.x,
                inter.y,
                inter.width,
                inter.height,
                inter.x - pos.left,
                inter.y - pos.top,
            );
        }
    }

    /// Handles `Subject<AnimBitmap>` update notifications (`CtrlButton::onUpdate(Subject<AnimBitmap>&)`).
    pub fn on_anim_update(&mut self) {
        if let Some(img) = self.current_image() {
            let w = img.width();
            let h = img.height();
            self.notify_layout(w, h, 0, 0);
        }
    }

    /// Handles `Subject<VarBool>` notifications (`CtrlButton::onUpdate(Subject<VarBool>&)`).
    pub fn on_var_bool_update(&mut self, var: &VarBool) {
        let var_id = var.id();
        let is_visible_var = self.visible.as_ref().is_some_and(|v| v.id() == var_id);
        let is_layout_active_var = self
            .layout
            .as_ref()
            .is_some_and(|l| l.borrow().active_var().id() == var_id);

        if is_visible_var || is_layout_active_var {
            if let Some(img) = self.current_image_mut() {
                img.stop_anim();
                img.start_anim();
            }
        }

        // CtrlGeneric::onUpdate(Subject<VarBool>&)
        if is_visible_var {
            self.notify_layout(-1, -1, 0, 0);
        }
    }

    fn slot_ref(&self, slot: ButtonImageSlot) -> &AnimBitmap {
        match slot {
            ButtonImageSlot::Up => &self.img_up,
            ButtonImageSlot::Over => &self.img_over,
            ButtonImageSlot::Down => &self.img_down,
        }
    }

    fn slot_mut(&mut self, slot: ButtonImageSlot) -> &mut AnimBitmap {
        match slot {
            ButtonImageSlot::Up => &mut self.img_up,
            ButtonImageSlot::Over => &mut self.img_over,
            ButtonImageSlot::Down => &mut self.img_down,
        }
    }

    fn set_image(&mut self, new_slot: Option<ButtonImageSlot>) {
        if new_slot == self.current_img {
            return;
        }
        if let (Some(new_s), Some(old_s)) = (new_slot, self.current_img) {
            if self.slot_ref(new_s) == self.slot_ref(old_s) {
                return;
            }
        }

        let old_slot = self.current_img;
        let old_dims = old_slot.map(|s| {
            let img = self.slot_ref(s);
            (img.width(), img.height())
        });

        self.current_img = new_slot;

        if let Some(s) = old_slot {
            let id = self.id;
            let old_img = self.slot_mut(s);
            old_img.stop_anim();
            old_img.del_observer(id);
        }

        let new_dims = if let Some(s) = new_slot {
            let id = self.id;
            let new_img = self.slot_mut(s);
            new_img.start_anim();
            new_img.add_observer(id);
            Some((new_img.width(), new_img.height()))
        } else {
            None
        };

        self.notify_layout_max_size(old_dims, new_dims);
    }

    fn notify_layout(&self, width: i32, height: i32, x_offset: i32, y_offset: i32) {
        if let Some(ref layout) = self.layout {
            let w = if width > 0 {
                width
            } else {
                self.position.map_or(0, |p| p.width)
            };
            let h = if height > 0 {
                height
            } else {
                self.position.map_or(0, |p| p.height)
            };
            layout
                .borrow_mut()
                .on_control_update(self.id, w, h, x_offset, y_offset);
        }
    }

    fn notify_layout_max_size(
        &self,
        box1: Option<(i32, i32)>,
        box2: Option<(i32, i32)>,
    ) {
        match (box1, box2) {
            (None, None) => self.notify_layout(-1, -1, 0, 0),
            (None, Some((w2, h2))) => self.notify_layout(w2, h2, 0, 0),
            (Some((w1, h1)), None) => self.notify_layout(w1, h1, 0, 0),
            (Some((w1, h1)), Some((w2, h2))) => {
                self.notify_layout(w1.max(w2), h1.max(h2), 0, 0);
            }
        }
    }

    fn capture_mouse(&self) {
        if let Some(ref layout) = self.layout {
            layout.borrow_mut().on_control_capture(self.id);
        }
    }

    fn release_mouse(&self) {
        if let Some(ref layout) = self.layout {
            layout.borrow_mut().on_control_release(self.id);
        }
    }

    fn execute_action(&mut self, action: ButtonAction) {
        match action {
            ButtonAction::UpOverDownOver => {
                self.capture_mouse();
                self.set_image(Some(ButtonImageSlot::Down));
            }
            ButtonAction::DownOverUpOver => {
                self.release_mouse();
                self.set_image(Some(ButtonImageSlot::Up));
                let cmd = Rc::clone(&self.command);
                cmd.borrow_mut().execute();
            }
            ButtonAction::DownOverDown => {
                self.set_image(Some(ButtonImageSlot::Up));
            }
            ButtonAction::DownDownOver => {
                self.set_image(Some(ButtonImageSlot::Down));
            }
            ButtonAction::UpUpOver => {
                self.set_image(Some(ButtonImageSlot::Over));
            }
            ButtonAction::UpOverUp => {
                self.set_image(Some(ButtonImageSlot::Up));
            }
            ButtonAction::DownUp => {
                self.release_mouse();
            }
            ButtonAction::UpHidden => {
                self.set_image(None);
            }
            ButtonAction::HiddenUp => {
                self.set_image(Some(ButtonImageSlot::Up));
            }
        }
    }
}

impl Drop for CtrlButton {
    fn drop(&mut self) {
        let id = self.id;
        if let Some(slot) = self.current_img {
            let img = self.slot_mut(slot);
            img.stop_anim();
            img.del_observer(id);
        }
        if let Some(ref vis) = self.visible {
            vis.del_observer(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct TestCommand {
        executions: usize,
    }

    impl CmdGeneric for TestCommand {
        fn execute(&mut self) {
            self.executions += 1;
        }
    }

    struct TestLayout {
        active: VarBool,
        updates: Vec<(u64, i32, i32, i32, i32)>,
        captures: usize,
        releases: usize,
    }

    impl TestLayout {
        fn new() -> Self {
            Self {
                active: VarBool::new(true),
                updates: Vec::new(),
                captures: 0,
                releases: 0,
            }
        }
    }

    impl GenericLayout for TestLayout {
        fn active_var(&self) -> &VarBool {
            &self.active
        }

        fn on_control_update(
            &mut self,
            control_id: u64,
            width: i32,
            height: i32,
            x_offset: i32,
            y_offset: i32,
        ) {
            self.updates
                .push((control_id, width, height, x_offset, y_offset));
        }

        fn on_control_capture(&mut self, _control_id: u64) {
            self.captures += 1;
        }

        fn on_control_release(&mut self, _control_id: u64) {
            self.releases += 1;
        }
    }

    #[test]
    fn button_fsm_click_leave_and_hide_transitions() {
        let cmd = Rc::new(RefCell::new(TestCommand::default()));
        let layout = Rc::new(RefCell::new(TestLayout::new()));
        let mut btn = CtrlButton::new(
            BitmapSpec::new(20, 10),
            BitmapSpec::new(24, 12),
            BitmapSpec::new(20, 10),
            cmd.clone(),
            "Play",
            "Start playback",
            None,
        );
        btn.set_layout(layout.clone(), ControlPosition::new(10, 10, 20, 10))
            .unwrap();

        assert_eq!(btn.state(), "up");
        assert_eq!(btn.get_type(), "button");
        assert_eq!(btn.get_tooltip_text(), "Play");
        assert_eq!(btn.current_image_slot(), Some(ButtonImageSlot::Up));

        // Hover -> press -> leave -> release outside: no command executed, mouse released.
        btn.handle_event("enter:extra");
        assert_eq!(btn.state(), "upOver");
        assert_eq!(btn.current_image_slot(), Some(ButtonImageSlot::Over));

        btn.handle_event("mouse:left:down:ctrl");
        assert_eq!(btn.state(), "downOver");
        assert_eq!(btn.current_image_slot(), Some(ButtonImageSlot::Down));
        assert_eq!(layout.borrow().captures, 1);

        btn.handle_event("leave");
        assert_eq!(btn.state(), "down");
        assert_eq!(btn.current_image_slot(), Some(ButtonImageSlot::Up));

        btn.handle_event("mouse:left:up");
        assert_eq!(btn.state(), "up");
        assert_eq!(layout.borrow().releases, 1);
        assert_eq!(cmd.borrow().executions, 0);

        // Hover -> dblclick -> release inside: command executes once.
        btn.handle_event("enter");
        btn.handle_event("mouse:left:dblclick");
        btn.handle_event("mouse:left:up");
        assert_eq!(btn.state(), "upOver");
        assert_eq!(btn.current_image_slot(), Some(ButtonImageSlot::Up));
        assert_eq!(cmd.borrow().executions, 1);

        // Hide -> show clears image then restores Up.
        btn.handle_event("special:hide");
        assert_eq!(btn.state(), "hidden");
        assert_eq!(btn.current_image_slot(), None);
        btn.handle_event("special:show");
        assert_eq!(btn.state(), "up");
        assert_eq!(btn.current_image_slot(), Some(ButtonImageSlot::Up));
    }

    #[test]
    fn draw_clips_to_intersection_and_hit_tests_alpha_mask() {
        let cmd = Rc::new(RefCell::new(TestCommand::default()));
        let layout = Rc::new(RefCell::new(TestLayout::new()));
        // 4x2 frame with only (1, 1) and (2, 1) hit-visible.
        let mask = vec![
            false, false, false, false, // row 0
            false, true, true, false, // row 1
        ];
        let spec_up = BitmapSpec::new(4, 2).with_hit_mask(mask);
        let mut btn = CtrlButton::new(
            spec_up.clone(),
            spec_up.clone(),
            spec_up,
            cmd,
            "",
            "",
            None,
        );
        btn.set_layout(layout, ControlPosition::new(100, 50, 4, 2))
            .unwrap();

        assert!(!btn.mouse_over(0, 0));
        assert!(btn.mouse_over(1, 1));
        assert!(!btn.mouse_over(4, 1));

        let mut gfx = RecordingGraphics::default();
        // Clip overlaps [102..104, 50..52], offset inside bitmap should be (2, 0).
        btn.draw(&mut gfx, 102, 48, 10, 4);
        assert_eq!(gfx.calls.len(), 1);
        assert_eq!(gfx.calls[0].x_dest, 102);
        assert_eq!(gfx.calls[0].y_dest, 50);
        assert_eq!(gfx.calls[0].width, 2);
        assert_eq!(gfx.calls[0].height, 2);
        assert_eq!(gfx.calls[0].x_src, 2);
        assert_eq!(gfx.calls[0].y_src, 0);

        // Disjoint clip emits no draw call.
        gfx.calls.clear();
        btn.draw(&mut gfx, 0, 0, 10, 10);
        assert!(gfx.calls.is_empty());
    }

    #[test]
    fn equal_bitmaps_skip_reset_and_var_bool_restarts_animation() {
        let cmd = Rc::new(RefCell::new(TestCommand::default()));
        let layout = Rc::new(RefCell::new(TestLayout::new()));
        let vis = VarBool::new(true);

        let anim_up = BitmapSpec::animated(16, 16, 4, 10, 0);
        let anim_over = anim_up.clone(); // identical bitmap_id & animation specs
        let anim_down = BitmapSpec::animated(16, 16, 2, 10, 1);

        let mut btn = CtrlButton::new(
            anim_up,
            anim_over,
            anim_down,
            cmd,
            "",
            "",
            Some(vis.clone()),
        );
        btn.set_layout(layout.clone(), ControlPosition::new(0, 0, 16, 16))
            .unwrap();
        assert!(btn.is_visible());
        assert!(btn.current_image().unwrap().is_anim_running());

        // Advance frame on Up, then hover to identical Over bitmap: should NOT reset frame.
        btn.current_image_mut().unwrap().advance_frame();
        assert_eq!(btn.current_image().unwrap().cur_frame(), 1);
        btn.handle_event("enter");
        assert_eq!(btn.state(), "upOver");
        assert_eq!(btn.current_image_slot(), Some(ButtonImageSlot::Up));
        assert_eq!(btn.current_image().unwrap().cur_frame(), 1);

        // Visibility VarBool notification restarts animation and triggers layout update.
        vis.set(false);
        assert!(!btn.is_visible());
        btn.on_var_bool_update(&vis);
        assert_eq!(btn.current_image().unwrap().cur_frame(), 0);
        assert!(btn.current_image().unwrap().is_anim_running());
        assert_eq!(layout.borrow().updates.len(), 1);

        // Layout active_var notification restarts animation without redundant visible repaint.
        btn.current_image_mut().unwrap().advance_frame();
        let active_var = layout.borrow().active_var().clone();
        btn.on_var_bool_update(&active_var);
        assert_eq!(btn.current_image().unwrap().cur_frame(), 0);
        assert_eq!(layout.borrow().updates.len(), 1);

        btn.unset_layout().unwrap();
        assert_eq!(active_var.observer_count(), 0);
    }
}
