//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/filters.c`.
//!
//! Upstream provenance:
//! - Source path: `modules/video_output/opengl/filters.c` (and companion contracts
//!   from `filters.h`, `filter_priv.h`, `filter.c`, `gl_api.h`, `gl_common.h`,
//!   `gl_util.h`, `importer_priv.h`, and `include/vlc_opengl_filter.h`)
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - Copyright (C) 2020 Videolabs
//! - Authors: Alexandre Janniaux <ajanni@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::prelude::*;

// ============================================================================
// Constants (OpenGL enums, VLC video & picture constants)
// ============================================================================

/// Maximum number of planes per picture (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// FourCC for 32-bit RGBA (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// Ancillary ID for Dolby Vision RPU metadata (`VLC_ANCILLARY_ID_DOVI`).
pub const VLC_ANCILLARY_ID_DOVI: VlcFourcc = VlcFourcc::from_bytes(*b"DoVi");

/// 2x3 identity affine matrix in column-major order (`MATRIX2x3_IDENTITY`).
pub const MATRIX2X3_IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

pub const GL_NO_ERROR: u32 = 0;
pub const GL_TEXTURE_2D: u32 = 0x0DE1;
pub const GL_RGBA: u32 = 0x1908;
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;
pub const GL_NEAREST: u32 = 0x2600;
pub const GL_LINEAR: u32 = 0x2601;
pub const GL_RGBA8: u32 = 0x8058;
pub const GL_CLAMP_TO_EDGE: u32 = 0x812F;
pub const GL_MAJOR_VERSION: u32 = 0x821B;
pub const GL_DRAW_FRAMEBUFFER_BINDING: u32 = 0x8CA6;
pub const GL_RENDERBUFFER_BINDING: u32 = 0x8CA7;
pub const GL_READ_FRAMEBUFFER: u32 = 0x8CA8;
pub const GL_DRAW_FRAMEBUFFER: u32 = 0x8CA9;
pub const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;
pub const GL_FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
pub const GL_FRAMEBUFFER: u32 = 0x8D40;
pub const GL_RENDERBUFFER: u32 = 0x8D41;
pub const GL_COLOR_BUFFER_BIT: u32 = 0x0000_4000;

// ============================================================================
// Video format, orientation, stereoscopy, and Dolby Vision metadata
// ============================================================================

/// Picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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
}

/// Multiview / stereoscopic layout of a video picture (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoMultiviewMode {
    #[default]
    Multiview2D = 0,
    StereoSbs = 1,
    StereoTb = 2,
    StereoRow = 3,
    StereoCol = 4,
    StereoFrame = 5,
    StereoCheckerboard = 6,
}

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

/// Stereoscopic display mode (`vlc_stereoscopic_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum VideoStereoOutput {
    #[default]
    Auto = 0,
    Stereo = 1,
    LeftOnly = 2,
    RightOnly = 3,
    SideBySide = 4,
}

impl VideoStereoOutput {
    pub fn from_integer(val: i64) -> Self {
        match val {
            1 => Self::Stereo,
            2 => Self::LeftOnly,
            3 => Self::RightOnly,
            4 => Self::SideBySide,
            _ => Self::Auto,
        }
    }
}

/// Dolby Vision reshape curve (`struct vlc_dovi_reshape_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDoviReshape {
    pub num_pivots: u8,
    pub pivots: [u16; 9],
    pub mapping_idc: [u8; 8],
    pub poly_order: [u8; 8],
    pub poly_coef: [[i64; 3]; 8],
    pub mmr_order: [u8; 8],
    pub mmr_constant: [i64; 8],
    pub mmr_coef: [[[i64; 7]; 3]; 8],
}

impl Default for VlcDoviReshape {
    fn default() -> Self {
        Self {
            num_pivots: 0,
            pivots: [0; 9],
            mapping_idc: [0; 8],
            poly_order: [0; 8],
            poly_coef: [[0; 3]; 8],
            mmr_order: [0; 8],
            mmr_constant: [0; 8],
            mmr_coef: [[[0; 7]; 3]; 8],
        }
    }
}

/// Dolby Vision NLQ parameters (`struct vlc_dovi_nlq_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcDoviNlq {
    pub offset_depth: u8,
    pub offset: u16,
    pub hdr_in_max: u64,
    pub dz_slope: u64,
    pub dz_threshold: u64,
}

/// Dolby Vision metadata (`vlc_video_dovi_metadata_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVideoDoviMetadata {
    pub coef_log2_denom: u8,
    pub bl_bit_depth: u8,
    pub el_bit_depth: u8,
    pub nlq_method_idc: i32,
    pub nonlinear_offset: [f32; 3],
    pub nonlinear_matrix: [f32; 9],
    pub linear_matrix: [f32; 9],
    pub source_min_pq: u16,
    pub source_max_pq: u16,
    pub curves: [VlcDoviReshape; 3],
    pub nlq: [VlcDoviNlq; 3],
}

impl Default for VlcVideoDoviMetadata {
    fn default() -> Self {
        Self {
            coef_log2_denom: 0,
            bl_bit_depth: 0,
            el_bit_depth: 0,
            nlq_method_idc: -1,
            nonlinear_offset: [0.0; 3],
            nonlinear_matrix: [0.0; 9],
            linear_matrix: [0.0; 9],
            source_min_pq: 0,
            source_max_pq: 0,
            curves: Default::default(),
            nlq: Default::default(),
        }
    }
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub orientation: VideoOrientation,
    pub multiview_mode: VideoMultiviewMode,
    pub b_multiview_right_eye_first: bool,
    pub projection_mode: VideoProjectionMode,
    pub i_cubemap_padding: u32,
}

impl VideoFormat {
    /// Initialize a `VideoFormat` with the given chroma (`video_format_Init`).
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            i_chroma: chroma,
            ..Self::default()
        }
    }
}

/// Picture input passed to `vlc_gl_filters_UpdatePicture` (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPicture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub dovi_rpu: Option<VlcVideoDoviMetadata>,
}

impl VlcPicture {
    pub fn new(format: VideoFormat, date: VlcTick) -> Self {
        Self {
            format,
            date,
            dovi_rpu: None,
        }
    }
}

// ============================================================================
// OpenGL Picture, Format, Metadata, and Config Types
// ============================================================================

/// Texture / filter output dimensions (`struct vlc_gl_tex_size`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlTexSize {
    pub width: u32,
    pub height: u32,
}

/// OpenGL picture state (`struct vlc_gl_picture`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlPicture {
    pub textures: [u32; PICTURE_PLANE_MAX],
    pub mtx: [f32; 6],
    pub mtx_has_changed: bool,
}

impl Default for VlcGlPicture {
    fn default() -> Self {
        Self {
            textures: [0; PICTURE_PLANE_MAX],
            mtx: MATRIX2X3_IDENTITY,
            mtx_has_changed: true,
        }
    }
}

impl VlcGlPicture {
    /// Transform picture coordinates into texture coordinates (`vlc_gl_picture_ToTexCoords`).
    pub fn to_tex_coords(&self, pic_coords: &[[f32; 2]]) -> Vec<[f32; 2]> {
        let m = &self.mtx;
        pic_coords
            .iter()
            .map(|&[x, y]| {
                [
                    m[0] * x + m[2] * y + m[4],
                    m[1] * x + m[3] * y + m[5],
                ]
            })
            .collect()
    }
}

/// Per-picture metadata supplied to each filter's draw callback (`struct vlc_gl_input_meta`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlInputMeta {
    pub pts: VlcTick,
    pub plane: u32,
    pub dovi_rpu: Option<VlcVideoDoviMetadata>,
    pub orientation: VideoOrientation,
}

impl Default for VlcGlInputMeta {
    fn default() -> Self {
        Self {
            pts: VLC_TICK_INVALID,
            plane: 0,
            dovi_rpu: None,
            orientation: VideoOrientation::NORMAL,
        }
    }
}

/// Format of an OpenGL picture (`struct vlc_gl_format`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcGlFormat {
    pub fmt: VideoFormat,
    pub tex_target: u32,
    pub tex_count: u32,
    pub tex_widths: [i32; PICTURE_PLANE_MAX],
    pub tex_heights: [i32; PICTURE_PLANE_MAX],
    pub formats: [u32; PICTURE_PLANE_MAX],
    pub half_float: bool,
}

impl Default for VlcGlFormat {
    fn default() -> Self {
        Self {
            fmt: VideoFormat::default(),
            tex_target: GL_TEXTURE_2D,
            tex_count: 0,
            tex_widths: [0; PICTURE_PLANE_MAX],
            tex_heights: [0; PICTURE_PLANE_MAX],
            formats: [0; PICTURE_PLANE_MAX],
            half_float: false,
        }
    }
}

/// Filter capability/configuration flags (`filter->config`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlFilterConfig {
    pub filter_planes: bool,
    pub blend: bool,
    pub msaa_level: u32,
    pub flat_output: bool,
}

/// Module option chain (`config_chain_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ConfigChain {
    pub options: HashMap<String, VlcValue>,
}

impl ConfigChain {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_option(mut self, key: impl Into<String>, value: VlcValue) -> Self {
        self.options.insert(key.into(), value);
        self
    }

    pub fn get(&self, key: &str) -> Option<&VlcValue> {
        self.options.get(key)
    }
}

/// Output viewport (`struct vlc_gl_filters_viewport`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlFiltersViewport {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

// ============================================================================
// OpenGL VTable & API Abstraction
// ============================================================================

/// Safe Rust OpenGL operations table mirroring `opengl_vtable_t` and `vlc_gl_extension_vt`.
pub trait VlcGlOps {
    fn get_integerv(&mut self, pname: u32) -> i32;
    fn get_error(&mut self) -> u32;
    fn bind_framebuffer(&mut self, target: u32, framebuffer: u32);
    fn bind_renderbuffer(&mut self, target: u32, renderbuffer: u32);
    fn gen_framebuffers(&mut self, count: usize) -> Vec<u32>;
    fn delete_framebuffers(&mut self, framebuffers: &[u32]);
    fn gen_textures(&mut self, count: usize) -> Vec<u32>;
    fn delete_textures(&mut self, textures: &[u32]);
    fn bind_texture(&mut self, target: u32, texture: u32);
    fn tex_image_2d(
        &mut self,
        target: u32,
        level: i32,
        internalformat: i32,
        width: i32,
        height: i32,
        border: i32,
        format: u32,
        ty: u32,
    );
    fn tex_parameter_i(&mut self, target: u32, pname: u32, param: i32);
    fn framebuffer_texture_2d(
        &mut self,
        target: u32,
        attachment: u32,
        textarget: u32,
        texture: u32,
        level: i32,
    );
    fn gen_renderbuffers(&mut self, count: usize) -> Vec<u32>;
    fn delete_renderbuffers(&mut self, renderbuffers: &[u32]);
    fn renderbuffer_storage_multisample(
        &mut self,
        target: u32,
        samples: i32,
        internalformat: u32,
        width: i32,
        height: i32,
    );
    fn framebuffer_renderbuffer(
        &mut self,
        target: u32,
        attachment: u32,
        renderbuffertarget: u32,
        renderbuffer: u32,
    );
    fn check_framebuffer_status(&mut self, target: u32) -> u32;
    fn viewport(&mut self, x: i32, y: i32, width: i32, height: i32);
    #[allow(clippy::too_many_arguments)]
    fn blit_framebuffer(
        &mut self,
        src_x0: i32,
        src_y0: i32,
        src_x1: i32,
        src_y1: i32,
        dst_x0: i32,
        dst_y0: i32,
        dst_x1: i32,
        dst_y1: i32,
        mask: u32,
        filter: u32,
    );
}

impl<T: VlcGlOps> VlcGlOps for Rc<RefCell<T>> {
    fn get_integerv(&mut self, pname: u32) -> i32 {
        self.borrow_mut().get_integerv(pname)
    }

    fn get_error(&mut self) -> u32 {
        self.borrow_mut().get_error()
    }

    fn bind_framebuffer(&mut self, target: u32, framebuffer: u32) {
        self.borrow_mut().bind_framebuffer(target, framebuffer);
    }

    fn bind_renderbuffer(&mut self, target: u32, renderbuffer: u32) {
        self.borrow_mut().bind_renderbuffer(target, renderbuffer);
    }

    fn gen_framebuffers(&mut self, count: usize) -> Vec<u32> {
        self.borrow_mut().gen_framebuffers(count)
    }

    fn delete_framebuffers(&mut self, framebuffers: &[u32]) {
        self.borrow_mut().delete_framebuffers(framebuffers);
    }

    fn gen_textures(&mut self, count: usize) -> Vec<u32> {
        self.borrow_mut().gen_textures(count)
    }

    fn delete_textures(&mut self, textures: &[u32]) {
        self.borrow_mut().delete_textures(textures);
    }

    fn bind_texture(&mut self, target: u32, texture: u32) {
        self.borrow_mut().bind_texture(target, texture);
    }

    fn tex_image_2d(
        &mut self,
        target: u32,
        level: i32,
        internalformat: i32,
        width: i32,
        height: i32,
        border: i32,
        format: u32,
        ty: u32,
    ) {
        self.borrow_mut().tex_image_2d(
            target,
            level,
            internalformat,
            width,
            height,
            border,
            format,
            ty,
        );
    }

    fn tex_parameter_i(&mut self, target: u32, pname: u32, param: i32) {
        self.borrow_mut().tex_parameter_i(target, pname, param);
    }

    fn framebuffer_texture_2d(
        &mut self,
        target: u32,
        attachment: u32,
        textarget: u32,
        texture: u32,
        level: i32,
    ) {
        self.borrow_mut()
            .framebuffer_texture_2d(target, attachment, textarget, texture, level);
    }

    fn gen_renderbuffers(&mut self, count: usize) -> Vec<u32> {
        self.borrow_mut().gen_renderbuffers(count)
    }

    fn delete_renderbuffers(&mut self, renderbuffers: &[u32]) {
        self.borrow_mut().delete_renderbuffers(renderbuffers);
    }

    fn renderbuffer_storage_multisample(
        &mut self,
        target: u32,
        samples: i32,
        internalformat: u32,
        width: i32,
        height: i32,
    ) {
        self.borrow_mut().renderbuffer_storage_multisample(
            target,
            samples,
            internalformat,
            width,
            height,
        );
    }

    fn framebuffer_renderbuffer(
        &mut self,
        target: u32,
        attachment: u32,
        renderbuffertarget: u32,
        renderbuffer: u32,
    ) {
        self.borrow_mut().framebuffer_renderbuffer(
            target,
            attachment,
            renderbuffertarget,
            renderbuffer,
        );
    }

    fn check_framebuffer_status(&mut self, target: u32) -> u32 {
        self.borrow_mut().check_framebuffer_status(target)
    }

    fn viewport(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.borrow_mut().viewport(x, y, width, height);
    }

    fn blit_framebuffer(
        &mut self,
        src_x0: i32,
        src_y0: i32,
        src_x1: i32,
        src_y1: i32,
        dst_x0: i32,
        dst_y0: i32,
        dst_x1: i32,
        dst_y1: i32,
        mask: u32,
        filter: u32,
    ) {
        self.borrow_mut().blit_framebuffer(
            src_x0, src_y0, src_x1, src_y1, dst_x0, dst_y0, dst_x1, dst_y1, mask, filter,
        );
    }
}

/// OpenGL API state (`struct vlc_gl_api`).
pub struct VlcGlApi {
    pub vt: Box<dyn VlcGlOps>,
    pub glsl_version: i32,
    pub is_gles: bool,
    pub supports_multisample: bool,
    pub supports_sampler3d: bool,
}

impl VlcGlApi {
    pub fn new(vt: Box<dyn VlcGlOps>) -> Self {
        Self {
            vt,
            glsl_version: 120,
            is_gles: false,
            supports_multisample: true,
            supports_sampler3d: true,
        }
    }
}

/// Query OpenGL major version, draining any errors (`vlc_gl_GetVersionMajor`).
///
/// If querying `GL_MAJOR_VERSION` raises an error (e.g. OpenGL / GLES 2),
/// drains all pending errors and returns `2`.
pub fn vlc_gl_get_version_major(vt: &mut dyn VlcGlOps) -> u32 {
    let raw = vt.get_integerv(GL_MAJOR_VERSION);
    let mut error = vt.get_error();
    let version = if error != GL_NO_ERROR {
        2
    } else {
        raw.max(0) as u32
    };
    while error != GL_NO_ERROR {
        error = vt.get_error();
    }
    version
}

fn gl_assert_no_error(vt: &mut dyn VlcGlOps) -> VlcResult<()> {
    let err = vt.get_error();
    if err == GL_NO_ERROR {
        Ok(())
    } else {
        Err(VlcError::Generic(format!("OpenGL error 0x{err:04x}")))
    }
}

// ============================================================================
// Interop, Importer, and Sampler abstractions
// ============================================================================

/// Interop descriptor (`struct vlc_gl_interop`).
#[derive(Debug, Clone)]
pub struct VlcGlInterop {
    pub fmt_out: VideoFormat,
    pub glfmt: VlcGlFormat,
}

impl VlcGlInterop {
    pub fn new(fmt_out: VideoFormat) -> Self {
        let mut glfmt = VlcGlFormat::default();
        glfmt.fmt = fmt_out.clone();
        glfmt.tex_target = GL_TEXTURE_2D;
        glfmt.tex_count = 1;
        glfmt.tex_widths[0] = fmt_out.i_visible_width as i32;
        glfmt.tex_heights[0] = fmt_out.i_visible_height as i32;
        Self { fmt_out, glfmt }
    }
}

/// Importer state (`struct vlc_gl_importer`).
#[derive(Debug, Clone)]
pub struct VlcGlImporter {
    pub glfmt: VlcGlFormat,
    pub pic: VlcGlPicture,
    pub stereo_mode: VideoStereoOutput,
    pub update_count: u64,
}

impl VlcGlImporter {
    pub fn new(interop: &VlcGlInterop) -> Self {
        Self {
            glfmt: interop.glfmt.clone(),
            pic: VlcGlPicture::default(),
            stereo_mode: VideoStereoOutput::Auto,
            update_count: 0,
        }
    }

    pub fn update(&mut self, _picture: &VlcPicture) -> VlcResult<()> {
        self.pic.mtx_has_changed = self.update_count == 0;
        self.update_count += 1;
        Ok(())
    }

    pub fn set_stereo_mode(&mut self, mode: VideoStereoOutput) {
        self.stereo_mode = mode;
    }
}

/// Texture sampler descriptor (`struct vlc_gl_sampler`).
#[derive(Debug, Clone)]
pub struct VlcGlSampler {
    pub glfmt: VlcGlFormat,
    pub expose_planes: bool,
}

impl VlcGlSampler {
    pub fn new(glfmt: VlcGlFormat, expose_planes: bool) -> Self {
        Self {
            glfmt,
            expose_planes,
        }
    }
}

// ============================================================================
// Filter Traits, Registry, and Private State
// ============================================================================

/// Opaque identifier for a filter owned by `VlcGlFilters`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct FilterId(pub u64);

/// Operations implemented by each OpenGL filter module (`struct vlc_gl_filter_ops`).
pub trait VlcGlFilterOps {
    /// Draw the filter output to the currently bound framebuffer.
    fn draw(
        &mut self,
        pic: Option<&VlcGlPicture>,
        meta: &VlcGlInputMeta,
        glfmt_in: &VlcGlFormat,
        size_out: VlcGlTexSize,
    ) -> VlcResult<()>;

    /// Free filter resources (`ops->close`).
    fn close(&mut self) {}

    /// Whether this filter implements `request_output_size`.
    fn supports_request_output_size(&self) -> bool {
        false
    }

    /// Adapt the filter output size and optionally suggest an optimal input size.
    fn request_output_size(
        &mut self,
        _size_out: &mut VlcGlTexSize,
        _optimal_in: &mut VlcGlTexSize,
    ) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "filter does not implement request_output_size".into(),
        ))
    }

    /// Notify the filter that its input size has changed (`ops->on_input_size_change`).
    fn on_input_size_change(&mut self, _size: VlcGlTexSize) {}
}

/// Output returned when opening a filter module (`vlc_gl_filter_open_fn`).
pub struct OpenedGlFilter {
    pub config: VlcGlFilterConfig,
    pub ops: Box<dyn VlcGlFilterOps>,
}

/// Factory function signature for instantiating an OpenGL filter module.
pub type FilterOpenFn = Box<
    dyn Fn(
        Option<&ConfigChain>,
        &VlcGlSampler,
        &mut VlcGlTexSize,
    ) -> VlcResult<OpenedGlFilter>,
>;

/// Registry of `"opengl filter"` modules available to `VlcGlFilters`.
pub struct VlcGlFilterRegistry {
    modules: HashMap<String, FilterOpenFn>,
}

impl Default for VlcGlFilterRegistry {
    fn default() -> Self {
        Self::with_builtin_draw()
    }
}

impl VlcGlFilterRegistry {
    /// Create an empty registry without built-in filters.
    pub fn empty() -> Self {
        Self {
            modules: HashMap::new(),
        }
    }

    /// Create a registry pre-populated with the standard `"draw"` passthrough filter.
    pub fn with_builtin_draw() -> Self {
        let mut reg = Self::empty();
        reg.register("draw", |_config, _sampler, _size_out| {
            Ok(OpenedGlFilter {
                config: VlcGlFilterConfig::default(),
                ops: Box::new(BuiltinDrawFilter),
            })
        });
        reg
    }

    /// Register or replace an `"opengl filter"` module factory by name.
    pub fn register<F>(&mut self, name: impl Into<String>, factory: F)
    where
        F: Fn(
                Option<&ConfigChain>,
                &VlcGlSampler,
                &mut VlcGlTexSize,
            ) -> VlcResult<OpenedGlFilter>
            + 'static,
    {
        self.modules.insert(name.into(), Box::new(factory));
    }

    fn load_module(
        &self,
        name: &str,
        config: Option<&ConfigChain>,
        sampler: &VlcGlSampler,
        size_out: &mut VlcGlTexSize,
    ) -> VlcResult<OpenedGlFilter> {
        let open_fn = self.modules.get(name).ok_or_else(|| {
            VlcError::NotFound(format!("Could not load OpenGL filter '{name}'"))
        })?;
        open_fn(config, sampler, size_out)
    }
}

struct BuiltinDrawFilter;

impl VlcGlFilterOps for BuiltinDrawFilter {
    fn draw(
        &mut self,
        _pic: Option<&VlcGlPicture>,
        _meta: &VlcGlInputMeta,
        _glfmt_in: &VlcGlFormat,
        _size_out: VlcGlTexSize,
    ) -> VlcResult<()> {
        Ok(())
    }
}

/// Public OpenGL filter state (`struct vlc_gl_filter`).
pub struct VlcGlFilter {
    pub id: FilterId,
    pub name: String,
    pub config: VlcGlFilterConfig,
    pub sampler: Option<VlcGlSampler>,
    pub ops: Option<Box<dyn VlcGlFilterOps>>,
}

/// Private OpenGL filter node state (`struct vlc_gl_filter_priv`).
struct VlcGlFilterPriv {
    filter: VlcGlFilter,
    size_out: VlcGlTexSize,
    size_default: VlcGlTexSize,
    glfmt_in: VlcGlFormat,
    plane_count: u32,
    plane_widths: [i32; PICTURE_PLANE_MAX],
    plane_heights: [i32; PICTURE_PLANE_MAX],
    framebuffers_out: [u32; PICTURE_PLANE_MAX],
    textures_out: [u32; PICTURE_PLANE_MAX],
    tex_widths: [i32; PICTURE_PLANE_MAX],
    tex_heights: [i32; PICTURE_PLANE_MAX],
    tex_count: u32,
    framebuffer_msaa: u32,
    renderbuffer_msaa: u32,
    has_msaa_allocated: bool,
    blend_subfilters: Vec<VlcGlFilterPriv>,
    has_picture: bool,
}

impl VlcGlFilterPriv {
    fn new(id: FilterId, name: String) -> Self {
        Self {
            filter: VlcGlFilter {
                id,
                name,
                config: VlcGlFilterConfig::default(),
                sampler: None,
                ops: None,
            },
            size_out: VlcGlTexSize::default(),
            size_default: VlcGlTexSize::default(),
            glfmt_in: VlcGlFormat::default(),
            plane_count: 0,
            plane_widths: [0; PICTURE_PLANE_MAX],
            plane_heights: [0; PICTURE_PLANE_MAX],
            framebuffers_out: [0; PICTURE_PLANE_MAX],
            textures_out: [0; PICTURE_PLANE_MAX],
            tex_widths: [0; PICTURE_PLANE_MAX],
            tex_heights: [0; PICTURE_PLANE_MAX],
            tex_count: 0,
            framebuffer_msaa: 0,
            renderbuffer_msaa: 0,
            has_msaa_allocated: false,
            blend_subfilters: Vec::new(),
            has_picture: false,
        }
    }

    fn init_plane_sizes(&mut self) {
        if self.filter.config.filter_planes {
            let glfmt = &self.glfmt_in;
            self.plane_count = glfmt.tex_count;
            let w0 = glfmt.tex_widths[0].max(1);
            let h0 = glfmt.tex_heights[0].max(1);
            for i in 0..glfmt.tex_count as usize {
                self.plane_widths[i] =
                    (self.size_out.width as i64 * glfmt.tex_widths[i] as i64 / w0 as i64) as i32;
                self.plane_heights[i] =
                    (self.size_out.height as i64 * glfmt.tex_heights[i] as i64 / h0 as i64) as i32;
            }
        } else {
            self.plane_count = 1;
            self.plane_widths[0] = self.size_out.width as i32;
            self.plane_heights[0] = self.size_out.height as i32;
        }
    }

    fn delete_framebuffers_out(&mut self, vt: &mut dyn VlcGlOps) {
        let count = self.tex_count as usize;
        if count > 0 {
            vt.delete_framebuffers(&self.framebuffers_out[..count]);
            vt.delete_textures(&self.textures_out[..count]);
            self.framebuffers_out[..count].fill(0);
            self.textures_out[..count].fill(0);
            self.tex_count = 0;
        }
    }

    fn delete_framebuffer_msaa(&mut self, vt: &mut dyn VlcGlOps) {
        if self.has_msaa_allocated {
            vt.delete_framebuffers(&[self.framebuffer_msaa]);
            vt.delete_renderbuffers(&[self.renderbuffer_msaa]);
            self.framebuffer_msaa = 0;
            self.renderbuffer_msaa = 0;
            self.has_msaa_allocated = false;
        }
    }

    fn delete(&mut self, vt: &mut dyn VlcGlOps) {
        if let Some(ops) = self.filter.ops.as_mut() {
            ops.close();
        }
        self.filter.ops = None;
        self.filter.sampler = None;

        for sub in &mut self.blend_subfilters {
            sub.delete(vt);
        }
        self.blend_subfilters.clear();

        if self.tex_count > 0 {
            self.delete_framebuffers_out(vt);
        }
        if self.has_msaa_allocated {
            self.delete_framebuffer_msaa(vt);
        }
    }

    fn init_plane(&self, vt: &mut dyn VlcGlOps, plane: usize) -> VlcResult<()> {
        let framebuffer = self.framebuffers_out[plane];
        let texture = self.textures_out[plane];
        let width = self.tex_widths[plane];
        let height = self.tex_heights[plane];

        vt.bind_texture(GL_TEXTURE_2D, texture);
        vt.tex_image_2d(
            GL_TEXTURE_2D,
            0,
            GL_RGBA as i32,
            width,
            height,
            0,
            GL_RGBA,
            GL_UNSIGNED_BYTE,
        );
        vt.tex_parameter_i(GL_TEXTURE_2D, 0x2801 /* GL_TEXTURE_MIN_FILTER */, GL_LINEAR as i32);
        vt.tex_parameter_i(GL_TEXTURE_2D, 0x2800 /* GL_TEXTURE_MAG_FILTER */, GL_LINEAR as i32);
        vt.tex_parameter_i(GL_TEXTURE_2D, 0x2802 /* GL_TEXTURE_WRAP_S */, GL_CLAMP_TO_EDGE as i32);
        vt.tex_parameter_i(GL_TEXTURE_2D, 0x2803 /* GL_TEXTURE_WRAP_T */, GL_CLAMP_TO_EDGE as i32);

        vt.bind_framebuffer(GL_FRAMEBUFFER, framebuffer);
        vt.framebuffer_texture_2d(
            GL_FRAMEBUFFER,
            GL_COLOR_ATTACHMENT0,
            GL_TEXTURE_2D,
            texture,
            0,
        );

        let status = vt.check_framebuffer_status(GL_FRAMEBUFFER);
        if status != GL_FRAMEBUFFER_COMPLETE {
            return Err(VlcError::Generic(format!(
                "incomplete output framebuffer (status=0x{status:04x})"
            )));
        }
        Ok(())
    }

    fn init_framebuffers_out(&mut self, vt: &mut dyn VlcGlOps) -> VlcResult<()> {
        if self.size_out.width == 0 || self.size_out.height == 0 {
            return Err(VlcError::InvalidArg(
                "filter output size must be non-zero".into(),
            ));
        }
        if self.tex_count != 0 {
            return Err(VlcError::InvalidArg(
                "output framebuffers already initialized".into(),
            ));
        }

        let count = if self.filter.config.filter_planes {
            self.glfmt_in.tex_count as usize
        } else {
            1
        };
        if count == 0 || count > PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "invalid texture count {count}"
            )));
        }

        let fbs = vt.gen_framebuffers(count);
        let texs = vt.gen_textures(count);
        if fbs.len() != count || texs.len() != count {
            return Err(VlcError::Generic(
                "OpenGL backend returned fewer framebuffers/textures than requested".into(),
            ));
        }

        self.tex_count = count as u32;
        self.framebuffers_out[..count].copy_from_slice(&fbs);
        self.textures_out[..count].copy_from_slice(&texs);
        self.tex_widths[..count].copy_from_slice(&self.plane_widths[..count]);
        self.tex_heights[..count].copy_from_slice(&self.plane_heights[..count]);

        for i in 0..count {
            if let Err(e) = self.init_plane(vt, i) {
                self.delete_framebuffers_out(vt);
                return Err(e);
            }
        }
        Ok(())
    }

    fn init_framebuffer_msaa(&mut self, vt: &mut dyn VlcGlOps, msaa_level: u32) -> VlcResult<()> {
        if msaa_level == 0 || self.size_out.width == 0 || self.size_out.height == 0 {
            return Err(VlcError::InvalidArg(
                "MSAA initialization requires non-zero level and output size".into(),
            ));
        }

        let rbs = vt.gen_renderbuffers(1);
        let fbs = vt.gen_framebuffers(1);
        if rbs.is_empty() || fbs.is_empty() {
            return Err(VlcError::Generic(
                "failed to allocate MSAA renderbuffer/framebuffer".into(),
            ));
        }
        self.renderbuffer_msaa = rbs[0];
        self.framebuffer_msaa = fbs[0];
        self.has_msaa_allocated = true;

        vt.bind_renderbuffer(GL_RENDERBUFFER, self.renderbuffer_msaa);
        vt.renderbuffer_storage_multisample(
            GL_RENDERBUFFER,
            msaa_level as i32,
            GL_RGBA8,
            self.size_out.width as i32,
            self.size_out.height as i32,
        );

        vt.bind_framebuffer(GL_FRAMEBUFFER, self.framebuffer_msaa);
        vt.framebuffer_renderbuffer(
            GL_FRAMEBUFFER,
            GL_COLOR_ATTACHMENT0,
            GL_RENDERBUFFER,
            self.renderbuffer_msaa,
        );

        let status = vt.check_framebuffer_status(GL_FRAMEBUFFER);
        if status != GL_FRAMEBUFFER_COMPLETE {
            self.delete_framebuffer_msaa(vt);
            return Err(VlcError::Generic(format!(
                "incomplete MSAA framebuffer (status=0x{status:04x})"
            )));
        }
        Ok(())
    }

    fn init_framebuffers(&mut self, vt: &mut dyn VlcGlOps, has_out: bool) -> VlcResult<()> {
        let msaa_level = self.filter.config.msaa_level;
        if msaa_level != 0 {
            self.init_framebuffer_msaa(vt, msaa_level)?;
        }

        if has_out {
            if let Err(e) = self.init_framebuffers_out(vt) {
                self.delete_framebuffer_msaa(vt);
                return Err(e);
            }
        }
        Ok(())
    }

    fn apply_output_size(&mut self, vt: &mut dyn VlcGlOps) -> VlcResult<()> {
        self.init_plane_sizes();
        gl_assert_no_error(vt)?;

        let msaa_level = self.filter.config.msaa_level;
        if msaa_level != 0 {
            vt.bind_renderbuffer(GL_RENDERBUFFER, self.renderbuffer_msaa);
            vt.renderbuffer_storage_multisample(
                GL_RENDERBUFFER,
                msaa_level as i32,
                GL_RGBA8,
                self.size_out.width as i32,
                self.size_out.height as i32,
            );
        }

        let count = self.tex_count as usize;
        if count > 0 {
            self.tex_widths[..count].copy_from_slice(&self.plane_widths[..count]);
            self.tex_heights[..count].copy_from_slice(&self.plane_heights[..count]);
            for plane in 0..count {
                vt.bind_texture(GL_TEXTURE_2D, self.textures_out[plane]);
                vt.tex_image_2d(
                    GL_TEXTURE_2D,
                    0,
                    GL_RGBA as i32,
                    self.tex_widths[plane],
                    self.tex_heights[plane],
                    0,
                    GL_RGBA,
                    GL_UNSIGNED_BYTE,
                );
            }
        }

        gl_assert_no_error(vt)
    }
}

// ============================================================================
// VlcGlFilters (the filter chain)
// ============================================================================

#[derive(Debug, Clone, Default)]
struct LastPictureState {
    pts: VlcTick,
    dovi_rpu: Option<VlcVideoDoviMetadata>,
}

/// OpenGL filter chain (`struct vlc_gl_filters`).
///
/// Stores non-blend filters sequentially; each non-blend filter owns a list
/// of associated blend subfilters that draw onto the same framebuffer.
pub struct VlcGlFilters {
    api: VlcGlApi,
    interop: VlcGlInterop,
    importer: VlcGlImporter,
    registry: VlcGlFilterRegistry,
    list: Vec<VlcGlFilterPriv>,
    viewport: VlcGlFiltersViewport,
    pic: LastPictureState,
    can_blit: bool,
    draw_framebuffer_target: u32,
    orientation: VideoOrientation,
    stereo_mode: VideoStereoOutput,
    next_filter_id: u64,
}

impl Drop for VlcGlFilters {
    fn drop(&mut self) {
        let vt: &mut dyn VlcGlOps = &mut *self.api.vt;
        for priv_filter in &mut self.list {
            priv_filter.delete(vt);
        }
        self.list.clear();
    }
}

impl VlcGlFilters {
    /// Create a new OpenGL filter chain (`vlc_gl_filters_New`).
    pub fn new(
        mut api: VlcGlApi,
        interop: VlcGlInterop,
        orientation: VideoOrientation,
        registry: VlcGlFilterRegistry,
    ) -> Self {
        let importer = VlcGlImporter::new(&interop);
        let can_blit = vlc_gl_get_version_major(&mut *api.vt) >= 3;
        let draw_framebuffer_target = if can_blit {
            GL_DRAW_FRAMEBUFFER
        } else {
            GL_FRAMEBUFFER
        };

        Self {
            api,
            interop,
            importer,
            registry,
            list: Vec::new(),
            viewport: VlcGlFiltersViewport::default(),
            pic: LastPictureState {
                pts: VLC_TICK_INVALID,
                dovi_rpu: None,
            },
            can_blit,
            draw_framebuffer_target,
            orientation,
            stereo_mode: VideoStereoOutput::Auto,
            next_filter_id: 1,
        }
    }

    /// Set the inherited stereoscopic mode (`var_InheritInteger(filter, "video-stereo-mode")`).
    pub fn set_inherited_stereo_mode(&mut self, mode: VideoStereoOutput) {
        self.stereo_mode = mode;
    }

    /// Whether `glBlitFramebuffer` / MSAA resolve is available.
    pub fn can_blit(&self) -> bool {
        self.can_blit
    }

    /// Target used for `glBindFramebuffer` when drawing (`GL_DRAW_FRAMEBUFFER` or `GL_FRAMEBUFFER`).
    pub fn draw_framebuffer_target(&self) -> u32 {
        self.draw_framebuffer_target
    }

    /// Current viewport setting.
    pub fn viewport(&self) -> VlcGlFiltersViewport {
        self.viewport
    }

    /// Number of non-blend top-level filters in the chain.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Returns `true` if there are no filters in the chain.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Read-only access to the underlying `VlcGlApi`.
    pub fn api(&self) -> &VlcGlApi {
        &self.api
    }

    /// Read-only access to the importer state.
    pub fn importer(&self) -> &VlcGlImporter {
        &self.importer
    }

    /// Inspect a filter's configuration by `FilterId` (searches both main filters and blend subfilters).
    pub fn filter_config(&self, id: FilterId) -> Option<VlcGlFilterConfig> {
        for priv_f in &self.list {
            if priv_f.filter.id == id {
                return Some(priv_f.filter.config);
            }
            for sub in &priv_f.blend_subfilters {
                if sub.filter.id == id {
                    return Some(sub.filter.config);
                }
            }
        }
        None
    }

    /// Inspect a filter's output size by `FilterId`.
    pub fn filter_size_out(&self, id: FilterId) -> Option<VlcGlTexSize> {
        for priv_f in &self.list {
            if priv_f.filter.id == id {
                return Some(priv_f.size_out);
            }
            for sub in &priv_f.blend_subfilters {
                if sub.filter.id == id {
                    return Some(sub.size_out);
                }
            }
        }
        None
    }

    /// Return ordered filter summary `(id, name, blend_subfilter_ids)` for inspection/testing.
    pub fn chain_layout(&self) -> Vec<(FilterId, &str, Vec<FilterId>)> {
        self.list
            .iter()
            .map(|p| {
                let subs = p.blend_subfilters.iter().map(|s| s.filter.id).collect();
                (p.filter.id, p.filter.name.as_str(), subs)
            })
            .collect()
    }

    fn alloc_filter_id(&mut self) -> FilterId {
        let id = FilterId(self.next_filter_id);
        self.next_filter_id += 1;
        id
    }

    fn create_new_filter(
        &mut self,
        prev_index: Option<usize>,
        name: &str,
        config: Option<&ConfigChain>,
    ) -> VlcResult<VlcGlFilterPriv> {
        let id = self.alloc_filter_id();
        let mut priv_filter = VlcGlFilterPriv::new(id, name.to_string());

        let size_in: VlcGlTexSize;
        if let Some(prev_idx) = prev_index {
            let prev = &self.list[prev_idx];
            size_in = prev.size_out;

            let prev_fmt = &prev.glfmt_in.fmt;
            let chroma = if prev.filter.config.filter_planes {
                prev_fmt.i_chroma
            } else {
                VLC_CODEC_RGBA
            };

            let mut fmt = VideoFormat::init(chroma);
            if !prev.filter.config.flat_output {
                fmt.projection_mode = prev_fmt.projection_mode;
                fmt.i_cubemap_padding = prev_fmt.i_cubemap_padding;
                fmt.multiview_mode = prev_fmt.multiview_mode;
                fmt.b_multiview_right_eye_first = prev_fmt.b_multiview_right_eye_first;
            }
            fmt.i_width = prev.size_out.width;
            fmt.i_visible_width = prev.size_out.width;
            fmt.i_height = prev.size_out.height;
            fmt.i_visible_height = prev.size_out.height;

            let glfmt = &mut priv_filter.glfmt_in;
            glfmt.fmt = fmt;
            glfmt.tex_target = GL_TEXTURE_2D;
            glfmt.tex_count = prev.plane_count;
            let count = (glfmt.tex_count as usize).min(PICTURE_PLANE_MAX);
            glfmt.tex_widths[..count].copy_from_slice(&prev.plane_widths[..count]);
            glfmt.tex_heights[..count].copy_from_slice(&prev.plane_heights[..count]);
        } else {
            size_in = VlcGlTexSize {
                width: self.interop.fmt_out.i_visible_width,
                height: self.interop.fmt_out.i_visible_height,
            };
            priv_filter.glfmt_in = self.importer.glfmt.clone();
        }

        priv_filter.size_out = size_in;

        let sampler = VlcGlSampler::new(priv_filter.glfmt_in.clone(), false);
        let opened =
            self.registry
                .load_module(name, config, &sampler, &mut priv_filter.size_out)?;

        priv_filter.filter.sampler = Some(sampler);
        priv_filter.filter.config = opened.config;
        priv_filter.filter.ops = Some(opened.ops);
        priv_filter.size_default = priv_filter.size_out;

        // Validate C assertions before keeping the loaded filter.
        let cfg = priv_filter.filter.config;
        if cfg.blend && priv_filter.size_out != size_in {
            priv_filter.delete(&mut *self.api.vt);
            return Err(VlcError::InvalidArg(
                "blend filter may not change its output size".into(),
            ));
        }
        if cfg.filter_planes && cfg.blend {
            priv_filter.delete(&mut *self.api.vt);
            return Err(VlcError::InvalidArg(
                "a filter operating on planes may not blend".into(),
            ));
        }
        if cfg.filter_planes && cfg.msaa_level != 0 {
            priv_filter.delete(&mut *self.api.vt);
            return Err(VlcError::InvalidArg(
                "a filter operating on planes may not use anti-aliasing".into(),
            ));
        }

        if cfg.flat_output
            && priv_filter.glfmt_in.fmt.multiview_mode != VideoMultiviewMode::Multiview2D
        {
            self.importer.set_stereo_mode(self.stereo_mode);
        }

        Ok(priv_filter)
    }

    /// Create and append a filter to the chain (`vlc_gl_filters_Append`).
    pub fn append(&mut self, name: &str, config: Option<&ConfigChain>) -> VlcResult<FilterId> {
        let prev_idx = self.list.len().checked_sub(1);
        let mut priv_filter = self.create_new_filter(prev_idx, name, config)?;
        let id = priv_filter.filter.id;

        if priv_filter.filter.config.blend {
            let need_draw = match prev_idx {
                None => true,
                Some(idx) => self.list[idx].filter.config.filter_planes,
            };
            if need_draw {
                if let Err(e) = self.append("draw", None) {
                    priv_filter.delete(&mut *self.api.vt);
                    return Err(e);
                }
            }
            let last = self.list.last_mut().ok_or_else(|| {
                VlcError::Generic("missing parent non-blend filter".into())
            })?;
            last.blend_subfilters.push(priv_filter);
        } else {
            priv_filter.init_plane_sizes();
            self.list.push(priv_filter);
        }

        Ok(id)
    }

    /// Replace an existing non-blend filter in place (`vlc_gl_filters_Replace`).
    pub fn replace(
        &mut self,
        old_filter: FilterId,
        name: &str,
        config: Option<&ConfigChain>,
    ) -> VlcResult<FilterId> {
        let idx = self
            .list
            .iter()
            .position(|p| p.filter.id == old_filter)
            .ok_or_else(|| {
                VlcError::NotFound(format!("filter {:?} not found in main list", old_filter))
            })?;

        if self.list[idx].filter.config.blend {
            return Err(VlcError::InvalidArg(
                "cannot replace a blend filter via main list".into(),
            ));
        }

        let prev_idx = idx.checked_sub(1);
        let mut new_filter = self.create_new_filter(prev_idx, name, config)?;
        if new_filter.filter.config.blend {
            new_filter.delete(&mut *self.api.vt);
            return Err(VlcError::InvalidArg(
                "replacement filter cannot be a blend filter".into(),
            ));
        }

        new_filter.init_plane_sizes();
        let new_id = new_filter.filter.id;

        // Move previous blend subfilters to the new filter
        let mut old_priv = std::mem::replace(&mut self.list[idx], new_filter);
        self.list[idx]
            .blend_subfilters
            .append(&mut old_priv.blend_subfilters);
        old_priv.delete(&mut *self.api.vt);

        Ok(new_id)
    }

    /// Initialize framebuffers for all appended filters (`vlc_gl_filters_InitFramebuffers`).
    pub fn init_framebuffers(&mut self) -> VlcResult<()> {
        if self.list.is_empty() {
            return Err(VlcError::InvalidArg(
                "filter chain must contain at least one filter".into(),
            ));
        }

        let renderbuffer = self.api.vt.get_integerv(GL_RENDERBUFFER_BINDING);
        let draw_framebuffer = self.api.vt.get_integerv(GL_DRAW_FRAMEBUFFER_BINDING);

        for priv_filter in &mut self.list {
            let mut msaa_level = 0;
            if self.can_blit && self.api.supports_multisample {
                msaa_level = priv_filter.filter.config.msaa_level;
                for sub in &priv_filter.blend_subfilters {
                    if sub.filter.config.msaa_level > msaa_level {
                        msaa_level = sub.filter.config.msaa_level;
                    }
                }
            }

            priv_filter.filter.config.msaa_level = msaa_level;
            for sub in &mut priv_filter.blend_subfilters {
                sub.filter.config.msaa_level = msaa_level;
            }
        }

        let insert_draw = {
            let last = self.list.last().ok_or_else(|| {
                VlcError::InvalidArg("filter chain must contain at least one filter".into())
            })?;
            last.filter.config.msaa_level != 0 || last.filter.config.filter_planes
        };

        if insert_draw {
            self.append("draw", None)?;
        }

        let len = self.list.len();
        let vt: &mut dyn VlcGlOps = &mut *self.api.vt;
        for (idx, priv_filter) in self.list.iter_mut().enumerate() {
            let is_last = idx + 1 == len;
            let has_out = !is_last;
            priv_filter.init_framebuffers(vt, has_out)?;
            gl_assert_no_error(vt)?;
        }

        vt.bind_framebuffer(self.draw_framebuffer_target, draw_framebuffer as u32);
        vt.bind_renderbuffer(GL_RENDERBUFFER, renderbuffer as u32);

        Ok(())
    }

    /// Update the input picture for the first filter (`vlc_gl_filters_UpdatePicture`).
    pub fn update_picture(&mut self, picture: &VlcPicture) -> VlcResult<()> {
        if self.list.is_empty() {
            return Err(VlcError::InvalidArg("filter chain is empty".into()));
        }

        self.importer.update(picture)?;
        self.pic.pts = picture.date;
        self.pic.dovi_rpu = picture.dovi_rpu.clone();
        self.list[0].has_picture = true;

        Ok(())
    }

    /// Execute all filters in the chain (`vlc_gl_filters_Draw`).
    pub fn draw(&mut self) -> VlcResult<()> {
        if self.list.is_empty() {
            return Err(VlcError::InvalidArg("filter chain is empty".into()));
        }

        let vt: &mut dyn VlcGlOps = &mut *self.api.vt;
        let draw_framebuffer = vt.get_integerv(GL_DRAW_FRAMEBUFFER_BINDING) as u32;

        let mut meta = VlcGlInputMeta {
            pts: self.pic.pts,
            plane: 0,
            dovi_rpu: self.pic.dovi_rpu.clone(),
            orientation: VideoOrientation::NORMAL,
        };

        let len = self.list.len();
        for idx in 0..len {
            let (head, tail) = self.list.split_at_mut(idx);
            let priv_curr = &mut tail[0];
            let is_last = idx + 1 == len;

            let direct_pic;
            let pic: &VlcGlPicture = if idx > 0 {
                let previous = &head[idx - 1];
                let mut dpic = VlcGlPicture {
                    textures: [0; PICTURE_PLANE_MAX],
                    mtx: MATRIX2X3_IDENTITY,
                    mtx_has_changed: !priv_curr.has_picture,
                };
                let copy_count = previous.tex_count as usize;
                dpic.textures[..copy_count].copy_from_slice(&previous.textures_out[..copy_count]);
                priv_curr.has_picture = true;
                direct_pic = dpic;
                &direct_pic
            } else {
                &self.importer.pic
            };

            if priv_curr.filter.config.filter_planes {
                if is_last {
                    return Err(VlcError::InvalidArg(
                        "filter_planes filter cannot be last in chain".into(),
                    ));
                }
                let tex_count = priv_curr.tex_count as usize;
                let glfmt_in = &priv_curr.glfmt_in;
                let size_out = priv_curr.size_out;
                let ops = priv_curr.filter.ops.as_mut().ok_or_else(|| {
                    VlcError::Generic("filter has no ops".into())
                })?;

                for i in 0..tex_count {
                    meta.plane = i as u32;
                    let draw_fb = priv_curr.framebuffers_out[i];
                    vt.bind_framebuffer(self.draw_framebuffer_target, draw_fb);
                    vt.viewport(0, 0, priv_curr.tex_widths[i], priv_curr.tex_heights[i]);
                    ops.draw(Some(pic), &meta, glfmt_in, size_out)?;
                }
            } else {
                if priv_curr.tex_count > 1 {
                    return Err(VlcError::InvalidArg(
                        "non-planar filter cannot have multiple output textures".into(),
                    ));
                }
                let msaa_level = priv_curr.filter.config.msaa_level;
                let draw_fb = if msaa_level != 0 {
                    priv_curr.framebuffer_msaa
                } else if priv_curr.tex_count > 0 {
                    priv_curr.framebuffers_out[0]
                } else {
                    draw_framebuffer
                };

                vt.bind_framebuffer(self.draw_framebuffer_target, draw_fb);
                if is_last {
                    vt.viewport(
                        self.viewport.x,
                        self.viewport.y,
                        self.viewport.width as i32,
                        self.viewport.height as i32,
                    );
                } else {
                    vt.viewport(0, 0, priv_curr.tex_widths[0], priv_curr.tex_heights[0]);
                }

                meta.plane = 0;
                meta.orientation = if is_last {
                    self.orientation
                } else {
                    VideoOrientation::NORMAL
                };

                {
                    let glfmt_in = &priv_curr.glfmt_in;
                    let size_out = priv_curr.size_out;
                    let ops = priv_curr.filter.ops.as_mut().ok_or_else(|| {
                        VlcError::Generic("filter has no ops".into())
                    })?;
                    ops.draw(Some(pic), &meta, glfmt_in, size_out)?;
                }

                for sub in &mut priv_curr.blend_subfilters {
                    vt.bind_framebuffer(self.draw_framebuffer_target, draw_fb);
                    let sub_glfmt = &sub.glfmt_in;
                    let sub_size = sub.size_out;
                    let sub_ops = sub.filter.ops.as_mut().ok_or_else(|| {
                        VlcError::Generic("blend subfilter has no ops".into())
                    })?;
                    sub_ops.draw(None, &meta, sub_glfmt, sub_size)?;
                }

                if self.can_blit && msaa_level != 0 {
                    if priv_curr.tex_count != 1 || priv_curr.framebuffers_out[0] == draw_framebuffer
                    {
                        return Err(VlcError::Generic(
                            "cannot resolve MSAA directly to default framebuffer".into(),
                        ));
                    }
                    vt.bind_framebuffer(GL_READ_FRAMEBUFFER, priv_curr.framebuffer_msaa);
                    vt.bind_framebuffer(GL_DRAW_FRAMEBUFFER, priv_curr.framebuffers_out[0]);
                    let w = priv_curr.size_out.width as i32;
                    let h = priv_curr.size_out.height as i32;
                    vt.blit_framebuffer(
                        0,
                        0,
                        w,
                        h,
                        0,
                        0,
                        w,
                        h,
                        GL_COLOR_BUFFER_BIT,
                        GL_NEAREST,
                    );
                }
            }
        }

        Ok(())
    }

    /// Set the output viewport (`vlc_gl_filters_SetViewport`).
    pub fn set_viewport(&mut self, x: i32, y: i32, width: u32, height: u32) {
        self.viewport = VlcGlFiltersViewport {
            x,
            y,
            width,
            height,
        };
    }

    /// Propagate output size changes backwards through responsive filters (`vlc_gl_filters_SetOutputSize`).
    pub fn set_output_size(&mut self, width: u32, height: u32) -> VlcResult<()> {
        let mut resized = false;
        let mut req = VlcGlTexSize { width, height };
        let len = self.list.len();
        let vt: &mut dyn VlcGlOps = &mut *self.api.vt;

        for idx in (0..len).rev() {
            let (head, tail) = self.list.split_at_mut(idx);
            let curr = &mut tail[0];
            let has_next = idx + 1 < len;

            let can_resize = curr
                .filter
                .ops
                .as_ref()
                .is_some_and(|ops| ops.supports_request_output_size());
            if !can_resize {
                break;
            }

            let mut optimal_in = VlcGlTexSize::default();
            let res = curr
                .filter
                .ops
                .as_mut()
                .expect("checked above")
                .request_output_size(&mut req, &mut optimal_in);
            if res.is_err() {
                break;
            }

            curr.size_out = req;
            curr.apply_output_size(vt)?;
            resized = true;

            if has_next {
                if let Some(next_ops) = tail[1].filter.ops.as_mut() {
                    next_ops.on_input_size_change(req);
                }
            }

            if idx == 0 {
                break;
            }
            let prev = &head[idx - 1];
            req = if optimal_in.width != 0 && optimal_in.height != 0 {
                optimal_in
            } else {
                prev.size_default
            };
        }

        if resized {
            Ok(())
        } else {
            Err(VlcError::Generic("output size change was not accepted".into()))
        }
    }
}

// ============================================================================
// C-compatible snake_case free-function wrappers matching filters.h
// ============================================================================

/// Create a new OpenGL filter chain (`vlc_gl_filters_New`).
pub fn vlc_gl_filters_new(
    api: VlcGlApi,
    interop: VlcGlInterop,
    orientation: VideoOrientation,
    registry: VlcGlFilterRegistry,
) -> VlcGlFilters {
    VlcGlFilters::new(api, interop, orientation, registry)
}

/// Delete the OpenGL filter chain (`vlc_gl_filters_Delete`).
pub fn vlc_gl_filters_delete(filters: VlcGlFilters) {
    drop(filters);
}

/// Append a filter to the chain (`vlc_gl_filters_Append`).
pub fn vlc_gl_filters_append(
    filters: &mut VlcGlFilters,
    name: &str,
    config: Option<&ConfigChain>,
) -> VlcResult<FilterId> {
    filters.append(name, config)
}

/// Replace an existing filter in the chain (`vlc_gl_filters_Replace`).
pub fn vlc_gl_filters_replace(
    filters: &mut VlcGlFilters,
    old_filter: FilterId,
    name: &str,
    config: Option<&ConfigChain>,
) -> VlcResult<FilterId> {
    filters.replace(old_filter, name, config)
}

/// Initialize framebuffers (`vlc_gl_filters_InitFramebuffers`).
pub fn vlc_gl_filters_init_framebuffers(filters: &mut VlcGlFilters) -> VlcResult<()> {
    filters.init_framebuffers()
}

/// Update input picture (`vlc_gl_filters_UpdatePicture`).
pub fn vlc_gl_filters_update_picture(
    filters: &mut VlcGlFilters,
    picture: &VlcPicture,
) -> VlcResult<()> {
    filters.update_picture(picture)
}

/// Execute draw pass across all filters (`vlc_gl_filters_Draw`).
pub fn vlc_gl_filters_draw(filters: &mut VlcGlFilters) -> VlcResult<()> {
    filters.draw()
}

/// Set output viewport (`vlc_gl_filters_SetViewport`).
pub fn vlc_gl_filters_set_viewport(
    filters: &mut VlcGlFilters,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) {
    filters.set_viewport(x, y, width, height);
}

/// Set output size (`vlc_gl_filters_SetOutputSize`).
pub fn vlc_gl_filters_set_output_size(
    filters: &mut VlcGlFilters,
    width: u32,
    height: u32,
) -> VlcResult<()> {
    filters.set_output_size(width, height)
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockGl {
        major_version: i32,
        fail_major_query: bool,
        next_fb_id: u32,
        next_tex_id: u32,
        next_rb_id: u32,
        bound_draw_fb: u32,
        bound_read_fb: u32,
        bound_rb: u32,
        viewports: Vec<(i32, i32, i32, i32)>,
        blits: Vec<(u32, u32, i32, i32)>,
        deleted_fbs: Vec<u32>,
        deleted_texs: Vec<u32>,
        deleted_rbs: Vec<u32>,
        tex_resizes: Vec<(u32, i32, i32)>,
        pending_errors: Vec<u32>,
    }

    impl MockGl {
        fn new(major_version: i32) -> Rc<RefCell<Self>> {
            Rc::new(RefCell::new(Self {
                major_version,
                next_fb_id: 10,
                next_tex_id: 100,
                next_rb_id: 1000,
                bound_draw_fb: 1,
                bound_rb: 2,
                ..Self::default()
            }))
        }
    }

    impl VlcGlOps for MockGl {
        fn get_integerv(&mut self, pname: u32) -> i32 {
            match pname {
                GL_MAJOR_VERSION => {
                    if self.fail_major_query {
                        self.pending_errors.push(0x0500); // GL_INVALID_ENUM
                        0
                    } else {
                        self.major_version
                    }
                }
                GL_DRAW_FRAMEBUFFER_BINDING => self.bound_draw_fb as i32,
                GL_RENDERBUFFER_BINDING => self.bound_rb as i32,
                _ => 0,
            }
        }

        fn get_error(&mut self) -> u32 {
            self.pending_errors.pop().unwrap_or(GL_NO_ERROR)
        }

        fn bind_framebuffer(&mut self, target: u32, framebuffer: u32) {
            match target {
                GL_READ_FRAMEBUFFER => self.bound_read_fb = framebuffer,
                GL_DRAW_FRAMEBUFFER | GL_FRAMEBUFFER => self.bound_draw_fb = framebuffer,
                _ => {}
            }
        }

        fn bind_renderbuffer(&mut self, _target: u32, renderbuffer: u32) {
            self.bound_rb = renderbuffer;
        }

        fn gen_framebuffers(&mut self, count: usize) -> Vec<u32> {
            (0..count)
                .map(|_| {
                    let id = self.next_fb_id;
                    self.next_fb_id += 1;
                    id
                })
                .collect()
        }

        fn delete_framebuffers(&mut self, framebuffers: &[u32]) {
            self.deleted_fbs.extend_from_slice(framebuffers);
        }

        fn gen_textures(&mut self, count: usize) -> Vec<u32> {
            (0..count)
                .map(|_| {
                    let id = self.next_tex_id;
                    self.next_tex_id += 1;
                    id
                })
                .collect()
        }

        fn delete_textures(&mut self, textures: &[u32]) {
            self.deleted_texs.extend_from_slice(textures);
        }

        fn bind_texture(&mut self, _target: u32, _texture: u32) {}

        fn tex_image_2d(
            &mut self,
            _target: u32,
            _level: i32,
            _internalformat: i32,
            width: i32,
            height: i32,
            _border: i32,
            _format: u32,
            _ty: u32,
        ) {
            self.tex_resizes.push((0, width, height));
        }

        fn tex_parameter_i(&mut self, _target: u32, _pname: u32, _param: i32) {}

        fn framebuffer_texture_2d(
            &mut self,
            _target: u32,
            _attachment: u32,
            _textarget: u32,
            _texture: u32,
            _level: i32,
        ) {
        }

        fn gen_renderbuffers(&mut self, count: usize) -> Vec<u32> {
            (0..count)
                .map(|_| {
                    let id = self.next_rb_id;
                    self.next_rb_id += 1;
                    id
                })
                .collect()
        }

        fn delete_renderbuffers(&mut self, renderbuffers: &[u32]) {
            self.deleted_rbs.extend_from_slice(renderbuffers);
        }

        fn renderbuffer_storage_multisample(
            &mut self,
            _target: u32,
            _samples: i32,
            _internalformat: u32,
            _width: i32,
            _height: i32,
        ) {
        }

        fn framebuffer_renderbuffer(
            &mut self,
            _target: u32,
            _attachment: u32,
            _renderbuffertarget: u32,
            _renderbuffer: u32,
        ) {
        }

        fn check_framebuffer_status(&mut self, _target: u32) -> u32 {
            GL_FRAMEBUFFER_COMPLETE
        }

        fn viewport(&mut self, x: i32, y: i32, width: i32, height: i32) {
            self.viewports.push((x, y, width, height));
        }

        fn blit_framebuffer(
            &mut self,
            _src_x0: i32,
            _src_y0: i32,
            src_x1: i32,
            src_y1: i32,
            _dst_x0: i32,
            _dst_y0: i32,
            _dst_x1: i32,
            _dst_y1: i32,
            _mask: u32,
            _filter: u32,
        ) {
            self.blits
                .push((self.bound_read_fb, self.bound_draw_fb, src_x1, src_y1));
        }
    }

    struct RecordingFilter {
        log: Rc<RefCell<Vec<(String, Option<[u32; PICTURE_PLANE_MAX]>, bool, VideoOrientation, u32)>>>,
        tag: String,
        closed: Rc<RefCell<bool>>,
        input_changes: Rc<RefCell<Vec<VlcGlTexSize>>>,
        responsive: bool,
        optimal_in: VlcGlTexSize,
    }

    impl VlcGlFilterOps for RecordingFilter {
        fn draw(
            &mut self,
            pic: Option<&VlcGlPicture>,
            meta: &VlcGlInputMeta,
            _glfmt_in: &VlcGlFormat,
            _size_out: VlcGlTexSize,
        ) -> VlcResult<()> {
            let (tex, changed) = match pic {
                Some(p) => (Some(p.textures), p.mtx_has_changed),
                None => (None, false),
            };
            self.log.borrow_mut().push((
                self.tag.clone(),
                tex,
                changed,
                meta.orientation,
                meta.plane,
            ));
            Ok(())
        }

        fn close(&mut self) {
            *self.closed.borrow_mut() = true;
        }

        fn supports_request_output_size(&self) -> bool {
            self.responsive
        }

        fn request_output_size(
            &mut self,
            _size_out: &mut VlcGlTexSize,
            optimal_in: &mut VlcGlTexSize,
        ) -> VlcResult<()> {
            if !self.responsive {
                return Err(VlcError::Unsupported("not responsive".into()));
            }
            *optimal_in = self.optimal_in;
            Ok(())
        }

        fn on_input_size_change(&mut self, size: VlcGlTexSize) {
            self.input_changes.borrow_mut().push(size);
        }
    }

    fn test_interop(w: u32, h: u32) -> VlcGlInterop {
        let mut fmt = VideoFormat::init(VlcFourcc::from_bytes(*b"I420"));
        fmt.i_width = w;
        fmt.i_height = h;
        fmt.i_visible_width = w;
        fmt.i_visible_height = h;
        VlcGlInterop::new(fmt)
    }

    #[test]
    fn gl2_fallback_and_blend_auto_draw_insertion() {
        let gl = MockGl::new(2);
        {
            gl.borrow_mut().fail_major_query = true;
        }
        let mut reg = VlcGlFilterRegistry::with_builtin_draw();
        let draw_log = Rc::new(RefCell::new(Vec::new()));
        let closed = Rc::new(RefCell::new(false));
        let input_changes = Rc::new(RefCell::new(Vec::new()));

        let log_clone = Rc::clone(&draw_log);
        let closed_clone = Rc::clone(&closed);
        let changes_clone = Rc::clone(&input_changes);
        reg.register("logo", move |_cfg, _sampler, _size_out| {
            Ok(OpenedGlFilter {
                config: VlcGlFilterConfig {
                    blend: true,
                    msaa_level: 4,
                    ..Default::default()
                },
                ops: Box::new(RecordingFilter {
                    log: Rc::clone(&log_clone),
                    tag: "logo".into(),
                    closed: Rc::clone(&closed_clone),
                    input_changes: Rc::clone(&changes_clone),
                    responsive: false,
                    optimal_in: VlcGlTexSize::default(),
                }),
            })
        });

        let api = VlcGlApi::new(Box::new(Rc::clone(&gl)));
        let mut filters = vlc_gl_filters_new(
            api,
            test_interop(1280, 720),
            VideoOrientation::ROTATED_90,
            reg,
        );

        assert!(!filters.can_blit());
        assert_eq!(filters.draw_framebuffer_target(), GL_FRAMEBUFFER);

        // Appending a blend filter first must auto-insert a "draw" parent filter.
        let logo_id = vlc_gl_filters_append(&mut filters, "logo", None).unwrap();
        let layout = filters.chain_layout();
        assert_eq!(layout.len(), 1);
        assert_eq!(layout[0].1, "draw");
        assert_eq!(layout[0].2, vec![logo_id]);

        // Under GL2 (can_blit = false), MSAA level is clamped to 0 so no trailing draw is needed.
        vlc_gl_filters_init_framebuffers(&mut filters).unwrap();
        assert_eq!(filters.len(), 1);
        assert_eq!(filters.filter_config(logo_id).unwrap().msaa_level, 0);

        vlc_gl_filters_set_viewport(&mut filters, 10, 20, 640, 360);
        let mut pic = VlcPicture::new(VideoFormat::init(VLC_CODEC_RGBA), vlc_tick_from_ms(42));
        pic.dovi_rpu = Some(VlcVideoDoviMetadata::default());
        vlc_gl_filters_update_picture(&mut filters, &pic).unwrap();
        vlc_gl_filters_draw(&mut filters).unwrap();

        let entries = draw_log.borrow();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, "logo");
        assert!(entries[0].1.is_none()); // blend subfilter receives pic = None
        assert_eq!(entries[0].3, VideoOrientation::ROTATED_90);
        assert_eq!(gl.borrow().viewports.last().copied(), Some((10, 20, 640, 360)));

        vlc_gl_filters_delete(filters);
        assert!(*closed.borrow());
    }

    #[test]
    fn msaa_promotion_trailing_draw_and_blit_resolve() {
        let gl = MockGl::new(3);
        let mut reg = VlcGlFilterRegistry::with_builtin_draw();
        let log = Rc::new(RefCell::new(Vec::new()));
        let closed = Rc::new(RefCell::new(false));
        let changes = Rc::new(RefCell::new(Vec::new()));

        let l1 = Rc::clone(&log);
        let c1 = Rc::clone(&closed);
        let ch1 = Rc::clone(&changes);
        reg.register("renderer", move |_cfg, _sampler, _size_out| {
            Ok(OpenedGlFilter {
                config: VlcGlFilterConfig {
                    msaa_level: 2,
                    ..Default::default()
                },
                ops: Box::new(RecordingFilter {
                    log: Rc::clone(&l1),
                    tag: "renderer".into(),
                    closed: Rc::clone(&c1),
                    input_changes: Rc::clone(&ch1),
                    responsive: false,
                    optimal_in: VlcGlTexSize::default(),
                }),
            })
        });

        let l2 = Rc::clone(&log);
        let c2 = Rc::clone(&closed);
        let ch2 = Rc::clone(&changes);
        reg.register("hud", move |_cfg, _sampler, _size_out| {
            Ok(OpenedGlFilter {
                config: VlcGlFilterConfig {
                    blend: true,
                    msaa_level: 4,
                    ..Default::default()
                },
                ops: Box::new(RecordingFilter {
                    log: Rc::clone(&l2),
                    tag: "hud".into(),
                    closed: Rc::clone(&c2),
                    input_changes: Rc::clone(&ch2),
                    responsive: false,
                    optimal_in: VlcGlTexSize::default(),
                }),
            })
        });

        let api = VlcGlApi::new(Box::new(Rc::clone(&gl)));
        let mut filters = vlc_gl_filters_new(
            api,
            test_interop(1920, 1080),
            VideoOrientation::NORMAL,
            reg,
        );
        assert!(filters.can_blit());
        assert_eq!(filters.draw_framebuffer_target(), GL_DRAW_FRAMEBUFFER);

        let renderer_id = vlc_gl_filters_append(&mut filters, "renderer", None).unwrap();
        let hud_id = vlc_gl_filters_append(&mut filters, "hud", None).unwrap();
        vlc_gl_filters_init_framebuffers(&mut filters).unwrap();

        // Both renderer and hud share the max MSAA level (4), and a trailing "draw" is inserted.
        assert_eq!(filters.filter_config(renderer_id).unwrap().msaa_level, 4);
        assert_eq!(filters.filter_config(hud_id).unwrap().msaa_level, 4);
        let layout = filters.chain_layout();
        assert_eq!(layout.len(), 2);
        assert_eq!(layout[0].1, "renderer");
        assert_eq!(layout[1].1, "draw");
        assert_eq!(filters.filter_config(layout[1].0).unwrap().msaa_level, 0);

        let pic = VlcPicture::new(VideoFormat::init(VLC_CODEC_RGBA), vlc_tick_from_sec(1));
        vlc_gl_filters_update_picture(&mut filters, &pic).unwrap();
        vlc_gl_filters_draw(&mut filters).unwrap();

        // MSAA blit resolve occurred for 1920x1080.
        assert_eq!(gl.borrow().blits.len(), 1);
        assert_eq!(gl.borrow().blits[0].2, 1920);
        assert_eq!(gl.borrow().blits[0].3, 1080);

        // Restored bindings after InitFramebuffers
        drop(filters);
        assert!(!gl.borrow().deleted_fbs.is_empty());
        assert!(!gl.borrow().deleted_rbs.is_empty());
    }

    #[test]
    fn replace_moves_blend_subfilters_and_output_resize_propagates_backwards() {
        let gl = MockGl::new(3);
        let mut reg = VlcGlFilterRegistry::with_builtin_draw();
        let log = Rc::new(RefCell::new(Vec::new()));
        let old_closed = Rc::new(RefCell::new(false));
        let new_closed = Rc::new(RefCell::new(false));
        let next_input_changes = Rc::new(RefCell::new(Vec::new()));

        let l_old = Rc::clone(&log);
        let c_old = Rc::clone(&old_closed);
        reg.register("mask_v1", move |_cfg, _sampler, _size_out| {
            Ok(OpenedGlFilter {
                config: VlcGlFilterConfig::default(),
                ops: Box::new(RecordingFilter {
                    log: Rc::clone(&l_old),
                    tag: "mask_v1".into(),
                    closed: Rc::clone(&c_old),
                    input_changes: Rc::new(RefCell::new(Vec::new())),
                    responsive: false,
                    optimal_in: VlcGlTexSize::default(),
                }),
            })
        });

        let l_new = Rc::clone(&log);
        let c_new = Rc::clone(&new_closed);
        reg.register("mask_v2", move |_cfg, _sampler, _size_out| {
            Ok(OpenedGlFilter {
                config: VlcGlFilterConfig::default(),
                ops: Box::new(RecordingFilter {
                    log: Rc::clone(&l_new),
                    tag: "mask_v2".into(),
                    closed: Rc::clone(&c_new),
                    input_changes: Rc::new(RefCell::new(Vec::new())),
                    responsive: true,
                    optimal_in: VlcGlTexSize::default(),
                }),
            })
        });

        let l_blend = Rc::clone(&log);
        reg.register("overlay", move |_cfg, _sampler, _size_out| {
            Ok(OpenedGlFilter {
                config: VlcGlFilterConfig {
                    blend: true,
                    ..Default::default()
                },
                ops: Box::new(RecordingFilter {
                    log: Rc::clone(&l_blend),
                    tag: "overlay".into(),
                    closed: Rc::new(RefCell::new(false)),
                    input_changes: Rc::new(RefCell::new(Vec::new())),
                    responsive: false,
                    optimal_in: VlcGlTexSize::default(),
                }),
            })
        });

        let l_ren = Rc::clone(&log);
        let ch_ren = Rc::clone(&next_input_changes);
        reg.register("renderer", move |_cfg, _sampler, _size_out| {
            Ok(OpenedGlFilter {
                config: VlcGlFilterConfig::default(),
                ops: Box::new(RecordingFilter {
                    log: Rc::clone(&l_ren),
                    tag: "renderer".into(),
                    closed: Rc::new(RefCell::new(false)),
                    input_changes: Rc::clone(&ch_ren),
                    responsive: true,
                    optimal_in: VlcGlTexSize {
                        width: 640,
                        height: 360,
                    },
                }),
            })
        });

        let api = VlcGlApi::new(Box::new(Rc::clone(&gl)));
        let mut filters = vlc_gl_filters_new(
            api,
            test_interop(1280, 720),
            VideoOrientation::NORMAL,
            reg,
        );

        let v1_id = vlc_gl_filters_append(&mut filters, "mask_v1", None).unwrap();
        let overlay_id = vlc_gl_filters_append(&mut filters, "overlay", None).unwrap();
        let renderer_id = vlc_gl_filters_append(&mut filters, "renderer", None).unwrap();

        let v2_id = vlc_gl_filters_replace(&mut filters, v1_id, "mask_v2", None).unwrap();
        assert!(*old_closed.borrow());
        assert!(!*new_closed.borrow());

        let layout = filters.chain_layout();
        assert_eq!(layout.len(), 2);
        assert_eq!(layout[0].0, v2_id);
        assert_eq!(layout[0].1, "mask_v2");
        assert_eq!(layout[0].2, vec![overlay_id]);
        assert_eq!(layout[1].0, renderer_id);

        vlc_gl_filters_init_framebuffers(&mut filters).unwrap();
        vlc_gl_filters_set_output_size(&mut filters, 1920, 1080).unwrap();

        assert_eq!(
            filters.filter_size_out(renderer_id),
            Some(VlcGlTexSize {
                width: 1920,
                height: 1080
            })
        );
        // renderer requested optimal_in = 640x360 for the previous filter (mask_v2)
        assert_eq!(
            filters.filter_size_out(v2_id),
            Some(VlcGlTexSize {
                width: 640,
                height: 360
            })
        );
        assert_eq!(
            next_input_changes.borrow().as_slice(),
            &[VlcGlTexSize {
                width: 640,
                height: 360
            }]
        );
    }

    #[test]
    fn planar_filter_and_mtx_has_changed_transitions() {
        let gl = MockGl::new(3);
        let mut reg = VlcGlFilterRegistry::with_builtin_draw();
        let log = Rc::new(RefCell::new(Vec::new()));

        let l1 = Rc::clone(&log);
        reg.register("deinterlace", move |_cfg, _sampler, _size_out| {
            Ok(OpenedGlFilter {
                config: VlcGlFilterConfig {
                    filter_planes: true,
                    ..Default::default()
                },
                ops: Box::new(RecordingFilter {
                    log: Rc::clone(&l1),
                    tag: "deinterlace".into(),
                    closed: Rc::new(RefCell::new(false)),
                    input_changes: Rc::new(RefCell::new(Vec::new())),
                    responsive: false,
                    optimal_in: VlcGlTexSize::default(),
                }),
            })
        });

        let mut fmt = VideoFormat::init(VlcFourcc::from_bytes(*b"I420"));
        fmt.i_width = 800;
        fmt.i_height = 600;
        fmt.i_visible_width = 800;
        fmt.i_visible_height = 600;
        let mut interop = VlcGlInterop::new(fmt);
        interop.glfmt.tex_count = 3;
        interop.glfmt.tex_widths = [800, 400, 400, 0, 0];
        interop.glfmt.tex_heights = [600, 300, 300, 0, 0];

        let api = VlcGlApi::new(Box::new(Rc::clone(&gl)));
        let mut filters = vlc_gl_filters_new(api, interop, VideoOrientation::NORMAL, reg);

        vlc_gl_filters_append(&mut filters, "deinterlace", None).unwrap();
        vlc_gl_filters_init_framebuffers(&mut filters).unwrap();

        // Trailing "draw" must be auto-inserted after a filter_planes filter.
        assert_eq!(filters.len(), 2);
        assert_eq!(filters.chain_layout()[1].1, "draw");

        let pic = VlcPicture::new(VideoFormat::init(VLC_CODEC_RGBA), vlc_tick_from_ms(16));
        vlc_gl_filters_update_picture(&mut filters, &pic).unwrap();
        vlc_gl_filters_draw(&mut filters).unwrap();

        // Three planes drawn for deinterlace (plane = 0, 1, 2)
        let entries = log.borrow();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].4, 0);
        assert_eq!(entries[1].4, 1);
        assert_eq!(entries[2].4, 2);
    }
}
