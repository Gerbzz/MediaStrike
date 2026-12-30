//! Pure-Rust port of `videolan/vlc`:
//! `modules/video_output/apple/VLCSampleBufferDisplay.m`
//!
//! Copyright (C) 2023-2026 VLC authors and VideoLAN
//! Authors: Maxime Chapelet <umxprime at videolabs dot io>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Module capability and priority matching `vlc_module_begin()` in `VLCSampleBufferDisplay.m`.
pub const MODULE_DESCRIPTION: &str = "CoreMedia sample buffers based video output display";
pub const MODULE_CAPABILITY: &str = "vout display";
pub const MODULE_SCORE: i32 = 600;
pub const FORCE_LEGACY_DISPLAY_OPTION: &str = "force-darwin-legacy-display";
pub const FORCE_LEGACY_DISPLAY_TEXT: &str = "Force fallback to legacy display";
pub const FORCE_LEGACY_DISPLAY_LONGTEXT: &str =
    "Triggers an initialization failure to allow fallback to any other legacy display.";
pub const HELP_TEXT: &str = "This display handles hardware decoded pixel buffers \
and renders them in a view/layer. \
It can also convert and display software decoded frame buffers. \
This is the default display for Apple platforms. \
--force-darwin-legacy-display option can be used to abort the \
display's initialization and allows fallback to legacy displays like \
other OpenGL/ES based video outputs.";

/// VLC FourCC codecs referenced by `VLCSampleBufferDisplay.m`.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_CVPX_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"CVN8");
pub const VLC_CODEC_CVPX_P010: VlcFourcc = VlcFourcc::from_bytes(*b"CVP0");
pub const VLC_CODEC_CVPX_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"CVB8");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");

/// Supported subpicture chromas advertised via `vd->info.subpicture_chromas`.
pub const SUBPICTURE_CHROMAS: [VlcFourcc; 1] = [VLC_CODEC_ARGB];

/// CoreVideo pixel format OSType constants (`kCVPixelFormatType_*`).
pub const K_CV_PIXEL_FORMAT_TYPE_32BGRA: u32 = u32::from_be_bytes(*b"BGRA");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE: u32 =
    u32::from_be_bytes(*b"420v");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_FULL_RANGE: u32 =
    u32::from_be_bytes(*b"420f");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE: u32 =
    u32::from_be_bytes(*b"x420");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_FULL_RANGE: u32 =
    u32::from_be_bytes(*b"xf20");

/// CoreVideo attachment keys.
pub const K_CV_IMAGE_BUFFER_YCBCR_MATRIX_KEY: &str = "CVImageBufferYCbCrMatrix";
pub const K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_KEY: &str = "CVImageBufferColorPrimaries";
pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_KEY: &str = "CVImageBufferTransferFunction";
pub const K_CV_IMAGE_BUFFER_PIXEL_ASPECT_RATIO_KEY: &str = "CVPixelAspectRatio";
pub const K_CV_IMAGE_BUFFER_MASTERING_DISPLAY_COLOR_VOLUME_KEY: &str =
    "MasteringDisplayColorVolume";
pub const K_CV_IMAGE_BUFFER_CONTENT_LIGHT_LEVEL_INFO_KEY: &str = "ContentLightLevelInfo";

/// Default HDR image content headroom (`kCGDefaultHDRImageContentHeadroom`).
pub const K_CG_DEFAULT_HDR_IMAGE_CONTENT_HEADROOM: f64 = 2.0;

/// Pixel rotation enum matching `VLCSampleBufferPixelRotation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCSampleBufferPixelRotation {
    #[default]
    Deg0 = 0,
    Cw90 = 1,
    Deg180 = 2,
    Ccw90 = 3,
}

/// Pixel flip bitmask matching `VLCSampleBufferPixelFlip`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VLCSampleBufferPixelFlip(pub u32);

impl VLCSampleBufferPixelFlip {
    pub const NONE: Self = Self(0);
    pub const H: Self = Self(1 << 0);
    pub const V: Self = Self(1 << 1);
    pub const HV: Self = Self((1 << 0) | (1 << 1));

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// EXIF/CoreImage orientation matching `CGImagePropertyOrientation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum CGImagePropertyOrientation {
    #[default]
    Up = 1,
    UpMirrored = 2,
    Down = 3,
    DownMirrored = 4,
    LeftMirrored = 5,
    Right = 6,
    RightMirrored = 7,
    Left = 8,
}

/// VLC video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    HFlipped,
    VFlipped,
    Rotated90,
    Rotated180,
    Rotated270,
    Transposed,
    AntiTransposed,
}

/// VLC projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    Cubemap,
}

/// Video color transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunction {
    #[default]
    Undef,
    Srgb,
    Bt709,
    SmpteSt2084Pq,
    Hlg,
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
}

/// Apple target platform variant for view layout / layer setup.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ApplePlatform {
    #[default]
    MacOS,
    IOS,
    TvOS,
    VisionOS,
}

/// Window handle type (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    NsObject,
    Other,
}

/// Sample buffer layer rendering status (`AVQueuedSampleBufferRenderingStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SampleBufferRenderingStatus {
    #[default]
    Unknown,
    Rendering,
    Failed,
}

/// CoreAnimation dynamic range mode (`CADynamicRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CADynamicRange {
    #[default]
    Standard,
    ConstrainedHigh,
    High,
}

/// 2D size (`CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgSize {
    pub width: f64,
    pub height: f64,
}

impl CgSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle (`CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl CgRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }

    pub fn min_x(self) -> f64 {
        if self.width >= 0.0 {
            self.x
        } else {
            self.x + self.width
        }
    }

    pub fn max_x(self) -> f64 {
        if self.width >= 0.0 {
            self.x + self.width
        } else {
            self.x
        }
    }

    pub fn min_y(self) -> f64 {
        if self.height >= 0.0 {
            self.y
        } else {
            self.y + self.height
        }
    }

    pub fn max_y(self) -> f64 {
        if self.height >= 0.0 {
            self.y + self.height
        } else {
            self.y
        }
    }

    pub fn abs_width(self) -> f64 {
        self.width.abs()
    }

    pub fn abs_height(self) -> f64 {
        self.height.abs()
    }

    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    pub fn is_infinite(self) -> bool {
        !self.x.is_finite()
            || !self.y.is_finite()
            || !self.width.is_finite()
            || !self.height.is_finite()
    }

    pub fn approx_eq(self, other: Self) -> bool {
        (self.x - other.x).abs() <= f64::EPSILON
            && (self.y - other.y).abs() <= f64::EPSILON
            && (self.width - other.width).abs() <= f64::EPSILON
            && (self.height - other.height).abs() <= f64::EPSILON
    }
}

/// 2D affine transform (`CGAffineTransform`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CgAffineTransform {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

impl Default for CgAffineTransform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl CgAffineTransform {
    pub const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    pub const fn translation(tx: f64, ty: f64) -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx,
            ty,
        }
    }

    pub fn scale(self, sx: f64, sy: f64) -> Self {
        Self {
            a: self.a * sx,
            b: self.b * sx,
            c: self.c * sy,
            d: self.d * sy,
            tx: self.tx,
            ty: self.ty,
        }
    }

    pub fn translate(self, tx: f64, ty: f64) -> Self {
        Self {
            a: self.a,
            b: self.b,
            c: self.c,
            d: self.d,
            tx: self.a * tx + self.c * ty + self.tx,
            ty: self.b * tx + self.d * ty + self.ty,
        }
    }

    pub fn transform_point(self, x: f64, y: f64) -> (f64, f64) {
        (self.a * x + self.c * y + self.tx, self.b * x + self.d * y + self.ty)
    }

    pub fn apply_to_rect(self, rect: CgRect) -> CgRect {
        let corners = [
            self.transform_point(rect.min_x(), rect.min_y()),
            self.transform_point(rect.max_x(), rect.min_y()),
            self.transform_point(rect.min_x(), rect.max_y()),
            self.transform_point(rect.max_x(), rect.max_y()),
        ];
        let min_x = corners.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
        let max_x = corners.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
        let min_y = corners.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let max_y = corners.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
        CgRect::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }
}

/// VLC display placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Mastering display color volume metadata (`video_format_t.mastering`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MasteringDisplayMetadata {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

impl MasteringDisplayMetadata {
    /// Serializes to the 24-byte big-endian SEI / `MasteringDisplayColorVolume` payload.
    pub fn to_be_bytes(&self) -> [u8; 24] {
        let mut out = [0u8; 24];
        let mut offset = 0;
        for &p in &self.primaries {
            out[offset..offset + 2].copy_from_slice(&p.to_be_bytes());
            offset += 2;
        }
        for &wp in &self.white_point {
            out[offset..offset + 2].copy_from_slice(&wp.to_be_bytes());
            offset += 2;
        }
        out[offset..offset + 4].copy_from_slice(&self.max_luminance.to_be_bytes());
        offset += 4;
        out[offset..offset + 4].copy_from_slice(&self.min_luminance.to_be_bytes());
        out
    }
}

/// Content light level metadata (`video_format_t.lighting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ContentLightLevelMetadata {
    pub max_cll: u16,
    pub max_fall: u16,
}

impl ContentLightLevelMetadata {
    /// Serializes to the 4-byte big-endian SEI / `ContentLightLevelInfo` payload.
    pub fn to_be_bytes(&self) -> [u8; 4] {
        let mut out = [0u8; 4];
        out[0..2].copy_from_slice(&self.max_cll.to_be_bytes());
        out[2..4].copy_from_slice(&self.max_fall.to_be_bytes());
        out
    }
}

/// Dolby Vision configuration metadata (`vlc_video_dovi_metadata_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DoviMetadata {
    pub rpu_present: bool,
    pub el_present: bool,
    pub bl_present: bool,
    pub dv_profile: u8,
    pub dv_level: u8,
}

/// Simplified video format (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub orientation: VideoOrientation,
    pub projection_mode: ProjectionMode,
    pub space: ColorSpace,
    pub primaries: ColorPrimaries,
    pub transfer: TransferFunction,
    pub mastering: MasteringDisplayMetadata,
    pub lighting: ContentLightLevelMetadata,
    pub dovi: DoviMetadata,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VLC_CODEC_CVPX_NV12,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar_num: 1,
            sar_den: 1,
            frame_rate: 0,
            frame_rate_base: 1,
            orientation: VideoOrientation::Normal,
            projection_mode: ProjectionMode::Rectangular,
            space: ColorSpace::Undef,
            primaries: ColorPrimaries::Undef,
            transfer: TransferFunction::Undef,
            mastering: MasteringDisplayMetadata::default(),
            lighting: ContentLightLevelMetadata::default(),
            dovi: DoviMetadata::default(),
        }
    }
}

/// Plane description inside a `PixelBuffer` or picture.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PixelBufferPlane {
    pub width: usize,
    pub height: usize,
    pub bytes_per_row: usize,
    pub data: Vec<u8>,
}

impl PixelBufferPlane {
    pub fn new(width: usize, height: usize, bytes_per_row: usize) -> Self {
        Self {
            width,
            height,
            bytes_per_row,
            data: vec![0u8; bytes_per_row.saturating_mul(height)],
        }
    }
}

/// Attachment value stored on a `PixelBuffer`.
#[derive(Debug, Clone, PartialEq)]
pub enum PixelBufferAttachment {
    String(String),
    Bytes(Vec<u8>),
    AspectRatio { horizontal: u32, vertical: u32 },
}

/// Attachment propagation mode (`CVAttachmentMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AttachmentMode {
    ShouldNotPropagate,
    ShouldPropagate,
}

#[derive(Debug, Clone, PartialEq)]
struct StoredAttachment {
    value: PixelBufferAttachment,
    mode: AttachmentMode,
}

/// Pure-Rust representation of `CVPixelBufferRef`.
#[derive(Debug, Clone, PartialEq)]
pub struct PixelBuffer {
    pub width: u32,
    pub height: u32,
    pub pixel_format: u32,
    pub planes: Vec<PixelBufferPlane>,
    attachments: HashMap<String, StoredAttachment>,
}

impl PixelBuffer {
    /// Creates a single-plane BGRA or packed pixel buffer.
    pub fn new_packed(width: u32, height: u32, pixel_format: u32, bytes_per_pixel: usize) -> Self {
        let bytes_per_row = (width as usize).saturating_mul(bytes_per_pixel);
        Self {
            width,
            height,
            pixel_format,
            planes: vec![PixelBufferPlane::new(width as usize, height as usize, bytes_per_row)],
            attachments: HashMap::new(),
        }
    }

    /// Creates a bi-planar 4:2:0 pixel buffer (e.g., NV12 or P010).
    pub fn new_biplanar(
        width: u32,
        height: u32,
        pixel_format: u32,
        bytes_per_sample: usize,
    ) -> Self {
        let w = width as usize;
        let h = height as usize;
        let uv_w = w.div_ceil(2);
        let uv_h = h.div_ceil(2);
        let y_bpr = w.saturating_mul(bytes_per_sample);
        let uv_bpr = uv_w.saturating_mul(2).saturating_mul(bytes_per_sample);
        Self {
            width,
            height,
            pixel_format,
            planes: vec![
                PixelBufferPlane::new(w, h, y_bpr),
                PixelBufferPlane::new(uv_w, uv_h, uv_bpr),
            ],
            attachments: HashMap::new(),
        }
    }

    pub fn plane_count(&self) -> usize {
        if self.planes.len() <= 1 {
            0
        } else {
            self.planes.len()
        }
    }

    pub fn set_attachment(
        &mut self,
        key: impl Into<String>,
        value: PixelBufferAttachment,
        mode: AttachmentMode,
    ) {
        self.attachments
            .insert(key.into(), StoredAttachment { value, mode });
    }

    pub fn get_attachment(&self, key: &str) -> Option<&PixelBufferAttachment> {
        self.attachments.get(key).map(|a| &a.value)
    }

    pub fn copy_propagated_attachments_to(&self, dst: &mut PixelBuffer) {
        for (k, v) in &self.attachments {
            if v.mode == AttachmentMode::ShouldPropagate {
                dst.attachments.insert(k.clone(), v.clone());
            }
        }
    }
}

/// Pool attributes cached by `VLCPixelBufferProvider`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct PixelBufferPoolAttributes {
    width: u32,
    height: u32,
    pixel_format: u32,
}

/// Pure-Rust port of `VLCPixelBufferProvider`.
#[derive(Debug, Default)]
pub struct VLCPixelBufferProvider {
    pool: Option<PixelBufferPoolAttributes>,
}

impl VLCPixelBufferProvider {
    pub fn new() -> Self {
        Self { pool: None }
    }

    /// Validates whether the active pool matches the incoming buffer pixel format and target dimensions.
    pub fn validate_pool_with_buffer(
        &self,
        pixel_buffer: &PixelBuffer,
        width: u32,
        height: u32,
    ) -> bool {
        let Some(pool) = self.pool else {
            return false;
        };
        pool.width == width
            && pool.height == height
            && pool.pixel_format == pixel_buffer.pixel_format
    }

    /// Allocates a new `PixelBuffer` matching the source pixel format and target dimensions,
    /// propagating `ShouldPropagate` attachments.
    pub fn provide_from_buffer(
        &mut self,
        pixel_buffer: &PixelBuffer,
        width: u32,
        height: u32,
    ) -> VlcResult<PixelBuffer> {
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg(
                "pixel buffer dimensions must be non-zero".into(),
            ));
        }

        if !self.validate_pool_with_buffer(pixel_buffer, width, height) {
            self.pool = Some(PixelBufferPoolAttributes {
                width,
                height,
                pixel_format: pixel_buffer.pixel_format,
            });
        }

        let mut provided = match pixel_buffer.pixel_format {
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE
            | K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_FULL_RANGE => {
                PixelBuffer::new_biplanar(width, height, pixel_buffer.pixel_format, 1)
            }
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE
            | K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_FULL_RANGE => {
                PixelBuffer::new_biplanar(width, height, pixel_buffer.pixel_format, 2)
            }
            _ => PixelBuffer::new_packed(width, height, pixel_buffer.pixel_format, 4),
        };

        pixel_buffer.copy_propagated_attachments_to(&mut provided);
        Ok(provided)
    }
}

/// Trait port of `@protocol VLCPixelBufferRotationContext`.
pub trait VLCPixelBufferRotationContext {
    fn rotation(&self) -> VLCSampleBufferPixelRotation;
    fn set_rotation(&mut self, rotation: VLCSampleBufferPixelRotation);
    fn flip(&self) -> VLCSampleBufferPixelFlip;
    fn set_flip(&mut self, flip: VLCSampleBufferPixelFlip);
    fn rotate(&mut self, pixel_buffer: &PixelBuffer) -> VlcResult<PixelBuffer>;
}

/// Maps `VLCSampleBufferPixelRotation` + `VLCSampleBufferPixelFlip` to `CGImagePropertyOrientation`,
/// matching `VLCPixelBufferRotationContextCI::_updateOrientation`.
pub fn orientation_for_rotation_and_flip(
    rotation: VLCSampleBufferPixelRotation,
    flip: VLCSampleBufferPixelFlip,
) -> CGImagePropertyOrientation {
    match rotation {
        VLCSampleBufferPixelRotation::Cw90 => match flip {
            VLCSampleBufferPixelFlip::NONE => CGImagePropertyOrientation::Right,
            VLCSampleBufferPixelFlip::H => CGImagePropertyOrientation::LeftMirrored,
            VLCSampleBufferPixelFlip::V => CGImagePropertyOrientation::RightMirrored,
            _ if flip == VLCSampleBufferPixelFlip::HV => CGImagePropertyOrientation::Left,
            _ => CGImagePropertyOrientation::Right,
        },
        VLCSampleBufferPixelRotation::Deg180 => match flip {
            VLCSampleBufferPixelFlip::NONE => CGImagePropertyOrientation::Down,
            VLCSampleBufferPixelFlip::H => CGImagePropertyOrientation::DownMirrored,
            VLCSampleBufferPixelFlip::V => CGImagePropertyOrientation::UpMirrored,
            _ if flip == VLCSampleBufferPixelFlip::HV => CGImagePropertyOrientation::Up,
            _ => CGImagePropertyOrientation::Down,
        },
        VLCSampleBufferPixelRotation::Ccw90 => match flip {
            VLCSampleBufferPixelFlip::NONE => CGImagePropertyOrientation::Left,
            VLCSampleBufferPixelFlip::H => CGImagePropertyOrientation::RightMirrored,
            VLCSampleBufferPixelFlip::V => CGImagePropertyOrientation::LeftMirrored,
            _ if flip == VLCSampleBufferPixelFlip::HV => CGImagePropertyOrientation::Right,
            _ => CGImagePropertyOrientation::Left,
        },
        VLCSampleBufferPixelRotation::Deg0 => match flip {
            VLCSampleBufferPixelFlip::NONE => CGImagePropertyOrientation::Up,
            VLCSampleBufferPixelFlip::H => CGImagePropertyOrientation::UpMirrored,
            VLCSampleBufferPixelFlip::V => CGImagePropertyOrientation::DownMirrored,
            _ if flip == VLCSampleBufferPixelFlip::HV => CGImagePropertyOrientation::Down,
            _ => CGImagePropertyOrientation::Up,
        },
    }
}

/// Maps `VideoOrientation` to `(rotation, flip)` as done in `RenderPicture`.
pub fn rotation_and_flip_for_orientation(
    orientation: VideoOrientation,
) -> Option<(VLCSampleBufferPixelRotation, VLCSampleBufferPixelFlip)> {
    match orientation {
        VideoOrientation::HFlipped => Some((
            VLCSampleBufferPixelRotation::Deg0,
            VLCSampleBufferPixelFlip::H,
        )),
        VideoOrientation::VFlipped => Some((
            VLCSampleBufferPixelRotation::Deg0,
            VLCSampleBufferPixelFlip::V,
        )),
        VideoOrientation::Rotated90 => Some((
            VLCSampleBufferPixelRotation::Cw90,
            VLCSampleBufferPixelFlip::NONE,
        )),
        VideoOrientation::Rotated180 => Some((
            VLCSampleBufferPixelRotation::Deg180,
            VLCSampleBufferPixelFlip::NONE,
        )),
        VideoOrientation::Rotated270 => Some((
            VLCSampleBufferPixelRotation::Ccw90,
            VLCSampleBufferPixelFlip::NONE,
        )),
        VideoOrientation::Transposed => Some((
            VLCSampleBufferPixelRotation::Cw90,
            VLCSampleBufferPixelFlip::H,
        )),
        VideoOrientation::AntiTransposed => Some((
            VLCSampleBufferPixelRotation::Cw90,
            VLCSampleBufferPixelFlip::V,
        )),
        VideoOrientation::Normal => None,
    }
}

fn transform_pixel_buffer(
    provider: &mut VLCPixelBufferProvider,
    pixel_buffer: &PixelBuffer,
    rotation: VLCSampleBufferPixelRotation,
    flip: VLCSampleBufferPixelFlip,
) -> VlcResult<PixelBuffer> {
    let swaps_dimensions = matches!(
        rotation,
        VLCSampleBufferPixelRotation::Cw90 | VLCSampleBufferPixelRotation::Ccw90
    );
    let dst_w = if swaps_dimensions {
        pixel_buffer.height
    } else {
        pixel_buffer.width
    };
    let dst_h = if swaps_dimensions {
        pixel_buffer.width
    } else {
        pixel_buffer.height
    };
    let mut dst = provider.provide_from_buffer(pixel_buffer, dst_w, dst_h)?;

    for (src_plane, dst_plane) in pixel_buffer.planes.iter().zip(dst.planes.iter_mut()) {
        let sw = src_plane.width;
        let sh = src_plane.height;
        let dw = dst_plane.width;
        let dh = dst_plane.height;
        if sw == 0 || sh == 0 || dw == 0 || dh == 0 {
            continue;
        }
        let bpp = (src_plane.bytes_per_row / sw).max(1);
        for dy in 0..dh {
            for dx in 0..dw {
                // Map destination coordinate back to source coordinate:
                // Forward order: flip first, then rotate.
                let (rx, ry) = match rotation {
                    VLCSampleBufferPixelRotation::Deg0 => (dx, dy),
                    VLCSampleBufferPixelRotation::Cw90 => (dy, sh.saturating_sub(1).saturating_sub(dx)),
                    VLCSampleBufferPixelRotation::Deg180 => (
                        sw.saturating_sub(1).saturating_sub(dx),
                        sh.saturating_sub(1).saturating_sub(dy),
                    ),
                    VLCSampleBufferPixelRotation::Ccw90 => (sw.saturating_sub(1).saturating_sub(dy), dx),
                };
                let sx = if flip.contains(VLCSampleBufferPixelFlip::H) {
                    sw.saturating_sub(1).saturating_sub(rx)
                } else {
                    rx
                };
                let sy = if flip.contains(VLCSampleBufferPixelFlip::V) {
                    sh.saturating_sub(1).saturating_sub(ry)
                } else {
                    ry
                };

                let src_off = sy * src_plane.bytes_per_row + sx * bpp;
                let dst_off = dy * dst_plane.bytes_per_row + dx * bpp;
                if src_off + bpp <= src_plane.data.len() && dst_off + bpp <= dst_plane.data.len() {
                    dst_plane.data[dst_off..dst_off + bpp]
                        .copy_from_slice(&src_plane.data[src_off..src_off + bpp]);
                }
            }
        }
    }

    Ok(dst)
}

/// Pure-Rust port of `VLCPixelBufferRotationContextVT`.
#[derive(Debug, Default)]
pub struct VLCPixelBufferRotationContextVT {
    buffer_provider: VLCPixelBufferProvider,
    rotation: VLCSampleBufferPixelRotation,
    flip: VLCSampleBufferPixelFlip,
}

impl VLCPixelBufferRotationContextVT {
    pub fn new() -> Self {
        Self::default()
    }
}

impl VLCPixelBufferRotationContext for VLCPixelBufferRotationContextVT {
    fn rotation(&self) -> VLCSampleBufferPixelRotation {
        self.rotation
    }

    fn set_rotation(&mut self, rotation: VLCSampleBufferPixelRotation) {
        self.rotation = rotation;
    }

    fn flip(&self) -> VLCSampleBufferPixelFlip {
        self.flip
    }

    fn set_flip(&mut self, flip: VLCSampleBufferPixelFlip) {
        self.flip = flip;
    }

    fn rotate(&mut self, pixel_buffer: &PixelBuffer) -> VlcResult<PixelBuffer> {
        transform_pixel_buffer(
            &mut self.buffer_provider,
            pixel_buffer,
            self.rotation,
            self.flip,
        )
    }
}

/// Pure-Rust port of `VLCPixelBufferRotationContextCI`.
#[derive(Debug, Default)]
pub struct VLCPixelBufferRotationContextCI {
    buffer_provider: VLCPixelBufferProvider,
    rotation: VLCSampleBufferPixelRotation,
    flip: VLCSampleBufferPixelFlip,
    orientation: CGImagePropertyOrientation,
}

impl VLCPixelBufferRotationContextCI {
    pub fn new() -> Self {
        Self {
            buffer_provider: VLCPixelBufferProvider::new(),
            rotation: VLCSampleBufferPixelRotation::Deg0,
            flip: VLCSampleBufferPixelFlip::NONE,
            orientation: CGImagePropertyOrientation::Up,
        }
    }

    pub fn orientation(&self) -> CGImagePropertyOrientation {
        self.orientation
    }

    fn update_orientation(&mut self) {
        self.orientation = orientation_for_rotation_and_flip(self.rotation, self.flip);
    }
}

impl VLCPixelBufferRotationContext for VLCPixelBufferRotationContextCI {
    fn rotation(&self) -> VLCSampleBufferPixelRotation {
        self.rotation
    }

    fn set_rotation(&mut self, rotation: VLCSampleBufferPixelRotation) {
        if self.rotation == rotation {
            return;
        }
        self.rotation = rotation;
        self.update_orientation();
    }

    fn flip(&self) -> VLCSampleBufferPixelFlip {
        self.flip
    }

    fn set_flip(&mut self, flip: VLCSampleBufferPixelFlip) {
        if self.flip == flip {
            return;
        }
        self.flip = flip;
        self.update_orientation();
    }

    fn rotate(&mut self, pixel_buffer: &PixelBuffer) -> VlcResult<PixelBuffer> {
        transform_pixel_buffer(
            &mut self.buffer_provider,
            pixel_buffer,
            self.rotation,
            self.flip,
        )
    }
}

/// Selects output CVPX chroma for `CreateCVPXConverter`.
pub fn cvpx_target_chroma_for_input(chroma: VlcFourcc) -> VlcFourcc {
    if chroma == VLC_CODEC_I420 || chroma == VLC_CODEC_NV12 {
        VLC_CODEC_CVPX_NV12
    } else if chroma == VLC_CODEC_I420_10L || chroma == VLC_CODEC_P010 {
        VLC_CODEC_CVPX_P010
    } else {
        VLC_CODEC_CVPX_BGRA
    }
}

/// Pure-Rust representation of `CreateCVPXConverter`'s `filter_t` state.
#[derive(Debug, Clone, PartialEq)]
pub struct CvpConverter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
}

impl CvpConverter {
    /// Creates a CVPX converter for a non-CVPX input format, clearing `dovi` metadata on output.
    pub fn create(fmt: &VideoFormat) -> Self {
        let mut fmt_out = fmt.clone();
        fmt_out.chroma = cvpx_target_chroma_for_input(fmt.chroma);
        fmt_out.dovi = DoviMetadata::default();
        Self {
            fmt_in: fmt.clone(),
            fmt_out,
        }
    }

    /// Converts an input `Picture` to a CVPX-backed `Picture`.
    pub fn convert(&self, pic: &Picture) -> Picture {
        let mut out = pic.clone();
        out.format = self.fmt_out.clone();
        if out.cvpx_buffer.is_none() {
            let pixel_format = if self.fmt_out.chroma == VLC_CODEC_CVPX_NV12 {
                K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE
            } else if self.fmt_out.chroma == VLC_CODEC_CVPX_P010 {
                K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE
            } else {
                K_CV_PIXEL_FORMAT_TYPE_32BGRA
            };
            let w = self.fmt_out.visible_width.max(1);
            let h = self.fmt_out.visible_height.max(1);
            let buf = match pixel_format {
                K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE => {
                    PixelBuffer::new_biplanar(w, h, pixel_format, 1)
                }
                K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE => {
                    PixelBuffer::new_biplanar(w, h, pixel_format, 2)
                }
                _ => PixelBuffer::new_packed(w, h, pixel_format, 4),
            };
            out.cvpx_buffer = Some(buf);
        }
        out
    }
}

/// Clamps `rect` into `[0, size.width] x [0, size.height]` without altering its size (`ClampRectIntoSize`).
pub fn clamp_rect_into_size(mut rect: CgRect, size: CgSize) -> CgRect {
    if rect.max_x() > size.width {
        rect.x = size.width - rect.width;
    }
    if rect.min_x() < 0.0 {
        rect.x = 0.0;
    }
    if rect.max_y() > size.height {
        rect.y = size.height - rect.height;
    }
    if rect.min_y() < 0.0 {
        rect.y = 0.0;
    }
    rect
}

/// Returns whether `pixel_format` is supported by `VLCSubpictureCompositor` (`IsPixelFormatCompositable`).
pub const fn is_pixel_format_compositable(pixel_format: u32) -> bool {
    matches!(
        pixel_format,
        K_CV_PIXEL_FORMAT_TYPE_32BGRA
            | K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE
            | K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_FULL_RANGE
            | K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE
            | K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_FULL_RANGE
    )
}

/// Aligns `rect` to 2x2 chroma macroblock boundaries within `[0, size]` (`AlignRectToChromaBlocks`).
pub fn align_rect_to_chroma_blocks(rect: CgRect, size: CgSize) -> CgRect {
    let min_x = ((rect.min_x() / 2.0).floor() * 2.0).max(0.0);
    let min_y = ((rect.min_y() / 2.0).floor() * 2.0).max(0.0);
    let max_x = ((rect.max_x() / 2.0).ceil() * 2.0).min(size.width);
    let max_y = ((rect.max_y() / 2.0).ceil() * 2.0).min(size.height);
    CgRect::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

/// Copies rows from `source` to `destination` (`CopyPlaneRows`).
pub fn copy_plane_rows(
    source: &[u8],
    source_bytes_per_row: usize,
    destination: &mut [u8],
    destination_bytes_per_row: usize,
    height: usize,
) {
    let row_length = source_bytes_per_row.min(destination_bytes_per_row);
    for row in 0..height {
        let src_start = row * source_bytes_per_row;
        let dst_start = row * destination_bytes_per_row;
        if src_start + row_length <= source.len() && dst_start + row_length <= destination.len() {
            destination[dst_start..dst_start + row_length]
                .copy_from_slice(&source[src_start..src_start + row_length]);
        }
    }
}

/// Copies all planes from `source` to `destination` (`CopyPixelBufferContents`).
pub fn copy_pixel_buffer_contents(source: &PixelBuffer, destination: &mut PixelBuffer) -> bool {
    if source.planes.len() != destination.planes.len() || source.planes.is_empty() {
        return false;
    }
    for (src_plane, dst_plane) in source.planes.iter().zip(destination.planes.iter_mut()) {
        let rows = src_plane.height.min(dst_plane.height);
        copy_plane_rows(
            &src_plane.data,
            src_plane.bytes_per_row,
            &mut dst_plane.data,
            dst_plane.bytes_per_row,
            rows,
        );
    }
    true
}

/// Maps CoreVideo transfer function name to SDR reference white signal level (`ReferenceWhiteSignalForTransferFunction`).
pub fn reference_white_signal_for_transfer_function_name(transfer: Option<&str>) -> f32 {
    match transfer {
        Some("SMPTE_ST_2084_PQ") | Some("kCVImageBufferTransferFunction_SMPTE_ST_2084_PQ") => 0.58,
        Some("ITU_R_2100_HLG") | Some("kCVImageBufferTransferFunction_ITU_R_2100_HLG") => 0.75,
        _ => 1.0,
    }
}

/// Maps VLC `TransferFunction` to SDR reference white signal level.
pub const fn reference_white_signal_for_transfer_function(transfer: TransferFunction) -> f32 {
    match transfer {
        TransferFunction::SmpteSt2084Pq => 0.58,
        TransferFunction::Hlg => 0.75,
        TransferFunction::Undef | TransferFunction::Srgb | TransferFunction::Bt709 => 1.0,
    }
}

/// Reads transfer function attachment on `pixel_buffer` to determine reference white signal (`ReferenceWhiteSignalForBuffer`).
pub fn reference_white_signal_for_buffer(pixel_buffer: &PixelBuffer) -> f32 {
    match pixel_buffer.get_attachment(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_KEY) {
        Some(PixelBufferAttachment::String(name)) => {
            reference_white_signal_for_transfer_function_name(Some(name.as_str()))
        }
        _ => 1.0,
    }
}

/// Pure-Rust port of `VLCSampleBufferSubpictureRegion`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCSampleBufferSubpictureRegion {
    pub backing_frame: CgRect,
    pub image_width: u32,
    pub image_height: u32,
    pub image_pitch: usize,
    /// ARGB8888 pixel data matching `VLC_CODEC_ARGB`.
    pub image_pixels: Vec<u8>,
    pub alpha: f32,
    pub hdr: bool,
    pub reference_white_signal: f32,
}

/// Pure-Rust port of `VLCSampleBufferSubpicture`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VLCSampleBufferSubpicture {
    pub regions: Vec<VLCSampleBufferSubpictureRegion>,
    pub order: i64,
}

/// Input picture for `RenderPicture` / `UpdateSubpictureRegions`.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub pixels: Vec<u8>,
    pub cvpx_buffer: Option<PixelBuffer>,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            format: VideoFormat::default(),
            pitch: 0,
            pixel_pitch: 4,
            pixels: Vec::new(),
            cvpx_buffer: None,
        }
    }
}

/// Input rendered subpicture region (`struct subpicture_region_rendered`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubpictureRegionRendered {
    pub picture: Picture,
    pub place: VoutDisplayPlace,
    pub alpha: u8,
}

/// Input rendered subpicture (`vlc_render_subpicture`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcRenderSubpicture {
    pub order: i64,
    pub regions: Vec<SubpictureRegionRendered>,
}

/// Pure-Rust port of `VLCSubpictureCompositor`.
#[derive(Debug, Default)]
pub struct VLCSubpictureCompositor {
    buffer_provider: VLCPixelBufferProvider,
}

impl VLCSubpictureCompositor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Computes destination bounds and affine transform for a subpicture region (`_imageForRegion`),
    /// returning `None` if the source extent is empty or infinite.
    pub fn compute_region_transform(
        region: &VLCSampleBufferSubpictureRegion,
        destination: CgRect,
    ) -> Option<CgAffineTransform> {
        let extent = CgRect::new(0.0, 0.0, region.image_width as f64, region.image_height as f64);
        if extent.is_empty() || extent.is_infinite() {
            return None;
        }
        let t = CgAffineTransform::translation(destination.min_x(), destination.min_y())
            .scale(
                destination.abs_width() / extent.abs_width(),
                destination.abs_height() / extent.abs_height(),
            )
            .translate(-extent.min_x(), -extent.min_y());
        Some(t)
    }

    /// Composites `subpicture` onto `pixel_buffer` for PiP mode (`compositeSubpicture:ontoBuffer:place:displaySize:`).
    pub fn composite_subpicture(
        &mut self,
        subpicture: &VLCSampleBufferSubpicture,
        pixel_buffer: &PixelBuffer,
        place: &VoutDisplayPlace,
        display_size: CgSize,
    ) -> Option<PixelBuffer> {
        if subpicture.regions.is_empty() {
            return None;
        }
        if !is_pixel_format_compositable(pixel_buffer.pixel_format) {
            return None;
        }
        if place.width == 0 || place.height == 0 {
            return None;
        }

        let buffer_size = CgSize::new(pixel_buffer.width as f64, pixel_buffer.height as f64);
        if buffer_size.width == 0.0 || buffer_size.height == 0.0 {
            return None;
        }

        let horizontal_scale = buffer_size.width / place.width as f64;
        let vertical_scale = buffer_size.height / place.height as f64;
        let place_bottom = display_size.height - place.y as f64 - place.height as f64;
        let reference_white_signal = reference_white_signal_for_buffer(pixel_buffer);

        let mut scheduled_regions: Vec<(&VLCSampleBufferSubpictureRegion, CgRect, CgRect, f32)> =
            Vec::new();
        for region in &subpicture.regions {
            let bf = region.backing_frame;
            let destination = CgRect::new(
                (bf.min_x() - place.x as f64) * horizontal_scale,
                (bf.min_y() - place_bottom) * vertical_scale,
                bf.abs_width() * horizontal_scale,
                bf.abs_height() * vertical_scale,
            );
            if destination.is_empty() {
                continue;
            }
            let destination = clamp_rect_into_size(destination, buffer_size);
            if Self::compute_region_transform(region, destination).is_none() {
                continue;
            }
            let region_bounds = align_rect_to_chroma_blocks(destination, buffer_size);
            let white_ratio = if region.reference_white_signal > 0.0 {
                reference_white_signal / region.reference_white_signal
            } else {
                reference_white_signal
            };
            scheduled_regions.push((region, destination, region_bounds, white_ratio));
        }

        if scheduled_regions.is_empty() {
            return None;
        }

        let mut composited = self
            .buffer_provider
            .provide_from_buffer(pixel_buffer, pixel_buffer.width, pixel_buffer.height)
            .ok()?;

        if !copy_pixel_buffer_contents(pixel_buffer, &mut composited) {
            return None;
        }

        // Software Porter-Duff Source-Over compositing for 32BGRA buffers within aligned bounds.
        if composited.pixel_format == K_CV_PIXEL_FORMAT_TYPE_32BGRA && !composited.planes.is_empty()
        {
            let plane = &mut composited.planes[0];
            for (region, dest, bounds, white_ratio) in scheduled_regions {
                if region.image_pixels.is_empty()
                    || region.image_width == 0
                    || region.image_height == 0
                {
                    continue;
                }
                let bx0 = (bounds.min_x().max(0.0) as usize).min(plane.width);
                let by0 = (bounds.min_y().max(0.0) as usize).min(plane.height);
                let bx1 = (bounds.max_x().ceil().max(0.0) as usize).min(plane.width);
                let by1 = (bounds.max_y().ceil().max(0.0) as usize).min(plane.height);

                for py in by0..by1 {
                    let y_f = py as f64;
                    if y_f < dest.min_y() || y_f >= dest.max_y() {
                        continue;
                    }
                    let sy = (((y_f - dest.min_y()) / dest.abs_height())
                        * region.image_height as f64)
                        .floor() as usize;
                    let sy = sy.min(region.image_height as usize - 1);

                    for px in bx0..bx1 {
                        let x_f = px as f64;
                        if x_f < dest.min_x() || x_f >= dest.max_x() {
                            continue;
                        }
                        let sx = (((x_f - dest.min_x()) / dest.abs_width())
                            * region.image_width as f64)
                            .floor() as usize;
                        let sx = sx.min(region.image_width as usize - 1);

                        let src_idx = sy * region.image_pitch + sx * 4;
                        let dst_idx = py * plane.bytes_per_row + px * 4;
                        if src_idx + 4 > region.image_pixels.len()
                            || dst_idx + 4 > plane.data.len()
                        {
                            continue;
                        }

                        // Source is ARGB (alpha first), destination is BGRA.
                        let sa = (region.image_pixels[src_idx] as f32 / 255.0) * region.alpha;
                        let sr = (region.image_pixels[src_idx + 1] as f32 * white_ratio)
                            .clamp(0.0, 255.0);
                        let sg = (region.image_pixels[src_idx + 2] as f32 * white_ratio)
                            .clamp(0.0, 255.0);
                        let sb = (region.image_pixels[src_idx + 3] as f32 * white_ratio)
                            .clamp(0.0, 255.0);

                        let inv_sa = 1.0 - sa;
                        let db = plane.data[dst_idx] as f32;
                        let dg = plane.data[dst_idx + 1] as f32;
                        let dr = plane.data[dst_idx + 2] as f32;
                        let da = plane.data[dst_idx + 3] as f32;

                        plane.data[dst_idx] = (sb * sa + db * inv_sa).clamp(0.0, 255.0) as u8;
                        plane.data[dst_idx + 1] = (sg * sa + dg * inv_sa).clamp(0.0, 255.0) as u8;
                        plane.data[dst_idx + 2] = (sr * sa + dr * inv_sa).clamp(0.0, 255.0) as u8;
                        plane.data[dst_idx + 3] =
                            (sa * 255.0 + da * inv_sa).clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }

        Some(composited)
    }
}

/// CoreAnimation sublayer snapshot generated by `VLCSampleBufferSubpictureView::drawSubpicture`.
#[derive(Debug, Clone, PartialEq)]
pub struct SubpictureLayerSnapshot {
    pub frame: CgRect,
    pub opacity: f32,
    pub hdr: bool,
    pub preferred_dynamic_range: CADynamicRange,
    pub contents_headroom: f64,
    pub wants_extended_dynamic_range_content: bool,
}

/// Pure-Rust port of `VLCSampleBufferSubpictureView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VLCSampleBufferSubpictureView {
    pub platform: ApplePlatform,
    pub hidden: bool,
    pub frame: CgRect,
    pub sublayers: Vec<SubpictureLayerSnapshot>,
}

impl VLCSampleBufferSubpictureView {
    pub fn new(platform: ApplePlatform) -> Self {
        Self {
            platform,
            hidden: false,
            frame: CgRect::default(),
            sublayers: Vec::new(),
        }
    }

    pub fn draw_subpicture(
        &mut self,
        subpicture: Option<&VLCSampleBufferSubpicture>,
        content_scale_factor: f64,
    ) {
        self.sublayers.clear();
        let Some(subpicture) = subpicture else {
            return;
        };
        let scale = if content_scale_factor > 0.0 {
            content_scale_factor
        } else {
            1.0
        };

        for region in &subpicture.regions {
            let bf = region.backing_frame;
            let frame = CgRect::new(
                bf.x / scale,
                bf.y / scale,
                bf.width / scale,
                bf.height / scale,
            );
            let (preferred_dynamic_range, contents_headroom, wants_edr) = if region.hdr {
                (
                    CADynamicRange::High,
                    K_CG_DEFAULT_HDR_IMAGE_CONTENT_HEADROOM,
                    true,
                )
            } else {
                (CADynamicRange::Standard, 1.0, false)
            };

            self.sublayers.push(SubpictureLayerSnapshot {
                frame,
                opacity: region.alpha,
                hdr: region.hdr,
                preferred_dynamic_range,
                contents_headroom,
                wants_extended_dynamic_range_content: wants_edr,
            });
        }
    }
}

/// Enqueued sample buffer record stored in `SampleBufferDisplayLayer`.
#[derive(Debug, Clone, PartialEq)]
pub struct EnqueuedSampleBuffer {
    pub pixel_buffer: PixelBuffer,
    pub presentation_time_seconds: f64,
    pub ycbcr_matrix: Option<String>,
    pub color_primaries: Option<String>,
    pub transfer_function: Option<String>,
}

/// Pure-Rust representation of `AVSampleBufferDisplayLayer`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SampleBufferDisplayLayer {
    pub status: SampleBufferRenderingStatus,
    pub requires_flush_to_resume_decoding: bool,
    pub error_description: Option<String>,
    pub enqueued: Vec<EnqueuedSampleBuffer>,
    pub flush_count: u64,
}

impl SampleBufferDisplayLayer {
    pub fn new() -> Self {
        Self {
            status: SampleBufferRenderingStatus::Rendering,
            requires_flush_to_resume_decoding: false,
            error_description: None,
            enqueued: Vec::new(),
            flush_count: 0,
        }
    }

    pub fn enqueue_sample_buffer(&mut self, sample: EnqueuedSampleBuffer) {
        self.enqueued.push(sample);
    }

    pub fn flush(&mut self) {
        self.enqueued.clear();
        self.status = SampleBufferRenderingStatus::Rendering;
        self.requires_flush_to_resume_decoding = false;
        self.error_description = None;
        self.flush_count += 1;
    }
}

/// Pure-Rust port of `VLCSampleBufferDisplayView`.
#[derive(Debug, Clone, Default)]
pub struct VLCSampleBufferDisplayView {
    pub frame: CgRect,
    pub is_opaque: bool,
    pub accepts_first_responder: bool,
    pub display_layer: Arc<Mutex<SampleBufferDisplayLayer>>,
}

impl PartialEq for VLCSampleBufferDisplayView {
    fn eq(&self, other: &Self) -> bool {
        if self.frame != other.frame
            || self.is_opaque != other.is_opaque
            || self.accepts_first_responder != other.accepts_first_responder
        {
            return false;
        }
        if Arc::ptr_eq(&self.display_layer, &other.display_layer) {
            return self.display_layer.lock().map(|a| *a == *a).unwrap_or(false);
        }
        let (first, second) =
            if Arc::as_ptr(&self.display_layer).addr() < Arc::as_ptr(&other.display_layer).addr() {
                (&self.display_layer, &other.display_layer)
            } else {
                (&other.display_layer, &self.display_layer)
            };
        match (first.lock(), second.lock()) {
            (Ok(a), Ok(b)) => *a == *b,
            _ => false,
        }
    }
}

impl VLCSampleBufferDisplayView {
    pub fn new() -> Self {
        Self {
            frame: CgRect::default(),
            is_opaque: true,
            accepts_first_responder: true,
            display_layer: Arc::new(Mutex::new(SampleBufferDisplayLayer::new())),
        }
    }
}

/// Display criteria descriptor (`AVDisplayCriteria`).
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayCriteria {
    pub refresh_rate: f32,
    pub matrix: String,
    pub primaries: String,
    pub transfer: String,
    pub dolby_vision: bool,
}

/// Pure-Rust port of `VLCDisplayCriteriaMatcher`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VLCDisplayCriteriaMatcher {
    pub is_display_criteria_matching_enabled: bool,
    pub refresh_rate: f32,
    pub matrix: Option<String>,
    pub primaries: Option<String>,
    pub transfer: Option<String>,
    pub dolby_vision: bool,
    pub installed_display_criteria: bool,
    pub preferred_display_criteria: Option<DisplayCriteria>,
    pub pending_display_criteria: Option<DisplayCriteria>,
}

impl VLCDisplayCriteriaMatcher {
    pub fn new(matching_enabled: bool) -> Self {
        Self {
            is_display_criteria_matching_enabled: matching_enabled,
            ..Self::default()
        }
    }

    pub fn install_display_criteria(&mut self, criteria: Option<DisplayCriteria>) {
        let Some(criteria) = criteria else {
            return;
        };
        if self.is_display_criteria_matching_enabled {
            self.pending_display_criteria = None;
            self.preferred_display_criteria = Some(criteria);
            self.installed_display_criteria = true;
        } else {
            self.pending_display_criteria = Some(criteria);
        }
    }

    pub fn prepare(&mut self) {
        let pending = self.pending_display_criteria.take();
        self.install_display_criteria(pending);
    }

    pub fn match_format_description(
        &mut self,
        matrix: Option<&str>,
        primaries: Option<&str>,
        transfer: Option<&str>,
    ) {
        if self.dolby_vision {
            return;
        }
        let (Some(m), Some(p), Some(t)) = (matrix, primaries, transfer) else {
            return;
        };
        self.match_format_description_with_rate(self.refresh_rate, m, p, t, false);
    }

    pub fn match_video_format(&mut self, format: &VideoFormat) {
        if format.visible_width == 0
            || format.visible_height == 0
            || format.frame_rate == 0
            || format.frame_rate_base == 0
        {
            return;
        }
        let matrix = map_ycbcr_matrix_from_vcs(format.space);
        let primaries = map_color_primaries_from_vcp(format.primaries);
        let transfer = map_transfer_function_from_vtf(format.transfer);
        let (Some(m), Some(p), Some(t)) = (matrix, primaries, transfer) else {
            return;
        };
        let refresh_rate = format.frame_rate as f32 / format.frame_rate_base as f32;
        self.match_format_description_with_rate(
            refresh_rate,
            m,
            p,
            t,
            format.dovi.rpu_present,
        );
    }

    pub fn match_format_description_with_rate(
        &mut self,
        refresh_rate: f32,
        matrix: &str,
        primaries: &str,
        transfer: &str,
        dolby_vision: bool,
    ) {
        if refresh_rate == 0.0 {
            return;
        }
        if (self.refresh_rate - refresh_rate).abs() <= f32::EPSILON
            && self.dolby_vision == dolby_vision
            && self.matrix.as_deref() == Some(matrix)
            && self.primaries.as_deref() == Some(primaries)
            && self.transfer.as_deref() == Some(transfer)
        {
            return;
        }

        let criteria = DisplayCriteria {
            refresh_rate,
            matrix: matrix.to_owned(),
            primaries: primaries.to_owned(),
            transfer: transfer.to_owned(),
            dolby_vision,
        };
        self.refresh_rate = refresh_rate;
        self.dolby_vision = dolby_vision;
        self.matrix = Some(matrix.to_owned());
        self.primaries = Some(primaries.to_owned());
        self.transfer = Some(transfer.to_owned());
        self.install_display_criteria(Some(criteria));
    }

    pub fn close(&mut self) {
        self.pending_display_criteria = None;
        if self.installed_display_criteria {
            self.preferred_display_criteria = None;
        }
        self.installed_display_criteria = false;
    }
}

pub fn map_ycbcr_matrix_from_vcs(space: ColorSpace) -> Option<&'static str> {
    match space {
        ColorSpace::Bt601 => Some("ITU_R_601_4"),
        ColorSpace::Bt709 => Some("ITU_R_709_2"),
        ColorSpace::Bt2020 => Some("ITU_R_2020"),
        ColorSpace::Undef => None,
    }
}

pub fn map_color_primaries_from_vcp(primaries: ColorPrimaries) -> Option<&'static str> {
    match primaries {
        ColorPrimaries::Bt601_525 => Some("SMPTE_C"),
        ColorPrimaries::Bt601_625 => Some("EBU_3213"),
        ColorPrimaries::Bt709 => Some("ITU_R_709_2"),
        ColorPrimaries::Bt2020 => Some("ITU_R_2020"),
        ColorPrimaries::DciP3 => Some("P3_D65"),
        ColorPrimaries::Undef => None,
    }
}

pub fn map_transfer_function_from_vtf(transfer: TransferFunction) -> Option<&'static str> {
    match transfer {
        TransferFunction::Srgb => Some("IEC_sRGB"),
        TransferFunction::Bt709 => Some("ITU_R_709_2"),
        TransferFunction::SmpteSt2084Pq => Some("SMPTE_ST_2084_PQ"),
        TransferFunction::Hlg => Some("ITU_R_2100_HLG"),
        TransferFunction::Undef => None,
    }
}

/// Computes CoreGraphics backing frame for a rendered subpicture region (`RegionBackingFrame`).
pub fn region_backing_frame(display_height: u32, r: &SubpictureRegionRendered) -> CgRect {
    let y = display_height as i32 - r.place.height as i32 - r.place.y;
    CgRect::new(
        r.place.x as f64,
        y as f64,
        r.place.width as f64,
        r.place.height as f64,
    )
}

/// Converts a `VlcTick` to floating-point seconds (`secf_from_vlc_tick`).
pub fn secf_from_vlc_tick(tick: VlcTick) -> f64 {
    tick as f64 / CLOCK_FREQ as f64
}

/// Converts floating-point seconds to `VlcTick` (`vlc_tick_from_sec(double)`).
pub fn vlc_tick_from_sec_f64(sec: f64) -> VlcTick {
    (sec * CLOCK_FREQ as f64).round() as VlcTick
}

/// Window configuration passed into `VLCSampleBufferDisplay::open`.
#[derive(Debug, Clone, PartialEq)]
pub struct VoutWindowConfig {
    pub window_type: WindowType,
    pub has_nsobject: bool,
    pub platform: ApplePlatform,
    pub bounds: CgSize,
    pub content_scale_factor: f64,
    pub display_criteria_matching_enabled: bool,
}

impl Default for VoutWindowConfig {
    fn default() -> Self {
        Self {
            window_type: WindowType::NsObject,
            has_nsobject: true,
            platform: ApplePlatform::MacOS,
            bounds: CgSize::new(1920.0, 1080.0),
            content_scale_factor: 1.0,
            display_criteria_matching_enabled: false,
        }
    }
}

/// Configuration passed into `VLCSampleBufferDisplay::open`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VoutDisplayConfig {
    pub window: VoutWindowConfig,
    pub display_width: u32,
    pub display_height: u32,
    pub force: bool,
    pub force_darwin_legacy_display: bool,
    pub has_cvpx_video_context: bool,
}

/// Picture-in-Picture controller state bridged via `CreatePipController`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PipControllerState {
    pub attached_display_layer: bool,
}

/// Pure-Rust port of `VLCSampleBufferDisplay` and VLC module callbacks.
pub struct VLCSampleBufferDisplay {
    pub platform: ApplePlatform,
    pub window_bounds: CgSize,
    pub content_scale_factor: f64,
    pub display_size: CgSize,
    pub place: VoutDisplayPlace,
    pub format: VideoFormat,
    pub converter: Option<CvpConverter>,
    pub is_picture_in_picture_active: AtomicBool,
    pub has_logged_compositing_failure: AtomicBool,
    pub display_view: Option<VLCSampleBufferDisplayView>,
    pub display_layer: Option<Arc<Mutex<SampleBufferDisplayLayer>>>,
    pub spu_view: Option<VLCSampleBufferSubpictureView>,
    pub subpicture: Option<VLCSampleBufferSubpicture>,
    pub rotation_context_vt: Option<VLCPixelBufferRotationContextVT>,
    pub rotation_context_ci: Option<VLCPixelBufferRotationContextCI>,
    pub use_vt_rotation: bool,
    pub subpicture_compositor: Option<VLCSubpictureCompositor>,
    pub display_mode_matcher: Option<VLCDisplayCriteriaMatcher>,
    pub pip_controller: Option<PipControllerState>,
    pub logs: Vec<String>,
}

impl VLCSampleBufferDisplay {
    /// Opens the display module (`Open` + `initWithVoutDisplay`).
    pub fn open(
        cfg: &VoutDisplayConfig,
        fmt: &VideoFormat,
        place: VoutDisplayPlace,
    ) -> VlcResult<Self> {
        if cfg.force_darwin_legacy_display {
            return Err(VlcError::Generic("forced darwin legacy display".into()));
        }
        if !cfg.force && fmt.projection_mode != ProjectionMode::Rectangular {
            return Err(VlcError::Unsupported(
                "360 projection is not supported without force".into(),
            ));
        }
        if cfg.window.window_type != WindowType::NsObject || !cfg.window.has_nsobject {
            return Err(VlcError::NoObj);
        }

        let converter = if !cfg.has_cvpx_video_context {
            Some(CvpConverter::create(fmt))
        } else {
            None
        };

        let mut display_mode_matcher = if matches!(
            cfg.window.platform,
            ApplePlatform::TvOS | ApplePlatform::VisionOS
        ) {
            Some(VLCDisplayCriteriaMatcher::new(
                cfg.window.display_criteria_matching_enabled,
            ))
        } else {
            None
        };

        let display_format = converter.as_ref().map(|c| &c.fmt_out).unwrap_or(fmt);
        if let Some(matcher) = display_mode_matcher.as_mut() {
            matcher.match_video_format(display_format);
        }

        Ok(Self {
            platform: cfg.window.platform,
            window_bounds: cfg.window.bounds,
            content_scale_factor: cfg.window.content_scale_factor.max(1.0),
            display_size: CgSize::new(cfg.display_width as f64, cfg.display_height as f64),
            place,
            format: fmt.clone(),
            converter,
            is_picture_in_picture_active: AtomicBool::new(false),
            has_logged_compositing_failure: AtomicBool::new(false),
            display_view: None,
            display_layer: None,
            spu_view: None,
            subpicture: None,
            rotation_context_vt: None,
            rotation_context_ci: None,
            use_vt_rotation: true,
            subpicture_compositor: None,
            display_mode_matcher,
            pip_controller: Some(PipControllerState::default()),
            logs: Vec::new(),
        })
    }

    /// Computes view frame from `vout_display_place_t` (`frameForPlace:`).
    pub fn frame_for_place(&self, place: &VoutDisplayPlace) -> CgRect {
        let mut frame = CgRect::new(
            place.x as f64,
            place.y as f64,
            place.width as f64,
            place.height as f64,
        );
        let scale = self.content_scale_factor.max(1.0);
        frame.x /= scale;
        frame.y /= scale;
        frame.width /= scale;
        frame.height /= scale;
        if self.platform == ApplePlatform::MacOS {
            frame.y = self.window_bounds.height - frame.y - frame.height;
        }
        frame
    }

    /// Initializes display and subpicture views (`prepareDisplay`).
    pub fn prepare_display(&mut self) {
        if self.display_layer.is_some() {
            return;
        }

        let mut display_view = VLCSampleBufferDisplayView::new();
        let mut spu_view = VLCSampleBufferSubpictureView::new(self.platform);

        if let Some(matcher) = self.display_mode_matcher.as_mut() {
            matcher.prepare();
        }

        display_view.frame = self.frame_for_place(&self.place);
        spu_view.frame = CgRect::new(
            0.0,
            0.0,
            self.window_bounds.width,
            self.window_bounds.height,
        );

        let layer = Arc::clone(&display_view.display_layer);
        self.display_view = Some(display_view);
        self.spu_view = Some(spu_view);
        self.display_layer = Some(layer);

        if let Some(pip) = self.pip_controller.as_mut() {
            pip.attached_display_layer = true;
        }
    }

    /// Flushes `AVSampleBufferDisplayLayer` when recoverable (`flushToResumeDecoding`).
    pub fn flush_to_resume_decoding(&mut self) {
        let Some(layer_arc) = self.display_layer.as_ref() else {
            return;
        };
        if let Ok(mut layer) = layer_arc.lock() {
            if layer.status != SampleBufferRenderingStatus::Failed {
                return;
            }
            if !layer.requires_flush_to_resume_decoding {
                let err = layer
                    .error_description
                    .as_deref()
                    .unwrap_or("unknown error");
                self.logs
                    .push(format!("display layer failed permanently: {err}"));
                return;
            }
            layer.flush();
        }
    }

    /// Updates video placement (`PlacementChanged` -> `placeVideo:`).
    pub fn placement_changed(&mut self, new_place: VoutDisplayPlace) -> VlcResult<()> {
        self.place = new_place;
        let frame = self.frame_for_place(&new_place);
        if let Some(view) = self.display_view.as_mut() {
            view.frame = frame;
        }
        Ok(())
    }

    /// Updates video format and recreates converter if needed (`UpdateFormat`).
    pub fn update_format(
        &mut self,
        fmt: &VideoFormat,
        has_cvpx_video_context: bool,
    ) -> VlcResult<()> {
        let converter = if !has_cvpx_video_context {
            Some(CvpConverter::create(fmt))
        } else {
            None
        };
        self.converter = converter;
        self.format = fmt.clone();
        let display_format = self.converter.as_ref().map(|c| &c.fmt_out).unwrap_or(fmt);
        if let Some(matcher) = self.display_mode_matcher.as_mut() {
            matcher.match_video_format(display_format);
        }
        Ok(())
    }

    /// Attaches HDR10 mastering display and content light level metadata (`attachHDRMetadataFromFormat:toPixelBuffer:`).
    pub fn attach_hdr_metadata_from_format(
        format: &VideoFormat,
        pixel_buffer: &mut PixelBuffer,
    ) {
        if format.mastering.max_luminance != 0 {
            let bytes = format.mastering.to_be_bytes().to_vec();
            pixel_buffer.set_attachment(
                K_CV_IMAGE_BUFFER_MASTERING_DISPLAY_COLOR_VOLUME_KEY,
                PixelBufferAttachment::Bytes(bytes),
                AttachmentMode::ShouldPropagate,
            );
        }
        if format.lighting.max_cll != 0 || format.lighting.max_fall != 0 {
            let bytes = format.lighting.to_be_bytes().to_vec();
            pixel_buffer.set_attachment(
                K_CV_IMAGE_BUFFER_CONTENT_LIGHT_LEVEL_INFO_KEY,
                PixelBufferAttachment::Bytes(bytes),
                AttachmentMode::ShouldPropagate,
            );
        }
    }

    /// Updates PiP state (`pictureInPictureStateChanged:`).
    pub fn picture_in_picture_state_changed(&mut self, is_active: bool) {
        if is_active {
            self.has_logged_compositing_failure
                .store(false, Ordering::SeqCst);
        }
        self.is_picture_in_picture_active
            .store(is_active, Ordering::SeqCst);

        let scale = self.content_scale_factor;
        if let Some(spu_view) = self.spu_view.as_mut() {
            spu_view.hidden = is_active;
            if !is_active {
                spu_view.draw_subpicture(self.subpicture.as_ref(), scale);
            }
        }
        self.logs.push(format!(
            "picture in picture {}",
            if is_active { "started" } else { "stopped" }
        ));
    }

    fn update_subpicture_regions(&mut self, subpicture: &VlcRenderSubpicture) {
        let Some(spu) = self.subpicture.as_mut() else {
            return;
        };
        let display_height = self.display_size.height.max(0.0) as u32;
        let mut regions = Vec::with_capacity(subpicture.regions.len());

        for r in &subpicture.regions {
            let hdr = matches!(
                r.picture.format.transfer,
                TransferFunction::SmpteSt2084Pq | TransferFunction::Hlg
            );
            let pixels_offset = (r.picture.format.y_offset as usize)
                .saturating_mul(r.picture.pitch)
                .saturating_add(
                    (r.picture.format.x_offset as usize).saturating_mul(r.picture.pixel_pitch),
                );
            let sliced = if pixels_offset < r.picture.pixels.len() {
                r.picture.pixels[pixels_offset..].to_vec()
            } else {
                Vec::new()
            };
            regions.push(VLCSampleBufferSubpictureRegion {
                backing_frame: region_backing_frame(display_height, r),
                image_width: r.picture.format.visible_width,
                image_height: r.picture.format.visible_height,
                image_pitch: r.picture.pitch,
                image_pixels: sliced,
                alpha: r.alpha as f32 / 255.0,
                hdr,
                reference_white_signal: reference_white_signal_for_transfer_function(
                    r.picture.format.transfer,
                ),
            });
        }
        spu.regions = regions;
    }

    /// Checks whether the subpicture changed and updates cached regions (`IsSubpictureDrawNeeded`).
    pub fn is_subpicture_draw_needed(
        &mut self,
        subpicture: Option<&VlcRenderSubpicture>,
    ) -> bool {
        let Some(subpicture) = subpicture else {
            if self.subpicture.is_none() {
                return false;
            }
            self.subpicture = None;
            return true;
        };

        let needs_rebuild = match &self.subpicture {
            None => true,
            Some(current) => current.order != subpicture.order,
        };

        if needs_rebuild {
            self.subpicture = Some(VLCSampleBufferSubpicture {
                regions: Vec::new(),
                order: subpicture.order,
            });
            self.update_subpicture_regions(subpicture);
            return true;
        }

        let display_height = self.display_size.height.max(0.0) as u32;
        let current = self.subpicture.as_ref().expect("checked above");
        let draw = if subpicture.regions.len() != current.regions.len() {
            true
        } else {
            subpicture
                .regions
                .iter()
                .zip(current.regions.iter())
                .any(|(r, existing)| {
                    let new_rect = region_backing_frame(display_height, r);
                    !existing.backing_frame.approx_eq(new_rect)
                })
        };

        if !draw {
            return false;
        }

        self.update_subpicture_regions(subpicture);
        true
    }

    /// Renders a subpicture into `spu_view` if changed (`RenderSubpicture`).
    pub fn render_subpicture(&mut self, spu: Option<&VlcRenderSubpicture>) {
        if !self.is_subpicture_draw_needed(spu) {
            return;
        }
        let scale = self.content_scale_factor;
        if let Some(spu_view) = self.spu_view.as_mut() {
            spu_view.draw_subpicture(self.subpicture.as_ref(), scale);
        }
    }

    fn active_rotation_context(&mut self) -> &mut dyn VLCPixelBufferRotationContext {
        if self.use_vt_rotation {
            self.rotation_context_vt
                .get_or_insert_with(VLCPixelBufferRotationContextVT::new)
        } else {
            self.rotation_context_ci
                .get_or_insert_with(VLCPixelBufferRotationContextCI::new)
        }
    }

    /// Renders a video picture at `date` given current VLC clock `now` and CoreAnimation clock `ca_now` (`RenderPicture`).
    pub fn render_picture(
        &mut self,
        pic: &Picture,
        date: VlcTick,
        now: VlcTick,
        ca_now: f64,
    ) -> VlcResult<()> {
        if let Some((rot, flip)) = rotation_and_flip_for_orientation(self.format.orientation) {
            let ctx = self.active_rotation_context();
            ctx.set_flip(flip);
            ctx.set_rotation(rot);
        } else {
            self.rotation_context_vt = None;
            self.rotation_context_ci = None;
        }

        let Some(layer_arc) = self.display_layer.as_ref().map(Arc::clone) else {
            return Ok(());
        };
        if let Ok(layer) = layer_arc.lock() {
            if layer.status == SampleBufferRenderingStatus::Failed {
                return Ok(());
            }
        }

        let converted;
        let dst = if let Some(conv) = self.converter.as_ref() {
            converted = conv.convert(pic);
            &converted
        } else {
            pic
        };

        let Some(mut pixel_buffer) = dst.cvpx_buffer.clone() else {
            self.logs
                .push("No pixelBuffer ref attached to pic!".to_owned());
            return Err(VlcError::InvalidArg("missing CVPX pixel buffer".into()));
        };

        if self.format.orientation != VideoOrientation::Normal {
            let rotated = self.active_rotation_context().rotate(&pixel_buffer);
            if let Ok(buf) = rotated {
                pixel_buffer = buf;
            }
        }

        if self.is_picture_in_picture_active.load(Ordering::SeqCst) {
            if let Some(subpic) = self.subpicture.as_ref() {
                let compositor = self
                    .subpicture_compositor
                    .get_or_insert_with(VLCSubpictureCompositor::new);
                if let Some(composited) =
                    compositor.composite_subpicture(subpic, &pixel_buffer, &self.place, self.display_size)
                {
                    pixel_buffer = composited;
                } else if !subpic.regions.is_empty()
                    && !self
                        .has_logged_compositing_failure
                        .load(Ordering::SeqCst)
                {
                    if !is_pixel_format_compositable(pixel_buffer.pixel_format) {
                        let fourcc = VlcFourcc(pixel_buffer.pixel_format.swap_bytes());
                        self.logs.push(format!(
                            "Subpictures not drawn in picture in picture: unsupported pixel format {fourcc}"
                        ));
                    } else {
                        self.logs.push(
                            "Subpicture compositing failed, rendering without subpictures".to_owned(),
                        );
                    }
                    self.has_logged_compositing_failure
                        .store(true, Ordering::SeqCst);
                }
            }
        }

        pixel_buffer.set_attachment(
            K_CV_IMAGE_BUFFER_PIXEL_ASPECT_RATIO_KEY,
            PixelBufferAttachment::AspectRatio {
                horizontal: self.format.sar_num,
                vertical: self.format.sar_den,
            },
            AttachmentMode::ShouldPropagate,
        );

        Self::attach_hdr_metadata_from_format(&dst.format, &mut pixel_buffer);

        let matrix = map_ycbcr_matrix_from_vcs(dst.format.space).map(str::to_owned);
        let primaries = map_color_primaries_from_vcp(dst.format.primaries).map(str::to_owned);
        let transfer = map_transfer_function_from_vtf(dst.format.transfer).map(str::to_owned);
        if let Some(matcher) = self.display_mode_matcher.as_mut() {
            matcher.match_format_description(
                matrix.as_deref(),
                primaries.as_deref(),
                transfer.as_deref(),
            );
        }

        let ca_now_ts = vlc_tick_from_sec_f64(ca_now);
        let diff = date.saturating_sub(now);
        let ca_date = secf_from_vlc_tick(ca_now_ts.saturating_add(diff));

        let sample = EnqueuedSampleBuffer {
            pixel_buffer,
            presentation_time_seconds: ca_date,
            ycbcr_matrix: matrix,
            color_primaries: primaries,
            transfer_function: transfer,
        };

        if let Ok(mut layer) = layer_arc.lock() {
            layer.enqueue_sample_buffer(sample);
        }

        Ok(())
    }

    /// VLC `prepare` callback (`Prepare`).
    pub fn prepare(
        &mut self,
        pic: Option<&Picture>,
        subpicture: Option<&VlcRenderSubpicture>,
        date: VlcTick,
        now: VlcTick,
        ca_now: f64,
    ) -> VlcResult<()> {
        self.prepare_display();
        self.render_subpicture(subpicture);
        if let Some(pic) = pic {
            self.render_picture(pic, date, now, ca_now)?;
        }
        Ok(())
    }

    /// VLC `display` callback (`Display` — intentionally a no-op pacing hook).
    pub fn display(&mut self, _pic: Option<&Picture>) {}

    /// Closes the display module and detaches views/PiP (`Close` + `close`).
    pub fn close(&mut self) {
        self.converter = None;
        if let Some(matcher) = self.display_mode_matcher.as_mut() {
            matcher.close();
        }
        self.display_view = None;
        self.spu_view = None;
        self.display_layer = None;
        self.pip_controller = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orientation_and_rotation_mappings_match_upstream() {
        assert_eq!(
            orientation_for_rotation_and_flip(
                VLCSampleBufferPixelRotation::Cw90,
                VLCSampleBufferPixelFlip::H
            ),
            CGImagePropertyOrientation::LeftMirrored
        );
        assert_eq!(
            orientation_for_rotation_and_flip(
                VLCSampleBufferPixelRotation::Deg180,
                VLCSampleBufferPixelFlip::HV
            ),
            CGImagePropertyOrientation::Up
        );
        assert_eq!(
            rotation_and_flip_for_orientation(VideoOrientation::Transposed),
            Some((
                VLCSampleBufferPixelRotation::Cw90,
                VLCSampleBufferPixelFlip::H
            ))
        );
        assert_eq!(
            rotation_and_flip_for_orientation(VideoOrientation::Normal),
            None
        );
    }

    #[test]
    fn hdr_metadata_and_reference_white_signal() {
        let mut fmt = VideoFormat::default();
        fmt.mastering = MasteringDisplayMetadata {
            primaries: [34000, 16000, 13250, 34500, 7500, 3000],
            white_point: [15635, 16450],
            max_luminance: 10_000_000,
            min_luminance: 50,
        };
        fmt.lighting = ContentLightLevelMetadata {
            max_cll: 1000,
            max_fall: 400,
        };

        let mut buf = PixelBuffer::new_packed(16, 16, K_CV_PIXEL_FORMAT_TYPE_32BGRA, 4);
        VLCSampleBufferDisplay::attach_hdr_metadata_from_format(&fmt, &mut buf);

        assert_eq!(
            buf.get_attachment(K_CV_IMAGE_BUFFER_MASTERING_DISPLAY_COLOR_VOLUME_KEY),
            Some(&PixelBufferAttachment::Bytes(
                fmt.mastering.to_be_bytes().to_vec()
            ))
        );
        assert_eq!(
            buf.get_attachment(K_CV_IMAGE_BUFFER_CONTENT_LIGHT_LEVEL_INFO_KEY),
            Some(&PixelBufferAttachment::Bytes(vec![0x03, 0xE8, 0x01, 0x90]))
        );
        assert!(
            (reference_white_signal_for_transfer_function(TransferFunction::SmpteSt2084Pq) - 0.58)
                .abs()
                < 1e-6
        );
        assert!(
            (reference_white_signal_for_transfer_function(TransferFunction::Hlg) - 0.75).abs()
                < 1e-6
        );
    }

    #[test]
    fn geometry_helpers_clamp_and_align_chroma() {
        let clamped = clamp_rect_into_size(
            CgRect::new(90.0, -5.0, 20.0, 15.0),
            CgSize::new(100.0, 100.0),
        );
        assert_eq!(clamped, CgRect::new(80.0, 0.0, 20.0, 15.0));

        let aligned = align_rect_to_chroma_blocks(
            CgRect::new(1.2, 3.7, 4.1, 4.1),
            CgSize::new(10.0, 10.0),
        );
        assert_eq!(aligned, CgRect::new(0.0, 2.0, 6.0, 6.0));
    }

    #[test]
    fn open_prepare_render_and_pip_compositing_lifecycle() {
        let mut cfg = VoutDisplayConfig::default();
        cfg.display_width = 8;
        cfg.display_height = 8;
        cfg.window.platform = ApplePlatform::IOS;
        cfg.window.bounds = CgSize::new(8.0, 8.0);
        cfg.window.content_scale_factor = 2.0;

        let mut fmt = VideoFormat::default();
        fmt.chroma = VLC_CODEC_I420;
        fmt.visible_width = 8;
        fmt.visible_height = 8;
        fmt.sar_num = 1;
        fmt.sar_den = 1;

        assert_eq!(
            cvpx_target_chroma_for_input(VLC_CODEC_I420),
            VLC_CODEC_CVPX_NV12
        );
        assert_eq!(
            cvpx_target_chroma_for_input(VLC_CODEC_P010),
            VLC_CODEC_CVPX_P010
        );

        let mut display = VLCSampleBufferDisplay::open(
            &cfg,
            &fmt,
            VoutDisplayPlace {
                x: 0,
                y: 0,
                width: 8,
                height: 8,
            },
        )
        .expect("display should open");

        let pic = Picture {
            format: fmt.clone(),
            pitch: 32,
            pixel_pitch: 4,
            pixels: vec![0u8; 8 * 32],
            cvpx_buffer: None,
        };

        let spu = VlcRenderSubpicture {
            order: 42,
            regions: vec![SubpictureRegionRendered {
                picture: Picture {
                    format: VideoFormat {
                        visible_width: 4,
                        visible_height: 4,
                        ..VideoFormat::default()
                    },
                    pitch: 16,
                    pixel_pitch: 4,
                    pixels: vec![255u8; 4 * 16],
                    cvpx_buffer: None,
                },
                place: VoutDisplayPlace {
                    x: 2,
                    y: 2,
                    width: 4,
                    height: 4,
                },
                alpha: 255,
            }],
        };

        display
            .prepare(Some(&pic), Some(&spu), vlc_tick_from_ms(1050), vlc_tick_from_ms(1000), 10.0)
            .expect("prepare should succeed");

        let layer_arc = display.display_layer.as_ref().expect("layer initialized");
        let layer = layer_arc.lock().expect("layer lock");
        assert_eq!(layer.enqueued.len(), 1);
        assert!((layer.enqueued[0].presentation_time_seconds - 10.05).abs() < 1e-6);
        drop(layer);

        assert_eq!(
            display.spu_view.as_ref().map(|v| v.sublayers.len()),
            Some(1)
        );
        display.picture_in_picture_state_changed(true);
        assert!(display.spu_view.as_ref().map(|v| v.hidden).unwrap_or(false));

        display.close();
        assert!(display.display_layer.is_none());
    }

    #[test]
    fn flush_to_resume_decoding_respects_recoverability() {
        let cfg = VoutDisplayConfig::default();
        let fmt = VideoFormat::default();
        let mut display = VLCSampleBufferDisplay::open(
            &cfg,
            &fmt,
            VoutDisplayPlace {
                x: 0,
                y: 0,
                width: 100,
                height: 100,
            },
        )
        .unwrap();
        display.prepare_display();

        {
            let layer_arc = display.display_layer.as_ref().unwrap();
            let mut layer = layer_arc.lock().unwrap();
            layer.status = SampleBufferRenderingStatus::Failed;
            layer.requires_flush_to_resume_decoding = false;
            layer.error_description = Some("decoder lost".into());
        }
        display.flush_to_resume_decoding();
        assert_eq!(
            display.display_layer.as_ref().unwrap().lock().unwrap().flush_count,
            0
        );

        {
            let layer_arc = display.display_layer.as_ref().unwrap();
            let mut layer = layer_arc.lock().unwrap();
            layer.requires_flush_to_resume_decoding = true;
        }
        display.flush_to_resume_decoding();
        let layer = display.display_layer.as_ref().unwrap().lock().unwrap();
        assert_eq!(layer.flush_count, 1);
        assert_eq!(layer.status, SampleBufferRenderingStatus::Rendering);
    }

    #[test]
    fn display_view_partial_eq_handles_shared_and_distinct_layers() {
        let view_a = VLCSampleBufferDisplayView::new();
        let view_a_clone = view_a.clone();
        let view_b = VLCSampleBufferDisplayView::new();

        assert_eq!(view_a, view_a);
        assert_eq!(view_a, view_a_clone);
        assert_eq!(view_a, view_b);

        view_b.display_layer.lock().unwrap().flush();
        assert_ne!(view_a, view_b);
        assert_eq!(view_a, view_a_clone);
    }
}
