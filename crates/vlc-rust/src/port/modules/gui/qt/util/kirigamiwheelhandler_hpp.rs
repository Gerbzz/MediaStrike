//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/kirigamiwheelhandler.hpp`.
//!
//! Provenance:
//! - Upstream file: `modules/gui/qt/util/kirigamiwheelhandler.hpp`
//! - Origin: KDE Kirigami (`kirigami/src/wheelhandler.h`, upstream commit `85ac5406`)
//! - Copyright (C) 2019 Marco Martin <mart@kde.org>
//! - Copyright (C) 2021 Noah Davis <noahadvs@gmail.com>
//! - License: LGPL-2.0-or-later

use std::collections::VecDeque;

use crate::prelude::*;

/// Default Qt `QStyleHints::wheelScrollLines()` value used when calculating the
/// default pixel step size (`20 * wheelScrollLines`).
pub const DEFAULT_WHEEL_SCROLL_LINES: i32 = 3;

/// Base pixel multiplier matching `QScrollArea` and `QTextEdit` (`20 * wheelScrollLines`).
pub const WHEEL_STEP_PIXEL_MULTIPLIER: f64 = 20.0;

/// Duration (in milliseconds) during which the internal wheel-filter item stays active
/// after a wheel scroll event (`WheelHandler::m_wheelScrollingDuration`).
pub const WHEEL_SCROLLING_DURATION_MS: f64 = 400.0;

/// Standard mouse wheel angle delta step (in eighths of a degree, `15 deg * 8 = 120`).
pub const STANDARD_ANGLE_DELTA_UNIT: f64 = 120.0;

/// Default horizontal scroll modifier (`Qt::AltModifier`, matching `QXcbWindow`).
pub const DEFAULT_HORIZONTAL_SCROLL_MODIFIERS: KeyboardModifiers = KeyboardModifiers::ALT;

/// Default page scroll modifiers (`Qt::ControlModifier | Qt::ShiftModifier`,
/// matching `QScrollBar` / `QAbstractSlider`).
pub const DEFAULT_PAGE_SCROLL_MODIFIERS: KeyboardModifiers =
    KeyboardModifiers::CONTROL.union(KeyboardModifiers::SHIFT);

/// Floating-point 2D point mirroring Qt's `QPointF`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PointF {
    pub x: f64,
    pub y: f64,
}

impl PointF {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn is_null(self) -> bool {
        self.x == 0.0 && self.y == 0.0
    }
}

/// Integer 2D point mirroring Qt's `QPoint`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PointI {
    pub x: i32,
    pub y: i32,
}

impl PointI {
    pub const ZERO: Self = Self { x: 0, y: 0 };

    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn is_null(self) -> bool {
        self.x == 0 && self.y == 0
    }
}

/// Bitmask mirroring `Qt::MouseButtons`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MouseButtons(pub u32);

impl MouseButtons {
    pub const NONE: Self = Self(0);
    pub const LEFT: Self = Self(1 << 0);
    pub const RIGHT: Self = Self(1 << 1);
    pub const MIDDLE: Self = Self(1 << 2);
    pub const BACK: Self = Self(1 << 3);
    pub const FORWARD: Self = Self(1 << 4);

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0 && other.0 != 0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// Bitmask mirroring `Qt::KeyboardModifiers`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct KeyboardModifiers(pub u32);

impl KeyboardModifiers {
    pub const NONE: Self = Self(0);
    pub const SHIFT: Self = Self(0x0200_0000);
    pub const CONTROL: Self = Self(0x0400_0000);
    pub const ALT: Self = Self(0x0800_0000);
    pub const META: Self = Self(0x1000_0000);
    pub const KEYPAD: Self = Self(0x2000_0000);

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0 && other.0 != 0
    }

    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// Input payload representing a Qt `QWheelEvent`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct WheelInputEvent {
    pub position: PointF,
    pub angle_delta: PointF,
    pub pixel_delta: PointF,
    pub buttons: MouseButtons,
    pub modifiers: KeyboardModifiers,
    pub inverted: bool,
    pub timestamp_ms: u64,
}

/// Navigation keys handled when `WheelHandler::key_navigation_enabled` is `true`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NavigationKey {
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
}

/// Event kinds processed by [`WheelHandler::event_filter`].
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum WheelHandlerEvent {
    Wheel(WheelInputEvent),
    KeyPress {
        key: NavigationKey,
        modifiers: KeyboardModifiers,
    },
    MouseButtonPress,
    MouseButtonRelease,
    TouchBegin,
    ScrollBarHoverEnter,
}

/// Describes the mouse wheel event (`Kirigami::WheelEvent` / `KirigamiWheelEvent`).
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

    /// Initializes fields from an incoming wheel event and resets `accepted` to `false`.
    pub fn initialize_from_event(&mut self, event: &WheelInputEvent) {
        self.m_x = event.position.x;
        self.m_y = event.position.y;
        self.m_angle_delta = event.angle_delta;
        self.m_pixel_delta = event.pixel_delta;
        self.m_buttons = event.buttons;
        self.m_modifiers = event.modifiers;
        self.m_inverted = event.inverted;
        self.m_accepted = false;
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

    pub fn mouse_buttons(&self) -> MouseButtons {
        self.m_buttons
    }

    pub fn modifiers(&self) -> i32 {
        self.m_modifiers.bits() as i32
    }

    pub fn keyboard_modifiers(&self) -> KeyboardModifiers {
        self.m_modifiers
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

/// Overlay item stacked above the Flickable's `contentItem` to intercept wheel events
/// while active (`Kirigami::WheelFilterItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct WheelFilterItem {
    pub visible: bool,
    pub enabled: bool,
    pub z: f64,
}

impl Default for WheelFilterItem {
    fn default() -> Self {
        Self {
            visible: false,
            enabled: true,
            z: f64::INFINITY,
        }
    }
}

impl WheelFilterItem {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Animation state mirroring `QPropertyAnimation` for `"contentX"` / `"contentY"`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScrollAnimationState {
    pub property_name: &'static str,
    pub start_value: f64,
    pub end_value: f64,
    pub duration_ms: i32,
    pub running: bool,
}

impl ScrollAnimationState {
    pub const fn new(property_name: &'static str) -> Self {
        Self {
            property_name,
            start_value: 0.0,
            end_value: 0.0,
            duration_ms: 0,
            running: false,
        }
    }

    pub fn start(&mut self, start_value: f64, end_value: f64, duration_ms: i32) {
        self.start_value = start_value;
        self.end_value = end_value;
        self.duration_ms = duration_ms.max(0);
        self.running = (end_value - start_value).abs() > f64::EPSILON && duration_ms > 0;
    }

    pub fn stop(&mut self) {
        self.running = false;
    }
}

/// Properties inherited from `DummyFlickableScrollHandler`.
#[derive(Debug, Clone, PartialEq)]
pub struct DummyFlickableScrollHandlerState {
    pub scale_factor: f64,
    pub duration: i32,
    pub smooth_scroll: bool,
}

impl Default for DummyFlickableScrollHandlerState {
    fn default() -> Self {
        Self {
            scale_factor: 1.0,
            duration: 200,
            smooth_scroll: true,
        }
    }
}

/// Pure-Rust model of a Qt Quick `Flickable` and its attached `ScrollBar`s.
#[derive(Debug, Clone, PartialEq)]
pub struct FlickableTarget {
    pub content_x: f64,
    pub content_y: f64,
    pub content_width: f64,
    pub content_height: f64,
    pub width: f64,
    pub height: f64,
    pub left_margin: f64,
    pub right_margin: f64,
    pub top_margin: f64,
    pub bottom_margin: f64,
    pub has_vertical_scroll_bar: bool,
    pub has_horizontal_scroll_bar: bool,
    pub vertical_scroll_bar_interactive: bool,
    pub horizontal_scroll_bar_interactive: bool,
}

impl Default for FlickableTarget {
    fn default() -> Self {
        Self {
            content_x: 0.0,
            content_y: 0.0,
            content_width: 0.0,
            content_height: 0.0,
            width: 0.0,
            height: 0.0,
            left_margin: 0.0,
            right_margin: 0.0,
            top_margin: 0.0,
            bottom_margin: 0.0,
            has_vertical_scroll_bar: false,
            has_horizontal_scroll_bar: false,
            vertical_scroll_bar_interactive: true,
            horizontal_scroll_bar_interactive: true,
        }
    }
}

impl FlickableTarget {
    pub fn min_x(&self) -> f64 {
        -self.left_margin
    }

    pub fn max_x(&self) -> f64 {
        let min = self.min_x();
        (self.content_width + self.right_margin - self.width).max(min)
    }

    pub fn min_y(&self) -> f64 {
        -self.top_margin
    }

    pub fn max_y(&self) -> f64 {
        let min = self.min_y();
        (self.content_height + self.bottom_margin - self.height).max(min)
    }

    pub fn clamp_x(&self, x: f64) -> f64 {
        x.clamp(self.min_x(), self.max_x())
    }

    pub fn clamp_y(&self, y: f64) -> f64 {
        y.clamp(self.min_y(), self.max_y())
    }
}

/// Handles scrolling for a `Flickable` and 2 attached `ScrollBar`s (`Kirigami::WheelHandler`).
#[derive(Debug, Clone, PartialEq)]
pub struct WheelHandler {
    pub base: DummyFlickableScrollHandlerState,
    m_flickable: Option<FlickableTarget>,
    m_has_vertical_scroll_bar: bool,
    m_has_horizontal_scroll_bar: bool,
    m_has_scroll_view: bool,
    m_filter_item: WheelFilterItem,
    m_default_pixel_step_size: f64,
    m_vertical_step_size: f64,
    m_horizontal_step_size: f64,
    m_explicit_v_step_size: bool,
    m_explicit_h_step_size: bool,
    m_wheel_scrolling: bool,
    m_wheel_scrolling_remaining_ms: f64,
    m_filter_mouse_events: bool,
    m_key_navigation_enabled: bool,
    m_block_target_wheel: bool,
    m_scroll_flickable_target: bool,
    m_page_scroll_modifiers: KeyboardModifiers,
    m_kirigami_wheel_event: KirigamiWheelEvent,
    m_wheel_events: VecDeque<PointI>,
    m_timestamps: VecDeque<u64>,
    m_x_scroll_animation: ScrollAnimationState,
    m_y_scroll_animation: ScrollAnimationState,
    m_x_inertia_scroll_animation: ScrollAnimationState,
    m_y_inertia_scroll_animation: ScrollAnimationState,
    m_was_touched: bool,
    m_component_complete: bool,
}

impl Default for WheelHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl WheelHandler {
    /// Creates a `WheelHandler` with the default `wheelScrollLines` (`3`, step size `60.0`).
    pub fn new() -> Self {
        Self::with_wheel_scroll_lines(DEFAULT_WHEEL_SCROLL_LINES)
    }

    /// Creates a `WheelHandler` using an explicit `QStyleHints::wheelScrollLines()` value.
    pub fn with_wheel_scroll_lines(wheel_scroll_lines: i32) -> Self {
        let default_pixel_step_size =
            WHEEL_STEP_PIXEL_MULTIPLIER * (wheel_scroll_lines.max(1) as f64);
        Self {
            base: DummyFlickableScrollHandlerState::default(),
            m_flickable: None,
            m_has_vertical_scroll_bar: false,
            m_has_horizontal_scroll_bar: false,
            m_has_scroll_view: false,
            m_filter_item: WheelFilterItem::new(),
            m_default_pixel_step_size: default_pixel_step_size,
            m_vertical_step_size: default_pixel_step_size,
            m_horizontal_step_size: default_pixel_step_size,
            m_explicit_v_step_size: false,
            m_explicit_h_step_size: false,
            m_wheel_scrolling: false,
            m_wheel_scrolling_remaining_ms: 0.0,
            m_filter_mouse_events: false,
            m_key_navigation_enabled: false,
            m_block_target_wheel: false,
            m_scroll_flickable_target: true,
            m_page_scroll_modifiers: DEFAULT_PAGE_SCROLL_MODIFIERS,
            m_kirigami_wheel_event: KirigamiWheelEvent::new(),
            m_wheel_events: VecDeque::new(),
            m_timestamps: VecDeque::new(),
            m_x_scroll_animation: ScrollAnimationState::new("contentX"),
            m_y_scroll_animation: ScrollAnimationState::new("contentY"),
            m_x_inertia_scroll_animation: ScrollAnimationState::new("contentX"),
            m_y_inertia_scroll_animation: ScrollAnimationState::new("contentY"),
            m_was_touched: false,
            m_component_complete: false,
        }
    }

    /// Equivalent to `QQmlParserStatus::classBegin()`.
    pub fn class_begin(&mut self) {
        self.m_component_complete = false;
    }

    /// Equivalent to `QQmlParserStatus::componentComplete()`.
    pub fn component_complete(&mut self) {
        self.m_component_complete = true;
        self.rebind_scroll_bars();
    }

    pub fn is_component_complete(&self) -> bool {
        self.m_component_complete
    }

    pub fn target(&self) -> Option<&FlickableTarget> {
        self.m_flickable.as_ref()
    }

    pub fn target_mut(&mut self) -> Option<&mut FlickableTarget> {
        self.m_flickable.as_mut()
    }

    pub fn set_target(&mut self, target: Option<FlickableTarget>) {
        self.m_flickable = target;
        self.rebind_scroll_bars();
    }

    pub fn vertical_step_size(&self) -> f64 {
        self.m_vertical_step_size
    }

    pub fn set_vertical_step_size(&mut self, step_size: f64) -> VlcResult<()> {
        if !step_size.is_finite() || step_size < 0.0 {
            return Err(VlcError::InvalidArg(
                "verticalStepSize must be finite and non-negative".to_string(),
            ));
        }
        self.m_vertical_step_size = step_size;
        self.m_explicit_v_step_size = true;
        Ok(())
    }

    pub fn reset_vertical_step_size(&mut self) {
        self.m_vertical_step_size = self.m_default_pixel_step_size;
        self.m_explicit_v_step_size = false;
    }

    pub fn horizontal_step_size(&self) -> f64 {
        self.m_horizontal_step_size
    }

    pub fn set_horizontal_step_size(&mut self, step_size: f64) -> VlcResult<()> {
        if !step_size.is_finite() || step_size < 0.0 {
            return Err(VlcError::InvalidArg(
                "horizontalStepSize must be finite and non-negative".to_string(),
            ));
        }
        self.m_horizontal_step_size = step_size;
        self.m_explicit_h_step_size = true;
        Ok(())
    }

    pub fn reset_horizontal_step_size(&mut self) {
        self.m_horizontal_step_size = self.m_default_pixel_step_size;
        self.m_explicit_h_step_size = false;
    }

    pub fn page_scroll_modifiers(&self) -> KeyboardModifiers {
        self.m_page_scroll_modifiers
    }

    pub fn set_page_scroll_modifiers(&mut self, modifiers: KeyboardModifiers) {
        self.m_page_scroll_modifiers = modifiers;
    }

    pub fn reset_page_scroll_modifiers(&mut self) {
        self.m_page_scroll_modifiers = DEFAULT_PAGE_SCROLL_MODIFIERS;
    }

    pub fn filter_mouse_events(&self) -> bool {
        self.m_filter_mouse_events
    }

    pub fn set_filter_mouse_events(&mut self, enabled: bool) {
        self.m_filter_mouse_events = enabled;
    }

    pub fn key_navigation_enabled(&self) -> bool {
        self.m_key_navigation_enabled
    }

    pub fn set_key_navigation_enabled(&mut self, enabled: bool) {
        self.m_key_navigation_enabled = enabled;
    }

    pub fn block_target_wheel(&self) -> bool {
        self.m_block_target_wheel
    }

    pub fn set_block_target_wheel(&mut self, block: bool) {
        self.m_block_target_wheel = block;
    }

    pub fn scroll_flickable_target(&self) -> bool {
        self.m_scroll_flickable_target
    }

    pub fn set_scroll_flickable_target(&mut self, enabled: bool) {
        self.m_scroll_flickable_target = enabled;
    }

    pub fn is_wheel_scrolling(&self) -> bool {
        self.m_wheel_scrolling
    }

    pub fn filter_item(&self) -> &WheelFilterItem {
        &self.m_filter_item
    }

    pub fn last_wheel_event(&self) -> &KirigamiWheelEvent {
        &self.m_kirigami_wheel_event
    }

    pub fn x_scroll_animation(&self) -> &ScrollAnimationState {
        &self.m_x_scroll_animation
    }

    pub fn y_scroll_animation(&self) -> &ScrollAnimationState {
        &self.m_y_scroll_animation
    }

    pub fn x_inertia_scroll_animation(&self) -> &ScrollAnimationState {
        &self.m_x_inertia_scroll_animation
    }

    pub fn y_inertia_scroll_animation(&self) -> &ScrollAnimationState {
        &self.m_y_inertia_scroll_animation
    }

    /// Rebinds attached vertical and horizontal scrollbars (`_k_rebindScrollBars`).
    pub fn rebind_scroll_bars(&mut self) {
        if let Some(target) = &self.m_flickable {
            self.m_has_vertical_scroll_bar = target.has_vertical_scroll_bar;
            self.m_has_horizontal_scroll_bar = target.has_horizontal_scroll_bar;
            self.m_has_scroll_view =
                target.has_vertical_scroll_bar || target.has_horizontal_scroll_bar;
        } else {
            self.m_has_vertical_scroll_bar = false;
            self.m_has_horizontal_scroll_bar = false;
            self.m_has_scroll_view = false;
        }
    }

    /// Scroll up one step. If `step_size < 0.0`, `vertical_step_size` is used.
    /// Returns `true` if `content_y` changed.
    pub fn scroll_up(&mut self, step_size: f64) -> bool {
        let step = if step_size < 0.0 {
            self.m_vertical_step_size
        } else {
            step_size
        };
        self.scroll_by(0.0, -step)
    }

    /// Scroll down one step. If `step_size < 0.0`, `vertical_step_size` is used.
    /// Returns `true` if `content_y` changed.
    pub fn scroll_down(&mut self, step_size: f64) -> bool {
        let step = if step_size < 0.0 {
            self.m_vertical_step_size
        } else {
            step_size
        };
        self.scroll_by(0.0, step)
    }

    /// Scroll left one step. If `step_size < 0.0`, `horizontal_step_size` is used.
    /// Returns `true` if `content_x` changed.
    pub fn scroll_left(&mut self, step_size: f64) -> bool {
        let step = if step_size < 0.0 {
            self.m_horizontal_step_size
        } else {
            step_size
        };
        self.scroll_by(-step, 0.0)
    }

    /// Scroll right one step. If `step_size < 0.0`, `horizontal_step_size` is used.
    /// Returns `true` if `content_x` changed.
    pub fn scroll_right(&mut self, step_size: f64) -> bool {
        let step = if step_size < 0.0 {
            self.m_horizontal_step_size
        } else {
            step_size
        };
        self.scroll_by(step, 0.0)
    }

    /// Advances the internal 400ms wheel-scrolling timer deterministically.
    pub fn advance_wheel_timer(&mut self, elapsed_ms: f64) {
        if !self.m_wheel_scrolling || elapsed_ms <= 0.0 {
            return;
        }
        self.m_wheel_scrolling_remaining_ms -= elapsed_ms;
        if self.m_wheel_scrolling_remaining_ms <= 0.0 {
            self.set_scrolling(false);
        }
    }

    /// Sets active wheel-scrolling state and toggles `WheelFilterItem` visibility.
    pub fn set_scrolling(&mut self, scrolling: bool) {
        self.m_wheel_scrolling = scrolling;
        self.m_filter_item.visible = scrolling;
        if scrolling {
            self.m_wheel_scrolling_remaining_ms = WHEEL_SCROLLING_DURATION_MS;
        } else {
            self.m_wheel_scrolling_remaining_ms = 0.0;
        }
    }

    /// Computes and starts inertia scroll animations from recent queued wheel samples.
    pub fn start_inertia_scrolling(&mut self) {
        let Some(target) = self.m_flickable.as_mut() else {
            return;
        };
        if self.m_wheel_events.is_empty() || self.m_timestamps.len() < 2 {
            return;
        }
        let mut sum_x = 0i64;
        let mut sum_y = 0i64;
        for pt in &self.m_wheel_events {
            sum_x += i64::from(pt.x);
            sum_y += i64::from(pt.y);
        }
        let first_ts = self.m_timestamps.front().copied().unwrap_or(0);
        let last_ts = self.m_timestamps.back().copied().unwrap_or(first_ts);
        let dt_ms = last_ts.saturating_sub(first_ts).max(1) as f64;
        let scale = self.base.scale_factor;

        let target_x = target.clamp_x(target.content_x - (sum_x as f64 / dt_ms) * 16.0 * scale);
        let target_y = target.clamp_y(target.content_y - (sum_y as f64 / dt_ms) * 16.0 * scale);

        let duration = self.base.duration.max(0);
        self.m_x_inertia_scroll_animation
            .start(target.content_x, target_x, duration);
        self.m_y_inertia_scroll_animation
            .start(target.content_y, target_y, duration);
        target.content_x = target_x;
        target.content_y = target_y;
    }

    /// Scrolls the target `Flickable` using `pixel_delta`, `angle_delta`, and `modifiers`.
    ///
    /// Matches Kirigami `WheelHandler` semantics:
    /// - Pixel delta is ignored unless angle delta is unavailable (`0, 0`).
    /// - Angle delta scales `vertical_step_size` / `horizontal_step_size` (or viewport page
    ///   size when `page_scroll_modifiers` matches) by `angle_delta / 120.0`.
    /// - `Alt` (`DEFAULT_HORIZONTAL_SCROLL_MODIFIERS`) routes vertical wheel ticks horizontally.
    pub fn scroll_flickable(
        &mut self,
        pixel_delta: PointF,
        angle_delta: PointF,
        modifiers: KeyboardModifiers,
    ) -> bool {
        let Some(target) = self.m_flickable.as_ref() else {
            return false;
        };

        let page_scroll = !self.m_page_scroll_modifiers.is_empty()
            && modifiers.intersects(self.m_page_scroll_modifiers);
        let horizontal_mod = modifiers.intersects(DEFAULT_HORIZONTAL_SCROLL_MODIFIERS);
        let scale = self.base.scale_factor;

        let (dx, dy) = if !angle_delta.is_null() {
            let mut eff_angle = angle_delta;
            if horizontal_mod && eff_angle.x == 0.0 && eff_angle.y != 0.0 {
                eff_angle.x = eff_angle.y;
                eff_angle.y = 0.0;
            }
            let x_step = if page_scroll {
                target.width
            } else {
                self.m_horizontal_step_size
            };
            let y_step = if page_scroll {
                target.height
            } else {
                self.m_vertical_step_size
            };
            // Positive angleDelta rotates up/right; scrolling up decreases contentY.
            let dx = -(eff_angle.x / STANDARD_ANGLE_DELTA_UNIT) * x_step * scale;
            let dy = -(eff_angle.y / STANDARD_ANGLE_DELTA_UNIT) * y_step * scale;
            (dx, dy)
        } else if !pixel_delta.is_null() {
            (-pixel_delta.x * scale, -pixel_delta.y * scale)
        } else {
            (0.0, 0.0)
        };

        self.scroll_by(dx, dy)
    }

    /// Processes a wheel, keyboard, mouse, touch, or scrollbar-hover event via
    /// [`KirigamiWheelEvent`] and the configured handler policies.
    ///
    /// Returns `true` if the event was consumed/filtered and should not propagate
    /// to the target `Flickable`.
    pub fn event_filter(&mut self, event: &WheelHandlerEvent) -> bool {
        self.event_filter_with_wheel_hook(event, |_| {})
    }

    /// Variant of [`Self::event_filter`] that invokes `on_wheel` (mirroring the
    /// `WheelHandler::wheel(KirigamiWheelEvent *)` QML signal) before scrolling.
    pub fn event_filter_with_wheel_hook<F>(
        &mut self,
        event: &WheelHandlerEvent,
        mut on_wheel: F,
    ) -> bool
    where
        F: FnMut(&mut KirigamiWheelEvent),
    {
        match *event {
            WheelHandlerEvent::TouchBegin => {
                self.m_was_touched = true;
                if self.m_filter_mouse_events {
                    self.set_scroll_bars_interactive(false);
                }
                false
            }
            WheelHandlerEvent::MouseButtonPress | WheelHandlerEvent::MouseButtonRelease => {
                self.m_was_touched = false;
                if self.m_filter_mouse_events {
                    self.set_scroll_bars_interactive(true);
                    return true;
                }
                false
            }
            WheelHandlerEvent::ScrollBarHoverEnter => {
                if self.m_filter_mouse_events {
                    self.set_scroll_bars_interactive(true);
                }
                false
            }
            WheelHandlerEvent::KeyPress { key, modifiers } => {
                if !self.m_key_navigation_enabled {
                    return false;
                }
                let alt = modifiers.intersects(DEFAULT_HORIZONTAL_SCROLL_MODIFIERS);
                match key {
                    NavigationKey::Left => self.scroll_left(-1.0),
                    NavigationKey::Right => self.scroll_right(-1.0),
                    NavigationKey::Up => self.scroll_up(-1.0),
                    NavigationKey::Down => self.scroll_down(-1.0),
                    NavigationKey::PageUp => {
                        let page = self.page_extent(alt);
                        if alt {
                            self.scroll_left(page)
                        } else {
                            self.scroll_up(page)
                        }
                    }
                    NavigationKey::PageDown => {
                        let page = self.page_extent(alt);
                        if alt {
                            self.scroll_right(page)
                        } else {
                            self.scroll_down(page)
                        }
                    }
                    NavigationKey::Home => self.scroll_to_edge(alt, true),
                    NavigationKey::End => self.scroll_to_edge(alt, false),
                }
            }
            WheelHandlerEvent::Wheel(wheel_input) => {
                if self.m_filter_mouse_events {
                    self.set_scroll_bars_interactive(true);
                }
                self.m_kirigami_wheel_event.initialize_from_event(&wheel_input);
                on_wheel(&mut self.m_kirigami_wheel_event);

                if self.m_kirigami_wheel_event.is_accepted() {
                    return true;
                }

                self.record_wheel_sample(&wheel_input);
                self.set_scrolling(true);

                let scrolled = if self.m_scroll_flickable_target {
                    self.scroll_flickable(
                        wheel_input.pixel_delta,
                        wheel_input.angle_delta,
                        wheel_input.modifiers,
                    )
                } else {
                    false
                };

                // Pixel-delta-only touchpad events must always be accepted so the Flickable
                // does not jump back to where scrolling started.
                let pixel_only_touchpad =
                    wheel_input.angle_delta.is_null() && !wheel_input.pixel_delta.is_null();

                self.m_block_target_wheel || scrolled || pixel_only_touchpad
            }
        }
    }

    fn page_extent(&self, horizontal: bool) -> f64 {
        match &self.m_flickable {
            Some(target) => {
                if horizontal {
                    target.width
                } else {
                    target.height
                }
            }
            None => 0.0,
        }
    }

    fn scroll_to_edge(&mut self, horizontal: bool, start: bool) -> bool {
        let Some(target) = self.m_flickable.as_mut() else {
            return false;
        };
        if horizontal {
            let old_x = target.content_x;
            let new_x = if start {
                target.min_x()
            } else {
                target.max_x()
            };
            target.content_x = new_x;
            (new_x - old_x).abs() > f64::EPSILON
        } else {
            let old_y = target.content_y;
            let new_y = if start {
                target.min_y()
            } else {
                target.max_y()
            };
            target.content_y = new_y;
            (new_y - old_y).abs() > f64::EPSILON
        }
    }

    fn scroll_by(&mut self, dx: f64, dy: f64) -> bool {
        let Some(target) = self.m_flickable.as_mut() else {
            return false;
        };
        let old_x = target.content_x;
        let old_y = target.content_y;
        let new_x = target.clamp_x(old_x + dx);
        let new_y = target.clamp_y(old_y + dy);

        let moved_x = (new_x - old_x).abs() > f64::EPSILON;
        let moved_y = (new_y - old_y).abs() > f64::EPSILON;

        if self.base.smooth_scroll && self.base.duration > 0 {
            if moved_x {
                self.m_x_scroll_animation
                    .start(old_x, new_x, self.base.duration);
            }
            if moved_y {
                self.m_y_scroll_animation
                    .start(old_y, new_y, self.base.duration);
            }
        }

        target.content_x = new_x;
        target.content_y = new_y;
        moved_x || moved_y
    }

    fn set_scroll_bars_interactive(&mut self, interactive: bool) {
        if let Some(target) = self.m_flickable.as_mut() {
            if target.has_vertical_scroll_bar {
                target.vertical_scroll_bar_interactive = interactive;
            }
            if target.has_horizontal_scroll_bar {
                target.horizontal_scroll_bar_interactive = interactive;
            }
        }
    }

    fn record_wheel_sample(&mut self, event: &WheelInputEvent) {
        const MAX_SAMPLES: usize = 8;
        let sample = if !event.pixel_delta.is_null() {
            PointI::new(
                event.pixel_delta.x.round() as i32,
                event.pixel_delta.y.round() as i32,
            )
        } else {
            PointI::new(
                event.angle_delta.x.round() as i32,
                event.angle_delta.y.round() as i32,
            )
        };
        self.m_wheel_events.push_back(sample);
        self.m_timestamps.push_back(event.timestamp_ms);
        while self.m_wheel_events.len() > MAX_SAMPLES {
            self.m_wheel_events.pop_front();
        }
        while self.m_timestamps.len() > MAX_SAMPLES {
            self.m_timestamps.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_flickable() -> FlickableTarget {
        FlickableTarget {
            content_x: 0.0,
            content_y: 100.0,
            content_width: 1000.0,
            content_height: 2000.0,
            width: 400.0,
            height: 500.0,
            has_vertical_scroll_bar: true,
            has_horizontal_scroll_bar: true,
            ..FlickableTarget::default()
        }
    }

    #[test]
    fn test_defaults_and_step_size_reset() {
        let mut handler = WheelHandler::new();
        assert_eq!(handler.vertical_step_size(), 60.0);
        assert_eq!(handler.horizontal_step_size(), 60.0);
        assert_eq!(
            handler.page_scroll_modifiers(),
            DEFAULT_PAGE_SCROLL_MODIFIERS
        );
        assert!(!handler.filter_mouse_events());
        assert!(!handler.key_navigation_enabled());
        assert!(!handler.block_target_wheel());
        assert!(handler.scroll_flickable_target());

        handler.set_vertical_step_size(120.0).unwrap();
        assert_eq!(handler.vertical_step_size(), 120.0);
        handler.reset_vertical_step_size();
        assert_eq!(handler.vertical_step_size(), 60.0);
        assert!(handler.set_horizontal_step_size(-5.0).is_err());
    }

    #[test]
    fn test_wheel_scrolling_angle_page_and_touchpad_acceptance() {
        let mut handler = WheelHandler::new();
        handler.set_target(Some(sample_flickable()));

        // Standard 120-unit downward wheel tick increases content_y by 60.
        let down_wheel = WheelHandlerEvent::Wheel(WheelInputEvent {
            angle_delta: PointF::new(0.0, -120.0),
            ..WheelInputEvent::default()
        });
        assert!(handler.event_filter(&down_wheel));
        assert_eq!(handler.target().unwrap().content_y, 160.0);
        assert!(handler.is_wheel_scrolling());
        assert!(handler.filter_item().visible);

        // Advancing 400ms clears the wheel-scrolling filter state.
        handler.advance_wheel_timer(WHEEL_SCROLLING_DURATION_MS);
        assert!(!handler.is_wheel_scrolling());
        assert!(!handler.filter_item().visible);

        // Page-scroll modifiers scroll by viewport height (500.0).
        let page_up = WheelHandlerEvent::Wheel(WheelInputEvent {
            angle_delta: PointF::new(0.0, 120.0),
            modifiers: DEFAULT_PAGE_SCROLL_MODIFIERS,
            ..WheelInputEvent::default()
        });
        assert!(handler.event_filter(&page_up));
        assert_eq!(handler.target().unwrap().content_y, 0.0);

        // Pixel-delta-only event at boundary is still accepted (prevents jump-back).
        let touchpad_at_top = WheelHandlerEvent::Wheel(WheelInputEvent {
            pixel_delta: PointF::new(0.0, 15.0),
            ..WheelInputEvent::default()
        });
        assert!(handler.event_filter(&touchpad_at_top));
    }

    #[test]
    fn test_on_wheel_hook_acceptance_blocks_scroll() {
        let mut handler = WheelHandler::new();
        handler.set_target(Some(sample_flickable()));

        let ctrl_wheel = WheelHandlerEvent::Wheel(WheelInputEvent {
            angle_delta: PointF::new(0.0, -120.0),
            modifiers: KeyboardModifiers::CONTROL,
            ..WheelInputEvent::default()
        });
        let consumed = handler.event_filter_with_wheel_hook(&ctrl_wheel, |ev| {
            if ev.keyboard_modifiers().contains(KeyboardModifiers::CONTROL) {
                ev.set_accepted(true);
            }
        });
        assert!(consumed);
        // Content position must remain unchanged when onWheel accepts the event.
        assert_eq!(handler.target().unwrap().content_y, 100.0);
    }

    #[test]
    fn test_key_navigation_and_mouse_touch_filtering() {
        let mut handler = WheelHandler::new();
        handler.set_target(Some(sample_flickable()));
        handler.set_key_navigation_enabled(true);
        handler.set_filter_mouse_events(true);

        // Touch makes scrollbars non-interactive and is not blocked.
        assert!(!handler.event_filter(&WheelHandlerEvent::TouchBegin));
        assert!(!handler.target().unwrap().vertical_scroll_bar_interactive);

        // Mouse press is blocked and makes scrollbars interactive again.
        assert!(handler.event_filter(&WheelHandlerEvent::MouseButtonPress));
        assert!(handler.target().unwrap().vertical_scroll_bar_interactive);

        // Alt+End jumps horizontally to max_x (1000 - 400 = 600).
        let alt_end = WheelHandlerEvent::KeyPress {
            key: NavigationKey::End,
            modifiers: KeyboardModifiers::ALT,
        };
        assert!(handler.event_filter(&alt_end));
        assert_eq!(handler.target().unwrap().content_x, 600.0);
    }
}
