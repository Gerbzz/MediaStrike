//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/filter_priv.h`
//! (and its closely coupled definitions in `filter.c`, `gl_api.h`, `picture.h`,
//! and `include/vlc_opengl_filter.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - Copyright (C) 2020-2023 Videolabs
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later.
//!
//! This module provides [`VlcGlFilterPriv`], the private internal state of an
//! OpenGL filter pass (`struct vlc_gl_filter_priv`), along with safe Rust
//! equivalents of the OpenGL API abstraction (`VlcGlApi`), picture format
//! metadata (`VlcGlFormat`), framebuffer/MSAA allocation, plane dimension
//! scaling, and subfilter management.

#![allow(non_camel_case_types)]

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Maximum number of planes in a VLC picture (`VOUT_MAX_PLANES` / `PICTURE_PLANE_MAX`).
pub const VOUT_MAX_PLANES: usize = 5;
pub const PICTURE_PLANE_MAX: usize = VOUT_MAX_PLANES;

/// OpenGL scalar types mirrored for pure-Rust filter state.
pub type GLuint = u32;
pub type GLsizei = i32;
pub type GLenum = u32;
pub type GLint = i32;

/// OpenGL constants used by filter framebuffer and texture setup.
pub const GL_NO_ERROR: GLenum = 0;
pub const GL_TEXTURE_2D: GLenum = 0x0DE1;
pub const GL_RGBA: GLenum = 0x1908;
pub const GL_RGBA8: GLenum = 0x8058;
pub const GL_UNSIGNED_BYTE: GLenum = 0x1401;
pub const GL_LINEAR: GLint = 0x2601;
pub const GL_CLAMP_TO_EDGE: GLint = 0x812F;
pub const GL_TEXTURE_MAG_FILTER: GLenum = 0x2800;
pub const GL_TEXTURE_MIN_FILTER: GLenum = 0x2801;
pub const GL_TEXTURE_WRAP_S: GLenum = 0x2802;
pub const GL_TEXTURE_WRAP_T: GLenum = 0x2803;
pub const GL_FRAMEBUFFER: GLenum = 0x8D40;
pub const GL_RENDERBUFFER: GLenum = 0x8D41;
pub const GL_COLOR_ATTACHMENT0: GLenum = 0x8CE0;
pub const GL_FRAMEBUFFER_COMPLETE: GLenum = 0x8CD5;

/// Texture dimensions (`struct vlc_gl_tex_size`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct VlcGlTexSize {
    pub width: u32,
    pub height: u32,
}

impl VlcGlTexSize {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

/// Video orientation constants matching `video_orientation_t`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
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

/// Per-frame metadata passed to `VlcGlFilterOps::draw` (`struct vlc_gl_input_meta`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlInputMeta {
    pub pts: VlcTick,
    pub plane: u32,
    pub orientation: VideoOrientation,
    pub has_dovi_rpu: bool,
}

impl Default for VlcGlInputMeta {
    fn default() -> Self {
        Self {
            pts: VLC_TICK_INVALID,
            plane: 0,
            orientation: VideoOrientation::TopLeft,
            has_dovi_rpu: false,
        }
    }
}

/// OpenGL picture descriptor (`struct vlc_gl_picture`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcGlPicture {
    pub textures: [GLuint; PICTURE_PLANE_MAX],
    pub mtx_coords: [[f32; 6]; PICTURE_PLANE_MAX],
    pub mtx_has_changed: bool,
}

/// OpenGL picture format (`struct vlc_gl_format` from `picture.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcGlFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub tex_target: GLenum,
    pub tex_count: u32,
    pub tex_widths: [GLsizei; PICTURE_PLANE_MAX],
    pub tex_heights: [GLsizei; PICTURE_PLANE_MAX],
    pub formats: [u32; PICTURE_PLANE_MAX],
    pub half_float: bool,
}

impl Default for VlcGlFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            tex_target: GL_TEXTURE_2D,
            tex_count: 0,
            tex_widths: [0; PICTURE_PLANE_MAX],
            tex_heights: [0; PICTURE_PLANE_MAX],
            formats: [0; PICTURE_PLANE_MAX],
            half_float: false,
        }
    }
}

/// Configuration chain entry (`config_chain_t`).
pub type ConfigChain = Vec<(String, VlcValue)>;

/// OpenGL sampler descriptor (`struct vlc_gl_sampler`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcGlSampler {
    pub glfmt: VlcGlFormat,
    pub shader_name: String,
    pub expose_planes: bool,
}

/// OpenGL context configuration passed to `vlc_gl_filter_new` (`struct vlc_gl_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcGlContext {
    pub glsl_version: i32,
    pub is_gles: bool,
    pub supports_multisample: bool,
    pub supports_sampler3d: bool,
}

impl Default for VlcGlContext {
    fn default() -> Self {
        Self {
            glsl_version: 120,
            is_gles: false,
            supports_multisample: true,
            supports_sampler3d: true,
        }
    }
}

/// Tracked OpenGL texture metadata inside the pure-Rust GL vtable.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct GlTextureState {
    pub target: GLenum,
    pub width: GLsizei,
    pub height: GLsizei,
    pub internal_format: GLenum,
    pub min_filter: GLint,
    pub mag_filter: GLint,
    pub wrap_s: GLint,
    pub wrap_t: GLint,
}

/// Tracked OpenGL renderbuffer metadata inside the pure-Rust GL vtable.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct GlRenderbufferState {
    pub samples: u32,
    pub internal_format: GLenum,
    pub width: GLsizei,
    pub height: GLsizei,
}

/// Tracked OpenGL framebuffer attachment state.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub enum GlFramebufferAttachment {
    #[default]
    None,
    Texture2D {
        target: GLenum,
        texture: GLuint,
        level: GLint,
    },
    Renderbuffer {
        renderbuffer: GLuint,
    },
}

/// Safe OpenGL vtable abstraction mirroring `opengl_vtable_t` in `gl_api.h`.
pub trait GlVtable: fmt::Debug + Send + Sync {
    fn gen_framebuffers(&mut self, ids: &mut [GLuint]);
    fn delete_framebuffers(&mut self, ids: &[GLuint]);
    fn bind_framebuffer(&mut self, target: GLenum, framebuffer: GLuint);
    fn framebuffer_texture_2d(
        &mut self,
        target: GLenum,
        attachment: GLenum,
        textarget: GLenum,
        texture: GLuint,
        level: GLint,
    );
    fn framebuffer_renderbuffer(
        &mut self,
        target: GLenum,
        attachment: GLenum,
        renderbuffertarget: GLenum,
        renderbuffer: GLuint,
    );
    fn check_framebuffer_status(&self, target: GLenum) -> GLenum;

    fn gen_textures(&mut self, ids: &mut [GLuint]);
    fn delete_textures(&mut self, ids: &[GLuint]);
    fn bind_texture(&mut self, target: GLenum, texture: GLuint);
    fn tex_image_2d(
        &mut self,
        target: GLenum,
        level: GLint,
        internal_format: GLenum,
        width: GLsizei,
        height: GLsizei,
        border: GLint,
        format: GLenum,
        ty: GLenum,
    );
    fn tex_parameter_i(&mut self, target: GLenum, pname: GLenum, param: GLint);

    fn gen_renderbuffers(&mut self, ids: &mut [GLuint]);
    fn delete_renderbuffers(&mut self, ids: &[GLuint]);
    fn bind_renderbuffer(&mut self, target: GLenum, renderbuffer: GLuint);
    fn renderbuffer_storage_multisample(
        &mut self,
        target: GLenum,
        samples: u32,
        internal_format: GLenum,
        width: GLsizei,
        height: GLsizei,
    );

    fn get_error(&mut self) -> GLenum;
}

/// Deterministic in-memory OpenGL state table implementing [`GlVtable`].
#[derive(Debug, Clone)]
pub struct InMemoryGlVtable {
    next_fbo_id: GLuint,
    next_tex_id: GLuint,
    next_rbo_id: GLuint,
    bound_framebuffer: GLuint,
    bound_texture: GLuint,
    bound_renderbuffer: GLuint,
    pub framebuffers: HashMap<GLuint, GlFramebufferAttachment>,
    pub textures: HashMap<GLuint, GlTextureState>,
    pub renderbuffers: HashMap<GLuint, GlRenderbufferState>,
    pub pending_error: GLenum,
    /// Optional fault injection for framebuffer completeness tests.
    pub force_incomplete_fbo: bool,
}

impl Default for InMemoryGlVtable {
    fn default() -> Self {
        Self {
            next_fbo_id: 1,
            next_tex_id: 1,
            next_rbo_id: 1,
            bound_framebuffer: 0,
            bound_texture: 0,
            bound_renderbuffer: 0,
            framebuffers: HashMap::new(),
            textures: HashMap::new(),
            renderbuffers: HashMap::new(),
            pending_error: GL_NO_ERROR,
            force_incomplete_fbo: false,
        }
    }
}

impl GlVtable for InMemoryGlVtable {
    fn gen_framebuffers(&mut self, ids: &mut [GLuint]) {
        for slot in ids {
            let id = self.next_fbo_id;
            self.next_fbo_id = self.next_fbo_id.saturating_add(1);
            self.framebuffers
                .insert(id, GlFramebufferAttachment::None);
            *slot = id;
        }
    }

    fn delete_framebuffers(&mut self, ids: &[GLuint]) {
        for &id in ids {
            if id != 0 {
                self.framebuffers.remove(&id);
                if self.bound_framebuffer == id {
                    self.bound_framebuffer = 0;
                }
            }
        }
    }

    fn bind_framebuffer(&mut self, target: GLenum, framebuffer: GLuint) {
        if target == GL_FRAMEBUFFER {
            self.bound_framebuffer = framebuffer;
        }
    }

    fn framebuffer_texture_2d(
        &mut self,
        target: GLenum,
        attachment: GLenum,
        textarget: GLenum,
        texture: GLuint,
        level: GLint,
    ) {
        if target == GL_FRAMEBUFFER && attachment == GL_COLOR_ATTACHMENT0 {
            if let Some(entry) = self.framebuffers.get_mut(&self.bound_framebuffer) {
                *entry = GlFramebufferAttachment::Texture2D {
                    target: textarget,
                    texture,
                    level,
                };
            }
        }
    }

    fn framebuffer_renderbuffer(
        &mut self,
        target: GLenum,
        attachment: GLenum,
        renderbuffertarget: GLenum,
        renderbuffer: GLuint,
    ) {
        if target == GL_FRAMEBUFFER
            && attachment == GL_COLOR_ATTACHMENT0
            && renderbuffertarget == GL_RENDERBUFFER
        {
            if let Some(entry) = self.framebuffers.get_mut(&self.bound_framebuffer) {
                *entry = GlFramebufferAttachment::Renderbuffer { renderbuffer };
            }
        }
    }

    fn check_framebuffer_status(&self, target: GLenum) -> GLenum {
        if self.force_incomplete_fbo || target != GL_FRAMEBUFFER {
            return 0x8CD6; // GL_FRAMEBUFFER_INCOMPLETE_ATTACHMENT
        }
        if self.bound_framebuffer == 0 {
            return GL_FRAMEBUFFER_COMPLETE;
        }
        match self.framebuffers.get(&self.bound_framebuffer) {
            Some(GlFramebufferAttachment::Texture2D { texture, .. })
                if self
                    .textures
                    .get(texture)
                    .is_some_and(|t| t.width > 0 && t.height > 0) =>
            {
                GL_FRAMEBUFFER_COMPLETE
            }
            Some(GlFramebufferAttachment::Renderbuffer { renderbuffer })
                if self
                    .renderbuffers
                    .get(renderbuffer)
                    .is_some_and(|r| r.width > 0 && r.height > 0) =>
            {
                GL_FRAMEBUFFER_COMPLETE
            }
            _ => 0x8CD6,
        }
    }

    fn gen_textures(&mut self, ids: &mut [GLuint]) {
        for slot in ids {
            let id = self.next_tex_id;
            self.next_tex_id = self.next_tex_id.saturating_add(1);
            self.textures.insert(id, GlTextureState::default());
            *slot = id;
        }
    }

    fn delete_textures(&mut self, ids: &[GLuint]) {
        for &id in ids {
            if id != 0 {
                self.textures.remove(&id);
                if self.bound_texture == id {
                    self.bound_texture = 0;
                }
            }
        }
    }

    fn bind_texture(&mut self, target: GLenum, texture: GLuint) {
        self.bound_texture = texture;
        if let Some(tex) = self.textures.get_mut(&texture) {
            tex.target = target;
        }
    }

    fn tex_image_2d(
        &mut self,
        target: GLenum,
        _level: GLint,
        internal_format: GLenum,
        width: GLsizei,
        height: GLsizei,
        _border: GLint,
        _format: GLenum,
        _ty: GLenum,
    ) {
        if let Some(tex) = self.textures.get_mut(&self.bound_texture) {
            tex.target = target;
            tex.internal_format = internal_format;
            tex.width = width;
            tex.height = height;
        }
    }

    fn tex_parameter_i(&mut self, _target: GLenum, pname: GLenum, param: GLint) {
        if let Some(tex) = self.textures.get_mut(&self.bound_texture) {
            match pname {
                GL_TEXTURE_MIN_FILTER => tex.min_filter = param,
                GL_TEXTURE_MAG_FILTER => tex.mag_filter = param,
                GL_TEXTURE_WRAP_S => tex.wrap_s = param,
                GL_TEXTURE_WRAP_T => tex.wrap_t = param,
                _ => {}
            }
        }
    }

    fn gen_renderbuffers(&mut self, ids: &mut [GLuint]) {
        for slot in ids {
            let id = self.next_rbo_id;
            self.next_rbo_id = self.next_rbo_id.saturating_add(1);
            self.renderbuffers
                .insert(id, GlRenderbufferState::default());
            *slot = id;
        }
    }

    fn delete_renderbuffers(&mut self, ids: &[GLuint]) {
        for &id in ids {
            if id != 0 {
                self.renderbuffers.remove(&id);
                if self.bound_renderbuffer == id {
                    self.bound_renderbuffer = 0;
                }
            }
        }
    }

    fn bind_renderbuffer(&mut self, _target: GLenum, renderbuffer: GLuint) {
        self.bound_renderbuffer = renderbuffer;
    }

    fn renderbuffer_storage_multisample(
        &mut self,
        _target: GLenum,
        samples: u32,
        internal_format: GLenum,
        width: GLsizei,
        height: GLsizei,
    ) {
        if let Some(rbo) = self.renderbuffers.get_mut(&self.bound_renderbuffer) {
            rbo.samples = samples;
            rbo.internal_format = internal_format;
            rbo.width = width;
            rbo.height = height;
        }
    }

    fn get_error(&mut self) -> GLenum {
        let err = self.pending_error;
        self.pending_error = GL_NO_ERROR;
        err
    }
}

/// OpenGL API capability & dispatch descriptor (`struct vlc_gl_api` from `gl_api.h`).
#[derive(Debug)]
pub struct VlcGlApi {
    pub vt: Box<dyn GlVtable>,
    pub glsl_version: i32,
    pub is_gles: bool,
    pub supports_multisample: bool,
    pub supports_sampler3d: bool,
}

impl Default for VlcGlApi {
    fn default() -> Self {
        Self {
            vt: Box::new(InMemoryGlVtable::default()),
            glsl_version: 120,
            is_gles: false,
            supports_multisample: true,
            supports_sampler3d: true,
        }
    }
}

impl VlcGlApi {
    /// Initializes an API descriptor from an OpenGL context (`vlc_gl_api_Init`).
    pub fn init(gl: &VlcGlContext) -> VlcResult<Self> {
        if gl.glsl_version <= 0 {
            return Err(VlcError::Unsupported(
                "invalid or missing GLSL version".to_string(),
            ));
        }
        Ok(Self {
            vt: Box::new(InMemoryGlVtable::default()),
            glsl_version: gl.glsl_version,
            is_gles: gl.is_gles,
            supports_multisample: gl.supports_multisample,
            supports_sampler3d: gl.supports_sampler3d,
        })
    }

    /// Initializes an API descriptor with a caller-supplied [`GlVtable`].
    pub fn init_with_vtable(gl: &VlcGlContext, vt: Box<dyn GlVtable>) -> VlcResult<Self> {
        if gl.glsl_version <= 0 {
            return Err(VlcError::Unsupported(
                "invalid or missing GLSL version".to_string(),
            ));
        }
        Ok(Self {
            vt,
            glsl_version: gl.glsl_version,
            is_gles: gl.is_gles,
            supports_multisample: gl.supports_multisample,
            supports_sampler3d: gl.supports_sampler3d,
        })
    }
}

/// Filter module configuration flags (`struct vlc_gl_filter::config`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlcGlFilterConfig {
    /// Operate on individual input planes (without chroma conversion) separately.
    pub filter_planes: bool,
    /// Blend filter draws over the input picture without reading it.
    pub blend: bool,
    /// Requested MSAA sample level (0 disables multisampling).
    pub msaa_level: u32,
    /// Filter draws the final flat output (projection/multiview no longer apply).
    pub flat_output: bool,
}

/// Operations implemented by an OpenGL filter module (`struct vlc_gl_filter_ops`).
pub trait VlcGlFilterOps: fmt::Debug + Send + Sync {
    /// Draw the result of the filter to the current framebuffer.
    fn draw(
        &mut self,
        filter: &mut VlcGlFilter,
        pic: &VlcGlPicture,
        meta: &VlcGlInputMeta,
    ) -> VlcResult<()>;

    /// Free filter-specific resources.
    fn close(&mut self, _filter: &mut VlcGlFilter) {}

    /// Request a responsive filter to adapt its output size.
    fn request_output_size(
        &mut self,
        _filter: &mut VlcGlFilter,
        _size_out: &mut VlcGlTexSize,
        _optimal_in: &mut VlcGlTexSize,
    ) -> bool {
        false
    }

    /// Notify the filter that its input texture size has changed.
    fn on_input_size_change(&mut self, _filter: &mut VlcGlFilter, _size: &VlcGlTexSize) {}
}

/// Public OpenGL filter handle (`struct vlc_gl_filter` from `vlc_opengl_filter.h`).
#[derive(Debug, Default)]
pub struct VlcGlFilter {
    pub module_name: Option<String>,
    pub gl: VlcGlContext,
    pub sampler: Option<VlcGlSampler>,
    pub config: VlcGlFilterConfig,
    pub ops: Option<Box<dyn VlcGlFilterOps>>,
}

/// Activation callback signature (`vlc_gl_filter_open_fn`).
pub type VlcGlFilterOpenFn = fn(
    filter: &mut VlcGlFilter,
    config: &ConfigChain,
    sampler: Option<&VlcGlSampler>,
    size_out: &mut VlcGlTexSize,
) -> VlcResult<()>;

/// Pure-Rust module registry replacing `vlc_module_load(..., "opengl filter", ...)`.
#[derive(Default)]
pub struct VlcGlFilterRegistry {
    modules: HashMap<String, VlcGlFilterOpenFn>,
}

impl fmt::Debug for VlcGlFilterRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGlFilterRegistry")
            .field("module_count", &self.modules.len())
            .finish()
    }
}

impl VlcGlFilterRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, name: impl Into<String>, open_fn: VlcGlFilterOpenFn) {
        self.modules.insert(name.into(), open_fn);
    }

    pub fn get(&self, name: &str) -> Option<VlcGlFilterOpenFn> {
        self.modules.get(name).copied()
    }
}

/// Private OpenGL filter state (`struct vlc_gl_filter_priv` from `filter_priv.h`).
#[derive(Debug, Default)]
pub struct VlcGlFilterPriv {
    pub filter: VlcGlFilter,

    pub api: VlcGlApi,

    /// Output texture dimensions (for a blend filter, matches the previous filter's `size_out`).
    pub size_out: VlcGlTexSize,

    /// Output dimensions chosen by the filter when it was opened.
    pub size_default: VlcGlTexSize,

    pub glfmt_in: VlcGlFormat,

    /// Output plane descriptors, independent of whether textures are owned by this filter.
    pub plane_count: u32,
    pub plane_widths: [GLsizei; PICTURE_PLANE_MAX],
    pub plane_heights: [GLsizei; PICTURE_PLANE_MAX],

    /// Framebuffer objects owned by this filter (must be deleted on close).
    pub framebuffers_out: [GLuint; PICTURE_PLANE_MAX],

    /// Output textures owned by this filter (attached to `framebuffers_out[i]`).
    pub textures_out: [GLuint; PICTURE_PLANE_MAX],
    pub tex_widths: [GLsizei; PICTURE_PLANE_MAX],
    pub tex_heights: [GLsizei; PICTURE_PLANE_MAX],
    pub tex_count: u32,

    /// Multisampling resources used when `filter.config.msaa_level != 0`.
    pub framebuffer_msaa: GLuint,
    pub renderbuffer_msaa: GLuint,

    /// Blend subfilters attached to their non-blend parent instead of the filter chain.
    pub blend_subfilters: Vec<VlcGlFilterPriv>,

    pub has_picture: bool,
}

impl VlcGlFilterPriv {
    /// Safe equivalent of `vlc_gl_filter_PRIV` returning an immutable view of the public filter.
    pub fn as_filter(&self) -> &VlcGlFilter {
        &self.filter
    }

    /// Safe equivalent of `vlc_gl_filter_PRIV` returning a mutable view of the public filter.
    pub fn as_filter_mut(&mut self) -> &mut VlcGlFilter {
        &mut self.filter
    }

    fn delete_framebuffers_out(&mut self) {
        let count = (self.tex_count as usize).min(PICTURE_PLANE_MAX);
        if count == 0 {
            return;
        }
        self.api
            .vt
            .delete_framebuffers(&self.framebuffers_out[..count]);
        self.api.vt.delete_textures(&self.textures_out[..count]);
        self.framebuffers_out[..count].fill(0);
        self.textures_out[..count].fill(0);
        self.tex_count = 0;
    }

    fn delete_framebuffer_msaa(&mut self) {
        if self.framebuffer_msaa != 0 {
            self.api.vt.delete_framebuffers(&[self.framebuffer_msaa]);
            self.framebuffer_msaa = 0;
        }
        if self.renderbuffer_msaa != 0 {
            self.api.vt.delete_renderbuffers(&[self.renderbuffer_msaa]);
            self.renderbuffer_msaa = 0;
        }
    }

    fn init_plane(&mut self, plane: usize, width: GLsizei, height: GLsizei) -> VlcResult<()> {
        let framebuffer = self.framebuffers_out[plane];
        let texture = self.textures_out[plane];

        let vt = &mut self.api.vt;
        vt.bind_texture(GL_TEXTURE_2D, texture);
        vt.tex_image_2d(
            GL_TEXTURE_2D,
            0,
            GL_RGBA,
            width,
            height,
            0,
            GL_RGBA,
            GL_UNSIGNED_BYTE,
        );
        vt.tex_parameter_i(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        vt.tex_parameter_i(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        // iOS needs GL_CLAMP_TO_EDGE or power-of-two textures
        vt.tex_parameter_i(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        vt.tex_parameter_i(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);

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
                "incomplete output framebuffer for plane {plane}: 0x{status:x}"
            )));
        }

        Ok(())
    }

    fn init_framebuffers_out(&mut self) -> VlcResult<()> {
        if self.size_out.is_empty() {
            return Err(VlcError::InvalidArg(
                "output size must be non-zero before framebuffer init".to_string(),
            ));
        }
        if self.tex_count != 0 {
            return Err(VlcError::InvalidArg(
                "output framebuffers already initialized".to_string(),
            ));
        }

        let desired_count = if self.filter.config.filter_planes {
            self.glfmt_in.tex_count
        } else {
            1
        };
        if desired_count == 0 || (desired_count as usize) > PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "invalid output texture count: {desired_count}"
            )));
        }

        let count = desired_count as usize;
        self.tex_count = desired_count;
        self.api
            .vt
            .gen_framebuffers(&mut self.framebuffers_out[..count]);
        self.api.vt.gen_textures(&mut self.textures_out[..count]);

        self.tex_widths[..count].copy_from_slice(&self.plane_widths[..count]);
        self.tex_heights[..count].copy_from_slice(&self.plane_heights[..count]);

        for i in 0..count {
            let w = self.tex_widths[i];
            let h = self.tex_heights[i];
            if let Err(err) = self.init_plane(i, w, h) {
                self.delete_framebuffers_out();
                return Err(err);
            }
        }

        Ok(())
    }

    fn init_framebuffer_msaa(&mut self, msaa_level: u32) -> VlcResult<()> {
        if msaa_level == 0 {
            return Err(VlcError::InvalidArg(
                "msaa_level must be non-zero".to_string(),
            ));
        }
        if self.size_out.is_empty() {
            return Err(VlcError::InvalidArg(
                "output size must be non-zero before MSAA framebuffer init".to_string(),
            ));
        }

        let width = self.size_out.width as GLsizei;
        let height = self.size_out.height as GLsizei;

        let mut rbo = [0 as GLuint; 1];
        self.api.vt.gen_renderbuffers(&mut rbo);
        self.renderbuffer_msaa = rbo[0];
        self.api
            .vt
            .bind_renderbuffer(GL_RENDERBUFFER, self.renderbuffer_msaa);
        self.api.vt.renderbuffer_storage_multisample(
            GL_RENDERBUFFER,
            msaa_level,
            GL_RGBA8,
            width,
            height,
        );

        let mut fbo = [0 as GLuint; 1];
        self.api.vt.gen_framebuffers(&mut fbo);
        self.framebuffer_msaa = fbo[0];
        self.api
            .vt
            .bind_framebuffer(GL_FRAMEBUFFER, self.framebuffer_msaa);
        self.api.vt.framebuffer_renderbuffer(
            GL_FRAMEBUFFER,
            GL_COLOR_ATTACHMENT0,
            GL_RENDERBUFFER,
            self.renderbuffer_msaa,
        );

        let status = self.api.vt.check_framebuffer_status(GL_FRAMEBUFFER);
        if status != GL_FRAMEBUFFER_COMPLETE {
            self.delete_framebuffer_msaa();
            return Err(VlcError::Generic(format!(
                "incomplete MSAA framebuffer: 0x{status:x}"
            )));
        }

        Ok(())
    }
}

/// Safe identity accessor mirroring `vlc_gl_filter_PRIV` in `filter_priv.h`.
pub fn vlc_gl_filter_priv(priv_filter: &mut VlcGlFilterPriv) -> &mut VlcGlFilterPriv {
    priv_filter
}

/// Allocates and initializes a new OpenGL filter (`vlc_gl_filter_New`).
pub fn vlc_gl_filter_new(gl: &VlcGlContext) -> VlcResult<VlcGlFilterPriv> {
    let api = VlcGlApi::init(gl)?;
    Ok(VlcGlFilterPriv {
        filter: VlcGlFilter {
            module_name: None,
            gl: gl.clone(),
            sampler: None,
            config: VlcGlFilterConfig::default(),
            ops: None,
        },
        api,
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
        blend_subfilters: Vec::new(),
        has_picture: false,
    })
}

/// Loads and activates an OpenGL filter module by name (`vlc_gl_filter_LoadModule`).
pub fn vlc_gl_filter_load_module(
    registry: &VlcGlFilterRegistry,
    name: Option<&str>,
    priv_filter: &mut VlcGlFilterPriv,
    config: &ConfigChain,
    sampler: Option<VlcGlSampler>,
    size_out: &mut VlcGlTexSize,
) -> VlcResult<()> {
    let mod_name = name.ok_or_else(|| {
        VlcError::InvalidArg("opengl filter module name must be specified".to_string())
    })?;
    let open_fn = registry
        .get(mod_name)
        .ok_or_else(|| VlcError::NotFound(format!("opengl filter module '{mod_name}'")))?;

    open_fn(&mut priv_filter.filter, config, sampler.as_ref(), size_out)?;
    if priv_filter.filter.ops.is_none() {
        return Err(VlcError::Generic(format!(
            "opengl filter '{mod_name}' did not register ops"
        )));
    }
    priv_filter.filter.module_name = Some(mod_name.to_string());
    priv_filter.filter.sampler = sampler;
    Ok(())
}

/// Releases a filter, its subfilters, and all owned GL resources (`vlc_gl_filter_Delete`).
pub fn vlc_gl_filter_delete(mut priv_filter: VlcGlFilterPriv) {
    if let Some(mut ops) = priv_filter.filter.ops.take() {
        ops.close(&mut priv_filter.filter);
    }
    priv_filter.filter.module_name = None;
    priv_filter.filter.sampler = None;

    for subfilter in std::mem::take(&mut priv_filter.blend_subfilters) {
        vlc_gl_filter_delete(subfilter);
    }

    if priv_filter.tex_count > 0 {
        priv_filter.delete_framebuffers_out();
    }

    if priv_filter.filter.config.msaa_level > 0 {
        priv_filter.delete_framebuffer_msaa();
    }
}

/// Initializes MSAA and (when `has_out` is true) output framebuffers/textures
/// (`vlc_gl_filter_InitFramebuffers`; parameter named `is_last` in `filter_priv.h`
/// and `has_out` in `filter.c`).
pub fn vlc_gl_filter_init_framebuffers(
    priv_filter: &mut VlcGlFilterPriv,
    has_out: bool,
) -> VlcResult<()> {
    let msaa_level = priv_filter.filter.config.msaa_level;
    if msaa_level > 0 {
        priv_filter.init_framebuffer_msaa(msaa_level)?;
    }

    // Every non-blend filter needs its own framebuffer, except the last one.
    if has_out {
        if let Err(err) = priv_filter.init_framebuffers_out() {
            if msaa_level > 0 {
                priv_filter.delete_framebuffer_msaa();
            }
            return Err(err);
        }
    }

    Ok(())
}

/// Recomputes `plane_count`, `plane_widths`, and `plane_heights` after `size_out`
/// changes (`vlc_gl_filter_InitPlaneSizes`).
pub fn vlc_gl_filter_init_plane_sizes(priv_filter: &mut VlcGlFilterPriv) {
    if priv_filter.filter.config.filter_planes {
        let count = (priv_filter.glfmt_in.tex_count as usize).min(PICTURE_PLANE_MAX);
        priv_filter.plane_count = count as u32;
        let base_w = priv_filter.glfmt_in.tex_widths[0] as i64;
        let base_h = priv_filter.glfmt_in.tex_heights[0] as i64;

        for i in 0..count {
            priv_filter.plane_widths[i] = if base_w > 0 {
                ((priv_filter.size_out.width as i64 * priv_filter.glfmt_in.tex_widths[i] as i64)
                    / base_w) as GLsizei
            } else {
                0
            };
            priv_filter.plane_heights[i] = if base_h > 0 {
                ((priv_filter.size_out.height as i64
                    * priv_filter.glfmt_in.tex_heights[i] as i64)
                    / base_h) as GLsizei
            } else {
                0
            };
        }
    } else {
        priv_filter.plane_count = 1;
        priv_filter.plane_widths[0] = priv_filter.size_out.width as GLsizei;
        priv_filter.plane_heights[0] = priv_filter.size_out.height as GLsizei;
    }
}

/// Applies an updated `size_out` to plane dimensions, MSAA renderbuffers, and
/// output textures (`vlc_gl_filter_ApplyOutputSize`).
pub fn vlc_gl_filter_apply_output_size(priv_filter: &mut VlcGlFilterPriv) -> VlcResult<()> {
    vlc_gl_filter_init_plane_sizes(priv_filter);

    let err_before = priv_filter.api.vt.get_error();
    if err_before != GL_NO_ERROR {
        return Err(VlcError::Generic(format!(
            "pre-existing GL error before ApplyOutputSize: 0x{err_before:x}"
        )));
    }

    let msaa_level = priv_filter.filter.config.msaa_level;
    if msaa_level > 0 {
        let width = priv_filter.size_out.width as GLsizei;
        let height = priv_filter.size_out.height as GLsizei;
        let rbo = priv_filter.renderbuffer_msaa;
        priv_filter.api.vt.bind_renderbuffer(GL_RENDERBUFFER, rbo);
        priv_filter.api.vt.renderbuffer_storage_multisample(
            GL_RENDERBUFFER,
            msaa_level,
            GL_RGBA8,
            width,
            height,
        );
    }

    let tex_count = (priv_filter.tex_count as usize).min(PICTURE_PLANE_MAX);
    if tex_count > 0 {
        priv_filter.tex_widths[..tex_count].copy_from_slice(&priv_filter.plane_widths[..tex_count]);
        priv_filter.tex_heights[..tex_count]
            .copy_from_slice(&priv_filter.plane_heights[..tex_count]);

        for plane in 0..tex_count {
            let tex = priv_filter.textures_out[plane];
            let w = priv_filter.tex_widths[plane];
            let h = priv_filter.tex_heights[plane];
            priv_filter.api.vt.bind_texture(GL_TEXTURE_2D, tex);
            priv_filter.api.vt.tex_image_2d(
                GL_TEXTURE_2D,
                0,
                GL_RGBA,
                w,
                h,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
            );
        }
    }

    let err_after = priv_filter.api.vt.get_error();
    if err_after != GL_NO_ERROR {
        return Err(VlcError::Generic(format!(
            "GL error during ApplyOutputSize: 0x{err_after:x}"
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    use super::*;

    #[derive(Debug)]
    struct DummyFilterOps {
        closed: Arc<AtomicBool>,
    }

    impl VlcGlFilterOps for DummyFilterOps {
        fn draw(
            &mut self,
            _filter: &mut VlcGlFilter,
            _pic: &VlcGlPicture,
            _meta: &VlcGlInputMeta,
        ) -> VlcResult<()> {
            Ok(())
        }

        fn close(&mut self, _filter: &mut VlcGlFilter) {
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    fn open_planar_dummy(
        filter: &mut VlcGlFilter,
        _config: &ConfigChain,
        _sampler: Option<&VlcGlSampler>,
        size_out: &mut VlcGlTexSize,
    ) -> VlcResult<()> {
        filter.config.filter_planes = true;
        filter.config.msaa_level = 4;
        size_out.width = 1920;
        size_out.height = 1080;
        filter.ops = Some(Box::new(DummyFilterOps {
            closed: Arc::new(AtomicBool::new(false)),
        }));
        Ok(())
    }

    #[test]
    fn plane_sizes_scale_for_planar_and_non_planar_filters() {
        let gl = VlcGlContext::default();
        let mut priv_filter = vlc_gl_filter_new(&gl).expect("filter allocation should succeed");
        priv_filter.size_out = VlcGlTexSize::new(1280, 720);

        // Non-planar RGBA output uses a single plane at full size_out.
        vlc_gl_filter_init_plane_sizes(&mut priv_filter);
        assert_eq!(priv_filter.plane_count, 1);
        assert_eq!(priv_filter.plane_widths[0], 1280);
        assert_eq!(priv_filter.plane_heights[0], 720);

        // Planar YUV 4:2:0 scales chroma planes proportionally to plane 0.
        priv_filter.filter.config.filter_planes = true;
        priv_filter.glfmt_in.tex_count = 3;
        priv_filter.glfmt_in.tex_widths[..3].copy_from_slice(&[1920, 960, 960]);
        priv_filter.glfmt_in.tex_heights[..3].copy_from_slice(&[1080, 540, 540]);

        vlc_gl_filter_init_plane_sizes(&mut priv_filter);
        assert_eq!(priv_filter.plane_count, 3);
        assert_eq!(&priv_filter.plane_widths[..3], &[1280, 640, 640]);
        assert_eq!(&priv_filter.plane_heights[..3], &[720, 360, 360]);
    }

    #[test]
    fn framebuffer_init_apply_output_size_and_delete() {
        let gl = VlcGlContext::default();
        let mut priv_filter = vlc_gl_filter_new(&gl).expect("filter allocation should succeed");

        let mut registry = VlcGlFilterRegistry::new();
        registry.register("dummy_planar", open_planar_dummy);

        let mut size_out = VlcGlTexSize::default();
        vlc_gl_filter_load_module(
            &registry,
            Some("dummy_planar"),
            &mut priv_filter,
            &Vec::new(),
            None,
            &mut size_out,
        )
        .expect("module should load");

        priv_filter.size_out = size_out;
        priv_filter.glfmt_in.tex_count = 3;
        priv_filter.glfmt_in.tex_widths[..3].copy_from_slice(&[1920, 960, 960]);
        priv_filter.glfmt_in.tex_heights[..3].copy_from_slice(&[1080, 540, 540]);

        vlc_gl_filter_init_plane_sizes(&mut priv_filter);
        vlc_gl_filter_init_framebuffers(&mut priv_filter, true)
            .expect("framebuffers and MSAA renderbuffer should initialize");

        assert_eq!(priv_filter.tex_count, 3);
        assert_ne!(priv_filter.framebuffer_msaa, 0);
        assert_ne!(priv_filter.renderbuffer_msaa, 0);
        assert_eq!(&priv_filter.tex_widths[..3], &[1920, 960, 960]);

        priv_filter.size_out = VlcGlTexSize::new(640, 360);
        vlc_gl_filter_apply_output_size(&mut priv_filter)
            .expect("output resize should update textures and MSAA storage");
        assert_eq!(&priv_filter.tex_widths[..3], &[640, 320, 320]);
        assert_eq!(&priv_filter.tex_heights[..3], &[360, 180, 180]);

        let sub_closed = Arc::new(AtomicBool::new(false));
        let mut subfilter = vlc_gl_filter_new(&gl).expect("subfilter allocation should succeed");
        subfilter.filter.config.blend = true;
        subfilter.filter.ops = Some(Box::new(DummyFilterOps {
            closed: Arc::clone(&sub_closed),
        }));
        priv_filter.blend_subfilters.push(subfilter);

        vlc_gl_filter_delete(priv_filter);
        assert!(sub_closed.load(Ordering::SeqCst));
    }

    #[test]
    fn incomplete_fbo_rolls_back_msaa_and_rejects_missing_module() {
        let gl = VlcGlContext::default();
        let mut priv_filter = vlc_gl_filter_new(&gl).expect("filter allocation should succeed");
        priv_filter.filter.config.msaa_level = 4;
        priv_filter.size_out = VlcGlTexSize::new(800, 600);

        let mut custom_vt = InMemoryGlVtable::default();
        custom_vt.force_incomplete_fbo = true;
        priv_filter.api = VlcGlApi::init_with_vtable(&gl, Box::new(custom_vt)).unwrap();

        let err = vlc_gl_filter_init_framebuffers(&mut priv_filter, true)
            .expect_err("incomplete FBO must fail cleanly");
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(priv_filter.framebuffer_msaa, 0);
        assert_eq!(priv_filter.renderbuffer_msaa, 0);

        let empty_registry = VlcGlFilterRegistry::new();
        let mut size_out = VlcGlTexSize::default();
        let load_err = vlc_gl_filter_load_module(
            &empty_registry,
            Some("missing"),
            &mut priv_filter,
            &Vec::new(),
            None,
            &mut size_out,
        )
        .expect_err("unregistered module should return NotFound");
        assert!(matches!(load_err, VlcError::NotFound(_)));
    }
}
