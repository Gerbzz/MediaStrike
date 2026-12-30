//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCLinearProgressIndicator.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCLinearProgressIndicator.h`
//! - Copyright (C) 2013, 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later

#![allow(dead_code)]

use crate::prelude::*;

/// Minimum normalized progress value (`0.0`).
pub const MIN_PROGRESS: f64 = 0.0;

/// Maximum normalized progress value (`1.0`).
pub const MAX_PROGRESS: f64 = 1.0;

/// Pure-Rust representation of macOS `CGFloat` (`f64` on 64-bit targets).
pub type CgFloat = f64;

/// Pure-Rust rectangle corresponding to AppKit `NSRect` / CoreGraphics `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LinearRect {
    pub x: CgFloat,
    pub y: CgFloat,
    pub width: CgFloat,
    pub height: CgFloat,
}

impl LinearRect {
    /// Creates a new rectangle with explicit origin and size.
    pub const fn new(x: CgFloat, y: CgFloat, width: CgFloat, height: CgFloat) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Creates a zero-sized rectangle at the origin.
    pub const fn zero() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0)
    }
}

/// Pure-Rust model of `VLCLinearProgressIndicator` (`NSView` subclass).
///
/// Mirrors the public Objective-C interface declaring `@property (nonatomic) CGFloat progress`
/// and tracks the view's bounding frame alongside the filled foreground bar geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLinearProgressIndicator {
    frame: LinearRect,
    foreground_frame: LinearRect,
    progress: CgFloat,
}

/// Idiomatic Rust case alias for [`VLCLinearProgressIndicator`].
pub type VlcLinearProgressIndicator = VLCLinearProgressIndicator;

impl Default for VLCLinearProgressIndicator {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLinearProgressIndicator {
    /// Creates a new indicator with a zero frame and `0.0` progress.
    pub const fn new() -> Self {
        Self::with_frame(LinearRect::zero())
    }

    /// Initializes the indicator with `frame` (mirrors `-initWithFrame:`).
    pub const fn with_frame(frame: LinearRect) -> Self {
        let foreground_frame = LinearRect::new(frame.x, frame.y, 0.0, frame.height);
        Self {
            frame,
            foreground_frame,
            progress: MIN_PROGRESS,
        }
    }

    /// Returns the current normalized progress in `[0.0, 1.0]`.
    pub const fn progress(&self) -> CgFloat {
        self.progress
    }

    /// Sets the normalized progress and updates the foreground indicator width.
    ///
    /// Values greater than `1.0` are clamped to `1.0` (matching upstream `setProgress:`),
    /// negative values are clamped to `0.0`, and `NaN` resets progress to `0.0`.
    pub fn set_progress(&mut self, progress: CgFloat) {
        let clamped = if progress.is_nan() {
            MIN_PROGRESS
        } else {
            progress.clamp(MIN_PROGRESS, MAX_PROGRESS)
        };
        self.progress = clamped;
        self.sync_foreground_frame();
    }

    /// Validates and sets the normalized progress in `[0.0, 1.0]`.
    ///
    /// Returns [`VlcError::InvalidArg`] if `progress` is non-finite or outside `[0.0, 1.0]`.
    pub fn try_set_progress(&mut self, progress: CgFloat) -> VlcResult<CgFloat> {
        if !progress.is_finite() || !(MIN_PROGRESS..=MAX_PROGRESS).contains(&progress) {
            return Err(VlcError::InvalidArg(format!(
                "progress {progress} must be finite and within [{MIN_PROGRESS}, {MAX_PROGRESS}]"
            )));
        }
        self.progress = progress;
        self.sync_foreground_frame();
        Ok(self.progress)
    }

    /// Returns the view's outer frame rectangle.
    pub const fn frame(&self) -> LinearRect {
        self.frame
    }

    /// Updates the view's outer frame and rescales the foreground fill width.
    pub fn set_frame(&mut self, frame: LinearRect) {
        self.frame = frame;
        self.sync_foreground_frame();
    }

    /// Returns the computed foreground fill rectangle (`width = frame.width * progress`).
    pub const fn foreground_frame(&self) -> LinearRect {
        self.foreground_frame
    }

    /// Resets progress to `0.0` and collapses the foreground width.
    pub fn reset(&mut self) {
        self.progress = MIN_PROGRESS;
        self.sync_foreground_frame();
    }

    fn sync_foreground_frame(&mut self) {
        let non_negative_width = if self.frame.width.is_finite() && self.frame.width > 0.0 {
            self.frame.width
        } else {
            0.0
        };
        self.foreground_frame = LinearRect::new(
            self.frame.x,
            self.frame.y,
            non_negative_width * self.progress,
            self.frame.height,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_with_frame_initialize_zero_progress() {
        let default_view = VLCLinearProgressIndicator::new();
        assert_eq!(default_view.progress(), 0.0);
        assert_eq!(default_view.frame(), LinearRect::zero());
        assert_eq!(default_view.foreground_frame(), LinearRect::zero());

        let framed = VLCLinearProgressIndicator::with_frame(LinearRect::new(10.0, 20.0, 200.0, 4.0));
        assert_eq!(framed.progress(), 0.0);
        assert_eq!(
            framed.foreground_frame(),
            LinearRect::new(10.0, 20.0, 0.0, 4.0)
        );
    }

    #[test]
    fn set_progress_scales_foreground_width_and_clamps() {
        let mut indicator =
            VLCLinearProgressIndicator::with_frame(LinearRect::new(0.0, 0.0, 120.0, 6.0));

        indicator.set_progress(0.25);
        assert!((indicator.progress() - 0.25).abs() < 1e-12);
        assert!((indicator.foreground_frame().width - 30.0).abs() < 1e-12);

        indicator.set_progress(1.75);
        assert_eq!(indicator.progress(), MAX_PROGRESS);
        assert!((indicator.foreground_frame().width - 120.0).abs() < 1e-12);

        indicator.set_progress(-0.5);
        assert_eq!(indicator.progress(), MIN_PROGRESS);
        assert_eq!(indicator.foreground_frame().width, 0.0);

        indicator.set_progress(f64::NAN);
        assert_eq!(indicator.progress(), MIN_PROGRESS);
        assert_eq!(indicator.foreground_frame().width, 0.0);
    }

    #[test]
    fn set_frame_preserves_proportional_fill() {
        let mut indicator =
            VLCLinearProgressIndicator::with_frame(LinearRect::new(0.0, 0.0, 100.0, 2.0));
        indicator.set_progress(0.5);
        assert!((indicator.foreground_frame().width - 50.0).abs() < 1e-12);

        indicator.set_frame(LinearRect::new(4.0, 8.0, 300.0, 5.0));
        assert_eq!(
            indicator.foreground_frame(),
            LinearRect::new(4.0, 8.0, 150.0, 5.0)
        );

        indicator.reset();
        assert_eq!(indicator.progress(), 0.0);
        assert_eq!(indicator.foreground_frame().width, 0.0);
    }

    #[test]
    fn try_set_progress_rejects_invalid_values() {
        let mut indicator =
            VLCLinearProgressIndicator::with_frame(LinearRect::new(0.0, 0.0, 80.0, 4.0));
        assert_eq!(indicator.try_set_progress(0.75), Ok(0.75));
        assert!(matches!(
            indicator.try_set_progress(1.1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            indicator.try_set_progress(-0.1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            indicator.try_set_progress(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(indicator.progress(), 0.75);
    }
}
