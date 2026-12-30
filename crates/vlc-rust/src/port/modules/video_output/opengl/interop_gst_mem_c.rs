//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/interop_gst_mem.c`.
//!
//! OpenGL GStreamer Memory (`GST_MEM`) opaque surface converter: imports
//! GStreamer DMA-BUF backed NV12 frames into `GL_TEXTURE_EXTERNAL_OES` via
//! `EGL_EXT_image_dma_buf_import` (`eglCreateImageKHR` + `glEGLImageTargetTexture2DOES`).
//!
//! Upstream provenance:
//! - Source: `modules/video_output/opengl/interop_gst_mem.c` (~275 LOC)
//! - Copyright (C) 2022 VLC authors and VideoLAN (Author: Yann Lochet)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Linear DRM format modifier (`DRM_FORMAT_MOD_LINEAR = 0ULL`).
pub const DRM_FORMAT_MOD_LINEAR: u64 = 0;

/// GStreamer opaque memory chroma (`VLC_CODEC_GST_MEM_OPAQUE = VLC_FOURCC('G','S','T','M')`).
pub const VLC_CODEC_GST_MEM_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"GSTM");

/// 32-bit RGBA software output chroma (`VLC_CODEC_RGBA = VLC_FOURCC('R','G','B','A')`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// NV12 DRM fourcc (`VLC_FOURCC('N','V','1','2')`).
pub const DRM_FORMAT_NV12: u32 = VlcFourcc::from_bytes(*b"NV12").0;

/// OpenGL constants used by `interop_gst_mem.c`.
pub const GL_RGBA: i32 = 0x1908;
pub const GL_RGBA_FORMAT: u32 = 0x1908;
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;
pub const GL_TEXTURE_EXTERNAL_OES: u32 = 0x8D65;

/// EGL constants used by `interop_gst_mem.c`.
pub const EGL_NO_DISPLAY: usize = 0;
pub const EGL_NO_CONTEXT: usize = 0;
pub const EGL_NO_IMAGE: usize = 0;

pub const EGL_NONE: i32 = 0x3038;
pub const EGL_EXTENSIONS: i32 = 0x3055;
pub const EGL_HEIGHT: i32 = 0x3056;
pub const EGL_WIDTH: i32 = 0x3057;

pub const EGL_LINUX_DMA_BUF_EXT: u32 = 0x3270;
pub const EGL_LINUX_DRM_FOURCC_EXT: i32 = 0x3271;
pub const EGL_DMA_BUF_PLANE0_FD_EXT: i32 = 0x3272;
pub const EGL_DMA_BUF_PLANE0_OFFSET_EXT: i32 = 0x3273;
pub const EGL_DMA_BUF_PLANE0_PITCH_EXT: i32 = 0x3274;
pub const EGL_DMA_BUF_PLANE1_FD_EXT: i32 = 0x3275;
pub const EGL_DMA_BUF_PLANE1_OFFSET_EXT: i32 = 0x3276;
pub const EGL_DMA_BUF_PLANE1_PITCH_EXT: i32 = 0x3277;
pub const EGL_DMA_BUF_PLANE0_MODIFIER_LO_EXT: i32 = 0x3443;
pub const EGL_DMA_BUF_PLANE0_MODIFIER_HI_EXT: i32 = 0x3444;
pub const EGL_DMA_BUF_PLANE1_MODIFIER_LO_EXT: i32 = 0x3445;
pub const EGL_DMA_BUF_PLANE1_MODIFIER_HI_EXT: i32 = 0x3446;

pub const EGL_YUV_COLOR_SPACE_HINT_EXT: i32 = 0x327B;
pub const EGL_SAMPLE_RANGE_HINT_EXT: i32 = 0x327C;
pub const EGL_ITU_REC601_EXT: i32 = 0x327F;
pub const EGL_ITU_REC709_EXT: i32 = 0x3280;
pub const EGL_ITU_REC2020_EXT: i32 = 0x3281;
pub const EGL_YUV_FULL_RANGE_EXT: i32 = 0x3282;
pub const EGL_YUV_NARROW_RANGE_EXT: i32 = 0x3283;

/// VLC module descriptor metadata (`vlc_module_begin () ... vlc_module_end ()`).
pub const MODULE_DESCRIPTION: &str = "GST_MEM OpenGL surface converter";
pub const MODULE_CAPABILITY: &str = "glinterop";
pub const MODULE_SCORE: i32 = 1;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VOUT";
pub const MODULE_SHORTCUT: &str = "gst_mem";

/// Maximum planes per picture (`PICTURE_PLANE_MAX`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Opaque EGL display handle (`EGLDisplay`).
pub type EglDisplay = usize;

/// Opaque EGL image handle (`EGLImage` / `EGLImageKHR`).
pub type EglImageKhr = usize;

/// Decoder device type (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecoderDeviceType {
    None,
    GstDecode,
    Other(u32),
}

/// Decoder device (`vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDecoderDevice {
    pub device_type: DecoderDeviceType,
}

/// Video context (`vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVideoContext {
    pub device: Option<VlcDecoderDevice>,
}

impl VlcVideoContext {
    pub fn hold_device(&self) -> Option<&VlcDecoderDevice> {
        self.device.as_ref()
    }
}

/// YCbCr color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Quantization color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    #[default]
    Normal = 0,
    HFlipped = 1,
    VFlipped = 2,
    Rotated180 = 3,
    Transposed = 4,
    Rotated90 = 5,
    Rotated270 = 6,
    AntiTransposed = 7,
}

/// Video transform (`video_transform_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum VideoTransform {
    Identity = 0,
    HFlip = 1,
    VFlip = 2,
    R180 = 3,
    Transpose = 4,
    R90 = 5,
    R270 = 6,
    AntiTranspose = 7,
}

impl VideoOrientation {
    pub const fn from_bits(bits: u8) -> Self {
        match bits & 7 {
            0 => Self::Normal,
            1 => Self::HFlipped,
            2 => Self::VFlipped,
            3 => Self::Rotated180,
            4 => Self::Transposed,
            5 => Self::Rotated90,
            6 => Self::Rotated270,
            _ => Self::AntiTransposed,
        }
    }

    /// Applies vertical flip (`ORIENT_VFLIP(orient) = orient ^ 2`).
    pub const fn vflip(self) -> Self {
        Self::from_bits((self as u8) ^ 2)
    }

    /// Applies horizontal flip (`ORIENT_HFLIP(orient) = orient ^ 1`).
    pub const fn hflip(self) -> Self {
        Self::from_bits((self as u8) ^ 1)
    }

    /// Applies 180-degree rotation (`ORIENT_ROTATE_180(orient) = orient ^ 3`).
    pub const fn rotate_180(self) -> Self {
        Self::from_bits((self as u8) ^ 3)
    }
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub orientation: VideoOrientation,
}

/// Mirrors `video_format_TransformBy` for orientation transforms used in `Open()`.
pub fn video_format_transform_by(fmt: &mut VideoFormat, transform: VideoTransform) {
    match transform {
        VideoTransform::Identity => {}
        VideoTransform::HFlip => fmt.orientation = fmt.orientation.hflip(),
        VideoTransform::VFlip => fmt.orientation = fmt.orientation.vflip(),
        VideoTransform::R180 => fmt.orientation = fmt.orientation.rotate_180(),
        VideoTransform::Transpose
        | VideoTransform::R90
        | VideoTransform::R270
        | VideoTransform::AntiTranspose => {
            fmt.orientation = VideoOrientation::from_bits((fmt.orientation as u8) ^ (transform as u8));
        }
    }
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

/// GStreamer video metadata (`GstVideoMeta`) relevant to DMA-BUF plane import.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct GstVideoMeta {
    pub offset: [usize; 4],
    pub stride: [i32; 4],
}

/// Picture context (`struct gst_mem_pic_context` from `gst_mem.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstMemPicContext {
    pub dmabuf_fd: i32,
    pub video_meta: GstVideoMeta,
}

/// Picture wrapper carrying a `GstMemPicContext` (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub context: Option<GstMemPicContext>,
}

/// Abstract GL/EGL backend trait replacing dynamic `vlc_gl_GetProcAddress` function pointers.
pub trait GlEglBackend {
    /// Checks whether an OpenGL extension is supported (`vlc_gl_HasExtension`).
    fn has_gl_extension(&self, name: &str) -> bool;

    /// Returns true if `eglGetCurrentDisplay` symbol is available.
    fn has_egl_get_current_display(&self) -> bool {
        true
    }

    /// Calls `eglGetCurrentDisplay()`.
    fn egl_get_current_display(&self) -> EglDisplay;

    /// Calls `eglQueryString(display, name)`, returning `None` if unresolved or null.
    fn egl_query_string(&self, display: EglDisplay, name: i32) -> Option<String>;

    /// Returns true if `eglCreateImageKHR` is resolved.
    fn has_egl_create_image_khr(&self) -> bool {
        true
    }

    /// Returns true if `eglDestroyImageKHR` is resolved.
    fn has_egl_destroy_image_khr(&self) -> bool {
        true
    }

    /// Returns true if `glEGLImageTargetTexture2DOES` is resolved.
    fn has_gl_egl_image_target_texture_2d_oes(&self) -> bool {
        true
    }

    /// Returns true if `glBindTexture` is resolved.
    fn has_gl_bind_texture(&self) -> bool {
        true
    }

    /// Calls `eglCreateImageKHR(display, ctx, target, buffer, attrib_list)`.
    fn egl_create_image_khr(
        &mut self,
        display: EglDisplay,
        context: usize,
        target: u32,
        attrib_list: &[i32],
    ) -> EglImageKhr;

    /// Calls `eglDestroyImageKHR(display, image)`.
    fn egl_destroy_image_khr(&mut self, display: EglDisplay, image: EglImageKhr);

    /// Calls `glBindTexture(target, texture)`.
    fn gl_bind_texture(&mut self, target: u32, texture: u32);

    /// Calls `glEGLImageTargetTexture2DOES(target, image)`.
    fn gl_egl_image_target_texture_2d_oes(&mut self, target: u32, image: EglImageKhr);
}

/// Private state (`struct priv` in `interop_gst_mem.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Priv {
    pub egl_display: EglDisplay,
    pub drm_fourccs: [i32; 3],
}

/// OpenGL interop instance (`struct vlc_gl_interop`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcGlInterop {
    pub vctx: Option<VlcVideoContext>,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub tex_target: u32,
    pub texs: [VlcGlTexCfg; PICTURE_PLANE_MAX],
    pub tex_count: usize,
    pub priv_data: Option<Priv>,
}

impl Default for VlcGlInterop {
    fn default() -> Self {
        Self {
            vctx: None,
            fmt_in: VideoFormat::default(),
            fmt_out: VideoFormat::default(),
            tex_target: 0,
            texs: [VlcGlTexCfg::default(); PICTURE_PLANE_MAX],
            tex_count: 0,
            priv_data: None,
        }
    }
}

/// Checks whether a space-delimited extension string contains `token` (`vlc_gl_StrHasToken`).
pub fn vlc_gl_str_has_token(apis: &str, token: &str) -> bool {
    if token.is_empty() || token.contains(' ') {
        return false;
    }
    apis.split(' ').any(|part| !part.is_empty() && part == token)
}

/// Maps VLC `VideoColorSpace` to `EGL_ITU_REC*_EXT` (`egl_update` color space switch).
pub fn egl_color_space_from_vlc(space: VideoColorSpace) -> VlcResult<i32> {
    match space {
        VideoColorSpace::Bt601 => Ok(EGL_ITU_REC601_EXT),
        VideoColorSpace::Bt709 => Ok(EGL_ITU_REC709_EXT),
        VideoColorSpace::Bt2020 => Ok(EGL_ITU_REC2020_EXT),
        VideoColorSpace::Undef => Err(VlcError::Unsupported(
            "undefined video color space for EGL DMA-BUF import".to_string(),
        )),
    }
}

/// Maps VLC `VideoColorRange` to `EGL_YUV_*_RANGE_EXT` (`egl_update` color range switch).
pub fn egl_color_range_from_vlc(range: VideoColorRange) -> VlcResult<i32> {
    match range {
        VideoColorRange::Full => Ok(EGL_YUV_FULL_RANGE_EXT),
        VideoColorRange::Limited => Ok(EGL_YUV_NARROW_RANGE_EXT),
        VideoColorRange::Undef => Err(VlcError::InvalidArg(
            "undefined video color range (unreachable in upstream)".to_string(),
        )),
    }
}

/// Builds the null-terminated `EGLint` attribute list for `eglCreateImageKHR` (`EGL_LINUX_DMA_BUF_EXT`).
pub fn build_dmabuf_egl_attribs(
    tex_width: i32,
    tex_height: i32,
    drm_fourcc: i32,
    dmabuf_fd: i32,
    meta: &GstVideoMeta,
    egl_color_space: i32,
    egl_color_range: i32,
) -> VlcResult<[i32; 31]> {
    let offset0 = i32::try_from(meta.offset[0])
        .map_err(|_| VlcError::InvalidArg("plane 0 offset exceeds i32 range".to_string()))?;
    let offset1 = i32::try_from(meta.offset[1])
        .map_err(|_| VlcError::InvalidArg("plane 1 offset exceeds i32 range".to_string()))?;

    let mod_lo = (DRM_FORMAT_MOD_LINEAR & 0xffff_ffff) as i32;
    let mod_hi = ((DRM_FORMAT_MOD_LINEAR >> 32) & 0xffff_ffff) as i32;

    Ok([
        EGL_WIDTH,
        tex_width,
        EGL_HEIGHT,
        tex_height,
        EGL_LINUX_DRM_FOURCC_EXT,
        drm_fourcc,
        EGL_DMA_BUF_PLANE0_FD_EXT,
        dmabuf_fd,
        EGL_DMA_BUF_PLANE0_OFFSET_EXT,
        offset0,
        EGL_DMA_BUF_PLANE0_PITCH_EXT,
        meta.stride[0],
        EGL_DMA_BUF_PLANE0_MODIFIER_LO_EXT,
        mod_lo,
        EGL_DMA_BUF_PLANE0_MODIFIER_HI_EXT,
        mod_hi,
        EGL_DMA_BUF_PLANE1_FD_EXT,
        dmabuf_fd,
        EGL_DMA_BUF_PLANE1_OFFSET_EXT,
        offset1,
        EGL_DMA_BUF_PLANE1_PITCH_EXT,
        meta.stride[1],
        EGL_DMA_BUF_PLANE1_MODIFIER_LO_EXT,
        mod_lo,
        EGL_DMA_BUF_PLANE1_MODIFIER_HI_EXT,
        mod_hi,
        EGL_YUV_COLOR_SPACE_HINT_EXT,
        egl_color_space,
        EGL_SAMPLE_RANGE_HINT_EXT,
        egl_color_range,
        EGL_NONE,
    ])
}

/// Destroys a temporary EGLImage (`egl_image_destroy`).
pub fn egl_image_destroy(
    interop: &VlcGlInterop,
    backend: &mut dyn GlEglBackend,
    image: EglImageKhr,
) -> VlcResult<()> {
    let priv_data = interop
        .priv_data
        .as_ref()
        .ok_or_else(|| VlcError::Generic("interop not opened".to_string()))?;
    backend.egl_destroy_image_khr(priv_data.egl_display, image);
    Ok(())
}

/// Updates the target OpenGL external texture from a DMA-BUF backed `Picture` (`egl_update`).
pub fn egl_update(
    interop: &VlcGlInterop,
    backend: &mut dyn GlEglBackend,
    textures: &[u32],
    tex_width: &[i32],
    tex_height: &[i32],
    pic: &Picture,
    _plane_offset: Option<&[usize]>,
) -> VlcResult<()> {
    let priv_data = interop
        .priv_data
        .as_ref()
        .ok_or_else(|| VlcError::Generic("interop priv state is missing".to_string()))?;

    if textures.is_empty() || tex_width.is_empty() || tex_height.is_empty() {
        return Err(VlcError::InvalidArg(
            "textures, tex_width, and tex_height must be non-empty".to_string(),
        ));
    }

    let pctx = pic
        .context
        .as_ref()
        .ok_or_else(|| VlcError::Generic("picture missing gst_mem_pic_context".to_string()))?;

    let egl_color_space = egl_color_space_from_vlc(interop.fmt_in.space)?;
    let egl_color_range = egl_color_range_from_vlc(interop.fmt_in.color_range)?;

    let attribs = build_dmabuf_egl_attribs(
        tex_width[0],
        tex_height[0],
        priv_data.drm_fourccs[0],
        pctx.dmabuf_fd,
        &pctx.video_meta,
        egl_color_space,
        egl_color_range,
    )?;

    let egl_image = backend.egl_create_image_khr(
        priv_data.egl_display,
        EGL_NO_CONTEXT,
        EGL_LINUX_DMA_BUF_EXT,
        &attribs,
    );

    if egl_image == EGL_NO_IMAGE {
        return Err(VlcError::Generic(
            "eglCreateImageKHR failed for EGL_LINUX_DMA_BUF_EXT".to_string(),
        ));
    }

    backend.gl_bind_texture(interop.tex_target, textures[0]);
    backend.gl_egl_image_target_texture_2d_oes(interop.tex_target, egl_image);
    egl_image_destroy(interop, backend, egl_image)?;

    Ok(())
}

/// Releases private interop resources (`Close`).
pub fn close(interop: &mut VlcGlInterop) {
    interop.priv_data = None;
}

/// Probes and initializes `GST_MEM` OpenGL/EGL DMA-BUF interop (`Open`).
pub fn open(interop: &mut VlcGlInterop, backend: &dyn GlEglBackend) -> VlcResult<()> {
    let vctx = interop
        .vctx
        .as_ref()
        .ok_or_else(|| VlcError::Generic("missing video context".to_string()))?;
    let dec_device = vctx
        .hold_device()
        .ok_or_else(|| VlcError::Generic("missing decoder device".to_string()))?;

    if dec_device.device_type != DecoderDeviceType::GstDecode {
        return Err(VlcError::Unsupported(
            "decoder device is not VLC_DECODER_DEVICE_GSTDECODE".to_string(),
        ));
    }

    let mut priv_data = Priv {
        egl_display: EGL_NO_DISPLAY,
        drm_fourccs: [0; 3],
    };

    match interop.fmt_in.i_chroma {
        c if c == VLC_CODEC_GST_MEM_OPAQUE => {
            interop.tex_count = 1;
            interop.texs[0] = VlcGlTexCfg {
                w: VlcRational::new(1, 1),
                h: VlcRational::new(1, 1),
                internal: GL_RGBA,
                format: GL_RGBA_FORMAT,
                tex_type: GL_UNSIGNED_BYTE,
            };
            priv_data.drm_fourccs[0] = DRM_FORMAT_NV12 as i32;
        }
        other => {
            return Err(VlcError::Unsupported(format!(
                "unsupported input chroma: {other}"
            )));
        }
    }

    // GL_OES_EGL_image_external is required for GL_TEXTURE_EXTERNAL_OES
    if !backend.has_gl_extension("GL_OES_EGL_image_external") {
        return Err(VlcError::Unsupported(
            "missing GL_OES_EGL_image_external extension".to_string(),
        ));
    }

    if !backend.has_egl_get_current_display() {
        return Err(VlcError::Generic(
            "eglGetCurrentDisplay symbol unavailable".to_string(),
        ));
    }

    let display = backend.egl_get_current_display();
    if display == EGL_NO_DISPLAY {
        return Err(VlcError::Generic("EGL_NO_DISPLAY".to_string()));
    }
    priv_data.egl_display = display;

    let eglexts = backend
        .egl_query_string(display, EGL_EXTENSIONS)
        .ok_or_else(|| VlcError::Generic("eglQueryString(EGL_EXTENSIONS) failed".to_string()))?;

    // EGL_EXT_image_dma_buf_import implies EGL_KHR_image_base
    if !vlc_gl_str_has_token(&eglexts, "EGL_EXT_image_dma_buf_import") {
        return Err(VlcError::Unsupported(
            "missing EGL_EXT_image_dma_buf_import extension".to_string(),
        ));
    }

    if !backend.has_egl_create_image_khr() {
        return Err(VlcError::Generic(
            "eglCreateImageKHR symbol unavailable".to_string(),
        ));
    }

    if !backend.has_egl_destroy_image_khr() {
        return Err(VlcError::Generic(
            "eglDestroyImageKHR symbol unavailable".to_string(),
        ));
    }

    if !backend.has_gl_egl_image_target_texture_2d_oes() {
        return Err(VlcError::Generic(
            "glEGLImageTargetTexture2DOES symbol unavailable".to_string(),
        ));
    }

    if !backend.has_gl_bind_texture() {
        return Err(VlcError::Generic(
            "glBindTexture symbol unavailable".to_string(),
        ));
    }

    // The pictures are uploaded upside-down
    video_format_transform_by(&mut interop.fmt_out, VideoTransform::VFlip);

    interop.tex_target = GL_TEXTURE_EXTERNAL_OES;
    interop.fmt_out.i_chroma = VLC_CODEC_RGBA;
    interop.fmt_out.space = VideoColorSpace::Undef;
    interop.priv_data = Some(priv_data);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        gl_exts: Vec<&'static str>,
        egl_display: EglDisplay,
        egl_exts: Option<String>,
        next_image_id: EglImageKhr,
        fail_create_image: bool,
        last_attribs: Option<Vec<i32>>,
        bound_calls: Vec<(u32, u32)>,
        targeted_calls: Vec<(u32, EglImageKhr)>,
        destroyed_images: Vec<EglImageKhr>,
    }

    impl Default for MockBackend {
        fn default() -> Self {
            Self {
                gl_exts: vec!["GL_OES_EGL_image_external"],
                egl_display: 0x1234,
                egl_exts: Some("EGL_KHR_image_base EGL_EXT_image_dma_buf_import".to_string()),
                next_image_id: 42,
                fail_create_image: false,
                last_attribs: None,
                bound_calls: Vec::new(),
                targeted_calls: Vec::new(),
                destroyed_images: Vec::new(),
            }
        }
    }

    impl GlEglBackend for MockBackend {
        fn has_gl_extension(&self, name: &str) -> bool {
            self.gl_exts.contains(&name)
        }

        fn egl_get_current_display(&self) -> EglDisplay {
            self.egl_display
        }

        fn egl_query_string(&self, display: EglDisplay, name: i32) -> Option<String> {
            if display == self.egl_display && name == EGL_EXTENSIONS {
                self.egl_exts.clone()
            } else {
                None
            }
        }

        fn egl_create_image_khr(
            &mut self,
            _display: EglDisplay,
            _context: usize,
            target: u32,
            attrib_list: &[i32],
        ) -> EglImageKhr {
            assert_eq!(target, EGL_LINUX_DMA_BUF_EXT);
            self.last_attribs = Some(attrib_list.to_vec());
            if self.fail_create_image {
                EGL_NO_IMAGE
            } else {
                self.next_image_id
            }
        }

        fn egl_destroy_image_khr(&mut self, _display: EglDisplay, image: EglImageKhr) {
            self.destroyed_images.push(image);
        }

        fn gl_bind_texture(&mut self, target: u32, texture: u32) {
            self.bound_calls.push((target, texture));
        }

        fn gl_egl_image_target_texture_2d_oes(&mut self, target: u32, image: EglImageKhr) {
            self.targeted_calls.push((target, image));
        }
    }

    fn make_valid_interop() -> VlcGlInterop {
        VlcGlInterop {
            vctx: Some(VlcVideoContext {
                device: Some(VlcDecoderDevice {
                    device_type: DecoderDeviceType::GstDecode,
                }),
            }),
            fmt_in: VideoFormat {
                i_chroma: VLC_CODEC_GST_MEM_OPAQUE,
                space: VideoColorSpace::Bt709,
                color_range: VideoColorRange::Limited,
                orientation: VideoOrientation::Normal,
            },
            fmt_out: VideoFormat {
                i_chroma: VLC_CODEC_GST_MEM_OPAQUE,
                space: VideoColorSpace::Bt709,
                color_range: VideoColorRange::Limited,
                orientation: VideoOrientation::Normal,
            },
            ..VlcGlInterop::default()
        }
    }

    #[test]
    fn open_and_close_configure_nv12_external_oes() {
        let mut interop = make_valid_interop();
        let backend = MockBackend::default();

        open(&mut interop, &backend).expect("open should succeed");

        assert_eq!(interop.tex_count, 1);
        assert_eq!(interop.tex_target, GL_TEXTURE_EXTERNAL_OES);
        assert_eq!(interop.fmt_out.i_chroma, VLC_CODEC_RGBA);
        assert_eq!(interop.fmt_out.space, VideoColorSpace::Undef);
        assert_eq!(interop.fmt_out.orientation, VideoOrientation::VFlipped);
        assert_eq!(interop.texs[0].internal, GL_RGBA);
        assert_eq!(interop.texs[0].format, GL_RGBA_FORMAT);
        assert_eq!(interop.texs[0].tex_type, GL_UNSIGNED_BYTE);
        assert_eq!(interop.texs[0].w, VlcRational::new(1, 1));
        assert_eq!(interop.texs[0].h, VlcRational::new(1, 1));

        let priv_data = interop.priv_data.as_ref().expect("priv_data set");
        assert_eq!(priv_data.drm_fourccs[0], DRM_FORMAT_NV12 as i32);
        assert_eq!(priv_data.egl_display, 0x1234);

        close(&mut interop);
        assert!(interop.priv_data.is_none());
    }

    #[test]
    fn open_rejects_invalid_device_and_missing_extensions() {
        let backend = MockBackend::default();

        let mut no_vctx = make_valid_interop();
        no_vctx.vctx = None;
        assert!(open(&mut no_vctx, &backend).is_err());

        let mut wrong_dev = make_valid_interop();
        wrong_dev.vctx = Some(VlcVideoContext {
            device: Some(VlcDecoderDevice {
                device_type: DecoderDeviceType::Other(99),
            }),
        });
        assert!(open(&mut wrong_dev, &backend).is_err());

        let mut interop = make_valid_interop();
        let no_gl_ext = MockBackend {
            gl_exts: vec![],
            ..MockBackend::default()
        };
        assert!(open(&mut interop, &no_gl_ext).is_err());

        let no_dmabuf_ext = MockBackend {
            egl_exts: Some("EGL_KHR_image_base EGL_EXT_image_dma_buf_import_extra".to_string()),
            ..MockBackend::default()
        };
        assert!(open(&mut interop, &no_dmabuf_ext).is_err());
    }

    #[test]
    fn egl_update_builds_dmabuf_attribs_and_binds_texture() {
        let mut interop = make_valid_interop();
        let mut backend = MockBackend::default();
        open(&mut interop, &backend).expect("open should succeed");

        let pic = Picture {
            context: Some(GstMemPicContext {
                dmabuf_fd: 17,
                video_meta: GstVideoMeta {
                    offset: [0, 1920 * 1080, 0, 0],
                    stride: [1920, 1920, 0, 0],
                },
            }),
        };

        egl_update(&interop, &mut backend, &[99], &[1920], &[1080], &pic, None)
            .expect("egl_update should succeed");

        assert_eq!(backend.bound_calls, vec![(GL_TEXTURE_EXTERNAL_OES, 99)]);
        assert_eq!(backend.targeted_calls, vec![(GL_TEXTURE_EXTERNAL_OES, 42)]);
        assert_eq!(backend.destroyed_images, vec![42]);

        let attribs = backend.last_attribs.expect("attribs captured");
        assert_eq!(attribs[0..4], [EGL_WIDTH, 1920, EGL_HEIGHT, 1080]);
        assert_eq!(
            attribs[4..6],
            [EGL_LINUX_DRM_FOURCC_EXT, DRM_FORMAT_NV12 as i32]
        );
        assert_eq!(
            attribs[6..12],
            [
                EGL_DMA_BUF_PLANE0_FD_EXT,
                17,
                EGL_DMA_BUF_PLANE0_OFFSET_EXT,
                0,
                EGL_DMA_BUF_PLANE0_PITCH_EXT,
                1920,
            ]
        );
        assert_eq!(
            attribs[26..31],
            [
                EGL_YUV_COLOR_SPACE_HINT_EXT,
                EGL_ITU_REC709_EXT,
                EGL_SAMPLE_RANGE_HINT_EXT,
                EGL_YUV_NARROW_RANGE_EXT,
                EGL_NONE,
            ]
        );
    }

    #[test]
    fn color_mapping_and_token_matching_behave_as_expected() {
        assert_eq!(
            egl_color_space_from_vlc(VideoColorSpace::Bt601),
            Ok(EGL_ITU_REC601_EXT)
        );
        assert_eq!(
            egl_color_space_from_vlc(VideoColorSpace::Bt2020),
            Ok(EGL_ITU_REC2020_EXT)
        );
        assert!(egl_color_space_from_vlc(VideoColorSpace::Undef).is_err());

        assert_eq!(
            egl_color_range_from_vlc(VideoColorRange::Full),
            Ok(EGL_YUV_FULL_RANGE_EXT)
        );
        assert_eq!(
            egl_color_range_from_vlc(VideoColorRange::Limited),
            Ok(EGL_YUV_NARROW_RANGE_EXT)
        );

        assert!(vlc_gl_str_has_token(
            "EGL_KHR_image_base EGL_EXT_image_dma_buf_import",
            "EGL_EXT_image_dma_buf_import"
        ));
        assert!(!vlc_gl_str_has_token(
            "EGL_EXT_image_dma_buf_import_modifiers",
            "EGL_EXT_image_dma_buf_import"
        ));
    }
}
