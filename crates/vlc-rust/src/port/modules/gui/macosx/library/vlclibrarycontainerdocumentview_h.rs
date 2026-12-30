//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryContainerDocumentView.h`
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryContainerDocumentView.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   compatible with upstream VLC `LGPL-2.1-or-later` / `GPL-2.0-or-later` licensing.
//!
//! Upstream Objective-C header declares:
//! `@interface VLCLibraryContainerDocumentView : NSView`
//! `@end`

use std::fmt;

use crate::prelude::*;

/// Objective-C runtime class name declared in `VLCLibraryContainerDocumentView.h`.
pub const VLC_LIBRARY_CONTAINER_DOCUMENT_VIEW_CLASS: &str = "VLCLibraryContainerDocumentView";

/// Direct Objective-C superclass imported from `<Cocoa/Cocoa.h>`.
pub const VLC_LIBRARY_CONTAINER_DOCUMENT_VIEW_SUPERCLASS: &str = "NSView";

/// 2D point mirroring AppKit `NSPoint` / `CGPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcViewPoint {
    pub x: f64,
    pub y: f64,
}

impl VlcViewPoint {
    /// Creates a new point at `(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size mirroring AppKit `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcViewSize {
    pub width: f64,
    pub height: f64,
}

impl VlcViewSize {
    /// Creates a new size with `width` and `height`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns `true` if either dimension is zero or negative.
    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

/// 2D rectangle mirroring AppKit `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcViewRect {
    pub origin: VlcViewPoint,
    pub size: VlcViewSize,
}

impl VlcViewRect {
    /// Creates a rectangle from origin and size.
    pub const fn new(origin: VlcViewPoint, size: VlcViewSize) -> Self {
        Self { origin, size }
    }

    /// Creates a rectangle from explicit coordinates and dimensions.
    pub const fn from_xywh(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: VlcViewPoint::new(x, y),
            size: VlcViewSize::new(width, height),
        }
    }

    /// Returns the right-most X coordinate (`origin.x + size.width`).
    pub fn max_x(self) -> f64 {
        self.origin.x + self.size.width
    }

    /// Returns the maximum Y coordinate (`origin.y + size.height`).
    pub fn max_y(self) -> f64 {
        self.origin.y + self.size.height
    }

    /// Returns `true` if the rectangle has non-positive width or height.
    pub fn is_empty(self) -> bool {
        self.size.is_empty()
    }

    /// Returns `true` if all coordinates and dimensions are finite and dimensions are non-negative.
    pub fn is_valid(self) -> bool {
        self.origin.x.is_finite()
            && self.origin.y.is_finite()
            && self.size.width.is_finite()
            && self.size.height.is_finite()
            && self.size.width >= 0.0
            && self.size.height >= 0.0
    }

    /// Returns `true` if `point` lies within `[origin.x, max_x) x [origin.y, max_y)`.
    pub fn contains_point(self, point: VlcViewPoint) -> bool {
        !self.is_empty()
            && point.x >= self.origin.x
            && point.x < self.max_x()
            && point.y >= self.origin.y
            && point.y < self.max_y()
    }
}

/// Pure-Rust contract representing the AppKit `NSView` interface inherited by
/// `VLCLibraryContainerDocumentView`.
pub trait NsViewInterface {
    /// Returns the view's frame rectangle in its superview's coordinate system.
    fn frame(&self) -> VlcViewRect;

    /// Sets the view's frame rectangle and synchronizes bounds size.
    fn set_frame(&mut self, frame: VlcViewRect) -> VlcResult<()>;

    /// Returns the view's bounds rectangle in its own coordinate system.
    fn bounds(&self) -> VlcViewRect;

    /// Sets the view's bounds rectangle.
    fn set_bounds(&mut self, bounds: VlcViewRect) -> VlcResult<()>;

    /// Returns whether the view uses a flipped (top-left origin) coordinate system
    /// (`-[NSView isFlipped]`). Standard `NSView` defaults to `false`.
    fn is_flipped(&self) -> bool {
        false
    }

    /// Marks the view as needing layout (`needsLayout = YES`).
    fn set_needs_layout(&mut self, needs_layout: bool);

    /// Marks the view as needing display (`needsDisplay = YES`).
    fn set_needs_display(&mut self, needs_display: bool);
}

/// Pure-Rust representation of `@interface VLCLibraryContainerDocumentView : NSView`
/// declared in `modules/gui/macosx/library/VLCLibraryContainerDocumentView.h`.
///
/// Serves as a top-left-origin (`isFlipped == true`) `NSView` container used as
/// the document view inside a library `NSScrollView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryContainerDocumentView {
    frame: VlcViewRect,
    bounds: VlcViewRect,
    hidden: bool,
    needs_layout: bool,
    needs_display: bool,
    accessibility_identifier: String,
}

/// Exact Objective-C class name alias for [`VlcLibraryContainerDocumentView`].
pub type VLCLibraryContainerDocumentView = VlcLibraryContainerDocumentView;

impl Default for VlcLibraryContainerDocumentView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryContainerDocumentView {
    /// Creates a new `VlcLibraryContainerDocumentView` with a zero frame.
    pub fn new() -> Self {
        Self {
            frame: VlcViewRect::default(),
            bounds: VlcViewRect::default(),
            hidden: false,
            needs_layout: false,
            needs_display: false,
            accessibility_identifier: VLC_LIBRARY_CONTAINER_DOCUMENT_VIEW_CLASS.to_string(),
        }
    }

    /// Creates a new `VlcLibraryContainerDocumentView` initialized with `frame`.
    pub fn with_frame(frame: VlcViewRect) -> VlcResult<Self> {
        let mut view = Self::new();
        view.set_frame(frame)?;
        Ok(view)
    }

    /// Returns the Objective-C class name (`"VLCLibraryContainerDocumentView"`).
    pub const fn class_name(&self) -> &'static str {
        VLC_LIBRARY_CONTAINER_DOCUMENT_VIEW_CLASS
    }

    /// Returns the Objective-C superclass name (`"NSView"`).
    pub const fn superclass_name(&self) -> &'static str {
        VLC_LIBRARY_CONTAINER_DOCUMENT_VIEW_SUPERCLASS
    }

    /// Returns `true` if the view is currently hidden.
    pub const fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Sets whether the view is hidden.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
    }

    /// Returns whether the view currently needs a layout pass.
    pub const fn needs_layout(&self) -> bool {
        self.needs_layout
    }

    /// Returns whether the view currently needs redrawing.
    pub const fn needs_display(&self) -> bool {
        self.needs_display
    }

    /// Clears `needs_layout` if a layout pass is pending, returning `true` if layout ran.
    pub fn layout_if_needed(&mut self) -> bool {
        if self.needs_layout {
            self.needs_layout = false;
            true
        } else {
            false
        }
    }

    /// Returns the accessibility identifier associated with this view.
    pub fn accessibility_identifier(&self) -> &str {
        &self.accessibility_identifier
    }

    /// Sets the accessibility identifier for this view.
    pub fn set_accessibility_identifier(&mut self, identifier: impl Into<String>) {
        self.accessibility_identifier = identifier.into();
    }
}

impl NsViewInterface for VlcLibraryContainerDocumentView {
    fn frame(&self) -> VlcViewRect {
        self.frame
    }

    fn set_frame(&mut self, frame: VlcViewRect) -> VlcResult<()> {
        if !frame.is_valid() {
            return Err(VlcError::InvalidArg(
                "VLCLibraryContainerDocumentView frame must have finite coordinates and non-negative size"
                    .to_string(),
            ));
        }
        self.frame = frame;
        self.bounds.size = frame.size;
        self.needs_layout = true;
        self.needs_display = true;
        Ok(())
    }

    fn bounds(&self) -> VlcViewRect {
        self.bounds
    }

    fn set_bounds(&mut self, bounds: VlcViewRect) -> VlcResult<()> {
        if !bounds.is_valid() {
            return Err(VlcError::InvalidArg(
                "VLCLibraryContainerDocumentView bounds must have finite coordinates and non-negative size"
                    .to_string(),
            ));
        }
        self.bounds = bounds;
        self.needs_display = true;
        Ok(())
    }

    /// Document views in VLC's macOS library use top-left coordinates.
    fn is_flipped(&self) -> bool {
        true
    }

    fn set_needs_layout(&mut self, needs_layout: bool) {
        self.needs_layout = needs_layout;
    }

    fn set_needs_display(&mut self, needs_display: bool) {
        self.needs_display = needs_display;
    }
}

impl fmt::Display for VlcLibraryContainerDocumentView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}(frame=({}, {}, {}x{}), flipped={})",
            self.class_name(),
            self.frame.origin.x,
            self.frame.origin.y,
            self.frame.size.width,
            self.frame.size.height,
            self.is_flipped()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_metadata_and_flipped_contract() {
        let view = VLCLibraryContainerDocumentView::new();
        assert_eq!(view.class_name(), "VLCLibraryContainerDocumentView");
        assert_eq!(view.superclass_name(), "NSView");
        assert!(view.is_flipped());
        assert!(!view.is_hidden());
        assert!(!view.needs_layout());
        assert!(!view.needs_display());
        assert_eq!(
            view.accessibility_identifier(),
            "VLCLibraryContainerDocumentView"
        );
    }

    #[test]
    fn frame_and_bounds_updates_synchronize_and_mark_dirty() {
        let rect = VlcViewRect::from_xywh(10.0, 20.0, 800.0, 600.0);
        let mut view = VlcLibraryContainerDocumentView::with_frame(rect)
            .expect("valid frame should construct view");

        assert_eq!(view.frame(), rect);
        assert_eq!(view.bounds(), VlcViewRect::from_xywh(0.0, 0.0, 800.0, 600.0));
        assert!(view.needs_layout());
        assert!(view.needs_display());
        assert!(view.layout_if_needed());
        assert!(!view.layout_if_needed());

        let new_bounds = VlcViewRect::from_xywh(0.0, 40.0, 800.0, 600.0);
        view.set_bounds(new_bounds)
            .expect("valid bounds should succeed");
        assert_eq!(view.bounds(), new_bounds);
    }

    #[test]
    fn invalid_frame_or_bounds_returns_invalid_arg() {
        let bad_negative = VlcViewRect::from_xywh(0.0, 0.0, -5.0, 100.0);
        let err = VlcLibraryContainerDocumentView::with_frame(bad_negative)
            .expect_err("negative width must be rejected");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let mut view = VlcLibraryContainerDocumentView::new();
        let bad_nan = VlcViewRect::from_xywh(f64::NAN, 0.0, 100.0, 100.0);
        let err = view
            .set_bounds(bad_nan)
            .expect_err("NaN origin must be rejected");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn rect_geometry_and_visibility_helpers() {
        let rect = VlcViewRect::from_xywh(5.0, 10.0, 100.0, 50.0);
        assert_eq!(rect.max_x(), 105.0);
        assert_eq!(rect.max_y(), 60.0);
        assert!(!rect.is_empty());
        assert!(rect.contains_point(VlcViewPoint::new(5.0, 10.0)));
        assert!(!rect.contains_point(VlcViewPoint::new(105.0, 60.0)));

        let mut view = VlcLibraryContainerDocumentView::new();
        view.set_hidden(true);
        assert!(view.is_hidden());
        view.set_accessibility_identifier("custom-doc-view");
        assert_eq!(view.accessibility_identifier(), "custom-doc-view");
    }
}
