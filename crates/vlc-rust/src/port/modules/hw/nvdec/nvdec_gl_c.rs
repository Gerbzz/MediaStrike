//! Pure-Rust port of `videolan/vlc` `modules/hw/nvdec/nvdec_gl.c`
//! ("OpenGL NVDEC opaque converter").
//!
//! Upstream provenance:
//! - Source: `modules/hw/nvdec/nvdec_gl.c` (plus companion definitions from
//!   `modules/hw/nvdec/nvdec_fmt.h` and `modules/hw/nvdec/nvdec_priv.h`)
//! - Copyright (C) 2019 VLC authors, VideoLAN and VideoLabs
//! - Author: Steve Lhomme <robux4@videolabs.io>
//! - License: LGPL-2.1-or-later

use crate::prelude::*;

/// Maximum number of picture planes (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// OpenGL constants used by `nvdec_gl.c`.
pub const GL_NO_ERROR: u32 = 0;
pub const GL_TEXTURE_2D: u32 = 0x0DE1;
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;
pub const GL_RED: u32 = 0x1903;
pub const GL_RG: u32 = 0x8227;
pub const GL_R16: i32 = 0x822A;
pub const GL_RG16: i32 = 0x822C;
pub const GL_RED_INTERNAL: i32 = 0x1903;
pub const GL_RG_INTERNAL: i32 = 0x8227;

/// CUDA flags & constants referenced by `nvdec_gl.c`.
pub const CU_GRAPHICS_REGISTER_FLAGS_WRITE_DISCARD: u32 = 2;

/// NVDEC opaque & decoded VLC video chroma fourccs (`vlc_fourcc.h`).
pub const VLC_CODEC_NVDEC_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"NVD8");
pub const VLC_CODEC_NVDEC_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"NVD0");
pub const VLC_CODEC_NVDEC_OPAQUE_16B: VlcFourcc = VlcFourcc::from_bytes(*b"NVD6");
pub const VLC_CODEC_NVDEC_OPAQUE_444: VlcFourcc = VlcFourcc::from_bytes(*b"NV48");
pub const VLC_CODEC_NVDEC_OPAQUE_444_16B: VlcFourcc = VlcFourcc::from_bytes(*b"NV46");

pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");

/// Module registration metadata (`vlc_module_begin () ... vlc_module_end ()`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub subcategory: &'static str,
    pub shortcut: &'static str,
}

pub const NVDEC_GL_MODULE_DESC: ModuleDescriptor = ModuleDescriptor {
    description: "NVDEC OpenGL surface converter",
    capability: "glinterop",
    score: 2,
    subcategory: "SUBCAT_VIDEO_VOUT",
    shortcut: "nvdec",
};

/// Picture orientation (`video_orientation_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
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

    pub const fn from_bits(bits: u8) -> Self {
        match bits & 7 {
            0 => Self::TopLeft,
            1 => Self::TopRight,
            2 => Self::BottomLeft,
            3 => Self::BottomRight,
            4 => Self::LeftTop,
            5 => Self::LeftBottom,
            6 => Self::RightTop,
            _ => Self::RightBottom,
        }
    }

    pub const fn to_bits(self) -> u8 {
        self as u8
    }

    /// Applies vertical flip (`ORIENT_VFLIP(orient)`).
    pub const fn vflip(self) -> Self {
        Self::from_bits(self.to_bits() ^ 2)
    }

    /// Applies horizontal flip (`ORIENT_HFLIP(orient)`).
    pub const fn hflip(self) -> Self {
        Self::from_bits(self.to_bits() ^ 1)
    }
}

/// Video transform (`video_transform_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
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

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Minimal `video_format_t` fields accessed by `nvdec_gl.c`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub orientation: VideoOrientation,
    pub space: ColorSpace,
}

/// Applies `transform` to `fmt` (`video_format_TransformBy` in `src/misc/es_format.c`).
pub fn video_format_transform_by(fmt: &mut VideoFormat, transform: VideoTransform) {
    let orig = fmt.orientation.to_bits();
    let t = transform as u8;
    // Compose dihedral group D4 orientation bits matching VLC's video_format_TransformBy:
    // bit 2 = transpose, bit 1 = vflip, bit 0 = hflip.
    let swap_hv = (t & 4) != 0;
    let orig_low = if swap_hv {
        ((orig & 1) << 1) | ((orig >> 1) & 1)
    } else {
        orig & 3
    };
    let next = ((orig & 4) ^ (t & 4)) | (orig_low ^ (t & 3));
    fmt.orientation = VideoOrientation::from_bits(next);

    if swap_hv {
        std::mem::swap(&mut fmt.i_width, &mut fmt.i_height);
        std::mem::swap(&mut fmt.i_visible_width, &mut fmt.i_visible_height);
        std::mem::swap(&mut fmt.i_x_offset, &mut fmt.i_y_offset);
    }
}

/// Maps an NVDEC opaque chroma to its underlying VLC software chroma (`NVDECToVlcChroma`).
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

/// Returns `true` when `fourcc` is one of the NVDEC opaque chromas (`is_nvdec_opaque`).
pub const fn is_nvdec_opaque(fourcc: VlcFourcc) -> bool {
    nvdec_to_vlc_chroma(fourcc).is_some()
}

/// Returns `vlc_chroma_description_t.pixel_size` for NVDEC render chromas.
pub const fn chroma_pixel_size(chroma: VlcFourcc) -> Option<u32> {
    if chroma.0 == VLC_CODEC_NV12.0 || chroma.0 == VLC_CODEC_I444.0 {
        Some(1)
    } else if chroma.0 == VLC_CODEC_P010.0
        || chroma.0 == VLC_CODEC_P016.0
        || chroma.0 == VLC_CODEC_I444_16L.0
    {
        Some(2)
    } else {
        None
    }
}

/// Opaque CUDA driver handles modeled in pure safe Rust.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CuContext(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CuDevice(pub i32);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CuDevicePtr(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CuGraphicsResource(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CuArray(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CuMemoryType {
    Device,
    Array,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CuGlDeviceList {
    All,
    CurrentFrame,
    NextFrame,
}

/// CUDA 2D copy descriptor (`CUDA_MEMCPY2D`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CudaMemcpy2D {
    pub src_memory_type: CuMemoryType,
    pub src_device: CuDevicePtr,
    pub src_pitch: usize,
    pub src_y: usize,
    pub dst_memory_type: CuMemoryType,
    pub dst_array: CuArray,
    pub width_in_bytes: usize,
    pub height: usize,
}

/// CUDA driver status code (`CUresult`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct CudaStatus(pub u32);

impl CudaStatus {
    pub const SUCCESS: Self = Self(0);
}

/// Decoder device kind (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecoderDeviceType {
    None,
    Nvdec,
    Other(u32),
}

/// NVDEC decoder device payload (`decoder_device_nvdec_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecoderDeviceNvdec {
    pub cu_ctx: CuContext,
}

/// Held decoder device (`vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecoderDevice {
    pub device_type: DecoderDeviceType,
    pub nvdec: Option<DecoderDeviceNvdec>,
}

impl DecoderDevice {
    /// Mirrors `GetNVDECOpaqueDevice(vlc_decoder_device *device)`.
    pub fn get_nvdec_opaque_device(&self) -> Option<&DecoderDeviceNvdec> {
        if self.device_type != DecoderDeviceType::Nvdec {
            return None;
        }
        self.nvdec.as_ref()
    }
}

/// NVDEC picture context (`pic_context_nvdec_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PicContextNvdec {
    pub device_ptr: CuDevicePtr,
    pub buffer_pitch: u32,
    pub buffer_height: u32,
}

/// OpenGL texture plane configuration (`struct vlc_gl_tex_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlTexCfg {
    pub w: VlcRational,
    pub h: VlcRational,
    pub internal: i32,
    pub format: u32,
    pub tex_type: u32,
}

/// Safe OpenGL function dispatch table corresponding to `converter_sys_t.gl`.
pub trait GlApi {
    fn bind_texture(&mut self, target: u32, texture: u32);
    fn get_error(&mut self) -> u32;
    #[allow(clippy::too_many_arguments)]
    fn tex_image_2d(
        &mut self,
        target: u32,
        level: i32,
        internal_format: i32,
        width: i32,
        height: i32,
        border: i32,
        format: u32,
        tex_type: u32,
    );
}

/// Safe CUDA driver API dispatch table corresponding to `CudaFunctions`.
pub trait CudaApi {
    fn ctx_push_current(&mut self, ctx: CuContext) -> CudaStatus;
    fn ctx_pop_current(&mut self) -> CudaStatus;
    fn ctx_get_device(&mut self) -> Result<CuDevice, CudaStatus>;
    fn ctx_create(&mut self, flags: u32, dev: CuDevice) -> Result<CuContext, CudaStatus>;
    fn ctx_destroy(&mut self, ctx: CuContext) -> CudaStatus;
    fn gl_get_devices(
        &mut self,
        max_devices: u32,
        device_list: CuGlDeviceList,
    ) -> Result<(u32, CuDevice), CudaStatus>;
    fn graphics_gl_register_image(
        &mut self,
        image: u32,
        target: u32,
        flags: u32,
    ) -> Result<CuGraphicsResource, CudaStatus>;
    fn graphics_map_resources(&mut self, res: CuGraphicsResource) -> CudaStatus;
    fn graphics_sub_resource_get_mapped_array(
        &mut self,
        res: CuGraphicsResource,
        array_index: u32,
        mip_level: u32,
    ) -> Result<CuArray, CudaStatus>;
    fn graphics_unmap_resources(&mut self, res: CuGraphicsResource) -> CudaStatus;
    fn memcpy_2d_async(&mut self, copy: &CudaMemcpy2D) -> CudaStatus;
    fn get_error_name(&self, status: CudaStatus) -> &'static str;
    fn get_error_string(&self, status: CudaStatus) -> &'static str;
}

/// Mirrors `CudaCheckErr` / `CALL_CUDA` in `nvdec_priv.h` and `nvdec_gl.c`.
pub fn cuda_check_err<C: CudaApi + ?Sized>(
    cuda: &C,
    status: CudaStatus,
    func_name: &str,
) -> VlcResult<()> {
    if status != CudaStatus::SUCCESS {
        let err_name = cuda.get_error_name(status);
        let err_str = cuda.get_error_string(status);
        return Err(VlcError::Generic(format!(
            "{func_name} failed: {err_str} ({err_name})"
        )));
    }
    Ok(())
}

/// Private state for the NVDEC GL interop converter (`converter_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ConverterSys {
    pub device: DecoderDevice,
    pub cu_converter_ctx: Option<CuContext>,
    pub cu_res: [Option<CuGraphicsResource>; PICTURE_PLANE_MAX],
    pub mapped_array: [Option<CuArray>; PICTURE_PLANE_MAX],
    pub pixel_size: u32,
}

/// OpenGL interop instance (`struct vlc_gl_interop`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcGlInterop {
    pub tex_target: u32,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub texs: [VlcGlTexCfg; PICTURE_PLANE_MAX],
    pub tex_count: usize,
    pub sys: Option<ConverterSys>,
}

/// Configures `interop.tex_count` and `interop.texs` for `render_chroma`.
fn configure_textures_for_chroma(
    interop: &mut VlcGlInterop,
    render_chroma: VlcFourcc,
) -> VlcResult<()> {
    if render_chroma.0 == VLC_CODEC_P010.0 || render_chroma.0 == VLC_CODEC_P016.0 {
        interop.tex_count = 2;
        interop.texs[0] = VlcGlTexCfg {
            w: VlcRational::new(1, 1),
            h: VlcRational::new(1, 1),
            internal: GL_R16,
            format: GL_RED,
            tex_type: GL_UNSIGNED_BYTE,
        };
        interop.texs[1] = VlcGlTexCfg {
            w: VlcRational::new(1, 2),
            h: VlcRational::new(1, 2),
            internal: GL_RG16,
            format: GL_RG,
            tex_type: GL_UNSIGNED_BYTE,
        };
    } else if render_chroma.0 == VLC_CODEC_I444.0 {
        interop.tex_count = 3;
        let cfg = VlcGlTexCfg {
            w: VlcRational::new(1, 1),
            h: VlcRational::new(1, 1),
            internal: GL_RED_INTERNAL,
            format: GL_RED,
            tex_type: GL_UNSIGNED_BYTE,
        };
        interop.texs[0] = cfg;
        interop.texs[1] = cfg;
        interop.texs[2] = cfg;
    } else if render_chroma.0 == VLC_CODEC_I444_16L.0 {
        interop.tex_count = 3;
        let cfg = VlcGlTexCfg {
            w: VlcRational::new(1, 1),
            h: VlcRational::new(1, 1),
            internal: GL_R16,
            format: GL_RED,
            tex_type: GL_UNSIGNED_BYTE,
        };
        interop.texs[0] = cfg;
        interop.texs[1] = cfg;
        interop.texs[2] = cfg;
    } else if render_chroma.0 == VLC_CODEC_NV12.0 {
        interop.tex_count = 2;
        interop.texs[0] = VlcGlTexCfg {
            w: VlcRational::new(1, 1),
            h: VlcRational::new(1, 1),
            internal: GL_RED_INTERNAL,
            format: GL_RED,
            tex_type: GL_UNSIGNED_BYTE,
        };
        interop.texs[1] = VlcGlTexCfg {
            w: VlcRational::new(1, 2),
            h: VlcRational::new(1, 2),
            internal: GL_RG_INTERNAL,
            format: GL_RG,
            tex_type: GL_UNSIGNED_BYTE,
        };
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported NVDEC render chroma {}",
            render_chroma
        )));
    }

    Ok(())
}

/// Opens the NVDEC OpenGL interop converter (`Open` in `nvdec_gl.c`).
pub fn open<C: CudaApi>(
    interop: &mut VlcGlInterop,
    device: Option<DecoderDevice>,
    cuda: &mut C,
) -> VlcResult<()> {
    if !is_nvdec_opaque(interop.fmt_in.i_chroma) {
        return Err(VlcError::Generic("input chroma is not NVDEC opaque".into()));
    }

    let device = device.ok_or_else(|| VlcError::Generic("missing decoder device".into()))?;
    if device.device_type != DecoderDeviceType::Nvdec {
        return Err(VlcError::Generic("decoder device is not NVDEC".into()));
    }

    let dev_sys = device
        .get_nvdec_opaque_device()
        .ok_or_else(|| VlcError::Generic("missing NVDEC opaque device".into()))?;
    let dec_ctx = dev_sys.cu_ctx;

    let mut sys = ConverterSys {
        device,
        cu_converter_ctx: None,
        cu_res: [None; PICTURE_PLANE_MAX],
        mapped_array: [None; PICTURE_PLANE_MAX],
        pixel_size: 0,
    };

    let res = (|| -> VlcResult<()> {
        let (_device_count, cu_dec_device) = cuda
            .gl_get_devices(1, CuGlDeviceList::All)
            .map_err(|s| cuda_check_err(cuda, s, "cuGLGetDevices").unwrap_err())?;

        let push_status = cuda.ctx_push_current(dec_ctx);
        cuda_check_err(cuda, push_status, "cuCtxPushCurrent")?;
        let dev_res = cuda.ctx_get_device();
        let pop_status = cuda.ctx_pop_current();
        cuda_check_err(cuda, pop_status, "cuCtxPopCurrent")?;
        let cu_converter_device =
            dev_res.map_err(|s| cuda_check_err(cuda, s, "cuCtxGetDevice").unwrap_err())?;

        if cu_converter_device != cu_dec_device {
            let new_ctx = cuda
                .ctx_create(0, cu_converter_device)
                .map_err(|s| cuda_check_err(cuda, s, "cuCtxCreate").unwrap_err())?;
            sys.cu_converter_ctx = Some(new_ctx);
        }

        /* The pictures are uploaded upside-down */
        video_format_transform_by(&mut interop.fmt_out, VideoTransform::VFlip);

        let render_chroma = nvdec_to_vlc_chroma(interop.fmt_in.i_chroma)
            .ok_or_else(|| VlcError::Generic("invalid NVDEC chroma".into()))?;
        let pixel_size = chroma_pixel_size(render_chroma)
            .ok_or_else(|| VlcError::Generic("missing chroma description".into()))?;
        sys.pixel_size = pixel_size;

        configure_textures_for_chroma(interop, render_chroma)?;

        interop.tex_target = GL_TEXTURE_2D;
        interop.fmt_out.i_chroma = render_chroma;
        interop.fmt_out.space = interop.fmt_in.space;
        Ok(())
    })();

    if let Err(err) = res {
        if let Some(ctx) = sys.cu_converter_ctx.take() {
            let destroy_status = cuda.ctx_destroy(ctx);
            let _ = cuda_check_err(cuda, destroy_status, "cuCtxDestroy");
        }
        return Err(err);
    }

    interop.sys = Some(sys);
    Ok(())
}

/// Allocates OpenGL textures and registers them with CUDA (`tc_nvdec_gl_allocate_texture`).
pub fn tc_nvdec_gl_allocate_texture<G: GlApi, C: CudaApi>(
    interop: &mut VlcGlInterop,
    textures: &[u32],
    tex_width: &[i32],
    tex_height: &[i32],
    gl: &mut G,
    cuda: &mut C,
) -> VlcResult<()> {
    let tex_count = interop.tex_count;
    if tex_count > PICTURE_PLANE_MAX
        || textures.len() < tex_count
        || tex_width.len() < tex_count
        || tex_height.len() < tex_count
    {
        return Err(VlcError::InvalidArg(
            "texture slice length smaller than tex_count".into(),
        ));
    }

    let tex_target = interop.tex_target;
    let texs = interop.texs;
    let sys = interop
        .sys
        .as_mut()
        .ok_or_else(|| VlcError::Generic("NVDEC GL converter not opened".into()))?;
    let dev_sys = sys
        .device
        .get_nvdec_opaque_device()
        .ok_or_else(|| VlcError::Generic("missing NVDEC opaque device".into()))?;
    let active_ctx = sys.cu_converter_ctx.unwrap_or(dev_sys.cu_ctx);

    let push_status = cuda.ctx_push_current(active_ctx);
    cuda_check_err(cuda, push_status, "cuCtxPushCurrent")?;

    let body_res = (|| -> VlcResult<()> {
        for i in 0..tex_count {
            gl.bind_texture(tex_target, textures[i]);
            gl.tex_image_2d(
                tex_target,
                0,
                texs[i].internal,
                tex_width[i],
                tex_height[i],
                0,
                texs[i].format,
                texs[i].tex_type,
            );
            if gl.get_error() != GL_NO_ERROR {
                return Err(VlcError::Generic("could not alloc PBO buffers".into()));
            }

            let reg_res = cuda
                .graphics_gl_register_image(
                    textures[i],
                    tex_target,
                    CU_GRAPHICS_REGISTER_FLAGS_WRITE_DISCARD,
                )
                .map_err(|s| cuda_check_err(cuda, s, "cuGraphicsGLRegisterImage").unwrap_err())?;
            sys.cu_res[i] = Some(reg_res);

            let map_status = cuda.graphics_map_resources(reg_res);
            cuda_check_err(cuda, map_status, "cuGraphicsMapResources")?;

            let mapped = cuda
                .graphics_sub_resource_get_mapped_array(reg_res, 0, 0)
                .map_err(|s| {
                    cuda_check_err(cuda, s, "cuGraphicsSubResourceGetMappedArray").unwrap_err()
                })?;
            sys.mapped_array[i] = Some(mapped);

            let unmap_status = cuda.graphics_unmap_resources(reg_res);
            cuda_check_err(cuda, unmap_status, "cuGraphicsUnmapResources")?;

            gl.bind_texture(tex_target, 0);
        }
        Ok(())
    })();

    let pop_status = cuda.ctx_pop_current();
    let _ = cuda_check_err(cuda, pop_status, "cuCtxPopCurrent");
    body_res
}

/// Copies decoded NVDEC CUDA planes into the mapped OpenGL texture arrays (`tc_nvdec_gl_update`).
pub fn tc_nvdec_gl_update<C: CudaApi>(
    interop: &VlcGlInterop,
    _textures: &[u32],
    tex_widths: &[i32],
    tex_heights: &[i32],
    src_pic: &PicContextNvdec,
    _plane_offsets: Option<&[usize]>,
    cuda: &mut C,
) -> VlcResult<()> {
    let tex_count = interop.tex_count;
    if tex_count == 0 {
        return Ok(());
    }
    if tex_count > PICTURE_PLANE_MAX
        || tex_widths.is_empty()
        || tex_heights.len() < tex_count
    {
        return Err(VlcError::InvalidArg(
            "invalid texture dimensions for update".into(),
        ));
    }

    let sys = interop
        .sys
        .as_ref()
        .ok_or_else(|| VlcError::Generic("NVDEC GL converter not opened".into()))?;
    let dev_sys = sys
        .device
        .get_nvdec_opaque_device()
        .ok_or_else(|| VlcError::Generic("missing NVDEC opaque device".into()))?;
    let active_ctx = sys.cu_converter_ctx.unwrap_or(dev_sys.cu_ctx);

    let push_status = cuda.ctx_push_current(active_ctx);
    cuda_check_err(cuda, push_status, "cuCtxPushCurrent")?;

    let copy_res = (|| -> VlcResult<()> {
        let mut src_y: usize = 0;
        let width_in_bytes = usize::try_from(tex_widths[0])
            .map_err(|_| VlcError::InvalidArg("negative texture width".into()))?
            .saturating_mul(sys.pixel_size as usize);

        for i in 0..tex_count {
            let dst_array = sys.mapped_array[i].ok_or_else(|| {
                VlcError::Generic("texture plane has no mapped CUDA array".into())
            })?;
            let height = usize::try_from(tex_heights[i])
                .map_err(|_| VlcError::InvalidArg("negative texture height".into()))?;

            let cu_cpy = CudaMemcpy2D {
                src_memory_type: CuMemoryType::Device,
                src_device: src_pic.device_ptr,
                src_pitch: src_pic.buffer_pitch as usize,
                src_y,
                dst_memory_type: CuMemoryType::Array,
                dst_array,
                width_in_bytes,
                height,
            };
            let copy_status = cuda.memcpy_2d_async(&cu_cpy);
            cuda_check_err(cuda, copy_status, "cuMemcpy2DAsync")?;
            src_y = src_y.saturating_add(src_pic.buffer_height as usize);
        }
        Ok(())
    })();

    let pop_status = cuda.ctx_pop_current();
    let _ = cuda_check_err(cuda, pop_status, "cuCtxPopCurrent");
    copy_res
}

/// Releases the NVDEC GL interop converter state (`tc_nvdec_gl_close`).
pub fn tc_nvdec_gl_close(interop: &mut VlcGlInterop) {
    interop.sys = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockGl {
        bound: Vec<(u32, u32)>,
        allocs: Vec<(u32, i32, i32, i32, u32, u32)>,
        next_error: u32,
    }

    impl GlApi for MockGl {
        fn bind_texture(&mut self, target: u32, texture: u32) {
            self.bound.push((target, texture));
        }

        fn get_error(&mut self) -> u32 {
            self.next_error
        }

        fn tex_image_2d(
            &mut self,
            target: u32,
            _level: i32,
            internal_format: i32,
            width: i32,
            height: i32,
            _border: i32,
            format: u32,
            tex_type: u32,
        ) {
            self.allocs
                .push((target, internal_format, width, height, format, tex_type));
        }
    }

    struct MockCuda {
        gl_device: CuDevice,
        ctx_device: CuDevice,
        created_ctx: CuContext,
        pushed: Vec<CuContext>,
        pop_count: usize,
        destroyed: Vec<CuContext>,
        copies: Vec<CudaMemcpy2D>,
        fail_memcpy_on_plane: Option<usize>,
        next_res_id: u64,
    }

    impl Default for MockCuda {
        fn default() -> Self {
            Self {
                gl_device: CuDevice(0),
                ctx_device: CuDevice(0),
                created_ctx: CuContext(99),
                pushed: Vec::new(),
                pop_count: 0,
                destroyed: Vec::new(),
                copies: Vec::new(),
                fail_memcpy_on_plane: None,
                next_res_id: 10,
            }
        }
    }

    impl CudaApi for MockCuda {
        fn ctx_push_current(&mut self, ctx: CuContext) -> CudaStatus {
            self.pushed.push(ctx);
            CudaStatus::SUCCESS
        }

        fn ctx_pop_current(&mut self) -> CudaStatus {
            self.pop_count += 1;
            CudaStatus::SUCCESS
        }

        fn ctx_get_device(&mut self) -> Result<CuDevice, CudaStatus> {
            Ok(self.ctx_device)
        }

        fn ctx_create(&mut self, _flags: u32, _dev: CuDevice) -> Result<CuContext, CudaStatus> {
            Ok(self.created_ctx)
        }

        fn ctx_destroy(&mut self, ctx: CuContext) -> CudaStatus {
            self.destroyed.push(ctx);
            CudaStatus::SUCCESS
        }

        fn gl_get_devices(
            &mut self,
            _max_devices: u32,
            _device_list: CuGlDeviceList,
        ) -> Result<(u32, CuDevice), CudaStatus> {
            Ok((1, self.gl_device))
        }

        fn graphics_gl_register_image(
            &mut self,
            image: u32,
            _target: u32,
            _flags: u32,
        ) -> Result<CuGraphicsResource, CudaStatus> {
            let id = self.next_res_id + u64::from(image);
            Ok(CuGraphicsResource(id))
        }

        fn graphics_map_resources(&mut self, _res: CuGraphicsResource) -> CudaStatus {
            CudaStatus::SUCCESS
        }

        fn graphics_sub_resource_get_mapped_array(
            &mut self,
            res: CuGraphicsResource,
            _array_index: u32,
            _mip_level: u32,
        ) -> Result<CuArray, CudaStatus> {
            Ok(CuArray(res.0 * 100))
        }

        fn graphics_unmap_resources(&mut self, _res: CuGraphicsResource) -> CudaStatus {
            CudaStatus::SUCCESS
        }

        fn memcpy_2d_async(&mut self, copy: &CudaMemcpy2D) -> CudaStatus {
            if self.fail_memcpy_on_plane == Some(self.copies.len()) {
                return CudaStatus(1);
            }
            self.copies.push(*copy);
            CudaStatus::SUCCESS
        }

        fn get_error_name(&self, status: CudaStatus) -> &'static str {
            if status == CudaStatus::SUCCESS {
                "CUDA_SUCCESS"
            } else {
                "CUDA_ERROR_INVALID_VALUE"
            }
        }

        fn get_error_string(&self, status: CudaStatus) -> &'static str {
            if status == CudaStatus::SUCCESS {
                "no error"
            } else {
                "invalid argument"
            }
        }
    }

    fn nvdec_device(ctx: u64) -> DecoderDevice {
        DecoderDevice {
            device_type: DecoderDeviceType::Nvdec,
            nvdec: Some(DecoderDeviceNvdec {
                cu_ctx: CuContext(ctx),
            }),
        }
    }

    #[test]
    fn chroma_mapping_and_opaque_detection() {
        assert!(is_nvdec_opaque(VLC_CODEC_NVDEC_OPAQUE));
        assert!(is_nvdec_opaque(VLC_CODEC_NVDEC_OPAQUE_10B));
        assert!(is_nvdec_opaque(VLC_CODEC_NVDEC_OPAQUE_16B));
        assert!(is_nvdec_opaque(VLC_CODEC_NVDEC_OPAQUE_444));
        assert!(is_nvdec_opaque(VLC_CODEC_NVDEC_OPAQUE_444_16B));
        assert!(!is_nvdec_opaque(VLC_CODEC_NV12));

        assert_eq!(nvdec_to_vlc_chroma(VLC_CODEC_NVDEC_OPAQUE), Some(VLC_CODEC_NV12));
        assert_eq!(nvdec_to_vlc_chroma(VLC_CODEC_NVDEC_OPAQUE_10B), Some(VLC_CODEC_P010));
        assert_eq!(nvdec_to_vlc_chroma(VLC_CODEC_NVDEC_OPAQUE_444_16B), Some(VLC_CODEC_I444_16L));
        assert_eq!(chroma_pixel_size(VLC_CODEC_NV12), Some(1));
        assert_eq!(chroma_pixel_size(VLC_CODEC_P010), Some(2));
    }

    #[test]
    fn open_configures_p010_and_secondary_context() {
        let mut interop = VlcGlInterop {
            fmt_in: VideoFormat {
                i_chroma: VLC_CODEC_NVDEC_OPAQUE_10B,
                space: ColorSpace::Bt709,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut cuda = MockCuda {
            gl_device: CuDevice(0),
            ctx_device: CuDevice(1),
            created_ctx: CuContext(42),
            ..Default::default()
        };

        open(&mut interop, Some(nvdec_device(7)), &mut cuda).expect("open should succeed");

        assert_eq!(interop.tex_target, GL_TEXTURE_2D);
        assert_eq!(interop.tex_count, 2);
        assert_eq!(interop.texs[0].internal, GL_R16);
        assert_eq!(interop.texs[1].internal, GL_RG16);
        assert_eq!(interop.texs[1].w, VlcRational::new(1, 2));
        assert_eq!(interop.fmt_out.i_chroma, VLC_CODEC_P010);
        assert_eq!(interop.fmt_out.space, ColorSpace::Bt709);
        assert_eq!(interop.fmt_out.orientation, VideoOrientation::VFLIPPED);
        assert_eq!(interop.sys.as_ref().unwrap().cu_converter_ctx, Some(CuContext(42)));
        assert_eq!(interop.sys.as_ref().unwrap().pixel_size, 2);
    }

    #[test]
    fn allocate_and_update_copy_planes_and_pop_ctx() {
        let mut interop = VlcGlInterop {
            fmt_in: VideoFormat {
                i_chroma: VLC_CODEC_NVDEC_OPAQUE,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut cuda = MockCuda::default();
        let mut gl = MockGl::default();

        open(&mut interop, Some(nvdec_device(5)), &mut cuda).unwrap();
        let textures = [1u32, 2u32];
        let widths = [1920i32, 960i32];
        let heights = [1080i32, 540i32];

        tc_nvdec_gl_allocate_texture(&mut interop, &textures, &widths, &heights, &mut gl, &mut cuda)
            .expect("allocate should succeed");
        assert_eq!(gl.allocs.len(), 2);

        let pic = PicContextNvdec {
            device_ptr: CuDevicePtr(0x1000_0000),
            buffer_pitch: 2048,
            buffer_height: 1088,
        };
        tc_nvdec_gl_update(&interop, &textures, &widths, &heights, &pic, None, &mut cuda)
            .expect("update should succeed");

        assert_eq!(cuda.copies.len(), 2);
        assert_eq!(cuda.copies[0].src_y, 0);
        assert_eq!(cuda.copies[0].width_in_bytes, 1920);
        assert_eq!(cuda.copies[0].height, 1080);
        assert_eq!(cuda.copies[1].src_y, 1088);
        assert_eq!(cuda.copies[1].width_in_bytes, 1920);
        assert_eq!(cuda.copies[1].height, 540);
        assert_eq!(cuda.pushed.len(), cuda.pop_count);

        tc_nvdec_gl_close(&mut interop);
        assert!(interop.sys.is_none());
    }

    #[test]
    fn allocate_gl_error_and_update_cuda_error_pop_context() {
        let mut interop = VlcGlInterop {
            fmt_in: VideoFormat {
                i_chroma: VLC_CODEC_NVDEC_OPAQUE_444,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut cuda = MockCuda::default();
        open(&mut interop, Some(nvdec_device(9)), &mut cuda).unwrap();
        assert_eq!(interop.tex_count, 3);

        let mut bad_gl = MockGl {
            next_error: 0x0505,
            ..Default::default()
        };
        let err = tc_nvdec_gl_allocate_texture(
            &mut interop,
            &[1, 2, 3],
            &[64, 64, 64],
            &[64, 64, 64],
            &mut bad_gl,
            &mut cuda,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(ref m) if m.contains("PBO buffers")));
        assert_eq!(cuda.pushed.len(), cuda.pop_count);

        let mut good_gl = MockGl::default();
        tc_nvdec_gl_allocate_texture(
            &mut interop,
            &[1, 2, 3],
            &[64, 64, 64],
            &[64, 64, 64],
            &mut good_gl,
            &mut cuda,
        )
        .unwrap();

        cuda.fail_memcpy_on_plane = Some(1);
        let pic = PicContextNvdec {
            device_ptr: CuDevicePtr(0x2000),
            buffer_pitch: 64,
            buffer_height: 64,
        };
        let err = tc_nvdec_gl_update(&interop, &[1, 2, 3], &[64, 64, 64], &[64, 64, 64], &pic, None, &mut cuda)
            .unwrap_err();
        assert!(matches!(err, VlcError::Generic(ref m) if m.contains("cuMemcpy2DAsync")));
        assert_eq!(cuda.pushed.len(), cuda.pop_count);
    }
}
