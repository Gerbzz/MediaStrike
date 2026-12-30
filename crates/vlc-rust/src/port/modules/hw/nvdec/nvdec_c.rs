//! Pure-Rust port of `videolan/vlc` `modules/hw/nvdec/nvdec.c`.
//!
//! Upstream provenance:
//! - Source: `modules/hw/nvdec/nvdec.c` (~1191 LOC)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Jai Luthra, Steve Lhomme
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements the NVDEC hardware video decoder and CUDA decoder
//! device state machine, surface/chroma mapping, H.264/HEVC extradata and
//! CEA-608/708 closed-caption SEI extraction, VC-1 header scanning, hardware
//! surface pool management, and picture display dispatch in 100% safe Rust.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, Once};

use crate::prelude::*;

/// CUDA device attribute for texture base address / pitch alignment.
pub const CU_DEVICE_ATTRIBUTE_TEXTURE_ALIGNMENT: i32 = 14;

/// Module priority (higher than avcodec to prefer NVDEC when an NVIDIA GPU is present).
pub const NVDEC_PRIORITY: i32 = 71;

/// Decoder device submodule priority.
pub const NVDEC_DEC_DEVICE_PRIORITY: i32 = 3;

/// Maximum reference surfaces required for H.264 / HEVC / VC-1 / WMV3.
pub const MAX_HXXX_SURFACES: usize = 16 + 1;

/// Maximum parser display delay in surfaces.
pub const NVDEC_DISPLAY_SURFACES: u32 = 1;

/// Number of in-flight buffers in the opaque GPU output pool.
pub const MAX_POOL_SIZE: usize = 4;

/// Width alignment in pixels required for NVDEC decoded output surfaces.
pub const OUTPUT_WIDTH_ALIGN: u32 = 16;

/// Module option key and UI descriptions for deinterlacing.
pub const NVDEC_DEINT_VAR: &str = "nvdec-deint";
pub const DEINTERLACE_MODULE_TEXT: &str = "Integrated deinterlacing";
pub const DEINTERLACE_MODULE_LONGTEXT: &str = "Specify the deinterlace mode to use.";

/// Human-readable deinterlace mode names matching `ppsz_deinterlace_type`.
pub const DEINTERLACE_TYPE_NAMES: [&str; 3] = ["Disable", "Bob", "Adaptive"];

/// Integer deinterlace values matching `ppsi_deinterlace_type`.
pub const DEINTERLACE_TYPE_VALUES: [CudaVideoDeinterlaceMode; 3] = [
    CudaVideoDeinterlaceMode::Weave,
    CudaVideoDeinterlaceMode::Bob,
    CudaVideoDeinterlaceMode::Adaptive,
];

/// VC-1 sequence header Annex-B start code (`0x00 0x00 0x01 0x0f`).
pub const VC1_SEQ_START_CODE: [u8; 4] = [0x00, 0x00, 0x01, 0x0f];

/// VC-1 frame start code prepended to each packet (`0x00 0x00 0x01 0x0d`).
pub const VC1_FRAME_START_CODE: [u8; 4] = [0x00, 0x00, 0x01, 0x0d];

// VLC FourCC constants referenced by `nvdec.c` and `nvdec_fmt.h`.
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const VLC_CODEC_WMV3: VlcFourcc = VlcFourcc::from_bytes(*b"WMV3");
pub const VLC_CODEC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");

pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");

pub const VLC_CODEC_NVDEC_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"NVD8");
pub const VLC_CODEC_NVDEC_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"NVD0");
pub const VLC_CODEC_NVDEC_OPAQUE_16B: VlcFourcc = VlcFourcc::from_bytes(*b"NVD6");
pub const VLC_CODEC_NVDEC_OPAQUE_444: VlcFourcc = VlcFourcc::from_bytes(*b"NV48");
pub const VLC_CODEC_NVDEC_OPAQUE_444_16B: VlcFourcc = VlcFourcc::from_bytes(*b"NV46");

/// CUVID packet flags.
pub const CUVID_PKT_ENDOFSTREAM: u32 = 0x01;
pub const CUVID_PKT_TIMESTAMP: u32 = 0x02;

/// H.264 / HEVC NAL & SEI constants used for caption extraction.
const H264_NAL_SEI: u8 = 6;
const HEVC_NAL_PREF_SEI: u8 = 39;
const HEVC_NAL_SUFF_SEI: u8 = 40;
const HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35: u32 = 4;
const CC_REORDER_DEPTH: i32 = 4;

/// Static descriptor matching the `vlc_module_begin()` block in `nvdec.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NvdecModuleDescriptor {
    pub description: &'static str,
    pub shortname: &'static str,
    pub capability: &'static str,
    pub priority: i32,
    pub device_shortcut: &'static str,
    pub device_priority: i32,
    pub default_deint: CudaVideoDeinterlaceMode,
}

pub const NVDEC_MODULE_DESCRIPTOR: NvdecModuleDescriptor = NvdecModuleDescriptor {
    description: "NVDEC video decoder",
    shortname: "nvdec",
    capability: "video decoder",
    priority: NVDEC_PRIORITY,
    device_shortcut: "nvdec",
    device_priority: NVDEC_DEC_DEVICE_PRIORITY,
    default_deint: CudaVideoDeinterlaceMode::Bob,
};

/// CUVID deinterlacing mode (`cudaVideoDeinterlaceMode`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CudaVideoDeinterlaceMode {
    Weave = 0,
    #[default]
    Bob = 1,
    Adaptive = 2,
}

impl CudaVideoDeinterlaceMode {
    /// Maps the VLC integer configuration variable `nvdec-deint` to a CUVID mode.
    pub const fn from_vlc_var(val: i64) -> Self {
        if val <= 0 {
            Self::Weave
        } else if val == 1 {
            Self::Bob
        } else {
            Self::Adaptive
        }
    }
}

/// CUVID chroma format (`cudaVideoChromaFormat`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CudaVideoChromaFormat {
    Monochrome = 0,
    Yuv420 = 1,
    Yuv422 = 2,
    Yuv444 = 3,
}

/// CUVID decoded output surface format (`cudaVideoSurfaceFormat`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CudaVideoSurfaceFormat {
    Nv12 = 0,
    P016 = 1,
    Yuv444 = 2,
    Yuv444_16Bit = 3,
}

/// CUVID codec identifier (`cudaVideoCodec`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CudaVideoCodec {
    Mpeg1 = 0,
    Mpeg2 = 1,
    Mpeg4 = 2,
    Vc1 = 3,
    H264 = 4,
    Hevc = 8,
    Vp8 = 9,
    Vp9 = 10,
}

/// Opaque CUDA device memory pointer (`CUdeviceptr`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CuDevicePtr(pub u64);

impl CuDevicePtr {
    pub const NULL: Self = Self(0);

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Memory location type for 2D CUDA copies (`CUmemorytype`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CuMemoryType {
    Host,
    Device,
}

/// 2D memory copy descriptor (`CUDA_MEMCPY2D`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CudaMemcpy2D {
    pub src_memory_type: CuMemoryType,
    pub src_device: CuDevicePtr,
    pub src_y: usize,
    pub src_pitch: usize,
    pub dst_memory_type: CuMemoryType,
    pub dst_device: CuDevicePtr,
    pub dst_plane_index: Option<usize>,
    pub dst_pitch: usize,
    pub dst_y: usize,
    pub width_in_bytes: usize,
    pub height: usize,
}

/// Display crop rectangle from `CUVIDEOFORMAT::display_area`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CuVideoRect {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

/// Video format reported by NVDEC parser (`CUVIDEOFORMAT`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuVideoFormat {
    pub coded_width: u32,
    pub coded_height: u32,
    pub display_area: CuVideoRect,
    pub codec: CudaVideoCodec,
    pub chroma_format: CudaVideoChromaFormat,
    pub bit_depth_luma_minus8: u8,
    pub min_num_decode_surfaces: u32,
    pub frame_rate: VlcRational,
}

/// Hardware decoder capability query/response (`CUVIDDECODECAPS`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuvidDecodeCaps {
    pub codec_type: CudaVideoCodec,
    pub chroma_format: CudaVideoChromaFormat,
    pub bit_depth_minus8: u8,
    pub is_supported: bool,
    pub min_width: u32,
    pub min_height: u32,
    pub max_width: u32,
    pub max_height: u32,
}

impl Default for CuvidDecodeCaps {
    fn default() -> Self {
        Self {
            codec_type: CudaVideoCodec::H264,
            chroma_format: CudaVideoChromaFormat::Yuv420,
            bit_depth_minus8: 0,
            is_supported: false,
            min_width: 0,
            min_height: 0,
            max_width: 0,
            max_height: 0,
        }
    }
}

/// Parameters to instantiate a CUVID hardware decoder (`CUVIDDECODECREATEINFO`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuvidDecodeCreateInfo {
    pub width: u32,
    pub height: u32,
    pub target_width: u32,
    pub target_height: u32,
    pub bit_depth_minus8: u8,
    pub output_format: CudaVideoSurfaceFormat,
    pub codec_type: CudaVideoCodec,
    pub chroma_format: CudaVideoChromaFormat,
    pub num_decode_surfaces: usize,
    pub num_output_surfaces: usize,
    pub deinterlace_mode: CudaVideoDeinterlaceMode,
}

/// Picture decode parameters delivered by CUVID parser (`CUVIDPICPARAMS`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuvidPicParams {
    pub curr_pic_idx: i32,
    pub field_pic_flag: bool,
    pub bitstream_data: Vec<u8>,
}

/// Picture display info delivered by CUVID parser (`CUVIDPARSERDISPINFO`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CuvidParserDispInfo {
    pub picture_index: i32,
    pub progressive_frame: bool,
    pub top_field_first: bool,
    pub repeat_first_field: i32,
    pub timestamp: VlcTick,
}

/// Post-processing parameters passed to `cuvidMapVideoFrame` (`CUVIDPROCPARAMS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CuvidProcParams {
    pub progressive_frame: bool,
    pub top_field_first: bool,
    pub second_field: i32,
    pub unpaired_field: bool,
}

/// Input packet passed to `cuvidParseVideoData` (`CUVIDSOURCEDATAPACKET`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuvidSourceDataPacket {
    pub flags: u32,
    pub payload: Vec<u8>,
    pub timestamp: VlcTick,
}

/// Parser configuration parameters (`CUVIDPARSERPARAMS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CuvidParserParams {
    pub codec_type: CudaVideoCodec,
    pub clock_rate: i64,
    pub max_display_delay: u32,
    pub max_num_decode_surfaces: u32,
}

/// VLC color primaries subset relevant to H.264/HEVC format propagation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt709,
    Bt601_525,
    Bt601_625,
    Bt2020,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Bt709,
    Srgb,
    SmpteSt2084,
    Hlg,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt709,
    Bt601,
    Bt2020,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Limited,
    Full,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoColorimetry {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
}

/// VLC `video_format_t` representation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
    pub colorimetry: VideoColorimetry,
}

/// Decoder input format (`es_format_t` subset).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DecoderInputFormat {
    pub codec: VlcFourcc,
    pub profile: i32,
    pub extra: Vec<u8>,
    pub has_vpx_alpha: bool,
    pub video: VideoFormat,
}

/// Chroma plane vertical/horizontal ratio (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaPlaneDesc {
    pub w: VlcRational,
    pub h: VlcRational,
}

/// Simplified `vlc_chroma_description_t` for NVDEC output formats.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: usize,
    pub planes: [ChromaPlaneDesc; 3],
}

/// Returns the chroma plane layout for software chromas produced by NVDEC.
pub const fn vlc_fourcc_get_chroma_description(fourcc: VlcFourcc) -> Option<ChromaDescription> {
    let one = VlcRational::new(1, 1);
    let half = VlcRational::new(1, 2);
    if fourcc.0 == VLC_CODEC_NV12.0 || fourcc.0 == VLC_CODEC_P010.0 || fourcc.0 == VLC_CODEC_P016.0
    {
        Some(ChromaDescription {
            plane_count: 2,
            planes: [
                ChromaPlaneDesc { w: one, h: one },
                ChromaPlaneDesc { w: one, h: half },
                ChromaPlaneDesc { w: one, h: half },
            ],
        })
    } else if fourcc.0 == VLC_CODEC_I444.0 || fourcc.0 == VLC_CODEC_I444_16L.0 {
        Some(ChromaDescription {
            plane_count: 3,
            planes: [
                ChromaPlaneDesc { w: one, h: one },
                ChromaPlaneDesc { w: one, h: one },
                ChromaPlaneDesc { w: one, h: one },
            ],
        })
    } else {
        None
    }
}

/// Align `val` upwards to a power-of-two `align` (`vlc_align`).
pub const fn vlc_align(val: u32, align: u32) -> u32 {
    if align <= 1 {
        return val;
    }
    (val.saturating_add(align - 1)) & !(align - 1)
}

/// Converts an opaque NVDEC chroma FourCC into its corresponding software chroma (`NVDECToVlcChroma`).
pub const fn nvdec_to_vlc_chroma(chroma: VlcFourcc) -> Option<VlcFourcc> {
    if chroma.0 == VLC_CODEC_NVDEC_OPAQUE.0 {
        Some(VLC_CODEC_NV12)
    } else if chroma.0 == VLC_CODEC_NVDEC_OPAQUE_10B.0 {
        Some(VLC_CODEC_P010)
    } else if chroma.0 == VLC_CODEC_NVDEC_OPAQUE_16B.0 {
        Some(VLC_CODEC_P016)
    } else if chroma.0 == VLC_CODEC_NVDEC_OPAQUE_444.0 {
        Some(VLC_CODEC_I444)
    } else if chroma.0 == VLC_CODEC_NVDEC_OPAQUE_444_16B.0 {
        Some(VLC_CODEC_I444_16L)
    } else {
        None
    }
}

/// Returns `true` if `fourcc` is one of the opaque GPU-backed NVDEC chromas (`is_nvdec_opaque`).
pub const fn is_nvdec_opaque(fourcc: VlcFourcc) -> bool {
    nvdec_to_vlc_chroma(fourcc).is_some()
}

/// Maps CUVID chroma format + bit depth to a VLC software chroma (`MapSurfaceChroma`).
pub const fn map_surface_chroma(
    chroma: CudaVideoChromaFormat,
    bit_depth: u8,
) -> Option<VlcFourcc> {
    match chroma {
        CudaVideoChromaFormat::Yuv420 => {
            if bit_depth <= 8 {
                Some(VLC_CODEC_NV12)
            } else if bit_depth <= 10 {
                Some(VLC_CODEC_P010)
            } else {
                Some(VLC_CODEC_P016)
            }
        }
        CudaVideoChromaFormat::Yuv444 => {
            if bit_depth <= 8 {
                Some(VLC_CODEC_I444)
            } else {
                Some(VLC_CODEC_I444_16L)
            }
        }
        CudaVideoChromaFormat::Monochrome | CudaVideoChromaFormat::Yuv422 => None,
    }
}

/// Maps CUVID chroma format + bit depth to an opaque NVDEC chroma (`MapSurfaceOpaqueChroma`).
pub const fn map_surface_opaque_chroma(
    chroma: CudaVideoChromaFormat,
    bit_depth: u8,
) -> Option<VlcFourcc> {
    match chroma {
        CudaVideoChromaFormat::Yuv420 => {
            if bit_depth <= 8 {
                Some(VLC_CODEC_NVDEC_OPAQUE)
            } else if bit_depth <= 10 {
                Some(VLC_CODEC_NVDEC_OPAQUE_10B)
            } else {
                Some(VLC_CODEC_NVDEC_OPAQUE_16B)
            }
        }
        CudaVideoChromaFormat::Yuv444 => {
            if bit_depth <= 8 {
                Some(VLC_CODEC_NVDEC_OPAQUE_444)
            } else {
                Some(VLC_CODEC_NVDEC_OPAQUE_444_16B)
            }
        }
        CudaVideoChromaFormat::Monochrome | CudaVideoChromaFormat::Yuv422 => None,
    }
}

/// Maps a VLC chroma FourCC (opaque or software) to a CUVID surface format (`MapSurfaceFmt`).
pub fn map_surface_fmt(vlc_fourcc: VlcFourcc) -> VlcResult<CudaVideoSurfaceFormat> {
    if vlc_fourcc == VLC_CODEC_NVDEC_OPAQUE_10B
        || vlc_fourcc == VLC_CODEC_NVDEC_OPAQUE_16B
        || vlc_fourcc == VLC_CODEC_P010
        || vlc_fourcc == VLC_CODEC_P016
    {
        Ok(CudaVideoSurfaceFormat::P016)
    } else if vlc_fourcc == VLC_CODEC_NVDEC_OPAQUE || vlc_fourcc == VLC_CODEC_NV12 {
        Ok(CudaVideoSurfaceFormat::Nv12)
    } else if vlc_fourcc == VLC_CODEC_NVDEC_OPAQUE_444 || vlc_fourcc == VLC_CODEC_I444 {
        Ok(CudaVideoSurfaceFormat::Yuv444)
    } else if vlc_fourcc == VLC_CODEC_NVDEC_OPAQUE_444_16B || vlc_fourcc == VLC_CODEC_I444_16L {
        Ok(CudaVideoSurfaceFormat::Yuv444_16Bit)
    } else {
        Err(VlcError::Unsupported(format!(
            "unsupported surface FourCC {vlc_fourcc}"
        )))
    }
}

/// Maps a VLC codec FourCC to a CUVID codec enum (`MapCodecID`).
pub fn map_codec_id(vlc_fourcc: VlcFourcc) -> VlcResult<CudaVideoCodec> {
    if vlc_fourcc == VLC_CODEC_H264 {
        Ok(CudaVideoCodec::H264)
    } else if vlc_fourcc == VLC_CODEC_HEVC {
        Ok(CudaVideoCodec::Hevc)
    } else if vlc_fourcc == VLC_CODEC_VC1 || vlc_fourcc == VLC_CODEC_WMV3 {
        Ok(CudaVideoCodec::Vc1)
    } else if vlc_fourcc == VLC_CODEC_MP1V {
        Ok(CudaVideoCodec::Mpeg1)
    } else if vlc_fourcc == VLC_CODEC_MP2V || vlc_fourcc == VLC_CODEC_MPGV {
        Ok(CudaVideoCodec::Mpeg2)
    } else if vlc_fourcc == VLC_CODEC_MP4V {
        Ok(CudaVideoCodec::Mpeg4)
    } else if vlc_fourcc == VLC_CODEC_VP8 {
        Ok(CudaVideoCodec::Vp8)
    } else if vlc_fourcc == VLC_CODEC_VP9 {
        Ok(CudaVideoCodec::Vp9)
    } else {
        Err(VlcError::Unsupported(format!(
            "unsupported codec {vlc_fourcc}"
        )))
    }
}

/// Maps H.264/HEVC `chroma_format_idc` (0..=3) to `CudaVideoChromaFormat` (`MapChomaIDC`).
pub fn map_chroma_idc(chroma_idc: u8) -> VlcResult<CudaVideoChromaFormat> {
    match chroma_idc {
        0 => Ok(CudaVideoChromaFormat::Monochrome),
        1 => Ok(CudaVideoChromaFormat::Yuv420),
        2 => Ok(CudaVideoChromaFormat::Yuv422),
        3 => Ok(CudaVideoChromaFormat::Yuv444),
        _ => Err(VlcError::InvalidArg(format!(
            "invalid chroma_format_idc {chroma_idc}"
        ))),
    }
}

/// Updates VLC `VideoFormat` from a CUVID `CuVideoFormat` (`CUtoFMT`).
pub fn cu_to_fmt(
    fmt: &mut VideoFormat,
    cu_fmt: &CuVideoFormat,
    bpp: u8,
) -> VlcResult<()> {
    let chroma = if is_nvdec_opaque(fmt.chroma) {
        map_surface_opaque_chroma(cu_fmt.chroma_format, bpp)
    } else {
        map_surface_chroma(cu_fmt.chroma_format, bpp)
    }
    .ok_or_else(|| {
        VlcError::Unsupported(format!(
            "unsupported Chroma {:?} + BitDepth {}",
            cu_fmt.chroma_format, bpp
        ))
    })?;

    fmt.chroma = chroma;
    fmt.height = cu_fmt.coded_height;
    fmt.x_offset = cu_fmt.display_area.left;
    fmt.y_offset = cu_fmt.display_area.top;
    fmt.visible_width = cu_fmt
        .display_area
        .right
        .saturating_sub(cu_fmt.display_area.left);
    fmt.visible_height = cu_fmt
        .display_area
        .bottom
        .saturating_sub(cu_fmt.display_area.top);
    fmt.frame_rate = cu_fmt.frame_rate;
    Ok(())
}

/// Per-picture hardware context (`pic_context_nvdec_t` + `pic_pool_context_nvdec_t`).
#[derive(Debug, Clone)]
pub struct NvdecPictureContext {
    pub device_ptr: CuDevicePtr,
    pub buffer_pitch: u32,
    pub buffer_height: u32,
    pub video_context_id: u64,
    pub pool_slot: usize,
    pool: Option<Arc<Mutex<HwPool>>>,
}

impl PartialEq for NvdecPictureContext {
    fn eq(&self, other: &Self) -> bool {
        self.device_ptr == other.device_ptr
            && self.buffer_pitch == other.buffer_pitch
            && self.buffer_height == other.buffer_height
            && self.video_context_id == other.video_context_id
            && self.pool_slot == other.pool_slot
            && match (&self.pool, &other.pool) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

impl Eq for NvdecPictureContext {}

/// Host memory plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_lines: usize,
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub progressive: bool,
    pub nb_fields: i32,
    pub top_field_first: bool,
    pub date: VlcTick,
    pub context: Option<NvdecPictureContext>,
}

impl Picture {
    /// Creates a software-backed picture allocating planes from `ChromaDescription`.
    pub fn new_software(format: &VideoFormat) -> VlcResult<Self> {
        let desc = vlc_fourcc_get_chroma_description(format.chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("no chroma description for {}", format.chroma))
        })?;
        let bpp_bytes = if format.chroma == VLC_CODEC_P010
            || format.chroma == VLC_CODEC_P016
            || format.chroma == VLC_CODEC_I444_16L
        {
            2usize
        } else {
            1usize
        };
        let mut planes = Vec::with_capacity(desc.plane_count);
        for i in 0..desc.plane_count {
            let p = &desc.planes[i];
            let pitch = (format.width as usize)
                * bpp_bytes
                * (p.w.num as usize)
                / (p.w.den.max(1) as usize);
            let lines = (format.height as usize)
                * (p.h.num as usize)
                / (p.h.den.max(1) as usize);
            planes.push(PicturePlane {
                pixels: vec![0u8; pitch.saturating_mul(lines)],
                pitch,
                visible_lines: lines,
            });
        }
        Ok(Self {
            format: format.clone(),
            planes,
            progressive: true,
            nb_fields: 2,
            top_field_first: false,
            date: VLC_TICK_INVALID,
            context: None,
        })
    }

    /// Creates an opaque hardware-backed picture wrapping an `NvdecPictureContext`.
    pub fn new_opaque(format: &VideoFormat, context: NvdecPictureContext) -> Self {
        Self {
            format: format.clone(),
            planes: Vec::new(),
            progressive: true,
            nb_fields: 2,
            top_field_first: false,
            date: VLC_TICK_INVALID,
            context: Some(context),
        }
    }
}

/// Hardware surface pool (`hw_pool_t`) managing `MAX_POOL_SIZE` GPU device pointers.
#[derive(Debug)]
pub struct HwPool {
    format: VideoFormat,
    video_context_id: u64,
    buffers: Vec<CuDevicePtr>,
    in_use: Vec<bool>,
    free_queue: VecDeque<usize>,
    refcount: usize,
}

impl HwPool {
    /// Creates a new hardware pool from pre-allocated CUDA device buffers.
    pub fn create(
        format: VideoFormat,
        video_context_id: u64,
        buffers: Vec<CuDevicePtr>,
    ) -> VlcResult<Self> {
        if buffers.is_empty() {
            return Err(VlcError::InvalidArg(
                "hw_pool requires at least one device buffer".into(),
            ));
        }
        let len = buffers.len();
        let free_queue = (0..len).collect();
        Ok(Self {
            format,
            video_context_id,
            buffers,
            in_use: vec![false; len],
            free_queue,
            refcount: 1,
        })
    }

    pub fn add_ref(&mut self) {
        self.refcount = self.refcount.saturating_add(1);
    }

    /// Decrements reference count; returns owned buffers when reaching zero.
    pub fn release(&mut self) -> Option<Vec<CuDevicePtr>> {
        if self.refcount > 0 {
            self.refcount -= 1;
        }
        if self.refcount == 0 {
            Some(std::mem::take(&mut self.buffers))
        } else {
            None
        }
    }

    /// Acquires an available picture slot (`hw_pool_Wait` non-blocking pure-Rust form).
    pub fn wait_picture(&mut self) -> Option<Picture> {
        let slot = self.free_queue.pop_front()?;
        self.in_use[slot] = true;
        self.add_ref();
        let ctx = NvdecPictureContext {
            device_ptr: self.buffers[slot],
            buffer_pitch: 0,
            buffer_height: 0,
            video_context_id: self.video_context_id,
            pool_slot: slot,
            pool: None,
        };
        Some(Picture::new_opaque(&self.format, ctx))
    }

    /// Clones a picture context, incrementing the pool reference count (`nvdec_picture_CtxClone`).
    pub fn clone_context(&mut self, src: &NvdecPictureContext) -> NvdecPictureContext {
        self.add_ref();
        src.clone()
    }

    /// Returns a surface slot to the pool when a picture context is destroyed (`nvdec_picture_CtxDestroy`).
    pub fn destroy_context(&mut self, ctx: &NvdecPictureContext) -> Option<Vec<CuDevicePtr>> {
        if ctx.pool_slot < self.in_use.len() && self.in_use[ctx.pool_slot] {
            self.in_use[ctx.pool_slot] = false;
            self.free_queue.push_back(ctx.pool_slot);
        }
        self.release()
    }

    pub fn available_slots(&self) -> usize {
        self.free_queue.len()
    }

    pub fn total_slots(&self) -> usize {
        self.buffers.len()
    }
}

/// Closed-caption descriptor (`decoder_cc_desc_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DecoderCcDesc {
    pub i_608_channels: u8,
    pub i_708_channels: u64,
    pub i_reorder_depth: i32,
}

/// Extracted CEA-608/708 closed-caption buffer (`cc_data_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CcData {
    pub reorder: bool,
    pub data: Vec<u8>,
    pub i_608_channels: u8,
    pub i_708_channels: u64,
}

impl CcData {
    pub fn init() -> Self {
        Self::default()
    }

    pub fn flush(&mut self) {
        self.data.clear();
        self.reorder = false;
    }

    /// Extracts GA94 / ITU-T T.35 closed caption triplets into `cc_data_t` (`cc_Extract`).
    pub fn extract_ga94(&mut self, payload: &[u8]) {
        // ITU-T T.35 GA94 header:
        // country(0xB5), provider(0x00, 0x31), user_id("GA94"), user_data_type_code(0x03)
        if payload.len() < 10 {
            return;
        }
        if payload[0] != 0xB5
            || payload[1] != 0x00
            || payload[2] != 0x31
            || &payload[3..7] != b"GA94"
            || payload[7] != 0x03
        {
            return;
        }
        let cc_count = (payload[8] & 0x1F) as usize;
        let triplets = &payload[10..];
        let needed = cc_count.saturating_mul(3);
        if triplets.len() < needed || cc_count == 0 {
            return;
        }
        for chunk in triplets[..needed].chunks_exact(3) {
            let cc_valid = (chunk[0] & 0x04) != 0;
            let cc_type = chunk[0] & 0x03;
            if cc_valid {
                if cc_type <= 1 {
                    self.i_608_channels |= 1 << cc_type;
                } else {
                    self.i_708_channels |= 1;
                }
            }
            self.data.extend_from_slice(chunk);
        }
        self.reorder = true;
    }
}

/// Iterates over Annex-B NAL units (`hxxx_annexb_iterate_next`).
pub fn annexb_iterate_nal_units(data: &[u8]) -> Vec<&[u8]> {
    let mut nals = Vec::new();
    let mut i = 0usize;
    let mut current_start: Option<usize> = None;

    while i < data.len() {
        let sc_len = if i + 3 <= data.len() && data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            Some(3)
        } else if i + 4 <= data.len()
            && data[i] == 0
            && data[i + 1] == 0
            && data[i + 2] == 0
            && data[i + 3] == 1
        {
            Some(4)
        } else {
            None
        };

        if let Some(len) = sc_len {
            if let Some(start) = current_start {
                if start < i {
                    nals.push(&data[start..i]);
                }
            }
            i += len;
            current_start = Some(i);
        } else {
            i += 1;
        }
    }

    if let Some(start) = current_start {
        if start < data.len() {
            nals.push(&data[start..]);
        }
    }

    nals
}

/// Parses H.264/HEVC SEI NAL unit and invokes `CaptionsSEICallback` logic (`HxxxParseSEI`).
pub fn parse_sei_captions(nal: &[u8], header_size: usize, cc: &mut CcData) {
    if nal.len() <= header_size {
        return;
    }
    // Remove emulation prevention bytes (`0x00 0x00 0x03` -> `0x00 0x00`).
    let raw = &nal[header_size..];
    let mut rbsp = Vec::with_capacity(raw.len());
    let mut zeros = 0u8;
    for &b in raw {
        if zeros == 2 && b == 0x03 {
            zeros = 0;
            continue;
        }
        rbsp.push(b);
        zeros = if b == 0 { zeros.saturating_add(1) } else { 0 };
    }

    let mut pos = 0usize;
    while pos < rbsp.len() {
        // RBSP trailing stop bit `0x80`
        if rbsp[pos] == 0x80 && pos + 1 == rbsp.len() {
            break;
        }
        let mut sei_type: u32 = 0;
        while pos < rbsp.len() && rbsp[pos] == 0xFF {
            sei_type = sei_type.saturating_add(255);
            pos += 1;
        }
        if pos >= rbsp.len() {
            break;
        }
        sei_type = sei_type.saturating_add(rbsp[pos] as u32);
        pos += 1;

        let mut sei_size: usize = 0;
        while pos < rbsp.len() && rbsp[pos] == 0xFF {
            sei_size = sei_size.saturating_add(255);
            pos += 1;
        }
        if pos >= rbsp.len() {
            break;
        }
        sei_size = sei_size.saturating_add(rbsp[pos] as usize);
        pos += 1;

        if pos + sei_size > rbsp.len() {
            break;
        }
        let payload = &rbsp[pos..pos + sei_size];
        if sei_type == HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35 {
            cc.extract_ga94(payload);
        }
        pos += sei_size;
    }
}

/// Pure-Rust helper replacing `struct hxxx_helper` for H.264/HEVC extradata and block conversion.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HxxxHelper {
    pub codec: VlcFourcc,
    pub input_nal_length_size: usize,
    pub annexb_extradata: Vec<u8>,
    pub chroma_idc: u8,
    pub depth_luma: u8,
    pub depth_chroma: u8,
    pub x_offset: u32,
    pub y_offset: u32,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: Option<VlcRational>,
    pub colorimetry: Option<VideoColorimetry>,
}

impl HxxxHelper {
    pub fn new(codec: VlcFourcc) -> Self {
        Self {
            codec,
            input_nal_length_size: 0,
            annexb_extradata: Vec::new(),
            chroma_idc: 1,
            depth_luma: 8,
            depth_chroma: 8,
            x_offset: 0,
            y_offset: 0,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar: None,
            colorimetry: None,
        }
    }

    /// Parses avcC/hvcC or Annex-B extradata (`hxxx_helper_set_extra`).
    pub fn set_extra(&mut self, extra: &[u8]) -> VlcResult<()> {
        if extra.is_empty() {
            return Err(VlcError::InvalidArg("empty H264/HEVC extradata".into()));
        }
        // Annex-B extradata
        if (extra.len() >= 3 && extra[0..3] == [0, 0, 1])
            || (extra.len() >= 4 && extra[0..4] == [0, 0, 0, 1])
        {
            self.input_nal_length_size = 0;
            self.annexb_extradata = extra.to_vec();
            return Ok(());
        }

        if self.codec == VLC_CODEC_H264 {
            return self.parse_avcc(extra);
        }
        if self.codec == VLC_CODEC_HEVC {
            return self.parse_hvcc(extra);
        }
        Err(VlcError::Unsupported(format!(
            "unsupported hxxx codec {}",
            self.codec
        )))
    }

    fn parse_avcc(&mut self, extra: &[u8]) -> VlcResult<()> {
        // AVCDecoderConfigurationRecord requires at least 7 bytes
        if extra.len() < 7 || extra[0] != 1 {
            return Err(VlcError::InvalidArg("invalid avcC extradata".into()));
        }
        self.input_nal_length_size = ((extra[4] & 0x03) as usize) + 1;
        let mut out = Vec::new();
        let mut pos = 5usize;

        let num_sps = (extra[pos] & 0x1F) as usize;
        pos += 1;
        for _ in 0..num_sps {
            if pos + 2 > extra.len() {
                return Err(VlcError::InvalidArg("truncated avcC SPS".into()));
            }
            let len = u16::from_be_bytes([extra[pos], extra[pos + 1]]) as usize;
            pos += 2;
            if pos + len > extra.len() {
                return Err(VlcError::InvalidArg("truncated avcC SPS payload".into()));
            }
            out.extend_from_slice(&[0, 0, 0, 1]);
            out.extend_from_slice(&extra[pos..pos + len]);
            pos += len;
        }

        if pos >= extra.len() {
            return Err(VlcError::InvalidArg("missing avcC PPS count".into()));
        }
        let num_pps = extra[pos] as usize;
        pos += 1;
        for _ in 0..num_pps {
            if pos + 2 > extra.len() {
                return Err(VlcError::InvalidArg("truncated avcC PPS".into()));
            }
            let len = u16::from_be_bytes([extra[pos], extra[pos + 1]]) as usize;
            pos += 2;
            if pos + len > extra.len() {
                return Err(VlcError::InvalidArg("truncated avcC PPS payload".into()));
            }
            out.extend_from_slice(&[0, 0, 0, 1]);
            out.extend_from_slice(&extra[pos..pos + len]);
            pos += len;
        }

        self.annexb_extradata = out;
        Ok(())
    }

    fn parse_hvcc(&mut self, extra: &[u8]) -> VlcResult<()> {
        // HEVCDecoderConfigurationRecord requires at least 23 bytes
        if extra.len() < 23 || extra[0] != 1 {
            return Err(VlcError::InvalidArg("invalid hvcC extradata".into()));
        }
        self.chroma_idc = extra[16] & 0x03;
        self.depth_luma = (extra[17] & 0x07).saturating_add(8);
        self.depth_chroma = (extra[18] & 0x07).saturating_add(8);
        self.input_nal_length_size = ((extra[21] & 0x03) as usize) + 1;

        let num_arrays = extra[22] as usize;
        let mut pos = 23usize;
        let mut out = Vec::new();
        for _ in 0..num_arrays {
            if pos + 3 > extra.len() {
                return Err(VlcError::InvalidArg("truncated hvcC array".into()));
            }
            let num_nalus = u16::from_be_bytes([extra[pos + 1], extra[pos + 2]]) as usize;
            pos += 3;
            for _ in 0..num_nalus {
                if pos + 2 > extra.len() {
                    return Err(VlcError::InvalidArg("truncated hvcC NALU".into()));
                }
                let len = u16::from_be_bytes([extra[pos], extra[pos + 1]]) as usize;
                pos += 2;
                if pos + len > extra.len() {
                    return Err(VlcError::InvalidArg("truncated hvcC NALU payload".into()));
                }
                out.extend_from_slice(&[0, 0, 0, 1]);
                out.extend_from_slice(&extra[pos..pos + len]);
                pos += len;
            }
        }
        self.annexb_extradata = out;
        Ok(())
    }

    pub fn get_extradata_block(&self) -> Option<VlcFrame> {
        if self.annexb_extradata.is_empty() {
            None
        } else {
            Some(VlcFrame::new(self.annexb_extradata.clone()))
        }
    }

    /// Converts a length-prefixed xvcC packet into Annex-B (`hxxx_helper_process_block`).
    pub fn process_block(&self, mut block: VlcFrame) -> Option<VlcFrame> {
        if self.input_nal_length_size == 0 {
            return Some(block);
        }
        let nalsize = self.input_nal_length_size;
        let mut pos = 0usize;
        let mut out = Vec::with_capacity(block.data.len() + 16);

        while pos + nalsize <= block.data.len() {
            let mut len = 0usize;
            for &b in &block.data[pos..pos + nalsize] {
                len = (len << 8) | (b as usize);
            }
            pos += nalsize;
            if len == 0 || pos + len > block.data.len() {
                break;
            }
            out.extend_from_slice(&[0, 0, 0, 1]);
            out.extend_from_slice(&block.data[pos..pos + len]);
            pos += len;
        }
        if out.is_empty() {
            return None;
        }
        block.data = out;
        Some(block)
    }

    pub fn get_chroma_chroma(&self) -> VlcResult<(u8, u8, u8)> {
        Ok((self.chroma_idc, self.depth_luma, self.depth_chroma))
    }

    pub fn get_current_picture_size(&self) -> VlcResult<(u32, u32, u32, u32, u32, u32)> {
        if self.width == 0 || self.height == 0 {
            return Err(VlcError::Generic("unknown H.264/HEVC picture dimensions".into()));
        }
        Ok((
            self.x_offset,
            self.y_offset,
            self.width,
            self.height,
            self.visible_width,
            self.visible_height,
        ))
    }

    pub fn get_current_sar(&self) -> VlcResult<VlcRational> {
        self.sar
            .ok_or_else(|| VlcError::Generic("no SAR in H.264/HEVC SPS".into()))
    }

    pub fn get_colorimetry(&self) -> VlcResult<VideoColorimetry> {
        self.colorimetry
            .ok_or_else(|| VlcError::Generic("no colorimetry in H.264/HEVC SPS".into()))
    }
}

/// Decoder return code (`DecodeBlock` return value).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DecodeStatus {
    Success,
    Critical,
}

/// Backend abstraction encapsulating CUDA / CUVID and VLC decoder host operations.
///
/// Mirrors the `CudaFunctions`, `CuvidFunctions`, and `decoder_t` callbacks in `nvdec.c`
/// without `unsafe` FFI pointers.
pub trait NvdecBackend {
    fn cu_init(&mut self) -> VlcResult<()>;
    fn cu_ctx_create(&mut self) -> VlcResult<u64>;
    fn cu_ctx_destroy(&mut self, ctx: u64) -> VlcResult<()>;
    fn cu_ctx_push_current(&mut self, ctx: u64) -> VlcResult<()>;
    fn cu_ctx_pop_current(&mut self) -> VlcResult<()>;
    fn cu_device_texture_alignment(&mut self) -> VlcResult<u32>;
    fn cu_mem_alloc(&mut self, byte_size: usize) -> VlcResult<CuDevicePtr>;
    fn cu_mem_free(&mut self, ptr: CuDevicePtr) -> VlcResult<()>;
    fn cu_memcpy_2d_to_device(&mut self, copy: &CudaMemcpy2D) -> VlcResult<()>;
    fn cu_memcpy_2d_to_host(&mut self, copy: &CudaMemcpy2D, dst: &mut [u8]) -> VlcResult<()>;
    fn cu_stream_synchronize(&mut self) -> VlcResult<()>;

    fn cuvid_create_video_parser(&mut self, params: &CuvidParserParams) -> VlcResult<u64>;
    fn cuvid_destroy_video_parser(&mut self, parser: u64) -> VlcResult<()>;
    fn cuvid_parse_video_data(
        &mut self,
        parser: u64,
        pkt: &CuvidSourceDataPacket,
    ) -> VlcResult<()>;
    fn cuvid_get_decoder_caps(&mut self, caps: &mut CuvidDecodeCaps) -> VlcResult<()>;
    fn cuvid_create_decoder(&mut self, info: &CuvidDecodeCreateInfo) -> VlcResult<u64>;
    fn cuvid_destroy_decoder(&mut self, decoder: u64) -> VlcResult<()>;
    fn cuvid_decode_picture(&mut self, decoder: u64, params: &CuvidPicParams) -> VlcResult<()>;
    fn cuvid_map_video_frame(
        &mut self,
        decoder: u64,
        picture_index: i32,
        params: &CuvidProcParams,
    ) -> VlcResult<(CuDevicePtr, u32)>;
    fn cuvid_unmap_video_frame(&mut self, decoder: u64, ptr: CuDevicePtr) -> VlcResult<()>;

    fn update_video_output(
        &mut self,
        fmt_out: &VideoFormat,
        video_context_id: u64,
    ) -> VlcResult<()>;
    fn new_picture(&mut self, fmt_out: &VideoFormat) -> VlcResult<Picture>;
    fn queue_video(&mut self, pic: Picture);
    fn queue_cc(&mut self, cc_block: VlcFrame, desc: DecoderCcDesc);
    fn inherit_deinterlace_var(&self) -> i64;
}

/// CUDA decoder device state (`decoder_device_nvdec_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecoderDeviceNvdec {
    pub cu_ctx: u64,
    pub video_context_id: u64,
}

static CUDA_INIT_ONCE: Once = Once::new();
static CUDA_INIT_RESULT: Mutex<Option<Result<(), String>>> = Mutex::new(None);

/// Opens the NVDEC CUDA decoder device (`DecoderContextOpen`).
pub fn decoder_context_open<B: NvdecBackend>(backend: &mut B) -> VlcResult<DecoderDeviceNvdec> {
    CUDA_INIT_ONCE.call_once(|| {
        let res = backend.cu_init().map_err(|e| e.to_string());
        if let Ok(mut guard) = CUDA_INIT_RESULT.lock() {
            *guard = Some(res);
        }
    });

    if let Ok(guard) = CUDA_INIT_RESULT.lock() {
        if let Some(Err(msg)) = guard.as_ref() {
            return Err(VlcError::Generic(format!("cuInit failed: {msg}")));
        }
    }

    let cu_ctx = backend.cu_ctx_create()?;
    Ok(DecoderDeviceNvdec {
        cu_ctx,
        video_context_id: cu_ctx,
    })
}

/// Closes the NVDEC CUDA decoder device (`DecoderContextClose`).
pub fn decoder_context_close<B: NvdecBackend>(
    backend: &mut B,
    device: &mut DecoderDeviceNvdec,
) -> VlcResult<()> {
    if device.cu_ctx != 0 {
        backend.cu_ctx_destroy(device.cu_ctx)?;
        device.cu_ctx = 0;
    }
    Ok(())
}

/// Block processing mode selected during `OpenDecoder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum BlockProcessor {
    None,
    Hxxx,
    Vc1,
}

/// Internal NVDEC decoder state (`struct nvdec_ctx`).
#[derive(Debug)]
pub struct NvdecContext {
    pub devsys: DecoderDeviceNvdec,
    pub selected_decoder: CuvidDecodeCaps,
    pub cu_decoder: Option<u64>,
    pub cu_parser: Option<u64>,
    pub hh: Option<HxxxHelper>,
    pub vc1_header_offset: usize,
    pub b_is_hxxx: bool,
    pub b_xps_pushed: bool,
    block_processor: BlockProcessor,
    pub deint_mode: CudaVideoDeinterlaceMode,
    pub b_nvparser_success: bool,
    pub decoder_height: u32,
    pub output_pitch: u32,
    pub chroma_desc: Option<ChromaDescription>,
    pub out_pool: Option<Arc<Mutex<HwPool>>>,
    pub vctx_out: u64,
    pub cc: CcData,
    pub fmt_in: DecoderInputFormat,
    pub fmt_out: VideoFormat,
}

impl NvdecContext {
    /// Probes hardware decoder capabilities (`ProbeDecoder`).
    pub fn probe_decoder<B: NvdecBackend>(
        &mut self,
        backend: &mut B,
        bit_depth: u8,
        chroma: CudaVideoChromaFormat,
    ) -> VlcResult<()> {
        backend.cu_ctx_push_current(self.devsys.cu_ctx)?;
        let res = (|| {
            let mut caps = CuvidDecodeCaps {
                codec_type: map_codec_id(self.fmt_in.codec)?,
                chroma_format: chroma,
                bit_depth_minus8: bit_depth.saturating_sub(8),
                ..CuvidDecodeCaps::default()
            };
            backend.cuvid_get_decoder_caps(&mut caps)?;
            self.selected_decoder = caps.clone();
            if !caps.is_supported {
                return Err(VlcError::Unsupported(format!(
                    "Codec {:?} Chroma {:?} not supported",
                    caps.codec_type, caps.chroma_format
                )));
            }
            Ok(())
        })();
        let _ = backend.cu_ctx_pop_current();
        res
    }

    /// Opens and validates an NVDEC decoder instance (`OpenDecoder`).
    pub fn open<B: NvdecBackend>(
        backend: &mut B,
        devsys: DecoderDeviceNvdec,
        fmt_in: DecoderInputFormat,
        hh_override: Option<HxxxHelper>,
    ) -> VlcResult<Self> {
        // Early codec support validation
        let _ = map_codec_id(fmt_in.codec)?;

        let mut b_is_hxxx = false;
        let mut hh = None;
        let mut vc1_header_offset = 0usize;
        let mut block_processor = BlockProcessor::None;

        if fmt_in.codec == VLC_CODEC_H264 || fmt_in.codec == VLC_CODEC_HEVC {
            b_is_hxxx = true;
            let mut helper = hh_override.unwrap_or_else(|| HxxxHelper::new(fmt_in.codec));
            if helper.annexb_extradata.is_empty() {
                helper.set_extra(&fmt_in.extra)?;
            }
            hh = Some(helper);
            block_processor = BlockProcessor::Hxxx;
        } else if fmt_in.codec == VLC_CODEC_VC1 || fmt_in.codec == VLC_CODEC_WMV3 {
            let mut found = false;
            if fmt_in.extra.len() > 4 {
                let limit = fmt_in.extra.len() - 4;
                while vc1_header_offset < limit {
                    if fmt_in.extra[vc1_header_offset..vc1_header_offset + 4] == VC1_SEQ_START_CODE
                    {
                        found = true;
                        break;
                    }
                    vc1_header_offset += 1;
                }
            }
            if !found {
                return Err(VlcError::InvalidArg("missing/invalid VC1/WMV3 extradata".into()));
            }
            block_processor = BlockProcessor::Vc1;
        } else if fmt_in.codec == VLC_CODEC_VP8 {
            if fmt_in.has_vpx_alpha {
                return Err(VlcError::Unsupported("VP8 with alpha extradata not supported".into()));
            }
        } else if fmt_in.codec == VLC_CODEC_VP9 {
            if fmt_in.profile != 0 && fmt_in.profile != 2 {
                return Err(VlcError::Unsupported(format!(
                    "Unsupported VP9 profile {}",
                    fmt_in.profile
                )));
            }
            if fmt_in.has_vpx_alpha {
                return Err(VlcError::Unsupported("VP9 with alpha extradata not supported".into()));
            }
        }

        let vctx_out = devsys.video_context_id;
        let parser_params = CuvidParserParams {
            codec_type: map_codec_id(fmt_in.codec)?,
            clock_rate: CLOCK_FREQ,
            max_display_delay: NVDEC_DISPLAY_SURFACES,
            max_num_decode_surfaces: 1,
        };
        let cu_parser = backend.cuvid_create_video_parser(&parser_params)?;

        let mut fmt_out = fmt_in.video.clone();
        let meta_res: VlcResult<(u8, CudaVideoChromaFormat, u32, u32)> = (|| {
            if b_is_hxxx {
                let helper = hh.as_ref().ok_or_else(|| {
                    VlcError::Generic("missing HxxxHelper".into())
                })?;
                let (chroma_idc, dl, _dc) = helper.get_chroma_chroma()?;
                let cuda_chroma = map_chroma_idc(chroma_idc)?;
                let (ox, oy, w, h, vw, vh) = helper.get_current_picture_size()?;

                if fmt_in.video.colorimetry.primaries == VideoColorPrimaries::Undef {
                    if let Ok(color) = helper.get_colorimetry() {
                        fmt_out.colorimetry = color;
                    }
                }

                fmt_out.width = vlc_align(w, OUTPUT_WIDTH_ALIGN);
                fmt_out.height = h;
                fmt_out.x_offset = ox;
                fmt_out.y_offset = oy;
                if fmt_in.video.visible_width == 0 || fmt_in.video.visible_height == 0 {
                    fmt_out.visible_width = vw;
                    fmt_out.visible_height = vh;
                }
                let (sn, sd) = match helper.get_current_sar() {
                    Ok(r) => (r.num, r.den),
                    Err(_) => (0, 0),
                };
                Ok((dl, cuda_chroma, sn, sd))
            } else {
                fmt_out.width = vlc_align(fmt_in.video.width, OUTPUT_WIDTH_ALIGN);
                fmt_out.height = fmt_in.video.height;
                let depth = if fmt_in.codec == VLC_CODEC_VP9 {
                    match fmt_in.profile {
                        0 => 8,
                        2 => 10,
                        _ => {
                            return Err(VlcError::Unsupported(
                                "VP9 with unknown profile not supported".into(),
                            ));
                        }
                    }
                } else {
                    8
                };
                Ok((depth, CudaVideoChromaFormat::Yuv420, 0, 0))
            }
        })();

        let (depth_luma, cuda_chroma, mut sar_num, mut sar_den) = match meta_res {
            Ok(vals) => vals,
            Err(err) => {
                let _ = backend.cuvid_destroy_video_parser(cu_parser);
                return Err(err);
            }
        };

        if fmt_in.video.sar.den != 0 {
            sar_num = fmt_in.video.sar.num;
            sar_den = fmt_in.video.sar.den;
        }
        if sar_den == 0 {
            sar_num = 1;
            sar_den = 1;
        }
        fmt_out.sar = VlcRational::new(sar_num, sar_den);
        fmt_out.frame_rate = fmt_in.video.frame_rate;

        let deint_mode = CudaVideoDeinterlaceMode::from_vlc_var(backend.inherit_deinterlace_var());

        let mut ctx = Self {
            devsys,
            selected_decoder: CuvidDecodeCaps::default(),
            cu_decoder: None,
            cu_parser: Some(cu_parser),
            hh,
            vc1_header_offset,
            b_is_hxxx,
            b_xps_pushed: false,
            block_processor,
            deint_mode,
            b_nvparser_success: true,
            decoder_height: 0,
            output_pitch: 0,
            chroma_desc: None,
            out_pool: None,
            vctx_out,
            cc: CcData::init(),
            fmt_in,
            fmt_out,
        };

        if let Err(err) = ctx.probe_decoder(backend, depth_luma, cuda_chroma) {
            ctx.close(backend);
            return Err(err);
        }

        if ctx.fmt_out.width < ctx.selected_decoder.min_width
            || ctx.fmt_out.height < ctx.selected_decoder.min_height
        {
            let err = VlcError::Unsupported(format!(
                "dimensions too small: needed {}x{}, got {}x{}",
                ctx.selected_decoder.min_width,
                ctx.selected_decoder.min_height,
                ctx.fmt_out.width,
                ctx.fmt_out.height
            ));
            ctx.close(backend);
            return Err(err);
        }

        if ctx.fmt_out.width > ctx.selected_decoder.max_width
            || ctx.fmt_out.height > ctx.selected_decoder.max_height
        {
            let err = VlcError::Unsupported(format!(
                "dimensions too big: max {}x{}, got {}x{}",
                ctx.selected_decoder.max_width,
                ctx.selected_decoder.max_height,
                ctx.fmt_out.width,
                ctx.fmt_out.height
            ));
            ctx.close(backend);
            return Err(err);
        }

        let mut output_chromas = Vec::with_capacity(2);
        if let Some(c) = map_surface_opaque_chroma(cuda_chroma, depth_luma) {
            output_chromas.push(c);
        }
        if let Some(c) = map_surface_chroma(cuda_chroma, depth_luma) {
            output_chromas.push(c);
        }

        let mut chosen = false;
        for chroma in output_chromas {
            ctx.fmt_out.chroma = chroma;
            if backend.update_video_output(&ctx.fmt_out, ctx.vctx_out).is_ok() {
                chosen = true;
                break;
            }
        }
        if !chosen {
            ctx.close(backend);
            return Err(VlcError::Generic("failed to negotiate output chroma".into()));
        }

        Ok(ctx)
    }

    /// Releases CUDA decoder, parser, and hardware surface pool (`CloseDecoder`).
    pub fn close<B: NvdecBackend>(&mut self, backend: &mut B) {
        let _ = backend.cu_ctx_push_current(self.devsys.cu_ctx);
        let _ = backend.cu_ctx_pop_current();

        if let Some(dec) = self.cu_decoder.take() {
            let _ = backend.cuvid_destroy_decoder(dec);
        }
        if let Some(parser) = self.cu_parser.take() {
            let _ = backend.cuvid_destroy_video_parser(parser);
        }
        if let Some(pool_arc) = self.out_pool.take() {
            if let Ok(mut pool) = pool_arc.lock() {
                if let Some(buffers) = pool.release() {
                    for ptr in buffers {
                        let _ = backend.cu_mem_free(ptr);
                    }
                }
            }
        }
    }

    /// Callback invoked by CUVID parser on sequence header change (`HandleVideoSequence`).
    ///
    /// Returns the number of allocated decode surfaces on success, or `0` on error.
    pub fn handle_video_sequence<B: NvdecBackend>(
        &mut self,
        backend: &mut B,
        format: &CuVideoFormat,
    ) -> usize {
        if is_nvdec_opaque(self.fmt_out.chroma) {
            if let Some(pool_arc) = self.out_pool.take() {
                if let Ok(mut pool) = pool_arc.lock() {
                    if let Some(buffers) = pool.release() {
                        for ptr in buffers {
                            let _ = backend.cu_mem_free(ptr);
                        }
                    }
                }
            }
        }

        let bpp = format.bit_depth_luma_minus8.saturating_add(8);
        if cu_to_fmt(&mut self.fmt_out, format, bpp).is_err() {
            self.b_nvparser_success = false;
            return 0;
        }

        if backend.cu_ctx_push_current(self.devsys.cu_ctx).is_err() {
            self.b_nvparser_success = false;
            return 0;
        }

        if let Some(dec) = self.cu_decoder.take() {
            let _ = backend.cuvid_destroy_decoder(dec);
        }

        let nb_surface: usize = if self.fmt_in.codec == VLC_CODEC_H264
            || self.fmt_in.codec == VLC_CODEC_HEVC
            || self.fmt_in.codec == VLC_CODEC_VC1
            || self.fmt_in.codec == VLC_CODEC_WMV3
        {
            MAX_HXXX_SURFACES
        } else if self.fmt_in.codec == VLC_CODEC_MP1V
            || self.fmt_in.codec == VLC_CODEC_MP2V
            || self.fmt_in.codec == VLC_CODEC_MPGV
            || self.fmt_in.codec == VLC_CODEC_MP4V
            || self.fmt_in.codec == VLC_CODEC_VP8
        {
            3
        } else if self.fmt_in.codec == VLC_CODEC_VP9 {
            10
        } else {
            let _ = backend.cu_ctx_pop_current();
            self.b_nvparser_success = false;
            return 0;
        };

        let Ok(output_format) = map_surface_fmt(self.fmt_out.chroma) else {
            let _ = backend.cu_ctx_pop_current();
            self.b_nvparser_success = false;
            return 0;
        };

        let dparams = CuvidDecodeCreateInfo {
            width: format.coded_width,
            height: format.coded_height,
            target_width: self.fmt_out.width,
            target_height: self.fmt_out.height,
            bit_depth_minus8: format.bit_depth_luma_minus8,
            output_format,
            codec_type: format.codec,
            chroma_format: format.chroma_format,
            num_decode_surfaces: nb_surface.max(format.min_num_decode_surfaces as usize),
            num_output_surfaces: 1,
            deinterlace_mode: self.deint_mode,
        };

        match backend.cuvid_create_decoder(&dparams) {
            Ok(dec) => self.cu_decoder = Some(dec),
            Err(_) => {
                let _ = backend.cu_ctx_pop_current();
                self.b_nvparser_success = false;
                return 0;
            }
        }

        if is_nvdec_opaque(self.fmt_out.chroma) {
            let Ok(tex_alignment) = backend.cu_device_texture_alignment() else {
                let _ = backend.cu_ctx_pop_current();
                self.b_nvparser_success = false;
                return 0;
            };
            if tex_alignment == 0 {
                let _ = backend.cu_ctx_pop_current();
                self.b_nvparser_success = false;
                return 0;
            }

            let bytes_per_sample: u32 = if bpp > 8 { 2 } else { 1 };
            let raw_pitch = self.fmt_out.width.saturating_mul(bytes_per_sample);
            self.output_pitch =
                ((raw_pitch + tex_alignment - 1) / tex_alignment).saturating_mul(tex_alignment);

            let Some(sw_chroma) = nvdec_to_vlc_chroma(self.fmt_out.chroma) else {
                let _ = backend.cu_ctx_pop_current();
                self.b_nvparser_success = false;
                return 0;
            };
            let Some(desc) = vlc_fourcc_get_chroma_description(sw_chroma) else {
                let _ = backend.cu_ctx_pop_current();
                self.b_nvparser_success = false;
                return 0;
            };
            self.chroma_desc = Some(desc);

            let mut total_height = self.fmt_out.height as usize;
            for i in 1..desc.plane_count {
                total_height += (self.fmt_out.height as usize) * (desc.planes[i].h.num as usize)
                    / (desc.planes[i].h.den.max(1) as usize);
            }

            let byte_size = (self.output_pitch as usize).saturating_mul(total_height);
            let mut allocated = Vec::with_capacity(MAX_POOL_SIZE);
            for _ in 0..MAX_POOL_SIZE {
                match backend.cu_mem_alloc(byte_size) {
                    Ok(ptr) if !ptr.is_null() => allocated.push(ptr),
                    _ => {
                        for ptr in allocated.drain(..) {
                            let _ = backend.cu_mem_free(ptr);
                        }
                        break;
                    }
                }
            }

            if allocated.len() != MAX_POOL_SIZE {
                let _ = backend.cu_ctx_pop_current();
                self.b_nvparser_success = false;
                return 0;
            }

            match HwPool::create(self.fmt_out.clone(), self.vctx_out, allocated) {
                Ok(pool) => self.out_pool = Some(Arc::new(Mutex::new(pool))),
                Err(_) => {
                    let _ = backend.cu_ctx_pop_current();
                    self.b_nvparser_success = false;
                    return 0;
                }
            }
        } else {
            self.chroma_desc = None;
        }

        self.decoder_height = format.coded_height;
        let _ = backend.cu_ctx_pop_current();

        if backend
            .update_video_output(&self.fmt_out, self.vctx_out)
            .is_ok()
        {
            nb_surface
        } else {
            0
        }
    }

    /// Callback invoked by CUVID parser to decode a single picture (`HandlePictureDecode`).
    pub fn handle_picture_decode<B: NvdecBackend>(
        &mut self,
        backend: &mut B,
        pic_params: &CuvidPicParams,
    ) -> bool {
        let Some(dec) = self.cu_decoder else {
            return false;
        };
        if backend.cu_ctx_push_current(self.devsys.cu_ctx).is_err() {
            return false;
        }
        let res = backend.cuvid_decode_picture(dec, pic_params);
        let _ = backend.cu_ctx_pop_current();
        res.is_ok()
    }

    /// Callback invoked by CUVID parser when a decoded picture is ready for display (`HandlePictureDisplay`).
    pub fn handle_picture_display<B: NvdecBackend>(
        &mut self,
        backend: &mut B,
        dispinfo: &CuvidParserDispInfo,
    ) -> bool {
        let Some(dec) = self.cu_decoder else {
            return false;
        };
        let params = CuvidProcParams {
            progressive_frame: if self.deint_mode == CudaVideoDeinterlaceMode::Weave {
                true
            } else {
                dispinfo.progressive_frame
            },
            top_field_first: dispinfo.top_field_first,
            second_field: dispinfo.repeat_first_field + 1,
            unpaired_field: dispinfo.repeat_first_field < 0,
        };

        let mut pic = if is_nvdec_opaque(self.fmt_out.chroma) {
            let Some(pool_arc) = self.out_pool.as_ref() else {
                return false;
            };
            let Ok(mut pool) = pool_arc.lock() else {
                return false;
            };
            let Some(mut p) = pool.wait_picture() else {
                return false;
            };
            if let Some(ctx) = p.context.as_mut() {
                ctx.pool = Some(Arc::clone(pool_arc));
            }
            p
        } else {
            let Ok(p) = backend.new_picture(&self.fmt_out) else {
                return false;
            };
            p
        };

        if backend.cu_ctx_push_current(self.devsys.cu_ctx).is_err() {
            self.release_picture(&mut pic, backend);
            return false;
        }

        let Ok((frame_dev_ptr, pitch)) =
            backend.cuvid_map_video_frame(dec, dispinfo.picture_index, &params)
        else {
            let _ = backend.cu_ctx_pop_current();
            self.release_picture(&mut pic, backend);
            return false;
        };

        let copy_ok = if is_nvdec_opaque(self.fmt_out.chroma) {
            self.copy_opaque_planes(backend, &mut pic, frame_dev_ptr, pitch)
        } else {
            self.copy_host_planes(backend, &mut pic, frame_dev_ptr, pitch)
        };

        if !copy_ok
            || backend.cu_stream_synchronize().is_err()
            || backend.cuvid_unmap_video_frame(dec, frame_dev_ptr).is_err()
        {
            let _ = backend.cu_stream_synchronize();
            let _ = backend.cuvid_unmap_video_frame(dec, frame_dev_ptr);
            let _ = backend.cu_ctx_pop_current();
            self.release_picture(&mut pic, backend);
            return false;
        }

        let _ = backend.cu_ctx_pop_current();

        if self.deint_mode == CudaVideoDeinterlaceMode::Weave {
            pic.progressive = dispinfo.progressive_frame;
            pic.nb_fields = 2 + dispinfo.repeat_first_field;
        } else {
            pic.progressive = true;
        }
        pic.top_field_first = dispinfo.top_field_first;
        pic.date = dispinfo.timestamp;

        backend.queue_video(pic);
        true
    }

    fn copy_opaque_planes<B: NvdecBackend>(
        &self,
        backend: &mut B,
        pic: &mut Picture,
        frame_dev_ptr: CuDevicePtr,
        pitch: u32,
    ) -> bool {
        let Some(desc) = self.chroma_desc else {
            return false;
        };
        let Some(picctx) = pic.context.as_mut() else {
            return false;
        };
        picctx.buffer_pitch = self.output_pitch;
        picctx.buffer_height = self.decoder_height;

        let mut src_y = 0usize;
        let mut dst_y = 0usize;
        let vis_h = self.fmt_out.y_offset.saturating_add(self.fmt_out.visible_height);
        let base_h = picctx.buffer_height.min(vis_h) as usize;

        for i_plane in 0..desc.plane_count {
            let h = base_h * (desc.planes[i_plane].h.num as usize)
                / (desc.planes[i_plane].h.den.max(1) as usize);
            let copy = CudaMemcpy2D {
                src_memory_type: CuMemoryType::Device,
                src_device: frame_dev_ptr,
                src_y,
                src_pitch: pitch as usize,
                dst_memory_type: CuMemoryType::Device,
                dst_device: picctx.device_ptr,
                dst_plane_index: Some(i_plane),
                dst_pitch: picctx.buffer_pitch as usize,
                dst_y,
                width_in_bytes: pitch as usize,
                height: h,
            };
            if backend.cu_memcpy_2d_to_device(&copy).is_err() {
                return false;
            }
            src_y += picctx.buffer_height as usize;
            dst_y += self.decoder_height as usize;
        }
        true
    }

    fn copy_host_planes<B: NvdecBackend>(
        &self,
        backend: &mut B,
        pic: &mut Picture,
        frame_dev_ptr: CuDevicePtr,
        pitch: u32,
    ) -> bool {
        let mut src_y = 0usize;
        for (idx, plane) in pic.planes.iter_mut().enumerate() {
            let copy = CudaMemcpy2D {
                src_memory_type: CuMemoryType::Device,
                src_device: frame_dev_ptr,
                src_y,
                src_pitch: pitch as usize,
                dst_memory_type: CuMemoryType::Host,
                dst_device: CuDevicePtr::NULL,
                dst_plane_index: Some(idx),
                dst_pitch: plane.pitch,
                dst_y: 0,
                width_in_bytes: (pitch as usize).min(plane.pitch),
                height: plane.visible_lines,
            };
            if backend
                .cu_memcpy_2d_to_host(&copy, &mut plane.pixels)
                .is_err()
            {
                return false;
            }
            src_y += self.decoder_height as usize;
        }
        true
    }

    fn release_picture<B: NvdecBackend>(&self, pic: &mut Picture, backend: &mut B) {
        if let Some(ctx) = pic.context.take() {
            let pool_arc = ctx.pool.as_ref().or(self.out_pool.as_ref());
            if let Some(pool_arc) = pool_arc {
                if let Ok(mut pool) = pool_arc.lock() {
                    if let Some(buffers) = pool.destroy_context(&ctx) {
                        for ptr in buffers {
                            let _ = backend.cu_mem_free(ptr);
                        }
                    }
                }
            }
        }
    }

    fn cuvid_push_raw_block<B: NvdecBackend>(
        &mut self,
        backend: &mut B,
        buf: Vec<u8>,
    ) -> VlcResult<()> {
        let parser = self
            .cu_parser
            .ok_or_else(|| VlcError::Generic("CUVID parser not initialized".into()))?;
        let pkt = CuvidSourceDataPacket {
            flags: 0,
            payload: buf,
            timestamp: 0,
        };
        backend.cuvid_parse_video_data(parser, &pkt)
    }

    /// Extracts CEA-608/708 closed captions from H.264/HEVC SEI NAL units (`QueueCaptions`).
    pub fn queue_captions<B: NvdecBackend>(&mut self, backend: &mut B, block: &VlcFrame) {
        let is_hevc = self.fmt_in.codec == VLC_CODEC_HEVC;
        for nal in annexb_iterate_nal_units(&block.data) {
            if is_hevc {
                if nal.len() >= 2 {
                    let nal_type = (nal[0] >> 1) & 0x3F;
                    if nal_type == HEVC_NAL_PREF_SEI || nal_type == HEVC_NAL_SUFF_SEI {
                        parse_sei_captions(nal, 2, &mut self.cc);
                    }
                }
            } else if !nal.is_empty() && (nal[0] & 0x1F) == H264_NAL_SEI {
                parse_sei_captions(nal, 1, &mut self.cc);
            }
        }

        if !self.cc.reorder && self.cc.data.is_empty() {
            return;
        }

        let mut cc_block = VlcFrame::new(self.cc.data.clone());
        cc_block.pts = block.pts;
        cc_block.dts = block.pts;
        let desc = DecoderCcDesc {
            i_608_channels: self.cc.i_608_channels,
            i_708_channels: self.cc.i_708_channels,
            i_reorder_depth: CC_REORDER_DEPTH,
        };
        backend.queue_cc(cc_block, desc);
        self.cc.flush();
    }

    fn hxxx_process_block<B: NvdecBackend>(
        &mut self,
        backend: &mut B,
        block: VlcFrame,
    ) -> Option<VlcFrame> {
        let should_push_xps = self
            .hh
            .as_ref()
            .is_some_and(|hh| hh.input_nal_length_size != 0 && !self.b_xps_pushed);
        if should_push_xps {
            if let Some(xps) = self.hh.as_ref().and_then(|hh| hh.get_extradata_block()) {
                let _ = self.cuvid_push_raw_block(backend, xps.data);
                self.b_xps_pushed = true;
            }
        }
        self.hh.as_ref().and_then(|hh| hh.process_block(block))
    }

    fn process_vc1_block<B: NvdecBackend>(
        &mut self,
        backend: &mut B,
        mut block: VlcFrame,
    ) -> Option<VlcFrame> {
        if !self.b_xps_pushed {
            let slice = self.fmt_in.extra[self.vc1_header_offset..].to_vec();
            let _ = self.cuvid_push_raw_block(backend, slice);
            self.b_xps_pushed = true;
        }
        let mut framed = Vec::with_capacity(4 + block.data.len());
        framed.extend_from_slice(&VC1_FRAME_START_CODE);
        framed.extend_from_slice(&block.data);
        block.data = framed;
        Some(block)
    }

    fn cuvid_push_block<B: NvdecBackend>(
        &mut self,
        backend: &mut B,
        block: VlcFrame,
    ) -> VlcResult<()> {
        if self.b_is_hxxx {
            self.queue_captions(backend, &block);
        }
        let parser = self
            .cu_parser
            .ok_or_else(|| VlcError::Generic("CUVID parser not initialized".into()))?;
        let timestamp = if block.pts == VLC_TICK_INVALID {
            block.dts
        } else {
            block.pts
        };
        let pkt = CuvidSourceDataPacket {
            flags: CUVID_PKT_TIMESTAMP,
            payload: block.data,
            timestamp,
        };
        backend.cuvid_parse_video_data(parser, &pkt)
    }

    fn cuvid_push_eos<B: NvdecBackend>(&mut self, backend: &mut B) -> VlcResult<()> {
        let parser = self
            .cu_parser
            .ok_or_else(|| VlcError::Generic("CUVID parser not initialized".into()))?;
        let pkt = CuvidSourceDataPacket {
            flags: CUVID_PKT_ENDOFSTREAM,
            payload: Vec::new(),
            timestamp: 0,
        };
        backend.cuvid_parse_video_data(parser, &pkt)
    }

    /// Main decoder entry point (`DecodeBlock`). Pass `None` to flush EOS.
    pub fn decode_block<B: NvdecBackend>(
        &mut self,
        backend: &mut B,
        block: Option<VlcFrame>,
    ) -> DecodeStatus {
        if !self.b_nvparser_success {
            return DecodeStatus::Critical;
        }
        let Some(mut blk) = block else {
            return match self.cuvid_push_eos(backend) {
                Ok(()) => DecodeStatus::Success,
                Err(_) => DecodeStatus::Critical,
            };
        };

        blk = match self.block_processor {
            BlockProcessor::None => blk,
            BlockProcessor::Hxxx => match self.hxxx_process_block(backend, blk) {
                Some(b) => b,
                None => return DecodeStatus::Success,
            },
            BlockProcessor::Vc1 => match self.process_vc1_block(backend, blk) {
                Some(b) => b,
                None => return DecodeStatus::Success,
            },
        };

        match self.cuvid_push_block(backend, blk) {
            Ok(()) => DecodeStatus::Success,
            Err(_) => DecodeStatus::Critical,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        deint_var: i64,
        tex_align: u32,
        next_ptr: u64,
        parsed_packets: Vec<CuvidSourceDataPacket>,
        decoded_pics: Vec<CuvidPicParams>,
        queued_pics: Vec<Picture>,
        queued_ccs: Vec<(VlcFrame, DecoderCcDesc)>,
        freed_ptrs: Vec<CuDevicePtr>,
    }

    impl MockBackend {
        fn new(deint_var: i64) -> Self {
            Self {
                deint_var,
                tex_align: 512,
                next_ptr: 0x1000,
                parsed_packets: Vec::new(),
                decoded_pics: Vec::new(),
                queued_pics: Vec::new(),
                queued_ccs: Vec::new(),
                freed_ptrs: Vec::new(),
            }
        }
    }

    impl NvdecBackend for MockBackend {
        fn cu_init(&mut self) -> VlcResult<()> {
            Ok(())
        }
        fn cu_ctx_create(&mut self) -> VlcResult<u64> {
            Ok(42)
        }
        fn cu_ctx_destroy(&mut self, _ctx: u64) -> VlcResult<()> {
            Ok(())
        }
        fn cu_ctx_push_current(&mut self, _ctx: u64) -> VlcResult<()> {
            Ok(())
        }
        fn cu_ctx_pop_current(&mut self) -> VlcResult<()> {
            Ok(())
        }
        fn cu_device_texture_alignment(&mut self) -> VlcResult<u32> {
            Ok(self.tex_align)
        }
        fn cu_mem_alloc(&mut self, _byte_size: usize) -> VlcResult<CuDevicePtr> {
            let p = CuDevicePtr(self.next_ptr);
            self.next_ptr += 0x10000;
            Ok(p)
        }
        fn cu_mem_free(&mut self, ptr: CuDevicePtr) -> VlcResult<()> {
            self.freed_ptrs.push(ptr);
            Ok(())
        }
        fn cu_memcpy_2d_to_device(&mut self, _copy: &CudaMemcpy2D) -> VlcResult<()> {
            Ok(())
        }
        fn cu_memcpy_2d_to_host(&mut self, _copy: &CudaMemcpy2D, dst: &mut [u8]) -> VlcResult<()> {
            dst.fill(0x7F);
            Ok(())
        }
        fn cu_stream_synchronize(&mut self) -> VlcResult<()> {
            Ok(())
        }
        fn cuvid_create_video_parser(&mut self, _params: &CuvidParserParams) -> VlcResult<u64> {
            Ok(100)
        }
        fn cuvid_destroy_video_parser(&mut self, _parser: u64) -> VlcResult<()> {
            Ok(())
        }
        fn cuvid_parse_video_data(
            &mut self,
            _parser: u64,
            pkt: &CuvidSourceDataPacket,
        ) -> VlcResult<()> {
            self.parsed_packets.push(pkt.clone());
            Ok(())
        }
        fn cuvid_get_decoder_caps(&mut self, caps: &mut CuvidDecodeCaps) -> VlcResult<()> {
            caps.is_supported = true;
            caps.min_width = 64;
            caps.min_height = 64;
            caps.max_width = 4096;
            caps.max_height = 4096;
            Ok(())
        }
        fn cuvid_create_decoder(&mut self, _info: &CuvidDecodeCreateInfo) -> VlcResult<u64> {
            Ok(200)
        }
        fn cuvid_destroy_decoder(&mut self, _decoder: u64) -> VlcResult<()> {
            Ok(())
        }
        fn cuvid_decode_picture(&mut self, _decoder: u64, params: &CuvidPicParams) -> VlcResult<()> {
            self.decoded_pics.push(params.clone());
            Ok(())
        }
        fn cuvid_map_video_frame(
            &mut self,
            _decoder: u64,
            _picture_index: i32,
            _params: &CuvidProcParams,
        ) -> VlcResult<(CuDevicePtr, u32)> {
            Ok((CuDevicePtr(0xBEEF), 1920))
        }
        fn cuvid_unmap_video_frame(&mut self, _decoder: u64, _ptr: CuDevicePtr) -> VlcResult<()> {
            Ok(())
        }
        fn update_video_output(
            &mut self,
            _fmt_out: &VideoFormat,
            _video_context_id: u64,
        ) -> VlcResult<()> {
            Ok(())
        }
        fn new_picture(&mut self, fmt_out: &VideoFormat) -> VlcResult<Picture> {
            Picture::new_software(fmt_out)
        }
        fn queue_video(&mut self, pic: Picture) {
            self.queued_pics.push(pic);
        }
        fn queue_cc(&mut self, cc_block: VlcFrame, desc: DecoderCcDesc) {
            self.queued_ccs.push((cc_block, desc));
        }
        fn inherit_deinterlace_var(&self) -> i64 {
            self.deint_var
        }
    }

    #[test]
    fn test_chroma_and_codec_mappings() {
        assert!(is_nvdec_opaque(VLC_CODEC_NVDEC_OPAQUE));
        assert!(is_nvdec_opaque(VLC_CODEC_NVDEC_OPAQUE_10B));
        assert!(!is_nvdec_opaque(VLC_CODEC_NV12));

        assert_eq!(
            map_surface_opaque_chroma(CudaVideoChromaFormat::Yuv420, 10),
            Some(VLC_CODEC_NVDEC_OPAQUE_10B)
        );
        assert_eq!(
            map_surface_chroma(CudaVideoChromaFormat::Yuv444, 16),
            Some(VLC_CODEC_I444_16L)
        );
        assert_eq!(
            map_surface_fmt(VLC_CODEC_NVDEC_OPAQUE_10B).unwrap(),
            CudaVideoSurfaceFormat::P016
        );
        assert_eq!(map_codec_id(VLC_CODEC_HEVC).unwrap(), CudaVideoCodec::Hevc);
        assert_eq!(map_codec_id(VLC_CODEC_WMV3).unwrap(), CudaVideoCodec::Vc1);
        assert_eq!(
            map_chroma_idc(3).unwrap(),
            CudaVideoChromaFormat::Yuv444
        );
        assert_eq!(vlc_align(1920, OUTPUT_WIDTH_ALIGN), 1920);
        assert_eq!(vlc_align(1921, OUTPUT_WIDTH_ALIGN), 1936);
    }

    #[test]
    fn test_cu_to_fmt_opaque_and_sw() {
        let cu_fmt = CuVideoFormat {
            coded_width: 1920,
            coded_height: 1088,
            display_area: CuVideoRect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            codec: CudaVideoCodec::H264,
            chroma_format: CudaVideoChromaFormat::Yuv420,
            bit_depth_luma_minus8: 2,
            min_num_decode_surfaces: 8,
            frame_rate: VlcRational::new(60000, 1001),
        };

        let mut opaque_fmt = VideoFormat {
            chroma: VLC_CODEC_NVDEC_OPAQUE,
            width: 1920,
            ..VideoFormat::default()
        };
        cu_to_fmt(&mut opaque_fmt, &cu_fmt, 10).unwrap();
        assert_eq!(opaque_fmt.chroma, VLC_CODEC_NVDEC_OPAQUE_10B);
        assert_eq!(opaque_fmt.visible_width, 1920);
        assert_eq!(opaque_fmt.visible_height, 1080);
        assert_eq!(opaque_fmt.height, 1088);

        let mut sw_fmt = VideoFormat {
            chroma: VLC_CODEC_NV12,
            width: 1920,
            ..VideoFormat::default()
        };
        cu_to_fmt(&mut sw_fmt, &cu_fmt, 10).unwrap();
        assert_eq!(sw_fmt.chroma, VLC_CODEC_P010);
    }

    #[test]
    fn test_vc1_open_and_frame_start_code() {
        let mut backend = MockBackend::new(0);
        let dev = decoder_context_open(&mut backend).unwrap();

        let mut extra = vec![0xAA, 0xBB];
        extra.extend_from_slice(&VC1_SEQ_START_CODE);
        extra.extend_from_slice(&[0x11, 0x22, 0x33, 0x44]);

        let fmt_in = DecoderInputFormat {
            codec: VLC_CODEC_VC1,
            extra,
            video: VideoFormat {
                width: 1280,
                height: 720,
                ..VideoFormat::default()
            },
            ..DecoderInputFormat::default()
        };

        let mut ctx = NvdecContext::open(&mut backend, dev, fmt_in, None).unwrap();
        assert_eq!(ctx.vc1_header_offset, 2);
        assert_eq!(ctx.deint_mode, CudaVideoDeinterlaceMode::Weave);

        let mut pkt = VlcFrame::new(vec![0xDE, 0xAD, 0xBE, 0xEF]);
        pkt.pts = vlc_tick_from_ms(40);
        assert_eq!(ctx.decode_block(&mut backend, Some(pkt)), DecodeStatus::Success);
        // Should have pushed VC1 sequence header first, then the frame with 00 00 01 0d prefix
        assert_eq!(backend.parsed_packets.len(), 2);
        assert_eq!(
            &backend.parsed_packets[0].payload,
            &[0x00, 0x00, 0x01, 0x0f, 0x11, 0x22, 0x33, 0x44]
        );
        assert_eq!(
            &backend.parsed_packets[1].payload,
            &[0x00, 0x00, 0x01, 0x0d, 0xDE, 0xAD, 0xBE, 0xEF]
        );
        assert_eq!(backend.parsed_packets[1].timestamp, vlc_tick_from_ms(40));

        // EOS flush
        assert_eq!(ctx.decode_block(&mut backend, None), DecodeStatus::Success);
        assert_eq!(
            backend.parsed_packets.last().unwrap().flags,
            CUVID_PKT_ENDOFSTREAM
        );
        ctx.close(&mut backend);
    }

    #[test]
    fn test_h264_sei_caption_extraction_and_sequence_display() {
        let mut backend = MockBackend::new(1);
        let dev = decoder_context_open(&mut backend).unwrap();

        let mut hh = HxxxHelper::new(VLC_CODEC_H264);
        hh.width = 1920;
        hh.height = 1080;
        hh.visible_width = 1920;
        hh.visible_height = 1080;
        hh.annexb_extradata = vec![0, 0, 0, 1, 0x67, 0x42, 0x00, 0x1E];

        let fmt_in = DecoderInputFormat {
            codec: VLC_CODEC_H264,
            video: VideoFormat {
                width: 1920,
                height: 1080,
                ..VideoFormat::default()
            },
            ..DecoderInputFormat::default()
        };

        let mut ctx = NvdecContext::open(&mut backend, dev, fmt_in, Some(hh)).unwrap();
        assert_eq!(ctx.deint_mode, CudaVideoDeinterlaceMode::Bob);

        // Trigger sequence creation and opaque pool allocation
        let cu_fmt = CuVideoFormat {
            coded_width: 1920,
            coded_height: 1088,
            display_area: CuVideoRect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            codec: CudaVideoCodec::H264,
            chroma_format: CudaVideoChromaFormat::Yuv420,
            bit_depth_luma_minus8: 0,
            min_num_decode_surfaces: 6,
            frame_rate: VlcRational::new(30, 1),
        };
        let surfaces = ctx.handle_video_sequence(&mut backend, &cu_fmt);
        assert_eq!(surfaces, MAX_HXXX_SURFACES);
        assert_eq!(ctx.output_pitch, 2048); // 1920 aligned to 512

        // Build an H.264 Annex-B SEI NAL carrying ITU-T T.35 GA94 closed captions
        let sei_payload = [
            0xB5, 0x00, 0x31, b'G', b'A', b'9', b'4', 0x03, 0x41, 0xFF, 0x04, 0x41, 0x42,
        ];
        let mut nal_pkt = vec![0, 0, 0, 1, H264_NAL_SEI, 4, sei_payload.len() as u8];
        nal_pkt.extend_from_slice(&sei_payload);
        nal_pkt.push(0x80);

        let mut frame = VlcFrame::new(nal_pkt);
        frame.pts = vlc_tick_from_sec(1);
        assert_eq!(ctx.decode_block(&mut backend, Some(frame)), DecodeStatus::Success);
        assert_eq!(backend.queued_ccs.len(), 1);
        assert_eq!(backend.queued_ccs[0].0.data, vec![0x04, 0x41, 0x42]);
        assert_eq!(backend.queued_ccs[0].1.i_608_channels, 1);

        // Decode + display one picture
        let pic_params = CuvidPicParams {
            curr_pic_idx: 0,
            field_pic_flag: false,
            bitstream_data: vec![1, 2, 3],
        };
        assert!(ctx.handle_picture_decode(&mut backend, &pic_params));
        let disp = CuvidParserDispInfo {
            picture_index: 0,
            progressive_frame: false,
            top_field_first: true,
            repeat_first_field: 0,
            timestamp: vlc_tick_from_sec(1),
        };
        assert!(ctx.handle_picture_display(&mut backend, &disp));
        assert_eq!(backend.queued_pics.len(), 1);
        // Bob deinterlacing marks output picture progressive
        assert!(backend.queued_pics[0].progressive);
        assert!(backend.queued_pics[0].top_field_first);

        ctx.close(&mut backend);
        // Pool had 1 picture held by queued_pics; releasing it frees all MAX_POOL_SIZE buffers
        let mut queued_pic = backend.queued_pics.pop().unwrap();
        ctx.release_picture(&mut queued_pic, &mut backend);
        assert_eq!(backend.freed_ptrs.len(), MAX_POOL_SIZE);
    }
}
