//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_radialslider.hpp`
//! (including companion behavioral contracts from `ctrl_radialslider.cpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/controls/ctrl_radialslider.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per VideoLAN VLC media player)

use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::PI;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Custom RTTI control type string returned by `CtrlRadialSlider::getType()`.
pub const CTRL_RADIALSLIDER_TYPE: &str = "radial_slider";

/// FSM state name when the mouse button is released (`"up"`).
pub const FSM_STATE_UP: &str = "up";

/// FSM state name when the mouse button is pressed/dragging (`"down"`).
pub const FSM_STATE_DOWN: &str = "down";

/// Event string triggering transition from `"up"` to `"down"`.
pub const EVT_MOUSE_LEFT_DOWN: &str = "mouse:left:down";

/// Event string triggering transition from `"down"` to `"up"`.
pub const EVT_MOUSE_LEFT_UP: &str = "mouse:left:up";

/// Event string triggering cursor update while in `"down"` state.
pub const EVT_MOUSE_MOTION: &str = "motion";

static NEXT_OBSERVER_ID: AtomicU64 = AtomicU64::new(1);

fn next_observer_id() -> u64 {
    NEXT_OBSERVER_ID.fetch_add(1, Ordering::Relaxed)
}

/// Opaque interface handle token mirroring `intf_thread_t *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct SkinIntfId(pub usize);

impl SkinIntfId {
    /// Create a new interface handle identifier.
    pub const fn new(id: usize) -> Self {
        Self(id)
    }

    /// Return the raw numeric identifier.
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

/// UTF-8 string wrapper mirroring `UString`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Hash)]
pub struct UString(pub String);

impl UString {
    /// Construct a `UString` from any string-like value.
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// Borrow the underlying UTF-8 string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for UString {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for UString {
    fn from(value: String) -> Self {
        Self(value)
    }
}

/// Axis-aligned rectangle mirroring `rect` used by `CtrlRadialSlider::draw`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SkinsRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl SkinsRect {
    /// Construct a rectangle at `(x, y)` with `(width, height)`.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Compute the intersection of `a` and `b` (`rect::intersect`), returning `None` if empty.
    pub fn intersect(a: Self, b: Self) -> Option<Self> {
        if a.width <= 0 || a.height <= 0 || b.width <= 0 || b.height <= 0 {
            return None;
        }
        let x1 = a.x.max(b.x);
        let y1 = a.y.max(b.y);
        let x2 = a.x.saturating_add(a.width).min(b.x.saturating_add(b.width));
        let y2 = a
            .y
            .saturating_add(a.height)
            .min(b.y.saturating_add(b.height));
        let w = x2 - x1;
        let h = y2 - y1;
        if w > 0 && h > 0 {
            Some(Self {
                x: x1,
                y: y1,
                width: w,
                height: h,
            })
        } else {
            None
        }
    }
}

/// Control bounding position within a layout mirroring `Position`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Position {
    /// Construct a `Position` from bounding edges.
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Left edge relative to the layout (`getLeft`).
    pub const fn get_left(&self) -> i32 {
        self.left
    }

    /// Top edge relative to the layout (`getTop`).
    pub const fn get_top(&self) -> i32 {
        self.top
    }

    /// Width of the positioned rectangle.
    pub const fn width(&self) -> i32 {
        self.right - self.left
    }

    /// Height of the positioned rectangle.
    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Observer callback trait mirroring `Observer<S, ARG = void>`.
pub trait Observer<S> {
    /// Called when an observed subject changes (`onUpdate`).
    fn on_update(&mut self, subject: &S);
}

#[derive(Debug)]
struct VarBoolInner {
    id: u64,
    value: bool,
    observers: Vec<u64>,
}

/// Observable boolean variable mirroring `VarBool` (`pVisible`).
#[derive(Debug, Clone)]
pub struct VarBool {
    inner: Arc<Mutex<VarBoolInner>>,
}

impl VarBool {
    /// Create a new `VarBool` with initial state `initial`.
    pub fn new(initial: bool) -> Self {
        Self {
            inner: Arc::new(Mutex::new(VarBoolInner {
                id: next_observer_id(),
                value: initial,
                observers: Vec::new(),
            })),
        }
    }

    /// Unique subject identifier.
    pub fn id(&self) -> u64 {
        match self.inner.lock() {
            Ok(g) => g.id,
            Err(p) => p.into_inner().id,
        }
    }

    /// Read the current boolean value.
    pub fn get(&self) -> bool {
        match self.inner.lock() {
            Ok(g) => g.value,
            Err(p) => p.into_inner().value,
        }
    }

    /// Set the boolean value.
    pub fn set(&self, value: bool) {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        g.value = value;
    }

    /// Register an observer identifier.
    pub fn add_observer(&self, observer_id: u64) {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if !g.observers.contains(&observer_id) {
            g.observers.push(observer_id);
        }
    }

    /// Unregister an observer identifier.
    pub fn del_observer(&self, observer_id: u64) {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        g.observers.retain(|&id| id != observer_id);
    }
}

#[derive(Debug)]
struct VarPercentInner {
    id: u64,
    value: f32,
    observers: Vec<u64>,
}

/// Observable normalized percentage variable (`[0.0, 1.0]`) mirroring `VarPercent`.
#[derive(Debug, Clone)]
pub struct VarPercent {
    inner: Arc<Mutex<VarPercentInner>>,
}

impl VarPercent {
    /// Create a new `VarPercent` clamped to `[0.0, 1.0]`.
    pub fn new(initial: f32) -> Self {
        Self {
            inner: Arc::new(Mutex::new(VarPercentInner {
                id: next_observer_id(),
                value: clamp_percent(initial),
                observers: Vec::new(),
            })),
        }
    }

    /// Unique subject identifier (`&rVariable == &m_rVariable`).
    pub fn id(&self) -> u64 {
        match self.inner.lock() {
            Ok(g) => g.id,
            Err(p) => p.into_inner().id,
        }
    }

    /// Read the current percentage in `[0.0, 1.0]` (`VarPercent::get`).
    pub fn get(&self) -> f32 {
        match self.inner.lock() {
            Ok(g) => g.value,
            Err(p) => p.into_inner().value,
        }
    }

    /// Set the percentage, clamped to `[0.0, 1.0]` (`VarPercent::set`).
    pub fn set(&self, value: f32) {
        let clamped = clamp_percent(value);
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        g.value = clamped;
    }

    /// Register an observer identifier (`Subject::addObserver`).
    pub fn add_observer(&self, observer_id: u64) {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if !g.observers.contains(&observer_id) {
            g.observers.push(observer_id);
        }
    }

    /// Unregister an observer identifier (`Subject::delObserver`).
    pub fn del_observer(&self, observer_id: u64) {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        g.observers.retain(|&id| id != observer_id);
    }

    /// Number of currently attached observers.
    pub fn observer_count(&self) -> usize {
        match self.inner.lock() {
            Ok(g) => g.observers.len(),
            Err(p) => p.into_inner().observers.len(),
        }
    }
}

impl PartialEq for VarPercent {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl Eq for VarPercent {}

fn clamp_percent(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// Recorded blit call on an [`OSGraphics`] surface (`OSGraphics::drawGraphics`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GraphicsBlit {
    pub x_src: i32,
    pub y_src: i32,
    pub x_dest: i32,
    pub y_dest: i32,
    pub width: i32,
    pub height: i32,
}

/// Offscreen graphics surface mirroring `OSGraphics`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OSGraphics {
    pub width: i32,
    pub height: i32,
    /// Optional per-pixel hit mask (row-major `width * height`, `true` = opaque/hittable).
    pub hit_mask: Option<Vec<bool>>,
    /// Blit operations recorded when this surface acts as a draw destination.
    pub blits: Vec<GraphicsBlit>,
}

impl OSGraphics {
    /// Create a graphics surface of `(width, height)` with a rectangular hit area.
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width: width.max(0),
            height: height.max(0),
            hit_mask: None,
            blits: Vec::new(),
        }
    }

    /// Create a graphics surface with an explicit row-major hit mask.
    pub fn with_hit_mask(width: i32, height: i32, mask: Vec<bool>) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "graphics dimensions must be non-negative, got {width}x{height}"
            )));
        }
        let expected = (width as usize).saturating_mul(height as usize);
        if mask.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "hit mask length {} does not match {}x{} ({expected})",
                mask.len(),
                width,
                height
            )));
        }
        Ok(Self {
            width,
            height,
            hit_mask: Some(mask),
            blits: Vec::new(),
        })
    }

    /// Check whether `(x, y)` hits a non-transparent pixel on this surface (`OSGraphics::hit`).
    pub fn hit(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return false;
        }
        match &self.hit_mask {
            Some(mask) => {
                let idx = (y as usize) * (self.width as usize) + (x as usize);
                mask.get(idx).copied().unwrap_or(false)
            }
            None => true,
        }
    }

    /// Blit a region from `src` onto `self` (`OSGraphics::drawGraphics`).
    pub fn draw_graphics(
        &mut self,
        src: &OSGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        let _ = src;
        if width <= 0 || height <= 0 {
            return;
        }
        self.blits.push(GraphicsBlit {
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
        });
    }
}

/// Bitmap image sequence descriptor mirroring `GenericBitmap` passed to `CtrlRadialSlider`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericBitmap {
    graphics: OSGraphics,
}

impl GenericBitmap {
    /// Create a bitmap sequence wrapping an [`OSGraphics`] sprite strip.
    pub fn new(width: i32, height: i32) -> VlcResult<Self> {
        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "bitmap dimensions must be positive, got {width}x{height}"
            )));
        }
        Ok(Self {
            graphics: OSGraphics::new(width, height),
        })
    }

    /// Construct from an existing [`OSGraphics`] surface.
    pub fn from_graphics(graphics: OSGraphics) -> VlcResult<Self> {
        if graphics.width <= 0 || graphics.height <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "bitmap dimensions must be positive, got {}x{}",
                graphics.width, graphics.height
            )));
        }
        Ok(Self { graphics })
    }

    /// Width of the bitmap (`GenericBitmap::getWidth`).
    pub const fn get_width(&self) -> i32 {
        self.graphics.width
    }

    /// Total height of the stacked image strip (`GenericBitmap::getHeight`).
    pub const fn get_height(&self) -> i32 {
        self.graphics.height
    }

    /// Return the underlying graphics sequence (`GenericBitmap::getGraphics`).
    pub const fn get_graphics(&self) -> &OSGraphics {
        &self.graphics
    }
}

/// Event abstraction mirroring `EvtGeneric` / `EvtMouse` used by `CtrlRadialSlider`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvtGeneric {
    /// String event representation returned by `EvtGeneric::getAsString()`.
    pub event_name: String,
    /// Mouse X coordinate relative to the layout (`EvtMouse::getXPos()`), if mouse event.
    pub x_pos: i32,
    /// Mouse Y coordinate relative to the layout (`EvtMouse::getYPos()`), if mouse event.
    pub y_pos: i32,
    /// Event timestamp in VLC ticks.
    pub timestamp: VlcTick,
}

impl EvtGeneric {
    /// Construct a mouse event with explicit string name and layout coordinates.
    pub fn mouse(event_name: impl Into<String>, x_pos: i32, y_pos: i32) -> Self {
        Self {
            event_name: event_name.into(),
            x_pos,
            y_pos,
            timestamp: VLC_TICK_INVALID,
        }
    }

    /// Construct a generic non-mouse event.
    pub fn new(event_name: impl Into<String>) -> Self {
        Self::mouse(event_name, 0, 0)
    }

    /// Return the canonical string form of the event (`getAsString`).
    pub fn get_as_string(&self) -> &str {
        &self.event_name
    }

    /// Mouse X coordinate (`getXPos`).
    pub const fn get_x_pos(&self) -> i32 {
        self.x_pos
    }

    /// Mouse Y coordinate (`getYPos`).
    pub const fn get_y_pos(&self) -> i32 {
        self.y_pos
    }
}

/// Callback identifiers corresponding to `DEFINE_CALLBACK(CtrlRadialSlider, ...)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RadialCallback {
    /// `CmdUpDown` (`up` -> `down` on `mouse:left:down`).
    UpDown,
    /// `CmdDownUp` (`down` -> `up` on `mouse:left:up`).
    DownUp,
    /// `CmdMove` (`down` -> `down` on `motion`).
    Move,
}

/// Finite state machine mirroring `FSM` (`modules/gui/skins2/utils/fsm.hpp`).
#[derive(Debug, Clone, Default)]
pub struct Fsm {
    current_state: String,
    states: BTreeSet<String>,
    transitions: BTreeMap<(String, String), (String, Option<RadialCallback>)>,
}

impl Fsm {
    /// Create a new empty FSM (`FSM(pIntf)`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a state (`addState`).
    pub fn add_state(&mut self, state: impl Into<String>) {
        self.states.insert(state.into());
    }

    /// Register a transition `(state1, event) -> (state2, callback)` (`addTransition`).
    pub fn add_transition(
        &mut self,
        state1: impl Into<String>,
        event: impl Into<String>,
        state2: impl Into<String>,
        callback: Option<RadialCallback>,
    ) -> VlcResult<()> {
        let s1 = state1.into();
        let s2 = state2.into();
        if !self.states.contains(&s1) || !self.states.contains(&s2) {
            return Err(VlcError::InvalidArg(format!(
                "transition references unregistered state: {s1} -> {s2}"
            )));
        }
        self.transitions
            .insert((s1, event.into()), (s2, callback));
        Ok(())
    }

    /// Retrieve the current state (`getState`).
    pub fn get_state(&self) -> &str {
        &self.current_state
    }

    /// Set the current state directly (`setState`).
    pub fn set_state(&mut self, state: impl Into<String>) -> VlcResult<()> {
        let next = state.into();
        if !self.states.contains(&next) {
            return Err(VlcError::InvalidArg(format!(
                "cannot set unregistered FSM state: {next}"
            )));
        }
        self.current_state = next;
        Ok(())
    }

    /// Process `event`, update state if a matching transition exists, and return its callback.
    pub fn handle_transition(&mut self, event: &str) -> Option<RadialCallback> {
        let key = (self.current_state.clone(), event.to_owned());
        if let Some((next_state, callback)) = self.transitions.get(&key).cloned() {
            self.current_state = next_state;
            callback
        } else {
            None
        }
    }
}

/// Recorded layout notification emitted by `CtrlRadialSlider`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LayoutNotification {
    pub width: i32,
    pub height: i32,
}

/// Radial slider control mirroring `class CtrlRadialSlider` from
/// `modules/gui/skins2/controls/ctrl_radialslider.hpp`.
pub struct CtrlRadialSlider {
    intf: Option<SkinIntfId>,
    observer_id: u64,
    help: UString,
    visible: Option<VarBool>,
    layout_position: Option<Position>,
    /// Finite state machine of the control (`m_fsm`).
    fsm: Fsm,
    /// Number of sub-images in the slider image (`m_numImg`).
    num_img: i32,
    /// Variable associated to the slider (`m_rVariable`).
    variable: VarPercent,
    /// Min and max angles of the button in radians (`m_minAngle`, `m_maxAngle`).
    min_angle: f32,
    max_angle: f32,
    /// Position of the cursor frame index (`m_position`).
    position: i32,
    /// Size of a single sub-image (`m_width`, `m_height`).
    width: i32,
    height: i32,
    /// The last received event (`m_pEvt`).
    last_evt: Option<EvtGeneric>,
    /// Sequence of images (`m_pImgSeq`).
    img_seq: OSGraphics,
    /// Tracks whether the mouse is currently captured by this control.
    mouse_captured: bool,
    /// Recorded `notifyLayout(m_width, m_height)` updates.
    pending_notifications: Vec<LayoutNotification>,
}

impl fmt::Debug for CtrlRadialSlider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CtrlRadialSlider")
            .field("intf", &self.intf)
            .field("num_img", &self.num_img)
            .field("min_angle", &self.min_angle)
            .field("max_angle", &self.max_angle)
            .field("position", &self.position)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("fsm_state", &self.fsm.get_state())
            .field("mouse_captured", &self.mouse_captured)
            .finish()
    }
}

impl CtrlRadialSlider {
    /// Create a radial slider with the given image, which must be composed of
    /// `num_img` subimages of the same size (`CtrlRadialSlider::CtrlRadialSlider`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        intf: Option<SkinIntfId>,
        bmp_seq: &GenericBitmap,
        num_img: i32,
        variable: VarPercent,
        min_angle: f32,
        max_angle: f32,
        help: impl Into<UString>,
        visible: Option<VarBool>,
    ) -> VlcResult<Self> {
        if num_img <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "CtrlRadialSlider num_img must be positive, got {num_img}"
            )));
        }
        if !min_angle.is_finite() || !max_angle.is_finite() {
            return Err(VlcError::InvalidArg(
                "CtrlRadialSlider angles must be finite".to_owned(),
            ));
        }

        let width = bmp_seq.get_width();
        let height = bmp_seq.get_height() / num_img;
        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "CtrlRadialSlider subimage size must be positive, got {width}x{height}"
            )));
        }

        let mut fsm = Fsm::new();
        fsm.add_state(FSM_STATE_UP);
        fsm.add_state(FSM_STATE_DOWN);
        fsm.add_transition(
            FSM_STATE_UP,
            EVT_MOUSE_LEFT_DOWN,
            FSM_STATE_DOWN,
            Some(RadialCallback::UpDown),
        )?;
        fsm.add_transition(
            FSM_STATE_DOWN,
            EVT_MOUSE_LEFT_UP,
            FSM_STATE_UP,
            Some(RadialCallback::DownUp),
        )?;
        fsm.add_transition(
            FSM_STATE_DOWN,
            EVT_MOUSE_MOTION,
            FSM_STATE_DOWN,
            Some(RadialCallback::Move),
        )?;
        fsm.set_state(FSM_STATE_UP)?;

        let observer_id = next_observer_id();
        variable.add_observer(observer_id);
        if let Some(ref vis) = visible {
            vis.add_observer(observer_id);
        }

        let initial_pos = compute_frame_index(variable.get(), num_img);

        Ok(Self {
            intf,
            observer_id,
            help: help.into(),
            visible,
            layout_position: None,
            fsm,
            num_img,
            variable,
            min_angle,
            max_angle,
            position: initial_pos,
            width,
            height,
            last_evt: None,
            img_seq: bmp_seq.get_graphics().clone(),
            mouse_captured: false,
            pending_notifications: Vec::new(),
        })
    }

    /// Return the interface identifier passed at construction (`getIntf`).
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.intf
    }

    /// Attach this control to a layout position (`CtrlGeneric::setLayout`).
    pub fn set_layout(&mut self, position: Position) {
        self.layout_position = Some(position);
    }

    /// Detach this control from its layout position (`CtrlGeneric::unsetLayout`).
    pub fn unset_layout(&mut self) {
        self.layout_position = None;
    }

    /// Return the control's layout position, if set (`CtrlGeneric::getPosition`).
    pub const fn get_position(&self) -> Option<&Position> {
        self.layout_position.as_ref()
    }

    /// Return the help text (`CtrlGeneric::getHelpText`).
    pub const fn get_help_text(&self) -> &UString {
        &self.help
    }

    /// Return `true` if the control is visible (`CtrlGeneric::isVisible`).
    pub fn is_visible(&self) -> bool {
        self.visible.as_ref().is_none_or(VarBool::get)
    }

    /// Handle an event (`CtrlRadialSlider::handleEvent`).
    pub fn handle_event(&mut self, event: &EvtGeneric) {
        self.last_evt = Some(event.clone());
        if let Some(callback) = self.fsm.handle_transition(event.get_as_string()) {
            match callback {
                RadialCallback::UpDown => {
                    // Change the position of the cursor, in non-blocking mode
                    self.set_cursor(event.get_x_pos(), event.get_y_pos(), false);
                    self.mouse_captured = true;
                }
                RadialCallback::DownUp => {
                    self.mouse_captured = false;
                }
                RadialCallback::Move => {
                    // Change the position of the cursor, in blocking mode
                    self.set_cursor(event.get_x_pos(), event.get_y_pos(), true);
                }
            }
        }
    }

    /// Check whether coordinates are inside the control (`CtrlRadialSlider::mouseOver`).
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        self.img_seq.hit(x, y + self.position * self.height)
    }

    /// Draw the control on the given graphics (`CtrlRadialSlider::draw`).
    pub fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        let Some(pos) = self.layout_position else {
            return;
        };
        let region = SkinsRect::new(pos.get_left(), pos.get_top(), self.width, self.height);
        let clip = SkinsRect::new(x_dest, y_dest, w, h);
        if let Some(inter) = SkinsRect::intersect(region, clip) {
            image.draw_graphics(
                &self.img_seq,
                inter.x - region.x,
                inter.y - region.y + self.position * self.height,
                inter.x,
                inter.y,
                inter.width,
                inter.height,
            );
        }
    }

    /// Get the type of control (`CtrlRadialSlider::getType`).
    pub const fn get_type(&self) -> &'static str {
        CTRL_RADIALSLIDER_TYPE
    }

    /// Current FSM state (`"up"` or `"down"`).
    pub fn fsm_state(&self) -> &str {
        self.fsm.get_state()
    }

    /// Number of sub-images in the slider strip (`m_numImg`).
    pub const fn num_img(&self) -> i32 {
        self.num_img
    }

    /// Width of a single sub-image (`m_width`).
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Height of a single sub-image (`m_height`).
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Current sub-image index (`m_position`).
    pub const fn cursor_position(&self) -> i32 {
        self.position
    }

    /// Minimum and maximum slider angles in radians (`m_minAngle`, `m_maxAngle`).
    pub const fn angle_range(&self) -> (f32, f32) {
        (self.min_angle, self.max_angle)
    }

    /// Reference to the associated `VarPercent` (`m_rVariable`).
    pub const fn variable(&self) -> &VarPercent {
        &self.variable
    }

    /// Return `true` while the radial slider holds mouse capture.
    pub const fn is_mouse_captured(&self) -> bool {
        self.mouse_captured
    }

    /// Return the last received event (`m_pEvt`), if any.
    pub const fn last_event(&self) -> Option<&EvtGeneric> {
        self.last_evt.as_ref()
    }

    /// Drain pending layout notifications emitted by `on_update`.
    pub fn take_notifications(&mut self) -> Vec<LayoutNotification> {
        std::mem::take(&mut self.pending_notifications)
    }

    /// Change the position of the cursor with the given mouse coordinates
    /// (relative to the layout). If `blocking` is `true`, the cursor cannot do
    /// more than a half turn (`CtrlRadialSlider::setCursor`).
    pub fn set_cursor(&mut self, pos_x: i32, pos_y: i32, blocking: bool) {
        let Some(pos) = self.layout_position else {
            return;
        };

        // Compute the position relative to the center
        let x = pos_x - pos.get_left() - self.width / 2;
        let y = pos_y - pos.get_top() - self.height / 2;

        // Compute the polar coordinates. angle is -(-j, OM)
        let r = ((x as f32) * (x as f32) + (y as f32) * (y as f32)).sqrt();
        if r == 0.0 {
            return;
        }
        let mut angle = ((y as f32) / r).clamp(-1.0, 1.0).acos();
        if x > 0 {
            angle = 2.0 * PI - angle;
        }

        if angle >= self.min_angle && angle <= self.max_angle {
            let span = self.max_angle - self.min_angle;
            if span.abs() <= f32::EPSILON {
                return;
            }
            let new_val = (angle - self.min_angle) / span;
            // Avoid too fast moves of the cursor if blocking mode
            if !blocking || (self.variable.get() - new_val).abs() < 0.5 {
                self.variable.set(new_val);
                self.sync_position_from_variable();
            }
        }
    }

    fn sync_position_from_variable(&mut self) {
        let position = compute_frame_index(self.variable.get(), self.num_img);
        if position != self.position {
            self.position = position;
            self.pending_notifications.push(LayoutNotification {
                width: self.width,
                height: self.height,
            });
        }
    }
}

impl Observer<VarPercent> for CtrlRadialSlider {
    /// Method called when the observed variable is modified (`CtrlRadialSlider::onUpdate`).
    fn on_update(&mut self, variable: &VarPercent) {
        if variable.id() == self.variable.id() {
            self.sync_position_from_variable();
        }
    }
}

impl Drop for CtrlRadialSlider {
    fn drop(&mut self) {
        self.variable.del_observer(self.observer_id);
        if let Some(ref vis) = self.visible {
            vis.del_observer(self.observer_id);
        }
    }
}

fn compute_frame_index(percent: f32, num_img: i32) -> i32 {
    if num_img <= 1 {
        return 0;
    }
    let clamped = clamp_percent(percent);
    ((clamped * (num_img - 1) as f32) as i32).clamp(0, num_img - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_slider(
        num_img: i32,
        initial: f32,
        min_angle: f32,
        max_angle: f32,
    ) -> (CtrlRadialSlider, VarPercent) {
        let bmp = GenericBitmap::new(40, 40 * num_img).expect("valid bitmap");
        let var = VarPercent::new(initial);
        let mut slider = CtrlRadialSlider::new(
            Some(SkinIntfId::new(1)),
            &bmp,
            num_img,
            var.clone(),
            min_angle,
            max_angle,
            "Volume knob",
            None,
        )
        .expect("valid radial slider");
        slider.set_layout(Position::new(100, 200, 140, 240));
        (slider, var)
    }

    #[test]
    fn constructor_validation_and_observer_lifecycle() {
        let bmp = GenericBitmap::new(32, 320).unwrap();
        let var = VarPercent::new(0.25);
        assert!(
            CtrlRadialSlider::new(None, &bmp, 0, var.clone(), 0.0, PI, "bad", None).is_err()
        );
        assert!(
            CtrlRadialSlider::new(None, &bmp, 10, var.clone(), f32::NAN, PI, "bad", None).is_err()
        );
        assert_eq!(var.observer_count(), 0);

        {
            let slider =
                CtrlRadialSlider::new(None, &bmp, 10, var.clone(), 0.0, 2.0 * PI, "ok", None)
                    .unwrap();
            assert_eq!(slider.get_type(), "radial_slider");
            assert_eq!(slider.width(), 32);
            assert_eq!(slider.height(), 32);
            assert_eq!(slider.fsm_state(), "up");
            assert_eq!(var.observer_count(), 1);
            assert!(slider.is_visible());
        }
        assert_eq!(var.observer_count(), 0);
    }

    #[test]
    fn polar_cursor_and_blocking_half_turn_guard() {
        let (mut slider, var) = make_slider(11, 0.0, 0.0, 2.0 * PI);
        // Center is at (100 + 20, 200 + 20) = (120, 220).
        // Bottom (x=0, y=+10) => angle = acos(1) = 0 rad => 0.0
        slider.set_cursor(120, 230, false);
        assert!((var.get() - 0.0).abs() < 1e-5);

        // Left (x=-10, y=0) => angle = acos(0) = PI/2 => 0.25
        slider.set_cursor(110, 220, false);
        assert!((var.get() - 0.25).abs() < 1e-5);
        assert_eq!(slider.cursor_position(), 2);

        // Right (x=+10, y=0) => angle = 2*PI - PI/2 = 1.5*PI => 0.75
        // Delta = |0.25 - 0.75| = 0.5 (>= 0.5), so blocking=true rejects the jump.
        slider.set_cursor(130, 220, true);
        assert!((var.get() - 0.25).abs() < 1e-5);

        // With blocking=false, the jump succeeds.
        slider.set_cursor(130, 220, false);
        assert!((var.get() - 0.75).abs() < 1e-5);
        assert_eq!(slider.cursor_position(), 7);
    }

    #[test]
    fn fsm_transitions_and_draw_clipping() {
        let (mut slider, var) = make_slider(5, 0.5, 0.0, 2.0 * PI);
        assert_eq!(slider.fsm_state(), "up");
        assert!(!slider.is_mouse_captured());

        // Motion while up does nothing.
        slider.handle_event(&EvtGeneric::mouse(EVT_MOUSE_MOTION, 110, 220));
        assert_eq!(slider.fsm_state(), "up");

        // Left press transitions to down, captures mouse, and sets cursor non-blocking.
        slider.handle_event(&EvtGeneric::mouse(EVT_MOUSE_LEFT_DOWN, 120, 210));
        assert_eq!(slider.fsm_state(), "down");
        assert!(slider.is_mouse_captured());
        // Top (x=0, y=-10) => angle = PI => 0.5
        assert!((var.get() - 0.5).abs() < 1e-5);

        // Left release transitions back to up and releases mouse capture.
        slider.handle_event(&EvtGeneric::mouse(EVT_MOUSE_LEFT_UP, 120, 210));
        assert_eq!(slider.fsm_state(), "up");
        assert!(!slider.is_mouse_captured());

        // Draw clipped to partial overlap (110, 210, 50, 20) over (100, 200, 40, 40).
        let mut target = OSGraphics::new(300, 300);
        slider.draw(&mut target, 110, 210, 50, 20);
        assert_eq!(
            target.blits,
            vec![GraphicsBlit {
                x_src: 10,
                y_src: 10 + 2 * 40,
                x_dest: 110,
                y_dest: 210,
                width: 30,
                height: 20,
            }]
        );
    }

    #[test]
    fn observer_update_and_mouse_over_hit_mask() {
        let mut mask = vec![false; 10 * 20];
        // Make frame 1 (rows 10..20) hit at (3, 4) -> y = 14, x = 3
        mask[14 * 10 + 3] = true;
        let gfx = OSGraphics::with_hit_mask(10, 20, mask).unwrap();
        let bmp = GenericBitmap::from_graphics(gfx).unwrap();
        let var = VarPercent::new(0.0);
        let mut slider =
            CtrlRadialSlider::new(None, &bmp, 2, var.clone(), 0.0, PI, "mask", None).unwrap();

        assert_eq!(slider.cursor_position(), 0);
        assert!(!slider.mouse_over(3, 4));

        var.set(1.0);
        slider.on_update(&var);
        assert_eq!(slider.cursor_position(), 1);
        assert!(slider.mouse_over(3, 4));
        assert!(!slider.mouse_over(2, 4));
        assert_eq!(
            slider.take_notifications(),
            vec![LayoutNotification {
                width: 10,
                height: 10,
            }]
        );
    }
}
