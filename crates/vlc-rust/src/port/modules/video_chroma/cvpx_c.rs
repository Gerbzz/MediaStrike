//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/cvpx.c`.
//!
//! CoreVideo pixel buffer (`CVPixelBuffer`) to/from software picture converter,
//! CVPX-to-CVPX VideoToolbox transfer/resize converter, and two-stage CVPX
//! resize+chroma conversion chain.
//!
//! # Upstream Provenance
//! - Upstream file: `modules/video_chroma/cvpx.c`
//! - Copyright (C) 2015-2017 VLC authors, VideoLAN and VideoLabs
//! - Authors: Felix Paul Kühne, Thomas Guillem, Victorien Le Couviour--Tuffet
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later / GPL-2.0-or-later)

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// FourCC Codec / Chroma Constants (from include/vlc_fourcc.h)
// ---------------------------------------------------------------------------

pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");

pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P210: VlcFourcc = VlcFourcc::from_bytes(*b"P210");
pub const VLC_CODEC_P410: VlcFourcc = VlcFourcc::from_bytes(*b"P410");

pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");

pub const VLC_CODEC_CVPX_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"CVPN");
pub const VLC_CODEC_CVPX_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"CVPY");
pub const VLC_CODEC_CVPX_I420: VlcFourcc = VlcFourcc::from_bytes(*b"CVPI");
pub const VLC_CODEC_CVPX_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"CVPB");
pub const VLC_CODEC_CVPX_P010: VlcFourcc = VlcFourcc::from_bytes(*b"CVPP");
pub const VLC_CODEC_CVPX_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"CV16");
pub const VLC_CODEC_CVPX_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"CV24");
pub const VLC_CODEC_CVPX_P210: VlcFourcc = VlcFourcc::from_bytes(*b"CV2P");
pub const VLC_CODEC_CVPX_P410: VlcFourcc = VlcFourcc::from_bytes(*b"CV4P");

/// Supported opaque CVPixelBuffer chromas (`supported_chromas` in `cvpx.c`).
pub const SUPPORTED_CVPX_CHROMAS: [VlcFourcc; 9] = [
    VLC_CODEC_CVPX_BGRA,
    VLC_CODEC_CVPX_I420,
    VLC_CODEC_CVPX_NV12,
    VLC_CODEC_CVPX_P010,
    VLC_CODEC_CVPX_UYVY,
    VLC_CODEC_CVPX_NV16,
    VLC_CODEC_CVPX_NV24,
    VLC_CODEC_CVPX_P210,
    VLC_CODEC_CVPX_P410,
];

/// Supported software chromas for CVPX conversion chains (`supported_sw_chromas` in `cvpx.c`).
pub const SUPPORTED_SW_CHROMAS: [VlcFourcc; 10] = [
    VLC_CODEC_I420,
    VLC_CODEC_BGRA,
    VLC_CODEC_NV12,
    VLC_CODEC_UYVY,
    VLC_CODEC_P010,
    VLC_CODEC_I422,
    VLC_CODEC_I444,
    VLC_CODEC_I422_10L,
    VLC_CODEC_I444_10L,
    VLC_CODEC_I420_10L,
];

/// Default pool allocation count passed to `cvpxpool_create(..., 3)`.
pub const CVPX_POOL_DEFAULT_COUNT: usize = 3;

/// Variable name used to prevent recursive CVPX conversion chains.
pub const CVPX_CHROMA_CHAIN_VAR: &str = "cvpx-chroma-chain";

// ---------------------------------------------------------------------------
// Chroma Conversion Probe Table (`ProbeChroma` in `cvpx.c`)
// ---------------------------------------------------------------------------

/// Entry registered by `vlc_chroma_conv_add` in `ProbeChroma`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ChromaConvEntry {
    pub cost: f32,
    pub src: VlcFourcc,
    pub dst: VlcFourcc,
    pub bidirectional_hint: bool,
}

impl ChromaConvEntry {
    pub const fn new(cost: f32, src: VlcFourcc, dst: VlcFourcc, bidirectional_hint: bool) -> Self {
        Self {
            cost,
            src,
            dst,
            bidirectional_hint,
        }
    }
}

/// Static table matching `ProbeChroma` in `modules/video_chroma/cvpx.c`.
pub const CVPX_CHROMA_CONV_TABLE: [ChromaConvEntry; 25] = [
    ChromaConvEntry::new(0.25, VLC_CODEC_CVPX_BGRA, VLC_CODEC_CVPX_I420, true),
    ChromaConvEntry::new(0.25, VLC_CODEC_CVPX_BGRA, VLC_CODEC_CVPX_NV12, true),
    ChromaConvEntry::new(0.25, VLC_CODEC_CVPX_BGRA, VLC_CODEC_CVPX_P010, true),
    ChromaConvEntry::new(0.25, VLC_CODEC_CVPX_BGRA, VLC_CODEC_CVPX_UYVY, true),
    ChromaConvEntry::new(0.25, VLC_CODEC_CVPX_BGRA, VLC_CODEC_CVPX_NV16, true),
    ChromaConvEntry::new(0.25, VLC_CODEC_CVPX_BGRA, VLC_CODEC_CVPX_NV24, true),
    ChromaConvEntry::new(0.25, VLC_CODEC_CVPX_BGRA, VLC_CODEC_CVPX_P210, true),
    ChromaConvEntry::new(0.25, VLC_CODEC_CVPX_BGRA, VLC_CODEC_CVPX_P410, true),
    ChromaConvEntry::new(0.25, VLC_CODEC_CVPX_I420, VLC_CODEC_CVPX_NV12, true),
    ChromaConvEntry::new(0.25, VLC_CODEC_CVPX_I420, VLC_CODEC_CVPX_P010, true),
    ChromaConvEntry::new(0.25, VLC_CODEC_CVPX_I420, VLC_CODEC_CVPX_UYVY, true),
    ChromaConvEntry::new(0.25, VLC_CODEC_CVPX_NV12, VLC_CODEC_CVPX_P010, true),
    ChromaConvEntry::new(0.25, VLC_CODEC_CVPX_NV12, VLC_CODEC_CVPX_UYVY, true),
    ChromaConvEntry::new(0.25, VLC_CODEC_CVPX_P010, VLC_CODEC_CVPX_UYVY, true),
    ChromaConvEntry::new(1.1, VLC_CODEC_CVPX_NV12, VLC_CODEC_NV12, true),
    ChromaConvEntry::new(1.1, VLC_CODEC_CVPX_NV12, VLC_CODEC_I420, true),
    ChromaConvEntry::new(1.1, VLC_CODEC_CVPX_P010, VLC_CODEC_P010, true),
    ChromaConvEntry::new(1.1, VLC_CODEC_CVPX_P010, VLC_CODEC_I420_10L, true),
    ChromaConvEntry::new(1.1, VLC_CODEC_CVPX_UYVY, VLC_CODEC_UYVY, true),
    ChromaConvEntry::new(1.1, VLC_CODEC_CVPX_I420, VLC_CODEC_I420, true),
    ChromaConvEntry::new(1.1, VLC_CODEC_CVPX_BGRA, VLC_CODEC_BGRA, true),
    ChromaConvEntry::new(1.1, VLC_CODEC_CVPX_NV16, VLC_CODEC_I422, true),
    ChromaConvEntry::new(1.1, VLC_CODEC_CVPX_NV24, VLC_CODEC_I444, true),
    ChromaConvEntry::new(1.1, VLC_CODEC_CVPX_P210, VLC_CODEC_I422_10L, true),
    ChromaConvEntry::new(1.1, VLC_CODEC_CVPX_P410, VLC_CODEC_I444_10L, true),
];

/// Populates a chroma conversion probe vector (`ProbeChroma`).
pub fn probe_chroma(vec: &mut Vec<ChromaConvEntry>) {
    vec.extend_from_slice(&CVPX_CHROMA_CONV_TABLE);
}

// ---------------------------------------------------------------------------
// Core Video / Picture / Format / Context Primitives
// ---------------------------------------------------------------------------

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Flipped,
    Rotated90,
    Rotated180,
    Rotated270,
    Transposed,
    AntiTransposed,
}

/// Color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
}

/// Transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Srgb,
    Bt709,
    SmpteSt2084,
    Hlg,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub orientation: VideoOrientation,
    pub color_space: VideoColorSpace,
    pub color_primaries: VideoColorPrimaries,
    pub transfer_func: VideoTransferFunc,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc(0),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            orientation: VideoOrientation::Normal,
            color_space: VideoColorSpace::Undef,
            color_primaries: VideoColorPrimaries::Undef,
            transfer_func: VideoTransferFunc::Undef,
        }
    }
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            ..Self::default()
        }
    }
}

/// Elementary stream format wrapper (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc(0),
            video: VideoFormat::default(),
        }
    }
}

impl EsFormat {
    pub fn from_video(video: VideoFormat) -> Self {
        Self {
            category: EsCategory::Video,
            codec: video.chroma,
            video,
        }
    }
}

/// Video decoder device type (`vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecoderDeviceType {
    None,
    VideoToolbox,
}

/// Video decoder device handle (`vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecoderDevice {
    pub device_type: DecoderDeviceType,
}

/// CVPX video context subtype (`enum cvpx_video_context_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CvpxVideoContextType {
    #[default]
    Default,
    VideoToolbox,
    CiFilters,
}

/// Video context (`vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VideoContext {
    Cvpx {
        subtype: CvpxVideoContextType,
        device_type: DecoderDeviceType,
    },
    Other(String),
}

impl VideoContext {
    pub fn is_cvpx(&self) -> bool {
        matches!(self, Self::Cvpx { .. })
    }

    pub fn create_cvpx(
        device: &DecoderDevice,
        subtype: CvpxVideoContextType,
    ) -> VlcResult<Self> {
        if device.device_type != DecoderDeviceType::VideoToolbox {
            return Err(VlcError::Unsupported(
                "CVPX video context requires VideoToolbox decoder device".to_string(),
            ));
        }
        Ok(Self::Cvpx {
            subtype,
            device_type: device.device_type,
        })
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl PicturePlane {
    pub fn new(lines: usize, pitch: usize, visible_lines: usize, visible_pitch: usize) -> Self {
        Self {
            pixels: vec![0u8; lines.saturating_mul(pitch)],
            lines,
            pitch,
            visible_lines,
            visible_pitch,
        }
    }
}

/// Color attachments mapped onto a `CvPixelBuffer` (`cvpx_attach_mapped_color_properties`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CvpxColorAttachments {
    pub ycbcr_matrix: Option<&'static str>,
    pub color_primaries: Option<&'static str>,
    pub transfer_function: Option<&'static str>,
}

/// Pure-Rust representation of `CVPixelBufferRef`.
#[derive(Debug, Clone, PartialEq)]
pub struct CvPixelBuffer {
    pub chroma: VlcFourcc,
    pub width: usize,
    pub height: usize,
    pub planes: Vec<PicturePlane>,
    pub attachments: CvpxColorAttachments,
}

impl CvPixelBuffer {
    /// Allocates a CoreVideo pixel buffer matching the geometry of `chroma`.
    pub fn new(chroma: VlcFourcc, width: usize, height: usize) -> VlcResult<Self> {
        let sw_chroma = cvpx_to_sw_native_chroma(chroma).unwrap_or(chroma);
        let planes = allocate_planes_for_chroma(sw_chroma, width, height)?;
        Ok(Self {
            chroma,
            width,
            height,
            planes,
            attachments: CvpxColorAttachments::default(),
        })
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn attach_mapped_color_properties(&mut self, fmt: &VideoFormat) {
        self.attachments.ycbcr_matrix = match fmt.color_space {
            VideoColorSpace::Bt601 => Some("ITU_R_601_4"),
            VideoColorSpace::Bt709 => Some("ITU_R_709_2"),
            VideoColorSpace::Bt2020 => Some("ITU_R_2020"),
            VideoColorSpace::Undef => None,
        };
        self.attachments.color_primaries = match fmt.color_primaries {
            VideoColorPrimaries::Bt601_525 => Some("SMPTE_C"),
            VideoColorPrimaries::Bt601_625 => Some("EBU_3213"),
            VideoColorPrimaries::Bt709 => Some("ITU_R_709_2"),
            VideoColorPrimaries::Bt2020 => Some("ITU_R_2020"),
            VideoColorPrimaries::DciP3 => Some("P3_D65"),
            VideoColorPrimaries::Undef => None,
        };
        self.attachments.transfer_function = match fmt.transfer_func {
            VideoTransferFunc::Srgb => Some("IEC_sRGB"),
            VideoTransferFunc::Bt709 => Some("ITU_R_709_2"),
            VideoTransferFunc::SmpteSt2084 => Some("SMPTE_ST_2084_PQ"),
            VideoTransferFunc::Hlg => Some("ITU_R_2100_HLG"),
            VideoTransferFunc::Undef => None,
        };
    }
}

/// Pool of reusable `CvPixelBuffer` instances (`CVPixelBufferPoolRef`).
#[derive(Debug, Clone)]
pub struct CvPixelBufferPool {
    pub chroma: VlcFourcc,
    pub width: usize,
    pub height: usize,
    pub capacity: usize,
    buffers: Arc<Mutex<Vec<Arc<Mutex<CvPixelBuffer>>>>>,
}

impl CvPixelBufferPool {
    pub fn create(fmt: &VideoFormat, count: usize) -> VlcResult<Self> {
        if !is_cvpx_chroma(fmt.chroma) {
            return Err(VlcError::InvalidArg(format!(
                "cvpxpool_create requires CVPX chroma, got {}",
                fmt.chroma
            )));
        }
        if fmt.width == 0 || fmt.height == 0 {
            return Err(VlcError::InvalidArg(
                "cvpxpool_create requires non-zero dimensions".to_string(),
            ));
        }
        let width = fmt.width as usize;
        let height = fmt.height as usize;
        let mut initial = Vec::with_capacity(count);
        for _ in 0..count {
            initial.push(Arc::new(Mutex::new(CvPixelBuffer::new(
                fmt.chroma, width, height,
            )?)));
        }
        Ok(Self {
            chroma: fmt.chroma,
            width,
            height,
            capacity: count,
            buffers: Arc::new(Mutex::new(initial)),
        })
    }

    pub fn new_cvpx(&self) -> VlcResult<Arc<Mutex<CvPixelBuffer>>> {
        let mut guard = self
            .buffers
            .lock()
            .map_err(|_| VlcError::Generic("cvpx pool mutex poisoned".to_string()))?;
        if let Some(buf) = guard.pop() {
            return Ok(buf);
        }
        Ok(Arc::new(Mutex::new(CvPixelBuffer::new(
            self.chroma,
            self.width,
            self.height,
        )?)))
    }
}

/// Video picture (`picture_t`) supporting software planes or attached CVPX buffers.
#[derive(Debug, Clone)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub date: VlcTick,
    pub length: VlcTick,
    pub flags: u32,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub i_nb_fields: u8,
    pub cvpx: Option<Arc<Mutex<CvPixelBuffer>>>,
    pub vctx: Option<VideoContext>,
}

impl Picture {
    /// Allocates a picture from a video format (`picture_NewFromFormat`).
    pub fn new_from_format(fmt: &VideoFormat) -> VlcResult<Self> {
        let planes = if is_cvpx_chroma(fmt.chroma) {
            Vec::new()
        } else {
            allocate_planes_for_chroma(fmt.chroma, fmt.width as usize, fmt.height as usize)?
        };
        Ok(Self {
            format: fmt.clone(),
            planes,
            date: VLC_TICK_INVALID,
            length: 0,
            flags: 0,
            b_progressive: true,
            b_top_field_first: false,
            i_nb_fields: 2,
            cvpx: None,
            vctx: None,
        })
    }

    /// Copies picture properties (`picture_CopyProperties`).
    pub fn copy_properties(&mut self, src: &Self) {
        self.date = src.date;
        self.length = src.length;
        self.flags = src.flags;
        self.b_progressive = src.b_progressive;
        self.b_top_field_first = src.b_top_field_first;
        self.i_nb_fields = src.i_nb_fields;
    }
}

// ---------------------------------------------------------------------------
// Chroma / Plane Geometry Helpers
// ---------------------------------------------------------------------------

pub fn is_cvpx_chroma(chroma: VlcFourcc) -> bool {
    SUPPORTED_CVPX_CHROMAS.contains(&chroma)
}

pub fn is_supported_sw_chroma(chroma: VlcFourcc) -> bool {
    SUPPORTED_SW_CHROMAS.contains(&chroma)
}

/// Maps a CVPX opaque chroma to its underlying native software pixel layout.
pub const fn cvpx_to_sw_native_chroma(chroma: VlcFourcc) -> Option<VlcFourcc> {
    if chroma.0 == VLC_CODEC_CVPX_NV12.0 {
        Some(VLC_CODEC_NV12)
    } else if chroma.0 == VLC_CODEC_CVPX_UYVY.0 {
        Some(VLC_CODEC_UYVY)
    } else if chroma.0 == VLC_CODEC_CVPX_I420.0 {
        Some(VLC_CODEC_I420)
    } else if chroma.0 == VLC_CODEC_CVPX_BGRA.0 {
        Some(VLC_CODEC_BGRA)
    } else if chroma.0 == VLC_CODEC_CVPX_P010.0 {
        Some(VLC_CODEC_P010)
    } else if chroma.0 == VLC_CODEC_CVPX_NV16.0 {
        Some(VLC_CODEC_NV16)
    } else if chroma.0 == VLC_CODEC_CVPX_NV24.0 {
        Some(VLC_CODEC_NV24)
    } else if chroma.0 == VLC_CODEC_CVPX_P210.0 {
        Some(VLC_CODEC_P210)
    } else if chroma.0 == VLC_CODEC_CVPX_P410.0 {
        Some(VLC_CODEC_P410)
    } else {
        None
    }
}

/// Maps `input_chroma` or `output_chroma` to an intermediate CVPX chroma
/// (`GetIntermediateChroma` in `modules/video_chroma/cvpx.c`).
pub fn get_intermediate_chroma(
    input_chroma: VlcFourcc,
    output_chroma: VlcFourcc,
) -> VlcResult<VlcFourcc> {
    for chroma in [input_chroma, output_chroma] {
        if chroma == VLC_CODEC_I420 {
            return Ok(VLC_CODEC_CVPX_I420);
        } else if chroma == VLC_CODEC_BGRA {
            return Ok(VLC_CODEC_CVPX_BGRA);
        } else if chroma == VLC_CODEC_NV12 {
            return Ok(VLC_CODEC_CVPX_NV12);
        } else if chroma == VLC_CODEC_UYVY {
            return Ok(VLC_CODEC_CVPX_UYVY);
        } else if chroma == VLC_CODEC_P010 || chroma == VLC_CODEC_I420_10L {
            return Ok(VLC_CODEC_CVPX_P010);
        } else if chroma == VLC_CODEC_I422 {
            return Ok(VLC_CODEC_CVPX_NV16);
        } else if chroma == VLC_CODEC_I444 {
            return Ok(VLC_CODEC_CVPX_NV24);
        } else if chroma == VLC_CODEC_I422_10L {
            return Ok(VLC_CODEC_CVPX_P210);
        } else if chroma == VLC_CODEC_I444_10L {
            return Ok(VLC_CODEC_CVPX_P410);
        }
    }
    Err(VlcError::InvalidArg(format!(
        "no intermediate CVPX chroma for {} -> {}",
        input_chroma, output_chroma
    )))
}

fn allocate_planes_for_chroma(
    chroma: VlcFourcc,
    width: usize,
    height: usize,
) -> VlcResult<Vec<PicturePlane>> {
    if width == 0 || height == 0 {
        return Err(VlcError::InvalidArg(
            "picture dimensions must be non-zero".to_string(),
        ));
    }
    let half_w = width.div_ceil(2);
    let half_h = height.div_ceil(2);
    let planes = if chroma == VLC_CODEC_I420 {
        vec![
            PicturePlane::new(height, width, height, width),
            PicturePlane::new(half_h, half_w, half_h, half_w),
            PicturePlane::new(half_h, half_w, half_h, half_w),
        ]
    } else if chroma == VLC_CODEC_I420_10L {
        vec![
            PicturePlane::new(height, width * 2, height, width * 2),
            PicturePlane::new(half_h, half_w * 2, half_h, half_w * 2),
            PicturePlane::new(half_h, half_w * 2, half_h, half_w * 2),
        ]
    } else if chroma == VLC_CODEC_NV12 {
        vec![
            PicturePlane::new(height, width, height, width),
            PicturePlane::new(half_h, half_w * 2, half_h, half_w * 2),
        ]
    } else if chroma == VLC_CODEC_P010 {
        vec![
            PicturePlane::new(height, width * 2, height, width * 2),
            PicturePlane::new(half_h, half_w * 4, half_h, half_w * 4),
        ]
    } else if chroma == VLC_CODEC_I422 {
        vec![
            PicturePlane::new(height, width, height, width),
            PicturePlane::new(height, half_w, height, half_w),
            PicturePlane::new(height, half_w, height, half_w),
        ]
    } else if chroma == VLC_CODEC_I422_10L {
        vec![
            PicturePlane::new(height, width * 2, height, width * 2),
            PicturePlane::new(height, half_w * 2, height, half_w * 2),
            PicturePlane::new(height, half_w * 2, height, half_w * 2),
        ]
    } else if chroma == VLC_CODEC_NV16 {
        vec![
            PicturePlane::new(height, width, height, width),
            PicturePlane::new(height, half_w * 2, height, half_w * 2),
        ]
    } else if chroma == VLC_CODEC_P210 {
        vec![
            PicturePlane::new(height, width * 2, height, width * 2),
            PicturePlane::new(height, half_w * 4, height, half_w * 4),
        ]
    } else if chroma == VLC_CODEC_I444 {
        vec![
            PicturePlane::new(height, width, height, width),
            PicturePlane::new(height, width, height, width),
            PicturePlane::new(height, width, height, width),
        ]
    } else if chroma == VLC_CODEC_I444_10L {
        vec![
            PicturePlane::new(height, width * 2, height, width * 2),
            PicturePlane::new(height, width * 2, height, width * 2),
            PicturePlane::new(height, width * 2, height, width * 2),
        ]
    } else if chroma == VLC_CODEC_NV24 {
        vec![
            PicturePlane::new(height, width, height, width),
            PicturePlane::new(height, width * 2, height, width * 2),
        ]
    } else if chroma == VLC_CODEC_P410 {
        vec![
            PicturePlane::new(height, width * 2, height, width * 2),
            PicturePlane::new(height, width * 4, height, width * 4),
        ]
    } else if chroma == VLC_CODEC_UYVY {
        let aligned_w = width + (width % 2);
        vec![PicturePlane::new(
            height,
            aligned_w * 2,
            height,
            aligned_w * 2,
        )]
    } else if chroma == VLC_CODEC_BGRA {
        vec![PicturePlane::new(height, width * 4, height, width * 4)]
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported software chroma {chroma}"
        )));
    };
    Ok(planes)
}

/// Maps a mapped `CvPixelBuffer` into a software `Picture` (`cvpxpic_create_mapped`).
pub fn cvpxpic_create_mapped(
    sw_fmt: &VideoFormat,
    cvpx: &Arc<Mutex<CvPixelBuffer>>,
    vctx: Option<&VideoContext>,
) -> VlcResult<Picture> {
    let guard = cvpx
        .lock()
        .map_err(|_| VlcError::Generic("cvpx buffer mutex poisoned".to_string()))?;
    let mut pic = Picture::new_from_format(sw_fmt)?;
    for (dst_p, src_p) in pic.planes.iter_mut().zip(guard.planes.iter()) {
        let lines = dst_p.lines.min(src_p.lines);
        let copy_pitch = dst_p.pitch.min(src_p.pitch);
        for y in 0..lines {
            let s_off = y * src_p.pitch;
            let d_off = y * dst_p.pitch;
            dst_p.pixels[d_off..d_off + copy_pitch]
                .copy_from_slice(&src_p.pixels[s_off..s_off + copy_pitch]);
        }
    }
    pic.cvpx = Some(Arc::clone(cvpx));
    pic.vctx = vctx.cloned();
    Ok(pic)
}

/// Commits writes from a read/write mapped `Picture` back into its underlying `CvPixelBuffer`
/// and attaches the buffer to `dst` (`cvpxpic_attach`).
pub fn cvpxpic_commit_and_attach(
    dst: &mut Picture,
    mapped_pic: &Picture,
    vctx: Option<&VideoContext>,
) -> VlcResult<()> {
    let cvpx = mapped_pic
        .cvpx
        .as_ref()
        .ok_or_else(|| VlcError::Generic("mapped picture has no CVPX buffer".to_string()))?;
    {
        let mut guard = cvpx
            .lock()
            .map_err(|_| VlcError::Generic("cvpx buffer mutex poisoned".to_string()))?;
        for (dst_p, src_p) in guard.planes.iter_mut().zip(mapped_pic.planes.iter()) {
            let lines = dst_p.lines.min(src_p.lines);
            let copy_pitch = dst_p.pitch.min(src_p.pitch);
            for y in 0..lines {
                let s_off = y * src_p.pitch;
                let d_off = y * dst_p.pitch;
                dst_p.pixels[d_off..d_off + copy_pitch]
                    .copy_from_slice(&src_p.pixels[s_off..s_off + copy_pitch]);
            }
        }
    }
    dst.cvpx = Some(Arc::clone(cvpx));
    dst.vctx = vctx.cloned();
    Ok(())
}

// ---------------------------------------------------------------------------
// Copy Engine (`Copy`, `CopyInitCache`, `CopyCleanCache` in `cvpx.c`)
// ---------------------------------------------------------------------------

/// Cache buffer mirroring `copy_cache_t`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CopyCache {
    pub buffer: Vec<u8>,
}

impl CopyCache {
    pub fn init(width_bytes: usize) -> VlcResult<Self> {
        let aligned = (width_bytes + 0x3f) & !0x3f;
        Ok(Self {
            buffer: vec![0u8; aligned],
        })
    }

    pub fn clean(&mut self) {
        self.buffer.clear();
        self.buffer.shrink_to_fit();
    }
}

fn copy_plane_rows(dst: &mut PicturePlane, src: &PicturePlane, height: usize) {
    let rows = height.min(dst.lines).min(src.lines);
    let cols = dst.visible_pitch.min(src.visible_pitch).min(dst.pitch).min(src.pitch);
    for y in 0..rows {
        let s = y * src.pitch;
        let d = y * dst.pitch;
        dst.pixels[d..d + cols].copy_from_slice(&src.pixels[s..s + cols]);
    }
}

fn split_uv_8(
    dst_u: &mut PicturePlane,
    dst_v: &mut PicturePlane,
    src_uv: &PicturePlane,
    chroma_height: usize,
) {
    let rows = chroma_height
        .min(dst_u.lines)
        .min(dst_v.lines)
        .min(src_uv.lines);
    let pairs = dst_u
        .visible_pitch
        .min(dst_v.visible_pitch)
        .min(src_uv.visible_pitch / 2);
    for y in 0..rows {
        let s_row = y * src_uv.pitch;
        let u_row = y * dst_u.pitch;
        let v_row = y * dst_v.pitch;
        for x in 0..pairs {
            dst_u.pixels[u_row + x] = src_uv.pixels[s_row + x * 2];
            dst_v.pixels[v_row + x] = src_uv.pixels[s_row + x * 2 + 1];
        }
    }
}

fn merge_uv_8(
    dst_uv: &mut PicturePlane,
    src_u: &PicturePlane,
    src_v: &PicturePlane,
    chroma_height: usize,
) {
    let rows = chroma_height
        .min(dst_uv.lines)
        .min(src_u.lines)
        .min(src_v.lines);
    let pairs = src_u
        .visible_pitch
        .min(src_v.visible_pitch)
        .min(dst_uv.visible_pitch / 2);
    for y in 0..rows {
        let d_row = y * dst_uv.pitch;
        let u_row = y * src_u.pitch;
        let v_row = y * src_v.pitch;
        for x in 0..pairs {
            dst_uv.pixels[d_row + x * 2] = src_u.pixels[u_row + x];
            dst_uv.pixels[d_row + x * 2 + 1] = src_v.pixels[v_row + x];
        }
    }
}

fn shift_u16_le(val: u16, bitshift: i32) -> u16 {
    if bitshift > 0 {
        val >> (bitshift as u32)
    } else if bitshift < 0 {
        val << ((-bitshift) as u32)
    } else {
        val
    }
}

fn copy_plane_rows_16_shift(
    dst: &mut PicturePlane,
    src: &PicturePlane,
    height: usize,
    bitshift: i32,
) {
    let rows = height.min(dst.lines).min(src.lines);
    let samples = (dst.visible_pitch.min(src.visible_pitch)) / 2;
    for y in 0..rows {
        let s_row = y * src.pitch;
        let d_row = y * dst.pitch;
        for x in 0..samples {
            let s_idx = s_row + x * 2;
            let d_idx = d_row + x * 2;
            let val = u16::from_le_bytes([src.pixels[s_idx], src.pixels[s_idx + 1]]);
            let shifted = shift_u16_le(val, bitshift).to_le_bytes();
            dst.pixels[d_idx] = shifted[0];
            dst.pixels[d_idx + 1] = shifted[1];
        }
    }
}

fn split_uv_16_shift(
    dst_u: &mut PicturePlane,
    dst_v: &mut PicturePlane,
    src_uv: &PicturePlane,
    chroma_height: usize,
    bitshift: i32,
) {
    let rows = chroma_height
        .min(dst_u.lines)
        .min(dst_v.lines)
        .min(src_uv.lines);
    let pairs = (dst_u.visible_pitch.min(dst_v.visible_pitch) / 2).min(src_uv.visible_pitch / 4);
    for y in 0..rows {
        let s_row = y * src_uv.pitch;
        let u_row = y * dst_u.pitch;
        let v_row = y * dst_v.pitch;
        for x in 0..pairs {
            let su = s_row + x * 4;
            let u_val = u16::from_le_bytes([src_uv.pixels[su], src_uv.pixels[su + 1]]);
            let v_val = u16::from_le_bytes([src_uv.pixels[su + 2], src_uv.pixels[su + 3]]);
            let u_bytes = shift_u16_le(u_val, bitshift).to_le_bytes();
            let v_bytes = shift_u16_le(v_val, bitshift).to_le_bytes();
            dst_u.pixels[u_row + x * 2] = u_bytes[0];
            dst_u.pixels[u_row + x * 2 + 1] = u_bytes[1];
            dst_v.pixels[v_row + x * 2] = v_bytes[0];
            dst_v.pixels[v_row + x * 2 + 1] = v_bytes[1];
        }
    }
}

fn merge_uv_16_shift(
    dst_uv: &mut PicturePlane,
    src_u: &PicturePlane,
    src_v: &PicturePlane,
    chroma_height: usize,
    bitshift: i32,
) {
    let rows = chroma_height
        .min(dst_uv.lines)
        .min(src_u.lines)
        .min(src_v.lines);
    let pairs = (src_u.visible_pitch.min(src_v.visible_pitch) / 2).min(dst_uv.visible_pitch / 4);
    for y in 0..rows {
        let d_row = y * dst_uv.pitch;
        let u_row = y * src_u.pitch;
        let v_row = y * src_v.pitch;
        for x in 0..pairs {
            let u_val = u16::from_le_bytes([
                src_u.pixels[u_row + x * 2],
                src_u.pixels[u_row + x * 2 + 1],
            ]);
            let v_val = u16::from_le_bytes([
                src_v.pixels[v_row + x * 2],
                src_v.pixels[v_row + x * 2 + 1],
            ]);
            let u_bytes = shift_u16_le(u_val, bitshift).to_le_bytes();
            let v_bytes = shift_u16_le(v_val, bitshift).to_le_bytes();
            let du = d_row + x * 4;
            dst_uv.pixels[du] = u_bytes[0];
            dst_uv.pixels[du + 1] = u_bytes[1];
            dst_uv.pixels[du + 2] = v_bytes[0];
            dst_uv.pixels[du + 3] = v_bytes[1];
        }
    }
}

/// Copies and converts planes between `src` and `dst` (`Copy` in `modules/video_chroma/cvpx.c`).
pub fn copy_picture_planes(
    dst: &mut Picture,
    src: &Picture,
    height: usize,
    _cache: &CopyCache,
) -> VlcResult<()> {
    let infcc = src.format.chroma;
    let outfcc = dst.format.chroma;

    if infcc == VLC_CODEC_NV12 {
        if outfcc == VLC_CODEC_NV12 {
            copy_plane_rows(&mut dst.planes[0], &src.planes[0], height);
            copy_plane_rows(&mut dst.planes[1], &src.planes[1], height.div_ceil(2));
        } else if outfcc == VLC_CODEC_I420 {
            copy_plane_rows(&mut dst.planes[0], &src.planes[0], height);
            let (u_planes, v_planes) = dst.planes.split_at_mut(2);
            split_uv_8(&mut u_planes[1], &mut v_planes[0], &src.planes[1], height.div_ceil(2));
        } else {
            return Err(VlcError::InvalidArg(format!("invalid dst chroma {outfcc} for NV12")));
        }
    } else if infcc == VLC_CODEC_P010 {
        if outfcc == VLC_CODEC_P010 {
            copy_plane_rows(&mut dst.planes[0], &src.planes[0], height);
            copy_plane_rows(&mut dst.planes[1], &src.planes[1], height.div_ceil(2));
        } else if outfcc == VLC_CODEC_I420_10L {
            copy_plane_rows_16_shift(&mut dst.planes[0], &src.planes[0], height, 6);
            let (u_planes, v_planes) = dst.planes.split_at_mut(2);
            split_uv_16_shift(
                &mut u_planes[1],
                &mut v_planes[0],
                &src.planes[1],
                height.div_ceil(2),
                6,
            );
        } else {
            return Err(VlcError::InvalidArg(format!("invalid dst chroma {outfcc} for P010")));
        }
    } else if infcc == VLC_CODEC_I420 {
        if outfcc == VLC_CODEC_I420 {
            copy_plane_rows(&mut dst.planes[0], &src.planes[0], height);
            copy_plane_rows(&mut dst.planes[1], &src.planes[1], height.div_ceil(2));
            copy_plane_rows(&mut dst.planes[2], &src.planes[2], height.div_ceil(2));
        } else if outfcc == VLC_CODEC_NV12 {
            copy_plane_rows(&mut dst.planes[0], &src.planes[0], height);
            merge_uv_8(
                &mut dst.planes[1],
                &src.planes[1],
                &src.planes[2],
                height.div_ceil(2),
            );
        } else {
            return Err(VlcError::InvalidArg(format!("invalid dst chroma {outfcc} for I420")));
        }
    } else if infcc == VLC_CODEC_I420_10L {
        if outfcc != VLC_CODEC_P010 {
            return Err(VlcError::InvalidArg(format!(
                "invalid dst chroma {outfcc} for I420_10L"
            )));
        }
        copy_plane_rows_16_shift(&mut dst.planes[0], &src.planes[0], height, -6);
        merge_uv_16_shift(
            &mut dst.planes[1],
            &src.planes[1],
            &src.planes[2],
            height.div_ceil(2),
            -6,
        );
    } else if infcc == VLC_CODEC_NV16 || infcc == VLC_CODEC_NV24 {
        let expected = if infcc == VLC_CODEC_NV16 {
            VLC_CODEC_I422
        } else {
            VLC_CODEC_I444
        };
        if outfcc != expected {
            return Err(VlcError::InvalidArg(format!(
                "invalid dst chroma {outfcc} for {infcc}"
            )));
        }
        copy_plane_rows(&mut dst.planes[0], &src.planes[0], height);
        let (u_planes, v_planes) = dst.planes.split_at_mut(2);
        split_uv_8(&mut u_planes[1], &mut v_planes[0], &src.planes[1], height);
    } else if infcc == VLC_CODEC_P210 || infcc == VLC_CODEC_P410 {
        let expected = if infcc == VLC_CODEC_P210 {
            VLC_CODEC_I422_10L
        } else {
            VLC_CODEC_I444_10L
        };
        if outfcc != expected {
            return Err(VlcError::InvalidArg(format!(
                "invalid dst chroma {outfcc} for {infcc}"
            )));
        }
        copy_plane_rows_16_shift(&mut dst.planes[0], &src.planes[0], height, 6);
        let (u_planes, v_planes) = dst.planes.split_at_mut(2);
        split_uv_16_shift(&mut u_planes[1], &mut v_planes[0], &src.planes[1], height, 6);
    } else if infcc == VLC_CODEC_I422 || infcc == VLC_CODEC_I444 {
        let expected = if infcc == VLC_CODEC_I422 {
            VLC_CODEC_NV16
        } else {
            VLC_CODEC_NV24
        };
        if outfcc != expected {
            return Err(VlcError::InvalidArg(format!(
                "invalid dst chroma {outfcc} for {infcc}"
            )));
        }
        copy_plane_rows(&mut dst.planes[0], &src.planes[0], height);
        merge_uv_8(&mut dst.planes[1], &src.planes[1], &src.planes[2], height);
    } else if infcc == VLC_CODEC_I422_10L || infcc == VLC_CODEC_I444_10L {
        let expected = if infcc == VLC_CODEC_I422_10L {
            VLC_CODEC_P210
        } else {
            VLC_CODEC_P410
        };
        if outfcc != expected {
            return Err(VlcError::InvalidArg(format!(
                "invalid dst chroma {outfcc} for {infcc}"
            )));
        }
        copy_plane_rows_16_shift(&mut dst.planes[0], &src.planes[0], height, -6);
        merge_uv_16_shift(&mut dst.planes[1], &src.planes[1], &src.planes[2], height, -6);
    } else if infcc == VLC_CODEC_UYVY || infcc == VLC_CODEC_BGRA {
        if outfcc != infcc {
            return Err(VlcError::InvalidArg(format!(
                "invalid dst chroma {outfcc} for {infcc}"
            )));
        }
        copy_plane_rows(&mut dst.planes[0], &src.planes[0], height);
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported copy source chroma {infcc}"
        )));
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// SW <-> CVPX Converter (`Open`, `CVPX_TO_SW_Filter`, `SW_TO_CVPX_Filter`)
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SwCvpxDirection {
    CvpxToSw,
    SwToCvpx,
}

#[derive(Debug, Clone)]
struct SwCvpxMatch {
    direction: SwCvpxDirection,
    sw_fmt: VideoFormat,
    need_pool: bool,
    cache_pixel_bytes: usize,
}

fn match_sw_cvpx_formats(fmt_in: &VideoFormat, fmt_out: &VideoFormat) -> VlcResult<SwCvpxMatch> {
    if fmt_in.height != fmt_out.height
        || fmt_in.width != fmt_out.width
        || fmt_in.orientation != fmt_out.orientation
    {
        return Err(VlcError::Generic(
            "SW<->CVPX filter requires matching dimensions and orientation".to_string(),
        ));
    }

    let in_c = fmt_in.chroma;
    let out_c = fmt_out.chroma;

    // Input CVPX -> SW cases (`CASE_CVPX_INPUT` and `CASE_CVPX_INPUT_TO_PLANAR`).
    let cvpx_input_cases: [(VlcFourcc, VlcFourcc, Option<VlcFourcc>, usize, bool); 9] = [
        (VLC_CODEC_CVPX_NV12, VLC_CODEC_NV12, Some(VLC_CODEC_I420), 1, false),
        (VLC_CODEC_CVPX_P010, VLC_CODEC_P010, Some(VLC_CODEC_I420_10L), 2, false),
        (VLC_CODEC_CVPX_UYVY, VLC_CODEC_UYVY, None, 1, false),
        (VLC_CODEC_CVPX_I420, VLC_CODEC_I420, None, 1, false),
        (VLC_CODEC_CVPX_BGRA, VLC_CODEC_BGRA, None, 1, false),
        (VLC_CODEC_CVPX_NV16, VLC_CODEC_NV16, Some(VLC_CODEC_I422), 1, true),
        (VLC_CODEC_CVPX_NV24, VLC_CODEC_NV24, Some(VLC_CODEC_I444), 1, true),
        (VLC_CODEC_CVPX_P210, VLC_CODEC_P210, Some(VLC_CODEC_I422_10L), 2, true),
        (VLC_CODEC_CVPX_P410, VLC_CODEC_P410, Some(VLC_CODEC_I444_10L), 2, true),
    ];

    for (cvpx_fcc, native_sw, alt_planar, pixel_bytes, planar_only) in cvpx_input_cases {
        if in_c == cvpx_fcc {
            let mut sw_fmt = fmt_out.clone();
            if !planar_only && out_c == native_sw {
                return Ok(SwCvpxMatch {
                    direction: SwCvpxDirection::CvpxToSw,
                    sw_fmt,
                    need_pool: false,
                    cache_pixel_bytes: pixel_bytes,
                });
            }
            if alt_planar == Some(out_c) {
                sw_fmt.chroma = native_sw;
                return Ok(SwCvpxMatch {
                    direction: SwCvpxDirection::CvpxToSw,
                    sw_fmt,
                    need_pool: false,
                    cache_pixel_bytes: pixel_bytes,
                });
            }
            return Err(VlcError::Generic(format!(
                "unsupported CVPX->SW conversion {in_c} -> {out_c}"
            )));
        }
    }

    // Output SW -> CVPX cases (`CASE_CVPX_OUTPUT` and `CASE_CVPX_OUTPUT_FROM_PLANAR`).
    for (cvpx_fcc, native_sw, alt_planar, pixel_bytes, planar_only) in cvpx_input_cases {
        if out_c == cvpx_fcc {
            let mut sw_fmt = fmt_in.clone();
            if !planar_only && in_c == native_sw {
                return Ok(SwCvpxMatch {
                    direction: SwCvpxDirection::SwToCvpx,
                    sw_fmt,
                    need_pool: true,
                    cache_pixel_bytes: pixel_bytes,
                });
            }
            if alt_planar == Some(in_c) {
                sw_fmt.chroma = native_sw;
                return Ok(SwCvpxMatch {
                    direction: SwCvpxDirection::SwToCvpx,
                    sw_fmt,
                    need_pool: true,
                    cache_pixel_bytes: pixel_bytes,
                });
            }
            return Err(VlcError::Generic(format!(
                "unsupported SW->CVPX conversion {in_c} -> {out_c}"
            )));
        }
    }

    Err(VlcError::Generic(format!(
        "no CVPX<->SW mapping for {in_c} -> {out_c}"
    )))
}

/// Pure-Rust filter state for SW <-> CVPX conversions (`filter_sys_t` for `Open`).
#[derive(Debug, Clone)]
pub struct CvpxSwFilter {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub vctx_in: Option<VideoContext>,
    pub vctx_out: Option<VideoContext>,
    pub direction: SwCvpxDirection,
    pub sw_fmt: VideoFormat,
    pub pool: Option<CvPixelBufferPool>,
    pub cache: CopyCache,
}

impl CvpxSwFilter {
    /// Opens the SW <-> CVPX converter (`Open` in `modules/video_chroma/cvpx.c`).
    pub fn open(
        fmt_in: EsFormat,
        mut fmt_out: EsFormat,
        vctx_in: Option<VideoContext>,
        decoder_device: Option<&DecoderDevice>,
    ) -> VlcResult<Self> {
        let matched = match_sw_cvpx_formats(&fmt_in.video, &fmt_out.video)?;
        let cache_width = (fmt_in.video.width as usize).saturating_mul(matched.cache_pixel_bytes);
        let cache = CopyCache::init(cache_width)?;

        let (pool, vctx_out) = if matched.need_pool {
            let dev = decoder_device.ok_or_else(|| {
                VlcError::Generic("Missing decoder device for SW->CVPX filter".to_string())
            })?;
            let vctx = VideoContext::create_cvpx(dev, CvpxVideoContextType::Default)?;
            let pool = CvPixelBufferPool::create(&fmt_out.video, CVPX_POOL_DEFAULT_COUNT)?;
            (Some(pool), Some(vctx))
        } else {
            let valid_vctx = vctx_in.as_ref().is_some_and(VideoContext::is_cvpx);
            if !valid_vctx {
                return Err(VlcError::Generic(
                    "CVPX->SW filter requires CVPX input video context".to_string(),
                ));
            }
            (None, None)
        };

        fmt_out.codec = fmt_out.video.chroma;

        Ok(Self {
            fmt_in,
            fmt_out,
            vctx_in,
            vctx_out,
            direction: matched.direction,
            sw_fmt: matched.sw_fmt,
            pool,
            cache,
        })
    }

    /// Filters a single picture (`CVPX_TO_SW_Filter` / `SW_TO_CVPX_Filter`).
    pub fn filter_video(&self, src: Picture) -> VlcResult<Picture> {
        match self.direction {
            SwCvpxDirection::CvpxToSw => self.filter_cvpx_to_sw(&src),
            SwCvpxDirection::SwToCvpx => self.filter_sw_to_cvpx(&src),
        }
    }

    fn filter_cvpx_to_sw(&self, src: &Picture) -> VlcResult<Picture> {
        let cvpx = src
            .cvpx
            .as_ref()
            .ok_or_else(|| VlcError::Generic("source picture lacks CVPX buffer".to_string()))?;
        let src_sw = cvpxpic_create_mapped(&self.sw_fmt, cvpx, self.vctx_in.as_ref())?;
        let mut dst = Picture::new_from_format(&self.fmt_out.video)?;
        let cvpx_height = cvpx
            .lock()
            .map_err(|_| VlcError::Generic("cvpx buffer mutex poisoned".to_string()))?
            .height();
        let copy_h = cvpx_height.min(dst.format.visible_height as usize);
        copy_picture_planes(&mut dst, &src_sw, copy_h, &self.cache)?;
        dst.copy_properties(src);
        Ok(dst)
    }

    fn filter_sw_to_cvpx(&self, src: &Picture) -> VlcResult<Picture> {
        let pool = self
            .pool
            .as_ref()
            .ok_or_else(|| VlcError::Generic("SW->CVPX filter missing pool".to_string()))?;
        let cvpx = pool.new_cvpx()?;
        let cvpx_height = {
            let mut guard = cvpx
                .lock()
                .map_err(|_| VlcError::Generic("cvpx buffer mutex poisoned".to_string()))?;
            guard.attach_mapped_color_properties(&self.sw_fmt);
            guard.height()
        };

        let mut mapped_dst = cvpxpic_create_mapped(&self.sw_fmt, &cvpx, self.vctx_out.as_ref())?;
        let mut dst = Picture::new_from_format(&self.fmt_out.video)?;
        let copy_h = cvpx_height.min(src.format.visible_height as usize);
        copy_picture_planes(&mut mapped_dst, src, copy_h, &self.cache)?;
        cvpxpic_commit_and_attach(&mut dst, &mapped_dst, self.vctx_out.as_ref())?;
        dst.copy_properties(src);
        Ok(dst)
    }

    /// Closes the filter and releases its cache/pool (`Close` in `cvpx.c`).
    pub fn close(&mut self) {
        self.pool = None;
        self.cache.clean();
        self.vctx_out = None;
    }
}

// ---------------------------------------------------------------------------
// CVPX to CVPX VideoToolbox Pixel Transfer (`Open_CVPX_to_CVPX`, `Filter`)
// ---------------------------------------------------------------------------

/// Pure-Rust representation of `VTPixelTransferSessionRef`.
#[derive(Debug, Clone, Default)]
pub struct VtPixelTransferSession {
    pub invalidated: bool,
}

impl VtPixelTransferSession {
    pub fn create() -> Self {
        Self { invalidated: false }
    }

    pub fn invalidate(&mut self) {
        self.invalidated = true;
    }

    /// Transfers and converts/resizes `src_cvpx` into `dst_cvpx` via normalized RGBA intermediate.
    pub fn transfer_image(
        &self,
        src_cvpx: &CvPixelBuffer,
        dst_cvpx: &mut CvPixelBuffer,
    ) -> VlcResult<()> {
        if self.invalidated {
            return Err(VlcError::Generic(
                "VTPixelTransferSession has been invalidated".to_string(),
            ));
        }
        let src_sw_fcc = cvpx_to_sw_native_chroma(src_cvpx.chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported source CVPX chroma {}", src_cvpx.chroma))
        })?;
        let dst_sw_fcc = cvpx_to_sw_native_chroma(dst_cvpx.chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported dest CVPX chroma {}", dst_cvpx.chroma))
        })?;

        if src_cvpx.width == 0 || src_cvpx.height == 0 || dst_cvpx.width == 0 || dst_cvpx.height == 0
        {
            return Err(VlcError::InvalidArg(
                "transfer_image requires non-zero dimensions".to_string(),
            ));
        }

        // Fast exact-copy path when chroma and dimensions match.
        if src_sw_fcc == dst_sw_fcc
            && src_cvpx.width == dst_cvpx.width
            && src_cvpx.height == dst_cvpx.height
        {
            for (d, s) in dst_cvpx.planes.iter_mut().zip(src_cvpx.planes.iter()) {
                copy_plane_rows(d, s, s.lines);
            }
            dst_cvpx.attachments = src_cvpx.attachments.clone();
            return Ok(());
        }

        // Decode source CVPX into RGBA8, resize with nearest-neighbor sampling, encode to dst CVPX.
        let src_rgba = decode_planes_to_rgba(
            src_sw_fcc,
            src_cvpx.width,
            src_cvpx.height,
            &src_cvpx.planes,
        )?;
        let dst_rgba = if src_cvpx.width == dst_cvpx.width && src_cvpx.height == dst_cvpx.height {
            src_rgba
        } else {
            resize_rgba(
                &src_rgba,
                src_cvpx.width,
                src_cvpx.height,
                dst_cvpx.width,
                dst_cvpx.height,
            )
        };
        encode_rgba_to_planes(
            dst_sw_fcc,
            dst_cvpx.width,
            dst_cvpx.height,
            &dst_rgba,
            &mut dst_cvpx.planes,
        )?;
        dst_cvpx.attachments = src_cvpx.attachments.clone();
        Ok(())
    }
}

fn clamp_u8(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

fn yuv_to_rgba(y: u8, u: u8, v: u8) -> [u8; 4] {
    let c = y as i32 - 16;
    let d = u as i32 - 128;
    let e = v as i32 - 128;
    let r = (298 * c + 409 * e + 128) >> 8;
    let g = (298 * c - 100 * d - 208 * e + 128) >> 8;
    let b = (298 * c + 516 * d + 128) >> 8;
    [clamp_u8(r), clamp_u8(g), clamp_u8(b), 255]
}

fn rgba_to_yuv(r: u8, g: u8, b: u8) -> [u8; 3] {
    let r = r as i32;
    let g = g as i32;
    let b = b as i32;
    let y = ((66 * r + 129 * g + 25 * b + 128) >> 8) + 16;
    let u = ((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128;
    let v = ((112 * r - 94 * g - 18 * b + 128) >> 8) + 128;
    [clamp_u8(y), clamp_u8(u), clamp_u8(v)]
}

fn read_u16_msb10_to_u8(plane: &PicturePlane, row: usize, col: usize) -> u8 {
    let idx = row * plane.pitch + col * 2;
    let val = u16::from_le_bytes([plane.pixels[idx], plane.pixels[idx + 1]]);
    (val >> 8) as u8
}

fn write_u8_to_u16_msb10(plane: &mut PicturePlane, row: usize, col: usize, val8: u8) {
    let idx = row * plane.pitch + col * 2;
    let val16 = (val8 as u16) << 8;
    let bytes = val16.to_le_bytes();
    plane.pixels[idx] = bytes[0];
    plane.pixels[idx + 1] = bytes[1];
}

fn decode_planes_to_rgba(
    chroma: VlcFourcc,
    width: usize,
    height: usize,
    planes: &[PicturePlane],
) -> VlcResult<Vec<u8>> {
    let mut out = vec![0u8; width * height * 4];
    if chroma == VLC_CODEC_BGRA {
        let p = &planes[0];
        for y in 0..height {
            for x in 0..width {
                let s = y * p.pitch + x * 4;
                let d = (y * width + x) * 4;
                out[d] = p.pixels[s + 2];
                out[d + 1] = p.pixels[s + 1];
                out[d + 2] = p.pixels[s];
                out[d + 3] = p.pixels[s + 3];
            }
        }
    } else if chroma == VLC_CODEC_UYVY {
        let p = &planes[0];
        for y in 0..height {
            for x in 0..width {
                let pair_base = y * p.pitch + (x / 2) * 4;
                let u = p.pixels[pair_base];
                let y0 = p.pixels[pair_base + 1];
                let v = p.pixels[pair_base + 2];
                let y1 = p.pixels[pair_base + 3];
                let luma = if x % 2 == 0 { y0 } else { y1 };
                let rgba = yuv_to_rgba(luma, u, v);
                let d = (y * width + x) * 4;
                out[d..d + 4].copy_from_slice(&rgba);
            }
        }
    } else if chroma == VLC_CODEC_I420 {
        let (py, pu, pv) = (&planes[0], &planes[1], &planes[2]);
        for y in 0..height {
            for x in 0..width {
                let luma = py.pixels[y * py.pitch + x];
                let u = pu.pixels[(y / 2) * pu.pitch + (x / 2)];
                let v = pv.pixels[(y / 2) * pv.pitch + (x / 2)];
                let rgba = yuv_to_rgba(luma, u, v);
                let d = (y * width + x) * 4;
                out[d..d + 4].copy_from_slice(&rgba);
            }
        }
    } else if chroma == VLC_CODEC_NV12 || chroma == VLC_CODEC_NV16 || chroma == VLC_CODEC_NV24 {
        let (py, puv) = (&planes[0], &planes[1]);
        let sub_x = if chroma == VLC_CODEC_NV24 { 1 } else { 2 };
        let sub_y = if chroma == VLC_CODEC_NV12 { 2 } else { 1 };
        for y in 0..height {
            for x in 0..width {
                let luma = py.pixels[y * py.pitch + x];
                let cx = x / sub_x;
                let cy = y / sub_y;
                let uv_idx = cy * puv.pitch + cx * 2;
                let rgba = yuv_to_rgba(luma, puv.pixels[uv_idx], puv.pixels[uv_idx + 1]);
                let d = (y * width + x) * 4;
                out[d..d + 4].copy_from_slice(&rgba);
            }
        }
    } else if chroma == VLC_CODEC_P010 || chroma == VLC_CODEC_P210 || chroma == VLC_CODEC_P410 {
        let (py, puv) = (&planes[0], &planes[1]);
        let sub_x = if chroma == VLC_CODEC_P410 { 1 } else { 2 };
        let sub_y = if chroma == VLC_CODEC_P010 { 2 } else { 1 };
        for y in 0..height {
            for x in 0..width {
                let luma = read_u16_msb10_to_u8(py, y, x);
                let cx = x / sub_x;
                let cy = y / sub_y;
                let u = read_u16_msb10_to_u8(puv, cy, cx * 2);
                let v = read_u16_msb10_to_u8(puv, cy, cx * 2 + 1);
                let rgba = yuv_to_rgba(luma, u, v);
                let d = (y * width + x) * 4;
                out[d..d + 4].copy_from_slice(&rgba);
            }
        }
    } else {
        return Err(VlcError::Unsupported(format!(
            "cannot decode chroma {chroma} to RGBA"
        )));
    }
    Ok(out)
}

fn resize_rgba(
    src: &[u8],
    src_w: usize,
    src_h: usize,
    dst_w: usize,
    dst_h: usize,
) -> Vec<u8> {
    let mut dst = vec![0u8; dst_w * dst_h * 4];
    for y in 0..dst_h {
        let sy = (y * src_h) / dst_h;
        for x in 0..dst_w {
            let sx = (x * src_w) / dst_w;
            let s_idx = (sy * src_w + sx) * 4;
            let d_idx = (y * dst_w + x) * 4;
            dst[d_idx..d_idx + 4].copy_from_slice(&src[s_idx..s_idx + 4]);
        }
    }
    dst
}

fn encode_rgba_to_planes(
    chroma: VlcFourcc,
    width: usize,
    height: usize,
    rgba: &[u8],
    planes: &mut [PicturePlane],
) -> VlcResult<()> {
    if chroma == VLC_CODEC_BGRA {
        let p = &mut planes[0];
        for y in 0..height {
            for x in 0..width {
                let s = (y * width + x) * 4;
                let d = y * p.pitch + x * 4;
                p.pixels[d] = rgba[s + 2];
                p.pixels[d + 1] = rgba[s + 1];
                p.pixels[d + 2] = rgba[s];
                p.pixels[d + 3] = rgba[s + 3];
            }
        }
    } else if chroma == VLC_CODEC_UYVY {
        let p = &mut planes[0];
        for y in 0..height {
            for x in (0..width).step_by(2) {
                let s0 = (y * width + x) * 4;
                let yuv0 = rgba_to_yuv(rgba[s0], rgba[s0 + 1], rgba[s0 + 2]);
                let y1 = if x + 1 < width {
                    let s1 = (y * width + x + 1) * 4;
                    rgba_to_yuv(rgba[s1], rgba[s1 + 1], rgba[s1 + 2])[0]
                } else {
                    yuv0[0]
                };
                let d = y * p.pitch + (x / 2) * 4;
                p.pixels[d] = yuv0[1];
                p.pixels[d + 1] = yuv0[0];
                p.pixels[d + 2] = yuv0[2];
                p.pixels[d + 3] = y1;
            }
        }
    } else if chroma == VLC_CODEC_I420 {
        let (p0, rest) = planes.split_at_mut(1);
        let (p1, p2) = rest.split_at_mut(1);
        let (py, pu, pv) = (&mut p0[0], &mut p1[0], &mut p2[0]);
        for y in 0..height {
            for x in 0..width {
                let s = (y * width + x) * 4;
                let yuv = rgba_to_yuv(rgba[s], rgba[s + 1], rgba[s + 2]);
                py.pixels[y * py.pitch + x] = yuv[0];
                if y % 2 == 0 && x % 2 == 0 {
                    pu.pixels[(y / 2) * pu.pitch + (x / 2)] = yuv[1];
                    pv.pixels[(y / 2) * pv.pitch + (x / 2)] = yuv[2];
                }
            }
        }
    } else if chroma == VLC_CODEC_NV12 || chroma == VLC_CODEC_NV16 || chroma == VLC_CODEC_NV24 {
        let (p0, p1) = planes.split_at_mut(1);
        let (py, puv) = (&mut p0[0], &mut p1[0]);
        let sub_x = if chroma == VLC_CODEC_NV24 { 1 } else { 2 };
        let sub_y = if chroma == VLC_CODEC_NV12 { 2 } else { 1 };
        for y in 0..height {
            for x in 0..width {
                let s = (y * width + x) * 4;
                let yuv = rgba_to_yuv(rgba[s], rgba[s + 1], rgba[s + 2]);
                py.pixels[y * py.pitch + x] = yuv[0];
                if y % sub_y == 0 && x % sub_x == 0 {
                    let uv_idx = (y / sub_y) * puv.pitch + (x / sub_x) * 2;
                    puv.pixels[uv_idx] = yuv[1];
                    puv.pixels[uv_idx + 1] = yuv[2];
                }
            }
        }
    } else if chroma == VLC_CODEC_P010 || chroma == VLC_CODEC_P210 || chroma == VLC_CODEC_P410 {
        let (p0, p1) = planes.split_at_mut(1);
        let (py, puv) = (&mut p0[0], &mut p1[0]);
        let sub_x = if chroma == VLC_CODEC_P410 { 1 } else { 2 };
        let sub_y = if chroma == VLC_CODEC_P010 { 2 } else { 1 };
        for y in 0..height {
            for x in 0..width {
                let s = (y * width + x) * 4;
                let yuv = rgba_to_yuv(rgba[s], rgba[s + 1], rgba[s + 2]);
                write_u8_to_u16_msb10(py, y, x, yuv[0]);
                if y % sub_y == 0 && x % sub_x == 0 {
                    let cy = y / sub_y;
                    let cx = x / sub_x;
                    write_u8_to_u16_msb10(puv, cy, cx * 2, yuv[1]);
                    write_u8_to_u16_msb10(puv, cy, cx * 2 + 1, yuv[2]);
                }
            }
        }
    } else {
        return Err(VlcError::Unsupported(format!(
            "cannot encode RGBA to chroma {chroma}"
        )));
    }
    Ok(())
}

/// CVPX-to-CVPX converter (`Open_CVPX_to_CVPX` / `OpenTransfer` / `Filter` / `Close_CVPX_to_CVPX`).
#[derive(Debug, Clone)]
pub struct CvpxToCvpxFilter {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub vctx_in: VideoContext,
    pub vctx_out: VideoContext,
    pub vttransfer: VtPixelTransferSession,
    pub pool: CvPixelBufferPool,
}

impl CvpxToCvpxFilter {
    /// Opens the CVPX-to-CVPX VideoToolbox transfer filter (`OpenTransfer` / `Open_CVPX_to_CVPX`).
    pub fn open(
        fmt_in: EsFormat,
        mut fmt_out: EsFormat,
        vctx_in: Option<VideoContext>,
    ) -> VlcResult<Self> {
        if fmt_in.video.orientation != fmt_out.video.orientation {
            return Err(VlcError::Generic(
                "CVPX-to-CVPX filter requires matching orientations".to_string(),
            ));
        }
        // Avoid conversion to self if we're not resizing.
        if fmt_in.video.chroma == fmt_out.video.chroma
            && fmt_in.video.visible_width == fmt_out.video.visible_width
            && fmt_in.video.visible_height == fmt_out.video.visible_height
        {
            return Err(VlcError::Generic(
                "no-op CVPX-to-CVPX conversion rejected".to_string(),
            ));
        }

        let vctx = vctx_in.ok_or_else(|| {
            VlcError::Generic("CVPX-to-CVPX filter requires CVPX video context".to_string())
        })?;
        if !vctx.is_cvpx() {
            return Err(VlcError::Generic(
                "input video context is not CVPX".to_string(),
            ));
        }

        if !is_cvpx_chroma(fmt_in.video.chroma) || !is_cvpx_chroma(fmt_out.video.chroma) {
            return Err(VlcError::Generic(format!(
                "unsupported CVPX chroma pair {} -> {}",
                fmt_in.video.chroma, fmt_out.video.chroma
            )));
        }

        let vttransfer = VtPixelTransferSession::create();
        let pool = CvPixelBufferPool::create(&fmt_out.video, CVPX_POOL_DEFAULT_COUNT)?;
        fmt_out.codec = fmt_out.video.chroma;
        let vctx_out = vctx.clone();

        Ok(Self {
            fmt_in,
            fmt_out,
            vctx_in: vctx,
            vctx_out,
            vttransfer,
            pool,
        })
    }

    /// Executes `Filter` on a CVPX-backed picture.
    pub fn filter_video(&self, src: Picture) -> VlcResult<Picture> {
        let src_cvpx = src
            .cvpx
            .as_ref()
            .ok_or_else(|| VlcError::Generic("source picture missing CVPX buffer".to_string()))?;
        let mut dst = Picture::new_from_format(&self.fmt_out.video)?;
        let dst_cvpx = self.pool.new_cvpx()?;
        {
            let src_guard = src_cvpx
                .lock()
                .map_err(|_| VlcError::Generic("src cvpx mutex poisoned".to_string()))?;
            let mut dst_guard = dst_cvpx
                .lock()
                .map_err(|_| VlcError::Generic("dst cvpx mutex poisoned".to_string()))?;
            self.vttransfer.transfer_image(&src_guard, &mut dst_guard)?;
        }
        dst.cvpx = Some(dst_cvpx);
        dst.vctx = Some(self.vctx_out.clone());
        dst.copy_properties(&src);
        Ok(dst)
    }

    /// Closes and invalidates the transfer session (`Close_CVPX_to_CVPX`).
    pub fn close(&mut self) {
        self.vttransfer.invalidate();
    }
}

// ---------------------------------------------------------------------------
// Chained CVPX Resize + Conversion (`Open_chain_CVPX` / `OpenChain`)
// ---------------------------------------------------------------------------

/// A single converter stage inside `CvpxChainFilter`.
#[derive(Debug, Clone)]
pub enum CvpxChainStage {
    SwCvpx(CvpxSwFilter),
    CvpxToCvpx(CvpxToCvpxFilter),
}

impl CvpxChainStage {
    pub fn fmt_in(&self) -> &EsFormat {
        match self {
            Self::SwCvpx(f) => &f.fmt_in,
            Self::CvpxToCvpx(f) => &f.fmt_in,
        }
    }

    pub fn fmt_out(&self) -> &EsFormat {
        match self {
            Self::SwCvpx(f) => &f.fmt_out,
            Self::CvpxToCvpx(f) => &f.fmt_out,
        }
    }

    pub fn vctx_out(&self) -> Option<&VideoContext> {
        match self {
            Self::SwCvpx(f) => f.vctx_out.as_ref(),
            Self::CvpxToCvpx(f) => Some(&f.vctx_out),
        }
    }

    pub fn filter_video(&self, pic: Picture) -> VlcResult<Picture> {
        match self {
            Self::SwCvpx(f) => f.filter_video(pic),
            Self::CvpxToCvpx(f) => f.filter_video(pic),
        }
    }

    pub fn close(&mut self) {
        match self {
            Self::SwCvpx(f) => f.close(),
            Self::CvpxToCvpx(f) => f.close(),
        }
    }
}

/// Filter chain object variables (`var_Type`, `var_Create`, `var_SetBool`, `var_Destroy`).
#[derive(Debug, Clone, Default)]
pub struct FilterVariables {
    vars: HashMap<String, VlcValue>,
}

impl FilterVariables {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.vars.contains_key(name)
    }

    pub fn set_bool(&mut self, name: impl Into<String>, value: bool) {
        self.vars.insert(name.into(), VlcValue::Bool(value));
    }

    pub fn get_bool(&self, name: &str) -> Option<bool> {
        match self.vars.get(name) {
            Some(VlcValue::Bool(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn destroy(&mut self, name: &str) {
        self.vars.remove(name);
    }
}

/// Two-stage CVPX resize + chroma conversion chain (`Open_chain_CVPX`).
#[derive(Debug, Clone)]
pub struct CvpxChainFilter {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub vctx_out: Option<VideoContext>,
    pub stages: [CvpxChainStage; 2],
    pub vars: FilterVariables,
    pub flushed_count: u64,
}

impl CvpxChainFilter {
    /// Opens the two-stage CVPX conversion chain (`OpenChain` / `Open_chain_CVPX`).
    pub fn open(
        fmt_in: EsFormat,
        mut fmt_out: EsFormat,
        vctx_in: Option<VideoContext>,
        decoder_device: Option<&DecoderDevice>,
        parent_vars: Option<&FilterVariables>,
    ) -> VlcResult<Self> {
        if fmt_in.video.orientation != fmt_out.video.orientation {
            return Err(VlcError::Generic(
                "CVPX chain requires matching orientations".to_string(),
            ));
        }

        if parent_vars.is_some_and(|pv| pv.contains(CVPX_CHROMA_CHAIN_VAR)) {
            return Err(VlcError::Generic(
                "already inside a cvpx-chroma-chain".to_string(),
            ));
        }

        let input_chroma = fmt_in.video.chroma;
        let output_chroma = fmt_out.video.chroma;

        let is_input_cvpx = is_cvpx_chroma(input_chroma);
        let is_output_cvpx = is_cvpx_chroma(output_chroma);

        if !is_input_cvpx && !is_output_cvpx {
            return Err(VlcError::Generic(
                "neither input nor output is CVPX chroma".to_string(),
            ));
        }
        if is_input_cvpx && is_output_cvpx {
            return Err(VlcError::Generic(
                "both input and output are CVPX; direct CVPX-to-CVPX should be used".to_string(),
            ));
        }

        if is_input_cvpx && !vctx_in.as_ref().is_some_and(VideoContext::is_cvpx) {
            return Err(VlcError::Generic(
                "CVPX chain with CVPX input requires CVPX video context".to_string(),
            ));
        }

        let is_input_valid = is_input_cvpx || is_supported_sw_chroma(input_chroma);
        let is_output_valid = is_output_cvpx || is_supported_sw_chroma(output_chroma);
        if !is_input_valid || !is_output_valid {
            return Err(VlcError::Generic(format!(
                "unsupported chroma pair {input_chroma} -> {output_chroma} for CVPX chain"
            )));
        }

        let mut mid_fmt = if is_input_cvpx {
            fmt_out.clone()
        } else {
            fmt_in.clone()
        };
        let mid_chroma = get_intermediate_chroma(input_chroma, output_chroma)?;
        mid_fmt.video.chroma = mid_chroma;
        mid_fmt.codec = mid_chroma;

        let mut vars = FilterVariables::new();
        vars.set_bool(CVPX_CHROMA_CHAIN_VAR, true);

        let (stage1, stage2) = if is_input_cvpx {
            // Stage 1: CVPX_in -> CVPX_mid (transfer + resize), Stage 2: CVPX_mid -> SW_out
            let f1 = CvpxToCvpxFilter::open(fmt_in.clone(), mid_fmt.clone(), vctx_in)?;
            let mid_vctx = f1.vctx_out.clone();
            let f2 = CvpxSwFilter::open(mid_fmt, fmt_out.clone(), Some(mid_vctx), decoder_device)?;
            (CvpxChainStage::CvpxToCvpx(f1), CvpxChainStage::SwCvpx(f2))
        } else {
            // Stage 1: SW_in -> CVPX_mid, Stage 2: CVPX_mid -> CVPX_out (transfer + resize)
            let f1 = CvpxSwFilter::open(fmt_in.clone(), mid_fmt.clone(), vctx_in, decoder_device)?;
            let mid_vctx = f1.vctx_out.clone();
            let f2 = CvpxToCvpxFilter::open(mid_fmt, fmt_out.clone(), mid_vctx)?;
            (CvpxChainStage::SwCvpx(f1), CvpxChainStage::CvpxToCvpx(f2))
        };

        let vctx_out = stage2.vctx_out().cloned();
        fmt_out.codec = fmt_out.video.chroma;

        Ok(Self {
            fmt_in,
            fmt_out,
            vctx_out,
            stages: [stage1, stage2],
            vars,
            flushed_count: 0,
        })
    }

    /// Runs `chain_CVPX_Filter` through both stages.
    pub fn filter_video(&self, pic: Picture) -> VlcResult<Picture> {
        let mid = self.stages[0].filter_video(pic)?;
        self.stages[1].filter_video(mid)
    }

    /// Flushes the conversion chain (`chain_CVPX_Flush`).
    pub fn flush(&mut self) {
        self.flushed_count += 1;
    }

    /// Formats the conversion chain summary (`PrintConversionChain`).
    pub fn describe_chain(&self) -> Vec<String> {
        self.stages
            .iter()
            .map(|stage| {
                let fi = &stage.fmt_in().video;
                let fo = &stage.fmt_out().video;
                format!(
                    " - conversion {} ({}x{}) -> {} ({}x{})",
                    fi.chroma,
                    fi.visible_width,
                    fi.visible_height,
                    fo.chroma,
                    fo.visible_width,
                    fo.visible_height
                )
            })
            .collect()
    }

    /// Closes the chain and removes `cvpx-chroma-chain` (`Close_chain_CVPX`).
    pub fn close(&mut self) {
        for stage in &mut self.stages {
            stage.close();
        }
        self.vars.destroy(CVPX_CHROMA_CHAIN_VAR);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vt_device() -> DecoderDevice {
        DecoderDevice {
            device_type: DecoderDeviceType::VideoToolbox,
        }
    }

    fn cvpx_ctx() -> VideoContext {
        VideoContext::Cvpx {
            subtype: CvpxVideoContextType::Default,
            device_type: DecoderDeviceType::VideoToolbox,
        }
    }

    #[test]
    fn test_probe_chroma_and_intermediate_mapping() {
        let mut entries = Vec::new();
        probe_chroma(&mut entries);
        assert_eq!(entries.len(), 25);
        assert_eq!(entries[0].src, VLC_CODEC_CVPX_BGRA);
        assert_eq!(entries[0].dst, VLC_CODEC_CVPX_I420);
        assert_eq!(entries[24].src, VLC_CODEC_CVPX_P410);
        assert_eq!(entries[24].dst, VLC_CODEC_I444_10L);

        assert_eq!(
            get_intermediate_chroma(VLC_CODEC_I420_10L, VLC_CODEC_CVPX_BGRA).unwrap(),
            VLC_CODEC_CVPX_P010
        );
        assert_eq!(
            get_intermediate_chroma(VLC_CODEC_CVPX_NV12, VLC_CODEC_I422_10L).unwrap(),
            VLC_CODEC_CVPX_P210
        );
    }

    #[test]
    fn test_sw_to_cvpx_and_back_i420_via_nv12() {
        let in_fmt = EsFormat::from_video(VideoFormat::new(VLC_CODEC_I420, 4, 4));
        let cvpx_fmt = EsFormat::from_video(VideoFormat::new(VLC_CODEC_CVPX_NV12, 4, 4));
        let out_fmt = EsFormat::from_video(VideoFormat::new(VLC_CODEC_I420, 4, 4));

        let dev = vt_device();
        let mut to_cvpx = CvpxSwFilter::open(in_fmt, cvpx_fmt.clone(), None, Some(&dev)).unwrap();
        let mut src = Picture::new_from_format(&to_cvpx.fmt_in.video).unwrap();
        src.date = vlc_tick_from_ms(42);
        // Fill Y plane (16 bytes) and U/V planes (4 bytes each).
        for (i, b) in src.planes[0].pixels.iter_mut().enumerate() {
            *b = (16 + i) as u8;
        }
        for (i, b) in src.planes[1].pixels.iter_mut().enumerate() {
            *b = (100 + i) as u8;
        }
        for (i, b) in src.planes[2].pixels.iter_mut().enumerate() {
            *b = (200 + i) as u8;
        }

        let cvpx_pic = to_cvpx.filter_video(src.clone()).unwrap();
        assert_eq!(cvpx_pic.date, vlc_tick_from_ms(42));
        assert!(cvpx_pic.cvpx.is_some());

        let mut to_sw = CvpxSwFilter::open(
            cvpx_fmt,
            out_fmt,
            to_cvpx.vctx_out.clone(),
            None,
        )
        .unwrap();
        let roundtrip = to_sw.filter_video(cvpx_pic).unwrap();
        assert_eq!(roundtrip.date, vlc_tick_from_ms(42));
        assert_eq!(roundtrip.planes[0].pixels, src.planes[0].pixels);
        assert_eq!(roundtrip.planes[1].pixels, src.planes[1].pixels);
        assert_eq!(roundtrip.planes[2].pixels, src.planes[2].pixels);

        to_cvpx.close();
        to_sw.close();
    }

    #[test]
    fn test_p010_to_i420_10l_bitshift_copy() {
        let p010_fmt = EsFormat::from_video(VideoFormat::new(VLC_CODEC_P010, 2, 2));
        let i420_10l_fmt = EsFormat::from_video(VideoFormat::new(VLC_CODEC_I420_10L, 2, 2));
        let mut src = Picture::new_from_format(&p010_fmt.video).unwrap();
        let mut dst = Picture::new_from_format(&i420_10l_fmt.video).unwrap();

        // 10-bit value 0x02AA stored MSB-aligned in P010 => 0x02AA << 6 = 0xAA80.
        let msb_y = (0x02AAu16 << 6).to_le_bytes();
        for chunk in src.planes[0].pixels.chunks_exact_mut(2) {
            chunk.copy_from_slice(&msb_y);
        }
        let msb_u = (0x0155u16 << 6).to_le_bytes();
        let msb_v = (0x0311u16 << 6).to_le_bytes();
        src.planes[1].pixels[0..2].copy_from_slice(&msb_u);
        src.planes[1].pixels[2..4].copy_from_slice(&msb_v);

        let cache = CopyCache::init(4).unwrap();
        copy_picture_planes(&mut dst, &src, 2, &cache).unwrap();

        assert_eq!(
            u16::from_le_bytes([dst.planes[0].pixels[0], dst.planes[0].pixels[1]]),
            0x02AA
        );
        assert_eq!(
            u16::from_le_bytes([dst.planes[1].pixels[0], dst.planes[1].pixels[1]]),
            0x0155
        );
        assert_eq!(
            u16::from_le_bytes([dst.planes[2].pixels[0], dst.planes[2].pixels[1]]),
            0x0311
        );
    }

    #[test]
    fn test_cvpx_to_cvpx_and_chain_resize() {
        // Direct CVPX-to-CVPX self-conversion without resize must be rejected.
        let f_same = EsFormat::from_video(VideoFormat::new(VLC_CODEC_CVPX_BGRA, 4, 4));
        assert!(CvpxToCvpxFilter::open(f_same.clone(), f_same, Some(cvpx_ctx())).is_err());

        // Chained SW -> CVPX -> CVPX(resized) conversion: BGRA 4x4 -> CVPX_BGRA -> CVPX_I420 2x2.
        let dev = vt_device();
        let sw_in = EsFormat::from_video(VideoFormat::new(VLC_CODEC_BGRA, 4, 4));
        let cvpx_out = EsFormat::from_video(VideoFormat::new(VLC_CODEC_CVPX_I420, 2, 2));
        let mut chain = CvpxChainFilter::open(sw_in, cvpx_out, None, Some(&dev), None).unwrap();

        // Recursive chain creation with parent_vars containing cvpx-chroma-chain must fail.
        assert!(
            CvpxChainFilter::open(
                EsFormat::from_video(VideoFormat::new(VLC_CODEC_BGRA, 4, 4)),
                EsFormat::from_video(VideoFormat::new(VLC_CODEC_CVPX_I420, 2, 2)),
                None,
                Some(&dev),
                Some(&chain.vars),
            )
            .is_err()
        );

        let mut pic = Picture::new_from_format(&chain.fmt_in.video).unwrap();
        pic.date = vlc_tick_from_sec(1);
        for px in pic.planes[0].pixels.chunks_exact_mut(4) {
            px.copy_from_slice(&[30, 120, 200, 255]);
        }

        let out = chain.filter_video(pic).unwrap();
        assert_eq!(out.date, vlc_tick_from_sec(1));
        assert_eq!(out.format.chroma, VLC_CODEC_CVPX_I420);
        assert_eq!(out.format.width, 2);
        assert_eq!(out.format.height, 2);
        let buf = out.cvpx.as_ref().unwrap().lock().unwrap();
        assert_eq!(buf.width, 2);
        assert_eq!(buf.height, 2);
        drop(buf);

        assert_eq!(chain.describe_chain().len(), 2);
        chain.flush();
        assert_eq!(chain.flushed_count, 1);
        chain.close();
        assert!(!chain.vars.contains(CVPX_CHROMA_CHAIN_VAR));
    }
}
