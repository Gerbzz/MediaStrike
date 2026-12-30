//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCBottomBarView.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCBottomBarView.h`
//! - Copyright (C) 2017 VLC authors and VideoLAN
//! - Author: Marvin Scholz
//! - License: GPL-2.0-or-later (compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Defines the interface contract for `VLCBottomBarView` (`NSView` subclass),
//! exposing the `drawBorder` (`draw_border`) property and view frame/layer state.

#[allow(unused_imports)]
use crate::prelude::*;

/// Minimal 2D rectangle matching Cocoa's `NSRect` geometry for view bounds.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BottomBarRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl BottomBarRect {
    /// Creates a new rectangle from origin `(x, y)` and dimensions `(width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` when the rectangle has positive non-NaN width and height.
    pub fn is_non_empty(&self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }
}

/// Pure-Rust representation of `@interface VLCBottomBarView : NSView`.
///
/// Mirrors the header interface (`@property (readwrite, assign) BOOL drawBorder`)
/// along with the underlying view frame and layer flags expected by macOS callers.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcBottomBarView {
    /// Mirrors `@property (readwrite, assign) BOOL drawBorder`.
    pub draw_border: bool,
    /// View frame rectangle (`NSView.frame`).
    pub frame: BottomBarRect,
    /// Layer-backed view flag (`NSView.wantsLayer`).
    pub wants_layer: bool,
    /// Redraw invalidation flag (`NSView.needsDisplay`).
    pub needs_display: bool,
    /// Layer clipping flag (`CALayer.masksToBounds`).
    pub masks_to_bounds: bool,
}

impl Default for VlcBottomBarView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcBottomBarView {
    /// Default value for `drawBorder` upon view initialization (`YES`).
    pub const DEFAULT_DRAW_BORDER: bool = true;

    /// Initializes a `VlcBottomBarView` with default frame and border enabled.
    pub const fn new() -> Self {
        Self {
            draw_border: Self::DEFAULT_DRAW_BORDER,
            frame: BottomBarRect::new(0.0, 0.0, 0.0, 0.0),
            wants_layer: true,
            needs_display: true,
            masks_to_bounds: true,
        }
    }

    /// Initializes a `VlcBottomBarView` with the specified frame rectangle (`initWithFrame:`).
    pub const fn with_frame(frame: BottomBarRect) -> Self {
        Self {
            draw_border: Self::DEFAULT_DRAW_BORDER,
            frame,
            wants_layer: true,
            needs_display: true,
            masks_to_bounds: true,
        }
    }

    /// Returns whether the bottom bar border should be drawn (`drawBorder`).
    pub const fn draw_border(&self) -> bool {
        self.draw_border
    }

    /// Updates `drawBorder` and marks the view as needing display when changed.
    pub fn set_draw_border(&mut self, draw_border: bool) {
        if self.draw_border != draw_border {
            self.draw_border = draw_border;
            self.needs_display = true;
        }
    }

    /// Updates the view frame (`setFrame:`) after validating finite dimensions.
    pub fn set_frame(&mut self, frame: BottomBarRect) -> VlcResult<()> {
        if !frame.x.is_finite()
            || !frame.y.is_finite()
            || !frame.width.is_finite()
            || !frame.height.is_finite()
            || frame.width < 0.0
            || frame.height < 0.0
        {
            return Err(VlcError::InvalidArg(
                "bottom bar frame must have finite coordinates and non-negative dimensions"
                    .to_string(),
            ));
        }
        self.frame = frame;
        self.needs_display = true;
        Ok(())
    }

    /// Returns `true` when the border should be rendered for the current state.
    pub fn should_stroke_border(&self) -> bool {
        self.draw_border && self.frame.is_non_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_initializes_with_draw_border_enabled() {
        let view = VlcBottomBarView::default();
        assert!(view.draw_border());
        assert!(view.wants_layer);
        assert!(view.needs_display);
        assert!(view.masks_to_bounds);
        assert_eq!(view.frame, BottomBarRect::new(0.0, 0.0, 0.0, 0.0));
        assert!(!view.should_stroke_border());
    }

    #[test]
    fn set_draw_border_toggles_state_and_marks_dirty() {
        let mut view = VlcBottomBarView::with_frame(BottomBarRect::new(0.0, 0.0, 640.0, 48.0));
        view.needs_display = false;

        view.set_draw_border(true);
        assert!(!view.needs_display);

        view.set_draw_border(false);
        assert!(!view.draw_border());
        assert!(view.needs_display);
        assert!(!view.should_stroke_border());

        view.needs_display = false;
        view.set_draw_border(true);
        assert!(view.needs_display);
        assert!(view.should_stroke_border());
    }

    #[test]
    fn set_frame_validates_dimensions() {
        let mut view = VlcBottomBarView::new();
        assert!(view
            .set_frame(BottomBarRect::new(10.0, 20.0, 320.0, 36.0))
            .is_ok());
        assert!(view.should_stroke_border());

        let err = view.set_frame(BottomBarRect::new(0.0, 0.0, -5.0, 20.0));
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));

        let nan_err = view.set_frame(BottomBarRect::new(0.0, 0.0, f64::NAN, 20.0));
        assert!(matches!(nan_err, Err(VlcError::InvalidArg(_))));
    }
}
