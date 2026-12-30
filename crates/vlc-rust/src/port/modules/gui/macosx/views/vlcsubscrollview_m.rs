//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCSubScrollView.m`
//! (with interface declarations from `modules/gui/macosx/views/VLCSubScrollView.h`).
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Upstream authors: Claudio Cambra <claudio.cambra@gmail.com>
//! Upstream license: GPL-2.0-or-later (GNU General Public License, version 2 or later).

use crate::prelude::*;

/// Pixel/point boundary tolerance used when testing whether the visible rect has
/// reached the edge of the document view frame in `scrollWheel:`.
pub const SCROLL_EDGE_TOLERANCE: f64 = 1.0;

/// Value representation of AppKit's `NSRect` (`NSPoint` origin + `NSSize` size).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// Constructs a new `Rect` from origin `(x, y)` and dimensions `(width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }

    /// Mirrors `NSMinX`.
    pub const fn min_x(self) -> f64 {
        self.x
    }

    /// Mirrors `NSMaxX`.
    pub const fn max_x(self) -> f64 {
        self.x + self.width
    }

    /// Mirrors `NSMinY`.
    pub const fn min_y(self) -> f64 {
        self.y
    }

    /// Mirrors `NSMaxY`.
    pub const fn max_y(self) -> f64 {
        self.y + self.height
    }

    /// Mirrors `NSWidth`.
    pub const fn width(self) -> f64 {
        self.width
    }

    /// Mirrors `NSHeight`.
    pub const fn height(self) -> f64 {
        self.height
    }
}

/// Minimal scroll-wheel event payload mirroring `NSEvent`'s `deltaX` / `deltaY`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ScrollWheelEvent {
    pub delta_x: f64,
    pub delta_y: f64,
}

impl ScrollWheelEvent {
    /// Creates a new scroll-wheel event with horizontal and vertical deltas.
    pub const fn new(delta_x: f64, delta_y: f64) -> Self {
        Self { delta_x, delta_y }
    }
}

/// Target responder selected by [`VLCSubScrollView::scroll_wheel`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ScrollTarget {
    /// Forward the scroll event to `[super scrollWheel:event]`.
    SuperScrollView,
    /// Forward the scroll event to `[self.nextResponder scrollWheel:event]`.
    NextResponder,
}

/// Nested scroll-view controller mirroring `VLCSubScrollView : NSScrollView`.
///
/// Designed for embedding a scroll view inside another scroll view so wheel
/// events can bubble up to the parent responder when scrolling is disabled on
/// the sub-scroll-view or when the sub-scroll-view cannot scroll further along
/// the active axis.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCSubScrollView {
    /// Forward vertical scroll events to the parent responder when unscrollable or at bounds.
    pub scroll_parent_y: bool,
    /// Forward horizontal scroll events to the parent responder when unscrollable or at bounds.
    pub scroll_parent_x: bool,
    /// Whether this scroll view handles scroll events itself (`YES` by default).
    pub scroll_self: bool,
    /// Force `hasVerticalScroller` to return `false` regardless of the superclass state.
    pub force_hide_vertical_scroller: bool,
    /// Force `hasHorizontalScroller` to return `false` regardless of the superclass state.
    pub force_hide_horizontal_scroller: bool,
    /// Current `self.documentVisibleRect`.
    pub document_visible_rect: Rect,
    /// Current `self.documentView.frame`.
    pub document_frame: Rect,
    /// Underlying `[super hasVerticalScroller]` value.
    pub super_has_vertical_scroller: bool,
    /// Underlying `[super hasHorizontalScroller]` value.
    pub super_has_horizontal_scroller: bool,
}

impl Default for VLCSubScrollView {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCSubScrollView {
    /// Mirrors `-[VLCSubScrollView init]`.
    pub fn new() -> Self {
        let mut view = Self {
            scroll_parent_y: false,
            scroll_parent_x: false,
            scroll_self: false,
            force_hide_vertical_scroller: false,
            force_hide_horizontal_scroller: false,
            document_visible_rect: Rect::default(),
            document_frame: Rect::default(),
            super_has_vertical_scroller: false,
            super_has_horizontal_scroller: false,
        };
        view.setup();
        view
    }

    /// Mirrors `-[VLCSubScrollView awakeFromNib]`.
    pub fn awake_from_nib(&mut self) {
        self.setup();
    }

    /// Mirrors `-[VLCSubScrollView setup]`.
    pub fn setup(&mut self) {
        self.scroll_parent_x = false;
        self.scroll_parent_y = false;
        self.scroll_self = true;
    }

    /// Mirrors `-[VLCSubScrollView scrollWheel:]` using the stored
    /// `document_visible_rect` and `document_frame`.
    pub fn scroll_wheel(&self, event: ScrollWheelEvent) -> ScrollTarget {
        self.scroll_wheel_with_rects(event, self.document_visible_rect, self.document_frame)
    }

    /// Evaluates `-[VLCSubScrollView scrollWheel:]` for explicit document rects.
    pub fn scroll_wheel_with_rects(
        &self,
        event: ScrollWheelEvent,
        document_visible_rect: Rect,
        document_frame: Rect,
    ) -> ScrollTarget {
        if !self.scroll_self {
            return ScrollTarget::NextResponder;
        }

        if !self.scroll_parent_x && !self.scroll_parent_y {
            return ScrollTarget::SuperScrollView;
        }

        let is_view_at_y_start_and_scroll_up =
            document_visible_rect.min_y() <= document_frame.min_y() + SCROLL_EDGE_TOLERANCE
                && event.delta_y > 0.0;
        let is_view_at_y_end_and_scroll_down =
            document_visible_rect.max_y() >= document_frame.max_y() - SCROLL_EDGE_TOLERANCE
                && event.delta_y < 0.0;
        let is_view_at_x_start_and_scroll_left =
            document_visible_rect.min_x() <= document_frame.min_x() + SCROLL_EDGE_TOLERANCE
                && event.delta_x > 0.0;
        let is_view_at_x_end_and_scroll_right =
            document_visible_rect.max_x() >= document_frame.max_x() - SCROLL_EDGE_TOLERANCE
                && event.delta_x < 0.0;

        let is_sub_scroll_view_scrollable_y =
            document_frame.height() > document_visible_rect.height();
        let is_sub_scroll_view_scrollable_x =
            document_frame.width() > document_visible_rect.width();

        let should_scroll_parent_y = self.scroll_parent_y
            && (!is_sub_scroll_view_scrollable_y
                || is_view_at_y_start_and_scroll_up
                || is_view_at_y_end_and_scroll_down);
        let should_scroll_parent_x = self.scroll_parent_x
            && (!is_sub_scroll_view_scrollable_x
                || is_view_at_x_start_and_scroll_left
                || is_view_at_x_end_and_scroll_right);

        if should_scroll_parent_y || should_scroll_parent_x {
            ScrollTarget::NextResponder
        } else {
            ScrollTarget::SuperScrollView
        }
    }

    /// Dispatches `scroll_wheel` to the appropriate callback (`on_next_responder` or `on_super`).
    pub fn dispatch_scroll_wheel<F, G>(
        &self,
        event: ScrollWheelEvent,
        on_next_responder: F,
        on_super: G,
    ) where
        F: FnOnce(ScrollWheelEvent),
        G: FnOnce(ScrollWheelEvent),
    {
        match self.scroll_wheel(event) {
            ScrollTarget::NextResponder => on_next_responder(event),
            ScrollTarget::SuperScrollView => on_super(event),
        }
    }

    /// Mirrors `-[VLCSubScrollView hasVerticalScroller]` using `self.super_has_vertical_scroller`.
    pub fn has_vertical_scroller(&self) -> bool {
        self.has_vertical_scroller_with(self.super_has_vertical_scroller)
    }

    /// Mirrors `-[VLCSubScrollView hasVerticalScroller]` with an explicit superclass value.
    pub const fn has_vertical_scroller_with(&self, super_has_vertical_scroller: bool) -> bool {
        if self.force_hide_vertical_scroller {
            false
        } else {
            super_has_vertical_scroller
        }
    }

    /// Mirrors `-[VLCSubScrollView hasHorizontalScroller]` using `self.super_has_horizontal_scroller`.
    pub fn has_horizontal_scroller(&self) -> bool {
        self.has_horizontal_scroller_with(self.super_has_horizontal_scroller)
    }

    /// Mirrors `-[VLCSubScrollView hasHorizontalScroller]` with an explicit superclass value.
    pub const fn has_horizontal_scroller_with(&self, super_has_horizontal_scroller: bool) -> bool {
        if self.force_hide_horizontal_scroller {
            false
        } else {
            super_has_horizontal_scroller
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_awake_from_nib_reset_scroll_flags() {
        let mut view = VLCSubScrollView::new();
        assert!(!view.scroll_parent_x);
        assert!(!view.scroll_parent_y);
        assert!(view.scroll_self);
        assert!(!view.force_hide_vertical_scroller);
        assert!(!view.force_hide_horizontal_scroller);

        view.scroll_parent_x = true;
        view.scroll_parent_y = true;
        view.scroll_self = false;
        view.awake_from_nib();

        assert!(!view.scroll_parent_x);
        assert!(!view.scroll_parent_y);
        assert!(view.scroll_self);
    }

    #[test]
    fn scroll_self_disabled_or_parent_forwarding_disabled() {
        let mut view = VLCSubScrollView::new();
        view.document_visible_rect = Rect::new(0.0, 0.0, 100.0, 100.0);
        view.document_frame = Rect::new(0.0, 0.0, 100.0, 100.0);

        // With scroll_self = false, always forward to nextResponder.
        view.scroll_self = false;
        assert_eq!(
            view.scroll_wheel(ScrollWheelEvent::new(0.0, -5.0)),
            ScrollTarget::NextResponder
        );

        // With scroll_self = true and both scroll_parent_* = false, always handle in super.
        view.scroll_self = true;
        view.scroll_parent_x = false;
        view.scroll_parent_y = false;
        assert_eq!(
            view.scroll_wheel(ScrollWheelEvent::new(10.0, 10.0)),
            ScrollTarget::SuperScrollView
        );
    }

    #[test]
    fn scroll_parent_y_and_x_at_bounds_and_interior() {
        let mut view = VLCSubScrollView::new();
        view.scroll_parent_y = true;
        view.scroll_parent_x = true;
        view.document_frame = Rect::new(0.0, 0.0, 200.0, 400.0);

        // In the middle of both axes: scrolling stays in the sub-scroll-view.
        view.document_visible_rect = Rect::new(50.0, 100.0, 100.0, 100.0);
        assert_eq!(
            view.scroll_wheel(ScrollWheelEvent::new(2.0, -3.0)),
            ScrollTarget::SuperScrollView
        );

        // Within 1.0 of Y start (min_y = 0.5 <= 0.0 + 1.0) and scrolling up (delta_y > 0): bubbles.
        view.document_visible_rect = Rect::new(50.0, 0.5, 100.0, 100.0);
        assert_eq!(
            view.scroll_wheel(ScrollWheelEvent::new(0.0, 1.0)),
            ScrollTarget::NextResponder
        );
        // Scrolling down from Y start stays in sub-scroll-view.
        assert_eq!(
            view.scroll_wheel(ScrollWheelEvent::new(0.0, -1.0)),
            ScrollTarget::SuperScrollView
        );

        // Within 1.0 of X end (max_x = 199.5 >= 200.0 - 1.0) and scrolling right (delta_x < 0): bubbles.
        view.document_visible_rect = Rect::new(99.5, 100.0, 100.0, 100.0);
        assert_eq!(
            view.scroll_wheel(ScrollWheelEvent::new(-2.0, 0.0)),
            ScrollTarget::NextResponder
        );

        // When document is not taller than visible rect along enabled parent axis, always bubbles.
        view.document_frame = Rect::new(0.0, 0.0, 200.0, 100.0);
        view.document_visible_rect = Rect::new(50.0, 0.0, 100.0, 100.0);
        assert_eq!(
            view.scroll_wheel(ScrollWheelEvent::new(0.0, 0.0)),
            ScrollTarget::NextResponder
        );
    }

    #[test]
    fn scroller_visibility_force_hide_overrides() {
        let mut view = VLCSubScrollView::new();
        view.super_has_vertical_scroller = true;
        view.super_has_horizontal_scroller = true;

        assert!(view.has_vertical_scroller());
        assert!(view.has_horizontal_scroller());

        view.force_hide_vertical_scroller = true;
        assert!(!view.has_vertical_scroller());
        assert!(view.has_horizontal_scroller());

        view.force_hide_horizontal_scroller = true;
        assert!(!view.has_horizontal_scroller());

        view.force_hide_vertical_scroller = false;
        view.super_has_vertical_scroller = false;
        assert!(!view.has_vertical_scroller());
    }
}
