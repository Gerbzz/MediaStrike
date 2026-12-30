//! Pure-Rust port of `modules/gui/macosx/windows/video/VLCMainVideoViewOverlayView.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//!
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.
//!
//! You should have received a copy of the GNU General Public License
//! along with this program; if not, write to the Free Software
//! Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use crate::prelude::*;

/// QuartzCore `kCALayerNotSizable` autoresizing bitmask.
pub const K_CA_LAYER_NOT_SIZABLE: u32 = 0;
/// QuartzCore `kCALayerMinXMargin` autoresizing bitmask.
pub const K_CA_LAYER_MIN_X_MARGIN: u32 = 1 << 0;
/// QuartzCore `kCALayerWidthSizable` autoresizing bitmask.
pub const K_CA_LAYER_WIDTH_SIZABLE: u32 = 1 << 1;
/// QuartzCore `kCALayerMaxXMargin` autoresizing bitmask.
pub const K_CA_LAYER_MAX_X_MARGIN: u32 = 1 << 2;
/// QuartzCore `kCALayerMinYMargin` autoresizing bitmask.
pub const K_CA_LAYER_MIN_Y_MARGIN: u32 = 1 << 3;
/// QuartzCore `kCALayerHeightSizable` autoresizing bitmask.
pub const K_CA_LAYER_HEIGHT_SIZABLE: u32 = 1 << 4;
/// QuartzCore `kCALayerMaxYMargin` autoresizing bitmask.
pub const K_CA_LAYER_MAX_Y_MARGIN: u32 = 1 << 5;

/// Default calibrated white component used in `awakeFromNib`.
pub const DEFAULT_DARKEST_GRADIENT_WHITE: f64 = 0.0;
/// Default alpha component used in `awakeFromNib` (`[NSColor colorWithCalibratedWhite:0 alpha:0.4]`).
pub const DEFAULT_DARKEST_GRADIENT_ALPHA: f64 = 0.4;

/// Gradient start point in unit layer coordinates (`CGPointMake(0.5, 0.0)`).
pub const GRADIENT_START_POINT: CgPoint = CgPoint { x: 0.5, y: 0.0 };
/// Gradient end point in unit layer coordinates (`CGPointMake(0.5, 1.0)`).
pub const GRADIENT_END_POINT: CgPoint = CgPoint { x: 0.5, y: 1.0 };

/// Stop locations when `drawGradientForTopControls` is enabled (`@[@0.0, @0.5, @1.0]`).
pub const TOP_CONTROLS_LOCATIONS: [f64; 3] = [0.0, 0.5, 1.0];
/// Stop locations when `drawGradientForTopControls` is disabled (`@[@0.0, @1.0]`).
pub const BOTTOM_ONLY_LOCATIONS: [f64; 2] = [0.0, 1.0];

/// 2D point mirroring CoreGraphics `CGPoint` / AppKit `NSPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgPoint {
    pub x: f64,
    pub y: f64,
}

impl CgPoint {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size mirroring CoreGraphics `CGSize` / AppKit `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle mirroring AppKit `NSRect` / CoreGraphics `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: CgPoint,
    pub size: NsSize,
}

impl NsRect {
    pub const ZERO: Self = Self {
        origin: CgPoint::ZERO,
        size: NsSize::ZERO,
    };

    pub const fn new(origin: CgPoint, size: NsSize) -> Self {
        Self { origin, size }
    }

    pub const fn from_coords(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: CgPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }
}

/// Calibrated RGBA color mirroring AppKit `NSColor` / CoreGraphics `CGColor`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl NsColor {
    /// Constructs a color from RGBA components clamped to `[0.0, 1.0]`.
    pub fn rgba(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red: red.clamp(0.0, 1.0),
            green: green.clamp(0.0, 1.0),
            blue: blue.clamp(0.0, 1.0),
            alpha: alpha.clamp(0.0, 1.0),
        }
    }

    /// Equivalent to `[NSColor colorWithCalibratedWhite:white alpha:alpha]`.
    pub fn from_calibrated_white(white: f64, alpha: f64) -> Self {
        let w = white.clamp(0.0, 1.0);
        Self::rgba(w, w, w, alpha)
    }

    /// Equivalent to `NSColor.clearColor`.
    pub const fn clear_color() -> Self {
        Self {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            alpha: 0.0,
        }
    }

    /// Linearly interpolates between `self` (`t = 0.0`) and `other` (`t = 1.0`).
    pub fn lerp(self, other: Self, t: f64) -> Self {
        let u = t.clamp(0.0, 1.0);
        let inv = 1.0 - u;
        Self {
            red: self.red * inv + other.red * u,
            green: self.green * inv + other.green * u,
            blue: self.blue * inv + other.blue * u,
            alpha: self.alpha * inv + other.alpha * u,
        }
    }

    /// Returns `true` if all components are finite and within `[0.0, 1.0]`.
    pub fn is_valid(self) -> bool {
        [self.red, self.green, self.blue, self.alpha]
            .into_iter()
            .all(|c| c.is_finite() && (0.0..=1.0).contains(&c))
    }
}

/// Minimal backing layer representation mirroring `CALayer`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CaLayer {
    pub sublayer_count: usize,
}

impl CaLayer {
    /// Equivalent to `[CALayer layer]`.
    pub const fn layer() -> Self {
        Self { sublayer_count: 0 }
    }

    /// Records adding a sublayer (`[self.layer addSublayer:...]`).
    pub fn add_sublayer(&mut self) {
        self.sublayer_count = self.sublayer_count.saturating_add(1);
    }
}

/// Gradient layer state mirroring QuartzCore `CAGradientLayer`.
#[derive(Debug, Clone, PartialEq)]
pub struct CaGradientLayer {
    pub frame: NsRect,
    pub autoresizing_mask: u32,
    pub colors: Vec<NsColor>,
    pub locations: Vec<f64>,
    pub start_point: CgPoint,
    pub end_point: CgPoint,
}

impl Default for CaGradientLayer {
    fn default() -> Self {
        Self::layer()
    }
}

impl CaGradientLayer {
    /// Equivalent to `[CAGradientLayer layer]`.
    pub fn layer() -> Self {
        Self {
            frame: NsRect::ZERO,
            autoresizing_mask: K_CA_LAYER_NOT_SIZABLE,
            colors: Vec::new(),
            locations: Vec::new(),
            start_point: GRADIENT_START_POINT,
            end_point: GRADIENT_END_POINT,
        }
    }

    /// Samples the gradient color at normalized vertical position `t` in `[0.0, 1.0]`.
    pub fn sample_at(&self, t: f64) -> NsColor {
        if self.colors.is_empty() || self.colors.len() != self.locations.len() {
            return NsColor::clear_color();
        }
        let pos = t.clamp(0.0, 1.0);
        if pos <= self.locations[0] {
            return self.colors[0];
        }
        let last = self.locations.len() - 1;
        if pos >= self.locations[last] {
            return self.colors[last];
        }
        for i in 0..last {
            let loc0 = self.locations[i];
            let loc1 = self.locations[i + 1];
            if pos >= loc0 && pos <= loc1 {
                let span = loc1 - loc0;
                let frac = if span > 0.0 { (pos - loc0) / span } else { 0.0 };
                return self.colors[i].lerp(self.colors[i + 1], frac);
            }
        }
        self.colors[last]
    }
}

/// Pure-Rust representation of `VLCMainVideoViewOverlayView` (`NSView` subclass).
///
/// Adds darkening gradients in `VLCMainVideoView` to make playback controls more visible.
/// Occupies the exact area of `VLCMainVideoView` via synchronized `frame`/`bounds` updates.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMainVideoViewOverlayView {
    frame: NsRect,
    bounds: NsRect,
    wants_layer: bool,
    layer: Option<CaLayer>,
    gradient_layer: Option<CaGradientLayer>,
    draw_gradient_for_top_controls: bool,
    darkest_gradient_color: NsColor,
}

impl Default for VlcMainVideoViewOverlayView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMainVideoViewOverlayView {
    /// Creates an un-awakened `VLCMainVideoViewOverlayView` with zero geometry.
    pub fn new() -> Self {
        Self {
            frame: NsRect::ZERO,
            bounds: NsRect::ZERO,
            wants_layer: false,
            layer: None,
            gradient_layer: None,
            draw_gradient_for_top_controls: false,
            darkest_gradient_color: NsColor::clear_color(),
        }
    }

    /// Creates a view initialized with the given frame rectangle (matching `initWithFrame:`).
    pub fn with_frame(frame: NsRect) -> Self {
        let mut view = Self::new();
        view.frame = frame;
        view.bounds = NsRect::new(CgPoint::ZERO, frame.size);
        view
    }

    /// Port of `- (void)awakeFromNib`.
    ///
    /// Sets `darkestGradientColor` to calibrated white `(0.0, alpha: 0.4)`, enables layer
    /// backing, installs a `CALayer` with a full-bounds `CAGradientLayer` sublayer whose
    /// autoresizing mask is `kCALayerWidthSizable | kCALayerHeightSizable`, and updates
    /// the gradient stops.
    pub fn awake_from_nib(&mut self) {
        self.darkest_gradient_color = NsColor::from_calibrated_white(
            DEFAULT_DARKEST_GRADIENT_WHITE,
            DEFAULT_DARKEST_GRADIENT_ALPHA,
        );

        self.wants_layer = true;
        let mut root_layer = CaLayer::layer();

        let mut grad = CaGradientLayer::layer();
        grad.frame = self.bounds;
        grad.autoresizing_mask = K_CA_LAYER_WIDTH_SIZABLE | K_CA_LAYER_HEIGHT_SIZABLE;

        root_layer.add_sublayer();
        self.layer = Some(root_layer);
        self.gradient_layer = Some(grad);
        self.update_gradient();
    }

    /// Port of `- (void)setFrame:(NSRect)frame`.
    ///
    /// Updates the view frame, synchronizes `bounds.size` to `frame.size`, and keeps
    /// `_gradientLayer.frame` equal to `self.bounds`.
    pub fn set_frame(&mut self, frame: NsRect) {
        self.frame = frame;
        self.bounds.size = frame.size;
        if let Some(gradient_layer) = self.gradient_layer.as_mut() {
            gradient_layer.frame = self.bounds;
        }
    }

    /// Port of `- (void)setBounds:(NSRect)bounds`.
    ///
    /// Updates the view bounds and keeps `_gradientLayer.frame` equal to `self.bounds`.
    pub fn set_bounds(&mut self, bounds: NsRect) {
        self.bounds = bounds;
        if let Some(gradient_layer) = self.gradient_layer.as_mut() {
            gradient_layer.frame = self.bounds;
        }
    }

    /// Port of `- (void)setDrawGradientForTopControls:(BOOL)drawGradientForTopControls`.
    ///
    /// Only triggers `update_gradient` when the boolean flag actually changes.
    pub fn set_draw_gradient_for_top_controls(&mut self, draw_gradient_for_top_controls: bool) {
        if self.draw_gradient_for_top_controls != draw_gradient_for_top_controls {
            self.draw_gradient_for_top_controls = draw_gradient_for_top_controls;
            self.update_gradient();
        }
    }

    /// Port of `- (void)setDarkestGradientColor:(NSColor *)darkestGradientColor`.
    ///
    /// Updates `darkestGradientColor` and refreshes the gradient layer.
    pub fn set_darkest_gradient_color(&mut self, darkest_gradient_color: NsColor) {
        self.darkest_gradient_color = darkest_gradient_color;
        self.update_gradient();
    }

    /// Port of `- (void)updateGradient`.
    ///
    /// No-ops if `_gradientLayer` has not yet been initialized by `awake_from_nib`.
    /// Otherwise configures 3-stop `[dark, clear, dark]` at `[0.0, 0.5, 1.0]` when
    /// `drawGradientForTopControls` is true, or 2-stop `[dark, clear]` at `[0.0, 1.0]`
    /// when false, with vertical axis `(0.5, 0.0)` -> `(0.5, 1.0)`.
    pub fn update_gradient(&mut self) {
        let Some(gradient_layer) = self.gradient_layer.as_mut() else {
            return;
        };

        let dark_color = self.darkest_gradient_color;
        let clear_color = NsColor::clear_color();

        if self.draw_gradient_for_top_controls {
            gradient_layer.colors = vec![dark_color, clear_color, dark_color];
            gradient_layer.locations = TOP_CONTROLS_LOCATIONS.to_vec();
        } else {
            gradient_layer.colors = vec![dark_color, clear_color];
            gradient_layer.locations = BOTTOM_ONLY_LOCATIONS.to_vec();
        }

        gradient_layer.start_point = GRADIENT_START_POINT;
        gradient_layer.end_point = GRADIENT_END_POINT;
    }

    /// Returns the view's current `frame`.
    pub const fn frame(&self) -> NsRect {
        self.frame
    }

    /// Returns the view's current `bounds`.
    pub const fn bounds(&self) -> NsRect {
        self.bounds
    }

    /// Returns whether the view is layer-backed (`wantsLayer`).
    pub const fn wants_layer(&self) -> bool {
        self.wants_layer
    }

    /// Returns the root backing `CALayer`, if initialized.
    pub const fn layer(&self) -> Option<&CaLayer> {
        self.layer.as_ref()
    }

    /// Returns the internal `_gradientLayer`, if initialized.
    pub const fn gradient_layer(&self) -> Option<&CaGradientLayer> {
        self.gradient_layer.as_ref()
    }

    /// Returns whether top-controls gradient drawing is enabled.
    pub const fn draw_gradient_for_top_controls(&self) -> bool {
        self.draw_gradient_for_top_controls
    }

    /// Returns the current `darkestGradientColor`.
    pub const fn darkest_gradient_color(&self) -> NsColor {
        self.darkest_gradient_color
    }

    /// Validates that view geometry and gradient state are internally consistent.
    pub fn validate(&self) -> VlcResult<()> {
        if !self.darkest_gradient_color.is_valid() {
            return Err(VlcError::InvalidArg(
                "darkestGradientColor contains invalid RGBA components".to_owned(),
            ));
        }
        if !self.bounds.size.width.is_finite()
            || !self.bounds.size.height.is_finite()
            || self.bounds.size.width < 0.0
            || self.bounds.size.height < 0.0
        {
            return Err(VlcError::InvalidArg(
                "overlay bounds must have finite non-negative dimensions".to_owned(),
            ));
        }
        if let Some(grad) = &self.gradient_layer {
            if grad.colors.len() != grad.locations.len() {
                return Err(VlcError::Generic(
                    "gradient colors and locations length mismatch".to_owned(),
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_gradient_before_awake_from_nib_is_noop() {
        let mut view = VlcMainVideoViewOverlayView::new();
        assert!(!view.wants_layer());
        assert!(view.layer().is_none());
        assert!(view.gradient_layer().is_none());

        view.set_draw_gradient_for_top_controls(true);
        view.set_darkest_gradient_color(NsColor::from_calibrated_white(0.0, 0.75));
        view.update_gradient();

        assert!(view.gradient_layer().is_none());
        assert!(view.draw_gradient_for_top_controls());
        assert_eq!(view.darkest_gradient_color().alpha, 0.75);
        assert!(view.validate().is_ok());
    }

    #[test]
    fn awake_from_nib_initializes_layer_and_bottom_gradient() {
        let initial = NsRect::from_coords(0.0, 0.0, 1280.0, 720.0);
        let mut view = VlcMainVideoViewOverlayView::with_frame(initial);
        view.awake_from_nib();

        assert!(view.wants_layer());
        assert_eq!(view.layer().map(|l| l.sublayer_count), Some(1));
        assert_eq!(
            view.darkest_gradient_color(),
            NsColor::rgba(0.0, 0.0, 0.0, 0.4)
        );

        let grad = view.gradient_layer().expect("gradient layer initialized");
        assert_eq!(grad.frame, view.bounds());
        assert_eq!(
            grad.autoresizing_mask,
            K_CA_LAYER_WIDTH_SIZABLE | K_CA_LAYER_HEIGHT_SIZABLE
        );
        assert_eq!(grad.start_point, CgPoint::new(0.5, 0.0));
        assert_eq!(grad.end_point, CgPoint::new(0.5, 1.0));
        assert_eq!(
            grad.colors,
            vec![NsColor::rgba(0.0, 0.0, 0.0, 0.4), NsColor::clear_color()]
        );
        assert_eq!(grad.locations, vec![0.0, 1.0]);
        assert!(view.validate().is_ok());
    }

    #[test]
    fn top_controls_and_darkest_color_update_gradient_stops() {
        let mut view = VlcMainVideoViewOverlayView::new();
        view.awake_from_nib();

        let custom_dark = NsColor::rgba(0.1, 0.1, 0.1, 0.8);
        view.set_darkest_gradient_color(custom_dark);
        view.set_draw_gradient_for_top_controls(true);

        let grad = view.gradient_layer().expect("gradient layer present");
        assert_eq!(
            grad.colors,
            vec![custom_dark, NsColor::clear_color(), custom_dark]
        );
        assert_eq!(grad.locations, vec![0.0, 0.5, 1.0]);
        assert!((grad.sample_at(0.0).alpha - 0.8).abs() < 1e-12);
        assert!((grad.sample_at(0.5).alpha - 0.0).abs() < 1e-12);
        assert!((grad.sample_at(1.0).alpha - 0.8).abs() < 1e-12);
        assert!((grad.sample_at(0.25).alpha - 0.4).abs() < 1e-12);

        view.set_draw_gradient_for_top_controls(false);
        let grad = view.gradient_layer().expect("gradient layer present");
        assert_eq!(grad.colors, vec![custom_dark, NsColor::clear_color()]);
        assert_eq!(grad.locations, vec![0.0, 1.0]);
    }

    #[test]
    fn frame_and_bounds_updates_sync_gradient_layer_frame() {
        let mut view = VlcMainVideoViewOverlayView::new();
        view.awake_from_nib();

        let new_frame = NsRect::from_coords(10.0, 20.0, 1920.0, 1080.0);
        view.set_frame(new_frame);
        assert_eq!(view.frame(), new_frame);
        assert_eq!(view.bounds(), NsRect::from_coords(0.0, 0.0, 1920.0, 1080.0));
        assert_eq!(
            view.gradient_layer().expect("gradient layer").frame,
            view.bounds()
        );

        let custom_bounds = NsRect::from_coords(5.0, 5.0, 800.0, 600.0);
        view.set_bounds(custom_bounds);
        assert_eq!(view.bounds(), custom_bounds);
        assert_eq!(
            view.gradient_layer().expect("gradient layer").frame,
            custom_bounds
        );

        view.set_bounds(NsRect::from_coords(0.0, 0.0, -10.0, 100.0));
        assert!(matches!(view.validate(), Err(VlcError::InvalidArg(_))));
    }
}
