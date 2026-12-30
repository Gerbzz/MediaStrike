//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_slider.hpp`
//! (and companion behavioral contracts from `modules/gui/skins2/controls/ctrl_slider.cpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/controls/ctrl_slider.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per VideoLAN VLC media player)

use std::cmp::{max, min};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Maximum number of pre-sampled points along a [`Bezier`] slider curve
/// (`MAX_BEZIER_POINT` in `utils/bezier.hpp`).
pub const MAX_BEZIER_POINT: usize = 1023;

/// Control RTTI type string returned by [`CtrlSliderCursor::get_type`].
pub const CTRL_SLIDER_CURSOR_TYPE: &str = "slider_cursor";

/// Control RTTI type string returned by [`CtrlSliderBg::get_type`].
pub const CTRL_SLIDER_BG_TYPE: &str = "slider_bg";

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn next_unique_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

#[inline]
fn scroll_percent(up: bool, pct: f32, step: f32) -> f32 {
    pct + if up { step } else { -step }
}

/// Skins2 UTF-8 string wrapper mirroring `UString`.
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

    /// Return `true` if empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Return byte length.
    pub fn len(&self) -> usize {
        self.0.len()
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

/// Rectangular dimension interface mirroring `Box` (`utils/position.hpp`).
pub trait BoxRect {
    /// Width in pixels.
    fn get_width(&self) -> i32;
    /// Height in pixels.
    fn get_height(&self) -> i32;
}

/// Reference corner for layout-relative positioning (`Position::Ref_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PositionRef {
    #[default]
    LeftTop,
    RightTop,
    LeftBottom,
    RightBottom,
}

/// Control position within a layout mirroring `Position` (`utils/position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub ref_left_top: PositionRef,
    pub ref_right_bottom: PositionRef,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
}

impl Position {
    /// Construct a `Position` from bounding coordinates.
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
            ref_left_top: PositionRef::LeftTop,
            ref_right_bottom: PositionRef::LeftTop,
            x_keep_ratio: false,
            y_keep_ratio: false,
        }
    }

    /// Left coordinate relative to the layout origin.
    pub const fn get_left(&self) -> i32 {
        self.left
    }

    /// Top coordinate relative to the layout origin.
    pub const fn get_top(&self) -> i32 {
        self.top
    }

    /// Right coordinate relative to the layout origin.
    pub const fn get_right(&self) -> i32 {
        self.right
    }

    /// Bottom coordinate relative to the layout origin.
    pub const fn get_bottom(&self) -> i32 {
        self.bottom
    }
}

impl BoxRect for Position {
    fn get_width(&self) -> i32 {
        self.right - self.left
    }

    fn get_height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Axis-aligned rectangle mirroring `rect` in `utils/position.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    /// Create a new rectangle.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Return `true` if `rect2` is completely enclosed within `rect1`.
    pub const fn is_included(rect2: &Self, rect1: &Self) -> bool {
        rect2.x >= rect1.x
            && rect2.x + rect2.width <= rect1.x + rect1.width
            && rect2.y >= rect1.y
            && rect2.y + rect2.height <= rect1.y + rect1.height
    }

    /// Return `true` if two rectangles do not overlap.
    pub const fn are_disjunct(rect2: &Self, rect1: &Self) -> bool {
        rect2.y + rect2.height - 1 < rect1.y
            || rect2.y > rect1.y + rect1.height - 1
            || rect2.x > rect1.x + rect1.width - 1
            || rect2.x + rect2.width - 1 < rect1.x
    }

    /// Compute the intersection of `rect1` and `rect2`, if non-empty.
    pub fn intersect(rect1: &Self, rect2: &Self) -> Option<Self> {
        if Self::are_disjunct(rect1, rect2) {
            return None;
        }
        let left = max(rect1.x, rect2.x);
        let right = min(rect1.x + rect1.width - 1, rect2.x + rect2.width - 1);
        let top = max(rect1.y, rect2.y);
        let bottom = min(rect1.y + rect1.height - 1, rect2.y + rect2.height - 1);
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }

    /// Compute the bounding union of `rect1` and `rect2`, if non-empty.
    pub fn join(rect1: &Self, rect2: &Self) -> Option<Self> {
        let left = min(rect1.x, rect2.x);
        let right = max(rect1.x + rect1.width - 1, rect2.x + rect2.width - 1);
        let top = min(rect1.y, rect2.y);
        let bottom = max(rect1.y + rect1.height - 1, rect2.y + rect2.height - 1);
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }
}

/// Mouse button identifiers mirroring `EvtMouse::ButtonType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    Other(u8),
}

/// Mouse wheel scroll direction mirroring `EvtScroll::Direction_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ScrollDirection {
    Up,
    Down,
    Left,
    Right,
}

/// UI event variants handled by skins2 controls (`EvtGeneric`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvtKind {
    MouseMove { x: i32, y: i32 },
    MouseDown { x: i32, y: i32, button: MouseButton },
    MouseUp { x: i32, y: i32, button: MouseButton },
    MouseScroll { x: i32, y: i32, direction: ScrollDirection },
    MouseEnter,
    MouseLeave,
    KeyDown { key_code: u32, modifiers: u32 },
    KeyUp { key_code: u32, modifiers: u32 },
    FocusIn,
    FocusOut,
    Refresh,
}

/// Event wrapper with timestamp mirroring `EvtGeneric`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvtGeneric {
    pub kind: EvtKind,
    pub timestamp: VlcTick,
}

impl EvtGeneric {
    /// Construct an event with `VLC_TICK_INVALID`.
    pub const fn new(kind: EvtKind) -> Self {
        Self {
            kind,
            timestamp: VLC_TICK_INVALID,
        }
    }

    /// Construct an event with an explicit timestamp.
    pub const fn with_timestamp(kind: EvtKind, timestamp: VlcTick) -> Self {
        Self { kind, timestamp }
    }

    /// Canonical event string used by the skins2 `FSM` (`getAsString`).
    pub fn as_event_string(&self) -> &'static str {
        match self.kind {
            EvtKind::MouseMove { .. } => "motion",
            EvtKind::MouseDown {
                button: MouseButton::Left,
                ..
            } => "mouse:left:down",
            EvtKind::MouseDown {
                button: MouseButton::Middle,
                ..
            } => "mouse:middle:down",
            EvtKind::MouseDown {
                button: MouseButton::Right,
                ..
            } => "mouse:right:down",
            EvtKind::MouseDown {
                button: MouseButton::Other(_),
                ..
            } => "mouse:other:down",
            EvtKind::MouseUp {
                button: MouseButton::Left,
                ..
            } => "mouse:left:up",
            EvtKind::MouseUp {
                button: MouseButton::Middle,
                ..
            } => "mouse:middle:up",
            EvtKind::MouseUp {
                button: MouseButton::Right,
                ..
            } => "mouse:right:up",
            EvtKind::MouseUp {
                button: MouseButton::Other(_),
                ..
            } => "mouse:other:up",
            EvtKind::MouseScroll { .. } => "scroll",
            EvtKind::MouseEnter => "enter",
            EvtKind::MouseLeave => "leave",
            EvtKind::KeyDown { .. } => "key:down",
            EvtKind::KeyUp { .. } => "key:up",
            EvtKind::FocusIn => "focus:in",
            EvtKind::FocusOut => "focus:out",
            EvtKind::Refresh => "refresh",
        }
    }

    /// Extract mouse coordinates if this event carries them.
    pub const fn mouse_pos(&self) -> Option<(i32, i32)> {
        match self.kind {
            EvtKind::MouseMove { x, y }
            | EvtKind::MouseDown { x, y, .. }
            | EvtKind::MouseUp { x, y, .. }
            | EvtKind::MouseScroll { x, y, .. } => Some((x, y)),
            _ => None,
        }
    }

    /// Extract scroll direction if this is a scroll event.
    pub const fn scroll_direction(&self) -> Option<ScrollDirection> {
        match self.kind {
            EvtKind::MouseScroll { direction, .. } => Some(direction),
            _ => None,
        }
    }
}

/// Recorded draw operation on [`OSGraphics`].
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct DrawBlit {
    pub source_id: u64,
    pub x_src: i32,
    pub y_src: i32,
    pub x_dest: i32,
    pub y_dest: i32,
    pub width: i32,
    pub height: i32,
}

/// Offscreen graphics surface mirroring `OSGraphics`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OSGraphics {
    id: u64,
    pub width: i32,
    pub height: i32,
    hit_mask: Option<Vec<bool>>,
    pub draw_calls: Vec<DrawBlit>,
}

impl OSGraphics {
    /// Create a graphics surface with opaque rectangular hit bounds.
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            id: next_unique_id(),
            width: width.max(0),
            height: height.max(0),
            hit_mask: None,
            draw_calls: Vec::new(),
        }
    }

    /// Create a graphics surface with an explicit per-pixel alpha hit mask (`width * height`).
    pub fn with_hit_mask(width: i32, height: i32, mask: Vec<bool>) -> Self {
        let w = width.max(0);
        let h = height.max(0);
        let expected = (w as usize).saturating_mul(h as usize);
        let hit_mask = if mask.len() == expected {
            Some(mask)
        } else {
            None
        };
        Self {
            id: next_unique_id(),
            width: w,
            height: h,
            hit_mask,
            draw_calls: Vec::new(),
        }
    }

    /// Unique surface identifier.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Surface width (`getWidth`).
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Surface height (`getHeight`).
    pub const fn get_height(&self) -> i32 {
        self.height
    }

    /// Hit-test local coordinates `(x, y)` against the surface (`hit`).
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

    /// Record blitting from `src` graphics onto `self` (`drawGraphics`).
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
        self.draw_calls.push(DrawBlit {
            source_id: src.id,
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
        });
    }

    /// Record blitting from a [`ScaledBitmap`] onto `self` (`drawBitmap`).
    pub fn draw_bitmap(
        &mut self,
        src: &ScaledBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        self.draw_calls.push(DrawBlit {
            source_id: src.id(),
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
        });
    }
}

/// Skin bitmap descriptor mirroring `GenericBitmap`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericBitmap {
    graphics: OSGraphics,
}

impl GenericBitmap {
    /// Construct a bitmap of `(width, height)`.
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            graphics: OSGraphics::new(width, height),
        }
    }

    /// Construct a bitmap from an existing [`OSGraphics`] surface.
    pub fn from_graphics(graphics: OSGraphics) -> Self {
        Self { graphics }
    }

    /// Width of the bitmap (`getWidth`).
    pub const fn get_width(&self) -> i32 {
        self.graphics.width
    }

    /// Height of the bitmap (`getHeight`).
    pub const fn get_height(&self) -> i32 {
        self.graphics.height
    }

    /// Borrow the underlying [`OSGraphics`] representation (`getGraphics`).
    pub const fn get_graphics(&self) -> &OSGraphics {
        &self.graphics
    }
}

/// Scaled bitmap instance mirroring `ScaledBitmap`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaledBitmap {
    id: u64,
    width: i32,
    height: i32,
    source_width: i32,
    source_height: i32,
}

impl ScaledBitmap {
    /// Create a scaled copy metadata of `source` at `(width, height)`.
    pub fn new(source: &GenericBitmap, width: i32, height: i32) -> Self {
        Self {
            id: next_unique_id(),
            width: width.max(0),
            height: height.max(0),
            source_width: source.get_width(),
            source_height: source.get_height(),
        }
    }

    /// Unique scaled bitmap identifier.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Scaled width (`getWidth`).
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Scaled height (`getHeight`).
    pub const fn get_height(&self) -> i32 {
        self.height
    }

    /// Original unscaled bitmap dimensions.
    pub const fn source_dimensions(&self) -> (i32, i32) {
        (self.source_width, self.source_height)
    }
}

#[derive(Debug)]
struct VarBoolInner {
    id: u64,
    value: bool,
    observers: Vec<u64>,
}

/// Observable boolean variable mirroring `VarBool`.
#[derive(Debug, Clone)]
pub struct VarBool {
    inner: Arc<Mutex<VarBoolInner>>,
}

impl PartialEq for VarBool {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl Eq for VarBool {}

impl VarBool {
    /// Create a new `VarBool`.
    pub fn new(initial: bool) -> Self {
        Self {
            inner: Arc::new(Mutex::new(VarBoolInner {
                id: next_unique_id(),
                value: initial,
                observers: Vec::new(),
            })),
        }
    }

    /// Unique variable identifier.
    pub fn id(&self) -> u64 {
        match self.inner.lock() {
            Ok(g) => g.id,
            Err(p) => p.into_inner().id,
        }
    }

    /// Read current boolean value (`get`).
    pub fn get(&self) -> bool {
        match self.inner.lock() {
            Ok(g) => g.value,
            Err(p) => p.into_inner().value,
        }
    }

    /// Set boolean value (`set`).
    pub fn set(&self, value: bool) {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        g.value = value;
    }

    /// Register an observer ID (`addObserver`).
    pub fn add_observer(&self, observer_id: u64) {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if !g.observers.contains(&observer_id) {
            g.observers.push(observer_id);
        }
    }

    /// Unregister an observer ID (`delObserver`).
    pub fn del_observer(&self, observer_id: u64) {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        g.observers.retain(|&id| id != observer_id);
    }

    /// Number of currently registered observers.
    pub fn observer_count(&self) -> usize {
        match self.inner.lock() {
            Ok(g) => g.observers.len(),
            Err(p) => p.into_inner().observers.len(),
        }
    }
}

#[derive(Debug)]
struct VarPercentInner {
    id: u64,
    value: f32,
    step: f32,
    observers: Vec<u64>,
    notify_count: u64,
}

/// Observable percentage variable in `[0.0, 1.0]` mirroring `VarPercent` (`utils/var_percent.hpp`).
#[derive(Debug, Clone)]
pub struct VarPercent {
    inner: Arc<Mutex<VarPercentInner>>,
}

impl PartialEq for VarPercent {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl Eq for VarPercent {}

impl Default for VarPercent {
    fn default() -> Self {
        Self::new(0.0)
    }
}

impl VarPercent {
    /// Variable type string (`"percent"`).
    pub const TYPE_NAME: &'static str = "percent";

    /// Create a new `VarPercent` clamped to `[0.0, 1.0]`, with default step `0.05`.
    pub fn new(initial: f32) -> Self {
        let clamped = initial.clamp(0.0, 1.0);
        Self {
            inner: Arc::new(Mutex::new(VarPercentInner {
                id: next_unique_id(),
                value: clamped,
                step: 0.05,
                observers: Vec::new(),
                notify_count: 0,
            })),
        }
    }

    /// Unique variable identifier.
    pub fn id(&self) -> u64 {
        match self.inner.lock() {
            Ok(g) => g.id,
            Err(p) => p.into_inner().id,
        }
    }

    /// Variable type name (`getType`).
    pub const fn get_type(&self) -> &'static str {
        Self::TYPE_NAME
    }

    /// Get the current percentage in `[0.0, 1.0]` (`get`).
    pub fn get(&self) -> f32 {
        match self.inner.lock() {
            Ok(g) => g.value,
            Err(p) => p.into_inner().value,
        }
    }

    /// Set the percentage, clamped to `[0.0, 1.0]`, returning `true` if changed (`set`).
    pub fn set(&self, percentage: f32) -> bool {
        let clamped = if percentage.is_nan() {
            0.0
        } else {
            percentage.clamp(0.0, 1.0)
        };
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if (g.value - clamped).abs() > f32::EPSILON || (g.value != clamped) {
            if g.value == clamped {
                return false;
            }
            g.value = clamped;
            g.notify_count = g.notify_count.saturating_add(1);
            true
        } else {
            false
        }
    }

    /// Get preferred step for scrolling (`getStep`).
    pub fn get_step(&self) -> f32 {
        match self.inner.lock() {
            Ok(g) => g.step,
            Err(p) => p.into_inner().step,
        }
    }

    /// Set preferred step for scrolling (`setStep`).
    pub fn set_step(&self, step: f32) {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        g.step = step;
    }

    /// Increment or decrement by `num * step` (`increment`).
    pub fn increment(&self, num: i32) -> bool {
        let val = self.get() + (num as f32) * self.get_step();
        self.set(val)
    }

    /// Register an observer ID (`addObserver`).
    pub fn add_observer(&self, observer_id: u64) {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if !g.observers.contains(&observer_id) {
            g.observers.push(observer_id);
        }
    }

    /// Unregister an observer ID (`delObserver`).
    pub fn del_observer(&self, observer_id: u64) {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        g.observers.retain(|&id| id != observer_id);
    }

    /// Number of currently registered observers.
    pub fn observer_count(&self) -> usize {
        match self.inner.lock() {
            Ok(g) => g.observers.len(),
            Err(p) => p.into_inner().observers.len(),
        }
    }

    /// Total change notification count.
    pub fn notify_count(&self) -> u64 {
        match self.inner.lock() {
            Ok(g) => g.notify_count,
            Err(p) => p.into_inner().notify_count,
        }
    }
}

/// Distinctness criterion for sampled points along a [`Bezier`] curve (`Bezier::Flag_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BezierFlag {
    #[default]
    CoordsBoth,
    CoordsX,
    CoordsY,
}

/// Parametric Bezier curve used to define slider trajectories (`Bezier` in `utils/bezier.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct Bezier {
    nb_ctrl_pt: usize,
    pt_x: Vec<f32>,
    pt_y: Vec<f32>,
    factorials: Vec<f32>,
    left_vect: Vec<i32>,
    top_vect: Vec<i32>,
    perc_vect: Vec<f32>,
}

impl Bezier {
    /// Build a Bezier curve from control-point abscissas and ordinates.
    ///
    /// Returns `Err(VlcError::InvalidArg)` if `abscissas` is empty or its length
    /// does not match `ordinates`.
    pub fn new(abscissas: &[f32], ordinates: &[f32], flag: BezierFlag) -> VlcResult<Self> {
        if abscissas.is_empty() || abscissas.len() != ordinates.len() {
            return Err(VlcError::InvalidArg(
                "Bezier requires non-empty equal-length abscissa and ordinate slices".to_owned(),
            ));
        }

        let nb_ctrl_pt = abscissas.len();
        let mut factorials = Vec::with_capacity(nb_ctrl_pt);
        factorials.push(1.0_f32);
        for i in 1..nb_ctrl_pt {
            factorials.push((i as f32) * factorials[i - 1]);
        }

        let mut curve = Self {
            nb_ctrl_pt,
            pt_x: abscissas.to_vec(),
            pt_y: ordinates.to_vec(),
            factorials,
            left_vect: Vec::new(),
            top_vect: Vec::new(),
            perc_vect: Vec::new(),
        };

        let (mut old_x, mut old_y) = curve.compute_point(0.0);
        curve.left_vect.push(old_x);
        curve.top_vect.push(old_y);
        curve.perc_vect.push(0.0);

        for j in 1..=MAX_BEZIER_POINT {
            let percentage = (j as f32) / (MAX_BEZIER_POINT as f32);
            let (cx, cy) = curve.compute_point(percentage);
            let distinct = match flag {
                BezierFlag::CoordsBoth => cx != old_x || cy != old_y,
                BezierFlag::CoordsX => cx != old_x,
                BezierFlag::CoordsY => cy != old_y,
            };
            if distinct {
                curve.perc_vect.push(percentage);
                curve.left_vect.push(cx);
                curve.top_vect.push(cy);
                old_x = cx;
                old_y = cy;
            }
        }

        if curve.left_vect.len() == 1 {
            curve.left_vect.push(curve.left_vect[0]);
            curve.top_vect.push(curve.top_vect[0]);
            curve.perc_vect.push(1.0);
        }

        if let Some(last) = curve.perc_vect.last_mut() {
            *last = 1.0;
        }

        Ok(curve)
    }

    /// Number of control points (`getNbCtrlPoints`).
    pub const fn get_nb_ctrl_points(&self) -> usize {
        self.nb_ctrl_pt
    }

    /// Percentage `[0.0, 1.0]` of the sampled point nearest `(x, y)` (`getNearestPercent`).
    pub fn get_nearest_percent(&self, x: i32, y: i32) -> f32 {
        let nearest = self.find_nearest_point(x, y);
        self.perc_vect[nearest]
    }

    /// Minimum distance from `(x, y)` to the curve scaled by `(x_scale, y_scale)` (`getMinDist`).
    pub fn get_min_dist(&self, x: i32, y: i32, x_scale: f32, y_scale: f32) -> f32 {
        let nearest = self.find_nearest_point(x, y);
        let x_dist = (x_scale as f64) * ((self.left_vect[nearest] - x) as f64);
        let y_dist = (y_scale as f64) * ((self.top_vect[nearest] - y) as f64);
        (x_dist * x_dist + y_dist * y_dist).sqrt() as f32
    }

    /// Coordinates `(x, y)` at percentage `t` in `[0.0, 1.0]` (`getPoint`).
    pub fn get_point(&self, t: f32) -> (i32, i32) {
        let nb_points = self.perc_vect.len();
        let mut ref_point = 0usize;
        let mut min_diff = (self.perc_vect[0] - t).abs();

        while ref_point < nb_points {
            let diff = (self.perc_vect[ref_point] - t).abs();
            if diff <= min_diff {
                ref_point += 1;
                min_diff = diff;
            } else {
                break;
            }
        }

        let idx = ref_point.saturating_sub(1);
        (self.left_vect[idx], self.top_vect[idx])
    }

    /// Width of the curve bounding box (`getWidth`).
    pub fn get_width(&self) -> i32 {
        let mut width = 0;
        for &x in &self.left_vect {
            if x >= width {
                width = x + 1;
            }
        }
        width
    }

    /// Height of the curve bounding box (`getHeight`).
    pub fn get_height(&self) -> i32 {
        let mut height = 0;
        for &y in &self.top_vect {
            if y >= height {
                height = y + 1;
            }
        }
        height
    }

    fn find_nearest_point(&self, x: i32, y: i32) -> usize {
        let mut ref_point = 0usize;
        let dx0 = (self.left_vect[0] - x) as i64;
        let dy0 = (self.top_vect[0] - y) as i64;
        let mut min_dist = dx0 * dx0 + dy0 * dy0;

        for i in 1..self.left_vect.len() {
            let dx = (self.left_vect[i] - x) as i64;
            let dy = (self.top_vect[i] - y) as i64;
            let dist = dx * dx + dy * dy;
            if dist < min_dist {
                min_dist = dist;
                ref_point = i;
            }
        }
        ref_point
    }

    fn compute_coeff(&self, i: usize, n: usize, t: f32) -> f32 {
        t.powi(i as i32)
            * (1.0 - t).powi((n - i) as i32)
            * (self.factorials[n] / self.factorials[i] / self.factorials[n - i])
    }

    fn compute_point(&self, t: f32) -> (i32, i32) {
        let mut x_pos = 0.0_f32;
        let mut y_pos = 0.0_f32;
        let n = self.nb_ctrl_pt - 1;
        for i in 0..self.nb_ctrl_pt {
            let coeff = self.compute_coeff(i, n, t);
            x_pos += self.pt_x[i] * coeff;
            y_pos += self.pt_y[i] * coeff;
        }
        (x_pos.round() as i32, y_pos.round() as i32)
    }
}

/// Callback command identifiers for [`CtrlSliderCursor`] transitions
/// (mirroring `DEFINE_CALLBACK` entries in `ctrl_slider.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SliderCursorCmd {
    OverDown,
    DownOver,
    OverUp,
    UpOver,
    Move,
    Scroll,
}

/// Finite State Machine mirroring `FSM` (`utils/fsm.hpp`) parameterized over callback commands.
#[derive(Debug, Clone, Default)]
pub struct Fsm<C: Copy> {
    current_state: String,
    states: BTreeSet<String>,
    transitions: BTreeMap<(String, String), (String, Option<C>)>,
}

impl<C: Copy> Fsm<C> {
    /// Construct an empty FSM.
    pub fn new() -> Self {
        Self {
            current_state: String::new(),
            states: BTreeSet::new(),
            transitions: BTreeMap::new(),
        }
    }

    /// Add a state (`addState`).
    pub fn add_state(&mut self, state: impl Into<String>) {
        self.states.insert(state.into());
    }

    /// Add a transition `(state1, event) -> (state2, cmd)` (`addTransition`).
    pub fn add_transition(
        &mut self,
        state1: &str,
        event: &str,
        state2: &str,
        cmd: Option<C>,
    ) -> bool {
        if !self.states.contains(state1) || !self.states.contains(state2) {
            return false;
        }
        let key = (state1.to_owned(), event.to_owned());
        if self.transitions.contains_key(&key) {
            return false;
        }
        self.transitions.insert(key, (state2.to_owned(), cmd));
        true
    }

    /// Retrieve current state (`getState`).
    pub fn get_state(&self) -> &str {
        &self.current_state
    }

    /// Force current state if valid (`setState`).
    pub fn set_state(&mut self, state: &str) -> bool {
        if self.states.contains(state) {
            self.current_state = state.to_owned();
            true
        } else {
            false
        }
    }

    /// Match an event transition (with colon-prefix fallback), update state, and return callback (`handleTransition`).
    pub fn handle_transition(&mut self, event: &str) -> Option<C> {
        let mut probe = event;
        let mut found = self
            .transitions
            .get(&(self.current_state.clone(), probe.to_owned()))
            .cloned();

        while found.is_none() {
            if let Some(pos) = probe.rfind(':') {
                probe = &probe[..pos];
                found = self
                    .transitions
                    .get(&(self.current_state.clone(), probe.to_owned()))
                    .cloned();
            } else {
                break;
            }
        }

        if let Some((next_state, cmd)) = found {
            self.current_state = next_state;
            cmd
        } else {
            None
        }
    }
}

/// Top-level window event forwarding interface mirroring `TopWindow`.
pub trait TopWindow: Send + Sync {
    /// Window identifier.
    fn window_id(&self) -> u64;
    /// Called when a control's tooltip text changes (`onTooltipChange`).
    fn on_tooltip_change(&self, control_id: u64);
}

/// Layout callback interface mirroring `GenericLayout`.
pub trait GenericLayout: Send + Sync {
    /// Notify layout that a control rectangle changed (`onControlUpdate`).
    fn on_control_update(
        &self,
        control_id: u64,
        width: i32,
        height: i32,
        x_offset: i32,
        y_offset: i32,
    );
    /// Ask layout to capture mouse input (`onControlCapture`).
    fn on_control_capture(&self, control_id: u64);
    /// Ask layout to release mouse capture (`onControlRelease`).
    fn on_control_release(&self, control_id: u64);
    /// Retrieve associated top-level window, if any (`getWindow`).
    fn get_window(&self) -> Option<Arc<dyn TopWindow>>;
}

/// Base control trait mirroring the virtual interface of `CtrlGeneric`.
pub trait CtrlGeneric {
    /// Handle an event (`handleEvent`).
    fn handle_event(&mut self, _event: &EvtGeneric) {}

    /// Hit-test control-relative coordinates `(x, y)` (`mouseOver`).
    fn mouse_over(&self, _x: i32, _y: i32) -> bool {
        false
    }

    /// Draw the control into `image` (`draw`).
    fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32);

    /// Attach layout and position (`setLayout`).
    fn set_layout(&mut self, layout: Arc<dyn GenericLayout>, position: Position) -> VlcResult<()>;

    /// Detach layout (`unsetLayout`).
    fn unset_layout(&mut self) -> VlcResult<()>;

    /// Get attached position (`getPosition`).
    fn get_position(&self) -> Option<&Position>;

    /// Get tooltip text (`getTooltipText`).
    fn get_tooltip_text(&self) -> UString {
        UString::new("")
    }

    /// React to layout resize (`onResize`).
    fn on_resize(&mut self) {}

    /// Get help text (`getHelpText`).
    fn get_help_text(&self) -> &UString;

    /// Whether the control can receive keyboard focus (`isFocusable`).
    fn is_focusable(&self) -> bool {
        false
    }

    /// Whether the control responds to scroll events (`isScrollable`).
    fn is_scrollable(&self) -> bool {
        false
    }

    /// Whether the control is currently visible (`isVisible`).
    fn is_visible(&self) -> bool;

    /// Custom RTTI control type string (`getType`).
    fn get_type(&self) -> &str {
        ""
    }
}

/// Shared state and helpers corresponding to `CtrlGeneric`'s fields and protected methods.
#[derive(Clone)]
pub struct CtrlGenericBase {
    control_id: u64,
    layout: Option<Arc<dyn GenericLayout>>,
    visible: Option<VarBool>,
    position: Option<Position>,
    help: UString,
}

impl std::fmt::Debug for CtrlGenericBase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CtrlGenericBase")
            .field("control_id", &self.control_id)
            .field("has_layout", &self.layout.is_some())
            .field("visible", &self.visible)
            .field("position", &self.position)
            .field("help", &self.help)
            .finish()
    }
}

impl CtrlGenericBase {
    /// Construct a `CtrlGenericBase` and observe `visible` if provided.
    pub fn new(help: impl Into<UString>, visible: Option<VarBool>) -> Self {
        let control_id = next_unique_id();
        if let Some(ref vis) = visible {
            vis.add_observer(control_id);
        }
        Self {
            control_id,
            layout: None,
            visible,
            position: None,
            help: help.into(),
        }
    }

    /// Unique control identifier.
    pub const fn control_id(&self) -> u64 {
        self.control_id
    }

    /// Help text (`getHelpText`).
    pub const fn get_help_text(&self) -> &UString {
        &self.help
    }

    /// Attached layout position (`getPosition`).
    pub const fn get_position(&self) -> Option<&Position> {
        self.position.as_ref()
    }

    /// Set layout and position (`setLayout`).
    pub fn set_layout(
        &mut self,
        layout: Arc<dyn GenericLayout>,
        position: Position,
    ) -> VlcResult<()> {
        if self.layout.is_some() {
            return Err(VlcError::InvalidArg(
                "CtrlGeneric already has an attached layout".to_owned(),
            ));
        }
        self.layout = Some(layout);
        self.position = Some(position);
        Ok(())
    }

    /// Detach layout and position (`unsetLayout`).
    pub fn unset_layout(&mut self) -> VlcResult<()> {
        if self.layout.is_none() {
            return Err(VlcError::InvalidArg(
                "CtrlGeneric has no attached layout to unset".to_owned(),
            ));
        }
        self.position = None;
        self.layout = None;
        Ok(())
    }

    /// Notify layout of a damaged region (`notifyLayout`).
    pub fn notify_layout(&self, width: i32, height: i32, x_offset: i32, y_offset: i32) {
        if let Some(ref layout) = self.layout {
            let pos_w = self.position.map_or(0, |p| p.get_width());
            let pos_h = self.position.map_or(0, |p| p.get_height());
            let resolved_w = if width > 0 { width } else { pos_w };
            let resolved_h = if height > 0 { height } else { pos_h };
            layout.on_control_update(self.control_id, resolved_w, resolved_h, x_offset, y_offset);
        }
    }

    /// Capture mouse input on the attached layout (`captureMouse`).
    pub fn capture_mouse(&self) {
        if let Some(ref layout) = self.layout {
            layout.on_control_capture(self.control_id);
        }
    }

    /// Release mouse capture on the attached layout (`releaseMouse`).
    pub fn release_mouse(&self) {
        if let Some(ref layout) = self.layout {
            layout.on_control_release(self.control_id);
        }
    }

    /// Return `true` if visible (`isVisible`).
    pub fn is_visible(&self) -> bool {
        self.visible.as_ref().is_none_or(|v| v.get())
    }

    /// Handle visibility `VarBool` update (`onUpdate`).
    pub fn on_var_bool_update_check(&self, variable: &VarBool) -> bool {
        if self
            .visible
            .as_ref()
            .is_some_and(|vis| vis.id() == variable.id())
        {
            self.notify_layout(-1, -1, 0, 0);
            true
        } else {
            false
        }
    }
}

impl Drop for CtrlGenericBase {
    fn drop(&mut self) {
        if let Some(ref vis) = self.visible {
            vis.del_observer(self.control_id);
        }
    }
}

/// Active cursor visual state corresponding to `m_pImgUp`, `m_pImgOver`, `m_pImgDown`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CursorImageState {
    #[default]
    Up,
    Over,
    Down,
}

/// Cursor of a slider (`CtrlSliderCursor` in `modules/gui/skins2/controls/ctrl_slider.hpp`).
#[derive(Debug)]
pub struct CtrlSliderCursor {
    base: CtrlGenericBase,
    fsm: Fsm<SliderCursorCmd>,
    variable: VarPercent,
    tooltip: UString,
    width: i32,
    height: i32,
    last_cursor_rect: Rect,
    x_offset: i32,
    y_offset: i32,
    curve: Bezier,
    img_up: OSGraphics,
    img_over: OSGraphics,
    img_down: OSGraphics,
    current_img: CursorImageState,
}

impl CtrlSliderCursor {
    /// Create a cursor with 3 images (`up`, `over`, `down`) following `curve`.
    ///
    /// If `visible` is `None`, the control is always visible.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        bmp_up: &GenericBitmap,
        bmp_over: &GenericBitmap,
        bmp_down: &GenericBitmap,
        curve: Bezier,
        variable: VarPercent,
        visible: Option<VarBool>,
        tooltip: impl Into<UString>,
        help: impl Into<UString>,
    ) -> Self {
        let base = CtrlGenericBase::new(help, visible);
        let width = curve.get_width();
        let height = curve.get_height();

        let mut fsm = Fsm::new();
        fsm.add_state("up");
        fsm.add_state("over");
        fsm.add_state("down");

        fsm.add_transition(
            "over",
            "mouse:left:down",
            "down",
            Some(SliderCursorCmd::OverDown),
        );
        fsm.add_transition(
            "down",
            "mouse:left:up",
            "over",
            Some(SliderCursorCmd::DownOver),
        );
        fsm.add_transition("over", "leave", "up", Some(SliderCursorCmd::OverUp));
        fsm.add_transition("up", "enter", "over", Some(SliderCursorCmd::UpOver));
        fsm.add_transition("down", "motion", "down", Some(SliderCursorCmd::Move));
        fsm.add_transition("over", "scroll", "over", Some(SliderCursorCmd::Scroll));
        fsm.set_state("up");

        variable.add_observer(base.control_id());

        Self {
            base,
            fsm,
            variable,
            tooltip: tooltip.into(),
            width,
            height,
            last_cursor_rect: Rect::default(),
            x_offset: 0,
            y_offset: 0,
            curve,
            img_up: bmp_up.get_graphics().clone(),
            img_over: bmp_over.get_graphics().clone(),
            img_down: bmp_down.get_graphics().clone(),
            current_img: CursorImageState::Up,
        }
    }

    /// Borrow the active cursor [`OSGraphics`] image (`m_pImg`).
    pub const fn current_image(&self) -> &OSGraphics {
        match self.current_img {
            CursorImageState::Up => &self.img_up,
            CursorImageState::Over => &self.img_over,
            CursorImageState::Down => &self.img_down,
        }
    }

    /// Current cursor visual state (`Up`, `Over`, or `Down`).
    pub const fn image_state(&self) -> CursorImageState {
        self.current_img
    }

    /// Current FSM state name (`"up"`, `"over"`, or `"down"`).
    pub fn fsm_state(&self) -> &str {
        self.fsm.get_state()
    }

    /// Last saved cursor placement rectangle (`m_lastCursorRect`).
    pub const fn last_cursor_rect(&self) -> Rect {
        self.last_cursor_rect
    }

    /// Borrow the associated percentage variable (`m_rVariable`).
    pub const fn variable(&self) -> &VarPercent {
        &self.variable
    }

    /// Borrow the underlying Bezier curve (`m_rCurve`).
    pub const fn curve(&self) -> &Bezier {
        &self.curve
    }

    /// Handle an incoming UI event (`handleEvent`).
    pub fn handle_event(&mut self, event: &EvtGeneric) {
        if let Some(cmd) = self.fsm.handle_transition(event.as_event_string()) {
            self.execute_command(cmd, event);
        }
    }

    /// Return `true` because slider cursors are scrollable (`isScrollable`).
    pub const fn is_scrollable(&self) -> bool {
        true
    }

    /// Check whether control-relative coordinates `(x, y)` hit the cursor (`mouseOver`).
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        let (x_pos, y_pos) = self.curve.get_point(self.variable.get());
        let (factor_x, factor_y) = self.get_resize_factors();
        let scaled_x = ((x_pos as f32) * factor_x) as i32;
        let scaled_y = ((y_pos as f32) * factor_y) as i32;
        let img = self.current_image();
        img.hit(
            x - scaled_x + img.get_width() / 2,
            y - scaled_y + img.get_height() / 2,
        )
    }

    /// Draw the cursor clipped against `(x_dest, y_dest, w, h)` (`draw`).
    pub fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        let clip = Rect::new(x_dest, y_dest, w, h);
        if let Some(inter) = Rect::intersect(&self.last_cursor_rect, &clip) {
            let src = self.current_image().clone();
            image.draw_graphics(
                &src,
                inter.x - self.last_cursor_rect.x,
                inter.y - self.last_cursor_rect.y,
                inter.x,
                inter.y,
                inter.width,
                inter.height,
            );
        }
    }

    /// Recompute cursor rectangle when position is set (`onPositionChange`).
    pub fn on_position_change(&mut self) {
        self.last_cursor_rect = self.get_current_cursor_rect();
    }

    /// Recompute cursor rectangle when control is resized (`onResize`).
    pub fn on_resize(&mut self) {
        self.on_position_change();
    }

    /// Notify layout of a changed area (`notifyLayout`).
    ///
    /// Passing non-positive `width` or `height` automatically updates the
    /// cursor placement and notifies with `last_cursor_rect`.
    pub fn notify_layout(&mut self, width: i32, height: i32, x_offset: i32, y_offset: i32) {
        if width > 0 && height > 0 {
            self.base.notify_layout(width, height, x_offset, y_offset);
        } else {
            self.on_position_change();
            let (pos_left, pos_top) = self
                .base
                .get_position()
                .map_or((0, 0), |p| (p.get_left(), p.get_top()));
            self.base.notify_layout(
                self.last_cursor_rect.width,
                self.last_cursor_rect.height,
                self.last_cursor_rect.x - pos_left,
                self.last_cursor_rect.y - pos_top,
            );
        }
    }

    /// Convenience wrapper for `notifyLayout(-1, -1, 0, 0)`.
    pub fn notify_layout_auto(&mut self) {
        self.notify_layout(-1, -1, 0, 0);
    }

    /// Tooltip text (`getTooltipText`).
    pub fn get_tooltip_text(&self) -> UString {
        self.tooltip.clone()
    }

    /// Custom RTTI control type (`getType`).
    pub const fn get_type(&self) -> &'static str {
        CTRL_SLIDER_CURSOR_TYPE
    }

    /// Method called when the observed `VarPercent` is modified (`onUpdate`).
    pub fn on_update(&mut self) {
        self.refresh_layout(false);
    }

    /// Method called when a `VarBool` is modified.
    pub fn on_bool_update(&mut self, variable: &VarBool) {
        let _ = self.base.on_var_bool_update_check(variable);
    }

    /// Compute `(factor_x, factor_y)` resize ratios (`getResizeFactors`).
    pub fn get_resize_factors(&self) -> (f32, f32) {
        let Some(pos) = self.base.get_position() else {
            return (1.0, 1.0);
        };
        let factor_x = if self.width > 0 {
            (pos.get_width() as f32) / (self.width as f32)
        } else {
            1.0
        };
        let factor_y = if self.height > 0 {
            (pos.get_height() as f32) / (self.height as f32)
        } else {
            1.0
        };
        (factor_x, factor_y)
    }

    /// Recompute cursor rect and notify layout of the joined dirty region (`refreshLayout`).
    pub fn refresh_layout(&mut self, force: bool) {
        let curr_rect = self.get_current_cursor_rect();
        if !force && curr_rect == self.last_cursor_rect {
            return;
        }
        if let Some(join) = Rect::join(&self.last_cursor_rect, &curr_rect) {
            self.last_cursor_rect = curr_rect;
            let (pos_left, pos_top) = self
                .base
                .get_position()
                .map_or((0, 0), |p| (p.get_left(), p.get_top()));
            self.notify_layout(
                join.width,
                join.height,
                join.x - pos_left,
                join.y - pos_top,
            );
        }
    }

    /// Compute the cursor rectangle at the current `VarPercent` value (`getCurrentCursorRect`).
    pub fn get_current_cursor_rect(&self) -> Rect {
        let (pos_left, pos_top) = self
            .base
            .get_position()
            .map_or((0, 0), |p| (p.get_left(), p.get_top()));
        let (x_pos, y_pos) = self.curve.get_point(self.variable.get());
        let (factor_x, factor_y) = self.get_resize_factors();
        let scaled_x = ((x_pos as f32) * factor_x) as i32;
        let scaled_y = ((y_pos as f32) * factor_y) as i32;

        let img = self.current_image();
        let x = pos_left + scaled_x - img.get_width() / 2;
        let y = pos_top + scaled_y - img.get_height() / 2;
        Rect::new(x, y, img.get_width(), img.get_height())
    }

    fn execute_command(&mut self, cmd: SliderCursorCmd, event: &EvtGeneric) {
        match cmd {
            SliderCursorCmd::OverDown => {
                if let Some((evt_x, evt_y)) = event.mouse_pos() {
                    let (factor_x, factor_y) = self.get_resize_factors();
                    let (pos_left, pos_top) = self
                        .base
                        .get_position()
                        .map_or((0, 0), |p| (p.get_left(), p.get_top()));
                    let (temp_x, temp_y) = self.curve.get_point(self.variable.get());
                    self.x_offset = evt_x - pos_left - ((temp_x as f32) * factor_x) as i32;
                    self.y_offset = evt_y - pos_top - ((temp_y as f32) * factor_y) as i32;
                }
                self.base.capture_mouse();
                if self.current_img != CursorImageState::Down {
                    self.current_img = CursorImageState::Down;
                    self.refresh_layout(true);
                }
            }
            SliderCursorCmd::DownOver => {
                self.base.release_mouse();
                if self.current_img != CursorImageState::Up {
                    self.current_img = CursorImageState::Up;
                    self.refresh_layout(true);
                }
            }
            SliderCursorCmd::UpOver => {
                if self.current_img != CursorImageState::Over {
                    self.current_img = CursorImageState::Over;
                    self.refresh_layout(true);
                }
            }
            SliderCursorCmd::OverUp => {
                if self.current_img != CursorImageState::Up {
                    self.current_img = CursorImageState::Up;
                    self.refresh_layout(true);
                }
            }
            SliderCursorCmd::Move => {
                if let Some((evt_x, evt_y)) = event.mouse_pos() {
                    let (pos_left, pos_top) = self
                        .base
                        .get_position()
                        .map_or((0, 0), |p| (p.get_left(), p.get_top()));
                    let (factor_x, factor_y) = self.get_resize_factors();
                    let rel_x = (evt_x - pos_left - self.x_offset) as f32;
                    let rel_y = (evt_y - pos_top - self.y_offset) as f32;
                    let rel_x_pond = if factor_x != 0.0 {
                        (rel_x / factor_x) as i32
                    } else {
                        0
                    };
                    let rel_y_pond = if factor_y != 0.0 {
                        (rel_y / factor_y) as i32
                    } else {
                        0
                    };
                    let percentage = self.curve.get_nearest_percent(rel_x_pond, rel_y_pond);
                    if self.variable.set(percentage) {
                        self.refresh_layout(false);
                    }
                }
            }
            SliderCursorCmd::Scroll => {
                if let Some(dir) = event.scroll_direction() {
                    let next = scroll_percent(
                        dir == ScrollDirection::Up,
                        self.variable.get(),
                        self.variable.get_step(),
                    );
                    if self.variable.set(next) {
                        self.refresh_layout(false);
                    }
                }
            }
        }
    }
}

impl Drop for CtrlSliderCursor {
    fn drop(&mut self) {
        self.variable.del_observer(self.base.control_id());
    }
}

impl CtrlGeneric for CtrlSliderCursor {
    fn handle_event(&mut self, event: &EvtGeneric) {
        CtrlSliderCursor::handle_event(self, event);
    }

    fn mouse_over(&self, x: i32, y: i32) -> bool {
        CtrlSliderCursor::mouse_over(self, x, y)
    }

    fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        CtrlSliderCursor::draw(self, image, x_dest, y_dest, w, h);
    }

    fn set_layout(&mut self, layout: Arc<dyn GenericLayout>, position: Position) -> VlcResult<()> {
        self.base.set_layout(layout, position)?;
        self.on_position_change();
        Ok(())
    }

    fn unset_layout(&mut self) -> VlcResult<()> {
        self.base.unset_layout()
    }

    fn get_position(&self) -> Option<&Position> {
        self.base.get_position()
    }

    fn get_tooltip_text(&self) -> UString {
        CtrlSliderCursor::get_tooltip_text(self)
    }

    fn on_resize(&mut self) {
        CtrlSliderCursor::on_resize(self);
    }

    fn get_help_text(&self) -> &UString {
        self.base.get_help_text()
    }

    fn is_scrollable(&self) -> bool {
        true
    }

    fn is_visible(&self) -> bool {
        self.base.is_visible()
    }

    fn get_type(&self) -> &str {
        CTRL_SLIDER_CURSOR_TYPE
    }
}

/// Slider background (`CtrlSliderBg` in `modules/gui/skins2/controls/ctrl_slider.hpp`).
pub struct CtrlSliderBg {
    base: CtrlGenericBase,
    cursor: Option<Arc<Mutex<CtrlSliderCursor>>>,
    variable: VarPercent,
    thickness: i32,
    curve: Bezier,
    width: i32,
    height: i32,
    img_seq: Option<GenericBitmap>,
    scaled_bmp: Option<ScaledBitmap>,
    nb_horiz: i32,
    nb_vert: i32,
    pad_horiz: i32,
    pad_vert: i32,
    bg_width: i32,
    bg_height: i32,
    position: i32,
}

impl std::fmt::Debug for CtrlSliderBg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CtrlSliderBg")
            .field("base", &self.base)
            .field("has_cursor", &self.cursor.is_some())
            .field("thickness", &self.thickness)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("nb_horiz", &self.nb_horiz)
            .field("nb_vert", &self.nb_vert)
            .field("pad_horiz", &self.pad_horiz)
            .field("pad_vert", &self.pad_vert)
            .field("bg_width", &self.bg_width)
            .field("bg_height", &self.bg_height)
            .field("position", &self.position)
            .finish()
    }
}

impl CtrlSliderBg {
    /// Create a slider background control.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        curve: Bezier,
        variable: VarPercent,
        thickness: i32,
        background: Option<GenericBitmap>,
        nb_horiz: i32,
        nb_vert: i32,
        pad_horiz: i32,
        pad_vert: i32,
        visible: Option<VarBool>,
        help: impl Into<UString>,
    ) -> Self {
        let base = CtrlGenericBase::new(help, visible);
        let width = curve.get_width();
        let height = curve.get_height();

        let total_frames = nb_horiz.saturating_mul(nb_vert);
        let position = if background.is_some() {
            variable.add_observer(base.control_id());
            if total_frames > 0 {
                (variable.get() * ((total_frames - 1) as f32)) as i32
            } else {
                0
            }
        } else {
            0
        };

        Self {
            base,
            cursor: None,
            variable,
            thickness,
            curve,
            width,
            height,
            img_seq: background,
            scaled_bmp: None,
            nb_horiz,
            nb_vert,
            pad_horiz,
            pad_vert,
            bg_width: 0,
            bg_height: 0,
            position,
        }
    }

    /// Return `true` because slider backgrounds are scrollable (`isScrollable`).
    pub const fn is_scrollable(&self) -> bool {
        true
    }

    /// Tell whether control-relative `(x, y)` is over the slider background (`mouseOver`).
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        let (factor_x, factor_y) = self.get_resize_factors();
        if self.scaled_bmp.is_some() {
            let width = self.bg_width - ((self.pad_horiz as f32) * factor_x) as i32;
            let height = self.bg_height - ((self.pad_vert as f32) * factor_y) as i32;
            x >= 0 && x < width && y >= 0 && y < height
        } else {
            let curve_x = if factor_x != 0.0 {
                ((x as f32) / factor_x) as i32
            } else {
                0
            };
            let curve_y = if factor_y != 0.0 {
                ((y as f32) / factor_y) as i32
            } else {
                0
            };
            self.curve.get_min_dist(curve_x, curve_y, factor_x, factor_y)
                < (self.thickness as f32)
        }
    }

    /// Draw the current frame of the background bitmap sequence (`draw`).
    pub fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        let Some(ref scaled) = self.scaled_bmp else {
            return;
        };
        if self.bg_width <= 0 || self.bg_height <= 0 || self.nb_horiz <= 0 {
            return;
        }

        let (factor_x, factor_y) = self.get_resize_factors();
        let x = self.bg_width * (self.position % self.nb_horiz);
        let y = self.bg_height * (self.position / self.nb_horiz);

        let (pos_left, pos_top) = self
            .base
            .get_position()
            .map_or((0, 0), |p| (p.get_left(), p.get_top()));
        let region = Rect::new(
            pos_left,
            pos_top,
            self.bg_width - ((self.pad_horiz as f32) * factor_x) as i32,
            self.bg_height - ((self.pad_vert as f32) * factor_y) as i32,
        );
        let clip = Rect::new(x_dest, y_dest, w, h);
        if let Some(inter) = Rect::intersect(&region, &clip) {
            image.draw_bitmap(
                scaled,
                x + inter.x - region.x,
                y + inter.y - region.y,
                inter.x,
                inter.y,
                inter.width,
                inter.height,
            );
        }
    }

    /// Handle click-jump and scroll events (`handleEvent`).
    pub fn handle_event(&mut self, event: &EvtGeneric) {
        let evt_str = event.as_event_string();
        if evt_str.contains("mouse:left:down") {
            if let Some((x, y)) = event.mouse_pos() {
                let (factor_x, factor_y) = self.get_resize_factors();
                let (pos_left, pos_top) = self
                    .base
                    .get_position()
                    .map_or((0, 0), |p| (p.get_left(), p.get_top()));
                let cx = if factor_x != 0.0 {
                    (((x - pos_left) as f32) / factor_x) as i32
                } else {
                    0
                };
                let cy = if factor_y != 0.0 {
                    (((y - pos_top) as f32) / factor_y) as i32
                } else {
                    0
                };
                let pct = self.curve.get_nearest_percent(cx, cy);
                if self.variable.set(pct) && self.img_seq.is_some() {
                    self.on_update();
                }

                if let Some(ref cursor_arc) = self.cursor {
                    if let Ok(mut cursor) = cursor_arc.lock() {
                        cursor.handle_event(&EvtGeneric::new(EvtKind::MouseEnter));
                        cursor.handle_event(&EvtGeneric::new(EvtKind::MouseDown {
                            x,
                            y,
                            button: MouseButton::Left,
                        }));
                    }
                }
            }
        } else if evt_str.contains("scroll") {
            if let Some(dir) = event.scroll_direction() {
                let next = scroll_percent(
                    dir == ScrollDirection::Up,
                    self.variable.get(),
                    self.variable.get_step(),
                );
                if self.variable.set(next) && self.img_seq.is_some() {
                    self.on_update();
                }
            }
        }
    }

    /// Rebuild scaled background image when position is set (`onPositionChange`).
    pub fn on_position_change(&mut self) {
        if self.img_seq.is_some() {
            self.set_current_image();
        }
    }

    /// Rebuild scaled background image when resized (`onResize`).
    pub fn on_resize(&mut self) {
        if self.img_seq.is_some() {
            self.set_current_image();
        }
    }

    /// Notify layout of a damaged region (`notifyLayout`).
    pub fn notify_layout(&mut self, width: i32, height: i32, x_offset: i32, y_offset: i32) {
        if width > 0 && height > 0 {
            self.base.notify_layout(width, height, x_offset, y_offset);
        } else {
            let (factor_x, factor_y) = self.get_resize_factors();
            let resolved_w = self.bg_width - ((self.pad_horiz as f32) * factor_x) as i32;
            let resolved_h = self.bg_height - ((self.pad_vert as f32) * factor_y) as i32;
            self.base.notify_layout(resolved_w, resolved_h, 0, 0);
        }
    }

    /// Convenience wrapper for `notifyLayout(-1, -1, 0, 0)`.
    pub fn notify_layout_auto(&mut self) {
        self.notify_layout(-1, -1, 0, 0);
    }

    /// Custom RTTI control type (`getType`).
    pub const fn get_type(&self) -> &'static str {
        CTRL_SLIDER_BG_TYPE
    }

    /// Associate a [`CtrlSliderCursor`] with this background (`associateCursor`).
    pub fn associate_cursor(&mut self, cursor: Arc<Mutex<CtrlSliderCursor>>) {
        self.cursor = Some(cursor);
    }

    /// Current background sequence frame index (`m_position`).
    pub const fn position_index(&self) -> i32 {
        self.position
    }

    /// Current elementary background frame dimensions `(bg_width, bg_height)`.
    pub const fn bg_dimensions(&self) -> (i32, i32) {
        (self.bg_width, self.bg_height)
    }

    /// Borrow the scaled bitmap, if initialized.
    pub const fn scaled_bitmap(&self) -> Option<&ScaledBitmap> {
        self.scaled_bmp.as_ref()
    }

    /// Update frame index when the observed `VarPercent` changes (`onUpdate`).
    pub fn on_update(&mut self) {
        let total = self.nb_horiz.saturating_mul(self.nb_vert);
        let position = if total > 0 {
            (self.variable.get() * ((total - 1) as f32)) as i32
        } else {
            0
        };
        if position == self.position {
            return;
        }
        self.position = position;
        self.notify_layout_auto();
    }

    /// Compute `(factor_x, factor_y)` resize ratios (`getResizeFactors`).
    pub fn get_resize_factors(&self) -> (f32, f32) {
        let Some(pos) = self.base.get_position() else {
            return (1.0, 1.0);
        };
        let factor_x = if self.width > 0 {
            (pos.get_width() as f32) / (self.width as f32)
        } else {
            1.0
        };
        let factor_y = if self.height > 0 {
            (pos.get_height() as f32) / (self.height as f32)
        } else {
            1.0
        };
        (factor_x, factor_y)
    }

    /// Compute elementary frame dimensions and rebuild `scaled_bmp` if needed (`setCurrentImage`).
    pub fn set_current_image(&mut self) {
        let Some(ref img_seq) = self.img_seq else {
            return;
        };
        if self.nb_horiz <= 0 || self.nb_vert <= 0 {
            return;
        }

        let (factor_x, factor_y) = self.get_resize_factors();
        self.bg_width = (((img_seq.get_width() + self.pad_horiz) as f32) * factor_x
            / (self.nb_horiz as f32)) as i32;
        self.bg_height = (((img_seq.get_height() + self.pad_vert) as f32) * factor_y
            / (self.nb_vert as f32)) as i32;

        let width = self.bg_width * self.nb_horiz - ((self.pad_horiz as f32) * factor_x) as i32;
        let height = self.bg_height * self.nb_vert - ((self.pad_vert as f32) * factor_y) as i32;

        let needs_rebuild = match &self.scaled_bmp {
            Some(bmp) => bmp.get_width() != width || bmp.get_height() != height,
            None => true,
        };
        if needs_rebuild {
            self.scaled_bmp = Some(ScaledBitmap::new(img_seq, width, height));
        }
    }
}

impl Drop for CtrlSliderBg {
    fn drop(&mut self) {
        if self.img_seq.is_some() {
            self.variable.del_observer(self.base.control_id());
        }
    }
}

impl CtrlGeneric for CtrlSliderBg {
    fn handle_event(&mut self, event: &EvtGeneric) {
        CtrlSliderBg::handle_event(self, event);
    }

    fn mouse_over(&self, x: i32, y: i32) -> bool {
        CtrlSliderBg::mouse_over(self, x, y)
    }

    fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        CtrlSliderBg::draw(self, image, x_dest, y_dest, w, h);
    }

    fn set_layout(&mut self, layout: Arc<dyn GenericLayout>, position: Position) -> VlcResult<()> {
        self.base.set_layout(layout, position)?;
        self.on_position_change();
        Ok(())
    }

    fn unset_layout(&mut self) -> VlcResult<()> {
        self.base.unset_layout()
    }

    fn get_position(&self) -> Option<&Position> {
        self.base.get_position()
    }

    fn on_resize(&mut self) {
        CtrlSliderBg::on_resize(self);
    }

    fn get_help_text(&self) -> &UString {
        self.base.get_help_text()
    }

    fn is_scrollable(&self) -> bool {
        true
    }

    fn is_visible(&self) -> bool {
        self.base.is_visible()
    }

    fn get_type(&self) -> &str {
        CTRL_SLIDER_BG_TYPE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockLayout {
        updates: Mutex<Vec<(u64, i32, i32, i32, i32)>>,
        captures: Mutex<Vec<u64>>,
        releases: Mutex<Vec<u64>>,
    }

    impl GenericLayout for MockLayout {
        fn on_control_update(
            &self,
            control_id: u64,
            width: i32,
            height: i32,
            x_offset: i32,
            y_offset: i32,
        ) {
            self.updates
                .lock()
                .unwrap()
                .push((control_id, width, height, x_offset, y_offset));
        }

        fn on_control_capture(&self, control_id: u64) {
            self.captures.lock().unwrap().push(control_id);
        }

        fn on_control_release(&self, control_id: u64) {
            self.releases.lock().unwrap().push(control_id);
        }

        fn get_window(&self) -> Option<Arc<dyn TopWindow>> {
            None
        }
    }

    fn linear_horizontal_curve() -> Bezier {
        Bezier::new(&[0.0, 100.0], &[10.0, 10.0], BezierFlag::CoordsBoth).unwrap()
    }

    #[test]
    fn cursor_fsm_drag_scroll_and_observer_lifecycle() {
        let var = VarPercent::new(0.0);
        var.set_step(0.1);
        let layout = Arc::new(MockLayout::default());
        let bmp_up = GenericBitmap::new(10, 10);
        let bmp_over = GenericBitmap::new(10, 10);
        let bmp_down = GenericBitmap::new(10, 10);

        {
            let mut cursor = CtrlSliderCursor::new(
                &bmp_up,
                &bmp_over,
                &bmp_down,
                linear_horizontal_curve(),
                var.clone(),
                None,
                "Seek",
                "Slider cursor",
            );
            assert_eq!(var.observer_count(), 1);
            assert_eq!(cursor.get_type(), "slider_cursor");
            assert!(cursor.is_scrollable());
            assert_eq!(cursor.get_tooltip_text().as_str(), "Seek");
            assert_eq!(cursor.fsm_state(), "up");
            assert_eq!(cursor.image_state(), CursorImageState::Up);

            cursor
                .set_layout(
                    Arc::clone(&layout) as Arc<dyn GenericLayout>,
                    Position::new(10, 20, 111, 31),
                )
                .unwrap();
            assert_eq!(cursor.last_cursor_rect(), Rect::new(5, 25, 10, 10));
            assert!(cursor.mouse_over(0, 10));
            assert!(!cursor.mouse_over(50, 10));

            cursor.handle_event(&EvtGeneric::new(EvtKind::MouseEnter));
            assert_eq!(cursor.fsm_state(), "over");
            assert_eq!(cursor.image_state(), CursorImageState::Over);

            cursor.handle_event(&EvtGeneric::new(EvtKind::MouseDown {
                x: 10,
                y: 30,
                button: MouseButton::Left,
            }));
            assert_eq!(cursor.fsm_state(), "down");
            assert_eq!(cursor.image_state(), CursorImageState::Down);
            assert_eq!(layout.captures.lock().unwrap().len(), 1);

            cursor.handle_event(&EvtGeneric::new(EvtKind::MouseMove { x: 60, y: 30 }));
            assert!((var.get() - 0.5).abs() < 0.02);

            cursor.handle_event(&EvtGeneric::new(EvtKind::MouseUp {
                x: 60,
                y: 30,
                button: MouseButton::Left,
            }));
            assert_eq!(cursor.fsm_state(), "over");
            assert_eq!(cursor.image_state(), CursorImageState::Up);
            assert_eq!(layout.releases.lock().unwrap().len(), 1);

            let prev = var.get();
            cursor.handle_event(&EvtGeneric::new(EvtKind::MouseScroll {
                x: 60,
                y: 30,
                direction: ScrollDirection::Up,
            }));
            assert!((var.get() - (prev + 0.1)).abs() < 1e-5);
        }

        assert_eq!(var.observer_count(), 0);
    }

    #[test]
    fn cursor_draw_clips_and_blits_active_image() {
        let var = VarPercent::new(0.5);
        let bmp = GenericBitmap::new(12, 8);
        let layout = Arc::new(MockLayout::default());
        let mut cursor = CtrlSliderCursor::new(
            &bmp,
            &bmp,
            &bmp,
            linear_horizontal_curve(),
            var,
            None,
            "",
            "",
        );
        cursor
            .set_layout(layout, Position::new(100, 50, 201, 61))
            .unwrap();

        let rect = cursor.last_cursor_rect();
        assert_eq!(rect, Rect::new(144, 56, 12, 8));

        let mut target = OSGraphics::new(300, 200);
        cursor.draw(&mut target, 140, 50, 10, 20);
        assert_eq!(target.draw_calls.len(), 1);
        assert_eq!(
            target.draw_calls[0],
            DrawBlit {
                source_id: cursor.current_image().id(),
                x_src: 0,
                y_src: 0,
                x_dest: 144,
                y_dest: 56,
                width: 6,
                height: 8,
            }
        );
    }

    #[test]
    fn bg_click_updates_variable_and_forwards_to_cursor() {
        let var = VarPercent::new(0.0);
        let bmp = GenericBitmap::new(8, 8);
        let layout = Arc::new(MockLayout::default());

        let cursor = Arc::new(Mutex::new(CtrlSliderCursor::new(
            &bmp,
            &bmp,
            &bmp,
            linear_horizontal_curve(),
            var.clone(),
            None,
            "",
            "",
        )));
        cursor
            .lock()
            .unwrap()
            .set_layout(
                Arc::clone(&layout) as Arc<dyn GenericLayout>,
                Position::new(10, 20, 111, 31),
            )
            .unwrap();

        let mut bg = CtrlSliderBg::new(
            linear_horizontal_curve(),
            var.clone(),
            4,
            None,
            1,
            1,
            0,
            0,
            None,
            "Slider bg",
        );
        assert_eq!(bg.get_type(), "slider_bg");
        assert!(bg.is_scrollable());
        bg.set_layout(
            Arc::clone(&layout) as Arc<dyn GenericLayout>,
            Position::new(10, 20, 111, 31),
        )
        .unwrap();
        bg.associate_cursor(Arc::clone(&cursor));

        assert!(bg.mouse_over(50, 11));
        assert!(!bg.mouse_over(50, 25));

        bg.handle_event(&EvtGeneric::new(EvtKind::MouseDown {
            x: 85,
            y: 30,
            button: MouseButton::Left,
        }));
        assert!((var.get() - 0.75).abs() < 0.02);
        assert_eq!(cursor.lock().unwrap().fsm_state(), "down");
        assert_eq!(
            cursor.lock().unwrap().image_state(),
            CursorImageState::Down
        );
    }

    #[test]
    fn bg_image_sequence_scaling_frame_selection_and_draw() {
        let var = VarPercent::new(0.5);
        let seq = GenericBitmap::new(40, 20);
        let layout = Arc::new(MockLayout::default());
        let mut bg = CtrlSliderBg::new(
            linear_horizontal_curve(),
            var.clone(),
            2,
            Some(seq),
            5,
            1,
            0,
            0,
            None,
            "",
        );
        assert_eq!(var.observer_count(), 1);
        assert_eq!(bg.position_index(), 2);

        bg.set_layout(layout, Position::new(0, 0, 101, 11)).unwrap();
        assert_eq!(bg.bg_dimensions(), (8, 20));
        assert_eq!(bg.scaled_bitmap().unwrap().get_width(), 40);
        assert_eq!(bg.scaled_bitmap().unwrap().get_height(), 20);

        let mut target = OSGraphics::new(100, 100);
        bg.draw(&mut target, 0, 0, 50, 50);
        assert_eq!(target.draw_calls.len(), 1);
        assert_eq!(target.draw_calls[0].x_src, 16);
        assert_eq!(target.draw_calls[0].y_src, 0);
        assert_eq!(target.draw_calls[0].width, 8);
        assert_eq!(target.draw_calls[0].height, 20);

        var.set(1.0);
        bg.on_update();
        assert_eq!(bg.position_index(), 4);
    }
}
