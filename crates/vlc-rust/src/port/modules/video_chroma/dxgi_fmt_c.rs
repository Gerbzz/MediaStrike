//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/dxgi_fmt.c`
//! (and matching declarations from `modules/video_chroma/dxgi_fmt.h`).
//!
//! Upstream copyright & license:
//! Copyright © 2015 VLC authors, VideoLAN and VideoLabs
//! Authors: Steve Lhomme <robux4@gmail.com>
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use crate::prelude::*;

/// PCI vendor ID for AMD / ATI.
pub const GPU_MANUFACTURER_AMD: u32 = 0x1002;
/// PCI vendor ID for NVIDIA.
pub const GPU_MANUFACTURER_NVIDIA: u32 = 0x10DE;
/// PCI vendor ID for VIA.
pub const GPU_MANUFACTURER_VIA: u32 = 0x1106;
/// PCI vendor ID for Intel.
pub const GPU_MANUFACTURER_INTEL: u32 = 0x8086;
/// PCI vendor ID for S3 Graphics.
pub const GPU_MANUFACTURER_S3: u32 = 0x5333;
/// PCI vendor ID for Qualcomm.
pub const GPU_MANUFACTURER_QUALCOMM: u32 = 0x4D4F_4351;
/// PCI vendor ID for Microsoft Basic Render Driver.
pub const GPU_MANUFACTURER_MICROSOFT: u32 = 0x1414;
/// PCI vendor ID for Moore Threads.
pub const GPU_MANUFACTURER_MTGPU: u32 = 0x1ED5;

/// Maximum number of shader resource views per D3D format.
pub const DXGI_MAX_SHADER_VIEW: usize = 4;
/// Maximum number of render target views (for NV12/P010 Y and UV rendered separately).
pub const DXGI_MAX_RENDER_TARGET: usize = 2;

/// Format classification flag: RGB format.
pub const DXGI_RGB_FORMAT: u32 = 1 << 0;
/// Format classification flag: YUV format.
pub const DXGI_YUV_FORMAT: u32 = 1 << 1;

/// Chroma conversion path flag: CPU.
pub const DXGI_CHROMA_CPU: u32 = 1;
/// Chroma conversion path flag: GPU.
pub const DXGI_CHROMA_GPU: u32 = 2;

// Upstream `vlc_fourcc.h` codec/chroma constants referenced by `dxgi_fmt.c`.
pub const VLC_CODEC_NONE: VlcFourcc = VlcFourcc(0);
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_VUYA: VlcFourcc = VlcFourcc::from_bytes(*b"VUYA");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_BGR565LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL16");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");
pub const VLC_CODEC_Y210: VlcFourcc = VlcFourcc::from_bytes(*b"Y210");
pub const VLC_CODEC_Y410: VlcFourcc = VlcFourcc::from_bytes(*b"Y410");
pub const VLC_CODEC_RGBA10LE: VlcFourcc = VlcFourcc::from_bytes(*b"RGA0");
pub const VLC_CODEC_RGBA64: VlcFourcc = VlcFourcc::from_bytes(*b"RGA4");
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DA11");
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DAGR");
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");

/// DXGI pixel / resource formats (`DXGI_FORMAT` from `dxgiformat.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    #[default]
    Unknown = 0,
    R16G16B16A16Float = 10,
    R16G16B16A16Unorm = 11,
    R10G10B10A2Unorm = 24,
    R8G8B8A8Unorm = 28,
    R8G8B8A8UnormSrgb = 29,
    R16G16Unorm = 35,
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

impl DxgiFormat {
    /// Convert a raw `DXGI_FORMAT` numeric discriminant into `DxgiFormat`.
    pub const fn from_u32(val: u32) -> Option<Self> {
        match val {
            0 => Some(Self::Unknown),
            10 => Some(Self::R16G16B16A16Float),
            11 => Some(Self::R16G16B16A16Unorm),
            24 => Some(Self::R10G10B10A2Unorm),
            28 => Some(Self::R8G8B8A8Unorm),
            29 => Some(Self::R8G8B8A8UnormSrgb),
            35 => Some(Self::R16G16Unorm),
            49 => Some(Self::R8G8Unorm),
            56 => Some(Self::R16Unorm),
            61 => Some(Self::R8Unorm),
            85 => Some(Self::B5G6R5Unorm),
            87 => Some(Self::B8G8R8A8Unorm),
            88 => Some(Self::B8G8R8X8Unorm),
            91 => Some(Self::B8G8R8A8UnormSrgb),
            100 => Some(Self::Ayuv),
            101 => Some(Self::Y410),
            102 => Some(Self::Y416),
            103 => Some(Self::Nv12),
            104 => Some(Self::P010),
            105 => Some(Self::P016),
            106 => Some(Self::Opaque420),
            107 => Some(Self::Yuy2),
            108 => Some(Self::Y210),
            110 => Some(Self::Nv11),
            111 => Some(Self::Ai44),
            113 => Some(Self::P8),
            114 => Some(Self::A8P8),
            _ => None,
        }
    }

    /// Return the raw `DXGI_FORMAT` numeric discriminant.
    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

/// Mapping between a human-readable DXGI format name, `DXGI_FORMAT`, and `vlc_fourcc_t` (`dxgi_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DxgiFormatEntry {
    pub name: &'static str,
    pub format: DxgiFormat,
    pub vlc_format: VlcFourcc,
}

/// Direct3D render/texture format descriptor (`d3d_format_t`).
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
    /// Factor applied when the plane depth does not match the resource depth.
    pub resource_factor: u8,
    pub resource_format: [DxgiFormat; DXGI_MAX_SHADER_VIEW],
}

/// Render-target clear color (`union DXGI_Color`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct DxgiColor {
    pub array: [f32; 4],
}

impl DxgiColor {
    pub const fn from_rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { array: [r, g, b, a] }
    }

    pub const fn from_y(y: f32) -> Self {
        Self { array: [y, 0.0, 0.0, 0.0] }
    }

    pub const fn from_uv(u: f32, v: f32) -> Self {
        Self { array: [u, v, 0.0, 0.0] }
    }

    pub const fn r(self) -> f32 {
        self.array[0]
    }

    pub const fn g(self) -> f32 {
        self.array[1]
    }

    pub const fn b(self) -> f32 {
        self.array[2]
    }

    pub const fn a(self) -> f32 {
        self.array[3]
    }

    pub const fn y(self) -> f32 {
        self.array[0]
    }

    pub const fn u(self) -> f32 {
        self.array[0]
    }

    pub const fn v(self) -> f32 {
        self.array[1]
    }
}

/// Lookup table mirroring `dxgi_formats[]` in `dxgi_fmt.c`.
pub const DXGI_FORMATS: &[DxgiFormatEntry] = &[
    DxgiFormatEntry { name: "NV12",        format: DxgiFormat::Nv12,              vlc_format: VLC_CODEC_NV12 },
    DxgiFormatEntry { name: "I420_OPAQUE", format: DxgiFormat::Opaque420,         vlc_format: VLC_CODEC_NONE },
    DxgiFormatEntry { name: "RGBA",        format: DxgiFormat::R8G8B8A8Unorm,     vlc_format: VLC_CODEC_RGBA },
    DxgiFormatEntry { name: "RGBA_SRGB",   format: DxgiFormat::R8G8B8A8UnormSrgb, vlc_format: VLC_CODEC_RGBA },
    DxgiFormatEntry { name: "BGRX",        format: DxgiFormat::B8G8R8X8Unorm,     vlc_format: VLC_CODEC_BGRX },
    DxgiFormatEntry { name: "BGRA",        format: DxgiFormat::B8G8R8A8Unorm,     vlc_format: VLC_CODEC_BGRA },
    DxgiFormatEntry { name: "BGRA_SRGB",   format: DxgiFormat::B8G8R8A8UnormSrgb, vlc_format: VLC_CODEC_BGRA },
    DxgiFormatEntry { name: "AYUV",        format: DxgiFormat::Ayuv,              vlc_format: VLC_CODEC_VUYA },
    DxgiFormatEntry { name: "YUY2",        format: DxgiFormat::Yuy2,              vlc_format: VLC_CODEC_YUYV },
    DxgiFormatEntry { name: "AI44",        format: DxgiFormat::Ai44,              vlc_format: VLC_CODEC_NONE },
    DxgiFormatEntry { name: "P8",          format: DxgiFormat::P8,                vlc_format: VLC_CODEC_NONE },
    DxgiFormatEntry { name: "A8P8",        format: DxgiFormat::A8P8,              vlc_format: VLC_CODEC_NONE },
    DxgiFormatEntry { name: "B5G6R5",      format: DxgiFormat::B5G6R5Unorm,       vlc_format: VLC_CODEC_BGR565LE },
    DxgiFormatEntry { name: "Y416",        format: DxgiFormat::Y416,              vlc_format: VLC_CODEC_NONE },
    DxgiFormatEntry { name: "P010",        format: DxgiFormat::P010,              vlc_format: VLC_CODEC_P010 },
    DxgiFormatEntry { name: "P016",        format: DxgiFormat::P016,              vlc_format: VLC_CODEC_P016 },
    DxgiFormatEntry { name: "Y210",        format: DxgiFormat::Y210,              vlc_format: VLC_CODEC_Y210 },
    DxgiFormatEntry { name: "Y410",        format: DxgiFormat::Y410,              vlc_format: VLC_CODEC_Y410 },
    DxgiFormatEntry { name: "NV11",        format: DxgiFormat::Nv11,              vlc_format: VLC_CODEC_NONE },
    DxgiFormatEntry { name: "RGB10A2",     format: DxgiFormat::R10G10B10A2Unorm,  vlc_format: VLC_CODEC_RGBA10LE },
    DxgiFormatEntry { name: "RGB16",       format: DxgiFormat::R16G16B16A16Unorm, vlc_format: VLC_CODEC_RGBA64 },
    DxgiFormatEntry { name: "RGB16_FLOAT", format: DxgiFormat::R16G16B16A16Float, vlc_format: VLC_CODEC_NONE },
    DxgiFormatEntry { name: "UNKNOWN",     format: DxgiFormat::Unknown,           vlc_format: VLC_CODEC_NONE },
];

/// Render format table mirroring `d3d_formats[]` in `dxgi_fmt.c`.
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
        name: "VA_YUY2",
        format_texture: DxgiFormat::Yuy2,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [DxgiFormat::R8G8B8A8Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "VA_AYUV",
        format_texture: DxgiFormat::Ayuv,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [DxgiFormat::R8G8B8A8Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "VA_Y210",
        format_texture: DxgiFormat::Y210,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_10B,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [DxgiFormat::R16G16B16A16Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "VA_Y410",
        format_texture: DxgiFormat::Y410,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_10B,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [DxgiFormat::R10G10B10A2Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "I420",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_I420,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [DxgiFormat::R8Unorm, DxgiFormat::R8Unorm, DxgiFormat::R8Unorm, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "YV12",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_YV12,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [DxgiFormat::R8Unorm, DxgiFormat::R8Unorm, DxgiFormat::R8Unorm, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "I420_10",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_I420_10L,
        bits_per_channel: 10,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [DxgiFormat::R16Unorm, DxgiFormat::R16Unorm, DxgiFormat::R16Unorm, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "I40A",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_YUV420A,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [DxgiFormat::R8Unorm, DxgiFormat::R8Unorm, DxgiFormat::R8Unorm, DxgiFormat::R8Unorm],
    },
    D3dFormat {
        name: "I422_10",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_I422_10L,
        bits_per_channel: 10,
        width_denominator: 2,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1 << 6,
        resource_format: [DxgiFormat::R16Unorm, DxgiFormat::R16Unorm, DxgiFormat::R16Unorm, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "YUVA",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_YUVA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [DxgiFormat::R8Unorm, DxgiFormat::R8Unorm, DxgiFormat::R8Unorm, DxgiFormat::R8Unorm],
    },
    D3dFormat {
        name: "I444",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_I444,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [DxgiFormat::R8Unorm, DxgiFormat::R8Unorm, DxgiFormat::R8Unorm, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "I444_10",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_I444_10L,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1 << 6,
        resource_format: [DxgiFormat::R16Unorm, DxgiFormat::R16Unorm, DxgiFormat::R16Unorm, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "I444_12",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_I444_12L,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1 << 4,
        resource_format: [DxgiFormat::R16Unorm, DxgiFormat::R16Unorm, DxgiFormat::R16Unorm, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "I444_16",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_I444_16L,
        bits_per_channel: 16,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [DxgiFormat::R16Unorm, DxgiFormat::R16Unorm, DxgiFormat::R16Unorm, DxgiFormat::Unknown],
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
        name: "RGBA64",
        format_texture: DxgiFormat::R16G16B16A16Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_RGBA64,
        bits_per_channel: 16,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 16,
        resource_factor: 1,
        resource_format: [DxgiFormat::R16G16B16A16Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "RGB10A2",
        format_texture: DxgiFormat::R10G10B10A2Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_RGBA10LE,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 2,
        resource_factor: 1,
        resource_format: [DxgiFormat::R10G10B10A2Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
    D3dFormat {
        name: "VA_RGB10",
        format_texture: DxgiFormat::R10G10B10A2Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_RGBA,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 2,
        resource_factor: 1,
        resource_format: [DxgiFormat::R10G10B10A2Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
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
        name: "B5G6R5",
        format_texture: DxgiFormat::B5G6R5Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_RGB565LE,
        bits_per_channel: 5,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [DxgiFormat::B5G6R5Unorm, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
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
        resource_format: [DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
    },
];

/// Port of `DxgiFormatToStr`.
pub fn dxgi_format_to_str(format: DxgiFormat) -> Option<&'static str> {
    DXGI_FORMATS
        .iter()
        .find(|f| f.format == format)
        .map(|f| f.name)
}

/// Port of `DxgiFormatFourcc`.
pub fn dxgi_format_fourcc(format: DxgiFormat) -> VlcFourcc {
    DXGI_FORMATS
        .iter()
        .find(|f| f.format == format)
        .map_or(VLC_CODEC_NONE, |f| f.vlc_format)
}

/// Port of `DxgiFourccFormat`.
pub fn dxgi_fourcc_format(format: VlcFourcc) -> DxgiFormat {
    DXGI_FORMATS
        .iter()
        .find(|f| f.vlc_format == format)
        .map_or(DxgiFormat::Unknown, |f| f.format)
}

/// Port of `DxgiGetRenderFormatList`.
pub const fn dxgi_get_render_format_list() -> &'static [D3dFormat] {
    D3D_FORMATS
}

/// Port of `DxgiVendorStr`.
pub fn dxgi_vendor_str(gpu_vendor: u32) -> &'static str {
    const VENDORS: &[(u32, &str)] = &[
        (GPU_MANUFACTURER_AMD, "ATI"),
        (GPU_MANUFACTURER_NVIDIA, "NVIDIA"),
        (GPU_MANUFACTURER_VIA, "VIA"),
        (GPU_MANUFACTURER_INTEL, "Intel"),
        (GPU_MANUFACTURER_S3, "S3 Graphics"),
        (GPU_MANUFACTURER_QUALCOMM, "Qualcomm"),
        (GPU_MANUFACTURER_MICROSOFT, "Microsoft"),
        (GPU_MANUFACTURER_MTGPU, "Moore Threads"),
    ];

    for &(id, name) in VENDORS {
        if id == gpu_vendor {
            return name;
        }
    }
    "Unknown"
}

/// Port of `DxgiResourceCount`.
pub fn dxgi_resource_count(d3d_fmt: &D3dFormat) -> u32 {
    for (count, &fmt) in d3d_fmt.resource_format.iter().enumerate() {
        if fmt == DxgiFormat::Unknown {
            return count as u32;
        }
    }
    DXGI_MAX_SHADER_VIEW as u32
}

/// Port of `DxgiIsRGBFormat`.
pub fn dxgi_is_rgb_format(cfg: &D3dFormat) -> bool {
    cfg.resource_format[0] != DxgiFormat::R8Unorm
        && cfg.resource_format[0] != DxgiFormat::R16Unorm
        && cfg.format_texture != DxgiFormat::Yuy2
        && cfg.format_texture != DxgiFormat::Ayuv
        && cfg.format_texture != DxgiFormat::Y210
        && cfg.format_texture != DxgiFormat::Y410
        && cfg.format_texture != DxgiFormat::Opaque420
}

/// Port of `DXGI_GetBlackColor`.
pub fn dxgi_get_black_color(
    pixel_format: &D3dFormat,
    black: &mut [DxgiColor; DXGI_MAX_RENDER_TARGET],
    colors: &mut [usize; DXGI_MAX_RENDER_TARGET],
) -> VlcResult<()> {
    const BLACK_Y: DxgiColor = DxgiColor::from_y(0.0);
    const BLACK_UV: DxgiColor = DxgiColor::from_uv(0.5, 0.5);
    const BLACK_RGBA: DxgiColor = DxgiColor::from_rgba(0.0, 0.0, 0.0, 1.0);
    const BLACK_YUY2: DxgiColor = DxgiColor::from_rgba(0.0, 0.5, 0.0, 0.5);
    const BLACK_VUYA: DxgiColor = DxgiColor::from_rgba(0.5, 0.5, 0.0, 1.0);
    const BLACK_Y210: DxgiColor = DxgiColor::from_rgba(0.0, 0.5, 0.5, 0.0);

    const _: () = assert!(
        DXGI_MAX_RENDER_TARGET >= 2,
        "we need at least 2 RenderTargetView for NV12/P010"
    );

    match pixel_format.format_texture {
        DxgiFormat::Nv12 | DxgiFormat::P010 => {
            colors[0] = 1;
            black[0] = BLACK_Y;
            colors[1] = 2;
            black[1] = BLACK_UV;
            Ok(())
        }
        DxgiFormat::R8G8B8A8Unorm
        | DxgiFormat::B8G8R8A8Unorm
        | DxgiFormat::B8G8R8X8Unorm
        | DxgiFormat::R10G10B10A2Unorm
        | DxgiFormat::B5G6R5Unorm
        | DxgiFormat::R16G16B16A16Unorm => {
            colors[0] = 4;
            black[0] = BLACK_RGBA;
            colors[1] = 0;
            Ok(())
        }
        DxgiFormat::Yuy2 => {
            colors[0] = 4;
            black[0] = BLACK_YUY2;
            colors[1] = 0;
            Ok(())
        }
        DxgiFormat::Y410 | DxgiFormat::Ayuv => {
            colors[0] = 4;
            black[0] = BLACK_VUYA;
            colors[1] = 0;
            Ok(())
        }
        DxgiFormat::Y210 => {
            colors[0] = 4;
            black[0] = BLACK_Y210;
            colors[1] = 0;
            Ok(())
        }
        other => Err(VlcError::Unsupported(format!(
            "unsupported DXGI black color texture format: {other:?}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_str_and_fourcc_roundtrip() {
        assert_eq!(dxgi_format_to_str(DxgiFormat::Nv12), Some("NV12"));
        assert_eq!(dxgi_format_to_str(DxgiFormat::R8G8B8A8UnormSrgb), Some("RGBA_SRGB"));
        assert_eq!(dxgi_format_to_str(DxgiFormat::Unknown), Some("UNKNOWN"));
        assert_eq!(dxgi_format_to_str(DxgiFormat::Y416), Some("Y416"));

        assert_eq!(dxgi_format_fourcc(DxgiFormat::P010), VLC_CODEC_P010);
        assert_eq!(dxgi_format_fourcc(DxgiFormat::Yuy2), VLC_CODEC_YUYV);
        assert_eq!(dxgi_format_fourcc(DxgiFormat::Opaque420), VLC_CODEC_NONE);

        assert_eq!(dxgi_fourcc_format(VLC_CODEC_NV12), DxgiFormat::Nv12);
        // First matching entry for VLC_CODEC_RGBA is R8G8B8A8Unorm (before sRGB).
        assert_eq!(dxgi_fourcc_format(VLC_CODEC_RGBA), DxgiFormat::R8G8B8A8Unorm);
        assert_eq!(dxgi_fourcc_format(VlcFourcc::from_bytes(*b"ZZZZ")), DxgiFormat::Unknown);
    }

    #[test]
    fn vendor_strings_match_upstream() {
        assert_eq!(dxgi_vendor_str(GPU_MANUFACTURER_AMD), "ATI");
        assert_eq!(dxgi_vendor_str(GPU_MANUFACTURER_NVIDIA), "NVIDIA");
        assert_eq!(dxgi_vendor_str(GPU_MANUFACTURER_INTEL), "Intel");
        assert_eq!(dxgi_vendor_str(GPU_MANUFACTURER_QUALCOMM), "Qualcomm");
        assert_eq!(dxgi_vendor_str(GPU_MANUFACTURER_MTGPU), "Moore Threads");
        assert_eq!(dxgi_vendor_str(0xDEAD_BEEF), "Unknown");
    }

    #[test]
    fn render_format_list_resource_counts_and_rgb_classification() {
        let list = dxgi_get_render_format_list();
        assert_eq!(list.len(), 31);

        let nv12 = list.iter().find(|f| f.name == "NV12").unwrap();
        assert_eq!(dxgi_resource_count(nv12), 2);
        assert!(!dxgi_is_rgb_format(nv12));

        let i40a = list.iter().find(|f| f.name == "I40A").unwrap();
        assert_eq!(dxgi_resource_count(i40a), 4);
        assert!(!dxgi_is_rgb_format(i40a));

        let bgra = list.iter().find(|f| f.name == "B8G8R8A8").unwrap();
        assert_eq!(dxgi_resource_count(bgra), 1);
        assert!(dxgi_is_rgb_format(bgra));

        let opaque = list.iter().find(|f| f.name == "I420_OPAQUE").unwrap();
        assert_eq!(dxgi_resource_count(opaque), 0);
        assert!(!dxgi_is_rgb_format(opaque));
    }

    #[test]
    fn black_color_for_nv12_rgba_and_yuv_formats() {
        let list = dxgi_get_render_format_list();
        let mut black = [DxgiColor::default(); DXGI_MAX_RENDER_TARGET];
        let mut colors = [0usize; DXGI_MAX_RENDER_TARGET];

        let nv12 = list.iter().find(|f| f.name == "NV12").unwrap();
        dxgi_get_black_color(nv12, &mut black, &mut colors).unwrap();
        assert_eq!(colors, [1, 2]);
        assert_eq!(black[0].y(), 0.0);
        assert_eq!((black[1].u(), black[1].v()), (0.5, 0.5));

        let rgba = list.iter().find(|f| f.name == "R8G8B8A8").unwrap();
        dxgi_get_black_color(rgba, &mut black, &mut colors).unwrap();
        assert_eq!(colors, [4, 0]);
        assert_eq!(black[0].array, [0.0, 0.0, 0.0, 1.0]);

        let y210 = list.iter().find(|f| f.name == "VA_Y210").unwrap();
        dxgi_get_black_color(y210, &mut black, &mut colors).unwrap();
        assert_eq!(colors, [4, 0]);
        assert_eq!(black[0].array, [0.0, 0.5, 0.5, 0.0]);

        let i420 = list.iter().find(|f| f.name == "I420").unwrap();
        assert!(dxgi_get_black_color(i420, &mut black, &mut colors).is_err());
    }
}
