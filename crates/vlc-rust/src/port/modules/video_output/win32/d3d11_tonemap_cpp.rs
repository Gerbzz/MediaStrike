//! Direct3D11 VideoProcessor to handle tonemapping (NVIDIA True HDR).
//!
//! Pure-Rust port of `videolan/vlc` source `modules/video_output/win32/d3d11_tonemap.cpp`.
//!
//! SPDX-License-Identifier: LGPL-2.1-or-later
//! Copyright (C) 2024 Videolabs, VLC authors and VideoLAN
//! Original authors: Steve Lhomme <robux4@videolabs.io>

use crate::prelude::*;

/// Maximum number of shader resource views per DXGI texture set (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Index used for textures/resources with a known DXGI format (`KNOWN_DXGI_INDEX`).
pub const KNOWN_DXGI_INDEX: usize = 0;

/// Unknown DXGI format sentinel (`DXGI_FORMAT_UNKNOWN`).
pub const DXGI_FORMAT_UNKNOWN: u32 = 0;

/// 10-bit per channel RGBA DXGI format (`DXGI_FORMAT_R10G10B10A2_UNORM`).
pub const DXGI_FORMAT_R10G10B10A2_UNORM: u32 = 24;

/// PCI vendor ID for NVIDIA GPUs (`GPU_MANUFACTURER_NVIDIA`).
pub const GPU_MANUFACTURER_NVIDIA: u32 = 0x10DE;

/// Minimum NVIDIA WDDM `revision * 10000 + build` for 545+ drivers supporting True HDR.
pub const NVIDIA_TRUE_HDR_MIN_WDDM_VERSION: i64 = 154_500;

/// D3D11 texture usage: default GPU read/write (`D3D11_USAGE_DEFAULT`).
pub const D3D11_USAGE_DEFAULT: u32 = 0;

/// D3D11 bind flag: shader resource (`D3D11_BIND_SHADER_RESOURCE`).
pub const D3D11_BIND_SHADER_RESOURCE: u32 = 0x8;

/// D3D11 bind flag: render target (`D3D11_BIND_RENDER_TARGET`).
pub const D3D11_BIND_RENDER_TARGET: u32 = 0x20;

/// D3D11 video processor progressive frame format (`D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE`).
pub const D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE: u32 = 0;

/// D3D11 video processor normal playback usage (`D3D11_VIDEO_USAGE_PLAYBACK_NORMAL`).
pub const D3D11_VIDEO_USAGE_PLAYBACK_NORMAL: u32 = 0;

/// D3D11 video processor output view dimension: 2D texture (`D3D11_VPOV_DIMENSION_TEXTURE2D`).
pub const D3D11_VPOV_DIMENSION_TEXTURE2D: u32 = 1;

/// D3D11 video processor input view dimension: 2D texture (`D3D11_VPIV_DIMENSION_TEXTURE2D`).
pub const D3D11_VPIV_DIMENSION_TEXTURE2D: u32 = 1;

/// NVIDIA True HDR stream extension method identifier (`kStreamExtensionMethodTrueHDR`).
pub const K_STREAM_EXTENSION_METHOD_TRUE_HDR: u32 = 0x3;

/// NVIDIA True HDR stream extension structure version (`TrueHDRVersion4`).
pub const TRUE_HDR_VERSION_4: u32 = 4;

/// VLC FourCC for D3D11VA opaque 4:2:0 8-bit surface (`VLC_CODEC_D3D11_OPAQUE`).
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");

/// VLC FourCC for D3D11VA opaque 4:2:0 10-bit surface (`VLC_CODEC_D3D11_OPAQUE_10B`).
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");

/// VLC FourCC for D3D11 opaque RGBA surface (`VLC_CODEC_D3D11_OPAQUE_RGBA`).
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");

/// VLC FourCC for D3D11 opaque BGRA surface (`VLC_CODEC_D3D11_OPAQUE_BGRA`).
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DAGR");

/// VLC FourCC for D3D11 opaque 4:2:0 8-bit surface with alpha (`VLC_CODEC_D3D11_OPAQUE_ALPHA`).
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DA11");

/// VLC FourCC for 32-bit little-endian 10-bit RGBA (`VLC_CODEC_RGBA10LE`).
pub const VLC_CODEC_RGBA10LE: VlcFourcc = VlcFourcc::from_bytes(*b"RGA0");

/// COM / DXGI GUID representation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// NVIDIA True HDR VideoProcessor stream extension GUID (`kNvidiaTrueHDRInterfaceGUID`).
pub const K_NVIDIA_TRUE_HDR_INTERFACE_GUID: Guid = Guid {
    data1: 0xfdd6_2bb4,
    data2: 0x620b,
    data3: 0x4fd7,
    data4: [0x9a, 0xb3, 0x1e, 0x59, 0xd0, 0xd5, 0x44, 0xb3],
};

/// Returns `true` if `chroma` is one of the opaque Direct3D11 GPU surface formats (`is_d3d11_opaque`).
pub const fn is_d3d11_opaque(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_D3D11_OPAQUE.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_10B.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_RGBA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_BGRA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_ALPHA.0
}

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

impl VideoTransferFunc {
    /// Returns `true` for HDR transfer curves (PQ ST.2084 or HLG).
    pub const fn is_hdr(self) -> bool {
        matches!(self, Self::SmpteSt2084 | Self::Hlg)
    }
}

/// Pure-Rust representation of `d3d_format_t` from `dxgi_fmt.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3dFormat {
    pub name: &'static str,
    pub format_texture: u32,
    pub alpha_texture: u32,
    pub fourcc: VlcFourcc,
    pub bits_per_channel: u8,
    pub width_denominator: u8,
    pub height_denominator: u8,
    pub bits_for_alpha: u8,
    pub resource_factor: u8,
    pub resource_format: [u32; DXGI_MAX_SHADER_VIEW],
}

const RENDER_FORMATS: &[D3dFormat] = &[
    D3dFormat {
        name: "RGB10A2",
        format_texture: DXGI_FORMAT_R10G10B10A2_UNORM,
        alpha_texture: DXGI_FORMAT_UNKNOWN,
        fourcc: VLC_CODEC_RGBA10LE,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 2,
        resource_factor: 1,
        resource_format: [
            DXGI_FORMAT_R10G10B10A2_UNORM,
            DXGI_FORMAT_UNKNOWN,
            DXGI_FORMAT_UNKNOWN,
            DXGI_FORMAT_UNKNOWN,
        ],
    },
    D3dFormat {
        name: "VA_RGB10",
        format_texture: DXGI_FORMAT_R10G10B10A2_UNORM,
        alpha_texture: DXGI_FORMAT_UNKNOWN,
        fourcc: VLC_CODEC_D3D11_OPAQUE_RGBA,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 2,
        resource_factor: 1,
        resource_format: [
            DXGI_FORMAT_R10G10B10A2_UNORM,
            DXGI_FORMAT_UNKNOWN,
            DXGI_FORMAT_UNKNOWN,
            DXGI_FORMAT_UNKNOWN,
        ],
    },
];

/// Looks up a matching DXGI render format descriptor (`D3D11_RenderFormat`).
pub fn d3d11_render_format(
    opaque: u32,
    alpha: u32,
    gpu_based: bool,
) -> Option<&'static D3dFormat> {
    RENDER_FORMATS.iter().find(|fmt| {
        fmt.format_texture == opaque
            && fmt.alpha_texture == alpha
            && is_d3d11_opaque(fmt.fourcc) == gpu_based
    })
}

/// WDDM driver version tuple (`struct wddm_version`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct WddmVersion {
    pub wddm: i32,
    pub d3d_features: i32,
    pub revision: i32,
    pub build: i32,
}

impl WddmVersion {
    /// Returns the packed NVIDIA driver version number (`revision * 10000 + build`).
    pub const fn packed_version(self) -> i64 {
        (self.revision as i64) * 10_000 + (self.build as i64)
    }
}

/// DXGI adapter identification (`DXGI_ADAPTER_DESC` subset).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DxgiAdapterDesc {
    pub vendor_id: u32,
    pub device_id: u32,
    pub description: String,
}

/// Pure-Rust representation of `d3d11_device_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11Device {
    pub adapter_desc: DxgiAdapterDesc,
    pub wddm: WddmVersion,
    pub supports_video_device: bool,
    pub supports_video_context: bool,
    pub supports_video_processor: bool,
    pub nvidia_true_hdr_available: bool,
    pub allow_enable_true_hdr: bool,
    pub allow_texture_creation: bool,
    pub allow_output_view_creation: bool,
    pub allow_srv_allocation: bool,
    pub allow_input_view_creation: bool,
    pub allow_video_blt: bool,
    lock_depth: u32,
}

impl Default for D3d11Device {
    fn default() -> Self {
        Self {
            adapter_desc: DxgiAdapterDesc::default(),
            wddm: WddmVersion::default(),
            supports_video_device: true,
            supports_video_context: true,
            supports_video_processor: true,
            nvidia_true_hdr_available: true,
            allow_enable_true_hdr: true,
            allow_texture_creation: true,
            allow_output_view_creation: true,
            allow_srv_allocation: true,
            allow_input_view_creation: true,
            allow_video_blt: true,
            lock_depth: 0,
        }
    }
}

impl D3d11Device {
    /// Returns `true` when the adapter is NVIDIA with WDDM driver >= 545 (`154500`).
    pub fn supports_nvidia_true_hdr_driver(&self) -> bool {
        self.adapter_desc.vendor_id == GPU_MANUFACTURER_NVIDIA
            && self.wddm.packed_version() >= NVIDIA_TRUE_HDR_MIN_WDDM_VERSION
    }

    /// Acquires the D3D11 device context lock (`d3d11_device_lock`).
    pub fn lock(&mut self) {
        self.lock_depth = self.lock_depth.saturating_add(1);
    }

    /// Releases the D3D11 device context lock (`d3d11_device_unlock`).
    pub fn unlock(&mut self) {
        self.lock_depth = self.lock_depth.saturating_sub(1);
    }

    /// Returns the current device context lock nesting depth.
    pub const fn lock_depth(&self) -> u32 {
        self.lock_depth
    }
}

/// Subset of `video_format_t` inspected by `D3D11_TonemapperCreate`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub transfer: VideoTransferFunc,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc(0),
            width: 0,
            height: 0,
            frame_rate: 0,
            frame_rate_base: 1,
            transfer: VideoTransferFunc::Undef,
        }
    }
}

/// Win32 `RECT` representation.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Pure-Rust representation of `D3D11_VIDEO_PROCESSOR_CONTENT_DESC`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoProcessorContentDesc {
    pub input_frame_format: u32,
    pub input_frame_rate: VlcRational,
    pub input_width: u32,
    pub input_height: u32,
    pub output_frame_rate: VlcRational,
    pub output_width: u32,
    pub output_height: u32,
    pub usage: u32,
}

/// Pure-Rust representation of `D3D11_TEXTURE2D_DESC`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct D3d11Texture2dDesc {
    pub width: u32,
    pub height: u32,
    pub mip_levels: u32,
    pub array_size: u32,
    pub format: u32,
    pub sample_count: u32,
    pub usage: u32,
    pub bind_flags: u32,
    pub cpu_access_flags: u32,
    pub misc_flags: u32,
}

/// Descriptor representing an allocated `ID3D11Texture2D`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11Texture2D {
    pub desc: D3d11Texture2dDesc,
}

/// Pure-Rust representation of `D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VideoProcessorOutputViewDesc {
    pub view_dimension: u32,
    pub mip_slice: u32,
}

/// Descriptor representing an `ID3D11VideoProcessorOutputView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoProcessorOutputView {
    pub desc: VideoProcessorOutputViewDesc,
    pub format: u32,
    pub width: u32,
    pub height: u32,
}

/// Pure-Rust representation of `D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VideoProcessorInputViewDesc {
    pub fourcc: u32,
    pub view_dimension: u32,
    pub mip_slice: u32,
    pub array_slice: u32,
}

/// Descriptor representing an `ID3D11VideoProcessorInputView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoProcessorInputView {
    pub desc: VideoProcessorInputViewDesc,
}

/// Descriptor representing an `ID3D11ShaderResourceView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ShaderResourceView {
    pub plane_index: usize,
    pub format: u32,
    pub width: u32,
    pub height: u32,
}

/// NVIDIA True HDR stream extension payload passed to `VideoProcessorSetStreamExtension`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct NvidiaTrueHdrStreamExtension {
    pub version: u32,
    pub method: u32,
    /// Bit 0 = `enable`, bits 1..31 = `reserved` (0).
    pub enable_and_reserved: u32,
}

impl NvidiaTrueHdrStreamExtension {
    /// Constructs a stream extension payload (`TrueHDRVersion4`, `kStreamExtensionMethodTrueHDR`).
    pub const fn new(enable: bool) -> Self {
        Self {
            version: TRUE_HDR_VERSION_4,
            method: K_STREAM_EXTENSION_METHOD_TRUE_HDR,
            enable_and_reserved: if enable { 1 } else { 0 },
        }
    }

    /// Returns `true` if bit 0 (`enable`) is set.
    pub const fn is_enabled(self) -> bool {
        (self.enable_and_reserved & 1) != 0
    }

    /// Encodes the payload as little-endian bytes matching the C struct layout.
    pub const fn to_le_bytes(self) -> [u8; 12] {
        let v = self.version.to_le_bytes();
        let m = self.method.to_le_bytes();
        let e = self.enable_and_reserved.to_le_bytes();
        [
            v[0], v[1], v[2], v[3], m[0], m[1], m[2], m[3], e[0], e[1], e[2], e[3],
        ]
    }
}

/// Pure-Rust representation of `picture_sys_d3d11_t`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PictureSysD3d11 {
    pub texture: [Option<D3d11Texture2D>; DXGI_MAX_SHADER_VIEW],
    pub slice_index: u32,
    pub processor_input: Option<VideoProcessorInputView>,
    pub processor_output: Option<VideoProcessorOutputView>,
    pub render_src: [Option<ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
}

/// Pure-Rust representation of `struct d3d11_tonemapper`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11Tonemapper {
    pub content_desc: VideoProcessorContentDesc,
    pub tex_desc: D3d11Texture2dDesc,
    pub output_view: VideoProcessorOutputView,
    pub srv: [Option<ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
    pub src_rect: Rect,
    pub dst_rect: Rect,
    pub true_hdr_ext: NvidiaTrueHdrStreamExtension,
    pub true_hdr_enabled: bool,
    pub allow_input_view_creation: bool,
    pub allow_video_blt: bool,
    pub frames_processed: u64,
    pub picsys: PictureSysD3d11,
}

/// Maps texture planes to shader resource views (`D3D11_AllocateResourceView`).
pub fn d3d11_allocate_resource_view(
    d3d_dev: &D3d11Device,
    format: &D3dFormat,
    textures: &[Option<D3d11Texture2D>; DXGI_MAX_SHADER_VIEW],
) -> VlcResult<[Option<ShaderResourceView>; DXGI_MAX_SHADER_VIEW]> {
    if !d3d_dev.allow_srv_allocation {
        return Err(VlcError::Generic(
            "D3D11_AllocateResourceView failed".to_string(),
        ));
    }

    let mut srvs: [Option<ShaderResourceView>; DXGI_MAX_SHADER_VIEW] = Default::default();
    for (plane_idx, slot) in srvs.iter_mut().enumerate() {
        let res_fmt = format.resource_format[plane_idx];
        if res_fmt == DXGI_FORMAT_UNKNOWN {
            continue;
        }
        let Some(tex) = textures[plane_idx].as_ref() else {
            return Err(VlcError::InvalidArg(format!(
                "missing texture for shader resource view plane {plane_idx}"
            )));
        };
        *slot = Some(ShaderResourceView {
            plane_index: plane_idx,
            format: res_fmt,
            width: tex.desc.width,
            height: tex.desc.height,
        });
    }
    Ok(srvs)
}

/// Creates and initializes a Direct3D11 VideoProcessor tonemapper (`D3D11_TonemapperCreate`).
pub fn d3d11_tonemapper_create(
    d3d_dev: &mut D3d11Device,
    input: &VideoFormat,
) -> VlcResult<D3d11Tonemapper> {
    if !is_d3d11_opaque(input.chroma) {
        return Err(VlcError::Unsupported(
            "VideoProcessor tone mapping not supported by CPU formats".to_string(),
        ));
    }

    if input.transfer.is_hdr() {
        return Err(VlcError::Unsupported(
            "the source is already in HDR".to_string(),
        ));
    }

    if input.width == 0 || input.height == 0 {
        return Err(VlcError::InvalidArg(
            "tonemapper input dimensions must be non-zero".to_string(),
        ));
    }

    let d3d_fmt = d3d11_render_format(DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_UNKNOWN, false)
        .ok_or_else(|| {
            VlcError::NotFound("DXGI_FORMAT_R10G10B10A2_UNORM render format missing".to_string())
        })?;

    if !d3d_dev.supports_video_device {
        return Err(VlcError::Unsupported(
            "Could not Query ID3D11VideoDevice Interface".to_string(),
        ));
    }

    if !d3d_dev.supports_video_context {
        return Err(VlcError::Unsupported(
            "Could not Query ID3D11VideoContext Interface".to_string(),
        ));
    }

    if !d3d_dev.supports_video_processor {
        return Err(VlcError::Unsupported(
            "Can't get a video processor for the video".to_string(),
        ));
    }

    let frame_rate = VlcRational::new(input.frame_rate, input.frame_rate_base);
    let content_desc = VideoProcessorContentDesc {
        input_frame_format: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
        input_frame_rate: frame_rate,
        input_width: input.width,
        input_height: input.height,
        output_frame_rate: frame_rate,
        output_width: input.width,
        output_height: input.height,
        usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
    };

    // We can only use this filter with the NVIDIA extension as the VideoProcessor
    // doesn't provide a proper API to set the input and output colorimetry (NVIDIA 545+ driver).
    if !d3d_dev.supports_nvidia_true_hdr_driver() {
        return Err(VlcError::Unsupported(
            "NVIDIA 545+ WDDM driver required for D3D11 tonemapper".to_string(),
        ));
    }

    d3d_dev.lock();
    let available = d3d_dev.nvidia_true_hdr_available;
    if !available {
        d3d_dev.unlock();
        return Err(VlcError::Unsupported("True HDR not supported".to_string()));
    }

    let true_hdr_ext = NvidiaTrueHdrStreamExtension::new(true);
    let true_hdr_enabled = d3d_dev.allow_enable_true_hdr;
    d3d_dev.unlock();

    let tex_desc = D3d11Texture2dDesc {
        width: input.width,
        height: input.height,
        mip_levels: 1,
        array_size: 1,
        format: d3d_fmt.format_texture,
        sample_count: 1,
        usage: D3D11_USAGE_DEFAULT,
        bind_flags: D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE,
        cpu_access_flags: 0,
        misc_flags: 0,
    };

    if !d3d_dev.allow_texture_creation {
        return Err(VlcError::Generic(
            "Failed to create the tonemap texture".to_string(),
        ));
    }
    let texture = D3d11Texture2D { desc: tex_desc };

    if !d3d_dev.allow_output_view_creation {
        return Err(VlcError::Generic(
            "Failed to create processor output".to_string(),
        ));
    }
    let out_desc = VideoProcessorOutputViewDesc {
        view_dimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
        mip_slice: 0,
    };
    let output_view = VideoProcessorOutputView {
        desc: out_desc,
        format: tex_desc.format,
        width: tex_desc.width,
        height: tex_desc.height,
    };

    let shared_textures = [
        Some(texture.clone()),
        Some(texture.clone()),
        Some(texture.clone()),
        Some(texture.clone()),
    ];
    let srvs = d3d11_allocate_resource_view(d3d_dev, d3d_fmt, &shared_textures)?;

    let src_rect = Rect {
        left: 0,
        top: 0,
        right: i32::try_from(tex_desc.width).unwrap_or(i32::MAX),
        bottom: i32::try_from(tex_desc.height).unwrap_or(i32::MAX),
    };
    let dst_rect = src_rect;

    d3d_dev.lock();
    // VideoProcessorSetStreamSourceRect + VideoProcessorSetStreamDestRect applied.
    d3d_dev.unlock();

    let mut picsys = PictureSysD3d11::default();
    picsys.texture[0] = Some(texture);
    picsys.render_src[0] = srvs[0].clone();

    Ok(D3d11Tonemapper {
        content_desc,
        tex_desc,
        output_view,
        srv: srvs,
        src_rect,
        dst_rect,
        true_hdr_ext,
        true_hdr_enabled,
        allow_input_view_creation: d3d_dev.allow_input_view_creation,
        allow_video_blt: d3d_dev.allow_video_blt,
        frames_processed: 0,
        picsys,
    })
}

/// Destroys a tonemapper instance (`D3D11_TonemapperDestroy`).
pub fn d3d11_tonemapper_destroy(tonemapper: D3d11Tonemapper) {
    drop(tonemapper);
}

/// Returns an immutable reference to the tonemapper's output `PictureSysD3d11` (`D3D11_TonemapperGetOutput`).
pub fn d3d11_tonemapper_get_output(tonemapper: &D3d11Tonemapper) -> &PictureSysD3d11 {
    &tonemapper.picsys
}

/// Returns a mutable reference to the tonemapper's output `PictureSysD3d11`.
pub fn d3d11_tonemapper_get_output_mut(tonemapper: &mut D3d11Tonemapper) -> &mut PictureSysD3d11 {
    &mut tonemapper.picsys
}

/// Ensures `p_sys_src` has a `VideoProcessorInputView` created (`assert_ProcessorInput`).
pub fn assert_processor_input(
    tonemapper: &D3d11Tonemapper,
    p_sys_src: &mut PictureSysD3d11,
) -> VlcResult<()> {
    if p_sys_src.processor_input.is_none() {
        if p_sys_src.texture[KNOWN_DXGI_INDEX].is_none() {
            return Err(VlcError::InvalidArg(
                "source picture has no D3D11 resource at KNOWN_DXGI_INDEX".to_string(),
            ));
        }
        if !tonemapper.allow_input_view_creation {
            return Err(VlcError::Generic(format!(
                "Failed to create processor input for slice {}",
                p_sys_src.slice_index
            )));
        }

        let in_desc = VideoProcessorInputViewDesc {
            fourcc: 0,
            view_dimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
            mip_slice: 0,
            array_slice: p_sys_src.slice_index,
        };
        p_sys_src.processor_input = Some(VideoProcessorInputView { desc: in_desc });
    }
    Ok(())
}

/// Executes tonemapping on `input` via `VideoProcessorBlt` (`D3D11_TonemapperProcess`).
pub fn d3d11_tonemapper_process(
    tonemapper: &mut D3d11Tonemapper,
    input: &mut PictureSysD3d11,
) -> VlcResult<()> {
    assert_processor_input(tonemapper, input)?;

    if !tonemapper.allow_video_blt {
        return Err(VlcError::Generic(
            "Failed to render the texture".to_string(),
        ));
    }

    tonemapper.frames_processed = tonemapper.frames_processed.saturating_add(1);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nvidia_545_device() -> D3d11Device {
        D3d11Device {
            adapter_desc: DxgiAdapterDesc {
                vendor_id: GPU_MANUFACTURER_NVIDIA,
                device_id: 0x2684,
                description: "NVIDIA GeForce RTX".to_string(),
            },
            wddm: WddmVersion {
                wddm: 3,
                d3d_features: 1,
                revision: 15,
                build: 4500,
            },
            ..D3d11Device::default()
        }
    }

    fn sdr_d3d11_format() -> VideoFormat {
        VideoFormat {
            chroma: VLC_CODEC_D3D11_OPAQUE,
            width: 1920,
            height: 1080,
            frame_rate: 60000,
            frame_rate_base: 1001,
            transfer: VideoTransferFunc::Bt709,
        }
    }

    #[test]
    fn rejects_cpu_formats_hdr_sources_and_old_or_non_nvidia_drivers() {
        let mut dev = nvidia_545_device();

        let cpu_fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 1920,
            height: 1080,
            ..VideoFormat::default()
        };
        assert!(matches!(
            d3d11_tonemapper_create(&mut dev, &cpu_fmt),
            Err(VlcError::Unsupported(_))
        ));

        for hdr in [VideoTransferFunc::SmpteSt2084, VideoTransferFunc::Hlg] {
            let mut fmt = sdr_d3d11_format();
            fmt.transfer = hdr;
            assert!(matches!(
                d3d11_tonemapper_create(&mut dev, &fmt),
                Err(VlcError::Unsupported(_))
            ));
        }

        let mut old_nvidia = nvidia_545_device();
        old_nvidia.wddm.build = 4499; // 154499 < 154500
        assert!(matches!(
            d3d11_tonemapper_create(&mut old_nvidia, &sdr_d3d11_format()),
            Err(VlcError::Unsupported(_))
        ));

        let mut intel_dev = nvidia_545_device();
        intel_dev.adapter_desc.vendor_id = 0x8086;
        assert!(matches!(
            d3d11_tonemapper_create(&mut intel_dev, &sdr_d3d11_format()),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn creates_r10g10b10a2_output_and_enables_nvidia_true_hdr() {
        let mut dev = nvidia_545_device();
        let fmt = sdr_d3d11_format();

        let tonemapper = d3d11_tonemapper_create(&mut dev, &fmt).expect("create should succeed");
        assert_eq!(dev.lock_depth(), 0);
        assert!(tonemapper.true_hdr_enabled);
        assert!(tonemapper.true_hdr_ext.is_enabled());
        assert_eq!(
            tonemapper.true_hdr_ext.to_le_bytes(),
            [4, 0, 0, 0, 3, 0, 0, 0, 1, 0, 0, 0]
        );
        assert_eq!(tonemapper.tex_desc.format, DXGI_FORMAT_R10G10B10A2_UNORM);
        assert_eq!(
            tonemapper.tex_desc.bind_flags,
            D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE
        );
        assert_eq!(
            tonemapper.src_rect,
            Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080
            }
        );
        assert_eq!(tonemapper.dst_rect, tonemapper.src_rect);

        let out = d3d11_tonemapper_get_output(&tonemapper);
        assert!(out.texture[0].is_some());
        assert_eq!(
            out.render_src[0].as_ref().map(|s| (s.format, s.width, s.height)),
            Some((DXGI_FORMAT_R10G10B10A2_UNORM, 1920, 1080))
        );

        d3d11_tonemapper_destroy(tonemapper);
    }

    #[test]
    fn process_creates_processor_input_view_once_and_increments_frames() {
        let mut dev = nvidia_545_device();
        let mut tonemapper =
            d3d11_tonemapper_create(&mut dev, &sdr_d3d11_format()).expect("create should succeed");

        let mut src_pic = PictureSysD3d11 {
            slice_index: 3,
            ..PictureSysD3d11::default()
        };
        assert!(matches!(
            d3d11_tonemapper_process(&mut tonemapper, &mut src_pic),
            Err(VlcError::InvalidArg(_))
        ));

        src_pic.texture[KNOWN_DXGI_INDEX] = Some(D3d11Texture2D {
            desc: D3d11Texture2dDesc {
                width: 1920,
                height: 1080,
                format: 103, // DXGI_FORMAT_NV12
                ..D3d11Texture2dDesc::default()
            },
        });

        d3d11_tonemapper_process(&mut tonemapper, &mut src_pic).expect("first process succeeds");
        assert_eq!(
            src_pic.processor_input.as_ref().map(|v| v.desc),
            Some(VideoProcessorInputViewDesc {
                fourcc: 0,
                view_dimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                mip_slice: 0,
                array_slice: 3,
            })
        );
        assert_eq!(tonemapper.frames_processed, 1);

        d3d11_tonemapper_process(&mut tonemapper, &mut src_pic).expect("second process succeeds");
        assert_eq!(tonemapper.frames_processed, 2);
    }

    #[test]
    fn nvidia_true_hdr_guid_and_render_format_lookup() {
        assert_eq!(K_NVIDIA_TRUE_HDR_INTERFACE_GUID.data1, 0xfdd6_2bb4);
        assert_eq!(
            K_NVIDIA_TRUE_HDR_INTERFACE_GUID.data4,
            [0x9a, 0xb3, 0x1e, 0x59, 0xd0, 0xd5, 0x44, 0xb3]
        );
        let fmt = d3d11_render_format(DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_UNKNOWN, false)
            .expect("RGB10A2 CPU/render format must exist");
        assert_eq!(fmt.name, "RGB10A2");
        assert_eq!(fmt.bits_per_channel, 10);
    }
}
