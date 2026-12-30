//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/kirigamiwheelhandler.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/kirigamiwheelhandler.cpp` (and `kirigamiwheelhandler.hpp`)
//! - Origin: KDE Kirigami `kirigami/src/wheelhandler.cpp` (commit `85ac5406`, adapted for VLC Qt UI)
//! - Copyright: 2019 Marco Martin <mart@kde.org>, 2021 Noah Davis <noahadvs@gmail.com>,
//!   VLC authors and VideoLAN
//! - License: LGPL-2.0-or-later / LGPL-2.1-or-later / GPL-2.0-or-later
//!
//! This module provides a self-contained pure-Rust implementation of
//! `Kirigami::KirigamiWheelEvent`, `Kirigami::WheelFilterItem`, and
//! `Kirigami::WheelHandler`, including smooth wheel scrolling, inertia
//! deceleration, page/horizontal modifier handling, scroll-bar rebinding,
//! keyboard navigation, and touch/mouse event filtering.

use std::collections::{HashMap, VecDeque};
use std::ops::{Add, Mul, Neg, Sub};

#[allow(unused_imports)]
use crate::prelude::*;

/// Default Qt `styleHints()->wheelScrollLines()` value.
pub const DEFAULT_WHEEL_SCROLL_LINES: i32 = 3;

/// Base pixel multiplier per scroll line (matches `QScrollArea` and `QTextEdit`).
pub const BASE_PIXEL_STEP_PER_LINE: f64 = 20.0;

/// Duration (ms) during which the overlay filter item intercepts wheel events.
pub const WHEEL_SCROLLING_DURATION_MS: u64 = 400;

/// Default smooth-scroll animation duration in milliseconds.
pub const DEFAULT_SCROLL_DURATION_MS: i32 = 200;

/// Angle delta units per standard mouse wheel notch (15 degrees * 8).
pub const WHEEL_DELTA_PER_STEP: f64 = 120.0;

/// Empirical velocity multiplier used for natural touchpad inertia scrolling.
pub const INERTIA_SPEED_FACTOR: f64 = 2.5;

/// Empirical deceleration in `px/s^2` (4000 * `INERTIA_SPEED_FACTOR`).
pub const INERTIA_DECELERATION: f64 = 4000.0 * INERTIA_SPEED_FACTOR;

/// Maximum queued wheel event history before dequeuing the oldest sample.
pub const MAX_INERTIA_SAMPLE_HISTORY: usize = 6;

/// Epsilon used by `q_fuzzy_is_null` / `q_fuzzy_compare` (1e-12 for `f64`).
pub const FUZZY_EPSILON: f64 = 1e-12;

/// Unique identifier for items within a [`QuickScene`].
pub type ItemId = u64;

/// Qt-compatible fuzzy zero check for `f64`.
#[inline]
pub fn q_fuzzy_is_null(v: f64) -> bool {
    v.abs() <= FUZZY_EPSILON
}

/// Qt-compatible fuzzy equality check for `f64`.
#[inline]
pub fn q_fuzzy_compare(p1: f64, p2: f64) -> bool {
    (p1 - p2).abs() * 1_000_000_000_000.0 <= p1.abs().min(p2.abs())
}

/// Clamps `val` to `[min, max]` safely (matching `qBound` without panicking if `min > max`).
#[inline]
pub fn q_bound(min: f64, val: f64, max: f64) -> f64 {
    if min > max {
        min
    } else {
        val.clamp(min, max)
    }
}

/// Integer 2D point (`QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub const fn is_null(self) -> bool {
        self.x == 0 && self.y == 0
    }

    pub const fn transposed(self) -> Self {
        Self { x: self.y, y: self.x }
    }

    pub const fn to_point_f(self) -> PointF {
        PointF {
            x: self.x as f64,
            y: self.y as f64,
        }
    }
}

/// Floating-point 2D point (`QPointF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PointF {
    pub x: f64,
    pub y: f64,
}

impl PointF {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn is_null(self) -> bool {
        q_fuzzy_is_null(self.x) && q_fuzzy_is_null(self.y)
    }

    pub const fn transposed(self) -> Self {
        Self { x: self.y, y: self.x }
    }
}

impl Add for PointF {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self {
            x: self.x + rhs.x,
            y: self.y + rhs.y,
        }
    }
}

impl Sub for PointF {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
        }
    }
}

impl Neg for PointF {
    type Output = Self;

    fn neg(self) -> Self::Output {
        Self {
            x: -self.x,
            y: -self.y,
        }
    }
}

impl Mul<f64> for PointF {
    type Output = Self;

    fn mul(self, rhs: f64) -> Self::Output {
        Self {
            x: self.x * rhs,
            y: self.y * rhs,
        }
    }
}

/// Mouse button bitmask (`Qt::MouseButtons`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MouseButtons(pub u32);

impl MouseButtons {
    pub const NO_BUTTON: Self = Self(0);
    pub const LEFT_BUTTON: Self = Self(0x0000_0001);
    pub const RIGHT_BUTTON: Self = Self(0x0000_0002);
    pub const MIDDLE_BUTTON: Self = Self(0x0000_0004);

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Keyboard modifier bitmask (`Qt::KeyboardModifiers`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct KeyboardModifiers(pub u32);

impl KeyboardModifiers {
    pub const NO_MODIFIER: Self = Self(0);
    pub const SHIFT_MODIFIER: Self = Self(0x0200_0000);
    pub const CONTROL_MODIFIER: Self = Self(0x0400_0000);
    pub const ALT_MODIFIER: Self = Self(0x0800_0000);
    pub const META_MODIFIER: Self = Self(0x1000_0000);

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn or(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// Same as `QXcbWindow` (`Qt::AltModifier`).
pub const DEFAULT_HORIZONTAL_SCROLL_MODIFIERS: KeyboardModifiers = KeyboardModifiers::ALT_MODIFIER;

/// Same as `QScrollBar` / `QAbstractSlider` (`Qt::ControlModifier | Qt::ShiftModifier`).
pub const DEFAULT_PAGE_SCROLL_MODIFIERS: KeyboardModifiers =
    KeyboardModifiers::CONTROL_MODIFIER.or(KeyboardModifiers::SHIFT_MODIFIER);

/// Origin of a synthesized or hardware mouse/wheel event (`Qt::MouseEventSource`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MouseEventSource {
    #[default]
    MouseEventNotSynthesized,
    MouseEventSynthesizedBySystem,
    MouseEventSynthesizedByQt,
    MouseEventSynthesizedByApplication,
}

/// Scroll gesture phase (`Qt::ScrollPhase`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScrollPhase {
    #[default]
    NoScrollPhase,
    ScrollBegin,
    ScrollUpdate,
    ScrollEnd,
    ScrollMomentum,
}

/// Key codes handled when `key_navigation_enabled` is `true` (`Qt::Key`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KeyCode {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    Other(u32),
}

/// Native Qt wheel event payload (`QWheelEvent`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WheelEvent {
    pub position: PointF,
    pub global_position: PointF,
    pub pixel_delta: Point,
    pub angle_delta: Point,
    pub buttons: MouseButtons,
    pub modifiers: KeyboardModifiers,
    pub phase: ScrollPhase,
    pub inverted: bool,
    pub source: MouseEventSource,
    pub timestamp_ms: u64,
}

impl WheelEvent {
    pub fn is_end_event(&self) -> bool {
        self.phase == ScrollPhase::ScrollEnd
    }
}

/// Mouse event payload (`QMouseEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MouseEvent {
    pub source: MouseEventSource,
    pub buttons: MouseButtons,
    pub modifiers: KeyboardModifiers,
}

/// Key event payload (`QKeyEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct KeyEvent {
    pub key: KeyCode,
    pub modifiers: KeyboardModifiers,
}

/// Event union passed to [`WheelHandler::event_filter`].
#[derive(Debug, Clone, PartialEq)]
pub enum QuickEvent {
    Wheel(WheelEvent),
    TouchBegin,
    TouchEnd,
    MouseButtonPress(MouseEvent),
    MouseMove(MouseEvent),
    MouseButtonRelease(MouseEvent),
    HoverEnter,
    HoverMove,
    KeyPress(KeyEvent),
    KeyRelease(KeyEvent),
    Other,
}

/// Describes the mouse wheel event exposed to QML (`Kirigami::KirigamiWheelEvent`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct KirigamiWheelEvent {
    m_x: f64,
    m_y: f64,
    m_angle_delta: PointF,
    m_pixel_delta: PointF,
    m_buttons: MouseButtons,
    m_modifiers: KeyboardModifiers,
    m_inverted: bool,
    m_accepted: bool,
}

impl KirigamiWheelEvent {
    pub fn new() -> Self {
        Self::default()
    }

    /// Initializes all fields from an incoming [`WheelEvent`].
    pub fn initialize_from_event(&mut self, event: &WheelEvent) {
        self.m_x = event.position.x;
        self.m_y = event.position.y;
        self.m_angle_delta = event.angle_delta.to_point_f();
        self.m_pixel_delta = event.pixel_delta.to_point_f();
        self.m_buttons = event.buttons;
        self.m_modifiers = event.modifiers;
        self.m_accepted = false;
        self.m_inverted = event.inverted;
    }

    pub fn x(&self) -> f64 {
        self.m_x
    }

    pub fn y(&self) -> f64 {
        self.m_y
    }

    pub fn angle_delta(&self) -> PointF {
        self.m_angle_delta
    }

    pub fn pixel_delta(&self) -> PointF {
        self.m_pixel_delta
    }

    pub fn buttons(&self) -> i32 {
        self.m_buttons.bits() as i32
    }

    pub fn modifiers(&self) -> i32 {
        self.m_modifiers.bits() as i32
    }

    pub fn inverted(&self) -> bool {
        self.m_inverted
    }

    pub fn is_accepted(&self) -> bool {
        self.m_accepted
    }

    pub fn set_accepted(&mut self, accepted: bool) {
        self.m_accepted = accepted;
    }
}

/// Overlay item stacked above the Flickable's `contentItem` (`Kirigami::WheelFilterItem`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WheelFilterItem {
    pub parent_item: Option<ItemId>,
    pub stacked_after: Option<ItemId>,
    pub enabled: bool,
    pub width: f64,
    pub height: f64,
}

impl WheelFilterItem {
    pub fn new(parent: Option<ItemId>) -> Self {
        Self {
            parent_item: parent,
            stacked_after: None,
            enabled: false,
            width: 0.0,
            height: 0.0,
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn set_parent_item(&mut self, parent: Option<ItemId>) {
        self.parent_item = parent;
    }

    pub fn stack_after(&mut self, item: Option<ItemId>) {
        self.stacked_after = item;
    }

    pub fn set_width(&mut self, width: f64) {
        self.width = width;
    }

    pub fn set_height(&mut self, height: f64) {
        self.height = height;
    }
}

/// Easing curve type (`QEasingCurve::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EasingCurve {
    #[default]
    Linear,
    OutCubic,
    OutQuad,
}

impl EasingCurve {
    /// Evaluates the easing function for normalized progress `t` in `[0.0, 1.0]`.
    pub fn value_for_progress(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::OutCubic => {
                let u = 1.0 - t;
                1.0 - u * u * u
            }
            Self::OutQuad => t * (2.0 - t),
        }
    }
}

/// Animation state (`QAbstractAnimation::State`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AnimationState {
    #[default]
    Stopped,
    Paused,
    Running,
}

/// Animation deletion policy (`QAbstractAnimation::DeletionPolicy`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DeletionPolicy {
    #[default]
    KeepWhenStopped,
    DeleteWhenStopped,
}

/// Property animation state (`QPropertyAnimation`).
#[derive(Debug, Clone, PartialEq)]
pub struct PropertyAnimation {
    pub target_object: Option<ItemId>,
    pub property_name: &'static str,
    pub easing_curve: EasingCurve,
    pub state: AnimationState,
    pub duration_ms: i32,
    pub start_value: f64,
    pub end_value: f64,
    pub deletion_policy: DeletionPolicy,
}

impl PropertyAnimation {
    pub const fn new(target_object: Option<ItemId>, property_name: &'static str) -> Self {
        Self {
            target_object,
            property_name,
            easing_curve: EasingCurve::Linear,
            state: AnimationState::Stopped,
            duration_ms: 0,
            start_value: 0.0,
            end_value: 0.0,
            deletion_policy: DeletionPolicy::KeepWhenStopped,
        }
    }

    pub fn set_easing_curve(&mut self, curve: EasingCurve) {
        self.easing_curve = curve;
    }

    pub fn set_target_object(&mut self, target: Option<ItemId>) {
        self.target_object = target;
    }

    pub fn target_object(&self) -> Option<ItemId> {
        self.target_object
    }

    pub fn set_duration(&mut self, duration_ms: i32) {
        self.duration_ms = duration_ms;
    }

    pub fn duration(&self) -> i32 {
        self.duration_ms
    }

    pub fn set_start_value(&mut self, value: f64) {
        self.start_value = value;
    }

    pub fn set_end_value(&mut self, value: f64) {
        self.end_value = value;
    }

    pub fn end_value(&self) -> f64 {
        self.end_value
    }

    pub fn state(&self) -> AnimationState {
        self.state
    }

    pub fn start(&mut self, policy: DeletionPolicy) {
        self.deletion_policy = policy;
        self.state = AnimationState::Running;
    }

    pub fn stop(&mut self) {
        self.state = AnimationState::Stopped;
    }

    /// Interpolates the animated property value at `elapsed_ms`.
    pub fn sample_at(&self, elapsed_ms: f64) -> f64 {
        if self.duration_ms <= 0 {
            return self.end_value;
        }
        let progress = (elapsed_ms / self.duration_ms as f64).clamp(0.0, 1.0);
        let eased = self.easing_curve.value_for_progress(progress);
        self.start_value + (self.end_value - self.start_value) * eased
    }
}

/// Property storage for a `QQuickItem` / `QObject` in [`QuickScene`].
#[derive(Debug, Clone, PartialEq)]
pub struct QuickItem {
    pub id: ItemId,
    pub class_name: String,
    pub inherited_classes: Vec<String>,
    pub enabled: bool,
    pub parent: Option<ItemId>,
    pub children: Vec<ItemId>,
    pub width: f64,
    pub height: f64,
    pub content_width: f64,
    pub content_height: f64,
    pub content_x: f64,
    pub content_y: f64,
    pub top_margin: f64,
    pub bottom_margin: f64,
    pub left_margin: f64,
    pub right_margin: f64,
    pub origin_x: f64,
    pub origin_y: f64,
    pub pixel_aligned: bool,
    pub interactive: bool,
    pub content_item: Option<ItemId>,
    pub vertical_scroll_bar: Option<ItemId>,
    pub horizontal_scroll_bar: Option<ItemId>,
    pub installed_event_filter: bool,
}

impl QuickItem {
    pub fn new(id: ItemId, class_name: impl Into<String>) -> Self {
        let class_name = class_name.into();
        Self {
            id,
            class_name,
            inherited_classes: Vec::new(),
            enabled: true,
            parent: None,
            children: Vec::new(),
            width: 0.0,
            height: 0.0,
            content_width: 0.0,
            content_height: 0.0,
            content_x: 0.0,
            content_y: 0.0,
            top_margin: 0.0,
            bottom_margin: 0.0,
            left_margin: 0.0,
            right_margin: 0.0,
            origin_x: 0.0,
            origin_y: 0.0,
            pixel_aligned: false,
            interactive: false,
            content_item: None,
            vertical_scroll_bar: None,
            horizontal_scroll_bar: None,
            installed_event_filter: false,
        }
    }

    pub fn inherits(&self, type_name: &str) -> bool {
        self.class_name == type_name || self.inherited_classes.iter().any(|c| c == type_name)
    }

    pub fn set_real_property(&mut self, name: &str, value: f64) {
        match name {
            "contentX" => self.content_x = value,
            "contentY" => self.content_y = value,
            "contentWidth" => self.content_width = value,
            "contentHeight" => self.content_height = value,
            "topMargin" => self.top_margin = value,
            "bottomMargin" => self.bottom_margin = value,
            "leftMargin" => self.left_margin = value,
            "rightMargin" => self.right_margin = value,
            "originX" => self.origin_x = value,
            "originY" => self.origin_y = value,
            "width" => self.width = value,
            "height" => self.height = value,
            _ => {}
        }
    }
}

/// Minimal scene graph modeling `QQuickItem`, `QQuickWindow`, and `QGuiApplication` state.
#[derive(Debug, Clone)]
pub struct QuickScene {
    items: HashMap<ItemId, QuickItem>,
    next_id: ItemId,
    pub platform_name: String,
    pub device_pixel_ratio: f64,
    pub refresh_rate: f64,
    pub wheel_scroll_lines: i32,
}

impl Default for QuickScene {
    fn default() -> Self {
        Self::new()
    }
}

impl QuickScene {
    pub fn new() -> Self {
        Self {
            items: HashMap::new(),
            next_id: 1,
            platform_name: String::from("wayland"),
            device_pixel_ratio: 1.0,
            refresh_rate: 60.0,
            wheel_scroll_lines: DEFAULT_WHEEL_SCROLL_LINES,
        }
    }

    pub fn add_item(&mut self, mut item: QuickItem) -> ItemId {
        let id = self.next_id;
        self.next_id += 1;
        item.id = id;
        if let Some(parent_id) = item.parent {
            if let Some(parent) = self.items.get_mut(&parent_id) {
                parent.children.push(id);
            }
        }
        self.items.insert(id, item);
        id
    }

    pub fn get(&self, id: ItemId) -> Option<&QuickItem> {
        self.items.get(&id)
    }

    pub fn get_mut(&mut self, id: ItemId) -> Option<&mut QuickItem> {
        self.items.get_mut(&id)
    }

    pub fn set_parent(&mut self, child_id: ItemId, new_parent: Option<ItemId>) {
        let old_parent = self.items.get(&child_id).and_then(|c| c.parent);
        if let Some(old_pid) = old_parent {
            if let Some(old_p) = self.items.get_mut(&old_pid) {
                old_p.children.retain(|&id| id != child_id);
            }
        }
        if let Some(new_pid) = new_parent {
            if let Some(new_p) = self.items.get_mut(&new_pid) {
                if !new_p.children.contains(&child_id) {
                    new_p.children.push(child_id);
                }
            }
        }
        if let Some(child) = self.items.get_mut(&child_id) {
            child.parent = new_parent;
        }
    }
}

/// Signals and diagnostics emitted by [`WheelHandler`].
#[derive(Debug, Clone, PartialEq)]
pub enum WheelHandlerSignal {
    TargetChanged,
    VerticalStepSizeChanged,
    HorizontalStepSizeChanged,
    PageScrollModifiersChanged,
    FilterMouseEventsChanged,
    KeyNavigationEnabledChanged,
    BlockTargetWheelChanged,
    ScrollFlickableTargetChanged,
    ScaleFactorChanged,
    SmoothScrollChanged,
    DurationChanged,
    Wheel(KirigamiWheelEvent),
    QmlWarning(String),
}

/// Pure-Rust port of `Kirigami::WheelHandler` (and `DummyFlickableScrollHandler`).
#[derive(Debug, Clone)]
pub struct WheelHandler {
    // DummyFlickableScrollHandler properties
    m_scale_factor: f64,
    m_duration: i32,
    m_smooth_scroll: bool,

    // Target & discovered QQuickItem bindings
    m_parent: Option<ItemId>,
    m_flickable: Option<ItemId>,
    m_vertical_scroll_bar: Option<ItemId>,
    m_horizontal_scroll_bar: Option<ItemId>,
    m_scroll_view: Option<ItemId>,
    m_vertical_changed_connected: Option<ItemId>,
    m_horizontal_changed_connected: Option<ItemId>,
    m_parent_changed_connected: bool,

    m_filter_item: WheelFilterItem,

    // Step sizes & modifiers
    m_default_pixel_step_size: f64,
    m_vertical_step_size: f64,
    m_horizontal_step_size: f64,
    m_explicit_v_step_size: bool,
    m_explicit_h_step_size: bool,
    m_wheel_scrolling: bool,
    m_wheel_scrolling_timer_active: bool,
    m_wheel_scrolling_duration_ms: u64,
    m_filter_mouse_events: bool,
    m_key_navigation_enabled: bool,
    m_block_target_wheel: bool,
    m_scroll_flickable_target: bool,
    m_page_scroll_modifiers: KeyboardModifiers,

    // Event state & inertia ring buffer
    m_kirigami_wheel_event: KirigamiWheelEvent,
    m_wheel_events: VecDeque<Point>,
    m_timestamps: VecDeque<u64>,

    // Smooth scrolling
    m_has_engine: bool,
    m_x_scroll_animation: PropertyAnimation,
    m_y_scroll_animation: PropertyAnimation,
    m_x_inertia_scroll_animation: PropertyAnimation,
    m_y_inertia_scroll_animation: PropertyAnimation,
    m_was_touched: bool,

    // Recorded signals for deterministic inspection
    signals: Vec<WheelHandlerSignal>,
}

impl Default for WheelHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl WheelHandler {
    /// Constructs a `WheelHandler` with defaults matching `WheelHandler::WheelHandler(QObject *)`.
    pub fn new() -> Self {
        let default_step = BASE_PIXEL_STEP_PER_LINE * DEFAULT_WHEEL_SCROLL_LINES as f64;
        let mut x_scroll = PropertyAnimation::new(None, "contentX");
        x_scroll.set_easing_curve(EasingCurve::OutCubic);
        let mut y_scroll = PropertyAnimation::new(None, "contentY");
        y_scroll.set_easing_curve(EasingCurve::OutCubic);
        let mut x_inertia = PropertyAnimation::new(None, "contentX");
        x_inertia.set_easing_curve(EasingCurve::OutQuad);
        let mut y_inertia = PropertyAnimation::new(None, "contentY");
        y_inertia.set_easing_curve(EasingCurve::OutQuad);

        Self {
            m_scale_factor: 1.0,
            m_duration: DEFAULT_SCROLL_DURATION_MS,
            m_smooth_scroll: true,
            m_parent: None,
            m_flickable: None,
            m_vertical_scroll_bar: None,
            m_horizontal_scroll_bar: None,
            m_scroll_view: None,
            m_vertical_changed_connected: None,
            m_horizontal_changed_connected: None,
            m_parent_changed_connected: false,
            m_filter_item: WheelFilterItem::new(None),
            m_default_pixel_step_size: default_step,
            m_vertical_step_size: default_step,
            m_horizontal_step_size: default_step,
            m_explicit_v_step_size: false,
            m_explicit_h_step_size: false,
            m_wheel_scrolling: false,
            m_wheel_scrolling_timer_active: false,
            m_wheel_scrolling_duration_ms: WHEEL_SCROLLING_DURATION_MS,
            m_filter_mouse_events: false,
            m_key_navigation_enabled: false,
            m_block_target_wheel: false,
            m_scroll_flickable_target: true,
            m_page_scroll_modifiers: DEFAULT_PAGE_SCROLL_MODIFIERS,
            m_kirigami_wheel_event: KirigamiWheelEvent::new(),
            m_wheel_events: VecDeque::new(),
            m_timestamps: VecDeque::new(),
            m_has_engine: false,
            m_x_scroll_animation: x_scroll,
            m_y_scroll_animation: y_scroll,
            m_x_inertia_scroll_animation: x_inertia,
            m_y_inertia_scroll_animation: y_inertia,
            m_was_touched: false,
            signals: Vec::new(),
        }
    }

    pub fn drain_signals(&mut self) -> Vec<WheelHandlerSignal> {
        std::mem::take(&mut self.signals)
    }

    pub fn signals(&self) -> &[WheelHandlerSignal] {
        &self.signals
    }

    pub fn filter_item(&self) -> &WheelFilterItem {
        &self.m_filter_item
    }

    pub fn target(&self) -> Option<ItemId> {
        self.m_flickable
    }

    pub fn set_parent(&mut self, parent: Option<ItemId>) {
        self.m_parent = parent;
    }

    /// Sets the target `QQuickFlickable` item and rebinds scrollbars and animations.
    pub fn set_target(&mut self, scene: &mut QuickScene, target: Option<ItemId>) {
        if self.m_flickable == target {
            return;
        }

        if let Some(tid) = target {
            let is_flickable = scene
                .get(tid)
                .map(|item| item.inherits("QQuickFlickable"))
                .unwrap_or(false);
            if !is_flickable {
                self.signals.push(WheelHandlerSignal::QmlWarning(
                    String::from("target must be a QQuickFlickable"),
                ));
                return;
            }
        }

        if let Some(old_id) = self.m_flickable {
            if let Some(old_item) = scene.get_mut(old_id) {
                old_item.installed_event_filter = false;
            }
            self.m_parent_changed_connected = false;
        }

        self.m_flickable = target;
        self.m_filter_item.set_parent_item(target);

        if self.m_x_scroll_animation.target_object().is_some() {
            self.m_x_scroll_animation.stop();
        }
        self.m_x_scroll_animation.set_target_object(target);

        if self.m_y_scroll_animation.target_object().is_some() {
            self.m_y_scroll_animation.stop();
        }
        self.m_y_scroll_animation.set_target_object(target);

        if self.m_y_inertia_scroll_animation.target_object().is_some() {
            self.m_y_inertia_scroll_animation.stop();
        }
        self.m_y_inertia_scroll_animation.set_target_object(target);

        if self.m_x_inertia_scroll_animation.target_object().is_some() {
            self.m_x_inertia_scroll_animation.stop();
        }
        self.m_x_inertia_scroll_animation.set_target_object(target);

        if let Some(tid) = target {
            if let Some(item) = scene.get_mut(tid) {
                item.installed_event_filter = true;
                self.m_filter_item.stack_after(item.content_item);
                self.m_filter_item.set_width(item.width);
                self.m_filter_item.set_height(item.height);
            }
        }

        self.rebind_scroll_bars(scene);
        self.signals.push(WheelHandlerSignal::TargetChanged);
    }

    /// Synchronizes `WheelFilterItem` size when the target `Flickable` resizes.
    pub fn sync_target_dimensions(&mut self, scene: &QuickScene) {
        if let Some(tid) = self.m_flickable {
            if let Some(item) = scene.get(tid) {
                self.m_filter_item.set_width(item.width);
                self.m_filter_item.set_height(item.height);
            }
        }
    }

    /// Discovers attached scrollbars on the target `Flickable` or parent `ScrollView`
    /// (`WheelHandler::_k_rebindScrollBars`).
    pub fn rebind_scroll_bars(&mut self, scene: &mut QuickScene) {
        #[derive(Default)]
        struct ScrollBarAttached {
            attached: Option<ItemId>,
            vertical: Option<ItemId>,
            horizontal: Option<ItemId>,
        }

        let mut attached_to_flickable = ScrollBarAttached::default();
        let mut attached_to_scroll_view = ScrollBarAttached::default();

        if let Some(flickable_id) = self.m_flickable {
            let (flickable_children, flickable_parent) = match scene.get(flickable_id) {
                Some(item) => (item.children.clone(), item.parent),
                None => (Vec::new(), None),
            };

            for child_id in flickable_children {
                if let Some(child) = scene.get(child_id) {
                    if child.inherits("QQuickScrollBarAttached") {
                        attached_to_flickable.attached = Some(child_id);
                        attached_to_flickable.vertical = child.vertical_scroll_bar;
                        attached_to_flickable.horizontal = child.horizontal_scroll_bar;
                        break;
                    }
                }
            }

            if let Some(sv_id) = self.m_scroll_view {
                if Some(sv_id) != flickable_parent {
                    if let Some(sv) = scene.get_mut(sv_id) {
                        sv.installed_event_filter = false;
                    }
                }
            }

            if let Some(parent_id) = flickable_parent {
                let is_scroll_view = scene
                    .get(parent_id)
                    .map(|p| p.inherits("QQuickScrollView"))
                    .unwrap_or(false);
                if is_scroll_view {
                    if self.m_scroll_view != Some(parent_id) {
                        self.m_scroll_view = Some(parent_id);
                        if let Some(sv) = scene.get_mut(parent_id) {
                            sv.installed_event_filter = true;
                        }
                    }
                    let siblings = scene
                        .get(parent_id)
                        .map(|sv| sv.children.clone())
                        .unwrap_or_default();
                    for child_id in siblings {
                        if let Some(child) = scene.get(child_id) {
                            if child.inherits("QQuickScrollBarAttached") {
                                attached_to_scroll_view.attached = Some(child_id);
                                attached_to_scroll_view.vertical = child.vertical_scroll_bar;
                                attached_to_scroll_view.horizontal = child.horizontal_scroll_bar;
                                break;
                            }
                        }
                    }
                }
            }
        }

        // Prefer Flickable scrollbars over ScrollView scrollbars.
        let (v_attached, v_bar) = if attached_to_flickable.vertical.is_some() {
            (attached_to_flickable.attached, attached_to_flickable.vertical)
        } else if attached_to_scroll_view.vertical.is_some() {
            (attached_to_scroll_view.attached, attached_to_scroll_view.vertical)
        } else {
            (None, None)
        };

        let (h_attached, h_bar) = if attached_to_flickable.horizontal.is_some() {
            (attached_to_flickable.attached, attached_to_flickable.horizontal)
        } else if attached_to_scroll_view.horizontal.is_some() {
            (attached_to_scroll_view.attached, attached_to_scroll_view.horizontal)
        } else {
            (None, None)
        };

        if self.m_flickable.is_some() {
            if attached_to_flickable.horizontal.is_some() && attached_to_flickable.vertical.is_some() {
                self.m_parent_changed_connected = false;
            } else {
                self.m_parent_changed_connected = true;
            }
        }

        if self.m_vertical_scroll_bar != v_bar {
            if let Some(old_v) = self.m_vertical_scroll_bar {
                if let Some(item) = scene.get_mut(old_v) {
                    item.installed_event_filter = false;
                }
            }
            self.m_vertical_changed_connected = None;
            self.m_vertical_scroll_bar = v_bar;
            if let Some(new_v) = v_bar {
                if let Some(item) = scene.get_mut(new_v) {
                    item.installed_event_filter = true;
                }
                self.m_vertical_changed_connected = v_attached;
            }
        }

        if self.m_horizontal_scroll_bar != h_bar {
            if let Some(old_h) = self.m_horizontal_scroll_bar {
                if let Some(item) = scene.get_mut(old_h) {
                    item.installed_event_filter = false;
                }
            }
            self.m_horizontal_changed_connected = None;
            self.m_horizontal_scroll_bar = h_bar;
            if let Some(new_h) = h_bar {
                if let Some(item) = scene.get_mut(new_h) {
                    item.installed_event_filter = true;
                }
                self.m_horizontal_changed_connected = h_attached;
            }
        }
    }

    pub fn vertical_scroll_bar(&self) -> Option<ItemId> {
        self.m_vertical_scroll_bar
    }

    pub fn horizontal_scroll_bar(&self) -> Option<ItemId> {
        self.m_horizontal_scroll_bar
    }

    pub fn scroll_view(&self) -> Option<ItemId> {
        self.m_scroll_view
    }

    pub fn is_parent_changed_connected(&self) -> bool {
        self.m_parent_changed_connected
    }

    /// Recomputes default pixel step sizes from `scroll_lines` and `scaleFactor`.
    pub fn adjust_step_sizes(&mut self, scroll_lines: i32) {
        self.m_default_pixel_step_size =
            BASE_PIXEL_STEP_PER_LINE * scroll_lines as f64 * self.m_scale_factor;
        if !self.m_explicit_v_step_size
            && self.m_vertical_step_size != self.m_default_pixel_step_size
        {
            self.m_vertical_step_size = self.m_default_pixel_step_size;
            self.signals.push(WheelHandlerSignal::VerticalStepSizeChanged);
        }
        if !self.m_explicit_h_step_size
            && self.m_horizontal_step_size != self.m_default_pixel_step_size
        {
            self.m_horizontal_step_size = self.m_default_pixel_step_size;
            self.signals.push(WheelHandlerSignal::HorizontalStepSizeChanged);
        }
    }

    pub fn scale_factor(&self) -> f64 {
        self.m_scale_factor
    }

    pub fn set_scale_factor(&mut self, scale_factor: f64, scroll_lines: i32) {
        if q_fuzzy_compare(self.m_scale_factor, scale_factor) {
            return;
        }
        self.m_scale_factor = scale_factor;
        self.signals.push(WheelHandlerSignal::ScaleFactorChanged);
        self.adjust_step_sizes(scroll_lines);
    }

    pub fn smooth_scroll(&self) -> bool {
        self.m_smooth_scroll
    }

    pub fn set_smooth_scroll(&mut self, smooth: bool) {
        if self.m_smooth_scroll == smooth {
            return;
        }
        self.m_smooth_scroll = smooth;
        self.signals.push(WheelHandlerSignal::SmoothScrollChanged);
    }

    pub fn duration(&self) -> i32 {
        self.m_duration
    }

    pub fn set_duration(&mut self, duration_ms: i32) {
        if self.m_duration == duration_ms {
            return;
        }
        self.m_duration = duration_ms;
        self.signals.push(WheelHandlerSignal::DurationChanged);
    }

    pub fn vertical_step_size(&self) -> f64 {
        self.m_vertical_step_size
    }

    pub fn set_vertical_step_size(&mut self, step_size: f64) {
        self.m_explicit_v_step_size = true;
        if q_fuzzy_compare(self.m_vertical_step_size, step_size) {
            return;
        }
        // Mimic the behavior of QQuickScrollBar when stepSize is 0
        if q_fuzzy_is_null(step_size) {
            self.reset_vertical_step_size();
            return;
        }
        self.m_vertical_step_size = step_size;
        self.signals.push(WheelHandlerSignal::VerticalStepSizeChanged);
    }

    pub fn reset_vertical_step_size(&mut self) {
        self.m_explicit_v_step_size = false;
        if q_fuzzy_compare(self.m_vertical_step_size, self.m_default_pixel_step_size) {
            return;
        }
        self.m_vertical_step_size = self.m_default_pixel_step_size;
        self.signals.push(WheelHandlerSignal::VerticalStepSizeChanged);
    }

    pub fn horizontal_step_size(&self) -> f64 {
        self.m_horizontal_step_size
    }

    pub fn set_horizontal_step_size(&mut self, step_size: f64) {
        self.m_explicit_h_step_size = true;
        if q_fuzzy_compare(self.m_horizontal_step_size, step_size) {
            return;
        }
        // Mimic the behavior of QQuickScrollBar when stepSize is 0
        if q_fuzzy_is_null(step_size) {
            self.reset_horizontal_step_size();
            return;
        }
        self.m_horizontal_step_size = step_size;
        self.signals.push(WheelHandlerSignal::HorizontalStepSizeChanged);
    }

    pub fn reset_horizontal_step_size(&mut self) {
        self.m_explicit_h_step_size = false;
        if q_fuzzy_compare(self.m_horizontal_step_size, self.m_default_pixel_step_size) {
            return;
        }
        self.m_horizontal_step_size = self.m_default_pixel_step_size;
        self.signals.push(WheelHandlerSignal::HorizontalStepSizeChanged);
    }

    pub fn page_scroll_modifiers(&self) -> KeyboardModifiers {
        self.m_page_scroll_modifiers
    }

    pub fn set_page_scroll_modifiers(&mut self, modifiers: KeyboardModifiers) {
        if self.m_page_scroll_modifiers == modifiers {
            return;
        }
        self.m_page_scroll_modifiers = modifiers;
        self.signals.push(WheelHandlerSignal::PageScrollModifiersChanged);
    }

    pub fn reset_page_scroll_modifiers(&mut self) {
        self.set_page_scroll_modifiers(DEFAULT_PAGE_SCROLL_MODIFIERS);
    }

    pub fn filter_mouse_events(&self) -> bool {
        self.m_filter_mouse_events
    }

    pub fn set_filter_mouse_events(&mut self, enabled: bool) {
        if self.m_filter_mouse_events == enabled {
            return;
        }
        self.m_filter_mouse_events = enabled;
        self.signals.push(WheelHandlerSignal::FilterMouseEventsChanged);
    }

    pub fn key_navigation_enabled(&self) -> bool {
        self.m_key_navigation_enabled
    }

    pub fn set_key_navigation_enabled(&mut self, enabled: bool) {
        if self.m_key_navigation_enabled == enabled {
            return;
        }
        self.m_key_navigation_enabled = enabled;
        self.signals.push(WheelHandlerSignal::KeyNavigationEnabledChanged);
    }

    pub fn block_target_wheel(&self) -> bool {
        self.m_block_target_wheel
    }

    pub fn set_block_target_wheel(&mut self, block: bool) {
        if self.m_block_target_wheel == block {
            return;
        }
        self.m_block_target_wheel = block;
        self.signals.push(WheelHandlerSignal::BlockTargetWheelChanged);
    }

    pub fn scroll_flickable_target(&self) -> bool {
        self.m_scroll_flickable_target
    }

    pub fn set_scroll_flickable_target(&mut self, scroll_target: bool) {
        if self.m_scroll_flickable_target == scroll_target {
            return;
        }
        self.m_scroll_flickable_target = scroll_target;
        self.signals.push(WheelHandlerSignal::ScrollFlickableTargetChanged);
    }

    pub fn has_engine(&self) -> bool {
        self.m_has_engine
    }

    pub fn set_has_engine(&mut self, has_engine: bool) {
        self.m_has_engine = has_engine;
    }

    /// `QQmlParserStatus::classBegin()` equivalent: enables smooth-scrolling engine context.
    pub fn class_begin(&mut self, has_qml_engine: bool) {
        self.m_has_engine = has_qml_engine;
    }

    /// `QQmlParserStatus::componentComplete()` equivalent: auto-binds parent Flickable if unset.
    pub fn component_complete(&mut self, scene: &mut QuickScene) {
        if self.m_flickable.is_none() {
            if let Some(parent_id) = self.m_parent {
                if let Some(parent) = scene.get(parent_id) {
                    if parent.inherits("QQuickFlickable") {
                        self.set_target(scene, Some(parent_id));
                    }
                }
            }
        }
    }

    pub fn is_scrolling(&self) -> bool {
        self.m_wheel_scrolling
    }

    pub fn is_wheel_scrolling_timer_active(&self) -> bool {
        self.m_wheel_scrolling_timer_active
    }

    pub fn wheel_scrolling_duration_ms(&self) -> u64 {
        self.m_wheel_scrolling_duration_ms
    }

    /// Updates wheel-scrolling overlay state (`WheelHandler::setScrolling`).
    pub fn set_scrolling(&mut self, scrolling: bool) {
        if self.m_wheel_scrolling == scrolling {
            if self.m_wheel_scrolling {
                self.m_wheel_scrolling_timer_active = true;
            }
            return;
        }
        self.m_wheel_scrolling = scrolling;
        self.m_filter_item.set_enabled(self.m_wheel_scrolling);
        if scrolling {
            self.m_wheel_scrolling_timer_active = true;
        }
    }

    /// Called when the 400ms single-shot `m_wheelScrollingTimer` expires.
    pub fn on_wheel_scrolling_timeout(&mut self) {
        self.m_wheel_scrolling_timer_active = false;
        self.set_scrolling(false);
    }

    pub fn x_scroll_animation(&self) -> &PropertyAnimation {
        &self.m_x_scroll_animation
    }

    pub fn y_scroll_animation(&self) -> &PropertyAnimation {
        &self.m_y_scroll_animation
    }

    pub fn x_inertia_scroll_animation(&self) -> &PropertyAnimation {
        &self.m_x_inertia_scroll_animation
    }

    pub fn y_inertia_scroll_animation(&self) -> &PropertyAnimation {
        &self.m_y_inertia_scroll_animation
    }

    /// Computes and launches constant-deceleration `OutQuad` inertia animations
    /// from the queued touchpad wheel samples (`WheelHandler::startInertiaScrolling`).
    pub fn start_inertia_scrolling(&mut self, scene: &QuickScene) {
        let Some(flickable_id) = self.m_flickable else {
            return;
        };
        let Some(flickable) = scene.get(flickable_id) else {
            return;
        };
        if self.m_timestamps.is_empty() {
            return;
        }

        let min_extent = PointF::new(flickable.left_margin, flickable.top_margin)
            - PointF::new(flickable.origin_x, flickable.origin_y);
        let max_extent = PointF::new(flickable.width, flickable.height)
            - (PointF::new(flickable.content_width, flickable.content_height)
                + PointF::new(flickable.right_margin, flickable.bottom_margin)
                + PointF::new(flickable.origin_x, flickable.origin_y));

        let mut total_delta = PointF::new(0.0, 0.0);
        for delta in &self.m_wheel_events {
            total_delta = total_delta + delta.to_point_f();
        }
        let first_ts = *self.m_timestamps.front().unwrap_or(&0);
        let last_ts = *self.m_timestamps.back().unwrap_or(&0);
        let elapsed = last_ts.saturating_sub(first_ts).max(1) as f64;

        let vel = (-total_delta * (1000.0 / elapsed)) * INERTIA_SPEED_FACTOR;
        let start_value = PointF::new(flickable.content_x, flickable.content_y);

        let time = PointF::new(
            (vel.x / INERTIA_DECELERATION).abs(),
            (vel.y / INERTIA_DECELERATION).abs(),
        );
        let end_value = PointF::new(
            start_value.x + time.x * vel.x / 2.0,
            start_value.y + time.y * vel.y / 2.0,
        );

        let bounded_end_value = PointF::new(
            end_value.x.min(-max_extent.x).max(-min_extent.x),
            end_value.y.min(-max_extent.y).max(-min_extent.y),
        );

        let progress_factor = PointF::new(
            (bounded_end_value.x - start_value.x) / (end_value.x - start_value.x),
            (bounded_end_value.y - start_value.y) / (end_value.y - start_value.y),
        );

        // Invert OutQuad easing f(t) = t(2 - t) -> partial_time = time * (1 - sqrt(1 - progress))
        let real_time = PointF::new(
            time.x * (1.0 - (1.0 - progress_factor.x).sqrt()),
            time.y * (1.0 - (1.0 - progress_factor.y).sqrt()),
        ) * 1000.0;

        self.m_wheel_events.clear();
        self.m_timestamps.clear();

        self.m_x_scroll_animation.stop();
        self.m_y_scroll_animation.stop();

        if real_time.x > 0.0 {
            self.m_x_inertia_scroll_animation.set_start_value(start_value.x);
            self.m_x_inertia_scroll_animation.set_end_value(bounded_end_value.x);
            self.m_x_inertia_scroll_animation.set_duration(real_time.x as i32);
            self.m_x_inertia_scroll_animation
                .start(DeletionPolicy::KeepWhenStopped);
        }
        if real_time.y > 0.0 {
            self.m_y_inertia_scroll_animation.set_start_value(start_value.y);
            self.m_y_inertia_scroll_animation.set_end_value(bounded_end_value.y);
            self.m_y_inertia_scroll_animation.set_duration(real_time.y as i32);
            self.m_y_inertia_scroll_animation
                .start(DeletionPolicy::KeepWhenStopped);
        }
    }

    /// Scrolls the bound Flickable by `pixel_delta` or `angle_delta` under `modifiers`.
    pub fn scroll_flickable(
        &mut self,
        scene: &mut QuickScene,
        mut pixel_delta: PointF,
        mut angle_delta: PointF,
        modifiers: KeyboardModifiers,
    ) -> bool {
        let Some(flickable_id) = self.m_flickable else {
            return false;
        };
        if pixel_delta.is_null() && angle_delta.is_null() {
            return false;
        }
        let Some(f) = scene.get(flickable_id) else {
            return false;
        };

        let width = f.width;
        let height = f.height;
        let content_width = f.content_width;
        let content_height = f.content_height;
        let content_x = f.content_x;
        let content_y = f.content_y;
        let top_margin = f.top_margin;
        let bottom_margin = f.bottom_margin;
        let left_margin = f.left_margin;
        let right_margin = f.right_margin;
        let origin_x = f.origin_x;
        let origin_y = f.origin_y;
        let page_width = width - left_margin - right_margin;
        let page_height = height - top_margin - bottom_margin;
        let device_pixel_ratio = scene.device_pixel_ratio;
        let refresh_rate = scene.refresh_rate;
        let pixel_aligned = f.pixel_aligned;

        // Only transpose deltas when not using xcb to avoid conflict with xcb's own delta transposing.
        if modifiers.intersects(DEFAULT_HORIZONTAL_SCROLL_MODIFIERS)
            && scene.platform_name != "xcb"
        {
            angle_delta = angle_delta.transposed();
            pixel_delta = pixel_delta.transposed();
        }

        let x_ticks = angle_delta.x / WHEEL_DELTA_PER_STEP;
        let y_ticks = angle_delta.y / WHEEL_DELTA_PER_STEP;

        let page_scroll_active = modifiers.intersects(self.m_page_scroll_modifiers);
        let get_change = |ticks: f64, p_delta: f64, step_size: f64, page_size: f64| -> f64 {
            if page_scroll_active {
                q_bound(-page_size, ticks * page_size, page_size)
            } else if p_delta != 0.0 {
                p_delta
            } else {
                ticks * step_size
            }
        };

        let get_position = |size: f64,
                            content_size: f64,
                            content_pos: f64,
                            origin_pos: f64,
                            page_size: f64,
                            leading_margin: f64,
                            trailing_margin: f64,
                            change: f64,
                            animation: &PropertyAnimation|
         -> f64 {
            if content_size <= page_size {
                return content_pos;
            }
            let min_extent = leading_margin - origin_pos;
            let max_extent = size - (content_size + trailing_margin + origin_pos);
            let base_pos = if animation.state() == AnimationState::Running {
                animation.end_value()
            } else {
                content_pos
            };
            let mut new_content_pos = base_pos - change;
            new_content_pos = new_content_pos.min(-max_extent).max(-min_extent);
            if pixel_aligned {
                (new_content_pos * device_pixel_ratio).round() / device_pixel_ratio
            } else {
                (new_content_pos * device_pixel_ratio) / device_pixel_ratio
            }
        };

        let x_change = get_change(x_ticks, pixel_delta.x, self.m_horizontal_step_size, page_width);
        let new_content_x = get_position(
            width,
            content_width,
            content_x,
            origin_x,
            page_width,
            left_margin,
            right_margin,
            x_change,
            &self.m_x_scroll_animation,
        );

        let y_change = get_change(y_ticks, pixel_delta.y, self.m_vertical_step_size, page_height);
        let new_content_y = get_position(
            height,
            content_height,
            content_y,
            origin_y,
            page_height,
            top_margin,
            bottom_margin,
            y_change,
            &self.m_y_scroll_animation,
        );

        let mut scrolled = false;
        let smooth_scroll = self.m_smooth_scroll;
        let has_engine = self.m_has_engine;
        let max_duration = self.m_duration;
        let h_step = self.m_horizontal_step_size;
        let v_step = self.m_vertical_step_size;

        scrolled |= Self::apply_scroll_position(
            scene,
            flickable_id,
            content_x,
            new_content_x,
            h_step,
            "contentX",
            &mut self.m_x_scroll_animation,
            smooth_scroll,
            has_engine,
            device_pixel_ratio,
            refresh_rate,
            max_duration,
        );
        scrolled |= Self::apply_scroll_position(
            scene,
            flickable_id,
            content_y,
            new_content_y,
            v_step,
            "contentY",
            &mut self.m_y_scroll_animation,
            smooth_scroll,
            has_engine,
            device_pixel_ratio,
            refresh_rate,
            max_duration,
        );

        scrolled
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_scroll_position(
        scene: &mut QuickScene,
        flickable_id: ItemId,
        old_pos: f64,
        new_pos: f64,
        step_size: f64,
        property: &'static str,
        animation: &mut PropertyAnimation,
        smooth_scroll: bool,
        has_engine: bool,
        device_pixel_ratio: f64,
        refresh_rate: f64,
        max_duration: i32,
    ) -> bool {
        animation.stop();
        if old_pos == new_pos {
            return false;
        }
        if !smooth_scroll || !has_engine || refresh_rate <= 0.0 {
            animation.set_duration(0);
            if let Some(f) = scene.get_mut(flickable_id) {
                f.set_real_property(property, new_pos);
            }
            return true;
        }

        let abs_pixel_delta = (new_pos - old_pos).abs();
        let duration = if abs_pixel_delta * device_pixel_ratio > 2.0 {
            let min_3_frames = (1000.0_f64 / 60.0 * 3.0).ceil() as i32;
            let scaled = if q_fuzzy_is_null(step_size) {
                max_duration
            } else {
                (abs_pixel_delta * max_duration as f64 / step_size).round() as i32
            };
            min_3_frames.max(scaled.min(max_duration))
        } else {
            0
        };

        let min_2_frames = (1000.0_f64 / refresh_rate * 2.0).ceil() as i32;
        animation.set_duration(if duration <= min_2_frames { 0 } else { duration });
        if animation.duration() > 0 {
            animation.set_start_value(old_pos);
            animation.set_end_value(new_pos);
            animation.start(DeletionPolicy::KeepWhenStopped);
        } else if let Some(f) = scene.get_mut(flickable_id) {
            f.set_real_property(property, new_pos);
        }
        true
    }

    pub fn scroll_up(&mut self, scene: &mut QuickScene, mut step_size: f64) -> bool {
        if q_fuzzy_is_null(step_size) {
            return false;
        } else if step_size < 0.0 {
            step_size = self.m_vertical_step_size;
        }
        self.scroll_flickable(
            scene,
            PointF::new(0.0, step_size),
            PointF::default(),
            KeyboardModifiers::NO_MODIFIER,
        )
    }

    pub fn scroll_down(&mut self, scene: &mut QuickScene, mut step_size: f64) -> bool {
        if q_fuzzy_is_null(step_size) {
            return false;
        } else if step_size < 0.0 {
            step_size = self.m_vertical_step_size;
        }
        self.scroll_flickable(
            scene,
            PointF::new(0.0, -step_size),
            PointF::default(),
            KeyboardModifiers::NO_MODIFIER,
        )
    }

    pub fn scroll_left(&mut self, scene: &mut QuickScene, mut step_size: f64) -> bool {
        if q_fuzzy_is_null(step_size) {
            return false;
        } else if step_size < 0.0 {
            step_size = self.m_horizontal_step_size;
        }
        self.scroll_flickable(
            scene,
            PointF::new(step_size, 0.0),
            PointF::default(),
            KeyboardModifiers::NO_MODIFIER,
        )
    }

    pub fn scroll_right(&mut self, scene: &mut QuickScene, mut step_size: f64) -> bool {
        if q_fuzzy_is_null(step_size) {
            return false;
        } else if step_size < 0.0 {
            step_size = self.m_horizontal_step_size;
        }
        self.scroll_flickable(
            scene,
            PointF::new(-step_size, 0.0),
            PointF::default(),
            KeyboardModifiers::NO_MODIFIER,
        )
    }

    /// Filters events for the bound Flickable, ScrollBars, and ScrollView (`WheelHandler::eventFilter`).
    pub fn event_filter(
        &mut self,
        scene: &mut QuickScene,
        watched_id: ItemId,
        event: &QuickEvent,
    ) -> bool {
        self.event_filter_with_hook(scene, watched_id, event, |_| {})
    }

    /// Like [`Self::event_filter`], but invokes `on_wheel` when `wheel(KirigamiWheelEvent)` is emitted
    /// so callers can inspect or accept the wheel event before scrolling occurs.
    pub fn event_filter_with_hook<F>(
        &mut self,
        scene: &mut QuickScene,
        watched_id: ItemId,
        event: &QuickEvent,
        mut on_wheel: F,
    ) -> bool
    where
        F: FnMut(&mut KirigamiWheelEvent),
    {
        let Some(item_enabled) = scene.get(watched_id).map(|i| i.enabled) else {
            return false;
        };
        if !item_enabled {
            return false;
        }

        // Only process keyboard events for QQuickScrollView.
        if Some(watched_id) == self.m_scroll_view
            && !matches!(event, QuickEvent::KeyPress(_) | QuickEvent::KeyRelease(_))
        {
            return false;
        }

        let (content_width, content_height, page_width, page_height) =
            if let Some(fid) = self.m_flickable {
                if let Some(f) = scene.get(fid) {
                    (
                        f.content_width,
                        f.content_height,
                        f.width - f.left_margin - f.right_margin,
                        f.height - f.top_margin - f.bottom_margin,
                    )
                } else {
                    (0.0, 0.0, 0.0, 0.0)
                }
            } else {
                (0.0, 0.0, 0.0, 0.0)
            };

        match event {
            QuickEvent::Wheel(wheel_event) => {
                if self.m_filter_mouse_events {
                    self.set_scroll_bars_interactive(scene, true);
                }

                // On X11 with libinput, faulty pixelDelta == angleDelta -> reset pixelDelta to (0, 0).
                if wheel_event.pixel_delta == wheel_event.angle_delta {
                    let mut sanitized = wheel_event.clone();
                    sanitized.pixel_delta = Point::new(0, 0);
                    self.m_kirigami_wheel_event.initialize_from_event(&sanitized);
                } else {
                    self.m_kirigami_wheel_event.initialize_from_event(wheel_event);
                }

                on_wheel(&mut self.m_kirigami_wheel_event);
                self.signals
                    .push(WheelHandlerSignal::Wheel(self.m_kirigami_wheel_event.clone()));

                if self.m_wheel_events.len() > MAX_INERTIA_SAMPLE_HISTORY {
                    self.m_wheel_events.pop_front();
                    self.m_timestamps.pop_front();
                }
                if self.m_wheel_events.len() > 2 && wheel_event.is_end_event() {
                    self.start_inertia_scrolling(scene);
                } else {
                    self.m_wheel_events.push_back(wheel_event.pixel_delta);
                    self.m_timestamps.push_back(wheel_event.timestamp_ms);
                }

                if self.m_kirigami_wheel_event.is_accepted() {
                    return true;
                }

                let mut scrolled = false;
                if self.m_scroll_flickable_target
                    || (content_height <= page_height && content_width <= page_width)
                {
                    let pixel_delta = if self.m_kirigami_wheel_event.angle_delta().is_null() {
                        self.m_kirigami_wheel_event.pixel_delta()
                    } else {
                        PointF::new(0.0, 0.0)
                    };
                    let modifiers = KeyboardModifiers::from_bits(
                        self.m_kirigami_wheel_event.modifiers() as u32,
                    );
                    scrolled = self.scroll_flickable(
                        scene,
                        pixel_delta,
                        self.m_kirigami_wheel_event.angle_delta(),
                        modifiers,
                    );
                }
                self.set_scrolling(scrolled);

                let flickable_will_use_gesture_scrolling = !(wheel_event.source
                    == MouseEventSource::MouseEventNotSynthesized
                    || wheel_event.pixel_delta.is_null());
                return scrolled || self.m_block_target_wheel || flickable_will_use_gesture_scrolling;
            }

            QuickEvent::TouchBegin => {
                self.m_was_touched = true;
                if !self.m_filter_mouse_events {
                    return false;
                }
                self.set_scroll_bars_interactive(scene, false);
                false
            }

            QuickEvent::TouchEnd => {
                self.m_was_touched = false;
                false
            }

            QuickEvent::MouseButtonPress(mouse_event) => {
                self.m_was_touched =
                    mouse_event.source != MouseEventSource::MouseEventNotSynthesized;
                if !self.m_filter_mouse_events {
                    return false;
                }
                if !self.m_was_touched {
                    self.set_scroll_bars_interactive(scene, true);
                    return false;
                }
                !self.m_was_touched && Some(watched_id) == self.m_flickable
            }

            QuickEvent::MouseMove(mouse_event) | QuickEvent::MouseButtonRelease(mouse_event) => {
                self.set_scrolling(false);
                if !self.m_filter_mouse_events {
                    return false;
                }
                if mouse_event.source == MouseEventSource::MouseEventNotSynthesized
                    && Some(watched_id) == self.m_flickable
                {
                    return true;
                }
                false
            }

            QuickEvent::HoverEnter | QuickEvent::HoverMove => {
                if !self.m_filter_mouse_events {
                    return false;
                }
                if self.m_was_touched
                    && (Some(watched_id) == self.m_vertical_scroll_bar
                        || Some(watched_id) == self.m_horizontal_scroll_bar)
                {
                    self.set_scroll_bars_interactive(scene, true);
                }
                false
            }

            QuickEvent::KeyPress(key_event) => {
                if !self.m_key_navigation_enabled {
                    return false;
                }
                let horizontal_scroll =
                    key_event.modifiers.intersects(DEFAULT_HORIZONTAL_SCROLL_MODIFIERS);
                match key_event.key {
                    KeyCode::Up => self.scroll_up(scene, -1.0),
                    KeyCode::Down => self.scroll_down(scene, -1.0),
                    KeyCode::Left => self.scroll_left(scene, -1.0),
                    KeyCode::Right => self.scroll_right(scene, -1.0),
                    KeyCode::PageUp => {
                        if horizontal_scroll {
                            self.scroll_left(scene, page_width)
                        } else {
                            self.scroll_up(scene, page_height)
                        }
                    }
                    KeyCode::PageDown => {
                        if horizontal_scroll {
                            self.scroll_right(scene, page_width)
                        } else {
                            self.scroll_down(scene, page_height)
                        }
                    }
                    KeyCode::Home => {
                        if horizontal_scroll {
                            self.scroll_left(scene, content_width)
                        } else {
                            self.scroll_up(scene, content_height)
                        }
                    }
                    KeyCode::End => {
                        if horizontal_scroll {
                            self.scroll_right(scene, content_width)
                        } else {
                            self.scroll_down(scene, content_height)
                        }
                    }
                    KeyCode::Other(_) => false,
                }
            }

            QuickEvent::KeyRelease(_) | QuickEvent::Other => false,
        }
    }

    fn set_scroll_bars_interactive(&self, scene: &mut QuickScene, interactive: bool) {
        if let Some(v_id) = self.m_vertical_scroll_bar {
            if let Some(v) = scene.get_mut(v_id) {
                v.interactive = interactive;
            }
        }
        if let Some(h_id) = self.m_horizontal_scroll_bar {
            if let Some(h) = scene.get_mut(h_id) {
                h.interactive = interactive;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_flickable_scene() -> (QuickScene, ItemId, ItemId, ItemId) {
        let mut scene = QuickScene::new();
        scene.refresh_rate = 60.0;
        scene.device_pixel_ratio = 1.0;

        let mut scroll_view = QuickItem::new(0, "QQuickScrollView");
        scroll_view.width = 400.0;
        scroll_view.height = 300.0;
        let sv_id = scene.add_item(scroll_view);

        let mut flickable = QuickItem::new(0, "QQuickFlickable");
        flickable.parent = Some(sv_id);
        flickable.width = 400.0;
        flickable.height = 300.0;
        flickable.content_width = 1200.0;
        flickable.content_height = 1500.0;
        flickable.pixel_aligned = true;
        let flickable_id = scene.add_item(flickable);

        let mut content = QuickItem::new(0, "QQuickItem");
        content.parent = Some(flickable_id);
        let content_id = scene.add_item(content);
        if let Some(f) = scene.get_mut(flickable_id) {
            f.content_item = Some(content_id);
        }

        let mut v_bar = QuickItem::new(0, "QQuickScrollBar");
        v_bar.parent = Some(flickable_id);
        let v_bar_id = scene.add_item(v_bar);

        let mut attached = QuickItem::new(0, "QQuickScrollBarAttached");
        attached.parent = Some(flickable_id);
        attached.vertical_scroll_bar = Some(v_bar_id);
        let _attached_id = scene.add_item(attached);

        (scene, sv_id, flickable_id, v_bar_id)
    }

    #[test]
    fn step_sizes_and_scale_factor_match_defaults() {
        let mut handler = WheelHandler::new();
        assert_eq!(handler.vertical_step_size(), 60.0);
        assert_eq!(handler.horizontal_step_size(), 60.0);

        handler.set_scale_factor(2.0, DEFAULT_WHEEL_SCROLL_LINES);
        assert_eq!(handler.vertical_step_size(), 120.0);
        assert_eq!(handler.horizontal_step_size(), 120.0);

        handler.set_vertical_step_size(0.0);
        assert_eq!(handler.vertical_step_size(), 120.0);

        handler.set_vertical_step_size(45.0);
        assert_eq!(handler.vertical_step_size(), 45.0);
        handler.reset_vertical_step_size();
        assert_eq!(handler.vertical_step_size(), 120.0);
    }

    #[test]
    fn wheel_event_sanitizes_libinput_pixel_delta_and_scrolls_flickable() {
        let (mut scene, _sv_id, flickable_id, v_bar_id) = build_flickable_scene();
        let mut handler = WheelHandler::new();
        handler.set_filter_mouse_events(true);
        handler.set_target(&mut scene, Some(flickable_id));
        handler.class_begin(true);

        // X11 libinput quirk: pixelDelta == angleDelta should sanitize pixelDelta to (0, 0).
        let wheel = WheelEvent {
            position: PointF::new(100.0, 120.0),
            pixel_delta: Point::new(0, -120),
            angle_delta: Point::new(0, -120),
            modifiers: KeyboardModifiers::NO_MODIFIER,
            timestamp_ms: 1000,
            ..Default::default()
        };

        let mut captured_pixel_delta = None;
        let handled = handler.event_filter_with_hook(
            &mut scene,
            flickable_id,
            &QuickEvent::Wheel(wheel),
            |ev| {
                captured_pixel_delta = Some(ev.pixel_delta());
            },
        );

        assert!(handled);
        assert_eq!(captured_pixel_delta, Some(PointF::new(0.0, 0.0)));
        assert!(handler.is_scrolling());
        assert!(handler.filter_item().enabled);
        assert!(scene.get(v_bar_id).unwrap().interactive);
        assert_eq!(handler.y_scroll_animation().state(), AnimationState::Running);
        assert_eq!(handler.y_scroll_animation().end_value(), 60.0);
    }

    #[test]
    fn inertia_scrolling_computes_bounded_out_quad_animation() {
        let (mut scene, _sv_id, flickable_id, _v_bar_id) = build_flickable_scene();
        let mut handler = WheelHandler::new();
        handler.set_target(&mut scene, Some(flickable_id));

        for ts in [100_u64, 116, 132, 148] {
            let ev = WheelEvent {
                pixel_delta: Point::new(0, -30),
                phase: ScrollPhase::ScrollUpdate,
                timestamp_ms: ts,
                ..Default::default()
            };
            handler.event_filter(&mut scene, flickable_id, &QuickEvent::Wheel(ev));
        }

        let end_ev = WheelEvent {
            pixel_delta: Point::new(0, 0),
            phase: ScrollPhase::ScrollEnd,
            timestamp_ms: 164,
            ..Default::default()
        };
        handler.event_filter(&mut scene, flickable_id, &QuickEvent::Wheel(end_ev));

        let anim = handler.y_inertia_scroll_animation();
        assert_eq!(anim.state(), AnimationState::Running);
        assert_eq!(anim.easing_curve, EasingCurve::OutQuad);
        assert!(anim.duration() > 0);
        assert!(anim.end_value() > 0.0 && anim.end_value() <= 1200.0);
    }

    #[test]
    fn key_navigation_and_touch_filter_update_state() {
        let (mut scene, sv_id, flickable_id, v_bar_id) = build_flickable_scene();
        let mut handler = WheelHandler::new();
        handler.set_filter_mouse_events(true);
        handler.set_key_navigation_enabled(true);
        handler.set_target(&mut scene, Some(flickable_id));

        // Touch makes scrollbars non-interactive; hover on scrollbar restores interactive.
        handler.event_filter(&mut scene, flickable_id, &QuickEvent::TouchBegin);
        assert!(!scene.get(v_bar_id).unwrap().interactive);
        handler.event_filter(&mut scene, v_bar_id, &QuickEvent::HoverEnter);
        assert!(scene.get(v_bar_id).unwrap().interactive);

        // Key_PageDown on ScrollView scrolls by pageHeight (300px) when smooth scroll has no engine.
        let handled = handler.event_filter(
            &mut scene,
            sv_id,
            &QuickEvent::KeyPress(KeyEvent {
                key: KeyCode::PageDown,
                modifiers: KeyboardModifiers::NO_MODIFIER,
            }),
        );
        assert!(handled);
        assert_eq!(scene.get(flickable_id).unwrap().content_y, 300.0);
    }
}
