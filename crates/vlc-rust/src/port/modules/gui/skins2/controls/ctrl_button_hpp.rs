//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_button.hpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/skins2/controls/ctrl_button.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing)
//!
//! Defines [`CtrlButton`] — the skins2 interactive push-button control backed by
//! a finite state machine ([`Fsm`]), three animated state bitmaps (`up`, `over`,
//! `down`), command dispatch ([`CmdGeneric`]), layout/clipping rendering, and
//! bitmap/visibility observer updates.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream header guard mirror (`#ifndef CTRL_BUTTON_HPP`).
pub const CTRL_BUTTON_HPP: bool = true;

/// Custom RTTI control type returned by [`CtrlButton::get_type`] (`"button"`).
pub const CTRL_BUTTON_TYPE: &str = "button";

/// Canonical skins2 button FSM state names.
pub const STATE_UP: &str = "up";
pub const STATE_DOWN: &str = "down";
pub const STATE_UP_OVER: &str = "upOver";
pub const STATE_DOWN_OVER: &str = "downOver";
pub const STATE_HIDDEN: &str = "hidden";

/// Opaque identifier representing a skins2 `intf_thread_t *` interface context.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct SkinIntfId(pub usize);

impl SkinIntfId {
    /// Creates a new interface handle identifier from a raw numeric token.
    pub const fn new(id: usize) -> Self {
        Self(id)
    }

    /// Returns the underlying numeric token.
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

/// Axis-aligned integer rectangle matching skins2 `rect` geometry.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SkinRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl SkinRect {
    /// Constructs a rectangle at `(x, y)` with size `(width, height)`.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Computes the intersection of `self` and `other` (`rect::intersect`),
    /// returning `None` if the intersection is empty.
    pub fn intersect(&self, other: &Self) -> Option<Self> {
        if self.width <= 0 || self.height <= 0 || other.width <= 0 || other.height <= 0 {
            return None;
        }
        let x1 = self.x.max(other.x);
        let y1 = self.y.max(other.y);
        let x2 = self.x.saturating_add(self.width).min(other.x.saturating_add(other.width));
        let y2 = self.y.saturating_add(self.height).min(other.y.saturating_add(other.height));
        let w = x2.saturating_sub(x1);
        let h = y2.saturating_sub(y1);
        if w > 0 && h > 0 {
            Some(Self::new(x1, y1, w, h))
        } else {
            None
        }
    }
}

/// Control placement within a layout (`Position`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Position {
    /// Creates a new [`Position`] from left, top, width, and height coordinates.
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

    /// Returns the control width (`getWidth()`).
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Returns the control height (`getHeight()`).
    pub const fn get_height(&self) -> i32 {
        self.height
    }
}

/// Bitmap descriptor mirroring skins2 `GenericBitmap`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericBitmap {
    /// Logical bitmap identifier or resource key.
    pub id: String,
    /// Single-frame width in pixels.
    pub width: i32,
    /// Single-frame height in pixels.
    pub height: i32,
    /// Number of animation frames (`>= 1`).
    pub nb_frames: i32,
    /// Animation frame rate in frames per second.
    pub frame_rate: i32,
    /// Number of animation loops (`0` = infinite).
    pub nb_loops: i32,
    /// Optional per-pixel hit/alpha mask (`width * height` entries).
    pub hit_mask: Option<Vec<bool>>,
}

impl GenericBitmap {
    /// Creates a static single-frame opaque bitmap descriptor.
    pub fn new(id: impl Into<String>, width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(
                "bitmap dimensions must be non-negative".to_owned(),
            ));
        }
        Ok(Self {
            id: id.into(),
            width,
            height,
            nb_frames: 1,
            frame_rate: 0,
            nb_loops: 0,
            hit_mask: None,
        })
    }

    /// Creates an animated bitmap descriptor with explicit frame parameters.
    pub fn animated(
        id: impl Into<String>,
        width: i32,
        height: i32,
        nb_frames: i32,
        frame_rate: i32,
        nb_loops: i32,
    ) -> VlcResult<Self> {
        if width < 0 || height < 0 || nb_frames < 1 || frame_rate < 0 || nb_loops < 0 {
            return Err(VlcError::InvalidArg(
                "invalid animated bitmap parameters".to_owned(),
            ));
        }
        Ok(Self {
            id: id.into(),
            width,
            height,
            nb_frames,
            frame_rate,
            nb_loops,
            hit_mask: None,
        })
    }

    /// Attaches a per-pixel hit mask of length `width * height`.
    pub fn with_hit_mask(mut self, mask: Vec<bool>) -> VlcResult<Self> {
        let expected = usize::try_from(self.width)
            .ok()
            .and_then(|w| usize::try_from(self.height).ok().and_then(|h| w.checked_mul(h)))
            .ok_or_else(|| VlcError::InvalidArg("bitmap dimensions overflow".to_owned()))?;
        if mask.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "hit mask length {} does not match {}x{} ({expected})",
                mask.len(),
                self.width,
                self.height
            )));
        }
        self.hit_mask = Some(mask);
        Ok(self)
    }

    /// Tests whether `(x, y)` hits a visible pixel within this bitmap.
    pub fn hit(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return false;
        }
        match &self.hit_mask {
            None => true,
            Some(mask) => {
                let idx = (y as usize) * (self.width as usize) + (x as usize);
                mask.get(idx).copied().unwrap_or(false)
            }
        }
    }
}

/// Recorded draw operation emitted into [`OSGraphics`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DrawBlitOp {
    pub bitmap_id: String,
    pub frame: i32,
    pub x_dest: i32,
    pub y_dest: i32,
    pub width: i32,
    pub height: i32,
    pub x_offset: i32,
    pub y_offset: i32,
}

/// Off-screen graphics target mirroring skins2 `OSGraphics`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct OSGraphics {
    pub width: i32,
    pub height: i32,
    pub blits: Vec<DrawBlitOp>,
}

impl OSGraphics {
    /// Creates a new graphics surface with the given dimensions.
    pub const fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            blits: Vec::new(),
        }
    }

    /// Records a bitmap draw call into this graphics surface.
    pub fn record_blit(&mut self, op: DrawBlitOp) {
        self.blits.push(op);
    }

    /// Clears recorded draw operations.
    pub fn clear(&mut self) {
        self.blits.clear();
    }
}

/// Animated bitmap mirroring skins2 `AnimBitmap` (`src/anim_bitmap.hpp`).
#[derive(Debug, Clone)]
pub struct AnimBitmap {
    intf: Option<SkinIntfId>,
    bitmap: GenericBitmap,
    anim_running: bool,
    cur_frame: i32,
    cur_loop: i32,
    observer_count: usize,
}

impl PartialEq for AnimBitmap {
    fn eq(&self, other: &Self) -> bool {
        self.bitmap == other.bitmap
    }
}

impl Eq for AnimBitmap {}

impl AnimBitmap {
    /// Constructs an [`AnimBitmap`] wrapping a [`GenericBitmap`].
    pub fn new(intf: Option<SkinIntfId>, bitmap: GenericBitmap) -> Self {
        Self {
            intf,
            bitmap,
            anim_running: false,
            cur_frame: 0,
            cur_loop: 0,
            observer_count: 0,
        }
    }

    /// Returns the associated interface context, if any.
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.intf
    }

    /// Starts the animation (`startAnim()`), resetting frame and loop counters.
    pub fn start_anim(&mut self) {
        self.cur_frame = 0;
        self.cur_loop = 0;
        self.anim_running = true;
    }

    /// Stops the animation (`stopAnim()`).
    pub fn stop_anim(&mut self) {
        self.anim_running = false;
    }

    /// Returns whether animation playback is currently active.
    pub const fn is_anim_running(&self) -> bool {
        self.anim_running
    }

    /// Advances to the next animation frame, respecting `nb_frames` and `nb_loops`.
    /// Returns `true` if the current frame changed.
    pub fn next_frame(&mut self) -> bool {
        if !self.anim_running || self.bitmap.nb_frames <= 1 {
            return false;
        }
        let next = self.cur_frame + 1;
        if next < self.bitmap.nb_frames {
            self.cur_frame = next;
            return true;
        }
        if self.bitmap.nb_loops == 0 || self.cur_loop + 1 < self.bitmap.nb_loops {
            self.cur_loop += 1;
            self.cur_frame = 0;
            return true;
        }
        self.anim_running = false;
        false
    }

    /// Registers an observer (`addObserver`).
    pub fn add_observer(&mut self) {
        self.observer_count = self.observer_count.saturating_add(1);
    }

    /// Unregisters an observer (`delObserver`).
    pub fn del_observer(&mut self) {
        self.observer_count = self.observer_count.saturating_sub(1);
    }

    /// Returns the active observer count.
    pub const fn observer_count(&self) -> usize {
        self.observer_count
    }

    /// Draws the current frame onto `image` (`AnimBitmap::draw`).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        image: &mut OSGraphics,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
        x_offset: i32,
        y_offset: i32,
    ) {
        image.record_blit(DrawBlitOp {
            bitmap_id: self.bitmap.id.clone(),
            frame: self.cur_frame,
            x_dest,
            y_dest,
            width: w,
            height: h,
            x_offset,
            y_offset,
        });
    }

    /// Tests whether `(x, y)` hits a visible pixel (`hit()`).
    pub fn hit(&self, x: i32, y: i32) -> bool {
        self.bitmap.hit(x, y)
    }

    /// Returns the width of the current frame (`getWidth()`).
    pub const fn get_width(&self) -> i32 {
        self.bitmap.width
    }

    /// Returns the height of the current frame (`getHeight()`).
    pub const fn get_height(&self) -> i32 {
        self.bitmap.height
    }
}

/// Event abstraction mirroring skins2 `EvtGeneric`.
pub trait EvtGeneric {
    /// Returns the canonical event string (e.g., `"mouse:left:down"`, `"enter"`).
    fn get_as_string(&self) -> &str;
}

/// Simple string-backed skins2 event for dispatching into [`CtrlButton::handle_event`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SkinEvent {
    name: String,
}

impl SkinEvent {
    /// Creates an event from its skins2 string representation.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

impl EvtGeneric for SkinEvent {
    fn get_as_string(&self) -> &str {
        &self.name
    }
}

/// Generic skins2 command interface mirroring `CmdGeneric` (`commands/cmd_generic.hpp`).
pub trait CmdGeneric: Send {
    /// Executes the command (`virtual void execute() = 0`).
    fn execute(&mut self);

    /// Returns the command type string.
    fn get_type(&self) -> &str {
        ""
    }
}

/// Shared handle to a [`CmdGeneric`] command (`CmdGeneric &m_rCommand`).
pub type SharedCmdGeneric = Arc<Mutex<dyn CmdGeneric + Send>>;

/// Boolean skins2 observable variable (`VarBool`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VarBool {
    id: usize,
    value: bool,
    observer_count: usize,
}

impl VarBool {
    /// Creates a new boolean variable with an identifier and initial value.
    pub const fn new(id: usize, value: bool) -> Self {
        Self {
            id,
            value,
            observer_count: 0,
        }
    }

    /// Returns the variable identifier.
    pub const fn id(&self) -> usize {
        self.id
    }

    /// Returns the current boolean value (`get()`).
    pub const fn get(&self) -> bool {
        self.value
    }

    /// Updates the boolean value (`set()`).
    pub fn set(&mut self, value: bool) {
        self.value = value;
    }

    /// Registers an observer (`addObserver`).
    pub fn add_observer(&mut self) {
        self.observer_count = self.observer_count.saturating_add(1);
    }

    /// Unregisters an observer (`delObserver`).
    pub fn del_observer(&mut self) {
        self.observer_count = self.observer_count.saturating_sub(1);
    }

    /// Returns the active observer count.
    pub const fn observer_count(&self) -> usize {
        self.observer_count
    }
}

/// Shared handle to a [`VarBool`] (`VarBool *`).
pub type SharedVarBool = Arc<Mutex<VarBool>>;

/// Layout repaint notification emitted by [`CtrlGeneric`] (`notifyLayout`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LayoutInvalidate {
    pub width: i32,
    pub height: i32,
    pub x_offset: i32,
    pub y_offset: i32,
}

/// Layout container mirroring skins2 `GenericLayout` interactions used by controls.
#[derive(Debug, Clone)]
pub struct GenericLayout {
    pub id: String,
    active_var: SharedVarBool,
    pub mouse_captured: bool,
    pub invalidations: Vec<LayoutInvalidate>,
}

impl GenericLayout {
    /// Creates a new [`GenericLayout`] with the given identifier and active variable.
    pub fn new(id: impl Into<String>, active_var: SharedVarBool) -> Self {
        Self {
            id: id.into(),
            active_var,
            mouse_captured: false,
            invalidations: Vec::new(),
        }
    }

    /// Returns the layout's active visibility variable (`getActiveVar()`).
    pub fn get_active_var(&self) -> &SharedVarBool {
        &self.active_var
    }

    /// Records a repaint notification (`notifyLayout`).
    pub fn notify_layout(&mut self, width: i32, height: i32, x_offset: i32, y_offset: i32) {
        self.invalidations.push(LayoutInvalidate {
            width,
            height,
            x_offset,
            y_offset,
        });
    }

    /// Marks the mouse as captured by the control (`captureMouse`).
    pub fn capture_mouse(&mut self) {
        self.mouse_captured = true;
    }

    /// Releases mouse capture (`releaseMouse`).
    pub fn release_mouse(&mut self) {
        self.mouse_captured = false;
    }
}

/// Shared handle to a [`GenericLayout`] (`GenericLayout *`).
pub type SharedGenericLayout = Arc<Mutex<GenericLayout>>;

/// Finite State Machine (`FSM` from `utils/fsm.hpp`).
///
/// Maps `(current_state, trigger_event)` pairs to `(next_state, Option<Action>)`.
#[derive(Debug, Clone)]
pub struct Fsm<Action> {
    intf: Option<SkinIntfId>,
    current_state: String,
    states: BTreeSet<String>,
    transitions: BTreeMap<(String, String), (String, Option<Action>)>,
}

impl<Action: Clone> Fsm<Action> {
    /// Constructs a new empty finite state machine bound to `intf`.
    pub fn new(intf: Option<SkinIntfId>) -> Self {
        Self {
            intf,
            current_state: String::new(),
            states: BTreeSet::new(),
            transitions: BTreeMap::new(),
        }
    }

    /// Returns the associated interface context.
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.intf
    }

    /// Registers a valid state name (`addState`).
    pub fn add_state(&mut self, state: impl Into<String>) {
        self.states.insert(state.into());
    }

    /// Registers a transition `(state1, event) -> (state2, action)` (`addTransition`).
    pub fn add_transition(
        &mut self,
        state1: impl Into<String>,
        event: impl Into<String>,
        state2: impl Into<String>,
        action: Option<Action>,
    ) -> VlcResult<()> {
        let s1 = state1.into();
        let s2 = state2.into();
        if !self.states.contains(&s1) {
            return Err(VlcError::InvalidArg(format!("unknown source state '{s1}'")));
        }
        if !self.states.contains(&s2) {
            return Err(VlcError::InvalidArg(format!("unknown target state '{s2}'")));
        }
        self.transitions.insert((s1, event.into()), (s2, action));
        Ok(())
    }

    /// Returns the current state name (`getState`).
    pub fn get_state(&self) -> &str {
        &self.current_state
    }

    /// Sets the current state unconditionally if registered (`setState`).
    pub fn set_state(&mut self, state: &str) -> VlcResult<()> {
        if !self.states.contains(state) {
            return Err(VlcError::InvalidArg(format!("unknown state '{state}'")));
        }
        self.current_state = state.to_owned();
        Ok(())
    }

    /// Applies a matching transition for `event` from the current state (`handleTransition`),
    /// returning the associated callback action if one was registered.
    pub fn handle_transition(&mut self, event: &str) -> Option<Action> {
        let key = (self.current_state.clone(), event.to_owned());
        if let Some((next_state, action)) = self.transitions.get(&key) {
            self.current_state = next_state.clone();
            action.clone()
        } else {
            None
        }
    }
}

/// Callback identifiers generated by `DEFINE_CALLBACK(CtrlButton, ...)` in
/// `ctrl_button.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ButtonCallback {
    /// `DEFINE_CALLBACK(CtrlButton, UpOverDownOver)`
    UpOverDownOver,
    /// `DEFINE_CALLBACK(CtrlButton, DownOverUpOver)`
    DownOverUpOver,
    /// `DEFINE_CALLBACK(CtrlButton, DownOverDown)`
    DownOverDown,
    /// `DEFINE_CALLBACK(CtrlButton, DownDownOver)`
    DownDownOver,
    /// `DEFINE_CALLBACK(CtrlButton, UpOverUp)`
    UpOverUp,
    /// `DEFINE_CALLBACK(CtrlButton, UpUpOver)`
    UpUpOver,
    /// `DEFINE_CALLBACK(CtrlButton, DownUp)`
    DownUp,
    /// `DEFINE_CALLBACK(CtrlButton, UpHidden)`
    UpHidden,
    /// `DEFINE_CALLBACK(CtrlButton, HiddenUp)`
    HiddenUp,
}

impl ButtonCallback {
    /// Returns the upstream `DEFINE_CALLBACK` command class type name.
    pub const fn callback_type_name(self) -> &'static str {
        match self {
            Self::UpOverDownOver => "CmdCtrlButtonUpOverDownOver",
            Self::DownOverUpOver => "CmdCtrlButtonDownOverUpOver",
            Self::DownOverDown => "CmdCtrlButtonDownOverDown",
            Self::DownDownOver => "CmdCtrlButtonDownDownOver",
            Self::UpOverUp => "CmdCtrlButtonUpOverUp",
            Self::UpUpOver => "CmdCtrlButtonUpUpOver",
            Self::DownUp => "CmdCtrlButtonDownUp",
            Self::UpHidden => "CmdCtrlButtonUpHidden",
            Self::HiddenUp => "CmdCtrlButtonHiddenUp",
        }
    }
}

/// Identifies which of the three button state bitmaps is currently active (`m_pImg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ButtonImageSlot {
    Up,
    Over,
    Down,
}

/// Base control interface mirroring `CtrlGeneric` (`controls/ctrl_generic.hpp`).
pub trait CtrlGeneric {
    /// Handles an incoming UI event (`handleEvent`).
    fn handle_event(&mut self, event: &dyn EvtGeneric);

    /// Checks whether coordinates `(x, y)` lie over the visible control (`mouseOver`).
    fn mouse_over(&self, x: i32, y: i32) -> bool;

    /// Draws the control onto `image` clipped to `(x_dest, y_dest, w, h)` (`draw`).
    fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32);

    /// Binds the control to a layout and position (`setLayout`).
    fn set_layout(&mut self, layout: SharedGenericLayout, position: Position);

    /// Detaches the control from its layout (`unsetLayout`).
    fn unset_layout(&mut self);

    /// Returns the position in the layout, if bound (`getPosition`).
    fn get_position(&self) -> Option<&Position>;

    /// Returns the tooltip string (`getTooltipText`).
    fn get_tooltip_text(&self) -> &str;

    /// Returns the help string (`getHelpText`).
    fn get_help_text(&self) -> &str;

    /// Returns whether the control is currently visible (`isVisible`).
    fn is_visible(&self) -> bool;

    /// Returns the custom RTTI control type name (`getType`).
    fn get_type(&self) -> &str;
}

/// Interactive button control with 3 visual states (`up`, `over`, `down`) and
/// a 5-state FSM (`up`, `down`, `upOver`, `downOver`, `hidden`).
///
/// Mirrors `CtrlButton` in `modules/gui/skins2/controls/ctrl_button.hpp`.
pub struct CtrlButton {
    /// Interface context (`SkinObject::getIntf()`).
    intf: Option<SkinIntfId>,
    /// Finite state machine of the control (`FSM m_fsm`).
    fsm: Fsm<ButtonCallback>,
    /// Command triggered when the button is clicked (`CmdGeneric &m_rCommand`).
    command: SharedCmdGeneric,
    /// Tooltip text (`const UString m_tooltip`).
    tooltip: String,
    /// Help text (`CtrlGeneric::m_help`).
    help: String,
    /// Optional visibility variable (`VarBool *m_pVisible`).
    visible: Option<SharedVarBool>,
    /// Associated layout (`GenericLayout *m_pLayout`).
    layout: Option<SharedGenericLayout>,
    /// Position in the associated layout (`Position *m_pPosition`).
    position: Option<Position>,
    /// Image displayed in normal ("up") state (`AnimBitmap m_imgUp`).
    img_up: AnimBitmap,
    /// Image displayed in hover ("over") state (`AnimBitmap m_imgOver`).
    img_over: AnimBitmap,
    /// Image displayed in pressed ("down") state (`AnimBitmap m_imgDown`).
    img_down: AnimBitmap,
    /// Active image slot (`AnimBitmap *m_pImg`), `None` when hidden.
    current_img: Option<ButtonImageSlot>,
}

impl fmt::Debug for CtrlButton {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CtrlButton")
            .field("intf", &self.intf)
            .field("state", &self.fsm.get_state())
            .field("tooltip", &self.tooltip)
            .field("help", &self.help)
            .field("position", &self.position)
            .field("current_img", &self.current_img)
            .finish()
    }
}

impl CtrlButton {
    /// Creates a button with 3 images (`CtrlButton(...)`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        intf: Option<SkinIntfId>,
        bmp_up: GenericBitmap,
        bmp_over: GenericBitmap,
        bmp_down: GenericBitmap,
        command: SharedCmdGeneric,
        tooltip: impl Into<String>,
        help: impl Into<String>,
        visible: Option<SharedVarBool>,
    ) -> Self {
        let mut fsm = Fsm::new(intf);
        fsm.add_state(STATE_UP);
        fsm.add_state(STATE_DOWN);
        fsm.add_state(STATE_UP_OVER);
        fsm.add_state(STATE_DOWN_OVER);
        fsm.add_state(STATE_HIDDEN);

        // Transitions matching CtrlButton::CtrlButton in ctrl_button.cpp.
        let transitions = [
            (STATE_UP_OVER, "mouse:left:down", STATE_DOWN_OVER, ButtonCallback::UpOverDownOver),
            (STATE_UP_OVER, "mouse:left:dblclick", STATE_DOWN_OVER, ButtonCallback::UpOverDownOver),
            (STATE_DOWN_OVER, "mouse:left:up", STATE_UP_OVER, ButtonCallback::DownOverUpOver),
            (STATE_DOWN_OVER, "leave", STATE_DOWN, ButtonCallback::DownOverDown),
            (STATE_DOWN, "enter", STATE_DOWN_OVER, ButtonCallback::DownDownOver),
            (STATE_UP_OVER, "leave", STATE_UP, ButtonCallback::UpOverUp),
            (STATE_UP, "enter", STATE_UP_OVER, ButtonCallback::UpUpOver),
            (STATE_DOWN, "mouse:left:up", STATE_UP, ButtonCallback::DownUp),
            (STATE_UP, "special:hide", STATE_HIDDEN, ButtonCallback::UpHidden),
            (STATE_DOWN, "special:hide", STATE_HIDDEN, ButtonCallback::UpHidden),
            (STATE_UP_OVER, "special:hide", STATE_HIDDEN, ButtonCallback::UpHidden),
            (STATE_DOWN_OVER, "special:hide", STATE_HIDDEN, ButtonCallback::UpHidden),
            (STATE_HIDDEN, "special:show", STATE_UP, ButtonCallback::HiddenUp),
        ];
        for (from, ev, to, cb) in transitions {
            let _ = fsm.add_transition(from, ev, to, Some(cb));
        }
        let _ = fsm.set_state(STATE_UP);

        if let Some(ref vis) = visible
            && let Ok(mut guard) = vis.lock()
        {
            guard.add_observer();
        }

        let mut button = Self {
            intf,
            fsm,
            command,
            tooltip: tooltip.into(),
            help: help.into(),
            visible,
            layout: None,
            position: None,
            img_up: AnimBitmap::new(intf, bmp_up),
            img_over: AnimBitmap::new(intf, bmp_over),
            img_down: AnimBitmap::new(intf, bmp_down),
            current_img: None,
        };
        button.set_image(Some(ButtonImageSlot::Up));
        button
    }

    /// Returns the associated interface context (`getIntf()`).
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.intf
    }

    /// Returns the current FSM state string (`m_fsm.getState()`).
    pub fn state(&self) -> &str {
        self.fsm.get_state()
    }

    /// Returns the currently active image slot, if not hidden.
    pub const fn current_image_slot(&self) -> Option<ButtonImageSlot> {
        self.current_img
    }

    /// Returns a reference to the currently active [`AnimBitmap`], if any.
    pub fn current_image(&self) -> Option<&AnimBitmap> {
        self.current_img.map(|slot| self.slot_image(slot))
    }

    /// Returns immutable access to the three state bitmaps (`up`, `over`, `down`).
    pub const fn state_images(&self) -> (&AnimBitmap, &AnimBitmap, &AnimBitmap) {
        (&self.img_up, &self.img_over, &self.img_down)
    }

    /// Sets the position and associated layout of the control (`setLayout`).
    pub fn set_layout(&mut self, layout: SharedGenericLayout, position: Position) {
        if self.layout.is_some() {
            self.unset_layout();
        }
        if let Ok(layout_guard) = layout.lock()
            && let Ok(mut active_guard) = layout_guard.get_active_var().lock()
        {
            active_guard.add_observer();
        }
        self.layout = Some(layout);
        self.position = Some(position);
    }

    /// Detaches the control from its layout (`unsetLayout`).
    pub fn unset_layout(&mut self) {
        if let Some(layout) = self.layout.take()
            && let Ok(layout_guard) = layout.lock()
            && let Ok(mut active_guard) = layout_guard.get_active_var().lock()
        {
            active_guard.del_observer();
        }
        self.position = None;
    }

    /// Returns the position of the control in the layout, if any (`getPosition`).
    pub const fn get_position(&self) -> Option<&Position> {
        self.position.as_ref()
    }

    /// Handles a skins2 event (`handleEvent`).
    pub fn handle_event(&mut self, event: &dyn EvtGeneric) {
        self.handle_event_str(event.get_as_string());
    }

    /// Handles an event identified by its skins2 string representation.
    pub fn handle_event_str(&mut self, event: &str) {
        if let Some(cb) = self.fsm.handle_transition(event) {
            self.execute_callback(cb);
        }
    }

    /// Checks whether coordinates `(x, y)` are inside the control (`mouseOver`).
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        self.current_image().is_some_and(|img| img.hit(x, y))
    }

    /// Draws the control on `image` within clip rectangle `(x_dest, y_dest, w, h)` (`draw`).
    pub fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        let Some(pos) = self.position else {
            return;
        };
        let Some(slot) = self.current_img else {
            return;
        };

        let region = SkinRect::new(pos.get_left(), pos.get_top(), pos.get_width(), pos.get_height());
        let clip = SkinRect::new(x_dest, y_dest, w, h);
        if let Some(inter) = region.intersect(&clip) {
            let x_offset = inter.x.saturating_sub(pos.get_left());
            let y_offset = inter.y.saturating_sub(pos.get_top());
            self.slot_image(slot).draw(
                image,
                inter.x,
                inter.y,
                inter.width,
                inter.height,
                x_offset,
                y_offset,
            );
        }
    }

    /// Returns the tooltip text (`getTooltipText`).
    pub fn get_tooltip_text(&self) -> &str {
        &self.tooltip
    }

    /// Returns the help text (`getHelpText`).
    pub fn get_help_text(&self) -> &str {
        &self.help
    }

    /// Returns `true` if the control is visible (`isVisible`).
    pub fn is_visible(&self) -> bool {
        match &self.visible {
            None => true,
            Some(vis) => vis.lock().map(|g| g.get()).unwrap_or(false),
        }
    }

    /// Returns the custom RTTI type of control (`getType() -> "button"`).
    pub fn get_type(&self) -> &str {
        CTRL_BUTTON_TYPE
    }

    /// Notifies the control that its observed animated bitmap changed
    /// (`onUpdate(Subject<AnimBitmap>&, void*)`).
    pub fn on_update_anim_bitmap(&mut self) {
        if let Some(img) = self.current_image() {
            let w = img.get_width();
            let h = img.get_height();
            self.notify_layout(w, h, 0, 0);
        }
    }

    /// Notifies the control that an observed boolean variable changed
    /// (`onUpdate(Subject<VarBool>&, void*)`).
    pub fn on_update_var_bool(&mut self, var_id: usize) {
        let is_visible_var = self
            .visible
            .as_ref()
            .and_then(|v| v.lock().ok().map(|g| g.id() == var_id))
            .unwrap_or(false);

        let is_layout_active_var = self
            .layout
            .as_ref()
            .and_then(|l| {
                l.lock()
                    .ok()
                    .and_then(|lg| lg.get_active_var().lock().ok().map(|ag| ag.id() == var_id))
            })
            .unwrap_or(false);

        if is_visible_var || is_layout_active_var {
            if let Some(slot) = self.current_img {
                let img = self.slot_image_mut(slot);
                img.stop_anim();
                img.start_anim();
            }
            if is_visible_var && let Some(img) = self.current_image() {
                let w = img.get_width();
                let h = img.get_height();
                self.notify_layout(w, h, 0, 0);
            }
        }
    }

    fn slot_image(&self, slot: ButtonImageSlot) -> &AnimBitmap {
        match slot {
            ButtonImageSlot::Up => &self.img_up,
            ButtonImageSlot::Over => &self.img_over,
            ButtonImageSlot::Down => &self.img_down,
        }
    }

    fn slot_image_mut(&mut self, slot: ButtonImageSlot) -> &mut AnimBitmap {
        match slot {
            ButtonImageSlot::Up => &mut self.img_up,
            ButtonImageSlot::Over => &mut self.img_over,
            ButtonImageSlot::Down => &mut self.img_down,
        }
    }

    /// Changes the active image slot (`CtrlButton::setImage`).
    fn set_image(&mut self, next_slot: Option<ButtonImageSlot>) {
        if next_slot == self.current_img {
            return;
        }
        if let (Some(old_slot), Some(new_slot)) = (self.current_img, next_slot)
            && self.slot_image(old_slot) == self.slot_image(new_slot)
        {
            return;
        }

        let old_slot = self.current_img;
        self.current_img = next_slot;

        let old_dims = old_slot.map(|slot| {
            let old_img = self.slot_image_mut(slot);
            old_img.stop_anim();
            old_img.del_observer();
            (old_img.get_width(), old_img.get_height())
        });

        let new_dims = next_slot.map(|slot| {
            let new_img = self.slot_image_mut(slot);
            new_img.start_anim();
            new_img.add_observer();
            (new_img.get_width(), new_img.get_height())
        });

        self.notify_layout_max_size(old_dims, new_dims);
    }

    fn notify_layout(&self, width: i32, height: i32, x_offset: i32, y_offset: i32) {
        if let Some(ref layout) = self.layout
            && let Ok(mut guard) = layout.lock()
        {
            guard.notify_layout(width, height, x_offset, y_offset);
        }
    }

    fn notify_layout_max_size(
        &self,
        dims1: Option<(i32, i32)>,
        dims2: Option<(i32, i32)>,
    ) {
        let width = match (dims1, dims2) {
            (Some((w1, _)), Some((w2, _))) => w1.max(w2),
            (Some((w1, _)), None) => w1,
            (None, Some((w2, _))) => w2,
            (None, None) => -1,
        };
        let height = match (dims1, dims2) {
            (Some((_, h1)), Some((_, h2))) => h1.max(h2),
            (Some((_, h1)), None) => h1,
            (None, Some((_, h2))) => h2,
            (None, None) => -1,
        };
        self.notify_layout(width, height, 0, 0);
    }

    fn capture_mouse(&self) {
        if let Some(ref layout) = self.layout
            && let Ok(mut guard) = layout.lock()
        {
            guard.capture_mouse();
        }
    }

    fn release_mouse(&self) {
        if let Some(ref layout) = self.layout
            && let Ok(mut guard) = layout.lock()
        {
            guard.release_mouse();
        }
    }

    fn execute_callback(&mut self, callback: ButtonCallback) {
        match callback {
            ButtonCallback::UpOverDownOver => {
                self.capture_mouse();
                self.set_image(Some(ButtonImageSlot::Down));
            }
            ButtonCallback::DownOverUpOver => {
                self.release_mouse();
                self.set_image(Some(ButtonImageSlot::Up));
                if let Ok(mut cmd) = self.command.lock() {
                    cmd.execute();
                }
            }
            ButtonCallback::DownOverDown => {
                self.set_image(Some(ButtonImageSlot::Up));
            }
            ButtonCallback::DownDownOver => {
                self.set_image(Some(ButtonImageSlot::Down));
            }
            ButtonCallback::UpOverUp => {
                self.set_image(Some(ButtonImageSlot::Up));
            }
            ButtonCallback::UpUpOver => {
                self.set_image(Some(ButtonImageSlot::Over));
            }
            ButtonCallback::DownUp => {
                self.release_mouse();
            }
            ButtonCallback::UpHidden => {
                self.set_image(None);
            }
            ButtonCallback::HiddenUp => {
                self.set_image(Some(ButtonImageSlot::Up));
            }
        }
    }
}

impl Drop for CtrlButton {
    fn drop(&mut self) {
        if let Some(slot) = self.current_img {
            let img = self.slot_image_mut(slot);
            img.stop_anim();
            img.del_observer();
        }
        if let Some(vis) = self.visible.take()
            && let Ok(mut guard) = vis.lock()
        {
            guard.del_observer();
        }
        self.unset_layout();
    }
}

impl CtrlGeneric for CtrlButton {
    fn handle_event(&mut self, event: &dyn EvtGeneric) {
        CtrlButton::handle_event(self, event);
    }

    fn mouse_over(&self, x: i32, y: i32) -> bool {
        CtrlButton::mouse_over(self, x, y)
    }

    fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        CtrlButton::draw(self, image, x_dest, y_dest, w, h);
    }

    fn set_layout(&mut self, layout: SharedGenericLayout, position: Position) {
        CtrlButton::set_layout(self, layout, position);
    }

    fn unset_layout(&mut self) {
        CtrlButton::unset_layout(self);
    }

    fn get_position(&self) -> Option<&Position> {
        CtrlButton::get_position(self)
    }

    fn get_tooltip_text(&self) -> &str {
        CtrlButton::get_tooltip_text(self)
    }

    fn get_help_text(&self) -> &str {
        CtrlButton::get_help_text(self)
    }

    fn is_visible(&self) -> bool {
        CtrlButton::is_visible(self)
    }

    fn get_type(&self) -> &str {
        CtrlButton::get_type(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingCommand {
        executions: Arc<AtomicUsize>,
    }

    impl CmdGeneric for CountingCommand {
        fn execute(&mut self) {
            self.executions.fetch_add(1, Ordering::SeqCst);
        }

        fn get_type(&self) -> &str {
            "test_click"
        }
    }

    fn make_button(
        executions: Arc<AtomicUsize>,
        visible: Option<SharedVarBool>,
    ) -> CtrlButton {
        let bmp_up = GenericBitmap::new("btn_up", 20, 10).unwrap();
        let bmp_over = GenericBitmap::new("btn_over", 20, 10).unwrap();
        let bmp_down = GenericBitmap::new("btn_down", 24, 12).unwrap();
        let cmd: SharedCmdGeneric = Arc::new(Mutex::new(CountingCommand { executions }));
        CtrlButton::new(
            Some(SkinIntfId::new(1)),
            bmp_up,
            bmp_over,
            bmp_down,
            cmd,
            "Play / Pause",
            "Toggle playback",
            visible,
        )
    }

    #[test]
    fn initial_state_metadata_and_observer_setup() {
        assert!(CTRL_BUTTON_HPP);
        assert_eq!(ButtonCallback::UpOverDownOver.callback_type_name(), "CmdCtrlButtonUpOverDownOver");
        assert_eq!(ButtonCallback::HiddenUp.callback_type_name(), "CmdCtrlButtonHiddenUp");

        let hits = Arc::new(AtomicUsize::new(0));
        let vis = Arc::new(Mutex::new(VarBool::new(10, true)));
        let btn = make_button(hits, Some(vis.clone()));

        assert_eq!(btn.get_type(), "button");
        assert_eq!(CtrlGeneric::get_type(&btn), "button");
        assert_eq!(btn.get_tooltip_text(), "Play / Pause");
        assert_eq!(btn.get_help_text(), "Toggle playback");
        assert!(btn.is_visible());
        assert_eq!(btn.state(), STATE_UP);
        assert_eq!(btn.current_image_slot(), Some(ButtonImageSlot::Up));
        assert_eq!(vis.lock().unwrap().observer_count(), 1);

        let (up, over, down) = btn.state_images();
        assert!(up.is_anim_running());
        assert_eq!(up.observer_count(), 1);
        assert!(!over.is_anim_running());
        assert!(!down.is_anim_running());

        drop(btn);
        assert_eq!(vis.lock().unwrap().observer_count(), 0);
    }

    #[test]
    fn fsm_transitions_click_hover_and_command_execution() {
        let hits = Arc::new(AtomicUsize::new(0));
        let active_var = Arc::new(Mutex::new(VarBool::new(20, true)));
        let layout = Arc::new(Mutex::new(GenericLayout::new("main_layout", active_var)));

        let mut btn = make_button(hits.clone(), None);
        btn.set_layout(layout.clone(), Position::new(10, 20, 20, 10));

        // Hover -> press -> release inside button triggers command once.
        btn.handle_event(&SkinEvent::new("enter"));
        assert_eq!(btn.state(), STATE_UP_OVER);
        assert_eq!(btn.current_image_slot(), Some(ButtonImageSlot::Over));

        btn.handle_event(&SkinEvent::new("mouse:left:down"));
        assert_eq!(btn.state(), STATE_DOWN_OVER);
        assert_eq!(btn.current_image_slot(), Some(ButtonImageSlot::Down));
        assert!(layout.lock().unwrap().mouse_captured);

        btn.handle_event(&SkinEvent::new("mouse:left:up"));
        assert_eq!(btn.state(), STATE_UP_OVER);
        assert_eq!(btn.current_image_slot(), Some(ButtonImageSlot::Up));
        assert!(!layout.lock().unwrap().mouse_captured);
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        // Press, leave, and release outside cancels click without firing command.
        btn.handle_event(&SkinEvent::new("mouse:left:dblclick"));
        assert_eq!(btn.state(), STATE_DOWN_OVER);
        btn.handle_event(&SkinEvent::new("leave"));
        assert_eq!(btn.state(), STATE_DOWN);
        assert_eq!(btn.current_image_slot(), Some(ButtonImageSlot::Up));

        btn.handle_event(&SkinEvent::new("enter"));
        assert_eq!(btn.state(), STATE_DOWN_OVER);
        assert_eq!(btn.current_image_slot(), Some(ButtonImageSlot::Down));

        btn.handle_event(&SkinEvent::new("leave"));
        btn.handle_event(&SkinEvent::new("mouse:left:up"));
        assert_eq!(btn.state(), STATE_UP);
        assert!(!layout.lock().unwrap().mouse_captured);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn hide_show_transitions_and_alpha_hit_testing() {
        let mut mask = vec![false; 4];
        mask[3] = true; // only (1, 1) in 2x2 bitmap is opaque
        let bmp_up = GenericBitmap::new("up", 2, 2)
            .unwrap()
            .with_hit_mask(mask)
            .unwrap();
        let bmp_over = GenericBitmap::new("over", 2, 2).unwrap();
        let bmp_down = GenericBitmap::new("down", 2, 2).unwrap();
        let cmd: SharedCmdGeneric = Arc::new(Mutex::new(CountingCommand {
            executions: Arc::new(AtomicUsize::new(0)),
        }));
        let mut btn = CtrlButton::new(None, bmp_up, bmp_over, bmp_down, cmd, "", "", None);

        assert!(!btn.mouse_over(0, 0));
        assert!(btn.mouse_over(1, 1));
        assert!(!btn.mouse_over(2, 1));

        btn.handle_event_str("special:hide");
        assert_eq!(btn.state(), STATE_HIDDEN);
        assert_eq!(btn.current_image_slot(), None);
        assert!(!btn.mouse_over(1, 1));

        btn.handle_event_str("special:show");
        assert_eq!(btn.state(), STATE_UP);
        assert_eq!(btn.current_image_slot(), Some(ButtonImageSlot::Up));
        assert!(btn.mouse_over(1, 1));
    }

    #[test]
    fn layout_draw_clipping_and_observer_updates() {
        let hits = Arc::new(AtomicUsize::new(0));
        let vis = Arc::new(Mutex::new(VarBool::new(100, true)));
        let active = Arc::new(Mutex::new(VarBool::new(101, true)));
        let layout = Arc::new(Mutex::new(GenericLayout::new("compact", active.clone())));

        let mut btn = make_button(hits, Some(vis));
        btn.set_layout(layout.clone(), Position::new(10, 20, 20, 10));
        assert_eq!(active.lock().unwrap().observer_count(), 1);

        let mut gfx = OSGraphics::new(100, 100);
        // Clip intersects [10..30, 20..30] on [15..25, 22..28] => 10x6 at offset (5, 2).
        btn.draw(&mut gfx, 15, 22, 10, 6);
        assert_eq!(gfx.blits.len(), 1);
        assert_eq!(
            gfx.blits[0],
            DrawBlitOp {
                bitmap_id: "btn_up".to_owned(),
                frame: 0,
                x_dest: 15,
                y_dest: 22,
                width: 10,
                height: 6,
                x_offset: 5,
                y_offset: 2,
            }
        );

        // Non-overlapping clip emits nothing.
        btn.draw(&mut gfx, 50, 50, 10, 10);
        assert_eq!(gfx.blits.len(), 1);

        // Observer updates notify layout and restart animation cleanly.
        let before = layout.lock().unwrap().invalidations.len();
        btn.on_update_anim_bitmap();
        btn.on_update_var_bool(100);
        let layout_guard = layout.lock().unwrap();
        assert_eq!(layout_guard.invalidations.len(), before + 2);
        assert_eq!(
            layout_guard.invalidations.last().copied(),
            Some(LayoutInvalidate {
                width: 20,
                height: 10,
                x_offset: 0,
                y_offset: 0,
            })
        );
        drop(layout_guard);

        btn.unset_layout();
        assert!(btn.get_position().is_none());
        assert_eq!(active.lock().unwrap().observer_count(), 0);
    }
}
