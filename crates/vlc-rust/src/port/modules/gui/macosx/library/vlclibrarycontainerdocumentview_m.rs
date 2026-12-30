//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryContainerDocumentView.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryContainerDocumentView.m` (and `VLCLibraryContainerDocumentView.h`)
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (GNU General Public License, version 2 or later;
//!   MediaStrike `vlc-rust` crate provenance: LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! `VLCLibraryContainerDocumentView` is a lightweight `NSView` subclass used as a
//! scroll-view document container whose coordinate origin is placed at the top-left
//! (`- (BOOL)isFlipped { return YES; }`).

#[allow(unused_imports)]
use crate::prelude::*;

/// Constant mirroring `-[VLCLibraryContainerDocumentView isFlipped]` returning `YES`.
pub const VLC_LIBRARY_CONTAINER_DOCUMENT_VIEW_IS_FLIPPED: bool = true;

/// 2D point in view coordinates (mirrors Cocoa `NSPoint` / `CGPoint`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcPoint {
    pub x: f64,
    pub y: f64,
}

impl VlcPoint {
    /// Origin point `(0.0, 0.0)`.
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// Creates a new `VlcPoint`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D dimensions in view coordinates (mirrors Cocoa `NSSize` / `CGSize`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcSize {
    pub width: f64,
    pub height: f64,
}

impl VlcSize {
    /// Zero-sized extent `(0.0, 0.0)`.
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    /// Creates a new `VlcSize`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle in view coordinates (mirrors Cocoa `NSRect` / `CGRect`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcRect {
    pub origin: VlcPoint,
    pub size: VlcSize,
}

impl VlcRect {
    /// Zero rectangle at `(0.0, 0.0)` with `(0.0, 0.0)` extent.
    pub const ZERO: Self = Self {
        origin: VlcPoint::ZERO,
        size: VlcSize::ZERO,
    };

    /// Creates a `VlcRect` from origin and size.
    pub const fn new(origin: VlcPoint, size: VlcSize) -> Self {
        Self { origin, size }
    }

    /// Creates a `VlcRect` from scalar coordinates `(x, y, width, height)`.
    pub const fn from_xywh(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: VlcPoint::new(x, y),
            size: VlcSize::new(width, height),
        }
    }
}

/// Pure-Rust port of `VLCLibraryContainerDocumentView` (`NSView` subclass).
///
/// Overrides the default AppKit bottom-left coordinate system so that
/// [`is_flipped`](Self::is_flipped) always returns `true` (top-left origin,
/// positive Y extending downward).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcLibraryContainerDocumentView {
    frame: VlcRect,
    bounds: VlcRect,
}

impl VlcLibraryContainerDocumentView {
    /// Class-level flipped-coordinate indicator (`YES`).
    pub const IS_FLIPPED: bool = VLC_LIBRARY_CONTAINER_DOCUMENT_VIEW_IS_FLIPPED;

    /// Creates a new `VlcLibraryContainerDocumentView` with a zero frame and bounds.
    pub const fn new() -> Self {
        Self {
            frame: VlcRect::ZERO,
            bounds: VlcRect::ZERO,
        }
    }

    /// Creates a new `VlcLibraryContainerDocumentView` initialized with `frame`.
    ///
    /// Mirrors `-[NSView initWithFrame:]`, setting `bounds` origin to `(0.0, 0.0)`
    /// and `bounds.size` to `frame.size`.
    pub const fn with_frame(frame: VlcRect) -> Self {
        Self {
            frame,
            bounds: VlcRect::new(VlcPoint::ZERO, frame.size),
        }
    }

    /// Port of `-[VLCLibraryContainerDocumentView isFlipped]`.
    ///
    /// Always returns `true` (`YES`), placing `(0, 0)` at the top-left corner.
    pub const fn is_flipped(&self) -> bool {
        Self::IS_FLIPPED
    }

    /// Returns the view's frame rectangle in its superview's coordinate system.
    pub const fn frame(&self) -> VlcRect {
        self.frame
    }

    /// Updates the view's frame rectangle and synchronizes the bounds size.
    pub fn set_frame(&mut self, frame: VlcRect) {
        self.frame = frame;
        self.bounds.size = frame.size;
    }

    /// Returns the view's local bounds rectangle.
    pub const fn bounds(&self) -> VlcRect {
        self.bounds
    }

    /// Updates the view's local bounds rectangle.
    pub fn set_bounds(&mut self, bounds: VlcRect) {
        self.bounds = bounds;
    }

    /// Converts a Y coordinate from an unflipped bottom-left coordinate space
    /// of height `self.frame.size.height` into this flipped top-left space.
    pub fn convert_y_from_unflipped(&self, unflipped_y: f64) -> f64 {
        self.frame.size.height - unflipped_y
    }

    /// Converts a point from an unflipped bottom-left coordinate space into this
    /// flipped top-left coordinate space.
    pub fn convert_point_from_unflipped(&self, point: VlcPoint) -> VlcPoint {
        VlcPoint::new(point.x, self.convert_y_from_unflipped(point.y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_flipped_always_returns_true() {
        let default_view = VlcLibraryContainerDocumentView::default();
        let framed_view =
            VlcLibraryContainerDocumentView::with_frame(VlcRect::from_xywh(10.0, 20.0, 300.0, 400.0));

        assert!(VLC_LIBRARY_CONTAINER_DOCUMENT_VIEW_IS_FLIPPED);
        assert!(VlcLibraryContainerDocumentView::IS_FLIPPED);
        assert!(default_view.is_flipped());
        assert!(framed_view.is_flipped());
    }

    #[test]
    fn frame_and_bounds_initialization_and_mutation() {
        let mut view = VlcLibraryContainerDocumentView::with_frame(VlcRect::from_xywh(
            12.0, 24.0, 640.0, 480.0,
        ));
        assert_eq!(view.frame(), VlcRect::from_xywh(12.0, 24.0, 640.0, 480.0));
        assert_eq!(view.bounds(), VlcRect::from_xywh(0.0, 0.0, 640.0, 480.0));

        view.set_frame(VlcRect::from_xywh(0.0, 0.0, 800.0, 600.0));
        assert_eq!(view.frame().size, VlcSize::new(800.0, 600.0));
        assert_eq!(view.bounds().size, VlcSize::new(800.0, 600.0));

        let custom_bounds = VlcRect::from_xywh(0.0, 50.0, 800.0, 600.0);
        view.set_bounds(custom_bounds);
        assert_eq!(view.bounds(), custom_bounds);
    }

    #[test]
    fn flipped_coordinate_conversion_maps_y_from_top_left() {
        let view =
            VlcLibraryContainerDocumentView::with_frame(VlcRect::from_xywh(0.0, 0.0, 400.0, 300.0));

        assert_eq!(view.convert_y_from_unflipped(300.0), 0.0);
        assert_eq!(view.convert_y_from_unflipped(0.0), 300.0);
        assert_eq!(
            view.convert_point_from_unflipped(VlcPoint::new(42.0, 225.0)),
            VlcPoint::new(42.0, 75.0)
        );
    }
}
