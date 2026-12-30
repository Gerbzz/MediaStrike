//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCCarouselView.m`
//! (and its interface `modules/gui/macosx/views/VLCCarouselView.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCCarouselView.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Serhii Bykov <esphynox@gmail.com>
//! - License: GPL-2.0-or-later
//!
//! This module implements the horizontal carousel collection view controller logic:
//! item-by-item navigation, keyboard left/right arrow handling, trackpad vs. discrete
//! scroll wheel routing, mouse drag tracking with exponentially smoothed velocity,
//! inertial deceleration with exponential decay, and item activation / context-menu hooks.

#![allow(dead_code)]

#[allow(unused_imports)]
use crate::prelude::*;
use std::cmp::Ordering;

/// Minimum horizontal release velocity, in points per second, that starts inertia.
pub const VLC_CAROUSEL_MINIMUM_INERTIAL_VELOCITY: f64 = 40.0;
/// Horizontal velocity, in points per second, at which inertia stops.
pub const VLC_CAROUSEL_DECELERATION_STOP_VELOCITY: f64 = 8.0;
/// Remaining velocity proportion after one second of deceleration.
pub const VLC_CAROUSEL_DECELERATION_RATE: f64 = 0.02;
/// Time, in seconds, between inertial scrolling updates (60 Hz).
pub const VLC_CAROUSEL_DECELERATION_INTERVAL: f64 = 1.0 / 60.0;
/// Duration, in seconds, of animated item-to-item navigation.
pub const VLC_CAROUSEL_ITEM_SCROLL_DURATION: f64 = 0.2;
/// Weight of the previous velocity estimate when smoothing mouse drag velocity.
pub const VLC_CAROUSEL_DRAG_VELOCITY_SMOOTHING_FACTOR: f64 = 0.75;
/// Minimum horizontal scroll delta handled by the carousel.
pub const VLC_CAROUSEL_MINIMUM_SCROLL_WHEEL_DELTA: f64 = 0.1;
/// Minimum vertical scroll delta forwarded to the enclosing scroll view.
pub const VLC_CAROUSEL_MINIMUM_VERTICAL_SCROLL_DELTA: f64 = 0.5;
/// Minimum movement, in points, before deceleration stops at a content edge.
pub const VLC_CAROUSEL_DECELERATION_EDGE_TOLERANCE: f64 = 0.01;
/// Ignore sub-point differences when navigating or checking scrollability.
pub const VLC_CAROUSEL_SCROLL_POSITION_TOLERANCE: f64 = 1.0;

/// Default pointer drag distance threshold, in points (`VLCUIUnits.mouseDragThreshold`).
pub const VLC_CAROUSEL_DEFAULT_MOUSE_DRAG_THRESHOLD: f64 = 4.0;

/// AppKit left arrow function key (`NSLeftArrowFunctionKey`, `0xF702`).
pub const NS_LEFT_ARROW_FUNCTION_KEY: char = '\u{F702}';
/// AppKit right arrow function key (`NSRightArrowFunctionKey`, `0xF703`).
pub const NS_RIGHT_ARROW_FUNCTION_KEY: char = '\u{F703}';

/// 2D point (`NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CarouselPoint {
    pub x: f64,
    pub y: f64,
}

impl CarouselPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size (`NSSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CarouselSize {
    pub width: f64,
    pub height: f64,
}

impl CarouselSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CarouselRect {
    pub origin: CarouselPoint,
    pub size: CarouselSize,
}

impl CarouselRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: CarouselPoint::new(x, y),
            size: CarouselSize::new(width, height),
        }
    }

    #[inline]
    pub fn min_x(self) -> f64 {
        self.origin.x
    }

    #[inline]
    pub fn max_x(self) -> f64 {
        self.origin.x + self.size.width
    }

    #[inline]
    pub fn min_y(self) -> f64 {
        self.origin.y
    }

    #[inline]
    pub fn max_y(self) -> f64 {
        self.origin.y + self.size.height
    }

    #[inline]
    pub fn width(self) -> f64 {
        self.size.width
    }

    #[inline]
    pub fn height(self) -> f64 {
        self.size.height
    }

    #[inline]
    pub fn contains_point(self, point: CarouselPoint) -> bool {
        point.x >= self.min_x()
            && point.x <= self.max_x()
            && point.y >= self.min_y()
            && point.y <= self.max_y()
    }

    #[inline]
    pub fn intersects(self, other: Self) -> bool {
        self.size.width > 0.0
            && self.size.height > 0.0
            && other.size.width > 0.0
            && other.size.height > 0.0
            && self.min_x() < other.max_x()
            && self.max_x() > other.min_x()
            && self.min_y() < other.max_y()
            && self.max_y() > other.min_y()
    }
}

/// Edge insets (`NSEdgeInsets`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CarouselEdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl CarouselEdgeInsets {
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }
}

/// Section/item index path (`NSIndexPath`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct CarouselIndexPath {
    pub section: usize,
    pub item: usize,
}

impl CarouselIndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Collection element category (`NSCollectionElementCategory`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CarouselElementCategory {
    #[default]
    Item,
    SupplementaryView,
    DecorationView,
}

/// Layout attributes for a collection view element (`NSCollectionViewLayoutAttributes`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CarouselLayoutAttributes {
    pub index_path: CarouselIndexPath,
    pub frame: CarouselRect,
    pub represented_element_category: CarouselElementCategory,
}

impl CarouselLayoutAttributes {
    pub const fn item(index_path: CarouselIndexPath, frame: CarouselRect) -> Self {
        Self {
            index_path,
            frame,
            represented_element_category: CarouselElementCategory::Item,
        }
    }
}

/// Scroll event phase (`NSEventPhase`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CarouselEventPhase {
    #[default]
    None,
    MayBegin,
    Began,
    Changed,
    Stationary,
    Ended,
    Cancelled,
}

/// Keyboard event payload for `keyDown:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarouselKeyEvent {
    pub characters_ignoring_modifiers: String,
}

impl CarouselKeyEvent {
    pub fn new(characters_ignoring_modifiers: impl Into<String>) -> Self {
        Self {
            characters_ignoring_modifiers: characters_ignoring_modifiers.into(),
        }
    }
}

/// Scroll wheel / trackpad gesture payload for `scrollWheel:`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CarouselScrollWheelEvent {
    pub scrolling_delta_x: f64,
    pub scrolling_delta_y: f64,
    pub has_precise_scrolling_deltas: bool,
    pub phase: CarouselEventPhase,
    pub momentum_phase: CarouselEventPhase,
}

/// Mouse event type (`NSEventType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CarouselMouseEventType {
    LeftMouseDown,
    LeftMouseDragged,
    LeftMouseUp,
    RightMouseDown,
}

/// Event modifier flags (`NSEventModifierFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CarouselModifierFlags {
    pub control: bool,
}

/// Mouse event payload for `mouseDown:`, `trackMouseDown:`, and `rightMouseDown:`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CarouselMouseEvent {
    pub event_type: CarouselMouseEventType,
    pub location_in_window: CarouselPoint,
    pub delta_x: f64,
    pub timestamp: f64,
    pub modifier_flags: CarouselModifierFlags,
}

/// Result of handling `keyDown:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CarouselKeyOutcome {
    Handled,
    ForwardToSuper,
}

/// Result of handling `scrollWheel:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CarouselScrollWheelOutcome {
    Handled,
    ForwardToSuper,
    Ignored,
}

/// Result of handling `mouseDown:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CarouselMouseDownOutcome {
    Activated(CarouselIndexPath),
    ContextMenuRequested(CarouselIndexPath),
    ScrolledOrCancelled,
}

/// Result of handling `rightMouseDown:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CarouselRightMouseOutcome {
    Handled(CarouselIndexPath),
    ForwardToSuper,
}

/// Subclass / delegate hooks mirroring `VLCCarouselView`'s overridable methods.
pub trait CarouselViewHandler {
    /// Called when an item is clicked without dragging (`activateItemAtIndexPath:`).
    fn activate_item_at_index_path(&mut self, _index_path: CarouselIndexPath) {}

    /// Called when an item receives a context-menu trigger (`requestContextMenuForItemAtIndexPath:event:`).
    /// Returns `true` if handled.
    fn request_context_menu_for_item_at_index_path(
        &mut self,
        _index_path: CarouselIndexPath,
        _event: &CarouselMouseEvent,
    ) -> bool {
        false
    }
}

/// Default no-op handler matching `VLCCarouselView`'s base-class hook implementations.
#[derive(Debug, Copy, Clone, Default)]
pub struct DefaultCarouselViewHandler;

impl CarouselViewHandler for DefaultCarouselViewHandler {}

/// Active ease-in-out scroll animation state (`NSAnimationContext` + `CAMediaTimingFunction`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CarouselScrollAnimation {
    pub start_offset: f64,
    pub target_offset: f64,
    pub duration: f64,
    pub elapsed: f64,
}

impl CarouselScrollAnimation {
    /// Evaluate current offset using standard ease-in-out interpolation (`3t^2 - 2t^3`).
    pub fn current_offset(&self) -> f64 {
        if self.duration <= 0.0 || self.elapsed >= self.duration {
            return self.target_offset;
        }
        if self.elapsed <= 0.0 {
            return self.start_offset;
        }
        let t = (self.elapsed / self.duration).clamp(0.0, 1.0);
        let eased = t * t * (3.0 - 2.0 * t);
        self.start_offset + (self.target_offset - self.start_offset) * eased
    }

    /// Return `true` when the animation has completed.
    pub fn is_finished(&self) -> bool {
        self.duration <= 0.0 || self.elapsed >= self.duration
    }
}

/// Enclosing `NSClipView` state for bounds clamping and scrolling.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CarouselClipView {
    pub bounds: CarouselRect,
}

impl CarouselClipView {
    pub const fn new(bounds: CarouselRect) -> Self {
        Self { bounds }
    }

    /// Constrains `proposed_bounds` within `document_frame` expanded by `content_insets`
    /// (`[NSClipView constrainBoundsRect:]`).
    pub fn constrain_bounds_rect(
        &self,
        proposed_bounds: CarouselRect,
        document_frame: CarouselRect,
        content_insets: CarouselEdgeInsets,
    ) -> CarouselRect {
        let min_x = document_frame.min_x() - content_insets.left;
        let max_x = (document_frame.max_x() + content_insets.right - proposed_bounds.width()).max(min_x);
        let min_y = document_frame.min_y() - content_insets.bottom;
        let max_y = (document_frame.max_y() + content_insets.top - proposed_bounds.height()).max(min_y);

        let x = if proposed_bounds.origin.x.is_finite() {
            proposed_bounds.origin.x.clamp(min_x, max_x)
        } else {
            self.bounds.origin.x
        };
        let y = if proposed_bounds.origin.y.is_finite() {
            proposed_bounds.origin.y.clamp(min_y, max_y)
        } else {
            self.bounds.origin.y
        };

        CarouselRect::new(x, y, proposed_bounds.width(), proposed_bounds.height())
    }
}

/// Enclosing `NSScrollView` state.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CarouselScrollView {
    pub content_view: CarouselClipView,
    pub content_insets: CarouselEdgeInsets,
    pub window_origin: CarouselPoint,
    pub reflect_count: u64,
}

impl CarouselScrollView {
    pub const fn new(viewport_size: CarouselSize) -> Self {
        Self {
            content_view: CarouselClipView::new(CarouselRect::new(
                0.0,
                0.0,
                viewport_size.width,
                viewport_size.height,
            )),
            content_insets: CarouselEdgeInsets::new(0.0, 0.0, 0.0, 0.0),
            window_origin: CarouselPoint::new(0.0, 0.0),
            reflect_count: 0,
        }
    }

    #[inline]
    pub fn document_visible_rect(&self) -> CarouselRect {
        self.content_view.bounds
    }

    #[inline]
    pub fn reflect_scrolled_clip_view(&mut self) {
        self.reflect_count = self.reflect_count.saturating_add(1);
    }
}

/// Pure-Rust representation of `VLCCarouselView`.
#[derive(Debug, Clone)]
pub struct VLCCarouselView {
    /// Leading item inset (`leadingItemInset`).
    pub leading_item_inset: f64,
    /// Drag distance threshold (`VLCUIUnits.mouseDragThreshold`).
    pub mouse_drag_threshold: f64,
    /// View frame in the enclosing document coordinate space (`self.frame`).
    pub frame: CarouselRect,
    /// View bounds (`self.bounds`).
    pub bounds: CarouselRect,
    /// Whether a collection view layout is attached (`self.collectionViewLayout != nil`).
    pub has_collection_view_layout: bool,
    /// Whether the view is attached to an `NSWindow` (`self.window != nil`).
    pub has_window: bool,
    /// Whether this view is currently the window's first responder.
    pub is_first_responder: bool,
    /// Optional enclosing `NSScrollView`.
    pub enclosing_scroll_view: Option<CarouselScrollView>,
    /// Item count per section (`numberOfSections` / `numberOfItemsInSection:`).
    pub section_item_counts: Vec<usize>,
    /// Layout attributes provided by the collection view layout.
    pub layout_attributes: Vec<CarouselLayoutAttributes>,
    /// Active scroll animation, if any.
    pub active_animation: Option<CarouselScrollAnimation>,
    /// Most recently started animation (for inspection even before completion).
    pub last_animation: Option<CarouselScrollAnimation>,

    decelerating: bool,
    deceleration_velocity: f64,
    last_deceleration_time: f64,
    current_media_time: f64,
}

impl Default for VLCCarouselView {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for VLCCarouselView {
    fn drop(&mut self) {
        self.stop_decelerating();
    }
}

impl VLCCarouselView {
    /// Creates a new `VLCCarouselView` with default configuration.
    pub fn new() -> Self {
        Self {
            leading_item_inset: 0.0,
            mouse_drag_threshold: VLC_CAROUSEL_DEFAULT_MOUSE_DRAG_THRESHOLD,
            frame: CarouselRect::default(),
            bounds: CarouselRect::default(),
            has_collection_view_layout: true,
            has_window: true,
            is_first_responder: false,
            enclosing_scroll_view: None,
            section_item_counts: Vec::new(),
            layout_attributes: Vec::new(),
            active_animation: None,
            last_animation: None,
            decelerating: false,
            deceleration_velocity: 0.0,
            last_deceleration_time: 0.0,
            current_media_time: 0.0,
        }
    }

    /// Whether the carousel can scroll toward earlier items (`canScrollBackward`).
    pub fn can_scroll_backward(&self) -> bool {
        self.can_scroll_in_direction(false)
    }

    /// Whether the carousel can scroll toward later items (`canScrollForward`).
    pub fn can_scroll_forward(&self) -> bool {
        self.can_scroll_in_direction(true)
    }

    /// Whether inertial deceleration is currently active.
    pub fn is_decelerating(&self) -> bool {
        self.decelerating
    }

    /// Current inertial deceleration velocity in points per second.
    pub fn deceleration_velocity(&self) -> f64 {
        self.deceleration_velocity
    }

    /// Returns the current media clock time in seconds.
    pub fn current_media_time(&self) -> f64 {
        self.current_media_time
    }

    /// Sets the deterministic media clock time in seconds.
    pub fn set_media_time(&mut self, time_sec: f64) {
        self.current_media_time = time_sec;
    }

    /// Scrolls by one item forward (`forward == true`) or backward (`forward == false`).
    pub fn scroll_by_one_item_forward(&mut self, forward: bool) {
        self.stop_decelerating();

        let Some(scroll_view) = self.enclosing_scroll_view else {
            return;
        };

        let visible_offset = scroll_view.document_visible_rect().min_x();
        let leading_inset = self.leading_item_inset + scroll_view.content_insets.left;
        let attributes = self.item_layout_attributes();

        let target_attributes = if forward {
            attributes.iter().find(|attr| {
                let item_offset = attr.frame.min_x() - leading_inset;
                item_offset > visible_offset + VLC_CAROUSEL_SCROLL_POSITION_TOLERANCE
            })
        } else {
            attributes.iter().rev().find(|attr| {
                let item_offset = attr.frame.min_x() - leading_inset;
                item_offset < visible_offset - VLC_CAROUSEL_SCROLL_POSITION_TOLERANCE
            })
        };

        if let Some(target) = target_attributes {
            let target_offset = target.frame.min_x() - leading_inset;
            self.scroll_to_horizontal_offset(target_offset, true, VLC_CAROUSEL_ITEM_SCROLL_DURATION);
        } else if self.can_scroll_in_direction(forward) {
            // Allow scrolling to the edge when the remaining content contains no item starts.
            let edge_offset = self.horizontal_offset_beyond_edge_in_scroll_view(&scroll_view, forward);
            self.scroll_to_horizontal_offset(edge_offset, true, VLC_CAROUSEL_ITEM_SCROLL_DURATION);
        }
    }

    /// `acceptsFirstResponder` always returns `true`.
    pub fn accepts_first_responder(&self) -> bool {
        true
    }

    /// Handles left/right arrow key presses (`keyDown:`).
    pub fn key_down(&mut self, event: &CarouselKeyEvent) -> CarouselKeyOutcome {
        let Some(first_char) = event.characters_ignoring_modifiers.chars().next() else {
            return CarouselKeyOutcome::ForwardToSuper;
        };

        match first_char {
            NS_LEFT_ARROW_FUNCTION_KEY => {
                self.scroll_by_one_item_forward(false);
                CarouselKeyOutcome::Handled
            }
            NS_RIGHT_ARROW_FUNCTION_KEY => {
                self.scroll_by_one_item_forward(true);
                CarouselKeyOutcome::Handled
            }
            _ => CarouselKeyOutcome::ForwardToSuper,
        }
    }

    /// Handles trackpad gestures and discrete mouse wheel scrolling (`scrollWheel:`).
    pub fn scroll_wheel(&mut self, event: &CarouselScrollWheelEvent) -> CarouselScrollWheelOutcome {
        self.stop_decelerating();

        let horizontal_delta = event.scrolling_delta_x;
        let vertical_delta = event.scrolling_delta_y;
        let is_trackpad_gesture = event.has_precise_scrolling_deltas
            && (event.phase != CarouselEventPhase::None
                || event.momentum_phase != CarouselEventPhase::None);

        if horizontal_delta.abs() > vertical_delta.abs()
            && horizontal_delta.abs() > VLC_CAROUSEL_MINIMUM_SCROLL_WHEEL_DELTA
        {
            if is_trackpad_gesture {
                self.scroll_by_horizontal_delta(horizontal_delta);
            } else {
                self.scroll_by_one_item_forward(horizontal_delta < 0.0);
            }
            return CarouselScrollWheelOutcome::Handled;
        }

        if vertical_delta.abs() > VLC_CAROUSEL_MINIMUM_VERTICAL_SCROLL_DELTA
            && horizontal_delta.abs() <= VLC_CAROUSEL_MINIMUM_SCROLL_WHEEL_DELTA
        {
            return CarouselScrollWheelOutcome::ForwardToSuper;
        }

        CarouselScrollWheelOutcome::Ignored
    }

    /// Handles `mouseDown:` using the default no-op handler.
    pub fn mouse_down(
        &mut self,
        down_event: &CarouselMouseEvent,
        tracked_events: &[CarouselMouseEvent],
    ) -> CarouselMouseDownOutcome {
        let mut handler = DefaultCarouselViewHandler;
        self.mouse_down_with_handler(down_event, tracked_events, &mut handler)
    }

    /// Handles `mouseDown:` with a custom `CarouselViewHandler` for activation and context menu hooks.
    pub fn mouse_down_with_handler(
        &mut self,
        down_event: &CarouselMouseEvent,
        tracked_events: &[CarouselMouseEvent],
        handler: &mut dyn CarouselViewHandler,
    ) -> CarouselMouseDownOutcome {
        let down_point = self.convert_point_from_window(down_event.location_in_window);
        let clicked_index_path = self.index_path_for_item_at_point(down_point);
        if clicked_index_path.is_some() && self.has_window {
            self.is_first_responder = true;
        }

        let mouse_up_event = self.track_mouse_down(down_event, tracked_events);
        if let (Some(up_event), Some(index_path)) = (mouse_up_event, clicked_index_path) {
            if up_event.modifier_flags.control {
                let _ = handler.request_context_menu_for_item_at_index_path(index_path, &up_event);
                return CarouselMouseDownOutcome::ContextMenuRequested(index_path);
            }
            handler.activate_item_at_index_path(index_path);
            return CarouselMouseDownOutcome::Activated(index_path);
        }

        CarouselMouseDownOutcome::ScrolledOrCancelled
    }

    /// Tracks left mouse drag and release (`trackMouseDown:`).
    ///
    /// Returns `Some(mouse_up_event)` when the user released without exceeding
    /// `mouse_drag_threshold`, or `None` when a drag occurred (starting inertia if fast enough)
    /// or no window is attached.
    pub fn track_mouse_down(
        &mut self,
        down_event: &CarouselMouseEvent,
        tracked_events: &[CarouselMouseEvent],
    ) -> Option<CarouselMouseEvent> {
        self.stop_decelerating();

        if !self.has_window {
            return None;
        }

        let down_point = down_event.location_in_window;
        let mut previous_timestamp = down_event.timestamp;
        let mut horizontal_velocity = 0.0;
        let mut did_drag = false;

        for &tracked_event in tracked_events {
            if tracked_event.event_type != CarouselMouseEventType::LeftMouseDragged
                && tracked_event.event_type != CarouselMouseEventType::LeftMouseUp
            {
                continue;
            }

            let point = tracked_event.location_in_window;
            did_drag |=
                f64::hypot(point.x - down_point.x, point.y - down_point.y) >= self.mouse_drag_threshold;

            if tracked_event.event_type == CarouselMouseEventType::LeftMouseUp {
                if !did_drag {
                    return Some(tracked_event);
                }
                break;
            }

            let elapsed = tracked_event.timestamp - previous_timestamp;
            if elapsed > 0.0 {
                let instant_velocity = tracked_event.delta_x / elapsed;
                horizontal_velocity = horizontal_velocity * VLC_CAROUSEL_DRAG_VELOCITY_SMOOTHING_FACTOR
                    + instant_velocity * (1.0 - VLC_CAROUSEL_DRAG_VELOCITY_SMOOTHING_FACTOR);
            }
            previous_timestamp = tracked_event.timestamp;

            if did_drag {
                self.scroll_by_horizontal_delta(tracked_event.delta_x);
            }
        }

        if horizontal_velocity.abs() >= VLC_CAROUSEL_MINIMUM_INERTIAL_VELOCITY {
            self.start_decelerating_with_velocity(horizontal_velocity);
        }

        None
    }

    /// Handles `rightMouseDown:` with a custom `CarouselViewHandler`.
    pub fn right_mouse_down_with_handler(
        &mut self,
        event: &CarouselMouseEvent,
        handler: &mut dyn CarouselViewHandler,
    ) -> CarouselRightMouseOutcome {
        let point = self.convert_point_from_window(event.location_in_window);
        if let Some(index_path) = self.index_path_for_item_at_point(point) {
            if handler.request_context_menu_for_item_at_index_path(index_path, event) {
                return CarouselRightMouseOutcome::Handled(index_path);
            }
        }

        CarouselRightMouseOutcome::ForwardToSuper
    }

    /// Advances active ease-in-out scroll animation by `elapsed` seconds.
    /// Returns `true` if an animation is still in progress after this step.
    pub fn step_animation(&mut self, elapsed: f64) -> bool {
        let Some(mut anim) = self.active_animation else {
            return false;
        };

        if elapsed > 0.0 {
            anim.elapsed += elapsed;
        }

        let offset = anim.current_offset();
        let finished = anim.is_finished();

        if let Some(scroll_view) = self.enclosing_scroll_view.as_mut() {
            let mut proposed = scroll_view.content_view.bounds;
            proposed.origin.x = offset;
            let constrained = scroll_view.content_view.constrain_bounds_rect(
                proposed,
                self.frame,
                scroll_view.content_insets,
            );
            scroll_view.content_view.bounds.origin = constrained.origin;
            if finished {
                scroll_view.reflect_scrolled_clip_view();
            }
        }

        if finished {
            self.active_animation = None;
            false
        } else {
            self.active_animation = Some(anim);
            true
        }
    }

    /// Advances inertial deceleration to `current_time` seconds (`decelerate`).
    /// Returns `true` if deceleration remains active.
    pub fn decelerate_at(&mut self, current_time: f64) -> bool {
        if !self.decelerating {
            return false;
        }

        self.current_media_time = current_time;
        let elapsed = (current_time - self.last_deceleration_time).max(0.0);
        self.last_deceleration_time = current_time;

        let previous_offset = self
            .enclosing_scroll_view
            .map(|sv| sv.document_visible_rect().min_x())
            .unwrap_or(0.0);

        self.scroll_by_horizontal_delta(self.deceleration_velocity * elapsed);

        let current_offset = self
            .enclosing_scroll_view
            .map(|sv| sv.document_visible_rect().min_x())
            .unwrap_or(0.0);

        self.deceleration_velocity *= VLC_CAROUSEL_DECELERATION_RATE.powf(elapsed);

        if self.deceleration_velocity.abs() < VLC_CAROUSEL_DECELERATION_STOP_VELOCITY
            || (current_offset - previous_offset).abs() < VLC_CAROUSEL_DECELERATION_EDGE_TOLERANCE
        {
            self.stop_decelerating();
        }

        self.decelerating
    }

    /// Advances inertial deceleration by `VLC_CAROUSEL_DECELERATION_INTERVAL` (1/60 s).
    pub fn decelerate_tick(&mut self) -> bool {
        let next_time = self.last_deceleration_time + VLC_CAROUSEL_DECELERATION_INTERVAL;
        self.decelerate_at(next_time)
    }

    /// Starts inertial scrolling with an initial horizontal velocity (`startDeceleratingWithVelocity:`).
    pub fn start_decelerating_with_velocity(&mut self, velocity: f64) {
        self.stop_decelerating();
        self.deceleration_velocity = velocity;
        self.last_deceleration_time = self.current_media_time;
        self.decelerating = true;
    }

    /// Stops inertial scrolling (`stopDecelerating`).
    pub fn stop_decelerating(&mut self) {
        self.decelerating = false;
    }

    /// Converts a window-space point into the carousel's local bounds space.
    pub fn convert_point_from_window(&self, window_point: CarouselPoint) -> CarouselPoint {
        let (window_origin, visible_origin) = self
            .enclosing_scroll_view
            .map(|sv| (sv.window_origin, sv.document_visible_rect().origin))
            .unwrap_or_default();

        CarouselPoint::new(
            window_point.x - window_origin.x + visible_origin.x,
            window_point.y - window_origin.y + visible_origin.y,
        )
    }

    /// Returns the `CarouselIndexPath` of the item whose frame contains `point` (`indexPathForItemAtPoint:`).
    pub fn index_path_for_item_at_point(&self, point: CarouselPoint) -> Option<CarouselIndexPath> {
        self.item_layout_attributes()
            .into_iter()
            .find(|attr| attr.frame.contains_point(point))
            .map(|attr| attr.index_path)
    }

    /// Checks whether the carousel can scroll in `forward` direction (`canScrollInDirection:`).
    fn can_scroll_in_direction(&self, forward: bool) -> bool {
        let Some(scroll_view) = self.enclosing_scroll_view else {
            return false;
        };
        if !self.has_collection_view_layout {
            return false;
        }

        let bounds = scroll_view.content_view.bounds;
        if bounds.width() <= 0.0 {
            return false;
        }

        let mut proposed_bounds = bounds;
        proposed_bounds.origin.x =
            self.horizontal_offset_beyond_edge_in_scroll_view(&scroll_view, forward);
        let endpoint = scroll_view
            .content_view
            .constrain_bounds_rect(proposed_bounds, self.frame, scroll_view.content_insets)
            .min_x();
        let distance = if forward {
            endpoint - bounds.min_x()
        } else {
            bounds.min_x() - endpoint
        };

        distance > VLC_CAROUSEL_SCROLL_POSITION_TOLERANCE && self.has_items()
    }

    /// Returns an X offset beyond the leading or trailing edge (`horizontalOffsetBeyondEdgeInScrollView:forward:`).
    fn horizontal_offset_beyond_edge_in_scroll_view(
        &self,
        scroll_view: &CarouselScrollView,
        forward: bool,
    ) -> f64 {
        if forward {
            self.frame.max_x() + scroll_view.content_insets.right.abs()
        } else {
            self.frame.min_x()
                - scroll_view.content_view.bounds.width()
                - scroll_view.content_insets.left.abs()
        }
    }

    /// Returns `true` if any section contains at least one item (`hasItems`).
    pub fn has_items(&self) -> bool {
        self.section_item_counts.iter().any(|&count| count > 0)
    }

    /// Shifts the visible horizontal origin by `-delta` without animation (`scrollByHorizontalDelta:`).
    pub fn scroll_by_horizontal_delta(&mut self, delta: f64) {
        let Some(scroll_view) = self.enclosing_scroll_view else {
            return;
        };

        let visible_rect = scroll_view.document_visible_rect();
        self.scroll_to_horizontal_offset(visible_rect.min_x() - delta, false, 0.0);
    }

    /// Scrolls to `offset` in document coordinates, optionally animating (`scrollToHorizontalOffset:animated:duration:`).
    pub fn scroll_to_horizontal_offset(&mut self, offset: f64, animated: bool, duration: f64) {
        let Some(scroll_view) = self.enclosing_scroll_view.as_mut() else {
            return;
        };

        let mut proposed_bounds = scroll_view.content_view.bounds;
        proposed_bounds.origin.x = offset;
        let constrained = scroll_view.content_view.constrain_bounds_rect(
            proposed_bounds,
            self.frame,
            scroll_view.content_insets,
        );
        let target_point = constrained.origin;

        if !animated || duration <= 0.0 {
            self.active_animation = None;
            scroll_view.content_view.bounds.origin = target_point;
            scroll_view.reflect_scrolled_clip_view();
            return;
        }

        let start_offset = scroll_view.content_view.bounds.origin.x;
        let anim = CarouselScrollAnimation {
            start_offset,
            target_offset: target_point.x,
            duration,
            elapsed: 0.0,
        };
        self.active_animation = Some(anim);
        self.last_animation = Some(anim);
    }

    /// Filters layout attributes to items intersecting `self.bounds`, sorted by `min_x` (`itemLayoutAttributes`).
    pub fn item_layout_attributes(&self) -> Vec<CarouselLayoutAttributes> {
        let mut items: Vec<CarouselLayoutAttributes> = self
            .layout_attributes
            .iter()
            .copied()
            .filter(|attr| {
                attr.represented_element_category == CarouselElementCategory::Item
                    && attr.frame.intersects(self.bounds)
            })
            .collect();

        items.sort_by(|first, second| {
            let first_x = first.frame.min_x();
            let second_x = second.frame.min_x();
            if first_x < second_x {
                Ordering::Less
            } else if first_x > second_x {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        });

        items
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RecordingHandler {
        activated: Vec<CarouselIndexPath>,
        context_menus: Vec<CarouselIndexPath>,
        consume_context_menu: bool,
    }

    impl RecordingHandler {
        fn new(consume_context_menu: bool) -> Self {
            Self {
                activated: Vec::new(),
                context_menus: Vec::new(),
                consume_context_menu,
            }
        }
    }

    impl CarouselViewHandler for RecordingHandler {
        fn activate_item_at_index_path(&mut self, index_path: CarouselIndexPath) {
            self.activated.push(index_path);
        }

        fn request_context_menu_for_item_at_index_path(
            &mut self,
            index_path: CarouselIndexPath,
            _event: &CarouselMouseEvent,
        ) -> bool {
            self.context_menus.push(index_path);
            self.consume_context_menu
        }
    }

    fn make_carousel(item_count: usize, item_width: f64, spacing: f64, viewport_width: f64) -> VLCCarouselView {
        let mut view = VLCCarouselView::new();
        let leading = 16.0;
        view.leading_item_inset = leading;

        let doc_width = leading * 2.0
            + item_count as f64 * item_width
            + (item_count.saturating_sub(1)) as f64 * spacing;
        let doc_rect = CarouselRect::new(0.0, 0.0, doc_width, 200.0);
        view.frame = doc_rect;
        view.bounds = doc_rect;
        view.section_item_counts = vec![item_count];

        let mut sv = CarouselScrollView::new(CarouselSize::new(viewport_width, 200.0));
        sv.content_insets = CarouselEdgeInsets::new(0.0, 10.0, 0.0, 10.0);
        sv.content_view.bounds.origin.x = -sv.content_insets.left;
        view.enclosing_scroll_view = Some(sv);

        for i in 0..item_count {
            let x = leading + i as f64 * (item_width + spacing);
            view.layout_attributes.push(CarouselLayoutAttributes::item(
                CarouselIndexPath::new(0, i),
                CarouselRect::new(x, 10.0, item_width, 180.0),
            ));
        }

        // Also include a supplementary header to verify item_layout_attributes filters it out.
        view.layout_attributes.push(CarouselLayoutAttributes {
            index_path: CarouselIndexPath::new(0, 0),
            frame: CarouselRect::new(0.0, 0.0, 50.0, 20.0),
            represented_element_category: CarouselElementCategory::SupplementaryView,
        });

        view
    }

    #[test]
    fn item_by_item_navigation_and_scrollability() {
        let mut carousel = make_carousel(5, 100.0, 20.0, 300.0);

        // Starts at leading edge (-10.0 due to left content inset).
        assert!(!carousel.can_scroll_backward());
        assert!(carousel.can_scroll_forward());
        assert_eq!(carousel.item_layout_attributes().len(), 5);

        // Navigate forward via right arrow key -> should target item 1 (136 - (16 + 10) = 110).
        let outcome = carousel.key_down(&CarouselKeyEvent::new(NS_RIGHT_ARROW_FUNCTION_KEY.to_string()));
        assert_eq!(outcome, CarouselKeyOutcome::Handled);
        let anim = carousel.active_animation.expect("expected item scroll animation");
        assert!((anim.target_offset - 110.0).abs() < 1e-6);

        // Complete animation and verify backward & forward scrollability.
        assert!(!carousel.step_animation(VLC_CAROUSEL_ITEM_SCROLL_DURATION));
        let visible_x = carousel.enclosing_scroll_view.unwrap().document_visible_rect().min_x();
        assert!((visible_x - 110.0).abs() < 1e-6);
        assert!(carousel.can_scroll_backward());
        assert!(carousel.can_scroll_forward());

        // Navigate backward via left arrow key -> returns to item 0 (16 - (16 + 10) = -10).
        let back_outcome = carousel.key_down(&CarouselKeyEvent::new(NS_LEFT_ARROW_FUNCTION_KEY.to_string()));
        assert_eq!(back_outcome, CarouselKeyOutcome::Handled);
        assert!(!carousel.step_animation(VLC_CAROUSEL_ITEM_SCROLL_DURATION));
        let visible_x = carousel.enclosing_scroll_view.unwrap().document_visible_rect().min_x();
        assert!((visible_x - (-10.0)).abs() < 1e-6);
        assert!(!carousel.can_scroll_backward());
    }

    #[test]
    fn scroll_wheel_trackpad_vs_discrete_and_vertical_passthrough() {
        let mut carousel = make_carousel(6, 100.0, 20.0, 300.0);

        // Trackpad gesture with precise deltas scrolls directly by -delta_x.
        let trackpad_evt = CarouselScrollWheelEvent {
            scrolling_delta_x: -45.0,
            scrolling_delta_y: 2.0,
            has_precise_scrolling_deltas: true,
            phase: CarouselEventPhase::Changed,
            momentum_phase: CarouselEventPhase::None,
        };
        assert_eq!(carousel.scroll_wheel(&trackpad_evt), CarouselScrollWheelOutcome::Handled);
        let visible_x = carousel.enclosing_scroll_view.unwrap().document_visible_rect().min_x();
        assert!((visible_x - 35.0).abs() < 1e-6);

        // Vertical scroll with negligible horizontal delta forwards to super.
        let vertical_evt = CarouselScrollWheelEvent {
            scrolling_delta_x: 0.05,
            scrolling_delta_y: 3.0,
            has_precise_scrolling_deltas: false,
            phase: CarouselEventPhase::None,
            momentum_phase: CarouselEventPhase::None,
        };
        assert_eq!(
            carousel.scroll_wheel(&vertical_evt),
            CarouselScrollWheelOutcome::ForwardToSuper
        );

        // Discrete mouse wheel horizontal tick triggers one-item animated scroll.
        let wheel_evt = CarouselScrollWheelEvent {
            scrolling_delta_x: -2.0,
            scrolling_delta_y: 0.0,
            has_precise_scrolling_deltas: false,
            phase: CarouselEventPhase::None,
            momentum_phase: CarouselEventPhase::None,
        };
        assert_eq!(carousel.scroll_wheel(&wheel_evt), CarouselScrollWheelOutcome::Handled);
        assert!(carousel.active_animation.is_some());
    }

    #[test]
    fn drag_inertia_and_exponential_deceleration_stop() {
        let mut carousel = make_carousel(10, 120.0, 20.0, 300.0);

        let down = CarouselMouseEvent {
            event_type: CarouselMouseEventType::LeftMouseDown,
            location_in_window: CarouselPoint::new(200.0, 100.0),
            delta_x: 0.0,
            timestamp: 1.0,
            modifier_flags: CarouselModifierFlags::default(),
        };
        // Drag left (negative delta_x scrolls forward) fast enough to trigger inertia (> 40 pt/s).
        let tracked = [
            CarouselMouseEvent {
                event_type: CarouselMouseEventType::LeftMouseDragged,
                location_in_window: CarouselPoint::new(170.0, 100.0),
                delta_x: -30.0,
                timestamp: 1.02,
                modifier_flags: CarouselModifierFlags::default(),
            },
            CarouselMouseEvent {
                event_type: CarouselMouseEventType::LeftMouseDragged,
                location_in_window: CarouselPoint::new(140.0, 100.0),
                delta_x: -30.0,
                timestamp: 1.04,
                modifier_flags: CarouselModifierFlags::default(),
            },
            CarouselMouseEvent {
                event_type: CarouselMouseEventType::LeftMouseUp,
                location_in_window: CarouselPoint::new(140.0, 100.0),
                delta_x: 0.0,
                timestamp: 1.05,
                modifier_flags: CarouselModifierFlags::default(),
            },
        ];

        assert!(carousel.track_mouse_down(&down, &tracked).is_none());
        assert!(carousel.is_decelerating());
        assert!(carousel.deceleration_velocity().abs() >= VLC_CAROUSEL_MINIMUM_INERTIAL_VELOCITY);

        // Run fixed 60 Hz ticks until deceleration naturally stops (bounded well under 200 ticks).
        let mut ticks = 0;
        while carousel.is_decelerating() && ticks < 200 {
            carousel.decelerate_tick();
            ticks += 1;
        }
        assert!(!carousel.is_decelerating());
        assert!(ticks > 0 && ticks < 200);
    }

    #[test]
    fn mouse_click_activation_ctrl_click_and_right_click() {
        let mut carousel = make_carousel(4, 100.0, 20.0, 300.0);
        // Item 0 is at x=[16, 116], visible_origin.x=-10 => window point x=50 maps to local x=40.
        let mut handler = RecordingHandler::new(true);

        let down = CarouselMouseEvent {
            event_type: CarouselMouseEventType::LeftMouseDown,
            location_in_window: CarouselPoint::new(50.0, 100.0),
            delta_x: 0.0,
            timestamp: 2.0,
            modifier_flags: CarouselModifierFlags::default(),
        };
        let up_normal = [CarouselMouseEvent {
            event_type: CarouselMouseEventType::LeftMouseUp,
            location_in_window: CarouselPoint::new(51.0, 100.0),
            delta_x: 0.0,
            timestamp: 2.05,
            modifier_flags: CarouselModifierFlags::default(),
        }];
        assert_eq!(
            carousel.mouse_down_with_handler(&down, &up_normal, &mut handler),
            CarouselMouseDownOutcome::Activated(CarouselIndexPath::new(0, 0))
        );
        assert!(carousel.is_first_responder);
        assert_eq!(handler.activated, vec![CarouselIndexPath::new(0, 0)]);

        // Control-click triggers context menu instead of activation.
        let up_ctrl = [CarouselMouseEvent {
            event_type: CarouselMouseEventType::LeftMouseUp,
            location_in_window: CarouselPoint::new(50.0, 100.0),
            delta_x: 0.0,
            timestamp: 3.05,
            modifier_flags: CarouselModifierFlags { control: true },
        }];
        assert_eq!(
            carousel.mouse_down_with_handler(&down, &up_ctrl, &mut handler),
            CarouselMouseDownOutcome::ContextMenuRequested(CarouselIndexPath::new(0, 0))
        );
        assert_eq!(handler.context_menus, vec![CarouselIndexPath::new(0, 0)]);

        // Right-click on empty space forwards to super.
        let right_empty = CarouselMouseEvent {
            event_type: CarouselMouseEventType::RightMouseDown,
            location_in_window: CarouselPoint::new(5.0, 100.0),
            delta_x: 0.0,
            timestamp: 4.0,
            modifier_flags: CarouselModifierFlags::default(),
        };
        assert_eq!(
            carousel.right_mouse_down_with_handler(&right_empty, &mut handler),
            CarouselRightMouseOutcome::ForwardToSuper
        );
    }
}
