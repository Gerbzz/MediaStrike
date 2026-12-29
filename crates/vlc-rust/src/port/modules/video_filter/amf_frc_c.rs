// SPDX-License-Identifier: LGPL-2.1-or-later
//! Pure-Rust port of `videolan/vlc` `modules/video_filter/amf_frc.c`.
//!
//! Copyright © 2024 Videolabs, VLC authors and VideoLAN
//! Upstream author: Steve Lhomme <robux4@videolabs.io>
//!
//! AMD Advanced Media Framework (AMF) Frame Rate Conversion (FRC) video filter:
//! doubles frame rates of D3D11 opaque video surfaces on AMD GPUs using AMF's
//! `AMFFRC` component in `FRC_x2_PRESENT` mode (or prepended interpolation mode),
//! managing D3D11 picture contexts, texture array slice indices, and error-free
//! Bresenham `date_t` timestamp decrements.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream VLC module metadata constants (`vlc_module_begin` / `vlc_module_end`).
pub const MODULE_DESCRIPTION: &str = "AMD Frame Rate Doubler";
pub const MODULE_SHORTCUT: &str = "amf_frc";
pub const MODULE_SUBCATEGORY: &str = "video_vfilter";
pub const CFG_FRC_INDICATOR: &str = "frc-indicator";
pub const CFG_FRC_INDICATOR_TEXT: &str = "Show indicator";
pub const CFG_FRC_INDICATOR_DEFAULT: bool = false;
pub const FILTER_OPTIONS: &[&str] = &[CFG_FRC_INDICATOR];

/// AMD AMF FRC component identifier (`AMFFRC` in `<AMF/components/FRC.h>`).
pub const AMF_FRC_COMPONENT_ID: &str = "AMFFRC";

/// AMD AMF FRC property names (`<AMF/components/FRC.h>`).
pub const AMF_FRC_ENGINE_TYPE: &str = "EngineType";
pub const AMF_FRC_ENABLE_FALLBACK: &str = "EnableFallback";
pub const AMF_FRC_PROFILE: &str = "FrcProfile";
pub const AMF_FRC_MV_SEARCH_MODE: &str = "MvSearchMode";
pub const AMF_FRC_MODE: &str = "FrcMode";
pub const AMF_FRC_INDICATOR: &str = "FrcIndicator";

/// PCI vendor ID for AMD GPUs (`GPU_MANUFACTURER_AMD` in `dxgi_fmt.h`).
pub const GPU_MANUFACTURER_AMD: u32 = 0x1002;

/// Primary texture/resource slot index (`KNOWN_DXGI_INDEX` in `d3d11_fmt.h`).
pub const KNOWN_DXGI_INDEX: usize = 0;

/// Maximum shader resource views per D3D11 picture (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// D3D11VA opaque video chroma FourCCs (`vlc_fourcc.h`).
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DAGR");
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DA11");

/// Returns `true` when `chroma` is one of VLC's D3D11 opaque GPU surface formats.
pub const fn is_d3d11_opaque(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_D3D11_OPAQUE.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_10B.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_RGBA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_BGRA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_ALPHA.0
}

/// Windows/COM `GUID` representation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// `AMFVLCTextureArrayIndexGUID` from `modules/video_filter/amf_frc.c`.
pub const AMF_VLC_TEXTURE_ARRAY_INDEX_GUID: Guid = Guid {
    data1: 0x2811_5527,
    data2: 0xe7c3,
    data3: 0x4b66,
    data4: [0x99, 0xd3, 0x4f, 0x2a, 0xe6, 0xb4, 0x7f, 0xaf],
};

/// Subset of `DXGI_FORMAT` values used by D3D11 VLC video contexts and AMF.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    #[default]
    Unknown,
    Nv12,
    P010,
    P016,
    B8G8R8A8Unorm,
    R8G8B8A8Unorm,
    R10G10B10A2Unorm,
    R8Unorm,
    R8G8Unorm,
    R16Unorm,
    R16G16Unorm,
}

/// AMD AMF surface pixel format (`AMF_SURFACE_FORMAT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AmfSurfaceFormat {
    #[default]
    Unknown = 0,
    Nv12 = 1,
    P010 = 13,
    P016 = 14,
    Bgra = 7,
    Rgba = 8,
    R10g10b10a2 = 10,
}

/// Maps a `DXGI_FORMAT` to the matching AMF surface format (`DXGIToAMF` in `amf_helper.h`).
pub const fn dxgi_to_amf(fmt: DxgiFormat) -> AmfSurfaceFormat {
    match fmt {
        DxgiFormat::Nv12 => AmfSurfaceFormat::Nv12,
        DxgiFormat::P010 => AmfSurfaceFormat::P010,
        DxgiFormat::P016 => AmfSurfaceFormat::P016,
        DxgiFormat::B8G8R8A8Unorm => AmfSurfaceFormat::Bgra,
        DxgiFormat::R8G8B8A8Unorm => AmfSurfaceFormat::Rgba,
        DxgiFormat::R10G10B10A2Unorm => AmfSurfaceFormat::R10g10b10a2,
        _ => AmfSurfaceFormat::Unknown,
    }
}

/// D3D11/DXGI render format descriptor (`d3d_format_t` in `dxgi_fmt.h`).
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

static RENDER_FORMATS: &[D3dFormat] = &[
    D3dFormat {
        name: "NV12",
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
        name: "P010",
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
        name: "P016",
        format_texture: DxgiFormat::P016,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_10B,
        bits_per_channel: 16,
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
        name: "B8G8R8A8_UNORM",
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
        name: "R8G8B8A8_UNORM",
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
        name: "R10G10B10A2_UNORM",
        format_texture: DxgiFormat::R10G10B10A2Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_RGBA,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 2,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R10G10B10A2Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
];

/// Returns the static table of DXGI render formats (`DxgiGetRenderFormatList`).
pub fn dxgi_get_render_format_list() -> &'static [D3dFormat] {
    RENDER_FORMATS
}

/// AMF return code (`AMF_RESULT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum AmfResult {
    Ok = 0,
    Fail = 1,
    InvalidArg = 2,
    OutOfMemory = 3,
    NotSupported = 6,
    Repeat = 14,
    InputFull = 17,
}

impl fmt::Display for AmfResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}({})", self, *self as i32)
    }
}

/// AMF memory backing (`AMF_MEMORY_TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AmfMemoryType {
    Unknown,
    Host,
    Dx9,
    Dx11,
    OpenCl,
    OpenGl,
    Vulkan,
}

/// AMF surface plane selector (`AMF_PLANE_TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AmfPlaneType {
    Packed,
    Y,
    Uv,
    U,
    V,
}

/// AMF DX11 feature level selector (`AMF_DX11_0` / `AMF_DX11_1`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AmfDx11Version {
    Dx11_0,
    Dx11_1,
}

/// AMF FRC operating mode (`enum AMF_FRC_MODE_TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i64)]
pub enum AmfFrcModeType {
    FrcOff = 0,
    FrcOn = 1,
    FrcOnlyInterpolated = 2,
    FrcX2Present = 3,
}

/// AMF FRC compute engine type (`FRC_ENGINE_DX11`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i64)]
pub enum AmfFrcEngineType {
    Off = 0,
    Dx11 = 1,
    Dx12 = 2,
    OpenCl = 3,
}

/// AMF FRC quality profile (`FRC_PROFILE_HIGH`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i64)]
pub enum AmfFrcProfileType {
    Low = 0,
    High = 1,
    Super = 2,
}

/// AMF FRC motion-vector search mode (`FRC_MV_SEARCH_NATIVE`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i64)]
pub enum AmfFrcMvSearchModeType {
    Native = 0,
    Performance = 1,
}

/// Variant value passed to `AMFComponent::SetProperty` (`AMFVariantStruct`).
#[derive(Debug, Clone, PartialEq)]
pub enum AmfVariant {
    Bool(bool),
    Int64(i64),
    String(String),
}

/// Error-free timestamp tracker (`date_t` from `include/vlc_tick.h` & `src/misc/mtime.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DateT {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for DateT {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: 0,
            divider_den: 1,
            remainder: 0,
        }
    }
}

impl DateT {
    /// Initializes a `DateT` (`date_Init`).
    pub fn init(&mut self, divider_n: u32, divider_d: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_n;
        self.divider_den = divider_d;
        self.remainder = 0;
    }

    /// Changes the divider ratio while rescaling the remainder (`date_Change`).
    pub fn change(&mut self, divider_n: u32, divider_d: u32) {
        debug_assert!(self.divider_num != 0);
        if self.divider_num != 0 {
            let scaled = (self.remainder as u64) * (divider_n as u64) / (self.divider_num as u64);
            self.remainder = scaled as u32;
        }
        self.divider_num = divider_n;
        self.divider_den = divider_d;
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

    /// Increments the timestamp by `nb_samples` without long-term rounding drift (`date_Increment`).
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (nb_samples as i64)
            .saturating_mul(CLOCK_FREQ)
            .saturating_mul(self.divider_den as i64);
        let div_num = self.divider_num as i64;
        self.date = self.date.saturating_add(dividend / div_num);
        self.remainder = self.remainder.saturating_add((dividend % div_num) as u32);
        if self.remainder >= self.divider_num {
            self.date = self.date.saturating_add(1);
            self.remainder -= self.divider_num;
        }
        self.date
    }

    /// Decrements the timestamp by `nb_samples` without long-term rounding drift (`date_Decrement`).
    pub fn decrement(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (nb_samples as i64)
            .saturating_mul(CLOCK_FREQ)
            .saturating_mul(self.divider_den as i64);
        let div_num = self.divider_num as i64;
        self.date = self.date.saturating_sub(dividend / div_num);
        let rem_adjust = (dividend % div_num) as u32;
        if self.remainder < rem_adjust {
            self.date = self.date.saturating_sub(1);
            self.remainder = self.remainder.saturating_add(self.divider_num);
        }
        self.remainder -= rem_adjust;
        self.date
    }
}

/// Video stream format descriptor (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            frame_rate: 0,
            frame_rate_base: 0,
            sar_num: 1,
            sar_den: 1,
        }
    }
}

/// Checks whether two video formats are compatible (`video_format_IsSimilar`).
pub fn video_format_is_similar(a: &VideoFormat, b: &VideoFormat) -> bool {
    a.chroma == b.chroma
        && a.width == b.width
        && a.height == b.height
        && a.visible_width == b.visible_width
        && a.visible_height == b.visible_height
        && a.sar_num == b.sar_num
        && a.sar_den == b.sar_den
}

/// DXGI adapter descriptor (`DXGI_ADAPTER_DESC` subset).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DxgiAdapterDesc {
    pub description: String,
    pub vendor_id: u32,
    pub device_id: u32,
}

/// Safe handle representing an `ID3D11Texture2D` / `ID3D11Resource` with private metadata.
#[derive(Debug, Clone)]
pub struct D3d11Texture2D {
    pub id: u64,
    pub format: DxgiFormat,
    pub width: u32,
    pub height: u32,
    private_data: Arc<Mutex<HashMap<Guid, Vec<u8>>>>,
}

impl D3d11Texture2D {
    pub fn new(id: u64, format: DxgiFormat, width: u32, height: u32) -> Self {
        Self {
            id,
            format,
            width,
            height,
            private_data: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Mirrors `ID3D11Resource_SetPrivateData`.
    pub fn set_private_data(&self, guid: Guid, data: Vec<u8>) {
        if let Ok(mut map) = self.private_data.lock() {
            map.insert(guid, data);
        }
    }

    /// Reads private data attached to this texture resource.
    pub fn get_private_data(&self, guid: &Guid) -> Option<Vec<u8>> {
        self.private_data
            .lock()
            .ok()
            .and_then(|map| map.get(guid).cloned())
    }
}

/// Safe handle representing an `ID3D11ShaderResourceView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11ShaderResourceView {
    pub texture_id: u64,
    pub slice_index: u32,
    pub format: DxgiFormat,
}

/// Safe representation of `d3d11_device_t`.
#[derive(Debug, Clone)]
pub struct D3d11Device {
    pub adapter_desc: DxgiAdapterDesc,
    pub context_lock: Option<Arc<Mutex<()>>>,
}

impl D3d11Device {
    pub fn new(vendor_id: u32, description: impl Into<String>) -> Self {
        Self {
            adapter_desc: DxgiAdapterDesc {
                description: description.into(),
                vendor_id,
                device_id: 0,
            },
            context_lock: Some(Arc::new(Mutex::new(()))),
        }
    }

    /// Allocates shader resource views for valid texture planes (`D3D11_AllocateResourceView`).
    pub fn allocate_resource_view(
        &self,
        format: &D3dFormat,
        textures: &[Option<D3d11Texture2D>; DXGI_MAX_SHADER_VIEW],
        slice_index: u32,
    ) -> VlcResult<[Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW]> {
        let mut views: [Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW] = Default::default();
        for (idx, tex_opt) in textures.iter().enumerate() {
            if let Some(tex) = tex_opt {
                let view_fmt = if format.resource_format[idx] != DxgiFormat::Unknown {
                    format.resource_format[idx]
                } else {
                    format.format_texture
                };
                views[idx] = Some(D3d11ShaderResourceView {
                    texture_id: tex.id,
                    slice_index,
                    format: view_fmt,
                });
            }
        }
        Ok(views)
    }
}

/// Safe representation of `d3d11_decoder_device_t`.
#[derive(Debug, Clone)]
pub struct D3d11DecoderDevice {
    pub d3d_dev: D3d11Device,
}

/// Safe representation of `d3d11_video_context_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11VideoContext {
    pub format: DxgiFormat,
    pub secondary: DxgiFormat,
}

/// Safe representation of `vlc_video_context` holding D3D11 device + private context.
#[derive(Debug, Clone)]
pub struct VlcVideoContext {
    pub decoder_device: Option<Arc<D3d11DecoderDevice>>,
    pub d3d11_private: Option<D3d11VideoContext>,
}

/// Safe equivalent of `GetD3D11OpaqueContext(vctx)`.
pub fn get_d3d11_opaque_context(vctx: &VlcVideoContext) -> Option<Arc<D3d11DecoderDevice>> {
    vctx.decoder_device.clone()
}

/// Safe equivalent of `GetD3D11ContextPrivate(vctx)`.
pub fn get_d3d11_context_private(vctx: &VlcVideoContext) -> Option<&D3d11VideoContext> {
    vctx.d3d11_private.as_ref()
}

/// Safe representation of `picture_sys_d3d11_t`.
#[derive(Debug, Clone, Default)]
pub struct D3d11PictureSys {
    pub texture: [Option<D3d11Texture2D>; DXGI_MAX_SHADER_VIEW],
    pub slice_index: u32,
    pub render_src: [Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
    pub shared_handle: Option<u64>,
    pub own_handle: bool,
}

/// Safe representation of `struct d3d11amf_pic_context` (with automatic ref-counted cleanup).
#[derive(Clone)]
pub struct D3d11AmfPicContext {
    pub vctx: Option<Arc<VlcVideoContext>>,
    pub picsys: D3d11PictureSys,
    pub data: Option<Arc<dyn AmfDataObject>>,
}

impl fmt::Debug for D3d11AmfPicContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("D3d11AmfPicContext")
            .field("slice_index", &self.picsys.slice_index)
            .field("has_data", &self.data.is_some())
            .finish()
    }
}

/// Picture frame properties copied by `picture_CopyProperties`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PictureProperties {
    pub progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u8,
    pub force: bool,
}

/// Safe representation of VLC `picture_t` with intrusive singly-linked chain support.
#[derive(Debug, Clone)]
pub struct Picture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub props: PictureProperties,
    pub context: Option<D3d11AmfPicContext>,
    pub next: Option<Box<Picture>>,
}

impl Picture {
    pub fn new(format: VideoFormat) -> Self {
        Self {
            format,
            date: VLC_TICK_INVALID,
            props: PictureProperties::default(),
            context: None,
            next: None,
        }
    }

    pub fn with_d3d11_texture(format: VideoFormat, texture: D3d11Texture2D, slice_index: u32) -> Self {
        let mut picsys = D3d11PictureSys {
            slice_index,
            ..D3d11PictureSys::default()
        };
        picsys.texture[KNOWN_DXGI_INDEX] = Some(texture);
        Self {
            format,
            date: VLC_TICK_INVALID,
            props: PictureProperties::default(),
            context: Some(D3d11AmfPicContext {
                vctx: None,
                picsys,
                data: None,
            }),
            next: None,
        }
    }

    /// Mirrors `picture_CopyProperties(dst, src)`.
    pub fn copy_properties(&mut self, src: &Picture) {
        self.date = src.date;
        self.props = src.props;
    }

    /// Mirrors `vlc_picture_chain_AppendChain(head, tail)`.
    pub fn append_chain(&mut self, tail: Picture) {
        let mut cur = self;
        while let Some(ref mut next_pic) = cur.next {
            cur = next_pic;
        }
        cur.next = Some(Box::new(tail));
    }

    /// Flattens a picture chain into an ordered `Vec<Picture>` for inspection/consumption.
    pub fn into_chain_vec(mut self) -> Vec<Picture> {
        let mut out = Vec::new();
        loop {
            let next = self.next.take();
            out.push(self);
            match next {
                Some(n) => self = *n,
                None => break,
            }
        }
        out
    }

    /// Mirrors `ActiveD3D11PictureSys(p_pic)`.
    pub fn active_d3d11_sys(&self) -> Option<&D3d11PictureSys> {
        self.context.as_ref().map(|c| &c.picsys)
    }
}

/// Handle representing a submitted `AMFSurface` created from a DX11 texture.
#[derive(Debug, Clone)]
pub struct AmfSurfaceHandle {
    pub texture: D3d11Texture2D,
}

/// Trait representing an AMF output buffer (`AMFData` / `AMFSurface`).
pub trait AmfDataObject: Send + Sync {
    fn get_memory_type(&self) -> AmfMemoryType;
    fn plane_texture(&self, plane: AmfPlaneType) -> Option<D3d11Texture2D>;
}

/// Trait representing an AMF component (`AMFComponent` for `AMFFRC`).
pub trait AmfComponentBackend: Send {
    fn set_property(&mut self, name: &str, value: AmfVariant) -> AmfResult;
    fn init(&mut self, format: AmfSurfaceFormat, width: u32, height: u32) -> AmfResult;
    fn submit_input(&mut self, surface: &AmfSurfaceHandle) -> AmfResult;
    /// Returns `Ok((data, repeat))` where `repeat == true` corresponds to `AMF_REPEAT`.
    fn query_output(&mut self) -> Result<(Arc<dyn AmfDataObject>, bool), AmfResult>;
}

/// Trait representing an AMF context (`AMFContext` + `AMFFactory`).
pub trait AmfContextBackend: Send {
    fn version(&self) -> u64;
    fn init_dx11(&mut self, device: &D3d11Device, version: AmfDx11Version) -> AmfResult;
    fn create_component(&mut self, component_id: &str) -> Result<Box<dyn AmfComponentBackend>, AmfResult>;
    fn create_surface_from_dx11_native(
        &mut self,
        texture: &D3d11Texture2D,
    ) -> Result<AmfSurfaceHandle, AmfResult>;
}

/// Factory trait corresponding to `vlc_AMFCreateContext` / `vlc_AMFReleaseContext`.
pub trait AmfRuntimeProvider {
    fn create_context(&self) -> VlcResult<Box<dyn AmfContextBackend>>;
}

/// Diagnostic log entry emitted by the filter (`msg_Err`, `msg_Warn`, `msg_Dbg`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum FilterLogLevel {
    Debug,
    Warn,
    Error,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FilterLogEntry {
    pub level: FilterLogLevel,
    pub message: String,
}

/// Configuration passed when opening `AmfFrcFilter` (`D3D11CreateAMFFRC`).
#[derive(Debug, Clone)]
pub struct AmfFrcOpenConfig {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx_in: Option<Arc<VlcVideoContext>>,
    pub options: HashMap<String, VlcValue>,
}

/// Internal filter state (`struct filter_sys_t`).
struct FilterSys {
    amf_context: Box<dyn AmfContextBackend>,
    amf_frc: Box<dyn AmfComponentBackend>,
    cfg: D3dFormat,
    mode: AmfFrcModeType,
    source_rate: bool,
    next_output_pts: DateT,
}

/// Safe pure-Rust AMD AMF Frame Rate Doubler filter (`amf_frc.c`).
pub struct AmfFrcFilter {
    sys: FilterSys,
    fmt_out: VideoFormat,
    vctx_in: Arc<VlcVideoContext>,
    vctx_out: Arc<VlcVideoContext>,
    logs: Vec<FilterLogEntry>,
}

impl AmfFrcFilter {
    /// Opens and configures the AMF FRC filter (`D3D11CreateAMFFRC`).
    pub fn open(
        open_cfg: AmfFrcOpenConfig,
        runtime: &dyn AmfRuntimeProvider,
    ) -> VlcResult<Self> {
        let mut logs = Vec::new();

        if !is_d3d11_opaque(open_cfg.fmt_in.chroma) {
            return Err(VlcError::Generic("input chroma is not D3D11 opaque".into()));
        }

        let vctx_in = open_cfg
            .vctx_in
            .ok_or_else(|| VlcError::Generic("missing input video context".into()))?;

        let vctx_sys = get_d3d11_context_private(&vctx_in)
            .ok_or_else(|| VlcError::Generic("missing D3D11 video context private data".into()))?;

        if !video_format_is_similar(&open_cfg.fmt_in, &open_cfg.fmt_out) {
            return Err(VlcError::Generic("input and output video formats are not similar".into()));
        }

        let dev_sys = get_d3d11_opaque_context(&vctx_in)
            .ok_or_else(|| VlcError::Generic("missing D3D11 decoder device".into()))?;

        if dev_sys.d3d_dev.adapter_desc.vendor_id != GPU_MANUFACTURER_AMD {
            return Err(VlcError::Unsupported(
                "AMF filter only supported with AMD GPUs".into(),
            ));
        }

        let frc_indicator = match open_cfg.options.get(CFG_FRC_INDICATOR) {
            Some(VlcValue::Bool(b)) => *b,
            _ => CFG_FRC_INDICATOR_DEFAULT,
        };

        let mode = AmfFrcModeType::FrcX2Present;
        let input_format = vctx_sys.format;

        let d3d_cfg = dxgi_get_render_format_list()
            .iter()
            .copied()
            .find(|cfg| cfg.format_texture == input_format && is_d3d11_opaque(cfg.fourcc))
            .ok_or_else(|| VlcError::Generic("no matching D3D11 opaque render format".into()))?;

        let amf_fmt = dxgi_to_amf(input_format);
        if amf_fmt == AmfSurfaceFormat::Unknown {
            return Err(VlcError::Generic(format!(
                "Unsupported DXGI format {}",
                d3d_cfg.name
            )));
        }

        let mut amf_context = runtime.create_context()?;
        let res = amf_context.init_dx11(&dev_sys.d3d_dev, AmfDx11Version::Dx11_0);
        if res != AmfResult::Ok {
            return Err(VlcError::Generic(format!("AMF InitDX11 failed (err={res})")));
        }

        let mut amf_frc = amf_context
            .create_component(AMF_FRC_COMPONENT_ID)
            .map_err(|e| VlcError::Generic(format!("CreateComponent(AMFFRC) failed (err={e})")))?;

        let props: [(&str, AmfVariant); 6] = [
            (
                AMF_FRC_ENGINE_TYPE,
                AmfVariant::Int64(AmfFrcEngineType::Dx11 as i64),
            ),
            (AMF_FRC_ENABLE_FALLBACK, AmfVariant::Bool(false)),
            (
                AMF_FRC_PROFILE,
                AmfVariant::Int64(AmfFrcProfileType::High as i64),
            ),
            (
                AMF_FRC_MV_SEARCH_MODE,
                AmfVariant::Int64(AmfFrcMvSearchModeType::Native as i64),
            ),
            (AMF_FRC_MODE, AmfVariant::Int64(mode as i64)),
            (AMF_FRC_INDICATOR, AmfVariant::Bool(frc_indicator)),
        ];

        for (name, val) in props {
            let prop_res = amf_frc.set_property(name, val);
            if prop_res != AmfResult::Ok {
                return Err(VlcError::Generic(format!(
                    "Failed to set FRC property {name} (err={prop_res})"
                )));
            }
        }

        let init_res = amf_frc.init(amf_fmt, open_cfg.fmt_in.width, open_cfg.fmt_in.height);
        if init_res != AmfResult::Ok {
            return Err(VlcError::Generic(format!(
                "AMF FRC Init failed (err={init_res})"
            )));
        }

        let mut fmt_out = open_cfg.fmt_out;
        let source_rate = fmt_out.frame_rate_base != 0 && fmt_out.frame_rate != 0;
        if !source_rate {
            logs.push(FilterLogEntry {
                level: FilterLogLevel::Warn,
                message: "Missing frame rate, assuming 25fps source".into(),
            });
            fmt_out.frame_rate = 25;
            fmt_out.frame_rate_base = 1;
        }
        fmt_out.frame_rate = fmt_out.frame_rate.saturating_mul(2);

        let mut next_output_pts = DateT::default();
        next_output_pts.init(fmt_out.frame_rate, fmt_out.frame_rate_base);

        let vctx_out = Arc::clone(&vctx_in);

        Ok(Self {
            sys: FilterSys {
                amf_context,
                amf_frc,
                cfg: d3d_cfg,
                mode,
                source_rate,
                next_output_pts,
            },
            fmt_out,
            vctx_in,
            vctx_out,
            logs,
        })
    }

    /// Returns the doubled output video format.
    pub fn output_format(&self) -> &VideoFormat {
        &self.fmt_out
    }

    /// Returns whether the input had a valid non-zero frame rate (`sys->source_rate`).
    pub fn has_source_rate(&self) -> bool {
        self.sys.source_rate
    }

    /// Returns the current operating mode (`sys->mode`).
    pub fn mode(&self) -> AmfFrcModeType {
        self.sys.mode
    }

    /// Overrides the FRC operating mode (e.g. for testing `FRC_ONLY_INTERPOLATED` vs `FRC_x2_PRESENT`).
    pub fn set_mode(&mut self, mode: AmfFrcModeType) {
        self.sys.mode = mode;
    }

    /// Returns accumulated diagnostic log entries.
    pub fn logs(&self) -> &[FilterLogEntry] {
        &self.logs
    }

    /// Builds an output `Picture` backed by the AMF DX11 texture (`PictureFromTexture`).
    fn picture_from_texture(
        &mut self,
        d3d_dev: &D3d11Device,
        out: D3d11Texture2D,
        data: Arc<dyn AmfDataObject>,
    ) -> Option<Picture> {
        let mut picsys = D3d11PictureSys::default();
        picsys.texture[KNOWN_DXGI_INDEX] = Some(out);
        picsys.shared_handle = None;

        match d3d_dev.allocate_resource_view(&self.sys.cfg, &picsys.texture, 0) {
            Ok(views) => picsys.render_src = views,
            Err(err) => {
                self.logs.push(FilterLogEntry {
                    level: FilterLogLevel::Error,
                    message: format!("Failed to allocate resource view: {err}"),
                });
                return None;
            }
        }

        let mut dst = Picture::new(self.fmt_out.clone());
        dst.context = Some(D3d11AmfPicContext {
            vctx: Some(Arc::clone(&self.vctx_out)),
            picsys,
            data: Some(data),
        });
        Some(dst)
    }

    /// Submits one D3D11 frame to AMF FRC and returns the output picture (or chain) (`Filter`).
    pub fn filter(&mut self, mut p_pic: Picture) -> Picture {
        let (resource, slice_index) = match p_pic.active_d3d11_sys() {
            Some(sys) => match &sys.texture[KNOWN_DXGI_INDEX] {
                Some(tex) => (tex.clone(), sys.slice_index),
                None => {
                    self.logs.push(FilterLogEntry {
                        level: FilterLogLevel::Error,
                        message: "missing input D3D11 texture".into(),
                    });
                    return p_pic;
                }
            },
            None => {
                self.logs.push(FilterLogEntry {
                    level: FilterLogLevel::Error,
                    message: "missing D3D11 picture context".into(),
                });
                return p_pic;
            }
        };

        let dev_sys = match get_d3d11_opaque_context(&self.vctx_in) {
            Some(dev) => dev,
            None => {
                self.logs.push(FilterLogEntry {
                    level: FilterLogLevel::Error,
                    message: "missing D3D11 opaque context".into(),
                });
                return p_pic;
            }
        };

        let submit_surface = match self
            .sys
            .amf_context
            .create_surface_from_dx11_native(&resource)
        {
            Ok(surface) => surface,
            Err(res) => {
                self.logs.push(FilterLogEntry {
                    level: FilterLogLevel::Error,
                    message: format!("filter surface allocation failed (err={res})"),
                });
                return p_pic;
            }
        };

        resource.set_private_data(
            AMF_VLC_TEXTURE_ARRAY_INDEX_GUID,
            slice_index.to_le_bytes().to_vec(),
        );

        let submit_res = self.sys.amf_frc.submit_input(&submit_surface);
        drop(submit_surface);

        if submit_res == AmfResult::InputFull {
            self.logs.push(FilterLogEntry {
                level: FilterLogLevel::Debug,
                message: "filter input full, skip this frame".into(),
            });
            return p_pic;
        }
        if submit_res != AmfResult::Ok {
            self.logs.push(FilterLogEntry {
                level: FilterLogLevel::Error,
                message: format!("filter input failed (err={submit_res})"),
            });
            return p_pic;
        }

        self.sys.next_output_pts.set(p_pic.date);
        let mut got_output = self.sys.mode != AmfFrcModeType::FrcX2Present;

        loop {
            let query_result = {
                let _lock_guard = dev_sys
                    .d3d_dev
                    .context_lock
                    .as_ref()
                    .and_then(|m| m.lock().ok());
                self.sys.amf_frc.query_output()
            };

            let (amf_output, repeat) = match query_result {
                Ok(pair) => pair,
                Err(res) => {
                    self.logs.push(FilterLogEntry {
                        level: FilterLogLevel::Error,
                        message: format!("filter gave no output (err={res})"),
                    });
                    break;
                }
            };

            if amf_output.get_memory_type() != AmfMemoryType::Dx11 {
                self.logs.push(FilterLogEntry {
                    level: FilterLogLevel::Error,
                    message: "AMF output memory type is not DX11".into(),
                });
                break;
            }

            let out_tex = match amf_output.plane_texture(AmfPlaneType::Packed) {
                Some(t) => t,
                None => {
                    self.logs.push(FilterLogEntry {
                        level: FilterLogLevel::Error,
                        message: "AMF output missing packed DX11 plane".into(),
                    });
                    break;
                }
            };

            let Some(mut dst) = self.picture_from_texture(&dev_sys.d3d_dev, out_tex, amf_output) else {
                break;
            };

            dst.copy_properties(&p_pic);
            if !got_output {
                p_pic = dst;
                got_output = true;
            } else if self.sys.mode == AmfFrcModeType::FrcX2Present {
                // The first frame is the interpolated one with the previous frame.
                dst.date = self.sys.next_output_pts.get();
                p_pic.date = self.sys.next_output_pts.decrement(1);
                p_pic.append_chain(dst);
            } else {
                // Past interpolated then source.
                dst.date = self.sys.next_output_pts.decrement(1);
                dst.append_chain(p_pic);
                p_pic = dst;
            }

            if !repeat {
                break;
            }
        }

        p_pic
    }

    /// Explicitly closes and releases filter resources (`D3D11CloseAMFFRC`).
    pub fn close(self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct TestAmfData {
        tex: D3d11Texture2D,
    }

    impl AmfDataObject for TestAmfData {
        fn get_memory_type(&self) -> AmfMemoryType {
            AmfMemoryType::Dx11
        }

        fn plane_texture(&self, plane: AmfPlaneType) -> Option<D3d11Texture2D> {
            match plane {
                AmfPlaneType::Packed => Some(self.tex.clone()),
                _ => None,
            }
        }
    }

    struct TestAmfFrcComponent {
        props: HashMap<String, AmfVariant>,
        initialized: Option<(AmfSurfaceFormat, u32, u32)>,
        outputs: VecDeque<(D3d11Texture2D, bool)>,
        next_tex_id: u64,
    }

    impl AmfComponentBackend for TestAmfFrcComponent {
        fn set_property(&mut self, name: &str, value: AmfVariant) -> AmfResult {
            self.props.insert(name.to_string(), value);
            AmfResult::Ok
        }

        fn init(&mut self, format: AmfSurfaceFormat, width: u32, height: u32) -> AmfResult {
            self.initialized = Some((format, width, height));
            AmfResult::Ok
        }

        fn submit_input(&mut self, surface: &AmfSurfaceHandle) -> AmfResult {
            let t1 = D3d11Texture2D::new(
                self.next_tex_id,
                surface.texture.format,
                surface.texture.width,
                surface.texture.height,
            );
            self.next_tex_id += 1;
            let t2 = D3d11Texture2D::new(
                self.next_tex_id,
                surface.texture.format,
                surface.texture.width,
                surface.texture.height,
            );
            self.next_tex_id += 1;
            self.outputs.push_back((t1, true));
            self.outputs.push_back((t2, false));
            AmfResult::Ok
        }

        fn query_output(&mut self) -> Result<(Arc<dyn AmfDataObject>, bool), AmfResult> {
            match self.outputs.pop_front() {
                Some((tex, repeat)) => Ok((Arc::new(TestAmfData { tex }), repeat)),
                None => Err(AmfResult::Fail),
            }
        }
    }

    struct TestAmfContext {
        dx11_inited: bool,
    }

    impl AmfContextBackend for TestAmfContext {
        fn version(&self) -> u64 {
            0x0001_0004_0022_0000
        }

        fn init_dx11(&mut self, _device: &D3d11Device, _version: AmfDx11Version) -> AmfResult {
            self.dx11_inited = true;
            AmfResult::Ok
        }

        fn create_component(
            &mut self,
            component_id: &str,
        ) -> Result<Box<dyn AmfComponentBackend>, AmfResult> {
            if component_id != AMF_FRC_COMPONENT_ID || !self.dx11_inited {
                return Err(AmfResult::NotSupported);
            }
            Ok(Box::new(TestAmfFrcComponent {
                props: HashMap::new(),
                initialized: None,
                outputs: VecDeque::new(),
                next_tex_id: 100,
            }))
        }

        fn create_surface_from_dx11_native(
            &mut self,
            texture: &D3d11Texture2D,
        ) -> Result<AmfSurfaceHandle, AmfResult> {
            Ok(AmfSurfaceHandle {
                texture: texture.clone(),
            })
        }
    }

    struct TestAmfRuntime;

    impl AmfRuntimeProvider for TestAmfRuntime {
        fn create_context(&self) -> VlcResult<Box<dyn AmfContextBackend>> {
            Ok(Box::new(TestAmfContext { dx11_inited: false }))
        }
    }

    fn make_vctx(vendor_id: u32, dxgi_fmt: DxgiFormat) -> Arc<VlcVideoContext> {
        Arc::new(VlcVideoContext {
            decoder_device: Some(Arc::new(D3d11DecoderDevice {
                d3d_dev: D3d11Device::new(vendor_id, "Test GPU"),
            })),
            d3d11_private: Some(D3d11VideoContext {
                format: dxgi_fmt,
                secondary: DxgiFormat::Unknown,
            }),
        })
    }

    #[test]
    fn constants_and_format_mappings() {
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_10B));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_RGBA));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_BGRA));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_ALPHA));
        assert!(!is_d3d11_opaque(VlcFourcc::from_bytes(*b"NV12")));

        assert_eq!(dxgi_to_amf(DxgiFormat::Nv12), AmfSurfaceFormat::Nv12);
        assert_eq!(dxgi_to_amf(DxgiFormat::P010), AmfSurfaceFormat::P010);
        assert_eq!(dxgi_to_amf(DxgiFormat::B8G8R8A8Unorm), AmfSurfaceFormat::Bgra);
        assert_eq!(dxgi_to_amf(DxgiFormat::R8Unorm), AmfSurfaceFormat::Unknown);

        assert_eq!(AMF_VLC_TEXTURE_ARRAY_INDEX_GUID.data1, 0x2811_5527);
        assert_eq!(GPU_MANUFACTURER_AMD, 0x1002);
    }

    #[test]
    fn rejects_non_amd_gpu_and_defaults_missing_fps_to_50() {
        let fmt = VideoFormat {
            chroma: VLC_CODEC_D3D11_OPAQUE,
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            frame_rate: 0,
            frame_rate_base: 0,
            sar_num: 1,
            sar_den: 1,
        };

        let non_amd = AmfFrcOpenConfig {
            fmt_in: fmt.clone(),
            fmt_out: fmt.clone(),
            vctx_in: Some(make_vctx(0x10DE, DxgiFormat::Nv12)),
            options: HashMap::new(),
        };
        let err = AmfFrcFilter::open(non_amd, &TestAmfRuntime)
            .err()
            .expect("non-AMD GPU must be rejected");
        assert!(matches!(err, VlcError::Unsupported(_)));

        let amd_missing_fps = AmfFrcOpenConfig {
            fmt_in: fmt.clone(),
            fmt_out: fmt,
            vctx_in: Some(make_vctx(GPU_MANUFACTURER_AMD, DxgiFormat::Nv12)),
            options: HashMap::new(),
        };
        let filter = AmfFrcFilter::open(amd_missing_fps, &TestAmfRuntime)
            .expect("AMD GPU with NV12 should open");
        assert!(!filter.has_source_rate());
        assert_eq!(filter.output_format().frame_rate, 50);
        assert_eq!(filter.output_format().frame_rate_base, 1);
        assert_eq!(filter.logs().len(), 1);
    }

    #[test]
    fn filter_doubles_frames_and_computes_bresenham_pts() {
        let fmt = VideoFormat {
            chroma: VLC_CODEC_D3D11_OPAQUE,
            width: 1280,
            height: 720,
            visible_width: 1280,
            visible_height: 720,
            frame_rate: 30,
            frame_rate_base: 1,
            sar_num: 1,
            sar_den: 1,
        };
        let mut opts = HashMap::new();
        opts.insert(CFG_FRC_INDICATOR.to_string(), VlcValue::Bool(true));

        let mut filter = AmfFrcFilter::open(
            AmfFrcOpenConfig {
                fmt_in: fmt.clone(),
                fmt_out: fmt.clone(),
                vctx_in: Some(make_vctx(GPU_MANUFACTURER_AMD, DxgiFormat::Nv12)),
                options: opts,
            },
            &TestAmfRuntime,
        )
        .expect("filter should open");

        assert!(filter.has_source_rate());
        assert_eq!(filter.output_format().frame_rate, 60);

        let in_tex = D3d11Texture2D::new(7, DxgiFormat::Nv12, 1280, 720);
        let mut pic = Picture::with_d3d11_texture(fmt, in_tex.clone(), 3);
        pic.date = 1_000_000;
        pic.props.progressive = true;

        let out_chain = filter.filter(pic).into_chain_vec();
        assert_eq!(out_chain.len(), 2);

        // Slice index 3 must be recorded on the input D3D11 texture private data.
        assert_eq!(
            in_tex.get_private_data(&AMF_VLC_TEXTURE_ARRAY_INDEX_GUID),
            Some(3u32.to_le_bytes().to_vec())
        );

        // At 60fps (doubled from 30fps), each half-frame step is 1_000_000 / 60 = 16666.666... us.
        // Interpolated frame precedes source frame: 1_000_000 - 16_667 = 983_333.
        assert_eq!(out_chain[0].date, 983_333);
        assert_eq!(out_chain[1].date, 1_000_000);
        assert!(out_chain[0].props.progressive);
        assert!(out_chain[1].props.progressive);
    }

    #[test]
    fn date_t_increment_decrement_roundtrip() {
        let mut d = DateT::default();
        d.init(60, 1);
        d.set(2_000_000);
        for _ in 0..60 {
            d.decrement(1);
        }
        assert_eq!(d.get(), 1_000_000);
        for _ in 0..60 {
            d.increment(1);
        }
        assert_eq!(d.get(), 2_000_000);
    }

    #[test]
    fn input_full_skips_frame_and_only_interpolated_prepends_frame() {
        struct InputFullComponent;
        impl AmfComponentBackend for InputFullComponent {
            fn set_property(&mut self, _name: &str, _value: AmfVariant) -> AmfResult {
                AmfResult::Ok
            }
            fn init(&mut self, _format: AmfSurfaceFormat, _width: u32, _height: u32) -> AmfResult {
                AmfResult::Ok
            }
            fn submit_input(&mut self, _surface: &AmfSurfaceHandle) -> AmfResult {
                AmfResult::InputFull
            }
            fn query_output(&mut self) -> Result<(Arc<dyn AmfDataObject>, bool), AmfResult> {
                Err(AmfResult::Fail)
            }
        }

        struct InputFullContext;
        impl AmfContextBackend for InputFullContext {
            fn version(&self) -> u64 {
                1
            }
            fn init_dx11(&mut self, _device: &D3d11Device, _version: AmfDx11Version) -> AmfResult {
                AmfResult::Ok
            }
            fn create_component(
                &mut self,
                _component_id: &str,
            ) -> Result<Box<dyn AmfComponentBackend>, AmfResult> {
                Ok(Box::new(InputFullComponent))
            }
            fn create_surface_from_dx11_native(
                &mut self,
                texture: &D3d11Texture2D,
            ) -> Result<AmfSurfaceHandle, AmfResult> {
                Ok(AmfSurfaceHandle {
                    texture: texture.clone(),
                })
            }
        }

        struct InputFullRuntime;
        impl AmfRuntimeProvider for InputFullRuntime {
            fn create_context(&self) -> VlcResult<Box<dyn AmfContextBackend>> {
                Ok(Box::new(InputFullContext))
            }
        }

        let fmt = VideoFormat {
            chroma: VLC_CODEC_D3D11_OPAQUE,
            width: 640,
            height: 360,
            visible_width: 640,
            visible_height: 360,
            frame_rate: 30,
            frame_rate_base: 1,
            sar_num: 1,
            sar_den: 1,
        };

        let mut full_filter = AmfFrcFilter::open(
            AmfFrcOpenConfig {
                fmt_in: fmt.clone(),
                fmt_out: fmt.clone(),
                vctx_in: Some(make_vctx(GPU_MANUFACTURER_AMD, DxgiFormat::Nv12)),
                options: HashMap::new(),
            },
            &InputFullRuntime,
        )
        .expect("input-full test filter should open");

        let tex = D3d11Texture2D::new(42, DxgiFormat::Nv12, 640, 360);
        let mut pic = Picture::with_d3d11_texture(fmt.clone(), tex, 0);
        pic.date = 500_000;
        let out = full_filter.filter(pic).into_chain_vec();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].date, 500_000);
        assert!(full_filter
            .logs()
            .iter()
            .any(|l| l.level == FilterLogLevel::Debug && l.message.contains("input full")));

        // Verify non-x2 mode prepends interpolated frame before source frame.
        let mut interp_filter = AmfFrcFilter::open(
            AmfFrcOpenConfig {
                fmt_in: fmt.clone(),
                fmt_out: fmt.clone(),
                vctx_in: Some(make_vctx(GPU_MANUFACTURER_AMD, DxgiFormat::Nv12)),
                options: HashMap::new(),
            },
            &TestAmfRuntime,
        )
        .expect("interp filter should open");
        interp_filter.set_mode(AmfFrcModeType::FrcOnlyInterpolated);
        let mut src_pic = Picture::with_d3d11_texture(
            fmt,
            D3d11Texture2D::new(9, DxgiFormat::Nv12, 640, 360),
            0,
        );
        src_pic.date = 1_000_000;
        let chain = interp_filter.filter(src_pic).into_chain_vec();
        assert_eq!(chain.len(), 3);
        assert_eq!(chain[2].date, 1_000_000);
        assert!(chain[0].date < chain[1].date && chain[1].date < chain[2].date);
    }
}
