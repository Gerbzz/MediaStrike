//! Pure-Rust port of `modules/gui/macosx/views/VLCSubScrollView.h` from `videolan/vlc`.
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Authors: Claudio Cambra <claudio.cambra@gmail.com>
//!
//! License: GPL-2.0-or-later (preserving upstream VLC provenance).

#![allow(dead_code)]

#[allow(unused_imports)]
use crate::prelude::*;

/// Axis-aligned 2D rectangle mirroring Cocoa's `NSRect` for nested scroll geometry.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ScrollRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl ScrollRect {
    /// Creates a new rectangle from origin `(x, y)` and size `(width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Minimum X coordinate (`NSMinX`).
    pub const fn min_x(self) -> f64 {
        self.x
    }

    /// Maximum X coordinate (`NSMaxX`).
    pub fn max_x(self) -> f64 {
        self.x + self.width
    }

    /// Minimum Y coordinate (`NSMinY`).
    pub const fn min_y(self) -> f64 {
        self.y
    }

    /// Maximum Y coordinate (`NSMaxY`).
    pub fn max_y(self) -> f64 {
        self.y + self.height
    }
}

/// Scroll-wheel delta mirroring `NSEvent` `deltaX` and `deltaY`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ScrollWheelDelta {
    pub delta_x: f64,
    pub delta_y: f64,
}

impl ScrollWheelDelta {
    /// Creates a scroll delta from horizontal and vertical wheel increments.
    pub const fn new(delta_x: f64, delta_y: f64) -> Self {
        Self { delta_x, delta_y }
    }
}

/// Target scroll responder chosen when a `VlcSubScrollView` handles a scroll event.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ScrollTarget {
    /// Dispatch scroll event to this scroll view (`[super scrollWheel:event]`).
    SelfScroll,
    /// Forward scroll event to the next responder / parent scroll view.
    ParentResponder,
}

/// Nested scroll view interface (`VLCSubScrollView : NSScrollView`).
///
/// Use this scroll view when placing a scroll view within another scroll view.
/// Supports selectively forwarding scroll-wheel events to the parent scroll
/// view and forcefully overriding scroller visibility when embedded views
/// (such as collection views) disobey `hasVerticalScroller` / `hasHorizontalScroller`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSubScrollView {
    /// Forward vertical scroll events to the parent when unscrollable or at Y bounds.
    pub scroll_parent_y: bool,
    /// Forward horizontal scroll events to the parent when unscrollable or at X bounds.
    pub scroll_parent_x: bool,
    /// Whether this sub-scroll-view handles scroll events itself (`YES` by default).
    pub scroll_self: bool,
    /// Forcefully hide the vertical scroller regardless of superclass state.
    pub force_hide_vertical_scroller: bool,
    /// Forcefully hide the horizontal scroller regardless of superclass state.
    pub force_hide_horizontal_scroller: bool,
    base_has_vertical_scroller: bool,
    base_has_horizontal_scroller: bool,
}

/// Upstream Objective-C symbol alias for [`VlcSubScrollView`].
pub type VLCSubScrollView = VlcSubScrollView;

impl Default for VlcSubScrollView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcSubScrollView {
    /// Boundary tolerance in points used when checking scroll extents.
    pub const EDGE_TOLERANCE: f64 = 1.0;

    /// Initializes a new [`VlcSubScrollView`] with upstream default flags.
    pub const fn new() -> Self {
        Self {
            scroll_parent_y: false,
            scroll_parent_x: false,
            scroll_self: true,
            force_hide_vertical_scroller: false,
            force_hide_horizontal_scroller: false,
            base_has_vertical_scroller: false,
            base_has_horizontal_scroller: false,
        }
    }

    /// Resets scroll-forwarding properties to upstream `-setup` defaults.
    pub fn setup(&mut self) {
        self.scroll_parent_x = false;
        self.scroll_parent_y = false;
        self.scroll_self = true;
    }

    /// Returns `scrollParentY`.
    pub const fn scroll_parent_y(&self) -> bool {
        self.scroll_parent_y
    }

    /// Sets `scrollParentY`.
    pub fn set_scroll_parent_y(&mut self, value: bool) {
        self.scroll_parent_y = value;
    }

    /// Returns `scrollParentX`.
    pub const fn scroll_parent_x(&self) -> bool {
        self.scroll_parent_x
    }

    /// Sets `scrollParentX`.
    pub fn set_scroll_parent_x(&mut self, value: bool) {
        self.scroll_parent_x = value;
    }

    /// Returns `scrollSelf`.
    pub const fn scroll_self(&self) -> bool {
        self.scroll_self
    }

    /// Sets `scrollSelf`.
    pub fn set_scroll_self(&mut self, value: bool) {
        self.scroll_self = value;
    }

    /// Returns `forceHideVerticalScroller`.
    pub const fn force_hide_vertical_scroller(&self) -> bool {
        self.force_hide_vertical_scroller
    }

    /// Sets `forceHideVerticalScroller`.
    pub fn set_force_hide_vertical_scroller(&mut self, value: bool) {
        self.force_hide_vertical_scroller = value;
    }

    /// Returns `forceHideHorizontalScroller`.
    pub const fn force_hide_horizontal_scroller(&self) -> bool {
        self.force_hide_horizontal_scroller
    }

    /// Sets `forceHideHorizontalScroller`.
    pub fn set_force_hide_horizontal_scroller(&mut self, value: bool) {
        self.force_hide_horizontal_scroller = value;
    }

    /// Configures the underlying `NSScrollView` vertical scroller state.
    pub fn set_has_vertical_scroller(&mut self, value: bool) {
        self.base_has_vertical_scroller = value;
    }

    /// Returns effective `hasVerticalScroller`, respecting `forceHideVerticalScroller`.
    pub const fn has_vertical_scroller(&self) -> bool {
        if self.force_hide_vertical_scroller {
            false
        } else {
            self.base_has_vertical_scroller
        }
    }

    /// Configures the underlying `NSScrollView` horizontal scroller state.
    pub fn set_has_horizontal_scroller(&mut self, value: bool) {
        self.base_has_horizontal_scroller = value;
    }

    /// Returns effective `hasHorizontalScroller`, respecting `forceHideHorizontalScroller`.
    pub const fn has_horizontal_scroller(&self) -> bool {
        if self.force_hide_horizontal_scroller {
            false
        } else {
            self.base_has_horizontal_scroller
        }
    }

    /// Determines whether a scroll-wheel event should be handled locally or
    /// forwarded to the parent responder given visible and document bounds.
    pub fn route_scroll_wheel(
        &self,
        document_visible_rect: ScrollRect,
        document_frame: ScrollRect,
        event: ScrollWheelDelta,
    ) -> ScrollTarget {
        if !self.scroll_self {
            return ScrollTarget::ParentResponder;
        }

        if !self.scroll_parent_x && !self.scroll_parent_y {
            return ScrollTarget::SelfScroll;
        }

        let is_at_y_start_and_scroll_up =
            document_visible_rect.min_y() <= document_frame.min_y() + Self::EDGE_TOLERANCE
                && event.delta_y > 0.0;
        let is_at_y_end_and_scroll_down =
            document_visible_rect.max_y() >= document_frame.max_y() - Self::EDGE_TOLERANCE
                && event.delta_y < 0.0;
        let is_at_x_start_and_scroll_left =
            document_visible_rect.min_x() <= document_frame.min_x() + Self::EDGE_TOLERANCE
                && event.delta_x > 0.0;
        let is_at_x_end_and_scroll_right =
            document_visible_rect.max_x() >= document_frame.max_x() - Self::EDGE_TOLERANCE
                && event.delta_x < 0.0;

        let is_scrollable_y = document_frame.height > document_visible_rect.height;
        let is_scrollable_x = document_frame.width > document_visible_rect.width;

        let should_scroll_parent_y = self.scroll_parent_y
            && (!is_scrollable_y || is_at_y_start_and_scroll_up || is_at_y_end_and_scroll_down);
        let should_scroll_parent_x = self.scroll_parent_x
            && (!is_scrollable_x || is_at_x_start_and_scroll_left || is_at_x_end_and_scroll_right);

        if should_scroll_parent_y || should_scroll_parent_x {
            ScrollTarget::ParentResponder
        } else {
            ScrollTarget::SelfScroll
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_setup_match_upstream_interface() {
        let mut view = VLCSubScrollView::new();
        assert!(!view.scroll_parent_x());
        assert!(!view.scroll_parent_y());
        assert!(view.scroll_self());
        assert!(!view.force_hide_vertical_scroller());
        assert!(!view.force_hide_horizontal_scroller());

        view.set_scroll_parent_x(true);
        view.set_scroll_parent_y(true);
        view.set_scroll_self(false);
        view.setup();

        assert!(!view.scroll_parent_x());
        assert!(!view.scroll_parent_y());
        assert!(view.scroll_self());
    }

    #[test]
    fn force_hide_scrollers_override_base_visibility() {
        let mut view = VlcSubScrollView::default();
        view.set_has_vertical_scroller(true);
        view.set_has_horizontal_scroller(true);
        assert!(view.has_vertical_scroller());
        assert!(view.has_horizontal_scroller());

        view.set_force_hide_vertical_scroller(true);
        view.set_force_hide_horizontal_scroller(true);
        assert!(!view.has_vertical_scroller());
        assert!(!view.has_horizontal_scroller());

        view.set_force_hide_vertical_scroller(false);
        assert!(view.has_vertical_scroller());
        assert!(!view.has_horizontal_scroller());
    }

    #[test]
    fn scroll_wheel_routing_respects_scroll_self_and_parent_bounds() {
        let mut view = VlcSubScrollView::new();
        let doc = ScrollRect::new(0.0, 0.0, 400.0, 800.0);
        let vis_top = ScrollRect::new(0.0, 0.0, 400.0, 200.0);
        let vis_mid = ScrollRect::new(0.0, 100.0, 400.0, 200.0);

        view.set_scroll_self(false);
        assert_eq!(
            view.route_scroll_wheel(vis_mid, doc, ScrollWheelDelta::new(0.0, -5.0)),
            ScrollTarget::ParentResponder
        );

        view.set_scroll_self(true);
        view.set_scroll_parent_y(true);
        // At top edge scrolling up -> forward to parent.
        assert_eq!(
            view.route_scroll_wheel(vis_top, doc, ScrollWheelDelta::new(0.0, 4.0)),
            ScrollTarget::ParentResponder
        );
        // In the middle scrolling down -> scroll self.
        assert_eq!(
            view.route_scroll_wheel(vis_mid, doc, ScrollWheelDelta::new(0.0, -4.0)),
            ScrollTarget::SelfScroll
        );
    }
}
