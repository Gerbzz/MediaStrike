//! Pure-Rust port of `videolan/vlc` `modules/video_filter/amf_vqenhancer.c`.
//!
//! SPDX-License-Identifier: LGPL-2.1-or-later
//! Upstream provenance: `modules/video_filter/amf_vqenhancer.c`
//! ("amf_vqenhancer: Enhance video with low bitrates", Copyright (C) 2024
//! Videolabs, VLC authors and VideoLAN; Author: Steve Lhomme).
//!
//! Also incorporates the directly referenced inline definitions from:
//! - `modules/hw/amf/amf_helper.h` (`vlc_amf_context`, `DXGIToAMF`)
//! - `modules/video_chroma/d3d11_fmt.h` (`is_d3d11_opaque`, `d3d11_device_t`,
//!   `picture_sys_d3d11_t`, `d3d11_pic_context`, `KNOWN_DXGI_INDEX`)
//! - `modules/video_chroma/dxgi_fmt.h` (`GPU_MANUFACTURER_AMD`, `d3d_format_t`,
//!   `DXGI_MAX_SHADER_VIEW`)

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Module description (`set_description(N_("AMD VQ Enhancer"))`).
pub const MODULE_DESCRIPTION: &str = "AMD VQ Enhancer";
/// Module shortcut (`add_shortcut("amf_vqenhancer")`).
pub const MODULE_SHORTCUT: &str = "amf_vqenhancer";
/// Module subcategory (`SUBCAT_VIDEO_VFILTER`).
pub const SUBCAT_VIDEO_VFILTER: &str = "video_vfilter";

/// PCI vendor ID for AMD GPUs (`GPU_MANUFACTURER_AMD` in `dxgi_fmt.h`).
pub const GPU_MANUFACTURER_AMD: u32 = 0x1002;

/// Primary texture/resource index for known DXGI formats (`KNOWN_DXGI_INDEX`).
pub const KNOWN_DXGI_INDEX: usize = 0;

/// Maximum shader resource views per D3D11 picture (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// FourCC for D3D11 opaque 8-bit 4:2:0 (`VLC_CODEC_D3D11_OPAQUE`).
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");
/// FourCC for D3D11 opaque 10-bit 4:2:0 (`VLC_CODEC_D3D11_OPAQUE_10B`).
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");
/// FourCC for D3D11 opaque RGBA (`VLC_CODEC_D3D11_OPAQUE_RGBA`).
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");
/// FourCC for D3D11 opaque BGRA (`VLC_CODEC_D3D11_OPAQUE_BGRA`).
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DAGR");
/// FourCC for D3D11 opaque 8-bit 4:2:0 with alpha (`VLC_CODEC_D3D11_OPAQUE_ALPHA`).
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DA11");

/// Returns `true` if `chroma` is one of VLC's opaque D3D11 GPU chromas
/// (`is_d3d11_opaque` in `d3d11_fmt.h`).
pub const fn is_d3d11_opaque(chroma: VlcFourcc) -> bool {
    let v = chroma.0;
    v == VLC_CODEC_D3D11_OPAQUE.0
        || v == VLC_CODEC_D3D11_OPAQUE_10B.0
        || v == VLC_CODEC_D3D11_OPAQUE_RGBA.0
        || v == VLC_CODEC_D3D11_OPAQUE_BGRA.0
        || v == VLC_CODEC_D3D11_OPAQUE_ALPHA.0
}

/// Subset of Windows `DXGI_FORMAT` values referenced by D3D11/AMF video filters.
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
    R16G16B16A16Unorm,
    Yuy2,
    Ayuv,
    Y210,
    Y410,
    Opaque420,
}

impl DxgiFormat {
    /// Human-readable DXGI format name for diagnostics.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "DXGI_FORMAT_UNKNOWN",
            Self::Nv12 => "DXGI_FORMAT_NV12",
            Self::P010 => "DXGI_FORMAT_P010",
            Self::P016 => "DXGI_FORMAT_P016",
            Self::B8G8R8A8Unorm => "DXGI_FORMAT_B8G8R8A8_UNORM",
            Self::R8G8B8A8Unorm => "DXGI_FORMAT_R8G8B8A8_UNORM",
            Self::R10G10B10A2Unorm => "DXGI_FORMAT_R10G10B10A2_UNORM",
            Self::R8Unorm => "DXGI_FORMAT_R8_UNORM",
            Self::R8G8Unorm => "DXGI_FORMAT_R8G8_UNORM",
            Self::R16Unorm => "DXGI_FORMAT_R16_UNORM",
            Self::R16G16Unorm => "DXGI_FORMAT_R16G16_UNORM",
            Self::R16G16B16A16Unorm => "DXGI_FORMAT_R16G16B16A16_UNORM",
            Self::Yuy2 => "DXGI_FORMAT_YUY2",
            Self::Ayuv => "DXGI_FORMAT_AYUV",
            Self::Y210 => "DXGI_FORMAT_Y210",
            Self::Y410 => "DXGI_FORMAT_Y410",
            Self::Opaque420 => "DXGI_FORMAT_420_OPAQUE",
        }
    }
}

/// AMF surface pixel format (`AMF_SURFACE_FORMAT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AmfSurfaceFormat {
    #[default]
    Unknown,
    Nv12,
    P010,
    P016,
    Bgra,
    Rgba,
    R10G10B10A2,
}

/// Maps a `DXGI_FORMAT` to an `AMF_SURFACE_FORMAT` (`DXGIToAMF` in `amf_helper.h`).
pub const fn dxgi_to_amf(fmt: DxgiFormat) -> AmfSurfaceFormat {
    match fmt {
        DxgiFormat::Nv12 => AmfSurfaceFormat::Nv12,
        DxgiFormat::P010 => AmfSurfaceFormat::P010,
        DxgiFormat::P016 => AmfSurfaceFormat::P016,
        DxgiFormat::B8G8R8A8Unorm => AmfSurfaceFormat::Bgra,
        DxgiFormat::R8G8B8A8Unorm => AmfSurfaceFormat::Rgba,
        DxgiFormat::R10G10B10A2Unorm => AmfSurfaceFormat::R10G10B10A2,
        _ => AmfSurfaceFormat::Unknown,
    }
}

/// AMF memory backing (`AMF_MEMORY_TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AmfMemoryType {
    #[default]
    Unknown,
    Host,
    Dx11,
}

/// AMF plane selector (`AMF_PLANE_TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AmfPlaneType {
    Packed,
    Y,
    Uv,
}

/// AMF DX11 interoperability version (`AMF_DX_VERSION`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AmfDxVersion {
    Dx11_0,
}

/// AMF component identifier passed to `AMFFactory::CreateComponent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AmfComponentId {
    /// `AMFVQEnhancer`
    VqEnhancer,
}

/// AMF status codes (`AMF_RESULT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AmfResult {
    Ok,
    Fail(i32),
    InvalidArg,
    NotSupported,
    InputFull,
}

impl AmfResult {
    pub const fn as_code(self) -> i32 {
        match self {
            Self::Ok => 0,
            Self::Fail(code) => code,
            Self::InvalidArg => 4,
            Self::NotSupported => 10,
            Self::InputFull => 17,
        }
    }
}

/// D3D/DXGI render format entry (`d3d_format_t` in `dxgi_fmt.h`).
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

/// Render format table mirroring `DxgiGetRenderFormatList()` for D3D11 opaque formats.
pub const DXGI_RENDER_FORMATS: &[D3dFormat] = &[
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
        name: "VA_P016",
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
        name: "VA_RGB10",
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
        name: "I420_OPAQUE",
        format_texture: DxgiFormat::Opaque420,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
];

/// Returns the static DXGI render format table (`DxgiGetRenderFormatList()`).
pub fn dxgi_get_render_format_list() -> &'static [D3dFormat] {
    DXGI_RENDER_FORMATS
}

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Rotated90,
    Rotated180,
    Rotated270,
    HFlip,
    VFlip,
    Transpose,
    AntiTranspose,
}

/// Stereoscopic multiview mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoMultiviewMode {
    #[default]
    Multiview2D,
    SideBySide,
    TopBottom,
    FrameSequential,
}

/// Video elementary stream format (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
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
    pub orientation: VideoOrientation,
    pub multiview_mode: VideoMultiviewMode,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(30, 1),
            orientation: VideoOrientation::Normal,
            multiview_mode: VideoMultiviewMode::Multiview2D,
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

/// Port of `video_format_IsSimilar` from `src/misc/es_format.c`.
pub fn video_format_is_similar(f1: &VideoFormat, f2: &VideoFormat) -> bool {
    if f1.chroma != f2.chroma {
        return false;
    }
    if f1.width != f2.width
        || f1.height != f2.height
        || f1.visible_width != f2.visible_width
        || f1.visible_height != f2.visible_height
        || f1.x_offset != f2.x_offset
        || f1.y_offset != f2.y_offset
    {
        return false;
    }
    if (f1.sar.num as u64) * (f2.sar.den as u64) != (f2.sar.num as u64) * (f1.sar.den as u64) {
        return false;
    }
    if f1.orientation != f2.orientation || f1.multiview_mode != f2.multiview_mode {
        return false;
    }
    true
}

/// D3D11 2D texture descriptor (`D3D11_TEXTURE2D_DESC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d11TextureDesc {
    pub width: u32,
    pub height: u32,
    pub format: DxgiFormat,
    pub array_size: u32,
}

/// Pure-Rust representation of a D3D11 2D texture/resource (`ID3D11Texture2D` / `ID3D11Resource`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11Texture {
    pub id: u64,
    pub desc: D3d11TextureDesc,
    pub slices: Vec<Vec<u8>>,
}

impl D3d11Texture {
    pub fn new(id: u64, desc: D3d11TextureDesc, payload: Vec<u8>) -> Self {
        let count = desc.array_size.max(1) as usize;
        let mut slices = vec![Vec::new(); count];
        slices[0] = payload;
        Self { id, desc, slices }
    }

    pub fn with_slices(id: u64, desc: D3d11TextureDesc, slices: Vec<Vec<u8>>) -> Self {
        Self { id, desc, slices }
    }
}

/// Pure-Rust representation of `ID3D11ShaderResourceView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11ShaderResourceView {
    pub texture_id: u64,
    pub slice_index: u32,
    pub format: DxgiFormat,
}

/// Per-picture D3D11 system handle (`picture_sys_d3d11_t` in `d3d11_fmt.h`).
#[derive(Debug, Clone, Default)]
pub struct PictureSysD3d11 {
    pub texture: [Option<Arc<Mutex<D3d11Texture>>>; DXGI_MAX_SHADER_VIEW],
    pub slice_index: u32,
    pub render_src: [Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
    pub has_shared_handle: bool,
    pub own_handle: bool,
}

/// D3D11 picture context (`struct d3d11_pic_context` in `d3d11_fmt.h`).
#[derive(Debug, Clone)]
pub struct D3d11PicContext {
    pub vctx: Arc<VlcVideoContext>,
    pub picsys: PictureSysD3d11,
}

/// Picture frame (`picture_t`) carrying format, timing/crop metadata, and optional D3D11 context.
#[derive(Debug, Clone)]
pub struct Picture {
    pub format: VideoFormat,
    pub pts: VlcTick,
    pub dts: VlcTick,
    pub length: VlcTick,
    pub flags: u32,
    pub b_force: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub i_nb_fields: u32,
    pub context: Option<D3d11PicContext>,
    pub picsys: Option<PictureSysD3d11>,
}

impl Picture {
    /// Creates a new `Picture` from a `VideoFormat` (`picture_NewFromResource`).
    pub fn new_from_resource(format: &VideoFormat) -> Self {
        Self {
            format: format.clone(),
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
            length: 0,
            flags: 0,
            b_force: false,
            b_progressive: false,
            b_top_field_first: false,
            i_nb_fields: 2,
            context: None,
            picsys: None,
        }
    }

    /// Returns the active D3D11 picture system (`ActiveD3D11PictureSys`).
    pub fn active_d3d11_sys(&self) -> Option<&PictureSysD3d11> {
        if let Some(ctx) = &self.context {
            Some(&ctx.picsys)
        } else {
            self.picsys.as_ref()
        }
    }

    /// Copies picture timing and frame properties (`picture_CopyProperties`).
    pub fn copy_properties(&mut self, src: &Picture) {
        self.pts = src.pts;
        self.dts = src.dts;
        self.length = src.length;
        self.flags = src.flags;
        self.b_force = src.b_force;
        self.b_progressive = src.b_progressive;
        self.b_top_field_first = src.b_top_field_first;
        self.i_nb_fields = src.i_nb_fields;
    }
}

/// Attaches an output D3D11 texture to a picture (`D3D11_PictureAttach`).
pub fn d3d11_picture_attach(
    pic: &mut Picture,
    texture: Arc<Mutex<D3d11Texture>>,
    _cfg: &D3dFormat,
) {
    if let Some(ctx) = &mut pic.context {
        ctx.picsys.texture[KNOWN_DXGI_INDEX] = Some(texture);
        ctx.picsys.slice_index = 0;
    }
}

/// Allocates shader resource views for the texture planes (`D3D11_AllocateResourceView`).
pub fn d3d11_allocate_resource_view(
    cfg: &D3dFormat,
    textures: &[Option<Arc<Mutex<D3d11Texture>>>; DXGI_MAX_SHADER_VIEW],
    slice_index: u32,
    output: &mut [Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
) -> VlcResult<()> {
    let primary = textures[KNOWN_DXGI_INDEX]
        .as_ref()
        .ok_or_else(|| VlcError::Generic("missing primary D3D11 texture".into()))?;
    let primary_id = primary
        .lock()
        .map_err(|_| VlcError::Generic("D3D11 texture mutex poisoned".into()))?
        .id;

    for (idx, res_fmt) in cfg.resource_format.iter().enumerate() {
        if *res_fmt == DxgiFormat::Unknown {
            output[idx] = None;
            continue;
        }
        let tex_id = if idx == KNOWN_DXGI_INDEX {
            primary_id
        } else {
            textures[idx]
                .as_ref()
                .and_then(|t| t.lock().ok().map(|g| g.id))
                .unwrap_or(primary_id)
        };
        output[idx] = Some(D3d11ShaderResourceView {
            texture_id: tex_id,
            slice_index,
            format: *res_fmt,
        });
    }
    Ok(())
}

/// D3D11 adapter/device descriptor (`d3d11_device_t`).
#[derive(Debug)]
pub struct D3d11Device {
    pub vendor_id: u32,
    pub device_id: u32,
    pub description: String,
    context_mutex: Mutex<()>,
}

impl D3d11Device {
    pub fn new(vendor_id: u32, device_id: u32, description: impl Into<String>) -> Self {
        Self {
            vendor_id,
            device_id,
            description: description.into(),
            context_mutex: Mutex::new(()),
        }
    }

    /// Copies a subresource slice from `src` into `dst` under the D3D11 device context lock
    /// (`d3d11_device_lock` + `ID3D11DeviceContext_CopySubresourceRegion` + `d3d11_device_unlock`).
    pub fn copy_subresource_region(
        &self,
        dst: &Arc<Mutex<D3d11Texture>>,
        dst_subresource: u32,
        src: &Arc<Mutex<D3d11Texture>>,
        src_subresource: u32,
    ) -> VlcResult<()> {
        let _ctx_lock = self
            .context_mutex
            .lock()
            .map_err(|_| VlcError::Generic("d3d11 context mutex poisoned".into()))?;

        let src_guard = src
            .lock()
            .map_err(|_| VlcError::Generic("source texture mutex poisoned".into()))?;
        let src_slice = src_guard
            .slices
            .get(src_subresource as usize)
            .ok_or_else(|| VlcError::InvalidArg("source slice_index out of bounds".into()))?
            .clone();
        let src_desc = src_guard.desc;
        drop(src_guard);

        let mut dst_guard = dst
            .lock()
            .map_err(|_| VlcError::Generic("staging texture mutex poisoned".into()))?;
        if dst_guard.desc.width != src_desc.width
            || dst_guard.desc.height != src_desc.height
            || dst_guard.desc.format != src_desc.format
        {
            return Err(VlcError::InvalidArg(
                "staging texture descriptor mismatch".into(),
            ));
        }
        let dst_idx = dst_subresource as usize;
        if dst_idx >= dst_guard.slices.len() {
            return Err(VlcError::InvalidArg(
                "destination subresource out of bounds".into(),
            ));
        }
        dst_guard.slices[dst_idx] = src_slice;
        Ok(())
    }
}

/// Decoder device wrapper (`d3d11_decoder_device_t`).
#[derive(Debug)]
pub struct D3d11DecoderDevice {
    pub d3d_dev: D3d11Device,
}

/// D3D11 private video context (`d3d11_video_context_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d11VideoContext {
    pub format: DxgiFormat,
    pub secondary: DxgiFormat,
}

/// VLC video context (`vlc_video_context`) pairing a D3D11 decoder device and private format info.
#[derive(Debug)]
pub struct VlcVideoContext {
    pub decoder_device: Option<Arc<D3d11DecoderDevice>>,
    pub d3d11_private: Option<D3d11VideoContext>,
}

impl VlcVideoContext {
    pub fn new(
        decoder_device: Option<Arc<D3d11DecoderDevice>>,
        d3d11_private: Option<D3d11VideoContext>,
    ) -> Arc<Self> {
        Arc::new(Self {
            decoder_device,
            d3d11_private,
        })
    }

    /// `GetD3D11ContextPrivate`
    pub fn d3d11_context_private(&self) -> Option<&D3d11VideoContext> {
        self.d3d11_private.as_ref()
    }

    /// `GetD3D11OpaqueContext`
    pub fn d3d11_opaque_context(&self) -> Option<&Arc<D3d11DecoderDevice>> {
        self.decoder_device.as_ref()
    }
}

/// AMF plane handle (`AMFPlane`).
#[derive(Debug, Clone)]
pub struct AmfPlane {
    pub plane_type: AmfPlaneType,
    native_texture: Arc<Mutex<D3d11Texture>>,
}

impl AmfPlane {
    pub fn new(plane_type: AmfPlaneType, native_texture: Arc<Mutex<D3d11Texture>>) -> Self {
        Self {
            plane_type,
            native_texture,
        }
    }

    /// `GetNative()`
    pub fn native_texture(&self) -> Arc<Mutex<D3d11Texture>> {
        Arc::clone(&self.native_texture)
    }
}

/// AMF surface (`AMFSurface` / `AMFData`).
#[derive(Debug, Clone)]
pub struct AmfSurface {
    pub memory_type: AmfMemoryType,
    pub format: AmfSurfaceFormat,
    pub width: u32,
    pub height: u32,
    pub packed_plane: AmfPlane,
}

impl AmfSurface {
    pub fn new(
        memory_type: AmfMemoryType,
        format: AmfSurfaceFormat,
        texture: Arc<Mutex<D3d11Texture>>,
    ) -> VlcResult<Self> {
        let guard = texture
            .lock()
            .map_err(|_| VlcError::Generic("texture mutex poisoned".into()))?;
        let width = guard.desc.width;
        let height = guard.desc.height;
        drop(guard);

        Ok(Self {
            memory_type,
            format,
            width,
            height,
            packed_plane: AmfPlane::new(AmfPlaneType::Packed, texture),
        })
    }

    /// `GetMemoryType()`
    pub fn memory_type(&self) -> AmfMemoryType {
        self.memory_type
    }

    /// `GetPlane(AMF_PLANE_PACKED)`
    pub fn get_plane(&self, plane_type: AmfPlaneType) -> Option<&AmfPlane> {
        if plane_type == self.packed_plane.plane_type {
            Some(&self.packed_plane)
        } else {
            None
        }
    }
}

/// Trait abstracting the AMF VQ Enhancer component (`AMFComponent`).
pub trait AmfVqeComponent: Send {
    fn init(&mut self, format: AmfSurfaceFormat, width: u32, height: u32) -> AmfResult;
    fn submit_input(&mut self, input: &AmfSurface) -> AmfResult;
    fn query_output(&mut self) -> Result<AmfSurface, AmfResult>;
}

/// Trait abstracting the AMF runtime/context (`vlc_amf_context` / `AMFFactory` / `AMFContext`).
pub trait AmfRuntime: Send {
    fn create_context(&mut self) -> VlcResult<u64>;
    fn init_dx11(&mut self, device: &D3d11Device, version: AmfDxVersion) -> AmfResult;
    fn create_component(&mut self, id: AmfComponentId) -> Result<Box<dyn AmfVqeComponent>, AmfResult>;
    fn alloc_surface(
        &mut self,
        memory_type: AmfMemoryType,
        format: AmfSurfaceFormat,
        width: u32,
        height: u32,
    ) -> Result<AmfSurface, AmfResult>;
    fn release_context(&mut self);
}

/// Pure-Rust reference implementation of the AMD VQ Enhancer component (`AMFVQEnhancer`).
#[derive(Debug, Default)]
pub struct ReferenceAmfVqeComponent {
    initialized: bool,
    format: AmfSurfaceFormat,
    width: u32,
    height: u32,
    pending_output: Option<AmfSurface>,
    next_texture_id: u64,
    pub max_queue_depth: usize,
    pub drop_next_input_full: bool,
    pub fail_next_output: bool,
}

impl ReferenceAmfVqeComponent {
    pub fn new() -> Self {
        Self {
            next_texture_id: 1000,
            max_queue_depth: 1,
            ..Self::default()
        }
    }
}

impl AmfVqeComponent for ReferenceAmfVqeComponent {
    fn init(&mut self, format: AmfSurfaceFormat, width: u32, height: u32) -> AmfResult {
        if format == AmfSurfaceFormat::Unknown || width == 0 || height == 0 {
            return AmfResult::InvalidArg;
        }
        self.format = format;
        self.width = width;
        self.height = height;
        self.initialized = true;
        AmfResult::Ok
    }

    fn submit_input(&mut self, input: &AmfSurface) -> AmfResult {
        if !self.initialized {
            return AmfResult::Fail(1);
        }
        if self.drop_next_input_full {
            self.drop_next_input_full = false;
            return AmfResult::InputFull;
        }
        if self.pending_output.is_some() && self.max_queue_depth <= 1 {
            return AmfResult::InputFull;
        }
        if input.format != self.format || input.width != self.width || input.height != self.height {
            return AmfResult::InvalidArg;
        }

        let src_tex = input.packed_plane.native_texture();
        let Ok(src_guard) = src_tex.lock() else {
            return AmfResult::Fail(2);
        };
        let mut enhanced = src_guard.slices.first().cloned().unwrap_or_default();
        // Deterministic luminance/detail micro-contrast enhancement pass in pure Rust
        // representing the VQ Enhancer output buffer transformation.
        for b in &mut enhanced {
            *b = b.saturating_add(1);
        }
        let desc = src_guard.desc;
        drop(src_guard);

        self.next_texture_id += 1;
        let out_tex = Arc::new(Mutex::new(D3d11Texture::new(
            self.next_texture_id,
            desc,
            enhanced,
        )));
        match AmfSurface::new(AmfMemoryType::Dx11, self.format, out_tex) {
            Ok(surface) => {
                self.pending_output = Some(surface);
                AmfResult::Ok
            }
            Err(_) => AmfResult::Fail(3),
        }
    }

    fn query_output(&mut self) -> Result<AmfSurface, AmfResult> {
        if self.fail_next_output {
            self.fail_next_output = false;
            return Err(AmfResult::Fail(5));
        }
        self.pending_output.take().ok_or(AmfResult::Fail(6))
    }
}

/// Pure-Rust reference AMF runtime (`vlc_AMFCreateContext` / `InitDX11` / `AllocSurface`).
#[derive(Debug, Default)]
pub struct ReferenceAmfRuntime {
    pub context_created: bool,
    pub dx11_initialized: bool,
    pub released: bool,
    pub version: u64,
    next_alloc_id: u64,
}

impl ReferenceAmfRuntime {
    pub fn new() -> Self {
        Self {
            next_alloc_id: 100,
            ..Self::default()
        }
    }
}

impl AmfRuntime for ReferenceAmfRuntime {
    fn create_context(&mut self) -> VlcResult<u64> {
        self.context_created = true;
        self.released = false;
        self.version = 0x0001_0004_0021_0000;
        Ok(self.version)
    }

    fn init_dx11(&mut self, device: &D3d11Device, _version: AmfDxVersion) -> AmfResult {
        if !self.context_created || device.vendor_id != GPU_MANUFACTURER_AMD {
            return AmfResult::NotSupported;
        }
        self.dx11_initialized = true;
        AmfResult::Ok
    }

    fn create_component(&mut self, id: AmfComponentId) -> Result<Box<dyn AmfVqeComponent>, AmfResult> {
        if !self.dx11_initialized {
            return Err(AmfResult::Fail(1));
        }
        match id {
            AmfComponentId::VqEnhancer => Ok(Box::new(ReferenceAmfVqeComponent::new())),
        }
    }

    fn alloc_surface(
        &mut self,
        memory_type: AmfMemoryType,
        format: AmfSurfaceFormat,
        width: u32,
        height: u32,
    ) -> Result<AmfSurface, AmfResult> {
        if !self.dx11_initialized || memory_type != AmfMemoryType::Dx11 {
            return Err(AmfResult::InvalidArg);
        }
        let dxgi = match format {
            AmfSurfaceFormat::Nv12 => DxgiFormat::Nv12,
            AmfSurfaceFormat::P010 => DxgiFormat::P010,
            AmfSurfaceFormat::P016 => DxgiFormat::P016,
            AmfSurfaceFormat::Bgra => DxgiFormat::B8G8R8A8Unorm,
            AmfSurfaceFormat::Rgba => DxgiFormat::R8G8B8A8Unorm,
            AmfSurfaceFormat::R10G10B10A2 => DxgiFormat::R10G10B10A2Unorm,
            AmfSurfaceFormat::Unknown => return Err(AmfResult::InvalidArg),
        };
        self.next_alloc_id += 1;
        let tex = Arc::new(Mutex::new(D3d11Texture::new(
            self.next_alloc_id,
            D3d11TextureDesc {
                width,
                height,
                format: dxgi,
                array_size: 1,
            },
            Vec::new(),
        )));
        AmfSurface::new(memory_type, format, tex).map_err(|_| AmfResult::Fail(2))
    }

    fn release_context(&mut self) {
        self.released = true;
        self.dx11_initialized = false;
        self.context_created = false;
    }
}

/// Filter log severity matching `msg_Dbg` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FilterLogLevel {
    Debug,
    Error,
}

/// Captured diagnostic message emitted by the filter.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FilterLogEntry {
    pub level: FilterLogLevel,
    pub message: String,
}

/// `vlc_amf_context` state tracked inside `filter_sys_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcAmfContextState {
    pub version: u64,
    pub initialized: bool,
}

/// Internal filter state (`struct filter_sys_t` in `amf_vqenhancer.c`).
pub struct FilterSys {
    pub amf: VlcAmfContextState,
    pub runtime: Box<dyn AmfRuntime>,
    pub amf_vqe: Box<dyn AmfVqeComponent>,
    pub amf_input: AmfSurface,
    pub cfg: &'static D3dFormat,
}

/// Active AMD VQ Enhancer D3D11 video filter (`filter_t` + `vlc_filter_operations`).
pub struct AmfVqeFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx_in: Arc<VlcVideoContext>,
    pub vctx_out: Arc<VlcVideoContext>,
    pub sys: Option<FilterSys>,
    pub logs: Vec<FilterLogEntry>,
}

impl AmfVqeFilter {
    /// Port of `D3D11CreateAMFVQE(filter_t *filter)`.
    pub fn create(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        vctx_in: Arc<VlcVideoContext>,
        mut runtime: Box<dyn AmfRuntime>,
    ) -> VlcResult<Self> {
        if !is_d3d11_opaque(fmt_in.chroma) {
            return Err(VlcError::Generic("input chroma is not D3D11 opaque".into()));
        }
        let vctx_sys = vctx_in
            .d3d11_context_private()
            .ok_or_else(|| VlcError::Generic("missing D3D11 private video context".into()))?;
        if !video_format_is_similar(&fmt_in, &fmt_out) {
            return Err(VlcError::Generic(
                "input and output video formats are not similar".into(),
            ));
        }

        let dev_sys = vctx_in
            .d3d11_opaque_context()
            .ok_or_else(|| VlcError::Generic("missing D3D11 opaque decoder device".into()))?;
        if dev_sys.d3d_dev.vendor_id != GPU_MANUFACTURER_AMD {
            return Err(VlcError::Unsupported(
                "AMF filter only supported with AMD GPUs".into(),
            ));
        }

        let input_format = vctx_sys.format;
        let cfg = dxgi_get_render_format_list()
            .iter()
            .find(|c| c.format_texture == input_format && is_d3d11_opaque(c.fourcc))
            .ok_or_else(|| VlcError::Generic("no matching D3D11 render format found".into()))?;

        let amf_fmt = dxgi_to_amf(input_format);
        if amf_fmt == AmfSurfaceFormat::Unknown {
            return Err(VlcError::Generic(format!(
                "Unsupported DXGI format {}",
                cfg.name
            )));
        }

        let version = runtime.create_context()?;
        if runtime.init_dx11(&dev_sys.d3d_dev, AmfDxVersion::Dx11_0) != AmfResult::Ok {
            runtime.release_context();
            return Err(VlcError::Generic("AMF InitDX11 failed".into()));
        }

        let mut amf_vqe = match runtime.create_component(AmfComponentId::VqEnhancer) {
            Ok(comp) => comp,
            Err(_) => {
                runtime.release_context();
                return Err(VlcError::Generic("CreateComponent(AMFVQEnhancer) failed".into()));
            }
        };

        if amf_vqe.init(amf_fmt, fmt_in.width, fmt_in.height) != AmfResult::Ok {
            runtime.release_context();
            return Err(VlcError::Generic("AMFVQEnhancer Init failed".into()));
        }

        let amf_input = match runtime.alloc_surface(
            AmfMemoryType::Dx11,
            amf_fmt,
            fmt_in.width,
            fmt_in.height,
        ) {
            Ok(surface) => surface,
            Err(_) => {
                runtime.release_context();
                return Err(VlcError::Generic("AMF AllocSurface failed".into()));
            }
        };

        let vctx_out = Arc::clone(&vctx_in);
        Ok(Self {
            fmt_in,
            fmt_out,
            vctx_in,
            vctx_out,
            sys: Some(FilterSys {
                amf: VlcAmfContextState {
                    version,
                    initialized: true,
                },
                runtime,
                amf_vqe,
                amf_input,
                cfg,
            }),
            logs: Vec::new(),
        })
    }

    fn log_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(FilterLogEntry {
            level: FilterLogLevel::Debug,
            message: msg.into(),
        });
    }

    fn log_err(&mut self, msg: impl Into<String>) {
        self.logs.push(FilterLogEntry {
            level: FilterLogLevel::Error,
            message: msg.into(),
        });
    }

    /// Port of `PictureFromTexture(filter_t *filter, d3d11_device_t *d3d_dev, ID3D11Texture2D *out)`.
    pub fn picture_from_texture(
        &mut self,
        out: Arc<Mutex<D3d11Texture>>,
    ) -> Option<Picture> {
        let cfg = self.sys.as_ref()?.cfg;
        let mut p_dst = Picture::new_from_resource(&self.fmt_out);
        let pic_ctx = D3d11PicContext {
            vctx: Arc::clone(&self.vctx_out),
            picsys: PictureSysD3d11 {
                has_shared_handle: false,
                ..PictureSysD3d11::default()
            },
        };
        p_dst.context = Some(pic_ctx);

        d3d11_picture_attach(&mut p_dst, out, cfg);

        let mut alloc_ok = false;
        if let Some(ctx) = &mut p_dst.context {
            let textures = ctx.picsys.texture.clone();
            if d3d11_allocate_resource_view(
                cfg,
                &textures,
                0,
                &mut ctx.picsys.render_src,
            )
            .is_ok()
            {
                alloc_ok = true;
            }
        }

        if !alloc_ok {
            self.log_err("Failed to allocate D3D11 shader resource view.");
            return None;
        }
        Some(p_dst)
    }

    /// Port of `Filter(filter_t *filter, picture_t *p_pic)`.
    pub fn filter_video(&mut self, p_pic: Picture) -> Picture {
        let Some(src_sys) = p_pic.active_d3d11_sys() else {
            self.log_err("input picture has no D3D11 context");
            return p_pic;
        };
        let Some(src_tex) = src_sys.texture[KNOWN_DXGI_INDEX].as_ref().map(Arc::clone) else {
            self.log_err("input picture has no D3D11 texture");
            return p_pic;
        };
        let slice_index = src_sys.slice_index;

        let Some(dev_sys) = self.vctx_in.d3d11_opaque_context().map(Arc::clone) else {
            self.log_err("missing D3D11 opaque context");
            return p_pic;
        };

        let copy_res = {
            let Some(sys) = self.sys.as_ref() else {
                return p_pic;
            };
            let Some(packed_staging) = sys.amf_input.get_plane(AmfPlaneType::Packed) else {
                return p_pic;
            };
            let amf_staging = packed_staging.native_texture();
            dev_sys
                .d3d_dev
                .copy_subresource_region(&amf_staging, 0, &src_tex, slice_index)
        };
        if let Err(err) = copy_res {
            self.log_err(format!("CopySubresourceRegion failed: {err}"));
            return p_pic;
        }

        let submit_res = {
            let Some(sys) = self.sys.as_mut() else {
                return p_pic;
            };
            sys.amf_vqe.submit_input(&sys.amf_input)
        };
        if submit_res == AmfResult::InputFull {
            self.log_dbg("filter input full, skip this frame");
            return p_pic;
        }
        if submit_res != AmfResult::Ok {
            self.log_err(format!(
                "filter input failed (err={})",
                submit_res.as_code()
            ));
            return p_pic;
        }

        let output_res = {
            let Some(sys) = self.sys.as_mut() else {
                return p_pic;
            };
            sys.amf_vqe.query_output()
        };
        let amf_output = match output_res {
            Ok(out) => out,
            Err(err) => {
                self.log_err(format!("filter gave no output (err={})", err.as_code()));
                return p_pic;
            }
        };

        if amf_output.memory_type() != AmfMemoryType::Dx11 {
            self.log_err("unexpected AMF output memory type (expected DX11)");
            return p_pic;
        }
        let Some(packed) = amf_output.get_plane(AmfPlaneType::Packed) else {
            self.log_err("AMF output missing packed plane");
            return p_pic;
        };
        let out_tex = packed.native_texture();
        drop(amf_output);

        let Some(mut dst) = self.picture_from_texture(out_tex) else {
            return p_pic;
        };
        dst.copy_properties(&p_pic);
        dst
    }

    /// Port of `D3D11CloseAMFVQE(filter_t *filter)`.
    pub fn close(&mut self) {
        if let Some(mut sys) = self.sys.take() {
            sys.amf.initialized = false;
            sys.runtime.release_context();
        }
    }
}

impl Drop for AmfVqeFilter {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_amd_context(dxgi_fmt: DxgiFormat) -> Arc<VlcVideoContext> {
        let dev = Arc::new(D3d11DecoderDevice {
            d3d_dev: D3d11Device::new(GPU_MANUFACTURER_AMD, 0x73BF, "AMD Radeon RX"),
        });
        VlcVideoContext::new(
            Some(dev),
            Some(D3d11VideoContext {
                format: dxgi_fmt,
                secondary: DxgiFormat::Unknown,
            }),
        )
    }

    #[test]
    fn test_dxgi_to_amf_and_opaque_chromas() {
        assert_eq!(dxgi_to_amf(DxgiFormat::Nv12), AmfSurfaceFormat::Nv12);
        assert_eq!(dxgi_to_amf(DxgiFormat::P010), AmfSurfaceFormat::P010);
        assert_eq!(dxgi_to_amf(DxgiFormat::P016), AmfSurfaceFormat::P016);
        assert_eq!(
            dxgi_to_amf(DxgiFormat::B8G8R8A8Unorm),
            AmfSurfaceFormat::Bgra
        );
        assert_eq!(
            dxgi_to_amf(DxgiFormat::R8G8B8A8Unorm),
            AmfSurfaceFormat::Rgba
        );
        assert_eq!(
            dxgi_to_amf(DxgiFormat::R10G10B10A2Unorm),
            AmfSurfaceFormat::R10G10B10A2
        );
        assert_eq!(dxgi_to_amf(DxgiFormat::Yuy2), AmfSurfaceFormat::Unknown);

        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_10B));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_RGBA));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_BGRA));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_ALPHA));
        assert!(!is_d3d11_opaque(VlcFourcc::from_bytes(*b"NV12")));
    }

    #[test]
    fn test_create_rejects_non_amd_gpu_and_mismatched_formats() {
        let fmt = VideoFormat::new(VLC_CODEC_D3D11_OPAQUE, 1920, 1080);

        let intel_dev = Arc::new(D3d11DecoderDevice {
            d3d_dev: D3d11Device::new(0x8086, 0x9A49, "Intel Iris Xe"),
        });
        let intel_vctx = VlcVideoContext::new(
            Some(intel_dev),
            Some(D3d11VideoContext {
                format: DxgiFormat::Nv12,
                secondary: DxgiFormat::Unknown,
            }),
        );
        let err = AmfVqeFilter::create(
            fmt.clone(),
            fmt.clone(),
            intel_vctx,
            Box::new(ReferenceAmfRuntime::new()),
        )
        .err()
        .expect("non-AMD GPU must be rejected");
        assert!(matches!(err, VlcError::Unsupported(_)));

        let amd_vctx = make_amd_context(DxgiFormat::Nv12);
        let other_fmt = VideoFormat::new(VLC_CODEC_D3D11_OPAQUE, 1280, 720);
        let err_sim = AmfVqeFilter::create(
            fmt,
            other_fmt,
            amd_vctx,
            Box::new(ReferenceAmfRuntime::new()),
        )
        .err()
        .expect("mismatched video formats must fail");
        assert!(matches!(err_sim, VlcError::Generic(_)));
    }

    #[test]
    fn test_filter_video_copies_slice_enhances_and_preserves_properties() {
        let fmt = VideoFormat::new(VLC_CODEC_D3D11_OPAQUE, 64, 64);
        let vctx = make_amd_context(DxgiFormat::Nv12);
        let mut filter = AmfVqeFilter::create(
            fmt.clone(),
            fmt.clone(),
            Arc::clone(&vctx),
            Box::new(ReferenceAmfRuntime::new()),
        )
        .expect("AMD VQE filter should initialize");

        let input_tex = Arc::new(Mutex::new(D3d11Texture::with_slices(
            42,
            D3d11TextureDesc {
                width: 64,
                height: 64,
                format: DxgiFormat::Nv12,
                array_size: 2,
            },
            vec![vec![0u8; 4], vec![10, 20, 30, 255]],
        )));

        let mut pic = Picture::new_from_resource(&fmt);
        pic.pts = vlc_tick_from_ms(33);
        pic.dts = vlc_tick_from_ms(16);
        pic.length = vlc_tick_from_ms(33);
        pic.flags = 0x5;
        pic.picsys = Some(PictureSysD3d11 {
            texture: [Some(input_tex), None, None, None],
            slice_index: 1,
            ..PictureSysD3d11::default()
        });

        let out = filter.filter_video(pic);
        assert_eq!(out.pts, vlc_tick_from_ms(33));
        assert_eq!(out.dts, vlc_tick_from_ms(16));
        assert_eq!(out.length, vlc_tick_from_ms(33));
        assert_eq!(out.flags, 0x5);

        let out_sys = out.active_d3d11_sys().expect("output has D3D11 context");
        assert!(out_sys.render_src[0].is_some());
        assert!(out_sys.render_src[1].is_some());
        let out_tex = out_sys.texture[KNOWN_DXGI_INDEX]
            .as_ref()
            .expect("output texture attached");
        let guard = out_tex.lock().unwrap();
        assert_eq!(guard.slices[0], vec![11, 21, 31, 255]);

        filter.close();
        assert!(filter.sys.is_none());
    }

    #[test]
    fn test_unsupported_dxgi_format_rejected() {
        let fmt = VideoFormat::new(VLC_CODEC_D3D11_OPAQUE, 320, 240);
        let vctx = make_amd_context(DxgiFormat::Yuy2);
        let res = AmfVqeFilter::create(
            fmt.clone(),
            fmt,
            vctx,
            Box::new(ReferenceAmfRuntime::new()),
        );
        assert!(matches!(res, Err(VlcError::Generic(_))));
    }
}
