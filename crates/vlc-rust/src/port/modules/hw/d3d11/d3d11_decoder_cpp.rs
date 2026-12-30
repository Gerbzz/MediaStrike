//! Pure-Rust port of `videolan/vlc` `modules/hw/d3d11/d3d11_decoder.cpp`
//! (D3D11 GPU block-to-picture decoder).
//!
//! Upstream provenance:
//! - Source: `modules/hw/d3d11/d3d11_decoder.cpp` (~304 LOC), with companion
//!   format definitions from `modules/video_chroma/d3d11_fmt.h` and `dxgi_fmt.h`.
//! - Copyright © 2018-2022 VLC authors, VideoLAN and VideoLabs (Steve Lhomme).
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later).

use std::sync::Arc;

use crate::prelude::*;

/// Maximum number of shader resource views per D3D11 picture (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Maximum number of render targets per DXGI surface (`DXGI_MAX_RENDER_TARGET`).
pub const DXGI_MAX_RENDER_TARGET: usize = 2;

/// Primary texture plane index (`KNOWN_DXGI_INDEX`).
pub const KNOWN_DXGI_INDEX: usize = 0;

/// FourCC constants for opaque D3D11 GPU surfaces (`include/vlc_fourcc.h`).
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DAGR");
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DA11");

/// Standard non-opaque chroma FourCCs referenced by the DXGI format table.
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");

/// Frame / block flags (`include/vlc_frame.h`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
pub const BLOCK_FLAG_TOP_FIELD_FIRST: u32 = 0x1000;
pub const BLOCK_FLAG_BOTTOM_FIELD_FIRST: u32 = 0x2000;
pub const BLOCK_FLAG_SINGLE_FIELD: u32 = 0x4000;
pub const BLOCK_FLAG_INTERLACED_MASK: u32 =
    BLOCK_FLAG_TOP_FIELD_FIRST | BLOCK_FLAG_BOTTOM_FIELD_FIRST | BLOCK_FLAG_SINGLE_FIELD;

/// Decoder return status codes (`VLCDEC_*` in `include/vlc_codec.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcDecStatus {
    /// Frame processed (or safely skipped); `pf_decode` may be called again.
    Success = 0,
    /// Critical decoder failure; `pf_decode` should not be called again.
    ECritical = -1,
    /// Decoder requested reload.
    Reload = -100,
}

/// DXGI pixel / resource formats (`DXGI_FORMAT` subset used by VLC D3D11).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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
    Nv11 = 111,
}

/// D3D/DXGI render format descriptor (`d3d_format_t`).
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

/// Render format table mirroring `d3d_formats` in `modules/video_chroma/dxgi_fmt.c`.
pub static DXGI_RENDER_FORMAT_LIST: &[D3dFormat] = &[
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
        resource_format: [
            DxgiFormat::R8Unorm,
            DxgiFormat::R8G8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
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
        resource_format: [
            DxgiFormat::R8Unorm,
            DxgiFormat::R8G8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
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
        resource_format: [
            DxgiFormat::R8Unorm,
            DxgiFormat::R8G8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::Unknown,
        ],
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
        resource_format: [
            DxgiFormat::R16Unorm,
            DxgiFormat::R16G16Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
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
        resource_format: [
            DxgiFormat::R16Unorm,
            DxgiFormat::R16G16Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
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
        resource_format: [
            DxgiFormat::R8G8B8A8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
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
        resource_format: [
            DxgiFormat::R8G8B8A8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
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
        resource_format: [
            DxgiFormat::R8G8B8A8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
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
        resource_format: [
            DxgiFormat::R16G16B16A16Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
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
        resource_format: [
            DxgiFormat::R10G10B10A2Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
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
        resource_format: [
            DxgiFormat::B8G8R8A8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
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
        resource_format: [
            DxgiFormat::B8G8R8A8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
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
        resource_format: [
            DxgiFormat::R8G8B8A8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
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
        resource_format: [
            DxgiFormat::R8G8B8A8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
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
        resource_format: [
            DxgiFormat::B8G8R8X8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
];

/// Returns `true` when `chroma` is one of VLC's D3D11 GPU-opaque formats.
pub const fn is_d3d11_opaque(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_D3D11_OPAQUE.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_10B.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_RGBA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_BGRA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_ALPHA.0
}

/// Returns the static DXGI render format table (`DxgiGetRenderFormatList`).
pub fn dxgi_get_render_format_list() -> &'static [D3dFormat] {
    DXGI_RENDER_FORMAT_LIST
}

/// Looks up a D3D11 render format matching `(opaque, alpha, gpu_based)` (`D3D11_RenderFormat`).
pub fn d3d11_render_format(
    opaque: DxgiFormat,
    alpha: DxgiFormat,
    gpu_based: bool,
) -> Option<&'static D3dFormat> {
    dxgi_get_render_format_list().iter().find(|fmt| {
        fmt.format_texture == opaque
            && fmt.alpha_texture == alpha
            && is_d3d11_opaque(fmt.fourcc) == gpu_based
    })
}

/// Error-free Bresenham timestamp tracker (`date_t` in `include/vlc_tick.h` / `src/misc/mtime.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DateTracker {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for DateTracker {
    fn default() -> Self {
        Self::new(25, 1)
    }
}

impl DateTracker {
    /// Initializes a `DateTracker` with `date = VLC_TICK_INVALID` (`date_Init`).
    pub const fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Sets the exact timestamp and resets the Bresenham remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `nb_samples` ticks of `divider_den / divider_num` seconds (`date_Increment`).
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        if self.divider_num == 0 {
            return self.date;
        }
        let dividend = (nb_samples as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let denom = self.divider_num as i128;
        let quot = dividend / denom;
        let rem = (dividend % denom) as u32;

        self.date = self.date.saturating_add(quot as i64);
        self.remainder += rem;
        if self.remainder >= self.divider_num {
            self.date = self.date.saturating_add(1);
            self.remainder -= self.divider_num;
        }
        self.date
    }
}

/// Video elementary stream format fields (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: D3d11VideoFormat,
}

impl Default for D3d11EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            video: D3d11VideoFormat::default(),
        }
    }
}

/// Safe abstraction of a Windows DXGI / NT shared handle (`HANDLE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11SharedHandle {
    #[default]
    Invalid,
    Valid(u64),
}

impl D3d11SharedHandle {
    /// Returns `true` if the handle is distinct from `INVALID_HANDLE_VALUE` (`null` / `-1`).
    pub const fn is_valid(self) -> bool {
        matches!(self, Self::Valid(h) if h != 0 && h != u64::MAX)
    }
}

/// Safe representation of `D3D11_TEXTURE2D_DESC` + `ID3D11Texture2D`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11Texture2D {
    pub id: u64,
    pub device_id: u64,
    pub format: DxgiFormat,
    pub width: u32,
    pub height: u32,
    pub array_size: u32,
    pub shared_handle: D3d11SharedHandle,
}

impl D3d11Texture2D {
    pub fn get_desc(&self) -> D3d11Texture2DDesc {
        D3d11Texture2DDesc {
            width: self.width,
            height: self.height,
            array_size: self.array_size,
            format: self.format,
        }
    }
}

/// Texture description subset read by `GetDesc` in `DecodeFrame`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d11Texture2DDesc {
    pub width: u32,
    pub height: u32,
    pub array_size: u32,
    pub format: DxgiFormat,
}

/// Shader resource view bound to a plane of a D3D11 texture (`ID3D11ShaderResourceView`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11ShaderResourceView {
    pub device_id: u64,
    pub texture_id: u64,
    pub slice_index: u32,
    pub view_index: usize,
    pub format: DxgiFormat,
}

/// D3D11 picture backing state (`picture_sys_d3d11_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d11PictureSys {
    pub textures: [Option<D3d11Texture2D>; DXGI_MAX_SHADER_VIEW],
    pub slice_index: u32,
    pub processor_input: bool,
    pub processor_output: bool,
    pub render_src: [Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
    pub shared_handle: D3d11SharedHandle,
    pub own_handle: bool,
}

/// D3D11 decoder device (`vlc_decoder_device` + `d3d11_decoder_device_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11DecoderDevice {
    pub device_id: u64,
    pub is_d3d11va: bool,
    pub supports_device1: bool,
}

impl D3d11DecoderDevice {
    pub fn new(device_id: u64) -> Self {
        Self {
            device_id,
            is_d3d11va: true,
            supports_device1: true,
        }
    }
}

/// D3D11 video context (`vlc_video_context` + `d3d11_video_context_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11VideoContext {
    pub device_id: u64,
    pub format: DxgiFormat,
    pub secondary: DxgiFormat,
}

/// Creates a `D3d11VideoContext` bound to `dec_dev` (`D3D11CreateVideoContext`).
pub fn d3d11_create_video_context(
    dec_dev: &D3d11DecoderDevice,
    format: DxgiFormat,
    secondary: DxgiFormat,
) -> VlcResult<Arc<D3d11VideoContext>> {
    if !dec_dev.is_d3d11va {
        return Err(VlcError::Unsupported(
            "decoder device is not a D3D11VA device".into(),
        ));
    }
    Ok(Arc::new(D3d11VideoContext {
        device_id: dec_dev.device_id,
        format,
        secondary,
    }))
}

/// D3D11 picture frame (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct D3d11Picture {
    pub date: VlcTick,
    pub progressive: bool,
    pub nb_fields: u8,
    pub top_field_first: bool,
    pub vctx: Option<Arc<D3d11VideoContext>>,
    pub pic_sys: D3d11PictureSys,
}

impl D3d11Picture {
    pub fn new(pic_sys: D3d11PictureSys) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            progressive: true,
            nb_fields: 2,
            top_field_first: false,
            vctx: None,
            pic_sys,
        }
    }
}

/// GPU block carrying an underlying D3D11 picture (`block_sys_d3d11_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct D3d11Block {
    pub frame: VlcFrame,
    pub d3d11_pic: Option<D3d11Picture>,
}

impl D3d11Block {
    pub fn new(frame: VlcFrame, d3d11_pic: D3d11Picture) -> Self {
        Self {
            frame,
            d3d11_pic: Some(d3d11_pic),
        }
    }
}

/// Backend operations for opening DXGI shared handles and creating shader resource views.
pub trait D3d11DeviceOps {
    /// Opens an NT shared handle via `ID3D11Device1::OpenSharedResource1` (`ownHandle == true`).
    fn open_shared_resource1(
        &mut self,
        device: &D3d11DecoderDevice,
        handle: D3d11SharedHandle,
        template: &D3d11Texture2D,
    ) -> VlcResult<D3d11Texture2D>;

    /// Opens a legacy shared handle via `ID3D11Device::OpenSharedResource` (`ownHandle == false`).
    fn open_shared_resource(
        &mut self,
        device: &D3d11DecoderDevice,
        handle: D3d11SharedHandle,
        template: &D3d11Texture2D,
    ) -> VlcResult<D3d11Texture2D>;

    /// Allocates shader resource views for each non-unknown plane in `format.resource_format`
    /// (`D3D11_AllocateResourceView`).
    fn allocate_resource_view(
        &mut self,
        device: &D3d11DecoderDevice,
        format: &D3dFormat,
        textures: &[Option<D3d11Texture2D>; DXGI_MAX_SHADER_VIEW],
        slice_index: u32,
        output: &mut [Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
    ) -> VlcResult<()>;
}

/// Default pure-Rust D3D11 device backend for testing and software simulation.
#[derive(Debug, Default, Clone)]
pub struct DefaultD3d11DeviceOps {
    next_texture_id: u64,
    pub opened_via_device1: u64,
    pub opened_via_legacy: u64,
}

impl DefaultD3d11DeviceOps {
    pub fn new() -> Self {
        Self {
            next_texture_id: 1000,
            opened_via_device1: 0,
            opened_via_legacy: 0,
        }
    }

    fn mint_shared_texture(
        &mut self,
        device: &D3d11DecoderDevice,
        handle: D3d11SharedHandle,
        template: &D3d11Texture2D,
    ) -> VlcResult<D3d11Texture2D> {
        if !handle.is_valid() {
            return Err(VlcError::InvalidArg("invalid shared D3D11 handle".into()));
        }
        self.next_texture_id += 1;
        Ok(D3d11Texture2D {
            id: self.next_texture_id,
            device_id: device.device_id,
            format: template.format,
            width: template.width,
            height: template.height,
            array_size: template.array_size,
            shared_handle: handle,
        })
    }
}

impl D3d11DeviceOps for DefaultD3d11DeviceOps {
    fn open_shared_resource1(
        &mut self,
        device: &D3d11DecoderDevice,
        handle: D3d11SharedHandle,
        template: &D3d11Texture2D,
    ) -> VlcResult<D3d11Texture2D> {
        if !device.supports_device1 {
            return Err(VlcError::Unsupported(
                "ID3D11Device1 interface not supported".into(),
            ));
        }
        self.opened_via_device1 += 1;
        self.mint_shared_texture(device, handle, template)
    }

    fn open_shared_resource(
        &mut self,
        device: &D3d11DecoderDevice,
        handle: D3d11SharedHandle,
        template: &D3d11Texture2D,
    ) -> VlcResult<D3d11Texture2D> {
        self.opened_via_legacy += 1;
        self.mint_shared_texture(device, handle, template)
    }

    fn allocate_resource_view(
        &mut self,
        device: &D3d11DecoderDevice,
        format: &D3dFormat,
        textures: &[Option<D3d11Texture2D>; DXGI_MAX_SHADER_VIEW],
        slice_index: u32,
        output: &mut [Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
    ) -> VlcResult<()> {
        for (i, slot) in output.iter_mut().enumerate() {
            let res_fmt = format.resource_format[i];
            if res_fmt == DxgiFormat::Unknown {
                *slot = None;
                continue;
            }
            let tex = textures[i]
                .as_ref()
                .or_else(|| textures[KNOWN_DXGI_INDEX].as_ref())
                .ok_or_else(|| {
                    VlcError::InvalidArg("missing D3D11 texture for resource view".into())
                })?;
            *slot = Some(D3d11ShaderResourceView {
                device_id: device.device_id,
                texture_id: tex.id,
                slice_index,
                view_index: i,
                format: res_fmt,
            });
        }
        Ok(())
    }
}

/// Sink interface representing `decoder_UpdateVideoOutput` and `decoder_QueueVideo`.
pub trait D3d11DecoderSink {
    fn update_video_output(
        &mut self,
        fmt_out: &D3d11EsFormat,
        vctx: &Arc<D3d11VideoContext>,
    ) -> VlcResult<()>;

    fn queue_video(&mut self, pic: D3d11Picture);
}

/// Simple in-memory collector sink useful for embedding and tests.
#[derive(Debug, Default)]
pub struct VecD3d11DecoderSink {
    pub updated_outputs: Vec<(D3d11EsFormat, Arc<D3d11VideoContext>)>,
    pub queued_pictures: Vec<D3d11Picture>,
    pub fail_next_update: bool,
}

impl D3d11DecoderSink for VecD3d11DecoderSink {
    fn update_video_output(
        &mut self,
        fmt_out: &D3d11EsFormat,
        vctx: &Arc<D3d11VideoContext>,
    ) -> VlcResult<()> {
        if self.fail_next_update {
            self.fail_next_update = false;
            return Err(VlcError::Generic("decoder_UpdateVideoOutput rejected".into()));
        }
        self.updated_outputs
            .push((fmt_out.clone(), Arc::clone(vctx)));
        Ok(())
    }

    fn queue_video(&mut self, pic: D3d11Picture) {
        self.queued_pictures.push(pic);
    }
}

/// Diagnostic log entry emitted by the decoder (mirrors `msg_Err` / `msg_Warn`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum D3d11LogMessage {
    Warn(String),
    Err(String),
}

/// Internal decoder state (`struct d3d11_dec_sys` + `decoder_t` fields).
#[derive(Debug)]
pub struct D3d11BlockDecoder {
    pub fmt_in: D3d11EsFormat,
    pub fmt_out: D3d11EsFormat,
    pub pts: DateTracker,
    pub output_format: Option<&'static D3dFormat>,
    pub vctx: Option<Arc<D3d11VideoContext>>,
    pub dec_dev: D3d11DecoderDevice,
    pub logs: Vec<D3d11LogMessage>,
}

impl D3d11BlockDecoder {
    /// Opens the D3D11 block decoder (`D3D11OpenBlockDecoder`).
    pub fn open(
        fmt_in: D3d11EsFormat,
        dec_dev: Option<D3d11DecoderDevice>,
        sink: &mut impl D3d11DecoderSink,
    ) -> VlcResult<Self> {
        if !is_d3d11_opaque(fmt_in.video.chroma) {
            return Err(VlcError::Generic(format!(
                "unsupported non-opaque D3D11 chroma {}",
                fmt_in.video.chroma
            )));
        }
        if fmt_in.video.width == 0 || fmt_in.video.height == 0 {
            return Err(VlcError::Generic(format!(
                "invalid display size {}x{}",
                fmt_in.video.width, fmt_in.video.height
            )));
        }

        let dec_dev = dec_dev.ok_or_else(|| {
            VlcError::Unsupported("no decoder device available for D3D11 block decoder".into())
        })?;
        if !dec_dev.is_d3d11va {
            return Err(VlcError::Unsupported(
                "decoder device is not a D3D11VA opaque device".into(),
            ));
        }

        let mut fmt_out = fmt_in.clone();
        if fmt_out.video.visible_width == 0 {
            fmt_out.video.visible_width = fmt_out.video.width;
        }
        if fmt_out.video.visible_height == 0 {
            fmt_out.video.visible_height = fmt_out.video.height;
        }

        let mut logs = Vec::new();
        let pts = if fmt_out.video.frame_rate == 0 || fmt_out.video.frame_rate_base == 0 {
            logs.push(D3d11LogMessage::Warn(format!(
                "invalid frame rate {}/{}, using 25 fps instead",
                fmt_out.video.frame_rate, fmt_out.video.frame_rate_base
            )));
            DateTracker::new(25, 1)
        } else {
            DateTracker::new(fmt_out.video.frame_rate, fmt_out.video.frame_rate_base)
        };

        let mut output_format: Option<&'static D3dFormat> = None;
        let mut vctx: Option<Arc<D3d11VideoContext>> = None;

        if fmt_in.video.chroma == VLC_CODEC_D3D11_OPAQUE_BGRA {
            // Only one DXGI_FORMAT corresponds to VLC_CODEC_D3D11_OPAQUE_BGRA,
            // so we can configure the video context and output immediately.
            let found = dxgi_get_render_format_list()
                .iter()
                .find(|fmt| fmt.fourcc == fmt_in.video.chroma && is_d3d11_opaque(fmt.fourcc))
                .ok_or_else(|| {
                    VlcError::Generic("missing DXGI render format for D3D11 BGRA".into())
                })?;
            let created_vctx =
                d3d11_create_video_context(&dec_dev, found.format_texture, found.alpha_texture)?;
            sink.update_video_output(&fmt_out, &created_vctx)?;
            output_format = Some(found);
            vctx = Some(created_vctx);
        }

        Ok(Self {
            fmt_in,
            fmt_out,
            pts,
            output_format,
            vctx,
            dec_dev,
            logs,
        })
    }

    /// Processes block timestamps and discontinuity/corruption flags (`DecodeBlock`).
    pub fn decode_block(&mut self, block: D3d11Block) -> Option<D3d11Block> {
        if (block.frame.flags & (BLOCK_FLAG_CORRUPTED | BLOCK_FLAG_DISCONTINUITY)) != 0 {
            self.pts.set(block.frame.dts);
            if (block.frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return None;
            }
        }

        if block.frame.pts <= VLC_TICK_INVALID
            && block.frame.dts <= VLC_TICK_INVALID
            && self.pts.get() == VLC_TICK_INVALID
        {
            // Stream just started (or flushed); wait for the first valid timestamp.
            return None;
        }

        if block.frame.pts > VLC_TICK_INVALID {
            self.pts.set(block.frame.pts);
        } else if block.frame.dts > VLC_TICK_INVALID {
            self.pts.set(block.frame.dts);
        }

        Some(block)
    }

    /// Decodes a D3D11 GPU block into a picture queued to `sink` (`DecodeFrame`).
    pub fn decode_frame(
        &mut self,
        block: Option<D3d11Block>,
        device_ops: &mut impl D3d11DeviceOps,
        sink: &mut impl D3d11DecoderSink,
    ) -> VlcResult<VlcDecStatus> {
        let Some(block) = block else {
            // No drain needed.
            return Ok(VlcDecStatus::Success);
        };

        let Some(mut block) = self.decode_block(block) else {
            return Ok(VlcDecStatus::Success);
        };

        let Some(mut pic) = block.d3d11_pic.take() else {
            return Err(VlcError::InvalidArg(
                "D3D11 block is missing its attached picture".into(),
            ));
        };

        if self.output_format.is_none() {
            let src_tex = pic.pic_sys.textures[KNOWN_DXGI_INDEX]
                .as_ref()
                .ok_or_else(|| {
                    VlcError::InvalidArg("D3D11 picture has no primary texture[0]".into())
                })?;
            let out_desc = src_tex.get_desc();
            let Some(fmt) = d3d11_render_format(out_desc.format, DxgiFormat::Unknown, true) else {
                let msg = format!("Unknown texture format {:?}", out_desc.format);
                self.logs.push(D3d11LogMessage::Err(msg.clone()));
                return Err(VlcError::Generic(msg));
            };
            self.output_format = Some(fmt);
        }

        let output_format = self
            .output_format
            .ok_or_else(|| VlcError::Generic("output format not initialized".into()))?;

        if self.vctx.is_none() {
            let created_vctx = d3d11_create_video_context(
                &self.dec_dev,
                output_format.format_texture,
                output_format.alpha_texture,
            )?;
            sink.update_video_output(&self.fmt_out, &created_vctx)?;
            self.vctx = Some(created_vctx);
        }

        let active_vctx = self
            .vctx
            .as_ref()
            .ok_or_else(|| VlcError::Generic("video context not initialized".into()))?;

        pic.date = self.pts.get();
        self.pts.increment(1);

        if (block.frame.flags & BLOCK_FLAG_INTERLACED_MASK) != 0 {
            pic.progressive = false;
            pic.nb_fields = if (block.frame.flags & BLOCK_FLAG_SINGLE_FIELD) != 0 {
                1
            } else {
                2
            };
            pic.top_field_first = (block.frame.flags & BLOCK_FLAG_TOP_FIELD_FIRST) != 0;
        } else {
            pic.progressive = true;
        }

        // Validate invariants required before re-opening the shared DXGI texture.
        if !pic.pic_sys.shared_handle.is_valid() {
            return Err(VlcError::InvalidArg(
                "D3D11 picture has invalid shared handle".into(),
            ));
        }
        if pic.pic_sys.processor_input || pic.pic_sys.processor_output {
            return Err(VlcError::InvalidArg(
                "D3D11 shared picture must not have processor views attached".into(),
            ));
        }
        if pic.pic_sys.textures[1].is_some() {
            return Err(VlcError::InvalidArg(
                "D3D11 shared picture must not have secondary texture[1]".into(),
            ));
        }

        let template = pic.pic_sys.textures[KNOWN_DXGI_INDEX]
            .as_ref()
            .ok_or_else(|| {
                VlcError::InvalidArg("D3D11 picture has no primary texture[0]".into())
            })?
            .clone();

        let shared_tex = if pic.pic_sys.own_handle {
            device_ops.open_shared_resource1(
                &self.dec_dev,
                pic.pic_sys.shared_handle,
                &template,
            )?
        } else {
            device_ops.open_shared_resource(
                &self.dec_dev,
                pic.pic_sys.shared_handle,
                &template,
            )?
        };

        // Replace the shared DXGI texture and video context with ones owned by our device.
        pic.pic_sys.textures[KNOWN_DXGI_INDEX] = Some(shared_tex);
        pic.vctx = Some(Arc::clone(active_vctx));

        for srv in &mut pic.pic_sys.render_src {
            *srv = None;
        }
        device_ops.allocate_resource_view(
            &self.dec_dev,
            output_format,
            &pic.pic_sys.textures,
            pic.pic_sys.slice_index,
            &mut pic.pic_sys.render_src,
        )?;

        sink.queue_video(pic);
        Ok(VlcDecStatus::Success)
    }

    /// Resets the PTS tracker on flush (`Flush`).
    pub fn flush(&mut self) {
        self.pts.set(VLC_TICK_INVALID);
    }

    /// Closes the decoder and releases held video context / device references (`D3D11CloseBlockDecoder`).
    pub fn close(mut self) {
        self.vctx = None;
        self.output_format = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_format(chroma: VlcFourcc, width: u32, height: u32, fps_num: u32, fps_den: u32) -> D3d11EsFormat {
        D3d11EsFormat {
            category: EsCategory::Video,
            codec: chroma,
            video: D3d11VideoFormat {
                chroma,
                width,
                height,
                visible_width: 0,
                visible_height: 0,
                x_offset: 0,
                y_offset: 0,
                frame_rate: fps_num,
                frame_rate_base: fps_den,
            },
        }
    }

    fn make_gpu_block(
        pts: VlcTick,
        dts: VlcTick,
        flags: u32,
        fmt: DxgiFormat,
        own_handle: bool,
        handle: u64,
    ) -> D3d11Block {
        let mut frame = VlcFrame::new(Vec::new());
        frame.pts = pts;
        frame.dts = dts;
        frame.flags = flags;

        let mut pic_sys = D3d11PictureSys::default();
        pic_sys.shared_handle = D3d11SharedHandle::Valid(handle);
        pic_sys.own_handle = own_handle;
        pic_sys.slice_index = 2;
        pic_sys.textures[0] = Some(D3d11Texture2D {
            id: 42,
            device_id: 1,
            format: fmt,
            width: 1920,
            height: 1080,
            array_size: 1,
            shared_handle: D3d11SharedHandle::Valid(handle),
        });

        D3d11Block::new(frame, D3d11Picture::new(pic_sys))
    }

    #[test]
    fn open_rejects_non_opaque_or_zero_dimensions_and_falls_back_fps() {
        let mut sink = VecD3d11DecoderSink::default();
        let dev = D3d11DecoderDevice::new(7);

        let non_opaque = make_format(VLC_CODEC_NV12, 1920, 1080, 30, 1);
        assert!(D3d11BlockDecoder::open(non_opaque, Some(dev.clone()), &mut sink).is_err());

        let zero_dim = make_format(VLC_CODEC_D3D11_OPAQUE, 0, 1080, 30, 1);
        assert!(D3d11BlockDecoder::open(zero_dim, Some(dev.clone()), &mut sink).is_err());

        let bgra = make_format(VLC_CODEC_D3D11_OPAQUE_BGRA, 1280, 720, 0, 0);
        let dec = D3d11BlockDecoder::open(bgra, Some(dev), &mut sink).expect("BGRA open succeeds");
        assert_eq!(dec.fmt_out.video.visible_width, 1280);
        assert_eq!(dec.fmt_out.video.visible_height, 720);
        assert_eq!(dec.pts.divider_num, 25);
        assert_eq!(dec.pts.divider_den, 1);
        assert_eq!(sink.updated_outputs.len(), 1);
        assert_eq!(dec.logs.len(), 1);
        dec.close();
    }

    #[test]
    fn decode_frame_tracks_pts_interlacing_and_shared_handles() {
        let mut sink = VecD3d11DecoderSink::default();
        let mut ops = DefaultD3d11DeviceOps::new();
        let dev = D3d11DecoderDevice::new(9);
        let fmt = make_format(VLC_CODEC_D3D11_OPAQUE, 1920, 1080, 25, 1);
        let mut dec = D3d11BlockDecoder::open(fmt, Some(dev), &mut sink).unwrap();

        // Drain (None) succeeds with no queued pictures.
        assert_eq!(
            dec.decode_frame(None, &mut ops, &mut sink).unwrap(),
            VlcDecStatus::Success
        );
        assert!(sink.queued_pictures.is_empty());

        // Block without PTS/DTS at stream start is dropped.
        let uninitialized =
            make_gpu_block(VLC_TICK_INVALID, VLC_TICK_INVALID, 0, DxgiFormat::Nv12, true, 0x100);
        assert_eq!(
            dec.decode_frame(Some(uninitialized), &mut ops, &mut sink).unwrap(),
            VlcDecStatus::Success
        );
        assert!(sink.queued_pictures.is_empty());

        // First valid PTS initializes output format, vctx, SRVs, and advances date by 40ms.
        let first = make_gpu_block(1_000_000, 900_000, 0, DxgiFormat::Nv12, true, 0x200);
        dec.decode_frame(Some(first), &mut ops, &mut sink).unwrap();

        // Second frame uses inferred PTS (1_040_000) and interlaced top-field-first single-field flags.
        let second = make_gpu_block(
            VLC_TICK_INVALID,
            VLC_TICK_INVALID,
            BLOCK_FLAG_TOP_FIELD_FIRST | BLOCK_FLAG_SINGLE_FIELD,
            DxgiFormat::Nv12,
            false,
            0x300,
        );
        dec.decode_frame(Some(second), &mut ops, &mut sink).unwrap();

        assert_eq!(sink.updated_outputs.len(), 1);
        assert_eq!(sink.queued_pictures.len(), 2);
        assert_eq!(ops.opened_via_device1, 1);
        assert_eq!(ops.opened_via_legacy, 1);

        let p0 = &sink.queued_pictures[0];
        assert_eq!(p0.date, 1_000_000);
        assert!(p0.progressive);
        assert_eq!(p0.pic_sys.textures[0].as_ref().unwrap().device_id, 9);
        assert!(p0.pic_sys.render_src[0].is_some());
        assert!(p0.pic_sys.render_src[1].is_some());
        assert!(p0.pic_sys.render_src[2].is_none());

        let p1 = &sink.queued_pictures[1];
        assert_eq!(p1.date, 1_040_000);
        assert!(!p1.progressive);
        assert_eq!(p1.nb_fields, 1);
        assert!(p1.top_field_first);
    }

    #[test]
    fn corrupted_discontinuity_and_flush_reset_pts() {
        let mut sink = VecD3d11DecoderSink::default();
        let mut ops = DefaultD3d11DeviceOps::new();
        let dev = D3d11DecoderDevice::new(3);
        let fmt = make_format(VLC_CODEC_D3D11_OPAQUE_10B, 1920, 1080, 30000, 1001);
        let mut dec = D3d11BlockDecoder::open(fmt, Some(dev), &mut sink).unwrap();

        // Corrupted block updates pts to dts then drops the block.
        let corrupt = make_gpu_block(
            2_000_000,
            500_000,
            BLOCK_FLAG_CORRUPTED,
            DxgiFormat::P010,
            true,
            0x400,
        );
        dec.decode_frame(Some(corrupt), &mut ops, &mut sink).unwrap();
        assert!(sink.queued_pictures.is_empty());
        assert_eq!(dec.pts.get(), 500_000);

        // Flush resets PTS to VLC_TICK_INVALID.
        dec.flush();
        assert_eq!(dec.pts.get(), VLC_TICK_INVALID);
    }

    #[test]
    fn unknown_dxgi_format_returns_error() {
        let mut sink = VecD3d11DecoderSink::default();
        let mut ops = DefaultD3d11DeviceOps::new();
        let dev = D3d11DecoderDevice::new(4);
        let fmt = make_format(VLC_CODEC_D3D11_OPAQUE, 640, 480, 30, 1);
        let mut dec = D3d11BlockDecoder::open(fmt, Some(dev), &mut sink).unwrap();

        let bad = make_gpu_block(10_000, 10_000, 0, DxgiFormat::Unknown, true, 0x500);
        let err = dec.decode_frame(Some(bad), &mut ops, &mut sink).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(dec.logs.len(), 1);
    }
}
