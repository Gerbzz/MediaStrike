//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/orient.c`
//! (and companion `modules/video_chroma/orient.h`).
//!
//! Upstream provenance:
//! - File: `modules/video_chroma/orient.c` ("image reorientation video conversion")
//! - Copyright (C) 2000-2006 VLC authors and VideoLAN
//! - Copyright (C) 2010 Laurent Aimar
//! - Copyright (C) 2012 Rémi Denis-Courmont
//! - Authors: Samuel Hocevar, Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Maximum number of planes for a picture (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Maximum log2 byte-width order for plane transforms (`PLANE_TRANSFORM_MAX_ORDER`).
/// Orders 0, 1, 2, 3 correspond to 8-bit, 16-bit, 32-bit, and 64-bit samples.
pub const PLANE_TRANSFORM_MAX_ORDER: usize = 3;

/// VLC module metadata matching `vlc_module_begin()` in `orient.c`.
pub const MODULE_DESCRIPTION: &str = "Video reorientation";
pub const MODULE_SHORTNAME: &str = "Reorient";
pub const MODULE_CAPABILITY: &str = "video converter";
pub const MODULE_SCORE: i32 = 200;

// Common chroma FourCC constants referenced by `orient.c` and chroma tables.
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
pub const VLC_CODEC_NV61: VlcFourcc = VlcFourcc::from_bytes(*b"NV61");
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");
pub const VLC_CODEC_NV42: VlcFourcc = VlcFourcc::from_bytes(*b"NV42");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");
pub const VLC_CODEC_P210: VlcFourcc = VlcFourcc::from_bytes(*b"P210");
pub const VLC_CODEC_P410: VlcFourcc = VlcFourcc::from_bytes(*b"P410");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_RGB32: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_RGB565: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");

/// Picture orientation (`video_orientation_t` from `vlc_es.h`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,     // ORIENT_NORMAL
    TopRight = 1,    // ORIENT_HFLIPPED
    BottomLeft = 2,  // ORIENT_VFLIPPED
    BottomRight = 3, // ORIENT_ROTATED_180
    LeftTop = 4,     // ORIENT_TRANSPOSED
    LeftBottom = 5,  // ORIENT_ROTATED_270
    RightTop = 6,    // ORIENT_ROTATED_90
    RightBottom = 7, // ORIENT_ANTI_TRANSPOSED
}

impl VideoOrientation {
    pub const NORMAL: Self = Self::TopLeft;
    pub const HFLIPPED: Self = Self::TopRight;
    pub const VFLIPPED: Self = Self::BottomLeft;
    pub const ROTATED_180: Self = Self::BottomRight;
    pub const TRANSPOSED: Self = Self::LeftTop;
    pub const ROTATED_270: Self = Self::LeftBottom;
    pub const ROTATED_90: Self = Self::RightTop;
    pub const ANTI_TRANSPOSED: Self = Self::RightBottom;

    /// Constructs from raw `0..=7` discriminant.
    pub const fn from_raw(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::TopLeft),
            1 => Some(Self::TopRight),
            2 => Some(Self::BottomLeft),
            3 => Some(Self::BottomRight),
            4 => Some(Self::LeftTop),
            5 => Some(Self::LeftBottom),
            6 => Some(Self::RightTop),
            7 => Some(Self::RightBottom),
            _ => None,
        }
    }

    /// Converts an EXIF orientation tag (`1..=8`) to `VideoOrientation` (`ORIENT_FROM_EXIF`).
    pub const fn from_exif(exif: u32) -> Option<Self> {
        if exif < 1 || exif > 8 {
            return None;
        }
        let raw = ((0x5764_2310u32 >> (4 * (exif - 1))) & 7) as u8;
        Self::from_raw(raw)
    }

    /// Converts to an EXIF orientation tag (`1..=8`) (`ORIENT_TO_EXIF`).
    pub const fn to_exif(self) -> u32 {
        (0x7685_3421u32 >> (4 * (self as u32))) & 15
    }

    /// Returns true if the orientation is mirrored (`ORIENT_IS_MIRROR`, odd parity).
    pub const fn is_mirror(self) -> bool {
        (self as u8).count_ones() % 2 != 0
    }

    /// Returns true if the orientation swaps width and height (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }

    /// Applies horizontal flip (`ORIENT_HFLIP`).
    pub const fn hflip(self) -> Self {
        match Self::from_raw((self as u8) ^ 1) {
            Some(o) => o,
            None => Self::TopLeft,
        }
    }

    /// Applies vertical flip (`ORIENT_VFLIP`).
    pub const fn vflip(self) -> Self {
        match Self::from_raw((self as u8) ^ 2) {
            Some(o) => o,
            None => Self::TopLeft,
        }
    }

    /// Applies 180-degree rotation (`ORIENT_ROTATE_180`).
    pub const fn rotate_180(self) -> Self {
        match Self::from_raw((self as u8) ^ 3) {
            Some(o) => o,
            None => Self::TopLeft,
        }
    }

    /// Converts orientation value to the matching `VideoTransform`.
    pub const fn as_transform(self) -> VideoTransform {
        match self {
            Self::TopLeft => VideoTransform::Identity,
            Self::TopRight => VideoTransform::HFlip,
            Self::BottomLeft => VideoTransform::VFlip,
            Self::BottomRight => VideoTransform::R180,
            Self::LeftTop => VideoTransform::Transpose,
            Self::LeftBottom => VideoTransform::R270,
            Self::RightTop => VideoTransform::R90,
            Self::RightBottom => VideoTransform::AntiTranspose,
        }
    }
}

/// Video reorientation transform (`video_transform_t` from `vlc_es.h`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransform {
    #[default]
    Identity = 0,
    HFlip = 1,
    VFlip = 2,
    R180 = 3,
    Transpose = 4,
    R270 = 5,
    R90 = 6,
    AntiTranspose = 7,
}

impl VideoTransform {
    /// Returns true if the transform is mirrored (`ORIENT_IS_MIRROR`).
    pub const fn is_mirror(self) -> bool {
        (self as u8).count_ones() % 2 != 0
    }

    /// Returns true if the transform swaps width and height (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }

    /// Returns the inverse transform (`transform_Inverse`).
    pub const fn inverse(self) -> Self {
        match self {
            Self::R90 => Self::R270,
            Self::R270 => Self::R90,
            other => other,
        }
    }

    /// Converts transform value to the corresponding `VideoOrientation`.
    pub const fn as_orientation(self) -> VideoOrientation {
        match self {
            Self::Identity => VideoOrientation::TopLeft,
            Self::HFlip => VideoOrientation::TopRight,
            Self::VFlip => VideoOrientation::BottomLeft,
            Self::R180 => VideoOrientation::BottomRight,
            Self::Transpose => VideoOrientation::LeftTop,
            Self::R270 => VideoOrientation::LeftBottom,
            Self::R90 => VideoOrientation::RightTop,
            Self::AntiTranspose => VideoOrientation::RightBottom,
        }
    }
}

/// Decomposes a transform into clockwise angle `(0, 90, 180, 270)` and horizontal flip.
const fn transform_get_basic_ops(transform: VideoTransform) -> (u32, bool) {
    let hflip = transform.is_mirror();
    let angle = match transform {
        VideoTransform::R90 | VideoTransform::Transpose => 90,
        VideoTransform::R180 | VideoTransform::VFlip => 180,
        VideoTransform::R270 | VideoTransform::AntiTranspose => 270,
        VideoTransform::HFlip | VideoTransform::Identity => 0,
    };
    (angle, hflip)
}

/// Reconstructs a `VideoTransform` from basic `(angle, hflip)` operations.
const fn transform_from_basic_ops(angle: u32, hflip: bool) -> VideoTransform {
    match angle {
        90 => {
            if hflip {
                VideoTransform::Transpose
            } else {
                VideoTransform::R90
            }
        }
        180 => {
            if hflip {
                VideoTransform::VFlip
            } else {
                VideoTransform::R180
            }
        }
        270 => {
            if hflip {
                VideoTransform::AntiTranspose
            } else {
                VideoTransform::R270
            }
        }
        _ => {
            if hflip {
                VideoTransform::HFlip
            } else {
                VideoTransform::Identity
            }
        }
    }
}

/// Computes the transform required to convert `src` orientation into `dst` orientation
/// (`video_format_GetTransform`).
pub const fn video_format_get_transform(
    src: VideoOrientation,
    dst: VideoOrientation,
) -> VideoTransform {
    let (angle1, hflip1) = transform_get_basic_ops(src.as_transform());
    let (angle2, hflip2) = transform_get_basic_ops(dst.as_transform().inverse());
    let angle = (angle1 + angle2) % 360;
    let hflip = hflip1 ^ hflip2;
    transform_from_basic_ops(angle, hflip)
}

/// Minimal `video_format_t` representation carrying geometry, chroma, SAR, and orientation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub orientation: VideoOrientation,
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            x_offset: 0,
            y_offset: 0,
            visible_width: width,
            visible_height: height,
            sar_num: 1,
            sar_den: 1,
            orientation: VideoOrientation::NORMAL,
        }
    }

    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma == other.chroma
    }

    /// Applies `transform` to this format in place (`video_format_TransformBy`).
    pub fn transform_by(&mut self, transform: VideoTransform) {
        let (angle1, hflip1) = transform_get_basic_ops(transform);
        let (angle2, hflip2) = transform_get_basic_ops(self.orientation.as_transform());

        let angle = (angle2 + 360 - angle1) % 360;
        let hflip = hflip2 ^ hflip1;

        let dst_orient = if hflip {
            match angle {
                0 => VideoOrientation::HFLIPPED,
                90 => VideoOrientation::ANTI_TRANSPOSED,
                180 => VideoOrientation::VFLIPPED,
                270 => VideoOrientation::TRANSPOSED,
                _ => VideoOrientation::NORMAL,
            }
        } else {
            match angle {
                90 => VideoOrientation::ROTATED_90,
                180 => VideoOrientation::ROTATED_180,
                270 => VideoOrientation::ROTATED_270,
                _ => VideoOrientation::NORMAL,
            }
        };

        if self.orientation.is_swap() != dst_orient.is_swap() {
            std::mem::swap(&mut self.width, &mut self.height);
            std::mem::swap(&mut self.visible_width, &mut self.visible_height);
            std::mem::swap(&mut self.x_offset, &mut self.y_offset);
            std::mem::swap(&mut self.sar_num, &mut self.sar_den);
        }

        self.orientation = dst_orient;
    }
}

/// Plane sampling ratio (`vlc_chroma_description_t::p[i]`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaPlaneDesc {
    pub w: VlcRational,
    pub h: VlcRational,
}

/// Chroma description (`vlc_chroma_description_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub fcc: VlcFourcc,
    pub plane_count: usize,
    pub p: [ChromaPlaneDesc; 4],
    pub pixel_size: u32,
    pub pixel_bits: u32,
}

const fn plane_desc(wn: u32, wd: u32, hn: u32, hd: u32) -> ChromaPlaneDesc {
    ChromaPlaneDesc {
        w: VlcRational::new(wn, wd),
        h: VlcRational::new(hn, hd),
    }
}

/// Looks up chroma description for standard VLC FourCC codes
/// (`vlc_fourcc_GetChromaDescription`).
pub fn vlc_fourcc_get_chroma_description(fcc: VlcFourcc) -> Option<ChromaDescription> {
    let full = plane_desc(1, 1, 1, 1);
    let half_wh = plane_desc(1, 2, 1, 2);
    let half_w = plane_desc(1, 2, 1, 1);
    let zero = plane_desc(0, 1, 0, 1);

    if fcc == VLC_CODEC_I420 || fcc == VLC_CODEC_YV12 {
        Some(ChromaDescription {
            fcc,
            plane_count: 3,
            p: [full, half_wh, half_wh, zero],
            pixel_size: 1,
            pixel_bits: 8,
        })
    } else if fcc == VLC_CODEC_I422 {
        Some(ChromaDescription {
            fcc,
            plane_count: 3,
            p: [full, half_w, half_w, zero],
            pixel_size: 1,
            pixel_bits: 8,
        })
    } else if fcc == VLC_CODEC_I444 {
        Some(ChromaDescription {
            fcc,
            plane_count: 3,
            p: [full, full, full, zero],
            pixel_size: 1,
            pixel_bits: 8,
        })
    } else if fcc == VLC_CODEC_NV12 || fcc == VLC_CODEC_NV21 {
        Some(ChromaDescription {
            fcc,
            plane_count: 2,
            p: [full, half_wh, zero, zero],
            pixel_size: 1,
            pixel_bits: 8,
        })
    } else if fcc == VLC_CODEC_NV16 || fcc == VLC_CODEC_NV61 {
        Some(ChromaDescription {
            fcc,
            plane_count: 2,
            p: [full, half_w, zero, zero],
            pixel_size: 1,
            pixel_bits: 8,
        })
    } else if fcc == VLC_CODEC_NV24 || fcc == VLC_CODEC_NV42 {
        Some(ChromaDescription {
            fcc,
            plane_count: 2,
            p: [full, full, zero, zero],
            pixel_size: 1,
            pixel_bits: 8,
        })
    } else if fcc == VLC_CODEC_P010 || fcc == VLC_CODEC_P016 {
        Some(ChromaDescription {
            fcc,
            plane_count: 2,
            p: [full, half_wh, zero, zero],
            pixel_size: 2,
            pixel_bits: if fcc == VLC_CODEC_P010 { 10 } else { 16 },
        })
    } else if fcc == VLC_CODEC_P210 {
        Some(ChromaDescription {
            fcc,
            plane_count: 2,
            p: [full, half_w, zero, zero],
            pixel_size: 2,
            pixel_bits: 10,
        })
    } else if fcc == VLC_CODEC_P410 {
        Some(ChromaDescription {
            fcc,
            plane_count: 2,
            p: [full, full, zero, zero],
            pixel_size: 2,
            pixel_bits: 10,
        })
    } else if fcc == VLC_CODEC_YUYV || fcc == VLC_CODEC_UYVY {
        Some(ChromaDescription {
            fcc,
            plane_count: 1,
            p: [half_w, zero, zero, zero],
            pixel_size: 4,
            pixel_bits: 16,
        })
    } else if fcc == VLC_CODEC_GREY {
        Some(ChromaDescription {
            fcc,
            plane_count: 1,
            p: [full, zero, zero, zero],
            pixel_size: 1,
            pixel_bits: 8,
        })
    } else if fcc == VLC_CODEC_RGB565 {
        Some(ChromaDescription {
            fcc,
            plane_count: 1,
            p: [full, zero, zero, zero],
            pixel_size: 2,
            pixel_bits: 16,
        })
    } else if fcc == VLC_CODEC_RGB24 {
        Some(ChromaDescription {
            fcc,
            plane_count: 1,
            p: [full, zero, zero, zero],
            pixel_size: 3,
            pixel_bits: 24,
        })
    } else if fcc == VLC_CODEC_RGB32
        || fcc == VLC_CODEC_RGBA
        || fcc == VLC_CODEC_BGRA
        || fcc == VLC_CODEC_ARGB
        || fcc == VLC_CODEC_ABGR
    {
        Some(ChromaDescription {
            fcc,
            plane_count: 1,
            p: [full, zero, zero, zero],
            pixel_size: 4,
            pixel_bits: 32,
        })
    } else {
        None
    }
}

/// Picture plane buffer (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    pub fn new(
        lines: usize,
        pitch: usize,
        pixel_pitch: usize,
        visible_lines: usize,
        visible_pitch: usize,
    ) -> Self {
        Self {
            pixels: vec![0u8; lines.saturating_mul(pitch)],
            lines,
            pitch,
            pixel_pitch,
            visible_lines,
            visible_pitch,
        }
    }
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
}

impl Picture {
    pub fn new(format: VideoFormat, planes: Vec<Plane>) -> Self {
        Self {
            format,
            planes,
            date: VLC_TICK_INVALID,
        }
    }

    /// Copies picture timing/metadata properties (`picture_CopyProperties`).
    pub fn copy_properties(&mut self, src: &Self) {
        self.date = src.date;
    }
}

/// Mouse coordinates (`vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub x: i32,
    pub y: i32,
    pub pressed: i32,
}

/// Signature of a single plane primitive (`hflip_N` / `transpose_N`).
pub type PlaneTransformFn = fn(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    width: usize,
    height: usize,
) -> VlcResult<()>;

/// Dispatch table mirroring `struct plane_transforms` from `orient.h`.
#[derive(Copy, Clone)]
pub struct PlaneTransforms {
    pub hflip: [PlaneTransformFn; PLANE_TRANSFORM_MAX_ORDER + 1],
    pub transpose: [PlaneTransformFn; PLANE_TRANSFORM_MAX_ORDER + 1],
}

/// Generic safe byte-width horizontal flip (`hflip_8`, `hflip_16`, `hflip_32`, `hflip_64`).
fn hflip_bits<const BYTES: usize>(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    width: usize,
    height: usize,
) -> VlcResult<()> {
    if width == 0 || height == 0 {
        return Ok(());
    }
    for y in 0..height {
        let src_row_i = src_offset + (y as isize) * src_stride;
        let dst_row_i = dst_offset + (y as isize) * dst_stride;
        if src_row_i < 0 || dst_row_i < 0 {
            return Err(VlcError::InvalidArg("negative plane row offset".into()));
        }
        let src_row = src_row_i as usize;
        let dst_row = dst_row_i as usize;
        let row_bytes = width
            .checked_mul(BYTES)
            .ok_or_else(|| VlcError::InvalidArg("row byte count overflow".into()))?;
        let src_slice = src
            .get(src_row..src_row + row_bytes)
            .ok_or_else(|| VlcError::InvalidArg("source plane row out of bounds".into()))?;
        let dst_slice = dst
            .get_mut(dst_row..dst_row + row_bytes)
            .ok_or_else(|| VlcError::InvalidArg("destination plane row out of bounds".into()))?;

        for x in 0..width {
            let sx = x * BYTES;
            let dx = (width - 1 - x) * BYTES;
            dst_slice[dx..dx + BYTES].copy_from_slice(&src_slice[sx..sx + BYTES]);
        }
    }
    Ok(())
}

/// Generic safe byte-width transpose (`transpose_8`, `transpose_16`, `transpose_32`, `transpose_64`).
fn transpose_bits<const BYTES: usize>(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    src_width: usize,
    src_height: usize,
) -> VlcResult<()> {
    if src_width == 0 || src_height == 0 {
        return Ok(());
    }
    for y in 0..src_height {
        let src_row_i = src_offset + (y as isize) * src_stride;
        if src_row_i < 0 {
            return Err(VlcError::InvalidArg("negative source row offset".into()));
        }
        let src_row = src_row_i as usize;
        let row_bytes = src_width
            .checked_mul(BYTES)
            .ok_or_else(|| VlcError::InvalidArg("row byte count overflow".into()))?;
        let src_slice = src
            .get(src_row..src_row + row_bytes)
            .ok_or_else(|| VlcError::InvalidArg("source plane row out of bounds".into()))?;

        for x in 0..src_width {
            let dst_pos_i = dst_offset + (x as isize) * dst_stride + (y as isize) * (BYTES as isize);
            if dst_pos_i < 0 {
                return Err(VlcError::InvalidArg("negative destination pixel offset".into()));
            }
            let dst_pos = dst_pos_i as usize;
            let dst_pixel = dst
                .get_mut(dst_pos..dst_pos + BYTES)
                .ok_or_else(|| VlcError::InvalidArg("destination pixel out of bounds".into()))?;
            let sx = x * BYTES;
            dst_pixel.copy_from_slice(&src_slice[sx..sx + BYTES]);
        }
    }
    Ok(())
}

pub fn hflip_8(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    width: usize,
    height: usize,
) -> VlcResult<()> {
    hflip_bits::<1>(dst, dst_offset, dst_stride, src, src_offset, src_stride, width, height)
}

pub fn hflip_16(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    width: usize,
    height: usize,
) -> VlcResult<()> {
    hflip_bits::<2>(dst, dst_offset, dst_stride, src, src_offset, src_stride, width, height)
}

pub fn hflip_32(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    width: usize,
    height: usize,
) -> VlcResult<()> {
    hflip_bits::<4>(dst, dst_offset, dst_stride, src, src_offset, src_stride, width, height)
}

pub fn hflip_64(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    width: usize,
    height: usize,
) -> VlcResult<()> {
    hflip_bits::<8>(dst, dst_offset, dst_stride, src, src_offset, src_stride, width, height)
}

pub fn transpose_8(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    src_width: usize,
    src_height: usize,
) -> VlcResult<()> {
    transpose_bits::<1>(
        dst, dst_offset, dst_stride, src, src_offset, src_stride, src_width, src_height,
    )
}

pub fn transpose_16(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    src_width: usize,
    src_height: usize,
) -> VlcResult<()> {
    transpose_bits::<2>(
        dst, dst_offset, dst_stride, src, src_offset, src_stride, src_width, src_height,
    )
}

pub fn transpose_32(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    src_width: usize,
    src_height: usize,
) -> VlcResult<()> {
    transpose_bits::<4>(
        dst, dst_offset, dst_stride, src, src_offset, src_stride, src_width, src_height,
    )
}

pub fn transpose_64(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    src_width: usize,
    src_height: usize,
) -> VlcResult<()> {
    transpose_bits::<8>(
        dst, dst_offset, dst_stride, src, src_offset, src_stride, src_width, src_height,
    )
}

pub const TRANSFORMS: PlaneTransforms = PlaneTransforms {
    hflip: [hflip_8, hflip_16, hflip_32, hflip_64],
    transpose: [transpose_8, transpose_16, transpose_32, transpose_64],
};

/// Horizontal flip on a plane (`hflip`).
pub fn hflip_with_offset(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    width: usize,
    height: usize,
    order: usize,
) -> VlcResult<()> {
    let f = TRANSFORMS
        .hflip
        .get(order)
        .ok_or_else(|| VlcError::InvalidArg(format!("invalid plane sample order {order}")))?;
    f(dst, dst_offset, dst_stride, src, src_offset, src_stride, width, height)
}

/// Vertical flip on a plane (`vflip`).
pub fn vflip_with_offset(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    width: usize,
    height: usize,
    order: usize,
) -> VlcResult<()> {
    if order > PLANE_TRANSFORM_MAX_ORDER {
        return Err(VlcError::InvalidArg(format!("invalid plane sample order {order}")));
    }
    if width == 0 || height == 0 {
        return Ok(());
    }
    let visible_pitch = width << order;
    for y in 0..height {
        let src_row_i = src_offset + (y as isize) * src_stride;
        let dst_row_i = dst_offset + ((height - 1 - y) as isize) * dst_stride;
        if src_row_i < 0 || dst_row_i < 0 {
            return Err(VlcError::InvalidArg("negative plane row offset".into()));
        }
        let src_row = src_row_i as usize;
        let dst_row = dst_row_i as usize;
        let src_slice = src
            .get(src_row..src_row + visible_pitch)
            .ok_or_else(|| VlcError::InvalidArg("source plane row out of bounds".into()))?;
        let dst_slice = dst
            .get_mut(dst_row..dst_row + visible_pitch)
            .ok_or_else(|| VlcError::InvalidArg("destination plane row out of bounds".into()))?;
        dst_slice.copy_from_slice(src_slice);
    }
    Ok(())
}

/// 180-degree rotation on a plane (`r180`).
pub fn r180_with_offset(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    width: usize,
    height: usize,
    order: usize,
) -> VlcResult<()> {
    if height == 0 || width == 0 {
        return Ok(());
    }
    let new_src_offset = src_offset + ((height - 1) as isize) * src_stride;
    hflip_with_offset(
        dst,
        dst_offset,
        dst_stride,
        src,
        new_src_offset,
        -src_stride,
        width,
        height,
        order,
    )
}

/// Transpose on a plane (`transpose`).
pub fn transpose_with_offset(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    src_width: usize,
    src_height: usize,
    order: usize,
) -> VlcResult<()> {
    let f = TRANSFORMS
        .transpose
        .get(order)
        .ok_or_else(|| VlcError::InvalidArg(format!("invalid plane sample order {order}")))?;
    f(
        dst,
        dst_offset,
        dst_stride,
        src,
        src_offset,
        src_stride,
        src_width,
        src_height,
    )
}

/// 270-degree clockwise (90-degree counter-clockwise) rotation on a plane (`r270`).
pub fn r270_with_offset(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    src_width: usize,
    src_height: usize,
    order: usize,
) -> VlcResult<()> {
    if src_width == 0 || src_height == 0 {
        return Ok(());
    }
    let new_dst_offset = dst_offset + ((src_width - 1) as isize) * dst_stride;
    transpose_with_offset(
        dst,
        new_dst_offset,
        -dst_stride,
        src,
        src_offset,
        src_stride,
        src_width,
        src_height,
        order,
    )
}

/// 90-degree clockwise rotation on a plane (`r90`).
pub fn r90_with_offset(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    src_width: usize,
    src_height: usize,
    order: usize,
) -> VlcResult<()> {
    if src_width == 0 || src_height == 0 {
        return Ok(());
    }
    let new_src_offset = src_offset + ((src_height - 1) as isize) * src_stride;
    transpose_with_offset(
        dst,
        dst_offset,
        dst_stride,
        src,
        new_src_offset,
        -src_stride,
        src_width,
        src_height,
        order,
    )
}

/// Anti-transpose (reflection across anti-diagonal) on a plane (`antitranspose`).
pub fn antitranspose_with_offset(
    dst: &mut [u8],
    dst_offset: isize,
    dst_stride: isize,
    src: &[u8],
    src_offset: isize,
    src_stride: isize,
    src_width: usize,
    src_height: usize,
    order: usize,
) -> VlcResult<()> {
    if src_width == 0 || src_height == 0 {
        return Ok(());
    }
    let new_src_offset = src_offset + ((src_height - 1) as isize) * src_stride;
    r270_with_offset(
        dst,
        dst_offset,
        dst_stride,
        src,
        new_src_offset,
        -src_stride,
        src_width,
        src_height,
        order,
    )
}

/// High-level plane transform function (`transform_description_t`).
pub fn transform_plane(
    transform: VideoTransform,
    dst: &mut [u8],
    dst_stride: isize,
    src: &[u8],
    src_stride: isize,
    src_width: usize,
    src_height: usize,
    order: usize,
) -> VlcResult<()> {
    match transform {
        VideoTransform::R90 => {
            r90_with_offset(dst, 0, dst_stride, src, 0, src_stride, src_width, src_height, order)
        }
        VideoTransform::R180 => {
            r180_with_offset(dst, 0, dst_stride, src, 0, src_stride, src_width, src_height, order)
        }
        VideoTransform::R270 => {
            r270_with_offset(dst, 0, dst_stride, src, 0, src_stride, src_width, src_height, order)
        }
        VideoTransform::HFlip => {
            hflip_with_offset(dst, 0, dst_stride, src, 0, src_stride, src_width, src_height, order)
        }
        VideoTransform::VFlip => {
            vflip_with_offset(dst, 0, dst_stride, src, 0, src_stride, src_width, src_height, order)
        }
        VideoTransform::Transpose => transpose_with_offset(
            dst,
            0,
            dst_stride,
            src,
            0,
            src_stride,
            src_width,
            src_height,
            order,
        ),
        VideoTransform::AntiTranspose => antitranspose_with_offset(
            dst,
            0,
            dst_stride,
            src,
            0,
            src_stride,
            src_width,
            src_height,
            order,
        ),
        VideoTransform::Identity => Err(VlcError::Unsupported(
            "identity transform has no plane transformation".into(),
        )),
    }
}

/// Filter private state (`filter_sys_t`) and configuration.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OrientFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub transform: VideoTransform,
    pub plane_size_order: [usize; PICTURE_PLANE_MAX],
}

impl OrientFilter {
    /// Opens and validates an image reorientation filter (`Open` in `orient.c`),
    /// resolving the chroma description from `vlc_fourcc_get_chroma_description`.
    pub fn open(fmt_in: VideoFormat, fmt_out: VideoFormat) -> VlcResult<Self> {
        let chroma = vlc_fourcc_get_chroma_description(fmt_in.chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("unknown chroma format {}", fmt_in.chroma))
        })?;
        Self::open_with_chroma(fmt_in, fmt_out, &chroma)
    }

    /// Opens and validates an image reorientation filter using a caller-provided
    /// `ChromaDescription` (`Open` in `orient.c`).
    pub fn open_with_chroma(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        chroma: &ChromaDescription,
    ) -> VlcResult<Self> {
        let transform = video_format_get_transform(fmt_in.orientation, fmt_out.orientation);
        if transform == VideoTransform::Identity {
            return Err(VlcError::Unsupported(
                "identity orientation requires no reorientation filter".into(),
            ));
        }

        let mut src_trans = fmt_in.clone();
        src_trans.transform_by(transform);

        if !fmt_out.is_same_chroma(&src_trans)
            || fmt_out.width != src_trans.width
            || fmt_out.visible_width != src_trans.visible_width
            || fmt_out.height != src_trans.height
            || fmt_out.visible_height != src_trans.visible_height
            || fmt_out.x_offset != src_trans.x_offset
            || fmt_out.y_offset != src_trans.y_offset
        {
            return Err(VlcError::Unsupported(
                "orient module cannot rescale or change chroma".into(),
            ));
        }

        if chroma.plane_count > PICTURE_PLANE_MAX || chroma.plane_count > chroma.p.len() {
            return Err(VlcError::Unsupported("invalid chroma plane count".into()));
        }

        if transform.is_swap() {
            for plane in &chroma.p[..chroma.plane_count] {
                if plane.w.num * plane.h.den != plane.h.num * plane.w.den {
                    return Err(VlcError::Unsupported(
                        "cannot swap orientation of non-square chroma samples".into(),
                    ));
                }
            }
        }

        match chroma.pixel_size {
            1 | 2 | 4 | 8 => {}
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported pixel_size {other} for orient filter"
                )));
            }
        }

        let order = chroma.pixel_size.trailing_zeros() as usize;
        let mut plane_size_order = [order; PICTURE_PLANE_MAX];

        // Deal with weird packed semi-planar formats (double-size samples on second plane).
        if fmt_in.chroma == VLC_CODEC_NV12
            || fmt_in.chroma == VLC_CODEC_NV21
            || fmt_in.chroma == VLC_CODEC_NV16
            || fmt_in.chroma == VLC_CODEC_NV61
            || fmt_in.chroma == VLC_CODEC_NV24
            || fmt_in.chroma == VLC_CODEC_NV42
            || fmt_in.chroma == VLC_CODEC_P010
            || fmt_in.chroma == VLC_CODEC_P016
            || fmt_in.chroma == VLC_CODEC_P210
            || fmt_in.chroma == VLC_CODEC_P410
        {
            plane_size_order[1] += 1;
        }

        if plane_size_order.iter().any(|&o| o > PLANE_TRANSFORM_MAX_ORDER) {
            return Err(VlcError::Unsupported(
                "plane sample order exceeds PLANE_TRANSFORM_MAX_ORDER".into(),
            ));
        }

        Ok(Self {
            fmt_in,
            fmt_out,
            transform,
            plane_size_order,
        })
    }

    /// Reorients `src` into a newly allocated `Picture` (`Filter` in `orient.c`).
    pub fn filter(&self, src: &Picture) -> VlcResult<Picture> {
        if src.planes.len() > PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg("too many planes in source picture".into()));
        }

        let mut dst_planes = Vec::with_capacity(src.planes.len());
        let swap = self.transform.is_swap();

        for (i, sp) in src.planes.iter().enumerate() {
            if sp.pixel_pitch == 0 {
                return Err(VlcError::InvalidArg("source plane has zero pixel_pitch".into()));
            }
            let src_samples_w = sp.visible_pitch / sp.pixel_pitch;
            let src_lines_h = sp.visible_lines;
            let order = self.plane_size_order[i];
            let sample_bytes = 1usize << order;

            let (dst_w_samples, dst_h_lines) = if swap {
                (src_lines_h, src_samples_w)
            } else {
                (src_samples_w, src_lines_h)
            };
            let dst_visible_pitch = dst_w_samples * sample_bytes;

            let mut dp = Plane::new(
                dst_h_lines,
                dst_visible_pitch,
                sample_bytes,
                dst_h_lines,
                dst_visible_pitch,
            );

            transform_plane(
                self.transform,
                &mut dp.pixels,
                dp.pitch as isize,
                &sp.pixels,
                sp.pitch as isize,
                src_samples_w,
                src_lines_h,
                order,
            )?;

            dst_planes.push(dp);
        }

        let mut dst = Picture::new(self.fmt_out.clone(), dst_planes);
        dst.copy_properties(src);
        Ok(dst)
    }

    /// Maps output display mouse coordinates back to input source coordinates
    /// (`Mouse` in `orient.c`).
    pub fn mouse(&self, mouse: &mut VlcMouse, _mold: Option<&VlcMouse>) -> VlcResult<()> {
        let dw = self.fmt_out.visible_width as i32;
        let dh = self.fmt_out.visible_height as i32;
        let dx = mouse.x;
        let dy = mouse.y;

        let sx = match self.transform {
            VideoTransform::HFlip | VideoTransform::R180 => dw - 1 - dx,
            VideoTransform::VFlip => dx,
            VideoTransform::Transpose | VideoTransform::R90 => dy,
            VideoTransform::R270 | VideoTransform::AntiTranspose => dh - 1 - dy,
            VideoTransform::Identity => {
                return Err(VlcError::InvalidArg(
                    "identity transform is unreachable in orient Mouse".into(),
                ));
            }
        };

        let sy = match self.transform {
            VideoTransform::HFlip => dy,
            VideoTransform::VFlip | VideoTransform::R180 => dh - 1 - dy,
            VideoTransform::Transpose | VideoTransform::R270 => dx,
            VideoTransform::R90 | VideoTransform::AntiTranspose => dw - 1 - dx,
            VideoTransform::Identity => {
                return Err(VlcError::InvalidArg(
                    "identity transform is unreachable in orient Mouse".into(),
                ));
            }
        };

        mouse.x = sx;
        mouse.y = sy;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_3x2_8bit_picture(orient: VideoOrientation) -> Picture {
        let mut fmt = VideoFormat::new(VLC_CODEC_GREY, 3, 2);
        fmt.orientation = orient;
        let mut p = Plane::new(2, 3, 1, 2, 3);
        p.pixels = vec![
            1, 2, 3, // row 0
            4, 5, 6, // row 1
        ];
        let mut pic = Picture::new(fmt, vec![p]);
        pic.date = 42_000;
        pic
    }

    #[test]
    fn test_orientation_transforms_and_exif() {
        assert_eq!(
            video_format_get_transform(VideoOrientation::TopLeft, VideoOrientation::RightTop),
            VideoTransform::R270
        );
        assert_eq!(
            video_format_get_transform(VideoOrientation::RightTop, VideoOrientation::TopLeft),
            VideoTransform::R90
        );
        assert_eq!(VideoTransform::R90.inverse(), VideoTransform::R270);
        assert_eq!(VideoTransform::HFlip.inverse(), VideoTransform::HFlip);

        for raw in 0..8u8 {
            let orient = VideoOrientation::from_raw(raw).unwrap();
            let exif = orient.to_exif();
            assert_eq!(VideoOrientation::from_exif(exif), Some(orient));
        }

        let mut fmt = VideoFormat::new(VLC_CODEC_RGBA, 1920, 1080);
        fmt.sar_num = 16;
        fmt.sar_den = 9;
        fmt.transform_by(VideoTransform::R90);
        assert_eq!(fmt.width, 1080);
        assert_eq!(fmt.height, 1920);
        assert_eq!(fmt.sar_num, 9);
        assert_eq!(fmt.sar_den, 16);
    }

    #[test]
    fn test_all_transforms_on_3x2_8bit_and_32bit() {
        let expected: &[(VideoOrientation, VideoTransform, &[u8], u32, u32)] = &[
            (VideoOrientation::TopRight, VideoTransform::HFlip, &[3, 2, 1, 6, 5, 4], 3, 2),
            (VideoOrientation::BottomLeft, VideoTransform::VFlip, &[4, 5, 6, 1, 2, 3], 3, 2),
            (VideoOrientation::BottomRight, VideoTransform::R180, &[6, 5, 4, 3, 2, 1], 3, 2),
            (VideoOrientation::LeftTop, VideoTransform::Transpose, &[1, 4, 2, 5, 3, 6], 2, 3),
            (VideoOrientation::LeftBottom, VideoTransform::R90, &[4, 1, 5, 2, 6, 3], 2, 3),
            (VideoOrientation::RightTop, VideoTransform::R270, &[3, 6, 2, 5, 1, 4], 2, 3),
            (
                VideoOrientation::RightBottom,
                VideoTransform::AntiTranspose,
                &[6, 3, 5, 2, 4, 1],
                2,
                3,
            ),
        ];

        for &(dst_orient, exp_tx, exp_pixels, exp_w, exp_h) in expected {
            let src = make_3x2_8bit_picture(VideoOrientation::NORMAL);
            let mut fmt_out = src.format.clone();
            fmt_out.transform_by(exp_tx);
            assert_eq!(fmt_out.orientation, dst_orient);
            assert_eq!(fmt_out.width, exp_w);
            assert_eq!(fmt_out.height, exp_h);

            let filter = OrientFilter::open(src.format.clone(), fmt_out).unwrap();
            assert_eq!(filter.transform, exp_tx);
            let dst = filter.filter(&src).unwrap();
            assert_eq!(dst.planes[0].pixels, exp_pixels);
            assert_eq!(dst.date, 42_000);
        }

        // Verify 32-bit pixel transform (RGBA, order = 2) with R90 on 2x2.
        let mut src_rgba_fmt = VideoFormat::new(VLC_CODEC_RGBA, 2, 2);
        src_rgba_fmt.orientation = VideoOrientation::NORMAL;
        let mut dst_rgba_fmt = src_rgba_fmt.clone();
        dst_rgba_fmt.transform_by(VideoTransform::R90);

        let mut p = Plane::new(2, 8, 4, 2, 8);
        p.pixels = vec![
            10, 11, 12, 13, 20, 21, 22, 23, // row 0
            30, 31, 32, 33, 40, 41, 42, 43, // row 1
        ];
        let src_rgba = Picture::new(src_rgba_fmt.clone(), vec![p]);
        let filter = OrientFilter::open(src_rgba_fmt, dst_rgba_fmt).unwrap();
        let out_rgba = filter.filter(&src_rgba).unwrap();
        assert_eq!(
            out_rgba.planes[0].pixels,
            vec![
                30, 31, 32, 33, 10, 11, 12, 13, //
                40, 41, 42, 43, 20, 21, 22, 23,
            ]
        );
    }

    #[test]
    fn test_nv12_semiplanar_r90_double_sample_uv_plane() {
        let mut fmt_in = VideoFormat::new(VLC_CODEC_NV12, 4, 2);
        fmt_in.orientation = VideoOrientation::NORMAL;
        let mut fmt_out = fmt_in.clone();
        fmt_out.transform_by(VideoTransform::R90);

        let filter = OrientFilter::open(fmt_in.clone(), fmt_out).unwrap();
        assert_eq!(filter.plane_size_order[0], 0);
        assert_eq!(filter.plane_size_order[1], 1);

        let mut y_plane = Plane::new(2, 4, 1, 2, 4);
        y_plane.pixels = vec![
            1, 2, 3, 4, //
            5, 6, 7, 8,
        ];
        // UV plane: 2x1 macropixels (each UV pair is 2 bytes, visible_pitch = 4, pixel_pitch = 2)
        let mut uv_plane = Plane::new(1, 4, 2, 1, 4);
        uv_plane.pixels = vec![10, 11, 20, 21];

        let src = Picture::new(fmt_in, vec![y_plane, uv_plane]);
        let dst = filter.filter(&src).unwrap();

        assert_eq!(dst.planes[0].visible_lines, 4);
        assert_eq!(dst.planes[0].visible_pitch, 2);
        assert_eq!(dst.planes[0].pixels, vec![5, 1, 6, 2, 7, 3, 8, 4]);

        // Rotated UV plane: 1x2 macropixels -> visible_lines = 2, visible_pitch = 2
        assert_eq!(dst.planes[1].visible_lines, 2);
        assert_eq!(dst.planes[1].visible_pitch, 2);
        assert_eq!(dst.planes[1].pixels, vec![10, 11, 20, 21]);
    }

    #[test]
    fn test_open_rejects_invalid_configurations() {
        // Identity transform rejected
        let f_in = VideoFormat::new(VLC_CODEC_RGBA, 4, 4);
        let err = OrientFilter::open(f_in.clone(), f_in.clone()).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        // Dimension mismatch / rescaling rejected
        let mut f_out = f_in.clone();
        f_out.orientation = VideoOrientation::ROTATED_180;
        f_out.width = 8;
        let err = OrientFilter::open(f_in, f_out).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        // Non-square chroma samples (YUY2) cannot be swapped
        let yuy_in = VideoFormat::new(VLC_CODEC_YUYV, 4, 4);
        let mut yuy_out = yuy_in.clone();
        yuy_out.transform_by(VideoTransform::R90);
        let err = OrientFilter::open(yuy_in, yuy_out).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn test_mouse_maps_destination_coords_back_to_source() {
        let mut src = VideoFormat::new(VLC_CODEC_GREY, 3, 2);
        src.orientation = VideoOrientation::NORMAL;

        let transforms = [
            VideoTransform::HFlip,
            VideoTransform::VFlip,
            VideoTransform::R180,
            VideoTransform::Transpose,
            VideoTransform::R90,
            VideoTransform::R270,
            VideoTransform::AntiTranspose,
        ];

        // Put distinct coordinates encoded as (sx * 10 + sy) in the 3x2 source plane.
        let mut plane = Plane::new(2, 3, 1, 2, 3);
        plane.pixels = vec![
            00, 10, 20, // y = 0: x=0,1,2
            01, 11, 21, // y = 1: x=0,1,2
        ];
        let src_pic = Picture::new(src.clone(), vec![plane]);

        for tx in transforms {
            let mut dst_fmt = src.clone();
            dst_fmt.transform_by(tx);
            let filter = OrientFilter::open(src.clone(), dst_fmt.clone()).unwrap();
            let dst_pic = filter.filter(&src_pic).unwrap();

            let dw = dst_fmt.visible_width as usize;
            let dh = dst_fmt.visible_height as usize;
            for dy in 0..dh {
                for dx in 0..dw {
                    let mut m = VlcMouse {
                        x: dx as i32,
                        y: dy as i32,
                        pressed: 0,
                    };
                    filter.mouse(&mut m, None).unwrap();
                    let pixel = dst_pic.planes[0].pixels[dy * dw + dx];
                    let expected_pixel = (m.x as u8) * 10 + (m.y as u8);
                    assert_eq!(pixel, expected_pixel, "mouse mismatch for {tx:?} at ({dx}, {dy})");
                }
            }
        }
    }
}
