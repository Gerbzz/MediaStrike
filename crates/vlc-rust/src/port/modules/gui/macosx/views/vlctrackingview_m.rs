//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCTrackingView.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCTrackingView.m` (and `VLCTrackingView.h`)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).
//!
//! `VLCTrackingView` tracks mouse enter/exit transitions across its bounds (including when the
//! view moves under a stationary cursor inside a scroll view via `updateTrackingAreas`),
//! coordinates fade/visibility transitions on `viewsToHide` and `viewsToShow`, and invokes
//! optional `mouseEnteredBlock` / `mouseExitedBlock` callbacks while `enabled` is true.

use crate::prelude::*;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Default transition animation duration in seconds (`runAnimationRespectingPreferencesWithDuration:0.3`).
pub const TRANSITION_ANIMATION_DURATION: f64 = 0.3;

/// Tracking area option flag mirroring AppKit's `NSTrackingMouseEnteredAndExited`.
pub const NS_TRACKING_MOUSE_ENTERED_AND_EXITED: u32 = 1 << 0;

/// Tracking area option flag mirroring AppKit's `NSTrackingActiveAlways`.
pub const NS_TRACKING_ACTIVE_ALWAYS: u32 = 1 << 7;

/// Combined tracking options used in `-[VLCTrackingView updateTrackingAreas]`.
pub const DEFAULT_TRACKING_AREA_OPTIONS: u32 =
    NS_TRACKING_MOUSE_ENTERED_AND_EXITED | NS_TRACKING_ACTIVE_ALWAYS;

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

fn next_object_id() -> u64 {
    NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed)
}

/// 2D point mirroring AppKit `NSPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size mirroring AppKit `NSSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle mirroring AppKit `NSRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Constructs a rectangle equivalent to `NSMakeRect(x, y, width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }

    pub const fn zero() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0)
    }

    /// Mirrors AppKit `NSPointInRect` / `-[NSView mouse:inRect:]` hit-testing.
    ///
    /// Returns `true` when the rectangle has positive area and `point` lies in
    /// `[origin.x, origin.x + size.width) x [origin.y, origin.y + size.height)`.
    pub fn contains_point(&self, point: NsPoint) -> bool {
        if self.size.width <= 0.0 || self.size.height <= 0.0 {
            return false;
        }
        if !point.x.is_finite() || !point.y.is_finite() {
            return false;
        }
        point.x >= self.origin.x
            && point.x < self.origin.x + self.size.width
            && point.y >= self.origin.y
            && point.y < self.origin.y + self.size.height
    }
}

/// Minimal representation of AppKit's `NSEvent` for mouse enter/exit dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsEvent {
    pub location_in_window: NsPoint,
    pub timestamp_secs: f64,
}

impl NsEvent {
    pub const fn new(location_in_window: NsPoint, timestamp_secs: f64) -> Self {
        Self {
            location_in_window,
            timestamp_secs,
        }
    }
}

/// Pure-Rust representation of AppKit's `NSTrackingArea`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsTrackingArea {
    pub id: u64,
    pub rect: NsRect,
    pub options: u32,
    pub owner_id: u64,
    pub user_info: Option<VlcMeta>,
}

impl NsTrackingArea {
    /// Mirrors `-[NSTrackingArea initWithRect:options:owner:userInfo:]`.
    pub fn new(rect: NsRect, options: u32, owner_id: u64, user_info: Option<VlcMeta>) -> Self {
        Self {
            id: next_object_id(),
            rect,
            options,
            owner_id,
            user_info,
        }
    }
}

/// Recorded details of an animation context run during `performTransition`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionAnimationRecord {
    pub requested_duration_secs: f64,
    pub effective_duration_secs: f64,
    pub effective_duration_tick: VlcTick,
    pub reduce_motion: bool,
    pub start_mouse_in: bool,
}

/// Deferred completion payload matching `performTransition`'s `completionHandler` block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingTransitionCompletion {
    start_mouse_in: bool,
    hide_vth: bool,
    hide_vts: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct TrackedViewState {
    id: u64,
    name: String,
    hidden: bool,
    alpha_value: f64,
}

/// Shared handle representing an AppKit `NSView *` target managed by [`VlcTrackingView`].
///
/// Cloning the handle shares the underlying view state, matching Objective-C object references
/// stored inside `viewsToHide` and `viewsToShow`.
#[derive(Clone)]
pub struct VlcTrackedView {
    inner: Arc<Mutex<TrackedViewState>>,
}

impl Default for VlcTrackedView {
    fn default() -> Self {
        Self::new("NSView")
    }
}

impl fmt::Debug for VlcTrackedView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("VlcTrackedView")
            .field("id", &state.id)
            .field("name", &state.name)
            .field("hidden", &state.hidden)
            .field("alpha_value", &state.alpha_value)
            .finish()
    }
}

impl PartialEq for VlcTrackedView {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl VlcTrackedView {
    /// Creates a new visible `NSView` model with `alpha_value = 1.0`.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(TrackedViewState {
                id: next_object_id(),
                name: name.into(),
                hidden: false,
                alpha_value: 1.0,
            })),
        }
    }

    pub fn id(&self) -> u64 {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).id
    }

    pub fn name(&self) -> String {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .name
            .clone()
    }

    pub fn is_hidden(&self) -> bool {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).hidden
    }

    pub fn set_hidden(&self, hidden: bool) {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).hidden = hidden;
    }

    pub fn alpha_value(&self) -> f64 {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .alpha_value
    }

    pub fn set_alpha_value(&self, alpha: f64) {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .alpha_value = alpha;
    }
}

/// Callback type mirroring `typedef void(^EnterExitBlock)(void);` in `VLCTrackingView.h`.
pub type EnterExitBlock = Arc<Mutex<Box<dyn FnMut() + Send>>>;

/// Wraps a closure into an [`EnterExitBlock`].
pub fn enter_exit_block<F>(callback: F) -> EnterExitBlock
where
    F: FnMut() + Send + 'static,
{
    Arc::new(Mutex::new(Box::new(callback)))
}

/// Pure-Rust state machine porting `VLCTrackingView : NSView`.
pub struct VlcTrackingView {
    id: u64,
    frame: NsRect,
    bounds: NsRect,
    tracking_area: Option<NsTrackingArea>,
    tracking_areas: Vec<NsTrackingArea>,
    mouse_in: bool,
    window_mouse_location: NsPoint,
    reduce_motion: bool,
    defer_animation_completion: bool,
    pending_completions: Vec<PendingTransitionCompletion>,
    last_animation: Option<TransitionAnimationRecord>,
    /// Mirrors `@property (readwrite) BOOL enabled;`
    pub enabled: bool,
    /// Mirrors `@property (readwrite) BOOL animatesTransition;`
    pub animates_transition: bool,
    /// Views hidden when the mouse is outside (`@property viewsToHide`).
    pub views_to_hide: Vec<VlcTrackedView>,
    /// Views shown when the mouse is outside (`@property viewsToShow`).
    pub views_to_show: Vec<VlcTrackedView>,
    /// Optional callback invoked on `handleMouseEnter` (`@property mouseEnteredBlock`).
    pub mouse_entered_block: Option<EnterExitBlock>,
    /// Optional callback invoked on `handleMouseExit` (`@property mouseExitedBlock`).
    pub mouse_exited_block: Option<EnterExitBlock>,
}

impl fmt::Debug for VlcTrackingView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcTrackingView")
            .field("id", &self.id)
            .field("frame", &self.frame)
            .field("bounds", &self.bounds)
            .field("mouse_in", &self.mouse_in)
            .field("enabled", &self.enabled)
            .field("animates_transition", &self.animates_transition)
            .field("tracking_areas_count", &self.tracking_areas.len())
            .field("views_to_hide_count", &self.views_to_hide.len())
            .field("views_to_show_count", &self.views_to_show.len())
            .field("has_mouse_entered_block", &self.mouse_entered_block.is_some())
            .field("has_mouse_exited_block", &self.mouse_exited_block.is_some())
            .finish()
    }
}

impl Default for VlcTrackingView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcTrackingView {
    /// Mirrors `-[VLCTrackingView init]`.
    pub fn new() -> Self {
        Self::with_frame(NsRect::zero())
    }

    /// Mirrors `-[VLCTrackingView initWithFrame:]`.
    pub fn with_frame(frame: NsRect) -> Self {
        let mut view = Self {
            id: next_object_id(),
            frame,
            bounds: NsRect::new(0.0, 0.0, frame.size.width, frame.size.height),
            tracking_area: None,
            tracking_areas: Vec::new(),
            mouse_in: false,
            window_mouse_location: NsPoint::default(),
            reduce_motion: false,
            defer_animation_completion: false,
            pending_completions: Vec::new(),
            last_animation: None,
            enabled: false,
            animates_transition: false,
            views_to_hide: Vec::new(),
            views_to_show: Vec::new(),
            mouse_entered_block: None,
            mouse_exited_block: None,
        };
        view.setup_properties();
        view
    }

    /// Mirrors `-[VLCTrackingView initWithCoder:]`.
    pub fn with_coder() -> Self {
        Self::new()
    }

    /// Mirrors `-[VLCTrackingView setupProperties]`.
    pub fn setup_properties(&mut self) {
        self.mouse_in = false;
        self.animates_transition = true;
        self.enabled = true;
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn frame(&self) -> NsRect {
        self.frame
    }

    pub fn set_frame(&mut self, frame: NsRect) {
        self.frame = frame;
        self.bounds.size = frame.size;
    }

    pub fn bounds(&self) -> NsRect {
        self.bounds
    }

    pub fn set_bounds(&mut self, bounds: NsRect) {
        self.bounds = bounds;
    }

    pub fn is_mouse_in(&self) -> bool {
        self.mouse_in
    }

    pub fn tracking_area(&self) -> Option<&NsTrackingArea> {
        self.tracking_area.as_ref()
    }

    pub fn tracking_areas(&self) -> &[NsTrackingArea] {
        &self.tracking_areas
    }

    /// Sets the simulated window-space pointer location (`self.window.mouseLocationOutsideOfEventStream`).
    pub fn set_window_mouse_location(&mut self, point: NsPoint) {
        self.window_mouse_location = point;
    }

    pub fn window_mouse_location(&self) -> NsPoint {
        self.window_mouse_location
    }

    /// Controls whether `NSAnimationContext` reduces motion (clamping duration to `0.0`).
    pub fn set_reduce_motion(&mut self, reduce_motion: bool) {
        self.reduce_motion = reduce_motion;
    }

    pub fn reduce_motion(&self) -> bool {
        self.reduce_motion
    }

    /// When `true`, animated transition completion handlers are queued until
    /// [`Self::flush_pending_completions`] is called, allowing callers to observe
    /// intermediate alpha/visibility states and the `startMouseIn != _mouseIn` guard.
    pub fn set_defer_animation_completion(&mut self, defer: bool) {
        self.defer_animation_completion = defer;
    }

    pub fn pending_completion_count(&self) -> usize {
        self.pending_completions.len()
    }

    pub fn last_animation(&self) -> Option<TransitionAnimationRecord> {
        self.last_animation
    }

    /// Mirrors `-[VLCTrackingView setViewToHide:]`.
    pub fn set_view_to_hide(&mut self, view: Option<VlcTrackedView>) {
        self.views_to_hide = view.into_iter().collect();
    }

    /// Mirrors `-[VLCTrackingView setViewToShow:]`.
    pub fn set_view_to_show(&mut self, view: Option<VlcTrackedView>) {
        self.views_to_show = view.into_iter().collect();
    }

    /// Convenience setter for `@property mouseEnteredBlock`.
    pub fn set_mouse_entered_block<F>(&mut self, callback: F)
    where
        F: FnMut() + Send + 'static,
    {
        self.mouse_entered_block = Some(enter_exit_block(callback));
    }

    /// Convenience setter for `@property mouseExitedBlock`.
    pub fn set_mouse_exited_block<F>(&mut self, callback: F)
    where
        F: FnMut() + Send + 'static,
    {
        self.mouse_exited_block = Some(enter_exit_block(callback));
    }

    /// Mirrors `-[VLCTrackingView performTransition]`.
    pub fn perform_transition(&mut self) {
        if self.animates_transition {
            let hide_vth = !self.mouse_in;
            let hide_vts = self.mouse_in;
            let start_mouse_in = self.mouse_in;

            for view in &self.views_to_hide {
                view.set_hidden(false);
            }
            for view in &self.views_to_show {
                view.set_hidden(false);
            }

            let effective_duration = if self.reduce_motion {
                0.0
            } else {
                TRANSITION_ANIMATION_DURATION
            };
            let effective_tick = if effective_duration.is_finite() && effective_duration >= 0.0 {
                (effective_duration * CLOCK_FREQ as f64).round() as VlcTick
            } else {
                VLC_TICK_INVALID
            };
            self.last_animation = Some(TransitionAnimationRecord {
                requested_duration_secs: TRANSITION_ANIMATION_DURATION,
                effective_duration_secs: effective_duration,
                effective_duration_tick: effective_tick,
                reduce_motion: self.reduce_motion,
                start_mouse_in,
            });

            let target_vth_alpha = if hide_vth { 0.0 } else { 1.0 };
            let target_vts_alpha = if hide_vts { 0.0 } else { 1.0 };

            for view in &self.views_to_hide {
                view.set_alpha_value(target_vth_alpha);
            }
            for view in &self.views_to_show {
                view.set_alpha_value(target_vts_alpha);
            }

            let completion = PendingTransitionCompletion {
                start_mouse_in,
                hide_vth,
                hide_vts,
            };
            if self.defer_animation_completion {
                self.pending_completions.push(completion);
            } else {
                self.apply_transition_completion(completion);
            }
        } else {
            for view in &self.views_to_hide {
                view.set_hidden(!self.mouse_in);
            }
            for view in &self.views_to_show {
                view.set_hidden(self.mouse_in);
            }
        }
    }

    /// Executes all queued animation completion handlers in FIFO order.
    ///
    /// Mirrors the `if (!strongSelf || startMouseIn != strongSelf->_mouseIn) { return; }`
    /// cancellation check in `performTransition` when mouse state changes mid-animation.
    pub fn flush_pending_completions(&mut self) {
        let completions = std::mem::take(&mut self.pending_completions);
        for completion in completions {
            self.apply_transition_completion(completion);
        }
    }

    fn apply_transition_completion(&self, completion: PendingTransitionCompletion) {
        if completion.start_mouse_in != self.mouse_in {
            return;
        }
        for view in &self.views_to_hide {
            view.set_hidden(completion.hide_vth);
        }
        for view in &self.views_to_show {
            view.set_hidden(completion.hide_vts);
        }
    }

    /// Mirrors `-[VLCTrackingView handleMouseEnter]`.
    pub fn handle_mouse_enter(&mut self) {
        if !self.enabled {
            return;
        }

        self.mouse_in = true;
        self.perform_transition();
        if let Some(block) = self.mouse_entered_block.clone() {
            let mut cb = block.lock().unwrap_or_else(|e| e.into_inner());
            cb();
        }
    }

    /// Mirrors `-[VLCTrackingView handleMouseExit]`.
    pub fn handle_mouse_exit(&mut self) {
        if !self.enabled {
            return;
        }

        self.mouse_in = false;
        self.perform_transition();
        if let Some(block) = self.mouse_exited_block.clone() {
            let mut cb = block.lock().unwrap_or_else(|e| e.into_inner());
            cb();
        }
    }

    /// Mirrors `-[VLCTrackingView mouseEntered:]`.
    pub fn mouse_entered(&mut self, _event: &NsEvent) {
        self.handle_mouse_enter();
    }

    /// Mirrors `-[VLCTrackingView mouseExited:]`.
    pub fn mouse_exited(&mut self, _event: &NsEvent) {
        self.handle_mouse_exit();
    }

    /// Converts a window-space point into this view's local bounds coordinates,
    /// mirroring `[self convertPoint:windowPoint fromView:nil]`.
    pub fn convert_point_from_window(&self, window_point: NsPoint) -> NsPoint {
        NsPoint::new(
            window_point.x - self.frame.origin.x + self.bounds.origin.x,
            window_point.y - self.frame.origin.y + self.bounds.origin.y,
        )
    }

    /// Mirrors `-[NSView mouse:inRect:]`.
    pub fn mouse_in_rect(&self, point: NsPoint, rect: NsRect) -> bool {
        rect.contains_point(point)
    }

    /// Mirrors `-[VLCTrackingView updateTrackingAreas]` using the currently stored
    /// `window_mouse_location`.
    pub fn update_tracking_areas(&mut self) {
        self.update_tracking_areas_with_window_point(self.window_mouse_location);
    }

    /// Mirrors `-[VLCTrackingView updateTrackingAreas]` with an explicit window cursor location.
    pub fn update_tracking_areas_with_window_point(&mut self, window_mouse_location: NsPoint) {
        self.window_mouse_location = window_mouse_location;

        if let Some(old_area) = self.tracking_area.take() {
            self.tracking_areas.retain(|area| area.id != old_area.id);
        }

        let new_area = NsTrackingArea::new(
            self.bounds,
            DEFAULT_TRACKING_AREA_OPTIONS,
            self.id,
            None,
        );
        self.tracking_areas.push(new_area.clone());
        self.tracking_area = Some(new_area);

        let local_point = self.convert_point_from_window(window_mouse_location);
        let mouse_inside_view = self.mouse_in_rect(local_point, self.bounds);
        if mouse_inside_view && !self.mouse_in {
            self.handle_mouse_enter();
        } else if !mouse_inside_view && self.mouse_in {
            self.handle_mouse_exit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn default_properties_and_single_view_setters() {
        let mut view = VlcTrackingView::with_frame(NsRect::new(10.0, 20.0, 200.0, 100.0));
        assert!(!view.is_mouse_in());
        assert!(view.animates_transition);
        assert!(view.enabled);
        assert_eq!(view.bounds(), NsRect::new(0.0, 0.0, 200.0, 100.0));

        let hide_target = VlcTrackedView::new("controls");
        let show_target = VlcTrackedView::new("placeholder");
        view.set_view_to_hide(Some(hide_target.clone()));
        view.set_view_to_show(Some(show_target.clone()));
        assert_eq!(view.views_to_hide, vec![hide_target]);
        assert_eq!(view.views_to_show, vec![show_target]);

        view.set_view_to_hide(None);
        view.set_view_to_show(None);
        assert!(view.views_to_hide.is_empty());
        assert!(view.views_to_show.is_empty());
    }

    #[test]
    fn mouse_enter_exit_callbacks_and_non_animated_transition() {
        let mut view = VlcTrackingView::new();
        view.animates_transition = false;

        let hide_target = VlcTrackedView::new("overlay");
        let show_target = VlcTrackedView::new("idle");
        view.set_view_to_hide(Some(hide_target.clone()));
        view.set_view_to_show(Some(show_target.clone()));

        let enters = Arc::new(AtomicUsize::new(0));
        let exits = Arc::new(AtomicUsize::new(0));
        let enters_c = Arc::clone(&enters);
        let exits_c = Arc::clone(&exits);
        view.set_mouse_entered_block(move || {
            enters_c.fetch_add(1, Ordering::SeqCst);
        });
        view.set_mouse_exited_block(move || {
            exits_c.fetch_add(1, Ordering::SeqCst);
        });

        let ev = NsEvent::default();
        view.mouse_entered(&ev);
        assert!(view.is_mouse_in());
        assert!(!hide_target.is_hidden());
        assert!(show_target.is_hidden());
        assert_eq!(enters.load(Ordering::SeqCst), 1);

        view.mouse_exited(&ev);
        assert!(!view.is_mouse_in());
        assert!(hide_target.is_hidden());
        assert!(!show_target.is_hidden());
        assert_eq!(exits.load(Ordering::SeqCst), 1);

        // When disabled, enter/exit events must be ignored.
        view.enabled = false;
        view.mouse_entered(&ev);
        assert!(!view.is_mouse_in());
        assert_eq!(enters.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn animated_transition_defers_hide_and_ignores_stale_completion() {
        let mut view = VlcTrackingView::new();
        view.set_defer_animation_completion(true);

        let hide_target = VlcTrackedView::new("hud");
        let show_target = VlcTrackedView::new("poster");
        view.set_view_to_hide(Some(hide_target.clone()));
        view.set_view_to_show(Some(show_target.clone()));

        let ev = NsEvent::default();
        view.mouse_entered(&ev);
        // Both remain unhidden while fading, alphas updated to target.
        assert!(!hide_target.is_hidden());
        assert!(!show_target.is_hidden());
        assert_eq!(hide_target.alpha_value(), 1.0);
        assert_eq!(show_target.alpha_value(), 0.0);
        let anim = view.last_animation().expect("animation record");
        assert_eq!(anim.effective_duration_secs, TRANSITION_ANIMATION_DURATION);
        assert_eq!(anim.effective_duration_tick, vlc_tick_from_ms(300));

        // Exit before first completion runs; first completion becomes stale and must be ignored.
        view.mouse_exited(&ev);
        assert_eq!(view.pending_completion_count(), 2);
        view.flush_pending_completions();

        assert!(!view.is_mouse_in());
        assert!(hide_target.is_hidden());
        assert!(!show_target.is_hidden());
        assert_eq!(hide_target.alpha_value(), 0.0);
        assert_eq!(show_target.alpha_value(), 1.0);
    }

    #[test]
    fn update_tracking_areas_replaces_area_and_syncs_scroll_cursor_state() {
        let mut view = VlcTrackingView::with_frame(NsRect::new(50.0, 50.0, 100.0, 40.0));

        // Cursor is inside frame -> updates tracking area and triggers mouse enter.
        view.update_tracking_areas_with_window_point(NsPoint::new(75.0, 60.0));
        assert!(view.is_mouse_in());
        assert_eq!(view.tracking_areas().len(), 1);
        let first_id = view.tracking_area().unwrap().id;
        assert_eq!(
            view.tracking_area().unwrap().options,
            DEFAULT_TRACKING_AREA_OPTIONS
        );

        // Simulate view scrolling away while cursor stays at (75, 60) -> now outside frame.
        view.set_frame(NsRect::new(200.0, 200.0, 100.0, 40.0));
        view.update_tracking_areas_with_window_point(NsPoint::new(75.0, 60.0));
        assert!(!view.is_mouse_in());
        assert_eq!(view.tracking_areas().len(), 1);
        assert_ne!(view.tracking_area().unwrap().id, first_id);
    }
}
