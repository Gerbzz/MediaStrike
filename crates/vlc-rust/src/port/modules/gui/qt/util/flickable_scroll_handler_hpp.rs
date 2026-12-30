//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/flickable_scroll_handler.hpp`.
//!
//! Upstream provenance:
//! - Repository: `videolan/vlc`
//! - Path: `modules/gui/qt/util/flickable_scroll_handler.hpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (`GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later version`).
//!
//! Provides `DummyFlickableScrollHandler`, `FlickableScrollHandler`, and supporting QML-style
//! scroll bar and wheel event abstractions for handling wheel scrolling over a Flickable surface.

use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// QML element name registered via `QML_NAMED_ELEMENT(VLCFlickableScrollHandler)`.
pub const QML_ELEMENT_NAME: &str = "VLCFlickableScrollHandler";

/// Default `DummyFlickableScrollHandler::m_scaleFactor`.
pub const DEFAULT_SCALE_FACTOR: f64 = 1.0;

/// Default `DummyFlickableScrollHandler::m_duration` in milliseconds.
pub const DEFAULT_DURATION_MS: i32 = 200;

/// Default `DummyFlickableScrollHandler::m_smoothScroll`.
pub const DEFAULT_SMOOTH_SCROLL: bool = true;

/// Default Qt `QStyleHints::wheelScrollLines()` value used when computing `effectiveScaleFactor`.
pub const DEFAULT_WHEEL_SCROLL_LINES: i32 = 3;

/// Pixel multiplier applied per wheel scroll line (`wheelScrollLines() * 20 * scaleFactor`).
pub const WHEEL_SCROLL_LINES_PIXEL_FACTOR: f64 = 20.0;

/// Standard Qt `QWheelEvent::DefaultDeltasPerStep` (120 eighths of a degree per wheel notch).
pub const DEFAULT_DELTAS_PER_STEP: i32 = 120;

/// Mirrors `QQmlParserStatus` lifecycle hooks implemented by `FlickableScrollHandler`.
pub trait QmlParserStatus {
    /// Called when the QML parser begins instantiating the object (`classBegin`).
    fn class_begin(&mut self);

    /// Called once all QML properties and bindings are assigned (`componentComplete`).
    fn component_complete(&mut self) -> VlcResult<()>;
}

/// Signals emitted by `DummyFlickableScrollHandler` and `FlickableScrollHandler`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FlickableScrollSignal {
    ScaleFactorChanged,
    SmoothScrollChanged,
    DurationChanged,
    Initialized,
    EnabledChanged,
    EffectiveScaleFactorChanged,
    FallbackScrollChanged,
    HandleOnlyPixelDeltaChanged,
}

/// Scroll axis orientation corresponding to `Qt::Orientation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ScrollOrientation {
    Vertical,
    Horizontal,
}

/// Classification of wheel delta units.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ScrollDeltaType {
    Pixel,
    Degree,
}

/// Integer 2D delta vector corresponding to `QPoint` in wheel events.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ScrollDelta2D {
    pub x: i32,
    pub y: i32,
}

impl ScrollDelta2D {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub const fn is_null(self) -> bool {
        self.x == 0 && self.y == 0
    }

    pub const fn manhattan_length(self) -> i32 {
        self.x.saturating_abs().saturating_add(self.y.saturating_abs())
    }
}

/// Keyboard modifier flags relevant to page-scrolling (`Qt::ControlModifier | Qt::ShiftModifier`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WheelModifiers {
    pub shift: bool,
    pub ctrl: bool,
}

impl WheelModifiers {
    pub const fn new(shift: bool, ctrl: bool) -> Self {
        Self { shift, ctrl }
    }

    pub const fn has_page_scroll_modifier(self) -> bool {
        self.shift || self.ctrl
    }
}

/// Pure-Rust representation of a `QWheelEvent` dispatched to `FlickableScrollHandler`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FlickableWheelEvent {
    pub pixel_delta: ScrollDelta2D,
    pub angle_delta: ScrollDelta2D,
    pub modifiers: WheelModifiers,
    pub accepted: bool,
}

impl FlickableWheelEvent {
    pub const fn new(
        pixel_delta: ScrollDelta2D,
        angle_delta: ScrollDelta2D,
        modifiers: WheelModifiers,
    ) -> Self {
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

/// Pure-Rust model of `FlickableScrollHandler::ScrollBar`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScrollBar {
    pub item_id: Option<u64>,
    pub step_size: f64,
    pub has_increase_method: bool,
    pub has_decrease_method: bool,
    pub increase_invocations: u64,
    pub decrease_invocations: u64,
}

impl Default for ScrollBar {
    fn default() -> Self {
        Self {
            item_id: None,
            step_size: 0.0,
            has_increase_method: false,
            has_decrease_method: false,
            increase_invocations: 0,
            decrease_invocations: 0,
        }
    }
}

impl ScrollBar {
    /// Creates an attached scroll bar descriptor bound to an item handle.
    pub fn attached(item_id: u64) -> Self {
        Self {
            item_id: Some(item_id),
            step_size: 0.0,
            has_increase_method: true,
            has_decrease_method: true,
            increase_invocations: 0,
            decrease_invocations: 0,
        }
    }

    /// Mirrors `bool ScrollBar::valid() const { return item != nullptr; }`.
    pub fn valid(&self) -> bool {
        self.item_id.is_some()
    }

    /// Resets the attached scroll bar binding.
    pub fn clear(&mut self) {
        self.item_id = None;
        self.has_increase_method = false;
        self.has_decrease_method = false;
    }
}

/// Pure-Rust state representing the target `QQuickFlickable` properties accessed by
/// `FlickableScrollHandler` (`contentX`, `contentY`, `contentHeight`, `contentWidth`,
/// `height`, `width`, and attached vertical/horizontal scroll bars).
#[derive(Debug, Clone, PartialEq)]
pub struct FlickableTarget {
    pub is_flickable: bool,
    pub content_x: f64,
    pub content_y: f64,
    pub content_width: f64,
    pub content_height: f64,
    pub width: f64,
    pub height: f64,
    pub vertical_scroll_bar_item: Option<u64>,
    pub horizontal_scroll_bar_item: Option<u64>,
}

impl Default for FlickableTarget {
    fn default() -> Self {
        Self {
            is_flickable: true,
            content_x: 0.0,
            content_y: 0.0,
            content_width: 0.0,
            content_height: 0.0,
            width: 0.0,
            height: 0.0,
            vertical_scroll_bar_item: None,
            horizontal_scroll_bar_item: None,
        }
    }
}

impl FlickableTarget {
    /// Creates a valid `QQuickFlickable` target with viewport and content dimensions.
    pub fn new(width: f64, height: f64, content_width: f64, content_height: f64) -> Self {
        Self {
            is_flickable: true,
            content_x: 0.0,
            content_y: 0.0,
            content_width,
            content_height,
            width,
            height,
            vertical_scroll_bar_item: None,
            horizontal_scroll_bar_item: None,
        }
    }
}

/// Base scroll handler configuration mirroring `DummyFlickableScrollHandler`.
#[derive(Debug, Clone, PartialEq)]
pub struct DummyFlickableScrollHandler {
    scale_factor: f64,
    duration: i32,
    smooth_scroll: bool,
    signals: Vec<FlickableScrollSignal>,
}

impl Default for DummyFlickableScrollHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl DummyFlickableScrollHandler {
    /// Constructs a `DummyFlickableScrollHandler` with upstream default properties.
    pub fn new() -> Self {
        Self {
            scale_factor: DEFAULT_SCALE_FACTOR,
            duration: DEFAULT_DURATION_MS,
            smooth_scroll: DEFAULT_SMOOTH_SCROLL,
            signals: Vec::new(),
        }
    }

    pub fn scale_factor(&self) -> f64 {
        self.scale_factor
    }

    pub fn set_scale_factor(&mut self, scale_factor: f64) {
        if !qt_fuzzy_compare(self.scale_factor, scale_factor) {
            self.scale_factor = scale_factor;
            self.signals.push(FlickableScrollSignal::ScaleFactorChanged);
        }
    }

    pub fn smooth_scroll(&self) -> bool {
        self.smooth_scroll
    }

    pub fn set_smooth_scroll(&mut self, smooth_scroll: bool) {
        if self.smooth_scroll != smooth_scroll {
            self.smooth_scroll = smooth_scroll;
            self.signals.push(FlickableScrollSignal::SmoothScrollChanged);
        }
    }

    pub fn duration(&self) -> i32 {
        self.duration
    }

    /// Returns the animation duration expressed as a `VlcTick`.
    pub fn duration_tick(&self) -> VlcTick {
        vlc_tick_from_ms(i64::from(self.duration))
    }

    pub fn set_duration(&mut self, duration: i32) {
        if self.duration != duration {
            self.duration = duration;
            self.signals.push(FlickableScrollSignal::DurationChanged);
        }
    }

    pub fn signals(&self) -> &[FlickableScrollSignal] {
        &self.signals
    }

    pub fn drain_signals(&mut self) -> Vec<FlickableScrollSignal> {
        std::mem::take(&mut self.signals)
    }

    fn emit_signal(&mut self, signal: FlickableScrollSignal) {
        self.signals.push(signal);
    }
}

/// Pure-Rust port of `FlickableScrollHandler` (`VLCFlickableScrollHandler` in QML).
#[derive(Debug, Clone, PartialEq)]
pub struct FlickableScrollHandler {
    base: DummyFlickableScrollHandler,
    target: Option<FlickableTarget>,
    wheel_scroll_lines: i32,
    effective_scale_factor: f64,
    enabled: bool,
    fallback_scroll: bool,
    handle_only_pixel_delta: bool,
    attached: bool,
    initialized: bool,
    scroll_bar_v: ScrollBar,
    scroll_bar_h: ScrollBar,
}

impl Default for FlickableScrollHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl Deref for FlickableScrollHandler {
    type Target = DummyFlickableScrollHandler;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for FlickableScrollHandler {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl FlickableScrollHandler {
    /// Creates a new `FlickableScrollHandler` and initializes `effectiveScaleFactor`.
    pub fn new() -> Self {
        let base = DummyFlickableScrollHandler::new();
        let wheel_scroll_lines = DEFAULT_WHEEL_SCROLL_LINES;
        let effective_scale_factor =
            f64::from(wheel_scroll_lines) * WHEEL_SCROLL_LINES_PIXEL_FACTOR * base.scale_factor();

        let mut handler = Self {
            base,
            target: None,
            wheel_scroll_lines,
            effective_scale_factor,
            enabled: true,
            fallback_scroll: false,
            handle_only_pixel_delta: false,
            attached: false,
            initialized: false,
            scroll_bar_v: ScrollBar::default(),
            scroll_bar_h: ScrollBar::default(),
        };
        handler.recompute_effective_scale_factor();
        handler
    }

    /// Creates a `FlickableScrollHandler` bound to a parent `FlickableTarget`.
    pub fn with_target(target: FlickableTarget) -> Self {
        let mut handler = Self::new();
        handler.target = Some(target);
        handler
    }

    /// Returns the QML element name (`VLCFlickableScrollHandler`).
    pub const fn qml_element_name() -> &'static str {
        QML_ELEMENT_NAME
    }

    /// Returns the current `effectiveScaleFactor`.
    pub fn effective_scale_factor(&self) -> f64 {
        self.effective_scale_factor
    }

    /// Updates `scaleFactor` and recomputes `effectiveScaleFactor` (`wheelScrollLines * 20 * scaleFactor`).
    pub fn set_scale_factor(&mut self, scale_factor: f64) {
        if !qt_fuzzy_compare(self.base.scale_factor(), scale_factor) {
            self.base.set_scale_factor(scale_factor);
            self.recompute_effective_scale_factor();
        }
    }

    /// Updates the platform `wheelScrollLines` hint and recomputes `effectiveScaleFactor`.
    pub fn set_wheel_scroll_lines(&mut self, wheel_scroll_lines: i32) {
        if self.wheel_scroll_lines != wheel_scroll_lines {
            self.wheel_scroll_lines = wheel_scroll_lines;
            self.recompute_effective_scale_factor();
        }
    }

    pub fn wheel_scroll_lines(&self) -> i32 {
        self.wheel_scroll_lines
    }

    /// Mirrors `bool FlickableScrollHandler::enabled() const`.
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Mirrors `void FlickableScrollHandler::setEnabled(bool newEnabled)`.
    pub fn set_enabled(&mut self, new_enabled: bool) {
        if self.enabled == new_enabled {
            return;
        }

        if new_enabled {
            self.attach();
        } else {
            self.detach();
        }

        self.enabled = new_enabled;
        self.base.emit_signal(FlickableScrollSignal::EnabledChanged);
    }

    pub fn fallback_scroll(&self) -> bool {
        self.fallback_scroll
    }

    pub fn set_fallback_scroll(&mut self, fallback_scroll: bool) {
        if self.fallback_scroll != fallback_scroll {
            self.fallback_scroll = fallback_scroll;
            self.base
                .emit_signal(FlickableScrollSignal::FallbackScrollChanged);
        }
    }

    pub fn handle_only_pixel_delta(&self) -> bool {
        self.handle_only_pixel_delta
    }

    pub fn set_handle_only_pixel_delta(&mut self, handle_only_pixel_delta: bool) {
        if self.handle_only_pixel_delta != handle_only_pixel_delta {
            self.handle_only_pixel_delta = handle_only_pixel_delta;
            self.base
                .emit_signal(FlickableScrollSignal::HandleOnlyPixelDeltaChanged);
        }
    }

    pub fn is_attached(&self) -> bool {
        self.attached
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub fn target(&self) -> Option<&FlickableTarget> {
        self.target.as_ref()
    }

    pub fn target_mut(&mut self) -> Option<&mut FlickableTarget> {
        self.target.as_mut()
    }

    pub fn set_target(&mut self, target: Option<FlickableTarget>) {
        if target.is_none() {
            self.detach();
        }
        self.target = target;
    }

    pub fn scroll_bar_v(&self) -> &ScrollBar {
        &self.scroll_bar_v
    }

    pub fn scroll_bar_h(&self) -> &ScrollBar {
        &self.scroll_bar_h
    }

    /// Synchronizes the vertical scroll bar slot with `target.vertical_scroll_bar_item`.
    pub fn adjust_scroll_bar_v(&mut self) {
        let item_id = self.target.as_ref().and_then(|t| t.vertical_scroll_bar_item);
        Self::adjust_scroll_bar(&mut self.scroll_bar_v, item_id);
    }

    /// Synchronizes the horizontal scroll bar slot with `target.horizontal_scroll_bar_item`.
    pub fn adjust_scroll_bar_h(&mut self) {
        let item_id = self
            .target
            .as_ref()
            .and_then(|t| t.horizontal_scroll_bar_item);
        Self::adjust_scroll_bar(&mut self.scroll_bar_h, item_id);
    }

    /// Mirrors `FlickableScrollHandler::eventFilter` for `QEvent::Wheel`.
    ///
    /// Returns `Ok(true)` if the wheel event was accepted and handled, `Ok(false)` if ignored,
    /// or `Err` if no valid target is attached.
    pub fn filter_wheel_event(&mut self, event: &mut FlickableWheelEvent) -> VlcResult<bool> {
        if !self.enabled || !self.attached {
            return Ok(false);
        }
        if self.target.is_none() {
            return Err(VlcError::NoObj);
        }

        let (delta_x, delta_y, delta_type) = if !event.pixel_delta.is_null()
            && (event.pixel_delta.manhattan_length() % DEFAULT_DELTAS_PER_STEP != 0)
        {
            (
                f64::from(event.pixel_delta.x),
                f64::from(event.pixel_delta.y),
                ScrollDeltaType::Pixel,
            )
        } else if !self.handle_only_pixel_delta && !event.angle_delta.is_null() {
            (
                f64::from(event.angle_delta.x) / f64::from(DEFAULT_DELTAS_PER_STEP),
                f64::from(event.angle_delta.y) / f64::from(DEFAULT_DELTAS_PER_STEP),
                ScrollDeltaType::Degree,
            )
        } else {
            return Ok(false);
        };

        let mut r_v = self.dispatch_axis(
            ScrollOrientation::Vertical,
            false,
            delta_x,
            delta_y,
            delta_type,
            event.modifiers,
        );
        let mut r_h = self.dispatch_axis(
            ScrollOrientation::Horizontal,
            false,
            delta_x,
            delta_y,
            delta_type,
            event.modifiers,
        );

        if self.fallback_scroll && !r_v && !r_h {
            if delta_y != 0.0 {
                r_h = self.dispatch_axis(
                    ScrollOrientation::Horizontal,
                    true,
                    delta_x,
                    delta_y,
                    delta_type,
                    event.modifiers,
                );
            } else if delta_x != 0.0 {
                r_v = self.dispatch_axis(
                    ScrollOrientation::Vertical,
                    true,
                    delta_x,
                    delta_y,
                    delta_type,
                    event.modifiers,
                );
            }
        }

        let handled = r_v || r_h;
        if handled {
            event.accept();
        }
        Ok(handled)
    }

    fn recompute_effective_scale_factor(&mut self) {
        self.effective_scale_factor = f64::from(self.wheel_scroll_lines)
            * WHEEL_SCROLL_LINES_PIXEL_FACTOR
            * self.base.scale_factor();
        self.base
            .emit_signal(FlickableScrollSignal::EffectiveScaleFactorChanged);
    }

    fn attach(&mut self) {
        if self.target.is_some() {
            self.attached = true;
        }
    }

    fn detach(&mut self) {
        self.attached = false;
    }

    fn adjust_scroll_bar(scroll_bar: &mut ScrollBar, item_id: Option<u64>) {
        match item_id {
            Some(id) => {
                scroll_bar.item_id = Some(id);
                scroll_bar.has_decrease_method = true;
                scroll_bar.has_increase_method = true;
            }
            None => scroll_bar.clear(),
        }
    }

    fn dispatch_axis(
        &mut self,
        orientation: ScrollOrientation,
        fallback: bool,
        delta_x: f64,
        delta_y: f64,
        delta_type: ScrollDeltaType,
        modifiers: WheelModifiers,
    ) -> bool {
        let vertical = orientation == ScrollOrientation::Vertical;
        let source_vertical = if fallback { !vertical } else { vertical };
        let mut delta = if source_vertical { delta_y } else { delta_x };
        let mut effective_type = delta_type;

        if delta != 0.0 && modifiers.has_page_scroll_modifier() {
            let page_size = match self.target.as_ref() {
                Some(t) => {
                    if vertical {
                        t.height
                    } else {
                        t.width
                    }
                }
                None => return false,
            };
            effective_type = ScrollDeltaType::Pixel;
            delta = page_size * if delta > 0.0 { 1.0 } else { -1.0 };
        }

        if delta != 0.0 && self.apply_scroll(vertical, delta, effective_type) {
            return true;
        }
        false
    }

    fn apply_scroll(&mut self, vertical: bool, delta: f64, delta_type: ScrollDeltaType) -> bool {
        let effective_scale = self.effective_scale_factor;
        let Some(target) = self.target.as_mut() else {
            return false;
        };

        let content_size = if vertical {
            target.content_height
        } else {
            target.content_width
        };
        let pos = if vertical {
            target.content_y
        } else {
            target.content_x
        };
        let size = if vertical {
            target.height
        } else {
            target.width
        };

        if content_size < size || pos >= content_size {
            return false;
        }

        let max_pos = (content_size - size).max(0.0);
        let scroll_bar = if vertical {
            &mut self.scroll_bar_v
        } else {
            &mut self.scroll_bar_h
        };

        let new_pos = if scroll_bar.valid() {
            let mut new_step_size = delta;
            if delta_type == ScrollDeltaType::Degree {
                new_step_size *= effective_scale / content_size;
            } else {
                new_step_size *= 1.0 / content_size;
            }

            let clamped_step = new_step_size.abs().clamp(0.0, 1.0);
            scroll_bar.step_size = clamped_step;

            let step_pixels = clamped_step * content_size;
            if new_step_size > 0.0 {
                if scroll_bar.has_decrease_method {
                    scroll_bar.decrease_invocations =
                        scroll_bar.decrease_invocations.saturating_add(1);
                }
                (pos - step_pixels).clamp(0.0, max_pos)
            } else {
                if scroll_bar.has_increase_method {
                    scroll_bar.increase_invocations =
                        scroll_bar.increase_invocations.saturating_add(1);
                }
                (pos + step_pixels).clamp(0.0, max_pos)
            }
        } else {
            let mut next = pos;
            if delta_type == ScrollDeltaType::Degree {
                next -= effective_scale * delta;
            } else {
                next -= delta;
            }
            next.clamp(0.0, max_pos)
        };

        if vertical {
            target.content_y = new_pos;
        } else {
            target.content_x = new_pos;
        }

        !qt_fuzzy_compare(new_pos, pos)
    }
}

impl QmlParserStatus for FlickableScrollHandler {
    fn class_begin(&mut self) {}

    fn component_complete(&mut self) -> VlcResult<()> {
        let Some(target) = self.target.as_ref() else {
            return Err(VlcError::NoObj);
        };
        if !target.is_flickable {
            return Err(VlcError::InvalidArg(
                "Parent is not QQuickFlickable!".to_string(),
            ));
        }

        self.adjust_scroll_bar_v();
        self.adjust_scroll_bar_h();

        if self.enabled() {
            self.attach();
        }

        self.initialized = true;
        self.base.emit_signal(FlickableScrollSignal::Initialized);
        Ok(())
    }
}

impl Drop for FlickableScrollHandler {
    fn drop(&mut self) {
        self.detach();
    }
}

/// Matches Qt's `qFuzzyCompare(double, double)` semantics.
fn qt_fuzzy_compare(p1: f64, p2: f64) -> bool {
    (p1 - p2).abs() * 1_000_000_000_000.0 <= p1.abs().min(p2.abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_effective_scale_factor_match_upstream() {
        let mut handler = FlickableScrollHandler::new();
        assert_eq!(
            FlickableScrollHandler::qml_element_name(),
            "VLCFlickableScrollHandler"
        );
        assert!((handler.scale_factor() - 1.0).abs() < 1e-12);
        assert_eq!(handler.duration(), 200);
        assert_eq!(handler.duration_tick(), vlc_tick_from_ms(200));
        assert!(handler.smooth_scroll());
        assert!(handler.enabled());
        assert!(!handler.fallback_scroll());
        assert!(!handler.handle_only_pixel_delta());
        assert!((handler.effective_scale_factor() - 60.0).abs() < 1e-12);

        handler.set_scale_factor(2.5);
        assert!((handler.effective_scale_factor() - 150.0).abs() < 1e-12);
        let sigs = handler.drain_signals();
        assert!(sigs.contains(&FlickableScrollSignal::ScaleFactorChanged));
        assert!(sigs.contains(&FlickableScrollSignal::EffectiveScaleFactorChanged));
    }

    #[test]
    fn component_complete_validates_flickable_and_attaches() {
        let non_flickable = FlickableTarget {
            is_flickable: false,
            ..FlickableTarget::default()
        };
        let mut bad_handler = FlickableScrollHandler::with_target(non_flickable);
        bad_handler.class_begin();
        assert!(matches!(
            bad_handler.component_complete(),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(!bad_handler.is_attached());

        let mut target = FlickableTarget::new(400.0, 300.0, 400.0, 1200.0);
        target.vertical_scroll_bar_item = Some(42);
        let mut handler = FlickableScrollHandler::with_target(target);
        handler.component_complete().expect("flickable target completes");
        assert!(handler.is_initialized());
        assert!(handler.is_attached());
        assert!(handler.scroll_bar_v().valid());
        assert!(!handler.scroll_bar_h().valid());

        handler.set_enabled(false);
        assert!(!handler.enabled());
        assert!(!handler.is_attached());
    }

    #[test]
    fn wheel_event_scrolls_content_and_respects_fallback_and_modifiers() {
        let target = FlickableTarget::new(200.0, 100.0, 600.0, 100.0);
        let mut handler = FlickableScrollHandler::with_target(target);
        handler.component_complete().unwrap();
        handler.set_fallback_scroll(true);

        // Vertical wheel over horizontally-only scrollable flickable falls back to horizontal.
        let mut wheel = FlickableWheelEvent::new(
            ScrollDelta2D::default(),
            ScrollDelta2D::new(0, -120),
            WheelModifiers::default(),
        );
        assert!(handler.filter_wheel_event(&mut wheel).unwrap());
        assert!(wheel.accepted);
        assert!((handler.target().unwrap().content_x - 60.0).abs() < 1e-9);

        // Shift/Ctrl turns scroll into a full viewport page scroll.
        let mut page_wheel = FlickableWheelEvent::new(
            ScrollDelta2D::default(),
            ScrollDelta2D::new(0, -120),
            WheelModifiers::new(true, false),
        );
        assert!(handler.filter_wheel_event(&mut page_wheel).unwrap());
        assert!((handler.target().unwrap().content_x - 260.0).abs() < 1e-9);
    }

    #[test]
    fn attached_scrollbar_updates_step_size_and_invokes_methods() {
        let mut target = FlickableTarget::new(300.0, 200.0, 300.0, 1000.0);
        target.vertical_scroll_bar_item = Some(7);
        let mut handler = FlickableScrollHandler::with_target(target);
        handler.component_complete().unwrap();

        let mut wheel = FlickableWheelEvent::new(
            ScrollDelta2D::default(),
            ScrollDelta2D::new(0, -120),
            WheelModifiers::default(),
        );
        assert!(handler.filter_wheel_event(&mut wheel).unwrap());
        assert_eq!(handler.scroll_bar_v().increase_invocations, 1);
        assert_eq!(handler.scroll_bar_v().decrease_invocations, 0);
        assert!((handler.scroll_bar_v().step_size - 0.06).abs() < 1e-9);
        assert!((handler.target().unwrap().content_y - 60.0).abs() < 1e-9);
    }
}
