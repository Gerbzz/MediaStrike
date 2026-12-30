//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCTrackingView.h`.
//!
//! Upstream source: `modules/gui/macosx/views/VLCTrackingView.h`
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! Upstream license: GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later; crate provenance LGPL-2.1-or-later / GPL-2.0-or-later).

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::prelude::*;

/// Default transition animation duration for [`VlcTrackingView`] (300 ms / 0.3 s).
pub const VLC_TRACKING_VIEW_ANIMATION_DURATION: VlcTick = vlc_tick_from_ms(300);

/// Default transition animation duration in seconds.
pub const VLC_TRACKING_VIEW_ANIMATION_DURATION_SECS: f64 = 0.3;

/// Callback invoked when the pointer enters or exits a [`VlcTrackingView`].
///
/// Mirrors Objective-C `typedef void(^EnterExitBlock)(void);`.
pub type EnterExitBlock = Box<dyn FnMut()>;

/// 2D point in view coordinates (mirrors AppKit `NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct TrackingPoint {
    pub x: f64,
    pub y: f64,
}

impl TrackingPoint {
    /// Creates a new point at `(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D rectangle in view coordinates (mirrors AppKit `NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct TrackingRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl TrackingRect {
    /// Creates a new rectangle with origin `(x, y)` and extent `(width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` if `point` lies within this rectangle (`[x, x + width)` × `[y, y + height)`).
    pub fn contains_point(&self, point: TrackingPoint) -> bool {
        if self.width <= 0.0 || self.height <= 0.0 {
            return false;
        }
        point.x >= self.x
            && point.x < self.x + self.width
            && point.y >= self.y
            && point.y < self.y + self.height
    }
}

/// Mutable state of a tracked subview (`NSView` visibility and alpha properties).
#[derive(Debug, Clone, PartialEq)]
pub struct TrackedViewState {
    pub name: String,
    pub hidden: bool,
    pub alpha_value: f64,
}

impl Default for TrackedViewState {
    fn default() -> Self {
        Self {
            name: String::new(),
            hidden: false,
            alpha_value: 1.0,
        }
    }
}

/// Shared handle to a managed view (`NSView *` equivalent in pure Rust).
#[derive(Debug, Clone, Default)]
pub struct TrackedView {
    inner: Rc<RefCell<TrackedViewState>>,
}

impl TrackedView {
    /// Creates a new visible view with full opacity (`alpha_value = 1.0`).
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            inner: Rc::new(RefCell::new(TrackedViewState {
                name: name.into(),
                hidden: false,
                alpha_value: 1.0,
            })),
        }
    }

    /// Returns whether the view is currently hidden.
    pub fn is_hidden(&self) -> bool {
        self.inner.borrow().hidden
    }

    /// Sets whether the view is hidden.
    pub fn set_hidden(&self, hidden: bool) {
        self.inner.borrow_mut().hidden = hidden;
    }

    /// Returns the current alpha value (`0.0..=1.0`).
    pub fn alpha_value(&self) -> f64 {
        self.inner.borrow().alpha_value
    }

    /// Sets the alpha value, clamped to `0.0..=1.0`.
    pub fn set_alpha_value(&self, alpha: f64) {
        self.inner.borrow_mut().alpha_value = alpha.clamp(0.0, 1.0);
    }

    /// Returns the view label/identifier.
    pub fn name(&self) -> String {
        self.inner.borrow().name.clone()
    }
}

/// Pending animated transition snapshot so stale completion handlers do not
/// override newer enter/exit state.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct PendingTransition {
    start_mouse_in: bool,
    hide_views_to_hide: bool,
    hide_views_to_show: bool,
}

/// Pure-Rust representation of `VLCTrackingView : NSView`.
///
/// Tracks pointer enter/exit events over its bounds and coordinates visibility
/// and alpha transitions for `views_to_hide` (hidden when mouse is out) and
/// `views_to_show` (shown when mouse is out), invoking optional
/// `mouse_entered_block` and `mouse_exited_block` callbacks.
pub struct VlcTrackingView {
    /// Whether pointer tracking reactions are enabled (defaults to `true`).
    pub enabled: bool,
    /// Whether visibility changes animate alpha over [`VLC_TRACKING_VIEW_ANIMATION_DURATION`] (defaults to `true`).
    pub animates_transition: bool,
    /// Views to hide when the pointer exits and reveal when it enters (`viewsToHide`).
    pub views_to_hide: Option<Vec<TrackedView>>,
    /// Views to show when the pointer exits and hide when it enters (`viewsToShow`).
    pub views_to_show: Option<Vec<TrackedView>>,
    /// Optional callback invoked on pointer entry (`mouseEnteredBlock`).
    pub mouse_entered_block: Option<EnterExitBlock>,
    /// Optional callback invoked on pointer exit (`mouseExitedBlock`).
    pub mouse_exited_block: Option<EnterExitBlock>,
    bounds: TrackingRect,
    mouse_in: bool,
    tracking_area: Option<TrackingRect>,
    pending_transition: Option<PendingTransition>,
}

/// Upstream Objective-C symbol alias for [`VlcTrackingView`].
pub type VLCTrackingView = VlcTrackingView;

impl Default for VlcTrackingView {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcTrackingView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcTrackingView")
            .field("enabled", &self.enabled)
            .field("animates_transition", &self.animates_transition)
            .field(
                "views_to_hide_len",
                &self.views_to_hide.as_ref().map_or(0, Vec::len),
            )
            .field(
                "views_to_show_len",
                &self.views_to_show.as_ref().map_or(0, Vec::len),
            )
            .field("has_mouse_entered_block", &self.mouse_entered_block.is_some())
            .field("has_mouse_exited_block", &self.mouse_exited_block.is_some())
            .field("bounds", &self.bounds)
            .field("mouse_in", &self.mouse_in)
            .finish()
    }
}

impl VlcTrackingView {
    /// Creates a new `VlcTrackingView` with default properties (`enabled = true`,
    /// `animates_transition = true`, `mouse_in = false`).
    pub fn new() -> Self {
        Self {
            enabled: true,
            animates_transition: true,
            views_to_hide: None,
            views_to_show: None,
            mouse_entered_block: None,
            mouse_exited_block: None,
            bounds: TrackingRect::default(),
            mouse_in: false,
            tracking_area: None,
            pending_transition: None,
        }
    }

    /// Creates a new `VlcTrackingView` initialized with `bounds` (`initWithFrame:`).
    pub fn with_frame(bounds: TrackingRect) -> Self {
        let mut view = Self::new();
        view.bounds = bounds;
        view
    }

    /// Sets a single view to hide when the mouse exits (`- (void)setViewToHide:(nullable NSView *)view`).
    ///
    /// Passing `None` clears `views_to_hide`.
    pub fn set_view_to_hide(&mut self, view: Option<TrackedView>) {
        self.views_to_hide = view.map(|v| vec![v]);
    }

    /// Sets a single view to show when the mouse exits (`- (void)setViewToShow:(nullable NSView *)view`).
    ///
    /// Passing `None` clears `views_to_show`.
    pub fn set_view_to_show(&mut self, view: Option<TrackedView>) {
        self.views_to_show = view.map(|v| vec![v]);
    }

    /// Returns the view bounds rectangle.
    pub fn bounds(&self) -> TrackingRect {
        self.bounds
    }

    /// Updates the view bounds rectangle.
    pub fn set_bounds(&mut self, bounds: TrackingRect) {
        self.bounds = bounds;
    }

    /// Returns whether the pointer is currently tracked as inside the view.
    pub fn is_mouse_in(&self) -> bool {
        self.mouse_in
    }

    /// Returns the currently installed tracking area rectangle, if any.
    pub fn tracking_area(&self) -> Option<TrackingRect> {
        self.tracking_area
    }

    /// Applies the transition for the current `mouse_in` state.
    pub fn perform_transition(&mut self) {
        let hide_vth = !self.mouse_in;
        let hide_vts = self.mouse_in;

        if self.animates_transition {
            if let Some(views) = &self.views_to_hide {
                for view in views {
                    view.set_hidden(false);
                    view.set_alpha_value(if hide_vth { 0.0 } else { 1.0 });
                }
            }
            if let Some(views) = &self.views_to_show {
                for view in views {
                    view.set_hidden(false);
                    view.set_alpha_value(if hide_vts { 0.0 } else { 1.0 });
                }
            }
            self.pending_transition = Some(PendingTransition {
                start_mouse_in: self.mouse_in,
                hide_views_to_hide: hide_vth,
                hide_views_to_show: hide_vts,
            });
        } else {
            self.pending_transition = None;
            if let Some(views) = &self.views_to_hide {
                for view in views {
                    view.set_hidden(hide_vth);
                }
            }
            if let Some(views) = &self.views_to_show {
                for view in views {
                    view.set_hidden(hide_vts);
                }
            }
        }
    }

    /// Finalizes a pending animated transition, applying `hidden` flags if
    /// `mouse_in` still matches the state at transition start.
    pub fn complete_transition(&mut self) {
        let Some(pending) = self.pending_transition.take() else {
            return;
        };
        if pending.start_mouse_in != self.mouse_in {
            return;
        }
        if let Some(views) = &self.views_to_hide {
            for view in views {
                view.set_hidden(pending.hide_views_to_hide);
            }
        }
        if let Some(views) = &self.views_to_show {
            for view in views {
                view.set_hidden(pending.hide_views_to_show);
            }
        }
    }

    /// Handles a mouse-entered event (`mouseEntered:`).
    pub fn handle_mouse_enter(&mut self) {
        if !self.enabled {
            return;
        }
        self.mouse_in = true;
        self.perform_transition();
        if let Some(cb) = self.mouse_entered_block.as_mut() {
            cb();
        }
    }

    /// Handles a mouse-exited event (`mouseExited:`).
    pub fn handle_mouse_exit(&mut self) {
        if !self.enabled {
            return;
        }
        self.mouse_in = false;
        self.perform_transition();
        if let Some(cb) = self.mouse_exited_block.as_mut() {
            cb();
        }
    }

    /// Reinstalls the tracking area to match `bounds` and reconciles pointer
    /// containment for `mouse_location` (mirrors `updateTrackingAreas`).
    pub fn update_tracking_areas(&mut self, mouse_location: TrackingPoint) {
        self.tracking_area = Some(self.bounds);
        let mouse_inside = self.bounds.contains_point(mouse_location);
        if mouse_inside && !self.mouse_in {
            self.handle_mouse_enter();
        } else if !mouse_inside && self.mouse_in {
            self.handle_mouse_exit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn defaults_and_single_view_setters() {
        let mut view = VlcTrackingView::new();
        assert!(view.enabled);
        assert!(view.animates_transition);
        assert!(!view.is_mouse_in());
        assert_eq!(VLC_TRACKING_VIEW_ANIMATION_DURATION, 300_000);

        let hide_target = TrackedView::new("controls");
        let show_target = TrackedView::new("placeholder");
        view.set_view_to_hide(Some(hide_target.clone()));
        view.set_view_to_show(Some(show_target.clone()));
        assert_eq!(view.views_to_hide.as_ref().map(Vec::len), Some(1));
        assert_eq!(view.views_to_show.as_ref().map(Vec::len), Some(1));

        view.set_view_to_hide(None);
        view.set_view_to_show(None);
        assert!(view.views_to_hide.is_none());
        assert!(view.views_to_show.is_none());
    }

    #[test]
    fn enter_exit_non_animated_toggles_visibility_and_callbacks() {
        let entered = Rc::new(Cell::new(0u32));
        let exited = Rc::new(Cell::new(0u32));
        let entered_c = Rc::clone(&entered);
        let exited_c = Rc::clone(&exited);

        let hide_target = TrackedView::new("overlay");
        let show_target = TrackedView::new("idle_badge");

        let mut view = VlcTrackingView::new();
        view.animates_transition = false;
        view.set_view_to_hide(Some(hide_target.clone()));
        view.set_view_to_show(Some(show_target.clone()));
        view.mouse_entered_block = Some(Box::new(move || {
            entered_c.set(entered_c.get() + 1);
        }));
        view.mouse_exited_block = Some(Box::new(move || {
            exited_c.set(exited_c.get() + 1);
        }));

        view.handle_mouse_enter();
        assert!(view.is_mouse_in());
        assert!(!hide_target.is_hidden());
        assert!(show_target.is_hidden());
        assert_eq!(entered.get(), 1);
        assert_eq!(exited.get(), 0);

        view.handle_mouse_exit();
        assert!(!view.is_mouse_in());
        assert!(hide_target.is_hidden());
        assert!(!show_target.is_hidden());
        assert_eq!(entered.get(), 1);
        assert_eq!(exited.get(), 1);
    }

    #[test]
    fn disabled_view_ignores_pointer_events() {
        let called = Rc::new(Cell::new(false));
        let called_c = Rc::clone(&called);

        let hide_target = TrackedView::new("overlay");
        let mut view = VlcTrackingView::new();
        view.enabled = false;
        view.set_view_to_hide(Some(hide_target.clone()));
        view.mouse_entered_block = Some(Box::new(move || called_c.set(true)));

        view.handle_mouse_enter();
        assert!(!view.is_mouse_in());
        assert!(!called.get());
        assert!(!hide_target.is_hidden());
    }

    #[test]
    fn animated_transition_and_update_tracking_areas() {
        let hide_target = TrackedView::new("hud");
        let show_target = TrackedView::new("poster");

        let mut view = VlcTrackingView::with_frame(TrackingRect::new(0.0, 0.0, 100.0, 50.0));
        view.set_view_to_hide(Some(hide_target.clone()));
        view.set_view_to_show(Some(show_target.clone()));

        view.update_tracking_areas(TrackingPoint::new(25.0, 10.0));
        assert_eq!(view.tracking_area(), Some(TrackingRect::new(0.0, 0.0, 100.0, 50.0)));
        assert!(view.is_mouse_in());
        assert_eq!(hide_target.alpha_value(), 1.0);
        assert_eq!(show_target.alpha_value(), 0.0);
        assert!(!hide_target.is_hidden());
        assert!(!show_target.is_hidden());

        view.complete_transition();
        assert!(!hide_target.is_hidden());
        assert!(show_target.is_hidden());

        view.update_tracking_areas(TrackingPoint::new(150.0, 10.0));
        assert!(!view.is_mouse_in());
        assert_eq!(hide_target.alpha_value(), 0.0);
        assert_eq!(show_target.alpha_value(), 1.0);
        view.complete_transition();
        assert!(hide_target.is_hidden());
        assert!(!show_target.is_hidden());
    }
}
