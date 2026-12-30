//! Pure-Rust port of `videolan/vlc` upstream file:
//! `modules/gui/macosx/views/VLCBasicView.h`
//!
//! Original copyright and license:
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Authors: Claudio Cambra <claudio.cambra@gmail.com>
//! Licensed under the GNU General Public License v2.0 or later
//! (GPL-2.0-or-later) / compatible with MediaStrike's LGPL-2.1-or-later crate.
//!
//! `VLCBasicView.h` declares `VLCBasicView`, a minimal `NSView` subclass used as
//! a foundational Cocoa view container across the macOS GUI module.

use std::fmt;

use crate::prelude::*;

/// Two-dimensional point in Cocoa view coordinates (`NSPoint` / `CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    /// Creates a point at `(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// The origin point `(0.0, 0.0)` (`NSZeroPoint`).
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// Returns `true` if both coordinates are finite numbers.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// Two-dimensional extent in Cocoa view coordinates (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    /// Creates a size with `width` and `height`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// The zero size `(0.0, 0.0)` (`NSZeroSize`).
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    /// Returns `true` if both dimensions are finite and non-negative.
    pub fn is_valid(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }
}

/// Axis-aligned rectangle in Cocoa view coordinates (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Creates a rectangle from explicit components (`NSMakeRect`).
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }

    /// Creates a rectangle from `origin` and `size`.
    pub const fn from_parts(origin: NsPoint, size: NsSize) -> Self {
        Self { origin, size }
    }

    /// The zero rectangle (`NSZeroRect`).
    pub const ZERO: Self = Self {
        origin: NsPoint::ZERO,
        size: NsSize::ZERO,
    };

    /// Returns `true` if origin and size are finite and dimensions are non-negative.
    pub fn is_valid(self) -> bool {
        self.origin.is_finite() && self.size.is_valid()
    }

    /// Returns `true` if `(x, y)` lies within `[origin.x, origin.x + width)` and
    /// `[origin.y, origin.y + height)`.
    pub fn contains_point(self, point: NsPoint) -> bool {
        if !self.is_valid() || !point.is_finite() {
            return false;
        }
        point.x >= self.origin.x
            && point.x < self.origin.x + self.size.width
            && point.y >= self.origin.y
            && point.y < self.origin.y + self.size.height
    }
}

/// Behavioral contract mirrored from AppKit's `NSView` for pure-Rust view types.
pub trait NsView {
    /// Returns the view's frame rectangle in its superview's coordinate system.
    fn frame(&self) -> NsRect;

    /// Sets the view's frame rectangle in its superview's coordinate system.
    fn set_frame(&mut self, frame: NsRect) -> VlcResult<()>;

    /// Returns the view's bounds rectangle in its own coordinate system.
    fn bounds(&self) -> NsRect;

    /// Returns whether the view uses a Core Animation backing layer (`wantsLayer`).
    fn wants_layer(&self) -> bool;

    /// Configures whether the view uses a Core Animation backing layer.
    fn set_wants_layer(&mut self, wants_layer: bool);

    /// Returns whether the view is hidden (`isHidden`).
    fn is_hidden(&self) -> bool;

    /// Sets whether the view is hidden.
    fn set_hidden(&mut self, hidden: bool);

    /// Returns whether the view needs redrawing (`needsDisplay`).
    fn needs_display(&self) -> bool;

    /// Marks the view as needing redrawing (`setNeedsDisplay:`).
    fn set_needs_display(&mut self, needs_display: bool);
}

/// Pure-Rust representation of `@interface VLCBasicView : NSView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcBasicView {
    frame: NsRect,
    bounds: NsRect,
    wants_layer: bool,
    hidden: bool,
    needs_display: bool,
    alpha_value: f64,
    translates_autoresizing_mask_into_constraints: bool,
    tag: isize,
}

impl Default for VlcBasicView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcBasicView {
    /// Designated empty initializer (`init` / `initWithFrame:NSZeroRect`).
    pub const fn new() -> Self {
        Self {
            frame: NsRect::ZERO,
            bounds: NsRect::ZERO,
            wants_layer: false,
            hidden: false,
            needs_display: false,
            alpha_value: 1.0,
            translates_autoresizing_mask_into_constraints: true,
            tag: 0,
        }
    }

    /// Initializes a `VlcBasicView` with a validated frame rectangle (`initWithFrame:`).
    pub fn with_frame(frame: NsRect) -> VlcResult<Self> {
        let mut view = Self::new();
        view.set_frame(frame)?;
        Ok(view)
    }

    /// Returns the view's opacity in `[0.0, 1.0]`.
    pub const fn alpha_value(&self) -> f64 {
        self.alpha_value
    }

    /// Sets the view's opacity, validating finiteness and clamping to `[0.0, 1.0]`.
    pub fn set_alpha_value(&mut self, alpha: f64) -> VlcResult<()> {
        if !alpha.is_finite() {
            return Err(VlcError::InvalidArg(
                "VlcBasicView alpha_value must be finite".to_owned(),
            ));
        }
        self.alpha_value = alpha.clamp(0.0, 1.0);
        self.needs_display = true;
        Ok(())
    }

    /// Returns `translatesAutoresizingMaskIntoConstraints`.
    pub const fn translates_autoresizing_mask_into_constraints(&self) -> bool {
        self.translates_autoresizing_mask_into_constraints
    }

    /// Sets `translatesAutoresizingMaskIntoConstraints`.
    pub fn set_translates_autoresizing_mask_into_constraints(&mut self, translates: bool) {
        self.translates_autoresizing_mask_into_constraints = translates;
    }

    /// Returns the integer tag associated with the view (`tag`).
    pub const fn tag(&self) -> isize {
        self.tag
    }

    /// Sets the integer tag associated with the view.
    pub fn set_tag(&mut self, tag: isize) {
        self.tag = tag;
    }
}

impl NsView for VlcBasicView {
    fn frame(&self) -> NsRect {
        self.frame
    }

    fn set_frame(&mut self, frame: NsRect) -> VlcResult<()> {
        if !frame.is_valid() {
            return Err(VlcError::InvalidArg(
                "VlcBasicView frame must have finite origin and non-negative finite size"
                    .to_owned(),
            ));
        }
        self.frame = frame;
        self.bounds = NsRect::from_parts(NsPoint::ZERO, frame.size);
        self.needs_display = true;
        Ok(())
    }

    fn bounds(&self) -> NsRect {
        self.bounds
    }

    fn wants_layer(&self) -> bool {
        self.wants_layer
    }

    fn set_wants_layer(&mut self, wants_layer: bool) {
        self.wants_layer = wants_layer;
        self.needs_display = true;
    }

    fn is_hidden(&self) -> bool {
        self.hidden
    }

    fn set_hidden(&mut self, hidden: bool) {
        if self.hidden != hidden {
            self.hidden = hidden;
            self.needs_display = true;
        }
    }

    fn needs_display(&self) -> bool {
        self.needs_display
    }

    fn set_needs_display(&mut self, needs_display: bool) {
        self.needs_display = needs_display;
    }
}

impl fmt::Display for VlcBasicView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcBasicView(frame=({}, {}, {}x{}), hidden={}, layer={})",
            self.frame.origin.x,
            self.frame.origin.y,
            self.frame.size.width,
            self.frame.size.height,
            self.hidden,
            self.wants_layer
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_view_has_zero_geometry_and_opaque_alpha() {
        let view = VlcBasicView::new();
        assert_eq!(view.frame(), NsRect::ZERO);
        assert_eq!(view.bounds(), NsRect::ZERO);
        assert_eq!(view.alpha_value(), 1.0);
        assert!(!view.wants_layer());
        assert!(!view.is_hidden());
        assert!(!view.needs_display());
        assert!(view.translates_autoresizing_mask_into_constraints());
    }

    #[test]
    fn with_frame_sets_origin_zero_bounds_and_marks_display() {
        let frame = NsRect::new(24.0, 48.0, 640.0, 360.0);
        let mut view = VlcBasicView::with_frame(frame).expect("valid frame");
        assert_eq!(view.frame(), frame);
        assert_eq!(view.bounds(), NsRect::new(0.0, 0.0, 640.0, 360.0));
        assert!(view.needs_display());

        view.set_needs_display(false);
        assert!(!view.needs_display());
        assert!(view.frame().contains_point(NsPoint::new(24.0, 48.0)));
        assert!(!view.frame().contains_point(NsPoint::new(664.0, 48.0)));
    }

    #[test]
    fn invalid_frame_and_alpha_are_rejected_and_alpha_clamps() {
        let bad_frame = NsRect::new(0.0, 0.0, -10.0, 50.0);
        assert!(matches!(
            VlcBasicView::with_frame(bad_frame),
            Err(VlcError::InvalidArg(_))
        ));

        let mut view = VlcBasicView::new();
        assert!(matches!(
            view.set_alpha_value(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));

        view.set_alpha_value(1.5).expect("clamps upper bound");
        assert_eq!(view.alpha_value(), 1.0);
        view.set_alpha_value(-0.25).expect("clamps lower bound");
        assert_eq!(view.alpha_value(), 0.0);
    }

    #[test]
    fn layer_and_hidden_state_transitions_update_display_flag() {
        let mut view = VlcBasicView::new();
        view.set_wants_layer(true);
        assert!(view.wants_layer());
        assert!(view.needs_display());

        view.set_needs_display(false);
        view.set_hidden(false);
        assert!(!view.needs_display());

        view.set_hidden(true);
        assert!(view.is_hidden());
        assert!(view.needs_display());
    }
}
