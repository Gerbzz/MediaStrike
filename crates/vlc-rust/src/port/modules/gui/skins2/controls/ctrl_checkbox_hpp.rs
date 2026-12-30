//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_checkbox.hpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/skins2/controls/ctrl_checkbox.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing)
//!
//! Defines the skins2 dual-state checkbox control (`CtrlCheckbox`), which acts
//! symmetrically like two 3-state buttons (`up`, `over`, `down`) toggled via an
//! observed `VarBool` variable and driven by a finite state machine (`FSM`).

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

/// Opaque identifier representing a skins2 `intf_thread_t *` interface context.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct SkinIntfId(pub usize);

impl SkinIntfId {
    /// Creates a new interface identifier from a raw numeric token.
    pub const fn new(id: usize) -> Self {
        Self(id)
    }

    /// Returns the underlying numeric token.
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

/// Base metadata for skins2 objects (`SkinObject` from `skin_common.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinObject {
    intf: Option<SkinIntfId>,
}

impl SkinObject {
    /// Constructs a `SkinObject` bound to an optional interface context.
    pub const fn new(intf: Option<SkinIntfId>) -> Self {
        Self { intf }
    }

    /// Returns the associated interface context (`getIntf()`).
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.intf
    }
}

/// Axis-aligned integer rectangle mirroring skins2 `rect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl SkinRect {
    /// Creates a rectangle with origin `(x, y)` and dimensions `(width, height)`.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Computes the intersection of two rectangles (`rect::intersect`), returning
    /// `None` if their overlap has non-positive width or height.
    pub fn intersect(r1: Self, r2: Self) -> Option<Self> {
        if r1.width <= 0 || r1.height <= 0 || r2.width <= 0 || r2.height <= 0 {
            return None;
        }
        let x = r1.x.max(r2.x);
        let y = r1.y.max(r2.y);
        let right = r1.x.saturating_add(r1.width).min(r2.x.saturating_add(r2.width));
        let bottom = r1
            .y
            .saturating_add(r1.height)
            .min(r2.y.saturating_add(r2.height));
        let width = right - x;
        let height = bottom - y;
        if width > 0 && height > 0 {
            Some(Self::new(x, y, width, height))
        } else {
            None
        }
    }
}

/// Control bounding position inside a skins2 layout (`Position`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Position {
    /// Creates a new layout position.
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    /// Returns the left coordinate (`getLeft()`).
    pub const fn get_left(&self) -> i32 {
        self.left
    }

    /// Returns the top coordinate (`getTop()`).
    pub const fn get_top(&self) -> i32 {
        self.top
    }

    /// Returns the width (`getWidth()`).
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Returns the height (`getHeight()`).
    pub const fn get_height(&self) -> i32 {
        self.height
    }
}

/// Read-only bitmap asset descriptor (`GenericBitmap`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericBitmap {
    id: String,
    width: i32,
    height: i32,
    nb_frames: i32,
    frame_rate: i32,
    nb_loops: i32,
    /// Optional per-pixel hit mask (`true` = opaque/visible pixel).
    hit_mask: Option<Vec<bool>>,
}

impl GenericBitmap {
    /// Creates a new bitmap with uniform hit-testing across its bounds.
    pub fn new(id: impl Into<String>, width: i32, height: i32) -> Self {
        Self {
            id: id.into(),
            width: width.max(0),
            height: height.max(0),
            nb_frames: 1,
            frame_rate: 0,
            nb_loops: 0,
            hit_mask: None,
        }
    }

    /// Configures animation parameters (`nbFrames`, `fps`, `nbLoops`).
    pub fn with_animation(mut self, nb_frames: i32, frame_rate: i32, nb_loops: i32) -> Self {
        self.nb_frames = nb_frames.max(1);
        self.frame_rate = frame_rate.max(0);
        self.nb_loops = nb_loops.max(0);
        self
    }

    /// Attaches an explicit row-major per-pixel alpha/visibility hit mask.
    pub fn with_hit_mask(mut self, mask: Vec<bool>) -> VlcResult<Self> {
        let expected = (self.width as usize).saturating_mul(self.height as usize);
        if mask.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "hit mask length {} does not match {}x{} ({})",
                mask.len(),
                self.width,
                self.height,
                expected
            )));
        }
        self.hit_mask = Some(mask);
        Ok(self)
    }

    /// Returns the bitmap identifier.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Returns the bitmap width in pixels (`getWidth()`).
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Returns the bitmap height in pixels (`getHeight()`).
    pub const fn get_height(&self) -> i32 {
        self.height
    }

    /// Returns the number of animation frames (`getNbFrames()`).
    pub const fn get_nb_frames(&self) -> i32 {
        self.nb_frames
    }

    /// Returns the animation frame rate in frames per second (`getFrameRate()`).
    pub const fn get_frame_rate(&self) -> i32 {
        self.frame_rate
    }

    /// Returns the number of animation loops (`getNbLoops()`).
    pub const fn get_nb_loops(&self) -> i32 {
        self.nb_loops
    }

    /// Checks whether `(x, y)` hits a visible pixel in the bitmap.
    pub fn hit(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return false;
        }
        match &self.hit_mask {
            Some(mask) => {
                let idx = (y as usize)
                    .saturating_mul(self.width as usize)
                    .saturating_add(x as usize);
                mask.get(idx).copied().unwrap_or(false)
            }
            None => true,
        }
    }
}

/// Recorded draw operation emitted into [`OSGraphics`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DrawOp {
    pub bitmap_id: String,
    pub frame: i32,
    pub x_dest: i32,
    pub y_dest: i32,
    pub width: i32,
    pub height: i32,
    pub x_offset: i32,
    pub y_offset: i32,
}

/// Graphics surface target (`OSGraphics`) capturing draw calls.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct OSGraphics {
    ops: Vec<DrawOp>,
}

impl OSGraphics {
    /// Creates an empty graphics target.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a bitmap blit operation.
    pub fn draw_bitmap(&mut self, op: DrawOp) {
        self.ops.push(op);
    }

    /// Returns all recorded draw operations.
    pub fn operations(&self) -> &[DrawOp] {
        &self.ops
    }

    /// Clears recorded draw operations.
    pub fn clear(&mut self) {
        self.ops.clear();
    }
}

/// Animated bitmap wrapper (`AnimBitmap` from `modules/gui/skins2/src/anim_bitmap.hpp`).
#[derive(Debug, Clone)]
pub struct AnimBitmap {
    base: SkinObject,
    bitmap: GenericBitmap,
    cur_frame: i32,
    cur_loop: i32,
    animating: bool,
}

impl PartialEq for AnimBitmap {
    fn eq(&self, other: &Self) -> bool {
        self.bitmap == other.bitmap && self.cur_frame == other.cur_frame
    }
}

impl Eq for AnimBitmap {}

impl AnimBitmap {
    /// Creates a new `AnimBitmap` wrapping `bitmap`.
    pub fn new(intf: Option<SkinIntfId>, bitmap: GenericBitmap) -> Self {
        Self {
            base: SkinObject::new(intf),
            bitmap,
            cur_frame: 0,
            cur_loop: 0,
            animating: false,
        }
    }

    /// Returns the associated interface context.
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.base.get_intf()
    }

    /// Starts the animation (`startAnim()`).
    pub fn start_anim(&mut self) {
        if self.bitmap.get_nb_frames() > 1 {
            self.animating = true;
        }
        self.cur_frame = 0;
        self.cur_loop = 0;
    }

    /// Stops the animation (`stopAnim()`).
    pub fn stop_anim(&mut self) {
        self.animating = false;
    }

    /// Returns `true` if the animation timer is active.
    pub const fn is_animating(&self) -> bool {
        self.animating
    }

    /// Advances to the next animation frame, returning `true` if the frame changed.
    pub fn next_frame(&mut self) -> bool {
        if !self.animating || self.bitmap.get_nb_frames() <= 1 {
            return false;
        }
        let next = self.cur_frame + 1;
        if next < self.bitmap.get_nb_frames() {
            self.cur_frame = next;
            true
        } else if self.bitmap.get_nb_loops() == 0 || self.cur_loop + 1 < self.bitmap.get_nb_loops() {
            self.cur_loop += 1;
            self.cur_frame = 0;
            true
        } else {
            self.animating = false;
            false
        }
    }

    /// Draws the current frame region onto `graphics` (`draw()`).
    pub fn draw(
        &self,
        graphics: &mut OSGraphics,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
        x_offset: i32,
        y_offset: i32,
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        graphics.draw_bitmap(DrawOp {
            bitmap_id: self.bitmap.id().to_string(),
            frame: self.cur_frame,
            x_dest,
            y_dest,
            width: w,
            height: h,
            x_offset,
            y_offset,
        });
    }

    /// Checks whether the pixel at `(x, y)` is visible (`hit()`).
    pub fn hit(&self, x: i32, y: i32) -> bool {
        self.bitmap.hit(x, y)
    }

    /// Returns the width of the current frame (`getWidth()`).
    pub const fn get_width(&self) -> i32 {
        self.bitmap.get_width()
    }

    /// Returns the height of the current frame (`getHeight()`).
    pub const fn get_height(&self) -> i32 {
        self.bitmap.get_height()
    }

    /// Returns the underlying bitmap descriptor.
    pub const fn bitmap(&self) -> &GenericBitmap {
        &self.bitmap
    }
}

/// Base trait for skins2 commands (`CmdGeneric`).
pub trait CmdGeneric: Send {
    /// Executes the command (`virtual void execute() = 0`).
    fn execute(&mut self);

    /// Returns the command type identifier (`virtual std::string getType() const`).
    fn get_type(&self) -> String {
        String::new()
    }
}

/// Shared handle to a boxed [`CmdGeneric`] implementation.
#[derive(Clone)]
pub struct CmdGenericHandle {
    inner: Arc<Mutex<Box<dyn CmdGeneric>>>,
}

impl CmdGenericHandle {
    /// Wraps a concrete [`CmdGeneric`] command in a shared handle.
    pub fn new<C: CmdGeneric + 'static>(cmd: C) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Box::new(cmd))),
        }
    }

    /// Executes the underlying command.
    pub fn execute(&self) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("CmdGeneric mutex poisoned".to_string()))?;
        guard.execute();
        Ok(())
    }

    /// Returns the underlying command type string.
    pub fn get_type(&self) -> VlcResult<String> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("CmdGeneric mutex poisoned".to_string()))?;
        Ok(guard.get_type())
    }
}

impl std::fmt::Debug for CmdGenericHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let cmd_type = self.get_type().unwrap_or_else(|_| "<poisoned>".to_string());
        f.debug_struct("CmdGenericHandle")
            .field("type", &cmd_type)
            .finish()
    }
}

/// Observable boolean variable (`VarBool` from `modules/gui/skins2/utils/var_bool.hpp`).
#[derive(Debug, Clone)]
pub struct VarBool {
    name: String,
    value: bool,
    revision: u64,
}

impl VarBool {
    /// Creates a new `VarBool` with an initial value.
    pub fn new(name: impl Into<String>, initial: bool) -> Self {
        Self {
            name: name.into(),
            value: initial,
            revision: 0,
        }
    }

    /// Returns the variable name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the current boolean value (`get()`).
    pub const fn get(&self) -> bool {
        self.value
    }

    /// Sets the boolean value (`set()`), incrementing the revision if changed.
    pub fn set(&mut self, value: bool) -> bool {
        if self.value != value {
            self.value = value;
            self.revision = self.revision.saturating_add(1);
            true
        } else {
            false
        }
    }

    /// Returns the monotonic change counter.
    pub const fn revision(&self) -> u64 {
        self.revision
    }
}

/// Generic skins2 event abstraction (`EvtGeneric`).
pub trait EvtGeneric {
    /// Returns the canonical string form of the event (`getAsString()`),
    /// such as `"mouse:left:down"`, `"enter"`, `"leave"`, `"special:hide"`.
    fn get_as_string(&self) -> &str;
}

/// Simple string-backed skins2 event.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct StringEvent(pub String);

impl StringEvent {
    /// Creates a new event from its string representation.
    pub fn new(event: impl Into<String>) -> Self {
        Self(event.into())
    }
}

impl EvtGeneric for StringEvent {
    fn get_as_string(&self) -> &str {
        &self.0
    }
}

/// Canonical FSM states used by [`CtrlCheckbox`].
pub const STATE_UP: &str = "up";
pub const STATE_DOWN: &str = "down";
pub const STATE_UP_OVER: &str = "upOver";
pub const STATE_DOWN_OVER: &str = "downOver";
pub const STATE_HIDDEN: &str = "hidden";

/// Canonical event names handled by [`CtrlCheckbox`].
pub const EVT_MOUSE_LEFT_DOWN: &str = "mouse:left:down";
pub const EVT_MOUSE_LEFT_DBLCLICK: &str = "mouse:left:dblclick";
pub const EVT_MOUSE_LEFT_UP: &str = "mouse:left:up";
pub const EVT_ENTER: &str = "enter";
pub const EVT_LEAVE: &str = "leave";
pub const EVT_SPECIAL_HIDE: &str = "special:hide";
pub const EVT_SPECIAL_SHOW: &str = "special:show";

/// Identifies the 9 `DEFINE_CALLBACK(CtrlCheckbox, ...)` transition actions
/// declared in `ctrl_checkbox.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CheckboxCallback {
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

impl CheckboxCallback {
    /// Returns the upstream `DEFINE_CALLBACK` command type string (`"CmdCtrlCheckbox..."`).
    pub const fn type_name(self) -> &'static str {
        match self {
            Self::UpOverDownOver => "CmdCtrlCheckboxUpOverDownOver",
            Self::DownOverUpOver => "CmdCtrlCheckboxDownOverUpOver",
            Self::DownOverDown => "CmdCtrlCheckboxDownOverDown",
            Self::DownDownOver => "CmdCtrlCheckboxDownDownOver",
            Self::UpOverUp => "CmdCtrlCheckboxUpOverUp",
            Self::UpUpOver => "CmdCtrlCheckboxUpUpOver",
            Self::DownUp => "CmdCtrlCheckboxDownUp",
            Self::UpHidden => "CmdCtrlCheckboxUpHidden",
            Self::HiddenUp => "CmdCtrlCheckboxHiddenUp",
        }
    }
}

/// Finite State Machine (`FSM` from `modules/gui/skins2/utils/fsm.hpp`) parameterized
/// by the transition callback tag `C`.
#[derive(Debug, Clone)]
pub struct Fsm<C: Copy + Eq> {
    base: SkinObject,
    current_state: String,
    states: BTreeSet<String>,
    transitions: BTreeMap<(String, String), (String, Option<C>)>,
}

impl<C: Copy + Eq> Fsm<C> {
    /// Creates an empty FSM bound to an optional interface context.
    pub fn new(intf: Option<SkinIntfId>) -> Self {
        Self {
            base: SkinObject::new(intf),
            current_state: String::new(),
            states: BTreeSet::new(),
            transitions: BTreeMap::new(),
        }
    }

    /// Returns the associated interface context.
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.base.get_intf()
    }

    /// Adds a state to the machine (`addState()`).
    pub fn add_state(&mut self, state: impl Into<String>) {
        self.states.insert(state.into());
    }

    /// Adds a transition `(state1, event) -> (state2, callback)` (`addTransition()`).
    pub fn add_transition(
        &mut self,
        state1: impl Into<String>,
        event: impl Into<String>,
        state2: impl Into<String>,
        callback: Option<C>,
    ) -> VlcResult<()> {
        let s1 = state1.into();
        let s2 = state2.into();
        if !self.states.contains(&s1) {
            return Err(VlcError::InvalidArg(format!("unknown source state: {s1}")));
        }
        if !self.states.contains(&s2) {
            return Err(VlcError::InvalidArg(format!("unknown target state: {s2}")));
        }
        self.transitions
            .insert((s1, event.into()), (s2, callback));
        Ok(())
    }

    /// Returns the current state name (`getState()`).
    pub fn get_state(&self) -> &str {
        &self.current_state
    }

    /// Sets the current state directly (`setState()`).
    pub fn set_state(&mut self, state: impl Into<String>) -> VlcResult<()> {
        let s = state.into();
        if !self.states.contains(&s) {
            return Err(VlcError::InvalidArg(format!("unknown state: {s}")));
        }
        self.current_state = s;
        Ok(())
    }

    /// Applies a matching transition for `event`, returning the associated callback
    /// if a transition matched (`handleTransition()`).
    pub fn handle_transition(&mut self, event: &str) -> Option<C> {
        let key = (self.current_state.clone(), event.to_string());
        if let Some((next_state, callback)) = self.transitions.get(&key) {
            self.current_state = next_state.clone();
            *callback
        } else {
            None
        }
    }
}

/// Identifies which of the two checkbox states/banks (`1` vs `2`) is active.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CheckboxBank {
    /// First state (`m_rVariable == false`), using `1` images, `rCommand1`, `rTooltip1`.
    State1,
    /// Second state (`m_rVariable == true`), using `2` images, `rCommand2`, `rTooltip2`.
    State2,
}

/// Identifies which visual slot within the active bank is currently displayed.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CheckboxImageSlot {
    Up,
    Over,
    Down,
}

/// Base trait for skins2 UI controls (`CtrlGeneric` from `ctrl_generic.hpp`).
pub trait CtrlGeneric {
    /// Handles an incoming event (`handleEvent()`).
    fn handle_event(&mut self, event: &dyn EvtGeneric);

    /// Checks whether `(x, y)` lies inside the visible region of the control (`mouseOver()`).
    fn mouse_over(&self, x: i32, y: i32) -> bool;

    /// Draws the control onto `graphics` within the clip rectangle (`draw()`).
    fn draw(&mut self, graphics: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32);

    /// Returns the tooltip text (`getTooltipText()`).
    fn get_tooltip_text(&self) -> &str;

    /// Returns the control type name for custom RTTI (`getType()`).
    fn get_type(&self) -> &str;
}

/// Configuration arguments mirroring the `CtrlCheckbox::CtrlCheckbox(...)` constructor.
#[derive(Debug, Clone)]
pub struct CtrlCheckboxParams {
    pub intf: Option<SkinIntfId>,
    pub bmp_up1: GenericBitmap,
    pub bmp_over1: GenericBitmap,
    pub bmp_down1: GenericBitmap,
    pub bmp_up2: GenericBitmap,
    pub bmp_over2: GenericBitmap,
    pub bmp_down2: GenericBitmap,
    pub command1: CmdGenericHandle,
    pub command2: CmdGenericHandle,
    pub tooltip1: String,
    pub tooltip2: String,
    pub variable: Arc<Mutex<VarBool>>,
    pub help: String,
    pub visible: Option<Arc<Mutex<VarBool>>>,
}

/// Dual-state checkbox control (`CtrlCheckbox` from `modules/gui/skins2/controls/ctrl_checkbox.hpp`).
///
/// Acts symmetrically as two 3-state buttons (`State1` and `State2`) toggled
/// when the observed `VarBool` changes, driving image transitions through an
/// internal `FSM`.
#[derive(Debug)]
pub struct CtrlCheckbox {
    base: SkinObject,
    fsm: Fsm<CheckboxCallback>,
    variable: Arc<Mutex<VarBool>>,
    observed_revision: u64,
    visible: Option<Arc<Mutex<VarBool>>>,
    position: Option<Position>,
    help: String,
    command1: CmdGenericHandle,
    command2: CmdGenericHandle,
    tooltip1: String,
    tooltip2: String,
    img_up1: AnimBitmap,
    img_over1: AnimBitmap,
    img_down1: AnimBitmap,
    img_up2: AnimBitmap,
    img_over2: AnimBitmap,
    img_down2: AnimBitmap,
    active_bank: CheckboxBank,
    current_slot: Option<CheckboxImageSlot>,
    mouse_captured: bool,
    tooltip_change_count: u64,
    layout_notifications: Vec<(i32, i32)>,
    layout_max_size_notifications: Vec<((i32, i32), (i32, i32))>,
}

impl CtrlCheckbox {
    /// Creates a checkbox with 6 images (3 per boolean state), 2 commands, and 2 tooltips.
    pub fn new(params: CtrlCheckboxParams) -> Self {
        let mut fsm = Fsm::new(params.intf);

        fsm.add_state(STATE_UP);
        fsm.add_state(STATE_DOWN);
        fsm.add_state(STATE_UP_OVER);
        fsm.add_state(STATE_DOWN_OVER);
        fsm.add_state(STATE_HIDDEN);

        let _ = fsm.add_transition(
            STATE_UP_OVER,
            EVT_MOUSE_LEFT_DOWN,
            STATE_DOWN_OVER,
            Some(CheckboxCallback::UpOverDownOver),
        );
        let _ = fsm.add_transition(
            STATE_UP_OVER,
            EVT_MOUSE_LEFT_DBLCLICK,
            STATE_DOWN_OVER,
            Some(CheckboxCallback::UpOverDownOver),
        );
        let _ = fsm.add_transition(
            STATE_DOWN_OVER,
            EVT_MOUSE_LEFT_UP,
            STATE_UP_OVER,
            Some(CheckboxCallback::DownOverUpOver),
        );
        let _ = fsm.add_transition(
            STATE_DOWN_OVER,
            EVT_LEAVE,
            STATE_DOWN,
            Some(CheckboxCallback::DownOverDown),
        );
        let _ = fsm.add_transition(
            STATE_DOWN,
            EVT_ENTER,
            STATE_DOWN_OVER,
            Some(CheckboxCallback::DownDownOver),
        );
        let _ = fsm.add_transition(
            STATE_UP_OVER,
            EVT_LEAVE,
            STATE_UP,
            Some(CheckboxCallback::UpOverUp),
        );
        let _ = fsm.add_transition(
            STATE_UP,
            EVT_ENTER,
            STATE_UP_OVER,
            Some(CheckboxCallback::UpUpOver),
        );
        let _ = fsm.add_transition(
            STATE_DOWN,
            EVT_MOUSE_LEFT_UP,
            STATE_UP,
            Some(CheckboxCallback::DownUp),
        );
        let _ = fsm.add_transition(
            STATE_UP,
            EVT_SPECIAL_HIDE,
            STATE_HIDDEN,
            Some(CheckboxCallback::UpHidden),
        );
        let _ = fsm.add_transition(
            STATE_DOWN,
            EVT_SPECIAL_HIDE,
            STATE_HIDDEN,
            Some(CheckboxCallback::UpHidden),
        );
        let _ = fsm.add_transition(
            STATE_UP_OVER,
            EVT_SPECIAL_HIDE,
            STATE_HIDDEN,
            Some(CheckboxCallback::UpHidden),
        );
        let _ = fsm.add_transition(
            STATE_DOWN_OVER,
            EVT_SPECIAL_HIDE,
            STATE_HIDDEN,
            Some(CheckboxCallback::UpHidden),
        );
        let _ = fsm.add_transition(
            STATE_HIDDEN,
            EVT_SPECIAL_SHOW,
            STATE_UP,
            Some(CheckboxCallback::HiddenUp),
        );

        let _ = fsm.set_state(STATE_UP);

        let (initial_val, initial_rev) = params
            .variable
            .lock()
            .map(|v| (v.get(), v.revision()))
            .unwrap_or((false, 0));

        let active_bank = if !initial_val {
            CheckboxBank::State1
        } else {
            CheckboxBank::State2
        };

        Self {
            base: SkinObject::new(params.intf),
            fsm,
            variable: params.variable,
            observed_revision: initial_rev,
            visible: params.visible,
            position: None,
            help: params.help,
            command1: params.command1,
            command2: params.command2,
            tooltip1: params.tooltip1,
            tooltip2: params.tooltip2,
            img_up1: AnimBitmap::new(params.intf, params.bmp_up1),
            img_over1: AnimBitmap::new(params.intf, params.bmp_over1),
            img_down1: AnimBitmap::new(params.intf, params.bmp_down1),
            img_up2: AnimBitmap::new(params.intf, params.bmp_up2),
            img_over2: AnimBitmap::new(params.intf, params.bmp_over2),
            img_down2: AnimBitmap::new(params.intf, params.bmp_down2),
            active_bank,
            current_slot: Some(CheckboxImageSlot::Up),
            mouse_captured: false,
            tooltip_change_count: 0,
            layout_notifications: Vec::new(),
            layout_max_size_notifications: Vec::new(),
        }
    }

    /// Returns the associated interface context (`getIntf()`).
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.base.get_intf()
    }

    /// Returns the help text (`getHelpText()`).
    pub fn get_help_text(&self) -> &str {
        &self.help
    }

    /// Returns `true` if the control is visible according to `pVisible` (`isVisible()`).
    pub fn is_visible(&self) -> bool {
        match &self.visible {
            Some(var) => var.lock().map(|v| v.get()).unwrap_or(true),
            None => true,
        }
    }

    /// Sets the control's layout position (`setLayout` position component).
    pub fn set_position(&mut self, position: Position) {
        self.position = Some(position);
    }

    /// Clears the control's layout position (`unsetLayout`).
    pub fn unset_position(&mut self) {
        self.position = None;
    }

    /// Returns the current layout position (`getPosition()`).
    pub const fn get_position(&self) -> Option<&Position> {
        self.position.as_ref()
    }

    /// Returns the current FSM state string.
    pub fn fsm_state(&self) -> &str {
        self.fsm.get_state()
    }

    /// Returns which image/command bank (`State1` or `State2`) is currently active.
    pub const fn active_bank(&self) -> CheckboxBank {
        self.active_bank
    }

    /// Returns the current image slot (`Up`, `Over`, `Down`, or `None` when hidden).
    pub const fn current_slot(&self) -> Option<CheckboxImageSlot> {
        self.current_slot
    }

    /// Returns `true` if the checkbox currently holds mouse capture.
    pub const fn is_mouse_captured(&self) -> bool {
        self.mouse_captured
    }

    /// Returns how many times `notifyTooltipChange()` has been triggered.
    pub const fn tooltip_change_count(&self) -> u64 {
        self.tooltip_change_count
    }

    /// Returns recorded `(width, height)` arguments passed to `notifyLayout`.
    pub fn layout_notifications(&self) -> &[(i32, i32)] {
        &self.layout_notifications
    }

    /// Returns recorded `((old_w, old_h), (new_w, new_h))` pairs passed to `notifyLayoutMaxSize`.
    pub fn layout_max_size_notifications(&self) -> &[((i32, i32), (i32, i32))] {
        &self.layout_max_size_notifications
    }

    /// Returns the active command handle (`m_pCommand`).
    pub fn active_command(&self) -> &CmdGenericHandle {
        match self.active_bank {
            CheckboxBank::State1 => &self.command1,
            CheckboxBank::State2 => &self.command2,
        }
    }

    /// Returns a reference to the currently displayed [`AnimBitmap`], if not hidden.
    pub fn current_image(&self) -> Option<&AnimBitmap> {
        self.current_slot.map(|slot| self.image_for(self.active_bank, slot))
    }

    /// Polls the observed `VarBool` and triggers [`Self::on_var_bool_update`] if its
    /// revision changed since the last observation.
    pub fn sync_observed_variable(&mut self) -> bool {
        let rev = self.variable.lock().map(|v| v.revision()).unwrap_or(self.observed_revision);
        if rev != self.observed_revision {
            self.observed_revision = rev;
            self.on_var_bool_update();
            true
        } else {
            false
        }
    }

    /// Called when the observed boolean variable is modified (`onVarBoolUpdate()`).
    pub fn on_var_bool_update(&mut self) {
        self.change_button();
    }

    /// Called when the current animated bitmap advances a frame (`onUpdate()`).
    pub fn on_update_anim(&mut self) {
        if let Some(img) = self.current_image() {
            let (w, h) = (img.get_width(), img.get_height());
            self.layout_notifications.push((w, h));
        }
    }

    /// Changes the current image (`setImage()`), updating animation state and layout bounds.
    pub fn set_image(&mut self, next_slot: Option<CheckboxImageSlot>) {
        if next_slot == self.current_slot {
            return;
        }

        if let (Some(new_s), Some(old_s)) = (next_slot, self.current_slot) {
            let new_img = self.image_for(self.active_bank, new_s);
            let old_img = self.image_for(self.active_bank, old_s);
            if new_img == old_img {
                return;
            }
        }

        let old_dims = self
            .current_slot
            .map(|s| {
                let img = self.image_for(self.active_bank, s);
                (img.get_width(), img.get_height())
            })
            .unwrap_or((0, 0));

        if let Some(old_s) = self.current_slot {
            self.image_for_mut(self.active_bank, old_s).stop_anim();
        }

        self.current_slot = next_slot;

        let new_dims = if let Some(new_s) = next_slot {
            let img = self.image_for_mut(self.active_bank, new_s);
            img.start_anim();
            (img.get_width(), img.get_height())
        } else {
            (0, 0)
        };

        self.layout_max_size_notifications
            .push((old_dims, new_dims));
    }

    /// Switches between button bank 1 and button bank 2 (`changeButton()`).
    pub fn change_button(&mut self) {
        let old_bank = self.active_bank;
        let old_slot = self.current_slot;
        let old_dims = old_slot
            .map(|s| {
                let img = self.image_for(old_bank, s);
                (img.get_width(), img.get_height())
            })
            .unwrap_or((0, 0));

        let new_bank = match old_bank {
            CheckboxBank::State1 => CheckboxBank::State2,
            CheckboxBank::State2 => CheckboxBank::State1,
        };

        let same_visual = old_slot
            .map(|s| self.image_for(new_bank, CheckboxImageSlot::Up) == self.image_for(old_bank, s))
            .unwrap_or(false);

        self.active_bank = new_bank;
        self.current_slot = Some(CheckboxImageSlot::Up);

        if !same_visual {
            if let Some(s) = old_slot {
                self.image_for_mut(old_bank, s).stop_anim();
            }
            let new_img = self.image_for_mut(new_bank, CheckboxImageSlot::Up);
            new_img.start_anim();
            let new_dims = (new_img.get_width(), new_img.get_height());
            self.layout_max_size_notifications
                .push((old_dims, new_dims));
        }

        self.tooltip_change_count = self.tooltip_change_count.saturating_add(1);
    }

    fn execute_callback(&mut self, callback: CheckboxCallback) {
        match callback {
            CheckboxCallback::UpOverDownOver => {
                self.mouse_captured = true;
                self.set_image(Some(CheckboxImageSlot::Down));
            }
            CheckboxCallback::DownOverUpOver => {
                self.mouse_captured = false;
                self.set_image(Some(CheckboxImageSlot::Up));
                let _ = self.active_command().execute();
            }
            CheckboxCallback::DownOverDown => {
                self.set_image(Some(CheckboxImageSlot::Up));
            }
            CheckboxCallback::DownDownOver => {
                self.set_image(Some(CheckboxImageSlot::Down));
            }
            CheckboxCallback::UpUpOver => {
                self.set_image(Some(CheckboxImageSlot::Over));
            }
            CheckboxCallback::UpOverUp => {
                self.set_image(Some(CheckboxImageSlot::Up));
            }
            CheckboxCallback::DownUp => {
                self.mouse_captured = false;
            }
            CheckboxCallback::UpHidden => {
                self.set_image(None);
            }
            CheckboxCallback::HiddenUp => {
                self.set_image(Some(CheckboxImageSlot::Up));
            }
        }
    }

    fn image_for(&self, bank: CheckboxBank, slot: CheckboxImageSlot) -> &AnimBitmap {
        match (bank, slot) {
            (CheckboxBank::State1, CheckboxImageSlot::Up) => &self.img_up1,
            (CheckboxBank::State1, CheckboxImageSlot::Over) => &self.img_over1,
            (CheckboxBank::State1, CheckboxImageSlot::Down) => &self.img_down1,
            (CheckboxBank::State2, CheckboxImageSlot::Up) => &self.img_up2,
            (CheckboxBank::State2, CheckboxImageSlot::Over) => &self.img_over2,
            (CheckboxBank::State2, CheckboxImageSlot::Down) => &self.img_down2,
        }
    }

    fn image_for_mut(&mut self, bank: CheckboxBank, slot: CheckboxImageSlot) -> &mut AnimBitmap {
        match (bank, slot) {
            (CheckboxBank::State1, CheckboxImageSlot::Up) => &mut self.img_up1,
            (CheckboxBank::State1, CheckboxImageSlot::Over) => &mut self.img_over1,
            (CheckboxBank::State1, CheckboxImageSlot::Down) => &mut self.img_down1,
            (CheckboxBank::State2, CheckboxImageSlot::Up) => &mut self.img_up2,
            (CheckboxBank::State2, CheckboxImageSlot::Over) => &mut self.img_over2,
            (CheckboxBank::State2, CheckboxImageSlot::Down) => &mut self.img_down2,
        }
    }
}

impl CtrlGeneric for CtrlCheckbox {
    fn handle_event(&mut self, event: &dyn EvtGeneric) {
        if let Some(callback) = self.fsm.handle_transition(event.get_as_string()) {
            self.execute_callback(callback);
        }
    }

    fn mouse_over(&self, x: i32, y: i32) -> bool {
        self.current_image().map(|img| img.hit(x, y)).unwrap_or(false)
    }

    fn draw(&mut self, graphics: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        let Some(pos) = self.position else {
            return;
        };
        let Some(img) = self.current_image() else {
            return;
        };

        let region = SkinRect::new(
            pos.get_left(),
            pos.get_top(),
            img.get_width(),
            img.get_height(),
        );
        let clip = SkinRect::new(x_dest, y_dest, w, h);

        if let Some(inter) = SkinRect::intersect(region, clip) {
            img.draw(
                graphics,
                inter.x,
                inter.y,
                inter.width,
                inter.height,
                inter.x - pos.get_left(),
                inter.y - pos.get_top(),
            );
        }
    }

    fn get_tooltip_text(&self) -> &str {
        match self.active_bank {
            CheckboxBank::State1 => &self.tooltip1,
            CheckboxBank::State2 => &self.tooltip2,
        }
    }

    fn get_type(&self) -> &str {
        "checkbox"
    }
}

impl Drop for CtrlCheckbox {
    fn drop(&mut self) {
        if let Some(slot) = self.current_slot {
            self.image_for_mut(self.active_bank, slot).stop_anim();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountCmd {
        tag: &'static str,
        hits: Arc<AtomicUsize>,
    }

    impl CmdGeneric for CountCmd {
        fn execute(&mut self) {
            self.hits.fetch_add(1, Ordering::SeqCst);
        }

        fn get_type(&self) -> String {
            self.tag.to_string()
        }
    }

    fn make_checkbox(initial_state: bool) -> (CtrlCheckbox, Arc<AtomicUsize>, Arc<AtomicUsize>) {
        let hits1 = Arc::new(AtomicUsize::new(0));
        let hits2 = Arc::new(AtomicUsize::new(0));
        let var = Arc::new(Mutex::new(VarBool::new("loop", initial_state)));

        let params = CtrlCheckboxParams {
            intf: Some(SkinIntfId::new(1)),
            bmp_up1: GenericBitmap::new("up1", 24, 24),
            bmp_over1: GenericBitmap::new("over1", 24, 24),
            bmp_down1: GenericBitmap::new("down1", 24, 24),
            bmp_up2: GenericBitmap::new("up2", 32, 32),
            bmp_over2: GenericBitmap::new("over2", 32, 32),
            bmp_down2: GenericBitmap::new("down2", 32, 32),
            command1: CmdGenericHandle::new(CountCmd {
                tag: "cmd1",
                hits: Arc::clone(&hits1),
            }),
            command2: CmdGenericHandle::new(CountCmd {
                tag: "cmd2",
                hits: Arc::clone(&hits2),
            }),
            tooltip1: "Enable loop".to_string(),
            tooltip2: "Disable loop".to_string(),
            variable: var,
            help: "Toggle loop mode".to_string(),
            visible: None,
        };

        (CtrlCheckbox::new(params), hits1, hits2)
    }

    #[test]
    fn initial_state_follows_var_bool_and_rtti() {
        let (cb_false, _, _) = make_checkbox(false);
        assert_eq!(cb_false.get_type(), "checkbox");
        assert_eq!(cb_false.active_bank(), CheckboxBank::State1);
        assert_eq!(cb_false.current_slot(), Some(CheckboxImageSlot::Up));
        assert_eq!(cb_false.get_tooltip_text(), "Enable loop");
        assert_eq!(cb_false.fsm_state(), STATE_UP);
        assert!(cb_false.is_visible());

        let (cb_true, _, _) = make_checkbox(true);
        assert_eq!(cb_true.active_bank(), CheckboxBank::State2);
        assert_eq!(cb_true.get_tooltip_text(), "Disable loop");
        assert_eq!(cb_true.current_image().unwrap().get_width(), 32);
    }

    #[test]
    fn fsm_click_and_cancel_transitions_match_upstream() {
        let (mut cb, hits1, hits2) = make_checkbox(false);

        cb.handle_event(&StringEvent::new(EVT_ENTER));
        assert_eq!(cb.fsm_state(), STATE_UP_OVER);
        assert_eq!(cb.current_slot(), Some(CheckboxImageSlot::Over));

        cb.handle_event(&StringEvent::new(EVT_MOUSE_LEFT_DOWN));
        assert_eq!(cb.fsm_state(), STATE_DOWN_OVER);
        assert_eq!(cb.current_slot(), Some(CheckboxImageSlot::Down));
        assert!(cb.is_mouse_captured());

        // Leaving while pressed shows up image while staying captured, then releasing outside
        // must release mouse WITHOUT firing the command.
        cb.handle_event(&StringEvent::new(EVT_LEAVE));
        assert_eq!(cb.fsm_state(), STATE_DOWN);
        assert_eq!(cb.current_slot(), Some(CheckboxImageSlot::Up));
        assert!(cb.is_mouse_captured());

        cb.handle_event(&StringEvent::new(EVT_MOUSE_LEFT_UP));
        assert_eq!(cb.fsm_state(), STATE_UP);
        assert!(!cb.is_mouse_captured());
        assert_eq!(hits1.load(Ordering::SeqCst), 0);

        // Full click inside executes active command1.
        cb.handle_event(&StringEvent::new(EVT_ENTER));
        cb.handle_event(&StringEvent::new(EVT_MOUSE_LEFT_DOWN));
        cb.handle_event(&StringEvent::new(EVT_MOUSE_LEFT_UP));
        assert_eq!(cb.fsm_state(), STATE_UP_OVER);
        assert_eq!(cb.current_slot(), Some(CheckboxImageSlot::Up));
        assert!(!cb.is_mouse_captured());
        assert_eq!(hits1.load(Ordering::SeqCst), 1);
        assert_eq!(hits2.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn hide_show_and_var_bool_bank_switching() {
        let (mut cb, hits1, hits2) = make_checkbox(false);
        assert!(cb.mouse_over(10, 10));
        assert!(!cb.mouse_over(24, 24));

        cb.handle_event(&StringEvent::new(EVT_SPECIAL_HIDE));
        assert_eq!(cb.fsm_state(), STATE_HIDDEN);
        assert_eq!(cb.current_slot(), None);
        assert!(!cb.mouse_over(10, 10));

        cb.handle_event(&StringEvent::new(EVT_SPECIAL_SHOW));
        assert_eq!(cb.fsm_state(), STATE_UP);
        assert_eq!(cb.current_slot(), Some(CheckboxImageSlot::Up));
        assert!(cb.mouse_over(10, 10));

        // Flip variable and notify control.
        cb.on_var_bool_update();
        assert_eq!(cb.active_bank(), CheckboxBank::State2);
        assert_eq!(cb.get_tooltip_text(), "Disable loop");
        assert_eq!(cb.tooltip_change_count(), 1);
        assert_eq!(cb.current_image().unwrap().bitmap().id(), "up2");

        cb.handle_event(&StringEvent::new(EVT_ENTER));
        cb.handle_event(&StringEvent::new(EVT_MOUSE_LEFT_DBLCLICK));
        cb.handle_event(&StringEvent::new(EVT_MOUSE_LEFT_UP));
        assert_eq!(hits1.load(Ordering::SeqCst), 0);
        assert_eq!(hits2.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn draw_clips_against_position_and_updates_layout_notifications() {
        let (mut cb, _, _) = make_checkbox(false);
        let mut gfx = OSGraphics::new();

        // Without position, draw is a safe no-op.
        cb.draw(&mut gfx, 0, 0, 100, 100);
        assert!(gfx.operations().is_empty());

        cb.set_position(Position::new(10, 20, 24, 24));
        cb.draw(&mut gfx, 15, 25, 10, 12);
        assert_eq!(
            gfx.operations(),
            &[DrawOp {
                bitmap_id: "up1".to_string(),
                frame: 0,
                x_dest: 15,
                y_dest: 25,
                width: 10,
                height: 12,
                x_offset: 5,
                y_offset: 5,
            }]
        );

        cb.on_update_anim();
        assert_eq!(cb.layout_notifications(), &[(24, 24)]);
        assert_eq!(CheckboxCallback::DownOverUpOver.type_name(), "CmdCtrlCheckboxDownOverUpOver");
    }
}
