//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/interop_vaapi.c`.
//!
//! Upstream provenance:
//! - File: `modules/video_output/opengl/interop_vaapi.c` (converter_vaapi.c: OpenGL VAAPI opaque converter)
//! - Copyright (C) 2017 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module maps VA-API surfaces exported via DRM PRIME 2 (`VADRMPRIMESurfaceDescriptor`)
//! into OpenGL 2D textures backed by `EGLImageKHR` (`GL_OES_EGL_image` / `EGL_EXT_image_dma_buf_import`).

use crate::prelude::*;
use std::cmp::Ordering;
use std::fmt;

/// Maximum number of planes supported by libva and DRM interop.
pub const INTEROP_MAX_PLANES: usize = 4;

/// Maximum buffer size (including NUL terminator in C) for VAAPI driver blacklist prefixes.
pub const BL_SIZE_MAX: usize = 19;

/// Blacklisted VA-API driver vendor prefixes (case-insensitive, sorted alphabetically for binary search).
pub const BLACKLIST_PREFIX: &[&str] = &["mesa gallium vaapi"];

// -----------------------------------------------------------------------------
// OpenGL / EGL / VAAPI / DRM / VLC FourCC Constants
// -----------------------------------------------------------------------------

pub const GL_TEXTURE_2D: u32 = 0x0DE1;
pub const GL_RED: u32 = 0x1903;
pub const GL_RG: u32 = 0x8227;
pub const GL_RGBA: u32 = 0x1908;
pub const GL_R16: i32 = 0x822A;
pub const GL_RG16: i32 = 0x822C;
pub const GL_RGBA16: i32 = 0x805B;
pub const GL_RGB10_A2: i32 = 0x8059;
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;
pub const GL_UNSIGNED_SHORT: u32 = 0x1403;
pub const GL_UNSIGNED_INT_2_10_10_10_REV: u32 = 0x8368;

pub const EGL_NONE: i32 = 0x3038;
pub const EGL_EXTENSIONS: i32 = 0x3055;
pub const EGL_HEIGHT: i32 = 0x3056;
pub const EGL_WIDTH: i32 = 0x3057;
pub const EGL_LINUX_DMA_BUF_EXT: u32 = 0x3270;
pub const EGL_LINUX_DRM_FOURCC_EXT: i32 = 0x3271;
pub const EGL_DMA_BUF_PLANE0_FD_EXT: i32 = 0x3272;
pub const EGL_DMA_BUF_PLANE0_OFFSET_EXT: i32 = 0x3273;
pub const EGL_DMA_BUF_PLANE0_PITCH_EXT: i32 = 0x3274;
pub const EGL_DMA_BUF_PLANE0_MODIFIER_LO_EXT: i32 = 0x3443;
pub const EGL_DMA_BUF_PLANE0_MODIFIER_HI_EXT: i32 = 0x3444;

pub const VA_STATUS_SUCCESS: i32 = 0x0000_0000;
pub const VA_SURFACE_ATTRIB_MEM_TYPE_DRM_PRIME_2: u32 = 0x4000_0000;
pub const VA_EXPORT_SURFACE_READ_ONLY: u32 = 0x0001;
pub const VA_EXPORT_SURFACE_SEPARATE_LAYERS: u32 = 0x0004;

pub const SUBCAT_VIDEO_VOUT: i32 = 201;

const fn fourcc_u32(b: [u8; 4]) -> u32 {
    u32::from_le_bytes(b)
}

// DRM format FourCCs (`drm_fourcc.h`)
pub const DRM_FORMAT_R8: u32 = fourcc_u32(*b"R8  ");
pub const DRM_FORMAT_GR88: u32 = fourcc_u32(*b"GR88");
pub const DRM_FORMAT_R16: u32 = fourcc_u32(*b"R16 ");
pub const DRM_FORMAT_GR1616: u32 = fourcc_u32(*b"GR32");
pub const DRM_FORMAT_ABGR16161616: u32 = fourcc_u32(*b"AB48");
pub const DRM_FORMAT_XYUV8888: u32 = fourcc_u32(*b"XYUV");
pub const DRM_FORMAT_Y412: u32 = fourcc_u32(*b"Y412");
pub const DRM_FORMAT_Y410: u32 = fourcc_u32(*b"Y410");

// libva FourCCs (`va/va.h`)
pub const VA_FOURCC_NV12: u32 = fourcc_u32(*b"NV12");
pub const VA_FOURCC_P010: u32 = fourcc_u32(*b"P010");
pub const VA_FOURCC_P012: u32 = fourcc_u32(*b"P012");
pub const VA_FOURCC_Y210: u32 = fourcc_u32(*b"Y210");
pub const VA_FOURCC_Y212: u32 = fourcc_u32(*b"Y212");
pub const VA_FOURCC_XYUV: u32 = fourcc_u32(*b"XYUV");
pub const VA_FOURCC_Y410: u32 = fourcc_u32(*b"Y410");
pub const VA_FOURCC_Y412: u32 = fourcc_u32(*b"Y412");

// VLC codec FourCCs (`include/vlc_fourcc.h`)
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P012: VlcFourcc = VlcFourcc::from_bytes(*b"P012");
pub const VLC_CODEC_Y210: VlcFourcc = VlcFourcc::from_bytes(*b"Y210");
pub const VLC_CODEC_Y212: VlcFourcc = VlcFourcc::from_bytes(*b"Y212");
pub const VLC_CODEC_Y410: VlcFourcc = VlcFourcc::from_bytes(*b"Y410");
pub const VLC_CODEC_Y412: VlcFourcc = VlcFourcc::from_bytes(*b"Y412");
pub const VLC_CODEC_VUYX: VlcFourcc = VlcFourcc::from_bytes(*b"VUYX");

pub const VLC_CODEC_VAAPI_420: VlcFourcc = VlcFourcc::from_bytes(*b"VAOP");
pub const VLC_CODEC_VAAPI_420_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO0");
pub const VLC_CODEC_VAAPI_420_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO2");
pub const VLC_CODEC_VAAPI_422_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA20");
pub const VLC_CODEC_VAAPI_422_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA22");
pub const VLC_CODEC_VAAPI_444: VlcFourcc = VlcFourcc::from_bytes(*b"VA4P");
pub const VLC_CODEC_VAAPI_444_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA40");
pub const VLC_CODEC_VAAPI_444_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA42");

// -----------------------------------------------------------------------------
// DRM -> OpenGL Texture Mapping Table
// -----------------------------------------------------------------------------

/// Maps a DRM pixel format to the OpenGL internal format, format, and type
/// required to allocate textures (`plane_tex_cfgs[]` in `interop_vaapi.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaneTexCfg {
    pub drm_fourcc: u32,
    pub internal: i32,
    pub format: u32,
    pub tex_type: u32,
}

pub const PLANE_TEX_CFGS: [PlaneTexCfg; 8] = [
    PlaneTexCfg {
        drm_fourcc: DRM_FORMAT_R8,
        internal: GL_RED as i32,
        format: GL_RED,
        tex_type: GL_UNSIGNED_BYTE,
    },
    PlaneTexCfg {
        drm_fourcc: DRM_FORMAT_GR88,
        internal: GL_RG as i32,
        format: GL_RG,
        tex_type: GL_UNSIGNED_BYTE,
    },
    PlaneTexCfg {
        drm_fourcc: DRM_FORMAT_R16,
        internal: GL_R16,
        format: GL_RED,
        tex_type: GL_UNSIGNED_SHORT,
    },
    PlaneTexCfg {
        drm_fourcc: DRM_FORMAT_GR1616,
        internal: GL_RG16,
        format: GL_RG,
        tex_type: GL_UNSIGNED_SHORT,
    },
    PlaneTexCfg {
        drm_fourcc: DRM_FORMAT_ABGR16161616,
        internal: GL_RGBA16,
        format: GL_RGBA,
        tex_type: GL_UNSIGNED_SHORT,
    },
    PlaneTexCfg {
        drm_fourcc: DRM_FORMAT_XYUV8888,
        internal: GL_RGBA as i32,
        format: GL_RGBA,
        tex_type: GL_UNSIGNED_BYTE,
    },
    PlaneTexCfg {
        drm_fourcc: DRM_FORMAT_Y412,
        internal: GL_RGBA16,
        format: GL_RGBA,
        tex_type: GL_UNSIGNED_SHORT,
    },
    PlaneTexCfg {
        drm_fourcc: DRM_FORMAT_Y410,
        internal: GL_RGB10_A2,
        format: GL_RGBA,
        tex_type: GL_UNSIGNED_INT_2_10_10_10_REV,
    },
];

/// Looks up the OpenGL texture allocation parameters for a given DRM FourCC.
pub fn lookup_plane_tex_cfg(drm_fourcc: u32) -> Option<PlaneTexCfg> {
    PLANE_TEX_CFGS
        .iter()
        .copied()
        .find(|cfg| cfg.drm_fourcc == drm_fourcc)
}

// -----------------------------------------------------------------------------
// Plane / Frame / Video Format Types
// -----------------------------------------------------------------------------

/// Per-plane DRM format and subsampling ratios (`struct plane_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PlaneFormat {
    pub drm_fourcc: u32,
    pub width: VlcRational,
    pub height: VlcRational,
}

impl PlaneFormat {
    pub const fn new(drm_fourcc: u32, width: VlcRational, height: VlcRational) -> Self {
        Self {
            drm_fourcc,
            width,
            height,
        }
    }
}

/// Output chroma and plane layout (`struct frame_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FrameFormat {
    pub chroma: VlcFourcc,
    pub plane_count: usize,
    pub planes: [PlaneFormat; INTEROP_MAX_PLANES],
}

/// OpenGL texture sampling configuration (`struct vlc_gl_tex_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlTexCfg {
    pub w: VlcRational,
    pub h: VlcRational,
    pub internal: i32,
    pub format: u32,
    pub tex_type: u32,
}

/// Video orientation / transform (`video_orientation_t` / `video_transform_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    HFlip,
    VFlip,
    Rotated180,
    Rotated90,
    Rotated270,
    Transpose,
    AntiTranspose,
}

/// Video transform operation (`video_transform_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoTransform {
    Identity,
    HFlip,
    VFlip,
    R180,
    R90,
    R270,
    Transpose,
    AntiTranspose,
}

impl VideoOrientation {
    /// Applies `transform` (`video_format_TransformBy`), matching VLC's orientation group.
    pub const fn transform_by(self, transform: VideoTransform) -> Self {
        match (self, transform) {
            (o, VideoTransform::Identity) => o,
            (Self::Normal, VideoTransform::VFlip) => Self::VFlip,
            (Self::VFlip, VideoTransform::VFlip) => Self::Normal,
            (Self::HFlip, VideoTransform::VFlip) => Self::Rotated180,
            (Self::Rotated180, VideoTransform::VFlip) => Self::HFlip,
            (Self::Rotated90, VideoTransform::VFlip) => Self::AntiTranspose,
            (Self::AntiTranspose, VideoTransform::VFlip) => Self::Rotated90,
            (Self::Rotated270, VideoTransform::VFlip) => Self::Transpose,
            (Self::Transpose, VideoTransform::VFlip) => Self::Rotated270,

            (Self::Normal, VideoTransform::HFlip) => Self::HFlip,
            (Self::HFlip, VideoTransform::HFlip) => Self::Normal,
            (Self::VFlip, VideoTransform::HFlip) => Self::Rotated180,
            (Self::Rotated180, VideoTransform::HFlip) => Self::VFlip,
            (Self::Rotated90, VideoTransform::HFlip) => Self::Transpose,
            (Self::Transpose, VideoTransform::HFlip) => Self::Rotated90,
            (Self::Rotated270, VideoTransform::HFlip) => Self::AntiTranspose,
            (Self::AntiTranspose, VideoTransform::HFlip) => Self::Rotated270,

            (Self::Normal, VideoTransform::R180) => Self::Rotated180,
            (Self::Rotated180, VideoTransform::R180) => Self::Normal,
            (Self::HFlip, VideoTransform::R180) => Self::VFlip,
            (Self::VFlip, VideoTransform::R180) => Self::HFlip,
            (Self::Rotated90, VideoTransform::R180) => Self::Rotated270,
            (Self::Rotated270, VideoTransform::R180) => Self::Rotated90,
            (Self::Transpose, VideoTransform::R180) => Self::AntiTranspose,
            (Self::AntiTranspose, VideoTransform::R180) => Self::Transpose,

            (Self::Normal, VideoTransform::R90) => Self::Rotated90,
            (Self::Rotated90, VideoTransform::R90) => Self::Rotated180,
            (Self::Rotated180, VideoTransform::R90) => Self::Rotated270,
            (Self::Rotated270, VideoTransform::R90) => Self::Normal,
            (Self::HFlip, VideoTransform::R90) => Self::AntiTranspose,
            (Self::AntiTranspose, VideoTransform::R90) => Self::VFlip,
            (Self::VFlip, VideoTransform::R90) => Self::Transpose,
            (Self::Transpose, VideoTransform::R90) => Self::HFlip,

            (Self::Normal, VideoTransform::R270) => Self::Rotated270,
            (Self::Rotated270, VideoTransform::R270) => Self::Rotated180,
            (Self::Rotated180, VideoTransform::R270) => Self::Rotated90,
            (Self::Rotated90, VideoTransform::R270) => Self::Normal,
            (Self::HFlip, VideoTransform::R270) => Self::Transpose,
            (Self::Transpose, VideoTransform::R270) => Self::VFlip,
            (Self::VFlip, VideoTransform::R270) => Self::AntiTranspose,
            (Self::AntiTranspose, VideoTransform::R270) => Self::HFlip,

            (Self::Normal, VideoTransform::Transpose) => Self::Transpose,
            (Self::Transpose, VideoTransform::Transpose) => Self::Normal,
            (Self::HFlip, VideoTransform::Transpose) => Self::Rotated90,
            (Self::Rotated90, VideoTransform::Transpose) => Self::HFlip,
            (Self::VFlip, VideoTransform::Transpose) => Self::Rotated270,
            (Self::Rotated270, VideoTransform::Transpose) => Self::VFlip,
            (Self::Rotated180, VideoTransform::Transpose) => Self::AntiTranspose,
            (Self::AntiTranspose, VideoTransform::Transpose) => Self::Rotated180,

            (Self::Normal, VideoTransform::AntiTranspose) => Self::AntiTranspose,
            (Self::AntiTranspose, VideoTransform::AntiTranspose) => Self::Normal,
            (Self::HFlip, VideoTransform::AntiTranspose) => Self::Rotated270,
            (Self::Rotated270, VideoTransform::AntiTranspose) => Self::HFlip,
            (Self::VFlip, VideoTransform::AntiTranspose) => Self::Rotated90,
            (Self::Rotated90, VideoTransform::AntiTranspose) => Self::VFlip,
            (Self::Rotated180, VideoTransform::AntiTranspose) => Self::Transpose,
            (Self::Transpose, VideoTransform::AntiTranspose) => Self::Rotated180,
        }
    }
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Simplified video format (`video_format_t`) for interop input/output negotiation.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub orientation: VideoOrientation,
    pub space: VideoColorSpace,
}

impl VideoFormat {
    pub fn transform_by(&mut self, transform: VideoTransform) {
        self.orientation = self.orientation.transform_by(transform);
    }
}

// -----------------------------------------------------------------------------
// VA-API / DRM PRIME / EGL Handle & Descriptor Types
// -----------------------------------------------------------------------------

pub type VaSurfaceId = u32;
pub type VaDisplayHandle = u64;
pub type EglDisplayHandle = u64;
pub type EglImageKhr = u64;

/// Decoder device type (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDecoderDeviceType {
    None,
    Vaapi,
    Vdpau,
    Dxva2,
    D3d11va,
    Other(u32),
}

/// Decoder device handle (`vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDecoderDevice {
    pub device_type: VlcDecoderDeviceType,
    pub va_display: Option<VaDisplayHandle>,
}

/// Video context (`vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVideoContext {
    pub device: VlcDecoderDevice,
}

/// DRM PRIME object entry inside `VADRMPRIMESurfaceDescriptor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VaDrmPrimeObject {
    pub fd: i32,
    pub size: u32,
    pub drm_format_modifier: u64,
}

/// DRM PRIME layer entry inside `VADRMPRIMESurfaceDescriptor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VaDrmPrimeLayer {
    pub drm_format: u32,
    pub num_planes: u32,
    pub object_index: [u32; INTEROP_MAX_PLANES],
    pub offset: [u32; INTEROP_MAX_PLANES],
    pub pitch: [u32; INTEROP_MAX_PLANES],
}

/// Exported DRM PRIME 2 surface descriptor (`VADRMPRIMESurfaceDescriptor`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VaDrmPrimeSurfaceDescriptor {
    pub fourcc: u32,
    pub width: u32,
    pub height: u32,
    pub num_objects: u32,
    pub objects: [VaDrmPrimeObject; INTEROP_MAX_PLANES],
    pub num_layers: u32,
    pub layers: [VaDrmPrimeLayer; INTEROP_MAX_PLANES],
}

/// Picture handle representing a VAAPI-backed `picture_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VaPicture {
    pub pic_id: u64,
    pub surface_id: VaSurfaceId,
}

/// Opaque VAAPI picture pool token returned by `vlc_vaapi_PoolNew`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VaPicturePool {
    pub pool_id: u64,
    pub surface_ids: Vec<VaSurfaceId>,
}

/// VLC module metadata matching `vlc_module_begin () ... vlc_module_end ()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcModuleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub subcategory: i32,
    pub shortcut: &'static str,
}

pub const MODULE_DESCRIPTOR: VlcModuleDescriptor = VlcModuleDescriptor {
    description: "VA-API OpenGL surface converter",
    capability: "glinterop",
    score: 1,
    subcategory: SUBCAT_VIDEO_VOUT,
    shortcut: "vaapi",
};

// -----------------------------------------------------------------------------
// Backend Trait (Safe Abstraction over EGL / GL / libva / fd)
// -----------------------------------------------------------------------------

/// Safe backend trait encapsulating EGL, OpenGL, libva, and OS fd operations
/// used by `interop_vaapi.c`.
pub trait VaapiEglBackend {
    /// Checks whether a GL extension (e.g. `"GL_OES_EGL_image"`) is supported.
    fn gl_has_extension(&self, ext: &str) -> bool;

    /// Returns the bit depth / format size (`vlc_gl_interop_GetTexFormatSize`) for a texture cfg.
    fn gl_get_tex_format_size(&self, target: u32, format: u32, internal: i32, tex_type: u32) -> i32;

    /// Returns the current EGL display (`eglGetCurrentDisplay`), or `None` for `EGL_NO_DISPLAY`.
    fn egl_get_current_display(&self) -> Option<EglDisplayHandle>;

    /// Queries an EGL string (`eglQueryString`, e.g. `EGL_EXTENSIONS`).
    fn egl_query_string(&self, display: EglDisplayHandle, name: i32) -> Option<String>;

    /// Returns `true` if `eglCreateImageKHR`, `eglDestroyImageKHR`,
    /// `glEGLImageTargetTexture2DOES`, and `glBindTexture` are all resolved.
    fn has_required_gl_egl_procs(&self) -> bool;

    /// Creates an `EGLImageKHR` from DMA-BUF attributes (`eglCreateImageKHR`).
    fn egl_create_image_khr(
        &mut self,
        display: EglDisplayHandle,
        target: u32,
        attribs: &[i32],
    ) -> Option<EglImageKhr>;

    /// Destroys an `EGLImageKHR` (`eglDestroyImageKHR`).
    fn egl_destroy_image_khr(&mut self, display: EglDisplayHandle, image: EglImageKhr);

    /// Binds an OpenGL texture (`glBindTexture`).
    fn gl_bind_texture(&mut self, target: u32, texture: u32);

    /// Attaches an `EGLImageOES` to the currently bound 2D texture (`glEGLImageTargetTexture2DOES`).
    fn gl_egl_image_target_texture_2d_oes(&mut self, target: u32, image: EglImageKhr);

    /// Queries the VA-API vendor string (`vaQueryVendorString`).
    fn va_query_vendor_string(&self, vadpy: VaDisplayHandle) -> Option<String>;

    /// Allocates a temporary VA-API picture pool (`vlc_vaapi_PoolNew`).
    fn vaapi_pool_new(
        &mut self,
        vctx: &VlcVideoContext,
        vadpy: VaDisplayHandle,
        count: usize,
        fmt: &VideoFormat,
    ) -> Option<VaPicturePool>;

    /// Releases a VA-API picture pool (`picture_pool_Release`).
    fn vaapi_pool_release(&mut self, pool: VaPicturePool);

    /// Synchronizes a VA-API surface (`vaSyncSurface`), returning `VAStatus`.
    fn va_sync_surface(&mut self, vadpy: VaDisplayHandle, surface: VaSurfaceId) -> i32;

    /// Returns a human-readable VA-API status string (`vaErrorStr`).
    fn va_error_str(&self, status: i32) -> &'static str;

    /// Exports a VA surface as DRM PRIME 2 (`vlc_vaapi_ExportSurfaceHandle`).
    fn vaapi_export_surface_handle(
        &mut self,
        vadpy: VaDisplayHandle,
        surface: VaSurfaceId,
        mem_type: u32,
        flags: u32,
    ) -> VlcResult<VaDrmPrimeSurfaceDescriptor>;

    /// Closes an exported DMA-BUF file descriptor (`close(fd)`).
    fn close_fd(&mut self, fd: i32);

    /// Receives non-fatal diagnostic/warning messages (`msg_Warn` / `msg_Dbg`).
    fn log_message(&mut self, _level: LogLevel, _msg: &str) {}
}

/// Diagnostic log severity mirroring `msg_Dbg` / `msg_Warn`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warn,
}

// -----------------------------------------------------------------------------
// Helper Functions Faithful to `interop_vaapi.c`
// -----------------------------------------------------------------------------

/// Checks whether a space-delimited extension list contains `token` (`vlc_gl_StrHasToken`).
pub fn str_has_token(extensions: &str, token: &str) -> bool {
    !token.is_empty() && extensions.split(' ').any(|part| part == token)
}

/// ASCII case-insensitive comparison matching `strcasecmp` on ASCII driver names.
fn cmp_ascii_ignore_case(a: &[u8], b: &[u8]) -> Ordering {
    a.iter()
        .map(u8::to_ascii_lowercase)
        .cmp(b.iter().map(u8::to_ascii_lowercase))
}

/// Checks whether the VA-API driver vendor string matches a blacklisted prefix
/// (`tc_va_check_interop_blacklist` in `interop_vaapi.c`).
pub fn check_interop_blacklist(vendor: Option<&str>) -> VlcResult<()> {
    let Some(vendor) = vendor else {
        return Ok(());
    };

    let raw = vendor.as_bytes();
    let nul_pos = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let prefix = &raw[..nul_pos.min(BL_SIZE_MAX - 1)];

    if let Ok(idx) = BLACKLIST_PREFIX.binary_search_by(|entry| cmp_ascii_ignore_case(entry.as_bytes(), prefix)) {
        return Err(VlcError::Unsupported(format!(
            "the '{}' driver is blacklisted: no interop",
            BLACKLIST_PREFIX[idx]
        )));
    }

    Ok(())
}

/// Describes a VLC VAAPI chroma for libva (`va_fourcc`) and OpenGL plane layout
/// (`DescribeChroma` in `interop_vaapi.c`).
pub fn describe_chroma(chroma: VlcFourcc) -> VlcResult<(u32, FrameFormat)> {
    let empty = PlaneFormat::default();

    let (va_fourcc, format) = match chroma {
        c if c == VLC_CODEC_VAAPI_420 => (
            VA_FOURCC_NV12,
            FrameFormat {
                chroma: VLC_CODEC_NV12,
                plane_count: 2,
                planes: [
                    PlaneFormat::new(DRM_FORMAT_R8, VlcRational::new(1, 1), VlcRational::new(1, 1)),
                    PlaneFormat::new(DRM_FORMAT_GR88, VlcRational::new(1, 2), VlcRational::new(1, 2)),
                    empty,
                    empty,
                ],
            },
        ),
        c if c == VLC_CODEC_VAAPI_420_10BPP || c == VLC_CODEC_VAAPI_420_12BPP => {
            let is_10 = c == VLC_CODEC_VAAPI_420_10BPP;
            (
                if is_10 { VA_FOURCC_P010 } else { VA_FOURCC_P012 },
                FrameFormat {
                    chroma: if is_10 { VLC_CODEC_P010 } else { VLC_CODEC_P012 },
                    plane_count: 2,
                    planes: [
                        PlaneFormat::new(DRM_FORMAT_R16, VlcRational::new(1, 1), VlcRational::new(1, 1)),
                        PlaneFormat::new(DRM_FORMAT_GR1616, VlcRational::new(1, 2), VlcRational::new(1, 2)),
                        empty,
                        empty,
                    ],
                },
            )
        }
        c if c == VLC_CODEC_VAAPI_422_10BPP || c == VLC_CODEC_VAAPI_422_12BPP => {
            let is_10 = c == VLC_CODEC_VAAPI_422_10BPP;
            (
                if is_10 { VA_FOURCC_Y210 } else { VA_FOURCC_Y212 },
                FrameFormat {
                    chroma: if is_10 { VLC_CODEC_Y210 } else { VLC_CODEC_Y212 },
                    plane_count: 1,
                    planes: [
                        PlaneFormat::new(
                            DRM_FORMAT_ABGR16161616,
                            VlcRational::new(1, 2),
                            VlcRational::new(1, 1),
                        ),
                        empty,
                        empty,
                        empty,
                    ],
                },
            )
        }
        c if c == VLC_CODEC_VAAPI_444 => (
            VA_FOURCC_XYUV,
            FrameFormat {
                chroma: VLC_CODEC_VUYX,
                plane_count: 1,
                planes: [
                    PlaneFormat::new(DRM_FORMAT_XYUV8888, VlcRational::new(1, 1), VlcRational::new(1, 1)),
                    empty,
                    empty,
                    empty,
                ],
            },
        ),
        c if c == VLC_CODEC_VAAPI_444_10BPP || c == VLC_CODEC_VAAPI_444_12BPP => {
            let is_10 = c == VLC_CODEC_VAAPI_444_10BPP;
            (
                if is_10 { VA_FOURCC_Y410 } else { VA_FOURCC_Y412 },
                FrameFormat {
                    chroma: if is_10 { VLC_CODEC_Y410 } else { VLC_CODEC_Y412 },
                    plane_count: 1,
                    planes: [
                        PlaneFormat::new(
                            if is_10 { DRM_FORMAT_Y410 } else { DRM_FORMAT_Y412 },
                            VlcRational::new(1, 1),
                            VlcRational::new(1, 1),
                        ),
                        empty,
                        empty,
                        empty,
                    ],
                },
            )
        }
        _ => {
            return Err(VlcError::Unsupported(format!(
                "chroma {chroma} is not a VAAPI chroma"
            )));
        }
    };

    Ok((va_fourcc, format))
}

/// Builds the `EGLint` attribute list for `eglCreateImageKHR` (`CreatePlaneImage` in `interop_vaapi.c`).
pub fn build_plane_image_attribs(
    w: i32,
    h: i32,
    drm_fourcc: u32,
    fd: i32,
    offset: i32,
    pitch: i32,
    modifier: u64,
) -> [i32; 17] {
    [
        EGL_WIDTH,
        w,
        EGL_HEIGHT,
        h,
        EGL_LINUX_DRM_FOURCC_EXT,
        drm_fourcc as i32,
        EGL_DMA_BUF_PLANE0_FD_EXT,
        fd,
        EGL_DMA_BUF_PLANE0_OFFSET_EXT,
        offset,
        EGL_DMA_BUF_PLANE0_PITCH_EXT,
        pitch,
        EGL_DMA_BUF_PLANE0_MODIFIER_LO_EXT,
        (modifier & 0xffff_ffff) as i32,
        EGL_DMA_BUF_PLANE0_MODIFIER_HI_EXT,
        (modifier >> 32) as i32,
        EGL_NONE,
    ]
}

// -----------------------------------------------------------------------------
// Interop State (`struct vlc_gl_interop` + `struct priv`)
// -----------------------------------------------------------------------------

/// Cached last-uploaded frame state (`priv->last`).
#[derive(Debug, Clone, Eq, PartialEq)]
struct LastPictureState {
    pic: VaPicture,
    va_surface_descriptor: VaDrmPrimeSurfaceDescriptor,
    num_planes: usize,
    egl_images: [Option<EglImageKhr>; INTEROP_MAX_PLANES],
}

/// Pure-Rust representation of an active VA-API OpenGL interop instance
/// combining `struct vlc_gl_interop` and `struct priv`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VaapiInterop {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub tex_target: u32,
    pub tex_count: usize,
    pub texs: [VlcGlTexCfg; INTEROP_MAX_PLANES],
    pub va_fourcc: u32,
    pub format: FrameFormat,
    vadpy: VaDisplayHandle,
    egl_display: EglDisplayHandle,
    last: Option<LastPictureState>,
}

impl fmt::Display for VaapiInterop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VaapiInterop(in={}, out={}, planes={})",
            self.fmt_in.i_chroma, self.fmt_out.i_chroma, self.tex_count
        )
    }
}

/// Configures `texs` and `tex_count` from `FrameFormat` (`ConfigureTextures` in `interop_vaapi.c`).
pub fn configure_textures(
    format: &FrameFormat,
    texs: &mut [VlcGlTexCfg; INTEROP_MAX_PLANES],
    tex_count: &mut usize,
) -> VlcResult<()> {
    if format.plane_count > INTEROP_MAX_PLANES {
        return Err(VlcError::InvalidArg(format!(
            "plane_count {} exceeds INTEROP_MAX_PLANES ({INTEROP_MAX_PLANES})",
            format.plane_count
        )));
    }

    for (i, plane) in format.planes[..format.plane_count].iter().enumerate() {
        let Some(cfg) = lookup_plane_tex_cfg(plane.drm_fourcc) else {
            let fcc = VlcFourcc(plane.drm_fourcc);
            return Err(VlcError::Unsupported(format!(
                "no texture config for {fcc} plane"
            )));
        };

        texs[i] = VlcGlTexCfg {
            w: plane.width,
            h: plane.height,
            internal: cfg.internal,
            format: cfg.format,
            tex_type: cfg.tex_type,
        };
    }

    *tex_count = format.plane_count;
    Ok(())
}

/// Checks whether the GL implementation supports 16-bit texture allocation when required
/// (`CanAllocateTexture` in `interop_vaapi.c`).
pub fn can_allocate_texture<B: VaapiEglBackend>(
    backend: &B,
    texs: &[VlcGlTexCfg],
    tex_count: usize,
) -> bool {
    texs.iter().take(tex_count).all(|tex| {
        if tex.tex_type == GL_UNSIGNED_SHORT {
            backend.gl_get_tex_format_size(GL_TEXTURE_2D, tex.format, tex.internal, tex.tex_type) == 16
        } else {
            true
        }
    })
}

fn close_descriptor_fds<B: VaapiEglBackend>(backend: &mut B, desc: &VaDrmPrimeSurfaceDescriptor) {
    let count = (desc.num_objects as usize).min(INTEROP_MAX_PLANES);
    for obj in &desc.objects[..count] {
        backend.close_fd(obj.fd);
    }
}

fn create_plane_image<B: VaapiEglBackend>(
    backend: &mut B,
    egl_display: EglDisplayHandle,
    w: i32,
    h: i32,
    drm_fourcc: u32,
    fd: i32,
    offset: i32,
    pitch: i32,
    modifier: u64,
) -> Option<EglImageKhr> {
    let attribs = build_plane_image_attribs(w, h, drm_fourcc, fd, offset, pitch, modifier);
    backend.egl_create_image_khr(egl_display, EGL_LINUX_DMA_BUF_EXT, &attribs)
}

impl VaapiInterop {
    /// Opens and validates a VA-API OpenGL interop instance (`Open` in `interop_vaapi.c`).
    pub fn open<B: VaapiEglBackend>(
        backend: &mut B,
        vctx: Option<&VlcVideoContext>,
        fmt_in: VideoFormat,
    ) -> VlcResult<Self> {
        let Some(vctx) = vctx else {
            return Err(VlcError::InvalidArg("missing video context".into()));
        };

        if vctx.device.device_type != VlcDecoderDeviceType::Vaapi {
            return Err(VlcError::Unsupported("decoder device is not VAAPI".into()));
        }

        if !backend.gl_has_extension("GL_OES_EGL_image") {
            return Err(VlcError::Unsupported("missing GL_OES_EGL_image extension".into()));
        }

        let (va_fourcc, format) = describe_chroma(fmt_in.i_chroma)?;

        let mut texs = [VlcGlTexCfg::default(); INTEROP_MAX_PLANES];
        let mut tex_count = 0;
        if let Err(err) = configure_textures(&format, &mut texs, &mut tex_count) {
            backend.log_message(LogLevel::Debug, &err.to_string());
            return Err(err);
        }

        if !can_allocate_texture(backend, &texs, tex_count) {
            return Err(VlcError::Unsupported(
                "OpenGL cannot allocate 16-bit textures at requested precision".into(),
            ));
        }

        let Some(egl_display) = backend.egl_get_current_display() else {
            return Err(VlcError::Generic("eglGetCurrentDisplay returned EGL_NO_DISPLAY".into()));
        };

        let Some(eglexts) = backend.egl_query_string(egl_display, EGL_EXTENSIONS) else {
            return Err(VlcError::Generic("eglQueryString(EGL_EXTENSIONS) failed".into()));
        };
        if !str_has_token(&eglexts, "EGL_EXT_image_dma_buf_import") {
            return Err(VlcError::Unsupported(
                "missing EGL_EXT_image_dma_buf_import extension".into(),
            ));
        }

        if !backend.has_required_gl_egl_procs() {
            return Err(VlcError::Unsupported(
                "missing required EGL/GL interop functions".into(),
            ));
        }

        let vadpy = vctx
            .device
            .va_display
            .filter(|&d| d != 0)
            .ok_or_else(|| VlcError::InvalidArg("VAAPI display handle is null".into()))?;

        let vendor = backend.va_query_vendor_string(vadpy);
        if let Err(err) = check_interop_blacklist(vendor.as_deref()) {
            backend.log_message(LogLevel::Warn, &err.to_string());
            return Err(err);
        }

        let mut fmt_out = fmt_in.clone();

        Self::check_derive_image(backend, vctx, vadpy, egl_display, &format, &texs, &fmt_out)?;

        // The pictures are uploaded upside-down.
        fmt_out.transform_by(VideoTransform::VFlip);
        fmt_out.i_chroma = format.chroma;
        fmt_out.space = fmt_in.space;

        Ok(Self {
            fmt_in,
            fmt_out,
            tex_target: GL_TEXTURE_2D,
            tex_count,
            texs,
            va_fourcc,
            format,
            vadpy,
            egl_display,
            last: None,
        })
    }

    /// Validates that a VAAPI surface can be exported via DRM PRIME 2 and imported
    /// into EGL (`tc_va_check_derive_image` in `interop_vaapi.c`).
    fn check_derive_image<B: VaapiEglBackend>(
        backend: &mut B,
        vctx: &VlcVideoContext,
        vadpy: VaDisplayHandle,
        egl_display: EglDisplayHandle,
        format: &FrameFormat,
        texs: &[VlcGlTexCfg; INTEROP_MAX_PLANES],
        fmt_out: &VideoFormat,
    ) -> VlcResult<()> {
        let Some(pool) = backend.vaapi_pool_new(vctx, vadpy, 1, fmt_out) else {
            return Err(VlcError::Generic("vlc_vaapi_PoolNew failed".into()));
        };

        let result = (|| -> VlcResult<()> {
            let Some(&surface_id) = pool.surface_ids.first() else {
                return Err(VlcError::Generic("VAAPI pool returned no surface IDs".into()));
            };

            let desc = backend.vaapi_export_surface_handle(
                vadpy,
                surface_id,
                VA_SURFACE_ATTRIB_MEM_TYPE_DRM_PRIME_2,
                VA_EXPORT_SURFACE_READ_ONLY | VA_EXPORT_SURFACE_SEPARATE_LAYERS,
            )?;

            let layer_result = (|| -> VlcResult<()> {
                let num_layers = desc.num_layers as usize;
                if num_layers > INTEROP_MAX_PLANES || num_layers > format.plane_count {
                    return Err(VlcError::Generic("exported layer count exceeds plane capacity".into()));
                }

                for i in 0..num_layers {
                    let layer = &desc.layers[i];
                    if layer.num_planes > 1 {
                        return Err(VlcError::Unsupported(
                            "multi-plane DRM PRIME layer not supported".into(),
                        ));
                    }

                    let obj_idx = layer.object_index[0] as usize;
                    if obj_idx >= (desc.num_objects as usize).min(INTEROP_MAX_PLANES) {
                        return Err(VlcError::Generic("invalid DRM PRIME object index".into()));
                    }

                    if texs[i].w.den == 0 || texs[i].h.den == 0 {
                        return Err(VlcError::InvalidArg("zero rational denominator in texture config".into()));
                    }

                    let w = ((desc.width as u64 * texs[i].w.num as u64) / texs[i].w.den as u64) as i32;
                    let h = ((desc.height as u64 * texs[i].h.num as u64) / texs[i].h.den as u64) as i32;

                    let obj = &desc.objects[obj_idx];
                    let Some(egl_image) = create_plane_image(
                        backend,
                        egl_display,
                        w,
                        h,
                        format.planes[i].drm_fourcc,
                        obj.fd,
                        layer.offset[0] as i32,
                        layer.pitch[0] as i32,
                        obj.drm_format_modifier,
                    ) else {
                        backend.log_message(
                            LogLevel::Warn,
                            "Can't create Image KHR: kernel too old ?",
                        );
                        return Err(VlcError::Generic("eglCreateImageKHR failed".into()));
                    };

                    backend.egl_destroy_image_khr(egl_display, egl_image);
                }

                Ok(())
            })();

            close_descriptor_fds(backend, &desc);
            layer_result
        })();

        backend.vaapi_pool_release(pool);
        result
    }

    fn release_last_picture<B: VaapiEglBackend>(&mut self, backend: &mut B) {
        if let Some(last) = self.last.take() {
            for image in last.egl_images.iter().take(last.num_planes).flatten() {
                backend.egl_destroy_image_khr(self.egl_display, *image);
            }
            close_descriptor_fds(backend, &last.va_surface_descriptor);
        }
    }

    /// Exports and binds the current VAAPI picture's planes to OpenGL textures
    /// (`tc_vaegl_update` in `interop_vaapi.c`).
    pub fn update_textures<B: VaapiEglBackend>(
        &mut self,
        backend: &mut B,
        textures: &[u32],
        tex_width: &[i32],
        tex_height: &[i32],
        pic: VaPicture,
    ) -> VlcResult<()> {
        if let Some(last) = &self.last {
            if last.pic == pic {
                if textures.len() < last.num_planes {
                    return Err(VlcError::InvalidArg("insufficient texture handles".into()));
                }
                for i in 0..last.num_planes {
                    if let Some(img) = last.egl_images[i] {
                        backend.gl_bind_texture(self.tex_target, textures[i]);
                        backend.gl_egl_image_target_texture_2d_oes(self.tex_target, img);
                    }
                }
                return Ok(());
            }
        }

        let sync_status = backend.va_sync_surface(self.vadpy, pic.surface_id);
        if sync_status != VA_STATUS_SUCCESS {
            let err_str = backend.va_error_str(sync_status);
            backend.log_message(
                LogLevel::Warn,
                &format!("vaSyncSurface: 0x{sync_status:x} {err_str}"),
            );
        }

        let va_surface_descriptor = backend.vaapi_export_surface_handle(
            self.vadpy,
            pic.surface_id,
            VA_SURFACE_ATTRIB_MEM_TYPE_DRM_PRIME_2,
            VA_EXPORT_SURFACE_READ_ONLY | VA_EXPORT_SURFACE_SEPARATE_LAYERS,
        )?;

        let num_planes = va_surface_descriptor.num_layers as usize;
        if num_planes > INTEROP_MAX_PLANES
            || num_planes > self.format.plane_count
            || textures.len() < num_planes
            || tex_width.len() < num_planes
            || tex_height.len() < num_planes
        {
            close_descriptor_fds(backend, &va_surface_descriptor);
            return Err(VlcError::InvalidArg(
                "exported layer count exceeds configured plane or texture array bounds".into(),
            ));
        }

        let mut egl_images: [Option<EglImageKhr>; INTEROP_MAX_PLANES] = [None; INTEROP_MAX_PLANES];
        for i in 0..num_planes {
            let layer = &va_surface_descriptor.layers[i];
            let obj_idx = layer.object_index[0] as usize;
            let obj_count = (va_surface_descriptor.num_objects as usize).min(INTEROP_MAX_PLANES);
            if obj_idx >= obj_count {
                Self::cleanup_failed_update(backend, self.egl_display, &egl_images, &va_surface_descriptor);
                return Err(VlcError::Generic("invalid DRM PRIME object index".into()));
            }

            let obj = &va_surface_descriptor.objects[obj_idx];
            let Some(img) = create_plane_image(
                backend,
                self.egl_display,
                tex_width[i],
                tex_height[i],
                self.format.planes[i].drm_fourcc,
                obj.fd,
                layer.offset[0] as i32,
                layer.pitch[0] as i32,
                obj.drm_format_modifier,
            ) else {
                Self::cleanup_failed_update(backend, self.egl_display, &egl_images, &va_surface_descriptor);
                return Err(VlcError::Generic("CreatePlaneImage failed".into()));
            };

            egl_images[i] = Some(img);
        }

        for i in 0..num_planes {
            if let Some(img) = egl_images[i] {
                backend.gl_bind_texture(self.tex_target, textures[i]);
                backend.gl_egl_image_target_texture_2d_oes(self.tex_target, img);
            }
        }

        self.release_last_picture(backend);
        self.last = Some(LastPictureState {
            pic,
            va_surface_descriptor,
            num_planes,
            egl_images,
        });

        Ok(())
    }

    fn cleanup_failed_update<B: VaapiEglBackend>(
        backend: &mut B,
        egl_display: EglDisplayHandle,
        egl_images: &[Option<EglImageKhr>; INTEROP_MAX_PLANES],
        desc: &VaDrmPrimeSurfaceDescriptor,
    ) {
        for image in egl_images.iter().flatten() {
            backend.egl_destroy_image_khr(egl_display, *image);
        }
        close_descriptor_fds(backend, desc);
    }

    /// Releases cached EGL images, DMA-BUF fds, and held picture (`Close` in `interop_vaapi.c`).
    pub fn close<B: VaapiEglBackend>(mut self, backend: &mut B) {
        self.release_last_picture(backend);
    }
}

// -----------------------------------------------------------------------------
// Unit Tests
// -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        gl_exts: Vec<&'static str>,
        egl_exts: &'static str,
        vendor: Option<&'static str>,
        has_procs: bool,
        tex_bit_depth: i32,
        next_image_id: u64,
        fail_create_after: Option<usize>,
        create_calls: usize,
        sync_status: i32,
        export_layers: u32,
        export_layer_planes: u32,
        export_calls: usize,
        destroyed_images: Vec<EglImageKhr>,
        closed_fds: Vec<i32>,
        bound_calls: Vec<(u32, u32, EglImageKhr)>,
        pools_released: usize,
        logs: Vec<(LogLevel, String)>,
    }

    impl Default for MockBackend {
        fn default() -> Self {
            Self {
                gl_exts: vec!["GL_OES_EGL_image"],
                egl_exts: "EGL_KHR_image_base EGL_EXT_image_dma_buf_import",
                vendor: Some("Intel iHD driver for Intel(R) Gen Graphics"),
                has_procs: true,
                tex_bit_depth: 16,
                next_image_id: 1,
                fail_create_after: None,
                create_calls: 0,
                sync_status: VA_STATUS_SUCCESS,
                export_layers: 2,
                export_layer_planes: 1,
                export_calls: 0,
                destroyed_images: Vec::new(),
                closed_fds: Vec::new(),
                bound_calls: Vec::new(),
                pools_released: 0,
                logs: Vec::new(),
            }
        }
    }

    impl VaapiEglBackend for MockBackend {
        fn gl_has_extension(&self, ext: &str) -> bool {
            self.gl_exts.contains(&ext)
        }

        fn gl_get_tex_format_size(&self, _target: u32, _format: u32, _internal: i32, _tex_type: u32) -> i32 {
            self.tex_bit_depth
        }

        fn egl_get_current_display(&self) -> Option<EglDisplayHandle> {
            Some(0xDEAD_BEEF)
        }

        fn egl_query_string(&self, _display: EglDisplayHandle, name: i32) -> Option<String> {
            if name == EGL_EXTENSIONS {
                Some(self.egl_exts.to_string())
            } else {
                None
            }
        }

        fn has_required_gl_egl_procs(&self) -> bool {
            self.has_procs
        }

        fn egl_create_image_khr(
            &mut self,
            _display: EglDisplayHandle,
            _target: u32,
            _attribs: &[i32],
        ) -> Option<EglImageKhr> {
            self.create_calls += 1;
            if self.fail_create_after.is_some_and(|limit| self.create_calls > limit) {
                return None;
            }
            let id = self.next_image_id;
            self.next_image_id += 1;
            Some(id)
        }

        fn egl_destroy_image_khr(&mut self, _display: EglDisplayHandle, image: EglImageKhr) {
            self.destroyed_images.push(image);
        }

        fn gl_bind_texture(&mut self, target: u32, texture: u32) {
            self.bound_calls.push((target, texture, 0));
        }

        fn gl_egl_image_target_texture_2d_oes(&mut self, target: u32, image: EglImageKhr) {
            if let Some(last) = self.bound_calls.last_mut() {
                if last.0 == target {
                    last.2 = image;
                }
            }
        }

        fn va_query_vendor_string(&self, _vadpy: VaDisplayHandle) -> Option<String> {
            self.vendor.map(str::to_string)
        }

        fn vaapi_pool_new(
            &mut self,
            _vctx: &VlcVideoContext,
            _vadpy: VaDisplayHandle,
            count: usize,
            _fmt: &VideoFormat,
        ) -> Option<VaPicturePool> {
            Some(VaPicturePool {
                pool_id: 77,
                surface_ids: (100..100 + count as u32).collect(),
            })
        }

        fn vaapi_pool_release(&mut self, _pool: VaPicturePool) {
            self.pools_released += 1;
        }

        fn va_sync_surface(&mut self, _vadpy: VaDisplayHandle, _surface: VaSurfaceId) -> i32 {
            self.sync_status
        }

        fn va_error_str(&self, status: i32) -> &'static str {
            if status == VA_STATUS_SUCCESS {
                "success"
            } else {
                "decoding error"
            }
        }

        fn vaapi_export_surface_handle(
            &mut self,
            _vadpy: VaDisplayHandle,
            _surface: VaSurfaceId,
            _mem_type: u32,
            _flags: u32,
        ) -> VlcResult<VaDrmPrimeSurfaceDescriptor> {
            self.export_calls += 1;
            let fd_base = (self.export_calls as i32) * 10;
            let mut desc = VaDrmPrimeSurfaceDescriptor {
                fourcc: VA_FOURCC_NV12,
                width: 1920,
                height: 1080,
                num_objects: 1,
                num_layers: self.export_layers,
                ..Default::default()
            };
            desc.objects[0] = VaDrmPrimeObject {
                fd: fd_base,
                size: 1920 * 1080 * 3 / 2,
                drm_format_modifier: 0x0100_0000_0000_0002,
            };
            for i in 0..(self.export_layers as usize).min(INTEROP_MAX_PLANES) {
                desc.layers[i] = VaDrmPrimeLayer {
                    drm_format: if i == 0 { DRM_FORMAT_R8 } else { DRM_FORMAT_GR88 },
                    num_planes: self.export_layer_planes,
                    object_index: [0; INTEROP_MAX_PLANES],
                    offset: [if i == 0 { 0 } else { 1920 * 1080 }, 0, 0, 0],
                    pitch: [1920, 0, 0, 0],
                };
            }
            Ok(desc)
        }

        fn close_fd(&mut self, fd: i32) {
            self.closed_fds.push(fd);
        }

        fn log_message(&mut self, level: LogLevel, msg: &str) {
            self.logs.push((level, msg.to_string()));
        }
    }

    fn make_vctx() -> VlcVideoContext {
        VlcVideoContext {
            device: VlcDecoderDevice {
                device_type: VlcDecoderDeviceType::Vaapi,
                va_display: Some(0x1234_5678),
            },
        }
    }

    #[test]
    fn test_describe_chroma_and_configure_textures() {
        let cases = [
            (VLC_CODEC_VAAPI_420, VA_FOURCC_NV12, VLC_CODEC_NV12, 2, GL_UNSIGNED_BYTE),
            (VLC_CODEC_VAAPI_420_10BPP, VA_FOURCC_P010, VLC_CODEC_P010, 2, GL_UNSIGNED_SHORT),
            (VLC_CODEC_VAAPI_420_12BPP, VA_FOURCC_P012, VLC_CODEC_P012, 2, GL_UNSIGNED_SHORT),
            (VLC_CODEC_VAAPI_422_10BPP, VA_FOURCC_Y210, VLC_CODEC_Y210, 1, GL_UNSIGNED_SHORT),
            (VLC_CODEC_VAAPI_422_12BPP, VA_FOURCC_Y212, VLC_CODEC_Y212, 1, GL_UNSIGNED_SHORT),
            (VLC_CODEC_VAAPI_444, VA_FOURCC_XYUV, VLC_CODEC_VUYX, 1, GL_UNSIGNED_BYTE),
            (VLC_CODEC_VAAPI_444_10BPP, VA_FOURCC_Y410, VLC_CODEC_Y410, 1, GL_UNSIGNED_INT_2_10_10_10_REV),
            (VLC_CODEC_VAAPI_444_12BPP, VA_FOURCC_Y412, VLC_CODEC_Y412, 1, GL_UNSIGNED_SHORT),
        ];

        for (in_chroma, exp_va, exp_out, exp_planes, exp_type) in cases {
            let (va_fcc, fmt) = describe_chroma(in_chroma).expect("supported VAAPI chroma");
            assert_eq!(va_fcc, exp_va);
            assert_eq!(fmt.chroma, exp_out);
            assert_eq!(fmt.plane_count, exp_planes);

            let mut texs = [VlcGlTexCfg::default(); INTEROP_MAX_PLANES];
            let mut tex_count = 0;
            configure_textures(&fmt, &mut texs, &mut tex_count).expect("valid texture cfg");
            assert_eq!(tex_count, exp_planes);
            assert_eq!(texs[0].tex_type, exp_type);
        }

        assert!(describe_chroma(VLC_CODEC_NV12).is_err());
    }

    #[test]
    fn test_blacklist_prefix_case_insensitive_bsearch() {
        assert!(check_interop_blacklist(None).is_ok());
        assert!(check_interop_blacklist(Some("Intel iHD driver")).is_ok());
        assert!(check_interop_blacklist(Some("mesa gallium vaapi")).is_err());
        assert!(check_interop_blacklist(Some("Mesa Gallium VAAPI 23.1.4")).is_err());
        assert!(check_interop_blacklist(Some("mesa gallium")).is_ok());
    }

    #[test]
    fn test_build_plane_image_attribs_modifier_split() {
        let modifier: u64 = 0x0123_4567_89ab_cdef;
        let attribs = build_plane_image_attribs(1920, 1080, DRM_FORMAT_R8, 42, 64, 2048, modifier);
        assert_eq!(attribs[0], EGL_WIDTH);
        assert_eq!(attribs[1], 1920);
        assert_eq!(attribs[3], 1080);
        assert_eq!(attribs[5], DRM_FORMAT_R8 as i32);
        assert_eq!(attribs[7], 42);
        assert_eq!(attribs[9], 64);
        assert_eq!(attribs[11], 2048);
        assert_eq!(attribs[12], EGL_DMA_BUF_PLANE0_MODIFIER_LO_EXT);
        assert_eq!(attribs[13], 0x89ab_cdef_u32 as i32);
        assert_eq!(attribs[14], EGL_DMA_BUF_PLANE0_MODIFIER_HI_EXT);
        assert_eq!(attribs[15], 0x0123_4567_i32);
        assert_eq!(attribs[16], EGL_NONE);
    }

    #[test]
    fn test_open_update_cache_hit_and_close_lifecycle() {
        let mut backend = MockBackend::default();
        let vctx = make_vctx();
        let fmt_in = VideoFormat {
            i_chroma: VLC_CODEC_VAAPI_420,
            i_width: 1920,
            i_height: 1080,
            orientation: VideoOrientation::Normal,
            space: VideoColorSpace::Bt709,
        };

        let mut interop = VaapiInterop::open(&mut backend, Some(&vctx), fmt_in).expect("open succeeds");
        assert_eq!(interop.tex_target, GL_TEXTURE_2D);
        assert_eq!(interop.tex_count, 2);
        assert_eq!(interop.fmt_out.i_chroma, VLC_CODEC_NV12);
        assert_eq!(interop.fmt_out.orientation, VideoOrientation::VFlip);
        assert_eq!(interop.fmt_out.space, VideoColorSpace::Bt709);
        assert_eq!(backend.pools_released, 1);
        // Derive image probe created & destroyed 2 images and closed fd 10.
        assert_eq!(backend.destroyed_images, vec![1, 2]);
        assert_eq!(backend.closed_fds, vec![10]);

        // Non-fatal sync error still allows update; same picture hits cache.
        backend.sync_status = -1;
        let pic1 = VaPicture { pic_id: 1, surface_id: 10 };
        interop
            .update_textures(&mut backend, &[11, 12], &[1920, 960], &[1080, 540], pic1)
            .expect("first update");
        assert_eq!(backend.export_calls, 2);
        assert!(backend.logs.iter().any(|(lvl, m)| *lvl == LogLevel::Warn && m.contains("vaSyncSurface")));

        interop
            .update_textures(&mut backend, &[11, 12], &[1920, 960], &[1080, 540], pic1)
            .expect("cached update");
        assert_eq!(backend.export_calls, 2);

        // New picture releases previous images (3, 4) and closes fd 20.
        let pic2 = VaPicture { pic_id: 2, surface_id: 11 };
        interop
            .update_textures(&mut backend, &[11, 12], &[1920, 960], &[1080, 540], pic2)
            .expect("second picture update");
        assert_eq!(backend.export_calls, 3);
        assert_eq!(backend.destroyed_images, vec![1, 2, 3, 4]);
        assert_eq!(backend.closed_fds, vec![10, 20]);

        // Close cleans up images (5, 6) and fd 30.
        interop.close(&mut backend);
        assert_eq!(backend.destroyed_images, vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(backend.closed_fds, vec![10, 20, 30]);
    }

    #[test]
    fn test_update_error_cleans_up_images_and_fds() {
        let mut backend = MockBackend::default();
        let vctx = make_vctx();
        let fmt_in = VideoFormat {
            i_chroma: VLC_CODEC_VAAPI_420,
            i_width: 1920,
            i_height: 1080,
            ..Default::default()
        };

        let mut interop = VaapiInterop::open(&mut backend, Some(&vctx), fmt_in).expect("open succeeds");
        // Fail on the 2nd plane image creation of update_textures (total create calls = 2 derive + 1 = 3).
        backend.fail_create_after = Some(3);

        let pic = VaPicture { pic_id: 9, surface_id: 99 };
        let res = interop.update_textures(&mut backend, &[1, 2], &[1920, 960], &[1080, 540], pic);
        assert!(res.is_err());
        // Image 3 (plane 0) must be destroyed and fd 20 must be closed.
        assert_eq!(backend.destroyed_images, vec![1, 2, 3]);
        assert_eq!(backend.closed_fds, vec![10, 20]);

        // Derive image probe rejects multi-plane layers.
        let mut bad_backend = MockBackend {
            export_layer_planes: 2,
            ..Default::default()
        };
        assert!(VaapiInterop::open(&mut bad_backend, Some(&vctx), VideoFormat {
            i_chroma: VLC_CODEC_VAAPI_420,
            ..Default::default()
        }).is_err());
        assert_eq!(bad_backend.pools_released, 1);
        assert_eq!(bad_backend.closed_fds, vec![10]);
    }
}
