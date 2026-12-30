//! Pure-Rust port of `modules/gui/macosx/windows/video/VLCMainVideoViewOverlayView.h`
//! from `videolan/vlc`.
//!
//! Original header copyright (C) 2023 VLC authors and VideoLAN
//! Author: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Adds darkening gradients in the `VLCMainVideoView` to make controls more visible.
//! NOTE: Needs to occupy the entirety, and exactly, the area of the `VLCMainVideoView`.

#[allow(unused_imports)]
use crate::prelude::*;

/// Normalized RGBA color representation corresponding to Cocoa's `NSColor`
/// for `VLCMainVideoViewOverlayView::darkestGradientColor`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlayColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl OverlayColor {
    /// Creates a new `OverlayColor` from normalized `[0.0, 1.0]` RGBA components,
    /// clamping each channel into `[0.0, 1.0]`.
    pub fn from_rgba(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red: clamp_unit(red),
            green: clamp_unit(green),
            blue: clamp_unit(blue),
            alpha: clamp_unit(alpha),
        }
    }

    /// Validated constructor returning `VlcResult<Self>` when any channel is
    /// non-finite or outside `[0.0, 1.0]`.
    pub fn try_from_rgba(red: f64, green: f64, blue: f64, alpha: f64) -> VlcResult<Self> {
        for (name, val) in [
            ("red", red),
            ("green", green),
            ("blue", blue),
            ("alpha", alpha),
        ] {
            if !val.is_finite() || !(0.0..=1.0).contains(&val) {
                return Err(VlcError::InvalidArg(format!(
                    "color component '{name}' must be finite and in [0.0, 1.0], got {val}"
                )));
            }
        }
        Ok(Self {
            red,
            green,
            blue,
            alpha,
        })
    }

    /// Creates a grayscale black color with the specified alpha `[0.0, 1.0]`.
    pub fn black_with_alpha(alpha: f64) -> Self {
        Self::from_rgba(0.0, 0.0, 0.0, alpha)
    }

    /// Default darkening gradient color (opaque black with standard overlay alpha).
    pub const DEFAULT_DARKEST_GRADIENT: Self = Self {
        red: 0.0,
        green: 0.0,
        blue: 0.0,
        alpha: 0.65,
    };
}

impl Default for OverlayColor {
    fn default() -> Self {
        Self::DEFAULT_DARKEST_GRADIENT
    }
}

/// 2D view geometry corresponding to Cocoa's `NSRect` for verifying that
/// `VlcMainVideoViewOverlayView` occupies the exact area of `VLCMainVideoView`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OverlayRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl OverlayRect {
    /// Creates a new `OverlayRect`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` if `self` occupies the exact area of `target` within floating-point epsilon.
    pub fn occupies_exact_area(&self, target: &OverlayRect) -> bool {
        const EPS: f64 = 1e-6;
        (self.x - target.x).abs() <= EPS
            && (self.y - target.y).abs() <= EPS
            && (self.width - target.width).abs() <= EPS
            && (self.height - target.height).abs() <= EPS
            && self.width >= 0.0
            && self.height >= 0.0
    }
}

/// Pure-Rust representation of the Objective-C `@interface VLCMainVideoViewOverlayView : NSView`
/// declared in `VLCMainVideoViewOverlayView.h`.
///
/// Adds darkening gradients in the `VLCMainVideoView` to make controls more visible.
/// NOTE: Needs to occupy the entirety, and exactly, the area of the `VLCMainVideoView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMainVideoViewOverlayView {
    /// `@property (readwrite, nonatomic, assign) BOOL drawGradientForTopControls;`
    pub draw_gradient_for_top_controls: bool,
    /// `@property (readwrite, nonatomic, strong) NSColor *darkestGradientColor;`
    pub darkest_gradient_color: OverlayColor,
    /// Bounding frame of the overlay view (`NSView` frame).
    pub frame: OverlayRect,
}

impl VlcMainVideoViewOverlayView {
    /// Constructs a new `VlcMainVideoViewOverlayView` with default gradient settings
    /// and the specified `frame`.
    pub fn new(frame: OverlayRect) -> Self {
        Self {
            draw_gradient_for_top_controls: false,
            darkest_gradient_color: OverlayColor::default(),
            frame,
        }
    }

    /// Constructs a new `VlcMainVideoViewOverlayView` with explicit property values.
    pub fn with_properties(
        frame: OverlayRect,
        draw_gradient_for_top_controls: bool,
        darkest_gradient_color: OverlayColor,
    ) -> Self {
        Self {
            draw_gradient_for_top_controls,
            darkest_gradient_color,
            frame,
        }
    }

    /// Getter for `drawGradientForTopControls`.
    pub const fn draw_gradient_for_top_controls(&self) -> bool {
        self.draw_gradient_for_top_controls
    }

    /// Setter for `drawGradientForTopControls`.
    pub fn set_draw_gradient_for_top_controls(&mut self, draw: bool) {
        self.draw_gradient_for_top_controls = draw;
    }

    /// Getter for `darkestGradientColor`.
    pub const fn darkest_gradient_color(&self) -> &OverlayColor {
        &self.darkest_gradient_color
    }

    /// Setter for `darkestGradientColor`.
    pub fn set_darkest_gradient_color(&mut self, color: OverlayColor) {
        self.darkest_gradient_color = color;
    }

    /// Verifies the header invariant that this overlay view occupies the entirety,
    /// and exactly, the area of the parent `VLCMainVideoView` bounds.
    pub fn validate_matches_video_view_bounds(&self, video_view_bounds: &OverlayRect) -> VlcResult<()> {
        if self.frame.occupies_exact_area(video_view_bounds) {
            Ok(())
        } else {
            Err(VlcError::InvalidArg(
                "VlcMainVideoViewOverlayView must occupy the exact area of VLCMainVideoView".into(),
            ))
        }
    }
}

impl Default for VlcMainVideoViewOverlayView {
    fn default() -> Self {
        Self::new(OverlayRect::default())
    }
}

fn clamp_unit(v: f64) -> f64 {
    if !v.is_finite() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_overlay_view_state() {
        let view = VlcMainVideoViewOverlayView::default();
        assert!(!view.draw_gradient_for_top_controls());
        assert_eq!(
            *view.darkest_gradient_color(),
            OverlayColor::DEFAULT_DARKEST_GRADIENT
        );
        assert_eq!(view.frame, OverlayRect::default());
    }

    #[test]
    fn property_getters_and_setters() {
        let rect = OverlayRect::new(0.0, 0.0, 1920.0, 1080.0);
        let mut view = VlcMainVideoViewOverlayView::new(rect);

        view.set_draw_gradient_for_top_controls(true);
        assert!(view.draw_gradient_for_top_controls());

        let custom = OverlayColor::black_with_alpha(0.8);
        view.set_darkest_gradient_color(custom);
        assert_eq!(*view.darkest_gradient_color(), custom);
        assert_eq!(view.darkest_gradient_color().alpha, 0.8);
    }

    #[test]
    fn color_clamping_and_validation() {
        let clamped = OverlayColor::from_rgba(-0.5, 1.5, f64::NAN, 0.4);
        assert_eq!(clamped.red, 0.0);
        assert_eq!(clamped.green, 1.0);
        assert_eq!(clamped.blue, 0.0);
        assert_eq!(clamped.alpha, 0.4);

        assert!(OverlayColor::try_from_rgba(0.1, 0.2, 0.3, 0.9).is_ok());
        assert!(OverlayColor::try_from_rgba(1.2, 0.0, 0.0, 1.0).is_err());
        assert!(OverlayColor::try_from_rgba(0.0, 0.0, f64::INFINITY, 1.0).is_err());
    }

    #[test]
    fn overlay_must_match_video_view_bounds() {
        let video_bounds = OverlayRect::new(0.0, 0.0, 1280.0, 720.0);
        let exact = VlcMainVideoViewOverlayView::new(video_bounds);
        assert!(exact.validate_matches_video_view_bounds(&video_bounds).is_ok());

        let partial = VlcMainVideoViewOverlayView::new(OverlayRect::new(0.0, 0.0, 640.0, 720.0));
        assert!(partial.validate_matches_video_view_bounds(&video_bounds).is_err());
    }
}
