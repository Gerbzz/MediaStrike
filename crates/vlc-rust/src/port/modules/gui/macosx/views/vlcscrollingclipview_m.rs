//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCScrollingClipView.m`.
//!
//! Copyright (C) 2015 VLC authors and VideoLAN
//! Author: Marvin Scholz <epirat07@gmail.com>
//!
//! Ported under the upstream GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option) any
//! later version (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;
use std::time::{SystemTime, UNIX_EPOCH};

/// Timer cadence in seconds used by `VLCScrollingClipView` (`0.025` s / 25 ms).
pub const SCROLL_TIMER_INTERVAL_SECS: f64 = 0.025;

/// Delay in seconds before auto-scrolling begins from the top (`2.0` s).
pub const SCROLL_START_DELAY_SECS: f64 = 2.0;

/// Vertical scroll increment in points applied on each active tick (`0.5`).
pub const SCROLL_STEP_POINTS: f64 = 0.5;

/// Timer cadence expressed as a VLC microsecond tick (`25 ms`).
pub const SCROLL_TIMER_INTERVAL_TICK: VlcTick = vlc_tick_from_ms(25);

/// Initial delay before auto-scrolling expressed as a VLC microsecond tick (`2 s`).
pub const SCROLL_START_DELAY_TICK: VlcTick = vlc_tick_from_sec(2);

/// Seconds between Unix epoch (1970-01-01) and Cocoa reference date (2001-01-01).
const APPLE_REFERENCE_EPOCH_OFFSET_SECS: f64 = 978_307_200.0;

/// 2D point corresponding to Cocoa `NSPoint` / `CGPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollPoint {
    pub x: f64,
    pub y: f64,
}

impl ScrollPoint {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size corresponding to Cocoa `NSSize` / `CGSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollSize {
    pub width: f64,
    pub height: f64,
}

impl ScrollSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle corresponding to Cocoa `NSRect` / `CGRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollRect {
    pub origin: ScrollPoint,
    pub size: ScrollSize,
}

impl ScrollRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: ScrollPoint::new(x, y),
            size: ScrollSize::new(width, height),
        }
    }
}

/// Scroll-wheel input event corresponding to `NSEvent` passed to `scrollWheel:`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollWheelEvent {
    pub delta_x: f64,
    pub delta_y: f64,
}

impl ScrollWheelEvent {
    pub const fn new(delta_x: f64, delta_y: f64) -> Self {
        Self { delta_x, delta_y }
    }
}

/// Trait representing the parent `NSScrollView` callback `reflectScrolledClipView:`.
pub trait ScrollViewReflector {
    fn reflect_scrolled_clip_view(&mut self, visible_rect: ScrollRect);
}

/// Observable state for an attached parent `NSScrollView` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParentScrollViewState {
    pub last_reflected_rect: Option<ScrollRect>,
    pub reflect_count: u64,
}

impl ParentScrollViewState {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ScrollViewReflector for ParentScrollViewState {
    fn reflect_scrolled_clip_view(&mut self, visible_rect: ScrollRect) {
        self.last_reflected_rect = Some(visible_rect);
        self.reflect_count = self.reflect_count.saturating_add(1);
    }
}

/// `NSClipView` state machine that automatically scrolls its document vertically.
///
/// Mirrors `VLCScrollingClipView` (`modules/gui/macosx/views/VLCScrollingClipView.m`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcScrollingClipView {
    scroll_timer_active: bool,
    start_interval: f64,
    document_rect: ScrollRect,
    document_visible_rect: ScrollRect,
    pub parent_scroll_view: Option<ParentScrollViewState>,
    last_forwarded_scroll_event: Option<ScrollWheelEvent>,
}

impl VlcScrollingClipView {
    /// Creates a new scrolling clip view with the given document and visible bounds.
    pub fn new(document_rect: ScrollRect, document_visible_rect: ScrollRect) -> Self {
        Self {
            scroll_timer_active: false,
            start_interval: 0.0,
            document_rect,
            document_visible_rect,
            parent_scroll_view: None,
            last_forwarded_scroll_event: None,
        }
    }

    /// Returns whether the repeating auto-scroll timer is currently active.
    pub fn is_scrolling(&self) -> bool {
        self.scroll_timer_active
    }

    /// Returns the scheduled start timestamp (`0.0` when unset).
    pub fn start_interval(&self) -> f64 {
        self.start_interval
    }

    /// Returns the full document rectangle (`self.documentRect`).
    pub fn document_rect(&self) -> ScrollRect {
        self.document_rect
    }

    /// Updates the full document rectangle.
    pub fn set_document_rect(&mut self, rect: ScrollRect) {
        self.document_rect = rect;
    }

    /// Returns the currently visible document rectangle (`self.documentVisibleRect`).
    pub fn document_visible_rect(&self) -> ScrollRect {
        self.document_visible_rect
    }

    /// Updates the currently visible document rectangle.
    pub fn set_document_visible_rect(&mut self, rect: ScrollRect) {
        self.document_visible_rect = rect;
    }

    /// Returns the most recent scroll-wheel event forwarded to the superclass handler.
    pub fn last_forwarded_scroll_event(&self) -> Option<ScrollWheelEvent> {
        self.last_forwarded_scroll_event
    }

    /// Equivalent to `[self scrollToPoint:point]`.
    pub fn scroll_to_point(&mut self, point: ScrollPoint) {
        self.document_visible_rect.origin = point;
    }

    /// Start automatic scrolling. Does nothing if already scrolling.
    pub fn start_scrolling(&mut self) {
        if !self.scroll_timer_active {
            self.scroll_timer_active = true;
        }
    }

    /// Stop automatic scrolling without resetting the scroll position.
    pub fn stop_scrolling(&mut self) {
        if self.scroll_timer_active {
            self.scroll_timer_active = false;
        }
    }

    /// Reset scrolling position to the top and notify the parent scroll view if attached.
    pub fn reset_scrolling(&mut self) {
        self.start_interval = 0.0;
        self.scroll_to_point(ScrollPoint::ZERO);
        self.reflect_parent_scroll_view();
    }

    /// Handle a user scroll-wheel event: stops auto-scrolling and forwards the event.
    pub fn scroll_wheel(&mut self, event: ScrollWheelEvent) {
        self.stop_scrolling();
        self.document_visible_rect.origin.x += event.delta_x;
        self.document_visible_rect.origin.y += event.delta_y;
        self.last_forwarded_scroll_event = Some(event);
    }

    /// Advances auto-scrolling using the current wall-clock time relative to Cocoa's
    /// reference date (`2001-01-01T00:00:00Z`).
    pub fn scroll_tick(&mut self) {
        self.scroll_tick_at(current_reference_time_secs());
    }

    /// Runs one `scrollTick:` step only when the scroll timer is active.
    pub fn step_timer_at(&mut self, now_reference_secs: f64) -> bool {
        if !self.scroll_timer_active {
            return false;
        }
        self.scroll_tick_at(now_reference_secs);
        true
    }

    /// Deterministic equivalent of `- (void)scrollTick:(NSTimer *)timer` for a given
    /// `[NSDate timeIntervalSinceReferenceDate]` value in seconds.
    pub fn scroll_tick_at(&mut self, now_reference_secs: f64) {
        let max_height = self.document_rect.size.height;
        let scroll_position = self.document_visible_rect.origin.y;

        // Delay start when positioned at top with no scheduled start interval yet.
        if scroll_position == 0.0 && self.start_interval == 0.0 {
            self.start_interval = now_reference_secs + SCROLL_START_DELAY_SECS;
        }

        if now_reference_secs >= self.start_interval {
            // Reset if we are past the end.
            if scroll_position > max_height {
                self.reset_scrolling();
                return;
            }

            // Scroll the view a bit on each tick.
            self.scroll_to_point(ScrollPoint::new(0.0, scroll_position + SCROLL_STEP_POINTS));

            // Update the parent ScrollView.
            self.reflect_parent_scroll_view();
        }
    }

    fn reflect_parent_scroll_view(&mut self) {
        if let Some(parent) = self.parent_scroll_view.as_mut() {
            parent.reflect_scrolled_clip_view(self.document_visible_rect);
        }
    }
}

fn current_reference_time_secs() -> f64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => (d.as_secs_f64() - APPLE_REFERENCE_EPOCH_OFFSET_SECS).max(0.0),
        Err(_) => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_stop_idempotency_and_position_preservation() {
        let mut view = VlcScrollingClipView::new(
            ScrollRect::new(0.0, 0.0, 200.0, 100.0),
            ScrollRect::new(0.0, 12.5, 200.0, 40.0),
        );
        assert!(!view.is_scrolling());
        assert_eq!(SCROLL_TIMER_INTERVAL_TICK, 25_000);
        assert_eq!(SCROLL_START_DELAY_TICK, 2_000_000);

        view.start_scrolling();
        assert!(view.is_scrolling());
        view.start_scrolling();
        assert!(view.is_scrolling());

        view.stop_scrolling();
        assert!(!view.is_scrolling());
        // stop_scrolling must not reset the scroll position
        assert_eq!(view.document_visible_rect().origin, ScrollPoint::new(0.0, 12.5));
        view.stop_scrolling();
        assert!(!view.is_scrolling());
    }

    #[test]
    fn scroll_tick_delays_start_advances_and_resets_past_end() {
        let mut view = VlcScrollingClipView::new(
            ScrollRect::new(0.0, 0.0, 100.0, 1.0),
            ScrollRect::new(0.0, 0.0, 100.0, 20.0),
        );
        view.parent_scroll_view = Some(ParentScrollViewState::new());
        view.start_scrolling();

        // First tick at y=0 schedules 2.0s delay without moving yet.
        view.scroll_tick_at(100.0);
        assert_eq!(view.start_interval(), 102.0);
        assert_eq!(view.document_visible_rect().origin.y, 0.0);
        assert_eq!(view.parent_scroll_view.as_ref().unwrap().reflect_count, 0);

        // Before delay expires: still no movement.
        view.scroll_tick_at(101.975);
        assert_eq!(view.document_visible_rect().origin.y, 0.0);

        // After delay expires: advances by 0.5 per tick and notifies parentScrollView.
        view.scroll_tick_at(102.0);
        assert_eq!(view.document_visible_rect().origin, ScrollPoint::new(0.0, 0.5));
        view.scroll_tick_at(102.025);
        assert_eq!(view.document_visible_rect().origin, ScrollPoint::new(0.0, 1.0));
        view.scroll_tick_at(102.050);
        assert_eq!(view.document_visible_rect().origin, ScrollPoint::new(0.0, 1.5));
        assert_eq!(view.parent_scroll_view.as_ref().unwrap().reflect_count, 3);

        // Now scrollPosition (1.5) > maxHeight (1.0): resets to top and clears start_interval.
        view.scroll_tick_at(102.075);
        assert_eq!(view.document_visible_rect().origin, ScrollPoint::ZERO);
        assert_eq!(view.start_interval(), 0.0);
        let parent = view.parent_scroll_view.as_ref().unwrap();
        assert_eq!(parent.reflect_count, 4);
        assert_eq!(
            parent.last_reflected_rect,
            Some(ScrollRect::new(0.0, 0.0, 100.0, 20.0))
        );
    }

    #[test]
    fn scroll_wheel_stops_auto_scroll_and_forwards_delta() {
        let mut view = VlcScrollingClipView::new(
            ScrollRect::new(0.0, 0.0, 300.0, 500.0),
            ScrollRect::new(0.0, 10.0, 300.0, 100.0),
        );
        view.start_scrolling();
        assert!(view.is_scrolling());

        let ev = ScrollWheelEvent::new(0.0, 7.5);
        view.scroll_wheel(ev);

        assert!(!view.is_scrolling());
        assert_eq!(view.document_visible_rect().origin, ScrollPoint::new(0.0, 17.5));
        assert_eq!(view.last_forwarded_scroll_event(), Some(ev));
        assert!(!view.step_timer_at(200.0));
    }

    #[test]
    fn reset_scrolling_without_parent_is_safe() {
        let mut view = VlcScrollingClipView::new(
            ScrollRect::new(0.0, 0.0, 100.0, 50.0),
            ScrollRect::new(4.0, 22.0, 100.0, 20.0),
        );
        view.scroll_tick_at(50.0);
        view.reset_scrolling();
        assert_eq!(view.start_interval(), 0.0);
        assert_eq!(view.document_visible_rect().origin, ScrollPoint::ZERO);
        assert!(view.parent_scroll_view.is_none());
    }
}
