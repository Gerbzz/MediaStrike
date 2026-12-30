//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCLoadingOverlayView.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/views/VLCLoadingOverlayView.h`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Declares `VlcLoadingOverlayView` (porting `@interface VLCLoadingOverlayView : NSVisualEffectView`),
//! exposing its read-only `indicator` (`ProgressIndicator` / `NSProgressIndicator`) and visual
//! effect configuration primitives without Objective-C or AppKit dependencies.

#[allow(unused_imports)]
use crate::prelude::*;

/// Default square dimension (in points) for the centered loading spinner indicator.
pub const DEFAULT_INDICATOR_SIZE: f64 = 48.0;

/// Minimum supported progress indicator value.
pub const DEFAULT_MIN_PROGRESS: f64 = 0.0;

/// Maximum supported progress indicator value.
pub const DEFAULT_MAX_PROGRESS: f64 = 100.0;

/// Pure-Rust representation of `NSPoint` / `CGPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OverlayPoint {
    pub x: f64,
    pub y: f64,
}

impl OverlayPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Pure-Rust representation of `NSSize` / `CGSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OverlaySize {
    pub width: f64,
    pub height: f64,
}

impl OverlaySize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Pure-Rust representation of `NSRect` / `CGRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OverlayRect {
    pub origin: OverlayPoint,
    pub size: OverlaySize,
}

impl OverlayRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: OverlayPoint::new(x, y),
            size: OverlaySize::new(width, height),
        }
    }

    pub fn center(&self) -> OverlayPoint {
        OverlayPoint::new(
            self.origin.x + (self.size.width * 0.5),
            self.origin.y + (self.size.height * 0.5),
        )
    }
}

/// Blending behavior modeled after `NSVisualEffectBlendingMode`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
pub enum VisualEffectBlendingMode {
    /// Blends with the view's window contents (`NSVisualEffectBlendingModeWithinWindow`).
    #[default]
    WithinWindow,
    /// Blends with content behind the window (`NSVisualEffectBlendingModeBehindWindow`).
    BehindWindow,
}

/// Backdrop material modeled after `NSVisualEffectMaterial`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
pub enum VisualEffectMaterial {
    /// Material appropriate for a popover (`NSVisualEffectMaterialPopover`).
    #[default]
    Popover,
    /// Material matching the current system appearance (`NSVisualEffectMaterialAppearanceBased`).
    AppearanceBased,
    /// HUD window backdrop (`NSVisualEffectMaterialHudWindow`).
    HudWindow,
    /// Sidebar backdrop (`NSVisualEffectMaterialSidebar`).
    Sidebar,
    /// Content area background (`NSVisualEffectMaterialContentBackground`).
    ContentBackground,
    /// Under-window background (`NSVisualEffectMaterialUnderWindowBackground`).
    UnderWindowBackground,
}

/// Indicator visual style modeled after `NSProgressIndicatorStyle`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
pub enum ProgressIndicatorStyle {
    /// Linear progress bar (`NSProgressIndicatorStyleBar`).
    Bar,
    /// Circular spinning indicator (`NSProgressIndicatorStyleSpinning`).
    #[default]
    Spinning,
}

/// Common interface for AppKit `NSVisualEffectView` subclasses.
pub trait VisualEffectView {
    /// Returns the view's frame rectangle.
    fn frame(&self) -> OverlayRect;

    /// Returns the visual effect blending mode.
    fn blending_mode(&self) -> VisualEffectBlendingMode;

    /// Returns the visual effect backdrop material.
    fn material(&self) -> VisualEffectMaterial;
}

/// Pure-Rust representation of `NSProgressIndicator` owned by `VLCLoadingOverlayView`.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressIndicator {
    frame: OverlayRect,
    indeterminate: bool,
    style: ProgressIndicatorStyle,
    translates_autoresizing_mask_into_constraints: bool,
    animating: bool,
    min_value: f64,
    max_value: f64,
    double_value: f64,
}

impl Default for ProgressIndicator {
    fn default() -> Self {
        Self::new(OverlayRect::new(0.0, 0.0, DEFAULT_INDICATOR_SIZE, DEFAULT_INDICATOR_SIZE))
    }
}

impl ProgressIndicator {
    /// Creates a new spinning, indeterminate progress indicator with the given frame.
    pub fn new(frame: OverlayRect) -> Self {
        Self {
            frame,
            indeterminate: true,
            style: ProgressIndicatorStyle::Spinning,
            translates_autoresizing_mask_into_constraints: false,
            animating: false,
            min_value: DEFAULT_MIN_PROGRESS,
            max_value: DEFAULT_MAX_PROGRESS,
            double_value: DEFAULT_MIN_PROGRESS,
        }
    }

    pub fn frame(&self) -> OverlayRect {
        self.frame
    }

    pub fn set_frame(&mut self, frame: OverlayRect) {
        self.frame = frame;
    }

    pub fn is_indeterminate(&self) -> bool {
        self.indeterminate
    }

    pub fn set_indeterminate(&mut self, indeterminate: bool) {
        self.indeterminate = indeterminate;
    }

    pub fn style(&self) -> ProgressIndicatorStyle {
        self.style
    }

    pub fn set_style(&mut self, style: ProgressIndicatorStyle) {
        self.style = style;
    }

    pub fn translates_autoresizing_mask_into_constraints(&self) -> bool {
        self.translates_autoresizing_mask_into_constraints
    }

    pub fn set_translates_autoresizing_mask_into_constraints(&mut self, translates: bool) {
        self.translates_autoresizing_mask_into_constraints = translates;
    }

    pub fn is_animating(&self) -> bool {
        self.animating
    }

    /// Starts the indicator animation (`-startAnimation:`).
    pub fn start_animation(&mut self) {
        self.animating = true;
    }

    /// Stops the indicator animation (`-stopAnimation:`).
    pub fn stop_animation(&mut self) {
        self.animating = false;
    }

    pub fn min_value(&self) -> f64 {
        self.min_value
    }

    pub fn max_value(&self) -> f64 {
        self.max_value
    }

    pub fn double_value(&self) -> f64 {
        self.double_value
    }

    /// Sets the progress bounds (`min_value` must be finite and strictly less than `max_value`).
    pub fn set_bounds(&mut self, min_value: f64, max_value: f64) -> VlcResult<()> {
        if !min_value.is_finite() || !max_value.is_finite() || min_value >= max_value {
            return Err(VlcError::InvalidArg(
                "progress indicator bounds must be finite with min_value < max_value".to_string(),
            ));
        }
        self.min_value = min_value;
        self.max_value = max_value;
        self.double_value = self.double_value.clamp(min_value, max_value);
        Ok(())
    }

    /// Updates the current determinate progress value, clamped to `[min_value, max_value]`.
    pub fn set_double_value(&mut self, value: f64) -> VlcResult<()> {
        if !value.is_finite() {
            return Err(VlcError::InvalidArg(
                "progress indicator value must be finite".to_string(),
            ));
        }
        self.double_value = value.clamp(self.min_value, self.max_value);
        Ok(())
    }
}

/// Pure-Rust port of `@interface VLCLoadingOverlayView : NSVisualEffectView`.
///
/// Displays a translucent visual effect backdrop with a centered read-only
/// `ProgressIndicator` (`@property (readonly) NSProgressIndicator *indicator;`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLoadingOverlayView {
    frame: OverlayRect,
    blending_mode: VisualEffectBlendingMode,
    material: VisualEffectMaterial,
    indicator: ProgressIndicator,
    hidden: bool,
}

impl Default for VlcLoadingOverlayView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLoadingOverlayView {
    /// Initializes a loading overlay view with a zero-origin frame (`-init`).
    pub fn new() -> Self {
        Self::with_frame(OverlayRect::default())
    }

    /// Initializes a loading overlay view with the specified frame (`-initWithFrame:`).
    pub fn with_frame(frame: OverlayRect) -> Self {
        let mut view = Self {
            frame,
            blending_mode: VisualEffectBlendingMode::WithinWindow,
            material: VisualEffectMaterial::Popover,
            indicator: ProgressIndicator::default(),
            hidden: false,
        };
        view.center_indicator();
        view
    }

    /// Read-only accessor matching `@property (readonly) NSProgressIndicator *indicator;`.
    pub fn indicator(&self) -> &ProgressIndicator {
        &self.indicator
    }

    /// Mutable accessor to control animation or progress state of the owned indicator.
    pub fn indicator_mut(&mut self) -> &mut ProgressIndicator {
        &mut self.indicator
    }

    /// Updates the overlay frame and keeps the progress indicator centered.
    pub fn set_frame(&mut self, frame: OverlayRect) {
        self.frame = frame;
        self.center_indicator();
    }

    /// Sets the visual effect blending mode.
    pub fn set_blending_mode(&mut self, blending_mode: VisualEffectBlendingMode) {
        self.blending_mode = blending_mode;
    }

    /// Sets the visual effect material.
    pub fn set_material(&mut self, material: VisualEffectMaterial) {
        self.material = material;
    }

    /// Returns whether the loading overlay is currently hidden.
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Shows or hides the overlay and synchronizes indicator animation accordingly.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
        if hidden {
            self.indicator.stop_animation();
        } else {
            self.indicator.start_animation();
        }
    }

    /// Computes the centered indicator rectangle within the overlay's bounds.
    pub fn indicator_layout_rect(&self) -> OverlayRect {
        let size = self.indicator.frame().size;
        let center = self.frame.center();
        OverlayRect::new(
            center.x - (size.width * 0.5),
            center.y - (size.height * 0.5),
            size.width,
            size.height,
        )
    }

    fn center_indicator(&mut self) {
        let rect = self.indicator_layout_rect();
        self.indicator.set_frame(rect);
    }
}

impl VisualEffectView for VlcLoadingOverlayView {
    fn frame(&self) -> OverlayRect {
        self.frame
    }

    fn blending_mode(&self) -> VisualEffectBlendingMode {
        self.blending_mode
    }

    fn material(&self) -> VisualEffectMaterial {
        self.material
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_overlay_matches_header_contract() {
        let view = VlcLoadingOverlayView::new();
        assert_eq!(view.blending_mode(), VisualEffectBlendingMode::WithinWindow);
        assert_eq!(view.material(), VisualEffectMaterial::Popover);
        assert!(!view.is_hidden());

        let indicator = view.indicator();
        assert!(indicator.is_indeterminate());
        assert_eq!(indicator.style(), ProgressIndicatorStyle::Spinning);
        assert!(!indicator.translates_autoresizing_mask_into_constraints());
        assert_eq!(
            indicator.frame().size,
            OverlaySize::new(DEFAULT_INDICATOR_SIZE, DEFAULT_INDICATOR_SIZE)
        );
    }

    #[test]
    fn indicator_stays_centered_when_frame_changes() {
        let mut view = VlcLoadingOverlayView::with_frame(OverlayRect::new(0.0, 0.0, 200.0, 100.0));
        assert_eq!(
            view.indicator().frame(),
            OverlayRect::new(76.0, 26.0, DEFAULT_INDICATOR_SIZE, DEFAULT_INDICATOR_SIZE)
        );

        view.set_frame(OverlayRect::new(10.0, 20.0, 400.0, 300.0));
        assert_eq!(
            view.indicator().frame(),
            OverlayRect::new(186.0, 146.0, DEFAULT_INDICATOR_SIZE, DEFAULT_INDICATOR_SIZE)
        );
    }

    #[test]
    fn visibility_toggles_indicator_animation() {
        let mut view = VlcLoadingOverlayView::new();
        assert!(!view.indicator().is_animating());

        view.set_hidden(false);
        assert!(!view.is_hidden());
        assert!(view.indicator().is_animating());

        view.set_hidden(true);
        assert!(view.is_hidden());
        assert!(!view.indicator().is_animating());
    }

    #[test]
    fn progress_indicator_bounds_and_clamping() {
        let mut indicator = ProgressIndicator::default();
        assert!(indicator.set_bounds(10.0, 10.0).is_err());
        assert!(indicator.set_bounds(f64::NAN, 10.0).is_err());
        assert!(indicator.set_double_value(f64::INFINITY).is_err());

        indicator.set_bounds(0.0, 1.0).expect("valid bounds");
        indicator.set_double_value(1.5).expect("finite value");
        assert_eq!(indicator.double_value(), 1.0);
        indicator.set_double_value(-0.5).expect("finite value");
        assert_eq!(indicator.double_value(), 0.0);
    }
}
