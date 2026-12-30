//! Pure-Rust port of `videolan/vlc` header `modules/video_output/opengl/interop.h`
//! (Private OpenGL interop lifecycle and texture management interface).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_output/opengl/interop.h`
//!   (with companion contracts from `include/vlc_opengl_interop.h` and
//!   `modules/video_output/opengl/interop.c`)
//! - Copyright (C) 2019 Videolabs
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`),
//!   also compatible with `GPL-2.0-or-later` in MediaStrike.
//!
//! Provides the private OpenGL interop structures and lifecycle/texture helpers
//! (`vlc_gl_interop_New`, `vlc_gl_interop_NewForSubpictures`,
//! `vlc_gl_interop_Delete`, `vlc_gl_interop_GenerateTextures`,
//! `vlc_gl_interop_DeleteTextures`) bridging VLC video frames to OpenGL
//! textures.

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Maximum number of picture planes supported by VLC (`PICTURE_PLANE_MAX`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Module capability string for hardware/opaque OpenGL interop (`"glinterop"`).
pub const VLC_GL_INTEROP_HW_CAPABILITY: &str = "glinterop";

/// Module capability string for software OpenGL interop (`"opengl sw interop"`).
pub const VLC_GL_INTEROP_SW_CAPABILITY: &str = "opengl sw interop";

/// OpenGL scalar types mirroring `<GL/gl.h>` / `<GLES2/gl2.h>`.
#[allow(non_camel_case_types)]
pub type GLuint = u32;
#[allow(non_camel_case_types)]
pub type GLint = i32;
#[allow(non_camel_case_types)]
pub type GLsizei = i32;
#[allow(non_camel_case_types)]
pub type GLenum = u32;

/// OpenGL constants used by `interop.c` / `gl_common.h`.
pub const GL_NO_ERROR: GLenum = 0;
pub const GL_TEXTURE_2D: GLenum = 0x0DE1;
pub const GL_TEXTURE_RECTANGLE: GLenum = 0x84F5;
pub const GL_TEXTURE_EXTERNAL_OES: GLenum = 0x8D65;
pub const GL_LINEAR: GLint = 0x2601;
pub const GL_CLAMP_TO_EDGE: GLint = 0x812F;
pub const GL_TEXTURE_MAG_FILTER: GLenum = 0x2800;
pub const GL_TEXTURE_MIN_FILTER: GLenum = 0x2801;
pub const GL_TEXTURE_WRAP_S: GLenum = 0x2802;
pub const GL_TEXTURE_WRAP_T: GLenum = 0x2803;
pub const GL_RED: GLenum = 0x1903;
pub const GL_RG: GLenum = 0x8227;
pub const GL_RGBA: GLenum = 0x1908;
pub const GL_BGRA: GLenum = 0x80E1;
pub const GL_RED_INTEGER: GLenum = 0x8D94;
pub const GL_LUMINANCE: GLenum = 0x1909;
pub const GL_LUMINANCE_ALPHA: GLenum = 0x190A;
pub const GL_TEXTURE_RED_SIZE: GLenum = 0x805C;
pub const GL_TEXTURE_LUMINANCE_SIZE: GLenum = 0x8060;

/// FourCC code for packed 32-bit RGBA (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
/// FourCC code for packed 32-bit BGRA (`VLC_CODEC_BGRA`).
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
/// FourCC code for planar 4:2:0 YUV (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// FourCC code for semi-planar 4:2:0 YUV (`VLC_CODEC_NV12`).
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");

/// Lightweight VLC object metadata mirroring `struct vlc_object_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcObjectHeader {
    pub object_name: String,
    pub parent_name: Option<String>,
}

impl VlcObjectHeader {
    /// Creates object metadata with the given object name.
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            parent_name: None,
        }
    }

    /// Creates child object metadata inheriting `parent`'s object name.
    pub fn with_parent(object_name: impl Into<String>, parent: Option<&Self>) -> Self {
        Self {
            object_name: object_name.into(),
            parent_name: parent.map(|p| p.object_name.clone()),
        }
    }
}

/// Video orientation matching `video_orientation_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftTop,
    LeftBottom,
    RightTop,
    RightBottom,
}

/// Video format description mirroring `video_format_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
    pub orientation: VideoOrientation,
    pub plane_count: u8,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::default(),
            orientation: VideoOrientation::TopLeft,
            plane_count: 0,
        }
    }
}

impl VideoFormat {
    /// Initializes a `VideoFormat` (`video_format_Init`) for `chroma` and dimensions.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::default(),
            orientation: VideoOrientation::TopLeft,
            plane_count: default_plane_count(chroma),
        }
    }

    /// Overrides the inferred plane count (`0` marks an opaque hardware chroma).
    pub const fn with_plane_count(mut self, plane_count: u8) -> Self {
        self.plane_count = plane_count;
        self
    }

    /// Returns `true` when `chroma` represents an opaque hardware surface (`plane_count == 0`).
    pub const fn is_opaque(&self) -> bool {
        self.plane_count == 0
    }
}

/// Infers VLC plane count for well-known software chromas; returns `0` otherwise.
pub const fn default_plane_count(chroma: VlcFourcc) -> u8 {
    match chroma.to_bytes() {
        [b'R', b'G', b'B', b'A']
        | [b'B', b'G', b'R', b'A']
        | [b'R', b'V', b'3', b'2']
        | [b'R', b'V', b'2', b'4']
        | [b'Y', b'U', b'Y', b'2']
        | [b'U', b'Y', b'V', b'Y']
        | [b'G', b'R', b'E', b'Y'] => 1,
        [b'N', b'V', b'1', b'2']
        | [b'N', b'V', b'2', b'1']
        | [b'P', b'0', b'1', b'0']
        | [b'P', b'0', b'1', b'6'] => 2,
        [b'I', b'4', b'2', b'0']
        | [b'Y', b'V', b'1', b'2']
        | [b'I', b'4', b'2', b'2']
        | [b'I', b'4', b'4', b'4'] => 3,
        [b'Y', b'U', b'V', b'A'] => 4,
        _ => 0,
    }
}

/// Decoder video context descriptor mirroring `vlc_video_context`.
#[derive(Clone)]
pub struct VlcVideoContext {
    pub device_type: String,
    data: Option<Arc<dyn Any + Send + Sync>>,
}

impl fmt::Debug for VlcVideoContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVideoContext")
            .field("device_type", &self.device_type)
            .field("has_data", &self.data.is_some())
            .finish()
    }
}

impl VlcVideoContext {
    /// Creates a new video context for the given hardware device type.
    pub fn new(device_type: impl Into<String>) -> Self {
        Self {
            device_type: device_type.into(),
            data: None,
        }
    }

    /// Attaches shared typed decoder private data (`vlc_video_context_GetPrivate`).
    pub fn with_private<T: Any + Send + Sync>(mut self, private: T) -> Self {
        self.data = Some(Arc::new(private));
        self
    }

    /// Returns a reference to the attached typed private data if it matches `T`.
    pub fn private<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.data.as_deref().and_then(|d| d.downcast_ref::<T>())
    }
}

/// Video picture buffer mirroring `picture_t` passed to `update_textures`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlPicture {
    pub format: VideoFormat,
    pub planes: Vec<VlcFrame>,
    pub pitches: [usize; PICTURE_PLANE_MAX],
    pub lines: [usize; PICTURE_PLANE_MAX],
}

impl VlcGlPicture {
    /// Creates a picture with the given format and plane buffers.
    pub fn new(format: VideoFormat, planes: Vec<VlcFrame>) -> Self {
        Self {
            format,
            planes,
            pitches: [0; PICTURE_PLANE_MAX],
            lines: [0; PICTURE_PLANE_MAX],
        }
    }
}

/// OpenGL API profile (`vlc_gl_api_type` in `vlc_opengl.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcGlApiType {
    #[default]
    OpenGL,
    OpenGLES2,
}

/// Safe OpenGL texture vtable mirroring the subset of GL functions resolved by
/// `OPENGL_VTABLE_F` in `modules/video_output/opengl/interop.c`.
pub trait GlTextureBackend: Send + Sync {
    fn gen_textures(&mut self, textures: &mut [GLuint]);
    fn delete_textures(&mut self, textures: &[GLuint]);
    fn bind_texture(&mut self, target: GLenum, texture: GLuint);
    fn tex_image_2d(
        &mut self,
        target: GLenum,
        level: GLint,
        internal_format: GLint,
        width: GLsizei,
        height: GLsizei,
        border: GLint,
        format: GLenum,
        tex_type: GLenum,
        pixels: Option<&[u8]>,
    );
    fn tex_parameter_i(&mut self, target: GLenum, pname: GLenum, param: GLint);
    fn get_error(&mut self) -> GLenum;
    fn get_tex_level_parameter_iv(
        &mut self,
        target: GLenum,
        level: GLint,
        pname: GLenum,
    ) -> Option<GLint>;
}

/// Lightweight in-memory [`GlTextureBackend`] recording texture allocations,
/// parameter bindings, and errors for deterministic pure-Rust execution.
#[derive(Debug, Default)]
pub struct InMemoryGlBackend {
    next_id: GLuint,
    pub bound_textures: Vec<(GLenum, GLuint)>,
    pub allocated_ids: Vec<GLuint>,
    pub deleted_ids: Vec<GLuint>,
    pub parameters: Vec<(GLenum, GLenum, GLint)>,
    pub tex_images: Vec<(GLenum, GLint, GLint, GLsizei, GLsizei, GLenum, GLenum)>,
    pub pending_errors: Vec<GLenum>,
    pub level_red_size: GLint,
    pub level_luminance_size: GLint,
    pub support_level_query: bool,
}

impl InMemoryGlBackend {
    /// Creates a new in-memory GL texture backend with `GetTexLevelParameteriv`
    /// returning 8-bit component sizes by default.
    pub fn new() -> Self {
        Self {
            next_id: 1,
            bound_textures: Vec::new(),
            allocated_ids: Vec::new(),
            deleted_ids: Vec::new(),
            parameters: Vec::new(),
            tex_images: Vec::new(),
            pending_errors: Vec::new(),
            level_red_size: 8,
            level_luminance_size: 8,
            support_level_query: true,
        }
    }
}

impl GlTextureBackend for InMemoryGlBackend {
    fn gen_textures(&mut self, textures: &mut [GLuint]) {
        for slot in textures.iter_mut() {
            let id = self.next_id;
            self.next_id = self.next_id.saturating_add(1).max(1);
            *slot = id;
            self.allocated_ids.push(id);
        }
    }

    fn delete_textures(&mut self, textures: &[GLuint]) {
        self.deleted_ids.extend_from_slice(textures);
    }

    fn bind_texture(&mut self, target: GLenum, texture: GLuint) {
        self.bound_textures.push((target, texture));
    }

    fn tex_image_2d(
        &mut self,
        target: GLenum,
        level: GLint,
        internal_format: GLint,
        width: GLsizei,
        height: GLsizei,
        _border: GLint,
        format: GLenum,
        tex_type: GLenum,
        _pixels: Option<&[u8]>,
    ) {
        self.tex_images.push((
            target,
            level,
            internal_format,
            width,
            height,
            format,
            tex_type,
        ));
    }

    fn tex_parameter_i(&mut self, target: GLenum, pname: GLenum, param: GLint) {
        self.parameters.push((target, pname, param));
    }

    fn get_error(&mut self) -> GLenum {
        if self.pending_errors.is_empty() {
            GL_NO_ERROR
        } else {
            self.pending_errors.remove(0)
        }
    }

    fn get_tex_level_parameter_iv(
        &mut self,
        _target: GLenum,
        _level: GLint,
        pname: GLenum,
    ) -> Option<GLint> {
        if !self.support_level_query {
            return None;
        }
        match pname {
            GL_TEXTURE_RED_SIZE => Some(self.level_red_size),
            GL_TEXTURE_LUMINANCE_SIZE => Some(self.level_luminance_size),
            _ => Some(0),
        }
    }
}

/// OpenGL context handle mirroring `struct vlc_gl_t`.
#[derive(Clone)]
pub struct VlcGl {
    pub obj: VlcObjectHeader,
    pub api_type: VlcGlApiType,
    backend: Arc<Mutex<dyn GlTextureBackend>>,
}

impl fmt::Debug for VlcGl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGl")
            .field("obj", &self.obj)
            .field("api_type", &self.api_type)
            .finish()
    }
}

impl VlcGl {
    /// Creates a [`VlcGl`] context backed by the given [`GlTextureBackend`].
    pub fn new(
        name: impl Into<String>,
        api_type: VlcGlApiType,
        backend: Arc<Mutex<dyn GlTextureBackend>>,
    ) -> Self {
        Self {
            obj: VlcObjectHeader::new(name),
            api_type,
            backend,
        }
    }

    /// Creates a [`VlcGl`] context using a fresh [`InMemoryGlBackend`].
    pub fn with_in_memory_backend(name: impl Into<String>, api_type: VlcGlApiType) -> Self {
        Self::new(name, api_type, Arc::new(Mutex::new(InMemoryGlBackend::new())))
    }

    /// Returns a cloned handle to the underlying GL texture backend.
    pub fn backend(&self) -> Arc<Mutex<dyn GlTextureBackend>> {
        Arc::clone(&self.backend)
    }
}

/// Per-plane texture scaling and format configuration (`struct vlc_gl_tex_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcGlTexCfg {
    pub w: VlcRational,
    pub h: VlcRational,
    pub internal: GLint,
    pub format: GLenum,
    pub tex_type: GLenum,
}

impl Default for VlcGlTexCfg {
    fn default() -> Self {
        Self {
            w: VlcRational::new(1, 1),
            h: VlcRational::new(1, 1),
            internal: 0,
            format: 0,
            tex_type: 0,
        }
    }
}

/// Callback signature to allocate storage for bound textures.
pub type AllocateTexturesFn =
    fn(&VlcGlInterop, &mut [GLuint], &[GLsizei], &[GLsizei]) -> VlcResult<()>;

/// Callback signature to deallocate per-plane texture resources before deletion.
pub type DeallocateTexturesFn = fn(&VlcGlInterop, &mut [GLuint]);

/// Callback signature to upload a picture into the bound textures.
pub type UpdateTexturesFn = fn(
    &VlcGlInterop,
    &[GLuint],
    &[GLsizei],
    &[GLsizei],
    &VlcGlPicture,
    Option<&[usize]>,
) -> VlcResult<()>;

/// Callback signature returning an optional column-major 2x3 texture transform matrix.
pub type GetTransformMatrixFn = fn(&VlcGlInterop) -> Option<[f32; 6]>;

/// Callback signature invoked before destroying the interop instance.
pub type InteropCloseFn = fn(&mut VlcGlInterop);

/// Operations vtable for a [`VlcGlInterop`] (`struct vlc_gl_interop_ops`).
#[derive(Copy, Clone)]
pub struct VlcGlInteropOps {
    pub allocate_textures: Option<AllocateTexturesFn>,
    pub deallocate_textures: Option<DeallocateTexturesFn>,
    pub update_textures: UpdateTexturesFn,
    pub get_transform_matrix: Option<GetTransformMatrixFn>,
    pub close: Option<InteropCloseFn>,
}

impl fmt::Debug for VlcGlInteropOps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGlInteropOps")
            .field("has_allocate_textures", &self.allocate_textures.is_some())
            .field("has_deallocate_textures", &self.deallocate_textures.is_some())
            .field("has_get_transform_matrix", &self.get_transform_matrix.is_some())
            .field("has_close", &self.close.is_some())
            .finish()
    }
}

/// Activation function for OpenGL interop implementations (`vlc_gl_interop_probe`).
#[allow(non_camel_case_types)]
pub type vlc_gl_interop_probe = fn(&mut VlcGlInterop) -> VlcResult<()>;

/// Registered OpenGL interop module descriptor.
#[derive(Clone)]
pub struct VlcGlInteropModule {
    pub capability: String,
    pub name: String,
    pub priority: i32,
    pub open: vlc_gl_interop_probe,
}

impl fmt::Debug for VlcGlInteropModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGlInteropModule")
            .field("capability", &self.capability)
            .field("name", &self.name)
            .field("priority", &self.priority)
            .finish()
    }
}

impl VlcGlInteropModule {
    /// Creates an interop module descriptor for the specified capability (`"glinterop"` or `"opengl sw interop"`).
    pub fn new(
        capability: impl Into<String>,
        name: impl Into<String>,
        priority: i32,
        open: vlc_gl_interop_probe,
    ) -> Self {
        Self {
            capability: capability.into(),
            name: name.into(),
            priority,
            open,
        }
    }
}

/// OpenGL picture-to-texture interop instance (`struct vlc_gl_interop`).
pub struct VlcGlInterop {
    pub obj: VlcObjectHeader,
    pub module_name: Option<String>,
    pub gl: VlcGl,
    pub tex_target: GLenum,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx: Option<VlcVideoContext>,
    pub handle_texs_gen: bool,
    pub texs: [VlcGlTexCfg; PICTURE_PLANE_MAX],
    pub tex_count: usize,
    pub ops: Option<VlcGlInteropOps>,
    priv_data: Option<Box<dyn Any + Send + Sync>>,
    closed: bool,
}

impl fmt::Debug for VlcGlInterop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGlInterop")
            .field("obj", &self.obj)
            .field("module_name", &self.module_name)
            .field("tex_target", &self.tex_target)
            .field("fmt_in", &self.fmt_in)
            .field("fmt_out", &self.fmt_out)
            .field("vctx", &self.vctx)
            .field("handle_texs_gen", &self.handle_texs_gen)
            .field("tex_count", &self.tex_count)
            .field("ops", &self.ops)
            .field("has_priv", &self.priv_data.is_some())
            .field("closed", &self.closed)
            .finish()
    }
}

impl VlcGlInterop {
    /// Creates an unprobed interop wrapper around `gl` and `fmt`.
    fn new_unprobed(gl: VlcGl, fmt: &VideoFormat) -> Self {
        let obj = VlcObjectHeader::with_parent("glinterop", Some(&gl.obj));
        Self {
            obj,
            module_name: None,
            gl,
            tex_target: GL_TEXTURE_2D,
            fmt_in: fmt.clone(),
            fmt_out: fmt.clone(),
            vctx: None,
            handle_texs_gen: false,
            texs: [VlcGlTexCfg::default(); PICTURE_PLANE_MAX],
            tex_count: 0,
            ops: None,
            priv_data: None,
            closed: false,
        }
    }

    /// Attaches typed private state (`void *priv`).
    pub fn set_priv<T: Any + Send + Sync>(&mut self, data: T) {
        self.priv_data = Some(Box::new(data));
    }

    /// Returns a shared reference to the typed private state if present and matching `T`.
    pub fn priv_ref<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.priv_data.as_deref().and_then(|b| b.downcast_ref::<T>())
    }

    /// Returns a mutable reference to the typed private state if present and matching `T`.
    pub fn priv_mut<T: Any + Send + Sync>(&mut self) -> Option<&mut T> {
        self.priv_data
            .as_deref_mut()
            .and_then(|b| b.downcast_mut::<T>())
    }

    /// Takes ownership of the typed private state if present and matching `T`.
    pub fn take_priv<T: Any + Send + Sync>(&mut self) -> Option<T> {
        if self.priv_data.as_deref().is_some_and(|b| b.is::<T>()) {
            self.priv_data
                .take()
                .and_then(|b| b.downcast::<T>().ok())
                .map(|boxed| *boxed)
        } else {
            None
        }
    }

    /// Queries the bit size per component for a GL texture format
    /// (`vlc_gl_interop_GetTexFormatSize` / `GetTexFormatSize`).
    ///
    /// Returns `-1` when the texture format is unsupported, `GetTexLevelParameteriv`
    /// is unavailable, or a GL error is raised during probing.
    pub fn get_tex_format_size(
        &self,
        target: GLenum,
        tex_format: GLenum,
        tex_internal: GLint,
        tex_type: GLenum,
    ) -> GLint {
        let (tex_param_size, mul) = match tex_format {
            GL_BGRA => (GL_TEXTURE_RED_SIZE, 4),
            GL_RED | GL_RED_INTEGER | GL_RG | GL_RGBA => (GL_TEXTURE_RED_SIZE, 1),
            GL_LUMINANCE | GL_LUMINANCE_ALPHA => (GL_TEXTURE_LUMINANCE_SIZE, 1),
            _ => return -1,
        };

        let backend = self.gl.backend();
        let Ok(mut gl) = backend.lock() else {
            return -1;
        };

        // Drain pre-existing GL errors before probing.
        while gl.get_error() != GL_NO_ERROR {}

        let mut tmp_tex = [0 as GLuint; 1];
        gl.gen_textures(&mut tmp_tex);
        gl.bind_texture(target, tmp_tex[0]);
        gl.tex_image_2d(
            target,
            0,
            tex_internal,
            64,
            64,
            0,
            tex_format,
            tex_type,
            None,
        );
        let size = gl.get_tex_level_parameter_iv(target, 0, tex_param_size);
        gl.delete_textures(&tmp_tex);

        let mut has_error = false;
        while gl.get_error() != GL_NO_ERROR {
            has_error = true;
        }

        if has_error {
            return -1;
        }

        match size {
            Some(s) if s > 0 => s * mul,
            Some(s) => s,
            None => -1,
        }
    }

    /// Invokes `ops.close` once if present and releases `vctx` and `priv_data`.
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;

        if let Some(close_fn) = self.ops.and_then(|ops| ops.close) {
            close_fn(self);
        }

        self.vctx = None;
        self.ops = None;
        self.priv_data = None;
        self.module_name = None;
    }
}

impl Drop for VlcGlInterop {
    fn drop(&mut self) {
        self.close();
    }
}

/// Helper for `vlc_gl_interop_GetTexFormatSize` from `<vlc_opengl_interop.h>`.
#[allow(non_snake_case)]
pub fn vlc_gl_interop_GetTexFormatSize(
    interop: &VlcGlInterop,
    target: GLenum,
    format: GLenum,
    internal: GLint,
    tex_type: GLenum,
) -> GLint {
    interop.get_tex_format_size(target, format, internal, tex_type)
}

fn probe_interop_modules(
    gl: &VlcGl,
    fmt: &VideoFormat,
    vctx: Option<&VlcVideoContext>,
    capability: &str,
    name: Option<&str>,
    strict_name: bool,
    modules: &[VlcGlInteropModule],
) -> VlcResult<VlcGlInterop> {
    let requested = match name {
        Some(n) if !n.is_empty() => Some(n),
        _ => None,
    };

    let mut candidates: Vec<(usize, &VlcGlInteropModule)> = modules
        .iter()
        .enumerate()
        .filter(|(_, m)| m.capability == capability)
        .filter(|(_, m)| match requested {
            Some(req) if strict_name || req != "any" => m.name == req,
            _ => true,
        })
        .collect();

    candidates.sort_by(|(idx_a, a), (idx_b, b)| {
        b.priority.cmp(&a.priority).then_with(|| idx_a.cmp(idx_b))
    });

    for (_, module) in candidates {
        let mut interop = VlcGlInterop::new_unprobed(gl.clone(), fmt);
        interop.vctx = vctx.cloned();
        if (module.open)(&mut interop).is_ok() {
            if interop.ops.is_none() {
                interop.close();
                return Err(VlcError::Generic(format!(
                    "interop module '{}' succeeded without setting ops",
                    module.name
                )));
            }
            if interop.tex_count > PICTURE_PLANE_MAX {
                interop.close();
                return Err(VlcError::InvalidArg(format!(
                    "interop module '{}' set tex_count {} exceeding PICTURE_PLANE_MAX ({})",
                    module.name, interop.tex_count, PICTURE_PLANE_MAX
                )));
            }
            interop.module_name = Some(module.name.clone());
            return Ok(interop);
        }
        interop.close();
    }

    Err(VlcError::NotFound(format!(
        "no '{capability}' module matched '{}'",
        requested.unwrap_or("any")
    )))
}

/// Creates and probes an OpenGL interop for `fmt` (`vlc_gl_interop_New`).
///
/// For opaque chromas (`fmt.plane_count == 0`), `context` is required and
/// `"glinterop"` modules are probed (optionally narrowed by `interop_name`).
/// For software chromas (`fmt.plane_count > 0`), `"opengl sw interop"` modules
/// are probed without holding `context`.
#[allow(non_snake_case)]
pub fn vlc_gl_interop_New(
    gl: &VlcGl,
    context: Option<&VlcVideoContext>,
    fmt: &VideoFormat,
    interop_name: Option<&str>,
    modules: &[VlcGlInteropModule],
) -> VlcResult<VlcGlInterop> {
    if fmt.chroma == VlcFourcc::default() {
        return Err(VlcError::Unsupported(
            "cannot create OpenGL interop for invalid/empty chroma".into(),
        ));
    }

    if fmt.is_opaque() {
        let ctx = context.ok_or_else(|| {
            VlcError::InvalidArg(
                "opaque video chroma requires a valid VlcVideoContext".into(),
            )
        })?;
        probe_interop_modules(
            gl,
            fmt,
            Some(ctx),
            VLC_GL_INTEROP_HW_CAPABILITY,
            interop_name,
            true,
            modules,
        )
    } else {
        probe_interop_modules(
            gl,
            fmt,
            None,
            VLC_GL_INTEROP_SW_CAPABILITY,
            None,
            false,
            modules,
        )
    }
}

/// Creates and probes a software RGBA OpenGL interop for subpictures
/// (`vlc_gl_interop_NewForSubpictures`).
#[allow(non_snake_case)]
pub fn vlc_gl_interop_NewForSubpictures(
    gl: &VlcGl,
    modules: &[VlcGlInteropModule],
) -> VlcResult<VlcGlInterop> {
    let fmt = VideoFormat::new(VLC_CODEC_RGBA, 0, 0);
    probe_interop_modules(
        gl,
        &fmt,
        None,
        VLC_GL_INTEROP_SW_CAPABILITY,
        Some("sw"),
        true,
        modules,
    )
}

/// Closes and destroys an OpenGL interop instance (`vlc_gl_interop_Delete`).
#[allow(non_snake_case)]
pub fn vlc_gl_interop_Delete(mut interop: VlcGlInterop) {
    interop.close();
    drop(interop);
}

/// Generates and configures GL textures for each plane of `interop`, invoking
/// `ops.allocate_textures` when present (`vlc_gl_interop_GenerateTextures`).
#[allow(non_snake_case)]
pub fn vlc_gl_interop_GenerateTextures(
    interop: &VlcGlInterop,
    tex_width: &[GLsizei],
    tex_height: &[GLsizei],
    textures: &mut [GLuint],
) -> VlcResult<()> {
    let count = interop.tex_count;
    if count > PICTURE_PLANE_MAX {
        return Err(VlcError::InvalidArg(format!(
            "tex_count {count} exceeds PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})"
        )));
    }
    if textures.len() < count || tex_width.len() < count || tex_height.len() < count {
        return Err(VlcError::InvalidArg(format!(
            "texture/dimension slices must contain at least {count} elements"
        )));
    }

    let ops = interop.ops.ok_or_else(|| {
        VlcError::Generic("interop has no ops vtable initialized".into())
    })?;

    {
        let backend = interop.gl.backend();
        let mut gl = backend.lock().map_err(|_| {
            VlcError::Generic("GL backend mutex poisoned during GenerateTextures".into())
        })?;

        gl.gen_textures(&mut textures[..count]);
        for &tex in &textures[..count] {
            gl.bind_texture(interop.tex_target, tex);
            gl.tex_parameter_i(interop.tex_target, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            gl.tex_parameter_i(interop.tex_target, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            gl.tex_parameter_i(interop.tex_target, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
            gl.tex_parameter_i(interop.tex_target, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        }

        let err = gl.get_error();
        if err != GL_NO_ERROR {
            gl.delete_textures(&textures[..count]);
            textures[..count].fill(0);
            return Err(VlcError::Generic(format!(
                "GL error 0x{err:04x} while configuring generated textures"
            )));
        }
    }

    if let Some(allocate_textures) = ops.allocate_textures {
        if let Err(err) = allocate_textures(
            interop,
            &mut textures[..count],
            &tex_width[..count],
            &tex_height[..count],
        ) {
            if let Ok(mut gl) = interop.gl.backend().lock() {
                gl.delete_textures(&textures[..count]);
            }
            textures[..count].fill(0);
            return Err(err);
        }
    }

    Ok(())
}

/// Deallocates per-plane texture resources (if `ops.deallocate_textures` is set),
/// deletes the GL textures, and zeroes `textures` (`vlc_gl_interop_DeleteTextures`).
#[allow(non_snake_case)]
pub fn vlc_gl_interop_DeleteTextures(interop: &VlcGlInterop, textures: &mut [GLuint]) {
    let count = interop.tex_count.min(textures.len());
    if count == 0 {
        return;
    }

    if let Some(deallocate_textures) = interop.ops.and_then(|ops| ops.deallocate_textures) {
        deallocate_textures(interop, &mut textures[..count]);
    }

    if let Ok(mut gl) = interop.gl.backend().lock() {
        gl.delete_textures(&textures[..count]);
    }
    textures[..count].fill(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn dummy_update(
        _interop: &VlcGlInterop,
        _textures: &[GLuint],
        _tex_width: &[GLsizei],
        _tex_height: &[GLsizei],
        _pic: &VlcGlPicture,
        _plane_offsets: Option<&[usize]>,
    ) -> VlcResult<()> {
        Ok(())
    }

    #[derive(Debug)]
    struct TestPriv {
        allocated_calls: Arc<AtomicUsize>,
        deallocated_calls: Arc<AtomicUsize>,
        close_calls: Arc<AtomicUsize>,
    }

    fn test_alloc(
        interop: &VlcGlInterop,
        _textures: &mut [GLuint],
        _w: &[GLsizei],
        _h: &[GLsizei],
    ) -> VlcResult<()> {
        if let Some(p) = interop.priv_ref::<TestPriv>() {
            p.allocated_calls.fetch_add(1, Ordering::SeqCst);
        }
        Ok(())
    }

    fn test_alloc_fail(
        _interop: &VlcGlInterop,
        _textures: &mut [GLuint],
        _w: &[GLsizei],
        _h: &[GLsizei],
    ) -> VlcResult<()> {
        Err(VlcError::NoMem)
    }

    fn test_dealloc(interop: &VlcGlInterop, _textures: &mut [GLuint]) {
        if let Some(p) = interop.priv_ref::<TestPriv>() {
            p.deallocated_calls.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn test_close(interop: &mut VlcGlInterop) {
        if let Some(p) = interop.priv_ref::<TestPriv>() {
            p.close_calls.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn open_sw_rgba(interop: &mut VlcGlInterop) -> VlcResult<()> {
        interop.tex_target = GL_TEXTURE_2D;
        interop.tex_count = 1;
        interop.texs[0] = VlcGlTexCfg {
            w: VlcRational::new(1, 1),
            h: VlcRational::new(1, 1),
            internal: GL_RGBA as GLint,
            format: GL_RGBA,
            tex_type: 0x1401, // GL_UNSIGNED_BYTE
        };
        interop.ops = Some(VlcGlInteropOps {
            allocate_textures: Some(test_alloc),
            deallocate_textures: Some(test_dealloc),
            update_textures: dummy_update,
            get_transform_matrix: None,
            close: Some(test_close),
        });
        Ok(())
    }

    fn open_hw_vaapi(interop: &mut VlcGlInterop) -> VlcResult<()> {
        interop.tex_target = GL_TEXTURE_EXTERNAL_OES;
        interop.tex_count = 2;
        interop.ops = Some(VlcGlInteropOps {
            allocate_textures: None,
            deallocate_textures: None,
            update_textures: dummy_update,
            get_transform_matrix: None,
            close: None,
        });
        Ok(())
    }

    #[test]
    fn new_and_subpictures_probe_sw_and_hw_correctly() {
        let gl = VlcGl::with_in_memory_backend("test_gl", VlcGlApiType::OpenGL);
        let modules = [
            VlcGlInteropModule::new(VLC_GL_INTEROP_SW_CAPABILITY, "sw", 10, open_sw_rgba),
            VlcGlInteropModule::new(VLC_GL_INTEROP_HW_CAPABILITY, "vaapi", 20, open_hw_vaapi),
        ];

        // Software format ignores context and selects sw interop.
        let sw_fmt = VideoFormat::new(VLC_CODEC_RGBA, 1280, 720);
        assert!(!sw_fmt.is_opaque());
        let sw_interop = vlc_gl_interop_New(&gl, None, &sw_fmt, None, &modules).unwrap();
        assert_eq!(sw_interop.module_name.as_deref(), Some("sw"));
        assert!(sw_interop.vctx.is_none());
        assert_eq!(sw_interop.tex_count, 1);

        // Subpictures always probe "sw" with RGBA format.
        let sub_interop = vlc_gl_interop_NewForSubpictures(&gl, &modules).unwrap();
        assert_eq!(sub_interop.fmt_in.chroma, VLC_CODEC_RGBA);
        assert_eq!(sub_interop.fmt_out.chroma, VLC_CODEC_RGBA);
        assert_eq!(sub_interop.module_name.as_deref(), Some("sw"));

        // Opaque chroma requires a VlcVideoContext.
        let hw_fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"VAOP"), 1920, 1080);
        assert!(hw_fmt.is_opaque());
        assert!(matches!(
            vlc_gl_interop_New(&gl, None, &hw_fmt, Some("vaapi"), &modules),
            Err(VlcError::InvalidArg(_))
        ));

        let vctx = VlcVideoContext::new("vaapi").with_private(7_u32);
        let hw_interop =
            vlc_gl_interop_New(&gl, Some(&vctx), &hw_fmt, Some("vaapi"), &modules).unwrap();
        assert_eq!(hw_interop.module_name.as_deref(), Some("vaapi"));
        assert_eq!(hw_interop.tex_target, GL_TEXTURE_EXTERNAL_OES);
        assert_eq!(
            hw_interop.vctx.as_ref().and_then(|c| c.private::<u32>()),
            Some(&7)
        );
    }

    #[test]
    fn generate_and_delete_textures_configure_and_cleanup() {
        let backend = Arc::new(Mutex::new(InMemoryGlBackend::new()));
        let gl = VlcGl::new(
            "gl",
            VlcGlApiType::OpenGL,
            Arc::clone(&backend) as Arc<Mutex<dyn GlTextureBackend>>,
        );
        let modules = [VlcGlInteropModule::new(
            VLC_GL_INTEROP_SW_CAPABILITY,
            "sw",
            10,
            open_sw_rgba,
        )];

        let fmt = VideoFormat::new(VLC_CODEC_RGBA, 640, 480);
        let mut interop = vlc_gl_interop_New(&gl, None, &fmt, None, &modules).unwrap();

        let allocated = Arc::new(AtomicUsize::new(0));
        let deallocated = Arc::new(AtomicUsize::new(0));
        let closed = Arc::new(AtomicUsize::new(0));
        interop.set_priv(TestPriv {
            allocated_calls: Arc::clone(&allocated),
            deallocated_calls: Arc::clone(&deallocated),
            close_calls: Arc::clone(&closed),
        });

        let mut textures = [0 as GLuint; 1];
        vlc_gl_interop_GenerateTextures(&interop, &[640], &[480], &mut textures).unwrap();
        assert_ne!(textures[0], 0);
        assert_eq!(allocated.load(Ordering::SeqCst), 1);

        {
            let guard = backend.lock().unwrap();
            assert_eq!(guard.allocated_ids, vec![textures[0]]);
            assert_eq!(guard.bound_textures, vec![(GL_TEXTURE_2D, textures[0])]);
            assert_eq!(guard.parameters.len(), 4);
        }

        vlc_gl_interop_DeleteTextures(&interop, &mut textures);
        assert_eq!(textures[0], 0);
        assert_eq!(deallocated.load(Ordering::SeqCst), 1);
        assert_eq!(backend.lock().unwrap().deleted_ids.len(), 1);

        vlc_gl_interop_Delete(interop);
        assert_eq!(closed.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn generate_textures_rolls_back_on_allocate_failure() {
        fn open_failing_alloc(interop: &mut VlcGlInterop) -> VlcResult<()> {
            interop.tex_count = 2;
            interop.ops = Some(VlcGlInteropOps {
                allocate_textures: Some(test_alloc_fail),
                deallocate_textures: None,
                update_textures: dummy_update,
                get_transform_matrix: None,
                close: None,
            });
            Ok(())
        }

        let backend = Arc::new(Mutex::new(InMemoryGlBackend::new()));
        let gl = VlcGl::new(
            "gl",
            VlcGlApiType::OpenGL,
            Arc::clone(&backend) as Arc<Mutex<dyn GlTextureBackend>>,
        );
        let modules = [VlcGlInteropModule::new(
            VLC_GL_INTEROP_SW_CAPABILITY,
            "sw",
            10,
            open_failing_alloc,
        )];
        let fmt = VideoFormat::new(VLC_CODEC_NV12, 320, 240);
        let interop = vlc_gl_interop_New(&gl, None, &fmt, None, &modules).unwrap();

        let mut textures = [99 as GLuint; 2];
        let err = vlc_gl_interop_GenerateTextures(&interop, &[320, 160], &[240, 120], &mut textures)
            .unwrap_err();
        assert_eq!(err, VlcError::NoMem);
        assert_eq!(textures, [0, 0]);
        assert_eq!(backend.lock().unwrap().deleted_ids.len(), 2);
    }

    #[test]
    fn get_tex_format_size_handles_formats_and_gl_errors() {
        let backend = Arc::new(Mutex::new(InMemoryGlBackend::new()));
        let gl = VlcGl::new(
            "gl",
            VlcGlApiType::OpenGL,
            Arc::clone(&backend) as Arc<Mutex<dyn GlTextureBackend>>,
        );
        let modules = [VlcGlInteropModule::new(
            VLC_GL_INTEROP_SW_CAPABILITY,
            "sw",
            10,
            open_sw_rgba,
        )];
        let fmt = VideoFormat::new(VLC_CODEC_RGBA, 16, 16);
        let interop = vlc_gl_interop_New(&gl, None, &fmt, None, &modules).unwrap();

        assert_eq!(
            vlc_gl_interop_GetTexFormatSize(&interop, GL_TEXTURE_2D, GL_RED, GL_RED as GLint, 0x1401),
            8
        );
        assert_eq!(
            vlc_gl_interop_GetTexFormatSize(&interop, GL_TEXTURE_2D, GL_BGRA, GL_RGBA as GLint, 0x1401),
            32
        );
        assert_eq!(
            vlc_gl_interop_GetTexFormatSize(&interop, GL_TEXTURE_2D, GL_LUMINANCE, GL_LUMINANCE as GLint, 0x1401),
            8
        );
        // Unsupported format returns -1.
        assert_eq!(
            vlc_gl_interop_GetTexFormatSize(&interop, GL_TEXTURE_2D, 0xDEAD, 0, 0),
            -1
        );

        // When level query is unsupported, returns -1.
        backend.lock().unwrap().support_level_query = false;
        assert_eq!(
            vlc_gl_interop_GetTexFormatSize(&interop, GL_TEXTURE_2D, GL_RGBA, GL_RGBA as GLint, 0x1401),
            -1
        );
    }
}
