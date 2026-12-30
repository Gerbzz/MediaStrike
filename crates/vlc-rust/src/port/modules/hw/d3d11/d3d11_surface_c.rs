//! Pure-Rust port of `videolan/vlc` `modules/hw/d3d11/d3d11_surface.c`.
//!
//! D3D11 GPU surface conversion module for VLC (GPU-to-CPU download and
//! CPU-to-GPU upload converters between D3D11 opaque surfaces and planar/semi-planar
//! YUV or packed RGBA/BGRA CPU pictures).
//!
//! Upstream provenance:
//! - Source file: `modules/hw/d3d11/d3d11_surface.c`
//! - Copyright (C) 2015 VLC authors, VideoLAN and VideoLabs
//! - Authors: Steve Lhomme <robux4@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

// ============================================================================
// FourCC Codec / Chroma Constants (matching include/vlc_fourcc.h)
// ============================================================================

pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
pub const VLC_CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_Y210: VlcFourcc = VlcFourcc::from_bytes(*b"Y210");
pub const VLC_CODEC_Y410: VlcFourcc = VlcFourcc::from_bytes(*b"Y410");
pub const VLC_CODEC_VUYA: VlcFourcc = VlcFourcc::from_bytes(*b"VUYA");

pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_BGR565LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL16");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_RGBA10LE: VlcFourcc = VlcFourcc::from_bytes(*b"RGA0");
pub const VLC_CODEC_RGBA64: VlcFourcc = VlcFourcc::from_bytes(*b"RGA4");

pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DAGR");
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DA11");

/// Index to use for texture/resource that uses a known DXGI format.
pub const KNOWN_DXGI_INDEX: usize = 0;
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

pub const DXGI_RGB_FORMAT: u32 = 1 << 0;
pub const DXGI_YUV_FORMAT: u32 = 1 << 1;

pub const DXGI_CHROMA_CPU: i32 = 1;
pub const DXGI_CHROMA_GPU: i32 = 2;

pub const D3D11_BIND_RENDER_TARGET: u32 = 0x20;
pub const D3D11_CPU_ACCESS_READ: u32 = 0x20000;
pub const D3D11_CPU_ACCESS_WRITE: u32 = 0x10000;

pub const D3D11_FORMAT_SUPPORT_SHADER_LOAD: u32 = 0x00000100;
pub const D3D11_FORMAT_SUPPORT_VIDEO_PROCESSOR_OUTPUT: u32 = 0x04000000;

pub const D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT: u32 = 0x1;
pub const D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT: u32 = 0x2;

/// Checks whether a FourCC represents an opaque D3D11 GPU surface format.
pub const fn is_d3d11_opaque(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_D3D11_OPAQUE.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_10B.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_RGBA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_BGRA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_ALPHA.0
}

// ============================================================================
// DXGI / D3D11 Format & Descriptor Abstractions
// ============================================================================

/// Subset of Windows `DXGI_FORMAT` values used by VLC's D3D11 surface module.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum DxgiFormat {
    #[default]
    Unknown = 0,
    R16G16B16A16Float = 10,
    R16G16B16A16Unorm = 11,
    R16G16Unorm = 35,
    R10G10B10A2Unorm = 24,
    R8G8B8A8Unorm = 28,
    R8G8B8A8UnormSrgb = 29,
    R8G8Unorm = 49,
    R16Unorm = 56,
    R8Unorm = 61,
    B5G6R5Unorm = 85,
    B8G8R8A8Unorm = 87,
    B8G8R8X8Unorm = 88,
    B8G8R8A8UnormSrgb = 91,
    Ayuv = 100,
    Y410 = 101,
    Y416 = 102,
    Nv12 = 103,
    P010 = 104,
    P016 = 105,
    Opaque420 = 106,
    Yuy2 = 107,
    Y210 = 108,
    Nv11 = 110,
    Ai44 = 111,
    P8 = 113,
    A8P8 = 114,
}

impl fmt::Display for DxgiFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(dxgi_format_to_str(*self))
    }
}

/// Returns the VLC diagnostic string for a `DxgiFormat`.
pub const fn dxgi_format_to_str(format: DxgiFormat) -> &'static str {
    match format {
        DxgiFormat::Nv12 => "NV12",
        DxgiFormat::Opaque420 => "I420_OPAQUE",
        DxgiFormat::R8G8B8A8Unorm => "RGBA",
        DxgiFormat::R8G8B8A8UnormSrgb => "RGBA_SRGB",
        DxgiFormat::B8G8R8X8Unorm => "BGRX",
        DxgiFormat::B8G8R8A8Unorm => "BGRA",
        DxgiFormat::B8G8R8A8UnormSrgb => "BGRA_SRGB",
        DxgiFormat::Ayuv => "AYUV",
        DxgiFormat::Yuy2 => "YUY2",
        DxgiFormat::Ai44 => "AI44",
        DxgiFormat::P8 => "P8",
        DxgiFormat::A8P8 => "A8P8",
        DxgiFormat::B5G6R5Unorm => "B5G6R5",
        DxgiFormat::Y416 => "Y416",
        DxgiFormat::P010 => "P010",
        DxgiFormat::P016 => "P016",
        DxgiFormat::Y210 => "Y210",
        DxgiFormat::Y410 => "Y410",
        DxgiFormat::Nv11 => "NV11",
        DxgiFormat::R10G10B10A2Unorm => "RGB10A2",
        DxgiFormat::R16G16B16A16Unorm => "RGB16",
        DxgiFormat::R16G16B16A16Float => "RGB16_FLOAT",
        _ => "UNKNOWN",
    }
}

/// Maps a `DxgiFormat` to its corresponding CPU `VlcFourcc`, if any.
pub const fn dxgi_format_fourcc(format: DxgiFormat) -> Option<VlcFourcc> {
    match format {
        DxgiFormat::Nv12 => Some(VLC_CODEC_NV12),
        DxgiFormat::R8G8B8A8Unorm | DxgiFormat::R8G8B8A8UnormSrgb => Some(VLC_CODEC_RGBA),
        DxgiFormat::B8G8R8X8Unorm => Some(VLC_CODEC_BGRX),
        DxgiFormat::B8G8R8A8Unorm | DxgiFormat::B8G8R8A8UnormSrgb => Some(VLC_CODEC_BGRA),
        DxgiFormat::Ayuv => Some(VLC_CODEC_VUYA),
        DxgiFormat::Yuy2 => Some(VLC_CODEC_YUYV),
        DxgiFormat::B5G6R5Unorm => Some(VLC_CODEC_BGR565LE),
        DxgiFormat::P010 => Some(VLC_CODEC_P010),
        DxgiFormat::P016 => Some(VLC_CODEC_P016),
        DxgiFormat::Y210 => Some(VLC_CODEC_Y210),
        DxgiFormat::Y410 => Some(VLC_CODEC_Y410),
        DxgiFormat::R10G10B10A2Unorm => Some(VLC_CODEC_RGBA10LE),
        DxgiFormat::R16G16B16A16Unorm => Some(VLC_CODEC_RGBA64),
        _ => None,
    }
}

/// Description of a D3D11 / DXGI render format entry (`d3d_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3dFormat {
    pub name: &'static str,
    pub format_texture: DxgiFormat,
    pub alpha_texture: DxgiFormat,
    pub fourcc: VlcFourcc,
    pub bits_per_channel: u8,
    pub width_denominator: u8,
    pub height_denominator: u8,
    pub bits_for_alpha: u8,
    pub resource_factor: u8,
    pub resource_format: [DxgiFormat; DXGI_MAX_SHADER_VIEW],
}

impl D3dFormat {
    pub fn is_rgb(&self) -> bool {
        self.resource_format[0] != DxgiFormat::R8Unorm
            && self.resource_format[0] != DxgiFormat::R16Unorm
            && self.format_texture != DxgiFormat::Yuy2
            && self.format_texture != DxgiFormat::Ayuv
            && self.format_texture != DxgiFormat::Y210
            && self.format_texture != DxgiFormat::Y410
            && self.format_texture != DxgiFormat::Opaque420
    }
}

const UNKNOWN_VIEWS: [DxgiFormat; DXGI_MAX_SHADER_VIEW] = [DxgiFormat::Unknown; DXGI_MAX_SHADER_VIEW];

pub const D3D_FORMATS: &[D3dFormat] = &[
    D3dFormat {
        name: "NV12",
        format_texture: DxgiFormat::Nv12,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_NV12,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [DxgiFormat::R8Unorm, DxgiFormat::R8G8Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "VA_NV12",
        format_texture: DxgiFormat::Nv12,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [DxgiFormat::R8Unorm, DxgiFormat::R8G8Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "VA_NV12A",
        format_texture: DxgiFormat::Nv12,
        alpha_texture: DxgiFormat::Nv12,
        fourcc: VLC_CODEC_D3D11_OPAQUE_ALPHA,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [DxgiFormat::R8Unorm, DxgiFormat::R8G8Unorm, DxgiFormat::R8Unorm, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "P010",
        format_texture: DxgiFormat::P010,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_P010,
        bits_per_channel: 10,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [DxgiFormat::R16Unorm, DxgiFormat::R16G16Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "VA_P010",
        format_texture: DxgiFormat::P010,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_10B,
        bits_per_channel: 10,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [DxgiFormat::R16Unorm, DxgiFormat::R16G16Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "YUY2",
        format_texture: DxgiFormat::Yuy2,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_YUYV,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [DxgiFormat::R8G8B8A8Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "B8G8R8A8",
        format_texture: DxgiFormat::B8G8R8A8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_BGRA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [DxgiFormat::B8G8R8A8Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "VA_BGRA",
        format_texture: DxgiFormat::B8G8R8A8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_BGRA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [DxgiFormat::B8G8R8A8Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "R8G8B8A8",
        format_texture: DxgiFormat::R8G8B8A8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_RGBA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [DxgiFormat::R8G8B8A8Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "VA_RGBA",
        format_texture: DxgiFormat::R8G8B8A8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_RGBA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [DxgiFormat::R8G8B8A8Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "R8G8B8X8",
        format_texture: DxgiFormat::B8G8R8X8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_BGRX,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [DxgiFormat::B8G8R8X8Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "AYUV",
        format_texture: DxgiFormat::Ayuv,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_VUYA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [DxgiFormat::R8G8B8A8Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "I420_OPAQUE",
        format_texture: DxgiFormat::Opaque420,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: UNKNOWN_VIEWS,
    },
];

/// Matches `D3D11_RenderFormat(opaque, alpha, gpu_based)`.
pub fn d3d11_render_format(
    opaque: DxgiFormat,
    alpha: DxgiFormat,
    gpu_based: bool,
) -> Option<&'static D3dFormat> {
    D3D_FORMATS.iter().find(|fmt| {
        fmt.format_texture == opaque
            && fmt.alpha_texture == alpha
            && is_d3d11_opaque(fmt.fourcc) == gpu_based
    })
}

/// Matches `FindD3D11Format(...)`.
#[allow(clippy::too_many_arguments)]
pub fn find_d3d11_format(
    d3d_dev: &D3d11Device,
    src_chroma: Option<VlcFourcc>,
    rgb_yuv: u32,
    bits_per_channel: u8,
    width_denominator: u8,
    height_denominator: u8,
    alpha_bits: i32,
    cpu_gpu: i32,
    support_flags: u32,
) -> Option<&'static D3dFormat> {
    for fmt in D3D_FORMATS {
        if let Some(chroma) = src_chroma {
            if fmt.fourcc != chroma {
                continue;
            }
        }
        let is_rgb = fmt.is_rgb();
        if (rgb_yuv & DXGI_RGB_FORMAT) == 0 && is_rgb {
            continue;
        }
        if (rgb_yuv & DXGI_YUV_FORMAT) == 0 && !is_rgb {
            continue;
        }
        if bits_per_channel != 0 && fmt.bits_per_channel != bits_per_channel {
            continue;
        }
        if width_denominator != 0 && fmt.width_denominator != width_denominator {
            continue;
        }
        if height_denominator != 0 && fmt.height_denominator != height_denominator {
            continue;
        }
        if alpha_bits >= 0 && i32::from(fmt.bits_for_alpha) != alpha_bits {
            continue;
        }
        let is_gpu = is_d3d11_opaque(fmt.fourcc);
        if cpu_gpu == DXGI_CHROMA_CPU && is_gpu {
            continue;
        }
        if cpu_gpu == DXGI_CHROMA_GPU && !is_gpu {
            continue;
        }
        if fmt.format_texture != DxgiFormat::Unknown
            && !d3d_dev.supports_format(fmt.format_texture, support_flags)
        {
            continue;
        }
        return Some(fmt);
    }
    None
}

// ============================================================================
// D3D11 Texture, Processor, Device & Context Abstractions
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum D3d11Usage {
    #[default]
    Default,
    Immutable,
    Dynamic,
    Staging,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum D3d11MapMode {
    Read,
    Write,
    ReadWrite,
    WriteDiscard,
    WriteNoOverwrite,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11Box {
    pub left: u32,
    pub top: u32,
    pub front: u32,
    pub right: u32,
    pub bottom: u32,
    pub back: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11Texture2dDesc {
    pub width: u32,
    pub height: u32,
    pub mip_levels: u32,
    pub array_size: u32,
    pub format: DxgiFormat,
    pub sample_count: u32,
    pub usage: D3d11Usage,
    pub bind_flags: u32,
    pub cpu_access_flags: u32,
    pub misc_flags: u32,
}

/// Computes the byte pitch and total surface byte size for a single slice of a texture.
pub fn texture_layout(format: DxgiFormat, width: u32, height: u32) -> (usize, usize) {
    let w = width as usize;
    let h = height as usize;
    match format {
        DxgiFormat::Nv12 => {
            let pitch = w.max(1);
            let total_lines = h + h.div_ceil(2);
            (pitch, pitch * total_lines)
        }
        DxgiFormat::P010 | DxgiFormat::P016 => {
            let pitch = (w * 2).max(2);
            let total_lines = h + h.div_ceil(2);
            (pitch, pitch * total_lines)
        }
        DxgiFormat::Yuy2 => {
            let pitch = (w * 2).max(2);
            (pitch, pitch * h)
        }
        DxgiFormat::R8G8B8A8Unorm
        | DxgiFormat::R8G8B8A8UnormSrgb
        | DxgiFormat::B8G8R8A8Unorm
        | DxgiFormat::B8G8R8A8UnormSrgb
        | DxgiFormat::B8G8R8X8Unorm
        | DxgiFormat::Ayuv
        | DxgiFormat::Y410
        | DxgiFormat::R10G10B10A2Unorm => {
            let pitch = (w * 4).max(4);
            (pitch, pitch * h)
        }
        DxgiFormat::Y210 => {
            let pitch = (w * 4).max(4);
            (pitch, pitch * h)
        }
        DxgiFormat::R16G16B16A16Unorm | DxgiFormat::R16G16B16A16Float | DxgiFormat::Y416 => {
            let pitch = (w * 8).max(8);
            (pitch, pitch * h)
        }
        DxgiFormat::B5G6R5Unorm => {
            let pitch = (w * 2).max(2);
            (pitch, pitch * h)
        }
        _ => {
            let pitch = w.max(1);
            (pitch, pitch * h)
        }
    }
}

/// Safe-Rust representation of `ID3D11Texture2D` / `ID3D11Resource`.
#[derive(Debug, Clone)]
pub struct D3d11Texture2D {
    pub desc: D3d11Texture2dDesc,
    pub pitch: usize,
    pub slices: Vec<Vec<u8>>,
    pub mappable: bool,
    pub mapped: bool,
    pub has_shader_resource_view: bool,
}

impl D3d11Texture2D {
    pub fn new(desc: D3d11Texture2dDesc, mappable: bool) -> Self {
        let (pitch, slice_bytes) = texture_layout(desc.format, desc.width, desc.height);
        let array_size = desc.array_size.max(1) as usize;
        let slices = vec![vec![0u8; slice_bytes]; array_size];
        Self {
            desc,
            pitch,
            slices,
            mappable,
            mapped: false,
            has_shader_resource_view: false,
        }
    }

    pub fn slice_data(&self, slice_index: usize) -> VlcResult<&[u8]> {
        self.slices
            .get(slice_index)
            .map(Vec::as_slice)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid slice index {slice_index}")))
    }

    pub fn slice_data_mut(&mut self, slice_index: usize) -> VlcResult<&mut [u8]> {
        self.slices
            .get_mut(slice_index)
            .map(Vec::as_mut_slice)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid slice index {slice_index}")))
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum D3d11VideoFrameFormat {
    #[default]
    Progressive,
    InterlacedTopFieldFirst,
    InterlacedBottomFieldFirst,
}

#[derive(Debug, Clone, Default)]
pub struct D3d11VideoProcessorCaps {
    pub rate_conversion_caps_count: u32,
}

#[derive(Debug, Clone)]
pub struct D3d11VideoProcessorOutputView {
    pub texture: Arc<Mutex<D3d11Texture2D>>,
}

/// Safe-Rust counterpart to `d3d11_processor_t`.
#[derive(Debug, Clone, Default)]
pub struct D3d11Processor {
    pub enumerator_active: bool,
    pub video_processor_active: bool,
    pub src_format: DxgiFormat,
    pub dst_format: DxgiFormat,
    pub frame_format: D3d11VideoFrameFormat,
    pub caps: D3d11VideoProcessorCaps,
}

impl D3d11Processor {
    pub fn release(&mut self) {
        self.enumerator_active = false;
        self.video_processor_active = false;
        self.src_format = DxgiFormat::Unknown;
        self.dst_format = DxgiFormat::Unknown;
        self.caps = D3d11VideoProcessorCaps::default();
    }
}

/// Safe-Rust counterpart to `d3d11_video_context_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoContext {
    pub format: DxgiFormat,
    pub secondary: DxgiFormat,
}

/// Device capabilities configuring staging mapping & video processor support.
#[derive(Debug, Clone)]
pub struct D3d11DeviceCaps {
    /// Whether creating/mapping a staging texture directly succeeds.
    /// Set to `false` for formats/drivers where direct staging map fails (e.g. #18746)
    /// to exercise the intermediate `VideoProcessor` path.
    pub allow_direct_staging_map: bool,
    pub allow_video_processor: bool,
    pub supported_formats: Vec<(DxgiFormat, u32)>,
}

impl Default for D3d11DeviceCaps {
    fn default() -> Self {
        let std_flags =
            D3D11_FORMAT_SUPPORT_SHADER_LOAD | D3D11_FORMAT_SUPPORT_VIDEO_PROCESSOR_OUTPUT;
        Self {
            allow_direct_staging_map: true,
            allow_video_processor: true,
            supported_formats: vec![
                (DxgiFormat::Nv12, std_flags),
                (DxgiFormat::P010, std_flags),
                (DxgiFormat::R8G8B8A8Unorm, std_flags),
                (DxgiFormat::B8G8R8A8Unorm, std_flags),
                (DxgiFormat::B8G8R8X8Unorm, std_flags),
                (DxgiFormat::Ayuv, D3D11_FORMAT_SUPPORT_SHADER_LOAD),
                (DxgiFormat::Yuy2, D3D11_FORMAT_SUPPORT_SHADER_LOAD),
                (DxgiFormat::Y210, D3D11_FORMAT_SUPPORT_SHADER_LOAD),
                (DxgiFormat::Y410, D3D11_FORMAT_SUPPORT_SHADER_LOAD),
            ],
        }
    }
}

/// Safe-Rust counterpart to `d3d11_device_t`.
#[derive(Debug)]
pub struct D3d11Device {
    context_lock: Mutex<()>,
    pub caps: D3d11DeviceCaps,
}

impl Default for D3d11Device {
    fn default() -> Self {
        Self::new(D3d11DeviceCaps::default())
    }
}

impl D3d11Device {
    pub fn new(caps: D3d11DeviceCaps) -> Self {
        Self {
            context_lock: Mutex::new(()),
            caps,
        }
    }

    pub fn lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.context_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn supports_format(&self, format: DxgiFormat, support_flags: u32) -> bool {
        self.caps
            .supported_formats
            .iter()
            .any(|&(fmt, flags)| fmt == format && (flags & support_flags) == support_flags)
    }

    pub fn create_texture_2d(&self, desc: D3d11Texture2dDesc) -> VlcResult<Arc<Mutex<D3d11Texture2D>>> {
        if desc.width == 0 || desc.height == 0 {
            return Err(VlcError::InvalidArg("texture dimensions must be non-zero".into()));
        }
        let mappable = if desc.usage == D3d11Usage::Staging {
            self.caps.allow_direct_staging_map
                || desc.format == DxgiFormat::Nv12
                || desc.format == DxgiFormat::P010
        } else {
            (desc.cpu_access_flags & (D3D11_CPU_ACCESS_READ | D3D11_CPU_ACCESS_WRITE)) != 0
                || desc.usage == D3d11Usage::Dynamic
        };
        Ok(Arc::new(Mutex::new(D3d11Texture2D::new(desc, mappable))))
    }

    pub fn copy_subresource_region(
        &self,
        dst: &Arc<Mutex<D3d11Texture2D>>,
        dst_slice: u32,
        dst_x: u32,
        dst_y: u32,
        src: &Arc<Mutex<D3d11Texture2D>>,
        src_slice: u32,
        src_box: Option<D3d11Box>,
    ) -> VlcResult<()> {
        let src_guard = src
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let src_bytes = src_guard.slice_data(src_slice as usize)?.to_vec();
        let src_pitch = src_guard.pitch;
        let src_w = src_guard.desc.width;
        let src_h = src_guard.desc.height;
        let src_fmt = src_guard.desc.format;
        drop(src_guard);

        let mut dst_guard = dst
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if dst_guard.desc.format != src_fmt {
            return Err(VlcError::Unsupported(format!(
                "CopySubresourceRegion format mismatch: {:?} vs {:?}",
                dst_guard.desc.format, src_fmt
            )));
        }
        let dst_pitch = dst_guard.pitch;
        let dst_height = dst_guard.desc.height as usize;
        let dst_slice_buf = dst_guard.slice_data_mut(dst_slice as usize)?;

        let copy_box = src_box.unwrap_or(D3d11Box {
            left: 0,
            top: 0,
            front: 0,
            right: src_w,
            bottom: src_h,
            back: 1,
        });

        let copy_w = copy_box.right.saturating_sub(copy_box.left) as usize;
        let copy_h = copy_box.bottom.saturating_sub(copy_box.top) as usize;

        if src_box.is_none() && dst_x == 0 && dst_y == 0 && dst_pitch == src_pitch {
            let n = dst_slice_buf.len().min(src_bytes.len());
            dst_slice_buf[..n].copy_from_slice(&src_bytes[..n]);
            return Ok(());
        }

        let bpp = match src_fmt {
            DxgiFormat::Nv12 => 1usize,
            DxgiFormat::P010 | DxgiFormat::P016 => 2usize,
            DxgiFormat::Yuy2 | DxgiFormat::B5G6R5Unorm => 2usize,
            DxgiFormat::R8G8B8A8Unorm
            | DxgiFormat::R8G8B8A8UnormSrgb
            | DxgiFormat::B8G8R8A8Unorm
            | DxgiFormat::B8G8R8A8UnormSrgb
            | DxgiFormat::B8G8R8X8Unorm
            | DxgiFormat::Ayuv
            | DxgiFormat::Y410
            | DxgiFormat::R10G10B10A2Unorm => 4usize,
            DxgiFormat::R16G16B16A16Unorm | DxgiFormat::R16G16B16A16Float => 8usize,
            _ => 1usize,
        };

        let row_bytes = (copy_w * bpp).min(src_pitch).min(dst_pitch);
        for y in 0..copy_h {
            let sy = copy_box.top as usize + y;
            let dy = dst_y as usize + y;
            let src_off = sy * src_pitch + copy_box.left as usize * bpp;
            let dst_off = dy * dst_pitch + dst_x as usize * bpp;
            if src_off + row_bytes <= src_bytes.len() && dst_off + row_bytes <= dst_slice_buf.len() {
                dst_slice_buf[dst_off..dst_off + row_bytes]
                    .copy_from_slice(&src_bytes[src_off..src_off + row_bytes]);
            }
        }

        // Copy UV plane for semi-planar formats (NV12 / P010 / P016).
        if matches!(src_fmt, DxgiFormat::Nv12 | DxgiFormat::P010 | DxgiFormat::P016) {
            let uv_h = copy_h.div_ceil(2);
            let src_uv_base = src_h as usize * src_pitch;
            let dst_uv_base = dst_height * dst_pitch;
            for y in 0..uv_h {
                let sy = (copy_box.top as usize / 2) + y;
                let dy = (dst_y as usize / 2) + y;
                let src_off = src_uv_base + sy * src_pitch + copy_box.left as usize * bpp;
                let dst_off = dst_uv_base + dy * dst_pitch + dst_x as usize * bpp;
                if src_off + row_bytes <= src_bytes.len()
                    && dst_off + row_bytes <= dst_slice_buf.len()
                {
                    dst_slice_buf[dst_off..dst_off + row_bytes]
                        .copy_from_slice(&src_bytes[src_off..src_off + row_bytes]);
                }
            }
        }

        Ok(())
    }

    /// Executes a `VideoProcessorBlt` color/layout conversion from `src` to `output_view`.
    pub fn video_processor_blt(
        &self,
        proc_state: &D3d11Processor,
        output_view: &D3d11VideoProcessorOutputView,
        src: &Arc<Mutex<D3d11Texture2D>>,
        src_slice: u32,
    ) -> VlcResult<()> {
        if !proc_state.video_processor_active {
            return Err(VlcError::Generic("video processor not initialized".into()));
        }

        let src_guard = src
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let src_bytes = src_guard.slice_data(src_slice as usize)?.to_vec();
        let src_w = src_guard.desc.width as usize;
        let src_h = src_guard.desc.height as usize;
        let src_pitch = src_guard.pitch;
        let src_fmt = src_guard.desc.format;
        drop(src_guard);

        let mut dst_guard = output_view
            .texture
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let dst_fmt = dst_guard.desc.format;
        let dst_w = dst_guard.desc.width as usize;
        let dst_h = dst_guard.desc.height as usize;
        let dst_pitch = dst_guard.pitch;
        let dst_buf = dst_guard.slice_data_mut(0)?;

        if src_fmt == dst_fmt {
            let n = dst_buf.len().min(src_bytes.len());
            dst_buf[..n].copy_from_slice(&src_bytes[..n]);
            return Ok(());
        }

        match (src_fmt, dst_fmt) {
            (DxgiFormat::Ayuv, DxgiFormat::Nv12) => {
                // AYUV stores packed V, U, Y, A (4 bytes per pixel in memory order).
                let w = src_w.min(dst_w);
                let h = src_h.min(dst_h);
                for y in 0..h {
                    for x in 0..w {
                        let si = y * src_pitch + x * 4;
                        if si + 3 < src_bytes.len() && y * dst_pitch + x < dst_buf.len() {
                            dst_buf[y * dst_pitch + x] = src_bytes[si + 2];
                        }
                    }
                }
                let uv_base = dst_h * dst_pitch;
                for y in (0..h).step_by(2) {
                    for x in (0..w).step_by(2) {
                        let si = y * src_pitch + x * 4;
                        let di = uv_base + (y / 2) * dst_pitch + x;
                        if si + 1 < src_bytes.len() && di + 1 < dst_buf.len() {
                            dst_buf[di] = src_bytes[si + 1];
                            dst_buf[di + 1] = src_bytes[si];
                        }
                    }
                }
                Ok(())
            }
            (DxgiFormat::Yuy2, DxgiFormat::Nv12) => {
                // YUY2 stores packed Y0, U, Y1, V (4 bytes per 2 pixels).
                let w = src_w.min(dst_w);
                let h = src_h.min(dst_h);
                for y in 0..h {
                    for x in (0..w).step_by(2) {
                        let si = y * src_pitch + x * 2;
                        if si + 3 < src_bytes.len() && y * dst_pitch + x + 1 < dst_buf.len() {
                            dst_buf[y * dst_pitch + x] = src_bytes[si];
                            dst_buf[y * dst_pitch + x + 1] = src_bytes[si + 2];
                        }
                    }
                }
                let uv_base = dst_h * dst_pitch;
                for y in (0..h).step_by(2) {
                    for x in (0..w).step_by(2) {
                        let si = y * src_pitch + x * 2;
                        let di = uv_base + (y / 2) * dst_pitch + x;
                        if si + 3 < src_bytes.len() && di + 1 < dst_buf.len() {
                            dst_buf[di] = src_bytes[si + 1];
                            dst_buf[di + 1] = src_bytes[si + 3];
                        }
                    }
                }
                Ok(())
            }
            (DxgiFormat::Y210, DxgiFormat::P010) => {
                let w = src_w.min(dst_w);
                let h = src_h.min(dst_h);
                for y in 0..h {
                    for x in (0..w).step_by(2) {
                        let si = y * src_pitch + x * 4;
                        let di = y * dst_pitch + x * 2;
                        if si + 7 < src_bytes.len() && di + 3 < dst_buf.len() {
                            dst_buf[di..di + 2].copy_from_slice(&src_bytes[si..si + 2]);
                            dst_buf[di + 2..di + 4].copy_from_slice(&src_bytes[si + 4..si + 6]);
                        }
                    }
                }
                let uv_base = dst_h * dst_pitch;
                for y in (0..h).step_by(2) {
                    for x in (0..w).step_by(2) {
                        let si = y * src_pitch + x * 4;
                        let di = uv_base + (y / 2) * dst_pitch + x * 2;
                        if si + 7 < src_bytes.len() && di + 3 < dst_buf.len() {
                            dst_buf[di..di + 2].copy_from_slice(&src_bytes[si + 2..si + 4]);
                            dst_buf[di + 2..di + 4].copy_from_slice(&src_bytes[si + 6..si + 8]);
                        }
                    }
                }
                Ok(())
            }
            _ => Err(VlcError::Unsupported(format!(
                "unsupported VideoProcessorBlt conversion {:?} -> {:?}",
                src_fmt, dst_fmt
            ))),
        }
    }
}

// ============================================================================
// Video Format, Plane, Picture & Copy Cache Primitives
// ============================================================================

/// Video format descriptor (`video_format_t` subset used by `d3d11_surface.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            x_offset: 0,
            y_offset: 0,
        }
    }
}

/// CPU picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub lines: usize,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
    pub pixels: Vec<u8>,
}

impl Plane {
    pub fn new(lines: usize, pitch: usize) -> Self {
        Self {
            lines,
            pitch,
            visible_lines: lines,
            visible_pitch: pitch,
            pixels: vec![0u8; lines * pitch],
        }
    }
}

/// D3D11 picture backend (`picture_sys_d3d11_t`).
#[derive(Debug, Clone, Default)]
pub struct PictureSysD3d11 {
    pub textures: [Option<Arc<Mutex<D3d11Texture2D>>>; DXGI_MAX_SHADER_VIEW],
    pub slice_index: u32,
    pub has_processor_input: bool,
    pub has_processor_output: bool,
    pub shared_handle_valid: bool,
    pub own_handle: bool,
}

/// D3D11 picture context (`struct d3d11_pic_context`).
#[derive(Debug, Clone, Default)]
pub struct D3d11PicContext {
    pub vctx: Option<D3d11VideoContext>,
    pub picsys: PictureSysD3d11,
}

/// Picture buffer (`picture_t`).
#[derive(Debug, Clone, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub context: Option<D3d11PicContext>,
    pub pts: VlcTick,
    pub dts: VlcTick,
}

impl Picture {
    /// Allocates CPU planes for standard YUV/RGB chromas (`picture_NewFromFormat`).
    pub fn new_cpu(format: VideoFormat) -> VlcResult<Self> {
        let w = format.width as usize;
        let h = format.height as usize;
        let planes = match format.chroma {
            c if c == VLC_CODEC_I420 || c == VLC_CODEC_YV12 => {
                let ch = h.div_ceil(2);
                let cw = w.div_ceil(2);
                vec![Plane::new(h, w), Plane::new(ch, cw), Plane::new(ch, cw)]
            }
            c if c == VLC_CODEC_I420_10L => {
                let ch = h.div_ceil(2);
                let cw = w.div_ceil(2);
                vec![
                    Plane::new(h, w * 2),
                    Plane::new(ch, cw * 2),
                    Plane::new(ch, cw * 2),
                ]
            }
            c if c == VLC_CODEC_NV12 => {
                let ch = h.div_ceil(2);
                vec![Plane::new(h, w), Plane::new(ch, w)]
            }
            c if c == VLC_CODEC_P010 => {
                let ch = h.div_ceil(2);
                vec![Plane::new(h, w * 2), Plane::new(ch, w * 2)]
            }
            c if c == VLC_CODEC_RGBA || c == VLC_CODEC_BGRA || c == VLC_CODEC_BGRX => {
                vec![Plane::new(h, w * 4)]
            }
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported CPU picture chroma {other}"
                )));
            }
        };

        Ok(Self {
            format,
            planes,
            context: None,
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
        })
    }

    /// Swaps the U and V planes (`picture_SwapUV`).
    pub fn swap_uv(&mut self) {
        if self.planes.len() >= 3 {
            self.planes.swap(1, 2);
        }
    }

    /// Copies metadata/timestamps (`picture_CopyProperties`).
    pub fn copy_properties_from(&mut self, src: &Picture) {
        self.pts = src.pts;
        self.dts = src.dts;
    }

    /// Updates internal plane buffers from a contiguous mapped surface (`picture_UpdatePlanes`).
    pub fn update_planes(&mut self, data: &[u8], pitch: usize) -> VlcResult<()> {
        let h = self.format.height as usize;
        let w = self.format.width as usize;

        match self.format.chroma {
            c if c == VLC_CODEC_NV12 => {
                let uv_lines = h.div_ceil(2);
                let y_size = h * pitch;
                let uv_size = uv_lines * pitch;
                if data.len() < y_size + uv_size {
                    return Err(VlcError::InvalidArg("mapped buffer too small for NV12".into()));
                }
                self.planes = vec![
                    Plane {
                        lines: h,
                        pitch,
                        visible_lines: self.format.visible_height as usize,
                        visible_pitch: w,
                        pixels: data[..y_size].to_vec(),
                    },
                    Plane {
                        lines: uv_lines,
                        pitch,
                        visible_lines: (self.format.visible_height as usize).div_ceil(2),
                        visible_pitch: w,
                        pixels: data[y_size..y_size + uv_size].to_vec(),
                    },
                ];
                Ok(())
            }
            c if c == VLC_CODEC_P010 => {
                let uv_lines = h.div_ceil(2);
                let y_size = h * pitch;
                let uv_size = uv_lines * pitch;
                if data.len() < y_size + uv_size {
                    return Err(VlcError::InvalidArg("mapped buffer too small for P010".into()));
                }
                self.planes = vec![
                    Plane {
                        lines: h,
                        pitch,
                        visible_lines: self.format.visible_height as usize,
                        visible_pitch: w * 2,
                        pixels: data[..y_size].to_vec(),
                    },
                    Plane {
                        lines: uv_lines,
                        pitch,
                        visible_lines: (self.format.visible_height as usize).div_ceil(2),
                        visible_pitch: w * 2,
                        pixels: data[y_size..y_size + uv_size].to_vec(),
                    },
                ];
                Ok(())
            }
            c if c == VLC_CODEC_RGBA || c == VLC_CODEC_BGRA => {
                let total = h * pitch;
                if data.len() < total {
                    return Err(VlcError::InvalidArg("mapped buffer too small for RGBA".into()));
                }
                self.planes = vec![Plane {
                    lines: h,
                    pitch,
                    visible_lines: self.format.visible_height as usize,
                    visible_pitch: w * 4,
                    pixels: data[..total].to_vec(),
                }];
                Ok(())
            }
            other => Err(VlcError::Unsupported(format!(
                "picture_UpdatePlanes unsupported chroma {other}"
            ))),
        }
    }

    /// Copies pixels plane-by-plane from `src` (`picture_CopyPixels`).
    pub fn copy_pixels_from(&mut self, src: &Picture) -> VlcResult<()> {
        if self.planes.len() != src.planes.len() {
            return Err(VlcError::InvalidArg(format!(
                "plane count mismatch: dst {} vs src {}",
                self.planes.len(),
                src.planes.len()
            )));
        }
        for (dst_p, src_p) in self.planes.iter_mut().zip(src.planes.iter()) {
            plane_copy_pixels(dst_p, &src_p.pixels, src_p.pitch, src_p.lines);
        }
        Ok(())
    }

    /// Returns a reference to the active D3D11 picture backend (`ActiveD3D11PictureSys`).
    pub fn active_d3d11_sys(&self) -> Option<&PictureSysD3d11> {
        self.context.as_ref().map(|c| &c.picsys)
    }

    pub fn active_d3d11_sys_mut(&mut self) -> Option<&mut PictureSysD3d11> {
        self.context.as_mut().map(|c| &mut c.picsys)
    }
}

/// USWC copy cache (`copy_cache_t`).
#[derive(Debug, Clone, Default)]
pub struct CopyCache {
    pub buffer: Vec<u8>,
    pub size: usize,
}

/// Initializes `CopyCache` (`CopyInitCache`).
pub fn copy_init_cache(cache: &mut CopyCache, width_bytes: u32) -> VlcResult<()> {
    let aligned = ((width_bytes as usize) + 15) & !15;
    let size = aligned.max(16) * 16;
    cache.buffer.resize(size, 0);
    cache.size = size;
    Ok(())
}

/// Releases `CopyCache` (`CopyCleanCache`).
pub fn copy_clean_cache(cache: &mut CopyCache) {
    cache.buffer.clear();
    cache.buffer.shrink_to_fit();
    cache.size = 0;
}

/// Copies a single plane line-by-line (`plane_CopyPixels`).
pub fn plane_copy_pixels(dst: &mut Plane, src_pixels: &[u8], src_pitch: usize, src_lines: usize) {
    let copy_lines = dst.lines.min(src_lines);
    let copy_pitch = dst.visible_pitch.min(dst.pitch).min(src_pitch);
    for y in 0..copy_lines {
        let s_off = y * src_pitch;
        let d_off = y * dst.pitch;
        if s_off + copy_pitch <= src_pixels.len() && d_off + copy_pitch <= dst.pixels.len() {
            dst.pixels[d_off..d_off + copy_pitch]
                .copy_from_slice(&src_pixels[s_off..s_off + copy_pitch]);
        }
    }
}

fn copy_plane_bytes(
    dst: &mut Plane,
    src: &[u8],
    src_pitch: usize,
    height: usize,
    bitshift: i32,
) {
    let lines = dst.lines.min(height);
    let copy_pitch = dst.pitch.min(src_pitch);
    if bitshift == 0 {
        for y in 0..lines {
            let s_off = y * src_pitch;
            let d_off = y * dst.pitch;
            if s_off + copy_pitch <= src.len() && d_off + copy_pitch <= dst.pixels.len() {
                dst.pixels[d_off..d_off + copy_pitch]
                    .copy_from_slice(&src[s_off..s_off + copy_pitch]);
            }
        }
        return;
    }

    let words = copy_pitch / 2;
    for y in 0..lines {
        let s_off = y * src_pitch;
        let d_off = y * dst.pitch;
        for x in 0..words {
            let si = s_off + x * 2;
            let di = d_off + x * 2;
            if si + 1 < src.len() && di + 1 < dst.pixels.len() {
                let val = u16::from_le_bytes([src[si], src[si + 1]]);
                let shifted = if bitshift > 0 {
                    val >> (bitshift as u32)
                } else {
                    val << ((-bitshift) as u32)
                };
                dst.pixels[di..di + 2].copy_from_slice(&shifted.to_le_bytes());
            }
        }
    }
}

/// Copies NV12 semi-planar buffers to 8-bit planar Y/U/V (`Copy420_SP_to_P`).
pub fn copy_420_sp_to_p(
    dst: &mut Picture,
    src_y: &[u8],
    src_uv: &[u8],
    src_pitch: [usize; 2],
    height: usize,
    _cache: &CopyCache,
) {
    if dst.planes.len() < 3 {
        return;
    }
    copy_plane_bytes(&mut dst.planes[0], src_y, src_pitch[0], height, 0);

    let uv_lines = height.div_ceil(2).min(dst.planes[1].lines).min(dst.planes[2].lines);
    let copy_cols = (src_pitch[1] / 2)
        .min(dst.planes[1].pitch)
        .min(dst.planes[2].pitch);

    let (left, right) = dst.planes.split_at_mut(2);
    let dst_u = &mut left[1];
    let dst_v = &mut right[0];

    for y in 0..uv_lines {
        let s_off = y * src_pitch[1];
        let u_off = y * dst_u.pitch;
        let v_off = y * dst_v.pitch;
        for x in 0..copy_cols {
            let si = s_off + x * 2;
            if si + 1 < src_uv.len()
                && u_off + x < dst_u.pixels.len()
                && v_off + x < dst_v.pixels.len()
            {
                dst_u.pixels[u_off + x] = src_uv[si];
                dst_v.pixels[v_off + x] = src_uv[si + 1];
            }
        }
    }
}

/// Copies P010 16-bit semi-planar buffers to 10-bit planar Y/U/V (`Copy420_16_SP_to_P`).
pub fn copy_420_16_sp_to_p(
    dst: &mut Picture,
    src_y: &[u8],
    src_uv: &[u8],
    src_pitch: [usize; 2],
    height: usize,
    bitshift: i32,
    _cache: &CopyCache,
) {
    if dst.planes.len() < 3 {
        return;
    }
    copy_plane_bytes(&mut dst.planes[0], src_y, src_pitch[0], height, bitshift);

    let uv_lines = height.div_ceil(2).min(dst.planes[1].lines).min(dst.planes[2].lines);
    let copy_words = (src_pitch[1] / 4)
        .min(dst.planes[1].pitch / 2)
        .min(dst.planes[2].pitch / 2);

    let (left, right) = dst.planes.split_at_mut(2);
    let dst_u = &mut left[1];
    let dst_v = &mut right[0];

    for y in 0..uv_lines {
        let s_off = y * src_pitch[1];
        let u_off = y * dst_u.pitch;
        let v_off = y * dst_v.pitch;
        for x in 0..copy_words {
            let si = s_off + x * 4;
            let ui = u_off + x * 2;
            let vi = v_off + x * 2;
            if si + 3 < src_uv.len() && ui + 1 < dst_u.pixels.len() && vi + 1 < dst_v.pixels.len()
            {
                let u_raw = u16::from_le_bytes([src_uv[si], src_uv[si + 1]]);
                let v_raw = u16::from_le_bytes([src_uv[si + 2], src_uv[si + 3]]);
                let (u_val, v_val) = if bitshift > 0 {
                    (u_raw >> (bitshift as u32), v_raw >> (bitshift as u32))
                } else if bitshift < 0 {
                    (u_raw << ((-bitshift) as u32), v_raw << ((-bitshift) as u32))
                } else {
                    (u_raw, v_raw)
                };
                dst_u.pixels[ui..ui + 2].copy_from_slice(&u_val.to_le_bytes());
                dst_v.pixels[vi..vi + 2].copy_from_slice(&v_val.to_le_bytes());
            }
        }
    }
}

/// Copies semi-planar NV12/P010 buffers to semi-planar destination (`Copy420_SP_to_SP`).
pub fn copy_420_sp_to_sp(
    dst: &mut Picture,
    src_y: &[u8],
    src_uv: &[u8],
    src_pitch: [usize; 2],
    height: usize,
    _cache: &CopyCache,
) {
    if dst.planes.len() < 2 {
        return;
    }
    copy_plane_bytes(&mut dst.planes[0], src_y, src_pitch[0], height, 0);
    copy_plane_bytes(
        &mut dst.planes[1],
        src_uv,
        src_pitch[1],
        height.div_ceil(2),
        0,
    );
}

/// Copies planar 8-bit I420/YV12 to semi-planar NV12 (`Copy420_P_to_SP`).
pub fn copy_420_p_to_sp(
    dst: &mut Picture,
    src: &Picture,
    height: usize,
) {
    if dst.planes.len() < 2 || src.planes.len() < 3 {
        return;
    }
    copy_plane_bytes(
        &mut dst.planes[0],
        &src.planes[0].pixels,
        src.planes[0].pitch,
        height,
        0,
    );

    let (u_idx, v_idx) = if src.format.chroma == VLC_CODEC_YV12 {
        (2, 1)
    } else {
        (1, 2)
    };
    let src_u = &src.planes[u_idx];
    let src_v = &src.planes[v_idx];
    let dst_uv = &mut dst.planes[1];

    let uv_lines = height.div_ceil(2).min(dst_uv.lines).min(src_u.lines).min(src_v.lines);
    let copy_cols = src_u.pitch.min(src_v.pitch).min(dst_uv.pitch / 2);

    for y in 0..uv_lines {
        let u_off = y * src_u.pitch;
        let v_off = y * src_v.pitch;
        let d_off = y * dst_uv.pitch;
        for x in 0..copy_cols {
            let di = d_off + x * 2;
            if u_off + x < src_u.pixels.len()
                && v_off + x < src_v.pixels.len()
                && di + 1 < dst_uv.pixels.len()
            {
                dst_uv.pixels[di] = src_u.pixels[u_off + x];
                dst_uv.pixels[di + 1] = src_v.pixels[v_off + x];
            }
        }
    }
}

/// Copies planar 10-bit I420_10L to semi-planar P010 (`Copy420_16_P_to_SP` with bitshift).
pub fn copy_420_16_p_to_sp(
    dst: &mut Picture,
    src: &Picture,
    height: usize,
    bitshift: i32,
) {
    if dst.planes.len() < 2 || src.planes.len() < 3 {
        return;
    }
    copy_plane_bytes(
        &mut dst.planes[0],
        &src.planes[0].pixels,
        src.planes[0].pitch,
        height,
        bitshift,
    );

    let src_u = &src.planes[1];
    let src_v = &src.planes[2];
    let dst_uv = &mut dst.planes[1];

    let uv_lines = height.div_ceil(2).min(dst_uv.lines).min(src_u.lines).min(src_v.lines);
    let copy_words = (src_u.pitch / 2).min(src_v.pitch / 2).min(dst_uv.pitch / 4);

    for y in 0..uv_lines {
        let u_off = y * src_u.pitch;
        let v_off = y * src_v.pitch;
        let d_off = y * dst_uv.pitch;
        for x in 0..copy_words {
            let ui = u_off + x * 2;
            let vi = v_off + x * 2;
            let di = d_off + x * 4;
            if ui + 1 < src_u.pixels.len()
                && vi + 1 < src_v.pixels.len()
                && di + 3 < dst_uv.pixels.len()
            {
                let u_raw = u16::from_le_bytes([src_u.pixels[ui], src_u.pixels[ui + 1]]);
                let v_raw = u16::from_le_bytes([src_v.pixels[vi], src_v.pixels[vi + 1]]);
                let (u_val, v_val) = if bitshift > 0 {
                    (u_raw >> (bitshift as u32), v_raw >> (bitshift as u32))
                } else if bitshift < 0 {
                    (u_raw << ((-bitshift) as u32), v_raw << ((-bitshift) as u32))
                } else {
                    (u_raw, v_raw)
                };
                dst_uv.pixels[di..di + 2].copy_from_slice(&u_val.to_le_bytes());
                dst_uv.pixels[di + 2..di + 4].copy_from_slice(&v_val.to_le_bytes());
            }
        }
    }
}

// ============================================================================
// Filter Mode, Sys State & Surface Conversion Logic
// ============================================================================

/// Active surface conversion operation corresponding to `p_filter->ops` in C.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum D3d11SurfaceOps {
    /// `D3D11_YUY2_ops`: D3D11 opaque -> planar `I420`, `YV12`, or `I420_10L`.
    D3d11Yuy2,
    /// `D3D11_NV12_ops`: D3D11 opaque -> semi-planar `NV12` or `P010`.
    D3d11Nv12,
    /// `D3D11_RGBA_ops`: D3D11 opaque RGBA/BGRA -> CPU `RGBA` or `BGRA`.
    D3d11Rgba,
    /// `NV12_D3D11_ops`: CPU planar/semi-planar -> D3D11 opaque GPU surface.
    Nv12D3d11,
}

/// CPU-to-GPU intermediate converter specification (`sys->filter` in `CreateCPUtoGPUFilter`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CpuToGpuConverter {
    pub src_chroma: VlcFourcc,
    pub dst_chroma: VlcFourcc,
}

impl CpuToGpuConverter {
    pub fn convert(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        let h = src.format.height as usize;
        match (self.src_chroma, self.dst_chroma) {
            (s, d) if (s == VLC_CODEC_I420 || s == VLC_CODEC_YV12) && d == VLC_CODEC_NV12 => {
                copy_420_p_to_sp(dst, src, h);
                Ok(())
            }
            (s, d) if s == VLC_CODEC_I420_10L && d == VLC_CODEC_P010 => {
                copy_420_16_p_to_sp(dst, src, h, -6);
                Ok(())
            }
            _ => Err(VlcError::Unsupported(format!(
                "unsupported CPU-to-GPU conversion {} -> {}",
                self.src_chroma, self.dst_chroma
            ))),
        }
    }
}

/// Internal filter state (`filter_sys_t`).
#[derive(Debug)]
pub struct FilterSys {
    pub cache: CopyCache,
    pub staging: Option<Arc<Mutex<D3d11Texture2D>>>,
    pub staging_lock: Mutex<()>,
    pub proc_out_texture: Option<Arc<Mutex<D3d11Texture2D>>>,
    pub processor_output: Option<D3d11VideoProcessorOutputView>,
    pub d3d_proc: D3d11Processor,
    pub d3d_dev: Arc<D3d11Device>,
    pub filter: Option<CpuToGpuConverter>,
    pub staging_pic: Option<Picture>,
}

/// D3D11 surface converter instance (`filter_t` + `filter_sys_t`).
#[derive(Debug)]
pub struct D3d11SurfaceFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx_in: Option<D3d11VideoContext>,
    pub vctx_out: Option<D3d11VideoContext>,
    pub ops: D3d11SurfaceOps,
    pub sys: FilterSys,
}

/// `SetupProcessor`: configures a D3D11 VideoProcessor to convert `src_format` -> `dst_format`.
fn setup_processor(
    sys: &mut FilterSys,
    src_format: DxgiFormat,
    dst_format: DxgiFormat,
) -> VlcResult<()> {
    let _dev_guard = sys.d3d_dev.lock();

    if !sys.d3d_dev.caps.allow_video_processor {
        sys.d3d_proc.release();
        return Err(VlcError::Unsupported("video processor unavailable".into()));
    }

    let std_in = sys
        .d3d_dev
        .supports_format(src_format, D3D11_FORMAT_SUPPORT_SHADER_LOAD);
    let std_out = sys
        .d3d_dev
        .supports_format(dst_format, D3D11_FORMAT_SUPPORT_VIDEO_PROCESSOR_OUTPUT);

    if !std_in || !std_out {
        sys.d3d_proc.release();
        return Err(VlcError::Unsupported(format!(
            "processor format {} -> {} not supported",
            dxgi_format_to_str(src_format),
            dxgi_format_to_str(dst_format),
        )));
    }

    let proc_out_tex = sys
        .proc_out_texture
        .as_ref()
        .ok_or_else(|| VlcError::Generic("missing processor output texture".into()))?;

    sys.d3d_proc = D3d11Processor {
        enumerator_active: true,
        video_processor_active: true,
        src_format,
        dst_format,
        frame_format: D3d11VideoFrameFormat::Progressive,
        caps: D3d11VideoProcessorCaps {
            rate_conversion_caps_count: 1,
        },
    };
    sys.processor_output = Some(D3d11VideoProcessorOutputView {
        texture: Arc::clone(proc_out_tex),
    });

    Ok(())
}

/// `can_map`: verifies whether a staging texture can be mapped for CPU read.
fn can_map(staging: &Arc<Mutex<D3d11Texture2D>>) -> bool {
    let guard = staging
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.mappable
}

/// `assert_staging`: allocates staging texture (and intermediate VideoProcessor if needed).
fn assert_staging(
    fmt_in: &VideoFormat,
    sys: &mut FilterSys,
    format: DxgiFormat,
    cpu_chroma: VlcFourcc,
) -> VlcResult<()> {
    if sys.staging.is_some() {
        return Ok(());
    }

    let mut tex_desc = D3d11Texture2dDesc {
        width: fmt_in.width,
        height: fmt_in.height,
        format,
        mip_levels: 1,
        sample_count: 1,
        misc_flags: 0,
        array_size: 1,
        usage: D3d11Usage::Staging,
        cpu_access_flags: D3D11_CPU_ACCESS_READ,
        bind_flags: 0,
    };

    let mut direct_ok = false;
    if dxgi_format_fourcc(tex_desc.format) == Some(cpu_chroma) {
        if let Ok(staging) = sys.d3d_dev.create_texture_2d(tex_desc) {
            if can_map(&staging) {
                sys.staging = Some(staging);
                direct_ok = true;
            }
        }
    }

    if !direct_ok {
        let support_flags =
            D3D11_FORMAT_SUPPORT_SHADER_LOAD | D3D11_FORMAT_SUPPORT_VIDEO_PROCESSOR_OUTPUT;
        let new_fmt = find_d3d11_format(
            &sys.d3d_dev,
            Some(cpu_chroma),
            DXGI_RGB_FORMAT | DXGI_YUV_FORMAT,
            0,
            0,
            0,
            -1,
            DXGI_CHROMA_CPU,
            support_flags,
        );

        let mut converted_ok = false;
        if let Some(new_fmt) = new_fmt {
            if tex_desc.format != new_fmt.format_texture {
                let src_format = tex_desc.format;
                tex_desc.format = new_fmt.format_texture;
                let staging = sys.d3d_dev.create_texture_2d(tex_desc)?;

                let mut proc_desc = tex_desc;
                proc_desc.usage = D3d11Usage::Default;
                proc_desc.cpu_access_flags = 0;
                proc_desc.bind_flags |= D3D11_BIND_RENDER_TARGET;
                let proc_out = sys.d3d_dev.create_texture_2d(proc_desc)?;

                if can_map(&staging) {
                    sys.staging = Some(staging);
                    sys.proc_out_texture = Some(proc_out);
                    if let Err(err) = setup_processor(sys, src_format, new_fmt.format_texture) {
                        sys.proc_out_texture = None;
                        sys.staging = None;
                        return Err(err);
                    }
                    converted_ok = true;
                } else {
                    return Err(VlcError::Generic(format!(
                        "Failed to map intermediate staging texture {}",
                        dxgi_format_to_str(tex_desc.format)
                    )));
                }
            }
        }
        if !converted_ok {
            return Err(VlcError::Generic(format!(
                "Failed to create a {} staging texture to extract surface pixels",
                dxgi_format_to_str(tex_desc.format)
            )));
        }
    }

    Ok(())
}

/// `AllocateCPUtoGPUTexture`: allocates a GPU-backed picture for CPU->GPU staging or output.
fn allocate_cpu_to_gpu_texture(
    fmt_out: &VideoFormat,
    vctx_out: D3d11VideoContext,
    d3d_dev: &D3d11Device,
) -> VlcResult<Picture> {
    let cfg = d3d11_render_format(vctx_out.format, vctx_out.secondary, false).ok_or_else(|| {
        VlcError::Unsupported(format!("no render format for {}", vctx_out.format))
    })?;

    let mut fmt_staging = *fmt_out;
    fmt_staging.chroma = cfg.fourcc;

    let tex_desc = D3d11Texture2dDesc {
        width: fmt_staging.width,
        height: fmt_staging.height,
        format: cfg.format_texture,
        mip_levels: 1,
        array_size: 1,
        sample_count: 1,
        usage: D3d11Usage::Dynamic,
        bind_flags: D3D11_BIND_RENDER_TARGET,
        cpu_access_flags: D3D11_CPU_ACCESS_WRITE,
        misc_flags: 0,
    };
    let texture = d3d_dev.create_texture_2d(tex_desc)?;
    {
        let mut guard = texture
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.has_shader_resource_view = true;
    }

    let mut picsys = PictureSysD3d11::default();
    picsys.textures[KNOWN_DXGI_INDEX] = Some(texture);

    Ok(Picture {
        format: fmt_staging,
        planes: Vec::new(),
        context: Some(D3d11PicContext {
            vctx: Some(vctx_out),
            picsys,
        }),
        pts: VLC_TICK_INVALID,
        dts: VLC_TICK_INVALID,
    })
}

impl D3d11SurfaceFilter {
    /// Opens a GPU-to-CPU converter (`D3D11OpenConverter`).
    pub fn open_converter(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        vctx_in: D3d11VideoContext,
        d3d_dev: Arc<D3d11Device>,
    ) -> VlcResult<Self> {
        if !is_d3d11_opaque(fmt_in.chroma) {
            return Err(VlcError::Unsupported(format!(
                "input chroma {} is not D3D11 opaque",
                fmt_in.chroma
            )));
        }
        if vctx_in.format == DxgiFormat::Unknown {
            return Err(VlcError::InvalidArg("missing D3D11 video context format".into()));
        }
        if fmt_in.visible_height != fmt_out.visible_height || fmt_in.width != fmt_out.width {
            return Err(VlcError::InvalidArg(
                "input/output dimensions mismatch".into(),
            ));
        }

        let mut pixel_bytes: u32 = 1;
        let (ops, cpu_chroma) = match fmt_out.chroma {
            c if c == VLC_CODEC_I420 || c == VLC_CODEC_YV12 => {
                if fmt_in.chroma != VLC_CODEC_D3D11_OPAQUE {
                    return Err(VlcError::Unsupported(
                        "I420/YV12 output requires VLC_CODEC_D3D11_OPAQUE input".into(),
                    ));
                }
                (D3d11SurfaceOps::D3d11Yuy2, VLC_CODEC_NV12)
            }
            c if c == VLC_CODEC_I420_10L => {
                if fmt_in.chroma != VLC_CODEC_D3D11_OPAQUE_10B {
                    return Err(VlcError::Unsupported(
                        "I420_10L output requires VLC_CODEC_D3D11_OPAQUE_10B input".into(),
                    ));
                }
                pixel_bytes = 2;
                (D3d11SurfaceOps::D3d11Yuy2, VLC_CODEC_P010)
            }
            c if c == VLC_CODEC_NV12 => {
                if fmt_in.chroma != VLC_CODEC_D3D11_OPAQUE {
                    return Err(VlcError::Unsupported(
                        "NV12 output requires VLC_CODEC_D3D11_OPAQUE input".into(),
                    ));
                }
                (D3d11SurfaceOps::D3d11Nv12, VLC_CODEC_NV12)
            }
            c if c == VLC_CODEC_P010 => {
                if fmt_in.chroma != VLC_CODEC_D3D11_OPAQUE_10B {
                    return Err(VlcError::Unsupported(
                        "P010 output requires VLC_CODEC_D3D11_OPAQUE_10B input".into(),
                    ));
                }
                pixel_bytes = 2;
                (D3d11SurfaceOps::D3d11Nv12, VLC_CODEC_P010)
            }
            c if c == VLC_CODEC_RGBA => {
                if fmt_in.chroma != VLC_CODEC_D3D11_OPAQUE_RGBA {
                    return Err(VlcError::Unsupported(
                        "RGBA output requires VLC_CODEC_D3D11_OPAQUE_RGBA input".into(),
                    ));
                }
                (D3d11SurfaceOps::D3d11Rgba, VLC_CODEC_RGBA)
            }
            c if c == VLC_CODEC_BGRA => {
                if fmt_in.chroma != VLC_CODEC_D3D11_OPAQUE_BGRA {
                    return Err(VlcError::Unsupported(
                        "BGRA output requires VLC_CODEC_D3D11_OPAQUE_BGRA input".into(),
                    ));
                }
                (D3d11SurfaceOps::D3d11Rgba, VLC_CODEC_BGRA)
            }
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported converter output chroma {other}"
                )));
            }
        };

        let mut sys = FilterSys {
            cache: CopyCache::default(),
            staging: None,
            staging_lock: Mutex::new(()),
            proc_out_texture: None,
            processor_output: None,
            d3d_proc: D3d11Processor::default(),
            d3d_dev,
            filter: None,
            staging_pic: None,
        };

        assert_staging(&fmt_in, &mut sys, vctx_in.format, cpu_chroma)?;
        copy_init_cache(&mut sys.cache, fmt_in.width.saturating_mul(pixel_bytes))?;

        Ok(Self {
            fmt_in,
            fmt_out,
            vctx_in: Some(vctx_in),
            vctx_out: None,
            ops,
            sys,
        })
    }

    /// Opens a CPU-to-GPU converter (`D3D11OpenCPUConverter`).
    pub fn open_cpu_converter(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        d3d_dev: Arc<D3d11Device>,
    ) -> VlcResult<Self> {
        if fmt_out.chroma != VLC_CODEC_D3D11_OPAQUE
            && fmt_out.chroma != VLC_CODEC_D3D11_OPAQUE_10B
        {
            return Err(VlcError::Unsupported(format!(
                "unsupported CPU converter output chroma {}",
                fmt_out.chroma
            )));
        }
        if fmt_in.height != fmt_out.height || fmt_in.width != fmt_out.width {
            return Err(VlcError::InvalidArg(
                "input/output dimensions mismatch".into(),
            ));
        }

        let vctx_fmt = match fmt_in.chroma {
            c if c == VLC_CODEC_I420 || c == VLC_CODEC_YV12 || c == VLC_CODEC_NV12 => {
                DxgiFormat::Nv12
            }
            c if c == VLC_CODEC_I420_10L || c == VLC_CODEC_P010 => DxgiFormat::P010,
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported CPU converter input chroma {other}"
                )));
            }
        };

        let vctx_out = D3d11VideoContext {
            format: vctx_fmt,
            secondary: DxgiFormat::Unknown,
        };
        let d3d_fourcc = dxgi_format_fourcc(vctx_fmt).ok_or_else(|| {
            VlcError::Generic("missing fourcc for video context format".into())
        })?;

        let (staging_pic, converter) = if fmt_in.chroma != d3d_fourcc {
            let pic = allocate_cpu_to_gpu_texture(&fmt_out, vctx_out, &d3d_dev)?;
            let conv = CpuToGpuConverter {
                src_chroma: fmt_in.chroma,
                dst_chroma: d3d_fourcc,
            };
            (Some(pic), Some(conv))
        } else {
            (None, None)
        };

        Ok(Self {
            fmt_in,
            fmt_out,
            vctx_in: None,
            vctx_out: Some(vctx_out),
            ops: D3d11SurfaceOps::Nv12D3d11,
            sys: FilterSys {
                cache: CopyCache::default(),
                staging: None,
                staging_lock: Mutex::new(()),
                proc_out_texture: None,
                processor_output: None,
                d3d_proc: D3d11Processor::default(),
                d3d_dev,
                filter: converter,
                staging_pic,
            },
        })
    }

    /// Converts a picture into a pre-allocated destination picture (`D3D11_YUY2`, `D3D11_NV12`, `D3D11_RGBA`, `NV12_D3D11`).
    pub fn convert(&mut self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        match self.ops {
            D3d11SurfaceOps::D3d11Yuy2 => self.d3d11_yuy2(src, dst),
            D3d11SurfaceOps::D3d11Nv12 => self.d3d11_nv12(src, dst),
            D3d11SurfaceOps::D3d11Rgba => self.d3d11_rgba(src, dst),
            D3d11SurfaceOps::Nv12D3d11 => self.nv12_d3d11(src, dst),
        }
    }

    /// Allocates and populates a new GPU picture (`NV12_D3D11_Filter`).
    pub fn filter_cpu_to_gpu(&mut self, src: &Picture) -> VlcResult<Picture> {
        if self.ops != D3d11SurfaceOps::Nv12D3d11 {
            return Err(VlcError::InvalidArg(
                "filter_cpu_to_gpu requires CPU-to-GPU converter mode".into(),
            ));
        }
        let vctx_out = self
            .vctx_out
            .ok_or_else(|| VlcError::Generic("missing output video context".into()))?;
        let mut out_pic = allocate_cpu_to_gpu_texture(&self.fmt_out, vctx_out, &self.sys.d3d_dev)?;
        self.nv12_d3d11(src, &mut out_pic)?;
        out_pic.copy_properties_from(src);
        Ok(out_pic)
    }

    fn prepare_staging_bytes(
        &self,
        src: &Picture,
    ) -> VlcResult<(DxgiFormat, u32, usize, Vec<u8>)> {
        let p_sys = src
            .active_d3d11_sys()
            .ok_or_else(|| VlcError::InvalidArg("missing source D3D11 context".into()))?;
        let mut src_slice = p_sys.slice_index;
        let mut src_resource = p_sys.textures[KNOWN_DXGI_INDEX]
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("missing source D3D11 texture".into()))?;

        if self.sys.d3d_proc.enumerator_active {
            let output_view = self
                .sys
                .processor_output
                .as_ref()
                .ok_or_else(|| VlcError::Generic("missing processor output view".into()))?;
            self.sys.d3d_dev.video_processor_blt(
                &self.sys.d3d_proc,
                output_view,
                src_resource,
                src_slice,
            )?;
            src_resource = self
                .sys
                .proc_out_texture
                .as_ref()
                .ok_or_else(|| VlcError::Generic("missing procOutTexture".into()))?;
            src_slice = 0;
        }

        let staging = self
            .sys
            .staging
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing staging texture".into()))?;

        self.sys.d3d_dev.copy_subresource_region(
            staging,
            0,
            0,
            0,
            src_resource,
            src_slice,
            None,
        )?;

        let guard = staging
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !guard.mappable {
            return Err(VlcError::Generic("Failed to map source surface".into()));
        }
        let desc = guard.desc;
        let pitch = guard.pitch;
        let data = guard.slice_data(0)?.to_vec();
        Ok((desc.format, desc.height, pitch, data))
    }

    /// `D3D11_YUY2`: downloads D3D11 NV12/P010 texture to planar I420 / YV12 / I420_10L.
    pub fn d3d11_yuy2(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        let _lock = self
            .sys
            .staging_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let (fmt, desc_height, row_pitch, data) = self.prepare_staging_bytes(src)?;

        if dst.format.chroma == VLC_CODEC_I420 {
            dst.swap_uv();
        }

        let copy_height =
            (desc_height).min(src.format.y_offset + src.format.visible_height) as usize;
        let y_bytes = row_pitch * desc_height as usize;

        match fmt {
            DxgiFormat::Nv12 => {
                let (src_y, src_uv) = data.split_at(y_bytes.min(data.len()));
                copy_420_sp_to_p(
                    dst,
                    src_y,
                    src_uv,
                    [row_pitch, row_pitch],
                    copy_height,
                    &self.sys.cache,
                );
                dst.swap_uv();
            }
            DxgiFormat::P010 => {
                let (src_y, src_uv) = data.split_at(y_bytes.min(data.len()));
                copy_420_16_sp_to_p(
                    dst,
                    src_y,
                    src_uv,
                    [row_pitch, row_pitch],
                    copy_height,
                    6,
                    &self.sys.cache,
                );
                dst.swap_uv();
            }
            other => {
                return Err(VlcError::Unsupported(format!(
                    "Unsupported D3D11VA conversion from {other} to YV12"
                )));
            }
        }

        if dst.format.chroma == VLC_CODEC_I420 || dst.format.chroma == VLC_CODEC_I420_10L {
            dst.swap_uv();
        }

        Ok(())
    }

    /// `D3D11_NV12`: downloads D3D11 NV12/P010 texture to CPU NV12/P010 picture.
    pub fn d3d11_nv12(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        let _lock = self
            .sys
            .staging_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let (fmt, desc_height, row_pitch, data) = self.prepare_staging_bytes(src)?;
        let copy_height =
            (desc_height).min(src.format.y_offset + src.format.visible_height) as usize;
        let y_bytes = row_pitch * desc_height as usize;

        match fmt {
            DxgiFormat::Nv12 | DxgiFormat::P010 => {
                let (src_y, src_uv) = data.split_at(y_bytes.min(data.len()));
                copy_420_sp_to_sp(
                    dst,
                    src_y,
                    src_uv,
                    [row_pitch, row_pitch],
                    copy_height,
                    &self.sys.cache,
                );
                Ok(())
            }
            other => Err(VlcError::Unsupported(format!(
                "Unsupported D3D11VA conversion from {other} to NV12"
            ))),
        }
    }

    /// `D3D11_RGBA`: downloads D3D11 RGBA/BGRA texture to CPU RGBA/BGRA picture.
    pub fn d3d11_rgba(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        let _lock = self
            .sys
            .staging_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let p_sys = src
            .active_d3d11_sys()
            .ok_or_else(|| VlcError::InvalidArg("missing source D3D11 context".into()))?;
        let src_resource = p_sys.textures[KNOWN_DXGI_INDEX]
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("missing source D3D11 texture".into()))?;
        let staging = self
            .sys
            .staging
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing staging texture".into()))?;

        self.sys.d3d_dev.copy_subresource_region(
            staging,
            0,
            0,
            0,
            src_resource,
            p_sys.slice_index,
            None,
        )?;

        let guard = staging
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !guard.mappable {
            return Err(VlcError::Generic("Failed to map source surface".into()));
        }
        let desc_height = guard.desc.height as usize;
        let row_pitch = guard.pitch;
        let data = guard.slice_data(0)?;

        if let Some(dst_plane) = dst.planes.get_mut(0) {
            plane_copy_pixels(dst_plane, data, row_pitch, desc_height);
        }

        Ok(())
    }

    /// `NV12_D3D11`: uploads CPU picture to D3D11 GPU surface (via staging conversion if needed).
    pub fn nv12_d3d11(&mut self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        let (dst_tex, dst_slice) = {
            let p_sys = dst
                .active_d3d11_sys()
                .ok_or_else(|| VlcError::InvalidArg("missing destination D3D11 context".into()))?;
            let tex = p_sys.textures[KNOWN_DXGI_INDEX]
                .as_ref()
                .ok_or_else(|| VlcError::InvalidArg("missing destination D3D11 texture".into()))?;
            (Arc::clone(tex), p_sys.slice_index)
        };

        {
            let _dev_guard = self.sys.d3d_dev.lock();

            if self.sys.filter.is_none() {
                let (pitch, mapped_len) = {
                    let guard = dst_tex
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    if !guard.mappable {
                        return Err(VlcError::Generic("Failed to map destination surface".into()));
                    }
                    (guard.pitch, guard.slice_data(dst_slice as usize)?.len())
                };

                dst.update_planes(&vec![0u8; mapped_len], pitch)?;
                if dst.format.chroma == VLC_CODEC_I420 {
                    dst.swap_uv();
                }

                let dst_ctx = dst.context.take();
                let copy_res = dst.copy_pixels_from(src);
                dst.context = dst_ctx;
                copy_res?;

                let mut guard = dst_tex
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let slice = guard.slice_data_mut(dst_slice as usize)?;
                let mut offset = 0usize;
                for plane in &dst.planes {
                    let n = plane.pixels.len().min(slice.len().saturating_sub(offset));
                    slice[offset..offset + n].copy_from_slice(&plane.pixels[..n]);
                    offset += n;
                }
            } else {
                let converter = self
                    .sys
                    .filter
                    .ok_or_else(|| VlcError::Generic("missing CPU-to-GPU converter".into()))?;
                let staging_pic = self
                    .sys
                    .staging_pic
                    .as_mut()
                    .ok_or_else(|| VlcError::Generic("missing staging_pic".into()))?;

                let staging_tex = {
                    let p_staging_sys = staging_pic
                        .active_d3d11_sys()
                        .ok_or_else(|| VlcError::Generic("missing staging D3D11 sys".into()))?;
                    Arc::clone(
                        p_staging_sys.textures[KNOWN_DXGI_INDEX]
                            .as_ref()
                            .ok_or_else(|| VlcError::Generic("missing staging texture".into()))?,
                    )
                };

                let (pitch, mapped_len) = {
                    let guard = staging_tex
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    if !guard.mappable {
                        return Err(VlcError::Generic("Failed to map staging surface".into()));
                    }
                    (guard.pitch, guard.slice_data(0)?.len())
                };

                staging_pic.update_planes(&vec![0u8; mapped_len], pitch)?;
                if staging_pic.format.chroma == VLC_CODEC_I420 {
                    staging_pic.swap_uv();
                }

                let staging_ctx = staging_pic.context.take();
                let conv_res = converter.convert(src, staging_pic);
                staging_pic.context = staging_ctx;
                conv_res?;

                {
                    let mut guard = staging_tex
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let slice = guard.slice_data_mut(0)?;
                    let mut offset = 0usize;
                    for plane in &staging_pic.planes {
                        let n = plane.pixels.len().min(slice.len().saturating_sub(offset));
                        slice[offset..offset + n].copy_from_slice(&plane.pixels[..n]);
                        offset += n;
                    }
                }

                let copy_box = D3d11Box {
                    left: 0,
                    top: 0,
                    front: 0,
                    right: dst.format.width,
                    bottom: dst.format.height,
                    back: 1,
                };
                self.sys.d3d_dev.copy_subresource_region(
                    &dst_tex,
                    dst_slice,
                    0,
                    0,
                    &staging_tex,
                    0,
                    Some(copy_box),
                )?;
            }
        }

        // Stop pretending this is a CPU picture.
        dst.format.chroma = self.fmt_out.chroma;
        dst.planes.clear();
        Ok(())
    }

    /// Releases converter resources (`D3D11CloseConverter` / `D3D11CloseCPUConverter`).
    pub fn close(&mut self) {
        self.sys.proc_out_texture = None;
        self.sys.processor_output = None;
        self.sys.d3d_proc.release();
        copy_clean_cache(&mut self.sys.cache);
        self.sys.staging = None;
        self.sys.filter = None;
        self.sys.staging_pic = None;
        self.vctx_out = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_converter_validates_opaque_dimensions_and_chromas() {
        let dev = Arc::new(D3d11Device::default());
        let vctx = D3d11VideoContext {
            format: DxgiFormat::Nv12,
            secondary: DxgiFormat::Unknown,
        };

        // Non-opaque input must fail.
        let bad_in = VideoFormat::new(VLC_CODEC_NV12, 16, 16);
        let out_i420 = VideoFormat::new(VLC_CODEC_I420, 16, 16);
        assert!(D3d11SurfaceFilter::open_converter(bad_in, out_i420, vctx, Arc::clone(&dev)).is_err());

        // Dimension mismatch must fail.
        let ok_in = VideoFormat::new(VLC_CODEC_D3D11_OPAQUE, 16, 16);
        let bad_out_dim = VideoFormat::new(VLC_CODEC_I420, 32, 16);
        assert!(D3d11SurfaceFilter::open_converter(ok_in, bad_out_dim, vctx, Arc::clone(&dev)).is_err());

        // Valid D3D11_OPAQUE -> I420 and D3D11_OPAQUE_10B -> I420_10L.
        let mut conv8 =
            D3d11SurfaceFilter::open_converter(ok_in, out_i420, vctx, Arc::clone(&dev)).unwrap();
        assert_eq!(conv8.ops, D3d11SurfaceOps::D3d11Yuy2);
        conv8.close();

        let ok_in_10 = VideoFormat::new(VLC_CODEC_D3D11_OPAQUE_10B, 16, 16);
        let out_10 = VideoFormat::new(VLC_CODEC_I420_10L, 16, 16);
        let vctx10 = D3d11VideoContext {
            format: DxgiFormat::P010,
            secondary: DxgiFormat::Unknown,
        };
        let mut conv10 =
            D3d11SurfaceFilter::open_converter(ok_in_10, out_10, vctx10, dev).unwrap();
        assert_eq!(conv10.ops, D3d11SurfaceOps::D3d11Yuy2);
        conv10.close();
    }

    #[test]
    fn cpu_i420_roundtrip_to_d3d11_and_back_to_yv12() {
        let dev = Arc::new(D3d11Device::default());
        let w = 4u32;
        let h = 4u32;

        let fmt_i420 = VideoFormat::new(VLC_CODEC_I420, w, h);
        let fmt_d3d = VideoFormat::new(VLC_CODEC_D3D11_OPAQUE, w, h);
        let mut src_pic = Picture::new_cpu(fmt_i420).unwrap();
        src_pic.pts = vlc_tick_from_ms(42);
        src_pic.planes[0].pixels.fill(0x55);
        src_pic.planes[1].pixels.fill(0x22); // U
        src_pic.planes[2].pixels.fill(0x88); // V

        // Upload I420 -> D3D11_OPAQUE (uses CpuToGpuConverter I420 -> NV12 + CopySubresourceRegion).
        let mut up = D3d11SurfaceFilter::open_cpu_converter(fmt_i420, fmt_d3d, Arc::clone(&dev)).unwrap();
        let gpu_pic = up.filter_cpu_to_gpu(&src_pic).unwrap();
        assert_eq!(gpu_pic.format.chroma, VLC_CODEC_D3D11_OPAQUE);
        assert!(gpu_pic.planes.is_empty());
        assert_eq!(gpu_pic.pts, vlc_tick_from_ms(42));

        // Download D3D11_OPAQUE -> YV12 (where p[1] = V and p[2] = U).
        let fmt_yv12 = VideoFormat::new(VLC_CODEC_YV12, w, h);
        let vctx_in = gpu_pic.context.as_ref().unwrap().vctx.unwrap();
        let mut down = D3d11SurfaceFilter::open_converter(fmt_d3d, fmt_yv12, vctx_in, dev).unwrap();
        let mut out_yv12 = Picture::new_cpu(fmt_yv12).unwrap();
        down.convert(&gpu_pic, &mut out_yv12).unwrap();

        assert!(out_yv12.planes[0].pixels.iter().all(|&b| b == 0x55));
        assert!(out_yv12.planes[1].pixels.iter().all(|&b| b == 0x88));
        assert!(out_yv12.planes[2].pixels.iter().all(|&b| b == 0x22));

        up.close();
        down.close();
    }

    #[test]
    fn p010_to_i420_10l_shifts_6_bits_faithfully() {
        let dev = Arc::new(D3d11Device::default());
        let w = 2u32;
        let h = 2u32;
        let fmt_d3d10 = VideoFormat::new(VLC_CODEC_D3D11_OPAQUE_10B, w, h);
        let fmt_10l = VideoFormat::new(VLC_CODEC_I420_10L, w, h);

        let mut src_10l = Picture::new_cpu(fmt_10l).unwrap();
        for chunk in src_10l.planes[0].pixels.chunks_exact_mut(2) {
            chunk.copy_from_slice(&0x02AAu16.to_le_bytes());
        }
        src_10l.planes[1].pixels[..2].copy_from_slice(&0x0155u16.to_le_bytes());
        src_10l.planes[2].pixels[..2].copy_from_slice(&0x0333u16.to_le_bytes());

        let mut up = D3d11SurfaceFilter::open_cpu_converter(fmt_10l, fmt_d3d10, Arc::clone(&dev)).unwrap();
        let gpu_pic = up.filter_cpu_to_gpu(&src_10l).unwrap();

        let vctx_in = gpu_pic.context.as_ref().unwrap().vctx.unwrap();
        let mut down = D3d11SurfaceFilter::open_converter(fmt_d3d10, fmt_10l, vctx_in, dev).unwrap();
        let mut dst_10l = Picture::new_cpu(fmt_10l).unwrap();
        down.convert(&gpu_pic, &mut dst_10l).unwrap();

        assert_eq!(u16::from_le_bytes([dst_10l.planes[0].pixels[0], dst_10l.planes[0].pixels[1]]), 0x02AA);
        assert_eq!(u16::from_le_bytes([dst_10l.planes[1].pixels[0], dst_10l.planes[1].pixels[1]]), 0x0155);
        assert_eq!(u16::from_le_bytes([dst_10l.planes[2].pixels[0], dst_10l.planes[2].pixels[1]]), 0x0333);
    }

    #[test]
    fn processor_fallback_converts_ayuv_to_nv12_and_rgba_direct_copy_works() {
        let dev = Arc::new(D3d11Device::default());

        // AYUV source -> NV12 CPU output triggers SetupProcessor + VideoProcessorBlt.
        let tex = dev
            .create_texture_2d(D3d11Texture2dDesc {
                width: 2,
                height: 2,
                array_size: 1,
                mip_levels: 1,
                sample_count: 1,
                format: DxgiFormat::Ayuv,
                usage: D3d11Usage::Default,
                ..Default::default()
            })
            .unwrap();
        {
            let mut g = tex.lock().unwrap();
            // Packed V, U, Y, A per pixel.
            for px in g.slices[0].chunks_exact_mut(4) {
                px.copy_from_slice(&[0x90, 0x40, 0x70, 0xFF]);
            }
        }
        let mut picsys = PictureSysD3d11::default();
        picsys.textures[KNOWN_DXGI_INDEX] = Some(tex);
        let src_gpu = Picture {
            format: VideoFormat::new(VLC_CODEC_D3D11_OPAQUE, 2, 2),
            planes: Vec::new(),
            context: Some(D3d11PicContext {
                vctx: Some(D3d11VideoContext {
                    format: DxgiFormat::Ayuv,
                    secondary: DxgiFormat::Unknown,
                }),
                picsys,
            }),
            ..Default::default()
        };

        let fmt_nv12 = VideoFormat::new(VLC_CODEC_NV12, 2, 2);
        let mut conv = D3d11SurfaceFilter::open_converter(
            src_gpu.format,
            fmt_nv12,
            D3d11VideoContext {
                format: DxgiFormat::Ayuv,
                secondary: DxgiFormat::Unknown,
            },
            Arc::clone(&dev),
        )
        .unwrap();
        assert!(conv.sys.d3d_proc.video_processor_active);

        let mut dst_nv12 = Picture::new_cpu(fmt_nv12).unwrap();
        conv.convert(&src_gpu, &mut dst_nv12).unwrap();
        assert!(dst_nv12.planes[0].pixels.iter().all(|&b| b == 0x70));
        assert_eq!(dst_nv12.planes[1].pixels, vec![0x40, 0x90]);

        // D3D11_OPAQUE_RGBA -> RGBA direct staging copy.
        let rgba_tex = dev
            .create_texture_2d(D3d11Texture2dDesc {
                width: 2,
                height: 2,
                array_size: 1,
                mip_levels: 1,
                sample_count: 1,
                format: DxgiFormat::R8G8B8A8Unorm,
                usage: D3d11Usage::Default,
                ..Default::default()
            })
            .unwrap();
        {
            let mut g = rgba_tex.lock().unwrap();
            g.slices[0][..4].copy_from_slice(&[10, 20, 30, 255]);
        }
        let mut rgba_sys = PictureSysD3d11::default();
        rgba_sys.textures[KNOWN_DXGI_INDEX] = Some(rgba_tex);
        let rgba_gpu = Picture {
            format: VideoFormat::new(VLC_CODEC_D3D11_OPAQUE_RGBA, 2, 2),
            planes: Vec::new(),
            context: Some(D3d11PicContext {
                vctx: Some(D3d11VideoContext {
                    format: DxgiFormat::R8G8B8A8Unorm,
                    secondary: DxgiFormat::Unknown,
                }),
                picsys: rgba_sys,
            }),
            ..Default::default()
        };
        let fmt_rgba = VideoFormat::new(VLC_CODEC_RGBA, 2, 2);
        let mut rgba_conv = D3d11SurfaceFilter::open_converter(
            rgba_gpu.format,
            fmt_rgba,
            D3d11VideoContext {
                format: DxgiFormat::R8G8B8A8Unorm,
                secondary: DxgiFormat::Unknown,
            },
            dev,
        )
        .unwrap();
        let mut dst_rgba = Picture::new_cpu(fmt_rgba).unwrap();
        rgba_conv.convert(&rgba_gpu, &mut dst_rgba).unwrap();
        assert_eq!(&dst_rgba.planes[0].pixels[..4], &[10, 20, 30, 255]);
    }
}
