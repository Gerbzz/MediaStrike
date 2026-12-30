//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSAnimationContext+VLCAdditions.h`.
//!
//! Original header:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Joseane Silva
//! - License: GPL-2.0-or-later (compatible with VLC-Rust LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Declares the pure-Rust equivalent of the macOS `NSAnimationContext (VLCAdditions)`
//! Objective-C category interface, providing animation execution helpers that respect
//! system reduced-motion accessibility preferences with optional explicit duration and
//! completion callbacks.

use crate::prelude::*;

/// Duration in seconds matching Cocoa's `NSTimeInterval`.
pub type NsTimeInterval = f64;

/// Default AppKit `NSAnimationContext` duration in seconds when no override is supplied.
pub const DEFAULT_ANIMATION_DURATION: NsTimeInterval = 0.25;

/// Effective animation duration in seconds when reduced motion is enabled.
pub const REDUCED_MOTION_DURATION: NsTimeInterval = 0.0;

/// Accessibility preferences governing macOS animation behavior.
///
/// Mirrors `NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AnimationPreferences {
    /// Whether the user has enabled "Reduce motion" in system accessibility settings.
    pub reduce_motion: bool,
}

impl AnimationPreferences {
    /// Creates a new `AnimationPreferences` configuration.
    pub const fn new(reduce_motion: bool) -> Self {
        Self { reduce_motion }
    }

    /// Resolves the effective animation duration for an optional requested duration.
    ///
    /// When `requested` is `Some(duration)` and `reduce_motion` is enabled, this yields
    /// `Some(REDUCED_MOTION_DURATION)` (`0.0`). When `requested` is `None`, `None` is
    /// returned so the context retains its existing duration unless mutated by `changes`.
    pub const fn effective_duration(
        &self,
        requested: Option<NsTimeInterval>,
    ) -> Option<NsTimeInterval> {
        match requested {
            Some(_) if self.reduce_motion => Some(REDUCED_MOTION_DURATION),
            Some(duration) => Some(duration),
            None => None,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSAnimationContext` passed to animation change blocks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NsAnimationContext {
    /// Animation duration in seconds (`context.duration`).
    pub duration: NsTimeInterval,
    /// Whether implicit property animations are enabled (`context.allowsImplicitAnimation`).
    pub allows_implicit_animation: bool,
    /// Snapshot of whether reduced-motion preferences were active for this run.
    pub reduce_motion: bool,
}

impl Default for NsAnimationContext {
    fn default() -> Self {
        Self {
            duration: DEFAULT_ANIMATION_DURATION,
            allows_implicit_animation: true,
            reduce_motion: false,
        }
    }
}

impl NsAnimationContext {
    /// Creates a new animation context with default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an animation context initialized with an explicit duration in seconds.
    pub fn with_duration(duration: NsTimeInterval) -> Self {
        Self {
            duration,
            ..Self::default()
        }
    }

    /// Validates and sets `duration`, rejecting `NaN`, infinite, or negative intervals.
    pub fn try_set_duration(&mut self, duration: NsTimeInterval) -> VlcResult<()> {
        if !duration.is_finite() || duration < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "animation duration must be finite and non-negative, got {duration}"
            )));
        }
        self.duration = duration;
        Ok(())
    }

    /// Converts the context's duration in seconds into a microsecond-precision [`VlcTick`].
    pub fn duration_ticks(&self) -> VlcResult<VlcTick> {
        if !self.duration.is_finite() || self.duration < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "cannot convert invalid animation duration {0} to VlcTick",
                self.duration
            )));
        }
        let scaled = self.duration * (CLOCK_FREQ as f64);
        if scaled >= i64::MAX as f64 {
            return Ok(i64::MAX);
        }
        Ok(scaled.round() as VlcTick)
    }
}

/// Rust interface corresponding to `@interface NSAnimationContext (VLCAdditions)`.
pub trait NsAnimationContextVlcAdditions {
    /// Runs an animation group respecting accessibility preferences with an explicit duration.
    ///
    /// Corresponds to:
    /// `+ (void)runAnimationRespectingPreferencesWithDuration:(NSTimeInterval)duration`
    /// `                                              changes:(void (^)(NSAnimationContext *))changes`
    /// `                                    completionHandler:(nullable void (^)())completionHandler;`
    fn run_animation_respecting_preferences_with_duration<F, C>(
        preferences: &AnimationPreferences,
        duration: NsTimeInterval,
        changes: F,
        completion_handler: Option<C>,
    ) -> NsAnimationContext
    where
        F: FnOnce(&mut NsAnimationContext),
        C: FnOnce();

    /// Runs an animation group respecting accessibility preferences without overriding duration.
    ///
    /// Corresponds to:
    /// `+ (void)runAnimationRespectingPreferencesWithChanges:(void (^)(NSAnimationContext *))changes`
    /// `                                   completionHandler:(nullable void (^)())completionHandler;`
    fn run_animation_respecting_preferences_with_changes<F, C>(
        preferences: &AnimationPreferences,
        changes: F,
        completion_handler: Option<C>,
    ) -> NsAnimationContext
    where
        F: FnOnce(&mut NsAnimationContext),
        C: FnOnce();
}

impl NsAnimationContextVlcAdditions for NsAnimationContext {
    fn run_animation_respecting_preferences_with_duration<F, C>(
        preferences: &AnimationPreferences,
        duration: NsTimeInterval,
        changes: F,
        completion_handler: Option<C>,
    ) -> NsAnimationContext
    where
        F: FnOnce(&mut NsAnimationContext),
        C: FnOnce(),
    {
        run_animation_respecting_preferences(
            preferences,
            Some(duration),
            changes,
            completion_handler,
        )
    }

    fn run_animation_respecting_preferences_with_changes<F, C>(
        preferences: &AnimationPreferences,
        changes: F,
        completion_handler: Option<C>,
    ) -> NsAnimationContext
    where
        F: FnOnce(&mut NsAnimationContext),
        C: FnOnce(),
    {
        run_animation_respecting_preferences(preferences, None, changes, completion_handler)
    }
}

/// Core helper backing both `NSAnimationContext (VLCAdditions)` entry points.
pub fn run_animation_respecting_preferences<F, C>(
    preferences: &AnimationPreferences,
    duration: Option<NsTimeInterval>,
    changes: F,
    completion_handler: Option<C>,
) -> NsAnimationContext
where
    F: FnOnce(&mut NsAnimationContext),
    C: FnOnce(),
{
    let mut context = NsAnimationContext {
        reduce_motion: preferences.reduce_motion,
        ..NsAnimationContext::default()
    };

    if let Some(effective) = preferences.effective_duration(duration) {
        context.duration = effective;
    }

    changes(&mut context);

    if let Some(completion) = completion_handler {
        completion();
    }

    context
}

/// Convenience wrapper for `runAnimationRespectingPreferencesWithDuration:changes:completionHandler:`.
pub fn run_animation_respecting_preferences_with_duration<F, C>(
    preferences: &AnimationPreferences,
    duration: NsTimeInterval,
    changes: F,
    completion_handler: Option<C>,
) -> NsAnimationContext
where
    F: FnOnce(&mut NsAnimationContext),
    C: FnOnce(),
{
    NsAnimationContext::run_animation_respecting_preferences_with_duration(
        preferences,
        duration,
        changes,
        completion_handler,
    )
}

/// Convenience wrapper for `runAnimationRespectingPreferencesWithChanges:completionHandler:`.
pub fn run_animation_respecting_preferences_with_changes<F, C>(
    preferences: &AnimationPreferences,
    changes: F,
    completion_handler: Option<C>,
) -> NsAnimationContext
where
    F: FnOnce(&mut NsAnimationContext),
    C: FnOnce(),
{
    NsAnimationContext::run_animation_respecting_preferences_with_changes(
        preferences,
        changes,
        completion_handler,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_duration_respects_reduce_motion_preference() {
        let normal_prefs = AnimationPreferences::new(false);
        let reduced_prefs = AnimationPreferences::new(true);

        let mut completion_count = 0usize;
        let normal_ctx = NsAnimationContext::run_animation_respecting_preferences_with_duration(
            &normal_prefs,
            0.35,
            |ctx| {
                assert_eq!(ctx.duration, 0.35);
                assert!(!ctx.reduce_motion);
            },
            Some(|| {
                completion_count += 1;
            }),
        );
        assert_eq!(normal_ctx.duration, 0.35);
        assert_eq!(normal_ctx.duration_ticks(), Ok(350_000));
        assert_eq!(completion_count, 1);

        let reduced_ctx = run_animation_respecting_preferences_with_duration(
            &reduced_prefs,
            0.35,
            |ctx| {
                assert_eq!(ctx.duration, REDUCED_MOTION_DURATION);
                assert!(ctx.reduce_motion);
            },
            None::<fn()>,
        );
        assert_eq!(reduced_ctx.duration, 0.0);
        assert_eq!(reduced_ctx.duration_ticks(), Ok(0));
    }

    #[test]
    fn changes_without_explicit_duration_preserves_default_and_allows_mutation() {
        let prefs = AnimationPreferences::new(true);
        let mut completed = false;

        let ctx = run_animation_respecting_preferences_with_changes(
            &prefs,
            |ctx| {
                assert_eq!(ctx.duration, DEFAULT_ANIMATION_DURATION);
                assert!(ctx.allows_implicit_animation);
                ctx.allows_implicit_animation = false;
            },
            Some(|| {
                completed = true;
            }),
        );

        assert!(completed);
        assert!(ctx.reduce_motion);
        assert!(!ctx.allows_implicit_animation);
        assert_eq!(ctx.duration, DEFAULT_ANIMATION_DURATION);
    }

    #[test]
    fn duration_validation_and_tick_conversion_handle_invalid_values() {
        let mut ctx = NsAnimationContext::new();
        assert!(ctx.try_set_duration(0.5).is_ok());
        assert_eq!(ctx.duration_ticks(), Ok(500_000));

        assert!(matches!(ctx.try_set_duration(-0.1), Err(VlcError::InvalidArg(_))));
        assert!(matches!(ctx.try_set_duration(f64::NAN), Err(VlcError::InvalidArg(_))));
        assert!(matches!(
            ctx.try_set_duration(f64::INFINITY),
            Err(VlcError::InvalidArg(_))
        ));

        let bad_ctx = NsAnimationContext::with_duration(-1.0);
        assert!(matches!(bad_ctx.duration_ticks(), Err(VlcError::InvalidArg(_))));
    }
}
