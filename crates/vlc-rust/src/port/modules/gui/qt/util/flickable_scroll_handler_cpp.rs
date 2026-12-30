//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/flickable_scroll_handler.cpp`
//! (and companion declarations from `modules/gui/qt/util/flickable_scroll_handler.hpp`).
//!
//! Copyright (C) 2021 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later),
//! consistent with upstream `videolan/vlc` Qt module licensing.
//!
//! Implements wheel-to-flickable scroll translation with pixel-delta vs. angle-delta
//! normalization, attached ScrollBar `stepSize` driving, Shift/Ctrl page scrolling,
//! fallback cross-axis scrolling, and enable/attach lifecycle management.

use crate::prelude::*;

/// Mirrors `#define OVERRIDE_SCROLLBAR_STEPSIZE true`.
pub const OVERRIDE_SCROLLBAR_STEPSIZE: bool = true;

/// Mirrors `#define PAGE_SCROLL_SHIFT_OR_CTRL true`.
pub const PAGE_SCROLL_SHIFT_OR_CTRL: bool = true;

/// Standard Qt wheel step (`QWheelEvent::DefaultDeltasPerStep`, 15 degrees in eighths of a degree).
pub const DEFAULT_DELTAS_PER_STEP: i32 = 120;

/// Default platform `QStyleHints::wheelScrollLines()` value.
pub const DEFAULT_WHEEL_SCROLL_LINES: i32 = 3;

/// Multiplier applied to `wheelScrollLines()` in `FlickableScrollHandler`.
pub const WHEEL_SCROLL_LINES_MULTIPLIER: f64 = 20.0;

/// Default `DummyFlickableScrollHandler::m_scaleFactor`.
pub const DEFAULT_SCALE_FACTOR: f64 = 1.0;

/// Default `DummyFlickableScrollHandler::m_duration` (milliseconds).
pub const DEFAULT_DURATION_MS: i32 = 200;

/// Default `DummyFlickableScrollHandler::m_smoothScroll`.
pub const DEFAULT_SMOOTH_SCROLL: bool = true;

/// Integer 2D delta/coordinate pair mirroring `QPoint`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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

    /// Mirrors `QPoint::manhattanLength()`.
    pub const fn manhattan_length(self) -> i32 {
        self.x.saturating_abs().saturating_add(self.y.saturating_abs())
    }

    /// Mirrors `QPoint::operator/(qreal)` rounding semantics (`qRound`).
    pub fn div_rounded(self, divisor: i32) -> Self {
        if divisor == 0 {
            return Self::default();
        }
        let d = divisor as f64;
        Self {
            x: (self.x as f64 / d).round() as i32,
            y: (self.y as f64 / d).round() as i32,
        }
    }
}

/// Axis orientation mirroring `Qt::Orientation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Orientation {
    Vertical,
    Horizontal,
}

/// Keyboard modifier flags relevant to wheel page-scrolling.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct KeyboardModifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub meta: bool,
}

impl KeyboardModifiers {
    pub const fn has_page_scroll_modifier(self) -> bool {
        self.shift || self.control
    }
}

/// Internal wheel delta classification (`Type::Pixel` / `Type::Degree`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DeltaType {
    Pixel,
    Degree,
}

/// Mouse wheel event state mirroring `QWheelEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WheelEvent {
    pub pixel_delta: Point,
    pub angle_delta: Point,
    pub modifiers: KeyboardModifiers,
    pub accepted: bool,
}

impl WheelEvent {
    pub const fn new(pixel_delta: Point, angle_delta: Point, modifiers: KeyboardModifiers) -> Self {
        Self {
            pixel_delta,
            angle_delta,
            modifiers,
            accepted: false,
        }
    }

    pub fn accept(&mut self) {
        self.accepted = true;
    }
}

/// Event wrapper passed to `FlickableScrollHandler::event_filter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum InputEvent {
    Wheel(WheelEvent),
    Other,
}

/// Signals emitted by `DummyFlickableScrollHandler` and `FlickableScrollHandler`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum HandlerSignal {
    ScaleFactorChanged,
    SmoothScrollChanged,
    DurationChanged,
    Initialized,
    EnabledChanged,
    EffectiveScaleFactorChanged,
    FallbackScrollChanged,
    HandleOnlyPixelDeltaChanged,
}

/// Attached `ScrollBar` descriptor (`FlickableScrollHandler::ScrollBar`).
#[derive(Debug, Clone, PartialEq)]
pub struct ScrollBarState {
    pub valid: bool,
    pub step_size: f64,
    pub increase_count: u64,
    pub decrease_count: u64,
}

impl Default for ScrollBarState {
    fn default() -> Self {
        Self {
            valid: false,
            step_size: 0.0,
            increase_count: 0,
            decrease_count: 0,
        }
    }
}

impl ScrollBarState {
    pub fn new_valid(initial_step_size: f64) -> Self {
        Self {
            valid: true,
            step_size: initial_step_size,
            increase_count: 0,
            decrease_count: 0,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.valid
    }
}

/// State of the parent `QQuickFlickable` target item inspected and mutated by the handler.
#[derive(Debug, Clone, PartialEq)]
pub struct FlickableTarget {
    pub is_quick_flickable: bool,
    pub content_x: f64,
    pub content_y: f64,
    pub content_width: f64,
    pub content_height: f64,
    pub width: f64,
    pub height: f64,
    pub scroll_bar_v: ScrollBarState,
    pub scroll_bar_h: ScrollBarState,
    pub event_filter_installed: bool,
}

impl Default for FlickableTarget {
    fn default() -> Self {
        Self {
            is_quick_flickable: true,
            content_x: 0.0,
            content_y: 0.0,
            content_width: 0.0,
            content_height: 0.0,
            width: 0.0,
            height: 0.0,
            scroll_bar_v: ScrollBarState::default(),
            scroll_bar_h: ScrollBarState::default(),
            event_filter_installed: false,
        }
    }
}

impl FlickableTarget {
    pub fn new(width: f64, height: f64, content_width: f64, content_height: f64) -> Self {
        Self {
            is_quick_flickable: true,
            width,
            height,
            content_width,
            content_height,
            ..Self::default()
        }
    }

    pub fn non_flickable() -> Self {
        Self {
            is_quick_flickable: false,
            ..Self::default()
        }
    }

    fn apply_scroll_bar_action(&mut self, vertical: bool, decrease: bool) {
        let (content_size, size, pos, bar) = if vertical {
            (
                self.content_height,
                self.height,
                &mut self.content_y,
                &mut self.scroll_bar_v,
            )
        } else {
            (
                self.content_width,
                self.width,
                &mut self.content_x,
                &mut self.scroll_bar_h,
            )
        };

        if decrease {
            bar.decrease_count = bar.decrease_count.saturating_add(1);
        } else {
            bar.increase_count = bar.increase_count.saturating_add(1);
        }

        let delta_px = bar.step_size * content_size;
        let max_pos = (content_size - size).max(0.0);
        let next = if decrease { *pos - delta_px } else { *pos + delta_px };
        *pos = next.clamp(0.0, max_pos);
    }
}

/// Qt's `qFuzzyCompare(double, double)` equivalence.
pub fn q_fuzzy_compare(p1: f64, p2: f64) -> bool {
    (p1 - p2).abs() * 1_000_000_000_000.0 <= p1.abs().min(p2.abs())
}

/// Base properties corresponding to `DummyFlickableScrollHandler`.
#[derive(Debug, Clone, PartialEq)]
pub struct DummyFlickableScrollHandler {
    pub scale_factor: f64,
    pub duration: i32,
    pub smooth_scroll: bool,
}

impl Default for DummyFlickableScrollHandler {
    fn default() -> Self {
        Self {
            scale_factor: DEFAULT_SCALE_FACTOR,
            duration: DEFAULT_DURATION_MS,
            smooth_scroll: DEFAULT_SMOOTH_SCROLL,
        }
    }
}

/// Pure-Rust equivalent of `FlickableScrollHandler` (`VLCFlickableScrollHandler`).
#[derive(Debug, Clone, PartialEq)]
pub struct FlickableScrollHandler {
    pub base: DummyFlickableScrollHandler,
    wheel_scroll_lines: i32,
    effective_scale_factor: f64,
    enabled: bool,
    fallback_scroll: bool,
    handle_only_pixel_delta: bool,
    initialized: bool,
    attached: bool,
    signals: Vec<HandlerSignal>,
}

impl Default for FlickableScrollHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl FlickableScrollHandler {
    /// Constructs a `FlickableScrollHandler` and initializes `effectiveScaleFactor`
    /// as in `FlickableScrollHandler::FlickableScrollHandler`.
    pub fn new() -> Self {
        Self::with_wheel_scroll_lines(DEFAULT_WHEEL_SCROLL_LINES)
    }

    /// Constructs a handler with a custom platform `wheelScrollLines()` setting.
    pub fn with_wheel_scroll_lines(wheel_scroll_lines: i32) -> Self {
        let mut handler = Self {
            base: DummyFlickableScrollHandler::default(),
            wheel_scroll_lines,
            effective_scale_factor: 0.0,
            enabled: true,
            fallback_scroll: false,
            handle_only_pixel_delta: false,
            initialized: false,
            attached: false,
            signals: Vec::new(),
        };
        handler.emit_scale_factor_changed();
        handler
    }

    fn recompute_effective_scale_factor(&mut self) {
        self.effective_scale_factor =
            self.wheel_scroll_lines as f64 * WHEEL_SCROLL_LINES_MULTIPLIER * self.base.scale_factor;
        self.signals.push(HandlerSignal::EffectiveScaleFactorChanged);
    }

    fn emit_scale_factor_changed(&mut self) {
        self.signals.push(HandlerSignal::ScaleFactorChanged);
        self.recompute_effective_scale_factor();
    }

    /// Mirrors `FlickableScrollHandler::classBegin()`.
    pub fn class_begin(&mut self) {}

    /// Mirrors `FlickableScrollHandler::componentComplete()`.
    pub fn component_complete(&mut self, target: &mut FlickableTarget) -> VlcResult<()> {
        if !target.is_quick_flickable {
            return Err(VlcError::InvalidArg(
                "Parent is not QQuickFlickable!".to_string(),
            ));
        }

        self.adjust_scroll_bar_v(target);
        self.adjust_scroll_bar_h(target);

        if self.enabled {
            self.attach(target);
        }

        self.initialized = true;
        self.signals.push(HandlerSignal::Initialized);
        Ok(())
    }

    /// Mirrors `FlickableScrollHandler::attach()`.
    pub fn attach(&mut self, target: &mut FlickableTarget) {
        target.event_filter_installed = true;
        self.attached = true;
    }

    /// Mirrors `FlickableScrollHandler::detach()`.
    pub fn detach(&mut self, target: &mut FlickableTarget) {
        target.event_filter_installed = false;
        self.attached = false;
    }

    /// Mirrors `FlickableScrollHandler::adjustScrollBarV()`.
    pub fn adjust_scroll_bar_v(&mut self, target: &mut FlickableTarget) {
        Self::adjust_scroll_bar(&mut target.scroll_bar_v);
    }

    /// Mirrors `FlickableScrollHandler::adjustScrollBarH()`.
    pub fn adjust_scroll_bar_h(&mut self, target: &mut FlickableTarget) {
        Self::adjust_scroll_bar(&mut target.scroll_bar_h);
    }

    fn adjust_scroll_bar(scroll_bar: &mut ScrollBarState) {
        if !scroll_bar.is_valid() {
            scroll_bar.step_size = 0.0;
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Mirrors `FlickableScrollHandler::setEnabled(bool)`.
    pub fn set_enabled(&mut self, new_enabled: bool, target: Option<&mut FlickableTarget>) {
        if self.enabled == new_enabled {
            return;
        }

        if let Some(t) = target {
            if new_enabled {
                self.attach(t);
            } else {
                self.detach(t);
            }
        } else {
            self.attached = new_enabled;
        }

        self.enabled = new_enabled;
        self.signals.push(HandlerSignal::EnabledChanged);
    }

    pub fn scale_factor(&self) -> f64 {
        self.base.scale_factor
    }

    pub fn set_scale_factor(&mut self, scale_factor: f64) {
        if q_fuzzy_compare(self.base.scale_factor, scale_factor) {
            return;
        }
        self.base.scale_factor = scale_factor;
        self.emit_scale_factor_changed();
    }

    pub fn smooth_scroll(&self) -> bool {
        self.base.smooth_scroll
    }

    pub fn set_smooth_scroll(&mut self, smooth_scroll: bool) {
        if self.base.smooth_scroll == smooth_scroll {
            return;
        }
        self.base.smooth_scroll = smooth_scroll;
        self.signals.push(HandlerSignal::SmoothScrollChanged);
    }

    pub fn duration(&self) -> i32 {
        self.base.duration
    }

    pub fn set_duration(&mut self, duration: i32) {
        if self.base.duration == duration {
            return;
        }
        self.base.duration = duration;
        self.signals.push(HandlerSignal::DurationChanged);
    }

    pub fn fallback_scroll(&self) -> bool {
        self.fallback_scroll
    }

    pub fn set_fallback_scroll(&mut self, fallback_scroll: bool) {
        if self.fallback_scroll == fallback_scroll {
            return;
        }
        self.fallback_scroll = fallback_scroll;
        self.signals.push(HandlerSignal::FallbackScrollChanged);
    }

    pub fn handle_only_pixel_delta(&self) -> bool {
        self.handle_only_pixel_delta
    }

    pub fn set_handle_only_pixel_delta(&mut self, handle_only_pixel_delta: bool) {
        if self.handle_only_pixel_delta == handle_only_pixel_delta {
            return;
        }
        self.handle_only_pixel_delta = handle_only_pixel_delta;
        self.signals.push(HandlerSignal::HandleOnlyPixelDeltaChanged);
    }

    pub fn effective_scale_factor(&self) -> f64 {
        self.effective_scale_factor
    }

    pub fn wheel_scroll_lines(&self) -> i32 {
        self.wheel_scroll_lines
    }

    pub fn set_wheel_scroll_lines(&mut self, wheel_scroll_lines: i32) {
        if self.wheel_scroll_lines == wheel_scroll_lines {
            return;
        }
        self.wheel_scroll_lines = wheel_scroll_lines;
        self.recompute_effective_scale_factor();
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub fn is_attached(&self) -> bool {
        self.attached
    }

    pub fn signals(&self) -> &[HandlerSignal] {
        &self.signals
    }

    pub fn take_signals(&mut self) -> Vec<HandlerSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Mirrors `FlickableScrollHandler::eventFilter(QObject *, QEvent *)`.
    pub fn event_filter(&mut self, target: &mut FlickableTarget, event: &mut InputEvent) -> bool {
        if !self.attached || !target.event_filter_installed {
            return false;
        }

        match event {
            InputEvent::Wheel(wheel) => self.handle_wheel(target, wheel),
            InputEvent::Other => false,
        }
    }

    /// Executes the wheel-handling core of `FlickableScrollHandler::eventFilter`.
    pub fn handle_wheel(&mut self, target: &mut FlickableTarget, wheel: &mut WheelEvent) -> bool {
        let (ev_delta, ev_type) = if !wheel.pixel_delta.is_null()
            && (wheel.pixel_delta.manhattan_length() % DEFAULT_DELTAS_PER_STEP) != 0
        {
            (wheel.pixel_delta, DeltaType::Pixel)
        } else if !self.handle_only_pixel_delta && !wheel.angle_delta.is_null() {
            (
                wheel.angle_delta.div_rounded(DEFAULT_DELTAS_PER_STEP),
                DeltaType::Degree,
            )
        } else {
            return false;
        };

        let mut r_v = self.handle_axis(target, wheel, ev_delta, ev_type, Orientation::Vertical, false);
        let mut r_h = self.handle_axis(
            target,
            wheel,
            ev_delta,
            ev_type,
            Orientation::Horizontal,
            false,
        );

        if self.fallback_scroll && !r_v && !r_h {
            if ev_delta.y != 0 {
                r_h = self.handle_axis(
                    target,
                    wheel,
                    ev_delta,
                    ev_type,
                    Orientation::Horizontal,
                    true,
                );
            } else if ev_delta.x != 0 {
                r_v = self.handle_axis(
                    target,
                    wheel,
                    ev_delta,
                    ev_type,
                    Orientation::Vertical,
                    true,
                );
            }
        }

        r_v || r_h
    }

    fn handle_axis(
        &self,
        target: &mut FlickableTarget,
        wheel: &mut WheelEvent,
        ev_delta: Point,
        ev_type: DeltaType,
        orientation: Orientation,
        fallback: bool,
    ) -> bool {
        let vertical = orientation == Orientation::Vertical;
        let use_vertical_delta = if fallback { !vertical } else { vertical };
        let mut delta = if use_vertical_delta {
            ev_delta.y as f64
        } else {
            ev_delta.x as f64
        };
        let mut delta_type = ev_type;

        if PAGE_SCROLL_SHIFT_OR_CTRL
            && delta != 0.0
            && wheel.modifiers.has_page_scroll_modifier()
        {
            delta_type = DeltaType::Pixel;
            let page_size = if use_vertical_delta {
                target.height
            } else {
                target.width
            };
            delta = page_size * if delta > 0.0 { 1.0 } else { -1.0 };
        }

        if delta != 0.0 && self.apply_scroll(target, vertical, delta, delta_type) {
            wheel.accept();
            return true;
        }

        false
    }

    fn apply_scroll(
        &self,
        target: &mut FlickableTarget,
        vertical: bool,
        delta: f64,
        delta_type: DeltaType,
    ) -> bool {
        let (content_size, pos, size, has_valid_bar) = if vertical {
            (
                target.content_height,
                target.content_y,
                target.height,
                target.scroll_bar_v.is_valid(),
            )
        } else {
            (
                target.content_width,
                target.content_x,
                target.width,
                target.scroll_bar_h.is_valid(),
            )
        };

        if content_size < size || pos >= content_size {
            return false;
        }

        if has_valid_bar {
            let prev_step_size = if vertical {
                target.scroll_bar_v.step_size
            } else {
                target.scroll_bar_h.step_size
            };

            let mut new_step_size = delta;
            if delta_type == DeltaType::Degree {
                new_step_size *= self.effective_scale_factor / content_size;
            } else {
                new_step_size *= 1.0 / content_size;
            }

            let bounded_step = new_step_size.abs().clamp(0.0, 1.0);
            if vertical {
                target.scroll_bar_v.step_size = bounded_step;
            } else {
                target.scroll_bar_h.step_size = bounded_step;
            }

            let decrease = new_step_size > 0.0;
            target.apply_scroll_bar_action(vertical, decrease);

            if !OVERRIDE_SCROLLBAR_STEPSIZE {
                if vertical {
                    target.scroll_bar_v.step_size = prev_step_size;
                } else {
                    target.scroll_bar_h.step_size = prev_step_size;
                }
            }
        } else {
            let mut new_pos = pos;
            if delta_type == DeltaType::Degree {
                new_pos -= self.effective_scale_factor * delta;
            } else {
                new_pos -= delta;
            }

            let max_pos = (content_size - size).max(0.0);
            new_pos = new_pos.clamp(0.0, max_pos);

            if vertical {
                target.content_y = new_pos;
            } else {
                target.content_x = new_pos;
            }
        }

        let current_pos = if vertical {
            target.content_y
        } else {
            target.content_x
        };
        !q_fuzzy_compare(current_pos, pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialization_and_effective_scale_factor() {
        let mut handler = FlickableScrollHandler::new();
        assert!((handler.effective_scale_factor() - 60.0).abs() < 1e-12);
        assert!(handler.enabled());
        assert!(!handler.fallback_scroll());
        assert!(!handler.handle_only_pixel_delta());
        assert_eq!(
            handler.take_signals(),
            vec![
                HandlerSignal::ScaleFactorChanged,
                HandlerSignal::EffectiveScaleFactorChanged,
            ]
        );

        handler.set_scale_factor(2.5);
        assert!((handler.effective_scale_factor() - 150.0).abs() < 1e-12);

        let mut bad_target = FlickableTarget::non_flickable();
        assert!(handler.component_complete(&mut bad_target).is_err());

        let mut target = FlickableTarget::new(400.0, 300.0, 400.0, 1000.0);
        assert!(handler.component_complete(&mut target).is_ok());
        assert!(handler.is_initialized());
        assert!(handler.is_attached());
        assert!(target.event_filter_installed);
    }

    #[test]
    fn direct_property_scroll_degree_and_pixel_deltas() {
        let mut handler = FlickableScrollHandler::new();
        let mut target = FlickableTarget::new(400.0, 300.0, 400.0, 1000.0);
        handler.component_complete(&mut target).unwrap();

        // Scroll down by 1 standard wheel notch (-120 angle delta => -1 step => +60 px).
        let mut ev_down = InputEvent::Wheel(WheelEvent::new(
            Point::default(),
            Point::new(0, -DEFAULT_DELTAS_PER_STEP),
            KeyboardModifiers::default(),
        ));
        assert!(handler.event_filter(&mut target, &mut ev_down));
        assert!((target.content_y - 60.0).abs() < 1e-12);
        assert!(matches!(ev_down, InputEvent::Wheel(w) if w.accepted));

        // Pixel delta that is a non-multiple of 120 takes precedence over angle delta.
        let mut ev_pixel = InputEvent::Wheel(WheelEvent::new(
            Point::new(0, 25),
            Point::new(0, -120),
            KeyboardModifiers::default(),
        ));
        assert!(handler.event_filter(&mut target, &mut ev_pixel));
        assert!((target.content_y - 35.0).abs() < 1e-12);

        // Pixel delta that is an exact multiple of 120 falls back to angle delta.
        let mut ev_synth = InputEvent::Wheel(WheelEvent::new(
            Point::new(0, 120),
            Point::new(0, -120),
            KeyboardModifiers::default(),
        ));
        assert!(handler.event_filter(&mut target, &mut ev_synth));
        assert!((target.content_y - 95.0).abs() < 1e-12);

        // handleOnlyPixelDelta ignores angle-only events.
        handler.set_handle_only_pixel_delta(true);
        let mut ev_ignored = InputEvent::Wheel(WheelEvent::new(
            Point::default(),
            Point::new(0, -120),
            KeyboardModifiers::default(),
        ));
        assert!(!handler.event_filter(&mut target, &mut ev_ignored));
        assert!((target.content_y - 95.0).abs() < 1e-12);
    }

    #[test]
    fn scrollbar_stepsize_and_page_scroll_modifiers() {
        let mut handler = FlickableScrollHandler::new();
        let mut target = FlickableTarget::new(400.0, 300.0, 400.0, 1200.0);
        target.scroll_bar_v = ScrollBarState::new_valid(0.05);
        handler.component_complete(&mut target).unwrap();

        // Normal wheel down: stepSize = 60 / 1200 = 0.05, calls increase().
        let mut ev_bar = InputEvent::Wheel(WheelEvent::new(
            Point::default(),
            Point::new(0, -120),
            KeyboardModifiers::default(),
        ));
        assert!(handler.event_filter(&mut target, &mut ev_bar));
        assert!((target.scroll_bar_v.step_size - 0.05).abs() < 1e-12);
        assert_eq!(target.scroll_bar_v.increase_count, 1);
        assert_eq!(target.scroll_bar_v.decrease_count, 0);
        assert!((target.content_y - 60.0).abs() < 1e-12);

        // Shift/Ctrl modifier triggers full-page scroll (height = 300 => stepSize = 300/1200 = 0.25).
        let mut ev_page = InputEvent::Wheel(WheelEvent::new(
            Point::default(),
            Point::new(0, -120),
            KeyboardModifiers {
                shift: true,
                ..KeyboardModifiers::default()
            },
        ));
        assert!(handler.event_filter(&mut target, &mut ev_page));
        assert!((target.scroll_bar_v.step_size - 0.25).abs() < 1e-12);
        assert_eq!(target.scroll_bar_v.increase_count, 2);
        assert!((target.content_y - 360.0).abs() < 1e-12);
    }

    #[test]
    fn fallback_scroll_and_enable_toggle() {
        let mut handler = FlickableScrollHandler::new();
        handler.set_fallback_scroll(true);
        // Only horizontally scrollable: width=300, content_width=1000, height=300, content_height=300.
        let mut target = FlickableTarget::new(300.0, 300.0, 1000.0, 300.0);
        handler.component_complete(&mut target).unwrap();

        // Vertical wheel delta cannot scroll vertically, so fallback scrolls horizontally.
        let mut ev = InputEvent::Wheel(WheelEvent::new(
            Point::default(),
            Point::new(0, -120),
            KeyboardModifiers::default(),
        ));
        assert!(handler.event_filter(&mut target, &mut ev));
        assert!((target.content_x - 60.0).abs() < 1e-12);
        assert!((target.content_y - 0.0).abs() < 1e-12);

        // Disabling detaches the event filter so subsequent events pass through unhandled.
        handler.set_enabled(false, Some(&mut target));
        assert!(!handler.is_attached());
        assert!(!target.event_filter_installed);

        let mut ev_disabled = InputEvent::Wheel(WheelEvent::new(
            Point::default(),
            Point::new(0, -120),
            KeyboardModifiers::default(),
        ));
        assert!(!handler.event_filter(&mut target, &mut ev_disabled));
        assert!((target.content_x - 60.0).abs() < 1e-12);
    }
}
