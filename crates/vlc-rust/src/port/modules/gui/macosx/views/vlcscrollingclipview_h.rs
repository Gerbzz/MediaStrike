//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCScrollingClipView.h`.
//!
//! Upstream file: `modules/gui/macosx/views/VLCScrollingClipView.h`
//! Copyright (C) 2015 VLC authors and VideoLAN
//! Author: Marvin Scholz <epirat07@gmail.com>
//! License: GPL-2.0-or-later (with crate provenance under LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Models an auto-scrolling clip view interface (`NSClipView` subclass in AppKit)
//! that provides `startScrolling`, `stopScrolling`, `resetScrolling`, and an
//! optional `parentScrollView` outlet.

use crate::prelude::*;

/// Default periodic auto-scroll tick interval (25 ms, 40 Hz).
pub const DEFAULT_SCROLL_TICK_INTERVAL: VlcTick = vlc_tick_from_ms(25);

/// Default delay before auto-scrolling begins from the top position (2 s).
pub const DEFAULT_SCROLL_START_DELAY: VlcTick = vlc_tick_from_sec(2);

/// Default vertical scroll increment per tick in view points.
pub const DEFAULT_SCROLL_STEP_Y: f64 = 0.5;

/// 2D point in clip-view coordinates (`NSPoint` / `CGPoint`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollPoint {
    pub x: f64,
    pub y: f64,
}

impl ScrollPoint {
    /// Creates a new point at `(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size in clip-view coordinates (`NSSize` / `CGSize`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollSize {
    pub width: f64,
    pub height: f64,
}

impl ScrollSize {
    /// Creates a new size with `width` and `height`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle in clip-view coordinates (`NSRect` / `CGRect`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollRect {
    pub origin: ScrollPoint,
    pub size: ScrollSize,
}

impl ScrollRect {
    /// Creates a new rectangle from `origin` and `size`.
    pub const fn new(origin: ScrollPoint, size: ScrollSize) -> Self {
        Self { origin, size }
    }
}

/// Abstraction over the parent `NSScrollView` outlet notified when the clip view scrolls.
pub trait ParentScrollView {
    /// Equivalent to `-[NSScrollView reflectScrolledClipView:]`.
    fn reflect_scrolled_clip_view(&mut self, clip_origin: ScrollPoint, document_rect: ScrollRect);
}

/// Pure-Rust representation of the `IBOutlet NSScrollView *parentScrollView` property.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParentScrollViewOutlet {
    last_reflected_origin: Option<ScrollPoint>,
    last_document_rect: Option<ScrollRect>,
    reflect_count: u64,
}

impl ParentScrollViewOutlet {
    /// Creates a new unconnected scroll-view reflection recorder.
    pub const fn new() -> Self {
        Self {
            last_reflected_origin: None,
            last_document_rect: None,
            reflect_count: 0,
        }
    }

    /// Returns the most recent clip origin reflected to the parent scroll view.
    pub const fn last_reflected_origin(&self) -> Option<ScrollPoint> {
        self.last_reflected_origin
    }

    /// Returns the most recent document rectangle reflected to the parent scroll view.
    pub const fn last_document_rect(&self) -> Option<ScrollRect> {
        self.last_document_rect
    }

    /// Returns the number of times `reflect_scrolled_clip_view` has been invoked.
    pub const fn reflect_count(&self) -> u64 {
        self.reflect_count
    }
}

impl ParentScrollView for ParentScrollViewOutlet {
    fn reflect_scrolled_clip_view(&mut self, clip_origin: ScrollPoint, document_rect: ScrollRect) {
        self.last_reflected_origin = Some(clip_origin);
        self.last_document_rect = Some(document_rect);
        self.reflect_count = self.reflect_count.saturating_add(1);
    }
}

/// Public interface declared by `VLCScrollingClipView.h`.
pub trait ScrollingClipViewApi {
    /// Start automatic scrolling.
    ///
    /// Does nothing if already scrolling.
    fn start_scrolling(&mut self);

    /// Stop automatic scrolling.
    ///
    /// Does not reset the scroll position.
    fn stop_scrolling(&mut self);

    /// Reset scrolling position to the top.
    fn reset_scrolling(&mut self);
}

/// Pure-Rust model of `VLCScrollingClipView` (`NSClipView` subclass that automatically scrolls).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcScrollingClipView {
    /// Outlet to the parent `NSScrollView`.
    pub parent_scroll_view: Option<ParentScrollViewOutlet>,
    scrolling: bool,
    start_deadline: Option<VlcTick>,
    document_rect: ScrollRect,
    visible_origin: ScrollPoint,
    tick_interval: VlcTick,
    start_delay: VlcTick,
    scroll_step_y: f64,
}

impl Default for VlcScrollingClipView {
    fn default() -> Self {
        Self::new(ScrollRect::default())
    }
}

impl VlcScrollingClipView {
    /// Creates a new `VlcScrollingClipView` with the given document rectangle.
    pub const fn new(document_rect: ScrollRect) -> Self {
        Self {
            parent_scroll_view: None,
            scrolling: false,
            start_deadline: None,
            document_rect,
            visible_origin: ScrollPoint::new(0.0, 0.0),
            tick_interval: DEFAULT_SCROLL_TICK_INTERVAL,
            start_delay: DEFAULT_SCROLL_START_DELAY,
            scroll_step_y: DEFAULT_SCROLL_STEP_Y,
        }
    }

    /// Creates a new `VlcScrollingClipView` bound to a `parent_scroll_view` outlet.
    pub const fn with_parent(document_rect: ScrollRect, parent: ParentScrollViewOutlet) -> Self {
        Self {
            parent_scroll_view: Some(parent),
            scrolling: false,
            start_deadline: None,
            document_rect,
            visible_origin: ScrollPoint::new(0.0, 0.0),
            tick_interval: DEFAULT_SCROLL_TICK_INTERVAL,
            start_delay: DEFAULT_SCROLL_START_DELAY,
            scroll_step_y: DEFAULT_SCROLL_STEP_Y,
        }
    }

    /// Returns `true` if automatic scrolling is currently active.
    pub const fn is_scrolling(&self) -> bool {
        self.scrolling
    }

    /// Returns the current visible origin (`documentVisibleRect.origin`).
    pub const fn visible_origin(&self) -> ScrollPoint {
        self.visible_origin
    }

    /// Returns the document rectangle (`documentRect`).
    pub const fn document_rect(&self) -> ScrollRect {
        self.document_rect
    }

    /// Updates the document rectangle (`documentRect`).
    pub fn set_document_rect(&mut self, rect: ScrollRect) {
        self.document_rect = rect;
    }

    /// Returns the configured tick interval in VLC ticks.
    pub const fn tick_interval(&self) -> VlcTick {
        self.tick_interval
    }

    /// Returns the configured initial start delay in VLC ticks.
    pub const fn start_delay(&self) -> VlcTick {
        self.start_delay
    }

    /// Returns the vertical scroll step per tick.
    pub const fn scroll_step_y(&self) -> f64 {
        self.scroll_step_y
    }

    /// Attaches or detaches the `parent_scroll_view` outlet.
    pub fn set_parent_scroll_view(&mut self, parent: Option<ParentScrollViewOutlet>) {
        self.parent_scroll_view = parent;
    }

    /// Returns a shared reference to the attached `parent_scroll_view` outlet, if any.
    pub fn parent_scroll_view(&self) -> Option<&ParentScrollViewOutlet> {
        self.parent_scroll_view.as_ref()
    }

    /// Returns a mutable reference to the attached `parent_scroll_view` outlet, if any.
    pub fn parent_scroll_view_mut(&mut self) -> Option<&mut ParentScrollViewOutlet> {
        self.parent_scroll_view.as_mut()
    }

    /// Start automatic scrolling. Does nothing if already scrolling.
    pub fn start_scrolling(&mut self) {
        if !self.scrolling {
            self.scrolling = true;
        }
    }

    /// Stop automatic scrolling without resetting the scroll position.
    pub fn stop_scrolling(&mut self) {
        if self.scrolling {
            self.scrolling = false;
        }
    }

    /// Reset scrolling position to the top `(0.0, 0.0)` and notify `parent_scroll_view`.
    pub fn reset_scrolling(&mut self) {
        self.start_deadline = None;
        self.scroll_to_point(ScrollPoint::new(0.0, 0.0));
        self.reflect_parent();
    }

    /// Stops automatic scrolling in response to manual user scroll input.
    pub fn handle_user_scroll(&mut self) {
        self.stop_scrolling();
    }

    /// Updates the clip view's visible origin directly.
    pub fn scroll_to_point(&mut self, point: ScrollPoint) {
        self.visible_origin = point;
    }

    /// Advances auto-scrolling by one timer tick at timestamp `now` (`VlcTick`).
    ///
    /// Returns `true` if the visible origin changed (either scrolled or reset).
    pub fn scroll_tick(&mut self, now: VlcTick) -> bool {
        if !self.scrolling {
            return false;
        }

        let max_height = self.document_rect.size.height;
        let scroll_position = self.visible_origin.y;

        if scroll_position == 0.0 && self.start_deadline.is_none() {
            self.start_deadline = Some(now.saturating_add(self.start_delay));
        }

        if self.start_deadline.is_some_and(|deadline| now < deadline) {
            return false;
        }

        if scroll_position > max_height {
            self.reset_scrolling();
            return true;
        }

        self.scroll_to_point(ScrollPoint::new(0.0, scroll_position + self.scroll_step_y));
        self.reflect_parent();
        true
    }

    fn reflect_parent(&mut self) {
        if let Some(parent) = self.parent_scroll_view.as_mut() {
            parent.reflect_scrolled_clip_view(self.visible_origin, self.document_rect);
        }
    }
}

impl ScrollingClipViewApi for VlcScrollingClipView {
    fn start_scrolling(&mut self) {
        VlcScrollingClipView::start_scrolling(self);
    }

    fn stop_scrolling(&mut self) {
        VlcScrollingClipView::stop_scrolling(self);
    }

    fn reset_scrolling(&mut self) {
        VlcScrollingClipView::reset_scrolling(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_stop_idempotence_and_position_preservation() {
        let doc = ScrollRect::new(ScrollPoint::new(0.0, 0.0), ScrollSize::new(200.0, 100.0));
        let mut clip = VlcScrollingClipView::new(doc);

        assert!(!clip.is_scrolling());
        clip.start_scrolling();
        assert!(clip.is_scrolling());
        // Calling start_scrolling again when already scrolling is a no-op.
        clip.start_scrolling();
        assert!(clip.is_scrolling());

        let t0 = VLC_TICK_0;
        assert!(!clip.scroll_tick(t0));
        assert!(clip.scroll_tick(t0 + DEFAULT_SCROLL_START_DELAY));
        assert_eq!(clip.visible_origin(), ScrollPoint::new(0.0, 0.5));

        // Stopping does not reset the current position.
        clip.stop_scrolling();
        assert!(!clip.is_scrolling());
        assert_eq!(clip.visible_origin(), ScrollPoint::new(0.0, 0.5));
        assert!(!clip.scroll_tick(t0 + DEFAULT_SCROLL_START_DELAY + DEFAULT_SCROLL_TICK_INTERVAL));
    }

    #[test]
    fn reset_scrolling_returns_to_top_and_notifies_parent() {
        let doc = ScrollRect::new(ScrollPoint::new(0.0, 0.0), ScrollSize::new(120.0, 80.0));
        let mut clip = VlcScrollingClipView::with_parent(doc, ParentScrollViewOutlet::new());

        clip.scroll_to_point(ScrollPoint::new(0.0, 42.0));
        clip.reset_scrolling();

        assert_eq!(clip.visible_origin(), ScrollPoint::new(0.0, 0.0));
        let parent = clip.parent_scroll_view().expect("parent outlet attached");
        assert_eq!(parent.last_reflected_origin(), Some(ScrollPoint::new(0.0, 0.0)));
        assert_eq!(parent.last_document_rect(), Some(doc));
        assert_eq!(parent.reflect_count(), 1);
    }

    #[test]
    fn scroll_tick_wraps_past_document_height_and_user_scroll_stops() {
        let doc = ScrollRect::new(ScrollPoint::new(0.0, 0.0), ScrollSize::new(100.0, 1.0));
        let mut clip = VlcScrollingClipView::with_parent(doc, ParentScrollViewOutlet::new());
        let api: &mut dyn ScrollingClipViewApi = &mut clip;
        api.start_scrolling();

        let t0 = VLC_TICK_0;
        assert!(!clip.scroll_tick(t0));
        let t_go = t0 + DEFAULT_SCROLL_START_DELAY;
        assert!(clip.scroll_tick(t_go)); // 0.0 -> 0.5
        assert!(clip.scroll_tick(t_go + DEFAULT_SCROLL_TICK_INTERVAL)); // 0.5 -> 1.0
        assert!(clip.scroll_tick(t_go + 2 * DEFAULT_SCROLL_TICK_INTERVAL)); // 1.0 -> 1.5
        // Past max_height (1.5 > 1.0) resets to top.
        assert!(clip.scroll_tick(t_go + 3 * DEFAULT_SCROLL_TICK_INTERVAL));
        assert_eq!(clip.visible_origin(), ScrollPoint::new(0.0, 0.0));

        clip.handle_user_scroll();
        assert!(!clip.is_scrolling());
    }
}
