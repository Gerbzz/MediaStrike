//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSAnimationContext+VLCAdditions.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/extensions/NSAnimationContext+VLCAdditions.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Joseane Silva
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).
//!
//! Provides macOS `NSAnimationContext (VLCAdditions)` helpers that respect the system
//! `NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion` preference by
//! clamping explicitly requested animation durations to `0.0` when Reduce Motion is enabled.

#[allow(unused_imports)]
use crate::prelude::*;
use std::cell::Cell;

/// Default AppKit `NSAnimationContext` duration in seconds (`NSTimeInterval`).
pub const DEFAULT_ANIMATION_DURATION: f64 = 0.25;

/// Convenience constant for omitting a completion handler (`nullable void (^)(void)`).
pub const NO_COMPLETION: Option<fn()> = None;

thread_local! {
    /// Thread-local model of `NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion`.
    static ACCESSIBILITY_DISPLAY_SHOULD_REDUCE_MOTION: Cell<bool> = const { Cell::new(false) };
}

/// Returns the current thread's `accessibilityDisplayShouldReduceMotion` preference.
pub fn accessibility_display_should_reduce_motion() -> bool {
    ACCESSIBILITY_DISPLAY_SHOULD_REDUCE_MOTION.with(Cell::get)
}

/// Sets the current thread's `accessibilityDisplayShouldReduceMotion` preference.
pub fn set_accessibility_display_should_reduce_motion(reduce_motion: bool) {
    ACCESSIBILITY_DISPLAY_SHOULD_REDUCE_MOTION.with(|flag| flag.set(reduce_motion));
}

/// Pure-Rust representation of AppKit's `NSAnimationContext`.
#[derive(Debug, Clone, PartialEq)]
pub struct NSAnimationContext {
    /// Animation duration in seconds (`NSTimeInterval`).
    pub duration: f64,
    /// Mirrors `NSAnimationContext.allowsImplicitAnimation`.
    pub allows_implicit_animation: bool,
}

/// Idiomatic alias matching MediaStrike VLC naming conventions.
pub type VlcAnimationContext = NSAnimationContext;

impl Default for NSAnimationContext {
    fn default() -> Self {
        Self {
            duration: DEFAULT_ANIMATION_DURATION,
            allows_implicit_animation: true,
        }
    }
}

impl NSAnimationContext {
    /// Creates a new animation context with AppKit's default duration (`0.25` seconds).
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new animation context with an explicit duration in seconds.
    pub fn with_duration(duration: f64) -> Self {
        Self {
            duration,
            ..Self::default()
        }
    }

    /// Returns the context duration in seconds (`NSTimeInterval`).
    pub fn duration(&self) -> f64 {
        self.duration
    }

    /// Sets the context duration in seconds (`NSTimeInterval`).
    pub fn set_duration(&mut self, duration: f64) {
        self.duration = duration;
    }

    /// Converts the context duration in seconds to a microsecond `VlcTick`.
    pub fn duration_as_tick(&self) -> VlcTick {
        if !self.duration.is_finite() || self.duration < 0.0 {
            return VLC_TICK_INVALID;
        }
        (self.duration * CLOCK_FREQ as f64).round() as VlcTick
    }

    /// Mirrors `+[NSAnimationContext runAnimationGroup:completionHandler:]`.
    pub fn run_animation_group<F, C>(changes: F, completion_handler: Option<C>)
    where
        F: FnOnce(&mut Self),
        C: FnOnce(),
    {
        let mut context = Self::default();
        changes(&mut context);
        if let Some(completion) = completion_handler {
            completion();
        }
    }

    /// Mirrors `+[NSAnimationContext(VLCAdditions) runAnimationRespectingPreferences:changes:completionHandler:]`
    /// with an explicit `reduce_motion` flag.
    pub fn run_animation_respecting_preferences_with_reduce_motion<F, C>(
        duration: Option<f64>,
        reduce_motion: bool,
        changes: F,
        completion_handler: Option<C>,
    ) where
        F: FnOnce(&mut Self),
        C: FnOnce(),
    {
        Self::run_animation_group(
            |context| {
                if let Some(dur) = duration {
                    context.duration = if reduce_motion { 0.0 } else { dur };
                }
                changes(context);
            },
            completion_handler,
        );
    }

    /// Mirrors `+[NSAnimationContext(VLCAdditions) runAnimationRespectingPreferences:changes:completionHandler:]`.
    ///
    /// When `duration` is `Some(value)` and `accessibilityDisplayShouldReduceMotion` is enabled,
    /// the animation context duration is forced to `0.0`. When `duration` is `None`, the
    /// context retains its default duration prior to invoking `changes`.
    pub fn run_animation_respecting_preferences<F, C>(
        duration: Option<f64>,
        changes: F,
        completion_handler: Option<C>,
    ) where
        F: FnOnce(&mut Self),
        C: FnOnce(),
    {
        let reduce_motion = accessibility_display_should_reduce_motion();
        Self::run_animation_respecting_preferences_with_reduce_motion(
            duration,
            reduce_motion,
            changes,
            completion_handler,
        );
    }

    /// Mirrors `+[NSAnimationContext(VLCAdditions) runAnimationRespectingPreferencesWithDuration:changes:completionHandler:]`.
    pub fn run_animation_respecting_preferences_with_duration<F, C>(
        duration: f64,
        changes: F,
        completion_handler: Option<C>,
    ) where
        F: FnOnce(&mut Self),
        C: FnOnce(),
    {
        Self::run_animation_respecting_preferences(Some(duration), changes, completion_handler);
    }

    /// Mirrors `+[NSAnimationContext(VLCAdditions) runAnimationRespectingPreferencesWithChanges:completionHandler:]`.
    pub fn run_animation_respecting_preferences_with_changes<F, C>(
        changes: F,
        completion_handler: Option<C>,
    ) where
        F: FnOnce(&mut Self),
        C: FnOnce(),
    {
        Self::run_animation_respecting_preferences(None, changes, completion_handler);
    }
}

/// Extension trait mirroring Objective-C category `NSAnimationContext (VLCAdditions)`.
pub trait NSAnimationContextVlcAdditions {
    fn run_animation_respecting_preferences<F, C>(
        duration: Option<f64>,
        changes: F,
        completion_handler: Option<C>,
    ) where
        F: FnOnce(&mut Self),
        C: FnOnce();

    fn run_animation_respecting_preferences_with_duration<F, C>(
        duration: f64,
        changes: F,
        completion_handler: Option<C>,
    ) where
        F: FnOnce(&mut Self),
        C: FnOnce();

    fn run_animation_respecting_preferences_with_changes<F, C>(
        changes: F,
        completion_handler: Option<C>,
    ) where
        F: FnOnce(&mut Self),
        C: FnOnce();
}

impl NSAnimationContextVlcAdditions for NSAnimationContext {
    fn run_animation_respecting_preferences<F, C>(
        duration: Option<f64>,
        changes: F,
        completion_handler: Option<C>,
    ) where
        F: FnOnce(&mut Self),
        C: FnOnce(),
    {
        Self::run_animation_respecting_preferences(duration, changes, completion_handler);
    }

    fn run_animation_respecting_preferences_with_duration<F, C>(
        duration: f64,
        changes: F,
        completion_handler: Option<C>,
    ) where
        F: FnOnce(&mut Self),
        C: FnOnce(),
    {
        Self::run_animation_respecting_preferences_with_duration(
            duration,
            changes,
            completion_handler,
        );
    }

    fn run_animation_respecting_preferences_with_changes<F, C>(
        changes: F,
        completion_handler: Option<C>,
    ) where
        F: FnOnce(&mut Self),
        C: FnOnce(),
    {
        Self::run_animation_respecting_preferences_with_changes(changes, completion_handler);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_with_duration_uses_requested_duration_when_reduce_motion_disabled() {
        set_accessibility_display_should_reduce_motion(false);
        let mut observed_duration = -1.0;
        let mut observed_tick = VLC_TICK_INVALID;
        let mut completed = false;

        NSAnimationContext::run_animation_respecting_preferences_with_duration(
            0.5,
            |ctx| {
                observed_duration = ctx.duration();
                observed_tick = ctx.duration_as_tick();
            },
            Some(|| {
                completed = true;
            }),
        );

        assert_eq!(observed_duration, 0.5);
        assert_eq!(observed_tick, vlc_tick_from_ms(500));
        assert!(completed);
    }

    #[test]
    fn run_with_duration_clamps_to_zero_when_reduce_motion_enabled() {
        set_accessibility_display_should_reduce_motion(true);
        let mut observed_duration = -1.0;
        let mut observed_tick = -1;

        NSAnimationContext::run_animation_respecting_preferences_with_duration(
            0.75,
            |ctx| {
                observed_duration = ctx.duration();
                observed_tick = ctx.duration_as_tick();
            },
            NO_COMPLETION,
        );

        set_accessibility_display_should_reduce_motion(false);
        assert_eq!(observed_duration, 0.0);
        assert_eq!(observed_tick, 0);
    }

    #[test]
    fn run_with_changes_preserves_default_duration_regardless_of_reduce_motion() {
        for reduce_motion in [false, true] {
            set_accessibility_display_should_reduce_motion(reduce_motion);
            let mut observed_duration = -1.0;

            NSAnimationContext::run_animation_respecting_preferences_with_changes(
                |ctx| {
                    observed_duration = ctx.duration();
                },
                NO_COMPLETION,
            );

            assert_eq!(observed_duration, DEFAULT_ANIMATION_DURATION);
        }
        set_accessibility_display_should_reduce_motion(false);
    }

    #[test]
    fn execution_order_runs_changes_before_completion_handler() {
        use std::cell::RefCell;

        set_accessibility_display_should_reduce_motion(false);
        let events = RefCell::new(Vec::new());

        <NSAnimationContext as NSAnimationContextVlcAdditions>::run_animation_respecting_preferences_with_duration(
            0.2,
            |ctx| {
                assert_eq!(ctx.duration(), 0.2);
                events.borrow_mut().push("changes");
            },
            Some(|| {
                events.borrow_mut().push("completion");
            }),
        );

        assert_eq!(*events.borrow(), vec!["changes", "completion"]);
    }
}
