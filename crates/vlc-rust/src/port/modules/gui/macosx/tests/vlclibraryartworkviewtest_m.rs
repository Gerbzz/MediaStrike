//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryArtworkViewTest.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/tests/VLCLibraryArtworkViewTest.m`
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (Copyright (C) 2026 VLC authors and VideoLAN)
//!
//! Models the layout, corner-radius / circular-cropping state machine, and
//! intrinsic-content-size semantics tested by `VLCLibraryArtworkViewTest`
//! alongside the supporting `VLCImageView`, `VLCLibraryContainerArtworkView`,
//! and `VLCUIUnits` primitives used by the test suite.

#[allow(unused_imports)]
use crate::prelude::*;

/// Standard AppKit `NSViewNoIntrinsicMetric` sentinel (`-1.0`).
pub const NS_VIEW_NO_INTRINSIC_METRIC: f64 = -1.0;

/// Default rounded-corner radius from `VLCUIUnits.cornerRadius` (`4.0` pt).
pub const VLC_UI_UNITS_CORNER_RADIUS: f64 = 4.0;

/// Default subtle border width from `VLCUIUnits.borderThickness` (`1.0` pt).
pub const VLC_UI_UNITS_BORDER_THICKNESS: f64 = 1.0;

/// 2D point mirroring AppKit `NSPoint` / `CGPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D dimensions mirroring AppKit `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle mirroring AppKit `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    /// Mirrors `NSWidth(rect)`.
    pub const fn width(self) -> f64 {
        self.size.width
    }

    /// Mirrors `NSHeight(rect)`.
    pub const fn height(self) -> f64 {
        self.size.height
    }
}

/// Content-gravity options mirroring `VLCImageViewContentGravity`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcImageViewContentGravity {
    Center,
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Resize,
    ResizeAspect,
    #[default]
    ResizeAspectFill,
}

/// Minimal image descriptor mirroring `NSImage` size metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageAsset {
    pub size: Size,
}

impl ImageAsset {
    pub const fn with_size(size: Size) -> Self {
        Self { size }
    }
}

/// Layer properties mirroring `CALayer` attributes manipulated by `VLCImageView`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LayerState {
    pub masks_to_bounds: bool,
    pub corner_radius: f64,
    pub border_width: f64,
}

/// Pure-Rust model of `VLCImageView` layout and corner-cropping behavior.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcImageView {
    frame: Rect,
    bounds: Rect,
    layer: LayerState,
    crops_images_to_rounded_corners: bool,
    circular_artwork: bool,
    content_gravity: VlcImageViewContentGravity,
    image: Option<ImageAsset>,
    needs_layout: bool,
}

impl Default for VlcImageView {
    fn default() -> Self {
        Self::init_with_frame(Rect::default())
    }
}

impl VlcImageView {
    /// Mirrors `-[VLCImageView initWithFrame:]`.
    pub fn init_with_frame(frame: Rect) -> Self {
        let mut view = Self {
            frame,
            bounds: Rect::new(0.0, 0.0, frame.width(), frame.height()),
            layer: LayerState::default(),
            crops_images_to_rounded_corners: false,
            circular_artwork: false,
            content_gravity: VlcImageViewContentGravity::ResizeAspectFill,
            image: None,
            needs_layout: true,
        };
        view.setup();
        view
    }

    fn setup(&mut self) {
        self.set_crops_images_to_rounded_corners(true);
        self.content_gravity = VlcImageViewContentGravity::ResizeAspectFill;
    }

    /// Current view frame in superview coordinates.
    pub const fn frame(&self) -> Rect {
        self.frame
    }

    /// Updates `frame` and `bounds` and marks layout dirty (`needsLayout = YES`).
    pub fn set_frame(&mut self, frame: Rect) {
        self.frame = frame;
        self.bounds = Rect::new(0.0, 0.0, frame.width(), frame.height());
        self.needs_layout = true;
    }

    /// Current view bounds (`origin = (0, 0)`).
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Backing layer state (`masksToBounds`, `cornerRadius`, `borderWidth`).
    pub const fn layer(&self) -> &LayerState {
        &self.layer
    }

    /// Mirrors `-[VLCImageView cropsImagesToRoundedCorners]`.
    pub const fn crops_images_to_rounded_corners(&self) -> bool {
        self.layer.masks_to_bounds
    }

    /// Mirrors `-[VLCImageView setCropsImagesToRoundedCorners:]`.
    pub fn set_crops_images_to_rounded_corners(&mut self, enabled: bool) {
        self.crops_images_to_rounded_corners = enabled;
        self.layer.masks_to_bounds = enabled;
        self.layer.corner_radius = if enabled {
            VLC_UI_UNITS_CORNER_RADIUS
        } else {
            0.0
        };
        self.layer.border_width = if enabled {
            VLC_UI_UNITS_BORDER_THICKNESS
        } else {
            0.0
        };
    }

    /// Mirrors `-[VLCImageView circularArtwork]`.
    pub const fn circular_artwork(&self) -> bool {
        self.circular_artwork
    }

    /// Mirrors `-[VLCImageView setCircularArtwork:]`.
    pub fn set_circular_artwork(&mut self, circular_artwork: bool) {
        if self.circular_artwork == circular_artwork {
            return;
        }
        self.circular_artwork = circular_artwork;
        if !circular_artwork {
            self.layer.corner_radius = if self.crops_images_to_rounded_corners() {
                VLC_UI_UNITS_CORNER_RADIUS
            } else {
                0.0
            };
        }
        self.needs_layout = true;
    }

    /// Current content gravity.
    pub const fn content_gravity(&self) -> VlcImageViewContentGravity {
        self.content_gravity
    }

    /// Updates content gravity.
    pub fn set_content_gravity(&mut self, content_gravity: VlcImageViewContentGravity) {
        self.content_gravity = content_gravity;
    }

    /// Currently assigned image, if any.
    pub const fn image(&self) -> Option<&ImageAsset> {
        self.image.as_ref()
    }

    /// Assigns the displayed image.
    pub fn set_image(&mut self, image: Option<ImageAsset>) {
        self.image = image;
    }

    /// Mirrors `-[NSView layoutSubtreeIfNeeded]` + `-[VLCImageView layout]`.
    pub fn layout_subtree_if_needed(&mut self) {
        if !self.needs_layout {
            return;
        }
        if self.circular_artwork && self.crops_images_to_rounded_corners() {
            let shorter_edge = self.bounds.width().min(self.bounds.height()).max(0.0);
            self.layer.corner_radius = shorter_edge / 2.0;
        }
        self.needs_layout = false;
    }

    /// Mirrors `NSImageView` intrinsic content size: image size when present,
    /// otherwise `NSViewNoIntrinsicMetric` on both axes.
    pub fn intrinsic_content_size(&self) -> Size {
        match &self.image {
            Some(img) => img.size,
            None => Size::new(NS_VIEW_NO_INTRINSIC_METRIC, NS_VIEW_NO_INTRINSIC_METRIC),
        }
    }
}

/// Pure-Rust model of `VLCLibraryContainerArtworkView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryContainerArtworkView {
    base: VlcImageView,
}

impl VlcLibraryContainerArtworkView {
    /// Mirrors `[[VLCLibraryContainerArtworkView alloc] init]`.
    pub fn new() -> Self {
        Self {
            base: VlcImageView::init_with_frame(Rect::default()),
        }
    }

    /// Access the underlying `VlcImageView`.
    pub const fn as_image_view(&self) -> &VlcImageView {
        &self.base
    }

    /// Mutably access the underlying `VlcImageView`.
    pub fn as_image_view_mut(&mut self) -> &mut VlcImageView {
        &mut self.base
    }

    /// Assigns the container artwork image.
    pub fn set_image(&mut self, image: Option<ImageAsset>) {
        self.base.set_image(image);
    }

    /// Currently assigned container artwork image.
    pub const fn image(&self) -> Option<&ImageAsset> {
        self.base.image()
    }

    /// Mirrors `-[VLCLibraryContainerArtworkView intrinsicContentSize]`:
    /// adjacent text and controls determine the artwork size, so intrinsic
    /// content size remains `NSViewNoIntrinsicMetric` regardless of image size.
    pub const fn intrinsic_content_size(&self) -> Size {
        Size::new(NS_VIEW_NO_INTRINSIC_METRIC, NS_VIEW_NO_INTRINSIC_METRIC)
    }
}

/// Executable specification mirroring the `VLCLibraryArtworkViewTest` XCTest suite.
#[derive(Debug, Default)]
pub struct VlcLibraryArtworkViewTest;

impl VlcLibraryArtworkViewTest {
    /// Mirrors `-[VLCLibraryArtworkViewTest testCircularCropUsesHalfTheShorterEdgeAfterResize]`.
    pub fn test_circular_crop_uses_half_the_shorter_edge_after_resize(&self) -> VlcResult<()> {
        let landscape_frame = Rect::new(0.0, 0.0, 160.0, 120.0);
        let portrait_frame = Rect::new(0.0, 0.0, 90.0, 135.0);
        let mut view = VlcImageView::init_with_frame(landscape_frame);

        // Artist cards enable circular cropping on the image view.
        view.set_circular_artwork(true);
        view.layout_subtree_if_needed();

        if !view.layer().masks_to_bounds {
            return Err(VlcError::Generic(
                "expected layer.masks_to_bounds to be true".to_string(),
            ));
        }
        if (view.layer().corner_radius - landscape_frame.height() / 2.0).abs() > f64::EPSILON {
            return Err(VlcError::Generic(
                "expected circular corner radius to match half landscape height".to_string(),
            ));
        }

        view.set_frame(portrait_frame);
        view.layout_subtree_if_needed();

        if (view.layer().corner_radius - portrait_frame.width() / 2.0).abs() > f64::EPSILON {
            return Err(VlcError::Generic(
                "expected circular corner radius to match half portrait width".to_string(),
            ));
        }

        Ok(())
    }

    /// Mirrors `-[VLCLibraryArtworkViewTest testTurningOffCircularCropRestoresRoundedCorners]`.
    pub fn test_turning_off_circular_crop_restores_rounded_corners(&self) -> VlcResult<()> {
        let mut view = VlcImageView::init_with_frame(Rect::new(0.0, 0.0, 120.0, 120.0));
        view.set_circular_artwork(true);
        view.layout_subtree_if_needed();

        if view.layer().corner_radius <= VLC_UI_UNITS_CORNER_RADIUS {
            return Err(VlcError::Generic(
                "expected circular corner radius to exceed VLCUIUnits.cornerRadius".to_string(),
            ));
        }

        // Simulate reusing the image view from an artist card for an album.
        view.set_circular_artwork(false);
        view.set_frame(Rect::new(0.0, 0.0, 200.0, 100.0));
        view.layout_subtree_if_needed();

        if !view.layer().masks_to_bounds {
            return Err(VlcError::Generic(
                "expected layer.masks_to_bounds to remain true".to_string(),
            ));
        }
        if (view.layer().corner_radius - VLC_UI_UNITS_CORNER_RADIUS).abs() > f64::EPSILON {
            return Err(VlcError::Generic(
                "expected corner radius to be restored to VLCUIUnits.cornerRadius".to_string(),
            ));
        }

        Ok(())
    }

    /// Mirrors `-[VLCLibraryArtworkViewTest testLoadingArtworkDoesNotSetTheHeaderArtworkSize]`.
    pub fn test_loading_artwork_does_not_set_the_header_artwork_size(&self) -> VlcResult<()> {
        let mut artwork = VlcLibraryContainerArtworkView::new();
        let initial = artwork.intrinsic_content_size();
        if (initial.width - NS_VIEW_NO_INTRINSIC_METRIC).abs() > f64::EPSILON
            || (initial.height - NS_VIEW_NO_INTRINSIC_METRIC).abs() > f64::EPSILON
        {
            return Err(VlcError::Generic(
                "expected initial intrinsicContentSize to be NSViewNoIntrinsicMetric".to_string(),
            ));
        }

        artwork.set_image(Some(ImageAsset::with_size(Size::new(2048.0, 1024.0))));

        let loaded = artwork.intrinsic_content_size();
        if (loaded.width - NS_VIEW_NO_INTRINSIC_METRIC).abs() > f64::EPSILON
            || (loaded.height - NS_VIEW_NO_INTRINSIC_METRIC).abs() > f64::EPSILON
        {
            return Err(VlcError::Generic(
                "expected loaded intrinsicContentSize to remain NSViewNoIntrinsicMetric"
                    .to_string(),
            ));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circular_crop_uses_half_the_shorter_edge_after_resize() {
        let suite = VlcLibraryArtworkViewTest;
        assert_eq!(
            suite.test_circular_crop_uses_half_the_shorter_edge_after_resize(),
            Ok(())
        );
    }

    #[test]
    fn turning_off_circular_crop_restores_rounded_corners() {
        let suite = VlcLibraryArtworkViewTest;
        assert_eq!(
            suite.test_turning_off_circular_crop_restores_rounded_corners(),
            Ok(())
        );
    }

    #[test]
    fn loading_artwork_does_not_set_the_header_artwork_size() {
        let suite = VlcLibraryArtworkViewTest;
        assert_eq!(
            suite.test_loading_artwork_does_not_set_the_header_artwork_size(),
            Ok(())
        );
    }

    #[test]
    fn disabling_rounded_corners_suppresses_circular_crop_radius() {
        let mut view = VlcImageView::init_with_frame(Rect::new(0.0, 0.0, 100.0, 80.0));
        view.set_crops_images_to_rounded_corners(false);
        view.set_circular_artwork(true);
        view.layout_subtree_if_needed();

        assert!(!view.layer().masks_to_bounds);
        assert_eq!(view.layer().corner_radius, 0.0);
        assert_eq!(view.layer().border_width, 0.0);
    }
}
