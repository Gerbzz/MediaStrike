//! Pure-Rust port of `videolan/vlc` header `modules/video_chroma/dxgi_fmt.h`
//! (DXGI format, GPU vendor, shader view, and black-color helpers).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_chroma/dxgi_fmt.h`
//! - Copyright (C) 2015 VLC authors, VideoLAN and VideoLabs
//! - Authors: Steve Lhomme <robux4@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use crate::prelude::*;

/// PCI vendor IDs (`GPU_MANUFACTURER_*`).
pub const GPU_MANUFACTURER_AMD: u32 = 0x1002;
pub const GPU_MANUFACTURER_NVIDIA: u32 = 0x10DE;
pub const GPU_MANUFACTURER_VIA: u32 = 0x1106;
pub const GPU_MANUFACTURER_INTEL: u32 = 0x8086;
pub const GPU_MANUFACTURER_S3: u32 = 0x5333;
pub const GPU_MANUFACTURER_QUALCOMM: u32 = 0x4D4F4351;
/// "Microsoft Basic Render Driver".
pub const GPU_MANUFACTURER_MICROSOFT: u32 = 0x1414;
pub const GPU_MANUFACTURER_MTGPU: u32 = 0x1ED5;

/// Maximum shader resource views per DXGI surface (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;
/// Maximum render targets per DXGI surface (`DXGI_MAX_RENDER_TARGET`, e.g., Y and UV for NV12/P010).
pub const DXGI_MAX_RENDER_TARGET: usize = 2;

/// Surface family flags (`DXGI_RGB_FORMAT`, `DXGI_YUV_FORMAT`).
pub const DXGI_RGB_FORMAT: u32 = 1 << 0;
pub const DXGI_YUV_FORMAT: u32 = 1 << 1;

/// Chroma conversion placement flags (`DXGI_CHROMA_CPU`, `DXGI_CHROMA_GPU`).
pub const DXGI_CHROMA_CPU: u32 = 1;
pub const DXGI_CHROMA_GPU: u32 = 2;

/// Common VLC fourcc constants referenced by DXGI format tables.
const CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
const CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
const CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
const CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
const CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
const CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
const CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
const CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
const CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
const CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");
const CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
const CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
const CODEC_P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");
const CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
const CODEC_Y210: VlcFourcc = VlcFourcc::from_bytes(*b"Y210");
const CODEC_Y410: VlcFourcc = VlcFourcc::from_bytes(*b"Y410");
const CODEC_VUYA: VlcFourcc = VlcFourcc::from_bytes(*b"VUYA");
const CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
const CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
const CODEC_BGR565LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL16");
const CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
const CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
const CODEC_RGBA10LE: VlcFourcc = VlcFourcc::from_bytes(*b"RGA0");
const CODEC_RGBA64: VlcFourcc = VlcFourcc::from_bytes(*b"RGA4");
const CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");
const CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");
const CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");
const CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DAGR");
const CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DA11");

/// Pure-Rust representation of Windows `DXGI_FORMAT` (`dxgiformat.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum DxgiFormat {
    #[default]
    Unknown = 0,
    R32G32B32A32Typeless = 1,
    R32G32B32A32Float = 2,
    R32G32B32A32Uint = 3,
    R32G32B32A32Sint = 4,
    R32G32B32Typeless = 5,
    R32G32B32Float = 6,
    R32G32B32Uint = 7,
    R32G32B32Sint = 8,
    R16G16B16A16Typeless = 9,
    R16G16B16A16Float = 10,
    R16G16B16A16Unorm = 11,
    R16G16B16A16Uint = 12,
    R16G16B16A16Snorm = 13,
    R16G16B16A16Sint = 14,
    R32G32Typeless = 15,
    R32G32Float = 16,
    R32G32Uint = 17,
    R32G32Sint = 18,
    R32G8X24Typeless = 19,
    D32FloatS8X24Uint = 20,
    R32FloatX8X24Typeless = 21,
    X32TypelessG8X24Uint = 22,
    R10G10B10A2Typeless = 23,
    R10G10B10A2Unorm = 24,
    R10G10B10A2Uint = 25,
    R11G11B10Float = 26,
    R8G8B8A8Typeless = 27,
    R8G8B8A8Unorm = 28,
    R8G8B8A8UnormSrgb = 29,
    R8G8B8A8Uint = 30,
    R8G8B8A8Snorm = 31,
    R8G8B8A8Sint = 32,
    R16G16Typeless = 33,
    R16G16Float = 34,
    R16G16Unorm = 35,
    R16G16Uint = 36,
    R16G16Snorm = 37,
    R16G16Sint = 38,
    R32Typeless = 39,
    D32Float = 40,
    R32Float = 41,
    R32Uint = 42,
    R32Sint = 43,
    R24G8Typeless = 44,
    D24UnormS8Uint = 45,
    R24UnormX8Typeless = 46,
    X24TypelessG8Uint = 47,
    R8G8Typeless = 48,
    R8G8Unorm = 49,
    R8G8Uint = 50,
    R8G8Snorm = 51,
    R8G8Sint = 52,
    R16Typeless = 53,
    R16Float = 54,
    D16Unorm = 55,
    R16Unorm = 56,
    R16Uint = 57,
    R16Snorm = 58,
    R16Sint = 59,
    R8Typeless = 60,
    R8Unorm = 61,
    R8Uint = 62,
    R8Snorm = 63,
    R8Sint = 64,
    A8Unorm = 65,
    R1Unorm = 66,
    R9G9B9E5Sharedexp = 67,
    R8G8B8G8Unorm = 68,
    G8R8G8B8Unorm = 69,
    Bc1Typeless = 70,
    Bc1Unorm = 71,
    Bc1UnormSrgb = 72,
    Bc2Typeless = 73,
    Bc2Unorm = 74,
    Bc2UnormSrgb = 75,
    Bc3Typeless = 76,
    Bc3Unorm = 77,
    Bc3UnormSrgb = 78,
    Bc4Typeless = 79,
    Bc4Unorm = 80,
    Bc4Snorm = 81,
    Bc5Typeless = 82,
    Bc5Unorm = 83,
    Bc5Snorm = 84,
    B5G6R5Unorm = 85,
    B5G5R5A1Unorm = 86,
    B8G8R8A8Unorm = 87,
    B8G8R8X8Unorm = 88,
    R10G10B10XrBiasA2Unorm = 89,
    B8G8R8A8Typeless = 90,
    B8G8R8A8UnormSrgb = 91,
    B8G8R8X8Typeless = 92,
    B8G8R8X8UnormSrgb = 93,
    Bc6hTypeless = 94,
    Bc6hUf16 = 95,
    Bc6hSf16 = 96,
    Bc7Typeless = 97,
    Bc7Unorm = 98,
    Bc7UnormSrgb = 99,
    Ayuv = 100,
    Y410 = 101,
    Y416 = 102,
    Nv12 = 103,
    P010 = 104,
    P016 = 105,
    Format420Opaque = 106,
    Yuy2 = 107,
    Y210 = 108,
    Y216 = 109,
    Nv11 = 110,
    Ai44 = 111,
    Ia44 = 112,
    P8 = 113,
    A8P8 = 114,
    B4G4R4A4Unorm = 115,
    P208 = 130,
    V208 = 131,
    V408 = 132,
    SamplerFeedbackMinMipOpaque = 189,
    SamplerFeedbackMipRegionUsedOpaque = 190,
    A4B4G4R4Unorm = 191,
}

#[allow(non_camel_case_types)]
pub type DXGI_FORMAT = DxgiFormat;

pub const DXGI_FORMAT_UNKNOWN: DxgiFormat = DxgiFormat::Unknown;
pub const DXGI_FORMAT_R16G16B16A16_FLOAT: DxgiFormat = DxgiFormat::R16G16B16A16Float;
pub const DXGI_FORMAT_R16G16B16A16_UNORM: DxgiFormat = DxgiFormat::R16G16B16A16Unorm;
pub const DXGI_FORMAT_R10G10B10A2_UNORM: DxgiFormat = DxgiFormat::R10G10B10A2Unorm;
pub const DXGI_FORMAT_R8G8B8A8_UNORM: DxgiFormat = DxgiFormat::R8G8B8A8Unorm;
pub const DXGI_FORMAT_R8G8B8A8_UNORM_SRGB: DxgiFormat = DxgiFormat::R8G8B8A8UnormSrgb;
pub const DXGI_FORMAT_R16G16_UNORM: DxgiFormat = DxgiFormat::R16G16Unorm;
pub const DXGI_FORMAT_R8G8_UNORM: DxgiFormat = DxgiFormat::R8G8Unorm;
pub const DXGI_FORMAT_R16_UNORM: DxgiFormat = DxgiFormat::R16Unorm;
pub const DXGI_FORMAT_R8_UNORM: DxgiFormat = DxgiFormat::R8Unorm;
pub const DXGI_FORMAT_B5G6R5_UNORM: DxgiFormat = DxgiFormat::B5G6R5Unorm;
pub const DXGI_FORMAT_B8G8R8A8_UNORM: DxgiFormat = DxgiFormat::B8G8R8A8Unorm;
pub const DXGI_FORMAT_B8G8R8X8_UNORM: DxgiFormat = DxgiFormat::B8G8R8X8Unorm;
pub const DXGI_FORMAT_B8G8R8A8_UNORM_SRGB: DxgiFormat = DxgiFormat::B8G8R8A8UnormSrgb;
pub const DXGI_FORMAT_AYUV: DxgiFormat = DxgiFormat::Ayuv;
pub const DXGI_FORMAT_Y410: DxgiFormat = DxgiFormat::Y410;
pub const DXGI_FORMAT_Y416: DxgiFormat = DxgiFormat::Y416;
pub const DXGI_FORMAT_NV12: DxgiFormat = DxgiFormat::Nv12;
pub const DXGI_FORMAT_P010: DxgiFormat = DxgiFormat::P010;
pub const DXGI_FORMAT_P016: DxgiFormat = DxgiFormat::P016;
pub const DXGI_FORMAT_420_OPAQUE: DxgiFormat = DxgiFormat::Format420Opaque;
pub const DXGI_FORMAT_YUY2: DxgiFormat = DxgiFormat::Yuy2;
pub const DXGI_FORMAT_Y210: DxgiFormat = DxgiFormat::Y210;
pub const DXGI_FORMAT_NV11: DxgiFormat = DxgiFormat::Nv11;
pub const DXGI_FORMAT_AI44: DxgiFormat = DxgiFormat::Ai44;
pub const DXGI_FORMAT_P8: DxgiFormat = DxgiFormat::P8;
pub const DXGI_FORMAT_A8P8: DxgiFormat = DxgiFormat::A8P8;

impl From<DxgiFormat> for u32 {
    fn from(fmt: DxgiFormat) -> Self {
        fmt as u32
    }
}

impl TryFrom<u32> for DxgiFormat {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        let fmt = match value {
            0 => Self::Unknown,
            1 => Self::R32G32B32A32Typeless,
            2 => Self::R32G32B32A32Float,
            3 => Self::R32G32B32A32Uint,
            4 => Self::R32G32B32A32Sint,
            5 => Self::R32G32B32Typeless,
            6 => Self::R32G32B32Float,
            7 => Self::R32G32B32Uint,
            8 => Self::R32G32B32Sint,
            9 => Self::R16G16B16A16Typeless,
            10 => Self::R16G16B16A16Float,
            11 => Self::R16G16B16A16Unorm,
            12 => Self::R16G16B16A16Uint,
            13 => Self::R16G16B16A16Snorm,
            14 => Self::R16G16B16A16Sint,
            15 => Self::R32G32Typeless,
            16 => Self::R32G32Float,
            17 => Self::R32G32Uint,
            18 => Self::R32G32Sint,
            19 => Self::R32G8X24Typeless,
            20 => Self::D32FloatS8X24Uint,
            21 => Self::R32FloatX8X24Typeless,
            22 => Self::X32TypelessG8X24Uint,
            23 => Self::R10G10B10A2Typeless,
            24 => Self::R10G10B10A2Unorm,
            25 => Self::R10G10B10A2Uint,
            26 => Self::R11G11B10Float,
            27 => Self::R8G8B8A8Typeless,
            28 => Self::R8G8B8A8Unorm,
            29 => Self::R8G8B8A8UnormSrgb,
            30 => Self::R8G8B8A8Uint,
            31 => Self::R8G8B8A8Snorm,
            32 => Self::R8G8B8A8Sint,
            33 => Self::R16G16Typeless,
            34 => Self::R16G16Float,
            35 => Self::R16G16Unorm,
            36 => Self::R16G16Uint,
            37 => Self::R16G16Snorm,
            38 => Self::R16G16Sint,
            39 => Self::R32Typeless,
            40 => Self::D32Float,
            41 => Self::R32Float,
            42 => Self::R32Uint,
            43 => Self::R32Sint,
            44 => Self::R24G8Typeless,
            45 => Self::D24UnormS8Uint,
            46 => Self::R24UnormX8Typeless,
            47 => Self::X24TypelessG8Uint,
            48 => Self::R8G8Typeless,
            49 => Self::R8G8Unorm,
            50 => Self::R8G8Uint,
            51 => Self::R8G8Snorm,
            52 => Self::R8G8Sint,
            53 => Self::R16Typeless,
            54 => Self::R16Float,
            55 => Self::D16Unorm,
            56 => Self::R16Unorm,
            57 => Self::R16Uint,
            58 => Self::R16Snorm,
            59 => Self::R16Sint,
            60 => Self::R8Typeless,
            61 => Self::R8Unorm,
            62 => Self::R8Uint,
            63 => Self::R8Snorm,
            64 => Self::R8Sint,
            65 => Self::A8Unorm,
            66 => Self::R1Unorm,
            67 => Self::R9G9B9E5Sharedexp,
            68 => Self::R8G8B8G8Unorm,
            69 => Self::G8R8G8B8Unorm,
            70 => Self::Bc1Typeless,
            71 => Self::Bc1Unorm,
            72 => Self::Bc1UnormSrgb,
            73 => Self::Bc2Typeless,
            74 => Self::Bc2Unorm,
            75 => Self::Bc2UnormSrgb,
            76 => Self::Bc3Typeless,
            77 => Self::Bc3Unorm,
            78 => Self::Bc3UnormSrgb,
            79 => Self::Bc4Typeless,
            80 => Self::Bc4Unorm,
            81 => Self::Bc4Snorm,
            82 => Self::Bc5Typeless,
            83 => Self::Bc5Unorm,
            84 => Self::Bc5Snorm,
            85 => Self::B5G6R5Unorm,
            86 => Self::B5G5R5A1Unorm,
            87 => Self::B8G8R8A8Unorm,
            88 => Self::B8G8R8X8Unorm,
            89 => Self::R10G10B10XrBiasA2Unorm,
            90 => Self::B8G8R8A8Typeless,
            91 => Self::B8G8R8A8UnormSrgb,
            92 => Self::B8G8R8X8Typeless,
            93 => Self::B8G8R8X8UnormSrgb,
            94 => Self::Bc6hTypeless,
            95 => Self::Bc6hUf16,
            96 => Self::Bc6hSf16,
            97 => Self::Bc7Typeless,
            98 => Self::Bc7Unorm,
            99 => Self::Bc7UnormSrgb,
            100 => Self::Ayuv,
            101 => Self::Y410,
            102 => Self::Y416,
            103 => Self::Nv12,
            104 => Self::P010,
            105 => Self::P016,
            106 => Self::Format420Opaque,
            107 => Self::Yuy2,
            108 => Self::Y210,
            109 => Self::Y216,
            110 => Self::Nv11,
            111 => Self::Ai44,
            112 => Self::Ia44,
            113 => Self::P8,
            114 => Self::A8P8,
            115 => Self::B4G4R4A4Unorm,
            130 => Self::P208,
            131 => Self::V208,
            132 => Self::V408,
            189 => Self::SamplerFeedbackMinMipOpaque,
            190 => Self::SamplerFeedbackMipRegionUsedOpaque,
            191 => Self::A4B4G4R4Unorm,
            _ => return Err(VlcError::InvalidArg(format!("unknown DXGI_FORMAT: {value}"))),
        };
        Ok(fmt)
    }
}

/// Render/resource format descriptor (`d3d_format_t`).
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
    /// Plane depth divisor/multiplier when plane depth differs from resource depth.
    pub resource_factor: u8,
    pub resource_format: [DxgiFormat; DXGI_MAX_SHADER_VIEW],
}

#[allow(non_camel_case_types)]
pub type d3d_format_t = D3dFormat;

impl Default for D3dFormat {
    fn default() -> Self {
        Self {
            name: "",
            format_texture: DxgiFormat::Unknown,
            alpha_texture: DxgiFormat::Unknown,
            fourcc: VlcFourcc(0),
            bits_per_channel: 0,
            width_denominator: 0,
            height_denominator: 0,
            bits_for_alpha: 0,
            resource_factor: 0,
            resource_format: [DxgiFormat::Unknown; DXGI_MAX_SHADER_VIEW],
        }
    }
}

/// Safe pure-Rust equivalent of C `union DXGI_Color`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct DxgiColor {
    pub array: [f32; 4],
}

#[allow(non_camel_case_types)]
pub type DXGI_Color = DxgiColor;

impl DxgiColor {
    pub const fn from_array(array: [f32; 4]) -> Self {
        Self { array }
    }

    pub const fn from_rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { array: [r, g, b, a] }
    }

    pub const fn from_y(y: f32) -> Self {
        Self {
            array: [y, 0.0, 0.0, 0.0],
        }
    }

    pub const fn from_uv(u: f32, v: f32) -> Self {
        Self {
            array: [u, v, 0.0, 0.0],
        }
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

struct DxgiFormatEntry {
    name: &'static str,
    format: DxgiFormat,
    vlc_format: VlcFourcc,
}

const DXGI_FORMATS: &[DxgiFormatEntry] = &[
    DxgiFormatEntry { name: "NV12", format: DxgiFormat::Nv12, vlc_format: CODEC_NV12 },
    DxgiFormatEntry { name: "I420_OPAQUE", format: DxgiFormat::Format420Opaque, vlc_format: VlcFourcc(0) },
    DxgiFormatEntry { name: "RGBA", format: DxgiFormat::R8G8B8A8Unorm, vlc_format: CODEC_RGBA },
    DxgiFormatEntry { name: "RGBA_SRGB", format: DxgiFormat::R8G8B8A8UnormSrgb, vlc_format: CODEC_RGBA },
    DxgiFormatEntry { name: "BGRX", format: DxgiFormat::B8G8R8X8Unorm, vlc_format: CODEC_BGRX },
    DxgiFormatEntry { name: "BGRA", format: DxgiFormat::B8G8R8A8Unorm, vlc_format: CODEC_BGRA },
    DxgiFormatEntry { name: "BGRA_SRGB", format: DxgiFormat::B8G8R8A8UnormSrgb, vlc_format: CODEC_BGRA },
    DxgiFormatEntry { name: "AYUV", format: DxgiFormat::Ayuv, vlc_format: CODEC_VUYA },
    DxgiFormatEntry { name: "YUY2", format: DxgiFormat::Yuy2, vlc_format: CODEC_YUYV },
    DxgiFormatEntry { name: "AI44", format: DxgiFormat::Ai44, vlc_format: VlcFourcc(0) },
    DxgiFormatEntry { name: "P8", format: DxgiFormat::P8, vlc_format: VlcFourcc(0) },
    DxgiFormatEntry { name: "A8P8", format: DxgiFormat::A8P8, vlc_format: VlcFourcc(0) },
    DxgiFormatEntry { name: "B5G6R5", format: DxgiFormat::B5G6R5Unorm, vlc_format: CODEC_BGR565LE },
    DxgiFormatEntry { name: "Y416", format: DxgiFormat::Y416, vlc_format: VlcFourcc(0) },
    DxgiFormatEntry { name: "P010", format: DxgiFormat::P010, vlc_format: CODEC_P010 },
    DxgiFormatEntry { name: "P016", format: DxgiFormat::P016, vlc_format: CODEC_P016 },
    DxgiFormatEntry { name: "Y210", format: DxgiFormat::Y210, vlc_format: CODEC_Y210 },
    DxgiFormatEntry { name: "Y410", format: DxgiFormat::Y410, vlc_format: CODEC_Y410 },
    DxgiFormatEntry { name: "NV11", format: DxgiFormat::Nv11, vlc_format: VlcFourcc(0) },
    DxgiFormatEntry { name: "RGB10A2", format: DxgiFormat::R10G10B10A2Unorm, vlc_format: CODEC_RGBA10LE },
    DxgiFormatEntry { name: "RGB16", format: DxgiFormat::R16G16B16A16Unorm, vlc_format: CODEC_RGBA64 },
    DxgiFormatEntry { name: "RGB16_FLOAT", format: DxgiFormat::R16G16B16A16Float, vlc_format: VlcFourcc(0) },
    DxgiFormatEntry { name: "UNKNOWN", format: DxgiFormat::Unknown, vlc_format: VlcFourcc(0) },
];

const fn views1(f0: DxgiFormat) -> [DxgiFormat; DXGI_MAX_SHADER_VIEW] {
    [f0, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown]
}

const fn views2(f0: DxgiFormat, f1: DxgiFormat) -> [DxgiFormat; DXGI_MAX_SHADER_VIEW] {
    [f0, f1, DxgiFormat::Unknown, DxgiFormat::Unknown]
}

const fn views3(f0: DxgiFormat, f1: DxgiFormat, f2: DxgiFormat) -> [DxgiFormat; DXGI_MAX_SHADER_VIEW] {
    [f0, f1, f2, DxgiFormat::Unknown]
}

const fn views4(
    f0: DxgiFormat,
    f1: DxgiFormat,
    f2: DxgiFormat,
    f3: DxgiFormat,
) -> [DxgiFormat; DXGI_MAX_SHADER_VIEW] {
    [f0, f1, f2, f3]
}

const D3D_FORMATS: &[D3dFormat] = &[
    D3dFormat {
        name: "NV12",
        format_texture: DxgiFormat::Nv12,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_NV12,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views2(DxgiFormat::R8Unorm, DxgiFormat::R8G8Unorm),
    },
    D3dFormat {
        name: "VA_NV12",
        format_texture: DxgiFormat::Nv12,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_D3D11_OPAQUE,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views2(DxgiFormat::R8Unorm, DxgiFormat::R8G8Unorm),
    },
    D3dFormat {
        name: "VA_NV12A",
        format_texture: DxgiFormat::Nv12,
        alpha_texture: DxgiFormat::Nv12,
        fourcc: CODEC_D3D11_OPAQUE_ALPHA,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: views3(DxgiFormat::R8Unorm, DxgiFormat::R8G8Unorm, DxgiFormat::R8Unorm),
    },
    D3dFormat {
        name: "P010",
        format_texture: DxgiFormat::P010,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_P010,
        bits_per_channel: 10,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views2(DxgiFormat::R16Unorm, DxgiFormat::R16G16Unorm),
    },
    D3dFormat {
        name: "VA_P010",
        format_texture: DxgiFormat::P010,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_D3D11_OPAQUE_10B,
        bits_per_channel: 10,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views2(DxgiFormat::R16Unorm, DxgiFormat::R16G16Unorm),
    },
    D3dFormat {
        name: "YUY2",
        format_texture: DxgiFormat::Yuy2,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_YUYV,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::R8G8B8A8Unorm),
    },
    D3dFormat {
        name: "VA_YUY2",
        format_texture: DxgiFormat::Yuy2,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_D3D11_OPAQUE,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::R8G8B8A8Unorm),
    },
    D3dFormat {
        name: "VA_AYUV",
        format_texture: DxgiFormat::Ayuv,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_D3D11_OPAQUE,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::R8G8B8A8Unorm),
    },
    D3dFormat {
        name: "VA_Y210",
        format_texture: DxgiFormat::Y210,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_D3D11_OPAQUE_10B,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::R16G16B16A16Unorm),
    },
    D3dFormat {
        name: "VA_Y410",
        format_texture: DxgiFormat::Y410,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_D3D11_OPAQUE_10B,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::R10G10B10A2Unorm),
    },
    D3dFormat {
        name: "I420",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_I420,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views3(DxgiFormat::R8Unorm, DxgiFormat::R8Unorm, DxgiFormat::R8Unorm),
    },
    D3dFormat {
        name: "YV12",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_YV12,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views3(DxgiFormat::R8Unorm, DxgiFormat::R8Unorm, DxgiFormat::R8Unorm),
    },
    D3dFormat {
        name: "I420_10",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_I420_10L,
        bits_per_channel: 10,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views3(DxgiFormat::R16Unorm, DxgiFormat::R16Unorm, DxgiFormat::R16Unorm),
    },
    D3dFormat {
        name: "I40A",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_YUV420A,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: views4(
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
        ),
    },
    D3dFormat {
        name: "I422_10",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_I422_10L,
        bits_per_channel: 10,
        width_denominator: 2,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1 << 6,
        resource_format: views3(DxgiFormat::R16Unorm, DxgiFormat::R16Unorm, DxgiFormat::R16Unorm),
    },
    D3dFormat {
        name: "YUVA",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_YUVA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: views4(
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
        ),
    },
    D3dFormat {
        name: "I444",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_I444,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views3(DxgiFormat::R8Unorm, DxgiFormat::R8Unorm, DxgiFormat::R8Unorm),
    },
    D3dFormat {
        name: "I444_10",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_I444_10L,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1 << 6,
        resource_format: views3(DxgiFormat::R16Unorm, DxgiFormat::R16Unorm, DxgiFormat::R16Unorm),
    },
    D3dFormat {
        name: "I444_12",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_I444_12L,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1 << 4,
        resource_format: views3(DxgiFormat::R16Unorm, DxgiFormat::R16Unorm, DxgiFormat::R16Unorm),
    },
    D3dFormat {
        name: "I444_16",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_I444_16L,
        bits_per_channel: 16,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views3(DxgiFormat::R16Unorm, DxgiFormat::R16Unorm, DxgiFormat::R16Unorm),
    },
    D3dFormat {
        name: "B8G8R8A8",
        format_texture: DxgiFormat::B8G8R8A8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_BGRA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::B8G8R8A8Unorm),
    },
    D3dFormat {
        name: "VA_BGRA",
        format_texture: DxgiFormat::B8G8R8A8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_D3D11_OPAQUE_BGRA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::B8G8R8A8Unorm),
    },
    D3dFormat {
        name: "R8G8B8A8",
        format_texture: DxgiFormat::R8G8B8A8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_RGBA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::R8G8B8A8Unorm),
    },
    D3dFormat {
        name: "VA_RGBA",
        format_texture: DxgiFormat::R8G8B8A8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_D3D11_OPAQUE_RGBA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::R8G8B8A8Unorm),
    },
    D3dFormat {
        name: "R8G8B8X8",
        format_texture: DxgiFormat::B8G8R8X8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_BGRX,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::B8G8R8X8Unorm),
    },
    D3dFormat {
        name: "RGBA64",
        format_texture: DxgiFormat::R16G16B16A16Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_RGBA64,
        bits_per_channel: 16,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 16,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::R16G16B16A16Unorm),
    },
    D3dFormat {
        name: "RGB10A2",
        format_texture: DxgiFormat::R10G10B10A2Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_RGBA10LE,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 2,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::R10G10B10A2Unorm),
    },
    D3dFormat {
        name: "VA_RGB10",
        format_texture: DxgiFormat::R10G10B10A2Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_D3D11_OPAQUE_RGBA,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 2,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::R10G10B10A2Unorm),
    },
    D3dFormat {
        name: "AYUV",
        format_texture: DxgiFormat::Ayuv,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_VUYA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::R8G8B8A8Unorm),
    },
    D3dFormat {
        name: "B5G6R5",
        format_texture: DxgiFormat::B5G6R5Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_RGB565LE,
        bits_per_channel: 5,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::B5G6R5Unorm),
    },
    D3dFormat {
        name: "I420_OPAQUE",
        format_texture: DxgiFormat::Format420Opaque,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: CODEC_D3D11_OPAQUE,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: views1(DxgiFormat::Unknown),
    },
];

/// Returns the human-readable name for a `DXGI_FORMAT` (`DxgiFormatToStr`).
#[allow(non_snake_case)]
pub fn DxgiFormatToStr(format: DxgiFormat) -> Option<&'static str> {
    for entry in DXGI_FORMATS {
        if entry.format == format {
            return Some(entry.name);
        }
    }
    None
}

/// Maps a `DXGI_FORMAT` to its VLC chroma fourcc (`DxgiFormatFourcc`).
///
/// Returns `VlcFourcc(0)` when no mapping is defined.
#[allow(non_snake_case)]
pub fn DxgiFormatFourcc(format: DxgiFormat) -> VlcFourcc {
    for entry in DXGI_FORMATS {
        if entry.format == format {
            return entry.vlc_format;
        }
    }
    VlcFourcc(0)
}

/// Maps a VLC chroma fourcc to its `DXGI_FORMAT` (`DxgiFourccFormat`).
///
/// Returns [`DxgiFormat::Unknown`] when no mapping is defined.
#[allow(non_snake_case)]
pub fn DxgiFourccFormat(format: VlcFourcc) -> DxgiFormat {
    for entry in DXGI_FORMATS {
        if entry.vlc_format == format {
            return entry.format;
        }
    }
    DxgiFormat::Unknown
}

/// Returns the static table of D3D renderable surface descriptors (`DxgiGetRenderFormatList`).
#[allow(non_snake_case)]
pub fn DxgiGetRenderFormatList() -> &'static [D3dFormat] {
    D3D_FORMATS
}

/// Maps a PCI GPU vendor ID to a display name (`DxgiVendorStr`).
#[allow(non_snake_case)]
pub const fn DxgiVendorStr(gpu_vendor: u32) -> &'static str {
    match gpu_vendor {
        GPU_MANUFACTURER_AMD => "ATI",
        GPU_MANUFACTURER_NVIDIA => "NVIDIA",
        GPU_MANUFACTURER_VIA => "VIA",
        GPU_MANUFACTURER_INTEL => "Intel",
        GPU_MANUFACTURER_S3 => "S3 Graphics",
        GPU_MANUFACTURER_QUALCOMM => "Qualcomm",
        GPU_MANUFACTURER_MICROSOFT => "Microsoft",
        GPU_MANUFACTURER_MTGPU => "Moore Threads",
        _ => "Unknown",
    }
}

/// Counts active shader resource views in `d3d_fmt.resource_format` (`DxgiResourceCount`).
#[allow(non_snake_case)]
pub fn DxgiResourceCount(d3d_fmt: &D3dFormat) -> u32 {
    for (count, &fmt) in d3d_fmt.resource_format.iter().enumerate() {
        if fmt == DxgiFormat::Unknown {
            return count as u32;
        }
    }
    DXGI_MAX_SHADER_VIEW as u32
}

/// Returns `true` if `cfg` represents an RGB surface format (`DxgiIsRGBFormat`).
#[allow(non_snake_case)]
pub fn DxgiIsRGBFormat(cfg: &D3dFormat) -> bool {
    cfg.resource_format[0] != DxgiFormat::R8Unorm
        && cfg.resource_format[0] != DxgiFormat::R16Unorm
        && cfg.format_texture != DxgiFormat::Yuy2
        && cfg.format_texture != DxgiFormat::Ayuv
        && cfg.format_texture != DxgiFormat::Y210
        && cfg.format_texture != DxgiFormat::Y410
        && cfg.format_texture != DxgiFormat::Format420Opaque
}

/// Computes black clear-color values and active component counts per render target
/// (`DXGI_GetBlackColor`).
#[allow(non_snake_case)]
pub fn DXGI_GetBlackColor(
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
            "unsupported DXGI texture format for black color: {other:?}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendor_strings_and_constants() {
        assert_eq!(DxgiVendorStr(GPU_MANUFACTURER_AMD), "ATI");
        assert_eq!(DxgiVendorStr(GPU_MANUFACTURER_NVIDIA), "NVIDIA");
        assert_eq!(DxgiVendorStr(GPU_MANUFACTURER_INTEL), "Intel");
        assert_eq!(DxgiVendorStr(GPU_MANUFACTURER_MTGPU), "Moore Threads");
        assert_eq!(DxgiVendorStr(0xFFFF), "Unknown");
        assert_eq!(DXGI_MAX_SHADER_VIEW, 4);
        assert_eq!(DXGI_MAX_RENDER_TARGET, 2);
    }

    #[test]
    fn format_str_and_fourcc_roundtrip() {
        assert_eq!(DxgiFormatToStr(DxgiFormat::Nv12), Some("NV12"));
        assert_eq!(DxgiFormatToStr(DxgiFormat::Unknown), Some("UNKNOWN"));
        assert_eq!(DxgiFormatToStr(DxgiFormat::R32Float), None);

        assert_eq!(DxgiFormatFourcc(DxgiFormat::Nv12), CODEC_NV12);
        assert_eq!(DxgiFormatFourcc(DxgiFormat::R8G8B8A8UnormSrgb), CODEC_RGBA);
        assert_eq!(DxgiFourccFormat(CODEC_BGRA), DxgiFormat::B8G8R8A8Unorm);
        assert_eq!(DxgiFourccFormat(VlcFourcc::from_bytes(*b"ZZZZ")), DxgiFormat::Unknown);
    }

    #[test]
    fn render_format_list_resource_counts_and_rgb_classification() {
        let formats = DxgiGetRenderFormatList();
        let nv12 = formats.iter().find(|f| f.name == "NV12").unwrap();
        assert_eq!(DxgiResourceCount(nv12), 2);
        assert!(!DxgiIsRGBFormat(nv12));

        let i40a = formats.iter().find(|f| f.name == "I40A").unwrap();
        assert_eq!(DxgiResourceCount(i40a), 4);
        assert!(!DxgiIsRGBFormat(i40a));

        let bgra = formats.iter().find(|f| f.name == "B8G8R8A8").unwrap();
        assert_eq!(DxgiResourceCount(bgra), 1);
        assert!(DxgiIsRGBFormat(bgra));
    }

    #[test]
    fn black_color_for_planar_and_rgb_formats() {
        let formats = DxgiGetRenderFormatList();
        let mut black = [DxgiColor::default(); DXGI_MAX_RENDER_TARGET];
        let mut colors = [0usize; DXGI_MAX_RENDER_TARGET];

        let p010 = formats.iter().find(|f| f.name == "P010").unwrap();
        DXGI_GetBlackColor(p010, &mut black, &mut colors).unwrap();
        assert_eq!(colors, [1, 2]);
        assert_eq!(black[0].y(), 0.0);
        assert_eq!((black[1].u(), black[1].v()), (0.5, 0.5));

        let rgba = formats.iter().find(|f| f.name == "R8G8B8A8").unwrap();
        DXGI_GetBlackColor(rgba, &mut black, &mut colors).unwrap();
        assert_eq!(colors, [4, 0]);
        assert_eq!(black[0].array, [0.0, 0.0, 0.0, 1.0]);

        let i420 = formats.iter().find(|f| f.name == "I420").unwrap();
        assert!(matches!(
            DXGI_GetBlackColor(i420, &mut black, &mut colors),
            Err(VlcError::Unsupported(_))
        ));
    }
}
