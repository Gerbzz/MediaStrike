//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/interop_cvpx.m`
//! (Apple OpenGL CVPX opaque converter).
//!
//! Upstream provenance:
//! - File: `modules/video_output/opengl/interop_cvpx.m`
//! - Copyright (C) 2017 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module configures and updates OpenGL / OpenGL ES textures backed by
//! Apple CoreVideo pixel buffers (`CVPixelBufferRef`), supporting both the
//! iOS `CVOpenGLESTextureCache` path (`GL_TEXTURE_2D`) and the macOS
//! `IOSurface` / `CGLTexImageIOSurface2D` path (`GL_TEXTURE_RECTANGLE`).

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Upstream VLC module metadata (`vlc_module_begin ()`).
pub const MODULE_DESCRIPTION: &str = "Apple OpenGL CVPX converter";
pub const MODULE_CAPABILITY: &str = "glinterop";
pub const MODULE_SCORE: i32 = 1;
pub const MODULE_SUBCATEGORY: u32 = SUBCAT_VIDEO_VOUT;

/// Video output subcategory identifier (`SUBCAT_VIDEO_VOUT`).
pub const SUBCAT_VIDEO_VOUT: u32 = 301;

/// Maximum number of planes in a VLC `picture_t` (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

// --- VLC Chroma FourCCs (`include/vlc_fourcc.h`) ---

pub const VLC_CODEC_CVPX_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"CVPN");
pub const VLC_CODEC_CVPX_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"CVPY");
pub const VLC_CODEC_CVPX_I420: VlcFourcc = VlcFourcc::from_bytes(*b"CVPI");
pub const VLC_CODEC_CVPX_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"CVPB");
pub const VLC_CODEC_CVPX_P010: VlcFourcc = VlcFourcc::from_bytes(*b"CVPP");

pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");

// --- OpenGL / Apple GL Constants (`gl_common.h` & Khronos / Apple GL headers) ---

pub const GL_NO_ERROR: u32 = 0;
pub const GL_TEXTURE_2D: u32 = 0x0DE1;
pub const GL_TEXTURE_RECTANGLE: u32 = 0x84F5;
pub const GL_TEXTURE0: u32 = 0x84C0;

pub const GL_RED: u32 = 0x1903;
pub const GL_RGB: u32 = 0x1907;
pub const GL_RGBA: u32 = 0x1908;
pub const GL_LUMINANCE: u32 = 0x1909;
pub const GL_LUMINANCE_ALPHA: u32 = 0x190A;
pub const GL_BGRA: u32 = 0x80E1;
pub const GL_RG: u32 = 0x8227;
pub const GL_R16: u32 = 0x822A;
pub const GL_RG16: u32 = 0x822C;
pub const GL_RGB_422_APPLE: u32 = 0x8A1F;

pub const GL_UNSIGNED_BYTE: u32 = 0x1401;
pub const GL_UNSIGNED_SHORT: u32 = 0x1403;
pub const GL_UNSIGNED_SHORT_8_8_APPLE: u32 = 0x85BA;
pub const GL_UNSIGNED_INT_8_8_8_8_REV: u32 = 0x8367;

pub const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
pub const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
pub const GL_TEXTURE_WRAP_S: u32 = 0x2802;
pub const GL_TEXTURE_WRAP_T: u32 = 0x2803;
pub const GL_LINEAR: i32 = 0x2601;
pub const GL_CLAMP_TO_EDGE: i32 = 0x812F;

/// OpenGL API flavor (`vlc_gl_api_type` in `include/vlc_opengl.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcGlApiType {
    #[default]
    OpenGl,
    OpenGlEs2,
}

/// Picture orientation (`video_orientation_t` in `include/vlc_es.h`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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
    /// Constructs an orientation from its 3-bit VLC encoding.
    pub const fn from_bits(bits: u8) -> Self {
        match bits & 0x7 {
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

    /// Returns the 3-bit VLC encoding of this orientation.
    pub const fn to_bits(self) -> u8 {
        self as u8
    }

    /// Applies vertical flip (`ORIENT_VFLIP(orient) = orient ^ 2`).
    pub const fn vflip(self) -> Self {
        Self::from_bits(self.to_bits() ^ 2)
    }

    /// Applies horizontal flip (`ORIENT_HFLIP(orient) = orient ^ 1`).
    pub const fn hflip(self) -> Self {
        Self::from_bits(self.to_bits() ^ 1)
    }

    /// Returns true if the orientation swaps width and height (`(orient & 4) != 0`).
    pub const fn is_swap(self) -> bool {
        (self.to_bits() & 4) != 0
    }

    /// Applies a `VideoTransform` to this orientation (`video_format_TransformBy` semantics).
    pub const fn transformed_by(self, transform: VideoTransform) -> Self {
        let o = self.to_bits();
        let t = transform as u8;
        // If transform swaps axes and orientation does not match parity, XOR flip bits accordingly;
        // in general VLC composes orientation dihedral group elements via lookup or bit ops.
        match transform {
            VideoTransform::Identity => self,
            VideoTransform::HFlip => Self::from_bits(o ^ 1),
            VideoTransform::VFlip => Self::from_bits(o ^ 2),
            VideoTransform::R180 => Self::from_bits(o ^ 3),
            VideoTransform::Transpose => {
                if (o & 4) == 0 {
                    Self::from_bits(o ^ 4)
                } else {
                    Self::from_bits((o ^ 4) ^ if ((o ^ (o >> 1)) & 1) != 0 { 3 } else { 0 })
                }
            }
            VideoTransform::AntiTranspose => Self::from_bits(t).compose_with(self),
            VideoTransform::R90 => Self::from_bits(t).compose_with(self),
            VideoTransform::R270 => Self::from_bits(t).compose_with(self),
        }
    }

    const fn compose_with(self, inner: Self) -> Self {
        // Apply `inner` first, then `self`, using D4 dihedral composition on (swap, vflip, hflip).
        let a = self.to_bits();
        let b = inner.to_bits();
        let a_swap = (a & 4) != 0;
        let b_vh = b & 3;
        let mapped_b = if a_swap {
            ((b_vh & 1) << 1) | ((b_vh >> 1) & 1)
        } else {
            b_vh
        };
        Self::from_bits(((a & 4) ^ (b & 4)) | ((a & 3) ^ mapped_b))
    }
}

/// Picture transform (`video_transform_t` in `include/vlc_es.h`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

/// Video YCbCr color space (`video_color_space_t` in `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Minimal `video_format_t` subset used by `interop_cvpx`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub space: VideoColorSpace,
    pub orientation: VideoOrientation,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            i_chroma: VlcFourcc::default(),
            space: VideoColorSpace::Undef,
            orientation: VideoOrientation::TopLeft,
        }
    }
}

impl VideoFormat {
    pub fn new(i_chroma: VlcFourcc, space: VideoColorSpace) -> Self {
        Self {
            i_chroma,
            space,
            orientation: VideoOrientation::TopLeft,
        }
    }

    /// Mirrors `video_format_TransformBy`.
    pub fn transform_by(&mut self, transform: VideoTransform) {
        self.orientation = self.orientation.transformed_by(transform);
    }
}

/// OpenGL texture plane configuration (`struct vlc_gl_tex_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlTexCfg {
    pub w: VlcRational,
    pub h: VlcRational,
    pub internal: i32,
    pub format: u32,
    pub type_: u32,
}

/// OpenGL version and extension capability summary (`vlc_gl_extension_vt`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcGlExtensionInfo {
    pub api_type: VlcGlApiType,
    pub version_major: u32,
    pub extensions: Vec<String>,
}

impl VlcGlExtensionInfo {
    pub fn new(api_type: VlcGlApiType, version_major: u32, extensions: Vec<String>) -> Self {
        Self {
            api_type,
            version_major,
            extensions,
        }
    }

    /// Mirrors `vlc_gl_HasExtension`.
    pub fn has_extension(&self, name: &str) -> bool {
        self.extensions.iter().any(|ext| ext == name)
    }

    /// Mirrors the `has_texture_rg` calculation in `Open()`:
    /// native since OpenGL 3.0 / OpenGL ES 3.0, or via `GL_ARB_texture_rg` / `GL_EXT_texture_rg`.
    pub fn has_texture_rg(&self) -> bool {
        self.version_major >= 3
            || (self.api_type == VlcGlApiType::OpenGl
                && self.has_extension("GL_ARB_texture_rg"))
            || (self.api_type == VlcGlApiType::OpenGlEs2
                && self.has_extension("GL_EXT_texture_rg"))
    }
}

/// Target Apple platform flavor (`TARGET_OS_IPHONE` vs macOS).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CvpxPlatform {
    /// iOS / tvOS (`TARGET_OS_IPHONE`): uses `EAGLContext`, `CVOpenGLESTextureCache`,
    /// `GL_TEXTURE_2D`, and `GL_UNSIGNED_BYTE` for BGRA.
    Ios,
    /// macOS (`!TARGET_OS_IPHONE`): uses `CGLContextObj`, `IOSurface`,
    /// `GL_TEXTURE_RECTANGLE`, and `GL_UNSIGNED_INT_8_8_8_8_REV` for BGRA.
    MacOs,
}

/// Plane dimensions of an `IOSurface` / `CVPixelBuffer`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CvpxPlane {
    pub width: i32,
    pub height: i32,
}

/// CoreVideo pixel buffer metadata (`CVPixelBufferRef` / `IOSurfaceRef`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CvpxPixelBuffer {
    pub buffer_id: u64,
    pub iosurface_id: Option<u64>,
    pub planes: Vec<CvpxPlane>,
}

/// Picture wrapper holding format and CoreVideo pixel buffer (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CvpxPicture {
    pub format: VideoFormat,
    pub pixel_buffer: CvpxPixelBuffer,
}

/// CoreVideo / CGL / OpenGL error wrapper.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CvpxGlError {
    NoCurrentContext,
    CoreVideoReturn(i32),
    CglError(u32, String),
    InvalidPlaneDimensions {
        plane: usize,
        surface_w: i32,
        surface_h: i32,
        tex_w: i32,
        tex_h: i32,
    },
    UnsupportedFormat,
}

impl fmt::Display for CvpxGlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCurrentContext => write!(f, "no active EAGL/CGL OpenGL context"),
            Self::CoreVideoReturn(code) => write!(f, "CoreVideo error: {code}"),
            Self::CglError(code, msg) => write!(f, "CGL error {code}: {msg}"),
            Self::InvalidPlaneDimensions {
                plane,
                surface_w,
                surface_h,
                tex_w,
                tex_h,
            } => write!(
                f,
                "plane {plane} IOSurface ({surface_w}x{surface_h}) smaller than texture ({tex_w}x{tex_h})"
            ),
            Self::UnsupportedFormat => write!(f, "unsupported CVPX chroma or texture format"),
        }
    }
}

impl From<CvpxGlError> for VlcError {
    fn from(err: CvpxGlError) -> Self {
        match err {
            CvpxGlError::UnsupportedFormat => Self::Unsupported(err.to_string()),
            other => Self::Generic(other.to_string()),
        }
    }
}

/// Abstraction over OpenGL, EAGL/CVOpenGLESTextureCache (iOS), and CGL/IOSurface (macOS) calls.
pub trait CvpxGlBackend {
    /// Returns extension/version info (`vlc_gl_LoadExtensionFunctions`).
    fn extension_info(&self) -> VlcGlExtensionInfo;

    /// Queries the bit size of a texture format (`vlc_gl_interop_GetTexFormatSize`).
    fn get_tex_format_size(&self, target: u32, format: u32, internal: i32, type_: u32) -> i32;

    /// `glActiveTexture(texture)`
    fn active_texture(&mut self, texture: u32);

    /// `glBindTexture(target, texture)`
    fn bind_texture(&mut self, target: u32, texture: u32);

    /// `glTexParameteri(target, pname, param)`
    fn tex_parameteri(&mut self, target: u32, pname: u32, param: i32);

    /// iOS: returns current `CVEAGLContext` handle if active.
    fn current_eagl_context(&self) -> Option<u64>;

    /// iOS: `CVOpenGLESTextureCacheCreate(..., eagl_ctx, ..., &cache)`.
    fn create_texture_cache(&mut self, eagl_ctx: u64) -> Result<u64, CvpxGlError>;

    /// iOS: `CVOpenGLESTextureCacheFlush(cache, 0)`.
    fn flush_texture_cache(&mut self, cache_id: u64);

    /// iOS: `CVOpenGLESTextureCacheCreateTextureFromImage(...)` returning `(cvtex_id, gl_tex_name)`.
    #[allow(clippy::too_many_arguments)]
    fn create_texture_from_image(
        &mut self,
        cache_id: u64,
        pixel_buffer: &CvpxPixelBuffer,
        target: u32,
        internal: i32,
        width: i32,
        height: i32,
        format: u32,
        type_: u32,
        plane_index: usize,
    ) -> Result<(u64, u32), CvpxGlError>;

    /// iOS: `CFRelease(cvtex)`.
    fn release_cv_texture(&mut self, cvtex_id: u64);

    /// iOS: `CFRelease(cache)`.
    fn release_texture_cache(&mut self, cache_id: u64);

    /// macOS: returns current `CGLContextObj` handle if active.
    fn current_cgl_context(&self) -> Option<u64>;

    /// macOS: `CGLTexImageIOSurface2D(...)`.
    #[allow(clippy::too_many_arguments)]
    fn cgl_tex_image_iosurface_2d(
        &mut self,
        gl_ctx: u64,
        target: u32,
        internal: i32,
        width: i32,
        height: i32,
        format: u32,
        type_: u32,
        iosurface_id: u64,
        plane_index: usize,
    ) -> Result<(), CvpxGlError>;
}

/// Platform-specific private state inside `struct priv`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CvpxBackendState {
    Ios {
        cache_id: u64,
        last_cvtexs: [Option<u64>; PICTURE_PLANE_MAX],
    },
    MacOs {
        gl_ctx: u64,
    },
}

/// Private state for `interop_cvpx` (`struct priv`).
#[derive(Debug, Clone)]
pub struct CvpxPriv {
    pub backend: CvpxBackendState,
    pub last_pic: Option<Arc<CvpxPicture>>,
}

/// OpenGL CVPX interop instance (`struct vlc_gl_interop`).
#[derive(Debug, Clone)]
pub struct VlcGlInterop {
    pub platform: CvpxPlatform,
    pub tex_target: u32,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub handle_texs_gen: bool,
    pub texs: [VlcGlTexCfg; PICTURE_PLANE_MAX],
    pub tex_count: usize,
    pub priv_data: Option<CvpxPriv>,
}

impl VlcGlInterop {
    /// Creates an uninitialized `VlcGlInterop` for a given input format and platform.
    pub fn new(platform: CvpxPlatform, fmt_in: VideoFormat) -> Self {
        Self {
            platform,
            tex_target: 0,
            fmt_out: fmt_in.clone(),
            fmt_in,
            handle_texs_gen: false,
            texs: [VlcGlTexCfg::default(); PICTURE_PLANE_MAX],
            tex_count: 0,
            priv_data: None,
        }
    }
}

/// Returns `true` if `chroma` is one of the CVPX chromas supported by `interop_cvpx`.
pub const fn is_supported_cvpx_chroma(chroma: VlcFourcc) -> bool {
    matches!(
        chroma,
        VLC_CODEC_CVPX_UYVY
            | VLC_CODEC_CVPX_NV12
            | VLC_CODEC_CVPX_I420
            | VLC_CODEC_CVPX_BGRA
            | VLC_CODEC_CVPX_P010
    )
}

/// Opens and configures the Apple OpenGL CVPX interop converter (`Open()`).
pub fn open_cvpx_interop(
    interop: &mut VlcGlInterop,
    backend: &mut dyn CvpxGlBackend,
) -> VlcResult<()> {
    if !is_supported_cvpx_chroma(interop.fmt_in.i_chroma) {
        return Err(VlcError::Unsupported(format!(
            "unsupported CVPX input chroma: {}",
            interop.fmt_in.i_chroma
        )));
    }

    // The pictures are uploaded upside-down.
    interop.fmt_out.transform_by(VideoTransform::VFlip);

    let (tex_target, mut backend_state) = match interop.platform {
        CvpxPlatform::Ios => {
            let eagl_ctx = backend.current_eagl_context().ok_or_else(|| {
                VlcError::Generic(
                    "OpenGL provider is not using CAEAGL, cannot use interop_cvpx".to_string(),
                )
            })?;
            let cache_id = backend.create_texture_cache(eagl_ctx)?;
            (
                GL_TEXTURE_2D,
                CvpxBackendState::Ios {
                    cache_id,
                    last_cvtexs: [None; PICTURE_PLANE_MAX],
                },
            )
        }
        CvpxPlatform::MacOs => {
            let gl_ctx = backend.current_cgl_context().ok_or_else(|| {
                VlcError::Generic(
                    "OpenGL provider is not using CGL, cannot use interop_cvpx".to_string(),
                )
            })?;
            (GL_TEXTURE_RECTANGLE, CvpxBackendState::MacOs { gl_ctx })
        }
    };

    let ext_info = backend.extension_info();
    let has_texture_rg = ext_info.has_texture_rg();

    interop.tex_target = tex_target;

    let setup_result: VlcResult<()> = (|| {
        match interop.fmt_in.i_chroma {
            VLC_CODEC_CVPX_UYVY => {
                // Generate a VLC_CODEC_VYUY shader in order to use the "gbr"
                // swizzling: Y, Cb, Cr within GL_RGB_422_APPLE map to green,
                // blue, and red respectively.
                interop.fmt_out.i_chroma = VLC_CODEC_VYUY;
                interop.fmt_out.space = interop.fmt_in.space;

                interop.tex_count = 1;
                interop.texs[0] = VlcGlTexCfg {
                    w: VlcRational::new(1, 1),
                    h: VlcRational::new(1, 1),
                    internal: GL_RGB as i32,
                    format: GL_RGB_422_APPLE,
                    type_: GL_UNSIGNED_SHORT_8_8_APPLE,
                };
            }
            VLC_CODEC_CVPX_NV12 => {
                interop.fmt_out.i_chroma = VLC_CODEC_NV12;
                interop.fmt_out.space = interop.fmt_in.space;

                let y_fmt = if has_texture_rg { GL_RED } else { GL_LUMINANCE };
                let uv_fmt = if has_texture_rg {
                    GL_RG
                } else {
                    GL_LUMINANCE_ALPHA
                };

                interop.tex_count = 2;
                interop.texs[0] = VlcGlTexCfg {
                    w: VlcRational::new(1, 1),
                    h: VlcRational::new(1, 1),
                    internal: y_fmt as i32,
                    format: y_fmt,
                    type_: GL_UNSIGNED_BYTE,
                };
                interop.texs[1] = VlcGlTexCfg {
                    w: VlcRational::new(1, 2),
                    h: VlcRational::new(1, 2),
                    internal: uv_fmt as i32,
                    format: uv_fmt,
                    type_: GL_UNSIGNED_BYTE,
                };
            }
            VLC_CODEC_CVPX_P010 => {
                if !has_texture_rg
                    || backend.get_tex_format_size(
                        tex_target,
                        GL_RG,
                        GL_RG16 as i32,
                        GL_UNSIGNED_SHORT,
                    ) != 16
                {
                    return Err(VlcError::Unsupported(
                        "CVPX P010 requires 16-bit RG texture support".to_string(),
                    ));
                }

                interop.fmt_out.i_chroma = VLC_CODEC_P010;
                interop.fmt_out.space = interop.fmt_in.space;

                interop.tex_count = 2;
                interop.texs[0] = VlcGlTexCfg {
                    w: VlcRational::new(1, 1),
                    h: VlcRational::new(1, 1),
                    internal: GL_R16 as i32,
                    format: GL_RED,
                    type_: GL_UNSIGNED_SHORT,
                };
                interop.texs[1] = VlcGlTexCfg {
                    w: VlcRational::new(1, 2),
                    h: VlcRational::new(1, 2),
                    internal: GL_RG16 as i32,
                    format: GL_RG,
                    type_: GL_UNSIGNED_SHORT,
                };
            }
            VLC_CODEC_CVPX_I420 => {
                interop.fmt_out.i_chroma = VLC_CODEC_I420;
                interop.fmt_out.space = interop.fmt_in.space;

                let plane_fmt = if has_texture_rg { GL_RED } else { GL_LUMINANCE };
                let uv_cfg = VlcGlTexCfg {
                    w: VlcRational::new(1, 2),
                    h: VlcRational::new(1, 2),
                    internal: plane_fmt as i32,
                    format: plane_fmt,
                    type_: GL_UNSIGNED_BYTE,
                };

                interop.tex_count = 3;
                interop.texs[0] = VlcGlTexCfg {
                    w: VlcRational::new(1, 1),
                    h: VlcRational::new(1, 1),
                    internal: plane_fmt as i32,
                    format: plane_fmt,
                    type_: GL_UNSIGNED_BYTE,
                };
                interop.texs[1] = uv_cfg;
                interop.texs[2] = uv_cfg;
            }
            VLC_CODEC_CVPX_BGRA => {
                interop.fmt_out.i_chroma = VLC_CODEC_BGRA;
                interop.fmt_out.space = VideoColorSpace::Undef;

                let bgra_type = match interop.platform {
                    CvpxPlatform::Ios => GL_UNSIGNED_BYTE,
                    CvpxPlatform::MacOs => GL_UNSIGNED_INT_8_8_8_8_REV,
                };

                interop.tex_count = 1;
                interop.texs[0] = VlcGlTexCfg {
                    w: VlcRational::new(1, 1),
                    h: VlcRational::new(1, 1),
                    internal: GL_RGBA as i32,
                    format: GL_BGRA,
                    type_: bgra_type,
                };
            }
            _ => {
                return Err(VlcError::Unsupported(format!(
                    "unreachable CVPX chroma: {}",
                    interop.fmt_in.i_chroma
                )));
            }
        }
        Ok(())
    })();

    if let Err(err) = setup_result {
        if let CvpxBackendState::Ios { cache_id, .. } = backend_state {
            backend.release_texture_cache(cache_id);
        }
        return Err(err);
    }

    if let CvpxBackendState::Ios {
        ref mut last_cvtexs,
        ..
    } = backend_state
    {
        interop.handle_texs_gen = true;
        for slot in last_cvtexs.iter_mut().take(interop.tex_count) {
            *slot = None;
        }
    }

    interop.priv_data = Some(CvpxPriv {
        backend: backend_state,
        last_pic: None,
    });

    Ok(())
}

/// Uploads/binds a CVPX picture into OpenGL textures (`tc_cvpx_update`).
pub fn tc_cvpx_update(
    interop: &mut VlcGlInterop,
    textures: &mut [u32],
    tex_width: &[i32],
    tex_height: &[i32],
    pic: Arc<CvpxPicture>,
    plane_offset: Option<&[usize]>,
    backend: &mut dyn CvpxGlBackend,
) -> VlcResult<()> {
    let _ = plane_offset;

    if interop.tex_count > PICTURE_PLANE_MAX {
        return Err(VlcError::InvalidArg(format!(
            "tex_count {} exceeds PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})",
            interop.tex_count
        )));
    }
    if textures.len() < interop.tex_count
        || tex_width.len() < interop.tex_count
        || tex_height.len() < interop.tex_count
    {
        return Err(VlcError::InvalidArg(
            "texture slice lengths smaller than interop.tex_count".to_string(),
        ));
    }

    let priv_data = interop
        .priv_data
        .as_mut()
        .ok_or(VlcError::NoObj)?;

    match &mut priv_data.backend {
        CvpxBackendState::Ios {
            cache_id,
            last_cvtexs,
        } => {
            // Sanity check: don't change format behind interop's back.
            if pic.format.i_chroma != interop.fmt_in.i_chroma {
                return Err(VlcError::InvalidArg(format!(
                    "picture chroma {} does not match interop input chroma {}",
                    pic.format.i_chroma, interop.fmt_in.i_chroma
                )));
            }

            for slot in last_cvtexs.iter_mut().take(interop.tex_count) {
                if let Some(cvtex) = slot.take() {
                    backend.release_cv_texture(cvtex);
                }
            }

            priv_data.last_pic = Some(Arc::clone(&pic));
            backend.flush_texture_cache(*cache_id);

            for i in 0..interop.tex_count {
                let tex_cfg = &interop.texs[i];
                let (cvtex, gl_tex) = backend.create_texture_from_image(
                    *cache_id,
                    &pic.pixel_buffer,
                    interop.tex_target,
                    tex_cfg.internal,
                    tex_width[i],
                    tex_height[i],
                    tex_cfg.format,
                    tex_cfg.type_,
                    i,
                )?;

                textures[i] = gl_tex;
                backend.bind_texture(interop.tex_target, textures[i]);
                backend.tex_parameteri(interop.tex_target, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
                backend.tex_parameteri(interop.tex_target, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
                backend.tex_parameteri(interop.tex_target, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
                backend.tex_parameteri(interop.tex_target, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
                backend.bind_texture(interop.tex_target, 0);
                last_cvtexs[i] = Some(cvtex);
            }

            Ok(())
        }
        CvpxBackendState::MacOs { gl_ctx } => {
            let iosurface_id = pic.pixel_buffer.iosurface_id.ok_or_else(|| {
                VlcError::Generic("CVPixelBuffer has no backing IOSurface".to_string())
            })?;

            for i in 0..interop.tex_count {
                let plane = pic.pixel_buffer.planes.get(i).ok_or_else(|| {
                    VlcError::InvalidArg(format!("missing IOSurface plane {i}"))
                })?;

                if tex_width[i] < 0
                    || tex_height[i] < 0
                    || plane.width < tex_width[i]
                    || plane.height < tex_height[i]
                {
                    return Err(CvpxGlError::InvalidPlaneDimensions {
                        plane: i,
                        surface_w: plane.width,
                        surface_h: plane.height,
                        tex_w: tex_width[i],
                        tex_h: tex_height[i],
                    }
                    .into());
                }
            }

            for i in 0..interop.tex_count {
                backend.active_texture(GL_TEXTURE0 + i as u32);
                backend.bind_texture(interop.tex_target, textures[i]);

                let tex_cfg = &interop.texs[i];
                backend.cgl_tex_image_iosurface_2d(
                    *gl_ctx,
                    interop.tex_target,
                    tex_cfg.internal,
                    tex_width[i],
                    tex_height[i],
                    tex_cfg.format,
                    tex_cfg.type_,
                    iosurface_id,
                    i,
                )?;
            }

            priv_data.last_pic = Some(pic);
            Ok(())
        }
    }
}

/// Closes the CVPX interop converter and releases retained CoreVideo/picture state (`Close()`).
pub fn close_cvpx_interop(interop: &mut VlcGlInterop, backend: &mut dyn CvpxGlBackend) {
    if let Some(mut priv_data) = interop.priv_data.take() {
        if let CvpxBackendState::Ios {
            cache_id,
            ref mut last_cvtexs,
        } = priv_data.backend
        {
            for slot in last_cvtexs.iter_mut().take(interop.tex_count) {
                if let Some(cvtex) = slot.take() {
                    backend.release_cv_texture(cvtex);
                }
            }
            backend.release_texture_cache(cache_id);
        }
        priv_data.last_pic = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockGlBackend {
        api_type: VlcGlApiType,
        version_major: u32,
        extensions: Vec<String>,
        tex_format_size: i32,
        eagl_ctx: Option<u64>,
        cgl_ctx: Option<u64>,
        next_cache_id: u64,
        next_cvtex_id: u64,
        next_gl_tex: u32,
        fail_cgl_upload: bool,
        active_caches: Vec<u64>,
        active_cvtexs: Vec<u64>,
        flushed_caches: Vec<u64>,
        gl_calls: Vec<String>,
    }

    impl MockGlBackend {
        fn new_macos(version_major: u32) -> Self {
            Self {
                api_type: VlcGlApiType::OpenGl,
                version_major,
                tex_format_size: 16,
                cgl_ctx: Some(0xC610),
                next_cache_id: 1,
                next_cvtex_id: 100,
                next_gl_tex: 500,
                ..Self::default()
            }
        }

        fn new_ios(version_major: u32) -> Self {
            Self {
                api_type: VlcGlApiType::OpenGlEs2,
                version_major,
                tex_format_size: 16,
                eagl_ctx: Some(0xEA61),
                next_cache_id: 1,
                next_cvtex_id: 100,
                next_gl_tex: 500,
                ..Self::default()
            }
        }
    }

    impl CvpxGlBackend for MockGlBackend {
        fn extension_info(&self) -> VlcGlExtensionInfo {
            VlcGlExtensionInfo::new(self.api_type, self.version_major, self.extensions.clone())
        }

        fn get_tex_format_size(
            &self,
            _target: u32,
            _format: u32,
            _internal: i32,
            _type_: u32,
        ) -> i32 {
            self.tex_format_size
        }

        fn active_texture(&mut self, texture: u32) {
            self.gl_calls.push(format!("ActiveTexture(0x{texture:x})"));
        }

        fn bind_texture(&mut self, target: u32, texture: u32) {
            self.gl_calls
                .push(format!("BindTexture(0x{target:x},{texture})"));
        }

        fn tex_parameteri(&mut self, target: u32, pname: u32, param: i32) {
            self.gl_calls
                .push(format!("TexParameteri(0x{target:x},0x{pname:x},0x{param:x})"));
        }

        fn current_eagl_context(&self) -> Option<u64> {
            self.eagl_ctx
        }

        fn create_texture_cache(&mut self, _eagl_ctx: u64) -> Result<u64, CvpxGlError> {
            let id = self.next_cache_id;
            self.next_cache_id += 1;
            self.active_caches.push(id);
            Ok(id)
        }

        fn flush_texture_cache(&mut self, cache_id: u64) {
            self.flushed_caches.push(cache_id);
        }

        fn create_texture_from_image(
            &mut self,
            _cache_id: u64,
            _pixel_buffer: &CvpxPixelBuffer,
            target: u32,
            internal: i32,
            width: i32,
            height: i32,
            format: u32,
            type_: u32,
            plane_index: usize,
        ) -> Result<(u64, u32), CvpxGlError> {
            let cvtex = self.next_cvtex_id;
            self.next_cvtex_id += 1;
            let gl_tex = self.next_gl_tex;
            self.next_gl_tex += 1;
            self.active_cvtexs.push(cvtex);
            self.gl_calls.push(format!(
                "CVTexCreate(plane={plane_index},target=0x{target:x},int=0x{internal:x},fmt=0x{format:x},type=0x{type_:x},{width}x{height})"
            ));
            Ok((cvtex, gl_tex))
        }

        fn release_cv_texture(&mut self, cvtex_id: u64) {
            self.active_cvtexs.retain(|&id| id != cvtex_id);
        }

        fn release_texture_cache(&mut self, cache_id: u64) {
            self.active_caches.retain(|&id| id != cache_id);
        }

        fn current_cgl_context(&self) -> Option<u64> {
            self.cgl_ctx
        }

        fn cgl_tex_image_iosurface_2d(
            &mut self,
            _gl_ctx: u64,
            target: u32,
            internal: i32,
            width: i32,
            height: i32,
            format: u32,
            type_: u32,
            _iosurface_id: u64,
            plane_index: usize,
        ) -> Result<(), CvpxGlError> {
            if self.fail_cgl_upload {
                return Err(CvpxGlError::CglError(10002, "bad surface".to_string()));
            }
            self.gl_calls.push(format!(
                "CGLTexImageIOSurface2D(plane={plane_index},target=0x{target:x},int=0x{internal:x},fmt=0x{format:x},type=0x{type_:x},{width}x{height})"
            ));
            Ok(())
        }
    }

    #[test]
    fn open_nv12_with_and_without_texture_rg() {
        let mut backend_rg = MockGlBackend::new_macos(3);
        let fmt = VideoFormat::new(VLC_CODEC_CVPX_NV12, VideoColorSpace::Bt709);
        let mut interop_rg = VlcGlInterop::new(CvpxPlatform::MacOs, fmt.clone());
        open_cvpx_interop(&mut interop_rg, &mut backend_rg).unwrap();

        assert_eq!(interop_rg.tex_target, GL_TEXTURE_RECTANGLE);
        assert_eq!(interop_rg.fmt_out.i_chroma, VLC_CODEC_NV12);
        assert_eq!(interop_rg.fmt_out.space, VideoColorSpace::Bt709);
        assert_eq!(interop_rg.fmt_out.orientation, VideoOrientation::BottomLeft);
        assert!(!interop_rg.handle_texs_gen);
        assert_eq!(interop_rg.tex_count, 2);
        assert_eq!(interop_rg.texs[0].format, GL_RED);
        assert_eq!(interop_rg.texs[1].format, GL_RG);
        assert_eq!(interop_rg.texs[1].w, VlcRational::new(1, 2));

        let mut backend_legacy = MockGlBackend::new_ios(2);
        let mut interop_legacy = VlcGlInterop::new(CvpxPlatform::Ios, fmt);
        open_cvpx_interop(&mut interop_legacy, &mut backend_legacy).unwrap();

        assert_eq!(interop_legacy.tex_target, GL_TEXTURE_2D);
        assert!(interop_legacy.handle_texs_gen);
        assert_eq!(interop_legacy.texs[0].format, GL_LUMINANCE);
        assert_eq!(interop_legacy.texs[1].format, GL_LUMINANCE_ALPHA);
        close_cvpx_interop(&mut interop_legacy, &mut backend_legacy);
        assert!(backend_legacy.active_caches.is_empty());
    }

    #[test]
    fn open_p010_and_uyvy_and_bgra_configs() {
        // P010 fails cleanly and releases iOS cache when GL_RG16 is unsupported.
        let mut ios_no_rg = MockGlBackend::new_ios(2);
        let mut p010_fail = VlcGlInterop::new(
            CvpxPlatform::Ios,
            VideoFormat::new(VLC_CODEC_CVPX_P010, VideoColorSpace::Bt2020),
        );
        assert!(open_cvpx_interop(&mut p010_fail, &mut ios_no_rg).is_err());
        assert!(ios_no_rg.active_caches.is_empty());

        // UYVY maps to VYUY with APPLE_rgb_422 swizzle format.
        let mut mac_backend = MockGlBackend::new_macos(3);
        let mut uyvy = VlcGlInterop::new(
            CvpxPlatform::MacOs,
            VideoFormat::new(VLC_CODEC_CVPX_UYVY, VideoColorSpace::Bt601),
        );
        open_cvpx_interop(&mut uyvy, &mut mac_backend).unwrap();
        assert_eq!(uyvy.fmt_out.i_chroma, VLC_CODEC_VYUY);
        assert_eq!(uyvy.tex_count, 1);
        assert_eq!(uyvy.texs[0].format, GL_RGB_422_APPLE);
        assert_eq!(uyvy.texs[0].type_, GL_UNSIGNED_SHORT_8_8_APPLE);

        // BGRA clears color space to Undef and picks platform pixel type.
        let mut bgra_mac = VlcGlInterop::new(
            CvpxPlatform::MacOs,
            VideoFormat::new(VLC_CODEC_CVPX_BGRA, VideoColorSpace::Bt709),
        );
        open_cvpx_interop(&mut bgra_mac, &mut mac_backend).unwrap();
        assert_eq!(bgra_mac.fmt_out.space, VideoColorSpace::Undef);
        assert_eq!(bgra_mac.texs[0].type_, GL_UNSIGNED_INT_8_8_8_8_REV);
    }

    #[test]
    fn ios_update_replaces_cv_textures_and_close_releases_all() {
        let mut backend = MockGlBackend::new_ios(3);
        let mut interop = VlcGlInterop::new(
            CvpxPlatform::Ios,
            VideoFormat::new(VLC_CODEC_CVPX_NV12, VideoColorSpace::Bt709),
        );
        open_cvpx_interop(&mut interop, &mut backend).unwrap();

        let pic1 = Arc::new(CvpxPicture {
            format: VideoFormat::new(VLC_CODEC_CVPX_NV12, VideoColorSpace::Bt709),
            pixel_buffer: CvpxPixelBuffer {
                buffer_id: 1,
                iosurface_id: None,
                planes: vec![
                    CvpxPlane { width: 1920, height: 1080 },
                    CvpxPlane { width: 960, height: 540 },
                ],
            },
        });
        let pic2 = Arc::clone(&pic1);

        let mut texs = [0u32; 2];
        let widths = [1920, 960];
        let heights = [1080, 540];

        tc_cvpx_update(
            &mut interop,
            &mut texs,
            &widths,
            &heights,
            pic1,
            None,
            &mut backend,
        )
        .unwrap();
        assert_eq!(texs, [500, 501]);
        assert_eq!(backend.active_cvtexs, vec![100, 101]);

        tc_cvpx_update(
            &mut interop,
            &mut texs,
            &widths,
            &heights,
            pic2,
            None,
            &mut backend,
        )
        .unwrap();
        assert_eq!(texs, [502, 503]);
        assert_eq!(backend.active_cvtexs, vec![102, 103]);
        assert_eq!(backend.flushed_caches.len(), 2);

        close_cvpx_interop(&mut interop, &mut backend);
        assert!(backend.active_cvtexs.is_empty());
        assert!(backend.active_caches.is_empty());
        assert!(interop.priv_data.is_none());
    }

    #[test]
    fn macos_update_checks_plane_bounds_and_binds_iosurface() {
        let mut backend = MockGlBackend::new_macos(4);
        let mut interop = VlcGlInterop::new(
            CvpxPlatform::MacOs,
            VideoFormat::new(VLC_CODEC_CVPX_I420, VideoColorSpace::Bt709),
        );
        open_cvpx_interop(&mut interop, &mut backend).unwrap();
        assert_eq!(interop.tex_count, 3);

        let bad_pic = Arc::new(CvpxPicture {
            format: VideoFormat::new(VLC_CODEC_CVPX_I420, VideoColorSpace::Bt709),
            pixel_buffer: CvpxPixelBuffer {
                buffer_id: 2,
                iosurface_id: Some(77),
                planes: vec![
                    CvpxPlane { width: 640, height: 480 },
                    CvpxPlane { width: 160, height: 240 },
                    CvpxPlane { width: 320, height: 240 },
                ],
            },
        });
        let mut texs = [11, 12, 13];
        let widths = [640, 320, 320];
        let heights = [480, 240, 240];
        assert!(tc_cvpx_update(
            &mut interop,
            &mut texs,
            &widths,
            &heights,
            bad_pic,
            None,
            &mut backend,
        )
        .is_err());

        let good_pic = Arc::new(CvpxPicture {
            format: VideoFormat::new(VLC_CODEC_CVPX_I420, VideoColorSpace::Bt709),
            pixel_buffer: CvpxPixelBuffer {
                buffer_id: 3,
                iosurface_id: Some(88),
                planes: vec![
                    CvpxPlane { width: 640, height: 480 },
                    CvpxPlane { width: 320, height: 240 },
                    CvpxPlane { width: 320, height: 240 },
                ],
            },
        });
        tc_cvpx_update(
            &mut interop,
            &mut texs,
            &widths,
            &heights,
            good_pic,
            None,
            &mut backend,
        )
        .unwrap();
        assert_eq!(
            backend
                .gl_calls
                .iter()
                .filter(|c| c.starts_with("CGLTexImageIOSurface2D"))
                .count(),
            3
        );
        close_cvpx_interop(&mut interop, &mut backend);
    }
}
