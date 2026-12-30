//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCImageView.m`
//! (with public interface declarations from `VLCImageView.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCImageView.m`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Author: Felix Paul Kühne
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later codebase)

#[allow(unused_imports)]
use crate::prelude::*;

/// Default corner radius from `VLCUIUnits.cornerRadius` (`4.`).
pub const VLC_UI_CORNER_RADIUS: f64 = 4.0;

/// Default border thickness from `VLCUIUnits.borderThickness` (`1.`).
pub const VLC_UI_BORDER_THICKNESS: f64 = 1.0;

/// Subtle light-appearance border color (`NSColor.VLCLightSubtleBorderColor`: calibrated white `0.85`, alpha `1.0`).
pub const VLC_LIGHT_SUBTLE_BORDER_COLOR: RgbaColor = RgbaColor::from_calibrated_white(0.85, 1.0);

/// Subtle dark-appearance border color (`NSColor.VLCDarkSubtleBorderColor`: calibrated white `0.3`, alpha `1.0`).
pub const VLC_DARK_SUBTLE_BORDER_COLOR: RgbaColor = RgbaColor::from_calibrated_white(0.3, 1.0);

/// Content gravity modes matching `VLCImageViewContentGravity` in `VLCImageView.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcImageViewContentGravity {
    #[default]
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
    ResizeAspectFill,
}

/// Frame style matching AppKit `NSImageFrameStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ImageFrameStyle {
    #[default]
    None,
    Photo,
    GrayBezel,
    Groove,
    Button,
}

/// Image alignment matching AppKit `NSImageAlignment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ImageAlignment {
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

/// Image scaling mode matching AppKit `NSImageScaling`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ImageScaling {
    #[default]
    ProportionallyDown,
    AxesIndependently,
    None,
    ProportionallyUpOrDown,
}

/// Compositing operation matching AppKit `NSCompositingOperation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CompositingOperation {
    #[default]
    SourceOver,
}

/// Image interpolation hint matching AppKit `NSImageInterpolation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ImageInterpolation {
    #[default]
    Default,
    None,
    Low,
    Medium,
    High,
}

/// 2D point (`NSPoint`).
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

/// 2D size (`NSSize`).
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

/// 2D rectangle (`NSRect`), matching `NSMakeRect` / `NSWidth` / `NSHeight`.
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

    pub const fn zero() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0)
    }

    pub const fn width(self) -> f64 {
        self.size.width
    }

    pub const fn height(self) -> f64 {
        self.size.height
    }
}

/// RGBA color representation matching `NSColor` / `CGColor` values used by `VLCImageView`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct RgbaColor {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl RgbaColor {
    pub const fn new(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self { r, g, b, a }
    }

    pub const fn from_calibrated_white(white: f64, alpha: f64) -> Self {
        Self {
            r: white,
            g: white,
            b: white,
            a: alpha,
        }
    }
}

/// Backing `CALayer` visual properties mutated by `VLCImageView`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LayerState {
    pub masks_to_bounds: bool,
    pub corner_radius: f64,
    pub border_width: f64,
    pub border_color: Option<RgbaColor>,
}

/// Pure-Rust image descriptor representing an `NSImage` instance.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageAsset {
    pub size: Size,
    pub source_url: Option<String>,
    pub data: Vec<u8>,
}

impl ImageAsset {
    pub fn new(width: f64, height: f64) -> Self {
        Self {
            size: Size::new(width, height),
            source_url: None,
            data: Vec::new(),
        }
    }

    pub fn with_url_and_data(width: f64, height: f64, url: impl Into<String>, data: Vec<u8>) -> Self {
        Self {
            size: Size::new(width, height),
            source_url: Some(url.into()),
            data,
        }
    }
}

/// Captured draw parameters produced by `VlcImageView::draw_rect` for aspect-fill rendering.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct DrawCommand {
    pub dest_rect: Rect,
    pub source_rect: Rect,
    pub operation: CompositingOperation,
    pub fraction: f64,
    pub respect_flipped: bool,
    pub interpolation: ImageInterpolation,
}

/// Result of `VlcImageView::draw_rect`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DrawAction {
    /// Delegates to `[super drawRect:dirtyRect]`.
    SuperDrawRect(Rect),
    /// Early return when image or view dimensions are non-positive.
    NoOp,
    /// Draws the cropped image into `bounds` using high-interpolation source-over compositing.
    DrawImage(DrawCommand),
}

/// Pending asynchronous artwork fetch descriptor emitted by `VlcImageView::set_image_url`.
#[derive(Debug, Clone, PartialEq)]
pub struct ArtworkLoadRequest {
    pub url: String,
    pub placeholder: Option<ImageAsset>,
}

/// Computes the centered crop rectangle in image coordinates for `VLCImageViewContentGravityResizeAspectFill`.
pub fn aspect_fill_source_rect(image_size: Size, view_size: Size) -> Option<Rect> {
    if !(image_size.width > 0.0
        && image_size.height > 0.0
        && view_size.width > 0.0
        && view_size.height > 0.0)
    {
        return None;
    }

    let image_aspect = image_size.width / image_size.height;
    let view_aspect = view_size.width / view_size.height;
    let mut source_rect = Rect::new(0.0, 0.0, image_size.width, image_size.height);

    if image_aspect > view_aspect {
        let source_width = image_size.height * view_aspect;
        source_rect.origin.x = (image_size.width - source_width) / 2.0;
        source_rect.size.width = source_width;
    } else if image_aspect < view_aspect {
        let source_height = image_size.width / view_aspect;
        source_rect.origin.y = (image_size.height - source_height) / 2.0;
        source_rect.size.height = source_height;
    }

    Some(source_rect)
}

/// Pure-Rust port of `VLCImageView` (`NSImageView` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcImageView {
    pub frame: Rect,
    pub bounds: Rect,
    pub image_frame_style: ImageFrameStyle,
    pub editable: bool,
    pub wants_layer: bool,
    pub layer: LayerState,
    content_gravity: VlcImageViewContentGravity,
    circular_artwork: bool,
    pub should_show_dark_appearance: bool,
    pub needs_layout: bool,
    pub needs_display: bool,
    pub image_alignment: ImageAlignment,
    pub image_scaling: ImageScaling,
    pub image: Option<ImageAsset>,
    current_artwork_url: Option<String>,
}

impl Default for VlcImageView {
    fn default() -> Self {
        Self::init_with_frame(Rect::zero())
    }
}

impl VlcImageView {
    /// Mirrors `-[VLCImageView initWithFrame:]`.
    pub fn init_with_frame(frame_rect: Rect) -> Self {
        let mut view = Self {
            frame: frame_rect,
            bounds: Rect::new(0.0, 0.0, frame_rect.size.width, frame_rect.size.height),
            image_frame_style: ImageFrameStyle::None,
            editable: false,
            wants_layer: false,
            layer: LayerState::default(),
            content_gravity: VlcImageViewContentGravity::Center,
            circular_artwork: false,
            should_show_dark_appearance: false,
            needs_layout: false,
            needs_display: false,
            image_alignment: ImageAlignment::Center,
            image_scaling: ImageScaling::ProportionallyDown,
            image: None,
            current_artwork_url: None,
        };
        view.setup();
        view
    }

    /// Mirrors `-[VLCImageView initWithCoder:]`.
    pub fn init_with_coder() -> Self {
        Self::init_with_frame(Rect::zero())
    }

    /// Mirrors `-[VLCImageView setup]`.
    pub fn setup(&mut self) {
        self.image_frame_style = ImageFrameStyle::None;
        self.editable = false;
        self.wants_layer = true;
        self.set_crops_images_to_rounded_corners(true);
        self.update_border_color();
        self.set_content_gravity(VlcImageViewContentGravity::ResizeAspectFill);
    }

    /// Mirrors `-[VLCImageView setCropsImagesToRoundedCorners:]`.
    pub fn set_crops_images_to_rounded_corners(&mut self, crops: bool) {
        self.layer.masks_to_bounds = crops;
        self.layer.corner_radius = if crops { VLC_UI_CORNER_RADIUS } else { 0.0 };
        self.layer.border_width = if crops { VLC_UI_BORDER_THICKNESS } else { 0.0 };
    }

    /// Mirrors `-[VLCImageView cropsImagesToRoundedCorners]`.
    pub const fn crops_images_to_rounded_corners(&self) -> bool {
        self.layer.masks_to_bounds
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
                VLC_UI_CORNER_RADIUS
            } else {
                0.0
            };
        }
        self.needs_layout = true;
    }

    /// Mirrors `-[VLCImageView layout]`.
    pub fn layout(&mut self) {
        if self.circular_artwork && self.crops_images_to_rounded_corners() {
            self.layer.corner_radius = self.bounds.width().min(self.bounds.height()) / 2.0;
        }
    }

    /// Mirrors `-[VLCImageView updateBorderColor]`.
    pub fn update_border_color(&mut self) {
        self.layer.border_color = Some(if self.should_show_dark_appearance {
            VLC_DARK_SUBTLE_BORDER_COLOR
        } else {
            VLC_LIGHT_SUBTLE_BORDER_COLOR
        });
    }

    /// Mirrors `-[VLCImageView viewDidChangeEffectiveAppearance]`.
    pub fn view_did_change_effective_appearance(&mut self, should_show_dark_appearance: bool) {
        self.should_show_dark_appearance = should_show_dark_appearance;
        self.update_border_color();
    }

    /// Mirrors `-[VLCImageView drawRect:]`.
    pub fn draw_rect(&self, dirty_rect: Rect) -> DrawAction {
        if self.content_gravity != VlcImageViewContentGravity::ResizeAspectFill {
            return DrawAction::SuperDrawRect(dirty_rect);
        }
        let Some(image) = self.image.as_ref() else {
            return DrawAction::SuperDrawRect(dirty_rect);
        };

        let Some(source_rect) = aspect_fill_source_rect(image.size, self.bounds.size) else {
            return DrawAction::NoOp;
        };

        DrawAction::DrawImage(DrawCommand {
            dest_rect: self.bounds,
            source_rect,
            operation: CompositingOperation::SourceOver,
            fraction: 1.0,
            respect_flipped: true,
            interpolation: ImageInterpolation::High,
        })
    }

    /// Mirrors `-[VLCImageView contentGravity]`.
    pub const fn content_gravity(&self) -> VlcImageViewContentGravity {
        self.content_gravity
    }

    /// Mirrors `-[VLCImageView setContentGravity:]`.
    pub fn set_content_gravity(&mut self, content_gravity: VlcImageViewContentGravity) {
        if self.content_gravity == content_gravity {
            return;
        }
        self.content_gravity = content_gravity;
        self.needs_display = true;
        self.image_alignment = match content_gravity {
            VlcImageViewContentGravity::Top => ImageAlignment::Top,
            VlcImageViewContentGravity::Bottom => ImageAlignment::Bottom,
            VlcImageViewContentGravity::Left => ImageAlignment::Left,
            VlcImageViewContentGravity::Right => ImageAlignment::Right,
            VlcImageViewContentGravity::TopLeft => ImageAlignment::TopLeft,
            VlcImageViewContentGravity::TopRight => ImageAlignment::TopRight,
            VlcImageViewContentGravity::BottomLeft => ImageAlignment::BottomLeft,
            VlcImageViewContentGravity::BottomRight => ImageAlignment::BottomRight,
            _ => ImageAlignment::Center,
        };
        self.image_scaling = match content_gravity {
            VlcImageViewContentGravity::Resize => ImageScaling::AxesIndependently,
            VlcImageViewContentGravity::ResizeAspect
            | VlcImageViewContentGravity::ResizeAspectFill => ImageScaling::ProportionallyUpOrDown,
            _ => ImageScaling::None,
        };
    }

    /// Returns the currently tracked artwork URL, if any.
    pub fn current_artwork_url(&self) -> Option<&str> {
        self.current_artwork_url.as_deref()
    }

    /// Begins `-[VLCImageView setImageURL:placeholderImage:]`.
    ///
    /// Returns `None` if `artwork_url` already equals the current artwork URL;
    /// otherwise assigns the placeholder immediately and returns an
    /// [`ArtworkLoadRequest`] representing the background fetch dispatched by
    /// the upstream implementation.
    pub fn set_image_url(
        &mut self,
        artwork_url: &str,
        placeholder_image: Option<ImageAsset>,
    ) -> Option<ArtworkLoadRequest> {
        if self.current_artwork_url.as_deref() == Some(artwork_url) {
            return None;
        }

        self.current_artwork_url = Some(artwork_url.to_owned());
        self.image = placeholder_image.clone();

        Some(ArtworkLoadRequest {
            url: artwork_url.to_owned(),
            placeholder: placeholder_image,
        })
    }

    /// Completes the main-queue callback of `-[VLCImageView setImageURL:placeholderImage:]`.
    pub fn complete_artwork_load(
        &mut self,
        request: ArtworkLoadRequest,
        downloaded_image: Option<ImageAsset>,
    ) {
        self.image = downloaded_image.or(request.placeholder);
    }

    /// Synchronous helper executing [`Self::set_image_url`] and immediately resolving
    /// the fetch with `loader`, returning `Ok(true)` if a fetch ran or `Ok(false)`
    /// if the URL matched the current URL.
    pub fn set_image_url_with_loader<F>(
        &mut self,
        artwork_url: &str,
        placeholder_image: Option<ImageAsset>,
        loader: F,
    ) -> VlcResult<bool>
    where
        F: FnOnce(&str) -> Option<ImageAsset>,
    {
        if artwork_url.is_empty() {
            return Err(VlcError::InvalidArg("artwork URL must not be empty".to_owned()));
        }
        let Some(request) = self.set_image_url(artwork_url, placeholder_image) else {
            return Ok(false);
        };
        let downloaded = loader(&request.url);
        self.complete_artwork_load(request, downloaded);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_initializes_defaults_and_appearance_border() {
        let mut view = VlcImageView::init_with_frame(Rect::new(0.0, 0.0, 120.0, 80.0));
        assert_eq!(view.image_frame_style, ImageFrameStyle::None);
        assert!(!view.editable);
        assert!(view.wants_layer);
        assert!(view.crops_images_to_rounded_corners());
        assert_eq!(view.layer.corner_radius, VLC_UI_CORNER_RADIUS);
        assert_eq!(view.layer.border_width, VLC_UI_BORDER_THICKNESS);
        assert_eq!(view.layer.border_color, Some(VLC_LIGHT_SUBTLE_BORDER_COLOR));
        assert_eq!(view.content_gravity(), VlcImageViewContentGravity::ResizeAspectFill);
        assert_eq!(view.image_alignment, ImageAlignment::Center);
        assert_eq!(view.image_scaling, ImageScaling::ProportionallyUpOrDown);

        view.view_did_change_effective_appearance(true);
        assert_eq!(view.layer.border_color, Some(VLC_DARK_SUBTLE_BORDER_COLOR));
    }

    #[test]
    fn circular_artwork_and_layout_update_corner_radius() {
        let mut view = VlcImageView::init_with_frame(Rect::new(0.0, 0.0, 100.0, 64.0));
        view.set_circular_artwork(true);
        assert!(view.circular_artwork());
        assert!(view.needs_layout);

        view.layout();
        assert_eq!(view.layer.corner_radius, 32.0);

        view.set_circular_artwork(false);
        assert_eq!(view.layer.corner_radius, VLC_UI_CORNER_RADIUS);

        view.set_crops_images_to_rounded_corners(false);
        view.set_circular_artwork(true);
        view.layout();
        assert_eq!(view.layer.corner_radius, 0.0);
    }

    #[test]
    fn draw_rect_crops_wide_and_tall_images_for_aspect_fill() {
        let mut view = VlcImageView::init_with_frame(Rect::new(0.0, 0.0, 100.0, 100.0));
        assert_eq!(
            view.draw_rect(view.bounds),
            DrawAction::SuperDrawRect(view.bounds)
        );

        // Wide image: 400x200 into 100x100 -> source_width = 200, x = 100
        view.image = Some(ImageAsset::new(400.0, 200.0));
        match view.draw_rect(view.bounds) {
            DrawAction::DrawImage(cmd) => {
                assert_eq!(cmd.dest_rect, view.bounds);
                assert_eq!(cmd.source_rect, Rect::new(100.0, 0.0, 200.0, 200.0));
                assert_eq!(cmd.operation, CompositingOperation::SourceOver);
                assert_eq!(cmd.fraction, 1.0);
                assert!(cmd.respect_flipped);
                assert_eq!(cmd.interpolation, ImageInterpolation::High);
            }
            other => panic!("expected DrawImage, got {other:?}"),
        }

        // Tall image: 200x400 into 100x100 -> source_height = 200, y = 100
        view.image = Some(ImageAsset::new(200.0, 400.0));
        match view.draw_rect(view.bounds) {
            DrawAction::DrawImage(cmd) => {
                assert_eq!(cmd.source_rect, Rect::new(0.0, 100.0, 200.0, 200.0));
            }
            other => panic!("expected DrawImage, got {other:?}"),
        }

        // Non-positive dimensions -> NoOp
        view.image = Some(ImageAsset::new(0.0, 100.0));
        assert_eq!(view.draw_rect(view.bounds), DrawAction::NoOp);
    }

    #[test]
    fn content_gravity_updates_alignment_and_scaling() {
        let mut view = VlcImageView::init_with_coder();
        view.set_content_gravity(VlcImageViewContentGravity::TopLeft);
        assert_eq!(view.image_alignment, ImageAlignment::TopLeft);
        assert_eq!(view.image_scaling, ImageScaling::None);
        assert!(view.needs_display);

        view.set_content_gravity(VlcImageViewContentGravity::Resize);
        assert_eq!(view.image_alignment, ImageAlignment::Center);
        assert_eq!(view.image_scaling, ImageScaling::AxesIndependently);

        view.set_content_gravity(VlcImageViewContentGravity::BottomRight);
        assert_eq!(view.image_alignment, ImageAlignment::BottomRight);
        assert_eq!(view.image_scaling, ImageScaling::None);
    }

    #[test]
    fn set_image_url_deduplicates_and_falls_back_to_placeholder() {
        let mut view = VlcImageView::init_with_frame(Rect::new(0.0, 0.0, 64.0, 64.0));
        let placeholder = ImageAsset::new(32.0, 32.0);
        let downloaded = ImageAsset::with_url_and_data(256.0, 256.0, "https://example.org/art.png", vec![1, 2, 3]);

        let req = view
            .set_image_url("https://example.org/art.png", Some(placeholder.clone()))
            .expect("first URL should schedule load");
        assert_eq!(view.image.as_ref(), Some(&placeholder));
        assert!(view
            .set_image_url("https://example.org/art.png", Some(placeholder.clone()))
            .is_none());

        view.complete_artwork_load(req, Some(downloaded.clone()));
        assert_eq!(view.image.as_ref(), Some(&downloaded));

        // Failed download falls back to placeholder
        let ran = view
            .set_image_url_with_loader("https://example.org/missing.png", Some(placeholder.clone()), |_| None)
            .unwrap();
        assert!(ran);
        assert_eq!(view.image.as_ref(), Some(&placeholder));
    }
}
