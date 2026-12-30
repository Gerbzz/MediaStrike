//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCImageView.h`.
//!
//! Upstream source: `modules/gui/macosx/views/VLCImageView.h`
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Author: Felix Paul Kühne <fkuehne # videolan -dot- org>
//!
//! License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//! preserving upstream `GPL-2.0-or-later` / `LGPL-2.1-or-later` provenance.
//!
//! Declares pure-Rust equivalents of the Cocoa/AppKit `VLCImageView` interface:
//! - [`VlcImageViewContentGravity`] (`VLCImageViewContentGravity` enum)
//! - [`VlcImageViewInterface`] (`@interface VLCImageView : NSImageView` contract)
//! - [`VlcImageView`] (stateful pure-Rust view model with content gravity,
//!   rounded-corner cropping, circular artwork radius computation, and async-ready
//!   image URL loading with placeholder fallback)

use std::fmt;

use crate::prelude::*;

/// Content gravity modes mirroring `VLCImageViewContentGravity` (`NS_ENUM(NSInteger, ...)`).
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcImageViewContentGravity {
    #[default]
    Center = 0,
    Top = 1,
    Bottom = 2,
    Left = 3,
    Right = 4,
    TopLeft = 5,
    TopRight = 6,
    BottomLeft = 7,
    BottomRight = 8,
    Resize = 9,
    ResizeAspect = 10,
    ResizeAspectFill = 11,
}

impl VlcImageViewContentGravity {
    /// Complete list of all 12 variants in upstream declaration order.
    pub const ALL: [Self; 12] = [
        Self::Center,
        Self::Top,
        Self::Bottom,
        Self::Left,
        Self::Right,
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
        Self::Resize,
        Self::ResizeAspect,
        Self::ResizeAspectFill,
    ];

    /// Converts an `NSInteger` (`isize`) raw value into a [`VlcImageViewContentGravity`].
    pub const fn from_raw(raw: isize) -> VlcResult<Self> {
        match raw {
            0 => Ok(Self::Center),
            1 => Ok(Self::Top),
            2 => Ok(Self::Bottom),
            3 => Ok(Self::Left),
            4 => Ok(Self::Right),
            5 => Ok(Self::TopLeft),
            6 => Ok(Self::TopRight),
            7 => Ok(Self::BottomLeft),
            8 => Ok(Self::BottomRight),
            9 => Ok(Self::Resize),
            10 => Ok(Self::ResizeAspect),
            11 => Ok(Self::ResizeAspectFill),
            _ => Err(VlcError::InvalidArg(String::new())),
        }
    }

    /// Returns the `NSInteger` (`isize`) discriminant value.
    pub const fn as_raw(self) -> isize {
        self as isize
    }

    /// Returns the exact upstream Objective-C enumerator name.
    pub const fn objc_name(self) -> &'static str {
        match self {
            Self::Center => "VLCImageViewContentGravityCenter",
            Self::Top => "VLCImageViewContentGravityTop",
            Self::Bottom => "VLCImageViewContentGravityBottom",
            Self::Left => "VLCImageViewContentGravityLeft",
            Self::Right => "VLCImageViewContentGravityRight",
            Self::TopLeft => "VLCImageViewContentGravityTopLeft",
            Self::TopRight => "VLCImageViewContentGravityTopRight",
            Self::BottomLeft => "VLCImageViewContentGravityBottomLeft",
            Self::BottomRight => "VLCImageViewContentGravityBottomRight",
            Self::Resize => "VLCImageViewContentGravityResize",
            Self::ResizeAspect => "VLCImageViewContentGravityResizeAspect",
            Self::ResizeAspectFill => "VLCImageViewContentGravityResizeAspectFill",
        }
    }

    /// Maps content gravity to AppKit `NSImageAlignment`.
    pub const fn image_alignment(self) -> VlcImageAlignment {
        match self {
            Self::Top => VlcImageAlignment::Top,
            Self::Bottom => VlcImageAlignment::Bottom,
            Self::Left => VlcImageAlignment::Left,
            Self::Right => VlcImageAlignment::Right,
            Self::TopLeft => VlcImageAlignment::TopLeft,
            Self::TopRight => VlcImageAlignment::TopRight,
            Self::BottomLeft => VlcImageAlignment::BottomLeft,
            Self::BottomRight => VlcImageAlignment::BottomRight,
            Self::Center | Self::Resize | Self::ResizeAspect | Self::ResizeAspectFill => {
                VlcImageAlignment::Center
            }
        }
    }

    /// Maps content gravity to AppKit `NSImageScaling`.
    pub const fn image_scaling(self) -> VlcImageScaling {
        match self {
            Self::Resize => VlcImageScaling::AxesIndependently,
            Self::ResizeAspect | Self::ResizeAspectFill => VlcImageScaling::ProportionallyUpOrDown,
            Self::Center
            | Self::Top
            | Self::Bottom
            | Self::Left
            | Self::Right
            | Self::TopLeft
            | Self::TopRight
            | Self::BottomLeft
            | Self::BottomRight => VlcImageScaling::None,
        }
    }
}

impl fmt::Display for VlcImageViewContentGravity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.objc_name())
    }
}

/// Pure-Rust mirror of AppKit `NSImageAlignment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcImageAlignment {
    #[default]
    Center,
    Top,
    TopLeft,
    TopRight,
    Left,
    Bottom,
    BottomLeft,
    BottomRight,
    Right,
}

/// Pure-Rust mirror of AppKit `NSImageScaling`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcImageScaling {
    ProportionallyDown,
    AxesIndependently,
    #[default]
    None,
    ProportionallyUpOrDown,
}

/// Pure-Rust mirror of AppKit `NSImageFrameStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcImageFrameStyle {
    #[default]
    None,
    Photo,
    GrayBezel,
    Groove,
    Button,
}

/// 2D point matching AppKit `NSPoint` / `CGPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcPoint {
    pub x: f64,
    pub y: f64,
}

impl VlcPoint {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size matching AppKit `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcSize {
    pub width: f64,
    pub height: f64,
}

impl VlcSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub fn is_valid_positive(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }
}

/// 2D rectangle matching AppKit `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcRect {
    pub origin: VlcPoint,
    pub size: VlcSize,
}

impl VlcRect {
    pub const ZERO: Self = Self {
        origin: VlcPoint::ZERO,
        size: VlcSize::ZERO,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: VlcPoint::new(x, y),
            size: VlcSize::new(width, height),
        }
    }
}

/// Non-empty URL descriptor mirroring `NSURL * _Nonnull` in `setImageURL:placeholderImage:`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcImageUrl(String);

impl VlcImageUrl {
    /// Parses and validates an image URL string (rejects empty/whitespace-only inputs).
    pub fn new(raw: impl Into<String>) -> VlcResult<Self> {
        let s = raw.into();
        if s.trim().is_empty() {
            return Err(VlcError::InvalidArg("image URL must not be empty".into()));
        }
        Ok(Self(s))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for VlcImageUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Pure-Rust representation of `NSImage` for `VLCImageView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcImage {
    pub name: Option<String>,
    pub size: VlcSize,
    pub rgba_pixels: Vec<u8>,
}

impl VlcImage {
    /// Creates a named placeholder or asset image with logical dimensions.
    pub fn named(name: impl Into<String>, size: VlcSize) -> Self {
        Self {
            name: Some(name.into()),
            size,
            rgba_pixels: Vec::new(),
        }
    }

    /// Creates an image from explicit RGBA8 pixels.
    pub fn from_rgba(width: usize, height: usize, rgba_pixels: Vec<u8>) -> VlcResult<Self> {
        let expected = width
            .checked_mul(height)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| VlcError::InvalidArg("image dimensions overflow".into()))?;
        if rgba_pixels.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "expected {expected} RGBA bytes, got {}",
                rgba_pixels.len()
            )));
        }
        Ok(Self {
            name: None,
            size: VlcSize::new(width as f64, height as f64),
            rgba_pixels,
        })
    }
}

/// UI metrics governing rounded-corner cropping and border thickness.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcImageViewMetrics {
    pub corner_radius: f64,
    pub border_thickness: f64,
}

impl Default for VlcImageViewMetrics {
    fn default() -> Self {
        Self {
            corner_radius: 5.0,
            border_thickness: 1.0,
        }
    }
}

/// Backing CALayer visual state mirrored from `NSView.layer`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcImageLayerState {
    pub masks_to_bounds: bool,
    pub corner_radius: f64,
    pub border_width: f64,
}

/// Source and destination rectangles computed for drawing an image into view bounds.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcImageDrawGeometry {
    pub source_rect: VlcRect,
    pub dest_rect: VlcRect,
}

/// Trait capturing the public Objective-C interface of `VLCImageView` (`VLCImageView.h`).
pub trait VlcImageViewInterface {
    fn content_gravity(&self) -> VlcImageViewContentGravity;
    fn set_content_gravity(&mut self, content_gravity: VlcImageViewContentGravity);

    fn crops_images_to_rounded_corners(&self) -> bool;
    fn set_crops_images_to_rounded_corners(&mut self, crops: bool);

    fn circular_artwork(&self) -> bool;
    fn set_circular_artwork(&mut self, circular: bool);

    fn set_image_url(&mut self, url: &VlcImageUrl, placeholder: Option<VlcImage>);
}

/// Pure-Rust view model for `@interface VLCImageView : NSImageView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcImageView {
    bounds: VlcRect,
    image: Option<VlcImage>,
    placeholder_image: Option<VlcImage>,
    current_artwork_url: Option<VlcImageUrl>,
    content_gravity: VlcImageViewContentGravity,
    crops_images_to_rounded_corners: bool,
    circular_artwork: bool,
    image_frame_style: VlcImageFrameStyle,
    image_alignment: VlcImageAlignment,
    image_scaling: VlcImageScaling,
    editable: bool,
    wants_layer: bool,
    needs_layout: bool,
    needs_display: bool,
    metrics: VlcImageViewMetrics,
    layer: VlcImageLayerState,
}

impl Default for VlcImageView {
    fn default() -> Self {
        Self::with_frame(VlcRect::ZERO)
    }
}

impl VlcImageView {
    /// Initializes a `VlcImageView` with the specified frame rectangle (`initWithFrame:`).
    pub fn with_frame(frame_rect: VlcRect) -> Self {
        let mut view = Self {
            bounds: VlcRect::new(0.0, 0.0, frame_rect.size.width, frame_rect.size.height),
            image: None,
            placeholder_image: None,
            current_artwork_url: None,
            content_gravity: VlcImageViewContentGravity::Center,
            crops_images_to_rounded_corners: false,
            circular_artwork: false,
            image_frame_style: VlcImageFrameStyle::None,
            image_alignment: VlcImageAlignment::Center,
            image_scaling: VlcImageScaling::None,
            editable: false,
            wants_layer: true,
            needs_layout: false,
            needs_display: false,
            metrics: VlcImageViewMetrics::default(),
            layer: VlcImageLayerState::default(),
        };
        view.setup();
        view
    }

    fn setup(&mut self) {
        self.image_frame_style = VlcImageFrameStyle::None;
        self.editable = false;
        self.wants_layer = true;
        self.set_crops_images_to_rounded_corners(true);
        self.set_content_gravity(VlcImageViewContentGravity::ResizeAspectFill);
    }

    pub fn bounds(&self) -> VlcRect {
        self.bounds
    }

    pub fn set_bounds(&mut self, bounds: VlcRect) {
        self.bounds = bounds;
        self.needs_layout = true;
        self.needs_display = true;
    }

    pub fn image(&self) -> Option<&VlcImage> {
        self.image.as_ref()
    }

    pub fn set_image(&mut self, image: Option<VlcImage>) {
        self.image = image;
        self.needs_display = true;
    }

    pub fn current_artwork_url(&self) -> Option<&VlcImageUrl> {
        self.current_artwork_url.as_ref()
    }

    pub fn image_frame_style(&self) -> VlcImageFrameStyle {
        self.image_frame_style
    }

    pub fn image_alignment(&self) -> VlcImageAlignment {
        self.image_alignment
    }

    pub fn image_scaling(&self) -> VlcImageScaling {
        self.image_scaling
    }

    pub fn is_editable(&self) -> bool {
        self.editable
    }

    pub fn wants_layer(&self) -> bool {
        self.wants_layer
    }

    pub fn needs_layout(&self) -> bool {
        self.needs_layout
    }

    pub fn needs_display(&self) -> bool {
        self.needs_display
    }

    pub fn layer(&self) -> VlcImageLayerState {
        self.layer
    }

    pub fn metrics(&self) -> VlcImageViewMetrics {
        self.metrics
    }

    pub fn set_metrics(&mut self, metrics: VlcImageViewMetrics) {
        self.metrics = metrics;
        if self.crops_images_to_rounded_corners {
            self.layer.border_width = metrics.border_thickness;
            if !self.circular_artwork {
                self.layer.corner_radius = metrics.corner_radius;
            }
        }
        self.needs_layout = true;
    }

    /// Performs layout pass (`layout`), updating circular corner radius when enabled.
    pub fn layout(&mut self) {
        if self.circular_artwork && self.crops_images_to_rounded_corners {
            let min_dim = self.bounds.size.width.min(self.bounds.size.height);
            self.layer.corner_radius = if min_dim.is_finite() && min_dim > 0.0 {
                min_dim / 2.0
            } else {
                0.0
            };
        }
        self.needs_layout = false;
    }

    /// Sets the image URL with a placeholder and invokes a synchronous loader callback.
    ///
    /// If `url` matches `current_artwork_url`, the request is ignored without resetting
    /// the current image. Otherwise the placeholder is installed immediately, the loader
    /// runs, and the loaded image (or placeholder on `None`) becomes active.
    pub fn set_image_url_with_loader<F>(
        &mut self,
        url: &VlcImageUrl,
        placeholder: Option<VlcImage>,
        loader: F,
    ) -> VlcResult<()>
    where
        F: FnOnce(&VlcImageUrl) -> VlcResult<Option<VlcImage>>,
    {
        if self.current_artwork_url.as_ref() == Some(url) {
            return Ok(());
        }
        self.set_image_url(url, placeholder.clone());
        match loader(url)? {
            Some(downloaded) => {
                self.complete_image_load(url, Some(downloaded));
            }
            None => {
                self.complete_image_load(url, placeholder);
            }
        }
        Ok(())
    }

    /// Applies an asynchronously downloaded image if `url` is still the active artwork URL.
    pub fn complete_image_load(&mut self, url: &VlcImageUrl, downloaded: Option<VlcImage>) {
        if self.current_artwork_url.as_ref() != Some(url) {
            return;
        }
        self.image = downloaded.or_else(|| self.placeholder_image.clone());
        self.needs_display = true;
    }

    /// Computes source and destination draw rectangles for the current image and `content_gravity`.
    pub fn compute_draw_geometry(&self) -> Option<VlcImageDrawGeometry> {
        let image = self.image.as_ref()?;
        let img_size = image.size;
        let view_size = self.bounds.size;
        if !img_size.is_valid_positive() || !view_size.is_valid_positive() {
            return None;
        }

        let full_source = VlcRect::new(0.0, 0.0, img_size.width, img_size.height);
        let full_dest = VlcRect::new(0.0, 0.0, view_size.width, view_size.height);

        match self.content_gravity {
            VlcImageViewContentGravity::ResizeAspectFill => {
                let image_aspect = img_size.width / img_size.height;
                let view_aspect = view_size.width / view_size.height;
                let mut source_rect = full_source;
                if image_aspect > view_aspect {
                    let source_width = img_size.height * view_aspect;
                    source_rect.origin.x = (img_size.width - source_width) / 2.0;
                    source_rect.size.width = source_width;
                } else if image_aspect < view_aspect {
                    let source_height = img_size.width / view_aspect;
                    source_rect.origin.y = (img_size.height - source_height) / 2.0;
                    source_rect.size.height = source_height;
                }
                Some(VlcImageDrawGeometry {
                    source_rect,
                    dest_rect: full_dest,
                })
            }
            VlcImageViewContentGravity::Resize => Some(VlcImageDrawGeometry {
                source_rect: full_source,
                dest_rect: full_dest,
            }),
            VlcImageViewContentGravity::ResizeAspect => {
                let scale =
                    (view_size.width / img_size.width).min(view_size.height / img_size.height);
                let w = img_size.width * scale;
                let h = img_size.height * scale;
                let x = (view_size.width - w) / 2.0;
                let y = (view_size.height - h) / 2.0;
                Some(VlcImageDrawGeometry {
                    source_rect: full_source,
                    dest_rect: VlcRect::new(x, y, w, h),
                })
            }
            gravity => {
                let (x, y) = match gravity.image_alignment() {
                    VlcImageAlignment::Center => (
                        (view_size.width - img_size.width) / 2.0,
                        (view_size.height - img_size.height) / 2.0,
                    ),
                    VlcImageAlignment::Top => (
                        (view_size.width - img_size.width) / 2.0,
                        view_size.height - img_size.height,
                    ),
                    VlcImageAlignment::Bottom => ((view_size.width - img_size.width) / 2.0, 0.0),
                    VlcImageAlignment::Left => (0.0, (view_size.height - img_size.height) / 2.0),
                    VlcImageAlignment::Right => (
                        view_size.width - img_size.width,
                        (view_size.height - img_size.height) / 2.0,
                    ),
                    VlcImageAlignment::TopLeft => (0.0, view_size.height - img_size.height),
                    VlcImageAlignment::TopRight => (
                        view_size.width - img_size.width,
                        view_size.height - img_size.height,
                    ),
                    VlcImageAlignment::BottomLeft => (0.0, 0.0),
                    VlcImageAlignment::BottomRight => (view_size.width - img_size.width, 0.0),
                };
                Some(VlcImageDrawGeometry {
                    source_rect: full_source,
                    dest_rect: VlcRect::new(x, y, img_size.width, img_size.height),
                })
            }
        }
    }
}

impl VlcImageViewInterface for VlcImageView {
    fn content_gravity(&self) -> VlcImageViewContentGravity {
        self.content_gravity
    }

    fn set_content_gravity(&mut self, content_gravity: VlcImageViewContentGravity) {
        if self.content_gravity == content_gravity {
            return;
        }
        self.content_gravity = content_gravity;
        self.needs_display = true;
        self.image_alignment = content_gravity.image_alignment();
        self.image_scaling = content_gravity.image_scaling();
    }

    fn crops_images_to_rounded_corners(&self) -> bool {
        self.layer.masks_to_bounds
    }

    fn set_crops_images_to_rounded_corners(&mut self, crops: bool) {
        self.crops_images_to_rounded_corners = crops;
        self.layer.masks_to_bounds = crops;
        self.layer.corner_radius = if crops {
            self.metrics.corner_radius
        } else {
            0.0
        };
        self.layer.border_width = if crops {
            self.metrics.border_thickness
        } else {
            0.0
        };
        if crops && self.circular_artwork {
            self.needs_layout = true;
        }
    }

    fn circular_artwork(&self) -> bool {
        self.circular_artwork
    }

    fn set_circular_artwork(&mut self, circular: bool) {
        if self.circular_artwork == circular {
            return;
        }
        self.circular_artwork = circular;
        if !circular {
            self.layer.corner_radius = if self.crops_images_to_rounded_corners() {
                self.metrics.corner_radius
            } else {
                0.0
            };
        }
        self.needs_layout = true;
    }

    fn set_image_url(&mut self, url: &VlcImageUrl, placeholder: Option<VlcImage>) {
        if self.current_artwork_url.as_ref() == Some(url) {
            return;
        }
        self.current_artwork_url = Some(url.clone());
        self.placeholder_image = placeholder.clone();
        self.image = placeholder;
        self.needs_display = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn test_content_gravity_enum_roundtrip_and_mappings() {
        assert_eq!(VlcImageViewContentGravity::ALL.len(), 12);
        for (idx, &gravity) in VlcImageViewContentGravity::ALL.iter().enumerate() {
            assert_eq!(gravity.as_raw(), idx as isize);
            assert_eq!(
                VlcImageViewContentGravity::from_raw(idx as isize),
                Ok(gravity)
            );
            assert!(!gravity.objc_name().is_empty());
        }
        assert!(VlcImageViewContentGravity::from_raw(-1).is_err());
        assert!(VlcImageViewContentGravity::from_raw(12).is_err());

        assert_eq!(
            VlcImageViewContentGravity::TopLeft.image_alignment(),
            VlcImageAlignment::TopLeft
        );
        assert_eq!(
            VlcImageViewContentGravity::TopLeft.image_scaling(),
            VlcImageScaling::None
        );
        assert_eq!(
            VlcImageViewContentGravity::Resize.image_scaling(),
            VlcImageScaling::AxesIndependently
        );
        assert_eq!(
            VlcImageViewContentGravity::ResizeAspectFill.image_scaling(),
            VlcImageScaling::ProportionallyUpOrDown
        );
    }

    #[test]
    fn test_rounded_corners_and_circular_artwork_layout() {
        let mut view = VlcImageView::with_frame(VlcRect::new(0.0, 0.0, 120.0, 80.0));
        assert!(view.crops_images_to_rounded_corners());
        assert_eq!(
            view.content_gravity(),
            VlcImageViewContentGravity::ResizeAspectFill
        );
        assert!(approx_eq(view.layer().corner_radius, 5.0));
        assert!(approx_eq(view.layer().border_width, 1.0));

        view.set_circular_artwork(true);
        assert!(view.needs_layout());
        view.layout();
        assert!(!view.needs_layout());
        assert!(approx_eq(view.layer().corner_radius, 40.0));

        view.set_circular_artwork(false);
        assert!(approx_eq(view.layer().corner_radius, 5.0));

        view.set_crops_images_to_rounded_corners(false);
        assert!(!view.crops_images_to_rounded_corners());
        assert!(approx_eq(view.layer().corner_radius, 0.0));
        assert!(approx_eq(view.layer().border_width, 0.0));
    }

    #[test]
    fn test_set_image_url_placeholder_and_completion() {
        let mut view = VlcImageView::default();
        let placeholder = VlcImage::named("noart.png", VlcSize::new(64.0, 64.0));
        let downloaded = VlcImage::named("cover.jpg", VlcSize::new(512.0, 512.0));
        let url1 = VlcImageUrl::new("https://example.org/art1.jpg").expect("valid URL");
        let url2 = VlcImageUrl::new("https://example.org/art2.jpg").expect("valid URL");

        assert!(VlcImageUrl::new("   ").is_err());

        view.set_image_url(&url1, Some(placeholder.clone()));
        assert_eq!(view.image(), Some(&placeholder));
        assert_eq!(view.current_artwork_url(), Some(&url1));

        // Duplicate URL does not overwrite already-loaded artwork.
        view.complete_image_load(&url1, Some(downloaded.clone()));
        assert_eq!(view.image(), Some(&downloaded));
        view.set_image_url(&url1, Some(placeholder.clone()));
        assert_eq!(view.image(), Some(&downloaded));

        // Stale URL completion is ignored after switching to url2.
        view.set_image_url_with_loader(&url2, Some(placeholder.clone()), |_| Ok(None))
            .expect("loader succeeds");
        assert_eq!(view.image(), Some(&placeholder));
        view.complete_image_load(&url1, Some(downloaded));
        assert_eq!(view.image(), Some(&placeholder));
    }

    #[test]
    fn test_aspect_fill_and_aspect_fit_draw_geometry() {
        let mut view = VlcImageView::with_frame(VlcRect::new(0.0, 0.0, 100.0, 100.0));
        view.set_image(Some(VlcImage::named(
            "wide.png",
            VlcSize::new(200.0, 100.0),
        )));

        let fill = view.compute_draw_geometry().expect("valid geometry");
        assert!(approx_eq(fill.source_rect.origin.x, 50.0));
        assert!(approx_eq(fill.source_rect.origin.y, 0.0));
        assert!(approx_eq(fill.source_rect.size.width, 100.0));
        assert!(approx_eq(fill.source_rect.size.height, 100.0));
        assert_eq!(fill.dest_rect, VlcRect::new(0.0, 0.0, 100.0, 100.0));

        view.set_content_gravity(VlcImageViewContentGravity::ResizeAspect);
        let fit = view.compute_draw_geometry().expect("valid geometry");
        assert_eq!(fit.source_rect, VlcRect::new(0.0, 0.0, 200.0, 100.0));
        assert_eq!(fit.dest_rect, VlcRect::new(0.0, 25.0, 100.0, 50.0));
    }
}
